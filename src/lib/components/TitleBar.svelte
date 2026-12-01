<script lang="ts">
  import { onMount } from 'svelte'
  import { getCurrentWindow } from '@tauri-apps/api/window'
  import { tip } from '../utils/tooltip'
  import { ui, toggleSidebar } from '../stores/ui.svelte'
  import Icon from './Icon.svelte'

  const appWindow = getCurrentWindow()
  let maximized = $state(false)

  onMount(() => {
    const sync = () => void appWindow.isMaximized().then((v) => (maximized = v)).catch(() => {})
    sync()
    let unlisten: (() => void) | undefined
    void appWindow
      .onResized(sync)
      .then((fn) => (unlisten = fn))
      .catch(() => {})
    return () => unlisten?.()
  })
</script>

<header class="titlebar" data-tauri-drag-region>
  <button
    type="button"
    class="toggle"
    aria-label={ui.sidebarOpen ? 'Hide sidebar' : 'Show sidebar'}
    title={ui.sidebarOpen ? 'Hide sidebar (Ctrl+B)' : 'Show sidebar (Ctrl+B)'}
    use:tip={{ label: ui.sidebarOpen ? 'Hide sidebar' : 'Show sidebar', shortcut: 'Ctrl+B' }}
    onclick={toggleSidebar}
  >
    <Icon name="panel-left" size={16} />
  </button>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <span class="title" data-tauri-drag-region ondblclick={() => void appWindow.toggleMaximize()}>
    <svg class="logo" viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="8" cy="8" r="1.8" />
      <circle cx="8" cy="8" r="4.6" />
      <circle cx="8" cy="8" r="7.2" />
    </svg>
    Diffuse
  </span>

  <div class="spacer" data-tauri-drag-region></div>

  <div class="controls">
    <button class="win" aria-label="Minimize" use:tip={'Minimize'} onclick={() => void appWindow.minimize()}>
      <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M0 5h10" /></svg>
    </button>
    <button
      class="win"
      aria-label={maximized ? 'Restore' : 'Maximize'}
      use:tip={maximized ? 'Restore' : 'Maximize'}
      onclick={() => void appWindow.toggleMaximize()}
    >
      <svg viewBox="0 0 10 10" aria-hidden="true">
        {#if maximized}
          <rect x="0.5" y="2.5" width="7" height="7" />
          <rect x="2.5" y="0.5" width="7" height="7" />
        {:else}
          <rect x="0.5" y="0.5" width="9" height="9" />
        {/if}
      </svg>
    </button>
    <button class="win close" aria-label="Close" use:tip={'Close'} onclick={() => void appWindow.close()}>
      <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M0 0l10 10M10 0L0 10" /></svg>
    </button>
  </div>
</header>

<style>
  .titlebar {
    position: relative;
    display: flex;
    flex: 0 0 var(--h-titlebar);
    align-items: center;
    gap: var(--sp-25);
    padding-left: var(--sp-25);
    background: var(--surface-base);
    user-select: none;
  }
  .toggle {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .toggle:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .title {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    color: var(--muted);
    font-size: var(--fs-sm);
  }
  .logo {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.2;
  }
  .spacer {
    flex: 1;
  }
  .controls {
    display: flex;
    flex: 0 0 auto;
    align-self: stretch;
  }
  .win {
    display: grid;
    place-items: center;
    width: 44px;
    border-radius: 0;
    color: var(--muted);
  }
  .win:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .win.close:hover {
    background: var(--close-hover);
    color: #fff;
  }
  .win svg {
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.1;
  }
</style>
