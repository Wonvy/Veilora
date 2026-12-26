import { createApp } from 'vue'
import { createRouter, createWebHistory } from 'vue-router'
import { setLogoutHandler } from './api'
import App from './App.vue'
import { app, boot, isManager, isOwner } from './store'
import './styles.css'

const router = createRouter({
  history: createWebHistory(),
  scrollBehavior: (_to, _from, saved) => saved ?? { top: 0 },
  routes: [
    { path: '/', component: () => import('./views/Home.vue') },
    { path: '/customers', component: () => import('./views/Customers.vue') },
    { path: '/customers/:id(\\d+)', component: () => import('./views/Customer.vue') },
    { path: '/orders', component: () => import('./views/Orders.vue') },
    { path: '/orders/:id(\\d+)', component: () => import('./views/Order.vue') },
    { path: '/products', component: () => import('./views/Products.vue') },
    { path: '/products/:id(\\d+)', component: () => import('./views/Product.vue') },
    { path: '/rewards', component: () => import('./views/Rewards.vue') },
    { path: '/calendar', component: () => import('./views/Calendar.vue') },
    { path: '/graph', component: () => import('./views/Graph.vue') },
    { path: '/help/:topic?', component: () => import('./views/Help.vue') },
    { path: '/settings/:tab?', component: () => import('./views/Settings.vue') },
    { path: '/:rest(.*)', redirect: '/' },
  ],
})
router.beforeEach((to) => {
  const tab = String(to.params.tab ?? '')
  if (app.user && ((to.path === '/rewards' && !isManager()) || (['data', 'lists'].includes(tab) && !isManager()) || (['users', 'rental', 'brand', 'languages', 'backup', 'update', 'audit'].includes(tab) && !isOwner()))) return '/settings'
})
addEventListener('contextmenu', (e) => { if (!(e.target as Element).closest?.('input, textarea')) e.preventDefault() })
setLogoutHandler(() => (app.user = null))
boot().then(() => createApp(App).use(router).mount('#app'))
