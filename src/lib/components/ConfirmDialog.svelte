<script lang="ts">
  let {
    title,
    body,
    confirm = 'Confirm',
    danger = false,
    onconfirm,
    oncancel,
  }: {
    title: string
    body: string
    confirm?: string
    danger?: boolean
    onconfirm: () => void
    oncancel: () => void
  } = $props()

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.stopPropagation()
      oncancel()
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="overlay" role="presentation">
  <button class="backdrop" aria-label="Cancel" onclick={oncancel}></button>
  <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="confirm-title">
    <h2 id="confirm-title">{title}</h2>
    <p>{body}</p>
    <div class="actions">
      <button class="btn btn-ghost" onclick={oncancel}>Cancel</button>
      <button class="btn" class:danger onclick={onconfirm}>{confirm}</button>
    </div>
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 80;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .backdrop {
    position: absolute;
    inset: 0;
    border: 0;
    background: var(--scrim);
  }
  .dialog {
    position: relative;
    width: min(420px, 90vw);
    padding: var(--sp-4);
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    background: var(--surface-3);
    box-shadow: var(--shadow-2);
    animation: gp-panel-in var(--t-spring) var(--ease-spring);
  }
  h2 {
    margin: 0 0 var(--sp-2);
    font-size: var(--fs-lg);
    font-weight: 500;
  }
  p {
    margin: 0 0 var(--sp-4);
    color: var(--muted);
    font-size: var(--fs-sm);
    line-height: 1.5;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--sp-2);
  }
  .btn.danger {
    background: var(--err);
    color: var(--surface-base);
  }
</style>
