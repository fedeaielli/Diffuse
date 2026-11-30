<script lang="ts">
  import Icon from './Icon.svelte'
  import { openSettings } from '../stores/ui.svelte'
  import { tip } from '../utils/tooltip'
</script>

<nav class="rail" aria-label="Primary">
  <div class="spacer"></div>

  <button
    type="button"
    class="item"
    use:tip={'Account'}
    aria-label="Account"
    onclick={() => openSettings('account')}
  >
    <Icon name="user-round" size={20} />
  </button>

  <button
    type="button"
    class="item"
    use:tip={'Settings'}
    aria-label="Settings"
    onclick={() => openSettings('appearance')}
  >
    <Icon name="settings" size={20} />
  </button>
</nav>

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
  .spacer {
    flex: 1;
  }
</style>
