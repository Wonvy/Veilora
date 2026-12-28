<script setup lang="ts">
import { reactive } from 'vue'
import { post } from '../../api'
import AvatarEdit from '../../components/AvatarEdit.vue'
import { languages, loadLocale, locale, t } from '../../i18n'
import { app, boot, picked, setTheme, setTouch, theme, toast, touch, useAction, type Theme, type Touch } from '../../store'
import { update } from '../../update'
const { busy, run } = useAction()
const f = reactive({ current: '', password: '', again: '' })
async function save() {
  if (f.password !== f.again) return toast(t('login.mismatch'), true)
  if (await run(() => post('/api/me/password', f), t('saved'))) f.current = f.password = f.again = ''
}
// The next person to sign in here starts without what this one had chosen or was told.
const logout = () => run(async () => { await post('/api/logout'); picked.clear(); update.data = null; await boot() })
</script>
<template>
  <section v-if="app.user" class="panel pad"><AvatarEdit :id="app.user.id" :name="app.user.name" url="/api/me/avatar" :has="!!app.avatars[app.user.id]" /></section>
  <section class="panel pad grid2">
    <label class="field"><span>{{ t('set.theme') }}</span><select :value="theme" @change="setTheme(($event.target as HTMLSelectElement).value as Theme)"><option v-for="x in ['system', 'light', 'dark']" :key="x" :value="x">{{ t(`theme.${x}`) }}</option></select></label>
    <label class="field"><span>{{ t('set.language') }}</span><select :value="locale" @change="loadLocale(($event.target as HTMLSelectElement).value)"><option v-for="l in languages" :key="l.code" :value="l.code">{{ l.name }}</option></select></label>
    <label class="field"><span>{{ t('set.touch') }}</span><select :value="touch" @change="setTouch(($event.target as HTMLSelectElement).value as Touch)"><option v-for="x in ['auto', 'on', 'off']" :key="x" :value="x">{{ t(`touch.${x}`) }}</option></select></label>
    <p class="small muted wide">{{ t('touch.note') }}</p>
  </section>
  <form class="panel pad stack" @submit.prevent="save"><h2>{{ t('me.password') }}</h2>
    <label class="field"><span>{{ t('me.current') }}</span><input v-model="f.current" class="input" type="password" required autocomplete="current-password" /></label>
    <div class="grid2"><label class="field"><span>{{ t('me.new') }}</span><input v-model="f.password" class="input" type="password" required minlength="8" autocomplete="new-password" /></label>
      <label class="field"><span>{{ t('login.again') }}</span><input v-model="f.again" class="input" type="password" required autocomplete="new-password" /></label></div>
    <p class="small muted">{{ t('me.note') }}</p><div><button class="btn main" :disabled="busy">{{ t('save') }}</button></div></form>
  <div><button class="btn danger" @click="logout">{{ t('me.logout') }}</button></div>
</template>
