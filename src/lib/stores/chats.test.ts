// Derived from GitPad (GPL-3.0), commit 327f105.
import { describe, expect, it } from 'vitest'
import { chatTopK, type Chat } from './chats.svelte'

const chat = (settingsJson: string | null): Chat => ({
  id: 1,
  projectId: null,
  title: 'Chat',
  createdAt: 0,
  updatedAt: 0,
  settingsJson,
})

describe('chat overrides', () => {
  it('reads topK even when the blob still carries an old model key', () => {
    expect(chatTopK(chat('{"topK":4,"model":"local-model"}'))).toBe(4)
  })

  it('ignores a broken blob', () => {
    expect(chatTopK(chat('{'))).toBeNull()
  })
})
