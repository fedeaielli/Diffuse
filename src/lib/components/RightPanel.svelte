<script lang="ts">
  import Check from './Check.svelte'
  import Select from './Select.svelte'
  import type { SelectOption } from './Select.svelte'
  import { ui } from '../stores/ui.svelte'
  import { app, startIndex, cancelIndex } from '../stores/app.svelte'
  import { tip } from '../utils/tooltip'

  let provider = $state('ollama')
  let indexImages = $state(false)
  let watch = $state(true)
  let expandLinks = $state(true)
  let topK = $state(6)
  let open = $state({ provider: true, generation: true, retrieval: false, index: true })

  const providers: SelectOption<string>[] = [
    { value: 'ollama', label: 'Ollama' },
    { value: 'lmstudio', label: 'LM Studio' },
    { value: 'llamacpp', label: 'llama.cpp' },
    { value: 'unsloth', label: 'Unsloth / vLLM' },
    { value: 'openai', label: 'OpenAI' },
    { value: 'custom', label: 'Custom' },
  ]

  function toggle(section: keyof typeof open) {
    open[section] = !open[section]
  }
</script>

<aside class="panel" aria-label="RAG settings">
  <div class="head">
    <span>RAG settings</span>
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
          <span>Endpoint</span>
          <Select bind:value={provider} options={providers} />
        </label>
        <label class="field">
          <span>Base URL</span>
          <input type="text" value="http://localhost:11434/v1" />
        </label>
        <label class="field">
          <span>API key</span>
          <input type="password" placeholder="optional for local servers" />
        </label>
        <label class="field">
          <span>Model</span>
          <input type="text" value="qwen3:4b" />
        </label>
        <div class="field"><span>Connection</span><button class="btn">Test</button></div>
      {/if}
    </section>

    <section class="section">
      <button class="section-head" onclick={() => toggle('generation')}>
        <span class="chevron">{open.generation ? '⌄' : '›'}</span> Generation
      </button>
      {#if open.generation}
        <div class="field stacked">
          <span>Context profile</span>
          <div class="segmented">
            <label class="segment active"><input type="radio" name="profile" />Compact</label>
            <label class="segment"><input type="radio" name="profile" />Standard</label>
            <label class="segment"><input type="radio" name="profile" />Roomy</label>
          </div>
        </div>
        <label class="field"><span>Max tokens</span><input type="number" value="512" /></label>
        <label class="field"><span>Temperature</span><input type="range" min="0" max="1" step="0.1" value="0.2" /></label>
      {/if}
    </section>

    <section class="section">
      <button class="section-head" onclick={() => toggle('retrieval')}>
        <span class="chevron">{open.retrieval ? '⌄' : '›'}</span> Retrieval
      </button>
      {#if open.retrieval}
        <label class="field"><span>Chunks</span><input type="range" min="3" max="12" bind:value={topK} /></label>
        <label class="field"><span>Expand linked notes</span><Check bind:checked={expandLinks} /></label>
      {/if}
    </section>

    <section class="section">
      <button class="section-head" onclick={() => toggle('index')}>
        <span class="chevron">{open.index ? '⌄' : '›'}</span> Index
      </button>
      {#if open.index}
        <div class="field"><span>Status</span><span class="badge">{app.indexing ? 'indexing' : app.stats?.cancelled ? 'cancelled' : 'idle'}</span></div>
        <div class="field"><span>Chunks</span><span class="value">{app.stats?.chunks ?? 0}</span></div>
        <div class="field"><span>Files</span><span class="value">{app.stats?.indexed ?? 0} indexed · {app.stats?.no_text ?? 0} no text · {app.stats?.errors ?? 0} errors</span></div>
        <label class="field"><span>Watch for changes</span><Check bind:checked={watch} /></label>
        <label class="field"><span>Index images (vision)</span><Check bind:checked={indexImages} /></label>
        <div class="field"><span>Embeddings</span><span class="value">e5-small</span></div>
        <div class="field">
          <span>Rebuild</span>
          {#if app.indexing}
            <button class="btn" onclick={() => void cancelIndex()}>Cancel</button>
          {:else}
            <button class="btn" disabled={app.projectId === null} onclick={() => void startIndex()}>Index project</button>
          {/if}
        </div>
      {/if}
    </section>
  </div>
</aside>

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
    gap: var(--sp-3);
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
  .field input[type='range'] {
    width: 120px;
    accent-color: var(--accent);
  }
  .segmented {
    display: inline-flex;
    gap: var(--sp-0);
    padding: var(--sp-0);
    border: 1px solid var(--border);
    border-radius: var(--r-pill);
    background: var(--surface-1);
  }
  .segment {
    display: inline-flex;
    align-items: center;
    height: 26px;
    padding: 0 var(--sp-2);
    border-radius: var(--r-pill);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .segment.active {
    background: var(--text);
    color: var(--surface-0);
  }
  .segment input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }
  .badge,
  .value {
    color: var(--muted);
    font-size: var(--fs-xs);
  }
</style>
