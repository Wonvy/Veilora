import { createWriteStream, mkdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { Readable, Transform } from 'node:stream'
import { pipeline } from 'node:stream/promises'
import type { Store } from './db.ts'
import { AppError, now } from './util.ts'

interface Release { version: string; notes: string; page: string; file: string; size: number }
interface Port { on(event: 'message', fn: (e: { data: any }) => void): void; postMessage(m: unknown): void }

/** Present when the desktop program runs this server; it alone checks signatures and switches versions. */
export const shell = (process as { parentPort?: Port }).parentPort
/** Public address of the R2 bucket, from "updates" in package.json. */
declare const __UPDATES__: string | undefined
const BASE = (process.env.VEILORA_UPDATE_URL || (typeof __UPDATES__ === 'string' ? __UPDATES__ : '')).replace(/\/+$/, '')

export function newer(a: string, b: string): boolean {
  const [x, y] = [a, b].map((v) => /^v?(\d+)\.(\d+)\.(\d+)$/.exec(v)?.slice(1).map(Number))
  if (!x || !y) return false
  const i = x.findIndex((n, k) => n !== y[k])
  return i >= 0 && x[i] > y[i]
}

export class Updates {
  store: Store
  version: string
  found: Release | null = null
  state: 'idle' | 'downloading' | 'installing' = 'idle'
  progress = 0
  error = ''

  constructor(store: Store, version: string) {
    this.store = store
    this.version = version
    shell?.on('message', ({ data }) => {
      if (data.type === 'rejected') { this.state = 'idle'; this.error = data.code }
    })
  }

  auto = () => this.store.setting('update_check', true)
  info() {
    const f = this.found
    return {
      version: this.version, auto: this.auto(), checked_at: this.store.setting<string | null>('update_checked', null), page: f?.page ?? '',
      found: f && { version: f.version, notes: f.notes }, can_install: !!shell && !!f?.file,
      state: this.state, progress: this.progress, error: this.error, failed: process.env.VEILORA_UPDATE_FAILED || '',
    }
  }

  async check() {
    if (!BASE) throw new AppError('update_not_set')
    let r: any
    try {
      const res = await fetch(`${BASE}/latest.json`, { cache: 'no-store', signal: AbortSignal.timeout(15000) })
      // Nothing published yet.
      if (res.status === 404) r = {}
      else if (!res.ok) throw new Error(String(res.status))
      else r = await res.json()
    } catch {
      throw new AppError('update_offline', 502)
    }
    this.store.setSetting('update_checked', now())
    this.found = null
    const version = String(r?.version ?? '')
    if (!newer(version, this.version)) return
    // File names only: whatever latest.json says, downloads stay on our own address.
    const url = (name: unknown) => (typeof name === 'string' && /^[\w.-]+$/.test(name) ? `${BASE}/${name}` : '')
    const installer = r.installers?.[process.platform === 'darwin' ? `mac-${process.arch}` : 'windows']
    this.found = { version, notes: String(r.notes ?? '').slice(0, 5000), page: url(installer), file: url(r.file), size: Number(r.size) || 0 }
  }

  /** Runs in the background; the page follows along through info(). */
  install() {
    const f = this.found
    if (!shell || !f?.file) throw new AppError('update_unavailable')
    if (this.state !== 'idle') return
    this.state = 'downloading'
    this.progress = 0
    this.error = ''
    this.download(f).then((file) => {
      this.state = 'installing'
      shell!.postMessage({ type: 'install', file })
    }, (e) => {
      console.error('update', e)
      this.state = 'idle'
      this.error = 'update_offline'
    })
  }

  private async download(f: Release) {
    const dir = process.env.VEILORA_UPDATES!
    const file = join(dir, 'download.tmp')
    mkdirSync(dir, { recursive: true })
    rmSync(file, { force: true })
    const res = await fetch(f.file, { signal: AbortSignal.timeout(20 * 60000) })
    if (!res.ok || !res.body) throw new Error(String(res.status))
    let got = 0
    const count = new Transform({
      transform: (chunk, _e, done) => {
        got += chunk.length
        this.progress = f.size ? Math.min(99, Math.floor((got / f.size) * 100)) : 0
        done(got > 200e6 ? new Error('too large') : null, chunk)
      },
    })
    await pipeline(Readable.fromWeb(res.body as any), count, createWriteStream(file))
    return file
  }

  async tick() {
    const last = this.store.setting<string | null>('update_checked', null)
    if (this.auto() && this.state === 'idle' && (!last || !this.found && Date.now() - Date.parse(last) > 86400000)) await this.check().catch(() => {})
  }
}
