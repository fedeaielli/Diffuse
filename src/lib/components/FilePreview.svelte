<script lang="ts">
  import { invoke } from '@tauri-apps/api/core'
  import { askAboutFile } from '../stores/chats.svelte'
  import { closeFilePreview, ui } from '../stores/ui.svelte'
  import { pushToast } from '../stores/toasts.svelte'
  import { focusTrap } from '../utils/focus'

  interface Preview {
    path: string
    kind: string
    text: string
    truncated: boolean
  }

  const target = $derived(ui.filePreview)
  let preview = $state<Preview | null>(null)
  let error = $state('')
  let loading = $state(false)

  $effect(() => {
    const current = target
    preview = null
    error = ''
    if (!current) return
    loading = true
    void invoke<Preview>('file_preview', { projectId: current.projectId, relPath: current.relPath })
      .then((result) => {
        if (ui.filePreview === current) preview = result
      })
      .catch((problem) => {
        if (ui.filePreview === current) error = String(problem)
      })
      .finally(() => (loading = false))
  })

  async function ask() {
    if (!target) return
    const current = target
    closeFilePreview()
    await askAboutFile(current.projectId, current.relPath)
  }

  async function openExternal() {
    if (!target) return
    try {
      await invoke('file_open', { projectId: target.projectId, relPath: target.relPath })
    } catch (problem) {
      pushToast(String(problem), 'error', 'app')
    }
  }
</script>

{#if target}
  <div class="scrim" role="presentation" onclick={closeFilePreview}></div>
  <div
    class="drawer"
    role="dialog"
    aria-modal="true"
    aria-label="File preview"
    tabindex="-1"
    use:focusTrap
    onkeydown={(event) => {
      if (event.key === 'Escape') {
        event.stopPropagation()
        closeFilePreview()
      }
    }}
  >
    <header class="head">
      <span class="path">{target.relPath}</span>
      <button type="button" class="icon-btn" aria-label="Close preview" onclick={closeFilePreview}>
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <path d="M4 4l8 8M12 4l-8 8" />
        </svg>
      </button>
    </header>

    <pre>{loading ? 'Loading…' : error ? error : (preview?.text || 'No extractable text.')}</pre>
    {#if preview?.truncated}
      <p class="note">Preview cut at 256 KB. The whole file is still indexed.</p>
    {/if}

    <footer class="actions">
      <button type="button" class="btn" onclick={() => void ask()}>Ask about this file</button>
      <button type="button" class="btn" onclick={() => void openExternal()}>Open externally</button>
    </footer>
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
    width: min(40rem, 92vw);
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
  .path {
    overflow: hidden;
    color: var(--muted);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-sm);
    white-space: nowrap;
    text-overflow: ellipsis;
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
    line-height: 1.5;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .note {
    margin: 0;
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .actions {
    display: flex;
    gap: var(--sp-2);
  }
  .btn {
    padding: var(--sp-1) var(--sp-3);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
    cursor: pointer;
  }
  .btn:hover {
    border-color: var(--accent);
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
