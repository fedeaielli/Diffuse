<script lang="ts">
  import Composer from './Composer.svelte'
  import FilesPanel from './FilesPanel.svelte'
  import Icon from './Icon.svelte'
  import { chats, projectChats, selectChat } from '../stores/chats.svelte'
  import { indexState } from '../stores/index.svelte'
  import { projectById, startIndex, stopIndex } from '../stores/projects.svelte'
  import { ui } from '../stores/ui.svelte'
  import { relativeTime } from '../utils/format'

  let { projectId }: { projectId: number } = $props()

  const project = $derived(projectById(projectId))
  const recent = $derived(projectChats(projectId).slice(0, 5))
  const busy = $derived(indexState.status === 'indexing')
</script>

<section class="page" aria-label="Project">
  <header class="head">
    <div class="title">
      <h1>{project?.name ?? 'Project'}</h1>
      <p class="path">{project?.path ?? ''}</p>
    </div>
    <button
      type="button"
      class="icon-btn"
      aria-label="Close project"
      title="Close project"
      onclick={() => { ui.projectPageId = null }}
    >
      <Icon name="x" size={16} />
    </button>
  </header>

  <div class="scroll">
    <div class="column">
      <div class="prompt">
        <Composer projectId={projectId} />
      </div>

    <section class="group">
      <h2>Recent chats</h2>
      {#if recent.length}
        <ul class="chats">
          {#each recent as chat (chat.id)}
            <li>
              <button type="button" class="chat-row" class:active={chats.activeId === chat.id}
                onclick={() => void selectChat(chat.id)}>
                <span class="name">{chat.title}</span>
                <span class="when">{relativeTime(chat.updatedAt)}</span>
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="note">No chats for this project yet.</p>
      {/if}
    </section>

    <section class="group">
      <h2>Files</h2>
      <FilesPanel {projectId} />
    </section>

    <section class="index">
      <h2>Index</h2>
      <dl>
        <dt>Status</dt>
        <dd>{indexState.status}</dd>
        <dt>Chunks</dt>
        <dd>{indexState.chunks.toLocaleString()}</dd>
        <dt>Embedding model</dt>
        <dd>{indexState.modelReady ? 'Ready' : 'Not downloaded'}</dd>
      </dl>
      {#if busy}
        <p class="note">Indexing {indexState.done}/{indexState.total}… {indexState.file}</p>
      {/if}
      <div class="actions">
        <button type="button" class="btn" disabled={busy} onclick={() => void startIndex(projectId)}>
          Reindex
        </button>
        {#if busy}
          <button type="button" class="btn" onclick={() => void stopIndex()}>Stop</button>
        {/if}
      </div>
    </section>
    </div>
  </div>
</section>

<style>
  .page {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    background: var(--surface-0);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--sp-2);
    min-height: var(--h-tabbar);
    padding: 0 var(--sp-4);
    border-bottom: 1px solid var(--border);
  }
  .title {
    min-width: 0;
  }
  h1 {
    margin: 0;
    overflow: hidden;
    color: var(--text);
    font-size: var(--fs-xl);
    font-weight: 500;
    line-height: 1.15;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .path {
    margin: 0;
    overflow: hidden;
    color: var(--muted);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-xs);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--sp-4);
  }
  .column {
    max-width: 52rem;
    margin: 0 auto;
  }
  .column > * {
    animation: gp-message-in var(--t-base) var(--ease-out) both;
  }
  .column > :nth-child(2) {
    animation-delay: 40ms;
  }
  .column > :nth-child(3) {
    animation-delay: 80ms;
  }
  .column > :nth-child(4) {
    animation-delay: 120ms;
  }
  .prompt {
    margin: 0 0 var(--sp-4);
    padding: var(--sp-2);
    border: 1px solid var(--accent);
    border-radius: var(--r-md);
    background: var(--surface-1);
    box-shadow: inset 0 1px 0 color-mix(in srgb, var(--text) 6%, transparent);
  }
  .prompt :global(.field) {
    padding: 0;
    border: 0;
    background: transparent;
    box-shadow: none;
  }
  .column :global(.composer) {
    max-width: 100%;
    width: 100%;
    margin: 0;
    padding: 0;
  }
  .group {
    max-width: 100%;
    margin: 0 0 var(--sp-4);
    padding: var(--sp-3);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: linear-gradient(180deg, var(--surface-2), var(--surface-1));
  }
  .index {
    margin: 0 0 var(--sp-4);
    padding: var(--sp-3);
    background: transparent;
  }
  .chats {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .chat-row {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    width: 100%;
    min-height: 32px;
    padding: var(--sp-05) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }
  .chat-row:hover {
    background: var(--surface-3);
  }
  .chat-row.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
  }
  .chat-row .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chat-row .when {
    color: var(--muted);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
  }
  h2 {
    margin: 0 0 var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-xs);
    font-weight: 500;
  }
  dl {
    display: grid;
    grid-template-columns: 10rem 1fr;
    gap: var(--sp-1) var(--sp-2);
    margin: 0;
    font-size: var(--fs-sm);
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
    color: var(--text);
  }
  .note {
    margin: var(--sp-2) 0 0;
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .actions {
    display: flex;
    gap: var(--sp-2);
    margin-top: var(--sp-3);
  }
</style>
