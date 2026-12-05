import { tick } from 'svelte';
import type { Api, CleanView, HostView, Progress, SettingsView, Theme } from './api';

const THEMES: Theme[] = ['system', 'paper', 'ink'];

/** The Clean view as the UI sees it: the backend view plus local UI state. */
export class ViewStore {
  view = $state<CleanView | null>(null);
  progress = $state<Progress | null>(null);
  expanded = $state<string | null>(null);
  error = $state<string | null>(null);
  /** A hold or typed confirmation is in progress (UI only). */
  confirming = $state(false);
  screen = $state<'clean' | 'settings'>('clean');
  settings = $state<SettingsView | null>(null);
  settingsError = $state<string | null>(null);
  /** The site picker is open; `hosts` is `null` while it loads. */
  picking = $state(false);
  hosts = $state<HostView[] | null>(null);
  /** The command palette is open. */
  palette = $state(false);

  readonly #api: Api;
  #unlisten: (() => void)[] = [];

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
      }),
    );
    await this.#run(() => this.#api.getView());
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

  /** First run: the browser used most, listed first. */
  chooseBrowser(id: string): Promise<void> {
    return this.setSetting('general.main_browser', id);
  }

  /** First run: expert mode on or off. */
  setExpert(on: boolean): Promise<void> {
    return this.setSetting('cleaning.expert', String(on));
  }

  /** First run: *Yes* opens the cookies-to-keep picker where the list lives. */
  async keepSessions(): Promise<void> {
    await this.openSettings();
    await tick();
    document.getElementById('settings-cookies')?.scrollIntoView?.({ block: 'start' });
    await this.openPicker();
  }

  /** First run: the questions are done, whatever was answered. */
  finishFirstRun(): Promise<void> {
    return this.setSetting('general.first_run_done', 'true');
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
