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

  const TABS: { id: SettingsTab; label: string; icon: string; box?: string }[] = [
    {
      id: 'appearance',
      label: 'Appearance',
      icon: 'M8.00101 1C4.13401 1 1.00101 3.8 1.00101 7.667C1.00101 8.956 2.04501 10 3.33401 10C4.75101 10 4.72101 9 6.00001 9C6.64401 9 7.00001 9.606 7.00001 10.25V11.5C7.00001 13.433 8.56701 15 10.5 15C13.653 15 14.999 11.215 14.999 8C14.999 4.134 11.866 1 8.00001 1H8.00101ZM10.5 14C9.12201 14 8.00001 12.878 8.00001 11.5V10.25C8.00001 8.967 7.14001 8 6.00001 8C5.04001 8 4.49801 8.412 4.13901 8.685C3.85401 8.902 3.72401 9 3.33401 9C2.59901 9 2.00101 8.402 2.00101 7.667C2.00101 4.436 4.58001 2 8.00101 2C11.309 2 14 4.692 14 8C14 10.412 13.068 14 10.501 14H10.5ZM12 11C12 11.552 11.552 12 11 12C10.448 12 10 11.552 10 11C10 10.448 10.448 10 11 10C11.552 10 12 10.448 12 11ZM13 8C13 8.552 12.552 9 12 9C11.448 9 11 8.552 11 8C11 7.448 11.448 7 12 7C12.552 7 13 7.448 13 8ZM6.00001 5C6.00001 5.552 5.55201 6 5.00001 6C4.44801 6 4.00001 5.552 4.00001 5C4.00001 4.448 4.44801 4 5.00001 4C5.55201 4 6.00001 4.448 6.00001 5ZM10 5C10 4.448 10.448 4 11 4C11.552 4 12 4.448 12 5C12 5.552 11.552 6 11 6C10.448 6 10 5.552 10 5ZM9.00001 4C9.00001 4.552 8.55201 5 8.00001 5C7.44801 5 7.00001 4.552 7.00001 4C7.00001 3.448 7.44801 3 8.00001 3C8.55201 3 9.00001 3.448 9.00001 4Z',
    },
    {
      id: 'models',
      label: 'Models',
      icon: 'M5 1v1H3a1 1 0 0 0-1 1v2H1v2h1v2a1 1 0 0 0 1 1h2v2h2v-2h1v2h2v-2h1v2h2v-2h1a1 1 0 0 0 1-1V8h2V6h-2V4a1 1 0 0 0-1-1h-2V1H9v2H7V1H5Zm0 4h6v6H5V5Z',
    },
    {
      id: 'indexing',
      label: 'Indexing',
      icon: 'M8 1C5 1 3 1.8 3 3v10c0 1.2 2 2 5 2s5-.8 5-2V3c0-1.2-2-2-5-2Zm0 1c2.5 0 4 .6 4 1s-1.5 1-4 1-4-.6-4-1 1.5-1 4-1Zm4 4c0 .4-1.5 1-4 1s-4-.6-4-1V4.4c.9.5 2.3.6 4 .6s3.1-.1 4-.6V6Zm0 3c0 .4-1.5 1-4 1s-4-.6-4-1V7.4c.9.5 2.3.6 4 .6s3.1-.1 4-.6V9Zm0 3c0 .4-1.5 1-4 1s-4-.6-4-1v-1.6c.9.5 2.3.6 4 .6s3.1-.1 4-.6V12Z',
    },
    {
      id: 'logs',
      label: 'Logs',
      box: '0 0 24 25',
      icon: 'M8.25 8.06775C7.836 8.06775 7.5 8.40375 7.5 8.81775C7.5 9.23175 7.836 9.56775 8.25 9.56775H15.75C16.164 9.56775 16.5 9.23175 16.5 8.81775C16.5 8.40375 16.164 8.06775 15.75 8.06775H8.25ZM7.5 13.3177C7.5 12.9037 7.836 12.5677 8.25 12.5677H15.75C16.164 12.5677 16.5 12.9037 16.5 13.3177C16.5 13.7317 16.164 14.0677 15.75 14.0677H8.25C7.836 14.0677 7.5 13.7317 7.5 13.3177ZM8.25 17.0677C7.836 17.0677 7.5 17.4037 7.5 17.8177C7.5 18.2317 7.836 18.5677 8.25 18.5677H11.25C11.664 18.5677 12 18.2317 12 17.8177C12 17.4037 11.664 17.0677 11.25 17.0677H8.25ZM6.75 0.567749C6.336 0.567749 6 0.903749 6 1.31775V2.06775H5.25C4.007 2.06775 3 3.07475 3 4.31775V22.3177C3 23.5607 4.007 24.5677 5.25 24.5677H14.25C14.449 24.5677 14.64 24.4888 14.78 24.3477L20.78 18.3477C20.921 18.2067 21 18.0167 21 17.8177V4.31775C21 3.07475 19.993 2.06775 18.75 2.06775H18V1.31775C18 0.903749 17.664 0.567749 17.25 0.567749C16.836 0.567749 16.5 0.903749 16.5 1.31775V2.06775H12.75V1.31775C12.75 0.903749 12.414 0.567749 12 0.567749C11.586 0.567749 11.25 0.903749 11.25 1.31775V2.06775H7.5V1.31775C7.5 0.903749 7.164 0.567749 6.75 0.567749ZM18.75 3.56775C19.164 3.56775 19.5 3.90375 19.5 4.31775V17.0677H15.75C14.507 17.0677 13.5 18.0747 13.5 19.3177V23.0677H5.25C4.836 23.0677 4.5 22.7317 4.5 22.3177V4.31775C4.5 3.90375 4.836 3.56775 5.25 3.56775H18.75ZM18.439 18.5677L15 22.0067V19.3177C15 18.9037 15.336 18.5677 15.75 18.5677H18.439Z',
    },
    {
      id: 'account',
      label: 'Account',
      icon: 'M6 5C6 3.89543 6.89543 3 8 3C9.10457 3 10 3.89543 10 5C10 6.10457 9.10457 7 8 7C6.89543 7 6 6.10457 6 5ZM5.49998 8L10.5 8C11.3284 8 12 8.67157 12 9.5C12 10.6161 11.541 11.5103 10.7879 12.1148C10.0466 12.7098 9.05308 13 8 13C6.94692 13 5.95342 12.7098 5.21215 12.1148C4.45897 11.5103 4 10.6161 4 9.5C4 8.67161 4.67156 8 5.49998 8ZM8 0C3.58172 0 0 3.58172 0 8C0 12.4183 3.58172 16 8 16C12.4183 16 16 12.4183 16 8C16 3.58172 12.4183 0 8 0ZM1 8C1 4.13401 4.13401 1 8 1C11.866 1 15 4.13401 15 8C15 11.866 11.866 15 8 15C4.13401 15 1 11.866 1 8Z',
    },
    {
      id: 'about',
      label: 'About',
      icon: 'M8.49902 7.49998C8.49902 7.22384 8.27517 6.99998 7.99902 6.99998C7.72288 6.99998 7.49902 7.22384 7.49902 7.49998V10.5C7.49902 10.7761 7.72288 11 7.99902 11C8.27517 11 8.49902 10.7761 8.49902 10.5V7.49998ZM8.74807 5.50001C8.74807 5.91369 8.41271 6.24905 7.99903 6.24905C7.58535 6.24905 7.25 5.91369 7.25 5.50001C7.25 5.08633 7.58535 4.75098 7.99903 4.75098C8.41271 4.75098 8.74807 5.08633 8.74807 5.50001ZM8 1C4.13401 1 1 4.13401 1 8C1 11.866 4.13401 15 8 15C11.866 15 15 11.866 15 8C15 4.13401 11.866 1 8 1ZM2 8C2 4.68629 4.68629 2 8 2C11.3137 2 14 4.68629 14 8C14 11.3137 11.3137 14 8 14C4.68629 14 2 11.3137 2 8Z',
    },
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
    use:focusTrap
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
        ×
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
            <svg viewBox={tab.box ?? '0 0 16 16'} aria-hidden="true">
              <path d={tab.icon} />
            </svg>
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
  .tab svg {
    flex: 0 0 16px;
    width: 16px;
    height: 16px;
    fill: currentColor;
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
  .tab.active svg {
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
  .body.logs .section {
    flex: 1;
    min-height: 0;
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
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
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
  @media (max-width: 760px) {
    .rail {
      flex-basis: 140px;
    }
  }
</style>
