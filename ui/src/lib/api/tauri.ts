import { commands, events } from '../bindings';
import type { CleanView_Deserialize, Progress_Deserialize } from '../bindings';
import type { Api, CleanView, Progress, Theme } from './types';

/** Fills the optional fields of a progress payload. */
export function normalizeProgress(progress: Progress_Deserialize): Progress {
  return {
    ...progress,
    source: progress.source ?? null,
    sourceLabel: progress.sourceLabel ?? null,
    option: progress.option ?? null,
    indexing: progress.indexing ?? null,
  };
}

/** Fills the optional fields of an event payload so it matches the command results. */
export function normalize(view: CleanView_Deserialize): CleanView {
  return {
    ...view,
    scannedMs: view.scannedMs ?? null,
    scannedAt: view.scannedAt ?? null,
    progress: view.progress ? normalizeProgress(view.progress) : null,
    flush: view.flush
      ? {
          ...view.flush,
          finishedAt: view.flush.finishedAt ?? null,
          retry: view.flush.retry ?? null,
          lines: view.flush.lines.map((line) => ({ ...line, reason: line.reason ?? null })),
        }
      : null,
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
  refreshRunning: () => commands.refreshRunning(),
  setSource: (source, on) => commands.setSource(source, on),
  setOption: (source, option, on) => commands.setOption(source, option, on),
  setTheme: (theme: Theme) => commands.setTheme(theme),
  startFlush: (dryRun, confirmed) => commands.startFlush(dryRun, confirmed),
  retryFlush: (confirmed) => commands.retryFlush(confirmed),
  cancelFlush: async () => {
    await commands.cancelFlush();
  },
  dismissFlush: () => commands.dismissFlush(),
  restartElevated: async () => {
    await commands.restartElevated();
  },
  installUpdate: async () => {
    await commands.installUpdate();
  },
  getSettings: () => commands.getSettings(),
  setSetting: (key, value) => commands.setSetting(key, value),
  addSite: (domain) => commands.addSite(domain),
  removeSite: (domain) => commands.removeSite(domain),
  listCookieHosts: () => commands.listCookieHosts(),
  addLocation: (path) => commands.addLocation(path),
  removeLocation: (path) => commands.removeLocation(path),
  pickLocation: (kind) => commands.pickLocation(kind),
  getProjects: () => commands.getProjects(),
  setProject: (path, on) => commands.setProject(path, on),
  setArtifact: (path, on) => commands.setArtifact(path, on),
  setProjectKind: (kind, on) => commands.setProjectKind(kind, on),
  setProjectIdleDays: (days) => commands.setProjectIdleDays(days),
  addProjectRoot: (path) => commands.addProjectRoot(path),
  removeProjectRoot: (path) => commands.removeProjectRoot(path),
  onProgress: (callback) =>
    events.scanProgress.listen((event) => callback(normalizeProgress(event.payload))),
  onView: (callback) => events.viewChanged.listen((event) => callback(normalize(event.payload))),
};
