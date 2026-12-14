<script setup lang="ts">
import { useAuthStore } from './stores/auth'

const auth = useAuthStore()
</script>

<template>
  <nav class="top-nav glass">
    <span class="page-title">💳 信用卡提醒</span>
    <div class="top-nav-links">
      <router-link to="/cards">卡片</router-link>
      <router-link to="/channels">渠道</router-link>
      <router-link to="/settings">设置</router-link>
      <button v-if="auth.authenticated" class="btn secondary" @click="auth.logout().then(() => $router.push('/login'))">退出</button>
    </div>
  </nav>
  <router-view />

  <nav v-if="auth.authenticated" class="bottom-nav glass">
    <router-link to="/cards">卡片</router-link>
    <router-link to="/channels">渠道</router-link>
    <router-link to="/settings">设置</router-link>
  </nav>
</template>
