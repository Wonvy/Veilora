<script setup lang="ts">
import { Graph } from '@antv/g6'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { get } from '../api'
import Chips from '../components/Chips.vue'
import Picker from '../components/Picker.vue'
import { locale, t } from '../i18n'
import { dark, touching, useLoad } from '../store'
interface N { id: number; name: string; open: boolean; stage: string | null; referrals: number; won: number }
interface E { a: number; b: number; type: string }
const route = useRoute(), router = useRouter()
const focus = computed(() => Number(route.query.focus) || 0)
const { data, error, load } = useLoad(() => get<{ nodes: N[]; edges: E[]; truncated: boolean }>(`/api/graph${focus.value ? `?focus=${focus.value}` : ''}`))
const box = ref<HTMLDivElement>()
const picked = ref<N | null>(null)
const EDGE: Record<string, string> = { referral: '', partner: '#d6456b', family: '#c9821b', friend: '#3f7fd0', bestie: '#2b958c', colleague: '#5f8a3c', other: '#8a8a8a' }
const types = computed(() => [...new Set(data.value?.edges.map((e) => e.type))])
const css = (v: string) => { const p = document.createElement('i'); p.style.color = v; document.body.append(p); const c = getComputedStyle(p).color; p.remove(); return c }
let graph: Graph | null = null
let drawn = '', timer = 0

async function draw(force = false) {
  const d = data.value
  if (!d || !box.value) return
  // Coming back to the tab reloads the data; keep the layout the user arranged if nothing changed.
  const key = JSON.stringify(d)
  if (key === drawn && !force) return
  drawn = key
  graph?.destroy()
  graph = null
  picked.value = d.nodes.find((n) => n.id === focus.value) ?? null
  if (!d.nodes.length) return
  const ink = css('var(--ink)'), surface = css('var(--surface)'), muted = css('var(--muted)'), brand = css('var(--fill)')
  const label = (type: string) => (type === 'referral' ? '' : t(`relation.${type}`))
  const g = new Graph({
    container: box.value, autoResize: true, autoFit: d.nodes.length > 12 ? 'view' : 'center', padding: 40, animation: false, zoomRange: [0.1, 4],
    data: {
      nodes: d.nodes.map((n) => ({ id: String(n.id), data: { ...n } })),
      edges: d.edges.map((e, i) => ({ id: `e${i}`, source: String(e.a), target: String(e.b), data: { type: e.type } })),
    },
    node: { type: 'circle', style: {
      size: (n: any) => Math.min(68, (touching.value ? 38 : 26) + n.data.referrals * 7), fill: (n: any) => (n.data.referrals ? brand : surface),
      stroke: (n: any) => (n.data.id === focus.value ? ink : n.data.open ? brand : muted), lineWidth: (n: any) => (n.data.id === focus.value ? 4 : 1.5),
      lineDash: (n: any) => (n.data.open ? 0 : [3, 3]) as any, labelText: (n: any) => n.data.name, labelFill: ink, labelFontSize: touching.value ? 15 : 13, labelPlacement: 'bottom', labelBackground: true, labelBackgroundFill: surface, labelBackgroundOpacity: 0.8, cursor: 'pointer',
    } },
    edge: { type: 'line', style: {
      stroke: (e: any) => EDGE[e.data.type] || muted, lineWidth: (e: any) => (e.data.type === 'referral' ? 1.6 : 1.4), endArrow: (e: any) => e.data.type === 'referral',
      lineDash: (e: any) => (e.data.type === 'referral' ? 0 : [5, 4]) as any, labelText: (e: any) => label(e.data.type), labelFill: muted, labelFontSize: 11, labelBackground: true, labelBackgroundFill: surface,
    } },
    layout: { type: 'd3-force', link: { distance: 110 }, manyBody: { strength: -320 }, collide: { radius: 46 }, x: { strength: 0.06 }, y: { strength: 0.06 } } as any,
    behaviors: ['drag-canvas', 'zoom-canvas', { type: 'zoom-canvas', key: 'pinch', trigger: ['pinch'] } as any, 'drag-element'],
  })
  graph = g
  g.on('node:click', (e: any) => { picked.value = d.nodes.find((n) => String(n.id) === e.target.id) ?? null })
  g.on('canvas:click', () => { picked.value = null })
  await g.render().catch(() => {})
}
onMounted(() => draw())
watch(data, () => draw())
watch([dark, locale, touching], () => { clearTimeout(timer); timer = window.setTimeout(() => draw(true), 50) })
watch(focus, () => route.path === '/graph' && load())
onUnmounted(() => { clearTimeout(timer); graph?.destroy(); graph = null })
const go = (id?: number) => router.push({ path: '/graph', query: id ? { focus: id } : {} })
</script>
<template>
  <div class="graph-page">
    <div class="bar"><h1>{{ t('graph.title') }}</h1><div class="find"><Picker :model-value="null" @update:model-value="(v: any) => v && go(v.id)" /></div><button v-if="focus" class="btn" @click="go()">{{ t('graph.all') }}</button></div>
    <p v-if="error" class="note bad">{{ error }}</p><p v-if="data?.truncated" class="note">{{ t('graph.truncated') }}</p>
    <div class="area panel"><div ref="box" class="canvas" />
      <p v-if="data && !data.nodes.length" class="empty mid">{{ t('graph.none') }}</p>
      <ul v-if="types.length" class="legend small"><li v-for="x in types" :key="x"><i :style="{ borderTop: `2px ${x === 'referral' ? 'solid var(--muted)' : `dashed ${EDGE[x]}`}` }" />{{ x === 'referral' ? t('graph.referral') : t(`relation.${x}`) }}</li></ul>
      <div v-if="picked" class="card panel"><div class="row between"><b>{{ picked.name }}</b><Chips v-if="picked.stage" :stage="picked.stage" /></div>
        <p v-if="picked.open" class="small muted">{{ t('graph.stats', { n: picked.referrals, won: picked.won }) }}</p><p v-else class="small muted">{{ t('graph.closed') }}</p>
        <div v-if="picked.open" class="row"><RouterLink class="btn main" :to="`/customers/${picked.id}`">{{ t('graph.open') }}</RouterLink><button v-if="picked.id !== focus" class="btn" @click="go(picked.id)">{{ t('graph.focus') }}</button></div></div>
    </div>
  </div>
</template>
<style scoped>
.graph-page { height: calc(100dvh - 63px - var(--status)); padding: 20px 32px; display: flex; flex-direction: column; gap: 12px; }
.bar { display: flex; gap: 14px; align-items: center; }
.find { position: relative; flex: 1; max-width: 320px; margin-left: auto; }
.find :deep(.hits) { position: absolute; z-index: 4; width: 100%; background: var(--surface); box-shadow: var(--lift); }
.area { position: relative; flex: 1; min-height: 0; overflow: hidden; }
.canvas { position: absolute; inset: 0; touch-action: none; }
.mid { position: absolute; inset: 0; display: grid; place-content: center; }
.legend { position: absolute; left: 0; top: 12px; pointer-events: none; }
.legend li { display: flex; gap: 8px; align-items: center; }
.legend i { width: 22px; }
.card { position: absolute; right: 14px; bottom: 14px; width: 270px; padding: 16px; border-radius: var(--r-l); background: var(--surface); display: grid; gap: 8px; box-shadow: var(--lift); }
@media (max-width: 760px) {
  .graph-page { height: calc(100dvh - 59px - var(--nav) - env(safe-area-inset-bottom)); padding: 10px 12px; }
  .bar h1 { display: none; } .find { max-width: none; margin: 0; }
  .card { left: 10px; right: 10px; bottom: 10px; width: auto; }
}
</style>
