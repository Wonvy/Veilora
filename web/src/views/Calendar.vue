<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, shallowRef, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { get } from '../api'
import Face from '../components/Face.vue'
import Icon from '../components/Icon.vue'
import Chips from '../components/Chips.vue'
import Peek from '../components/Peek.vue'
import { addMonths, iso, weeks } from '../days'
import { appointment, dayLabel, monthLabel, t, weekday } from '../i18n'
import { timeLabel } from '../fittings'
import { app, may, useLoad } from '../store'
interface Ev { id: number; name: string; stage: string; date: string; type: string; time?: string; appointment?: string; is_order?: number; is_fitting?: number; stylist_id?: number; stylist?: string; result?: string }
const KINDS = [...(may('fittings.view') ? ['fitting'] : []), ...(may('customers.view') ? ['appointment', 'pickup', 'return', 'wedding'] : [])]
const link = (e: Ev) => (e.is_fitting ? `/fittings/${e.id}` : e.is_order ? `/orders/${e.id}` : `/customers/${e.id}`)
const evTip = (e: Ev) => [appointment(e), e.name, e.time ? timeLabel(e.time) : '', e.stylist].filter(Boolean).join(' · ')
const route = useRoute(), router = useRouter()
const month = computed(() => (/^\d{4}-\d{2}$/.test(String(route.query.m)) ? String(route.query.m) : iso(new Date()).slice(0, 7)))
const days = computed(() => weeks(month.value))
const { data, error, load } = useLoad(() => get<{ today: string; events: Ev[] }>(`/api/calendar?from=${days.value[0]}&to=${days.value.at(-1)}`))
const picked = ref(iso(new Date()))
watch(month, (m) => { if (route.path !== '/calendar') return; load(); if (!picked.value.startsWith(m)) picked.value = `${m}-01` })
const on = (d: string) => data.value?.events.filter((e) => e.date === d) ?? []
const go = (n: number) => router.replace({ query: { m: addMonths(month.value, n) } })
let from: Touch | null = null
const down = (e: TouchEvent) => { from = e.touches.length === 1 ? e.touches[0] : null }
/** A sideways swipe turns the month like a page. */
const up = (e: TouchEvent) => {
  if (!from) return
  const x = e.changedTouches[0].clientX - from.clientX, y = e.changedTouches[0].clientY - from.clientY
  from = null
  if (Math.abs(x) > 60 && Math.abs(x) > 2 * Math.abs(y)) go(x < 0 ? 1 : -1)
}
/** What the mouse rests on. Each record is asked for once, until the calendar loads again. */
const peek = shallowRef<{ entry: Ev; client: any; order: any; fitting: any; at: DOMRect } | null>(null)
const known = new Map<string, Promise<any>>()
const fetched = (url: string) => { if (!known.has(url)) known.set(url, get(url).catch(() => { known.delete(url); return null })); return known.get(url)! }
let wait = 0, turn = 0, under: HTMLElement | null = null
const leave = () => { clearTimeout(wait); turn++; under = null; peek.value = null }
function enter(e: PointerEvent, entry: Ev) {
  if (e.pointerType === 'touch') return
  leave()
  const el = (under = e.currentTarget as HTMLElement), mine = turn
  wait = window.setTimeout(async () => {
    if (entry.is_fitting) {
      const fitting = (await fetched(`/api/fittings/${entry.id}`))?.item ?? null
      if (mine === turn && el.isConnected) peek.value = { entry, client: null, order: null, fitting, at: el.getBoundingClientRect() }
      return
    }
    const order = entry.is_order ? await fetched(`/api/orders/${entry.id}`) : null, id = entry.is_order ? order?.customer_id : entry.id
    const client = id ? await fetched(`/api/customers/${id}`) : null
    if (mine === turn && el.isConnected) peek.value = { entry, client, order, fitting: null, at: el.getBoundingClientRect() }
  }, 160)
}
// The page also loads again by itself; what is being read stays, unless its entry is gone.
watch(data, async () => { known.clear(); await nextTick(); if (under && !under.isConnected) leave() })
onUnmounted(leave)
const now = () => { picked.value = iso(new Date()); router.replace({ query: {} }) }
</script>
<template>
  <div class="page">
    <div class="row between"><h1>{{ monthLabel(`${month}-01`) }}</h1>
      <div class="row"><button class="btn" @click="now">{{ t('today') }}</button><button class="btn" :aria-label="t('prev')" @click="go(-1)"><Icon name="back" /></button><button class="btn" :aria-label="t('next')" @click="go(1)"><Icon name="next" /></button></div></div>
    <p v-if="error" class="note bad">{{ error }}</p>
    <div class="cal panel" @touchstart.passive="down" @touchend.passive="up" @touchcancel="from = null">
      <span v-for="d in days.slice(0, 7)" :key="d" class="wd small muted">{{ weekday(d) }}</span>
      <div v-for="d in days" :key="d" role="button" tabindex="0" class="day" :class="{ out: !d.startsWith(month), today: d === data?.today, on: d === picked }" :aria-label="`${dayLabel(d)} ${on(d).length}`" @click="picked = d" @keydown.enter.self="picked = d" @keydown.space.self.prevent="picked = d">
        <span class="n num">{{ +d.slice(8) }}</span>
        <RouterLink v-for="e in on(d).slice(0, 3)" :key="e.type + e.id + (e.time ?? '')" :to="link(e)" class="ev chip" :class="`e-${e.type}`" :data-tip="evTip(e)" @click.stop="leave" @pointerenter="enter($event, e)" @pointerleave="leave"><Face v-if="e.stylist_id && app.avatars[e.stylist_id]" :id="e.stylist_id" :name="e.stylist" :size="16" /> {{ e.name }}</RouterLink>
        <span v-if="on(d).length > 3" class="small muted more">+{{ on(d).length - 3 }}</span>
        <span class="dots"><i v-for="ty in new Set(on(d).map((e) => e.type))" :key="ty" :class="`e-${ty}`" /></span>
      </div>
    </div>
    <p class="row small muted"><span v-for="k in KINDS" :key="k" class="chip" :class="`e-${k}`">{{ t(`cal.${k}`) }}</span></p>
    <section class="panel"><header><h2>{{ dayLabel(picked) }}</h2></header>
      <ul class="list"><li v-for="e in on(picked)" :key="e.type + e.id + (e.time ?? '')"><RouterLink class="item" :to="link(e)" :data-tip="evTip(e)" @pointerenter="enter($event, e)" @pointerleave="leave"><span class="chip" :class="`e-${e.type}`">{{ appointment(e) }}</span><b class="grow">{{ e.name }}</b><span v-if="e.stylist" class="row small muted by"><Face v-if="app.avatars[e.stylist_id!]" :id="e.stylist_id" :name="e.stylist" :size="24" />{{ e.stylist }}</span><span v-if="e.time" class="num muted">{{ timeLabel(e.time) }}</span><Chips v-if="e.stage" :stage="e.stage" /></RouterLink></li></ul>
      <p v-if="!on(picked).length" class="empty">{{ t('cal.none') }}</p></section>
    <Peek v-if="peek" :key="peek.entry.type + peek.entry.id + peek.at.top" v-bind="peek" @close="leave" />
  </div>
</template>
<style scoped>
.cal { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); }
.wd { text-align: center; padding: 8px 0; }
.day { display: flex; flex-direction: column; align-items: stretch; gap: 2px; min-height: 104px; padding: 6px; border: 0; border-top: 1px solid var(--line); background: none; text-align: left; cursor: pointer; transition: background .15s, box-shadow .15s; }
@media (hover: hover) { .day:hover { background: color-mix(in srgb, var(--hi) 55%, transparent); } }
.day:focus-visible { outline-offset: -2px; }
.day.on { background: var(--hi); box-shadow: var(--rest); border-radius: var(--r-s); }
.out .n { opacity: .4; }
.n { width: 26px; height: 26px; display: grid; place-items: center; border-radius: 50%; margin-bottom: 1px; }
.today .n { background: var(--fill); color: var(--on-fill); font-weight: 600; opacity: 1; }
.ev { display: block; margin: 0 -4px; padding: 1px 4px; border-radius: var(--r-s); color: var(--muted); transition: background .12s, color .12s; }
.ev::before { display: inline-block; margin-right: 6px; vertical-align: middle; }
@media (hover: hover) { .ev:hover { background: var(--sunken); color: var(--ink); text-decoration: none; } }
.by { gap: 6px; }
.dots { display: none; }
@media (max-width: 760px) {
  .day { min-height: 54px; align-items: center; padding: 5px 0; }
  .ev, .more { display: none; }
  .dots { display: flex; gap: 4px; height: 6px; }
  .dots i { width: 6px; height: 6px; border-radius: 50%; background: hsl(var(--h) 65% 52%); }
}
</style>
