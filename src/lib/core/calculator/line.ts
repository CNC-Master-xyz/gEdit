// The input line: one line of arithmetic in the formula language of the templates, with the names
// of the tape (docs/planning/calculator.md, "The input line and the tape"). Owner: Core.
//
// The line is read in lower case, so `X * 2` finds the name `x`. The language, its limits and its
// errors are those of `core/templates/formula.ts`; nothing here evaluates anything itself.

import { evaluateFormula, parseFormula } from '$lib/core/templates/formula';
import { roundDecimal } from './decimal';
import type { CalcIssue, DecimalText } from './types';

export type LineResult = { ok: true; value: DecimalText } | { ok: false; issue: CalcIssue };

/**
 * The decimals a value is kept with. A formula reads a value back as text of at most 40 characters,
 * and the product of two very small numbers would be longer. A division is carried to as many.
 */
const KEPT_DECIMALS = 24;

/** A formula's result in a length that a formula can read again. */
export function keepable(value: DecimalText): DecimalText {
  return value.length > KEPT_DECIMALS ? roundDecimal(value, KEPT_DECIMALS) : value;
}

const NO_NAMES: ReadonlyMap<string, DecimalText> = new Map();

/** The value of one line, or why it has none. `names` is the tape: name → value. */
export function evaluateLine(text: string, names: ReadonlyMap<string, DecimalText> = NO_NAMES): LineResult {
  const line = text.trim().toLowerCase();
  if (line === '') return { ok: false, issue: { reason: 'empty' } };
  const parsed = parseFormula(line);
  if ('error' in parsed) {
    if (/\d,\d/.test(line)) return { ok: false, issue: { reason: 'decimalComma' } };
    return { ok: false, issue: { reason: 'syntax', params: { detail: parsed.error } } };
  }
  const result = evaluateFormula(parsed, (name) => names.get(name));
  if (result.ok) return { ok: true, value: keepable(result.value) };
  return { ok: false, issue: { reason: result.reason, params: { ...result.params } } };
}

/**
 * Whether `text` is plain arithmetic: numbers, `+ - * / %` and parentheses, in one line, and
 * nothing else. No name and no function, because in a program both may be the control's.
 */
export function isPlainArithmetic(text: string): boolean {
  if (!/^[0-9.+\-*/%() \t]+$/.test(text)) return false;
  return !('error' in parseFormula(text));
}
