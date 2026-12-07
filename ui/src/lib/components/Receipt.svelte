<script lang="ts">
  import type { CleanView } from '../api';
  import Button from './Button.svelte';
  import HoldButton from './HoldButton.svelte';
  import KeyHint from './KeyHint.svelte';

  let {
    view,
    risky = false,
    held = false,
    onflush,
    onconfirm,
    onconfirming,
    oncancel,
    onscan,
    onretry,
  }: {
    view: CleanView;
    risky?: boolean;
    held?: boolean;
    onflush: () => void;
    onconfirm: () => void;
    onconfirming?: (active: boolean) => void;
    oncancel: () => void;
    onscan: () => void;
    onretry: () => void;
  } = $props();

  const flush = $derived(view.flush);
  const running = $derived(view.state === 'flushing');
  const finished = $derived(view.state === 'done' || view.state === 'error');

  const categoryRows = $derived(
    view.categories.filter((category) => (category.available.bytes ?? 0) > 0).slice(0, 6),
  );
  const danger = $derived(
    view.sources.some((source) => source.on && source.risk?.level === 'danger'),
  );
  const ready = $derived(view.state === 'ready');

  const stamp = $derived.by(() => {
    const seconds = finished && flush?.finishedAt ? flush.finishedAt : view.scannedAt;
    if (!seconds) return { id: '#----', when: 'not scanned' };
    const at = new Date(seconds * 1000);
    const pad = (value: number) => String(value).padStart(2, '0');
    const month = pad(at.getMonth() + 1);
    const day = pad(at.getDate());
    const time = `${pad(at.getHours())}:${pad(at.getMinutes())}`;
    return {
      id: `#${month}${day}`,
      when: finished ? `sealed ${time}` : `${month}.${day} ${time}`,
    };
  });

  const meta = $derived.by(() => {
    if (flush) {
      const total = flush.sources;
      const noun = total === 1 ? 'source' : 'sources';
      const sources =
        finished && flush.sourcesDone < total
          ? `${flush.sourcesDone} of ${total} ${noun}`
          : `${total} ${noun}`;
      return `${sources} · ${(flush.files ?? 0).toLocaleString('en-US')} files`;
    }
    const count = view.sources.length;
    if (view.state === 'idle')
      return `${count} ${count === 1 ? 'source' : 'sources'} · not measured`;
    return `${count} ${count === 1 ? 'source' : 'sources'} · ${(view.totalFiles ?? 0).toLocaleString('en-US')} files`;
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

<aside class="receipt" aria-label={flush ? 'Flush receipt' : 'Selection receipt'}>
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

    {#if flush}
      <ul class="items" aria-label="Flushed sources" aria-live="polite">
        {#each flush.lines as line (line.id)}
          <li
            class="item"
            class:waiting={line.state === 'pending' || line.state === 'running'}
            class:problem={line.state === 'skipped' || line.state === 'failed'}
            title={line.reason ? `${line.label} · ${line.reason}` : line.label}
          >
            <span class="t-body name">{line.label}</span>
            <span class="leader" aria-hidden="true"></span>
            <span class="t-mono-s size">
              {#if line.state === 'skipped'}skipped{:else if line.state === 'failed'}failed{:else}{line
                  .size.text}{/if}
            </span>
          </li>
        {/each}
      </ul>

      <div class="rule"></div>
      <p class="t-mono-s meta">{meta}</p>
    {:else}
      <p class="t-mono-s meta">{meta}</p>

      {#if categoryRows.length > 0}<div class="by-category">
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
        </div>{/if}
    {/if}

    <span class="spacer"></span>

    <div class="total">
      <span class="t-caption">{flush ? 'Freed' : 'Total'}</span>
      <span class="spacer"></span>
      <span class="t-figure-m amount">{flush ? flush.freed.text : view.total.text}</span>
    </div>

    {#if running}
      <Button kind="secondary" onclick={oncancel}>Cancel</Button>
      <span class="t-mono-s dry">Esc to cancel · can't be undone</span>
    {:else if finished}
      {#if flush?.retry}
        <Button kind="secondary" onclick={onretry}>{flush.retry}</Button>
        <Button kind="ghost" onclick={onscan}>Scan again</Button>
      {:else}
        <Button kind="secondary" onclick={onscan}>Scan again</Button>
      {/if}
    {:else if view.state === 'idle'}
      <Button kind="secondary" onclick={onscan}>Scan</Button>
      <span class="t-mono-s dry">Measures only · deletes nothing</span>
    {:else if risky}
      <HoldButton
        total={view.total.text}
        mode={view.confirm === 'type' ? 'type' : 'hold'}
        {held}
        disabled={!ready}
        {onconfirm}
        onstate={onconfirming}
      />
      <span class="t-mono-s dry danger-note">
        Includes irreversible items. {view.confirm === 'type'
          ? 'Type to confirm.'
          : 'Hold to confirm.'}
      </span>
    {:else}
      <Button kind={danger ? 'danger' : 'flush'} disabled={!ready} onclick={onflush}>
        <span>Flush {view.total.text}</span>
        <span class="shortcut"><KeyHint label="Ctrl ⏎" inherit /></span>
      </Button>
      <span class="t-mono-s dry">Shift + Ctrl ⏎ for a dry run</span>
    {/if}
  </div>
</aside>

<style>
  .receipt {
    display: flex;
    flex-direction: column;
    flex: none;
    width: 360px;
    min-height: 0;
    overflow-x: hidden;
    overflow-y: auto;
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
    flex: 1 0 auto;
    gap: var(--space-12);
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

  .items {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .item {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    min-height: 21px;
    color: var(--text-primary);
  }

  .item.waiting {
    color: var(--text-secondary);
  }

  .item.problem {
    color: var(--risk-danger);
  }

  /* A long label is cut with an ellipsis (its full text is the line's title); the size
     never moves. */
  .item .name {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    color: inherit;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .leader {
    flex: 1;
    min-width: 8px;
    border-bottom: 1px dotted var(--line-hair);
  }

  .item .size {
    flex: none;
    color: inherit;
    white-space: nowrap;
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

  .danger-note {
    color: var(--risk-danger);
  }

  .shortcut {
    display: inline-flex;
    margin-left: var(--space-4);
  }
</style>
