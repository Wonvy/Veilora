import assert from 'node:assert/strict'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, before, test } from 'node:test'
import { startServer, today } from './host.ts'

const dir = mkdtempSync(join(tmpdir(), 'veilora-roles-'))
const { app, store } = await startServer(dir)
const PW = 'test-only-password'
let owner = ''
async function call(method: string, url: string, payload?: any, cookie = owner) {
  const r = await app.inject({ method, url, payload, headers: { host: 'localhost:5210', ...(cookie && { cookie }) } })
  let json: any
  try { json = r.json() } catch { json = null }
  return { status: r.statusCode, json, cookie: String(r.headers['set-cookie'] ?? '').split(';')[0] }
}
const ok = async (...a: Parameters<typeof call>) => { const r = await call(...a); assert.equal(r.status, 200, `${a[0]} ${a[1]} ${JSON.stringify(r.json)}`); return r.json }
let n = 0
/** Someone in a new position with exactly these permissions, and what they take. */
async function person(...perms: string[]) {
  const name = `p${++n}`, { id: role } = await ok('POST', '/api/roles', { name: `岗位${n}`, perms })
  await ok('POST', '/api/users', { username: name, name, role_id: role, password: PW })
  const { cookie } = await call('POST', '/api/login', { username: name, password: PW })
  return { cookie, role, id: store.get('SELECT id FROM users WHERE username=?', name)!.id as number, get: (url: string) => call('GET', url, undefined, cookie) }
}
before(async () => { owner = (await call('POST', '/api/setup', { username: 'boss', name: '老板', password: PW })).cookie })
after(async () => { await app.close(); rmSync(dir, { recursive: true, force: true }) })

test('a position without permissions opens nothing but the account itself', async () => {
  const p = await person()
  const free = ['GET /api/boot', 'POST /api/login', 'POST /api/logout', 'POST /api/setup', 'GET /api/branding/logo', 'GET /api/languages/:code', 'GET /manifest.webmanifest', 'POST /api/me/password', 'POST /api/me/toured', 'GET /api/lan', 'PUT /api/me/avatar', 'DELETE /api/me/avatar', 'GET /api/avatars/:id']
  for (const r of app.routes.filter((r) => !free.includes(r))) {
    const [method, path] = r.split(' ')
    assert.equal((await call(method, path.replace(/:\w+/g, '1'), method === 'GET' ? undefined : {}, p.cookie)).status, 403, r)
  }
  const { json } = await p.get('/api/boot')
  assert.deepEqual([json.partners, json.users, json.user.perms, json.user.owner], [[], [], [], false])
})

test('accounts, positions and backups stay with the owner, whatever else is allowed', async () => {
  const { perms } = await ok('GET', '/api/roles')
  const p = await person(...perms.map((x: any) => x.key))
  for (const url of ['/api/users', '/api/roles', '/api/backups', '/api/remote', '/api/audit', '/api/settings', '/api/update']) assert.equal((await p.get(url)).status, 403, url)
  for (const url of ['/api/export', '/api/rewards', '/api/duplicates', '/api/commissions']) assert.equal((await p.get(url)).status, 200, url)
})

test('permissions bring along what they take, and a change counts at once', async () => {
  const p = await person('orders.edit')
  assert.deepEqual((await p.get('/api/boot')).json.user.perms, ['customers.view', 'products.view', 'orders.view', 'orders.edit'])
  assert.equal((await p.get('/api/orders')).status, 200)
  await ok('PATCH', `/api/roles/${p.role}`, { name: '改名', perms: ['products.view'] })
  assert.equal((await p.get('/api/orders')).status, 403)
  assert.equal((await p.get('/api/products')).status, 200)
  assert.equal((await p.get('/api/boot')).json.user.role_name, '改名')
})

test('positions: the owner’s is fixed, one in use stays, names are unique', async () => {
  const all = (await ok('GET', '/api/roles')).items, boss = all.find((r: any) => r.code === 'owner')
  assert.deepEqual(all.slice(0, 4).map((r: any) => r.code), ['owner', 'manager', 'sales', 'fitter'])
  assert.equal((await call('PATCH', `/api/roles/${boss.id}`, { name: 'x', perms: [] })).status, 403)
  assert.equal((await call('DELETE', `/api/roles/${boss.id}`)).status, 403)
  const p = await person()
  assert.equal((await call('DELETE', `/api/roles/${p.role}`)).json.code, 'role_in_use')
  assert.equal((await call('POST', '/api/roles', { name: '店长', perms: [] })).json.code, 'name_taken')
  assert.equal((await call('POST', '/api/roles', { name: '怪', perms: ['all'] })).status, 400)
  assert.equal((await call('POST', '/api/users', { username: 'z', name: 'z', role_id: 999, password: PW })).status, 400)
  assert.equal((await call('POST', '/api/users', { username: 'z', name: 'z', password: PW })).status, 400)
  await ok('PATCH', `/api/users/${p.id}`, { role_id: 4 })
  await ok('DELETE', `/api/roles/${p.role}`)
  const fitter = all.find((r: any) => r.code === 'fitter')
  await ok('PATCH', `/api/roles/${fitter.id}`, { name: '礼服师', perms: ['products.view'] })
  assert.equal(store.get('SELECT code FROM roles WHERE id=?', fitter.id)!.code, 'fitter')
  await ok('PATCH', `/api/roles/${fitter.id}`, { name: '造型师', perms: ['products.view'] })
  assert.equal(store.get('SELECT code FROM roles WHERE id=?', fitter.id)!.code, null)
})

test('what a position may not see is left out everywhere', async () => {
  const { id: gown } = await ok('POST', '/api/products', { kind: 'single', type: 'gown', code: 'A1', name: '鱼尾', rentable: true, rent_price: 100000, cost: 50000 })
  const { id: client } = await ok('POST', '/api/customers', { name: '林小满', phone: '13800009999' })
  const day = today(3)
  await ok('POST', '/api/orders', { customer_id: client, pickup_date: day, return_date: day, items: [{ product_id: gown, mode: 'rent', qty: 1, price: 100000 }] })

  // Products only: neither the cost nor who has booked the gown.
  const stock = await person('products.view'), seen = (await stock.get(`/api/products/${gown}`)).json
  assert.ok(!('cost' in seen))
  assert.equal(seen.bookings.length, 1)
  assert.ok(!JSON.stringify(seen).includes('林小满') && !('order_id' in seen.bookings[0]))

  // Clients without phone numbers: hidden, not to be revealed, and not to be guessed digit by digit.
  const desk = await person('customers.all', 'customers.edit')
  const c = (await desk.get(`/api/customers/${client}`)).json
  assert.ok(c.phone_masked && !c.phone.includes('13800009999'))
  assert.equal((await call('POST', `/api/customers/${client}/reveal`, {}, desk.cookie)).status, 403)
  const hits = async (q: string) => [(await desk.get(`/api/customers?q=${q}`)).json.total, (await desk.get(`/api/customers/lookup?q=${q}`)).json.length]
  assert.deepEqual(await hits('0999'), [0, 0])
  assert.deepEqual(await hits('13800009999'), [1, 1])
  // Saving something else leaves the hidden number alone.
  await ok('PATCH', `/api/customers/${client}`, { version: c.version, notes: '要改腰' }, desk.cookie)
  assert.equal(store.get('SELECT phone FROM customers WHERE id=?', client)!.phone, '13800009999')
  // No orders: not on the client's page and not in the calendar.
  assert.deepEqual(c.orders, [])
  const events = async (who: typeof desk) => (await who.get(`/api/calendar?from=${day}&to=${day}`)).json.events.map((e: any) => e.type)
  assert.deepEqual(await events(desk), [])
  const till = await person('customers.all', 'orders.edit')
  assert.deepEqual((await events(till)).sort(), ['pickup', 'return'])
  const order = (await till.get('/api/orders')).json.items[0]
  assert.equal((await till.get('/api/orders?q=0999')).json.total, 0)
  assert.equal((await call('POST', `/api/orders/${order.id}/payments`, { type: 'refund', amount: 1, method: 'cash' }, till.cookie)).status, 403)
})
