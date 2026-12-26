import { createHash, randomBytes, scrypt, timingSafeEqual } from 'node:crypto'
import { promisify } from 'node:util'
import type { Store } from './db.ts'
import { AppError, now } from './util.ts'

export type Role = 'owner' | 'manager' | 'sales'
export const ROLES = ['owner', 'manager', 'sales'] as const
export interface User { id: number; username: string; name: string; role: Role }

const derive = promisify(scrypt) as (pw: string, salt: Buffer, len: number) => Promise<Buffer>
const sha = (s: string) => createHash('sha256').update(s).digest('hex')
export const SESSION_DAYS = 30

export function checkPassword(v: unknown): string {
  if (typeof v !== 'string' || v.length < 8 || v.length > 200) throw new AppError('weak_password')
  return v
}

export async function hashPassword(pw: string): Promise<string> {
  const salt = randomBytes(16)
  return `${salt.toString('hex')}:${(await derive(pw, salt, 32)).toString('hex')}`
}

export async function verifyPassword(pw: string, stored: string): Promise<boolean> {
  const [salt, hash] = stored.split(':')
  return timingSafeEqual(await derive(pw, Buffer.from(salt, 'hex'), 32), Buffer.from(hash, 'hex'))
}

const DUMMY = `${'00'.repeat(16)}:${'00'.repeat(32)}`

export class Auth {
  store: Store
  fails = new Map<string, { n: number; until: number }>()
  constructor(store: Store) {
    this.store = store
  }

  async login(username: string, password: string, ip: string, remote = false): Promise<{ token: string; user: User }> {
    const name = username.toLowerCase()
    const key = `${ip}|${name}`
    this.attempt(key, 5)
    // From the internet, guesses can come from many addresses, so they also share one limit per account.
    if (remote) this.attempt(`remote|${name}`, 30)
    const u = this.store.get('SELECT * FROM users WHERE username=? AND active=1', username)
    const ok = await verifyPassword(password, u?.password_hash ?? DUMMY)
    if (!u || !ok) throw new AppError('bad_login', 401)
    this.fails.delete(key)
    this.fails.delete(`remote|${name}`)
    return { token: this.createSession(u.id), user: { id: u.id, username: u.username, name: u.name, role: u.role } }
  }

  /** Counts before the slow hash runs, so parallel guesses cannot slip under the limit. */
  private attempt(key: string, max: number) {
    const t = Date.now()
    if (this.fails.size > 5000) for (const [k, v] of this.fails) if (v.until < t) this.fails.delete(k)
    const f = this.fails.get(key)
    const live = f && f.until > t ? f : null
    if (live && live.n >= max) throw new AppError('locked', 429, { minutes: Math.ceil((live.until - t) / 60000) })
    this.fails.set(key, { n: (live?.n ?? 0) + 1, until: t + 15 * 60000 })
  }

  createSession(userId: number): string {
    const token = randomBytes(32).toString('base64url')
    const exp = new Date(Date.now() + SESSION_DAYS * 86400000).toISOString()
    this.store.run('DELETE FROM sessions WHERE expires_at<?', now())
    this.store.run('INSERT INTO sessions VALUES (?,?,?,?)', sha(token), userId, now(), exp)
    return token
  }

  user(token: string | undefined): User | null {
    if (!token) return null
    const r = this.store.get(
      `SELECT u.id,u.username,u.name,u.role FROM sessions s JOIN users u ON u.id=s.user_id
       WHERE s.token_hash=? AND s.expires_at>? AND u.active=1`, sha(token), now())
    return (r as User | undefined) ?? null
  }

  logout(token: string | undefined) {
    if (token) this.store.run('DELETE FROM sessions WHERE token_hash=?', sha(token))
  }
  kick(userId: number, exceptToken?: string) {
    this.store.run('DELETE FROM sessions WHERE user_id=? AND token_hash<>?', userId, exceptToken ? sha(exceptToken) : '')
  }
}
