/** Groups 11-digit mobile numbers as `159 1559 1265` for easier scanning. */
export function formatPhone(v?: string | null): string {
  const s = (v ?? '').trim()
  if (!s) return ''
  if (/^1\d{10}$/.test(s) || /^1\d{2}\*{4}\d{4}$/.test(s)) return `${s.slice(0, 3)} ${s.slice(3, 7)} ${s.slice(7)}`
  if (/^\+861\d{10}$/.test(s)) return `+86 ${s.slice(3, 6)} ${s.slice(6, 10)} ${s.slice(10)}`
  return s
}

/** Where the search text appears as typed. Phone numbers also match when typed or formatted with spaces, dashes or +86. */
export function matchAt(text: string, q: string): [number, number] | undefined {
  const find = (s: string): [number, number] | undefined => { const i = s ? text.toLowerCase().indexOf(s.toLowerCase()) : -1; return i < 0 ? undefined : [i, i + s.length] }
  const typed = q.trim(), digits = typed.replace(/[\s\-()（）]/g, '').replace(/^(\+|00)86(?=1\d{10}$)/, '')
  const direct = find(typed) ?? (/^\+?\d+$/.test(digits) ? find(digits) : undefined)
  if (direct || !digits || !/^\+?\d+$/.test(digits)) return direct
  const idx: number[] = []
  let compact = ''
  for (let i = 0; i < text.length; i++) if (!/\s/.test(text[i])) { compact += text[i]; idx.push(i) }
  const at = compact.indexOf(digits)
  return at < 0 ? undefined : [idx[at], idx[at + digits.length - 1] + 1]
}
