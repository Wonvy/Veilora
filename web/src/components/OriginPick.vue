<script setup lang="ts">
/** Under a name being typed: the same name found elsewhere, to be taken over with one tap, and afterwards where it came from. */
import { onUnmounted, ref, watch } from 'vue'
import { date, t } from '../i18n'
import { findOrigins, originLabel, type Kind, type Origin } from '../origins'
import Icon from './Icon.vue'
import Mark from './Mark.vue'
const props = defineProps<{ modelValue: Origin | null; q: string; kinds: Kind[] }>()
const emit = defineEmits<{ 'update:modelValue': [v: Origin | null] }>()
const found = ref<Origin[]>([])
let timer = 0, n = 0
const stop = () => { clearTimeout(timer); n++ }
watch(() => [props.q, props.modelValue], () => {
  stop()
  if (props.modelValue || !props.q.trim()) { found.value = []; return }
  const mine = n
  timer = window.setTimeout(async () => { const r = await findOrigins(props.q, props.kinds, 4).catch(() => []); if (mine === n) found.value = r }, 250)
})
onUnmounted(stop)
</script>
<template>
  <p v-if="modelValue" class="from small muted"><span>{{ t('origin.from', { from: originLabel(modelValue) }) }}</span><button type="button" class="btn bare" :aria-label="t('remove')" @click="emit('update:modelValue', null)"><Icon name="close" /></button></p>
  <ul v-else-if="found.length" class="found"><li v-for="o in found" :key="o.kind + o.id"><button type="button" @click="emit('update:modelValue', o)"><Mark :text="o.name" :q="q" :span="o.span" /><span class="small muted">{{ [originLabel(o), o.phone, o.wedding_date && `${t('f.wedding_date')} ${date(o.wedding_date)}`].filter(Boolean).join(' · ') }}</span></button></li></ul>
</template>
<style scoped>
.from { display: flex; align-items: center; gap: 4px; margin-top: 4px; } .from .btn { min-height: 28px; padding: 2px 6px; } .from svg { width: 14px; height: 14px; }
.found { margin-top: 4px; } .found button { display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 10px; width: 100%; padding: 7px 11px; border: 0; border-radius: var(--r-s); background: none; text-align: left; }
.found button:is(:hover, :focus-visible) { background: var(--sunken); } [data-touch] .found button { min-height: 44px; }
</style>
