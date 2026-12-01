import { Channel, invoke } from '@tauri-apps/api/core'
import { save } from '@tauri-apps/plugin-dialog'
import { pushToast } from './toasts.svelte'
import { ui } from './ui.svelte'

export interface Chat {
  id: number
  projectId: number | null
  title: string
  createdAt: number
  updatedAt: number
  settingsJson: string | null
}

export interface Citation {
  index: number
  chunkId: number
  projectId: number
  project: string
  path: string
  locator: string
  text: string
  validated: boolean
}

export interface Source {
  index: number
  chunkId: number
  projectId: number
  project: string
  path: string
  locator: string
  text: string
}

export interface ChatMessage {
  id: number
  chatId: number
  role: 'user' | 'assistant'
  content: string
  reasoning: string | null
  createdAt: number
  model: string | null
  tokensIn: number | null
  tokensOut: number | null
  durationMs: number | null
  citationsJson: string | null
  error: string | null
  attachmentsJson: string | null
}

interface Summary {
  message: ChatMessage
  sources: Source[]
  citations: Citation[]
  stopped: boolean
  truncated: boolean
  degraded: boolean
}

type AskEvent =
  | { type: 'sources'; sources: Source[] }
  | { type: 'delta'; text: string }
  | { type: 'reasoning'; text: string }
  | { type: 'done'; summary: Summary }
  | { type: 'error'; message: string }

export const chats = $state({
  items: [] as Chat[],
  activeId: null as number | null,
  messages: [] as ChatMessage[],
  // shortcut: sources, citations, error and degraded follow the latest stream,
  // not each chat; give them their own per-chat map if that overlap matters.
  sources: [] as Source[],
  citations: [] as Citation[],
  streamingIds: [] as number[],
  stoppingIds: [] as number[],
  phase: null as 'thinking' | 'searching' | 'processing' | 'writing' | null,
  partials: {} as Record<number, ChatMessage>,
  degraded: false,
  error: '',
})

export function getActiveChat(): Chat | null {
  return chats.items.find((chat) => chat.id === chats.activeId) ?? null
}

export function isStreaming(chatId: number): boolean {
  return chats.streamingIds.includes(chatId)
}

export function globalChats(): Chat[] {
  return chats.items.filter((chat) => chat.projectId === null)
}

export function projectChats(projectId: number): Chat[] {
  return chats.items.filter((chat) => chat.projectId === projectId)
}

export function citationsOf(message: ChatMessage): Citation[] {
  if (!message.citationsJson) return []
  try {
    const parsed = JSON.parse(message.citationsJson) as (Citation & { chunk_id?: number })[]
    // Rows written before the camelCase rename keep working after an update.
    return parsed.map((citation) => ({
      ...citation,
      chunkId: citation.chunkId ?? citation.chunk_id ?? 0,
      projectId: citation.projectId ?? 0,
    }))
  } catch {
    return []
  }
}

/// After a data reset there is nothing left to show, and no chat points at a
/// row that no longer exists.
export function clearChats() {
  chats.items = []
  chats.activeId = null
  chats.messages = []
  chats.sources = []
  chats.citations = []
  chats.streamingIds = []
  chats.stoppingIds = []
  chats.phase = null
  chats.partials = {}
  chats.error = ''
  chats.degraded = false
}

export async function loadChats() {
  try {
    chats.items = await invoke<Chat[]>('chats_list')
  } catch (error) {
    pushToast(`Could not load chats: ${String(error)}`, 'error', 'app')
  }
}

export async function selectChat(id: number) {
  chats.activeId = id
  ui.projectPageId = null
  chats.error = ''
  // The drawer exists to pick a chat; picking one gets out of the way.
  if (ui.narrow) ui.sidebarOpen = false
  await loadMessages(id)
}

export async function loadMessages(id: number) {
  try {
    const messages = await invoke<ChatMessage[]>('chat_messages', { chatId: id })
    chats.messages = messages
    // A stream in flight keeps its partial text across chat switches.
    const partial = chats.partials[id]
    if (partial) chats.messages.push(partial)
    const last = [...messages].reverse().find((message) => message.role === 'assistant')
    chats.citations = last ? citationsOf(last) : []
  } catch (error) {
    pushToast(`Could not load messages: ${String(error)}`, 'error', 'app')
  }
}

export async function createChat(projectId: number | null = null): Promise<Chat | null> {
  try {
    const chat = await invoke<Chat>('chat_create', { projectId, title: 'New chat' })
    chats.items.unshift(chat)
    chats.activeId = chat.id
    ui.projectPageId = null
    chats.messages = []
    chats.sources = []
    chats.citations = []
    if (ui.narrow) ui.sidebarOpen = false
    return chat
  } catch (error) {
    pushToast(`Could not create the chat: ${String(error)}`, 'error', 'app')
    return null
  }
}

export async function renameChat(id: number, title: string) {
  const trimmed = title.trim()
  if (!trimmed) return
  try {
    await invoke('chat_rename', { chatId: id, title: trimmed })
    const chat = chats.items.find((item) => item.id === id)
    if (chat) chat.title = trimmed
  } catch (error) {
    pushToast(`Could not rename the chat: ${String(error)}`, 'error', 'app')
  }
}

export async function moveChat(id: number, projectId: number | null) {
  try {
    await invoke('chat_move', { chatId: id, projectId })
    const chat = chats.items.find((item) => item.id === id)
    if (chat) chat.projectId = projectId
    if (chats.activeId === id) {
      // Old citations point at files the new scope may not contain.
      chats.sources = []
      chats.citations = []
    }
  } catch (error) {
    pushToast(`Could not move the chat: ${String(error)}`, 'error', 'app')
  }
}

export async function deleteChat(id: number) {
  try {
    await invoke('chat_delete', { chatId: id })
    chats.items = chats.items.filter((chat) => chat.id !== id)
    if (chats.activeId === id) {
      chats.activeId = chats.items[0]?.id ?? null
      chats.messages = []
      chats.sources = []
      chats.citations = []
      if (chats.activeId !== null) await loadMessages(chats.activeId)
    }
  } catch (error) {
    pushToast(`Could not delete the chat: ${String(error)}`, 'error', 'app')
  }
}

export async function exportChat(id: number) {
  const chat = chats.items.find((item) => item.id === id)
  const path = await save({
    title: 'Export chat',
    defaultPath: `${(chat?.title ?? 'chat').replace(/[^\w-]+/g, '-').slice(0, 60)}.md`,
    filters: [{ name: 'Markdown', extensions: ['md'] }],
  })
  if (typeof path !== 'string') return
  try {
    await invoke('chat_export', { chatId: id, path })
    pushToast('Chat exported.', 'success', 'app')
  } catch (error) {
    pushToast(`Could not export the chat: ${String(error)}`, 'error', 'app')
  }
}

export async function deleteMessage(id: number) {
  const chatId = chats.messages.find((message) => message.id === id)?.chatId
  if (chatId === undefined) return
  try {
    await invoke('message_delete', { messageId: id })
    await loadMessages(chatId)
  } catch (error) {
    pushToast(`Could not delete the message: ${String(error)}`, 'error', 'app')
  }
}

export async function editLastQuestion(id: number, text: string) {
  const chat = getActiveChat()
  const original = chats.messages.find((message) => message.id === id)
  if (!chat || !original || !text.trim()) return
  let attachments: string[] = []
  if (original.attachmentsJson) {
    try {
      attachments = JSON.parse(original.attachmentsJson) as string[]
    } catch { /* a broken blob sends no attachments */ }
  }
  try {
    await invoke('chat_truncate', { chatId: chat.id, messageId: id })
    await run(chat.id, 'chat_send', text.trim(), attachments)
  } catch (error) {
    pushToast(`Could not edit the question: ${String(error)}`, 'error', 'app')
  }
}

/// Patches one chat override without losing the others in the same blob.
function patchSettings(chat: Chat, key: string, value: unknown) {
  let parsed: Record<string, unknown> = {}
  try {
    if (chat.settingsJson) parsed = JSON.parse(chat.settingsJson) as Record<string, unknown>
  } catch { /* a broken blob starts clean, like the backend */ }
  if (value === null || value === undefined) delete parsed[key]
  else parsed[key] = value
  chat.settingsJson = Object.keys(parsed).length ? JSON.stringify(parsed) : null
}

export async function setChatTopK(topK: number | null) {
  const chat = getActiveChat()
  if (!chat) return
  try {
    await invoke('chat_set_top_k', { chatId: chat.id, topK })
    patchSettings(chat, 'topK', topK)
  } catch (error) {
    pushToast(`Could not update the chat: ${String(error)}`, 'error', 'app')
  }
}

export function chatTopK(chat: Chat | null): number | null {
  const topK = chatSettings(chat).topK
  // The backend stores 0 for "no override"; only a real count is a choice.
  return typeof topK === 'number' && topK > 0 ? topK : null
}

function chatSettings(chat: Chat | null): Record<string, unknown> {
  if (!chat?.settingsJson) return {}
  try {
    return JSON.parse(chat.settingsJson) as Record<string, unknown>
  } catch {
    return {}
  }
}

async function run(
  chatId: number,
  command: 'chat_send' | 'chat_regenerate',
  question?: string,
  attachments: string[] = [],
) {
  if (isStreaming(chatId)) return
  chats.streamingIds.push(chatId)
  chats.error = ''
  chats.degraded = false
  chats.sources = []
  chats.citations = []
  chats.phase = 'thinking'
  if (question !== undefined) {
    chats.messages.push({
      id: -2,
      chatId,
      role: 'user',
      content: question,
      reasoning: null,
      createdAt: Date.now() / 1000,
      model: null,
      tokensIn: null,
      tokensOut: null,
      durationMs: null,
      citationsJson: null,
      error: null,
      attachmentsJson: attachments.length ? JSON.stringify(attachments) : null,
    })
  } else {
    // Regenerate: drop the visible answer, the backend drops the stored one.
    while (chats.messages.length && chats.messages.at(-1)?.role === 'assistant') {
      chats.messages.pop()
    }
  }
  chats.messages.push({
    id: -1,
    chatId,
    role: 'assistant',
    content: '',
    reasoning: null,
    createdAt: Date.now() / 1000,
    model: null,
    tokensIn: null,
    tokensOut: null,
    durationMs: null,
    citationsJson: null,
    error: null,
    attachmentsJson: null,
  })
  const partial = chats.messages.at(-1)!
  chats.partials[chatId] = partial

  const channel = new Channel<AskEvent>()
  channel.onmessage = (event) => {
    if (event.type === 'sources') {
      chats.sources = event.sources
      chats.phase = 'searching'
    } else if (event.type === 'delta') {
      partial.content += event.text
      chats.phase = 'writing'
    } else if (event.type === 'reasoning') {
      partial.reasoning = (partial.reasoning ?? '') + event.text
      chats.phase = 'processing'
    } else if (event.type === 'error') {
      partial.error = event.message
      chats.error = event.message
      // The backend keeps the previous answer on a failed regenerate.
      void finish(chatId)
    } else if (event.type === 'done') {
      const summary = event.summary
      chats.sources = summary.sources
      chats.citations = summary.citations
      chats.degraded = summary.degraded
      if (summary.truncated) pushToast('Output truncated by the model limit.', 'warning', 'app')
      if (summary.degraded) pushToast('Embeddings unavailable: searching keywords only.', 'warning', 'app')
      void finish(chatId)
    }
  }

  try {
    const args =
      command === 'chat_send'
        ? { chatId, question, attachments, onEvent: channel }
        : { chatId, onEvent: channel }
    await invoke(command, args)
    if (isStreaming(chatId)) await finish(chatId)
  } catch (error) {
    partial.error = String(error)
    chats.error = String(error)
    await finish(chatId)
  }
}

async function finish(chatId: number) {
  chats.streamingIds = chats.streamingIds.filter((id) => id !== chatId)
  chats.stoppingIds = chats.stoppingIds.filter((id) => id !== chatId)
  chats.phase = null
  delete chats.partials[chatId]
  if (chats.activeId === chatId) await loadMessages(chatId)
  await loadChats()
}

/// A new chat from the top action is isolated: no project, no retrieval.
export async function newGlobalChat() {
  return createChat(null)
}

export async function askAboutFile(projectId: number, relPath: string) {
  let chat = getActiveChat()
  if (!chat || chat.projectId !== projectId) chat = await createChat(projectId)
  if (!chat || isStreaming(chat.id)) return
  await run(
    chat.id,
    'chat_send',
    `Explain what ${relPath} contains and how it is used, citing the relevant parts.`,
  )
}

export function inScope(chat: Chat | null, projectId: number | null): boolean {
  return chat !== null && chat.projectId === projectId
}

export async function sendQuestion(
  question: string,
  attachments: string[] = [],
  projectId?: number | null,
) {
  const text = question.trim()
  if (!text && attachments.length === 0) return
  let chat = getActiveChat()
  if (chat && isStreaming(chat.id)) return
  const wanted = projectId === undefined ? (chat?.projectId ?? null) : projectId
  if (!inScope(chat, wanted)) chat = await createChat(wanted)
  if (!chat) return
  await run(chat.id, 'chat_send', text, attachments)
}

export async function regenerate() {
  const chat = getActiveChat()
  if (!chat || isStreaming(chat.id)) return
  await run(chat.id, 'chat_regenerate')
}

export function isStopping(chatId: number): boolean {
  return chats.stoppingIds.includes(chatId)
}

/// Stop the chat that is actually streaming, even after switching chats.
export async function stopStreaming(chatId: number) {
  if (!isStreaming(chatId) || isStopping(chatId)) return
  chats.stoppingIds.push(chatId)
  try {
    await invoke('chat_stop', { chatId })
  } catch (error) {
    pushToast(`Could not stop: ${String(error)}`, 'error', 'app')
  }
}
