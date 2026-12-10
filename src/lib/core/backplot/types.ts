// The backplot data contract: what the Rust side sends for one document (the toolpath as segments, the arcs that
// some of them are, the programmed points with their tool vectors, and what could not be drawn), as TypeScript
// types, plus the runtime guard that every panel goes through before it touches the data.
//
// The data arrives as JSON text (or as the object that text parses to). `parseBackplot` / `validateBackplot` check
// the whole shape once, including that the parallel arrays agree in length and that every index points inside
// what it indexes, and throw an Error that names the field. Everything downstream (model, picking, linking) can
// then index the arrays without checks.
//
// Coordinates are geometric: a lathe X is a radius. A component is null when the axis is not known (yet) or does
// not exist on the machine. Lines are 1-based editor lines.

/** The unit of the program, or null when the program does not say. */
export type Units = 'mm' | 'inch' | null;
export type MachineType = 'lathe' | 'mill';
/** '2d': the turning plane, Z to the right and X up, pan and zoom only. '3d': rotate, pan, zoom. */
export type ViewMode = '2d' | '3d';
export type ArcPlane = 'XY' | 'ZX' | 'YZ';

export type Vec3 = [number, number, number];
/** A point in machine coordinates (X, Y, Z) where an unknown component is null. */
export type MaybeVec3 = [number | null, number | null, number | null];

// The constants below have the names and numbers of the crate's; `contract.test.ts` holds them equal to
// `tests/fixtures/backplot/contract.json`, which the crate writes.

/** `seg.kind` */
export const KIND_RAPID = 0;
export const KIND_FEED = 1;
/** Clockwise, seen from the positive side of the plane's normal axis. */
export const KIND_CW = 2;
export const KIND_CCW = 3;

/** `seg.flags` bit 0: a move of an expanded drilling cycle or of a single pass. */
export const FLAG_CYCLE = 1;
/** `seg.flags` bit 1: made while rotary axes are turned (drawn as programmed). */
export const FLAG_ROTARY = 2;
/** `seg.flags` bit 2: a block of a multi-pass cycle's contour, drawn where it stands. */
export const FLAG_CONTOUR = 4;

/** `pt.vecSource` */
export const VEC_NONE = 0;
/** The tool axis of the working plane. */
export const VEC_PLANE = 1;
export const VEC_WRITTEN = 2;
/** Computed from rotary angles: an assumption, drawn differently. */
export const VEC_ANGLES = 3;

/** The segments, as parallel arrays: n entries each, `from`/`to` 3n (x, y, z per segment). */
export interface BackplotSegments {
  /** 1-based line of the block that makes the move. */
  line: number[];
  /** 1-based line of the block whose coordinates are the start of the segment. */
  fromLine: number[];
  /** KIND_RAPID, KIND_FEED, KIND_CW, KIND_CCW. */
  kind: number[];
  /** FLAG_CYCLE | FLAG_ROTARY | FLAG_CONTOUR. */
  flags: number[];
  /** Index into `tools`, -1 none. */
  tool: number[];
  /** Index into `channels`, -1 none. */
  channel: number[];
  from: (number | null)[];
  to: (number | null)[];
}

export interface BackplotArc {
  /** The segment this arc is. */
  seg: number;
  plane: ArcPlane;
  /** In the plane's (first, second) axis: XY → (X, Y), ZX → (Z, X), YZ → (Y, Z). */
  centre: [number, number];
  /** A full circle: start = end in the plane. */
  full: boolean;
  /** Extra full turns (a helix that winds more than once). */
  turns: number;
}

/** Programmed points: m entries in `line` and `vecSource`, 3m in `at` and `vec`. */
export interface BackplotPoints {
  line: number[];
  at: (number | null)[];
  /** Unit tool vector from the tip towards the spindle, or three nulls. */
  vec: (number | null)[];
  /** VEC_NONE, VEC_PLANE, VEC_WRITTEN, VEC_ANGLES. */
  vecSource: number[];
}

export interface NotDrawn {
  line: number;
  reason: string;
  detail: string;
}

export interface BackplotData {
  units: Units;
  machineType: MachineType;
  lines: number;
  /** [] when the document has no channels. */
  channels: string[];
  /** Tool words as written. */
  tools: string[];
  seg: BackplotSegments;
  arcs: BackplotArc[];
  pt: BackplotPoints;
  notDrawn: NotDrawn[];
  notes: string[];
}

/** The view a program opens in: 2D for a lathe, 3D for a mill. */
export function defaultViewMode(data: BackplotData): ViewMode {
  return data.machineType === 'lathe' ? '2d' : '3d';
}

/** True when some programmed point has a tool vector. */
export function hasToolVectors(data: BackplotData): boolean {
  return data.pt.vecSource.some((source) => source !== VEC_NONE);
}

function fail(message: string): never {
  throw new Error(`Backplot data: ${message}`);
}

function record(value: unknown, path: string): Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) fail(`${path} is not an object`);
  return value as Record<string, unknown>;
}

function array(value: unknown, path: string, length?: number, unit?: string): unknown[] {
  if (!Array.isArray(value)) fail(`${path} is not an array`);
  if (length !== undefined && value.length !== length) {
    fail(`${path} has ${value.length} entries, expected ${length}${unit ? ` (${unit})` : ''}`);
  }
  return value;
}

function strings(value: unknown, path: string): string[] {
  const list = array(value, path);
  for (let i = 0; i < list.length; i++) if (typeof list[i] !== 'string') fail(`${path}[${i}] is not a string`);
  return list as string[];
}

/** An array of integers in [min, max]. */
function integers(value: unknown, path: string, length: number, unit: string, min: number, max: number): number[] {
  const list = array(value, path, length, unit);
  for (let i = 0; i < list.length; i++) {
    const v = list[i];
    if (typeof v !== 'number' || !Number.isInteger(v) || v < min || v > max) {
      fail(`${path}[${i}] is ${JSON.stringify(v)}, expected an integer from ${min} to ${max}`);
    }
  }
  return list as number[];
}

/** An array of finite numbers or nulls. */
function coordinates(value: unknown, path: string, length: number, unit: string): (number | null)[] {
  const list = array(value, path, length, unit);
  for (let i = 0; i < list.length; i++) {
    const v = list[i];
    if (v !== null && (typeof v !== 'number' || !Number.isFinite(v))) {
      fail(`${path}[${i}] is ${JSON.stringify(v)}, expected a finite number or null`);
    }
  }
  return list as (number | null)[];
}

const PLANES: readonly string[] = ['XY', 'ZX', 'YZ'];

/**
 * Checks an already parsed value against the contract and returns it typed. Throws an Error naming the first field
 * that is wrong: a missing or mistyped field, parallel arrays that disagree in length, an index that points outside
 * what it indexes, an arc entry for a segment that is not an arc, or two arc entries for one segment.
 */
export function validateBackplot(value: unknown): BackplotData {
  const root = record(value, 'the root');

  const units = root.units;
  if (units !== 'mm' && units !== 'inch' && units !== null) fail(`units is ${JSON.stringify(units)}, expected "mm", "inch" or null`);
  const machineType = root.machineType;
  if (machineType !== 'lathe' && machineType !== 'mill') fail(`machineType is ${JSON.stringify(machineType)}, expected "lathe" or "mill"`);
  const lines = root.lines;
  if (typeof lines !== 'number' || !Number.isInteger(lines) || lines < 0) fail(`lines is ${JSON.stringify(lines)}, expected a whole number`);
  const channels = strings(root.channels, 'channels');
  const tools = strings(root.tools, 'tools');

  const seg = record(root.seg, 'seg');
  const n = array(seg.line, 'seg.line').length;
  const perSegment = 'one per segment, as seg.line';
  const big = Number.MAX_SAFE_INTEGER;
  integers(seg.line, 'seg.line', n, perSegment, 1, big);
  integers(seg.fromLine, 'seg.fromLine', n, perSegment, 1, big);
  const kind = integers(seg.kind, 'seg.kind', n, perSegment, 0, 3);
  integers(seg.flags, 'seg.flags', n, perSegment, 0, big);
  integers(seg.tool, 'seg.tool', n, `${perSegment}; an index into tools or -1`, -1, tools.length - 1);
  integers(seg.channel, 'seg.channel', n, `${perSegment}; an index into channels or -1`, -1, channels.length - 1);
  coordinates(seg.from, 'seg.from', 3 * n, 'x, y, z per segment');
  coordinates(seg.to, 'seg.to', 3 * n, 'x, y, z per segment');

  const arcs = array(root.arcs, 'arcs');
  const seen = new Uint8Array(n);
  for (let i = 0; i < arcs.length; i++) {
    const path = `arcs[${i}]`;
    const arc = record(arcs[i], path);
    const s = arc.seg;
    if (typeof s !== 'number' || !Number.isInteger(s) || s < 0 || s >= n) fail(`${path}.seg is ${JSON.stringify(s)}, expected a segment index below ${n}`);
    if (kind[s] !== KIND_CW && kind[s] !== KIND_CCW) fail(`${path}.seg is ${s}, a segment of kind ${kind[s]}, not an arc`);
    if (seen[s]) fail(`${path}.seg is ${s}, which an earlier arc already describes`);
    seen[s] = 1;
    if (typeof arc.plane !== 'string' || !PLANES.includes(arc.plane)) fail(`${path}.plane is ${JSON.stringify(arc.plane)}, expected "XY", "ZX" or "YZ"`);
    const centre = array(arc.centre, `${path}.centre`, 2, 'two plane coordinates');
    for (let k = 0; k < 2; k++) {
      if (typeof centre[k] !== 'number' || !Number.isFinite(centre[k])) fail(`${path}.centre[${k}] is not a finite number`);
    }
    if (typeof arc.full !== 'boolean') fail(`${path}.full is not a boolean`);
    if (typeof arc.turns !== 'number' || !Number.isInteger(arc.turns) || arc.turns < 0) fail(`${path}.turns is ${JSON.stringify(arc.turns)}, expected a whole number`);
  }

  const pt = record(root.pt, 'pt');
  const m = array(pt.line, 'pt.line').length;
  const perPoint = 'one per point, as pt.line';
  integers(pt.line, 'pt.line', m, perPoint, 1, big);
  coordinates(pt.at, 'pt.at', 3 * m, 'x, y, z per point');
  coordinates(pt.vec, 'pt.vec', 3 * m, 'x, y, z per point');
  integers(pt.vecSource, 'pt.vecSource', m, perPoint, 0, 3);

  const notDrawn = array(root.notDrawn, 'notDrawn');
  for (let i = 0; i < notDrawn.length; i++) {
    const path = `notDrawn[${i}]`;
    const entry = record(notDrawn[i], path);
    if (typeof entry.line !== 'number' || !Number.isInteger(entry.line)) fail(`${path}.line is not a whole number`);
    if (typeof entry.reason !== 'string') fail(`${path}.reason is not a string`);
    if (typeof entry.detail !== 'string') fail(`${path}.detail is not a string`);
  }
  strings(root.notes, 'notes');

  return value as BackplotData;
}

/** Parses the JSON text from Rust and checks it (see `validateBackplot`); throws an Error that says what is wrong. */
export function parseBackplot(text: string): BackplotData {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch (error) {
    fail(`not JSON (${error instanceof Error ? error.message : String(error)})`);
  }
  return validateBackplot(value);
}
