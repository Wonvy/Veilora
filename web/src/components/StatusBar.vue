<script setup lang="ts">
import { onMounted, onUnmounted } from 'vue'
import { t } from '../i18n'
import { app, isOwner } from '../store'
import { loadUpdate, update } from '../update'
// The window often stays open for days, so it asks again now and then. Only the owner can update.
const look = () => { if (isOwner() && document.visibilityState === 'visible') loadUpdate().catch(() => {}) }
let timer = 0
onMounted(() => { look(); timer = window.setInterval(look, 600_000); document.addEventListener('visibilitychange', look) })
onUnmounted(() => { clearInterval(timer); document.removeEventListener('visibilitychange', look); update.open = false })
</script>
<template>
  <footer class="status">
    <img src="/icon.svg" alt="" /><span>Veilora</span><span class="num">v{{ app.version }}</span>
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
.new::before { content: ''; width: 6px; height: 6px; border-radius: 50%; background: hsl(350 60% 50%); }
[data-touch] .status { font-size: 14px; }
[data-touch] button { height: 36px; border-radius: 18px; padding: 0 16px; }
@media (max-width: 760px) { .status { display: none; } }
</style>
