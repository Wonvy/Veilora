<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { get } from '../api'
import Icon from '../components/Icon.vue'
import Chips from '../components/Chips.vue'
import { appointment, dayLabel, monthLabel, t, weekday } from '../i18n'
import { useLoad } from '../store'
interface Ev { id: number; name: string; stage: string; date: string; type: string; time?: string; appointment?: string; is_order?: number }
const KINDS = ['appointment', 'pickup', 'return', 'follow', 'wedding']
const route = useRoute(), router = useRouter()
const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
const month = computed(() => (/^\d{4}-\d{2}$/.test(String(route.query.m)) ? String(route.query.m) : iso(new Date()).slice(0, 7)))
const days = computed(() => {
  const [y, m] = month.value.split('-').map(Number)
  const lead = (new Date(y, m - 1, 1).getDay() + 6) % 7
  const n = Math.ceil((lead + new Date(y, m, 0).getDate()) / 7) * 7
  return Array.from({ length: n }, (_, i) => iso(new Date(y, m - 1, 1 - lead + i)))
})
const { data, error, load } = useLoad(() => get<{ today: string; events: Ev[] }>(`/api/calendar?from=${days.value[0]}&to=${days.value.at(-1)}`))
const picked = ref(iso(new Date()))
watch(month, (m) => { if (route.path !== '/calendar') return; load(); if (!picked.value.startsWith(m)) picked.value = `${m}-01` })
const on = (d: string) => data.value?.events.filter((e) => e.date === d) ?? []
const go = (n: number) => { const [y, m] = month.value.split('-').map(Number); router.replace({ query: { m: iso(new Date(y, m - 1 + n, 1)).slice(0, 7) } }) }
let from: Touch | null = null
const down = (e: TouchEvent) => { from = e.touches.length === 1 ? e.touches[0] : null }
/** A sideways swipe turns the month like a page. */
const up = (e: TouchEvent) => {
  if (!from) return
  const x = e.changedTouches[0].clientX - from.clientX, y = e.changedTouches[0].clientY - from.clientY
  from = null
  if (Math.abs(x) > 60 && Math.abs(x) > 2 * Math.abs(y)) go(x < 0 ? 1 : -1)
}
const now = () => { picked.value = iso(new Date()); router.replace({ query: {} }) }
</script>
<template>
  <div class="page">
    <div class="row between"><h1>{{ monthLabel(`${month}-01`) }}</h1>
      <div class="row"><button class="btn" @click="now">{{ t('today') }}</button><button class="btn" :aria-label="t('prev')" @click="go(-1)"><Icon name="back" /></button><button class="btn" :aria-label="t('next')" @click="go(1)"><Icon name="next" /></button></div></div>
    <p v-if="error" class="note bad">{{ error }}</p>
    <div class="cal panel" @touchstart.passive="down" @touchend.passive="up" @touchcancel="from = null">
      <span v-for="d in days.slice(0, 7)" :key="d" class="wd small muted">{{ weekday(d) }}</span>
      <button v-for="d in days" :key="d" class="day" :class="{ out: !d.startsWith(month), today: d === data?.today, on: d === picked }" :aria-label="`${dayLabel(d)} ${on(d).length}`" @click="picked = d">
        <span class="n num">{{ +d.slice(8) }}</span>
        <span v-for="e in on(d).slice(0, 3)" :key="e.type + e.id + (e.time ?? '')" class="ev chip" :class="`e-${e.type}`">{{ e.name }}</span>
        <span v-if="on(d).length > 3" class="small muted more">+{{ on(d).length - 3 }}</span>
        <span class="dots"><i v-for="ty in new Set(on(d).map((e) => e.type))" :key="ty" :class="`e-${ty}`" /></span>
      </button>
    </div>
    <p class="row small muted"><span v-for="k in KINDS" :key="k" class="chip" :class="`e-${k}`">{{ t(`cal.${k}`) }}</span></p>
    <section class="panel"><header><h2>{{ dayLabel(picked) }}</h2></header>
      <ul class="list"><li v-for="e in on(picked)" :key="e.type + e.id + (e.time ?? '')"><RouterLink class="item" :to="e.is_order ? `/orders/${e.id}` : `/customers/${e.id}`"><span class="chip" :class="`e-${e.type}`">{{ appointment(e) }}</span><b class="grow">{{ e.name }}</b><span v-if="e.time" class="num muted">{{ e.time }}</span><Chips v-if="e.stage" :stage="e.stage" /></RouterLink></li></ul>
      <p v-if="!on(picked).length" class="empty">{{ t('cal.none') }}</p></section>
  </div>
</template>
<style scoped>
.cal { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); }
.wd { text-align: center; padding: 8px 0; }
.day { display: flex; flex-direction: column; align-items: stretch; gap: 3px; min-height: 104px; padding: 6px; border: 0; border-top: 1px solid var(--line); background: none; text-align: left; }
@media (hover: hover) { .day:hover { background: var(--sunken); } }
.day:focus-visible { outline-offset: -2px; }
.day.on { background: var(--sunken); }
.out .n { opacity: .4; }
.n { width: 26px; height: 26px; display: grid; place-items: center; border-radius: 50%; }
.today .n { background: var(--fill); color: var(--on-fill); font-weight: 600; opacity: 1; }
.ev { display: block; margin: 0; } .ev::before { display: inline-block; margin-right: 6px; vertical-align: middle; }
.dots { display: none; }
@media (max-width: 760px) {
  .day { min-height: 54px; align-items: center; padding: 5px 0; }
  .ev, .more { display: none; }
  .dots { display: flex; gap: 4px; height: 6px; }
  .dots i { width: 6px; height: 6px; border-radius: 50%; background: hsl(var(--h) 65% 52%); }
}
</style>
