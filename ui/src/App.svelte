<script lang="ts">
  import { onMount } from 'svelte';
  import { defaultApi } from './lib/api';
  import { brandMotion } from './lib/brand';
  import CommandPalette from './lib/components/CommandPalette.svelte';
  import Hero from './lib/components/Hero.svelte';
  import NoticeRow from './lib/components/NoticeRow.svelte';
  import ProjectsPage from './lib/components/ProjectsPage.svelte';
  import Receipt from './lib/components/Receipt.svelte';
  import SettingsPage from './lib/components/SettingsPage.svelte';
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

  let held = $state(false);

  const status = $derived.by(() => {
    if (view && store.confirming && view.state === 'ready') {
      return { kind: 'busy' as const, message: 'Confirming · release to cancel' };
    }
    const projects = store.screen === 'projects' ? store.projects : null;
    if (projects?.scanned && view && (view.state === 'ready' || view.state === 'empty')) {
      const noun = projects.projectCount === 1 ? 'project' : 'projects';
      return {
        kind: 'ready' as const,
        message: `Ready · ${projects.projectCount} ${noun} · ${projects.idleCount} idle · Space toggles · Esc goes back`,
      };
    }
    return view?.status;
  });

  /** Ctrl+Enter flushes a safe receipt at once and holds for a risky one. */
  function requestFlush(dry: boolean): void {
    if (!store.canFlush) return;
    if (dry) {
      void store.flush(true);
    } else if (!store.risky) {
      void store.flush(false);
    } else if (view?.confirm === 'hold') {
      held = true;
    }
  }

  function onkeyup(event: KeyboardEvent): void {
    if (event.key === 'Enter' || event.key === 'Control' || event.key === 'Meta') held = false;
  }

  const inSettings = $derived(store.screen === 'settings' && store.settings !== null);

  const inProjects = $derived(store.screen === 'projects' && store.projects !== null);

  /** The top bar action: Settings from the Clean view, Back from Settings and Projects. */
  function topbarAction(): void {
    if (store.screen === 'settings') store.closeSettings();
    else if (store.screen === 'projects') void store.closeProjects();
    else void store.openSettings();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key.toLowerCase() === 'k' && (event.ctrlKey || event.metaKey) && view) {
      event.preventDefault();
      store.togglePalette();
      return;
    }
    if (store.palette) return;
    if (event.key === ',' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      if (store.screen !== 'settings') void store.openSettings();
      return;
    }
    if (store.screen === 'settings') {
      if (event.key === 'Escape') {
        event.preventDefault();
        if (store.picking) store.closePicker();
        else store.closeSettings();
      }
      return;
    }
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      if (!event.repeat) requestFlush(event.shiftKey);
      return;
    }
    if (event.key === 'Escape' && store.flushing) {
      event.preventDefault();
      void store.cancelFlush();
      return;
    }
    if (event.key === 'Escape' && store.screen === 'projects') {
      event.preventDefault();
      void store.closeProjects();
      return;
    }
    if (event.key === 'Escape' && store.view?.state === 'scanning') {
      event.preventDefault();
      void store.cancelScan();
    }
  }
</script>

<svelte:window {onkeydown} {onkeyup} />

<div class="shell">
  <Topbar
    back={store.screen !== 'clean'}
    motion={brandMotion(view?.state, store.progress ?? view?.progress)}
    onaction={topbarAction}
    onsearch={() => store.openPalette()}
  />

  {#if view && inSettings && store.settings}
    <div class="body">
      <SettingsPage {store} settings={store.settings} />
    </div>

    <StatusBar
      status={view.status}
      units={view.units}
      theme={view.theme}
      oncycle={() => void store.cycleTheme()}
    />
  {:else if view}
    <div class="body">
      <main class="main">
        {#if inProjects && store.projects}
          <ProjectsPage {store} projects={store.projects} {view} />
          {#if store.error}
            <p class="error t-body" role="alert">{store.error}</p>
          {/if}
        {:else}
          <Hero {view} />

          {#each view.notices as notice, index (notice.kind + index)}
            <NoticeRow
              {notice}
              onaction={() =>
                void (notice.kind === 'update' ? store.installUpdate() : store.restartElevated())}
            />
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
            ondrill={() => void store.openProjects()}
            onrescan={() => void store.rescan()}
            locked={view.state === 'flushing' || view.state === 'done' || view.state === 'error'}
          />
        {/if}
      </main>

      <Receipt
        {view}
        risky={store.risky}
        {held}
        onflush={() => void store.flush(false)}
        onconfirm={() => {
          held = false;
          void store.flush(false, true);
        }}
        onconfirming={(active) => {
          store.confirming = active;
        }}
        oncancel={() => void store.cancelFlush()}
        onscan={() => void store.rescan()}
        onretry={() => void store.retry()}
      />
    </div>

    <StatusBar
      status={status ?? view.status}
      units={view.units}
      theme={view.theme}
      oncycle={() => void store.cycleTheme()}
    />
  {:else}
    <div class="body">
      <main class="main">
        <p class="starting t-body">
          {store.error ? `Could not start: ${store.error}` : 'Opening…'}
        </p>
      </main>
    </div>
    <StatusBar />
  {/if}

  {#if store.palette && view}
    <CommandPalette {store} />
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
