// Everything about update packages that has to be trusted: checking, unpacking, switching and going back.
// Kept free of Electron so that it can be tested on its own.
import { createPublicKey, verify } from 'node:crypto'
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { gunzipSync } from 'node:zlib'

/** Raised when the program around the app changes in a way that updated app code depends on. */
export const SHELL = 1

const parts = (v) => /^(\d+)\.(\d+)\.(\d+)$/.exec(v)?.slice(1).map(Number)
export function newer(a, b) {
  const x = parts(a), y = parts(b)
  if (!x || !y) return false
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] > y[i]
  return false
}
const fail = (code) => Object.assign(new Error(code), { code })
const json = (file, fallback) => { try { return JSON.parse(readFileSync(file, 'utf8')) } catch { return fallback } }

/** Windows keeps files locked for a moment after a program ends, and virus scanners do the same with new ones. */
export function patiently(fn, wait = 10000) {
  for (const end = Date.now() + wait; ;) {
    try { return fn() } catch (e) {
      if (!['EPERM', 'EBUSY', 'EACCES', 'ENOTEMPTY'].includes(e.code) || Date.now() > end) throw e
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 200)
    }
  }
}
const remove = (path) => patiently(() => rmSync(path, { recursive: true, force: true }))
const copy = (from, to) => patiently(() => copyFileSync(from, to))
/** Clean-up is a courtesy: a locked file must not turn a good update, or a good rollback, into a failure. */
const tidy = (path) => { try { rmSync(path, { recursive: true, force: true }) } catch { /* next time */ } }

/** A package is a 64-byte Ed25519 signature followed by gzipped JSON. Nothing is parsed before the signature holds. */
export function open(buffer, publicKey) {
  const body = buffer.subarray(64)
  if (buffer.length < 65 || !verify(null, body, createPublicKey(publicKey), buffer.subarray(0, 64))) throw fail('update_untrusted')
  const p = JSON.parse(gunzipSync(body, { maxOutputLength: 400e6 }).toString('utf8'))
  if (!parts(p.version)) throw fail('update_untrusted')
  if (p.shell > SHELL) throw fail('update_needs_installer')
  return p
}

export class Versions {
  /** home: where updates live; builtin: the app folder that came with the installer. */
  constructor(home, builtin, data, publicKey) {
    Object.assign(this, { home, builtin, data, publicKey, state: join(home, 'update.json'), dir: join(home, 'versions'), saved: join(home, 'rollback') })
    mkdirSync(this.dir, { recursive: true })
    // A trial left over from last time never reported success (say, a power cut), so it is undone.
    this.undone = json(this.state, {}).trial ?? ''
    if (this.undone) this.rollback()
  }

  #write(s) {
    writeFileSync(`${this.state}.tmp`, JSON.stringify(s))
    patiently(() => renameSync(`${this.state}.tmp`, this.state))
  }
  #folder = (v) => join(this.dir, v)
  #usable = (v) => !!v && json(join(this.#folder(v), 'package.json'), {}).version === v && existsSync(join(this.#folder(v), 'server.mjs'))
  builtinVersion = () => json(join(this.builtin, 'package.json'), {}).version

  /** What to run now. */
  current() {
    const v = json(this.state, {}).current
    // A newer installer wins over older downloaded code.
    const updated = this.#usable(v) && newer(v, this.builtinVersion())
    return { version: updated ? v : this.builtinVersion(), folder: updated ? this.#folder(v) : this.builtin }
  }

  unpack(file) {
    const p = open(readFileSync(file), this.publicKey)
    if (!newer(p.version, this.current().version)) throw fail('update_not_newer')
    const target = this.#folder(p.version), tmp = `${target}.tmp`
    remove(tmp)
    for (const [name, data] of Object.entries(p.files)) {
      if (!/^[\w.@-]+(\/[\w.@-]+)*$/.test(name) || name.split('/').some((x) => /^\.+$/.test(x))) throw fail('update_untrusted')
      mkdirSync(dirname(join(tmp, name)), { recursive: true })
      writeFileSync(join(tmp, name), Buffer.from(data, 'base64'))
    }
    if (json(join(tmp, 'package.json'), {}).version !== p.version) throw fail('update_untrusted')
    remove(target)
    patiently(() => renameSync(tmp, target))
    tidy(file)
    return p.version
  }

  #files = ['veilora.db', 'veilora.db-wal']

  /** Call with the server stopped: keeps the data as it is now, then points to the new version. */
  begin(version) {
    const before = this.current().version
    remove(this.saved)
    mkdirSync(this.saved, { recursive: true })
    for (const f of this.#files) if (existsSync(join(this.data, f))) copy(join(this.data, f), join(this.saved, f))
    this.#write({ current: version, previous: before, trial: version })
  }

  /** Call with the server stopped. */
  rollback() {
    const s = json(this.state, {})
    if (!s.trial) return
    if (existsSync(join(this.saved, 'veilora.db'))) {
      for (const f of [...this.#files, 'veilora.db-shm']) remove(join(this.data, f))
      for (const f of this.#files) if (existsSync(join(this.saved, f))) copy(join(this.saved, f), join(this.data, f))
    }
    this.#write({ current: s.previous })
    tidy(this.#folder(s.trial))
  }

  confirm() {
    const { trial, ...s } = json(this.state, {})
    if (!trial) return
    this.#write(s)
    tidy(this.saved)
    for (const v of readdirSync(this.dir)) if (v !== s.current && v !== s.previous) tidy(join(this.dir, v))
  }
}
