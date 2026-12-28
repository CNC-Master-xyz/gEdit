// 5h-16: the words of the turning, threading and drilling cycles that the control refuses at 0.
//
// The hover and Edit Cycle took a 0 for every depth, peck and feed. The control stops with an alarm:
//   - Fanuc: PS0011 for a feed of 0, 062 (PS0062) for a depth of cut, a peck, a thread height, a first
//     cut or a number of passes of 0 (B-64694EN p. 1607, 1609; B-63604EN-01 p. 751); the leads begin at
//     0.0001 mm (B-63604EN-01 p. 78).
//   - Mazak series T: the ranges of F and E begin above 0 (H740PB0031E p. 112, 116), a tap without a
//     pitch is an alarm (H740HA0030E p. 476).
//
// The limit is compared with the value the machine reads, so `Q500` on an IS-B machine is 0.5 mm. It is
// 0.0001 for that reason: the smallest step of an inch program. Only a count can begin at 1.

import { describe, expect, it } from 'vitest';
import { paramsOfBlock } from '$lib/core/codes/blocks';
import type { InspectInput, InspectView } from '$lib/core/codes/inspect';
import { lookupCode } from '$lib/core/codes/lookup';
import { ModalIndex } from '$lib/core/nc/modal';
import { applyCycleForm, cycleFormAt } from '$lib/core/templates/cycleForm';
import { preset, viewOf } from '../../../../tests/unit/helpers/inspectView';

const LATHES = ['fanuc-lathe', 'fanuc-lathe-b', 'mazak-t'] as const;
type Lathe = (typeof LATHES)[number];
const SMALLEST = 0.0001;

const view = (dialect: Lathe): InspectView =>
  dialect === 'fanuc-lathe-b' ? viewOf('fanuc-lathe', { params: { variants: { gcodeSystem: 'B' } } }) : viewOf(dialect);

/** The words of `code` whose lower limit is 0, as `U1` (first block), `P2` (second) or `F`. */
function mayBeZero(dialect: Lathe, code: string): string[] {
  const found = lookupCode(view(dialect).db, code);
  if (!found) throw new Error(`${dialect}: no ${code}`);
  return (found.params ?? []).filter((p) => p.min === 0).map((p) => `${p.address}${p.block ?? ''}`);
}
const low = (dialect: Lathe, code: string, address: string, block?: 1 | 2): number | undefined =>
  paramsOfBlock(lookupCode(view(dialect).db, code)!, block ?? null).find((p) => p.address === address)?.min;

describe('no cycle of a lathe takes a feed or a lead of 0', () => {
  it.each<[Lathe, string]>([
    ['fanuc-lathe', 'G32 G71 G72 G73 G74 G75 G76 G77 G78 G79 G83 G83.5 G83.6 G84 G85 G87 G87.5 G87.6 G88 G89 G90 G92 G94'],
    ['fanuc-lathe-b', 'G33 G71 G72 G73 G74 G75 G76 G77 G78 G79 G83 G83.5 G83.6 G84 G85 G87 G87.5 G87.6 G88 G89'],
    ['mazak-t', 'G32 G34 G71 G72 G73 G74 G75 G76 G83 G84 G84.2 G85 G87 G88 G88.2 G89 G90 G92 G94'],
  ])('%s', (dialect, codes) => {
    for (const code of codes.split(' ')) {
      const params = lookupCode(view(dialect).db, code)?.params ?? [];
      const feeds = params.filter((p) => p.address === 'F' || (p.address === 'E' && dialect === 'mazak-t'));
      expect(feeds.length, code).toBeGreaterThan(0);
      for (const p of feeds) expect(p.min, `${code} ${p.address}`).toBe(SMALLEST);
    }
  });
});

describe('the depths of the Fanuc lathe cycles', () => {
  it.each<Lathe>(['fanuc-lathe', 'fanuc-lathe-b'])('%s: what may be 0 and what may not', (dialect) => {
    expect(low(dialect, 'G71', 'U', 1)).toBe(SMALLEST);
    expect(low(dialect, 'G72', 'W', 1)).toBe(SMALLEST);
    expect(low(dialect, 'G73', 'R', 1)).toBe(1);
    expect(low(dialect, 'G74', 'Q', 2)).toBe(SMALLEST);
    expect(low(dialect, 'G75', 'P', 2)).toBe(SMALLEST);
    expect(low(dialect, 'G76', 'P', 2)).toBe(SMALLEST);
    expect(low(dialect, 'G76', 'Q', 2)).toBe(SMALLEST);
    // P and Q of G71 to G73 are block numbers. The rest means something at 0.
    expect(mayBeZero(dialect, 'G71')).toEqual(['P2', 'Q2']);
    expect(mayBeZero(dialect, 'G72')).toEqual(['P2', 'Q2']);
    expect(mayBeZero(dialect, 'G73')).toEqual(['P2', 'Q2']);
    expect(mayBeZero(dialect, 'G74')).toEqual(['P2']);
    expect(mayBeZero(dialect, 'G75')).toEqual(['Q2']);
    expect(mayBeZero(dialect, 'G76')).toEqual(['P1', 'Q1']);
    expect(mayBeZero(dialect, 'G83')).toEqual(['Q', 'P', 'K']);
  });

  it.each<Lathe>(['fanuc-lathe', 'fanuc-lathe-b'])('%s: the label says what a 0 means', (dialect) => {
    const label = (code: string, address: string, block?: 1 | 2) =>
      paramsOfBlock(lookupCode(view(dialect).db, code)!, block ?? null).find((p) => p.address === address)?.label ?? '';
    // Without the end point on that axis there is one groove, and no step (062 (3) and (4)).
    expect(label('G74', 'P', 2)).toMatch(/0 or left out only for one groove, with no X or U$/);
    expect(label('G75', 'Q', 2)).toMatch(/0 or left out only for one groove, with no Z or W$/);
    // Parameter 5140 (B-64610EN p. 290).
    expect(label('G76', 'Q', 1)).toMatch(/0: no smallest cut$/);
    // K0 (B-64694EN-1 p. 96) and bit 4 (K0D) of parameter 5105 (B-64610EN p. 281, 282).
    for (const code of ['G83', 'G83.5', 'G83.6', 'G84', 'G85', 'G87', 'G87.5', 'G87.6', 'G88', 'G89']) {
      expect(label(code, 'K'), code).toMatch(/0 only stores the cycle \(one hole where bit 4 of parameter 5105 is 1\)$/);
    }
  });
});

describe('Edit Cycle refuses the 0 and takes what the machine takes', () => {
  /** What Edit Cycle makes of `values` in the last line: the new line, or the reason per word. */
  function edited(v: InspectView, lines: string[], values: Record<string, string>): string | Record<string, string> {
    const index = new ModalIndex(v.cp, v.db);
    index.reset(lines.length, (n) => lines[n - 1] ?? '');
    while (!index.buildSome(1000)) {
      // until the whole text is read
    }
    const input: InspectInput = { line: lines.length, lineCount: lines.length, getLine: (n) => lines[n - 1] ?? '' };
    const after = index.stateAfter(lines.length);
    const at = cycleFormAt(input, v, after);
    if (!at?.ok) throw new Error(`no form: ${at?.reason.key}`);
    const edit = applyCycleForm(at.form, values, input, v, after);
    return edit.ok ? edit.lines.join('\n') : Object.fromEntries(Object.entries(edit.errors).map(([k, e]) => [k, e.key]));
  }
  const on = (id: string): InspectView => viewOf('fanuc-lathe', { params: { numberInput: preset('fanuc-lathe', id) } });
  const MIN = 'inspector.why.min';

  it.each(['is-b', 'is-c', 'calculator'])('%s: a peck written in least increments', (id) => {
    for (const units of ['G21', 'G20']) {
      const block = [units, 'G99', 'G74 R0.5', 'G74 Z-40. Q5000 F0.1'];
      expect(edited(on(id), block, { Q: '2000' }), units).toBe('G74 Z-40. Q2000 F0.1');
      expect(edited(on(id), block, { Q: '500' }), units).toBe('G74 Z-40. Q500 F0.1');
      expect(edited(on(id), block, { Q: '0' }), units).toEqual({ Q: MIN });
      expect(edited(on(id), block, { F: '0' }), units).toEqual({ F: MIN });
      expect(edited(on(id), block, { F: '0.' }), units).toEqual({ F: MIN });
    }
  });

  it('IS-B: one increment is the smallest peck, in millimetres and in inch', () => {
    for (const units of ['G21', 'G20']) {
      expect(edited(on('is-b'), [units, 'G99', 'G74 R0.5', 'G74 Z-40. Q5000 F0.1'], { Q: '1' }), units).toBe('G74 Z-40. Q1 F0.1');
    }
  });

  it('a depth of cut with a point, in millimetres and in inch', () => {
    expect(edited(on('is-b'), ['G21', 'G71 U2. R0.5'], { U: '0.' })).toEqual({ U: MIN });
    expect(edited(on('is-b'), ['G21', 'G71 U2. R0.5'], { U: '1.5' })).toBe('G71 U1.5 R0.5');
    expect(edited(on('is-b'), ['G20', 'G71 U0.08 R0.02'], { U: '0.005' })).toBe('G71 U0.005 R0.02');
    expect(edited(on('is-b'), ['G21', 'G73 U5. W0. R3'], { R: '0' })).toEqual({ R: MIN });
  });
});
