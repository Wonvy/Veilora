<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { post, get } from '../api'
import AlsoFound from '../components/AlsoFound.vue'
import DateInput from '../components/DateInput.vue'
import FittingForm from '../components/FittingForm.vue'
import Icon from '../components/Icon.vue'
import Modal from '../components/Modal.vue'
import MyFittings from '../components/MyFittings.vue'
import Switch from '../components/Switch.vue'
import TurnsForm from '../components/TurnsForm.vue'
import { copy } from '../copy'
import { addDays, addMonths, iso } from '../days'
import { nextUp, origin, patch, RESULTS, short, timeLabel, WORDS, type Fitting, type Person, type Turn } from '../fittings'
import { date, dayLabel, monthLabel, t, weekday } from '../i18n'
import type { Origin } from '../origins'
import { formatPhone } from '../search'
import { app, may, sourceName, useAction, useLoad } from '../store'
const route = useRoute(), router = useRouter()
/** Searching goes through every month. */
const q = computed(() => String(route.query.q ?? '').trim())
const month = computed(() => (/^\d{4}-\d{2}$/.test(String(route.query.m)) ? String(route.query.m) : iso(new Date()).slice(0, 7)))
/** Those who receive clients start with their own day, those who run the shop with everything. */
const tab = computed(() => (q.value ? 'all' : ['mine', 'all'].includes(String(route.query.tab)) ? String(route.query.tab) : may('fittings.turns') ? 'all' : 'mine'))
const show = (q: Record<string, string | undefined>) => router.replace({ query: { ...route.query, ...q } })
const person = ref<number | ''>(''), result = ref('')
const { data, error, load } = useLoad(() => get<{ today: string; items: Fitting[]; people: Person[]; turns: Turn[]; order: number[] }>(`/api/fittings?month=${month.value}&q=${encodeURIComponent(q.value)}`))
watch([month, q], () => { if (route.path === '/fittings') load() })
const my = ref<{ load: () => void }>()
const reload = () => { load(); my.value?.load() }

const items = computed(() => (data.value?.items ?? []).filter((f) => (!person.value || f.stylist_id === person.value || f.reporter_id === person.value) && (!result.value || f.result === result.value)))
const days = computed(() => {
  const out: { date: string; items: Fitting[] }[] = []
  for (const f of items.value) (out.at(-1)?.date === f.date ? out.at(-1)! : out[out.push({ date: f.date, items: [] }) - 1]).items.push(f)
  return out
})
const next = computed(() => nextUp(data.value?.turns ?? []))
const names = computed(() => (data.value?.people ?? []).filter((p) => p.active || data.value!.items.some((f) => f.stylist_id === p.id || f.reporter_id === p.id)))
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

// ---- changing a cell where it stands, without moving the columns ----
const { busy, run } = useAction()
type PopKey = 'channel' | 'time' | 'reporter_id' | 'stylist_id' | 'result'
const cell = ref<{ id: number; key: string } | null>(null), draft = ref('')
const menuPop = ref<{ f: Fitting; key: PopKey; anchor: HTMLElement } | null>(null), pop = ref<HTMLElement>()
const canEdit = (key: string) => may('fittings.edit') && (key !== 'reporter_id' || may('fittings.all'))
const editing = (f: Fitting, key: string) => cell.value?.id === f.id && cell.value.key === key
const picking = (f: Fitting, key: PopKey) => menuPop.value?.f.id === f.id && menuPop.value.key === key
const leave = (e: FocusEvent) => { if (!(e.currentTarget as Element).contains(e.relatedTarget as Node)) cell.value = null }

const TEXT = [['name', 'fit.name', 60], ['phone', 'f.phone', 30]] as const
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
const menu = ref<HTMLDetailsElement>()
const pick = (fn?: () => void) => { menu.value!.open = false; fn?.() }
const away = (e: Event) => { if (menu.value?.open && !menu.value.contains(e.target as Node)) menu.value.open = false }
onMounted(() => addEventListener('pointerdown', away))
onUnmounted(() => { removeEventListener('pointerdown', away); closePop() })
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
    <div class="row between"><h1>{{ t('nav.fittings') }}</h1>
      <div class="row"><Switch :model-value="tab" :name="t('nav.fittings')" :options="[{ value: 'mine', label: t('fit.mine') }, { value: 'all', label: t('fit.table') }]" @update:model-value="show({ tab: $event, q: undefined })" />
        <button v-if="may('fittings.edit')" class="btn main" @click="open()"><Icon name="plus" />{{ t('fit.add') }}</button></div></div>
    <MyFittings v-if="tab === 'mine'" ref="my" @edit="open($event)" />
    <template v-else>
      <div class="row between"><div v-if="!q" class="row month"><button class="btn bare" :aria-label="t('prev')" @click="show({ m: addMonths(month, -1) })"><Icon name="back" /></button><h2>{{ monthLabel(`${month}-01`) }}</h2><button class="btn bare" :aria-label="t('next')" @click="show({ m: addMonths(month, 1) })"><Icon name="next" /></button></div><h2 v-else>{{ t('fit.table') }}</h2>
        <div class="row filters"><select v-model="person" :aria-label="t('fit.person')"><option value="">{{ t('fit.person') }}</option><option v-for="p in names" :key="p.id" :value="p.id">{{ p.name }}</option></select>
          <select v-model="result" :aria-label="t('f.result')"><option value="">{{ t('f.result') }}</option><option v-for="r in RESULTS" :key="r" :value="r">{{ t(`fit.r_${r}`) }}</option></select>
          <details ref="menu" class="menu"><summary class="btn bare">{{ t('nav.more') }}</summary><div class="pop"><button class="btn bare" @click="pick(() => (stats = true))">{{ t('fit.stats') }}</button><button v-if="may('fittings.turns')" class="btn bare" @click="pick(() => (turning = true))">{{ t('turn.start') }}</button><a v-if="may('fittings.all')" class="btn bare" :href="`/api/fittings/export?month=${month}`" download @click="pick()">{{ t('fit.export') }}</a><label v-if="may('fittings.turns')" class="btn bare">{{ t('fit.import') }}<input type="file" accept=".xlsx" class="sr" @change="pick(); choose($event)" /></label></div></details></div></div>
      <p v-if="!q && data?.turns.length" class="small muted turns"><span v-for="x in data.turns" :key="x.user_id" :class="{ next: x === next, off: x.off }">{{ x.name }} <span class="num">{{ x.count }}</span>{{ x.off ? ` ${t('turn.off')}` : x === next ? ` · ${t('turn.next')}` : '' }}</span></p>
      <p v-if="error" class="note bad">{{ error }}</p>
      <div v-if="days.length" class="scroll wideonly"><table class="sheet"><thead><tr><th>{{ t('f.date') }}</th><th>{{ t('fit.name') }}</th><th>{{ t('f.phone') }}</th><th>{{ t('f.wedding_date') }}</th><th>{{ t('fit.channel') }}</th><th>{{ t('fit.time') }}</th><th>{{ t('f.reporter_id') }}</th><th>{{ t('f.stylist_id') }}</th><th>{{ t('f.notes') }}</th><th>{{ t('f.result') }}</th><th></th></tr></thead>
        <tbody v-for="d in days" :key="d.date"><tr v-for="(f, i) in d.items" :key="f.id" :class="rowTint(f)">
          <td v-if="!i" :rowspan="d.items.length" class="date" :class="{ now: d.date === data!.today }"><b class="num">{{ +d.date.slice(5, 7) }}.{{ +d.date.slice(8) }}</b><span class="small muted">{{ q ? d.date.slice(0, 4) : weekday(d.date) }}</span><button v-if="may('fittings.edit')" class="btn bare" :title="t('fit.add')" :aria-label="`${t('fit.add')} ${dayLabel(d.date)}`" @click="open(undefined, d.date)"><Icon name="plus" /></button></td>
          <td v-for="[k, l, max] in TEXT" :key="k" :class="{ cell: editing(f, k), num: k !== 'name' }" @click="edit(f, k)">
            <span :class="{ ghost: editing(f, k), 'phone-wrap': k === 'phone' && f.phone && !f.phone_masked }"><span :class="k === 'name' ? `f-${f.result}` : ''">{{ (k === 'phone' ? formatPhone(f.phone) : (f as any)[k]) || '\u00a0' }}</span><button v-if="k === 'phone' && f.phone && !f.phone_masked" type="button" class="copy-ico" :title="t('customer.copy_phone')" :aria-label="t('customer.copy_phone')" @click.stop="copy(f.phone)"><Icon name="copy" /></button><span v-if="k === 'name' && origin(f)" class="small muted src" :title="t('origin.from', { from: origin(f) })">{{ origin(f) }}</span></span>
            <div v-if="editing(f, k)" class="over"><input v-model="draft" class="input" :maxlength="max" :aria-label="t(l)" @keydown.enter="typed(f, k)" @keydown.esc="cell = null" @blur="typed(f, k)" /></div></td>
          <td class="num" :class="{ cell: editing(f, 'wedding_date'), pick: canEdit('wedding_date') }" @click="edit(f, 'wedding_date')">
            <span :class="{ ghost: editing(f, 'wedding_date') }">{{ (f.wedding_tbd ? t('fit.tbd') : date(f.wedding_date)) || '\u00a0' }}</span>
            <div v-if="editing(f, 'wedding_date')" class="over wide"><DateInput auto :model-value="f.wedding_date" :label="t('f.wedding_date')" @update:model-value="put(f, { wedding_date: $event, wedding_tbd: false })" @keydown.esc="cell = null" @focusout="leave" /></div></td>
          <td :class="{ pick: canEdit('channel'), open: picking(f, 'channel') }" @click="openPop(f, 'channel', $event)"><span>{{ f.channel || '\u00a0' }}</span></td>
          <td class="num" :class="{ pick: canEdit('time'), open: picking(f, 'time') }" @click="openPop(f, 'time', $event)"><span>{{ timeLabel(f.time) || '\u00a0' }}</span></td>
          <td v-for="k in (['reporter_id', 'stylist_id'] as const)" :key="k" :class="{ pick: canEdit(k), open: picking(f, k) }" @click="openPop(f, k, $event)">
            <span v-if="k === 'stylist_id' ? f.stylist : f.reporter || f.reporter_name" class="by">{{ k === 'stylist_id' ? f.stylist : f.reporter || f.reporter_name }}</span><span v-else>&nbsp;</span></td>
          <td class="notes" :class="{ cell: editing(f, 'note') }" @click="edit(f, 'note')"><span :class="{ ghost: editing(f, 'note') }">{{ f.note || '\u00a0' }}</span>
            <div v-if="editing(f, 'note')" class="over full"><input v-model="draft" class="input" maxlength="500" :aria-label="t('f.notes')" @keydown.enter="typed(f, 'note')" @keydown.esc="cell = null" @blur="typed(f, 'note')" /></div></td>
          <td :class="{ pick: canEdit('result'), open: picking(f, 'result') }" @click="openPop(f, 'result', $event)"><span class="small muted" :title="t(`fit.r_${f.result}`)">{{ f.name ? short(f.result) : '\u00a0' }}</span></td>
          <td><RouterLink class="btn bare" :to="`/fittings/${f.id}`">{{ t('fit.open_one') }}</RouterLink></td></tr></tbody></table></div>
      <div v-if="menuPop" ref="pop" class="pop picker" :class="{ time: menuPop.key === 'time' }" popover="manual" role="dialog" :aria-label="t(menuPop.key === 'channel' ? 'fit.channel' : menuPop.key === 'time' ? 'fit.time' : `f.${menuPop.key}`)" @keydown="movePop">
        <template v-if="menuPop.key === 'result'">
          <button v-for="r in RESULTS" :key="r" type="button" class="opt" :class="{ on: menuPop.f.result === r }" @click="pickVal(r)">{{ t(`fit.r_${r}`) }}</button>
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
      <div class="phoneonly stack"><section v-for="d in days" :key="d.date" class="panel"><header><h2>{{ dayLabel(d.date) }}</h2><button v-if="may('fittings.edit')" class="btn bare" :aria-label="t('fit.add')" @click="open(undefined, d.date)"><Icon name="plus" /></button></header>
        <ul class="list"><li v-for="f in d.items" :key="f.id"><RouterLink class="item" :to="`/fittings/${f.id}`"><span class="num clock">{{ timeLabel(f.time) || '–' }}</span><span class="grow"><b :class="`f-${f.result}`">{{ f.name || f.note }}</b><br /><span class="small muted">{{ [f.stylist, origin(f), f.name ? f.note : '', f.result === 'booked' ? '' : short(f.result)].filter(Boolean).join(' · ') }}</span></span></RouterLink></li></ul></section></div>
      <p v-if="data && !days.length" class="empty">{{ t(q || person || result ? 'fit.none_found' : 'fit.none') }}</p>
    </template>
    <AlsoFound v-if="q && may('customers.view')" kind="customer" :q="q" @add="open(undefined, undefined, $event)" />
    <FittingForm v-if="form.open" :fitting="form.fitting" :date="form.date" :from="form.from" @close="form.open = false" @saved="saved" />
    <TurnsForm v-if="turning && data" :turns="data.turns" :people="data.people" :order="data.order" :today="data.today" @close="turning = false" @saved="turning = false; load()" />
    <Modal v-if="stats" :title="`${monthLabel(`${month}-01`)} · ${t('fit.stats')}`" @close="stats = false"><div class="stack"><table v-for="k in (['stylist_id', 'reporter_id'] as const)" :key="k"><thead><tr><th>{{ t(`f.${k}`) }}</th><th v-for="x in ['received', 'won', 'tried', 'left']" :key="x" class="r">{{ t(`fit.n_${x}`) }}</th></tr></thead>
      <tbody><tr v-for="x in tally(k)" :key="x.id"><td><span class="by">{{ x.name }}</span></td><td class="num r">{{ x.all }}</td><td class="num r">{{ x.won }}</td><td class="num r">{{ x.tried }}</td><td class="num r">{{ x.left }}</td></tr></tbody></table><p class="small muted">{{ t('fit.stats_note') }}</p></div></Modal>
    <Modal v-if="old.found" slim :title="t('fit.import')" @close="old.found = null"><div class="stack"><p>{{ t('fit.found', { n: old.found.create, skip: old.found.skip }) }}</p><p v-if="old.found.unknown.length" class="small muted">{{ t('fit.unknown', { names: old.found.unknown.join('、') }) }}</p></div>
      <template #footer><button class="btn main" :disabled="busy || !old.found.create" @click="bring">{{ t('fit.bring', { n: old.found.create }) }}</button></template></Modal>
  </div>
</template>
<style scoped>
.month { gap: 2px; margin-left: -10px; } .month h2 { min-width: 104px; text-align: center; }
.turns { display: flex; flex-wrap: wrap; gap: 4px 20px; margin-top: -14px; } .turns .next { color: var(--ink); font-weight: 600; } .turns .off { opacity: .55; }
.menu { position: relative; } .menu summary { list-style: none; } .menu summary::-webkit-details-marker { display: none; }
.menu .pop { position: absolute; right: 0; z-index: 4; display: grid; min-width: 160px; margin-top: 4px; padding: 6px; border-radius: var(--r); background: var(--surface); box-shadow: var(--lift), 0 0 0 1px var(--line); } .menu .pop .btn { justify-content: flex-start; padding: 8px 12px; color: var(--ink); }
.src { margin-left: 8px; }
.phone-wrap { display: inline-flex; align-items: center; gap: 4px; }
.copy-ico { display: inline-flex; align-items: center; justify-content: center; width: 22px; height: 22px; padding: 0; border: 0; border-radius: 6px; background: none; color: var(--muted); opacity: 0; cursor: pointer; transition: opacity .15s, background .15s, color .15s; }
.copy-ico svg { width: 13px; height: 13px; }
@media (hover: hover) { td:hover .copy-ico, .copy-ico:focus-visible { opacity: 1; } .copy-ico:hover { background: var(--sunken); color: var(--accent); } }
.sr { position: absolute; width: 1px; height: 1px; opacity: 0; } .btn:focus-within { outline: 2px solid var(--accent); outline-offset: 2px; }
.by { display: inline-flex; align-items: center; gap: 7px; white-space: nowrap; }
.r { text-align: right; }
.sheet { min-width: 900px; } .sheet :is(th, td) { padding: 7px 8px; } .sheet th { white-space: nowrap; } .sheet td { height: 48px; cursor: text; } .sheet td.cell { position: relative; } .sheet td:not(.notes) { white-space: nowrap; } .sheet td:not(:last-child) { border-radius: 0; } .notes { min-width: 160px; }
.ghost { visibility: hidden; }
.over { position: absolute; top: 50%; left: 2px; translate: 0 -50%; z-index: 3; width: max(calc(100% - 4px), 136px); } .over.wide { width: max(calc(100% - 4px), 156px); } .over.full { width: calc(100% - 4px); }
.over :deep(.input) { background: var(--surface); box-shadow: var(--raise), 0 0 0 1.5px var(--accent); }
.sheet td.pick { cursor: pointer; }
.sheet td.pick:not(.cell)::after { content: ''; display: inline-block; width: 14px; height: 14px; margin-left: 4px; vertical-align: -2px; background: var(--muted); opacity: 0; transition: opacity .15s, rotate .15s;
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 14 14' fill='none' stroke='%23000' stroke-width='1.6' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M3 5l4 4 4-4'/%3E%3C/svg%3E") center / contain no-repeat; }
@media (hover: hover) { .sheet td.pick:not(.cell):hover::after { opacity: 1; } }
.sheet td.pick.open { background: var(--hi) !important; }
.sheet td.pick.open::after { opacity: 1; rotate: 180deg; }
/* Pale day and reschedule tints; they step back as soon as a visit has taken place. */
.sheet tr.r-today { --tint-row: hsl(45 85% 58% / .13); --tint-row-hi: hsl(45 85% 58% / .21); }
.sheet tr.r-tomorrow { --tint-row: hsl(145 55% 48% / .11); --tint-row-hi: hsl(145 55% 48% / .18); }
.sheet tr.r-resched { --tint-row: hsl(352 75% 58% / .11); --tint-row-hi: hsl(352 75% 58% / .18); }
[data-theme='dark'] .sheet tr.r-today { --tint-row: hsl(45 75% 55% / .14); --tint-row-hi: hsl(45 75% 55% / .22); }
[data-theme='dark'] .sheet tr.r-tomorrow { --tint-row: hsl(145 50% 48% / .13); --tint-row-hi: hsl(145 50% 48% / .21); }
[data-theme='dark'] .sheet tr.r-resched { --tint-row: hsl(352 70% 56% / .14); --tint-row-hi: hsl(352 70% 56% / .22); }
.sheet tr:is(.r-today, .r-tomorrow, .r-resched) td:not(.date) { background: var(--tint-row); }
@media (hover: hover) { .sheet tbody tr:is(.r-today, .r-tomorrow, .r-resched):hover td:not(.date) { background: var(--tint-row-hi); } }
.sheet tbody tr:last-child td { border-bottom: 1px solid var(--line); } .date { vertical-align: top; cursor: default; border-right: 1px solid var(--line); border-radius: 0 !important; background: none !important; }
.date b { margin-right: 6px; font-size: 16px; } .date.now b { color: var(--accent); text-decoration: underline; text-underline-offset: 4px; } .date .btn { min-height: 28px; padding: 2px 4px; } .date svg { width: 16px; height: 16px; }
.picker { position: fixed; inset: auto; margin: 0; min-width: 120px; max-width: min(260px, calc(100vw - 16px)); max-height: min(480px, calc(100dvh - 16px)); overflow-y: auto; scrollbar-width: thin; padding: 6px; border: 0; border-radius: var(--r-l); background: var(--surface); color: var(--ink); box-shadow: var(--lift), 0 0 0 1px var(--line); }
.picker:popover-open { animation: rise .16s ease-out; }
.picker.time { width: 248px; }
.opts { max-height: min(400px, calc(100dvh - 110px)); overflow-y: auto; scrollbar-width: thin; }
.opt { display: flex; align-items: center; gap: 16px; width: 100%; min-height: 36px; padding: 6px 12px; border: 0; border-radius: var(--r-s); background: none; color: inherit; text-align: left; white-space: nowrap; }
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
[data-touch] .opt, [data-touch] .slot { min-height: 44px; }
.clock { flex: none; width: 48px; }
.phoneonly { display: none; }
@media (max-width: 760px) { .wideonly { display: none; } .phoneonly { display: grid; } }
</style>
