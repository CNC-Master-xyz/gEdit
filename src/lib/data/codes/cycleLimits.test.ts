// 5h-16, 5h-19: the words of the turning, threading and drilling cycles that the control refuses at 0.
//
// The hover and Edit Cycle took a 0 for every depth, peck and feed. The control stops with an alarm:
//   - Fanuc: PS0011 for a feed of 0, 062 (PS0062) for a depth of cut, a peck, a thread height, a first
//     cut or a number of passes of 0 (B-64694EN p. 1607, 1609; B-63604EN-01 p. 751); the leads begin at
//     0.0001 mm (B-63604EN-01 p. 78). On the mill PS0045 for `G73` and `G83` with `Q0` (B-64694EN p. 1608).
//   - Mazak series T: the ranges of F and E begin above 0 (H740PB0031E p. 112, 116), a tap without a
//     pitch is an alarm (H740HA0030E p. 476).
//     `G32`, `G33` and `G34` of the mill: B-64604EN-2 p. 32-33, B-64694EN p. 1607.
//   - Mazak mill: a feed below the smallest one is alarm 816 (H749PB0026E p. 128; the same table of feeds in
//     H740PB0031E p. 111-112, for series M too), and the leads F and E of `G32` to `G34` begin above 0
//     (H749PB0026E p. 132). The measuring feed of `G37` may be 0 (H749PB0026E p. 527). Alarm 809 for `Q0` in `G73` and `G83`, an alarm for `Q0` in `G71.1` and `G72.1`
//     (H740PB6043G p. 233-235, 243; H749PB0026E p. 256-258, 266).
//
// The limit is compared with the value the machine reads, so `Q500` on an IS-B machine is 0.5 mm. It is
// 0.000001 for that reason: the smallest lead of an inch program (B-63604EN-01 p. 78, 81). The step of a
// length is 0.0001 inch on IS-B and 0.00001 inch on IS-C, so both pass. Only a count can begin at 1.
// The fields of the templates begin at 0.0001: they are typed in millimetres, with a point.

import { describe, expect, it } from 'vitest';
import { paramsOfBlock } from '$lib/core/codes/blocks';
import { checkValue, inspectBlock, type InspectInput, type InspectView } from '$lib/core/codes/inspect';
import { lookupCode } from '$lib/core/codes/lookup';
import { ModalIndex } from '$lib/core/nc/modal';
import { rewriteWord } from '$lib/core/nc/rewriteWord';
import { applyCycleForm, cycleFormAt } from '$lib/core/templates/cycleForm';
import { preset, viewOf } from '../../../../tests/unit/helpers/inspectView';

const LATHES = ['fanuc-lathe', 'fanuc-lathe-b', 'mazak-t'] as const;
type Lathe = (typeof LATHES)[number];
const SMALLEST = 0.000001;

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
    ['mazak-t', 'G1.1 G6.1 G32 G34 G71 G72 G73 G74 G75 G76 G83 G84 G84.2 G85 G87 G88 G88.2 G89 G90 G92 G94'],
  ])('%s', (dialect, codes) => {
    for (const code of codes.split(' ')) {
      const params = lookupCode(view(dialect).db, code)?.params ?? [];
      const feeds = params.filter((p) => p.address === 'F' || (p.address === 'E' && dialect === 'mazak-t'));
      expect(feeds.length, code).toBeGreaterThan(0);
      for (const p of feeds) expect(p.min, `${code} ${p.address}`).toBe(SMALLEST);
    }
  });
});

describe('the drilling cycles of the mills (5h-19)', () => {
  const lowest = (control: string, code: string, address: string): number | undefined =>
    lookupCode(viewOf(control).db, code)?.params?.find((p) => p.address === address)?.min;

  it('Fanuc: no feed, no lead and no peck of 0', () => {
    for (const code of 'G32 G33 G34 G73 G74 G76 G81 G82 G83 G84 G84.2 G84.3 G85 G86 G87 G88 G89'.split(' ')) expect(lowest('fanuc-gcode', code, 'F'), code).toBe(SMALLEST);
    for (const code of ['G73', 'G83']) expect(lowest('fanuc-gcode', code, 'Q'), code).toBe(SMALLEST);
    // A dwell, a repeat count and the peck of a tap may be 0; the way off the wall has no page.
    for (const [code, address] of [['G82', 'P'], ['G81', 'K'], ['G84', 'Q'], ['G76', 'Q'], ['G87', 'Q']] as const) expect(lowest('fanuc-gcode', code, address), `${code} ${address}`).toBe(0);
  });

  it('Mazak: no peck, no radius, no feed and no lead of 0; G32 and G34 come from Fanuc', () => {
    for (const code of ['G71.1', 'G72.1', 'G73', 'G83']) expect(lowest('mazak', code, 'Q'), code).toBe(SMALLEST);
    for (const code of 'G6.1 G32 G33 G34 G71.1 G72.1 G73 G74 G75 G76 G77 G78 G79 G81 G82 G82.2 G83 G84 G84.2 G84.3 G85 G86 G87 G88 G89'.split(' ')) {
      expect(lowest('mazak', code, 'F'), code).toBe(SMALLEST);
    }
    expect(lowest('mazak', 'G33', 'E')).toBe(SMALLEST);
    // The feed of the measuring move is 1 mm per minute when it is written as 0. The peck of a tap may be 0.
    expect(lowest('mazak', 'G37', 'F')).toBe(0);
    expect(lookupCode(viewOf('mazak').db, 'G37')?.params?.find((p) => p.address === 'F')?.label).toMatch(/0 runs at 1 mm per minute$/);
    expect(lowest('mazak', 'G84', 'Q')).toBe(0);
  });

  it('Haas and Brother keep their own cycles as they were: no page says what a 0 does', () => {
    for (const control of ['haas', 'brother']) {
      for (const code of ['G73', 'G83']) expect([lowest(control, code, 'Q'), lowest(control, code, 'F')], `${control} ${code}`).toEqual([0, 0]);
      expect(lowest(control, 'G81', 'F'), control).toBe(0);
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
    // 5h-06: ,D, the way back between the pecks, too.
    expect(mayBeZero(dialect, 'G83')).toEqual(['Q', 'P', 'K', ',D']);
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

  it.each(['is-b', 'is-c'])('%s: one increment is the smallest peck and the smallest lead, in millimetres and in inch', (id) => {
    for (const units of ['G21', 'G20']) {
      expect(edited(on(id), [units, 'G99', 'G74 R0.5', 'G74 Z-40. Q5000 F0.1'], { Q: '1' }), units).toBe('G74 Z-40. Q1 F0.1');
      expect(edited(on(id), [units, 'G76 P020060 Q100 R0.1', 'G76 X18. Z-40. P1000 Q300 F15000'], { F: '1' }), units).toBe('G76 X18. Z-40. P1000 Q300 F1');
    }
  });

  it('5h-21: the message names the smallest value the machine takes, as it is written', () => {
    /** The lowest value the message for `values` names. */
    const lowest = (v: InspectView, lines: string[], values: Record<string, string>): unknown => {
      const index = new ModalIndex(v.cp, v.db);
      index.reset(lines.length, (n) => lines[n - 1] ?? '');
      while (!index.buildSome(1000)) {
        // until the whole text is read
      }
      const input: InspectInput = { line: lines.length, lineCount: lines.length, getLine: (n) => lines[n - 1] ?? '' };
      const at = cycleFormAt(input, v, index.stateAfter(lines.length));
      if (!at?.ok) throw new Error(`no form: ${at?.reason.key}`);
      const edit = applyCycleForm(at.form, values, input, v, index.stateAfter(lines.length));
      return edit.ok ? null : Object.values(edit.errors).map((e) => e.params?.min);
    };
    const mill = (id: string): InspectView => viewOf('fanuc-gcode', { params: { numberInput: preset('fanuc-gcode', id) } });
    const peck = (q: string): string[] => ['G21', 'G94 G90', `G83 X1. Z-20. R2. Q${q} F100.`];
    // Without a point one step is written 1, on every increment system.
    for (const id of ['is-b', 'is-c']) {
      expect(lowest(on(id), ['G21', 'G99', 'G74 R0.5', 'G74 Z-40. Q5000 F0.1'], { Q: '0' }), id).toEqual(['1']);
      expect(lowest(mill(id), peck('5000'), { Q: '0' }), id).toEqual(['1']);
    }
    // With a point it is the length of the step, in the units of the program.
    expect(lowest(mill('is-b'), peck('5.'), { Q: '0.' })).toEqual(['0.001']);
    expect(lowest(mill('is-c'), peck('5.'), { Q: '0.' })).toEqual(['0.0001']);
    expect(lowest(mill('is-b'), ['G20', 'G94 G90', 'G83 X1. Z-1. R0.1 Q0.2 F4.'], { Q: '0.' })).toEqual(['0.0001']);
    // The step is asked for whatever is typed: `0.0` for `Q5000` names 1 as well.
    expect(lowest(mill('is-b'), peck('5000'), { Q: '0.0' })).toEqual(['1']);
    // A feed written with a point has no step, and a machine that reads every number as written has none.
    expect(lowest(mill('is-b'), ['G21', 'G95 G90', 'G81 X1. Z-1. R1. F0.1'], { F: '0' })).toEqual(['0.000001']);
    expect(lowest(mill('calculator'), peck('5.'), { Q: '0.' })).toEqual(['0.000001']);
  });

  it('5h-21: the number the inspector names can be written into the word', () => {
    const cases: [InspectView, string[], string, string][] = [
      [viewOf('fanuc-gcode'), ['G21', 'G94 G90', 'G81 X1. Z-1. R1. F100'], 'F', '1'],
      [viewOf('fanuc-gcode', { params: { numberInput: preset('fanuc-gcode', 'is-b') } }), ['G21', 'G94 G90', 'G83 X1. Z-20. R2. Q5000 F100.'], 'Q', '0.001'],
      [viewOf('okuma-osp', { params: { numberInput: preset('okuma-osp', 'okuma-1um') } }), ['G71 X40. Z-20. D1000 H2000 F1.'], 'D', '0.001'],
      [viewOf('okuma-osp', { params: { numberInput: preset('okuma-osp', 'okuma-10um') } }), ['G71 X40. Z-20. D1000 H2000 F1.'], 'D', '0.01'],
    ];
    for (const [v, lines, address, lowest] of cases) {
      const index = new ModalIndex(v.cp, v.db);
      index.reset(lines.length, (n) => lines[n - 1] ?? '');
      while (!index.buildSome(1000)) {
        // until the whole text is read
      }
      const input: InspectInput = { line: lines.length, lineCount: lines.length, getLine: (n) => lines[n - 1] ?? '' };
      const word = inspectBlock(input, v, index.stateAfter(lines.length), index.stateAfter(lines.length - 1))?.words.find((w) => w.address === address);
      if (!word?.how) throw new Error(`no ${address}`);
      const last = lines[lines.length - 1] ?? '';
      expect(checkValue(word, '0', v), last).toEqual({ key: 'inspector.why.min', params: { min: lowest } });
      expect(checkValue(word, lowest, v), last).toBeNull();
      expect(rewriteWord(last, word.token, lowest, word.how).ok, last).toBe(true);
    }
  });

  it('Mazak mill: a feed of 0 is refused, a small one passes, as on the control', () => {
    const mill = viewOf('mazak');
    expect(edited(mill, ['G21 G94', 'G81 X1. Z-20. R2. F100.'], { F: '0.' })).toEqual({ F: MIN });
    expect(edited(mill, ['G21 G94', 'G81 X1. Z-20. R2. F100.'], { F: '0.001' })).toBe('G81 X1. Z-20. R2. F0.001');
  });

  it.each(['is-b', 'is-c', 'calculator'])('mill, %s: a peck in least increments and with a point, in millimetres and in inch', (id) => {
    const mill = viewOf('fanuc-gcode', { params: { numberInput: preset('fanuc-gcode', id) } });
    for (const units of ['G21', 'G20']) {
      for (const code of ['G73', 'G83']) {
        const block = [units, 'G94 G90', `${code} X1. Z-20. R2. Q5000 F100`];
        const written = (q: string, f: string): string => `${code} X1. Z-20. R2. Q${q} F${f}`;
        // Half a step is refused as before where the peck counts in steps.
        if (id !== 'calculator') expect(edited(mill, block, { Q: '0.5' }), units).toEqual({ Q: 'machines.numbers.rounded' });
        for (const q of id === 'calculator' ? ['2000', '500', '0.5'] : ['2000', '500']) expect(edited(mill, block, { Q: q }), `${units} ${code} Q${q}`).toBe(written(q, '100'));
        for (const q of ['0', '0.', '0.0']) expect(edited(mill, block, { Q: q }), `${units} ${code} Q${q}`).toEqual({ Q: MIN });
        expect(edited(mill, block, { F: '0' }), units).toEqual({ F: MIN });
        expect(edited(mill, block, { F: '1' }), units).toBe(written('5000', '1'));
      }
    }
  });

  it.each(['is-b', 'is-c'])('mill, %s: one increment is the smallest peck', (id) => {
    const mill = viewOf('fanuc-gcode', { params: { numberInput: preset('fanuc-gcode', id) } });
    for (const units of ['G21', 'G20']) expect(edited(mill, [units, 'G83 X1. Z-20. R2. Q5000 F100'], { Q: '1' }), units).toBe('G83 X1. Z-20. R2. Q1 F100');
  });

  it('mill: a G83 that takes its peck from the block before is edited without one', () => {
    const mill = viewOf('fanuc-gcode');
    expect(edited(mill, ['G83 X1. Z-20. R2. Q3. F100', 'G83 X5. Z-20. R2. F100'], { F: '120' })).toBe('G83 X5. Z-20. R2. F120');
  });

  it('a depth of cut with a point, in millimetres and in inch', () => {
    expect(edited(on('is-b'), ['G21', 'G71 U2. R0.5'], { U: '0.' })).toEqual({ U: MIN });
    expect(edited(on('is-b'), ['G21', 'G71 U2. R0.5'], { U: '1.5' })).toBe('G71 U1.5 R0.5');
    expect(edited(on('is-b'), ['G20', 'G71 U0.08 R0.02'], { U: '0.005' })).toBe('G71 U0.005 R0.02');
    expect(edited(on('is-b'), ['G21', 'G73 U5. W0. R3'], { R: '0' })).toEqual({ R: MIN });
  });
});
