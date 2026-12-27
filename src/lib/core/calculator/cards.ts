// Card files: reading, checking and solving (docs/planning/calculator.md, "Build plan of step 1").
// Owner: Core.
//
// A card file is data: fields, and one formula per value that can be calculated. `loadCard` checks
// a file once, when it is read; `solveCard` calculates what the form shows. gEdit turns no formula
// round and solves nothing by trial, so a direction without a formula does not exist.

import { FORMULA_CONSTANTS, FORMULA_FUNCTIONS, evaluateFormula, parseFormula } from '$lib/core/templates/formula';
import { compareDecimal, parseDecimal, roundDecimal } from './decimal';
import { keepable } from './line';
import { MIN_KC } from './materials';
import {
  CARD_FORMAT_VERSION,
  CARD_GROUPS,
  CARD_LIMITS,
  EFFICIENCY_NAME,
  MODAL_QUANTITIES,
  type CalcIssue,
  type CalcUnits,
  type CardDef,
  type CardField,
  type CardFormulas,
  type CardInput,
  type CardLimit,
  type CardProblem,
  type CardSet,
  type CardSolution,
  type DecimalText,
  type LimitFlag,
  type MachineLimitValues,
  type PerUnits,
  type SolvedValue,
} from './types';

/** The text or number of a `PerUnits` member for these units. */
export function forUnits<T extends string | number>(value: PerUnits<T> | undefined, units: CalcUnits): T | undefined {
  return typeof value === 'object' ? value[units] : value;
}

// ---------------------------------------------------------------------------------------------
// Reading a file
// ---------------------------------------------------------------------------------------------

const CARD_ID = /^[a-z0-9][a-z0-9-]{0,63}$/;
const VALUE_ID = /^[a-z][a-z0-9_]{0,31}$/;
const RESERVED = new Set<string>([...FORMULA_FUNCTIONS, ...FORMULA_CONSTANTS, EFFICIENCY_NAME]);
const UNITS: readonly CalcUnits[] = ['mm', 'inch'];
const FIELD_KINDS = ['number', 'integer', 'material'] as const;
/** As the calculator's own rounding. */
const MAX_DECIMALS = 6;

const CARD_MEMBERS = ['$version', 'id', 'title', 'group', 'order', 'note', 'estimate', 'fields', 'result', 'solve', 'outputs', 'compute'];
const OUTPUT_MEMBERS = ['id', 'label', 'unit', 'decimals', 'word', 'limit', 'atTool'];
const FIELD_MEMBERS = [...OUTPUT_MEMBERS, 'kind', 'default', 'min', 'max', 'help', 'state'];

/** The units each limit of the machine is given in. A value is compared as it is, so it has to be in the same one. */
const LIMIT_UNITS: Readonly<Record<CardLimit, string>> = { 'spindle-speed': 'rev/min', 'spindle-power': 'kW', 'spindle-torque': 'Nm' };

type Json = Record<string, unknown>;

function isRecord(value: unknown): value is Json {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** An own member: `constructor` is an id a file may use, and never what an object inherits. */
function own<T>(from: Readonly<Record<string, T>>, key: string): T | undefined {
  return Object.prototype.hasOwnProperty.call(from, key) ? from[key] : undefined;
}

function isText(value: unknown): value is string {
  return typeof value === 'string' && value.trim() !== '';
}

function isDecimals(value: unknown): value is number {
  return typeof value === 'number' && Number.isInteger(value) && value >= 0 && value <= MAX_DECIMALS;
}

/** A bound of a file as decimal text; null for a number that has no plain text (`1e30`). */
function boundText(bound: number): DecimalText | null {
  return parseDecimal(String(bound));
}

class CardReader {
  readonly problems: CardProblem[] = [];

  constructor(private readonly file: string) {}

  report(path: string, message: string): void {
    this.problems.push({ file: this.file, path, message });
  }

  private members(raw: Json, known: readonly string[], path: string): void {
    for (const key of Object.keys(raw)) {
      if (!known.includes(key)) this.report(path === '' ? key : `${path}.${key}`, 'is not a member a card file has');
    }
  }

  private text(raw: Json, key: string, path: string): void {
    if (!isText(raw[key])) this.report(path, 'has to be a text');
  }

  private optional(raw: Json, key: string, path: string, ok: (value: unknown) => boolean, message: string): void {
    if (raw[key] !== undefined && !ok(raw[key])) this.report(`${path}${key}`, message);
  }

  private perUnits(raw: Json, key: string, path: string, ok: (value: unknown) => boolean, message: string): void {
    const value = raw[key];
    if (value === undefined) return;
    const at = `${path}.${key}`;
    if (!isRecord(value)) {
      if (!ok(value)) this.report(at, message);
      return;
    }
    this.members(value, UNITS, at);
    for (const units of UNITS) if (!ok(value[units])) this.report(`${at}.${units}`, message);
  }

  card(raw: unknown): void {
    if (!isRecord(raw)) return this.report('', 'a card has to be an object');
    this.members(raw, CARD_MEMBERS, '');
    this.optional(raw, '$version', '', (v) => v === CARD_FORMAT_VERSION, `has to be ${CARD_FORMAT_VERSION}`);
    if (typeof raw.id !== 'string' || !CARD_ID.test(raw.id)) this.report('id', 'has to be small letters, digits and hyphens');
    this.text(raw, 'title', 'title');
    if (!(CARD_GROUPS as readonly unknown[]).includes(raw.group)) this.report('group', `has to be one of ${CARD_GROUPS.join(', ')}`);
    this.optional(raw, 'order', '', (v) => typeof v === 'number' && Number.isFinite(v), 'has to be a number');
    this.optional(raw, 'note', '', isText, 'has to be a text');
    this.optional(raw, 'estimate', '', (v) => v === true, 'can only be true');

    const ids = new Set<string>();
    const fields = this.values(raw.fields, 'fields', ids);
    const outputs = raw.outputs === undefined ? new Map<string, Json>() : this.values(raw.outputs, 'outputs', ids);
    if (Array.isArray(raw.fields) && raw.fields.length === 0) this.report('fields', 'a card needs a field');

    const solvable = new Set([...fields].filter(([, field]) => field.kind !== 'material').map(([id]) => id));
    const names = new Set(fields.keys());
    const solved = this.formulas(raw.solve, 'solve', solvable, names, 'is no field that can be the result');
    const computed = this.formulas(raw.compute, 'compute', new Set(outputs.keys()), new Set([...names, EFFICIENCY_NAME]), 'is no output of this card');

    if (raw.result !== undefined) {
      if (typeof raw.result !== 'string' || !fields.has(raw.result)) this.report('result', 'is no field of this card');
      else if (!solved.has(raw.result)) this.report('result', 'has no formula');
    } else if (raw.solve !== undefined) {
      this.report('result', 'a card with "solve" has to name its result');
    } else if (outputs.size === 0) {
      this.report('', 'a card needs a result or an output');
    }
    for (const id of outputs.keys()) if (!computed.has(id)) this.report(`compute.${id}`, 'the output has no formula');
  }

  /** Reads `fields` or `outputs`; answers the ones with a usable id. */
  private values(raw: unknown, member: 'fields' | 'outputs', ids: Set<string>): Map<string, Json> {
    const found = new Map<string, Json>();
    if (!Array.isArray(raw)) {
      this.report(member, 'has to be a list');
      return found;
    }
    raw.forEach((item: unknown, index) => {
      const path = `${member}[${index}]`;
      if (!isRecord(item)) return this.report(path, 'has to be an object');
      this.members(item, member === 'fields' ? FIELD_MEMBERS : OUTPUT_MEMBERS, path);
      const { id } = item;
      if (typeof id !== 'string' || !VALUE_ID.test(id)) this.report(`${path}.id`, 'has to start with a small letter and hold small letters, digits and _ only');
      else if (RESERVED.has(id)) this.report(`${path}.id`, `"${id}" is a word of the formulas`);
      else if (ids.has(id)) this.report(`${path}.id`, `the id "${id}" is used twice`);
      else {
        ids.add(id);
        found.set(id, item);
      }
      this.value(item, path);
      if (member === 'fields') this.field(item, path);
    });
    return found;
  }

  /** What a field and an output have in common. */
  private value(raw: Json, path: string): void {
    this.text(raw, 'label', `${path}.label`);
    this.perUnits(raw, 'unit', path, isText, 'has to be a text, or one for mm and one for inch');
    this.perUnits(raw, 'decimals', path, isDecimals, `has to be a whole number from 0 to ${MAX_DECIMALS}, or one for mm and one for inch`);
    this.optional(raw, 'word', `${path}.`, (v) => (MODAL_QUANTITIES as readonly unknown[]).includes(v), `has to be one of ${MODAL_QUANTITIES.join(', ')}`);
    this.optional(raw, 'atTool', `${path}.`, (v) => v === true, 'can only be true');
    if (raw.limit === undefined) return;
    if (!(CARD_LIMITS as readonly unknown[]).includes(raw.limit)) return this.report(`${path}.limit`, `has to be one of ${CARD_LIMITS.join(', ')}`);
    const unit = LIMIT_UNITS[raw.limit as CardLimit];
    const written = isRecord(raw.unit) ? UNITS.map((units) => (raw.unit as Json)[units]) : [raw.unit];
    if (written.some((text) => text !== unit)) this.report(`${path}.limit`, `the value has to be in ${unit} to be held against this limit`);
  }

  private field(raw: Json, path: string): void {
    this.optional(raw, 'kind', `${path}.`, (v) => (FIELD_KINDS as readonly unknown[]).includes(v), `has to be one of ${FIELD_KINDS.join(', ')}`);
    this.optional(raw, 'help', `${path}.`, isText, 'has to be a text');
    this.optional(raw, 'state', `${path}.`, (v) => (MODAL_QUANTITIES as readonly unknown[]).includes(v), `has to be one of ${MODAL_QUANTITIES.join(', ')}`);
    const isBound = (v: unknown): v is number => typeof v === 'number' && boundText(v) !== null;
    this.optional(raw, 'min', `${path}.`, isBound, 'has to be a number');
    this.optional(raw, 'max', `${path}.`, isBound, 'has to be a number');
    const min = isBound(raw.min) ? raw.min : undefined;
    const max = isBound(raw.max) ? raw.max : undefined;
    if (min !== undefined && max !== undefined && min > max) return this.report(`${path}.min`, 'is above max');
    const kind = raw.kind as CardField['kind'];
    this.perUnits(raw, 'default', path, (v) => typeof v === 'string' && typeof readTyped({ label: '', kind, min, max }, v) === 'string', 'has to be a number the field takes, written as a text');
  }

  /** Reads `solve` or `compute`; answers the ids that have a formula in at least one unit system. */
  private formulas(raw: unknown, member: 'solve' | 'compute', targets: ReadonlySet<string>, names: ReadonlySet<string>, stray: string): Set<string> {
    const found = new Set<string>();
    if (raw === undefined) return found;
    const keys = isRecord(raw) ? Object.keys(raw) : [];
    if (!isRecord(raw) || keys.length === 0 || (keys.includes('any') && keys.length > 1)) {
      this.report(member, 'has to hold "any", or "mm" and "inch"');
      return found;
    }
    this.members(raw, ['any', ...UNITS], member);
    for (const key of ['any', ...UNITS]) {
      const set = raw[key];
      if (set === undefined) continue;
      if (!isRecord(set)) {
        this.report(`${member}.${key}`, 'has to be an object with formulas');
        continue;
      }
      for (const [id, text] of Object.entries(set)) {
        const path = `${member}.${key}.${id}`;
        if (!targets.has(id)) {
          this.report(path, stray);
          continue;
        }
        found.add(id);
        const parsed = typeof text === 'string' ? parseFormula(text) : { error: 'it is no text' };
        if ('error' in parsed) {
          this.report(path, `the formula cannot be read: ${parsed.error}`);
          continue;
        }
        for (const name of parsed.refs) {
          if (name === id) this.report(path, `the formula of "${id}" reads "${id}" itself`);
          else if (!names.has(name)) this.report(path, `the formula reads "${name}", which is no field of this card`);
        }
      }
    }
    return found;
  }
}

/** Reads and checks one card file. Never throws; a card with a problem is not shown. */
export function loadCard(raw: unknown, file: string): { card: CardDef } | { problems: CardProblem[] } {
  const reader = new CardReader(file);
  reader.card(raw);
  return reader.problems.length === 0 ? { card: raw as CardDef } : { problems: reader.problems };
}

/** Reads several files (file name → parsed JSON). A second card with an id already taken is a problem. */
export function loadCards(files: Readonly<Record<string, unknown>>): CardSet {
  const cards = new Map<string, CardDef>();
  const problems: CardProblem[] = [];
  for (const file of Object.keys(files).sort()) {
    const read = loadCard(files[file], file);
    if ('problems' in read) problems.push(...read.problems);
    else if (cards.has(read.card.id)) problems.push({ file, path: 'id', message: `another card has the id "${read.card.id}"` });
    else cards.set(read.card.id, read.card);
  }
  const place = (card: CardDef): number => card.order ?? Number.MAX_VALUE;
  return {
    cards: [...cards.values()].sort(
      (a, b) => CARD_GROUPS.indexOf(a.group) - CARD_GROUPS.indexOf(b.group) || place(a) - place(b) || a.title.localeCompare(b.title, 'en'),
    ),
    problems,
  };
}

const builtinFiles = import.meta.glob<unknown>('../../data/cards/*.json', { eager: true, import: 'default' });
let builtin: CardSet | null = null;

/** The built-in cards (`src/lib/data/cards/*.json`), read once. */
export function builtinCards(): CardSet {
  builtin ??= loadCards(Object.fromEntries(Object.entries(builtinFiles).map(([path, raw]) => [path.slice(path.lastIndexOf('/') + 1), raw])));
  return builtin;
}

// ---------------------------------------------------------------------------------------------
// Calculating
// ---------------------------------------------------------------------------------------------

/** The longest text a formula reads as a number. */
const TYPED_MAX_CHARS = 40;

/** What was typed into a field: its value, null when it is empty, or why the field does not take it. */
function readTyped(field: Pick<CardField, 'label' | 'kind' | 'min' | 'max'>, typed: string): DecimalText | null | CalcIssue {
  if (typed.trim() === '') return null;
  const value = typed.trim().length > TYPED_MAX_CHARS ? null : parseDecimal(typed);
  if (value === null) return { reason: 'notANumber', params: { param: field.label } };
  if (field.kind === 'material' && compareDecimal(value, String(MIN_KC)) < 0) return { reason: 'cuttingForce', params: { min: String(MIN_KC) } };
  if (field.kind === 'integer' && value.includes('.')) return { reason: 'wholeNumber' };
  const min = field.min === undefined ? null : boundText(field.min);
  if (min !== null && compareDecimal(value, min) < 0) return { reason: 'min', params: { min } };
  const max = field.max === undefined ? null : boundText(field.max);
  if (max !== null && compareDecimal(value, max) > 0) return { reason: 'max', params: { max } };
  return value;
}

function formulaOf(formulas: CardFormulas | undefined, units: CalcUnits, id: string): string | undefined {
  const set = formulas === undefined ? undefined : 'any' in formulas ? formulas.any : formulas[units];
  return set === undefined ? undefined : own(set, id);
}

/** The typed value of every field but the result, with what is wrong with the others. */
function readInputs(card: CardDef, input: CardInput): { values: Map<string, DecimalText>; errors: Record<string, CalcIssue> } {
  const values = new Map<string, DecimalText>();
  const errors: Record<string, CalcIssue> = {};
  for (const field of card.fields) {
    if (field.id === input.result) continue;
    const read = readTyped(field, own(input.values, field.id) ?? '');
    if (typeof read === 'string') values.set(field.id, read);
    else if (read !== null) errors[field.id] = read;
  }
  return { values, errors };
}

/** Calculates the result field and the outputs. Pure; never throws. */
export function solveCard(card: CardDef, input: CardInput): CardSolution {
  const { values: known, errors } = readInputs(card, input);
  const values: Record<string, SolvedValue> = {};
  const hidden: string[] = [];
  if (input.efficiency !== null) known.set(EFFICIENCY_NAME, input.efficiency);
  const labels = new Map(card.fields.map((field) => [field.id, field.label]));

  /** Puts the value or the error of one formula in its place; neither while something it reads is missing. */
  const calculate = (id: string, text: string, decimals: PerUnits<number> | undefined): void => {
    const parsed = parseFormula(text);
    if ('error' in parsed) {
      errors[id] = { reason: 'syntax', params: { detail: parsed.error } };
      return;
    }
    if (parsed.refs.some((name) => !known.has(name))) return;
    const result = evaluateFormula(parsed, (name) => known.get(name));
    if (!result.ok) {
      const params: Record<string, string> = { ...result.params };
      if (params.param !== undefined) params.param = labels.get(params.param) ?? params.param;
      errors[id] = { reason: result.reason, params };
      return;
    }
    const exact = keepable(result.value);
    values[id] = { exact, shown: roundDecimal(exact, forUnits(decimals, input.units) ?? input.rounding) };
  };

  const result = card.fields.find((field) => field.id === input.result);
  if (result !== undefined) {
    const formula = formulaOf(card.solve, input.units, result.id);
    if (formula === undefined) errors[result.id] = { reason: 'noFormula' };
    else calculate(result.id, formula, result.decimals);
    // The outputs read the result as calculated, not as shown.
    const solved = own(values, result.id);
    if (solved !== undefined) known.set(result.id, solved.exact);
  }

  for (const output of card.outputs ?? []) {
    const formula = formulaOf(card.compute, input.units, output.id);
    if (formula === undefined || (input.efficiency === null && readsEfficiency(formula))) hidden.push(output.id);
    else calculate(output.id, formula, output.decimals);
  }
  return { values, errors, hidden };
}

function readsEfficiency(formula: string): boolean {
  const parsed = parseFormula(formula);
  return !('error' in parsed) && parsed.refs.includes(EFFICIENCY_NAME);
}

/**
 * The values above a limit of the machine: typed fields, the result and the outputs with a
 * `limit`. A limit that is not set flags nothing. While an output with a limit is shown, a field
 * with the same limit is not flagged (the power at the spindle stands for the power at the tool).
 */
export function limitFlags(card: CardDef, input: CardInput, solution: CardSolution, limits: MachineLimitValues): LimitFlag[] {
  const typed = readInputs(card, input).values;
  const outputs = (card.outputs ?? []).filter((output) => !solution.hidden.includes(output.id));
  const covered = new Set(outputs.map((output) => output.limit));
  const fields = card.fields.filter((field) => !covered.has(field.limit));

  const flags: LimitFlag[] = [];
  for (const { id, limit } of [...fields, ...outputs]) {
    const max = limit === undefined ? undefined : limits[limit];
    const value = own(solution.values, id)?.exact ?? typed.get(id);
    if (limit === undefined || max === undefined || value === undefined) continue;
    if (compareDecimal(value, max) > 0) flags.push({ id, limit, max });
  }
  return flags;
}
