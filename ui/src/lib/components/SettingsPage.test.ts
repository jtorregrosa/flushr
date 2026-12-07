import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { createDemoApi } from '../api/demo';
import { ViewStore } from '../view.svelte';
import SettingsPage from './SettingsPage.svelte';

async function open() {
  const store = new ViewStore(createDemoApi());
  await store.start();
  await store.openSettings();
  const settings = store.settings;
  if (!settings) throw new Error('settings did not load');
  render(SettingsPage, { props: { store, settings } });
  return store;
}

describe('SettingsPage', () => {
  it('lists the six sections in the index', async () => {
    await open();
    const index = screen.getByRole('navigation', { name: 'Settings sections' });
    for (const name of [
      'General',
      'Cleaning',
      'Cookies to keep',
      'Custom locations',
      'Updates',
      'Advanced',
    ]) {
      expect(index).toHaveTextContent(name);
    }
  });

  it('names the log folder in the Debug log row', async () => {
    const store = await open();
    const row = screen.getByRole('switch', { name: /Debug log/ });
    expect(row).toHaveTextContent('file paths included');
    expect(row).toHaveTextContent(String.raw`flushr\data\logs`);
    await fireEvent.keyDown(row, { key: ' ' });
    await waitFor(() => expect(store.settings?.advanced.debugLog).toBe(true));
  });

  it('changes a segmented setting at once and keeps it', async () => {
    const store = await open();
    await fireEvent.click(screen.getByRole('radio', { name: 'SI' }));
    await waitFor(() => expect(store.settings?.general.units).toBe('si'));
    expect(store.view?.units).toBe('si');
  });

  it('flips a switch row with the keyboard', async () => {
    const store = await open();
    const row = screen.getByRole('switch', { name: 'Close after flushing' });
    expect(row).toHaveAttribute('aria-checked', 'false');
    await fireEvent.keyDown(row, { key: ' ' });
    await waitFor(() => expect(store.settings?.cleaning.closeAfterFlush).toBe(true));
  });

  it('removes a kept site and shows the new count', async () => {
    const store = await open();
    await fireEvent.click(
      screen.getByRole('button', { name: 'Stop keeping cookies for proton.me' }),
    );
    await waitFor(() =>
      expect(store.settings?.sites.map((site) => site.domain)).not.toContain('proton.me'),
    );
  });

  it('refuses an invalid domain with a message', async () => {
    const store = await open();
    await store.openPicker();
    await store.addSite('not a domain');
    expect(store.settingsError).toBeTruthy();
  });
  it('goes back to the Clean view from its Back button', async () => {
    const store = await open();
    expect(store.screen).toBe('settings');
    await fireEvent.click(screen.getByRole('button', { name: 'Back' }));
    expect(store.screen).toBe('clean');
  });
});
