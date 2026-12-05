import type {
  CleanView_Serialize as CleanView,
  OptionView_Serialize as OptionView,
  Progress,
  SourceView_Serialize as SourceView,
} from '../bindings';

export type { CleanView, OptionView, Progress, SourceView };

export type Theme = 'system' | 'paper' | 'ink';

/** Everything the UI asks of the app. Implemented over Tauri IPC and by an in-memory demo. */
export interface Api {
  getView(): Promise<CleanView>;
  startScan(): Promise<CleanView>;
  cancelScan(): Promise<void>;
  setSource(source: string, on: boolean): Promise<CleanView>;
  setOption(source: string, option: string, on: boolean): Promise<CleanView>;
  setTheme(theme: Theme): Promise<CleanView>;
  restartElevated(): Promise<void>;
  /** Subscribes to scan progress; returns the unsubscribe function. */
  onProgress(callback: (progress: Progress) => void): Promise<() => void>;
  /** Subscribes to finished views (a scan ended); returns the unsubscribe function. */
  onView(callback: (view: CleanView) => void): Promise<() => void>;
}
