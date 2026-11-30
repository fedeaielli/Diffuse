<script lang="ts">
  // Derived from GitPad (GPL-3.0), commit 327f105.
  import ChatsPanel from './ChatsPanel.svelte'
  import FilesPanel from './FilesPanel.svelte'
  import RightPanel from './RightPanel.svelte'
  import Icon from './Icon.svelte'
  import { ui, toggleSidebar, openSettings } from '../stores/ui.svelte'
  import { newChatForScope } from '../stores/chats.svelte'
  import { settings } from '../stores/settings.svelte'
</script>

<aside class="panel">
  <div class="head">
    <span class="brand">Diffuse</span>
    <button
      type="button"
      class="icon-btn"
      aria-label="Hide sidebar (Ctrl+B)"
      title="Hide sidebar (Ctrl+B)"
      onclick={toggleSidebar}
    >
      <Icon name="panel-left" size={14} />
    </button>
  </div>
  <nav class="primary" aria-label="Sidebar">
    <button type="button" class="link" onclick={() => void newChatForScope()}>
      <Icon name="square-pen" size={15} />
      <span>New chat</span>
    </button>
    <button type="button" class="link" onclick={() => { ui.commandOpen = true }}>
      <Icon name="search" size={15} />
      <span>Search</span>
      <kbd>Ctrl P</kbd>
    </button>
    <button type="button" class="link" class:active={ui.modelsOpen} onclick={() => { ui.modelsOpen = !ui.modelsOpen }}>
      <Icon name="cpu" size={15} />
      <span>Models</span>
      <Icon name="chevron-down" size={13} class={!ui.modelsOpen ? 'closed' : ''} />
    </button>
    <button
      type="button"
      class="link"
      class:active={ui.activeView === 'chats' && ui.sidebarOpen}
      onclick={() => { ui.activeView = 'chats'; ui.modelsOpen = false }}
    >
      <Icon name="messages-square" size={15} />
      <span>Chats</span>
    </button>
  </nav>
  <div class="scroll">
    {#if ui.modelsOpen}
      <RightPanel />
    {:else if ui.activeView === 'chats'}
      <ChatsPanel />
    {:else}
      <FilesPanel />
    {/if}
  </div>
  <div class="foot">
    <button type="button" class="link" onclick={() => openSettings('account')}>
      <span class="avatar">{settings.value.profile.initials}</span>
      <span class="who">{settings.value.profile.name}</span>
    </button>
    <button type="button" class="link" onclick={() => openSettings('appearance')}>
      <Icon name="settings" size={15} />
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
    padding: 0 var(--sp-25);
    border-bottom: 1px solid var(--border);
    color: var(--text);
    font-size: var(--fs-md);
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .primary {
    display: flex;
    flex-direction: column;
    gap: var(--sp-0);
    padding: var(--sp-2) var(--sp-1);
    border-bottom: 1px solid var(--divider);
  }
  .link {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    box-sizing: border-box;
    width: 100%;
    min-height: 28px;
    padding: 0 var(--sp-2);
    border-radius: var(--r-sm);
    color: var(--muted);
    font: inherit;
    font-size: var(--fs-md);
    text-align: left;
    cursor: pointer;
  }
  .link:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .link.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
  }
  .link :global(.closed) {
    transform: rotate(-90deg);
  }
  .primary .link > span:first-of-type {
    flex: 1;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  kbd {
    color: var(--muted);
    font-family: inherit;
    font-size: var(--fs-2xs);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .foot {
    display: flex;
    flex-direction: column;
    gap: var(--sp-0);
    padding: var(--sp-1);
    border-top: 1px solid var(--divider);
  }
  .avatar {
    display: grid;
    flex: 0 0 auto;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: var(--r-pill);
    background: color-mix(in srgb, var(--accent) 24%, var(--surface-2));
    color: var(--text);
    font-size: var(--fs-2xs);
    font-weight: 600;
  }
  .foot .who {
    flex: 1;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
