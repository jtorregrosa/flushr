import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import { createDemoApi } from '../api/demo';
import Receipt from './Receipt.svelte';

describe('Receipt', () => {
  it('shows the selected total and fires the flush intent', async () => {
    const onflush = vi.fn();
    render(Receipt, { props: { view: createDemoApi().view, onflush } });

    const flush = screen.getByRole('button', { name: /Flush 5.40 GiB/ });
    expect(flush).toBeEnabled();
    expect(screen.getByText(/84,664 files/)).toBeVisible();

    await fireEvent.click(flush);
    expect(onflush).toHaveBeenCalledOnce();
  });

  it('disables flushing when there is nothing to do', () => {
    render(Receipt, { props: { view: createDemoApi({ state: 'empty' }).view, onflush: vi.fn() } });

    expect(screen.getByRole('button', { name: /Flush 0 B/ })).toBeDisabled();
  });

  it('turns the button danger when a selected option is irreversible', async () => {
    const api = createDemoApi();
    await api.setOption('system', 'recycle_bin', true);
    render(Receipt, { props: { view: api.view, onflush: vi.fn() } });

    expect(screen.getByRole('button', { name: /Flush/ })).toHaveClass('danger');
  });
});
