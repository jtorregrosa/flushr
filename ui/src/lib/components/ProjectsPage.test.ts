import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { createDemoApi } from '../api/demo';
import { ViewStore } from '../view.svelte';
import ProjectsPage from './ProjectsPage.svelte';

async function open() {
  const store = new ViewStore(createDemoApi());
  await store.start();
  await store.openProjects();
  const { projects, view } = store;
  if (!projects || !view) throw new Error('projects did not load');
  render(ProjectsPage, { props: { store, projects, view } });
  return store;
}

describe('ProjectsPage', () => {
  it('shows idle projects on and active ones off, grouped by folder', async () => {
    const store = await open();
    expect(screen.getByText('C:\\Repositories')).toBeVisible();
    expect(screen.getByText(/^3 of 5 projects are idle for more than 30 days\./)).toBeVisible();
    expect(screen.getByRole('switch', { name: /^nutria:/ })).toHaveAttribute(
      'aria-checked',
      'true',
    );
    expect(screen.getByRole('switch', { name: /^flushr:/ })).toHaveAttribute(
      'aria-checked',
      'false',
    );
    expect(screen.getByText('All fixed drives')).toBeVisible();
    expect(store.view?.sources.find((source) => source.id === 'projects')?.detail).toBe(
      '3 of 5 projects on',
    );
  });

  it('adds an active project with Space and keeps the receipt in step', async () => {
    const store = await open();
    const before = store.view?.total.bytes ?? 0;
    const flushr = screen.getByRole('switch', { name: /^flushr:/ });
    flushr.focus();
    await fireEvent.keyDown(flushr, { key: ' ' });
    await waitFor(() =>
      expect(store.projects?.groups[0]?.projects.find((p) => p.name === 'flushr')?.on).toBe(true),
    );
    expect(store.view?.total.bytes ?? 0).toBeGreaterThan(before);
  });

  it('opens a project with Enter and switches one folder', async () => {
    const store = await open();
    const nutria = screen.getByRole('switch', { name: /^nutria:/ });
    nutria.focus();
    await fireEvent.keyDown(nutria, { key: 'Enter' });
    expect(store.openProject).toBe('C:\\Repositories\\nutria');
  });

  it('turns a kind chip off for every project', async () => {
    const store = await open();
    await fireEvent.click(screen.getByRole('button', { name: /^node_modules/ }));
    await waitFor(() =>
      expect(store.projects?.kinds.find((kind) => kind.id === 'node_modules')?.on).toBe(false),
    );
    const nutria = store.projects?.groups[0]?.projects.find((p) => p.name === 'nutria');
    expect(nutria?.artifacts.find((a) => a.kind === 'node_modules')?.on).toBe(false);
  });

  it('changes the idle threshold', async () => {
    const store = await open();
    await fireEvent.change(screen.getByRole('combobox', { name: 'Idle for more than' }), {
      target: { value: '90' },
    });
    await waitFor(() => expect(store.projects?.idleDays).toBe(90));
    expect(store.projects?.idleCount).toBe(2);
  });
  it('goes back to the Clean view from its Back button', async () => {
    const store = await open();
    expect(store.screen).toBe('projects');
    await fireEvent.click(screen.getByRole('button', { name: 'Back' }));
    await waitFor(() => expect(store.screen).toBe('clean'));
  });
});
