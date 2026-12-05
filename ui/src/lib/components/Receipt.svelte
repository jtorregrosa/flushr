<script lang="ts">
  import type { CleanView } from '../api';
  import Button from './Button.svelte';
  import KeyHint from './KeyHint.svelte';

  let { view, onflush }: { view: CleanView; onflush: () => void } = $props();

  const categoryRows = $derived(
    view.categories.filter((category) => (category.available.bytes ?? 0) > 0).slice(0, 6),
  );
  const danger = $derived(
    view.sources.some((source) => source.on && source.risk?.level === 'danger'),
  );
  const ready = $derived(view.state === 'ready');

  const stamp = $derived.by(() => {
    if (!view.scannedAt) return { id: '#----', when: 'not scanned' };
    const at = new Date(view.scannedAt * 1000);
    const pad = (value: number) => String(value).padStart(2, '0');
    const month = pad(at.getMonth() + 1);
    const day = pad(at.getDate());
    const hour = pad(at.getHours());
    const minute = pad(at.getMinutes());
    return { id: `#${month}${day}`, when: `${month}.${day} ${hour}:${minute}` };
  });

  const tear = $derived.by(() => {
    let path = 'M0 6';
    for (let x = 0; x < 312; x += 8) path += ` L${x + 4} 0 L${x + 8} 6`;
    return `${path} Z`;
  });

  function fill(selected: number | null, available: number | null): string {
    if (!available) return '0%';
    return `${Math.min(100, Math.max(0, ((selected ?? 0) / available) * 100))}%`;
  }
</script>

<aside class="receipt" aria-label="Selection receipt">
  <svg class="tear" viewBox="0 0 312 6" preserveAspectRatio="none" aria-hidden="true">
    <path d={tear} fill="var(--bg-raised)" />
  </svg>

  <div class="ticket">
    <div class="head">
      <span class="t-caption">Receipt</span>
      <span class="spacer"></span>
      <span class="t-mono-s stamp">{stamp.id} · {stamp.when}</span>
    </div>

    <div class="rule"></div>

    <p class="t-mono-s meta">
      {view.sources.length}
      {view.sources.length === 1 ? 'source' : 'sources'} · {(view.totalFiles ?? 0).toLocaleString(
        'en-US',
      )} files
    </p>

    <div class="by-category">
      <span class="t-caption">By category</span>
      {#each categoryRows as category (category.category)}
        <div class="category">
          <span
            class="swatch"
            style:background={`var(--cat-${category.category}, var(--cat-other))`}
            aria-hidden="true"
          ></span>
          <span class="t-body label">{category.label}</span>
          <span class="meter" aria-hidden="true">
            <span
              class="meter-fill"
              style:width={fill(category.selected.bytes, category.available.bytes)}
              style:background={`var(--cat-${category.category}, var(--cat-other))`}
            ></span>
          </span>
          <span class="t-mono-s amount">{category.selected.text}</span>
        </div>
      {/each}
    </div>

    <span class="spacer"></span>

    <div class="total">
      <span class="t-caption">Total</span>
      <span class="spacer"></span>
      <span class="t-figure-m amount">{view.total.text}</span>
    </div>

    <Button kind={danger ? 'danger' : 'flush'} disabled={!ready} onclick={onflush}>
      <span>Flush {view.total.text}</span>
      <span class="shortcut"><KeyHint label="Ctrl ⏎" inherit /></span>
    </Button>

    <span class="t-mono-s dry">Shift + Ctrl ⏎ for a dry run</span>
  </div>
</aside>

<style>
  .receipt {
    display: flex;
    flex-direction: column;
    flex: none;
    width: 360px;
    padding: var(--space-24);
  }

  .tear {
    display: block;
    flex: none;
    width: 100%;
    height: 6px;
  }

  .ticket {
    display: flex;
    flex-direction: column;
    flex: 1;
    gap: var(--space-12);
    min-height: 670px;
    padding: var(--space-16) var(--space-20) var(--space-20);
    background: var(--bg-raised);
  }

  .head,
  .total {
    display: flex;
    align-items: baseline;
    gap: var(--space-8);
  }

  .head {
    min-height: 16px;
  }

  .stamp,
  .meta,
  .amount,
  .dry {
    color: var(--text-secondary);
  }

  .spacer {
    flex: 1;
  }

  .rule {
    flex: none;
    height: 1px;
    background: var(--line-hair);
  }

  .meta {
    margin: 0;
  }

  .by-category {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    padding-top: var(--space-4);
  }

  .category {
    display: grid;
    grid-template-columns: 8px minmax(0, 1fr) 64px auto;
    align-items: center;
    gap: var(--space-8);
    min-height: 21px;
  }

  .swatch {
    width: 8px;
    height: 8px;
  }

  .label {
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meter {
    height: 4px;
    overflow: hidden;
    background: var(--bg-sunken);
  }

  .meter-fill {
    display: block;
    height: 100%;
  }

  .amount {
    text-align: right;
    white-space: nowrap;
  }

  .total {
    min-height: 44px;
    color: var(--text-primary);
  }

  .total .amount {
    color: var(--text-primary);
  }

  .dry {
    display: block;
    min-height: 16px;
    text-align: center;
  }

  .shortcut {
    display: inline-flex;
    margin-left: var(--space-4);
  }
</style>
