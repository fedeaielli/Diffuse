<script lang="ts">
  import { getActiveProject, projects } from '../stores/projects.svelte'

  const activeProject = $derived(getActiveProject())
</script>

{#if !activeProject}
  <div class="empty">
    <p class="title">
      {projects.items.length === 0 ? 'No project selected' : 'Pick a project'}
    </p>
    <p class="hint">
      The file tree shows the active project. In a global chat, trees are grouped by
      project.
    </p>
  </div>
{:else}
  <div class="empty">
    <p class="title">{activeProject.name}</p>
    <p class="hint">The tree arrives with the index in M1.</p>
  </div>
{/if}

<style>
  .empty {
    padding: var(--sp-4) var(--sp-3);
    color: var(--muted);
  }
  .title {
    margin: 0 0 var(--sp-1);
    color: var(--text);
    font-size: var(--fs-md);
  }
  .hint {
    margin: 0;
    font-size: var(--fs-sm);
  }
</style>
