<script lang="ts">
  /** A keyboard shortcut chip: mono, small, hairline border. */
  let { label, inherit = false }: { label: string; inherit?: boolean } = $props();
</script>

<span class="key t-mono-s" class:inherit>{label}</span>

<style>
  .key {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--line-hair);
    border-radius: var(--radius-control);
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .key.inherit {
    border-color: currentColor;
    color: inherit;
    opacity: 0.7;
  }
</style>
