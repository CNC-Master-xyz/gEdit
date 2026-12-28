// The Backplot panel's markup for each state of the service, rendered with `svelte/server` and
// a fake service: the toolbar (2D/3D, Fit, the standard views in 3D only, the toggles, the
// caliper, Refresh), the buttons following the service's shared controls (the Backplot ribbon
// tab drives the same state), the vectors button disabled where there are none, the stale state,
// the channel picker, the notes and the "Not drawn" list. The gestures, the link to the editor and
// the caliper are `backplotView.test.ts` (the test environment has no DOM and no canvas).

import { render } from 'svelte/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { makeData } from '$lib/core/backplot/testData';
import type { BackplotState } from '$lib/app/backplot';
import type { BackplotData } from '$lib/core/backplot';

const fake = vi.hoisted(() => ({
  state: null as unknown as import('svelte/store').Writable<import('$lib/app/backplot').BackplotState>,
  controls: null as unknown as import('svelte/store').Writable<import('$lib/app/backplot').BackplotControls>,
  modes: new Map<string, '2d' | '3d'>(),
}));

vi.mock('$lib/app/backplot', async (original) => {
  const actual = await original<typeof import('$lib/app/backplot')>();
  const { writable: w } = await import('svelte/store');
  fake.state = w({} as never);
  fake.controls = w({ rapids: true, points: false, vectors: false, caliper: false });
  return {
    ...actual,
    backplot: {
      state: { subscribe: (run: (value: BackplotState) => void) => fake.state.subscribe(run) },
      controls: { subscribe: (run: (value: import('$lib/app/backplot').BackplotControls) => void) => fake.controls.subscribe(run) },
      setControls: (patch: Partial<import('$lib/app/backplot').BackplotControls>) => fake.controls.update((c) => ({ ...c, ...patch })),
      viewRequest: { subscribe: (run: (value: null) => void) => w(null).subscribe(run) },
      requestView: () => {},
      toggleMode: () => {},
      prefs: { subscribe: (run: (value: number) => void) => w(0).subscribe(run) },
      setVisible: () => {},
      refresh: () => {},
      modeOf: (id: string) => fake.modes.get(id) ?? null,
      setMode: (id: string, mode: '2d' | '3d') => fake.modes.set(id, mode),
      channelOf: (_id: string, data: BackplotData) => (data.channels.length > 0 ? 0 : null),
      setChannel: () => {},
      dispose: () => {},
    },
  };
});

vi.mock('$lib/monaco/editorService', async (original) => {
  const actual = await original<typeof import('$lib/monaco/editorService')>();
  return { ...actual, editor: { ...actual.editor, cursor: () => null, reveal: () => {}, onDidChangeCursor: () => () => {} } };
});

const { default: BackplotPanel } = await import('./BackplotPanel.svelte');

const MILL = makeData(
  [
    { from: [0, 0, 0], to: [10, 0, 0] },
    { from: [10, 0, 0], to: [10, 5, 0] },
    { from: [10, 5, 0], to: [10, null, 0] },
  ],
  { points: [{ line: 2, at: [10, 0, 0], vec: [0, 0, 1], vecSource: 3 }] },
);

const LATHE = makeData([{ from: [10, null, 0], to: [10, null, -30] }], { machineType: 'lathe' });

function ready(data: BackplotData, over: Partial<BackplotState> = {}): BackplotState {
  return { docId: 'doc1', empty: null, status: 'ready', data, error: null, version: 3, computingSince: null, ...over };
}

function markup(state: BackplotState): string {
  fake.state.set(state);
  return render(BackplotPanel).body;
}

const ids = (html: string): string[] => [...html.matchAll(/data-testid="(backplot-[a-z-]+)"/g)].map((m) => m[1]);
const button = (html: string, id: string): string => html.match(new RegExp(`<[a-z]+[^>]*data-testid="${id}"[^>]*>`))?.[0] ?? '';

beforeEach(() => {
  fake.modes.clear();
  fake.controls.set({ rapids: true, points: false, vectors: false, caliper: false });
});

describe('the Backplot panel', () => {
  it('shows only a message without a program, and for a file that is not one', () => {
    let html = markup({ docId: null, empty: 'no-document', status: 'idle', data: null, error: null, version: null, computingSince: null });
    expect(ids(html)).toEqual(['backplot-panel', 'backplot-status']);
    expect(html).toContain('Open a program to see its toolpath.');
    html = markup({ docId: 'x', empty: 'not-nc', status: 'idle', data: null, error: null, version: null, computingSince: null });
    expect(html).toContain('This file is not an NC program');
  });

  it('has the whole toolbar for a mill program, in 3D', () => {
    const html = markup(ready(MILL));
    expect(ids(html)).toEqual([
      'backplot-panel',
      'backplot-mode',
      'backplot-fit',
      'backplot-view-top',
      'backplot-view-front',
      'backplot-view-side',
      'backplot-view-iso',
      'backplot-rapids',
      'backplot-points',
      'backplot-vectors',
      'backplot-caliper',
      'backplot-refresh',
      'backplot-canvas',
      'backplot-status',
    ]);
    expect(button(html, 'backplot-panel')).toContain('data-mode="3d"');
    expect(button(html, 'backplot-mode')).toContain('aria-pressed="true"');
    expect(button(html, 'backplot-rapids')).toContain('aria-pressed="true"');
    expect(button(html, 'backplot-points')).toContain('aria-pressed="false"');
    expect(button(html, 'backplot-vectors')).not.toContain('disabled');
    expect(button(html, 'backplot-refresh')).toContain('data-stale="0"');
    expect(html).toContain('2 moves drawn.');
    // One move needs Y in 3D: said, with the count.
    expect(html).toContain('1 move needs Y, which is not known: not shown in 3D.');
  });

  it('opens a lathe program in 2D, without standard views, and with the vectors button disabled and saying why', () => {
    const html = markup(ready(LATHE));
    expect(button(html, 'backplot-panel')).toContain('data-mode="2d"');
    expect(button(html, 'backplot-mode')).toContain('aria-pressed="false"');
    expect(ids(html)).not.toContain('backplot-view-top');
    const vectors = button(html, 'backplot-vectors');
    expect(vectors).toContain('disabled');
    expect(vectors).toContain('title="This program has no tool vectors (a lathe program has none)"');
  });

  it('shows the toggles and the caliper as the service has them: what the ribbon tab sets is pressed here', () => {
    fake.controls.set({ rapids: false, points: true, vectors: true, caliper: true });
    const html = markup(ready(MILL));
    expect(button(html, 'backplot-rapids')).toContain('aria-pressed="false"');
    expect(button(html, 'backplot-points')).toContain('aria-pressed="true"');
    expect(button(html, 'backplot-vectors')).toContain('aria-pressed="true"');
    expect(button(html, 'backplot-caliper')).toContain('aria-pressed="true"');
    expect(html).toContain('data-testid="backplot-measure"');
    expect(html).toContain('Click the first point.');
  });

  it('does not show the vectors as on for a program that has none, whatever the service says', () => {
    fake.controls.set({ rapids: true, points: false, vectors: true, caliper: false });
    expect(button(markup(ready(LATHE)), 'backplot-vectors')).toContain('aria-pressed="false"');
  });

  it('follows the 2D/3D choice of the document', () => {
    fake.modes.set('doc1', '2d');
    expect(button(markup(ready(MILL)), 'backplot-panel')).toContain('data-mode="2d"');
  });

  it('marks Refresh in the stale state and says why', () => {
    const html = markup(ready(MILL, { status: 'stale' }));
    expect(button(html, 'backplot-refresh')).toContain('data-stale="1"');
    expect(button(html, 'backplot-status')).toContain('data-status="stale"');
    expect(html).toContain('The program has changed. Refresh to draw it again.');
  });

  it('shows a refusal and the computing state', () => {
    let html = markup({ ...ready(MILL), status: 'refused', data: null, error: 'The backplot needs a dialect profile.' });
    expect(html).toContain('No plot: The backplot needs a dialect profile.');
    html = markup(ready(MILL, { status: 'computing', computingSince: Date.now() }));
    expect(html).toContain('Computing the toolpath…');
    expect(button(html, 'backplot-refresh')).toContain('disabled');
  });

  it('offers the channels when the program has some', () => {
    const data = makeData([{ from: [0, 0, 0], to: [1, 0, 0], channel: 0 }], { channels: ['Turret 1', 'Turret 2'] });
    const html = markup(ready(data));
    expect(ids(html)).toContain('backplot-channel');
    expect(html).toContain('>Turret 1</option>');
    expect(html).toContain('>Turret 2</option>');
    expect(html).toContain('>All channels</option>');
  });

  it('lists what was not drawn, grouped by reason, each row with its line, an unknown reason as its id', () => {
    const data: BackplotData = {
      ...MILL,
      notDrawn: [
        { line: 7, reason: 'called-program', detail: 'L100' },
        { line: 8, reason: 'start-unknown', detail: 'X, Z' },
        { line: 9, reason: 'start-unknown', detail: 'X' },
        { line: 12, reason: 'brand-new', detail: 'what it is' },
      ],
    };
    const html = markup(ready(data));
    expect(button(html, 'backplot-notdrawn')).toContain('data-count="4"');
    expect(html).toContain('Not drawn: 4 blocks');
    const rows = [...html.matchAll(/data-testid="backplot-notdrawn-row" data-line="(\d+)" data-reason="([^"]+)"/g)].map((m) => [Number(m[1]), m[2]]);
    expect(rows).toEqual([
      [7, 'called-program'],
      [8, 'start-unknown'],
      [9, 'start-unknown'],
      [12, 'brand-new'],
    ]);
    expect(html).toContain('A subprogram call that is not followed');
    expect(html).toContain('The start of the move is not known');
    expect(html).toContain('>brand-new<');
    expect(html).toContain('what it is');
    expect(html).toContain('Line 12');
  });

  it('says what the data notes, the rotary moves and the contour blocks mean', () => {
    const data = makeData(
      [
        { from: [0, 0, 0], to: [1, 0, 0], flags: 2 },
        { from: [1, 0, 0], to: [2, 0, 0], flags: 4 },
      ],
      {},
    );
    data.notes = ['units-switched', 'mystery'];
    const html = markup(ready(data));
    expect(html).toContain('drawn as programmed');
    expect(html).toContain('The contour of a roughing cycle is drawn, its passes are not.');
    expect(html).toContain('The program switches between mm and inch');
    expect(html).toContain('>mystery<');
  });
});
