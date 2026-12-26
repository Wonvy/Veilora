<script setup lang="ts">
import { onUnmounted, reactive, ref } from 'vue'
import { api, get } from '../../api'
import Qr from '../../components/Qr.vue'
import { t } from '../../i18n'
import { ask, isOwner, useAction, useLoad } from '../../store'
const at = ref(0)
const { data, error, load } = useLoad(() => get<{ lan: string[]; remote: string }>('/api/lan'))
const f = reactive({ mode: 'quick', hostname: '', token: '' })
let filled = false
const { data: r, load: loadRemote } = useLoad(async () => {
  if (!isOwner()) return null
  const x = await get('/api/remote')
  if (!filled) { f.mode = x.mode; f.hostname = x.hostname; filled = true }
  return x
})
const { busy, run } = useAction()
const poll = window.setInterval(() => { if (r.value?.enabled && r.value.state !== 'online') { loadRemote(); load() } }, 3000)
onUnmounted(() => clearInterval(poll))
async function apply(enabled: boolean) {
  if (enabled && !r.value.enabled && !(await ask(t('remote.ask'), t('remote.on')))) return
  if (await run(() => api('PUT', '/api/remote', { ...f, enabled }), t('saved'))) { f.token = ''; loadRemote(); load() }
}
</script>
<template>
  <p v-if="error" class="note bad">{{ error }}</p>
  <section class="panel pad stack"><h2>{{ t('access.lan') }}</h2><p class="muted small">{{ t('access.lan_note') }}</p>
    <template v-if="data?.lan.length"><Qr :url="data.lan[at] ?? data.lan[0]" />
      <div v-if="data.lan.length > 1" class="row"><span class="small muted">{{ t('access.other') }}</span><button v-for="(u, i) in data.lan" :key="u" class="btn small" :class="{ main: i === at }" @click="at = i">{{ u.slice(7) }}</button></div></template>
    <p v-else-if="data" class="note">{{ t('access.no_lan') }}</p></section>
  <section class="panel pad stack"><h2>{{ t('access.remote') }}</h2>
    <Qr v-if="data?.remote" :url="data.remote" /><p v-else class="muted small">{{ t('access.remote_off') }}</p>
    <template v-if="r">
      <p v-if="!r.installed" class="note">{{ t('remote.install') }}</p>
      <p v-if="r.enabled" class="small" :class="r.state === 'error' ? 'bad' : r.state === 'online' ? 'good' : 'muted'">{{ t(r.error === 'busy' ? 'remote.busy' : `remote.${r.state}`) }}<template v-if="r.error && r.error !== 'busy'"> {{ r.error }}</template></p>
      <form class="stack" @submit.prevent="apply(true)">
        <label class="check"><input v-model="f.mode" type="radio" value="quick" /><span>{{ t('remote.quick') }}<br /><span class="small muted">{{ t('remote.quick_note') }}</span></span></label>
        <label class="check"><input v-model="f.mode" type="radio" value="named" /><span>{{ t('remote.named') }}<br /><span class="small muted">{{ t('remote.named_note', { url: r.service }) }}</span></span></label>
        <template v-if="f.mode === 'named'"><label class="field"><span>{{ t('f.hostname') }}</span><input v-model="f.hostname" class="input" placeholder="crm.example.com" required /></label>
          <label class="field"><span>{{ t('f.token') }}</span><input v-model="f.token" class="input" type="password" autocomplete="off" :placeholder="r.has_token ? t('remote.has_token') : ''" /></label></template>
        <div class="row"><button class="btn main" :disabled="busy">{{ t(r.enabled ? 'save' : 'remote.on') }}</button><button v-if="r.enabled" type="button" class="btn danger" :disabled="busy" @click="apply(false)">{{ t('remote.off') }}</button></div>
      </form></template></section>
</template>
