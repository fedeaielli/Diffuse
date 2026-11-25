<script lang="ts">
  let input = $state('')
</script>

<section class="chat">
  <header>
    <span class="title">New chat</span>
    <span class="chip">No project</span>
    <span class="chip">qwen3:4b</span>
    <div class="spacer"></div>
    <button class="btn">New chat</button>
  </header>

  <div class="empty">
    <p class="empty-title">Ask your files</p>
    <p class="empty-hint">Add a project to index its files, then ask a question.</p>
  </div>

  <div class="composer">
    <textarea
      bind:value={input}
      placeholder="Ask a question about your project…"
      aria-label="Question"
      rows="2"
    ></textarea>
    <div class="composer-row">
      <span class="hint">Enter to send · Shift+Enter for a new line</span>
      <button class="btn btn-primary" disabled={!input.trim()}>Send</button>
    </div>
  </div>
</section>

<style>
  .chat {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--surface-0);
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    box-sizing: border-box;
    min-height: var(--h-tabbar);
    padding: 0 var(--sp-25);
    border-bottom: 1px solid var(--divider);
    background: var(--surface-1);
  }
  .title {
    font-size: var(--fs-sm);
    font-weight: 500;
  }
  .chip {
    padding: var(--sp-0) var(--sp-2);
    border-radius: var(--r-pill);
    background: var(--surface-2);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .spacer {
    flex: 1;
  }
  .empty {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--sp-2);
    color: var(--muted);
  }
  .empty-title {
    margin: 0;
    color: var(--text);
    font-size: var(--fs-lg);
  }
  .empty-hint {
    margin: 0;
    font-size: var(--fs-sm);
  }
  .composer {
    margin: var(--sp-2);
    padding: var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    background: var(--surface-1);
  }
  textarea {
    display: block;
    box-sizing: border-box;
    width: 100%;
    min-height: 52px;
    padding: var(--sp-2);
    border: 0;
    border-radius: var(--r-md);
    background: var(--surface-0);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    resize: vertical;
  }
  .composer-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-top: var(--sp-2);
  }
  .hint {
    color: var(--muted);
    font-size: var(--fs-xs);
  }
</style>
