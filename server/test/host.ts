// Starts the Rust server for the tests and talks to it the way a browser would.
import { spawn } from 'node:child_process'
import { readdirSync } from 'node:fs'
import { request } from 'node:http'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { DatabaseSync } from 'node:sqlite'

const root = join(import.meta.dirname, '../..')
export const today = (days = 0) => { const d = new Date(); d.setDate(d.getDate() + days); return d.toLocaleDateString('sv-SE') }
export const addDays = (date: string, days: number) => new Date(Date.parse(date) + days * 86400000).toISOString().slice(0, 10)

interface Inject { method?: string; url: string; payload?: any; headers?: Record<string, string>; remoteAddress?: string }

export async function startServer(dir: string) {
  const exe = join(root, 'target/debug/examples', process.platform === 'win32' ? 'test_host.exe' : 'test_host')
  const child = spawn(exe, [dir], { stdio: ['pipe', 'pipe', 'inherit'], env: { ...process.env, VEILORA_UPDATE_URL: '' } })
  const lines = createInterface({ input: child.stdout! })[Symbol.asyncIterator]()
  const { port, routes } = JSON.parse((await lines.next()).value) as { port: number; routes: string[] }
  const tell = async (command: string) => { child.stdin!.write(`${command}\n`); await lines.next() }

  const inject = (o: Inject) => new Promise<{ statusCode: number; headers: Record<string, any>; rawPayload: Buffer; body: string; json: () => any }>((resolve, reject) => {
    const raw = Buffer.isBuffer(o.payload)
    const body = o.payload === undefined ? undefined : raw ? o.payload : JSON.stringify(o.payload)
    const headers = { ...(body !== undefined && !raw && { 'content-type': 'application/json' }), ...(o.remoteAddress && { 'x-test-ip': o.remoteAddress }), ...o.headers }
    const r = request({ port, host: '127.0.0.1', method: o.method ?? 'GET', path: o.url, headers, agent: false }, (res) => {
      const parts: Buffer[] = []
      res.on('data', (d) => parts.push(d)).on('end', () => {
        const rawPayload = Buffer.concat(parts)
        resolve({ statusCode: res.statusCode!, headers: res.headers, rawPayload, body: rawPayload.toString(), json: () => JSON.parse(rawPayload.toString()) })
      })
    }).on('error', reject)
    r.end(body)
  })
  // The tests look at the database file directly, so they do not depend on the server to tell the truth about it.
  const use = <T>(fn: (db: DatabaseSync) => T) => { const db = new DatabaseSync(join(dir, 'veilora.db')); try { return fn(db) } finally { db.close() } }
  const store = {
    get: (sql: string, ...p: any[]) => use((db) => db.prepare(sql).get(...p)) as Record<string, any> | undefined,
    all: (sql: string, ...p: any[]) => use((db) => db.prepare(sql).all(...p)) as Record<string, any>[],
    run: (sql: string, ...p: any[]) => use((db) => db.prepare(sql).run(...p)),
  }
  const backups = {
    tick: () => tell('tick'), create: () => tell('backup'),
    list: () => readdirSync(join(dir, 'backups')).filter((n) => /\.(db|xlsx)$/.test(n)).map((name) => ({ name })),
  }
  const close = () => new Promise<void>((resolve) => { child.once('exit', () => resolve()); child.stdin!.end() })
  return { app: { inject, close, routes }, store, backups, remote: { enable: (on: boolean) => tell(`remote ${on ? 'on' : 'off'}`) } }
}
