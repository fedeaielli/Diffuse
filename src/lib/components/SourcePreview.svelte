<script lang="ts">
  import { closePreview, ui } from '../stores/ui.svelte'
  import { focusTrap } from '../utils/focus'

  const citation = $derived(ui.preview)
</script>

{#if citation}
  <div class="scrim" role="presentation" onclick={closePreview}></div>
  <div
    class="drawer"
    role="dialog"
    aria-modal="true"
    aria-label="Source preview"
    tabindex="-1"
    use:focusTrap
    onkeydown={(event) => {
      if (event.key === 'Escape') {
        event.stopPropagation()
        closePreview()
      }
    }}
  >
    <header class="head">
      <span class="badge" class:inferred={!citation.validated}>
        {citation.validated ? 'Validated citation' : 'Retrieved source'}
      </span>
      <button type="button" class="icon-btn" aria-label="Close preview" onclick={closePreview}>
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <path d="M4 4l8 8M12 4l-8 8" />
        </svg>
      </button>
    </header>
    <h2>{citation.project}</h2>
    <p class="path">{citation.path}:{citation.locator}</p>
    <pre>{citation.text}</pre>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    border: 0;
    background: var(--scrim);
    animation: gp-fade-in var(--t-fast) var(--ease-out);
  }
  .drawer {
    position: fixed;
    top: 0;
    right: 0;
    bottom: 0;
    z-index: 51;
    display: flex;
    flex-direction: column;
    gap: var(--sp-2);
    box-sizing: border-box;
    width: min(34rem, 92vw);
    padding: var(--sp-4);
    border-left: 1px solid var(--border);
    background: var(--surface-1);
    box-shadow: var(--shadow-2);
    animation: slide-in var(--t-base) var(--ease-out);
  }
  @keyframes slide-in {
    from {
      transform: translateX(1.5rem);
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .drawer {
      animation: none;
    }
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--sp-2);
  }
  .badge {
    padding: var(--sp-05) var(--sp-2);
    border-radius: var(--r-pill);
    background: var(--ok-soft);
    color: var(--ok);
    font-size: var(--fs-xs);
  }
  .badge.inferred {
    background: var(--surface-2);
    color: var(--muted);
  }
  h2 {
    margin: 0;
    font-size: var(--fs-lg);
  }
  .path {
    margin: 0;
    color: var(--muted);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-sm);
    overflow-wrap: anywhere;
  }
  pre {
    flex: 1;
    margin: 0;
    overflow: auto;
    padding: var(--sp-3);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-0);
    color: var(--text);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-sm);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .icon-btn {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .icon-btn:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .icon-btn svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
  }
</style>
