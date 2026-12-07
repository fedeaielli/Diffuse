import { state } from './reactive'
import { Channel, invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import { indexState } from './index'
import { pushToast } from './toasts'
import { confirmDialog } from './confirm'
import { chats, loadChats } from './chats'
import { ui } from './ui'

export interface Project {
  id: number
  name: string
  path: string
  status: 'idle' | 'indexing' | 'paused' | 'error'
}

export interface FileEntry {
  relPath: string
  kind: string
  status: 'indexed' | 'no_text' | 'skipped' | 'error'
  error: string | null
  size: number
}

interface IndexReport {
  filesSeen: number
  filesIndexed: number
  filesSkipped: number
  filesFailed: number
  chunks: number
  cancelled: boolean
}

type IndexEvent =
  | { type: 'progress'; done: number; total: number; file: string }
  | { type: 'done'; report: IndexReport }
  | { type: 'error'; message: string }

export const projects = state({
  items: [] as Project[],
  activeId: null as number | null,
  files: {} as Record<number, FileEntry[]>,
})

export function getActiveProject(): Project | null {
  return projects.items.find((project) => project.id === projects.activeId) ?? null
}

export function projectById(id: number): Project | null {
  return projects.items.find((project) => project.id === id) ?? null
}

export async function loadProjects() {
  try {
    projects.items = await invoke<Project[]>('projects_list')
    if (!projects.items.some((project) => project.id === projects.activeId)) {
      projects.activeId = projects.items[0]?.id ?? null
    }
  } catch (error) {
    pushToast(`Could not load projects: ${String(error)}`, 'error', 'app')
  }
}

/// A directory picker, then the backend canonicalizes and rejects unsafe roots.
export async function addProject(): Promise<Project | null> {
  const path = await open({ directory: true, multiple: false, title: 'Add a project folder' })
  if (typeof path !== 'string') return null
  try {
    const project = await invoke<Project>('project_add', { path })
    await loadProjects()
    projects.activeId = project.id
    // Without the embedding model the index run would only fail; onboarding
    // offers the download, then the user can reindex.
    if (indexState.modelReady) void startIndex(project.id)
    pushToast(`Project “${project.name}” added.`, 'success', 'app')
    return project
  } catch (error) {
    pushToast(String(error), 'error', 'app', { title: 'Cannot add the folder' })
    return null
  }
}

export async function renameProject(id: number, name: string) {
  const trimmed = name.trim()
  if (!trimmed) return
  try {
    await invoke('project_rename', { projectId: id, name: trimmed })
    const project = projects.items.find((item) => item.id === id)
    if (project) project.name = trimmed
  } catch (error) {
    pushToast(`Could not rename the project: ${String(error)}`, 'error', 'app')
  }
}

export async function removeProject(id: number) {
  const project = projectById(id)
  const ok = await confirmDialog({
    title: 'Remove project?',
    message: `${project?.name ?? 'This project'} leaves the index. The folder on disk is not touched.`,
    kind: 'warning',
    confirmLabel: 'Remove',
  })
  if (!ok) return
  try {
    await invoke('project_remove', { projectId: id })
    delete projects.files[id]
    if (ui.projectPageId === id) ui.projectPageId = null
    await loadProjects()
    // Its chats became global; the in-memory list must follow.
    await loadChats()
    if (chats.activeId !== null && !chats.items.some((chat) => chat.id === chats.activeId)) {
      chats.activeId = null
      chats.messages = []
      chats.sources = []
      chats.citations = []
    }
    pushToast('Project removed.', 'info', 'app')
  } catch (error) {
    pushToast(String(error), 'error', 'app')
  }
}

export async function loadFiles(projectId: number) {
  try {
    projects.files[projectId] = await invoke<FileEntry[]>('files_list', { projectId })
  } catch (error) {
    pushToast(`Could not read the file tree: ${String(error)}`, 'error', 'app')
  }
}

export async function startIndex(projectId: number) {
  if (indexState.status === 'indexing') return
  indexState.status = 'indexing'
  indexState.error = ''
  indexState.done = 0
  indexState.total = 0
  indexState.file = ''
  indexState.startedAt = Date.now()
  indexState.projectId = projectId
  const channel = new Channel<IndexEvent>()
  channel.onmessage = (event) => {
    if (event.type === 'progress') {
      indexState.done = event.done
      indexState.total = event.total
      indexState.file = event.file
    } else if (event.type === 'done') {
      indexState.status = 'idle'
      indexState.chunks = event.report.chunks
      const { filesIndexed, filesSkipped, filesFailed, cancelled } = event.report
      if (cancelled) {
        pushToast('Indexing stopped. Files already indexed are kept.', 'info', 'app')
      } else {
        pushToast(
          `${filesIndexed} indexed, ${filesSkipped} unchanged, ${filesFailed} failed.`,
          filesFailed ? 'warning' : 'info',
          'app',
        )
      }
      void afterIndex(projectId)
    } else {
      indexState.status = 'error'
      indexState.error = event.message
      pushToast(event.message, 'error', 'app', { title: 'Indexing failed' })
    }
  }
  try {
    await invoke('index_start', { projectId, onEvent: channel })
  } catch (error) {
    indexState.status = 'error'
    indexState.error = String(error)
  }
}

async function afterIndex(projectId: number) {
  await loadProjects()
  await loadFiles(projectId)
}

export async function stopIndex() {
  if (indexState.projectId === null) return
  try {
    await invoke('index_cancel', { projectId: indexState.projectId })
  } catch (error) {
    pushToast(`Could not stop indexing: ${String(error)}`, 'error', 'app')
  }
}

/// Watcher runs are silent: they only ask the UI to reload that project's tree.
export async function listenIndexEvents() {
  await listen<{ projectId: number }>('index-files-changed', (event) => {
    void loadFiles(event.payload.projectId)
  })
}
