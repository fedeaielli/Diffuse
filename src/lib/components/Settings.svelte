<script lang="ts">
  import { ui, type SettingsTab } from '../stores/ui.svelte'
  import { THEMES, applyTheme, applyAccent, surfaceForTheme } from '../utils/themes'
  import { contrast } from '../utils/color'
  import { focusTrap } from '../utils/focus'
  import ModelsSection from './ModelsSection.svelte'
  import IndexingSection from './IndexingSection.svelte'
  import AccountSection from './AccountSection.svelte'
  import LogsSection from './LogsSection.svelte'
  import { saveSettingsSoon, settings } from '../stores/settings.svelte'
  import { openExternal } from '../utils/open'
  import Icon, { type IconName } from './Icon.svelte'

  const TABS: { id: SettingsTab; label: string; icon: IconName }[] = [
    { id: 'appearance', label: 'Appearance', icon: 'palette' },
    { id: 'models', label: 'Models', icon: 'cpu' },
    { id: 'indexing', label: 'Indexing', icon: 'database' },
    { id: 'logs', label: 'Logs', icon: 'scroll-text' },
    { id: 'account', label: 'Account', icon: 'user-round' },
    { id: 'about', label: 'About', icon: 'info' },
  ]

  const ACCENTS = [
    '#0078d4',
    '#8b5cf6',
    '#10b981',
    '#f38518',
    '#e5484d',
    '#ec4899',
    '#06b6d4',
    '#d7ba7d',
  ]

  const THEME_PREVIEW: Record<string, { name: string; bg: string; fg: string; accent: string }> = {
    dark: { name: 'Diffuse Dark', bg: '#171513', fg: '#d8d3ca', accent: '#0078d4' },
    vs: { name: 'Light', bg: '#fbf9f4', fg: '#24211d', accent: '#005fb8' },
    'hc-black': { name: 'High contrast', bg: '#000000', fg: '#ffffff', accent: '#f38518' },
  }

  const accentWarning = $derived.by(() => {
    void ui.theme
    return !!ui.accent && (contrast(ui.accent, surfaceForTheme()) ?? 99) < 3
  })

  function close() {
    ui.settingsOpen = false
  }

  function chooseTheme(id: string) {
    ui.theme = id
    applyTheme(id)
    applyAccent(ui.accent)
    settings.value.appearance.theme = id
    saveSettingsSoon()
  }

  function chooseAccent(color: string) {
    ui.accent = color
    applyAccent(color)
    settings.value.appearance.accent = color
    saveSettingsSoon()
  }

  function setAccentHex(event: Event) {
    const input = event.currentTarget as HTMLInputElement
    const value = input.value.trim()
    if (/^#([0-9a-f]{3}|[0-9a-f]{6})$/i.test(value)) chooseAccent(value)
    else input.value = ui.accent
  }

  function setFontSize(value: number) {
    const size = Math.min(32, Math.max(8, Math.round(value) || 16))
    settings.value.appearance.uiFontSize = size
    document.documentElement.style.fontSize = `${size}px`
    saveSettingsSoon()
  }

  function onNavKey(event: KeyboardEvent) {
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return
    event.preventDefault()
    const index = TABS.findIndex((item) => item.id === ui.settingsTab)
    const next =
      event.key === 'Home'
        ? 0
        : event.key === 'End'
          ? TABS.length - 1
          : (index + (event.key === 'ArrowDown' ? 1 : -1) + TABS.length) % TABS.length
    ui.settingsTab = TABS[next].id
    const buttons = (event.currentTarget as HTMLElement).querySelectorAll<HTMLButtonElement>(
      '[role="tab"]',
    )
    buttons[next]?.focus()
  }
</script>

<div class="overlay" role="presentation">
  <button class="backdrop" aria-label="Close settings" onclick={close}></button>
  <div
    class="modal"
    role="dialog"
    aria-modal="true"
    aria-label="Settings"
    tabindex="-1"
    use:focusTrap={'[role="tab"][aria-selected="true"]'}
    onkeydown={(event) => {
      if (event.key === 'Escape') {
        event.stopPropagation()
        close()
      }
    }}
  >
    <header>
      <h2>Settings</h2>
      <button type="button" class="icon-btn close" aria-label="Close settings" onclick={close}>
        <Icon name="x" size={16} />
      </button>
    </header>

    <div class="layout">
      <div
        class="rail"
        role="tablist"
        aria-orientation="vertical"
        aria-label="Settings sections"
        tabindex="-1"
        onkeydown={onNavKey}
      >
        {#each TABS as tab (tab.id)}
          <button
            type="button"
            role="tab"
            id="settings-tab-{tab.id}"
            aria-controls="settings-panel"
            class="tab"
            class:active={ui.settingsTab === tab.id}
            aria-selected={ui.settingsTab === tab.id}
            tabindex={ui.settingsTab === tab.id ? 0 : -1}
            onclick={() => (ui.settingsTab = tab.id)}
          >
            <Icon name={tab.icon} size="1em" />
            <span>{tab.label}</span>
          </button>
        {/each}
      </div>

      <div
        class="body"
        class:logs={ui.settingsTab === 'logs'}
        id="settings-panel"
        role="tabpanel"
        aria-labelledby="settings-tab-{ui.settingsTab}"
      >
        {#if ui.settingsTab === 'appearance'}
          <section class="section">
            <h3>Appearance</h3>
            <div class="field stacked">
              <span>Theme</span>
              <div class="themes" role="radiogroup" aria-label="Theme">
                {#each THEMES as theme (theme.id)}
                  {@const preview = THEME_PREVIEW[theme.id]}
                  <label class="theme-card" class:active={ui.theme === theme.id}>
                    <input
                      type="radio"
                      name="theme"
                      value={theme.id}
                      checked={ui.theme === theme.id}
                      onchange={() => chooseTheme(theme.id)}
                    />
                    <span
                      class="preview"
                      aria-hidden="true"
                      style="--p-bg: {preview?.bg}; --p-fg: {preview?.fg}; --p-accent: {preview?.accent}"
                    >
                      <span class="bar title"></span>
                      <span class="bar line"></span>
                      <span class="bar accent"></span>
                    </span>
                    <span class="name">{preview?.name ?? theme.label}</span>
                  </label>
                {/each}
              </div>
            </div>
            <div class="field">
              <span>Accent color</span>
              <div class="accent-picker">
                {#each ACCENTS as color (color)}
                  <button
                    type="button"
                    class="swatch"
                    class:active={ui.accent === color}
                    style="--swatch-color: {color}"
                    aria-label="Accent {color}"
                    aria-pressed={ui.accent === color}
                    onclick={() => chooseAccent(color)}
                  ></button>
                {/each}
                <input
                  type="text"
                  class="hex-input"
                  value={ui.accent}
                  placeholder="#0078d4"
                  aria-label="Accent hex value"
                  onchange={setAccentHex}
                />
                {#if ui.accent}
                  <button type="button" class="reset-accent" onclick={() => chooseAccent('')}
                    >Reset</button
                  >
                {/if}
                {#if accentWarning}
                  <span class="accent-warn">Low contrast with panel background</span>
                {/if}
              </div>
            </div>
          </section>

          <section class="section">
            <h3>Text size</h3>
            <label class="field">
              <span>Interface font size</span>
              <div class="inline">
                <input
                  type="range"
                  min="8"
                  max="32"
                  step="1"
                  value={settings.value.appearance.uiFontSize}
                  oninput={(event) => setFontSize(event.currentTarget.valueAsNumber)}
                />
                <span class="value">{settings.value.appearance.uiFontSize}px</span>
              </div>
            </label>
          </section>
        {:else if ui.settingsTab === 'models'}
          <ModelsSection />
        {:else if ui.settingsTab === 'indexing'}
          <IndexingSection />
        {:else if ui.settingsTab === 'logs'}
          <LogsSection />
        {:else if ui.settingsTab === 'account'}
          <AccountSection />
        {:else}
          <section class="section">
            <h3>Diffuse 0.1.0</h3>
            <p class="note">
              A local-first RAG desktop app: your files are indexed on this machine and
              only the question and the sources it needs leave it, toward the provider you
              chose.
            </p>
            <p class="note">GPL-3.0-only. UI derived from GitPad at commit 327f105.</p>
          </section>
          <section class="section">
            <h3>Credits</h3>
            <ul class="credits">
              <li>GitPad — design system and UI components (GPL-3.0)</li>
              <li>multilingual-e5-small — local embeddings, MIT</li>
              <li>fastembed + ONNX Runtime — embedding runtime, Apache-2.0 / MIT</li>
              <li>PDFium — PDF text extraction, BSD-3-Clause</li>
            </ul>
            <div class="row">
              <button
                type="button"
                class="btn"
                onclick={() => openExternal('https://github.com/fedeaielli/diffuse')}
              >
                Source code
              </button>
              <button
                type="button"
                class="btn"
                onclick={() => openExternal('https://huggingface.co/intfloat/multilingual-e5-small')}
              >
                Embedding model
              </button>
            </div>
            <p class="note">Check for updates is disabled: releases are installed manually.</p>
          </section>
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: flex;
    align-items: center;
    justify-content: center;
    animation: gp-fade-in var(--t-base) var(--ease-out);
  }
  .backdrop {
    position: absolute;
    inset: 0;
    border: 0;
    background: var(--scrim);
  }
  .modal {
    position: relative;
    display: flex;
    flex-direction: column;
    width: min(960px, 94vw);
    height: min(660px, 90vh);
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: var(--r-overlay);
    background: var(--surface-1);
    box-shadow: var(--shadow-2);
    animation: gp-panel-in var(--t-spring) var(--ease-spring);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--sp-3) var(--sp-4);
    border-radius: var(--r-overlay) var(--r-overlay) 0 0;
    background: var(--surface-1);
  }
  h2 {
    margin: 0;
    color: var(--text);
    font-size: var(--fs-lg);
    font-weight: 600;
  }
  .close {
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
    font-size: var(--fs-xl);
    cursor: pointer;
  }
  .close:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .layout {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  .rail {
    display: flex;
    flex: 0 0 200px;
    flex-direction: column;
    gap: var(--sp-0);
    overflow-y: auto;
    padding: var(--sp-2);
    border-right: 1px solid var(--divider);
    background: var(--surface-1);
  }
  .tab {
    display: flex;
    flex: 0 0 56px;
    align-items: center;
    gap: var(--sp-25);
    width: 100%;
    padding: 0 var(--sp-3);
    border: none;
    border-radius: var(--r-md);
    background: transparent;
    color: var(--muted);
    font-size: var(--fs-lg);
    font-weight: 500;
    text-align: left;
    cursor: pointer;
  }
  .tab :global(svg) {
    flex: 0 0 auto;
  }
  .tab span {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .tab:hover {
    background: color-mix(in srgb, var(--surface-2) 55%, transparent);
    color: var(--text);
  }
  .tab.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--text);
  }
  .tab.active :global(svg) {
    color: var(--accent-fg);
  }
  .body {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--sp-4);
    min-width: 0;
    overflow-y: auto;
    padding: var(--sp-4) var(--sp-6) var(--sp-6);
    background: var(--surface-0);
    font-size: var(--fs-lg);
  }
  .body.logs {
    overflow: hidden;
  }
  .field {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--sp-4);
    min-height: 32px;
    --select-max: 340px;
  }
  .field > :last-child {
    justify-self: end;
  }
  .field.stacked {
    grid-template-columns: minmax(0, 1fr);
    align-items: start;
    gap: var(--sp-2);
  }
  .field.stacked > :last-child {
    justify-self: stretch;
  }
  .field > span:first-child {
    color: var(--muted);
  }
  .section {
    display: flex;
    flex-direction: column;
    gap: var(--sp-3);
    width: 100%;
  }
  .section > h3 {
    margin: 0;
    color: var(--accent-fg);
    font-size: var(--fs-sm);
    font-weight: 500;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .section + .section {
    padding-top: var(--sp-3);
    border-top: 1px solid var(--divider);
  }
  input[type='range'] {
    accent-color: var(--accent);
  }
  .inline {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--sp-25);
  }
  .inline input[type='range'] {
    flex: 1;
    max-width: 320px;
  }
  .value {
    min-width: 44px;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--sp-1);
  }
  .btn {
    height: 32px;
    padding: 0 var(--sp-3);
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
  .credits {
    margin: 0 0 var(--sp-2);
    padding-left: var(--sp-3);
    color: var(--text);
    font-size: var(--fs-sm);
    line-height: 1.6;
  }
  .themes {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 13rem), 1fr));
    gap: var(--sp-2);
  }
  .theme-card {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    min-width: 0;
    padding: var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-1);
    cursor: pointer;
  }
  .theme-card:hover {
    border-color: var(--border-strong);
  }
  .theme-card.active {
    border-color: var(--accent-fg);
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
  }
  .theme-card:focus-within {
    outline: var(--focus-ring);
    outline-offset: 2px;
  }
  .theme-card input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
    pointer-events: none;
  }
  .preview {
    display: flex;
    flex: 0 0 auto;
    flex-direction: column;
    justify-content: center;
    gap: 3px;
    width: 56px;
    height: 36px;
    padding: 0 var(--sp-2);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    background: var(--p-bg);
  }
  .bar {
    height: 3px;
    border-radius: var(--sp-0);
    background: var(--p-fg);
  }
  .bar.title {
    width: 24px;
  }
  .bar.line {
    width: 34px;
    opacity: 0.55;
  }
  .bar.accent {
    width: 18px;
    background: var(--p-accent);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .accent-picker {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--sp-2);
    max-width: 100%;
  }
  .swatch {
    width: 24px;
    height: 24px;
    margin: var(--sp-0) 0;
    padding: 0;
    border: 1px solid var(--border-strong);
    border-radius: var(--r-md);
    background: var(--swatch-color);
    cursor: pointer;
  }
  .swatch.active,
  .swatch:focus-visible {
    border-color: var(--text);
    box-shadow: 0 0 0 2px var(--accent-fg);
    outline: none;
  }
  .hex-input {
    width: 80px;
    font-family: monospace;
    font-size: var(--fs-sm);
  }
  .reset-accent {
    padding: 0;
    border: none;
    background: none;
    color: var(--muted);
    font-size: var(--fs-xs);
    text-decoration: underline;
    cursor: pointer;
  }
  .reset-accent:hover {
    color: var(--text);
  }
  .accent-warn {
    flex-basis: 100%;
    color: var(--warn);
    font-size: var(--fs-xs);
  }
  .note {
    margin: var(--sp-3) 0 0;
    max-width: 60ch;
    color: var(--muted);
    font-size: var(--fs-md);
    line-height: 1.5;
  }
  /* A narrow window turns the section list into a strip: the body needs the
     width more than the labels do, and a 32 px font must not clip them. */
  @media (max-width: 900px) {
    .layout {
      flex-direction: column;
    }
    .rail {
      flex: 0 0 auto;
      flex-direction: row;
      overflow-x: auto;
      overflow-y: hidden;
      padding: var(--sp-1);
      border-right: 0;
      border-bottom: 1px solid var(--divider);
    }
    .tab {
      flex: 0 0 auto;
      width: auto;
      padding: 0 var(--sp-2);
    }
  }
</style>
