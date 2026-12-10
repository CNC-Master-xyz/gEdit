// The data contract against what the crate really writes: the constants of `types.ts` against
// `tests/fixtures/backplot/contract.json`, and `parseBackplot` and `buildModel` on the Backplot JSON
// of four programs (turning, milling, five-axis, two channels). The crate writes these files
// (`UPDATE_BACKPLOT=1 cargo test --test backplot_contract` in src-tauri/crates/gedit-nc) and
// fails when they differ from its output, so a change of the output shows up here too.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { FIXTURES_DIR } from '../../../../tests/unit/helpers/fixtures';
import { buildModel, GROUP_ARC } from './model';
import * as types from './types';
import { defaultViewMode, hasToolVectors, parseBackplot, type BackplotData } from './types';

const DIR = join(FIXTURES_DIR, 'backplot');
const read = (name: string) => readFileSync(join(DIR, name), 'utf8');

type Group = 'kind' | 'flag' | 'vecSource';
const contract = JSON.parse(read('contract.json')) as Record<Group, Record<string, number>>;
const PREFIX: Record<Group, string> = { kind: 'KIND_', flag: 'FLAG_', vecSource: 'VEC_' };
const GROUPS = Object.keys(PREFIX) as Group[];

/** `[group, name, number]` of each constant `types.ts` exports. */
function typeScriptConstants(): [Group, string, number][] {
  const out: [Group, string, number][] = [];
  for (const [name, value] of Object.entries(types)) {
    const group = GROUPS.find((g) => name.startsWith(PREFIX[g]));
    if (group && typeof value === 'number') out.push([group, name, value]);
  }
  return out.sort();
}

function contractConstants(): [Group, string, number][] {
  return GROUPS.flatMap((g) => Object.entries(contract[g]).map(([name, n]): [Group, string, number] => [g, name, n])).sort();
}

const numbers = (group: Group) => Object.values(contract[group]);
const allFlags = numbers('flag').reduce((a, b) => a | b, 0);

const FILES = ['turning.json', 'milling.json', 'five-axis.json', 'channels.json'] as const;
type FileName = (typeof FILES)[number];
const texts = Object.fromEntries(FILES.map((name) => [name, read(name)])) as Record<FileName, string>;
const data = (name: FileName): BackplotData => parseBackplot(texts[name]);

const count = (list: number[], pred: (v: number) => boolean) => list.reduce((n, v) => n + (pred(v) ? 1 : 0), 0);

describe('the constants', () => {
  it('are the crate’s: the same names and numbers, none missing on either side', () => {
    expect(contractConstants().length).toBeGreaterThan(0);
    expect(typeScriptConstants()).toEqual(contractConstants());
  });

  it('flags are distinct bits', () => {
    for (const flag of numbers('flag')) expect(flag & (flag - 1), String(flag)).toBe(0);
    expect(new Set(numbers('flag')).size).toBe(numbers('flag').length);
  });
});

describe.each(FILES)('%s', (name) => {
  it('parses without loss', () => {
    const text = texts[name];
    expect(text.endsWith('\n')).toBe(true);
    expect(text).not.toContain('\r');
    expect(data(name)).toEqual(JSON.parse(text));
  });

  it('has segments, arcs and points the contract knows', () => {
    const d = data(name);
    const n = d.seg.line.length;
    expect(n).toBeGreaterThan(0);
    for (const key of ['fromLine', 'kind', 'flags', 'tool', 'channel'] as const) expect(d.seg[key]).toHaveLength(n);
    expect(d.seg.from).toHaveLength(3 * n);
    expect(d.seg.to).toHaveLength(3 * n);
    for (const line of [...d.seg.line, ...d.seg.fromLine, ...d.pt.line]) expect(line).toBeLessThanOrEqual(d.lines);

    expect(d.seg.kind.every((k) => numbers('kind').includes(k))).toBe(true);
    expect(d.seg.flags.every((f) => (f & ~allFlags) === 0)).toBe(true);
    expect(d.pt.vecSource.every((s) => numbers('vecSource').includes(s))).toBe(true);
    // Every arc segment has its one arc entry.
    expect(d.arcs).toHaveLength(count(d.seg.kind, (k) => k === types.KIND_CW || k === types.KIND_CCW));
  });

  it('builds a model in its default view that accounts for every segment', () => {
    const d = data(name);
    const model = buildModel(d, { mode: defaultViewMode(d) });
    const n = d.seg.line.length;
    expect(model.drawCount + model.notDrawable.total + model.filtered).toBe(n);
    expect(model.drawCount).toBeGreaterThan(0);
    expect(model.groupStart[3]).toBe(model.drawCount);
    expect(model.drawStart[model.drawCount]).toBe(model.vertexCount);
    for (let dr = 0; dr < model.drawCount; dr++) {
      expect(model.drawStart[dr + 1] - model.drawStart[dr]).toBeGreaterThanOrEqual(2);
      expect(model.drawableOf[model.drawSeg[dr]]).toBe(dr);
    }
    for (let i = 0; i < 3 * model.vertexCount; i++) expect(Number.isFinite(model.vertices[i])).toBe(true);
    const bounds = model.bounds!;
    expect(bounds).not.toBeNull();
    for (let k = 0; k < 3; k++) {
      expect(Number.isFinite(bounds.min[k]) && Number.isFinite(bounds.max[k])).toBe(true);
      expect(bounds.min[k]).toBeLessThanOrEqual(bounds.max[k]);
    }
    expect(model.points.count).toBeLessThanOrEqual(d.pt.line.length);
  });
});

describe('each program', () => {
  it('turning: a lathe in 2D with single passes and the contour of a roughing cycle', () => {
    const d = data('turning.json');
    expect(d.machineType).toBe('lathe');
    expect(defaultViewMode(d)).toBe('2d');
    expect(d.seg.flags.some((f) => f & types.FLAG_CYCLE)).toBe(true);
    expect(d.seg.flags.some((f) => f & types.FLAG_CONTOUR)).toBe(true);
    // A lathe has no Y.
    expect(d.seg.to.filter((_, i) => i % 3 === 1).every((y) => y === null)).toBe(true);
    expect(buildModel(d, { mode: '2d' }).notDrawable.total).toBe(0);
    // In 3D nothing is drawable: Y is not known.
    const in3d = buildModel(d, { mode: '3d' });
    expect(in3d.drawCount).toBe(0);
    expect(in3d.notDrawable.missingY).toBe(d.seg.line.length);
  });

  it('milling: a mill in 3D whose arcs are drawn as arcs', () => {
    const d = data('milling.json');
    expect(d.machineType).toBe('mill');
    expect(defaultViewMode(d)).toBe('3d');
    expect(d.seg.kind).toContain(types.KIND_CW);
    expect(d.seg.kind).toContain(types.KIND_CCW);
    const model = buildModel(d, { mode: '3d' });
    expect(model.groupStart[3] - model.groupStart[GROUP_ARC]).toBe(d.arcs.length);
    expect(model.arcs.asChord).toBe(0);
  });

  it('five-axis: tool vectors of every source, moves made with the rotary axes turned', () => {
    const d = data('five-axis.json');
    expect(hasToolVectors(d)).toBe(true);
    expect([...new Set(d.pt.vecSource)].sort()).toEqual([...numbers('vecSource')].sort());
    expect(d.seg.flags.some((f) => f & types.FLAG_ROTARY)).toBe(true);
    for (let i = 0; i < d.pt.line.length; i++) {
      const v = d.pt.vec.slice(3 * i, 3 * i + 3);
      if (d.pt.vecSource[i] === types.VEC_NONE) expect(v).toEqual([null, null, null]);
      else expect(Math.hypot(...(v as number[]))).toBeCloseTo(1, 5);
    }
    // A point is drawn where all of X, Y and Z are known.
    const known = d.pt.line.filter((_, i) => d.pt.at.slice(3 * i, 3 * i + 3).every((v) => v !== null)).length;
    expect(known).toBeGreaterThan(0);
    expect(buildModel(d, { mode: '3d' }).points.count).toBe(known);
  });

  it('channels: two channels, each segment in one, one model per channel', () => {
    const d = data('channels.json');
    expect(d.channels).toHaveLength(2);
    const n = d.seg.line.length;
    let drawn = 0;
    for (let c = 0; c < d.channels.length; c++) {
      const inChannel = count(d.seg.channel, (ch) => ch === c);
      expect(inChannel).toBeGreaterThan(0);
      const model = buildModel(d, { mode: defaultViewMode(d), channel: c });
      expect(model.filtered).toBe(n - inChannel);
      drawn += model.drawCount + model.notDrawable.total;
    }
    expect(drawn).toBe(count(d.seg.channel, (ch) => ch >= 0));
  });
});

describe('the four programs together', () => {
  it('hold every kind, every flag and every vector source at least once', () => {
    const all = FILES.map(data);
    const kinds = new Set(all.flatMap((d) => d.seg.kind));
    const flags = all.flatMap((d) => d.seg.flags).reduce((a, b) => a | b, 0);
    const sources = new Set(all.flatMap((d) => d.pt.vecSource));
    for (const k of numbers('kind')) expect(kinds.has(k), `kind ${k}`).toBe(true);
    expect(flags).toBe(allFlags);
    for (const s of numbers('vecSource')) expect(sources.has(s), `vecSource ${s}`).toBe(true);
  });
});
