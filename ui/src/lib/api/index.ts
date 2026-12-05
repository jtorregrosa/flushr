import { isTauri } from '@tauri-apps/api/core';
import { createDemoApi, type DemoState } from './demo';
import { tauriApi } from './tauri';
import type { Api } from './types';

export type { Api, CleanView, OptionView, Progress, SourceView, Theme } from './types';

/** The real backend inside the app window, the demo data in a plain browser. */
export function defaultApi(): Api {
  if (isTauri()) return tauriApi;

  // `?demo=empty` and `?demo=scanning` let the preview and the smoke test open
  // the other two layouts without a backend.
  const requested = new URLSearchParams(window.location.search).get('demo');
  const state: DemoState | undefined =
    requested === 'empty' || requested === 'scanning' ? requested : undefined;
  return createDemoApi({ state });
}
