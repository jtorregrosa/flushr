<script lang="ts">
  import CommandField from './CommandField.svelte';

  /** On the Settings screen the ghost action reads *Back* and returns to the Clean view. */
  let {
    back = false,
    onaction,
    onsearch,
  }: {
    back?: boolean;
    onaction: () => void;
    onsearch: () => void;
  } = $props();
</script>

<header class="topbar">
  <span class="t-brand brand">flushr</span>
  <span class="spacer"></span>
  <CommandField onopen={onsearch} />
  <button
    class="settings t-label"
    type="button"
    title={back ? 'Back (Esc)' : 'Settings (Ctrl ,)'}
    onclick={onaction}
  >
    {back ? 'Back' : 'Settings'}
  </button>
</header>

<style>
  .topbar {
    display: flex;
    align-items: center;
    flex: none;
    gap: var(--space-24);
    height: 48px;
    padding: 0 var(--space-16) 0 var(--space-24);
    border-bottom: 1px solid var(--line-hair);
    background: var(--bg-base);
  }

  .brand {
    flex: none;
    color: var(--text-primary);
    user-select: none;
  }

  .spacer {
    flex: 1;
  }

  .settings {
    flex: none;
    min-height: 36px;
    padding: 0 var(--space-16);
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .settings:hover {
    background: var(--state-hover);
    color: var(--text-primary);
  }
</style>
