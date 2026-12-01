<script lang="ts">
  // Derived from GitPad (GPL-3.0), commit 327f105.
  import { tick } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { open } from '@tauri-apps/plugin-dialog'
  import Icon from './Icon.svelte'
  import {
    chats,
    chatModel,
    getActiveChat,
    isStopping,
    sendQuestion,
    setChatModel,
    stopStreaming,
  } from '../stores/chats.svelte'
  import { pushToast } from '../stores/toasts.svelte'
  import { saveSettingsSoon, settings } from '../stores/settings.svelte'

  let { suggestions = [] }: { suggestions?: string[] } = $props()

  let text = $state('')
  let box: HTMLTextAreaElement | null = $state(null)
  let picker: HTMLDivElement | null = $state(null)
  let modelInput: HTMLInputElement | null = $state(null)
  let pickerOpen = $state(false)
  let models = $state<string[]>([])
  let modelQuery = $state('')
  let draftModel = $state('')
  let attachments = $state<{ path: string; name: string }[]>([])

  const streamingId = $derived(chats.streamingIds[0] ?? null)
  const stopping = $derived(streamingId !== null && isStopping(streamingId))
  const streaming = $derived(streamingId !== null)
  const chat = $derived(getActiveChat())
  const currentModel = $derived(chatModel(chat) ?? (settings.value.provider.model || 'No model'))
  const filteredModels = $derived(
    models.filter((model) => model.toLowerCase().includes(modelQuery.trim().toLowerCase())),
  )

  function submit() {
    if (streaming || (!text.trim() && !attachments.length)) return
    void sendQuestion(text, attachments.map((file) => file.path))
    text = ''
    attachments = []
    void tick().then(resize)
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
      event.preventDefault()
      submit()
    }
  }

  /// The field grows with pasted files and long questions, up to the cap.
  function resize() {
    if (!box) return
    box.style.height = 'auto'
    box.style.height = `${Math.min(box.scrollHeight, 160)}px`
  }

  // shortcut: the list is whatever the provider returns on open; endpoints
  // without /v1/models still work through the free-text field.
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
    draftModel = ''
    modelQuery = ''
    await loadModels()
    void tick().then(() => modelInput?.focus())
  }

  function chooseModel(model: string | null) {
    pickerOpen = false
    if (!chat) {
      if (!model) return
      settings.value.provider.model = model
      saveSettingsSoon()
    } else {
      void setChatModel(model)
    }
  }

  function onWindowDown(event: PointerEvent) {
    if (pickerOpen && !picker?.contains(event.target as Node)) pickerOpen = false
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
      oninput={resize}
      onkeydown={onKeydown}
    ></textarea>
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
            </div>
            <div class="model-list">
              {#each filteredModels as model (model)}
                <button type="button" class="item" class:current={model === currentModel}
                  onclick={() => chooseModel(model)}>{model}</button>
              {/each}
              {#if filteredModels.length === 0}
                <p class="hint">{models.length ? 'No model matches.' : 'The provider returned no models.'}</p>
              {/if}
            </div>
            <div class="menu-custom">
              <p class="hint">Other model</p>
              <form class="custom-model" onsubmit={(event) => { event.preventDefault(); if (draftModel.trim()) chooseModel(draftModel) }}>
                <input bind:this={modelInput} bind:value={draftModel} aria-label="Model id"
                  placeholder="Model id" spellcheck="false" />
                <button type="submit" class="mini">Use</button>
              </form>
              {#if chatModel(chat)}
                <button type="button" class="item reset" onclick={() => chooseModel(null)}>
                  Provider default ({settings.value.provider.model || 'none'})
                </button>
              {/if}
            </div>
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
          <Icon name="send" size={16} />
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
    background: var(--surface-3);
    box-shadow: var(--shadow-1);
    animation: gp-menu-in var(--t-fast) var(--ease-out);
    transform-origin: bottom right;
  }
  .menu-current {
    display: flex;
    flex-direction: column;
    gap: var(--sp-05);
    padding: var(--sp-05) var(--sp-2) var(--sp-1);
    border-bottom: 1px solid var(--divider);
  }
  .current-name {
    overflow: hidden;
    color: var(--text);
    font-size: var(--fs-sm);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .menu-custom {
    border-top: 1px solid var(--divider);
  }
  .menu-head {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    padding: 0 var(--sp-05) var(--sp-1);
    border-bottom: 1px solid var(--divider);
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
    background: var(--surface-0);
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
  .custom-model {
    display: flex;
    gap: var(--sp-1);
    padding: var(--sp-1) var(--sp-05);
    border-bottom: 1px solid var(--divider);
  }
  .custom-model input {
    padding: var(--sp-05) var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    background: var(--surface-0);
  }
  .model-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--sp-05) 0;
  }
  .hint {
    margin: 0;
    padding: var(--sp-1) var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .mini,
  .item {
    padding: var(--sp-1) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }
  .mini {
    background: var(--surface-2);
  }
  .item:hover,
  .item.current {
    background: var(--surface-2);
    color: var(--accent-fg);
  }
  .item.reset {
    margin-top: var(--sp-05);
    padding-top: var(--sp-2);
    border-top: 1px solid var(--divider);
    border-radius: 0 0 var(--r-sm) var(--r-sm);
    color: var(--muted);
  }
  .send {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 1px solid var(--border-strong);
    border-radius: var(--r-pill);
    background: var(--surface-2);
    color: var(--text);
    cursor: pointer;
  }
  .send:hover:not(:disabled) {
    border-color: var(--accent-fg);
    background: var(--surface-3);
  }
  .send.stop {
    background: var(--surface-3);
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
