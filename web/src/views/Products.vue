<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import DateInput from '../components/DateInput.vue'
import { get } from '../api'
import ContextMenu, { type Action } from '../components/ContextMenu.vue'
import ProductForm from '../components/ProductForm.vue'
import Mark from '../components/Mark.vue'
import Icon from '../components/Icon.vue'
import { money, TYPES } from '../goods'
import { t } from '../i18n'
import { may, useLoad } from '../store'
const route = useRoute(), router = useRouter()
const qs = () => new URLSearchParams(Object.entries(route.query).filter(([, v]) => v) as [string, string][])
const { data, error, load } = useLoad(() => get(`/api/products?${qs()}`))
watch(() => route.query, () => route.path === '/products' && load())
const val = (k: string) => String(route.query[k] ?? '')
const set = (x: Record<string, string>) => router.replace({ query: { ...route.query, page: undefined, ...Object.fromEntries(Object.entries(x).map(([k, v]) => [k, v || undefined])) } })
const pick = (e: Event) => (e.target as HTMLInputElement).value
const setFrom = (v: string) => set({ from: v, to: v && val('to') >= v ? val('to') : v, free: v ? '1' : '' })
const pages = computed(() => Math.max(1, Math.ceil((data.value?.total ?? 0) / 24)))
const adding = ref(false)
const filtered = computed(() => ['q', 'type', 'state', 'from', 'low'].some(val))
const context = ref<{ key: number; x: number; y: number; name: string; groups: Action[][] } | null>(null)
let menuSeq = 0
function rightClick(p: any, e: MouseEvent) {
  const at = (e.target as Element).getBoundingClientRect(), [x, y] = e.clientX || e.clientY ? [e.clientX, e.clientY] : [at.left, at.bottom + 4]
  context.value = {
    key: ++menuSeq, x, y, name: p.name,
    groups: [
      [{ label: t('fit.open_one'), run: () => router.push(`/products/${p.id}`) }],
      [...(may('products.edit') ? [{ label: t('product.add'), run: () => (adding.value = true) }] : [])],
    ],
  }
}
</script>
<template>
  <div class="page">
    <div class="row between"><h1>{{ t('nav.products') }} <span v-if="data" class="muted num total">{{ data.total }}</span></h1><button v-if="may('products.edit')" class="btn main" @click="adding = true">{{ t('product.add') }}</button></div>
    <div class="row filters"><select :value="val('type')" :aria-label="t('f.product_type')" @change="set({ type: pick($event) })"><option value="">{{ t('f.product_type') }}</option><option v-for="x in TYPES" :key="x" :value="x">{{ t(`ptype.${x}`) }}</option></select>
      <select :value="val('state')" :aria-label="t('f.state')" @change="set({ state: pick($event) })"><option value="">{{ t('products.current') }}</option><option v-for="x in ['active', 'maintenance', 'sold', 'retired']" :key="x" :value="x">{{ t(`pstate.${x}`) }}</option></select>
      <span class="row span"><span class="small muted">{{ t('products.free_on') }}</span><DateInput :model-value="val('from')" :label="t('f.pickup_date')" @update:model-value="setFrom" /><DateInput v-if="val('from')" :model-value="val('to')" :min="val('from')" :label="t('f.return_date')" @update:model-value="set({ to: $event })" /></span>
      <label class="check"><input type="checkbox" :checked="!!val('low')" @change="set({ low: val('low') ? '' : '1' })" />{{ t('products.low') }}</label>
      <button v-if="filtered" class="btn bare" @click="router.replace({ query: {} })">{{ t('filter.clear') }}</button></div>
    <p v-if="error" class="note bad">{{ error }}</p>
    <ul v-if="data?.items.length" class="cards"><li v-for="p in data.items" :key="p.id" @contextmenu.prevent="rightClick(p, $event)"><RouterLink :to="`/products/${p.id}`" class="panel card">
      <img v-if="p.photo" :src="`/api/photos/${p.photo}`" alt="" loading="lazy" /><span v-else class="none"><Icon name="dress" /></span>
      <span class="info"><b><Mark :text="p.name" :q="val('q')" :span="p.span" /></b><span class="small muted"><template v-if="p.code"><Mark :text="p.code" :q="val('q')" /><template v-if="p.size || p.color"> · </template></template>{{ [p.size, p.color].filter(Boolean).join(' · ') || (p.code ? '' : t(`ptype.${p.type}`)) }}</span>
        <span class="small num">{{ [p.rentable && `${t('mode.rent')} ${money(p.rent_price)}`, p.sellable && `${t('mode.sale')} ${money(p.sale_price)}`].filter(Boolean).join(' · ') }}</span>
        <span class="tags"><span v-if="p.kind === 'single' && !p.qty" class="chip c-gray">{{ t('pstate.sold') }}</span><span v-else-if="p.state !== 'active'" class="chip" :class="p.state === 'maintenance' ? 'c-amber' : 'c-gray'">{{ t(`pstate.${p.state}`) }}</span>
          <span v-if="p.kind === 'stock'" class="chip" :class="p.qty <= p.low_stock ? 'c-red' : 'c-blue'">{{ t('order.stock_n', { n: p.qty }) }}</span></span></span></RouterLink></li></ul>
    <p v-else-if="data" class="panel empty">{{ t(filtered ? 'products.no_match' : 'products.none') }}</p>
    <div v-if="pages > 1" class="row pager"><button class="btn" :disabled="data!.page <= 1" @click="set({ page: String(data!.page - 1) })">{{ t('prev') }}</button><span class="num">{{ data!.page }} / {{ pages }}</span><button class="btn" :disabled="data!.page >= pages" @click="set({ page: String(data!.page + 1) })">{{ t('next') }}</button></div>
    <ProductForm v-if="adding" @close="adding = false" @saved="(id: number) => router.push(`/products/${id}`)" />
    <ContextMenu v-if="context" v-bind="context" @close="context = null" />
  </div>
</template>
<style scoped>
.total { font-weight: 400; font-size: 16px; } .filters select { width: auto; } .span { padding-left: 10px; } .span .date { width: 140px; } .filters .check { align-items: center; } .filters .check input { margin: 0; } .pager { justify-content: center; }
.cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); gap: 18px; }
.card { display: flex; flex-direction: column; color: inherit; } .card:hover { text-decoration: none; } .card :is(img, .none) { transition: box-shadow .25s, translate .25s; } .card b { transition: color .15s; }
@media (hover: hover) { .card:hover :is(img, .none) { box-shadow: var(--raise); translate: 0 -3px; } .card:hover b { color: var(--accent); } }
.card:active :is(img, .none) { translate: 0; box-shadow: none; }
.card img, .none { width: 100%; aspect-ratio: 4 / 5; object-fit: cover; border-radius: var(--r-photo); background: var(--sunken); } .none { display: grid; place-items: center; color: var(--muted); }
.info { display: grid; gap: 2px; padding: 10px 0 12px; overflow-wrap: anywhere; } .tags { display: flex; gap: 4px; flex-wrap: wrap; margin-top: 2px; }
@media (max-width: 760px) { .cards { grid-template-columns: 1fr 1fr; gap: 10px; } .span { width: 100%; flex-wrap: nowrap; } .span .date { min-width: 0; flex: 1; } .filters select { width: calc(50% - 11px); } }
</style>
