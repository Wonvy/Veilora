<script setup lang="ts">
import { computed, provide, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import CustomerForm from './components/CustomerForm.vue'
import OrderForm from './components/OrderForm.vue'
import Icon from './components/Icon.vue'
import Modal from './components/Modal.vue'
import { t } from './i18n'
import { post } from './api'
import { app, asking, boot, logoUrl, toasts } from './store'
import Tour from './components/Tour.vue'
import ScanButton from './components/ScanButton.vue'
import Login from './views/Login.vue'
import Welcome from './views/Welcome.vue'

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

// New staff are shown around once, on the home page because everything it points at is there.
const guiding = computed(() => !!app.user && !app.fresh && !app.toured && route.path === '/' && !adding.value && !ordering.value)
function toured() { app.toured = true; post('/api/me/toured').catch(() => {}) }

// The menu's width, remembered on this device.
const WIDTH = 216, wide = (n: number) => Math.round(Math.max(150, Math.min(380, n)))
const side = ref(wide(Number(localStorage.getItem('side')) || WIDTH))
function resize(n: number, keep = true) { side.value = wide(n); if (keep) localStorage.setItem('side', String(side.value)) }
const grab = (e: PointerEvent) => { if (e.button === 0) (e.currentTarget as Element).setPointerCapture(e.pointerId) }
const drag = (e: PointerEvent) => { if ((e.currentTarget as Element).hasPointerCapture(e.pointerId)) resize(e.clientX, false) }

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
  <Welcome v-else-if="app.fresh" />
  <div v-else class="shell" :style="{ '--menu': `${side}px` }">
    <aside>
      <RouterLink to="/" class="brand"><img :src="logoUrl()" alt="" /><span>{{ app.branding.name }}</span></RouterLink>
      <nav><RouterLink v-for="[p, i, icon] in nav" :key="p" :to="p" :data-tour="i" :class="{ on: active(p) }"><Icon :name="icon ?? i" />{{ t(`nav.${i}`) }}</RouterLink></nav>
      <p class="me small muted">{{ app.user.name }} · {{ t(`role.${app.user.role}`) }}</p>
      <div class="edge" role="separator" aria-orientation="vertical" tabindex="0" :aria-label="t('resize')" :title="t('resize')" :aria-valuenow="side" aria-valuemin="150" aria-valuemax="380"
        @pointerdown="grab" @pointermove="drag" @lostpointercapture="resize(side)" @dblclick="resize(WIDTH)" @keydown.left.prevent="resize(side - 16)" @keydown.right.prevent="resize(side + 16)" />
    </aside>
    <div class="main">
      <header class="top" :class="{ plain: !showSearch }">
        <RouterLink to="/" class="mini"><img :src="logoUrl()" :alt="app.branding.name" /></RouterLink>
        <label class="search" data-tour="search"><Icon name="search" /><input v-model="q" type="search" :placeholder="hint" :aria-label="hint" autocomplete="off" @input="search" /></label>
        <ScanButton data-tour="scan" />
        <button class="btn" data-tour="add" @click="adding = true"><Icon name="plus" /><span class="long">{{ t('customer.add') }}</span></button>
      </header>
      <main><RouterView :key="route.path" /></main>
    </div>
    <nav class="tabs"><RouterLink v-for="[p, i, icon] in nav.filter(([p]) => p !== '/help' && p !== '/graph')" :key="p" :to="p" :data-tour="p === '/settings' ? 'help' : i" :class="{ on: active(p) }"><Icon :name="icon ?? i" /><span>{{ t(p === '/settings' ? 'nav.more' : `nav.${i}`) }}</span></RouterLink></nav>
    <Tour v-if="guiding" @done="toured" />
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
.shell { display: grid; grid-template-columns: var(--menu) minmax(0, 1fr); min-height: 100dvh; }
aside { position: sticky; top: 0; height: 100dvh; padding: 18px 12px; display: flex; flex-direction: column; gap: 20px; background: var(--tint); }
.brand { display: flex; align-items: center; gap: 10px; padding: 0 8px; color: var(--ink); font-size: 16px; font-weight: 650; line-height: 1.3; }
.brand:hover { text-decoration: none; }
.brand img, .mini img { width: 34px; height: 34px; object-fit: contain; border-radius: var(--r-s); flex: none; display: block; }
.brand span { min-width: 0; overflow-wrap: anywhere; }
aside nav { display: grid; gap: 2px; }
aside nav a { display: flex; align-items: center; gap: 11px; padding: 9px 10px; border-radius: var(--r); color: var(--muted); }
aside nav a:hover { color: var(--ink); text-decoration: none; }
aside nav a.on { color: var(--accent); font-weight: 600; }
.me { margin-top: auto; padding: 0 10px; }
.top { position: sticky; top: 0; z-index: 5; display: flex; gap: 12px; align-items: center; padding: 14px max(32px, calc(var(--win, 0px) + 12px)) 14px 32px; background: var(--bg); justify-content: space-between; }
.search { flex: 1; max-width: 460px; display: flex; align-items: center; gap: 8px; padding: 0 11px; border-radius: var(--r); background: var(--sunken); color: var(--muted); }
.search:focus-within { box-shadow: 0 0 0 1px var(--accent); }
.search input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; min-height: 36px; color: var(--ink); }
.edge { position: absolute; inset: 0 -5px 0 auto; width: 10px; z-index: 6; cursor: col-resize; touch-action: none; outline: 0; }
.edge::after { content: ''; position: absolute; inset: 0 4px; background: var(--accent); opacity: 0; transition: opacity .15s; }
.edge:is(:hover, :active, :focus-visible)::after { opacity: .45; }
[data-touch] .edge { width: 24px; right: -12px; } [data-touch] .edge::after { inset: 0 11px; }
.mini, .tabs { display: none; }
.toasts { position: fixed; inset: auto 0 84px 0; margin: 0 auto; border: 0; background: none; padding: 0 16px; width: fit-content; max-width: 100%; overflow: visible; }
.toasts p { margin-top: 8px; padding: 10px 16px; border-radius: var(--r); background: var(--ink); color: var(--bg); box-shadow: var(--lift); }
.toasts p.err { background: #a3221b; color: #fff; }
[data-touch] aside nav a { min-height: 48px; }
[data-touch] .search input { min-height: 44px; font-size: 16px; }
[data-touch] .brand, [data-touch] .mini { min-height: 44px; }
[data-touch] .mini { display: none; align-items: center; }
[data-touch] .top { padding-top: max(14px, env(safe-area-inset-top)); }
/* An upright tablet keeps its width for the content: the menu becomes a narrow strip of icons with names. */
@media (min-width: 761px) and (max-width: 1100px) {
  [data-touch] .shell { grid-template-columns: 92px minmax(0, 1fr); }
  [data-touch] .edge { display: none; }
  [data-touch] aside { padding: max(14px, env(safe-area-inset-top)) 6px 14px; gap: 14px; overflow-y: auto; }
  [data-touch] .brand { justify-content: center; padding: 0; }
  [data-touch] .brand span, [data-touch] .me { display: none; }
  [data-touch] aside nav a { flex-direction: column; justify-content: center; gap: 3px; min-height: 60px; padding: 6px 2px; font-size: 13px; text-align: center; }
}
@media (max-width: 760px) {
  .shell { display: block; padding-bottom: calc(var(--nav) + env(safe-area-inset-bottom)); }
  aside, .long { display: none; }
  .mini, [data-touch] .mini { display: flex; align-items: center; }
  .top { background: var(--tint); padding: 8px 18px; padding-top: max(8px, env(safe-area-inset-top)); gap: 10px; }
  [data-framed] .top { padding-top: 42px; }
  .top .search { background: var(--surface); }
  .top.plain .search { visibility: hidden; }
  .top .btn { padding: 6px 11px; }
  .search input { font-size: 16px; min-height: 40px; }
  .tabs { display: grid; grid-auto-flow: column; grid-auto-columns: 1fr; position: fixed; inset: auto 0 0 0; z-index: 6; background: var(--bg); padding-bottom: env(safe-area-inset-bottom); }
  .tabs a { display: grid; justify-items: center; align-content: center; gap: 2px; height: var(--nav); color: var(--muted); font-size: 11px; }
  .tabs a:hover { text-decoration: none; }
  .tabs a.on { color: var(--accent); font-weight: 600; }
}
</style>
