<script lang="ts">
  import { ui, type SettingsTab } from '../stores/ui.svelte'
  import { THEMES, applyTheme, applyAccent } from '../utils/themes'
  import { focusTrap } from '../utils/focus'

  const TABS: { id: SettingsTab; label: string }[] = [
    { id: 'appearance', label: 'Appearance' },
    { id: 'models', label: 'Models' },
    { id: 'indexing', label: 'Indexing' },
    { id: 'logs', label: 'Logs' },
    { id: 'account', label: 'Account' },
    { id: 'about', label: 'About' },
  ]

  const ACCENTS = ['#0078d4', '#4ec9b0', '#d7ba7d', '#c586c0', '#f48771']

  function close() {
    ui.settingsOpen = false
  }

  function chooseTheme(id: string) {
    ui.theme = id
    applyTheme(id)
    applyAccent(ui.accent)
  }

  function chooseAccent(color: string) {
    ui.accent = color
    applyAccent(color)
  }

  // ponytail: appearance changes are live but not persisted; settings.json lands in M1.
</script>

<div class="scrim" role="presentation" onclick={close}></div>
<div
  class="dialog"
  role="dialog"
  aria-modal="true"
  aria-label="Settings"
  tabindex="-1"
  use:focusTrap
  onkeydown={(e) => {
    if (e.key === 'Escape') {
      e.stopPropagation()
      close()
    }
  }}
>
  <nav class="rail" aria-label="Settings sections">
    <span class="rail-title">Settings</span>
    {#each TABS as tab (tab.id)}
      <button
        type="button"
        class="tab"
        class:active={ui.settingsTab === tab.id}
        aria-current={ui.settingsTab === tab.id ? 'page' : undefined}
        onclick={() => (ui.settingsTab = tab.id)}
      >
        {tab.label}
      </button>
    {/each}
  </nav>

  <section class="body">
    <header class="head">
      <h2>{TABS.find((tab) => tab.id === ui.settingsTab)?.label}</h2>
      <button type="button" class="icon-btn" aria-label="Close settings" onclick={close}>
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <path d="M4 4l8 8M12 4l-8 8" />
        </svg>
      </button>
    </header>

    <div class="content">
      {#if ui.settingsTab === 'appearance'}
        <div class="group">
          <h3>Theme</h3>
          <div class="row">
            {#each THEMES as theme (theme.id)}
              <button
                type="button"
                class="choice"
                class:active={ui.theme === theme.id}
                aria-pressed={ui.theme === theme.id}
                onclick={() => chooseTheme(theme.id)}
              >
                {theme.label}
              </button>
            {/each}
          </div>
        </div>

        <div class="group">
          <h3>Accent</h3>
          <div class="row">
            {#each ACCENTS as color (color)}
              <button
                type="button"
                class="swatch"
                class:active={ui.accent.toLowerCase() === color}
                style:background={color}
                aria-label={`Accent ${color}`}
                aria-pressed={ui.accent.toLowerCase() === color}
                onclick={() => chooseAccent(color)}
              ></button>
            {/each}
            <input
              type="color"
              value={ui.accent}
              aria-label="Custom accent"
              oninput={(e) => chooseAccent(e.currentTarget.value)}
            />
          </div>
        </div>

        <p class="note">Appearance is not persisted yet. Settings are written from M1.</p>
      {:else if ui.settingsTab === 'models'}
        <p class="note">
          Provider, Base URL, model list and API key fields arrive with the provider client
          in M3. Keys go to the OS keyring, never to a file.
        </p>
      {:else if ui.settingsTab === 'indexing'}
        <p class="note">
          Watcher, debounce, exclusions, chunk size and reindex controls arrive with the
          index in M1.
        </p>
      {:else if ui.settingsTab === 'logs'}
        <p class="note">Log filters and history arrive with the structured log in M5.</p>
      {:else if ui.settingsTab === 'account'}
        <p class="note">
          A local profile only: display name and initials. No account, no cloud, no
          telemetry.
        </p>
      {:else}
        <p class="note">Version 0.1.0 · GPL-3.0-only · Derived from GitPad.</p>
      {/if}
    </div>
  </section>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
    border: 0;
    background: var(--scrim);
    animation: gp-fade-in var(--t-fast) var(--ease-out);
  }
  .dialog {
    position: fixed;
    top: 50%;
    left: 50%;
    z-index: 61;
    display: flex;
    width: min(920px, calc(100vw - 2 * var(--sp-6)));
    height: min(640px, calc(100vh - 2 * var(--sp-6)));
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: var(--r-overlay);
    background: var(--surface-1);
    box-shadow: var(--shadow-2);
    transform: translate(-50%, -50%);
    animation: gp-panel-in var(--t-base) var(--ease-spring);
  }
  .rail {
    display: flex;
    flex: 0 0 200px;
    flex-direction: column;
    gap: var(--sp-0);
    padding: var(--sp-2);
    box-sizing: border-box;
    border-right: 1px solid var(--border);
  }
  .rail-title {
    padding: 0 var(--sp-2) var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-xs);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .tab {
    padding: var(--sp-1) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font-size: var(--fs-md);
    text-align: left;
  }
  .tab:hover {
    background: var(--surface-2);
  }
  .tab.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
  }
  .body {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    background: var(--surface-0);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    box-sizing: border-box;
    flex: 0 0 var(--h-tabbar);
    padding: 0 var(--sp-2);
    border-bottom: 1px solid var(--border);
  }
  .head h2 {
    margin: 0;
    font-size: var(--fs-lg);
    font-weight: 500;
  }
  .head svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
    stroke-linecap: round;
  }
  .content {
    flex: 1;
    overflow: auto;
    padding: var(--sp-4);
  }
  .group + .group {
    margin-top: var(--sp-4);
  }
  h3 {
    margin: 0 0 var(--sp-2);
    color: var(--accent-fg);
    font-size: var(--fs-xs);
    font-weight: 500;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--sp-1);
  }
  .choice {
    padding: 0 var(--sp-3);
    height: 32px;
    border: 1px solid var(--border-strong);
    border-radius: var(--r-md);
    background: var(--surface-2);
    color: var(--text);
    font-size: var(--fs-md);
  }
  .choice:hover {
    border-color: var(--accent);
  }
  .choice.active {
    background: var(--accent);
    color: var(--on-accent);
    border-color: var(--accent);
  }
  .swatch {
    width: 24px;
    height: 24px;
    border: 1px solid var(--border-strong);
    border-radius: 50%;
  }
  .swatch.active {
    outline: 2px solid var(--accent-fg);
    outline-offset: 2px;
  }
  input[type='color'] {
    width: 32px;
    height: 26px;
    padding: 0;
    border: 1px solid var(--border-strong);
    border-radius: var(--r-sm);
    background: transparent;
  }
  .note {
    margin: var(--sp-4) 0 0;
    max-width: 60ch;
    color: var(--muted);
    font-size: var(--fs-md);
    line-height: 1.5;
  }
  @media (max-width: 760px) {
    .rail {
      flex-basis: 140px;
    }
  }
</style>
