import { describe, expect, it } from 'vitest';
import { createDemoApi } from './api/demo';
import { ViewStore } from './view.svelte';

describe('update notice', () => {
  it('shows the notice and clears it after installing', async () => {
    const store = new ViewStore(createDemoApi({ update: true }));
    await store.start();
    expect(store.view?.notices.some((notice) => notice.kind === 'update')).toBe(true);
    await store.installUpdate();
    expect(store.view?.notices.some((notice) => notice.kind === 'update')).toBe(false);
  });

  it('shows nothing when no newer version was found', async () => {
    const store = new ViewStore(createDemoApi());
    await store.start();
    expect(store.view?.notices.some((notice) => notice.kind === 'update')).toBe(false);
  });
});
