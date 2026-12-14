<script setup lang="ts">
import { onMounted, ref, computed } from 'vue'
import { useCardsStore } from '../stores/cards'
import { useChannelsStore } from '../stores/channels'
import { type Card, type CardInput, type RemindConfig } from '../api/client'
import { ApiError } from '../api/client'

const cardsStore = useCardsStore()
const channelsStore = useChannelsStore()

const showForm = ref(false)
const editingId = ref<number | null>(null)
const error = ref('')

interface FormState {
  bank: string
  limit: string
  billing_day: number
  due_day_type: 'fixed' | 'after_billing'
  due_day_value: number
  annual_fee: string
  annual_fee_month: number
  annual_fee_day: number
  due_advance_days: number
  due_hh_mm: string
  due_channel_id: number | null
  fee_advance_days: number
  fee_hh_mm: string
  fee_channel_id: number | null
}

const emptyForm = (): FormState => ({
  bank: '',
  limit: '',
  billing_day: 1,
  due_day_type: 'fixed',
  due_day_value: 15,
  annual_fee: '0',
  annual_fee_month: 1,
  annual_fee_day: 1,
  due_advance_days: 0,
  due_hh_mm: '09:00',
  due_channel_id: null,
  fee_advance_days: 0,
  fee_hh_mm: '09:00',
  fee_channel_id: null,
})

const form = ref<FormState>(emptyForm())

const isAfterBilling = computed(() => form.value.due_day_type === 'after_billing')

function parseRemind(raw: string | null): Partial<RemindConfig> {
  if (!raw) return {}
  try {
    const cfg = JSON.parse(raw) as RemindConfig
    return {
      advance_days: cfg.advance_days,
      hh_mm: cfg.hh_mm,
      channel_id: cfg.channel_id,
    }
  } catch {
    return {}
  }
}

function cardToForm(card: Card): FormState {
  const due = parseRemind(card.due_remind)
  const fee = parseRemind(card.fee_remind)
  return {
    bank: card.bank,
    limit: String(card.limit),
    billing_day: card.billing_day,
    due_day_type: card.due_day_type,
    due_day_value: card.due_day_value,
    annual_fee: String(card.annual_fee),
    annual_fee_month: card.annual_fee_month,
    annual_fee_day: card.annual_fee_day,
    due_advance_days: due.advance_days ?? 0,
    due_hh_mm: due.hh_mm ?? '09:00',
    due_channel_id: due.channel_id ?? null,
    fee_advance_days: fee.advance_days ?? 0,
    fee_hh_mm: fee.hh_mm ?? '09:00',
    fee_channel_id: fee.channel_id ?? null,
  }
}

function formToInput(): CardInput {
  const f = form.value
  const dueRemind: RemindConfig | null =
    f.due_channel_id != null || f.due_advance_days > 0
      ? {
          advance_days: f.due_advance_days,
          hh_mm: f.due_hh_mm,
          channel_id: f.due_channel_id,
        }
      : null
  const feeRemind: RemindConfig | null =
    f.fee_channel_id != null || f.fee_advance_days > 0
      ? {
          advance_days: f.fee_advance_days,
          hh_mm: f.fee_hh_mm,
          channel_id: f.fee_channel_id,
        }
      : null
  return {
    bank: f.bank,
    limit: Number(f.limit),
    billing_day: f.billing_day,
    due_day_type: f.due_day_type,
    due_day_value: f.due_day_value,
    annual_fee: Number(f.annual_fee),
    annual_fee_month: f.annual_fee_month,
    annual_fee_day: f.annual_fee_day,
    due_remind: dueRemind ? JSON.stringify(dueRemind) : null,
    fee_remind: feeRemind ? JSON.stringify(feeRemind) : null,
  }
}

function openCreate() {
  editingId.value = null
  form.value = emptyForm()
  showForm.value = true
}

function openEdit(card: Card) {
  editingId.value = card.id ?? null
  form.value = cardToForm(card)
  showForm.value = true
}

async function submit() {
  error.value = ''
  try {
    const input = formToInput()
    if (editingId.value != null) {
      await cardsStore.update(editingId.value, input)
    } else {
      await cardsStore.create(input)
    }
    showForm.value = false
  } catch (e) {
    error.value = e instanceof ApiError ? e.message : '保存失败'
  }
}

async function remove(card: Card) {
  if (!confirm(`确定删除「${card.bank}」的信用卡？`)) return
  try {
    await cardsStore.remove(card.id!)
  } catch (e) {
    error.value = e instanceof ApiError ? e.message : '删除失败'
  }
}

function remindSummary(cfg: string | null, label: string): string {
  if (!cfg) return '未设置'
  try {
    const c = JSON.parse(cfg) as RemindConfig
    const ch = channelsStore.channels.find((x) => x.id === c.channel_id)
    return `${label}前 ${c.advance_days} 天 ${c.hh_mm}${ch ? `（${ch.name}）` : ''}`
  } catch {
    return '未设置'
  }
}

onMounted(() => {
  cardsStore.fetch()
  channelsStore.fetch()
})
</script>

<template>
  <div class="container">
    <div class="page-header">
      <h1 class="page-title">我的信用卡</h1>
      <button class="btn" @click="openCreate">+ 添加卡片</button>
    </div>

    <p v-if="error" class="error-text" style="margin-bottom: 16px">{{ error }}</p>

    <div v-if="cardsStore.loading" class="empty">加载中…</div>
    <div v-else-if="cardsStore.cards.length === 0" class="glass empty">
      还没有信用卡，点击右上角添加第一张
    </div>

    <div v-else class="grid cols-2">
      <div v-for="card in cardsStore.cards" :key="card.id" class="glass card-item">
        <div class="bank-row">
          <span class="bank-name">{{ card.bank }}</span>
          <div style="display: flex; gap: 8px">
            <button class="btn secondary" style="padding: 6px 14px" @click="openEdit(card)">编辑</button>
            <button class="btn danger" style="padding: 6px 14px" @click="remove(card)">删除</button>
          </div>
        </div>
        <div class="meta-row">
          <span>额度 ¥{{ card.limit.toLocaleString() }}</span>
          <span>账单日 {{ card.billing_day }} 日</span>
          <span>
            还款日：
            <template v-if="card.due_day_type === 'fixed'">每月 {{ card.due_day_value }} 日</template>
            <template v-else>账单日后 {{ card.due_day_value }} 天</template>
          </span>
          <span v-if="card.annual_fee > 0">
            年费 ¥{{ card.annual_fee }}（{{ card.annual_fee_month }}月{{ card.annual_fee_day }}日）
          </span>
        </div>
        <div class="meta-row">
          <span class="tag">{{ remindSummary(card.due_remind, '还款') }}</span>
          <span class="tag">{{ remindSummary(card.fee_remind, '年费') }}</span>
        </div>
      </div>
    </div>

    <!-- 卡片表单弹窗 -->
    <div v-if="showForm" class="modal-mask" @click.self="showForm = false">
      <div class="glass modal">
        <h3>{{ editingId != null ? '编辑信用卡' : '添加信用卡' }}</h3>

        <div class="field">
          <label>所属银行 *</label>
          <input v-model="form.bank" placeholder="如：招商银行" />
        </div>

        <div class="grid cols-2">
          <div class="field">
            <label>额度（元）*</label>
            <input v-model="form.limit" type="number" min="0" placeholder="50000" />
          </div>
          <div class="field">
            <label>账单日（1-31）*</label>
            <input v-model.number="form.billing_day" type="number" min="1" max="31" />
          </div>
        </div>

        <div class="field">
          <label>还款日模式 *</label>
          <div class="radio-group">
            <label>
              <input v-model="form.due_day_type" type="radio" value="fixed" />
              <span>固定每月某日</span>
            </label>
            <label>
              <input v-model="form.due_day_type" type="radio" value="after_billing" />
              <span>账单日后 N 天</span>
            </label>
          </div>
        </div>

        <div v-if="!isAfterBilling" class="field">
          <label>还款日（每月几号，1-31）*</label>
          <input v-model.number="form.due_day_value" type="number" min="1" max="31" />
        </div>
        <div v-else class="field">
          <label>账单日后几天还款（>= 1）*</label>
          <input v-model.number="form.due_day_value" type="number" min="1" />
        </div>

        <div class="grid cols-2">
          <div class="field">
            <label>年费（元，0 表示免年费）</label>
            <input v-model="form.annual_fee" type="number" min="0" step="0.01" />
          </div>
          <div class="grid" style="gap: 8px">
            <div class="field">
              <label>年费月（1-12）</label>
              <input v-model.number="form.annual_fee_month" type="number" min="1" max="12" />
            </div>
            <div class="field">
              <label>年费日（1-31）</label>
              <input v-model.number="form.annual_fee_day" type="number" min="1" max="31" />
            </div>
          </div>
        </div>

        <div class="grid cols-2">
          <div class="field">
            <label>还款提醒：提前天数（0-31）</label>
            <input v-model.number="form.due_advance_days" type="number" min="0" max="31" />
          </div>
          <div class="field">
            <label>还款提醒：时间（HH:MM）</label>
            <input v-model="form.due_hh_mm" placeholder="09:00" />
          </div>
        </div>
        <div class="field">
          <label>还款提醒：推送渠道</label>
          <select v-model.number="form.due_channel_id">
            <option :value="null">不提醒</option>
            <option v-for="ch in channelsStore.channels" :key="ch.id" :value="ch.id">
              {{ ch.name }}
            </option>
          </select>
        </div>

        <div class="grid cols-2">
          <div class="field">
            <label>年费提醒：提前天数（0-31）</label>
            <input v-model.number="form.fee_advance_days" type="number" min="0" max="31" />
          </div>
          <div class="field">
            <label>年费提醒：时间（HH:MM）</label>
            <input v-model="form.fee_hh_mm" placeholder="09:00" />
          </div>
        </div>
        <div class="field">
          <label>年费提醒：推送渠道</label>
          <select v-model.number="form.fee_channel_id">
            <option :value="null">不提醒</option>
            <option v-for="ch in channelsStore.channels" :key="ch.id" :value="ch.id">
              {{ ch.name }}
            </option>
          </select>
        </div>

        <p v-if="error" class="error-text">{{ error }}</p>

        <div class="modal-actions">
          <button class="btn secondary" @click="showForm = false">取消</button>
          <button class="btn" @click="submit">保存</button>
        </div>
      </div>
    </div>
  </div>
</template>
