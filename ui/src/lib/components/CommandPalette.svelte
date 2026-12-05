<script lang="ts">
  import { onMount } from 'svelte';
  import { entries, type Entry } from '../palette';
  import type { ViewStore } from '../view.svelte';
  import Icon from './Icon.svelte';
  import KeyHint from './KeyHint.svelte';

  let { store }: { store: ViewStore } = $props();

  let query = $state('');
  let index = $state(0);
  let input = $state<HTMLInputElement>();
  let panel = $state<HTMLDivElement>();

  const results = $derived(
    store.view
      ? entries(query, {
          view: store.view,
          screen: store.screen,
          risky: store.risky,
          actions: store,
        })
      : [],
  );
  const active = $derived(Math.min(index, Math.max(results.length - 1, 0)));
  const TITLES = { sources: 'Sources', actions: 'Actions' } as const;

  onMount(() => {
    const previous = document.activeElement;
    input?.focus();
    return () => {
      const now = document.activeElement;
      const free = !now || now === document.body || panel?.contains(now);
      if (previous instanceof HTMLElement && previous.isConnected && free) previous.focus();
    };
  });

  $effect(() => {
    document.getElementById(`palette-option-${active}`)?.scrollIntoView?.({ block: 'nearest' });
  });

  function choose(entry: Entry): void {
    store.closePalette();
    entry.run();
  }

  function move(step: number): void {
    if (results.length === 0) return;
    index = (active + step + results.length) % results.length;
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      store.closePalette();
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      event.stopPropagation();
      move(event.key === 'ArrowDown' ? 1 : -1);
    } else if (event.key === 'Enter' && !event.ctrlKey && !event.metaKey) {
      event.preventDefault();
      event.stopPropagation();
      const entry = results[active];
      if (entry) choose(entry);
    } else if (event.key === 'Tab') {
      event.preventDefault();
    }
  }
</script>

<div
  class="scrim"
  role="presentation"
  onpointerdown={(event) => {
    if (event.target === event.currentTarget) store.closePalette();
  }}
>
  <div class="panel" role="dialog" aria-modal="true" aria-label="Command palette" bind:this={panel}>
    <div class="input">
      <Icon name="search" />
      <input
        bind:this={input}
        bind:value={query}
        class="query t-body"
        type="text"
        role="combobox"
        aria-label="Search sources or actions"
        aria-expanded="true"
        aria-controls="palette-results"
        aria-autocomplete="list"
        aria-activedescendant={results.length > 0 ? `palette-option-${active}` : undefined}
        placeholder="Search sources or actions…"
        autocomplete="off"
        spellcheck="false"
        oninput={() => (index = 0)}
        {onkeydown}
      />
      <KeyHint label="Esc" />
    </div>

    <div
      id="palette-results"
      class="results"
      role="listbox"
      aria-label="Results"
      tabindex="-1"
      onmousedown={(event) => event.preventDefault()}
    >
      {#each results as entry, position (entry.id)}
        {#if position === 0 || results[position - 1]?.section !== entry.section}
          <div class="section t-caption" role="presentation">{TITLES[entry.section]}</div>
        {/if}
        <div
          id={`palette-option-${position}`}
          class="result"
          class:active={position === active}
          role="option"
          aria-selected={position === active}
          tabindex="-1"
          onpointerenter={() => (index = position)}
          onclick={() => choose(entry)}
          onkeydown={() => undefined}
        >
          <span class="label t-label">{entry.label}</span>
          {#if entry.detail}<span class="detail t-body">{entry.detail}</span>{/if}
          <span class="spacer"></span>
          {#if entry.meta}<span class="meta t-mono-s">{entry.meta}</span>{/if}
        </div>
      {:else}
        <p class="none t-body" role="presentation">No results</p>
      {/each}
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    z-index: 20;
    inset: 0;
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: 64px;
    background: var(--overlay-scrim);
  }

  .panel {
    display: flex;
    flex-direction: column;
    width: 560px;
    max-width: calc(100% - var(--space-32));
    max-height: calc(100% - 96px);
    padding-bottom: var(--space-8);
    border: 1px solid var(--line-hair);
    background: var(--bg-raised);
    color: var(--text-primary);
  }

  .input {
    display: flex;
    align-items: center;
    flex: none;
    gap: var(--space-12);
    height: 48px;
    padding: 0 var(--space-16);
    color: var(--text-secondary);
  }

  .query {
    flex: 1;
    min-width: 0;
    padding: 0;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--text-primary);
  }

  .query::placeholder {
    color: var(--text-secondary);
  }

  .results {
    display: flex;
    flex-direction: column;
    overflow-y: auto;
    outline: none;
  }

  .section {
    display: flex;
    align-items: center;
    flex: none;
    height: 32px;
    padding: 0 var(--space-16);
    color: var(--text-secondary);
  }

  .result {
    display: flex;
    align-items: center;
    flex: none;
    gap: var(--space-12);
    min-height: 40px;
    padding: 0 var(--space-16);
    cursor: pointer;
  }

  .result.active {
    background: var(--bg-sunken);
  }

  .label {
    color: var(--text-primary);
    white-space: nowrap;
  }

  .detail,
  .meta {
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .detail {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .spacer {
    flex: 1;
  }

  .none {
    margin: 0;
    padding: var(--space-8) var(--space-16);
    color: var(--text-secondary);
  }
</style>
