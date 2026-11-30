import { describe, expect, it } from 'vitest'
import { formatDuration, relativeTime } from './format'

describe('formatDuration', () => {
  it('keeps seconds short', () => {
    expect(formatDuration(4200)).toBe('4.2 s')
  })

  it('rolls long runs into minutes and hours', () => {
    expect(formatDuration(125_000)).toBe('2m 5s')
    expect(formatDuration(4_624_000_000)).toBe('1284h 26m')
  })
})

describe('relativeTime', () => {
  it('uses minutes just now', () => {
    expect(relativeTime(Date.now() / 1000 - 120)).toContain('2')
  })

  it('falls back to a date after a week', () => {
    expect(relativeTime(1_735_689_600)).toMatch(/\d/)
  })
})
