<script lang="ts">
  import Check from './Check.svelte'
  import Select from './Select.svelte'
  import ConfirmDialog from './ConfirmDialog.svelte'
  import { ui } from '../stores/ui.svelte'
  import { app, hasTauri, selectProject, startIndex, cancelIndex } from '../stores/app.svelte'
  import {
    settings,
    secret,
    preview,
    update,
    flushSettings,
    saveKey,
  } from '../stores/settings.svelte'
  import { tip } from '../utils/tooltip'
  import { invoke } from '@tauri-apps/api/core'

  let open = $state({
    provider: true,
    generation: true,
    retrieval: false,
    index: true,
    advanced: false,
  })
  let keyInput = $state('')
  let testing = $state(false)
  type TestResult = { ok: boolean; latency_ms: number; models: string[]; error: string | null }
  let test = $state<TestResult | null>(null)
  let dbInfo = $state<{ size_bytes: number; chunks: number } | null>(null)
  let confirmReset = $state(false)
  let excludeText = $state('')

  const presets = [
    { value: 'ollama', label: 'Ollama', url: 'http://localhost:11434/v1' },
    { value: 'lmstudio', label: 'LM Studio', url: 'http://localhost:1234/v1' },
    { value: 'llamacpp', label: 'llama.cpp', url: 'http://localhost:8080/v1' },
    { value: 'unsloth', label: 'Unsloth / vLLM', url: 'http://localhost:8000/v1' },
    { value: 'openai', label: 'OpenAI', url: 'https://api.openai.com/v1' },
    { value: 'custom', label: 'Custom', url: '' },
  ]
  const profileOptions = [
    { value: 'compact', label: 'Compact' },
    { value: 'standard', label: 'Standard' },
    { value: 'roomy', label: 'Roomy' },
    { value: 'custom', label: 'Custom' },
  ] as const

  const modelOptions = $derived((test?.models ?? []).map((m) => ({ value: m, label: m })))
  const meter = $derived(app.budget)
  const used = $derived(meter?.used ?? 0)
  const budget = $derived(meter?.budget ?? preview.data?.budget_tokens ?? 0)
  const pct = $derived(budget > 0 ? Math.min(100, Math.round((used / budget) * 100)) : 0)

  $effect(() => {
    excludeText = settings.value.index.exclude.join('\n')
  })

  $effect(() => {
    if (!hasTauri || app.projectId === null) {
      dbInfo = null
      return
    }
    const id = app.projectId
    void invoke<{ size_bytes: number; chunks: number }>('db_info', { projectId: id })
      .then((info) => (dbInfo = info))
      .catch(() => (dbInfo = null))
  })

  function toggle(section: keyof typeof open) {
    open[section] = !open[section]
  }

  function choosePreset(value: string) {
    const preset = presets.find((p) => p.value === value)
    update((s) => {
      s.provider.preset = value
      if (preset?.url) s.provider.base_url = preset.url
    })
  }

  function setExcludes(value: string) {
    excludeText = value
    update((s) => {
      s.index.exclude = value
        .split('\n')
        .map((line) => line.trim())
        .filter(Boolean)
    })
  }

  async function runTest() {
    if (!hasTauri) return
    await flushSettings()
    testing = true
    try {
      test = await invoke<TestResult>('provider_test')
    } catch (e) {
      test = { ok: false, latency_ms: 0, models: [], error: String(e) }
    } finally {
      testing = false
    }
  }

  async function applyKey() {
    await saveKey(keyInput || null)
    keyInput = ''
  }

  async function resetIndex() {
    confirmReset = false
    if (!hasTauri || app.projectId === null) return
    await invoke('index_reset', { projectId: app.projectId })
    await selectProject(app.projectId)
  }

  function kb(bytes: number) {
    return `${Math.round(bytes / 1024)} KB`
  }
</script>

<aside
  class="panel"
  aria-label="RAG settings"
  oninput={() => update(() => {})}
  onchange={() => update(() => {})}
>
  <div class="head">
    <span>RAG settings</span>
    {#if settings.saving}<span class="saving">saving…</span>{/if}
    <button
      class="icon-btn"
      use:tip={'Collapse panel'}
      aria-label="Collapse panel"
      onclick={() => (ui.rightOpen = false)}
    >›</button>
  </div>
  <div class="scroll">
    <section class="section">
      <button class="section-head" onclick={() => toggle('provider')}>
        <span class="chevron">{open.provider ? '⌄' : '›'}</span> Provider
      </button>
      {#if open.provider}
        <label class="field stacked">
          <span>Preset</span>
          <Select
            bind:value={settings.value.provider.preset}
            options={presets.map((p) => ({ value: p.value, label: p.label }))}
            onchange={() => choosePreset(settings.value.provider.preset)}
          />
        </label>
        <label class="field stacked">
          <span>Base URL</span>
          <input
            type="text"
            bind:value={settings.value.provider.base_url}
            onblur={() => void flushSettings()}
          />
        </label>
        <div class="field stacked">
          <span>API key</span>
          <div class="row">
            <input
              type="password"
              placeholder={secret.set ? `set (${secret.backend})` : 'not set'}
              bind:value={keyInput}
              aria-label="API key"
            />
            <button class="btn" onclick={() => void applyKey()}>Save</button>
            <button class="btn btn-ghost" onclick={() => void saveKey(null)}>Clear</button>
          </div>
          <p class="hint">
            {secret.backend === 'keyring'
              ? 'Stored in the OS keyring.'
              : secret.backend === 'env'
                ? 'Read from CAIRN_API_KEY.'
                : secret.backend === 'session'
                  ? 'Session only: the keyring is unavailable.'
                  : 'Never leaves this machine except to the provider.'}
          </p>
        </div>
        <label class="field stacked">
          <span>Model</span>
          <input type="text" list="cairn-models" bind:value={settings.value.provider.model} />
          <datalist id="cairn-models">
            {#each modelOptions as option (option.value)}
              <option value={option.value}></option>
            {/each}
          </datalist>
        </label>
        <label class="field stacked">
          <span>Vision model (optional)</span>
          <input type="text" bind:value={settings.value.provider.vision_model} />
        </label>
        <div class="field">
          <span>Connection</span>
          <button class="btn" disabled={testing} onclick={() => void runTest()}>
            {testing ? 'Testing…' : 'Test'}
          </button>
        </div>
        {#if test}
          <p class="hint" class:err={!test.ok}>
            {test.ok
              ? `OK in ${test.latency_ms} ms · ${test.models.length} models`
              : (test.error ?? 'failed')}
          </p>
        {/if}
      {/if}
    </section>

    <section class="section">
      <button class="section-head" onclick={() => toggle('generation')}>
        <span class="chevron">{open.generation ? '⌄' : '›'}</span> Generation
      </button>
      {#if open.generation}
        <label class="field stacked">
          <span>Context profile</span>
          <Select
            bind:value={settings.value.generation.profile}
            options={profileOptions.map((p) => ({ value: p.value, label: p.label }))}
            onchange={() => void flushSettings()}
          />
        </label>
        {#if settings.value.generation.profile !== 'custom'}
          <p class="hint">
            {settings.value.generation.profile === 'compact'
              ? '2k context · 3 chunks · 320 out · 1 turn'
              : settings.value.generation.profile === 'standard'
                ? '4k context · 6 chunks · 512 out · 4 turns'
                : '8k context · 10 chunks · 768 out · 6 turns'}
          </p>
        {:else}
          <label class="field">
            <span>Context tokens</span>
            <input type="number" min="1024" max="131072" bind:value={settings.value.generation.context_tokens} />
          </label>
          <label class="field">
            <span>Max tokens</span>
            <input type="number" min="64" max="8192" bind:value={settings.value.generation.max_tokens} />
          </label>
        {/if}
        <label class="field">
          <span>Temperature</span>
          <input
            type="range"
            min="0"
            max="2"
            step="0.05"
            bind:value={settings.value.generation.temperature}
          />
        </label>
        <details class="more">
          <summary>System prompt</summary>
          <textarea
            rows="4"
            placeholder="Leave empty for the built-in prompt"
            bind:value={settings.value.generation.system_prompt}
          ></textarea>
        </details>
      {/if}
    </section>

    <section class="section">
      <button class="section-head" onclick={() => toggle('retrieval')}>
        <span class="chevron">{open.retrieval ? '⌄' : '›'}</span> Retrieval
      </button>
      {#if open.retrieval}
        <label class="field">
          <span>Top-k</span>
          <input type="range" min="3" max="12" bind:value={settings.value.retrieval.top_k} />
        </label>
        <label class="field">
          <span>Expand linked notes</span>
          <Check bind:checked={settings.value.retrieval.expand_neighbors} />
        </label>
        <label class="field stacked">
          <span>Fusion</span>
          <Select
            bind:value={settings.value.retrieval.mode}
            options={[
              { value: 'hybrid', label: 'Hybrid' },
              { value: 'fts', label: 'FTS only' },
              { value: 'vector', label: 'Vector only' },
            ]}
            onchange={() => void flushSettings()}
          />
        </label>
        <div class="meter" aria-label="Context meter">
          <div class="bar"><span style="width: {pct}%"></span></div>
          <p class="hint">
            {used} / {budget} prompt tokens{meter ? ` · ${meter.chunks} chunks` : ''}{meter && meter.dropped > 0
              ? ` · ${meter.dropped} dropped`
              : ''}
          </p>
        </div>
        {#if preview.data}
          <details class="more">
            <summary>Prompt preview ({preview.data.budget_tokens} source tokens)</summary>
            <pre>{preview.data.template}</pre>
            <p class="hint">
              system {preview.data.system_tokens} · context {preview.data.context_tokens} · out {preview.data.max_out}
            </p>
          </details>
        {/if}
      {/if}
    </section>

    <section class="section">
      <button class="section-head" onclick={() => toggle('index')}>
        <span class="chevron">{open.index ? '⌄' : '›'}</span> Index
      </button>
      {#if open.index}
        <div class="field">
          <span>Status</span>
          <span class="badge">
            {app.indexing ? 'indexing' : app.stats?.cancelled ? 'cancelled' : 'idle'}
          </span>
        </div>
        <div class="field"><span>Chunks</span><span class="value">{app.stats?.chunks ?? 0}</span></div>
        <div class="field">
          <span>Files</span>
          <span class="value">
            {app.stats?.indexed ?? 0} indexed · {app.stats?.no_text ?? 0} no text · {app.stats?.errors ?? 0} errors
          </span>
        </div>
        <label class="field">
          <span>Pause watcher</span>
          <Check bind:checked={settings.value.index.watcher_paused} />
        </label>
        <label class="field">
          <span>Max file size (MB)</span>
          <input type="number" min="1" max="1024" bind:value={settings.value.index.max_file_size_mb} />
        </label>
        <label class="field stacked">
          <span>Exclusions (one pattern per line)</span>
          <textarea rows="3" value={excludeText} oninput={(e) => setExcludes(e.currentTarget.value)}></textarea>
        </label>
        <div class="field"><span>Embeddings</span><span class="value">e5-small · 384d</span></div>
        <div class="field"><span>DB</span><span class="value">{dbInfo ? `${kb(dbInfo.size_bytes)} · ${dbInfo.chunks} chunks` : '—'}</span></div>
        <div class="field">
          <span>Reindex all</span>
          {#if app.indexing}
            <button class="btn" onclick={() => void cancelIndex()}>Cancel</button>
          {:else}
            <button class="btn" disabled={app.projectId === null} onclick={() => void startIndex()}>
              Reindex all
            </button>
          {/if}
        </div>
      {/if}
    </section>

    <section class="section">
      <button class="section-head" onclick={() => toggle('advanced')}>
        <span class="chevron">{open.advanced ? '⌄' : '›'}</span> Advanced
      </button>
      {#if open.advanced}
        <label class="field">
          <span>Chunk size</span>
          <input type="number" min="64" max="320" bind:value={settings.value.advanced.chunk_size} />
        </label>
        <label class="field">
          <span>Overlap</span>
          <input type="number" min="8" max="200" bind:value={settings.value.advanced.chunk_overlap} />
        </label>
        <p class="hint">Chunk size and overlap apply to the next index run.</p>
        <label class="field">
          <span>Request timeout (s)</span>
          <input type="number" min="10" max="900" bind:value={settings.value.advanced.timeout_secs} />
        </label>
        <label class="field">
          <span>Merge system into first message</span>
          <Check bind:checked={settings.value.advanced.merge_system} />
        </label>
        <div class="field">
          <span>Reset index</span>
          <button class="btn btn-danger" disabled={app.projectId === null} onclick={() => (confirmReset = true)}>
            Reset
          </button>
        </div>
      {/if}
    </section>
  </div>
</aside>

{#if confirmReset}
  <ConfirmDialog
    title="Reset index?"
    body="Every chunk and embedding for this project is deleted. Files stay on disk; run Reindex all to rebuild."
    confirm="Reset"
    danger
    onconfirm={resetIndex}
    oncancel={() => (confirmReset = false)}
  />
{/if}

<style>
  .panel {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--surface-1);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    box-sizing: border-box;
    min-height: var(--h-tabbar);
    padding: 0 var(--sp-25);
    border-bottom: 1px solid var(--divider);
    color: var(--muted);
    font-size: var(--fs-xs);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .saving {
    margin-left: auto;
    margin-right: var(--sp-2);
    color: var(--muted);
    text-transform: none;
    letter-spacing: 0;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: var(--sp-2);
    background: var(--surface-0);
  }
  .section {
    display: flex;
    flex-direction: column;
    gap: var(--sp-2);
    margin-bottom: var(--sp-2);
    padding: var(--sp-3);
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    background: var(--surface-1);
  }
  .section-head {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    padding: 0;
    color: var(--accent-fg);
    font-size: var(--fs-xs);
    font-weight: 500;
    letter-spacing: 0.08em;
    text-align: left;
    text-transform: uppercase;
  }
  .chevron {
    width: 10px;
  }
  .field {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--sp-2);
    min-height: 32px;
    font-size: var(--fs-sm);
  }
  .field.stacked {
    grid-template-columns: minmax(0, 1fr);
  }
  .field > :last-child {
    justify-self: end;
  }
  .field.stacked > :last-child {
    justify-self: stretch;
  }
  .field > span:first-child {
    color: var(--muted);
  }
  .field input[type='text'],
  .field input[type='password'],
  .field input[type='number'] {
    width: 150px;
  }
  .field.stacked input {
    width: 100%;
  }
  .field input[type='range'] {
    width: 120px;
    accent-color: var(--accent);
  }
  .row {
    display: flex;
    gap: var(--sp-1);
  }
  .row input {
    flex: 1;
    min-width: 0;
  }
  .hint {
    margin: 0;
    color: var(--muted);
    font-size: var(--fs-xs);
    line-height: 1.4;
  }
  .hint.err {
    color: var(--err);
  }
  .more summary {
    cursor: pointer;
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .more textarea,
  .more pre {
    margin-top: var(--sp-1);
    width: 100%;
    box-sizing: border-box;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .meter {
    display: flex;
    flex-direction: column;
    gap: var(--sp-05);
  }
  .bar {
    height: 4px;
    border-radius: var(--r-pill);
    background: var(--surface-3);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
    transition: width var(--t-base) var(--ease-out);
  }
  .badge,
  .value {
    color: var(--muted);
    font-size: var(--fs-xs);
  }
</style>
