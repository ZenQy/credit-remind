<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useChannelsStore } from '../stores/channels'
import { type Channel, type ChannelInput } from '../api/client'
import { ApiError } from '../api/client'

const channelsStore = useChannelsStore()
const showForm = ref(false)
const editingId = ref<number | null>(null)
const error = ref('')
const testResult = ref('')

interface FormState extends ChannelInput {}

const emptyForm = (): FormState => ({
  name: '',
  url: '',
  content_type: 'json',
  post_data: '{"bank":"{bank}"}',
})

const form = ref<FormState>(emptyForm())

function openCreate() {
  editingId.value = null
  form.value = emptyForm()
  showForm.value = true
}

function openEdit(ch: Channel) {
  editingId.value = ch.id ?? null
  form.value = { ...ch }
  showForm.value = true
}

async function submit() {
  error.value = ''
  try {
    if (editingId.value != null) {
      await channelsStore.update(editingId.value, form.value)
    } else {
      await channelsStore.create(form.value)
    }
    showForm.value = false
  } catch (e) {
    error.value = e instanceof ApiError ? e.message : '保存失败'
  }
}

async function remove(id: number) {
  if (!confirm('确定删除该推送渠道？')) return
  try {
    await channelsStore.remove(id)
  } catch (e) {
    error.value = e instanceof ApiError ? e.message : '删除失败'
  }
}

async function test(id: number) {
  testResult.value = ''
  try {
    await channelsStore.test(id)
    testResult.value = '✅ 测试推送已发送'
  } catch (e) {
    testResult.value = `❌ ${e instanceof ApiError ? e.message : '推送失败'}`
  }
}

onMounted(() => channelsStore.fetch())
</script>

<template>
  <div class="container">
    <div class="page-header">
      <h1 class="page-title">推送渠道</h1>
      <button class="btn" @click="openCreate">+ 添加渠道</button>
    </div>

    <p class="muted" style="margin-bottom: 16px">
      POST data 中使用 <code>{'{bank}'}</code> 作为所属银行占位符，发送时自动替换。
    </p>

    <p v-if="error" class="error-text" style="margin-bottom: 16px">{{ error }}</p>
    <p v-if="testResult" class="muted" style="margin-bottom: 16px">{{ testResult }}</p>

    <div v-if="channelsStore.loading" class="empty">加载中…</div>
    <div v-else-if="channelsStore.channels.length === 0" class="glass empty">
      还没有推送渠道，点击右上角添加
    </div>

    <div v-else class="grid cols-2">
      <div v-for="ch in channelsStore.channels" :key="ch.id" class="glass card-item">
        <div class="bank-row">
          <span class="bank-name">{{ ch.name }}</span>
          <div style="display: flex; gap: 8px">
            <button class="btn secondary" style="padding: 6px 14px" @click="test(ch.id)">测试</button>
            <button class="btn secondary" style="padding: 6px 14px" @click="openEdit(ch)">编辑</button>
            <button class="btn danger" style="padding: 6px 14px" @click="remove(ch.id)">删除</button>
          </div>
        </div>
        <div class="meta-row">
          <span class="tag">{{ ch.content_type === 'json' ? 'JSON' : 'Form' }}</span>
          <span>{{ ch.url }}</span>
        </div>
        <div class="field" style="margin-bottom: 0">
          <label>POST data 模板</label>
          <textarea :value="ch.post_data" readonly></textarea>
        </div>
      </div>
    </div>

    <div v-if="showForm" class="modal-mask" @click.self="showForm = false">
      <div class="glass modal">
        <h3>{{ editingId != null ? '编辑渠道' : '添加渠道' }}</h3>

        <div class="field">
          <label>渠道名称 *</label>
          <input v-model="form.name" placeholder="如：企业微信机器人" />
        </div>

        <div class="field">
          <label>推送地址（URL）*</label>
          <input v-model="form.url" placeholder="https://example.com/hook" />
        </div>

        <div class="field">
          <label>POST 格式 *</label>
          <div class="radio-group">
            <label>
              <input v-model="form.content_type" type="radio" value="json" />
              <span>JSON</span>
            </label>
            <label>
              <input v-model="form.content_type" type="radio" value="form" />
              <span>x-www-form-urlencoded</span>
            </label>
          </div>
        </div>

        <div class="field">
          <label>POST data 模板 *（{<span style="color: #ff3b30">'{'</span>bank}<span style="color: #ff3b30">}</span> 为银行占位符）</label>
          <textarea v-model="form.post_data">{{ form.post_data }}</textarea>
        </div>

        <p class="muted">
          JSON 格式示例：{"bank":"{bank}","amount":100}<br />
          Form 格式示例：bank={bank}&amp;amount=100
        </p>

        <p v-if="error" class="error-text">{{ error }}</p>

        <div class="modal-actions">
          <button class="btn secondary" @click="showForm = false">取消</button>
          <button class="btn" @click="submit">保存</button>
        </div>
      </div>
    </div>
  </div>
</template>
