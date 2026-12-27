import assert from 'node:assert/strict'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, before, test } from 'node:test'
import { startServer, today } from './host.ts'

const dir = mkdtempSync(join(tmpdir(), 'veilora-merge-'))
const { app, store } = await startServer(dir)
const PW = 'test-only-password'
let owner = '', ann = '', seq = 0
async function call(method: any, url: string, body?: any, cookie = owner) {
  const r = await app.inject({ method, url, payload: body, headers: { host: 'localhost:5210', cookie } })
  let json: any
  try { json = r.json() } catch { json = null }
  return { status: r.statusCode, json, cookie: String(r.headers['set-cookie'] ?? '').split(';')[0] }
}
async function ok(method: string, url: string, body?: any) {
  const r = await call(method, url, body)
  assert.equal(r.status, 200, `${url} ${JSON.stringify(r.json)}`)
  return r.json
}
const add = async (b: any = {}) => (await ok('POST', '/api/customers', { name: `合并${++seq}`, allow_duplicate: true, ...b })).id as number
const get = (id: number) => ok('GET', `/api/customers/${id}`)
const KEYS = ['name', 'phone', 'wechat', 'partner_name', 'wedding_date', 'stage', 'source_id', 'referrer_id', 'partner_staff_id', 'owner_id', 'category_id', 'notes', 'tag_ids']
/** Keeps what `a` has and fills its gaps from `b`, as the page does. */
async function merge(a: number, b: number, change: any = {}) {
  const [x, y] = [await get(a), await get(b)]
  const body = Object.fromEntries(KEYS.map((k) => [k, x[k] || y[k]]))
  return call('POST', `/api/customers/${a}/merge`, { ...body, other: b, version: x.version, other_version: y.version, ...change })
}
const count = (table: string, id: number) => store.get(`SELECT COUNT(*) AS n FROM ${table} WHERE customer_id=?`, id)!.n

before(async () => {
  owner = (await call('POST', '/api/setup', { username: 'boss', name: 'boss', password: PW }, '')).cookie
  await ok('POST', '/api/users', { username: 'ann', name: 'ann', role: 'sales', password: PW })
  ann = (await call('POST', '/api/login', { username: 'ann', password: PW }, '')).cookie
})
after(async () => { await app.close(); rmSync(dir, { recursive: true, force: true }) })

test('everything of the second record ends up on the first', async () => {
  const friend = await add(), third = await add()
  const a = await add({ phone: '13500000001' }), b = await add({ phone: '13500000002', wechat: 'wx2', wedding_date: today(40), notes: '二' })
  store.run("UPDATE customers SET created_at='2020-01-01T00:00:00.000Z' WHERE id=?", b)
  const g = (await ok('POST', '/api/products', { kind: 'single', type: 'gown', code: 'M1', name: 'x', rentable: true, sellable: true, rent_price: 100, sale_price: 100, deposit: 0 })).id
  const order = (await ok('POST', '/api/orders', { customer_id: b, pickup_date: today(5), return_date: today(6), deposit: 0, items: [{ product_id: g, mode: 'rent', qty: 1, price: 100 }] })).id
  await ok('POST', '/api/appointments', { type: 'fitting', date: today(1), time: '10:00', customer_id: b })
  await ok('POST', `/api/customers/${b}/relations`, { type: 'friend', customer_id: friend })
  await ok('POST', `/api/customers/${a}/relations`, { type: 'friend', customer_id: friend })
  await ok('POST', `/api/customers/${b}/relations`, { type: 'family', customer_id: a })
  const src = store.get('SELECT id FROM sources WHERE is_referral=1')!.id
  await ok('PATCH', `/api/customers/${third}`, { version: 1, source_id: src, referrer_id: b })

  assert.equal((await merge(a, b)).status, 200)
  const c = await get(a)
  assert.deepEqual([c.phone, c.wechat, c.wedding_date, c.notes], ['13500000001', 'wx2', today(40), '二'])
  assert.equal(c.created_at, '2020-01-01T00:00:00.000Z')
  assert.deepEqual(c.orders.map((o: any) => o.id), [order])
  assert.equal(c.appointments.length, 1)
  assert.deepEqual(c.relations.map((r: any) => [r.customer_id, r.type]), [[friend, 'friend']])
  assert.deepEqual(c.referrals.map((r: any) => r.customer_id), [third])
  assert.ok(store.get('SELECT deleted_at FROM customers WHERE id=?', b)!.deleted_at)
  assert.equal(count('orders', b) + count('appointments', b), 0)
  assert.ok((await ok('GET', '/api/audit')).some((x: any) => x.action === 'customer.merge'))
})

test('a merge is refused when it makes no sense, and then changes nothing', async () => {
  const src = store.get('SELECT id FROM sources WHERE is_referral=1')!.id
  const a = await add(), b = await add()
  assert.equal((await merge(a, a)).json.code, 'invalid_field')
  assert.equal((await merge(a, b, { other_version: 99 })).json.code, 'changed_by_other')
  assert.equal((await call('POST', `/api/customers/${a}/merge`, { other: b }, ann)).status, 403)
  // b introduced middle, who introduced a: as one person they would have introduced themselves.
  const middle = await add({ source_id: src, referrer_id: b })
  await ok('PATCH', `/api/customers/${a}`, { version: (await get(a)).version, source_id: src, referrer_id: middle })
  assert.equal((await merge(a, b)).json.code, 'referrer_loop')
  assert.equal((await get(middle)).referrer_id, b)
  assert.equal((await merge(a, b, { source_id: null, referrer_id: null })).status, 200)
  assert.equal((await get(middle)).referrer_id, a)
})

test('a commission is paid once', async () => {
  const shop = (await ok('POST', '/api/partners', { name: '酒店', lead_fee: 1000, deal_fee: 5000 })).id
  const staff = (await ok('POST', `/api/partners/${shop}/staff`, { name: '小王' })).id
  const src = store.get('SELECT id FROM sources WHERE is_partner=1')!.id
  const both = async () => [await add({ source_id: src, partner_staff_id: staff }), await add({ source_id: src, partner_staff_id: staff })]
  const pay = (id: number) => store.run("UPDATE commissions SET paid_at='x' WHERE customer_id=?", id)
  const rows = (id: number) => store.all('SELECT paid_at IS NOT NULL AS paid,revoked_at IS NOT NULL AS revoked FROM commissions WHERE customer_id=?', id).map((r) => [r.paid, r.revoked])

  const [a, b] = await both()
  assert.equal((await merge(a, b)).status, 200)
  assert.deepEqual([rows(a), rows(b)], [[[0, 0]], [[0, 1]]])
  const [c, d] = await both()
  pay(d)
  assert.equal((await merge(c, d)).status, 200)
  assert.deepEqual([rows(c), rows(d)], [[[1, 0]], []])
  const [e, f] = await both()
  pay(e); pay(f)
  assert.equal((await merge(e, f)).status, 200)
  assert.deepEqual([rows(e), rows(f)], [[[1, 0]], [[1, 1]]])
})

test('possible duplicates are listed until someone says they are two people', async () => {
  const a = await add({ name: '双胞胎', phone: '13500000008' }), b = await add({ name: '双胞胎' }), c = await add({ phone: '13500000008' })
  const pairs = async () => (await ok('GET', '/api/duplicates')).items.filter((p: any) => [a, b, c].includes(p.a.id)).map((p: any) => [p.a.id, p.b.id, p.why])
  assert.deepEqual(await pairs(), [[a, c, 'phone'], [a, b, 'name']])
  await ok('POST', '/api/duplicates/dismiss', { a: b, b: a })
  assert.deepEqual(await pairs(), [[a, c, 'phone']])
  assert.equal((await call('GET', '/api/duplicates', undefined, ann)).status, 403)
})
