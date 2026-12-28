<script setup lang="ts">
import { reactive } from 'vue'
import { api, get, post } from '../../api'
import { dateTime, t } from '../../i18n'
import { ask, boot, toast, useAction, useLoad } from '../../store'
const f = reactive({ hours: 24, keep: 30, excel: true, dir: '' })
let filled = false
const { data, error, load } = useLoad(async () => { const r = await get('/api/backups'); if (!filled) { Object.assign(f, r.config); filled = true } return r })
const { busy, run } = useAction()
const save = () => run(() => api('PUT', '/api/backups/config', f), t('saved')).then(load)
const now = () => run(async () => { const s = await post('/api/backups'); toast(t(s.copy === 'failed' ? 'backup.copy_failed' : 'backup.done'), s.copy === 'failed') }).then(load)
const size = (n: number) => (n > 1048576 ? `${(n / 1048576).toFixed(1)} MB` : `${Math.ceil(n / 1024)} KB`)
async function restore(fn: () => Promise<unknown>, name: string) {
  if (await ask(t('backup.restore_ask', { name }), t('backup.restore'), true) && (await run(fn, t('backup.restored')))) await boot()
}
function upload(e: Event) {
  const input = e.target as HTMLInputElement, file = input.files?.[0]
  input.value = ''
  if (file) restore(() => post('/api/backups/upload', file), file.name)
}
</script>
<template>
  <p v-if="error" class="note bad">{{ error }}</p>
  <template v-if="data">
    <section class="panel pad row between"><p v-if="data.status" :class="data.status.ok && data.status.copy !== 'failed' ? '' : 'bad'">{{ t(!data.status.ok ? 'backup.failed' : data.status.copy === 'failed' ? 'backup.copy_failed' : 'backup.last', { time: dateTime(data.status.at) }) }}<br v-if="data.status.error" /><span class="small">{{ data.status.error }}</span></p><p v-else>{{ t('backup.never') }}</p>
      <button class="btn main" :disabled="busy" @click="now">{{ t('backup.now') }}</button></section>
    <section v-if="data.photos.count" class="panel pad"><p>{{ t('backup.photos', { n: data.photos.count }) }}<template v-if="data.photos.copying"> · {{ t('backup.photos_copying') }}</template></p><p v-if="data.photos.missing" class="bad">{{ t('backup.photos_missing', { n: data.photos.missing }) }}</p>
      <p v-if="data.photos.error" class="bad">{{ t('backup.photos_failed') }}<br /><span class="small">{{ data.photos.error }}</span></p><p v-else-if="!data.config.dir" class="small bad">{{ t('backup.photos_here_only') }}</p></section>
    <form class="panel pad stack" @submit.prevent="save"><h2>{{ t('backup.auto') }}</h2><div class="grid2">
      <label class="field"><span>{{ t('f.hours') }}</span><select v-model="f.hours"><option v-for="h in [6, 12, 24, 168, 0]" :key="h" :value="h">{{ t(`backup.every_${h}`) }}</option></select></label>
      <label class="field"><span>{{ t('f.keep') }}</span><input v-model="f.keep" class="input" type="number" min="3" max="365" required /></label></div>
      <label class="check"><input v-model="f.excel" type="checkbox" /><span>{{ t('backup.excel') }}</span></label>
      <label class="field"><span>{{ t('f.dir') }}</span><input v-model="f.dir" class="input" placeholder="E:\Veilora" /></label><p class="small muted">{{ t('backup.dir_note') }}</p>
      <div><button class="btn main" :disabled="busy">{{ t('save') }}</button></div></form>
    <section class="panel"><header><h2>{{ t('backup.files') }}</h2><label class="btn">{{ t('backup.upload') }}<input type="file" accept=".db" class="sr" @change="upload" /></label></header>
      <ul class="list files"><li v-for="x in data.files" :key="x.name" class="item"><span class="grow"><span class="chip" :class="x.name.endsWith('.xlsx') ? 'c-green' : 'c-blue'">{{ x.name.endsWith('.xlsx') ? 'Excel' : t('backup.db') }}</span> {{ dateTime(x.at) }}<br /><span class="small muted">{{ size(x.size) }}<template v-if="x.name.includes('before-restore')"> · {{ t('backup.safety') }}</template></span></span>
        <a class="btn bare" :href="`/api/backups/${x.name}`" download>{{ t('download') }}</a><button v-if="x.name.endsWith('.db')" class="btn bare" :disabled="busy" @click="restore(() => post(`/api/backups/${x.name}/restore`), dateTime(x.at))">{{ t('backup.restore') }}</button></li></ul>
      <p v-if="!data.files.length" class="empty">{{ t('backup.never') }}</p></section>
  </template>
</template>
<style scoped>.sr { position: absolute; width: 1px; height: 1px; opacity: 0; } .files { max-height: 460px; overflow: auto; }</style>
