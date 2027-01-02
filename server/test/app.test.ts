import assert from 'node:assert/strict'
import { mkdtempSync, readdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, before, test } from 'node:test'
import ExcelJS from 'exceljs'
import { startServer, today } from './host.ts'

const dir = mkdtempSync(join(tmpdir(), 'veilora-'))
const { app, store, backups, remote } = await startServer(dir)
const PW = 'test-only-password'
let owner = '', ann = '', bob = ''

type Opt = { cookie?: string; headers?: Record<string, string>; ip?: string }
async function call(method: any, url: string, body?: any, o: Opt = {}) {
  const raw = Buffer.isBuffer(body)
  const r = await app.inject({ method, url, payload: body, remoteAddress: o.ip,
    headers: { host: 'localhost:5210', ...(raw && { 'content-type': 'application/octet-stream' }), ...(o.cookie && { cookie: o.cookie }), ...o.headers } })
  let json: any
  try { json = r.json() } catch { json = null }
  return { status: r.statusCode, json, raw: r.rawPayload, cookie: String(r.headers['set-cookie'] ?? '').split(';')[0], setCookie: String(r.headers['set-cookie'] ?? '') }
}
const login = async (username: string) => (await call('POST', '/api/login', { username, password: PW })).cookie
const add = async (body: any, cookie = owner) => {
  const r = await call('POST', '/api/customers', body, { cookie })
  assert.equal(r.status, 200, JSON.stringify(r.json))
  return r.json.id as number
}
const search = async (q: string, cookie = owner) =>
  (await call('GET', `/api/customers?q=${encodeURIComponent(q)}`, undefined, { cookie })).json.items.map((c: any) => c.name)

before(async () => {
  assert.equal((await call('POST', '/api/setup', { username: 'x', name: 'x', password: PW }, { ip: '192.168.1.9' })).status, 403)
  owner = (await call('POST', '/api/setup', { username: 'boss', name: '老板', password: PW })).cookie
  for (const n of ['ann', 'bob']) await call('POST', '/api/users', { username: n, name: n, role_id: 3, password: PW }, { cookie: owner })
  ann = await login('ann')
  bob = await login('bob')
})
after(async () => { await app.close(); rmSync(dir, { recursive: true, force: true }) })

test('search results say which part matched', async () => {
  await add({ name: '高亮测试', phone: '13977776666' })
  const r = (await call('GET', '/api/customers?q=glcs', undefined, { cookie: owner })).json.items[0]
  assert.deepEqual(r.span, [0, 4])
  assert.equal(r.phone, '13977776666')
})

test('search by initials, phone tail, wechat, partner; wildcards are literal', async () => {
  await add({ name: '张小美', phone: '+86 138-0000-1234', wechat: 'mei_01', partner_name: '王强' })
  assert.deepEqual(await search('zxm'), ['张小美'])
  assert.deepEqual(await search('1234'), ['张小美'])
  assert.deepEqual(await search('MEI_'), ['张小美'])
  assert.deepEqual(await search('wq'), ['张小美'])
  assert.deepEqual(await search('%'), [])
})

test('the list shows when a customer was added and can be sorted by it', async () => {
  const older = await add({ name: '先添加' }), newer = await add({ name: '后添加' })
  store.run("UPDATE customers SET created_at='2020-01-02T03:04:05.000Z', updated_at='2999-01-01T00:00:00.000Z' WHERE id=?", older)
  const ids = async (sort: string) => (await call('GET', `/api/customers?sort=${sort}`, undefined, { cookie: owner })).json.items
  assert.equal((await ids('recent'))[0].id, older)
  const added = await ids('added')
  assert.equal(added[0].id, newer)
  assert.equal(added.at(-1).id, older)
  assert.equal(added.at(-1).created_at, '2020-01-02T03:04:05.000Z')
  store.run('DELETE FROM customers WHERE id IN (?,?)', older, newer)
})

test('columns sort both ways and blanks stay last', async () => {
  const b = await add({ name: '排序贝', wedding_date: today(20) }), a = await add({ name: '排序安', wedding_date: today(10) }), none = await add({ name: '排序无' })
  const ids = async (q: string) => (await call('GET', `/api/customers?q=${encodeURIComponent('排序')}&${q}`, undefined, { cookie: owner })).json.items.map((c: any) => c.id)
  assert.deepEqual(await ids('sort=wedding'), [a, b, none])
  assert.deepEqual(await ids('sort=wedding&dir=desc'), [b, a, none])
  assert.deepEqual(await ids('sort=name'), [a, b, none])
  for (const s of ['source', 'owner', 'added', 'referrals', 'recent']) assert.equal((await ids(`sort=${s}&dir=asc`)).length, 3)
})

test('clients are counted by who entered them and in which local month', async () => {
  const [a, b, c] = [await add({ name: '月初' }, ann), await add({ name: '月末' }, ann), await add({ name: '下月' }, ann)]
  const at = (id: number, ...d: [number, number, number, number, number]) => store.run('UPDATE customers SET created_at=? WHERE id=?', new Date(...d).toISOString(), id)
  at(a, 2025, 9, 1, 0, 5); at(b, 2025, 9, 31, 23, 55); at(c, 2025, 10, 1, 0, 5)
  const me = store.get("SELECT id FROM users WHERE username='ann'")!.id, boss = store.get("SELECT id FROM users WHERE username='boss'")!.id
  // Handing a client over does not change who brought them in.
  assert.equal((await call('PATCH', `/api/customers/${a}`, { version: 1, owner_id: boss }, { cookie: owner })).status, 200)
  const n = async (q: string) => (await call('GET', `/api/customers?${q}`, undefined, { cookie: owner })).json.total
  assert.deepEqual([await n(`creator=${me}&month=2025-10`), await n(`creator=${me}&month=2025-11`), await n(`creator=${boss}&month=2025-10`), await n('month=2025-10')], [2, 1, 0, 2])
  assert.equal((await call('GET', '/api/customers?month=2025-13', undefined, { cookie: owner })).status, 400)
  store.run('DELETE FROM customers WHERE id IN (?,?,?)', a, b, c)
})

test('likely duplicates are pointed out while typing, and a shared name is no obstacle', async () => {
  const first = await add({ name: '陈重名', phone: '13600000001', wechat: 'Chen_01', partner_name: '赵伴侣', wedding_date: today(30) }, ann)
  const look = async (body: any, cookie = owner) => (await call('POST', '/api/customers/similar', body, { cookie })).json.map((x: any) => [x.id, x.why])
  assert.deepEqual(await look({ name: '别人', phone: '+86 136-0000-0001' }), [[first, 'phone']])
  assert.deepEqual(await look({ name: '别人', wechat: 'chen_01' }), [[first, 'wechat']])
  assert.deepEqual(await look({ name: '陈重名' }), [[first, 'name']])
  assert.deepEqual(await look({ name: '赵伴侣' }), [[first, 'couple']])
  assert.deepEqual(await look({ name: '新人', partner_name: '陈重名' }), [[first, 'couple']])
  assert.deepEqual(await look({ id: first, name: '陈重名' }), [])
  assert.deepEqual(await look({ name: '', phone: '', wechat: '' }), [])
  // Someone else's client: enough to recognize them, but no way in and no full number.
  const other = (await call('POST', '/api/customers/similar', { name: '陈重名' }, { cookie: bob })).json[0]
  assert.equal(other.id, null)
  assert.equal(other.phone, '136****0001')
  await add({ name: '陈重名', phone: '13600000002' })
})

test('sources can be added and deleted while unused', async () => {
  const named = store.get("SELECT id FROM sources WHERE code='crossover'")!
  assert.ok(named)
  const id = (await call('POST', '/api/sources', { name: '婚博会' }, { cookie: owner })).json.id
  const c = await add({ name: '来源客户', source_id: id })
  const del = (x: number, cookie = owner) => call('DELETE', `/api/sources/${x}`, undefined, { cookie })
  assert.equal((await del(id, ann)).status, 403)
  assert.equal((await del(id)).json.code, 'source_in_use')
  assert.equal((await call('PATCH', `/api/customers/${c}`, { version: 1, source_id: null }, { cookie: owner })).status, 200)
  assert.equal((await del(id)).status, 200)
  assert.equal((await del(store.get('SELECT id FROM sources WHERE is_referral=1')!.id)).status, 404)
})

test('sales only reach their own customers', async () => {
  const mine = await add({ name: '安安客户', phone: '13900000001' }, ann)
  assert.deepEqual(await search('安安', bob), [])
  for (const [m, u, b] of [['GET', '', undefined], ['PATCH', '', { version: 1, name: 'x' }], ['POST', '/reveal', undefined]] as const)
    assert.equal((await call(m, `/api/customers/${mine}${u}`, b, { cookie: bob })).status, 404)
  assert.equal((await call('DELETE', `/api/customers/${mine}`, undefined, { cookie: ann })).status, 403)
  for (const u of ['/api/export', '/api/backups', '/api/users', '/api/remote', '/api/audit']) assert.equal((await call('GET', u, undefined, { cookie: ann })).status, 403)
  assert.equal((await call('GET', '/api/customers')).status, 401)
  const dup = await call('POST', '/api/customers', { name: '重复', phone: '13900000001', allow_duplicate: true }, { cookie: bob })
  assert.equal(dup.status, 409)
  assert.equal(dup.json.details.id, null)
  const find = (q: string) => call('GET', `/api/customers/lookup?q=${encodeURIComponent(q)}`, undefined, { cookie: bob })
  assert.equal((await find('安安')).json[0].phone, '139****0001')
  assert.equal((await find('0001')).json.length, 0)
  assert.equal((await find('13900000001')).json.length, 1)
})

test('phone masking and logged reveal', async () => {
  await call('PUT', '/api/settings', { mask_phone: true }, { cookie: owner })
  const id = await add({ name: '隐藏', phone: '13900000002' }, ann)
  assert.equal((await call('GET', `/api/customers/${id}`, undefined, { cookie: ann })).json.phone, '139****0002')
  assert.equal((await call('POST', `/api/customers/${id}/reveal`, undefined, { cookie: ann })).json.phone, '13900000002')
  assert.ok((await call('GET', '/api/audit', undefined, { cookie: owner })).json.some((a: any) => a.action === 'customer.reveal'))
  await call('PUT', '/api/settings', { mask_phone: false }, { cookie: owner })
})

test('referrals, loops, relations and graph', async () => {
  const src = store.get('SELECT id FROM sources WHERE is_referral=1')!.id
  const a = await add({ name: '甲' })
  assert.equal((await call('POST', '/api/customers', { name: '乙', source_id: src }, { cookie: owner })).json.code, 'required_field')
  const b = await add({ name: '乙', source_id: src, referrer_id: a })
  const c = await add({ name: '丙', source_id: src, referrer_id: b, stage: 'won' })
  assert.equal((await call('PATCH', `/api/customers/${a}`, { version: 1, source_id: src, referrer_id: c }, { cookie: owner })).json.code, 'referrer_loop')
  const d = await add({ name: '丁' }, ann)
  assert.equal((await call('POST', `/api/customers/${d}/relations`, { customer_id: a, type: 'bestie' }, { cookie: owner })).status, 200)
  const g = (await call('GET', `/api/graph?focus=${a}`, undefined, { cookie: owner })).json
  assert.deepEqual(g.nodes.map((n: any) => n.id).sort(), [a, b, c, d].sort())
  assert.ok(g.edges.some((e: any) => e.a === a && e.b === b && e.type === 'referral'))
  const seen = (await call('GET', '/api/graph', undefined, { cookie: ann })).json.nodes
  assert.deepEqual(seen.find((n: any) => n.id === a), { id: a, name: '甲', open: false, stage: null, referrals: 0, won: 0 })
  assert.ok(!seen.some((n: any) => n.id === c))
})

test('labels, stale edits and calendar', async () => {
  const [cat, tag] = ['category', 'tag'].map((k) => store.get('SELECT id FROM labels WHERE kind=?', k)!.id)
  const id = await add({ name: '日历客', category_id: cat, tag_ids: [tag], wedding_date: today(3) })
  assert.equal((await call('GET', `/api/customers?category=${cat}&tags=${tag}`, undefined, { cookie: owner })).json.total, 1)
  assert.equal((await call('POST', '/api/customers', { name: 'x', category_id: tag }, { cookie: owner })).status, 400)
  assert.equal((await call('PATCH', `/api/customers/${id}`, { version: 1, stage: 'appointed' }, { cookie: owner })).status, 200)
  assert.equal((await call('PATCH', `/api/customers/${id}`, { version: 1, name: 'x' }, { cookie: owner })).json.code, 'changed_by_other')
  assert.equal((await call('PATCH', `/api/customers/${id}`, { version: 2, notes: 'n' }, { cookie: owner })).status, 200)
  assert.deepEqual((await call('GET', `/api/customers/${id}`, undefined, { cookie: owner })).json.tag_ids, [tag])
  const ev = (await call('GET', `/api/calendar?from=${today()}&to=${today(5)}`, undefined, { cookie: owner })).json.events
  assert.deepEqual(ev.filter((e: any) => e.id === id).map((e: any) => e.type).sort(), ['wedding'])
})

test('Excel import: preview equals result, links later rows, reports problems', async () => {
  const wb = new ExcelJS.Workbook()
  wb.addWorksheet('s').addRows([
    ['姓名', '手机', '来源', '介绍人', '婚期', '标签'],
    ['导入一', 13700000001, '老客介绍', '导入二', new Date(Date.UTC(2027, 4, 1)), '新标签、需要改衣'],
    ['导入二', '13700000002', '快手', '', '很快', ''],
    ['', '13700000003'], ['重复的', '13800001234'], ['导入三', '13700000004', '', '查无此人'],
  ])
  const read = await call('POST', '/api/import/read', Buffer.from(await wb.xlsx.writeBuffer()), { cookie: owner })
  assert.equal(read.status, 200, JSON.stringify(read.json))
  assert.deepEqual(read.json.mapping, { name: 0, phone: 1, source: 2, referrer: 3, wedding_date: 4, tags: 5 })
  const count = () => store.get('SELECT COUNT(*) n FROM customers')!.n
  const n = count()
  const body = { rows: read.json.rows, mapping: read.json.mapping, duplicates: 'skip' }
  const dry = (await call('POST', '/api/import/run', body, { cookie: owner })).json
  assert.equal(count(), n)
  assert.ok(!store.get("SELECT 1 FROM sources WHERE name='快手'"))
  const real = (await call('POST', '/api/import/run', { ...body, dry_run: false }, { cookie: owner })).json
  assert.deepEqual(real, dry)
  assert.deepEqual([real.create, real.skip, real.error], [3, 1, 1])
  const one = store.get("SELECT c.*,r.name rn FROM customers c JOIN customers r ON r.id=c.referrer_id WHERE c.name='导入一'")!
  assert.deepEqual([one.rn, one.wedding_date, one.phone], ['导入二', '2027-05-01', '13700000001'])
  assert.match(store.get("SELECT notes FROM customers WHERE name='导入三'")!.notes, /查无此人/)
  assert.equal((await call('POST', '/api/import/read', Buffer.from('姓名,手机\n"逗号,名",1'), { cookie: owner })).json.rows[0][0], '逗号,名')
  assert.equal((await call('POST', '/api/import/read', Buffer.from([0xd0, 0xcf, 0x11]), { cookie: owner })).json.code, 'bad_file')
  const exp = new ExcelJS.Workbook()
  await exp.xlsx.load((await call('GET', '/api/export', undefined, { cookie: owner })).raw as any)
  assert.deepEqual(exp.worksheets.map((w) => w.name), ['客户', '客户关系', '商品', '订单', '收退款', '附加费用', '介绍奖励', '试纱', '合作店佣金'])
})

test('branding and languages', async () => {
  assert.equal((await call('PUT', '/api/branding/logo', Buffer.from('<svg onload=x>'), { cookie: owner })).json.code, 'bad_image')
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64')
  assert.equal((await call('PUT', '/api/branding/logo', png, { cookie: owner })).status, 200)
  assert.deepEqual((await call('GET', '/api/branding/logo')).raw, png)
  assert.equal((await call('POST', '/api/languages', { format: 'veilora-language', code: 'ja', name: '日本語', messages: { a: 'あ' } }, { cookie: owner })).status, 200)
  assert.equal((await call('GET', '/api/languages/ja')).json.messages.a, 'あ')
  assert.equal((await call('POST', '/api/languages', { format: 'veilora-language', code: 'ja', name: 'x', messages: { a: 1 } }, { cookie: owner })).json.code, 'bad_language')
})

test('tunnel traffic is never treated as this computer', async () => {
  const headers = { 'cf-connecting-ip': '203.0.113.5', host: 'shop.example.com' }
  assert.equal((await call('GET', '/api/boot', undefined, { headers })).status, 403)
  await remote.enable(true)
  assert.equal((await call('GET', '/api/boot', undefined, { headers })).json.can_setup, false)
  assert.match((await call('POST', '/api/login', { username: 'boss', password: PW }, { headers })).setCookie, /Secure/)
  assert.equal((await call('POST', '/api/logout', {}, { headers: { origin: 'https://evil.example' } })).json.code, 'bad_origin')
  await remote.enable(false)
})

test('login lockout', async () => {
  const bad = () => call('POST', '/api/login', { username: 'bob', password: 'nope' }, { ip: '192.168.1.50' })
  const r = await Promise.all(Array.from({ length: 8 }, bad))
  assert.equal(r.filter((x) => x.status === 401).length, 5)
  assert.equal(r.filter((x) => x.status === 429).length, 3)
  assert.ok(await login('bob'), 'other devices keep working')
})

test('the last owner cannot be removed', async () => {
  const boss = store.get("SELECT id FROM users WHERE username='boss'")!.id
  assert.equal((await call('PATCH', `/api/users/${boss}`, { role_id: 3 }, { cookie: owner })).json.code, 'last_owner')
})

test('scheduled backup, extra copy, pruning and restore', async () => {
  const usb = mkdtempSync(join(tmpdir(), 'veilora-usb-'))
  const cfg = { hours: 24, keep: 3, excel: true, dir: usb }
  assert.equal((await call('PUT', '/api/backups/config', { ...cfg, dir: join(usb, 'gone') }, { cookie: owner })).json.code, 'bad_backup_dir')
  assert.equal((await call('PUT', '/api/backups/config', cfg, { cookie: owner })).status, 200)
  await backups.tick()
  const first = backups.list()
  assert.deepEqual(first.map((f) => f.name.split('.')[1]).sort(), ['db', 'xlsx'])
  assert.equal(readdirSync(usb).length, 2)
  await backups.tick()
  assert.equal(backups.list().length, 2, 'not due again yet')
  await add({ name: '备份之后' })
  const name = first.find((f) => f.name.endsWith('.db'))!.name
  assert.equal((await call('POST', '/api/backups/upload', Buffer.from('not a database'), { cookie: owner })).json.code, 'bad_backup')
  assert.deepEqual(await search('备份之后'), ['备份之后'])
  assert.equal((await call('POST', `/api/backups/${name}/restore`, undefined, { cookie: owner })).status, 200)
  assert.equal((await call('GET', '/api/home', undefined, { cookie: owner })).status, 401)
  owner = await login('boss')
  assert.deepEqual(await search('备份之后'), [])
  assert.deepEqual(await search('zxm'), ['张小美'])
  assert.ok(backups.list().some((f) => f.name.includes('before-restore')))
  for (let i = 0; i < 4; i++) await backups.create()
  assert.equal(backups.list().length, 6)
  assert.equal((await call('GET', '/api/backups/..%2Fveilora.db', undefined, { cookie: owner })).status, 404)
  rmSync(usb, { recursive: true, force: true })
})

test('custom stages and filtered customer excel export', async () => {
  const created = await call('POST', '/api/stages', { name: '二访意向', color: 'pink' }, { cookie: owner })
  assert.equal(created.status, 200, JSON.stringify(created.json))
  const { id: stageId, code } = created.json
  const boot = (await call('GET', '/api/boot', undefined, { cookie: owner })).json
  assert.ok(boot.stages.some((s: any) => s.code === code && s.name === '二访意向' && s.color === 'pink'))

  const cid = await add({ name: '自定义状态客人', stage: code })
  assert.deepEqual((await call('GET', `/api/customers?stage=${encodeURIComponent(code)}`, undefined, { cookie: owner })).json.items.map((c: any) => c.name), ['自定义状态客人'])
  assert.equal((await call('DELETE', `/api/stages/${stageId}`, undefined, { cookie: owner })).json.code, 'stage_in_use')

  // Filtered Excel export returns only matching rows with the custom stage name, and is denied without export permission.
  ann = await login('ann')
  assert.equal((await call('GET', `/api/customers/export?stage=${encodeURIComponent(code)}`, undefined, { cookie: ann })).status, 403)
  const exp = await call('GET', `/api/customers/export?stage=${encodeURIComponent(code)}`, undefined, { cookie: owner })
  assert.equal(exp.status, 200)
  const wb = new ExcelJS.Workbook()
  await wb.xlsx.load(exp.raw)
  const ws = wb.getWorksheet('客户')!
  assert.equal(ws.rowCount, 2)
  assert.equal(ws.getRow(2).getCell(1).value, '自定义状态客人')
  assert.equal(ws.getRow(2).getCell(12).value, '二访意向')

  // Moving the client off the custom stage allows deleting it; built-in stages cannot be deleted.
  const c = (await call('GET', `/api/customers/${cid}`, undefined, { cookie: owner })).json
  assert.equal((await call('PATCH', `/api/customers/${cid}`, { version: c.version, stage: 'won' }, { cookie: owner })).status, 200)
  assert.equal((await call('DELETE', `/api/stages/${stageId}`, undefined, { cookie: owner })).status, 200)
  assert.equal((await call('DELETE', '/api/stages/1', undefined, { cookie: owner })).status, 404)
})
