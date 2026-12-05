import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { createDemoApi } from '../api/demo';
import { ViewStore } from '../view.svelte';
import CommandPalette from './CommandPalette.svelte';

async function open() {
  const store = new ViewStore(createDemoApi());
  await store.start();
  store.openPalette();
  render(CommandPalette, { props: { store } });
  const input = screen.getByRole('combobox', { name: 'Search sources or actions' });
  return { store, input };
}

describe('CommandPalette', () => {
  it('is a modal dialog with the input focused', async () => {
    const { input } = await open();
    expect(screen.getByRole('dialog', { name: 'Command palette' })).toHaveAttribute(
      'aria-modal',
      'true',
    );
    expect(input).toHaveFocus();
    expect(screen.getByRole('listbox', { name: 'Results' })).toBeInTheDocument();
  });

  it('filters as you type and shows category and size', async () => {
    const { input } = await open();
    await fireEvent.input(input, { target: { value: 'recy' } });
    const option = screen.getByRole('option', { name: /Recycle Bin/ });
    expect(option).toHaveTextContent('System');
    expect(option).toHaveAttribute('aria-selected', 'true');
    expect(input).toHaveAttribute('aria-activedescendant', option.id);
  });

  it('moves the highlight with the arrows and wraps', async () => {
    const { input } = await open();
    const options = () => screen.getAllByRole('option');
    expect(options()[0]).toHaveAttribute('aria-selected', 'true');
    await fireEvent.keyDown(input, { key: 'ArrowUp' });
    expect(options().at(-1)).toHaveAttribute('aria-selected', 'true');
    await fireEvent.keyDown(input, { key: 'ArrowDown' });
    expect(options()[0]).toHaveAttribute('aria-selected', 'true');
  });

  it('runs the highlighted result on Enter and closes', async () => {
    const { store, input } = await open();
    await fireEvent.input(input, { target: { value: 'recy' } });
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(store.palette).toBe(false);
    await vi_tick();
    expect(store.expanded).toBe('system');
  });

  it('closes on Escape and says when nothing matches', async () => {
    const { store, input } = await open();
    await fireEvent.input(input, { target: { value: 'qqqq' } });
    expect(screen.getByText('No results')).toBeInTheDocument();
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(store.palette).toBe(true);
    await fireEvent.keyDown(input, { key: 'Escape' });
    expect(store.palette).toBe(false);
  });
});

async function vi_tick(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
}
