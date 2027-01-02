<script setup lang="ts">
/** Entering a client for a fitting: a name, a day and a time are enough. Everything else is folded away. */
import { computed, reactive, ref, watch } from 'vue'
import { api, get, post } from '../api'
import { addDays, iso } from '../days'
import { nextUp, origin, patch, RESULTS, timeLabel, WORDS, type Fitting, type Person, type Turn } from '../fittings'
import { date, errorText, t } from '../i18n'
import type { Origin } from '../origins'
import { app, ask, may, toast, useAction } from '../store'
import DateInput from './DateInput.vue'
import Modal from './Modal.vue'
import OriginPick from './OriginPick.vue'
const props = defineProps<{ fitting?: Fitting; date?: string; from?: Origin }>()
const emit = defineEmits<{ close: []; saved: [] }>()
const o = props.fitting, me = app.user!, today = iso(new Date())
const f = reactive({
  name: o?.name ?? '', date: o?.date ?? props.date ?? today, time: o?.time ?? '', note: o?.note ?? '', phone: o && !o.phone_masked ? o.phone : '', wedding_date: o?.wedding_date ?? '', wedding_tbd: !!o?.wedding_tbd,
  channel: o?.channel ?? '', reporter_id: o ? o.reporter_id : me.id, stylist_id: (o?.stylist_id ?? null) as number | null, turn: !!o?.turn, result: o?.result ?? 'booked',
})
const { busy, run } = useAction()
// Taken over from a client or an earlier visit: a copy, which only remembers where it came from.
const from = ref<Origin | null>(null)
function take(x: Origin | null) {
  from.value = x
  if (!x) return
  f.name = x.name
  if (!x.hidden) f.phone = x.phone
  if (x.wedding_date) Object.assign(f, { wedding_date: x.wedding_date, wedding_tbd: false })
  else if (x.wedding_tbd) f.wedding_tbd = true
  if (x.channel) f.channel = x.channel
}
const more = ref(!!o)
const NOTES = ['try', 'first', 'deposit', 'makeup', 'again']
const addNote = (s: string) => { if (!f.note.includes(s)) f.note = f.note ? `${f.note} ${s}` : s }
const clock = computed(() => (WORDS.includes(f.time) ? '' : f.time))

const turns = ref<Turn[]>([]), people = ref<Person[]>([]), skip = ref<number[]>([]), earlier = ref<{ stylist_id: number; stylist: string; date: string } | null>(null)
/** Who receives the client: whoever is next, oneself, or someone chosen by name. */
const mode = ref<'turn' | 'me' | 'person'>('me')
let chosen = false, n = 0
const choose = (m: typeof mode.value) => { chosen = true; mode.value = m }
const modes = computed(() => [...(me.role === 'fitter' || turns.value.some((x) => x.user_id === me.id) ? ['me'] : []), ...(turns.value.length ? ['turn'] : []), 'person'] as (typeof mode.value)[])
async function queue() {
  const mine = ++n
  try {
    const r = await get<{ turns: Turn[]; people: Person[] }>(`/api/turns?date=${f.date}&time=${encodeURIComponent(f.time)}${o ? `&except=${o.id}` : ''}`)
    if (mine !== n) return
    turns.value = r.turns; people.value = r.people
    if (!chosen) mode.value = modes.value[0]
  } catch (e) { if (mine === n) toast(errorText(e), true) }
}
watch(() => [f.date, f.time], () => { skip.value = []; if (f.date) queue() }, { immediate: true })
const next = computed(() => nextUp(turns.value, skip.value))
const passed = computed(() => turns.value.slice(0, next.value ? turns.value.indexOf(next.value) : undefined))
const why = (x: Turn) => (x.off ? t('turn.off') : x.busy ? t('turn.busy', { time: x.busy }) : t('turn.passed'))
// Someone who was here before usually goes to the same stylist.
let timer = 0
if (!o) watch(() => [f.name, f.phone], () => {
  clearTimeout(timer)
  timer = window.setTimeout(async () => {
    const name = f.name.trim(), phone = f.phone.trim()
    const r = name || phone ? await get(`/api/fittings/before?${new URLSearchParams({ name, phone })}`).catch(() => null) : null
    if (name !== f.name.trim() || phone !== f.phone.trim()) return
    if (r && !chosen) { mode.value = r.stylist_id === me.id && modes.value.includes('me') ? 'me' : 'person'; f.stylist_id = r.stylist_id }
    else if (!r && earlier.value && !chosen) { mode.value = modes.value[0]; f.stylist_id = null }
    earlier.value = r
  }, 300)
})

if (props.from) take(props.from)

async function save() {
  const { turn, ...rest } = f, body: Record<string, unknown> = { ...rest, wedding_date: f.wedding_tbd ? '' : f.wedding_date }
  if (o?.phone_masked && !f.phone) delete body.phone
  if (o) { if (f.stylist_id !== o.stylist_id || turn !== !!o.turn) body.turn = turn; else delete body.stylist_id }
  else {
    if (from.value) body[from.value.kind === 'customer' ? 'customer_id' : 'from_id'] = from.value.id
    body.assign = mode.value === 'turn' ? 'turn' : 'person'
    if (mode.value === 'turn') body.skip = skip.value
    if (mode.value === 'me') body.stylist_id = me.id
  }
  // A new day alone turns a missed visit into a planned one.
  if (o && f.result === o.result) delete body.result
  if (await run(async () => {
    const r = await (o ? patch(o, body) : post('/api/fittings', body))
    toast(!o && r.stylist && r.stylist_id !== me.id ? t('fit.given', { name: r.stylist }) : t('saved'))
  })) emit('saved')
}
const remove = async () => { if (await ask(t('fit.delete_ask', { name: o!.name || o!.note }), t('delete'), true) && (await run(() => api('DELETE', `/api/fittings/${o!.id}`)))) emit('saved') }
const staff = (id: number | null) => people.value.filter((x) => x.active || x.id === id)
</script>
<template>
  <Modal slim :title="t(o ? 'fit.edit' : 'fit.add')" @close="emit('close')">
    <form id="fitting" class="stack" @submit.prevent="save">
      <div class="field"><label class="field"><span>{{ t('fit.name') }}</span><input v-model="f.name" class="input" maxlength="60" autocomplete="off" :required="!f.note" /></label>
        <OriginPick v-if="!o" :model-value="from" :q="f.name" :kinds="['customer', 'fitting']" @update:model-value="take" />
        <p v-else-if="origin(o)" class="small muted src"><RouterLink v-if="o.customer_id && o.customer_name" :to="`/customers/${o.customer_id}`">{{ t('origin.from', { from: origin(o) }) }}</RouterLink><template v-else>{{ t('origin.from', { from: origin(o) }) }}</template></p></div>
      <div class="field"><span>{{ t('f.date') }}</span><DateInput v-model="f.date" :label="t('f.date')" required />
        <div class="picks"><button v-for="(k, i) in ['today', 'tomorrow', 'after_tomorrow']" :key="k" type="button" class="pick" :class="{ on: f.date === addDays(today, i) }" @click="f.date = addDays(today, i)">{{ t(k) }}</button></div></div>
      <div class="field"><span>{{ t('fit.time') }}</span><input :value="clock" class="input" type="time" step="900" :aria-label="t('fit.time')" @change="f.time = ($event.target as HTMLInputElement).value" />
        <div class="picks"><button v-for="w in WORDS" :key="w" type="button" class="pick" :class="{ on: f.time === w }" @click="f.time = f.time === w ? '' : w">{{ timeLabel(w) }}</button></div></div>
      <div v-if="!o" class="field"><span>{{ t('fit.who') }}</span>
        <div v-if="modes.length > 1" class="picks first"><button v-for="m in modes" :key="m" type="button" class="pick" :class="{ on: m === mode }" @click="choose(m)">{{ t(`fit.who_${m}`) }}</button></div>
        <p v-if="earlier" class="small muted hint">{{ t('fit.before', { name: earlier.stylist, date: date(earlier.date) }) }}</p>
        <div v-if="mode === 'turn'" class="next"><template v-if="next"><span class="grow"><b>{{ next.name }}</b><br /><span class="small muted">{{ t('turn.has', { n: next.count }) }}</span></span><button type="button" class="btn" @click="skip.push(next.user_id)">{{ t('turn.skip') }}</button></template>
          <template v-else><span class="grow bad">{{ t('err.no_one_free') }}</span></template></div>
        <p v-if="mode === 'turn' && passed.length" class="small muted hint">{{ passed.map((x) => `${x.name} ${why(x)}`).join(' · ') }} <button v-if="skip.length" type="button" class="link" @click="skip = []">{{ t('turn.undo') }}</button></p>
        <select v-if="mode === 'person'" v-model="f.stylist_id" :aria-label="t('f.stylist_id')"><option :value="null">{{ t('fit.later') }}</option><option v-for="x in staff(f.stylist_id)" :key="x.id" :value="x.id">{{ x.name }}</option></select></div>
      <div class="field"><span>{{ t('f.notes') }}</span><input v-model="f.note" class="input" maxlength="500" :aria-label="t('f.notes')" />
        <div class="picks"><button v-for="k in NOTES" :key="k" type="button" class="pick" @click="addNote(t(`fit.note_${k}`))">{{ t(`fit.note_${k}`) }}</button></div></div>
      <button v-if="!more" type="button" class="btn bare fold" @click="more = true">{{ t('fit.more') }}</button>
      <template v-else>
        <label class="field"><span>{{ t('f.phone') }}</span><input v-model="f.phone" class="input" type="tel" maxlength="30" autocomplete="off" :placeholder="o?.phone_masked ? o.phone : ''" /></label>
        <div class="field"><span>{{ t('f.wedding_date') }}</span><DateInput v-if="!f.wedding_tbd" v-model="f.wedding_date" :label="t('f.wedding_date')" /><label class="check tbd"><input v-model="f.wedding_tbd" type="checkbox" />{{ t('fit.tbd') }}</label></div>
        <label class="field"><span>{{ t('fit.channel') }}</span><input v-model="f.channel" class="input" maxlength="30" autocomplete="off" /></label>
        <label v-if="may('fittings.all')" class="field"><span>{{ t('f.reporter_id') }}</span><select v-model="f.reporter_id"><option :value="null">{{ o?.reporter_name || t('unset') }}</option><option v-for="x in staff(f.reporter_id)" :key="x.id" :value="x.id">{{ x.name }}</option></select></label>
        <template v-if="o"><label class="field"><span>{{ t('f.stylist_id') }}</span><select v-model="f.stylist_id"><option :value="null">{{ t('unset') }}</option><option v-for="x in staff(f.stylist_id)" :key="x.id" :value="x.id">{{ x.name }}</option></select></label>
          <label v-if="turns.some((x) => x.user_id === f.stylist_id)" class="check"><input v-model="f.turn" type="checkbox" />{{ t('fit.counts') }}</label>
          <label class="field"><span>{{ t('f.result') }}</span><select v-model="f.result"><option v-for="x in RESULTS" :key="x" :value="x">{{ t(`fit.r_${x}`) }}</option></select></label></template>
      </template>
    </form>
    <template #footer><button v-if="o && may('fittings.delete')" type="button" class="btn danger away" :disabled="busy" @click="remove">{{ t('delete') }}</button><button form="fitting" class="btn main" :disabled="busy || (!o && mode === 'turn' && !next)">{{ t('save') }}</button></template></Modal>
</template>
<style scoped>
.picks { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; } .picks.first { margin: 0 0 8px; }
.pick { min-height: 32px; padding: 4px 13px; border: 0; border-radius: var(--r-s); background: none; box-shadow: var(--rest); color: var(--muted); transition: background .15s, color .15s; }
.pick.on { background: var(--fill); color: var(--on-fill); font-weight: 600; box-shadow: none; }
[data-touch] .pick { min-height: 44px; padding: 6px 16px; }
.next { display: flex; align-items: center; gap: 12px; padding: 10px 12px; border-radius: var(--r); background: var(--sunken); } .next .btn { --hi: var(--surface); }
.src { margin-top: 6px; } .hint { margin: 8px 0; } .link { padding: 0 4px; border: 0; background: none; color: var(--accent); text-decoration: underline; }
.fold { justify-self: start; margin-left: -8px; } .tbd { margin-top: 8px; } .away { margin-right: auto; }
</style>
