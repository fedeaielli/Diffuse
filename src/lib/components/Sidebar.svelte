<script lang="ts">
  import ChatsPanel from './ChatsPanel.svelte'
  import ProjectsPanel from './ProjectsPanel.svelte'
  import FilesPanel from './FilesPanel.svelte'
  import Icon from './Icon.svelte'
  import { ui, toggleSidebar } from '../stores/ui.svelte'

  const TITLES = {
    chats: 'Chats',
    projects: 'Projects',
    files: 'Files',
  } as const
</script>

<aside class="panel">
  <div class="head">
    <span>{TITLES[ui.activeView]}</span>
    <button
      type="button"
      class="icon-btn"
      aria-label="Hide sidebar (Ctrl+B)"
      title="Hide sidebar (Ctrl+B)"
      onclick={toggleSidebar}
    >
      <Icon name="panel-left" size={14} />
    </button>
  </div>
  <div class="scroll">
    {#if ui.activeView === 'chats'}
      <ChatsPanel />
    {:else if ui.activeView === 'projects'}
      <ProjectsPanel />
    {:else}
      <FilesPanel />
    {/if}
  </div>
</aside>

<style>
  .panel {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--surface-1);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--sp-2);
    box-sizing: border-box;
    min-height: var(--h-tabbar);
    padding: 0 var(--sp-25);
    color: var(--muted);
    font-size: var(--fs-xs);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
</style>
