<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import DateInput from '../components/DateInput.vue'
import Icon from '../components/Icon.vue'
import { get } from '../api'
import { money } from '../goods'
import { t } from '../i18n'
import { useLoad } from '../store'
const now = new Date(), year = String(now.getFullYear()), thisMonth = `${year}-${String(now.getMonth() + 1).padStart(2, '0')}`
const period = ref(thisMonth)
const { data, error, load } = useLoad(() => get<any[]>(`/api/partners/report?month=${encodeURIComponent(period.value)}`))
watch(period, load)
const open = ref<number[]>([])
const toggle = (id: number) => (open.value = open.value.includes(id) ? open.value.filter((x) => x !== id) : [...open.value, id])
const rate = (r: any) => (r.n ? `${Math.round((r.won / r.n) * 100)}%` : '—')
const people = (query: Record<string, string>) => ({ path: '/customers', query: { ...(period.value && { month: period.value }), ...query } })
const total = computed(() => {
  const all = data.value ?? []
  return Object.fromEntries(['n', 'won', 'amount', 'due', 'blank', 'paid'].map((k) => [k, all.reduce((n, r) => n + r[k], 0)])) as Record<string, number>
})
/** Shops, each followed by its people while open. */
const rows = computed(() => (data.value ?? []).flatMap((s) => [
  { ...s, key: `s${s.id}`, shop: s.id, query: { partner: String(s.id) } },
  ...(open.value.includes(s.id) ? s.staff.map((x: any) => ({ ...x, key: `p${s.id}-${x.id}`, shop: 0, name: x.name ?? t('shops.no_staff'), query: { partner: String(s.id), partner_staff: String(x.id ?? 'none') } })) : []),
]))
</script>
<template>
  <div class="page"><div class="row between"><h1>{{ t('nav.shops') }}</h1><div class="row"><RouterLink class="btn" to="/settings/partners">{{ t('set.partners') }}</RouterLink><RouterLink class="btn main" to="/commissions"><Icon name="print" />{{ t('shops.slips') }}</RouterLink></div></div>
    <div class="row between"><div class="row"><button v-for="[k, v] in [['shops.month', thisMonth], ['shops.year', year], ['shops.all', '']]" :key="k" class="btn tab" :class="{ on: period === v }" :aria-pressed="period === v" @click="period = v">{{ t(k) }}</button></div>
      <div class="row small muted">{{ t('commission.month') }}<DateInput :model-value="period.length === 7 ? period : ''" class="month" month :label="t('commission.month')" @update:model-value="period = $event" /></div></div>
    <p v-if="error" class="note bad">{{ error }}</p><p class="small muted">{{ t('shops.note') }}</p>
    <section v-if="data?.length" class="panel"><div class="scroll"><table>
      <thead><tr><th>{{ t('f.partner_shop') }}</th><th class="r">{{ t('shops.clients') }}</th><th class="r">{{ t('stage.won') }}</th><th class="r">{{ t('shops.rate') }}</th><th class="r">{{ t('board.amount') }}</th><th class="r">{{ t('shops.due') }}</th><th class="r">{{ t('shops.paid') }}</th></tr></thead>
      <tbody><tr v-for="r in rows" :key="r.key" :class="{ person: !r.shop }">
        <td class="who"><button v-if="r.shop && r.n" class="btn bare name" :aria-expanded="open.includes(r.shop)" @click="toggle(r.shop)"><i :class="{ down: open.includes(r.shop) }" />{{ r.name }}</button><span v-else :class="{ name: r.shop }">{{ r.name }}</span></td>
        <td class="r num" :data-label="t('shops.clients')"><RouterLink v-if="r.n" :to="people(r.query)">{{ r.n }}</RouterLink><template v-else>0</template></td>
        <td class="r num" :data-label="t('stage.won')"><RouterLink v-if="r.won" :to="people({ ...r.query, stage: 'won' })">{{ r.won }}</RouterLink><template v-else>0</template></td>
        <td class="r num" :data-label="t('shops.rate')">{{ rate(r) }}</td><td class="r num" :data-label="t('board.amount')">{{ money(r.amount) }}</td>
        <td class="r num" :data-label="t('shops.due')">{{ money(r.due) }}<div v-if="r.blank" class="small bad">{{ t('commission.blank_n', { n: r.blank }) }}</div></td><td class="r num" :data-label="t('shops.paid')">{{ money(r.paid) }}</td></tr></tbody>
      <tfoot v-if="data.length > 1"><tr><td class="who">{{ t('commission.total') }}</td><td class="r num" :data-label="t('shops.clients')">{{ total.n }}</td><td class="r num" :data-label="t('stage.won')">{{ total.won }}</td><td class="r num" :data-label="t('shops.rate')">{{ rate(total) }}</td><td class="r num" :data-label="t('board.amount')">{{ money(total.amount) }}</td><td class="r num" :data-label="t('shops.due')">{{ money(total.due) }}</td><td class="r num" :data-label="t('shops.paid')">{{ money(total.paid) }}</td></tr></tfoot>
    </table></div></section>
    <p v-else-if="data" class="panel empty">{{ t('partner.none') }}</p></div>
</template>
<style scoped>
.month { width: 170px; } .r { text-align: right; white-space: nowrap; }
.name { font-weight: 600; color: var(--ink); } .btn.name { margin-left: -12px; } .person .who { padding-left: 34px; }
.name i { display: inline-block; width: 7px; height: 7px; margin-right: 9px; border: solid currentColor; border-width: 0 1.5px 1.5px 0; rotate: -45deg; transition: rotate .15s; } .name i.down { rotate: 45deg; }
tfoot td { font-weight: 600; border-bottom: 0; }
@media (max-width: 760px) {
  .scroll { overflow: visible; } table, tbody, tfoot { display: block; } thead { display: none; }
  tr { display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 8px 12px; padding: 12px 14px; border-bottom: 1px solid var(--line); }
  td, .person .who { padding: 0; border: 0; } .who { grid-column: 1 / -1; } .person { padding-left: 34px; }
  .r { text-align: left; } .r::before { content: attr(data-label); display: block; font-size: 12px; font-weight: 400; color: var(--muted); }
}
</style>
