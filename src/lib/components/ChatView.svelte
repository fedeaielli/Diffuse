<script lang="ts">
  import { getActiveChat } from '../stores/chats.svelte'
  import { getActiveProject } from '../stores/projects.svelte'
  import { settings } from '../stores/settings.svelte'
  import { ui, toggleRightPanel } from '../stores/ui.svelte'

  const activeChat = $derived(getActiveChat())
  const activeProject = $derived(getActiveProject())
</script>

<section class="chat" aria-label="Chat">
  <header class="head">
    <h1>{activeChat?.title ?? 'New chat'}</h1>
    <span class="chip">{activeChat?.projectId === null || !activeChat ? 'Global' : (activeProject?.name ?? 'Project')}</span>
    <span class="chip model">{settings.value.provider.model || 'No model'}</span>
    <span class="spacer"></span>
    {#if !ui.rightPanelOpen}
      <button
        type="button"
        class="icon-btn"
        aria-label="Show RAG panel (Ctrl+Shift+B)"
        onclick={toggleRightPanel}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <rect x="1.8" y="2.5" width="12.4" height="11" rx="1.6" />
          <path d="M10 2.5v11" />
          <path d="M11.6 6.2h1.4M11.6 8h1.4" />
        </svg>
      </button>
    {/if}
  </header>

  <div class="body">
    <div class="empty">
      <svg class="mark" viewBox="0 0 24 24" aria-hidden="true">
        <circle cx="12" cy="12" r="2.2" />
        <circle cx="12" cy="12" r="5.6" />
        <circle cx="12" cy="12" r="9" />
      </svg>
      <p class="title">Ask your files</p>
      <p class="hint">
        Add a project, index it, then ask a question. Answers cite the file and line or
        PDF page they come from.
      </p>
    </div>
  </div>

  <footer class="composer">
    <textarea
      rows="2"
      disabled
      aria-label="Message"
      placeholder="Chat arrives in M3 — the index comes first."
    ></textarea>
  </footer>
</section>

<style>
  .chat {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--surface-0);
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    box-sizing: border-box;
    flex: 0 0 var(--h-tabbar);
    padding: 0 var(--sp-2);
    border-bottom: 1px solid var(--border);
  }
  .head h1 {
    margin: 0;
    overflow: hidden;
    color: var(--text);
    font-size: var(--fs-md);
    font-weight: 500;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .chip {
    flex: 0 0 auto;
    padding: var(--sp-0) var(--sp-1);
    border-radius: var(--r-sm);
    background: var(--surface-2);
    color: var(--muted);
    font-size: var(--fs-2xs);
    white-space: nowrap;
  }
  .chip.model {
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .spacer {
    flex: 1;
  }
  .head svg {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.2;
    stroke-linecap: round;
  }
  .body {
    display: flex;
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .empty {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--sp-2);
    padding: var(--sp-6);
    color: var(--muted);
    text-align: center;
  }
  .mark {
    width: 40px;
    height: 40px;
    fill: none;
    stroke: var(--accent-fg);
    stroke-width: 1;
    opacity: 0.7;
  }
  .title {
    margin: 0;
    color: var(--text);
    font-size: var(--fs-lg);
  }
  .hint {
    max-width: 42ch;
    margin: 0;
    font-size: var(--fs-sm);
    line-height: 1.5;
  }
  .composer {
    padding: var(--sp-2);
    border-top: 1px solid var(--border);
  }
  textarea {
    box-sizing: border-box;
    width: 100%;
    min-height: 56px;
    resize: none;
    padding: var(--sp-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--r-md);
    background: var(--surface-1);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
  }
  textarea:disabled {
    color: var(--disabled);
  }
</style>
