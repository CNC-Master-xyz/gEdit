// The caliper's numbers: the distance between two snapped points and its components, and how a length is written.
//
// Points are machine coordinates (X, Y, Z) with null for an unknown component (see `SnapResult.point`). A
// component that is null in either point is null in the result and left out of the distance: in the 2D turning
// view Y is not part of the picture, so it is null whatever the points say. On a lathe X is drawn as a radius, so
// the result also gives the X difference as a diameter (2·ΔX), which is what a turning program writes.

import type { MachineType, MaybeVec3, Units, ViewMode } from './types';

export interface MeasureOptions {
  machineType: MachineType;
  mode: ViewMode;
  units: Units;
}

export interface Measurement {
  /** Straight distance over the known components; null when no component is known in both points. */
  distance: number | null;
  /** b - a per axis; null when unknown in either point. */
  dx: number | null;
  dy: number | null;
  dz: number | null;
  /** Lathe only: 2·dx, the X difference as a diameter; null on a mill or when dx is null. */
  dxDiameter: number | null;
  /** 2D only: the angle of the line from a to b against the +Z axis towards +X, in degrees (-180, 180]; null
   * when dx or dz is null or the points coincide in the plane. */
  angleDeg: number | null;
  units: Units;
}

function diff(a: number | null, b: number | null): number | null {
  return a === null || b === null ? null : b - a;
}

/** The caliper reading from `a` to `b`. */
export function measure(a: MaybeVec3, b: MaybeVec3, options: MeasureOptions): Measurement {
  const dx = diff(a[0], b[0]);
  const dy = options.mode === '2d' ? null : diff(a[1], b[1]);
  const dz = diff(a[2], b[2]);
  let sum = 0;
  let known = 0;
  for (const d of [dx, dy, dz]) {
    if (d === null) continue;
    sum += d * d;
    known++;
  }
  const angle =
    options.mode === '2d' && dx !== null && dz !== null && (dx !== 0 || dz !== 0) ? (Math.atan2(dx, dz) * 180) / Math.PI : null;
  return {
    distance: known ? Math.sqrt(sum) : null,
    dx,
    dy,
    dz,
    dxDiameter: options.machineType === 'lathe' && dx !== null ? 2 * dx : null,
    angleDeg: angle,
    units: options.units,
  };
}

/**
 * A length for display: mm with up to 3 decimals, inch with up to 4, trailing zeros and a bare point trimmed, never
 * "-0"; a unit suffix (" mm", " in") unless `units` is null (then up to 3 decimals). Null or not finite: "–".
 */
export function formatLength(value: number | null, units: Units): string {
  if (value === null || !Number.isFinite(value)) return '–';
  const decimals = units === 'inch' ? 4 : 3;
  let text = value.toFixed(decimals);
  if (text.includes('.')) text = text.replace(/0+$/, '').replace(/\.$/, '');
  if (text === '-0') text = '0';
  return units === null ? text : `${text} ${units === 'inch' ? 'in' : 'mm'}`;
}
