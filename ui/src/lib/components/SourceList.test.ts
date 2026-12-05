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

  it('marks the row the scan is reading', () => {
    const view = createDemoApi({ state: 'scanning' }).view;
    render(SourceList, {
      props: {
        view,
        expanded: null,
        ontoggleSource: vi.fn(),
        ontoggleOption: vi.fn(),
        onexpand: vi.fn(),
        onrescan: vi.fn(),
      },
    });

    const label = view.progress?.sourceLabel;
    expect(label).toBeTruthy();
    const row = screen.getByRole('switch', { name: new RegExp(`^${label}:`) });
    expect(row.querySelector('[aria-label="Scanning"]')).not.toBeNull();
    expect(screen.getAllByLabelText('Scanning')).toHaveLength(1);
  });

  it('expands a source when the row is clicked', async () => {
    const { ontoggleSource, onexpand } = setup();
    const chrome = screen.getByRole('switch', { name: /^Google Chrome:/ });

    await fireEvent.click(chrome);

    expect(onexpand).toHaveBeenCalledWith('google_chrome');
    expect(ontoggleSource).not.toHaveBeenCalled();
  });

  it('switches a source only when its toggle is clicked', async () => {
    const { ontoggleSource, onexpand } = setup();
    const chrome = screen.getByRole('switch', { name: /^Google Chrome:/ });

    expect(chrome).toHaveAttribute('aria-checked', 'true');
    const toggle = chrome.querySelector('.hit');
    expect(toggle).not.toBeNull();
    await fireEvent.click(toggle as Element);

    expect(ontoggleSource).toHaveBeenCalledWith('google_chrome', false);
    expect(onexpand).not.toHaveBeenCalled();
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
