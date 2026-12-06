import { isTauri } from '@tauri-apps/api/core';
import { createDemoApi, type DemoState } from './demo';
import { tauriApi } from './tauri';
import type { Api } from './types';

export type {
  Api,
  CleanView,
  FlushLine,
  FlushView,
  HostView,
  LocationView,
  OptionView,
  Progress,
  ProjectsPage,
  ProjectsView,
  ProjectView,
  ArtifactView,
  KindView,
  ProjectGroup,
  SettingsView,
  SiteView,
  SourceView,
  Theme,
} from './types';

/** The real backend inside the app window, the demo data in a plain browser. */
export function defaultApi(): Api {
  if (isTauri()) return tauriApi;

  // `?demo=empty`, `?demo=scanning` and `?demo=idle` let the preview and the smoke test open the other
  // two layouts without a backend; `?demo=error` runs with Chrome open so a flush skips
  // it, and `?demo=type` asks for typing instead of holding to confirm risky flushes.
  const requested = new URLSearchParams(window.location.search).get('demo');
  const state: DemoState | undefined =
    requested === 'empty' || requested === 'scanning' || requested === 'idle'
      ? requested
      : undefined;
  return createDemoApi({
    state,
    confirm: requested === 'type' ? 'type' : 'hold',
    update: requested === 'update',
    blocked: requested === 'error' ? { google_chrome: 'chrome.exe is running' } : {},
  });
}
