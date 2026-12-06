// The cost of building the render model of a 300,000-segment program (a wall-clock budget), of picking and
// snapping in it, and of the JavaScript side of drawing one frame of it. What the model holds is in `model.test.ts`, what picking finds in `pick.test.ts`.

import { describe, expect, it } from 'vitest';
import { createCamera, fit, rotate } from './camera';
import { buildModel } from './model';
import { pickIndex, pickSegment, snap } from './pick';
import { draw, DEFAULT_STYLE, type RenderContext } from './render';
import { bigData } from './testData';
import { fastest } from '../../../../tests/unit/helpers/budget';

const SEGMENTS = 300_000;

describe('a 300,000-segment program', () => {
  const data = bigData(SEGMENTS);

  it('builds the model in well under a second (budget 2 s)', () => {
    let best = Infinity;
    let model = buildModel(data, { mode: '3d' });
    for (let run = 0; run < 3; run++) {
      const started = performance.now();
      model = buildModel(data, { mode: '3d' });
      best = Math.min(best, performance.now() - started);
    }
    console.log(`backplot: build of ${SEGMENTS} segments (${model.vertexCount} vertices): ${best.toFixed(1)} ms`);
    expect(model.drawCount).toBe(SEGMENTS);
    expect(best).toBeLessThan(2000);
  });

  it('builds the pick index after a camera change, then picks and snaps fast (budgets 500 ms and 50 ms)', () => {
    const model = buildModel(data, { mode: '3d' });
    const camera = fit(rotate(createCamera('3d'), 30, 10), model.bounds!, 1200, 800, 20);
    const started = performance.now();
    pickIndex(model, camera);
    const indexMs = performance.now() - started;

    const queries = 200;
    let hits = 0;
    let t0 = performance.now();
    for (let q = 0; q < queries; q++) {
      if (pickSegment(model, camera, 100 + ((q * 37) % 1000), 100 + ((q * 53) % 600), 6) !== null) hits++;
    }
    const pickMs = (performance.now() - t0) / queries;
    t0 = performance.now();
    for (let q = 0; q < queries; q++) snap(model, camera, 100 + ((q * 37) % 1000), 100 + ((q * 53) % 600), 6);
    const snapMs = (performance.now() - t0) / queries;
    console.log(
      `backplot: pick index ${indexMs.toFixed(1)} ms; pick ${pickMs.toFixed(2)} ms, snap ${snapMs.toFixed(2)} ms per query (${hits}/${queries} hit)`,
    );
    expect(hits).toBeGreaterThan(0);
    expect(indexMs).toBeLessThan(500);
    expect(pickMs).toBeLessThan(50);
    expect(snapMs).toBeLessThan(50);
  });

  it('issues one frame of path calls in a bounded time, and fewer when decimating (budget 2 s)', () => {
    const model = buildModel(data, { mode: '3d' });
    const camera = fit(createCamera('3d'), model.bounds!, 1200, 800, 20);
    let calls = 0;
    const noop = (): void => {
      calls++;
    };
    const ctx: RenderContext = {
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
      stroke: noop,
      fill: noop,
      clearRect: noop,
      fillRect: noop,
      setLineDash: noop,
      fillText: noop,
    };
    const options = { width: 1200, height: 800, showPoints: true, showVectors: true };
    const full = fastest(2, () => draw(ctx, model, camera, DEFAULT_STYLE, options));
    calls = 0;
    draw(ctx, model, camera, DEFAULT_STYLE, options);
    const fullCalls = calls;
    const decimated = fastest(2, () => draw(ctx, model, camera, DEFAULT_STYLE, { ...options, decimate: 8 }));
    console.log(`backplot: draw (JS side, no rasterising) full ${full.toFixed(1)} ms with ${fullCalls} calls, decimate 8 ${decimated.toFixed(1)} ms`);
    expect(full).toBeLessThan(2000);
    expect(decimated).toBeLessThan(full);
  });
});
