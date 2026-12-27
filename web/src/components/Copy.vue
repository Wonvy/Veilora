<script setup lang="ts">
import { t } from '../i18n'
import { copy } from '../copy'
import Icon from './Icon.vue'
defineProps<{ text: string }>()
</script>
<template><button type="button" class="btn bare copy" :title="t('copy')" :aria-label="t('copy')" @click="copy(text)"><Icon name="copy" /></button></template>
<style scoped>.copy:not([data-touch] *) { min-height: 0; padding: 2px 4px; } .copy { vertical-align: middle; } .copy :deep(svg) { width: 16px; height: 16px; }</style>
