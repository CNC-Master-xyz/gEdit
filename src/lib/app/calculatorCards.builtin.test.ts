// The card form's service with the real solver and the built-in cards (the unit tests of the
// service use a fake solver and cards of their own). Every card is opened in mm and in inch, its
// inputs are filled, and the result mark is moved to every field that can carry it: the value
// that comes out there must be the one that was typed there before.
import { get, readable, writable } from 'svelte/store';
import { describe, expect, it } from 'vitest';
import { STEEL } from '$lib/components/calculator/cardFakes';
import { builtinCards, limitFlags, solveCard } from '$lib/core/calculator/cards';
import { DEFAULT_ROUNDING, EMPTY_CONTEXT } from '$lib/core/calculator/types';
import type { CalcUnits, CardDef, CardField, MaterialRow, MaterialsState, TapeRow } from '$lib/core/calculator/types';
import { formulaRefs } from '$lib/core/templates/formula';
import { createCardSession, formulasFor, isSolvable } from './calculatorCards';

const SET = builtinCards();
const UNITS: CalcUnits[] = ['mm', 'inch'];
/** What is typed into the fields without a default, in the order of the card. */
const TYPED = ['40', '12', '7', '5', '3', '2'];

function session() {
  const table = writable<MaterialsState>({ loaded: true, rows: [STEEL], problems: [], blocked: null });
  let id = 0;
  return createCardSession({
    cards: SET,
    solve: solveCard,
    flags: limitFlags,
    context: readable(EMPTY_CONTEXT),
    rounding: writable(DEFAULT_ROUNDING),
    add: (entries) =>
      entries.map((entry): TapeRow => {
        id += 1;
        return entry.type === 'value' ? { ...entry, id, name: `r${id}` } : { ...entry, id };
      }),
    current: readable(null),
    materials: { state: table, last: writable<MaterialRow | null>(null), pick: () => undefined },
  });
}

/** The fields the formula of `target` reads; every field for a card that has outputs only. */
function inputsOf(card: CardDef, units: CalcUnits, target: string | null): CardField[] {
  const formula = target ? formulasFor(card.solve, units)?.[target] : undefined;
  if (!formula) return card.fields.filter((field) => field.id !== target);
  const read = new Set(formulaRefs(formula));
  return card.fields.filter((field) => read.has(field.id));
}

function within(field: CardField, text: string): string {
  let value = Number(text);
  if (field.max !== undefined && value > field.max) value = field.max;
  if (field.min !== undefined && value < field.min) value = field.min;
  return String(value);
}

/** Opens the card in these units and fills the inputs of its result; answers what was typed, by field id. */
function filled(card: CardDef, units: CalcUnits) {
  const service = session();
  service.open(card.id);
  service.setUnits(units);
  const typed: Record<string, string> = {};
  let next = 0;
  for (const field of inputsOf(card, units, card.result ?? null)) {
    if (field.kind === 'material') {
      service.setMaterial(field.id, STEEL);
      continue;
    }
    const shown = get(service.session).values[field.id];
    const text = shown ? shown : within(field, TYPED[next++ % TYPED.length]);
    service.setValue(field.id, text);
    typed[field.id] = text;
  }
  return { service, typed, now: () => get(service.session) };
}

describe('the built-in cards in the card form', () => {
  it('are all read without a problem', () => {
    expect(SET.problems).toEqual([]);
    expect(SET.cards.length).toBeGreaterThanOrEqual(17);
  });

  for (const card of SET.cards) {
    for (const units of UNITS) {
      const formulas = formulasFor(card.solve, units) ?? formulasFor(card.compute, units);
      if (!formulas) continue;

      it(`${card.id} (${units}): the result and the outputs have a value once the inputs are typed`, () => {
        const { now } = filled(card, units);
        const { solution, result } = now();
        expect(solution.errors).toEqual({});
        if (result) expect(solution.values[result]?.shown).toMatch(/\d/);
        else expect(Object.keys(solution.values).length).toBeGreaterThan(0);
      });

      for (const field of card.fields) {
        if (field.id === card.result || field.kind === 'integer' || !isSolvable(card, field, units)) continue;

        it(`${card.id} (${units}): with the mark on ${field.id}, it comes back as typed`, () => {
          const { service, typed, now } = filled(card, units);
          expect(typed[field.id], 'an input of the card\'s own result').toBeDefined();
          service.setResult(field.id);
          const after = now();
          expect(after.result).toBe(field.id);
          expect(after.solution.errors).toEqual({});
          const back = Number(after.solution.values[field.id]?.shown);
          const was = Number(typed[field.id]);
          // The old result went back in rounded, so the way back is close and not exact.
          expect(Math.abs(back - was)).toBeLessThanOrEqual(Math.abs(was) * 0.05 + 1e-9);
        });
      }
    }
  }
});
