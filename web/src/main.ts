import { createApp } from 'vue'
import { createRouter, createWebHistory } from 'vue-router'
import BlogApp from './pages/BlogApp.vue'
import { refreshTheme, restoreTheme } from './theme'
import { beginActivity, endActivity } from './ui/progress'
import { installRipple } from './ui/ripple'
import { installSpotlight } from './ui/spotlight'
import './styles/blog-base.css'
import './styles/material.css'
import './styles/markdown.css'
import './styles/blog-community.css'

restoreTheme()
void refreshTheme()
installRipple()
installSpotlight()

const router = createRouter({
  history: createWebHistory(),
  scrollBehavior(to, from, saved) {
    if (to.name === 'home' && from.name === 'home') return false
    // Pages swap with an out-in transition; restore once the new one renders.
    return new Promise(resolve => window.setTimeout(() => resolve(saved ?? { top: 0 }), to.path === from.path ? 0 : 160))
  },
  routes: [
    { path: '/', name: 'home', component: () => import('./pages/BlogHome.vue') },
    { path: '/login', name: 'login', component: () => import('./pages/BlogAuth.vue') },
    { path: '/register', name: 'register', component: () => import('./pages/BlogAuth.vue') },
    { path: '/links', name: 'links', component: () => import('./pages/BlogLinks.vue') },
    { path: '/guestbook', name: 'guestbook', component: () => import('./pages/BlogGuestbook.vue') },
    { path: '/manage', name: 'manage', component: () => import('./pages/BlogManage.vue') },
  ],
})

// Lazily loaded pages drive the top progress bar.
let navigating = false
router.beforeEach((to, from) => {
  if (!navigating && to.path !== from.path) { navigating = true; beginActivity() }
})
const finish = () => { if (navigating) { navigating = false; endActivity() } }
router.afterEach(finish)
router.onError(finish)

createApp(BlogApp).use(router).mount('#app')
