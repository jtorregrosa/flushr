import type {
  CleanView_Serialize as CleanView,
  FlushLine_Serialize as FlushLine,
  FlushView_Serialize as FlushView,
  OptionView_Serialize as OptionView,
  Progress,
  SourceView_Serialize as SourceView,
} from '../bindings';

export type { CleanView, FlushLine, FlushView, OptionView, Progress, SourceView };

export type Theme = 'system' | 'paper' | 'ink';

/** Everything the UI asks of the app. Implemented over Tauri IPC and by an in-memory demo. */
export interface Api {
  getView(): Promise<CleanView>;
  startScan(): Promise<CleanView>;
  cancelScan(): Promise<void>;
  setSource(source: string, on: boolean): Promise<CleanView>;
  setOption(source: string, option: string, on: boolean): Promise<CleanView>;
  setTheme(theme: Theme): Promise<CleanView>;
  /** Starts a flush; a receipt with irreversible items needs `confirmed`. Steps arrive through `onView`. */
  startFlush(dryRun: boolean, confirmed: boolean): Promise<CleanView>;
  /** Runs the skipped and failed options of the last flush again. */
  retryFlush(confirmed: boolean): Promise<CleanView>;
  cancelFlush(): Promise<void>;
  /** Closes the sealed receipt and returns to the Clean view. */
  dismissFlush(): Promise<CleanView>;
  restartElevated(): Promise<void>;
  /** Subscribes to scan progress; returns the unsubscribe function. */
  onProgress(callback: (progress: Progress) => void): Promise<() => void>;
  /** Subscribes to finished views (a scan ended); returns the unsubscribe function. */
  onView(callback: (view: CleanView) => void): Promise<() => void>;
}
