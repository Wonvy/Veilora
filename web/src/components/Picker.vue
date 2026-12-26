<script setup lang="ts">
import { ref, watch } from 'vue'
import { get } from '../api'
import { date, errorText, t } from '../i18n'
import Icon from './Icon.vue'
import Mark from './Mark.vue'

interface Hit { id: number; name: string; phone: string; wedding_date: string | null; span?: [number, number] }
const props = defineProps<{ modelValue: { id: number; name: string } | null; exclude?: number; mine?: boolean }>()
const emit = defineEmits<{ 'update:modelValue': [v: { id: number; name: string } | null] }>()
const q = ref(''), hits = ref<Hit[]>([]), searched = ref(''), error = ref(''), at = ref(0)
let timer = 0, n = 0
watch(q, (v) => {
  clearTimeout(timer)
  const mine = ++n
  if (!v.trim()) { hits.value = []; searched.value = ''; return }
  timer = window.setTimeout(async () => {
    try {
      const r = await get<Hit[]>(`/api/customers/lookup?q=${encodeURIComponent(v)}${props.mine ? '&mine=1' : ''}`)
      if (mine !== n) return
      hits.value = r.filter((h) => h.id !== props.exclude)
      searched.value = v
      error.value = ''
      at.value = 0
    } catch (e) { if (mine === n) error.value = errorText(e) }
  }, 180)
})
const pick = (h?: Hit) => { if (h) { emit('update:modelValue', h); q.value = '' } }
</script>
<template>
  <div v-if="modelValue" class="picked"><span class="grow">{{ modelValue.name }}</span>
    <button type="button" class="btn bare" :aria-label="t('remove')" @click="emit('update:modelValue', null)"><Icon name="close" /></button></div>
  <div v-else class="wrap">
    <input v-model="q" class="input" type="search" autocomplete="off" :placeholder="t('picker.hint')" @keydown.enter.prevent="pick(hits[at])"
      @keydown.down.prevent="at = Math.min(at + 1, hits.length - 1)" @keydown.up.prevent="at = Math.max(at - 1, 0)" />
    <ul v-if="hits.length" class="hits">
      <li v-for="(h, i) in hits" :key="h.id"><button type="button" class="item" :class="{ at: i === at }" @click="pick(h)"><b class="grow"><Mark :text="h.name" :q="searched" :span="h.span" /></b><span class="muted small num"><Mark :text="h.phone || date(h.wedding_date)" :q="h.phone ? searched : ''" /></span></button></li>
    </ul>
    <p v-else-if="error" class="small bad">{{ error }}</p>
    <p v-else-if="searched" class="small muted">{{ t('picker.none') }}</p>
  </div>
</template>
<style scoped>
.picked { display: flex; align-items: center; background: var(--sunken); border-radius: var(--r); padding-left: 11px; min-height: 38px; }
.hits { box-shadow: 0 6px 24px #0002; border-radius: var(--r); margin-top: 4px; max-height: 220px; overflow: auto; }
.at { background: var(--sunken); }
p { margin-top: 6px; }
</style>
