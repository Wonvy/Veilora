<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { api, get, post } from '../api'
import { money, shift, toCents, yuan } from '../goods'
import { date, errorText, t } from '../i18n'
import { toast } from '../store'
import Icon from './Icon.vue'
import Mark from './Mark.vue'
import DateInput from './DateInput.vue'
import Modal from './Modal.vue'
import Picker from './Picker.vue'
import Thumb from './Thumb.vue'

interface Line { product: any; mode: 'rent' | 'sale'; qty: number; price: number | '' }
const props = defineProps<{ order?: any; preset?: { customer?: any; product?: any } }>()
const emit = defineEmits<{ close: []; saved: [id: number] }>()
const o = props.order, c0 = props.preset?.customer
const customer = ref<any>(o ? { id: o.customer_id, name: o.customer_name } : (c0 ?? null))
const wedding = c0?.wedding_date ?? ''
const f = reactive({
  event_date: o?.event_date ?? wedding, pickup_date: o?.pickup_date ?? (wedding ? shift(wedding, -1) : ''), return_date: o?.return_date ?? (wedding ? shift(wedding, 1) : ''),
  deposit: (o ? yuan(o.deposit) : '') as number | '', discount: (o?.discount ? yuan(o.discount) : '') as number | '', notes: o?.notes ?? '',
})
const lines = ref<Line[]>((o?.items ?? []).map((i: any) => ({ product: { id: i.product_id, name: i.name, code: i.code, size: i.size, kind: i.kind, photo: i.photo, rentable: 1, sellable: 1, deposit: 0 }, mode: i.mode, qty: i.qty, price: yuan(i.price) })))
const depositTouched = ref(!!o)
watch(customer, (c) => { if (c?.wedding_date && !f.event_date) setEvent(c.wedding_date) })
function setEvent(d: string) { f.event_date = d; if (d && !o) { f.pickup_date = shift(d, -1); f.return_date = shift(d, 1) } }
const add = (p: any) => {
  const mode = p.rentable ? 'rent' : 'sale'
  lines.value.push({ product: p, mode, qty: 1, price: yuan(mode === 'rent' ? p.rent_price : p.sale_price) })
  q.value = ''
  open.value = false
}
const switchMode = (l: Line) => { if (l.product.rent_price !== undefined) l.price = yuan(l.mode === 'rent' ? l.product.rent_price : l.product.sale_price) }
watch(lines, () => { if (!depositTouched.value) f.deposit = yuan(lines.value.reduce((n, l) => n + (l.mode === 'rent' ? l.product.deposit * l.qty : 0), 0)) }, { deep: true })
if (props.preset?.product) add(props.preset.product)
const renting = computed(() => lines.value.some((l) => l.mode === 'rent'))
const total = computed(() => Math.max(0, lines.value.reduce((n, l) => n + toCents(l.price) * (l.qty || 0), 0) - toCents(f.discount)))

const q = ref(''), open = ref(false), hits = ref<any[]>([]), searchError = ref('')
const dated = computed(() => !!f.pickup_date && !!f.return_date && f.pickup_date <= f.return_date)
let timer = 0, n = 0
watch([q, open, () => f.pickup_date, () => f.return_date], () => {
  clearTimeout(timer)
  if (!open.value) return
  const mine = ++n
  timer = window.setTimeout(async () => {
    const p = new URLSearchParams({ q: q.value, ...(dated.value && { from: f.pickup_date, to: f.return_date }), ...(o && { except: String(o.id) }) })
    try {
      const r = await get(`/api/products?${p}`)
      if (mine === n) { hits.value = r.items.filter((x: any) => x.kind === 'stock' || !lines.value.some((l) => l.product.id === x.id)); searchError.value = '' }
    } catch (e) { if (mine === n) searchError.value = errorText(e) }
  }, 150)
})
const taken = (p: any) => p.free === 0 && !p.sellable
const busy = ref(false), error = ref('')
async function save() {
  if (busy.value) return
  error.value = ''
  if (!customer.value) { error.value = t('err.required_field', { field: t('f.customer') }); return }
  busy.value = true
  try {
    const body = { ...f, customer_id: customer.value.id, deposit: toCents(f.deposit), discount: toCents(f.discount), version: o?.version, items: lines.value.map((l) => ({ product_id: l.product.id, mode: l.mode, qty: l.qty, price: toCents(l.price) })) }
    const r = o ? (await api('PATCH', `/api/orders/${o.id}`, body), { id: o.id }) : await post('/api/orders', body)
    toast(t('saved'))
    emit('saved', r.id)
  } catch (e) { error.value = errorText(e) } finally { busy.value = false }
}
</script>
<template>
  <Modal :title="t(o ? 'order.edit' : 'order.add')" @close="emit('close')">
    <form id="order" class="stack" @submit.prevent="save">
      <div class="field"><span>{{ t('f.customer') }} <b>*</b></span><p v-if="o"><b>{{ customer.name }}</b></p><Picker v-else v-model="customer" mine /></div>
      <div class="dates"><div class="field"><span>{{ t('f.event_date') }}</span><DateInput :model-value="f.event_date" :label="t('f.event_date')" @update:model-value="setEvent" /></div>
        <div class="field"><span>{{ t('f.pickup_date') }} <b v-if="renting">*</b></span><DateInput v-model="f.pickup_date" :label="t('f.pickup_date')" :required="renting" /></div>
        <div class="field"><span>{{ t('f.return_date') }} <b v-if="renting">*</b></span><DateInput v-model="f.return_date" :label="t('f.return_date')" :min="f.pickup_date" :required="renting" /></div></div>
      <div class="field"><span>{{ t('order.goods') }} <b>*</b></span>
        <ul class="lines"><li v-for="(l, i) in lines" :key="i"><Thumb :id="l.product.photo" /><div class="grow stack mini">
          <div class="row between"><b class="grow">{{ l.product.name }} <span class="muted small">{{ [l.product.code, l.product.size].filter(Boolean).join(' · ') }}</span></b><button type="button" class="btn bare" :aria-label="t('remove')" @click="lines.splice(i, 1)"><Icon name="close" /></button></div>
          <div class="row edit"><select v-model="l.mode" :aria-label="t('order.mode')" :disabled="!(l.product.rentable && l.product.sellable)" @change="switchMode(l)"><option value="rent">{{ t('mode.rent') }}</option><option value="sale">{{ t('mode.sale') }}</option></select>
            <input v-if="l.product.kind === 'stock'" v-model.number="l.qty" class="input qty" type="number" min="1" step="1" required :aria-label="t('f.qty')" />
            <input v-model="l.price" class="input" type="number" min="0" step="0.01" inputmode="decimal" required :aria-label="t('f.price')" /></div></div></li></ul>
        <div class="find"><input v-model="q" class="input" type="search" :placeholder="t('order.find')" autocomplete="off" @focus="open = true" @keydown.enter.prevent="hits[0] && !taken(hits[0]) && add(hits[0])" />
          <p v-if="open && !dated" class="small muted hint">{{ t('order.dates_first') }}</p><p v-if="searchError" class="small bad">{{ searchError }}</p>
          <ul v-if="open" class="hits"><li v-for="p in hits" :key="p.id"><button type="button" class="item" :disabled="taken(p)" @click="add(p)"><Thumb :id="p.photo" /><span class="grow"><b><Mark :text="p.name" :q="q" :span="p.span" /></b> <span class="muted small"><Mark :text="p.code" :q="q" /> {{ [p.size, p.color].filter(Boolean).join(' · ') }}</span><br />
            <span class="small muted">{{ [p.rentable && `${t('mode.rent')} ${money(p.rent_price)}`, p.sellable && `${t('mode.sale')} ${money(p.sale_price)}`].filter(Boolean).join(' · ') }}</span></span>
            <span v-if="p.free !== undefined && p.rentable" class="small" :class="p.free ? 'good' : 'bad'">{{ p.free ? (p.kind === 'stock' ? t('order.free_n', { n: p.free }) : t('order.free')) : t('order.taken') }}</span><span v-else-if="p.kind === 'stock'" class="small muted">{{ t('order.stock_n', { n: p.qty }) }}</span></button></li>
            <li v-if="!hits.length" class="empty">{{ t('products.no_match') }}</li></ul></div></div>
      <div class="grid2"><label class="field"><span>{{ t('f.discount') }}</span><input v-model="f.discount" class="input" type="number" min="0" step="0.01" inputmode="decimal" /></label>
        <label v-if="renting" class="field"><span>{{ t('f.deposit') }}</span><input v-model="f.deposit" class="input" type="number" min="0" step="0.01" inputmode="decimal" @input="depositTouched = true" /></label></div>
      <label class="field"><span>{{ t('f.notes') }}</span><textarea v-model="f.notes" maxlength="2000" /></label>
    </form>
    <template #footer><p class="grow"><span v-if="error" class="small bad" role="alert">{{ error }}</span><span v-else>{{ t('money.due') }} <b class="num">{{ money(total) }}</b></span></p><button form="order" class="btn main" :disabled="busy || !lines.length">{{ t('save') }}</button></template>
  </Modal>
</template>
<style scoped>
.dates { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
.lines li { display: flex; gap: 12px; padding: 10px 0; }
.mini { gap: 6px; } .edit { flex-wrap: nowrap; } .edit select { width: 96px; flex: none; } .qty { width: 76px; flex: none; }
.find { margin-top: 10px; } .hint { margin-top: 6px; }
.hits { box-shadow: 0 6px 24px #0002; border-radius: var(--r); margin-top: 6px; max-height: 290px; overflow: auto; } .hits .item { padding: 8px 12px; }
@media (max-width: 520px) { .dates { grid-template-columns: 1fr 1fr; } .dates > :first-child { grid-column: 1 / -1; } }
</style>
