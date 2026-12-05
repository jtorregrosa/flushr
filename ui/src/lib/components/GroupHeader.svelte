<script lang="ts">
  import type { CategoryView } from '../bindings';

  let { category }: { category: CategoryView } = $props();

  const subtotal = $derived(
    (category.selected.bytes ?? 0) > 0
      ? `${category.selected.text} / ${category.available.text}`
      : category.available.text,
  );
</script>

<div class="group">
  <span
    class="swatch"
    style:background={`var(--cat-${category.category}, var(--cat-other))`}
    aria-hidden="true"
  ></span>
  <span class="t-caption name">{category.label}</span>
  <span class="t-caption count">
    {category.sourceCount}
    {category.sourceCount === 1 ? 'source' : 'sources'}
  </span>
  <span class="spacer"></span>
  <span class="t-mono-s subtotal">{subtotal}</span>
</div>

<style>
  .group {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    height: 36px;
    padding: var(--space-12) var(--space-40) 0 var(--space-16);
  }

  .swatch {
    flex: none;
    width: 8px;
    height: 8px;
  }

  .name {
    color: var(--text-primary);
    white-space: nowrap;
  }

  .count,
  .subtotal {
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .spacer {
    flex: 1;
  }
</style>
