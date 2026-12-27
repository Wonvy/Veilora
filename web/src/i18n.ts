import { computed, ref, shallowRef } from 'vue'
import { ApiError, get } from './api'
import zh from './locales/zh-CN.json'
import en from './locales/en.json'
import helpZh from './locales/help.zh-CN.json'
import helpEn from './locales/help.en.json'

type Messages = Record<string, string>
export const BUILTIN: Record<string, { name: string; messages: Messages }> = {
  'zh-CN': { name: '简体中文', messages: { ...zh, ...helpZh } },
  en: { name: 'English', messages: { ...en, ...helpEn } },
}
const base = BUILTIN['zh-CN'].messages

export const locale = ref(localStorage.getItem('locale') ?? (navigator.language.startsWith('zh') ? 'zh-CN' : 'en'))
const current = shallowRef<Messages>(BUILTIN[locale.value]?.messages ?? base)
export const packs = ref<{ code: string; name: string; updated_at: string }[]>([])
export const languages = computed(() => {
  const m = new Map(Object.entries(BUILTIN).map(([code, l]) => [code, l.name]))
  for (const p of packs.value) m.set(p.code, p.name)
  return [...m].map(([code, name]) => ({ code, name }))
})

/** An imported pack overlays the built-in texts; whatever it leaves out falls back to Chinese. */
export async function loadLocale(code = locale.value) {
  if (!languages.value.some((l) => l.code === code)) code = 'zh-CN'
  let messages: Messages = BUILTIN[code]?.messages ?? {}
  if (packs.value.some((p) => p.code === code)) {
    const p = await get(`/api/languages/${code}`).catch(() => null)
    if (p) messages = { ...messages, ...p.messages }
  }
  locale.value = code
  localStorage.setItem('locale', code)
  current.value = messages
  document.documentElement.lang = code
}

export function t(key: string, params: Record<string, unknown> = {}): string {
  const s = current.value[key] || base[key] || key
  return s.replace(/\{(\w+)\}/g, (m, k) => (k in params ? String(params[k]) : m))
}
export const has = (key: string) => key in base
export const placeholders = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort().join()

export function errorText(e: unknown): string {
  if (!(e instanceof ApiError)) return t('err.server_error')
  const d = { ...e.details }
  if (d.field) d.field = has(`f.${d.field}`) ? t(`f.${d.field}`) : d.field
  return t(has(`err.${e.code}`) ? `err.${e.code}` : 'err.server_error', d)
}

/** Name of a calendar entry: what kind of visit, or the kind of event. */
export const appointment = (e: { type: string; appointment?: string }) => t(e.appointment ? `appt.${e.appointment}` : `cal.${e.type}`)

const fmt = (o: Intl.DateTimeFormatOptions) => (s: string | null | undefined) => {
  if (!s) return ''
  const d = new Date(s.length === 10 ? `${s}T00:00` : s)
  try {
    return new Intl.DateTimeFormat(locale.value, o).format(d)
  } catch {
    return new Intl.DateTimeFormat('zh-CN', o).format(d)
  }
}
export const date = fmt({ year: 'numeric', month: 'short', day: 'numeric' })
export const dayLabel = fmt({ month: 'long', day: 'numeric', weekday: 'long' })
export const monthLabel = fmt({ year: 'numeric', month: 'long' })
export const monthShort = fmt({ month: 'short' })
export const yearLabel = fmt({ year: 'numeric' })
/** A year (2026) or a month (2026-05), as filters carry it; nothing for anything else. */
export const periodLabel = (s: string) => (/^\d{4}$/.test(s) ? yearLabel(`${s}-01-01`) : /^\d{4}-(0[1-9]|1[0-2])$/.test(s) ? monthLabel(`${s}-01`) : '')
export const weekday = fmt({ weekday: 'short' })
export const dateTime = fmt({ year: 'numeric', month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' })
