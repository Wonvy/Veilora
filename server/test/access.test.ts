import assert from 'node:assert/strict'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import { buildApp } from '../src/app.ts'

const dir = mkdtempSync(join(tmpdir(), 'veilora-access-'))
const { app } = buildApp(dir)
after(async () => { await app.close(); rmSync(dir, { recursive: true, force: true }) })

// What the sign-in page itself needs. Anything added here is visible to every guest on the Wi-Fi.
const OPEN = ['GET /api/boot', 'POST /api/login', 'POST /api/logout', 'POST /api/setup', 'GET /api/branding/logo', 'GET /api/languages/:code', 'GET /manifest.webmanifest']

test('someone on the shop Wi-Fi gets nothing without signing in', async () => {
  const PW = 'test-only-password'
  const local = { host: 'localhost:5210' }, guest = { remoteAddress: '192.168.1.50', headers: { host: '192.168.1.2:5210' } }
  assert.equal((await app.inject({ method: 'POST', url: '/api/setup', payload: { username: 'a', name: 'a', password: PW }, ...guest })).statusCode, 403)
  const made = await app.inject({ method: 'POST', url: '/api/setup', payload: { username: 'boss', name: '老板', password: PW }, headers: local })
  const cookie = String(made.headers['set-cookie']).split(';')[0]
  await app.inject({ method: 'POST', url: '/api/customers', payload: { name: '张小美', phone: '13800001000' }, headers: { ...local, cookie } })

  // Every route the server knows, read back from its own route table.
  const routes: string[] = []
  const stack: string[] = []
  for (const line of app.printRoutes({ commonPrefix: false }).split('\n')) {
    const m = /^([│ ]*)[├└]── (\S+)(?: \(([^)]+)\))?/.exec(line)
    if (!m) continue
    const depth = m[1].length / 4
    stack.length = depth
    stack.push(m[2])
    for (const method of m[3]?.split(', ') ?? []) if (method !== 'HEAD') routes.push(`${method} ${stack.join('')}`)
  }
  assert.ok(routes.length > 60, `only ${routes.length} routes found`)
  for (const r of OPEN) assert.ok(routes.includes(r), r)
  for (const r of routes.filter((r) => !OPEN.includes(r))) {
    const [method, path] = r.split(' ')
    const res = await app.inject({ method: method as any, url: path.replace(/:\w+/g, '1').replace('*', 'x'), ...(method !== 'GET' && { payload: {} }), ...guest })
    assert.equal(res.statusCode, 401, r)
  }
  const boot = (await app.inject({ url: '/api/boot', ...guest })).body
  for (const secret of ['张小美', '13800001000', 'boss', 'sources']) assert.ok(!boot.includes(secret), secret)
  // A made-up session does not help, and the real one works from several devices at once.
  assert.equal((await app.inject({ url: '/api/customers', ...guest, headers: { ...guest.headers, cookie: 'veilora_session=guess' } })).statusCode, 401)
  for (const remoteAddress of ['192.168.1.51', '192.168.1.52', '192.168.1.53']) {
    const r = await app.inject({ method: 'POST', url: '/api/login', payload: { username: 'boss', password: PW }, remoteAddress, headers: guest.headers })
    assert.equal(r.statusCode, 200)
    const own = String(r.headers['set-cookie']).split(';')[0]
    assert.equal((await app.inject({ url: '/api/customers', remoteAddress, headers: { ...guest.headers, cookie: own } })).json().total, 1)
  }
})
