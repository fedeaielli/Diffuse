<script lang="ts">
  import { chats, createChat, deleteChat, globalChats, renameChat, selectChat } from '../stores/chats.svelte'

  let editing = $state<number | null>(null)
  let draft = $state('')

  const items = $derived(globalChats())

  function startRename(id: number, title: string) {
    editing = id
    draft = title
  }

  async function commitRename() {
    if (editing === null) return
    const id = editing
    editing = null
    await renameChat(id, draft)
  }
</script>

<div class="head">
  <button type="button" class="new" onclick={() => void createChat(null)}>New chat</button>
</div>

{#if items.length === 0}
  <div class="empty">
    <p class="title">No chats yet</p>
    <p class="hint">Chats that search every project will appear here.</p>
  </div>
{:else}
  <ul class="list">
    {#each items as chat (chat.id)}
      <li class="item">
        {#if editing === chat.id}
          <input
            class="rename"
            bind:value={draft}
            aria-label="Chat title"
            onblur={() => void commitRename()}
            onkeydown={(event) => {
              if (event.key === 'Enter') void commitRename()
              if (event.key === 'Escape') editing = null
            }}
          />
        {:else}
          <button
            type="button"
            class="row"
            class:active={chats.activeId === chat.id}
            onclick={() => void selectChat(chat.id)}
            ondblclick={() => startRename(chat.id, chat.title)}
          >
            <span class="name">{chat.title}</span>
          </button>
          <button
            type="button"
            class="act"
            aria-label="Rename chat"
            title="Rename"
            onclick={() => startRename(chat.id, chat.title)}
          >
            ✎
          </button>
          <button
            type="button"
            class="act danger"
            aria-label="Delete chat"
            title="Delete"
            onclick={() => void deleteChat(chat.id)}
          >
            ×
          </button>
        {/if}
      </li>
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
    gap: 2px;
  }
  .row {
    flex: 1;
    min-width: 0;
    padding: var(--sp-1) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font-size: var(--fs-md);
    text-align: left;
  }
  .row:hover {
    background: var(--surface-2);
  }
  .row.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
  }
  .name {
    display: block;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .act {
    width: 22px;
    height: 22px;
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
  .act:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .act.danger:hover {
    color: var(--err);
  }
  .rename {
    flex: 1;
    min-width: 0;
    padding: var(--sp-1) var(--sp-2);
    border: 1px solid var(--accent);
    border-radius: var(--r-sm);
    background: var(--surface-0);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
  }
</style>
