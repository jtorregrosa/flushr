import { commands, events } from '../bindings';
import type { CleanView_Deserialize } from '../bindings';
import type { Api, CleanView, Theme } from './types';

/** Fills the optional fields of an event payload so it matches the command results. */
export function normalize(view: CleanView_Deserialize): CleanView {
  return {
    ...view,
    scannedMs: view.scannedMs ?? null,
    scannedAt: view.scannedAt ?? null,
    progress: view.progress ?? null,
    notices: view.notices.map((notice) => ({ ...notice, action: notice.action ?? null })),
    sources: view.sources.map((source) => ({
      ...source,
      risk: source.risk ?? null,
      options: source.options.map((option) => ({
        ...option,
        risk: option.risk ?? null,
        warning: option.warning ?? null,
      })),
    })),
  };
}

/** The app over Tauri IPC. */
export const tauriApi: Api = {
  getView: () => commands.getView(),
  startScan: () => commands.startScan(),
  cancelScan: () => commands.cancelScan(),
  setSource: (source, on) => commands.setSource(source, on),
  setOption: (source, option, on) => commands.setOption(source, option, on),
  setTheme: (theme: Theme) => commands.setTheme(theme),
  restartElevated: async () => {
    await commands.restartElevated();
  },
  onProgress: (callback) => events.scanProgress.listen((event) => callback(event.payload)),
  onView: (callback) => events.viewChanged.listen((event) => callback(normalize(event.payload))),
};
