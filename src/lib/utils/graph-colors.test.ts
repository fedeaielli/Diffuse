import { describe, expect, it } from 'vitest'
import { GRAPH_COLORS, graphHash, graphPalette } from './graph-colors'

describe('graph colours', () => {
  it('is stable for the same paths', () => {
    const paths = ['guides/setup.md', 'README.md']
    expect([...graphPalette(paths)]).toEqual([...graphPalette(paths)])
  })

  it('shares a colour across one folder', () => {
    const colors = graphPalette(['guides/setup.md', 'guides/nested/deep.md', 'other/a.md'])
    expect(colors.get('guides/setup.md')).toBe(colors.get('guides/nested/deep.md'))
  })

  it('gives the first six folders six distinct colours', () => {
    const paths = ['a/x.md', 'b/x.md', 'c/x.md', 'd/x.md', 'e/x.md', 'f/x.md']
    expect(new Set(graphPalette(paths).values()).size).toBe(GRAPH_COLORS)
  })

  it('always returns a palette token', () => {
    const colors = graphPalette(['README.md', 'LICENSE.md'])
    for (const color of colors.values()) expect(color).toMatch(/^var\(--graph-[1-6]\)$/)
    expect(graphHash('')).toBe(0)
  })
})
