<script lang="ts">
  import Icon from './Icon.svelte'
  import { ui, selectView, openSettings } from '../stores/ui.svelte'
  import { tip } from '../utils/tooltip'
</script>

<nav class="rail" class:separated={ui.sidebarOpen} aria-label="Primary">
  <button
    type="button"
    class="item"
    class:active={ui.activeView === 'chats'}
    class:open={ui.sidebarOpen}
    use:tip={'Chats'}
    aria-label="Chats"
    aria-pressed={ui.activeView === 'chats' && ui.sidebarOpen}
    onclick={() => selectView('chats')}
  >
    <Icon name="messages-square" size={20} />
  </button>

  <button
    type="button"
    class="item"
    class:active={ui.activeView === 'projects'}
    class:open={ui.sidebarOpen}
    use:tip={'Projects'}
    aria-label="Projects"
    aria-pressed={ui.activeView === 'projects' && ui.sidebarOpen}
    onclick={() => selectView('projects')}
  >
    <Icon name="layers" size={20} />
  </button>

  <button
    type="button"
    class="item"
    class:active={ui.activeView === 'files'}
    class:open={ui.sidebarOpen}
    use:tip={'Files'}
    aria-label="Files"
    aria-pressed={ui.activeView === 'files' && ui.sidebarOpen}
    onclick={() => selectView('files')}
  >
    <Icon name="file-text" size={20} />
  </button>

  <div class="spacer"></div>

  <button
    type="button"
    class="item"
    use:tip={'Settings'}
    aria-label="Settings"
    onclick={() => openSettings('appearance')}
  >
    <Icon name="settings" size={20} />
  </button>
</nav>

<style>
  .rail {
    display: flex;
    flex: 0 0 var(--w-activitybar);
    flex-direction: column;
    align-items: center;
    gap: var(--sp-0);
    padding: var(--sp-05);
    box-sizing: border-box;
    background: var(--surface-1);
  }
  .rail.separated {
    border-right: 1px solid var(--border);
  }
  .item {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: calc(var(--w-activitybar) - 8px);
    height: calc(var(--w-activitybar) - 8px);
    border-radius: var(--r-lg);
    color: var(--muted);
  }
  .item:hover {
    color: var(--text);
  }
  .item.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
  }
  .item.active:not(.open) {
    background: var(--surface-2);
    color: var(--text);
  }
  .spacer {
    flex: 1;
  }
</style>
