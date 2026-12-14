import { describe, it, expect, beforeEach, vi } from 'vitest'
import { setActivePinia, createPinia } from 'pinia'
import { useCardsStore } from '../src/stores/cards'

// 模拟 API 模块
vi.mock('../src/api/client', () => ({
  api: {
    listCards: vi.fn(),
    createCard: vi.fn(),
    updateCard: vi.fn(),
    deleteCard: vi.fn(),
  },
}))

import { api } from '../src/api/client'

describe('cards store', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.clearAllMocks()
  })

  it('fetch 加载卡片列表', async () => {
    const cards = [{ id: 1, bank: '招商银行' }]
    vi.mocked(api.listCards).mockResolvedValue(cards as never)
    const store = useCardsStore()
    await store.fetch()
    expect(store.cards).toEqual(cards)
    expect(store.loading).toBe(false)
  })

  it('create 后追加到列表', async () => {
    const created = { id: 2, bank: '中信银行' }
    vi.mocked(api.createCard).mockResolvedValue(created as never)
    const store = useCardsStore()
    store.cards = [{ id: 1, bank: '招商银行' }] as never
    await store.create({
      bank: '中信银行',
      limit: 1,
      billing_day: 1,
      due_day_type: 'fixed',
      due_day_value: 1,
      annual_fee: 0,
      annual_fee_month: 1,
      annual_fee_day: 1,
      due_remind: null,
      fee_remind: null,
    })
    expect(store.cards).toHaveLength(2)
    expect(store.cards[1]).toEqual(created)
  })

  it('remove 后从列表过滤', async () => {
    vi.mocked(api.deleteCard).mockResolvedValue(undefined as never)
    const store = useCardsStore()
    store.cards = [
      { id: 1, bank: 'a' },
      { id: 2, bank: 'b' },
    ] as never
    await store.remove(1)
    expect(store.cards).toHaveLength(1)
    expect(store.cards[0]).toMatchObject({ id: 2 })
  })
})
