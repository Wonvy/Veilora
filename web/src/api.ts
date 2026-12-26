export class ApiError extends Error {
  code: string
  details: Record<string, any>
  constructor(code: string, details: Record<string, any> = {}) {
    super(code)
    this.code = code
    this.details = details
  }
}

let onLogout = () => {}
export const setLogoutHandler = (fn: () => void) => (onLogout = fn)

export async function api<T = any>(method: string, url: string, body?: unknown): Promise<T> {
  const raw = body instanceof Blob
  let r: Response
  try {
    r = await fetch(url, {
      method,
      headers: body === undefined ? {} : { 'Content-Type': raw ? 'application/octet-stream' : 'application/json' },
      body: body === undefined ? undefined : raw ? body : JSON.stringify(body),
    })
  } catch {
    throw new ApiError('offline')
  }
  const data = await r.json().catch(() => null)
  if (r.ok) return data
  if (r.status === 401 && data?.code === 'login_required') onLogout()
  throw new ApiError(data?.code ?? 'server_error', data?.details ?? {})
}
export const get = <T = any>(url: string) => api<T>('GET', url)
export const post = <T = any>(url: string, body?: unknown) => api<T>('POST', url, body)
