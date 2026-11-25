import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export const hasTauri = '__TAURI_INTERNALS__' in window

export type Project = { id: number; path: string; name: string }
export type FileView = { rel_path: string; status: string; kind: string; error: string | null; chunks: number }
export type Citation = { number: number; rel_path: string; locator: string; preview: string }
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
export type ChatDone = {
  text: string
  citations: Citation[]
  citations_validated: boolean
  truncated: boolean
  prompt_tokens: number | null
  warning: string | null
}
export type Message = {
  role: 'user' | 'assistant'
  text: string
  citations: Citation[]
  citations_validated: boolean
  reasoning: string
  status: string
}

export const app = $state({
  projects: [] as Project[],
  projectId: null as number | null,
  files: [] as FileView[],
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

export async function selectProject(id: number | null) {
  app.projectId = id
  app.messages = []
  if (id === null || !hasTauri) {
    app.files = []
    return
  }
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
  app.messages.push({ role: 'user', text: question, citations: [], citations_validated: false, reasoning: '', status: '' })
  app.messages.push({ role: 'assistant', text: '', citations: [], citations_validated: false, reasoning: '', status: 'loading model' })
  if (!hasTauri) {
    app.messages[app.messages.length - 1].text = 'Preview only: start with `npm run tauri dev`.'
    return
  }
  app.streaming = true
  app.error = ''
  app.warning = ''
  try {
    await invoke('chat_stream', { projectId: app.projectId, question })
  } catch (e) {
    app.error = String(e)
    app.streaming = false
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
  await listen<ChatDone>('chat://done', (event) => {
    const last = app.messages.at(-1)
    if (last?.role === 'assistant') {
      last.text = event.payload.text
      last.citations = event.payload.citations
      last.citations_validated = event.payload.citations_validated
      last.status = '' 
    }
    app.warning = event.payload.warning ?? ''
    app.streaming = false
  })
  await loadProjects()
}
