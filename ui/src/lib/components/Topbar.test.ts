import { fireEvent, render, screen } from '@testing-library/svelte';
import { tick } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import type { WindowControls } from '../window';
import Topbar from './Topbar.svelte';

function fake(maximized = false): WindowControls & { state: { maximized: boolean } } {
  const state = { maximized };
  return {
    state,
    minimize: vi.fn(async () => {}),
    toggleMaximize: vi.fn(async () => {
      state.maximized = !state.maximized;
    }),
    close: vi.fn(async () => {}),
    isMaximized: vi.fn(async () => state.maximized),
    onResized: vi.fn(async () => () => {}),
  };
}

describe('Topbar', () => {
  it('hides the caption buttons outside the app', () => {
    render(Topbar, { props: { onaction: vi.fn(), onsearch: vi.fn(), controls: null } });
    expect(screen.queryByRole('button', { name: 'Close' })).toBeNull();
  });

  it('drives the window from the caption buttons', async () => {
    const controls = fake();
    render(Topbar, { props: { onaction: vi.fn(), onsearch: vi.fn(), controls } });

    await fireEvent.click(screen.getByRole('button', { name: 'Minimize' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Maximize' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Close' }));

    expect(controls.minimize).toHaveBeenCalledOnce();
    expect(controls.toggleMaximize).toHaveBeenCalledOnce();
    expect(controls.close).toHaveBeenCalledOnce();
  });

  it('offers Restore while maximized', async () => {
    render(Topbar, { props: { onaction: vi.fn(), onsearch: vi.fn(), controls: fake(true) } });
    await tick();
    await tick();
    expect(screen.getByRole('button', { name: 'Restore' })).toBeInTheDocument();
  });

  it('marks its empty parts as the drag region', () => {
    const { container } = render(Topbar, {
      props: { onaction: vi.fn(), onsearch: vi.fn(), controls: fake() },
    });
    expect(container.querySelector('header')).toHaveAttribute('data-tauri-drag-region');
  });

  it('starts with the one-colour lockup, named flushr, inside the drag region', () => {
    render(Topbar, { props: { onaction: vi.fn(), onsearch: vi.fn(), controls: fake() } });
    const lockup = screen.getByRole('img', { name: 'flushr' });

    expect(lockup.parentElement).toHaveAttribute('data-tauri-drag-region');
    expect(lockup).toHaveAttribute('fill', 'currentColor');
    const fills = [lockup, ...lockup.querySelectorAll('*')]
      .map((node) => node.getAttribute('fill'))
      .filter((fill) => fill !== null);
    expect(fills).toEqual(['currentColor']);
  });

  it('hands the motion to the lockup', async () => {
    vi.useFakeTimers();
    try {
      render(Topbar, {
        props: { onaction: vi.fn(), onsearch: vi.fn(), controls: null, motion: 'scan' },
      });
      vi.advanceTimersByTime(1350);
      await tick();
      expect(screen.getByRole('img', { name: 'flushr' })).toHaveAttribute('data-motion', 'scan');
    } finally {
      vi.useRealTimers();
    }
  });
});
