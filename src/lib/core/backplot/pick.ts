// Picking and snapping in screen space: which segment a click hits, and which point the caliper takes.
//
// Both work on a pick index: every model vertex projected to the screen once for the current camera, a screen
// bounding box per drawable and one per chunk of CHUNK drawables. A query skips a whole chunk whose box (grown by
// the tolerance) does not contain the cursor, then every drawable whose box does not, and measures the distance to
// the pieces (chords) of the few that are left. Toolpaths run in program order and stay local, so the chunk boxes
// are tight and a query touches a small part of the model. The index is rebuilt lazily on the first query after
// the camera changed (it is cached per model; `pickIndex` builds or returns it), so a drag that rotates or pans
// costs nothing until the next pick.
//
// Ties: two pieces within TIE_PX of the same screen distance count as equally near; then the one nearer to the
// viewer wins, then the later segment (in 2D every depth is the same, so the later move wins: the one on top).

import { projectionOf, sameCamera, type Camera } from './camera';
import { modelToMachine, type BackplotModel } from './model';
import type { MaybeVec3, Vec3 } from './types';

/** Drawables per chunk box. */
const CHUNK = 32;
/** Distances on screen this close (pixels) are a tie. */
const TIE_PX = 0.5;

export interface PickIndex {
  readonly model: BackplotModel;
  readonly camera: Camera;
  /** `projectionOf(camera)` */
  readonly k: Float64Array;
  /** Screen x, y per vertex. */
  readonly screen: Float64Array;
  /** minX, minY, maxX, maxY per drawable. */
  readonly drawBox: Float64Array;
  /** minX, minY, maxX, maxY per chunk of CHUNK drawables. */
  readonly chunkBox: Float64Array;
  /** Screen x, y per model point. */
  readonly pointScreen: Float64Array;
  /** Screen x, y per arc centre. */
  readonly centreScreen: Float64Array;
}

export interface PickOptions {
  /** Rapids take part (false when the panel hides them). Default true. */
  includeRapids?: boolean;
}

export interface PickHit {
  seg: number;
  drawable: number;
  /** The first vertex of the piece (chord) hit. */
  vertex: number;
  /** Where on the piece, 0 at `vertex`, 1 at the next one. */
  t: number;
  /** Screen distance in pixels. */
  distance: number;
  /** The point on the piece, in model coordinates. */
  model: Vec3;
}

export type SnapKind = 'programmed' | 'end' | 'centre' | 'on-line';

export interface SnapResult {
  /** Machine coordinates (X, Y, Z); in '2d' Y is null. */
  point: MaybeVec3;
  /** The same point in model coordinates (for drawing the caliper). */
  model: Vec3;
  kind: SnapKind;
  /** The segment (null for a programmed point). */
  seg: number | null;
  /** The editor line: the point's block; for an end the block whose coordinates it is; else the segment's fromLine. */
  line: number | null;
}

const cache = new WeakMap<BackplotModel, PickIndex>();

function project2(k: Float64Array, src: Float64Array, count: number): Float64Array {
  const out = new Float64Array(2 * count);
  for (let i = 0, o = 0; i < count; i++, o += 3) {
    const x = src[o];
    const y = src[o + 1];
    const z = src[o + 2];
    out[2 * i] = k[9] + k[0] * x + k[1] * y + k[2] * z;
    out[2 * i + 1] = k[10] + k[3] * x + k[4] * y + k[5] * z;
  }
  return out;
}

/** Projects the model for `camera` and builds the boxes; one pass over the vertices. */
export function buildPickIndex(model: BackplotModel, camera: Camera): PickIndex {
  const k = projectionOf(camera);
  const screen = project2(k, model.vertices, model.vertexCount);
  const drawCount = model.drawCount;
  const drawBox = new Float64Array(4 * drawCount);
  const chunks = Math.ceil(drawCount / CHUNK);
  const chunkBox = new Float64Array(4 * chunks);
  const start = model.drawStart;
  for (let c = 0; c < chunks; c++) {
    let cMinX = Infinity;
    let cMinY = Infinity;
    let cMaxX = -Infinity;
    let cMaxY = -Infinity;
    const dEnd = Math.min(drawCount, (c + 1) * CHUNK);
    for (let d = c * CHUNK; d < dEnd; d++) {
      let minX = Infinity;
      let minY = Infinity;
      let maxX = -Infinity;
      let maxY = -Infinity;
      for (let v = start[d], e = start[d + 1]; v < e; v++) {
        const x = screen[2 * v];
        const y = screen[2 * v + 1];
        if (x < minX) minX = x;
        if (x > maxX) maxX = x;
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
      }
      drawBox[4 * d] = minX;
      drawBox[4 * d + 1] = minY;
      drawBox[4 * d + 2] = maxX;
      drawBox[4 * d + 3] = maxY;
      if (minX < cMinX) cMinX = minX;
      if (minY < cMinY) cMinY = minY;
      if (maxX > cMaxX) cMaxX = maxX;
      if (maxY > cMaxY) cMaxY = maxY;
    }
    chunkBox[4 * c] = cMinX;
    chunkBox[4 * c + 1] = cMinY;
    chunkBox[4 * c + 2] = cMaxX;
    chunkBox[4 * c + 3] = cMaxY;
  }
  return {
    model,
    camera,
    k,
    screen,
    drawBox,
    chunkBox,
    pointScreen: project2(k, model.points.at, model.points.count),
    centreScreen: project2(k, model.centres.at, model.centres.count),
  };
}

/** The pick index of `model` for `camera`, rebuilt only when the camera changed since the last call. */
export function pickIndex(model: BackplotModel, camera: Camera): PickIndex {
  const cached = cache.get(model);
  if (cached && sameCamera(cached.camera, camera)) return cached;
  const index = buildPickIndex(model, camera);
  cache.set(model, index);
  return index;
}

function outside(box: Float64Array, i: number, sx: number, sy: number, tol: number): boolean {
  const o = 4 * i;
  return sx < box[o] - tol || sx > box[o + 2] + tol || sy < box[o + 1] - tol || sy > box[o + 3] + tol;
}

function depthOf(k: Float64Array, src: Float64Array, i: number): number {
  return k[6] * src[3 * i] + k[7] * src[3 * i + 1] + k[8] * src[3 * i + 2];
}

/** Whether (dist, depth, seg) beats the best so far, by the tie rules above; `rank` first among ties when given. */
function beats(dist: number, rank: number, depth: number, seg: number, bDist: number, bRank: number, bDepth: number, bSeg: number): boolean {
  if (dist < bDist - TIE_PX) return true;
  if (dist > bDist + TIE_PX) return false;
  if (rank !== bRank) return rank < bRank;
  const eps = 1e-9 * (1 + Math.abs(depth) + Math.abs(bDepth));
  if (depth < bDepth - eps) return true;
  if (depth > bDepth + eps) return false;
  if (seg !== bSeg) return seg > bSeg;
  return dist < bDist;
}

/** The nearest drawn piece within `tolerancePx` of screen (sx, sy), with the point on it; null when none is. */
export function pickPiece(
  model: BackplotModel,
  camera: Camera,
  sx: number,
  sy: number,
  tolerancePx: number,
  options: PickOptions = {},
): PickHit | null {
  const index = pickIndex(model, camera);
  const { screen, drawBox, chunkBox, k } = index;
  const start = model.drawStart;
  const vertices = model.vertices;
  const tol = Math.max(0, tolerancePx);
  const tol2 = tol * tol;
  const firstD = options.includeRapids === false ? model.groupStart[1] : 0;
  const drawCount = model.drawCount;

  let bestDist = Infinity;
  let bestDepth = Infinity;
  let bestSeg = -1;
  let bestD = -1;
  let bestV = -1;
  let bestT = 0;
  for (let c = Math.floor(firstD / CHUNK), chunks = Math.ceil(drawCount / CHUNK); c < chunks; c++) {
    if (outside(chunkBox, c, sx, sy, tol)) continue;
    const dEnd = Math.min(drawCount, (c + 1) * CHUNK);
    for (let d = Math.max(firstD, c * CHUNK); d < dEnd; d++) {
      if (outside(drawBox, d, sx, sy, tol)) continue;
      for (let v = start[d], e = start[d + 1] - 1; v < e; v++) {
        const ax = screen[2 * v];
        const ay = screen[2 * v + 1];
        const bx = screen[2 * v + 2];
        const by = screen[2 * v + 3];
        const ex = bx - ax;
        const ey = by - ay;
        const len2 = ex * ex + ey * ey;
        let t = len2 > 0 ? ((sx - ax) * ex + (sy - ay) * ey) / len2 : 0;
        if (t < 0) t = 0;
        else if (t > 1) t = 1;
        const px = ax + t * ex - sx;
        const py = ay + t * ey - sy;
        const dist2 = px * px + py * py;
        if (dist2 > tol2) continue;
        const dist = Math.sqrt(dist2);
        if (dist > bestDist + TIE_PX) continue;
        const depth = depthOf(k, vertices, v) * (1 - t) + depthOf(k, vertices, v + 1) * t;
        const seg = model.drawSeg[d];
        if (bestD < 0 || beats(dist, 0, depth, seg, bestDist, 0, bestDepth, bestSeg)) {
          bestDist = dist;
          bestDepth = depth;
          bestSeg = seg;
          bestD = d;
          bestV = v;
          bestT = t;
        }
      }
    }
  }
  if (bestD < 0) return null;
  const a = 3 * bestV;
  const b = a + 3;
  return {
    seg: bestSeg,
    drawable: bestD,
    vertex: bestV,
    t: bestT,
    distance: bestDist,
    model: [
      vertices[a] + (vertices[b] - vertices[a]) * bestT,
      vertices[a + 1] + (vertices[b + 1] - vertices[a + 1]) * bestT,
      vertices[a + 2] + (vertices[b + 2] - vertices[a + 2]) * bestT,
    ],
  };
}

/** The segment whose drawn line is nearest to screen (sx, sy) within `tolerancePx`, or null. */
export function pickSegment(
  model: BackplotModel,
  camera: Camera,
  sx: number,
  sy: number,
  tolerancePx: number,
  options: PickOptions = {},
): number | null {
  return pickPiece(model, camera, sx, sy, tolerancePx, options)?.seg ?? null;
}

const RANK_PROGRAMMED = 0;
const RANK_END = 1;
const RANK_CENTRE = 2;
const KINDS: SnapKind[] = ['programmed', 'end', 'centre'];

/**
 * The caliper's point near screen (sx, sy): the nearest programmed point, segment end or arc centre within
 * `tolerancePx` (at the same distance in that order of preference, then nearer to the viewer, then the later
 * segment); else the point on the nearest drawn line (the true point on that chord); else null.
 */
export function snap(
  model: BackplotModel,
  camera: Camera,
  sx: number,
  sy: number,
  tolerancePx: number,
  options: PickOptions = {},
): SnapResult | null {
  const index = pickIndex(model, camera);
  const { k, screen, drawBox, chunkBox, pointScreen, centreScreen } = index;
  const tol = Math.max(0, tolerancePx);
  const tol2 = tol * tol;
  const data = model.data;

  const best: { dist: number; rank: number; depth: number; seg: number; line: number; src: Float64Array | null; at: number } = {
    dist: Infinity,
    rank: 3,
    depth: Infinity,
    seg: -1,
    line: 0,
    src: null,
    at: -1,
  };
  const consider = (x: number, y: number, rank: number, src: Float64Array, at: number, seg: number, line: number): void => {
    const dx = x - sx;
    const dy = y - sy;
    const dist2 = dx * dx + dy * dy;
    if (dist2 > tol2) return;
    const dist = Math.sqrt(dist2);
    if (dist > best.dist + TIE_PX) return;
    const depth = depthOf(k, src, at);
    if (best.src === null || beats(dist, rank, depth, seg, best.dist, best.rank, best.depth, best.seg)) {
      best.dist = dist;
      best.rank = rank;
      best.depth = depth;
      best.seg = seg;
      best.line = line;
      best.src = src;
      best.at = at;
    }
  };

  const points = model.points;
  for (let p = 0; p < points.count; p++) {
    consider(pointScreen[2 * p], pointScreen[2 * p + 1], RANK_PROGRAMMED, points.at, p, -1, points.line[p]);
  }

  const start = model.drawStart;
  const firstD = options.includeRapids === false ? model.groupStart[1] : 0;
  const drawCount = model.drawCount;
  for (let c = Math.floor(firstD / CHUNK), chunks = Math.ceil(drawCount / CHUNK); c < chunks; c++) {
    if (outside(chunkBox, c, sx, sy, tol)) continue;
    const dEnd = Math.min(drawCount, (c + 1) * CHUNK);
    for (let d = Math.max(firstD, c * CHUNK); d < dEnd; d++) {
      if (outside(drawBox, d, sx, sy, tol)) continue;
      const s = model.drawSeg[d];
      const first = start[d];
      const last = start[d + 1] - 1;
      consider(screen[2 * first], screen[2 * first + 1], RANK_END, model.vertices, first, s, data.seg.fromLine[s]);
      consider(screen[2 * last], screen[2 * last + 1], RANK_END, model.vertices, last, s, data.seg.line[s]);
    }
  }

  const centres = model.centres;
  for (let c = 0; c < centres.count; c++) {
    const s = centres.seg[c];
    consider(centreScreen[2 * c], centreScreen[2 * c + 1], RANK_CENTRE, centres.at, c, s, data.seg.line[s]);
  }

  if (best.src !== null) {
    const at = 3 * best.at;
    const p: Vec3 = [best.src[at], best.src[at + 1], best.src[at + 2]];
    return {
      point: modelToMachine(model.mode, p),
      model: p,
      kind: KINDS[best.rank],
      seg: best.rank === RANK_PROGRAMMED ? null : best.seg,
      line: best.line,
    };
  }

  const hit = pickPiece(model, camera, sx, sy, tolerancePx, options);
  if (!hit) return null;
  return {
    point: modelToMachine(model.mode, hit.model),
    model: hit.model,
    kind: 'on-line',
    seg: hit.seg,
    line: data.seg.fromLine[hit.seg],
  };
}
