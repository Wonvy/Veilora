import Fastify, { type FastifyReply, type FastifyRequest } from 'fastify'
import cookie from '@fastify/cookie'
import fastifyStatic from '@fastify/static'
import { createReadStream, existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { networkInterfaces } from 'node:os'
import { join } from 'node:path'
import { Auth, checkPassword, hashPassword, ROLES, SESSION_DAYS, verifyPassword, type Role, type User } from './auth.ts'
import { Backups } from './backup.ts'
import { Customers } from './customers.ts'
import { Store } from './db.ts'
import { Goods, rules } from './goods.ts'
import { Orders } from './orders.ts'
import { importRows, readSheet, template, workbook } from './excel.ts'
import { Remote } from './remote.ts'
import { Updates } from './updates.ts'
import { AppError, dateField, idField, imageType, now, obj, oneOf, str, today, type Obj } from './util.ts'

const COOKIE = 'veilora_session'
export const COLORS = ['red', 'orange', 'amber', 'green', 'teal', 'blue', 'pink', 'gray'] as const
/** Filled in when the installer is built; running from source reads package.json. */
declare const __VERSION__: string | undefined
export const VERSION: string = typeof __VERSION__ === 'string' ? __VERSION__ : JSON.parse(readFileSync(new URL('../../package.json', import.meta.url), 'utf8')).version
const XLSX = 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'
const RANK: Record<Role, number> = { sales: 0, manager: 1, owner: 2 }

export function lanAddresses(): string[] {
  const virtual = /vethernet|virtual|vmware|vbox|docker|wsl|tailscale|zerotier|utun|tun|tap|bridge/i
  return Object.entries(networkInterfaces())
    .flatMap(([name, list]) => (list ?? []).filter((a) => a.family === 'IPv4' && !a.internal && !a.address.startsWith('169.254.')).map((a) => ({ name, ip: a.address })))
    .sort((a, b) => Number(virtual.test(a.name)) - Number(virtual.test(b.name)))
    .map((a) => a.ip)
}

export function buildApp(dataDir: string, opts: { port?: number; web?: string } = {}) {
  const store = new Store(dataDir)
  const auth = new Auth(store)
  const customers = new Customers(store)
  const goods = new Goods(store)
  const orders = new Orders(store, customers, goods)
  const backups = new Backups(store, customers)
  const remote = new Remote(dataDir, opts.port ?? 5210)
  const updates = new Updates(store, VERSION)
  const app = Fastify({ bodyLimit: 12 * 1024 * 1024 })

  app.register(cookie)
  app.addContentTypeParser('application/octet-stream', { parseAs: 'buffer' }, (_r, b, done) => done(null, b))

  const loopback = (req: FastifyRequest) => ['127.0.0.1', '::1', '::ffff:127.0.0.1'].includes(req.ip)
  // cloudflared runs on this computer, so tunnel traffic also arrives from loopback; its headers tell the two apart.
  const viaTunnel = (req: FastifyRequest) => loopback(req) && !!(req.headers['cf-connecting-ip'] || req.headers['cf-ray'] || req.headers['x-forwarded-for'])
  const isLocal = (req: FastifyRequest) => loopback(req) && !viaTunnel(req) && /^(localhost|127\.0\.0\.1|\[::1\])(:\d+)?$/.test(req.headers.host ?? '')
  const clientIp = (req: FastifyRequest) => (viaTunnel(req) ? String(req.headers['cf-connecting-ip'] ?? 'tunnel') : req.ip)

  app.addHook('onRequest', async (req, reply) => {
    if (viaTunnel(req) && !remote.config.enabled) throw new AppError('remote_disabled', 403)
    reply.header('X-Content-Type-Options', 'nosniff').header('X-Frame-Options', 'DENY').header('Referrer-Policy', 'same-origin')
      .header('Content-Security-Policy', "default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; worker-src 'self' blob:; frame-ancestors 'none'")
    if (req.url.startsWith('/api/')) reply.header('Cache-Control', 'no-store')
    if (req.method !== 'GET' && req.method !== 'HEAD' && req.headers.origin) {
      let host = ''
      try { host = new URL(req.headers.origin).host } catch { /* "null" origin */ }
      if (host !== req.headers.host) throw new AppError('bad_origin', 403)
    }
  })

  app.setErrorHandler((e: any, _req, reply) => {
    if (e instanceof AppError) return reply.code(e.status).send({ code: e.code, details: e.details })
    if (String(e?.message).startsWith('UNIQUE constraint')) return reply.code(409).send({ code: 'name_taken' })
    if (e?.statusCode === 413) return reply.code(413).send({ code: 'file_too_large' })
    if (e?.statusCode >= 400 && e.statusCode < 500) return reply.code(e.statusCode).send({ code: 'invalid_input' })
    console.error(e)
    return reply.code(500).send({ code: 'server_error' })
  })

  const need = (req: FastifyRequest, role: Role = 'sales'): User => {
    const u = auth.user(req.cookies[COOKIE])
    if (!u) throw new AppError('login_required', 401)
    if (RANK[u.role] < RANK[role]) throw new AppError('forbidden', 403)
    return u
  }
  const id = (req: FastifyRequest) => {
    const n = idField((req.params as Obj).id, 'id')
    if (!n) throw new AppError('not_found', 404)
    return n
  }
  const bytes = (req: FastifyRequest) => {
    if (!Buffer.isBuffer(req.body) || !req.body.length) throw new AppError('bad_file')
    return req.body
  }
  const setCookie = (req: FastifyRequest, reply: FastifyReply, token: string) =>
    reply.setCookie(COOKIE, token, { path: '/', httpOnly: true, sameSite: 'strict', secure: viaTunnel(req), maxAge: SESSION_DAYS * 86400 })
  const attach = (reply: FastifyReply, name: string, type: string) =>
    reply.header('Content-Disposition', `attachment; filename="${name}"`).type(type)
  const hasUsers = () => !!store.get('SELECT 1 FROM users LIMIT 1')

  const branding = () => ({
    name: 'Veilora', color: '#695a3b', ...store.setting<Obj>('branding', {}),
    logo: store.get("SELECT updated_at FROM assets WHERE key='logo'")?.updated_at ?? null,
  })

  // ---- session ----
  app.get('/api/boot', async (req) => {
    const user = auth.user(req.cookies[COOKIE])
    return {
      version: VERSION, branding: branding(), user, needs_setup: !hasUsers(), can_setup: isLocal(req),
      languages: store.all('SELECT code,name,updated_at FROM languages ORDER BY code'),
      ...(user?.role === 'owner' && updates.found && { update: updates.found.version }),
      ...(user && {
        sources: store.all('SELECT * FROM sources ORDER BY sort,id'), labels: store.all('SELECT * FROM labels ORDER BY kind,id'),
        users: user.role === 'sales' ? [] : store.all('SELECT id,name FROM users WHERE active=1 ORDER BY name'),
      }),
    }
  })
  // Only from the host computer, so nobody else on the Wi-Fi can claim a fresh installation.
  app.post('/api/setup', async (req, reply) => {
    if (!isLocal(req)) throw new AppError('setup_local_only', 403)
    const b = obj(req.body)
    const username = str(b.username, 'username', 40, true), name = str(b.name, 'name', 40, true)
    const hash = await hashPassword(checkPassword(b.password))
    if (hasUsers()) throw new AppError('forbidden', 403)
    const uid = store.run("INSERT INTO users (username,name,role,password_hash,created_at) VALUES (?,?,'owner',?,?)", username, name, hash, now()).id
    setCookie(req, reply, auth.createSession(uid))
    return { ok: true }
  })
  app.post('/api/login', async (req, reply) => {
    const b = obj(req.body)
    const { token, user } = await auth.login(str(b.username, 'username', 40, true), String(b.password ?? '').slice(0, 200), clientIp(req), viaTunnel(req))
    setCookie(req, reply, token)
    store.audit(user.id, 'login', clientIp(req))
    return { ok: true }
  })
  app.post('/api/logout', async (req, reply) => {
    auth.logout(req.cookies[COOKIE])
    reply.clearCookie(COOKIE, { path: '/' })
    return { ok: true }
  })
  app.post('/api/me/password', async (req) => {
    const u = need(req)
    const b = obj(req.body)
    const row = store.get('SELECT password_hash FROM users WHERE id=?', u.id)!
    if (!(await verifyPassword(String(b.current ?? '').slice(0, 200), row.password_hash))) throw new AppError('wrong_password')
    store.run('UPDATE users SET password_hash=? WHERE id=?', await hashPassword(checkPassword(b.password)), u.id)
    auth.kick(u.id, req.cookies[COOKIE])
    return { ok: true }
  })

  // ---- users ----
  app.get('/api/users', async (req) => {
    need(req, 'owner')
    return store.all(`SELECT id,username,name,role,active,created_at,(SELECT COUNT(*) FROM sessions s WHERE s.user_id=users.id AND expires_at>?) AS devices
      FROM users ORDER BY active DESC,id`, now())
  })
  app.post('/api/users', async (req) => {
    const u = need(req, 'owner')
    const b = obj(req.body)
    const hash = await hashPassword(checkPassword(b.password))
    const username = str(b.username, 'username', 40, true)
    store.run('INSERT INTO users (username,name,role,password_hash,created_at) VALUES (?,?,?,?,?)',
      username, str(b.name, 'name', 40, true), oneOf(b.role, ROLES, 'role'), hash, now())
    store.audit(u.id, 'user.create', username)
    return { ok: true }
  })
  app.patch('/api/users/:id', async (req) => {
    const u = need(req, 'owner')
    const b = obj(req.body)
    const hash = b.password ? await hashPassword(checkPassword(b.password)) : null
    store.tx(() => {
      const t = store.get('SELECT * FROM users WHERE id=?', id(req))
      if (!t) throw new AppError('not_found', 404)
      const role = oneOf(b.role ?? t.role, ROLES, 'role'), active = (b.active ?? !!t.active) ? 1 : 0
      store.run('UPDATE users SET name=?,role=?,active=?,password_hash=? WHERE id=?', str(b.name ?? t.name, 'name', 40, true), role, active, hash ?? t.password_hash, t.id)
      if (!store.get("SELECT 1 FROM users WHERE role='owner' AND active=1")) throw new AppError('last_owner')
      if (hash || !active) auth.kick(t.id, req.cookies[COOKIE])
      store.audit(u.id, 'user.update', t.username)
    })
    return { ok: true }
  })
  app.post('/api/users/:id/kick', async (req) => {
    const u = need(req, 'owner')
    auth.kick(id(req), req.cookies[COOKIE])
    store.audit(u.id, 'user.kick', String(id(req)))
    return { ok: true }
  })

  // ---- sources and labels ----
  app.post('/api/sources', async (req) => {
    need(req, 'manager')
    const b = obj(req.body)
    return store.run('INSERT INTO sources (name,is_referral,sort) VALUES (?,?,50)', str(b.name, 'name', 30, true), b.is_referral ? 1 : 0)
  })
  app.patch('/api/sources/:id', async (req) => {
    need(req, 'manager')
    const b = obj(req.body)
    const s = store.get('SELECT * FROM sources WHERE id=?', id(req))
    if (!s) throw new AppError('not_found', 404)
    const name = str(b.name ?? s.name, 'name', 30, true)
    // A renamed built-in source loses its code, so the interface stops translating it.
    store.run('UPDATE sources SET name=?,code=?,active=? WHERE id=?', name, name === s.name ? s.code : null, (b.active ?? !!s.active) ? 1 : 0, s.id)
    return { ok: true }
  })
  app.post('/api/labels', async (req) => {
    need(req, 'manager')
    const b = obj(req.body)
    return store.run('INSERT INTO labels (kind,name,color) VALUES (?,?,?)', oneOf(b.kind, ['category', 'tag'] as const, 'kind'),
      str(b.name, 'name', 20, true), oneOf(b.color, COLORS, 'color'))
  })
  app.patch('/api/labels/:id', async (req) => {
    need(req, 'manager')
    const b = obj(req.body)
    const r = store.run('UPDATE labels SET name=?,color=? WHERE id=?', str(b.name, 'name', 20, true), oneOf(b.color, COLORS, 'color'), id(req))
    if (!r.changes) throw new AppError('not_found', 404)
    return { ok: true }
  })
  app.delete('/api/labels/:id', async (req) => {
    need(req, 'manager')
    store.run('DELETE FROM labels WHERE id=?', id(req))
    return { ok: true }
  })

  // ---- customers ----
  app.get('/api/home', async (req) => {
    const u = need(req)
    return { ...customers.home(u), tasks: orders.tasks(u) }
  })
  app.get('/api/calendar', async (req) => {
    const q = req.query as Obj
    const u = need(req), from = dateField(q.from, 'from'), to = dateField(q.to, 'to')
    const c = customers.calendar(u, from, to)
    return { ...c, events: [...orders.calendar(u, from!, to!), ...c.events] }
  })
  app.get('/api/graph', async (req) => customers.graph(need(req), idField((req.query as Obj).focus, 'focus')))
  app.get('/api/customers', async (req) => customers.list(need(req), req.query as Obj))
  app.get('/api/customers/lookup', async (req) => {
    const q = str((req.query as Obj).q, 'q', 60)
    const u = need(req)
    return q ? customers.lookup(u, q, (req.query as Obj).mine === '1') : []
  })
  app.post('/api/customers', async (req) => customers.create(need(req), req.body))
  app.get('/api/customers/:id', async (req) => ({ ...customers.detail(need(req), id(req)), ...orders.forCustomer(id(req)) }))
  app.patch('/api/customers/:id', async (req) => customers.update(need(req), id(req), req.body))
  app.delete('/api/customers/:id', async (req) => (customers.remove(need(req, 'manager'), id(req), true), { ok: true }))
  app.post('/api/customers/:id/restore', async (req) => (customers.remove(need(req, 'manager'), id(req), false), { ok: true }))
  app.post('/api/customers/:id/reveal', async (req) => customers.reveal(need(req), id(req)))
  app.post('/api/customers/:id/follow-ups', async (req) => (customers.follow(need(req), id(req), req.body), { ok: true }))
  app.post('/api/customers/:id/relations', async (req) => (customers.relate(need(req), id(req), req.body), { ok: true }))
  app.delete('/api/relations/:id', async (req) => (customers.unrelate(need(req), id(req)), { ok: true }))

  // ---- products ----
  app.get('/api/products', async (req) => goods.list(need(req), req.query as Obj))
  app.post('/api/products', async (req) => goods.create(need(req, 'manager'), req.body))
  app.get('/api/products/:id', async (req) => {
    const u = need(req)
    return goods.detail(u, id(req), (c) => customers.canSee(u, c))
  })
  app.patch('/api/products/:id', async (req) => goods.update(need(req, 'manager'), id(req), req.body))
  app.post('/api/products/:id/stock', async (req) => (goods.adjust(need(req, 'manager'), id(req), req.body), { ok: true }))
  app.post('/api/products/:id/photos', async (req) => (need(req, 'manager'), goods.addPhoto(id(req), req.body), { ok: true }))
  app.post('/api/photos/:id/cover', async (req) => (need(req, 'manager'), goods.coverPhoto(id(req)), { ok: true }))
  app.delete('/api/photos/:id', async (req) => (need(req, 'manager'), goods.removePhoto(id(req)), { ok: true }))
  app.get('/api/photos/:id', async (req, reply) => {
    need(req)
    const col = (req.query as Obj).size === 'full' ? 'full' : 'thumb'
    const f = store.get(`SELECT mime,${col} AS data FROM photos WHERE id=?`, id(req))
    if (!f) throw new AppError('not_found', 404)
    return reply.header('Cache-Control', 'private, max-age=86400').type(f.mime).send(Buffer.from(f.data))
  })

  // ---- orders ----
  app.get('/api/orders', async (req) => orders.list(need(req), req.query as Obj))
  app.post('/api/orders', async (req) => orders.create(need(req), req.body))
  app.get('/api/orders/:id', async (req) => orders.detail(need(req), id(req)))
  app.patch('/api/orders/:id', async (req) => orders.update(need(req), id(req), req.body))
  app.post('/api/orders/:id/handover', async (req) => orders.handover(need(req), id(req), req.body))
  app.post('/api/orders/:id/extend', async (req) => orders.extend(need(req), id(req), req.body))
  app.post('/api/orders/:id/return', async (req) => orders.takeBack(need(req), id(req), req.body))
  app.post('/api/orders/:id/payments', async (req) => orders.pay(need(req), id(req), req.body))
  app.post('/api/orders/:id/charges', async (req) => orders.charge(need(req), id(req), req.body))
  app.post('/api/orders/:id/cancel', async (req) => orders.cancel(need(req), id(req), req.body))
  app.post('/api/orders/:id/items/:item/refund', async (req) => orders.refundItem(need(req, 'manager'), id(req), Number((req.params as Obj).item)))
  app.post('/api/payments/:id/void', async (req) => orders.voidEntry(need(req, 'manager'), 'payments', id(req)))
  app.post('/api/charges/:id/void', async (req) => orders.voidEntry(need(req, 'manager'), 'charges', id(req)))
  app.post('/api/appointments', async (req) => (orders.appoint(need(req), req.body), { ok: true }))
  app.patch('/api/appointments/:id', async (req) => (orders.appoint(need(req), req.body, id(req)), { ok: true }))
  app.get('/api/rewards', async (req) => (need(req, 'manager'), orders.rewards(req.query as Obj)))
  app.post('/api/rewards/:id/pay', async (req) => (orders.payReward(need(req, 'manager'), id(req)), { ok: true }))
  app.get('/api/rental', async (req) => (need(req), rules(store)))
  app.put('/api/rental', async (req) => (need(req, 'owner'), orders.setRules(req.body), { ok: true }))

  // ---- import and export ----
  app.get('/api/import/template', async (req, reply) => {
    need(req, 'manager')
    return attach(reply, 'veilora-template.xlsx', XLSX).send(await template())
  })
  app.post('/api/import/read', async (req) => (need(req, 'manager'), readSheet(bytes(req))))
  app.post('/api/import/run', async (req) => importRows(store, customers, need(req, 'manager'), req.body))
  app.get('/api/export', async (req, reply) => {
    const u = need(req, 'manager')
    store.audit(u.id, 'export')
    return attach(reply, `veilora-customers-${today()}.xlsx`, XLSX).send(await workbook(store, customers))
  })

  // ---- branding ----
  app.put('/api/branding', async (req) => {
    need(req, 'owner')
    const b = obj(req.body)
    const color = str(b.color, 'color', 7, true)
    if (!/^#[0-9a-f]{6}$/i.test(color)) throw new AppError('invalid_field', 400, { field: 'color' })
    store.setSetting('branding', { name: str(b.name, 'name', 30, true), color })
    return { ok: true }
  })
  app.put('/api/branding/logo', async (req) => {
    need(req, 'owner')
    const data = bytes(req)
    const mime = imageType(data)
    if (!mime) throw new AppError('bad_image')
    if (data.length > 2 * 1024 * 1024) throw new AppError('file_too_large', 413)
    store.run("INSERT INTO assets VALUES ('logo',?,?,?) ON CONFLICT(key) DO UPDATE SET mime=excluded.mime,data=excluded.data,updated_at=excluded.updated_at", mime, data, now())
    return { ok: true }
  })
  app.delete('/api/branding/logo', async (req) => {
    need(req, 'owner')
    store.run("DELETE FROM assets WHERE key='logo'")
    return { ok: true }
  })
  app.get('/api/branding/logo', async (_req, reply) => {
    const a = store.get("SELECT * FROM assets WHERE key='logo'")
    if (!a) throw new AppError('not_found', 404)
    return reply.type(a.mime).send(Buffer.from(a.data))
  })
  app.get('/manifest.webmanifest', async (_req, reply) => {
    const b = branding()
    const src = b.logo ? `/api/branding/logo?v=${encodeURIComponent(b.logo)}` : '/icon.svg'
    return reply.type('application/manifest+json').send(JSON.stringify({
      name: b.name, short_name: b.name, start_url: '/', display: 'standalone', theme_color: b.color, background_color: '#ffffff', icons: [{ src, sizes: 'any' }],
    }))
  })

  // ---- languages ----
  app.get('/api/languages/:code', async (req) => {
    const l = store.get('SELECT code,name,messages FROM languages WHERE code=?', String((req.params as Obj).code))
    if (!l) throw new AppError('not_found', 404)
    return { ...l, messages: JSON.parse(l.messages) }
  })
  app.post('/api/languages', async (req) => {
    need(req, 'owner')
    const b = obj(req.body)
    if (b.format !== 'veilora-language') throw new AppError('bad_language')
    const code = str(b.code, 'code', 20, true)
    if (!/^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*$/.test(code)) throw new AppError('invalid_field', 400, { field: 'code' })
    const entries = Object.entries(obj(b.messages))
    if (!entries.length || entries.length > 5000 || entries.some(([k, v]) => k.length > 100 || typeof v !== 'string' || v.length > 5000)) throw new AppError('bad_language')
    store.run('INSERT INTO languages VALUES (?,?,?,?) ON CONFLICT(code) DO UPDATE SET name=excluded.name,messages=excluded.messages,updated_at=excluded.updated_at',
      code, str(b.name, 'name', 40, true), JSON.stringify(Object.fromEntries(entries)), now())
    return { ok: true }
  })
  app.delete('/api/languages/:code', async (req) => {
    need(req, 'owner')
    store.run('DELETE FROM languages WHERE code=?', String((req.params as Obj).code))
    return { ok: true }
  })

  // ---- system ----
  app.get('/api/settings', async (req) => (need(req, 'owner'), { mask_phone: store.setting('mask_phone', false) }))
  app.put('/api/settings', async (req) => {
    need(req, 'owner')
    store.setSetting('mask_phone', obj(req.body).mask_phone === true)
    return { ok: true }
  })
  app.get('/api/lan', async (req) => {
    need(req)
    const port = opts.port ?? 5210
    return { lan: lanAddresses().map((ip) => `http://${ip}:${port}`), remote: remote.url }
  })
  app.get('/api/remote', async (req) => (need(req, 'owner'), remote.info()))
  app.put('/api/remote', async (req) => {
    const u = need(req, 'owner')
    remote.configure(req.body)
    store.audit(u.id, remote.config.enabled ? 'remote.on' : 'remote.off')
    return remote.info()
  })
  app.get('/api/update', async (req) => (need(req, 'owner'), updates.info()))
  app.put('/api/update', async (req) => {
    need(req, 'owner')
    store.setSetting('update_check', obj(req.body).auto === true)
    return updates.info()
  })
  app.post('/api/update/check', async (req) => {
    need(req, 'owner')
    await updates.check()
    return updates.info()
  })
  app.post('/api/update/install', async (req) => {
    const u = need(req, 'owner')
    updates.install()
    store.audit(u.id, 'update.install', updates.found?.version)
    return updates.info()
  })
  app.get('/api/audit', async (req) => {
    need(req, 'owner')
    return store.all('SELECT a.id,a.action,a.target,a.created_at,u.name AS user_name FROM audit a LEFT JOIN users u ON u.id=a.user_id ORDER BY a.id DESC LIMIT 200')
  })

  // ---- backups ----
  app.get('/api/backups', async (req) => (need(req, 'owner'), { config: backups.config(), status: backups.status(), files: backups.list() }))
  app.put('/api/backups/config', async (req) => (need(req, 'owner'), backups.setConfig(req.body), { ok: true }))
  app.post('/api/backups', async (req) => {
    need(req, 'owner')
    const s = await backups.create()
    if (!s.ok) throw new AppError('backup_failed', 500)
    return s
  })
  app.get('/api/backups/:name', async (req, reply) => {
    const u = need(req, 'owner')
    const name = String((req.params as Obj).name)
    const p = backups.path(name)
    store.audit(u.id, 'backup.download', name)
    return attach(reply, name, name.endsWith('.xlsx') ? XLSX : 'application/octet-stream').send(createReadStream(p))
  })
  app.post('/api/backups/:name/restore', async (req) => {
    const u = need(req, 'owner')
    const name = String((req.params as Obj).name)
    if (!name.endsWith('.db')) throw new AppError('bad_backup')
    await backups.restore(backups.path(name), u.name)
    return { ok: true }
  })
  app.post('/api/backups/upload', { bodyLimit: 300 * 1024 * 1024, preParsing: async (req) => void need(req, 'owner') }, async (req) => {
    const u = need(req, 'owner')
    const tmp = join(store.dir, 'upload.tmp')
    try {
      writeFileSync(tmp, bytes(req))
      await backups.restore(tmp, u.name)
    } finally {
      rmSync(tmp, { force: true })
    }
    return { ok: true }
  })

  if (opts.web && existsSync(opts.web)) {
    app.register(fastifyStatic, { root: opts.web })
    app.setNotFoundHandler((req, reply) => {
      if (req.method === 'GET' && !req.url.startsWith('/api/') && !/\.\w+$/.test(req.url.split('?')[0])) return reply.header('Cache-Control', 'no-cache').sendFile('index.html')
      return reply.code(404).send({ code: 'not_found' })
    })
  } else app.setNotFoundHandler((_req, reply) => reply.code(404).send({ code: 'not_found' }))

  app.addHook('onClose', async () => {
    remote.stop()
    store.close()
  })
  return { app, store, backups, remote, updates }
}
