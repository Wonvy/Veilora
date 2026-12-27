<script setup lang="ts">
import { computed, reactive, ref } from 'vue'
import { api, post } from '../api'
import { money, toCents, yuan } from '../goods'
import { t } from '../i18n'
import { bare, peopleIn } from '../partners'
import { app, ask, boot, useAction, type Partner } from '../store'
import Modal from '../components/Modal.vue'
import PartnerTabs from '../components/PartnerTabs.vue'
const { busy, run } = useAction()
const e = reactive({ open: '' as '' | 'shop' | 'staff', id: 0, shop: 0, name: '', lead: 10 as number | '' })
const editShop = (p?: Partner) => Object.assign(e, { open: 'shop', id: p?.id ?? 0, name: p?.name ?? '', lead: p ? yuan(p.lead_fee!) : 10 })
const editStaff = (shop: number, x?: { id: number; name: string }) => Object.assign(e, { open: 'staff', shop, id: x?.id ?? 0, name: x?.name ?? '' })
async function save() {
  const isShop = e.open === 'shop'
  const body = isShop ? { name: e.name, lead_fee: toCents(e.lead) } : { name: e.name }
  const url = isShop ? '/api/partners' : e.id ? '/api/partner-staff' : `/api/partners/${e.shop}/staff`
  if (await run(async () => { await (e.id ? api('PATCH', `${url}/${e.id}`, body) : post(url, body)); await boot() }, t('saved'))) e.open = ''
}
const toggle = (url: string, x: { active: number }) => run(async () => { await api('PATCH', url, { active: !x.active }); await boot() })
async function del(url: string, name: string) { if (await ask(t('partner.delete_ask', { name }), t('delete'), true)) run(async () => { await api('DELETE', url); await boot() }) }
const quick = ref<Record<number, string>>({})
async function add(p: Partner) {
  const name = bare(p.name, quick.value[p.id] ?? '')
  if (name && (await run(async () => { await post(`/api/partners/${p.id}/staff`, { name }); await boot() }))) quick.value[p.id] = ''
}
/** A whole list at once, as pasted from a chat. What will be added is shown first. */
const many = reactive({ shop: null as Partner | null, text: '' })
const found = computed(() => (many.shop ? peopleIn(many.shop.name, many.text).map((name) => ({ name, there: many.shop!.staff.some((x) => x.name === name) })) : []))
const fresh = computed(() => found.value.filter((x) => !x.there).map((x) => x.name))
async function addMany() {
  const shop = many.shop!, names = fresh.value
  if (await run(async () => { await post(`/api/partners/${shop.id}/staff`, { names }); await boot() }, t('partner.added_n', { n: names.length }))) many.shop = null
}
</script>
<template>
  <div class="page"><PartnerTabs><button class="btn" @click="editShop()">{{ t('partner.add') }}</button></PartnerTabs>
  <p class="small muted">{{ t('partner.note') }}</p>
  <section v-for="p in app.partners" :key="p.id" class="panel"><header><div><h2 :class="{ muted: !p.active }">{{ p.name }}</h2><p class="small muted">{{ t('commission.lead') }} {{ money(p.lead_fee!) }} · {{ t('commission.deal') }} {{ t('partner.by_hand') }}</p></div>
    <div class="row"><button class="btn bare" @click="editShop(p)">{{ t('edit') }}</button><button class="btn bare" :disabled="busy" @click="toggle(`/api/partners/${p.id}`, p)">{{ t(p.active ? 'disable' : 'enable') }}</button><button v-if="!p.staff.length" class="btn bare danger" :disabled="busy" @click="del(`/api/partners/${p.id}`, p.name)">{{ t('delete') }}</button></div></header>
    <ul class="list"><li v-for="x in p.staff" :key="x.id" class="item"><span class="grow" :class="{ muted: !x.active }">{{ x.name }}</span><button class="btn bare" @click="editStaff(p.id, x)">{{ t('edit') }}</button><button class="btn bare" :disabled="busy" @click="toggle(`/api/partner-staff/${x.id}`, x)">{{ t(x.active ? 'disable' : 'enable') }}</button><button class="btn bare danger" :disabled="busy" @click="del(`/api/partner-staff/${x.id}`, x.name)">{{ t('delete') }}</button></li></ul>
    <form class="quick" @submit.prevent="add(p)"><input v-model="quick[p.id]" class="input" maxlength="30" :placeholder="t('partner.staff_new')" :aria-label="t('partner.staff_new')" /><button class="btn" :disabled="busy || !quick[p.id]?.trim()">{{ t('add') }}</button><button type="button" class="btn bare" @click="Object.assign(many, { shop: p, text: '' })">{{ t('partner.many') }}</button></form></section>
  <p v-if="!app.partners.length" class="panel empty">{{ t('partner.none') }}</p>
  <Modal v-if="e.open" slim :title="e.open === 'shop' ? t('f.partner_shop') : t('f.partner_staff_id')" @close="e.open = ''">
    <form id="partner" class="stack" @submit.prevent="save"><label class="field"><span>{{ t('f.label_name') }}</span><input v-model="e.name" class="input" required maxlength="30" /></label>
      <template v-if="e.open === 'shop'"><label class="field"><span>{{ t('f.lead_fee') }}</span><input v-model="e.lead" class="input" type="number" min="0" step="0.01" required /></label>
        <p class="small muted">{{ t('partner.fee_note') }}</p></template></form>
    <template #footer><button form="partner" class="btn main" :disabled="busy">{{ t('save') }}</button></template></Modal>
  <Modal v-if="many.shop" slim :title="`${many.shop.name} · ${t('partner.many')}`" @close="many.shop = null">
    <form id="many" class="stack" @submit.prevent="addMany"><label class="field"><span>{{ t('partner.many_note', { name: many.shop.name }) }}</span><textarea v-model="many.text" class="input" rows="4" maxlength="5000" :placeholder="t('partner.many_example')" /></label>
      <div v-if="found.length" role="status"><p class="small muted">{{ t('partner.many_found', { n: fresh.length }) }}</p><p class="row names"><span v-for="x in found" :key="x.name" class="chip" :class="x.there ? 'muted' : 'c-green'">{{ x.name }}<template v-if="x.there"> · {{ t('partner.there') }}</template></span></p></div></form>
    <template #footer><button form="many" class="btn main" :disabled="busy || !fresh.length">{{ [t('add'), fresh.length || ''].join(' ') }}</button></template></Modal></div>
</template>
<style scoped>
.quick { display: flex; gap: 8px; padding: 10px 0; } .names { gap: 6px 12px; margin-top: 8px; } .quick .input { flex: 1; min-width: 0; }
</style>
