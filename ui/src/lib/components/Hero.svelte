<script lang="ts">
  import type { CleanView } from '../api';
  import SpillBar from './SpillBar.svelte';

  let { view }: { view: CleanView } = $props();

  const flush = $derived(view.flush);
  const running = $derived(view.state === 'flushing');
  const finished = $derived(view.state === 'done' || view.state === 'error');
  const shown = $derived(
    flush
      ? { value: flush.freed.value, unit: flush.unit }
      : view.state === 'scanning' && view.progress
        ? view.progress.bytes
        : view.total,
  );
  const eyebrow = $derived(
    flush
      ? flush.eyebrow
      : view.firstRun
        ? 'FIRST RUN'
        : view.state === 'idle'
          ? 'NOT SCANNED'
          : view.state === 'scanning'
            ? 'SCANNING'
            : view.state === 'empty'
              ? 'NOTHING TO FLUSH'
              : 'READY TO FLUSH',
  );
  const sentence = $derived(
    flush
      ? flush.sentence
      : view.firstRun && view.state === 'scanning'
        ? 'Answer while the scan runs. You can change every answer later in Settings.'
        : view.firstRun && view.state === 'idle'
          ? 'Three quick questions, then scan when you are ready. You can change every answer later in Settings.'
          : view.sentence,
  );
  const progress = $derived(
    view.progress && view.progress.total > 0 ? view.progress.done / view.progress.total : 0,
  );
  const legend = $derived(
    view.categories.filter((category) => (category.available.bytes ?? 0) > 0),
  );

  function ago(seconds: number | null): string {
    if (!seconds) return '';
    const elapsed = Math.max(0, Math.floor(Date.now() / 1000 - seconds));
    if (elapsed < 60) return `${elapsed} s ago`;
    if (elapsed < 3600) return `${Math.floor(elapsed / 60)} min ago`;
    if (elapsed < 86_400) return `${Math.floor(elapsed / 3600)} h ago`;
    return `${Math.floor(elapsed / 86_400)} d ago`;
  }

  const scanned = $derived.by(() => {
    if (flush) {
      if (running) return `${flush.percent}% · ${flush.elapsed} · Esc to cancel`;
      const when = ago(flush.finishedAt);
      return when ? `${when} · ${flush.elapsed} total` : `${flush.elapsed} total`;
    }
    if (view.state === 'scanning') {
      return `${view.progress?.done ?? 0} of ${view.progress?.total ?? 0} options scanned`;
    }
    if (view.scannedMs == null) return '';
    const duration = `${(view.scannedMs / 1000).toFixed(1)} s`;
    const when = ago(view.scannedAt);
    return when ? `scanned in ${duration} · ${when}` : `scanned in ${duration}`;
  });
</script>

<section class="hero" aria-label="Flush summary">
  <div class="eyebrow">
    <span class="t-caption label" class:danger={view.state === 'error'}>{eyebrow}</span>
    <span class="spacer"></span>
    {#if scanned}
      <span class="t-mono-s scanned">{scanned}</span>
    {/if}
  </div>

  <div class="figure" class:sealed={finished} class:idle={view.state === 'idle'}>
    <span class="t-figure-xl value">{shown.value}</span>
    <span class="t-figure-m unit">{shown.unit}</span>
  </div>

  <p class="t-body sentence" aria-live="polite">{sentence}</p>

  <SpillBar categories={view.categories} scanning={view.state === 'scanning'} {progress} />

  {#if legend.length > 0}
    <ul class="legend" aria-label="By category">
      {#each legend as category (category.category)}
        <li class="item">
          <span
            class="swatch"
            style:background={`var(--cat-${category.category}, var(--cat-other))`}
          ></span>
          <span class="t-body name">{category.label}</span>
          <span class="t-mono-s size">{category.selected.text}</span>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .hero {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    padding: var(--space-24) var(--space-32) var(--space-20);
  }

  .eyebrow {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    min-height: 16px;
  }

  .label {
    color: var(--text-primary);
    white-space: nowrap;
  }

  .spacer {
    flex: 1;
  }

  .scanned {
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .figure {
    display: flex;
    align-items: baseline;
    gap: var(--space-8);
    min-height: 104px;
    white-space: nowrap;
  }

  .label.danger {
    color: var(--risk-danger);
  }

  /* Not scanned: the 0 B is a placeholder, not a result. */
  .figure.idle .value,
  .figure.idle .unit {
    color: var(--text-secondary);
  }

  .figure.sealed {
    align-self: flex-start;
    padding: var(--space-4) var(--space-12) 2px;
    background: var(--accent-flush);
  }

  .figure.sealed .value,
  .figure.sealed .unit {
    color: var(--accent-flush-ink);
  }

  .value {
    color: var(--text-primary);
  }

  .unit {
    color: var(--text-secondary);
  }

  .sentence {
    margin: 0;
    color: var(--text-secondary);
  }

  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-20);
    align-items: center;
    height: 16px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .item {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    min-width: 0;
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

  .size {
    color: var(--text-secondary);
    white-space: nowrap;
  }
</style>
