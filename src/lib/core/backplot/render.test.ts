// The renderer against a recording context: one stroke per path style, rapids left out when hidden, nothing of
// the path for an empty model, points and vectors batched, the highlight and caliper, the lathe centre line,
// decimation, culling, and only finite coordinates.

import { describe, expect, it } from 'vitest';
import { createCamera, fit, type Camera } from './camera';
import { buildModel, type BackplotModel } from './model';
import { draw, resolveStyle, DEFAULT_STYLE, type DrawOptions, type RenderContext } from './render';
import { makeData } from './testData';
import { KIND_ARC_CW, KIND_RAPID } from './types';

type Call = { op: string; args: number[]; strokeStyle: unknown; fillStyle: unknown; lineWidth: number; dash: number[] };

/** A RenderContext that records every call with the state it was made in. */
class Recorder implements RenderContext {
  lineWidth = 1;
  strokeStyle: string | object = '#000';
  fillStyle: string | object = '#000';
  font = '';
  textAlign = 'start';
  textBaseline = 'alphabetic';
  lineJoin = 'miter';
  lineCap = 'butt';
  dash: number[] = [];
  calls: Call[] = [];
  texts: string[] = [];
  private record(op: string, args: number[]): void {
    this.calls.push({ op, args, strokeStyle: this.strokeStyle, fillStyle: this.fillStyle, lineWidth: this.lineWidth, dash: this.dash });
  }
  save(): void {
    this.record('save', []);
  }
  restore(): void {
    this.record('restore', []);
  }
  beginPath(): void {
    this.record('beginPath', []);
  }
  moveTo(x: number, y: number): void {
    this.record('moveTo', [x, y]);
  }
  lineTo(x: number, y: number): void {
    this.record('lineTo', [x, y]);
  }
  rect(x: number, y: number, w: number, h: number): void {
    this.record('rect', [x, y, w, h]);
  }
  stroke(): void {
    this.record('stroke', []);
  }
  fill(): void {
    this.record('fill', []);
  }
  clearRect(x: number, y: number, w: number, h: number): void {
    this.record('clearRect', [x, y, w, h]);
  }
  fillRect(x: number, y: number, w: number, h: number): void {
    this.record('fillRect', [x, y, w, h]);
  }
  setLineDash(segments: number[]): void {
    this.dash = [...segments];
  }
  fillText(text: string, x: number, y: number): void {
    this.texts.push(text);
    this.record('fillText', [x, y]);
  }
  count(op: string, style?: unknown): number {
    return this.calls.filter((c) => c.op === op && (style === undefined || c.strokeStyle === style || c.fillStyle === style)).length;
  }
  strokesIn(colour: string): Call[] {
    return this.calls.filter((c) => c.op === 'stroke' && c.strokeStyle === colour);
  }
}

// Compile-time check: a real canvas context is a RenderContext.
export const acceptsCanvas = (ctx: CanvasRenderingContext2D): RenderContext => ctx;

const style = resolveStyle({ rapid: 'rapid', feed: 'feed', arc: 'arc', point: 'point', caliper: 'caliper', centreLine: 'centre' });
const VIEW: DrawOptions = { width: 400, height: 300 };

const mill = makeData(
  [
    { from: [0, 0, 10], to: [0, 0, 1], kind: KIND_RAPID },
    { from: [0, 0, 1], to: [0, 0, -1] },
    { from: [0, 0, -1], to: [20, 0, -1] },
    { from: [20, 0, -1], to: [20, 20, -1], kind: KIND_ARC_CW, arc: { plane: 'XY', centre: [20, 10] } },
    { from: [20, 20, -1], to: [20, 20, 10], kind: KIND_RAPID },
  ],
  {
    points: [
      { line: 3, at: [0, 0, -1], vec: [0, 0, 1], vecSource: 1 },
      { line: 4, at: [20, 0, -1], vec: [0, 0.6, 0.8], vecSource: 3 },
      { line: 5, at: [20, 20, -1], vec: [0, 0, 1], vecSource: 2 },
    ],
  },
);

function setup(data = mill, mode: '2d' | '3d' = '3d'): { model: BackplotModel; camera: Camera } {
  const model = buildModel(data, { mode });
  return { model, camera: fit(createCamera(mode), model.bounds!, VIEW.width, VIEW.height, 10) };
}

function allFinite(rec: Recorder): boolean {
  return rec.calls.every((c) => c.args.every(Number.isFinite));
}

describe('draw', () => {
  it('strokes each path style once: rapids dashed and thin, feeds and arcs solid', () => {
    const { model, camera } = setup();
    const rec = new Recorder();
    const stats = draw(rec, model, camera, style, { ...VIEW, triad: false });
    expect(stats.pathStrokes).toBe(3);
    expect(stats.segments).toBe(5);
    const [rapid] = rec.strokesIn('rapid');
    const [feed] = rec.strokesIn('feed');
    const [arc] = rec.strokesIn('arc');
    expect(rec.strokesIn('rapid')).toHaveLength(1);
    expect(rec.strokesIn('feed')).toHaveLength(1);
    expect(rec.strokesIn('arc')).toHaveLength(1);
    expect(rapid.dash).toEqual(DEFAULT_STYLE.rapidDash);
    expect(rapid.lineWidth).toBeLessThan(feed.lineWidth);
    expect(feed.dash).toEqual([]);
    expect(arc.dash).toEqual([]);
    expect(rec.count('beginPath')).toBe(3);
    // Two rapids and two feeds start a polyline each; the arc one, with many vertices.
    expect(rec.count('moveTo')).toBe(5);
    expect(rec.count('lineTo')).toBeGreaterThan(10);
    expect(allFinite(rec)).toBe(true);
    expect(rec.calls[0].op).toBe('save');
    expect(rec.calls.at(-1)?.op).toBe('restore');
  });

  it('leaves the rapids out when they are hidden', () => {
    const { model, camera } = setup();
    const rec = new Recorder();
    const stats = draw(rec, model, camera, style, { ...VIEW, triad: false, showRapids: false });
    expect(stats.pathStrokes).toBe(2);
    expect(rec.strokesIn('rapid')).toHaveLength(0);
    expect(rec.count('moveTo')).toBe(3);
  });

  it('draws nothing of the path for an empty model, only the background and the triad', () => {
    const model = buildModel(makeData([]), { mode: '3d' });
    const rec = new Recorder();
    const stats = draw(rec, model, createCamera('3d'), style, { ...VIEW, triad: false, showPoints: true, showVectors: true });
    expect(stats).toEqual({ segments: 0, pathStrokes: 0 });
    expect(rec.calls.map((c) => c.op)).toEqual(['save', 'clearRect', 'restore']);
    const withTriad = new Recorder();
    draw(withTriad, model, createCamera('3d'), style, VIEW);
    expect(withTriad.count('stroke')).toBe(3);
    expect(withTriad.texts.sort()).toEqual(['X', 'Y', 'Z']);
  });

  it('fills the background when the style has one', () => {
    const { model, camera } = setup();
    const rec = new Recorder();
    draw(rec, model, camera, { ...style, background: 'bg' }, { ...VIEW, triad: false });
    expect(rec.calls[1]).toMatchObject({ op: 'fillRect', args: [0, 0, 400, 300], fillStyle: 'bg' });
  });

  it('draws the programmed points as squares in one fill', () => {
    const { model, camera } = setup();
    const rec = new Recorder();
    draw(rec, model, camera, style, { ...VIEW, triad: false, showPoints: true });
    expect(rec.count('rect')).toBe(3);
    expect(rec.calls.filter((c) => c.op === 'fill' && c.fillStyle === 'point')).toHaveLength(1);
    const square = rec.calls.find((c) => c.op === 'rect')!;
    expect(square.args[2]).toBe(style.pointSize);
  });

  it('draws the tool vectors at a fixed screen length, one stroke per source, the computed ones dashed', () => {
    const { model } = setup();
    const camera: Camera = { ...createCamera('3d'), yaw: 0, pitch: 0, scale: 5, panX: 100, panY: 150 }; // front view
    const rec = new Recorder();
    draw(rec, model, camera, style, { ...VIEW, triad: false, showVectors: true });
    const strokes = [style.vectorToolAxis, style.vectorWritten, style.vectorComputed].map((c) => rec.strokesIn(c));
    expect(strokes.map((s) => s.length)).toEqual([1, 1, 1]);
    expect(strokes[2][0].dash.length).toBeGreaterThan(0);
    expect(strokes[0][0].dash).toEqual([]);
    // Seen from the front, the vector (0, 0, 1) is upright and full length; (0, 0.6, 0.8) is foreshortened to 0.8.
    const lines = rec.calls.filter((c) => c.op === 'lineTo' && c.strokeStyle === style.vectorToolAxis);
    const moves = rec.calls.filter((c) => c.op === 'moveTo' && c.strokeStyle === style.vectorToolAxis);
    expect(moves[0].args[1] - lines[0].args[1]).toBeCloseTo(style.vectorLength, 9);
    const computedLine = rec.calls.find((c) => c.op === 'lineTo' && c.strokeStyle === style.vectorComputed)!;
    const computedMove = rec.calls.find((c) => c.op === 'moveTo' && c.strokeStyle === style.vectorComputed)!;
    expect(computedMove.args[1] - computedLine.args[1]).toBeCloseTo(0.8 * style.vectorLength, 9);
  });

  it('draws the highlight thicker: the starting and the making segments apart, then the point', () => {
    const { model, camera } = setup();
    const rec = new Recorder();
    draw(rec, model, camera, style, { ...VIEW, triad: false, highlight: { points: [1], starting: [3], making: [2, 99] } });
    const start = rec.strokesIn(style.highlightStart);
    const make = rec.strokesIn(style.highlightMake);
    expect(start).toHaveLength(1);
    expect(make).toHaveLength(1);
    expect(start[0].lineWidth).toBeGreaterThan(style.pathWidth);
    expect(rec.calls.filter((c) => c.op === 'fill' && c.fillStyle === style.highlightPoint)).toHaveLength(1);
  });

  it('draws the caliper markers and the line between, without text', () => {
    const { model, camera } = setup();
    const rec = new Recorder();
    draw(rec, model, camera, style, { ...VIEW, triad: false, caliper: { a: [0, 0, 0], b: [20, 20, -1] } });
    expect(rec.strokesIn('caliper')).toHaveLength(1);
    expect(rec.calls.filter((c) => c.op === 'rect' && c.strokeStyle === 'caliper')).toHaveLength(2);
    expect(rec.texts).toEqual([]);
    const one = new Recorder();
    draw(one, model, camera, style, { ...VIEW, triad: false, caliper: { a: [0, 0, 0], b: null } });
    expect(one.calls.filter((c) => c.op === 'rect' && c.strokeStyle === 'caliper')).toHaveLength(1);
  });

  it('for a lathe in 2D draws the centre line dash-dot across the view, and a Z/X triad', () => {
    const lathe = makeData(
      [
        { from: [20, null, 5], to: [10, null, 0], kind: KIND_RAPID },
        { from: [10, null, 0], to: [10, null, -30] },
        { from: [10, null, -30], to: [0, null, -30] },
      ],
      { machineType: 'lathe' },
    );
    const { model, camera } = setup(lathe, '2d');
    const rec = new Recorder();
    draw(rec, model, camera, style, VIEW);
    const centre = rec.strokesIn('centre');
    expect(centre).toHaveLength(1);
    expect(centre[0].dash).toHaveLength(4);
    const move = rec.calls.find((c) => c.op === 'moveTo' && c.strokeStyle === 'centre')!;
    expect(move.args[0]).toBe(0);
    expect(move.args[1]).toBeCloseTo(camera.panY, 9);
    expect(rec.texts).toEqual(['Z', 'X']);
    // A mill gets no centre line.
    const millRec = new Recorder();
    const m = setup();
    draw(millRec, m.model, m.camera, style, VIEW);
    expect(millRec.strokesIn('centre')).toHaveLength(0);
  });

  it('draws every n-th segment only when decimating', () => {
    const many = makeData(Array.from({ length: 100 }, (_, i) => ({ from: [i, 0, 0], to: [i + 1, 0, 0] })));
    const { model, camera } = setup(many);
    const rec = new Recorder();
    const stats = draw(rec, model, camera, style, { ...VIEW, triad: false, decimate: 4 });
    expect(stats.segments).toBe(25);
    expect(rec.count('moveTo')).toBe(25);
  });

  it('skips pieces entirely outside the view', () => {
    const { model, camera } = setup();
    const rec = new Recorder();
    const away: Camera = { ...camera, panX: camera.panX + 10_000 };
    const stats = draw(rec, model, away, style, { ...VIEW, triad: false });
    expect(stats.segments).toBe(0);
    expect(rec.count('lineTo')).toBe(0);
    expect(rec.count('stroke')).toBe(3); // the paths are still opened and closed, empty
  });
});

describe('resolveStyle', () => {
  it('keeps the defaults for unset values', () => {
    const s = resolveStyle({ feed: '', rapid: 'red', pathWidth: Number.NaN, background: null });
    expect(s.feed).toBe(DEFAULT_STYLE.feed);
    expect(s.rapid).toBe('red');
    expect(s.pathWidth).toBe(DEFAULT_STYLE.pathWidth);
    expect(s.background).toBeNull();
    expect(resolveStyle({ background: '#fff' }).background).toBe('#fff');
  });
});
