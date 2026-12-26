<script setup lang="ts">
import { reactive, ref } from 'vue'
import { post } from '../api'
import { errorText, languages, loadLocale, locale, t } from '../i18n'
import { app, boot, logoUrl } from '../store'
const f = reactive({ username: '', name: '', password: '', again: '' })
const busy = ref(false), error = ref('')
async function go() {
  if (busy.value) return
  error.value = ''
  if (app.needs_setup && f.password !== f.again) { error.value = t('login.mismatch'); return }
  busy.value = true
  try {
    await post(app.needs_setup ? '/api/setup' : '/api/login', f)
    await boot()
  } catch (e) { error.value = errorText(e) } finally { busy.value = false }
}
</script>
<template>
  <main class="login">
    <form class="panel" @submit.prevent="go">
      <div class="head"><img :src="logoUrl()" alt="" /><h1>{{ app.branding.name }}</h1><p v-if="app.needs_setup" class="muted">{{ t('login.setup') }}</p></div>
      <p v-if="app.needs_setup && !app.can_setup" class="note">{{ t('err.setup_local_only') }}</p>
      <template v-else>
        <label v-if="app.needs_setup" class="field"><span>{{ t('f.display_name') }}</span><input v-model="f.name" class="input" required maxlength="40" autocomplete="name" /></label>
        <label class="field"><span>{{ t('f.username') }}</span><input v-model="f.username" class="input" required maxlength="40" autocomplete="username" autocapitalize="none" /></label>
        <label class="field"><span>{{ t(app.needs_setup ? 'f.password' : 'login.password') }}</span><input v-model="f.password" class="input" type="password" required :minlength="app.needs_setup ? 8 : undefined" :autocomplete="app.needs_setup ? 'new-password' : 'current-password'" /></label>
        <label v-if="app.needs_setup" class="field"><span>{{ t('login.again') }}</span><input v-model="f.again" class="input" type="password" required autocomplete="new-password" /></label>
        <p v-if="error" class="bad small" role="alert">{{ error }}</p>
        <button class="btn main" :disabled="busy">{{ t(app.needs_setup ? 'login.create' : 'login.go') }}</button>
      </template>
      <select :value="locale" :aria-label="t('set.language')" class="lang" @change="loadLocale(($event.target as HTMLSelectElement).value)"><option v-for="l in languages" :key="l.code" :value="l.code">{{ l.name }}</option></select>
    </form>
  </main>
</template>
<style scoped>
.login { min-height: 100dvh; display: grid; place-items: center; padding: 20px; background: linear-gradient(var(--accent-soft), var(--bg) 60%); }
form { width: min(380px, 100%); padding: 30px 26px 20px; display: grid; gap: 14px; }
.head { text-align: center; display: grid; justify-items: center; gap: 8px; margin-bottom: 8px; }
.head img { height: 72px; max-width: 220px; object-fit: contain; }
.lang { width: auto; justify-self: center; border: 0; color: var(--muted); background: none; }
</style>
