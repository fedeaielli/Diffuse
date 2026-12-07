import { useEffect } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { TooltipProvider } from '@/components/ui/tooltip'
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from '@/components/ui/resizable'
import { Sheet, SheetContent } from '@/components/ui/sheet'
import { useStore } from '@/stores/reactive'
import { ui, toggleSidebar, openSettings } from '@/stores/ui'
import { settings, loadSettings, saveSettingsSoon } from '@/stores/settings'
import { chats, loadChats, newGlobalChat, selectChat, stopStreaming } from '@/stores/chats'
import { getActiveProject, loadProjects, listenIndexEvents, projects, startIndex } from '@/stores/projects'
import { indexState } from '@/stores/index'
import { applyAccent, applyTheme } from '@/lib/utils/themes'
import { TitleBar } from '@/components/TitleBar'
import { StatusBar } from '@/components/StatusBar'
import { Sidebar } from '@/components/Sidebar'
import { ChatView } from '@/components/ChatView'
import { ProjectPage } from '@/components/ProjectPage'
import { RightPanel } from '@/components/RightPanel'
import { Settings } from '@/components/Settings'
import { Onboarding } from '@/components/Onboarding'
import { CommandPalette } from '@/components/CommandPalette'
import { Toasts } from '@/components/Toasts'
import { ConfirmDialog } from '@/components/ConfirmDialog'
import { FilePreview } from '@/components/FilePreview'
import { SourcePreview } from '@/components/SourcePreview'

let wasNarrow: boolean | null = null

function closeDrawersIfNarrow() {
  if (ui.narrow) {
    ui.sidebarOpen = false
    ui.rightPanelOpen = false
  }
}

function applyWindowWidth() {
  const narrow = window.innerWidth < 720
  const entered = narrow && wasNarrow !== true
  ui.narrow = narrow
  if (entered) closeDrawersIfNarrow()
  wasNarrow = narrow
}

export default function App() {
  useStore(ui)
  useStore(settings)
  useStore(chats)
  useStore(projects)
  useStore(indexState)

  useEffect(() => { applyTheme(ui.theme); applyAccent(ui.accent) }, [ui.theme, ui.accent])
  useEffect(() => { document.documentElement.style.fontSize = `${settings.value.appearance.uiFontSize}px` }, [settings.value.appearance.uiFontSize])

  useEffect(() => {
    applyWindowWidth()
    window.addEventListener('resize', applyWindowWidth)
    return () => window.removeEventListener('resize', applyWindowWidth)
  }, [])

  useEffect(() => {
    void (async () => {
      await loadSettings()
      ui.theme = settings.value.appearance.theme
      ui.accent = settings.value.appearance.accent
      ui.sidebarOpen = settings.value.ui.sidebarOpen
      ui.sidebarWidth = settings.value.ui.sidebarWidth
      // The saved layout must pass the same width check as a live resize.
      closeDrawersIfNarrow()
      await loadProjects()
      await listenIndexEvents()
      await loadChats()
      if (chats.activeId === null && chats.items.length) await selectChat(chats.items[0].id)
      try {
        const status = await invoke<{ ready: boolean }>('model_status')
        indexState.modelReady = status.ready
      } catch { /* cosmetic probe */ }
    })()
  }, [])

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      const ctrl = event.ctrlKey && !eAlt(event)
      const key = event.key.toLowerCase()
      if (ctrl && key === 'b' && !event.shiftKey) { event.preventDefault(); if (!event.repeat) toggleSidebar() }
      else if (ctrl && event.shiftKey && key === 'b') { event.preventDefault(); if (!event.repeat) ui.rightPanelOpen = !ui.rightPanelOpen }
      else if (ctrl && key === ',') { event.preventDefault(); if (!event.repeat) openSettings('appearance') }
      else if (ctrl && key === 'p') { event.preventDefault(); if (!event.repeat) ui.commandOpen = true }
      else if (ctrl && key === 'n' && !event.shiftKey) { event.preventDefault(); if (!event.repeat) void newGlobalChat() }
      else if (ctrl && event.shiftKey && key === 'r') {
        event.preventDefault()
        const project = getActiveProject()
        if (!event.repeat && project) void startIndex(project.id)
      } else if (ctrl && !event.shiftKey && ['1', '2', '3'].includes(event.key)) {
        event.preventDefault()
        if (event.repeat) return
        if (event.key === '3') { ui.projectPageId = null; ui.filesOpen = false; ui.sidebarOpen = true; ui.revealProjects = true }
        else {
          ui.projectPageId = event.key === '2' ? getActiveProject()?.id ?? null : null
          ui.filesOpen = event.key === '2'
          ui.sidebarOpen = true
        }
      } else if (event.key === 'Escape' && chats.streamingIds.length > 0 && !ui.settingsOpen && !ui.commandOpen) {
        event.preventDefault()
        void stopStreaming(chats.streamingIds[0])
      }
    }
    window.addEventListener('keydown', onKey, true)
    return () => window.removeEventListener('keydown', onKey, true)
  }, [])

  return (
    <TooltipProvider delay={300}>
      <div className="flex h-screen flex-col bg-background text-foreground">
        <TitleBar />
        <div className="flex min-h-0 flex-1 flex-col">
          <div className="relative flex min-h-0 flex-1 p-2">
            {ui.narrow ? (
              <>
                <div className="min-w-0 flex-1 overflow-hidden rounded-lg border-2 border-foreground/30">
                  {ui.projectPageId !== null ? <ProjectPage projectId={ui.projectPageId} /> : <ChatView />}
                </div>
                <Sheet open={ui.sidebarOpen} onOpenChange={(next) => { ui.sidebarOpen = next }}>
                  <SheetContent side="left" className="w-[min(320px,90vw)] p-0"><Sidebar /></SheetContent>
                </Sheet>
                <Sheet open={ui.rightPanelOpen} onOpenChange={(next) => { ui.rightPanelOpen = next }}>
                  <SheetContent side="right" className="w-[min(420px,92vw)] p-0"><RightPanel /></SheetContent>
                </Sheet>
              </>
            ) : (
              <ResizablePanelGroup key={settings.loaded ? 'loaded' : 'loading'} orientation="horizontal" className="gap-2"
                onLayoutChange={(layout: Record<string, number>) => {
                  const width = layout.sidebar
                  if (ui.sidebarOpen && width) {
                    ui.sidebarWidth = Math.round((width / 100) * window.innerWidth)
                    settings.value.ui.sidebarWidth = ui.sidebarWidth
                    saveSettingsSoon()
                  }
                }}>
                {ui.sidebarOpen && (
                  <>
                    <ResizablePanel id="sidebar"
                      defaultSize={`${Math.min(35, Math.max(15, Math.round((ui.sidebarWidth / Math.max(window.innerWidth, 720)) * 100)))}%`}
                      minSize="15%" maxSize="35%" className="rounded-lg border bg-muted/20">
                      <Sidebar />
                    </ResizablePanel>
                    <ResizableHandle withHandle className="bg-transparent!" />
                  </>
                )}
                <ResizablePanel defaultSize={ui.rightPanelOpen ? '56%' : '78%'} minSize="40%">
                  <div className="h-full overflow-hidden rounded-lg border-2 border-foreground/30">
                    {ui.projectPageId !== null ? <ProjectPage projectId={ui.projectPageId} /> : <ChatView />}
                  </div>
                </ResizablePanel>
                {ui.rightPanelOpen && (
                  <>
                    <ResizableHandle withHandle className="bg-transparent!" />
                    <ResizablePanel defaultSize="22%" minSize="16%" maxSize="35%" className="rounded-lg border">
                      <RightPanel />
                    </ResizablePanel>
                  </>
                )}
              </ResizablePanelGroup>
            )}
          </div>
          <StatusBar />
        </div>
      </div>
      <Settings />
      {settings.loaded && !settings.value.onboarded && <Onboarding />}
      {ui.commandOpen && <CommandPalette />}
      <FilePreview />
      <SourcePreview />
      <Toasts />
      <ConfirmDialog />
    </TooltipProvider>
  )
}

function eAlt(event: KeyboardEvent) {
  return event.altKey || event.metaKey
}
