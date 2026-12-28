// The Backplot's contribution: the panel in the right region, the Backplot ribbon tab (its
// commands, groups and enablement) and the service told when the panel is on show. The panel's
// markup is `components/panels/BackplotPanel.test.ts`, the service `app/backplot.test.ts`.

import { get } from 'svelte/store';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { commands, resetCommandsForTest } from '$lib/app/registry/commands';
import { panels, resetPanelsForTest } from '$lib/app/registry/panels';
import { makeData } from '$lib/core/backplot/testData';
import { hasKey, t } from '$lib/i18n';
import { docs } from '$lib/stores/documents';
import { defaultLayout, layout } from '$lib/stores/layout';
import type { BackplotControls, BackplotState } from '$lib/app/backplot';
import type { Contribution } from '$lib/app/types';

const fake = vi.hoisted(() => ({
  visible: [] as boolean[],
  calls: [] as string[],
  modes: new Map<string, '2d' | '3d'>(),
  state: null as unknown as import('svelte/store').Writable<import('$lib/app/backplot').BackplotState>,
  controls: null as unknown as import('svelte/store').Writable<import('$lib/app/backplot').BackplotControls>,
  prefs: null as unknown as import('svelte/store').Writable<number>,
}));

vi.mock('$lib/components/panels/BackplotPanel.svelte', () => ({ default: { fake: 'BackplotPanel' } }));
vi.mock('$lib/app/backplot', async () => {
  const { writable: w } = await import('svelte/store');
  fake.state = w({ docId: null, empty: 'no-document', status: 'idle', data: null, error: null, version: null, computingSince: null } as never);
  fake.controls = w({ rapids: true, points: false, vectors: false, caliper: false });
  fake.prefs = w(0);
  return {
    backplot: {
      state: { subscribe: fake.state.subscribe },
      controls: { subscribe: fake.controls.subscribe },
      prefs: { subscribe: fake.prefs.subscribe },
      setVisible: (on: boolean) => fake.visible.push(on),
      setControls: (patch: Partial<BackplotControls>) => {
        fake.calls.push(`controls:${JSON.stringify(patch)}`);
        fake.controls.update((c) => ({ ...c, ...patch }));
      },
      requestView: (view: string) => fake.calls.push(`view:${view}`),
      toggleMode: () => fake.calls.push('mode'),
      refresh: () => fake.calls.push('refresh'),
      modeOf: (id: string) => fake.modes.get(id) ?? null,
    },
  };
});

const { default: contribution, toggleBackplot, updatePlot, BACKPLOT_PANEL_ID } = await import('./backplot');
const declared: Contribution = contribution;

const MILL = makeData([{ from: [0, 0, 0], to: [10, 0, 0] }], { points: [{ line: 1, at: [10, 0, 0], vec: [0, 0, 1], vecSource: 3 }] });
const MILL_NO_VECTORS = makeData([{ from: [0, 0, 0], to: [10, 0, 0] }]);
const LATHE = makeData([{ from: [10, null, 0], to: [10, null, -30] }], { machineType: 'lathe' });

function plot(data: ReturnType<typeof makeData> | null, over: Partial<BackplotState> = {}): void {
  fake.state.set({ docId: 'doc1', empty: null, status: data === null ? 'idle' : 'ready', data, error: null, version: 1, computingSince: null, ...over });
}

const ids = ['backplot.rapids', 'backplot.points', 'backplot.vectors', 'backplot.caliper', 'backplot.toggleMode', 'backplot.fit'];
const viewIds = ['backplot.viewTop', 'backplot.viewFront', 'backplot.viewSide', 'backplot.viewIso'];
const ncCtx = { activeDocId: 'doc1' } as never;

function register(): void {
  commands.register(declared.commands ?? []);
}

/** Registers the panel and shows it (the right region). */
function showPanel(): void {
  for (const def of declared.panels ?? []) panels.add(def);
  layout.show(BACKPLOT_PANEL_ID);
}

function enabled(id: string): boolean {
  return commands.isEnabled(id);
}

beforeEach(() => {
  resetCommandsForTest();
  plot(null, { docId: null, empty: 'no-document' });
  fake.controls.set({ rapids: true, points: false, vectors: false, caliper: false });
});

afterEach(() => {
  resetPanelsForTest();
  resetCommandsForTest();
  layout.restore(defaultLayout());
  fake.visible.length = 0;
  fake.calls.length = 0;
  fake.modes.clear();
});

describe('the Backplot contribution', () => {
  it('registers the panel in the right region', () => {
    expect(declared.id).toBe('backplot');
    expect(declared.panels).toEqual([
      { id: 'backplot', region: 'right', title: 'backplot.title', component: { fake: 'BackplotPanel' }, order: 10 },
    ]);
    expect(BACKPLOT_PANEL_ID).toBe('backplot');
  });

  it('declares the toggle (View category) and the tab’s commands (Backplot category), all without a key', () => {
    expect(declared.commands?.map((c) => [c.id, c.title, c.category, c.keys ?? null])).toEqual([
      ['view.toggleBackplot', 'backplot.toggle', 'view.category', null],
      ['backplot.refresh', 'backplot.command.refresh', 'backplot.category', null],
      ['backplot.rapids', 'backplot.command.rapids', 'backplot.category', null],
      ['backplot.points', 'backplot.command.points', 'backplot.category', null],
      ['backplot.vectors', 'backplot.command.vectors', 'backplot.category', null],
      ['backplot.caliper', 'backplot.command.caliper', 'backplot.category', null],
      ['backplot.toggleMode', 'backplot.command.mode', 'backplot.category', null],
      ['backplot.fit', 'backplot.command.fit', 'backplot.category', null],
      ['backplot.viewTop', 'backplot.command.top', 'backplot.category', null],
      ['backplot.viewFront', 'backplot.command.front', 'backplot.category', null],
      ['backplot.viewSide', 'backplot.command.side', 'backplot.category', null],
      ['backplot.viewIso', 'backplot.command.iso', 'backplot.category', null],
    ]);
    for (const def of declared.commands ?? []) expect(def.icon, def.id).toBeDefined();
  });

  it('puts every control on the Backplot tab, in the groups Panel, Show, Measure and View, and nothing on the View tab', () => {
    expect(declared.ribbon?.every((r) => r.tab === 'backplot')).toBe(true);
    const groups = new Map<string, string[]>();
    for (const r of declared.ribbon ?? []) groups.set(r.group, [...(groups.get(r.group) ?? []), r.command]);
    expect([...groups]).toEqual([
      ['backplot.group.panel', ['view.toggleBackplot', 'backplot.refresh']],
      ['backplot.group.show', ['backplot.rapids', 'backplot.points', 'backplot.vectors']],
      ['backplot.group.measure', ['backplot.caliper']],
      ['backplot.group.view', ['backplot.toggleMode', 'backplot.fit', 'backplot.viewTop', 'backplot.viewFront', 'backplot.viewSide', 'backplot.viewIso']],
    ]);
    const orders = (declared.ribbon ?? []).map((r) => r.order);
    expect(orders).toEqual([...orders].sort((a, b) => a - b));
    // The toggle is the tab's first button.
    expect(declared.ribbon?.[0]).toEqual({ tab: 'backplot', group: 'backplot.group.panel', command: 'view.toggleBackplot', order: 10 });
    // Every ribbon entry is a declared command.
    const known = new Set((declared.commands ?? []).map((c) => c.id));
    for (const r of declared.ribbon ?? []) expect(known.has(r.command), r.command).toBe(true);
  });

  it('has a message for every title, category and group', () => {
    const keys = [
      ...(declared.commands ?? []).flatMap((c) => [c.title, c.category ?? '']),
      ...(declared.panels ?? []).map((p) => p.title),
      ...(declared.ribbon ?? []).map((r) => r.group),
    ];
    expect(keys.filter((key) => !hasKey(key))).toEqual([]);
    expect(t('backplot.group.panel')).toBe('Panel');
    expect(t('backplot.command.refresh')).toBe('Update');
  });
});

describe('view.toggleBackplot', () => {
  it('shows the right panel, and hides it on the second run', async () => {
    for (const def of declared.panels ?? []) panels.add(def);
    await declared.commands?.[0].run({} as never);
    expect(get(layout.state).right).toMatchObject({ visible: true, active: 'backplot' });
    toggleBackplot();
    expect(get(layout.state).right.visible).toBe(false);
    toggleBackplot();
    expect(get(layout.state).right).toMatchObject({ visible: true, active: 'backplot' });
  });

  it('hides the region when another right panel is registered too, and does not bring that one up', () => {
    for (const def of declared.panels ?? []) panels.add(def);
    panels.add({ id: 'other', region: 'right', title: 'backplot.title', component: {} as never, order: 20 });
    toggleBackplot();
    toggleBackplot();
    expect(get(layout.state).right).toMatchObject({ visible: false, active: 'backplot' });
  });

  it('shows the Backplot when the other right panel is the one on show', () => {
    for (const def of declared.panels ?? []) panels.add(def);
    panels.add({ id: 'other', region: 'right', title: 'backplot.title', component: {} as never, order: 20 });
    layout.show('other');
    toggleBackplot();
    expect(get(layout.state).right).toMatchObject({ visible: true, active: 'backplot' });
  });
});

describe('the Backplot tab’s commands: enablement', () => {
  it('are all disabled while the panel is hidden, whatever the plot', () => {
    register();
    for (const def of declared.panels ?? []) panels.add(def);
    plot(MILL);
    for (const id of [...ids, ...viewIds]) expect(enabled(id), id).toBe(false);
  });

  it('are all disabled while the panel is on show but has no plot (nothing computed, a refusal, no program)', () => {
    register();
    showPanel();
    plot(null);
    for (const id of [...ids, ...viewIds]) expect(enabled(id), id).toBe(false);
    plot(null, { status: 'refused', error: 'No dialect.' });
    for (const id of [...ids, ...viewIds]) expect(enabled(id), id).toBe(false);
    plot(null, { docId: null, empty: 'no-document' });
    for (const id of [...ids, ...viewIds]) expect(enabled(id), id).toBe(false);
  });

  it('are enabled for a mill program on show, in 3D; vectors only for a program that has tool vectors', () => {
    register();
    showPanel();
    plot(MILL);
    for (const id of [...ids, ...viewIds]) expect(enabled(id), id).toBe(true);
    plot(MILL_NO_VECTORS);
    expect(enabled('backplot.vectors')).toBe(false);
    for (const id of ids.filter((x) => x !== 'backplot.vectors')) expect(enabled(id), id).toBe(true);
  });

  it('keep the plot’s commands on while it is computing again or stale, and the standard views off in 2D', () => {
    register();
    showPanel();
    plot(MILL, { status: 'stale' });
    expect(enabled('backplot.fit')).toBe(true);
    plot(MILL, { status: 'computing', computingSince: 1 });
    expect(enabled('backplot.points')).toBe(true);
    // A lathe program opens in 2D: no standard views, but Fit and the 2D/3D switch stay.
    plot(LATHE);
    expect(enabled('backplot.toggleMode')).toBe(true);
    expect(enabled('backplot.fit')).toBe(true);
    for (const id of viewIds) expect(enabled(id), id).toBe(false);
    // The document's own choice wins over the default.
    fake.modes.set('doc1', '3d');
    for (const id of viewIds) expect(enabled(id), id).toBe(true);
    fake.modes.set('doc1', '2d');
    plot(MILL);
    for (const id of viewIds) expect(enabled(id), id).toBe(false);
  });

  it('enables Update for an NC program, whether or not the panel is on show, and not while it computes', () => {
    register();
    const id = docs.add({
      path: 'C:/jobs/a.nc',
      untitledIndex: 0,
      profileId: 'fanuc-gcode',
      encoding: { encoding: 'utf-8', hasBom: false },
      eol: 'lf',
      eolMixedOnLoad: false,
      nul: { leader: 0, trailer: 0, stripped: 0 },
      textDirty: false,
      metaDirty: false,
      disk: null,
      external: 'none',
      readOnly: false,
      readOnlyReason: null,
    });
    try {
      const refresh = commands.get('backplot.refresh')!;
      expect(refresh.enabled?.({ activeDocId: id } as never)).toBe(true);
      expect(refresh.enabled?.({ activeDocId: null } as never)).toBe(false);
      plot(MILL, { status: 'computing', computingSince: 1 });
      expect(refresh.enabled?.({ activeDocId: id } as never)).toBe(false);
    } finally {
      docs.remove(id);
    }
  });

  it('keeps Update off for a file that is not an NC program', () => {
    register();
    const id = docs.add({
      path: 'C:/cfg/settings.json',
      untitledIndex: 0,
      profileId: 'fanuc-gcode',
      encoding: { encoding: 'utf-8', hasBom: false },
      eol: 'lf',
      eolMixedOnLoad: false,
      nul: { leader: 0, trailer: 0, stripped: 0 },
      textDirty: false,
      metaDirty: false,
      disk: null,
      external: 'none',
      readOnly: false,
      readOnlyReason: null,
    });
    try {
      expect(commands.get('backplot.refresh')!.enabled?.({ activeDocId: id } as never)).toBe(false);
    } finally {
      docs.remove(id);
    }
  });
});

describe('the Backplot tab’s commands: what they do', () => {
  beforeEach(() => {
    register();
    showPanel();
    plot(MILL);
  });

  it('flip the panel’s toggles through the service, and again to flip back', async () => {
    await commands.run('backplot.points');
    expect(get(fake.controls).points).toBe(true);
    await commands.run('backplot.points');
    expect(get(fake.controls).points).toBe(false);
    await commands.run('backplot.rapids');
    expect(get(fake.controls).rapids).toBe(false);
    await commands.run('backplot.vectors');
    expect(get(fake.controls).vectors).toBe(true);
    await commands.run('backplot.caliper');
    expect(get(fake.controls).caliper).toBe(true);
  });

  it('ask the service for Fit, a standard view and the other mode', async () => {
    await commands.run('backplot.fit');
    await commands.run('backplot.viewTop');
    await commands.run('backplot.viewFront');
    await commands.run('backplot.viewSide');
    await commands.run('backplot.viewIso');
    await commands.run('backplot.toggleMode');
    expect(fake.calls).toEqual(['view:fit', 'view:top', 'view:front', 'view:side', 'view:iso', 'mode']);
  });

  it('do nothing when disabled (the status bar says so)', async () => {
    plot(null);
    expect(await commands.run('backplot.points')).toBe(false);
    expect(fake.calls).toEqual([]);
  });

  it('Update opens the panel when it is not on show, then computes; with the panel on show it only computes', () => {
    layout.hide('right');
    updatePlot();
    expect(get(layout.state).right).toMatchObject({ visible: true, active: 'backplot' });
    expect(fake.calls).toEqual(['refresh']);
    updatePlot();
    expect(fake.calls).toEqual(['refresh', 'refresh']);
    expect(get(layout.state).right.active).toBe('backplot');
  });
});

describe('activate', () => {
  it('tells the service while the panel is on show, and stops on dispose', () => {
    for (const def of declared.panels ?? []) panels.add(def);
    const dispose = declared.activate?.() as () => void;
    expect(fake.visible).toEqual([false]);
    toggleBackplot();
    expect(fake.visible.at(-1)).toBe(true);
    layout.hide('right');
    expect(fake.visible.at(-1)).toBe(false);
    toggleBackplot();
    expect(fake.visible.at(-1)).toBe(true);
    dispose();
    expect(fake.visible.at(-1)).toBe(false);
    const count = fake.visible.length;
    toggleBackplot();
    expect(fake.visible).toHaveLength(count);
  });

  it('bumps the command registry when what the buttons depend on changes, so the ribbon re-reads them', () => {
    register();
    for (const def of declared.panels ?? []) panels.add(def);
    const dispose = declared.activate?.() as () => void;
    const seen: number[] = [];
    const stop = commands.changed.subscribe((n) => seen.push(n));
    const base = seen.length;
    layout.show(BACKPLOT_PANEL_ID);
    plot(MILL);
    fake.modes.set('doc1', '2d');
    fake.prefs.update((n) => n + 1);
    stop();
    // Showing the panel with no plot changes nothing the buttons read; the plot arriving does, and so does the mode.
    expect(seen.length - base).toBeGreaterThanOrEqual(2);
    dispose();
  });
});

describe('the pressed state of the tab’s switches', () => {
  const states = (): (boolean | undefined)[] =>
    ['backplot.rapids', 'backplot.points', 'backplot.vectors', 'backplot.caliper', 'backplot.toggleMode'].map((id) => commands.isPressed(id));

  it('is that of the panel’s buttons, whoever switched', () => {
    register();
    showPanel();
    plot(MILL);
    expect(states()).toEqual([true, false, false, false, true]);
    fake.controls.set({ rapids: false, points: true, vectors: true, caliper: true }); // as the panel does
    expect(states()).toEqual([false, true, true, true, true]);
    fake.modes.set('doc1', '2d');
    expect(commands.isPressed('backplot.toggleMode')).toBe(false);
    plot(MILL_NO_VECTORS); // the panel's button is off for a program without tool vectors
    expect(commands.isPressed('backplot.vectors')).toBe(false);
  });

  it('is on the Backplot button while the panel is the one on show, and on no one-off button', () => {
    register();
    expect(commands.isPressed('view.toggleBackplot')).toBe(false);
    showPanel();
    expect(commands.isPressed('view.toggleBackplot')).toBe(true);
    layout.hide('right'); // the panel's ✕
    expect(commands.isPressed('view.toggleBackplot')).toBe(false);
    for (const id of ['backplot.refresh', 'backplot.fit', ...viewIds]) expect(commands.isPressed(id), id).toBeUndefined();
  });

  it('is read again when a switch is flipped in the panel', async () => {
    register();
    showPanel();
    plot(MILL);
    const dispose = (await declared.activate?.()) as () => void;
    let bumps = 0;
    const stop = commands.changed.subscribe(() => bumps++);
    const before = bumps;
    fake.controls.update((c) => ({ ...c, points: true }));
    expect(bumps).toBeGreaterThan(before);
    stop();
    dispose();
  });
});
