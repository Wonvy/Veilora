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
import { addMonths, iso } from '../days'
import { nextUp, origin, patch, RESULTS, short, timeLabel, type Fitting, type Person, type Turn } from '../fittings'
import { date, dayLabel, monthLabel, t, weekday } from '../i18n'
import type { Origin } from '../origins'
import { may, useAction, useLoad } from '../store'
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

const form = reactive({ open: false, fitting: undefined as Fitting | undefined, date: undefined as string | undefined, from: undefined as Origin | undefined })
const open = (fitting?: Fitting, day?: string, from?: Origin) => { if (may('fittings.edit')) Object.assign(form, { open: true, fitting, date: day, from }) }
const saved = () => { form.open = false; reload() }

// ---- changing a cell where it stands ----
const { busy, run } = useAction()
const cell = ref<{ id: number; key: string } | null>(null), draft = ref('')
const editing = (f: Fitting, key: string) => cell.value?.id === f.id && cell.value.key === key
async function edit(f: Fitting, key: string) {
  if (!may('fittings.edit') || editing(f, key)) return
  draft.value = key === 'time' ? timeLabel(f.time) : key === 'phone' && f.phone_masked ? '' : key === 'wedding_date' && f.wedding_tbd ? t('fit.tbd') : String((f as any)[key] ?? '')
  cell.value = { id: f.id, key }
  await nextTick()
  const el = document.querySelector<HTMLInputElement>('.sheet .cell :is(input, select)')
  el?.focus(); if (el?.tagName === 'INPUT') el.select()
}
async function put(f: Fitting, change: Record<string, unknown>) {
  cell.value = null
  await run(() => patch(f, change))
  load()
}
function typed(f: Fitting, key: string) {
  if (!editing(f, key)) return
  const v = draft.value.trim()
  const was = key === 'time' ? timeLabel(f.time) : key === 'phone' && f.phone_masked ? '' : String((f as any)[key] ?? '')
  if (v === was) { cell.value = null; return }
  put(f, { [key]: key === 'time' ? (['am', 'noon', 'pm', 'eve'].find((w) => t(`time.${w}`) === v) ?? v) : v })
}
const TEXT = [['name', 'fit.name', 60], ['phone', 'f.phone', 30], ['wedding_date', 'f.wedding_date', 0], ['channel', 'fit.channel', 30], ['time', 'fit.time', 20]] as const
const shown = (f: Fitting, key: string) => (key === 'time' ? timeLabel(f.time) : key === 'wedding_date' ? (f.wedding_tbd ? t('fit.tbd') : date(f.wedding_date)) : (f as any)[key])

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
onMounted(() => addEventListener('pointerdown', away)); onUnmounted(() => removeEventListener('pointerdown', away))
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
      <div v-if="days.length" class="scroll wideonly"><table class="sheet"><thead><tr><th>{{ t('f.date') }}</th><th v-for="[k, l] in TEXT" :key="k">{{ t(l) }}</th><th>{{ t('f.reporter_id') }}</th><th>{{ t('f.stylist_id') }}</th><th>{{ t('f.notes') }}</th><th>{{ t('f.result') }}</th><th></th></tr></thead>
        <tbody v-for="d in days" :key="d.date"><tr v-for="(f, i) in d.items" :key="f.id">
          <td v-if="!i" :rowspan="d.items.length" class="date" :class="{ now: d.date === data!.today }"><b class="num">{{ +d.date.slice(5, 7) }}.{{ +d.date.slice(8) }}</b><span class="small muted">{{ q ? d.date.slice(0, 4) : weekday(d.date) }}</span><button v-if="may('fittings.edit')" class="btn bare" :title="t('fit.add')" :aria-label="`${t('fit.add')} ${dayLabel(d.date)}`" @click="open(undefined, d.date)"><Icon name="plus" /></button></td>
          <td v-for="[k, l, max] in TEXT" :key="k" :class="{ cell: editing(f, k), num: k !== 'name' }" @click="edit(f, k)">
            <template v-if="editing(f, k)"><DateInput v-if="k === 'wedding_date'" auto :model-value="f.wedding_date" :label="t(l)" @update:model-value="put(f, { wedding_date: $event, wedding_tbd: false })" @keydown.esc="cell = null" @focusout="!($event.currentTarget as Element).contains($event.relatedTarget as Node) && (cell = null)" />
              <input v-else v-model="draft" class="input" :maxlength="max" :aria-label="t(l)" @keydown.enter="typed(f, k)" @keydown.esc="cell = null" @blur="typed(f, k)" /></template>
            <span v-else :class="k === 'name' ? `f-${f.result}` : ''">{{ shown(f, k) || '\u00a0' }}</span><span v-if="k === 'name' && origin(f)" class="small muted src" :title="t('origin.from', { from: origin(f) })">{{ origin(f) }}</span></td>
          <td v-for="k in (['reporter_id', 'stylist_id'] as const)" :key="k" :class="{ cell: editing(f, k) }" @click="edit(f, k)">
            <select v-if="editing(f, k)" :value="f[k] ?? ''" :aria-label="t(`f.${k}`)" @change="put(f, { [k]: +($event.target as HTMLSelectElement).value || null })" @keydown.esc="cell = null" @blur="cell = null"><option value="">{{ t('unset') }}</option><option v-for="p in names" :key="p.id" :value="p.id">{{ p.name }}</option></select>
            <span v-else-if="k === 'stylist_id' ? f.stylist : f.reporter || f.reporter_name" class="by">{{ k === 'stylist_id' ? f.stylist : f.reporter || f.reporter_name }}</span><span v-else>&nbsp;</span></td>
          <td class="notes" :class="{ cell: editing(f, 'note') }" @click="edit(f, 'note')"><input v-if="editing(f, 'note')" v-model="draft" class="input" maxlength="500" :aria-label="t('f.notes')" @keydown.enter="typed(f, 'note')" @keydown.esc="cell = null" @blur="typed(f, 'note')" /><span v-else>{{ f.note || '\u00a0' }}</span></td>
          <td :class="{ cell: editing(f, 'result') }" @click="edit(f, 'result')"><select v-if="editing(f, 'result')" :value="f.result" :aria-label="t('f.result')" @change="put(f, { result: ($event.target as HTMLSelectElement).value })" @keydown.esc="cell = null" @blur="cell = null"><option v-for="r in RESULTS" :key="r" :value="r">{{ t(`fit.r_${r}`) }}</option></select><span v-else class="small muted" :title="t(`fit.r_${f.result}`)">{{ f.name ? short(f.result) : '\u00a0' }}</span></td>
          <td><RouterLink class="btn bare" :to="`/fittings/${f.id}`">{{ t('fit.open_one') }}</RouterLink></td></tr></tbody></table></div>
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
.sr { position: absolute; width: 1px; height: 1px; opacity: 0; } .btn:focus-within { outline: 2px solid var(--accent); outline-offset: 2px; }
.by { display: inline-flex; align-items: center; gap: 7px; white-space: nowrap; }
.r { text-align: right; }
.sheet { min-width: 900px; } .sheet :is(th, td) { padding: 7px 8px; } .sheet th { white-space: nowrap; } .sheet td { height: 48px; cursor: text; } .sheet .cell { padding: 4px; min-width: 130px; } .sheet td:not(.notes, .cell) { white-space: nowrap; } .notes { min-width: 160px; }
.sheet tbody tr:last-child td { border-bottom: 1px solid var(--line); } .date { vertical-align: top; cursor: default; border-right: 1px solid var(--line); border-radius: 0 !important; background: none !important; }
.date b { margin-right: 6px; font-size: 16px; } .date.now b { color: var(--accent); text-decoration: underline; text-underline-offset: 4px; } .date .btn { min-height: 28px; padding: 2px 4px; } .date svg { width: 16px; height: 16px; }
.clock { flex: none; width: 48px; }
.phoneonly { display: none; }
@media (max-width: 760px) { .wideonly { display: none; } .phoneonly { display: grid; } }
</style>
