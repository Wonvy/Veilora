import { computed, ref } from 'vue'
import { may } from './store'

/** Columns the client list can show besides the name: text, the sort it offers, and whether it is only for those who see everyone's clients. */
export const COLUMNS: { key: string; name: string; sort?: string; all?: boolean; on?: boolean }[] = [
  { key: 'stage', name: 'f.stage', on: true }, { key: 'phone', name: 'f.phone', on: true }, { key: 'wechat', name: 'f.wechat' }, { key: 'partner_name', name: 'f.partner_name' },
  { key: 'source', name: 'f.source_id', sort: 'source', on: true }, { key: 'referrer', name: 'f.referrer_id' }, { key: 'shop', name: 'f.partner_shop' }, { key: 'staff', name: 'f.partner_staff_id' },
  { key: 'wedding', name: 'f.wedding_date', sort: 'wedding', on: true }, { key: 'owner', name: 'f.owner_id', sort: 'owner', all: true, on: true }, { key: 'creator', name: 'f.creator', all: true },
  { key: 'created', name: 'created', sort: 'added', on: true }, { key: 'updated', name: 'updated', sort: 'recent' }, { key: 'notes', name: 'f.notes' },
]
const KEY = 'customer_columns', usual = COLUMNS.filter((c) => c.on).map((c) => c.key)
function stored(): string[] {
  try { const l = JSON.parse(localStorage.getItem(KEY) ?? 'null'); return Array.isArray(l) ? l : usual } catch { return usual }
}
/** Kept on this device, so everyone can arrange their own screen. */
const chosen = ref(stored())
export const offered = computed(() => COLUMNS.filter((c) => !c.all || may('customers.all')))
export const columns = computed(() => offered.value.filter((c) => chosen.value.includes(c.key)))
export const isUsual = computed(() => chosen.value.length === usual.length && usual.every((k) => chosen.value.includes(k)))
export function toggleColumn(key: string) {
  chosen.value = chosen.value.includes(key) ? chosen.value.filter((k) => k !== key) : [...chosen.value, key]
  localStorage.setItem(KEY, JSON.stringify(chosen.value))
}
export function usualColumns() { chosen.value = usual; localStorage.removeItem(KEY) }
