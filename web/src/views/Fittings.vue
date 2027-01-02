<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, reactive, ref, watch, watchEffect } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { api, post, get } from '../api'
import ContextMenu, { type Action } from '../components/ContextMenu.vue'
import Copy from '../components/Copy.vue'
import DateInput from '../components/DateInput.vue'
import FittingForm from '../components/FittingForm.vue'
import Icon from '../components/Icon.vue'
import Modal from '../components/Modal.vue'
import MyFittings from '../components/MyFittings.vue'
import Switch from '../components/Switch.vue'
import TurnsForm from '../components/TurnsForm.vue'
import { fittingColumns } from '../columns'
import { copy } from '../copy'
import { addDays, addMonths, iso } from '../days'
import { nextUp, origin, patch, RESULTS, short, timeLabel, WORDS, type Fitting, type Person, type Turn } from '../fittings'
import { date, dayLabel, monthLabel, t, weekday } from '../i18n'
import type { Origin } from '../origins'
import { formatPhone } from '../search'
import { setPageStatus } from '../status'
import { app, ask, may, sourceName, useAction, useLoad } from '../store'
const route = useRoute(), router = useRouter()
/** Searching goes through every month. */
const q = computed(() => String(route.query.q ?? '').trim())
const month = computed(() => (/^\d{4}-\d{2}$/.test(String(route.query.m)) ? String(route.query.m) : iso(new Date()).slice(0, 7)))
/** Those who receive clients start with their own day, those who run the shop with everything. */
const tab = computed(() => (q.value ? 'all' : ['mine', 'all'].includes(String(route.query.tab)) ? String(route.query.tab) : may('fittings.turns') ? 'all' : 'mine'))
const show = (q: Record<string, string | undefined>) => router.replace({ query: { ...route.query, ...q } })
const person = ref<number | ''>(''), result = ref(''), filterOpen = ref(false)
const { data, error, load } = useLoad(() => get<{ today: string; items: Fitting[]; people: Person[]; turns: Turn[]; order: number[] }>(`/api/fittings?month=${month.value}&q=${encodeURIComponent(q.value)}`))
watch([month, q], () => { if (route.path === '/fittings') load() })
const my = ref<{ load: () => void }>()
const reload = () => { load(); my.value?.load() }

const RES_COLOR: Record<string, string> = { booked: 'blue', done: 'teal', won: 'green', tried: 'pink', left: 'orange', noshow: 'red', cancelled: 'gray' }
const items = computed(() => (data.value?.items ?? []).filter((f) => (!person.value || f.stylist_id === person.value || f.reporter_id === person.value) && (!result.value || f.result === result.value)))
const days = computed(() => {
  const out: { date: string; items: Fitting[] }[] = []
  for (const f of items.value) (out.at(-1)?.date === f.date ? out.at(-1)! : out[out.push({ date: f.date, items: [] }) - 1]).items.push(f)
  return out
})
const next = computed(() => nextUp(data.value?.turns ?? []))
const names = computed(() => (data.value?.people ?? []).filter((p) => p.active || data.value!.items.some((f) => f.stylist_id === p.id || f.reporter_id === p.id)))
const filterCount = computed(() => Number(!!person.value) + Number(!!result.value))
const activeChips = computed(() => {
  const out: { key: string; label: string; color?: string; drop: () => void }[] = []
  if (person.value) {
    const p = names.value.find((x) => x.id === person.value)
    out.push({ key: 'person', label: `${t('fit.person')}：${p?.name ?? person.value}`, drop: () => (person.value = '') })
  }
  if (result.value) {
    out.push({ key: 'result', label: t(`fit.r_${result.value}`), color: RES_COLOR[result.value] ?? 'gray', drop: () => (result.value = '') })
  }
  return out
})
const clearFilters = () => { person.value = ''; result.value = '' }
const tomorrow = computed(() => (data.value?.today ? addDays(data.value.today, 1) : ''))
/** Today's pending clients are tinted yellow, tomorrow's green, and rescheduled rows red; once they come in or leave, the tint clears. */
const rowTint = (f: Fitting) => {
  if (!f.name) return ''
  if (f.result === 'noshow') return 'r-resched'
  if (f.result !== 'booked') return ''
  return f.date === data.value?.today ? 'r-today' : f.date === tomorrow.value ? 'r-tomorrow' : ''
}

const form = reactive({ open: false, fitting: undefined as Fitting | undefined, date: undefined as string | undefined, from: undefined as Origin | undefined })
const open = (fitting?: Fitting, day?: string, from?: Origin) => { if (may('fittings.edit')) Object.assign(form, { open: true, fitting, date: day, from }) }
const saved = () => { form.open = false; reload() }

// ---- Spacebar quick preview ----
const hoveredId = ref(0), peeking = ref<Fitting | null>(null)
function editFromPeek() {
  const f = peeking.value
  peeking.value = null
  if (f) open(f)
}
function onKey(e: KeyboardEvent) {
  if (tab.value !== 'all' || e.metaKey || e.ctrlKey || e.altKey) return
  if (peeking.value) {
    if (e.code === 'Space' || e.key === ' ') { e.preventDefault(); peeking.value = null; return }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      const i = items.value.findIndex((x) => x.id === peeking.value!.id)
      const move = items.value[i + (e.key === 'ArrowDown' ? 1 : -1)]
      if (move) { e.preventDefault(); peeking.value = move }
    }
    return
  }
  if (e.code !== 'Space' && e.key !== ' ') return
  const tEl = e.target as HTMLElement | null
  if (tEl && (['INPUT', 'TEXTAREA', 'SELECT'].includes(tEl.tagName) || tEl.isContentEditable)) return
  if (form.open || turning.value || stats.value || old.found || cell.value || menuPop.value || context.value || document.querySelector('dialog[open]')) return
  const fid = hoveredId.value || Number((document.activeElement as Element | null)?.closest('tr[data-fid]')?.getAttribute('data-fid') || 0)
  const row = fid ? items.value.find((x) => x.id === fid) : null
  if (!row) return
  e.preventDefault()
  peeking.value = row
}

// ---- changing a cell where it stands, without moving the columns ----
const { busy, run } = useAction()
type PopKey = 'channel' | 'time' | 'reporter_id' | 'stylist_id' | 'result'
const cell = ref<{ id: number; key: string } | null>(null), draft = ref('')
const menuPop = ref<{ f: Fitting; key: PopKey; anchor: HTMLElement } | null>(null), pop = ref<HTMLElement>()
const canEdit = (key: string) => may('fittings.edit') && (key !== 'reporter_id' || may('fittings.all'))
const editing = (f: Fitting, key: string) => cell.value?.id === f.id && cell.value.key === key
const picking = (f: Fitting, key: PopKey) => menuPop.value?.f.id === f.id && menuPop.value.key === key
const leave = (e: FocusEvent) => { if (!(e.currentTarget as Element).contains(e.relatedTarget as Node)) cell.value = null }

const SLOTS = Array.from({ length: 24 }, (_, i) => `${String(9 + (i >> 1)).padStart(2, '0')}:${i % 2 ? '30' : '00'}`)
const channels = computed(() => {
  const seen = new Set<string>(), out: string[] = []
  const push = (s: string) => { const v = s.trim(); if (v && !seen.has(v)) { seen.add(v); out.push(v) } }
  app.sources.filter((s) => s.active).forEach((s) => push(sourceName(s)))
  data.value?.items.forEach((f) => push(f.channel))
  return out
})

function placePop() {
  if (menuPop.value && !menuPop.value.anchor.isConnected) { closePop(); return }
  const a = menuPop.value?.anchor.getBoundingClientRect(), p = pop.value
  if (!a || !p) return
  const below = a.bottom + 6 + p.offsetHeight <= innerHeight - 8 || a.top < p.offsetHeight + 14
  p.style.left = `${Math.max(8, Math.min(a.left, innerWidth - p.offsetWidth - 8))}px`
  p.style.top = `${Math.max(8, below ? Math.min(a.bottom + 6, innerHeight - p.offsetHeight - 8) : a.top - p.offsetHeight - 6)}px`
}
const awayPop = (e: Event) => {
  const target = e.target as Node
  if (menuPop.value && !pop.value?.contains(target) && !menuPop.value.anchor.contains(target)) closePop()
}
const escPop = (e: KeyboardEvent) => { if (e.key === 'Escape' && menuPop.value) { e.preventDefault(); closePop() } }
function closePop() {
  if (!menuPop.value) return
  menuPop.value = null
  removeEventListener('pointerdown', awayPop, true); removeEventListener('scroll', placePop, true)
  removeEventListener('resize', placePop); removeEventListener('keydown', escPop)
}
async function openPop(f: Fitting, key: PopKey, e: MouseEvent) {
  if (!canEdit(key)) return
  if (picking(f, key)) { closePop(); return }
  closePop()
  cell.value = null
  draft.value = key === 'time' ? timeLabel(f.time) : key === 'channel' ? f.channel : ''
  menuPop.value = { f, key, anchor: e.currentTarget as HTMLElement }
  await nextTick()
  if (!pop.value) return
  pop.value.showPopover()
  placePop()
  addEventListener('pointerdown', awayPop, true); addEventListener('scroll', placePop, true)
  addEventListener('resize', placePop); addEventListener('keydown', escPop)
  pop.value.querySelector<HTMLElement>('.opt.on, .opt, .slot.on, .slot')?.focus({ preventScroll: true })
}
function movePop(e: KeyboardEvent) {
  if ((e.target as HTMLElement).tagName === 'INPUT') return
  const all = [...(pop.value?.querySelectorAll<HTMLButtonElement>('.opt') ?? [])], at = all.indexOf(document.activeElement as HTMLButtonElement)
  const to = ({ ArrowDown: at + 1, ArrowUp: at < 0 ? -1 : at - 1, Home: 0, End: -1 } as Record<string, number>)[e.key]
  if (to !== undefined && all.length) { e.preventDefault(); all.at(to % all.length)?.focus() }
}
function choosePop(change: Record<string, unknown>, same = false) {
  const cur = menuPop.value
  closePop()
  if (cur && !same) put(cur.f, change)
}
function pickVal(val: string | number | null) {
  const cur = menuPop.value
  if (!cur) return
  choosePop({ [cur.key]: val }, cur.f[cur.key] === val)
}
function submitPop() {
  const cur = menuPop.value
  if (!cur) return
  const v = draft.value.trim()
  if (cur.key === 'channel') choosePop({ channel: v }, v === cur.f.channel)
  else if (cur.key === 'time') {
    const val = WORDS.find((w) => t(`time.${w}`) === v) ?? v
    choosePop({ time: val }, val === cur.f.time)
  }
}

async function edit(f: Fitting, key: string) {
  if (!canEdit(key) || editing(f, key)) return
  closePop()
  draft.value = key === 'phone' && f.phone_masked ? '' : String((f as any)[key] ?? '')
  cell.value = { id: f.id, key }
  if (key === 'wedding_date') return
  await nextTick()
  const el = document.querySelector<HTMLInputElement>('.sheet .cell .over input')
  el?.focus(); el?.select()
}
async function put(f: Fitting, change: Record<string, unknown>) {
  cell.value = null
  closePop()
  await run(() => patch(f, change))
  load()
}
function typed(f: Fitting, key: string) {
  if (!editing(f, key)) return
  const v = draft.value.trim()
  const was = key === 'phone' && f.phone_masked ? '' : String((f as any)[key] ?? '')
  if (v === was) { cell.value = null; return }
  put(f, { [key]: v })
}

// ---- the month in numbers ----
const stats = ref(false)
const tally = (key: 'stylist_id' | 'reporter_id') => (data.value?.people ?? []).map((p) => {
  const all = data.value!.items.filter((f) => f[key] === p.id && f.name && !['cancelled', 'noshow'].includes(f.result)), n = (r: string) => all.filter((f) => f.result === r).length
  return { ...p, all: all.length, won: n('won'), tried: n('tried'), left: n('left') }
}).filter((x) => x.all)

const turning = ref(false)
const { offered: fitOffered, columns: fitColumns, isUsual: fitIsUsual, has: fitHas, toggleColumn: toggleFitCol, usualColumns: usualFitCols } = fittingColumns
const { dragging: draggingCol, on: headDrag, click: headClick } = fittingColumns.useColumnDrag()
const colMenu = ref<HTMLElement | null>(null)
function arrangeCols(e: MouseEvent) {
  const el = colMenu.value!, at = (e.currentTarget as HTMLElement).getBoundingClientRect()
  el.showPopover()
  const [x, y] = e.type === 'contextmenu' && (e.clientX || e.clientY) ? [e.clientX, e.clientY] : [at.left, at.bottom + 4]
  el.style.left = `${Math.max(8, Math.min(x, innerWidth - el.offsetWidth - 8))}px`
  el.style.top = `${Math.max(8, Math.min(y, innerHeight - el.offsetHeight - 8))}px`
}
watchEffect(() => {
  setPageStatus(tab.value === 'all' && data.value ? t('status.fittings', { n: items.value.length }) : '')
})
const rowTip = (dDate: string, f: Fitting) =>
  `${+dDate.slice(5, 7)}.${+dDate.slice(8)}${f.time ? ` ${timeLabel(f.time)}` : ''} ${f.name || f.note}${f.stylist ? ` · ${f.stylist}` : ''} · ${t(`fit.r_${f.result}`)} — ${t('status.row_fitting')}`
const context = ref<{ key: number; x: number; y: number; name: string; groups: Action[][] } | null>(null)
let menuSeq = 0
async function removeFitting(f: Fitting) {
  if (await ask(t('fit.delete_ask', { name: f.name || f.note }), t('delete'), true) && (await run(() => api('DELETE', `/api/fittings/${f.id}`)))) reload()
}
function rightClick(f: Fitting, day: string, e: MouseEvent) {
  closePop()
  const at = (e.target as Element).getBoundingClientRect(), [x, y] = e.clientX || e.clientY ? [e.clientX, e.clientY] : [at.left, at.bottom + 4]
  const groups: Action[][] = [
    [...(may('fittings.edit') ? [{ label: t('edit'), run: () => open(f) }] : []), { label: t('fit.open_one'), run: () => router.push(`/fittings/${f.id}`) }],
    [...(may('fittings.edit') ? [{ label: t('fit.add'), run: () => open(undefined, day) }] : [])],
    [...(f.phone && !f.phone_masked ? [{ label: t('customer.copy_phone'), run: () => copy(f.phone) }] : [])],
    [...(may('fittings.delete') ? [{ label: t('delete'), run: () => removeFitting(f), danger: true }] : [])],
  ]
  context.value = { key: ++menuSeq, x, y, name: f.name || f.note, groups }
}
onMounted(() => addEventListener('keydown', onKey))
onUnmounted(() => { removeEventListener('keydown', onKey); closePop(); setPageStatus('') })
const old = reactive({ file: null as File | null, found: null as { create: number; skip: number; unknown: string[] } | null })
async function choose(e: Event) {
  const input = e.target as HTMLInputElement, file = input.files?.[0]
  input.value = ''
  if (file) await run(async () => { old.found = await post('/api/fittings/import', file); old.file = file })
}
const bring = async () => { if (await run(() => post('/api/fittings/import?go=1', old.file!), t('fit.imported', { n: old.found!.create }))) { old.found = old.file = null; load() } }
</script>
<template>
  <div class="page">
    <div class="head">
      <div class="head-left">
        <h1>{{ t('nav.fittings') }}</h1>
        <span v-if="tab === 'all' && data" class="count-pill num">{{ items.length }}</span>
        <Switch :model-value="tab" :name="t('nav.fittings')" :options="[{ value: 'mine', label: t('fit.mine') }, { value: 'all', label: t('fit.table') }]" @update:model-value="show({ tab: $event, q: undefined })" />
      </div>
      <div class="head-actions">
        <template v-if="tab === 'all'">
          <button type="button" class="btn bare act" :data-tip="t('status.tip_stats')" @click="stats = true">{{ t('fit.stats') }}</button>
          <button v-if="may('fittings.turns')" type="button" class="btn bare act" :data-tip="t('status.tip_turns')" @click="turning = true">{{ t('turn.start') }}</button>
          <label v-if="may('fittings.turns')" class="btn bare act" :data-tip="t('status.tip_import')">{{ t('fit.import') }}<input type="file" accept=".xlsx" class="sr" @change="choose($event)" /></label>
          <button v-if="data?.items.length" type="button" class="btn bare act desk" :data-tip="t('status.tip_columns')" @click="arrangeCols">{{ t('columns.title') }}</button>
          <a v-if="may('fittings.all')" class="btn act-exp" :href="`/api/fittings/export?month=${month}`" :data-tip="t('status.tip_export')" download>{{ t('fit.export') }}</a>
        </template>
        <button v-if="may('fittings.edit')" type="button" class="btn main act-main" :data-tip="t('status.tip_add_fitting')" @click="open()"><Icon name="plus" />{{ t('fit.add') }}</button>
      </div>
    </div>
    <MyFittings v-if="tab === 'mine'" ref="my" @edit="open($event)" />
    <template v-else>
      <p v-if="error" class="note bad">{{ error }}</p>
      <section class="sheet-card">
        <div class="card-head">
          <div class="bar-top">
            <div class="bar-left">
              <div v-if="!q" class="month">
                <button type="button" class="m-nav" :aria-label="t('prev')" @click="show({ m: addMonths(month, -1) })"><Icon name="back" /></button>
                <b class="m-title num">{{ monthLabel(`${month}-01`) }}</b>
                <button type="button" class="m-nav" :aria-label="t('next')" @click="show({ m: addMonths(month, 1) })"><Icon name="next" /></button>
              </div>
              <b v-else class="m-title">{{ t('fit.table') }}</b>
              <template v-if="!q && data?.turns.length">
                <span class="sep" aria-hidden="true" />
                <div class="turns">
                  <span v-for="x in data.turns" :key="x.user_id" class="turn-chip" :class="{ next: x === next, off: x.off }">{{ x.name }} <b class="num">{{ x.count }}</b><span v-if="x.off" class="t-tag">{{ t('turn.off') }}</span><span v-else-if="x === next" class="t-tag">{{ t('turn.next') }}</span></span>
                </div>
              </template>
            </div>
            <div class="bar-end">
              <button type="button" class="filter-btn" :class="{ on: filterOpen || filterCount > 0, expanded: filterOpen }" :aria-expanded="filterOpen" :data-tip="t('status.tip_filter')" @click="filterOpen = !filterOpen">
                <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 3.5h12L9.5 8.5v4l-3 1.5V8.5z" /></svg>
                <span>{{ t('filter') }}</span>
                <b v-if="filterCount" class="f-badge num">{{ filterCount }}</b>
                <i class="chev" aria-hidden="true" />
              </button>
            </div>
          </div>
          <div v-if="!filterOpen && activeChips.length" class="active-bar">
            <button v-for="ch in activeChips" :key="ch.key" type="button" class="achip" @click="ch.drop">
              <span v-if="ch.color" class="chip" :class="`c-${ch.color}`">{{ ch.label }}</span>
              <span v-else>{{ ch.label }}</span>
              <span class="x" aria-hidden="true">×</span>
            </button>
            <button type="button" class="btn bare reset-btn" @click="clearFilters">{{ t('filter.clear') }}</button>
          </div>
          <div v-if="filterOpen" class="sub-bar">
            <div class="sub-row">
              <div class="res-tabs" role="tablist" :aria-label="t('f.result')">
                <button type="button" role="tab" class="rtab" :class="{ on: !result }" :aria-selected="!result" @click="result = ''">{{ t('orders.all') }}</button>
                <button v-for="r in RESULTS" :key="r" type="button" role="tab" class="rtab" :class="{ on: result === r }" :aria-selected="result === r" @click="result = result === r ? '' : r"><span class="chip" :class="`c-${RES_COLOR[r] ?? 'gray'}`">{{ t(`fit.r_${r}`) }}</span></button>
              </div>
              <div class="sub-end">
                <select v-model="person" :class="{ on: !!person }" :aria-label="t('fit.person')"><option value="">{{ t('fit.person') }}</option><option v-for="p in names" :key="p.id" :value="p.id">{{ p.name }}</option></select>
                <button v-if="filterCount" type="button" class="btn bare reset-btn" @click="clearFilters">{{ t('filter.clear') }}</button>
              </div>
            </div>
          </div>
        </div>
        <div v-if="days.length" class="table-wrap wideonly"><table class="sheet"><thead v-on="headDrag" @click.capture="headClick" @contextmenu.prevent="arrangeCols"><tr><th :data-tip="t('columns.hint')">{{ t('f.date') }}</th><th :data-tip="t('columns.hint')">{{ t('fit.name') }}</th><th v-for="col in fitColumns" :key="col.key" :data-col="col.key" class="col-drag" :class="{ 'col-dragging': draggingCol === col.key }" :data-tip="t('columns.drag_hint')">{{ t(col.name) }}</th><th :data-tip="t('columns.hint')"></th></tr></thead>
          <tbody v-for="d in days" :key="d.date"><tr v-for="(f, i) in d.items" :key="f.id" :data-fid="f.id" :data-tip="rowTip(d.date, f)" :class="[rowTint(f), { peeking: peeking?.id === f.id }]" @pointerenter="hoveredId = f.id" @pointerleave="hoveredId === f.id && (hoveredId = 0)" @contextmenu.prevent="rightClick(f, d.date, $event)">
            <td v-if="!i" :rowspan="d.items.length" class="date" :class="{ now: d.date === data!.today }"><div class="date-cell"><b class="num">{{ +d.date.slice(5, 7) }}.{{ +d.date.slice(8) }}</b><span class="small muted">{{ q ? d.date.slice(0, 4) : weekday(d.date) }}</span><button v-if="may('fittings.edit')" type="button" class="btn bare day-add" :title="t('fit.add')" :aria-label="`${t('fit.add')} ${dayLabel(d.date)}`" @click="open(undefined, d.date)"><Icon name="plus" /></button></div></td>
            <td class="name-col" :class="{ cell: editing(f, 'name') }" @click="edit(f, 'name')">
              <span :class="{ ghost: editing(f, 'name') }"><span :class="['cname', `f-${f.result}`]">{{ f.name || '\u00a0' }}</span><span v-if="origin(f)" class="small muted src" :title="t('origin.from', { from: origin(f) })">{{ origin(f) }}</span></span>
              <div v-if="editing(f, 'name')" class="over"><input v-model="draft" class="input" maxlength="60" :aria-label="t('fit.name')" @keydown.enter="typed(f, 'name')" @keydown.esc="cell = null" @blur="typed(f, 'name')" /></div></td>
            <template v-for="col in fitColumns" :key="col.key">
              <td v-if="col.key === 'phone'" class="num phone-col" :class="{ cell: editing(f, 'phone') }" @click="edit(f, 'phone')">
                <span :class="{ ghost: editing(f, 'phone'), 'phone-wrap': f.phone && !f.phone_masked }"><span>{{ formatPhone(f.phone) || '\u00a0' }}</span><button v-if="f.phone && !f.phone_masked" type="button" class="copy-ico" :title="t('customer.copy_phone')" :aria-label="t('customer.copy_phone')" @click.stop="copy(f.phone)"><Icon name="copy" /></button></span>
                <div v-if="editing(f, 'phone')" class="over"><input v-model="draft" class="input" maxlength="30" :aria-label="t('f.phone')" @keydown.enter="typed(f, 'phone')" @keydown.esc="cell = null" @blur="typed(f, 'phone')" /></div></td>
              <td v-else-if="col.key === 'wedding_date'" class="num" :class="{ cell: editing(f, 'wedding_date'), pick: canEdit('wedding_date') }" @click="edit(f, 'wedding_date')">
                <span :class="{ ghost: editing(f, 'wedding_date') }">{{ (f.wedding_tbd ? t('fit.tbd') : date(f.wedding_date)) || '\u00a0' }}</span>
                <div v-if="editing(f, 'wedding_date')" class="over wide"><DateInput auto :model-value="f.wedding_date" :label="t('f.wedding_date')" @update:model-value="put(f, { wedding_date: $event, wedding_tbd: false })" @keydown.esc="cell = null" @focusout="leave" /></div></td>
              <td v-else-if="col.key === 'channel'" :class="{ pick: canEdit('channel'), open: picking(f, 'channel') }" @click="openPop(f, 'channel', $event)"><span>{{ f.channel || '\u00a0' }}</span></td>
              <td v-else-if="col.key === 'time'" class="num" :class="{ pick: canEdit('time'), open: picking(f, 'time') }" @click="openPop(f, 'time', $event)"><span>{{ timeLabel(f.time) || '\u00a0' }}</span></td>
              <td v-else-if="col.key === 'reporter_id'" :class="{ pick: canEdit('reporter_id'), open: picking(f, 'reporter_id') }" @click="openPop(f, 'reporter_id', $event)">
                <span v-if="f.reporter || f.reporter_name" class="by">{{ f.reporter || f.reporter_name }}</span><span v-else>&nbsp;</span></td>
              <td v-else-if="col.key === 'stylist_id'" :class="{ pick: canEdit('stylist_id'), open: picking(f, 'stylist_id') }" @click="openPop(f, 'stylist_id', $event)">
                <span v-if="f.stylist" class="by">{{ f.stylist }}</span><span v-else>&nbsp;</span></td>
              <td v-else-if="col.key === 'note'" class="notes" :class="{ cell: editing(f, 'note') }" @click="edit(f, 'note')"><span :class="{ ghost: editing(f, 'note') }">{{ f.note || '\u00a0' }}</span>
                <div v-if="editing(f, 'note')" class="over full"><input v-model="draft" class="input" maxlength="500" :aria-label="t('f.notes')" @keydown.enter="typed(f, 'note')" @keydown.esc="cell = null" @blur="typed(f, 'note')" /></div></td>
              <td v-else-if="col.key === 'result'" :class="{ pick: canEdit('result'), open: picking(f, 'result') }" @click="openPop(f, 'result', $event)"><span v-if="f.name" class="chip res-pill" :class="[`c-${RES_COLOR[f.result] ?? 'gray'}`, { strike: f.result === 'cancelled' }]" :title="t(`fit.r_${f.result}`)">{{ short(f.result) }}</span><span v-else>&nbsp;</span></td>
            </template>
            <td class="act-col"><RouterLink class="btn bare open-link" :to="`/fittings/${f.id}`">{{ t('fit.open_one') }}</RouterLink></td></tr></tbody></table></div>
        <div class="phoneonly stack"><section v-for="d in days" :key="d.date" class="m-day"><header><h2>{{ dayLabel(d.date) }}</h2><button v-if="may('fittings.edit')" class="btn bare" :aria-label="t('fit.add')" @click="open(undefined, d.date)"><Icon name="plus" /></button></header>
          <ul class="list"><li v-for="f in d.items" :key="f.id" @contextmenu.prevent="rightClick(f, d.date, $event)"><RouterLink class="item" :to="`/fittings/${f.id}`"><span class="num clock">{{ timeLabel(f.time) || '–' }}</span><span class="grow"><b :class="`f-${f.result}`">{{ f.name || f.note }}</b><br /><span class="small muted">{{ [f.stylist, origin(f), f.name ? f.note : '', f.result === 'booked' ? '' : short(f.result)].filter(Boolean).join(' · ') }}</span></span></RouterLink></li></ul></section></div>
        <p v-if="data && !days.length" class="empty">{{ t(q || person || result ? 'fit.none_found' : 'fit.none') }}</p>
      </section>
      <ContextMenu v-if="context" v-bind="context" @close="context = null" />
      <div ref="colMenu" class="columns" popover role="group" :aria-label="t('columns.title')"><p class="col-tip">{{ t('columns.menu_tip') }}</p><label v-for="x in fitOffered" :key="x.key" class="check"><input type="checkbox" :checked="fitHas(x.key)" @change="toggleFitCol(x.key)" />{{ t(x.name) }}</label>
        <button class="btn bare" :disabled="fitIsUsual" @click="usualFitCols">{{ t('columns.usual') }}</button></div>
      <div v-if="menuPop" ref="pop" class="pop picker" :class="{ time: menuPop.key === 'time' }" popover="manual" role="dialog" :aria-label="t(menuPop.key === 'channel' ? 'fit.channel' : menuPop.key === 'time' ? 'fit.time' : `f.${menuPop.key}`)" @keydown="movePop">
        <template v-if="menuPop.key === 'result'">
          <button v-for="r in RESULTS" :key="r" type="button" class="opt" :class="{ on: menuPop.f.result === r }" @click="pickVal(r)"><span class="chip" :class="`c-${RES_COLOR[r] ?? 'gray'}`">{{ t(`fit.r_${r}`) }}</span></button>
        </template>
        <template v-else-if="menuPop.key === 'reporter_id' || menuPop.key === 'stylist_id'">
          <button type="button" class="opt" :class="{ on: !menuPop.f[menuPop.key] }" @click="pickVal(null)">{{ t('unset') }}</button>
          <button v-for="p in names" :key="p.id" type="button" class="opt" :class="{ on: menuPop.f[menuPop.key] === p.id }" @click="pickVal(p.id)">{{ p.name }}</button>
        </template>
        <template v-else-if="menuPop.key === 'channel'">
          <div class="opts"><button type="button" class="opt" :class="{ on: !menuPop.f.channel }" @click="pickVal('')">{{ t('unset') }}</button>
            <button v-for="c in channels" :key="c" type="button" class="opt" :class="{ on: menuPop.f.channel === c }" @click="pickVal(c)">{{ c }}</button></div>
          <form class="custom" @submit.prevent="submitPop"><input v-model="draft" class="input" maxlength="30" autocomplete="off" :placeholder="t('fit.channel')" :aria-label="t('fit.channel')" /><button class="btn main" type="submit">{{ t('save') }}</button></form>
        </template>
        <template v-else-if="menuPop.key === 'time'">
          <div class="words"><button v-for="w in WORDS" :key="w" type="button" class="slot" :class="{ on: menuPop.f.time === w }" @click="pickVal(w)">{{ timeLabel(w) }}</button></div>
          <div class="slots"><button v-for="s in SLOTS" :key="s" type="button" class="slot num" :class="{ on: menuPop.f.time === s }" @click="pickVal(s)">{{ s }}</button></div>
          <form class="custom" @submit.prevent="submitPop"><input v-model="draft" class="input num" maxlength="20" autocomplete="off" placeholder="14:30" :aria-label="t('fit.time')" /><button v-if="menuPop.f.time" type="button" class="btn bare" @click="pickVal('')">{{ t('date.clear') }}</button><button class="btn main" type="submit">{{ t('save') }}</button></form>
        </template>
      </div>
    </template>
    <FittingForm v-if="form.open" :fitting="form.fitting" :date="form.date" :from="form.from" @close="form.open = false" @saved="saved" />
    <TurnsForm v-if="turning && data" :turns="data.turns" :people="data.people" :order="data.order" :today="data.today" @close="turning = false" @saved="turning = false; load()" />
    <Modal v-if="peeking" :title="peeking.name || dayLabel(peeking.date)" @close="peeking = null">
      <div class="stack">
        <div class="peek-top">
          <span class="chip res-pill" :class="[`c-${RES_COLOR[peeking.result] ?? 'gray'}`, { strike: peeking.result === 'cancelled' }]">{{ t(`fit.r_${peeking.result}`) }}</span>
          <span class="small muted num">{{ dayLabel(peeking.date) }}<template v-if="peeking.time"> · {{ timeLabel(peeking.time) }}</template></span>
        </div>
        <dl class="kv peek-kv">
          <dt>{{ t('f.phone') }}</dt><dd class="num">{{ formatPhone(peeking.phone) || '—' }}<Copy v-if="peeking.phone && !peeking.phone_masked" :text="peeking.phone" /></dd>
          <dt>{{ t('f.wedding_date') }}</dt><dd class="num">{{ (peeking.wedding_tbd ? t('fit.tbd') : date(peeking.wedding_date)) || '—' }}</dd>
          <dt>{{ t('fit.channel') }}</dt><dd>{{ peeking.channel || '—' }}</dd>
          <dt>{{ t('f.reporter_id') }}</dt><dd>{{ peeking.reporter || peeking.reporter_name || '—' }}</dd>
          <dt>{{ t('f.stylist_id') }}</dt><dd>{{ peeking.stylist || '—' }}</dd>
        </dl>
        <div v-if="peeking.note" class="note peek-notes">{{ peeking.note }}</div>
      </div>
      <template #footer>
        <span class="peek-hint small muted">Space · ↑↓ · Esc</span>
        <button v-if="may('fittings.edit')" type="button" class="btn" @click="editFromPeek">{{ t('edit') }}</button>
        <RouterLink class="btn main" :to="`/fittings/${peeking.id}`" @click="peeking = null">{{ t('fit.open_one') }}</RouterLink>
      </template>
    </Modal>
    <Modal v-if="stats" :title="`${monthLabel(`${month}-01`)} · ${t('fit.stats')}`" @close="stats = false"><div class="stack"><table v-for="k in (['stylist_id', 'reporter_id'] as const)" :key="k"><thead><tr><th>{{ t(`f.${k}`) }}</th><th v-for="x in ['received', 'won', 'tried', 'left']" :key="x" class="r">{{ t(`fit.n_${x}`) }}</th></tr></thead>
      <tbody><tr v-for="x in tally(k)" :key="x.id"><td><span class="by">{{ x.name }}</span></td><td class="num r">{{ x.all }}</td><td class="num r">{{ x.won }}</td><td class="num r">{{ x.tried }}</td><td class="num r">{{ x.left }}</td></tr></tbody></table><p class="small muted">{{ t('fit.stats_note') }}</p></div></Modal>
    <Modal v-if="old.found" slim :title="t('fit.import')" @close="old.found = null"><div class="stack"><p>{{ t('fit.found', { n: old.found.create, skip: old.found.skip }) }}</p><p v-if="old.found.unknown.length" class="small muted">{{ t('fit.unknown', { names: old.found.unknown.join('、') }) }}</p></div>
      <template #footer><button class="btn main" :disabled="busy || !old.found.create" @click="bring">{{ t('fit.bring', { n: old.found.create }) }}</button></template></Modal>
  </div>
</template>
<style scoped>
.head { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px 16px; }
.head-left { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; min-width: 0; }
.head h1 { font-size: 24px; line-height: 1.25; }
.count-pill { display: inline-flex; align-items: center; height: 22px; padding: 0 8px; border-radius: var(--r-s); background: var(--sunken); color: var(--muted); font-size: 12px; font-weight: 600; }
.head-actions { display: flex; align-items: center; gap: 4px; flex-wrap: wrap; }
.act { min-height: 32px; padding: 4px 10px; border-radius: var(--r-s); font-size: 13px; color: var(--muted); cursor: pointer; }
.act:hover { color: var(--ink); background: var(--surface); box-shadow: var(--rest); }
.act-exp { min-height: 32px; padding: 4px 12px; margin-left: 4px; border-radius: var(--r-s); font-size: 13px; background: var(--surface); box-shadow: var(--rest); }
.act-main { min-height: 32px; padding: 4px 12px; margin-left: 4px; border-radius: var(--r-s); font-size: 13px; }
.sheet-card { background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-l); --hi: var(--sunken); }
.card-head { position: sticky; top: var(--top-h); z-index: 4; background: var(--surface); border-radius: var(--r-l) var(--r-l) 0 0; }
.card-head::before { content: ''; position: absolute; inset: -1px -1px auto; height: var(--r-l); background: var(--bg); z-index: -1; pointer-events: none; }
.bar-top { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px 14px; padding: 10px 16px; border-top: 1px solid var(--line); border-bottom: 1px solid var(--line); border-radius: var(--r-l) var(--r-l) 0 0; background: var(--surface); margin-top: -1px; }
.bar-left { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; min-width: 0; }
.month { display: inline-flex; align-items: center; gap: 2px; margin-left: -6px; }
.m-nav { display: inline-flex; align-items: center; justify-content: center; width: 28px; height: 28px; padding: 0; border: 0; border-radius: var(--r-s); background: none; color: var(--muted); transition: background .15s, color .15s; }
.m-nav:hover { background: var(--sunken); color: var(--ink); }
.m-nav svg { width: 16px; height: 16px; }
.m-title { min-width: 84px; text-align: center; font-size: 15px; font-weight: 600; color: var(--ink); }
.sep { width: 1px; height: 16px; background: var(--line); flex: none; }
.turns { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
.turn-chip { display: inline-flex; align-items: center; gap: 5px; height: 26px; padding: 0 8px; border-radius: var(--r-s); background: color-mix(in oklab, var(--sunken) 65%, transparent); color: var(--muted); font-size: 12.5px; white-space: nowrap; }
.turn-chip b { font-weight: 600; }
.turn-chip.next { background: var(--accent-soft); box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--accent) 45%, transparent); color: var(--ink); font-weight: 500; }
.turn-chip.off { opacity: .45; }
.t-tag { font-size: 11px; opacity: .8; }
.bar-end { flex: none; display: flex; align-items: center; gap: 6px; margin-left: auto; }
.filter-btn { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 10px; border: 0; border-radius: var(--r-s); background: none; color: var(--muted); font-size: 13px; white-space: nowrap; transition: background .15s, color .15s; }
.filter-btn:hover { background: var(--sunken); color: var(--ink); }
.filter-btn.on { background: var(--sunken); color: var(--ink); font-weight: 500; }
.filter-btn .f-badge { display: inline-flex; align-items: center; justify-content: center; min-width: 17px; height: 17px; padding: 0 5px; border-radius: var(--r-s); background: var(--fill); color: var(--on-fill); font-size: 11px; font-weight: 600; }
.filter-btn .chev { width: 12px; height: 12px; background: currentColor; opacity: .65; transition: rotate .16s;
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 14 14' fill='none' stroke='%23000' stroke-width='1.6' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M3 5l4 4 4-4'/%3E%3C/svg%3E") center / contain no-repeat; }
.filter-btn.expanded .chev { rotate: 180deg; }
.active-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 7px 16px; border-bottom: 1px solid var(--line); background: color-mix(in oklab, var(--sunken) 30%, var(--surface)); }
.achip { display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 7px 0 9px; border: 0; border-radius: var(--r-s); background: var(--surface); box-shadow: var(--rest); color: var(--ink); font-size: 12.5px; transition: background .15s; }
.achip:hover { background: var(--sunken); }
.achip .chip { font-size: 12.5px; color: inherit; }
.achip .x { color: var(--muted); font-size: 14px; line-height: 1; }
.sub-bar { padding: 10px 16px; border-bottom: 1px solid var(--line); background: color-mix(in oklab, var(--sunken) 42%, var(--surface)); animation: rise .16s ease-out; }
.sub-row { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 12px; }
.res-tabs { display: flex; flex-wrap: wrap; align-items: center; gap: 2px; }
.rtab { display: inline-flex; align-items: center; height: 28px; padding: 0 10px; border: 0; border-radius: var(--r-s); background: none; color: var(--muted); font-size: 13px; white-space: nowrap; transition: background .15s, color .15s; }
.rtab:hover { background: var(--surface); color: var(--ink); }
.rtab.on { background: var(--surface); box-shadow: var(--rest); color: var(--ink); font-weight: 600; }
.rtab .chip { font-size: 13px; color: inherit; }
.sub-end { display: inline-flex; align-items: center; gap: 6px; margin-left: auto; }
.sub-end select { width: auto; max-width: 150px; min-height: 30px; height: 30px; padding: 0 9px; border-radius: var(--r-s); background: var(--surface); box-shadow: var(--rest); color: var(--muted); font-size: 13px; cursor: pointer; }
.sub-end select.on { box-shadow: 0 0 0 1px color-mix(in oklab, var(--accent) 65%, transparent); color: var(--ink); font-weight: 500; }
.reset-btn { min-height: 28px; padding: 0 8px; font-size: 12.5px; color: var(--accent); }
.table-wrap { overflow-x: auto; scrollbar-width: thin; }
.src { margin-left: 10px; font-size: 11.5px; }
.phone-col { color: var(--muted); }
.phone-wrap { display: inline-flex; align-items: center; gap: 2px; }
.copy-ico { display: inline-flex; align-items: center; justify-content: center; width: 18px; height: 18px; padding: 0; border: 0; border-radius: 4px; background: none; color: var(--muted); opacity: 0; cursor: pointer; transition: opacity .15s, background .15s, color .15s; }
.copy-ico svg { width: 12px; height: 12px; }
@media (hover: hover) { td:hover .copy-ico, .copy-ico:focus-visible { opacity: 1; } .copy-ico:hover { background: var(--sunken); color: var(--accent); } }
.sr { position: absolute; width: 1px; height: 1px; opacity: 0; } .btn:focus-within { outline: 2px solid var(--accent); outline-offset: 2px; }
.by { display: inline-flex; align-items: center; gap: 5px; white-space: nowrap; }
.r { text-align: right; }
.sheet { width: 100%; border-collapse: collapse; }
.columns { position: fixed; inset: auto; margin: 0; padding: 8px; min-width: 184px; max-height: calc(100dvh - 16px); overflow: auto; border: 0; border-radius: var(--r-l); background: var(--surface); color: var(--ink); box-shadow: var(--lift), 0 0 0 1px var(--line); }
.col-tip { padding: 4px 10px 7px; margin-bottom: 4px; border-bottom: 1px solid var(--line); color: var(--muted); font-size: 11.5px; }
.columns .check { display: flex; align-items: center; padding: 7px 10px; border-radius: var(--r-s); cursor: pointer; } .columns .check:hover { background: var(--sunken); } .columns input { margin: 0; } .columns .btn { width: 100%; margin-top: 4px; }
.sheet thead th.col-drag { cursor: grab; user-select: none; transition: background .15s, color .15s; }
.sheet thead th.col-drag:hover { color: var(--ink); background: color-mix(in oklab, var(--sunken) 48%, var(--surface)); }
.sheet thead th.col-dragging { opacity: .65; background: var(--sunken) !important; color: var(--ink) !important; cursor: grabbing; }
.sheet thead th { padding: 10px 10px; font-size: 12px; font-weight: 500; color: var(--muted); background: color-mix(in oklab, var(--sunken) 24%, var(--surface)); border-bottom: 1px solid var(--line); white-space: nowrap; }
.sheet thead th:first-child { padding-left: 16px; }
.sheet thead th:nth-child(2) { padding-left: 14px; }
.sheet thead th:last-child { padding-right: 14px; }
.sheet td { height: 48px; padding: 8px 10px; border-bottom: 1px solid color-mix(in oklab, var(--line) 75%, transparent); cursor: text; }
.sheet td.name-col { padding-left: 14px; }
.sheet td.act-col { padding-right: 14px; }
.sheet td.cell { position: relative; }
.sheet td:not(.notes) { white-space: nowrap; }
.sheet td:first-child, .sheet td:last-child { border-radius: 0; }
.sheet tbody:last-of-type tr:last-child td { border-bottom: 0; }
.sheet tbody:last-of-type tr:first-child td.date { border-bottom: 0; border-bottom-left-radius: var(--r-l); }
.sheet tbody:last-of-type tr:last-child td.act-col { border-bottom-right-radius: var(--r-l); }
.cname { font-weight: 600; color: var(--ink); }
.sheet :is(.f-tried, .f-left) { padding: 1px 5px; margin-inline: -5px; border-radius: 4px; }
.notes { min-width: 110px; max-width: 240px; }
.act-col { text-align: right; }
.open-link { min-height: 28px; padding: 3px 6px; font-size: 12.5px; }
.res-pill { display: inline-flex; align-items: center; gap: 5px; padding: 3px 8px 3px 7px; border-radius: var(--r-s); font-size: 12px; font-weight: 500; line-height: 17px; color: var(--ink); background: hsl(var(--h) var(--s, 60%) 50% / .11); }
[data-theme='dark'] .res-pill { background: hsl(var(--h) var(--s, 60%) 55% / .16); }
.res-pill.strike { text-decoration: line-through; color: var(--muted); }
.ghost { visibility: hidden; }
.over { position: absolute; top: 50%; left: 2px; translate: 0 -50%; z-index: 3; width: max(calc(100% - 4px), 136px); } .over.wide { width: max(calc(100% - 4px), 156px); } .over.full { width: calc(100% - 4px); }
.over :deep(.input) { background: var(--surface); box-shadow: var(--raise), 0 0 0 1.5px var(--accent); }
.sheet td.pick { cursor: pointer; }
.sheet td.pick:not(.cell)::after { content: ''; display: inline-block; width: 12px; height: 12px; margin-left: 2px; vertical-align: -1.5px; background: var(--muted); opacity: 0; transition: opacity .15s, rotate .15s;
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 14 14' fill='none' stroke='%23000' stroke-width='1.6' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M3 5l4 4 4-4'/%3E%3C/svg%3E") center / contain no-repeat; }
@media (hover: hover) { .sheet td.pick:not(.cell):hover::after { opacity: 1; } .sheet tbody tr:hover td:not(.date) { background: color-mix(in oklab, var(--sunken) 52%, transparent); } }
.sheet td.pick.open { background: color-mix(in oklab, var(--sunken) 80%, transparent) !important; }
.sheet td.pick.open::after { opacity: 1; rotate: 180deg; }
.sheet tr.peeking td:not(.date) { background: var(--sunken); }
/* Pale day and reschedule tints; they step back as soon as a visit has taken place. */
.sheet tr.r-today { --tint-row: hsl(45 85% 58% / .13); --tint-row-hi: hsl(45 85% 58% / .21); }
.sheet tr.r-tomorrow { --tint-row: hsl(145 55% 48% / .11); --tint-row-hi: hsl(145 55% 48% / .18); }
.sheet tr.r-resched { --tint-row: hsl(352 75% 58% / .11); --tint-row-hi: hsl(352 75% 58% / .18); }
[data-theme='dark'] .sheet tr.r-today { --tint-row: hsl(45 75% 55% / .14); --tint-row-hi: hsl(45 75% 55% / .22); }
[data-theme='dark'] .sheet tr.r-tomorrow { --tint-row: hsl(145 50% 48% / .13); --tint-row-hi: hsl(145 50% 48% / .21); }
[data-theme='dark'] .sheet tr.r-resched { --tint-row: hsl(352 70% 56% / .14); --tint-row-hi: hsl(352 70% 56% / .22); }
.sheet tr:is(.r-today, .r-tomorrow, .r-resched) td:not(.date) { background: var(--tint-row); }
@media (hover: hover) { .sheet tbody tr:is(.r-today, .r-tomorrow, .r-resched):hover td:not(.date) { background: var(--tint-row-hi); } }
.sheet tbody tr:last-child td { border-bottom: 1px solid var(--line); }
.date { vertical-align: top; cursor: default; border-right: 1px solid var(--line); background: none !important; padding: 0 10px 0 16px !important; }
.date-cell { display: flex; align-items: center; gap: 6px; height: 48px; white-space: nowrap; }
.date b { font-size: 14px; font-weight: 600; }
.date.now b { color: var(--accent); text-decoration: underline; text-underline-offset: 4px; }
.day-add { min-height: 24px; padding: 2px 4px; margin-left: auto; opacity: .5; }
.day-add:hover { opacity: 1; }
.date svg { width: 14px; height: 14px; }
.picker { position: fixed; inset: auto; margin: 0; min-width: 120px; max-width: min(260px, calc(100vw - 16px)); max-height: min(480px, calc(100dvh - 16px)); overflow-y: auto; scrollbar-width: thin; padding: 6px; border: 0; border-radius: var(--r-l); background: var(--surface); color: var(--ink); box-shadow: var(--lift), 0 0 0 1px var(--line); }
.picker:popover-open { animation: rise .16s ease-out; }
.picker.time { width: 248px; }
.opts { max-height: min(400px, calc(100dvh - 110px)); overflow-y: auto; scrollbar-width: thin; }
.opt { display: flex; align-items: center; gap: 16px; width: 100%; min-height: 36px; padding: 6px 12px; border: 0; border-radius: var(--r-s); background: none; color: inherit; text-align: left; white-space: nowrap; }
.opt .chip { font-size: 14px; color: inherit; }
.opt:is(:hover, :focus-visible) { background: var(--sunken); outline: 0; }
.opt.on { color: var(--accent); font-weight: 600; }
.opt.on::after { content: ''; margin-left: auto; flex: none; width: 14px; height: 14px; background: currentColor;
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 14 14' fill='none' stroke='%23000' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M2.500 7.500l3 3 6-6.500'/%3E%3C/svg%3E") center / contain no-repeat; }
.words { display: grid; grid-template-columns: repeat(4, 1fr); gap: 4px; margin-bottom: 6px; padding-bottom: 6px; border-bottom: 1px solid var(--line); }
.slots { display: grid; grid-template-columns: repeat(4, 1fr); gap: 2px; }
.slot { min-height: 32px; padding: 4px 0; border: 0; border-radius: var(--r-s); background: none; color: inherit; text-align: center; transition: background .15s, color .15s; }
.slot:is(:hover, :focus-visible) { background: var(--sunken); outline: 0; }
.slot.on { background: var(--fill); color: var(--on-fill); font-weight: 600; }
.custom { display: flex; gap: 6px; align-items: center; margin-top: 6px; padding-top: 6px; border-top: 1px solid var(--line); }
.custom .input { min-height: 34px; padding: 4px 10px; min-width: 0; }
.custom .btn { min-height: 34px; padding: 4px 10px; flex: none; }
.peek-top { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
.peek-kv { font-size: 14px; }
.peek-kv dd { display: inline-flex; align-items: center; justify-content: flex-end; gap: 6px; }
.peek-notes { white-space: pre-wrap; line-height: 1.65; color: var(--ink); }
.peek-hint { margin-right: auto; font-size: 12px; opacity: .75; }
[data-touch] .opt, [data-touch] .slot { min-height: 44px; }
[data-touch] .filter-btn, [data-touch] .rtab, [data-touch] .sub-end select { height: 42px; min-height: 42px; }
.clock { flex: none; width: 48px; }
.phoneonly { display: none; }
.m-day { padding: 12px 14px; border-bottom: 1px solid var(--line); }
.m-day:last-child { border-bottom: 0; }
.m-day > header { display: flex; align-items: center; justify-content: space-between; margin-bottom: 4px; }
@media (max-width: 760px) {
  .wideonly, .desk { display: none; }
  .phoneonly { display: grid; gap: 0; }
  .sheet-card { border-radius: var(--r); }
  .card-head { position: static; } .card-head::before { display: none; }
  .sep { display: none; }
}
</style>
