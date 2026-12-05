<script lang="ts">
  /** Consequence tag: caution amber or danger red, always text plus colour. */
  let { tag, level }: { tag: string; level: string } = $props();
</script>

<span class="tag t-mono-s" class:danger={level === 'danger'}>{tag}</span>

<style>
  .tag {
    display: inline-flex;
    align-items: center;
    flex: none;
    height: 22px;
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--risk-caution);
    border-radius: var(--radius-control);
    color: var(--risk-caution);
    text-transform: uppercase;
    white-space: nowrap;
  }

  .tag.danger {
    border-color: var(--risk-danger);
    color: var(--risk-danger);
  }
</style>
