import { spawn, spawnSync, type ChildProcess } from 'node:child_process'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { AppError, obj, oneOf, str } from './util.ts'

interface Config { enabled: boolean; mode: 'quick' | 'named'; hostname: string; token: string }
type State = 'off' | 'starting' | 'online' | 'error'

/**
 * Runs Cloudflare's own `cloudflared` client. The settings live in their own file, not in the
 * database, so that the tunnel token never ends up inside backups.
 */
export class Remote {
  file: string
  port: number
  config: Config = { enabled: false, mode: 'quick', hostname: '', token: '' }
  state: State = 'off'
  url = ''
  error = ''
  private child: ChildProcess | null = null
  private retry: NodeJS.Timeout | undefined
  private delay = 5000

  constructor(dir: string, port: number) {
    this.file = join(dir, 'remote.json')
    this.port = port
    if (existsSync(this.file)) this.config = { ...this.config, ...JSON.parse(readFileSync(this.file, 'utf8')) }
  }

  private binary(): string | null {
    const list = [process.env.VEILORA_CLOUDFLARED, 'cloudflared', 'C:\\Program Files (x86)\\cloudflared\\cloudflared.exe',
      'C:\\Program Files\\cloudflared\\cloudflared.exe', '/opt/homebrew/bin/cloudflared', '/usr/local/bin/cloudflared']
    return list.find((b) => b && spawnSync(b, ['--version'], { windowsHide: true, timeout: 5000 }).status === 0) ?? null
  }

  info() {
    const { enabled, mode, hostname, token } = this.config
    return { service: `http://localhost:${this.port}`, enabled, mode, hostname, has_token: !!token, installed: !!this.binary(), state: this.state, url: this.url, error: this.error }
  }

  configure(body: unknown) {
    const b = obj(body)
    const mode = oneOf(b.mode, ['quick', 'named'] as const, 'mode')
    const hostname = str(b.hostname, 'hostname', 200).replace(/^https?:\/\//i, '').replace(/\/.*$/, '').toLowerCase()
    // People paste the whole "cloudflared service install eyJ..." line; the token is its last word.
    const token = str(b.token, 'token', 4000).split(/\s+/).at(-1) || this.config.token
    const enabled = b.enabled === true
    if (enabled && mode === 'named') {
      if (!/^([a-z0-9-]+\.)+[a-z]{2,}$/.test(hostname)) throw new AppError('invalid_field', 400, { field: 'hostname' })
      if (!token) throw new AppError('required_field', 400, { field: 'token' })
    }
    if (enabled && !this.binary()) throw new AppError('no_cloudflared')
    this.config = { enabled, mode, hostname, token }
    writeFileSync(this.file, JSON.stringify(this.config), { mode: 0o600 })
    this.stop()
    this.delay = 5000
    if (enabled) this.start()
  }

  start() {
    if (!this.config.enabled || this.child) return
    const bin = this.binary()
    if (!bin) {
      this.state = 'error'
      this.error = 'cloudflared'
      return
    }
    const named = this.config.mode === 'named'
    this.state = 'starting'
    this.url = this.error = ''
    const child = spawn(bin, named ? ['tunnel', '--no-autoupdate', 'run'] : ['tunnel', '--no-autoupdate', '--url', `http://127.0.0.1:${this.port}`],
      { windowsHide: true, stdio: ['ignore', 'ignore', 'pipe'], env: { ...process.env, ...(named && { TUNNEL_TOKEN: this.config.token }) } })
    this.child = child
    let log = ''
    child.stderr!.on('data', (d) => {
      if (this.child !== child) return
      log = (log + d).slice(-8000)
      if (!named) this.url ||= /https:\/\/[a-z0-9-]+\.trycloudflare\.com/.exec(log)?.[0] ?? ''
      if (this.state !== 'online' && /Registered tunnel connection/i.test(log)) {
        if (named) this.url = `https://${this.config.hostname}`
        if (this.url) { this.state = 'online'; this.delay = 5000 }
      }
    })
    const ended = (message: string) => {
      if (this.child !== child) return
      this.child = null
      this.state = 'error'
      this.url = ''
      this.error = message.slice(-300)
      this.retry = setTimeout(() => this.start(), this.delay)
      this.delay = Math.min(this.delay * 2, 300000)
    }
    child.on('error', (e) => ended(e.message))
    child.on('exit', () => ended(log.split('\n').filter((l) => /ERR|error|failed/i.test(l)).at(-1)?.replace(/^\S+Z\s+/, '') ?? 'exited'))
  }

  stop() {
    clearTimeout(this.retry)
    const c = this.child
    this.child = null
    c?.kill()
    this.state = 'off'
    this.url = this.error = ''
  }
}
