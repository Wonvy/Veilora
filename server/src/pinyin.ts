import { pinyin } from 'pinyin-pro'

/**
 * Search key for a name: one group per character separated by spaces, with the
 * alternative readings of a character separated by commas, e.g. 单雪 -> "dan,chan,shan xue".
 */
export function nameKey(name: string): string {
  const groups: string[] = []
  let word = ''
  const flush = () => {
    if (word) groups.push(word.toLowerCase())
    word = ''
  }
  for (const ch of name) {
    if (/\p{Script=Han}/u.test(ch)) {
      flush()
      const all = pinyin(ch, { multiple: true, toneType: 'none', type: 'array', v: true })
      const surname = pinyin(ch, { mode: 'surname', toneType: 'none', type: 'array', v: true })
      const set = new Set([...surname, ...all].map((s) => s.toLowerCase()).filter((s) => /^[a-z]+$/.test(s)))
      for (const s of [...set]) if (s.includes('v')) set.add(s.replace('v', 'yu')).add(s.replace('v', 'u'))
      if (set.size) groups.push([...set].join(','))
    } else if (/[\p{L}\p{N}]/u.test(ch)) word += ch
    else flush()
  }
  flush()
  return groups.join(' ')
}

/** True if q spells consecutive characters by any mix of full pinyin, initials and prefixes (zxm, zhangxm). */
export function keyMatch(key: string, q: string): boolean {
  if (!key || !q) return false
  const groups = key.split(' ').map((g) => g.split(','))
  const seen = new Set<number>()
  const walk = (g: number, i: number): boolean => {
    if (i === q.length) return true
    if (g === groups.length) return false
    const id = g * 128 + i
    if (seen.has(id)) return false
    seen.add(id)
    for (const s of groups[g]) {
      let n = 0
      while (n < s.length && i + n < q.length && s[n] === q[i + n]) {
        n++
        if (walk(g + 1, i + n)) return true
      }
    }
    return false
  }
  return groups.some((_, g) => walk(g, 0))
}
