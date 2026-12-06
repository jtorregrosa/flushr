<script lang="ts">
  import { onMount } from 'svelte';
  import type { BrandMotion } from '../brand';
  import { windowControls, type WindowControls } from '../window';
  import BrandLockup from './BrandLockup.svelte';
  import CommandField from './CommandField.svelte';

  /**
   * The top bar is also the title bar (the window has no native decorations): its empty
   * parts drag the window, a double-click maximizes or restores it, and the caption buttons
   * close the row. On the Settings screen the ghost action reads *Back*. The lockup plays
   * `motion`, which follows the app's activity.
   */
  let {
    back = false,
    motion = 'rest',
    onaction,
    onsearch,
    controls = windowControls(),
  }: {
    back?: boolean;
    motion?: BrandMotion;
    onaction: () => void;
    onsearch: () => void;
    controls?: WindowControls | null;
  } = $props();

  let maximized = $state(false);

  onMount(() => {
    if (!controls) return;
    const sync = () => {
      void controls.isMaximized().then((value) => {
        maximized = value;
      });
    };
    sync();
    let unlisten: (() => void) | null = null;
    let disposed = false;
    void controls.onResized(sync).then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  });
</script>

<header class="topbar" class:framed={controls !== null} data-tauri-drag-region>
  <span class="brand" data-tauri-drag-region><BrandLockup {motion} /></span>
  <span class="spacer" data-tauri-drag-region></span>
  <CommandField onopen={onsearch} />
  <button
    class="settings t-label"
    type="button"
    title={back ? 'Back (Esc)' : 'Settings (Ctrl ,)'}
    onclick={onaction}
  >
    {back ? 'Back' : 'Settings'}
  </button>

  {#if controls}
    <div class="caption" role="group" aria-label="Window">
      <button
        type="button"
        class="caption-button"
        aria-label="Minimize"
        title="Minimize"
        tabindex="-1"
        onclick={() => void controls.minimize()}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M0 5.5h10" stroke="currentColor" />
        </svg>
      </button>
      <button
        type="button"
        class="caption-button"
        aria-label={maximized ? 'Restore' : 'Maximize'}
        title={maximized ? 'Restore' : 'Maximize'}
        tabindex="-1"
        onclick={() => void controls.toggleMaximize()}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
          {#if maximized}
            <path d="M2.5 2.5V.5h7v7h-2" stroke="currentColor" />
            <rect x=".5" y="2.5" width="7" height="7" stroke="currentColor" />
          {:else}
            <rect x=".5" y=".5" width="9" height="9" stroke="currentColor" />
          {/if}
        </svg>
      </button>
      <button
        type="button"
        class="caption-button close"
        aria-label="Close"
        title="Close"
        tabindex="-1"
        onclick={() => void controls.close()}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M.5.5l9 9M9.5.5l-9 9" stroke="currentColor" />
        </svg>
      </button>
    </div>
  {/if}
</header>

<style>
  .topbar {
    display: flex;
    align-items: center;
    flex: none;
    gap: var(--space-24);
    height: 48px;
    padding: 0 var(--space-16) 0 var(--space-24);
    border-bottom: 1px solid var(--line-hair);
    background: var(--bg-base);
    user-select: none;
  }

  /* The caption buttons sit flush against the window's right edge. */
  .topbar.framed {
    padding-right: 0;
  }

  .brand {
    display: flex;
    flex: none;
    align-items: center;
    align-self: stretch;
    color: var(--text-primary);
  }

  .spacer {
    flex: 1;
    align-self: stretch;
  }

  .settings {
    flex: none;
    min-height: 36px;
    padding: 0 var(--space-16);
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .settings:hover {
    background: var(--state-hover);
    color: var(--text-primary);
  }

  .caption {
    display: flex;
    flex: none;
    align-self: stretch;
  }

  .caption-button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 46px;
    height: 100%;
    padding: 0;
    border: 0;
    border-radius: var(--radius-none);
    background: transparent;
    color: var(--text-secondary);
    cursor: default;
  }

  .caption-button svg {
    shape-rendering: crispEdges;
  }

  .caption-button:hover {
    background: var(--state-hover);
    color: var(--text-primary);
  }

  .caption-button:active {
    background: var(--state-pressed);
  }

  .caption-button.close:hover {
    background: var(--risk-danger);
    color: var(--risk-on-danger);
  }
</style>
