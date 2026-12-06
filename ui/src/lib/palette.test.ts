import { describe, expect, it, vi } from 'vitest';
import { createDemoApi } from './api/demo';
import { entries, fuzzy, type PaletteActions, type PaletteContext } from './palette';

function actions(): PaletteActions {
  return {
    rescan: vi.fn(async () => undefined),
    flush: vi.fn(async () => undefined),
    openSettings: vi.fn(async () => undefined),
    closeSettings: vi.fn(),
    closeProjects: vi.fn(async () => undefined),
    cycleTheme: vi.fn(async () => undefined),
    reveal: vi.fn(async () => undefined),
  };
}

async function context(overrides: Partial<PaletteContext> = {}): Promise<PaletteContext> {
  const view = await createDemoApi().getView();
  return { view, screen: 'clean', risky: false, actions: actions(), ...overrides };
}

describe('fuzzy', () => {
  it('matches letters in order, case-insensitively', () => {
    expect(fuzzy('rec', 'Recycle Bin')).not.toBeNull();
    expect(fuzzy('ffc', 'Firefox · Cache')).not.toBeNull();
    expect(fuzzy('REC', 'recycle bin')).not.toBeNull();
    expect(fuzzy('xyz', 'Recycle Bin')).toBeNull();
    expect(fuzzy('nib', 'Recycle Bin')).toBeNull();
  });

  it('ranks a prefix and consecutive letters higher', () => {
    const prefix = fuzzy('rec', 'Recycle Bin') ?? 0;
    const scattered = fuzzy('rec', 'Firefox · Cache') ?? 0;
    expect(prefix).toBeGreaterThan(scattered);
    expect(fuzzy('', 'anything')).toBe(0);
  });
});

describe('entries', () => {
  it('lists actions first, then the first sources, for an empty query', async () => {
    const list = entries('', await context());
    expect(list[0]?.section).toBe('actions');
    expect(list.map((entry) => entry.label)).toContain('Scan again');
    expect(list.filter((entry) => entry.section === 'sources').length).toBeLessThanOrEqual(6);
    const firstSource = list.findIndex((entry) => entry.section === 'sources');
    const lastAction = list.map((entry) => entry.section).lastIndexOf('actions');
    expect(firstSource).toBeGreaterThan(lastAction);
  });

  it('finds an option of the System source by a few letters, with its category and size', async () => {
    const list = entries('recy', await context());
    expect(list[0]).toMatchObject({ section: 'sources', label: 'System · Recycle Bin' });
    expect(list[0]?.detail).toBe('System');
    expect(list[0]?.meta).toMatch(/B$/);
  });

  it('finds an option as Source · Option', async () => {
    const labels = entries('chrcac', await context()).map((entry) => entry.label);
    expect(labels).toContain('Google Chrome · Cache');
  });

  it('reveals the source when a source or option result runs', async () => {
    const context_ = await context();
    entries('chrcac', context_)
      .find((entry) => entry.label === 'Google Chrome · Cache')
      ?.run();
    expect(context_.actions.reveal).toHaveBeenCalledWith('google_chrome');
  });

  it('only lists actions that can run now', async () => {
    const ready = await context();
    const labels = (c: PaletteContext) => entries('', c).map((entry) => entry.label);
    expect(labels(ready)).toEqual(
      expect.arrayContaining(['Flush selection', 'Dry run', 'Open Settings']),
    );

    expect(labels({ ...ready, risky: true })).not.toContain('Flush selection');
    expect(labels({ ...ready, risky: true })).toContain('Dry run');

    const scanning = { ...ready.view, state: 'scanning' as const };
    const busy = labels({ ...ready, view: scanning });
    expect(busy).not.toContain('Scan again');
    expect(busy).not.toContain('Flush selection');
    expect(busy).not.toContain('Dry run');

    const onSettings = labels({ ...ready, screen: 'settings' });
    expect(onSettings).toContain('Back to the Clean view');
    expect(onSettings).not.toContain('Open Settings');
  });

  it('leaves Settings before an action of the Clean view runs', async () => {
    const c = await context({ screen: 'settings' });
    entries('', c)
      .find((entry) => entry.label === 'Dry run')
      ?.run();
    expect(c.actions.closeSettings).toHaveBeenCalled();
    expect(c.actions.flush).toHaveBeenCalledWith(true);
  });

  it('returns nothing when no letters match', async () => {
    expect(entries('qqqq', await context())).toEqual([]);
  });
});
