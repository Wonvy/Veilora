<script setup lang="ts">
import { computed, reactive } from 'vue'
import { api, get, post } from '../../api'
import AvatarEdit from '../../components/AvatarEdit.vue'
import Modal from '../../components/Modal.vue'
import { t } from '../../i18n'
import { app, ask, boot, roleName, useAction, useLoad } from '../../store'
interface Role { id: number; code: string | null; name: string; perms: string[]; users: number }
const { data, error, load } = useLoad(() => get('/api/users'))
const { data: r, error: rolesError, load: loadRoles } = useLoad(() => get<{ items: Role[]; perms: { key: string; needs: string[] }[] }>('/api/roles'))
const { data: s, load: loadS } = useLoad(() => get('/api/settings'))
const { busy, run } = useAction()
const roles = computed(() => r.value?.items ?? [])
const nameOf = (id: number) => { const x = roles.value.find((x) => x.id === id); return x ? roleName(x) : '' }
const e = reactive({ open: false, id: 0, username: '', name: '', role_id: 0 as number | '', password: '', active: true })
// A new account has no position until one is chosen, so nobody gets more than was meant.
const edit = (u?: any) => Object.assign(e, { open: true, id: u?.id ?? 0, username: u?.username ?? '', name: u?.name ?? '', role_id: u?.role_id ?? '', password: '', active: u ? !!u.active : true })
async function save() { if (await run(async () => { await (e.id ? api('PATCH', `/api/users/${e.id}`, e) : post('/api/users', e)); await boot() }, t('saved'))) { e.open = false; load(); loadRoles() } }
async function kick(u: any) { if (await ask(t('users.kick_ask', { name: u.name }), t('users.kick'), true) && (await run(() => post(`/api/users/${u.id}/kick`), t('users.kicked')))) load() }
const mask = (v: boolean) => run(() => api('PUT', '/api/settings', { mask_phone: v }), t('saved')).then(loadS)

const p = reactive({ open: false, id: 0, users: 0, was: '', name: '', perms: [] as string[] })
const change = (x?: Role) => Object.assign(p, { open: true, id: x?.id ?? 0, users: x?.users ?? 0, was: x ? roleName(x) : '', name: x ? roleName(x) : '', perms: [...(x?.perms ?? [])] })
const groups = computed(() => ['customers', 'fittings', 'products', 'orders', 'more'].map((g) => ({ name: g, keys: (r.value?.perms ?? []).map((x) => x.key).filter((k) => (k.includes('.') ? k.split('.')[0] : 'more') === g) })))
const needs = (k: string) => r.value?.perms.find((x) => x.key === k)?.needs ?? []
/** What a permission takes is ticked with it, and goes together with whatever needs it. */
const toggle = (k: string) => (p.perms = p.perms.includes(k) ? p.perms.filter((x) => !needs(x).includes(k)) : [...new Set([...p.perms, ...needs(k)])])
async function saveRole() {
  const old = roles.value.find((x) => x.id === p.id)
  // A built-in name left as it is shown stays the built-in one, whatever the language.
  const body = { name: old && p.name.trim() === p.was ? old.name : p.name, perms: p.perms }
  if (await run(() => (p.id ? api('PATCH', `/api/roles/${p.id}`, body) : post('/api/roles', body)), t('saved'))) { p.open = false; loadRoles() }
}
async function removeRole() { if (await ask(t('roles.delete_ask', { name: p.was }), t('delete'), true) && (await run(() => api('DELETE', `/api/roles/${p.id}`)))) { p.open = false; loadRoles() } }
</script>
<template>
  <p v-if="error || rolesError" class="note bad">{{ error || rolesError }}</p>
  <section class="panel"><header><div><h2>{{ t('users.title') }}</h2><p class="small muted">{{ t('users.note') }}</p></div><button class="btn main" :disabled="!r" @click="edit()">{{ t('users.add') }}</button></header>
    <ul class="list"><li v-for="u in data" :key="u.id" class="item"><span class="grow"><b :class="{ muted: !u.active }">{{ u.name }}</b> <span class="chip c-gray">{{ nameOf(u.role_id) }}</span> <span v-if="!u.active" class="small muted">{{ t('users.inactive') }}</span><br /><span class="small muted">{{ u.username }} · {{ t('users.devices', { n: u.devices }) }}</span></span>
      <button v-if="u.devices && u.id !== app.user?.id" class="btn bare" @click="kick(u)">{{ t('users.kick') }}</button><button class="btn bare" @click="edit(u)">{{ t('edit') }}</button></li></ul></section>
  <section class="panel"><header><div><h2>{{ t('roles.title') }}</h2><p class="small muted">{{ t('roles.note') }}</p></div><button class="btn" :disabled="!r" @click="change()">{{ t('roles.add') }}</button></header>
    <ul class="list"><li v-for="x in roles" :key="x.id" class="item"><span class="grow"><b>{{ roleName(x) }}</b><br /><span class="small muted">{{ x.code === 'owner' ? t('roles.all') : x.perms.length ? t('roles.count', { n: x.perms.length }) : t('roles.none') }} · {{ t('roles.people', { n: x.users }) }}</span></span>
      <button v-if="x.code !== 'owner'" class="btn bare" @click="change(x)">{{ t('edit') }}</button></li></ul></section>
  <label v-if="s" class="panel pad check"><input type="checkbox" :checked="s.mask_phone" @change="mask(($event.target as HTMLInputElement).checked)" /><span>{{ t('users.mask') }}<br /><span class="small muted">{{ t('users.mask_note') }}</span></span></label>
  <Modal v-if="e.open" slim :title="t(e.id ? 'users.edit' : 'users.add')" @close="e.open = false">
    <div v-if="e.id" class="pic"><AvatarEdit :id="e.id" :name="e.name" :url="`/api/users/${e.id}/avatar`" :has="!!app.avatars[e.id]" /></div>
    <form id="user" class="stack" @submit.prevent="save">
      <label class="field"><span>{{ t('f.username') }}</span><input v-model="e.username" class="input" required maxlength="40" :disabled="!!e.id" autocomplete="off" autocapitalize="none" /></label>
      <label class="field"><span>{{ t('f.display_name') }}</span><input v-model="e.name" class="input" required maxlength="40" autocomplete="off" /></label>
      <label class="field"><span>{{ t('f.role') }}</span><select v-model="e.role_id" required><option value="" disabled>{{ t('unset') }}</option><option v-for="x in [...roles].reverse()" :key="x.id" :value="x.id">{{ roleName(x) }}</option></select></label>
      <label class="field"><span>{{ t(e.id ? 'users.reset' : 'f.password') }}</span><input v-model="e.password" class="input" type="password" :required="!e.id" minlength="8" autocomplete="new-password" /></label>
      <label v-if="e.id" class="check"><input v-model="e.active" type="checkbox" />{{ t('users.active') }}</label></form>
    <template #footer><button form="user" class="btn main" :disabled="busy">{{ t('save') }}</button></template></Modal>
  <Modal v-if="p.open" :title="t(p.id ? 'roles.edit' : 'roles.add')" @close="p.open = false">
    <form id="role" class="stack" @submit.prevent="saveRole">
      <label class="field"><span>{{ t('f.role_name') }}</span><input v-model="p.name" class="input" required maxlength="20" autocomplete="off" /></label>
      <div class="groups"><fieldset v-for="g in groups" :key="g.name"><legend>{{ t(`roles.group.${g.name}`) }}</legend>
        <label v-for="k in g.keys" :key="k" class="check"><input type="checkbox" :checked="p.perms.includes(k)" @change="toggle(k)" />{{ t(`perm.${k}`) }}</label></fieldset></div>
      <p class="small muted">{{ t('roles.owner_only') }}</p></form>
    <template #footer><button v-if="p.id && !p.users" type="button" class="btn danger away" :disabled="busy" @click="removeRole">{{ t('delete') }}</button><button form="role" class="btn main" :disabled="busy">{{ t('save') }}</button></template></Modal>
</template>
<style scoped>
.panel > header { padding-bottom: 8px; }
.groups { display: grid; grid-template-columns: 1fr 1fr; gap: 22px 28px; margin-top: 4px; }
fieldset { display: grid; align-content: start; gap: 9px; min-width: 0; margin: 0; padding: 0; border: 0; }
legend { padding: 0 0 8px; font-weight: 600; }
.pic { margin-bottom: 16px; }
.away { margin-right: auto; }
@media (max-width: 760px) { .groups { grid-template-columns: minmax(0, 1fr); } }
</style>
