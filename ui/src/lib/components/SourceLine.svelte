<script lang="ts">
  import type { SourceView } from '../api';
  import Icon from './Icon.svelte';
  import RiskTag from './RiskTag.svelte';
  import Toggle from './Toggle.svelte';

  let {
    source,
    reading = false,
    expanded,
    tabIndex,
    domId,
    onkeydown,
    onactivate,
    ontoggle,
    onexpand,
  }: {
    source: SourceView;
    /** The running scan is reading this source. */
    reading?: boolean;
    expanded: boolean;
    tabIndex: number;
    domId: string;
    onkeydown: (event: KeyboardEvent) => void;
    onactivate: () => void;
    ontoggle: () => void;
    onexpand: () => void;
  } = $props();

  function toggle(): void {
    onactivate();
    ontoggle();
  }

  /** A click anywhere on the row but the toggle expands it; the keyboard keeps `Space`. */
  function expand(event: MouseEvent): void {
    event.stopPropagation();
    onactivate();
    onexpand();
  }
</script>

<div
  id={domId}
  class="row source"
  role="switch"
  aria-checked={source.on}
  aria-expanded={source.drill ? undefined : expanded}
  aria-label={`${source.label}: ${source.detail}, ${source.size.text}`}
  tabindex={tabIndex}
  title={source.drill
    ? `Open ${source.label}`
    : expanded
      ? `Collapse ${source.label}`
      : `Expand ${source.label}`}
  onclick={expand}
  {onkeydown}
  onfocus={onactivate}
>
  <Toggle checked={source.on} onclick={toggle} />

  <span class="names">
    <span class="t-body name">{source.label}</span>
    <span class="t-body detail">{source.detail}</span>
  </span>

  <span class="leader" aria-hidden="true"></span>

  {#if source.risk}
    <RiskTag tag={source.risk.tag} level={source.risk.level} />
  {/if}

  {#if reading}
    <span class="reading" title="Scanning" aria-label="Scanning"></span>
  {/if}
  <span class="t-mono size" class:off={!source.on}>{source.size.text}</span>

  <button
    type="button"
    class="chevron"
    tabindex="-1"
    aria-label={source.drill
      ? `Open ${source.label}`
      : expanded
        ? `Collapse ${source.label}`
        : `Expand ${source.label}`}
    aria-expanded={source.drill ? undefined : expanded}
    onmousedown={(event) => event.preventDefault()}
    onclick={expand}
  >
    <Icon name={expanded ? 'chevron-down' : 'chevron-right'} />
  </button>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    height: var(--row-standard);
    padding: 0 var(--space-12) 0 var(--space-16);
    border-radius: var(--radius-control);
    cursor: pointer;
    user-select: none;
  }

  .row:hover {
    background: var(--state-hover);
  }

  .names {
    display: flex;
    align-items: baseline;
    gap: var(--space-8);
    flex: none;
    min-width: 0;
  }

  .name {
    color: var(--text-primary);
    white-space: nowrap;
  }

  .detail {
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .leader {
    flex: 1;
    min-width: var(--space-12);
    height: 10px;
    border-bottom: 1px solid var(--line-hair);
  }

  /* The status bar's busy dot, on the row the scan is reading. */
  .reading {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: var(--radius-pill);
    background: var(--risk-caution);
  }

  .size {
    flex: none;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .size.off {
    color: var(--text-secondary);
  }

  .chevron {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: 16px;
    height: 16px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }
</style>
