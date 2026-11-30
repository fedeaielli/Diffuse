<script lang="ts">
  import Message from './Message.svelte'
  import Composer from './Composer.svelte'
  import SourcePreview from './SourcePreview.svelte'
  import Icon from './Icon.svelte'
  import {
    chats,
    getActiveChat,
    isStreaming,
    newChatForScope,
    regenerate,
    sendQuestion,
  } from '../stores/chats.svelte'
  import { prefersReducedMotion } from 'svelte/motion'
  import { getActiveProject, loadFiles, projectById, projects } from '../stores/projects.svelte'
  import { settings } from '../stores/settings.svelte'
  import { ui, toggleRightPanel, toggleSidebar } from '../stores/ui.svelte'
  import { suggestionsFor } from '../utils/suggestions'

  const activeChat = $derived(getActiveChat())
  const activeProject = $derived(getActiveProject())
  const model = $derived(settings.value.provider.model || 'No model')
  const hasMessages = $derived(chats.messages.length > 0)
  let scroller: HTMLDivElement | null = $state(null)
  let atBottom = $state(true)

  // A project chat suggests its own files; a global chat keeps neutral ones.
  const scopeProject = $derived(
    activeChat?.projectId
      ? projectById(activeChat.projectId)
      : activeChat === null
        ? activeProject
        : null,
  )
  const suggestions = $derived(
    suggestionsFor(scopeProject ? (projects.files[scopeProject.id] ?? []) : []),
  )

  $effect(() => {
    if (scopeProject && !projects.files[scopeProject.id]) void loadFiles(scopeProject.id)
  })

  $effect(() => {
    // Reading the tail keeps the scroll pinned while deltas stream in, unless
    // the reader scrolled up to a source.
    const tail = chats.messages.at(-1)
    void tail?.content
    void tail?.reasoning
    if (scroller && atBottom) scroller.scrollTop = scroller.scrollHeight
  })

  function onScroll() {
    if (!scroller) return
    atBottom = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 48
  }

  function jumpToBottom() {
    if (!scroller) return
    atBottom = true
    scroller.scrollTo({
      top: scroller.scrollHeight,
      behavior: prefersReducedMotion.current ? 'auto' : 'smooth',
    })
  }
</script>

<section class="chat" aria-label="Chat">
  <header class="head">
    {#if !ui.sidebarOpen}
      <button
        type="button"
        class="icon-btn"
        aria-label="Show sidebar (Ctrl+B)"
        title="Show sidebar (Ctrl+B)"
        onclick={toggleSidebar}
      >
        <Icon name="panel-left" size={14} />
      </button>
    {/if}
    <h1 title={activeChat?.title ?? 'New chat'}>{activeChat?.title ?? 'New chat'}</h1>
    <span class="chip">{activeChat?.projectId ? (activeProject?.name ?? 'Project') : 'Global'}</span>
    <span class="chip model">{model}</span>
    <span class="spacer"></span>
    <button
      type="button"
      class="icon-btn"
      aria-label="New chat"
      title="New chat"
      onclick={() => void newChatForScope()}
    >
      <Icon name="square-pen" size={14} />
    </button>
    <button
      type="button"
      class="icon-btn"
      aria-label="Regenerate answer"
      title="Regenerate answer"
      disabled={!activeChat || !hasMessages || isStreaming(activeChat.id)}
      onclick={() => void regenerate()}
    >
      <Icon name="rotate-ccw" size={14} />
    </button>
    {#if !ui.rightPanelOpen}
      <button
        type="button"
        class="icon-btn"
        aria-label="Show RAG panel (Ctrl+Shift+B)"
        onclick={toggleRightPanel}
      >
        <Icon name="panel-right" size={14} />
      </button>
    {/if}
  </header>

  <div class="body" bind:this={scroller} onscroll={onScroll}>
    {#if !hasMessages}
      <div class="empty">
        <svg class="mark" viewBox="0 0 24 24" aria-hidden="true">
          <circle cx="12" cy="12" r="2.2" />
          <circle cx="12" cy="12" r="5.6" />
          <circle cx="12" cy="12" r="9" />
        </svg>
        <p class="title">Ask your files</p>
        <p class="hint">
          {chats.items.length === 0
            ? 'Type a question to start a global chat. Answers cite the file and line or PDF page they come from.'
            : 'Every answer cites the source it came from.'}
        </p>
        <div class="suggestions">
          {#each suggestions as suggestion (suggestion)}
            <button
              type="button"
              class="suggestion"
              onclick={() => void sendQuestion(suggestion)}
            >
              {suggestion}
            </button>
          {/each}
        </div>
      </div>
    {:else}
      {#each chats.messages as message (message.id)}
        <Message {message} streaming={message.id === -1} />
      {/each}
    {/if}
  </div>

  {#if !atBottom && hasMessages}
    <button type="button" class="jump" onclick={jumpToBottom}>Jump to latest</button>
  {/if}

  {#if chats.error}
    <p class="banner" role="alert">{chats.error}</p>
  {/if}

  <Composer />
</section>

<SourcePreview />

<style>
  .chat {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    background: var(--surface-0);
    container-type: inline-size;
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    box-sizing: border-box;
    min-height: var(--h-tabbar);
    padding: 0 var(--sp-2);
    border-bottom: 1px solid var(--border);
  }
  h1 {
    flex: 0 1 auto;
    min-width: 0;
    margin: 0;
    overflow: hidden;
    color: var(--text);
    font-size: var(--fs-md);
    font-weight: 600;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .chip {
    flex: 0 0 auto;
    max-width: 10rem;
    overflow: hidden;
    padding: 1px var(--sp-2);
    border-radius: var(--r-pill);
    background: var(--surface-2);
    color: var(--muted);
    font-size: var(--fs-xs);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chip.model {
    max-width: 12rem;
  }
  /* Metadata gives way before the title does. */
  @container (max-width: 720px) {
    .chip.model {
      display: none;
    }
  }
  @container (max-width: 560px) {
    .chip {
      display: none;
    }
  }
  .spacer {
    flex: 1;
  }
  .icon-btn {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .icon-btn:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
  }
  .icon-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--sp-4) var(--sp-4) 0;
  }
  .suggestions {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--sp-1);
    margin-top: var(--sp-2);
  }
  .suggestion {
    padding: var(--sp-1) var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-pill);
    background: var(--surface-1);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
    cursor: pointer;
  }
  .suggestion:hover {
    border-color: var(--accent);
  }
  .jump {
    align-self: center;
    margin-bottom: var(--sp-1);
    padding: var(--sp-05) var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-pill);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-xs);
    cursor: pointer;
  }
  .jump:hover {
    border-color: var(--accent);
  }
  .banner {
    margin: 0 var(--sp-4) var(--sp-1);
    padding: var(--sp-1) var(--sp-2);
    border: 1px solid color-mix(in srgb, var(--err) 50%, var(--border));
    border-radius: var(--r-sm);
    background: color-mix(in srgb, var(--err) 10%, var(--surface-1));
    color: var(--err);
    font-size: var(--fs-sm);
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--sp-2);
    height: 100%;
    color: var(--muted);
    text-align: center;
  }
  .mark {
    width: 42px;
    height: 42px;
    fill: none;
    stroke: var(--accent-fg);
    stroke-width: 1.1;
    opacity: 0.8;
  }
  .title {
    margin: 0;
    color: var(--text);
    font-size: var(--fs-xl);
  }
  .hint {
    max-width: 34rem;
    margin: 0;
    font-size: var(--fs-sm);
  }
</style>
