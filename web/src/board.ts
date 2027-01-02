import { computed, reactive, watch, type Ref } from 'vue'
import type { Column } from './components/Columns.vue'
import { money } from './goods'
import { locale, monthLabel, monthShort, t, yearLabel } from './i18n'
import { app, sourceName, stageName } from './store'

/** How each chart is drawn, remembered on this device and used for printing too. */
export const looks = reactive({ added: 'bars', money: 'bars', sources: 'bars' })
try {
  const kept = JSON.parse(localStorage.getItem('charts') ?? '{}')
  for (const k of ['added', 'money'] as const) if (kept?.[k] === 'line') looks[k] = 'line'
  if (kept?.sources === 'pie') looks.sources = 'pie'
} catch { /* the usual look */ }
watch(looks, () => localStorage.setItem('charts', JSON.stringify(looks)))

/** Everything the dashboard shows, worked out from what the server counted. Read the charts only once `data` is there. */
export function useBoard(data: Ref<any>) {
  const year = computed(() => String(data.value?.year ?? ''))
  const thisYear = computed(() => String(data.value?.today ?? '').slice(0, 4))
  const current = computed(() => year.value === thisYear.value)
  /** Every year since the first client, including quiet ones, so the years are evenly spaced. */
  const years = computed(() => {
    const d = data.value
    if (!d) return []
    const known = [...d.years, ...d.order_years].map((y: any) => Number(y.year)).concat(Number(thisYear.value))
    const from = Math.min(...known), to = Math.max(...known)
    return Array.from({ length: to - from + 1 }, (_, i) => String(from + i))
  })

  const people = (query: Record<string, string>) => ({ path: '/customers', query })
  const bills = (month: string) => ({ path: '/orders', query: { month, show: 'live' } })
  const n = (rows: any[], month: string, key = 'n') => rows.find((r) => r.month === month)?.[key] ?? 0
  const sum = (rows: any[], key: string) => rows.filter((r) => r.month.startsWith(year.value)).reduce((a, r) => a + r[key], 0)
  const count = (v: number) => t('board.people', { n: v })
  const plain = (v: number) => String(v)
  const compact = (cents: number) => { const o = { notation: 'compact', maximumFractionDigits: 1 } as const; try { return new Intl.NumberFormat(locale.value, o).format(cents / 100) } catch { return new Intl.NumberFormat('zh-CN', o).format(cents / 100) } }
  const percent = (part: number, all: number) => `${all ? Math.round((part / all) * 100) : 0}%`

  const months = computed(() => Array.from({ length: 12 }, (_, i) => String(i + 1).padStart(2, '0')))
  const last = computed(() => String(Number(year.value) - 1))
  const column = (m: string) => ({ key: m, label: monthShort(`2000-${m}-01`), title: monthLabel(`${year.value}-${m}-01`), now: `${year.value}-${m}` === data.value!.today.slice(0, 7) })
  const added = computed<Column[]>(() => months.value.map((m) => {
    const value = n(data.value!.months, `${year.value}-${m}`), prev = n(data.value!.months, `${last.value}-${m}`)
    return { ...column(m), value, prev, to: people({ month: `${year.value}-${m}` }), lines: [count(value), `${yearLabel(`${last.value}-${m}-01`)} ${count(prev)}`] }
  }))
  const earned = computed<Column[]>(() => months.value.map((m) => {
    const key = `${year.value}-${m}`, was = `${last.value}-${m}`, [value, paid, made] = ['due', 'paid', 'n'].map((k) => n(data.value!.orders, key, k)), prev = n(data.value!.orders, was, 'due')
    return { ...column(m), value, prev, to: bills(key), lines: [money(value), t('board.orders_n', { n: made }), t('board.paid', { amount: money(paid) }), `${yearLabel(`${was}-01`)} ${money(prev)}`] }
  }))
  const yearly = computed<Column[]>(() => years.value.map((y) => {
    const value = data.value!.years.find((r: any) => r.year === y)?.n ?? 0
    return { key: y, label: y, value, now: y === year.value, title: yearLabel(`${y}-01-01`), to: people({ month: y }), lines: [count(value)] }
  }))
  /** The busy season ahead, whichever year is being looked at. */
  const weddings = computed<Column[]>(() => {
    const [y, m] = data.value!.today.split('-').map(Number)
    return Array.from({ length: 12 }, (_, i) => {
      const at = new Date(y, m - 1 + i, 1), key = `${at.getFullYear()}-${String(at.getMonth() + 1).padStart(2, '0')}`, value = n(data.value!.weddings, key)
      return { key, label: monthShort(`${key}-01`), value, now: !i, title: monthLabel(`${key}-01`), to: people({ wedding: key, sort: 'wedding' }), lines: [t('board.weddings_n', { n: value })] }
    })
  })

  const fresh = computed(() => sum(data.value!.months, 'n'))
  const won = computed(() => data.value!.stages.find((s: any) => s.stage === 'won')?.n ?? 0)
  const due = computed(() => sum(data.value!.orders, 'due')), paid = computed(() => sum(data.value!.orders, 'paid')), orders = computed(() => sum(data.value!.orders, 'n'))
  /** Growth over last year; nothing to say when there was nothing then. */
  function change(now: number, before: number) {
    if (!before) return ''
    const p = Math.round(((now - before) / before) * 100)
    return t(current.value ? 'board.vs_now' : 'board.vs', { change: `${p > 0 ? '+' : ''}${p}%` })
  }
  const tiles = computed(() => [
    { name: t('board.total'), value: String(data.value!.total), note: '', to: people({}) },
    { name: t('board.new'), value: String(fresh.value), note: change(fresh.value, data.value!.before.clients), to: people({ month: year.value }) },
    { name: stageName('won'), value: String(won.value), note: t('board.rate', { rate: percent(won.value, fresh.value) }), to: people({ month: year.value, stage: 'won' }) },
    { name: t('board.amount'), value: money(due.value), note: [t('board.orders_n', { n: orders.value }), t('board.paid', { amount: money(paid.value) }), change(due.value, data.value!.before.due)].filter(Boolean).join(' · '), to: bills(year.value) },
  ])
  const group = (r: any) => t('board.won_n', { n: r.won, rate: percent(r.won, r.n) })
  const stages = computed(() => app.stages.map((s) => { const value = data.value!.stages.find((r: any) => r.stage === s.code)?.n ?? 0; return { key: s.code, label: stageName(s), dot: `c-${s.color}`, value, note: percent(value, fresh.value), to: people({ month: year.value, stage: s.code }), active: s.active } }).filter((x) => x.active || x.value > 0))
  const sources = computed(() => data.value!.sources.map((r: any) => ({ key: String(r.id), label: r.id ? sourceName(r) : t('board.no_source'), value: r.n, note: group(r), to: people({ month: year.value, source: String(r.id ?? 'none') }) })))
  const staff = computed(() => data.value!.staff.map((r: any) => ({ key: String(r.id), label: r.name, value: r.n, note: group(r), to: people({ month: year.value, creator: String(r.id) }) })))
  return { year, last, thisYear, years, added, yearly, earned, weddings, fresh, tiles, stages, sources, staff, plain, compact }
}
