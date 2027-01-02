<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import Icon from './Icon.vue'
import Modal from './Modal.vue'
import { t } from '../i18n'
import { pageStatus } from '../status'
import { app, isOwner, toast, useAction } from '../store'
import { checkUpdate, loadUpdate, update } from '../update'

const route = useRoute()
// The window often stays open for days, so it asks again now and then. Only the owner can update.
const look = () => { if (isOwner() && document.visibilityState === 'visible') loadUpdate().catch(() => {}) }
const { busy, run } = useAction()
/** The version number is where people look for updates, so it asks for one right away. */
async function check() {
  if (update.data && update.data.state !== 'idle') { update.open = true; return }
  if (!(await run(checkUpdate))) return
  if (update.data.found) update.open = true
  else toast(t('update.latest'))
}

const hoverTip = ref('')
const shortcuts = ref(false)
const shownText = computed(() => hoverTip.value || pageStatus.value || t('status.ready'))
const isHovering = computed(() => !!hoverTip.value)

function tipFor(target: EventTarget | null): string {
  let el = target instanceof Element ? target : null
  while (el) {
    const dt = el.getAttribute('data-tip')
    if (dt?.trim()) return dt.trim()
    const ttl = el.getAttribute('title')
    if (ttl?.trim()) return ttl.trim()
    if (el.matches('button, a, input, select, [role="tab"], [role="separator"]')) {
      const al = el.getAttribute('aria-label')
      if (al?.trim()) return al.trim()
    }
    el = el.parentElement
  }
  return ''
}

const onOver = (e: PointerEvent) => { hoverTip.value = tipFor(e.target) }
const onOut = (e: PointerEvent) => { if (!e.relatedTarget) hoverTip.value = '' }
const onFocus = (e: FocusEvent) => { const s = tipFor(e.target); if (s) hoverTip.value = s }
const onBlur = () => { hoverTip.value = '' }

watch(() => route.path, () => { hoverTip.value = '' })

let timer = 0
onMounted(() => {
  look()
  timer = window.setInterval(look, 600_000)
  document.addEventListener('visibilitychange', look)
  document.addEventListener('pointerover', onOver, { passive: true })
  document.addEventListener('pointerout', onOut, { passive: true })
  document.addEventListener('focusin', onFocus)
  document.addEventListener('focusout', onBlur)
})
onUnmounted(() => {
  clearInterval(timer)
  document.removeEventListener('visibilitychange', look)
  document.removeEventListener('pointerover', onOver)
  document.removeEventListener('pointerout', onOut)
  document.removeEventListener('focusin', onFocus)
  document.removeEventListener('focusout', onBlur)
  update.open = false
})

const KEYS = [
  ['status.key_space', 'status.k_preview'],
  ['↑ / ↓', 'status.k_step'],
  ['Esc', 'status.k_close'],
  ['status.key_drag', 'status.k_col_drag'],
  ['status.key_rclick', 'status.k_col_menu'],
  ['status.key_click', 'status.k_phone'],
  ['status.key_sidebar', 'status.k_nav_sort'],
] as const
</script>
<template>
  <footer class="status">
    <div class="s-left">
      <img src="/icon.svg" alt="" />
      <button v-if="isOwner()" class="version" :disabled="busy" :data-tip="t('update.check')" @click="check">Veilora <span class="num">v{{ app.version }}</span></button>
      <template v-else><span>Veilora</span><span class="num">v{{ app.version }}</span></template>
      <template v-if="update.data?.found">
        <button v-if="update.data.state !== 'idle'" class="upd" @click="update.open = true">{{ update.data.state === 'downloading' ? t('update.downloading', { n: update.data.progress }) : t('update.busy') }}</button>
        <button v-else-if="app.update" class="upd new" @click="update.open = true">{{ t('update.found', { version: app.update }) }}</button>
      </template>
    </div>
    <div class="s-right">
      <div class="s-msg" :class="{ live: isHovering }" aria-live="polite">
        <i class="s-dot" aria-hidden="true" />
        <span class="s-text">{{ shownText }}</span>
      </div>
      <div class="s-tools">
        <button type="button" class="s-act" :data-tip="t('status.shortcuts_tip')" @click="shortcuts = true">
          <svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="1.5" y="3.5" width="13" height="9" rx="1.8" /><path d="M4.2 6.5h.8M7.1 6.5h.8M10 6.5h.8M4.5 9.5h7" /></svg>
          <span>{{ t('status.shortcuts') }}</span>
        </button>
        <RouterLink to="/help" class="s-act" :data-tip="t('status.help_tip')">
          <Icon name="help" />
          <span>{{ t('nav.help') }}</span>
        </RouterLink>
      </div>
    </div>
  </footer>
  <Modal v-if="shortcuts" slim :title="t('status.shortcuts_title')" @close="shortcuts = false">
    <ul class="klist">
      <li v-for="[k, desc] in KEYS" :key="desc">
        <kbd>{{ k.startsWith('status.') ? t(k) : k }}</kbd>
        <span>{{ t(desc) }}</span>
      </li>
    </ul>
    <template #footer>
      <RouterLink to="/help" class="btn bare" @click="shortcuts = false">{{ t('nav.help') }}</RouterLink>
      <button type="button" class="btn main" @click="shortcuts = false">{{ t('close') }}</button>
    </template>
  </Modal>
</template>
<style scoped>
.status { grid-column: 1 / -1; position: sticky; bottom: 0; z-index: 6; height: var(--status); display: flex; align-items: stretch; border-top: 1px solid var(--line); background: var(--bg); color: var(--muted); font-size: 12px; white-space: nowrap; }
.s-left { flex: none; width: var(--menu); display: flex; align-items: center; gap: 7px; padding: 0 14px 0 18px; border-right: 1px solid var(--line); overflow: hidden; }
.s-left img { width: 15px; height: 15px; flex: none; display: block; }
.s-right { flex: 1; min-width: 0; display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 0 24px 0 28px; }
.s-msg { flex: 1; min-width: 0; display: flex; align-items: center; gap: 8px; }
.s-dot { flex: none; width: 6px; height: 6px; border-radius: 50%; background: color-mix(in oklab, var(--muted) 45%, transparent); transition: background .15s; }
.s-msg.live .s-dot { background: var(--accent); }
.s-text { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted); transition: color .12s; }
.s-msg.live .s-text { color: var(--ink); }
.s-tools { flex: none; display: flex; align-items: center; gap: 2px; }
.s-act { display: inline-flex; align-items: center; gap: 5px; height: 22px; padding: 0 8px; border: 0; border-radius: var(--r-s); background: none; color: var(--muted); font-size: 12px; text-decoration: none; transition: background .15s, color .15s; }
.s-act svg { width: 13px; height: 13px; flex: none; }
.s-act:hover { background: var(--sunken); color: var(--ink); text-decoration: none; }
.upd { display: inline-flex; align-items: center; gap: 6px; height: 22px; margin-left: auto; padding: 0 8px; border: 0; border-radius: var(--r-s); background: var(--hi); box-shadow: var(--rest); color: var(--ink); transition: box-shadow .18s, color .18s; }
.upd:hover { color: var(--accent); box-shadow: var(--raise); }
.upd:active { box-shadow: none; }
.version { display: inline-flex; align-items: center; gap: 6px; height: 22px; margin-left: -6px; padding: 0 6px; border: 0; border-radius: var(--r-s); background: none; color: inherit; transition: background .15s, color .15s; }
.version:hover { background: var(--sunken); color: var(--ink); }
.version:disabled { opacity: .5; }
.new::before { content: ''; width: 6px; height: 6px; border-radius: 50%; background: hsl(350 60% 50%); }
.klist { display: grid; gap: 10px; }
.klist li { display: flex; align-items: center; justify-content: space-between; gap: 16px; font-size: 13.5px; }
.klist kbd { flex: none; min-width: 72px; text-align: center; padding: 2px 8px; border-radius: var(--r-s); background: var(--sunken); box-shadow: inset 0 0 0 1px var(--line); color: var(--ink); font: 500 12px/1.6 var(--display); }
.klist span { color: var(--muted); text-align: right; }
[data-touch] .status { font-size: 13.5px; padding-bottom: env(safe-area-inset-bottom); }
[data-touch] .upd, [data-touch] .version, [data-touch] .s-act { height: 32px; padding: 0 10px; }
@media (min-width: 761px) and (max-width: 1100px) { [data-touch] .s-left { width: auto; } }
@media (max-width: 760px) { .status { display: none; } }
</style>
