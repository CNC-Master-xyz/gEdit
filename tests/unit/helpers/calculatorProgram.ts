// A program for the tests of the calculator's link, with the states of the real modal index: what a
// line gives, and what becomes of it when a value is written. The last line of the text is the one
// that is read or written.

import { ModalIndex } from '$lib/core/nc/modal';
import type { MachineParams } from '$lib/core/machines/types';
import { readSelection, toTextSelection, type ProgramSource, type TextSelection } from '$lib/core/calculator/selection';
import { DEFAULT_ROUNDING, type ModalQuantity, type ProgramValue } from '$lib/core/calculator/types';
import { planCalculate, planInsert, planReplace, type LineWrite, type ResultToWrite } from '$lib/core/calculator/write';
import { preset, viewOf } from './inspectView';

/** A profile, and a number setting of it (`fanuc-gcode/is-b`), or an empty one for a machine without (`sinumerik/`). */
export type Control = string;

export function programOf(control: Control, text: string, params: Partial<MachineParams> = {}): ProgramSource {
  const [profile, id] = control.split('/');
  const view = id === undefined ? viewOf(profile) : viewOf(profile, { params: { ...(id === '' ? {} : { numberInput: preset(profile, id) }), ...params } });
  const lines = text.split('\n');
  const index = new ModalIndex(view.cp, view.db, { every: 3 });
  index.reset(lines.length, (n) => lines[n - 1] ?? '');
  while (!index.buildSome(1000)) {
    /* until built */
  }
  return { text: { lineCount: lines.length, getLine: (n) => lines[n - 1] ?? '' }, view, stateAfter: (n) => index.stateAfter(n) };
}

function partOf(text: string, part: string): TextSelection {
  const lines = text.split('\n');
  const at = lines[lines.length - 1].lastIndexOf(part);
  if (at < 0) throw new Error(`${part} is not in ${lines[lines.length - 1]}`);
  const picked = toTextSelection({ startLine: lines.length, startColumn: at + 1, text: part, selections: 1 });
  if (!picked.ok) throw new Error(picked.issue.reason);
  return picked.selection;
}

const answer = (write: LineWrite): string => (write.ok ? write.text : write.issue.reason);

/** What `part` of the last line gives (default: all of it): `Q206=150 mm/min`, or `Q206=150: needsMachine`. */
export function reads(control: Control, text: string, part = text.split('\n').at(-1)!, params?: Partial<MachineParams>): string[] {
  const reading = readSelection(programOf(control, text, params), partOf(text, part));
  if (reading.kind !== 'values') return [reading.kind === 'refused' ? reading.issue.reason : reading.kind];
  return [
    ...reading.values.map((v) => `${v.written} = ${v.value}${v.unit === null ? '' : ` ${v.unit}`}`),
    ...reading.skipped.map((s) => `${s.written}: ${s.issue.reason}`),
  ];
}

/** A result: from the input line, or with the unit and the word a card gives it. */
export function result(value: string, unit: string | null = null, word?: ModalQuantity, decimals?: number): ResultToWrite {
  const source = { kind: 'typed' as const, text: value };
  return { row: { value, unit, source, ...(word === undefined ? {} : { word }), ...(decimals === undefined ? {} : { decimals }) }, rounding: DEFAULT_ROUNDING };
}

/** The value of `part` in the last line, as Send Selection puts it on the tape. */
export function sent(control: Control, text: string, part: string, params?: Partial<MachineParams>): ResultToWrite {
  const reading = readSelection(programOf(control, text, params), partOf(text, part));
  if (reading.kind !== 'values' || reading.values.length !== 1) throw new Error(JSON.stringify(reading));
  const program: ProgramValue = reading.values[0];
  const source = { kind: 'document' as const, docId: 'd', title: 'a', line: 1, linkId: null, program };
  return { row: { value: program.value, unit: program.unit, source }, rounding: DEFAULT_ROUNDING };
}

interface WriteOptions {
  asWord?: boolean;
  params?: Partial<MachineParams>;
}

export function replacePlan(control: Control, text: string, part: string, value: ResultToWrite, o: WriteOptions = {}): LineWrite {
  return planReplace(programOf(control, text, o.params), partOf(text, part), value, o.asWord === true);
}

/** The new last line, or the reason. */
export const replaced = (...args: Parameters<typeof replacePlan>): string => answer(replacePlan(...args));

/** `|` in the last line is the cursor. */
export function inserted(control: Control, text: string, value: ResultToWrite, o: WriteOptions = {}): string {
  const lines = text.split('\n');
  const at = { line: lines.length, offset: lines[lines.length - 1].indexOf('|') };
  if (at.offset < 0) throw new Error('no cursor');
  return answer(planInsert(programOf(control, text.replace('|', ''), o.params), at, value, o.asWord === true));
}

export function calculated(control: Control, text: string, part: string, params?: Partial<MachineParams>): string {
  return answer(planCalculate(programOf(control, text, params), partOf(text, part), DEFAULT_ROUNDING, (issue) => issue.reason));
}
