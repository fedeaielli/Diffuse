<script lang="ts">
  import { createChat, projectChats, selectChat, chats } from '../stores/chats.svelte'
  import {
    addProject,
    projects,
    removeProject,
    startIndex,
  } from '../stores/projects.svelte'
  import { indexState } from '../stores/index.svelte'

  let expanded = $state<number[]>([])

  function toggle(id: number) {
    expanded = expanded.includes(id)
      ? expanded.filter((item) => item !== id)
      : [...expanded, id]
  }

  const busy = $derived(indexState.status === 'indexing')
</script>

<div class="head">
  <button type="button" class="new" onclick={() => void addProject()}>Add project</button>
</div>

{#if projects.items.length === 0}
  <div class="empty">
    <p class="title">No projects yet</p>
    <p class="hint">A project is a folder you add to the index.</p>
  </div>
{:else}
  <ul class="list">
    {#each projects.items as project (project.id)}
      {@const isOpen = expanded.includes(project.id)}
      {@const chatsHere = projectChats(project.id)}
      <li class="item">
        <button
          type="button"
          class="chevron"
          aria-label={isOpen ? `Collapse ${project.name}` : `Expand ${project.name}`}
          aria-expanded={isOpen}
          onclick={() => toggle(project.id)}
        >
          <svg viewBox="0 0 16 16" class:closed={!isOpen} aria-hidden="true">
            <path d="M6 4l4 4-4 4" />
          </svg>
        </button>
        <button
          type="button"
          class="row"
          class:active={projects.activeId === project.id}
          title={project.path}
          onclick={() => (projects.activeId = project.id)}
        >
          <span
            class="dot"
            class:busy={project.status === 'indexing'}
            class:err={project.status === 'error'}
            aria-hidden="true"
          ></span>
          <span class="name">{project.name}</span>
        </button>
        <button
          type="button"
          class="act"
          aria-label={`Reindex ${project.name}`}
          title="Reindex"
          disabled={busy}
          onclick={() => void startIndex(project.id)}
        >
          ↻
        </button>
        <button
          type="button"
          class="act danger"
          aria-label={`Remove ${project.name}`}
          title="Remove"
          onclick={() => void removeProject(project.id)}
        >
          ×
        </button>
      </li>
      {#if isOpen}
        <li class="chats">
          {#each chatsHere as chat (chat.id)}
            <button
              type="button"
              class="chat"
              class:active={chats.activeId === chat.id}
              onclick={() => void selectChat(chat.id)}
            >
              <span class="name">{chat.title}</span>
            </button>
          {/each}
          <button type="button" class="chat new-chat" onclick={() => void createChat(project.id)}>
            + New chat
          </button>
        </li>
      {/if}
    {/each}
  </ul>
{/if}

<style>
  .head {
    padding: var(--sp-1);
  }
  .new {
    width: 100%;
    padding: var(--sp-1) var(--sp-2);
    border: 1px dashed var(--border);
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: var(--fs-sm);
    cursor: pointer;
  }
  .new:hover {
    border-color: var(--accent);
    color: var(--text);
  }
  .empty {
    padding: var(--sp-4) var(--sp-3);
    color: var(--muted);
  }
  .title {
    margin: 0 0 var(--sp-1);
    color: var(--text);
    font-size: var(--fs-md);
  }
  .hint {
    margin: 0;
    font-size: var(--fs-sm);
  }
  .list {
    margin: 0;
    padding: var(--sp-1);
    list-style: none;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 1px;
  }
  .chevron {
    display: grid;
    flex: 0 0 18px;
    place-items: center;
    width: 18px;
    height: 22px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .chevron svg {
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    transform: rotate(90deg);
    transition: transform var(--t-fast) var(--ease-out);
  }
  .chevron svg.closed {
    transform: rotate(0deg);
  }
  @media (prefers-reduced-motion: reduce) {
    .chevron svg {
      transition: none;
    }
  }
  .row {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--sp-1);
    min-width: 0;
    padding: var(--sp-1) var(--sp-1);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font-size: var(--fs-md);
    text-align: left;
    cursor: pointer;
  }
  .row:hover {
    background: var(--surface-2);
  }
  .row.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
  }
  .dot {
    flex: 0 0 6px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ok);
  }
  .dot.busy {
    background: var(--warn);
    animation: pulse 1.2s ease-in-out infinite;
  }
  .dot.err {
    background: var(--err);
  }
  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .dot.busy {
      animation: none;
    }
  }
  .name {
    display: block;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .act {
    width: 20px;
    height: 20px;
    padding: 0;
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
    font: inherit;
    cursor: pointer;
    opacity: 0;
  }
  .item:hover .act,
  .act:focus-visible {
    opacity: 1;
  }
  .act:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
  }
  .act:disabled {
    opacity: 0.3;
  }
  .act.danger:hover {
    color: var(--err);
  }
  .chats {
    margin-left: 19px;
    border-left: 1px solid var(--divider);
  }
  .chat {
    display: block;
    width: 100%;
    padding: var(--sp-1) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }
  .chat:hover {
    background: var(--surface-2);
  }
  .chat.active {
    color: var(--accent-fg);
  }
  .new-chat {
    width: calc(100% - var(--sp-2));
    margin: var(--sp-1);
    border-radius: var(--r-pill);
    background: var(--accent);
    color: var(--on-accent);
    text-align: center;
  }
  .new-chat:hover {
    background: color-mix(in srgb, var(--on-accent) 12%, var(--accent));
  }
  .new-chat:active {
    transform: scale(0.98);
  }
</style>
