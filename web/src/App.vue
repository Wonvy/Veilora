<script setup lang="ts">
import { computed, provide, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import CustomerForm from './components/CustomerForm.vue'
import OrderForm from './components/OrderForm.vue'
import Icon from './components/Icon.vue'
import Modal from './components/Modal.vue'
import { t } from './i18n'
import { post } from './api'
import { useSort } from './sort'
import { app, asking, boot, canOpen, firstPage, isOwner, logoUrl, may, roleName, setTheme, theme, toasts } from './store'
import Tour from './components/Tour.vue'
import ScanButton from './components/ScanButton.vue'
import StatusBar from './components/StatusBar.vue'
import UpdateDialog from './components/UpdateDialog.vue'
import { update } from './update'
import Login from './views/Login.vue'
import Welcome from './views/Welcome.vue'

const route = useRoute(), router = useRouter()
const adding = ref(false)
provide('add', () => (adding.value = true))
const ordering = ref<{ customer?: any; product?: any } | null>(null)
provide('order', (p = {}) => (ordering.value = p))
const DAILY = [['/', 'home'], ['/customers', 'people'], ['/fittings', 'fittings', 'fitting'], ['/orders', 'orders', 'order'], ['/products', 'products', 'dress'], ['/calendar', 'calendar']]
// The daily pages can be put in any order.
const { order: sorted, held, shift, on: sorting, click: dropped } = useSort('nav', DAILY.map(([p]) => p))
const groups = computed(() => [
  { name: '', items: sorted.value.filter(canOpen).map((p) => DAILY.find((x) => x[0] === p)!) },
  { name: 'nav.insights', items: [['/board', 'board'], ['/graph', 'graph'], [app.partners.length ? '/commissions' : '/partners', 'partners', 'shop']].filter(([p]) => canOpen(p)) },
  { name: 'nav.system', items: [['/help', 'help'], ['/settings', 'settings']] },
].filter((g) => g.items.length))
// Whoever signs in may land on a page that is not for them.
watch(() => app.user, (u) => { if (u && !canOpen(route.path)) router.replace(firstPage()) })
const nav = computed(() => groups.value.flatMap((g) => g.items))
const THEMES = [['light', 'sun'], ['dark', 'moon'], ['system', 'screen']] as const
const active = (p: string) => (p === '/' ? route.path === '/' : route.path.startsWith(p) || (['/commissions', '/partners'].includes(p) && ['/commissions', '/shops', '/partners'].includes(route.path)))
// Another tab of the settings is still the same page: only what is beside the menu changes.
const place = computed(() => (route.path.startsWith('/settings') ? '/settings' : route.path))
const LISTS = ['/customers', '/fittings', '/orders', '/products']
const showSearch = computed(() => route.path === '/' || LISTS.includes(route.path))
const showAddCustomer = computed(() => may('customers.edit') && !['/fittings', '/orders', '/products'].some((p) => route.path === p || route.path.startsWith(`${p}/`)))
const scopeMeta = {
  fittings: { path: '/fittings', label: 'nav.fittings', hint: 'fit.find' },
  orders: { path: '/orders', label: 'nav.orders', hint: 'search.orders' },
  products: { path: '/products', label: 'nav.products', hint: 'search.products' },
  customers: { path: '/customers', label: 'nav.people', hint: 'search.hint' },
} as const
const searchScope = computed<keyof typeof scopeMeta>(() => {
  if (route.path.startsWith('/fittings')) return 'fittings'
  if (route.path.startsWith('/orders')) return 'orders'
  if (route.path.startsWith('/products')) return 'products'
  if (!may('customers.view') && may('fittings.view')) return 'fittings'
  return 'customers'
})
const searchTarget = computed(() => scopeMeta[searchScope.value])
const hint = computed(() => t(searchTarget.value.hint))

// New staff are shown around once, on the home page because everything it points at is there.
const guiding = computed(() => !!app.user && !app.fresh && !app.toured && route.path === '/' && !adding.value && !ordering.value)
function toured() { app.toured = true; post('/api/me/toured').catch(() => {}) }

// The shop's own logo or name. Veilora's stands in the status bar only.
const named = computed(() => app.branding.name !== 'Veilora')

// The menu's width, remembered on this device.
const WIDTH = 248, wide = (n: number) => Math.round(Math.max(190, Math.min(380, n)))
const side = ref(wide(Number(localStorage.getItem('side')) || WIDTH))
function resize(n: number, keep = true) { side.value = wide(n); if (keep) localStorage.setItem('side', String(side.value)) }
const grab = (e: PointerEvent) => { if (e.button === 0) (e.currentTarget as Element).setPointerCapture(e.pointerId) }
const drag = (e: PointerEvent) => { if ((e.currentTarget as Element).hasPointerCapture(e.pointerId)) resize(e.clientX, false) }

const q = ref('')
let timer = 0, typing = false
watch(() => route.path, () => { clearTimeout(timer); typing = false })
watch(() => route.fullPath, () => { if (LISTS.includes(route.path)) q.value = String(route.query.q ?? ''); else if (!typing) q.value = '' }, { immediate: true })

function search() {
  typing = true
  clearTimeout(timer)
  const target = searchTarget.value.path
  timer = window.setTimeout(() => {
    typing = false
    if (route.path === target) router.replace({ query: { ...route.query, q: q.value || undefined, page: undefined } })
    else if (q.value) router.push({ path: target, query: { q: q.value } })
  }, 220)
}
</script>
<template>
  <div v-if="!app.ready" class="boot"><p>{{ app.failed }}</p><button class="btn" @click="boot">{{ t('retry') }}</button></div>
  <Login v-else-if="!app.user" />
  <Welcome v-else-if="app.fresh" />
  <RouterView v-else-if="['/print', '/slip'].includes(route.path)" />
  <div v-else class="shell" :style="{ '--menu': `${side}px` }">
    <aside><div class="rail">
      <RouterLink v-if="app.branding.logo" to="/" class="brand" :title="app.branding.name"><img :src="logoUrl()" :alt="app.branding.name" /></RouterLink>
      <RouterLink v-else-if="named" to="/" class="brand word">{{ app.branding.name }}</RouterLink>
      <RouterLink v-else-if="isOwner()" to="/settings/brand" class="brand add"><Icon name="plus" />{{ t('brand.upload') }}</RouterLink>
      <nav v-on="sorting" @click.capture="dropped"><template v-for="g in groups" :key="g.name"><p v-if="g.name" class="group">{{ t(g.name) }}</p><RouterLink v-for="[p, i, icon] in g.items" :key="p" :to="p" :data-tour="i" :data-sort="g.name ? undefined : p" :data-tip="t(`status.tip_nav_${i}`)" :aria-keyshortcuts="g.name ? undefined : 'Alt+ArrowUp Alt+ArrowDown'" :class="{ on: active(p), held: held === p }" :style="held === p ? { translate: `0 ${shift}px` } : undefined"><span class="ico"><Icon :name="icon ?? i" /></span><span class="name">{{ t(`nav.${i}`) }}</span></RouterLink></template></nav>
      <div class="foot"><RouterLink to="/settings/me" class="me" :data-tip="t('status.tip_me')"><span class="who"><b>{{ app.user.name }}</b><span>{{ roleName({ code: app.user.role, name: app.user.role_name }) }}</span></span></RouterLink></div></div>
      <div class="edge" role="separator" aria-orientation="vertical" tabindex="0" :aria-label="t('resize')" :data-tip="t('status.tip_resize')" :aria-valuenow="side" aria-valuemin="190" aria-valuemax="380"
        @pointerdown="grab" @pointermove="drag" @lostpointercapture="resize(side)" @dblclick="resize(WIDTH)" @keydown.left.prevent="resize(side - 16)" @keydown.right.prevent="resize(side + 16)" />
    </aside>
    <div class="main">
      <header class="top" :class="{ plain: !showSearch }">
        <RouterLink to="/" class="mini"><img v-if="app.branding.logo" :src="logoUrl()" :alt="app.branding.name" /><template v-else-if="named">{{ app.branding.name }}</template></RouterLink>
        <label v-if="may('customers.view') || may('fittings.view') || LISTS.includes(route.path)" class="search" data-tour="search" :data-tip="`${t(searchTarget.label)}：${hint}`"><Icon name="search" /><span class="scope-tag">{{ t(searchTarget.label) }}</span><input v-model="q" type="search" :placeholder="hint" :aria-label="`${t(searchTarget.label)} ${hint}`" autocomplete="off" @input="search" /></label>
        <span v-else class="grow" />
        <ScanButton data-tour="scan" />
        <button v-if="showAddCustomer" class="btn" data-tour="add" :data-tip="t('status.tip_add')" @click="adding = true"><Icon name="plus" /><span class="long">{{ t('customer.add') }}</span></button>
        <div class="themes" role="group" :aria-label="t('set.theme')"><button v-for="[x, icon] in THEMES" :key="x" type="button" :class="{ on: theme === x }" :aria-pressed="theme === x" :aria-label="t(`theme.${x}`)" :title="t(`theme.${x}`)" @click="setTheme(x)"><Icon :name="icon" /></button></div>
      </header>
      <main><RouterView :key="place" /></main>
      <StatusBar />
    </div>
    <nav class="tabs"><RouterLink v-for="[p, i, icon] in nav.filter(([p]) => !['/help', '/graph', '/board', '/commissions', '/partners'].includes(p))" :key="p" :to="p" :data-tour="p === '/settings' ? 'help' : i" :class="{ on: active(p) }"><Icon :name="icon ?? i" /><span>{{ t(p === '/settings' ? 'nav.more' : `nav.${i}`) }}</span></RouterLink></nav>
    <UpdateDialog v-if="update.open && update.data?.found" />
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
.shell { --status: 32px; --top-h: calc(58px + var(--cap)); --rest-of-menu: 590px; display: grid; grid-template-columns: var(--menu) minmax(0, 1fr); min-height: 100dvh; }
[data-touch] .shell { --status: calc(46px + env(safe-area-inset-bottom)); --top-h: calc(68px + var(--cap)); --rest-of-menu: 762px; }
aside { position: sticky; top: 0; height: 100dvh; padding: 0; }
.main { display: flex; flex-direction: column; min-height: 100dvh; min-width: 0; }
.main > main { flex: 1 0 auto; }
.rail { height: 100%; padding: 16px 12px 10px; display: flex; flex-direction: column; gap: 14px; overflow: hidden; border-right: 1px solid var(--line); background: var(--bg); --hi: var(--sunken); }
/* As wide as the menu, yet never so tall that the menu itself has no room. */
.brand { flex: none; display: block; color: var(--ink); }
.brand:hover, .mini:hover { text-decoration: none; }
.brand img { display: block; width: 100%; max-height: clamp(56px, 100dvh - var(--rest-of-menu), var(--menu) - 42px); object-fit: contain; border-radius: var(--r); }
/* Logos are mostly dark on nothing, so at night they keep a piece of the light paper beneath them. */
[data-theme='dark'] :is(.brand, .mini) img { padding: 6px; background: #f0efed; }
.word { padding: 6px 10px; font: 700 24px/1.25 var(--display); letter-spacing: -.025em; overflow-wrap: anywhere; }
.add { display: flex; align-items: center; justify-content: center; gap: 8px; min-height: 84px; border-radius: var(--r); background: var(--sunken); color: var(--muted); transition: background .18s, color .18s; }
.add:hover { background: var(--hi); color: var(--accent); }
.mini { max-width: 34vw; color: var(--ink); font: 600 16px/1.25 var(--display); }
.mini:empty { display: none !important; }
.mini img { display: block; height: 44px; max-width: 100%; object-fit: contain; border-radius: var(--r-s); }
/* In a low window only the menu scrolls; the logo and the account stay in sight. */
aside nav { flex: 1; min-height: 0; display: grid; align-content: start; gap: 2px; margin: -3px; padding: 3px; overflow-y: auto; scrollbar-width: none; }
aside nav a { display: flex; align-items: center; gap: 10px; padding: 3px 6px; border: 1px solid transparent; border-radius: var(--r-s); color: var(--muted); font-weight: 500; transition: background .15s, color .15s; }
.ico { flex: none; display: grid; place-items: center; width: 28px; height: 28px; border-radius: var(--r-s); transition: color .15s; }
.name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.group { padding: 22px 10px 6px; color: var(--muted); font-size: 11.5px; letter-spacing: .04em; opacity: .75; }
aside nav a:hover { color: var(--ink); background: color-mix(in oklab, var(--sunken) 65%, transparent); text-decoration: none; }
aside nav a:active { background: var(--sunken); }
aside nav a.on { background: var(--sunken); color: var(--ink); font-weight: 600; }
aside nav a.held { position: relative; z-index: 1; border-color: var(--line); background: var(--surface); color: var(--ink); box-shadow: var(--lift); cursor: grabbing; transition: none; }
[data-sort] { -webkit-touch-callout: none; user-select: none; }
.foot { flex: none; padding: 10px 0 0; border-top: 1px solid var(--line); }
.me { display: flex; align-items: center; gap: 10px; min-width: 0; padding: 7px 10px; border-radius: var(--r-s); color: var(--ink); transition: background .15s; } .me:hover { background: var(--sunken); text-decoration: none; }
.who { display: grid; min-width: 0; line-height: 1.3; } .who > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .who span { color: var(--muted); font-size: 12px; }
.themes { flex: none; display: flex; gap: 2px; padding: 3px; border-radius: var(--r); background: var(--sunken); }
.themes button { display: grid; place-items: center; width: 32px; height: 30px; padding: 0; border: 0; border-radius: var(--r-s); background: none; color: var(--muted); transition: background .15s, color .15s; } .themes svg { width: 16px; height: 16px; }
.themes button:hover { color: var(--ink); } .themes .on { background: var(--surface); box-shadow: 0 0 0 1px var(--line); color: var(--ink); }
[data-touch] .themes button { width: 44px; height: 38px; }
/* In the program's window it stands in the title strip, beside the buttons of the window. */
[data-framed] .themes { position: absolute; top: 4px; right: calc(var(--win) + 10px); padding: 0; background: none; }
[data-framed] .themes button, [data-framed][data-touch] .themes button { width: 32px; height: 26px; }
.top { position: sticky; top: 0; z-index: 5; display: flex; gap: 12px; align-items: center; min-height: var(--top-h); padding: calc(12px + var(--cap)) 28px 10px; background: var(--bg); justify-content: space-between; }
.search { flex: 1; min-width: 0; max-width: 460px; display: flex; align-items: center; gap: 8px; padding: 0 11px; border-radius: var(--r); background: var(--surface); box-shadow: var(--rest); color: var(--muted); transition: background .18s, box-shadow .18s; }
.scope-tag { flex: none; display: inline-flex; align-items: center; height: 20px; padding: 0 6px; border-radius: var(--r-s); background: var(--sunken); color: var(--muted); font-size: 11.5px; font-weight: 500; }
.search:focus-within { background: var(--hi); box-shadow: var(--rest), 0 0 0 1px var(--accent); }
.search input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; min-height: 36px; color: var(--ink); }
.edge { position: absolute; inset: 0 -5px 0 auto; width: 10px; z-index: 6; cursor: col-resize; touch-action: none; outline: 0; }
.edge::after { content: ''; position: absolute; inset: 0 4px; background: var(--accent); opacity: 0; transition: opacity .15s; }
.edge:is(:hover, :active, :focus-visible)::after { opacity: .45; }
[data-touch] .edge { width: 24px; right: -12px; } [data-touch] .edge::after { inset: 0 11px; }
.mini, .tabs { display: none; }
.toasts { position: fixed; inset: auto 0 84px 0; margin: 0 auto; border: 0; background: none; padding: 0 16px; width: fit-content; max-width: 100%; overflow: visible; }
.toasts p { animation: rise .22s ease-out; margin-top: 8px; padding: 10px 16px; border-radius: var(--r); background: var(--ink); color: var(--bg); box-shadow: var(--lift); }
.toasts p.err { background: #a3221b; color: #fff; }
[data-touch] aside nav a { min-height: 48px; }
[data-touch] .search input { min-height: 44px; font-size: 16px; }
[data-touch] .brand, [data-touch] .mini { min-height: 44px; }
[data-touch] .mini { display: none; align-items: center; }
[data-touch] .top { padding-top: calc(max(14px, env(safe-area-inset-top)) + var(--cap)); }
/* An upright tablet keeps its width for the content: the menu becomes a narrow strip of icons with names. */
@media (min-width: 761px) and (max-width: 1100px) {
  [data-touch] .shell { --menu: 92px !important; grid-template-columns: 92px minmax(0, 1fr); }
  [data-touch] .edge { display: none; }
  [data-touch] aside { padding: 0; }
  [data-touch] .rail { padding: max(10px, env(safe-area-inset-top)) 6px 8px; gap: 12px; } [data-touch] .group, [data-touch] .foot { display: none; } [data-touch] .ico { height: 26px; }
  [data-touch] .brand img { max-height: 80px; }
  [data-touch] .brand:not(:has(img)) { padding: 6px 2px; font-size: 14px; text-align: center; }
  [data-touch] .add { flex-direction: column; }
  [data-touch] aside nav a { flex-direction: column; justify-content: center; gap: 2px; min-height: 60px; padding: 6px 2px; font-size: 13px; text-align: center; }
}
@media (max-width: 760px) {
  .shell, [data-touch] .shell { --status: 0px; display: block; padding-bottom: calc(var(--nav) + env(safe-area-inset-bottom)); }
  aside, .long { display: none; }
  .mini, [data-touch] .mini { display: flex; align-items: center; }
  .top, [data-touch] .top { padding: calc(max(8px, env(safe-area-inset-top)) + var(--cap)) 18px 8px; gap: 10px; }
  :root:not([data-framed]) .themes { display: none; }
  .top.plain .search { visibility: hidden; }
  .top .btn { padding: 6px 11px; }
  .search input { font-size: 16px; min-height: 40px; }
  .tabs { display: grid; grid-auto-flow: column; grid-auto-columns: 1fr; position: fixed; inset: auto 0 0 0; z-index: 6; background: var(--hi); box-shadow: 0 -1px 0 var(--line); padding-bottom: env(safe-area-inset-bottom); }
  .tabs a { display: grid; justify-items: center; align-content: center; gap: 2px; height: var(--nav); color: var(--muted); font-size: 11px; }
  .tabs a:hover { text-decoration: none; }
  .tabs a svg { transition: translate .18s; } .tabs a:active svg { translate: 0 2px; }
  .tabs a.on { color: var(--ink); font-weight: 600; } .tabs a.on svg { translate: 0 -1px; }
}
</style>
