<script lang="ts">
  // Derived from GitPad (GPL-3.0), commit 327f105.
  import ChatsPanel from './ChatsPanel.svelte'
  import FilesPanel from './FilesPanel.svelte'
  import RightPanel from './RightPanel.svelte'
  import Icon from './Icon.svelte'
  import { ui, toggleSidebar } from '../stores/ui.svelte'
  import { newChatForScope } from '../stores/chats.svelte'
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
  <nav class="actions" aria-label="Sidebar actions">
    <button type="button" class="link primary" onclick={() => void newChatForScope()}>
      <Icon name="square-pen" size={15} />
      <span>New chat</span>
    </button>
    <button type="button" class="link" onclick={() => { ui.commandOpen = true }}>
      <Icon name="search" size={15} />
      <span>Search</span>
    </button>
    <button
      type="button"
      class="link"
      class:active={ui.activeView === 'files'}
      onclick={() => { ui.activeView = 'files'; ui.modelsOpen = false }}
    >
      <Icon name="file-text" size={15} />
      <span>Files</span>
    </button>
  </nav>
  <div class="scroll">
    <details class="models" bind:open={ui.modelsOpen}>
      <summary>
        <Icon name="cpu" size={15} />
        <span>Models</span>
        <Icon name="chevron-down" size={13} class={!ui.modelsOpen ? 'closed' : ''} />
      </summary>
      <RightPanel />
    </details>
    {#if ui.activeView === 'chats'}
      <ChatsPanel />
    {:else}
      <FilesPanel />
    {/if}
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
    letter-spacing: -0.01em;
  }
  .actions,
  .models {
    margin: var(--sp-1);
    padding: var(--sp-1);
    border-radius: var(--r-md);
    background: var(--surface-2);
  }
  .actions {
    display: flex;
    flex-direction: column;
    gap: var(--sp-0);
  }
  .link,
  .models summary {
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
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }
  .link:hover,
  .models summary:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .link.primary {
    min-height: 26px;
    border: 1px solid var(--border-strong);
    background: var(--surface-3);
    color: var(--text);
    font-weight: 500;
  }
  .link.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
  }
  .link > span:first-of-type,
  .models summary > span:first-of-type {
    flex: 1;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .models :global(.closed) {
    transform: rotate(-90deg);
  }
  .models summary {
    list-style: none;
  }
  .models summary::-webkit-details-marker {
    display: none;
  }
  .models[open] summary {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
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
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .scroll :global(.date.sub) {
    font-size: var(--fs-xs);
    letter-spacing: 0;
    text-transform: none;
  }
</style>
