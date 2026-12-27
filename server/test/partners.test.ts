import assert from 'node:assert/strict'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, before, test } from 'node:test'
import { bare, peopleIn } from '../../web/src/partners.ts'
import { startServer, today } from './host.ts'

const dir = mkdtempSync(join(tmpdir(), 'veilora-'))
const { app, store } = await startServer(dir)
const PW = 'test-only-password'
let owner = '', ann = '', src = 0, seq = 0
async function call(method: any, url: string, body?: any, cookie = owner) {
  const r = await app.inject({ method, url, payload: body, headers: { host: 'localhost:5210', cookie, ...(Buffer.isBuffer(body) && { 'content-type': 'application/octet-stream' }) } })
  let json: any
  try { json = r.json() } catch { json = null }
  return { status: r.statusCode, json, cookie: String(r.headers['set-cookie'] ?? '').split(';')[0] }
}
async function ok(method: string, url: string, body?: any, cookie = owner) {
  const r = await call(method, url, body, cookie)
  assert.equal(r.status, 200, `${url} ${JSON.stringify(r.json)}`)
  return r.json
}
const code = async (method: string, url: string, body?: any, cookie = owner) => (await call(method, url, body, cookie)).json?.code
const add = async (x: any) => (await ok('POST', '/api/customers', { name: `客户${++seq}`, source_id: src, ...x })).id as number
const row = (id: number) => { const r = store.get('SELECT partner_id,partner_staff_id,source_id,notes,version FROM customers WHERE id=?', id)!; return r }
const shopOf = async (name: string, names: string[]) => {
  const id = (await ok('POST', '/api/partners', { name, lead_fee: 1000 })).id as number
  await ok('POST', `/api/partners/${id}/staff`, { names })
  return { id, staff: Object.fromEntries(store.all('SELECT id,name FROM partner_staff WHERE partner_id=?', id).map((x) => [x.name, x.id as number])) }
}
before(async () => {
  owner = (await call('POST', '/api/setup', { username: 'boss', name: 'boss', password: PW }, '')).cookie
  await ok('POST', '/api/users', { username: 'ann', name: 'ann', role: 'sales', password: PW })
  ann = (await call('POST', '/api/login', { username: 'ann', password: PW }, '')).cookie
  src = store.get('SELECT id FROM sources WHERE is_partner=1')!.id
})
after(async () => { await app.close(); rmSync(dir, { recursive: true, force: true }) })

test('a pasted list becomes names without the shop in front', () => {
  const pasted = '慕野名单：慕野慧慧 慕野小野 慕野子墨 慕野媛媛 慕野飞飞 慕野小熊 慕野安娜 慕野瑞瑞 慕野辛迪 慕野珍珍 慕野傅老师 慕野晶晶'
  assert.deepEqual(peopleIn('慕野', pasted), ['慧慧', '小野', '子墨', '媛媛', '飞飞', '小熊', '安娜', '瑞瑞', '辛迪', '珍珍', '傅老师', '晶晶'])
  assert.deepEqual(peopleIn('慕野', '名单: 1.慧慧、慕野·慧慧，\n2、小野 慕野'), ['慧慧', '小野'])
  assert.equal(bare('慕野', '慕野'), '慕野')
})

test('a list is added at once, those already there are passed over', async () => {
  const { id } = await shopOf('批量店', ['甲', '乙'])
  assert.equal((await ok('POST', `/api/partners/${id}/staff`, { names: ['乙', '丙'] })).added, 1)
  assert.equal(await code('POST', `/api/partners/${id}/staff`, { names: ['丁', ''] }), 'required_field')
  assert.equal(store.get('SELECT COUNT(*) n FROM partner_staff WHERE partner_id=?', id)!.n, 3)
  assert.equal(await code('POST', `/api/partners/${id}/staff`, { names: [] }), 'invalid_input')
  assert.equal(await code('POST', `/api/partners/${id}/staff`, { names: ['戊'] }, ann), 'forbidden')
})

test('shop and person always agree; commission waits for the person', async () => {
  const a = await shopOf('甲店', ['小一']), b = await shopOf('乙店', ['小二'])
  const c = await add({ partner_id: a.id })
  assert.deepEqual([row(c).partner_id, row(c).partner_staff_id], [a.id, null])
  const paid = () => store.all('SELECT staff_id FROM commissions WHERE customer_id=? AND revoked_at IS NULL', c).map((x) => x.staff_id)
  assert.deepEqual(paid(), [])
  assert.equal(await code('DELETE', `/api/partners/${a.id}`), 'partner_in_use')
  const patch = async (x: any) => { await ok('PATCH', `/api/customers/${c}`, { version: row(c).version, ...x }); return [row(c).partner_id, row(c).partner_staff_id] }
  assert.deepEqual(await patch({ partner_staff_id: a.staff.小一 }), [a.id, a.staff.小一])
  assert.deepEqual(paid(), [a.staff.小一])
  assert.deepEqual(await patch({ partner_staff_id: b.staff.小二 }), [b.id, b.staff.小二])
  assert.deepEqual(await patch({ partner_id: a.id }), [a.id, null])
  assert.deepEqual(paid(), [])
  assert.equal(await code('PATCH', `/api/customers/${c}`, { version: row(c).version, partner_id: a.id, partner_staff_id: b.staff.小二 }), 'invalid_field')
  assert.deepEqual(await patch({ source_id: null }), [null, null])
  await ok('PATCH', `/api/partners/${b.id}`, { active: false })
  assert.equal(await code('POST', '/api/customers', { name: 'x', source_id: src, partner_id: b.id }), 'invalid_field')
})

test('statements for people outside the shop hide the phone number', async () => {
  const { staff } = await shopOf('手机号店', ['甲'])
  const c = await add({ partner_staff_id: staff.甲, phone: '13512345678' })
  assert.equal((await ok('GET', '/api/commissions?show=due')).find((r: any) => r.customer_id === c).customer_phone, '135****5678')
})

test('the summary adds up and matches the client list', async () => {
  const { id, staff } = await shopOf('汇总店', ['慧慧', '小野'])
  const one = await add({ partner_staff_id: staff.慧慧 })
  await add({ partner_staff_id: staff.慧慧 }); await add({ partner_staff_id: staff.小野 }); await add({ partner_id: id })
  const veil = (await ok('POST', '/api/products', { kind: 'stock', type: 'veil', name: '头纱', rentable: true, sellable: true, sale_price: 20000, qty: 5, low_stock: 1 })).id
  const book = async () => (await ok('POST', '/api/orders', { customer_id: one, items: [{ product_id: veil, mode: 'sale', qty: 1, price: 50000 }] })).id
  await book()
  await ok('POST', `/api/orders/${await book()}/cancel`, {})
  const lead = store.get("SELECT id FROM commissions WHERE customer_id=? AND kind='lead'", one)!.id
  await ok('POST', '/api/commissions/pay', { ids: [lead], total: 1000 })
  const month = today().slice(0, 7)
  const get = async (q = '') => (await ok('GET', `/api/partners/report?month=${q}`)).find((x: any) => x.id === id)
  const shop = await get(month)
  const figures = (x: any) => [x.n, x.won, x.amount, x.due, x.blank, x.paid]
  assert.deepEqual(figures(shop), [4, 1, 50000, 2000, 1, 1000])
  assert.deepEqual(shop.staff.map((x: any) => [x.name, ...figures(x)]), [['慧慧', 2, 1, 50000, 1000, 1, 1000], ['小野', 1, 0, 0, 1000, 0, 0], [null, 1, 0, 0, 0, 0, 0]])
  assert.deepEqual(figures(await get()), figures(shop))
  assert.deepEqual(figures(await get('2020')), [0, 0, 0, 0, 0, 0])
  const total = async (q: string) => (await ok('GET', `/api/customers?month=${month}&partner=${id}${q}`)).total
  assert.deepEqual([await total(''), await total('&stage=won'), await total(`&partner_staff=${staff.慧慧}`), await total('&partner_staff=none')], [4, 1, 2, 1])
  assert.equal(await code('GET', '/api/partners/report', undefined, ann), 'forbidden')
})

test('import recognises shops and people, with or without the shop in front', async () => {
  const { id, staff } = await shopOf('慕野', ['慧慧', '小野'])
  const read = await ok('POST', '/api/import/read', Buffer.from('姓名,手机,来源,合作店,带客门市,老客介绍人\n一,13900000001,,慕野,慧慧,\n二,13900000002,小红书,,慕野小野,\n三,13900000003,,慕野,没有这人,\n四,13900000004,,没有这店,,\n'))
  assert.deepEqual([read.mapping.partner_shop, read.mapping.partner_staff_name, read.mapping.source], [3, 4, 2])
  const r = await ok('POST', '/api/import/run', { rows: read.rows, mapping: read.mapping, duplicates: 'merge', dry_run: false })
  assert.equal(r.create, 4)
  assert.deepEqual(r.lines.map((l: any) => l.warnings), [['unknown_partner:慕野 没有这人'], ['unknown_partner:没有这店']])
  const by = (n: number) => { const x = row(store.get('SELECT id FROM customers WHERE phone=?', `1390000000${n}`)!.id); return [x.partner_id, x.partner_staff_id, x.source_id === src] }
  assert.deepEqual([by(1), by(2), by(3), by(4)], [[id, staff.慧慧, true], [id, staff.小野, true], [id, null, true], [null, null, false]])
  // Merging fills in the missing person, but changes neither a known person nor a client from elsewhere.
  store.run("UPDATE customers SET source_id=(SELECT id FROM sources WHERE code='douyin') WHERE phone='13900000004'")
  const rows = [['一', '13900000001', '', '慕野', '小野'], ['三', '13900000003', '', '慕野', '小野'], ['四', '13900000004', '', '慕野', '小野']]
  await ok('POST', '/api/import/run', { rows, mapping: read.mapping, duplicates: 'merge', dry_run: false })
  assert.deepEqual([by(1), by(3), by(4)], [[id, staff.慧慧, true], [id, staff.小野, true], [null, null, false]])
})

test('the day a client was added can be set, and an unpaid lead commission follows', async () => {
  const s = await shopOf('补录店', ['小补']), staff = s.staff['小补']
  const day = (at: string) => { const d = new Date(at); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}` }
  const get = (id: number) => store.get('SELECT created_at,version FROM customers WHERE id=?', id)!
  const lead = (id: number) => store.get("SELECT day FROM commissions WHERE customer_id=? AND kind='lead'", id)!.day
  const id = await add({ partner_staff_id: staff, added_on: today(-40) })
  assert.equal(day(get(id).created_at), today(-40))
  assert.equal(lead(id), today(-40))
  // Only the date is sent, as from the list; everything else stays.
  await ok('PATCH', `/api/customers/${id}`, { version: get(id).version, added_on: today(-70) })
  assert.equal(day(get(id).created_at), today(-70))
  assert.equal(lead(id), today(-70))
  assert.equal(row(id).partner_staff_id, staff)
  const kept = get(id).created_at
  await ok('PATCH', `/api/customers/${id}`, { version: get(id).version, added_on: today(-70), wedding_date: today(30) })
  assert.equal(get(id).created_at, kept)
  assert.equal(await code('PATCH', `/api/customers/${id}`, { version: get(id).version, added_on: today(1) }), 'invalid_field')
  assert.equal(get(id).created_at, kept)
  store.run("UPDATE commissions SET paid_at='2026-01-01T00:00:00.000Z' WHERE customer_id=?", id)
  await ok('PATCH', `/api/customers/${id}`, { version: get(id).version, added_on: today(-5) })
  assert.equal(day(get(id).created_at), today(-5))
  assert.equal(lead(id), today(-70))
})
