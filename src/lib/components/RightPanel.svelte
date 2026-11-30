<script lang="ts">
  import Icon from './Icon.svelte'
  import {
    chatTopK,
    chats,
    getActiveChat,
    setChatTopK,
    type Source,
  } from '../stores/chats.svelte'
  import { indexState } from '../stores/index.svelte'
  import { getActiveProject, startIndex, stopIndex } from '../stores/projects.svelte'
  import { saveSettingsSoon, settings } from '../stores/settings.svelte'
  import { openPreview, openSettings, toggleRightPanel } from '../stores/ui.svelte'
  import { budgetOf } from '../utils/config'
  import Select from './Select.svelte'

  const activeProject = $derived(getActiveProject())
  const provider = $derived(settings.value.provider)
  const profile = $derived(settings.value.retrieval)
  const budget = $derived(budgetOf(profile))
  const activeChat = $derived(getActiveChat())
  const override = $derived(chatTopK(activeChat))
  const sources = $derived(chats.sources)

  const lastAnswer = $derived(
    [...chats.messages].reverse().find((message) => message.role === 'assistant'),
  )
  const usedTokens = $derived(
    (lastAnswer?.tokensIn ?? 0) + (lastAnswer?.tokensOut ?? 0),
  )
  const usedPercent = $derived(
    Math.min(100, Math.round((usedTokens / Math.max(1, budget.contextWindow)) * 100)),
  )

  const cited = $derived(new Set(chats.citations.map((citation) => citation.chunkId)))

  const PROFILES = [
    { value: 'compact', label: 'Compact' },
    { value: 'standard', label: 'Standard' },
    { value: 'roomy', label: 'Roomy' },
    { value: 'custom', label: 'Custom' },
  ]
  const TOP_K = [1, 2, 3, 4, 5, 6, 8, 10, 12].map((count) => ({
    value: String(count),
    label: String(count),
  }))
  const SOURCES = $derived([{ value: '', label: `Profile (${budget.topK})` }, ...TOP_K])

  function save() {
    saveSettingsSoon()
  }

  function preview(source: Source) {
    openPreview({
      index: source.index,
      chunkId: source.chunkId,
      projectId: source.projectId,
      project: source.project,
      path: source.path,
      locator: source.locator,
      text: source.text,
      validated: cited.has(source.chunkId),
    })
  }
</script>

<aside class="panel" aria-label="RAG settings">
  <div class="head">
    <button
      type="button"
      class="icon-btn"
      aria-label="Hide RAG panel (Ctrl+Shift+B)"
      title="Hide RAG panel (Ctrl+Shift+B)"
      onclick={toggleRightPanel}
    >
      <Icon name="panel-right" size={14} />
    </button>
    <span>RAG</span>
  </div>

  <div class="scroll">
    <section>
      <h2>Sources</h2>
      {#if sources.length === 0}
        <p class="note">Sources for the next answer appear here.</p>
      {:else}
        <ol class="sources">
          {#each sources as source (source.chunkId)}
            <li>
              <button type="button" class="source" onclick={() => preview(source)}>
                <span class="label">[{source.index}] {source.path.split('/').at(-1)}</span>
                <span class="where">{source.project} · {source.locator}</span>
              </button>
            </li>
          {/each}
        </ol>
      {/if}
    </section>

    <section>
      <h2>Context</h2>
      <div class="meter" role="meter" aria-valuemin={0} aria-valuemax={budget.contextWindow} aria-valuenow={usedTokens} aria-label="Context used">
        <span style:width="{usedPercent}%"></span>
      </div>
      <p class="note">
        {usedTokens.toLocaleString()} / {budget.contextWindow.toLocaleString()} tokens · profile
        {profile.profile}
      </p>
      <div class="field">
        <span id="chat-sources-label">Sources for this chat</span>
        <Select
          ariaLabelledby="chat-sources-label"
          value={override === null ? '' : String(override)}
          options={SOURCES}
          onchange={(next) => void setChatTopK(next === '' ? null : Number(next))}
        />
      </div>
      <button
        type="button"
        class="btn"
        disabled={override === null}
        onclick={() => void setChatTopK(null)}
      >
        Reset to profile
      </button>
    </section>

    <details class="fold">
      <summary>Provider</summary>
      <div class="fold-body">
        <label class="field">
          <span>Model</span>
          <input bind:value={provider.model} oninput={save} spellcheck="false" placeholder="model id" />
        </label>
        <label class="field">
          <span>Temperature</span>
          <input
            type="number"
            min="0"
            max="2"
            step="0.1"
            value={provider.temperature}
            onchange={(event) => {
              settings.value.provider.temperature = Math.min(2, Math.max(0, Number(event.currentTarget.value) || 0))
              save()
            }}
          />
        </label>
        <div class="field">
          <span id="retrieval-profile-label">Retrieval profile</span>
          <Select
            ariaLabelledby="retrieval-profile-label"
            value={profile.profile}
            options={PROFILES}
            onchange={(next) => {
              settings.value.retrieval.profile = next
              save()
            }}
          />
        </div>
        {#if profile.profile === 'custom'}
          <label class="field">
            <span>Context window</span>
            <input
              type="number"
              min="1024"
              max="32768"
              step="1024"
              value={profile.contextWindow}
              onchange={(event) => {
                settings.value.retrieval.contextWindow = Math.min(
                  32768,
                  Math.max(1024, Number(event.currentTarget.value) || 1024),
                )
                save()
              }}
            />
          </label>
          <label class="field">
            <span>Max output tokens</span>
            <input
              type="number"
              min="128"
              max="4096"
              step="128"
              value={profile.maxOutput}
              onchange={(event) => {
                settings.value.retrieval.maxOutput = Math.min(
                  4096,
                  Math.max(128, Number(event.currentTarget.value) || 128),
                )
                save()
              }}
            />
          </label>
        {/if}
        <dl>
          <dt>Base URL</dt>
          <dd class="path">{provider.baseUrl || 'Not set'}</dd>
          <dt>Mode</dt>
          <dd>{profile.mode}{chats.degraded ? ' (keyword fallback)' : ''}</dd>
        </dl>
      </div>
    </details>

    <details class="fold">
      <summary>Index</summary>
      <div class="fold-body">
        <dl>
          <dt>Project</dt>
          <dd>{activeProject?.name ?? 'None'}</dd>
          <dt>Status</dt>
          <dd>{indexState.status}</dd>
          <dt>Embedding model</dt>
          <dd>{indexState.modelReady ? 'Ready' : 'Not downloaded'}</dd>
        </dl>
        <button
          type="button"
          class="btn"
          disabled={!activeProject || indexState.status === 'indexing'}
          onclick={() => activeProject && void startIndex(activeProject.id)}
        >
          Reindex project
        </button>
        {#if indexState.status === 'indexing'}
          <button type="button" class="btn" onclick={() => void stopIndex()}>Stop indexing</button>
        {/if}
      </div>
    </details>

    <button type="button" class="btn" onclick={() => openSettings('models')}>
      Open settings
    </button>
  </div>
</aside>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    background: var(--surface-1);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    box-sizing: border-box;
    min-height: var(--h-tabbar);
    padding: 0 var(--sp-25) 0 var(--sp-1);
    border-bottom: 1px solid var(--border);
    color: var(--muted);
    font-size: var(--fs-xs);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--sp-2);
  }
  section {
    padding: var(--sp-2) var(--sp-1) var(--sp-3);
    border-bottom: 1px solid var(--divider);
  }
  .fold {
    padding: var(--sp-2) var(--sp-1) var(--sp-3);
    border-bottom: 1px solid var(--divider);
  }
  .fold summary {
    color: var(--muted);
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    cursor: pointer;
  }
  .fold summary:hover {
    color: var(--text);
  }
  .fold-body {
    display: flex;
    flex-direction: column;
    padding-top: var(--sp-2);
  }
  h2 {
    margin: 0 0 var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .note {
    margin: 0;
    color: var(--muted);
    font-size: var(--fs-xs);
    line-height: 1.45;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--sp-1) var(--sp-2);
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
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-xs);
  }
  .sources {
    display: flex;
    flex-direction: column;
    gap: var(--sp-1);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .source {
    display: flex;
    flex-direction: column;
    gap: 1px;
    width: 100%;
    padding: var(--sp-1) var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .source:hover {
    border-color: var(--accent);
  }
  .label {
    overflow: hidden;
    font-size: var(--fs-sm);
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .where {
    color: var(--muted);
    font-size: var(--fs-2xs);
  }
  .meter {
    height: 6px;
    margin-bottom: var(--sp-1);
    overflow: hidden;
    border-radius: var(--r-pill);
    background: var(--surface-3);
  }
  .meter span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--sp-05);
    margin-top: var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  input {
    padding: var(--sp-05) var(--sp-1);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    background: var(--surface-0);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
  }
  /* The native stepper is a platform widget in the middle of our controls. */
  input[type='number'] {
    appearance: textfield;
    -moz-appearance: textfield;
  }
  input[type='number']::-webkit-inner-spin-button,
  input[type='number']::-webkit-outer-spin-button {
    margin: 0;
    -webkit-appearance: none;
  }
  .btn + .btn {
    margin-top: var(--sp-1);
  }
  .btn {
    width: 100%;
    margin-top: var(--sp-2);
    padding: var(--sp-1) var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
    cursor: pointer;
  }
  .btn:hover {
    border-color: var(--accent);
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
  .icon-btn:hover {
    background: var(--surface-2);
    color: var(--text);
  }
</style>
