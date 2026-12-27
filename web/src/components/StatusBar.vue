<script setup lang="ts">
import { onMounted, onUnmounted } from 'vue'
import { t } from '../i18n'
import { app, isOwner, toast, useAction } from '../store'
import { checkUpdate, loadUpdate, update } from '../update'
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
let timer = 0
onMounted(() => { look(); timer = window.setInterval(look, 600_000); document.addEventListener('visibilitychange', look) })
onUnmounted(() => { clearInterval(timer); document.removeEventListener('visibilitychange', look); update.open = false })
</script>
<template>
  <footer class="status">
    <img src="/icon.svg" alt="" /><button v-if="isOwner()" class="version" :disabled="busy" :title="t('update.check')" @click="check">Veilora <span class="num">v{{ app.version }}</span></button><template v-else><span>Veilora</span><span class="num">v{{ app.version }}</span></template>
    <template v-if="update.data?.found">
      <button v-if="update.data.state !== 'idle'" @click="update.open = true">{{ update.data.state === 'downloading' ? t('update.downloading', { n: update.data.progress }) : t('update.busy') }}</button>
      <button v-else-if="app.update" class="new" @click="update.open = true">{{ t('update.found', { version: app.update }) }}</button>
    </template>
  </footer>
</template>
<style scoped>
.status { grid-column: 1 / -1; position: sticky; bottom: 0; z-index: 6; height: var(--status); display: flex; align-items: center; gap: 7px; padding: 0 20px env(safe-area-inset-bottom); background: var(--bg); color: var(--muted); font-size: 12px; white-space: nowrap; }
.status img { width: 16px; height: 16px; display: block; }
button { display: inline-flex; align-items: center; gap: 6px; height: 22px; margin-left: 8px; padding: 0 10px; border: 0; border-radius: 11px; background: var(--hi); box-shadow: var(--rest); color: var(--ink); transition: box-shadow .18s, color .18s; }
button:hover { color: var(--accent); box-shadow: var(--raise); }
button:active { box-shadow: none; }
.version { gap: 7px; margin-left: -6px; padding: 0 6px; background: none; box-shadow: none; color: inherit; }
.version:hover { background: var(--hi); box-shadow: none; }
.version:disabled { opacity: .5; }
.new::before { content: ''; width: 6px; height: 6px; border-radius: 50%; background: hsl(350 60% 50%); }
[data-touch] .status { font-size: 14px; }
[data-touch] button { height: 36px; border-radius: 18px; padding: 0 16px; } [data-touch] .version { margin-left: -8px; padding: 0 8px; }
@media (max-width: 760px) { .status { display: none; } }
</style>
