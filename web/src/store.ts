import { onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import { get } from './api'
import { errorText, loadLocale, packs, t } from './i18n'

export interface Label { id: number; kind: 'category' | 'tag'; name: string; color: string }
export interface Source { id: number; code: string | null; name: string; is_referral: number; is_partner: number; active: number }
export interface Stage { id: number; code: string; builtin: number; translated: number; name: string; color: string; active: number; sort: number }
export interface Partner { id: number; name: string; active: number; lead_fee?: number; staff: { id: number; name: string; active: number }[] }

export const app = reactive({
  ready: false, failed: '', fresh: false, toured: true, version: '', update: '', needs_setup: false, can_setup: false,
  branding: { name: 'Veilora', color: '#c2c0bc', logo: null as string | null },
  user: null as { id: number; username: string; name: string; owner: boolean; role: string | null; role_name: string; perms: string[] } | null,
  sources: [] as Source[], labels: [] as Label[], stages: [] as Stage[], partners: [] as Partner[], users: [] as { id: number; name: string }[],
  /** When the picture of each member of staff was last changed. */
  avatars: {} as Record<string, string>,
})
export const STAGES = ['new', 'following', 'appointed', 'visited', 'won', 'lost']
/** Clients chosen in the list. They stay chosen from page to page, and until the tab is closed. */
export const picked = reactive(new Set<number>(JSON.parse(sessionStorage.getItem('picked') ?? '[]')))
watch(picked, () => sessionStorage.setItem('picked', JSON.stringify([...picked])))
/** As many as the server takes at once. */
export const MOST = 500
export const RELATIONS = ['partner', 'family', 'friend', 'bestie', 'colleague', 'other']
export const COLORS = ['red', 'orange', 'amber', 'green', 'teal', 'blue', 'pink', 'gray']

/** Whether the person signed in may do something. The server decides again; this only keeps out what would fail. */
export const may = (perm: string) => !!app.user?.perms.includes(perm)
export const isOwner = () => !!app.user?.owner
/** What each page takes. The settings have their own tabs. */
const PAGES: [RegExp, string][] = [
  [/^\/(customers.*|graph|print)?$/, 'customers.view'], [/^\/calendar$/, 'customers.view|fittings.view'], [/^\/fittings$/, 'fittings.view'], [/^\/duplicates$/, 'customers.merge'], [/^\/orders/, 'orders.view'], [/^\/products/, 'products.view'],
  [/^\/board$/, 'board'], [/^\/(commissions|slip|shops|partners)$/, 'partners'], [/^\/rewards$/, 'rewards'],
]
export const canOpen = (path: string) => { const p = PAGES.find(([r]) => r.test(path)); return !p || p[1].split('|').some(may) }
export const settingsTabs = () => ['me', 'access', ...(may('lists') ? ['lists'] : []), ...(may('import') || may('export') ? ['data'] : []), ...(isOwner() ? ['users', 'rental', 'brand', 'languages', 'backup', 'update', 'audit'] : [])]
/** Where to go instead of a page that is not for them. */
export const firstPage = () => ['/', '/fittings', '/products', '/settings'].find(canOpen)!
export const roleName = (r: { code?: string | null; name: string }) => (r.code ? t(`role.${r.code}`) : r.name)
export const sourceName = (s: { code?: string | null; name: string }) => (s.code ? t(`source.${s.code}`) : s.name)
export const stageOf = (code?: string | null) => app.stages.find((s) => s.code === code)
export const stageName = (s: { code: string; name: string; translated?: number } | string) => {
  const x = typeof s === 'string' ? stageOf(s) : s
  if (!x) return typeof s === 'string' ? (STAGES.includes(s) ? t(`stage.${s}`) : s) : ''
  return x.translated ? t(`stage.${x.code}`) : x.name
}
export const stageColor = (code?: string | null) => stageOf(code)?.color ?? ({ new: 'blue', following: 'amber', appointed: 'orange', visited: 'teal', won: 'green', lost: 'gray' }[code ?? ''] ?? 'gray')
export const activeStages = (keep?: string | null) => app.stages.filter((s) => s.active || s.code === keep)
export const label = (id: number | null) => app.labels.find((l) => l.id === id)
export const logoUrl = () => (app.branding.logo ? `/api/branding/logo?v=${encodeURIComponent(app.branding.logo)}` : '/icon.svg')

export const dark = ref(document.documentElement.dataset.theme === 'dark')

export async function boot() {
  try {
    const b = await get('/api/boot')
    packs.value = b.languages
    await loadLocale()
    Object.assign(app, { sources: [], labels: [], stages: [], partners: [], users: [], avatars: {}, update: '' }, b, { ready: true, failed: '' })
    applyBrand()
  } catch (e) {
    app.failed = errorText(e)
  }
}

type Rgb = number[]
const rgb = (hex: string): Rgb => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16))
const mix = (a: Rgb, b: Rgb, k: number): Rgb => a.map((v, i) => Math.round(v + (b[i] - v) * k))
const luminance = (c: Rgb) => c.map((v) => v / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)).reduce((n, v, i) => n + v * [0.2126, 0.7152, 0.0722][i], 0)
const contrast = (a: Rgb, b: Rgb) => { const [x, y] = [luminance(a), luminance(b)].sort((m, n) => n - m); return (x + 0.05) / (y + 0.05) }
/** Shifts a color only as far as it takes to stand out from the background. */
function readable(c: Rgb, bg: Rgb, target: Rgb, min: number): Rgb {
  for (let k = 0; k < 1; k += 0.05) { const m = mix(c, target, k); if (contrast(m, bg) >= min) return m }
  return target
}

/** Any theme color has to work on both light and dark pages, so buttons and text get their own adjusted shade. */
export function applyBrand(color = app.branding.color) {
  const { name } = app.branding
  const c = rgb(color), surface = dark.value ? mix(rgb('#1d1d1d'), c, 0.07) : rgb('#ffffff'), far = dark.value ? rgb('#ffffff') : rgb('#000000')
  const gray = Math.max(...c) - Math.min(...c) < 16
  const fill = dark.value && gray ? rgb('#e4e4e4') : readable(c, surface, far, 1.8)
  const accent = dark.value && gray ? rgb('#ededed') : readable(c, dark.value ? surface : rgb('#f0f0f0'), far, 4.8)
  // By day the page is almost white with a breath of the theme color, and pure white is what stands out on it.
  const paper = (hex: string) => mix(rgb(hex), c, 0.02)
  const tones: Record<string, Rgb> = dark.value
    ? { bg: mix(rgb('#151515'), c, 0.06), surface, tint: surface, sunken: mix(rgb('#282828'), c, 0.08), line: mix(rgb('#333333'), c, 0.09) }
    : { bg: paper('#f8f8f8'), surface, tint: surface, sunken: paper('#f0f0f0'), line: paper('#e4e4e4') }
  const s = document.documentElement.style
  for (const k in tones) s.setProperty(`--${k}`, `rgb(${tones[k]})`)
  s.setProperty('--fill', `rgb(${fill})`)
  s.setProperty('--on-fill', contrast(fill, rgb('#ffffff')) >= 4 ? '#fff' : '#1a1a1a')
  s.setProperty('--accent', `rgb(${accent})`)
  document.title = name
  for (const id of ['favicon', 'touch-icon']) document.getElementById(id)?.setAttribute('href', logoUrl())
}

/** The theme color as ink on white paper, whatever the screen looks like. */
export const paperAccent = () => `rgb(${readable(rgb(app.branding.color), rgb('#ffffff'), rgb('#000000'), 4.8)})`

export type Theme = 'system' | 'light' | 'dark'
export const theme = ref<Theme>((localStorage.getItem('theme') as Theme) ?? 'system')
const media = matchMedia('(prefers-color-scheme: dark)')
export function setTheme(v: Theme) {
  theme.value = v
  if (v === 'system') localStorage.removeItem('theme')
  else localStorage.setItem('theme', v)
  dark.value = v === 'dark' || (v === 'system' && media.matches)
  document.documentElement.dataset.theme = dark.value ? 'dark' : 'light'
  applyBrand()
}
media.addEventListener('change', () => theme.value === 'system' && setTheme('system'))

export type Touch = 'auto' | 'on' | 'off'
const finger = matchMedia('(pointer: coarse)')
const root = document.documentElement
export const touch = ref<Touch>((localStorage.getItem('touch') as Touch) ?? 'auto')
/** Larger controls for tablets and touch screens. */
export const touching = ref(root.hasAttribute('data-touch'))
export function setTouch(v: Touch) {
  touch.value = v
  if (v === 'auto') localStorage.removeItem('touch')
  else localStorage.setItem('touch', v)
  touching.value = v === 'on' || (v === 'auto' && finger.matches)
  root.toggleAttribute('data-touch', touching.value)
}
finger.addEventListener('change', () => touch.value === 'auto' && setTouch('auto'))

// The on-screen keyboard covers the page without resizing it, so dialogs follow the part still visible.
const seen = window.visualViewport
const fit = () => {
  if (!seen || seen.scale > 1.01) return
  root.style.setProperty('--seen', `${seen.height}px`)
  root.style.setProperty('--seen-top', `${seen.offsetTop}px`)
}
seen?.addEventListener('resize', fit)
seen?.addEventListener('scroll', fit)
fit()

export const toasts = reactive<{ id: number; text: string; bad: boolean }[]>([])
let seq = 0
export function toast(text: string, bad = false) {
  const id = ++seq
  toasts.push({ id, text, bad })
  setTimeout(() => toasts.splice(toasts.findIndex((x) => x.id === id), 1), bad ? 6000 : 2800)
}

export const asking = ref<{ text: string; action: string; danger: boolean; done: (ok: boolean) => void } | null>(null)
export const ask = (text: string, action: string, danger = false) =>
  new Promise<boolean>((done) => (asking.value = { text, action, danger, done: (ok) => { asking.value = null; done(ok) } }))

/** Runs an action once at a time and reports failure as a toast. Returns true on success. */
export function useAction() {
  const busy = ref(false)
  const run = async (fn: () => Promise<unknown>, done?: string) => {
    if (busy.value) return false
    busy.value = true
    try {
      await fn()
      if (done) toast(done)
      return true
    } catch (e) {
      toast(errorText(e), true)
      return false
    } finally {
      busy.value = false
    }
  }
  return { busy, run }
}

/** Loads on mount and again whenever the tab comes back, since other staff edit the same data. */
export function useLoad<T>(fn: () => Promise<T>) {
  const data = ref<T | null>(null)
  const error = ref('')
  let n = 0
  const load = async () => {
    const mine = ++n
    try {
      const r = await fn()
      if (mine === n) { data.value = r as any; error.value = '' }
    } catch (e) {
      if (mine === n) error.value = errorText(e)
    }
  }
  const visible = () => document.visibilityState === 'visible' && load()
  onMounted(() => { load(); document.addEventListener('visibilitychange', visible) })
  onUnmounted(() => { n++; document.removeEventListener('visibilitychange', visible) })
  return { data, error, load }
}
