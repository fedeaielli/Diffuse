<script lang="ts">
  import { indexState } from '../stores/index.svelte'
  import { getActiveProject, projects } from '../stores/projects.svelte'
  import { settings } from '../stores/settings.svelte'
  import { openSettings } from '../stores/ui.svelte'
  import { tip } from '../utils/tooltip'

  const activeProject = $derived(getActiveProject())
  const provider = $derived(settings.value.provider)
  const embedded = $derived(indexState.modelReady)
  const watcher = $derived(settings.value.indexing.watch)
  let elapsed = $state(0)

  $effect(() => {
    if (indexState.status !== 'indexing') return
    const started = indexState.startedAt ?? Date.now()
    const tick = () => (elapsed = Math.floor((Date.now() - started) / 1000))
    tick()
    const handle = setInterval(tick, 1000)
    return () => clearInterval(handle)
  })

  function clock(seconds: number) {
    return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`
  }
</script>

<footer class="bar">
  <button
    type="button"
    class="item"
    use:tip={'Index status'}
    onclick={() => openSettings('indexing')}
  >
    <span class="dot" class:busy={indexState.status === 'indexing'} class:err={indexState.status === 'error'}></span>
    <span class="label">{indexState.status === 'indexing'
      ? `Indexing ${indexState.done}/${indexState.total}${indexState.startedAt ? ` · ${clock(elapsed)}` : ''}`
      : indexState.status === 'error'
        ? 'Index error'
        : embedded
          ? 'Index ready'
          : 'Index idle'}</span>
  </button>

  <button
    type="button"
    class="item optional"
    use:tip={'Active project'}
    onclick={() => openSettings('indexing')}
  >
    <span class="label">{activeProject?.name ?? (projects.items.length === 0 ? 'No project' : 'No active project')}</span>
  </button>

  <span class="spacer"></span>

  <button type="button" class="item optional" use:tip={'Embedding model'} onclick={() => openSettings('models')}>
    <span class="label">{embedded ? 'e5-small' : 'Model missing'}</span>
  </button>

  <button type="button" class="item model" title={provider.model || 'No model'}
    use:tip={'Provider model'} onclick={() => openSettings('models')}>
    <span>{provider.model || 'No model'}</span>
  </button>

  <button
    type="button"
    class="item"
    use:tip={watcher ? 'Watcher on' : 'Watcher off: changes need a reindex'}
    onclick={() => openSettings('indexing')}
  >
    <span class="dot" class:off={!watcher}></span>
    <span class="label">Watcher {watcher ? 'on' : 'off'}</span>
  </button>
</footer>

<style>
  .bar {
    display: flex;
    flex: 0 0 var(--h-statusbar);
    align-items: stretch;
    gap: var(--sp-0);
    padding: 0 var(--sp-2);
    box-sizing: border-box;
    background: var(--surface-1);
    border-top: 1px solid var(--border);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .item {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    min-width: 0;
    flex-shrink: 1;
    padding: 0 var(--sp-1);
    border: 0;
    border-radius: 0;
    background: transparent;
    color: inherit;
    font-size: inherit;
    white-space: nowrap;
  }
  .item:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .item .label,
  .item.model span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .item.model {
    max-width: min(14rem, 30vw);
  }
  .item.model span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* At 720 px the chat header already names the project and the model settings
     are one click away: those two items only crowd the status strip. */
  @media (max-width: 720px) {
    .item.optional {
      display: none;
    }
  }
  .spacer {
    flex: 1;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ok);
  }
  .dot.off {
    background: var(--disabled);
  }
  .dot.busy {
    background: var(--accent);
    animation: gp-pulse 1.2s var(--ease-out) infinite;
  }
  .dot.err {
    background: var(--err);
  }
  @keyframes gp-pulse {
    50% {
      opacity: 0.35;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .dot.busy {
      animation: none;
    }
  }
</style>
