<script lang="ts">
  import { projects, startIndex, stopIndex } from '../stores/projects.svelte'
  import { indexState } from '../stores/index.svelte'
  import { saveSettingsSoon, settings } from '../stores/settings.svelte'
  import { confirmDialog } from '../stores/confirm.svelte'
  import Check from './Check.svelte'

  const indexing = $derived(settings.value.indexing)
  const busy = $derived(indexState.status === 'indexing')

  let excludes = $state('')
  let loaded = false

  $effect(() => {
    if (loaded) return
    excludes = settings.value.indexing.excludes.join('\n')
    loaded = true
  })

  function commitExcludes() {
    settings.value.indexing.excludes = excludes
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean)
    saveSettingsSoon()
  }

  function changed() {
    saveSettingsSoon()
  }

  async function reindexAll() {
    const ok = await confirmDialog({
      title: 'Reindex every project?',
      message: `All ${projects.items.length} projects are scanned again. Unchanged files are skipped.`,
      kind: 'info',
      confirmLabel: 'Reindex',
    })
    if (!ok) return
    for (const project of projects.items) await startIndex(project.id)
  }

  const mb = (bytes: number) => Math.round(bytes / (1024 * 1024))
</script>

<section class="section">
  <h3>Watcher</h3>
  <label class="check">
    <Check bind:checked={settings.value.indexing.watch} onchange={changed} />
    <span>Watch for changes</span>
  </label>
  <div class="row">
    <label class="field">
      <span>Debounce (ms)</span>
      <input
        type="number"
        min="100"
        max="5000"
        step="50"
        value={indexing.debounceMs}
        onchange={(e) => {
          settings.value.indexing.debounceMs = Number(e.currentTarget.value) || 500
          changed()
        }}
      />
    </label>
  </div>
</section>

<section class="section">
  <h3>Chunks</h3>
  <div class="row">
    <label class="field">
      <span>Tokens per chunk</span>
      <input
        type="number"
        min="64"
        max="480"
        value={indexing.chunkTokens}
        onchange={(e) => {
          const chunkTokens = Math.min(480, Number(e.currentTarget.value) || 256)
          settings.value.indexing.chunkTokens = chunkTokens
          settings.value.indexing.overlapTokens = Math.min(
            settings.value.indexing.overlapTokens,
            chunkTokens - 1,
          )
          changed()
        }}
      />
    </label>
    <label class="field">
      <span>Overlap</span>
      <input
        type="number"
        min="0"
        max="200"
        value={indexing.overlapTokens}
        onchange={(e) => {
          settings.value.indexing.overlapTokens = Math.min(
            settings.value.indexing.chunkTokens - 1,
            Number(e.currentTarget.value) || 0,
          )
          changed()
        }}
      />
    </label>
  </div>
  <p class="note">A chunk never exceeds 480 raw e5 tokens. Reindex to apply a change.</p>
</section>

<section class="section">
  <h3>Limits</h3>
  <div class="row">
    <label class="field">
      <span>Max text size (MB)</span>
      <input
        type="number"
        min="1"
        max="50"
        value={mb(indexing.maxTextBytes)}
        onchange={(e) => {
          settings.value.indexing.maxTextBytes = (Number(e.currentTarget.value) || 2) * 1024 * 1024
          changed()
        }}
      />
    </label>
    <label class="field">
      <span>Max PDF size (MB)</span>
      <input
        type="number"
        min="1"
        max="500"
        value={mb(indexing.maxPdfBytes)}
        onchange={(e) => {
          settings.value.indexing.maxPdfBytes = (Number(e.currentTarget.value) || 100) * 1024 * 1024
          changed()
        }}
      />
    </label>
  </div>
</section>

<section class="section">
  <h3>Exclusions</h3>
  <label class="field">
    <span>One path fragment per line</span>
    <textarea
      bind:value={excludes}
      rows="3"
      spellcheck="false"
      onblur={commitExcludes}
      placeholder="vendor/&#10;*.min.js"
    ></textarea>
  </label>
  <p class="note">.git, node_modules, target and dist are always skipped.</p>
</section>

<section class="section">
  <h3>Reindex</h3>
  <div class="row">
    <button type="button" class="btn" disabled={busy} onclick={() => void reindexAll()}>
      Reindex all projects
    </button>
    {#if busy}
      <button type="button" class="btn" onclick={() => void stopIndex()}>Stop</button>
      <span class="note">
        {indexState.done}/{indexState.total} · {indexState.file}
      </span>
    {/if}
  </div>
</section>

<style>
  .section {
    display: flex;
    flex-direction: column;
    gap: var(--sp-3);
    width: 100%;
  }
  .section + .section {
    padding-top: var(--sp-3);
    border-top: 1px solid var(--divider);
  }
  h3 {
    margin: 0;
    color: var(--accent-fg);
    font-size: var(--fs-sm);
    font-weight: 500;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--sp-2);
    margin-top: var(--sp-1);
  }
  .check {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    margin-top: var(--sp-2);
    color: var(--text);
    font-size: var(--fs-sm);
    cursor: pointer;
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
  textarea {
    box-sizing: border-box;
    padding: var(--sp-1) var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
  }
  input {
    height: 32px;
  }
  textarea {
    resize: vertical;
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-sm);
  }
  input:focus-visible,
  textarea:focus-visible {
    outline: var(--focus-ring);
    outline-offset: 1px;
  }
  .btn {
    height: 32px;
    padding: 0 var(--sp-3);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    cursor: pointer;
  }
  .btn:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .note {
    max-width: 60ch;
    margin: var(--sp-2) 0 0;
    color: var(--muted);
    font-size: var(--fs-sm);
    line-height: 1.5;
    overflow-wrap: anywhere;
  }
</style>
