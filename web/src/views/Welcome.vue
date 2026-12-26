<script setup lang="ts">
import { t } from '../i18n'
import { app, boot, logoUrl } from '../store'
import Brand from './settings/Brand.vue'
// Whatever was only tried out goes back to what is saved.
const leave = async () => { await boot(); app.fresh = false }
</script>
<template>
  <main class="page welcome">
    <header><img :src="logoUrl()" alt="" /><h1>{{ t('welcome.title') }}</h1><p class="muted">{{ t('welcome.note') }}</p></header>
    <Brand first @done="leave" />
  </main>
</template>
<style scoped>
.welcome { width: min(560px, 100%); min-height: 100dvh; align-content: center; padding: 32px 24px; }
header { display: grid; justify-items: center; gap: 8px; text-align: center; }
header img { height: 64px; max-width: 220px; object-fit: contain; }
</style>
