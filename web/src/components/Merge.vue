<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { get, post } from '../api'
import { date, dateTime, errorText, t } from '../i18n'
import { app, sourceName, stageName, useAction } from '../store'
import Modal from './Modal.vue'
import Picker from './Picker.vue'

/** Turns two records of one client into one. `other` may be chosen here. */
const props = defineProps<{ id: number; other?: number }>()
const emit = defineEmits<{ close: []; saved: [id: number] }>()
const { busy, run } = useAction()
const a = ref<any>(null), b = ref<any>(null), error = ref('')
const chosen = ref<{ id: number; name: string } | null>(null)
interface Similar { id: number | null; name: string; phone: string; wedding_date: string | null; why: string }
const similar = ref<Similar[]>([])

/** What can differ, and which stored values go together. */
const FIELDS: Record<string, { keys?: string[]; show: (c: any) => string }> = {
  name: { show: (c) => c.name }, phone: { show: (c) => c.phone }, wechat: { show: (c) => c.wechat }, partner_name: { show: (c) => c.partner_name },
  wedding_date: { show: (c) => date(c.wedding_date) }, stage: { show: (c) => stageName(c.stage) },
  source_id: { keys: ['source_id', 'referrer_id', 'partner_id', 'partner_staff_id'], show: (c) => (c.source_name ? [sourceName({ code: c.source_code, name: c.source_name }), c.referrer_name, c.partner_shop, c.partner_staff_name].filter(Boolean).join(' · ') : '') },
  owner_id: { show: (c) => c.owner_name ?? '' },
}
const pick = reactive<Record<string, 'a' | 'b'>>({})
const notes = ref('')
const conflicts = computed(() => (a.value && b.value ? Object.keys(FIELDS).filter((k) => { const [x, y] = [FIELDS[k].show(a.value), FIELDS[k].show(b.value)]; return x && y && x !== y }) : []))
const extra = (k: 'phone' | 'wechat') => { const lost = (pick[k] === 'a' ? b : a).value[k]; return conflicts.value.includes(k) ? t(`merge.other_${k}`, { value: lost }) : '' }
const suggested = () => [a.value.notes, b.value.notes !== a.value.notes && b.value.notes, extra('phone'), extra('wechat')].filter(Boolean).join('\n')
let written = ''
const moves = computed(() => (b.value ? [['nav.orders', b.value.orders], ['cal.appointment', b.value.appointments], ['customer.referrals', b.value.referrals], ['customer.relations', b.value.relations]].filter(([, l]) => l.length).map(([k, l]) => `${t(k)} ${l.length}`).join(' · ') : ''))

async function open(other: number) {
  error.value = ''
  try {
    const [x, y] = await Promise.all([get(`/api/customers/${props.id}`), get(`/api/customers/${other}`)])
    for (const k in FIELDS) pick[k] = FIELDS[k].show(x) || !FIELDS[k].show(y) ? 'a' : 'b'
    // The one who got further tells more; a lost client who came back is not lost.
    const order = app.stages.map((s) => s.code)
    const far = (c: any) => (c.stage === 'lost' ? -1 : order.indexOf(c.stage))
    if (far(y) > far(x)) pick.stage = 'b'
    a.value = x
    b.value = y
    notes.value = written = suggested()
  } catch (e) { error.value = errorText(e) }
}
// A number not kept moves to the notes, unless those were edited by hand.
watch(() => [pick.phone, pick.wechat], () => { if (b.value && notes.value === written) notes.value = written = suggested() })
if (props.other) open(props.other)
else get(`/api/customers/${props.id}`).then(async (c) => {
  a.value = c
  similar.value = (await post<Similar[]>('/api/customers/similar', { id: c.id, name: c.name, phone: c.phone, wechat: c.wechat, partner_name: c.partner_name })).filter((x) => x.id)
}).catch((e) => (error.value = errorText(e)))
watch(chosen, (c) => { if (c) open(c.id) })

async function save() {
  const from = (k: string) => (pick[k] === 'a' ? a : b).value
  const body: Record<string, unknown> = { other: b.value.id, version: a.value.version, other_version: b.value.version, notes: notes.value, tag_ids: [...new Set([...a.value.tag_ids, ...b.value.tag_ids])] }
  for (const k in FIELDS) for (const key of FIELDS[k].keys ?? [k]) body[key] = from(k)[key]
  if (await run(() => post(`/api/customers/${props.id}/merge`, body), t('merge.done'))) emit('saved', props.id)
}
const about = (c: any) => [t('merge.added', { date: dateTime(c.created_at) }), c.creator_name].filter(Boolean).join(' · ')
</script>
<template>
  <Modal :title="t('merge.title')" @close="emit('close')">
    <p v-if="error" class="note bad">{{ error }}</p>
    <div v-if="!b && !other" class="stack">
      <p class="muted">{{ t('merge.choose', { name: a?.name ?? '' }) }}</p>
      <ul v-if="similar.length" class="list"><li v-for="x in similar" :key="x.id!"><button type="button" class="item" @click="open(x.id!)"><span class="grow"><b>{{ x.name }}</b> <span class="chip" :class="['phone', 'wechat'].includes(x.why) ? 'c-red' : 'c-amber'">{{ t(`similar.${x.why}`) }}</span></span><span class="small muted num">{{ x.phone || date(x.wedding_date) }}</span></button></li></ul>
      <Picker v-model="chosen" :exclude="id" />
    </div>
    <form v-else-if="a && b" id="merge" class="stack" @submit.prevent="save">
      <div class="pair heads"><div v-for="c in [a, b]" :key="c.id"><b>{{ c.name }}</b><p class="small muted">{{ about(c) }}</p></div></div>
      <p class="muted small">{{ t(conflicts.length ? 'merge.differ' : 'merge.same') }}</p>
      <fieldset v-for="k in conflicts" :key="k"><legend class="label">{{ t(`f.${k}`) }}</legend>
        <div class="pair"><label v-for="s in (['a', 'b'] as const)" :key="s" class="choice" :class="{ on: pick[k] === s }"><input v-model="pick[k]" type="radio" :name="k" :value="s" />{{ FIELDS[k].show(s === 'a' ? a : b) }}</label></div></fieldset>
      <label class="field"><span>{{ t('f.notes') }}</span><textarea v-model="notes" maxlength="5000" /></label>
      <p class="note">{{ moves ? t('merge.moves', { what: moves }) : '' }} {{ t('merge.final', { name: b.name }) }}</p>
    </form>
    <template #footer><button v-if="b && !other" type="button" class="btn" @click="b = null; chosen = null">{{ t('merge.back') }}</button><button v-if="b" form="merge" class="btn main" :disabled="busy">{{ t('merge.do') }}</button></template>
  </Modal>
</template>
<style scoped>
.pair { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
.heads > div { padding: 0 12px; min-width: 0; overflow-wrap: anywhere; }
fieldset { border: 0; margin: 0; padding: 0; min-width: 0; }
.choice { display: flex; align-items: center; gap: 8px; min-width: 0; min-height: 40px; padding: 8px 12px; border-radius: var(--r); background: var(--sunken); color: var(--muted); overflow-wrap: anywhere; cursor: pointer; transition: box-shadow .15s, color .15s; }
.choice:hover { color: var(--ink); }
.choice.on { background: var(--surface); box-shadow: 0 0 0 1.5px var(--accent); color: var(--ink); font-weight: 600; }
.choice input { accent-color: var(--accent); flex: none; margin: 0; }
</style>
