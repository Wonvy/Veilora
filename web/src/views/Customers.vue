<script setup lang="ts">
import { computed, inject, nextTick, onMounted, onUnmounted, ref, watch, watchEffect } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { api, get, post } from '../api'
import AlsoFound from '../components/AlsoFound.vue'
import AppointmentForm from '../components/AppointmentForm.vue'
import Chips from '../components/Chips.vue'
import ContextMenu, { type Action } from '../components/ContextMenu.vue'
import Copy from '../components/Copy.vue'
import CustomerForm from '../components/CustomerForm.vue'
import DateInput from '../components/DateInput.vue'
import Icon from '../components/Icon.vue'
import Mark from '../components/Mark.vue'
import Merge from '../components/Merge.vue'
import Modal from '../components/Modal.vue'
import { columns, customerColumns, isUsual, offered, toggleColumn, usualColumns } from '../columns'
import { copy } from '../copy'
import { iso } from '../days'
import { date, dateTime, periodLabel, t } from '../i18n'
import type { Origin } from '../origins'
import { formatPhone, matchAt } from '../search'
import { setPageStatus } from '../status'
import { activeStages, app, ask, boot, COLORS, may, MOST, picked, sourceName, stageColor, stageName, toast, useAction, useLoad } from '../store'
const route = useRoute(), router = useRouter()
const qs = () => new URLSearchParams(Object.entries(route.query).filter(([, v]) => v) as [string, string][])
const { data, error, load } = useLoad(() => get(`/api/customers?${qs()}`))
watch(() => route.query, () => route.path === '/customers' && load())
const exportUrl = computed(() => {
  const p = new URLSearchParams(Object.entries(route.query).filter(([k, v]) => k !== 'page' && v) as [string, string][])
  return `/api/customers/export${p.size ? `?${p}` : ''}`
})
const set = (k: string, v: string) => router.replace({ query: { ...route.query, [k]: v || undefined, ...(k !== 'page' && { page: undefined }) } })
const taking = ref<Origin | null>(null)
const val = (k: string) => String(route.query[k] ?? '')
/** Matches in fields the list does not normally show, so it is clear why a client was found. */
const also = (c: any) => [['f.partner_name', c.partner_name, c.partner_span], ['f.wechat', c.wechat]].filter(([, v, span]) => v && val('q') && (span || matchAt(v, val('q')))) as [string, string, [number, number]?][]
const tags = computed(() => val('tags').split(',').filter(Boolean))
const tagLabels = computed(() => app.labels.filter((l) => l.kind === 'tag'))
const stageTabs = computed(() => app.stages.filter((s) => s.active || s.code === val('stage')))
const toggleTag = (id: number) => { const s = String(id); set('tags', (tags.value.includes(s) ? tags.value.filter((x) => x !== s) : [...tags.value, s]).join(',')) }
const filters = ['stage', 'source', 'partner', 'partner_staff', 'tags', 'owner', 'creator', 'month', 'wedding', 'deleted']
const extraFilters = ['source', 'partner', 'partner_staff', 'tags', 'owner', 'creator', 'month', 'wedding', 'deleted']
const count = computed(() => filters.filter((k) => val(k)).length)
const extraCount = computed(() => extraFilters.filter((k) => val(k)).length)
const activeChips = computed(() => {
  const out: { key: string; label: string; color?: string; drop: () => void }[] = []
  const src = val('source')
  if (src) {
    const s = app.sources.find((x) => String(x.id) === src)
    out.push({ key: 'source', label: `${t('f.source_id')}：${src === 'none' ? t('board.no_source') : s ? sourceName(s) : src}`, drop: () => set('source', '') })
  }
  if (val('partner')) out.push({ key: 'partner', label: `${t('f.partner_shop')}：${shop.value?.name ?? val('partner')}`, drop: () => setShop('') })
  if (shop.value && val('partner_staff')) {
    const st = val('partner_staff')
    out.push({ key: 'partner_staff', label: `${t('f.partner_staff_id')}：${st === 'none' ? t('shops.no_staff') : shop.value.staff.find((x) => String(x.id) === st)?.name ?? st}`, drop: () => set('partner_staff', '') })
  }
  if (val('owner')) {
    const ow = val('owner')
    out.push({ key: 'owner', label: `${t('f.owner_id')}：${ow === 'none' ? t('unassigned') : app.users.find((u) => String(u.id) === ow)?.name ?? ow}`, drop: () => set('owner', '') })
  }
  if (val('creator')) {
    const cr = val('creator')
    out.push({ key: 'creator', label: `${t('f.creator')}：${app.users.find((u) => String(u.id) === cr)?.name ?? cr}`, drop: () => set('creator', '') })
  }
  if (val('month')) out.push({ key: 'month', label: `${t('f.month')}：${periodLabel(val('month'))}`, drop: () => set('month', '') })
  if (val('wedding')) out.push({ key: 'wedding', label: `${t('f.wedding_date')}：${periodLabel(val('wedding'))}`, drop: () => set('wedding', '') })
  for (const tid of tags.value) {
    const l = tagLabels.value.find((x) => String(x.id) === tid)
    if (l) out.push({ key: `tag-${tid}`, label: `#${l.name}`, color: l.color, drop: () => toggleTag(l.id) })
  }
  if (val('deleted')) out.push({ key: 'deleted', label: t('customers.deleted'), color: 'red', drop: () => set('deleted', '') })
  return out
})
/** Dates of what happened start with the newest, everything else with the first. Mirrors the server. */
const DOWN = ['recent', 'added', 'referrals']
const by = computed(() => val('sort') || 'recent')
const down = computed(() => (val('dir') ? val('dir') === 'desc' : DOWN.includes(by.value)))
const order = (k: string, desc = k === by.value ? !down.value : DOWN.includes(k)) =>
  router.replace({ query: { ...route.query, sort: k === 'recent' ? undefined : k, dir: desc === DOWN.includes(k) ? undefined : desc ? 'desc' : 'asc', page: undefined } })
const aria = (k: string) => (by.value !== k ? 'none' : down.value ? 'descending' : 'ascending')
/** Who and which month, spelled out next to the count. Other filters narrow the count as well. */
const shop = computed(() => app.partners.find((p) => String(p.id) === val('partner')))
const setShop = (v: string) => router.replace({ query: { ...route.query, partner: v || undefined, partner_staff: undefined, page: undefined } })
const added = computed(() => [shop.value?.name, shop.value && (val('partner_staff') === 'none' ? t('shops.no_staff') : shop.value.staff.find((x) => String(x.id) === val('partner_staff'))?.name), app.users.find((u) => String(u.id) === val('creator'))?.name, periodLabel(val('month'))].filter(Boolean).join(' · '))
const open = ref(false)
/** Choosing several: a row is ticked instead of opened. Deleted clients cannot be chosen. */
const many = ref(picked.size > 0)
const choosing = computed(() => many.value && !val('deleted'))
const add = (ids: number[]) => { for (const id of ids) { if (picked.size >= MOST && !picked.has(id)) return toast(t('pick.most', { n: MOST }), true); picked.add(id) } }
const toggle = (id: number) => { if (!picked.delete(id)) add([id]) }
const page = computed<number[]>(() => data.value?.items.map((c: any) => c.id) ?? [])
const whole = computed(() => page.value.length > 0 && page.value.every((id) => picked.has(id)))
const togglePage = () => { if (whole.value) page.value.forEach((id) => picked.delete(id)); else add(page.value) }
const { busy, run } = useAction()
const all = () => run(async () => add(await get(`/api/customers/ids?${qs()}`)))
const stop = () => { many.value = false; picked.clear() }
/** A click opens the form right here. A deleted client cannot be edited, so that one opens as a page. */
const editing = ref<any>(null), visiting = ref(0), merging = ref(0)
const hoveredId = ref(0), peeking = ref<any>(null)
let peekSeq = 0
async function openPeek(c: any) {
  const seq = ++peekSeq
  peeking.value = { ...c }
  try {
    const full = await get(`/api/customers/${c.id}`)
    if (seq === peekSeq && peeking.value?.id === c.id) Object.assign(peeking.value, full)
  } catch { /* row data is already shown */ }
}
function editFromPeek() {
  const c = peeking.value
  peeking.value = null
  if (c) edit(c)
}
function onKey(e: KeyboardEvent) {
  if (e.metaKey || e.ctrlKey || e.altKey) return
  if (peeking.value) {
    if (e.code === 'Space' || e.key === ' ') { e.preventDefault(); peeking.value = null; return }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      const items = data.value?.items ?? [], i = items.findIndex((x: any) => x.id === peeking.value.id)
      const next = items[i + (e.key === 'ArrowDown' ? 1 : -1)]
      if (next) { e.preventDefault(); openPeek(next) }
    }
    return
  }
  if (e.code !== 'Space' && e.key !== ' ') return
  const tEl = e.target as HTMLElement | null
  if (tEl && (['INPUT', 'TEXTAREA', 'SELECT'].includes(tEl.tagName) || tEl.isContentEditable)) return
  if (editing.value || visiting.value || merging.value || taking.value || menuPop.value || dating.value || context.value || document.querySelector('dialog[open]')) return
  const cid = hoveredId.value || Number((document.activeElement as Element | null)?.closest('tr[data-cid]')?.getAttribute('data-cid') || 0)
  const row = cid ? data.value?.items?.find((x: any) => x.id === cid) : null
  if (!row) return
  e.preventDefault()
  openPeek(row)
}
onMounted(() => addEventListener('keydown', onKey))
onUnmounted(() => { removeEventListener('keydown', onKey); setPageStatus('') })
const { dragging: draggingCol, on: headDrag, click: headClick } = customerColumns.useColumnDrag()
watchEffect(() => {
  setPageStatus(data.value ? t('status.customers', { n: data.value.total }) : '')
})
const rowTip = (c: any) =>
  `${c.name}${c.phone ? ` · ${formatPhone(c.phone)}` : ''}${c.wedding_date ? ` · ${t('f.wedding_date')} ${date(c.wedding_date)}` : ''} — ${t('status.row_customer')}`
const visit = (c: any) => router.push(`/customers/${c.id}`)
const edit = (c: any) => run(async () => (editing.value = await get(`/api/customers/${c.id}`)))
let dismissed = false
const enter = (c: any) => { if (dismissed) return; if (choosing.value) toggle(c.id); else if (val('deleted') || !may('customers.edit')) visit(c); else edit(c) }
/** The name is still a link, so that Ctrl or the middle button opens the client's page in a new tab. */
const follow = (c: any, e: MouseEvent) => { if (!choosing.value && (e.ctrlKey || e.metaKey || e.shiftKey)) return; e.preventDefault(); enter(c) }
const newOrder = inject<(p?: any) => void>('order')!
const gone = (c: any) => { picked.delete(c.id); if (page.value.length === 1 && data.value.page > 1) set('page', String(data.value.page - 1)); else load() }
async function remove(c: any) { if (await ask(t('customer.delete_ask', { name: c.name }), t('delete'), true) && (await run(() => api('DELETE', `/api/customers/${c.id}`), t('customer.deleted_done')))) gone(c) }
async function restore(c: any) { if (await run(() => post(`/api/customers/${c.id}/restore`), t('saved'))) gone(c) }
const context = ref<{ key: number; x: number; y: number; name: string; groups: Action[][] } | null>(null)
let opened = 0
function actions(c: any): Action[][] {
  const show = { label: t('customer.open'), run: () => visit(c) }
  if (val('deleted')) return [[show, { label: t('restore'), run: () => restore(c) }]]
  return [
    [...(may('customers.edit') ? [{ label: t('edit'), run: () => edit(c) }] : []), show],
    [...(may('orders.edit') ? [{ label: t('order.add'), run: () => newOrder({ customer: c }) }] : []), ...(may('customers.edit') ? [{ label: t('appt.add'), run: () => (visiting.value = c.id) }] : []), { label: t('nav.graph'), run: () => router.push(`/graph?focus=${c.id}`) }],
    [...(c.phone && !c.phone_masked ? [{ label: t('customer.copy_phone'), run: () => copy(c.phone) }] : []), ...(c.wechat ? [{ label: t('customer.copy_wechat'), run: () => copy(c.wechat) }] : [])],
    [...(choosing.value ? [] : [{ label: t('pick.start'), run: () => { many.value = true; add([c.id]) } }]), { label: t('print.do'), run: () => router.push(`/print?ids=${c.id}`) }],
    [...(may('customers.merge') ? [{ label: t('merge.do'), run: () => (merging.value = c.id) }] : []), ...(may('customers.delete') ? [{ label: t('delete'), run: () => remove(c), danger: true }] : [])],
  ]
}
function rightClick(c: any, e: MouseEvent) {
  const at = (e.target as Element).getBoundingClientRect(), [x, y] = e.clientX || e.clientY ? [e.clientX, e.clientY] : [at.left, at.bottom + 4]
  context.value = { key: ++opened, x, y, name: c.name, groups: actions(c) }
}
const clear = () => router.replace({ query: { q: val('q') || undefined, sort: val('sort') || undefined, dir: val('dir') || undefined } })
const pages = computed(() => Math.max(1, Math.ceil((data.value?.total ?? 0) / (data.value?.size ?? 30))))
const pick = (e: Event) => (e.target as HTMLSelectElement).value
/** The introducer or partner shop stands below the source, unless it has a column of its own. */
const has = (k: string) => columns.value.some((x) => x.key === k)
const sourceText = (c: any) => {
  if (c.partner_shop && !has('shop')) return [c.partner_shop, !has('staff') && c.partner_staff_name].filter(Boolean).join(' · ')
  const base = c.source_name ? sourceName({ code: c.source_code, name: c.source_name }) : ''
  const extra = [!has('referrer') && c.referrer_name, has('shop') && !has('staff') && c.partner_staff_name].filter(Boolean).join(' · ')
  return [base, extra].filter(Boolean).join(' · ')
}
const cell = (c: any, k: string) => ({
  wechat: c.wechat, partner_name: c.partner_name, source: sourceText(c), referrer: c.referrer_name, shop: c.partner_shop, staff: c.partner_staff_name,
  wedding: date(c.wedding_date), owner: c.owner_name, creator: c.creator_name, created: dateTime(c.created_at), updated: dateTime(c.updated_at), notes: c.notes,
} as Record<string, string>)[k] ?? ''
/** Quick changes right in the table without shifting columns. The row stays where it is, even if sorted by that field. */
const DATES: Record<string, string> = { wedding: 'wedding_date', created: 'added_on' }
const dating = ref<{ id: number; key: string } | null>(null)
const dayOf = (c: any, k: string) => (k === 'created' ? iso(new Date(c.created_at)) : c.wedding_date)
const isDating = (c: any, k: string) => dating.value?.id === c.id && dating.value?.key === k
const fixed = computed(() => choosing.value || !!val('deleted') || !may('customers.edit'))
async function patchRow(c: any, change: Record<string, unknown>) {
  if (!(await run(async () => { await api('PATCH', `/api/customers/${c.id}`, { version: c.version, ...change }); Object.assign(c, await get(`/api/customers/${c.id}`)) }, t('saved')))) load()
}
async function setDate(c: any, k: string, v: string) {
  if (k === 'created' && !v) return
  dating.value = null
  patchRow(c, { [DATES[k]]: v })
}
const leave = (e: FocusEvent) => { if (!(e.currentTarget as Element).contains(e.relatedTarget as Node)) dating.value = null }

type PopKey = 'stage' | 'source' | 'owner'
const POP_LABEL: Record<PopKey, string> = { stage: 'f.stage', source: 'f.source_id', owner: 'f.owner_id' }
const menuPop = ref<{ c: any; key: PopKey; anchor: HTMLElement } | null>(null), pop = ref<HTMLElement>()
const partnerSub = ref<{ sourceId: number; anchor: HTMLElement } | null>(null), subPop = ref<HTMLElement>()
let subTimer = 0
const addingStage = ref(false), newStageName = ref(''), newStageColor = ref('pink')
const picking = (c: any, key: string) => menuPop.value?.c.id === c.id && menuPop.value?.key === key
const sourcesFor = (id: number | null) => app.sources.filter((s) => s.active || s.id === id)
const partnersFor = (c: any) => app.partners.filter((p) => p.active || p.id === c?.partner_id)
const staffFor = (p: (typeof app.partners)[number], c: any) => p.staff.filter((x) => x.active || x.id === c?.partner_staff_id)
function placeSub() {
  const p1 = pop.value?.getBoundingClientRect(), a = partnerSub.value?.anchor.getBoundingClientRect(), p2 = subPop.value
  if (!p1 || !a || !p2) return
  const fitsRight = p1.right + 4 + p2.offsetWidth <= innerWidth - 8
  const left = fitsRight ? p1.right + 4 : Math.max(8, p1.left - p2.offsetWidth - 4)
  const top = Math.max(8, Math.min(a.top - 6, innerHeight - p2.offsetHeight - 8))
  p2.style.left = `${left}px`
  p2.style.top = `${top}px`
}
async function openSub(sourceId: number, anchor: HTMLElement) {
  clearTimeout(subTimer)
  if (partnerSub.value?.sourceId === sourceId && partnerSub.value.anchor === anchor) return
  partnerSub.value = { sourceId, anchor }
  await nextTick()
  if (!subPop.value) return
  if (!subPop.value.matches(':popover-open')) subPop.value.showPopover()
  placeSub()
}
function keepSub() { clearTimeout(subTimer) }
function closeSubSoon(e?: PointerEvent) { if (e && e.pointerType !== 'mouse') return; clearTimeout(subTimer); subTimer = window.setTimeout(() => (partnerSub.value = null), 140) }
function placePop() {
  if (menuPop.value && !menuPop.value.anchor.isConnected) { closePop(); return }
  const a = menuPop.value?.anchor.getBoundingClientRect(), p = pop.value
  if (!a || !p) return
  const below = a.bottom + 6 + p.offsetHeight <= innerHeight - 8 || a.top < p.offsetHeight + 14
  p.style.left = `${Math.max(8, Math.min(a.left, innerWidth - p.offsetWidth - 8))}px`
  p.style.top = `${Math.max(8, below ? Math.min(a.bottom + 6, innerHeight - p.offsetHeight - 8) : a.top - p.offsetHeight - 6)}px`
  if (partnerSub.value) placeSub()
}
const releaseDismiss = () => setTimeout(() => (dismissed = false), 0)
const awayPop = (e: Event) => {
  const target = e.target as Node
  if (menuPop.value && !pop.value?.contains(target) && !subPop.value?.contains(target) && !menuPop.value.anchor.contains(target)) {
    closePop()
    dismissed = true
    addEventListener('pointerup', releaseDismiss, { once: true, capture: true })
    addEventListener('pointercancel', releaseDismiss, { once: true, capture: true })
  }
}
const escPop = (e: KeyboardEvent) => { if (e.key === 'Escape' && menuPop.value) { e.preventDefault(); closePop() } }
function closePop() {
  clearTimeout(subTimer)
  if (!menuPop.value) return
  menuPop.value = null
  partnerSub.value = null
  addingStage.value = false
  removeEventListener('pointerdown', awayPop, true); removeEventListener('scroll', placePop, true)
  removeEventListener('resize', placePop); removeEventListener('keydown', escPop)
}
onUnmounted(closePop)
async function openPop(c: any, key: PopKey, e: MouseEvent) {
  if (fixed.value || (key === 'owner' && !may('customers.all'))) return
  if (picking(c, key)) { closePop(); return }
  closePop()
  dating.value = null
  addingStage.value = false
  newStageName.value = ''
  menuPop.value = { c, key, anchor: e.currentTarget as HTMLElement }
  await nextTick()
  if (!pop.value) return
  pop.value.showPopover()
  placePop()
  addEventListener('pointerdown', awayPop, true); addEventListener('scroll', placePop, true)
  addEventListener('resize', placePop); addEventListener('keydown', escPop)
  const partnerBtn = key === 'source' && c.partner_id ? pop.value.querySelector<HTMLElement>('.opt.has-sub.on') : null
  if (partnerBtn && c.source_id) openSub(c.source_id, partnerBtn)
  pop.value.querySelector<HTMLElement>('.opt.on, .opt')?.focus({ preventScroll: true })
}
function movePop(e: KeyboardEvent) {
  if ((e.target as HTMLElement).tagName === 'INPUT') return
  const all = [...(pop.value?.querySelectorAll<HTMLButtonElement>('.opt') ?? [])], at = all.indexOf(document.activeElement as HTMLButtonElement)
  const to = ({ ArrowDown: at + 1, ArrowUp: at < 0 ? -1 : at - 1, Home: 0, End: -1 } as Record<string, number>)[e.key]
  if (to !== undefined && all.length) { e.preventDefault(); all.at(to % all.length)?.focus() }
}
function pickVal(val: string | number | null) {
  const cur = menuPop.value
  closePop()
  if (!cur) return
  if (cur.key === 'stage') {
    if (val !== cur.c.stage) patchRow(cur.c, { stage: val })
  } else if (cur.key === 'owner') {
    if (val !== (cur.c.owner_id ?? null)) patchRow(cur.c, { owner_id: val })
  } else if (cur.key === 'source') {
    if (val === (cur.c.source_id ?? null) && !cur.c.partner_id) return
    const s = app.sources.find((x) => x.id === val)
    if (s?.is_referral && !cur.c.referrer_id) { edit(cur.c); return }
    patchRow(cur.c, { source_id: val })
  }
}
function pickPartner(sourceId: number, partnerId: number, staffId: number | null) {
  const cur = menuPop.value
  closePop()
  if (!cur) return
  if (cur.c.source_id === sourceId && (cur.c.partner_id ?? null) === partnerId && (cur.c.partner_staff_id ?? null) === staffId) return
  patchRow(cur.c, { source_id: sourceId, partner_id: partnerId, partner_staff_id: staffId })
}
async function createStage() {
  const cur = menuPop.value, name = newStageName.value.trim()
  if (!cur || !name) return
  let code = ''
  if (await run(async () => { const r = await post<{ code: string }>('/api/stages', { name, color: newStageColor.value }); code = r.code; await boot() })) {
    closePop()
    patchRow(cur.c, { stage: code })
  }
}
const canPick = (key: string) => !fixed.value && (key === 'stage' || key === 'source' || (key === 'owner' && may('customers.all')))
function cellClick(c: any, key: string, e: MouseEvent) {
  if (!canPick(key)) return
  e.stopPropagation()
  openPop(c, key as PopKey, e)
}
function startDate(c: any, key: string) {
  closePop()
  dating.value = { id: c.id, key }
}
/** Right-clicking the head, or the button above the list, opens the choice of columns there. */
const menu = ref<HTMLElement | null>(null)
function arrange(e: MouseEvent) {
  const el = menu.value!, at = (e.currentTarget as HTMLElement).getBoundingClientRect()
  el.showPopover()
  const [x, y] = e.type === 'contextmenu' && (e.clientX || e.clientY) ? [e.clientX, e.clientY] : [at.left, at.bottom + 4]
  el.style.left = `${Math.max(8, Math.min(x, innerWidth - el.offsetWidth - 8))}px`
  el.style.top = `${Math.max(8, Math.min(y, innerHeight - el.offsetHeight - 8))}px`
}
</script>
<template>
  <div class="page">
    <div class="head">
      <div class="head-left">
        <h1>{{ t(val('deleted') ? 'customers.deleted' : 'nav.people') }}</h1>
        <span v-if="data" class="count-pill num">{{ data.total }}</span>
        <span v-if="data && added" class="added-pill small muted">{{ added }} · <b class="num">{{ t('customers.added_n', { n: data.total }) }}</b></span>
      </div>
      <div class="head-actions">
        <RouterLink v-if="may('customers.merge') && !val('deleted')" to="/duplicates" class="btn bare act" :data-tip="t('status.tip_dup')">{{ t('dup.title') }}</RouterLink>
        <button v-if="data?.items.length && !val('deleted')" type="button" class="btn bare act" :class="{ on: choosing }" :aria-pressed="choosing" :data-tip="t('status.tip_pick')" @click="many ? stop() : (many = true)">{{ t(choosing ? 'pick.done' : 'pick.start') }}</button>
        <button v-if="data?.items.length" type="button" class="btn bare act desk" :data-tip="t('status.tip_columns')" @click="arrange">{{ t('columns.title') }}</button>
        <a v-if="may('export') && data?.items.length" class="btn act-exp" :href="exportUrl" :data-tip="t('status.tip_export')" download>{{ t('export.title') }}</a>
        <button type="button" class="btn fold-btn" :aria-expanded="open" :data-tip="t('status.tip_filter')" @click="open = !open">{{ t('filter') }}<b v-if="count" class="num">{{ count }}</b></button>
      </div>
    </div>
    <p v-if="error" class="note bad">{{ error }}</p>
    <section class="sheet-card">
      <div class="card-head" :class="{ open }">
        <div class="stage-bar">
          <div class="stage-tabs" role="tablist" :aria-label="t('f.stage')">
            <button type="button" role="tab" class="stab" :class="{ on: !val('stage') }" :aria-selected="!val('stage')" @click="set('stage', '')">{{ t('orders.all') }}</button>
            <button v-for="s in stageTabs" :key="s.code" type="button" role="tab" class="stab" :class="{ on: val('stage') === s.code }" :aria-selected="val('stage') === s.code" @click="set('stage', val('stage') === s.code ? '' : s.code)"><span class="chip" :class="`c-${s.color}`">{{ stageName(s) }}</span></button>
          </div>
          <div class="stage-end">
            <button type="button" class="filter-btn" :class="{ on: open || extraCount > 0, expanded: open }" :aria-expanded="open" :data-tip="t('status.tip_filter')" @click="open = !open">
              <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 3.5h12L9.5 8.5v4l-3 1.5V8.5z" /></svg>
              <span>{{ t('filter') }}</span>
              <b v-if="extraCount" class="f-badge num">{{ extraCount }}</b>
              <i class="chev" aria-hidden="true" />
            </button>
            <span class="order"><select :value="by" :aria-label="t('sort')" @change="order(pick($event), DOWN.includes(pick($event)))"><option v-for="s in ['recent', 'added', 'name', 'wedding', 'source', ...(may('customers.all') ? ['owner'] : []), 'referrals']" :key="s" :value="s">{{ t(`sort.${s}`) }}</option></select><button type="button" class="dir-btn by on" :aria-label="t(down ? 'sort.desc' : 'sort.asc')" :title="t(down ? 'sort.desc' : 'sort.asc')" @click="order(by)"><i :class="{ down }" /></button></span>
          </div>
        </div>
        <div v-if="!open && activeChips.length" class="active-bar">
          <button v-for="ch in activeChips" :key="ch.key" type="button" class="achip" @click="ch.drop">
            <span v-if="ch.color" class="chip" :class="`c-${ch.color}`">{{ ch.label }}</span>
            <span v-else>{{ ch.label }}</span>
            <span class="x" aria-hidden="true">×</span>
          </button>
          <button type="button" class="btn bare reset-btn" @click="clear">{{ t('filter.clear') }}</button>
        </div>
        <div v-if="open" class="sub-bar">
          <div class="sub-row">
            <select :class="{ on: !!val('source') }" :value="val('source')" :aria-label="t('f.source_id')" @change="set('source', pick($event))"><option value="">{{ t('f.source_id') }}</option><option value="none">{{ t('board.no_source') }}</option><option v-for="s in app.sources" :key="s.id" :value="s.id">{{ sourceName(s) }}</option></select>
            <select v-if="app.partners.length" :class="{ on: !!val('partner') }" :value="val('partner')" :aria-label="t('f.partner_shop')" @change="setShop(pick($event))"><option value="">{{ t('f.partner_shop') }}</option><option v-for="p in app.partners" :key="p.id" :value="p.id">{{ p.name }}</option></select>
            <select v-if="shop" :class="{ on: !!val('partner_staff') }" :value="val('partner_staff')" :aria-label="t('f.partner_staff_id')" @change="set('partner_staff', pick($event))"><option value="">{{ t('f.partner_staff_id') }}</option><option value="none">{{ t('shops.no_staff') }}</option><option v-for="x in shop.staff" :key="x.id" :value="x.id">{{ x.name }}</option></select>
            <select v-if="may('customers.all')" :class="{ on: !!val('owner') }" :value="val('owner')" :aria-label="t('f.owner_id')" @change="set('owner', pick($event))"><option value="">{{ t('f.owner_id') }}</option><option value="none">{{ t('unassigned') }}</option><option v-for="u in app.users" :key="u.id" :value="u.id">{{ u.name }}</option></select>
            <select v-if="may('customers.all')" :class="{ on: !!val('creator') }" :value="val('creator')" :aria-label="t('f.creator')" @change="set('creator', pick($event))"><option value="">{{ t('f.creator') }}</option><option v-for="u in app.users" :key="u.id" :value="u.id">{{ u.name }}</option></select>
            <div class="month-chip" :class="{ on: !!val('month') }"><span class="m-lbl">{{ t('f.month') }}</span><DateInput month :model-value="val('month')" :label="t('f.month')" @update:model-value="set('month', $event)" /></div>
            <div class="month-chip" :class="{ on: !!val('wedding') }"><span class="m-lbl">{{ t('f.wedding_date') }}</span><DateInput month :model-value="val('wedding')" :label="t('f.wedding_date')" @update:model-value="set('wedding', $event)" /></div>
            <div class="sub-end">
              <button v-if="may('customers.delete')" type="button" class="del-btn" :class="{ on: !!val('deleted') }" :aria-pressed="!!val('deleted')" @click="set('deleted', val('deleted') ? '' : '1')">{{ t('customers.deleted') }}</button>
              <button v-if="count" type="button" class="btn bare reset-btn" @click="clear">{{ t('filter.clear') }}</button>
            </div>
          </div>
          <div v-if="tagLabels.length" class="tag-inline">
            <span class="tag-lbl">{{ t('f.tags') }}</span>
            <button v-for="l in tagLabels" :key="l.id" type="button" class="tag" :class="{ on: tags.includes(String(l.id)) }" :aria-pressed="tags.includes(String(l.id))" @click="toggleTag(l.id)"><span class="chip" :class="`c-${l.color}`">#{{ l.name }}</span></button>
          </div>
        </div>
      </div>
      <template v-if="data?.items.length">
        <div class="desk table-wrap"><table>
          <thead v-on="headDrag" @click.capture="headClick" @contextmenu.prevent="arrange"><tr><th v-if="choosing" class="tick"><input type="checkbox" :checked="whole" :aria-label="t('pick.page')" @change="togglePage" /></th><th :aria-sort="aria('name')" :data-tip="t('columns.hint')"><button class="by" :class="{ on: by === 'name' }" @click="order('name')">{{ t('f.name') }}<i :class="{ down }" /></button></th><th v-for="x in columns" :key="x.key" :data-col="x.key" class="col-drag" :class="{ 'col-dragging': draggingCol === x.key }" :data-tip="t(x.sort ? 'columns.sort_drag_hint' : 'columns.drag_hint')" :aria-sort="x.sort ? aria(x.sort) : undefined"><button v-if="x.sort" class="by" :class="{ on: by === x.sort }" @click="order(x.sort)">{{ t(x.name) }}<i :class="{ down }" /></button><template v-else>{{ t(x.name) }}</template></th></tr></thead>
          <tbody><tr v-for="c in data.items" :key="c.id" :data-cid="c.id" :data-tip="rowTip(c)" :class="{ chosen: choosing && picked.has(c.id), peeking: peeking?.id === c.id }" @pointerenter="hoveredId = c.id" @pointerleave="hoveredId === c.id && (hoveredId = 0)" @click="enter(c)" @contextmenu.prevent="rightClick(c, $event)">
            <td v-if="choosing" class="tick"><input type="checkbox" :checked="picked.has(c.id)" :aria-label="c.name" @click.stop @change="toggle(c.id)" /></td>
            <td><RouterLink :to="`/customers/${c.id}`" class="name" @click.capture.stop="follow(c, $event)"><Mark :text="c.name" :q="val('q')" :span="c.span" /></RouterLink> <span v-if="c.referral_count" class="small muted">{{ t('customers.introduced', { n: c.referral_count }) }}</span>
              <div v-if="!has('stage') || c.tag_ids?.length" class="chips-row"><button v-if="!has('stage') && !fixed" type="button" class="chip pick-chip" :class="[`c-${stageColor(c.stage)}`, { open: picking(c, 'stage') }]" :aria-label="t('f.stage')" @click.stop="openPop(c, 'stage', $event)">{{ stageName(c.stage) }}</button><Chips :stage="!has('stage') && fixed ? c.stage : undefined" :tags="c.tag_ids" /></div>
              <div v-for="[k, v, s] in also(c)" :key="k" class="small muted">{{ t(k) }} <Mark :text="v" :q="val('q')" :span="s" /></div></td>
            <td v-for="x in columns" :key="x.key" :class="{ num: ['phone', 'wechat', 'wedding'].includes(x.key), 'num muted': x.key === 'created' || x.key === 'updated', 'phone-col': x.key === 'phone', long: x.key === 'notes', 'dating-cell': isDating(c, x.key), pick: canPick(x.key), open: picking(c, x.key) }" :title="x.key === 'notes' ? c.notes : undefined" @click="cellClick(c, x.key, $event)">
              <button v-if="x.key === 'phone' && c.phone && !c.phone_masked" type="button" class="phone-btn" :title="t('customer.copy_phone')" @click.stop="copy(c.phone)"><Mark :text="formatPhone(c.phone)" :q="val('q')" /><Icon name="copy" /></button>
              <Mark v-else-if="x.key === 'phone'" :text="formatPhone(c.phone)" :q="val('q')" />
              <span v-else-if="x.key === 'stage'" :class="canPick('stage') ? 'pick-val' : ''"><span class="chip stage-cell" :class="`c-${stageColor(c.stage)}`">{{ stageName(c.stage) }}</span></span>
              <template v-else-if="DATES[x.key] && !fixed">
                <button type="button" class="day" :class="{ ghost: isDating(c, x.key) }" :title="t('customers.set_date', { field: t(x.name) })" @click.stop="startDate(c, x.key)">{{ cell(c, x.key) || '—' }}</button>
                <div v-if="isDating(c, x.key)" class="dating" :class="{ end: x.key === 'created' }" @click.stop @focusout="leave" @keydown.esc.capture="dating = null"><DateInput auto :model-value="dayOf(c, x.key)" :label="t(x.name)" :max="x.key === 'created' ? iso(new Date()) : undefined" :required="x.key === 'created'" @update:model-value="setDate(c, x.key, $event)" /></div>
              </template>
              <span v-else-if="canPick(x.key)" class="pick-val">{{ cell(c, x.key) || '—' }}</span>
              <template v-else>{{ cell(c, x.key) }}</template></td></tr></tbody>
        </table></div>
        <ul class="list phone"><li v-for="c in data.items" :key="c.id" @contextmenu.prevent="rightClick(c, $event)"><RouterLink class="item" :class="{ chosen: choosing && picked.has(c.id) }" :to="`/customers/${c.id}`" @click.capture="follow(c, $event)">
          <input v-if="choosing" type="checkbox" class="box" :checked="picked.has(c.id)" tabindex="-1" aria-hidden="true" /><span class="grow"><span class="row between"><b><Mark :text="c.name" :q="val('q')" :span="c.span" /></b><span class="small muted num"><Mark :text="formatPhone(c.phone)" :q="val('q')" /></span></span><Chips :stage="c.stage" :tags="c.tag_ids" />
            <span v-for="[k, v, s] in also(c)" :key="k" class="small muted line">{{ t(k) }} <Mark :text="v" :q="val('q')" :span="s" /></span>
            <span class="small muted line"><template v-if="c.wedding_date">{{ t('f.wedding_date') }} {{ date(c.wedding_date) }}</template><template v-if="c.referrer_name"> · {{ t('customers.by', { name: c.referrer_name }) }}</template><template v-if="c.partner_shop"> · {{ [c.partner_shop, c.partner_staff_name].filter(Boolean).join(' ') }}</template></span>
            <span class="small muted line num">{{ t('created') }} {{ dateTime(c.created_at) }}</span></span></RouterLink></li></ul>
        <div v-if="pages > 1" class="card-foot"><button class="btn" :disabled="data!.page <= 1" @click="set('page', String(data!.page - 1))">{{ t('prev') }}</button><span class="num small muted">{{ data!.page }} / {{ pages }}</span><button class="btn" :disabled="data!.page >= pages" @click="set('page', String(data!.page + 1))">{{ t('next') }}</button></div>
      </template>
      <p v-else-if="data" class="empty">{{ t(val('q') || count ? 'customers.no_match' : 'customers.none') }}</p>
    </section>
    <div v-if="menuPop" ref="pop" class="pop picker" popover="manual" role="dialog" :aria-label="t(POP_LABEL[menuPop.key])" @keydown="movePop">
      <template v-if="menuPop.key === 'stage'">
        <div class="opts"><button v-for="s in activeStages(menuPop.c.stage)" :key="s.code" type="button" class="opt" :class="{ on: menuPop.c.stage === s.code }" @click="pickVal(s.code)"><span class="chip" :class="`c-${s.color}`">{{ stageName(s) }}</span></button></div>
        <template v-if="may('lists')">
          <button v-if="!addingStage" type="button" class="add-stage" @click="addingStage = true; nextTick(placePop)">＋ {{ t('lists.stage_add') }}</button>
          <form v-else class="new-stage" @submit.prevent="createStage">
            <div class="swatches"><button v-for="clr in COLORS" :key="clr" type="button" class="dot-pick" :class="[`c-${clr}`, { on: newStageColor === clr }]" :aria-label="t(`color.${clr}`)" :aria-pressed="newStageColor === clr" @click="newStageColor = clr" /></div>
            <div class="custom"><input v-model="newStageName" class="input" maxlength="20" autocomplete="off" :placeholder="t('lists.stage_add')" :aria-label="t('lists.stage_add')" @vue:mounted="(n: any) => n.el.focus()" /><button class="btn main" type="submit" :disabled="busy || !newStageName.trim()">{{ t('add') }}</button></div>
          </form>
        </template>
      </template>
      <template v-else-if="menuPop.key === 'source'">
        <button type="button" class="opt" :class="{ on: !menuPop.c.source_id }" @pointerenter="closeSubSoon" @click="pickVal(null)">{{ t('unset') }}</button>
        <template v-for="s in sourcesFor(menuPop.c.source_id)" :key="s.id">
          <button v-if="s.is_partner && partnersFor(menuPop.c).length" type="button" class="opt has-sub" :class="{ on: menuPop.c.source_id === s.id, subopen: partnerSub?.sourceId === s.id }" :aria-expanded="partnerSub?.sourceId === s.id"
            @pointerenter="$event.pointerType === 'mouse' && openSub(s.id, $event.currentTarget as HTMLElement)" @pointerleave="closeSubSoon($event)" @click="openSub(s.id, $event.currentTarget as HTMLElement)">{{ sourceName(s) }}</button>
          <button v-else type="button" class="opt" :class="{ on: menuPop.c.source_id === s.id }" @pointerenter="closeSubSoon($event)" @click="pickVal(s.id)">{{ sourceName(s) }}</button>
        </template>
      </template>
      <template v-else-if="menuPop.key === 'owner'">
        <button type="button" class="opt" :class="{ on: !menuPop.c.owner_id }" @click="pickVal(null)">{{ t('unassigned') }}</button>
        <button v-for="u in app.users" :key="u.id" type="button" class="opt" :class="{ on: menuPop.c.owner_id === u.id }" @click="pickVal(u.id)">{{ u.name }}</button>
      </template>
    </div>
    <div v-if="menuPop && partnerSub" ref="subPop" class="pop picker subpicker" popover="manual" role="dialog" :aria-label="t('f.partner_shop')" @pointerenter="keepSub" @pointerleave="closeSubSoon">
      <div v-for="p in partnersFor(menuPop.c)" :key="p.id" class="shop-group">
        <button type="button" class="opt shop-head" :class="{ on: menuPop.c.partner_id === p.id && !menuPop.c.partner_staff_id }" @click="pickPartner(partnerSub.sourceId, p.id, null)">{{ p.name }}</button>
        <button v-for="x in staffFor(p, menuPop.c)" :key="x.id" type="button" class="opt staff-opt" :class="{ on: menuPop.c.partner_id === p.id && menuPop.c.partner_staff_id === x.id }" @click="pickPartner(partnerSub.sourceId, p.id, x.id)">{{ x.name }}</button>
      </div>
    </div>
    <AlsoFound v-if="val('q') && !val('deleted') && may('fittings.view')" kind="fitting" :q="val('q')" @add="taking = $event" />
    <CustomerForm v-if="taking" :from="taking" @close="taking = null" @saved="(id: number) => { taking = null; router.push(`/customers/${id}`) }" />
    <div v-if="choosing" class="picks" role="region" :aria-label="t('pick.start')"><b class="num">{{ t('pick.n', { n: picked.size }) }}</b>
      <button class="btn bare" :disabled="!page.length" @click="togglePage">{{ t(whole ? 'pick.page_off' : 'pick.page') }}</button>
      <button v-if="pages > 1" class="btn bare" :disabled="busy" @click="all">{{ t('pick.all', { n: data!.total }) }}</button>
      <button v-if="picked.size" class="btn bare" @click="picked.clear()">{{ t('pick.none') }}</button>
      <button class="btn main" :disabled="!picked.size" @click="router.push('/print')">{{ t('print.preview') }}</button></div>
    <div ref="menu" class="columns" popover role="group" :aria-label="t('columns.title')"><p class="col-tip">{{ t('columns.menu_tip') }}</p><label v-for="x in offered" :key="x.key" class="check"><input type="checkbox" :checked="has(x.key)" @change="toggleColumn(x.key)" />{{ t(x.name) }}</label>
      <button class="btn bare" :disabled="isUsual" @click="usualColumns">{{ t('columns.usual') }}</button></div>
    <ContextMenu v-if="context" v-bind="context" @close="context = null" />
    <Modal v-if="peeking" :title="peeking.name" @close="peeking = null">
      <div class="stack peek-body">
        <div class="peek-top">
          <span class="chip stage-cell" :class="`c-${stageColor(peeking.stage)}`">{{ stageName(peeking.stage) }}</span>
          <Chips :tags="peeking.tag_ids" />
        </div>
        <dl class="kv peek-kv">
          <dt>{{ t('f.phone') }}</dt><dd class="num">{{ formatPhone(peeking.phone) || '—' }}<Copy v-if="peeking.phone && !peeking.phone_masked" :text="peeking.phone" /></dd>
          <template v-if="peeking.wechat"><dt>{{ t('f.wechat') }}</dt><dd>{{ peeking.wechat }}<Copy :text="peeking.wechat" /></dd></template>
          <template v-if="peeking.partner_name"><dt>{{ t('f.partner_name') }}</dt><dd>{{ peeking.partner_name }}</dd></template>
          <dt>{{ t('f.wedding_date') }}</dt><dd class="num">{{ date(peeking.wedding_date) || '—' }}</dd>
          <dt>{{ t('f.source_id') }}</dt><dd>{{ sourceText(peeking) || '—' }}</dd>
          <dt>{{ t('f.owner_id') }}</dt><dd>{{ peeking.owner_name || t('unassigned') }}</dd>
          <dt>{{ t('created') }}</dt><dd class="num muted">{{ dateTime(peeking.created_at) }}<template v-if="peeking.creator_name"> · {{ peeking.creator_name }}</template></dd>
        </dl>
        <div v-if="peeking.notes" class="note peek-notes">{{ peeking.notes }}</div>
        <div v-if="peeking.orders?.length" class="peek-sec">
          <p class="small muted">{{ t('nav.orders') }}</p>
          <ul class="list"><li v-for="o in peeking.orders" :key="o.id"><RouterLink class="item peek-item" :to="`/orders/${o.id}`" @click="peeking = null"><b class="num">{{ o.no }}</b><span class="grow small muted">{{ o.goods }}</span><span class="chip" :class="`o-${o.status}`">{{ t(`ostate.${o.status}`) }}</span></RouterLink></li></ul>
        </div>
        <div v-if="peeking.referrals?.length" class="peek-sec">
          <p class="small muted">{{ t('customer.referrals') }}</p>
          <div class="row"><span v-for="r in peeking.referrals" :key="r.customer_id" class="small">{{ r.name }}</span></div>
        </div>
      </div>
      <template #footer>
        <span class="peek-hint small muted">Space · ↑↓ · Esc</span>
        <button v-if="!peeking.deleted_at && may('customers.edit')" type="button" class="btn" @click="editFromPeek">{{ t('customer.edit') }}</button>
        <RouterLink class="btn main" :to="`/customers/${peeking.id}`" @click="peeking = null">{{ t('customer.open') }}</RouterLink>
      </template>
    </Modal>
    <CustomerForm v-if="editing" :customer="editing" link @close="editing = null" @saved="editing = null; load()" />
    <AppointmentForm v-if="visiting" :customer="visiting" @close="visiting = 0" @saved="visiting = 0; load()" />
    <Merge v-if="merging" :id="merging" @close="merging = 0" @saved="merging = 0; load()" />
  </div>
</template>
<style scoped>
.columns { position: fixed; inset: auto; margin: 0; padding: 8px; min-width: 184px; max-height: calc(100dvh - 16px); overflow: auto; border: 0; border-radius: var(--r-l); background: var(--surface); color: var(--ink); box-shadow: var(--lift), 0 0 0 1px var(--line); }
.col-tip { padding: 4px 10px 7px; margin-bottom: 4px; border-bottom: 1px solid var(--line); color: var(--muted); font-size: 11.5px; }
.columns .check { display: flex; align-items: center; padding: 7px 10px; border-radius: var(--r-s); cursor: pointer; } .columns .check:hover { background: var(--sunken); } .columns input { margin: 0; } .columns .btn { width: 100%; margin-top: 4px; }
th.col-drag { cursor: grab; user-select: none; transition: background .15s, color .15s; }
th.col-drag:hover { color: var(--ink); background: color-mix(in oklab, var(--sunken) 48%, var(--surface)); }
th.col-dragging { opacity: .65; background: var(--sunken) !important; color: var(--ink) !important; cursor: grabbing; }
td.long { max-width: 260px; overflow: hidden; text-overflow: ellipsis; }
.dating-cell { position: relative; }
.ghost { visibility: hidden; }
.day { display: inline-flex; align-items: center; gap: 4px; margin: -7px -10px; padding: 7px 10px; border: 0; border-radius: var(--r-s); background: none; color: inherit; font: inherit; cursor: pointer; transition: background .15s, color .15s; }
.day::after, .pick-val::after { content: ''; display: inline-block; width: 14px; height: 14px; flex: none; background: var(--muted); opacity: 0; transition: opacity .15s, rotate .15s;
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 14 14' fill='none' stroke='%23000' stroke-width='1.6' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M3 5l4 4 4-4'/%3E%3C/svg%3E") center / contain no-repeat; }
.pick-val { display: inline-flex; align-items: center; gap: 4px; }
.chips-row { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; margin-top: 2px; }
@media (hover: hover) { .day:hover, .day:focus-visible { background: var(--sunken); color: var(--ink); } .day:hover::after, .day:focus-visible::after, td.pick:hover .pick-val::after { opacity: 1; } }
td.pick { cursor: pointer; }
td.pick.open { background: color-mix(in oklab, var(--sunken) 80%, transparent) !important; }
td.pick.open .pick-val::after { opacity: 1; rotate: 180deg; }
.dating { position: absolute; top: 50%; left: 6px; translate: 0 -50%; z-index: 3; width: 166px; }
.dating.end { left: auto; right: 6px; }
.dating :deep(.input) { background: var(--surface); box-shadow: var(--raise), 0 0 0 1.5px var(--accent); }
.pick-chip { border: 0; padding: 2px 6px; margin: -2px 2px -2px -6px; border-radius: var(--r-s); background: none; color: var(--muted); cursor: pointer; transition: background .15s, color .15s; }
.pick-chip::after { content: ''; width: 12px; height: 12px; flex: none; background: currentColor; opacity: 0; transition: opacity .15s, rotate .15s;
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 14 14' fill='none' stroke='%23000' stroke-width='1.6' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M3 5l4 4 4-4'/%3E%3C/svg%3E") center / contain no-repeat; }
@media (hover: hover) { .pick-chip:hover, .pick-chip:focus-visible { background: var(--sunken); color: var(--ink); } .pick-chip:hover::after, .pick-chip:focus-visible::after { opacity: .8; } }
.pick-chip.open { background: var(--sunken); color: var(--ink); }
.pick-chip.open::after { opacity: 1; rotate: 180deg; }
.picker { position: fixed; inset: auto; margin: 0; min-width: 136px; max-width: min(260px, calc(100vw - 16px)); max-height: min(480px, calc(100dvh - 16px)); overflow-y: auto; scrollbar-width: thin; padding: 6px; border: 0; border-radius: var(--r-l); background: var(--surface); color: var(--ink); box-shadow: var(--lift), 0 0 0 1px var(--line); }
.picker:popover-open { animation: rise .16s ease-out; }
.subpicker { min-width: 168px; max-width: min(280px, calc(100vw - 16px)); max-height: min(480px, calc(100dvh - 16px)); }
.opts { max-height: min(400px, calc(100dvh - 110px)); overflow-y: auto; scrollbar-width: thin; }
.opt { display: flex; align-items: center; gap: 14px; width: 100%; min-height: 36px; padding: 6px 12px; border: 0; border-radius: var(--r-s); background: none; color: inherit; text-align: left; white-space: nowrap; }
.opt:is(:hover, :focus-visible), .opt.subopen { background: var(--sunken); outline: 0; }
.opt.on { color: var(--accent); font-weight: 600; }
.opt .chip { font-size: 14px; color: inherit; }
.opt.on:not(.has-sub)::after { content: ''; margin-left: auto; flex: none; width: 14px; height: 14px; background: currentColor;
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 14 14' fill='none' stroke='%23000' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M2.500 7.500l3 3 6-6.500'/%3E%3C/svg%3E") center / contain no-repeat; }
.opt.has-sub::after { content: ''; margin-left: auto; flex: none; width: 14px; height: 14px; background: var(--muted);
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 14 14' fill='none' stroke='%23000' stroke-width='1.6' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M5 3l4 4-4 4'/%3E%3C/svg%3E") center / contain no-repeat; }
.opt.has-sub.on::after { background: currentColor; }
.shop-group + .shop-group { margin-top: 6px; padding-top: 6px; border-top: 1px solid var(--line); }
.shop-head { min-height: 30px; padding: 4px 10px; font-size: 12px; font-weight: 600; color: var(--muted); }
.shop-head:hover { color: var(--ink); }
.shop-head.on { color: var(--accent); }
.staff-opt { padding-left: 20px; min-height: 34px; }
.add-stage { display: block; width: 100%; margin-top: 4px; padding: 7px 12px; border: 0; border-top: 1px solid var(--line); border-radius: 0 0 var(--r-s) var(--r-s); background: none; color: var(--muted); text-align: left; font-size: 13px; }
.add-stage:hover { color: var(--ink); background: var(--sunken); }
.new-stage { margin-top: 6px; padding-top: 6px; border-top: 1px solid var(--line); display: grid; gap: 6px; }
.swatches { display: flex; gap: 5px; padding: 2px 4px; }
.dot-pick { width: 18px; height: 18px; padding: 0; border: 2px solid var(--surface); border-radius: 50%; background: hsl(var(--h) var(--s, 60%) 50%); }
.dot-pick.on { box-shadow: 0 0 0 1.5px var(--ink); }
.custom { display: flex; gap: 6px; align-items: center; }
.custom .input { min-height: 32px; padding: 4px 9px; min-width: 0; }
.custom .btn { min-height: 32px; padding: 4px 10px; flex: none; }
[data-touch] .opt { min-height: 44px; }
.head { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px 16px; }
.head-left { display: flex; align-items: center; gap: 10px; min-width: 0; }
.head h1 { font-size: 24px; line-height: 1.25; }
.count-pill { display: inline-flex; align-items: center; height: 22px; padding: 0 8px; border-radius: var(--r-s); background: var(--sunken); color: var(--muted); font-size: 12px; font-weight: 600; }
.added-pill b { color: var(--ink); font-weight: 600; }
.head-actions { display: flex; align-items: center; gap: 4px; flex-wrap: wrap; }
.act { min-height: 32px; padding: 4px 10px; border-radius: var(--r-s); font-size: 13px; color: var(--muted); }
.act:hover, .act.on { color: var(--ink); background: var(--surface); box-shadow: var(--rest); }
.act-exp { min-height: 32px; padding: 4px 12px; margin-left: 4px; border-radius: var(--r-s); font-size: 13px; background: var(--surface); box-shadow: var(--rest); }
.sheet-card { background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-l); --hi: var(--sunken); }
.card-head { position: sticky; top: var(--top-h); z-index: 4; background: var(--surface); border-radius: var(--r-l) var(--r-l) 0 0; }
.card-head::before { content: ''; position: absolute; inset: -1px -1px auto; height: var(--r-l); background: var(--bg); z-index: -1; pointer-events: none; }
.stage-bar { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 10px 16px; border-top: 1px solid var(--line); border-bottom: 1px solid var(--line); border-radius: var(--r-l) var(--r-l) 0 0; background: var(--surface); margin-top: -1px; }
.stage-tabs { display: flex; align-items: center; gap: 2px; min-width: 0; overflow-x: auto; scrollbar-width: none; }
.stab { flex: none; display: inline-flex; align-items: center; height: 30px; padding: 0 11px; border: 0; border-radius: var(--r-s); background: none; color: var(--muted); font-size: 13px; font-weight: 500; white-space: nowrap; transition: background .15s, color .15s; }
.stab:hover { color: var(--ink); background: color-mix(in oklab, var(--sunken) 65%, transparent); }
.stab.on { background: var(--sunken); color: var(--ink); font-weight: 600; }
.stab .chip { font-size: 13px; color: inherit; }
.stage-end { flex: none; display: flex; align-items: center; gap: 6px; }
.filter-btn { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 10px; border: 0; border-radius: var(--r-s); background: none; color: var(--muted); font-size: 13px; white-space: nowrap; transition: background .15s, color .15s; }
.filter-btn:hover { background: var(--sunken); color: var(--ink); }
.filter-btn.on { background: var(--sunken); color: var(--ink); font-weight: 500; }
.filter-btn .f-badge { display: inline-flex; align-items: center; justify-content: center; min-width: 17px; height: 17px; padding: 0 5px; border-radius: var(--r-s); background: var(--fill); color: var(--on-fill); font-size: 11px; font-weight: 600; }
.filter-btn .chev { width: 12px; height: 12px; background: currentColor; opacity: .65; transition: rotate .16s;
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 14 14' fill='none' stroke='%23000' stroke-width='1.6' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M3 5l4 4 4-4'/%3E%3C/svg%3E") center / contain no-repeat; }
.filter-btn.expanded .chev { rotate: 180deg; }
.active-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 7px 16px; border-bottom: 1px solid var(--line); background: color-mix(in oklab, var(--sunken) 30%, var(--surface)); }
.achip { display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 7px 0 9px; border: 0; border-radius: var(--r-s); background: var(--surface); box-shadow: var(--rest); color: var(--ink); font-size: 12.5px; transition: background .15s, box-shadow .15s; }
.achip:hover { background: var(--sunken); }
.achip .chip { font-size: 12.5px; color: inherit; }
.achip .x { color: var(--muted); font-size: 14px; line-height: 1; }
.achip:hover .x { color: var(--ink); }
.sub-end { display: inline-flex; align-items: center; gap: 6px; margin-left: auto; }
.tag-lbl { font-size: 12px; color: var(--muted); margin-right: 4px; }
.order { display: inline-flex; align-items: center; height: 30px; border-radius: var(--r-s); background: transparent; transition: background .15s; }
.order:hover { background: var(--sunken); }
.order select { width: auto; min-height: 30px; height: 30px; padding: 0 8px; border-radius: var(--r-s) 0 0 var(--r-s); background: none; box-shadow: none; color: var(--muted); font-size: 13px; cursor: pointer; }
.order select:is(:hover, :focus, :open) { color: var(--ink); background: none; box-shadow: none; }
.dir-btn { display: inline-flex; align-items: center; justify-content: center; width: 26px; height: 30px; padding: 0; border: 0; border-radius: 0 var(--r-s) var(--r-s) 0; background: none; color: var(--muted); transition: color .15s; }
.dir-btn:hover { color: var(--ink); }
.del-btn { height: 30px; padding: 0 10px; border: 0; border-radius: var(--r-s); background: none; color: var(--muted); font-size: 13px; white-space: nowrap; transition: background .15s, color .15s; }
.del-btn:hover { background: var(--sunken); color: var(--ink); }
.del-btn.on { background: color-mix(in oklab, var(--bad) 12%, transparent); color: var(--bad); font-weight: 600; }
.sub-bar { display: grid; gap: 8px; padding: 10px 16px; border-bottom: 1px solid var(--line); background: color-mix(in oklab, var(--sunken) 42%, var(--surface)); animation: rise .16s ease-out; }
.sub-row { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 6px; min-width: 0; }
.sub-row select { width: auto; max-width: 152px; min-height: 30px; height: 30px; padding: 0 9px; border-radius: var(--r-s); background: transparent; box-shadow: none; color: var(--muted); font-size: 13px; cursor: pointer; transition: background .15s, color .15s, box-shadow .15s; }
.sub-row select:is(:hover, :open) { color: var(--ink); background: var(--surface); box-shadow: var(--rest); }
.sub-row select.on { background: var(--surface); box-shadow: 0 0 0 1px color-mix(in oklab, var(--accent) 65%, transparent); color: var(--ink); font-weight: 500; }
.month-chip { display: inline-flex; align-items: center; height: 30px; padding: 0 2px 0 9px; border-radius: var(--r-s); background: transparent; transition: background .15s, box-shadow .15s; white-space: nowrap; }
.month-chip:is(:hover, :focus-within) { background: var(--surface); box-shadow: var(--rest); }
.month-chip.on { background: var(--surface); box-shadow: 0 0 0 1px color-mix(in oklab, var(--accent) 65%, transparent); }
.m-lbl { font-size: 12px; color: var(--muted); padding-right: 6px; margin-right: 2px; border-right: 1px solid var(--line); line-height: 14px; }
.month-chip.on .m-lbl { color: var(--ink); }
.month-chip :deep(.date) { width: 98px; }
.month-chip :deep(.date > .input) { min-height: 28px; height: 28px; padding: 0 24px 0 6px; border-radius: 0 var(--r-s) var(--r-s) 0; background: none; box-shadow: none; font-size: 13px; color: var(--ink); }
.month-chip :deep(.date > .input:hover), .month-chip :deep(.date > .input:focus) { background: none; box-shadow: none; }
.month-chip :deep(.date > svg) { right: 6px; width: 13px; height: 13px; }
.tag-inline { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; }
.tag { display: inline-flex; align-items: center; height: 26px; border: 0; border-radius: var(--r-s); padding: 0 8px; background: transparent; transition: background .15s, box-shadow .15s; }
.tag:hover { background: var(--surface); box-shadow: var(--rest); }
.tag.on { background: var(--surface); box-shadow: 0 0 0 1px color-mix(in oklab, var(--accent) 65%, transparent); }
.tag.on .chip { color: var(--ink); font-weight: 600; }
.reset-btn { min-height: 28px; padding: 0 8px; font-size: 12.5px; color: var(--accent); margin-left: auto; }
.table-wrap { overflow-x: auto; }
.table-wrap table { width: 100%; border-collapse: collapse; }
.table-wrap thead th { padding: 10px 16px; font-size: 12px; font-weight: 500; color: var(--muted); background: color-mix(in oklab, var(--sunken) 24%, var(--surface)); border-bottom: 1px solid var(--line); }
.table-wrap tbody td { padding: 11px 16px; border-bottom: 1px solid color-mix(in oklab, var(--line) 75%, transparent); }
.table-wrap td:first-child, .table-wrap td:last-child { border-radius: 0; }
.table-wrap tbody tr:last-child td { border-bottom: 0; }
.table-wrap tbody tr:last-child td:first-child { border-bottom-left-radius: var(--r-l); }
.table-wrap tbody tr:last-child td:last-child { border-bottom-right-radius: var(--r-l); }
@media (hover: hover) { .table-wrap tbody tr:hover td { background: color-mix(in oklab, var(--sunken) 52%, transparent); } }
.phone-col { color: var(--muted); }
.phone-btn { display: inline-flex; align-items: center; gap: 6px; margin: -5px -8px; padding: 5px 8px; border: 0; border-radius: var(--r-s); background: none; color: inherit; font: inherit; cursor: pointer; transition: background .15s, color .15s; }
.phone-btn svg { width: 13px; height: 13px; color: var(--muted); opacity: 0; transition: opacity .15s, color .15s; }
@media (hover: hover) { .phone-btn:hover, .phone-btn:focus-visible { background: var(--sunken); color: var(--ink); } .phone-btn:hover svg, .phone-btn:focus-visible svg { opacity: 1; color: var(--accent); } }
.stage-cell { display: inline-flex; align-items: center; gap: 6px; padding: 3px 9px 3px 8px; border-radius: var(--r-s); font-size: 12.5px; font-weight: 500; line-height: 18px; color: var(--ink); background: hsl(var(--h) var(--s, 60%) 50% / .11); }
[data-theme='dark'] .stage-cell { background: hsl(var(--h) var(--s, 60%) 55% / .16); }
.card-foot { display: flex; align-items: center; justify-content: center; gap: 12px; padding: 12px 16px; border-top: 1px solid var(--line); }
.by { display: inline-flex; align-items: center; gap: 5px; }
th .by { margin: -8px -10px; padding: 8px 10px; border: 0; border-radius: var(--r-s); background: none; color: inherit; font-weight: inherit; transition: background .15s, color .15s; }
th .by.on { color: var(--ink); font-weight: 600; }
/* The arrow shows where the list is sorted, and faintly under the pointer where it could be. */
.by i { width: 12px; height: 12px; background: currentColor; opacity: 0; transition: rotate .18s, opacity .15s; mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12' fill='none' stroke='%23000' stroke-width='1.6' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M6 10V2M2.500 5.500 6 2l3.500 3.500'/%3E%3C/svg%3E") center / contain no-repeat; }
.by.on i { opacity: 1; } .by.on i.down { rotate: 180deg; }
@media (hover: hover) { th .by:hover { background: var(--sunken); color: var(--ink); } th .by:hover:not(.on) i { opacity: .4; } }
.fold-btn, .phone { display: none; }
tbody tr { cursor: pointer; }
tbody tr:active td { background: var(--sunken); }
@media (hover: hover) { tbody tr:hover .name { color: var(--accent); } }
.name { font-weight: 600; color: var(--ink); transition: color .15s; }
.line { display: block; }
td:not(:first-child), th { white-space: nowrap; }
[data-touch] .stab, [data-touch] .filter-btn, [data-touch] .sub-row select, [data-touch] .month-chip, [data-touch] .order, [data-touch] .order select, [data-touch] .dir-btn, [data-touch] .del-btn { height: 42px; min-height: 42px; }
[data-touch] .month-chip :deep(.input) { height: 40px; min-height: 40px; }
[data-touch] .tag { height: 36px; padding: 0 12px; }
.tick { width: 1px; } .tick input, .box { width: 18px; height: 18px; margin: 0; display: block; accent-color: var(--accent); cursor: pointer; flex: none; } .box { pointer-events: none; }
tr.chosen td, tr.peeking td, .item.chosen { background: var(--sunken); }
.peek-top { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
.peek-kv { font-size: 14px; }
.peek-kv dd { display: inline-flex; align-items: center; justify-content: flex-end; gap: 6px; }
.peek-notes { white-space: pre-wrap; line-height: 1.65; color: var(--ink); }
.peek-sec { display: grid; gap: 6px; }
.peek-item { padding: 8px 10px; border-radius: var(--r-s); }
.peek-hint { margin-right: auto; font-size: 12px; opacity: .75; }
.picks { position: sticky; bottom: calc(18px + var(--status)); z-index: 4; display: flex; flex-wrap: wrap; align-items: center; gap: 6px 10px; width: fit-content; max-width: 100%; margin: 0 auto; padding: 8px 10px 8px 18px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--lift), 0 0 0 1px var(--line); --hi: var(--sunken); }
.picks .main { margin-left: 8px; }
/* The table is too wide for an upright tablet. */
@media (max-width: 1100px) { [data-touch] .desk { display: none; } [data-touch] .phone { display: block; } }
@media (max-width: 760px) {
  .picks { bottom: calc(var(--nav) + env(safe-area-inset-bottom) + 10px); }
  .desk { display: none; } .phone { display: block; } .fold-btn { display: inline-flex; }
  .sheet-card { border-radius: var(--r); }
  .card-head { display: none; position: static; } .card-head.open { display: block; }
  .card-head::before { display: none; }
  .stage-bar { flex-wrap: wrap; padding: 10px 12px; }
  .stage-tabs { width: 100%; }
  .stage-end { width: 100%; justify-content: space-between; }
  .sub-bar { padding: 10px 12px; }
  .sub-row { width: 100%; gap: 8px; }
  .sub-row select { width: calc(50% - 4px); max-width: none; background: var(--surface); box-shadow: var(--rest); }
  .sub-end { width: 100%; justify-content: space-between; margin-left: 0; }
  .month-chip { width: 100%; background: var(--surface); box-shadow: var(--rest); } .month-chip :deep(.date) { flex: 1; width: auto; }
  .filter-btn { display: none; }
  .order { flex: 1; background: var(--surface); box-shadow: var(--rest); } .order select { flex: 1; width: auto; min-width: 0; }
}
</style>
