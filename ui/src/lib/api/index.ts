import { isTauri } from '@tauri-apps/api/core';
import { createDemoApi } from './demo';
import { tauriApi } from './tauri';
import type { Api } from './types';

export type { Api, CleanView, OptionView, Progress, SourceView, Theme } from './types';

/** The real backend inside the app window, the demo data in a plain browser. */
export function defaultApi(): Api {
  return isTauri() ? tauriApi : createDemoApi();
}
