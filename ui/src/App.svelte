<script lang="ts">
  import { isTauri } from '@tauri-apps/api/core';
  import { commands } from './lib/bindings';

  // Outside Tauri (plain `vite` in a browser) there is no IPC; show a placeholder.
  const info = isTauri() ? commands.appInfo() : Promise.resolve({ name: 'flushr', version: 'dev' });
</script>

<main class="shell">
  <header class="topbar">
    <span class="t-brand">flushr</span>
  </header>
  <section class="body">
    {#await info then app}
      <p class="t-caption meta">{app.name} {app.version}</p>
    {/await}
    <p class="t-body">Workspace ready. The Clean view lands with the clean-view change.</p>
  </section>
</main>

<style>
  .shell {
    display: flex;
    flex-direction: column;
    min-height: 100vh;
    background: var(--bg-base);
    color: var(--text-primary);
  }

  .topbar {
    display: flex;
    align-items: center;
    padding: var(--space-16) var(--space-24);
    border-bottom: 1px solid var(--line-hair);
  }

  .body {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    padding: var(--space-24);
  }

  .meta {
    color: var(--text-secondary);
  }
</style>
