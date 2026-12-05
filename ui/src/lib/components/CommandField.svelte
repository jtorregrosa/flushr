<script lang="ts">
  import Icon from './Icon.svelte';
  import KeyHint from './KeyHint.svelte';

  /**
   * The search field in the topbar. The command palette ships with #12; until then
   * this is a visual placeholder and stays out of the tab order.
   */
</script>

<div
  class="field"
  aria-disabled="true"
  title="The command palette arrives with the command-palette change"
>
  <Icon name="search" />
  <span class="placeholder t-body">Search sources or actions…</span>
  <KeyHint label="Ctrl K" />
</div>

<style>
  .field {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    width: 280px;
    height: 32px;
    padding: 0 var(--space-12);
    border-radius: var(--radius-control);
    background: var(--bg-sunken);
    color: var(--text-secondary);
    cursor: default;
  }

  .placeholder {
    min-width: 0;
    overflow: hidden;
    color: var(--text-secondary);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
