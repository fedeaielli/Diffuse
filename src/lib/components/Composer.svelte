<script lang="ts">
  // Derived from GitPad (GPL-3.0), commit 327f105.
  import { tick } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { open } from '@tauri-apps/plugin-dialog'
  import Icon from './Icon.svelte'
  import RightPanel from './RightPanel.svelte'
  import {
    chats,
    isStopping,
    sendQuestion,
    stopStreaming,
  } from '../stores/chats.svelte'
  import { pushToast } from '../stores/toasts.svelte'
  import { saveSettingsNow, settings } from '../stores/settings.svelte'
  import { getActiveProject, projects, type FileEntry } from '../stores/projects.svelte'

  let { suggestions = [], projectId }: { suggestions?: string[]; projectId?: number | null } = $props()

  let text = $state('')
  let box: HTMLTextAreaElement | null = $state(null)
  let picker: HTMLDivElement | null = $state(null)
  let pickerOpen = $state(false)
  let panelOpen = $state(false)
  let models = $state<string[]>([])
  let modelQuery = $state('')
  let attachments = $state<{ path: string; name: string }[]>([])
  let mentionOpen = $state(false)
  let mentionQuery = $state('')
  let mentionStart = $state(0)
  let mentionIndex = $state(0)

  const mentionProjectId = $derived(projectId ?? getActiveProject()?.id ?? null)
  const mentionFiles = $derived(
    mentionProjectId === null
      ? []
      : (projects.files[mentionProjectId] ?? [])
          .filter((file) => file.relPath.toLowerCase().includes(mentionQuery.trim().toLowerCase()))
          .slice(0, 8),
  )

  const streamingId = $derived(chats.streamingIds[0] ?? null)
  const stopping = $derived(streamingId !== null && isStopping(streamingId))
  const streaming = $derived(streamingId !== null)
  const currentModel = $derived(settings.value.provider.model || 'No model')
  const filteredModels = $derived(
    models.filter((model) => model.toLowerCase().includes(modelQuery.trim().toLowerCase())),
  )

  function submit() {
    if (streaming || (!text.trim() && !attachments.length)) return
    void sendQuestion(text, attachments.map((file) => file.path), projectId)
    text = ''
    attachments = []
    void tick().then(resize)
  }

  function onKeydown(event: KeyboardEvent) {
    if (mentionOpen && mentionFiles.length) {
      if (event.key === 'Escape') {
        mentionOpen = false
        return
      }
      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        event.preventDefault()
        const step = event.key === 'ArrowDown' ? 1 : -1
        mentionIndex = (mentionIndex + step + mentionFiles.length) % mentionFiles.length
        return
      }
      if (event.key === 'Enter' && !event.shiftKey) {
        event.preventDefault()
        void attachMentioned(mentionFiles[mentionIndex])
        return
      }
    }
    if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
      event.preventDefault()
      submit()
    }
  }

  function updateMention() {
    const caret = box?.selectionStart ?? text.length
    const match = /@([^\s@]*)$/.exec(text.slice(0, caret))
    if (!match || mentionProjectId === null) {
      mentionOpen = false
      return
    }
    mentionStart = caret - match[0].length
    mentionQuery = match[1]
    mentionIndex = 0
    mentionOpen = true
  }

  async function attachMentioned(file: FileEntry) {
    if (mentionProjectId === null) return
    try {
      const result = await invoke<{ path: string }>('file_attach_project', {
        projectId: mentionProjectId,
        relPath: file.relPath,
      })
      const name = file.relPath.split('/').at(-1) ?? file.relPath
      attachments = [...attachments, { path: result.path, name }]
      const caret = box?.selectionStart ?? text.length
      const insert = `@${name} `
      text = text.slice(0, mentionStart) + insert + text.slice(caret)
      mentionOpen = false
      void tick().then(() => {
        const at = mentionStart + insert.length
        box?.focus()
        box?.setSelectionRange(at, at)
        resize()
      })
    } catch (error) {
      pushToast(String(error), 'error', 'app', { title: 'Cannot attach the file' })
    }
  }

  /// The field grows with pasted files and long questions, up to the cap.
  function resize() {
    if (!box) return
    box.style.height = 'auto'
    box.style.height = `${Math.min(box.scrollHeight, 160)}px`
  }

  // shortcut: only /v1/models is used; providers without it show an empty list.
  async function loadModels() {
    try {
      const result = await invoke<{ models: string[] }>('provider_models')
      models = result.models
    } catch {
      models = []
    }
  }

  async function togglePicker() {
    pickerOpen = !pickerOpen
    if (!pickerOpen) return
    modelQuery = ''
    await loadModels()
  }

  // Save at once: a question sent before the debounce must use this model.
  function chooseModel(model: string) {
    pickerOpen = false
    settings.value.provider.model = model
    void saveSettingsNow()
  }

  function openModelSettings(model: string) {
    if (model.trim()) {
      settings.value.provider.model = model
      void saveSettingsNow()
    }
    pickerOpen = false
    panelOpen = true
  }

  function onWindowDown(event: PointerEvent) {
    if (pickerOpen && !picker?.contains(event.target as Node)) pickerOpen = false
    if (panelOpen && !picker?.contains(event.target as Node)) panelOpen = false
  }

  // shortcut: the backend re-reads the file at send time; the chip only keeps
  // the path. Upgrade with a temporary store if attachments must become sources.
  async function attachFile() {
    const path = await open({
      multiple: false,
      title: 'Attach a file',
      filters: [{ name: 'Text, Markdown, code and PDF', extensions: ['txt', 'md', 'markdown', 'pdf', 'json', 'toml', 'yaml', 'yml', 'rs', 'ts', 'tsx', 'js', 'jsx', 'py', 'go', 'c', 'cpp', 'h', 'java', 'css', 'html', 'xml', 'sql', 'sh', 'svg'] }],
    })
    if (typeof path !== 'string') return
    try {
      const file = await invoke<{ path: string; truncated: boolean }>('file_attach', { path })
      const name = file.path.split('/').at(-1) ?? file.path
      attachments = [...attachments, { path: file.path, name }]
      void tick().then(() => box?.focus())
    } catch (error) {
      pushToast(String(error), 'error', 'app', { title: 'Cannot attach the file' })
    }
  }
</script>

<svelte:window onpointerdown={onWindowDown} />

<footer class="composer">
  <div class="field">
    {#if attachments.length}
      <div class="attachments">
        {#each attachments as file, index (file.path)}
          <span class="chip" title={file.path}>
            <Icon name="file-text" size={16} />
            <span class="name">{file.name}</span>
            <button type="button" aria-label="Remove {file.name}"
              onclick={() => { attachments = attachments.filter((_, i) => i !== index) }}>
              <Icon name="x" size={16} />
            </button>
          </span>
        {/each}
      </div>
    {/if}
    <textarea
      bind:this={box}
      bind:value={text}
      rows="2"
      aria-label="Message"
      placeholder="How can I help you today?"
      oninput={() => { resize(); updateMention() }}
      onkeydown={onKeydown}
    ></textarea>
    {#if mentionOpen && mentionFiles.length}
      <div class="mentions" role="listbox" aria-label="Files in this project">
        {#each mentionFiles as file, index (file.relPath)}
          <button type="button" role="option" aria-selected={index === mentionIndex}
            class:active={index === mentionIndex}
            onclick={() => void attachMentioned(file)}>
            <Icon name="file-text" size={16} />
            <span>{file.relPath}</span>
          </button>
        {/each}
      </div>
    {/if}
    <div class="actions">
      <button type="button" class="icon-btn" aria-label="Attach a file" title="Attach a file"
        onclick={() => void attachFile()}>
        <Icon name="plus" size={16} />
      </button>
      <span class="spacer"></span>
      <div class="picker" bind:this={picker}>
        <button type="button" class="model" title={currentModel} aria-label="Choose model"
          aria-expanded={pickerOpen}
          onclick={() => void togglePicker()}>
          <span>{currentModel}</span>
          <Icon name="chevron-down" size={16} class={pickerOpen ? 'up' : ''} />
        </button>
        {#if pickerOpen}
          <div class="menu" role="dialog" tabindex="-1" aria-label="Choose model"
            onkeydown={(event) => { if (event.key === 'Escape') pickerOpen = false }}>
            <div class="menu-current">
              <p class="hint">Current model</p>
              <span class="current-name" title={currentModel}>{currentModel}</span>
            </div>
            <div class="menu-head">
              <label class="filter">
                <Icon name="search" size={16} />
                <input bind:value={modelQuery} aria-label="Filter models" placeholder="Filter models"
                  spellcheck="false" />
              </label>
              <button type="button" class="icon-btn" aria-label="Refresh models" title="Refresh models"
                onclick={() => void loadModels()}>
                <Icon name="refresh-cw" size={16} />
              </button>
              <button type="button" class="icon-btn" aria-label="Settings for current model"
                title="Model settings" onclick={() => openModelSettings(currentModel)}>
                <Icon name="settings" size={16} />
              </button>
            </div>
            <p class="section-label">Available models</p>
            <div class="model-list">
              {#each filteredModels as model (model)}
                <button type="button" class="item" class:current={model === currentModel}
                  onclick={() => chooseModel(model)}>{model}</button>
              {/each}
              {#if filteredModels.length === 0}
                <p class="hint">{models.length ? 'No model matches.' : 'The provider returned no models.'}</p>
              {/if}
            </div>
          </div>
        {/if}
        {#if panelOpen}
          <div class="settings-pop" role="dialog" aria-label="Model settings" tabindex="-1"
            onkeydown={(event) => { if (event.key === 'Escape') panelOpen = false }}>
            <div class="pop-head">
              <span>Model settings</span>
              <button type="button" class="icon-btn" aria-label="Close model settings"
                onclick={() => { panelOpen = false }}>
                <Icon name="x" size={16} />
              </button>
            </div>
            <RightPanel />
          </div>
        {/if}
      </div>
      {#if streaming}
        <button type="button" class="send stop" aria-label={stopping ? 'Stopping…' : 'Stop'}
          title={stopping ? 'Stopping…' : 'Stop'} disabled={stopping}
          onclick={() => void stopStreaming(streamingId!)}>
          <Icon name={stopping ? 'refresh-cw' : 'circle-x'} size={16} class={stopping ? 'spin' : ''} />
        </button>
      {:else}
        <button type="button" class="send" aria-label="Send" title="Send" disabled={!text.trim()}
          onclick={submit}>
          <Icon name="circle-arrow-up" size={16} />
        </button>
      {/if}
    </div>
  </div>
  {#if chats.messages.length === 0 && suggestions.length}
    <div class="tips">
      <p class="group"><Icon name="sparkles" size={16} /> Suggested</p>
      {#each suggestions as suggestion (suggestion)}
        <button type="button" onclick={() => { text = suggestion; box?.focus() }}>
          {suggestion}
        </button>
      {/each}
    </div>
  {/if}
</footer>

<style>
  .composer {
    box-sizing: border-box;
    max-width: 46rem;
    margin: 0 auto var(--sp-3);
    padding: 0 var(--sp-2) var(--sp-1);
    width: calc(100% - 2 * var(--sp-4));
  }
  .field {
    padding: var(--sp-2) var(--sp-2) var(--sp-1);
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    background: color-mix(in srgb, var(--surface-1) 60%, var(--surface-0));
    box-shadow: var(--shadow-1);
  }
  .field:focus-within {
    border-color: var(--accent-fg);
  }
  .mentions {
    display: flex;
    flex-direction: column;
    gap: var(--sp-05);
    max-height: 12rem;
    overflow-y: auto;
    padding: var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-2);
  }
  .mentions button {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    min-height: 28px;
    padding: var(--sp-05) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }
  .mentions button:hover,
  .mentions button.active {
    background: var(--surface-3);
  }
  .mentions button span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .attachments {
    display: flex;
    flex-wrap: wrap;
    gap: var(--sp-1);
    padding: var(--sp-1) var(--sp-2) 0;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-1);
    max-width: 100%;
    padding: var(--sp-05) var(--sp-1);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    background: var(--surface-2);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .chip .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chip button {
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    cursor: pointer;
  }
  /* The wrapper is the composite control: one ring, not one per inner field. */
  .field textarea:focus-visible {
    outline: none;
  }
  textarea {
    display: block;
    box-sizing: border-box;
    width: 100%;
    min-height: 2.6rem;
    max-height: 10rem;
    overflow-y: auto;
    padding: var(--sp-1) var(--sp-2);
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    line-height: 1.4;
    resize: none;
  }
  textarea::placeholder {
    color: var(--muted);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
  }
  .icon-btn {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .icon-btn:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
  }
  .icon-btn:active:not(:disabled) {
    transform: scale(0.94);
  }
  .icon-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .spacer {
    flex: 1;
  }
  .picker {
    position: relative;
    max-width: min(14rem, 40%);
    min-width: 0;
    flex-shrink: 1;
  }
  .model {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    max-width: 100%;
    padding: var(--sp-05) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: var(--fs-xs);
    cursor: pointer;
  }
  .model span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .model:hover,
  .model:active {
    background: var(--surface-2);
    color: var(--text);
  }
  .model :global(.up) {
    transform: rotate(180deg);
  }
  .menu {
    position: absolute;
    right: 0;
    bottom: calc(100% + var(--sp-1));
    z-index: 2;
    display: flex;
    flex-direction: column;
    width: min(22rem, 84vw);
    max-height: 20rem;
    padding: var(--sp-1);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-2);
    box-shadow: var(--shadow-1);
    animation: gp-menu-in var(--t-fast) var(--ease-out);
    transform-origin: bottom right;
  }
  .settings-pop {
    position: fixed;
    right: var(--sp-4);
    bottom: calc(var(--h-statusbar) + var(--sp-6));
    z-index: 3;
    max-height: 26rem;
    overflow-y: auto;
    width: min(24rem, 90vw);
    padding: var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-2);
    box-shadow: var(--shadow-1);
    animation: gp-menu-in var(--t-fast) var(--ease-out);
    transform-origin: bottom right;
  }
  .pop-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: var(--sp-1);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .menu-current {
    display: flex;
    flex-direction: column;
    gap: var(--sp-05);
    padding: var(--sp-1) var(--sp-2) var(--sp-2);
    border-bottom: 1px solid var(--divider);
  }
  .current-name {
    overflow: hidden;
    color: var(--text);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-sm);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .menu-head {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    padding: var(--sp-1) var(--sp-1) var(--sp-05);
  }
  .filter {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--sp-1);
    min-width: 0;
    padding: 0 var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    background: var(--surface-1);
    color: var(--muted);
  }
  .menu input {
    flex: 1;
    min-width: 0;
    padding: var(--sp-1) 0;
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
  }
  .section-label {
    margin: 0;
    padding: var(--sp-1) var(--sp-2) var(--sp-05);
    color: var(--muted);
    font-size: var(--fs-2xs);
    font-weight: 500;
  }
  .model-list {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--sp-05);
    min-height: 0;
    overflow-y: auto;
    padding: 0 var(--sp-1) var(--sp-1);
  }
  .hint {
    margin: 0;
    padding: var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .item {
    display: flex;
    align-items: center;
    min-height: 32px;
    overflow: hidden;
    padding: var(--sp-05) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-sm);
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }
  .item:hover {
    background: var(--surface-3);
  }
  .item.current {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
  }
  .send {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 1px solid var(--accent);
    border-radius: var(--r-sm);
    background: var(--accent);
    color: var(--on-accent);
    cursor: pointer;
  }
  .send:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 88%, #fff);
  }
  .send.stop {
    border-color: var(--border);
    background: var(--surface-2);
    color: var(--text);
  }
  .send:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .tips {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--sp-0);
    padding: var(--sp-2) var(--sp-1) 0;
  }
  .group {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    margin: 0 0 var(--sp-05);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .tips button {
    padding: var(--sp-05) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    text-align: left;
    cursor: pointer;
  }
  .tips button:hover {
    background: var(--surface-2);
  }
</style>
