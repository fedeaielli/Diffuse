<script lang="ts">
  import { onMount } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { save } from '@tauri-apps/plugin-dialog'
  import { clearChats } from '../stores/chats.svelte'
  import { confirmDialog } from '../stores/confirm.svelte'
  import { loadProjects, projects } from '../stores/projects.svelte'
  import { saveSettingsSoon, settings } from '../stores/settings.svelte'
  import { pushToast } from '../stores/toasts.svelte'
  import Check from './Check.svelte'

  interface Stats {
    dataDir: string
    modelsDir: string
    dbBytes: number
    modelBytes: number
  }

  let stats = $state<Stats | null>(null)
  let busy = $state(false)
  let removeModel = $state(false)
  const profile = $derived(settings.value.profile)

  function format(bytes: number) {
    if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
    if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`
    return `${bytes} B`
  }

  async function refresh() {
    try {
      stats = await invoke<Stats>('data_stats')
    } catch (error) {
      pushToast(String(error), 'error', 'app')
    }
  }

  onMount(() => void refresh())

  function changed() {
    saveSettingsSoon()
  }

  function syncInitials() {
    const initials = profile.name
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((part) => part[0]?.toUpperCase() ?? '')
      .join('')
    profile.initials = initials || 'DF'
    changed()
  }

  async function exportSettings() {
    const path = await save({
      title: 'Export settings',
      defaultPath: 'diffuse-settings.json',
      filters: [{ name: 'JSON', extensions: ['json'] }],
    })
    if (!path) return
    try {
      await invoke('settings_export', { path })
      pushToast('Settings exported without any key.', 'info', 'app')
    } catch (error) {
      pushToast(String(error), 'error', 'app')
    }
  }

  async function resetData() {
    const ok = await confirmDialog({
      title: 'Reset local data?',
      message: removeModel
        ? 'Every project, chat and cached vector is deleted, and the embedding model is removed. Settings and the keyring stay.'
        : 'Every project, chat and cached vector is deleted. Settings, the keyring and the embedding model stay.',
      kind: 'warning',
      confirmLabel: 'Reset',
    })
    if (!ok) return
    busy = true
    try {
      await invoke('data_reset', { removeModel })
      clearChats()
      await loadProjects()
      await refresh()
      pushToast('Local data reset. Add a project to start again.', 'info', 'app')
    } catch (error) {
      pushToast(String(error), 'error', 'app')
    } finally {
      busy = false
    }
  }
</script>

<section class="section">
  <h3>Local profile</h3>
  <label class="field">
    <span>Display name</span>
    <input bind:value={profile.name} oninput={changed} onblur={syncInitials} />
  </label>
  <label class="field">
    <span>Initials</span>
    <input maxlength="2" bind:value={profile.initials} oninput={changed} class="short" />
  </label>
  <p class="note">No account and no telemetry: just the name and initials the rail shows.</p>
</section>

<section class="section">
  <h3>Data</h3>
  {#if stats}
    <dl class="stats">
      <dt>Settings</dt>
      <dd class="path">settings.json</dd>
      <dt>Data folder</dt>
      <dd class="path">{stats.dataDir}</dd>
      <dt>Database</dt>
      <dd>{format(stats.dbBytes)}</dd>
      <dt>Embedding model</dt>
      <dd>{stats.modelBytes ? format(stats.modelBytes) : 'not downloaded'}</dd>
      <dt>Models folder</dt>
      <dd class="path">{stats.modelsDir}</dd>
      <dt>Projects</dt>
      <dd>{projects.items.length}</dd>
    </dl>
  {:else}
    <p class="note">Reading the data folder…</p>
  {/if}
  <div class="row">
    <button type="button" class="btn" onclick={() => void exportSettings()}>
      Export settings…
    </button>
    <button type="button" class="btn" onclick={() => void refresh()}>Refresh sizes</button>
  </div>
  <p class="note">The export is plain JSON without keys: the keyring is never read.</p>
</section>

<section class="section danger">
  <h3>Reset</h3>
  <p class="note">
    Deletes every project, chat and cached vector. The folder on disk is not touched.
  </p>
  <label class="check">
    <Check bind:checked={removeModel} />
    Also delete the downloaded embedding model
  </label>
  <div class="row">
    <button type="button" class="btn danger" disabled={busy} onclick={() => void resetData()}>
      Reset local data…
    </button>
  </div>
</section>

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
  .section.danger > h3 {
    color: var(--err);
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
    font-size: var(--fs-md);
  }
  input.short {
    width: 5rem;
  }
  input:focus-visible {
    outline: var(--focus-ring);
    outline-offset: 1px;
  }
  .check {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    margin-top: var(--sp-2);
    color: var(--text);
    font-size: var(--fs-sm);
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
  .btn.danger {
    border-color: color-mix(in srgb, var(--err) 60%, var(--border));
    color: var(--err);
  }
  .btn.danger:hover:not(:disabled) {
    border-color: var(--err);
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .stats {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--sp-1) var(--sp-3);
    margin: 0;
    font-size: var(--fs-sm);
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .path {
    color: var(--muted);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-xs);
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
