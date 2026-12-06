// Picking a segment and snapping the caliper: crossing lines, ties by depth and order, the tolerance, hidden
// rapids, and the snap preferences (programmed point over end over centre over on-line). The timing over 300,000
// segments is in `model.slow.test.ts`.

import { describe, expect, it } from 'vitest';
import { createCamera, project, standardView, type Camera } from './camera';
import { buildModel } from './model';
import { pickIndex, pickPiece, pickSegment, snap } from './pick';
import { makeData } from './testData';
import { KIND_ARC_CCW, KIND_RAPID } from './types';

const top: Camera = { ...standardView(createCamera('3d'), 'top'), scale: 10, panX: 200, panY: 200 };
const iso: Camera = { ...standardView(createCamera('3d'), 'iso'), scale: 10, panX: 200, panY: 200 };

/** Screen position of a model point. */
function at(camera: Camera, x: number, y: number, z: number): [number, number] {
  const [sx, sy] = project(camera, x, y, z);
  return [sx, sy];
}

describe('pickSegment', () => {
  // A horizontal line at z = 0 and a vertical one at z = -1 crossing at (0, 0); seen from the top.
  const data = makeData([
    { from: [-10, 0, 0], to: [10, 0, 0] },
    { from: [0, -10, -1], to: [0, 10, -1] },
  ]);
  const model = buildModel(data, { mode: '3d' });

  it('finds the line under the cursor among crossing lines', () => {
    expect(pickSegment(model, top, ...at(top, 5, 0.2, 0), 4)).toBe(0);
    expect(pickSegment(model, top, ...at(top, 0.2, 5, 0), 4)).toBe(1);
    expect(pickSegment(model, top, ...at(top, -7, -0.1, 0), 4)).toBe(0);
  });

  it('is null beyond the tolerance', () => {
    const [sx, sy] = at(top, 5, 0, 0);
    expect(pickSegment(model, top, sx, sy + 3.9, 4)).toBe(0);
    expect(pickSegment(model, top, sx, sy + 4.1, 4)).toBeNull();
    expect(pickSegment(model, top, 2000, 2000, 10)).toBeNull();
  });

  it('at the crossing takes the line nearer to the viewer, even an earlier one', () => {
    expect(pickSegment(model, top, ...at(top, 0, 0, 0), 4)).toBe(0);
    const bottom: Camera = { ...top, pitch: -Math.PI / 2 };
    expect(pickSegment(model, bottom, ...at(bottom, 0, 0, 0), 4)).toBe(1);
  });

  it('with equal depth takes the later segment (2D: the move drawn on top)', () => {
    const flat = makeData(
      [
        { from: [0, null, -10], to: [0, null, 10] },
        { from: [-10, null, 0], to: [10, null, 0] },
      ],
      { machineType: 'lathe' },
    );
    const m = buildModel(flat, { mode: '2d' });
    const c: Camera = { ...createCamera('2d'), scale: 10, panX: 200, panY: 200 };
    expect(pickSegment(m, c, ...at(c, 0, 0, 0), 4)).toBe(1);
  });

  it('leaves rapids out when asked', () => {
    const d = makeData([
      { from: [0, 0, 0], to: [10, 0, 0], kind: KIND_RAPID },
      { from: [0, 1, 0], to: [10, 1, 0] },
    ]);
    const m = buildModel(d, { mode: '3d' });
    const [sx, sy] = at(top, 5, 0, 0);
    expect(pickSegment(m, top, sx, sy, 15)).toBe(0);
    expect(pickSegment(m, top, sx, sy, 15, { includeRapids: false })).toBe(1);
  });

  it('picks on arcs and returns the point on the chord', () => {
    const d = makeData([{ from: [10, 0, 0], to: [-10, 0, 0], kind: KIND_ARC_CCW, arc: { plane: 'XY', centre: [0, 0] } }]);
    const m = buildModel(d, { mode: '3d' });
    const hit = pickPiece(m, top, ...at(top, 0, 10, 0), 3);
    expect(hit?.seg).toBe(0);
    expect(Math.hypot(hit!.model[0], hit!.model[1])).toBeCloseTo(10, 2);
    expect(pickSegment(m, top, ...at(top, 0, -10, 0), 3)).toBeNull(); // the lower half is not drawn
  });

  it('rebuilds its index only when the camera changes', () => {
    const first = pickIndex(model, top);
    expect(pickIndex(model, { ...top })).toBe(first);
    expect(pickIndex(model, { ...top, panX: 1 })).not.toBe(first);
  });
});

describe('snap', () => {
  // Line 2 runs from (0,0,0) to (10,0,0); line 3 from there to (10,10,5); line 4 an arc around (10,15,5).
  const data = makeData(
    [
      { from: [0, 0, 0], to: [10, 0, 0], line: 2, fromLine: 1 },
      { from: [10, 0, 0], to: [10, 10, 5], line: 3, fromLine: 2 },
      { from: [10, 10, 5], to: [10, 20, 5], line: 4, fromLine: 3, kind: KIND_ARC_CCW, arc: { plane: 'XY', centre: [10, 15] } },
    ],
    { points: [{ line: 2, at: [10, 0, 0] }] },
  );
  const model = buildModel(data, { mode: '3d' });

  it('prefers a programmed point over the segment ends at the same place', () => {
    const s = snap(model, iso, ...at(iso, 10, 0, 0), 6);
    expect(s).toEqual({ point: [10, 0, 0], model: [10, 0, 0], kind: 'programmed', seg: null, line: 2 });
  });

  it('snaps to a segment end (the later segment at a joint) where there is no programmed point', () => {
    const s = snap(model, iso, ...at(iso, 10, 10, 5), 6);
    expect(s?.kind).toBe('end');
    expect(s?.point).toEqual([10, 10, 5]);
    expect(s?.seg).toBe(2); // the arc starts here; it is later than the line that ends here
    expect(s?.line).toBe(3); // the arc's fromLine: the block whose coordinates these are
    const start = snap(model, iso, ...at(iso, 0, 0, 0), 6);
    expect(start).toMatchObject({ kind: 'end', seg: 0, line: 1 });
  });

  it('prefers an end over the line through it, even a little nearer', () => {
    const [sx, sy] = at(iso, 0, 0, 0);
    expect(snap(model, iso, sx + 2, sy, 6)?.kind).toBe('end');
  });

  it('snaps to an arc centre', () => {
    const s = snap(model, iso, ...at(iso, 10, 15, 5), 6);
    expect(s).toMatchObject({ kind: 'centre', point: [10, 15, 5], seg: 2, line: 4 });
  });

  it('else takes the true 3D point on the line under the cursor', () => {
    const [sx, sy] = at(iso, 10, 6, 3);
    const s = snap(model, iso, sx + 0.5, sy - 0.5, 6);
    expect(s?.kind).toBe('on-line');
    expect(s?.seg).toBe(1);
    expect(s?.line).toBe(2);
    const [x, y, z] = s!.point as number[];
    // On the segment (10,0,0)–(10,10,5): x = 10, z = y / 2, near (10, 6, 3).
    expect(x).toBeCloseTo(10, 9);
    expect(z).toBeCloseTo(y / 2, 9);
    expect(y).toBeGreaterThan(5);
    expect(y).toBeLessThan(7);
  });

  it('is null when nothing is within the tolerance', () => {
    expect(snap(model, iso, 5000, 5000, 6)).toBeNull();
  });

  it('in 2D gives machine coordinates with Y null', () => {
    const flat = makeData([{ from: [20, null, 0], to: [20, null, -30] }], { machineType: 'lathe' });
    const m = buildModel(flat, { mode: '2d' });
    const c: Camera = { ...createCamera('2d'), scale: 5, panX: 300, panY: 300 };
    expect(snap(m, c, ...at(c, -30, 20, 0), 6)).toMatchObject({ kind: 'end', point: [20, null, -30], model: [-30, 20, 0] });
    const mid = snap(m, c, ...at(c, -10, 20, 0), 6);
    expect(mid?.kind).toBe('on-line');
    expect(mid?.point[0]).toBeCloseTo(20, 9);
    expect(mid?.point[1]).toBeNull();
    expect(mid?.point[2]).toBeCloseTo(-10, 9);
  });
});
