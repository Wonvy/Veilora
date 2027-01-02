<script setup lang="ts">
import { reactive } from 'vue'
import { api, post } from '../../api'
import { t } from '../../i18n'
import { app, ask, boot, COLORS, sourceName, stageName, useAction, type Label, type Source, type Stage } from '../../store'
import Modal from '../../components/Modal.vue'
const { busy, run } = useAction()
const CORE = ['new', 'won', 'lost']
const e = reactive({ open: '' as '' | 'tag' | 'stage' | 'source', id: 0, name: '', color: 'blue', is_referral: false, original: '' })
const edit = (open: typeof e.open, x?: Label | Source | Stage) => Object.assign(e, {
  open, id: x?.id ?? 0,
  name: x ? (open === 'source' ? sourceName(x as Source) : open === 'stage' ? stageName(x as Stage) : x.name) : '',
  color: (x as Label | Stage)?.color ?? 'blue', is_referral: false,
  original: x && open === 'source' ? sourceName(x as Source) : x && open === 'stage' ? stageName(x as Stage) : '',
})
async function save() {
  const url = e.open === 'source' ? '/api/sources' : e.open === 'stage' ? '/api/stages' : '/api/labels'
  if (e.open === 'source' && e.name === e.original) { e.open = ''; return }
  const body = e.open === 'source' ? { name: e.name, is_referral: e.is_referral } : e.open === 'stage' ? { ...(e.name !== e.original && { name: e.name }), color: e.color } : { kind: e.open, name: e.name, color: e.color }
  if (await run(async () => { await (e.id ? api('PATCH', `${url}/${e.id}`, body) : post(url, { name: e.name, ...(e.open === 'source' ? { is_referral: e.is_referral } : { color: e.color, ...(e.open !== 'stage' && { kind: e.open }) }) })); await boot() }, t('saved'))) e.open = ''
}
async function del(l: Label) { if (await ask(t('lists.delete_ask', { name: l.name }), t('delete'), true)) run(async () => { await api('DELETE', `/api/labels/${l.id}`); await boot() }) }
async function delStage(s: Stage) { if (await ask(t('lists.delete_ask', { name: stageName(s) }), t('delete'), true)) run(async () => { await api('DELETE', `/api/stages/${s.id}`); await boot() }) }
async function delSource(s: Source) { if (await ask(t('lists.delete_ask', { name: sourceName(s) }), t('delete'), true)) run(async () => { await api('DELETE', `/api/sources/${s.id}`); await boot() }) }
const toggleStage = (s: Stage) => run(async () => { await api('PATCH', `/api/stages/${s.id}`, { active: !s.active }); await boot() })
const toggle = (s: Source) => run(async () => { await api('PATCH', `/api/sources/${s.id}`, { active: !s.active }); await boot() })
</script>
<template>
  <section class="panel"><header><div><h2>{{ t('lists.stage') }}</h2><p class="small muted">{{ t('lists.stage_note') }}</p></div><button class="btn" @click="edit('stage')">{{ t('add') }}</button></header>
    <ul class="list"><li v-for="s in app.stages" :key="s.id" class="item"><span class="grow" :class="{ muted: !s.active }"><span class="chip" :class="`c-${s.color}`">{{ stageName(s) }}</span></span><button class="btn bare" @click="edit('stage', s)">{{ t('edit') }}</button><button v-if="!CORE.includes(s.code)" class="btn bare" :disabled="busy" @click="toggleStage(s)">{{ t(s.active ? 'disable' : 'enable') }}</button><button v-if="!s.builtin" class="btn bare danger" :disabled="busy" @click="delStage(s)">{{ t('delete') }}</button></li></ul></section>
  <section v-for="k in (['tag'] as const)" :key="k" class="panel"><header><div><h2>{{ t(`lists.${k}`) }}</h2><p class="small muted">{{ t(`lists.${k}_note`) }}</p></div><button class="btn" @click="edit(k)">{{ t('add') }}</button></header>
    <ul class="list"><li v-for="l in app.labels.filter((l) => l.kind === k)" :key="l.id" class="item"><span class="grow"><span class="chip" :class="`c-${l.color}`">{{ l.name }}</span></span><button class="btn bare" @click="edit(k, l)">{{ t('edit') }}</button><button class="btn bare danger" @click="del(l)">{{ t('delete') }}</button></li></ul></section>
  <section class="panel"><header><div><h2>{{ t('lists.source') }}</h2><p class="small muted">{{ t('lists.source_note') }}</p></div><button class="btn" @click="edit('source')">{{ t('add') }}</button></header>
    <ul class="list"><li v-for="s in app.sources" :key="s.id" class="item"><span class="grow" :class="{ muted: !s.active }">{{ sourceName(s) }} <span v-if="s.is_referral" class="chip c-teal">{{ t('lists.referral') }}</span></span><button class="btn bare" @click="edit('source', s)">{{ t('edit') }}</button><button class="btn bare" @click="toggle(s)">{{ t(s.active ? 'disable' : 'enable') }}</button><button v-if="!s.is_referral && !s.is_partner" class="btn bare danger" :disabled="busy" @click="delSource(s)">{{ t('delete') }}</button></li></ul></section>
  <Modal v-if="e.open" slim :title="t(`lists.${e.open}`)" @close="e.open = ''">
    <form id="list" class="stack" @submit.prevent="save"><label class="field"><span>{{ t('f.label_name') }}</span><input v-model="e.name" class="input" required :maxlength="e.open === 'source' ? 30 : 20" /></label>
      <div v-if="e.open !== 'source'" class="field"><span>{{ t('f.color') }}</span><div class="row"><button v-for="c in COLORS" :key="c" type="button" class="swatch" :class="[`c-${c}`, { on: e.color === c }]" :aria-label="t(`color.${c}`)" :aria-pressed="e.color === c" @click="e.color = c" /></div></div>
      <label v-else-if="!e.id" class="check"><input v-model="e.is_referral" type="checkbox" />{{ t('lists.is_referral') }}</label></form>
    <template #footer><button form="list" class="btn main" :disabled="busy">{{ t('save') }}</button></template></Modal>
</template>
