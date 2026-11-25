<script lang="ts">
  import { ui } from '../stores/ui.svelte'
  import { app, addProject, selectProject } from '../stores/app.svelte'
  import { tip } from '../utils/tooltip'
</script>

<aside class="panel">
  <div class="head">
    <span>
      {ui.activeView === 'chats' ? 'Chats' : ui.activeView === 'projects' ? 'Projects' : 'Explorer'}
    </span>
    <div class="actions">
      {#if ui.activeView === 'chats'}
        <button class="icon-btn" use:tip={'New chat'} aria-label="New chat" onclick={() => (app.messages = [])}>+</button>
      {:else if ui.activeView === 'projects'}
        <button class="icon-btn" use:tip={'Add project'} aria-label="Add project" onclick={() => void addProject()}>+</button>
      {:else}
        <button class="icon-btn" use:tip={'Refresh'} aria-label="Refresh" onclick={() => void selectProject(app.projectId)}>↻</button>
      {/if}
      <button class="icon-btn" use:tip={'Options'} aria-label="Options">···</button>
    </div>
  </div>
  <div class="scroll">
    {#if ui.activeView === 'chats'}
      <p class="group">Today</p>
      <button class="row active"><span>Notes on invoicing</span><small>2 min ago</small></button>
      <button class="row"><span>RAG context for small models</span><small>1 h ago</small></button>
      <p class="group">Previous 7 days</p>
      <button class="row"><span>Where is the webhook config?</span><small>3 d ago</small></button>
    {:else if ui.activeView === 'projects'}
      {#each app.projects as project (project.id)}
        <button
          class="row"
          class:active={app.projectId === project.id}
          onclick={() => void selectProject(project.id)}
        >
          <span>{project.name}</span>
          <small>{project.path}</small>
        </button>
      {/each}
      {#if app.projects.length === 0}
        <p class="empty">Add a folder to start indexing.</p>
      {/if}
    {:else}
      <p class="group">Files</p>
      {#each app.files as file (file.rel_path)}
        <button class="row">
          <span>{file.rel_path}</span>
          <small class:bad={file.status === 'error'}>{file.status}{file.chunks ? ` · ${file.chunks}` : ''}</small>
        </button>
      {/each}
      {#if app.files.length === 0}
        <p class="empty">No indexable files yet. Add a project and start indexing.</p>
      {/if}
    {/if}
  </div>
</aside>

<style>
  .panel { display: flex; flex: 1 1 auto; flex-direction: column; min-width: 0; min-height: 0; background: var(--surface-1); }
  .head { display: flex; align-items: center; justify-content: space-between; box-sizing: border-box; min-height: var(--h-tabbar); padding: 0 var(--sp-25); border-bottom: 1px solid var(--divider); color: var(--muted); font-size: var(--fs-xs); letter-spacing: 0.06em; text-transform: uppercase; }
  .actions { display: flex; gap: var(--sp-05); }
  .scroll { flex: 1; min-height: 0; overflow: auto; padding: var(--sp-1) var(--sp-05); }
  .group { margin: var(--sp-3) var(--sp-2) var(--sp-1); color: var(--accent-fg); font-size: var(--fs-xs); letter-spacing: 0.08em; text-transform: uppercase; }
  .row { display: flex; flex-direction: column; gap: var(--sp-0); width: 100%; padding: var(--sp-1) var(--sp-2); border-radius: var(--r-sm); background: transparent; color: var(--text); font-size: var(--fs-sm); text-align: left; }
  .row:hover { background: var(--surface-2); }
  .row.active { background: color-mix(in srgb, var(--accent) 12%, var(--surface-1)); color: var(--text); }
  .row small { overflow: hidden; color: var(--muted); font-size: var(--fs-xs); text-overflow: ellipsis; white-space: nowrap; }
  .row small.bad { color: var(--warn); }
  .empty { margin: var(--sp-3) var(--sp-2); color: var(--muted); font-size: var(--fs-sm); }
</style>
