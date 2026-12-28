// A result of the calculator written into the program (docs/planning/calculator.md, "Writing a
// result"). Owner: Program link. Pure and Monaco-free: every function answers the new text of one
// line; `app/calculatorLink.ts` applies it as one undo step.
//
// The rule behind all of it: **the value in the program is the value that was on the tape.** So
// nothing is written on the strength of a format alone. The new line is read again the way the
// machine reads it (`readProgramWord`), and it is written only when the word reads as the value;
// otherwise the write is refused with the reason:
//
//   needsMachine  how the number would be read depends on a machine that is not chosen
//   notExact      the word cannot hold the value: a fraction of a step, a fraction of a tool
//   wrongMode     the word is in another unit at this place (S in rev/min or as a cutting speed)
//   otherUnits, otherKind, threadLead, isDiameter, notDiameter
//                 the result stands for something else than the word (`kinds.ts`)
//   needsAddress  a number alone cannot stand there: every number is scaled by its address's
//                 unit, the cursor touches another number, or the place takes no number
//
// No dialect is named here: everything comes from the profile, the code database and the state.

import { codeAddressesOf } from '$lib/core/codes/hoverText';
import { checkValue, type InspectedWord, type InspectView } from '$lib/core/codes/inspect';
import { isAssignmentWord, lookupCode } from '$lib/core/codes/lookup';
import type { CodeEntry } from '$lib/core/codes/types';
import { blockEntries, inForceEntries, isAxisWord, isFeedWord, paramOf, unitsAfter } from '$lib/core/codes/wordValue';
import { resolveValue, writeBack } from '$lib/core/machines/numbers';
import type { ResolvedClass } from '$lib/core/machines/types';
import { closesBlock } from '$lib/core/nc/blockEnd';
import { maskComments } from '$lib/core/nc/mask';
import { formatNumber } from '$lib/core/nc/numberFormat';
import type { ModalState, NcToken, NumericLiteral } from '$lib/core/nc/types';
import { compareDecimal, roundDecimal } from './decimal';
import { factorOwner, feedFunctions, isFeedName, isMFunction, isOtherPathFeed, type FeedFunction } from './feedWords';
import { meaningOfResult, wrongBareKind, wrongKind, wrongUnits, type ResultRow } from './kinds';
import { evaluateLine, isPlainArithmetic } from './line';
import {
  CUT_BLOCK,
  declaredParams,
  holdsWholeNumbers,
  inchFeedUnknown,
  insideComment,
  isConditionWord,
  isMainSpindleWord,
  nextContent,
  readBlock,
  readProgramWord,
  stepUnknown,
  trimmedSpan,
  valueStartOf,
  writingOf,
  type BlockLine,
  type ProgramBlock,
  type ProgramSource,
  type TextSelection,
} from './selection';
import { bareNumberKind, isPitchParam, wordKindOf } from './wordKinds';
import type { CalcIssue, CalcUnits, DecimalText, LinkReason, ModalQuantity, TapeValueRow } from './types';

/** The new text of one line, and where the written part stands in it. */
export type LineWrite = { ok: true; line: number; text: string; start: number; end: number } | { ok: false; issue: CalcIssue };

type Refusal = { ok: false; issue: CalcIssue };

/** The number 1 without a decimal point. */
const ONE: NumericLiteral = { raw: '1', sign: '', intPart: '1', fracPart: null, hasPoint: false };

type Rounding = Readonly<Record<CalcUnits, number>>;

/** What is written: the tape row and the calculator's rounding. */
export interface ResultToWrite {
  row: Pick<TapeValueRow, 'value' | 'decimals' | 'word' | 'source'> & { unit?: string | null };
  rounding: Rounding;
}

const refuse = (reason: LinkReason, params?: Record<string, string>): Refusal => ({
  ok: false,
  issue: params === undefined ? { reason } : { reason, params },
});

/** The value as it is written: a value from the program with the decimals it has, a result rounded. */
export function roundedValue({ row, rounding }: ResultToWrite, units: CalcUnits): DecimalText {
  if (row.source.kind === 'document' && row.source.program !== undefined) return row.value;
  return roundDecimal(row.value, row.decimals ?? rounding[units]);
}

/** Rounding is by design, but it must not take the whole value away: 0.0004 is no 0. */
const roundsToZero = (value: DecimalText, rounded: DecimalText): boolean => compareDecimal(rounded, '0') === 0 && compareDecimal(value, '0') !== 0;

// ---------------------------------------------------------------------------
// Reading the new line back
// ---------------------------------------------------------------------------

/** One place of one line, with the state after its block. */
interface Place {
  source: ProgramSource;
  line: number;
  after: ModalState;
  block: ProgramBlock;
  content: BlockLine;
}

/** The place in the program, or why nothing is written there: the new line is built from what was read of the old one. */
function placeAt(source: ProgramSource, line: number): { ok: true; place: Place } | Refusal {
  const block = readBlock(source, line);
  if (block.cut) return { ok: false, issue: CUT_BLOCK };
  const content = block.lines.get(line);
  if (block.after === null || content === undefined) return refuse('stateNotReady');
  return { ok: true, place: { source, line, after: block.after, block, content } };
}

const decimalsOf = (value: DecimalText): number => value.split('.')[1]?.length ?? 0;
const upper = (text: string | null | undefined): string => (text ?? '').toUpperCase();

/** The line with `start`…`end` replaced, and the block read with it. */
function withText(place: Place, start: number, end: number, written: string): { text: string; block: ProgramBlock; line: BlockLine | undefined } {
  const old = place.content.text;
  const text = old.slice(0, start) + written + old.slice(end);
  const { source, line } = place;
  const changed: ProgramSource = {
    ...source,
    text: { ...source.text, getLine: (n) => (n === line ? text : source.text.getLine(n)) },
  };
  const block = readBlock(changed, line, place.after);
  return { text, block, line: block.lines.get(line) };
}

/** The row whose number is exactly `start`…`end`; a sign directly in front of it (`X+`) is part of the number. */
function rowWithNumberAt(block: ProgramBlock, line: number, start: number, end: number): InspectedWord | undefined {
  const digitsAt = (token: NcToken): number => valueStartOf(token) + (/^[+-]/.test(token.valueText ?? '') ? 1 : 0);
  return block.words.find(
    ({ line: at, token }) => at === line && !!token.value && token.end === end && (valueStartOf(token) === start || digitsAt(token) === start),
  );
}

/** The bounds and the whole numbers of the code database: a tool, an offset number and a count take no fraction. */
function brokenRule(word: InspectedWord, value: DecimalText, view: InspectView, hadPoint = false): boolean {
  if (!word.edit.ok || !word.token.value) return false;
  // `checkValue` lets a register that is written with a point keep it; here the point is ours.
  const token = hadPoint ? word.token : { ...word.token, value: { ...word.token.value, hasPoint: false } };
  return checkValue({ ...word, token }, value, view) !== null;
}

const isFeedClass = (cls: ResolvedClass): boolean => cls === 'feedPerMin' || cls === 'feedPerRev' || cls === 'feedPerTooth' || cls === 'inverseTime';

/** A speed word of any spindle: `S`, `S2=`, `SB=`. */
function isSpeedWord(token: NcToken, view: InspectView): boolean {
  const spindle = upper(view.profile.addresses?.spindle);
  return spindle !== '' && upper(token.address).replace(/\d+$/, '') === spindle;
}

/** Cards whose feed per revolution is the pitch of a thread. */
const PITCH_CARDS: ReadonlySet<string> = new Set(['tapping-feed']);

/**
 * Whether the feed word is the pitch of a tap here: a tapping cycle in the block or in force, under
 * feed per revolution. "In feed-per-minute mode, the thread lead is obtained from the expression,
 * feedrate / spindle speed. In feed-per-revolution mode, the thread lead equals the feedrate" (Fanuc
 * 0i-F B-64604EN-2, p. 90; turning: 0i-D B-64304EN-1, p. 112); Okuma G178 and G179 have F = P x SB
 * under G94 and F = P under G95 (OSP-P300 LG33-019-R6, p. 214-215). So under feed per minute F is pitch x
 * speed, a feed like any other. A cycle that is only defined (Heidenhain) has its feed as a parameter,
 * and one that takes its pitch in another word (Sinumerik `G331 K`) has none in F.
 */
function isTapPitch(word: InspectedWord, block: ProgramBlock, after: ModalState, view: InspectView): boolean {
  if (after.feedUnit !== 'per-rev' || !isFeedWord(view.profile, upper(word.token.address))) return false;
  const own = blockEntries(block.tokens, view.db);
  return [...own, ...inForceEntries(after, own, view.db, view.profile)].some(
    (entry) =>
      entry.tapping === true &&
      // Fagor: the pitch of G63 is the feed divided by the speed (8065, p. 157-158), and G84 runs at the feed in
      // force (8070 cycles, Ref. 0809, p. 30). So a feed per turn is the pitch; the code data does not say it.
      (entry.pitchFeed === true || view.db.dialect === 'fagor-8065') &&
      entry.sets?.cycle !== 'define' &&
      !(entry.params ?? []).some((param) => param.unit === 'feedPerRev' && !isFeedWord(view.profile, upper(param.address))),
  );
}

/** `wrongKind`, and the rule for a tap: its pitch takes a pitch, never the feed of a cut. */
function kindIssue(row: ResultRow, word: InspectedWord, cls: ResolvedClass, lead: boolean, block: ProgramBlock, after: ModalState, view: InspectView): CalcIssue | null {
  const issue = wrongKind(row, word, cls, lead, block, after, view);
  if (meaningOfResult(row)?.kind !== 'feed-per-rev') return issue;
  if (row.source.kind === 'card' && PITCH_CARDS.has(row.source.cardId)) {
    // A pitch of the card has no sign, and that of Q239 is the hand of the thread: a left-hand one is not turned round.
    if (isPitchParam(word.token, block, after, view)) return word.token.value?.sign === '-' ? { reason: 'threadLead', params: { word: word.token.address ?? word.written } } : wrongUnits(row, after, view);
    return issue?.reason === 'threadLead' ? wrongUnits(row, after, view) : issue;
  }
  return issue ?? (isTapPitch(word, block, after, view) ? { reason: 'threadLead', params: { word: word.token.address ?? word.written } } : null);
}

/**
 * Why `word`, as it stands in the new line, does not hold `value`, or null when it does.
 * `row` is the result, for what it stands for; `hadPoint`: the word it replaces was written with a
 * decimal point.
 */
function misfit(word: InspectedWord, block: ProgramBlock, place: Place, value: DecimalText, row: ResultRow, hadPoint: boolean): CalcIssue | null {
  const { view } = place.source;
  const outcome = readProgramWord(word, block, place.after, view);
  if (outcome.kind === 'nothing') return { reason: 'needsAddress' };
  const { token } = word;
  if (outcome.kind === 'note') return outcome.issue;
  const { cls, value: read } = outcome;
  const other = kindIssue(row, word, cls, read.lead === true, block, place.after, view);
  if (other !== null) return other;
  if (compareDecimal(read.value, value) !== 0) return { reason: 'notExact', params: { value } };
  return breaksWord(word, block, place, cls, value, hadPoint);
}

/** Why no word like this one holds `value`, however it is written: a rule for every command that writes. */
function breaksWord(word: InspectedWord, block: ProgramBlock, place: Place, cls: ResolvedClass, value: DecimalText, hadPoint: boolean): CalcIssue | null {
  const { view } = place.source;
  const { token } = word;
  const speed = isSpeedWord(token, view);
  const feed = isFeedClass(cls) || isFeedWord(view.profile, upper(token.address));
  const tooFine: CalcIssue = { reason: 'notExact', params: { value } };
  if (value.startsWith('-') && (speed || feed)) return tooFine;
  // An offset, a mode or repeats (`G54.1 P5`, `G81 … L3`): the code data gives most of them no class.
  if (wordKindOf(token, block, place.after, view) === 'number' && !/^\d+$/.test(value)) return tooFine;
  // Where the decimal point decides how a number is read, the spindle word takes whole numbers.
  if (speed && token.value?.hasPoint === true && view.profile.machineParams?.numberInput !== undefined) return tooFine;
  if (cls === 'length' || cls === 'angle') {
    // More decimals than the machine's step has: the control would cut them off.
    const step = resolveValue(ONE, cls, view.machine, view.profile.machineParams, unitsAfter(place.after, view.machine)).value;
    if (step !== null && writingOf(cls, view, unitsAfter(place.after, view.machine)) === 'point' && decimalsOf(value) > decimalsOf(step)) return tooFine;
  }
  // `G54.1 P5 G4 P2000`: each P belongs to the code in front of it, though both are read as the time of G4.
  if (cls === 'dwell' && block.tokens.filter((other) => other.kind === 'word' && upper(other.address) === upper(token.address)).length > 1) {
    const owner = block.tokens.filter((other) => other.start < token.start).map((other) => paramOf(blockEntries([other], view.db)[0], upper(token.address))).findLast((param) => param !== null);
    if (owner !== undefined && owner.unit !== cls) return tooFine;
  }
  // `G54 G4 P2000`: the bounds are those of the code whose class the word was read in, not of the one written first.
  const own = cls === null || word.param?.unit === cls ? undefined : declaredParams(upper(token.address), block, place.after, view).block.find(({ unit }) => unit === cls);
  // `H` and `D` are registers, but a feed and a size where the cycle says so (Fagor `G87 … H100`, `G82 … D2`).
  const size = view.db.dialect !== 'fagor-8065' || word.value === null ? null : feed ? 'feedPerMin' : wordKindOf(token, block, place.after, view) === 'length' ? 'length' : null;
  const known = size === null || word.value === null ? word : { ...word, value: { ...word.value, cls: size } as typeof word.value };
  return brokenRule(own === undefined ? known : { ...known, param: own }, value, view, hadPoint) ? tooFine : null;
}

/** Writes the first of `texts` that reads as `value`; else the reason of the last one. */
function writeNumber(place: Place, start: number, end: number, texts: readonly string[], value: DecimalText, row: ResultRow, hadPoint = false): LineWrite {
  let issue: CalcIssue = { reason: 'needsAddress' };
  for (const written of texts) {
    const next = withText(place, start, end, written);
    const word = rowWithNumberAt(next.block, place.line, start, start + written.length);
    if (word === undefined) continue;
    const why = misfit(word, next.block, place, value, row, hadPoint);
    if (why === null) return { ok: true, line: place.line, text: next.text, start, end: start + written.length };
    issue = why;
  }
  return { ok: false, issue };
}

/** With a decimal point at its end, when it has none. */
const pointed = (text: string): string => (/[.,]/.test(text) ? text : `${text}.`);

/** A count of steps; a feed also with a point, for the one that would pick a stored feed without it. */
const countedTexts = (text: string, cls: ResolvedClass): string[] => (isFeedClass(cls) ? [text, pointed(text)] : [text]);

/** A number that is read as written; a feed also with a point, for the one that would pick a stored feed without it. */
const plainTexts = (text: string, token: NcToken, view: InspectView): string[] =>
  isFeedWord(view.profile, upper(token.address)) ? [text, pointed(text)] : [text];

// ---------------------------------------------------------------------------
// One word
// ---------------------------------------------------------------------------

/** `value` in the style of `original`: its sign, its decimals, its leading zeros and its comma. */
function styled(value: DecimalText, original: NumericLiteral, view: InspectView): string {
  const written = original.fracPart?.length ?? 0;
  const text = formatNumber(
    value,
    original,
    {
      decimals: Math.max(decimalsOf(value), written),
      trailingZeros: 'keep',
      keepPoint: true,
      plusSign: view.profile.numberFormat?.plusSign === 'signed' ? 'signed' : 'keep',
    },
    { decimalPointSignificant: true },
  );
  if (!/^0\d/.test(original.intPart)) return text;
  return text.replace(/^([+-]?)(\d+)/, (_, sign: string, digits: string) => sign + digits.padStart(original.intPart.length, '0'));
}

/** The word the selection lies in, or null. */
function wordAround(block: ProgramBlock, line: number, start: number, end: number): InspectedWord | null {
  return block.words.find((word) => word.line === line && word.token.start <= start && end <= word.token.end) ?? null;
}

/** Why a result that stands for something does not go into the factor of an M function (`M103 F20`), or null. */
function notTheFactor({ token, written }: InspectedWord, block: ProgramBlock, row: ResultRow, view: InspectView): CalcIssue | null {
  const owner = meaningOfResult(row) === null ? null : factorOwner(token, block, view);
  return owner === null ? null : { reason: 'ownFeed', params: { word: token.address ?? written, code: owner.token.text } };
}

/** The value of one word replaced; its address and its style stay. */
function replaceWord(place: Place, word: InspectedWord, value: DecimalText, row: ResultRow): LineWrite {
  const { view } = place.source;
  const { token } = word;
  const units = unitsAfter(place.after, view.machine);
  const factor = notTheFactor(word, place.block, row, view);
  if (factor !== null) return { ok: false, issue: factor };
  const outcome = readProgramWord(word, place.block, place.after, view);
  if (outcome.kind === 'nothing') return refuse('noNumber');
  const original = token.value;
  let cls: ResolvedClass;
  if (outcome.kind === 'value') {
    cls = outcome.cls;
    // What the word stands for comes before how its number is written.
    const other = kindIssue(row, word, cls, outcome.value.lead === true, place.block, place.after, view);
    if (other !== null) return { ok: false, issue: other };
  } else {
    // Nobody knows what `X50` is without a machine, but every reading of `X12.5` is 12.5.
    cls = word.value?.cls ?? null;
    if (outcome.issue.reason !== 'needsMachine' || cls === null || inchFeedUnknown(cls, view, units) || writingOf(cls, view, units) !== 'point') {
      return { ok: false, issue: outcome.issue };
    }
  }
  if (!original) return refuse('noNumber');

  const start = valueStartOf(token);
  const writing = writingOf(cls, view, units);
  // A count of steps stays one: every number of a unit system, and a cycle parameter that takes no point.
  if (cls !== null && cls !== 'count' && (writing === 'scaled' || (cls === 'increment' && !original.hasPoint))) {
    const back = writeBack(
      value,
      original,
      cls,
      view.machine.params,
      units,
      { decimals: 24, trailingZeros: 'drop', keepPoint: true, plusSign: 'keep' },
      { refuseRounding: true },
    );
    if ('error' in back) return refuse(writing === 'unknown' ? 'needsMachine' : 'notExact', writing === 'unknown' ? { word: word.written } : { value });
    return writeNumber(place, start, token.end, countedTexts(back.text, cls), value, row, original.hasPoint);
  }
  const text = styled(value, original, view);
  return writeNumber(place, start, token.end, writing === 'point' ? [pointed(text)] : plainTexts(text, token, view), value, row, original.hasPoint);
}

// ---------------------------------------------------------------------------
// A number, and a word, at a place
// ---------------------------------------------------------------------------

/** How a number without an address is written: the axes decide, because that is where it will go. */
function bareWriting(place: Place): 'plain' | 'point' | 'scaled' | 'unknown' {
  const { view } = place.source;
  const units = unitsAfter(place.after, view.machine);
  const kinds = (['length', 'angle'] as const).map((cls) => writingOf(cls, view, units));
  return (['unknown', 'scaled', 'point'] as const).find((kind) => kinds.includes(kind)) ?? 'plain';
}

/**
 * Why a result does not belong at a place without an address: it is in the other unit system, or the
 * number would belong to the keyword or the text in front of it, whose kind nobody knows.
 */
function bareMismatch(row: ResultRow, place: Place, start: number): CalcIssue | null {
  return wrongBareKind(row, place.content.tokens, start, place.block, place.source.view) ?? wrongUnits(row, place.after, place.source.view);
}

/**
 * Whether a number at `start`…`end` would run into a calculation: a second sign (`X-` and `-5`), or
 * an operator, a bracket or a digit behind it (`X` in front of `-5.`).
 */
function runsIntoNeighbour(place: Place, start: number, end: number, value: DecimalText): boolean {
  const { text, tokens } = place.content;
  if (value.startsWith('-') && /[-+*/^%]/.test(charBefore(text, start).char)) return true;
  const rest = text.slice(end);
  const at = end + (rest.length - rest.trimStart().length);
  if (!/[-+*/^%\d.([]/.test(text[at] ?? ' ')) return false;
  const i = tokens.findIndex((token) => token.start === at);
  return i < 0 || !(tokens[i].kind === 'comment' || closesBlock(tokens, i, place.source.view.profile));
}

/**
 * Fagor: a number behind `head` is no value. `G159=` and `G263=` are codes with a number, `P` in `XP` begins the name
 * of a parameter, and only an axis with a digit is written with `=` (`X2=40`): docs/planning/syntax/syntax-fagor.md,
 * 2.5, 3.1 and 3.3 (8065, p. 32, 35, 46, 81, 139).
 */
const namesByNumber = (head: string, view: InspectView): boolean => view.profile.grammar === 'fagor' && /(?:(?<![A-Z.])G\d+\s*=|(?<![A-Z.])[A-Z]\s*=|(?<![A-Z.])[A-Z]?P)\s*$/i.test(head);

/**
 * Fagor: in a condition `*` is "and" and `+` is "or" (8065, p. 47). Between two comparisons nobody can say which
 * of the two they are: `$IF P1==1+2==P2`.
 */
function mayBeLogic({ text, tokens }: BlockLine, view: InspectView): boolean {
  if (view.profile.grammar !== 'fagor' || !tokens.some((token) => /^\$(?:IF|ELSEIF|WHILE|ENDDO)$/i.test(token.text))) return false;
  return (maskComments(text, view.cp).match(/[=!<>]=|[<>]/g) ?? []).length > 1;
}

/** A plain number over `start`…`end` (the cursor: both the same). */
function placeNumber(place: Place, start: number, end: number, value: DecimalText, row: ResultRow): LineWrite {
  const { source, line, content } = place;
  if (insideComment(content, start, end)) {
    const next = withText(place, start, end, value);
    return { ok: true, line, text: next.text, start, end: start + value.length };
  }
  if (namesByNumber(content.text.slice(0, start), source.view)) return refuse('needsAddress');
  const next = withText(place, start, end, value);
  // Directly behind an address, or behind the `=` of a variable: the value of that word.
  const word = rowWithNumberAt(next.block, line, start, start + value.length);
  if (word !== undefined) {
    const factor = notTheFactor(word, next.block, row, source.view);
    if (factor !== null) return { ok: false, issue: factor };
    // The factor of `M103 F20` is no feed, so no step of a feed counts it.
    const cls = factorOwner(word.token, next.block, source.view) === null ? (word.value?.cls ?? null) : null;
    const units = unitsAfter(place.after, source.view.machine);
    const writing = cls === 'increment' ? 'plain' : writingOf(cls, source.view, units);
    if (writing === 'scaled') return refuse('needsAddress');
    return writeNumber(place, start, end, writing === 'point' ? [pointed(value)] : plainTexts(value, word.token, source.view), value, row);
  }
  // A number by itself: it must not touch another one, a name or a calculation.
  const alone = next.line?.tokens.some((token) => token.kind === 'word' && token.address === undefined && token.start === start && token.end === start + value.length);
  if (alone !== true) return refuse('needsAddress');
  const other = bareMismatch(row, place, start);
  if (other !== null) return { ok: false, issue: other };
  const writing = bareWriting(place);
  if (writing === 'scaled') return refuse('needsAddress');
  if (writing === 'unknown') return refuse('needsMachine', { word: value });
  const written = writing === 'point' ? pointed(value) : value;
  return { ok: true, line, text: withText(place, start, end, written).text, start, end: start + written.length };
}

/** The address a quantity is written with in the state `after`, or why it has none there. */
function addressFor(quantity: ModalQuantity, after: ModalState, view: InspectView): { ok: true; address: string } | { ok: false; issue: CalcIssue } {
  const addresses = view.profile.addresses;
  if (quantity === 'speed' || quantity === 'surface-speed') {
    return addresses?.spindle ? { ok: true, address: addresses.spindle } : refuse('noWord');
  }
  const unit = { 'feed-per-min': 'per-minute', 'feed-per-rev': 'per-rev', 'feed-per-tooth': 'per-tooth' }[quantity];
  if (!addresses?.feed) return refuse('noWord');
  const own = Object.entries(addresses.feedUnitWords ?? {}).find(([, named]) => named === unit);
  if (after.feedUnit !== unit && own !== undefined) return { ok: true, address: own[0] };
  return { ok: true, address: addresses.feed };
}

/** A keyword of these groups steers the program or counts for the control; no speed and no feed stands beside it. */
const NO_WORD_GROUPS: ReadonlySet<string | undefined> = new Set([undefined, 'macro', 'program', 'subprogram']);

// The commands of Sinumerik that are written as a name but are G commands: one of each group may
// stand in a block, beside F, S and M like any G code (840D sl NC-Programmierung 2019, p. 1226 and
// the lists on p. 1232-1244; `N20 S3000 M3 CFC F500 G41`, ONE NC-Programmierung 2020, p. 136). The
// code data gives them no group. TRAORI is none of them: it "must be programmed alone in the block"
// (840D sl Programmierung BS.000508, p. 85), and neither are TRANSMIT, TRACYL and SBLOF.
const G_COMMAND_NAMES: ReadonlySet<string> = new Set(
  (
    'CFC CFTCP CFIN NORM KONT KONTC KONTT BRISK SOFT CUT2D CUT3DC CUT3DCC CUT3DCCD FFWOF FFWON ORIWKS ORIMKS ' +
    'COMPOF COMPON COMPCURV COMPCAD COMPSURF ORIEULER ORIRPY ORIRPY2 ORIVIRT1 ORIVIRT2 ORIVECT ORIAXES ORIPATH ORIPLANE ' +
    'DYNNORM DYNPOS DYNROUGH DYNSEMIFIN DYNFINISH DYNPREC'
  ).split(' '),
);

/** A mode written as a name: known to the code data of the profile, and with nothing in brackets behind it. */
const isModeName = (token: NcToken, view: InspectView): boolean =>
  (token.kind === 'keyword' || token.kind === 'call') && (token.valueText ?? '') === '' && !token.text.includes('(') && G_COMMAND_NAMES.has(upper(token.address ?? token.text)) && lookupCode(view.db, token.address ?? token.text) !== null;

/** The function whose feed a feed word at `at` would be, and whether another M function stands between. */
function functionInFront(place: Place, at: number): { own: FeedFunction; hidden: boolean } | null {
  const infront = (line: number, token: NcToken): boolean => line < place.line || (line === place.line && token.start < at);
  const own = feedFunctions(place.block, place.source.view).findLast(({ line, token }) => infront(line, token));
  if (own === undefined) return null;
  const hidden = [...place.block.lines].some(([line, { tokens }]) =>
    tokens.some((token) => isMFunction(token) && infront(line, token) && (line > own.line || (line === own.line && token.start > own.token.start))),
  );
  return { own, hidden };
}

/** The speed of a tool call given as a cutting speed at `at`, `S(VC=200)`, whole; else null. */
function cuttingSpeedAt(text: string, at: number, view: InspectView): string | null {
  const spindle = upper(view.profile.addresses?.spindle);
  if (view.profile.grammar !== 'klartext' || spindle === '' || !upper(text.slice(at)).startsWith(`${spindle}(`)) return null;
  return /^[^)]*\)?/.exec(text.slice(at))?.[0] ?? null;
}

/** Whether the block already gives the speed or the feed; `start`…`end` of the line is what the word replaces. */
function wordInBlock(place: Place, start: number, end: number, speed: boolean): string | null {
  const { block, line, source } = place;
  const { view } = source;
  // The feed of an M function is not that of the path; one that may be either counts as the path's.
  const owned = new Set(speed ? [] : feedFunctions(place.block, place.source.view).flatMap(({ feed, unclear }) => (feed === null || unclear ? [] : [feed])));
  for (const [n, { text, tokens }] of block.lines) {
    for (const token of tokens) {
      if ((n === line && token.start >= start && token.end <= end) || owned.has(token)) continue;
      if (speed) {
        if (token.kind === 'word' && isMainSpindleWord(token, view)) return token.text;
        // Fagor `S1=500 M3`: M3 turns every spindle whose S stands in the block (8065, p. 130).
        if (view.profile.grammar === 'fagor' && token.kind === 'word' && isAssignmentWord(token) && isSpeedWord(token, view)) return token.text;
        // The speed given as a cutting speed, `S(VC=200)` and `S( VC = 200 )`: the tokenizer has no word for it.
        const cutting = token.kind === 'unknown' ? cuttingSpeedAt(text, token.start, view) : null;
        if (cutting !== null) return cutting;
      } else {
        if (token.kind === 'word' && isFeedWord(view.profile, upper(token.address))) return token.text;
        if (isFeedName(token, view) || isOtherPathFeed(token, view)) return token.text;
      }
    }
  }
  return null;
}

// Klartext blocks that move and that the code data does not describe. They take an F behind the
// positions and the compensation:
//   FL, FLT  `FL IX+10 Y+20 RR F100`, `FLT X+25 LEN 12.5 AN+35 RL F200` (TNC 640 Klartext 892903-18, p. 179)
//   SPL      the feed and the M function are the part of a spline block that can be edited, the F
//            behind the K words (TNC 426-430 Klartext 340 135-17, p. 199-200)
// No manual that was looked at shows an F in FC and FCT; verify.
const KLARTEXT_PATHS: ReadonlySet<string> = new Set(['FL', 'FLT', 'SPL']);
const KLARTEXT_UNSURE: ReadonlySet<string> = new Set(['FC', 'FCT']);

const NO_CONTENT: ReadonlySet<NcToken['kind']> = new Set<NcToken['kind']>(['whitespace', 'comment', 'continuation', 'blockNumber', 'skip', 'label']);

/** The block opens with one of `names`. */
function opensWith(place: Place, names: ReadonlySet<string>): boolean {
  if (place.source.view.profile.grammar !== 'klartext') return false;
  const first = place.block.tokens.find((token) => !NO_CONTENT.has(token.kind));
  return first !== undefined && (first.valueText ?? '') === '' && names.has(upper(first.address ?? first.text));
}

/** A Klartext block with a feed for its own move: a path, or `CYCL CALL POS` (TNC 640 cycles 892905-18, p. 65). */
const movesWithFeed = (place: Place): boolean =>
  opensWith(place, KLARTEXT_PATHS) || blockEntries(place.block.tokens, place.source.view.db).some((entry) => (entry.group === 'motion' && entry.sets?.motion !== undefined) || entry.blockFeed === true);

/**
 * Groups of Heidenhain DIN/ISO whose G or D code makes a block of its own: a calculation with
 * parameters (`D00`), the stock and the program (`G30`), a tool definition (`G99`), a datum shift
 * and the other coordinate cycles (`G54`, `G28`, `G73`, `G72`, `G80`), a cycle and its call. The
 * feed stands "in the T block and in every positioning block" (TNC 640 DIN/ISO 892909-18, p. 124),
 * the speed in the T block (p. 125).
 */
const ISO_OWN_BLOCKS: ReadonlySet<string | undefined> = new Set(['parameter', 'program', 'subprogram', 'tool', 'offset', 'mirror', 'rotation', 'scaling', 'tilt', 'cycle']);

/** The code that makes a DIN/ISO block one that neither moves nor calls a tool, or null. An M function never does. */
function ownBlockCode(place: Place): CodeEntry | null {
  const { view } = place.source;
  if (view.profile.grammar !== 'heidenhain-iso') return null;
  const entries = blockEntries(place.block.tokens, view.db);
  if (entries.some((entry) => entry.sets?.motion !== undefined)) return null;
  return entries.find((entry) => /^[GD]\d/.test(entry.code) && ISO_OWN_BLOCKS.has(entry.group)) ?? null;
}

/** Heidenhain codes that are no move although they have axis words: a pole, a tilted plane, a blank, a function. */
const NO_MOVE = /^(?:FPOL|PLANE|FUNCTION|BLK FORM)/;

/**
 * Whether a DIN/ISO block is one that has the word: the feed stands "in the T block and in every
 * positioning block", the speed in the T block only (TNC 640 DIN/ISO 892909-18, p. 124-125). So a
 * block with only M functions, the circle centre (`I+50 J+50`), `G40` or `G90` alone takes neither.
 * A positioning block has a motion code, an axis word or the polar angle `H` (p. 169). In the
 * tool call the tool may be left out (`T S5000`). The `T` of M124 is a distance.
 */
function isoTakes({ block, source }: Place, speed: boolean): boolean {
  const { view } = source;
  if (view.profile.grammar !== 'heidenhain-iso') return true;
  const entries = blockEntries(block.tokens, view.db);
  const has = (test: (address: string) => boolean): boolean => block.tokens.some((token) => token.kind === 'word' && token.address !== undefined && test(upper(token.address)));
  if (has((address) => address === upper(view.profile.addresses?.tool)) && !entries.some((entry) => entry.code === 'M124')) return true;
  if (speed) return false;
  if (entries.some((entry) => entry.sets?.motion !== undefined)) return true;
  return !entries.some((entry) => NO_MOVE.test(entry.code)) && has((address) => address === 'H' || isAxisWord(view.profile, address));
}

/** Why a block takes no speed or feed: on Heidenhain with the place where the word belongs. */
const wrongBlockOf = ({ source }: Place, speed: boolean): LinkReason => {
  const { grammar } = source.view.profile;
  if (grammar !== 'klartext' && grammar !== 'heidenhain-iso') return 'wrongBlock';
  return speed ? 'speedBlock' : 'feedBlock';
};

/**
 * Whether the block takes a speed or a feed word at all. The program head, a jump, a call, a
 * variable that is set, the arguments of a macro and a code that stands alone do not. In Klartext a
 * block takes only what its opening word takes: the speed where the code data names one (the tool
 * call), the feed there and in the blocks that move.
 */
function takesWord(place: Place, address: string, speed: boolean): boolean {
  const { block, source } = place;
  const { view } = source;
  const entries = blockEntries(block.tokens, view.db);
  const content = block.tokens.filter((token) => !NO_CONTENT.has(token.kind));
  if (entries.some((entry) => entry.wordsAreData === true || entry.alone === true)) return false;
  // Haas: the comment directly behind M95 is the time the machine sleeps, `M95 (hh:mm)` (96-0107, DE 2006, p. 172).
  if (view.db.dialect === 'haas' && entries.some((entry) => entry.code === 'M95')) return false;
  const declared = entries.some((entry) => paramOf(entry, address) !== null);
  if (view.profile.grammar === 'klartext') {
    if (!speed && opensWith(place, KLARTEXT_PATHS)) return true;
    if (content[0]?.kind !== 'keyword') return false;
    return declared || (!speed && movesWithFeed(place));
  }
  for (const [i, token] of content.entries()) {
    if (isModeName(token, view)) continue;
    if (token.kind === 'programMarker' || token.kind === 'call') return false;
    if (token.kind === 'variable' && content[i + 1]?.text === '=') return false;
    if (token.kind === 'keyword') {
      const entry = lookupCode(view.db, token.address ?? token.text);
      if (NO_WORD_GROUPS.has(entry?.group) || entry?.axisWords === 'data') return false;
    }
  }
  // A line that begins with a number, a text or something nobody can read.
  const [first] = content;
  const isWord = (token: NcToken): boolean => token.kind === 'word' && token.address !== undefined && (isAddress(token.address, view) || Object.hasOwn(view.db.addresses, upper(token.address)));
  if (first !== undefined && first.kind !== 'keyword' && !isModeName(first, view) && !isWord(first)) return false;
  if (declared) return true;
  // A code that sets a label (`G98 L5`), a subprogram call and a jump, which name a block or a
  // program. A name in front of the block (`START: M3`) is a label too, and the block stays one.
  const { re } = view.cp;
  const named = block.tokens.some((token) => token.kind === 'label');
  const names = re.outline.filter(({ kind }) => kind === 'subprogram-call' || (kind === 'label' && !named)).map((rule) => new RegExp(rule.re.source, rule.re.flags.replace('g', '')));
  for (const { text } of block.lines.values()) {
    const masked = maskComments(text, view.cp);
    if (names.some((rule) => rule.test(masked))) return false;
    if ([...re.references, ...(re.calls ?? [])].some((rule) => rule.trigger.test(masked))) return false;
  }
  return true;
}

/**
 * Where a Klartext block has its speed or its feed, for a cursor at `at`: behind the tool and its
 * axis in a tool call, and in a block that moves behind the positions, in front of the M functions.
 */
function klartextPlace(place: Place, at: number): number {
  const { tokens } = place.content;
  const content = tokens.filter((token) => !['whitespace', 'comment', 'continuation', 'blockNumber', 'skip'].includes(token.kind));
  if (place.line !== place.block.first || content.length === 0) return at;
  if (movesWithFeed(place)) {
    const m = content.findIndex((token) => token.kind === 'word' && upper(token.address) === 'M');
    return content[m < 0 ? content.length - 1 : Math.max(0, m - 1)].end;
  }
  let head = 1;
  // The tool is a number, a name or a parameter: `5`, `"D10"`, `Q5`, `QS1`.
  while (head < content.length && (content[head].kind === 'string' || content[head].kind === 'variable' || (content[head].kind === 'word' && (content[head].address === undefined || (content[head].valueText ?? '') === '')))) head++;
  return Math.max(at, content[head - 1].end);
}

/**
 * The place for a word where the cursor is at a comment: behind the comments at the end of the block
 * (`M3 (NOTE)|`, `M3 ; NOTE|`) it stands for the end of the block in front of them. Null in the text
 * of a comment, and in a line that has nothing else: a word there is none for the control.
 */
function besideComment(place: Place, at: number): number | null {
  const { content, source } = place;
  const tokens = content.tokens.filter((token) => token.kind !== 'whitespace');
  if (!tokens.some((token) => token.kind === 'comment')) return at;
  if (isGap(tokens.filter((token) => token.kind !== 'skip'))) return null;
  // The comments at the end, with the mark that ends the block.
  const isEnd = (token: NcToken): boolean => token.kind === 'comment' || endsBlock(content.tokens, content.tokens.indexOf(token), source.view);
  const last = tokens.findLast((token) => !isEnd(token));
  const behind = tokens.find((token) => token.kind === 'comment' && token.start >= (last?.end ?? 0));
  if (last !== undefined && behind !== undefined && at >= behind.start + behind.text.trimEnd().length) return last.end;
  return insideComment(content, at, at) ? null : at;
}

/**
 * The end of the mark at the head of a line that carries the block above on (the `$` of Okuma), or 0.
 * A line that does so by its content (`Q201=`) has no mark.
 */
function leadingMark({ text, tokens }: { text: string; tokens: readonly NcToken[] }, view: InspectView): number {
  const re = view.cp.re.continuationStart;
  const found = re === undefined ? null : new RegExp(re.source, re.flags.replace('g', '')).exec(text);
  const first = tokens.find((token) => token.kind !== 'whitespace');
  if (found === null || first === undefined || first.kind === 'variable' || first.kind === 'word' || first.end > found[0].length) return 0;
  return first.end;
}

/** Where a word can stand for a cursor at `at`: behind the word the cursor is in, and inside the block. */
function wordPlace(place: Place, at: number): number {
  const { content, block, line, source } = place;
  const { tokens } = content;
  let to = at;
  const ranges = [...tokens, ...block.words.filter((word) => word.line === line).map((word) => word.token)];
  for (const token of ranges) if (token.kind !== 'whitespace' && token.start < to && to < token.end) to = token.end;
  // Not in front of the mark that carries the block on, the block number or the skip mark.
  to = Math.max(to, leadingMark(content, source.view));
  for (let i = nextContent(tokens, -1); i >= 0; i = nextContent(tokens, i)) {
    if (tokens[i].kind !== 'blockNumber' && tokens[i].kind !== 'skip') break;
    to = Math.max(to, tokens[i].end);
  }
  // Not behind the mark that ends the block or carries it to the next line.
  const close = tokens.findIndex((token, i) => token.kind === 'continuation' || endsBlock(tokens, i, source.view));
  return close > 0 && tokens[close].start < to ? tokens[close].start : to;
}

/** Fagor codes with an S that is no speed: an angle, a factor, an order, a parameter set, a percentage, a coordinate. */
const FAGOR_OWN_S: ReadonlySet<string> = new Set(['M19', 'G72', 'G74', 'G112', 'G130', 'G132', 'G174']);

/**
 * Where a Fagor block has its feed or its speed for a cursor at `at`, or why it takes none there. The
 * pages are those of the 8065 programming manual, Ref. 1309, and of the 8070 cycles, Ref. 0809, as
 * docs/planning/syntax/syntax-fagor.md gives them.
 */
function fagorPlace(place: Place, at: number, speed: boolean): number | CalcIssue {
  const { block, source } = place;
  const { view } = source;
  const word = (speed ? view.profile.addresses?.spindle : view.profile.addresses?.feed) ?? '';
  const wrong: CalcIssue = { reason: 'wrongBlock', params: { word } };
  // A block is either ISO or high-level, "the two are not mixed" (8065, p. 31). `#MCS X30` is an exception with axis words only.
  const first = block.tokens.find((token) => !NO_CONTENT.has(token.kind));
  if (first !== undefined && /^[#$]/.test(first.text)) return wrong;
  if (speed) {
    // `M3.S1` is the function of the spindle S1, whose speed is `S1=` (p. 104, 120-126).
    if (block.tokens.some((token) => token.kind === 'word' && upper(token.address) === 'M' && /^S\d$/i.test(token.index ?? ''))) return wrong;
    // Data in front of the code or behind it: which of the two it would be depends on the order.
    if (blockEntries(block.tokens, view.db).some((entry) => FAGOR_OWN_S.has(entry.code))) return wrong;
  }
  for (const token of block.tokens) {
    const [entry] = blockEntries([token], view.db);
    if (entry === undefined || (entry.group !== 'cycle' && entry.group !== 'subprogram') || at <= token.start) continue;
    // "Words in front of the cycle number are move, feed and speed", and nothing follows the words of the cycle (CY p. 14-15).
    if (entry.sets?.cycle === 'start') return token.start;
    if (entry.sets?.cycle !== undefined) continue;
    // `LL SLOT`, `L SLOT.NC` call a subroutine, `M17` and `M29` end one: none of them has an F.
    if (token.kind !== 'word' || upper(token.address) === 'M') return wrong;
    // Behind `G180` a word is a parameter (8065, p. 226-227), behind `G160` a point or the feed of the pattern (CY p. 47-48).
    return speed ? wrong : { reason: 'ownFeed', params: { word, code: token.text } };
  }
  return at;
}

/** The result as a word, with the profile's address, over `start`…`end`. */
function placeWord(place: Place, start: number, end: number, value: DecimalText, quantity: ModalQuantity, result: ResultRow): LineWrite {
  const { content, line, source, after } = place;
  const { view } = source;
  const named = addressFor(quantity, after, view);
  if (!named.ok) return named;
  const { address } = named;
  // A dwell in revolutions, a speed limit, a spindle position: the word is no speed and no feed here.
  // A line of a data entry (Fanuc `G10 L52` … `G11`) takes values for the control, no feed and no speed.
  if (after.dataEntry !== undefined || after.block.fNotFeed || ((quantity === 'speed' || quantity === 'surface-speed') && (after.block.speedLimit || after.spindleAngle))) {
    return refuse('wrongMode', { word: address });
  }
  const comment = insideComment(content, start, end);
  let ownPlace: number | null = null;
  if (!comment) {
    const speed = quantity === 'speed' || quantity === 'surface-speed';
    if (!speed && opensWith(place, KLARTEXT_UNSURE)) return refuse('otherKind', { word: address, unit: result.unit ?? '' });
    if (view.profile.grammar === 'fagor') {
      const found = fagorPlace(place, start, speed);
      if (typeof found !== 'number') return { ok: false, issue: found };
      if (found !== start && start !== end) return refuse('wrongBlock', { word: address });
      if (found !== start) ownPlace = found;
    }
    const owns = ownBlockCode(place);
    // `G80` and `G72` have an F, but it is that of the machine's rotary axes and a factor.
    if (!speed && (owns?.ownWords ?? []).some((name) => upper(name) === upper(view.profile.addresses?.feed))) return refuse('ownFeed', { word: view.profile.addresses?.feed ?? address, code: owns?.code ?? '' });
    if (owns !== null || !isoTakes(place, speed) || !takesWord(place, address, speed)) return refuse(wrongBlockOf(place, speed), { word: address });
    const owner = speed ? null : functionInFront(place, start);
    if (owner === null) {
      const there = wordInBlock(place, start, end, speed);
      if (there !== null) return refuse('wordThere', { word: there });
    } else {
      const { own, hidden } = owner;
      if (own.feed !== null && !(place.line === own.line && own.feed.start >= start && own.feed.end <= end)) return refuse('wordThere', { word: own.feed.text });
      // A feed per minute, under feed per minute: nothing says what the function makes of another one.
      if (!own.isFeed || hidden || quantity !== 'feed-per-min' || after.feedUnit !== 'per-minute') return refuse('ownFeed', { word: view.profile.addresses?.feed ?? address, code: own.token.text });
      ownPlace = own.line === line ? Math.max(start, own.end) : start;
    }
  }
  const at = ownPlace ?? (view.profile.grammar === 'klartext' ? klartextPlace(place, start) : start);
  const from = start === end && !comment ? wordPlace(place, at) : start;
  const to = start === end ? from : end;
  const front = from > 0 && !/[\s(]/.test(content.text[from - 1]) ? ` ${address}` : address;
  const tail = to < content.text.length && !/[\s)]/.test(content.text[to]) ? ' ' : '';
  if (comment) {
    const text = content.text.slice(0, from) + front + value + tail + content.text.slice(to);
    return { ok: true, line, text, start: from + front.length - address.length, end: from + front.length + value.length };
  }
  // The address first; the number is then written like that of any other word.
  const text = content.text.slice(0, from) + front + tail + content.text.slice(to);
  const numberAt = from + front.length;
  const numberPlace: Place = { ...place, content: { text, tokens: content.tokens } };
  const texts = [value, pointed(value)];
  const next = withText(numberPlace, numberAt, numberAt, value);
  const row = rowWithNumberAt(next.block, line, numberAt, numberAt + value.length);
  const cls = row?.value?.cls ?? null;
  const units = unitsAfter(after, view.machine);
  const writing = writingOf(cls, view, units);
  if (row !== undefined && writing === 'scaled' && cls !== null && cls !== 'count') {
    const other = kindIssue(result, row, cls, false, next.block, after, view);
    if (other !== null) return { ok: false, issue: other };
    const back = writeBack(value, ONE, cls, view.machine.params, units, { decimals: 24, trailingZeros: 'drop', keepPoint: true, plusSign: 'never' }, { refuseRounding: true });
    if ('error' in back) return refuse('notExact', { value });
    texts.splice(0, texts.length, ...countedTexts(back.text, cls));
  } else if (writing === 'point') texts.shift();
  // A feed whose unit the program does not say (no class) is refused by the unit, not by the machine.
  if (row !== undefined && cls === null && quantity.startsWith('feed') && row.value?.storedFeed === undefined) return refuse('wrongMode', { word: address });
  const written = writeNumber(numberPlace, numberAt, numberAt, texts, value, result);
  return written.ok ? { ...written, start: written.start - address.length } : written;
}

// ---------------------------------------------------------------------------
// The commands
// ---------------------------------------------------------------------------

/** Insert at the cursor: `offset` is 0-based. */
export function planInsert(source: ProgramSource, at: { line: number; offset: number }, result: ResultToWrite, asWord: boolean): LineWrite {
  const found = placeAt(source, at.line);
  if (!found.ok) return found;
  const { place } = found;
  const value = roundedValue(result, unitsAfter(place.after, source.view.machine));
  if (roundsToZero(result.row.value, value)) return refuse('roundsToZero');
  if (!asWord && !insideComment(place.content, at.offset, at.offset) && runsIntoNeighbour(place, at.offset, at.offset, value)) return refuse('needsAddress');
  if (!asWord && at.offset < leadingMark(place.content, source.view)) return refuse('needsAddress');
  if (!asWord) return placeNumber(place, at.offset, at.offset, value, result.row);
  if (result.row.word === undefined) return refuse('noWord');
  const offset = besideComment(place, at.offset);
  if (offset === null) return refuse('inComment');
  return placeWord(place, offset, offset, value, result.row.word, result.row);
}

/** Replace the selection: one word keeps its address, anything else is an Insert over the selection. */
export function planReplace(source: ProgramSource, selection: TextSelection, result: ResultToWrite, asWord: boolean): LineWrite {
  if (selection.startLine !== selection.endLine) return refuse('severalLines');
  const { start: from, end, text } = trimmedSpan(selection);
  if (text === '') return refuse('noSelection');
  const found = placeAt(source, selection.startLine);
  if (!found.ok) return found;
  const { place } = found;
  const { view } = source;
  const start = asWord ? from : behindKeyword(place, from, end);
  const quantity = result.row.word;
  const value = roundedValue(result, unitsAfter(place.after, view.machine));
  if (roundsToZero(result.row.value, value)) return refuse('roundsToZero');
  // A speed in rev/min over a whole `S(VC=200)`. The S that is written is in rev/min again, as every
  // plain S of a tool call is (TNC 640 Klartext 892903-18, p. 123).
  if (quantity === 'speed' && cuttingSpeedAt(place.content.text, start, view) === text) return placeWord({ ...place, after: { ...place.after, speedUnit: 'rpm' } }, start, end, value, quantity, result.row);
  const word = wordAround(place.block, place.line, start, end);
  // The arithmetic that is the whole value of a word (`X=10*(2+3)`) gives way to the number.
  const calculation = word !== null && !word.token.value && isPlainArithmetic(text) && standsAlone(place, start, end, text, value);
  if (word !== null && !calculation) return replaceWord(place, word, value, result.row);
  if (!cutsNothing(place.content, start, end) && !calculation && !holdsWholeNumbers(place.content, start, end, view)) return refuse('needsAddress');
  if (asWord && !calculation) {
    return quantity === undefined ? refuse('noWord') : placeWord(place, start, end, value, quantity, result.row);
  }
  if (!calculation && takesAddressAway(place.content, start, end)) return refuse('needsAddress');
  if (!calculation && !insideComment(place.content, start, end) && runsIntoNeighbour(place, start, end, value)) return refuse('needsAddress');
  return placeNumber(place, start, end, value, result.row);
}

/**
 * The place of the number where the range is a keyword with it and nothing else (`MB 50`, `CHF 2`,
 * `DWELL 5`, `RPL=45`): the keyword stays, like the address of a word. Only for a keyword that is
 * known to have one number (`bareNumberKind`); else the start of the range.
 */
function behindKeyword({ block, content, source }: Place, start: number, end: number): number {
  const covered = content.tokens.filter((token) => token.start >= start && token.end <= end && token.kind !== 'whitespace' && token.text !== '=');
  const [first, number] = covered;
  if (covered.length !== 2 || first.start !== start || number.end !== end) return start;
  if (first.kind !== 'keyword' && first.kind !== 'text' && !(first.kind === 'word' && (first.valueText ?? '') === '')) return start;
  const isNumber = number.kind === 'word' && number.address === undefined && !!number.value;
  return isNumber && bareNumberKind(content.tokens, number.start, block, source.view) !== null ? number.start : start;
}

/** What names something when it stands in a block: without it the number behind it, or the one put there, has no meaning. */
const NAMING: ReadonlySet<NcToken['kind']> = new Set<NcToken['kind']>(['variable', 'unknown', 'keyword', 'text', 'call', 'label', 'blockNumber', 'programMarker']);

/**
 * A number over the range would stand in the block without an address: the range covers one, a
 * keyword (`MB`, `REP`), or what reads as a variable where a word stands (Sinumerik `R2.`, a
 * radius). The same behind a `=`, an operator or a bracket is part of a value, and a number can take
 * its place.
 */
function takesAddressAway(content: BlockLine, start: number, end: number): boolean {
  if (insideComment(content, start, end)) return false;
  const { tokens } = content;
  const covered = tokens.filter((token) => token.start < end && token.end > start);
  if (!covered.some((token) => NAMING.has(token.kind) || (token.kind === 'word' && token.address !== undefined))) return false;
  const before = tokens.findLast((token) => token.end <= start && token.kind !== 'whitespace');
  return before?.kind !== 'operator' || /^[)\];]$/.test(before.text);
}

/** The range begins and ends between words, or lies inside a comment. */
function cutsNothing(line: BlockLine, start: number, end: number): boolean {
  if (insideComment(line, start, end)) return true;
  return !line.tokens.some((token) => token.kind !== 'whitespace' && ((token.start < start && start < token.end) || (token.start < end && end < token.end)));
}

// Whether a calculation stands by itself. Nothing here is a list of what binds tighter than a sum
// (`DIV`, `MOD`, `AND`, a function without brackets, whatever the next control adds): the two
// neighbours have to be ones that are known to leave it alone, and anything else is refused.

/**
 * An address that names a value of the block, not a function or an operator of the control: one
 * letter (also `X1`, `IX`), or two that the code data describes (`CR`, `DR`, `FZ`).
 */
function isAddress(name: string, view: InspectView): boolean {
  const address = upper(name);
  if (/^I?[A-Z]\d*$/.test(address)) return true;
  if (!/^[A-Z]{2}\d*$/.test(address)) return false;
  return Object.hasOwn(view.db.addresses, address) || Object.keys(view.profile.addresses?.feedUnitWords ?? {}).some((word) => upper(word) === address);
}

// A comparison binds looser than `+`, so a sum on either side of one stands by itself:
//   Sinumerik   `== <> > < >= <=` have the last priority of all, `+ -` the third, and `<<`, which
//               joins texts, the one before the last (840D sl NC-Programmierung 2019, p. 452)
//   Fanuc       `EQ NE GT GE LT LE` stand between two values, and an expression may be used for
//               either of them (0i-F B-64604EN, p. 343-344); Mazak the same (SmoothG EIA
//               H749PB0026E, p. 410). Haas and Brother write the same conditions; verify.
//   Okuma       a comparison gives a logical value, and `+` takes none (OSP-P300 LG33-019-R22, p. 472)
// Heidenhain formulas have none. `<<` and `>>` are no comparisons.
const COMPARISON_WORDS = ['EQ', 'NE', 'GT', 'GE', 'LT', 'LE'];

const comparisonWords = (view: InspectView): string[] => {
  const known = new Set((view.profile.syntax.keywords ?? []).map(upper));
  return COMPARISON_WORDS.filter((word) => known.has(word));
};

/** A comparison ends with the character in front of `end`. */
function comparisonBefore(text: string, end: number, view: InspectView): boolean {
  const head = text.slice(0, end);
  if (/(?:==|<>|<=|>=|(?:^|[^<])<|(?:^|[^>])>)$/.test(head)) return true;
  const words = comparisonWords(view);
  return words.length > 0 && new RegExp(`(?:^|[^A-Z_])(?:${words.join('|')})$`, 'i').test(head);
}

/** A comparison begins at `at`. */
function comparisonAt(text: string, at: number, view: InspectView): boolean {
  const rest = text.slice(at);
  if (/^(?:==|<>|<=|>=|<(?!<)|>(?!>))/.test(rest)) return true;
  const words = comparisonWords(view);
  return words.length > 0 && new RegExp(`^(?:${words.join('|')})(?![A-Z_])`, 'i').test(rest);
}

/**
 * An address of the block, however long: one the code data describes (`,C`, `LEN`, `LIMS`), a word
 * the block's code takes, or an angle of a tilted plane (`SPA+30`), which the data of Klartext does
 * not list. A formula, and with it a function, stands behind a Q parameter and never in a tilt block.
 */
function isAddressHere(name: string, place: Place): boolean {
  const { view } = place.source;
  const address = upper(name);
  if (isAddress(address, view) || Object.hasOwn(view.db.addresses, address)) return true;
  const entries = blockEntries(place.block.tokens, view.db);
  if (entries.some((entry) => paramOf(entry, address) !== null)) return true;
  return /^[A-Z]{3,}$/.test(address) && entries.some((entry) => entry.group === 'tilt') && lookupCode(view.db, address) === null && !(view.profile.syntax.keywords ?? []).some((word) => upper(word) === address);
}

/** A word of the program flow, which ends the expression in front of it: `GOTOF`, `TO`, `OF`. */
const isFlowWord = (token: NcToken, view: InspectView): boolean => token.kind === 'keyword' && lookupCode(view.db, token.address ?? token.text)?.group === 'program';

/** The block ends with the token: the profile's own mark, or a `;` with nothing behind it but a comment. */
function endsBlock(tokens: readonly NcToken[], i: number, view: InspectView): boolean {
  if (closesBlock(tokens, i, view.profile)) return true;
  return tokens[i].text === ';' && tokens.slice(i + 1).every(({ kind }) => kind === 'whitespace' || kind === 'comment');
}

/** Whether a new word of the block begins with the token at `i`, so that what stands in front of it has ended. */
function beginsWord(tokens: readonly NcToken[], i: number, place: Place): boolean {
  const { view } = place.source;
  const token = tokens[i];
  const text = (k: number): string => tokens[k]?.text ?? '';
  if (token.kind === 'variable') {
    // `R2=3` begins, `R2` alone does not. `R[1]=3` is a variable with an index.
    let next = nextContent(tokens, i);
    if (next >= 0 && tokens[next].kind === 'expression') next = nextContent(tokens, next);
    return text(next) === '=' && text(next + 1) !== '=';
  }
  if (token.kind === 'word' && token.address !== undefined) {
    if (isAssignmentWord(token)) return !/^[^=]*==/.test(token.text);
    if ((token.valueText ?? '') !== '') return isAddressHere(token.address, place);
    // `F AUTO`, `F MAX`: the feed by its name.
    if (isFeedWord(view.profile, upper(token.address))) return /^(?:AUTO|MAX)$/i.test(text(nextContent(tokens, i)));
  }
  if (token.kind !== 'word' && token.kind !== 'keyword') return false;
  const group = lookupCode(view.db, token.text)?.group;
  return group === 'compensation' || group === 'feedmode' || isFlowWord(token, view) || isModeName(token, view);
}

/** The last character in front of `at` that is no blank, with its offset. */
function charBefore(text: string, at: number): { char: string; at: number } {
  const head = text.slice(0, at).trimEnd();
  return { char: head.slice(-1), at: head.length - 1 };
}

/** How far a block is followed over comment lines and empty lines. */
const MAX_GAP = 50;

const isGap = (tokens: readonly NcToken[]): boolean => tokens.every(({ kind }) => kind === 'whitespace' || kind === 'comment' || kind === 'continuation' || kind === 'blockNumber');
const isCarried = (tokens: readonly NcToken[]): boolean => tokens.some(({ kind }) => kind === 'continuation');

/** The tokens of a line, in the block of the place or beside it; null when they are not read. */
const tokensAt = (place: Place, line: number): readonly NcToken[] | null => {
  const inside = place.block.lines.get(line);
  if (inside !== undefined) return inside.tokens;
  const block = readBlock(place.source, line, place.after);
  return block.cut ? null : (block.lines.get(line)?.tokens ?? null);
};

/**
 * Where the block goes on below the line: the first token there that is no mark. Null: it ends in
 * this line. A comment line and an empty line are looked past: whether the control ends a block at
 * one of them is not something to calculate on.
 */
function contentBelow(place: Place): { tokens: readonly NcToken[]; at: number } | 'unread' | null {
  const { block, content, line, source } = place;
  const byStart = source.view.cp.re.continuationStart;
  let carried = isCarried(content.tokens);
  if (!carried && byStart === undefined) return null;
  for (let n = line + 1; n <= source.text.lineCount; n++) {
    if (n > line + MAX_GAP) return 'unread';
    const tokens = tokensAt(place, n);
    if (tokens === null) return 'unread';
    if (isGap(tokens)) {
      carried ||= isCarried(tokens);
      continue;
    }
    const text = source.text.getLine(n) ?? '';
    const starts = byStart !== undefined && new RegExp(byStart.source, byStart.flags.replace('g', '')).test(text);
    if (!carried && !starts && !block.lines.has(n)) return null;
    const mark = leadingMark({ text, tokens }, source.view);
    const at = tokens.findIndex((token) => token.kind !== 'whitespace' && token.kind !== 'comment' && token.start >= mark);
    if (at >= 0) return { tokens, at };
    // Only the mark, or the mark and a comment (`$(NOTE)`): the block may go on further down.
  }
  return null;
}

/** Whether a line above carries its block on into the line, past comment lines and empty lines. */
function carriedFromAbove(place: Place): boolean {
  if (place.line !== place.block.first) return true;
  if (place.source.view.cp.re.continuation === undefined) return false;
  for (let n = place.line - 1; n >= 1; n--) {
    if (n < place.line - MAX_GAP) return true;
    const tokens = tokensAt(place, n);
    if (tokens === null || isCarried(tokens)) return true;
    if (!isGap(tokens)) return false;
  }
  return false;
}

/**
 * The first value of a condition begins at `start`: Sinumerik `IF 10+2>R1`, `WHILE …`, `UNTIL …` without
 * brackets (840D sl NC-Programmierung 2019, p. 452: a comparison has the last priority of all).
 */
const opensCondition = ({ text, tokens }: BlockLine, start: number): boolean => {
  // Only blanks in between: a calculation in brackets is one piece, and the sum may stand further in.
  // The tokenizer keeps a number behind the word with it (`IF 10`).
  return tokens.some((token) => {
    if (!isConditionWord(token)) return false;
    const head = token.start + (token.address ?? token.text).length;
    return head < start && text.slice(head, start).trim() === '';
  });
};

/** What stands in front leaves a sum alone. `signed`: the selection begins with a sign of its own; `value` is the result. */
function openInFront(place: Place, start: number, signed: boolean, value: DecimalText): boolean {
  const { content, source } = place;
  const { view } = source;
  const { text, tokens } = content;
  const before = charBefore(text, start);
  // Nothing in front in this line, or only the block number. In a line that carries a block on, what
  // is in front stands in a line above it, and that is not looked at.
  const first = tokens.find((token) => token.kind !== 'whitespace' && token.kind !== 'blockNumber' && token.kind !== 'skip');
  if (before.char === '' || (first !== undefined && first.start >= start)) return !carriedFromAbove(place);
  /** An opening bracket, a single `=`, a comparison, a comma between arguments: a value starts behind it. */
  const opens = (at: number): boolean => {
    const char = text[at];
    if (comparisonBefore(text, at + 1, view)) return true;
    if (char === '=') return !/[=<>!]/.test(text[at - 1] ?? ' ');
    if (char === ',') return view.profile.syntax.decimalSeparatorAlt !== ',';
    return char === '(' || char === '[';
  };
  /** The address whose value starts at `at`: `X` of `X12.5+3.2`, also where the tokenizer reads the word as one piece. */
  const addressAt = (at: number): boolean => {
    const holder = tokens.find((token) => token.start < at && at <= token.end && (token.kind === 'word' || token.kind === 'unknown'));
    if (holder === undefined) return false;
    const name = text.slice(holder.start, at);
    // `,C5.`: the chamfer and the corner radius of Fanuc are addresses with a comma.
    return /^,?[A-Za-z]+\d*$/.test(name) && (holder.kind === 'unknown' || name === holder.address) && (isAddress(name.replace(',', ''), view) || isAddressHere(name, place));
  };
  if (opens(before.at) || opensCondition(content, start)) return true;
  if (before.char !== '+') return before.at === start - 1 && addressAt(start);
  if (signed || value.startsWith('-')) return false;
  // `+` between two values, or the sign of the first one.
  const left = charBefore(text, before.at);
  if (/[\d.)\]]/.test(left.char)) return true;
  if (tokens.some((token) => token.kind === 'variable' && token.end === left.at + 1)) return true;
  return (left.char !== '' && opens(left.at)) || (left.at === before.at - 1 && addressAt(before.at));
}

/** What stands behind leaves a sum alone. */
function openBehind(place: Place, end: number): boolean {
  const { content, source } = place;
  const { view } = source;
  const { text, tokens } = content;
  // Where the block goes on in another line, a variable that is set or a word has to begin there.
  const nextLine = (): boolean => {
    const next = contentBelow(place);
    if (next === null || next === 'unread') return next === null;
    return beginsWord(next.tokens, next.at, place);
  };
  // A comment in between separates nothing: `10+7 (NOTE) *3` is a product.
  let at = end + (text.slice(end).length - text.slice(end).trimStart().length);
  for (let comment = tokens.find((token) => token.kind === 'comment' && token.start === at); comment !== undefined; comment = tokens.find((token) => token.kind === 'comment' && token.start === at)) {
    const rest = text.slice(comment.end);
    at = comment.end + (rest.length - rest.trimStart().length);
  }
  const char = text[at] ?? '';
  if (char === '') return nextLine();
  if (char === ')' || char === ']' || char === '+' || char === '-') return true;
  if (char === ',') return view.profile.syntax.decimalSeparatorAlt !== ',';
  if (comparisonAt(text, at, view)) return true;
  const i = tokens.findIndex((token) => token.start === at);
  if (i < 0) return false; // inside a calculation the tokenizer keeps as one piece
  if (tokens[i].kind === 'continuation') return nextLine();
  return endsBlock(tokens, i, view) || beginsWord(tokens, i, place);
}

/**
 * Whether the result can stand for the arithmetic without changing what is around it: `2+3` of
 * `10*2+3` and `10+7` of `10+7 MOD 3` cannot, and neither can a negative number behind a sign.
 */
function standsAlone(place: Place, start: number, end: number, text: string, value: DecimalText): boolean {
  const { content, source } = place;
  if (!holdsWholeNumbers(content, start, end, source.view)) return false;
  const signed = /^[+-]/.test(text);
  if (!insideComment(content, start, end)) return !mayBeLogic(content, source.view) && openInFront(place, start, signed, value) && openBehind(place, end);
  // A comment is no block: only the arithmetic itself has to stay right.
  const before = charBefore(content.text, start).char;
  if (/[-*/%^]/.test(before) || (before === '+' && (signed || value.startsWith('-')))) return false;
  // Nor may it cut a number that is written with a comma: `5+2` of `1,5+2`.
  if (/\d,$/.test(content.text.slice(0, start)) || /^,\d/.test(content.text.slice(end))) return false;
  return !/[*/%^]/.test(content.text.slice(end).trimStart()[0] ?? ' ');
}

/** Reasons for which a word has no known value although a sum of its numbers is right in any reading. */
const SAME_MEANING: ReadonlySet<CalcIssue['reason']> = new Set<CalcIssue['reason']>(['needsMachine', 'unknownStep', 'inchFeed', 'mmOrInch']);

/** An operator between two numbers: a number alone, also in brackets, is nothing to calculate. */
const hasOperation = (text: string): boolean => /[\d.)]\s*[-+*/%]/.test(text);

/**
 * Calculate Selection: the result over the arithmetic. `detail` puts an error of the calculation
 * into words.
 */
export function planCalculate(source: ProgramSource, selection: TextSelection, rounding: Rounding, detail: (issue: CalcIssue) => string): LineWrite {
  if (selection.startLine !== selection.endLine) return refuse('severalLines');
  const { start, end, text } = trimmedSpan(selection);
  if (text === '') return refuse('noSelection');
  if (!isPlainArithmetic(text) || !hasOperation(text)) return refuse('notArithmetic');
  const result = evaluateLine(text);
  if (!result.ok) return refuse('cannotCalculate', { detail: detail(result.issue) });
  const found = placeAt(source, selection.startLine);
  if (!found.ok) return found;
  const { place } = found;
  const { view } = source;
  const units = unitsAfter(place.after, view.machine);
  const value = roundDecimal(result.value, rounding[units]);
  if (!standsAlone(place, start, end, text, value)) return refuse('notArithmetic');
  if (roundsToZero(result.value, value)) return refuse('roundsToZero');

  // A sign the first number had stays one, where the control writes it on every number.
  const signed = text.startsWith('+') || (text.startsWith('-') && view.profile.numberFormat?.plusSign === 'signed');
  const written = signed && !value.startsWith('-') ? `+${value}` : value;
  const done = (number: string): LineWrite => ({
    ok: true,
    line: place.line,
    text: withText(place, start, end, number).text,
    start,
    end: start + number.length,
  });
  if (insideComment(place.content, start, end)) return done(written);

  // The numbers of the selection are digits of the program: a point in them is a point in the
  // result, and without one the result counts the same steps they did.
  const hadPoint = text.includes('.');
  const next = withText(place, start, end, written);
  const word = rowWithNumberAt(next.block, place.line, start, start + written.length);
  if (word === undefined || isConditionWord(word.token)) return done(hadPoint && bareWriting(place) !== 'plain' ? pointed(written) : written);
  const cls = word.value?.cls ?? null;
  // A word nobody gave a class may count steps like any other number of the machine.
  const writing = stepUnknown(word.token, next.block, place.after, view) ? bareWriting(place) : writingOf(cls, view, units);
  if (writing !== 'plain' && !hadPoint && value.includes('.')) return refuse('notExact', { value });
  const number = writing !== 'plain' && hadPoint ? pointed(written) : written;
  const last = withText(place, start, end, number);
  const row = rowWithNumberAt(last.block, place.line, start, start + number.length);
  if (row === undefined || codeAddressesOf(view.db).has(upper(row.token.address))) return refuse('notArithmetic');
  const outcome = readProgramWord(row, last.block, place.after, view);
  if (outcome.kind === 'nothing') return refuse('notArithmetic');
  // Where the step or the unit is not known, the result has the one the numbers of the selection had.
  if (outcome.kind === 'note' && !SAME_MEANING.has(outcome.issue.reason)) return { ok: false, issue: outcome.issue };
  const broken = breaksWord(row, last.block, place, outcome.kind === 'value' ? outcome.cls : cls, outcome.kind === 'value' ? outcome.value.value : value, false);
  return broken === null ? done(number) : { ok: false, issue: broken };
}
