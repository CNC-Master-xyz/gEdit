// The caliper's numbers: components and distance with unknown axes left out, the lathe's diameter difference and
// taper angle, and how lengths are written.

import { describe, expect, it } from 'vitest';
import { formatLength, measure } from './measure';

describe('measure', () => {
  it('on a lathe in 2D: ΔX as radius and as diameter, ΔZ, the distance in the plane, Y left out', () => {
    const m = measure([10, null, 0], [15, 3, -20], { machineType: 'lathe', mode: '2d', units: 'mm' });
    expect(m.dx).toBe(5);
    expect(m.dy).toBeNull();
    expect(m.dz).toBe(-20);
    expect(m.dxDiameter).toBe(10);
    expect(m.distance).toBeCloseTo(Math.sqrt(425), 12);
    expect(m.angleDeg).toBeCloseTo((Math.atan2(5, -20) * 180) / Math.PI, 12);
    expect(m.units).toBe('mm');
  });

  it('on a mill in 3D: all three components, no diameter', () => {
    const m = measure([0, 0, 0], [3, 4, 12], { machineType: 'mill', mode: '3d', units: 'inch' });
    expect(m).toMatchObject({ dx: 3, dy: 4, dz: 12, distance: 13, dxDiameter: null, angleDeg: null, units: 'inch' });
  });

  it('leaves out a component unknown in either point', () => {
    const m = measure([0, null, 0], [3, 7, 4], { machineType: 'mill', mode: '3d', units: null });
    expect(m).toMatchObject({ dx: 3, dy: null, dz: 4, distance: 5 });
    expect(measure([null, null, null], [1, 2, 3], { machineType: 'mill', mode: '3d', units: null }).distance).toBeNull();
  });

  it('gives no angle for coinciding points', () => {
    expect(measure([1, null, 1], [1, null, 1], { machineType: 'lathe', mode: '2d', units: 'mm' })).toMatchObject({ distance: 0, angleDeg: null });
  });
});

describe('formatLength', () => {
  it.each([
    [1.23456, 'mm', '1.235 mm'],
    [2, 'mm', '2 mm'],
    [10.1, 'mm', '10.1 mm'],
    [-0.0001, 'mm', '0 mm'],
    [-0.0004, 'mm', '0 mm'],
    [-12.5, 'mm', '-12.5 mm'],
    [0, 'mm', '0 mm'],
    [1000, 'mm', '1000 mm'],
    [0.12345, 'inch', '0.1235 in'],
    [0.00004, 'inch', '0 in'],
    [-0.00006, 'inch', '-0.0001 in'],
    [3.5, 'inch', '3.5 in'],
    [1.5, null, '1.5'],
    [1.23456, null, '1.235'],
  ] as const)('%s %s → %s', (value, units, text) => {
    expect(formatLength(value, units)).toBe(text);
  });

  it('writes a dash for no value', () => {
    expect(formatLength(null, 'mm')).toBe('–');
    expect(formatLength(Number.NaN, 'mm')).toBe('–');
    expect(formatLength(Number.POSITIVE_INFINITY, null)).toBe('–');
  });
});
