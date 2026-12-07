<script lang="ts">
  import Icon from './Icon.svelte';

  /** Returns from a secondary view (Projects, Settings) to the Clean view, like Esc. */
  let { onclick }: { onclick: () => void } = $props();
</script>

<button type="button" class="back t-label" title="Back (Esc)" {onclick}>
  <Icon name="chevron-left" />
  <span>Back</span>
</button>

<style>
  .back {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--space-4);
    min-height: 28px;
    padding: 0 var(--space-8) 0 var(--space-4);
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    transition:
      background var(--motion-fast) var(--motion-ease),
      color var(--motion-fast) var(--motion-ease);
  }

  .back:hover {
    background: var(--state-hover);
    color: var(--text-primary);
  }

  .back:active {
    background: var(--state-pressed);
  }
</style>
