/**
 * 后端 API 封装：统一 fetch 包装，401 自动清理登录态
 */
import { useAuthStore } from '../stores/auth'

export class ApiError extends Error {
  status: number
  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

async function request<T>(path: string, options: RequestInit = {}): Promise<T> {
  const res = await fetch(path, {
    ...options,
    headers: {
      'Content-Type': 'application/json',
      ...(options.headers ?? {}),
    },
    credentials: 'include',
  })
  if (res.status === 401) {
    const auth = useAuthStore()
    auth.clear()
    throw new ApiError(401, '未登录')
  }
  const body = await res.json().catch(() => ({}))
  if (!res.ok) {
    throw new ApiError(res.status, (body as { error?: string }).error ?? `请求失败 (${res.status})`)
  }
  return body as T
}

export const api = {
  login: (password: string) =>
    request<{ ok: boolean }>('/api/auth/login', { method: 'POST', body: JSON.stringify({ password }) }),
  logout: () => request<{ ok: boolean }>('/api/auth/logout', { method: 'POST' }),
  me: () => request<{ authenticated: boolean }>('/api/auth/me'),
  changePassword: (old: string, neu: string) =>
    request<{ ok: boolean }>('/api/settings/password', {
      method: 'POST',
      body: JSON.stringify({ old, new: neu }),
    }),

  listCards: () => request<Card[]>('/api/cards'),
  createCard: (card: CardInput) => request<Card>('/api/cards', { method: 'POST', body: JSON.stringify(card) }),
  updateCard: (id: number, card: CardInput) =>
    request<Card>(`/api/cards/${id}`, { method: 'PUT', body: JSON.stringify(card) }),
  deleteCard: (id: number) => request<void>(`/api/cards/${id}`, { method: 'DELETE' }),

  listChannels: () => request<Channel[]>('/api/channels'),
  createChannel: (ch: ChannelInput) =>
    request<Channel>('/api/channels', { method: 'POST', body: JSON.stringify(ch) }),
  updateChannel: (id: number, ch: ChannelInput) =>
    request<Channel>(`/api/channels/${id}`, { method: 'PUT', body: JSON.stringify(ch) }),
  deleteChannel: (id: number) => request<void>(`/api/channels/${id}`, { method: 'DELETE' }),
  testChannel: (id: number) =>
    request<{ ok: boolean }>(`/api/channels/${id}/test`, { method: 'POST' }),
}

export interface CardInput {
  bank: string
  limit: number
  billing_day: number
  due_day_type: 'fixed' | 'after_billing'
  due_day_value: number
  annual_fee: number
  annual_fee_month: number
  annual_fee_day: number
  due_remind: string | null
  fee_remind: string | null
}

export interface Card extends CardInput {
  id: number
  created_at?: string
  updated_at?: string
}

export interface ChannelInput {
  name: string
  url: string
  content_type: 'json' | 'form'
  post_data: string
}

export interface Channel extends ChannelInput {
  id: number
  created_at?: string
  updated_at?: string
}

export interface RemindConfig {
  advance_days: number
  hh_mm: string
  channel_id: number | null
}
