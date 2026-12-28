// The render model: what one view of the backplot draws, as flat typed arrays, built once per data set, view mode
// and channel filter (not per frame and not per camera).
//
// Model coordinates. In '3d' they are the machine coordinates (X, Y, Z). In '2d' (turning) a machine point
// (X, Y, Z) becomes the model point (Z, X, 0): the camera's top view then shows Z to the right and X up, and the
// 2D view is the 3D pipeline with the rotation locked. `machineToModel` / `modelToMachine` are the one place this
// mapping lives; everything that hands a point back to the panel (snap, measure) goes through them.
//
// Layout. Every drawable segment is a polyline of its own: a straight move has two vertices, an arc its
// tessellation (start and end included, so a segment's end vertex repeats as the next one's start). The polylines
// are ordered by group (rapids, then feeds, then arcs; each in program order), so each group is one contiguous
// range of drawables and of vertices: the renderer strokes a group with one style in one path and can leave the
// rapids out. Drawable d owns the vertices [drawStart[d], drawStart[d + 1]) of `vertices` (x, y, z each).
// A cycle move or a move made with turned rotary axes goes into the group of its kind.
//
// Drawable or not. '2d' needs X and Z at both ends and ignores Y; '3d' needs all three. A segment that misses one
// is counted in `notDrawable` (per missing axis, and in total) and left out; segments of another channel than the
// filter are counted in `filtered`.
//
// Arcs. The arc's plane gives its axes (a, b, normal n): XY → (X, Y, Z), ZX → (Z, X, Y), YZ → (Y, Z, X); each is a
// right-handed triple, so counter-clockwise seen from +n is the angle turning from +a towards +b, and the normal
// moves linearly with the angle (a helix). The sweep is the angle from start to end in the arc's sense, a whole
// turn when `full` and start equals end, plus `turns` whole turns. The chord count follows a chord tolerance
// relative to the radius (the sagitta over the radius), capped per arc and, for very large programs, cut down
// evenly so the whole model stays under `maxVertices`. An arc whose start and end radius disagree is still drawn,
// spiralling from the start radius to the end radius, and counted in `arcs.radiusMismatch`. An arc segment without
// an arc entry, or one whose in-plane axes are unknown (an XY arc in 2D with no Y), is drawn as its chord and
// counted in `arcs.asChord`. The last vertex of an arc is exactly `to`.

import {
  KIND_CCW,
  KIND_CW,
  KIND_RAPID,
  type BackplotData,
  type MachineType,
  type MaybeVec3,
  type Vec3,
  type ViewMode,
} from './types';

export const GROUP_RAPID = 0;
export const GROUP_FEED = 1;
export const GROUP_ARC = 2;
export const GROUP_COUNT = 3;

export interface ModelOptions {
  mode: ViewMode;
  /** Only segments of this channel (an index into `channels`); null: all. */
  channel?: number | null;
  /** The largest sagitta of a chord as a fraction of the arc radius. Default 0.001. */
  chordTolerance?: number;
  /** The most chords one arc gets, all turns together. Default 1024. */
  maxArcSteps?: number;
  /** The most vertices the model holds; past it, arcs get proportionally fewer chords. Default 3,000,000. */
  maxVertices?: number;
}

export interface Bounds {
  min: Vec3;
  max: Vec3;
}

export interface ModelPoints {
  count: number;
  /** Model coordinates, 3 per point. */
  at: Float64Array;
  /** The tool vector in model coordinates, 3 per point; NaN when there is none (or it is not known in this view). */
  vec: Float64Array;
  /** `pt.vecSource` per point. */
  vecSource: Uint8Array;
  /** The index in `data.pt` per point. */
  index: Int32Array;
  /** The editor line per point. */
  line: Int32Array;
}

export interface ModelCentres {
  count: number;
  /** Model coordinates, 3 per centre (the normal axis at the arc's start). */
  at: Float64Array;
  /** The arc's segment per centre. */
  seg: Int32Array;
}

export interface BackplotModel {
  readonly data: BackplotData;
  readonly mode: ViewMode;
  readonly machineType: MachineType;
  readonly channel: number | null;
  /** Model coordinates, 3 per vertex; only the first `3 * vertexCount` are used. */
  readonly vertices: Float64Array;
  readonly vertexCount: number;
  /** Number of drawable segments (polylines). */
  readonly drawCount: number;
  /** drawCount + 1 entries: drawable d owns vertices [drawStart[d], drawStart[d + 1]). */
  readonly drawStart: Uint32Array;
  /** The segment index per drawable. */
  readonly drawSeg: Int32Array;
  /** The drawable per segment, -1 when it is not drawn. */
  readonly drawableOf: Int32Array;
  /** Drawable index where each group starts (GROUP_RAPID, GROUP_FEED, GROUP_ARC); the fourth entry is drawCount. */
  readonly groupStart: readonly [number, number, number, number];
  /** What is drawn (path and points), in model coordinates; null when nothing is. */
  readonly bounds: Bounds | null;
  readonly points: ModelPoints;
  /** The model point per `data.pt` index, -1 when it is not drawn. */
  readonly pointOf: Int32Array;
  readonly centres: ModelCentres;
  /** Segments of the filtered channel that this view cannot draw; one segment may miss several axes. */
  readonly notDrawable: { total: number; missingX: number; missingY: number; missingZ: number };
  /** Segments left out by the channel filter. */
  readonly filtered: number;
  readonly arcs: { asChord: number; radiusMismatch: number; reduced: boolean };
}

/** A machine point (X, Y, Z) in model coordinates for the view: '2d' → (Z, X, 0). */
export function machineToModel(mode: ViewMode, x: number, y: number, z: number): Vec3 {
  return mode === '2d' ? [z, x, 0] : [x, y, z];
}

/** A model point back in machine coordinates; in '2d' Y is not part of the view and comes back null. */
export function modelToMachine(mode: ViewMode, p: readonly number[]): MaybeVec3 {
  return mode === '2d' ? [p[1], null, p[0]] : [p[0], p[1], p[2]];
}

/** The axes (a, b, normal) of an arc plane as machine axis indices (0 X, 1 Y, 2 Z). */
export function planeAxes(plane: string): [number, number, number] {
  return plane === 'XY' ? [0, 1, 2] : plane === 'ZX' ? [2, 0, 1] : [1, 2, 0];
}

const TWO_PI = 2 * Math.PI;

/** Scratch for one arc: a, b, n axis; ca, cb; start angle; sweep; r0; r1. */
const ARC = new Float64Array(9);

/**
 * Fills `ARC` for arc entry `arcIndex` of segment `s`; false when an in-plane coordinate is unknown. The sweep is
 * signed: positive counter-clockwise.
 */
function arcGeometry(data: BackplotData, s: number, arcIndex: number): boolean {
  const arc = data.arcs[arcIndex];
  const [ia, ib, inn] = planeAxes(arc.plane);
  const from = data.seg.from;
  const to = data.seg.to;
  const sa = from[3 * s + ia];
  const sb = from[3 * s + ib];
  const ea = to[3 * s + ia];
  const eb = to[3 * s + ib];
  if (sa === null || sb === null || ea === null || eb === null) return false;
  const ca = arc.centre[0];
  const cb = arc.centre[1];
  const t0 = Math.atan2(sb - cb, sa - ca);
  const t1 = Math.atan2(eb - cb, ea - ca);
  const ccw = data.seg.kind[s] === KIND_CCW;
  let sweep = ccw ? t1 - t0 : t0 - t1;
  sweep = ((sweep % TWO_PI) + TWO_PI) % TWO_PI;
  // Start = end in the plane: a whole turn when the data says so, else nothing (rounding must not make it a turn).
  if (sweep < 1e-9 || TWO_PI - sweep < 1e-9) sweep = arc.full ? TWO_PI : 0;
  sweep += arc.turns * TWO_PI;
  ARC[0] = ia;
  ARC[1] = ib;
  ARC[2] = inn;
  ARC[3] = ca;
  ARC[4] = cb;
  ARC[5] = t0;
  ARC[6] = ccw ? sweep : -sweep;
  ARC[7] = Math.hypot(sa - ca, sb - cb);
  ARC[8] = Math.hypot(ea - ca, eb - cb);
  return true;
}

/**
 * Builds the render model of `data` for one view mode and channel filter. Linear in the number of segments and
 * vertices; no object per segment.
 */
export function buildModel(data: BackplotData, options: ModelOptions): BackplotModel {
  const mode = options.mode;
  const channel = options.channel ?? null;
  const tol = Math.min(0.5, Math.max(1e-7, options.chordTolerance ?? 0.001));
  const maxArcSteps = Math.max(1, Math.floor(options.maxArcSteps ?? 1024));
  const maxVertices = Math.max(16, Math.floor(options.maxVertices ?? 3_000_000));
  const stepAngle = 2 * Math.acos(1 - tol);
  const is2d = mode === '2d';

  const seg = data.seg;
  const n = seg.line.length;
  const from = seg.from;
  const to = seg.to;
  const kind = seg.kind;

  const arcOf = new Int32Array(n).fill(-1);
  for (let i = 0; i < data.arcs.length; i++) arcOf[data.arcs[i].seg] = i;

  // Pass 1: drawable or not, group, vertex count.
  const vcount = new Uint32Array(n); // 0: not drawn
  const group = new Uint8Array(n);
  const tessellated = new Uint8Array(n);
  const drawPerGroup = [0, 0, 0];
  let missingX = 0;
  let missingY = 0;
  let missingZ = 0;
  let notDrawableTotal = 0;
  let filtered = 0;
  let asChord = 0;
  let radiusMismatch = 0;
  let arcVertices = 0;
  let lineVertices = 0;

  for (let i = 0; i < n; i++) {
    if (channel !== null && seg.channel[i] !== channel) {
      filtered++;
      continue;
    }
    const o = 3 * i;
    const noX = from[o] === null || to[o] === null;
    const noY = !is2d && (from[o + 1] === null || to[o + 1] === null);
    const noZ = from[o + 2] === null || to[o + 2] === null;
    if (noX || noY || noZ) {
      notDrawableTotal++;
      if (noX) missingX++;
      if (noY) missingY++;
      if (noZ) missingZ++;
      continue;
    }
    const k = kind[i];
    if (k === KIND_CW || k === KIND_CCW) {
      group[i] = GROUP_ARC;
      const a = arcOf[i];
      if (a >= 0 && arcGeometry(data, i, a)) {
        const r0 = ARC[7];
        const r1 = ARC[8];
        if (Math.abs(r1 - r0) > 1e-6 + 1e-4 * Math.max(r0, r1)) radiusMismatch++;
        const steps = Math.min(maxArcSteps, Math.max(1, Math.ceil(Math.abs(ARC[6]) / stepAngle)));
        vcount[i] = steps + 1;
        tessellated[i] = 1;
        arcVertices += steps + 1;
      } else {
        asChord++;
        vcount[i] = 2;
        lineVertices += 2;
      }
    } else {
      group[i] = k === KIND_RAPID ? GROUP_RAPID : GROUP_FEED;
      vcount[i] = 2;
      lineVertices += 2;
    }
    drawPerGroup[group[i]]++;
  }

  // Too many vertices: give every tessellated arc proportionally fewer chords.
  let reduced = false;
  if (lineVertices + arcVertices > maxVertices && arcVertices > 0) {
    reduced = true;
    const factor = Math.max(0, maxVertices - lineVertices) / arcVertices;
    for (let i = 0; i < n; i++) {
      if (!tessellated[i]) continue;
      vcount[i] = Math.max(1, Math.floor((vcount[i] - 1) * factor)) + 1;
    }
  }

  // Offsets: drawables and vertices per group.
  const drawCount = drawPerGroup[0] + drawPerGroup[1] + drawPerGroup[2];
  const groupStart: [number, number, number, number] = [
    0,
    drawPerGroup[0],
    drawPerGroup[0] + drawPerGroup[1],
    drawCount,
  ];
  const vertsPerGroup = [0, 0, 0];
  for (let i = 0; i < n; i++) if (vcount[i]) vertsPerGroup[group[i]] += vcount[i];
  const vertexCount = vertsPerGroup[0] + vertsPerGroup[1] + vertsPerGroup[2];
  const vertexCursor = [0, vertsPerGroup[0], vertsPerGroup[0] + vertsPerGroup[1]];
  const drawCursor = [groupStart[0], groupStart[1], groupStart[2]];

  const vertices = new Float64Array(3 * vertexCount);
  const drawStart = new Uint32Array(drawCount + 1);
  const drawSeg = new Int32Array(drawCount);
  const drawableOf = new Int32Array(n).fill(-1);
  drawStart[drawCount] = vertexCount;

  let minX = Infinity;
  let minY = Infinity;
  let minZ = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  let maxZ = -Infinity;
  let w = 0; // write position in `vertices`
  const put = (mx: number, my: number, mz: number): void => {
    let x = mx;
    let y = my;
    let z = mz;
    if (is2d) {
      x = mz;
      y = mx;
      z = 0;
    }
    vertices[w] = x;
    vertices[w + 1] = y;
    vertices[w + 2] = z;
    w += 3;
    if (x < minX) minX = x;
    if (x > maxX) maxX = x;
    if (y < minY) minY = y;
    if (y > maxY) maxY = y;
    if (z < minZ) minZ = z;
    if (z > maxZ) maxZ = z;
  };

  // Pass 2: the vertices.
  let centreCount = 0;
  const machine = [0, 0, 0];
  for (let i = 0; i < n; i++) {
    const count = vcount[i];
    if (!count) continue;
    const g = group[i];
    const d = drawCursor[g]++;
    drawSeg[d] = i;
    drawableOf[i] = d;
    drawStart[d] = vertexCursor[g];
    w = 3 * vertexCursor[g];
    vertexCursor[g] += count;
    const o = 3 * i;
    const fx = from[o] as number;
    const fy = from[o + 1] ?? 0;
    const fz = from[o + 2] as number;
    const tx = to[o] as number;
    const ty = to[o + 1] ?? 0;
    const tz = to[o + 2] as number;
    put(fx, fy, fz);
    if (tessellated[i]) {
      arcGeometry(data, i, arcOf[i]);
      const ia = ARC[0];
      const ib = ARC[1];
      const inn = ARC[2];
      const ca = ARC[3];
      const cb = ARC[4];
      const t0 = ARC[5];
      const sweep = ARC[6];
      const r0 = ARC[7];
      const r1 = ARC[8];
      const n0 = inn === 0 ? fx : inn === 1 ? fy : fz;
      const n1 = inn === 0 ? tx : inn === 1 ? ty : tz;
      const steps = count - 1;
      for (let step = 1; step < steps; step++) {
        const t = step / steps;
        const angle = t0 + sweep * t;
        const r = r0 + (r1 - r0) * t;
        machine[ia] = ca + r * Math.cos(angle);
        machine[ib] = cb + r * Math.sin(angle);
        machine[inn] = n0 + (n1 - n0) * t;
        put(machine[0], machine[1], machine[2]);
      }
      centreCount++;
    }
    put(tx, ty, tz);
  }

  // Arc centres.
  const centreAt = new Float64Array(3 * centreCount);
  const centreSeg = new Int32Array(centreCount);
  let c = 0;
  for (let d = groupStart[GROUP_ARC]; d < drawCount; d++) {
    const i = drawSeg[d];
    if (!tessellated[i]) continue;
    const arc = data.arcs[arcOf[i]];
    const [ia, ib, inn] = planeAxes(arc.plane);
    machine[ia] = arc.centre[0];
    machine[ib] = arc.centre[1];
    machine[inn] = from[3 * i + inn] ?? 0;
    const p = machineToModel(mode, machine[0], machine[1], machine[2]);
    centreAt[3 * c] = p[0];
    centreAt[3 * c + 1] = p[1];
    centreAt[3 * c + 2] = p[2];
    centreSeg[c] = i;
    c++;
  }

  // Programmed points: drawable in this view and in the filtered channel. A point's channel is the channel of the
  // segment its block makes (else of the segment that starts at it). A block that writes the position the tool
  // stands at has a point and no segment: it takes the channel of the point before it, when both stand at one place.
  // Any other point no segment names shows in every filter.
  const pt = data.pt;
  const m = pt.line.length;
  let lineChannel: Int32Array | null = null;
  if (channel !== null) {
    let maxLine = 0;
    for (let j = 0; j < m; j++) if (pt.line[j] > maxLine) maxLine = pt.line[j];
    lineChannel = new Int32Array(maxLine + 1).fill(-2);
    for (let i = 0; i < n; i++) {
      const l = seg.line[i];
      if (l <= maxLine && lineChannel[l] === -2) lineChannel[l] = seg.channel[i];
    }
    for (let i = 0; i < n; i++) {
      const l = seg.fromLine[i];
      if (l <= maxLine && lineChannel[l] === -2) lineChannel[l] = seg.channel[i];
    }
  }
  const at = pt.at;
  const keep = new Uint8Array(m);
  let pointCount = 0;
  let before = -2; // the channel of the point before, -2 when it is not known
  for (let j = 0; j < m; j++) {
    const o = 3 * j;
    if (lineChannel !== null) {
      const ch = lineChannel[pt.line[j]];
      const stays = j > 0 && at[o] === at[o - 3] && at[o + 1] === at[o - 2] && at[o + 2] === at[o - 1];
      if (ch !== -2 || !stays) before = ch;
      if (before !== -2 && before !== channel) continue;
    }
    if (at[o] === null || at[o + 2] === null || (!is2d && at[o + 1] === null)) continue;
    keep[j] = 1;
    pointCount++;
  }
  const pointAt = new Float64Array(3 * pointCount);
  const pointVec = new Float64Array(3 * pointCount).fill(NaN);
  const pointSource = new Uint8Array(pointCount);
  const pointIndex = new Int32Array(pointCount);
  const pointLine = new Int32Array(pointCount);
  const pointOf = new Int32Array(m).fill(-1);
  const vec = pt.vec;
  let p = 0;
  for (let j = 0; j < m; j++) {
    if (!keep[j]) continue;
    const o = 3 * j;
    const x = at[o] as number;
    const z = at[o + 2] as number;
    const y = at[o + 1] ?? 0;
    w = 3 * p; // `put` is not used here: write directly, then widen the bounds
    const q = machineToModel(mode, x, y, z);
    pointAt[w] = q[0];
    pointAt[w + 1] = q[1];
    pointAt[w + 2] = q[2];
    if (q[0] < minX) minX = q[0];
    if (q[0] > maxX) maxX = q[0];
    if (q[1] < minY) minY = q[1];
    if (q[1] > maxY) maxY = q[1];
    if (q[2] < minZ) minZ = q[2];
    if (q[2] > maxZ) maxZ = q[2];
    const vx = vec[o];
    const vy = vec[o + 1];
    const vz = vec[o + 2];
    const source = pt.vecSource[j];
    if (source !== 0 && vx !== null && vz !== null && (is2d || vy !== null)) {
      const v = machineToModel(mode, vx, vy ?? 0, vz);
      pointVec[w] = v[0];
      pointVec[w + 1] = v[1];
      pointVec[w + 2] = v[2];
    }
    pointSource[p] = source;
    pointIndex[p] = j;
    pointLine[p] = pt.line[j];
    pointOf[j] = p;
    p++;
  }

  const bounds: Bounds | null =
    minX <= maxX ? { min: [minX, minY, minZ], max: [maxX, maxY, maxZ] } : null;

  return {
    data,
    mode,
    machineType: data.machineType,
    channel,
    vertices,
    vertexCount,
    drawCount,
    drawStart,
    drawSeg,
    drawableOf,
    groupStart,
    bounds,
    points: { count: pointCount, at: pointAt, vec: pointVec, vecSource: pointSource, index: pointIndex, line: pointLine },
    pointOf,
    centres: { count: centreCount, at: centreAt, seg: centreSeg },
    notDrawable: { total: notDrawableTotal, missingX, missingY, missingZ },
    filtered,
    arcs: { asChord, radiusMismatch, reduced },
  };
}

/** The group (GROUP_RAPID, GROUP_FEED, GROUP_ARC) of drawable `d`. */
export function groupOfDrawable(model: BackplotModel, d: number): number {
  return d < model.groupStart[1] ? GROUP_RAPID : d < model.groupStart[2] ? GROUP_FEED : GROUP_ARC;
}
