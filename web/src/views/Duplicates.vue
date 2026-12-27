<script setup lang="ts">
import { ref } from 'vue'
import { get, post } from '../api'
import Merge from '../components/Merge.vue'
import { date, dateTime, t } from '../i18n'
import { useAction, useLoad } from '../store'
const { data, error, load } = useLoad(() => get('/api/duplicates'))
const { busy, run } = useAction()
const merging = ref<{ a: number; b: number } | null>(null)
const differ = async (p: any) => { if (await run(() => post('/api/duplicates/dismiss', { a: p.a.id, b: p.b.id }))) load() }
const about = (c: any) => [c.phone, c.wechat, c.wedding_date && `${t('f.wedding_date')} ${date(c.wedding_date)}`, c.partner_name && `${t('f.partner_name')} ${c.partner_name}`, c.owner || t('unassigned')].filter(Boolean).join(' · ')
</script>
<template>
  <div class="page">
    <div class="stack head"><h1>{{ t('dup.title') }} <span v-if="data" class="muted num total">{{ data.total }}</span></h1><p class="muted">{{ t('dup.note') }}</p></div>
    <p v-if="error" class="note bad">{{ error }}</p>
    <ul v-if="data?.items.length" class="list"><li v-for="p in data.items" :key="`${p.a.id}-${p.b.id}`" class="pair">
      <span class="chip" :class="['phone', 'wechat'].includes(p.why) ? 'c-red' : 'c-amber'">{{ t(`similar.${p.why}`) }}</span>
      <div v-for="c in [p.a, p.b]" :key="c.id" class="who"><RouterLink :to="`/customers/${c.id}`"><b>{{ c.name }}</b></RouterLink><p class="small muted">{{ about(c) }}</p><p class="small muted num">{{ t('merge.added', { date: dateTime(c.created_at) }) }}</p></div>
      <span class="row"><button class="btn" @click="merging = { a: p.a.id, b: p.b.id }">{{ t('merge.do') }}</button><button class="btn bare" :disabled="busy" @click="differ(p)">{{ t('dup.differ') }}</button></span></li></ul>
    <p v-else-if="data" class="empty">{{ t('dup.none') }}</p>
    <Merge v-if="merging" :id="merging.a" :other="merging.b" @close="merging = null" @saved="merging = null; load()" />
  </div>
</template>
<style scoped>
.head { gap: 6px; } .total { font-weight: 400; font-size: 16px; }
.pair { display: grid; grid-template-columns: 104px minmax(0, 1fr) minmax(0, 1fr) auto; gap: 8px 24px; align-items: center; padding: 14px 0; }
.who { min-width: 0; overflow-wrap: anywhere; } .who a { color: var(--ink); }
@media (max-width: 900px) { .pair { grid-template-columns: 1fr 1fr; } .pair > .chip, .pair > .row { grid-column: 1 / -1; } }
</style>
