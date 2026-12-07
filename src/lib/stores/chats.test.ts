// Derived from GitPad (GPL-3.0), commit 327f105.
import { describe, expect, it } from 'vitest'
import { chatTopK, inScope, type Chat } from '../../stores/chats'

const chat = (settingsJson: string | null): Chat => ({
  id: 1,
  projectId: null,
  title: 'Chat',
  createdAt: 0,
  updatedAt: 0,
  settingsJson,
})

describe('scope', () => {
  it('matches only the chat that belongs to the wanted project', () => {
    const global = chat(null)
    const project = { ...chat(null), projectId: 2 }
    expect(inScope(global, null)).toBe(true)
    expect(inScope(project, 2)).toBe(true)
    expect(inScope(project, null)).toBe(false)
    expect(inScope(null, null)).toBe(false)
  })
})

describe('chat overrides', () => {
  it('reads topK even when the blob still carries an old model key', () => {
    expect(chatTopK(chat('{"topK":4,"model":"local-model"}'))).toBe(4)
  })

  it('ignores a broken blob', () => {
    expect(chatTopK(chat('{'))).toBeNull()
  })
})
