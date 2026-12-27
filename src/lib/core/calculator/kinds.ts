// What a result stands for, and whether the word it is written into stands for the same: a feed per
// revolution is no position, an inch value is no millimetre value, a diameter is no radius. Pure;
// `write.ts` asks it for every number it writes.
//
// The kind of a result comes from what it carries: the word a card names (`speed`), else its unit
// (`mm/min`), else, for a value from the program, how its word was read. A result of the input line
// carries nothing: it is the user's own number, and he says what it is by the place he writes it to.
// So only the rules of the number itself hold for it, never these.
//
// The kind of a word comes from its number class, the code data and the state. A word whose kind is
// not known takes no result that has one. A variable is no word of a kind: it takes any value, in
// the units of the program.

import type { InspectedWord, InspectView } from '$lib/core/codes/inspect';
import { blockEntries, isFeedWord, readWord, unitsAfter } from '$lib/core/codes/wordValue';
import type { ResolvedClass } from '$lib/core/machines/types';
import type { ModalState, NcToken } from '$lib/core/nc/types';
import { declaredParams, isMarkedFeed, isVariableValue, speedWordUnit, wordsAreData, writingOf, type ProgramBlock } from './selection';
import type { CalcIssue, ModalQuantity, ProgramValue, TapeValueRow } from './types';
import { bareNumberKind, wordKindOf } from './wordKinds';

export type Kind = ModalQuantity | 'length' | 'angle' | 'time' | 'turns' | 'lead' | 'inverse-time' | 'other';

export interface Meaning {
  kind: Kind;
  /** The unit system the number is in; null when it has none, or nothing says it. */
  units: 'mm' | 'inch' | null;
}

/** What a result carries, as far as this module needs it. */
export type ResultRow = Pick<TapeValueRow, 'word' | 'source'> & { unit?: string | null };

const upper = (text: string | null | undefined): string => (text ?? '').toUpperCase();

const UNITS: Readonly<Record<string, Meaning>> = {
  mm: { kind: 'length', units: 'mm' },
  in: { kind: 'length', units: 'inch' },
  inch: { kind: 'length', units: 'inch' },
  '°': { kind: 'angle', units: null },
  deg: { kind: 'angle', units: null },
  s: { kind: 'time', units: null },
  rev: { kind: 'turns', units: null },
  rpm: { kind: 'speed', units: null },
  'rev/min': { kind: 'speed', units: null },
  'm/min': { kind: 'surface-speed', units: 'mm' },
  'ft/min': { kind: 'surface-speed', units: 'inch' },
  'mm/min': { kind: 'feed-per-min', units: 'mm' },
  'in/min': { kind: 'feed-per-min', units: 'inch' },
  'inch/min': { kind: 'feed-per-min', units: 'inch' },
  'mm/rev': { kind: 'feed-per-rev', units: 'mm' },
  'in/rev': { kind: 'feed-per-rev', units: 'inch' },
  'inch/rev': { kind: 'feed-per-rev', units: 'inch' },
  'mm/tooth': { kind: 'feed-per-tooth', units: 'mm' },
  'in/tooth': { kind: 'feed-per-tooth', units: 'inch' },
  'inch/tooth': { kind: 'feed-per-tooth', units: 'inch' },
  '1/min': { kind: 'inverse-time', units: null },
};

const programValue = (row: ResultRow): ProgramValue | undefined => (row.source.kind === 'document' ? row.source.program : undefined);

/** What the result stands for, or null when it carries nothing that says so. */
export function meaningOfResult(row: ResultRow): Meaning | null {
  const unit = programValue(row)?.unit ?? row.unit ?? null;
  const named = unit === null ? null : (Object.hasOwn(UNITS, unit) ? UNITS[unit] : ({ kind: 'other', units: null } as const));
  if (programValue(row)?.lead === true) return { kind: 'lead', units: named?.units ?? null };
  return row.word === undefined ? named : { kind: row.word, units: named?.units ?? null };
}

const KIND_OF_CLASS: Partial<Record<NonNullable<ResolvedClass>, Kind>> = {
  length: 'length',
  increment: 'length',
  angle: 'angle',
  dwell: 'time',
  feedPerMin: 'feed-per-min',
  feedPerRev: 'feed-per-rev',
  feedPerTooth: 'feed-per-tooth',
  inverseTime: 'inverse-time',
};

/** The kinds whose number is the same in a metric and in an inch program. */
const UNITLESS: ReadonlySet<Kind> = new Set<Kind>(['angle', 'time', 'speed', 'inverse-time']);

/** The block calls a macro: every word of it is an argument, and only the macro knows what it is. */
function callsMacro(block: ProgramBlock, view: InspectView): boolean {
  return blockEntries(block.tokens, view.db).some(
    (entry) => entry.wordsAreData === true && (entry.call === true || (entry.params ?? []).some((param) => param.programNumber !== undefined)),
  );
}

/** Whether the word counts spindle turns in a dwell (`G4 S30`, or a time under feed per revolution). */
function countsTurns(address: string, block: ProgramBlock, after: ModalState, view: InspectView): boolean {
  return blockEntries(block.tokens, view.db).some(({ dwell }) => {
    if (dwell === undefined) return false;
    if ([dwell.revolutions ?? []].flat().some((word) => upper(word) === address)) return true;
    return dwell.turnsUnderFeedPerRev === true && after.feedUnit === 'per-rev' && [dwell.seconds ?? []].flat().some((word) => upper(word) === address);
  });
}

/** What the word stands for in its block, read as class `cls`; null when nothing says it. */
export function meaningOfWord(token: NcToken, cls: ResolvedClass, lead: boolean, block: ProgramBlock, after: ModalState, view: InspectView): Meaning | null {
  if (callsMacro(block, view)) return null;
  const address = upper(token.address);
  const units = unitsAfter(after, view.machine);
  if (countsTurns(address, block, after, view)) return { kind: 'turns', units: null };
  // A word whose address says another thing than its block (`ROT Z45`).
  const known = wordKindOf(token, block, after, view);
  if (known === 'factor' || known === 'number' || known === 'argument') return null;
  if (known !== null) return { kind: known, units: UNITLESS.has(known) ? null : units };
  const kind = cls === null ? undefined : KIND_OF_CLASS[cls as NonNullable<ResolvedClass>];
  if (kind === 'feed-per-rev') {
    // The code data gives a fixed feed per revolution to a thread lead only.
    const { block: own, inForce } = declaredParams(address, block, after, view);
    const isLead = lead || (own.length > 0 ? own : inForce).some((param) => param.unit === 'feedPerRev');
    return { kind: isLead ? 'lead' : kind, units };
  }
  if (kind !== undefined) return { kind, units: UNITLESS.has(kind) ? null : units };
  if (wordsAreData(block, view)) return null;
  const speed = speedWordUnit(token, after, view);
  return speed === null ? null : (UNITS[speed] ?? null);
}

/**
 * Why the result does not belong to a number without an address (`CHF 2`, `CYCL DEF 9.1 DWELL 5`), or null: it stands
 * for another thing than the word in front of the number, or nobody knows what the keyword or the text there takes.
 */
export function wrongBareKind(row: ResultRow, tokens: readonly NcToken[], start: number, block: ProgramBlock, view: InspectView): CalcIssue | null {
  const result = meaningOfResult(row);
  if (result === null) return null;
  const known = bareNumberKind(tokens, start, block, view);
  if (known !== null) return known.kind === result.kind ? null : { reason: 'otherKind', params: { word: known.word, unit: unitText(row) } };
  const before = tokens.findLast((token) => token.end <= start && token.kind !== 'whitespace');
  return before?.kind === 'keyword' || before?.kind === 'text' ? { reason: 'otherKind', params: { word: before.text, unit: unitText(row) } } : null;
}

const FEEDS: ReadonlySet<Kind> = new Set<Kind>(['feed-per-min', 'feed-per-rev', 'feed-per-tooth', 'inverse-time']);
const SPEEDS: ReadonlySet<Kind> = new Set<Kind>(['speed', 'surface-speed']);

/** The unit system of a result against that of the program. */
export function wrongUnits(row: ResultRow, after: ModalState, view: InspectView): CalcIssue | null {
  const units = unitsAfter(after, view.machine);
  const meaning = meaningOfResult(row);
  if (meaning === null || meaning.units === null || meaning.units === units) return null;
  return { reason: 'otherUnits', params: { unit: programValue(row)?.unit ?? row.unit ?? '', units } };
}

/** The name of the variable the number is set to. */
const variableName = (token: NcToken, block: ProgramBlock): string => (token.kind === 'variable' ? token : block.tokens.find((other) => other.kind === 'variable' && other.start === token.start))?.address ?? token.text.replace(/\s*=.*$/, '');

/** How a kind is said in a sentence, for a result without a unit of its own. */
const unitText = (row: ResultRow): string => programValue(row)?.unit ?? row.unit ?? '';

/**
 * Why the result does not belong into `word` of the block, or null when it does. `lead` and `cls`
 * are what the word was read as.
 */
export function wrongKind(row: ResultRow, word: InspectedWord, cls: ResolvedClass, lead: boolean, block: ProgramBlock, after: ModalState, view: InspectView): CalcIssue | null {
  const result = meaningOfResult(row);
  if (result === null) return null;
  const { token } = word;
  const units = wrongUnits(row, after, view);
  // `Q200=2` of a cycle is written like a variable and is a parameter of the cycle.
  if (isVariableValue(token, block) && declaredParams(upper(token.address), block, after, view).block.length === 0) {
    // Where every number is a count of steps, nobody has said whether that of a variable is one.
    // The speed the spindle turns to its position with (Fagor `S.POS=60`): a system variable, and no angle.
    if (/^S\d?\.POS$/i.test(variableName(token, block)) && result.kind !== 'speed') return { reason: 'otherKind', params: { word: variableName(token, block), unit: unitText(row) } };
    const scaled = result.kind !== 'speed' && writingOf('length', view, unitsAfter(after, view.machine)) === 'scaled';
    return units ?? (scaled ? { reason: 'otherKind', params: { word: token.text, unit: unitText(row) } } : null);
  }
  const address = token.address ?? word.written;
  const here = meaningOfWord(token, cls, lead, block, after, view);
  const other: CalcIssue = { reason: 'otherKind', params: { word: address, unit: unitText(row) } };
  if (here?.kind !== result.kind) {
    // The pitch of a thread is a length on a card, and the lead of the word that cuts it.
    if (here?.kind === 'lead' && result.kind === 'length') return units;
    if (here?.kind === 'lead') return FEEDS.has(result.kind) ? { reason: 'threadLead', params: { word: address } } : other;
    // The right kind of word, in another unit at this place, or the program does not say in which.
    const feed = here === null ? isFeedWord(view.profile, upper(token.address)) || isMarkedFeed(token, block, after, view) : FEEDS.has(here.kind);
    if (FEEDS.has(result.kind) && feed) return { reason: 'wrongMode', params: { word: address } };
    const spindle = upper(token.address) === upper(view.profile.addresses?.spindle);
    if (SPEEDS.has(result.kind) && (here === null ? spindle : SPEEDS.has(here.kind))) return { reason: 'wrongMode', params: { word: address } };
    return other;
  }
  return units ?? wrongDiameter(row, token, block, after, view);
}

/** A diameter of the program goes into a diameter word, and a length that is none into no diameter word. */
function wrongDiameter(row: ResultRow, token: NcToken, block: ProgramBlock, after: ModalState, view: InspectView): CalcIssue | null {
  const value = programValue(row);
  if (value === undefined || meaningOfResult(row)?.kind !== 'length') return null;
  const params = { word: token.address ?? '' };
  // Null for a word that never is one (`I`, `R`, `Z`, the depth `U` of `G71`).
  const mode = readWord(token, block.tokens, after, view)?.diameter ?? 'radius';
  if (value.diameter) return mode === 'diameter' ? null : { reason: 'isDiameter', params };
  if (mode === 'radius' || (mode === 'unknown' && upper(value.address) === upper(token.address))) return null;
  return { reason: 'notDiameter', params };
}
