<script setup lang="ts">
import { computed, inject, reactive, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { api, get, post } from '../api'
import AppointmentForm from '../components/AppointmentForm.vue'
import Chips from '../components/Chips.vue'
import CustomerForm from '../components/CustomerForm.vue'
import Copy from '../components/Copy.vue'
import Icon from '../components/Icon.vue'
import Merge from '../components/Merge.vue'
import Modal from '../components/Modal.vue'
import Picker from '../components/Picker.vue'
import { money } from '../goods'
import { date, dateTime, t } from '../i18n'
import { formatPhone } from '../search'
import { ask, may, RELATIONS, sourceName, useAction, useLoad } from '../store'

const route = useRoute(), router = useRouter()
const url = `/api/customers/${route.params.id}`
const { data: c, error, load } = useLoad(async () => { const r = await get(url); if (notes.value === saved) notes.value = r.notes; saved = r.notes; shown.value = ''; return r })
const { busy, run } = useAction()
const newOrder = inject<(p?: any) => void>('order')!
const visit = ref<any>(null)
const setVisit = async (a: any, status: string) => { if (await run(() => api('PATCH', `/api/appointments/${a.id}`, { status }), t('saved'))) load() }
const reward = (r: any) => (r.mode === 'points' ? t('reward.points', { n: r.amount }) : money(r.amount))
const shown = ref(''), editing = ref<any>(null), relating = ref(false), merging = ref(false)
// What is being typed survives a reload.
const notes = ref('')
let saved = ''
const relation = reactive({ type: 'friend', note: '' })
const other = ref<{ id: number; name: string } | null>(null)
const phone = computed(() => shown.value || c.value?.phone)

const reveal = () => run(async () => (shown.value = (await post(`${url}/reveal`)).phone))
const edit = () => (c.value.phone_masked && !may('customers.phone') ? (editing.value = { ...c.value }) : run(async () => (editing.value = { ...c.value, phone_masked: false, phone: c.value.phone_masked ? (await post(`${url}/reveal`)).phone : c.value.phone })))
const saveNotes = async () => { if (await run(() => api('PATCH', url, { version: c.value.version, notes: notes.value }), t('saved'))) { saved = notes.value = notes.value.trim(); load() } }
async function relate() { if (other.value && (await run(() => post(`${url}/relations`, { ...relation, customer_id: other.value!.id }), t('saved')))) { relating.value = false; other.value = null; relation.note = ''; load() } }
async function unrelate(r: any) { if (await ask(t('customer.unrelate_ask', { name: r.name }), t('remove'), true) && (await run(() => api('DELETE', `/api/relations/${r.id}`)))) load() }
async function remove() { if (await ask(t('customer.delete_ask', { name: c.value.name }), t('delete'), true) && (await run(() => api('DELETE', url), t('customer.deleted_done')))) router.push('/customers') }
async function restore() { if (await run(() => post(`${url}/restore`), t('saved'))) load() }
</script>
<template>
  <div class="page">
    <p v-if="error" class="note bad">{{ error }}</p>
    <template v-if="c">
      <p v-if="c.deleted_at" class="note row between">{{ t('customer.is_deleted') }}<button class="btn" @click="restore">{{ t('restore') }}</button></p>
      <div class="row between"><div class="stack head"><h1>{{ c.name }}</h1><Chips :stage="c.stage" :tags="c.tag_ids" /></div>
        <div v-if="!c.deleted_at" class="row"><button v-if="may('orders.edit')" class="btn main" @click="newOrder({ customer: c })">{{ t('order.add') }}</button><button v-if="may('customers.edit')" class="btn" @click="visit = {}">{{ t('appt.add') }}</button><a v-if="phone && !(c.phone_masked && !shown)" class="btn" :href="`tel:${phone}`"><Icon name="phone" />{{ t('call') }}</a>
          <RouterLink class="btn" :to="`/graph?focus=${c.id}`">{{ t('nav.graph') }}</RouterLink><button v-if="may('customers.edit')" class="btn" @click="edit">{{ t('edit') }}</button><RouterLink class="btn" :to="`/print?ids=${c.id}`">{{ t('print.do') }}</RouterLink><button v-if="may('customers.merge')" class="btn" @click="merging = true">{{ t('merge.do') }}</button><button v-if="may('customers.delete')" class="btn danger" @click="remove">{{ t('delete') }}</button></div></div>
      <div class="cols">
        <div class="stack">
          <section v-if="c.appointments.some((a: any) => a.status === 'booked')" class="panel"><header><h2>{{ t('cal.appointment') }}</h2></header><ul class="list"><li v-for="a in c.appointments.filter((a: any) => a.status === 'booked')" :key="a.id" class="item visit"><span class="grow"><b>{{ date(a.date) }} {{ a.time }}</b> · {{ t(`appt.${a.type}`) }}<template v-if="a.note"><br /><span class="small muted">{{ a.note }}</span></template></span>
            <span v-if="may('customers.edit')" class="row"><button class="btn" :disabled="busy" @click="setVisit(a, 'done')">{{ t('appt.done') }}</button><button class="btn bare" @click="visit = a">{{ t('edit') }}</button><button class="btn bare danger" :disabled="busy" @click="setVisit(a, 'cancelled')">{{ t('cancel') }}</button></span></li></ul></section>
          <section v-if="c.orders.length" class="panel"><header><h2>{{ t('nav.orders') }}</h2></header><ul class="list"><li v-for="o in c.orders" :key="o.id"><RouterLink class="item" :to="`/orders/${o.id}`"><span class="grow"><b class="num">{{ o.no }}</b><br /><span v-if="o.pickup_date" class="small muted">{{ date(o.pickup_date) }} → {{ date(o.return_date) }}</span></span><span class="num">{{ money(o.due) }}</span><span class="chip" :class="`o-${o.status}`">{{ t(`ostate.${o.status}`) }}</span></RouterLink></li></ul></section>
          <section class="panel pad"><form v-if="!c.deleted_at && may('customers.edit')" class="stack" @submit.prevent="saveNotes"><h2>{{ t('f.notes') }}</h2>
            <textarea v-model="notes" rows="6" maxlength="5000" :placeholder="t('notes.hint')" :aria-label="t('f.notes')" />
            <div><button class="btn main" :disabled="busy || notes.trim() === c.notes">{{ t('save') }}</button></div></form>
            <template v-else><h2>{{ t('f.notes') }}</h2><p class="text">{{ c.notes || '—' }}</p></template></section>
        </div>
        <div class="stack">
          <section class="panel pad"><dl>
            <dt>{{ t('f.phone') }}</dt><dd class="num">{{ formatPhone(phone) || '—' }}<Copy v-if="phone && (!c.phone_masked || shown)" :text="phone" /> <button v-if="c.phone_masked && !shown && may('customers.phone')" class="btn bare small" @click="reveal">{{ t('customer.reveal') }}</button></dd>
            <dt>{{ t('f.wechat') }}</dt><dd>{{ c.wechat || '—' }}<Copy v-if="c.wechat" :text="c.wechat" /></dd>
            <dt>{{ t('f.partner_name') }}</dt><dd>{{ c.partner_name || '—' }}</dd>
            <dt>{{ t('f.wedding_date') }}</dt><dd>{{ date(c.wedding_date) || '—' }}</dd>
            <dt>{{ t('f.source_id') }}</dt><dd>{{ c.source_name ? sourceName({ code: c.source_code, name: c.source_name }) : '—' }}</dd>
            <template v-if="c.from_date"><dt>{{ t('origin.title') }}</dt><dd>{{ t('nav.fittings') }} {{ date(c.from_date) }}</dd></template>
            <template v-if="c.referrer_id"><dt>{{ t('f.referrer_id') }}</dt><dd><RouterLink v-if="c.referrer_open" :to="`/customers/${c.referrer_id}`">{{ c.referrer_name }}</RouterLink><template v-else>{{ c.referrer_name }}</template></dd></template>
            <template v-if="c.partner_id"><dt>{{ t('f.partner_shop') }}</dt><dd>{{ c.partner_shop }}</dd><dt>{{ t('f.partner_staff_id') }}</dt><dd>{{ c.partner_staff_name ?? t('shops.no_staff') }}</dd></template>
            <dt>{{ t('f.owner_id') }}</dt><dd>{{ c.owner_name || t('unassigned') }}</dd>
            <dt>{{ t('created') }}</dt><dd class="num">{{ dateTime(c.created_at) }}<template v-if="c.creator_name"> · {{ c.creator_name }}</template></dd></dl></section>
          <section class="panel"><header><h2>{{ t('customer.referrals') }}</h2><span class="muted num">{{ c.referrals.length }}</span></header>
            <ul class="list"><li v-for="r in c.referrals" :key="r.customer_id"><component :is="r.open ? 'RouterLink' : 'div'" class="item" :to="`/customers/${r.customer_id}`"><b class="grow">{{ r.name }}</b><Chips v-if="r.open" :stage="r.stage" /></component></li></ul>
            <p v-if="!c.referrals.length" class="empty">{{ t('customer.no_referrals') }}</p></section>
          <section v-if="c.rewards.length" class="panel"><header><h2>{{ t('nav.rewards') }}</h2></header><ul class="list"><li v-for="r in c.rewards" :key="r.id" class="item"><span class="grow">{{ r.customer_name }}</span><span class="small muted">{{ t(r.revoked_at ? (r.paid_at ? 'reward.show_reclaim' : 'reward.revoked') : r.paid_at ? 'reward.show_paid' : 'reward.show_due') }}</span><b class="num">{{ reward(r) }}</b></li></ul></section>
          <section class="panel"><header><h2>{{ t('customer.relations') }}</h2><button v-if="!c.deleted_at && may('customers.edit')" class="btn bare" @click="relating = true">{{ t('add') }}</button></header>
            <ul class="list"><li v-for="r in c.relations" :key="r.id" class="item"><span class="grow"><RouterLink v-if="r.open" :to="`/customers/${r.customer_id}`">{{ r.name }}</RouterLink><b v-else>{{ r.name }}</b><span class="muted"> · {{ t(`relation.${r.type}`) }}</span><br v-if="r.note" /><span class="small muted">{{ r.note }}</span></span>
              <button v-if="may('customers.edit')" class="btn bare" :aria-label="t('remove')" @click="unrelate(r)"><Icon name="close" /></button></li></ul>
            <p v-if="!c.relations.length" class="empty">{{ t('customer.no_relations') }}</p></section>
        </div>
      </div>
      <AppointmentForm v-if="visit" :customer="c.id" :appointment="visit.id ? visit : undefined" @close="visit = null" @saved="visit = null; load()" />
      <CustomerForm v-if="editing" :customer="editing" @close="editing = null" @saved="editing = null; load()" />
      <Merge v-if="merging" :id="c.id" @close="merging = false" @saved="merging = false; load()" />
      <Modal v-if="relating" :title="t('customer.add_relation')" @close="relating = false">
        <form id="relate" class="stack" @submit.prevent="relate"><div class="field"><span>{{ t('f.customer_id') }}</span><Picker v-model="other" :exclude="c.id" /></div>
          <label class="field"><span>{{ t('f.type') }}</span><select v-model="relation.type"><option v-for="x in RELATIONS" :key="x" :value="x">{{ t(`relation.${x}`) }}</option></select></label>
          <label class="field"><span>{{ t('f.notes') }}</span><input v-model="relation.note" class="input" maxlength="200" /></label></form>
        <template #footer><button form="relate" class="btn main" :disabled="busy || !other">{{ t('save') }}</button></template></Modal>
    </template>
  </div>
</template>
<style scoped>
.head { gap: 6px; }
.cols { display: grid; grid-template-columns: 3fr 2fr; gap: 40px 64px; align-items: start; }
dl { display: grid; grid-template-columns: auto 1fr; gap: 9px 18px; }
dt { color: var(--muted); }
dd { text-align: right; overflow-wrap: anywhere; }
dd .btn { color: var(--accent); }
html:not([data-touch]) dd .btn { min-height: 0; padding: 0 4px; }
.text { white-space: pre-wrap; overflow-wrap: anywhere; }
.visit { flex-wrap: wrap; }
@media (max-width: 900px) { .cols { grid-template-columns: minmax(0, 1fr); } .cols > :last-child { order: -1; } }
</style>
