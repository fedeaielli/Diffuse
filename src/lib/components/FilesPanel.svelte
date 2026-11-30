<script lang="ts">
  import ProjectTree from './ProjectTree.svelte'
  import { getActiveChat } from '../stores/chats.svelte'
  import {
    addProject,
    getActiveProject,
    loadFiles,
    projects,
    startIndex,
  } from '../stores/projects.svelte'
  import { indexState } from '../stores/index.svelte'
  import Icon from './Icon.svelte'

  const activeChat = $derived(getActiveChat())
  const activeProject = $derived(getActiveProject())

  // A global chat spans every project, so its tree is grouped by project;
  // a project chat shows only that project.
  const groups = $derived(
    activeChat && activeChat.projectId === null ? projects.items : activeProject ? [activeProject] : [],
  )

  $effect(() => {
    for (const project of groups) {
      if (!projects.files[project.id]) void loadFiles(project.id)
    }
  })

  const busy = $derived(indexState.status === 'indexing')
</script>

<p class="date group">Files</p>
{#if projects.items.length === 0}
  <div class="empty">
    <p class="title">No projects yet</p>
    <p class="hint">Add a folder to index its text, Markdown, code and PDFs.</p>
    <button type="button" class="btn" onclick={() => void addProject()}>Add project</button>
  </div>
{:else}
  {#each groups as project (project.id)}
    <section>
      <header class="head">
        <span class="name" title={project.path}>{project.name}</span>
        <button
          type="button"
          class="icon-btn"
          aria-label={`Reindex ${project.name}`}
          title="Reindex"
          disabled={busy}
          onclick={() => void startIndex(project.id)}
        >
          <Icon name="refresh-cw" size={13} />
        </button>
      </header>
      {#if projects.files[project.id]?.length}
        <ProjectTree files={projects.files[project.id]} projectId={project.id} />
      {:else if busy && indexState.projectId === project.id}
        <p class="note">Indexing {indexState.done}/{indexState.total}…</p>
      {:else}
        <p class="note">
          No indexed files yet.
          <button type="button" class="link" onclick={() => void startIndex(project.id)}>
            Index now
          </button>
        </p>
      {/if}
    </section>
  {/each}
{/if}

<style>
  .date {
    margin: var(--sp-2) var(--sp-2) var(--sp-1);
    color: var(--muted);
    font-size: var(--fs-2xs);
    font-weight: 500;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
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
    margin: 0 0 var(--sp-3);
    font-size: var(--fs-sm);
  }
  section + section {
    border-top: 1px solid var(--divider);
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    padding: var(--sp-1) var(--sp-2);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--muted);
    font-size: var(--fs-xs);
    letter-spacing: 0.05em;
    text-transform: uppercase;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .note {
    margin: 0;
    padding: 0 var(--sp-2) var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-sm);
  }
  .btn,
  .link,
  .icon-btn {
    font: inherit;
    cursor: pointer;
  }
  .btn {
    padding: var(--sp-1) var(--sp-3);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    background: var(--surface-2);
    color: var(--text);
    font-size: var(--fs-sm);
  }
  .btn:hover {
    border-color: var(--accent);
  }
  .link {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--accent-fg);
    font-size: inherit;
  }
  .icon-btn {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    padding: 0;
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
  }
  .icon-btn:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
  }
  .icon-btn:disabled {
    opacity: 0.4;
  }
</style>
