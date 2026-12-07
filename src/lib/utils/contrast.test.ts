import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { contrast } from './color'

const css = readFileSync('src/index.css', 'utf8')

describe('theme tokens', () => {
  it('defines light, dark and high-contrast themes', () => {
    expect(css).toContain(':root {')
    expect(css).toContain('.dark {')
    expect(css).toContain('.hc-black {')
  })

  it('uses the Diffuse brand accent as the shadcn primary', () => {
    expect(css).toContain('--primary: #0078d4')
  })
})

describe('accent contrast', () => {
  it('keeps body text readable on the brand accent', () => {
    expect(contrast('#0078d4', '#ffffff')!).toBeGreaterThanOrEqual(4.5)
  })

  it('rejects invalid colours', () => {
    expect(contrast('nope', '#ffffff')).toBeNull()
  })
})
