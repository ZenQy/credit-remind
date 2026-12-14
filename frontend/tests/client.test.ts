import { describe, it, expect, vi, beforeEach } from 'vitest'
import { setActivePinia, createPinia } from 'pinia'
import { api, ApiError } from '../src/api/client'

// 模拟 fetch，验证 API 封装的行为
function mockFetch(response: { status: number; body?: unknown }) {
  const fetchMock = vi.fn().mockResolvedValue({
    ok: response.status >= 200 && response.status < 300,
    status: response.status,
    json: async () => response.body ?? {},
  })
  vi.stubGlobal('fetch', fetchMock)
  return fetchMock
}

describe('api client', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('登录成功返回 ok', async () => {
    const fetchMock = mockFetch({ status: 200, body: { ok: true } })
    const result = await api.login('pass')
    expect(result).toEqual({ ok: true })
    expect(fetchMock).toHaveBeenCalledWith(
      '/api/auth/login',
      expect.objectContaining({ method: 'POST', credentials: 'include' }),
    )
  })

  it('401 时抛出 ApiError', async () => {
    mockFetch({ status: 401, body: { error: 'unauthorized' } })
    await expect(api.me()).rejects.toBeInstanceOf(ApiError)
  })

  it('非 2xx 时抛出带错误信息的 ApiError', async () => {
    mockFetch({ status: 400, body: { error: '账单日必须在 1-31' } })
    await expect(api.listCards()).rejects.toMatchObject({
      status: 400,
      message: '账单日必须在 1-31',
    })
  })

  it('创建卡片携带 JSON body', async () => {
    const fetchMock = mockFetch({ status: 201, body: { id: 1, bank: '测试' } })
    await api.createCard({
      bank: '测试',
      limit: 100,
      billing_day: 5,
      due_day_type: 'fixed',
      due_day_value: 25,
      annual_fee: 0,
      annual_fee_month: 1,
      annual_fee_day: 1,
      due_remind: null,
      fee_remind: null,
    })
    const [, options] = fetchMock.mock.calls[0]
    expect(options.method).toBe('POST')
    expect(JSON.parse(options.body as string).bank).toBe('测试')
  })
})
