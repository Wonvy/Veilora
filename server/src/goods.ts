import type { SQLInputValue } from 'node:sqlite'
import type { User } from './auth.ts'
import type { Row, Store } from './db.ts'
import { nameKey, nameSpan, pinyinQuery } from './pinyin.ts'
import { addDays, AppError, cents, count, dateField, idField, imageType, now, obj, oneOf, str, today, type Obj } from './util.ts'

export const TYPES = ['gown', 'dress', 'suit', 'veil', 'jewelry', 'shoes', 'gloves', 'other'] as const
export const STATES = ['active', 'maintenance', 'retired'] as const
const FAR = '9999-12-31'
const MAX_PHOTOS = 6

export interface RentalRules { before: number; after: number; late_fee: number; reward_mode: 'off' | 'fixed' | 'percent' | 'points'; reward_value: number; first_only: boolean }
export const rules = (store: Store): RentalRules =>
  ({ before: 1, after: 2, late_fee: 0, reward_mode: 'off', reward_value: 0, first_only: true, ...store.setting('rental', {}) })

/** Bookings that hold goods. Something still out past its return date keeps holding them until it comes back. */
const HOLDS = `SELECT i.product_id,i.qty,i.order_id,i.status,i.block_from,
  CASE WHEN i.status='out' THEN max(i.block_to,?) ELSE i.block_to END AS block_to
  FROM order_items i WHERE i.mode='rent' AND i.status IN ('booked','out','returned')`

export class Goods {
  store: Store
  constructor(store: Store) {
    this.store = store
  }

  private holds(where: string, ...p: SQLInputValue[]) {
    return this.store.all(`SELECT * FROM (${HOLDS}) WHERE ${where}`, addDays(today(), rules(this.store).after), ...p)
  }

  /** Most units in use on any single day of the period, per product. */
  peaks(from: string, to: string, exceptOrder = 0, product = 0): Map<number, number> {
    const rows = this.holds('block_from<=? AND block_to>=? AND order_id<>? AND (?=0 OR product_id=?)', to, from, exceptOrder, product, product)
    const by = Map.groupBy(rows, (r) => r.product_id as number)
    return new Map([...by].map(([id, list]) => {
      // Usage only rises on a day when some booking starts, so checking those days is enough.
      const days = list.map((r) => (r.block_from > from ? r.block_from : from))
      return [id, Math.max(...days.map((d) => list.reduce((n, r) => (r.block_from <= d && r.block_to >= d ? n + r.qty : n), 0)))]
    }))
  }

  requireFree(p: Row, from: string, to: string, qty: number, exceptOrder = 0) {
    if (p.qty - (this.peaks(from, to, exceptOrder, p.id).get(p.id) ?? 0) >= qty) return
    const hit = this.holds('product_id=? AND block_from<=? AND block_to>=? AND order_id<>?', p.id, to, from, exceptOrder)[0]
    const no = hit && this.store.get('SELECT no FROM orders WHERE id=?', hit.order_id)!.no
    throw new AppError(hit ? 'not_available' : 'out_of_stock', 409, { name: p.name, no: no ?? '', from: hit?.block_from ?? '', to: hit?.block_to ?? '' })
  }

  /** Every stock change goes through here, is logged, and may never break an existing rental booking. */
  move(p: Row, delta: number, reason: string, user: User | null, orderId: number | null = null, note = '') {
    const left = p.qty + delta
    if (left < 0) throw new AppError('out_of_stock', 409, { name: p.name })
    if (delta < 0 && left < (this.peaks(today(), FAR, 0, p.id).get(p.id) ?? 0)) throw new AppError('has_bookings', 409, { name: p.name })
    this.store.run('UPDATE products SET qty=?,updated_at=? WHERE id=?', left, now(), p.id)
    this.store.run('INSERT INTO stock_moves (product_id,delta,reason,order_id,user_id,note,created_at) VALUES (?,?,?,?,?,?,?)', p.id, delta, reason, orderId, user?.id ?? null, note, now())
  }

  load(id: number): Row {
    const p = this.store.get('SELECT * FROM products WHERE id=?', id)
    if (!p) throw new AppError('not_found', 404)
    return p
  }

  private present(u: User, p: Row): Row {
    const { cost, name_key, ...rest } = p
    return u.role === 'sales' ? rest : { ...rest, cost }
  }

  list(u: User, q: Obj) {
    const w = ['1=1'], p: SQLInputValue[] = []
    const text = str(q.q, 'q', 60)
    if (text) {
      const like = `%${text.replace(/[\\%_]/g, '\\$&')}%`
      const parts = ["p.name LIKE ? ESCAPE '\\'", "p.code LIKE ? ESCAPE '\\'"]
      p.push(like, like)
      const py = pinyinQuery(text)
      if (py) { parts.push('pymatch(p.name_key,?)'); p.push(py) }
      w.push(`(${parts.join(' OR ')})`)
    }
    if (q.type) { w.push('p.type=?'); p.push(oneOf(q.type, TYPES, 'type')) }
    if (q.size) { w.push('p.size=? COLLATE NOCASE'); p.push(str(q.size, 'size', 20)) }
    if (q.use === 'rent') w.push('p.rentable=1')
    if (q.use === 'sale') w.push('p.sellable=1')
    if (q.low === '1') w.push("p.kind='stock' AND p.qty<=p.low_stock AND p.state='active'")
    if (q.state === 'sold') w.push("p.kind='single' AND p.qty=0")
    else if (q.state) { w.push('p.state=?'); p.push(oneOf(q.state, STATES, 'state')) }
    else w.push("p.state<>'retired' AND (p.qty>0 OR p.kind='stock')")
    let rows = this.store.all(`SELECT p.*,(SELECT id FROM photos f WHERE f.product_id=p.id ORDER BY f.sort,f.id LIMIT 1) AS photo
      FROM products p WHERE ${w.join(' AND ')} ORDER BY p.updated_at DESC,p.id DESC`, ...p)
    const from = dateField(q.from, 'from'), to = dateField(q.to, 'to') ?? from
    if (from && to) {
      if (from > to) throw new AppError('bad_dates')
      const r = rules(this.store)
      const peaks = this.peaks(addDays(from, -r.before), addDays(to, r.after), idField(q.except, 'except') ?? 0)
      rows = rows.map((x) => ({ ...x, free: Math.max(0, x.qty - (peaks.get(x.id) ?? 0)) }))
      if (q.free === '1') rows = rows.filter((x) => x.free > 0)
    }
    const size = 24, page = Math.max(1, Math.floor(Number(q.page)) || 1)
    return { total: rows.length, page, size, items: rows.slice((page - 1) * size, page * size).map((x) => ({ ...this.present(u, x), span: nameSpan(x.name, text) })) }
  }

  detail(u: User, id: number, canSee: (c: Row) => boolean) {
    return {
      ...this.present(u, this.load(id)),
      photos: this.store.all('SELECT id FROM photos WHERE product_id=? ORDER BY sort,id', id).map((f) => f.id),
      bookings: this.store.all(`SELECT i.qty,i.status,i.block_from,h.block_to,o.id AS order_id,o.no,o.pickup_date,o.return_date,c.name,c.owner_id
        FROM (${HOLDS}) h JOIN order_items i ON i.order_id=h.order_id AND i.product_id=h.product_id AND i.mode='rent' AND i.status=h.status AND i.block_from=h.block_from
        JOIN orders o ON o.id=i.order_id JOIN customers c ON c.id=o.customer_id
        WHERE i.product_id=? AND h.block_to>=? GROUP BY i.id ORDER BY i.block_from`, addDays(today(), rules(this.store).after), id, addDays(today(), -31))
        .map(({ owner_id, name, order_id, no, ...b }) => (canSee({ owner_id }) ? { ...b, name, order_id, no } : b)),
      moves: u.role === 'sales' ? [] : this.store.all(`SELECT m.*,u.name AS user_name,o.no FROM stock_moves m LEFT JOIN users u ON u.id=m.user_id
        LEFT JOIN orders o ON o.id=m.order_id WHERE m.product_id=? ORDER BY m.id DESC LIMIT 50`, id),
    }
  }

  private parse(body: unknown, old?: Row) {
    const b = { ...(old ?? {}), ...obj(body) } as Obj
    const kind = old?.kind ?? oneOf(b.kind, ['single', 'stock'] as const, 'kind')
    const d = {
      kind, type: oneOf(b.type, TYPES, 'type'), code: str(b.code, 'code', 30, kind === 'single') || null, name: str(b.name, 'name', 60, true),
      size: str(b.size, 'size', 20), color: str(b.color, 'color', 20), rentable: b.rentable ? 1 : 0, sellable: b.sellable ? 1 : 0,
      rent_price: cents(b.rent_price ?? 0, 'rent_price'), sale_price: cents(b.sale_price ?? 0, 'sale_price'), deposit: cents(b.deposit ?? 0, 'deposit'),
      cost: cents(b.cost ?? 0, 'cost'), low_stock: count(b.low_stock ?? 0, 'low_stock', 0), state: oneOf(b.state ?? 'active', STATES, 'state'), notes: str(b.notes, 'notes', 2000),
    }
    if (!d.rentable && !d.sellable) throw new AppError('no_use')
    return d
  }

  create(u: User, body: unknown) {
    return this.store.tx(() => {
      const d = this.parse(body)
      const t = now()
      const id = this.store.run(`INSERT INTO products (kind,type,code,name,name_key,size,color,rentable,sellable,rent_price,sale_price,deposit,cost,low_stock,state,notes,created_at,updated_at)
        VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)`, d.kind, d.type, d.code, d.name, nameKey(d.name), d.size, d.color, d.rentable, d.sellable,
        d.rent_price, d.sale_price, d.deposit, d.cost, d.low_stock, d.state, d.notes, t, t).id
      const qty = d.kind === 'single' ? 1 : count(obj(body).qty ?? 0, 'qty', 0)
      if (qty) this.move(this.load(id), qty, 'initial', u)
      this.store.audit(u.id, 'product.create', d.code ?? d.name)
      return { id }
    })
  }

  update(u: User, id: number, body: unknown) {
    return this.store.tx(() => {
      const old = this.load(id)
      if (obj(body).version !== old.version) throw new AppError('changed_by_other', 409)
      const d = this.parse(body, old)
      if (((d.state === 'retired' && old.state !== 'retired') || !d.rentable) && this.peaks(today(), FAR, 0, id).size) throw new AppError('has_bookings', 409, { name: old.name })
      this.store.run(`UPDATE products SET type=?,code=?,name=?,name_key=?,size=?,color=?,rentable=?,sellable=?,rent_price=?,sale_price=?,deposit=?,cost=?,
        low_stock=?,state=?,notes=?,updated_at=?,version=version+1 WHERE id=?`, d.type, d.code, d.name, nameKey(d.name), d.size, d.color, d.rentable, d.sellable,
        d.rent_price, d.sale_price, d.deposit, d.cost, d.low_stock, d.state, d.notes, now(), id)
      this.store.audit(u.id, 'product.update', d.code ?? d.name)
      return { id }
    })
  }

  adjust(u: User, id: number, body: unknown) {
    const b = obj(body)
    this.store.tx(() => {
      const p = this.load(id)
      if (p.kind !== 'stock') throw new AppError('invalid_input')
      const delta = Number(b.delta)
      if (!Number.isSafeInteger(delta) || !delta || Math.abs(delta) > 100000) throw new AppError('invalid_field', 400, { field: 'delta' })
      this.move(p, delta, 'adjust', u, null, str(b.note, 'note', 200))
    })
  }

  addPhoto(id: number, body: unknown) {
    const b = obj(body)
    this.load(id)
    const [full, thumb] = [b.full, b.thumb].map((x) => Buffer.from(typeof x === 'string' ? x : '', 'base64'))
    const mime = imageType(full)
    if (!mime || imageType(thumb) !== mime) throw new AppError('bad_image')
    if (full.length > 1500000 || thumb.length > 200000) throw new AppError('file_too_large', 413)
    if (this.store.get('SELECT COUNT(*) n FROM photos WHERE product_id=?', id)!.n >= MAX_PHOTOS) throw new AppError('too_many_photos', 400, { max: MAX_PHOTOS })
    this.store.run('INSERT INTO photos (product_id,mime,full,thumb,sort) VALUES (?,?,?,?,1)', id, mime, full, thumb)
    this.touch(id)
  }
  coverPhoto(photo: number) {
    const f = this.store.get('SELECT product_id FROM photos WHERE id=?', photo)
    if (!f) throw new AppError('not_found', 404)
    this.store.run('UPDATE photos SET sort=(id<>?) WHERE product_id=?', photo, f.product_id)
  }
  removePhoto(photo: number) {
    this.store.run('DELETE FROM photos WHERE id=?', photo)
  }
  private touch(id: number) {
    this.store.run('UPDATE products SET updated_at=? WHERE id=?', now(), id)
  }
}
