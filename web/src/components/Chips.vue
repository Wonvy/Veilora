<script setup lang="ts">
import { label, stageColor, stageName } from '../store'
defineProps<{ stage?: string | null; tags?: number[] }>()
</script>
<template>
  <span class="chips">
    <span v-if="stage" class="chip" :class="`c-${stageColor(stage)}`">{{ stageName(stage) }}</span>
    <template v-for="id in tags" :key="id"><span v-if="label(id)" class="chip" :class="`c-${label(id)!.color}`">#{{ label(id)!.name }}</span></template>
  </span>
</template>
<style scoped>.chips { display: inline-flex; flex-wrap: wrap; gap: 4px; min-width: 0; }</style>
