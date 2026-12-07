import type {
  ArtifactView_Serialize as ArtifactView,
  CleanView_Serialize as CleanView,
  FlushLine_Serialize as FlushLine,
  FlushView_Serialize as FlushView,
  HostView,
  KindView_Serialize as KindView,
  LocationView,
  OptionView_Serialize as OptionView,
  Progress_Serialize as Progress,
  ProjectGroup_Serialize as ProjectGroup,
  ProjectsPage_Serialize as ProjectsPage,
  ProjectsView_Serialize as ProjectsView,
  ProjectView_Serialize as ProjectView,
  SettingsView,
  SiteView,
  SourceView_Serialize as SourceView,
} from '../bindings';

export type {
  ArtifactView,
  CleanView,
  FlushLine,
  FlushView,
  HostView,
  KindView,
  LocationView,
  OptionView,
  Progress,
  ProjectGroup,
  ProjectsPage,
  ProjectsView,
  ProjectView,
  SettingsView,
  SiteView,
  SourceView,
};

export type Theme = 'system' | 'paper' | 'ink';

/** Everything the UI asks of the app. Implemented over Tauri IPC and by an in-memory demo. */
export interface Api {
  getView(): Promise<CleanView>;
  startScan(): Promise<CleanView>;
  cancelScan(): Promise<void>;
  /** Checks again which applications run; resolves to a new view only when a notice changed. */
  refreshRunning(): Promise<CleanView | null>;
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
  installUpdate(): Promise<void>;
  getSettings(): Promise<SettingsView>;
  /** Changes one setting by its key (`general.theme`); rejects a value the setting cannot hold. */
  setSetting(key: string, value: string): Promise<SettingsView>;
  addSite(domain: string): Promise<SettingsView>;
  removeSite(domain: string): Promise<SettingsView>;
  /** Hosts that have cookies in the browsers of this computer. */
  listCookieHosts(): Promise<HostView[]>;
  addLocation(path: string): Promise<SettingsView>;
  removeLocation(path: string): Promise<SettingsView>;
  /** The Projects view, with the Clean view whose receipt stays beside it. */
  getProjects(): Promise<ProjectsPage>;
  /** Puts every artifact of a project on the receipt, or takes them off. */
  setProject(path: string, on: boolean): Promise<ProjectsPage>;
  /** Puts one project artifact on the receipt, or takes it off. */
  setArtifact(path: string, on: boolean): Promise<ProjectsPage>;
  /** Selects or deselects an artifact kind (an option of the projects source). */
  setProjectKind(kind: string, on: boolean): Promise<ProjectsPage>;
  /** Sets after how many days without changes a project counts as idle. */
  setProjectIdleDays(days: number): Promise<ProjectsPage>;
  /** Looks for projects in a folder (instead of every fixed drive) and rescans. */
  addProjectRoot(path: string): Promise<ProjectsPage>;
  /** Stops looking in a folder and rescans; with none left, every fixed drive is searched. */
  removeProjectRoot(path: string): Promise<ProjectsPage>;
  /** Opens the native picker; resolves to `null` when it is cancelled. */
  pickLocation(kind: 'folder' | 'file'): Promise<string | null>;
  /** Subscribes to scan progress; returns the unsubscribe function. */
  onProgress(callback: (progress: Progress) => void): Promise<() => void>;
  /** Subscribes to finished views (a scan ended); returns the unsubscribe function. */
  onView(callback: (view: CleanView) => void): Promise<() => void>;
}
