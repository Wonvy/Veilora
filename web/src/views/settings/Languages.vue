<script setup lang="ts">
import { ref } from 'vue'
import { api, get, post } from '../../api'
import { BUILTIN, languages, packs, placeholders, t } from '../../i18n'
import { ask, boot, toast, useAction } from '../../store'
const { busy, run } = useAction()
const report = ref('')
const base = BUILTIN['zh-CN'].messages
async function download(code: string, name: string) {
  await run(async () => {
    const pack = packs.value.some((p) => p.code === code) ? (await get(`/api/languages/${code}`)).messages : {}
    const messages = { ...base, ...BUILTIN[code]?.messages, ...pack }
    const a = document.createElement('a')
    a.href = URL.createObjectURL(new Blob([JSON.stringify({ format: 'veilora-language', code, name, messages }, null, 2)], { type: 'application/json' }))
    a.download = `veilora-${code}.json`
    a.click()
    setTimeout(() => URL.revokeObjectURL(a.href), 1000)
  })
}
async function upload(e: Event) {
  const input = e.target as HTMLInputElement, file = input.files?.[0]
  input.value = ''
  if (!file) return
  let j: any
  try { j = JSON.parse(await file.text()) } catch { return toast(t('err.bad_language'), true) }
  if (await run(async () => { await post('/api/languages', j); await boot() }, t('saved'))) {
    const missing = Object.keys(base).filter((k) => !j.messages[k] && !BUILTIN[j.code]?.messages[k]).length
    const broken = Object.keys(base).filter((k) => j.messages[k] && placeholders(j.messages[k]) !== placeholders(base[k]))
    report.value = t('lang.report', { name: j.name, missing }) + (broken.length ? ` ${t('lang.broken', { keys: broken.slice(0, 10).join(', ') })}` : '')
  }
}
async function remove(code: string, name: string) { if (await ask(t('lang.delete_ask', { name }), t('delete'), true)) run(async () => { await api('DELETE', `/api/languages/${code}`); await boot() }) }
</script>
<template>
  <section class="panel pad stack"><p>{{ t('lang.note') }}</p><div><label class="btn main" :class="{ busy }">{{ t('lang.import') }}<input type="file" accept=".json,application/json" class="sr" @change="upload" /></label></div><p v-if="report" class="note" role="status">{{ report }}</p></section>
  <section class="panel"><ul class="list"><li v-for="l in languages" :key="l.code" class="item"><span class="grow"><b>{{ l.name }}</b> <span class="muted small">{{ l.code }}</span></span><button class="btn bare" @click="download(l.code, l.name)">{{ t('lang.export') }}</button><button v-if="packs.some((p) => p.code === l.code)" class="btn bare danger" @click="remove(l.code, l.name)">{{ t(BUILTIN[l.code] ? 'lang.revert' : 'delete') }}</button></li></ul></section>
</template>
<style scoped>.sr { position: absolute; width: 1px; height: 1px; opacity: 0; }</style>
