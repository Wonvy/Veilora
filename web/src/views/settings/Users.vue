<script setup lang="ts">
import { reactive } from 'vue'
import { api, get, post } from '../../api'
import Modal from '../../components/Modal.vue'
import { t } from '../../i18n'
import { app, ask, boot, useAction, useLoad } from '../../store'
const { data, error, load } = useLoad(() => get('/api/users'))
const { data: s, load: loadS } = useLoad(() => get('/api/settings'))
const { busy, run } = useAction()
const e = reactive({ open: false, id: 0, username: '', name: '', role: 'sales', password: '', active: true })
const edit = (u?: any) => Object.assign(e, { open: true, id: u?.id ?? 0, username: u?.username ?? '', name: u?.name ?? '', role: u?.role ?? 'sales', password: '', active: u ? !!u.active : true })
async function save() { if (await run(async () => { await (e.id ? api('PATCH', `/api/users/${e.id}`, e) : post('/api/users', e)); await boot() }, t('saved'))) { e.open = false; load() } }
async function kick(u: any) { if (await ask(t('users.kick_ask', { name: u.name }), t('users.kick'), true) && (await run(() => post(`/api/users/${u.id}/kick`), t('users.kicked')))) load() }
const mask = (v: boolean) => run(() => api('PUT', '/api/settings', { mask_phone: v }), t('saved')).then(loadS)
</script>
<template>
  <p v-if="error" class="note bad">{{ error }}</p>
  <section class="panel"><header><p class="small muted">{{ t('users.note') }}</p><button class="btn main" @click="edit()">{{ t('add') }}</button></header>
    <ul class="list"><li v-for="u in data" :key="u.id" class="item"><span class="grow"><b :class="{ muted: !u.active }">{{ u.name }}</b> <span class="chip c-gray">{{ t(`role.${u.role}`) }}</span> <span v-if="!u.active" class="small muted">{{ t('users.inactive') }}</span><br /><span class="small muted">{{ u.username }} · {{ t('users.devices', { n: u.devices }) }}</span></span>
      <button v-if="u.devices && u.id !== app.user?.id" class="btn bare" @click="kick(u)">{{ t('users.kick') }}</button><button class="btn bare" @click="edit(u)">{{ t('edit') }}</button></li></ul></section>
  <label v-if="s" class="panel pad check"><input type="checkbox" :checked="s.mask_phone" @change="mask(($event.target as HTMLInputElement).checked)" /><span>{{ t('users.mask') }}<br /><span class="small muted">{{ t('users.mask_note') }}</span></span></label>
  <Modal v-if="e.open" slim :title="t(e.id ? 'users.edit' : 'users.add')" @close="e.open = false">
    <form id="user" class="stack" @submit.prevent="save">
      <label class="field"><span>{{ t('f.username') }}</span><input v-model="e.username" class="input" required maxlength="40" :disabled="!!e.id" autocomplete="off" autocapitalize="none" /></label>
      <label class="field"><span>{{ t('f.display_name') }}</span><input v-model="e.name" class="input" required maxlength="40" autocomplete="off" /></label>
      <label class="field"><span>{{ t('f.role') }}</span><select v-model="e.role"><option v-for="r in ['sales', 'manager', 'owner']" :key="r" :value="r">{{ t(`role.${r}`) }}</option></select></label>
      <p class="small muted">{{ t(`role.${e.role}_note`) }}</p>
      <label class="field"><span>{{ t(e.id ? 'users.reset' : 'f.password') }}</span><input v-model="e.password" class="input" type="password" :required="!e.id" minlength="8" autocomplete="new-password" /></label>
      <label v-if="e.id" class="check"><input v-model="e.active" type="checkbox" />{{ t('users.active') }}</label></form>
    <template #footer><button form="user" class="btn main" :disabled="busy">{{ t('save') }}</button></template></Modal>
</template>
