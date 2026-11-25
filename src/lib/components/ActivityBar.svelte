<script lang="ts">
  import { ui } from '../stores/ui.svelte'
  import { tip } from '../utils/tooltip'

  function select(view: 'chats' | 'projects' | 'files') {
    if (ui.activeView === view && ui.sidebarOpen) {
      ui.sidebarOpen = false
      return
    }
    ui.activeView = view
    ui.sidebarOpen = true
  }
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
    onclick={() => select('chats')}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 3h16v14H9l-5 4V3Zm3 5h10v1.6H7V8Zm0 3.4h7V13H7v-1.6Z" /></svg>
  </button>
  <button
    type="button"
    class="item"
    class:active={ui.activeView === 'projects'}
    class:open={ui.sidebarOpen}
    use:tip={'Projects'}
    aria-label="Projects"
    aria-pressed={ui.activeView === 'projects' && ui.sidebarOpen}
    onclick={() => select('projects')}
  >
    <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M1.8 3.8h4.4l1.4 1.8h6.6v6.8H1.8z" /><path d="M8.3 7.4v3.4M6.6 9.1h3.4" /></svg>
  </button>
  <button
    type="button"
    class="item"
    class:active={ui.activeView === 'files'}
    class:open={ui.sidebarOpen}
    use:tip={'Explorer'}
    aria-label="Explorer"
    aria-pressed={ui.activeView === 'files' && ui.sidebarOpen}
    onclick={() => select('files')}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7.5 22.5H17.6C17.1 23.4 16.1 24 15 24H7.5C4.2 24 1.5 21.3 1.5 18V6C1.5 4.9 2.1 3.9 3 3.4V18C3 20.5 5 22.5 7.5 22.5ZM21 8.1V18C21 19.7 19.7 21 18 21H7.5C5.8 21 4.5 19.7 4.5 18V3C4.5 1.3 5.8 0 7.5 0H12.9C13.5 0 14.1.2 14.5.7L20.3 6.5C20.8 7 21 7.5 21 8.1Z" /></svg>
  </button>

  <div class="spacer"></div>

  <button
    type="button"
    class="item"
    use:tip={'App menu'}
    aria-label="App menu"
    onclick={() => (ui.settingsOpen = true)}
  >
    <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="3.4" cy="3.4" r="1.25" /><circle cx="8" cy="3.4" r="1.25" /><circle cx="12.6" cy="3.4" r="1.25" /><circle cx="3.4" cy="8" r="1.25" /><circle cx="8" cy="8" r="1.25" /><circle cx="12.6" cy="8" r="1.25" /><circle cx="3.4" cy="12.6" r="1.25" /><circle cx="8" cy="12.6" r="1.25" /><circle cx="12.6" cy="12.6" r="1.25" /></svg>
  </button>
  <button type="button" class="item avatar" use:tip={'Profile'} aria-label="Profile">
    <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6 5C6 3.9 6.9 3 8 3s2 .9 2 2-.9 2-2 2-2-.9-2-2ZM5.5 8h5C11.3 8 12 8.7 12 9.5c0 1.1-.5 2-1.2 2.6-.7.6-1.7.9-2.8.9s-2.1-.3-2.8-.9C4.5 11.5 4 10.6 4 9.5 4 8.7 4.7 8 5.5 8ZM8 0a8 8 0 1 0 0 16A8 8 0 0 0 8 0ZM1 8a7 7 0 1 1 14 0A7 7 0 0 1 1 8Z" /></svg>
  </button>
</nav>

<style>
  .rail {
    display: flex;
    flex: 0 0 var(--w-activitybar);
    flex-direction: column;
    align-items: center;
    gap: var(--sp-0);
    box-sizing: border-box;
    padding: var(--sp-05);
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
  .item svg {
    width: 22px;
    height: 22px;
    fill: currentColor;
  }
  .spacer {
    flex: 1;
  }
</style>
