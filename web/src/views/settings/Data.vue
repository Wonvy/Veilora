<script setup lang="ts">
import { reactive, ref } from 'vue'
import { post } from '../../api'
import { has, t } from '../../i18n'
import { boot, useAction, may } from '../../store'
const FIELDS = ['name', 'phone', 'wechat', 'partner_name', 'wedding_date', 'source', 'referrer', 'partner_shop', 'partner_staff_name', 'tags', 'owner', 'stage', 'notes']
const NAMES: Record<string, string> = { source: 'source_id', referrer: 'referrer_id', owner: 'owner_id', partner_staff_name: 'partner_staff_id' }
const fname = (f: string) => t(`f.${NAMES[f] ?? f}`)
const { busy, run } = useAction()
const sheet = ref<{ headers: string[]; rows: string[][] } | null>(null)
const mapping = reactive<Record<string, number | ''>>({})
const duplicates = ref('skip'), preview = ref<any>(null), done = ref(false)
async function read(e: Event) {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  await run(async () => {
    const r = await post('/api/import/read', file)
    for (const f of FIELDS) mapping[f] = r.mapping[f] ?? ''
    sheet.value = r
    preview.value = null
    done.value = false
  })
}
const go = (dry_run: boolean) => run(async () => {
  const map = Object.fromEntries(Object.entries(mapping).filter(([, v]) => v !== ''))
  preview.value = await post('/api/import/run', { rows: sheet.value!.rows, mapping: map, duplicates: duplicates.value, dry_run })
  if (!dry_run) { done.value = true; sheet.value = null; await boot() }
})
function problem(s: string) {
  const i = s.indexOf(':'), code = s.slice(0, i), x = s.slice(i + 1)
  return has(`import.${code}`) ? t(`import.${code}`, { x }) : t(`err.${code}`, { field: x ? t(`f.${x}`) : '' })
}
</script>
<template>
  <section v-if="may('import')" class="panel pad stack"><h2>{{ t('import.title') }}</h2><p class="muted small">{{ t('import.note') }}</p>
    <div class="row"><label class="btn main">{{ t('import.choose') }}<input type="file" accept=".xlsx,.csv,.txt" class="sr" @change="read" /></label><a class="btn" href="/api/import/template" download>{{ t('import.template') }}</a></div>
    <template v-if="sheet"><h2>{{ t('import.map', { n: sheet.rows.length }) }}</h2>
      <div class="grid2"><label v-for="f in FIELDS" :key="f" class="field"><span>{{ fname(f) }} <b v-if="f === 'name'">*</b></span><select v-model="mapping[f]" @change="preview = null"><option value="">{{ t('import.ignore') }}</option><option v-for="(h, i) in sheet.headers" :key="i" :value="i">{{ h || `#${i + 1}` }}{{ sheet.rows[0][i] ? ` (${sheet.rows[0][i].slice(0, 16)})` : '' }}</option></select></label></div>
      <label class="field"><span>{{ t('import.duplicates') }}</span><select v-model="duplicates" @change="preview = null"><option v-for="x in ['skip', 'merge', 'create']" :key="x" :value="x">{{ t(`import.dup_${x}`) }}</option></select></label>
      <div class="row"><button class="btn" :class="{ main: !preview }" :disabled="busy || mapping.name === ''" @click="go(true)">{{ t('import.preview') }}</button><button v-if="preview" class="btn main" :disabled="busy || !(preview.create + preview.merge)" @click="go(false)">{{ t('import.go', { n: preview.create + preview.merge }) }}</button></div></template>
    <template v-if="preview"><p class="note" role="status">{{ t(done ? 'import.done' : 'import.result', preview) }}</p>
      <ul v-if="preview.lines.length" class="lines small"><li v-for="l in preview.lines" :key="l.row"><b>{{ t('import.row', { n: l.row }) }} {{ l.name }}</b> <span class="muted">{{ t(`import.s_${l.status}`) }}</span><span v-if="l.error" class="bad"> {{ problem(l.error) }}</span><span v-for="w in l.warnings" :key="w" class="muted"> · {{ problem(w) }}</span></li></ul></template></section>
  <section v-if="may('export')" class="panel pad stack"><h2>{{ t('export.title') }}</h2><p class="muted small">{{ t('export.note') }}</p><div><a class="btn" href="/api/export" download>{{ t('export.go') }}</a></div></section>
</template>
<style scoped>.sr { position: absolute; width: 1px; height: 1px; opacity: 0; } .btn:focus-within { outline: 2px solid var(--accent); outline-offset: 2px; } .lines { max-height: 260px; overflow: auto; display: grid; gap: 6px; }</style>
