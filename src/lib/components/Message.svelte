<script lang="ts">
  import { marked } from 'marked'
  import DOMPurify from 'dompurify'
  import hljs from 'highlight.js/lib/common'
  import 'highlight.js/styles/github-dark.css'
  import { chats, citationsOf, deleteMessage, editLastQuestion, isStreaming, regenerate, type ChatMessage } from '../stores/chats.svelte'
  import { confirmDialog } from '../stores/confirm.svelte'
  import { pushToast } from '../stores/toasts.svelte'
  import { openPreview, ui } from '../stores/ui.svelte'
  import { openExternal } from '../utils/open'
  import { formatDuration } from '../utils/format'
  import Icon from './Icon.svelte'
  import ThinkingOrb from './ThinkingOrb.svelte'

  const { message, streaming = false }: { message: ChatMessage; streaming?: boolean } = $props()
  const citations = $derived(citationsOf(message))
  const isUser = $derived(message.role === 'user')
  const canRegenerate = $derived(
    !isUser && !streaming && !isStreaming(message.chatId) && chats.messages.at(-1)?.id === message.id,
  )
  const duration = $derived(
    message.durationMs === null ? '' : formatDuration(message.durationMs),
  )
  const canEdit = $derived(
    isUser &&
      !streaming &&
      !isStreaming(message.chatId) &&
      [...chats.messages].reverse().find((item) => item.role === 'user')?.id === message.id,
  )
  let editing = $state(false)
  let draft = $state('')

  async function saveEdit() {
    if (!draft.trim()) return
    const text = draft
    editing = false
    await editLastQuestion(message.id, text)
  }
  const attachments = $derived.by(() => {
    if (!message.attachmentsJson) return []
    try {
      return (JSON.parse(message.attachmentsJson) as string[]).map(
        (path) => path.split(/[\\/]/).at(-1) ?? path,
      )
    } catch {
      return []
    }
  })
  const tps = $derived(
    message.tokensOut && message.durationMs && message.durationMs >= 500 && !message.error
      ? Math.round(message.tokensOut / (message.durationMs / 1000))
      : null,
  )

  let body = $state<HTMLDivElement | null>(null)
  let reasoningOpen = $state(false)
  const phase = $derived(
    chats.phase === 'thinking' ||
    chats.phase === 'searching' ||
    chats.phase === 'processing' ||
    chats.phase === 'writing'
      ? chats.phase
      : null,
  )
  const phaseText = $derived(
    phase === 'searching'
      ? 'Searching sources…'
      : phase === 'processing'
        ? 'Processing…'
        : phase === 'writing'
          ? 'Writing answer…'
          : 'Thinking…',
  )

  async function copy() {
    const text = isUser ? message.content : (body?.innerText ?? message.content)
    try {
      await navigator.clipboard.writeText(text)
      pushToast('Copied.', 'success', 'app')
    } catch {
      pushToast('Could not copy the message.', 'error', 'app')
    }
  }

  // Sources are data, not instructions: images and embeds are stripped before
  // the HTML reaches the DOM, so nothing remote is fetched by rendering.
  const html = $derived.by(() => {
    if (isUser) return ''
    const raw = marked.parse(message.content, { async: false, gfm: true, breaks: true }) as string
    return DOMPurify.sanitize(raw, {
      FORBID_TAGS: ['img', 'iframe', 'object', 'embed', 'form', 'input', 'style', 'video', 'audio'],
      FORBID_ATTR: ['srcset', 'background'],
    })
  })

  $effect(() => {
    void html
    if (!body || streaming || isUser) return
    for (const block of body.querySelectorAll<HTMLElement>('pre code')) {
      if (!block.dataset.highlighted) hljs.highlightElement(block)
    }
  })

  // Delegated: one listener covers every link markdown may render.
  $effect(() => {
    if (!body) return
    const handler = async (event: MouseEvent) => {
      const anchor = (event.target as HTMLElement).closest('a')
      if (!anchor) return
      event.preventDefault()
      const href = anchor.getAttribute('href') ?? ''
      if (!/^https?:\/\//i.test(href)) return
      const ok = await confirmDialog({
        title: 'Open this link?',
        message: href,
        kind: 'info',
        confirmLabel: 'Open in browser',
      })
      if (ok) await openExternal(href)
    }
    body.addEventListener('click', handler)
    return () => body?.removeEventListener('click', handler)
  })
</script>

<article class="message" class:user={isUser}>
  <div class="who">{isUser ? 'You' : 'Diffuse'}</div>
  {#if isUser}
    {#if editing}
      <textarea
        class="edit"
        bind:value={draft}
        aria-label="Edit question"
        onkeydown={(event) => {
          if (event.key === 'Enter' && !event.shiftKey) {
            event.preventDefault()
            void saveEdit()
          }
          if (event.key === 'Escape') editing = false
        }}
      ></textarea>
    {:else}
      <div class="content plain">{message.content}</div>
    {/if}
    {#if attachments.length}
      <div class="attachments">
        {#each attachments as name (name)}
          <span class="attachment"><Icon name="file-text" size={16} />{name}</span>
        {/each}
      </div>
    {/if}
  {:else}
    {#if streaming && phase}
      <button type="button" class="pending" aria-expanded={reasoningOpen}
        aria-label="Toggle reasoning" onclick={() => { reasoningOpen = !reasoningOpen }}>
        <ThinkingOrb {phase} size={20} dark={ui.theme !== 'vs'} />
        <span class="phase">{phaseText}</span>
      </button>
    {:else if message.reasoning}
      <button type="button" class="reasoning-toggle" aria-expanded={reasoningOpen}
        aria-label="Toggle reasoning" onclick={() => { reasoningOpen = !reasoningOpen }}>
        <Icon name="scroll-text" size={16} />
        <span>Reasoning</span>
      </button>
    {/if}
    {#if reasoningOpen && message.reasoning}
      <p class="reasoning">{message.reasoning}</p>
    {/if}
    {#if message.content}
      <!-- eslint-disable-next-line svelte/no-at-html-tags -- sanitized above -->
      <div class="content md" bind:this={body}>
        {@html html}{#if streaming}<span class="caret" aria-hidden="true"></span>{/if}
      </div>
    {/if}
  {/if}
  {#if message.error}
    <p class="error" role="alert">{message.error}</p>
  {/if}
  {#if citations.length}
    <div class="citations">
      {#each citations as citation (citation.index)}
        <button
          type="button"
          class="citation"
          title={`${citation.project}/${citation.path}:${citation.locator}`}
          onclick={() => openPreview(citation)}
        >
          [{citation.index}] {citation.path.split('/').at(-1)}:{citation.locator}
        </button>
      {/each}
    </div>
  {/if}
  {#if !streaming && message.id > 0}
    <div class="actions">
      <button type="button" class="icon-btn" aria-label="Copy message" title="Copy" onclick={() => void copy()}>
        <Icon name="copy" size={16} />
      </button>
      {#if canEdit}
        <button type="button" class="icon-btn" aria-label="Edit question" title="Edit question"
          onclick={() => { draft = message.content; editing = true }}>
          <Icon name="pencil" size={16} />
        </button>
      {/if}
      {#if canRegenerate}
        <button type="button" class="icon-btn" aria-label="Regenerate answer" title="Regenerate" onclick={() => void regenerate()}>
          <Icon name="rotate-ccw" size={16} />
        </button>
      {/if}
      <button type="button" class="icon-btn" aria-label="Delete message" title="Delete" onclick={() => void deleteMessage(message.id)}>
        <Icon name="trash-2" size={16} />
      </button>
      {#if duration}
        <span class="meta" dir="auto">{duration}{#if tps} · {tps} t/s{/if}</span>
      {/if}
    </div>
  {/if}
</article>

<style>
  .message {
    animation: gp-message-in var(--t-base) var(--ease-out) both;
    display: flex;
    flex-direction: column;
    gap: var(--sp-1);
    max-width: 46rem;
    margin: 0 auto var(--sp-4);
    color: var(--text);
  }
  .message.user {
    align-items: flex-end;
  }
  .message:not(.user) {
    align-items: flex-start;
  }
  .who {
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .content {
    box-sizing: border-box;
    width: 100%;
    font-size: var(--fs-md);
    line-height: 1.55;
    overflow-wrap: anywhere;
  }
  .content.plain {
    white-space: pre-wrap;
  }
  .edit {
    box-sizing: border-box;
    width: 100%;
    min-height: 64px;
    padding: var(--sp-2) var(--sp-3);
    border: 1px solid var(--accent-fg);
    border-radius: var(--r-md);
    background: var(--surface-1);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    resize: vertical;
  }
  .attachments {
    display: flex;
    flex-wrap: wrap;
    gap: var(--sp-1);
  }
  .attachment {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-05);
    max-width: 100%;
    overflow: hidden;
    padding: var(--sp-05) var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    background: var(--surface-2);
    color: var(--muted);
    font-size: var(--fs-xs);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* The question carries one accent tint; the answer stays a grey bubble. */
  .user .content {
    width: auto;
    padding: var(--sp-2) var(--sp-3);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: color-mix(in srgb, var(--accent) 14%, var(--surface-1));
  }
  .message:not(.user) .content {
    width: fit-content;
    max-width: min(100%, 72ch);
    padding: var(--sp-2) var(--sp-3);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-2);
  }
  .caret {
    display: inline-block;
    width: 0.5em;
    height: 1em;
    margin-left: 2px;
    background: var(--accent-fg);
    vertical-align: text-bottom;
    animation: blink 1s steps(2) infinite;
  }
  @keyframes blink {
    to {
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .caret {
      animation: none;
    }
  }
  .pending {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-2);
    max-width: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    vertical-align: middle;
    white-space: nowrap;
    cursor: pointer;
  }
  .phase {
    min-width: 0;
    overflow: hidden;
    color: var(--muted);
    font-size: var(--fs-sm);
    text-overflow: ellipsis;
    white-space: nowrap;
    animation: phase-pulse 1.4s var(--ease-out) infinite alternate;
  }
  @keyframes phase-pulse {
    from { opacity: 0.55; }
    to { opacity: 1; }
  }
  @media (prefers-reduced-motion: reduce) {
    .phase {
      animation: none;
    }
  }
  .reasoning-toggle {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-1);
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: var(--fs-xs);
    cursor: pointer;
  }
  .reasoning-toggle:hover {
    color: var(--text);
  }
  .reasoning {
    margin: var(--sp-2) 0 0;
    padding-left: var(--sp-2);
    border-left: 2px solid var(--border-strong);
    color: var(--muted);
    font-size: var(--fs-sm);
    white-space: pre-wrap;
  }
  .citations {
    display: flex;
    flex-wrap: wrap;
    gap: var(--sp-1);
  }
  .citation {
    max-width: 100%;
    overflow: hidden;
    padding: var(--sp-05) var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-pill);
    background: var(--surface-2);
    color: var(--accent-fg);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-xs);
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }
  .citation:hover {
    border-color: var(--accent);
  }
  .error {
    margin: 0;
    color: var(--err);
    font-size: var(--fs-sm);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    opacity: 0;
  }
  .message:hover .actions,
  .message:focus-within .actions {
    opacity: 1;
  }
  @media (hover: none) {
    .actions {
      opacity: 1;
    }
  }
  .meta {
    color: var(--muted);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
  }

  /* Markdown, sanitized before it lands here. */
  .md :global(p) {
    margin: 0 0 var(--sp-2);
  }
  .md :global(p:last-child) {
    margin-bottom: 0;
  }
  .md :global(h1),
  .md :global(h2),
  .md :global(h3) {
    margin: var(--sp-3) 0 var(--sp-1);
    font-size: var(--fs-md);
    font-weight: 500;
  }
  .md :global(ul),
  .md :global(ol) {
    margin: 0 0 var(--sp-2);
    padding-left: var(--sp-4);
  }
  .md :global(li) {
    margin: var(--sp-05) 0;
  }
  .md :global(code) {
    padding: 1px var(--sp-05);
    border-radius: var(--r-sm);
    background: var(--surface-3);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-sm);
  }
  .md :global(pre) {
    margin: 0 0 var(--sp-2);
    overflow-x: auto;
    padding: var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    background: var(--surface-0);
  }
  .md :global(pre code) {
    overflow-wrap: anywhere;
    padding: 0;
    background: transparent;
    font-size: var(--fs-sm);
    white-space: pre-wrap;
  }
  .md :global(blockquote) {
    margin: 0 0 var(--sp-2);
    padding-left: var(--sp-2);
    border-left: 2px solid var(--border-strong);
    color: var(--muted);
  }
  .md :global(table) {
    display: block;
    max-width: 100%;
    overflow-x: auto;
    margin: 0 0 var(--sp-2);
    border-collapse: collapse;
    font-size: var(--fs-sm);
  }
  .md :global(th),
  .md :global(td) {
    padding: var(--sp-05) var(--sp-1);
    border: 1px solid var(--border);
  }
  .md :global(a) {
    color: var(--accent-fg);
  }
  .md :global(hr) {
    margin: var(--sp-3) 0;
    border: 0;
    border-top: 1px solid var(--divider);
  }
</style>
