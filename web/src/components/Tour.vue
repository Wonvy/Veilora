<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { t } from '../i18n'
import { touching } from '../store'
/** Points at the real buttons one after another. */
const emit = defineEmits<{ done: [] }>()
const STEPS = ['add', 'search', 'products', 'orders', 'calendar', 'scan', 'help']
const visible = (id: string) => [...document.querySelectorAll<HTMLElement>(`[data-tour~="${id}"]`)].find((e) => e.checkVisibility({ visibilityProperty: true }))
const steps = ref<string[]>([]), at = ref(0)
const spot = ref({ x: 0, y: 0, w: 0, h: 0 }), card = ref<HTMLElement>(), place = ref({ left: '0px', top: '0px' })
const last = computed(() => at.value === steps.value.length - 1)
async function aim() {
  const r = visible(steps.value[at.value])?.getBoundingClientRect()
  if (!r) return
  spot.value = { x: r.x - 4, y: r.y - 4, w: r.width + 8, h: r.height + 8 }
  await nextTick()
  const c = card.value
  if (!c) return
  const W = innerWidth, H = innerHeight, cw = c.offsetWidth, ch = c.offsetHeight, gap = 14, edge = 12
  const beside = r.right < W / 3 && r.right + gap + cw + edge < W
  const x = beside ? r.right + gap : r.x + r.width / 2 - cw / 2
  const y = beside ? r.y : r.bottom + gap + ch + edge < H ? r.bottom + gap : r.y - gap - ch
  place.value = { left: `${Math.max(edge, Math.min(x, W - cw - edge))}px`, top: `${Math.max(edge, Math.min(y, H - ch - edge))}px` }
}
const show = async () => { await aim(); card.value?.querySelector<HTMLElement>('.main')?.focus({ preventScroll: true }) }
const next = () => { if (last.value) emit('done'); else at.value++ }
const key = (e: KeyboardEvent) => { if (e.key === 'Escape') emit('done') }
watch(at, show)
watch(touching, () => nextTick(aim))
onMounted(async () => {
  await nextTick()
  steps.value = STEPS.filter(visible)
  if (!steps.value.length) return emit('done')
  show()
  addEventListener('resize', aim)
  addEventListener('keydown', key)
})
onUnmounted(() => { removeEventListener('resize', aim); removeEventListener('keydown', key) })
</script>
<template>
  <div v-if="steps.length" class="tour" role="dialog" aria-modal="true" :aria-label="t('tour.title')">
    <div class="spot" :style="{ left: `${spot.x}px`, top: `${spot.y}px`, width: `${spot.w}px`, height: `${spot.h}px` }" />
    <div ref="card" class="card" :style="place">
      <div class="row between"><h2>{{ t(`tour.${steps[at]}.title`) }}</h2><span class="small muted num">{{ at + 1 }} / {{ steps.length }}</span></div>
      <p>{{ t(`tour.${steps[at]}.body`) }}</p>
      <div class="row between"><button class="btn bare" @click="emit('done')">{{ t('welcome.skip') }}</button>
        <span class="row"><button v-if="at" class="btn" @click="at--">{{ t('tour.prev') }}</button><button class="btn main" @click="next">{{ t(last ? 'tour.finish' : 'tour.next') }}</button></span></div>
    </div>
  </div>
</template>
<style scoped>
.tour { position: fixed; inset: 0; z-index: 20; }
.spot { position: absolute; border-radius: var(--r); box-shadow: 0 0 0 200vmax #0008; transition: all .2s; }
.card { position: absolute; width: min(340px, calc(100vw - 24px)); padding: 18px 20px 12px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--lift); display: grid; gap: 10px; }
.card .bare { margin-left: -8px; }
</style>
