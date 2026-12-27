import { money } from './goods'
import { date, periodLabel, t } from './i18n'

/** What one person of a partner shop is owed, to show to them on paper or as a picture. */
export interface Slip { title: string; sub: string; heads: string[]; rows: string[][]; counts: string; total: string }
export function slip(rows: any[], show: string, month: string): Slip {
  const counted = rows.filter((r) => show === 'reclaim' || (!r.revoked_at && !r.skipped_at)), n = (kind: string) => counted.filter((r) => r.kind === kind).length
  const state = show === 'all' ? '' : t(show === 'reclaim' ? 'reward.show_reclaim' : `commission.show_${show}`)
  const leads = n('lead'), deals = n('deal')
  return {
    title: `${rows[0].partner_name} · ${rows[0].staff_name}`,
    sub: [t('slip.title'), periodLabel(month), state].filter(Boolean).join(' · '),
    heads: ['', t('slip.client'), t('f.phone'), t('slip.day'), t('slip.kind'), t('slip.goods'), t('slip.amount')],
    rows: counted.map((r, i) => [String(i + 1), r.customer_name, r.customer_phone, date(r.day), t(`commission.${r.kind}`), r.goods ?? '', r.amount === null ? t('slip.open') : money(r.amount)]),
    counts: t('commission.counts', { leads, deals }),
    total: money(counted.reduce((a, r) => a + (r.amount ?? 0), 0)),
  }
}

const FONT = '"Microsoft YaHei UI", "Microsoft YaHei", "PingFang SC", system-ui, sans-serif'
/** Draws the slip as a table. Twice the size, so that it stays sharp when a chat shrinks it. */
export function draw(s: Slip, shop: string): Promise<Blob> {
  const canvas = document.createElement('canvas'), g = canvas.getContext('2d')!
  const font = (size: number, bold = false) => (g.font = `${bold ? 600 : 400} ${size}px ${FONT}`)
  const wrap = (text: string, room: number) => {
    const out = ['']
    for (const c of text) { if (out.at(-1) && g.measureText(out.at(-1) + c).width > room) out.push(''); out[out.length - 1] += c }
    return out
  }
  const PAD = 28, GAP = 24, LINE = 22, MOST = 210, last = s.heads.length - 1
  font(15, true)
  const cells = s.rows.map((r) => r.map((x) => wrap(x, MOST)))
  const cols = s.heads.map((h, i) => Math.ceil(Math.max(g.measureText(h).width, ...cells.flatMap((r) => r[i].map((x) => g.measureText(x).width)))))
  const used = cols.map((w) => w > 0)
  font(22, true)
  const title = g.measureText(s.title).width
  font(14)
  const inner = Math.max(title, g.measureText(s.sub).width + g.measureText(shop).width + 40, g.measureText(s.counts).width + 200, cols.reduce((a, w, i) => a + (used[i] ? w + GAP : 0), -GAP))
  const tall = cells.map((r) => Math.max(...r.map((x) => x.length)) * LINE + 16)
  const width = Math.ceil(inner + PAD * 2), top = 104, height = top + 38 + tall.reduce((a, h) => a + h, 0) + 64
  const scale = Math.min(2, 16000 / height)
  canvas.width = width * scale; canvas.height = height * scale
  g.scale(scale, scale)
  const box = (color: string, x: number, y: number, w: number, h: number) => { g.fillStyle = color; g.fillRect(x, y, w, h) }
  const write = (text: string, x: number, y: number, color = '#23211f', right = false) => { g.fillStyle = color; g.textAlign = right ? 'right' : 'left'; g.textBaseline = 'middle'; g.fillText(text, x, y) }
  box('#fff', 0, 0, width, height)
  font(22, true); write(s.title, PAD, 40)
  font(14); write(s.sub, PAD, 74, '#605c56'); write(shop, width - PAD, 74, '#605c56', true)
  // Spare width goes to the amounts, which stand at the right edge.
  const row = (texts: string[][], y: number, h: number, color?: string) => {
    let x = PAD
    texts.forEach((lines, i) => {
      if (!used[i]) return
      const from = y + (h - lines.length * LINE) / 2 + LINE / 2
      font(i === last || i === 1 ? 15 : 14, (i === last || i === 1) && !color)
      lines.forEach((text, j) => write(text, i === last ? width - PAD : x, from + j * LINE, color ?? (i ? undefined : '#8a8782'), i === last))
      x += cols[i] + GAP
    })
  }
  box('#f0efed', PAD - 12, top, width - (PAD - 12) * 2, 38)
  row(s.heads.map((h) => [h]), top, 38, '#605c56')
  let y = top + 38
  cells.forEach((r, i) => { row(r, y, tall[i]); y += tall[i]; box('#e2e0dc', PAD - 12, y - 1, width - (PAD - 12) * 2, 1) })
  font(14); write(s.counts, PAD, y + 34, '#605c56')
  font(20, true); write(s.total, width - PAD, y + 34, undefined, true)
  const w = g.measureText(s.total).width
  font(14); write(t('commission.total'), width - PAD - w - 10, y + 35, '#605c56', true)
  return new Promise((done, fail) => canvas.toBlob((b) => (b ? done(b) : fail(new Error('canvas'))), 'image/png'))
}

/** False where the browser does not allow it: pictures reach the clipboard only on https or this computer. */
export async function copyImage(image: Promise<Blob>) {
  try { await navigator.clipboard.write([new ClipboardItem({ 'image/png': image })]); return true } catch { return false }
}
