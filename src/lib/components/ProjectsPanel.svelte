<script lang="ts">
  import { projects } from '../stores/projects.svelte'
</script>

{#if projects.items.length === 0}
  <div class="empty">
    <p class="title">No projects yet</p>
    <p class="hint">A project is a folder you add to the index.</p>
  </div>
{:else}
  <ul class="list">
    {#each projects.items as project (project.id)}
      <li>
        <button
          type="button"
          class="row"
          class:active={projects.activeId === project.id}
          onclick={() => (projects.activeId = project.id)}
        >
          <span class="name">{project.name}</span>
          <span class="state">{project.status}</span>
        </button>
      </li>
    {/each}
  </ul>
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
  .list {
    margin: 0;
    padding: var(--sp-1);
    list-style: none;
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    width: 100%;
    padding: var(--sp-1) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font-size: var(--fs-md);
    text-align: left;
  }
  .row:hover {
    background: var(--surface-2);
  }
  .row.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
  }
  .name {
    flex: 1;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .state {
    color: var(--muted);
    font-size: var(--fs-xs);
  }
</style>
