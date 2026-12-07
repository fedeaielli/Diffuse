import { describe, expect, it } from 'vitest'
import { state } from './reactive'

describe('state', () => {
  it('notifies only the store that changed', () => {
    const a = state({ value: 1 })
    const b = state({ nested: { value: 1 } })
    let aCalls = 0
    let bCalls = 0
    const stopA = a.subscribe(() => { aCalls += 1 })
    const stopB = b.subscribe(() => { bCalls += 1 })

    b.nested.value = 2

    expect(aCalls).toBe(0)
    expect(bCalls).toBe(1)
    expect(b.snapshot()).toBe(1)
    stopA()
    stopB()
  })

  it('notifies on array and delete mutations', () => {
    const list = state<{ items: number[]; extra?: number }>({ items: [], extra: 1 })
    let calls = 0
    const stop = list.subscribe(() => { calls += 1 })
    list.items.push(1) // index + length are two writes on an array
    delete list.extra
    expect(calls).toBe(3)
    stop()
  })
})
