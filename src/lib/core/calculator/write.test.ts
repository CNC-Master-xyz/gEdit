// Writing a result into a program (Program link). Every program line here was written for this test.

import { describe, expect, it } from 'vitest';
import type { InspectView } from '$lib/core/codes/inspect';
import type { ModalState } from '$lib/core/nc/types';
import { preset, state, viewOf } from '../../../../tests/unit/helpers/inspectView';
import { profileOf } from '../../../../tests/unit/helpers/profiles';
import { readSelection, toTextSelection, type ProgramSource, type TextSelection } from './selection';
import type { ModalQuantity } from './types';
import { planCalculate, planInsert, planReplace, roundedValue, type LineWrite, type ResultToWrite } from './write';

const MM = { value: 'mm' as const, line: 1, assumed: false };
const perMin = { feedUnit: 'per-minute' as const, units: MM, distance: 'absolute' as const };
const perRev = { ...perMin, feedUnit: 'per-rev' as const };
const ROUNDING = { mm: 3, inch: 4 };
const onMachine = (profile: string, id: string): InspectView => viewOf(profile, { params: { numberInput: preset(profile, id) } });

function source(view: InspectView, line: string, after: ModalState | null): ProgramSource {
  return { text: { lineCount: 1, getLine: () => line }, view, stateAfter: () => after };
}
function typed(value: string, o: { word?: ModalQuantity; decimals?: number } = {}): ResultToWrite {
  return { row: { value, source: { kind: 'typed', text: value }, ...o }, rounding: ROUNDING };
}
function select(line: string, part: string): TextSelection {
  const r = toTextSelection({ startLine: 1, startColumn: line.indexOf(part) + 1, text: part, selections: 1 });
  if (!r.ok || !line.includes(part)) throw new Error(part);
  return r.selection;
}
const out = (w: LineWrite): string => (w.ok ? w.text : w.issue.reason);

const replace = (view: InspectView, line: string, part: string, result: ResultToWrite, after: ModalState = state(perMin), asWord = false) =>
  out(planReplace(source(view, line, after), select(line, part), result, asWord));
/** `|` is the cursor. */
const insert = (view: InspectView, line: string, result: ResultToWrite, after: ModalState | null = state(perMin), asWord = false) =>
  out(planInsert(source(view, line.replace('|', ''), after), { line: 1, offset: line.indexOf('|') }, result, asWord));
const calc = (view: InspectView, line: string, part: string, after: ModalState = state(perMin)) =>
  out(planCalculate(source(view, line, after), select(line, part), ROUNDING, (i) => i.reason));

const calculator = onMachine('fanuc-gcode', 'calculator');
const isB = onMachine('fanuc-gcode', 'is-b');

describe('one word replaced', () => {
  it.each([
    // profile, preset, line, word, value, new line
    ['fanuc-gcode', 'calculator', 'G1 X50 F200', 'X50', '12.5', 'G1 X12.5 F200'],
    ['fanuc-gcode', 'calculator', 'G1 X50 F200', 'X50', '12', 'G1 X12 F200'],
    ['fanuc-gcode', 'is-b', 'G1 X50 F200', 'X50', '12', 'G1 X12. F200'],
    ['fanuc-gcode', 'is-b', 'G1 X50 F200', 'X50', '0.05', 'G1 X0.05 F200'],
    ['fanuc-gcode', 'is-b', 'G1 X50 F200', 'F200', '350', 'G1 X50 F350'],
    ['fanuc-lathe', 'is-b', 'G1 X50.', 'X50.', '12', 'G1 X12.'],
    ['haas', 'setting-162-off', 'G1 X50', 'X50', '12', 'G1 X12.'],
    ['mazak', 'step-0-0001', 'G1 X50', 'X50', '12', 'G1 X12.'],
    ['brother', 'smallest-step', 'G1 X50', 'X50', '12', 'G1 X12.'],
    ['okuma-osp', 'okuma-1um', 'G1 X50000', 'X50000', '12.5', 'G1 X12500'],
    ['okuma-osp', 'okuma-1mm', 'G1 X50', 'X50', '12.5', 'G1 X12.5'],
    ['okuma-osp-mill', 'okuma-10um', 'G1 X5000', 'X5000', '12.5', 'G1 X1250'],
  ])('%s, %s: %s, %s becomes %s', (profile, id, line, word, value, expected) => {
    expect(replace(onMachine(profile, id), line, word, typed(value))).toBe(expected);
  });

  it.each([
    ['heidenhain-klartext', 'L X+50 F100', 'X+50', '12.5', 'L X+12.5 F100'],
    ['heidenhain-klartext', 'L X-50 F100', 'X-50', '12.5', 'L X+12.5 F100'],
    ['heidenhain-klartext', 'L X+50 F100', 'X+50', '-3', 'L X-3 F100'],
    ['heidenhain-klartext', 'L X+50,5', 'X+50,5', '12.25', 'L X+12,25'],
    ['heidenhain-iso', 'G01 X+50 F100 *', 'X+50', '12.5', 'G01 X+12.5 F100 *'],
    ['sinumerik', 'G1 X50 F0.2', 'X50', '12.5', 'G1 X12.5 F0.2'],
    ['sinumerik-mill', 'G1 X=50', 'X=50', '12.5', 'G1 X=12.5'],
  ])('%s: %s, %s becomes %s', (profile, line, word, value, expected) => {
    expect(replace(viewOf(profile), line, word, typed(value))).toBe(expected);
  });

  it('keeps the decimals and the leading zeros the word was written with', () => {
    expect(replace(calculator, 'G1 X10.500', 'X10.500', typed('12'))).toBe('G1 X12.000');
    expect(replace(calculator, 'T0101', 'T0101', typed('202'))).toBe('T0202');
  });

  it('takes the word when only its digits are selected', () => {
    expect(replace(isB, 'G1 X50 Y3.', '50', typed('12'))).toBe('G1 X12. Y3.');
  });

  it('writes with a point where every reading of a point agrees, also without a machine', () => {
    expect(replace(viewOf('fanuc-gcode'), 'G1 X50', 'X50', typed('12'))).toBe('G1 X12.');
    expect(replace(viewOf('okuma-osp'), 'G1 X50', 'X50', typed('12'))).toBe('needsMachine');
  });

  it('refuses what the word cannot hold', () => {
    expect(replace(onMachine('okuma-osp', 'okuma-1um'), 'G1 X50000', 'X50000', typed('0.0005', { decimals: 4 }))).toBe('notExact');
    expect(replace(isB, 'G1 X50.', 'X50.', typed('12.3456', { decimals: 4 }))).toBe('notExact');
    expect(replace(calculator, 'T5 M6', 'T5', typed('2.5'))).toBe('notExact');
    expect(replace(calculator, 'S3000 M3', 'S3000', typed('3183.1'))).toBe('notExact');
    expect(replace(calculator, 'S3000 M3', 'S3000', typed('-100'))).toBe('notExact');
  });

  it('refuses a variable, a stored feed and a word that is no value', () => {
    expect(replace(calculator, 'G1 X#101', 'X#101', typed('5'))).toBe('variable');
    expect(replace(onMachine('okuma-osp-mill', 'okuma-1mm'), 'G1 X1 F5', 'F5', typed('200'))).toBe('storedFeed');
    expect(replace(calculator, 'G1 X1.', 'G1', typed('2'))).toBe('noNumber');
    expect(replace(calculator, 'N10 X1.', 'N10', typed('20'))).toBe('noNumber');
  });

  it('never writes a feed as the number of a stored feed', () => {
    expect(replace(onMachine('okuma-osp-mill', 'okuma-1mm'), 'G1 X1 F200', 'F200', typed('5'))).toBe('G1 X1 F5.');
    // 0.1 mm/min a step: 0.5 is five steps.
    expect(replace(onMachine('okuma-osp-mill', 'okuma-1um'), 'G1 X1 F200', 'F200', typed('0.5'))).toBe('G1 X1 F5.');
  });

  it('refuses a result in another unit than the word', () => {
    const view = viewOf('fanuc-lathe');
    expect(replace(view, 'S200', 'S200', typed('1500', { word: 'speed' }), state({ ...perRev, speedUnit: 'surface' }))).toBe('wrongMode');
    expect(replace(view, 'S200', 'S200', typed('150', { word: 'surface-speed' }), state({ ...perRev, speedUnit: 'surface' }))).toBe('S150');
    expect(replace(calculator, 'G1 F200', 'F200', typed('0.2', { word: 'feed-per-rev' }))).toBe('wrongMode');
  });

  it('writes the arithmetic of a word away', () => {
    expect(replace(viewOf('sinumerik'), 'G1 X=10*(2+3)', '10*(2+3)', typed('50'))).toBe('G1 X=50');
  });

  it('works in one line', () => {
    const sel: TextSelection = { startLine: 1, start: 0, endLine: 2, end: 2, text: 'X1\nX2' };
    expect(out(planReplace(source(calculator, 'X1', state(perMin)), sel, typed('1'), false))).toBe('severalLines');
  });
});

describe('the value in the program is the value on the tape', () => {
  const PROFILES = [
    'brother', 'fanuc-gcode', 'fanuc-lathe', 'haas', 'mazak', 'mazak-t', 'okuma-osp', 'okuma-osp-mill',
    'sinumerik', 'sinumerik-mill', 'heidenhain-klartext', 'heidenhain-iso', 'fagor-8065',
  ];

  it.each(PROFILES)('%s: every number setting, mm and inch, both feed units', (profile) => {
    const settings = [undefined, ...(profileOf(profile).machineParams?.numberInput?.presets.map((p) => p.id) ?? [])];
    const lines = profile.startsWith('heidenhain') ? ['L X+50 Y-5.5 F200'.replace(/^L/, profile === 'heidenhain-iso' ? 'G01' : 'L')] : ['G1 X50. Z-5. F200', 'G1 X50 Z-5 F200'];
    let wrote = 0;
    for (const id of settings) {
      const view = id === undefined ? viewOf(profile) : onMachine(profile, id);
      for (const units of ['mm', 'inch'] as const) {
        for (const feedUnit of ['per-minute', 'per-rev'] as const) {
          const after = state({ feedUnit, distance: 'absolute', units: { value: units, line: 1, assumed: false } });
          for (const line of lines) {
            for (const word of line.split(' ').slice(1)) {
              for (const value of ['12', '12.5', '-3.25', '0.001', '0', '5']) {
                const plan = planReplace(source(view, line, after), select(line, word), typed(value), false);
                if (!plan.ok) {
                  // `mmOrInch`: a feed after a change of the units, on a control with two codes for it.
                  const reasons = units === 'inch' && word.startsWith('F') ? ['notExact', 'needsMachine', 'inchFeed', 'mmOrInch'] : ['notExact', 'needsMachine'];
                  expect(reasons).toContain(plan.issue.reason);
                  continue;
                }
                wrote++;
                const back = readSelection(source(view, plan.text, after), { startLine: 1, start: plan.start, endLine: 1, end: plan.end, text: plan.text.slice(plan.start, plan.end) });
                const read = back.kind === 'values' ? back.values.map((v) => v.value) : [back.kind];
                expect([profile, id, line, plan.text, ...read]).toEqual([profile, id, line, plan.text, value]);
                // Nothing but the number has changed.
                expect(plan.text.slice(0, plan.start) + plan.text.slice(plan.end)).toBe(line.replace(word, word.replace(/[-+]?[\d.]+$/, '')));
              }
            }
          }
        }
      }
    }
    expect(wrote).toBeGreaterThan(40);
  });
});

describe('a plain number', () => {
  it('stands at the cursor, with a point where the machine counts steps', () => {
    expect(insert(calculator, 'G1 | Y1.', typed('12'))).toBe('G1 12 Y1.');
    expect(insert(isB, 'G1 | Y1.', typed('12'))).toBe('G1 12. Y1.');
    expect(insert(isB, 'G1 X|', typed('12'))).toBe('G1 X12.');
    expect(insert(isB, 'G1 X1. F|', typed('200'))).toBe('G1 X1. F200');
    expect(insert(isB, '#101=|', typed('12'))).toBe('#101=12');
    expect(insert(viewOf('heidenhain-klartext'), 'L X+|', typed('12.5'))).toBe('L X+12.5');
    expect(insert(viewOf('heidenhain-klartext'), 'L X-|', typed('12.5'))).toBe('notExact');
  });

  it('is refused where it needs its address, or would join another number', () => {
    expect(insert(onMachine('okuma-osp', 'okuma-1um'), 'G1 |', typed('12'))).toBe('needsAddress');
    expect(insert(calculator, 'G1 X10|', typed('12'))).toBe('needsAddress');
    expect(insert(calculator, 'G1 X1|0', typed('12'))).toBe('needsAddress');
    expect(insert(calculator, 'G|', typed('1'))).toBe('needsAddress');
    expect(insert(viewOf('okuma-osp'), 'G1 |', typed('12'))).toBe('needsMachine');
  });

  it('goes into a comment as it is', () => {
    expect(insert(isB, 'G1 X1. (DEPTH |)', typed('12'))).toBe('G1 X1. (DEPTH 12)');
    expect(insert(onMachine('okuma-osp', 'okuma-1um'), 'G1 (DEPTH |)', typed('12.5'))).toBe('G1 (DEPTH 12.5)');
  });

  it('goes over a selection that is no word', () => {
    expect(replace(isB, 'G1 (DEPTH ??) X1.', '??', typed('12'))).toBe('G1 (DEPTH 12) X1.');
  });

  it('waits for the state', () => {
    expect(insert(calculator, 'G1 |', typed('12'), null)).toBe('stateNotReady');
  });
});

describe('as a word', () => {
  const lathe = onMachine('fanuc-lathe', 'calculator');

  it.each<[string, InspectView, ModalQuantity, string, ModalState, string]>([
    ['Fanuc mill speed', calculator, 'speed', '3183', state(perMin), 'M3 S3183'],
    ['Fanuc mill feed', calculator, 'feed-per-min', '1273', state(perMin), 'M3 F1273'],
    ['lathe cutting speed', lathe, 'surface-speed', '180', state({ ...perRev, speedUnit: 'surface' }), 'M3 S180'],
    ['lathe feed', onMachine('fanuc-lathe', 'is-b'), 'feed-per-rev', '1', state(perRev), 'M3 F1.'],
    ['Okuma speed', onMachine('okuma-osp', 'okuma-1um'), 'speed', '1500', state({ ...perRev, speedUnit: 'rpm' }), 'M3 S1500'],
    ['Okuma mill feed', onMachine('okuma-osp-mill', 'okuma-1mm'), 'feed-per-min', '5', state(perMin), 'M3 F5.'],
    ['Klartext feed per tooth', viewOf('heidenhain-klartext'), 'feed-per-tooth', '0.1', state(perMin), 'L X+5 FZ0.1'],
    ['Klartext feed per rev', viewOf('heidenhain-klartext'), 'feed-per-rev', '0.2', state(perMin), 'L X+5 FU0.2'],
    ['Sinumerik', viewOf('sinumerik'), 'feed-per-rev', '0.2', state(perRev), 'M3 F0.2'],
  ])('%s', (_, view, word, value, after, expected) => {
    // A Klartext feed stands in a block that moves.
    const line = view.profile.grammar === 'klartext' ? 'L X+5|' : 'M3|';
    expect(insert(view, line, typed(value, { word }), after, true)).toBe(expected);
  });

  it('is refused when the state reads the word another way, or does not say', () => {
    const w = (quantity: ModalQuantity, after: ModalState, view = lathe, line = 'M3|') => insert(view, line, typed('100', { word: quantity }), after, true);
    expect(w('speed', state({ ...perRev, speedUnit: 'surface' }))).toBe('wrongMode');
    expect(w('surface-speed', state({ ...perRev, speedUnit: 'rpm' }))).toBe('wrongMode');
    expect(w('speed', state(perRev))).toBe('wrongMode');
    expect(w('feed-per-rev', state(perMin))).toBe('wrongMode');
    expect(w('feed-per-min', state({ units: MM }))).toBe('wrongMode');
    expect(w('speed', state({ ...perRev, speedUnit: 'rpm', block: { speedLimit: true } }), lathe, 'G50|')).toBe('wrongMode');
  });

  it('is refused for a row that stands for no word', () => {
    expect(insert(calculator, 'M3|', typed('100'), state(perMin), true)).toBe('noWord');
  });

  it('stands inside the block, and never in the middle of a word', () => {
    const speed = typed('3183', { word: 'speed' });
    expect(insert(calculator, 'G1 X1|0. Y5.', speed, state(perMin), true)).toBe('G1 X10. S3183 Y5.');
    expect(insert(calculator, '|N10 G1 X1.', speed, state(perMin), true)).toBe('N10 S3183 G1 X1.');
    expect(insert(viewOf('heidenhain-iso'), 'G01 X+5 *|', typed('200', { word: 'feed-per-min' }), state(perMin), true)).toBe('G01 X+5 F200 *');
  });
});

describe('Calculate Selection', () => {
  it.each([
    ['fanuc-gcode', 'calculator', 'G1 X12.5+3.2 Y1.', '12.5+3.2', 'G1 X15.7 Y1.'],
    ['fanuc-gcode', 'is-b', 'G1 X12.5+3.5', '12.5+3.5', 'G1 X16.'],
    ['fanuc-gcode', 'is-b', 'G1 X100+50', '100+50', 'G1 X150'],
    ['okuma-osp', 'okuma-1um', 'G1 X=1000+500', '1000+500', 'G1 X=1500'],
  ])('%s, %s: %s', (profile, id, line, part, expected) => {
    expect(calc(onMachine(profile, id), line, part)).toBe(expected);
  });

  it('works in Sinumerik, Klartext and a comment', () => {
    expect(calc(viewOf('sinumerik'), 'G1 X=10*(2+3)', '10*(2+3)')).toBe('G1 X=50');
    expect(calc(viewOf('heidenhain-klartext'), 'L X+12.5+3.2', '12.5+3.2')).toBe('L X+15.7');
    expect(calc(viewOf('heidenhain-klartext'), 'L X+12.5+3.2', '+12.5+3.2')).toBe('L X+15.7');
    expect(calc(isB, '(DEPTH 10/3 )', '10/3')).toBe('(DEPTH 3.333 )');
  });

  it.each([
    ['a word with its address', 'G1 X12.5+3.2', 'X12.5+3.2', 'notArithmetic'],
    ['a variable', '#102=#101+2', '#101+2', 'notArithmetic'],
    ['the number of a variable', '#102=#101+2', '101+2', 'notArithmetic'],
    ['a function', '#1=SIN[30]+2', 'SIN[30]+2', 'notArithmetic'],
    ['one number', 'G1 X12.5', '12.5', 'notArithmetic'],
    ['a part that binds to what is before it', '(10*2+3 )', '2+3', 'notArithmetic'],
    ['a part that binds to what is behind it', '(2+3*4 )', '2+3', 'notArithmetic'],
    ['a cut number', '(12+34 )', '12+3', 'notArithmetic'],
    ['a division by zero', '(1/0 )', '1/0', 'cannotCalculate'],
    ['a fraction of a tool', 'T5/2 M6', '5/2', 'notExact'],
    ['two code numbers', 'G1+1', '1+1', 'notArithmetic'],
  ])('refuses %s', (_, line, part, reason) => {
    expect(calc(calculator, line, part)).toBe(reason);
  });

  it('refuses a fraction of a step, and a result that is a stored feed', () => {
    expect(calc(isB, 'G1 X10/4', '10/4')).toBe('notExact');
    expect(calc(onMachine('okuma-osp-mill', 'okuma-1mm'), 'G1 F2+3', '2+3')).toBe('storedFeed');
  });

  it('refuses the argument of a control function', () => {
    expect(calc(viewOf('sinumerik'), 'R1=SIN(10+20)', '(10+20)')).toBe('notArithmetic');
  });
});

describe('the decimals', () => {
  it('rounds a result, by its own decimals first, and leaves a value from the program alone', () => {
    expect(roundedValue(typed('3.14159'), 'mm')).toBe('3.142');
    expect(roundedValue(typed('3.14159'), 'inch')).toBe('3.1416');
    expect(roundedValue(typed('3183.0989', { decimals: 0 }), 'mm')).toBe('3183');
    const program = { address: 'X', written: 'X1.23456', value: '1.23456', unit: 'mm', reading: 'as-written', step: null, diameter: false, incremental: false, line: 1, start: 0, end: 8 } as const;
    expect(roundedValue({ row: { value: '1.23456', source: { kind: 'document', docId: 'd', title: 'a', line: 1, linkId: null, program } }, rounding: ROUNDING }, 'mm')).toBe('1.23456');
  });
});
