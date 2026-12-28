// The open card: its units, what is typed in it, which field is the result, and what comes out
// (docs/planning/calculator.md, "Build plan of step 1"). Owner: Card form. The component draws this
// and holds nothing of its own, so the card survives a closed page and the tests need no DOM.
//
// What is kept, per card, for the run of the app:
//   - which field carries the result mark;
//   - what is typed, and the exact value behind the rounded text of a field that was the result. A field whose unit is not the same in mm and inch (mm and in, m/min and
//     ft/min) is kept once per unit system, so that a number typed as millimetres is never read as
//     inches after the units change. A field with one unit (rev/min, a count, degrees) is shared;
//   - the material picked. Its number follows the row of the materials table. A number typed over
//     it is no material any more, and a card that was never touched shows the last one picked.
//
// The unit switch is one for all cards. Nothing is calculated here: `solveCard` and `limitFlags`
// (core/calculator/cards.ts) do it, from what this file puts together.

import { derived, get, writable, type Readable } from 'svelte/store';
import { calculator } from '$lib/app/calculator';
import { calculatorContext } from '$lib/app/calculatorContext';
import { builtinCards, forUnits, limitFlags, solveCard } from '$lib/core/calculator/cards';
import { parseDecimal } from '$lib/core/calculator/decimal';
import { materials } from '$lib/stores/materials';
import type {
  CalcUnits,
  CalculatorContext,
  CalculatorService,
  CardDef,
  CardField,
  CardFormulas,
  CardInput,
  CardSession,
  CardSessionService,
  CardSet,
  DecimalText,
  FormulaSet,
  MaterialRow,
  MaterialsService,
  ModalQuantity,
} from '$lib/core/calculator/types';

// ---------------------------------------------------------------------------------------------
// Rules of a card that the form reads too
// ---------------------------------------------------------------------------------------------

/** The formulas for these units; undefined when the card has none for them. */
export function formulasFor(formulas: CardFormulas | undefined, units: CalcUnits): FormulaSet | undefined {
  if (formulas === undefined) return undefined;
  return 'any' in formulas ? formulas.any : formulas[units];
}

/** True for a field that can carry the result mark in these units. */
export function isSolvable(card: CardDef, field: CardField, units: CalcUnits): boolean {
  if (field.kind === 'material') return false;
  const set = formulasFor(card.solve, units);
  return set !== undefined && Object.prototype.hasOwnProperty.call(set, field.id);
}

/** True when the field is written in another unit in mm than in inch. */
function unitDiffers(field: CardField): boolean {
  return typeof field.unit === 'object' && field.unit.mm !== field.unit.inch;
}

/** Where the typed text of a field is kept. */
function slotOf(field: CardField, units: CalcUnits): string {
  return unitDiffers(field) ? `${field.id}@${units}` : field.id;
}

function forceText(row: MaterialRow): DecimalText {
  return parseDecimal(String(row.kc)) ?? '';
}

// ---------------------------------------------------------------------------------------------
// The service
// ---------------------------------------------------------------------------------------------

export interface CardSessionDeps {
  cards: CardSet;
  solve: typeof solveCard;
  flags: typeof limitFlags;
  context: Readable<CalculatorContext>;
  rounding: CalculatorService['rounding'];
  add: CalculatorService['add'];
  current: CalculatorService['current'];
  materials: Pick<MaterialsService, 'state' | 'last' | 'pick'>;
}

export interface CardFormService extends CardSessionService {
  /** The program at the cursor the card is calculated with: the limits, the efficiency, an assumed unit. */
  readonly context: Readable<CalculatorContext>;
}

interface CardMemory {
  result: string | null;
  /** By slot. A slot that is missing was never typed into and shows the card's default. */
  typed: Readonly<Record<string, string>>;
  /** By slot: the value behind a rounded text in `typed`, for a field that was the result before. */
  exact: Readonly<Record<string, DecimalText>>;
  /** By material field id: the row picked. */
  picked: Readonly<Record<string, string>>;
  /** The slots whose value came from the program with Use State at Cursor. */
  fromState: readonly string[];
}

interface State {
  open: string | null;
  choice: 'auto' | CalcUnits;
  memories: Readonly<Record<string, CardMemory>>;
}

/** `record` without `keys`. */
function without<T>(record: Readonly<Record<string, T>>, keys: readonly string[]): Record<string, T> {
  return Object.fromEntries(Object.entries(record).filter(([key]) => !keys.includes(key)));
}

export function createCardSession(deps: CardSessionDeps): CardFormService {
  const state = writable<State>({ open: null, choice: 'auto', memories: {} });
  const byId = new Map(deps.cards.cards.map((card) => [card.id, card]));

  const session: Readable<CardSession> = derived(
    [state, deps.context, deps.rounding, deps.materials.state, deps.materials.last],
    ([s, context, rounding, table, last]): CardSession => {
      const units = s.choice === 'auto' ? (context.units?.value ?? 'mm') : s.choice;
      const card = s.open === null ? undefined : byId.get(s.open);
      const memory = card === undefined ? undefined : s.memories[card.id];
      if (card === undefined || memory === undefined) {
        return {
          card: null,
          units,
          unitsChoice: s.choice,
          result: null,
          values: {},
          materials: {},
          solution: { values: {}, errors: {}, hidden: [] },
          flags: [],
        };
      }

      const values: Record<string, string> = {};
      const exact: Record<string, string> = {};
      const picked: Record<string, string> = {};
      for (const field of card.fields) {
        if (field.id === memory.result) continue;
        const slot = slotOf(field, units);
        const typed = memory.typed[slot];
        if (memory.exact[slot] !== undefined) exact[field.id] = memory.exact[slot];
        if (field.kind === 'material') {
          const chosen = memory.picked[field.id] ?? (typed === undefined ? last?.id : undefined);
          if (chosen !== undefined) {
            const row = table.rows.find((r) => r.id === chosen) ?? (table.loaded || last?.id !== chosen ? undefined : last);
            if (row) {
              values[field.id] = forceText(row);
              picked[field.id] = row.id;
              continue;
            }
            // Not in the table: not read yet, or the row is gone. The number stays either way.
            if (!table.loaded) picked[field.id] = chosen;
          }
        }
        values[field.id] = typed ?? forUnits(field.default, units) ?? '';
      }

      const input: CardInput = {
        units,
        result: memory.result,
        values: { ...values, ...exact },
        efficiency: context.limits.efficiency ?? null,
        rounding: rounding[units],
      };
      const solution = deps.solve(card, input);
      return {
        card,
        units,
        unitsChoice: s.choice,
        result: memory.result,
        values,
        materials: picked,
        solution,
        flags: deps.flags(card, input, solution, context.limits),
      };
    },
  );

  function change(cardId: string, edit: (memory: CardMemory) => CardMemory): void {
    state.update((s) => {
      const memory = s.memories[cardId];
      return memory ? { ...s, memories: { ...s.memories, [cardId]: edit(memory) } } : s;
    });
  }

  /** The open card and its field that may be typed into; undefined for the result field. */
  function inputField(fieldId: string): { now: CardSession; card: CardDef; field: CardField } | undefined {
    const now = get(session);
    const field = now.card?.fields.find((f) => f.id === fieldId);
    return now.card && field && field.id !== now.result ? { now, card: now.card, field } : undefined;
  }

  return {
    session,
    cards: deps.cards,
    context: deps.context,

    open(cardId) {
      const card = byId.get(cardId);
      if (!card) return;
      state.update((s) => ({
        ...s,
        open: cardId,
        memories: s.memories[cardId]
          ? s.memories
          : { ...s.memories, [cardId]: { result: card.result ?? null, typed: {}, exact: {}, picked: {}, fromState: [] } },
      }));
    },

    setValue(fieldId, text) {
      const at = inputField(fieldId);
      if (!at) return;
      change(at.card.id, (memory) => {
        const slot = slotOf(at.field, at.now.units);
        return {
          ...memory,
          typed: { ...memory.typed, [slot]: text },
          exact: without(memory.exact, [slot]),
          picked: without(memory.picked, [fieldId]),
          fromState: memory.fromState.filter((s) => s !== slot),
        };
      });
    },

    setMaterial(fieldId, row) {
      const at = inputField(fieldId);
      if (!at || at.field.kind !== 'material') return;
      deps.materials.pick(row.id);
      change(at.card.id, (memory) => ({
        ...memory,
        typed: { ...memory.typed, [slotOf(at.field, at.now.units)]: forceText(row) },
        picked: { ...memory.picked, [fieldId]: row.id },
      }));
    },

    setResult(fieldId) {
      const now = get(session);
      const { card } = now;
      const field = card?.fields.find((f) => f.id === fieldId);
      if (!card || !field || fieldId === now.result || !isSolvable(card, field, now.units)) return;
      const old = card.fields.find((f) => f.id === now.result);
      const solved = old ? now.solution.values[old.id] : undefined;
      change(card.id, (memory) => {
        // Without a value the old result gets back what was typed into it before it took the mark.
        if (!old || !solved) return { ...memory, result: fieldId };
        // It keeps what the form showed, and is calculated with what stood behind that: a torque
        // shown as 0.02 must not come back as a round 0.02. A field for a whole number takes no
        // other, so there the shown number is the value.
        const slot = slotOf(old, now.units);
        const exact = without(memory.exact, [slot]);
        if (old.kind !== 'integer') exact[slot] = solved.exact;
        // From here on it is a value the user has chosen, and no use at another block empties it.
        const fromState = memory.fromState.filter((s) => s !== slot);
        return { ...memory, result: fieldId, typed: { ...memory.typed, [slot]: solved.shown }, exact, fromState };
      });
    },

    setUnits(choice) {
      state.update((s) => ({ ...s, choice }));
    },

    fill(values: Partial<Record<ModalQuantity, DecimalText>>) {
      const now = get(session);
      const { card } = now;
      const none = { filled: [], emptied: [], otherUnits: [] };
      if (!card) return none;
      // With the switch set against the program, a value of the program fits only a field that has
      // the same unit in both: 200 mm/min must not arrive as 200 in/min.
      const program = get(deps.context).units?.value;
      const otherUnits = program !== undefined && program !== now.units;
      const filled: Record<string, string> = {};
      const ids: string[] = [];
      const skipped: string[] = [];
      for (const field of card.fields) {
        const value = field.state === undefined ? undefined : values[field.state];
        if (value === undefined || field.id === now.result || field.kind === 'material') continue;
        if (otherUnits && unitDiffers(field)) {
          skipped.push(field.id);
          continue;
        }
        filled[slotOf(field, now.units)] = value;
        ids.push(field.id);
      }
      if (ids.length === 0) return { ...none, otherUnits: skipped };
      // What another block left on the card goes, also from the slots of the other units: a speed of
      // this block beside a feed of that one is a pair no block has.
      const slots = Object.keys(filled);
      const memory = get(state).memories[card.id];
      const stale = memory.fromState.filter((slot) => !slots.includes(slot) && (memory.typed[slot] ?? '') !== '');
      // Said only of what the form shows: the slot of the other units was not on it.
      const emptied = card.fields.filter((field) => field.id !== now.result && stale.includes(slotOf(field, now.units)));
      change(card.id, (old) => ({
        ...old,
        typed: { ...old.typed, ...Object.fromEntries(stale.map((slot) => [slot, ''])), ...filled },
        exact: without(old.exact, [...stale, ...slots]),
        fromState: slots,
      }));
      return { filled: ids, emptied: emptied.map((field) => field.id), otherUnits: skipped };
    },

    keep(id, once = false) {
      const now = get(session);
      const { card } = now;
      if (!card) return null;
      const member =
        id === now.result
          ? card.fields.find((f) => f.id === id)
          : now.solution.hidden.includes(id)
            ? undefined
            : card.outputs?.find((o) => o.id === id);
      const solved = member ? now.solution.values[id] : undefined;
      if (!member || !solved) return null;
      const decimals = forUnits(member.decimals, now.units);
      const unit = forUnits(member.unit, now.units) ?? null;
      const current = once ? get(deps.current) : null;
      const from = current?.source;
      if (current && from?.kind === 'card' && from.cardId === card.id && from.label === member.label && current.value === solved.exact && current.unit === unit) {
        return current;
      }
      const [row] = deps.add([
        {
          type: 'value',
          value: solved.exact,
          unit,
          source: { kind: 'card', cardId: card.id, title: card.title, label: member.label },
          ...(decimals === undefined ? {} : { decimals }),
          ...(member.word === undefined ? {} : { word: member.word }),
        },
      ]);
      return row?.type === 'value' ? row : null;
    },
  };
}

export const calculatorCards: CardFormService = createCardSession({
  cards: builtinCards(),
  solve: solveCard,
  flags: limitFlags,
  context: calculatorContext.context,
  rounding: calculator.rounding,
  add: (entries) => calculator.add(entries),
  current: calculator.current,
  materials,
});
