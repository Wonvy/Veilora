<script setup lang="ts">
import { computed, provide, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import CustomerForm from './components/CustomerForm.vue'
import OrderForm from './components/OrderForm.vue'
import Icon from './components/Icon.vue'
import Modal from './components/Modal.vue'
import { t } from './i18n'
import { app, asking, boot, logoUrl, toasts } from './store'
import Login from './views/Login.vue'

const route = useRoute(), router = useRouter()
const adding = ref(false)
provide('add', () => (adding.value = true))
const ordering = ref<{ customer?: any; product?: any } | null>(null)
provide('order', (p = {}) => (ordering.value = p))
const nav = computed(() => [['/', 'home'], ['/customers', 'people'], ['/orders', 'orders', 'order'], ['/products', 'products', 'dress'], ['/calendar', 'calendar'], ['/graph', 'graph'], ['/help', 'help'], ['/settings', 'settings']])
const active = (p: string) => (p === '/' ? route.path === '/' : route.path.startsWith(p))
const LISTS = ['/customers', '/orders', '/products']
const showSearch = computed(() => route.path === '/' || LISTS.includes(route.path))
const hint = computed(() => t(route.path === '/orders' ? 'search.orders' : route.path === '/products' ? 'search.products' : 'search.hint'))

const q = ref('')
let timer = 0, typing = false
watch(() => route.fullPath, () => { if (LISTS.includes(route.path)) q.value = String(route.query.q ?? ''); else if (!typing) q.value = '' }, { immediate: true })

function search() {
  typing = true
  clearTimeout(timer)
  timer = window.setTimeout(() => {
    typing = false
    if (LISTS.includes(route.path)) router.replace({ query: { ...route.query, q: q.value || undefined, page: undefined } })
    else if (q.value) router.push({ path: '/customers', query: { q: q.value } })
  }, 220)
}
</script>
<template>
  <div v-if="!app.ready" class="boot"><p>{{ app.failed }}</p><button class="btn" @click="boot">{{ t('retry') }}</button></div>
  <Login v-else-if="!app.user" />
  <div v-else class="shell">
    <aside>
      <RouterLink to="/" class="brand"><img :src="logoUrl()" alt="" /><span>{{ app.branding.name }}</span></RouterLink>
      <nav><RouterLink v-for="[p, i, icon] in nav" :key="p" :to="p" :class="{ on: active(p) }"><Icon :name="icon ?? i" />{{ t(`nav.${i}`) }}</RouterLink></nav>
      <p class="me small muted">{{ app.user.name }} · {{ t(`role.${app.user.role}`) }}</p>
    </aside>
    <div class="main">
      <header class="top" :class="{ plain: !showSearch }">
        <RouterLink to="/" class="mini"><img :src="logoUrl()" :alt="app.branding.name" /></RouterLink>
        <label class="search"><Icon name="search" /><input v-model="q" type="search" :placeholder="hint" :aria-label="hint" autocomplete="off" @input="search" /></label>
        <button class="btn main" @click="adding = true"><Icon name="plus" /><span class="long">{{ t('customer.add') }}</span></button>
      </header>
      <main><RouterView :key="route.path" /></main>
    </div>
    <nav class="tabs"><RouterLink v-for="[p, i, icon] in nav.filter(([p]) => p !== '/help' && p !== '/graph')" :key="p" :to="p" :class="{ on: active(p) }"><Icon :name="icon ?? i" /><span>{{ t(p === '/settings' ? 'nav.more' : `nav.${i}`) }}</span></RouterLink></nav>
    <OrderForm v-if="ordering" :preset="ordering" @close="ordering = null" @saved="(id: number) => { ordering = null; router.push(`/orders/${id}`) }" />
    <CustomerForm v-if="adding" @close="adding = false" @saved="(id: number) => { adding = false; router.push(`/customers/${id}`) }" />
  </div>
  <Modal v-if="asking" slim :title="t('confirm')" @close="asking.done(false)">
    <p>{{ asking.text }}</p>
    <template #footer><button class="btn" @click="asking.done(false)">{{ t('cancel') }}</button><button class="btn" :class="asking.danger ? 'danger' : 'main'" @click="asking.done(true)">{{ asking.action }}</button></template>
  </Modal>
  <div class="toasts" popover="manual" :ref="(el: any) => { if (el && toasts.length) { el.hidePopover(); el.showPopover() } }" role="status"><p v-for="x in toasts" :key="x.id" :class="{ err: x.bad }">{{ x.text }}</p></div>
</template>
<style scoped>
.boot { min-height: 100dvh; display: grid; place-content: center; justify-items: center; gap: 14px; padding: 20px; }
.shell { display: grid; grid-template-columns: var(--side) minmax(0, 1fr); min-height: 100dvh; }
aside { position: sticky; top: 0; height: 100dvh; padding: 18px 12px; display: flex; flex-direction: column; gap: 20px; border-right: 1px solid var(--line); background: var(--surface); }
.brand { display: flex; align-items: center; gap: 10px; padding: 0 8px; color: var(--ink); font-size: 16px; font-weight: 650; line-height: 1.3; }
.brand:hover { text-decoration: none; }
.brand img, .mini img { width: 34px; height: 34px; object-fit: contain; border-radius: 7px; flex: none; display: block; }
.brand span { min-width: 0; overflow-wrap: anywhere; }
aside nav { display: grid; gap: 2px; }
aside nav a { display: flex; align-items: center; gap: 11px; padding: 9px 10px; border-radius: 8px; color: var(--muted); }
aside nav a:hover { background: var(--sunken); text-decoration: none; }
aside nav a.on { background: var(--accent-soft); color: var(--accent); font-weight: 600; }
.me { margin-top: auto; padding: 0 10px; }
.top { position: sticky; top: 0; z-index: 5; display: flex; gap: 12px; align-items: center; padding: 12px 24px; background: var(--bg); border-bottom: 1px solid var(--line); justify-content: space-between; }
.search { flex: 1; max-width: 460px; display: flex; align-items: center; gap: 8px; padding: 0 11px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--muted); }
.search:focus-within { border-color: var(--accent); }
.search input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; min-height: 36px; color: var(--ink); }
.mini, .tabs { display: none; }
.toasts { position: fixed; inset: auto 0 84px 0; margin: 0 auto; border: 0; background: none; padding: 0 16px; width: fit-content; max-width: 100%; overflow: visible; }
.toasts p { margin-top: 8px; padding: 10px 16px; border-radius: 10px; background: var(--ink); color: var(--bg); box-shadow: var(--lift); }
.toasts p.err { background: #a3221b; color: #fff; }
@media (max-width: 760px) {
  .shell { display: block; padding-bottom: calc(var(--nav) + env(safe-area-inset-bottom)); }
  aside, .long { display: none; }
  .mini { display: block; }
  .top { padding: 8px 14px; padding-top: max(8px, env(safe-area-inset-top)); gap: 10px; }
  .top.plain .search { visibility: hidden; }
  .top .btn { padding: 6px 11px; }
  .search input { font-size: 16px; min-height: 40px; }
  .tabs { display: grid; grid-auto-flow: column; grid-auto-columns: 1fr; position: fixed; inset: auto 0 0 0; z-index: 6; background: var(--surface); border-top: 1px solid var(--line); padding-bottom: env(safe-area-inset-bottom); }
  .tabs a { display: grid; justify-items: center; align-content: center; gap: 2px; height: var(--nav); color: var(--muted); font-size: 11px; }
  .tabs a:hover { text-decoration: none; }
  .tabs a.on { color: var(--accent); font-weight: 600; }
}
</style>
