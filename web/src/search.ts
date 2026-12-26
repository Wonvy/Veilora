/** Where the search text appears as typed. Phone numbers also match when typed with spaces, dashes or +86. */
export function matchAt(text: string, q: string): [number, number] | undefined {
  const find = (s: string): [number, number] | undefined => { const i = s ? text.toLowerCase().indexOf(s.toLowerCase()) : -1; return i < 0 ? undefined : [i, i + s.length] }
  const typed = q.trim(), digits = typed.replace(/[\s\-()（）]/g, '').replace(/^(\+|00)86(?=1\d{10}$)/, '')
  return find(typed) ?? (/^\+?\d+$/.test(digits) ? find(digits) : undefined)
}
