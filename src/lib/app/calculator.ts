// The input line and the tape: one of each for the whole app, kept for the run of the app
// (docs/planning/calculator.md, "Build plan of step 1"). Owner: Core.

import { derived, get, writable } from 'svelte/store';
import { evaluateLine } from '$lib/core/calculator/line';
import { EMPTY_TAPE, addToTape, clearTape, tapeNames, type TapeState } from '$lib/core/calculator/tape';
import { DEFAULT_ROUNDING, type CalcIssue, type CalculatorService, type TapeEntry, type TapeRow, type TapeValueRow } from '$lib/core/calculator/types';

const MAX_ROUNDING = 6;

export function createCalculatorService(): CalculatorService {
  /** The tape and the picked row in one store, so that nobody sees the one without the other. */
  const state = writable<{ tape: TapeState; picked: number | null }>({ tape: EMPTY_TAPE, picked: null });
  const input = writable('');
  const error = writable<CalcIssue | null>(null);
  const rounding = writable(DEFAULT_ROUNDING);

  const tape = derived(state, ($state) => $state.tape.rows);
  const current = derived(state, ({ tape: { rows }, picked }): TapeValueRow | null => {
    const values = rows.filter((row) => row.type === 'value');
    return values.find((row) => row.id === picked) ?? values.at(-1) ?? null;
  });

  function add(entries: readonly TapeEntry[]): TapeRow[] {
    const before = get(state);
    const result = addToTape(before.tape, entries);
    const newValue = result.added.some((row) => row.type === 'value');
    state.set({ tape: result.tape, picked: newValue ? null : before.picked });
    return result.added;
  }

  return {
    tape,
    input: { subscribe: input.subscribe },
    setInput(text) {
      input.set(text);
      error.set(null);
    },
    error: { subscribe: error.subscribe },
    enter() {
      const text = get(input).trim();
      const result = evaluateLine(text, tapeNames(get(tape)));
      if (!result.ok) {
        error.set(result.issue);
        return null;
      }
      const [row] = add([{ type: 'value', value: result.value, unit: null, source: { kind: 'typed', text } }]);
      input.set('');
      error.set(null);
      return row as TapeValueRow;
    },
    add,
    current,
    select(id) {
      const { tape: held } = get(state);
      if (id !== null && !held.rows.some((row) => row.type === 'value' && row.id === id)) return;
      state.set({ tape: held, picked: id });
    },
    clear() {
      state.update(({ tape: held }) => ({ tape: clearTape(held), picked: null }));
    },
    rounding: { subscribe: rounding.subscribe },
    setRounding(units, decimals) {
      if (!Number.isInteger(decimals) || decimals < 0 || decimals > MAX_ROUNDING) return;
      rounding.update((held) => ({ ...held, [units]: decimals }));
    },
  };
}

export const calculator: CalculatorService = createCalculatorService();
