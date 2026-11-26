<script lang="ts">
  import { onMount } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { pushToast } from '../stores/toasts.svelte'
  import Select from './Select.svelte'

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

  const SEVERITIES: { value: string; label: string }[] = [
    { value: 'all', label: 'All' },
    { value: 'warn', label: 'Warnings and errors' },
    { value: 'error', label: 'Errors only' },
  ]

  const fileOptions = $derived(
    files.map((file) => ({ value: file.name, label: `${file.name} · ${format(file.bytes)}` })),
  )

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

<section class="section">
  <h3>Log files</h3>
  <div class="field">
    <span id="log-file-label">File</span>
    <Select
      ariaLabelledby="log-file-label"
      bind:value={selected}
      options={fileOptions}
      onchange={() => void load()}
    />
  </div>
  <div class="row">
    <button type="button" class="btn" disabled={busy} onclick={() => void refresh()}>
      Refresh
    </button>
    <button type="button" class="btn" disabled={!text} onclick={() => void copy()}>Copy</button>
  </div>
  <p class="note">
    Last 500 lines. Keys are redacted; file contents and prompts are never logged.
  </p>
</section>

<section class="section">
  <h3>Filter</h3>
  <label class="field">
    <span>Search</span>
    <input bind:value={query} placeholder="text" spellcheck="false" />
  </label>
  <div class="field">
    <span id="log-severity-label">Severity</span>
    <Select
      ariaLabelledby="log-severity-label"
      bind:value={severity}
      options={SEVERITIES}
    />
  </div>
</section>

{#if files.length === 0}
  <p class="note">No log files yet: the app writes one when it starts.</p>
{:else}
  <pre class="log">{filtered || 'No line matches the filter.'}</pre>
{/if}

<style>
  .section {
    display: flex;
    flex-direction: column;
    gap: var(--sp-3);
    width: 100%;
  }
  .section > h3 {
    margin: 0;
    color: var(--accent-fg);
    font-size: var(--fs-sm);
    font-weight: 500;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .section + .section {
    padding-top: var(--sp-3);
    border-top: 1px solid var(--divider);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--sp-2);
  }
  .field {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--sp-4);
    min-height: 32px;
    --select-max: 340px;
  }
  .field > span:first-child {
    color: var(--muted);
  }
  .field > :last-child {
    justify-self: end;
  }
  input {
    box-sizing: border-box;
    width: min(340px, 100%);
    height: 32px;
    padding: 0 var(--sp-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--r-md);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
  }
  input:focus-visible {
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
    flex: 1;
    min-height: 8rem;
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
