// The link between the plot and the editor, both ways.
//
//   - Plot → editor: a click on a segment selects the block whose coordinates BEGIN the drawn line
//     (`seg.fromLine`), not the block that makes the move: the line one clicks starts at that block's point.
//   - Editor → plot: the cursor on line L highlights the programmed point of L; when L has none (a comment, a
//     block without coordinates), the last programmed point on a line before L, marked `exact: false`. With it
//     come two lists the panel styles differently: the segments that start at that point's block
//     (`fromLine === pointLine`) and the segments that block L itself makes (`line === L`; a cycle block makes
//     several).
//
// The lookups are binary searches over the line arrays. Segments and points come in program order, so the arrays
// are usually sorted already; when they are not (a subprogram called twice runs its lines again), a permutation
// sorted by line is built instead. Either way the index is built once per data set and cached.

import type { BackplotData } from './types';

export interface LinkIndex {
  readonly data: BackplotData;
  /** Segment indices sorted by fromLine (then index); null when seg.fromLine is sorted already. */
  readonly byFromLine: Int32Array | null;
  /** Segment indices sorted by line (then index); null when seg.line is sorted already. */
  readonly byLine: Int32Array | null;
  /** Point indices sorted by line (then index); null when pt.line is sorted already. */
  readonly pointsByLine: Int32Array | null;
}

export interface LineHighlight {
  /** The editor line asked for. */
  line: number;
  /** The line of the block whose point is highlighted; null when no point is at or before `line`. */
  pointLine: number | null;
  /** The programmed points (indices into `pt`) of `pointLine`: usually one; several when the block runs again. */
  points: number[];
  /** True when `pointLine === line`. */
  exact: boolean;
  /** Segments that start at the point's block (`fromLine === pointLine`, or `=== line` when there is no point). */
  starting: number[];
  /** Segments that block `line` itself makes (`line === line`). */
  making: number[];
}

const cache = new WeakMap<BackplotData, LinkIndex>();

function sortedOrNull(keys: readonly number[]): Int32Array | null {
  let sorted = true;
  for (let i = 1; i < keys.length; i++) {
    if (keys[i] < keys[i - 1]) {
      sorted = false;
      break;
    }
  }
  if (sorted) return null;
  const order = new Int32Array(keys.length);
  for (let i = 0; i < order.length; i++) order[i] = i;
  order.sort((a, b) => keys[a] - keys[b] || a - b);
  return order;
}

/** Builds the link index of `data` (or returns the cached one). */
export function linkIndex(data: BackplotData): LinkIndex {
  let index = cache.get(data);
  if (!index) {
    index = {
      data,
      byFromLine: sortedOrNull(data.seg.fromLine),
      byLine: sortedOrNull(data.seg.line),
      pointsByLine: sortedOrNull(data.pt.line),
    };
    cache.set(data, index);
  }
  return index;
}

/** The first position in sorted order whose key is >= value (strict: > value). */
function lowerBound(keys: readonly number[], order: Int32Array | null, value: number, strict = false): number {
  let lo = 0;
  let hi = keys.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    const key = keys[order ? order[mid] : mid];
    if (key < value || (strict && key === value)) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/** The indices whose key equals `value`, ascending. */
function equalRange(keys: readonly number[], order: Int32Array | null, value: number): number[] {
  const out: number[] = [];
  for (let p = lowerBound(keys, order, value), end = lowerBound(keys, order, value, true); p < end; p++) {
    out.push(order ? order[p] : p);
  }
  return out;
}

/** The editor line a click on segment `seg` selects: the block whose coordinates begin the drawn line. */
export function lineForSegment(data: BackplotData, seg: number): number {
  return data.seg.fromLine[seg];
}

/** What the cursor on editor line `line` highlights in the plot (see the module comment). */
export function highlightForLine(data: BackplotData, line: number): LineHighlight {
  const index = linkIndex(data);
  const ptLines = data.pt.line;
  // The last point at a line <= `line`.
  const p = lowerBound(ptLines, index.pointsByLine, line, true) - 1;
  const pointLine = p >= 0 ? ptLines[index.pointsByLine ? index.pointsByLine[p] : p] : null;
  const points = pointLine === null ? [] : equalRange(ptLines, index.pointsByLine, pointLine);
  return {
    line,
    pointLine,
    points,
    exact: pointLine === line,
    starting: equalRange(data.seg.fromLine, index.byFromLine, pointLine ?? line),
    making: equalRange(data.seg.line, index.byLine, line),
  };
}
