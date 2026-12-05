<script lang="ts">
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

  function move(event: KeyboardEvent, index: number): void {
    const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    const next = options[(index + step + options.length) % options.length];
    if (!next) return;
    onchange(next.value);
    const group = (event.currentTarget as HTMLElement).parentElement;
    queueMicrotask(() => group?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus());
  }
</script>

<div class="segmented" role="radiogroup" aria-label={label}>
  {#each options as option, index (option.value)}
    <button
      type="button"
      class="segment t-label"
      role="radio"
      aria-checked={option.value === value}
      tabindex={option.value === value ? 0 : -1}
      onclick={() => onchange(option.value)}
      onkeydown={(event) => move(event, index)}
    >
      {option.label}
    </button>
  {/each}
</div>

<style>
  .segmented {
    display: inline-flex;
    flex: none;
    padding: var(--space-2);
    border: 1px solid var(--line-hair);
    border-radius: var(--radius-control);
    background: var(--bg-sunken);
  }

  .segment {
    min-height: 32px;
    padding: 0 var(--space-16);
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    white-space: nowrap;
  }

  .segment[aria-checked='true'] {
    background: var(--bg-raised);
    box-shadow: 0 0 0 1px var(--line-strong);
    color: var(--text-primary);
  }

  .segment:not([aria-checked='true']):hover {
    color: var(--text-primary);
  }
</style>
