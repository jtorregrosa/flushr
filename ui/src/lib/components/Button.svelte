<script lang="ts">
  import type { Snippet } from 'svelte';

  type Kind = 'flush' | 'secondary' | 'ghost' | 'danger';

  let {
    kind = 'secondary',
    disabled = false,
    title,
    onclick,
    children,
  }: {
    kind?: Kind;
    disabled?: boolean;
    title?: string;
    onclick?: (event: MouseEvent) => void;
    children: Snippet;
  } = $props();
</script>

<button type="button" class="btn {kind}" {disabled} {title} {onclick}>
  {@render children()}
</button>

<style>
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-8);
    border: 0;
    border-radius: var(--radius-control);
    font-family: var(--font-ui);
    cursor: pointer;
    transition:
      background var(--motion-fast) var(--motion-ease),
      opacity var(--motion-fast) var(--motion-ease);
  }

  .btn:disabled {
    cursor: default;
    opacity: 0.4;
  }

  .flush {
    min-height: 48px;
    padding: var(--space-12) var(--space-16);
    background: var(--accent-flush);
    color: var(--accent-flush-ink);
    font: 600 20px/26px var(--font-ui);
  }

  .flush:not(:disabled):hover {
    background: color-mix(in srgb, var(--accent-flush) 88%, var(--text-primary));
  }

  .secondary,
  .ghost {
    min-height: 36px;
    padding: 0 var(--space-16);
    font: 500 14px/20px var(--font-ui);
  }

  .secondary {
    border: 1px solid var(--line-strong);
    background: transparent;
    color: var(--text-primary);
  }

  .secondary:not(:disabled):hover {
    background: var(--state-hover);
  }

  .ghost {
    background: transparent;
    color: var(--text-secondary);
  }

  .ghost:not(:disabled):hover {
    background: var(--state-hover);
    color: var(--text-primary);
  }

  .danger {
    min-height: 48px;
    padding: var(--space-12) var(--space-16);
    background: var(--risk-danger);
    color: var(--risk-on-danger);
    font: 600 20px/26px var(--font-ui);
  }

  .danger:not(:disabled):hover {
    background: color-mix(in srgb, var(--risk-danger) 88%, var(--text-primary));
  }

  .btn:not(:disabled):active {
    background: var(--state-pressed);
  }

  .btn.flush:not(:disabled):active {
    background: color-mix(in srgb, var(--accent-flush) 76%, var(--text-primary));
  }

  .btn.danger:not(:disabled):active {
    background: color-mix(in srgb, var(--risk-danger) 76%, var(--text-primary));
  }
</style>
