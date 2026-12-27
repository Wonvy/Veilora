<script setup lang="ts">
/** Lying bars for comparing groups. Each row is a link to the list behind it. */
import { computed } from 'vue'
const props = defineProps<{ items: { key: string; label: string; value: number; note?: string; dot?: string; to: any }[]; name: string }>()
const top = computed(() => Math.max(1, ...props.items.map((x) => x.value)))
</script>
<template>
  <ul class="bars" :aria-label="name"><li v-for="x in items" :key="x.key">
    <component :is="x.value ? 'RouterLink' : 'div'" class="line" :to="x.value ? x.to : undefined">
      <span class="name"><span v-if="x.dot" class="chip" :class="x.dot">{{ x.label }}</span><template v-else>{{ x.label }}</template></span>
      <span class="track"><span class="bar" :style="{ width: x.value ? `max(3px, ${(x.value / top) * 100}%)` : '0' }" /></span>
      <b class="num">{{ x.value }}</b><span v-if="x.note !== undefined" class="note-text small muted num">{{ x.note }}</span>
    </component></li></ul>
</template>
<style scoped>
.line { display: flex; align-items: center; gap: 12px; min-height: 38px; margin: 0 -10px; padding: 4px 10px; border-radius: var(--r-s); color: inherit; transition: background .15s, box-shadow .15s; }
a.line:active { background: var(--sunken); }
@media (hover: hover) { a.line:hover { background: var(--hi); box-shadow: var(--rest); text-decoration: none; } }
.name { flex: 0 0 96px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.name .chip { font-size: inherit; color: inherit; }
.track { flex: 1; min-width: 0; } .bar { display: block; height: 14px; border-radius: 0 4px 4px 0; background: var(--accent); transition: width .3s ease-out; }
b { min-width: 28px; text-align: right; font-weight: 600; }
.note-text { min-width: 84px; text-align: right; white-space: nowrap; }
[data-touch] .line { min-height: 46px; }
</style>
