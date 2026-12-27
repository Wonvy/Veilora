<script setup lang="ts">
/** Upright bars, or a line, over time. Each step is a link to the list behind it; an earlier period may stand beside it in gray. */
export interface Column { key: string; label: string; value: number; prev?: number; to: any; title: string; lines: string[]; now?: boolean }
import { computed } from 'vue'
const props = defineProps<{ items: Column[]; show: (n: number) => string; name: string; line?: boolean }>()
const top = computed(() => Math.max(1, ...props.items.flatMap((x) => [x.value, x.prev ?? 0])))
/** Even a single client among hundreds stays visible. */
const height = (n: number) => (n > 0 ? `max(3px, ${(n / top.value) * 100}%)` : '0')
/** A line ends with the month still running; months to come are not zero, only unknown. */
const end = computed(() => { const at = props.items.findIndex((x) => x.now); return at < 0 ? props.items.length - 1 : at })
const path = (of: (x: Column) => number, to: number) => props.items.slice(0, to + 1).map((x, i) => `${((i + 0.5) / props.items.length) * 100},${100 - (of(x) / top.value) * 100}`).join(' ')
const peak = computed(() => props.items.findIndex((x) => x.value === top.value))
</script>
<template>
  <ul class="columns" :class="{ lined: line }" :aria-label="name">
    <li v-if="line" class="lines" aria-hidden="true"><svg viewBox="0 0 100 100" preserveAspectRatio="none"><polyline v-if="items[0]?.prev !== undefined" class="was" :points="path((x) => x.prev ?? 0, items.length - 1)" /><polyline :points="path((x) => x.value, end)" /></svg></li>
    <li v-for="(x, i) in items" :key="x.key" :class="{ now: x.now, late: i >= items.length / 2 }">
      <component :is="x.value ? 'RouterLink' : 'div'" class="slot" :to="x.value ? x.to : undefined" :aria-label="[x.title, ...x.lines].join(' · ')">
        <span v-if="line" class="plot"><i v-if="i <= end" class="dot" :style="{ '--at': x.value / top }"><b v-if="x.value && (i === peak || i === end)" class="num">{{ show(x.value) }}</b></i></span>
        <span v-else class="plot">
          <span v-if="x.prev !== undefined" class="bar prev" :style="{ height: height(x.prev) }" />
          <span class="bar" :style="{ height: height(x.value) }"><b v-if="x.value" class="num" :class="{ peak: x.value === top }">{{ show(x.value) }}</b></span>
        </span>
        <span class="tick num">{{ x.label }}</span>
      </component>
      <span class="tip" aria-hidden="true"><b>{{ x.title }}</b><span v-for="l in x.lines" :key="l" class="num">{{ l }}</span></span>
    </li>
  </ul>
</template>
<style scoped>
.columns { --plot: 190px; position: relative; display: flex; }
li { position: relative; flex: 1 1 0; min-width: 0; display: flex; justify-content: center; }
.slot { width: 100%; display: block; color: inherit; border-radius: var(--r-s); transition: background .15s; text-decoration: none; }
.plot { display: flex; align-items: flex-end; justify-content: center; gap: 2px; position: relative; height: var(--plot); padding-top: 26px; border-bottom: 1px solid var(--line); }
.lines { position: absolute; z-index: 1; inset: 26px 0 auto; height: calc(var(--plot) - 27px); pointer-events: none; }
.lines svg { display: block; width: 100%; height: 100%; overflow: visible; }
polyline { fill: none; stroke: var(--accent); stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; vector-effect: non-scaling-stroke; } .was { stroke: color-mix(in oklab, var(--accent) 32%, var(--bg)); }
.dot { position: absolute; z-index: 2; left: 50%; bottom: calc((100% - 26px) * var(--at)); width: 8px; height: 8px; translate: -50% 50%; border-radius: 50%; background: var(--accent); box-shadow: 0 0 0 2px var(--bg); }
.dot b { position: absolute; left: 50%; bottom: calc(100% + 5px); translate: -50% 0; font: 500 12px/16px var(--display); white-space: nowrap; color: var(--ink); }
.bar { position: relative; flex: 0 1 20px; min-width: 0; border-radius: 4px 4px 0 0; background: var(--accent); transition: height .3s ease-out; }
.prev { flex-basis: 10px; background: color-mix(in oklab, var(--accent) 32%, var(--bg)); }
.bar b { position: absolute; left: 50%; bottom: calc(100% + 3px); translate: -50% 0; font-size: 12px; font-weight: 500; line-height: 16px; white-space: nowrap; color: var(--ink); }
/* Starts at its own bar, clear of a taller one from the year before. */
.prev + .bar b { left: 0; translate: 0; }
.tick { display: block; padding: 6px 0; text-align: center; font-size: 12px; color: var(--muted); white-space: nowrap; }
.now .tick { color: var(--ink); font-weight: 600; }
.tip { position: absolute; z-index: 4; left: 0; bottom: calc(100% - 14px); display: grid; gap: 2px; padding: 9px 13px; border-radius: var(--r); background: var(--surface); box-shadow: var(--lift), 0 0 0 1px var(--line); font-size: 13px; white-space: nowrap; pointer-events: none; opacity: 0; transition: opacity .12s; }
.late .tip { left: auto; right: 0; }
a.slot:active { background: var(--sunken); }
@media (hover: hover) { a.slot:hover { background: var(--hi); text-decoration: none; } li:hover .tip { opacity: 1; } }
li:has(:focus-visible) .tip { opacity: 1; }
/* A sheet of paper is as wide on a phone as anywhere else. */
@media (max-width: 760px) { .columns:not(.sheet *) { --plot: 160px; .bar b:not(.peak) { display: none; } .bar { flex-basis: 12px; } .prev { flex-basis: 6px; } } }
</style>
