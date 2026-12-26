<script setup lang="ts">
import { t } from '../i18n'
import { toast } from '../store'
import Icon from './Icon.vue'
const props = defineProps<{ text: string }>()
/** Browsers offer the clipboard only on https or this computer; over the shop network the old way is all there is. */
async function copy() {
  try { await navigator.clipboard.writeText(props.text) } catch {
    const box = document.createElement('textarea'), before = document.activeElement as HTMLElement | null
    box.value = props.text
    box.style.cssText = 'position:fixed;opacity:0'
    document.body.append(box)
    box.select()
    const ok = document.execCommand('copy')
    box.remove()
    before?.focus()
    if (!ok) return toast(props.text)
  }
  toast(t('copied'))
}
</script>
<template><button type="button" class="btn bare copy" :title="t('copy')" :aria-label="t('copy')" @click="copy"><Icon name="copy" /></button></template>
<style scoped>.copy:not([data-touch] *) { min-height: 0; padding: 2px 4px; } .copy { vertical-align: middle; } .copy :deep(svg) { width: 16px; height: 16px; }</style>
