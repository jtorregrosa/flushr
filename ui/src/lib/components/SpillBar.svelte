<script lang="ts">
  import type { CategoryView } from '../bindings';

  /**
   * What was found, by category: the solid part is selected, the hatched part stays
   * out. While scanning it shows how far the scan got instead.
   */
  let {
    categories,
    scanning = false,
    progress = 0,
  }: { categories: CategoryView[]; scanning?: boolean; progress?: number } = $props();

  const shown = $derived(categories.filter((category) => (category.available.bytes ?? 0) > 0));
  const fill = $derived(Math.min(1, Math.max(0, progress)) * 100);
</script>

<div class="bar" class:scanning aria-hidden="true">
  {#if scanning}
    <span class="fill" style:width={`${fill}%`}></span>
  {:else}
    {#each shown as category (category.category)}
      <span
        class="segment"
        style={`--cat: var(--cat-${category.category}, var(--cat-other)); flex-grow: ${Math.max(category.available.bytes ?? 0, 0)}`}
      >
        <span
          class="selected"
          style:width={`${((category.selected.bytes ?? 0) / Math.max(category.available.bytes ?? 0, 1)) * 100}%`}
        ></span>
      </span>
    {/each}
    {#if shown.length === 0}
      <span class="segment empty"></span>
    {/if}
  {/if}
</div>

<style>
  .bar {
    display: flex;
    gap: 2px;
    width: 100%;
    height: 12px;
    overflow: hidden;
    background: var(--bg-base);
  }

  .segment {
    position: relative;
    min-width: 2px;
    overflow: hidden;
    background-color: color-mix(in srgb, var(--cat) 26%, transparent);
    background-image: repeating-linear-gradient(45deg, var(--cat) 0 1px, transparent 1px 4px);
  }

  .segment.empty {
    flex: 1;
    background: var(--bg-sunken);
  }

  .selected {
    display: block;
    height: 100%;
    background: var(--cat);
    transition: width var(--motion-fast) var(--motion-ease);
  }

  .scanning {
    background: var(--bg-sunken);
  }

  .fill {
    display: block;
    height: 100%;
    min-width: 2px;
    background: var(--line-strong);
    transition: width var(--motion-fast) linear;
  }
</style>
