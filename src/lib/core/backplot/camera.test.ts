// The orthographic camera: projection round trips, the standard views and their handedness, the locked 2D view,
// fitting, zooming about the cursor, panning and the turntable rotation.

import { describe, expect, it } from 'vitest';
import {
  createCamera,
  fit,
  pan,
  project,
  rotate,
  standardView,
  unproject,
  unprojectOnPlane,
  zoomAt,
  type Camera,
} from './camera';
import { buildModel, type Bounds } from './model';
import { makeData } from './testData';
import type { Vec3 } from './types';

const cam3d = (view: 'top' | 'front' | 'side' | 'iso'): Camera => ({
  ...standardView(createCamera('3d'), view),
  scale: 2,
  panX: 300,
  panY: 200,
});

/** Screen direction (dx, dy) and depth change of a model axis step. */
function axis(camera: Camera, v: Vec3): Vec3 {
  const o = project(camera, 0, 0, 0);
  const p = project(camera, v[0], v[1], v[2]);
  return [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
}

describe('project and unproject', () => {
  it('round trip for any rotation, scale and pan', () => {
    const cameras: Camera[] = [
      createCamera('2d'),
      { mode: '3d', yaw: 0.7, pitch: -0.3, scale: 3.5, panX: -40, panY: 12 },
      { mode: '3d', yaw: -2.9, pitch: 1.2, scale: 0.01, panX: 1e4, panY: -3 },
      cam3d('iso'),
    ];
    for (const camera of cameras) {
      for (const p of [
        [0, 0, 0],
        [12.5, -3, 7],
        [-1000, 250, -0.001],
      ] as Vec3[]) {
        const [sx, sy, depth] = project(camera, ...p);
        const back = unproject(camera, sx, sy, depth);
        for (let i = 0; i < 3; i++) expect(back[i]).toBeCloseTo(p[i], 6);
      }
    }
  });

  it('unprojectOnPlane finds the model point under the cursor on a plane', () => {
    const camera = cam3d('iso');
    const hit = unprojectOnPlane(camera, 123, 77, [0, 0, -5], [0, 0, 1]);
    expect(hit).not.toBeNull();
    expect(hit![2]).toBeCloseTo(-5, 9);
    const [sx, sy] = project(camera, ...hit!);
    expect(sx).toBeCloseTo(123, 9);
    expect(sy).toBeCloseTo(77, 9);
    expect(unprojectOnPlane(cam3d('front'), 1, 1, [0, 0, 0], [0, 0, 1])).toBeNull(); // edge-on
  });
});

describe('standard views (screen y grows downward)', () => {
  it('top: XY seen from +Z, X right, Y up, +Z nearer', () => {
    const c = cam3d('top');
    expect(axis(c, [1, 0, 0])[0]).toBeCloseTo(2, 12);
    expect(axis(c, [0, 1, 0])[1]).toBeCloseTo(-2, 12);
    expect(axis(c, [0, 0, 1])[2]).toBeCloseTo(-1, 12);
  });

  it('front: XZ seen from -Y, X right, Z up, -Y nearer', () => {
    const c = cam3d('front');
    expect(axis(c, [1, 0, 0])).toEqual([expect.closeTo(2, 12), expect.closeTo(0, 12), expect.closeTo(0, 12)]);
    expect(axis(c, [0, 0, 1])[1]).toBeCloseTo(-2, 12);
    expect(axis(c, [0, -1, 0])[2]).toBeCloseTo(-1, 12);
  });

  it('side: YZ seen from +X, Y right, Z up, +X nearer', () => {
    const c = cam3d('side');
    expect(axis(c, [0, 1, 0])[0]).toBeCloseTo(2, 12);
    expect(axis(c, [0, 0, 1])[1]).toBeCloseTo(-2, 12);
    expect(axis(c, [1, 0, 0])[2]).toBeCloseTo(-1, 12);
  });

  it('iso: Z up, X to the lower right, Y to the upper right (right-handed)', () => {
    const c = cam3d('iso');
    const x = axis(c, [1, 0, 0]);
    const y = axis(c, [0, 1, 0]);
    const z = axis(c, [0, 0, 1]);
    expect(z[0]).toBeCloseTo(0, 12);
    expect(z[1]).toBeLessThan(0);
    expect(x[0]).toBeGreaterThan(0);
    expect(x[1]).toBeGreaterThan(0);
    expect(y[0]).toBeGreaterThan(0);
    expect(y[1]).toBeLessThan(0);
    // The eye sits at (+1, -1, +1): that corner is the nearest.
    expect(project(c, 1, -1, 1)[2]).toBeLessThan(project(c, -1, 1, -1)[2]);
  });

  it('2D: locked to the top view; rotate and standard views change nothing', () => {
    const c = { ...createCamera('2d'), scale: 3 };
    expect(rotate(c, 50, 20)).toBe(c);
    expect(standardView(c, 'iso')).toBe(c);
    expect(axis(c, [1, 0, 0])[0]).toBeCloseTo(3, 12);
    expect(axis(c, [0, 1, 0])[1]).toBeCloseTo(-3, 12);
    // The stored yaw/pitch do not matter in 2D.
    expect(project({ ...c, yaw: 1, pitch: 0 }, 4, 5, 6)).toEqual(project(c, 4, 5, 6));
  });
});

describe('fit', () => {
  const bounds: Bounds = { min: [-10, 0, -5], max: [30, 20, 5] };

  function corners(b: Bounds): Vec3[] {
    const out: Vec3[] = [];
    for (let i = 0; i < 8; i++) out.push([i & 1 ? b.max[0] : b.min[0], i & 2 ? b.max[1] : b.min[1], i & 4 ? b.max[2] : b.min[2]]);
    return out;
  }

  for (const view of ['top', 'front', 'side', 'iso'] as const) {
    it(`puts the bounds inside the viewport less the margin (${view}), touching it on the limiting axis`, () => {
      const c = fit(standardView(createCamera('3d'), view), bounds, 800, 500, 20);
      let minX = Infinity;
      let maxX = -Infinity;
      let minY = Infinity;
      let maxY = -Infinity;
      for (const p of corners(bounds)) {
        const [sx, sy] = project(c, ...p);
        minX = Math.min(minX, sx);
        maxX = Math.max(maxX, sx);
        minY = Math.min(minY, sy);
        maxY = Math.max(maxY, sy);
      }
      expect(minX).toBeGreaterThanOrEqual(20 - 1e-9);
      expect(maxX).toBeLessThanOrEqual(780 + 1e-9);
      expect(minY).toBeGreaterThanOrEqual(20 - 1e-9);
      expect(maxY).toBeLessThanOrEqual(480 + 1e-9);
      const touches = Math.abs(minX - 20) < 1e-6 || Math.abs(minY - 20) < 1e-6;
      expect(touches).toBe(true);
      expect((minX + maxX) / 2).toBeCloseTo(400, 6);
      expect((minY + maxY) / 2).toBeCloseTo(250, 6);
    });
  }

  it('in 2D shows a lathe path with Z to the right and X up', () => {
    const data = makeData(
      [
        { from: [0, null, 0], to: [0, null, -50] },
        { from: [0, null, -50], to: [25, null, -50] },
      ],
      { machineType: 'lathe' },
    );
    const model = buildModel(data, { mode: '2d' });
    const c = fit(createCamera('2d'), model.bounds!, 600, 400, 10);
    // Model points are (Z, X, 0).
    const start = project(c, 0, 0, 0); //   X 0,  Z 0
    const left = project(c, -50, 0, 0); //  X 0,  Z -50
    const top = project(c, -50, 25, 0); //  X 25, Z -50
    expect(left[0]).toBeLessThan(start[0]); // smaller Z is further left
    expect(top[1]).toBeLessThan(left[1]); // larger X is higher
    expect(left[0]).toBeCloseTo(10, 6);
    expect(start[0]).toBeCloseTo(590, 6);
  });

  it('keeps the scale for a single point and centres it', () => {
    const c = fit({ ...createCamera('3d'), scale: 7 }, { min: [1, 2, 3], max: [1, 2, 3] }, 100, 80, 5);
    expect(c.scale).toBe(7);
    const [sx, sy] = project(c, 1, 2, 3);
    expect(sx).toBeCloseTo(50, 9);
    expect(sy).toBeCloseTo(40, 9);
  });
});

describe('zoom, pan, rotate', () => {
  it('zoomAt keeps the model point under the cursor where it is', () => {
    for (const before of [cam3d('iso'), { ...createCamera('2d'), scale: 4, panX: 50, panY: 70 }]) {
      const under = unproject(before, 140, 95, 0);
      for (const factor of [1.25, 0.5, 10]) {
        const after = zoomAt(before, 140, 95, factor);
        expect(after.scale).toBeCloseTo(before.scale * factor, 9);
        const [sx, sy] = project(after, ...under);
        expect(sx).toBeCloseTo(140, 9);
        expect(sy).toBeCloseTo(95, 9);
      }
    }
    expect(zoomAt(cam3d('top'), 1, 1, 0)).toEqual(cam3d('top'));
  });

  it('pan moves the picture by the drag', () => {
    const c = cam3d('iso');
    const [x0, y0] = project(c, 3, 4, 5);
    const [x1, y1] = project(pan(c, 12, -7), 3, 4, 5);
    expect(x1 - x0).toBeCloseTo(12, 9);
    expect(y1 - y0).toBeCloseTo(-7, 9);
  });

  it('rotate is a turntable about Z with the pitch clamped, and keeps the pivot on screen', () => {
    const c = cam3d('iso');
    const turned = rotate(c, 100, 0);
    expect(turned.yaw).toBeCloseTo(c.yaw + 1, 12);
    expect(turned.pitch).toBe(c.pitch);
    expect(rotate(c, 0, 10_000).pitch).toBeCloseTo(Math.PI / 2, 12);
    expect(rotate(c, 0, -10_000).pitch).toBeCloseTo(-Math.PI / 2, 12);
    // Z stays vertical on screen at any yaw.
    const z = axis(rotate(c, 37, 0), [0, 0, 1]);
    expect(z[0]).toBeCloseTo(0, 12);
    const pivot: Vec3 = [10, -4, 3];
    const before = project(c, ...pivot);
    const after = project(rotate(c, 55, -20, pivot), ...pivot);
    expect(after[0]).toBeCloseTo(before[0], 9);
    expect(after[1]).toBeCloseTo(before[1], 9);
  });
});
