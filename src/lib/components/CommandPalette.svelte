<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { addProject, getActiveProject, startIndex } from '../stores/projects.svelte'
  import { newGlobalChat } from '../stores/chats.svelte'
  import { openSettings, ui } from '../stores/ui.svelte'
  import { focusTrap } from '../utils/focus'

  interface Command {
    label: string
    hint: string
    run: () => void | Promise<unknown>
  }

  const project = $derived(getActiveProject())

  const commands = $derived<Command[]>([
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

  let query = $state('')
  let selected = $state(0)
  let input: HTMLInputElement | null = $state(null)

  const filtered = $derived(
    commands.filter((command) => command.label.toLowerCase().includes(query.trim().toLowerCase())),
  )

  onMount(() => {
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
    placeholder="Type a command…"
    aria-label="Command"
    spellcheck="false"
  />
  <ul role="listbox" aria-label="Commands">
    {#each filtered as command, index (command.label)}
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
          {#if command.hint}<kbd>{command.hint}</kbd>{/if}
        </button>
      </li>
    {:else}
      <li class="empty">No matching command</li>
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
  kbd {
    padding: var(--sp-05) var(--sp-1);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    background: var(--surface-2);
    color: var(--muted);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-2xs);
  }
  .item.selected kbd {
    color: color-mix(in srgb, var(--on-accent) 75%, transparent);
  }
  .empty {
    padding: var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-sm);
  }
</style>
