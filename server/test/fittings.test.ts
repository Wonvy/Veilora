import assert from 'node:assert/strict'
import { existsSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, before, test } from 'node:test'
import ExcelJS from 'exceljs'
import { startServer, today } from './host.ts'

const dir = mkdtempSync(join(tmpdir(), 'veilora-fittings-'))
const { app, store } = await startServer(dir)
const PW = 'test-only-password'
let owner = ''
async function call(method: string, url: string, payload?: any, cookie = owner) {
  const r = await app.inject({ method, url, payload, headers: { host: 'localhost:5210', ...(cookie && { cookie }), ...(Buffer.isBuffer(payload) && { 'content-type': 'application/octet-stream' }) } })
  let json: any
  try { json = r.json() } catch { json = null }
  return { status: r.statusCode, json, raw: r.rawPayload, cookie: String(r.headers['set-cookie'] ?? '').split(';')[0] }
}
const ok = async (...a: Parameters<typeof call>) => { const r = await call(...a); assert.equal(r.status, 200, `${a[0]} ${a[1]} ${JSON.stringify(r.json)}`); return r.json }
const who: Record<string, { id: number; cookie: string }> = {}
async function person(name: string, role: string) {
  const role_id = store.get('SELECT id FROM roles WHERE code=?', role)!.id
  await ok('POST', '/api/users', { username: name, name, role_id, password: PW })
  who[name] = { id: store.get('SELECT id FROM users WHERE username=?', name)!.id as number, cookie: (await call('POST', '/api/login', { username: name, password: PW })).cookie }
}
const TEAM = ['若男', '夏梦', '梦婷', '周周']
const counts = () => Object.fromEntries(store.all('SELECT u.name,t.count FROM turns t JOIN users u ON u.id=t.user_id ORDER BY t.sort').map((x) => [x.name, x.count]))
const setCounts = (...n: number[]) => ok('PUT', '/api/turns', { items: TEAM.map((x, i) => ({ user_id: who[x].id, count: n[i] })) })
const add = (b: any, cookie = who.YOYO.cookie) => ok('POST', '/api/fittings', { date: today(3), name: '客人', assign: 'turn', ...b }, cookie)
const change = async (id: number, b: any, cookie = owner) => call('PATCH', `/api/fittings/${id}`, { version: store.get('SELECT version FROM fittings WHERE id=?', id)!.version, ...b }, cookie)

before(async () => {
  owner = (await call('POST', '/api/setup', { username: 'boss', name: '子淇', password: PW })).cookie
  for (const x of TEAM) await person(x, 'fitter')
  await person('YOYO', 'inviter')
})
after(async () => { await app.close(); rmSync(dir, { recursive: true, force: true }) })

test('the one with the fewest clients is next, and equal counts follow the order', async () => {
  await setCounts(3, 3, 2, 3)
  assert.equal((await add({})).stylist, '梦婷')
  assert.equal((await add({})).stylist, '若男')
  assert.deepEqual(counts(), { 若男: 4, 夏梦: 3, 梦婷: 3, 周周: 3 })
})

test('once everyone has had ten, ten are taken off and the rest stays', async () => {
  await setCounts(11, 12, 9, 11)
  assert.equal((await add({})).stylist, '梦婷')
  assert.deepEqual(counts(), { 若男: 1, 夏梦: 2, 梦婷: 0, 周周: 1 })
})

test('whoever is busy, off or passed over keeps the count and is next the time after', async () => {
  await setCounts(0, 1, 2, 3)
  const date = today(9)
  assert.equal((await add({ date, time: '14:00' })).stylist, '若男')
  await setCounts(0, 1, 2, 3)
  assert.equal((await add({ date, time: '14:30' })).stylist, '夏梦', 'half an hour later 若男 is still busy')
  assert.equal((await add({ date, time: '16:00' })).stylist, '若男')
  await setCounts(0, 1, 2, 3)
  await ok('PUT', '/api/turns/off', { user_id: who.若男.id, date: today(10), off: true })
  assert.equal((await add({ date: today(10) })).stylist, '夏梦')
  await setCounts(0, 1, 2, 3)
  assert.equal((await add({ date: today(11), skip: [who.若男.id] })).stylist, '夏梦')
  assert.equal((await call('POST', '/api/fittings', { date: today(11), name: 'x', assign: 'turn', skip: TEAM.map((x) => who[x].id) })).json.code, 'no_one_free')
})

test("a stylist's own client is no turn, and one who comes another day is not a second one", async () => {
  await setCounts(1, 1, 1, 1)
  await add({ assign: 'person', stylist_id: who.周周.id }, who.周周.cookie)
  assert.deepEqual(counts(), { 若男: 1, 夏梦: 1, 梦婷: 1, 周周: 1 })
  const { id } = await add({})
  assert.equal(counts().若男, 2)
  assert.equal((await change(id, { result: 'noshow' })).status, 200)
  assert.equal(counts().若男, 2)
  const moved = await change(id, { date: today(20) })
  assert.deepEqual([moved.json.stylist, counts().若男], ['若男', 2])
  assert.equal(store.get('SELECT result FROM fittings WHERE id=?', id)!.result, 'booked')
  await change(id, { stylist_id: who.夏梦.id })
  assert.deepEqual([counts().若男, counts().夏梦], [1, 2], 'the turn goes along when two swap')
  await change(id, { result: 'cancelled' })
  assert.equal(counts().夏梦, 1)
  await change(id, { result: 'booked' })
  await ok('DELETE', `/api/fittings/${id}`)
  assert.equal(counts().夏梦, 1)
})

test('stylists see their days, and no numbers of clients others entered', async () => {
  await setCounts(5, 5, 0, 5)
  const { id } = await add({ name: '洪大静', phone: '13812345678', date: today(1), time: '下午', note: '初选' })
  const mine = (await ok('GET', '/api/fittings/mine', undefined, who.梦婷.cookie)).items.find((f: any) => f.id === id)
  assert.deepEqual([mine.time, mine.seen, mine.phone], ['pm', 0, '138****5678'])
  await ok('POST', `/api/fittings/${id}/seen`, {}, who.梦婷.cookie)
  assert.equal(store.get('SELECT seen FROM fittings WHERE id=?', id)!.seen, 1)
  assert.equal((await ok('GET', '/api/fittings/mine', undefined, who.YOYO.cookie)).items.find((f: any) => f.id === id).phone, '13812345678')
  const find = async (q: string, cookie = who.梦婷.cookie) => (await ok('GET', `/api/fittings?q=${encodeURIComponent(q)}`, undefined, cookie)).items.map((f: any) => f.id)
  assert.deepEqual([await find('5678'), await find('13812345678'), await find('hdj')], [[], [id], [id]])
  // One tap for the result does not touch the hidden number.
  assert.equal((await change(id, { result: 'tried' }, who.梦婷.cookie)).status, 200)
  assert.deepEqual({ ...store.get('SELECT phone,result FROM fittings WHERE id=?', id)! }, { phone: '13812345678', result: 'tried' })
  assert.equal((await call('PATCH', `/api/fittings/${id}`, { version: 1, note: 'x' }, who.梦婷.cookie)).json.code, 'changed_by_other')
  assert.equal((await ok('GET', '/api/fittings/before?phone=13812345678')).stylist, '梦婷')
  assert.equal((await call('DELETE', `/api/fittings/${id}`, undefined, who.梦婷.cookie)).status, 403)
  assert.equal((await call('PUT', '/api/turns', { items: [] }, who.梦婷.cookie)).status, 403)
  const events = (await ok('GET', `/api/calendar?from=${today()}&to=${today(5)}`, undefined, who.梦婷.cookie)).events
  assert.ok(events.some((e: any) => e.id === id && e.type === 'fitting' && e.stylist === '梦婷'))
})

test('a row may be only a note, but not empty, and nothing becomes a client by itself', async () => {
  await ok('POST', '/api/fittings', { date: today(), note: '万豪拍视频' })
  assert.equal((await call('POST', '/api/fittings', { date: today() })).json.code, 'required_field')
  assert.equal((await call('POST', '/api/fittings', { date: today(), name: 'x', time: '25:00' })).json.code, 'invalid_field')
  assert.equal(store.get('SELECT COUNT(*) AS n FROM customers')!.n, 0)
})

test("the shop's own table is read with its merged days, words and colors", async () => {
  const wb = new ExcelJS.Workbook(), ws = wb.addWorksheet('Sheet1')
  const green = 'FFCCE8CF'
  ws.addRow(['2025.12月份屿稀试纱表'])
  ws.addRow(['时间', '日期', '姓名', '电话', '婚期', '渠道', '试纱时间', '报备人', '备注'])
  ws.addRow(['12月1日', '周一', '吴玲玲', '', '2027.1.1', '', '12:00', '梦婷', '定款'])
  ws.addRow(['', '', '洪大静', 13800000009, '未定', '小红书', new Date(Date.UTC(1899, 11, 30, 10, 30)), 'YOYO', '二次进店'])
  ws.addRow(['', '', '', '', '', '', '', '', '小妤和子淇老师万豪拍视频'])
  ws.addRow(['12月3日', '周三', '叶梨', '', '27.1.17', '', '晚上', '西西', '丽水 163/90'])
  ws.addRow(['', '', '钱晨微', '', '明年春天', '', '再约', '若男', ''])
  ws.getCell('G4').numFmt = 'h:mm'
  ws.mergeCells('A3:A5')
  ws.eachRow((r) => r.eachCell({ includeEmpty: true }, (c) => { c.fill = { type: 'pattern', pattern: 'solid', fgColor: { argb: green } } }))
  ws.getCell('C6').fill = { type: 'pattern', pattern: 'solid', fgColor: { argb: 'FFF5B4BE' } }
  ws.getCell('C7').fill = { type: 'pattern', pattern: 'solid', fgColor: { argb: 'FF9BC2E6' } }
  const file = Buffer.from(await wb.xlsx.writeBuffer())
  const before = store.get('SELECT COUNT(*) AS n FROM fittings')!.n as number
  assert.deepEqual(await ok('POST', '/api/fittings/import', file), { create: 5, skip: 0, unknown: ['西西'] })
  assert.equal(store.get('SELECT COUNT(*) AS n FROM fittings')!.n, before, 'the preview changes nothing')
  await ok('POST', '/api/fittings/import?go=1', file)
  assert.equal((await ok('POST', '/api/fittings/import?go=1', file)).skip, 5)
  const { items } = await ok('GET', '/api/fittings?month=2025-12')
  assert.deepEqual(items.map((f: any) => [f.date.slice(8), f.time, f.name, f.wedding_date, f.wedding_tbd, f.reporter ?? f.reporter_name, f.stylist, f.note, f.result]), [
    ['01', '10:30', '洪大静', null, 1, 'YOYO', null, '二次进店', 'done'],
    ['01', '12:00', '吴玲玲', '2027-01-01', 0, '梦婷', '梦婷', '定款', 'done'],
    ['01', '', '', null, 0, '', null, '小妤和子淇老师万豪拍视频', 'done'],
    ['03', 'eve', '叶梨', '2027-01-17', 0, '西西', null, '丽水 163/90', 'tried'],
    ['03', '', '钱晨微', null, 0, '若男', '若男', '婚期：明年春天 时间：再约', 'left'],
  ])
  assert.equal((await call('POST', '/api/fittings/import', Buffer.from('nothing'))).json.code, 'bad_file')
  const out = new ExcelJS.Workbook()
  await out.xlsx.load((await call('GET', '/api/fittings/export?month=2025-12')).raw as any)
  assert.deepEqual([...(out.worksheets[0].getRow(5).values as any[])].slice(1), ['2025-12-03', '周三', '叶梨', undefined, '2027-01-17', undefined, '晚上', '西西', undefined, '丽水 163/90', 'C单（试纱未订）'])
})

test('a copy says where it came from, and both sides then live on their own', async () => {
  const { id: customer } = await ok('POST', '/api/customers', { name: '林一', phone: '13911112222', stage: 'new' })
  const made = await add({ name: '林一', customer_id: customer, assign: 'person' }, owner)
  const row = () => ({ ...store.get('SELECT phone,customer_id,from_id FROM fittings WHERE id=?', made.id)! })
  assert.deepEqual(row(), { phone: '13911112222', customer_id: customer, from_id: null })
  await change(made.id, { phone: '13900000000' })
  assert.equal(store.get('SELECT phone FROM customers WHERE id=?', customer)!.phone, '13911112222')
  const again = await add({ name: '林一', from_id: made.id, assign: 'person' })
  const { items } = await ok('GET', `/api/fittings?q=${encodeURIComponent('林一')}`)
  const f = (id: number) => items.find((x: any) => x.id === id)
  assert.deepEqual([f(again.id).from_date, f(made.id).customer_name], [today(3), '林一'])
  // Those who do not see clients cannot copy from one, nor learn a name through one.
  assert.equal((await call('POST', '/api/fittings', { date: today(), name: 'x', customer_id: customer }, who.YOYO.cookie)).status, 404)
  assert.equal((await ok('GET', `/api/fittings?q=${encodeURIComponent('林一')}`, undefined, who.YOYO.cookie)).items.find((x: any) => x.id === made.id).customer_name, null)
  const { id: client } = await ok('POST', '/api/customers', { name: '叶梨', stage: 'new', from_fitting_id: again.id })
  assert.equal((await ok('GET', `/api/customers/${client}`)).from_date, today(3))
  await ok('DELETE', `/api/fittings/${again.id}`)
  assert.equal((await ok('GET', `/api/customers/${client}`)).from_date, null)
})

test('staff change their own picture and the owner anyone’s', async () => {
  const png = Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 13, 10, 26, 10]), Buffer.alloc(50)])
  await ok('PUT', '/api/me/avatar', png, who.夏梦.cookie)
  assert.equal((await call('PUT', `/api/users/${who.若男.id}/avatar`, png, who.夏梦.cookie)).status, 403)
  await ok('PUT', `/api/users/${who.若男.id}/avatar`, png)
  assert.deepEqual(Object.keys((await ok('GET', '/api/boot', undefined, who.YOYO.cookie)).avatars), [String(who.若男.id), String(who.夏梦.id)])
  assert.deepEqual((await call('GET', `/api/avatars/${who.夏梦.id}`, undefined, who.YOYO.cookie)).raw, png)
  assert.equal((await call('PUT', '/api/me/avatar', Buffer.from('<svg/>'), who.夏梦.cookie)).json.code, 'bad_image')
  assert.equal((await call('PUT', '/api/me/avatar', Buffer.concat([png, Buffer.alloc(200_000)]), who.夏梦.cookie)).status, 413)
  await ok('DELETE', '/api/me/avatar', undefined, who.夏梦.cookie)
  assert.equal((await call('GET', `/api/avatars/${who.夏梦.id}`)).status, 404)
})

const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64').toString('base64')
const until = async (done: () => boolean) => { for (let i = 0; i < 100 && !done(); i++) await new Promise((r) => setTimeout(r, 50)); assert.ok(done()) }

test('sizes are saved field by field, offered again next time, and hidden from those without the right', async () => {
  const { id } = await add({ name: '量体', phone: '13700007777', assign: 'person', stylist_id: who.若男.id })
  const url = `/api/fittings/${id}`, fitter = who.若男.cookie
  await ok('PATCH', `${url}/sizes`, { height: '163.25' }, fitter)
  await ok('PATCH', `${url}/sizes`, { weight: 90, note: '左肩略低' }, fitter)
  const { sizes } = await ok('GET', url, undefined, fitter)
  assert.deepEqual([sizes.height, sizes.weight, sizes.bust, sizes.note], [163.3, 90, null, '左肩略低'])
  for (const bad of ['abc', 0, 900]) assert.equal((await call('PATCH', `${url}/sizes`, { waist: bad }, fitter)).status, 400)
  const next = await add({ name: '量体', phone: '13700007777', assign: 'person' })
  const seen = await ok('GET', `/api/fittings/${next.id}`, undefined, fitter)
  assert.deepEqual([seen.sizes, seen.before.height], [null, 163.3])
  assert.equal((await call('PATCH', `${url}/sizes`, { height: 1 }, who.YOYO.cookie)).status, 403)
  const plain = await ok('GET', url, undefined, who.YOYO.cookie)
  assert.deepEqual(Object.keys(plain), ['item'])
  await ok('PATCH', `${url}/sizes`, { height: '', weight: null, note: '' }, fitter)
  assert.equal(store.get('SELECT COUNT(*) AS n FROM sizes')!.n, 0)
})

test('photos are files, copied once to the second place, and kept while a backup needs them', async () => {
  const { id } = await add({ name: '拍照', assign: 'person' }), fitter = who.若男.cookie
  const here = join(dir, 'photos'), usb = mkdtempSync(join(tmpdir(), 'veilora-usb-')), there = join(usb, 'veilora-photos')
  try {
    const shoot = () => ok('POST', `/api/fittings/${id}/photos`, { full: PNG, thumb: PNG }, fitter)
    await shoot(); await shoot()
    assert.equal(readdirSync(here).length, 4)
    const { photos } = await ok('GET', `/api/fittings/${id}`, undefined, fitter)
    assert.equal(photos.length, 2)
    for (const size of ['', '?size=full']) assert.deepEqual((await call('GET', `/api/fittings/photos/${photos[0].id}${size}`, undefined, fitter)).raw, Buffer.from(PNG, 'base64'))
    for (const [m, u] of [['GET', `/api/fittings/photos/${photos[0].id}`], ['DELETE', `/api/fittings/photos/${photos[0].id}`], ['POST', `/api/fittings/${id}/photos`]]) assert.equal((await call(m, u, m === 'POST' ? {} : undefined, who.YOYO.cookie)).status, 403)
    assert.equal((await call('DELETE', `/api/fittings/photos/${photos[0].id}`, undefined, who.夏梦.cookie)).status, 403, 'not theirs')
    assert.equal((await call('POST', `/api/fittings/${id}/photos`, { full: 'bm8=', thumb: PNG }, fitter)).json.code, 'bad_image')

    writeFileSync(join(here, 'mine.jpg'), 'x')
    await ok('PUT', '/api/backups/config', { hours: 24, keep: 3, excel: false, dir: usb })
    await until(() => existsSync(there) && readdirSync(there).length === 4)
    await ok('POST', '/api/backups')
    const backup = readdirSync(join(dir, 'backups')).filter((n) => n.endsWith('.db')).sort().at(-1)!
    await ok('DELETE', `/api/fittings/photos/${photos[0].id}`, undefined, fitter)
    await ok('POST', '/api/backups')
    assert.equal(readdirSync(here).length, 5, 'the first backup still needs it')
    // A new host: the pictures come back from the second place.
    for (const n of readdirSync(here)) if (n !== 'mine.jpg') rmSync(join(here, n))
    assert.equal((await ok('GET', '/api/backups')).photos.missing, 1)
    await ok('POST', `/api/backups/${backup}/restore`)
    owner = (await call('POST', '/api/login', { username: 'boss', password: PW })).cookie
    await until(() => readdirSync(here).length === 5)
    assert.equal((await ok('GET', `/api/fittings/${id}`)).photos.length, 2)
    await ok('DELETE', `/api/fittings/${id}`)
    for (let i = 0; i < 4; i++) await ok('POST', '/api/backups')
    assert.deepEqual(readdirSync(here), ['mine.jpg'], 'gone with the last backup that knew them, and nothing else')
    await until(() => readdirSync(there).length === 0)
    const s = (await ok('GET', '/api/backups')).photos
    assert.deepEqual([s.count, s.missing, s.error], [0, 0, ''])
  } finally { rmSync(usb, { recursive: true, force: true }) }
})
