<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { api, ApiError } from '../../api'
import { dateTime, errorText, t } from '../../i18n'
import { useAction } from '../../store'
import { checkUpdate, downloadInstaller, formatBytes, installUpdate, loadUpdate, update } from '../../update'

const { busy, run } = useAction()
const error = ref('')
const load = () => loadUpdate().then(() => { error.value = '' }, (e) => { error.value = errorText(e) })
onMounted(load)
const check = async () => { if (await run(checkUpdate) && update.data.found) update.open = true }
const auto = async (on: boolean) => { await run(() => api('PUT', '/api/update', { auto: on }), t('saved')); load() }

const d = computed(() => update.data)
const direct = computed(() => d.value?.can_install && d.value?.error !== 'update_needs_installer')
const canInstaller = computed(() => !direct.value && !!d.value?.can_download_installer)
const active = computed(() => d.value && (d.value.state === 'downloading' || d.value.state === 'installing' || d.value.state === 'ready'))
const indeterminate = computed(() => d.value?.state === 'downloading' && !d.value?.total)
const barWidth = computed(() => (d.value?.state === 'installing' || d.value?.state === 'ready' ? 100 : Math.min(100, Math.max(0, Number(d.value?.progress) || 0))))
const isInstallerMode = computed(() => d.value?.mode === 'installer')
const statusLabel = computed(() => {
  if (d.value?.state === 'downloading') return t(isInstallerMode.value ? 'update.dl_installer' : 'update.dl_package')
  if (d.value?.state === 'installing') return t(isInstallerMode.value ? 'update.launching_installer' : 'update.installing')
  return t('update.ready_installer')
})
const summary = computed(() => String(d.value?.found?.notes ?? '').split('\n').find((x) => x.trim() && !x.startsWith('- ')) ?? '')
const startNow = () => {
  update.open = true
  if (d.value.state === 'idle') run(direct.value ? installUpdate : downloadInstaller)
}
</script>
<template>
  <p v-if="error && !d" class="note bad">{{ error }}</p>
  <div v-if="d" class="upd-stack">
    <section class="upd-card">
      <div class="top-row">
        <div class="id-wrap">
          <div class="app-mark"><img src="/icon.svg" alt="" /></div>
          <div class="meta">
            <div class="ver-line">
              <b>{{ t('update.current', { version: d.version }) }}</b>
              <span v-if="!d.found" class="chip c-green">{{ t('update.latest') }}</span>
              <span v-else class="chip c-blue">{{ t('update.found', { version: d.found.version }) }}</span>
            </div>
            <p v-if="d.checked_at" class="small muted">{{ t('update.checked', { at: dateTime(d.checked_at) }) }}</p>
          </div>
        </div>
        <button class="btn" :class="{ main: !d.found }" :disabled="busy || d.state !== 'idle'" @click="check">{{ t('update.check') }}</button>
      </div>
      <p v-if="d.failed" class="note bad">{{ t('update.failed', { version: d.failed }) }}</p>
      <p v-if="d.error" class="note bad">{{ errorText(new ApiError(d.error)) }}</p>
    </section>

    <section v-if="d.found" class="upd-card found-card">
      <div class="top-row">
        <div class="meta">
          <div class="ver-line">
            <span class="ver-tag num">v{{ d.version }}</span>
            <span class="muted">→</span>
            <span class="ver-tag next num">v{{ d.found.version }}</span>
            <span v-if="d.skipped" class="small muted">{{ t('update.was_skipped') }}</span>
          </div>
          <p v-if="summary" class="small muted sum">{{ summary }}</p>
        </div>
        <div class="acts">
          <button type="button" class="btn" @click="update.open = true">{{ t('update.view') }}</button>
          <button v-if="d.state === 'idle' && (direct || canInstaller)" type="button" class="btn main" :disabled="busy" @click="startNow">{{ t(direct ? 'update.install' : 'update.download_install') }}</button>
          <a v-else-if="d.state === 'idle' && d.page" class="btn main" :href="d.page">{{ t('update.manual') }}</a>
        </div>
      </div>

      <div v-if="active" class="prog-wrap" role="status">
        <div class="prog-head small">
          <span>{{ statusLabel }}</span>
          <b v-if="!indeterminate" class="num">{{ barWidth }}%</b>
        </div>
        <div class="bar-track" :class="{ indet: indeterminate, done: d.state === 'installing' || d.state === 'ready' }">
          <div class="bar-fill" :style="indeterminate ? undefined : { width: `${barWidth}%` }" />
        </div>
        <div class="prog-head small muted num">
          <span v-if="d.total > 0">{{ formatBytes(d.downloaded) }} / {{ formatBytes(d.total) }}</span>
          <span v-else-if="d.downloaded > 0">{{ t('update.downloaded_only', { size: formatBytes(d.downloaded) }) }}</span>
          <span v-else>{{ t('update.connecting') }}</span>
          <span v-if="d.state === 'downloading' && d.speed > 0">{{ formatBytes(d.speed) }}/s</span>
        </div>
      </div>
    </section>

    <label class="upd-card check auto-row">
      <input type="checkbox" :checked="d.auto" @change="auto(($event.target as HTMLInputElement).checked)" />
      <span>{{ t('update.auto') }}<br /><span class="small muted">{{ t('update.auto_note') }}</span></span>
    </label>
  </div>
</template>
<style scoped>
.upd-stack { display: grid; gap: 14px; max-width: 720px; }
.upd-card { display: grid; gap: 12px; padding: 16px 18px; border: 1px solid var(--line); border-radius: var(--r-l); background: var(--surface); }
.top-row { display: flex; align-items: center; justify-content: space-between; gap: 14px; flex-wrap: wrap; }
.id-wrap { display: flex; align-items: center; gap: 12px; min-width: 0; }
.app-mark { flex: none; width: 38px; height: 38px; display: grid; place-items: center; border-radius: var(--r); background: var(--sunken); }
.app-mark img { width: 22px; height: 22px; display: block; }
.meta { display: grid; gap: 4px; min-width: 0; }
.ver-line { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.ver-tag { display: inline-flex; align-items: center; height: 22px; padding: 0 8px; border-radius: var(--r-s); background: var(--sunken); color: var(--muted); font-size: 12.5px; font-weight: 600; }
.ver-tag.next { background: var(--fill); color: var(--on-fill); }
.sum { line-height: 1.5; }
.acts { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.prog-wrap { display: grid; gap: 7px; padding-top: 10px; border-top: 1px solid var(--line); }
.prog-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
.bar-track { position: relative; height: 7px; border-radius: 4px; background: var(--sunken); overflow: hidden; }
.bar-fill { height: 100%; border-radius: 4px; background: var(--accent); transition: width .25s ease-out, background .2s; }
.bar-track.done .bar-fill { background: var(--good); }
.bar-track.indet .bar-fill { position: absolute; width: 38%; animation: indet 1.25s ease-in-out infinite; }
.auto-row { display: flex; align-items: flex-start; gap: 10px; cursor: pointer; }
@keyframes indet { 0% { left: -40%; } 100% { left: 102%; } }
</style>
