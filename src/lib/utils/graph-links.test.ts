import { describe, expect, it } from 'vitest'
import { dedupeLinks } from './graph-links'

describe('graph links', () => {
  it('keeps one line for a reciprocal pair', () => {
    const links = dedupeLinks([
      { source: 'a.md', target: 'b.md' },
      { source: 'b.md', target: 'a.md' },
    ])
    expect(links).toEqual([{ source: 'a.md', target: 'b.md', mutual: true }])
  })

  it('does not mark a repeated direction as mutual', () => {
    const links = dedupeLinks([
      { source: 'a.md', target: 'b.md' },
      { source: 'a.md', target: 'b.md' },
    ])
    expect(links).toEqual([{ source: 'a.md', target: 'b.md', mutual: false }])
  })

  it('keeps unrelated links and their direction', () => {
    const links = dedupeLinks([
      { source: 'b.md', target: 'a.md' },
      { source: 'b.md', target: 'c.md' },
      { source: 'a.md', target: 'c.md' },
    ])
    expect(links).toEqual([
      { source: 'b.md', target: 'a.md', mutual: false },
      { source: 'b.md', target: 'c.md', mutual: false },
      { source: 'a.md', target: 'c.md', mutual: false },
    ])
  })
})
