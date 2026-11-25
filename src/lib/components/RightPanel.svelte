<script lang="ts">
  import { settings } from '../stores/settings.svelte'
  import { indexState } from '../stores/index.svelte'
  import { getActiveProject } from '../stores/projects.svelte'
  import { openSettings, toggleRightPanel } from '../stores/ui.svelte'

  const activeProject = $derived(getActiveProject())
  const provider = $derived(settings.value.provider)
  const profile = $derived(settings.value.retrieval)
  const chunks = $derived(indexState.chunks)
</script>

<aside class="panel" aria-label="RAG settings">
  <div class="head">
    <span>RAG</span>
    <button
      type="button"
      class="icon-btn"
      aria-label="Hide RAG panel (Ctrl+Shift+B)"
      onclick={toggleRightPanel}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path d="M4 4l8 8M12 4l-8 8" />
      </svg>
    </button>
  </div>

  <div class="scroll">
    <section>
      <h2>Provider</h2>
      <dl>
        <dt>Preset</dt>
        <dd>{provider.preset}</dd>
        <dt>Base URL</dt>
        <dd class="path">{provider.baseUrl || 'Not set'}</dd>
        <dt>Model</dt>
        <dd>{provider.model || 'Not set'}</dd>
      </dl>
    </section>

    <section>
      <h2>Retrieval</h2>
      <dl>
        <dt>Profile</dt>
        <dd>{profile.profile}</dd>
        <dt>Sources</dt>
        <dd>{profile.topK}</dd>
        <dt>Mode</dt>
        <dd>{profile.mode}</dd>
      </dl>
    </section>

    <section>
      <h2>Index</h2>
      <dl>
        <dt>Project</dt>
        <dd>{activeProject?.name ?? 'None'}</dd>
        <dt>Status</dt>
        <dd>{indexState.status}</dd>
        <dt>Chunks</dt>
        <dd>{chunks.toLocaleString()}</dd>
        <dt>Embedding model</dt>
        <dd>{indexState.modelReady ? 'Ready' : 'Not downloaded'}</dd>
      </dl>
    </section>

    <p class="note">
      These values are defaults for new chats. Per-chat overrides arrive with the chat
      engine.
    </p>

    <button type="button" class="btn" onclick={() => openSettings('models')}>
      Open settings
    </button>
  </div>
</aside>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    background: var(--surface-1);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    box-sizing: border-box;
    flex: 0 0 var(--h-tabbar);
    padding: 0 var(--sp-25) 0 var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-xs);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .head svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
    stroke-linecap: round;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: var(--sp-2);
  }
  section + section {
    margin-top: var(--sp-4);
  }
  h2 {
    margin: 0 0 var(--sp-1);
    color: var(--accent-fg);
    font-size: var(--fs-xs);
    font-weight: 500;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  dl {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.2fr);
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
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .note {
    margin: var(--sp-4) 0 var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-xs);
    line-height: 1.5;
  }
  .btn {
    width: 100%;
  }
</style>
