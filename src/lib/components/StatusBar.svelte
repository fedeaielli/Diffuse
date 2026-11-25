<script lang="ts">
  import { app } from '../stores/app.svelte'

  const projectName = $derived(app.projects.find((p) => p.id === app.projectId)?.name ?? 'No project')
</script>

<footer class="statusbar">
  <span class="path">{projectName}</span>
  <span class="spacer"></span>
  {#if app.indexing}
    <span class="badge">indexing…</span>
  {:else}
    <span class="badge">{app.stats ? 'indexed' : 'no index'}</span>
  {/if}
  <span>{app.files.length} files · {app.stats?.chunks ?? 0} chunks</span>
  <span>e5-small</span>
  <span>0/2k</span>
</footer>

<style>
  .statusbar { display: flex; flex: 0 0 var(--h-statusbar); align-items: center; gap: var(--sp-3); padding: 0 var(--sp-25); background: var(--surface-1); color: var(--muted); font-size: var(--fs-xs); white-space: nowrap; }
  .path { overflow: hidden; text-overflow: ellipsis; }
  .spacer { flex: 1; }
  .badge { display: inline-flex; align-items: center; min-height: 20px; padding: 0 var(--sp-1); border-radius: var(--r-pill); background: var(--surface-2); color: var(--muted); }
</style>
