import { describe, expect, it } from 'vitest';
import { EMPTY_TAPE, addToTape, clearTape, tapeNameOf, tapeNames, type TapeState } from './tape';
import { TAPE_LIMIT, type ProgramValue, type TapeEntry } from './types';

const result = (value: string): TapeEntry => ({ type: 'value', value, unit: null, source: { kind: 'typed', text: value } });

function word(address: string, value: string): TapeEntry {
  const program: ProgramValue = {
    address, written: `${address}${value}`, value, unit: null, reading: 'as-written', step: null, diameter: false, incremental: false, line: 3, start: 0, end: 4,
  };
  return { type: 'value', value, unit: null, source: { kind: 'document', docId: 'd1', title: 'O1', line: 3, linkId: 'l1', program } };
}

const note: TapeEntry = {
  type: 'note', written: 'X#101', issue: { reason: 'variable', params: { word: 'X#101' } },
  source: { kind: 'document', docId: 'd1', title: 'O1', line: 4, linkId: null },
};

const namesOf = (tape: TapeState): (string | null)[] => tape.rows.map((row) => (row.type === 'value' ? row.name : null));

describe('tapeNameOf', () => {
  it('is the address in lower case, without what a name cannot have', () => {
    expect(['X', 'Q200', ',R', 'DR+', 'S2', 'TOOL_1'].map(tapeNameOf)).toEqual(['x', 'q200', 'r', 'dr', 's2', 'tool_1']);
  });
  it('never reads as a result, a function or pi', () => {
    expect(['R1', 'R', 'SIN', 'PI', 'ABS'].map(tapeNameOf)).toEqual(['r1_', 'r', 'sin_', 'pi_', 'abs_']);
  });
  it('is a name also where the address could not start one', () => {
    expect(['1X', '#'].map(tapeNameOf)).toEqual(['_1x', '_']);
  });
});

describe('the tape', () => {
  it('numbers results, names values from the program, and gives a note an id only', () => {
    const { tape, added } = addToTape(EMPTY_TAPE, [result('1'), word('X', '50'), note, result('2')]);
    expect(namesOf(tape)).toEqual(['r1', 'x', null, 'r2']);
    expect(tape.rows.map((row) => row.id)).toEqual([1, 2, 3, 4]);
    expect(added).toEqual(tape.rows);
    expect(added[2]).not.toHaveProperty('name');
  });

  it('lets a name stand for its last value', () => {
    const { tape } = addToTape(EMPTY_TAPE, [word('X', '50'), result('7'), word('X', '60')]);
    expect(Object.fromEntries(tapeNames(tape.rows))).toEqual({ x: '60', r1: '7' });
  });

  it('drops the oldest rows above the limit, and does not use their names again', () => {
    const full = addToTape(EMPTY_TAPE, [word('X', '50'), ...Array.from({ length: TAPE_LIMIT }, (_, i) => result(String(i)))]).tape;
    expect(full.rows).toHaveLength(TAPE_LIMIT);
    expect(tapeNames(full.rows).has('x')).toBe(false);
    const { tape, added } = addToTape(full, [result('9')]);
    expect(tape.rows).toHaveLength(TAPE_LIMIT);
    expect(tapeNames(tape.rows).has('r1')).toBe(false);
    expect(added[0]).toMatchObject({ name: `r${TAPE_LIMIT + 1}` });
  });

  it('answers every row that was added, also the ones it has no room for', () => {
    const { tape, added } = addToTape(EMPTY_TAPE, Array.from({ length: TAPE_LIMIT + 2 }, () => result('1')));
    expect([tape.rows.length, added.length]).toEqual([TAPE_LIMIT, TAPE_LIMIT + 2]);
  });

  it('starts at r1 again after Clear, with new ids', () => {
    const cleared = clearTape(addToTape(EMPTY_TAPE, [result('1'), result('2')]).tape);
    expect(cleared.rows).toEqual([]);
    expect(addToTape(cleared, [result('3')]).added[0]).toMatchObject({ id: 3, name: 'r1' });
  });
});
