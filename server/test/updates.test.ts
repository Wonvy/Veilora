import assert from 'node:assert/strict'
import { generateKeyPairSync, sign } from 'node:crypto'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, beforeEach, test } from 'node:test'
import { gzipSync } from 'node:zlib'
import { patiently, SHELL, Versions, newer } from '../../desktop/updates.mjs'
import { newer as serverNewer } from '../src/updates.ts'

const root = mkdtempSync(join(tmpdir(), 'veilora-update-'))
after(() => rmSync(root, { recursive: true, force: true }))
const keys = generateKeyPairSync('ed25519'), other = generateKeyPairSync('ed25519')
const pub = keys.publicKey.export({ type: 'spki', format: 'pem' }) as string
const app = (version: string) => ({ 'package.json': JSON.stringify({ version }), 'server.mjs': `// ${version}`, 'web/index.html': 'x' })
function pack(version: string, o: { files?: Record<string, string>; shell?: number; key?: any; damage?: boolean } = {}) {
  const files = Object.fromEntries(Object.entries(o.files ?? app(version)).map(([k, v]) => [k, Buffer.from(v).toString('base64')]))
  const body = gzipSync(JSON.stringify({ version, shell: o.shell ?? SHELL, files }))
  const sig = sign(null, body, o.key ?? keys.privateKey)
  if (o.damage) body[body.length - 1] ^= 1
  writeFileSync(join(root, 'p.update'), Buffer.concat([sig, body]))
  return join(root, 'p.update')
}
let n = 0, home = '', data = '', builtin = '', v: any
const reopen = () => new Versions(home, builtin, data, pub)
const db = () => readFileSync(join(data, 'veilora.db'), 'utf8')
beforeEach(() => {
  home = join(root, String(++n)); data = join(home, 'data'); builtin = join(home, 'builtin')
  for (const d of [data, builtin]) mkdirSync(d, { recursive: true })
  writeFileSync(join(builtin, 'package.json'), '{"version":"1.0.0"}')
  writeFileSync(join(data, 'veilora.db'), 'old data')
  v = reopen()
})

test('versions compare by number', () => {
  for (const f of [newer, serverNewer]) {
    assert.ok(f('1.10.0', '1.9.9') && f('2.0.0', '1.9.9'))
    for (const [a, b] of [['1.0.0', '1.0.0'], ['1.0.0', '1.0.1'], ['junk', '1.0.0'], ['1.9.9', '2.0.0']]) assert.ok(!f(a, b), `${a} ${b}`)
  }
})

test('only packages signed with our key are unpacked', () => {
  const refuse = (file: string, code: string) => assert.throws(() => v.unpack(file), { code })
  refuse(pack('1.1.0', { key: other.privateKey }), 'update_untrusted')
  refuse(pack('1.1.0', { damage: true }), 'update_untrusted')
  refuse(pack('1.0.0'), 'update_not_newer')
  refuse(pack('0.9.0'), 'update_not_newer')
  refuse(pack('1.1.0', { shell: SHELL + 1 }), 'update_needs_installer')
  refuse(pack('1.1.0', { files: { ...app('1.1.0'), '../../evil.txt': 'x' } }), 'update_untrusted')
  refuse(pack('1.1.0', { files: app('1.2.0') }), 'update_untrusted')
  writeFileSync(join(root, 'p.update'), 'short')
  refuse(join(root, 'p.update'), 'update_untrusted')
  assert.ok(!existsSync(join(home, 'evil.txt')))
  assert.equal(v.current().version, '1.0.0')
})

test('a good update stays, and a newer installer replaces it', () => {
  v.begin(v.unpack(pack('1.1.0')))
  // The version on trial is the one that has to be started.
  assert.equal(v.current().version, '1.1.0')
  v.confirm()
  assert.equal(reopen().current().version, '1.1.0')
  v.begin(v.unpack(pack('1.2.0')))
  v.confirm()
  v.begin(v.unpack(pack('1.3.0')))
  v.confirm()
  assert.ok(!existsSync(join(home, 'versions/1.1.0')) && existsSync(join(home, 'versions/1.2.0')))
  writeFileSync(join(builtin, 'package.json'), '{"version":"2.0.0"}')
  assert.equal(reopen().current().folder, builtin)
})

test('a failed update brings back the old version and the old data', () => {
  v.begin(v.unpack(pack('1.1.0')))
  v.confirm()
  v.begin(v.unpack(pack('1.2.0')))
  writeFileSync(join(data, 'veilora.db'), 'changed by 1.2.0')
  writeFileSync(join(data, 'veilora.db-wal'), 'changed by 1.2.0')
  v.rollback()
  assert.equal(v.current().version, '1.1.0')
  assert.equal(db(), 'old data')
  assert.ok(!existsSync(join(data, 'veilora.db-wal')))
})

test('briefly locked files are tried again, other errors are not', () => {
  let n = 0
  assert.equal(patiently(() => { if (++n < 3) throw Object.assign(new Error(), { code: 'EPERM' }); return n }), 3)
  assert.throws(() => patiently(() => { n++; throw Object.assign(new Error(), { code: 'ENOSPC' }) }), { code: 'ENOSPC' })
  assert.equal(n, 4)
})

test('losing power in the middle of an update counts as a failure', () => {
  v.begin(v.unpack(pack('1.1.0')))
  writeFileSync(join(data, 'veilora.db'), 'half done')
  const again = reopen()
  assert.equal(again.undone, '1.1.0')
  assert.equal(again.current().version, '1.0.0')
  assert.equal(reopen().undone, '')
  assert.equal(db(), 'old data')
})
