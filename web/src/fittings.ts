import { api } from './api'
import { t } from './i18n'
import { originLabel } from './origins'

export interface Fitting {
  id: number; date: string; time: string; name: string; phone: string; phone_masked: boolean; wedding_date: string | null; wedding_tbd: number; channel: string; note: string
  reporter_id: number | null; reporter: string | null; reporter_name: string; stylist_id: number | null; stylist: string | null; turn: number; customer_id: number | null; customer_name: string | null; from_id: number | null; from_date: string | null; seen: number; result: string; version: number
}
export interface Turn { user_id: number; name: string; count: number; off: number; day: number; busy: string | null }
export interface Person { id: number; name: string; active: number }

export const RESULTS = ['booked', 'done', 'won', 'tried', 'left', 'noshow', 'cancelled']
/** Times known only roughly. */
export const WORDS = ['am', 'noon', 'pm', 'eve']
export const timeLabel = (s: string) => (WORDS.includes(s) ? t(`time.${s}`) : s)
export const patch = (f: Fitting, change: Record<string, unknown>) => api('PATCH', `/api/fittings/${f.id}`, { version: f.version, ...change })
/** A few letters for the table. The full words say what the shop's abbreviations mean. */
export const short = (r: string) => t(r === 'tried' ? 'fit.n_tried' : r === 'left' ? 'fit.n_left' : r === 'noshow' ? 'fit.b_noshow' : `fit.r_${r}`)
/** Where an entry was copied from, if anywhere. */
export const origin = (f: Fitting) => (f.customer_id ? originLabel({ kind: 'customer' }) : f.from_date ? originLabel({ kind: 'fitting', date: f.from_date }) : '')
/** The first in the queue who can take this visit. */
export const nextUp = (turns: Turn[], skip: number[] = []) => turns.find((x) => !x.off && !x.busy && !skip.includes(x.user_id))
