<script setup lang="ts">
import { ref, watch } from 'vue'
import { get, post } from '../api'
import { money } from '../goods'
import { date, t } from '../i18n'
import { ask, isOwner, useAction, useLoad } from '../store'
const show = ref('due')
const { data, error, load } = useLoad(() => get(`/api/rewards?show=${show.value}`))
watch(show, load)
const { run } = useAction()
const amount = (r: any) => (r.mode === 'points' ? t('reward.points', { n: r.amount }) : money(r.amount))
async function pay(r: any) { if (await ask(t('reward.pay_ask', { name: r.referrer_name, amount: amount(r) }), t('reward.pay')) && (await run(() => post(`/api/rewards/${r.id}/pay`), t('saved')))) load() }
</script>
<template>
  <div class="page"><div class="row between"><h1>{{ t('nav.rewards') }}</h1><RouterLink v-if="isOwner()" class="btn" to="/settings/rental">{{ t('reward.rules') }}</RouterLink></div>
    <div class="row"><button v-for="x in ['due', 'paid', 'reclaim', 'all']" :key="x" class="btn" :class="{ on: show === x }" @click="show = x">{{ t(`reward.show_${x}`) }}</button></div>
    <p v-if="error" class="note bad">{{ error }}</p><p v-if="show === 'reclaim'" class="muted small">{{ t('reward.reclaim_note') }}</p>
    <ul v-if="data?.length" class="panel list"><li v-for="r in data" :key="r.id" class="item"><span class="grow"><RouterLink :to="`/customers/${r.referrer_id}`"><b>{{ r.referrer_name }}</b></RouterLink><br /><span class="small muted">{{ t('reward.for', { name: r.customer_name }) }} · <RouterLink :to="`/orders/${r.order_id}`">{{ r.no }}</RouterLink> · {{ date(r.created_at) }}</span></span>
      <b class="num">{{ amount(r) }}</b><button v-if="!r.paid_at && !r.revoked_at" class="btn" @click="pay(r)">{{ t('reward.pay') }}</button><span v-else class="small muted">{{ t(r.revoked_at ? (r.paid_at ? 'reward.show_reclaim' : 'reward.revoked') : 'reward.show_paid') }}</span></li></ul>
    <p v-else-if="data" class="panel empty">{{ t('reward.none') }}</p></div>
</template>
<style scoped>.on { border-color: var(--accent); color: var(--accent); background: var(--accent-soft); font-weight: 600; }</style>
