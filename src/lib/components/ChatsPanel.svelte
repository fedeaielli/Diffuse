<script lang="ts">
  import { chats } from '../stores/chats.svelte'
</script>

{#if chats.items.length === 0}
  <div class="empty">
    <p class="title">No chats yet</p>
    <p class="hint">Chats that search every project will appear here.</p>
  </div>
{:else}
  <ul class="list">
    {#each chats.items as chat (chat.id)}
      <li>
        <button
          type="button"
          class="row"
          class:active={chats.activeId === chat.id}
          onclick={() => (chats.activeId = chat.id)}
        >
          <span class="name">{chat.title}</span>
        </button>
      </li>
    {/each}
  </ul>
{/if}

<style>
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
  .row {
    display: block;
    width: 100%;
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
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
