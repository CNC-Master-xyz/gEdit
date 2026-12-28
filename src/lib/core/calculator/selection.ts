// What a selection of a program gives the calculator (docs/planning/calculator.md, "Reading a
// selection"). Owner: Program link. Pure and Monaco-free; `app/calculatorLink.ts` calls it.
//
// The words come from `inspectBlock` and their numbers from `readWord`, so the calculator, the
// inspector and the hover never disagree about a word. What this file adds is the choice: which
// word is a value, which one is a note with a reason, and which one is nothing at all.
//
//   value    a number the program holds: a position, a feed, a speed, a tool, a count, a cycle
//            parameter, the number a variable is set to (`#101=5`)
//   note     a word whose number is not known: a variable or a calculation of the control
//            (`variable`), a number whose reading nobody has settled (`needsMachine` without a
//            machine, `unknownStep` with one), a time in the control's smallest step (`timeSteps`),
//            a feed that may count in mm or in inch (`mmOrInch`), the number of a feed stored on
//            the machine (`storedFeed`)
//   nothing  codes, block and program numbers (also where another word names one: `M98 P1000`,
//            `G71 P10 Q20`), labels, keywords, names in quotation marks, comments
//
// No dialect is named here: everything comes from the profile, the code database and the state.

import { blockRange, inspectBlock, MAX_BLOCK_LINES, type InspectedWord, type InspectInput, type InspectView, type ValueUnit } from '$lib/core/codes/inspect';
import { codeAddressesOf, isBuilderCode } from '$lib/core/codes/hoverText';
import { isAssignmentWord, lookupCode } from '$lib/core/codes/lookup';
import type { CodeDb, CodeEntry, CodeParam } from '$lib/core/codes/types';
import { blockEntries, inForceEntries, isFeedWord, paramOf, readWord, unitOfClass, unitsAfter, type WordReading } from '$lib/core/codes/wordValue';
import { canonicalDecimal, resolveValue } from '$lib/core/machines/numbers';
import type { ResolvedClass } from '$lib/core/machines/types';
import { closesBlock } from '$lib/core/nc/blockEnd';
import { maskComments } from '$lib/core/nc/mask';
import { parseNumber } from '$lib/core/nc/numbers';
import { inBlockComment, tokenizeLine } from '$lib/core/nc/tokenizer';
import type { LineState, ModalState, NcToken } from '$lib/core/nc/types';
import { factorOwner } from './feedWords';
import { isPlainArithmetic } from './line';
import type { CalcIssue, ProgramValue, SelectionReading, SkippedWord } from './types';
import { NO_QUANTITY, wordKindOf, type WordKind } from './wordKinds';

/** The lines of a document. */
export type ProgramText = Omit<InspectInput, 'line'>;

/** The state after a line, or null while it is not worked out. */
export type StateAfter = (line: number) => ModalState | null;

/** What the reading and the writing are given: the text, the document's effective view and its states. */
export interface ProgramSource {
  text: ProgramText;
  view: InspectView;
  stateAfter: StateAfter;
  /** Whether a line is longer than `MAX_READ_LINE`: `getLine` answers such a line as empty. */
  tooLong?(line: number): boolean;
}

/** A longer line is not read: a program saved as one line would be read whole on every move. */
export const MAX_READ_LINE = 4000;

/** A selection in whole coordinates: 1-based document lines, 0-based offsets, `end` exclusive. */
export interface TextSelection {
  startLine: number;
  start: number;
  endLine: number;
  end: number;
  /** LF-joined, without the line break of a selection that ends at the start of the next line. */
  text: string;
}

/** At most this many blocks are read at once. The end points of two blocks are step 2. */
export const MAX_SELECTED_BLOCKS = 1;

const refused = (reason: CalcIssue['reason'], params?: Record<string, string>): { kind: 'refused'; issue: CalcIssue } => ({
  kind: 'refused',
  issue: params === undefined ? { reason } : { reason, params },
});

/**
 * The editor's selection as this module reads it, or why it cannot be used. A line break at the
 * end (a click on the line number selects one) belongs to nothing and is left out.
 */
export function toTextSelection(range: {
  startLine: number;
  startColumn: number;
  text: string;
  selections: number;
  crossesJunction?: true;
}): { ok: true; selection: TextSelection } | { ok: false; issue: CalcIssue } {
  if (range.selections > 1) return { ok: false, issue: { reason: 'severalSelections' } };
  const text = range.text.replace(/\n$/, '');
  if (text.trim() === '') return { ok: false, issue: { reason: 'noSelection' } };
  const lines = text.split('\n');
  // The lines are counted in the text: in a channel pane the document lines in between are another channel's.
  if (lines.length > 1 && range.crossesJunction === true) return { ok: false, issue: { reason: 'crossesChannels' } };
  const start = range.startColumn - 1;
  const lastLength = lines[lines.length - 1].length;
  return {
    ok: true,
    selection: {
      startLine: range.startLine,
      start,
      endLine: range.startLine + lines.length - 1,
      end: lines.length === 1 ? start + lastLength : lastLength,
      text,
    },
  };
}

// ---------------------------------------------------------------------------
// The block
// ---------------------------------------------------------------------------

export interface BlockLine {
  text: string;
  tokens: NcToken[];
}

/** One block of the program: its tokens by line, and its rows once the state after it is known. */
export interface ProgramBlock {
  first: number;
  last: number;
  lines: ReadonlyMap<number, BlockLine>;
  /** Every token of the block, over all of its lines: what `readWord` reads a word in. */
  tokens: NcToken[];
  after: ModalState | null;
  /** The rows of `inspectBlock`. */
  words: InspectedWord[];
  /**
   * A line of the block is too long to be read, or the block goes over more lines than are
   * followed: what is here is not the whole block, so nothing may be read from it or built on it.
   */
  cut: boolean;
}

/** Why a block that is not read whole is refused. */
export const CUT_BLOCK: CalcIssue = { reason: 'blockTooLong', params: { max: String(MAX_READ_LINE), lines: String(MAX_BLOCK_LINES) } };

/**
 * Whether the block `first`…`last` found around `line` may be more than what was read. Where a line
 * can carry the block on, that includes the lines beside it: a line that is not read may do so.
 */
function isCut({ text, view, tooLong }: ProgramSource, line: number, first: number, last: number): boolean {
  const joins = view.cp.re.continuation !== undefined || view.cp.re.continuationStart !== undefined;
  if (joins && (line - first >= MAX_BLOCK_LINES || last - line >= MAX_BLOCK_LINES)) return true;
  if (tooLong === undefined) return false;
  for (let n = joins ? Math.max(1, first - 1) : first; n <= (joins ? Math.min(text.lineCount, last + 1) : last); n++) if (tooLong(n)) return true;
  return false;
}

/** The block around `line`. `after` replaces the state read from the source (a line that is only planned). */
export function readBlock(source: ProgramSource, line: number, after?: ModalState): ProgramBlock {
  const { text, view } = source;
  const input: InspectInput = { ...text, line };
  const { first, last } = blockRange(input, view.cp);
  const lines = new Map<number, BlockLine>();
  // `#COMMENT BEGIN` … `#COMMENT END` of Fagor: the lines in between hold no words.
  const comment = inBlockComment((n) => text.getLine(n) ?? '', first, view.cp);
  let state: LineState | undefined = comment ? { continuation: false, comment: true } : undefined;
  for (let n = first; n <= last; n++) {
    const content = text.getLine(n) ?? '';
    const result = tokenizeLine(content, view.cp, state);
    state = result.state;
    lines.set(n, { text: content, tokens: result.tokens });
  }
  const inForce = after ?? source.stateAfter(last);
  return {
    first,
    last,
    lines,
    tokens: [...lines.values()].flatMap((l) => l.tokens),
    after: inForce,
    words: comment ? [] : inspectBlock(input, view, null, inForce).words,
    cut: isCut(source, line, first, last),
  };
}

// ---------------------------------------------------------------------------
// The kinds of number
// ---------------------------------------------------------------------------

function upper(text: string | undefined | null): string {
  return typeof text === 'string' ? text.toUpperCase() : '';
}

/**
 * How a number of class `cls` is written on this document's machine:
 * `plain` as it is, `point` with a decimal point (without one it counts steps), `scaled` as a
 * count of steps whether it has a point or not, `unknown` when nobody has settled it.
 */
export function writingOf(cls: ResolvedClass, view: InspectView, units: 'mm' | 'inch'): 'plain' | 'point' | 'scaled' | 'unknown' {
  if (cls === null || cls === 'count') return 'plain';
  const one = stepValue('1', cls, view, units);
  const pointed = stepValue('1.', cls, view, units);
  if (pointed === null) return 'unknown';
  if (pointed !== '1') return 'scaled';
  return one === '1' ? 'plain' : 'point';
}

/** What a written "1" is worth, or null where that is not settled. */
function stepValue(written: '1' | '1.', cls: ResolvedClass, view: InspectView, units: 'mm' | 'inch'): string | null {
  const literal = parseNumber(written);
  return literal === null ? null : resolveValue(literal, cls, view.machine, view.profile.machineParams, units).value;
}

/**
 * A feed per minute in an inch program on a control whose profile says nothing about how it reads
 * numbers: some count tenths of an inch there and some inches, so the word has no value.
 */
export function inchFeedUnknown(cls: ResolvedClass, view: InspectView, units: 'mm' | 'inch'): boolean {
  // Fagor reads a number as it is written, in millimetres or inches (8065 programming manual, Ref. 1309, p. 32), G70
  // converts the feed in force (p. 59), and the cycles have it "in mm/min or (inch/min)" (8070 cycles, Ref. 0809, PDF p. 84).
  if (view.db.dialect === 'fagor-8065') return false;
  return cls === 'feedPerMin' && units === 'inch' && view.machine.params.numberInput === null;
}

/**
 * What the plain spindle word means in the state `after`: rev/min or a cutting speed. A mill that
 * has written neither code runs in rev/min; on a lathe the power-on state decides, so it is
 * `unknown` until the machine or the program says it.
 */
export function speedUnitOf(after: ModalState, view: InspectView): 'rpm' | 'surface' | 'unknown' {
  if (after.speedUnit !== 'unknown') return after.speedUnit;
  return view.profile.machineType === 'lathe' ? 'unknown' : 'rpm';
}

/** `S`, and the word that names the main spindle by its number (`S1=`, `S[1]=`). */
export function isMainSpindleWord(token: NcToken, view: InspectView): boolean {
  const spindle = upper(view.profile.addresses?.spindle);
  const address = upper(token.address);
  if (spindle === '' || !address.startsWith(spindle)) return false;
  const main = view.profile.addresses?.mainSpindle?.trim() ?? '';
  const named = token.index ?? (isAssignmentWord(token) ? address.slice(spindle.length) : '');
  if (named === '') return address === spindle;
  if (token.index !== undefined && address !== spindle) return false;
  return main !== '' && upper(named.trim()).replace(/^0+(?=\d)/, '') === upper(main).replace(/^0+(?=\d)/, '');
}

/** The unit of a speed word at its place in the program, or null for a word that is no speed there. */
export function speedWordUnit(token: NcToken, after: ModalState, view: InspectView): ValueUnit | null {
  if ((view.profile.addresses?.speedLimitWords ?? []).some((word) => upper(word) === upper(token.address))) return 'rpm';
  // A dwell in revolutions, or a position of the spindle: a number of another kind.
  if (!isMainSpindleWord(token, view) || after.block.fNotFeed || after.spindleAngle || after.dataEntry !== undefined) return null;
  if (after.block.speedLimit) return 'rpm';
  const unit = speedUnitOf(after, view);
  if (unit === 'surface') return unitsAfter(after, view.machine) === 'inch' ? 'ft/min' : 'm/min';
  return unit === 'rpm' ? 'rpm' : null;
}

// ---------------------------------------------------------------------------
// One word
// ---------------------------------------------------------------------------

/** What one word gives. `reading` is there for a word with a number, also when the number is not known. */
export type WordOutcome =
  | { kind: 'value'; value: ProgramValue; cls: ResolvedClass }
  | { kind: 'note'; issue: CalcIssue }
  | { kind: 'nothing' };

const NOTHING: WordOutcome = { kind: 'nothing' };

const note = (reason: 'variable' | 'needsMachine' | 'unknownStep' | 'timeSteps' | 'inchFeed' | 'mmOrInch' | 'storedFeed' | 'wrongMode', word: string): WordOutcome => ({
  kind: 'note',
  issue: { reason, params: { word } },
});

/** The word names a block or a program (`M99 P30`, `M98 P1000`, `G65 P9010`): a number, but no quantity. */
function namesBlockOrProgram(word: InspectedWord, block: ProgramBlock, view: InspectView): boolean {
  const address = upper(word.address);
  if (address === 'N' || address === 'O') return true;
  if (word.param?.programNumber !== undefined) return true;
  const masked = maskComments(block.lines.get(word.line)?.text ?? '', view.cp);
  if (view.cp.re.references.some((rule) => rule.addresses.some((a) => upper(a) === address) && rule.trigger.test(masked))) return true;
  if ((view.cp.re.calls ?? []).some((rule) => upper(rule.address) === address && rule.trigger.test(masked))) return true;
  // A label (`G98 L5`), and a call that is the word itself (`L100`): the program map knows them.
  return view.cp.re.outline.some(({ kind, re }) => {
    if (kind !== 'label' && kind !== 'subprogram-call') return false;
    const match = new RegExp(re.source, re.flags.replace('g', '')).exec(masked);
    if (match === null) return false;
    const text = match.groups?.text ?? match[0];
    const start = match.index + match[0].indexOf(text);
    const { token } = word;
    return kind === 'label' ? start <= token.start && token.end <= start + text.length : start === token.start;
  });
}

/** What the codes say about `address`: those of the block, and those in force behind it. */
export function declaredParams(address: string, block: ProgramBlock, after: ModalState, view: InspectView): { block: CodeParam[]; inForce: CodeParam[] } {
  const want = upper(address);
  const of = (entries: readonly (CodeEntry | null)[]): CodeParam[] => entries.flatMap((entry) => (entry?.params ?? []).filter((param) => upper(param.address) === want));
  const codes = blockEntries(block.tokens, view.db);
  // A name that is a code of its own when it is written with `=` (`FRC=200`).
  const named = codes.some((entry) => entry.code === want) ? null : lookupCode(view.db, address);
  return { block: of([...codes, named]), inForce: of(inForceEntries(after, codes, view.db, view.profile)) };
}

/** A block whose words are the arguments of a macro or values to store, not the program's feed and speed. */
export function wordsAreData(block: ProgramBlock, view: InspectView): boolean {
  return blockEntries(block.tokens, view.db).some((entry) => entry.wordsAreData === true);
}

/** The feed of a cycle that has a word of its own (`Q206`, Okuma `E`): the code data marks it, and gives it no class. */
export function isMarkedFeed(token: NcToken, block: ProgramBlock, after: ModalState, view: InspectView): boolean {
  if (token.address === undefined || isFeedWord(view.profile, upper(token.address))) return false;
  const declared = declaredParams(token.address, block, after, view);
  return (declared.block.length > 0 ? declared.block : declared.inForce).some((param) => param.unit === 'feed');
}

const CLASS_OF_FEED_UNIT: Partial<Record<ModalState['feedUnit'], ResolvedClass>> = {
  'per-minute': 'feedPerMin',
  'per-rev': 'feedPerRev',
  'per-tooth': 'feedPerTooth',
};

const listed = (addresses: readonly string[] | undefined, address: string): boolean => (addresses ?? []).some((entry) => upper(entry) === address);

/** The word is the number a variable is set to (`#101=45000`, `R1=5`): the variable has no step. */
export function isVariableValue(token: NcToken, block: ProgramBlock): boolean {
  return token.kind === 'variable' || block.tokens.some((other) => other.kind === 'variable' && other.start === token.start && other.end <= token.end);
}

/** How the code data names a size or a position it gives no unit. */
const SIZE_LABEL = /\b(?:diameter|size|distance|point)\b/i;

/**
 * Whether a word without a class is a plain number whatever the machine: a variable, a tool, an
 * offset, a speed, a count. Of every other one nobody has said whether it counts steps.
 */
function isPlainNumber(token: NcToken, block: ProgramBlock, reading: WordReading, params: readonly CodeParam[], kind: WordKind | null, view: InspectView): boolean {
  if (isVariableValue(token, block) || kind === 'number' || kind === 'speed') return true;
  if (reading.cls === 'count') return !params.some((param) => param.decimals === true);
  const address = upper(token.address);
  const { addresses } = view.profile;
  const spindle = upper(addresses?.spindle);
  if (spindle !== '' && address.replace(/\d+$/, '') === spindle) return true;
  // `D` and `T` name a size in a few blocks (the hole and the tool of a chamfer cycle).
  if (params.some((param) => param.unit === undefined && SIZE_LABEL.test(param.label))) return false;
  return address === upper(addresses?.tool) || listed(['D', 'H'], address) || listed(addresses?.offsetWords, address) || listed(addresses?.speedLimitWords, address);
}

/**
 * Whether the number of a word without a class can be read in more than one way: a feed while the
 * feed unit is not known, a parameter that codes of the block read in different units, and any
 * word nobody gave a class on a machine that counts steps. Its number is taken only when every
 * reading it can have gives the same value.
 */
function unsettled(token: NcToken, reading: WordReading, block: ProgramBlock, after: ModalState, view: InspectView): boolean {
  if (!token.value) return false;
  const address = upper(token.address);
  const declared = declaredParams(address, block, after, view);
  const params = [...declared.block, ...declared.inForce];
  const units = unitsAfter(after, view.machine);
  const candidates = new Set<ResolvedClass>();
  if (isFeedWord(view.profile, address) || isMarkedFeed(token, block, after, view)) candidates.add('feedPerMin').add('feedPerRev');
  else {
    const kind = wordKindOf(token, block, after, view);
    if (kind === 'length' || kind === 'angle') candidates.add(kind);
    else if (!isPlainNumber(token, block, reading, params, kind, view)) candidates.add('length').add('angle');
  }
  if (reading.cls === null) {
    for (const param of params) if (param.unit !== undefined && param.unit !== 'count' && param.unit !== 'feed') candidates.add(param.unit);
  }
  const written = canonicalDecimal(token.value.raw);
  for (const cls of candidates) {
    if (inchFeedUnknown(cls, view, units)) return true;
    if (resolveValue(token.value, cls, view.machine, view.profile.machineParams, units).value !== written) return true;
  }
  return false;
}

/** Whether a whole number in this word, which nobody gave a class, may count steps of the machine. */
export function stepUnknown(token: NcToken, block: ProgramBlock, after: ModalState, view: InspectView): boolean {
  const one = parseNumber('1');
  const reading = one === null ? null : readWord(token, block.tokens, after, view);
  if (reading === null || one === null || (reading.cls !== null && reading.cls !== 'count')) return false;
  return unsettled({ ...token, value: one }, reading, block, after, view);
}

/** How the code data names a time that is written as a count of the control's smallest time. */
const TIME_LABEL = /^dwell\b|\bmilliseconds?\b|\bthousandths of a second\b|\bms\b/i;

/**
 * A dwell written as a count (Fanuc `G4 P1000`, `P` of a drilling cycle): thousandths of a second
 * on one machine, less on another, and spindle turns on a third. The data gives it no unit, so
 * its number is not taken for one.
 */
export function isTimeCount(token: NcToken, block: ProgramBlock, after: ModalState, view: InspectView): boolean {
  if (token.address === undefined) return false;
  const address = upper(token.address);
  if (blockEntries(block.tokens, view.db).some((entry) => [entry.dwell?.increments ?? []].flat().some((word) => upper(word) === address))) return true;
  const declared = declaredParams(address, block, after, view);
  return (declared.block.length > 0 ? declared.block : declared.inForce).some((param) => param.unit === 'count' && (param.expandRole === 'dwell' || TIME_LABEL.test(param.label)));
}

/**
 * The word as its kind says, where that is not the class of its address: the `Z` of `ROT Z45` is an
 * angle, the `X` of `SCALE X2` a factor, `FZ=` a feed per tooth.
 */
function readAsKind(token: NcToken, reading: WordReading, kind: WordKind | null, view: InspectView, units: 'mm' | 'inch'): WordReading {
  if (NO_QUANTITY.has(kind) && reading.cls !== null && reading.cls !== 'count') {
    return { ...reading, cls: null, value: null, unit: null, readings: [], diameter: null };
  }
  // No control has a step for it, so it stays without a class and gets its unit alone.
  if (kind === 'feed-per-tooth' && reading.cls === null) return { ...reading, unit: unitOfClass('feedPerTooth', units) };
  // The angle of an axis letter that is a size in its cycle (Fagor `G82 … B3`), and the other way round.
  const other = kind === 'angle' && reading.cls === 'length' ? 'angle' : kind === 'length' && reading.cls === 'angle' ? 'length' : null;
  if (other === null || !token.value) return reading;
  const { value, readings } = resolveValue(token.value, other, view.machine, view.profile.machineParams, units);
  return { ...reading, cls: other, value, unit: unitOfClass(other, units), readings, diameter: null };
}

const UNIT_CODES = new WeakMap<CodeDb, Record<'mm' | 'inch', number>>();

/**
 * The Sinumerik codes that switch the feed with the positions: under `G700` it is in inch/min, under `G710` in mm/min,
 * while `G70` and `G71` leave it in the units the machine is set up in (840D sl, NC programming, DE 2019, p. 115, 164-166).
 */
const FEED_UNIT_CODES: Readonly<Record<string, readonly string[]>> = { sinumerik: ['G700', 'G710'], 'sinumerik-mill': ['G700', 'G710'] };

/**
 * Whether a feed may be in the other unit system than the positions: the program has left the units
 * of the machine, the control has more than one code for that, and the one in force is none of those
 * that switch the feed too. The cutting speed under `G96` follows every code (the same, p. 103).
 */
export function feedUnitsUnsure(after: ModalState, view: InspectView): boolean {
  const units = unitsAfter(after, view.machine);
  if (units === view.machine.params.units) return false;
  if (FEED_UNIT_CODES[view.db.dialect]?.includes(after.groups.units?.code ?? '') === true) return false;
  let count = UNIT_CODES.get(view.db);
  if (count === undefined) {
    const codes = view.db.codes.map((entry) => entry.sets?.units);
    count = { mm: codes.filter((u) => u === 'mm').length, inch: codes.filter((u) => u === 'inch').length };
    UNIT_CODES.set(view.db, count);
  }
  return count[units] > 1;
}

const FEED_CLASSES: ReadonlySet<ResolvedClass> = new Set<ResolvedClass>(['feedPerMin', 'feedPerRev', 'feedPerTooth']);

/**
 * The lead of a Sinumerik thread in a word of its own (`G33 K`, `G331 K`): it is read in the units of the program after
 * every one of these codes, like `I`, `J` and `K` (840D sl, NC programming, DE 2019, p. 166, "Gewindesteigung"; only the
 * feeds stay in the units of the machine). The code data gives a feed per revolution to a word other than F for a lead only.
 */
const isLeadWord = (token: NcToken, cls: ResolvedClass, view: InspectView): boolean =>
  cls === 'feedPerRev' && FEED_UNIT_CODES[view.db.dialect] !== undefined && !isFeedWord(view.profile, upper(token.address));

/** An axis letter that the cycle in its block has as a feed (Fagor `G87 … V50`): the class of the axis is not its own. */
const isFeedOfCycle = (token: NcToken, block: ProgramBlock, cls: ResolvedClass, view: InspectView): boolean =>
  cls === 'length' && view.db.dialect === 'fagor-8065' && blockEntries(block.tokens, view.db).some((entry) => paramOf(entry, upper(token.address))?.unit === 'feed');

/** What `word` gives the calculator, in the state after its block. */
export function readProgramWord(word: InspectedWord, block: ProgramBlock, after: ModalState, view: InspectView): WordOutcome {
  const { token, written } = word;
  if (token.kind === 'blockNumber' || token.kind === 'programMarker') return NOTHING;
  // A value of a data entry (Fanuc `G10 L52` … `G11`) has no unit the calculator knows.
  if (word.kind === 'code' || word.kind === 'call' || word.kind === 'data') return NOTHING;
  if (token.kind === 'variable') return note('variable', written);
  if (token.address === undefined) {
    // Text the tokenizer cannot read: a calculation (`X+(Q1+5)`) is said, a stray word is nothing.
    return /\d/.test(written) && /[-+*/()[\]]/.test(written) ? note('variable', written) : NOTHING;
  }
  const valueText = token.valueText ?? '';
  if (valueText === '' || /^[+-]$/.test(valueText)) return NOTHING;
  if (codeAddressesOf(view.db).has(upper(token.address)) || isBuilderCode(token, view.machine)) return NOTHING;
  if (namesBlockOrProgram(word, block, view)) return NOTHING;
  if (!token.value) {
    // A name (`T="DRILL"`), a setting (`VCONST:ON`), a feed written as a word (`Q206=FAUTO`).
    if (token.value === undefined || /^["'<]/.test(valueText) || word.kind !== 'variable') return NOTHING;
    return note('variable', written);
  }

  // The factor of `M103 F20` is a number of per cent, in every unit system; behind another M function nobody knows.
  const factor = factorOwner(token, block, view);
  if (factor !== null) {
    const { raw } = token.value;
    const value = factor.unclear ? null : canonicalDecimal(raw);
    if (value === null) return note('wrongMode', written);
    const place = { line: word.line, start: token.start, end: token.end };
    return { kind: 'value', cls: null, value: { address: token.address, written, value, unit: null, reading: 'as-written', step: null, diameter: false, incremental: false, ...place } };
  }
  const units = unitsAfter(after, view.machine);
  const asClass = readWord(token, block.tokens, after, view);
  if (asClass === null) return NOTHING;
  const kind = wordKindOf(token, block, after, view);
  const reading = readAsKind(token, asClass, kind, view, units);
  if (reading.storedFeed !== undefined) return note('storedFeed', written);
  if (isTimeCount(token, block, after, view)) return note('timeSteps', written);
  const marked = (reading.cls === null || isFeedOfCycle(token, block, reading.cls, view)) && isMarkedFeed(token, block, after, view);
  // A parameter such as `Q206` is a feed per minute; whether it follows a change of the feed unit
  // (`M136`) is not known.
  if (marked && isVariableValue(token, block) && after.feedUnit !== 'per-minute') return note('wrongMode', written);
  // The feed and the speed of a macro call are arguments, whatever the feed unit says.
  const argument = wordsAreData(block, view) && (isFeedWord(view.profile, upper(token.address)) || isMainSpindleWord(token, view));
  const cls = marked ? (CLASS_OF_FEED_UNIT[after.feedUnit] ?? null) : argument ? null : reading.cls;
  const read: WordReading = cls === reading.cls ? reading : { ...reading, cls, value: null, unit: null, readings: [] };
  // No machine and no setting would tell this one; a feed without a class may be a feed per minute as well.
  const feed = marked || (cls === null && isFeedWord(view.profile, upper(token.address)));
  if (inchFeedUnknown(feed ? 'feedPerMin' : cls, view, units)) return note('inchFeed', written);
  if (read.readings.length > 0) return note('needsMachine', written);
  const hasClass = cls !== null && cls !== 'count' && !marked;
  if (hasClass && read.value === null) return note('needsMachine', written);
  // Nobody has said how the machine counts a marked feed either, only what it stands for.
  if (!hasClass && unsettled(token, { ...read, cls: marked ? null : cls }, block, after, view)) {
    // A machine says what a plain feed word means; for the others there is nothing to choose.
    const machineSays = view.machine.id === null || isFeedWord(view.profile, upper(token.address));
    return note(machineSays ? 'needsMachine' : 'unknownStep', written);
  }
  // The angle of `S45 M19` and the factor of `G72 S2` are written with the spindle word (Fagor).
  const isSpeed = kind === null || kind === 'speed' || !isMainSpindleWord(token, view);
  const speedUnit = argument ? null : isSpeed ? speedWordUnit(token, after, view) : kind === 'angle' ? 'deg' : null;
  if (((FEED_CLASSES.has(cls) && !reading.lead && (marked || !isLeadWord(token, cls, view))) || kind === 'feed-per-tooth') && feedUnitsUnsure(after, view)) return note('mmOrInch', written);
  const value = read.value ?? canonicalDecimal(token.value.raw);
  if (value === null) return NOTHING;

  const pointed = hasClass ? stepValue('1.', cls, view, units) : '1';
  const plain = hasClass ? stepValue('1', cls, view, units) : '1';
  const scaled = pointed !== null && pointed !== '1';
  const counted = !scaled && !token.value.hasPoint && plain !== null && plain !== '1';
  return {
    kind: 'value',
    cls,
    value: {
      address: token.address,
      written,
      value,
      unit: (marked ? (unitOfClass(cls, units) as ValueUnit | null) : (read.unit as ValueUnit | null)) ?? speedUnit,
      reading: scaled ? 'scaled' : counted ? 'increments' : 'as-written',
      step: scaled ? pointed : counted ? plain : null,
      diameter: reading.diameter === 'diameter' && (cls === null || cls === 'length'),
      incremental: reading.incremental,
      ...(reading.lead ? { lead: true as const } : {}),
      line: word.line,
      start: token.start,
      end: token.end,
    },
  };
}

// ---------------------------------------------------------------------------
// Arithmetic
// ---------------------------------------------------------------------------

export function nextContent(tokens: readonly NcToken[], from: number, step: 1 | -1 = 1): number {
  for (let i = from + step; i >= 0 && i < tokens.length; i += step) if (tokens[i].kind !== 'whitespace') return i;
  return -1;
}

/** The first offset of a word's value; the end of the word when it has none. */
export function valueStartOf(token: NcToken): number {
  return token.end - (token.valueText ?? '').length;
}

/** Kinds whose digits are a name or a number of the control, never a quantity to calculate with. */
const NO_OPERAND = new Set<NcToken['kind']>(['blockNumber', 'programMarker', 'skip', 'label', 'keyword', 'variable', 'continuation']);

/** Strictly inside a comment: its brackets are not part of the range. */
export function insideComment(line: BlockLine, start: number, end: number): boolean {
  return line.tokens.some((token) => {
    if (token.kind !== 'comment' || start <= token.start || end > token.end) return false;
    // A comment that runs to the end of the line has no closing character to stay in front of.
    return end < token.end || (token.end === line.text.length && !/[)\]}]$/.test(token.text));
  });
}

/** A word with a condition behind it: what follows is a value, and no number of the word (`IF 10+2>R1`, but `LBL 5`). */
export const isConditionWord = (token: NcToken): boolean => token.kind === 'keyword' && /^(?:IF|WHILE|UNTIL)$/i.test(token.address ?? token.text);

/**
 * Whether the range `start`…`end` of the line holds whole numbers: it does not cut into the
 * number of a word, a block number, a variable (`1+2` of `R1+2`) or the name of a function, and
 * it is not the bracket of one (`(30)` of `SIN(30)`).
 */
export function holdsWholeNumbers(line: BlockLine, start: number, end: number, view: InspectView): boolean {
  const { text, tokens } = line;
  if (insideComment(line, start, end)) return !/[A-Za-z0-9_.]/.test(text[start - 1] ?? ' ') && !/[A-Za-z0-9_.]/.test(text[end] ?? ' ');
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i];
    if (token.end <= start || token.start >= end) continue;
    // The first number of a condition is one piece with its word: `IF 10` of `IF 10+2>R1`.
    if (isConditionWord(token) && (token.valueText ?? '') !== '' && start >= valueStartOf(token)) continue;
    if (token.kind === 'comment' || NO_OPERAND.has(token.kind)) return false;
    if (token.kind !== 'word') continue;
    if (token.address !== undefined) {
      if (start < valueStartOf(token)) return false;
      if (codeAddressesOf(view.db).has(upper(token.address)) || lookupCode(view.db, token.address + (token.valueText ?? ''))) return false;
    } else if (tokens[nextContent(tokens, i, -1)]?.kind === 'keyword' && !isConditionWord(tokens[nextContent(tokens, i, -1)])) {
      return false; // the number of a keyword: `LBL 5`, `CYCL DEF 200`
    }
  }
  const holder = tokens.find((token) => token.start <= start && start < token.end);
  const before = text[start - 1] ?? ' ';
  if (/[A-Za-z0-9_.#$"]/.test(before)) {
    // Directly behind an address is where the value of a word starts.
    const atValue = holder?.kind === 'word' && holder.address !== undefined && start === valueStartOf(holder);
    const signed = holder?.kind === 'unknown' && /^[A-Za-z]{1,2}$/.test(text.slice(holder.start, start)) && /[+-]/.test(text[start]);
    if (!atValue && !signed) return false;
  }
  const behind = text[end] ?? ' ';
  // A comment may stand directly behind the number: `#1=10+2(NOTE)`.
  if (/[0-9._#$([]/.test(behind) && !tokens.some((token) => token.kind === 'comment' && token.start === end)) return false;
  return !/[A-Za-z]/.test(behind) || tokens.some((token) => token.end === end);
}

// ---------------------------------------------------------------------------
// The selection
// ---------------------------------------------------------------------------

/** A word that is not taken, with its place: the notes and the values go on the tape in written order. */
export interface PlacedSkip extends SkippedWord {
  start: number;
  end: number;
}

export type PlacedReading = Exclude<SelectionReading, { kind: 'values' }> | { kind: 'values'; values: ProgramValue[]; skipped: PlacedSkip[] };

/**
 * Where the calculation that a variable is set to ends (`#102=#101+2`, `Q1 = +Q2 + +5`), or null
 * when the variable at `at` is not set there. The whole of it is one note, with the index of the
 * variable (`#[100+1]`, `R[1]`).
 */
function assignmentEnd(tokens: readonly NcToken[], at: number, view: InspectView): number | null {
  const isEquals = (i: number): boolean => i >= 0 && tokens[i].kind === 'operator' && tokens[i].text === '=';
  const indexed = tokens[at + 1]?.kind === 'expression';
  const equals = nextContent(tokens, indexed ? at + 1 : at);
  if (!isEquals(equals)) return indexed ? tokens[at + 1].end : null;
  let end = tokens[equals].end;
  for (let i = nextContent(tokens, equals); i >= 0; i = nextContent(tokens, i)) {
    const token = tokens[i];
    const part = token.kind === 'operator' || token.kind === 'expression' || token.kind === 'variable' || (token.kind === 'word' && token.address === undefined);
    if (!part || closesBlock(tokens, i, view.profile)) break;
    if (token.kind === 'variable' && isEquals(nextContent(tokens, i))) break;
    end = token.end;
  }
  return end;
}

/** The part of the selection on `line`. */
function spanOn(selection: TextSelection, line: number, length: number): { start: number; end: number } {
  return { start: line === selection.startLine ? selection.start : 0, end: line === selection.endLine ? selection.end : length };
}

/** The first and the last character of the selection that is no blank, for a selection in one line. */
export function trimmedSpan(selection: TextSelection): { start: number; end: number; text: string } {
  const text = selection.text.trim();
  const start = selection.start + (selection.text.length - selection.text.trimStart().length);
  return { start, end: start + text.length, text };
}

/** Whether the range lies inside one word that has a number of its own. */
function insideNumberWord(block: ProgramBlock, line: number, start: number, end: number): boolean {
  return block.words.some((word) => word.line === line && !!word.token.value && word.token.address !== undefined && word.token.start <= start && end <= word.token.end);
}

/** What the selection gives (see the header): values and notes in written order, arithmetic, or a refusal. */
export function readSelection(source: ProgramSource, selection: TextSelection): PlacedReading {
  const { text, view } = source;
  if (selection.endLine - selection.startLine >= MAX_BLOCK_LINES) return refused('tooLong', { max: String(MAX_SELECTED_BLOCKS) });

  if (selection.startLine === selection.endLine) {
    const span = trimmedSpan(selection);
    const block = readBlock(source, selection.startLine);
    const line = block.lines.get(selection.startLine);
    if (block.cut) return { kind: 'refused', issue: CUT_BLOCK };
    if (
      line !== undefined &&
      isPlainArithmetic(span.text) &&
      !insideNumberWord(block, selection.startLine, span.start, span.end) &&
      holdsWholeNumbers(line, span.start, span.end, view)
    ) {
      return { kind: 'arithmetic', text: span.text };
    }
  }

  // The blocks the selection holds something of; a comment or an empty line is no block.
  const blocks: ProgramBlock[] = [];
  for (let n = selection.startLine; n <= Math.min(selection.endLine, text.lineCount); n++) {
    if (blocks.length > 0 && n <= blocks[blocks.length - 1].last) continue;
    const block = readBlock(source, n);
    if (block.cut) return { kind: 'refused', issue: CUT_BLOCK };
    const holds = [...block.lines].some(([line, { text: content, tokens }]) => {
      if (line < selection.startLine || line > selection.endLine) return false;
      const span = spanOn(selection, line, content.length);
      return tokens.some(
        (token) => token.start < span.end && token.end > span.start && token.kind !== 'whitespace' && token.kind !== 'comment' && token.kind !== 'continuation',
      );
    });
    if (holds) blocks.push(block);
    if (blocks.length > MAX_SELECTED_BLOCKS) return refused('tooLong', { max: String(MAX_SELECTED_BLOCKS) });
  }
  const block = blocks[0];
  if (block === undefined) return refused('noNumber');
  if (block.after === null) return refused('stateNotReady');

  const values: ProgramValue[] = [];
  const skipped: PlacedSkip[] = [];
  for (const [line, { text: content, tokens }] of block.lines) {
    if (line < selection.startLine || line > selection.endLine) continue;
    const span = spanOn(selection, line, content.length);
    const touches = (start: number, end: number): boolean => start < span.end && end > span.start;
    /** Everything up to here belongs to a calculation that is a note already. */
    let covered = 0;
    const skip = (start: number, end: number, issue?: CalcIssue): void => {
      const written = content.slice(start, end);
      skipped.push({ written, line, start, end, issue: issue ?? { reason: 'variable', params: { word: written } } });
      covered = end;
    };
    const rows = new Map(block.words.filter((word) => word.line === line).map((word) => [word.token.start, word]));
    tokens.forEach((token, i) => {
      if (token.start < covered) return;
      const word = rows.get(token.start);
      const end = word?.token.end ?? token.end;
      if (!touches(token.start, end)) return;
      if (token.kind === 'expression') return skip(token.start, end);
      if (word === undefined || block.after === null) return;
      if (word.token.kind === 'variable') return skip(token.start, assignmentEnd(tokens, i, view) ?? end);
      const outcome = readProgramWord(word, block, block.after, view);
      if (outcome.kind === 'value') values.push(outcome.value);
      else if (outcome.kind === 'note') skip(token.start, end, outcome.issue);
      covered = end;
    });
  }
  if (values.length === 0 && skipped.length === 0) return refused('noNumber');
  return { kind: 'values', values, skipped };
}

