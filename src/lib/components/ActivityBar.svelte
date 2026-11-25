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
        d="M3 5.5C3 4.7 3.7 4 4.5 4h4.2c.4 0 .8.2 1.1.5l1.4 1.5h7.3c.8 0 1.5.7 1.5 1.5v11c0 .8-.7 1.5-1.5 1.5h-14C3.7 20 3 19.3 3 18.5v-13Z"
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
        d="M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Zm0 4.5a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3Zm9.8 1.1-1.9-1.6a7.7 7.7 0 0 0 0-1.9l1.9-1.6a.8.8 0 0 0 .2-.9 9.6 9.6 0 0 0-2.2-3.8.8.8 0 0 0-.8-.2l-2.4.8a7.9 7.9 0 0 0-1.6-1l-.5-2.5a.8.8 0 0 0-.7-.6 9.4 9.4 0 0 0-4.4 0 .8.8 0 0 0-.7.6l-.5 2.5a7.9 7.9 0 0 0-1.6 1l-2.4-.8a.8.8 0 0 0-.8.2 9.6 9.6 0 0 0-2.2 3.8.8.8 0 0 0 .2.9l1.9 1.6a7.7 7.7 0 0 0 0 1.9l-1.9 1.6a.8.8 0 0 0-.2.9 9.6 9.6 0 0 0 2.2 3.8c.2.2.5.3.8.2l2.4-.8a7.9 7.9 0 0 0 1.6 1l.5 2.5c.1.3.4.6.7.6a9.4 9.4 0 0 0 4.4 0c.3 0 .6-.3.7-.6l.5-2.5a7.9 7.9 0 0 0 1.6-1l2.4.8c.3.1.6 0 .8-.2a9.6 9.6 0 0 0 2.2-3.8.8.8 0 0 0-.2-.9Z"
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
