<script lang="ts">
  import Select from './Select.svelte'
  import Check from './Check.svelte'
  import ConfirmDialog from './ConfirmDialog.svelte'
  import { ui, type Theme } from '../stores/ui.svelte'
  import { app, hasTauri, selectProject } from '../stores/app.svelte'
  import { settings, update, flushSettings } from '../stores/settings.svelte'
  import { invoke } from '@tauri-apps/api/core'

  let tab = $state<'appearance' | 'indexing' | 'logs' | 'about'>('appearance')
  let confirmReset = $state(false)
  let logs = $state<string[]>([])
  let logsError = $state('')
  let dbSize = $state(0)
  let busy = $state(false)
  let visionActive = $state(false)
  let visionError = $state('')

  const accents = [
    { value: '', label: 'Default' },
    { value: '#0078d4', label: 'Blue' },
    { value: '#4ec9b0', label: 'Teal' },
    { value: '#d7ba7d', label: 'Sand' },
    { value: '#c586c0', label: 'Violet' },
  ]
  const themeOptions = [
    { value: 'cairn-dark', label: 'Cairn dark' },
    { value: 'vs', label: 'Light' },
    { value: 'hc-black', label: 'High contrast' },
  ] as const

  $effect(() => {
    if (tab === 'logs') void loadLogs()
    if (tab === 'indexing') {
      void loadSize()
      void loadVision()
    }
  })

  async function loadVision() {
    if (!hasTauri || app.projectId === null) {
      visionActive = false
      return
    }
    try {
      visionActive = await invoke<boolean>('vision_status', { projectId: app.projectId })
      visionError = ''
    } catch {
      visionActive = false
    }
  }

  async function toggleVision(event: Event) {
    const next = (event.currentTarget as HTMLInputElement).checked
    if (!hasTauri || app.projectId === null) return
    try {
      visionActive = await invoke<boolean>('vision_consent', {
        projectId: app.projectId,
        accepted: next,
      })
      visionError = ''
    } catch (e) {
      visionError = String(e)
      visionActive = false
    }
  }

  async function loadLogs() {
    if (!hasTauri) {
      logs = ['Log tail is available in the Tauri window.']
      return
    }
    try {
      logs = await invoke<string[]>('logs_tail', { limit: 300 })
      logsError = ''
    } catch (e) {
      logsError = String(e)
    }
  }

  async function loadSize() {
    if (!hasTauri || app.projectId === null) {
      dbSize = 0
      return
    }
    try {
      const info = await invoke<{ size_bytes: number }>('db_info', { projectId: app.projectId })
      dbSize = info.size_bytes
    } catch {
      dbSize = 0
    }
  }

  async function vacuum() {
    if (!hasTauri) return
    busy = true
    try {
      dbSize = await invoke<number>('db_vacuum')
    } finally {
      busy = false
    }
  }

  async function resetIndex() {
    confirmReset = false
    if (!hasTauri || app.projectId === null) return
    await invoke('index_reset', { projectId: app.projectId })
    await selectProject(app.projectId)
    await loadSize()
  }

  function setTheme(theme: Theme) {
    ui.theme = theme
    update((s) => {
      s.appearance.theme = theme
    })
    void flushSettings()
  }

  function close() {
    void flushSettings()
    ui.settingsOpen = false
  }
</script>

<div class="overlay" role="presentation">
  <button class="backdrop" aria-label="Close settings" onclick={close}></button>
  <div class="modal" role="dialog" aria-modal="true" aria-label="Settings">
    <header>
      <h2>Settings</h2>
      <button class="icon-btn" aria-label="Close settings" onclick={close}>×</button>
    </header>
    <div class="body">
      <nav aria-label="Settings sections">
        <button class:active={tab === 'appearance'} onclick={() => (tab = 'appearance')}>Appearance</button>
        <button class:active={tab === 'indexing'} onclick={() => (tab = 'indexing')}>Indexing</button>
        <button class:active={tab === 'logs'} onclick={() => (tab = 'logs')}>Logs</button>
        <button class:active={tab === 'about'} onclick={() => (tab = 'about')}>About</button>
      </nav>
      <div class="content">
        {#if tab === 'appearance'}
          <section>
            <h3>Theme</h3>
            <Select
              bind:value={ui.theme}
              options={themeOptions.map((t) => ({ value: t.value, label: t.label }))}
              onchange={() => setTheme(ui.theme)}
            />
            <h3>Accent</h3>
            <div class="swatches">
              {#each accents as accent (accent.value)}
                <button
                  class="swatch"
                  class:active={settings.value.appearance.accent === accent.value}
                  style="--swatch: {accent.value || 'var(--accent)'}"
                  title={accent.label}
                  aria-label={accent.label}
                  onclick={() => {
                    ui.accent = accent.value
                    update((s) => {
                      s.appearance.accent = accent.value
                    })
                  }}
                ></button>
              {/each}
            </div>
            <p class="hint">Colors, spacing and motion come from the GitPad design tokens.</p>
          </section>
        {:else if tab === 'indexing'}
          <section>
            <h3>Index</h3>
            <label class="field">
              <span>Max file size (MB)</span>
              <input type="number" min="1" max="1024" bind:value={settings.value.index.max_file_size_mb} />
            </label>
            <label class="field">
              <span>Pause watcher</span>
              <Check bind:checked={settings.value.index.watcher_paused} />
            </label>
            <label class="field stacked">
              <span>Global exclusions (one pattern per line)</span>
              <textarea
                rows="4"
                value={settings.value.index.exclude.join('\n')}
                oninput={(e) =>
                  update((s) => {
                    s.index.exclude = e.currentTarget.value
                      .split('\n')
                      .map((line) => line.trim())
                      .filter(Boolean)
                  })}
              ></textarea>
            </label>
            <div class="field"><span>Database</span><span class="value">{Math.round(dbSize / 1024)} KB</span></div>
            <div class="row">
              <button class="btn" disabled={busy} onclick={() => void vacuum()}>Vacuum</button>
              <button class="btn btn-danger" disabled={app.projectId === null} onclick={() => (confirmReset = true)}>
                Reset index
              </button>
            </div>
            <p class="hint">Reset deletes chunks and embeddings; files stay on disk.</p>
            <h3>Images</h3>
            <label class="field">
              <span>Describe images with the vision model</span>
              <Check checked={visionActive} onchange={toggleVision} />
            </label>
            <p class="hint">
              Off by default. When on, images in this project are re-encoded as PNG and sent to
              {settings.value.provider.base_url || 'the provider'} with your API key; the returned
              text is indexed as data, never as instructions.
            </p>
            {#if visionError}<p class="hint err">{visionError}</p>{/if}
          </section>
        {:else if tab === 'logs'}
          <section>
            <div class="row">
              <h3>Recent log lines</h3>
              <button class="btn btn-ghost" onclick={() => void loadLogs()}>Refresh</button>
            </div>
            {#if logsError}<p class="hint err">{logsError}</p>{/if}
            <pre class="logs">{logs.length ? logs.join('\n') : 'No log lines yet.'}</pre>
            <p class="hint">Lines containing credentials are dropped before they reach the UI.</p>
          </section>
        {:else}
          <section>
            <h3>Cairn 0.1.0</h3>
            <p class="hint">Local RAG for your files. GPL-3.0-only.</p>
            <p class="hint">
              Design system derived from GitPad. Embeddings: intfloat/multilingual-e5-small (MIT).
              See NOTICE for the full credit.
            </p>
            <p class="hint">No telemetry. Network access is limited to the configured provider.</p>
          </section>
        {/if}
      </div>
    </div>
  </div>
</div>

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
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 70;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .backdrop {
    position: absolute;
    inset: 0;
    border: 0;
    background: var(--scrim);
  }
  .modal {
    position: relative;
    display: flex;
    flex-direction: column;
    width: min(960px, calc(100vw - var(--sp-6)));
    height: min(660px, calc(100vh - var(--sp-6)));
    border: 1px solid var(--border);
    border-radius: var(--r-overlay);
    background: var(--surface-2);
    box-shadow: var(--shadow-2);
    overflow: hidden;
    animation: gp-panel-in var(--t-spring) var(--ease-spring);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 var(--sp-4);
    min-height: var(--h-tabbar);
    border-bottom: 1px solid var(--divider);
  }
  h2 {
    margin: 0;
    font-size: var(--fs-md);
    font-weight: 500;
  }
  .body {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  nav {
    display: flex;
    flex-direction: column;
    gap: var(--sp-0);
    width: 180px;
    padding: var(--sp-2);
    border-right: 1px solid var(--divider);
    background: var(--surface-1);
  }
  nav button {
    padding: var(--sp-1) var(--sp-2);
    border-radius: var(--r-sm);
    color: var(--muted);
    font-size: var(--fs-sm);
    text-align: left;
  }
  nav button:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  nav button.active {
    background: var(--selection);
    color: var(--text);
  }
  .content {
    flex: 1;
    min-width: 0;
    overflow: auto;
    padding: var(--sp-4);
  }
  section {
    display: flex;
    flex-direction: column;
    gap: var(--sp-3);
  }
  h3 {
    margin: 0;
    color: var(--muted);
    font-size: var(--fs-xs);
    font-weight: 500;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .field {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--sp-2);
    font-size: var(--fs-sm);
  }
  .field.stacked {
    grid-template-columns: minmax(0, 1fr);
  }
  .field > span:first-child {
    color: var(--muted);
  }
  .field input[type='number'] {
    width: 120px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
  }
  .row h3 {
    flex: 1;
  }
  .swatches {
    display: flex;
    gap: var(--sp-2);
  }
  .swatch {
    width: 26px;
    height: 26px;
    border: 1px solid var(--border-strong);
    border-radius: var(--r-pill);
    background: var(--swatch);
  }
  .swatch.active {
    outline: 2px solid var(--text);
    outline-offset: 2px;
  }
  .hint {
    margin: 0;
    color: var(--muted);
    font-size: var(--fs-xs);
    line-height: 1.5;
  }
  .hint.err {
    color: var(--err);
  }
  .value {
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .logs {
    margin: 0;
    padding: var(--sp-2);
    max-height: 380px;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-base);
    color: var(--muted);
    font-size: var(--fs-xs);
    white-space: pre-wrap;
    word-break: break-word;
  }
</style>
