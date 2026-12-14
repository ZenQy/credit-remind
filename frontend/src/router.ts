import { createRouter, createWebHistory } from 'vue-router'
import { useAuthStore } from './stores/auth'

const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', redirect: '/cards' },
    { path: '/login', name: 'login', component: () => import('./views/LoginView.vue') },
    { path: '/cards', name: 'cards', component: () => import('./views/CardsView.vue'), meta: { auth: true } },
    { path: '/channels', name: 'channels', component: () => import('./views/ChannelsView.vue'), meta: { auth: true } },
    { path: '/settings', name: 'settings', component: () => import('./views/SettingsView.vue'), meta: { auth: true } },
  ],
})

// 未登录统一跳转登录页
router.beforeEach(async (to) => {
  const auth = useAuthStore()
  if (to.meta.auth && !auth.authenticated) {
    await auth.fetchMe()
    if (!auth.authenticated) return { name: 'login' }
  }
  return true
})

export { router }
