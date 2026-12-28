<script setup lang="ts">
import { computed, reactive, ref } from 'vue'
import { useRoute } from 'vue-router'
import { api, ApiError, get, post } from '../api'
import DateInput from '../components/DateInput.vue'
import Modal from '../components/Modal.vue'
import OrderForm from '../components/OrderForm.vue'
import Thumb from '../components/Thumb.vue'
import { daysBetween, METHODS, money, toCents, yuan } from '../goods'
import { date, dateTime, errorText, t } from '../i18n'
import { ask, may, toast, useAction, useLoad } from '../store'

const url = `/api/orders/${useRoute().params.id}`
const { data: o, error, load } = useLoad(() => get(url))
const { busy, run } = useAction()
const modal = ref<'' | 'edit' | 'money' | 'return' | 'extend' | 'cancel'>('')
const done = () => { modal.value = ''; load() }
const act = async (path: string, body: unknown = {}) => { if (await run(() => post(`${url}/${path}`, body), t('saved'))) done() }

const balance = computed(() => o.value.due - o.value.paid)
const live = computed(() => o.value.status !== 'cancelled')
const all = (s: string) => o.value.items.every((i: any) => i.status === s)
const some = (s: string) => o.value.items.some((i: any) => i.status === s)
const lateDays = computed(() => (some('out') ? Math.max(0, daysBetween(o.value.return_date, o.value.today)) : 0))
const log = computed(() => [...o.value.payments.map((p: any) => ({ ...p, table: 'payments', label: t(`pay.${p.type}`), out: ['refund', 'deposit_out'].includes(p.type) })), ...o.value.charges.map((c: any) => ({ ...c, table: 'charges', label: t(`charge.${c.type}`), charge: true }))].sort((a, b) => (a.created_at < b.created_at ? 1 : -1)))

const m = reactive({ type: 'pay', amount: '' as number | '', method: 'wechat', note: '' })
const suggest = (type: string) => yuan(Math.max(0, { pay: balance.value, refund: -balance.value, deposit_in: o.value.deposit - o.value.held, deposit_out: o.value.held - Math.max(0, balance.value), deposit_keep: Math.min(o.value.held, balance.value) }[type] ?? 0)) || ''
const openMoney = (type: string) => { Object.assign(m, { type, amount: suggest(type), note: '' }); modal.value = 'money' }
const isCharge = computed(() => m.type.startsWith('charge.'))
const saveMoney = () => act(isCharge.value ? 'charges' : 'payments', { ...m, type: m.type.replace('charge.', ''), amount: toCents(m.amount) })

async function handover() {
  if (busy.value) return
  try {
    await post(`${url}/handover`, {})
    toast(t('saved'))
  } catch (e) {
    if (!(e instanceof ApiError) || e.code !== 'unpaid') return toast(errorText(e), true)
    const { balance: b, deposit: d } = e.details
    const what = [b && t('order.unpaid_balance', { amount: money(b) }), d && t('order.unpaid_deposit', { amount: money(d) })].filter(Boolean).join(t('order.and'))
    if (!(await ask(t('order.unpaid_ask', { what }), t('order.handover_anyway')))) return
    return act('handover', { force: true })
  }
  load()
}
const back = reactive({ items: [] as any[], late: '' as number | '', damage: '' as number | '' })
function openReturn() {
  Object.assign(back, { items: o.value.items.filter((i: any) => i.status === 'out').map((i: any) => ({ id: i.id, name: i.name, kind: i.kind, take: true, condition: 'good', note: '', maintenance: false })), late: yuan(lateDays.value * o.value.late_fee) || '', damage: '' })
  modal.value = 'return'
}
const saveReturn = () => act('return', { items: back.items.filter((i) => i.take), late: toCents(back.late), damage: toCents(back.damage) })
const until = ref(''), penalty = ref<number | ''>('')
async function voidEntry(x: any) { if (await ask(t('money.void_ask', { what: `${x.label} ${money(x.amount)}` }), t('money.void'), true) && (await run(() => post(`/api/${x.table}/${x.id}/void`)))) load() }
async function refundItem(i: any) { if (await ask(t('order.sale_return_ask', { name: i.name }), t('order.sale_return'), true) && (await run(() => post(`${url}/items/${i.id}/refund`)))) load() }
</script>
<template>
  <div class="page">
    <p v-if="error" class="note bad">{{ error }}</p>
    <template v-if="o">
      <div class="row between"><div><h1><RouterLink :to="`/customers/${o.customer_id}`">{{ o.customer_name }}</RouterLink> <span class="chip" :class="`o-${o.status}`">{{ t(`ostate.${o.status}`) }}</span></h1><p class="muted small num">{{ o.no }} · {{ dateTime(o.created_at) }}</p></div>
        <div v-if="live && may('orders.edit')" class="row"><button v-if="some('booked')" class="btn main" :disabled="busy" @click="handover">{{ t(o.items.some((i: any) => i.mode === 'rent') ? 'order.handover' : 'order.deliver') }}</button><button v-if="some('out')" class="btn main" @click="openReturn">{{ t('order.return') }}</button>
          <button v-if="o.items.some((i: any) => i.mode === 'rent' && ['booked', 'out'].includes(i.status)) && !all('booked')" class="btn" @click="until = o.return_date; modal = 'extend'">{{ t('order.extend') }}</button>
          <button v-if="all('booked')" class="btn" @click="modal = 'edit'">{{ t('edit') }}</button><button v-if="all('booked')" class="btn danger" @click="penalty = ''; modal = 'cancel'">{{ t('order.cancel') }}</button></div></div>
      <p v-if="lateDays" class="note bad">{{ t('order.late', { n: lateDays }) }}</p>
      <div class="split">
        <div class="stack">
          <section class="panel"><header><h2>{{ t('order.goods') }}</h2></header><ul class="list"><li v-for="i in o.items" :key="i.id" class="item"><Thumb :id="i.photo" /><span class="grow"><RouterLink :to="`/products/${i.product_id}`"><b>{{ i.name }}</b></RouterLink> <span class="small muted">{{ [i.code, i.size].filter(Boolean).join(' · ') }}</span><br />
            <span class="small">{{ t(`mode.${i.mode}`) }}<template v-if="i.qty > 1"> × {{ i.qty }}</template> · {{ t(`istate.${i.status}`) }}<template v-if="i.condition"> · {{ t(`cond.${i.condition}`) }}</template></span><span v-if="i.return_note" class="small muted"> · {{ i.return_note }}</span>
            <span v-if="i.next_pickup && ['booked', 'out'].includes(i.status)" class="small muted"><br />{{ t('order.next', { date: date(i.next_pickup) }) }}</span></span>
            <span class="num">{{ money(i.price * i.qty) }}</span><button v-if="i.status === 'delivered' && may('orders.refund')" class="btn bare small" @click="refundItem(i)">{{ t('order.sale_return') }}</button></li></ul></section>
          <section class="panel"><header><h2>{{ t('money.log') }}</h2></header><ul class="list"><li v-for="x in log" :key="x.table + x.id" class="item" :class="{ void: x.voided_at }"><span class="grow"><b>{{ x.label }}</b><span class="small muted"><template v-if="x.method && x.type !== 'deposit_keep'"> · {{ t(`method.${x.method}`) }}</template><template v-if="x.note"> · {{ x.note }}</template><br />{{ dateTime(x.created_at) }} · {{ x.user_name }}<template v-if="x.voided_at"> · {{ t('money.voided') }}</template></span></span>
            <span class="num amount">{{ x.out ? '−' : '' }}{{ money(x.amount) }}</span><button v-if="!x.voided_at && may('orders.refund')" class="btn bare small" @click="voidEntry(x)">{{ t('money.void') }}</button></li></ul><p v-if="!log.length" class="empty">{{ t('money.none') }}</p></section>
        </div>
        <div class="stack">
          <section class="panel pad stack"><dl class="kv"><dt>{{ t('money.due') }}</dt><dd class="num">{{ money(o.due) }}</dd><dt>{{ t('money.paid') }}</dt><dd class="num">{{ money(o.paid) }}</dd>
            <dt><b>{{ t(balance < 0 ? 'money.to_refund' : 'money.balance') }}</b></dt><dd class="num" :class="balance ? 'bad' : 'good'"><b>{{ money(Math.abs(balance)) }}</b></dd>
            <template v-if="o.deposit || o.held"><dt>{{ t('money.held') }}</dt><dd class="num">{{ money(o.held) }} <span class="muted">/ {{ money(o.deposit) }}</span></dd></template></dl>
            <div v-if="may('orders.edit')" class="row"><button v-if="live || balance > 0" class="btn" :class="{ main: balance > 0 }" @click="openMoney('pay')">{{ t('pay.pay') }}</button><button v-if="live && some('booked') && o.held < o.deposit" class="btn" @click="openMoney('deposit_in')">{{ t('pay.deposit_in') }}</button>
              <button v-if="o.held && !some('out')" class="btn" @click="openMoney(balance > 0 ? 'deposit_keep' : 'deposit_out')">{{ t(balance > 0 ? 'pay.deposit_keep' : 'pay.deposit_out') }}</button><button v-if="balance < 0 && may('orders.refund')" class="btn" @click="openMoney('refund')">{{ t('pay.refund') }}</button><button class="btn bare" @click="openMoney(balance > 0 ? 'pay' : 'charge.other')">{{ t('money.other') }}</button></div></section>
          <section class="panel pad"><dl class="kv"><template v-for="k in ['event_date', 'pickup_date', 'return_date']" :key="k"><template v-if="o[k]"><dt>{{ t(`f.${k}`) }}</dt><dd>{{ date(o[k]) }}</dd></template></template>
            <template v-if="o.discount"><dt>{{ t('f.discount') }}</dt><dd class="num">{{ money(o.discount) }}</dd></template>
            <template v-if="o.reward"><dt>{{ t('reward.one') }}</dt><dd><RouterLink :to="`/customers/${o.reward.referrer_id}`">{{ o.reward.referrer_name }}</RouterLink> {{ o.reward.mode === 'points' ? t('reward.points', { n: o.reward.amount }) : money(o.reward.amount) }}<span v-if="o.reward.revoked_at" class="muted"> {{ t('reward.revoked') }}</span></dd></template></dl><p v-if="o.notes" class="notes">{{ o.notes }}</p></section>
        </div>
      </div>
      <OrderForm v-if="modal === 'edit'" :order="o" @close="modal = ''" @saved="done" />
      <Modal v-if="modal === 'money'" slim :title="t('money.record')" @close="modal = ''"><form id="money" class="stack" @submit.prevent="saveMoney">
        <label class="field"><span>{{ t('f.pay_type') }}</span><select v-model="m.type" @change="m.amount = suggest(m.type)"><option v-for="x in ['pay', 'deposit_in', 'deposit_out', 'deposit_keep', ...(may('orders.refund') ? ['refund'] : [])]" :key="x" :value="x">{{ t(`pay.${x}`) }}</option><optgroup :label="t('money.charges')"><option v-for="x in ['late', 'damage', 'cleaning', 'penalty', 'other']" :key="x" :value="`charge.${x}`">{{ t(`charge.${x}`) }}</option></optgroup></select></label>
        <p class="small muted">{{ t(isCharge ? 'money.charge_note' : `pay.${m.type}_note`) }}</p>
        <label class="field"><span>{{ t('f.amount') }}</span><input v-model="m.amount" class="input" type="number" min="0.01" step="0.01" inputmode="decimal" required /></label>
        <label v-if="!isCharge && m.type !== 'deposit_keep'" class="field"><span>{{ t('f.method') }}</span><select v-model="m.method"><option v-for="x in METHODS" :key="x" :value="x">{{ t(`method.${x}`) }}</option></select></label>
        <label class="field"><span>{{ t('f.notes') }}</span><input v-model="m.note" class="input" maxlength="200" /></label></form>
        <template #footer><button form="money" class="btn main" :disabled="busy">{{ t('save') }}</button></template></Modal>
      <Modal v-if="modal === 'return'" :title="t('order.return')" @close="modal = ''"><form id="back" class="stack" @submit.prevent="saveReturn">
        <fieldset v-for="i in back.items" :key="i.id"><label class="check"><input v-model="i.take" type="checkbox" /><b>{{ i.name }}</b></label><template v-if="i.take"><div class="grid2"><label class="field"><span>{{ t('f.condition') }}</span><select v-model="i.condition" @change="i.maintenance = i.kind === 'single' && i.condition !== 'good'"><option v-for="x in ['good', 'dirty', 'damaged']" :key="x" :value="x">{{ t(`cond.${x}`) }}</option></select></label>
          <label class="field"><span>{{ t('f.notes') }}</span><input v-model="i.note" class="input" maxlength="500" /></label></div><label v-if="i.kind === 'single'" class="check"><input v-model="i.maintenance" type="checkbox" />{{ t('order.to_maintenance') }}</label></template></fieldset>
        <div class="grid2"><label class="field"><span>{{ t('charge.late') }}<template v-if="lateDays"> ({{ t('order.late_days', { n: lateDays }) }})</template></span><input v-model="back.late" class="input" type="number" min="0" step="0.01" inputmode="decimal" /></label><label class="field"><span>{{ t('charge.damage') }}</span><input v-model="back.damage" class="input" type="number" min="0" step="0.01" inputmode="decimal" /></label></div></form>
        <template #footer><button form="back" class="btn main" :disabled="busy || !back.items.some((i) => i.take)">{{ t('order.return_save') }}</button></template></Modal>
      <Modal v-if="modal === 'extend'" slim :title="t('order.extend')" @close="modal = ''"><form id="extend" class="stack" @submit.prevent="act('extend', { return_date: until })"><div class="field"><span>{{ t('f.return_date') }}</span><DateInput v-model="until" :label="t('f.return_date')" :min="o.pickup_date" required /></div><p class="small muted">{{ t('order.extend_note') }}</p></form><template #footer><button form="extend" class="btn main" :disabled="busy">{{ t('save') }}</button></template></Modal>
      <Modal v-if="modal === 'cancel'" slim :title="t('order.cancel')" @close="modal = ''"><form id="cancel" class="stack" @submit.prevent="act('cancel', { penalty: toCents(penalty) })"><p>{{ t('order.cancel_note') }}</p><label class="field"><span>{{ t('f.penalty') }}</span><input v-model="penalty" class="input" type="number" min="0" step="0.01" inputmode="decimal" /></label></form><template #footer><button form="cancel" class="btn danger" :disabled="busy">{{ t('order.cancel') }}</button></template></Modal>
    </template>
  </div>
</template>
<style scoped>
.void { opacity: .55; } .void .amount { text-decoration: line-through; }
.notes { white-space: pre-wrap; margin-top: 18px; }
fieldset { border: 0; padding: 0 0 10px; margin: 0; display: grid; gap: 12px; min-width: 0; }
</style>
