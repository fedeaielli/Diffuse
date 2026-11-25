<script lang="ts">
  import { onMount } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { pushToast } from '../stores/toasts.svelte'

  interface LogFile {
    name: string
    bytes: number
    modified: number
  }

  let files = $state<LogFile[]>([])
  let selected = $state('')
  let text = $state('')
  let query = $state('')
  let severity = $state('all')
  let busy = $state(false)

  const filtered = $derived(
    text
      .split('\n')
      .filter((line) => {
        if (severity === 'error' && !/error|panic/i.test(line)) return false
        if (severity === 'warn' && !/warn/i.test(line)) return false
        return !query || line.toLowerCase().includes(query.toLowerCase())
      })
      .join('\n'),
  )

  function format(bytes: number) {
    return bytes >= 1024 ? `${(bytes / 1024).toFixed(1)} KB` : `${bytes} B`
  }

  async function refresh() {
    busy = true
    try {
      files = await invoke<LogFile[]>('logs_list')
      if (!files.some((file) => file.name === selected)) selected = files[0]?.name ?? ''
      await load()
    } catch (error) {
      pushToast(String(error), 'error', 'app')
    } finally {
      busy = false
    }
  }

  async function load() {
    if (!selected) {
      text = ''
      return
    }
    text = await invoke<string>('logs_read', { name: selected, lines: 500 })
  }

  async function copy() {
    try {
      await navigator.clipboard.writeText(filtered)
      pushToast('Visible log lines copied.', 'info', 'app')
    } catch (error) {
      pushToast(String(error), 'error', 'app')
    }
  }

  onMount(() => void refresh())
</script>

<div class="group">
  <h3>Log files</h3>
  <div class="row">
    <label class="field">
      <span>File</span>
      <select
        bind:value={selected}
        onchange={() => void load()}
      >
        {#each files as file (file.name)}
          <option value={file.name}>{file.name} · {format(file.bytes)}</option>
        {/each}
      </select>
    </label>
    <button type="button" class="btn" disabled={busy} onclick={() => void refresh()}>
      Refresh
    </button>
    <button type="button" class="btn" disabled={!text} onclick={() => void copy()}>Copy</button>
  </div>
  <p class="note">
    Last 500 lines. Keys are redacted; file contents and prompts are never logged.
  </p>
</div>

<div class="group">
  <h3>Filter</h3>
  <div class="row">
    <label class="field">
      <span>Search</span>
      <input bind:value={query} placeholder="text" spellcheck="false" />
    </label>
    <label class="field">
      <span>Severity</span>
      <select bind:value={severity}>
        <option value="all">All</option>
        <option value="warn">Warnings and errors</option>
        <option value="error">Errors only</option>
      </select>
    </label>
  </div>
</div>

{#if files.length === 0}
  <p class="note">No log files yet: the app writes one when it starts.</p>
{:else}
  <pre class="log">{filtered || 'No line matches the filter.'}</pre>
{/if}

<style>
  .group + .group {
    margin-top: var(--sp-4);
  }
  h3 {
    margin: 0 0 var(--sp-2);
    color: var(--accent-fg);
    font-size: var(--fs-xs);
    font-weight: 500;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--sp-2);
  }
  .field {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--sp-05);
    min-width: 10rem;
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  input,
  select {
    box-sizing: border-box;
    height: 32px;
    padding: 0 var(--sp-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--r-md);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
  }
  input:focus-visible,
  select:focus-visible {
    outline: var(--focus-ring);
    outline-offset: 1px;
  }
  .btn {
    height: 32px;
    padding: 0 var(--sp-3);
    border: 1px solid var(--border-strong);
    border-radius: var(--r-md);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
    cursor: pointer;
  }
  .btn:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .btn:disabled {
    opacity: 0.5;
  }
  .note {
    margin: var(--sp-2) 0 0;
    color: var(--muted);
    font-size: var(--fs-sm);
  }
  .log {
    max-height: 18rem;
    margin: var(--sp-3) 0 0;
    overflow: auto;
    padding: var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-0);
    color: var(--text);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-xs);
    line-height: 1.5;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
