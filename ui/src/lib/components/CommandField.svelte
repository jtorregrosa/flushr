<script lang="ts">
  import Icon from './Icon.svelte';
  import KeyHint from './KeyHint.svelte';

  /** The search field in the topbar; it opens the command palette. */
  let { onopen }: { onopen: () => void } = $props();
</script>

<button
  class="field"
  type="button"
  aria-haspopup="dialog"
  aria-label="Search sources or actions"
  title="Command palette (Ctrl K)"
  onclick={onopen}
>
  <Icon name="search" />
  <span class="placeholder t-body">Search sources or actions…</span>
  <KeyHint label="Ctrl K" />
</button>

<style>
  .field {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    width: 280px;
    height: 32px;
    padding: 0 var(--space-12);
    border: 0;
    border-radius: var(--radius-control);
    background: var(--bg-sunken);
    color: var(--text-secondary);
    text-align: left;
    cursor: pointer;
  }

  .field:hover {
    color: var(--text-primary);
  }

  .placeholder {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--text-secondary);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
