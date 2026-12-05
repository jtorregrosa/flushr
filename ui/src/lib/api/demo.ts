import type { CategoryView, Notice_Serialize, RiskView, Size } from '../bindings';
import { formatBytes, type Units } from '../format';
import type { Api, CleanView, OptionView, Progress, SourceView, Theme } from './types';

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
const MiB = 1024 * 1024;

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
];

type Selections = Record<string, { selected: Set<string>; remembered?: Set<string> }>;

const selectable = (option: DemoOption) => option.supported !== false;
const isDefault = (option: DemoOption) => selectable(option) && !option.risk && !option.admin;

function size(bytes: number, units: Units): Size {
  const text = formatBytes(bytes, units);
  const split = text.lastIndexOf(' ');
  return { bytes, text, value: text.slice(0, split), unit: text.slice(split + 1) };
}

function group(n: number): string {
  return n.toLocaleString('en-US');
}

export type DemoState = 'ready' | 'empty' | 'scanning';

export interface DemoOptions {
  /** Starting state; `empty` starts with every source off. */
  state?: DemoState;
  units?: Units;
  elevated?: boolean;
  /** Milliseconds between scan progress steps; 0 finishes on the next tick. */
  stepMs?: number;
}

/** Creates a fresh demo app. */
export function createDemoApi(options: DemoOptions = {}): Api & { readonly view: CleanView } {
  const units: Units = options.units ?? 'iec';
  const stepMs = options.stepMs ?? 120;
  let theme: Theme = 'system';
  let scanning: Progress | null = null;
  let scanned = options.state !== 'scanning';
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

  function build(): CleanView {
    const sources: SourceView[] = [];
    const categories = new Map<string, { selected: number; available: number; count: number }>();
    let total = 0;
    let totalFiles = 0;
    let available = 0;
    let contributing = 0;
    let adminFound = false;

    if (scanned) {
      for (const source of DEMO_SOURCES) {
        const selection = entry(source.id).selected;
        const on = source.options.some((o) => selection.has(o.id));
        const optionViews: OptionView[] = source.options.map((o) => ({
          id: o.id,
          label: o.label,
          on: selection.has(o.id),
          supported: selectable(o),
          size: size(o.bytes, units),
          items: o.items,
          risk: o.risk ?? null,
          admin: o.admin ?? false,
          warning: o.warning ?? null,
        }));
        const chosen = source.options.filter((o) => selection.has(o.id));
        const all = source.options.reduce((sum, o) => sum + o.bytes, 0);
        const picked = chosen.reduce((sum, o) => sum + o.bytes, 0);
        const files = chosen.reduce((sum, o) => sum + o.items, 0);
        const severity = (r?: RiskView) => (!r ? 0 : r.level === 'danger' ? 2 : 1);
        const risk = chosen.reduce<RiskView | null>(
          (best, o) => (severity(o.risk) > severity(best ?? undefined) ? (o.risk ?? best) : best),
          null,
        );
        adminFound ||= source.options.some((o) => o.admin && o.items > 0);
        sources.push({
          id: source.id,
          label: source.label,
          category: source.category,
          on,
          detail:
            source.options.length > 1
              ? `${chosen.length} of ${source.options.length} on`
              : `${group(source.options[0]?.items ?? 0)} items`,
          size: size(on ? picked : all, units),
          risk,
          options: optionViews,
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

    const categoryViews: CategoryView[] = [...categories].map(([category, c]) => ({
      category,
      label: CATEGORY_LABELS[category] ?? category,
      selected: size(c.selected, units),
      available: size(c.available, units),
      sourceCount: c.count,
    }));
    const leftOut = size(available - total, units);
    const state = scanning || !scanned ? 'scanning' : total === 0 ? 'empty' : 'ready';
    const notices: Notice_Serialize[] =
      adminFound && !options.elevated
        ? [
            {
              kind: 'admin',
              tag: 'NEEDS ADMIN',
              message: 'Some System items need administrator rights.',
              action: 'Restart as administrator',
            },
          ]
        : [];
    const sentence =
      state === 'scanning'
        ? 'Measuring what can go…'
        : state === 'empty'
          ? 'Nothing to flush. Switch a source on to add it.'
          : `${contributing} ${contributing === 1 ? 'source' : 'sources'}, ${group(totalFiles)} files. ${leftOut.text} more stays out until you add it.`;
    const status =
      state === 'scanning'
        ? {
            kind: 'busy' as const,
            message: `Scanning · ${scanning?.done ?? 0} of ${scanning?.total ?? 0} options · ${group(scanning?.files ?? 0)} files`,
          }
        : {
            kind: 'ready' as const,
            message: `Ready · ${group(totalFiles)} files · ${DEMO_SOURCES.length} sources · 0.8 s`,
          };

    return {
      state,
      units,
      theme,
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

  function runScan() {
    const optionsList = DEMO_SOURCES.flatMap((s) => s.options);
    scanning = { done: 0, total: optionsList.length, files: 0, bytes: size(0, units) };
    let bytes = 0;
    const step = () => {
      if (!scanning) return;
      const option = optionsList[scanning.done];
      if (!option) {
        scanning = null;
        scanned = true;
        publish();
        return;
      }
      bytes += option.bytes;
      scanning = {
        done: scanning.done + 1,
        total: scanning.total,
        files: (scanning.files ?? 0) + option.items,
        bytes: size(bytes, units),
      };
      for (const listener of progressListeners) listener(scanning);
      setTimeout(step, stepMs);
    };
    setTimeout(step, stepMs);
  }

  if (options.state === 'scanning') runScan();

  return {
    get view() {
      return build();
    },
    getView: async () => build(),
    startScan: async () => {
      if (!scanning) runScan();
      return build();
    },
    cancelScan: async () => {
      if (scanning) {
        scanning = null;
        publish();
      }
    },
    setSource: async (id, on) => {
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
