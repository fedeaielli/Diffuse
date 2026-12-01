<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { addProject, getActiveProject, loadFiles, projects, startIndex } from '../stores/projects.svelte'
  import { globalChats, newGlobalChat, projectChats, selectChat } from '../stores/chats.svelte'
  import { openFilePreview, openSettings, ui } from '../stores/ui.svelte'
  import { focusTrap } from '../utils/focus'

  interface Command {
    id: string
    label: string
    hint: string
    group: string
    run: () => void | Promise<unknown>
  }

  const project = $derived(getActiveProject())

  const baseCommands = $derived([
    { label: 'New global chat', hint: 'Ctrl+N', run: () => newGlobalChat() },
    { label: 'Add project…', hint: 'folder', run: () => addProject() },
    ...(project
      ? [
          {
            label: `Reindex ${project.name}`,
            hint: 'Ctrl+Shift+R',
            run: () => startIndex(project.id),
          },
        ]
      : []),
    {
      label: 'Show chats',
      hint: 'Ctrl+1',
      run: () => { ui.projectPageId = null; ui.filesOpen = false; ui.modelsOpen = false },
    },
    {
      label: 'Show files',
      hint: 'Ctrl+2',
      run: () => {
        ui.projectPageId = project?.id ?? null
        ui.filesOpen = true
        ui.modelsOpen = false
      },
    },
    {
      label: 'Show projects',
      hint: 'Ctrl+3',
      run: () => {
        ui.projectPageId = null
        ui.filesOpen = false
        ui.sidebarOpen = true
        ui.revealProjects = true
      },
    },
    { label: 'Settings: Appearance', hint: '', run: () => openSettings('appearance') },
    { label: 'Settings: Models', hint: '', run: () => openSettings('models') },
    { label: 'Settings: Indexing', hint: '', run: () => openSettings('indexing') },
    { label: 'Settings: Logs', hint: '', run: () => openSettings('logs') },
    { label: 'Settings: Account', hint: '', run: () => openSettings('account') },
    { label: 'Settings: About', hint: '', run: () => openSettings('about') },
  ])

  const all = $derived<Command[]>([
    ...baseCommands.map((command) => ({
      ...command,
      id: `cmd:${command.label}`,
      group: 'Commands',
    })),
    ...projects.items.map((item) => ({
      id: `project:${item.id}`,
      label: item.name,
      hint: '',
      group: 'Projects',
      run: () => { ui.projectPageId = item.id; ui.sidebarOpen = true },
    })),
    ...projects.items.flatMap((item) =>
      (projects.files[item.id] ?? []).slice(0, 8).map((file) => ({
        id: `file:${item.id}:${file.relPath}`,
        label: `${item.name}/${file.relPath}`,
        hint: '',
        group: 'Files',
        run: () => openFilePreview(item.id, file.relPath),
      })),
    ),
    ...[...globalChats(), ...projects.items.flatMap((item) => projectChats(item.id))]
      .slice(0, 8)
      .map((chat) => ({
        id: `chat:${chat.id}`,
        label: chat.title,
        hint: '',
        group: 'Chats',
        run: () => { void selectChat(chat.id) },
      })),
  ])

  let query = $state('')
  let selected = $state(0)
  let input: HTMLInputElement | null = $state(null)

  const filtered = $derived(
    all.filter((command) => command.label.toLowerCase().includes(query.trim().toLowerCase())),
  )

  onMount(() => {
    for (const item of projects.items) {
      if (!projects.files[item.id]) void loadFiles(item.id)
    }
    void tick().then(() => input?.focus())
  })

  function close() {
    ui.commandOpen = false
  }

  async function runSelected() {
    const command = filtered[selected]
    if (!command) return
    close()
    await command.run()
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.stopPropagation()
      close()
    } else if (event.key === 'ArrowDown') {
      event.preventDefault()
      selected = filtered.length ? (selected + 1) % filtered.length : 0
    } else if (event.key === 'ArrowUp') {
      event.preventDefault()
      selected = filtered.length ? (selected - 1 + filtered.length) % filtered.length : 0
    } else if (event.key === 'Enter') {
      event.preventDefault()
      void runSelected()
    }
  }
</script>

<div class="scrim" role="presentation" onclick={close}></div>
<div
  class="palette"
  role="dialog"
  aria-modal="true"
  aria-label="Command palette"
  tabindex="-1"
  use:focusTrap
  onkeydown={onKeydown}
>
  <input
    bind:this={input}
    bind:value={query}
    oninput={() => (selected = 0)}
    placeholder="Search commands, projects, files and chats…"
    aria-label="Command"
    spellcheck="false"
  />
  <ul role="listbox" aria-label="Search results">
    {#each filtered as command, index (command.id)}
      {#if index === 0 || filtered[index - 1].group !== command.group}
        <li class="group-label">{command.group}</li>
      {/if}
      <li role="option" aria-selected={index === selected}>
        <button
          type="button"
          class="item"
          class:selected={index === selected}
          onmouseenter={() => (selected = index)}
          onclick={() => {
            close()
            void command.run()
          }}
        >
          <span class="label">{command.label}</span>
          {#if command.hint}<kbd class="keycap">{command.hint}</kbd>{/if}
        </button>
      </li>
    {:else}
      <li class="empty">No results</li>
    {/each}
  </ul>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 70;
    background: var(--scrim);
    animation: gp-fade-in var(--t-fast) var(--ease-out);
  }
  .palette {
    position: fixed;
    top: 16vh;
    left: 50%;
    z-index: 71;
    display: flex;
    flex-direction: column;
    width: min(520px, calc(100vw - 2 * var(--sp-6)));
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    background: var(--surface-2);
    box-shadow: var(--shadow-2);
    transform: translateX(-50%);
    animation: gp-panel-in var(--t-fast) var(--ease-out);
  }
  input {
    height: 40px;
    padding: 0 var(--sp-3);
    border: 0;
    border-bottom: 1px solid var(--border);
    background: var(--surface-1);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
  }
  input:focus-visible {
    outline: var(--focus-ring);
    outline-offset: -2px;
  }
  ul {
    max-height: 50vh;
    margin: 0;
    overflow-y: auto;
    padding: var(--sp-1);
    list-style: none;
  }
  .item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--sp-3);
    width: 100%;
    padding: var(--sp-1) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    text-align: left;
    cursor: pointer;
  }
  .item.selected {
    background: var(--accent);
    color: var(--on-accent);
  }
  .item.selected kbd {
    color: color-mix(in srgb, var(--on-accent) 75%, transparent);
  }
  .group-label {
    padding: var(--sp-2) var(--sp-3) var(--sp-05);
    color: var(--muted);
    font-size: var(--fs-2xs);
  }
  .empty {
    padding: var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-sm);
  }
</style>
