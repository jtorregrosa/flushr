<script lang="ts">
  import type { OptionView } from '../api';
  import RiskTag from './RiskTag.svelte';
  import Toggle from './Toggle.svelte';

  let {
    option,
    tabIndex,
    domId,
    onkeydown,
    onactivate,
    ontoggle,
  }: {
    option: OptionView;
    tabIndex: number;
    domId: string;
    onkeydown: (event: KeyboardEvent) => void;
    onactivate: () => void;
    ontoggle: () => void;
  } = $props();

  function toggle(): void {
    if (!option.supported) return;
    onactivate();
    ontoggle();
  }
</script>

<div
  id={domId}
  class="row option"
  class:unsupported={!option.supported}
  role="switch"
  aria-checked={option.on}
  aria-disabled={!option.supported}
  aria-label={`${option.label}, ${option.size.text}`}
  tabindex={tabIndex}
  title={option.warning ?? (option.supported ? undefined : 'This option is not supported yet')}
  onclick={toggle}
  {onkeydown}
  onfocus={onactivate}
>
  <Toggle checked={option.on} />

  <span class="t-body name">{option.label}</span>

  <span class="leader" aria-hidden="true"></span>

  {#if option.risk}
    <RiskTag tag={option.risk.tag} level={option.risk.level} />
  {/if}

  <span class="t-mono size" class:off={!option.on}>{option.size.text}</span>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    height: var(--row-compact);
    padding: 0 var(--space-40) 0 56px;
    background: var(--bg-raised);
    border-radius: var(--radius-control);
    cursor: pointer;
    user-select: none;
  }

  .row:hover {
    background: color-mix(in srgb, var(--bg-raised) 88%, var(--text-primary));
  }

  .row.unsupported {
    cursor: default;
    opacity: 0.55;
  }

  .name {
    color: var(--text-primary);
    white-space: nowrap;
  }

  .leader {
    flex: 1;
    min-width: var(--space-12);
    height: 10px;
    border-bottom: 1px solid var(--line-hair);
  }

  .size {
    flex: none;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .size.off {
    color: var(--text-secondary);
  }
</style>
