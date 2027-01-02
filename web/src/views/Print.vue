<script setup lang="ts">
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { get, post } from '../api'
import { looks, useBoard } from '../board'
import Bars from '../components/Bars.vue'
import Chips from '../components/Chips.vue'
import Columns from '../components/Columns.vue'
import Icon from '../components/Icon.vue'
import Pie from '../components/Pie.vue'
import Paper, { type Block } from '../components/Paper.vue'
import { money } from '../goods'
import { date, dateTime, errorText, t, yearLabel } from '../i18n'
import { may, picked, sourceName, stageName } from '../store'
const route = useRoute(), router = useRouter()
// One client's page and the dashboard say what they want; the client list leaves its choice in `picked`.
const ids = String(route.query.ids ?? '').split(',').map(Number).filter((n) => n > 0)
const chosen = ids.length ? ids : [...picked]
const fromBoard = route.query.board !== undefined
const charts = ref(fromBoard), clients = ref(!fromBoard && chosen.length > 0)
const layout = ref<'list' | 'full'>(ids.length ? 'full' : 'list')
const notes = ref(true), orders = ref(true), apart = ref(false)
const board = shallowRef<any>(null), people = shallowRef<any[] | null>(null)
const error = ref(''), count = ref(0)
const now = dateTime(new Date().toISOString())
const figures = useBoard(board)

// Each part is fetched when it is first wanted.
async function fetch() {
  try {
    if (charts.value && !board.value) board.value = await get(`/api/board?year=${encodeURIComponent(String(route.query.board ?? ''))}`)
    if (clients.value && !people.value) people.value = await post('/api/customers/print', { ids: chosen })
    error.value = ''
  } catch (e) { error.value = errorText(e) }
}
onMounted(fetch)
watch([charts, clients], fetch)
const ready = computed(() => (!charts.value || !!board.value) && (!clients.value || !!people.value))

/** Long notes run on to the next sheet, so they are cut into pieces that each fit, after a sentence if possible. */
const pieces = (s: string) => s.split('\n').flatMap((l) => l.match(/.{1,299}[。！？；.!?;]|.{1,300}/gsu) ?? [' '])
const blocks = computed<Block[]>(() => {
  const out: Block[] = []
  if (!ready.value) return out
  if (charts.value) {
    out.push({ key: 'board', kind: 'title', data: `${t('nav.board')} · ${yearLabel(`${figures.year.value}-01-01`)}`, keep: true })
    for (const kind of ['tiles', 'clients', 'groups', 'money', 'ahead']) out.push({ key: kind, kind })
  }
  if (clients.value && people.value!.length) {
    out.push({ key: 'people', kind: 'title', data: t('print.clients', { n: people.value!.length }), keep: true, fresh: charts.value })
    if (layout.value === 'list') {
      const head = { key: 'cols', kind: 'cols' }
      people.value!.forEach((c, i) => out.push({ key: `r${c.id}`, kind: 'row', data: { ...c, n: i + 1 }, head }))
    } else people.value!.forEach((c, i) => {
      const said = notes.value && c.notes ? pieces(c.notes) : [], bought = orders.value ? c.orders : []
      out.push({ key: `c${c.id}`, kind: 'client', data: c, keep: said.length + bought.length > 0, fresh: apart.value && i > 0 })
      said.forEach((s, j) => out.push({ key: `n${c.id}-${j}`, kind: 'note', data: { text: s, first: !j } }))
      bought.forEach((o: any, j: number) => out.push({ key: `o${o.id}`, kind: 'order', data: { ...o, first: !j } }))
    })
  }
  return out
})
const source = (c: any) => (c.source_name ? sourceName({ code: c.source_code, name: c.source_name }) : '')
const facts = (c: any) => [
  ['f.phone', c.phone], ['f.wechat', c.wechat], ['f.wedding_date', date(c.wedding_date)], ['f.partner_name', c.partner_name], ['f.source_id', source(c)],
  ['f.referrer_id', c.referrer_name], ['f.partner_staff_id', c.partner_staff_name && `${c.partner_shop} · ${c.partner_staff_name}`], ['f.owner_id', c.owner_name || t('unassigned')],
  ['created', dateTime(c.created_at)],
].filter(([, v]) => v)
const back = () => (history.state?.back ? router.back() : router.push(fromBoard ? '/board' : '/customers'))
const print = () => window.print()
</script>
<template>
  <div class="preview">
    <div class="bar">
      <button class="btn bare" @click="back"><Icon name="back" />{{ t('print.back') }}</button>
      <h1>{{ t('print.preview') }}</h1>
      <div class="options">
        <label class="check"><input v-model="charts" type="checkbox" />{{ t('print.charts') }}</label>
        <label class="check" :title="chosen.length ? '' : t('print.no_clients')"><input v-model="clients" type="checkbox" :disabled="!chosen.length" />{{ t('print.clients', { n: people?.length ?? chosen.length }) }}</label>
        <template v-if="clients"><span class="tabs" role="group" :aria-label="t('print.layout')"><button v-for="x in ['list', 'full'] as const" :key="x" class="btn tab" :class="{ on: layout === x }" :aria-pressed="layout === x" @click="layout = x">{{ t(`print.${x}`) }}</button></span>
          <template v-if="layout === 'full'"><label class="check"><input v-model="notes" type="checkbox" />{{ t('f.notes') }}</label><label class="check"><input v-model="orders" type="checkbox" />{{ t('nav.orders') }}</label><label class="check"><input v-model="apart" type="checkbox" />{{ t('print.apart') }}</label></template></template>
      </div>
      <span v-if="blocks.length" class="small muted num">{{ t('print.pages', { n: count }) }}</span>
      <button class="btn main" :disabled="!blocks.length || !count" @click="print"><Icon name="print" />{{ t('print.do') }}</button>
    </div>
    <p v-if="error" class="note bad say">{{ error }}</p>
    <p v-else-if="!ready" class="empty">{{ t('print.loading') }}</p>
    <p v-else-if="!blocks.length" class="empty">{{ t(chosen.length || charts ? 'print.nothing' : 'print.no_clients') }}</p>
    <Paper v-else :blocks="blocks" :note="t('print.on', { time: now })" @pages="count = $event">
      <template #default="{ block: { kind, data: d } }">
        <h2 v-if="kind === 'title'" class="title">{{ d }}</h2>
        <div v-else-if="kind === 'tiles'" class="tiles part"><div v-for="x in figures.tiles.value" :key="x.name"><span>{{ x.name }}</span><b class="num">{{ x.value }}</b><span class="num">{{ x.note }}</span></div></div>
        <div v-else-if="kind === 'clients'" class="pair part">
          <section><h3>{{ t('board.monthly') }}<span class="key"><i />{{ figures.year.value }}<i class="was" />{{ figures.last.value }}</span></h3><Columns :items="figures.added.value" :line="looks.added === 'line'" :show="figures.plain" :name="t('board.monthly')" /></section>
          <section><h3>{{ t('board.yearly') }}</h3><Columns :items="figures.yearly.value.slice(-6)" :show="figures.plain" :name="t('board.yearly')" /></section></div>
        <div v-else-if="kind === 'groups'" class="even part">
          <section><h3>{{ t('board.sources') }}</h3><Pie v-if="figures.sources.value.length && looks.sources === 'pie'" :items="figures.sources.value" :name="t('board.sources')" :unit="t('board.new')" /><Bars v-else-if="figures.sources.value.length" :items="figures.sources.value" :name="t('board.sources')" /><p v-else class="none">{{ t('board.none') }}</p></section>
          <section><h3>{{ t('board.stages') }}</h3><Bars v-if="figures.fresh.value" :items="figures.stages.value" :name="t('board.stages')" /><p v-else class="none">{{ t('board.none') }}</p></section></div>
        <section v-else-if="kind === 'money'" class="part"><h3>{{ t('board.money') }}<span class="key"><i />{{ figures.year.value }}<i class="was" />{{ figures.last.value }}</span></h3><Columns :items="figures.earned.value" :line="looks.money === 'line'" :show="figures.compact" :name="t('board.money')" /></section>
        <div v-else-if="kind === 'ahead'" class="part" :class="{ even: may('customers.all') }">
          <section><h3>{{ t('board.weddings') }}</h3><Columns :items="figures.weddings.value" :show="figures.plain" :name="t('board.weddings')" /></section>
          <section v-if="may('customers.all')"><h3>{{ t('board.staff') }}</h3><Bars v-if="figures.staff.value.length" :items="figures.staff.value" :name="t('board.staff')" /><p v-else class="none">{{ t('board.none') }}</p></section></div>

        <div v-else-if="kind === 'cols'" class="tr th"><span /><span>{{ t('f.name') }}</span><span>{{ t('f.phone') }}</span><span>{{ t('f.wedding_date') }}</span><span>{{ t('f.source_id') }}</span><span>{{ t('f.stage') }}</span><span>{{ t('f.owner_id') }}</span></div>
        <div v-else-if="kind === 'row'" class="tr"><span class="num dim">{{ d.n }}</span><b>{{ d.name }}</b><span class="num">{{ d.phone }}</span><span class="num">{{ date(d.wedding_date) }}</span><span>{{ source(d) }}</span><span>{{ stageName(d.stage) }}</span><span>{{ d.owner_name }}</span></div>
        <div v-else-if="kind === 'client'" class="client"><h3>{{ d.name }}<Chips :stage="d.stage" :tags="d.tag_ids" /></h3>
          <dl><div v-for="[k, v] in facts(d)" :key="k"><dt>{{ t(k) }}</dt><dd class="num">{{ v }}</dd></div></dl></div>
        <div v-else-if="kind === 'note'" class="under" :class="{ first: d.first }"><span>{{ d.first ? t('f.notes') : '' }}</span><p>{{ d.text }}</p></div>
        <div v-else class="under" :class="{ first: d.first }"><span>{{ d.first ? t('nav.orders') : '' }}</span><p class="order num"><b>{{ d.no }}</b><span>{{ d.pickup_date ? `${date(d.pickup_date)} → ${date(d.return_date)}` : '' }}</span><span>{{ t(`ostate.${d.status}`) }}</span><span>{{ money(d.due) }}</span></p></div>
      </template>
    </Paper>
  </div>
</template>
<style>
/* The sheets bring their own margins. */
@page { size: A4; margin: 0; }
@media print { html, body { background: #fff !important; } #veilora-frame, .toasts { display: none !important; } }
</style>
<style scoped>
.preview { min-height: 100dvh; padding-bottom: 40px; }
.bar { position: sticky; top: 0; z-index: 5; display: flex; flex-wrap: wrap; align-items: center; gap: 8px 18px; margin-bottom: 20px; padding: calc(12px + var(--cap)) 24px 12px 18px; background: var(--bg); border-bottom: 1px solid var(--line); }
.bar h1 { font-size: 20px; } .options { flex: 1; display: flex; flex-wrap: wrap; align-items: center; gap: 4px 20px; }
.bar .check { align-items: center; cursor: pointer; } .bar .check input { margin: 0; } .bar .check:has(:disabled) { opacity: .5; cursor: default; }
.say { margin: 0 24px; }
.title { font-size: 21px; padding-bottom: 12px; }
h3 { margin: 0; font: 600 14px/1.5 var(--display); }
.part { padding-bottom: 16px; } .part h3 { display: flex; justify-content: space-between; padding-bottom: 4px; margin-bottom: 8px; border-bottom: 1px solid #8a8782; }
.part :deep(.columns) { --plot: 112px; } .part :deep(.ring) { width: 118px; } .part :deep(.pie) { flex-wrap: nowrap; gap: 14px; } .part :deep(.pie ul) { flex-basis: 0; } .part :deep(.pie .note-text) { display: none; } .part :deep(.line) { min-height: 0; padding-block: 2px; margin-inline: 0; padding-inline: 0; background: none; } .part :deep(.name) { flex-basis: 84px; } .part :deep(.bar) { flex-shrink: 1; } .part :deep(.track .bar) { height: 11px; }
.none { color: var(--muted); }
.tiles { display: grid; grid-template-columns: 1fr 1fr 1fr 1.7fr; gap: 16px; } .tiles > div { display: grid; align-content: start; } .tiles span { color: var(--muted); font-size: 12px; } .tiles b { font: 600 25px/1.3 var(--display); }
.pair, .even { display: grid; gap: 26px; grid-template-columns: minmax(0, 5fr) minmax(0, 2fr); } .even { grid-template-columns: repeat(2, minmax(0, 1fr)); }
.key { display: inline-flex; align-items: center; gap: 5px; font: 12px system-ui; color: var(--muted); } .key i { width: 9px; height: 9px; border-radius: 2px; background: var(--accent); } .key .was { margin-left: 7px; background: color-mix(in oklab, var(--accent) 32%, var(--bg)); }
.tr { display: grid; grid-template-columns: 26px 1.15fr 1.15fr 1.15fr 1.15fr .85fr .85fr; gap: 10px; padding: 6px 0; border-bottom: 1px solid var(--line); overflow-wrap: anywhere; } .tr > * { min-width: 0; }
.th { color: var(--muted); font-size: 12px; border-color: #8a8782; } .dim { color: var(--muted); }
.client { padding-top: 14px; } .client h3 { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 14px; font-size: 17px; padding-bottom: 5px; border-bottom: 1px solid #8a8782; }
dl { display: grid; grid-template-columns: 1fr 1fr; gap: 3px 28px; padding: 8px 0 4px; } dl > div { display: flex; gap: 12px; } dt { flex: 0 0 72px; color: var(--muted); } dd { min-width: 0; overflow-wrap: anywhere; }
.under { display: flex; gap: 12px; } .under.first { padding-top: 5px; } .under > span { flex: 0 0 72px; color: var(--muted); } .under p { flex: 1; min-width: 0; white-space: pre-wrap; overflow-wrap: anywhere; }
.under .order { display: grid; grid-template-columns: 1.1fr 1.7fr .7fr .8fr; gap: 12px; } .order :last-child { text-align: right; }
@media (max-width: 760px) { .bar { position: static; padding: 10px 12px; } [data-framed] .bar { padding-top: calc(10px + var(--cap)); } .options { order: 3; flex-basis: 100%; } .bar h1 { flex: 1; } }
@media print { .preview { padding: 0; min-height: 0; } .bar, .say { display: none; } }
</style>
