import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import App from './App.svelte';

describe('App after a flush', () => {
  it('keeps the source list usable and a toggle returns to the Clean view', async () => {
    const { container } = render(App);
    const list = () => container.querySelector('.list');
    await waitFor(() => expect(screen.getByRole('button', { name: /^Flush / })).toBeEnabled());

    // A dry run seals the receipt without a hold.
    await fireEvent.keyDown(window, { key: 'Enter', ctrlKey: true, shiftKey: true });
    await waitFor(() => expect(screen.getByRole('button', { name: 'Scan again' })).toBeVisible(), {
      timeout: 5000,
    });
    expect(list()).not.toHaveAttribute('inert');

    // A row expands and the receipt stays sealed.
    const edge = screen.getByRole('switch', { name: /Microsoft Edge/ });
    await fireEvent.click(edge);
    await waitFor(() => expect(edge).toHaveAttribute('aria-expanded', 'true'));
    expect(screen.getByRole('button', { name: 'Scan again' })).toBeVisible();

    // A toggle closes the sealed receipt.
    const toggle = edge.querySelector('.hit');
    expect(toggle).not.toBeNull();
    await fireEvent.click(toggle as Element);
    await waitFor(() => expect(screen.getByRole('button', { name: /^Flush / })).toBeVisible());
    expect(screen.queryByRole('button', { name: 'Scan again' })).toBeNull();
    expect(screen.getByRole('switch', { name: /Microsoft Edge/ })).toHaveAttribute(
      'aria-checked',
      'false',
    );
  });
});
