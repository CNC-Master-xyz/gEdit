// For the tests of the card form only: a few small cards, and a card session over fakes. The solver
// and the limit flags here are short stand-ins for those of core/calculator/cards.ts, over the same
// formula evaluator.

import { writable } from 'svelte/store';
import { createCardSession } from '$lib/app/calculatorCards';
import { forUnits } from '$lib/core/calculator/cards';
import { compareDecimal, parseDecimal, roundDecimal } from '$lib/core/calculator/decimal';
import { evaluateFormula, parseFormula } from '$lib/core/templates/formula';
import {
  DEFAULT_ROUNDING,
  EMPTY_CONTEXT,
  type CalculatorContext,
  type CardDef,
  type CardInput,
  type CardSolution,
  type LimitFlag,
  type MachineLimitValues,
  type MaterialRow,
  type MaterialsState,
  type TapeEntry,
  type TapeRow,
  type TapeValueRow,
} from '$lib/core/calculator/types';

export const SPEED: CardDef = {
  id: 'spindle-speed',
  title: 'Spindle speed',
  group: 'cutting',
  note: 'From the cutting speed and the diameter.',
  fields: [
    { id: 'vc', label: 'Cutting speed', unit: { mm: 'm/min', inch: 'ft/min' }, state: 'surface-speed', word: 'surface-speed' },
    { id: 'd', label: 'Diameter', unit: { mm: 'mm', inch: 'in' }, help: 'Of the tool or the part.' },
    { id: 'n', label: 'Spindle speed', unit: 'rev/min', decimals: 0, state: 'speed', word: 'speed', limit: 'spindle-speed' },
  ],
  result: 'n',
  solve: {
    mm: { n: 'vc * 1000 / (pi * d)', vc: 'pi * d * n / 1000', d: 'vc * 1000 / (pi * n)' },
    inch: { n: 'vc * 12 / (pi * d)', vc: 'pi * d * n / 12', d: 'vc * 12 / (pi * n)' },
  },
};

export const POWER: CardDef = {
  id: 'power-turning',
  title: 'Power in turning',
  group: 'power',
  estimate: true,
  fields: [
    { id: 'kc', label: 'Material', kind: 'material', unit: 'N/mm²' },
    { id: 'a', label: 'Chip area', unit: 'mm²', default: '2' },
    { id: 'vc', label: 'Cutting speed', unit: { mm: 'm/min', inch: 'ft/min' } },
  ],
  outputs: [
    { id: 'p', label: 'Cutting power', unit: 'kW', decimals: 1, atTool: true, limit: 'spindle-power' },
    { id: 'ps', label: 'Power at the spindle', unit: 'kW', decimals: 1, limit: 'spindle-power' },
    { id: 'hp', label: 'Cutting power in hp', unit: 'hp', decimals: 1 },
  ],
  compute: {
    mm: { p: 'a * vc * kc / 60000', ps: 'a * vc * kc / 60000 / eff' },
    inch: { p: 'a * vc * kc / 60000', ps: 'a * vc * kc / 60000 / eff', hp: 'a * vc * kc / 44742' },
  },
};

/** Formulas for mm only. */
export const METRIC_ONLY: CardDef = {
  id: 'dwell',
  title: 'Dwell',
  group: 'units',
  fields: [
    { id: 'rev', label: 'Revolutions', kind: 'integer' },
    { id: 's', label: 'Seconds' },
  ],
  result: 's',
  solve: { mm: { s: 'rev / 10' } },
};

export function fakeSolve(card: CardDef, input: CardInput): CardSolution {
  const solution: CardSolution = { values: {}, errors: {}, hidden: [] };
  const read: Record<string, string> = {};
  for (const [id, typed] of Object.entries(input.values)) {
    const value = typed.trim() === '' ? '' : parseDecimal(typed);
    if (value === null) solution.errors[id] = { reason: 'notANumber', params: { param: id } };
    read[id] = value ?? '';
  }
  if (input.efficiency !== null) read.eff = input.efficiency;
  const setOf = (formulas: CardDef['solve']) =>
    formulas === undefined ? undefined : 'any' in formulas ? formulas.any : formulas[input.units];
  const run = (id: string, formula: string, decimals: number): void => {
    const parsed = parseFormula(formula);
    if ('error' in parsed) throw new Error(parsed.error);
    const result = evaluateFormula(parsed, (name) => read[name]);
    if (result.ok) {
      solution.values[id] = { exact: result.value, shown: roundDecimal(result.value, decimals) };
      read[id] = result.value;
    } else if (result.reason === 'divisionByZero') solution.errors[id] = { reason: 'divisionByZero' };
  };
  if (input.result !== null) {
    delete read[input.result];
    const field = card.fields.find((f) => f.id === input.result);
    const formula = setOf(card.solve)?.[input.result];
    if (formula === undefined) solution.errors[input.result] = { reason: 'noFormula' };
    else run(input.result, formula, forUnits(field?.decimals, input.units) ?? input.rounding);
  }
  for (const output of card.outputs ?? []) {
    const formula = setOf(card.compute)?.[output.id];
    if (formula === undefined || (/\beff\b/.test(formula) && input.efficiency === null)) solution.hidden.push(output.id);
    else run(output.id, formula, forUnits(output.decimals, input.units) ?? input.rounding);
  }
  return solution;
}

export function fakeFlags(card: CardDef, input: CardInput, solution: CardSolution, limits: MachineLimitValues): LimitFlag[] {
  return [...card.fields, ...(card.outputs ?? [])].flatMap((member) => {
    const max = member.limit === undefined ? undefined : limits[member.limit];
    const value = solution.values[member.id]?.exact ?? parseDecimal(input.values[member.id] ?? '') ?? undefined;
    return member.limit !== undefined && max !== undefined && value !== undefined && compareDecimal(value, max) > 0
      ? [{ id: member.id, limit: member.limit, max }]
      : [];
  });
}

export const STEEL: MaterialRow = { id: 'steel', name: 'Steel', group: 'P', kc: 1800 };
export const ALU: MaterialRow = { id: 'alu', name: 'Aluminium', group: 'N', kc: 700 };

/** A card session over stores the test sets. */
export function fakeCards(cards: CardDef[] = [SPEED, POWER, METRIC_ONLY]) {
  const context = writable<CalculatorContext>(EMPTY_CONTEXT);
  const rounding = writable(DEFAULT_ROUNDING);
  const table = writable<MaterialsState>({ loaded: true, rows: [ALU, STEEL], problems: [], blocked: null });
  const last = writable<MaterialRow | null>(null);
  const added: TapeEntry[] = [];
  const current = writable<TapeValueRow | null>(null);
  const picks: string[] = [];
  const service = createCardSession({
    cards: { cards, problems: [] },
    solve: fakeSolve,
    flags: fakeFlags,
    context: { subscribe: context.subscribe },
    rounding,
    add: (entries) =>
      entries.map((entry): TapeRow => {
        added.push(entry);
        if (entry.type !== 'value') return { ...entry, id: added.length };
        const row: TapeValueRow = { ...entry, id: added.length, name: `r${added.length}` };
        current.set(row);
        return row;
      }),
    current,
    materials: {
      state: table,
      last,
      pick: (id) => {
        picks.push(id);
        let rows: readonly MaterialRow[] = [];
        table.subscribe((s) => (rows = s.rows))();
        last.set(rows.find((row) => row.id === id) ?? null);
      },
    },
  });
  /** The context with these members over the empty one; a program is open. */
  const program = (over: Partial<CalculatorContext>): void =>
    context.set({ ...EMPTY_CONTEXT, docId: 'd1', title: 'part.nc', isProgram: true, ...over });
  return { service, context, rounding, table, last, added, current, picks, program };
}
