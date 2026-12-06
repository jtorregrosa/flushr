import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import { createDemoApi } from '../api/demo';
import Receipt from './Receipt.svelte';

function handlers() {
  return {
    onflush: vi.fn(),
    onconfirm: vi.fn(),
    oncancel: vi.fn(),
    onscan: vi.fn(),
    onretry: vi.fn(),
  };
}

describe('Receipt', () => {
  it('shows the selected total and fires the flush intent', async () => {
    const on = handlers();
    render(Receipt, { props: { view: createDemoApi().view, ...on } });

    const flush = screen.getByRole('button', { name: /Flush 10.4 GiB/ });
    expect(flush).toBeEnabled();
    expect(screen.getByText(/143,374 files/)).toBeVisible();

    await fireEvent.click(flush);
    expect(on.onflush).toHaveBeenCalledOnce();
  });

  it('disables flushing when there is nothing to do', () => {
    render(Receipt, {
      props: { view: createDemoApi({ state: 'empty' }).view, ...handlers() },
    });

    expect(screen.getByRole('button', { name: /Flush 0 B/ })).toBeDisabled();
  });

  it('asks for a hold when a selected option is irreversible', async () => {
    const api = createDemoApi();
    await api.setOption('system', 'recycle_bin', true);
    const on = handlers();
    render(Receipt, { props: { view: api.view, risky: true, ...on } });

    const hold = screen.getByRole('button', { name: /Hold to flush/ });
    expect(hold).toHaveClass('danger');
    await fireEvent.click(hold);
    expect(on.onconfirm).not.toHaveBeenCalled();
    expect(on.onflush).not.toHaveBeenCalled();
  });

  it('prints the receipt while flushing and offers Cancel', async () => {
    const api = createDemoApi({ stepMs: 1_000_000 });
    await api.startFlush(false, false);
    const on = handlers();
    render(Receipt, { props: { view: api.view, ...on } });

    expect(screen.getByText('Freed')).toBeVisible();
    expect(screen.getByText(/Esc to cancel/)).toBeVisible();
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(on.oncancel).toHaveBeenCalledOnce();
  });

  it('seals the receipt when skipped sources remain and offers Retry', async () => {
    const api = createDemoApi({
      stepMs: 0,
      blocked: { google_chrome: 'chrome.exe is running' },
    });
    await api.startFlush(false, false);
    await vi.waitFor(() => expect(api.view.state).toBe('error'));
    const on = handlers();
    render(Receipt, { props: { view: api.view, ...on } });

    expect(screen.getAllByText('skipped').length).toBeGreaterThan(0);
    await fireEvent.click(screen.getByRole('button', { name: /Retry/ }));
    expect(on.onretry).toHaveBeenCalledOnce();
    await fireEvent.click(screen.getByRole('button', { name: 'Scan again' }));
    expect(on.onscan).toHaveBeenCalledOnce();
  });
});
