<script lang="ts">
  import { onMount } from 'svelte';
  import { defaultApi } from './lib/api';
  import Hero from './lib/components/Hero.svelte';
  import NoticeRow from './lib/components/NoticeRow.svelte';
  import Receipt from './lib/components/Receipt.svelte';
  import SourceList from './lib/components/SourceList.svelte';
  import StatusBar from './lib/components/StatusBar.svelte';
  import Topbar from './lib/components/Topbar.svelte';
  import { ViewStore } from './lib/view.svelte';

  const store = new ViewStore(defaultApi());
  const view = $derived(store.view);

  onMount(() => {
    void store.start();
    return () => store.stop();
  });

  /** The flush flow arrives with #10; for now the intent is announced as an event. */
  function requestFlush(mode: 'flush' | 'dry'): void {
    if (!store.canFlush) return;
    window.dispatchEvent(new CustomEvent('flush-request', { detail: { mode } }));
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      requestFlush(event.shiftKey ? 'dry' : 'flush');
      return;
    }
    if (event.key === 'Escape' && store.view?.state === 'scanning') {
      event.preventDefault();
      void store.cancelScan();
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="shell">
  <Topbar />

  {#if view}
    <div class="body">
      <main class="main">
        <Hero {view} />

        {#each view.notices as notice, index (notice.kind + index)}
          <NoticeRow {notice} onaction={() => void store.restartElevated()} />
        {/each}

        {#if store.error}
          <p class="error t-body" role="alert">{store.error}</p>
        {/if}

        <SourceList
          {view}
          expanded={store.expanded}
          ontoggleSource={(source, on) => void store.setSource(source, on)}
          ontoggleOption={(source, option, on) => void store.setOption(source, option, on)}
          onexpand={(source) => store.toggleExpanded(source)}
          onrescan={() => void store.rescan()}
        />
      </main>

      <Receipt {view} onflush={() => requestFlush('flush')} />
    </div>

    <StatusBar
      status={view.status}
      units={view.units}
      theme={view.theme}
      oncycle={() => void store.cycleTheme()}
    />
  {:else}
    <div class="body">
      <main class="main">
        <p class="starting t-body">
          {store.error ? `Could not start: ${store.error}` : 'Measuring what can go…'}
        </p>
      </main>
    </div>
    <StatusBar />
  {/if}
</div>

<style>
  .shell {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100vh;
    overflow: hidden;
    background: var(--bg-base);
    color: var(--text-primary);
  }

  .body {
    display: flex;
    flex: 1;
    min-height: 0;
  }

  .main {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    overflow-y: auto;
  }

  .starting {
    margin: 0;
    padding: var(--space-32);
    color: var(--text-secondary);
  }

  .error {
    margin: 0 var(--space-16);
    padding: var(--space-8) var(--space-12);
    border: 1px solid var(--risk-danger);
    border-radius: var(--radius-control);
    color: var(--risk-danger);
  }

  @media (max-width: 960px) {
    .shell {
      height: auto;
      min-height: 100vh;
      overflow: visible;
    }

    .body {
      flex-direction: column;
      overflow: visible;
    }

    .main {
      overflow: visible;
    }
  }
</style>
