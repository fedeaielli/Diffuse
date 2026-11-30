<script lang="ts">
  import { chats, isStreaming, sendQuestion, stopStreaming } from '../stores/chats.svelte'

  let text = $state('')
  let box: HTMLTextAreaElement | null = $state(null)

  const streaming = $derived(chats.activeId !== null && isStreaming(chats.activeId))

  function submit() {
    if (streaming || !text.trim()) return
    void sendQuestion(text)
    text = ''
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
      event.preventDefault()
      submit()
    }
  }
</script>

<footer class="composer">
  <textarea
    bind:this={box}
    bind:value={text}
    rows="2"
    aria-label="Message"
    placeholder={streaming ? 'Answering…' : 'Ask your files (Enter to send, Shift+Enter for a new line)'}
    onkeydown={onKeydown}
  ></textarea>
  {#if streaming}
    <button type="button" class="btn" onclick={() => void stopStreaming()}>Stop</button>
  {:else}
    <button type="button" class="btn primary" disabled={!text.trim()} onclick={submit}>Send</button>
  {/if}
</footer>

<style>
  .composer {
    display: flex;
    align-items: flex-end;
    gap: var(--sp-2);
    box-sizing: border-box;
    max-width: 46rem;
    margin: 0 auto;
    padding: var(--sp-2);
    width: 100%;
  }
  textarea {
    flex: 1;
    box-sizing: border-box;
    min-height: 2.6rem;
    max-height: 10rem;
    padding: var(--sp-2) var(--sp-3);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-1);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    line-height: 1.4;
    resize: vertical;
  }
  textarea:focus-visible {
    outline: var(--focus-ring);
    outline-offset: 1px;
  }
  .btn {
    padding: var(--sp-2) var(--sp-3);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    cursor: pointer;
  }
  .btn.primary {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent);
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
