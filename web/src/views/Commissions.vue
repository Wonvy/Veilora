<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import DateInput from '../components/DateInput.vue'
import { api, get, post } from '../api'
import CopyImage from '../components/CopyImage.vue'
import Icon from '../components/Icon.vue'
import Modal from '../components/Modal.vue'
import { money, toCents, yuan } from '../goods'
import { date, t } from '../i18n'
import { slip } from '../slip'
import { ask, useAction, useLoad } from '../store'
const show = ref('due'), month = ref('')
const query = computed(() => new URLSearchParams({ show: show.value, month: month.value }))
const { data, error, load } = useLoad(() => get<any[]>(`/api/commissions?${query.value}`))
watch(query, load)
const { busy, run } = useAction()
const empty = (r: any) => r.amount === null
const open = (r: any) => !r.paid_at && !r.revoked_at && !r.skipped_at
/** One block per person, in the order the server sends them. */
const people = computed(() => {
  const m = new Map<number, any>()
  for (const r of data.value ?? []) {
    if (!m.has(r.staff_id)) m.set(r.staff_id, { id: r.staff_id, name: r.staff_name, shop: r.partner_name, rows: [] })
    m.get(r.staff_id).rows.push(r)
  }
  return [...m.values()].map((p) => {
    const counted = show.value === 'all' ? p.rows.filter((r: any) => !r.revoked_at && !r.skipped_at) : p.rows
    const n = (kind: string) => counted.filter((r: any) => r.kind === kind).length
    return { ...p, slip: slip(p.rows, show.value, month.value), leads: n('lead'), deals: n('deal'), total: sum(counted), blank: p.rows.filter((r: any) => open(r) && empty(r)).length, ready: p.rows.some((r: any) => open(r) && !empty(r)) }
  })
})
const sum = (rows: any[]) => rows.reduce((n, r) => n + (r.amount ?? 0), 0)
const total = computed(() => people.value.reduce((n, p) => n + p.total, 0))
async function pay(p: any) {
  const rows = p.rows.filter((r: any) => open(r) && !empty(r)), amount = sum(rows)
  if (await ask(t('commission.pay_ask', { name: `${p.shop} · ${p.name}`, amount: money(amount) }), t('commission.pay'))) { await run(() => post('/api/commissions/pay', { ids: rows.map((r: any) => r.id), total: amount }), t('saved')); load() }
}
const e = reactive({ row: null as any, amount: 0 as number | '' })
const edit = (r: any) => Object.assign(e, { row: r, amount: empty(r) ? '' : yuan(r.amount) })
async function change(r: any, body: any) { if (await run(() => api('PATCH', `/api/commissions/${r.id}`, body), t('saved'))) { e.row = null; load() } }
const state = (r: any) => (r.revoked_at ? (r.paid_at ? 'reward.show_reclaim' : 'reward.revoked') : r.paid_at ? 'commission.show_paid' : r.skipped_at ? 'commission.skipped' : 'commission.show_due')
</script>
<template>
  <div class="page"><div class="row between"><h1>{{ t('nav.commissions') }}</h1><div class="row"><RouterLink class="btn" to="/shops">{{ t('nav.shops') }}</RouterLink><RouterLink class="btn" to="/settings/partners">{{ t('set.partners') }}</RouterLink><a class="btn" :href="`/api/commissions/export?${query}`" download>{{ t('commission.export') }}</a></div></div>
    <div class="row between"><div class="row"><button v-for="x in ['due', 'paid', 'reclaim', 'all']" :key="x" class="btn tab" :class="{ on: show === x }" @click="show = x">{{ t(x === 'reclaim' || x === 'all' ? `reward.show_${x}` : `commission.show_${x}`) }}</button></div>
      <div class="row small muted">{{ t('commission.month') }}<DateInput v-model="month" class="month" month :label="t('commission.month')" /></div></div>
    <p v-if="error" class="note bad">{{ error }}</p><p v-if="show === 'reclaim'" class="muted small">{{ t('commission.reclaim_note') }}</p>
    <p v-if="people.length" class="total">{{ t('commission.total') }} <b class="num">{{ money(total) }}</b></p>
    <section v-for="p in people" :key="p.id" class="panel"><header><div><h2>{{ p.name }} <span class="muted small">{{ p.shop }}</span></h2><p class="small muted">{{ t('commission.counts', { leads: p.leads, deals: p.deals }) }}<b v-if="p.blank" class="bad"> · {{ t('commission.blank_n', { n: p.blank }) }}</b></p></div>
      <div class="row"><b class="num">{{ money(p.total) }}</b><template v-if="p.slip.rows.length"><CopyImage :slip="p.slip" /><RouterLink class="btn" :to="{ path: '/slip', query: { staff: p.id, show, month: month || undefined } }"><Icon name="print" />{{ t('print.do') }}</RouterLink></template><button v-if="show === 'due'" class="btn main" :disabled="busy || !p.ready" @click="pay(p)">{{ t('commission.pay') }}</button></div></header>
      <ul class="list"><li v-for="r in p.rows" :key="r.id" class="item"><span class="grow"><RouterLink :to="`/customers/${r.customer_id}`"><b>{{ r.customer_name }}</b></RouterLink> <span class="chip" :class="r.kind === 'deal' ? 'c-green' : 'c-blue'">{{ t(`commission.${r.kind}`) }}</span><br /><span class="small muted">{{ date(r.day) }}<template v-if="r.goods"> · {{ r.goods }}</template><template v-if="show === 'all'"> · {{ t(state(r)) }}</template></span></span>
        <span v-if="!empty(r)" class="num" :class="{ muted: r.revoked_at || r.skipped_at }">{{ money(r.amount) }}</span>
        <template v-if="open(r)"><button class="btn" :class="{ bare: !empty(r) }" @click="edit(r)">{{ empty(r) ? t('commission.fill') : t('commission.edit') }}</button><button class="btn bare" :disabled="busy" @click="change(r, { skipped: true })">{{ t('commission.skip') }}</button></template>
        <button v-else-if="r.skipped_at && !r.paid_at && !r.revoked_at" class="btn bare" :disabled="busy" @click="change(r, { skipped: false })">{{ t('restore') }}</button></li></ul></section>
    <div v-if="data && !data.length" class="panel empty stack none"><p>{{ t('commission.none') }}</p><p class="small">{{ t('commission.where') }}</p>
      <div v-if="show !== 'all' || month" class="row"><button class="btn" @click="show = 'all'; month = ''">{{ t('commission.see_all') }}</button></div></div>
    <Modal v-if="e.row" slim :title="empty(e.row) ? t('commission.fill') : t('commission.edit')" @close="e.row = null">
      <form id="commission" class="stack" @submit.prevent="change(e.row, { amount: toCents(e.amount) })"><p>{{ e.row.customer_name }} · {{ t(`commission.${e.row.kind}`) }}<template v-if="e.row.goods"><br /><span class="small muted">{{ e.row.goods }}</span></template></p><label class="field"><span>{{ t('f.amount') }}</span><input v-model="e.amount" class="input" type="number" min="0" step="0.01" required /></label></form>
      <template #footer><button form="commission" class="btn main" :disabled="busy">{{ t('save') }}</button></template></Modal></div>
</template>
<style scoped>
.none { justify-items: start; text-align: left; padding-inline: 0; } .month { width: 170px; } .total b { font-size: 20px; margin-left: 6px; }
@media (max-width: 760px) { .panel > header { flex-wrap: wrap; } .panel > header > * { flex-basis: 100%; } }
@media (max-width: 520px) { .item { flex-wrap: wrap; justify-content: flex-end; } .item > .grow { flex-basis: 100%; } }
</style>
