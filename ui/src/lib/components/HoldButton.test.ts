import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import HoldButton from './HoldButton.svelte';

describe('HoldButton', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('confirms only after the full hold', async () => {
    const onconfirm = vi.fn();
    render(HoldButton, { props: { total: '5.40 GiB', onconfirm } });

    const button = screen.getByRole('button', { name: /Hold to flush 5.40 GiB/ });
    await fireEvent.pointerDown(button);
    await vi.advanceTimersByTimeAsync(1_000);
    expect(onconfirm).not.toHaveBeenCalled();
    expect(screen.getByRole('button', { name: /Keep holding/ })).toBeVisible();

    await vi.advanceTimersByTimeAsync(600);
    expect(onconfirm).toHaveBeenCalledOnce();
  });

  it('does nothing when released early', async () => {
    const onconfirm = vi.fn();
    const onstate = vi.fn();
    render(HoldButton, { props: { total: '5.40 GiB', onconfirm, onstate } });

    const button = screen.getByRole('button', { name: /Hold to flush/ });
    await fireEvent.pointerDown(button);
    await vi.advanceTimersByTimeAsync(500);
    await fireEvent.pointerUp(button);
    await vi.advanceTimersByTimeAsync(2_000);

    expect(onconfirm).not.toHaveBeenCalled();
    expect(onstate).toHaveBeenLastCalledWith(false);
  });

  it('confirms by typing the phrase in type mode', async () => {
    vi.useRealTimers();
    const onconfirm = vi.fn();
    render(HoldButton, { props: { total: '5.40 GiB', mode: 'type', onconfirm } });

    await fireEvent.click(screen.getByRole('button', { name: /Flush 5.40 GiB…/ }));
    const input = screen.getByLabelText('Type flush to confirm');
    await fireEvent.input(input, { target: { value: 'flus' } });
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(onconfirm).not.toHaveBeenCalled();

    await fireEvent.input(input, { target: { value: 'Flush' } });
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(onconfirm).toHaveBeenCalledOnce();
  });
});
