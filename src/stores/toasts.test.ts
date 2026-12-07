import { afterEach, describe, expect, it, vi } from 'vitest'
import { pushToast, toastLifetime, toasts } from './toasts'

afterEach(() => {
  vi.useRealTimers()
  for (const item of toasts.items) {
    toasts.items = toasts.items.filter((toast) => toast.id !== item.id)
  }
})

describe('toastLifetime', () => {
  it('gives errors more reading time than info', () => {
    expect(toastLifetime('error', false)).toBeGreaterThan(toastLifetime('info', false))
    expect(toastLifetime('info', true)).toBeGreaterThan(toastLifetime('info', false))
  })
})

describe('pushToast', () => {
  it('keeps only the last three toasts', () => {
    vi.useFakeTimers()
    for (let i = 1; i <= 4; i += 1) pushToast(`message ${i}`, 'error', 'app')
    expect(toasts.items).toHaveLength(3)
    expect(toasts.items.at(-1)?.message).toBe('message 4')
  })
})
