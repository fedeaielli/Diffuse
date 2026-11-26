<script lang="ts">
  import Icon from './Icon.svelte'
  import { portal } from '../utils/portal'
  import { ui } from '../stores/ui.svelte'
  import { addProject, projects, removeProject, startIndex } from '../stores/projects.svelte'
  import { chats, createChat, projectChats, selectChat } from '../stores/chats.svelte'
  import { indexState } from '../stores/index.svelte'

  let trigger = $state<HTMLButtonElement>()
  let layerEl = $state<HTMLDivElement>()
  let rootEl = $state<HTMLDivElement>()
  let subEl = $state<HTMLDivElement>()
  let open = $state(false)
  let submenu = $state<number | null>(null)
  let anchor = $state({ top: 0, left: 0, max: 240 })
  let subAnchor = $state({ top: 0, left: 0, max: 240 })
  let hoverTimer: number | undefined
  let closeTimer: number | undefined

  const busy = $derived(indexState.status === 'indexing')
  const WIDTH = 240

  function place(box: DOMRect) {
    let left = box.right - 4
    if (left + WIDTH > window.innerWidth - 8) left = box.left + 4 - WIDTH
    left = Math.max(8, left)
    const top = Math.max(8, box.top - 4)
    return { top, left, max: Math.max(120, window.innerHeight - top - 12) }
  }

  function openMenu() {
    if (trigger) anchor = place(trigger.getBoundingClientRect())
    submenu = null
    open = true
  }

  function closeAll() {
    clearTimeout(hoverTimer)
    clearTimeout(closeTimer)
    open = false
    submenu = null
  }

  function openSub(id: number, target: HTMLElement) {
    clearTimeout(hoverTimer)
    clearTimeout(closeTimer)
    subAnchor = place(target.getBoundingClientRect())
    submenu = id
  }

  function hoverSub(id: number, target: HTMLElement) {
    clearTimeout(hoverTimer)
    hoverTimer = window.setTimeout(() => openSub(id, target), 120)
  }

  function leaveSubSoon() {
    clearTimeout(closeTimer)
    closeTimer = window.setTimeout(() => (submenu = null), 180)
  }

  function focusFirst(container: HTMLElement | null | undefined) {
    container?.querySelector<HTMLElement>('[data-item]')?.focus()
  }

  function move(event: KeyboardEvent, container: HTMLElement | null | undefined) {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return
    const items = [...(container?.querySelectorAll<HTMLElement>('[data-item]') ?? [])]
    if (!items.length) return
    const at = items.indexOf(document.activeElement as HTMLElement)
    const next = event.key === 'ArrowDown' ? (at + 1) % items.length : (at - 1 + items.length) % items.length
    items[next].focus()
    event.preventDefault()
  }

  function onKey(event: KeyboardEvent, container: HTMLElement | null | undefined) {
    if (event.key === 'Escape') {
      event.preventDefault()
      event.stopPropagation()
      closeAll()
      trigger?.focus()
      return
    }
    if (event.key === 'Tab') {
      closeAll()
      return
    }
    move(event, container)
  }

  // Ctrl+3 and the command palette ask the flyout to open itself.
  $effect(() => {
    if (!ui.projectsMenuOpen) return
    ui.projectsMenuOpen = false
    openMenu()
  })

  $effect(() => {
    const el = layerEl
    if (!el || typeof el.showPopover !== 'function') return
    if (open && !el.matches(':popover-open')) el.showPopover()
    else if (!open && el.matches(':popover-open')) el.hidePopover()
  })

  $effect(() => {
    if (!open) return
    const drop = () => closeAll()
    window.addEventListener('scroll', drop, true)
    window.addEventListener('resize', drop)
    return () => {
      window.removeEventListener('scroll', drop, true)
      window.removeEventListener('resize', drop)
    }
  })

  $effect(() => {
    if (!open) return
    const outside = (event: MouseEvent) => {
      const target = event.target
      if (target instanceof Node && (trigger?.contains(target) || layerEl?.contains(target))) return
      closeAll()
      event.preventDefault()
      event.stopPropagation()
    }
    window.addEventListener('click', outside, true)
    return () => window.removeEventListener('click', outside, true)
  })
</script>

<div class="entry">
  <button
    bind:this={trigger}
    class="trigger"
    type="button"
    aria-haspopup="menu"
    aria-expanded={open}
    onclick={() => (open ? closeAll() : openMenu())}
    onkeydown={(event) => {
      if (event.key === 'ArrowDown' || event.key === 'ArrowRight') {
        event.preventDefault()
        openMenu()
        requestAnimationFrame(() => focusFirst(rootEl))
      } else onKey(event, null)
    }}
  >
    <Icon name="layers" size={14} />
    <span class="label">Projects</span>
    <span class="count">{projects.items.length}</span>
    <Icon name="chevron-right" size={12} />
  </button>
</div>

<div class="layer" popover="manual" use:portal bind:this={layerEl}>
  {#if open}
    <button class="scrim" type="button" tabindex="-1" aria-label="Close projects menu" onclick={closeAll}></button>
    <div
      class="popup menu"
      role="menu"
      tabindex="-1"
      aria-label="Projects"
      bind:this={rootEl}
      style:top="{anchor.top}px"
      style:left="{anchor.left}px"
      style:max-height="{anchor.max}px"
      onkeydown={(event) => onKey(event, rootEl)}
      onmouseenter={() => clearTimeout(closeTimer)}
      onmouseleave={leaveSubSoon}
    >
      {#if projects.items.length === 0}
        <p class="hint">No projects yet. Add a folder to index its files.</p>
      {:else}
        {#each projects.items as project (project.id)}
          {@const chatsHere = projectChats(project.id)}
          <div class="row">
            <button
              data-item
              class="item"
              type="button"
              role="menuitem"
              aria-haspopup="menu"
              aria-expanded={submenu === project.id}
              onmouseenter={(event) => hoverSub(project.id, event.currentTarget)}
              onmouseleave={() => clearTimeout(hoverTimer)}
              onfocus={(event) => hoverSub(project.id, event.currentTarget)}
              onclick={(event) => {
                projects.activeId = project.id
                submenu === project.id ? (submenu = null) : openSub(project.id, event.currentTarget)
              }}
              onkeydown={(event) => {
                if (event.key === 'ArrowRight') {
                  event.preventDefault()
                  openSub(project.id, event.currentTarget)
                  requestAnimationFrame(() => focusFirst(subEl))
                } else onKey(event, rootEl)
              }}
            >
              <span class="dot" class:busy={project.status === 'indexing'} class:err={project.status === 'error'}></span>
              <span class="name">{project.name}</span>
              <span class="count">{chatsHere.length}</span>
              <Icon name="chevron-right" size={12} />
            </button>
            <span class="acts">
              <button
                type="button"
                class="act"
                aria-label="Reindex {project.name}"
                title="Reindex"
                disabled={busy}
                onclick={() => void startIndex(project.id)}
              >
                <Icon name="refresh-cw" size={12} />
              </button>
              <button
                type="button"
                class="act danger"
                aria-label="Remove {project.name}"
                title="Remove"
                onclick={() => {
                  void removeProject(project.id).then(() => {
                    if (submenu === project.id) submenu = null
                  })
                }}
              >
                <Icon name="x" size={12} />
              </button>
            </span>
          </div>
        {/each}
      {/if}
      <button
        data-item
        class="item add"
        type="button"
        role="menuitem"
        onclick={() => {
          closeAll()
          void addProject()
        }}
      >
        <Icon name="plus" size={12} />
        Add project…
      </button>
    </div>

    {#if submenu !== null}
      {@const chatsHere = projectChats(submenu)}
      <div
        class="popup menu sub"
        role="menu"
        tabindex="-1"
        aria-label="Chats"
        bind:this={subEl}
        style:top="{subAnchor.top}px"
        style:left="{subAnchor.left}px"
        style:max-height="{subAnchor.max}px"
        onkeydown={(event) => {
          if (event.key === 'ArrowLeft') {
            event.preventDefault()
            submenu = null
            rootEl?.querySelector<HTMLElement>('[aria-expanded="true"]')?.focus()
          } else onKey(event, subEl)
        }}
        onmouseenter={() => clearTimeout(closeTimer)}
        onmouseleave={() => (submenu = null)}
      >
        {#if chatsHere.length === 0}
          <p class="hint">No chats in this project yet.</p>
        {:else}
          {#each chatsHere as chat (chat.id)}
            <button
              data-item
              class="item"
              class:checked={chats.activeId === chat.id}
              type="button"
              role="menuitemradio"
              aria-checked={chats.activeId === chat.id}
              onclick={() => {
                const id = chat.id
                closeAll()
                void selectChat(id)
              }}
            >
              <span class="name">{chat.title}</span>
            </button>
          {/each}
        {/if}
        <button
          data-item
          class="item add"
          type="button"
          role="menuitem"
          onclick={() => {
            const id = submenu
            closeAll()
            if (id !== null) void createChat(id)
          }}
        >
          <Icon name="plus" size={12} />
          New chat
        </button>
      </div>
    {/if}
  {/if}
</div>

<style>
  .entry {
    padding: 0 var(--sp-1) var(--sp-1);
  }
  .trigger {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    width: 100%;
    box-sizing: border-box;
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
  .trigger:hover {
    background: var(--surface-2);
  }
  .trigger:active {
    background: var(--surface-3);
  }
  .trigger :global(svg:last-child) {
    color: var(--muted);
  }
  .label {
    flex: 1;
  }
  .count {
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .layer {
    position: fixed;
    inset: 0;
    z-index: 90;
    width: auto;
    height: auto;
    margin: 0;
    padding: 0;
    overflow: visible;
    border: 0;
    background: transparent;
    pointer-events: none;
  }
  .scrim {
    position: absolute;
    inset: 0;
    border: 0;
    background: transparent;
    cursor: default;
    pointer-events: auto;
  }
  .popup {
    position: absolute;
    pointer-events: auto;
    box-sizing: border-box;
    overflow-y: auto;
    width: min(240px, calc(100vw - 16px));
    padding: var(--sp-05);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-3);
    box-shadow: var(--shadow-1);
    font-size: var(--fs-sm);
    transform-origin: top left;
    animation: gp-menu-in var(--t-fast) var(--ease-out);
  }
  .sub {
    transform-origin: top left;
  }
  .row {
    position: relative;
    display: flex;
    align-items: center;
    border-radius: var(--r-sm);
  }
  .row:hover,
  .row:focus-within {
    background: var(--surface-2);
  }
  .item {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--sp-2);
    min-width: 0;
    padding: var(--sp-1) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font: inherit;
    text-align: left;
    white-space: nowrap;
    cursor: pointer;
  }
  .item:active {
    background: var(--surface-3);
  }
  .item[aria-expanded='true'],
  .item.checked {
    color: var(--accent-fg);
  }
  .item.add {
    color: var(--muted);
  }
  .item.add:hover {
    color: var(--text);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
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
  .row:hover .acts,
  .row:focus-within .acts {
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
  .act:hover:not(:disabled) {
    background: var(--surface-3);
    color: var(--text);
  }
  .act:disabled {
    opacity: 0.3;
  }
  .act.danger:hover {
    color: var(--err);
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
  .hint {
    margin: 0;
    padding: var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
</style>
