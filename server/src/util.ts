export class AppError extends Error {
  code: string
  status: number
  details?: Record<string, unknown>
  constructor(code: string, status = 400, details?: Record<string, unknown>) {
    super(code)
    this.code = code
    this.status = status
    this.details = details
  }
}

export type Obj = Record<string, unknown>

export const now = () => new Date().toISOString()

/** Local calendar date, YYYY-MM-DD. */
export function today(offsetDays = 0): string {
  const d = new Date()
  d.setDate(d.getDate() + offsetDays)
  return ymd(d.getFullYear(), d.getMonth() + 1, d.getDate())
}

const pad = (n: number) => String(n).padStart(2, '0')
const ymd = (y: number, m: number, d: number) => `${y}-${pad(m)}-${pad(d)}`

function validDate(y: number, m: number, d: number): string | null {
  const t = new Date(Date.UTC(y, m - 1, d))
  const ok = y >= 1900 && y <= 2200 && t.getUTCMonth() === m - 1 && t.getUTCDate() === d
  return ok ? ymd(y, m, d) : null
}

/** Accepts the date spellings found in real spreadsheets. Returns null if it is not a date. */
export function parseDate(text: string): string | null {
  const s = text.trim()
  const m = /^(\d{4})\s*[-/.年]\s*(\d{1,2})\s*[-/.月]\s*(\d{1,2})\s*日?(?:[T\s].*)?$/.exec(s)
  if (m) return validDate(+m[1], +m[2], +m[3])
  const c = /^(\d{4})(\d{2})(\d{2})$/.exec(s)
  if (c) return validDate(+c[1], +c[2], +c[3])
  if (/^\d{5}(\.\d+)?$/.test(s)) {
    const d = new Date(Date.UTC(1899, 11, 30) + Math.floor(+s) * 86400000)
    return validDate(d.getUTCFullYear(), d.getUTCMonth() + 1, d.getUTCDate())
  }
  return null
}

export function obj(v: unknown): Obj {
  if (!v || typeof v !== 'object' || Array.isArray(v)) throw new AppError('invalid_input')
  return v as Obj
}

export function str(v: unknown, field: string, max: number, required = false): string {
  if (v === undefined || v === null) v = ''
  if (typeof v !== 'string') throw new AppError('invalid_field', 400, { field })
  const s = v.trim()
  if (required && !s) throw new AppError('required_field', 400, { field })
  if (s.length > max) throw new AppError('too_long', 400, { field, max })
  return s
}

export function dateField(v: unknown, field: string): string | null {
  const s = str(v, field, 40)
  if (!s) return null
  const d = parseDate(s)
  if (!d) throw new AppError('invalid_field', 400, { field })
  return d
}

export function idField(v: unknown, field: string): number | null {
  if (v === undefined || v === null || v === '') return null
  const n = Number(v)
  if (!Number.isSafeInteger(n) || n <= 0) throw new AppError('invalid_field', 400, { field })
  return n
}

export function oneOf<T extends string>(v: unknown, list: readonly T[], field: string): T {
  if (!list.includes(v as T)) throw new AppError('invalid_field', 400, { field })
  return v as T
}

export function normalizePhone(v: string): string {
  const s = v.replace(/[\s\-()（）]/g, '')
  return s.replace(/^(\+|00)86(?=1\d{10}$)/, '')
}

export const maskPhone = (p: string) =>
  p.length >= 7 ? `${p.slice(0, 3)}****${p.slice(-4)}` : p ? '****' : ''

/** Amounts travel and are stored as whole cents. */
export function cents(v: unknown, field: string): number {
  if (typeof v !== 'number' || !Number.isSafeInteger(v) || v < 0 || v > 1e10) throw new AppError('invalid_field', 400, { field })
  return v
}

export function count(v: unknown, field: string, min: number, max = 100000): number {
  if (typeof v !== 'number' || !Number.isSafeInteger(v) || v < min || v > max) throw new AppError('invalid_field', 400, { field })
  return v
}

export function addDays(date: string, days: number): string {
  return new Date(Date.parse(date) + days * 86400000).toISOString().slice(0, 10)
}

export function imageType(b: Buffer): string | null {
  if (b.subarray(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 13, 10, 26, 10]))) return 'image/png'
  if (b[0] === 0xff && b[1] === 0xd8 && b[2] === 0xff) return 'image/jpeg'
  if (b.subarray(0, 4).toString('latin1') === 'RIFF' && b.subarray(8, 12).toString('latin1') === 'WEBP') return 'image/webp'
  return null
}
