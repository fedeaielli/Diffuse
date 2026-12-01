<script lang="ts">
  import { onMount } from 'svelte'
  import { Channel, invoke } from '@tauri-apps/api/core'
  import { open } from '@tauri-apps/plugin-dialog'
  import { PROVIDER_PRESETS } from '../utils/config'
  import { saveSettingsSoon, settings } from '../stores/settings.svelte'
  import { pushToast } from '../stores/toasts.svelte'
  import { indexState } from '../stores/index.svelte'
  import Check from './Check.svelte'
  import Select from './Select.svelte'

  interface ModelStatus {
    ready: boolean
    path: string
    bytes: number
    pinnedSha256: string
  }

  const provider = $derived(settings.value.provider)
  const PRESET_OPTIONS = PROVIDER_PRESETS.map((preset) => ({
    value: preset.id as string,
    label: preset.label,
  }))
  let key = $state('')
  let hasKey = $state(false)
  let models = $state<string[]>([])
  let latency = $state<number | null>(null)
  let busy = $state(false)
  let model = $state<ModelStatus | null>(null)
  let progress = $state<{ done: number; total: number | null } | null>(null)

  async function refresh() {
    try {
      hasKey = await invoke<boolean>('provider_key_status')
      model = await invoke<ModelStatus>('model_status')
      indexState.modelReady = model.ready
    } catch (error) {
      pushToast(`Could not read the backend state: ${String(error)}`, 'error', 'app')
    }
  }

  onMount(() => void refresh())

  function choosePreset(id: string) {
    const preset = PROVIDER_PRESETS.find((item) => item.id === id)
    if (!preset) return
    provider.preset = id
    provider.baseUrl = preset.baseUrl
    saveSettingsSoon()
  }

  function changed() {
    saveSettingsSoon()
  }

  async function saveKey() {
    if (!key.trim()) return
    busy = true
    try {
      const store = await invoke<string>('provider_key_set', { key })
      key = ''
      hasKey = true
      if (store === 'file') {
        pushToast(
          'Key stored in a protected file because the OS keyring is unavailable.',
          'warning',
          'app',
        )
      } else {
        pushToast('Key stored in the OS keyring.', 'info', 'app')
      }
    } catch (error) {
      pushToast(`Could not store the key: ${String(error)}`, 'error', 'app')
    } finally {
      busy = false
    }
  }

  async function clearKey() {
    try {
      await invoke('provider_key_clear')
      hasKey = false
      pushToast('Key removed from the keyring.', 'info', 'app')
    } catch (error) {
      pushToast(`Could not remove the key: ${String(error)}`, 'error', 'app')
    }
  }

  async function fetchModels() {
    busy = true
    try {
      const result = await invoke<{ models: string[]; ms: number }>('provider_models')
      models = result.models
      latency = result.ms
      if (models.length) {
        provider.model ||= models[0]
        saveSettingsSoon()
      } else {
        pushToast('The provider returned no models.', 'warning', 'app')
      }
    } catch (error) {
      pushToast(String(error), 'error', 'app')
    } finally {
      busy = false
    }
  }

  async function fetchModel(source: string | null) {
    busy = true
    progress = null
    const channel = new Channel<[number, number | null]>()
    channel.onmessage = ([done, total]) => {
      progress = { done, total }
    }
    try {
      model = await invoke<ModelStatus>('model_fetch', { source, progress: channel })
      indexState.modelReady = model.ready
      progress = null
      pushToast('Embedding model ready.', 'info', 'app')
    } catch (error) {
      pushToast(String(error), 'error', 'app')
    } finally {
      busy = false
    }
  }

  async function importModel() {
    const path = await open({
      multiple: false,
      filters: [{ name: 'ONNX model', extensions: ['onnx'] }],
    })
    if (typeof path === 'string') await fetchModel(path)
  }

  async function verifyModel() {
    busy = true
    try {
      const sha = await invoke<string>('model_verify')
      pushToast(`SHA-256 verified: ${sha.slice(0, 12)}…`, 'info', 'app')
    } catch (error) {
      pushToast(String(error), 'error', 'app')
    } finally {
      busy = false
    }
  }

  const percent = $derived(
    progress?.total ? Math.round((progress.done / progress.total) * 100) : null,
  )
</script>

<section class="section">
  <h3>Provider</h3>
  <div class="row">
    <div class="field">
      <span id="provider-preset-label">Preset</span>
      <Select
        ariaLabelledby="provider-preset-label"
        bind:value={settings.value.provider.preset}
        options={PRESET_OPTIONS}
        onchange={() => choosePreset(settings.value.provider.preset)}
      />
    </div>
    <label class="field wide">
      <span>Base URL</span>
      <input
        bind:value={provider.baseUrl}
        oninput={changed}
        spellcheck="false"
        placeholder="https://…/v1"
      />
    </label>
  </div>
  <label class="check">
    <Check bind:checked={settings.value.provider.allowPrivateHttp} onchange={changed} />
    <span>Allow plaintext HTTP on your local network</span>
  </label>
  {#if provider.allowPrivateHttp}
    <p class="note">
      Only private RFC1918 addresses (10.x, 172.16–31.x, 192.168.x). The key and
      passages stay on your LAN, but they are not encrypted.
    </p>
  {/if}
  <div class="row">
    <label class="field wide">
      <span>Model</span>
      <input bind:value={provider.model} oninput={changed} spellcheck="false" />
    </label>
    <button type="button" class="btn" disabled={busy} onclick={() => void fetchModels()}>
      Fetch models
    </button>
  </div>
  {#if models.length}
    <div class="model-list" role="group" aria-label="Fetched models">
      {#each models as id (id)}
        <button
          type="button"
          class="model-chip"
          class:active={provider.model === id}
          aria-pressed={provider.model === id}
          onclick={() => {
            settings.value.provider.model = id
            changed()
          }}
        >
          {id}
        </button>
      {/each}
    </div>
  {/if}
  {#if latency !== null}
    <p class="note">Listed {models.length} models in {latency} ms.</p>
  {/if}
</section>

<section class="section">
  <h3>API key</h3>
  <p class="note">
    {hasKey ? 'A key is stored.' : 'No key stored. Local providers often need none.'}
  </p>
  <div class="row">
    <input
      class="wide"
      type="password"
      bind:value={key}
      placeholder={hasKey ? 'Replace stored key' : 'Paste the provider key'}
      autocomplete="off"
      spellcheck="false"
    />
    <button type="button" class="btn" disabled={busy || !key.trim()} onclick={() => void saveKey()}>
      Store
    </button>
    {#if hasKey}
      <button type="button" class="btn" disabled={busy} onclick={() => void clearKey()}>
        Remove
      </button>
    {/if}
  </div>
  <p class="note">
    The key is written once and never read back into this window. If the OS keyring is unavailable it
    is kept in a 0600 file.
  </p>
</section>

<section class="section">
  <h3>Embedding model</h3>
  <p class="note">
    multilingual-e5-small int8 · 118 MB · {model?.ready ? 'downloaded' : 'not downloaded'}
  </p>
  {#if model?.ready}
    <p class="path">{model.path}</p>
  {/if}
  {#if progress}
    <div class="meter"><span style:width="{percent ?? 0}%"></span></div>
    <p class="note">{percent === null ? `${progress.done} bytes` : `${percent}%`}</p>
  {/if}
  <div class="row">
    <button type="button" class="btn" disabled={busy} onclick={() => void fetchModel(null)}>
      {model?.ready ? 'Re-download' : 'Download'}
    </button>
    <button type="button" class="btn" disabled={busy} onclick={() => void importModel()}>
      Import file…
    </button>
    {#if model?.ready}
      <button type="button" class="btn" disabled={busy} onclick={() => void verifyModel()}>
        Verify hash
      </button>
    {/if}
  </div>
  <p class="note">
    Without the model, answers fall back to keyword search and the chat says so.
  </p>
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
    margin: var(--sp-2) 0 0;
    color: var(--text);
    font-size: var(--fs-sm);
    cursor: pointer;
  }
  .model-list {
    display: flex;
    flex-wrap: wrap;
    gap: var(--sp-1);
    margin-top: var(--sp-2);
  }
  .model-chip {
    padding: var(--sp-05) var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-pill);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
    cursor: pointer;
  }
  .model-chip:hover {
    border-color: var(--accent);
  }
  .model-chip.active {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--sp-05);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .wide {
    flex: 1;
    min-width: 16rem;
  }
  input {
    box-sizing: border-box;
    height: 32px;
    padding: 0 var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
  }
  input:focus-visible {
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
  }
  .path {
    margin: var(--sp-1) 0 0;
    color: var(--muted);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-xs);
    overflow-wrap: anywhere;
  }
  .meter {
    height: 6px;
    margin-top: var(--sp-2);
    overflow: hidden;
    border-radius: var(--r-pill);
    background: var(--surface-3);
  }
  .meter span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
</style>
