<script lang="ts">
  import FilesPanel from './FilesPanel.svelte'
  import Icon from './Icon.svelte'
  import { indexState } from '../stores/index.svelte'
  import { projectById, startIndex, stopIndex } from '../stores/projects.svelte'
  import { ui } from '../stores/ui.svelte'

  let { projectId }: { projectId: number } = $props()

  const project = $derived(projectById(projectId))
  const busy = $derived(indexState.status === 'indexing')
</script>

<section class="page" aria-label="Project">
  <header class="head">
    <div class="title">
      <h1>{project?.name ?? 'Project'}</h1>
      <p class="path">{project?.path ?? ''}</p>
    </div>
    <button
      type="button"
      class="icon-btn"
      aria-label="Close project"
      title="Close project"
      onclick={() => { ui.projectPageId = null }}
    >
      <Icon name="x" size={16} />
    </button>
  </header>

  <div class="scroll">
    <section class="group">
      <h2>Index</h2>
      <dl>
        <dt>Status</dt>
        <dd>{indexState.status}</dd>
        <dt>Chunks</dt>
        <dd>{indexState.chunks.toLocaleString()}</dd>
        <dt>Embedding model</dt>
        <dd>{indexState.modelReady ? 'Ready' : 'Not downloaded'}</dd>
      </dl>
      {#if busy}
        <p class="note">Indexing {indexState.done}/{indexState.total}… {indexState.file}</p>
      {/if}
      <div class="actions">
        <button type="button" class="btn" disabled={busy} onclick={() => void startIndex(projectId)}>
          Reindex
        </button>
        {#if busy}
          <button type="button" class="btn" onclick={() => void stopIndex()}>Stop</button>
        {/if}
      </div>
    </section>

    <section class="group">
      <h2>Files</h2>
      <FilesPanel {projectId} />
    </section>
  </div>
</section>

<style>
  .page {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    background: var(--surface-0);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--sp-2);
    min-height: var(--h-tabbar);
    padding: 0 var(--sp-4);
    border-bottom: 1px solid var(--border);
  }
  .title {
    min-width: 0;
  }
  h1 {
    margin: 0;
    overflow: hidden;
    color: var(--text);
    font-size: var(--fs-md);
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .path {
    margin: 0;
    overflow: hidden;
    color: var(--muted);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-xs);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--sp-4);
  }
  .group {
    max-width: 46rem;
    margin: 0 0 var(--sp-4);
    padding: var(--sp-3);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-1);
  }
  h2 {
    margin: 0 0 var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-xs);
    font-weight: 500;
  }
  dl {
    display: grid;
    grid-template-columns: 10rem 1fr;
    gap: var(--sp-1) var(--sp-2);
    margin: 0;
    font-size: var(--fs-sm);
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
    color: var(--text);
  }
  .note {
    margin: var(--sp-2) 0 0;
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .actions {
    display: flex;
    gap: var(--sp-2);
    margin-top: var(--sp-3);
  }
</style>
