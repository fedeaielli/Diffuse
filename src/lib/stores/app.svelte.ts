import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'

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
export type Message = { role: 'user' | 'assistant'; text: string; citations: Citation[] }

export const app = $state({
  projects: [] as Project[],
  projectId: null as number | null,
  files: [] as FileView[],
  messages: [] as Message[],
  indexing: false,
  stats: null as IndexStats | null,
  error: '',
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
  const path = await open({ directory: true, multiple: false })
  if (!path || typeof path !== 'string') return
  const project = await invoke<Project>('add_project', { path })
  await loadProjects()
  await selectProject(project.id)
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
  if (!hasTauri) {
    app.messages.push({ role: 'user', text: question, citations: [] })
    app.messages.push({ role: 'assistant', text: 'Preview only: start with `npm run tauri dev`.', citations: [] })
    return
  }
  app.messages.push({ role: 'user', text: question, citations: [] })
  try {
    const result = await invoke<AskResult>('ask', { projectId: app.projectId, question })
    app.messages.push({ role: 'assistant', text: result.text, citations: result.citations })
  } catch (e) {
    app.error = String(e)
  }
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
  await loadProjects()
}
