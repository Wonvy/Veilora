<script setup lang="ts">
import { computed } from 'vue'
import { ApiError } from '../api'
import { errorText, t } from '../i18n'
import { useAction } from '../store'
import { downloadInstaller, formatBytes, installUpdate, skipUpdate, update } from '../update'
import Modal from './Modal.vue'

const { busy, run } = useAction()
const d = computed(() => update.data)
const close = () => (update.open = false)
const skip = async () => { if (await run(skipUpdate, t('update.skipped', { version: d.value.found.version }))) close() }
const lines = computed(() =>
  String(d.value.found.notes)
    .split('\n')
    .filter((x) => x.trim())
    .map((x) => (x.startsWith('- ') ? { li: true, text: x.slice(2) } : { li: false, text: x })),
)
const direct = computed(() => d.value.can_install && d.value.error !== 'update_needs_installer')
const canInstaller = computed(() => !direct.value && !!d.value.can_download_installer)
const active = computed(() => d.value.state === 'downloading' || d.value.state === 'installing' || d.value.state === 'ready')
const indeterminate = computed(() => d.value.state === 'downloading' && !d.value.total)
const barWidth = computed(() => (d.value.state === 'installing' || d.value.state === 'ready' ? 100 : Math.min(100, Math.max(0, Number(d.value.progress) || 0))))
const isInstallerMode = computed(() => d.value.mode === 'installer')
const statusLabel = computed(() => {
  if (d.value.state === 'downloading') return t(isInstallerMode.value ? 'update.dl_installer' : 'update.dl_package')
  if (d.value.state === 'installing') return t(isInstallerMode.value ? 'update.launching_installer' : 'update.installing')
  return t('update.ready_installer')
})
const sizeText = computed(() => {
  if (d.value.total > 0) return `${formatBytes(d.value.downloaded)} / ${formatBytes(d.value.total)}`
  if (d.value.downloaded > 0) return t('update.downloaded_only', { size: formatBytes(d.value.downloaded) })
  return t('update.connecting')
})
</script>
<template>
  <Modal :title="t('update.found', { version: d.found.version })" @close="close">
    <div class="stack upd-body">
      <div class="hero">
        <div class="app-mark"><img src="/icon.svg" alt="" /></div>
        <div class="hero-meta">
          <div class="ver-row">
            <span class="ver-tag num">v{{ d.version }}</span>
            <svg class="ver-arr" viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 8h10M9.5 4.5 13 8l-3.5 3.5" /></svg>
            <span class="ver-tag next num">v{{ d.found.version }}</span>
          </div>
          <p class="small muted">{{ t(direct ? 'update.mode_direct' : canInstaller ? 'update.mode_installer' : 'update.mode_manual') }}</p>
        </div>
      </div>

      <div v-if="active" class="prog-card" role="status" aria-live="polite">
        <div class="prog-head">
          <span class="prog-title">
            <span v-if="d.state === 'ready'" class="done-ico" aria-hidden="true">✓</span>
            <span v-else class="spin" aria-hidden="true" />
            <span>{{ statusLabel }}</span>
          </span>
          <b v-if="!indeterminate" class="pct num">{{ barWidth }}%</b>
        </div>
        <div class="bar-track" :class="{ indet: indeterminate, done: d.state === 'installing' || d.state === 'ready' }">
          <div class="bar-fill" :style="indeterminate ? undefined : { width: `${barWidth}%` }" />
        </div>
        <div class="prog-meta small muted">
          <span class="num">{{ sizeText }}</span>
          <span v-if="d.state === 'downloading' && d.speed > 0" class="num">{{ formatBytes(d.speed) }}/s</span>
          <span v-else-if="d.state === 'installing' && d.mode === 'installer'">{{ t('update.auto_relaunch') }}</span>
          <span v-else-if="d.state === 'ready'">{{ t('update.ready_note') }}</span>
        </div>
      </div>

      <p v-if="d.error" class="note bad">{{ errorText(new ApiError(d.error)) }}</p>

      <div v-if="lines.length" class="notes-card">
        <p class="notes-lbl">{{ t('update.whats_new') }}</p>
        <div class="notes">
          <p v-for="(x, i) in lines" :key="i" :class="{ li: x.li }">{{ x.text }}</p>
        </div>
      </div>

      <p v-if="d.state === 'idle'" class="small muted foot-note">{{ t(direct ? 'update.ask' : canInstaller ? 'update.installer_ask' : 'update.manual_note') }}</p>
    </div>

    <template #footer>
      <template v-if="d.state === 'idle'">
        <button v-if="!d.skipped" type="button" class="btn bare skip" :disabled="busy" @click="skip">{{ t('update.skip') }}</button>
        <button type="button" class="btn" @click="close">{{ t('update.later') }}</button>
        <a v-if="canInstaller && d.page" class="btn bare" :href="d.page">{{ t('update.browser_dl') }}</a>
        <button v-if="direct" type="button" class="btn main" :disabled="busy" @click="run(installUpdate)">{{ t('update.install') }}</button>
        <button v-else-if="canInstaller" type="button" class="btn main" :disabled="busy" @click="run(downloadInstaller)">{{ t('update.download_install') }}</button>
        <a v-else-if="d.page" class="btn main" :href="d.page">{{ t('update.manual') }}</a>
      </template>
      <template v-else-if="d.state === 'downloading'">
        <span class="bg-hint small muted">{{ t('update.bg_hint') }}</span>
        <button type="button" class="btn" @click="close">{{ t('update.background') }}</button>
      </template>
      <template v-else-if="d.state === 'installing'">
        <span class="bg-hint small muted">{{ t(isInstallerMode ? 'update.installer_wait' : 'update.installing') }}</span>
        <button type="button" class="btn" @click="close">{{ t('close') }}</button>
      </template>
      <template v-else-if="d.state === 'ready'">
        <button type="button" class="btn" @click="close">{{ t('close') }}</button>
        <button type="button" class="btn main" :disabled="busy" @click="run(downloadInstaller)">{{ t('update.reopen_installer') }}</button>
      </template>
    </template>
  </Modal>
</template>
<style scoped>
.upd-body { gap: 14px; }
.hero { display: flex; align-items: center; gap: 12px; padding: 12px 14px; border: 1px solid var(--line); border-radius: var(--r); background: color-mix(in oklab, var(--sunken) 50%, var(--surface)); }
.app-mark { flex: none; width: 40px; height: 40px; display: grid; place-items: center; border-radius: var(--r); background: var(--surface); box-shadow: var(--rest); }
.app-mark img { width: 24px; height: 24px; display: block; }
.hero-meta { display: grid; gap: 3px; min-width: 0; }
.ver-row { display: flex; align-items: center; gap: 7px; flex-wrap: wrap; }
.ver-tag { display: inline-flex; align-items: center; height: 22px; padding: 0 8px; border-radius: var(--r-s); background: var(--sunken); color: var(--muted); font-size: 12.5px; font-weight: 600; }
.ver-tag.next { background: var(--fill); color: var(--on-fill); }
.ver-arr { color: var(--muted); flex: none; }
.prog-card { display: grid; gap: 9px; padding: 12px 14px; border: 1px solid var(--line); border-radius: var(--r); background: color-mix(in oklab, var(--sunken) 40%, var(--surface)); }
.prog-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; font-size: 13.5px; }
.prog-title { display: inline-flex; align-items: center; gap: 8px; font-weight: 500; color: var(--ink); min-width: 0; }
.pct { font-size: 13.5px; color: var(--ink); }
.spin { width: 14px; height: 14px; flex: none; border-radius: 50%; border: 2px solid color-mix(in oklab, var(--muted) 30%, transparent); border-top-color: var(--accent); animation: spin .75s linear infinite; }
.done-ico { width: 16px; height: 16px; flex: none; display: grid; place-items: center; border-radius: 50%; background: var(--good); color: #fff; font-size: 11px; font-weight: 700; }
.bar-track { position: relative; height: 8px; border-radius: 4px; background: var(--sunken); overflow: hidden; }
.bar-fill { height: 100%; border-radius: 4px; background: var(--accent); transition: width .25s ease-out, background .2s; }
.bar-track.done .bar-fill { background: var(--good); }
.bar-track.indet .bar-fill { position: absolute; width: 38%; animation: indet 1.25s ease-in-out infinite; }
.prog-meta { display: flex; align-items: center; justify-content: space-between; gap: 10px; font-size: 12.5px; }
.notes-card { display: grid; gap: 8px; padding: 12px 14px; border: 1px solid var(--line); border-radius: var(--r); background: var(--surface); }
.notes-lbl { font-size: 12px; font-weight: 600; color: var(--muted); letter-spacing: .02em; }
.notes { display: grid; gap: 7px; max-height: 230px; overflow-y: auto; scrollbar-width: thin; padding-right: 4px; font-size: 13.5px; line-height: 1.6; overflow-wrap: anywhere; }
.li { position: relative; padding-left: 15px; }
.li::before { content: ''; position: absolute; left: 3px; top: .68em; width: 4.5px; height: 4.5px; border-radius: 50%; background: var(--muted); opacity: .75; }
.foot-note { line-height: 1.55; }
.skip, .bg-hint { margin-right: auto; }
.skip { margin-left: -8px; }
@keyframes spin { to { rotate: 360deg; } }
@keyframes indet { 0% { left: -40%; } 100% { left: 102%; } }
</style>
