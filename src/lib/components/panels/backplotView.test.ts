// The Backplot panel's interaction without a DOM: a click on a line reveals the block whose
// coordinates begin it (`fromLine`), a drag does not click, the cursor line becomes the
// highlight, the caliper takes two snapped points and reads them out, a large model is
// decimated while dragging, and the texts of the reason and note ids fall back to the id.

import { afterEach, describe, expect, it, vi } from 'vitest';
import { FLAG_CONTOUR, buildModel, project, resolveStyle, type RenderContext } from '$lib/core/backplot';
import { bigData, makeData } from '$lib/core/backplot/testData';
import {
  BackplotView,
  CLICK_SLOP_PX,
  DECIMATE_ABOVE_VERTICES,
  contextOf,
  followSize,
  followWheel,
  goToBlock,
  hasContourMoves,
  hasRotaryMoves,
  hasVectors,
  notDrawableTexts,
  notDrawnGroups,
  noteText,
  readoutLabel,
  readoutRows,
  reasonLabel,
} from './backplotView';

/** Three moves of a mill program: lines 2, 3, 4, each beginning at the block before it. */
const MILL = makeData(
  [
    { from: [0, 0, 0], to: [100, 0, 0], line: 2, fromLine: 1 },
    { from: [100, 0, 0], to: [100, 50, 0], line: 3, fromLine: 2 },
    { from: [100, 50, 0], to: [0, 50, -10], line: 4, fromLine: 3 },
  ],
  {
    points: [
      { line: 2, at: [100, 0, 0], vec: [0, 0, 1], vecSource: 1 },
      { line: 3, at: [100, 50, 0] },
      { line: 4, at: [0, 50, -10] },
    ],
  },
);

/** A lathe contour in 2D: X is a radius. */
const LATHE = makeData(
  [
    { from: [10, null, 0], to: [10, null, -30], line: 5, fromLine: 4 },
    { from: [10, null, -30], to: [20, null, -40], line: 6, fromLine: 5 },
  ],
  { machineType: 'lathe', points: [{ line: 5, at: [10, null, -30] }, { line: 6, at: [20, null, -40] }] },
);

function setup(data = MILL, mode: '2d' | '3d' = '3d') {
  const reveal = vi.fn<(line: number) => void>();
  const changed = vi.fn();
  const invalidate = vi.fn();
  const view = new BackplotView({ reveal, changed, invalidate });
  view.resize(400, 300);
  view.setModel(buildModel(data, { mode }), true);
  return { view, reveal, changed, invalidate };
}

/** The screen point of a model point under the view's camera. */
function at(view: BackplotView, x: number, y: number, z: number): [number, number] {
  const p = project(view.camera, x, y, z);
  return [p[0], p[1]];
}

function click(view: BackplotView, [x, y]: [number, number], button = 0): void {
  view.pointerDown(x, y, button, false);
  view.pointerUp(x, y);
}

describe('the fit follows the size of the canvas', () => {
  it('fits again after a resize while the camera is the one Fit made', () => {
    const { view } = setup();
    view.resize(200, 150); // the notes under the plot took room
    const [x0, y0] = at(view, 0, 0, 0);
    const [x1, y1] = at(view, 100, 50, 0);
    for (const v of [x0, x1]) expect(v).toBeGreaterThanOrEqual(0), expect(v).toBeLessThanOrEqual(200);
    for (const v of [y0, y1]) expect(v).toBeGreaterThanOrEqual(0), expect(v).toBeLessThanOrEqual(150);
  });

  it('keeps a camera the user has zoomed when the canvas is resized', () => {
    const { view } = setup();
    view.wheel(200, 150, -120);
    const before = view.camera;
    view.resize(200, 150);
    expect(view.camera).toEqual(before);
  });
});

describe('plot to editor', () => {
  it('reveals the block whose coordinates begin the line clicked', () => {
    const { view, reveal } = setup();
    click(view, at(view, 50, 0, 0)); // the middle of the first move (lines 1 → 2)
    expect(reveal).toHaveBeenCalledWith(1);
    click(view, at(view, 100, 25, 0)); // the second move (lines 2 → 3)
    expect(reveal).toHaveBeenLastCalledWith(2);
  });

  it('does nothing for a click beside the path, a right click or a drag', () => {
    const { view, reveal } = setup();
    view.click(5, 5);
    click(view, at(view, 50, 0, 0), 2);
    const [x, y] = at(view, 50, 0, 0);
    view.pointerDown(x, y, 0, false);
    view.pointerMove(x + CLICK_SLOP_PX + 6, y + 2);
    view.pointerUp(x + CLICK_SLOP_PX + 6, y + 2);
    expect(reveal).not.toHaveBeenCalled();
  });

  it('turns the view on a left drag in 3D and pans it in 2D', () => {
    const mill = setup().view;
    const before = mill.camera;
    mill.pointerDown(200, 150, 0, false);
    mill.pointerMove(240, 150);
    expect(mill.dragging).toBe(true);
    mill.pointerUp(240, 150);
    expect(mill.camera.yaw).not.toBe(before.yaw);
    expect(mill.dragging).toBe(false);

    const lathe = setup(LATHE, '2d').view;
    const pan = lathe.camera.panX;
    lathe.pointerDown(200, 150, 0, false);
    lathe.pointerMove(230, 150);
    lathe.pointerUp(230, 150);
    expect(lathe.camera.panX).toBe(pan + 30);
  });

  it('pans on a Shift+left drag in 3D without clicking', () => {
    const { view, reveal } = setup();
    const before = view.camera;
    view.pointerDown(200, 150, 0, true);
    view.pointerMove(210, 160);
    view.pointerUp(210, 160);
    expect(view.camera.yaw).toBe(before.yaw);
    expect(view.camera.panX).toBe(before.panX + 10);
    view.pointerDown(200, 150, 0, true);
    view.pointerUp(200, 150);
    expect(reveal).not.toHaveBeenCalled();
  });

  it('zooms about the cursor on the wheel', () => {
    const { view } = setup();
    const scale = view.camera.scale;
    view.wheel(200, 150, -100);
    expect(view.camera.scale).toBeGreaterThan(scale);
  });
});

describe('editor to plot', () => {
  it('highlights the point of the cursor line and the moves that start there', () => {
    const { view, invalidate } = setup();
    invalidate.mockClear();
    view.setCursorLine(3);
    expect(view.highlight).toMatchObject({ line: 3, pointLine: 3, exact: true, points: [1], starting: [2], making: [1] });
    expect(invalidate).toHaveBeenCalled();
    view.setCursorLine(null);
    expect(view.highlight).toBeNull();
  });

  it('keeps the highlight of the cursor line for a new model of the same program', () => {
    const { view } = setup();
    view.setCursorLine(2);
    view.setModel(buildModel(MILL, { mode: '3d' }), false);
    expect(view.highlight?.pointLine).toBe(2);
  });
});

describe('the caliper', () => {
  it('measures between two snapped points, and a third click starts over', () => {
    const { view, reveal, changed } = setup();
    view.setCaliper(true);
    click(view, at(view, 0, 0, 0));
    expect(view.caliperA?.point).toEqual([0, 0, 0]);
    expect(view.measurement()).toBeNull();
    const [x, y] = at(view, 100, 50, 0);
    click(view, [x + 3, y - 2]); // snaps to the programmed point
    expect(view.caliperB?.point).toEqual([100, 50, 0]);
    const m = view.measurement();
    expect(m).toMatchObject({ dx: 100, dy: 50, dz: 0, dxDiameter: null, units: 'mm' });
    expect(m?.distance).toBeCloseTo(Math.hypot(100, 50), 9);
    expect(reveal).not.toHaveBeenCalled();
    expect(changed).toHaveBeenCalled();
    expect(readoutRows(m!).map((r) => [r.key, r.value])).toEqual([
      ['distance', '111.803 mm'],
      ['dx', '100 mm'],
      ['dy', '50 mm'],
      ['dz', '0 mm'],
    ]);

    click(view, at(view, 100, 0, 0));
    expect(view.caliperA?.point).toEqual([100, 0, 0]);
    expect(view.caliperB).toBeNull();
  });

  it('reads a lathe difference as a radius and as a diameter, without Y', () => {
    const { view } = setup(LATHE, '2d');
    view.setCaliper(true);
    click(view, at(view, -30, 10, 0)); // model (Z, X, 0)
    click(view, at(view, -40, 20, 0));
    const m = view.measurement()!;
    expect(m).toMatchObject({ dx: 10, dy: null, dz: -10, dxDiameter: 20 });
    const rows = readoutRows(m);
    expect(rows.map((r) => r.key)).toEqual(['distance', 'dx', 'dxDiameter', 'dz', 'angle']);
    expect(readoutLabel('dx', 'lathe')).toBe('ΔX (radius)');
    expect(readoutLabel('dxDiameter', 'lathe')).toBe('ΔX (diameter)');
  });

  it('shows a point under the cursor while placing, and nothing once switched off', () => {
    const { view } = setup();
    view.setCaliper(true);
    view.hoverAt(...at(view, 0, 0, 0));
    expect(view.hover?.point).toEqual([0, 0, 0]);
    view.setCaliper(false);
    expect(view.hover).toBeNull();
    view.hoverAt(...at(view, 0, 0, 0));
    expect(view.hover).toBeNull();
  });
});

/** A context that only counts. */
function counter(): RenderContext & { strokes: number } {
  const noop = (): void => {};
  return {
    strokes: 0,
    lineWidth: 1,
    strokeStyle: '',
    fillStyle: '',
    font: '',
    textAlign: '',
    textBaseline: '',
    lineJoin: '',
    lineCap: '',
    save: noop,
    restore: noop,
    beginPath: noop,
    moveTo: noop,
    lineTo: noop,
    rect: noop,
    stroke() {
      this.strokes++;
    },
    fill: noop,
    clearRect: noop,
    fillRect: noop,
    setLineDash: noop,
    fillText: noop,
  };
}

const STYLE = resolveStyle();

describe('drawing', () => {
  it('draws the model, and clears for none', () => {
    const { view } = setup();
    const ctx = counter();
    expect(view.render(ctx, STYLE)?.segments).toBe(3);
    expect(ctx.strokes).toBeGreaterThan(0);
    view.setModel(null, true);
    const empty = counter();
    expect(view.render(empty, STYLE)).toBeNull();
    expect(empty.strokes).toBe(0);
  });

  it('decimates a large model while dragging only', () => {
    const big = buildModel(bigData(120_000), { mode: '3d' });
    expect(big.vertexCount).toBeGreaterThan(DECIMATE_ABOVE_VERTICES);
    const { view } = setup();
    view.setModel(big, true);
    const full = view.render(counter(), STYLE)?.segments ?? 0;
    view.pointerDown(10, 10, 1, false);
    view.pointerMove(40, 10);
    const dragged = view.render(counter(), STYLE)?.segments ?? 0;
    expect(dragged).toBeLessThan(full / 4);
    view.pointerUp(40, 10);
    expect(view.render(counter(), STYLE)?.segments).toBe(full);
  });
});

describe('what the HTML shows', () => {
  it('groups the not-drawn list by reason, in order of first appearance', () => {
    const groups = notDrawnGroups([
      { line: 4, reason: 'called-program', detail: 'L100' },
      { line: 5, reason: 'start-unknown', detail: 'X' },
      { line: 6, reason: 'start-unknown', detail: 'Z' },
      { line: 9, reason: 'called-program', detail: 'L200' },
    ]);
    expect(groups.map((g) => [g.reason, g.count, g.rows.map((r) => r.line)])).toEqual([
      ['called-program', 2, [4, 9]],
      ['start-unknown', 2, [5, 6]],
    ]);
  });

  it('has a text for every reason and note id it knows, and shows an unknown one as it is', () => {
    for (const id of [
      'expression',
      'called-program',
      'frame',
      'multi-pass',
      'cycle',
      'cycle-position',
      'arc',
      'polar',
      'machine-dependent',
      'distance-unknown',
      'diameter-unknown',
      'incremental-start',
      'unknown-code',
      'data',
      'data-entry-open',
      'repeat',
      'start-unknown',
      'machine-position',
      'measured-position',
      'motion-unknown',
      'axis-unknown',
      'corner',
      'vector',
    ]) {
      expect(reasonLabel(id), id).not.toBe(id);
      expect(reasonLabel(id), id).not.toContain('backplot.');
    }
    expect(reasonLabel('something-new')).toBe('something-new');
    for (const id of ['offsets-overlaid', 'vector-from-angles', 'units-switched', 'tool-axis-unknown']) {
      expect(noteText(id), id).not.toBe(id);
      expect(noteText(id), id).not.toContain('backplot.');
    }
    expect(noteText('new-note')).toBe('new-note');
  });

  it('says how many moves the view cannot draw, per missing axis', () => {
    const data = makeData([
      { from: [0, null, 0], to: [1, null, 0] },
      { from: [0, null, 0], to: [2, null, 0] },
      { from: [0, 0, 0], to: [3, 0, 0] },
    ]);
    expect(notDrawableTexts(buildModel(data, { mode: '3d' }))).toEqual(['2 moves need Y, which is not known: not shown in 3D.']);
    expect(notDrawableTexts(buildModel(data, { mode: '2d' }))).toEqual([]);
  });

  it('finds tool vectors, rotary moves and contour blocks', () => {
    expect(hasVectors(MILL)).toBe(true);
    expect(hasVectors(LATHE)).toBe(false);
    expect(hasRotaryMoves(MILL)).toBe(false);
    const flagged = makeData([
      { from: [0, 0, 0], to: [1, 0, 0], flags: 2 },
      { from: [1, 0, 0], to: [2, 0, 0], flags: FLAG_CONTOUR },
    ]);
    expect(hasRotaryMoves(flagged)).toBe(true);
    expect(hasContourMoves(flagged)).toBe(true);
    expect(hasContourMoves(MILL)).toBe(false);
  });
});

// 5c-27: a comparison takes the place of the editors, and the editor's reveal did nothing then.
describe('a click while a comparison is open (5c-27)', () => {
  function clicked(compared: string | null, docId: string | null): string[] {
    const calls: string[] = [];
    goToBlock(
      {
        comparedDoc: () => compared,
        goToComparedLine: (line) => calls.push(`comparison ${line}`) > 0,
        reveal: (id, line) => calls.push(`editor ${id} ${line}`),
      },
      docId,
      7,
    );
    return calls;
  }

  it('goes to the block in the comparison of the plotted program, else in the editor', () => {
    expect(clicked('doc1', 'doc1')).toEqual(['comparison 7']);
    expect(clicked(null, 'doc1')).toEqual(['editor doc1 7']);
    expect(clicked('doc2', 'doc1')).toEqual(['editor doc1 7']);
    expect(clicked('doc1', null)).toEqual([]);
  });
});

// 5c-38: Svelte sets a `bind:this` variable to `null`, not back to `undefined`, when its element goes
// away (a switch to a tab that is no NC program). The effects run again then, and one that throws is gone
// for good: the plot did not come back.
describe('the plot that goes away and comes back (5c-38)', () => {
  const watched: unknown[] = [];
  let sizes: (() => void)[] = [];
  class FakeObserver {
    constructor(private readonly tell: () => void) {}
    observe(el: unknown): void {
      if (el == null) throw new TypeError('parameter 1 is not of type Element');
      watched.push(el);
      sizes.push(this.tell);
    }
    disconnect(): void {
      sizes = sizes.filter((tell) => tell !== this.tell);
    }
  }
  afterEach(() => {
    vi.unstubAllGlobals();
    watched.length = 0;
    sizes = [];
  });

  it('follows the size of the box, stops without one, and follows the next box', () => {
    vi.stubGlobal('ResizeObserver', FakeObserver);
    const seen: [number, number][] = [];
    const box = (width: number, height: number): HTMLElement => ({ getBoundingClientRect: () => ({ width, height }) }) as unknown as HTMLElement;
    const stop = followSize(box(300.7, 200.2), (w, h) => seen.push([w, h]));
    sizes.forEach((tell) => tell());
    stop?.();
    expect(followSize(null, (w, h) => seen.push([w, h]))).toBeUndefined();
    expect(followSize(undefined, (w, h) => seen.push([w, h]))).toBeUndefined();
    followSize(box(400, 100), (w, h) => seen.push([w, h]));
    sizes.forEach((tell) => tell());
    expect(seen).toEqual([[300, 200], [400, 100]]);
    expect(watched).toHaveLength(2);
  });

  it('listens to the wheel and draws only while there is a canvas', () => {
    const calls: string[] = [];
    const context = {};
    const canvas = {
      addEventListener: (name: string) => calls.push(`add ${name}`),
      removeEventListener: (name: string) => calls.push(`remove ${name}`),
      getContext: () => context,
    } as unknown as HTMLCanvasElement;
    expect(followWheel(null, () => {})).toBeUndefined();
    expect(contextOf(null)).toBeNull();
    expect(contextOf(undefined)).toBeNull();
    followWheel(canvas, () => {})?.();
    expect(calls).toEqual(['add wheel', 'remove wheel']);
    expect(contextOf(canvas)).toBe(context);
  });
});
