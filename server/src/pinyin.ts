import { pinyin } from 'pinyin-pro'

/**
 * Search key for a name: one group per character separated by spaces, with the
 * alternative readings of a character separated by commas, e.g. 单雪 -> "dan,chan,shan xue".
 */
export const nameKey = (name: string): string => split(name).map((g) => g.key).join(' ')

/** The groups of the key, each with the place in the name it stands for (len 0: spelled letter by letter). */
function split(name: string): { key: string; at: number; len: number }[] {
  const groups: { key: string; at: number; len: number }[] = []
  let word = '', start = 0, at = 0
  const flush = () => {
    if (word) groups.push({ key: word.toLowerCase(), at: start, len: 0 })
    word = ''
  }
  for (const ch of name) {
    if (/\p{Script=Han}/u.test(ch)) {
      flush()
      const all = pinyin(ch, { multiple: true, toneType: 'none', type: 'array', v: true })
      const surname = pinyin(ch, { mode: 'surname', toneType: 'none', type: 'array', v: true })
      const set = new Set([...surname, ...all].map((s) => s.toLowerCase()).filter((s) => /^[a-z]+$/.test(s)))
      for (const s of [...set]) if (s.includes('v')) set.add(s.replace('v', 'yu')).add(s.replace('v', 'u'))
      if (set.size) groups.push({ key: [...set].join(','), at, len: ch.length })
    } else if (/[\p{L}\p{N}]/u.test(ch)) {
      if (!word) start = at
      word += ch
    } else flush()
    at += ch.length
  }
  flush()
  return groups
}

/** Finds q spelled as consecutive characters by any mix of full pinyin, initials and prefixes (zxm, zhangxm). */
function find(key: string, q: string): { from: number; to: number; used: number } | null {
  if (!key || !q) return null
  const groups = key.split(' ').map((g) => g.split(','))
  const seen = new Set<number>()
  // Returns the last group reached and how much of it was spelled.
  const walk = (g: number, i: number): { to: number; used: number } | null => {
    if (g === groups.length) return null
    const id = g * 128 + i
    if (seen.has(id)) return null
    seen.add(id)
    for (const s of groups[g]) {
      let n = 0
      while (n < s.length && i + n < q.length && s[n] === q[i + n]) {
        n++
        if (i + n === q.length) return { to: g, used: n }
        const r = walk(g + 1, i + n)
        if (r) return r
      }
    }
    return null
  }
  for (let g = 0; g < groups.length; g++) {
    const r = walk(g, 0)
    if (r) return { from: g, ...r }
  }
  return null
}

export const keyMatch = (key: string, q: string): boolean => !!find(key, q)

/** What people type for a pinyin search, or '' if it cannot be one. */
export function pinyinQuery(text: string): string {
  const q = text.toLowerCase().replace(/[\s']/g, '')
  return /^[a-z0-9]+$/.test(q) ? q : ''
}

/** The part of a name that a pinyin search matched, for highlighting: zxm in 张小美 -> [0, 3]. */
export function nameSpan(name: string, text: string): [number, number] | undefined {
  const q = pinyinQuery(text)
  if (!q || !name) return
  const groups = split(name)
  const r = find(groups.map((g) => g.key).join(' '), q)
  if (!r) return
  const last = groups[r.to]
  return [groups[r.from].at, last.at + (last.len || r.used)]
}
