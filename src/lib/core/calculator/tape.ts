// The tape of the calculator: its rows, their names, and what a name stands for
// (docs/planning/calculator.md, "The input line and the tape" and "Names on the tape"). Owner: Core.
//
// Pure functions over a `TapeState`; `src/lib/app/calculator.ts` holds the one tape of the app.

import { FORMULA_CONSTANTS, FORMULA_FUNCTIONS } from '$lib/core/templates/formula';
import { TAPE_LIMIT, type DecimalText, type TapeEntry, type TapeRow } from './types';

export interface TapeState {
  /** Oldest first, at most `TAPE_LIMIT`. */
  readonly rows: readonly TapeRow[];
  /** The id of the next row. Never goes back, also not on Clear. */
  readonly nextId: number;
  /** The number of the next result (`r1`, `r2`, …). Goes back to 1 on Clear only. */
  readonly nextResult: number;
}

export const EMPTY_TAPE: TapeState = { rows: [], nextId: 1, nextResult: 1 };

const RESERVED = new Set<string>([...FORMULA_FUNCTIONS, ...FORMULA_CONSTANTS]);

/**
 * The name of a value from the program: its address in lower case, without the characters a name
 * cannot have (`,R` is `r`). An address that would read as a result, a function or `pi` gets a `_`
 * at the end (`R1` is `r1_`). A name cannot start with a digit either and gets a `_` before it.
 */
export function tapeNameOf(address: string): string {
  const name = address.toLowerCase().replace(/[^a-z0-9_]/g, '');
  if (/^(?:\d|$)/.test(name)) return `_${name}`;
  return RESERVED.has(name) || /^r\d+$/.test(name) ? `${name}_` : name;
}

/** Adds rows in order. `added` has every new row, also when the tape is too short for all of them. */
export function addToTape(tape: TapeState, entries: readonly TapeEntry[]): { tape: TapeState; added: TapeRow[] } {
  let { nextId, nextResult } = tape;
  const added = entries.map((entry): TapeRow => {
    const id = nextId++;
    if (entry.type === 'note') return { ...entry, id };
    const program = entry.source.kind === 'document' ? entry.source.program : undefined;
    return { ...entry, id, name: program ? tapeNameOf(program.address) : `r${nextResult++}` };
  });
  return { tape: { rows: [...tape.rows, ...added].slice(-TAPE_LIMIT), nextId, nextResult }, added };
}

/** An empty tape whose names start at `r1` again. */
export function clearTape(tape: TapeState): TapeState {
  return { ...EMPTY_TAPE, nextId: tape.nextId };
}

/** What each name stands for: the last value under it. */
export function tapeNames(rows: readonly TapeRow[]): Map<string, DecimalText> {
  const names = new Map<string, DecimalText>();
  for (const row of rows) if (row.type === 'value') names.set(row.name, row.value);
  return names;
}
