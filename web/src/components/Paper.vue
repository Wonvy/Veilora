<script setup lang="ts">
/** Lays blocks out on A4 sheets. What is on screen is what is printed, because the pages are divided here and not by the printer. */
import { computed, nextTick, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import { app, logoUrl, paperAccent } from '../store'
export interface Block { key: string; kind: string; data?: any; /** Stands above it again on every new sheet. */ head?: Block; /** Never the last thing on a sheet. */ keep?: boolean; /** Starts a new sheet. */ fresh?: boolean }
const props = defineProps<{ blocks: Block[]; note: string }>()
const emit = defineEmits<{ pages: [n: number] }>()
const pages = shallowRef<Block[][]>([])
const measuring = ref(false), bench = ref<HTMLElement | null>(null)
const heads = computed(() => [...new Map(props.blocks.filter((b) => b.head).map((b) => [b.head!.key, b.head!])).values()])

function divide(tall: Map<string, number>, room: number) {
  const out: Block[][] = [[]], list = props.blocks
  const h = (b?: Block) => (b ? tall.get(b.key) ?? 0 : 0)
  let left = room, head = ''
  list.forEach((b, i) => {
    let need = h(b) + (b.head && b.head.key !== head ? h(b.head) : 0)
    for (let j = i; list[j].keep && list[j + 1]; j++) need += h(list[j + 1]) + (list[j + 1].head && list[j + 1].head !== list[j].head ? h(list[j + 1].head) : 0)
    if (out.at(-1)!.length && (b.fresh || need > left)) { out.push([]); left = room; head = '' }
    if (b.head && b.head.key !== head) { out.at(-1)!.push(b.head); left -= h(b.head) }
    head = b.head?.key ?? ''
    out.at(-1)!.push(b)
    left -= h(b)
  })
  return out.filter((p) => p.length)
}
let turn = 0
async function lay() {
  const mine = ++turn
  measuring.value = true
  await nextTick()
  await document.fonts.ready
  if (mine !== turn || !bench.value) return
  const tall = new Map([...bench.value.querySelectorAll<HTMLElement>('[data-key]')].map((e) => [e.dataset.key!, e.getBoundingClientRect().height]))
  pages.value = divide(tall, bench.value.querySelector('.content.empty')!.clientHeight)
  measuring.value = false
  emit('pages', pages.value.length)
}
watch(() => props.blocks, lay)
// A sheet is shrunk to fit a narrow screen, never on paper.
const WIDE = 794, fit = ref(1)
const size = () => (fit.value = Math.min(1, (document.documentElement.clientWidth - 24) / WIDE))
onMounted(() => { size(); addEventListener('resize', size); lay() })
onUnmounted(() => { turn++; removeEventListener('resize', size) })
const ink = computed(() => ({ '--accent': paperAccent() }))
</script>
<template>
  <div class="papers">
    <article v-for="(p, i) in pages" :key="i" class="sheet" :style="{ ...ink, zoom: fit }">
      <header><img :src="logoUrl()" alt="" /><b>{{ app.branding.name }}</b><span>{{ note }}</span></header>
      <div class="content"><div v-for="b in p" :key="b.key"><slot :block="b" /></div></div>
      <footer class="num">{{ i + 1 }} / {{ pages.length }}</footer>
    </article>
    <div v-if="measuring" ref="bench" class="bench" aria-hidden="true">
      <div class="sheet" :style="ink"><header><img alt="" /><b>{{ app.branding.name }}</b><span>{{ note }}</span></header><div class="content empty" /><footer class="num">1 / 1</footer></div>
      <div class="sheet long" :style="ink"><div class="content"><div v-for="b in [...heads, ...blocks]" :key="b.key" :data-key="b.key"><slot :block="b" /></div></div></div>
    </div>
  </div>
</template>
<style scoped>
.papers { display: grid; justify-content: center; gap: 24px; }
/* Always ink on white, also in the dark theme and in touch mode. */
.sheet { --ink: #23211f; --muted: #605c56; --line: #d5d3cf; --bg: #fff; --surface: #fff; --hi: #fff; --sunken: #f0efed; --h: 0;
  width: 210mm; height: 297mm; padding: 11mm 14mm 9mm; display: flex; flex-direction: column; overflow: hidden; background: #fff; color: var(--ink); color-scheme: light;
  font-size: 13px; line-height: 1.55; box-shadow: var(--raise); -webkit-print-color-adjust: exact; print-color-adjust: exact; }
.sheet :deep(circle) { pointer-events: none; }
.sheet :deep(a) { color: inherit; pointer-events: none; }
.sheet :deep(.tip) { display: none; }
.sheet :deep(.bar) { transition: none; }
header, footer { flex: none; display: flex; align-items: center; gap: 9px; font-size: 12px; color: var(--muted); }
header { padding-bottom: 8px; margin-bottom: 14px; border-bottom: 1px solid var(--line); }
header img { width: 26px; height: 26px; object-fit: contain; border-radius: 6px; } header b { font: 600 15px/1.3 var(--display); color: var(--ink); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } header span { margin-left: auto; white-space: nowrap; }
footer { justify-content: center; padding-top: 8px; }
.content { flex: 1; min-height: 0; } .content > div { display: flow-root; }
.bench { position: absolute; top: 0; left: 0; width: 0; height: 0; overflow: hidden; visibility: hidden; }
.sheet.long { height: auto; }
@media print {
  .papers { display: block; } .bench { display: none; }
  /* A hair shorter than the paper, so that rounding never adds an empty page. */
  .sheet { zoom: 1 !important; height: 296.5mm; box-shadow: none; break-after: page; break-inside: avoid; } .sheet:last-of-type { break-after: auto; }
}
</style>
