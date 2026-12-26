import assert from 'node:assert/strict'
import { mkdtempSync, readdirSync, rmSync } from 'node:fs'
import { DatabaseSync } from 'node:sqlite'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, before, beforeEach, test } from 'node:test'
import ExcelJS from 'exceljs'
import { buildApp } from '../src/app.ts'
import { APPLICATION_ID, MIGRATIONS, SCHEMA_VERSION, Store } from '../src/db.ts'
import { addDays, today } from '../src/util.ts'

const dir = mkdtempSync(join(tmpdir(), 'veilora-'))
const { app, store } = buildApp(dir)
const PW = 'test-only-password'
let owner = '', ann = '', customer = 0, seq = 0
const D = (n: number) => addDays(today(), n)

async function call(method: any, url: string, body?: any, cookie = owner) {
  const r = await app.inject({ method, url, payload: body, headers: { host: 'localhost:5210', cookie } })
  let json: any
  try { json = r.json() } catch { json = null }
  return { status: r.statusCode, json, raw: r.rawPayload, cookie: String(r.headers['set-cookie'] ?? '').split(';')[0] }
}
async function ok(method: string, url: string, body?: any, cookie = owner) {
  const r = await call(method, url, body, cookie)
  assert.equal(r.status, 200, `${url} ${JSON.stringify(r.json)}`)
  return r.json
}
async function fails(code: string, method: string, url: string, body?: any, cookie = owner) {
  const r = await call(method, url, body, cookie)
  assert.equal(r.json?.code, code, `${r.status} ${JSON.stringify(r.json)}`)
  return r.json.details
}
const gown = async (x = {}) => (await ok('POST', '/api/products', { kind: 'single', type: 'gown', code: `W${++seq}`, name: `主纱${seq}`, rentable: true, sellable: true, rent_price: 200000, sale_price: 800000, deposit: 100000, cost: 300000, ...x })).id as number
const veil = async (qty: number) => (await ok('POST', '/api/products', { kind: 'stock', type: 'veil', name: `头纱${++seq}`, rentable: true, sellable: true, sale_price: 20000, qty, low_stock: 1 })).id as number
const rent = (id: number, from: number, to: number, x: any = {}) => ({ customer_id: customer, pickup_date: D(from), return_date: D(to), deposit: 100000, items: [{ product_id: id, mode: 'rent', qty: 1, price: 200000 }], ...x })
const book = async (b: any) => (await ok('POST', '/api/orders', b)).id as number
const order = (id: number) => ok('GET', `/api/orders/${id}`)
const pay = (id: number, type: string, amount: number) => ok('POST', `/api/orders/${id}/payments`, { type, amount, method: 'cash' })
const qty = (id: number) => store.get('SELECT qty FROM products WHERE id=?', id)!.qty

before(async () => {
  owner = (await call('POST', '/api/setup', { username: 'boss', name: 'boss', password: PW }, '')).cookie
  await ok('POST', '/api/users', { username: 'ann', name: 'ann', role: 'sales', password: PW })
  ann = (await call('POST', '/api/login', { username: 'ann', password: PW }, '')).cookie
})
beforeEach(async () => { customer = (await ok('POST', '/api/customers', { name: `客户${++seq}` })).id })
after(async () => { await app.close(); rmSync(dir, { recursive: true, force: true }) })

test('a gown cannot be booked twice, including the buffer days', async () => {
  const g = await gown()
  await book(rent(g, 10, 12)) // held from day 9 to day 14
  for (const [a, b] of [[10, 12], [11, 11], [5, 20], [15, 16], [6, 7]]) await fails('not_available', 'POST', '/api/orders', rent(g, a, b))
  await book(rent(g, 16, 17))
  await book(rent(g, 5, 6))
  await fails('bad_dates', 'POST', '/api/orders', rent(g, 30, 29))
  await fails('required_field', 'POST', '/api/orders', { ...rent(g, 1, 1), pickup_date: '' })
  const list = await ok('GET', `/api/products?from=${D(11)}&to=${D(11)}&free=1`)
  assert.ok(!list.items.some((p: any) => p.id === g))
})

test('two people booking at once: only one wins and nothing is half saved', async () => {
  const g = await gown(), v = await veil(5)
  const n = store.get('SELECT COUNT(*) n FROM orders')!.n
  const body = rent(g, 3, 4, { items: [{ product_id: v, mode: 'sale', qty: 2, price: 20000 }, { product_id: g, mode: 'rent', price: 1 }] })
  const r = await Promise.all([1, 2, 3].map(() => call('POST', '/api/orders', body)))
  assert.equal(r.filter((x) => x.status === 200).length, 1)
  assert.equal(store.get('SELECT COUNT(*) n FROM orders')!.n, n + 1)
  assert.equal(qty(v), 3)
})

test('stock goods are limited by the busiest day', async () => {
  const v = await veil(3)
  const line = (n: number) => ({ items: [{ product_id: v, mode: 'rent', qty: n, price: 0 }] })
  await book(rent(0, 10, 10, line(2)))
  await book(rent(0, 20, 20, line(2)))
  await book(rent(0, 9, 21, line(1)))
  await fails('not_available', 'POST', '/api/orders', rent(0, 10, 10, line(1)))
  await fails('has_bookings', 'POST', `/api/products/${v}/stock`, { delta: -1 })
  await ok('POST', `/api/products/${v}/stock`, { delta: 1 })
  await book(rent(0, 10, 10, line(1)))
})

test('full rental: deposit, handover, late return, damage from deposit, refund', async () => {
  const g = await gown(), next = await gown()
  const id = await book(rent(g, 0, 1, { discount: 20000 }))
  assert.equal((await order(id)).due, 180000)
  await pay(id, 'pay', 50000)
  assert.deepEqual(await fails('unpaid', 'POST', `/api/orders/${id}/handover`, {}), { balance: 130000, deposit: 100000 })
  await pay(id, 'pay', 130000)
  await pay(id, 'deposit_in', 100000)
  await ok('POST', `/api/orders/${id}/handover`, {})
  let o = await order(id)
  assert.deepEqual([o.status, o.held, o.paid], ['out', 100000, 180000])
  await fails('order_locked', 'PATCH', `/api/orders/${id}`, { ...rent(next, 0, 1), version: o.version })
  await fails('order_locked', 'POST', `/api/orders/${id}/cancel`, {})
  await ok('POST', `/api/orders/${id}/return`, { items: [{ id: o.items[0].id, condition: 'damaged', note: '裙摆', maintenance: true }], damage: 30000 })
  assert.equal((await order(id)).status, 'settle')
  await fails('amount_too_large', 'POST', `/api/orders/${id}/payments`, { type: 'deposit_keep', amount: 30001, method: 'cash' })
  await pay(id, 'deposit_keep', 30000)
  await fails('amount_too_large', 'POST', `/api/orders/${id}/payments`, { type: 'deposit_out', amount: 70001, method: 'cash' })
  await pay(id, 'deposit_out', 70000)
  o = await order(id)
  assert.deepEqual([o.status, o.due, o.paid, o.held], ['done', 210000, 210000, 0])
  assert.equal(store.get('SELECT state FROM products WHERE id=?', g)!.state, 'maintenance')
  const later = await book(rent(g, 5, 6, { deposit: 0 }))
  await fails('in_maintenance', 'POST', `/api/orders/${later}/handover`, { force: true })
})

test('goods that are late keep blocking the next booking', async () => {
  const g = await gown()
  const id = await book(rent(g, 0, 1, { deposit: 0 }))
  await ok('POST', `/api/orders/${id}/handover`, { force: true })
  store.run('UPDATE orders SET pickup_date=?,return_date=? WHERE id=?', D(-9), D(-8), id)
  store.run('UPDATE order_items SET block_from=?,block_to=? WHERE order_id=?', D(-10), D(-6), id)
  await fails('not_available', 'POST', '/api/orders', rent(g, 1, 2))
  assert.ok((await ok('GET', '/api/home')).tasks.some((t: any) => t.type === 'return' && t.id === id))
  assert.ok((await ok('GET', '/api/orders?show=late')).items.some((o: any) => o.id === id))
  const o = await order(id)
  await ok('POST', `/api/orders/${id}/return`, { items: [{ id: o.items[0].id, condition: 'good' }] })
  await book(rent(g, 4, 5))
})

test('extending respects the next booking', async () => {
  const g = await gown()
  const id = await book(rent(g, 2, 3))
  await book(rent(g, 10, 11))
  await ok('POST', `/api/orders/${id}/extend`, { return_date: D(6) })
  await fails('not_available', 'POST', `/api/orders/${id}/extend`, { return_date: D(7) })
})

test('sales: stock, future rentals, returns and cancelling', async () => {
  const g = await gown(), v = await veil(3)
  const sale = (id: number, n = 1) => ({ customer_id: customer, items: [{ product_id: id, mode: 'sale', qty: n, price: 20000 }] })
  const r = await book(rent(g, 20, 21))
  await fails('has_bookings', 'POST', '/api/orders', sale(g))
  await ok('POST', `/api/orders/${r}/cancel`, {})
  const s = await book(sale(g))
  assert.equal(qty(g), 0)
  await fails('out_of_stock', 'POST', '/api/orders', rent(g, 40, 41))
  await ok('POST', `/api/orders/${s}/cancel`, {})
  assert.equal(qty(g), 1)

  await fails('out_of_stock', 'POST', '/api/orders', sale(v, 4))
  const id = await book(sale(v, 2))
  let o = await order(id)
  await ok('PATCH', `/api/orders/${id}`, { ...sale(v, 3), version: o.version })
  assert.equal(qty(v), 0)
  await fails('changed_by_other', 'PATCH', `/api/orders/${id}`, { ...sale(v, 1), version: o.version })
  await pay(id, 'pay', 60000)
  await ok('POST', `/api/orders/${id}/handover`, {})
  o = await order(id)
  assert.equal(o.status, 'done')
  await ok('POST', `/api/orders/${id}/items/${o.items[0].id}/refund`)
  o = await order(id)
  assert.deepEqual([o.status, o.due, qty(v)], ['settle', 0, 3])
  await pay(id, 'refund', 60000)
  assert.equal((await order(id)).status, 'done')
})

test('voiding keeps the record and cannot leave negative money', async () => {
  const id = await book(rent(await gown(), 1, 2))
  await pay(id, 'deposit_in', 100000)
  await pay(id, 'deposit_out', 100000)
  const [a, b] = (await order(id)).payments
  await fails('void_order', 'POST', `/api/payments/${a.id}/void`)
  await ok('POST', `/api/payments/${b.id}/void`)
  await ok('POST', `/api/payments/${a.id}/void`)
  const o = await order(id)
  assert.deepEqual([o.held, o.payments.length], [0, 2])
  for (const amount of [0, -5, 1.5, '10', null]) await fails('invalid_field', 'POST', `/api/orders/${id}/payments`, { type: 'pay', amount, method: 'cash' })
})

test('referral reward: earned when paid, revoked on refund, first order only', async () => {
  await ok('PUT', '/api/rental', { before: 1, after: 2, late_fee: 5000, reward_mode: 'percent', reward_value: 5, first_only: true })
  const src = store.get('SELECT id FROM sources WHERE is_referral=1')!.id
  const friend = (await ok('POST', '/api/customers', { name: '新客', source_id: src, referrer_id: customer })).id
  const v = await veil(9)
  const sale = { customer_id: friend, discount: 10000, items: [{ product_id: v, mode: 'sale', qty: 1, price: 110000 }] }
  const id = await book(sale)
  const mine = async () => (await ok('GET', `/api/customers/${customer}`)).rewards
  await pay(id, 'pay', 99999)
  assert.equal((await mine()).length, 0)
  await pay(id, 'pay', 1)
  assert.equal((await mine())[0].amount, 5000)
  const second = await book(sale)
  await pay(second, 'pay', 100000)
  assert.equal((await mine()).length, 1)
  await ok('POST', `/api/rewards/${(await mine())[0].id}/pay`)
  await ok('POST', `/api/orders/${id}/cancel`, {})
  const r = (await mine())[0]
  assert.ok(r.revoked_at && r.paid_at)
  assert.equal((await ok('GET', '/api/rewards?show=reclaim')).length, 1)
  await ok('PUT', '/api/rental', { before: 1, after: 2, reward_mode: 'off' })
})

test('sales staff limits', async () => {
  const g = await gown()
  const id = await book(rent(g, 2, 3))
  await fails('not_found', 'GET', `/api/orders/${id}`, undefined, ann)
  await fails('not_found', 'POST', `/api/orders/${id}/payments`, { type: 'pay', amount: 1, method: 'cash' }, ann)
  await fails('not_found', 'POST', '/api/orders', rent(g, 30, 31), ann)
  await fails('forbidden', 'POST', '/api/products', {}, ann)
  await fails('forbidden', 'GET', '/api/rewards', undefined, ann)
  assert.ok(!(await ok('GET', '/api/orders', undefined, ann)).items.length)
  const p = await ok('GET', `/api/products/${g}`, undefined, ann)
  assert.ok(!('cost' in p) && !('name' in p.bookings[0]) && !('order_id' in p.bookings[0]))
  assert.ok(!(await ok('GET', '/api/products', undefined, ann)).items.some((x: any) => 'cost' in x))
  customer = (await ok('POST', '/api/customers', { name: '安的客户' }, ann)).id
  const own = (await ok('POST', '/api/orders', rent(g, 30, 31), ann)).id
  await ok('POST', `/api/orders/${own}/payments`, { type: 'pay', amount: 100, method: 'cash' }, ann)
  await fails('forbidden', 'POST', `/api/orders/${own}/payments`, { type: 'refund', amount: 100, method: 'cash' }, ann)
  await fails('has_orders', 'DELETE', `/api/customers/${customer}`)
})

test('appointments move the customer forward and show in the calendar', async () => {
  await ok('POST', '/api/appointments', { customer_id: customer, type: 'fitting', date: today(), time: '14:30' })
  const c = await ok('GET', `/api/customers/${customer}`)
  assert.equal(c.stage, 'appointed')
  assert.ok((await ok('GET', `/api/calendar?from=${today()}&to=${D(1)}`)).events.some((e: any) => e.type === 'appointment' && e.id === customer && e.time === '14:30'))
  await ok('PATCH', `/api/appointments/${c.appointments[0].id}`, { status: 'done' })
  assert.equal((await ok('GET', `/api/customers/${customer}`)).stage, 'visited')
  await fails('invalid_field', 'POST', '/api/appointments', { customer_id: customer, type: 'fitting', date: today(), time: '25:00' })
})

test('photos and Excel', async () => {
  const g = await gown()
  const png = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='
  await ok('POST', `/api/products/${g}/photos`, { full: png, thumb: png })
  await fails('bad_image', 'POST', `/api/products/${g}/photos`, { full: 'PHN2Zz4=', thumb: png })
  const [photo] = (await ok('GET', `/api/products/${g}`)).photos
  assert.equal((await call('GET', `/api/photos/${photo}`)).raw.toString('base64'), png)
  assert.equal((await call('GET', `/api/photos/${photo}`, undefined, '')).status, 401)
  const wb = new ExcelJS.Workbook()
  await wb.xlsx.load((await call('GET', '/api/export')).raw as any)
  assert.deepEqual(wb.worksheets.map((w) => w.name), ['客户', '跟进记录', '客户关系', '商品', '订单', '收退款', '附加费用', '介绍奖励'])
})

test('data from version 1 is upgraded, with a copy kept first', () => {
  const old = mkdtempSync(join(tmpdir(), 'veilora-v1-'))
  const db = new DatabaseSync(join(old, 'veilora.db'))
  db.exec(MIGRATIONS[0])
  db.exec(`PRAGMA user_version=1; PRAGMA application_id=${APPLICATION_ID}; INSERT INTO customers (name,name_key,created_at,updated_at) VALUES ('旧客户','','','')`)
  db.close()
  const s = new Store(old)
  assert.equal(s.get('PRAGMA user_version')!.user_version, SCHEMA_VERSION)
  assert.equal(s.get('SELECT name FROM customers')!.name, '旧客户')
  assert.equal(s.all('SELECT * FROM orders').length, 0)
  s.close()
  assert.match(readdirSync(join(old, 'backups')).join(), /before-update\.db/)
  rmSync(old, { recursive: true, force: true })
})
