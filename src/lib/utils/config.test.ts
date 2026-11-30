import { describe, expect, it } from 'vitest'
import { DEFAULT_CONFIG, budgetOf } from './config'

describe('budgetOf', () => {
  it('maps presets to their fixed budgets', () => {
    expect(budgetOf({ ...DEFAULT_CONFIG.retrieval, profile: 'compact' })).toEqual({
      contextWindow: 2048,
      topK: 3,
      maxOutput: 320,
      historyTurns: 1,
    })
    const standard = budgetOf({ ...DEFAULT_CONFIG.retrieval, profile: 'standard' })
    expect(standard.topK).toBe(6)
    expect(standard.maxOutput).toBe(1024)
    const roomy = budgetOf({ ...DEFAULT_CONFIG.retrieval, profile: 'roomy' })
    expect(roomy.contextWindow).toBe(8192)
    expect(roomy.maxOutput).toBe(2048)
  })

  it('clamps a custom profile to the backend limits', () => {
    const budget = budgetOf({
      ...DEFAULT_CONFIG.retrieval,
      profile: 'custom',
      contextWindow: 99_999,
      topK: 99,
      maxOutput: 9,
      historyTurns: 42,
    })
    expect(budget).toEqual({ contextWindow: 32_768, topK: 12, maxOutput: 128, historyTurns: 10 })
    expect(
      budgetOf({ ...DEFAULT_CONFIG.retrieval, profile: 'custom', maxOutput: 9_999 }).maxOutput,
    ).toBe(4096)
  })
})
