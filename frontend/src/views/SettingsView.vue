<script setup lang="ts">
import { ref } from 'vue'
import { api, ApiError } from '../api/client'
const oldPwd = ref('')
const newPwd = ref('')
const error = ref('')
const success = ref('')

async function submit() {
  error.value = ''
  success.value = ''
  if (newPwd.value.length < 4) {
    error.value = '新密码至少 4 位'
    return
  }
  try {
    await api.changePassword(oldPwd.value, newPwd.value)
    success.value = '密码已修改'
    oldPwd.value = ''
    newPwd.value = ''
  } catch (e) {
    error.value = e instanceof ApiError ? e.message : '修改失败'
  }
}
</script>

<template>
  <div class="container" style="max-width: 480px">
    <div class="page-header">
      <h1 class="page-title">设置</h1>
    </div>

    <div class="glass" style="padding: 28px">
      <h3 style="margin-bottom: 20px">修改密码</h3>

      <div class="field">
        <label>当前密码</label>
        <input v-model="oldPwd" type="password" autocomplete="current-password" />
      </div>
      <div class="field">
        <label>新密码（至少 4 位）</label>
        <input v-model="newPwd" type="password" autocomplete="new-password" />
      </div>

      <p v-if="error" class="error-text">{{ error }}</p>
      <p v-if="success" class="muted" style="color: #34c759">{{ success }}</p>

      <button class="btn" @click="submit">修改密码</button>
    </div>

    <div class="glass" style="padding: 28px; margin-top: 16px">
      <h3 style="margin-bottom: 12px">关于</h3>
      <p class="muted">
        信用卡账单与年费提醒服务。首次运行的随机密码请查看服务日志。
      </p>
    </div>
  </div>
</template>
