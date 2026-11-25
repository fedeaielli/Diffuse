<script lang="ts">
  import { chats, createChat, deleteChat, globalChats, projectChats, renameChat, selectChat } from '../stores/chats.svelte'
  import { projects } from '../stores/projects.svelte'

  let editing = $state<number | null>(null)
  let draft = $state('')
  let openProjects = $state<number[]>([])

  const items = $derived(globalChats())
  const openSet = $derived(new Set(openProjects))
  const allOpen = $derived(
    projects.items.length > 0 && projects.items.every((project) => openSet.has(project.id)),
  )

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

  function toggleAll() {
    openProjects = allOpen ? [] : projects.items.map((project) => project.id)
  }

  function toggleProject(id: number) {
    openProjects = openSet.has(id)
      ? openProjects.filter((project) => project !== id)
      : [...openProjects, id]
  }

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

<button
  type="button"
  class="tree-row root"
  aria-expanded={allOpen}
  disabled={projects.items.length === 0}
  onclick={toggleAll}
>
  <span class="chevron" class:closed={!allOpen} aria-hidden="true">
    <svg viewBox="0 0 16 16"><path d="M6 4l4 4-4 4" /></svg>
  </span>
  <span class="name">Projects</span>
  <span class="count">{projects.items.length}</span>
</button>

{#if allOpen || openProjects.length > 0}
  {#each projects.items as project (project.id)}
    {@const open = openSet.has(project.id)}
    {@const chatsHere = projectChats(project.id)}
    <button
      type="button"
      class="tree-row project"
      aria-expanded={open}
      onclick={() => toggleProject(project.id)}
    >
      <span class="chevron" class:closed={!open} aria-hidden="true">
        <svg viewBox="0 0 16 16"><path d="M6 4l4 4-4 4" /></svg>
      </span>
      <span class="name">{project.name}</span>
      <span class="count">{chatsHere.length}</span>
    </button>
    {#if open}
      {#each chatsHere as chat (chat.id)}
        <button
          type="button"
          class="chat-row nested"
          class:active={chats.activeId === chat.id}
          onclick={() => void selectChat(chat.id)}
        >
          <span class="name">{chat.title}</span>
        </button>
      {:else}
        <p class="none">No chats in this project</p>
      {/each}
    {/if}
  {/each}
{/if}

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
  .tree-row {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    width: 100%;
    padding: var(--sp-1) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }
  .tree-row:hover {
    background: var(--surface-2);
  }
  .tree-row.project {
    padding-left: calc(var(--sp-2) + 14px);
  }
  .tree-row:disabled {
    color: var(--disabled);
    cursor: default;
  }
  .chevron {
    display: grid;
    flex: 0 0 12px;
    place-items: center;
    width: 12px;
    height: 12px;
    transform: rotate(90deg);
    transition: transform var(--t-fast) var(--ease-out);
  }
  .chevron.closed {
    transform: rotate(0deg);
  }
  .chevron svg {
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
  }
  @media (prefers-reduced-motion: reduce) {
    .chevron {
      transition: none;
    }
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .count {
    color: var(--muted);
    font-size: var(--fs-2xs);
    font-variant-numeric: tabular-nums;
  }
  .chat-row {
    display: flex;
    width: 100%;
    padding: var(--sp-1) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }
  .chat-row.nested {
    padding-left: calc(var(--sp-2) + 28px);
  }
  .chat-row:hover {
    background: var(--surface-2);
  }
  .chat-row.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
  }
  .none {
    margin: 0;
    padding: 0 var(--sp-2) var(--sp-1) calc(var(--sp-2) + 28px);
    color: var(--muted);
    font-size: var(--fs-xs);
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
