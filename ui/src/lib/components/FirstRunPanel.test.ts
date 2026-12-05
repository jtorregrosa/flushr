import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { createDemoApi, type DemoOptions } from '../api/demo';
import { ViewStore } from '../view.svelte';
import FirstRunPanel from './FirstRunPanel.svelte';

async function open(options: DemoOptions = {}) {
  const store = new ViewStore(createDemoApi({ firstRun: true, ...options }));
  await store.start();
  const view = store.view;
  if (!view) throw new Error('view did not load');
  render(FirstRunPanel, {
    props: {
      view,
      onbrowser: (id: string) => void store.chooseBrowser(id),
      onsessions: () => void store.keepSessions(),
      onexpert: (on: boolean) => void store.setExpert(on),
      oncontinue: () => void store.finishFirstRun(),
    },
  });
  return store;
}

describe('FirstRunPanel', () => {
  it('asks the three questions', async () => {
    await open();
    expect(screen.getByText('Which browser do you use most?')).toBeInTheDocument();
    expect(screen.getByText('Keep you signed in?')).toBeInTheDocument();
    expect(screen.getByText('Show expert options?')).toBeInTheDocument();
  });

  it('offers the browsers found and remembers the choice', async () => {
    const store = await open();
    const select = screen.getByRole('combobox', { name: 'Main browser' });
    expect(screen.getByRole('option', { name: 'Google Chrome' })).toBeInTheDocument();
    await fireEvent.change(select, { target: { value: 'microsoft_edge' } });
    await waitFor(() => expect(store.view?.firstRun?.mainBrowser).toBe('microsoft_edge'));
    const browsers = store.view?.sources.filter((s) => s.category === 'browsers');
    expect(browsers?.[0]?.id).toBe('microsoft_edge');
  });

  it('offers every known browser before any scan', async () => {
    await open({ state: 'idle' });
    expect(screen.getByRole('option', { name: 'No preference' })).toBeInTheDocument();
    expect(screen.getByRole('option', { name: 'Google Chrome' })).toBeInTheDocument();
    expect(screen.getByRole('option', { name: 'Microsoft Edge' })).toBeInTheDocument();
  });

  it('turns expert mode on at once', async () => {
    const store = await open();
    await fireEvent.click(screen.getByRole('switch', { name: 'Show expert options?' }));
    await waitFor(() => expect(store.view?.firstRun?.expert).toBe(true));
  });

  it('opens the cookie picker on Yes', async () => {
    const store = await open();
    await fireEvent.click(screen.getByRole('radio', { name: 'Yes' }));
    await waitFor(() => expect(store.screen).toBe('settings'));
    await waitFor(() => expect(store.picking).toBe(true));
  });

  it('Continue ends the first run', async () => {
    const store = await open();
    await fireEvent.click(screen.getByRole('button', { name: 'Continue' }));
    await waitFor(() => expect(store.view?.firstRun).toBeNull());
  });
});
