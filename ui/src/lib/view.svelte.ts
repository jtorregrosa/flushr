import type { Api, CleanView, Progress, Theme } from './api';

const THEMES: Theme[] = ['system', 'paper', 'ink'];

/** The Clean view as the UI sees it: the backend view plus local UI state. */
export class ViewStore {
  view = $state<CleanView | null>(null);
  progress = $state<Progress | null>(null);
  expanded = $state<string | null>(null);
  error = $state<string | null>(null);
  /** A hold or typed confirmation is in progress (UI only). */
  confirming = $state(false);

  readonly #api: Api;
  #unlisten: (() => void)[] = [];

  constructor(api: Api) {
    this.#api = api;
  }

  /** Loads the view and follows backend events. */
  async start(): Promise<void> {
    this.#unlisten.push(
      await this.#api.onProgress((progress) => {
        this.progress = progress;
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

  #set(view: CleanView): void {
    this.view = view;
    if (view.state !== 'scanning') this.progress = null;
    else if (view.progress) this.progress = view.progress;
    applyTheme(view.theme);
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
