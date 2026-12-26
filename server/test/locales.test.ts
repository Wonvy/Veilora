import assert from 'node:assert/strict'
import { globSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'

const web = join(import.meta.dirname, '../../web/src')
const load = (n: string) => JSON.parse(readFileSync(join(web, 'locales', n), 'utf8')) as Record<string, string>
const zh = { ...load('zh-CN.json'), ...load('help.zh-CN.json') }
const en = { ...load('en.json'), ...load('help.en.json') }
const holes = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort().join()

test('both languages have the same texts and placeholders', () => {
  assert.deepEqual(Object.keys(en).sort(), Object.keys(zh).sort())
  for (const k in zh) assert.equal(holes(en[k]), holes(zh[k]), k)
})

test('every text and error code used in the code exists', () => {
  const missing = new Set<string>()
  for (const f of globSync('**/*.{vue,ts}', { cwd: web })) {
    const src = readFileSync(join(web, f), 'utf8')
    for (const m of src.matchAll(/\bt\(([^`]*?)\)/g)) for (const k of m[1].matchAll(/'([a-z_]+(?:\.[a-z_0-9]+)*)'/g)) if (!(k[1] in zh) && !['deleted', 'q', 'failed'].includes(k[1])) missing.add(`${f}: ${k[1]}`)
  }
  for (const f of globSync('*/src/*.rs', { cwd: join(web, '../..') }))
    for (const m of readFileSync(join(web, '../..', f), 'utf8').matchAll(/\b(?:fail|field|conflict|refuse)\("(\w+)"/g)) if (!(`err.${m[1]}` in zh)) missing.add(`${f}: err.${m[1]}`)
  assert.deepEqual([...missing], [])
})
