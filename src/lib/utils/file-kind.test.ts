import { describe, expect, it } from 'vitest'
import { fileKind, isIndexable } from './file-kind'

describe('fileKind', () => {
  it('classifies the formats v1 indexes', () => {
    expect(fileKind('README.md')).toBe('markdown')
    expect(fileKind('report.PDF')).toBe('pdf')
    expect(fileKind('src/store.svelte')).toBe('code')
    expect(fileKind('notes/it.txt')).toBe('text')
    expect(fileKind('no-extension')).toBe('text')
  })

  it('does not index dotfiles with unknown extensions', () => {
    expect(isIndexable('.env')).toBe(false)
    expect(isIndexable('.config.yaml')).toBe(true)
  })
})
