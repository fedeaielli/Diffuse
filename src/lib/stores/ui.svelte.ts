import type { Citation } from './chats.svelte'

export type View = 'chats' | 'files'

export type SettingsTab =
  | 'appearance'
  | 'models'
  | 'indexing'
  | 'logs'
  | 'account'
  | 'about'

export const ui = $state({
  activeView: 'chats' as View,
  sidebarOpen: true,
  sidebarWidth: 260,
  rightPanelOpen: true,
  rightPanelWidth: 320,
  // Set from the window width; below 720 the panels are drawers over the chat.
  narrow: false,
  settingsOpen: false,
  settingsTab: 'appearance' as SettingsTab,
  commandOpen: false,
  // Set by Ctrl+3 / the command palette so the projects folder reveals itself.
  revealProjects: false,
  theme: 'dark',
  accent: '#0078d4',
  preview: null as Citation | null,
  filePreview: null as { projectId: number; relPath: string } | null,
})

/// Clicking the active rail item folds the panel, like GitPad.
export function selectView(view: View) {
  if (ui.activeView === view && ui.sidebarOpen) {
    ui.sidebarOpen = false
    return
  }
  ui.activeView = view
  ui.sidebarOpen = true
}

export function toggleSidebar() {
  ui.sidebarOpen = !ui.sidebarOpen
}

export function toggleRightPanel() {
  ui.rightPanelOpen = !ui.rightPanelOpen
}

export function openPreview(citation: Citation) {
  ui.preview = citation
}

export function closePreview() {
  ui.preview = null
}

export function openFilePreview(projectId: number, relPath: string) {
  ui.filePreview = { projectId, relPath }
}

export function closeFilePreview() {
  ui.filePreview = null
}

export function openSettings(tab: SettingsTab = 'appearance') {
  ui.settingsTab = tab
  ui.settingsOpen = true
}
