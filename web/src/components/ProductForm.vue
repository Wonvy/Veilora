<script setup lang="ts">
import { reactive, ref } from 'vue'
import { api, post } from '../api'
import { toCents, TYPES, yuan } from '../goods'
import { errorText, t } from '../i18n'
import { toast } from '../store'
import Modal from './Modal.vue'
const props = defineProps<{ product?: any }>()
const emit = defineEmits<{ close: []; saved: [id: number] }>()
const p = props.product
const price = (k: string) => (p ? yuan(p[k]) : ('' as number | ''))
const f = reactive({
  kind: p?.kind ?? 'single', type: p?.type ?? 'gown', code: p?.code ?? '', name: p?.name ?? '', size: p?.size ?? '', color: p?.color ?? '', rentable: p ? !!p.rentable : true, sellable: p ? !!p.sellable : false,
  rent_price: price('rent_price'), sale_price: price('sale_price'), deposit: price('deposit'), cost: price('cost'), qty: 1, low_stock: p?.low_stock ?? 0, state: p?.state ?? 'active', notes: p?.notes ?? '',
})
const setKind = (k: string) => { f.kind = k; if (k === 'stock') { f.type = 'veil'; f.rentable = false; f.sellable = true } else { f.type = 'gown'; f.rentable = true; f.sellable = false } }
const busy = ref(false), error = ref('')
async function save() {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    const body = { ...f, rent_price: toCents(f.rent_price), sale_price: toCents(f.sale_price), deposit: toCents(f.deposit), cost: toCents(f.cost), version: p?.version }
    const r = p ? await api('PATCH', `/api/products/${p.id}`, body) : await post('/api/products', body)
    toast(t('saved'))
    emit('saved', r.id)
  } catch (e) { error.value = errorText(e) } finally { busy.value = false }
}
</script>
<template>
  <Modal :title="t(p ? 'product.edit' : 'product.add')" @close="emit('close')">
    <form id="product" class="grid2" @submit.prevent="save">
      <div v-if="!p" class="wide kinds"><label v-for="k in ['single', 'stock']" :key="k" class="check"><input type="radio" name="kind" :checked="f.kind === k" @change="setKind(k)" /><span><b>{{ t(`kind.${k}`) }}</b><br /><span class="small muted">{{ t(`kind.${k}_note`) }}</span></span></label></div>
      <label class="field"><span>{{ t('f.code') }} <b v-if="f.kind === 'single'">*</b></span><input v-model="f.code" class="input" maxlength="30" :required="f.kind === 'single'" autocomplete="off" /></label>
      <label class="field"><span>{{ t('f.product_name') }} <b>*</b></span><input v-model="f.name" class="input" maxlength="60" required autocomplete="off" /></label>
      <label class="field"><span>{{ t('f.product_type') }}</span><select v-model="f.type"><option v-for="x in TYPES" :key="x" :value="x">{{ t(`ptype.${x}`) }}</option></select></label>
      <label class="field"><span>{{ t('f.state') }}</span><select v-model="f.state"><option v-for="x in ['active', 'maintenance', 'retired']" :key="x" :value="x">{{ t(`pstate.${x}`) }}</option></select></label>
      <label class="field"><span>{{ t('f.size') }}</span><input v-model="f.size" class="input" maxlength="20" placeholder="S / M / 165" /></label>
      <label class="field"><span>{{ t('f.color') }}</span><input v-model="f.color" class="input" maxlength="20" /></label>
      <div class="wide row uses"><label class="check"><input v-model="f.rentable" type="checkbox" />{{ t('product.rentable') }}</label><label class="check"><input v-model="f.sellable" type="checkbox" />{{ t('product.sellable') }}</label></div>
      <label v-if="f.rentable" class="field"><span>{{ t('f.rent_price') }}</span><input v-model="f.rent_price" class="input" type="number" min="0" step="0.01" inputmode="decimal" /></label>
      <label v-if="f.rentable" class="field"><span>{{ t('f.deposit') }}</span><input v-model="f.deposit" class="input" type="number" min="0" step="0.01" inputmode="decimal" /></label>
      <label v-if="f.sellable" class="field"><span>{{ t('f.sale_price') }}</span><input v-model="f.sale_price" class="input" type="number" min="0" step="0.01" inputmode="decimal" /></label>
      <label class="field"><span>{{ t('f.cost') }}</span><input v-model="f.cost" class="input" type="number" min="0" step="0.01" inputmode="decimal" /></label>
      <template v-if="f.kind === 'stock'"><label v-if="!p" class="field"><span>{{ t('f.qty') }}</span><input v-model.number="f.qty" class="input" type="number" min="0" step="1" required /></label>
        <label class="field"><span>{{ t('f.low_stock') }}</span><input v-model.number="f.low_stock" class="input" type="number" min="0" step="1" required /></label></template>
      <label class="field wide"><span>{{ t('f.notes') }}</span><textarea v-model="f.notes" maxlength="2000" /></label>
    </form>
    <template #footer><p v-if="error" class="grow small bad" role="alert">{{ error }}</p><button form="product" class="btn main" :disabled="busy">{{ t('save') }}</button></template>
  </Modal>
</template>
<style scoped>.kinds { display: grid; gap: 10px; } .uses { gap: 22px; }</style>
