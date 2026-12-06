// The backplot data guard: a valid document passes untouched, every kind of broken shape is refused with an Error
// that names the field.

import { describe, expect, it } from 'vitest';
import { makeData } from './testData';
import { KIND_ARC_CW, KIND_RAPID, parseBackplot, validateBackplot, type BackplotData } from './types';

function valid(): BackplotData {
  return makeData(
    [
      { from: [0, 0, 0], to: [10, 0, 0], kind: KIND_RAPID },
      { from: [10, 0, 0], to: [0, 10, 0], kind: KIND_ARC_CW, arc: { plane: 'XY', centre: [0, 0] } },
    ],
    { points: [{ line: 2, at: [10, 0, 0], vec: [0, 0, 1], vecSource: 1 }] },
  );
}

function broken(change: (raw: Record<string, any>) => void): string {
  const raw = JSON.parse(JSON.stringify(valid())) as Record<string, any>;
  change(raw);
  return JSON.stringify(raw);
}

describe('parseBackplot', () => {
  it('returns valid data as it is', () => {
    const data = valid();
    expect(parseBackplot(JSON.stringify(data))).toEqual(data);
    expect(validateBackplot(data)).toBe(data);
  });

  it('accepts an empty document', () => {
    const data = makeData([]);
    expect(parseBackplot(JSON.stringify(data)).seg.line).toEqual([]);
  });

  it('refuses text that is not JSON', () => {
    expect(() => parseBackplot('{ nope')).toThrow(/Backplot data: not JSON/);
  });

  it.each([
    ['the root not an object', (r: Record<string, any>) => Object.assign(r, { seg: null }), /seg is not an object/],
    ['a wrong unit', (r: Record<string, any>) => (r.units = 'cm'), /units is "cm"/],
    ['a wrong machine type', (r: Record<string, any>) => (r.machineType = 'robot'), /machineType/],
    ['a short kind array', (r: Record<string, any>) => r.seg.kind.pop(), /seg\.kind has 1 entries, expected 2/],
    ['a short from array', (r: Record<string, any>) => r.seg.from.pop(), /seg\.from has 5 entries, expected 6/],
    ['a long to array', (r: Record<string, any>) => r.seg.to.push(1), /seg\.to has 7 entries, expected 6/],
    ['a string coordinate', (r: Record<string, any>) => (r.seg.to[1] = '1'), /seg\.to\[1\] is "1"/],
    ['an unknown kind', (r: Record<string, any>) => (r.seg.kind[0] = 4), /seg\.kind\[0\] is 4/],
    ['a tool index past tools', (r: Record<string, any>) => (r.seg.tool[0] = 0), /seg\.tool\[0\]/],
    ['a channel index past channels', (r: Record<string, any>) => (r.seg.channel[1] = 2), /seg\.channel\[1\]/],
    ['line 0', (r: Record<string, any>) => (r.seg.line[0] = 0), /seg\.line\[0\] is 0/],
    ['an arc on a straight move', (r: Record<string, any>) => (r.arcs[0].seg = 0), /arcs\[0\]\.seg is 0, a segment of kind 0/],
    ['an arc past the segments', (r: Record<string, any>) => (r.arcs[0].seg = 2), /arcs\[0\]\.seg is 2/],
    ['two arcs for one segment', (r: Record<string, any>) => r.arcs.push({ ...r.arcs[0] }), /already describes/],
    ['a wrong plane', (r: Record<string, any>) => (r.arcs[0].plane = 'XZ'), /arcs\[0\]\.plane is "XZ"/],
    ['a short centre', (r: Record<string, any>) => r.arcs[0].centre.pop(), /arcs\[0\]\.centre has 1 entries/],
    ['negative turns', (r: Record<string, any>) => (r.arcs[0].turns = -1), /arcs\[0\]\.turns/],
    ['full not a boolean', (r: Record<string, any>) => (r.arcs[0].full = 1), /arcs\[0\]\.full/],
    ['a short point array', (r: Record<string, any>) => r.pt.at.pop(), /pt\.at has 2 entries, expected 3/],
    ['a short vector array', (r: Record<string, any>) => r.pt.vec.pop(), /pt\.vec has 2 entries/],
    ['an unknown vector source', (r: Record<string, any>) => (r.pt.vecSource[0] = 7), /pt\.vecSource\[0\]/],
    ['a broken notDrawn entry', (r: Record<string, any>) => r.notDrawn.push({ line: 1, reason: 2, detail: '' }), /notDrawn\[0\]\.reason/],
    ['notes not strings', (r: Record<string, any>) => (r.notes = [1]), /notes\[0\] is not a string/],
  ])('refuses %s', (_name, change, message) => {
    expect(() => parseBackplot(broken(change))).toThrow(message);
  });
});
