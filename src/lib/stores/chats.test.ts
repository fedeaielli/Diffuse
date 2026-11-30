// Derived from GitPad (GPL-3.0), commit 327f105.
import { describe, expect, it } from 'vitest'
import { chatModel, chatTopK, type Chat } from './chats.svelte'

const chat = (settingsJson: string | null): Chat => ({
  id: 1,
  projectId: null,
  title: 'Chat',
  createdAt: 0,
  updatedAt: 0,
  settingsJson,
})

describe('chat overrides', () => {
  it('reads model and topK from the same blob', () => {
    const both = chat('{"topK":4,"model":"local-model"}')
    expect(chatTopK(both)).toBe(4)
    expect(chatModel(both)).toBe('local-model')
  })

  it('ignores a broken blob', () => {
    expect(chatTopK(chat('{'))).toBeNull()
    expect(chatModel(chat('{'))).toBeNull()
  })
})
