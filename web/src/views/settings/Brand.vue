<script setup lang="ts">
import { reactive } from 'vue'
import { api } from '../../api'
import { t } from '../../i18n'
import { app, boot, logoUrl, useAction } from '../../store'
const { busy, run } = useAction()
const f = reactive({ name: app.branding.name, color: app.branding.color })
const save = () => run(async () => { await api('PUT', '/api/branding', f); await boot() }, t('saved'))
const PRESETS = ['#333333', '#7a7a7a', '#2f4f7f', '#1f6673', '#2f6b4f', '#8a6a1f', '#b0563f', '#b04a62']
function upload(e: Event) {
  const input = e.target as HTMLInputElement, file = input.files?.[0]
  input.value = ''
  if (file) run(async () => { await api('PUT', '/api/branding/logo', file); await boot() }, t('saved'))
}
const reset = () => run(async () => { await api('DELETE', '/api/branding/logo'); await boot() }, t('saved'))
</script>
<template>
  <section class="panel pad stack"><h2>{{ t('brand.logo') }}</h2><div class="row"><img :src="logoUrl()" alt="" class="logo" /><div class="stack"><p class="small muted">{{ t('brand.logo_note') }}</p><div class="row"><label class="btn main">{{ t('brand.upload') }}<input type="file" accept="image/png,image/jpeg,image/webp" class="sr" @change="upload" /></label><button v-if="app.branding.logo" class="btn" @click="reset">{{ t('brand.reset') }}</button></div></div></div></section>
  <form class="panel pad stack" @submit.prevent="save"><label class="field"><span>{{ t('brand.name') }}</span><input v-model="f.name" class="input" required maxlength="30" /></label>
    <div class="field"><span>{{ t('brand.color') }}</span><div class="row"><button v-for="c in PRESETS" :key="c" type="button" class="swatch" :class="{ on: f.color === c }" :style="{ background: c }" :aria-label="c" @click="f.color = c" /><input v-model="f.color" type="color" :aria-label="t('brand.color')" class="pick" /></div></div>
    <div><button class="btn main" :disabled="busy">{{ t('save') }}</button></div></form>
</template>
<style scoped>.logo { width: 96px; height: 96px; object-fit: contain; border: 1px solid var(--line); border-radius: 12px; padding: 8px; } .sr { position: absolute; width: 1px; height: 1px; opacity: 0; } .row > .stack { flex: 1; min-width: 200px; } .pick { width: 44px; height: 32px; padding: 0; border: 0; background: none; }</style>
