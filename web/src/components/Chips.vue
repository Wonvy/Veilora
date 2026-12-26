<script setup lang="ts">
import { t } from '../i18n'
import { label } from '../store'
defineProps<{ stage?: string | null; category?: number | null; tags?: number[] }>()
</script>
<template>
  <span class="chips">
    <span v-if="stage" class="chip" :class="`s-${stage}`">{{ t(`stage.${stage}`) }}</span>
    <span v-if="label(category ?? null)" class="chip" :class="`c-${label(category!)!.color}`">{{ label(category!)!.name }}</span>
    <template v-for="id in tags" :key="id"><span v-if="label(id)" class="chip" :class="`c-${label(id)!.color}`">#{{ label(id)!.name }}</span></template>
  </span>
</template>
<style scoped>.chips { display: inline-flex; flex-wrap: wrap; gap: 4px; min-width: 0; }</style>
