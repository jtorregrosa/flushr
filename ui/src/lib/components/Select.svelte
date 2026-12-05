<script lang="ts">
  import Icon from './Icon.svelte';

  type Option = { value: string; label: string };

  let {
    value,
    options,
    label,
    onchange,
  }: {
    value: string;
    options: Option[];
    label: string;
    onchange: (value: string) => void;
  } = $props();
</script>

<span class="select">
  <select
    class="t-label"
    aria-label={label}
    {value}
    onchange={(event) => onchange(event.currentTarget.value)}
  >
    {#each options as option (option.value)}
      <option value={option.value}>{option.label}</option>
    {/each}
  </select>
  <span class="caret"><Icon name="chevron-down" /></span>
</span>

<style>
  .select {
    position: relative;
    display: inline-flex;
    flex: none;
    align-items: center;
  }

  select {
    min-width: 180px;
    min-height: 36px;
    padding: 0 var(--space-32) 0 var(--space-12);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-control);
    background: var(--bg-raised);
    color: var(--text-primary);
    cursor: pointer;
    appearance: none;
  }

  .caret {
    position: absolute;
    right: var(--space-8);
    display: inline-flex;
    color: var(--text-secondary);
    pointer-events: none;
  }
</style>
