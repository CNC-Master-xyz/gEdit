// The orthographic camera of the backplot: plain immutable state and pure functions over it. The panel keeps a
// `Camera` in its state, replaces it on every gesture (`pan`, `zoomAt`, `rotate`, `fit`, `standardView`) and hands
// it to the renderer and the picker.
//
// Screen coordinates are CSS pixels of the canvas, x to the right and y DOWN. Model coordinates are right-handed
// (see `model.ts`: in '2d' the model is (Z, X, 0), so the locked top view shows machine Z to the right and X up).
//
// The rotation is a turntable: `yaw` turns the model about its Z axis, `pitch` is the elevation of the eye above
// the model's XY plane (π/2 looks down from +Z, 0 looks horizontally from -Y, -π/2 from below), clamped to
// [-π/2, π/2]. View coordinates: vx to the right, vy up, vz towards the viewer:
//
//   vx = r0 · p,  vy = r1 · p,  vz = r2 · p
//   r0 = ( cos yaw,              -sin yaw,              0         )
//   r1 = ( sin pitch · sin yaw,   sin pitch · cos yaw,  cos pitch )
//   r2 = (-cos pitch · sin yaw,  -cos pitch · cos yaw,  sin pitch )
//
// and the screen is sx = panX + scale · vx, sy = panY - scale · vy; `depth` = -vz (in model units, larger is
// farther from the viewer). In '2d' yaw and pitch are ignored: the view is always the top view.

import type { Bounds } from './model';
import type { Vec3, ViewMode } from './types';

export interface Camera {
  readonly mode: ViewMode;
  /** Radians, about model Z. */
  readonly yaw: number;
  /** Radians, the eye's elevation above the model XY plane, in [-π/2, π/2]. */
  readonly pitch: number;
  /** Screen pixels per model unit. */
  readonly scale: number;
  /** Screen position of the model origin. */
  readonly panX: number;
  readonly panY: number;
}

export type StandardView = 'top' | 'front' | 'side' | 'iso';

const HALF_PI = Math.PI / 2;
const MIN_SCALE = 1e-9;
const MAX_SCALE = 1e12;

/** Yaw and pitch of each standard view: top = XY from +Z (X right, Y up); front = XZ from -Y (X right, Z up);
 * side = YZ from +X (Y right, Z up); iso = from (+1, -1, +1): X to the lower right, Y to the upper right, Z up. */
export const STANDARD_VIEWS: Readonly<Record<StandardView, { yaw: number; pitch: number }>> = {
  top: { yaw: 0, pitch: HALF_PI },
  front: { yaw: 0, pitch: 0 },
  side: { yaw: -HALF_PI, pitch: 0 },
  iso: { yaw: -Math.PI / 4, pitch: Math.atan(1 / Math.SQRT2) },
};

/** A camera at scale 1 with the origin at the top left: the top view in '2d', iso in '3d'. Call `fit` next. */
export function createCamera(mode: ViewMode): Camera {
  const view = mode === '2d' ? STANDARD_VIEWS.top : STANDARD_VIEWS.iso;
  return { mode, yaw: view.yaw, pitch: view.pitch, scale: 1, panX: 0, panY: 0 };
}

/** The rotation rows r0, r1, r2 (9 numbers, row-major) of the camera; the top view in '2d'. */
export function rotationOf(camera: Camera): Float64Array {
  const m = new Float64Array(9);
  if (camera.mode === '2d') {
    m[0] = 1;
    m[4] = 1;
    m[8] = 1;
    return m;
  }
  const cy = Math.cos(camera.yaw);
  const sy = Math.sin(camera.yaw);
  const cp = Math.cos(camera.pitch);
  const sp = Math.sin(camera.pitch);
  m[0] = cy;
  m[1] = -sy;
  m[2] = 0;
  m[3] = sp * sy;
  m[4] = sp * cy;
  m[5] = cp;
  m[6] = -cp * sy;
  m[7] = -cp * cy;
  m[8] = sp;
  return m;
}

/**
 * The camera as 11 coefficients for hot loops:
 *   sx    = k[9]  + k[0]·x + k[1]·y + k[2]·z
 *   sy    = k[10] + k[3]·x + k[4]·y + k[5]·z
 *   depth =         k[6]·x + k[7]·y + k[8]·z   (model units, larger is farther)
 */
export function projectionOf(camera: Camera): Float64Array {
  const r = rotationOf(camera);
  const s = camera.scale;
  const k = new Float64Array(11);
  k[0] = s * r[0];
  k[1] = s * r[1];
  k[2] = s * r[2];
  k[3] = -s * r[3];
  k[4] = -s * r[4];
  k[5] = -s * r[5];
  k[6] = -r[6];
  k[7] = -r[7];
  k[8] = -r[8];
  k[9] = camera.panX;
  k[10] = camera.panY;
  return k;
}

/** Screen x, screen y and depth (larger is farther) of a model point. */
export function project(camera: Camera, x: number, y: number, z: number): Vec3 {
  const k = projectionOf(camera);
  return [k[9] + k[0] * x + k[1] * y + k[2] * z, k[10] + k[3] * x + k[4] * y + k[5] * z, k[6] * x + k[7] * y + k[8] * z];
}

/** The model point at screen (sx, sy) and `depth` (as `project` gives it): the inverse of `project`. */
export function unproject(camera: Camera, sx: number, sy: number, depth: number): Vec3 {
  const r = rotationOf(camera);
  const vx = (sx - camera.panX) / camera.scale;
  const vy = (camera.panY - sy) / camera.scale;
  const vz = -depth;
  return [r[0] * vx + r[3] * vy + r[6] * vz, r[1] * vx + r[4] * vy + r[7] * vz, r[2] * vx + r[5] * vy + r[8] * vz];
}

/**
 * The model point under screen (sx, sy) on the plane through `origin` with normal `normal` (model coordinates);
 * null when the plane is seen edge-on. In '2d' the plane z = 0 is the model itself.
 */
export function unprojectOnPlane(camera: Camera, sx: number, sy: number, origin: Vec3, normal: Vec3): Vec3 | null {
  const r = rotationOf(camera);
  const near = unproject(camera, sx, sy, 0);
  // The view ray runs along -r2 (away from the viewer) as depth grows: p(t) = near - t·r2.
  const dirDotN = -(r[6] * normal[0] + r[7] * normal[1] + r[8] * normal[2]);
  if (Math.abs(dirDotN) < 1e-12) return null;
  const t =
    ((origin[0] - near[0]) * normal[0] + (origin[1] - near[1]) * normal[1] + (origin[2] - near[2]) * normal[2]) / dirDotN;
  return [near[0] - t * r[6], near[1] - t * r[7], near[2] - t * r[8]];
}

function clampScale(scale: number): number {
  return Math.min(MAX_SCALE, Math.max(MIN_SCALE, scale));
}

/**
 * Scale and pan so that `bounds` fills the viewport (width × height pixels) less `margin` pixels on every side,
 * centred; the rotation is kept. A flat or point-sized box keeps the scale along the axis it has no extent in
 * (a single point keeps the scale and is centred).
 */
export function fit(camera: Camera, bounds: Bounds, width: number, height: number, margin = 0): Camera {
  const r = rotationOf(camera);
  let minX = Infinity;
  let maxX = -Infinity;
  let minY = Infinity;
  let maxY = -Infinity;
  for (let corner = 0; corner < 8; corner++) {
    const x = corner & 1 ? bounds.max[0] : bounds.min[0];
    const y = corner & 2 ? bounds.max[1] : bounds.min[1];
    const z = corner & 4 ? bounds.max[2] : bounds.min[2];
    const vx = r[0] * x + r[1] * y + r[2] * z;
    const vy = r[3] * x + r[4] * y + r[5] * z;
    if (vx < minX) minX = vx;
    if (vx > maxX) maxX = vx;
    if (vy < minY) minY = vy;
    if (vy > maxY) maxY = vy;
  }
  const availW = Math.max(1, width - 2 * margin);
  const availH = Math.max(1, height - 2 * margin);
  const ex = maxX - minX;
  const ey = maxY - minY;
  const size = Math.max(Math.abs(minX), Math.abs(maxX), Math.abs(minY), Math.abs(maxY), 1);
  const tiny = 1e-12 * size;
  let scale = camera.scale;
  if (ex > tiny && ey > tiny) scale = Math.min(availW / ex, availH / ey);
  else if (ex > tiny) scale = availW / ex;
  else if (ey > tiny) scale = availH / ey;
  if (!(scale > 0) || !Number.isFinite(scale)) scale = 1;
  scale = clampScale(scale);
  const cx = (minX + maxX) / 2;
  const cy = (minY + maxY) / 2;
  return { ...camera, scale, panX: width / 2 - scale * cx, panY: height / 2 + scale * cy };
}

/** Zooms by `factor` (> 1 in) about screen (sx, sy): the model point under the cursor stays under it. */
export function zoomAt(camera: Camera, sx: number, sy: number, factor: number): Camera {
  if (!(factor > 0) || !Number.isFinite(factor)) return camera;
  const scale = clampScale(camera.scale * factor);
  const vx = (sx - camera.panX) / camera.scale;
  const vy = (camera.panY - sy) / camera.scale;
  return { ...camera, scale, panX: sx - scale * vx, panY: sy + scale * vy };
}

/** Moves the picture by (dx, dy) screen pixels. */
export function pan(camera: Camera, dx: number, dy: number): Camera {
  return { ...camera, panX: camera.panX + dx, panY: camera.panY + dy };
}

function wrapAngle(angle: number): number {
  const turn = 2 * Math.PI;
  let a = angle % turn;
  if (a > Math.PI) a -= turn;
  if (a <= -Math.PI) a += turn;
  return a;
}

/** The camera turned to yaw/pitch, with `pivot` (a model point) kept where it was on screen, if given. */
function turned(camera: Camera, yaw: number, pitch: number, pivot?: Vec3): Camera {
  const next: Camera = { ...camera, yaw: wrapAngle(yaw), pitch: Math.min(HALF_PI, Math.max(-HALF_PI, pitch)) };
  if (!pivot) return next;
  const before = project(camera, pivot[0], pivot[1], pivot[2]);
  const after = project(next, pivot[0], pivot[1], pivot[2]);
  return { ...next, panX: next.panX + before[0] - after[0], panY: next.panY + before[1] - after[1] };
}

/**
 * Turntable rotation by a drag of (dx, dy) pixels: right turns the model's front to the right (yaw grows), down
 * raises the eye (pitch grows, clamped). `pivot` (model point, e.g. the bounds centre) stays fixed on screen.
 * A no-op in '2d'.
 */
export function rotate(camera: Camera, dx: number, dy: number, pivot?: Vec3, radiansPerPixel = 0.01): Camera {
  if (camera.mode === '2d') return camera;
  return turned(camera, camera.yaw + dx * radiansPerPixel, camera.pitch + dy * radiansPerPixel, pivot);
}

/** One of the standard views (scale kept; `pivot` stays fixed on screen if given; call `fit` to frame). No-op in '2d'. */
export function standardView(camera: Camera, view: StandardView, pivot?: Vec3): Camera {
  if (camera.mode === '2d') return camera;
  const v = STANDARD_VIEWS[view];
  return turned(camera, v.yaw, v.pitch, pivot);
}

/** Same view: every field equal. */
export function sameCamera(a: Camera, b: Camera): boolean {
  return (
    a === b ||
    (a.mode === b.mode && a.yaw === b.yaw && a.pitch === b.pitch && a.scale === b.scale && a.panX === b.panX && a.panY === b.panY)
  );
}

/** The centre of a bounds box (a pivot for `rotate`). */
export function boundsCentre(bounds: Bounds): Vec3 {
  return [
    (bounds.min[0] + bounds.max[0]) / 2,
    (bounds.min[1] + bounds.max[1]) / 2,
    (bounds.min[2] + bounds.max[2]) / 2,
  ];
}
