import { get } from 'svelte/store';
import { beforeEach, describe, expect, it } from 'vitest';
import type { CalculatorService, TapeEntry, TapeRow } from '$lib/core/calculator/types';
import { createCalculatorService } from './calculator';

const card = (value: string): TapeEntry => ({ type: 'value', value, unit: 'mm', source: { kind: 'card', cardId: 'c', title: 'Card', label: 'Field' } });
const note: TapeEntry = {
  type: 'note', written: 'X#1', issue: { reason: 'variable', params: { word: 'X#1' } },
  source: { kind: 'document', docId: 'd1', title: 'O1', line: 1, linkId: null },
};

let calc: CalculatorService;
beforeEach(() => {
  calc = createCalculatorService();
});

function type(text: string): ReturnType<CalculatorService['enter']> {
  calc.setInput(text);
  return calc.enter();
}

describe('the input line', () => {
  it('puts a result on the tape and empties the line', () => {
    expect(type(' 0.1 + 0.2 ')).toEqual({ type: 'value', id: 1, name: 'r1', value: '0.3', unit: null, source: { kind: 'typed', text: '0.1 + 0.2' } });
    expect(get(calc.input)).toBe('');
    expect(get(calc.tape)).toHaveLength(1);
  });

  it('reads the names of the tape', () => {
    type('5');
    expect(type('R1 * 2')?.value).toBe('10');
    expect(type('r1 + r2')?.value).toBe('15');
  });

  it('keeps the line and the tape on an error, until the line is changed', () => {
    expect(type('1 / 0')).toBeNull();
    expect(get(calc.error)?.reason).toBe('divisionByZero');
    expect(get(calc.input)).toBe('1 / 0');
    expect(get(calc.tape)).toEqual([]);
    calc.setInput('1 / 2');
    expect(get(calc.error)).toBeNull();
    expect(calc.enter()?.name).toBe('r1');
  });

  it('refuses an empty line', () => {
    expect(type('  ')).toBeNull();
    expect(get(calc.error)?.reason).toBe('empty');
  });
});

describe('the current row', () => {
  it('is the last value row, else the one that was picked', () => {
    expect(get(calc.current)).toBeNull();
    calc.add([card('1'), card('2'), note]);
    expect(get(calc.current)?.value).toBe('2');
    calc.select(1);
    expect(get(calc.current)?.value).toBe('1');
    calc.select(null);
    expect(get(calc.current)?.value).toBe('2');
  });

  it('cannot be a note or a row that is not there', () => {
    calc.add([card('1'), card('2'), note]);
    calc.select(1);
    calc.select(3);
    calc.select(99);
    expect(get(calc.current)?.id).toBe(1);
  });

  it('goes to a new value, but not to a note', () => {
    calc.add([card('1'), card('2')]);
    calc.select(1);
    calc.add([note]);
    expect(get(calc.current)?.id).toBe(1);
    calc.add([card('4')]);
    expect(get(calc.current)?.value).toBe('4');
  });

  it('is never seen beside a tape it is not on', () => {
    const seen: [readonly TapeRow[], number | undefined][] = [];
    calc.add([card('1'), card('2')]);
    calc.select(1);
    const stop = calc.current.subscribe((row) => seen.push([get(calc.tape), row?.id]));
    calc.add([card('3')]);
    calc.clear();
    stop();
    expect(seen.map(([rows, id]) => [rows.length, id])).toEqual([[2, 1], [3, 3], [0, undefined]]);
  });
});

describe('Clear and the rounding', () => {
  it('empties the tape, starts the names again and keeps the line', () => {
    type('5');
    calc.setInput('r1 + 1');
    calc.clear();
    expect(get(calc.tape)).toEqual([]);
    expect(get(calc.input)).toBe('r1 + 1');
    expect(calc.enter()).toBeNull();
    expect(get(calc.error)).toEqual({ reason: 'unknownName', params: { name: 'r1' } });
    expect(type('7')).toMatchObject({ id: 2, name: 'r1' });
  });

  it('takes whole decimals from 0 to 6, for each unit system', () => {
    expect(get(calc.rounding)).toEqual({ mm: 3, inch: 4 });
    calc.setRounding('mm', 0);
    calc.setRounding('inch', 6);
    for (const bad of [-1, 7, 1.5, Number.NaN]) calc.setRounding('mm', bad);
    expect(get(calc.rounding)).toEqual({ mm: 0, inch: 6 });
    expect(get(createCalculatorService().rounding)).toEqual({ mm: 3, inch: 4 });
  });
});
