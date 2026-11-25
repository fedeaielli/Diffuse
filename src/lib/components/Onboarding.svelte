<script lang="ts">
  import ModelsSection from './ModelsSection.svelte'
  import { addProject, projects } from '../stores/projects.svelte'
  import { saveSettingsNow, settings } from '../stores/settings.svelte'
  import { focusTrap } from '../utils/focus'

  async function finish() {
    settings.value.onboarded = true
    await saveSettingsNow()
  }
</script>

<div class="scrim" role="presentation"></div>
<div
  class="dialog"
  role="dialog"
  aria-modal="true"
  aria-labelledby="onboarding-title"
  tabindex="-1"
  use:focusTrap
>
  <header>
    <h2 id="onboarding-title">Welcome to Diffuse</h2>
    <p class="note">
      Everything stays on this machine: the index, the answers and the settings. A model
      provider is the only thing that may leave it.
    </p>
  </header>

  <div class="scroll">
    <section>
      <h3>1. Add a folder</h3>
      <p class="note">Text, Markdown, code and PDFs are indexed; secrets and dot-folders are not.</p>
      {#if projects.items.length === 0}
        <button type="button" class="btn primary" onclick={() => void addProject()}>
          Choose a folder…
        </button>
      {:else}
        <ul class="picked">
          {#each projects.items as project (project.id)}
            <li>{project.name}</li>
          {/each}
        </ul>
        <button type="button" class="btn" onclick={() => void addProject()}>Add another</button>
      {/if}
    </section>

    <section>
      <h3>2. Point at a model</h3>
      <p class="note">
        Any OpenAI-compatible endpoint works: Ollama, llama.cpp, LM Studio or a hosted API.
        Keys are written to the OS keyring and never read back.
      </p>
      <ModelsSection />
    </section>
  </div>

  <footer>
    <button type="button" class="btn" onclick={() => void finish()}>Skip for now</button>
    <button type="button" class="btn primary" onclick={() => void finish()}>
      {projects.items.length ? 'Start asking' : 'Continue without a project'}
    </button>
  </footer>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 90;
    background: var(--scrim);
    animation: gp-fade-in var(--t-base) var(--ease-out);
  }
  .dialog {
    position: fixed;
    top: 50%;
    left: 50%;
    z-index: 91;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    width: min(720px, calc(100vw - 2 * var(--sp-6)));
    max-height: min(720px, calc(100vh - 2 * var(--sp-6)));
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: var(--r-overlay);
    background: var(--surface-1);
    box-shadow: var(--shadow-2);
    transform: translate(-50%, -50%);
    animation: gp-panel-in var(--t-base) var(--ease-spring);
  }
  header {
    padding: var(--sp-4) var(--sp-4) 0;
  }
  h2 {
    margin: 0 0 var(--sp-1);
    font-size: var(--fs-xl);
  }
  h3 {
    margin: 0 0 var(--sp-2);
    color: var(--accent-fg);
    font-size: var(--fs-xs);
    font-weight: 500;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--sp-3) var(--sp-4);
  }
  section {
    padding: var(--sp-3) 0;
    border-top: 1px solid var(--divider);
  }
  section:first-child {
    border-top: 0;
  }
  .note {
    max-width: 62ch;
    margin: 0 0 var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-sm);
    line-height: 1.5;
  }
  .picked {
    margin: 0 0 var(--sp-2);
    padding-left: var(--sp-3);
    font-size: var(--fs-sm);
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: var(--sp-2);
    padding: var(--sp-3) var(--sp-4);
    border-top: 1px solid var(--border);
  }
  .btn {
    padding: var(--sp-1) var(--sp-3);
    border: 1px solid var(--border-strong);
    border-radius: var(--r-md);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    cursor: pointer;
  }
  .btn:hover {
    border-color: var(--accent);
  }
  .btn.primary {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent);
  }
</style>
