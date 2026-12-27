/** Days are written 2027-05-01 and months 2027-05, in the shop's own time. */
export const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
const parts = (s: string) => s.split('-').map(Number)
/** The whole weeks, from Monday, that a month touches. */
export function weeks(month: string) {
  const [y, m] = parts(month), lead = (new Date(y, m - 1, 1).getDay() + 6) % 7
  const n = Math.ceil((lead + new Date(y, m, 0).getDate()) / 7) * 7
  return Array.from({ length: n }, (_, i) => iso(new Date(y, m - 1, 1 - lead + i)))
}
export const addDays = (day: string, n: number) => { const [y, m, d] = parts(day); return iso(new Date(y, m - 1, d + n)) }
export const addMonths = (month: string, n: number) => { const [y, m] = parts(month); return iso(new Date(y, m - 1 + n, 1)).slice(0, 7) }
/** Reads what people type: 2027-5-1, 2027.05.01, 20270501, 2027年5月1日. Nothing for a day that does not exist. */
export function readDay(s: string, month = false) {
  const x = /^\s*((?:19|20|21)\d\d)\D*(\d{1,2})(?:\D+(\d{1,2})|(\d\d))?\D*$/.exec(s)
  if (!x || (!month && !x[3] && !x[4])) return ''
  const y = +x[1], m = +x[2], d = month ? 1 : +(x[3] ?? x[4]), at = new Date(y, m - 1, d)
  return at.getMonth() === m - 1 && at.getDate() === d ? iso(at).slice(0, month ? 7 : 10) : ''
}
