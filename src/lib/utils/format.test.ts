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
  it('uses the clock for today and minutes for recent chats', () => {
    expect(relativeTime(Date.now() / 1000)).toMatch(/\d+:\d+/)
    expect(relativeTime(Date.now() / 1000 - 172_800)).toContain('2')
  })

  it('falls back to a date after a week', () => {
    expect(relativeTime(1_735_689_600)).toMatch(/\d/)
  })
})
