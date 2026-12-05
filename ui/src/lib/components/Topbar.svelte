<script lang="ts">
  import CommandField from './CommandField.svelte';
</script>

<header class="topbar">
  <span class="t-brand brand">flushr</span>
  <span class="spacer"></span>
  <CommandField />
  <button
    class="settings t-label"
    type="button"
    tabindex="-1"
    aria-disabled="true"
    title="Settings arrive with the settings-view change"
  >
    Settings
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
    cursor: default;
  }
</style>
