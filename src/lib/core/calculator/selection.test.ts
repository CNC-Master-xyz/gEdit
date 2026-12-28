// Reading a selection (Program link). Every program line here was written for this test.

import { describe, expect, it } from 'vitest';
import type { InspectView } from '$lib/core/codes/inspect';
import type { ModalState } from '$lib/core/nc/types';
import { preset, state, viewOf } from '../../../../tests/unit/helpers/inspectView';
import { MAX_BLOCK_LINES } from '$lib/core/codes/inspect';
import { readSelection, toTextSelection, type PlacedReading, type ProgramSource } from './selection';

const MM = { value: 'mm' as const, line: 1, assumed: false };
const INCH = { value: 'inch' as const, line: 1, assumed: false };
const perMin = { feedUnit: 'per-minute' as const, units: MM, distance: 'absolute' as const };
const onMachine = (profile: string, id: string): InspectView => viewOf(profile, { params: { numberInput: preset(profile, id) } });

function source(view: InspectView, text: string, after: ModalState | null = state(perMin)): ProgramSource {
  const lines = text.split('\n');
  return { text: { lineCount: lines.length, getLine: (n) => lines[n - 1] ?? '' }, view, stateAfter: () => after };
}

/** Reads the first place `part` stands in `text` (default: all of it). */
function read(view: InspectView, text: string, part = text, after?: ModalState | null): PlacedReading {
  const at = text.indexOf(part);
  if (at < 0) throw new Error(`"${part}" is not in the text`);
  const before = text.slice(0, at).split('\n');
  const picked = toTextSelection({ startLine: before.length, startColumn: before[before.length - 1].length + 1, text: part, selections: 1 });
  if (!picked.ok) return { kind: 'refused', issue: picked.issue };
  return readSelection(source(view, text, after), picked.selection);
}

const values = (r: PlacedReading): string[] => (r.kind === 'values' ? r.values.map((v) => `${v.address}=${v.value}${v.unit ? ` ${v.unit}` : ''}`) : [r.kind]);
const notes = (r: PlacedReading): string[] => (r.kind === 'values' ? r.skipped.map((s) => `${s.written}: ${s.issue.reason}`) : [r.kind]);
const only = (r: PlacedReading) => {
  if (r.kind !== 'values' || r.values.length !== 1) throw new Error(JSON.stringify(r));
  return r.values[0];
};
const reason = (r: PlacedReading) => (r.kind === 'refused' ? r.issue.reason : r.kind);

describe('how a number is read', () => {
  it('takes a number as written where the machine reads it so', () => {
    expect(only(read(onMachine('fanuc-gcode', 'calculator'), 'G1 X50 F200', 'X50'))).toMatchObject({
      address: 'X', written: 'X50', value: '50', unit: 'mm', reading: 'as-written', step: null, line: 1, start: 3, end: 6,
    });
  });

  it('counts steps for a number without a point, and only for that one', () => {
    const view = onMachine('fanuc-gcode', 'is-b');
    expect(only(read(view, 'G1 X50', 'X50'))).toMatchObject({ value: '0.05', reading: 'increments', step: '0.001' });
    expect(only(read(view, 'G1 X50.', 'X50.'))).toMatchObject({ value: '50', reading: 'as-written', step: null });
  });

  it('reads each address its own way: a feed per minute is not in steps of the axes', () => {
    expect(values(read(onMachine('fanuc-gcode', 'is-b'), 'G1 X50 Y-1.5 F200 S3000'))).toEqual(['X=0.05 mm', 'Y=-1.5 mm', 'F=200 mm/min', 'S=3000 rpm']);
  });

  it('multiplies every number by the step in an Okuma unit system', () => {
    expect(only(read(onMachine('okuma-osp', 'okuma-1um'), 'G1 X50000', 'X50000'))).toMatchObject({ value: '50', reading: 'scaled', step: '0.001' });
  });

  it('gives no value to a number whose reading nobody has settled', () => {
    const got = read(viewOf('fanuc-gcode'), 'G1 X50 Y-12.5');
    expect(values(got)).toEqual(['Y=-12.5 mm']);
    expect(notes(got)).toEqual(['X50: needsMachine']);
  });

  it('gives no value to a feed while its unit is not known and the units read it differently', () => {
    expect(notes(read(onMachine('fanuc-gcode', 'is-b'), 'G1 X1. F200', 'F200', state({ units: MM })))).toEqual(['F200: needsMachine']);
  });

  it('reads an inch feed in tenths of an inch on a control that counts it so', () => {
    const inch = state({ ...perMin, units: INCH });
    expect(only(read(viewOf('heidenhain-klartext'), 'L X+1 F100', 'F100', inch))).toMatchObject({ value: '10', unit: 'inch/min', reading: 'scaled', step: '0.1' });
    expect(values(read(viewOf('heidenhain-klartext'), 'L X+1 F100', 'X+1', inch))).toEqual(['X=1 inch']);
  });

  it('does not take the number of a stored feed for a feed', () => {
    expect(notes(read(onMachine('okuma-osp-mill', 'okuma-1mm'), 'G1 X10 F5', 'F5'))).toEqual(['F5: storedFeed']);
  });

  it('keeps a diameter a diameter', () => {
    const view = onMachine('fanuc-lathe', 'calculator');
    const got = read(view, 'G1 X50. Z-10.', undefined, state({ ...perMin, diameter: { mode: 'on', line: 1, assumed: false } }));
    expect(got.kind === 'values' && got.values.map((v) => [v.address, v.value, v.diameter])).toEqual([['X', '50', true], ['Z', '-10', false]]);
  });

  it('reads the speed word as what is in force', () => {
    const view = viewOf('fanuc-lathe');
    expect(only(read(view, 'S200', 'S200', state({ ...perMin, speedUnit: 'surface' }))).unit).toBe('m/min');
    expect(only(read(view, 'S200', 'S200', state({ ...perMin, units: INCH, speedUnit: 'surface' }))).unit).toBe('ft/min');
    expect(only(read(view, 'S200', 'S200', state({ ...perMin, speedUnit: 'rpm' }))).unit).toBe('rpm');
    expect(only(read(view, 'S200', 'S200', state(perMin))).unit).toBeNull();
    expect(only(read(view, 'G50 S2500', 'S2500', state({ ...perMin, speedUnit: 'surface', block: { speedLimit: true } }))).unit).toBe('rpm');
  });
});

describe('what is no value', () => {
  const view = onMachine('fanuc-gcode', 'calculator');

  it('leaves codes, the block number and the comment out without a word', () => {
    const got = read(view, 'N10 G1 X12.5 (FACE 30) M8');
    expect(values(got)).toEqual(['X=12.5 mm']);
    expect(notes(got)).toEqual([]);
  });

  it.each(['N10', 'O1000', 'G54', 'M30', '(FACE 30)', 'M98 P1000', 'G71 P10 Q20'])('refuses %s', (text) => {
    const v = text.startsWith('G71') ? onMachine('fanuc-lathe', 'calculator') : view;
    expect(reason(read(v, text))).toBe('noNumber');
  });

  it('leaves a label and the number of a subprogram out in the other controls too', () => {
    expect(reason(read(viewOf('heidenhain-iso'), 'G98 L5 *'))).toBe('noNumber');
    expect(values(read(viewOf('sinumerik'), 'L100 P2'))).toEqual(['P=2']);
    expect(values(read(onMachine('fanuc-gcode', 'calculator'), 'M98 P1000 L3'))).toEqual(['L=3']);
    expect(reason(read(viewOf('heidenhain-klartext'), 'CALL LBL 5 REP3'))).toBe('noNumber');
    expect(reason(read(viewOf('okuma-osp'), 'GOTO N100'))).toBe('noNumber');
  });

  it('takes a tool as the number it is', () => {
    expect(only(read(view, 'T12 M6', 'T12'))).toMatchObject({ value: '12', unit: null, reading: 'as-written' });
  });
});

describe('variables and calculations of the control', () => {
  it.each([
    ['fanuc-gcode', 'G1 X#101', 'X#101'],
    ['fanuc-gcode', 'G1 Y[#1+2]', 'Y[#1+2]'],
    ['brother', 'G1 X#101', 'X#101'],
    ['haas', 'G1 X#101', 'X#101'],
    ['mazak', 'G1 X#101', 'X#101'],
    ['mazak-t', 'G1 X#101', 'X#101'],
    ['fanuc-lathe', 'G1 X#101', 'X#101'],
    ['sinumerik', 'G1 X=R1+2', 'X=R1+2'],
    ['sinumerik-mill', 'G1 X=R1+2', 'X=R1+2'],
    ['okuma-osp', 'G1 X=V1+2', 'X=V1+2'],
    ['okuma-osp-mill', 'G1 X=VC1', 'X=VC1'],
    ['heidenhain-klartext', 'L X+Q5', 'X+Q5'],
    ['heidenhain-klartext', 'L X+(Q1+5)', 'X+(Q1+5)'],
    ['heidenhain-iso', 'G01 X+Q5', 'X+Q5'],
  ])('%s: %s', (profile, line, word) => {
    const got = read(viewOf(profile), line);
    expect(values(got)).toEqual([]);
    expect(notes(got)).toEqual([`${word}: variable`]);
  });

  it('takes the number a variable is set to, and says a calculation once', () => {
    const view = onMachine('fanuc-gcode', 'calculator');
    expect(values(read(view, '#101=5'))).toEqual(['#101=5']);
    const got = read(view, '#102=#101+2');
    expect(values(got)).toEqual([]);
    expect(notes(got)).toEqual(['#102=#101+2: variable']);
    expect(notes(read(view, '#[100+1]=5'))).toEqual(['#[100+1]=5: variable']);
  });

  // 5d-68: the value ends where the formula ends, as the crate reads it (`unread.rs`, `formula_end`).
  it.each([
    ['fanuc-gcode', 'calculator', '#101=5 G1 Z5.', ['#101=5', 'Z=5 mm'], []],
    ['fanuc-gcode', 'calculator', '#102=#101+2 G1 Z5.', ['Z=5 mm'], ['#102=#101+2: variable']],
    ['haas', 'setting-162-off', '#101=5 G1 Z5.', ['#101=5', 'Z=5 mm'], []],
    ['sinumerik', null, 'R1=R2 * 3 Z5', ['Z=5 mm'], ['R1=R2 * 3: variable']],
  ] as const)('%s %s: %s keeps the word behind the variable', (profile, preset, line, numbers, said) => {
    const got = read(preset === null ? viewOf(profile) : onMachine(profile, preset), line);
    expect(values(got)).toEqual(numbers);
    expect(notes(got)).toEqual(said);
  });

  it('never takes the number of a variable for arithmetic', () => {
    const got = read(viewOf('sinumerik'), 'G1 X=R1+2', '1+2');
    expect(got.kind).not.toBe('arithmetic');
    expect(read(onMachine('fanuc-gcode', 'calculator'), '#102=#101+2', '101+2').kind).not.toBe('arithmetic');
  });
});

describe('Klartext', () => {
  it('reads signs, and leaves the block number, the codes and the comment', () => {
    const got = read(viewOf('heidenhain-klartext'), '12 L X+50 Y-12,5 R0 FMAX M3 ; SIDE 2');
    expect(values(got)).toEqual(['X=50 mm', 'Y=-12.5 mm']);
    expect(notes(got)).toEqual([]);
  });
});

describe('the selection', () => {
  const view = onMachine('fanuc-gcode', 'calculator');

  it('is the word when it lies in one: its digits, or a part of them', () => {
    expect(only(read(view, 'G1 X12.5 Y3.', '12.5')).written).toBe('X12.5');
    expect(only(read(view, 'G1 X12.5 Y3.', '2.')).written).toBe('X12.5');
  });

  it('gives plain arithmetic to the input line as it is', () => {
    expect(read(view, '(DEPTH 12.5+3.2 )', '12.5+3.2')).toEqual({ kind: 'arithmetic', text: '12.5+3.2' });
    expect(read(viewOf('sinumerik'), 'G1 X=10*(2+3)', '10*(2+3)')).toEqual({ kind: 'arithmetic', text: '10*(2+3)' });
  });

  it('does not take the brackets of a function for arithmetic', () => {
    expect(read(viewOf('okuma-osp'), 'V1=SIN(30)', '(30)').kind).not.toBe('arithmetic');
    expect(read(viewOf('sinumerik'), 'R1=SIN(30)', '(30)').kind).not.toBe('arithmetic');
  });

  it('reads one block, over its lines, and refuses two', () => {
    expect(reason(read(view, 'G1 X1.\nG1 X2.'))).toBe('tooLong');
    expect(values(read(view, 'G1 X1.\n(NOTE)\n'))).toEqual(['X=1 mm']);
    expect(values(read(viewOf('heidenhain-klartext'), 'CYCL DEF 200 ~\n  Q200=2 ~\n  Q201=-20'))).toEqual(['Q200=2', 'Q201=-20']);
    expect(reason(read(view, Array.from({ length: MAX_BLOCK_LINES + 1 }, () => 'X1.').join('\n')))).toBe('tooLong');
  });

  it('refuses a block that goes over more lines than are followed: its other half may say how a word is read', () => {
    const view = viewOf('heidenhain-klartext');
    const text = `CYCL DEF 200 ~\n${Array.from({ length: MAX_BLOCK_LINES + 5 }, (_, i) => `Q${i + 1}=1 ~`).join('\n')}\nQ999=2`;
    expect(reason(read(view, text, 'Q999=2'))).toBe('blockTooLong');
  });

  it('sends the words of an arc block, and works nothing out of them', () => {
    expect(values(read(view, 'G2 X10. Y0. I5. J0.'))).toEqual(['X=10 mm', 'Y=0 mm', 'I=5 mm', 'J=0 mm']);
  });

  it('waits for the state', () => {
    expect(reason(read(view, 'G1 X1.', undefined, null))).toBe('stateNotReady');
  });

  it('is refused when it is empty, more than one, or goes across another channel', () => {
    const at = { startLine: 1, startColumn: 1 };
    const why = (o: Parameters<typeof toTextSelection>[0]) => {
      const r = toTextSelection(o);
      return r.ok ? 'ok' : r.issue.reason;
    };
    expect(why({ ...at, text: '  ', selections: 1 })).toBe('noSelection');
    expect(why({ ...at, text: 'X1.', selections: 2 })).toBe('severalSelections');
    expect(why({ ...at, text: 'X1.\nX2.', selections: 1, crossesJunction: true })).toBe('crossesChannels');
    expect(why({ ...at, text: 'X1.\n', selections: 1 })).toBe('ok');
  });
});
