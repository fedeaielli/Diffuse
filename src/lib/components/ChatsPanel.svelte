<script lang="ts">
  import Icon from './Icon.svelte'
  import ProjectsMenu from './ProjectsMenu.svelte'
  import { chats, createChat, deleteChat, globalChats, renameChat, selectChat } from '../stores/chats.svelte'

  let editing = $state<number | null>(null)
  let draft = $state('')

  const items = $derived(globalChats())

  const DATE_GROUPS = ['Today', 'Yesterday', 'Earlier this week', 'Earlier'] as const

  function bucket(seconds: number): (typeof DATE_GROUPS)[number] {
    const date = new Date(seconds * 1000)
    const now = new Date()
    const start = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()
    const day = new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime()
    const days = Math.round((start - day) / 86_400_000)
    if (days <= 0) return 'Today'
    if (days === 1) return 'Yesterday'
    if (days < 7) return 'Earlier this week'
    return 'Earlier'
  }

  const groups = $derived(
    DATE_GROUPS.map((label) => ({
      label,
      chats: items.filter((chat) => bucket(chat.updatedAt) === label),
    })).filter((group) => group.chats.length > 0),
  )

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
<ProjectsMenu />

{#if items.length === 0}
  <div class="empty">
    <p class="title">No global chats yet</p>
    <p class="hint">Chats that search every project will appear here.</p>
  </div>
{:else}
  {#each groups as group (group.label)}
    <p class="date">{group.label}</p>
    <ul class="list">
      {#each group.chats as chat (chat.id)}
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
              title={chat.title}
              onclick={() => void selectChat(chat.id)}
              ondblclick={() => startRename(chat.id, chat.title)}
            >
              <span class="name">{chat.title}</span>
            </button>
            <span class="acts">
              <button
                type="button"
                class="act"
                aria-label="Rename chat"
                title="Rename"
                onclick={() => startRename(chat.id, chat.title)}
              >
                <Icon name="pencil" size={12} />
              </button>
              <button
                type="button"
                class="act danger"
                aria-label="Delete chat"
                title="Delete"
                onclick={() => void deleteChat(chat.id)}
              >
                <Icon name="x" size={12} />
              </button>
            </span>
          {/if}
        </li>
      {/each}
    </ul>
  {/each}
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
  .new:active {
    transform: scale(0.98);
  }
  .date {
    margin: var(--sp-2) 0 var(--sp-05);
    padding: 0 var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-2xs);
    letter-spacing: 0.06em;
    text-transform: uppercase;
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
    padding: 0 var(--sp-1);
    list-style: none;
  }
  .item {
    position: relative;
    display: flex;
    border-radius: var(--r-sm);
  }
  .item:hover,
  .item:focus-within {
    background: var(--surface-2);
  }
  /* The title owns the full row; the actions ride over its tail on hover, so
     a long chat name is not cut to make room for controls nobody is using. */
  .row {
    display: flex;
    flex: 1;
    align-items: center;
    min-width: 0;
    padding: var(--sp-1) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }
  .row.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .acts {
    position: absolute;
    inset: 0 0 0 auto;
    display: flex;
    align-items: center;
    gap: 1px;
    padding-left: var(--sp-1);
    border-radius: 0 var(--r-sm) var(--r-sm) 0;
    background: inherit;
    opacity: 0;
    pointer-events: none;
  }
  .item:hover .acts,
  .item:focus-within .acts {
    opacity: 1;
    pointer-events: auto;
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
  }
  .act:hover {
    background: var(--surface-3);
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
    font-size: var(--fs-sm);
  }
</style>
