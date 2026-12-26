import type { SQLInputValue } from 'node:sqlite'
import type { User } from './auth.ts'
import type { Row, Store } from './db.ts'
import { nameKey, nameSpan, pinyinQuery } from './pinyin.ts'
import { AppError, dateField, idField, maskPhone, normalizePhone, now, obj, oneOf, str, today, type Obj } from './util.ts'

export const STAGES = ['new', 'following', 'appointed', 'visited', 'won', 'lost'] as const
export const RELATIONS = ['partner', 'family', 'friend', 'bestie', 'colleague', 'other'] as const
export const CHANNELS = ['phone', 'wechat', 'visit', 'other'] as const

const SELECT = `
  SELECT c.id,c.name,c.phone,c.wechat,c.partner_name,c.wedding_date,c.stage,c.source_id,c.referrer_id,c.owner_id,c.category_id,
    c.notes,c.next_follow_at,c.version,c.created_at,c.updated_at,c.deleted_at,
    s.name AS source_name, s.code AS source_code, r.name AS referrer_name, u.name AS owner_name,
    (SELECT COUNT(*) FROM customers x WHERE x.referrer_id=c.id AND x.deleted_at IS NULL) AS referral_count,
    (SELECT group_concat(tag_id) FROM customer_tags t WHERE t.customer_id=c.id) AS tag_ids
  FROM customers c LEFT JOIN sources s ON s.id=c.source_id LEFT JOIN customers r ON r.id=c.referrer_id
  LEFT JOIN users u ON u.id=c.owner_id`

export interface CustomerData {
  name: string; phone: string; wechat: string; partner_name: string; wedding_date: string | null
  stage: string; source_id: number | null; referrer_id: number | null; owner_id: number | null
  category_id: number | null; tag_ids: number[]; notes: string; next_follow_at: string | null
}

export class Customers {
  store: Store
  constructor(store: Store) {
    this.store = store
  }

  canSee(u: User, c: Row) {
    return u.role !== 'sales' || c.owner_id === u.id
  }
  private present(u: User, c: Row): Row {
    const masked = u.role === 'sales' && this.store.setting('mask_phone', false) && !!c.phone
    return { ...c, tag_ids: tagIds(c), phone: masked ? maskPhone(c.phone) : c.phone, phone_masked: masked }
  }

  /** Loads a customer this user may open, or fails the same way whether it is hidden or missing. */
  load(u: User, id: number, deleted = false): Row {
    const c = this.store.get(`${SELECT} WHERE c.id=?`, id)
    if (!c || !this.canSee(u, c) || (!!c.deleted_at && !deleted)) throw new AppError('not_found', 404)
    return c
  }

  private filter(u: User, q: Obj): { where: string; params: SQLInputValue[] } {
    const w: string[] = []
    const p: SQLInputValue[] = []
    w.push(q.deleted === '1' && u.role !== 'sales' ? 'c.deleted_at IS NOT NULL' : 'c.deleted_at IS NULL')
    if (u.role === 'sales') { w.push('c.owner_id=?'); p.push(u.id) }
    const text = str(q.q, 'q', 60)
    if (text) {
      const like = `%${text.replace(/[\\%_]/g, '\\$&')}%`
      const parts = ["c.name LIKE ? ESCAPE '\\'", "c.partner_name LIKE ? ESCAPE '\\'", "c.wechat LIKE ? ESCAPE '\\'"]
      p.push(like, like, like)
      const digits = normalizePhone(text)
      if (/^\+?\d+$/.test(digits)) { parts.push('c.phone LIKE ?'); p.push(`%${digits}%`) }
      const py = pinyinQuery(text)
      if (py) { parts.push('pymatch(c.name_key,?)', 'pymatch(c.partner_key,?)'); p.push(py, py) }
      w.push(`(${parts.join(' OR ')})`)
    }
    if (q.stage) { w.push('c.stage=?'); p.push(oneOf(q.stage, STAGES, 'stage')) }
    if (q.source) { w.push('c.source_id=?'); p.push(idField(q.source, 'source')) }
    if (q.owner === 'none') w.push('c.owner_id IS NULL')
    else if (q.owner) { w.push('c.owner_id=?'); p.push(idField(q.owner, 'owner')) }
    if (q.category) { w.push('c.category_id=?'); p.push(idField(q.category, 'category')) }
    for (const t of str(q.tags, 'tags', 200).split(',').filter(Boolean)) {
      w.push('EXISTS (SELECT 1 FROM customer_tags t WHERE t.customer_id=c.id AND t.tag_id=?)')
      p.push(idField(t, 'tags'))
    }
    if (q.due === '1') { w.push('c.next_follow_at<=?'); p.push(today()) }
    return { where: w.join(' AND '), params: p }
  }

  list(u: User, q: Obj) {
    const { where, params } = this.filter(u, q)
    const size = 30
    const page = Math.max(1, Math.floor(Number(q.page)) || 1)
    const sort = ({ wedding: 'c.wedding_date IS NULL, c.wedding_date', follow: 'c.next_follow_at IS NULL, c.next_follow_at',
      referrals: 'referral_count DESC', recent: 'c.updated_at DESC' } as Record<string, string>)[String(q.sort)] ?? 'c.updated_at DESC'
    const total = this.store.get(`SELECT COUNT(*) n FROM customers c WHERE ${where}`, ...params)!.n as number
    const items = this.store.all(`${SELECT} WHERE ${where} ORDER BY ${sort}, c.id DESC LIMIT ? OFFSET ?`, ...params, size, (page - 1) * size)
    return { total, page, size, items: items.map((c) => ({ ...this.present(u, c), ...spans(c, q.q) })) }
  }

  /** Everyone may attribute a referral to any customer, so this shows names of others' customers but masks phones. */
  lookup(u: User, text: string, mine = false) {
    const hit = (c: Row) => ({ ...brief(c), span: nameSpan(c.name, text) })
    if (mine) return this.list(u, { q: text }).items.slice(0, 12).map(hit)
    const all: User = { ...u, role: 'manager' }
    const { where, params } = this.filter(all, { q: text })
    // Phone fragments would let sales confirm hidden numbers digit by digit; require a whole number from them.
    if (u.role === 'sales' && /^\+?[\d\s-]+$/.test(text)) {
      return this.store.all(`${SELECT} WHERE c.deleted_at IS NULL AND ((c.phone=? AND c.phone<>'') OR (c.owner_id=? AND c.phone LIKE ?)) LIMIT 12`,
        normalizePhone(text), u.id, `%${normalizePhone(text)}%`).map(hit)
    }
    return this.store.all(`${SELECT} WHERE ${where} ORDER BY c.updated_at DESC LIMIT 12`, ...params).map(hit)
  }

  detail(u: User, id: number) {
    const c = this.load(u, id, u.role !== 'sales')
    const see = (r: Row) => ({ ...r, owner_id: undefined, open: this.canSee(u, r) })
    return {
      ...this.present(u, c),
      follow_ups: this.store.all(`SELECT f.*,u.name AS user_name FROM follow_ups f LEFT JOIN users u ON u.id=f.user_id
        WHERE customer_id=? ORDER BY f.id DESC`, id),
      relations: this.store.all(`SELECT r.id,r.type,r.note,c.id AS customer_id,c.name,c.stage,c.owner_id FROM relations r
        JOIN customers c ON c.id=CASE WHEN r.a_id=?1 THEN r.b_id ELSE r.a_id END
        WHERE (r.a_id=?1 OR r.b_id=?1) AND c.deleted_at IS NULL ORDER BY r.id`, id).map(see),
      referrals: this.store.all(`SELECT id AS customer_id,name,stage,created_at,owner_id FROM customers
        WHERE referrer_id=? AND deleted_at IS NULL ORDER BY id DESC`, id).map(see),
      referrer_open: c.referrer_id ? this.canSee(u, this.store.get('SELECT owner_id FROM customers WHERE id=?', c.referrer_id)!) : false,
    }
  }

  parse(u: User, input: unknown, old?: Row): CustomerData {
    const b = { ...(old ? { ...old, tag_ids: tagIds(old) } : {}), ...obj(input) } as Obj
    const tags = b.tag_ids ?? []
    if (!Array.isArray(tags) || tags.length > 30) throw new AppError('invalid_field', 400, { field: 'tag_ids' })
    const d: CustomerData = {
      name: str(b.name, 'name', 60, true),
      phone: normalizePhone(str(b.phone, 'phone', 30)),
      wechat: str(b.wechat, 'wechat', 60),
      partner_name: str(b.partner_name, 'partner_name', 60),
      wedding_date: dateField(b.wedding_date, 'wedding_date'),
      stage: oneOf(b.stage ?? 'new', STAGES, 'stage'),
      source_id: idField(b.source_id, 'source_id'),
      referrer_id: idField(b.referrer_id, 'referrer_id'),
      owner_id: u.role === 'sales' ? u.id : idField(b.owner_id, 'owner_id'),
      category_id: idField(b.category_id, 'category_id'),
      tag_ids: [...new Set(tags.map((t) => idField(t, 'tag_ids')!))],
      notes: str(b.notes, 'notes', 5000),
      next_follow_at: dateField(b.next_follow_at, 'next_follow_at'),
    }
    if (d.phone && !/^\+?\d{5,20}$/.test(d.phone)) throw new AppError('invalid_field', 400, { field: 'phone' })
    const label = (id: number | null, kind: string) => {
      if (id && !this.store.get('SELECT 1 FROM labels WHERE id=? AND kind=?', id, kind)) throw new AppError('invalid_field', 400, { field: kind })
    }
    label(d.category_id, 'category')
    d.tag_ids.forEach((t) => label(t, 'tag'))
    const src = d.source_id ? this.store.get('SELECT * FROM sources WHERE id=?', d.source_id) : null
    if (d.source_id && !src) throw new AppError('invalid_field', 400, { field: 'source_id' })
    if (src?.is_referral) {
      if (!d.referrer_id) throw new AppError('required_field', 400, { field: 'referrer_id' })
    } else d.referrer_id = null
    if (d.referrer_id && d.referrer_id !== old?.referrer_id) this.checkReferrer(old?.id ?? null, d.referrer_id)
    if (d.owner_id && d.owner_id !== old?.owner_id && !this.store.get('SELECT 1 FROM users WHERE id=? AND active=1', d.owner_id))
      throw new AppError('invalid_field', 400, { field: 'owner_id' })
    return d
  }

  /** The chain of introductions must stay a tree: nobody introduces themselves, directly or through others. */
  checkReferrer(id: number | null, referrerId: number) {
    const chain = this.store.all(`WITH RECURSIVE up(id) AS (SELECT ? UNION SELECT c.referrer_id FROM customers c JOIN up ON c.id=up.id
      WHERE c.referrer_id IS NOT NULL) SELECT id FROM up`, referrerId)
    if (id && chain.some((r) => r.id === id)) throw new AppError('referrer_loop')
    if (!this.store.get('SELECT 1 FROM customers WHERE id=? AND deleted_at IS NULL', referrerId))
      throw new AppError('invalid_field', 400, { field: 'referrer_id' })
  }

  private checkDuplicate(u: User, phone: string, self: number | null, allow: boolean) {
    if (!phone) return
    const d = this.store.get(`${SELECT} WHERE c.phone=? AND c.id<>? AND c.deleted_at IS NULL`, phone, self ?? 0)
    if (!d || (allow && u.role !== 'sales')) return
    throw new AppError('duplicate_phone', 409, {
      name: d.name, owner: d.owner_name ?? '', id: this.canSee(u, d) ? d.id : null, can_override: u.role !== 'sales',
    })
  }

  insert(u: User, d: CustomerData): number {
    const t = now()
    const id = this.store.run(`INSERT INTO customers (name,name_key,phone,wechat,partner_name,partner_key,wedding_date,stage,source_id,
      referrer_id,owner_id,category_id,notes,next_follow_at,created_by,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)`,
      d.name, nameKey(d.name), d.phone, d.wechat, d.partner_name, nameKey(d.partner_name), d.wedding_date, d.stage, d.source_id,
      d.referrer_id, d.owner_id, d.category_id, d.notes, d.next_follow_at, u.id, t, t).id
    this.setTags(id, d.tag_ids)
    return id
  }

  private setTags(id: number, tags: number[]) {
    this.store.run('DELETE FROM customer_tags WHERE customer_id=?', id)
    for (const t of tags) this.store.run('INSERT INTO customer_tags VALUES (?,?)', id, t)
  }

  save(id: number, d: CustomerData) {
    this.store.run(`UPDATE customers SET name=?,name_key=?,phone=?,wechat=?,partner_name=?,partner_key=?,wedding_date=?,stage=?,
      source_id=?,referrer_id=?,owner_id=?,category_id=?,notes=?,next_follow_at=?,updated_at=?,version=version+1 WHERE id=?`,
      d.name, nameKey(d.name), d.phone, d.wechat, d.partner_name, nameKey(d.partner_name), d.wedding_date, d.stage, d.source_id,
      d.referrer_id, d.owner_id, d.category_id, d.notes, d.next_follow_at, now(), id)
    this.setTags(id, d.tag_ids)
  }

  create(u: User, body: unknown) {
    return this.store.tx(() => {
      const d = this.parse(u, body)
      this.checkDuplicate(u, d.phone, null, obj(body).allow_duplicate === true)
      const id = this.insert(u, d)
      this.store.audit(u.id, 'customer.create', d.name)
      return { id }
    })
  }

  update(u: User, id: number, body: unknown) {
    return this.store.tx(() => {
      const old = this.load(u, id)
      if (obj(body).version !== old.version) throw new AppError('changed_by_other', 409)
      const d = this.parse(u, body, old)
      if (d.phone !== old.phone) this.checkDuplicate(u, d.phone, id, obj(body).allow_duplicate === true)
      this.save(id, d)
      this.store.audit(u.id, 'customer.update', d.name)
      return { id }
    })
  }

  remove(u: User, id: number, deleted: boolean) {
    const c = this.load(u, id, true)
    if (deleted && this.store.get("SELECT 1 FROM orders WHERE customer_id=? AND (status IN ('booked','out','settle') OR paid<>due OR held<>0)", id)) throw new AppError('has_orders', 409)
    this.store.run('UPDATE customers SET deleted_at=?,updated_at=?,version=version+1 WHERE id=?', deleted ? now() : null, now(), id)
    this.store.audit(u.id, deleted ? 'customer.delete' : 'customer.restore', c.name)
  }

  reveal(u: User, id: number) {
    const c = this.load(u, id)
    if (u.role === 'sales') this.store.audit(u.id, 'customer.reveal', c.name)
    return { phone: c.phone }
  }

  follow(u: User, id: number, body: unknown) {
    const b = obj(body)
    return this.store.tx(() => {
      const c = this.load(u, id)
      const next = dateField(b.next_at, 'next_at')
      const stage = b.stage ? oneOf(b.stage, STAGES, 'stage') : c.stage
      this.store.run('INSERT INTO follow_ups (customer_id,user_id,channel,content,next_at,created_at) VALUES (?,?,?,?,?,?)',
        id, u.id, oneOf(b.channel, CHANNELS, 'channel'), str(b.content, 'content', 2000, true), next, now())
      this.store.run('UPDATE customers SET next_follow_at=?,stage=?,updated_at=?,version=version+1 WHERE id=?', next, stage, now(), id)
    })
  }

  relate(u: User, id: number, body: unknown) {
    const b = obj(body)
    const other = idField(b.customer_id, 'customer_id')
    this.load(u, id)
    if (!other || other === id || !this.store.get('SELECT 1 FROM customers WHERE id=? AND deleted_at IS NULL', other))
      throw new AppError('invalid_field', 400, { field: 'customer_id' })
    this.store.run(`INSERT INTO relations (a_id,b_id,type,note,created_at) VALUES (?,?,?,?,?)
      ON CONFLICT(a_id,b_id,type) DO UPDATE SET note=excluded.note`,
      Math.min(id, other), Math.max(id, other), oneOf(b.type, RELATIONS, 'type'), str(b.note, 'note', 200), now())
  }

  unrelate(u: User, relationId: number) {
    const r = this.store.get('SELECT * FROM relations WHERE id=?', relationId)
    const mine = r && this.store.all('SELECT owner_id FROM customers WHERE id IN (?,?)', r.a_id, r.b_id).some((c) => this.canSee(u, c))
    if (!mine) throw new AppError('not_found', 404)
    this.store.run('DELETE FROM relations WHERE id=?', relationId)
  }

  /** Whole network, or the part within two steps of one customer. Sales get their customers plus direct neighbours. */
  graph(u: User, focus: number | null) {
    if (focus) this.load(u, focus)
    const people = new Map(this.store.all(`SELECT c.id,c.name,c.stage,c.owner_id,
      (SELECT COUNT(*) FROM customers x WHERE x.referrer_id=c.id AND x.deleted_at IS NULL) AS referrals,
      (SELECT COUNT(*) FROM customers x WHERE x.referrer_id=c.id AND x.deleted_at IS NULL AND x.stage='won') AS won
      FROM customers c WHERE c.deleted_at IS NULL`).map((c) => [c.id as number, c]))
    let edges = [
      ...[...this.store.all('SELECT id AS b,referrer_id AS a FROM customers WHERE referrer_id IS NOT NULL')].map((e) => ({ a: e.a, b: e.b, type: 'referral' })),
      ...this.store.all('SELECT a_id AS a,b_id AS b,type FROM relations').map((e) => ({ a: e.a, b: e.b, type: e.type })),
    ].filter((e) => {
      const a = people.get(e.a), b = people.get(e.b)
      return a && b && (this.canSee(u, a) || this.canSee(u, b))
    })
    if (focus) {
      let near = new Set([focus])
      for (let i = 0; i < 2; i++) near = new Set([...near, ...edges.filter((e) => near.has(e.a) || near.has(e.b)).flatMap((e) => [e.a, e.b])])
      edges = edges.filter((e) => near.has(e.a) && near.has(e.b))
    }
    const ids = new Set<number>(edges.flatMap((e) => [e.a, e.b]))
    if (focus) ids.add(focus)
    const max = 600
    const kept = [...ids].map((id) => people.get(id)!).sort((x, y) => (y.id === focus ? 1 : 0) - (x.id === focus ? 1 : 0) || y.referrals - x.referrals).slice(0, max)
    const keptIds = new Set(kept.map((c) => c.id))
    return {
      truncated: ids.size > max,
      nodes: kept.map((c) => {
        const open = this.canSee(u, c)
        return { id: c.id, name: c.name, open, stage: open ? c.stage : null, referrals: open ? c.referrals : 0, won: open ? c.won : 0 }
      }),
      edges: edges.filter((e) => keptIds.has(e.a) && keptIds.has(e.b)),
    }
  }

  home(u: User) {
    const { where, params } = this.filter(u, {})
    const pick = (cond: string, order: string, limit: number, ...p: SQLInputValue[]) =>
      this.store.all(`${SELECT} WHERE ${where} AND ${cond} ORDER BY ${order} LIMIT ${limit}`, ...params, ...p).map((c) => this.present(u, c))
    return {
      today: today(),
      due: pick('c.next_follow_at<=?', 'c.next_follow_at', 50, today()),
      weddings: pick("c.wedding_date BETWEEN ? AND ? AND c.stage<>'lost'", 'c.wedding_date', 20, today(), today(45)),
      recent: pick('1=1', 'c.created_at DESC, c.id DESC', 8),
    }
  }

  calendar(u: User, from: string | null, to: string | null) {
    if (!from || !to || Date.parse(to) - Date.parse(from) > 62 * 86400000) throw new AppError('invalid_input')
    const { where, params } = this.filter(u, {})
    const q = (type: string, col: string) => this.store.all(`SELECT c.id,c.name,c.stage,c.${col} AS date,'${type}' AS type
      FROM customers c WHERE ${where} AND c.${col} BETWEEN ? AND ? ORDER BY c.${col},c.id`, ...params, from, to)
    return { today: today(), events: [...q('follow', 'next_follow_at'), ...q('wedding', 'wedding_date')] }
  }

  exportRows() {
    return this.store.all(`${SELECT} WHERE c.deleted_at IS NULL ORDER BY c.id`)
  }
}

const tagIds = (c: Row): number[] => (c.tag_ids ? String(c.tag_ids).split(',').map(Number) : [])
/** Where a pinyin search matched; plain text matches are found by the page itself. */
const spans = (c: Row, q: unknown) => (typeof q === 'string' && q ? { span: nameSpan(c.name, q), partner_span: nameSpan(c.partner_name, q) } : {})
const brief = (c: Row) => ({ id: c.id, name: c.name, phone: maskPhone(c.phone), wedding_date: c.wedding_date })
