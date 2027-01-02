<script setup lang="ts">
import { computed, onUnmounted, reactive, ref, watch } from 'vue'
import { api, ApiError, get, post } from '../api'
import { iso } from '../days'
import { date, errorText, t } from '../i18n'
import { bare } from '../partners'
import type { Origin } from '../origins'
import { matchAt } from '../search'
import { activeStages, app, may, sourceName, stageName, toast } from '../store'
import DateInput from './DateInput.vue'
import Modal from './Modal.vue'
import OriginPick from './OriginPick.vue'
import Picker from './Picker.vue'

/** `link` offers the way to the client's own page, where the form is opened from somewhere else. */
const props = defineProps<{ customer?: any; link?: boolean; from?: Origin }>()
const emit = defineEmits<{ close: []; saved: [id: number] }>()
const c = props.customer
const today = iso(new Date()), addedOn = c ? iso(new Date(c.created_at)) : today
const f = reactive({
  added_on: addedOn,
  name: c?.name ?? '', phone: c?.phone ?? '', wechat: c?.wechat ?? '', partner_name: c?.partner_name ?? '', wedding_date: c?.wedding_date ?? '',
  stage: c?.stage ?? 'new', source_id: c?.source_id ?? '', owner_id: c ? (c.owner_id ?? '') : app.user!.id,
  partner_id: c?.partner_id ?? '', partner_staff_id: c?.partner_staff_id ?? '', tag_ids: [...(c?.tag_ids ?? [])] as number[], notes: c?.notes ?? '',
})
const referrer = ref<{ id: number; name: string } | null>(c?.referrer_id ? { id: c.referrer_id, name: c.referrer_name } : null)
// A hidden number stays hidden, and is left alone when saving, until they ask for it.
const hidden = ref(!!c?.phone_masked), revealing = ref(false)
async function reveal() {
  if (revealing.value) return
  revealing.value = true
  try { f.phone = (await post(`/api/customers/${c.id}/reveal`)).phone; hidden.value = false } catch (e) { toast(errorText(e), true) } finally { revealing.value = false }
}
// Taken over from the fitting table: a copy, which only remembers where it came from.
const from = ref<Origin | null>(null)
function take(x: Origin | null) {
  from.value = x
  if (!x) return
  f.name = x.name
  if (!x.hidden && x.phone) f.phone = x.phone
  if (x.wedding_date) f.wedding_date = x.wedding_date
}
const busy = ref(false), error = ref(''), duplicate = ref(false)
const isReferral = computed(() => !!app.sources.find((s) => s.id === f.source_id)?.is_referral)
const isPartner = computed(() => !!app.sources.find((s) => s.id === f.source_id)?.is_partner)
const sources = computed(() => app.sources.filter((s) => s.active || s.id === c?.source_id))

// Looks for the same person while typing, so nobody fills in the whole form for someone already on file.
interface Similar { id: number | null; name: string; phone: string; partner_name: string; wedding_date: string | null; owner: string; why: 'phone' | 'wechat' | 'name' | 'couple' }
const similar = ref<Similar[]>([])
const sure = computed(() => similar.value.some((x) => x.why === 'phone' || x.why === 'wechat'))
let timer = 0, asked = 0
const typed = () => [f.name, hidden.value ? '' : f.phone, f.wechat, f.partner_name].map((x) => x.trim()).join('\n')
const before = typed()
watch(typed, (now) => {
  clearTimeout(timer)
  const mine = ++asked
  if (now === before) { similar.value = []; return }
  timer = window.setTimeout(async () => {
    const r = await post<Similar[]>('/api/customers/similar', { id: c?.id, name: f.name, phone: hidden.value ? '' : f.phone, wechat: f.wechat, partner_name: f.partner_name }).catch(() => [])
    if (mine === asked) similar.value = r
  }, 300)
})
onUnmounted(() => { clearTimeout(timer); asked++ })
if (props.from) take(props.from)

// A new source can be added on the spot.
const NEW = 'new', naming = ref(false), sourceTitle = ref(''), addingSource = ref(false)
function pickSource(e: Event) {
  const el = e.target as HTMLSelectElement
  if (el.value !== NEW) { f.source_id = el.value && Number(el.value); return }
  el.value = String(f.source_id)
  sourceTitle.value = ''
  naming.value = true
}
async function addSource() {
  const name = sourceTitle.value.trim()
  if (!name || addingSource.value) return
  addingSource.value = true
  try {
    const { id } = await post('/api/sources', { name })
    app.sources = (await get('/api/boot')).sources
    f.source_id = id
    naming.value = false
  } catch (e) { toast(errorText(e), true) } finally { addingSource.value = false }
}
// Which partner shop sent the client, then who there. Often one shop sends several in a row, so the last one is suggested.
const LAST = 'partner_shop', find = ref('')
const shops = computed(() => app.partners.filter((p) => p.active || p.id === c?.partner_id))
const people = computed(() => {
  const all = shops.value.find((p) => p.id === f.partner_id)?.staff.filter((x) => x.active || x.id === c?.partner_staff_id) ?? []
  return { all, shown: all.filter((x) => x.id === f.partner_staff_id || matchAt(x.name, find.value) || !find.value.trim()) }
})
function pickShop(id: number | '') { Object.assign(f, { partner_id: id, partner_staff_id: '' }); find.value = ''; hiring.value = false }
watch(isPartner, (on) => {
  if (!on || f.partner_id) return
  const open = app.partners.filter((p) => p.active), last = open.find((p) => String(p.id) === localStorage.getItem(LAST)) ?? (open.length === 1 ? open[0] : undefined)
  if (last) pickShop(last.id)
})
// A person not on the list yet can be added on the spot.
const hiring = ref(false), staffName = ref('')
async function addStaff() {
  const shop = shops.value.find((p) => p.id === f.partner_id), name = bare(shop?.name ?? '', staffName.value)
  if (!shop || !name || addingSource.value) return
  addingSource.value = true
  try {
    const { id } = await post(`/api/partners/${shop.id}/staff`, { name })
    app.partners = (await get('/api/boot')).partners
    if (f.partner_id === shop.id) f.partner_staff_id = id
    hiring.value = false
  } catch (e) { toast(errorText(e), true) } finally { addingSource.value = false }
}
const of = (kind: string) => app.labels.filter((l) => l.kind === kind)
const toggle = (id: number) => (f.tag_ids = f.tag_ids.includes(id) ? f.tag_ids.filter((x) => x !== id) : [...f.tag_ids, id])

async function save(allow = false) {
  if (busy.value) return
  busy.value = true
  error.value = ''
  duplicate.value = false
  try {
    const body = { ...f, added_on: f.added_on === addedOn ? undefined : f.added_on, phone: hidden.value ? undefined : f.phone, referrer_id: isReferral.value ? referrer.value?.id : null, partner_id: isPartner.value ? f.partner_id : null, partner_staff_id: isPartner.value ? f.partner_staff_id : null, from_fitting_id: from.value?.id, version: c?.version, allow_duplicate: allow }
    const r = c ? await api('PATCH', `/api/customers/${c.id}`, body) : await post('/api/customers', body)
    if (body.partner_id) localStorage.setItem(LAST, String(body.partner_id))
    toast(t('saved'))
    emit('saved', r.id)
  } catch (e) {
    error.value = errorText(e)
    duplicate.value = e instanceof ApiError && e.code === 'duplicate_phone' && e.details.can_override
  } finally { busy.value = false }
}
</script>
<template>
  <Modal :title="t(c ? 'customer.edit' : 'customer.add')" @close="emit('close')">
    <form id="customer" class="grid2" @submit.prevent="save()">
      <div class="field"><label class="field"><span>{{ t('f.name') }} <b>*</b></span><input v-model="f.name" class="input" required maxlength="60" autocomplete="off" /></label><OriginPick v-if="!c" :model-value="from" :q="f.name" :kinds="['fitting']" @update:model-value="take" /></div>
      <div v-if="hidden" class="field"><span>{{ t('f.phone') }}</span><div class="naming"><input :value="f.phone" class="input" readonly :aria-label="t('f.phone')" /><button v-if="may('customers.phone')" type="button" class="btn" :disabled="revealing" @click="reveal">{{ t('customer.reveal') }}</button></div></div>
      <label v-else class="field"><span>{{ t('f.phone') }}</span><input v-model="f.phone" class="input" type="tel" maxlength="30" autocomplete="off" /></label>
      <label class="field"><span>{{ t('f.wechat') }}</span><input v-model="f.wechat" class="input" maxlength="60" autocomplete="off" /></label>
      <label class="field"><span>{{ t('f.partner_name') }}</span><input v-model="f.partner_name" class="input" maxlength="60" autocomplete="off" /></label>
      <section v-if="similar.length" class="wide note similar" role="status"><p :class="{ bad: sure }">{{ t(sure ? 'similar.sure' : 'similar.maybe') }}</p>
        <ul><li v-for="(x, i) in similar" :key="i"><span class="grow"><b>{{ x.name }}</b> <span class="chip" :class="x.why === 'phone' || x.why === 'wechat' ? 'c-red' : 'c-amber'">{{ t(`similar.${x.why}`) }}</span><br />
          <span class="muted num">{{ [x.phone, x.wedding_date && `${t('f.wedding_date')} ${date(x.wedding_date)}`, x.partner_name && `${t('f.partner_name')} ${x.partner_name}`, `${t('f.owner_id')} ${x.owner || t('unassigned')}`].filter(Boolean).join(' · ') }}</span></span>
          <a v-if="x.id" class="btn bare" :href="`/customers/${x.id}`" target="_blank">{{ t('similar.open') }}</a></li></ul></section>
      <div class="field"><span>{{ t('f.wedding_date') }}</span><DateInput v-model="f.wedding_date" :label="t('f.wedding_date')" /></div>
      <div class="field"><span>{{ t('f.added_on') }}</span><DateInput v-model="f.added_on" :label="t('f.added_on')" :max="today" required /></div>
      <label class="field"><span>{{ t('f.stage') }}</span><select v-model="f.stage"><option v-for="s in activeStages(f.stage)" :key="s.code" :value="s.code">{{ stageName(s) }}</option></select></label>
      <div v-if="naming" class="field"><span>{{ t('source.add') }}</span><div class="naming"><input v-model="sourceTitle" class="input" maxlength="30" :placeholder="t('source.new')" :aria-label="t('source.new')" @vue:mounted="(n: any) => n.el.focus()" @keydown.enter.prevent="addSource" @keydown.esc.stop.prevent="naming = false" />
        <button type="button" class="btn" :disabled="addingSource || !sourceTitle.trim()" @click="addSource">{{ t('add') }}</button><button type="button" class="btn bare" @click="naming = false">{{ t('cancel') }}</button></div></div>
      <label v-else class="field"><span>{{ t('f.source_id') }}</span><select :value="f.source_id" @change="pickSource"><option value="">{{ t('unset') }}</option><option v-for="s in sources" :key="s.id" :value="s.id">{{ sourceName(s) }}</option><option v-if="may('lists')" :value="NEW">＋ {{ t('source.add') }}</option></select></label>
      <div v-if="isReferral" class="wide field"><span>{{ t('f.referrer_id') }} <b>*</b></span><Picker v-model="referrer" :exclude="c?.id" /></div>
      <label v-if="isPartner" class="wide field"><span>{{ t('f.partner_shop') }}</span><select :value="f.partner_id" @change="pickShop(Number(($event.target as HTMLSelectElement).value) || '')"><option value="">{{ t('unset') }}</option><option v-for="p in shops" :key="p.id" :value="p.id">{{ p.name }}</option></select>
        <span v-if="!shops.length" class="small muted">{{ t('partner.setup_first') }}</span></label>
      <div v-if="isPartner && f.partner_id" class="wide field" role="group" :aria-label="t('f.partner_staff_id')"><span>{{ t('f.partner_staff_id') }}</span>
        <input v-if="people.all.length > 8" v-model="find" class="input" type="search" maxlength="30" autocomplete="off" :placeholder="t('partner.find')" :aria-label="t('partner.find')" @keydown.enter.prevent="people.shown.length === 1 && (f.partner_staff_id = people.shown[0].id)" />
        <div class="row tags"><button v-for="x in people.shown" :key="x.id" type="button" class="tag" :class="{ on: x.id === f.partner_staff_id }" :aria-pressed="x.id === f.partner_staff_id" @click="f.partner_staff_id = x.id === f.partner_staff_id ? '' : x.id">{{ x.name }}</button>
          <button v-if="may('partners') && !hiring" type="button" class="btn bare" @click="hiring = true; staffName = find">＋ {{ t('partner.staff_new') }}</button></div>
        <div v-if="hiring" class="naming"><input v-model="staffName" class="input" maxlength="30" :placeholder="t('partner.staff_new')" :aria-label="t('partner.staff_new')" @vue:mounted="(n: any) => n.el.focus()" @keydown.enter.prevent="addStaff" @keydown.esc.stop.prevent="hiring = false" />
          <button type="button" class="btn" :disabled="addingSource || !staffName.trim()" @click="addStaff">{{ t('add') }}</button><button type="button" class="btn bare" @click="hiring = false">{{ t('cancel') }}</button></div>
        <span v-if="!f.partner_staff_id" class="small muted">{{ t('partner.later') }}</span></div>
      <div v-if="of('tag').length" class="wide field"><span>{{ t('f.tags') }}</span>
        <div class="row tags"><button v-for="l in of('tag')" :key="l.id" type="button" class="tag" :class="{ on: f.tag_ids.includes(l.id) }" :aria-pressed="f.tag_ids.includes(l.id)" @click="toggle(l.id)"><span class="chip" :class="`c-${l.color}`">{{ l.name }}</span></button></div></div>
      <label v-if="may('customers.all')" class="field"><span>{{ t('f.owner_id') }}</span><select v-model="f.owner_id"><option value="">{{ t('unassigned') }}</option><option v-for="u in app.users" :key="u.id" :value="u.id">{{ u.name }}</option></select></label>
      <label class="field wide"><span>{{ t('f.notes') }}</span><textarea v-model="f.notes" maxlength="5000" /></label>
    </form>
    <template #footer>
      <RouterLink v-if="link" class="btn bare open" :to="`/customers/${c.id}`">{{ t('customer.open') }}</RouterLink>
      <p v-if="error" class="grow small bad" role="alert">{{ error }}</p>
      <button v-if="duplicate" type="button" class="btn" @click="save(true)">{{ t('customer.save_anyway') }}</button>
      <button type="submit" form="customer" class="btn main" :disabled="busy">{{ t('save') }}</button>
    </template>
  </Modal>
</template>
<style scoped>
.open { margin-right: auto; }
.tags { gap: 6px; }
.naming { display: flex; gap: 6px; } .naming .input { flex: 1; min-width: 0; }
.similar { display: grid; gap: 8px; } .similar p { font-weight: 600; } .similar ul { display: grid; gap: 8px; } .similar li { display: flex; align-items: center; gap: 10px; }
.tag { border: 0; border-radius: var(--r); padding: 4px 8px; background: none; min-height: 32px; }
.tag:hover, .tag.on { background: var(--hi); } .tag.on .chip { color: var(--ink); font-weight: 600; }
</style>
