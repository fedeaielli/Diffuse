<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window'
  import { ui } from '../stores/ui.svelte'
  import { tip } from '../utils/tooltip'

  // Plain-browser preview (Vite/Firefox) has no Tauri IPC injected.
  const appWindow = '__TAURI_INTERNALS__' in window ? getCurrentWindow() : null
  let maximized = $state(false)
  $effect(() => {
    if (appWindow) void appWindow.isMaximized().then((v) => (maximized = v))
  })
</script>

<header class="titlebar" data-tauri-drag-region>
  <span class="title" data-tauri-drag-region>
    <span class="logo" aria-hidden="true"></span>
    Cairn
  </span>
  <div class="center">
    <button
      class="search"
      aria-label="Search chats and files (Ctrl+P)"
      use:tip={'Search chats and files (Ctrl+P)'}
      onclick={() => (ui.paletteOpen = true)}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <circle cx="7" cy="7" r="4.2" />
        <path d="M10.2 10.2 13.5 13.5" />
      </svg>
      <span>Search</span>
      <kbd>Ctrl+P</kbd>
    </button>
  </div>
  <div class="spacer" data-tauri-drag-region></div>
  <div class="controls">
    <button class="win" aria-label="Minimize" onclick={() => void appWindow?.minimize()}>
      <svg viewBox="0 0 10 10"><path d="M0 5h10" /></svg>
    </button>
    <button
      class="win"
      aria-label={maximized ? 'Restore' : 'Maximize'}
      onclick={() => void appWindow?.toggleMaximize()}
    >
      {#if maximized}
        <svg viewBox="0 0 10 10"><rect x="1" y="3" width="6" height="6" /></svg>
      {:else}
        <svg viewBox="0 0 10 10"><rect x="0.5" y="0.5" width="9" height="9" /></svg>
      {/if}
    </button>
    <button class="win close" aria-label="Close" onclick={() => void appWindow?.close()}>
      <svg viewBox="0 0 10 10"><path d="M0 0l10 10M10 0 0 10" /></svg>
    </button>
  </div>
</header>

<style>
  .titlebar {
    display: flex;
    flex: 0 0 var(--h-titlebar);
    align-items: center;
    gap: var(--sp-25);
    padding-left: var(--sp-25);
    background: var(--surface-base);
    user-select: none;
  }
  .title {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-sm);
  }
  .logo {
    width: 14px;
    height: 14px;
    border-radius: var(--r-sm);
    background: var(--accent);
  }
  .center {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
  }
  .search {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-2);
    height: 26px;
    padding: 0 var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-1);
    color: var(--muted);
    font-size: var(--fs-sm);
  }
  .search:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .search svg {
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
  }
  kbd {
    color: var(--disabled);
    font-family: inherit;
    font-size: var(--fs-2xs);
  }
  .spacer {
    flex: 1;
  }
  .controls {
    display: flex;
    align-self: stretch;
  }
  .win {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 44px;
    border: 0;
    background: transparent;
    color: var(--muted);
  }
  .win:hover {
    background: var(--surface-2);
  }
  .win.close:hover {
    background: var(--close-hover);
    color: var(--on-accent);
  }
  .win svg {
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.1;
  }
</style>
