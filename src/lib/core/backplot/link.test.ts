// The plot ↔ editor link: a click on a segment selects the block that begins it; the cursor on a line highlights
// that block's point (or the last one before it, not exact) with the segments starting there and those the line
// makes. Also with line arrays that are not sorted (a subprogram that runs twice).

import { describe, expect, it } from 'vitest';
import { highlightForLine, lineForSegment, linkIndex } from './link';
import { makeData } from './testData';
import { KIND_RAPID } from './types';

// 1  O1000
// 2  G0 X0 Y0 Z5            point
// 3  G1 Z-1                 point
// 4  (comment)
// 5  G81 X10 Y0 Z-5 R1      a drilling cycle: rapid down to R, feed to Z, rapid out (3 segments); point
// 6  X20                    3 more segments; point
// 7  G80
const data = makeData(
  [
    { from: [0, 0, 5], to: [0, 0, -1], line: 3, fromLine: 2 }, //            0
    { from: [0, 0, -1], to: [10, 0, -1], line: 5, fromLine: 3, kind: KIND_RAPID, flags: 1 }, // 1
    { from: [10, 0, -1], to: [10, 0, -5], line: 5, fromLine: 5, flags: 1 }, //  2
    { from: [10, 0, -5], to: [10, 0, 1], line: 5, fromLine: 5, kind: KIND_RAPID, flags: 1 }, // 3
    { from: [10, 0, 1], to: [20, 0, 1], line: 6, fromLine: 5, kind: KIND_RAPID, flags: 1 }, //  4
    { from: [20, 0, 1], to: [20, 0, -5], line: 6, fromLine: 6, flags: 1 }, //   5
    { from: [20, 0, -5], to: [20, 0, 1], line: 6, fromLine: 6, kind: KIND_RAPID, flags: 1 }, // 6
  ],
  {
    points: [
      { line: 2, at: [0, 0, 5] },
      { line: 3, at: [0, 0, -1] },
      { line: 5, at: [10, 0, -5] },
      { line: 6, at: [20, 0, -5] },
    ],
  },
);

describe('lineForSegment', () => {
  it('selects the block whose coordinates begin the segment', () => {
    expect(lineForSegment(data, 0)).toBe(2);
    expect(lineForSegment(data, 1)).toBe(3);
    expect(lineForSegment(data, 4)).toBe(5);
  });
});

describe('highlightForLine', () => {
  it('a block with a point: the point, the segments starting there, the segments it makes', () => {
    expect(highlightForLine(data, 3)).toEqual({ line: 3, pointLine: 3, points: [1], exact: true, starting: [1], making: [0] });
  });

  it('a cycle block makes several segments, and several start at it', () => {
    expect(highlightForLine(data, 5)).toEqual({ line: 5, pointLine: 5, points: [2], exact: true, starting: [2, 3, 4], making: [1, 2, 3] });
  });

  it('a line without a point falls back to the last point before it, not exact', () => {
    expect(highlightForLine(data, 4)).toEqual({ line: 4, pointLine: 3, points: [1], exact: false, starting: [1], making: [] });
    expect(highlightForLine(data, 7)).toMatchObject({ pointLine: 6, exact: false, starting: [5, 6], making: [] });
    expect(highlightForLine(data, 100)).toMatchObject({ pointLine: 6, exact: false });
  });

  it('a block that writes the position the tool stands at has its point and no segment', () => {
    // 2  G0 X0 Y0 / 3  G1 X0 Y0 / 4  X5
    const stays = makeData([{ from: [0, 0, 0], to: [5, 0, 0], line: 4, fromLine: 2 }], {
      points: [
        { line: 2, at: [0, 0, 0] },
        { line: 3, at: [0, 0, 0] },
        { line: 4, at: [5, 0, 0] },
      ],
    });
    expect(highlightForLine(stays, 3)).toEqual({ line: 3, pointLine: 3, points: [1], exact: true, starting: [], making: [] });
  });

  it('a line before every point has no point', () => {
    expect(highlightForLine(data, 1)).toEqual({ line: 1, pointLine: null, points: [], exact: false, starting: [], making: [] });
  });

  it('works when the lines are not in order (a subprogram run twice)', () => {
    // Main program lines 1-3 call the subprogram at lines 10-11 twice.
    const looped = makeData(
      [
        { from: [0, 0, 0], to: [1, 0, 0], line: 10, fromLine: 2 }, //  0
        { from: [1, 0, 0], to: [1, 1, 0], line: 11, fromLine: 10 }, // 1
        { from: [1, 1, 0], to: [5, 0, 0], line: 3, fromLine: 11 }, //  2
        { from: [5, 0, 0], to: [6, 0, 0], line: 10, fromLine: 3 }, //  3
        { from: [6, 0, 0], to: [6, 1, 0], line: 11, fromLine: 10 }, // 4
      ],
      {
        points: [
          { line: 2, at: [0, 0, 0] },
          { line: 10, at: [1, 0, 0] },
          { line: 11, at: [1, 1, 0] },
          { line: 3, at: [5, 0, 0] },
          { line: 10, at: [6, 0, 0] },
          { line: 11, at: [6, 1, 0] },
        ],
      },
    );
    const index = linkIndex(looped);
    expect(index.byLine).not.toBeNull();
    expect(index.pointsByLine).not.toBeNull();
    expect(linkIndex(looped)).toBe(index); // cached
    expect(highlightForLine(looped, 10)).toEqual({ line: 10, pointLine: 10, points: [1, 4], exact: true, starting: [1, 4], making: [0, 3] });
    expect(highlightForLine(looped, 5)).toMatchObject({ pointLine: 3, points: [3], exact: false, starting: [3] });
    expect(lineForSegment(looped, 3)).toBe(3);
  });

  it('uses no permutation when the arrays are sorted', () => {
    const index = linkIndex(data);
    expect(index.byLine).toBeNull();
    expect(index.byFromLine).toBeNull();
    expect(index.pointsByLine).toBeNull();
  });
});
