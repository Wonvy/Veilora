<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { api, ApiError } from '../../api'
import { dateTime, errorText, t } from '../../i18n'
import { useAction } from '../../store'
import { checkUpdate, loadUpdate, update } from '../../update'
const { busy, run } = useAction()
const error = ref('')
const load = () => loadUpdate().then(() => { error.value = '' }, (e) => { error.value = errorText(e) })
onMounted(load)
const check = async () => { if (await run(checkUpdate) && update.data.found) update.open = true }
const auto = async (on: boolean) => { await run(() => api('PUT', '/api/update', { auto: on }), t('saved')); load() }
</script>
<template>
  <p v-if="error && !update.data" class="note bad">{{ error }}</p>
  <template v-if="update.data">
    <section class="panel stack"><div class="row between"><div><b>{{ t('update.current', { version: update.data.version }) }}</b><p v-if="update.data.checked_at" class="small muted">{{ t('update.checked', { at: dateTime(update.data.checked_at) }) }}<template v-if="!update.data.found"> · {{ t('update.latest') }}</template></p></div>
      <button class="btn" :class="{ main: !update.data.found }" :disabled="busy || update.data.state !== 'idle'" @click="check">{{ t('update.check') }}</button></div>
      <p v-if="update.data.failed" class="note bad">{{ t('update.failed', { version: update.data.failed }) }}</p><p v-if="update.data.error" class="note bad">{{ errorText(new ApiError(update.data.error)) }}</p></section>
    <section v-if="update.data.found" class="panel row between"><div><h2>{{ t('update.found', { version: update.data.found.version }) }}</h2><p v-if="update.data.skipped" class="small muted">{{ t('update.was_skipped') }}</p></div>
      <button class="btn main" @click="update.open = true">{{ t('update.view') }}</button></section>
    <label class="panel check"><input type="checkbox" :checked="update.data.auto" @change="auto(($event.target as HTMLInputElement).checked)" /><span>{{ t('update.auto') }}<br /><span class="small muted">{{ t('update.auto_note') }}</span></span></label>
  </template>
</template>
