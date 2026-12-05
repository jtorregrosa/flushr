import { fireEvent, render, screen } from '@testing-library/svelte';
import { tick } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import { createDemoApi } from '../api/demo';
import SourceList from './SourceList.svelte';

function setup(expanded: string | null = null) {
  const view = createDemoApi().view;
  const ontoggleSource = vi.fn();
  const ontoggleOption = vi.fn();
  const onexpand = vi.fn();
  const onrescan = vi.fn();

  render(SourceList, {
    props: { view, expanded, ontoggleSource, ontoggleOption, onexpand, onrescan },
  });

  return { view, ontoggleSource, ontoggleOption, onexpand, onrescan };
}

describe('SourceList', () => {
  it('keeps a single row in the tab order', () => {
    setup();
    const switches = screen.getAllByRole('switch');
    expect(switches.filter((row) => row.getAttribute('tabindex') === '0')).toHaveLength(1);
  });

  it('switches a source on click', async () => {
    const { ontoggleSource } = setup();
    const chrome = screen.getByRole('switch', { name: /^Google Chrome:/ });

    expect(chrome).toHaveAttribute('aria-checked', 'true');
    await fireEvent.click(chrome);

    expect(ontoggleSource).toHaveBeenCalledWith('google_chrome', false);
  });

  it('expands a source with Enter and collapses with Escape', async () => {
    const { onexpand } = setup();
    const system = screen.getByRole('switch', { name: /^System:/ });
    system.focus();

    await fireEvent.keyDown(system, { key: 'Enter' });
    expect(onexpand).toHaveBeenCalledWith('system');

    await fireEvent.keyDown(system, { key: 'Escape' });
    expect(onexpand).toHaveBeenCalledTimes(1);
  });

  it('toggles the focused row with Space', async () => {
    const { ontoggleSource } = setup();
    const edge = screen.getByRole('switch', { name: /^Microsoft Edge:/ });
    edge.focus();

    await fireEvent.keyDown(edge, { key: ' ' });

    expect(ontoggleSource).toHaveBeenCalledWith('microsoft_edge', false);
  });

  it('moves focus with the arrow keys', async () => {
    setup();
    const system = screen.getByRole('switch', { name: /^System:/ });
    const chrome = screen.getByRole('switch', { name: /^Google Chrome:/ });
    system.focus();

    await fireEvent.keyDown(system, { key: 'ArrowDown' });
    await tick();

    expect(document.activeElement).toBe(chrome);
  });

  it('shows every option risk while the row is expanded', () => {
    setup('google_chrome');

    expect(screen.getByRole('switch', { name: /^Cache,/ })).toBeVisible();
    expect(screen.getByRole('switch', { name: /^Cookies,/ })).toBeVisible();
    expect(screen.getByText('SIGNS OUT')).toBeVisible();
    expect(screen.getByText('IRREVERSIBLE')).toBeVisible();
  });
});
