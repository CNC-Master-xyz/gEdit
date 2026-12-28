// The render model: arcs in every plane and sense, full circles and helices, degenerate arcs, what each view can
// draw, the 2D mapping (Z right, X up), the group layout, the channel filter, the points and the vertex budget.
// The 300,000-segment timing is in `model.slow.test.ts`.

import { describe, expect, it } from 'vitest';
import { buildModel, GROUP_ARC, GROUP_FEED, GROUP_RAPID, planeAxes, type BackplotModel } from './model';
import { makeData, type SegSpec } from './testData';
import { KIND_CCW, KIND_CW, KIND_RAPID, type ArcPlane } from './types';

const R = 10;
const NORMAL = 5;

/** The vertices of drawable d as [x, y, z][]. */
function polyline(model: BackplotModel, d: number): number[][] {
  const out: number[][] = [];
  for (let v = model.drawStart[d]; v < model.drawStart[d + 1]; v++) {
    out.push([model.vertices[3 * v], model.vertices[3 * v + 1], model.vertices[3 * v + 2]]);
  }
  return out;
}

/** A machine point from plane coordinates (a, b) and the normal coordinate. */
function inPlane(plane: ArcPlane, a: number, b: number, n: number): number[] {
  const [ia, ib, inn] = planeAxes(plane);
  const p = [0, 0, 0];
  p[ia] = a;
  p[ib] = b;
  p[inn] = n;
  return p;
}

/** The signed sum of angle steps of a polyline around the plane centre (0, 0). */
function sweptAngle(plane: ArcPlane, points: number[][]): number {
  const [ia, ib] = planeAxes(plane);
  let total = 0;
  for (let i = 1; i < points.length; i++) {
    const a0 = Math.atan2(points[i - 1][ib], points[i - 1][ia]);
    const a1 = Math.atan2(points[i][ib], points[i][ia]);
    let d = a1 - a0;
    if (d > Math.PI) d -= 2 * Math.PI;
    if (d < -Math.PI) d += 2 * Math.PI;
    total += d;
  }
  return total;
}

describe('quarter arcs', () => {
  for (const plane of ['XY', 'ZX', 'YZ'] as ArcPlane[]) {
    for (const ccw of [false, true]) {
      it(`${plane} ${ccw ? 'ccw (G3)' : 'cw (G2)'}: ends exactly at the end point, stays on the radius, turns the right way`, () => {
        const from = inPlane(plane, R, 0, NORMAL);
        const to = inPlane(plane, 0, ccw ? R : -R, NORMAL);
        const data = makeData([
          { from, to, kind: ccw ? KIND_CCW : KIND_CW, arc: { plane, centre: [0, 0] } },
        ]);
        const model = buildModel(data, { mode: '3d' });
        expect(model.drawCount).toBe(1);
        const points = polyline(model, 0);
        expect(points.length).toBeGreaterThan(4);
        expect(points[0]).toEqual(from);
        expect(points[points.length - 1]).toEqual(to); // exactly
        const [ia, ib, inn] = planeAxes(plane);
        for (const p of points) {
          expect(Math.hypot(p[ia], p[ib])).toBeCloseTo(R, 9);
          expect(p[inn]).toBeCloseTo(NORMAL, 12);
        }
        // The middle vertex lies at ±45° in the plane: (+a, +b) for ccw, (+a, -b) for cw.
        const mid = points[Math.floor(points.length / 2)];
        expect(mid[ia]).toBeGreaterThan(0);
        expect(Math.sign(mid[ib])).toBe(ccw ? 1 : -1);
        expect(sweptAngle(plane, points)).toBeCloseTo(ccw ? Math.PI / 2 : -Math.PI / 2, 9);
        // The chord error stays within the default tolerance (0.001 of the radius).
        for (let i = 1; i < points.length; i++) {
          const m = [0, 1, 2].map((c) => (points[i - 1][c] + points[i][c]) / 2);
          expect(R - Math.hypot(m[ia], m[ib])).toBeLessThanOrEqual(0.001 * R + 1e-12);
        }
        expect(model.centres.count).toBe(1);
        expect(Array.from(model.centres.at)).toEqual(inPlane(plane, 0, 0, NORMAL));
      });
    }
  }

  it('G2 in ZX turns from +X towards +Z seen from +Y (from +Z to +X is ccw)', () => {
    // Start on +X (Z = 0, X = 10), cw by a quarter: in (Z, X) coordinates (0, 10) at 90° goes to 0°, i.e. +Z.
    const data = makeData([
      { from: [R, 0, 0], to: [0, 0, R], kind: KIND_CW, arc: { plane: 'ZX', centre: [0, 0] } },
    ]);
    const points = polyline(buildModel(data, { mode: '3d' }), 0);
    const mid = points[Math.floor(points.length / 2)];
    expect(mid[0]).toBeGreaterThan(0); // X
    expect(mid[2]).toBeGreaterThan(0); // Z
  });
});

describe('full circles and helices', () => {
  it('a full circle sweeps one whole turn and closes', () => {
    const data = makeData([
      { from: [R, 0, 0], to: [R, 0, 0], kind: KIND_CCW, arc: { plane: 'XY', centre: [0, 0], full: true } },
    ]);
    const points = polyline(buildModel(data, { mode: '3d' }), 0);
    expect(sweptAngle('XY', points)).toBeCloseTo(2 * Math.PI, 9);
    expect(points[points.length - 1]).toEqual([R, 0, 0]);
    for (const p of points) expect(Math.hypot(p[0], p[1])).toBeCloseTo(R, 9);
  });

  it('start = end without `full` is no turn at all', () => {
    const data = makeData([{ from: [R, 0, 0], to: [R, 0, 0], kind: KIND_CW, arc: { plane: 'XY', centre: [0, 0] } }]);
    const model = buildModel(data, { mode: '3d' });
    expect(model.drawStart[1] - model.drawStart[0]).toBe(2);
  });

  it('a helix with turns: 1 winds a quarter plus one turn and climbs linearly with the angle', () => {
    const data = makeData([
      { from: [R, 0, 0], to: [0, R, 10], kind: KIND_CCW, arc: { plane: 'XY', centre: [0, 0], turns: 1 } },
    ]);
    const points = polyline(buildModel(data, { mode: '3d' }), 0);
    const total = 2.5 * Math.PI;
    expect(sweptAngle('XY', points)).toBeCloseTo(total, 9);
    expect(points[points.length - 1]).toEqual([0, R, 10]);
    for (let i = 1; i < points.length; i++) {
      const swept = sweptAngle('XY', points.slice(0, i + 1));
      expect(points[i][2]).toBeCloseTo((10 * swept) / total, 9);
      expect(Math.hypot(points[i][0], points[i][1])).toBeCloseTo(R, 9);
    }
  });

  it('a full helix in YZ (cw, turns: 1) makes two turns along X', () => {
    const data = makeData([
      { from: [0, R, 0], to: [-4, R, 0], kind: KIND_CW, arc: { plane: 'YZ', centre: [0, 0], full: true, turns: 1 } },
    ]);
    const points = polyline(buildModel(data, { mode: '3d' }), 0);
    expect(sweptAngle('YZ', points)).toBeCloseTo(-4 * Math.PI, 9);
    expect(points[points.length - 1]).toEqual([-4, R, 0]);
  });
});

describe('degenerate arcs', () => {
  it('draws an arc whose end radius disagrees, spiralling from the start radius to the end radius, and counts it', () => {
    const data = makeData([{ from: [R, 0, 0], to: [0, 12, 0], kind: KIND_CCW, arc: { plane: 'XY', centre: [0, 0] } }]);
    const model = buildModel(data, { mode: '3d' });
    expect(model.arcs.radiusMismatch).toBe(1);
    const points = polyline(model, 0);
    expect(points[points.length - 1]).toEqual([0, 12, 0]);
    let last = 0;
    for (const p of points) {
      const r = Math.hypot(p[0], p[1]);
      expect(r).toBeGreaterThanOrEqual(last - 1e-9);
      last = r;
    }
    expect(last).toBeCloseTo(12, 9);
  });

  it('draws an arc segment without an arc entry as its chord, and counts it', () => {
    const data = makeData([{ from: [R, 0, 0], to: [0, R, 0], kind: KIND_CW }]);
    const model = buildModel(data, { mode: '3d' });
    expect(model.arcs.asChord).toBe(1);
    expect(polyline(model, 0)).toEqual([
      [R, 0, 0],
      [0, R, 0],
    ]);
  });
});

describe('what each view draws', () => {
  // A lathe: Y unknown throughout; one move without X (before X is known), one without Z.
  const lathe = makeData(
    [
      { from: [null, null, 5], to: [null, null, 2], kind: KIND_RAPID },
      { from: [20, null, null], to: [20, null, 2], kind: KIND_RAPID },
      { from: [20, null, 2], to: [10, null, 2], kind: KIND_RAPID },
      { from: [10, null, 2], to: [10, null, -30] },
      { from: [10, null, -30], to: [15, null, -35], kind: KIND_CW, arc: { plane: 'ZX', centre: [-30, 15] } },
    ],
    { machineType: 'lathe', points: [{ line: 4, at: [10, null, 2] }, { line: 6, at: [15, null, -35] }] },
  );

  it('2D draws every move with X and Z, ignores Y, and counts the moves without X or Z', () => {
    const model = buildModel(lathe, { mode: '2d' });
    expect(model.drawCount).toBe(3);
    expect(model.notDrawable).toEqual({ total: 2, missingX: 1, missingY: 0, missingZ: 1 });
    expect(model.points.count).toBe(2);
  });

  it('2D maps machine (X, Y, Z) to model (Z, X, 0): Z right, X up', () => {
    const model = buildModel(lathe, { mode: '2d' });
    const feed = polyline(model, model.drawableOf[3]);
    expect(feed).toEqual([
      [2, 10, 0],
      [-30, 10, 0],
    ]);
    expect(Array.from(model.points.at.slice(0, 3))).toEqual([2, 10, 0]);
    expect(model.bounds).toEqual({ min: [-35, 10, 0], max: [2, 20, 0] });
  });

  it('2D draws a ZX arc of a lathe with Y unknown, on its radius', () => {
    const model = buildModel(lathe, { mode: '2d' });
    const points = polyline(model, model.drawableOf[4]);
    expect(points.length).toBeGreaterThan(3);
    expect(points[points.length - 1]).toEqual([-35, 15, 0]);
    for (const [z, x] of points) expect(Math.hypot(z + 30, x - 15)).toBeCloseTo(5, 9);
  });

  it('3D counts every move with an unknown Y as not drawable', () => {
    const model = buildModel(lathe, { mode: '3d' });
    expect(model.drawCount).toBe(0);
    expect(model.notDrawable).toEqual({ total: 5, missingX: 1, missingY: 5, missingZ: 1 });
    expect(model.bounds).toBeNull();
    expect(model.points.count).toBe(0);
  });

  it('2D draws an XY arc with unknown Y as its chord', () => {
    const data = makeData([{ from: [10, null, 0], to: [0, null, 0], kind: KIND_CW, arc: { plane: 'XY', centre: [0, 0] } }]);
    const model = buildModel(data, { mode: '2d' });
    expect(model.arcs.asChord).toBe(1);
    expect(model.drawCount).toBe(1);
  });
});

describe('layout', () => {
  const segs: SegSpec[] = [
    { from: [0, 0, 0], to: [1, 0, 0], kind: KIND_RAPID, channel: 0 },
    { from: [1, 0, 0], to: [1, 1, 0], channel: 0 },
    { from: [1, 1, 0], to: [0, 2, 0], kind: KIND_CCW, arc: { plane: 'XY', centre: [0, 1] }, channel: 1 },
    { from: [0, 2, 0], to: [0, 0, 0], kind: KIND_RAPID, channel: 1 },
    { from: [0, 0, 0], to: [0, 0, -1], channel: 1, flags: 1 },
  ];
  const data = makeData(segs, { channels: ['$1', '$2'] });

  it('groups rapids, then feeds, then arcs, each in program order, with contiguous vertex ranges', () => {
    const model = buildModel(data, { mode: '3d' });
    expect(model.groupStart).toEqual([0, 2, 4, 5]);
    expect(Array.from(model.drawSeg)).toEqual([0, 3, 1, 4, 2]);
    expect(Array.from(model.drawableOf)).toEqual([0, 2, 4, 1, 3]);
    expect(model.drawStart[0]).toBe(0);
    expect(model.drawStart[model.drawCount]).toBe(model.vertexCount);
    for (let d = 0; d < model.drawCount; d++) expect(model.drawStart[d + 1]).toBeGreaterThan(model.drawStart[d] + 1);
    expect(model.vertices.length).toBe(3 * model.vertexCount);
    expect([GROUP_RAPID, GROUP_FEED, GROUP_ARC]).toEqual([0, 1, 2]);
  });

  it('filters by channel and counts what it leaves out', () => {
    const model = buildModel(data, { mode: '3d', channel: 1 });
    expect(Array.from(model.drawSeg)).toEqual([3, 4, 2]);
    expect(model.filtered).toBe(2);
    expect(model.notDrawable.total).toBe(0);
  });

  it('cuts the arcs down evenly when the vertex budget is exceeded, still ending exactly at the end point', () => {
    const many = makeData(
      Array.from({ length: 20 }, () => ({
        from: [R, 0, 0],
        to: [R, 0, 0],
        kind: KIND_CCW,
        arc: { plane: 'XY' as ArcPlane, centre: [0, 0] as [number, number], full: true },
      })),
    );
    const full = buildModel(many, { mode: '3d' });
    const cut = buildModel(many, { mode: '3d', maxVertices: 400 });
    expect(full.arcs.reduced).toBe(false);
    expect(cut.arcs.reduced).toBe(true);
    expect(cut.vertexCount).toBeLessThanOrEqual(400);
    expect(cut.vertexCount).toBeGreaterThan(200);
    expect(polyline(cut, 0).at(-1)).toEqual([R, 0, 0]);
  });
});

describe('programmed points', () => {
  it('keeps the points this view can draw, with their tool vectors in model coordinates', () => {
    const data = makeData([{ from: [0, 0, 0], to: [10, 0, -5] }], {
      machineType: 'lathe',
      points: [
        { line: 1, at: [0, 0, 0], vec: [0, 0, 1], vecSource: 1 },
        { line: 2, at: [10, null, -5], vec: [1, null, 0], vecSource: 3 },
        { line: 3, at: [null, null, 4] },
      ],
    });
    const flat = buildModel(data, { mode: '2d' });
    expect(flat.points.count).toBe(2);
    expect(Array.from(flat.points.at)).toEqual([0, 0, 0, -5, 10, 0]);
    expect(Array.from(flat.points.vec)).toEqual([1, 0, 0, 0, 1, 0]);
    expect(Array.from(flat.points.vecSource)).toEqual([1, 3]);
    expect(Array.from(flat.pointOf)).toEqual([0, 1, -1]);
    const solid = buildModel(data, { mode: '3d' });
    expect(solid.points.count).toBe(1);
    expect(Array.from(solid.points.vec)).toEqual([0, 0, 1]);
  });

  it('follows the channel of the block the point belongs to', () => {
    const data = makeData(
      [
        { from: [0, 0, 0], to: [1, 0, 0], line: 2, channel: 0 },
        { from: [0, 0, 0], to: [2, 0, 0], line: 12, channel: 1 },
      ],
      { channels: ['$1', '$2'], points: [{ line: 2, at: [1, 0, 0] }, { line: 12, at: [2, 0, 0] }, { line: 20, at: [3, 0, 0] }] },
    );
    const model = buildModel(data, { mode: '3d', channel: 1 });
    expect(Array.from(model.points.line)).toEqual([12, 20]);
  });

  it('a block that writes the position the tool stands at makes no segment: its point has the channel of the one before it', () => {
    const data = makeData(
      [
        { from: [0, 0, 0], to: [1, 0, 0], line: 2, channel: 0 },
        { from: [0, 0, 0], to: [2, 0, 0], line: 12, fromLine: 11, channel: 1 },
      ],
      {
        channels: ['$1', '$2'],
        points: [
          { line: 2, at: [1, 0, 0] },
          { line: 3, at: [1, 0, 0] },
          { line: 4, at: [1, 0, 0] },
          { line: 11, at: [0, 0, 0] },
          { line: 12, at: [2, 0, 0] },
          { line: 13, at: [2, 0, 0] },
        ],
      },
    );
    expect(Array.from(buildModel(data, { mode: '3d', channel: 0 }).points.line)).toEqual([2, 3, 4]);
    expect(Array.from(buildModel(data, { mode: '3d', channel: 1 }).points.line)).toEqual([11, 12, 13]);
    expect(buildModel(data, { mode: '3d' }).points.count).toBe(6);
  });
});
