import type {
  ArtifactView_Serialize as ArtifactView,
  CategoryView,
  KindView_Serialize as KindView,
  Notice_Serialize,
  ProjectGroup_Serialize as ProjectGroup,
  ProjectView_Serialize as ProjectView,
  ProjectsView_Serialize as ProjectsView,
  RiskView,
  Size,
} from '../bindings';
import { formatBytes, type Units } from '../format';
import type {
  Api,
  CleanView,
  FlushLine,
  FlushView,
  LocationView,
  OptionView,
  Progress,
  ProjectsPage,
  SettingsView,
  SourceView,
  Theme,
} from './types';

/**
 * An in-memory app used by `vite dev`/`vite preview` outside Tauri, by the component
 * tests and by the Playwright smoke test. It follows the same rules as the Rust
 * view-model (derived row toggle, remembered selection, most severe tag) on fixture data.
 */

interface DemoOption {
  id: string;
  label: string;
  bytes: number;
  items: number;
  risk?: RiskView;
  admin?: boolean;
  supported?: boolean;
  warning?: string;
  /** Selected by default although it carries a tag (the project kinds). */
  defaultOn?: boolean;
}

interface DemoSource {
  id: string;
  label: string;
  category: string;
  options: DemoOption[];
}

const SIGNS_OUT: RiskView = { tag: 'SIGNS OUT', level: 'caution' };
const IRREVERSIBLE: RiskView = { tag: 'IRREVERSIBLE', level: 'danger' };
const SLOW: RiskView = { tag: 'SLOW', level: 'caution' };
const LOSES_DOWNLOADS: RiskView = { tag: 'LOSES DOWNLOADS', level: 'caution' };
const MiB = 1024 * 1024;

/** The developer projects source: its options are artifact kinds, chosen artifact by artifact. */
const PROJECTS = 'projects';

interface DemoArtifact {
  path: string;
  project: string;
  group: string;
  kind: string;
  bytes: number;
  files: number;
  /** Days since the project last changed. */
  idle: number;
}

/** Fixture project artifacts, as the project scan finds them. */
export const DEMO_ARTIFACTS: DemoArtifact[] = [
  ['C:\\Repositories', 'nutria', 'node_modules', 'node_modules', 1884, 41_200, 94],
  ['C:\\Repositories', 'nutria', 'android\\app\\build', 'gradle_build', 640, 5_210, 94],
  ['C:\\Repositories', 'nutria', 'api\\.venv', 'python_venv', 410, 9_800, 94],
  [
    'C:\\Repositories',
    'dbeaver-unleashed-edition-bak1',
    'target',
    'maven_target',
    2350,
    3_400,
    212,
  ],
  ['C:\\Repositories', 'flushr', 'target', 'rust_target', 9310, 18_020, 0],
  ['C:\\Repositories', 'flushr', 'ui\\node_modules', 'node_modules', 480, 22_300, 0],
  ['C:\\Users\\ana', 'img_to_swipes', '.venv', 'python_venv', 820, 14_100, 45],
  ['C:\\Users\\ana', 'img_to_swipes', 'node_modules', 'node_modules', 300, 8_900, 45],
  ['C:\\Users\\ana', 'BioHorn', 'bin', 'dotnet_build', 260, 1_120, 3],
].map(([group, name, folder, kind, mib, files, idle]) => ({
  group: group as string,
  project: `${group}\\${name}`,
  path: `${group}\\${name}\\${folder}`,
  kind: kind as string,
  bytes: (mib as number) * MiB,
  files: files as number,
  idle: idle as number,
}));

const PROJECT_KINDS: DemoOption[] = [
  { id: 'node_modules', label: 'Node.js dependencies', risk: LOSES_DOWNLOADS, defaultOn: true },
  { id: 'rust_target', label: 'Rust build output', risk: SLOW, defaultOn: true },
  { id: 'maven_target', label: 'Maven build output', risk: SLOW, defaultOn: true },
  { id: 'gradle_build', label: 'Gradle build output', risk: SLOW, defaultOn: true },
  { id: 'dotnet_build', label: '.NET build output', risk: SLOW, defaultOn: true },
  { id: 'python_venv', label: 'Python virtual environments', risk: LOSES_DOWNLOADS },
].map((kind) => {
  const found = DEMO_ARTIFACTS.filter((artifact) => artifact.kind === kind.id);
  return {
    ...kind,
    bytes: found.reduce((sum, artifact) => sum + artifact.bytes, 0),
    items: found.reduce((sum, artifact) => sum + artifact.files, 0),
  };
});

const CHIP_LABELS: Record<string, string> = {
  node_modules: 'node_modules',
  rust_target: 'Rust target',
  maven_target: 'Maven target',
  gradle_build: 'Gradle build',
  dotnet_build: 'bin · obj',
  python_venv: '.venv',
};

const ECOSYSTEMS: Record<string, string> = {
  node_modules: 'JavaScript',
  rust_target: 'Rust',
  maven_target: 'Java',
  gradle_build: 'Java',
  dotnet_build: '.NET',
  python_venv: 'Python',
};

const CATEGORY_LABELS: Record<string, string> = {
  system: 'System',
  browsers: 'Browsers',
  apps: 'Apps',
  dev: 'Developer tools',
  media: 'Media',
  other: 'Other',
};

/** Fixture sources, in catalog order. */
export const DEMO_SOURCES: DemoSource[] = [
  {
    id: 'system',
    label: 'System',
    category: 'system',
    options: [
      { id: 'tmp', label: 'Temporary files', bytes: 2140 * MiB, items: 48_210 },
      { id: 'logs', label: 'Logs', bytes: 310 * MiB, items: 1_204, admin: true },
      {
        id: 'prefetch',
        label: 'Prefetch',
        bytes: 42 * MiB,
        items: 212,
        risk: SLOW,
        admin: true,
        warning: 'Programs start more slowly the first time after cleaning.',
      },
      {
        id: 'recycle_bin',
        label: 'Recycle Bin',
        bytes: 1460 * MiB,
        items: 312,
        risk: IRREVERSIBLE,
        warning: 'Deleted files can no longer be restored from the Recycle Bin.',
      },
    ],
  },
  {
    id: 'google_chrome',
    label: 'Google Chrome',
    category: 'browsers',
    options: [
      { id: 'cache', label: 'Cache', bytes: 1730 * MiB, items: 22_480 },
      { id: 'cookies', label: 'Cookies', bytes: 6 * MiB, items: 3, risk: SIGNS_OUT },
      { id: 'history', label: 'History', bytes: 84 * MiB, items: 2 },
      {
        id: 'passwords',
        label: 'Passwords',
        bytes: 1 * MiB,
        items: 1,
        risk: IRREVERSIBLE,
        warning: 'This option will delete your saved passwords.',
      },
    ],
  },
  {
    id: 'microsoft_edge',
    label: 'Microsoft Edge',
    category: 'browsers',
    options: [
      { id: 'cache', label: 'Cache', bytes: 920 * MiB, items: 9_811 },
      { id: 'cookies', label: 'Cookies', bytes: 3 * MiB, items: 2, risk: SIGNS_OUT },
    ],
  },
  {
    id: 'discord',
    label: 'Discord',
    category: 'apps',
    options: [{ id: 'cache', label: 'Cache', bytes: 640 * MiB, items: 4_120 }],
  },
  {
    id: 'android_studio',
    label: 'Android Studio',
    category: 'dev',
    options: [
      {
        id: 'gradle_cache',
        label: 'Gradle cache',
        bytes: 3900 * MiB,
        items: 75_034,
        risk: { tag: 'LOSES DOWNLOADS', level: 'caution' },
        warning: 'Dependencies are downloaded again on the next build.',
      },
      { id: 'logs', label: 'Logs', bytes: 12 * MiB, items: 40 },
    ],
  },
  {
    id: 'vlc',
    label: 'VLC media player',
    category: 'media',
    options: [{ id: 'mru', label: 'Recently played', bytes: 1024, items: 1 }],
  },
  {
    id: PROJECTS,
    label: 'Projects',
    category: 'dev',
    options: PROJECT_KINDS,
  },
];

type Selections = Record<string, { selected: Set<string>; remembered?: Set<string> }>;

const selectable = (option: DemoOption) => option.supported !== false;
const isDefault = (option: DemoOption) =>
  selectable(option) && (option.defaultOn ?? (!option.risk && !option.admin));

function size(bytes: number, units: Units): Size {
  const text = formatBytes(bytes, units);
  const split = text.lastIndexOf(' ');
  return { bytes, text, value: text.slice(0, split), unit: text.slice(split + 1) };
}

function group(n: number): string {
  return n.toLocaleString('en-US');
}

export type DemoState = 'ready' | 'empty' | 'scanning' | 'idle';

export interface DemoOptions {
  /** Starting state; `empty` starts with every source off. */
  state?: DemoState;
  units?: Units;
  elevated?: boolean;
  /** Milliseconds between scan progress steps; 0 finishes on the next tick. */
  stepMs?: number;
  /** How risky flushes are confirmed. */
  confirm?: 'hold' | 'type';
  /** Sources whose application is running, with the reason; a flush skips them. */
  blocked?: Record<string, string>;
  /** Start with a newer version found, as the update check would. */
  update?: boolean;
}

interface DemoLine {
  cleaner: string;
  option: string;
  label: string;
  bytes: number;
  items: number;
  state: FlushLine['state'];
  reason: string | null;
  /** The project artifact folders the line deletes. */
  artifacts?: string[];
}

interface DemoFlush {
  dryRun: boolean;
  finished: boolean;
  cancelled: boolean;
  started: number;
  elapsedMs: number;
  finishedAt: number | null;
  lines: DemoLine[];
  current: string | null;
  left: number | null;
}

/** `Chrome · cache`: the first letter drops to lower case unless the word is an acronym. */
function lineLabel(source: DemoSource, option: DemoOption): string {
  if (source.options.length === 1) return source.label;
  const word = option.label;
  const second = word.charAt(1);
  const soft =
    second !== '' && second === second.toLowerCase()
      ? word.charAt(0).toLowerCase() + word.slice(1)
      : word;
  return `${source.label} · ${soft}`;
}

function seconds(ms: number): string {
  return `${(ms / 1000).toFixed(1)} s`;
}

/** Hosts the demo browsers hold cookies for, for the site picker. */
const DEMO_HOSTS = [
  { host: 'github.com', browsers: ['Chrome'] },
  { host: 'gist.github.com', browsers: ['Firefox'] },
  { host: 'google.com', browsers: ['Chrome', 'Firefox'] },
  { host: 'news.ycombinator.com', browsers: ['Chrome'] },
  { host: 'notion.so', browsers: ['Edge'] },
  { host: 'proton.me', browsers: ['Firefox'] },
];

/** Creates a fresh demo app. */
export function createDemoApi(options: DemoOptions = {}): Api & { readonly view: CleanView } {
  let units: Units = options.units ?? 'iec';
  const stepMs = options.stepMs ?? 120;
  let theme: Theme = 'system';
  let updateFound = options.update === true;
  let scanning: Progress | null = null;
  let scanned = options.state !== 'scanning' && options.state !== 'idle';
  const progressListeners = new Set<(p: Progress) => void>();
  const viewListeners = new Set<(v: CleanView) => void>();

  const selections: Selections = {};
  for (const source of DEMO_SOURCES) {
    const selected =
      options.state === 'empty'
        ? new Set<string>()
        : new Set(source.options.filter(isDefault).map((o) => o.id));
    selections[source.id] = { selected };
  }

  function entry(id: string) {
    const found = selections[id];
    if (!found) throw new Error(`unknown source \`${id}\``);
    return found;
  }

  let confirm: 'hold' | 'type' = options.confirm ?? 'hold';
  const blocked = new Map<string, string>(Object.entries(options.blocked ?? {}));
  const flushed = new Set<string>();
  let flush: DemoFlush | null = null;
  let flushTimer: ReturnType<typeof setTimeout> | null = null;

  // Project artifacts: switched by hand (kept until the app closes), idle threshold, folders.
  const projectOverrides = new Map<string, boolean>();
  let idleDays = 30;
  let projectRoots: string[] = [];
  const gone = new Set<string>();
  const liveArtifacts = () => DEMO_ARTIFACTS.filter((artifact) => !gone.has(artifact.path));
  const kindOn = (kind: string) => entry(PROJECTS).selected.has(kind);
  const isIdle = (artifact: DemoArtifact) => artifact.idle > idleDays;
  const artifactOn = (artifact: DemoArtifact) =>
    kindOn(artifact.kind) && (projectOverrides.get(artifact.path) ?? isIdle(artifact));
  /** The chosen artifacts of one kind. */
  const chosenOf = (kind: string) =>
    liveArtifacts().filter((artifact) => artifact.kind === kind && artifactOn(artifact));
  const sumBytes = (list: DemoArtifact[]) => list.reduce((sum, a) => sum + a.bytes, 0);
  const sumFiles = (list: DemoArtifact[]) => list.reduce((sum, a) => sum + a.files, 0);

  /** The options as a rescan after real flushes would find them. */
  function live(source: DemoSource): DemoOption[] {
    if (source.id === PROJECTS) {
      return source.options.map((o) => {
        const found = liveArtifacts().filter((artifact) => artifact.kind === o.id);
        return { ...o, bytes: sumBytes(found), items: sumFiles(found) };
      });
    }
    return source.options.map((o) =>
      flushed.has(`${source.id}/${o.id}`) ? { ...o, bytes: 0, items: 0 } : o,
    );
  }

  const isSkipped = (line: DemoLine) => line.state === 'skipped' || line.state === 'failed';

  function flushView(current: DemoFlush): FlushView {
    const kept = current.lines.filter((l) => l.state !== 'skipped');
    const planned = kept.reduce((sum, l) => sum + l.bytes, 0);
    const plannedItems = kept.reduce((sum, l) => sum + l.items, 0);
    const done = current.lines.filter((l) => l.state === 'done');
    const freedBytes = done.reduce((sum, l) => sum + l.bytes, 0);
    const deleted = done.reduce((sum, l) => sum + l.items, 0);
    const problems = current.lines.filter(isSkipped);
    const freed = size(freedBytes, units);
    const plannedSize = size(planned, units);
    const elapsed = seconds(current.elapsedMs);
    const plural = problems.length === 1 ? 'error' : 'errors';
    const running = !current.finished;

    let eyebrow: string;
    if (running) eyebrow = current.dryRun ? 'Dry run…' : 'Flushing…';
    else if (current.cancelled) eyebrow = 'Flush cancelled';
    else if (problems.length > 0) eyebrow = `Flushed with ${problems.length} ${plural}`;
    else eyebrow = current.dryRun ? 'Dry run complete' : 'Flushed';

    let sentence: string;
    if (running) {
      sentence = current.current
        ? `Deleting ${current.current} — ${group(deleted)} of ${group(plannedItems)} files. Whatever is gone shows up on the receipt.`
        : 'Planning what to remove…';
    } else if (problems.length > 0 && !current.cancelled) {
      const first = problems[0];
      const lost = size(
        problems.reduce((sum, l) => sum + l.bytes, 0),
        units,
      );
      sentence = `${lost.text} couldn’t be removed: ${first?.label} — ${first?.reason ?? 'it failed'}. Close the app and retry, or leave it for next time.`;
    } else {
      const verb = current.dryRun ? 'would be removed' : 'removed';
      const tail =
        current.left === 0
          ? ' Nothing is left.'
          : ` ${size(current.left ?? 0, units).text} is left, all of it in sources you kept off the receipt.`;
      sentence = `${group(deleted)} files ${verb} in ${elapsed}.${tail}`;
    }

    const names = [...new Set(current.lines.map((l) => l.cleaner))];
    const doneNames = new Set(done.map((l) => l.cleaner));
    return {
      eyebrow,
      freed,
      unit: running
        ? `${freed.unit} of ${freed.unit === plannedSize.unit ? plannedSize.value : plannedSize.text}`
        : `${freed.unit} ${current.dryRun ? 'would be freed' : 'freed'}`,
      sentence,
      lines: current.lines.map((l) => ({
        id: `${l.cleaner}/${l.option}`,
        label: l.label,
        size: size(l.bytes, units),
        state: l.state,
        reason: l.reason,
      })),
      sources: names.length,
      sourcesDone: names.filter((n) => doneNames.has(n)).length,
      files: deleted,
      percent: running ? (planned > 0 ? Math.round((freedBytes / planned) * 100) : 0) : 100,
      elapsed,
      dryRun: current.dryRun,
      cancelled: current.cancelled,
      errors: problems.length,
      finishedAt: current.finishedAt,
      retry:
        !running && problems.length > 0
          ? problems.length === 1
            ? `Retry ${problems[0]?.label}`
            : `Retry ${problems.length} options`
          : null,
    };
  }

  function flushStatus(current: DemoFlush, view: FlushView): CleanView['status'] {
    if (!current.finished) {
      const verb = current.dryRun ? 'Rehearsing' : 'Flushing';
      return {
        kind: 'busy',
        message: `${verb} · ${group(view.files ?? 0)} of ${group(current.lines.reduce((s, l) => s + (l.state === 'skipped' ? 0 : l.items), 0))} files`,
      };
    }
    if (view.errors > 0 && !current.cancelled) {
      const names = current.lines
        .filter(isSkipped)
        .map((l) => l.label)
        .join(', ');
      return {
        kind: 'error',
        message: `Finished with ${view.errors} ${view.errors === 1 ? 'error' : 'errors'} · ${names} · ${view.elapsed}`,
      };
    }
    const left = size(current.left ?? 0, units).text;
    if (current.cancelled)
      return { kind: 'ready', message: `Cancelled · ${view.freed.text} freed · ${view.elapsed}` };
    if (current.dryRun)
      return {
        kind: 'ready',
        message: `Rehearsed · ${view.freed.text} would be freed · ${view.elapsed}`,
      };
    return { kind: 'ready', message: `Rescanned · ${left} left · 0.8 s` };
  }

  function build(): CleanView {
    const sources: SourceView[] = [];
    const categories = new Map<string, { selected: number; available: number; count: number }>();
    let total = 0;
    let totalFiles = 0;
    let available = 0;
    let contributing = 0;
    let adminFound = false;

    // Before any scan every source is listed with unknown sizes, so the owner can choose.
    const measured = (bytes: number): Size =>
      scanned ? size(bytes, units) : { bytes: 0, text: '—', value: '—', unit: '' };
    {
      for (const source of DEMO_SOURCES) {
        const selection = entry(source.id).selected;
        const opts = live(source);
        const on = opts.some((o) => selection.has(o.id));
        const optionViews: OptionView[] = opts.map((o) => ({
          id: o.id,
          label: o.label,
          on: selection.has(o.id),
          supported: selectable(o),
          size: measured(o.bytes),
          items: o.items,
          risk: o.risk ?? null,
          admin: o.admin ?? false,
          warning: o.warning ?? null,
        }));
        const chosen = opts.filter((o) => selection.has(o.id));
        const all = opts.reduce((sum, o) => sum + o.bytes, 0);
        // A projects kind adds only its chosen artifacts.
        const drill = source.id === PROJECTS;
        const pickedOf = (o: DemoOption) => (drill ? sumBytes(chosenOf(o.id)) : o.bytes);
        const filesOf = (o: DemoOption) => (drill ? sumFiles(chosenOf(o.id)) : o.items);
        const picked = chosen.reduce((sum, o) => sum + pickedOf(o), 0);
        const files = chosen.reduce((sum, o) => sum + filesOf(o), 0);
        const projectNames = new Set(liveArtifacts().map((a) => a.project));
        const projectsOn = new Set(
          liveArtifacts()
            .filter(artifactOn)
            .map((a) => a.project),
        );
        const severity = (r?: RiskView) => (!r ? 0 : r.level === 'danger' ? 2 : 1);
        const risk = chosen.reduce<RiskView | null>(
          (best, o) => (severity(o.risk) > severity(best ?? undefined) ? (o.risk ?? best) : best),
          null,
        );
        adminFound ||= opts.some((o) => o.admin && o.items > 0);
        sources.push({
          id: source.id,
          label: source.label,
          category: source.category,
          on,
          detail:
            drill && scanned
              ? `${projectsOn.size} of ${projectNames.size} projects on`
              : source.options.length > 1
                ? `${chosen.length} of ${source.options.length} on`
                : scanned
                  ? `${group(opts[0]?.items ?? 0)} items`
                  : 'not scanned',
          size: measured(on ? picked : all),
          risk,
          options: optionViews,
          drill,
        });
        const bucket = categories.get(source.category) ?? { selected: 0, available: 0, count: 0 };
        bucket.selected += picked;
        bucket.available += all;
        bucket.count += 1;
        categories.set(source.category, bucket);
        total += picked;
        totalFiles += files;
        available += all;
        if (on && (picked > 0 || files > 0)) contributing += 1;
      }
    }
    if (!scanned) {
      // Nothing is measured yet: the demo sizes are not known to the owner.
      total = 0;
      totalFiles = 0;
      available = 0;
      contributing = 0;
      adminFound = false;
    }

    const categoryViews: CategoryView[] = [...categories].map(([category, c]) => ({
      category,
      label: CATEGORY_LABELS[category] ?? category,
      selected: scanned ? size(c.selected, units) : measured(0),
      available: scanned ? size(c.available, units) : measured(0),
      sourceCount: c.count,
    }));
    const leftOut = size(available - total, units);
    const flushDone = flush ? flushView(flush) : null;
    let state: CleanView['state'] = scanning
      ? 'scanning'
      : !scanned
        ? 'idle'
        : total === 0
          ? 'empty'
          : 'ready';
    if (flush && flushDone) {
      state = !flush.finished
        ? 'flushing'
        : flushDone.errors > 0 && !flush.cancelled
          ? 'error'
          : 'done';
    }
    const notices: Notice_Serialize[] = [];
    if (updateFound) {
      notices.push({
        kind: 'update',
        tag: 'UPDATE',
        message: 'flushr 0.2.0 is available.',
        action: 'Install and restart',
      });
    }
    if (adminFound && !options.elevated) {
      notices.push({
        kind: 'admin',
        tag: 'NEEDS ADMIN',
        message: 'Some System items need administrator rights.',
        action: 'Restart as administrator',
      });
    }
    const sentence =
      state === 'idle'
        ? 'Nothing measured yet. Scan to see what can go.'
        : state === 'scanning'
          ? (scanning?.sentence ?? 'Measuring what can go…')
          : state === 'empty'
            ? 'Nothing to flush. Switch a source on to add it.'
            : `${contributing} ${contributing === 1 ? 'source' : 'sources'}, ${group(totalFiles)} files. ${leftOut.text} more stays out until you add it.`;
    const status =
      flush && flushDone
        ? flushStatus(flush, flushDone)
        : state === 'scanning'
          ? {
              kind: 'busy' as const,
              message: scanning?.status ?? 'Scanning',
            }
          : state === 'idle'
            ? { kind: 'ready' as const, message: 'Ready · not scanned' }
            : {
                kind: 'ready' as const,
                message: `Ready · ${group(totalFiles)} files · ${DEMO_SOURCES.length} sources · 0.8 s`,
              };

    return {
      state,
      units,
      theme,
      confirm,
      total: size(total, units),
      totalFiles,
      sourceCount: contributing,
      leftOut,
      sentence,
      categories: categoryViews,
      sources,
      notices,
      status,
      scannedMs: scanned ? 812 : null,
      scannedAt: scanned ? Date.UTC(2026, 11, 4, 15, 42) / 1000 : null,
      progress: scanning,
      flush: flushDone,
    };
  }

  function publish(): CleanView {
    const view = build();
    for (const listener of viewListeners) listener(view);
    return view;
  }

  function find(id: string): DemoSource {
    const source = DEMO_SOURCES.find((s) => s.id === id);
    if (!source) throw new Error(`unknown source \`${id}\``);
    return source;
  }

  /** Progress as the app formats it: counts, where the scan is, sentence and status. */
  function progressOf(
    done: number,
    total: number,
    files: number,
    bytes: number,
    current: { source: DemoSource; option: DemoOption } | null,
    indexing: string | null = null,
  ): Progress {
    const found = files === 1 ? '1 file' : `${group(files)} files`;
    const indexed = indexing ? ` · indexing ${indexing}` : '';
    return {
      done,
      total,
      files,
      bytes: size(bytes, units),
      source: current?.source.id ?? null,
      sourceLabel: current?.source.label ?? null,
      option: current?.option.label ?? null,
      sentence: current
        ? `Reading ${current.source.label} · ${current.option.label} — ${found} so far.`
        : 'Measuring what can go…',
      status: `Scanning${indexed} · ${done} of ${total} options · ${group(files)} files`,
      indexing,
    };
  }

  function runScan() {
    const optionsList = DEMO_SOURCES.flatMap((source) =>
      live(source).map((option) => ({ source, option })),
    );
    const total = optionsList.length;
    let done = 0;
    let files = 0;
    let bytes = 0;
    // Like the elevated app, the first options run while C: is indexed.
    const indexedAfter = Math.ceil(total / 3);
    const volume = (count: number) => (count < indexedAfter ? 'C:' : null);
    scanning = progressOf(0, total, 0, 0, optionsList[0] ?? null, volume(0));
    const step = () => {
      if (!scanning) return;
      const current = optionsList[done];
      if (!current) {
        scanning = null;
        scanned = true;
        publish();
        return;
      }
      done += 1;
      files += current.option.items;
      bytes += current.option.bytes;
      scanning = progressOf(done, total, files, bytes, optionsList[done] ?? null, volume(done));
      for (const listener of progressListeners) listener(scanning);
      setTimeout(step, stepMs);
    };
    setTimeout(step, stepMs);
  }

  function endFlush(current: DemoFlush) {
    current.finished = true;
    current.current = null;
    current.finishedAt = Math.floor(Date.now() / 1000);
    if (!current.dryRun) {
      for (const line of current.lines) {
        if (line.state !== 'done') continue;
        if (line.artifacts) for (const path of line.artifacts) gone.add(path);
        else flushed.add(`${line.cleaner}/${line.option}`);
      }
    }
    current.left = DEMO_SOURCES.flatMap(live).reduce((sum, o) => sum + o.bytes, 0);
    flushTimer = null;
    publish();
  }

  function stepFlush() {
    const current = flush;
    if (!current || current.finished) return;
    current.elapsedMs += 400;
    const running = current.lines.find((l) => l.state === 'running');
    if (running) running.state = 'done';
    const next = current.lines.find((l) => l.state === 'pending');
    if (!next) {
      endFlush(current);
      return;
    }
    next.state = 'running';
    current.current = next.label;
    publish();
    flushTimer = setTimeout(stepFlush, stepMs);
  }

  function beginFlush(dryRun: boolean, lines: DemoLine[]) {
    flush = {
      dryRun,
      finished: false,
      cancelled: false,
      started: Date.now(),
      elapsedMs: 0,
      finishedAt: null,
      lines,
      current: null,
      left: null,
    };
    publish();
    flushTimer = setTimeout(stepFlush, stepMs);
  }

  function needsConfirmation(lines: DemoLine[]): boolean {
    return lines.some((line) => {
      const option = find(line.cleaner).options.find((o) => o.id === line.option);
      return option?.risk?.level === 'danger';
    });
  }

  function leaveFlush() {
    if (flush && !flush.finished) throw new Error('a flush is running');
    flush = null;
  }

  const preferences = {
    language: 'auto',
    rememberWindow: true,
    onlyInstalled: true,
    closeAfterFlush: false,
    check: true,
    beta: false,
    communityCleaners: false,
    debugLog: false,
  };
  const kept = ['github.com', 'google.com', 'proton.me'];
  let locations: LocationView[] = [{ path: 'D:\\Builds\\obj', kind: 'folder' }];

  const underSite = (host: string, domain: string) =>
    host === domain || host.endsWith(`.${domain}`);

  function settingsView(): SettingsView {
    return {
      general: {
        theme,
        units,
        language: preferences.language,
        rememberWindow: preferences.rememberWindow,
      },
      cleaning: {
        onlyInstalled: preferences.onlyInstalled,
        closeAfterFlush: preferences.closeAfterFlush,
        confirm,
      },
      sites: [...kept].sort().map((domain) => ({
        domain,
        note: DEMO_HOSTS.filter((h) => underSite(h.host, domain))
          .flatMap((h) => h.browsers)
          .filter((browser, index, all) => all.indexOf(browser) === index)
          .sort()
          .join(' \u00b7 '),
      })),
      locations: locations.map((location) => ({ ...location })),
      updates: {
        check: preferences.check,
        beta: preferences.beta,
        communityCleaners: preferences.communityCleaners,
      },
      advanced: {
        debugLog: preferences.debugLog,
        logDir: 'C:\\Users\\demo\\AppData\\Local\\jtorregrosa\\flushr\\data\\logs',
      },
    };
  }

  const flag = (key: string, value: string): boolean => {
    if (value !== 'true' && value !== 'false') {
      throw new Error(`\`${value}\` is not valid for ${key}: expected true or false`);
    }
    return value === 'true';
  };

  const oneOf = <T extends string>(key: string, value: string, allowed: readonly T[]): T => {
    const found = allowed.find((candidate) => candidate === value);
    if (!found) throw new Error(`\`${value}\` is not valid for ${key}: use ${allowed.join(', ')}`);
    return found;
  };

  function changeSetting(key: string, value: string): void {
    switch (key) {
      case 'general.theme':
        theme = oneOf(key, value, ['system', 'paper', 'ink'] as const);
        break;
      case 'general.units':
        units = oneOf(key, value, ['iec', 'si'] as const);
        break;
      case 'general.language':
        preferences.language = oneOf(key, value, ['auto', 'en'] as const);
        break;
      case 'general.remember_window':
        preferences.rememberWindow = flag(key, value);
        break;
      case 'cleaning.only_installed':
        preferences.onlyInstalled = flag(key, value);
        break;
      case 'cleaning.close_after_flush':
        preferences.closeAfterFlush = flag(key, value);
        break;
      case 'cleaning.confirm':
        confirm = oneOf(key, value, ['hold', 'type'] as const);
        break;
      case 'updates.check':
        preferences.check = flag(key, value);
        break;
      case 'updates.beta':
        preferences.beta = flag(key, value);
        break;
      case 'updates.community_cleaners':
        preferences.communityCleaners = flag(key, value);
        break;
      case 'advanced.debug_log':
        preferences.debugLog = flag(key, value);
        break;
      default:
        throw new Error(`unknown setting \`${key}\``);
    }
  }

  function normalizeDomain(raw: string): string {
    const domain = raw
      .trim()
      .toLowerCase()
      .replace(/^\*?\./, '');
    if (!/^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(domain)) {
      throw new Error(`\`${raw.trim()}\` is not a valid domain`);
    }
    return domain;
  }

  function locationKind(path: string): string {
    if (/^[a-z]:\\windows(\\|$)/i.test(path)) return 'protected';
    return /\.[a-z0-9]+$/i.test(path) ? 'file' : 'folder';
  }

  /** Drops the sort key the demo keeps next to a row. */
  function withoutFound<T extends { found: number }>(entry: T): Omit<T, 'found'> {
    const copy: Partial<T> = { ...entry };
    delete copy.found;
    return copy as Omit<T, 'found'>;
  }

  const severity = (risk: RiskView | null | undefined) =>
    !risk ? 0 : risk.level === 'danger' ? 2 : 1;

  function activity(idle: number, isIdleNow: boolean): string {
    if (isIdleNow) return `idle ${idle} days`;
    if (idle === 0) return 'changed today';
    return idle === 1 ? 'changed yesterday' : `changed ${idle} days ago`;
  }

  /** The Projects view, by the same rules as the Rust view model. */
  function projectsView(): ProjectsView {
    const source = find(PROJECTS);
    const artifacts = scanned ? liveArtifacts() : [];
    const kinds: KindView[] = source.options.map((option) => {
      const found = artifacts.filter((a) => a.kind === option.id);
      return {
        id: option.id,
        label: CHIP_LABELS[option.id] ?? option.label,
        title: option.label,
        on: kindOn(option.id),
        size: size(sumBytes(found), units),
        count: found.length,
        risk: option.risk ?? null,
      };
    });
    const riskOf = (kind: string) => source.options.find((o) => o.id === kind)?.risk ?? null;
    const byGroup = new Map<string, Map<string, DemoArtifact[]>>();
    for (const artifact of artifacts) {
      const projects = byGroup.get(artifact.group) ?? new Map<string, DemoArtifact[]>();
      projects.set(artifact.project, [...(projects.get(artifact.project) ?? []), artifact]);
      byGroup.set(artifact.group, projects);
    }
    let total = 0;
    let available = 0;
    let idleCount = 0;
    let onCount = 0;
    const groups: (ProjectGroup & { found: number })[] = [];
    for (const [label, projects] of byGroup) {
      const rows: (ProjectView & { found: number })[] = [];
      let groupSelected = 0;
      let groupFound = 0;
      for (const [path, list] of projects) {
        const sorted = [...list].sort((a, b) => b.bytes - a.bytes);
        const idle = Math.max(0, ...sorted.map((a) => a.idle));
        const idleNow = sorted.some(isIdle);
        const lines: ArtifactView[] = sorted.map((a) => ({
          path: a.path,
          name: a.path.slice(path.length + 1),
          kind: a.kind,
          on: artifactOn(a),
          kindOn: kindOn(a.kind),
          size: size(a.bytes, units),
          risk: riskOf(a.kind),
        }));
        const selected = sumBytes(sorted.filter(artifactOn));
        const found = sumBytes(sorted);
        const on = lines.some((line) => line.on);
        const risk = lines
          .filter((line) => line.on)
          .reduce<RiskView | null>(
            (best, line) => (severity(line.risk) > severity(best) ? line.risk : best),
            null,
          );
        const ecosystems = [...new Set(sorted.map((a) => ECOSYSTEMS[a.kind] ?? 'Other'))].sort();
        rows.push({
          path,
          name: path.slice(label.length + 1),
          detail: [ecosystems.join(' · '), activity(idle, idleNow)].join(' · '),
          on,
          idle: idleNow,
          size: size(on ? selected : found, units),
          risk,
          artifacts: lines,
          found,
        });
        groupSelected += selected;
        groupFound += found;
        idleCount += idleNow ? 1 : 0;
        onCount += on ? 1 : 0;
      }
      rows.sort((a, b) => b.found - a.found);
      total += groupSelected;
      available += groupFound;
      groups.push({
        label,
        selected: size(groupSelected, units),
        available: size(groupFound, units),
        projects: rows.map((row) => withoutFound(row)),
        found: groupFound,
      });
    }
    groups.sort((a, b) => b.found - a.found);
    const projectCount = groups.reduce((sum, g) => sum + g.projects.length, 0);
    const leftOut = available - total;
    let sentence: string;
    if (!scanned) sentence = 'Nothing measured yet. Scan to find your projects.';
    else if (projectCount === 0) sentence = 'No projects found. Add a folder to look in.';
    else {
      const verb = projectCount === 1 ? 'project is' : 'projects are';
      sentence = `${idleCount} of ${group(projectCount)} ${verb} idle for more than ${idleDays} days.`;
      if (leftOut > 0) sentence += ` ${size(leftOut, units).text} more stays out until you add it.`;
    }
    return {
      scanned,
      total: size(total, units),
      available: size(available, units),
      projectCount,
      idleCount,
      onCount,
      idleDays,
      sentence,
      roots: [...projectRoots],
      rootsLabel: projectRoots.length === 0 ? 'All fixed drives' : projectRoots.join(' · '),
      kinds,
      groups: groups.map((entry) => withoutFound(entry)),
    };
  }

  const projectsPage = (): ProjectsPage => ({ projects: projectsView(), view: build() });

  function projectArtifacts(path: string): DemoArtifact[] {
    if (!scanned) throw new Error('scan first');
    return liveArtifacts().filter((artifact) => artifact.project === path);
  }

  if (options.state === 'scanning') runScan();

  return {
    get view() {
      return build();
    },
    getView: async () => build(),
    // The demo's running applications are fixed by its options.
    refreshRunning: async () => null,
    startScan: async () => {
      if (flush?.finished) flush = null;
      if (!scanning && !flush) runScan();
      return build();
    },
    startFlush: async (dryRun, confirmed) => {
      if (flush && !flush.finished) throw new Error('a flush is already running');
      if (!scanned || scanning) throw new Error('scan first');
      const lines: DemoLine[] = [];
      for (const source of DEMO_SOURCES) {
        const picked = entry(source.id).selected;
        for (const found of live(source)) {
          if (!picked.has(found.id) || !selectable(found)) continue;
          // Only the chosen project artifacts reach a flush.
          const artifacts = source.id === PROJECTS ? chosenOf(found.id) : null;
          const option = artifacts
            ? { ...found, bytes: sumBytes(artifacts), items: sumFiles(artifacts) }
            : found;
          if (option.bytes === 0 && option.items === 0) continue;
          const reason = blocked.get(source.id) ?? null;
          lines.push({
            cleaner: source.id,
            option: option.id,
            label: lineLabel(source, option),
            bytes: option.bytes,
            items: option.items,
            state: reason ? 'skipped' : 'pending',
            reason,
            ...(artifacts ? { artifacts: artifacts.map((a) => a.path) } : {}),
          });
        }
      }
      if (lines.length === 0) throw new Error('nothing to flush');
      if (!dryRun && !confirmed && needsConfirmation(lines)) {
        throw new Error('this flush includes irreversible items and needs confirmation');
      }
      flush = null;
      beginFlush(dryRun, lines);
      return build();
    },
    retryFlush: async (confirmed) => {
      const current = flush;
      if (!current?.finished) throw new Error('nothing to retry');
      const again = current.lines.filter(isSkipped);
      if (again.length === 0) throw new Error('nothing to retry');
      if (!current.dryRun && !confirmed && needsConfirmation(again)) {
        throw new Error('this flush includes irreversible items and needs confirmation');
      }
      for (const line of again) blocked.delete(line.cleaner);
      beginFlush(
        current.dryRun,
        again.map((line) => ({ ...line, state: 'pending', reason: null })),
      );
      return build();
    },
    cancelFlush: async () => {
      const current = flush;
      if (!current || current.finished) return;
      if (flushTimer) clearTimeout(flushTimer);
      current.cancelled = true;
      for (const line of current.lines) if (line.state === 'running') line.state = 'done';
      current.lines = current.lines.filter((line) => line.state !== 'pending');
      endFlush(current);
    },
    dismissFlush: async () => {
      if (flush?.finished) flush = null;
      return build();
    },
    cancelScan: async () => {
      if (scanning) {
        scanning = null;
        publish();
      }
    },
    setSource: async (id, on) => {
      leaveFlush();
      const source = find(id);
      const current = entry(id);
      if (on) {
        const remembered = [...(current.remembered ?? [])].filter((o) =>
          source.options.some((x) => x.id === o && selectable(x)),
        );
        const defaults = source.options.filter(isDefault).map((o) => o.id);
        const supported = source.options.filter(selectable).map((o) => o.id);
        current.selected = new Set(
          remembered.length ? remembered : defaults.length ? defaults : supported,
        );
      } else {
        if (current.selected.size) current.remembered = new Set(current.selected);
        current.selected = new Set();
      }
      return build();
    },
    setOption: async (id, optionId, on) => {
      leaveFlush();
      const source = find(id);
      const option = source.options.find((o) => o.id === optionId);
      if (!option) throw new Error(`unknown option \`${id}/${optionId}\``);
      if (!selectable(option)) return build();
      const current = entry(id);
      if (on) current.selected.add(optionId);
      else current.selected.delete(optionId);
      return build();
    },
    setTheme: async (next) => {
      theme = next;
      return build();
    },
    restartElevated: async () => {},
    installUpdate: async () => {
      updateFound = false;
      publish();
    },
    getSettings: async () => settingsView(),
    setSetting: async (key, value) => {
      changeSetting(key, value);
      return settingsView();
    },
    addSite: async (domain) => {
      const normalized = normalizeDomain(domain);
      if (!kept.includes(normalized)) kept.push(normalized);
      return settingsView();
    },
    removeSite: async (domain) => {
      const index = kept.indexOf(domain.trim().toLowerCase());
      if (index >= 0) kept.splice(index, 1);
      return settingsView();
    },
    listCookieHosts: async () =>
      DEMO_HOSTS.map((h) => ({
        host: h.host,
        browsers: [...h.browsers],
        kept: kept.some((domain) => underSite(h.host, domain)),
      })),
    addLocation: async (path) => {
      const clean = path.trim().replace(/[\\/]+$/, '');
      if (!/^([a-z]:|\\\\)/i.test(clean))
        throw new Error(`\`${path.trim()}\` is not an absolute path`);
      if (!locations.some((l) => l.path.toLowerCase() === clean.toLowerCase())) {
        locations = [...locations, { path: clean, kind: locationKind(clean) }];
      }
      return settingsView();
    },
    removeLocation: async (path) => {
      locations = locations.filter((l) => l.path.toLowerCase() !== path.trim().toLowerCase());
      return settingsView();
    },
    getProjects: async () => projectsPage(),
    setProject: async (path, on) => {
      leaveFlush();
      const found = projectArtifacts(path);
      if (found.length === 0) throw new Error(`no project at \`${path}\``);
      for (const artifact of found) projectOverrides.set(artifact.path, on);
      return projectsPage();
    },
    setArtifact: async (path, on) => {
      leaveFlush();
      if (!scanned) throw new Error('scan first');
      if (!liveArtifacts().some((artifact) => artifact.path === path)) {
        throw new Error(`no project folder at \`${path}\``);
      }
      projectOverrides.set(path, on);
      return projectsPage();
    },
    setProjectKind: async (kind, on) => {
      leaveFlush();
      if (!PROJECT_KINDS.some((option) => option.id === kind)) {
        throw new Error(`unknown option \`${PROJECTS}/${kind}\``);
      }
      if (on) entry(PROJECTS).selected.add(kind);
      else entry(PROJECTS).selected.delete(kind);
      return projectsPage();
    },
    setProjectIdleDays: async (days) => {
      if (!Number.isInteger(days) || days < 1 || days > 3650) {
        throw new Error(`\`${days}\` is not valid for cleaning.project_idle_days: use 1 to 3650`);
      }
      idleDays = days;
      return projectsPage();
    },
    addProjectRoot: async (path) => {
      const clean = path.trim().replace(/[\\/]+$/, '');
      if (!/^([a-z]:|\\\\)/i.test(clean)) {
        throw new Error(`\`${path.trim()}\` is not an absolute path`);
      }
      if (!projectRoots.some((root) => root.toLowerCase() === clean.toLowerCase())) {
        projectRoots = [...projectRoots, clean];
        if (scanned && !scanning && !flush) runScan();
      }
      return projectsPage();
    },
    removeProjectRoot: async (path) => {
      projectRoots = projectRoots.filter((root) => root.toLowerCase() !== path.toLowerCase());
      if (scanned && !scanning && !flush) runScan();
      return projectsPage();
    },
    pickLocation: async (kind) =>
      kind === 'folder' ? 'D:\\Projects\\cache' : 'D:\\Projects\\notes.log',
    onProgress: async (callback) => {
      progressListeners.add(callback);
      return () => progressListeners.delete(callback);
    },
    onView: async (callback) => {
      viewListeners.add(callback);
      return () => viewListeners.delete(callback);
    },
  };
}
