<script lang="ts">
  import { onMount } from 'svelte'
  import TitleBar from './lib/components/TitleBar.svelte'
  import ActivityBar from './lib/components/ActivityBar.svelte'
  import Sidebar from './lib/components/Sidebar.svelte'
  import ChatView from './lib/components/ChatView.svelte'
  import RightPanel from './lib/components/RightPanel.svelte'
  import StatusBar from './lib/components/StatusBar.svelte'
  import SettingsModal from './lib/components/SettingsModal.svelte'
  import { ui, applyTheme, type Theme } from './lib/stores/ui.svelte'
  import { app, initApp } from './lib/stores/app.svelte'
  import { settings, loadSettings } from './lib/stores/settings.svelte'

  $effect(() => applyTheme(ui.theme, ui.accent))

  // At 720 px the three-column shell leaves no readable chat area: fold the
  // RAG panel away until there is room for it.
  let innerWidth = $state(1280)
  const showRight = $derived(ui.rightOpen && innerWidth > 900)

  function onKeydown(e: KeyboardEvent) {
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'b') {
      e.preventDefault()
      ui.sidebarOpen = !ui.sidebarOpen
    }
    if (e.ctrlKey && e.shiftKey && !e.altKey && e.key.toLowerCase() === 'b') {
      e.preventDefault()
      ui.rightOpen = !ui.rightOpen
    }
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'k') {
      e.preventDefault()
      ui.paletteOpen = !ui.paletteOpen
    }
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'n') {
      e.preventDefault()
      app.messages = []
    }
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key === ',') {
      e.preventDefault()
      ui.settingsOpen = true
    }
    if (e.key === 'Escape') {
      ui.paletteOpen = false
      ui.settingsOpen = false
    }
  }

  onMount(() => {
    void initApp()
    void loadSettings().then(() => {
      ui.theme = settings.value.appearance.theme as Theme
      ui.accent = settings.value.appearance.accent
    })
  })

  const leftWidth = $derived(
    ui.sidebarOpen ? `calc(var(--w-activitybar) + ${ui.sidebarWidth}px)` : 'var(--w-activitybar)',
  )
  const rightWidth = $derived(ui.rightOpen ? `${ui.rightWidth}px` : '0px')
</script>

<svelte:window bind:innerWidth onkeydown={onKeydown} />

<div class="shell">
  <TitleBar />
  <div class="app">
    <main class="body">
      <div class="left" style="flex: 0 0 {leftWidth}">
        <ActivityBar />
        {#if ui.sidebarOpen}
          <Sidebar />
        {/if}
      </div>
      <div class="gutter" class:open={ui.sidebarOpen}></div>
      <div class="center" style="flex: 1 1 auto">
        <ChatView />
      </div>
      {#if showRight}
        <div class="gutter right"></div>
        <div class="right" style="flex: 0 0 {rightWidth}">
          <RightPanel />
        </div>
      {/if}
    </main>
    <StatusBar />
  </div>
</div>

{#if ui.settingsOpen}
  <SettingsModal />
{/if}

{#if ui.paletteOpen}
  <div class="overlay" role="presentation">
    <button class="backdrop" aria-label="Close command palette" onclick={() => (ui.paletteOpen = false)}></button>
    <div class="palette" role="dialog" aria-label="Command palette">
      <input type="text" placeholder="Search chats, files or type > for commands" aria-label="Search" />
      <p>New chat · Add project · Reindex · Settings · Toggle sidebars</p>
    </div>
  </div>
{/if}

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
    gap: 0;
    min-height: 0;
    padding: var(--sp-2);
  }
  .left,
  .center,
  .right {
    display: flex;
    box-sizing: border-box;
    min-width: 0;
    min-height: 0;
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    overflow: hidden;
    background: var(--surface-1);
  }
  .left {
    border-right: 0;
  }
  .center {
    flex-direction: column;
  }
  .gutter {
    flex: 0 0 var(--sp-2);
  }
  .gutter.open {
    cursor: col-resize;
  }
  .right {
    border-left: 0;
  }
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: 12vh;
  }
  .backdrop {
    position: absolute;
    inset: 0;
    border: 0;
    background: var(--scrim);
  }
  .palette {
    position: relative;
    width: min(560px, 92vw);
    padding: var(--sp-3);
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    background: var(--surface-3);
    box-shadow: var(--shadow-2);
    animation: gp-panel-in var(--t-spring) var(--ease-spring);
  }
  .palette input {
    box-sizing: border-box;
    width: 100%;
  }
  .palette p {
    margin: var(--sp-2) 0 0;
    color: var(--muted);
    font-size: var(--fs-sm);
  }
</style>
