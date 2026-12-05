<script lang="ts">
  import type { Snippet } from 'svelte';
  import Toggle from './Toggle.svelte';

  /**
   * One setting: title and description on the left, its control on the right. With
   * `checked` the whole row is the switch (like a source row); otherwise the control
   * is passed as children.
   */
  let {
    title,
    description,
    checked,
    onchange,
    children,
  }: {
    title: string;
    description?: string;
    checked?: boolean;
    onchange?: (on: boolean) => void;
    children?: Snippet;
  } = $props();

  const isSwitch = $derived(checked !== undefined);
</script>

{#if isSwitch}
  <div
    class="row switch"
    role="switch"
    aria-checked={checked}
    aria-label={title}
    tabindex="0"
    onclick={() => onchange?.(!checked)}
    onkeydown={(event) => {
      if (event.key === ' ' || event.key === 'Enter') {
        event.preventDefault();
        onchange?.(!checked);
      }
    }}
  >
    <span class="text">
      <span class="t-label title">{title}</span>
      {#if description}<span class="t-body description">{description}</span>{/if}
    </span>
    <Toggle checked={checked === true} />
  </div>
{:else}
  <div class="row" role="group" aria-label={title}>
    <span class="text">
      <span class="t-label title">{title}</span>
      {#if description}<span class="t-body description">{description}</span>{/if}
    </span>
    {@render children?.()}
  </div>
{/if}

<style>
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-24);
    min-height: var(--row-standard);
    padding: var(--space-12) 0;
    border-bottom: 1px solid var(--line-hair);
  }

  .switch {
    cursor: pointer;
  }

  .switch:hover {
    background: var(--state-hover);
  }

  .text {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  .title {
    color: var(--text-primary);
  }

  .description {
    color: var(--text-secondary);
  }
</style>
