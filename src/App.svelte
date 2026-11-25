<script lang="ts">
  import { onMount } from 'svelte'
  import { prefersReducedMotion } from 'svelte/motion'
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
  import { loadSettings, saveSettingsSoon, settings } from './lib/stores/settings.svelte'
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
    raw: number
    samples: { t: number; width: number }[]
  }>(null)
  let springFrame = 0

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
      raw: width,
      samples: [{ t: performance.now(), width }],
    }
  }

  function moveResize(e: PointerEvent) {
    if (!drag) return
    const dx = e.clientX - drag.x
    const raw = drag.side === 'left' ? drag.width + dx : drag.width - dx
    drag.raw = raw
    drag.preview = Math.round(resist(raw, drag.min, drag.max))
    const now = performance.now()
    drag.samples.push({ t: now, width: drag.preview })
    // Keep the last 120 ms: enough for a flick, short enough to ignore a pause.
    drag.samples = drag.samples.filter((sample) => now - sample.t <= 120)
  }

  /// Apple's projection: where a flick would stop, not where the finger did.
  function project(velocity: number) {
    const rate = 0.998
    return (velocity / 1000) * rate / (1 - rate)
  }

  function releaseVelocity(samples: { t: number; width: number }[]) {
    if (samples.length < 2) return 0
    const first = samples[0]
    const last = samples[samples.length - 1]
    // A pause before lifting the finger means no flick.
    if (performance.now() - last.t > 100) return 0
    const seconds = (last.t - first.t) / 1000
    return seconds > 0 ? (last.width - first.width) / seconds : 0
  }

  /// Critically damped spring with the release velocity handed off, so the
  /// panel keeps moving at the speed of the finger.
  function springTo(side: Side, from: number, target: number, velocity: number) {
    cancelAnimationFrame(springFrame)
    const apply = (value: number) => {
      if (side === 'left') ui.sidebarWidth = value
      else ui.rightPanelWidth = value
    }
    if (prefersReducedMotion.current) {
      apply(target)
      return
    }
    const omega = (2 * Math.PI) / 0.35
    let offset = from - target
    let speed = velocity
    let last = performance.now()
    const tick = (now: number) => {
      const dt = Math.min(0.064, (now - last) / 1000)
      last = now
      const acceleration = -omega * omega * offset - 2 * omega * speed
      speed += acceleration * dt
      offset += speed * dt
      const value = target + offset
      apply(value)
      if (Math.abs(offset) < 0.5 && Math.abs(speed) < 5) {
        apply(target)
        springFrame = 0
        return
      }
      springFrame = requestAnimationFrame(tick)
    }
    springFrame = requestAnimationFrame(tick)
  }

  function endResize() {
    if (!drag) return
    const { side, min, max, preview, samples } = drag
    const velocity = releaseVelocity(samples)
    const projected = preview + project(velocity)
    const close = projected < min
    const target = close ? min : Math.round(Math.min(max, Math.max(min, projected)))
    if (side === 'left') ui.sidebarWidth = preview
    else ui.rightPanelWidth = preview
    drag = null
    if (close) {
      if (side === 'left') {
        ui.sidebarWidth = min
        ui.sidebarOpen = false
      } else {
        ui.rightPanelWidth = min
        ui.rightPanelOpen = false
      }
      return
    }
    springTo(side, preview, target, velocity)
    if (side === 'left') settings.value.ui.sidebarWidth = target
    else settings.value.ui.rightPanelWidth = target
    saveSettingsSoon()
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

  $effect(() => {
    document.documentElement.style.fontSize = `${settings.value.appearance.uiFontSize}px`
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
    return () => {
      window.removeEventListener('resize', onWindowResize)
      cancelAnimationFrame(springFrame)
    }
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
      {#if ui.sidebarOpen}
        <div class="left" style="flex: 0 0 {leftWidth}">
          <ActivityBar />
          <Sidebar />
        </div>
        <div
          class="gutter open"
          class:active={drag?.side === 'left'}
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize sidebar"
          aria-valuemin={MIN_LEFT}
          aria-valuemax={MAX_LEFT}
          aria-valuenow={Math.round(ui.sidebarWidth)}
          use:tip={`${Math.round(ui.sidebarWidth)}px`}
          onpointerdown={(e) => startResize('left', e)}
        ></div>
      {/if}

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
        <div class="right" style="flex: 0 0 {shownRight}px">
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
    border-radius: var(--r-lg);
    overflow: hidden;
    background: var(--surface-1);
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
</style>

