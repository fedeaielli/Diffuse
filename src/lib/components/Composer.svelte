<script lang="ts">
  // Derived from GitPad (GPL-3.0), commit 327f105.
  import Icon from './Icon.svelte'
  import { chats, getActiveChat, isStreaming, regenerate, sendQuestion, stopStreaming } from '../stores/chats.svelte'
  import { settings } from '../stores/settings.svelte'

  let text = $state('')
  let box: HTMLTextAreaElement | null = $state(null)

  const streaming = $derived(chats.activeId !== null && isStreaming(chats.activeId))
  const chat = $derived(getActiveChat())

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
    placeholder="How can I help you today?"
    onkeydown={onKeydown}
  ></textarea>
  <div class="actions">
    <button type="button" class="icon-btn" aria-label="Regenerate answer" title="Regenerate"
      onclick={() => void regenerate()} disabled={!chat || !chats.messages.length || streaming}>
      <Icon name="rotate-ccw" size={15} />
    </button>
    <span class="spacer"></span>
    <span class="model">{settings.value.provider.model || 'No model'}</span>
    {#if streaming}
      <button type="button" class="send stop" aria-label="Stop" title="Stop" onclick={() => void stopStreaming()}>
        <Icon name="circle-x" size={18} />
      </button>
    {:else}
      <button type="button" class="send" aria-label="Send" title="Send" disabled={!text.trim()} onclick={submit}>
        <Icon name="send" size={18} />
      </button>
    {/if}
  </div>
</footer>

<style>
  .composer {
    box-sizing: border-box;
    max-width: 46rem;
    margin: 0 auto var(--sp-3);
    padding: var(--sp-2) var(--sp-2) var(--sp-1);
    width: calc(100% - 2 * var(--sp-4));
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    background: color-mix(in srgb, var(--surface-1) 60%, var(--surface-0));
    box-shadow: var(--shadow-1);
  }
  .composer:focus-within {
    outline: var(--focus-ring);
    outline-offset: -2px;
  }
  textarea {
    display: block;
    box-sizing: border-box;
    width: 100%;
    min-height: 2.6rem;
    max-height: 10rem;
    padding: var(--sp-1) var(--sp-2);
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    line-height: 1.4;
    resize: none;
  }
  textarea::placeholder {
    color: var(--muted);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
  }
  .spacer {
    flex: 1;
  }
  .model {
    max-width: 14rem;
    overflow: hidden;
    color: var(--muted);
    font-size: var(--fs-xs);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .send {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: var(--r-pill);
    background: var(--accent);
    color: var(--on-accent);
    cursor: pointer;
  }
  .send.stop {
    background: var(--surface-3);
    color: var(--text);
  }
  .send:disabled {
    opacity: 0.45;
    cursor: default;
  }
</style>
