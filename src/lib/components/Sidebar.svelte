<script lang="ts">
  // Derived from GitPad (GPL-3.0), commit 327f105.
  import ChatsPanel from './ChatsPanel.svelte'
  import Icon from './Icon.svelte'
  import { ui, openSettings } from '../stores/ui.svelte'
  import { newGlobalChat } from '../stores/chats.svelte'
  import { settings } from '../stores/settings.svelte'
  import { tip } from '../utils/tooltip'
</script>

<aside class="panel">
  <div class="head">
    <span class="brand">Diffuse</span>
  </div>
  <nav class="actions" aria-label="Sidebar actions">
    <button type="button" class="link primary" use:tip={{ label: 'New chat', shortcut: 'Ctrl+N' }}
      onclick={() => void newGlobalChat()}>
      <Icon name="square-pen" size={16} />
      <span>New chat</span>
    </button>
    <button type="button" class="link" use:tip={{ label: 'Search', shortcut: 'Ctrl+P' }}
      onclick={() => { ui.commandOpen = true }}>
      <Icon name="search" size={16} />
      <span>Search</span>
    </button>
  </nav>
  <div class="scroll">
    <ChatsPanel />
  </div>
  <div class="foot">
    <button type="button" class="link" onclick={() => openSettings('account')}>
      <Icon name="user-round" size={16} />
      <span>{settings.value.profile.name}</span>
    </button>
    <button type="button" class="link" use:tip={{ label: 'Settings', shortcut: 'Ctrl+,' }}
      onclick={() => openSettings('appearance')}>
      <Icon name="settings" size={16} />
      <span>Settings</span>
    </button>
  </div>
</aside>

<style>
  .panel {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--surface-1);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--sp-2);
    box-sizing: border-box;
    min-height: var(--h-tabbar);
    padding: 0 var(--sp-3);
    border-bottom: 1px solid var(--divider);
  }
  .brand {
    color: var(--text);
    font-size: var(--fs-md);
    font-weight: 600;
  }
  .actions {
    display: flex;
    flex-direction: column;
    gap: var(--sp-05);
    margin: var(--sp-2) var(--sp-1);
    padding: var(--sp-2);
    border-radius: var(--r-md);
    background: var(--surface-2);
  }
  .link {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    box-sizing: border-box;
    width: 100%;
    min-height: 32px;
    padding: 0 var(--sp-2);
    border-radius: var(--r-sm);
    color: var(--muted);
    font: inherit;
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }
  .link:hover:not(.primary) {
    background: var(--surface-3);
    color: var(--text);
  }
  .link.primary {
    border: 1px solid var(--accent);
    background: var(--accent);
    color: var(--on-accent);
    font-weight: 500;
  }
  .link > span:first-of-type {
    flex: 1;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .scroll :global(.date) {
    color: var(--muted);
    font-size: var(--fs-2xs);
    font-weight: 500;
  }
  .scroll :global(.date.sub) {
    font-size: var(--fs-xs);
    text-transform: none;
  }
  .foot {
    display: flex;
    flex-direction: column;
    gap: var(--sp-05);
    padding: var(--sp-2);
    border-top: 1px solid var(--divider);
  }
</style>
