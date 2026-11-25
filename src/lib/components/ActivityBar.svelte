<script lang="ts">
  import { ui, selectView, openSettings } from '../stores/ui.svelte'
  import { settings } from '../stores/settings.svelte'
  import { tip } from '../utils/tooltip'

  const initials = $derived(settings.value.profile.initials || 'DF')
  const name = $derived(settings.value.profile.name || 'Local profile')
  let profileOpen = $state(false)

  function toggleProfile() {
    profileOpen = !profileOpen
  }

  function closeProfile(refocus = false) {
    profileOpen = false
    if (refocus) document.getElementById('profile-button')?.focus()
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape' && profileOpen) {
      e.stopPropagation()
      closeProfile(true)
    }
  }}
/>

<nav class="rail" class:separated={ui.sidebarOpen} aria-label="Primary">
  <button
    type="button"
    class="item"
    class:active={ui.activeView === 'chats'}
    class:open={ui.sidebarOpen}
    use:tip={'Chats'}
    aria-label="Chats"
    aria-pressed={ui.activeView === 'chats' && ui.sidebarOpen}
    onclick={() => selectView('chats')}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path
        d="M12 3C6.75 3 2.5 6.6 2.5 11c0 2.3 1.1 4.4 2.9 5.9-.2 1.4-.8 2.7-1.7 3.6 1.9-.1 3.6-.7 4.9-1.7 1.1.3 2.2.4 3.4.4 5.25 0 9.5-3.6 9.5-8.2S17.25 3 12 3Zm-4 8.9a1.4 1.4 0 1 1 0 2.8 1.4 1.4 0 0 1 0-2.8Zm4 0a1.4 1.4 0 1 1 0 2.8 1.4 1.4 0 0 1 0-2.8Zm4 0a1.4 1.4 0 1 1 0 2.8 1.4 1.4 0 0 1 0-2.8Z"
      />
    </svg>
  </button>

  <button
    type="button"
    class="item"
    class:active={ui.activeView === 'projects'}
    class:open={ui.sidebarOpen}
    use:tip={'Projects'}
    aria-label="Projects"
    aria-pressed={ui.activeView === 'projects' && ui.sidebarOpen}
    onclick={() => selectView('projects')}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path
        d="M12 2 2 7l10 5 10-5-10-5Zm0 2.2L18.4 7 12 9.8 5.6 7 12 4.2ZM2 12l10 5 10-5-1.7-.9L12 15l-8.3-3.9L2 12Zm0 5 10 5 10-5-1.7-.9L12 20l-8.3-3.9L2 17Z"
      />
    </svg>
  </button>

  <button
    type="button"
    class="item"
    class:active={ui.activeView === 'files'}
    class:open={ui.sidebarOpen}
    use:tip={'Files'}
    aria-label="Files"
    aria-pressed={ui.activeView === 'files' && ui.sidebarOpen}
    onclick={() => selectView('files')}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path
        d="M7.5 22.5H17.6A6.6 6.6 0 0 0 15 24H7.5A6 6 0 0 1 1.5 18V6a3 3 0 0 1 1.5-2.6V18a4.5 4.5 0 0 0 4.5 4.5ZM21 8.1V18a3 3 0 0 1-3 3H7.5a3 3 0 0 1-3-3V3a3 3 0 0 1 3-3h5.4c.6 0 1.2.2 1.6.7l5.8 5.8c.4.4.7 1 .7 1.6ZM13.5 6.8c0 .4.3.7.8.7h4.9l-5.7-5.7v5Zm6 11.2V9h-5.3A2.2 2.2 0 0 1 12 6.8V1.5H7.5a1.5 1.5 0 0 0-1.5 1.5v15a1.5 1.5 0 0 0 1.5 1.5H18a1.5 1.5 0 0 0 1.5-1.5Z"
      />
    </svg>
  </button>

  <div class="spacer"></div>

  <button
    type="button"
    class="item"
    use:tip={'Settings'}
    aria-label="Settings"
    onclick={() => openSettings('appearance')}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path
        d="M12 9C10.3425 9 9.00002 10.3425 9.00002 12C9.00002 13.6575 10.3425 15 12 15C13.6575 15 15 13.6575 15 12C15 10.3425 13.6575 9 12 9ZM12 13.5C11.172 13.5 10.5 12.828 10.5 12C10.5 11.172 11.172 10.5 12 10.5C12.828 10.5 13.5 11.172 13.5 12C13.5 12.828 12.828 13.5 12 13.5ZM21.8475 14.5725L19.9185 12.942C19.8675 12.8985 19.8195 12.8505 19.776 12.7995C19.332 12.279 19.3965 11.5005 19.9185 11.058L21.8475 9.4275C22.0395 9.2655 22.113 9.0045 22.0365 8.766C21.579 7.3545 20.823 6.06 19.8285 4.962C19.7085 4.83 19.5405 4.758 19.368 4.758C19.2975 4.758 19.227 4.77 19.1595 4.794L16.779 5.6415C16.716 5.664 16.65 5.682 16.584 5.694C16.509 5.7075 16.434 5.715 16.3605 5.715C15.7725 5.715 15.2505 5.298 15.141 4.701L14.6865 2.223C14.6415 1.977 14.451 1.782 14.205 1.7295C13.485 1.5765 12.7485 1.5 12.0015 1.5C11.2545 1.5 10.5165 1.578 9.79652 1.7295C9.55052 1.782 9.36002 1.977 9.31502 2.223L8.86202 4.701C8.85002 4.767 8.83202 4.8315 8.80952 4.8945C8.62802 5.4 8.15102 5.715 7.64102 5.715C7.50302 5.715 7.36202 5.691 7.22402 5.643L4.84352 4.7955C4.77602 4.7715 4.70402 4.7595 4.63502 4.7595C4.46252 4.7595 4.29452 4.8315 4.17452 4.9635C3.17852 6.0615 2.42402 7.356 1.96502 8.7675C1.88702 9.006 1.96202 9.267 2.15402 9.429L4.08302 11.0595C4.13402 11.103 4.18202 11.151 4.22552 11.202C4.66952 11.7225 4.60502 12.501 4.08302 12.9435L2.15402 14.574C1.96202 14.736 1.88852 14.997 1.96502 15.2355C2.42252 16.647 3.17852 17.9415 4.17452 19.0395C4.29452 19.1715 4.46252 19.2435 4.63502 19.2435C4.70552 19.2435 4.77602 19.2315 4.84352 19.2075L7.22402 18.36C7.28702 18.3375 7.35302 18.3195 7.41902 18.3075C7.49402 18.294 7.56902 18.288 7.64252 18.288C8.23052 18.288 8.75252 18.705 8.86202 19.302L9.31502 21.78C9.36002 22.026 9.55052 22.221 9.79652 22.2735C10.5165 22.4265 11.2545 22.503 12.0015 22.503C12.7485 22.503 13.4865 22.425 14.205 22.2735C14.451 22.221 14.6415 22.026 14.6865 21.78L15.141 19.302C15.153 19.236 15.171 19.1715 15.1935 19.1085C15.375 18.603 15.852 18.288 16.362 18.288C16.5 18.288 16.641 18.312 16.779 18.36L19.158 19.2075C19.227 19.2315 19.2975 19.2435 19.3665 19.2435C19.539 19.2435 19.707 19.1715 19.827 19.0395C20.823 17.9415 21.5775 16.647 22.035 15.2355C22.113 14.997 22.038 14.736 21.846 14.574L21.8475 14.5725Z"
      />
    </svg>
  </button>

  <button
    type="button"
    id="profile-button"
    class="item avatar"
    class:active={profileOpen}
    use:tip={'Local profile'}
    aria-label="Local profile"
    aria-haspopup="menu"
    aria-expanded={profileOpen}
    onclick={toggleProfile}
  >
    <span class="initials">{initials}</span>
  </button>
</nav>

{#if profileOpen}
  <button class="scrim" aria-label="Close menu" onclick={() => closeProfile()}></button>
  <div class="menu" role="menu" aria-label="Local profile">
    <p class="menu-head">{name}</p>
    <button
      type="button"
      class="menu-item"
      role="menuitem"
      onclick={() => {
        closeProfile()
        openSettings('account')
      }}
    >
      Edit profile
    </button>
    <button
      type="button"
      class="menu-item"
      role="menuitem"
      onclick={() => {
        closeProfile()
        openSettings('about')
      }}
    >
      About Diffuse
    </button>
  </div>
{/if}

<style>
  .rail {
    display: flex;
    flex: 0 0 var(--w-activitybar);
    flex-direction: column;
    align-items: center;
    gap: var(--sp-0);
    padding: var(--sp-05);
    box-sizing: border-box;
    background: var(--surface-1);
  }
  .rail.separated {
    border-right: 1px solid var(--border);
  }
  .item {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: calc(var(--w-activitybar) - 8px);
    height: calc(var(--w-activitybar) - 8px);
    border-radius: var(--r-lg);
    color: var(--muted);
  }
  .item:hover {
    color: var(--text);
  }
  .item.active {
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-1));
    color: var(--accent-fg);
  }
  .item.active:not(.open) {
    background: var(--surface-2);
    color: var(--text);
  }
  .item svg {
    width: 22px;
    height: 22px;
    fill: currentColor;
    stroke: none;
  }
  .initials {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--surface-3);
    color: var(--text);
    font-size: var(--fs-2xs);
    font-weight: 600;
  }
  .spacer {
    flex: 1;
  }
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    border: 0;
    background: transparent;
  }
  .menu {
    position: fixed;
    bottom: calc(var(--h-statusbar) + var(--sp-2));
    left: calc(var(--w-activitybar) + var(--sp-05));
    z-index: 51;
    display: flex;
    flex-direction: column;
    min-width: 180px;
    padding: var(--sp-1);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--surface-3);
    box-shadow: var(--shadow-1);
    font-size: var(--fs-sm);
    transform-origin: bottom left;
    animation: gp-menu-in var(--t-fast) var(--ease-out);
  }
  .menu-head {
    margin: 0;
    padding: var(--sp-1) var(--sp-2);
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .menu-item {
    padding: var(--sp-1) var(--sp-2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font-size: var(--fs-sm);
    text-align: left;
  }
  .menu-item:hover,
  .menu-item:focus-visible {
    background: var(--accent);
    color: var(--on-accent);
    outline: none;
  }
</style>
