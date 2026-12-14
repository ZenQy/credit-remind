<script setup lang="ts">
import { ref } from 'vue'
import { useRouter } from 'vue-router'
import { useAuthStore } from '../stores/auth'
import { ApiError } from '../api/client'

const password = ref('')
const error = ref('')
const loading = ref(false)
const auth = useAuthStore()
const router = useRouter()

async function submit() {
  error.value = ''
  loading.value = true
  try {
    await auth.login(password.value)
    router.push('/cards')
  } catch (e) {
    error.value = e instanceof ApiError ? e.message : '登录失败'
  } finally {
    loading.value = false
  }
}
</script>

<template>
  <div class="container" style="max-width: 420px; padding-top: 12vh">
    <div class="glass" style="padding: 36px 32px">
      <h1 class="page-title" style="text-align: center; margin-bottom: 8px">💳 信用卡提醒</h1>
      <p class="muted" style="text-align: center; margin-bottom: 28px">
        输入密码进入服务
      </p>
      <form @submit.prevent="submit">
        <div class="field">
          <label>密码</label>
          <input
            v-model="password"
            type="password"
            placeholder="请输入密码"
            autocomplete="current-password"
            autofocus
          />
        </div>
        <p v-if="error" class="error-text">{{ error }}</p>
        <button class="btn" type="submit" :disabled="loading || !password" style="width: 100%">
          {{ loading ? '登录中…' : '进入' }}
        </button>
      </form>
      <p class="muted" style="text-align: center; margin-top: 18px; font-size: 12px">
        首次运行的随机密码请查看服务日志
      </p>
    </div>
  </div>
</template>
