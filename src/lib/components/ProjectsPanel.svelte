<script lang="ts">
  import Icon from './Icon.svelte'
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
          <Icon name="chevron-right" size={12} class={isOpen ? '' : 'closed'} />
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
          <Icon name="refresh-cw" size={12} />
        </button>
        <button
          type="button"
          class="act danger"
          aria-label={`Remove ${project.name}`}
          title="Remove"
          onclick={() => void removeProject(project.id)}
        >
          <Icon name="x" size={12} />
        </button>
      </li>
      {#if isOpen}
        <li class="chats">
          {#each chatsHere as chat (chat.id)}
            <button
              type="button"
              class="chat"
              class:active={chats.activeId === chat.id}
              title={chat.title}
              onclick={() => void selectChat(chat.id)}
            >
              <span class="name">{chat.title}</span>
            </button>
          {/each}
          <button type="button" class="chat new-chat" onclick={() => void createChat(project.id)}>
            <Icon name="plus" size={12} />
            New chat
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
    border: 1px solid var(--accent);
    border-radius: var(--r-sm);
    background: var(--accent);
    color: var(--on-accent);
    font: inherit;
    font-size: var(--fs-sm);
    font-weight: 500;
    cursor: pointer;
  }
  .new:hover {
    border-color: color-mix(in srgb, var(--on-accent) 30%, var(--accent));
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
  .chevron :global(svg) {
    width: 12px;
    height: 12px;
    stroke-width: 2.5;
    transform: rotate(90deg);
    transition: transform var(--t-fast) var(--ease-out);
  }
  .chevron :global(svg.closed) {
    transform: rotate(0deg);
  }
  @media (prefers-reduced-motion: reduce) {
    .chevron :global(svg) {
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
    font-size: var(--fs-sm);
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
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .row .name {
    font-weight: 500;
  }
  .act {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    padding: 0;
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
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
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    color: var(--muted);
  }
  .new-chat:hover {
    color: var(--text);
  }
</style>
