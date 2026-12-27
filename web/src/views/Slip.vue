<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { get } from '../api'
import CopyImage from '../components/CopyImage.vue'
import Icon from '../components/Icon.vue'
import Paper, { type Block } from '../components/Paper.vue'
import { dateTime, errorText, t } from '../i18n'
import { slip, type Slip } from '../slip'
const route = useRoute(), router = useRouter()
const q = (k: string) => String(route.query[k] ?? '')
const s = ref<Slip | null>(null), error = ref(''), loaded = ref(false), count = ref(0)
const now = dateTime(new Date().toISOString())
onMounted(async () => {
  try {
    const rows = (await get<any[]>(`/api/commissions?${new URLSearchParams({ show: q('show') || 'due', month: q('month') })}`)).filter((r) => String(r.staff_id) === q('staff'))
    if (rows.length) s.value = slip(rows, q('show') || 'due', q('month'))
    loaded.value = true
  } catch (e) { error.value = errorText(e) }
})
const blocks = computed<Block[]>(() => {
  if (!s.value) return []
  const head = { key: 'cols', kind: 'cols', data: s.value.heads }
  return [{ key: 'title', kind: 'title', keep: true }, ...s.value.rows.map((r, i) => ({ key: `r${i}`, kind: 'row', data: r, head, keep: i === s.value!.rows.length - 1 })), { key: 'total', kind: 'total' }]
})
const back = () => (history.state?.back ? router.back() : router.push('/commissions'))
const print = () => window.print()
</script>
<template>
  <div class="preview">
    <div class="bar"><button class="btn bare" @click="back"><Icon name="back" />{{ t('print.back') }}</button><h1>{{ t('slip.title') }}</h1>
      <span v-if="s" class="small muted num">{{ t('print.pages', { n: count }) }}</span><CopyImage v-if="s" :slip="s" /><button class="btn main" :disabled="!count" @click="print"><Icon name="print" />{{ t('print.do') }}</button></div>
    <p v-if="error" class="note bad say">{{ error }}</p>
    <p v-else-if="loaded && !s" class="empty">{{ t('commission.none') }}</p>
    <Paper v-else-if="s" :blocks="blocks" :note="t('print.on', { time: now })" @pages="count = $event"><template #default="{ block: { kind, data: d } }">
      <div v-if="kind === 'title'" class="title"><h2>{{ s.title }}</h2><p>{{ s.sub }}</p></div>
      <div v-else-if="kind === 'total'" class="total"><span>{{ s.counts }}</span><span>{{ t('commission.total') }} <b class="num">{{ s.total }}</b></span></div>
      <div v-else class="tr" :class="{ th: kind === 'cols' }"><span v-for="(x, i) in d" :key="i" class="num">{{ x }}</span></div>
    </template></Paper>
  </div>
</template>
<style>
@page { size: A4; margin: 0; }
@media print { html, body { background: #fff !important; } #veilora-frame, .toasts { display: none !important; } }
</style>
<style scoped>
.preview { min-height: 100dvh; padding-bottom: 40px; }
.bar { position: sticky; top: 0; z-index: 5; display: flex; flex-wrap: wrap; align-items: center; gap: 8px 18px; margin-bottom: 20px; padding: calc(12px + var(--cap)) 24px 12px 18px; background: var(--bg); border-bottom: 1px solid var(--line); }
.bar h1 { font-size: 20px; flex: 1; } .say { margin: 0 24px; }
.title { padding-bottom: 14px; } .title h2 { font-size: 21px; } .title p { color: var(--muted); }
.tr { display: grid; grid-template-columns: 24px 1.1fr 1.1fr 1.15fr .8fr 1.7fr .95fr; gap: 10px; padding: 7px 0; border-bottom: 1px solid var(--line); overflow-wrap: anywhere; } .tr > * { min-width: 0; } .tr > :last-child { text-align: right; } .tr:not(.th) > :is(:nth-child(2), :last-child) { font-weight: 600; } .tr > :first-child { color: var(--muted); }
.th { color: var(--muted); font-size: 12px; border-color: #8a8782; }
.total { display: flex; justify-content: space-between; align-items: baseline; padding-top: 12px; color: var(--muted); } .total b { font-size: 19px; color: var(--ink); margin-left: 6px; }
@media (max-width: 760px) { .bar { position: static; padding: 10px 12px; } [data-framed] .bar { padding-top: calc(10px + var(--cap)); } }
@media print { .preview { padding: 0; min-height: 0; } .bar, .say { display: none; } }
</style>
