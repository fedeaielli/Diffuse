<script lang="ts">
  import { app } from '../stores/app.svelte'
  import { preview, settings } from '../stores/settings.svelte'

  const projectName = $derived(app.projects.find((p) => p.id === app.projectId)?.name ?? 'No project')
  const used = $derived(app.budget?.used ?? 0)
  const budget = $derived(app.budget?.budget ?? preview.data?.budget_tokens ?? 0)
  const model = $derived(settings.value.provider.model || 'no model')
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
  <span>{used}/{budget} tok</span>
  <span class="model">{model}</span>
</footer>

<style>
  .statusbar { display: flex; flex: 0 0 var(--h-statusbar); align-items: center; gap: var(--sp-3); padding: 0 var(--sp-25); background: var(--surface-1); color: var(--muted); font-size: var(--fs-xs); white-space: nowrap; }
  .path { overflow: hidden; text-overflow: ellipsis; }
  .spacer { flex: 1; }
  .badge { display: inline-flex; align-items: center; min-height: 20px; padding: 0 var(--sp-1); border-radius: var(--r-pill); background: var(--surface-2); color: var(--muted); }
  .model { max-width: 180px; overflow: hidden; text-overflow: ellipsis; }
</style>
