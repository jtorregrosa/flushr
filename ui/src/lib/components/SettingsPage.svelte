<script lang="ts">
  import type { SettingsView } from '../api';
  import type { ViewStore } from '../view.svelte';
  import BackButton from './BackButton.svelte';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import Segmented from './Segmented.svelte';
  import Select from './Select.svelte';
  import SettingRow from './SettingRow.svelte';

  let { store, settings }: { store: ViewStore; settings: SettingsView } = $props();

  const SECTIONS = [
    { id: 'general', label: 'General' },
    { id: 'cleaning', label: 'Cleaning' },
    { id: 'cookies', label: 'Cookies to keep' },
    { id: 'locations', label: 'Custom locations' },
    { id: 'updates', label: 'Updates' },
    { id: 'advanced', label: 'Advanced' },
  ];

  const THEME = [
    { value: 'system', label: 'System' },
    { value: 'paper', label: 'Paper' },
    { value: 'ink', label: 'Ink' },
  ];
  const UNITS = [
    { value: 'iec', label: 'IEC' },
    { value: 'si', label: 'SI' },
  ];
  const LANGUAGE = [
    { value: 'auto', label: 'Auto · English' },
    { value: 'en', label: 'English' },
  ];
  const CONFIRM = [
    { value: 'hold', label: 'Hold 1.5 s' },
    { value: 'type', label: 'Type to confirm' },
  ];

  let typed = $state('');
  let active = $state('general');

  const set = (key: string, value: string | boolean) => void store.setSetting(key, String(value));

  function jump(id: string): void {
    active = id;
    document.getElementById(`settings-${id}`)?.scrollIntoView?.({ block: 'start' });
  }

  function addTyped(): void {
    const domain = typed.trim();
    if (!domain) return;
    void store.addSite(domain).then(() => {
      if (!store.settingsError) typed = '';
    });
  }

  const debugLogText = (dir?: string | null) =>
    'Adds detailed messages, file paths included, to the log.' +
    (dir ? ` Logs are kept in ${dir}.` : '');

  const count = (n: number, noun: string) => `${n} ${noun}${n === 1 ? '' : 's'}`;
  const noteOf = (kind: string) => kind.charAt(0).toUpperCase() + kind.slice(1);
</script>

<div class="page">
  <nav class="index" aria-label="Settings sections">
    <span class="back-row"><BackButton onclick={() => store.closeSettings()} /></span>
    <h1 class="t-title heading">Settings</h1>
    {#each SECTIONS as section (section.id)}
      <button
        type="button"
        class="entry t-label"
        class:active={active === section.id}
        aria-current={active === section.id ? 'location' : undefined}
        onclick={() => jump(section.id)}
      >
        {section.label}
      </button>
    {/each}
  </nav>

  <div class="content">
    <header class="head">
      <h2 class="t-title">Settings</h2>
      <p class="t-body hint">Changes apply as you make them. Esc goes back.</p>
    </header>

    {#if store.settingsError}
      <p class="error t-body" role="alert">{store.settingsError}</p>
    {/if}

    <section id="settings-general" aria-labelledby="h-general">
      <h3 id="h-general" class="t-caption section-title">General</h3>
      <SettingRow title="Theme" description="Follows the system unless you pick one.">
        <Segmented
          label="Theme"
          value={settings.general.theme}
          options={THEME}
          onchange={(value) => set('general.theme', value)}
        />
      </SettingRow>
      <SettingRow
        title="Size units"
        description="IEC counts 1 KiB as 1,024 bytes. SI counts 1 KiB as 1,000."
      >
        <Segmented
          label="Size units"
          value={settings.general.units}
          options={UNITS}
          onchange={(value) => set('general.units', value)}
        />
      </SettingRow>
      <SettingRow title="Language" description="Language of the interface.">
        <Select
          label="Language"
          value={settings.general.language}
          options={LANGUAGE}
          onchange={(value) => set('general.language', value)}
        />
      </SettingRow>
      <SettingRow
        title="Remember window size and position"
        checked={settings.general.rememberWindow}
        onchange={(on) => set('general.remember_window', on)}
      />
    </section>

    <section id="settings-cleaning" aria-labelledby="h-cleaning">
      <h3 id="h-cleaning" class="t-caption section-title">Cleaning</h3>
      <SettingRow
        title="Show only installed apps"
        description="Hides cleaners for apps that aren't on this computer."
        checked={settings.cleaning.onlyInstalled}
        onchange={(on) => set('cleaning.only_installed', on)}
      />
      <SettingRow
        title="Close after flushing"
        description="Quits flushr when a flush finishes."
        checked={settings.cleaning.closeAfterFlush}
        onchange={(on) => set('cleaning.close_after_flush', on)}
      />
      <SettingRow
        title="Confirm risky flushes"
        description="When the receipt includes data you can't get back, such as saved passwords."
      >
        <Segmented
          label="Confirm risky flushes"
          value={settings.cleaning.confirm}
          options={CONFIRM}
          onchange={(value) => set('cleaning.confirm', value)}
        />
      </SettingRow>
    </section>

    <section id="settings-cookies" aria-labelledby="h-cookies">
      <div class="title-row">
        <h3 id="h-cookies" class="t-caption section-title">Cookies to keep</h3>
        <span class="t-mono-s count">{count(settings.sites.length, 'site')}</span>
      </div>
      <p class="t-body intro">
        Cookies for these sites survive a flush, in every browser, so you stay signed in. Subdomains
        are included.
      </p>
      <ul class="list" aria-label="Sites to keep">
        {#each settings.sites as site (site.domain)}
          <li class="entry-row">
            <span class="t-mono value">{site.domain}</span>
            <span class="leader" aria-hidden="true"></span>
            <span class="t-mono-s note">{site.note}</span>
            <button
              type="button"
              class="remove"
              aria-label={`Stop keeping cookies for ${site.domain}`}
              onclick={() => void store.removeSite(site.domain)}
            >
              <Icon name="x" />
            </button>
          </li>
        {/each}
      </ul>
      <div class="actions">
        <Button
          kind="secondary"
          onclick={() => (store.picking ? store.closePicker() : void store.openPicker())}
        >
          {store.picking ? 'Done' : 'Add site'}
        </Button>
        {#if !store.picking}
          <span class="t-body hint">Pick from sites that have cookies on this computer.</span>
        {/if}
      </div>
      {#if store.picking}
        <div class="picker" role="group" aria-label="Add a site">
          <form
            class="typed"
            onsubmit={(event) => {
              event.preventDefault();
              addTyped();
            }}
          >
            <input
              class="t-mono"
              type="text"
              placeholder="example.com"
              aria-label="Domain to keep"
              autocomplete="off"
              spellcheck="false"
              bind:value={typed}
            />
            <Button kind="secondary" onclick={addTyped}>Add</Button>
          </form>
          {#if store.hosts === null}
            <p class="t-body hint">Reading the browsers…</p>
          {:else if store.hosts.length === 0}
            <p class="t-body hint">No cookies were found in the browsers on this computer.</p>
          {:else}
            <ul class="list" aria-label="Sites with cookies">
              {#each store.hosts as host (host.host)}
                <li class="entry-row">
                  <span class="t-mono value">{host.host}</span>
                  <span class="leader" aria-hidden="true"></span>
                  <span class="t-mono-s note">{host.browsers.join(' · ')}</span>
                  {#if host.kept}
                    <span class="t-mono-s kept">Kept</span>
                  {:else}
                    <button
                      type="button"
                      class="pick t-label"
                      aria-label={`Keep cookies for ${host.host}`}
                      onclick={() => void store.addSite(host.host)}
                    >
                      Keep
                    </button>
                  {/if}
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      {/if}
    </section>

    <section id="settings-locations" aria-labelledby="h-locations">
      <div class="title-row">
        <h3 id="h-locations" class="t-caption section-title">Custom locations</h3>
        <span class="t-mono-s count">{count(settings.locations.length, 'location')}</span>
      </div>
      <p class="t-body intro">
        Files or folders flushr may delete. They appear as Custom in the System group, off until you
        turn them on.
      </p>
      <ul class="list" aria-label="Custom locations">
        {#each settings.locations as location (location.path)}
          <li class="entry-row">
            <span class="kind"><Icon name={location.kind === 'file' ? 'file' : 'folder'} /></span>
            <span class="t-mono value">{location.path}</span>
            <span class="leader" aria-hidden="true"></span>
            <span class="t-mono-s note" class:danger={location.kind === 'protected'}>
              {noteOf(location.kind)}
            </span>
            <button
              type="button"
              class="remove"
              aria-label={`Remove ${location.path}`}
              onclick={() => void store.removeLocation(location.path)}
            >
              <Icon name="x" />
            </button>
          </li>
        {/each}
      </ul>
      <div class="actions">
        <Button kind="secondary" onclick={() => void store.pickLocation('folder')}>
          Add folder
        </Button>
        <Button kind="secondary" onclick={() => void store.pickLocation('file')}>Add file</Button>
      </div>
    </section>

    <section id="settings-updates" aria-labelledby="h-updates">
      <h3 id="h-updates" class="t-caption section-title">Updates</h3>
      <SettingRow
        title="Check for updates"
        description="Looks online and tells you. You choose whether to install."
        checked={settings.updates.check}
        onchange={(on) => set('updates.check', on)}
      />
      <SettingRow
        title="Include beta releases"
        checked={settings.updates.beta}
        onchange={(on) => set('updates.beta', on)}
      />
      <SettingRow
        title="Community cleaners"
        description="Downloads extra cleaner rules maintained by the community (winapp2.ini). Windows only."
        checked={settings.updates.communityCleaners}
        onchange={(on) => set('updates.community_cleaners', on)}
      />
    </section>

    <section id="settings-advanced" aria-labelledby="h-advanced">
      <h3 id="h-advanced" class="t-caption section-title">Advanced</h3>
      <SettingRow
        title="Debug log"
        description={debugLogText(settings.advanced.logDir)}
        checked={settings.advanced.debugLog}
        onchange={(on) => set('advanced.debug_log', on)}
      />
    </section>
  </div>
</div>

<style>
  .page {
    display: flex;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }

  .index {
    position: sticky;
    top: 0;
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--space-4);
    align-self: flex-start;
    width: 240px;
    padding: var(--space-24) var(--space-16);
  }

  .back-row {
    display: flex;
    margin: 0 0 var(--space-8) var(--space-4);
  }

  .heading {
    margin: 0 0 var(--space-12) var(--space-12);
    color: var(--text-primary);
  }

  .entry {
    min-height: 36px;
    padding: 0 var(--space-12);
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    text-align: left;
  }

  .entry:hover {
    background: var(--state-hover);
    color: var(--text-primary);
  }

  .entry.active {
    background: var(--bg-sunken);
    color: var(--text-primary);
  }

  .content {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-40);
    min-width: 0;
    max-width: 880px;
    padding: var(--space-24) var(--space-32) var(--space-64);
  }

  .head h2 {
    margin: 0;
    color: var(--text-primary);
  }

  .hint,
  .intro {
    margin: 0;
    color: var(--text-secondary);
  }

  .error {
    margin: 0;
    padding: var(--space-8) var(--space-12);
    border: 1px solid var(--risk-danger);
    border-radius: var(--radius-control);
    color: var(--risk-danger);
  }

  section {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    scroll-margin-top: var(--space-24);
  }

  .section-title {
    margin: 0;
    padding-bottom: var(--space-8);
    border-bottom: 1px solid var(--line-strong);
    color: var(--text-primary);
    text-transform: uppercase;
  }

  .title-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    border-bottom: 1px solid var(--line-strong);
  }

  .title-row .section-title {
    flex: 1;
    border: 0;
  }

  .count {
    color: var(--text-secondary);
  }

  .list {
    display: flex;
    flex-direction: column;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .entry-row {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    min-height: var(--row-compact);
    border-bottom: 1px solid var(--line-hair);
  }

  .value {
    color: var(--text-primary);
    overflow-wrap: anywhere;
  }

  .leader {
    flex: 1;
    min-width: var(--space-16);
    height: 10px;
    border-bottom: 1px dotted var(--line-hair);
  }

  .note,
  .kept {
    flex: none;
    color: var(--text-secondary);
  }

  .note.danger {
    color: var(--risk-danger);
  }

  .kind {
    display: inline-flex;
    flex: none;
    color: var(--text-secondary);
  }

  .remove,
  .pick {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    min-width: var(--target-min);
    min-height: var(--target-min);
    padding: 0 var(--space-8);
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .remove:hover,
  .pick:hover {
    background: var(--state-hover);
    color: var(--text-primary);
  }

  .actions {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    padding-top: var(--space-8);
  }

  .picker {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    padding: var(--space-12) var(--space-16);
    border: 1px solid var(--line-hair);
    border-radius: var(--radius-control);
    background: var(--bg-raised);
  }

  .typed {
    display: flex;
    gap: var(--space-12);
  }

  .typed input {
    flex: 1;
    min-width: 0;
    min-height: 36px;
    padding: 0 var(--space-12);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-control);
    background: var(--bg-base);
    color: var(--text-primary);
  }

  @media (max-width: 960px) {
    .page {
      flex-direction: column;
      overflow: visible;
    }

    .index {
      position: static;
      flex-flow: row wrap;
      width: auto;
    }

    .heading {
      display: none;
    }
  }
</style>
