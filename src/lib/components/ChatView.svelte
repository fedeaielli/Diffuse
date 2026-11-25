<script lang="ts">
  import Message from './Message.svelte'
  import Composer from './Composer.svelte'
  import SourcePreview from './SourcePreview.svelte'
  import {
    chats,
    getActiveChat,
    newChatForScope,
    regenerate,
    sendQuestion,
  } from '../stores/chats.svelte'
  import { prefersReducedMotion } from 'svelte/motion'
  import { getActiveProject } from '../stores/projects.svelte'
  import { settings } from '../stores/settings.svelte'
  import { ui, toggleRightPanel, toggleSidebar } from '../stores/ui.svelte'

  const activeChat = $derived(getActiveChat())
  const activeProject = $derived(getActiveProject())
  const model = $derived(settings.value.provider.model || 'No model')
  const hasMessages = $derived(chats.messages.length > 0)
  let scroller: HTMLDivElement | null = $state(null)
  let atBottom = $state(true)

  const SUGGESTIONS = [
    'What does this project do?',
    'Summarize the README.',
    'Where is deployment documented?',
  ]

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
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <rect x="1.8" y="2.5" width="12.4" height="11" rx="1.6" />
          <path d="M6 2.5v11" />
          <path d="M3.2 5.5h1.4M3.2 8h1.4" />
        </svg>
      </button>
    {/if}
    <h1>{activeChat?.title ?? 'New chat'}</h1>
    <span class="chip">{activeChat?.projectId ? (activeProject?.name ?? 'Project') : 'Global'}</span>
    <span class="chip model">{model}</span>
    <span class="spacer"></span>
    <button
      type="button"
      class="icon-btn primary"
      aria-label="New chat"
      title="New chat"
      onclick={() => void newChatForScope()}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path d="M13.5 7.5a5.5 5.5 0 0 1-8.2 4.8L2.5 13l.7-2.7A5.5 5.5 0 1 1 13.5 7.5Z" />
        <path d="M8 5.5v4M6 7.5h4" />
      </svg>
    </button>
    <button
      type="button"
      class="icon-btn"
      aria-label="Regenerate answer"
      title="Regenerate answer"
      disabled={!activeChat || !hasMessages || chats.streaming}
      onclick={() => void regenerate()}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path d="M3 8a5 5 0 1 1 1.5 3.6M3 12V8h4" />
      </svg>
    </button>
    {#if !ui.rightPanelOpen}
      <button
        type="button"
        class="icon-btn"
        aria-label="Show RAG panel (Ctrl+Shift+B)"
        onclick={toggleRightPanel}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <rect x="1.8" y="2.5" width="12.4" height="11" rx="1.6" />
          <path d="M10 2.5v11" />
          <path d="M11.6 6.2h1.4M11.6 8h1.4" />
        </svg>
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
          {#each SUGGESTIONS as suggestion (suggestion)}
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
        <Message {message} streaming={chats.streaming && message.id === -1} />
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
    flex-direction: column;
    height: 100%;
    min-height: 0;
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    background: var(--surface-0);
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
    padding: 1px var(--sp-2);
    border-radius: var(--r-pill);
    background: var(--surface-2);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .chip.model {
    max-width: 12rem;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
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
  .icon-btn.primary {
    background: var(--accent);
    color: var(--on-accent);
  }
  .icon-btn.primary:hover:not(:disabled) {
    background: color-mix(in srgb, var(--on-accent) 12%, var(--accent));
    color: var(--on-accent);
  }
  .icon-btn.primary:active {
    transform: scale(0.97);
  }
  .icon-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .icon-btn svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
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
