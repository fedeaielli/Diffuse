import { describe, expect, it } from 'vitest'
import { FALLBACK_SUGGESTIONS, suggestionsFor, type SuggestableFile } from './suggestions'

function file(relPath: string, kind: string, status = 'indexed'): SuggestableFile {
  return { relPath, kind, status }
}

describe('suggestionsFor', () => {
  it('picks one file per kind before repeating a kind', () => {
    expect(
      suggestionsFor([
        file('src/a.rs', 'code'),
        file('src/b.rs', 'code'),
        file('docs/manual.pdf', 'pdf'),
        file('docs/architecture.md', 'markdown'),
      ]),
    ).toEqual([
      'What does architecture.md contain?',
      'What does manual.pdf cover?',
      'What does a.rs do?',
    ])
  })

  it('ignores files that were not indexed', () => {
    expect(
      suggestionsFor([
        file('assets/logo.png', 'text', 'skipped'),
        file('broken.pdf', 'pdf', 'error'),
        file('notes.txt', 'text'),
      ]),
    ).toEqual(['What does notes.txt contain?'])
  })

  it('falls back to neutral questions when nothing is indexed', () => {
    expect(suggestionsFor([])).toBe(FALLBACK_SUGGESTIONS)
    expect(suggestionsFor([file('a.md', 'markdown', 'error')])).toBe(FALLBACK_SUGGESTIONS)
  })

  it('does not repeat a prompt when basenames collide', () => {
    const prompts = suggestionsFor([
      file('a/README.md', 'markdown'),
      file('b/README.md', 'markdown'),
      file('src/lib.rs', 'code'),
    ])
    expect(prompts).toEqual(['What does README.md contain?', 'What does lib.rs do?'])
  })
})
