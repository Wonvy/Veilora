import { createApp } from 'vue'
import { createRouter, createWebHistory } from 'vue-router'
import { setLogoutHandler } from './api'
import App from './App.vue'
import { app, boot, canOpen, firstPage, picked, settingsTabs } from './store'
import './styles.css'

const router = createRouter({
  history: createWebHistory(),
  scrollBehavior: (_to, _from, saved) => saved ?? { top: 0 },
  routes: [
    { path: '/', component: () => import('./views/Home.vue') },
    { path: '/customers', component: () => import('./views/Customers.vue') },
    { path: '/customers/:id(\\d+)', component: () => import('./views/Customer.vue') },
    { path: '/duplicates', component: () => import('./views/Duplicates.vue') },
    { path: '/fittings', component: () => import('./views/Fittings.vue') },
    { path: '/fittings/:id(\\d+)', component: () => import('./views/Fitting.vue') },
    { path: '/orders', component: () => import('./views/Orders.vue') },
    { path: '/orders/:id(\\d+)', component: () => import('./views/Order.vue') },
    { path: '/products', component: () => import('./views/Products.vue') },
    { path: '/products/:id(\\d+)', component: () => import('./views/Product.vue') },
    { path: '/rewards', component: () => import('./views/Rewards.vue') },
    { path: '/commissions', component: () => import('./views/Commissions.vue') },
    { path: '/slip', component: () => import('./views/Slip.vue') },
    { path: '/shops', component: () => import('./views/Shops.vue') },
    { path: '/partners', component: () => import('./views/Partners.vue') },
    { path: '/settings/partners', redirect: '/partners' },
    { path: '/board', component: () => import('./views/Board.vue') },
    { path: '/print', component: () => import('./views/Print.vue') },
    { path: '/calendar', component: () => import('./views/Calendar.vue') },
    { path: '/graph', component: () => import('./views/Graph.vue') },
    { path: '/help/:topic?', component: () => import('./views/Help.vue') },
    { path: '/settings/:tab?', component: () => import('./views/Settings.vue') },
    { path: '/:rest(.*)', redirect: '/' },
  ],
})
router.beforeEach((to) => {
  if (!app.user) return
  if (!canOpen(to.path)) return firstPage()
  if (to.params.tab && !settingsTabs().includes(String(to.params.tab))) return '/settings'
})
addEventListener('contextmenu', (e) => { if (!(e.target as Element).closest?.('input, textarea')) e.preventDefault() })
setLogoutHandler(() => { app.user = null; picked.clear() })
boot().then(() => createApp(App).use(router).mount('#app'))
