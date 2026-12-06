import type { CleanView } from './api';

/** What running a palette result does; `ViewStore` provides all of it. */
export interface PaletteActions {
  rescan(): Promise<void>;
  flush(dryRun: boolean): Promise<void>;
  openSettings(): Promise<void>;
  closeSettings(): void;
  closeProjects(): Promise<void>;
  cycleTheme(): Promise<void>;
  reveal(sourceId: string): Promise<void>;
}

export interface PaletteContext {
  view: CleanView;
  screen: 'clean' | 'settings' | 'projects';
  /** The receipt holds an irreversible item. */
  risky: boolean;
  actions: PaletteActions;
}

export interface Entry {
  id: string;
  section: 'sources' | 'actions';
  label: string;
  detail: string;
  meta: string;
  run: () => void;
}

const WORD_START = ' ·-_/';
const MAX_SOURCES = 6;

/**
 * Case-insensitive subsequence match: every typed letter must appear in `text`, in
 * order. Higher scores are better; `null` means no match.
 */
export function fuzzy(query: string, text: string): number | null {
  const wanted = query.toLowerCase().replace(/\s+/g, '');
  if (!wanted) return 0;
  const haystack = text.toLowerCase();
  let score = 0;
  let from = 0;
  let previous = -2;
  for (const letter of wanted) {
    const at = haystack.indexOf(letter, from);
    if (at < 0) return null;
    score += 10;
    if (at === previous + 1) score += 8;
    if (at === 0 || WORD_START.includes(haystack.charAt(at - 1))) score += 6;
    score -= Math.min(at - from, 5);
    previous = at;
    from = at + 1;
  }
  if (haystack.startsWith(wanted)) score += 20;
  return score;
}

function best(query: string, label: string, detail: string): number | null {
  const byLabel = fuzzy(query, label);
  const byBoth = fuzzy(query, `${label} ${detail}`);
  if (byLabel === null) return byBoth === null ? null : byBoth - 5;
  return byLabel;
}

function categoryLabel(view: CleanView, category: string): string {
  return view.categories.find((entry) => entry.category === category)?.label ?? category;
}

function sourceEntries(query: string, context: PaletteContext): Entry[] {
  const { view, actions } = context;
  const found: { score: number; entry: Entry }[] = [];
  for (const source of view.sources) {
    const category = categoryLabel(view, source.category);
    const detail = `${category} · ${source.detail}`;
    const score = best(query, source.label, detail);
    if (score !== null) {
      found.push({
        score,
        entry: {
          id: `source:${source.id}`,
          section: 'sources',
          label: source.label,
          detail,
          meta: source.size.text,
          run: () => void actions.reveal(source.id),
        },
      });
    }
    if (!query.trim()) continue;
    for (const option of source.options) {
      if (!option.supported || (option.size.bytes ?? 0) <= 0) continue;
      const label = `${source.label} · ${option.label}`;
      const optionScore = best(query, label, category);
      if (optionScore === null) continue;
      found.push({
        score: optionScore - 1,
        entry: {
          id: `option:${source.id}/${option.id}`,
          section: 'sources',
          label,
          detail: category,
          meta: option.size.text,
          run: () => void actions.reveal(source.id),
        },
      });
    }
  }
  const sorted = query.trim() ? [...found].sort((a, b) => b.score - a.score) : found;
  return sorted.slice(0, MAX_SOURCES).map((item) => item.entry);
}

function actionEntries(query: string, context: PaletteContext): Entry[] {
  const { view, screen, risky, actions } = context;
  const idle = view.state !== 'scanning' && view.state !== 'flushing';
  const ready = view.state === 'ready';
  const onClean = (run: () => Promise<void>) => () => {
    if (screen === 'settings') actions.closeSettings();
    void run();
  };
  const all: (Entry | null)[] = [
    idle
      ? {
          id: 'action:scan',
          section: 'actions',
          label: view.state === 'idle' ? 'Scan' : 'Scan again',
          detail: '',
          meta: '',
          run: onClean(() => actions.rescan()),
        }
      : null,
    ready && !risky
      ? {
          id: 'action:flush',
          section: 'actions',
          label: 'Flush selection',
          detail: view.total.text,
          meta: 'Ctrl ⏎',
          run: onClean(() => actions.flush(false)),
        }
      : null,
    ready
      ? {
          id: 'action:dry',
          section: 'actions',
          label: 'Dry run',
          detail: 'Deletes nothing',
          meta: 'Shift Ctrl ⏎',
          run: onClean(() => actions.flush(true)),
        }
      : null,
    screen !== 'clean'
      ? {
          id: 'action:back',
          section: 'actions',
          label: 'Back to the Clean view',
          detail: '',
          meta: 'Esc',
          run: () =>
            screen === 'settings' ? actions.closeSettings() : void actions.closeProjects(),
        }
      : {
          id: 'action:settings',
          section: 'actions',
          label: 'Open Settings',
          detail: '',
          meta: 'Ctrl ,',
          run: () => void actions.openSettings(),
        },
    {
      id: 'action:theme',
      section: 'actions',
      label: 'Switch theme',
      detail: `Now ${view.theme}`,
      meta: '',
      run: () => void actions.cycleTheme(),
    },
  ];
  const available = all.filter((entry): entry is Entry => entry !== null);
  if (!query.trim()) return available;
  return available
    .map((entry) => ({ entry, score: best(query, entry.label, entry.detail) }))
    .filter((item): item is { entry: Entry; score: number } => item.score !== null)
    .sort((a, b) => b.score - a.score)
    .map((item) => item.entry);
}

/**
 * The palette results for `query`: sources first when searching, actions first when the
 * query is empty.
 */
export function entries(query: string, context: PaletteContext): Entry[] {
  const sources = sourceEntries(query, context);
  const actions = actionEntries(query, context);
  return query.trim() ? [...sources, ...actions] : [...actions, ...sources];
}
