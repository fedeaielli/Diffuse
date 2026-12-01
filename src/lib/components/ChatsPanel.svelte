<script lang="ts">
  import { tick } from 'svelte'
  import Icon from './Icon.svelte'
  import {
    chats,
    createChat,
    deleteChat,
    exportChat,
    globalChats,
    moveChat,
    projectChats,
    renameChat,
    selectChat,
    type Chat,
  } from '../stores/chats.svelte'
  import { addProject, projects, removeProject, renameProject, startIndex } from '../stores/projects.svelte'
  import { indexState } from '../stores/index.svelte'
  import { saveSettingsSoon, settings } from '../stores/settings.svelte'
  import { ui } from '../stores/ui.svelte'
  import { relativeTime } from '../utils/format'

  let editing = $state<number | null>(null)
  let draft = $state('')
  let query = $state('')
  let limit = $state(100)
  let menu = $state<{ id: number; title: string; projectId: number | null; x: number; y: number } | null>(null)
  let projectMenu = $state<{ id: number; name: string; x: number; y: number } | null>(null)
  let projectsRow = $state<HTMLElement>()
  let showAll = $state(false)
  let editingProject = $state<number | null>(null)
  let projectDraft = $state('')

  // shortcut: titles only; message bodies need a dedicated backend FTS command.
  const items = $derived(globalChats().filter((chat) => chat.title.toLowerCase().includes(query.trim().toLowerCase())))
  // shortcut: first 100 chats only; swap for virtualization if scroll stutters.
  const visible = $derived(items.slice(0, limit))

  $effect(() => {
    query
    limit = 100
  })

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
      chats: visible.filter((chat) => bucket(chat.updatedAt) === label),
    })).filter((group) => group.chats.length > 0),
  )

  function expanded(id: number) {
    return settings.value.ui.expandedProjects.includes(id)
  }

  function clickProject(id: number) {
    projects.activeId = id
    if (ui.projectPageId === id) {
      const open = settings.value.ui.expandedProjects
      settings.value.ui.expandedProjects = open.includes(id) ? [] : [id]
    } else {
      ui.projectPageId = id
      settings.value.ui.expandedProjects = []
    }
    saveSettingsSoon()
  }

  function openProjectMenu(id: number, name: string, x: number, y: number) {
    menu = null
    projectMenu = { id, name, x, y }
  }

  function startProjectRename(id: number, name: string) {
    editingProject = id
    projectDraft = name
  }

  async function commitProjectRename() {
    if (editingProject === null) return
    const id = editingProject
    editingProject = null
    await renameProject(id, projectDraft)
  }

  function toggleProject(id: number) {
    const open = settings.value.ui.expandedProjects.includes(id)
    settings.value.ui.expandedProjects = open ? [] : [id]
    // shortcut: only one tree is open, so it follows the active project; the
    // chat's scope is untouched. Upgrade with a per-project scope switch.
    if (!open) projects.activeId = id
    saveSettingsSoon()
  }

  // Ctrl+2 and the command palette reuse filesOpen as "open the file branch".
  $effect(() => {
    if (!ui.filesOpen || projects.activeId === null) return
    ui.filesOpen = false
    settings.value.ui.projectsOpen = true
    settings.value.ui.expandedProjects = [projects.activeId]
    saveSettingsSoon()
  })

  // Ctrl+3 and the command palette reveal the folder even if it was closed.
  $effect(() => {
    if (!ui.revealProjects) return
    ui.revealProjects = false
    settings.value.ui.projectsOpen = true
    saveSettingsSoon()
    void tick().then(() => projectsRow?.focus())
  })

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

<details class="projects group" bind:open={settings.value.ui.projectsOpen}
  ontoggle={() => saveSettingsSoon()}>
  <summary bind:this={projectsRow}>
    <Icon name="chevron-right" size={16} class={settings.value.ui.projectsOpen ? 'open' : ''} />
    <span class="date group">Projects</span>
    <span class="count">{projects.items.length}</span>
    <button
      type="button"
      class="act"
      aria-label="Add project"
      title="Add project"
      onclick={(event) => {
        event.preventDefault()
        event.stopPropagation()
        void addProject()
      }}
    >
      <Icon name="plus" size={16} />
    </button>
  </summary>

  {#if settings.value.ui.projectsOpen}
    {#if projects.items.length === 0}
      <p class="note">No projects yet — add a folder to index its files</p>
    {:else}
      <ul class="tree">
        {#each projects.items as project (project.id)}
          {@const chatsHere = projectChats(project.id)}
          <li>
            <div class="project-row">
              <button
                type="button"
                class="chevron-btn"
                aria-expanded={expanded(project.id)}
                aria-label="Toggle {project.name}"
                onclick={() => toggleProject(project.id)}
              >
                <span class="chevron" class:closed={!expanded(project.id)} aria-hidden="true">
                  <Icon name="chevron-right" size={16} />
                </span>
              </button>
              {#if editingProject === project.id}
                <input
                  class="rename"
                  bind:value={projectDraft}
                  aria-label="Project name"
                  onblur={() => void commitProjectRename()}
                  onkeydown={(event) => {
                    if (event.key === 'Enter') void commitProjectRename()
                    if (event.key === 'Escape') editingProject = null
                  }}
                />
              {:else}
                <button
                  type="button"
                  class="folder child"
                  class:active={ui.projectPageId === project.id}
                  title={project.path}
                  onclick={() => clickProject(project.id)}
                  oncontextmenu={(event) => {
                    event.preventDefault()
                    openProjectMenu(project.id, project.name, event.clientX, event.clientY)
                  }}
                  onkeydown={(event) => {
                    if (event.key !== 'ContextMenu' && !(event.shiftKey && event.key === 'F10')) return
                    event.preventDefault()
                    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
                    openProjectMenu(project.id, project.name, rect.left, rect.bottom)
                  }}
                >
                  <Icon name="folder" size={16} />
                  <span class="name">{project.name}</span>
                  <span class="dot"
                    class:busy={projects.activeId === project.id && indexState.status === 'indexing'}
                    class:err={projects.activeId === project.id && indexState.status === 'error'}
                  ></span>
                  <span class="count">{chatsHere.length}</span>
                </button>
              {/if}
              <button
                type="button"
                class="project-menu-btn"
                aria-label="Project actions for {project.name}"
                title="Project actions"
                onclick={(event) => {
                  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
                  openProjectMenu(project.id, project.name, rect.right, rect.bottom)
                }}
              >
                <Icon name="ellipsis" size={16} />
              </button>
            </div>
            {#if expanded(project.id)}
              <ul class="chat-list">
                {#each showAll ? chatsHere : chatsHere.slice(0, 8) as chat (chat.id)}
                  {@render chatRow(chat)}
                {/each}
                {#if !showAll && chatsHere.length > 8}
                  <li>
                    <button type="button" class="row add" onclick={() => { showAll = true }}>
                      <span class="name">Show all chats</span>
                    </button>
                  </li>
                {/if}
              </ul>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</details>

<section class="globals group">
  <p class="date">Recent chats</p>
  <div class="head">
    <label class="search">
      <Icon name="search" size={16} />
      <input bind:value={query} aria-label="Search chats" placeholder="Search chats" spellcheck="false" />
    </label>
  </div>
  {#if visible.length === 0}
    <div class="empty">
      <p class="hint">Chats without a project. Attach files to ask about them.</p>
    </div>
  {:else}
    {#each groups as group (group.label)}
      <p class="date sub">{group.label}</p>
      <ul class="list">
        {#each group.chats as chat (chat.id)}
          {@render chatRow(chat)}
        {/each}
      </ul>
    {/each}
    {#if visible.length < items.length}
      <ul class="list">
        <li><button type="button" class="row add" onclick={() => { limit += 100 }}>
          Show more ({items.length - visible.length} left)
        </button></li>
      </ul>
    {/if}
  {/if}
</section>

{#snippet chatRow(chat: Chat)}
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
        oncontextmenu={(event) => {
          event.preventDefault()
          menu = { id: chat.id, title: chat.title, projectId: chat.projectId, x: event.clientX, y: event.clientY }
        }}
      >
        <span class="name">{chat.title}</span>
        <span class="when">{relativeTime(chat.updatedAt)}</span>
      </button>
    {/if}
  </li>
{/snippet}

<svelte:window onpointerdown={(event) => {
  if (!(event.target as HTMLElement).closest('.ctx-menu')) {
    menu = null
    projectMenu = null
  }
}} />

{#if menu}
  <div class="ctx-menu" role="menu" aria-label="Chat actions"
    style:left="{Math.min(menu.x, window.innerWidth - 180)}px"
    style:top="{Math.min(menu.y, window.innerHeight - 124)}px">
    <p class="ctx-title" title={menu.title}>{menu.title}</p>
    <label class="ctx-field">
      Move to
      <select
        aria-label="Move chat to"
        value={menu.projectId ?? ''}
        onchange={(event) => {
          const value = event.currentTarget.value
          void moveChat(menu!.id, value === '' ? null : Number(value))
          menu = null
        }}
      >
        <option value="">Global (no project)</option>
        {#each projects.items as project (project.id)}
          <option value={project.id}>{project.name}</option>
        {/each}
      </select>
    </label>
    <button type="button" role="menuitem" onclick={() => { startRename(menu!.id, menu!.title); menu = null }}>
      <Icon name="pencil" size={16} /> Rename
    </button>
    <button type="button" role="menuitem" onclick={() => { void exportChat(menu!.id); menu = null }}>
      <Icon name="download" size={16} /> Export .md
    </button>
    <button type="button" role="menuitem" class="danger" onclick={() => { void deleteChat(menu!.id); menu = null }}>
      <Icon name="trash-2" size={16} /> Delete
    </button>
  </div>
{/if}

{#if projectMenu}
  <div class="ctx-menu" role="menu" aria-label="Project actions"
    style:left="{Math.min(projectMenu.x, window.innerWidth - 180)}px"
    style:top="{Math.min(projectMenu.y, window.innerHeight - 160)}px">
    <p class="ctx-title" title={projectMenu.name}>{projectMenu.name}</p>
    <button type="button" role="menuitem" onclick={() => { void createChat(projectMenu!.id); projectMenu = null }}>
      <Icon name="square-pen" size={16} /> New chat
    </button>
    <button type="button" role="menuitem" onclick={() => { startProjectRename(projectMenu!.id, projectMenu!.name); projectMenu = null }}>
      <Icon name="pencil" size={16} /> Rename
    </button>
    <button type="button" role="menuitem" class="danger" onclick={() => { void removeProject(projectMenu!.id); projectMenu = null }}>
      <Icon name="trash-2" size={16} /> Remove
    </button>
  </div>
{/if}

<style>
  .ctx-menu {
    position: fixed;
    z-index: 10;
    display: flex;
    flex-direction: column;
    min-width: 160px;
    padding: var(--sp-1);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-3);
    box-shadow: var(--shadow-1);
    animation: gp-menu-in var(--t-fast) var(--ease-out);
    transform-origin: top left;
  }
  .ctx-title {
    margin: 0;
    padding: var(--sp-05) var(--sp-2);
    overflow: hidden;
    color: var(--muted);
    font-size: var(--fs-xs);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ctx-field {
    display: flex;
    flex-direction: column;
    gap: var(--sp-05);
    padding: var(--sp-1) var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .ctx-field select {
    font-size: var(--fs-sm);
  }
  .ctx-menu button {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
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
  .ctx-menu button:hover:not(:disabled) {
    background: var(--surface-2);
  }
  .ctx-menu button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .ctx-menu button.danger {
    color: var(--err);
  }
  .head {
    padding: var(--sp-1);
  }
  .search {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    padding: 0 var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-0);
    color: var(--muted);
  }
  .search:focus-within {
    border-color: var(--accent-fg);
  }
  /* The wrapper is the control: one line, not one per inner field. */
  .search input:focus-visible {
    outline: none;
  }
  .search input {
    flex: 1;
    min-width: 0;
    padding: var(--sp-1) 0;
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
  }
  .search input::placeholder {
    color: var(--muted);
  }
  .group {
    margin: var(--sp-2) var(--sp-1);
    padding: var(--sp-2);
    border-radius: var(--r-md);
    background: var(--surface-2);
  }
  .projects summary {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    min-height: 32px;
    padding: 0 var(--sp-1);
    border-radius: var(--r-sm);
    color: var(--muted);
    font-size: var(--fs-sm);
    list-style: none;
    cursor: pointer;
  }
  .projects summary::-webkit-details-marker {
    display: none;
  }
  .projects summary:hover {
    background: var(--surface-3);
    color: var(--text);
  }
  .projects summary > span:first-of-type {
    flex: 1;
  }
  .projects :global(.open) {
    transform: rotate(90deg);
  }
  .project-row {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--sp-05);
    min-height: 32px;
    padding-right: var(--sp-1);
    border-radius: var(--r-sm);
  }
  .project-row:focus-within,
  :global(.project-row.force-hover) {
    background: var(--surface-3);
  }
  @media (hover: hover) and (pointer: fine) {
    .project-row:hover {
      background: var(--surface-3);
    }
    /* The active tint is the state; hover must not stack a second surface on it. */
    .project-row:has(.folder.child.active):hover {
      background: transparent;
    }
  }
  .project-row:has(.folder.child.active):focus-within,
  :global(.project-row:has(.folder.child.active).force-hover) {
    background: transparent;
  }
  .folder {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--sp-05);
    min-width: 0;
    min-height: 32px;
    padding: var(--sp-05) var(--sp-1);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }
  .project-menu-btn {
    display: grid;
    flex: 0 0 24px;
    place-items: center;
    min-height: 32px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .project-menu-btn:hover {
    color: var(--text);
  }
  .chevron-btn {
    display: grid;
    flex: 0 0 20px;
    place-items: center;
    min-height: 32px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .folder.child {
    padding-left: 0;
  }
  .folder.child.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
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
  .chevron :global(svg) {
    width: 12px;
    height: 12px;
    stroke-width: 2.4;
  }
  @media (prefers-reduced-motion: reduce) {
    .chevron {
      transition: none;
    }
  }
  .tree,
  .chat-list,
  .list {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .chat-list {
    padding-left: var(--sp-3);
  }
  .date {
    margin: var(--sp-2) 0 var(--sp-05);
    padding: 0 var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-2xs);
    font-weight: 500;
  }
  .date.sub {
    margin-top: var(--sp-2);
    font-size: var(--fs-xs);
    text-transform: none;
  }
  .note {
    margin: 0;
    padding: 0 var(--sp-2) var(--sp-1) calc(var(--sp-2) + 12px);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .empty {
    padding: var(--sp-2) var(--sp-3);
    color: var(--muted);
  }
  .hint {
    margin: 0;
    font-size: var(--fs-sm);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .count,
  .when {
    color: var(--muted);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
  }
  .when {
    flex: 0 0 auto;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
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
  }
  .dot.err {
    background: var(--err);
  }
  /* The title owns the full row; the actions ride over its tail on hover, so
     a long chat name is not cut to make room for controls nobody is using. */
  .item {
    position: relative;
    display: flex;
    border-radius: var(--r-sm);
  }
  .item:focus-within,
  :global(.item.force-hover) {
    background: var(--surface-3);
  }
  @media (hover: hover) and (pointer: fine) {
    .item:hover {
      background: var(--surface-3);
    }
    .item:has(.row.active):hover {
      background: transparent;
    }
  }
  .item:has(.row.active):focus-within,
  :global(.item:has(.row.active).force-hover) {
    background: transparent;
  }
  .row {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--sp-05);
    min-width: 0;
    min-height: 32px;
    padding: var(--sp-05) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }
  .row.add {
    color: var(--muted);
  }
  .row.add:hover {
    color: var(--text);
  }
  .row.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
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
  .act:hover:not(:disabled) {
    background: var(--surface-3);
    color: var(--text);
  }
  .act:disabled {
    opacity: 0.3;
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
