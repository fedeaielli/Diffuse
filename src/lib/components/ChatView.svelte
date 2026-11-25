<script lang="ts">
  import ConfirmDialog from './ConfirmDialog.svelte'
  import {
    app,
    ask,
    deleteChat,
    newChat,
    openCitation,
    regenerate,
    renameChat,
    stopChat,
  } from '../stores/app.svelte'

  let input = $state('')
  let busy = $state(false)
  let confirmDelete = $state(false)
  let titleDraft = $state('')

  const projectName = $derived(
    app.projects.find((p) => p.id === app.projectId)?.name ?? 'No project',
  )
  const chat = $derived(app.chats.find((c) => c.id === app.chatId) ?? null)
  const lastAssistant = $derived.by(() => {
    for (let i = app.messages.length - 1; i >= 0; i--) {
      if (app.messages[i].role === 'assistant') return i
    }
    return -1
  })

  $effect(() => {
    titleDraft = chat?.title ?? ''
  })

  async function send() {
    const question = input.trim()
    if (!question || busy) return
    input = ''
    busy = true
    try {
      await ask(question)
    } finally {
      busy = false
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Enter' && !event.shiftKey) {
      event.preventDefault()
      void send()
    }
  }

  function commitTitle() {
    const title = titleDraft.trim()
    if (!chat || !title || title === chat.title) return
    void renameChat(title)
  }

  async function confirmRemove() {
    confirmDelete = false
    if (app.chatId !== null) await deleteChat(app.chatId)
  }

  function tokens(message: { tokens_in: number | null; tokens_out: number | null }) {
    if (message.tokens_in === null && message.tokens_out === null) return ''
    return `${message.tokens_in ?? '?'} → ${message.tokens_out ?? '?'} tok`
  }
</script>

<section class="chat">
  <header>
    {#if chat}
      <input
        class="title-input"
        aria-label="Chat title"
        bind:value={titleDraft}
        onblur={commitTitle}
        onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
      />
      <button
        class="icon-btn"
        aria-label="Delete chat"
        title="Delete chat"
        onclick={() => (confirmDelete = true)}>🗑</button
      >
    {:else}
      <span class="title">New chat</span>
    {/if}
    <span class="chip">{projectName}</span>
    <div class="spacer"></div>
    <button class="btn" onclick={newChat}>New chat</button>
  </header>

  <div class="thread">
    {#if app.messages.length === 0}
      <div class="empty">
        <p class="empty-title">Ask your files</p>
        <p class="empty-hint">Add a project, index it, then ask a question.</p>
      </div>
    {:else}
      {#each app.messages as message, index}
        <div class="message" class:user={message.role === 'user'}>
          <span class="role">{message.role === 'user' ? 'You' : 'Cairn'}</span>
          {#if message.status}
            <p class="status">{message.status}…</p>
          {/if}
          {#if message.incomplete}
            <p class="incomplete">Risposta incompleta o interrotta.</p>
          {/if}
          {#if message.reasoning}
            <details class="thinking">
              <summary>Ragionamento</summary>
              <pre>{message.reasoning}</pre>
            </details>
          {/if}
          <p>{message.text}</p>
          {#if message.citations.length}
            <p class="cite-note">
              {message.citations_validated
                ? 'Citazioni validate [n]'
                : 'Fonti recuperate (non citate esplicitamente)'}
            </p>
            <div class="cites">
              {#each message.citations as cite (cite.number)}
                <details>
                  <summary>
                    <button class="cite-link" onclick={() => void openCitation(cite)}>
                      [{cite.number}] {cite.rel_path} · {cite.locator} ↗
                    </button>
                  </summary>
                  <pre>{cite.preview}</pre>
                </details>
              {/each}
            </div>
          {/if}
          <div class="meta">
            <span>{tokens(message)}</span>
            {#if index === lastAssistant && !app.streaming && message.role === 'assistant' && message.id !== 0 && app.chatId !== null}
              <button class="btn btn-ghost" onclick={() => void regenerate()}>Rigenera</button>
            {/if}
          </div>
        </div>
      {/each}
    {/if}
  </div>

  {#if app.warning}
    <p class="warning">{app.warning}</p>
  {/if}
  {#if app.error}
    <p class="error">{app.error}</p>
  {/if}

  <div class="composer">
    <textarea
      bind:value={input}
      onkeydown={onKeydown}
      placeholder="Ask a question about your project…"
      aria-label="Question"
      rows="2"
      disabled={app.projectId === null}
    ></textarea>
    <div class="composer-row">
      <span class="hint">Enter to send · Shift+Enter for a new line</span>
      {#if app.streaming}
        <button class="btn" onclick={() => void stopChat()}>Stop</button>
      {:else}
        <button class="btn btn-primary" disabled={!input.trim() || busy} onclick={() => void send()}>
          Send
        </button>
      {/if}
    </div>
  </div>
</section>

{#if confirmDelete}
  <ConfirmDialog
    title="Delete chat?"
    body="The conversation is removed from the database. Indexed files are untouched."
    confirm="Delete"
    danger
    onconfirm={confirmRemove}
    oncancel={() => (confirmDelete = false)}
  />
{/if}

<style>
  .chat { display: flex; flex: 1; flex-direction: column; min-width: 0; min-height: 0; background: var(--surface-0); }
  header { display: flex; align-items: center; gap: var(--sp-2); box-sizing: border-box; min-height: var(--h-tabbar); padding: 0 var(--sp-25); border-bottom: 1px solid var(--divider); background: var(--surface-1); }
  .title { font-size: var(--fs-sm); font-weight: 500; }
  .title-input { min-width: 120px; max-width: 340px; flex: 0 1 auto; padding: var(--sp-0) var(--sp-1); border: 1px solid transparent; border-radius: var(--r-sm); background: transparent; color: var(--text); font: inherit; font-size: var(--fs-sm); font-weight: 500; }
  .title-input:hover, .title-input:focus { border-color: var(--border); background: var(--surface-0); }
  .chip { padding: var(--sp-0) var(--sp-2); border-radius: var(--r-pill); background: var(--surface-2); color: var(--muted); font-size: var(--fs-xs); }
  .spacer { flex: 1; }
  .thread { flex: 1; min-height: 0; overflow: auto; padding: var(--sp-3); }
  .message { max-width: 760px; margin-bottom: var(--sp-3); padding: var(--sp-2); border-radius: var(--r-lg); background: var(--surface-1); }
  .message.user { margin-left: auto; background: var(--selection); }
  .role { color: var(--muted); font-size: var(--fs-xs); text-transform: uppercase; }
  p { margin: var(--sp-1) 0 0; font-size: var(--fs-sm); white-space: pre-wrap; }
  .status { color: var(--muted); font-size: var(--fs-xs); }
  .incomplete { color: var(--warn); font-size: var(--fs-xs); }
  .thinking { margin-top: var(--sp-1); color: var(--muted); font-size: var(--fs-xs); }
  .thinking pre { max-height: 180px; overflow: auto; padding: var(--sp-1); background: var(--surface-0); white-space: pre-wrap; }
  .cite-note { margin: var(--sp-2) 0 0; color: var(--muted); font-size: var(--fs-xs); }
  .cites { margin-top: var(--sp-1); font-size: var(--fs-xs); }
  details { margin-top: var(--sp-0); }
  summary { cursor: pointer; color: var(--muted); }
  .cite-link { padding: 0; background: transparent; color: var(--accent-fg); font-size: inherit; text-align: left; }
  pre { max-height: 180px; overflow: auto; padding: var(--sp-1); background: var(--surface-0); white-space: pre-wrap; }
  .meta { display: flex; align-items: center; justify-content: space-between; min-height: 22px; color: var(--muted); font-size: var(--fs-xs); }
  .empty { display: flex; height: 100%; flex-direction: column; align-items: center; justify-content: center; gap: var(--sp-2); color: var(--muted); }
  .empty-title { margin: 0; color: var(--text); font-size: var(--fs-lg); }
  .empty-hint { margin: 0; font-size: var(--fs-sm); }
  .error, .warning { margin: 0 var(--sp-2); color: var(--warn); font-size: var(--fs-xs); }
  .composer { margin: var(--sp-2); padding: var(--sp-2); border: 1px solid var(--border); border-radius: var(--r-lg); background: var(--surface-1); }
  textarea { display: block; box-sizing: border-box; width: 100%; min-height: 52px; padding: var(--sp-2); border: 0; border-radius: var(--r-md); background: var(--surface-0); color: var(--text); font: inherit; font-size: var(--fs-md); resize: vertical; }
  .composer-row { display: flex; align-items: center; justify-content: space-between; padding-top: var(--sp-2); }
  .hint { color: var(--muted); font-size: var(--fs-xs); }
</style>
