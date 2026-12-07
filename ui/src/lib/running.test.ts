import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CleanView } from './api';
import { createDemoApi } from './api/demo';
import { RUNNING_CHECK_MS, ViewStore } from './view.svelte';

function store(state: 'ready' | 'idle', refreshed: (view: CleanView) => CleanView | null) {
  const demo = createDemoApi({ state, stepMs: 0 });
  const refreshRunning = vi.fn(async () => refreshed(demo.view));
  return { store: new ViewStore({ ...demo, refreshRunning }), refreshRunning };
}

const skipped = (store: ViewStore) =>
  store.view?.notices.filter((notice) => notice.kind === 'running').length ?? 0;

describe('running-application notices', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('follow the applications that run now, on focus and every few seconds', async () => {
    vi.useFakeTimers();
    let chromeRuns = true;
    const now = (view: CleanView): CleanView => ({
      ...view,
      notices: chromeRuns
        ? [
            ...view.notices,
            {
              kind: 'running',
              tag: 'SKIPPED',
              message: 'Google Chrome is left alone: chrome.exe is running.',
              action: null,
            },
          ]
        : view.notices,
    });
    const { store: s, refreshRunning } = store('ready', now);
    await s.start();
    expect(s.view?.state).toBe('ready');
    expect(skipped(s)).toBe(0);

    // Chrome started: the next check shows its notice.
    await vi.advanceTimersByTimeAsync(RUNNING_CHECK_MS);
    expect(refreshRunning).toHaveBeenCalledTimes(1);
    expect(skipped(s)).toBe(1);

    // Closed, then back to flushr: the notice goes at once.
    chromeRuns = false;
    window.dispatchEvent(new Event('focus'));
    await vi.waitFor(() => expect(skipped(s)).toBe(0));
    expect(refreshRunning).toHaveBeenCalledTimes(2);
    s.stop();
    await vi.advanceTimersByTimeAsync(RUNNING_CHECK_MS * 2);
    expect(refreshRunning).toHaveBeenCalledTimes(2);
  });

  it('are not checked before a scan', async () => {
    vi.useFakeTimers();
    const { store: s, refreshRunning } = store('idle', () => null);
    await s.start();
    await vi.advanceTimersByTimeAsync(RUNNING_CHECK_MS * 2);
    window.dispatchEvent(new Event('focus'));
    expect(refreshRunning).not.toHaveBeenCalled();
    s.stop();
  });
});
