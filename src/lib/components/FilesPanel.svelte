<script lang="ts">
  import ProjectTree from './ProjectTree.svelte'
  import { loadFiles, projects, startIndex } from '../stores/projects.svelte'
  import { indexState } from '../stores/index.svelte'

  let { projectId }: { projectId: number } = $props()

  const files = $derived(projects.files[projectId] ?? [])
  const busy = $derived(indexState.status === 'indexing')

  $effect(() => {
    if (!projects.files[projectId]) void loadFiles(projectId)
  })
</script>

{#if files.length}
  <ProjectTree files={files} {projectId} />
{:else if busy && indexState.projectId === projectId}
  <p class="note">Indexing {indexState.done}/{indexState.total}…</p>
{:else}
  <p class="note">
    No indexed files yet.
    <button type="button" class="link" onclick={() => void startIndex(projectId)}>Index now</button>
  </p>
{/if}

<style>
  .note {
    margin: 0;
    padding: 0 var(--sp-2) var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-sm);
  }
  .link {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--accent-fg);
    font: inherit;
    font-size: inherit;
    cursor: pointer;
  }
</style>
