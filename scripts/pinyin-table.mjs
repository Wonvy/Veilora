// Writes server/data/pinyin.txt: every reading of every Chinese character, one line per set of readings.
// Only needed again if pinyin-pro gets better data; the result is kept in the repository.
import { writeFileSync } from 'node:fs'
import { pinyin } from 'pinyin-pro'

const by = new Map()
for (let c = 0x2e80; c < 0x323b0; c++) {
  const ch = String.fromCodePoint(c)
  if (!/\p{Script=Han}/u.test(ch)) continue
  const all = pinyin(ch, { multiple: true, toneType: 'none', type: 'array', v: true })
  const surname = pinyin(ch, { mode: 'surname', toneType: 'none', type: 'array', v: true })
  const set = new Set([...surname, ...all].map((s) => s.toLowerCase()).filter((s) => /^[a-z]+$/.test(s)))
  // ü is typed as v, yu or u.
  for (const s of [...set]) if (s.includes('v')) set.add(s.replace('v', 'yu')).add(s.replace('v', 'u'))
  if (set.size) by.set([...set].join(','), (by.get([...set].join(',')) ?? '') + ch)
}
writeFileSync('server/data/pinyin.txt', [...by].map(([k, v]) => `${k} ${v}\n`).join(''))
