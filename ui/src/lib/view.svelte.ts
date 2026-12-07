import { tick } from 'svelte';
import type {
  Api,
  CleanView,
  HostView,
  Progress,
  ProjectsPage,
  ProjectsView,
  SettingsView,
  Theme,
} from './api';

const THEMES: Theme[] = ['system', 'paper', 'ink'];

/** How often the running applications are checked again while the view is ready. */
export const RUNNING_CHECK_MS = 3000;

/** The Clean view as the UI sees it: the backend view plus local UI state. */
export class ViewStore {
  view = $state<CleanView | null>(null);
  progress = $state<Progress | null>(null);
  expanded = $state<string | null>(null);
  error = $state<string | null>(null);
  /** A hold or typed confirmation is in progress (UI only). */
  confirming = $state(false);
  screen = $state<'clean' | 'settings' | 'projects'>('clean');
  /** The Projects view while it is open. */
  projects = $state<ProjectsView | null>(null);
  /** The project row that is expanded, by folder. */
  openProject = $state<string | null>(null);
  settings = $state<SettingsView | null>(null);
  settingsError = $state<string | null>(null);
  /** The site picker is open; `hosts` is `null` while it loads. */
  picking = $state(false);
  hosts = $state<HostView[] | null>(null);
  /** The command palette is open. */
  palette = $state(false);

  readonly #api: Api;
  #unlisten: (() => void)[] = [];
  #checking = false;

  constructor(api: Api) {
    this.#api = api;
  }

  /** Loads the view and follows backend events. */
  async start(): Promise<void> {
    this.#unlisten.push(
      await this.#api.onProgress((progress) => {
        this.#progress(progress);
      }),
      await this.#api.onView((view) => {
        this.#set(view);
        if (this.screen === 'projects') void this.#projects(() => this.#api.getProjects());
      }),
    );
    await this.#run(() => this.#api.getView());
    this.#followRunning();
  }

  /**
   * Checks again which applications run, so a *SKIPPED* notice goes once its application
   * closes: when the window gets the focus back, and every few seconds while it is visible.
   */
  #followRunning(): void {
    if (typeof window === 'undefined') return;
    const check = () => {
      if (document.visibilityState === 'visible') void this.refreshRunning();
    };
    window.addEventListener('focus', check);
    const timer = window.setInterval(check, RUNNING_CHECK_MS);
    this.#unlisten.push(() => {
      window.removeEventListener('focus', check);
      window.clearInterval(timer);
    });
  }

  /** Applies a new view when the running applications changed; only while ready. */
  async refreshRunning(): Promise<void> {
    if (this.#checking || this.view?.state !== 'ready') return;
    this.#checking = true;
    try {
      const view = await this.#api.refreshRunning();
      if (view && this.view?.state === 'ready') this.#set(view);
    } catch {
      // A failed check leaves the notices as they are; the flush checks again anyway.
    } finally {
      this.#checking = false;
    }
  }

  stop(): void {
    for (const unlisten of this.#unlisten) unlisten();
    this.#unlisten = [];
  }

  toggleExpanded(id: string): void {
    this.expanded = this.expanded === id ? null : id;
  }

  setSource(id: string, on: boolean): Promise<void> {
    return this.#run(() => this.#api.setSource(id, on));
  }

  setOption(source: string, option: string, on: boolean): Promise<void> {
    return this.#run(() => this.#api.setOption(source, option, on));
  }

  rescan(): Promise<void> {
    return this.#run(() => this.#api.startScan());
  }

  async cancelScan(): Promise<void> {
    await this.#api.cancelScan();
  }

  /** Cycles system → paper → ink. */
  cycleTheme(): Promise<void> {
    const current = (this.view?.theme ?? 'system') as Theme;
    const next = THEMES[(THEMES.indexOf(current) + 1) % THEMES.length] ?? 'system';
    return this.#run(() => this.#api.setTheme(next));
  }

  async restartElevated(): Promise<void> {
    try {
      await this.#api.restartElevated();
    } catch (error) {
      this.error = String(error);
    }
  }

  /** Downloads and installs the newer version, then the app restarts. */
  async installUpdate(): Promise<void> {
    try {
      await this.#api.installUpdate();
      await this.#run(() => this.#api.getView());
    } catch (error) {
      this.error = String(error);
    }
  }

  /** Starts a flush. A receipt with irreversible items must be confirmed first. */
  flush(dryRun: boolean, confirmed = false): Promise<void> {
    this.confirming = false;
    return this.#run(() => this.#api.startFlush(dryRun, confirmed));
  }

  retry(): Promise<void> {
    return this.#run(() => this.#api.retryFlush(false));
  }

  async cancelFlush(): Promise<void> {
    await this.#api.cancelFlush();
  }

  /** Shows the Projects view; the receipt stays beside it. */
  async openProjects(): Promise<void> {
    this.screen = 'projects';
    this.palette = false;
    await this.#projects(() => this.#api.getProjects());
  }

  /** Returns to the Clean view with the Projects row focused. */
  async closeProjects(): Promise<void> {
    this.screen = 'clean';
    this.openProject = null;
    await tick();
    document.getElementById('row-source-projects')?.focus();
  }

  toggleProject(path: string): void {
    this.openProject = this.openProject === path ? null : path;
  }

  setProject(path: string, on: boolean): Promise<void> {
    return this.#projects(() => this.#api.setProject(path, on));
  }

  setArtifact(path: string, on: boolean): Promise<void> {
    return this.#projects(() => this.#api.setArtifact(path, on));
  }

  setProjectKind(kind: string, on: boolean): Promise<void> {
    return this.#projects(() => this.#api.setProjectKind(kind, on));
  }

  setProjectIdleDays(days: number): Promise<void> {
    return this.#projects(() => this.#api.setProjectIdleDays(days));
  }

  removeProjectRoot(path: string): Promise<void> {
    return this.#projects(() => this.#api.removeProjectRoot(path));
  }

  /** Opens the folder picker and looks for projects there; cancelling changes nothing. */
  async pickProjectRoot(): Promise<void> {
    try {
      const path = await this.#api.pickLocation('folder');
      if (path) await this.#projects(() => this.#api.addProjectRoot(path));
    } catch (error) {
      this.error = String(error);
    }
  }

  /** Shows the Settings screen. A scan or a flush in the background keeps running. */
  async openSettings(): Promise<void> {
    this.screen = 'settings';
    this.settingsError = null;
    try {
      this.settings = await this.#api.getSettings();
    } catch (error) {
      this.settingsError = String(error);
    }
  }

  closeSettings(): void {
    this.screen = 'clean';
    this.picking = false;
    this.hosts = null;
  }

  /** Changes one setting; a refused value keeps the previous one and shows the reason. */
  setSetting(key: string, value: string): Promise<void> {
    return this.#change(() => this.#api.setSetting(key, value));
  }

  addSite(domain: string): Promise<void> {
    return this.#change(() => this.#api.addSite(domain));
  }

  removeSite(domain: string): Promise<void> {
    return this.#change(() => this.#api.removeSite(domain));
  }

  addLocation(path: string): Promise<void> {
    return this.#change(() => this.#api.addLocation(path));
  }

  removeLocation(path: string): Promise<void> {
    return this.#change(() => this.#api.removeLocation(path));
  }

  /** Opens the native picker and adds what was chosen; cancelling changes nothing. */
  async pickLocation(kind: 'folder' | 'file'): Promise<void> {
    try {
      const path = await this.#api.pickLocation(kind);
      if (path) await this.addLocation(path);
    } catch (error) {
      this.settingsError = String(error);
    }
  }

  /** Lists the hosts that have cookies on this computer for the site picker. */
  async openPicker(): Promise<void> {
    this.picking = true;
    this.hosts = null;
    try {
      this.hosts = await this.#api.listCookieHosts();
    } catch (error) {
      this.hosts = [];
      this.settingsError = String(error);
    }
  }

  closePicker(): void {
    this.picking = false;
    this.hosts = null;
  }

  openPalette(): void {
    this.palette = true;
  }

  closePalette(): void {
    this.palette = false;
  }

  togglePalette(): void {
    this.palette = !this.palette;
  }

  /** Shows a source on the Clean view: its row opens and takes focus. */
  async reveal(sourceId: string): Promise<void> {
    this.closeSettings();
    this.openProject = null;
    if (this.view?.sources.some((source) => source.id === sourceId && source.drill)) {
      await this.openProjects();
      return;
    }
    this.screen = 'clean';
    this.expanded = sourceId;
    await tick();
    const row = document.getElementById(`row-source-${sourceId}`);
    row?.focus();
    row?.scrollIntoView?.({ block: 'nearest' });
  }

  /** Whether the receipt holds an irreversible item, which needs a deliberate confirmation. */
  get risky(): boolean {
    return (
      this.view?.sources.some((source) =>
        source.options.some((option) => option.on && option.risk?.level === 'danger'),
      ) ?? false
    );
  }

  get canFlush(): boolean {
    return this.view?.state === 'ready';
  }

  get flushing(): boolean {
    return this.view?.state === 'flushing';
  }

  /** Draws a progress event at once: the hero, the status bar and the row being read. */
  #progress(progress: Progress): void {
    this.progress = progress;
    const view = this.view;
    if (view?.state !== 'scanning') return;
    this.view = {
      ...view,
      progress,
      sentence: progress.sentence,
      status: { kind: 'busy', message: progress.status },
    };
  }

  #set(view: CleanView): void {
    this.view = view;
    if (view.state !== 'scanning') this.progress = null;
    else if (view.progress) this.progress = view.progress;
    applyTheme(view.theme);
  }

  async #change(call: () => Promise<SettingsView>): Promise<void> {
    try {
      this.settings = await call();
      this.settingsError = null;
      if (this.picking) this.hosts = await this.#api.listCookieHosts();
      this.#set(await this.#api.getView());
    } catch (error) {
      this.settingsError = String(error);
    }
  }

  async #projects(call: () => Promise<ProjectsPage>): Promise<void> {
    try {
      const page = await call();
      this.projects = page.projects;
      this.#set(page.view);
      this.error = null;
    } catch (error) {
      this.error = String(error);
    }
  }

  async #run(call: () => Promise<CleanView>): Promise<void> {
    try {
      this.#set(await call());
      this.error = null;
    } catch (error) {
      this.error = String(error);
    }
  }
}

/** Puts the theme on `<html>`; `system` leaves it to `prefers-color-scheme`. */
export function applyTheme(theme: string): void {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  if (theme === 'paper' || theme === 'ink') root.dataset['theme'] = theme;
  else delete root.dataset['theme'];
}
