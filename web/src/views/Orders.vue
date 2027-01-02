<script setup lang="ts">
import { computed, inject, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { get } from '../api'
import ContextMenu, { type Action } from '../components/ContextMenu.vue'
import Mark from '../components/Mark.vue'
import { money } from '../goods'
import { date, periodLabel, t } from '../i18n'
import { may, useLoad } from '../store'
const route = useRoute(), router = useRouter()
const newOrder = inject<(p?: any) => void>('order')!
const qs = () => new URLSearchParams(Object.entries(route.query).filter(([, v]) => v) as [string, string][])
const { data, error, load } = useLoad(() => get(`/api/orders?${qs()}`))
watch(() => route.query, () => route.path === '/orders' && load())
const val = (k: string) => String(route.query[k] ?? '')
const set = (x: Record<string, string>) => router.replace({ query: { ...route.query, page: undefined, ...Object.fromEntries(Object.entries(x).map(([k, v]) => [k, v || undefined])) } })
const TABS = [['', ''], ['', 'live'], ['booked', ''], ['out', ''], ['', 'late'], ['settle', ''], ['', 'unpaid'], ['', 'held'], ['done', ''], ['cancelled', '']]
const tabName = ([s, x]: string[]) => (s ? t(`ostate.${s}`) : x ? t(`orders.${x}`) : t('orders.all'))
const period = computed(() => periodLabel(val('month')))
const pages = computed(() => Math.max(1, Math.ceil((data.value?.total ?? 0) / 30)))
const late = (o: any) => o.status === 'out' && o.return_date < data.value!.today
const context = ref<{ key: number; x: number; y: number; name: string; groups: Action[][] } | null>(null)
let menuSeq = 0
function rightClick(o: any, e: MouseEvent) {
  const at = (e.target as Element).getBoundingClientRect(), [x, y] = e.clientX || e.clientY ? [e.clientX, e.clientY] : [at.left, at.bottom + 4]
  context.value = {
    key: ++menuSeq, x, y, name: o.no,
    groups: [
      [{ label: t('fit.open_one'), run: () => router.push(`/orders/${o.id}`) }],
      [...(may('orders.edit') ? [{ label: t('order.add'), run: () => newOrder() }] : [])],
    ],
  }
}
</script>
<template>
  <div class="page">
    <div class="row between"><h1>{{ t('nav.orders') }} <span v-if="data" class="muted num total">{{ data.total }}</span></h1><div class="row"><RouterLink v-if="may('rewards')" class="btn" to="/rewards">{{ t('nav.rewards') }}</RouterLink><button v-if="may('orders.edit')" class="btn main" @click="newOrder()">{{ t('order.add') }}</button></div></div>
    <div class="row between bar"><div class="tabs"><button v-for="x in TABS" :key="x.join()" class="btn tab" :class="{ on: val('status') === x[0] && val('show') === x[1] }" @click="set({ status: x[0], show: x[1] })">{{ tabName(x) }}</button></div>
      <select :value="val('sort')" class="sort" :aria-label="t('sort')" @change="set({ sort: ($event.target as HTMLSelectElement).value })"><option value="">{{ t('sort.newest') }}</option><option value="pickup">{{ t('sort.pickup') }}</option><option value="return">{{ t('sort.return') }}</option></select></div>
    <p v-if="period" class="row"><span>{{ t('orders.made_in', { period }) }}</span><button class="btn bare" @click="set({ month: '' })">{{ t('filter.clear') }}</button></p>
    <p v-if="error" class="note bad">{{ error }}</p>
    <ul v-if="data?.items.length" class="panel list"><li v-for="o in data.items" :key="o.id" @contextmenu.prevent="rightClick(o, $event)"><RouterLink class="item order" :to="`/orders/${o.id}`">
      <span class="grow"><b><Mark :text="o.customer_name" :q="val('q')" :span="o.span" /></b> <span class="small muted num"><Mark :text="o.no" :q="val('q')" /><template v-if="o.phone"> · <Mark :text="o.phone" :q="val('q')" /></template></span><br /><span class="small muted"><Mark :text="o.goods" :q="val('q')" /></span></span>
      <span v-if="o.pickup_date" class="small num when">{{ date(o.pickup_date) }} → <span :class="{ bad: late(o) }">{{ date(o.return_date) }}</span></span>
      <span class="sum"><span class="chip" :class="`o-${o.status}`">{{ t(`ostate.${o.status}`) }}</span><span class="small num" :class="o.paid === o.due ? 'muted' : 'bad'">{{ o.paid < o.due ? t('orders.owes', { amount: money(o.due - o.paid) }) : o.paid > o.due ? t('orders.to_refund', { amount: money(o.paid - o.due) }) : money(o.due) }}</span></span></RouterLink></li></ul>
    <p v-else-if="data" class="panel empty">{{ t(val('q') || val('status') || val('show') || val('month') ? 'orders.no_match' : 'orders.none') }}</p>
    <div v-if="pages > 1" class="row pager"><button class="btn" :disabled="data!.page <= 1" @click="set({ page: String(data!.page - 1) })">{{ t('prev') }}</button><span class="num">{{ data!.page }} / {{ pages }}</span><button class="btn" :disabled="data!.page >= pages" @click="set({ page: String(data!.page + 1) })">{{ t('next') }}</button></div>
    <ContextMenu v-if="context" v-bind="context" @close="context = null" />
  </div>
</template>
<style scoped>
.total { font-weight: 400; font-size: 16px; }
.bar { flex-wrap: nowrap; } .tabs { display: flex; overflow-x: auto; scrollbar-width: none; min-width: 0; } .tabs .btn { flex: none; } .sort { flex: none; }
.sum { display: grid; justify-items: end; gap: 2px; min-width: 104px; } .when { white-space: nowrap; } .pager { justify-content: center; }
@media (max-width: 760px) { .bar { flex-wrap: wrap; } .order { flex-wrap: wrap; } .order .grow { flex: 1 1 55%; } .when { order: 3; width: 100%; } }
</style>
