<script lang="ts">
  import { onMount } from 'svelte'
  import TitleBar from './lib/components/TitleBar.svelte'
  import ActivityBar from './lib/components/ActivityBar.svelte'
  import Sidebar from './lib/components/Sidebar.svelte'
  import ChatView from './lib/components/ChatView.svelte'
  import RightPanel from './lib/components/RightPanel.svelte'
  import StatusBar from './lib/components/StatusBar.svelte'
  import Settings from './lib/components/Settings.svelte'
  import Toasts from './lib/components/Toasts.svelte'
  import ConfirmDialog from './lib/components/ConfirmDialog.svelte'
  import CommandPalette from './lib/components/CommandPalette.svelte'
  import Onboarding from './lib/components/Onboarding.svelte'
  import FilePreview from './lib/components/FilePreview.svelte'
  import { ui, toggleSidebar, toggleRightPanel, openSettings, selectView } from './lib/stores/ui.svelte'
  import { loadSettings, settings } from './lib/stores/settings.svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { chats, loadChats, newChatForScope, selectChat, stopStreaming } from './lib/stores/chats.svelte'
  import { getActiveProject, listenIndexEvents, loadProjects, startIndex } from './lib/stores/projects.svelte'
  import { indexState } from './lib/stores/index.svelte'
  import { applyTheme, applyAccent } from './lib/utils/themes'
  import { resist } from './lib/utils/rubberband'
  import { tip } from './lib/utils/tooltip'

  const MIN_LEFT = 180
  const MAX_LEFT = 420
  const MIN_RIGHT = 280
  const MAX_RIGHT = 420

  type Side = 'left' | 'right'

  let drag = $state<null | {
    side: Side
    x: number
    width: number
    min: number
    max: number
    preview: number
    target: number
  }>(null)
  let settling = $state<Side | null>(null)

  const shownLeft = $derived(drag?.side === 'left' ? drag.preview : ui.sidebarWidth)
  const shownRight = $derived(drag?.side === 'right' ? drag.preview : ui.rightPanelWidth)
  const leftWidth = $derived(
    ui.sidebarOpen ? `calc(var(--w-activitybar) + ${shownLeft}px)` : 'var(--w-activitybar)',
  )

  function startResize(side: Side, e: PointerEvent) {
    if (e.button !== 0) return
    const open = side === 'left' ? ui.sidebarOpen : ui.rightPanelOpen
    if (!open) return
    e.preventDefault()
    const width = side === 'left' ? ui.sidebarWidth : ui.rightPanelWidth
    drag = {
      side,
      x: e.clientX,
      width,
      min: side === 'left' ? MIN_LEFT : MIN_RIGHT,
      max: side === 'left' ? MAX_LEFT : MAX_RIGHT,
      preview: width,
      target: width,
    }
  }

  function moveResize(e: PointerEvent) {
    if (!drag) return
    const dx = e.clientX - drag.x
    const raw = drag.side === 'left' ? drag.width + dx : drag.width - dx
    drag.target = Math.round(Math.min(drag.max, Math.max(drag.min, raw)))
    drag.preview = Math.round(resist(raw, drag.min, drag.max))
  }

  function endResize() {
    if (!drag) return
    const side = drag.side
    if (side === 'left') ui.sidebarWidth = drag.target
    else ui.rightPanelWidth = drag.target
    drag = null
    settling = side
    // ponytail: settle to the clamp, no velocity handoff; add one only if it reads as a jerk.
    setTimeout(() => (settling = null), 420)
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'b') {
      e.preventDefault()
      if (!e.repeat) toggleSidebar()
      return
    }
    if (e.ctrlKey && e.shiftKey && !e.altKey && e.key.toLowerCase() === 'b') {
      e.preventDefault()
      if (!e.repeat) toggleRightPanel()
      return
    }
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key === ',') {
      e.preventDefault()
      if (!e.repeat) openSettings('appearance')
      return
    }
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'p') {
      e.preventDefault()
      if (!e.repeat) ui.commandOpen = true
      return
    }
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'n') {
      e.preventDefault()
      if (!e.repeat) void newChatForScope()
      return
    }
    if (e.ctrlKey && e.shiftKey && !e.altKey && e.key.toLowerCase() === 'r') {
      e.preventDefault()
      const project = getActiveProject()
      if (!e.repeat && project) void startIndex(project.id)
      return
    }
    if (e.key === 'Escape' && chats.streaming && !ui.settingsOpen && !ui.commandOpen) {
      e.preventDefault()
      void stopStreaming()
      return
    }
    if (e.ctrlKey && !e.shiftKey && !e.altKey && ['1', '2', '3'].includes(e.key)) {
      e.preventDefault()
      if (e.repeat) return
      selectView(e.key === '1' ? 'chats' : e.key === '2' ? 'projects' : 'files')
    }
  }

  function onWindowResize() {
    // Below this width the chat column needs the room; the header button reopens it.
    if (window.innerWidth < 1000 && ui.rightPanelOpen) ui.rightPanelOpen = false
  }

  $effect(() => {
    applyTheme(ui.theme)
    applyAccent(ui.accent)
  })

  onMount(() => {
    onWindowResize()
    window.addEventListener('resize', onWindowResize)
    void (async () => {
      await loadSettings()
      ui.theme = settings.value.appearance.theme
      ui.accent = settings.value.appearance.accent
      ui.sidebarOpen = settings.value.ui.sidebarOpen
      ui.sidebarWidth = settings.value.ui.sidebarWidth
      ui.rightPanelOpen = settings.value.ui.rightPanelOpen
      ui.rightPanelWidth = settings.value.ui.rightPanelWidth
      await loadProjects()
      await listenIndexEvents()
      await loadChats()
      if (chats.activeId === null && chats.items.length) await selectChat(chats.items[0].id)
      try {
        const status = await invoke<{ ready: boolean }>('model_status')
        indexState.modelReady = status.ready
      } catch {
        // The status is cosmetic; a failed probe must not block startup.
      }
    })()
    return () => window.removeEventListener('resize', onWindowResize)
  })
</script>

<svelte:window
  onkeydowncapture={onKeydown}
  onpointermove={moveResize}
  onpointerup={endResize}
  onpointercancel={endResize}
/>

<div class="shell">
  <TitleBar />
  <div class="app">
    <main class="body">
      <div class="left" class:settling={settling === 'left'} style="flex: 0 0 {leftWidth}">
        <ActivityBar />
        {#if ui.sidebarOpen}
          <Sidebar />
        {/if}
      </div>
      <div
        class="gutter"
        class:open={ui.sidebarOpen}
        class:active={drag?.side === 'left'}
        role={ui.sidebarOpen ? 'separator' : 'presentation'}
        aria-orientation={ui.sidebarOpen ? 'vertical' : undefined}
        aria-label="Resize sidebar"
        aria-valuemin={MIN_LEFT}
        aria-valuemax={MAX_LEFT}
        aria-valuenow={Math.round(ui.sidebarWidth)}
        use:tip={`${Math.round(ui.sidebarWidth)}px`}
        onpointerdown={(e) => startResize('left', e)}
      ></div>

      <div class="chat-panel">
        <ChatView />
      </div>

      {#if ui.rightPanelOpen}
        <div
          class="gutter"
          class:open
          class:active={drag?.side === 'right'}
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize RAG panel"
          aria-valuemin={MIN_RIGHT}
          aria-valuemax={MAX_RIGHT}
          aria-valuenow={Math.round(ui.rightPanelWidth)}
          use:tip={`${Math.round(ui.rightPanelWidth)}px`}
          onpointerdown={(e) => startResize('right', e)}
        ></div>
        <div class="right" class:settling={settling === 'right'} style="flex: 0 0 {shownRight}px">
          <RightPanel />
        </div>
      {/if}
    </main>
    <StatusBar />
  </div>
</div>

{#if ui.settingsOpen}
  <Settings />
{/if}

{#if settings.loaded && !settings.value.onboarded}
  <Onboarding />
{/if}

{#if ui.commandOpen}
  <CommandPalette />
{/if}

<FilePreview />
<Toasts />
<ConfirmDialog />

<style>
  .shell {
    display: flex;
    flex-direction: column;
    height: 100vh;
    background: var(--surface-base);
  }
  .app {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }
  .body {
    display: flex;
    flex: 1;
    min-height: 0;
    padding: var(--sp-2);
  }
  .left {
    display: flex;
    box-sizing: border-box;
    flex: 0 0 auto;
    min-width: 0;
    border: 1px solid var(--border);
    border-right: 0;
    border-radius: var(--r-lg) 0 0 var(--r-lg);
    overflow: hidden;
    background: var(--surface-1);
  }
  .left.settling,
  .right.settling {
    transition: flex-basis var(--t-spring) var(--ease-spring);
  }
  .chat-panel {
    display: flex;
    flex: 1;
    min-width: 0;
    min-height: 0;
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    overflow: hidden;
  }
  /* The left panel and the chat column share one seam; the right panel has its
     own gutter and keeps all four corners. */
  .body > .left + .gutter {
    flex-basis: var(--sp-2);
  }
  .right {
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    flex: 0 0 auto;
    min-width: 0;
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    overflow: hidden;
  }
  .gutter {
    position: relative;
    z-index: 1;
    flex: 0 0 var(--sp-2);
    touch-action: none;
  }
  .gutter::before {
    position: absolute;
    inset: 0 -4px;
    content: '';
  }
  .gutter::after {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 50%;
    width: 4px;
    border-radius: var(--r-pill);
    background: transparent;
    transform: translateX(-50%);
    transition: background var(--t-fast);
    content: '';
    pointer-events: none;
  }
  .gutter.open {
    cursor: col-resize;
  }
  .gutter.open:hover::after {
    background: var(--border-strong);
  }
  .gutter.open.active::after {
    background: var(--accent);
  }
  @media (prefers-reduced-motion: reduce) {
    .left.settling,
    .right.settling {
      transition: none;
    }
  }
</style>

