import type { SQLInputValue } from 'node:sqlite'
import type { User } from './auth.ts'
import type { Customers } from './customers.ts'
import type { Row, Store } from './db.ts'
import { rules, type Goods, type RentalRules } from './goods.ts'
import { nameSpan, pinyinQuery } from './pinyin.ts'
import { addDays, AppError, cents, count, dateField, idField, maskPhone, normalizePhone, now, obj, oneOf, str, today, type Obj } from './util.ts'

export const PAY_TYPES = ['pay', 'refund', 'deposit_in', 'deposit_out', 'deposit_keep'] as const
export const METHODS = ['cash', 'wechat', 'alipay', 'card', 'other'] as const
export const CHARGES = ['late', 'damage', 'cleaning', 'penalty', 'other'] as const
export const APPOINTMENTS = ['fitting', 'alteration', 'consult', 'other'] as const
export const ORDER_STATES = ['booked', 'out', 'settle', 'done', 'cancelled'] as const

/**
 * Money is kept in cents. Payments and charges are never edited or removed, only voided, and an
 * order's totals and status are always recomputed from them by `settle`.
 */
export class Orders {
  store: Store
  customers: Customers
  goods: Goods
  constructor(store: Store, customers: Customers, goods: Goods) {
    this.store = store
    this.customers = customers
    this.goods = goods
  }

  private load(u: User, id: number): Row {
    const o = this.store.get('SELECT o.*,c.name AS customer_name,c.owner_id,c.deleted_at FROM orders o JOIN customers c ON c.id=o.customer_id WHERE o.id=?', id)
    if (!o || !this.customers.canSee(u, o)) throw new AppError('not_found', 404)
    return o
  }
  private items = (id: number) => this.store.all('SELECT * FROM order_items WHERE order_id=? ORDER BY id', id)

  settle(id: number) {
    const o = this.store.get('SELECT * FROM orders WHERE id=?', id)!
    const items = this.items(id)
    const live = items.filter((i) => i.status !== 'cancelled' && i.status !== 'refunded')
    const goods = live.reduce((n, i) => n + i.price * i.qty, 0)
    // A discount never exceeds what is left, so returning goods cannot turn it into money owed to the customer.
    const net = goods - Math.min(o.discount, goods)
    const due = net + this.store.get('SELECT COALESCE(SUM(amount),0) n FROM charges WHERE order_id=? AND voided_at IS NULL', id)!.n
    const pay = Object.fromEntries(this.store.all('SELECT type,SUM(amount) n FROM payments WHERE order_id=? AND voided_at IS NULL GROUP BY type', id).map((r) => [r.type, r.n])) as Record<string, number>
    const p = (k: string) => pay[k] ?? 0
    const paid = p('pay') - p('refund') + p('deposit_keep')
    const held = p('deposit_in') - p('deposit_out') - p('deposit_keep')
    const status = o.cancelled_at ? 'cancelled' : live.some((i) => i.status === 'out') ? 'out' : live.some((i) => i.status === 'booked') ? 'booked' : paid === due && !held ? 'done' : 'settle'
    this.store.run('UPDATE orders SET due=?,paid=?,held=?,status=?,updated_at=?,version=version+1 WHERE id=?', due, paid, held, status, now(), id)
    this.reward({ ...o, status, due, paid }, net)
    return { due, paid, held, status }
  }

  /** Only the direct introducer earns a reward, once the introduced customer's order is paid in full. */
  private reward(o: Row, net: number) {
    const r = rules(this.store)
    const c = this.store.get('SELECT referrer_id FROM customers WHERE id=?', o.customer_id)!
    const old = this.store.get('SELECT * FROM rewards WHERE order_id=?', o.id)
    const earned = o.status !== 'cancelled' && net > 0 && o.paid >= o.due
    if (old) {
      const amount = old.mode === 'percent' && !old.paid_at ? Math.round((net * old.rate) / 100) : old.amount
      this.store.run('UPDATE rewards SET revoked_at=?,amount=? WHERE id=?', earned ? null : (old.revoked_at ?? now()), earned ? amount : old.amount, old.id)
      return
    }
    if (!earned || r.reward_mode === 'off' || !c.referrer_id) return
    if (r.first_only && this.store.get('SELECT 1 FROM rewards WHERE customer_id=? AND (revoked_at IS NULL OR paid_at IS NOT NULL)', o.customer_id)) return
    const amount = r.reward_mode === 'percent' ? Math.round((net * r.reward_value) / 100) : r.reward_value
    if (amount > 0) this.store.run('INSERT INTO rewards (order_id,customer_id,referrer_id,mode,rate,amount,created_at) VALUES (?,?,?,?,?,?,?)', o.id, o.customer_id, c.referrer_id, r.reward_mode, r.reward_value, amount, now())
  }

  private change<T>(u: User, id: number, action: string, body: unknown, fn: (o: Row, b: Obj) => T) {
    return this.store.tx(() => {
      const o = this.load(u, id)
      const b = body === undefined ? {} : obj(body)
      if (b.version !== undefined && b.version !== o.version) throw new AppError('changed_by_other', 409)
      fn(o, b)
      this.settle(id)
      this.store.audit(u.id, action, o.no)
      return { ok: true }
    })
  }

  private header(b: Obj, needDates: boolean) {
    const d = {
      event_date: dateField(b.event_date, 'event_date'), pickup_date: dateField(b.pickup_date, 'pickup_date'), return_date: dateField(b.return_date, 'return_date'),
      deposit: cents(b.deposit ?? 0, 'deposit'), discount: cents(b.discount ?? 0, 'discount'), notes: str(b.notes, 'notes', 2000),
    }
    if (needDates) {
      for (const f of ['pickup_date', 'return_date'] as const) if (!d[f]) throw new AppError('required_field', 400, { field: f })
      if (d.pickup_date! > d.return_date!) throw new AppError('bad_dates')
    }
    return d
  }

  private addItems(u: User, id: number, list: Obj[], h: { pickup_date: string | null; return_date: string | null }) {
    const r = rules(this.store)
    for (const x of list) {
      const p = this.goods.load(idField(x.product_id, 'product_id') ?? 0)
      const mode = oneOf(x.mode, ['rent', 'sale'] as const, 'mode')
      const qty = p.kind === 'single' ? 1 : count(x.qty ?? 1, 'qty', 1)
      const price = cents(x.price, 'price')
      if (p.state === 'retired' || !(mode === 'rent' ? p.rentable : p.sellable)) throw new AppError('not_offered', 409, { name: p.name })
      let from = null, to = null
      if (mode === 'rent') {
        from = addDays(h.pickup_date!, -r.before)
        to = addDays(h.return_date!, r.after)
        this.goods.requireFree(p, from, to, qty)
      } else {
        if (p.state === 'maintenance') throw new AppError('in_maintenance', 409, { name: p.name })
        this.goods.move(p, -qty, 'sale', u, id)
      }
      this.store.run("INSERT INTO order_items (order_id,product_id,mode,qty,price,status,block_from,block_to) VALUES (?,?,?,?,?,'booked',?,?)", id, p.id, mode, qty, price, from, to)
    }
  }

  private restock(u: User, item: Row, reason: string) {
    this.goods.move(this.goods.load(item.product_id), item.qty, reason, u, item.order_id)
  }

  private lines(b: Obj): Obj[] {
    if (!Array.isArray(b.items) || !b.items.length || b.items.length > 50) throw new AppError('no_items')
    return b.items.map(obj)
  }

  create(u: User, body: unknown) {
    return this.store.tx(() => {
      const b = obj(body)
      const c = this.customers.load(u, idField(b.customer_id, 'customer_id') ?? 0)
      const list = this.lines(b)
      const h = this.header(b, list.some((x) => x.mode === 'rent'))
      const day = today().replaceAll('-', '')
      const last = this.store.get('SELECT no FROM orders WHERE no LIKE ? ORDER BY id DESC LIMIT 1', `${day}-%`)?.no as string | undefined
      const no = `${day}-${String(Number(last?.slice(9) ?? 0) + 1).padStart(3, '0')}`
      const t = now()
      const id = this.store.run(`INSERT INTO orders (no,customer_id,event_date,pickup_date,return_date,deposit,discount,notes,created_by,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?)`,
        no, c.id, h.event_date, h.pickup_date, h.return_date, h.deposit, h.discount, h.notes, u.id, t, t).id
      this.addItems(u, id, list, h)
      this.settle(id)
      if (c.stage !== 'won') this.store.run("UPDATE customers SET stage='won',updated_at=?,version=version+1 WHERE id=?", t, c.id)
      this.store.audit(u.id, 'order.create', no)
      return { id }
    })
  }

  /** Free editing ends once anything has left the shop; later changes are recorded as separate steps. */
  update(u: User, id: number, body: unknown) {
    return this.change(u, id, 'order.update', body, (o, b) => {
      const items = this.items(id)
      if (o.cancelled_at || items.some((i) => i.status !== 'booked')) throw new AppError('order_locked', 409)
      if (b.version === undefined) throw new AppError('invalid_input')
      const list = this.lines(b)
      const h = this.header(b, list.some((x) => x.mode === 'rent'))
      for (const i of items) if (i.mode === 'sale') this.restock(u, i, 'order_edit')
      this.store.run('DELETE FROM order_items WHERE order_id=?', id)
      this.addItems(u, id, list, h)
      this.store.run('UPDATE orders SET event_date=?,pickup_date=?,return_date=?,deposit=?,discount=?,notes=? WHERE id=?', h.event_date, h.pickup_date, h.return_date, h.deposit, h.discount, h.notes, id)
    })
  }

  handover(u: User, id: number, body: unknown) {
    return this.change(u, id, 'order.handover', body, (o, b) => {
      const items = this.items(id).filter((i) => i.status === 'booked')
      if (!items.length || o.cancelled_at) throw new AppError('order_locked', 409)
      if (b.force !== true && (o.paid < o.due || o.held < o.deposit)) throw new AppError('unpaid', 409, { balance: Math.max(0, o.due - o.paid), deposit: Math.max(0, o.deposit - o.held) })
      const r = rules(this.store)
      for (const i of items) {
        const p = this.goods.load(i.product_id)
        if (p.state === 'maintenance') throw new AppError('in_maintenance', 409, { name: p.name })
        let from = i.block_from
        if (i.mode === 'rent') {
          // Collecting early takes the goods from today, which another customer may still be using.
          if (today() < o.pickup_date) this.goods.requireFree(p, today(), i.block_to, i.qty, id)
          const others = this.store.get("SELECT COALESCE(SUM(qty),0) n FROM order_items WHERE product_id=? AND mode='rent' AND status='out'", p.id)!.n
          if (others + i.qty > p.qty) throw new AppError('still_out', 409, { name: p.name })
          if (today() < from) from = today()
          if (today() > o.return_date) i.block_to = addDays(today(), r.after)
        }
        this.store.run('UPDATE order_items SET status=?,out_at=?,block_from=?,block_to=? WHERE id=?', i.mode === 'rent' ? 'out' : 'delivered', today(), from, i.block_to, i.id)
      }
    })
  }

  extend(u: User, id: number, body: unknown) {
    return this.change(u, id, 'order.extend', body, (o, b) => {
      const to = dateField(b.return_date, 'return_date')
      const items = this.items(id).filter((i) => i.mode === 'rent' && (i.status === 'out' || i.status === 'booked'))
      if (!items.length || o.cancelled_at) throw new AppError('order_locked', 409)
      if (!to || to < o.pickup_date) throw new AppError('bad_dates')
      const block = addDays(to, rules(this.store).after)
      for (const i of items) {
        this.goods.requireFree(this.goods.load(i.product_id), i.block_from, block, i.qty, id)
        this.store.run('UPDATE order_items SET block_to=? WHERE id=?', block, i.id)
      }
      this.store.run('UPDATE orders SET return_date=? WHERE id=?', to, id)
    })
  }

  takeBack(u: User, id: number, body: unknown) {
    return this.change(u, id, 'order.return', body, (_o, b) => {
      if (!Array.isArray(b.items) || !b.items.length) throw new AppError('no_items')
      const mine = new Map(this.items(id).map((i) => [i.id, i]))
      for (const x of b.items.map(obj)) {
        const i = mine.get(idField(x.id, 'id'))
        if (!i || i.status !== 'out') throw new AppError('order_locked', 409)
        const condition = oneOf(x.condition, ['good', 'dirty', 'damaged'] as const, 'condition')
        this.store.run("UPDATE order_items SET status='returned',returned_at=?,condition=?,return_note=?,block_to=? WHERE id=?",
          today(), condition, str(x.note, 'note', 500), addDays(today(), rules(this.store).after), i.id)
        if (x.maintenance === true) this.store.run("UPDATE products SET state='maintenance',updated_at=?,version=version+1 WHERE id=? AND kind='single'", now(), i.product_id)
      }
      for (const [type, amount] of [['late', b.late], ['damage', b.damage]] as const) if (amount) this.addCharge(u, id, type, cents(amount, 'amount'), '')
    })
  }

  private addCharge(u: User, id: number, type: string, amount: number, note: string) {
    if (!amount) throw new AppError('invalid_field', 400, { field: 'amount' })
    this.store.run('INSERT INTO charges (order_id,type,amount,note,user_id,created_at) VALUES (?,?,?,?,?,?)', id, type, amount, note, u.id, now())
  }
  charge(u: User, id: number, body: unknown) {
    return this.change(u, id, 'order.charge', body, (_o, b) => this.addCharge(u, id, oneOf(b.type, CHARGES, 'type'), cents(b.amount, 'amount'), str(b.note, 'note', 200)))
  }

  pay(u: User, id: number, body: unknown) {
    return this.change(u, id, 'order.pay', body, (o, b) => {
      const type = oneOf(b.type, PAY_TYPES, 'pay_type')
      const amount = cents(b.amount, 'amount')
      if (!amount) throw new AppError('invalid_field', 400, { field: 'amount' })
      if (type === 'refund' && u.role === 'sales') throw new AppError('forbidden', 403)
      const max = { pay: Infinity, deposit_in: Infinity, refund: o.paid, deposit_out: o.held, deposit_keep: Math.min(o.held, Math.max(0, o.due - o.paid)) }[type]
      if (amount > max) throw new AppError('amount_too_large', 400, { max: max / 100 })
      this.store.run('INSERT INTO payments (order_id,type,amount,method,note,user_id,created_at) VALUES (?,?,?,?,?,?,?)', id, type, amount,
        type === 'deposit_keep' ? 'other' : oneOf(b.method, METHODS, 'method'), str(b.note, 'note', 200), u.id, now())
    })
  }

  voidEntry(u: User, table: 'payments' | 'charges', entry: number) {
    const x = this.store.get(`SELECT * FROM ${table} WHERE id=? AND voided_at IS NULL`, entry)
    if (!x) throw new AppError('not_found', 404)
    return this.store.tx(() => {
      const o = this.load(u, x.order_id)
      this.store.run(`UPDATE ${table} SET voided_at=?,voided_by=? WHERE id=?`, now(), u.id, entry)
      const s = this.settle(o.id)
      if (s.held < 0 || s.paid < 0) throw new AppError('void_order')
      this.store.audit(u.id, 'order.void', o.no)
      return { ok: true }
    })
  }

  refundItem(u: User, id: number, itemId: number) {
    return this.change(u, id, 'order.sale_return', undefined, () => {
      const i = this.items(id).find((x) => x.id === itemId)
      if (!i || i.mode !== 'sale' || i.status !== 'delivered') throw new AppError('order_locked', 409)
      this.store.run("UPDATE order_items SET status='refunded',returned_at=? WHERE id=?", today(), i.id)
      this.restock(u, i, 'sale_return')
    })
  }

  cancel(u: User, id: number, body: unknown) {
    return this.change(u, id, 'order.cancel', body, (o, b) => {
      const items = this.items(id)
      if (o.cancelled_at || items.some((i) => i.status === 'out' || i.status === 'delivered' || i.status === 'returned')) throw new AppError('order_locked', 409)
      for (const i of items) if (i.mode === 'sale' && i.status === 'booked') this.restock(u, i, 'order_cancel')
      this.store.run("UPDATE order_items SET status='cancelled' WHERE order_id=? AND status='booked'", id)
      this.store.run('UPDATE orders SET cancelled_at=? WHERE id=?', now(), id)
      if (b.penalty) this.addCharge(u, id, 'penalty', cents(b.penalty, 'penalty'), '')
    })
  }

  list(u: User, q: Obj) {
    const w = ['1=1'], p: SQLInputValue[] = []
    if (u.role === 'sales') { w.push('c.owner_id=?'); p.push(u.id) }
    const text = str(q.q, 'q', 60)
    const digits = /^\+?\d+$/.test(normalizePhone(text)) ? normalizePhone(text) : ''
    const masked = u.role === 'sales' && this.store.setting('mask_phone', false)
    if (text) {
      const like = `%${text.replace(/[\\%_]/g, '\\$&')}%`
      const parts = ["o.no LIKE ? ESCAPE '\\'", "c.name LIKE ? ESCAPE '\\'",
        "EXISTS (SELECT 1 FROM order_items i JOIN products g ON g.id=i.product_id WHERE i.order_id=o.id AND (g.code LIKE ? ESCAPE '\\' OR g.name LIKE ? ESCAPE '\\'))"]
      p.push(like, like, like, like)
      if (digits) { parts.push('c.phone LIKE ?'); p.push(`%${digits}%`) }
      const py = pinyinQuery(text)
      if (/^[a-z]+$/.test(py)) { parts.push('pymatch(c.name_key,?)'); p.push(py) }
      w.push(`(${parts.join(' OR ')})`)
    }
    if (q.customer) { w.push('o.customer_id=?'); p.push(idField(q.customer, 'customer')) }
    if (q.status) { w.push('o.status=?'); p.push(oneOf(q.status, ORDER_STATES, 'status')) }
    if (q.show === 'unpaid') w.push('o.paid<>o.due')
    if (q.show === 'held') w.push('o.held>0')
    if (q.show === 'late') { w.push("o.status='out' AND o.return_date<?"); p.push(today()) }
    const where = w.join(' AND '), size = 30, page = Math.max(1, Math.floor(Number(q.page)) || 1)
    const order = ({ pickup: 'o.pickup_date IS NULL,o.pickup_date', return: 'o.return_date IS NULL,o.return_date' } as Record<string, string>)[String(q.sort)] ?? 'o.id DESC'
    return {
      total: this.store.get(`SELECT COUNT(*) n FROM orders o JOIN customers c ON c.id=o.customer_id WHERE ${where}`, ...p)!.n as number, page, size, today: today(),
      items: this.store.all(`SELECT o.id,o.no,o.status,o.pickup_date,o.return_date,o.event_date,o.due,o.paid,o.held,o.deposit,o.created_at,c.id AS customer_id,c.name AS customer_name,c.phone,
        (SELECT group_concat(g.name || CASE WHEN g.code<>'' THEN ' '||g.code ELSE '' END,'、') FROM order_items i JOIN products g ON g.id=i.product_id WHERE i.order_id=o.id) AS goods
        FROM orders o JOIN customers c ON c.id=o.customer_id WHERE ${where} ORDER BY ${order},o.id DESC LIMIT ? OFFSET ?`, ...p, size, (page - 1) * size)
        // The phone only comes along when it is the reason for the match.
        .map(({ phone, ...o }) => ({ ...o, span: nameSpan(o.customer_name, text), ...(digits && phone.includes(digits) && { phone: masked ? maskPhone(phone) : phone }) })),
    }
  }

  detail(u: User, id: number) {
    const { owner_id, deleted_at, ...o } = this.load(u, id)
    const entries = (table: string) => this.store.all(`SELECT x.*,u.name AS user_name FROM ${table} x LEFT JOIN users u ON u.id=x.user_id WHERE order_id=? ORDER BY x.id`, id)
    return {
      ...o, today: today(), late_fee: rules(this.store).late_fee,
      items: this.store.all(`SELECT i.*,p.name,p.code,p.size,p.kind,p.state AS product_state,(SELECT f.id FROM photos f WHERE f.product_id=p.id ORDER BY f.sort,f.id LIMIT 1) AS photo,
        (SELECT MIN(o2.pickup_date) FROM order_items i2 JOIN orders o2 ON o2.id=i2.order_id WHERE i.mode='rent' AND p.kind='single' AND i2.product_id=i.product_id
          AND i2.order_id<>i.order_id AND i2.status='booked' AND i2.block_from>=i.block_from) AS next_pickup
        FROM order_items i JOIN products p ON p.id=i.product_id WHERE i.order_id=? ORDER BY i.id`, id),
      payments: entries('payments'), charges: entries('charges'),
      reward: this.store.get('SELECT r.*,c.name AS referrer_name FROM rewards r JOIN customers c ON c.id=r.referrer_id WHERE r.order_id=?', id) ?? null,
    }
  }

  // ---- appointments ----
  appoint(u: User, body: unknown, id?: number) {
    this.store.tx(() => {
      const b = obj(body)
      const old = id ? this.store.get('SELECT * FROM appointments WHERE id=?', id) : undefined
      if (id && !old) throw new AppError('not_found', 404)
      const c = this.customers.load(u, old?.customer_id ?? idField(b.customer_id, 'customer_id') ?? 0)
      const x = { ...old, ...b } as Obj
      const date = dateField(x.date, 'date')
      if (!date) throw new AppError('required_field', 400, { field: 'date' })
      const time = str(x.time, 'time', 5)
      if (time && !/^([01]\d|2[0-3]):[0-5]\d$/.test(time)) throw new AppError('invalid_field', 400, { field: 'time' })
      const v = [oneOf(x.type, APPOINTMENTS, 'type'), date, time, str(x.note, 'note', 300), oneOf(x.status ?? 'booked', ['booked', 'done', 'cancelled'] as const, 'status')] as const
      if (old) this.store.run('UPDATE appointments SET type=?,date=?,time=?,note=?,status=? WHERE id=?', ...v, old.id)
      else this.store.run('INSERT INTO appointments (type,date,time,note,status,customer_id,user_id,created_at) VALUES (?,?,?,?,?,?,?,?)', ...v, c.id, u.id, now())
      // Move the customer forward only; an appointment never pulls back someone who already visited or ordered.
      const stage = v[4] === 'done' && ['new', 'following', 'appointed'].includes(c.stage) ? 'visited' : v[4] === 'booked' && ['new', 'following'].includes(c.stage) ? 'appointed' : null
      if (stage) this.store.run('UPDATE customers SET stage=?,updated_at=?,version=version+1 WHERE id=?', stage, now(), c.id)
    })
  }

  forCustomer(id: number) {
    return {
      orders: this.store.all('SELECT id,no,status,pickup_date,return_date,due,paid,held FROM orders WHERE customer_id=? ORDER BY id DESC', id),
      appointments: this.store.all('SELECT * FROM appointments WHERE customer_id=? ORDER BY date DESC,time DESC', id),
      rewards: this.store.all('SELECT r.*,c.name AS customer_name FROM rewards r JOIN customers c ON c.id=r.customer_id WHERE r.referrer_id=? ORDER BY r.id DESC', id),
    }
  }

  calendar(u: User, from: string, to: string) {
    const mine = u.role === 'sales' ? 'AND c.owner_id=?' : '', p: SQLInputValue[] = u.role === 'sales' ? [u.id] : []
    const orders = (type: string, col: string, states: string) => this.store.all(`SELECT o.id,c.name,o.${col} AS date,'${type}' AS type,1 AS is_order FROM orders o JOIN customers c ON c.id=o.customer_id
      WHERE o.status IN (${states}) AND o.${col} BETWEEN ? AND ? ${mine}
      AND EXISTS (SELECT 1 FROM order_items i WHERE i.order_id=o.id AND i.mode='rent') ORDER BY o.${col},o.id`, from, to, ...p)
    return [
      ...this.store.all(`SELECT c.id,c.name,a.date,a.time,a.type AS appointment,'appointment' AS type,c.stage FROM appointments a JOIN customers c ON c.id=a.customer_id
        WHERE a.status='booked' AND c.deleted_at IS NULL AND a.date BETWEEN ? AND ? ${mine} ORDER BY a.date,a.time`, from, to, ...p),
      ...orders('pickup', 'pickup_date', "'booked'"), ...orders('return', 'return_date', "'booked','out'"),
    ]
  }

  /** What the shop has to do: today's visits, handovers up to tomorrow, and everything due back or late. */
  tasks(u: User) {
    const all = this.calendar(u, '1900-01-01', addDays(today(), 1))
    const out = new Set(this.store.all("SELECT id FROM orders WHERE status='out'").map((o) => o.id))
    return all.filter((e) => (e.type === 'return' ? out.has(e.id) : e.type === 'pickup' || e.date <= today())).sort((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0))
  }

  rewards(q: Obj) {
    const w = ({ due: 'r.paid_at IS NULL AND r.revoked_at IS NULL', paid: 'r.paid_at IS NOT NULL AND r.revoked_at IS NULL', reclaim: 'r.paid_at IS NOT NULL AND r.revoked_at IS NOT NULL' } as Record<string, string>)[String(q.show)] ?? '1=1'
    return this.store.all(`SELECT r.*,a.name AS referrer_name,b.name AS customer_name,o.no FROM rewards r JOIN customers a ON a.id=r.referrer_id
      JOIN customers b ON b.id=r.customer_id JOIN orders o ON o.id=r.order_id WHERE ${w} ORDER BY r.id DESC LIMIT 500`)
  }
  payReward(u: User, id: number) {
    const r = this.store.run('UPDATE rewards SET paid_at=?,paid_by=? WHERE id=? AND paid_at IS NULL AND revoked_at IS NULL', now(), u.id, id)
    if (!r.changes) throw new AppError('not_found', 404)
    this.store.audit(u.id, 'reward.pay', String(id))
  }

  setRules(body: unknown) {
    const b = obj(body)
    const mode = oneOf(b.reward_mode, ['off', 'fixed', 'percent', 'points'] as const, 'reward_mode')
    const v = Number(b.reward_value)
    const value = mode === 'off' ? 0 : mode === 'fixed' ? cents(b.reward_value, 'reward_value') : v
    if (mode !== 'off' && (!(value > 0) || (mode === 'percent' && value > 100) || (mode === 'points' && !Number.isSafeInteger(value)))) throw new AppError('invalid_field', 400, { field: 'reward_value' })
    const r: RentalRules = { before: count(b.before, 'before', 0, 30), after: count(b.after, 'after', 0, 30), late_fee: cents(b.late_fee ?? 0, 'late_fee'), reward_mode: mode, reward_value: value, first_only: b.first_only !== false }
    this.store.setSetting('rental', r)
  }
}
