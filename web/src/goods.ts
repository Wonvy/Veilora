import { locale } from './i18n'

export const TYPES = ['gown', 'dress', 'suit', 'veil', 'jewelry', 'shoes', 'gloves', 'other']
export const METHODS = ['wechat', 'alipay', 'cash', 'card', 'other']
export const APPOINTMENTS = ['fitting', 'alteration', 'consult', 'other']

/** The server counts in whole cents; people type and read yuan. */
export const toCents = (v: unknown) => Math.round(Number(v || 0) * 100)
export const yuan = (c: number) => c / 100
export const money = (c: number) =>
  `${c < 0 ? '-' : ''}¥${(Math.abs(c) / 100).toLocaleString(locale.value === 'zh-CN' ? 'zh-CN' : 'en', { minimumFractionDigits: c % 100 ? 2 : 0, maximumFractionDigits: 2 })}`

export const isoDay = (d = new Date()) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
export const shift = (day: string, n: number) => new Date(Date.parse(day) + n * 86400000).toISOString().slice(0, 10)
export const daysBetween = (a: string, b: string) => Math.round((Date.parse(b) - Date.parse(a)) / 86400000)

/** Photos are shrunk before upload: they live in the database and go into every backup. */
export async function shrink(file: File) {
  const img = await createImageBitmap(file)
  const draw = async (max: number, quality: number) => {
    const k = Math.min(1, max / Math.max(img.width, img.height))
    const c = document.createElement('canvas')
    c.width = Math.max(1, Math.round(img.width * k))
    c.height = Math.max(1, Math.round(img.height * k))
    const g = c.getContext('2d')!
    g.fillStyle = '#fff'
    g.fillRect(0, 0, c.width, c.height)
    g.drawImage(img, 0, 0, c.width, c.height)
    return c.toDataURL('image/jpeg', quality).split(',')[1]
  }
  return { full: await draw(1200, 0.8), thumb: await draw(360, 0.75) }
}
