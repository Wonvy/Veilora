import ExcelJS from 'exceljs'
import type { User } from './auth.ts'
import { STAGES, type CustomerData, type Customers } from './customers.ts'
import type { Row, Store } from './db.ts'
import { AppError, normalizePhone, obj, oneOf, parseDate, str } from './util.ts'

export const FIELDS = ['name', 'phone', 'wechat', 'partner_name', 'wedding_date', 'source', 'referrer', 'category', 'tags', 'owner', 'stage', 'next_follow_at', 'notes'] as const
type Field = (typeof FIELDS)[number]
const TITLES: Record<Field, string> = {
  name: '客户姓名', phone: '手机号', wechat: '微信号', partner_name: '伴侣姓名', wedding_date: '婚期', source: '客户来源', referrer: '介绍人',
  category: '客户分类', tags: '标签', owner: '负责人', stage: '客户状态', next_follow_at: '下次跟进', notes: '备注',
}
const GUESS: Record<Field, RegExp> = {
  partner_name: /伴侣|配偶|新郎|爱人|partner|groom/i, referrer: /介绍人|推荐人|referr/i, owner: /负责|销售|顾问|跟单|owner|sales/i,
  name: /姓名|客户名|名字|新娘|^客户$|^name|customer/i, phone: /手机|电话|联系方式|phone|mobile|tel/i, wechat: /微信|wechat/i,
  wedding_date: /婚期|婚礼|结婚|wedding/i, source: /来源|渠道|source|channel/i, category: /分类|类别|category/i, tags: /标签|tag/i,
  stage: /状态|阶段|stage|status/i, next_follow_at: /下次|跟进|follow/i, notes: /备注|说明|note|remark/i,
}
const STAGE_NAMES: Record<string, string[]> = {
  new: ['新客资', '新客户', 'new'], following: ['跟进中', 'following', 'contacted'], appointed: ['已预约', '预约', 'appointed', 'appointment booked'],
  visited: ['已到店', '已试纱', '到店', 'visited'], won: ['已成交', '成交', '已定', 'won'], lost: ['已流失', '流失', '无效', 'lost'],
}
const MAX_ROWS = 5000

function cellText(v: ExcelJS.CellValue): string {
  if (v === null || v === undefined) return ''
  if (v instanceof Date) return Number.isNaN(+v) ? '' : v.toISOString().slice(0, 10)
  if (typeof v === 'object') {
    if ('richText' in v) return v.richText.map((r) => r.text).join('')
    if ('result' in v) return cellText(v.result as ExcelJS.CellValue)
    if ('text' in v) return cellText(v.text as ExcelJS.CellValue)
    return ''
  }
  return String(v).trim()
}

export function parseCsv(text: string): string[][] {
  const rows: string[][] = [[]]
  let cell = '', quoted = false
  const sep = (text.split('\n', 1)[0].match(/\t/g)?.length ?? 0) > 0 ? '\t' : ','
  for (let i = 0; i < text.length; i++) {
    const c = text[i]
    if (quoted) {
      if (c === '"' && text[i + 1] === '"') { cell += '"'; i++ }
      else if (c === '"') quoted = false
      else cell += c
    } else if (c === '"' && !cell) quoted = true
    else if (c === sep) { rows.at(-1)!.push(cell.trim()); cell = '' }
    else if (c === '\n') { rows.at(-1)!.push(cell.trim()); cell = ''; rows.push([]) }
    else if (c !== '\r') cell += c
  }
  rows.at(-1)!.push(cell.trim())
  return rows
}

/** Reads the first sheet; the first non-empty row is the header. */
export async function readSheet(data: Buffer) {
  let rows: string[][] = []
  if (data.subarray(0, 2).toString('latin1') === 'PK') {
    const wb = new ExcelJS.Workbook()
    try {
      await wb.xlsx.load(data as any)
    } catch {
      throw new AppError('bad_file')
    }
    const ws = wb.worksheets[0]
    if (!ws) throw new AppError('bad_file')
    ws.eachRow((row) => {
      const r: string[] = []
      for (let i = 1; i <= Math.min(row.cellCount, 60); i++) r.push(cellText(row.getCell(i).value))
      rows.push(r)
    })
  } else {
    // D0 CF 11 E0 is the old binary .xls container.
    if (data.readUInt8(0) === 0xd0 || data.includes(0)) throw new AppError('bad_file')
    let text: string
    try {
      text = new TextDecoder('utf-8', { fatal: true }).decode(data)
    } catch {
      text = new TextDecoder('gb18030').decode(data)
    }
    rows = parseCsv(text)
  }
  rows = rows.filter((r) => r.some(Boolean))
  if (rows.length < 2) throw new AppError('empty_file')
  if (rows.length - 1 > MAX_ROWS) throw new AppError('too_many_rows', 400, { max: MAX_ROWS })
  const headers = rows[0]
  const mapping: Partial<Record<Field, number>> = {}
  const used = new Set<number>()
  for (const f of Object.keys(GUESS) as Field[]) {
    const i = headers.findIndex((h, n) => !used.has(n) && GUESS[f].test(h.trim()))
    if (i >= 0) { mapping[f] = i; used.add(i) }
  }
  return { headers, rows: rows.slice(1), mapping }
}

interface Line { row: number; name: string; status: 'create' | 'merge' | 'skip' | 'error'; error?: string; warnings: string[] }

/** The preview is the real import inside a transaction that is rolled back, so the two can never disagree. */
export function importRows(store: Store, customers: Customers, u: User, body: unknown) {
  const b = obj(body)
  const map = obj(b.mapping) as Partial<Record<Field, number>>
  const strategy = oneOf(b.duplicates, ['skip', 'merge', 'create'] as const, 'duplicates')
  const rows = b.rows
  if (!Array.isArray(rows) || rows.length > MAX_ROWS || !rows.every(Array.isArray)) throw new AppError('invalid_input')
  if (typeof map.name !== 'number') throw new AppError('required_field', 400, { field: 'name' })
  const dry = b.dry_run !== false
  const lines: Line[] = []

  store.tx(() => {
    const sources = new Map(store.all('SELECT id,name FROM sources').map((s) => [s.name.toLowerCase(), s.id as number]))
    const labels = new Map(store.all('SELECT id,kind,name FROM labels').map((l) => [`${l.kind}:${l.name.toLowerCase()}`, l.id as number]))
    const label = (kind: string, name: string) => {
      const key = `${kind}:${name.toLowerCase()}`
      if (!labels.has(key)) labels.set(key, store.run('INSERT INTO labels (kind,name,color) VALUES (?,?,?)', kind, str(name, kind, 20), 'gray').id)
      return labels.get(key)!
    }
    const referralId = store.get('SELECT id FROM sources WHERE is_referral=1 AND active=1 ORDER BY sort LIMIT 1')?.id as number | undefined
    const later: { id: number; text: string; line: Line }[] = []

    rows.forEach((cells: unknown[], i) => {
      const cell = (f: Field) => (typeof map[f] === 'number' ? String(cells[map[f]] ?? '').trim() : '')
      const line: Line = { row: i + 2, name: cell('name'), status: 'create', warnings: [] }
      lines.push(line)
      try {
        const warn = (code: string) => line.warnings.push(code)
        const date = (f: Field) => {
          const d = parseDate(cell(f))
          if (cell(f) && !d) warn(`bad_date:${cell(f)}`)
          return d
        }
        const d: CustomerData = {
          name: str(cell('name'), 'name', 60, true), phone: normalizePhone(cell('phone')), wechat: str(cell('wechat'), 'wechat', 60),
          partner_name: str(cell('partner_name'), 'partner_name', 60), wedding_date: date('wedding_date'), next_follow_at: date('next_follow_at'),
          stage: 'new', source_id: null, referrer_id: null, owner_id: null, category_id: null, tag_ids: [], notes: str(cell('notes'), 'notes', 4000),
        }
        if (d.phone && !/^\+?\d{5,20}$/.test(d.phone)) throw new AppError('invalid_field', 400, { field: 'phone' })
        const stage = cell('stage').toLowerCase()
        const found = STAGES.find((s) => STAGE_NAMES[s].includes(stage))
        if (found) d.stage = found
        else if (stage) warn(`unknown_stage:${cell('stage')}`)
        if (cell('owner')) {
          const o = store.all('SELECT id FROM users WHERE active=1 AND (name=?1 OR username=?1)', cell('owner'))
          if (o.length === 1) d.owner_id = o[0].id
          else warn(`unknown_owner:${cell('owner')}`)
        }
        const source = cell('source')
        if (source) {
          if (!sources.has(source.toLowerCase()))
            sources.set(source.toLowerCase(), store.run('INSERT INTO sources (name,sort) VALUES (?,99)', str(source, 'source', 30)).id)
          d.source_id = sources.get(source.toLowerCase())!
        }
        if (cell('category')) d.category_id = label('category', cell('category'))
        d.tag_ids = [...new Set(cell('tags').split(/[,，、;；|]/).map((t) => t.trim()).filter(Boolean).map((t) => label('tag', t)))].slice(0, 30)

        const dup = d.phone ? store.get('SELECT * FROM customers WHERE phone=? AND deleted_at IS NULL ORDER BY id LIMIT 1', d.phone) : undefined
        if (dup && strategy === 'skip') { line.status = 'skip'; return }
        let id: number
        if (dup && strategy === 'merge') {
          line.status = 'merge'
          id = dup.id
          const merged = { ...d } as Row
          for (const k of Object.keys(d)) if (k !== 'tag_ids' && dup[k] !== null && dup[k] !== '') merged[k] = dup[k]
          if (d.notes && dup.notes && !dup.notes.includes(d.notes)) merged.notes = `${dup.notes}\n${d.notes}`
          const had = store.all('SELECT tag_id FROM customer_tags WHERE customer_id=?', id).map((t) => t.tag_id)
          merged.tag_ids = [...new Set([...had, ...d.tag_ids])]
          customers.save(id, merged as CustomerData)
          if (dup.referrer_id) return
        } else id = customers.insert(u, d)
        if (cell('referrer')) later.push({ id, text: cell('referrer'), line })
      } catch (e) {
        if (!(e instanceof AppError)) throw e
        line.status = 'error'
        line.error = `${e.code}:${e.details?.field ?? ''}`
      }
    })

    // Introducers may appear further down the same file, so they are linked once every row exists.
    for (const { id, text, line } of later) {
      const phone = normalizePhone(text)
      const hit = /^\+?\d{5,}$/.test(phone)
        ? store.all('SELECT id FROM customers WHERE phone=? AND deleted_at IS NULL AND id<>?', phone, id)
        : store.all('SELECT id FROM customers WHERE name=? AND deleted_at IS NULL AND id<>?', text, id)
      let ok = hit.length === 1 && !!referralId
      if (ok) try { customers.checkReferrer(id, hit[0].id) } catch { ok = false }
      if (ok) store.run('UPDATE customers SET referrer_id=?,source_id=? WHERE id=?', hit[0].id, referralId!, id)
      else {
        line.warnings.push(`unknown_referrer:${text}`)
        store.run("UPDATE customers SET notes=trim(notes||char(10)||?,char(10)) WHERE id=?", `介绍人：${text}`, id)
      }
    }
    if (!dry) store.audit(u.id, 'import', String(lines.filter((l) => l.status === 'create' || l.status === 'merge').length))
  }, dry)

  const count = (s: string) => lines.filter((l) => l.status === s).length
  return {
    create: count('create'), merge: count('merge'), skip: count('skip'), error: count('error'),
    lines: lines.filter((l) => l.status !== 'create' || l.warnings.length).slice(0, 500),
  }
}

function sheet(wb: ExcelJS.Workbook, name: string, columns: [string, string, number][], rows: Row[]) {
  const ws = wb.addWorksheet(name, { views: [{ state: 'frozen', ySplit: 1 }] })
  ws.columns = columns.map(([header, key, width]) => ({ header, key, width }))
  ws.getRow(1).font = { bold: true }
  ws.addRows(rows)
}

export async function template(): Promise<Buffer> {
  const wb = new ExcelJS.Workbook()
  sheet(wb, '客户', FIELDS.map((f) => [TITLES[f], f, 16]), [
    { name: '张小美', phone: '13800000001', wedding_date: '2027-05-01', source: '小红书', category: '重点客户', tags: '户外婚礼、需要改衣', stage: '跟进中' },
    { name: '李雪', phone: '13800000002', source: '老客介绍', referrer: '13800000001', stage: '新客资' },
  ])
  return Buffer.from(await wb.xlsx.writeBuffer())
}

const yuan = (n: number) => n / 100
const P_TYPE: Row = { gown: '婚纱', dress: '礼服', suit: '西装', veil: '头纱', jewelry: '首饰', shoes: '鞋', gloves: '手套', other: '其他' }
const P_STATE: Row = { active: '正常', maintenance: '维护中', retired: '已下架' }
const O_STATE: Row = { booked: '已预订', out: '已取走', settle: '待结清', done: '已完成', cancelled: '已取消' }
const PAY: Row = { pay: '收款', refund: '退款', deposit_in: '收押金', deposit_out: '退押金', deposit_keep: '押金抵扣' }
const METHOD: Row = { cash: '现金', wechat: '微信', alipay: '支付宝', card: '银行卡', other: '其他' }
const CHARGE: Row = { late: '逾期费', damage: '赔偿', cleaning: '清洗费', penalty: '违约金', other: '其他' }

export async function workbook(store: Store, customers: Customers): Promise<Buffer> {
  const wb = new ExcelJS.Workbook()
  const labels = new Map(store.all('SELECT id,name FROM labels').map((l) => [String(l.id), l.name]))
  const time = (s: string) => new Date(s).toLocaleString('sv-SE')
  sheet(wb, '客户', [...FIELDS.map((f): [string, string, number] => [TITLES[f], f, f === 'notes' ? 40 : 16]), ['介绍客户数', 'referral_count', 12], ['登记时间', 'created_at', 20]],
    customers.exportRows().map((c) => ({
      ...c, source: c.source_name, referrer: c.referrer_name, owner: c.owner_name, stage: STAGE_NAMES[c.stage][0],
      category: labels.get(String(c.category_id)), tags: c.tag_ids ? String(c.tag_ids).split(',').map((t) => labels.get(t)).join('、') : '',
      created_at: time(c.created_at),
    })))
  const channel: Row = { phone: '电话', wechat: '微信', visit: '到店', other: '其他' }
  sheet(wb, '跟进记录', [['客户姓名', 'customer', 16], ['手机号', 'phone', 16], ['方式', 'channel', 10], ['内容', 'content', 60], ['下次跟进', 'next_at', 14], ['跟进人', 'user', 14], ['时间', 'created_at', 20]],
    store.all(`SELECT c.name AS customer,c.phone,f.channel,f.content,f.next_at,u.name AS user,f.created_at FROM follow_ups f
      JOIN customers c ON c.id=f.customer_id LEFT JOIN users u ON u.id=f.user_id WHERE c.deleted_at IS NULL ORDER BY f.id`)
      .map((f) => ({ ...f, channel: channel[f.channel], created_at: time(f.created_at) })))
  const type: Row = { partner: '伴侣', family: '家人', friend: '朋友', bestie: '闺蜜', colleague: '同事', other: '其他' }
  sheet(wb, '客户关系', [['客户', 'a', 16], ['关系', 'type', 10], ['客户', 'b', 16], ['备注', 'note', 40]],
    store.all(`SELECT a.name AS a,b.name AS b,r.type,r.note FROM relations r JOIN customers a ON a.id=r.a_id JOIN customers b ON b.id=r.b_id
      WHERE a.deleted_at IS NULL AND b.deleted_at IS NULL ORDER BY r.id`).map((r) => ({ ...r, type: type[r.type] })))
  sheet(wb, '商品', [['编号', 'code', 14], ['名称', 'name', 20], ['类型', 'type', 10], ['尺码', 'size', 8], ['颜色', 'color', 10], ['库存', 'qty', 8], ['租金', 'rent_price', 10], ['售价', 'sale_price', 10], ['押金', 'deposit', 10], ['进价', 'cost', 10], ['状态', 'state', 10], ['备注', 'notes', 30]],
    store.all('SELECT * FROM products ORDER BY id').map((p) => ({ ...p, type: P_TYPE[p.type], state: p.kind === 'single' && !p.qty ? '已售出' : P_STATE[p.state],
      rent_price: yuan(p.rent_price), sale_price: yuan(p.sale_price), deposit: yuan(p.deposit), cost: yuan(p.cost) })))
  sheet(wb, '订单', [['订单号', 'no', 16], ['客户', 'customer', 14], ['手机号', 'phone', 16], ['商品', 'goods', 40], ['状态', 'status', 10], ['取纱日期', 'pickup_date', 12], ['归还日期', 'return_date', 12], ['应收', 'due', 10], ['已收', 'paid', 10], ['在押押金', 'held', 10], ['备注', 'notes', 30], ['下单时间', 'created_at', 20]],
    store.all(`SELECT o.*,c.name AS customer,c.phone,(SELECT group_concat(CASE i.mode WHEN 'rent' THEN '租 ' ELSE '购 ' END||p.name||' ×'||i.qty,'、') FROM order_items i
      JOIN products p ON p.id=i.product_id WHERE i.order_id=o.id) AS goods FROM orders o JOIN customers c ON c.id=o.customer_id ORDER BY o.id`)
      .map((o) => ({ ...o, status: O_STATE[o.status], due: yuan(o.due), paid: yuan(o.paid), held: yuan(o.held), created_at: time(o.created_at) })))
  const money: [string, string, number][] = [['订单号', 'no', 16], ['客户', 'customer', 14], ['类型', 'type', 12], ['金额', 'amount', 12], ['方式', 'method', 10], ['备注', 'note', 30], ['经手人', 'user', 14], ['时间', 'created_at', 20], ['已作废', 'voided', 8]]
  const entries = (table: string, names: Row) => store.all(`SELECT x.*,o.no,c.name AS customer,u.name AS user FROM ${table} x JOIN orders o ON o.id=x.order_id JOIN customers c ON c.id=o.customer_id
    LEFT JOIN users u ON u.id=x.user_id ORDER BY x.id`).map((x) => ({ ...x, type: names[x.type], method: METHOD[x.method] ?? '', amount: yuan(x.amount), created_at: time(x.created_at), voided: x.voided_at ? '是' : '' }))
  sheet(wb, '收退款', money, entries('payments', PAY))
  sheet(wb, '附加费用', money.filter(([, k]) => k !== 'method'), entries('charges', CHARGE))
  sheet(wb, '介绍奖励', [['介绍人', 'referrer', 14], ['新客户', 'customer', 14], ['订单号', 'no', 16], ['奖励', 'amount', 12], ['单位', 'unit', 8], ['状态', 'status', 16], ['时间', 'created_at', 20]],
    store.all(`SELECT r.*,a.name AS referrer,b.name AS customer,o.no FROM rewards r JOIN customers a ON a.id=r.referrer_id JOIN customers b ON b.id=r.customer_id JOIN orders o ON o.id=r.order_id ORDER BY r.id`)
      .map((r) => ({ ...r, amount: r.mode === 'points' ? r.amount : yuan(r.amount), unit: r.mode === 'points' ? '积分' : '元', created_at: time(r.created_at),
        status: r.revoked_at ? (r.paid_at ? '已撤销，需追回' : '已撤销') : r.paid_at ? '已发放' : '待发放' })))
  return Buffer.from(await wb.xlsx.writeBuffer())
}
