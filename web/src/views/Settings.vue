<script setup lang="ts">
import { computed, defineAsyncComponent, onMounted } from 'vue'
import { useRoute } from 'vue-router'
import Icon from '../components/Icon.vue'
import { t } from '../i18n'
import { app, isManager, isOwner } from '../store'
const LOAD: Record<string, () => Promise<any>> = {
  me: () => import('./settings/Me.vue'), access: () => import('./settings/Access.vue'),
  lists: () => import('./settings/Lists.vue'), data: () => import('./settings/Data.vue'),
  partners: () => import('./settings/Partners.vue'),
  rental: () => import('./settings/Rental.vue'),
  users: () => import('./settings/Users.vue'), brand: () => import('./settings/Brand.vue'),
  languages: () => import('./settings/Languages.vue'), backup: () => import('./settings/Backup.vue'),
  update: () => import('./settings/Update.vue'),
  audit: () => import('./settings/Audit.vue'),
}
const C = Object.fromEntries(Object.entries(LOAD).map(([k, f]) => [k, defineAsyncComponent(f)]))
const route = useRoute()
const tabs = computed(() => ['me', 'access', ...(isManager() ? ['lists', 'partners', 'data'] : []), ...(isOwner() ? ['users', 'rental', 'brand', 'languages', 'backup', 'update', 'audit'] : [])])
const chosen = computed(() => tabs.value.includes(String(route.params.tab)))
const tab = computed(() => (chosen.value ? String(route.params.tab) : 'me'))
// Fetched ahead, so a tab never opens empty first.
onMounted(() => tabs.value.forEach((x) => LOAD[x]().catch(() => {})))
</script>
<template>
  <div class="page" :class="{ chosen }">
    <h1 class="t">{{ t('nav.settings') }}</h1>
    <div class="cols">
      <nav class="menu panel"><RouterLink v-for="x in tabs" :key="x" :to="`/settings/${x}`" class="item" :class="{ on: x === tab }"><span class="grow">{{ t(`set.${x}`) }}<span v-if="x === 'update' && app.update" class="chip c-red new">{{ t('update.new') }}</span></span><Icon name="next" /></RouterLink>
        <RouterLink to="/board" class="item help"><span class="grow">{{ t('nav.board') }}</span><Icon name="next" /></RouterLink>
        <RouterLink to="/graph" class="item help"><span class="grow">{{ t('nav.graph') }}</span><Icon name="next" /></RouterLink>
        <RouterLink v-if="isManager()" to="/rewards" class="item help"><span class="grow">{{ t('nav.rewards') }}</span><Icon name="next" /></RouterLink>
        <RouterLink v-if="isManager()" to="/commissions" class="item help"><span class="grow">{{ t('nav.commissions') }}</span><Icon name="next" /></RouterLink>
        <RouterLink v-if="isManager()" to="/shops" class="item help"><span class="grow">{{ t('nav.shops') }}</span><Icon name="next" /></RouterLink>
        <RouterLink to="/help" class="item help"><span class="grow">{{ t('nav.help') }}</span><Icon name="next" /></RouterLink><p class="small muted ver">v{{ app.version }}</p></nav>
      <section class="stack content"><RouterLink to="/settings" class="back"><Icon name="back" />{{ t('nav.settings') }}</RouterLink><h2 class="h">{{ t(`set.${tab}`) }}</h2><component :is="C[tab]" /></section>
    </div>
  </div>
</template>
<style scoped>
.cols { display: grid; grid-template-columns: 210px minmax(0, 640px); gap: 40px; align-items: start; }
.menu .item { padding-block: 8px; color: var(--muted); }
.menu .item::after { content: none; }
.menu .item:hover { color: var(--ink); }
.menu .on { color: var(--accent); font-weight: 600; background: var(--hi); box-shadow: var(--rest); }
.menu svg, .back, .help { display: none; }

.new { margin-left: 10px; }
.ver { padding: 10px 0; }
.h { font-size: 18px; }
@media (max-width: 760px) {
  .cols { grid-template-columns: minmax(0, 1fr); }
  .menu svg { display: block; color: var(--muted); } .help { display: flex; }
  .menu .item { min-height: 50px; }
  .menu .item, .menu .on { color: var(--ink); font-weight: 400; background: none; box-shadow: none; }
  .content { display: none; }
  .chosen .menu, .chosen .t { display: none; } .chosen .content { display: grid; } .chosen .back { display: inline-flex; align-items: center; gap: 4px; min-height: 40px; }
}
</style>
