import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export const hasTauri = '__TAURI_INTERNALS__' in window

export type Project = { id: number; path: string; name: string }
export type FileView = { rel_path: string; status: string; kind: string; error: string | null; chunks: number }
export type Citation = {
  number: number
  chunk_id: number
  rel_path: string
  locator: string
  preview: string
}
export type AskResult = { text: string; citations: Citation[] }
export type IndexStats = {
  cancelled: boolean
  chunks: number
  scanned: number
  indexed: number
  skipped: number
  no_text: number
  errors: number
}
export type IndexProgress = { kind: string; rel_path: string; status: string }
export type Budget = {
  used: number
  budget: number
  chunks: number
  dropped: number
  context: number
  max_out: number
}
export type ChatRow = { id: number; project_id: number; title: string; updated_at: number }
export type MessageRow = {
  id: number
  role: 'user' | 'assistant'
  text: string
  citations: Citation[]
  citations_validated: boolean
  incomplete: boolean
  reasoning: string
  tokens_in: number | null
  tokens_out: number | null
}
/** A row being streamed has no id yet; 0 marks it as not persisted. */
export type Message = MessageRow & { status: string }
export type ChatDone = {
  chat_id: number
  message_id: number
  text: string
  citations: Citation[]
  citations_validated: boolean
  incomplete: boolean
  truncated: boolean
  prompt_tokens: number | null
  completion_tokens: number | null
  warning: string | null
}

export const app = $state({
  projects: [] as Project[],
  projectId: null as number | null,
  files: [] as FileView[],
  chats: [] as ChatRow[],
  chatId: null as number | null,
  messages: [] as Message[],
  indexing: false,
  stats: null as IndexStats | null,
  error: '',
  warning: '',
  streaming: false,
  budget: null as Budget | null,
})

if (!hasTauri) {
  // Static demo content for the browser preview; no IPC, no indexing.
  app.projects = [
    { id: 1, path: '~/notes', name: 'My notes' },
    { id: 2, path: '~/src/app', name: 'Work codebase' },
  ]
  app.projectId = 1
  app.files = [
    { rel_path: 'note-fatturazione.md', status: 'indexed', kind: 'markdown', error: null, chunks: 4 },
    { rel_path: 'guida-rag.md', status: 'indexed', kind: 'markdown', error: null, chunks: 3 },
    { rel_path: 'src/invoice.rs', status: 'indexed', kind: 'text', error: null, chunks: 2 },
  ]
  app.chats = [{ id: 1, project_id: 1, title: 'Notes on invoicing', updated_at: 0 }]
}

function emptyMessage(role: 'user' | 'assistant', text = '', status = ''): Message {
  return {
    id: 0,
    role,
    text,
    citations: [],
    citations_validated: false,
    incomplete: false,
    reasoning: '',
    tokens_in: null,
    tokens_out: null,
    status,
  }
}

export async function loadProjects() {
  if (!hasTauri) return
  app.projects = await invoke<Project[]>('list_projects')
  if (app.projectId === null && app.projects.length) await selectProject(app.projects[0].id)
}

export async function addProject() {
  if (!hasTauri) return
  // Rust opens the folder dialog and validates the path before it reaches us.
  const project = await invoke<Project | null>('pick_project')
  if (!project) return
  await loadProjects()
  await selectProject(project.id)
}

export async function openCitation(cite: Citation) {
  if (!hasTauri || app.projectId === null) return
  await invoke('open_path', { projectId: app.projectId, relPath: cite.rel_path })
}

export async function loadChats() {
  if (!hasTauri || app.projectId === null) {
    app.chats = []
    return
  }
  app.chats = await invoke<ChatRow[]>('list_chats', { projectId: app.projectId })
}

export async function openChat(id: number) {
  app.chatId = id
  if (!hasTauri) return
  const rows = await invoke<MessageRow[]>('chat_messages', { chatId: id })
  app.messages = rows.map((row) => ({ ...row, status: '' }))
}

export function newChat() {
  app.chatId = null
  app.messages = []
  app.warning = ''
  app.error = ''
}

export async function renameChat(title: string) {
  if (!hasTauri || app.chatId === null) return
  await invoke('chat_rename', { chatId: app.chatId, title })
  await loadChats()
}

export async function deleteChat(id: number) {
  if (!hasTauri) return
  await invoke('chat_delete', { chatId: id })
  if (app.chatId === id) newChat()
  await loadChats()
}

export async function selectProject(id: number | null) {
  app.projectId = id
  app.messages = []
  app.chatId = null
  if (id === null || !hasTauri) {
    if (hasTauri) void invoke('watch_project', { projectId: null }).catch(() => {})
    app.files = []
    app.chats = []
    return
  }
  void invoke('watch_project', { projectId: id }).catch(() => {})
  await loadChats()
  app.files = await invoke<FileView[]>('list_files', { projectId: id })
  const chunks = app.files.reduce((n, f) => n + f.chunks, 0)
  app.stats = {
    cancelled: false,
    chunks,
    scanned: app.files.length,
    indexed: app.files.filter((f) => f.status === 'indexed').length,
    skipped: app.files.filter((f) => f.status === 'skipped').length,
    no_text: app.files.filter((f) => f.status === 'no_text').length,
    errors: app.files.filter((f) => f.status === 'error').length,
  }
}

export async function startIndex() {
  if (!hasTauri || app.projectId === null || app.indexing) return
  app.indexing = true
  app.error = ''
  try {
    await invoke<IndexStats>('index_project', { projectId: app.projectId })
  } catch (e) {
    app.error = String(e)
  } finally {
    app.indexing = false
    await selectProject(app.projectId)
  }
}

export async function cancelIndex() {
  if (hasTauri) await invoke('cancel_index')
}

export async function ask(question: string) {
  if (app.projectId === null) return
  app.messages.push(emptyMessage('user', question))
  app.messages.push(emptyMessage('assistant', '', 'loading model'))
  if (!hasTauri) {
    app.messages[app.messages.length - 1].text = 'Preview only: start with `npm run tauri dev`.'
    return
  }
  app.streaming = true
  app.error = ''
  app.warning = ''
  const chatId = app.chatId
  try {
    // The backend creates the chat on the first message and returns its id.
    app.chatId = await invoke<number>('chat_stream', { projectId: app.projectId, chatId, question })
    await loadChats()
  } catch (e) {
    app.error = String(e)
    app.streaming = false
    // Keep whatever the backend managed to store (an incomplete turn).
    if (app.chatId !== null) await openChat(app.chatId)
  }
}

export async function regenerate() {
  if (!hasTauri || app.chatId === null || app.streaming) return
  app.streaming = true
  app.error = ''
  app.warning = ''
  const chatId = app.chatId
  // Drop the old answer locally as well, or the incoming tokens append to it.
  let lastUser = -1
  for (let i = app.messages.length - 1; i >= 0; i--) {
    if (app.messages[i].role === 'user') {
      lastUser = i
      break
    }
  }
  if (lastUser >= 0) {
    app.messages = app.messages.slice(0, lastUser + 1)
    app.messages.push(emptyMessage('assistant', '', 'loading model'))
  }
  try {
    await invoke('chat_regenerate', { chatId })
    await openChat(chatId)
    await loadChats()
  } catch (e) {
    app.error = String(e)
    app.streaming = false
    await openChat(chatId)
  }
}

export async function stopChat() {
  if (hasTauri) await invoke('cancel_chat')
}

export async function initApp() {
  if (!hasTauri) return
  await listen<IndexProgress>('index://progress', (event) => {
    const { rel_path, status } = event.payload
    const file = app.files.find((f) => f.rel_path === rel_path)
    if (file) file.status = status
    else app.files.push({ rel_path, status, kind: '', error: null, chunks: 0 })
  })
  await listen<IndexStats | null>('index://done', (event) => {
    if (event.payload) app.stats = event.payload
    app.indexing = false
    if (app.projectId !== null) void selectProject(app.projectId)
  })
  await listen<string>('chat://token', (event) => {
    const last = app.messages.at(-1)
    if (last?.role === 'assistant') {
      last.text += event.payload
      last.status = ''
    }
  })
  await listen<string>('chat://reasoning', (event) => {
    const last = app.messages.at(-1)
    if (last?.role === 'assistant') last.reasoning += event.payload
  })
  await listen<string>('chat://status', (event) => {
    const last = app.messages.at(-1)
    if (last?.role === 'assistant') last.status = event.payload
  })
  await listen<Budget>('chat://budget', (event) => {
    app.budget = event.payload
  })
  await listen<number>('chat://started', (event) => {
    app.chatId = event.payload
    if (app.projectId !== null) void loadChats()
  })
  await listen<ChatDone>('chat://done', (event) => {
    const payload = event.payload
    app.chatId = payload.chat_id
    app.warning = payload.warning ?? ''
    app.streaming = false
    // The DB is the source of truth: take ids, token counts and the
    // incomplete flag from it instead of patching the streamed row.
    void openChat(payload.chat_id)
    if (app.projectId !== null) void loadChats()
  })
  await loadProjects()
}
