<script setup lang="ts">
/** Shares of a whole as a ring, with every part named and counted beside it, so nothing depends on color alone. */
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import { t } from '../i18n'
interface Part { key: string; label: string; value: number; note?: string; to: any }
const props = defineProps<{ items: Part[]; name: string; unit: string }>()
const router = useRouter()
/** As many hues as can be told apart; the smallest parts share one gray. */
const MOST = 6
const over = ref('')
const total = computed(() => props.items.reduce((n, x) => n + x.value, 0))
const parts = computed(() => {
  const all = props.items.filter((x) => x.value).sort((a, b) => b.value - a.value)
  const named = all.filter((x) => x.key !== 'null'), blank = all.filter((x) => x.key === 'null')
  const own = named.slice(0, MOST), rest = named.slice(MOST)
  // Hues go in the order of the ring: only neighbors in this order are sure to be told apart by everyone.
  const list: (Omit<Part, 'to'> & { to?: any; color: string })[] = own.map((x, i) => ({ ...x, color: `var(--c${i + 1})` }))
  if (rest.length) list.push({ key: 'rest', label: t('board.others', { n: rest.length }), value: rest.reduce((n, x) => n + x.value, 0), color: 'var(--c-rest)' })
  list.push(...blank.map((x) => ({ ...x, color: 'var(--c-blank)' })))
  let from = 0
  return list.map((x) => { const share = (x.value / total.value) * 100, part = { ...x, share, from, percent: `${Math.round(share)}%` }; from += share; return part })
})
/** Keeps the numbers in line when only some rows have a note. */
const noted = computed(() => props.items.some((x) => x.note))
const shown = computed(() => parts.value.find((x) => x.key === over.value))
/** A sliver of space between the parts, as long as there is something to part. */
const gap = computed(() => (parts.value.length > 1 ? 0.7 : 0))
</script>
<template>
  <div class="pie" @pointerleave="over = ''">
    <div class="ring"><svg viewBox="0 0 120 120" aria-hidden="true"><circle v-for="x in parts" :key="x.key" cx="60" cy="60" r="48" pathLength="100" :stroke="x.color" :class="{ dim: over && over !== x.key, link: x.to }"
        :stroke-dasharray="`${Math.max(0.4, x.share - gap)} 100`" :stroke-dashoffset="-x.from" @pointerenter="over = x.key" @click="x.to && router.push(x.to)" /></svg>
      <p><b class="num">{{ shown ? shown.percent : total }}</b><span class="small muted">{{ shown ? shown.label : unit }}</span></p></div>
    <ul :aria-label="name"><li v-for="x in parts" :key="x.key" @pointerenter="over = x.key"><component :is="x.to ? 'RouterLink' : 'div'" class="line" :to="x.to" :class="{ at: over === x.key }" @focus="over = x.key" @blur="over = ''">
      <i :style="{ background: x.color }" /><span class="name">{{ x.label }}</span><b class="num">{{ x.value }}</b><span class="num share">{{ x.percent }}</span><span v-if="noted" class="note-text small muted num">{{ x.note }}</span></component></li></ul>
  </div>
</template>
<style scoped>
.pie { --c1: #257de0; --c2: #f47230; --c3: #00b894; --c4: #f2a600; --c5: #ee7fac; --c6: #008a17; --c-rest: #8d8d8d; --c-blank: #c9c9c9; display: flex; align-items: center; gap: 14px 28px; flex-wrap: wrap; }
[data-theme='dark'] .pie:not(.sheet *) { --c1: #338ced; --c2: #e76624; --c3: #00a888; --c4: #d28e05; --c5: #e24d8b; --c6: #0aac23; --c-rest: #858585; --c-blank: #565656; }
.ring { position: relative; flex: 0 0 auto; width: 188px; }
svg { display: block; width: 100%; rotate: -90deg; }
circle { fill: none; stroke-width: 20; transition: opacity .15s; } .link { cursor: pointer; } .dim { opacity: .3; }
.ring p { position: absolute; inset: 0; display: grid; place-content: center; justify-items: center; pointer-events: none; }
.ring b { font: 700 26px/1.2 var(--display); letter-spacing: -.02em; } .ring p span { max-width: 96px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
ul { flex: 1 1 220px; min-width: 0; }
.line { display: flex; align-items: center; gap: 10px; min-height: 34px; margin: 0 -8px; padding: 3px 8px; border-radius: var(--r-s); color: inherit; text-decoration: none; transition: background .15s; }
.line.at { background: var(--hi); }
i { flex: none; width: 10px; height: 10px; border-radius: 3px; } .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.line b { font-weight: 600; } .share { min-width: 38px; text-align: right; } .note-text { min-width: 84px; text-align: right; white-space: nowrap; }
[data-touch] .line { min-height: 46px; }
</style>
