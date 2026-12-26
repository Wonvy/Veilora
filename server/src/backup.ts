import { DatabaseSync } from 'node:sqlite'
import { copyFileSync, existsSync, mkdirSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { isAbsolute, join } from 'node:path'
import type { Customers } from './customers.ts'
import { APPLICATION_ID, SCHEMA_VERSION, type Store } from './db.ts'
import { workbook } from './excel.ts'
import { AppError, now, obj, oneOf, str } from './util.ts'

export interface BackupConfig { hours: number; keep: number; excel: boolean; dir: string }
export interface BackupStatus { at: string; ok: boolean; copy: 'ok' | 'failed' | 'none'; error?: string }
const DEFAULTS: BackupConfig = { hours: 24, keep: 30, excel: true, dir: '' }
const NAME = /^veilora-\d{8}-\d{6}-\d{3}(-before-restore|-before-update)?\.(db|xlsx)$/

export class Backups {
  store: Store
  customers: Customers
  dir: string
  private busy: Promise<unknown> = Promise.resolve()

  constructor(store: Store, customers: Customers) {
    this.store = store
    this.customers = customers
    this.dir = join(store.dir, 'backups')
    mkdirSync(this.dir, { recursive: true })
  }

  config = (): BackupConfig => ({ ...DEFAULTS, ...this.store.setting('backup', {}) })
  status = () => this.store.setting<BackupStatus | null>('backup_status', null)

  setConfig(body: unknown) {
    const b = obj(body)
    const c: BackupConfig = {
      hours: Number(oneOf(String(b.hours), ['0', '6', '12', '24', '168'] as const, 'hours')),
      keep: Math.floor(Number(b.keep)), excel: b.excel === true, dir: str(b.dir, 'dir', 400),
    }
    if (!(c.keep >= 3 && c.keep <= 365)) throw new AppError('invalid_field', 400, { field: 'keep' })
    if (c.dir) {
      const probe = join(c.dir, '.veilora-write-test')
      try {
        if (!isAbsolute(c.dir) || !statSync(c.dir).isDirectory()) throw new Error()
        writeFileSync(probe, '')
        rmSync(probe)
      } catch {
        throw new AppError('bad_backup_dir')
      }
    }
    this.store.setSetting('backup', c)
  }

  list() {
    return readdirSync(this.dir).filter((n) => NAME.test(n)).sort().reverse().map((name) => {
      const s = statSync(join(this.dir, name))
      return { name, size: s.size, at: s.mtime.toISOString() }
    })
  }

  path(name: string) {
    const p = join(this.dir, name)
    if (!NAME.test(name) || !existsSync(p)) throw new AppError('not_found', 404)
    return p
  }

  /** Backups and restores never overlap. */
  private queue<T>(fn: () => Promise<T>): Promise<T> {
    const p = this.busy.then(fn, fn)
    this.busy = p.catch(() => {})
    return p
  }

  create = (suffix = '') => this.queue(() => this.make(suffix))

  private async make(suffix: string): Promise<BackupStatus> {
    const c = this.config()
    const d = new Date()
    const p = (n: number, w = 2) => String(n).padStart(w, '0')
    const base = `veilora-${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}-${p(d.getMilliseconds(), 3)}${suffix}`
    const status: BackupStatus = { at: now(), ok: true, copy: 'none' }
    try {
      const files = [`${base}.db`]
      // Written under a temporary name first: a crash must not leave a half file that looks like a backup.
      const tmp = join(this.dir, 'partial.tmp')
      rmSync(tmp, { force: true })
      this.store.run('VACUUM INTO ?', tmp)
      renameSync(tmp, join(this.dir, files[0]))
      if (c.excel) {
        const data = await workbook(this.store, this.customers)
        writeFileSync(tmp, data)
        renameSync(tmp, join(this.dir, `${base}.xlsx`))
        files.push(`${base}.xlsx`)
      }
      this.prune(this.dir, c.keep)
      if (c.dir) {
        try {
          for (const f of files) copyFileSync(join(this.dir, f), join(c.dir, f))
          this.prune(c.dir, c.keep)
          status.copy = 'ok'
        } catch (e) {
          status.copy = 'failed'
          status.error = (e as Error).message
        }
      }
    } catch (e) {
      status.ok = false
      status.error = (e as Error).message
    }
    this.store.setSetting('backup_status', status)
    return status
  }

  private prune(dir: string, keep: number) {
    const stems = [...new Set(readdirSync(dir).filter((n) => NAME.test(n)).map((n) => n.replace(/\.\w+$/, '')))].sort().reverse()
    for (const s of stems.slice(keep)) for (const ext of ['db', 'xlsx']) rmSync(join(dir, `${s}.${ext}`), { force: true })
  }

  async tick() {
    const { hours } = this.config()
    const last = this.status()
    // A failed run is retried on the next tick rather than after the whole interval.
    if (hours && (!last?.ok || Date.now() - Date.parse(last.at) >= hours * 3600000)) await this.create()
  }

  restore(source: string, userName: string) {
    return this.queue(async () => {
      const incoming = join(this.store.dir, 'restore.tmp')
      copyFileSync(source, incoming)
      try {
        const db = new DatabaseSync(incoming)
        try {
          const one = (q: string) => Object.values(db.prepare(q).get() as object)[0]
          if (one('PRAGMA application_id') !== APPLICATION_ID || one('PRAGMA quick_check') !== 'ok') throw new Error()
          if (Number(one('PRAGMA user_version')) > SCHEMA_VERSION) throw new AppError('backup_newer')
          if (!one("SELECT COUNT(*) FROM users WHERE role='owner' AND active=1")) throw new Error()
        } finally {
          db.close()
        }
      } catch (e) {
        rmSync(incoming, { force: true })
        throw e instanceof AppError ? e : new AppError('bad_backup')
      }
      const safety = await this.make('-before-restore')
      if (!safety.ok) {
        rmSync(incoming, { force: true })
        throw new AppError('backup_failed', 500)
      }
      const config = this.config()
      this.store.close()
      const old = `${this.store.file}.old`
      for (const s of ['-wal', '-shm']) rmSync(this.store.file + s, { force: true })
      renameSync(this.store.file, old)
      try {
        renameSync(incoming, this.store.file)
        this.store.open()
      } catch (e) {
        try { this.store.close() } catch { /* never opened */ }
        for (const s of ['', '-wal', '-shm']) rmSync(this.store.file + s, { force: true })
        renameSync(old, this.store.file)
        this.store.open()
        throw e
      }
      rmSync(old, { force: true })
      // This machine's backup destination stays; sign-ins from the old data must not come back to life.
      this.store.setSetting('backup', config)
      this.store.setSetting('backup_status', safety)
      this.store.run('DELETE FROM sessions')
      this.store.audit(null, 'backup.restore', userName)
    })
  }
}
