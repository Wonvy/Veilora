import { get } from './api'
import type { Fitting } from './fittings'
import { date, t } from './i18n'
import { may } from './store'

/** Someone already known, among the clients or in the fitting table. The two are kept apart; a copy only remembers where it came from. */
export interface Origin { kind: 'customer' | 'fitting'; id: number; name: string; phone: string; hidden: boolean; wedding_date: string | null; wedding_tbd: boolean; channel: string; date?: string; stylist?: string | null; span?: [number, number] }
export type Kind = Origin['kind']
export const fromFitting = (f: Fitting): Origin => ({ kind: 'fitting', id: f.id, name: f.name, phone: f.phone, hidden: f.phone_masked, wedding_date: f.wedding_date, wedding_tbd: !!f.wedding_tbd, channel: f.channel, date: f.date, stylist: f.stylist })
export const originLabel = (o: { kind: Kind; date?: string | null }) => (o.kind === 'customer' ? t('nav.people') : `${t('nav.fittings')} ${date(o.date)}`)

export async function findOrigins(q: string, kinds: Kind[], most = 5): Promise<Origin[]> {
  const text = encodeURIComponent(q.trim())
  if (!text) return []
  const [clients, visits] = await Promise.all([
    kinds.includes('customer') && may('customers.view') ? get<any[]>(`/api/customers/lookup?q=${text}`) : [],
    kinds.includes('fitting') && may('fittings.view') ? get<{ items: Fitting[] }>(`/api/fittings?q=${text}`).then((r) => r.items) : [],
  ])
  // The same person's visits count once, with the latest.
  const seen = new Set<string>()
  const latest = visits.filter((f) => { const k = `${f.name}\n${f.phone}`; return f.name && !seen.has(k) && seen.add(k) })
  return [
    ...clients.slice(0, most).map((c): Origin => ({ kind: 'customer', id: c.id, name: c.name, phone: c.phone, hidden: true, wedding_date: c.wedding_date, wedding_tbd: false, channel: '', span: c.span ?? undefined })),
    ...latest.slice(0, most).map(fromFitting),
  ]
}
