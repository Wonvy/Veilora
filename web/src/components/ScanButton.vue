<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { get } from '../api'
import { errorText, t } from '../i18n'
import Icon from './Icon.vue'
import Qr from './Qr.vue'
const router = useRouter()
const el = ref<HTMLElement>(), open = ref(false), error = ref('')
const data = ref<{ lan: string[]; remote: string } | null>(null)
let pinned = false, timer = 0
async function show() {
  clearTimeout(timer)
  if (open.value) return
  open.value = true
  // The addresses change with the network, so they are read again each time.
  try { data.value = await get('/api/lan'); error.value = '' } catch (e) { error.value = errorText(e) }
}
const hide = () => { clearTimeout(timer); open.value = pinned = false }
const enter = (e: PointerEvent) => { if (e.pointerType === 'mouse') show() }
// A moment's grace, so the pointer can travel from the button to the code.
const leave = (e: PointerEvent) => { if (e.pointerType === 'mouse' && !pinned) { clearTimeout(timer); timer = window.setTimeout(hide, 250) } }
const press = () => { if (pinned) hide(); else { pinned = true; show() } }
const outside = (e: Event) => { if (open.value && !el.value?.contains(e.target as Node)) hide() }
const key = (e: KeyboardEvent) => { if (e.key === 'Escape') hide() }
const off = router.afterEach(hide)
onMounted(() => { document.addEventListener('pointerdown', outside); document.addEventListener('keydown', key) })
onUnmounted(() => { off(); clearTimeout(timer); document.removeEventListener('pointerdown', outside); document.removeEventListener('keydown', key) })
</script>
<template>
  <div ref="el" class="scan" @pointerenter="enter" @pointerleave="leave">
    <button class="btn icon-only" :data-tip="t('status.tip_scan')" :aria-label="t('scan.open')" :aria-expanded="open" @click="press"><Icon name="qr" /></button>
    <div v-if="open" class="pop">
      <p v-if="error" class="bad">{{ error }}</p>
      <div v-else-if="data" class="codes">
        <section><h2>{{ t('access.lan') }}</h2><p class="small muted">{{ t(data.lan.length ? 'access.lan_note' : 'access.no_lan') }}</p><Qr v-if="data.lan.length" :url="data.lan[0]" /></section>
        <section v-if="data.remote"><h2>{{ t('access.remote') }}</h2><p class="small muted">{{ t('scan.remote_note') }}</p><Qr :url="data.remote" /></section>
      </div>
      <RouterLink to="/settings/access" class="btn bare">{{ t('scan.more') }}</RouterLink>
    </div>
  </div>
</template>
<style scoped>
.scan { position: relative; margin-left: auto; }
.icon-only { width: 36px; height: 36px; padding: 0; }
[data-touch] .icon-only { width: 44px; height: 44px; }
.pop { position: absolute; right: 0; top: calc(100% + 8px); z-index: 7; width: max-content; max-width: min(620px, calc(100vw - 24px)); max-height: calc(100dvh - 90px); overflow-y: auto; padding: 20px 22px 10px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--lift); text-align: center; }
/* Bridges the gap below the button for the pointer. */
.scan:has(.pop)::after { content: ''; position: absolute; inset: 100% 0 auto; height: 10px; }
.codes { display: flex; flex-wrap: wrap; justify-content: center; gap: 24px 28px; }
section { width: 250px; display: grid; gap: 6px; align-content: start; }
.pop > .btn { margin-top: 6px; }
@media (max-width: 760px) { .scan { position: static; } .pop { right: 12px; top: calc(100% + 4px); } }
</style>
