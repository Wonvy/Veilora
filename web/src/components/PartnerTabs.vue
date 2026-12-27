<script setup lang="ts">
/** Everything about partner shops is one place: this head stands above each of its three parts. Buttons of the part go in the slot. */
import { t } from '../i18n'
const PARTS = [['/commissions', 'partner.tab_slips'], ['/shops', 'partner.tab_summary'], ['/partners', 'partner.tab_people']]
</script>
<template>
  <div class="head"><div class="row between"><h1>{{ t('nav.partners') }}</h1><div class="row"><slot /></div></div>
    <nav :aria-label="t('nav.partners')"><RouterLink v-for="[to, name] in PARTS" :key="to" :to="to" replace>{{ t(name) }}</RouterLink></nav></div>
</template>
<style scoped>
.head { display: grid; gap: 14px; }
nav { display: flex; gap: 26px; border-bottom: 1px solid var(--line); }
nav a { padding: 8px 0; margin-bottom: -1px; border-bottom: 2px solid transparent; color: var(--muted); font-weight: 500; transition: color .15s, border-color .15s; }
nav a:hover { color: var(--ink); text-decoration: none; }
nav a.router-link-active { color: var(--ink); font-weight: 600; border-color: var(--ink); }
[data-touch] nav a { padding: 13px 0; }
</style>
