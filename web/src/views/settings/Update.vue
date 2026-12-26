<script setup lang="ts">
import { onUnmounted } from 'vue'
import { api, ApiError, get, post } from '../../api'
import { dateTime, errorText, t } from '../../i18n'
import { app, ask, useAction, useLoad } from '../../store'
const { data, error, load } = useLoad(() => get('/api/update'))
const { busy, run } = useAction()
let before = '', poll = 0
onUnmounted(() => clearInterval(poll))
const check = async () => { if (await run(() => post('/api/update/check'))) { await load(); app.update = data.value?.found?.version } }
const auto = async (on: boolean) => { await run(() => api('PUT', '/api/update', { auto: on }), t('saved')); load() }
async function install() {
  if (!(await ask(t('update.ask'), t('update.install')))) return
  before = data.value.version
  if (!(await run(() => post('/api/update/install')))) return
  await load()
  poll = window.setInterval(async () => {
    // The server is away while it restarts, so errors here are expected.
    const x = await get('/api/update').catch(() => null)
    if (!x) return
    if (x.version !== before || x.failed) return location.reload()
    data.value = x
    if (x.state === 'idle') clearInterval(poll)
  }, 1500)
}
const why = (code: string) => errorText(new ApiError(code))
</script>
<template>
  <p v-if="error && !poll" class="note bad">{{ error }}</p>
  <template v-if="data">
    <section class="panel stack"><div class="row between"><div><b>{{ t('update.current', { version: data.version }) }}</b><p v-if="data.checked_at" class="small muted">{{ t('update.checked', { at: dateTime(data.checked_at) }) }}<template v-if="!data.found"> · {{ t('update.latest') }}</template></p></div>
      <button class="btn" :class="{ main: !data.found }" :disabled="busy || data.state !== 'idle'" @click="check">{{ t('update.check') }}</button></div>
      <p v-if="data.failed" class="note bad">{{ t('update.failed', { version: data.failed }) }}</p><p v-if="data.error" class="note bad">{{ why(data.error) }}</p></section>
    <section v-if="data.found" class="panel stack"><h2>{{ t('update.found', { version: data.found.version }) }}</h2><p v-if="data.found.notes" class="notes">{{ data.found.notes }}</p>
      <template v-if="data.can_install && data.error !== 'update_needs_installer'"><p v-if="data.state === 'downloading'">{{ t('update.downloading', { n: data.progress }) }}</p><p v-else-if="data.state === 'installing'">{{ t('update.installing') }}</p>
        <div v-else><button class="btn main" :disabled="busy" @click="install">{{ t('update.install') }}</button></div></template>
      <template v-else><p class="small muted">{{ t('update.manual_note') }}</p><div v-if="data.found && data.page"><a class="btn main" :href="data.page" target="_blank" rel="noopener">{{ t('update.manual') }}</a></div></template></section>
    <label class="panel check"><input type="checkbox" :checked="data.auto" @change="auto(($event.target as HTMLInputElement).checked)" /><span>{{ t('update.auto') }}<br /><span class="small muted">{{ t('update.auto_note') }}</span></span></label>
  </template>
</template>
<style scoped>.notes { white-space: pre-wrap; }</style>
