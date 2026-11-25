<script lang="ts">
  import { onMount } from 'svelte'
  import { Channel, invoke } from '@tauri-apps/api/core'
  import { open } from '@tauri-apps/plugin-dialog'
  import { PROVIDER_PRESETS } from '../utils/config'
  import { saveSettingsSoon, settings } from '../stores/settings.svelte'
  import { pushToast } from '../stores/toasts.svelte'
  import { indexState } from '../stores/index.svelte'

  interface ModelStatus {
    ready: boolean
    path: string
    bytes: number
    pinnedSha256: string
  }

  const provider = $derived(settings.value.provider)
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
      await invoke('provider_key_set', { key })
      key = ''
      hasKey = true
      pushToast('Key stored in the OS keyring.', 'info', 'app')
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

<div class="group">
  <h3>Provider</h3>
  <div class="row">
    <label class="field">
      <span>Preset</span>
      <select value={provider.preset} onchange={(e) => choosePreset(e.currentTarget.value)}>
        {#each PROVIDER_PRESETS as preset (preset.id)}
          <option value={preset.id}>{preset.label}</option>
        {/each}
      </select>
    </label>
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
    <input
      type="checkbox"
      bind:checked={provider.allowPrivateHttp}
      onchange={changed}
    />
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
      <input bind:value={provider.model} oninput={changed} list="provider-models" spellcheck="false" />
      <datalist id="provider-models">
        {#each models as id (id)}
          <option value={id}></option>
        {/each}
      </datalist>
    </label>
    <button type="button" class="btn" disabled={busy} onclick={() => void fetchModels()}>
      Fetch models
    </button>
  </div>
  {#if latency !== null}
    <p class="note">Listed {models.length} models in {latency} ms.</p>
  {/if}
</div>

<div class="group">
  <h3>API key</h3>
  <p class="note">
    {hasKey ? 'A key is stored in the OS keyring.' : 'No key stored. Local providers often need none.'}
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
  <p class="note">The key is written once and never read back into this window.</p>
</div>

<div class="group">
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
</div>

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
  .check input {
    width: 14px;
    height: 14px;
    accent-color: var(--accent);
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
    font-size: var(--fs-md);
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
