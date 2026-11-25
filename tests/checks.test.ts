import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { trapTarget } from '../src/lib/utils/focus'
import { rubberband } from '../src/lib/utils/rubberband'
import { stepIndex } from '../src/lib/utils/select'

describe('focus trap', () => {
  it('wraps in both directions and ignores the middle', () => {
    expect(trapTarget(0, 3, true)).toBe(2)
    expect(trapTarget(2, 3, false)).toBe(0)
    expect(trapTarget(1, 3, false)).toBeNull()
    expect(trapTarget(-1, 3, false)).toBe(0)
    expect(trapTarget(-1, 3, true)).toBe(2)
    expect(trapTarget(0, 0, false)).toBeNull()
  })
})

describe('select keyboard', () => {
  it('wraps arrows and handles home/end', () => {
    expect(stepIndex(2, 3, 'ArrowDown')).toBe(0)
    expect(stepIndex(0, 3, 'ArrowUp')).toBe(2)
    expect(stepIndex(1, 3, 'Home')).toBe(0)
    expect(stepIndex(1, 3, 'End')).toBe(2)
    expect(stepIndex(1, 3, 'Tab')).toBeNull()
    expect(stepIndex(0, 0, 'ArrowDown')).toBeNull()
  })
})

describe('rubber band', () => {
  it('resists more the further it is pulled', () => {
    expect(rubberband(0, 300)).toBe(0)
    expect(rubberband(100, 300)).toBeLessThan(100)
    expect(rubberband(200, 300)).toBeGreaterThan(rubberband(100, 300))
  })
})

describe('design tokens', () => {
  const css = readFileSync(new URL('../src/app.css', import.meta.url), 'utf8')

  it('ships three themes and honours reduced motion', () => {
    expect(css).toContain(":root[data-theme='vs']")
    expect(css).toContain(":root[data-theme='hc-black']")
    expect(css).toContain('@media (prefers-reduced-motion: reduce)')
  })
})
