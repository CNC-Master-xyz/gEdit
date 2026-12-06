// Backplot data for the tests of this folder: a small builder from readable segment specs, and a generated large
// program for the timing tests. Not used by the app.

import { KIND_ARC_CCW, KIND_ARC_CW, KIND_FEED, type ArcPlane, type BackplotData, type MachineType } from './types';

export interface SegSpec {
  from: (number | null)[];
  to: (number | null)[];
  kind?: number;
  line?: number;
  fromLine?: number;
  flags?: number;
  tool?: number;
  channel?: number;
  arc?: { plane: ArcPlane; centre: [number, number]; full?: boolean; turns?: number };
}

export interface PointSpec {
  line: number;
  at: (number | null)[];
  vec?: (number | null)[];
  vecSource?: number;
}

export interface DataSpec {
  machineType?: MachineType;
  units?: 'mm' | 'inch' | null;
  channels?: string[];
  points?: PointSpec[];
}

/** Data from specs: line defaults to index + 2, fromLine to line - 1; kind to feed (arc kinds need `arc`). */
export function makeData(segs: SegSpec[], spec: DataSpec = {}): BackplotData {
  const data: BackplotData = {
    units: spec.units === undefined ? 'mm' : spec.units,
    machineType: spec.machineType ?? 'mill',
    lines: 0,
    channels: spec.channels ?? [],
    tools: [],
    seg: { line: [], fromLine: [], kind: [], flags: [], tool: [], channel: [], from: [], to: [] },
    arcs: [],
    pt: { line: [], at: [], vec: [], vecSource: [] },
    notDrawn: [],
    notes: [],
  };
  segs.forEach((s, i) => {
    const line = s.line ?? i + 2;
    data.seg.line.push(line);
    data.seg.fromLine.push(s.fromLine ?? line - 1);
    data.seg.kind.push(s.kind ?? KIND_FEED);
    data.seg.flags.push(s.flags ?? 0);
    data.seg.tool.push(s.tool ?? -1);
    data.seg.channel.push(s.channel ?? -1);
    data.seg.from.push(...s.from);
    data.seg.to.push(...s.to);
    if (s.arc) data.arcs.push({ seg: i, plane: s.arc.plane, centre: s.arc.centre, full: s.arc.full ?? false, turns: s.arc.turns ?? 0 });
    data.lines = Math.max(data.lines, line);
  });
  for (const p of spec.points ?? []) {
    data.pt.line.push(p.line);
    data.pt.at.push(...p.at);
    data.pt.vec.push(...(p.vec ?? [null, null, null]));
    data.pt.vecSource.push(p.vecSource ?? 0);
    data.lines = Math.max(data.lines, p.line);
  }
  return data;
}

/**
 * A mill program of `n` segments in a pocket-like zig-zag over a 200 × 200 area, every fourth segment a half
 * circle (ccw / cw alternating), every 50th a rapid, with a programmed point and a tool vector per segment end.
 */
export function bigData(n: number): BackplotData {
  const line: number[] = new Array(n);
  const fromLine: number[] = new Array(n);
  const kind: number[] = new Array(n);
  const zeros: number[] = new Array(n).fill(0);
  const none: number[] = new Array(n).fill(-1);
  const from: number[] = new Array(3 * n);
  const to: number[] = new Array(3 * n);
  const arcs: BackplotData['arcs'] = [];
  const ptAt: number[] = new Array(3 * n);
  const ptVec: number[] = new Array(3 * n);
  const ptSource: number[] = new Array(n).fill(1);
  let x = 0;
  let y = 0;
  let z = 0;
  for (let i = 0; i < n; i++) {
    line[i] = i + 2;
    fromLine[i] = i + 1;
    from[3 * i] = x;
    from[3 * i + 1] = y;
    from[3 * i + 2] = z;
    let k = i % 50 === 0 ? 0 : 1;
    if (i % 4 === 3) {
      // A half circle of radius 1 along +X.
      k = (i >> 2) % 2 ? KIND_ARC_CW : KIND_ARC_CCW;
      arcs.push({ seg: i, plane: 'XY', centre: [x + 1, y], full: false, turns: 0 });
      x += 2;
    } else {
      x += 0.5;
      if (x > 200) x -= 200; // a straight move may jump back; an arc never does
      y = (y + 7.3) % 200;
      z = -((i >> 6) % 10);
    }
    kind[i] = k;
    to[3 * i] = x;
    to[3 * i + 1] = y;
    to[3 * i + 2] = z;
    ptAt[3 * i] = x;
    ptAt[3 * i + 1] = y;
    ptAt[3 * i + 2] = z;
    ptVec[3 * i] = 0;
    ptVec[3 * i + 1] = 0;
    ptVec[3 * i + 2] = 1;
  }
  return {
    units: 'mm',
    machineType: 'mill',
    lines: n + 1,
    channels: [],
    tools: [],
    seg: { line, fromLine, kind, flags: zeros, tool: none, channel: none.slice(), from, to },
    arcs,
    pt: { line: line.slice(), at: ptAt, vec: ptVec, vecSource: ptSource },
    notDrawn: [],
    notes: [],
  };
}
