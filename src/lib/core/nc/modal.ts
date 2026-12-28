// The TypeScript modal interpreter and its index (Phase 3 plan §6.1, Phase 2 plan §7.4 and
// AD-19). Implemented by P3.1.
//
// What it does, in one paragraph: it reads the same state out of a program as the Rust
// interpreter the built-in commands run on (`src-tauri/crates/gedit-nc/src/modal.rs`), rule for
// rule (AD-19 rules 1-12,
// the defined cycle of §7.4 and rule 11b, the cycle a word in front of it makes modal
// (Sinumerik `MCALL`), rules 13-17, the speed-limit bound, indexed assignment words,
// the main spindle by number, rule 18 for the data lines of a Fanuc `G10 L52`), driven by the **effective** compiled profile and code
// database it is given and by no dialect name. The reference is `tests/fixtures/modal/**`, every
// golden unchanged (`modal.golden.test.ts`), and the per-line parity check
// `tests/unit/modalStates.slow.test.ts`, which runs this interpreter over every golden's program
// and every owner-public program and compares the state after every line with the crate's
// states (`tests/fixtures/modal-states`).
//
// Where this file departs from a literal transcription of the Rust interpreter, it does so for speed
// and never for meaning (each is pinned by a test):
//   - a written code is looked up through a small memo, and only when its first letter can
//     start a code of the database at all: `X10.123` never reaches `normalizeCode` (three
//     regex replaces), so a line of coordinates costs no regex call here (`modal.test.ts`
//     pins the regex calls per line);
//   - the codes of a block are collected once per `update`, not again for rule 11's
//     positioning check;
//   - the per-line state lives in one plain record (`Inner`), so `snapshot`/`restore` are a
//     structured copy of it.
//
// What it does **not** follow, on purpose and as in the Rust crate (P3a prelude, decision 7): the
// master spindle a program switches with `SETMS(n)`, and the Okuma `G141` spindle selection.
// A plain `S` is the master spindle's speed, whichever spindle that is. Following them is a
// later decision for both languages at once, with goldens.
//
// `ModalIndex` keeps a snapshot every `every` lines (1,000), so `stateAfter(n)` replays at
// most 999 lines (exactly `every` for the line of a snapshot an edit has just dropped, read
// from the snapshot before it); an edit drops the snapshots at and after its first changed line, and the
// owner of the index (`app/modalService.ts`) rebuilds the rest in idle chunks
// (`buildSome`). A reader never waits for the build: a line no snapshot within `every` lines
// covers yet answers `null` (AD-33). No worker (P1 AD-12).

import { axisWordsOf, lookupCode, normalizeCode } from '$lib/core/codes/lookup';
import type { CodeDb, CodeEntry, CodeSets } from '$lib/core/codes/types';
import type { CompiledProfile, FeedUnit } from '$lib/core/profiles/types';
import type { ParamSource } from '$lib/core/machines/types';
import { dataEntryOf, dataEntryStep, type DataEntryRule, type KnownDataEntry } from './dataEntry';
import { maskComments } from './mask';
import { tokenizeLine } from './tokenizer';
import { namesNoTool, nextTool } from './nextTool';
import { isAssignment, isSuffixed, numberedSpeed, spindleAngleWords, spindleNumber } from './spindleAngle';
import { putsAway, unreadTool } from './unreadTool';
import type { LineState, ModalState, ModalValue, NcToken, WordSeen } from './types';

/** How many lines lie between two snapshots of a `ModalIndex` (Phase 2 plan AD-19). */
export const SNAPSHOT_EVERY = 1000;

/** The most lines one `statesAfter` call answers for (Phase 3 plan §6.1). */
export const STATES_MAX = 1000;

/**
 * Thrown by a placeholder implementation. Nothing throws it since P3.1; it stays exported
 * because the parity harness names it.
 */
export class ModalNotImplemented extends Error {
  constructor(what: string) {
    super(`${what}: the TypeScript modal interpreter is not implemented yet (P3.1)`);
    this.name = 'ModalNotImplemented';
  }
}

// ---------------------------------------------------------------------------
// Reading one entry and one token (the twins of the helpers of the Rust crate's `modal.rs`)
// ---------------------------------------------------------------------------

/** What a value or a group reads as while nothing has said anything. */
const UNKNOWN = 'unknown';

/** Rule 15: the tool axis a bare axis letter names → the working plane. */
const PLANE_OF_TOOL_AXIS: Readonly<Record<string, 'XY' | 'ZX' | 'YZ'>> = { Z: 'XY', Y: 'ZX', X: 'YZ' };

/** The written codes of the memo, at most; past it the memo starts over (a bound, not an LRU). */
const MEMO_MAX = 4096;

const LETTERS = /^[A-Za-z]+$/;
const DIGITS = /^[0-9]+$/;

/** A Python `float()` literal (`+0`, `-0.000`, `1_0e2`, `.5`), without `inf`/`nan`, which are never zero (`py_float` in `modal.rs` reads the same set). */
const PY_FLOAT = /^[+-]?(?:\d(?:_?\d)*(?:\.(?:\d(?:_?\d)*)?)?|\.\d(?:_?\d)*)(?:[eE][+-]?\d(?:_?\d)*)?$/;

/** `_is_zero`: a value written as a plain number that is zero; anything else is not. */
function isZero(value: string): boolean {
  const text = value.trim();
  if (!PY_FLOAT.test(text)) return false;
  return Number(text.replace(/_/g, '')) === 0;
}

/** `_is_identity` (P4a fix B1, NC-15): a value written as a plain number equal to `identity`. */
function isIdentity(value: string, identity: number): boolean {
  const text = value.trim();
  if (!PY_FLOAT.test(text)) return false;
  return Number(text.replace(/_/g, '')) === identity;
}

/** `same_spindle`: `1` and `01` name the same spindle; a letter is compared without case. */
function sameSpindle(written: string, main: string): boolean {
  const a = written.trim();
  const b = main.trim();
  if (DIGITS.test(a) && DIGITS.test(b)) return Number.parseInt(a, 10) === Number.parseInt(b, 10);
  return a !== '' && a.toUpperCase() === b.toUpperCase();
}

/** `names_main_spindle`: `S1=900` / `S[1]=900` while `addresses.mainSpindle` is 1 (P10, decision 3). */
function namesMainSpindle(token: NcToken, speedAddress: string, mainSpindle: string | null): boolean {
  if (mainSpindle === null || mainSpindle.trim() === '' || token.kind !== 'word' || !token.address) return false;
  const speed = speedAddress.toUpperCase();
  const address = token.address.toUpperCase();
  if (token.index !== undefined) return address === speed && sameSpindle(token.index, mainSpindle);
  if (!isAssignment(token) || !address.startsWith(speed) || address === speed) return false;
  return sameSpindle(address.slice(speed.length), mainSpindle);
}

/** The machining cycles that a call runs and the code data does not describe. */
const MACHINING_CYCLES = new Set([
  1, 3, 4, 5, 6, 15, 16, 27, 28, 29, 39, 210, 211, 212, 213, 214, 215, 230, 231, 272, 273, 274, 275, 276, 286, 287, 292, 810, 811, 812,
  813, 814, 815, 820, 821, 822, 823, 824, 830, 831, 832, 840, 841, 842, 850, 851, 852, 860, 861, 862, 870, 871, 872, 880, 883,
]);

/** The cycles that work where they are defined, besides the touch probe cycles 400 to 499 and 1400 to 1499. */
const DEFINITION_CYCLES = new Set([239, 270, 271, 285, 600, 601, 800, 801, 1000, 1001, 1002, 1030, 1032, 1033]);

/**
 * `numbered_cycle` in `modal.rs`, which names the manual pages: what a cycle that the code data
 * does not describe is to the next call, by its number. `null` for one that works where it is
 * defined and so leaves the cycle that a call runs.
 */
function numberedCycle(number: string | undefined): 'machining' | 'unread' | null {
  const whole = (number ?? '').split('.')[0];
  const n = /^[+-]?[0-9]+$/.test(whole) ? Number(whole) : NaN;
  if (DEFINITION_CYCLES.has(n) || (n >= 400 && n <= 499) || (n >= 1400 && n <= 1499)) return null;
  return MACHINING_CYCLES.has(n) ? 'machining' : 'unread';
}

/** `SEL CYCLE` names a program that the next cycle call runs (TNC 640 cycles p. 66). */
const SELECTS_CYCLE = /SEL\s+CYCLE/i;

/** `_next_code_token`: the next token that is not whitespace. */
function nextCodeToken(tokens: readonly NcToken[], start: number): NcToken | undefined {
  for (let i = start; i < tokens.length; i++) if (tokens[i].kind !== 'whitespace') return tokens[i];
  return undefined;
}

/** The number of the keyword code at `tokens[i]`, its own or the one in the next token (`CYCL DEF` + `207`). */
function keywordNumber(tokens: readonly NcToken[], i: number): string | undefined {
  const own = tokens[i].valueText;
  if (own !== undefined) return own;
  const next = nextCodeToken(tokens, i + 1);
  return next !== undefined && next.address === undefined ? next.valueText : undefined;
}

/** `_zero_words_of`: the angle words of `frameZeroWords`, upper case. */
function zeroWordsOf(entry: CodeEntry): string[] {
  const words = entry.frameZeroWords;
  if (!Array.isArray(words)) return [];
  return words.filter((word) => typeof word === 'string' && word !== '').map((word) => word.toUpperCase());
}

/**
 * A code with `frameZeroWords` that opens its frame without any of them: it stands in a block of
 * its own (`alone`), and nothing says that the bare code ends the frame (`frameWithoutValues`).
 */
function opensWithoutZeroWords(entry: CodeEntry): boolean {
  return entry.alone === true && entry.frame === 'open' && entry.frameWithoutValues !== 'close';
}

/** `_identity_of` (P4a fix B1, NC-15): the value at which the `frameZeroWords` read as no frame; 0 without `frameIdentity`. */
function identityOf(entry: CodeEntry): number {
  const value = entry.frameIdentity;
  if (typeof value === 'string' && value.trim() !== '') {
    const n = Number(value.trim());
    if (Number.isFinite(n)) return n;
  }
  return 0;
}

/** `_PLAIN_NUMBER`: a number written plainly, a sign, digits and a point (no variable, no exponent). */
const PLAIN_NUMBER = /^[+-]?(?:\d+\.?\d*|\.\d+)$/;

/** `_split_call_args` (D6-5): the arguments of a call as written, stripped; commas inside quotes or brackets do not split. */
function splitCallArgs(text: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let quoted = false;
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (ch === '"') quoted = !quoted;
    else if (quoted) continue;
    else if (ch === '(' || ch === '[') depth++;
    else if (ch === ')' || ch === ']') depth--;
    else if (ch === ',' && depth === 0) {
      out.push(text.slice(start, i).trim());
      start = i + 1;
    }
  }
  out.push(text.slice(start).trim());
  return out;
}

/** `_arg_reads_none` (D6-5): an argument written at the value at which it reads as no frame. */
function argReadsNone(value: string, kind: 'zero' | 'onesDigit'): boolean {
  if (!PLAIN_NUMBER.test(value)) return false;
  if (kind === 'zero') return Number(value) === 0;
  const unsigned = value.replace(/^[+-]/, '');
  const dot = unsigned.indexOf('.');
  const whole = dot >= 0 ? unsigned.slice(0, dot) : unsigned;
  const fraction = dot >= 0 ? unsigned.slice(dot + 1) : '';
  if (/[^0]/.test(fraction) || whole === '') return false;
  return whole[whole.length - 1] === '0';
}

/** `_zero_args_of` / `_close_args_of` (D6-5): the call arguments, by place, with `frameZero` / `frameCloses`. */
function zeroArgsOf(entry: CodeEntry): [number, 'zero' | 'onesDigit'][] {
  return (entry.params ?? []).flatMap((p, i) => (p.frameZero === 'zero' || p.frameZero === 'onesDigit' ? [[i, p.frameZero] as [number, 'zero' | 'onesDigit']] : []));
}
function closeArgsOf(entry: CodeEntry): [number, string][] {
  return (entry.params ?? []).flatMap((p, i) => (typeof p.frameCloses === 'string' && p.frameCloses !== '' ? [[i, p.frameCloses] as [number, string]] : []));
}

/** `zero_call_closes` (D6-5, the call twin of M10-2): the call's arguments read as no frame. */
export function zeroCallCloses(entry: CodeEntry, argsText: string | undefined): boolean {
  if (argsText === undefined) return false;
  const zeros = zeroArgsOf(entry);
  const closes = closeArgsOf(entry);
  if (zeros.length === 0 && closes.length === 0) return false;
  const args = splitCallArgs(argsText);
  for (const [i, text] of closes) if (i < args.length && args[i] === text) return true;
  if (zeros.length === 0) return false;
  return zeros.every(([i, kind]) => i < args.length && argReadsNone(args[i], kind));
}

/**
 * 5h-29: the one word of the entry that the block writes, with `=` and with the text that closes
 * the frame (`frameCloses`), as the arguments `zeroCallCloses` reads by their place; or null. Only
 * an address of several letters is written so; `G72 S1` is not.
 */
function closingWord(entry: CodeEntry, tokens: readonly NcToken[]): string | null {
  const params = entry.params ?? [];
  if (closeArgsOf(entry).length === 0 || tokens.some((token) => token.kind === 'operator')) return null;
  const words = tokens.filter((token) => token.kind === 'word' && isAssignment(token) && (token.address ?? '').length > 1 && params.some((p) => p.address === token.address?.toUpperCase()));
  if (words.length !== 1) return null;
  const place = params.findIndex((p) => p.address === words[0].address?.toUpperCase());
  return ','.repeat(place) + (words[0].valueText ?? '');
}

/** `_empty_closes_of`: the sub-block number whose empty block closes the code's group. */
function emptyClosesOf(entry: CodeEntry | null): string | null {
  const value = entry?.frameEmptyCloses;
  return typeof value === 'string' && DIGITS.test(value) ? value : null;
}

/** `axis_words_of`: `'data'` for a block whose axis words are values, not a position. */
function axisWordsAreData(entry: CodeEntry | null): boolean {
  if (entry === null) return false;
  return entry.wordsAreData === true || entry.axisWords === 'data';
}

/** `_head_of`: the letters a code starts with (`G` of `G84.2`, `CYCL` of `CYCL DEF 207`), upper case. */
function headOf(code: string): string {
  const text = code.trim().toUpperCase();
  let end = 0;
  while (end < text.length) {
    const c = text.charCodeAt(end);
    if (c < 65 || c > 90) break;
    end++;
  }
  return text.slice(0, end);
}

/** Rule 16: a code that owns words behind it (`ownWords`), and those addresses, upper case. */
type Owner = { readonly code: string; readonly words: ReadonlySet<string>; readonly before: boolean };

function seen(token: NcToken, line: number): WordSeen {
  return { valueText: token.valueText ?? '', line, variable: token.value === undefined || token.value === null };
}

function nonEmpty(value: unknown): string | null {
  return typeof value === 'string' && value !== '' ? value : null;
}

function record(value: unknown): Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>) : {};
}

// ---------------------------------------------------------------------------
// The interpreter
// ---------------------------------------------------------------------------

/** How deep nested macro calls are followed (`argumentsBehind`). */
const MACRO_CALLS_MAX = 16;

/** A code that opens or closes a frame (`facts.framed` in `modal.rs`). */
function framed(entry: CodeEntry): boolean {
  return zeroWordsOf(entry).length > 0 || entry.frame === 'open' || entry.frame === 'close' || entry.frameWithoutValues === 'close';
}

type Cycle = { code: string; line: number; pitchFeed: boolean };
type Frame = { code: string; line: number; group: string | null; nonzero?: string[] };
type Block = ModalState['block'];
type Units = ModalState['units'];
type Diameter = NonNullable<ModalState['diameter']>;
type Tool = NonNullable<ModalState['tool']>;

/** Everything `update` carries from one line to the next (and nothing it does not). */
interface Inner {
  groups: Record<string, ModalValue>;
  feedUnitGroup: string;
  feedUnitWord: string | null;
  speedUnit: ModalState['speedUnit'];
  plane: ModalState['plane'];
  distance: ModalState['distance'];
  tool: Tool | null;
  lastTool: Tool | null;
  /** `lastTool` is written the way `toolCall.ignore` says a tool is unloaded (`T0`). */
  lastToolUnload: boolean;
  feed: WordSeen | null;
  speed: WordSeen | null;
  /** `sets.spindleWord: 'angle'` in force: the plain spindle word is a position, not a speed. */
  spindleAngle: { code: string; line: number; position: string | null } | null;
  speedLimit: WordSeen | null;
  activeCycle: Cycle | null;
  definedCycle: Cycle | null;
  modalCall: { code: string; line: number } | null;
  /** Rule 11b: the cycle a `'call-modal-next'` word made modal (Sinumerik `MCALL CYCLE81(…)`). */
  mcall: Cycle | null;
  /**
   * The modal macro calls in force, the last one written last; followed only where the database
   * has `argumentsBehind` (Fanuc `G66.1`).
   */
  macroCalls: readonly { entry: CodeEntry; line: number }[];
  /** The words of the block are the arguments of a macro, on its own code or on one of an earlier block. */
  blockMacro: boolean;
  /** The words of the block are the arguments of a macro call of an earlier block. */
  blockArguments: boolean;
  frames: Frame[];
  /** `frameFromStart`: an earlier block wrote a position. */
  positionWritten: boolean;
  tcp: { code: string; line: number; group: string | null } | null;
  modalAmbiguous: string | null;
  units: Units;
  /** The units of `F` where a code switched those of the positions alone; null: the same units. */
  feedUnits: Units | null;
  diameter: Diameter | null;
  /** The line just applied ends in a continuation: the next one is the same block. */
  continued: boolean;
  block: Block;
  blockAmbiguous: string | null;
  /** The block started the drilling cycle in force (`keepsCycle: 'start-block'`). */
  blockStarted: boolean;
  blockDwell: string | null;
  blockRun: Cycle | null;
  blockDefined: Cycle | null;
  blockUpper: boolean;
  blockLower: boolean;
  /** The spindle whose speed is in force (`''` the plain `S`), and the one the program named as the main one, or null. */
  speedSpindle: string;
  /** The spindles with a speed of the program, while it names no main one. */
  speedNames: readonly string[];
  mainNamed: string | null;
  /** Rule 16: the last code of the block that owns words; it lasts to the end of the block. */
  blockOwner: Owner | null;
  /**
   * Rule 17 (P4b fix batch 3, NC-6): the feed and the feed unit word in force before a
   * `blockFeed` block (Klartext `CYCL CALL POS … F300`), put back when the next block starts;
   * null while no such block is open (`_feed_back`).
   */
  feedBack: { feed: WordSeen | null; unitWord: string | null } | null;
  /**
   * Rule 17b: the code of a group before a code that a colon ties to a `blockFeed` code
   * (DIN/ISO `G79:G01 X+3`), put back when the next block starts; null when there is none.
   */
  groupBack: { group: string; value: ModalValue | null } | null;
  /** Rule 18: the next line stands in a data entry (Fanuc `G10 L52` … `G11`). */
  dataOpen: boolean;
  /** Rule 18: the line just applied stands in one, the line with the end code included. */
  dataLine: boolean;
}

function emptyBlock(): Block {
  return { cycle: null, pitchFeed: false, speedLimit: false, fNotFeed: false, toolChange: false };
}

function copyOf<T extends object | null>(value: T): T {
  return value === null ? value : ({ ...value } as T);
}

function cloneInner(s: Inner): Inner {
  const groups: Record<string, ModalValue> = {};
  for (const key of Object.keys(s.groups)) groups[key] = { ...s.groups[key] };
  return {
    ...s,
    groups,
    tool: copyOf(s.tool),
    lastTool: copyOf(s.lastTool),
    feed: copyOf(s.feed),
    speed: copyOf(s.speed),
    spindleAngle: copyOf(s.spindleAngle),
    speedLimit: copyOf(s.speedLimit),
    activeCycle: copyOf(s.activeCycle),
    definedCycle: copyOf(s.definedCycle),
    modalCall: copyOf(s.modalCall),
    mcall: copyOf(s.mcall),
    frames: s.frames.map((f) => (f.nonzero === undefined ? { ...f } : { ...f, nonzero: [...f.nonzero] })),
    tcp: copyOf(s.tcp),
    units: { ...s.units },
    feedUnits: copyOf(s.feedUnits),
    diameter: copyOf(s.diameter),
    block: { ...s.block },
    blockRun: copyOf(s.blockRun),
    blockDefined: copyOf(s.blockDefined),
    feedBack: s.feedBack === null ? null : { feed: copyOf(s.feedBack.feed), unitWord: s.feedBack.unitWord },
    groupBack: s.groupBack === null ? null : { group: s.groupBack.group, value: copyOf(s.groupBack.value) },
  };
}

/** The opaque snapshot type; only `ModalInterpreter.restore` reads it. */
interface Snapshot {
  readonly inner: Inner;
}

/** Walks a program line by line and keeps what is in force (§7.4, AD-19). */
export class ModalInterpreter {
  private readonly cp: CompiledProfile;
  private readonly db: CodeDb;
  private readonly feedAddress: string;
  private readonly speedAddress: string;
  private readonly mainSpindle: string | null;
  private readonly feedUnitWords: Map<string, string>;
  private readonly speedLimitWords: Set<string>;
  private readonly axes: Set<string>;
  private readonly toolFromLast: boolean;
  /** D3-4c: `toolFrom: 'last-before'`, the tool line loads the `T` written before it. */
  private readonly toolFromBefore: boolean;
  /** T113, rule 7: `toolCall.tool` names the tool axis (Klartext); `_axis_aware`. */
  private readonly axisAware: boolean;
  /** How the program map and the tool list compare two stations (`toolList.collapseOffsetDigits`). */
  private readonly collapseOffsets: boolean;
  private readonly hasDistance: boolean;
  /** The database has a code that makes the spindle word a position (`sets.spindleWord`). */
  private readonly hasSpindleWords: boolean;
  private readonly hasBareFrames: boolean;
  /** D6-5: a call that reads as no frame at its zero arguments (`frameZero`, `frameCloses`). */
  private readonly hasZeroCalls: boolean;
  private readonly hasZeroFrames: boolean;
  private readonly hasAxisFrames: boolean;
  /** The database has a code that ends a frame the program may have started in (`frameFromStart`). */
  private readonly hasStartFrames: boolean;
  /** The database has a code whose `S` and `F` are for something else (`ratesFor`). */
  private readonly hasRatesFor: boolean;
  /** The database has a code whose arguments go on in the blocks behind it (`argumentsBehind`). */
  private readonly hasArgumentsBehind: boolean;
  /** The group of the modal macro calls (`G66`, `G66.1`, `G67`), where the database has `argumentsBehind`. */
  private readonly macroGroup: string | null;
  /** Behind a `G67` that ended an inner macro call: the call around it, in force again. */
  private outerCall: { entry: CodeEntry; line: number } | null = null;
  /** The letters that write a position: the axes without the incremental ones (`U`, `W`). */
  private readonly positionLetters: Set<string>;
  /** `addresses.incremental`: the axis an incremental address moves (`H` moves `C`). */
  private readonly twinAxes: Map<string, string>;
  private readonly hasEmptyCloses: boolean;
  /** Rule 11b: the database has a `'call-modal-next'` word at all (only then is a block searched for one). */
  private readonly hasModalNext: boolean;
  /** The database has cycles that are defined and called (Heidenhain). */
  private readonly hasDefinitions: boolean;
  /** Such cycles are `G` codes (DIN/ISO). */
  private readonly hasGDefinitions: boolean;
  /** Rule 17: the database has a `blockFeed` code at all (only then is a block searched for one). */
  private readonly hasBlockFeed: boolean;
  /** The units the program starts in: those a control reads `F` in where a code switches the positions alone. */
  private basicUnits: Units = { value: 'unknown', line: 0, assumed: false };
  /** The database has a code that names the main spindle (`namesMainSpindle`). */
  private readonly namesSpindle: boolean;
  /**
   * The words that give a cutting speed with their own value (`sets.speedUnit: 'surface'` on an
   * address: Klartext `VC:120`, Sinumerik `SVC=100`), upper case.
   */
  private readonly surfaceWords: Set<string>;
  /** The modal groups with a code that switches the radius compensation on (`G41`, Okuma `G44`). */
  private readonly compGroups: Set<string>;
  /** Rule 11b: the block being applied holds a `'call-modal-next'` word. */
  private modalNext = false;
  /** The first letters a code of the database starts with, normalized: `G`, `M`, `C` (`CYCL DEF`, `CYCLE81`). */
  private readonly heads: Set<string>;
  /** Written code → entry (or null), for the codes `heads` lets through. */
  private readonly memo = new Map<string, CodeEntry | null>();
  /** Rule 16: the entries that own words; empty for a database without any (every ISO one). */
  private readonly owners = new Map<CodeEntry, Owner>();
  /** Rule 16: the first letters of the owners' written forms. */
  private readonly ownerHeads = new Set<string>();
  /** Rule 16: the words of the line just applied that a code of its block owns. */
  private owned: Map<NcToken, string> | null = null;
  /** The database has an M function that owns the speed word: `M19 S45`, an angle. */
  private orients = false;
  /** Rule 18: the data entry the profile declares (`dataEntry.ts`), or null. */
  private readonly dataEntry: DataEntryRule | null;
  private s!: Inner;

  // Per block, filled by `readValues` and read in the same `update` only (`_read_values`).
  private axisPlane = false;
  private callsBare = new Map<string, boolean>();
  /** D6-5: what each call of the block writes between its brackets. */
  private callArgs = new Map<string, string>();
  private blockValues = false;
  /** Rule 13 (`frameZeroWords`): the block's words, `[value, incremental]`; a word without a value has `''`. */
  private blockWords = new Map<string, [string, boolean]>();
  /** P4a integration (plan §7 #299): the profile's incremental prefix (Klartext `I`), for cycle 10's `IROT`. */
  private readonly zeroPrefix: string;
  private blockSubs = new Map<string, string>();
  private readonly hasStandIns: boolean;
  /** 5h-29: a code whose frame a word can close (Okuma `G171 AHP=4`) -> the code that ends its group (`G136`). */
  private readonly ends = new Map<CodeEntry, string>();

  /** The **effective** compiled profile and database of the document (AD-31). */
  constructor(cp: CompiledProfile, db: CodeDb) {
    this.cp = cp;
    this.db = db;
    this.dataEntry = dataEntryOf(cp);
    const profile = record(cp.profile);
    const addresses = record(profile.addresses);
    this.feedAddress = nonEmpty(addresses.feed)?.toUpperCase() ?? 'F';
    this.speedAddress = nonEmpty(addresses.spindle)?.toUpperCase() ?? 'S';
    const main = addresses.mainSpindle;
    this.mainSpindle = typeof main === 'string' && main.trim() !== '' ? main.trim() : null;
    this.feedUnitWords = new Map();
    for (const [word, unit] of Object.entries(record(addresses.feedUnitWords))) this.feedUnitWords.set(word.toUpperCase(), String(unit));
    const limits = addresses.speedLimitWords;
    this.speedLimitWords = new Set(Array.isArray(limits) ? limits.filter((w): w is string => typeof w === 'string').map((w) => w.toUpperCase()) : []);
    const axes = addresses.axes;
    this.axes = new Set(Array.isArray(axes) ? axes.filter((a): a is string => typeof a === 'string' && a !== '').map((a) => a.toUpperCase()) : []);
    const toolFrom = record(profile.toolCall).toolFrom;
    this.toolFromBefore = toolFrom === 'last-before';
    // Both read the `T` words of every line, not only those of the tool lines.
    this.toolFromLast = toolFrom === 'same-line-or-last' || this.toolFromBefore;
    // T113: read off the pattern as written in the profile, as the program map reads it.
    const toolSource = record(profile.toolCall).tool;
    this.axisAware = typeof toolSource === 'string' && toolSource.includes('(?<axis>');
    this.collapseOffsets = record(profile.toolList).collapseOffsetDigits === true;

    const codes = Array.isArray(db.codes) ? db.codes : [];
    this.hasDistance = codes.some((e) => e.sets?.distance === 'absolute' || e.sets?.distance === 'incremental');
    this.hasSpindleWords = codes.some((e) => e.sets?.spindleWord !== undefined);
    this.hasBareFrames = codes.some((e) => e.frameWithoutValues === 'close');
    this.hasZeroCalls = codes.some((e) => zeroArgsOf(e).length > 0 || closeArgsOf(e).length > 0);
    this.hasZeroFrames = codes.some((e) => zeroWordsOf(e).length > 0);
    this.hasAxisFrames = codes.some((e) => e.frameByAxis === true);
    for (const entry of codes) {
      if (entry.group === undefined || closeArgsOf(entry).length === 0) continue;
      const end = codes.find((e) => e.group === entry.group && e.modal === true && e.frame === 'close');
      if (end !== undefined) this.ends.set(entry, end.code);
    }
    this.hasStandIns = this.ends.size > 0 || codes.some((e) => e.actsAs !== undefined);
    this.hasStartFrames = codes.some((e) => e.frameFromStart === true);
    this.hasRatesFor = codes.some((e) => e.ratesFor !== undefined);
    this.twinAxes = new Map();
    for (const [letter, axis] of Object.entries(record(addresses.incremental))) if (typeof axis === 'string') this.twinAxes.set(letter.toUpperCase(), axis.toUpperCase());
    this.macroGroup = codes.find((e) => e.argumentsBehind === true)?.group ?? null;
    this.hasArgumentsBehind = this.macroGroup !== null;
    const twins = new Set(Object.keys(record(addresses.incremental)).map((letter) => letter.toUpperCase()));
    this.positionLetters = new Set([...this.axes].filter((letter) => !twins.has(letter)));
    const prefix = record(profile.syntax).incrementalPrefix;
    this.zeroPrefix = typeof prefix === 'string' && prefix.length === 1 ? prefix.toUpperCase() : '';
    this.hasEmptyCloses = codes.some((e) => emptyClosesOf(e) !== null);
    this.hasModalNext = codes.some((e) => e.sets?.cycle === 'call-modal-next');
    this.hasDefinitions = codes.some((e) => e.sets?.cycle === 'define');
    this.hasGDefinitions = codes.some((e) => e.sets?.cycle === 'define' && /^G\d/.test(e.code));
    this.hasBlockFeed = codes.some((e) => e.blockFeed === true);
    this.namesSpindle = codes.some((e) => e.namesMainSpindle === true);
    this.surfaceWords = new Set(codes.flatMap((e) => (e.sets?.speedUnit === 'surface' && LETTERS.test(e.code) ? [e.code.toUpperCase()] : [])));
    this.compGroups = new Set(codes.flatMap((e) => (e.sets?.radiusComp === 'on' && typeof e.group === 'string' ? [e.group] : [])));
    this.heads = new Set();
    for (const entry of codes) {
      const words = Array.isArray(entry.ownWords)
        ? entry.ownWords.filter((w): w is string => typeof w === 'string' && w.trim() !== '').map((w) => w.trim().toUpperCase())
        : [];
      if (words.includes(this.speedAddress) && entry.code?.startsWith('M')) this.orients = true;
      if (words.length > 0) this.owners.set(entry, { code: entry.code ?? '', words: new Set(words), before: entry.ownWordsBefore === true });
      for (const code of [entry.code, ...(entry.aliases ?? [])]) {
        if (typeof code !== 'string' || code === '') continue;
        const key = normalizeCode(code);
        if (key !== '') this.heads.add(key[0]);
        if (words.length > 0 && key !== '') this.ownerHeads.add(headOf(key));
      }
    }
    this.reset();
  }

  /** The entry of a written code, following aliases (`_entries.get(normalize_code(code))`). */
  private entryOf(written: string): CodeEntry | null {
    if (written === '') return null;
    // Only a code whose normalized form starts with a letter some code starts with can be
    // one; `normalizeCode` upper-cases and trims, and every written code here starts with an
    // address, a keyword or an identifier.
    const head = written.trimStart().charAt(0).toUpperCase();
    if (!this.heads.has(head)) return null;
    const known = this.memo.get(written);
    if (known !== undefined) return known;
    const entry = lookupCode(this.db, written);
    if (this.memo.size >= MEMO_MAX) this.memo.clear();
    this.memo.set(written, entry);
    return entry;
  }

  // -- the power-on state ---------------------------------------------------

  /** The power-on state: `modal.initial`, `modal.units`, `modal.diameter`, assumed, with `from` (rule 8). */
  reset(): void {
    const modal = record(record(this.cp.profile).modal);
    const sources = record(modal.sources);
    this.s = {
      groups: {},
      feedUnitGroup: UNKNOWN,
      feedUnitWord: null,
      speedUnit: 'unknown',
      plane: 'unknown',
      // Rule 8: a database that declares no distance code at all leaves one reading.
      distance: this.hasDistance ? 'unknown' : 'absolute',
      tool: null,
      lastTool: null,
      lastToolUnload: false,
      feed: null,
      speed: null,
      spindleAngle: null,
      speedLimit: null,
      activeCycle: null,
      definedCycle: null,
      modalCall: null,
      mcall: null,
      macroCalls: [],
      blockMacro: false,
      blockArguments: false,
      frames: [],
      positionWritten: false,
      tcp: null,
      modalAmbiguous: null,
      units: { value: 'unknown', line: 0, assumed: false },
      feedUnits: null,
      speedSpindle: '',
      speedNames: [],
      mainNamed: null,
      diameter: null,
      continued: false,
      block: emptyBlock(),
      blockAmbiguous: null,
      blockStarted: false,
      blockDwell: null,
      blockRun: null,
      blockDefined: null,
      blockUpper: false,
      blockLower: false,
      blockOwner: null,
      feedBack: null,
      groupBack: null,
      dataOpen: false,
      dataLine: false,
    };
    this.owned = null;
    const fromOf = (key: string): ParamSource | undefined => {
      const source = sources[key];
      return typeof source === 'string' ? (source as ParamSource) : undefined;
    };
    const withFrom = <T extends object>(value: T, from: ParamSource | undefined): T => (from === undefined ? value : { ...value, from });

    const initial = modal.initial;
    if (typeof initial === 'object' && initial !== null && !Array.isArray(initial)) {
      const table = initial as Record<string, unknown>;
      for (const group of Object.keys(table).sort()) {
        const code = table[group];
        if (group === '' || typeof code !== 'string') continue;
        this.s.groups[group] = withFrom({ code, line: 0, assumed: true }, fromOf(group));
        // The power-on code carries its own meaning: a lathe that powers on in `G99` powers on
        // in feed per revolution, and the derived units have to say so from line 0 on.
        this.applySets(this.entryOf(code)?.sets, 0, true);
      }
    }
    // `modal.units` and `modal.diameter` are what `applyMachine` wrote (AD-31): the authority.
    const units = modal.units;
    if (units === 'mm' || units === 'inch') this.s.units = withFrom({ value: units, line: 0, assumed: true }, fromOf('units'));
    this.s.feedUnits = null;
    this.basicUnits = { ...this.s.units };
    const diameter = modal.diameter;
    if (diameter === 'on' || diameter === 'off' || diameter === 'absolute-only') {
      this.s.diameter = withFrom<Diameter>({ mode: diameter, line: 0, assumed: true }, fromOf('diameter'));
    }
  }

  // -- one block --------------------------------------------------------------

  /**
   * Applies one line. `tokens` from `tokenizeLine` with the state of the line before,
   * `line` 1-based, `masked` the line from `maskComments` (the tool rule reads it; an empty
   * `masked` skips the tool rule, as in the Rust crate).
   *
   * Whether the line continues the block above by a marker at its **start**
   * (`syntax.continuationStart`, Okuma `$`; P2 §7.16 #27) the interpreter asks its own
   * profile, on the line the tokens give back — the text `continues_block` reads in the Rust
   * crate's `lex.rs`, so a comment holding the marker's look-ahead (`%`) reads alike in both languages.
   */
  update(tokens: NcToken[], line: number, masked: string): void {
    const s = this.s;
    const start = this.cp.re.continuationStart;
    let continued = false;
    if (start !== undefined) {
      let text = '';
      for (const token of tokens) text += token.text;
      continued = start.test(text);
    }
    const sameBlock = s.continued || continued;
    s.continued = tokens.some((token) => token.kind === 'continuation');
    if (!sameBlock) {
      if (s.feedBack !== null) {
        // Rule 17: the feed of a `blockFeed` block was that block's alone.
        s.feed = s.feedBack.feed;
        s.feedUnitWord = s.feedBack.unitWord;
        s.feedBack = null;
      }
      if (s.groupBack !== null) {
        // Rule 17b: the move of `G79:G01` was that block's alone.
        const { group, value } = s.groupBack;
        if (value === null) delete s.groups[group];
        else s.groups[group] = value;
        s.groupBack = null;
      }
      this.clearBlock();
    }
    if (this.dataEntry !== null && this.dataLine(tokens, line, this.dataEntry)) return;

    // Two passes, because a block is not a sentence: every code of the block is applied
    // before a single address word is read (rules 4 and 6 depend on it).
    this.axisPlane = false;
    this.readValues(tokens);
    const codes = this.hasArgumentsBehind ? this.followMacroCalls(tokens, line, this.writtenCodes(tokens)) : this.writtenCodes(tokens);
    // Rule 11b: a `'call-modal-next'` word ends the modal call in force; the cycle written
    // behind it in the same block (if any) becomes the new one.
    this.modalNext = this.hasModalNext && codes.some((code) => this.entryOf(code)?.sets?.cycle === 'call-modal-next');
    if (this.modalNext) s.mcall = null;
    if (this.hasBlockFeed && s.groupBack === null) s.groupBack = this.tiedGroup(tokens);
    if (this.hasDefinitions) this.applyUndescribed(tokens, line, masked);
    for (const code of codes) this.applyCode(code, line);
    if (this.outerCall !== null && this.macroGroup !== null) {
      s.groups[this.macroGroup] = { code: this.outerCall.entry.code, line: this.outerCall.line, assumed: false };
      this.outerCall = null;
    }
    if (this.hasStartFrames && !s.positionWritten) s.positionWritten = this.writesPosition(tokens, codes);
    if (this.hasBlockFeed && s.feedBack === null && codes.some((code) => this.entryOf(code)?.blockFeed === true)) {
      // Rule 17: what is in force before the block's own feed word is read.
      s.feedBack = { feed: s.feed, unitWord: s.feedUnitWord };
    }
    if (this.axisPlane) this.applyToolAxis(tokens);
    this.applyModalCall(tokens, codes);
    if (this.owners.size > 0) {
      // Rule 16: only a block with an owner in force or a code that owns words is walked.
      if (s.blockOwner !== null || codes.some((code) => this.isOwner(code)) || tokens.some(isSuffixed)) this.markOwned(tokens);
      else this.owned = null;
    }
    let elsewhere = s.blockArguments;
    if (s.blockArguments) s.blockMacro = true;
    if (this.hasRatesFor) {
      for (const code of codes) {
        const rates = this.entryOf(code)?.ratesFor;
        if (rates !== undefined) elsewhere = true;
        if (rates === 'macro') s.blockMacro = true;
      }
    }
    if (!elsewhere) this.applyWords(tokens, line);
    // The `T` of a macro call is a variable of the macro (`G65 P9010 T5`: #20).
    if (masked !== '' && !s.blockMacro) this.applyTool(tokens, masked, line);
  }

  /**
   * `argumentsBehind`: between Fanuc `G66.1` and `G67` every block is read as if `G65` with the
   * same program stood in front of it. Its words are arguments and are not executed, but every G
   * code that is not of one block (group 00) takes effect for the blocks behind it (B-64694EN,
   * p. 486-487, groups p. 63-65; Mazak H740PB6043G, p. 284: the G codes are executed). So a modal
   * code counts, and one with a frame too (`applyUnreadFrame`). The calls nest, and each `G67`
   * ends the last one, of `G66` as well (B-64694EN, p. 483-484). Answers the codes of the block
   * that count (`follow_macro_calls`).
   */
  private followMacroCalls(tokens: readonly NcToken[], line: number, codes: string[]): string[] {
    const s = this.s;
    if (tokens.find((token) => token.kind !== 'whitespace')?.kind === 'programMarker') s.macroCalls = [];
    const inside = (): boolean => s.macroCalls.some(({ entry }) => entry.argumentsBehind === true);
    s.blockArguments = inside();
    for (const code of codes) {
      const entry = this.entryOf(code);
      if (entry?.modal !== true || entry.group !== this.macroGroup) continue;
      // Deeper than gEdit follows them nobody knows which call a `G67` ends: from there on the
      // words stay arguments.
      const lost = s.macroCalls.length === MACRO_CALLS_MAX;
      if (entry.wordsAreData === true) {
        if (!lost) s.macroCalls = [...s.macroCalls, { entry, line }];
        this.outerCall = null;
      } else {
        if (!lost) s.macroCalls = s.macroCalls.slice(0, -1);
        s.blockArguments = inside();
        this.outerCall = s.macroCalls.at(-1) ?? null;
      }
    }
    if (!s.blockArguments) return codes;
    return codes.filter((code) => {
      if (!/^g/i.test(code)) return false;
      const entry = this.entryOf(code);
      return entry !== null && (entry.modal === true || framed(entry));
    });
  }

  /**
   * Rule 18: true when the line stands in a data entry (Fanuc `G10 L52` … `G11`), and then it is
   * done. Its words are values the control stores (`T101 S3000 F200` fills the tool table), no
   * modes, no feed, no speed and no tool. Of the line that ends the entry only its codes count.
   */
  private dataLine(tokens: NcToken[], line: number, rule: DataEntryRule): boolean {
    const s = this.s;
    let text = '';
    // The text is read only behind an opening block: most programs never have one.
    if (s.dataOpen) for (const token of tokens) text += token.text;
    const step = dataEntryStep(s.dataOpen, text, tokens, this.cp, rule);
    s.dataOpen = step.after;
    s.dataLine = step.inside;
    if (!step.inside) return false;
    this.axisPlane = false;
    this.modalNext = false;
    this.owned = null;
    if (!step.after) {
      this.readValues([]);
      for (const code of this.writtenCodes(tokens)) this.applyCode(code, line);
    }
    return true;
  }

  private clearBlock(): void {
    const s = this.s;
    const block = s.block;
    block.cycle = null;
    block.pitchFeed = false;
    block.speedLimit = false;
    block.fNotFeed = false;
    block.toolChange = false;
    s.blockAmbiguous = null;
    s.blockStarted = false;
    s.blockDwell = null;
    s.blockRun = null;
    s.blockDefined = null;
    s.blockUpper = false;
    s.blockLower = false;
    s.blockOwner = null;
    s.blockMacro = false;
    s.blockArguments = false;
  }

  /**
   * Rule 16 (B1, NC-01; `_mark_owned`): marks the words of the line that a code of its block
   * owns. In written order: a word under an address the owner in force names is owned (and no
   * code itself); a code whose entry has `ownWords` becomes the owner for the rest of the block,
   * continued lines included. An assignment word is not owned, and a word in front of the code
   * only where the entry says so (`ownWordsBefore`, D7.7: Fagor `S45 M19`).
   */
  private markOwned(tokens: readonly NcToken[]): void {
    const s = this.s;
    let owned: Map<NcToken, string> | null = null;
    let owner = s.blockOwner;
    const heads = this.ownerHeads;
    for (let i = 0; i < tokens.length; i++) {
      const token = tokens[i];
      let entry: CodeEntry | null = null;
      if (token.kind === 'word') {
        const address = token.address ?? '';
        if (address === '' || (isAssignment(token) && !isSuffixed(token))) continue;
        const upper = address.toUpperCase();
        if (owner !== null && owner.words.has(upper)) {
          (owned ??= new Map()).set(token, owner.code);
          continue;
        }
        if (!heads.has(headOf(upper))) continue;
        entry = this.entryOf(address + (token.valueText ?? ''));
      } else if (token.kind === 'call') {
        const name = token.address ?? '';
        if (name === '' || !heads.has(headOf(name))) continue;
        entry = this.entryOf(name);
      } else if (token.kind === 'keyword') {
        const name = token.address || token.text;
        if (!heads.has(headOf(name))) continue;
        let number = token.valueText;
        if (number === undefined) {
          const next = nextCodeToken(tokens, i + 1);
          if (next !== undefined && next.address === undefined && next.valueText !== undefined) number = next.valueText;
        }
        entry = this.entryOf(this.joinedCode(name, number) ?? name);
      } else {
        continue;
      }
      if (entry !== null) {
        const found = this.owners.get(entry);
        if (found !== undefined) {
          owner = found;
          if (found.before) {
            for (const word of tokens.slice(0, i)) {
              if (word.kind === 'word' && !isAssignment(word) && found.words.has((word.address ?? '').toUpperCase()) && !owned?.has(word)) (owned ??= new Map()).set(word, found.code);
            }
          }
        }
      }
    }
    s.blockOwner = owner;
    this.owned = owned;
  }

  /**
   * Rule 17b: the group, with its code so far, of a modal code that a colon ties to a `blockFeed`
   * code in front of it (DIN/ISO `G79:G01 X+3 Y+4 Z+5`: the way the call goes to its position), or
   * null. That code is part of the call: it says how this block moves, and the code in force
   * before it goes on behind the block (iTNC 530 DIN/ISO, SW 340 490-04, p. 303-304: the block
   * gives the start position of one cycle, and its feed is for that way alone).
   */
  private tiedGroup(tokens: readonly NcToken[]): { group: string; value: ModalValue | null } | null {
    for (let i = 2; i < tokens.length; i++) {
      const [call, colon, code] = [tokens[i - 2], tokens[i - 1], tokens[i]];
      if (colon.text !== ':' || call.kind !== 'word' || code.kind !== 'word') continue;
      if (this.entryOf((call.address ?? '') + (call.valueText ?? ''))?.blockFeed !== true) continue;
      const entry = this.entryOf((code.address ?? '') + (code.valueText ?? ''));
      const group = nonEmpty(entry?.group);
      if (entry?.modal === true && group !== null) return { group, value: this.s.groups[group] ?? null };
    }
    return null;
  }

  /** The M function owns the speed word, which is then an angle (`M19 S45`). */
  private orientsSpindle(code: string): boolean {
    const entry = this.entryOf(code);
    return entry !== null && this.owners.get(entry)?.words.has(this.speedAddress) === true;
  }

  /** Rule 16: whether a written code of the block is one that owns words. */
  private isOwner(code: string): boolean {
    const entry = this.entryOf(code);
    return entry !== null && this.owners.has(entry);
  }

  /** Rule 16: the code that owns `token`, a word of the line just applied, or null. */
  ownerOf(token: NcToken): string | null {
    return this.owned?.get(token) ?? null;
  }

  /**
   * The codes that a word of the block stands for beside its own entry, in the order they act: the
   * ones of `actsAs` (5h-30, Okuma `G151`), and the code that ends the group where a word closes
   * the frame (5h-29, `G171 AHP=4` ends the Y mode as `G136`).
   */
  private standsFor(code: string, tokens: readonly NcToken[]): string[] {
    const entry = this.entryOf(code);
    if (entry === null) return [];
    const out = [...(entry.actsAs ?? [])];
    const end = this.ends.get(entry);
    if (end !== undefined && zeroCallCloses(entry, closingWord(entry, tokens) ?? undefined)) out.push(end);
    return out;
  }

  /**
   * `_written_codes`: every code the block writes, in written order. A word whose address
   * cannot start a code of the database (`X10.`) is left out here already: it would be an
   * unknown code (rule 9), and every reader of this list ignores those. Behind a code that
   * stands for others (`actsAs`) follow those.
   */
  private writtenCodes(tokens: readonly NcToken[]): string[] {
    const out: string[] = [];
    for (let i = 0; i < tokens.length; i++) {
      const token = tokens[i];
      if (token.kind === 'word') {
        const address = token.address ?? '';
        if (address !== '' && this.heads.has(address.charAt(0).toUpperCase()) && !isAssignment(token)) {
          const code = address + (token.valueText ?? '');
          out.push(code);
          if (this.hasStandIns) out.push(...this.standsFor(code, tokens));
        }
      } else if (token.kind === 'call') {
        const name = token.address ?? '';
        if (name !== '') out.push(name);
      } else if (token.kind === 'keyword') {
        const name = token.address || token.text;
        let number = token.valueText;
        if (number === undefined) {
          const next = nextCodeToken(tokens, i + 1);
          if (next !== undefined && next.address === undefined && next.valueText !== undefined) number = next.valueText;
        }
        out.push(this.joinedCode(name, number) ?? name);
      }
    }
    return out;
  }

  /** `_joined_code`: a keyword and the number behind it as one code, when the database knows the pair. */
  private joinedCode(name: string, number: string | undefined): string | null {
    if (number === undefined) return null;
    const joined = `${name} ${number}`;
    if (this.entryOf(joined) !== null) return joined;
    const dot = number.indexOf('.');
    if (dot >= 0) {
      const whole = number.slice(0, dot);
      const part = number.slice(dot + 1);
      if (DIGITS.test(whole) && DIGITS.test(part)) {
        const shorter = `${name} ${whole}`;
        if (this.entryOf(shorter) !== null) return shorter;
      }
    }
    return null;
  }

  private applyCode(code: string, line: number): void {
    const entry = this.entryOf(code);
    if (entry === null) return; // rule 9: an unknown code changes nothing
    const s = this.s;
    const canonical = nonEmpty(entry.code) ?? code;
    const group = nonEmpty(entry.group);
    const sets = entry.sets;
    const modal = entry.modal === true;
    const ambiguous = entry.pitchFeedAmbiguous === true;
    const pitch = entry.pitchFeed === true;

    // `frameFromStart`: the first code of its group, below a position.
    const startUnknown = this.hasStartFrames && s.positionWritten && entry.frameFromStart === true && group !== null && s.groups[group] === undefined;

    // Rule 1: a modal entry becomes the active code of its group.
    if (modal && group !== null) s.groups[group] = { code: canonical, line, assumed: false };

    if (sets?.radiusComp === 'off') this.endCompensation(group);
    this.applySets(sets, line, false);
    if (sets?.spindleWord === 'angle') s.spindleAngle = { code: canonical, line, position: null };
    else if (sets?.spindleWord === 'speed') s.spindleAngle = null;
    if (startUnknown) s.frames.push({ code: canonical, line, group });
    else if (s.blockArguments) this.applyUnreadFrame(entry, canonical, group, line);
    else this.applyFrame(entry, canonical, group, line);
    this.applyTcp(sets, canonical, modal ? group : null, line);
    if (sets?.planeFromAxisWord === true) this.axisPlane = true;

    // Rule 6: the block's feed word is a time here, not a feed.
    if (entry.fNotFeed === true) {
      s.block.fNotFeed = true;
      s.blockDwell = s.blockDwell ?? canonical;
    }

    const cycle = sets?.cycle;
    if (cycle === 'define' || cycle === 'call' || cycle === 'call-modal') {
      this.applyDefined(cycle, canonical, line, pitch);
      return;
    }
    if (cycle === 'call-modal-next') return; // rule 11b: read in `update`
    if (cycle === 'start' && this.modalNext) {
      // Rule 11b: written behind `MCALL`, the cycle does not run here; it runs after every
      // following positioning block until the word stands alone.
      s.mcall = { code: canonical, line, pitchFeed: pitch };
      return;
    }
    if (cycle === 'cancel') {
      // Rule 2: the cycle is off, and with it the ambiguity it was carrying.
      s.activeCycle = null;
      s.modalAmbiguous = null;
      return;
    }
    if (cycle === 'start') {
      // Rule 2: a non-modal start is a flag of this block and nothing more.
      s.block.cycle = canonical;
      if (pitch) s.block.pitchFeed = true;
      if (modal) {
        s.activeCycle = { code: canonical, line, pitchFeed: pitch };
        s.blockStarted = true;
        s.modalAmbiguous = ambiguous ? canonical : null;
      } else if (ambiguous) {
        s.blockAmbiguous = canonical;
      }
      return;
    }
    if (group === 'motion') {
      // Rule 3: a threading pass (or an ambiguous move) becomes the cycle; any other move cancels it.
      if (pitch || ambiguous) {
        s.block.cycle = canonical;
        if (pitch) s.block.pitchFeed = true;
        s.activeCycle = { code: canonical, line, pitchFeed: pitch };
        s.modalAmbiguous = ambiguous ? canonical : null;
      } else if (modal && entry.keepsCycle !== 'always' && !(entry.keepsCycle === 'start-block' && s.blockStarted)) {
        // A one-shot move (Fanuc `G31`) is no code of the motion group: it cancels nothing.
        s.activeCycle = null;
        s.modalAmbiguous = null;
      }
      return;
    }
    // A code that is neither a cycle nor a move (Fanuc `G92` on a mill): its meaning, and
    // with it the meaning of the block's feed word, belongs to this block alone.
    if (ambiguous) s.blockAmbiguous = canonical;
  }

  /**
   * A code with `sets.radiusComp: 'off'` ends the radius compensation in force, whatever its own
   * group is: the DIN/ISO rotation `G73` ends `G41` (its data names the page). A group that has a
   * compensation of its own (Okuma machining centre, `G43` and `G44` in three dimensions) ends no
   * other: `G43` leaves `G41` on.
   */
  private endCompensation(group: string | null): void {
    const { groups } = this.s;
    const only = group !== null && this.compGroups.has(group) ? group : null;
    for (const name of Object.keys(groups)) {
      if ((only === null || name === only) && this.entryOf(groups[name].code)?.sets?.radiusComp === 'on') delete groups[name];
    }
  }

  /** `_read_values` (rule 13): the block's bare calls, whether it writes a value, its angle words and sub-blocks. */
  private readValues(tokens: readonly NcToken[]): void {
    this.blockValues = false;
    if (this.hasZeroFrames || this.hasAxisFrames) {
      this.blockWords.clear();
      for (const token of tokens) {
        if (token.kind === 'word' && token.address) {
          const address = token.address.toUpperCase();
          const value = token.valueText ?? '';
          if (value === '' && this.blockWords.has(address)) continue;
          this.blockWords.set(address, [value, token.incremental === true]);
        }
      }
    }
    if (this.hasEmptyCloses) {
      this.blockSubs.clear();
      for (let i = 0; i < tokens.length; i++) {
        const token = tokens[i];
        if (token.kind !== 'keyword' || token.valueText !== undefined) continue;
        const next = nextCodeToken(tokens, i + 1);
        if (next === undefined || next.address !== undefined || next.valueText === undefined) continue;
        const dot = next.valueText.indexOf('.');
        const joined = this.joinedCode(token.address || token.text, next.valueText);
        if (dot >= 0 && joined !== null) {
          const part = next.valueText.slice(dot + 1);
          if (DIGITS.test(part)) this.blockSubs.set(normalizeCode(joined), part);
        }
      }
    }
    if (!this.hasBareFrames && !this.hasZeroCalls) return;
    this.callsBare.clear();
    this.callArgs.clear();
    if (this.hasZeroCalls) this.readFactors(tokens);
    for (const token of tokens) {
      if (token.kind === 'call' && token.address) {
        this.callsBare.set(normalizeCode(token.address), (token.valueText ?? '').trim() === '');
        this.callArgs.set(normalizeCode(token.address), token.valueText ?? '');
      } else if (token.kind === 'word' && (token.valueText ?? '') !== '') {
        const address = token.address ?? '';
        if (address !== '' && !isAssignment(token) && this.entryOf(address + (token.valueText ?? '')) !== null) continue;
        this.blockValues = true;
      }
    }
  }

  /**
   * D6-5 for a code that is no call: the argument that can close its frame stands behind it, in
   * brackets (Fagor `#SCALE [1]`), in the word of its parameter (`G72 S1`), or in a word written
   * with `=` (5h-29, Okuma `G171 AHP=4`: `closingWord`).
   */
  private readFactors(tokens: readonly NcToken[]): void {
    tokens.forEach((token, i) => {
      if (token.kind !== 'keyword' && token.kind !== 'word') return;
      const code = token.kind === 'keyword' ? token.text : (token.address ?? '') + (token.valueText ?? '');
      const entry = this.entryOf(code);
      const word = entry === null || isAssignment(token) ? null : closingWord(entry, tokens);
      if (word !== null) this.callArgs.set(normalizeCode(code), word);
      const param = entry?.params?.[0];
      if (param === undefined || (param.frameZero === undefined && param.frameCloses === undefined)) return;
      const next = nextCodeToken(tokens, i + 1);
      if (next?.kind === 'expression' && /^\[.*\]$/.test(next.text)) this.callArgs.set(normalizeCode(code), next.text.slice(1, -1));
      else if (next?.kind === 'word' && next.address?.toUpperCase() === param.address) this.callArgs.set(normalizeCode(code), next.valueText ?? '');
    });
  }

  /** Rule 13: the code is written without values — `CYCLE800()`, or `TRANS` alone. */
  private writtenBare(code: string): boolean {
    const known = this.callsBare.get(normalizeCode(code));
    if (known !== undefined) return known;
    return !this.blockValues;
  }

  /** Rule 13 (P10): the coordinate frames a code opens and closes. */
  private applyFrame(entry: CodeEntry, code: string, group: string | null, line: number): void {
    // `frameEndsGroups` (Mazak series T): `G13.1` ends the polar input of `G122` as well.
    for (const ended of entry.frameEndsGroups ?? []) {
      this.s.frames = this.s.frames.filter((f) => f.group !== ended);
      delete this.s.groups[ended];
    }
    const zeroWords = this.hasZeroFrames ? zeroWordsOf(entry) : [];
    if (zeroWords.length > 0) {
      this.applyZeroFrame(entry, zeroWords, code, group, line);
      return;
    }
    let frame = entry.frame === 'open' || entry.frame === 'close' ? entry.frame : null;
    if (entry.frameWithoutValues === 'close' && this.writtenBare(code)) frame = 'close';
    else if (frame === 'open' && this.hasZeroCalls && zeroCallCloses(entry, this.callArgs.get(normalizeCode(code)))) frame = 'close';
    const s = this.s;
    if (frame === 'open' && entry.frameByAxis === true) {
      // A second `G51.1` adds its axes to the ones already mirrored.
      const nonzero = new Set([...(s.frames.find((f) => f.code === code)?.nonzero ?? []), ...this.blockAxes()]);
      s.frames = s.frames.filter((f) => f.code !== code);
      s.frames.push({ code, line, group, nonzero: [...nonzero] });
    } else if (frame === 'open') {
      s.frames = s.frames.filter((f) => f.code !== code);
      s.frames.push({ code, line, group });
    } else if (frame === 'close') {
      s.frames = s.frames.filter((f) => f.group !== group || this.keepsAxes(f));
    }
  }

  /**
   * The frame of a G code whose words are the arguments of a macro (`argumentsBehind`): they say
   * nothing about it. A code that can open a frame opens it, also one that a zero would end
   * (`G7.1 C0`), and for every axis. An end counts only where it needs no words: `G69` ends the
   * rotation, `G50.1` not the mirror image of an axis nobody can name (`apply_unread_frame`).
   */
  private applyUnreadFrame(entry: CodeEntry, code: string, group: string | null, line: number): void {
    if (!framed(entry)) return;
    const s = this.s;
    const zeroWords = zeroWordsOf(entry);
    if (zeroWords.length === 0 && entry.frame === 'close') {
      for (const ended of entry.frameEndsGroups ?? []) {
        s.frames = s.frames.filter((f) => f.group !== ended);
        delete s.groups[ended];
      }
      s.frames = s.frames.filter((f) => {
        const opener = this.entryOf(f.code);
        return f.group !== group || opener?.frameByAxis === true || opener?.frameFromStart === true;
      });
      return;
    }
    s.frames = s.frames.filter((f) => f.code !== code);
    s.frames.push({ code, line, group, nonzero: entry.frameByAxis === true ? [...this.axes] : [...zeroWords] });
  }

  /**
   * `frameFromStart`: the block writes a position. Data, machine positions and distances
   * (`G50 X100.`, `G4 X2.`, `G28 U0 W0`) are none.
   */
  private writesPosition(tokens: NcToken[], codes: readonly string[]): boolean {
    if (codes.some((code) => axisWordsOf(this.entryOf(code)) !== null)) return false;
    return tokens.some((t) => t.kind === 'word' && t.incremental !== true && t.valueText !== undefined && this.positionLetters.has((t.address ?? '').toUpperCase()));
  }

  /** The axes the block writes. */
  private blockAxes(): string[] {
    return [...this.blockWords.keys()].filter((address) => this.axes.has(address));
  }

  /**
   * `frameByAxis`: a closing block ends the frame for the axes it names (`G50.1 X0.` after
   * `G51.1 X0. Y0.` leaves the mirror in Y), and for all of them when it names none. Whether
   * the frame stays open.
   */
  private keepsAxes(frame: Frame): boolean {
    const opener = this.entryOf(frame.code);
    // What stands above the first `G52.5` stays unknown, however often it is written.
    if (opener?.frameFromStart === true) return true;
    if (opener?.frameByAxis !== true) return false;
    const named = this.blockAxes();
    if (named.length === 0) return false;
    frame.nonzero = (frame.nonzero ?? []).filter((axis) => !named.includes(axis));
    return frame.nonzero.length > 0;
  }

  /** Rule 13, `frameZeroWords` (owner decision of 2026-10-08) and `frameEmptyCloses` (M12.5). */
  private applyZeroFrame(entry: CodeEntry, words: readonly string[], code: string, group: string | null, line: number): void {
    const s = this.s;
    // P4a integration (§7 #299): a word without a value counts as not zero (cycle 8's
    // `CYCL DEF 8.1 X Y`); an incremental word (or the word behind the incremental prefix,
    // cycle 10's `IROT`) is an increment: any value but zero turns it, a zero adds nothing.
    const written = new Map<string, [string, boolean]>();
    for (const word of words) {
      let found = this.blockWords.get(word);
      if (found === undefined && this.zeroPrefix !== '') {
        const prefixed = this.blockWords.get(this.zeroPrefix + word);
        if (prefixed !== undefined && !words.includes(this.zeroPrefix + word)) found = [prefixed[0], true];
      }
      if (found !== undefined) written.set(word, found);
    }
    if (written.size === 0) {
      const empty = emptyClosesOf(entry);
      if (empty !== null && this.blockSubs.get(normalizeCode(code)) === empty) s.frames = s.frames.filter((f) => f.group !== group);
      // `G7.1 H20.` and `G7.1` alone open the cylinder: the code stands in a block of its own, so no other block gives its words.
      if (opensWithoutZeroWords(entry)) {
        const nonzero = new Set(s.frames.find((f) => f.code === code)?.nonzero ?? []);
        // `G7.1 X20.`: opened for an axis that `G7.1 C0` does not end.
        if (words.some((word) => this.axes.has(word))) for (const axis of this.movedAxes()) nonzero.add(axis);
        s.frames = s.frames.filter((f) => f.code !== code);
        s.frames.push({ code, line, group, nonzero: [...nonzero] });
      }
      return;
    }
    if ([...written.values()].every(([value, incremental]) => incremental && isZero(value))) return;
    // P4a fix B1 (NC-15, §7 #317): a scaling reads as none at its identity (`frameIdentity`).
    const identity = identityOf(entry);
    const previous = s.frames.find((f) => f.code === code);
    const nonzero = new Set(previous?.nonzero ?? []);
    for (const [word, [value, incremental]] of written) {
      if (incremental) {
        if (!isZero(value)) nonzero.add(word);
      } else if (isIdentity(value, identity)) nonzero.delete(word);
      else nonzero.add(word);
    }
    if (nonzero.size > 0) {
      s.frames = s.frames.filter((f) => f.code !== code);
      s.frames.push({ code, line, group, nonzero: [...nonzero] });
    } else {
      s.frames = s.frames.filter((f) => f.group !== group);
    }
  }

  /** The axes the block names, an incremental address as the axis it moves (`H` as `C`). */
  private movedAxes(): string[] {
    const out: string[] = [];
    for (const word of this.blockWords.keys()) {
      const axis = this.twinAxes.get(word) ?? (this.axes.has(word) ? word : undefined);
      if (axis !== undefined) out.push(axis);
    }
    return out;
  }

  /** Rule 14 (P10): tool centre point control, which is no frame. */
  private applyTcp(sets: CodeSets | undefined, code: string, group: string | null, line: number): void {
    const s = this.s;
    const tcp = sets?.tcp;
    if (tcp === 'on') s.tcp = { code, line, group };
    else if (tcp === 'off') s.tcp = null;
    else if (s.tcp !== null && group !== null && s.tcp.group === group) s.tcp = null;
  }

  /** Rule 15 (P10): the bare axis letter of a `planeFromAxisWord` block names the plane. */
  private applyToolAxis(tokens: readonly NcToken[]): void {
    for (const token of tokens) {
      if (token.kind !== 'word' || !token.address || (token.valueText ?? '') !== '') continue;
      const letter = token.address.toUpperCase();
      if (this.axes.has(letter) || letter in PLANE_OF_TOOL_AXIS) {
        this.s.plane = PLANE_OF_TOOL_AXIS[letter] ?? 'unknown';
        return;
      }
    }
  }

  /**
   * Rule 11: a definition of a cycle the database does not describe (`CYCL DEF 272`, `G880`,
   * `SEL CYCLE`) replaces the one before it as well. A call runs it under the name it is written
   * with, and nothing else is known of it. The number says which ones leave the cycle defined
   * before (`numberedCycle`).
   */
  private applyUndescribed(tokens: readonly NcToken[], line: number, masked: string): void {
    let found = SELECTS_CYCLE.test(masked) ? 'SEL CYCLE' : null;
    let machining = false;
    for (let i = 0; i < tokens.length; i++) {
      const token = tokens[i];
      let number: string | undefined;
      let name: string;
      let entry: CodeEntry | null;
      if (token.kind === 'keyword') {
        name = token.address || token.text;
        number = keywordNumber(tokens, i);
        entry = this.entryOf(this.joinedCode(name, number) ?? name);
        if (entry === null) continue;
        if (number !== undefined) name = `${name} ${number.split('.')[0]}`;
      } else if (this.hasGDefinitions && token.kind === 'word' && token.address?.toUpperCase() === 'G' && !isAssignment(token) && token.valueText) {
        number = token.valueText;
        name = token.address + number;
        entry = this.entryOf(name);
      } else {
        continue;
      }
      const undescribed = entry === null || (entry.group === 'cycle' && entry.sets?.cycle === undefined && entry.actsAtDefinition !== true);
      const definition = undescribed ? numberedCycle(number) : null;
      if (definition === null) continue;
      found = name;
      machining = definition === 'machining';
    }
    if (found === null) return;
    this.s.definedCycle = { code: found, line, pitchFeed: false };
    // The next machining cycle defined with `CYCL DEF` ends `M89`. Behind one nobody knows and
    // behind `SEL CYCLE` the positions still count as calls.
    if (machining) this.s.modalCall = null;
  }

  /** Rule 11: a cycle defined once and run where it is called (§7.4 rules 1–4). */
  private applyDefined(cycle: 'define' | 'call' | 'call-modal', code: string, line: number, pitch: boolean): void {
    const s = this.s;
    if (cycle === 'define') {
      s.definedCycle = { code, line, pitchFeed: pitch };
      s.blockDefined = { ...s.definedCycle };
      s.modalCall = null;
      return;
    }
    if (cycle === 'call') s.modalCall = null;
    else s.modalCall = { code, line };
    if (s.definedCycle !== null) s.blockRun = { ...s.definedCycle };
  }

  /**
   * Rule 11: a positioning block under a modal call runs the defined cycle. Rule 11b: one
   * under a cycle a `'call-modal-next'` word made modal runs that cycle (not the block that
   * holds the word itself).
   */
  private applyModalCall(tokens: readonly NcToken[], codes: readonly string[]): void {
    const s = this.s;
    if (s.blockRun !== null) return;
    if (s.modalCall !== null && s.definedCycle !== null) {
      if (this.positions(tokens, codes)) s.blockRun = { ...s.definedCycle };
      return;
    }
    if (s.mcall === null || this.modalNext) return;
    if (this.positions(tokens, codes)) s.blockRun = { ...s.mcall };
  }

  /**
   * Whether the line moves to a position: an axis word with a value, or a code that moves
   * around the pole (`pole: 'use'`: Klartext `LP PR+30 PA+45`, `CP IPA+90`, whose end point
   * is written in polar words), and no code that makes the axis words data. The pole itself
   * (`CC`, `pole: 'set'`) moves nothing.
   */
  private positions(tokens: readonly NcToken[], codes: readonly string[]): boolean {
    if (this.axes.size === 0) return false;
    let found = false;
    for (const token of tokens) {
      if (token.kind === 'word' && this.axes.has((token.address ?? '').toUpperCase()) && (token.valueText ?? '') !== '' && !isAssignment(token)) {
        found = true;
        break;
      }
    }
    if (!found) found = codes.some((code) => this.entryOf(code)?.pole === 'use');
    if (!found) return false;
    for (const code of codes) if (axisWordsAreData(this.entryOf(code))) return false;
    return true;
  }

  /** What a code switches on (§7.2): the derived units of the state. */
  private applySets(sets: CodeSets | undefined, line: number, assumed: boolean): void {
    if (sets === undefined) return;
    const s = this.s;
    // Read as the Rust crate reads it (any non-empty string); the loader already kept only known units.
    const feedUnit: unknown = sets.feedUnit;
    if (typeof feedUnit === 'string' && feedUnit !== '') {
      s.feedUnitGroup = feedUnit;
      // A modal feed mode ends a feed set by word: the two answer the same question.
      s.feedUnitWord = null;
    }
    if (sets.speedUnit === 'rpm' || sets.speedUnit === 'surface') s.speedUnit = sets.speedUnit;
    if (sets.distance === 'absolute' || sets.distance === 'incremental') s.distance = sets.distance;
    if (sets.plane === 'XY' || sets.plane === 'ZX' || sets.plane === 'YZ') s.plane = sets.plane;
    if (sets.units === 'mm' || sets.units === 'inch') {
      s.units = { value: sets.units, line, assumed };
      // Sinumerik `G70`/`G71`: the feed stays in the basic system of the control (840D sl/828D
      // Grundlagen, 2013, p. 166-167), which is what the machine is set to; `G700`/`G710` switch both.
      s.feedUnits = sets.unitsFor === 'positions' ? { ...this.basicUnits } : null;
    }
    if (sets.diameter === 'on' || sets.diameter === 'off' || sets.diameter === 'absolute-only') {
      s.diameter = { mode: sets.diameter, line, assumed };
    }
    if (sets.speedLimit === true) {
      // Rule 4: of this block, whatever order the words are written in; rule 12: which bound.
      s.block.speedLimit = true;
      if (sets.speedLimitBound === 'lower') s.blockLower = true;
      else s.blockUpper = true;
    }
  }

  /**
   * `namesMainSpindle` (Fagor `#MASTER S2`; 8065 programming manual, Ref. 1309, p. 116): from here
   * on the speed in force is that of the spindle named, unknown until the program writes it. A name
   * that cannot be read leaves it unknown too. The answer holds the names, which are no speeds.
   */
  private nameMainSpindle(tokens: readonly NcToken[]): ReadonlySet<NcToken> {
    const s = this.s;
    const names = new Set<NcToken>();
    tokens.forEach((token, i) => {
      if (token.kind !== 'keyword' || this.entryOf(token.text)?.namesMainSpindle !== true) return;
      const behind = nextCodeToken(tokens, i + 1);
      if (behind) names.add(behind);
      const name = behind?.text.trim().toUpperCase() ?? '';
      const number = name.startsWith(this.speedAddress) ? name.slice(this.speedAddress.length) : '?';
      s.mainNamed = number === '' || DIGITS.test(number) ? spindleNumber(number) : '?';
      if (s.mainNamed !== s.speedSpindle) s.speed = null;
    });
    return names;
  }

  /** The spindle a speed word is for: `''` for the plain `S` (and any other word), its number for `S2=`. */
  private spindleOf(token: NcToken, address: string): string {
    return address === this.speedAddress ? '' : (numberedSpeed(token, this.speedAddress) ?? '');
  }

  /**
   * Whether a speed word of this spindle (`''`: the plain `S`) gives the speed in force. Which
   * spindle is the main one at the start is a parameter of the machine (Fagor, 8065 programming
   * manual, Ref. 1309, p. 115-117), so while the program names none, the speed is known only as
   * long as one spindle alone has one.
   */
  private countsSpeed(spindle: string): boolean {
    const s = this.s;
    if (!this.namesSpindle || s.mainNamed !== null) return true;
    if (!s.speedNames.includes(spindle)) s.speedNames = [...s.speedNames, spindle];
    return s.speedNames.length === 1;
  }

  /** The address words of the block: the feed, the speed and the clamp. */
  private applyWords(tokens: readonly NcToken[], line: number): void {
    const s = this.s;
    const names = this.namesSpindle ? this.nameMainSpindle(tokens) : null;
    const owned = this.owned;
    // `M19 S1=45`: the angle of a spindle, so the speed in force stays.
    const angles = this.orients ? spindleAngleWords(tokens, this.speedAddress, (code) => this.orientsSpindle(code)) : null;
    let surface = false;
    for (const token of tokens) {
      if (token.kind !== 'word') continue;
      let address = (token.address ?? '').toUpperCase();
      if (address === '' || names?.has(token)) continue;
      if (token.index === undefined && this.surfaceWords.has(address)) surface = true;
      // Rule 16: a function's own word (`M128 F800`) is skipped as a whole: no feed in force,
      // and no return to the modal feed unit either.
      if (owned !== null && owned.has(token)) continue;
      if (angles !== null && angles.has(token)) continue;
      const main = namesMainSpindle(token, this.speedAddress, this.mainSpindle);
      // `S[2]=500`, `LIMS[2]=1800`: another spindle's (or axis's) word, not the speed in force.
      if (token.index !== undefined && !main) continue;
      // P10 (decision 3): `S1=` and `S[1]=` are the main spindle's speed, read like the plain `S`.
      if (main) address = this.speedAddress;
      const spindle = this.namesSpindle ? this.spindleOf(token, address) : '';
      if (spindle !== '' || s.mainNamed !== null) {
        // The word is the speed in force where it is that of the main spindle; while the program
        // has not named one, see `countsSpeed`. A clamp or a dwell of a numbered spindle counts as
        // long as no plain `S` is in force.
        if (address.startsWith(this.speedAddress)) {
          const noSpeed = s.block.fNotFeed || s.block.speedLimit || s.spindleAngle !== null;
          if (s.mainNamed !== null ? spindle !== s.mainNamed : noSpeed && s.speed !== null && s.speedSpindle === '') continue;
          address = this.speedAddress;
        }
      }
      if (this.feedUnitWords.has(address)) {
        // Rule 5: the word says which unit its own value is in.
        s.feedUnitWord = address;
        s.feed = seen(token, line);
      } else if (address === this.feedAddress) {
        // Rule 5: a plain feed word returns to the unit the modal group gives; rule 6: in a
        // dwell block it is a time, so the feed in force stays.
        s.feedUnitWord = null;
        if (!s.block.fNotFeed) s.feed = seen(token, line);
      } else if (this.speedLimitWords.has(address)) {
        s.speedLimit = seen(token, line);
      } else if (address === this.speedAddress) {
        // Rule 6: a dwell's speed word counts revolutions (Sinumerik `G4 S2`).
        if (s.block.fNotFeed) continue;
        if (s.block.speedLimit) {
          // Rule 12: a lower limit alone is neither the speed nor the clamp.
          if (s.blockUpper || !s.blockLower) s.speedLimit = seen(token, line);
        } else if (s.spindleAngle !== null) {
          // Okuma `G297`: the word is a position of the spindle, the speed in force stays.
          s.spindleAngle = { ...s.spindleAngle, position: seen(token, line).valueText };
        } else if (this.countsSpeed(spindle)) {
          s.speed = seen(token, line);
          s.speedSpindle = spindle;
        } else {
          s.speed = null;
        }
      }
    }
    // A cutting speed takes the place of the spindle speed: the control works the speed out
    // (TNC 640 Klartext 892903-18, 2019, p. 527: `S` counts while no constant cutting speed is
    // on). An `S` beside it is not in force either; one in a later block is.
    if (surface) s.speed = null;
  }

  /**
   * Rule 7: the tool of a tool line, then the tool the change selects for the next one
   * (`toolCall.next`): it is read after the tool of the line, which may be the one the change
   * before selected.
   */
  private applyTool(tokens: readonly NcToken[], masked: string, line: number): void {
    this.applyToolLine(tokens, masked, line);
    const s = this.s;
    if (!s.block.toolChange) return;
    const next = nextTool(masked, this.cp);
    if (next === null) return;
    s.lastToolUnload = this.toolFromBefore && namesNoTool(next.station);
    s.lastTool = { station: next.station, written: next.written, line };
  }

  /** Rule 7: the tool of a tool line, as the profile's patterns read it. */
  private applyToolLine(tokens: readonly NcToken[], masked: string, line: number): void {
    const s = this.s;
    const re = this.cp.re;
    // A tool number that is a variable: the rules read the line as they read a number.
    const unread = unreadTool(masked, this.cp, tokens);
    // `G180 T0202` with tool 2 in use: the same tool, whatever the word is.
    if (unread?.station !== undefined && s.lastTool !== null && this.sameStation(unread.station, s.lastTool.station)) return;
    const subject = unread?.probe ?? masked;
    // D3-4c `last-before`: the ignore rule does not stop a tool line (`M6 T0` loads the tool
    // selected before it); its `T` is the next one, an unload.
    const isTool = re.toolTrigger.test(subject) && (this.toolFromBefore || !(re.toolIgnore !== undefined && re.toolIgnore.test(subject)));
    let found: Tool | null = null;
    let axisNamed = false;
    if (isTool || this.toolFromLast) {
      const match = re.tool.exec(subject);
      // B1: no fallback to the whole match. A `tool` group that took no part in the match is
      // one the pattern made optional, and the whole match would turn "no tool" into a
      // garbage station (the program map and the tool list already read it this way).
      const station = match?.groups?.tool;
      if (match !== null && station !== undefined && station.trim() !== '') {
        found = { station: station.trim(), written: match[0].trim(), line };
      }
      const axis = match?.groups?.axis;
      axisNamed = typeof axis === 'string' && axis !== '';
    }
    // The tool is not known: no station, and nothing falls back to the tool before.
    if (unread !== null && (isTool || this.toolFromLast)) found = { station: '', written: unread.written, line };
    const before = s.lastTool;
    const beforeUnload = s.lastToolUnload;
    if (found !== null) {
      s.lastTool = found;
      s.lastToolUnload = this.toolFromBefore && re.toolIgnore !== undefined && re.toolIgnore.test(subject);
    }
    if (!isTool) {
      // Okuma `TD=0 M423` gives the mounted tool back.
      if (putsAway(masked, this.cp)) {
        s.tool = null;
        s.lastTool = null;
        s.lastToolUnload = false;
      }
      return;
    }
    if (this.toolFromBefore) {
      // D3-4c `toolFrom: last-before`: the change loads the tool selected before this line; a
      // `T` on the line itself is the next one (it is already `lastTool`). Nothing selected
      // before: the tool in the spindle is not known. A selected `T0` (the ignore pattern)
      // is an unload: the change that follows it empties the spindle and is no tool change,
      // as the program map and the tool list read it (`unloads`).
      if (before !== null && beforeUnload) {
        s.tool = null;
        return;
      }
      s.block.toolChange = true;
      s.tool = before === null ? null : { station: before.station, written: before.written, line };
      return;
    }
    if (this.axisAware && (found === null || (!axisNamed && found.station !== '' && before !== null && this.sameStation(found.station, before.station)))) {
      // T113: a speed change, not a tool change (rule 7). `TOOL CALL S5000` names no tool;
      // `TOOL CALL 4 S5000` with tool 4 loaded and no axis keeps it (only a named axis lets
      // the control swap in a sister tool).
      return;
    }
    s.block.toolChange = true;
    if (found !== null) s.tool = found;
    else if (this.toolFromLast && s.lastTool !== null) {
      // `toolFrom: same-line-or-last`: the station was written on an earlier line.
      s.tool = { station: s.lastTool.station, written: s.lastTool.written, line };
    }
  }

  /**
   * `_same_station`: whether two written tools name the same station, as the program map
   * compares them — numerically for a number (`T01` is `T1`), exactly for a name in quotation
   * marks or a `QS` parameter; a lathe offset pair collapsed where the tool list says so.
   */
  private sameStation(a: string, b: string): boolean {
    const quotedName = (tool: string): boolean => tool.length >= 2 && tool.startsWith('"') && tool.endsWith('"');
    const bare = (tool: string): string => {
      if (quotedName(tool)) return tool.slice(1, -1);
      if (this.collapseOffsets && DIGITS.test(tool) && tool.length >= 4 && tool.length % 2 === 0) return tool.slice(0, tool.length / 2);
      return tool;
    };
    const numberOf = (tool: string): string | null => {
      if (quotedName(tool)) return null;
      const value = bare(tool);
      return DIGITS.test(value) ? value.replace(/^0+(?=\d)/, '') : null;
    };
    const aNumber = numberOf(a);
    const bNumber = numberOf(b);
    if (aNumber !== null || bNumber !== null) return aNumber === bNumber;
    return bare(a) === bare(b);
  }

  // -- what is in force -------------------------------------------------------

  /** A frozen copy of what is in force after the last `update` (or after `reset`). */
  state(): ModalState {
    const s = this.s;
    const groups: Record<string, ModalValue> = {};
    for (const key of Object.keys(s.groups)) groups[key] = Object.freeze({ ...s.groups[key] });
    const freeze = <T extends object>(value: T | null): Readonly<T> | null => (value === null ? null : Object.freeze({ ...value }));
    let activeCycle: Cycle | null = s.activeCycle;
    if (activeCycle === null && s.modalCall !== null) activeCycle = s.definedCycle;
    if (activeCycle === null) activeCycle = s.mcall;
    const block = { ...s.block };
    if (block.cycle === null && s.blockRun !== null) block.cycle = s.blockRun.code;
    const last = s.frames.length > 0 ? s.frames[s.frames.length - 1] : null;
    const feedUnit = (s.feedUnitWord !== null ? (this.feedUnitWords.get(s.feedUnitWord) ?? UNKNOWN) : s.feedUnitGroup) as FeedUnit;
    return Object.freeze({
      groups: Object.freeze(groups),
      feedUnit,
      speedUnit: s.speedUnit,
      distance: s.distance,
      units: Object.freeze({ ...s.units }),
      ...(s.feedUnits !== null && s.feedUnits.value !== s.units.value ? { feedUnits: Object.freeze({ ...s.feedUnits }) } : {}),
      plane: s.plane,
      diameter: freeze(s.diameter),
      tool: freeze(s.tool),
      feed: freeze(s.feed),
      speed: freeze(s.speed),
      ...(this.hasSpindleWords ? { spindleAngle: freeze(s.spindleAngle) } : {}),
      speedLimit: freeze(s.speedLimit),
      activeCycle: freeze(activeCycle),
      definedCycle: freeze(s.definedCycle),
      modalCall: freeze(s.modalCall),
      frame: last === null ? null : Object.freeze({ code: last.code, line: last.line }),
      tcp: s.tcp === null ? null : Object.freeze({ code: s.tcp.code, line: s.tcp.line }),
      pitchFeedAmbiguous: s.blockAmbiguous ?? s.modalAmbiguous,
      block: Object.freeze(block),
      ...(s.dataLine && this.dataEntry !== null ? { dataEntry: this.dataEntry.openText } : {}),
    }) as ModalState;
  }

  /** An opaque copy of the interpreter's whole state, including what `state()` does not show. */
  snapshot(): unknown {
    const snap: Snapshot = { inner: cloneInner(this.s) };
    return snap;
  }

  /** Rule 18: whether a data entry is open behind the line of a `snapshot()`. */
  static dataOpen(s: unknown): boolean {
    return (s as Snapshot).inner.dataOpen;
  }

  /** Puts back a `snapshot()` of an interpreter built with the same profile and database. */
  restore(s: unknown): void {
    const snap = s as Snapshot | null;
    if (snap === null || typeof snap !== 'object' || !('inner' in snap)) throw new TypeError('ModalInterpreter.restore: not a snapshot');
    this.s = cloneInner(snap.inner);
  }
}

// ---------------------------------------------------------------------------
// The index
// ---------------------------------------------------------------------------

/** What a snapshot of the index holds: the interpreter after a line and the tokenizer's state for the next. */
interface IndexSnapshot {
  interp: unknown;
  lineState: LineState | undefined;
}

/**
 * A copy of one snapshot of the index, handed to a reader that walks on from it itself
 * (`ModalIndex.snapshotAtOrBefore`): the interpreter after `line` (put back with
 * `ModalInterpreter.restore`, which copies it again) and the tokenizer's state for line
 * `line + 1`. Frozen, and a copy of what the index keeps, so a reader can neither change the
 * index nor see it change.
 */
export interface ModalSnapshot {
  readonly line: number;
  readonly interp: unknown;
  readonly lineState: LineState | undefined;
}

/** A walk in progress: the interpreter after `line`, and the tokenizer's state for `line + 1`. */
interface Walk {
  interp: ModalInterpreter;
  line: number;
  lineState: LineState | undefined;
}

/** The clock `buildSome` reads after every line (read through `performance` on each call, so a test can stand in for it). */
const now = (): number => (typeof performance !== 'undefined' ? performance.now() : Date.now());

/** The modal state of a whole document, with a snapshot every `every` lines (§6.1, AD-33). */
export class ModalIndex {
  private readonly cp: CompiledProfile;
  private readonly every: number;
  /** `snapshots[k]` is the state after line `k * every`; `[0]` is the power-on state. */
  private readonly snapshots: IndexSnapshot[] = [];
  /** How many snapshots from the first on are valid (at least the power-on one). */
  private valid = 1;
  private lineCount = 0;
  private getLine: (n: number) => string = () => '';
  /** The idle build's walk, between the last valid snapshot and the next one. */
  private build: Walk | null = null;
  /** The last reader's walk, kept so that asking for the next lines of a block costs one line each. */
  private reader: Walk | null = null;

  constructor(cp: CompiledProfile, db: CodeDb, o?: { every?: number }) {
    this.cp = cp;
    const every = o?.every ?? SNAPSHOT_EVERY;
    if (!Number.isInteger(every) || every < 1) throw new RangeError(`ModalIndex: every has to be a positive integer, not ${every}`);
    this.every = every;
    this.builder = new ModalInterpreter(cp, db);
    this.readerInterp = new ModalInterpreter(cp, db);
    this.copier = new ModalInterpreter(cp, db);
    this.snapshots.push({ interp: this.builder.snapshot(), lineState: undefined });
  }

  /** The interpreter of the idle build's walk. */
  private readonly builder: ModalInterpreter;
  /** The interpreter of the readers' walk; never the build's, so a read never disturbs a build. */
  private readonly readerInterp: ModalInterpreter;

  /** Forgets everything and starts over on a document of `lineCount` lines. Builds nothing yet. */
  reset(lineCount: number, getLine: (n: number) => string): void {
    this.lineCount = Math.max(0, lineCount);
    this.getLine = getLine;
    this.valid = 1;
    this.snapshots.length = 1;
    this.build = null;
    this.reader = null;
  }

  /** After an edit: drops the snapshots at and after `firstChangedLine` (1-based). */
  applyChange(firstChangedLine: number, lineCount: number, getLine: (n: number) => string): void {
    const first = Math.max(1, Math.floor(firstChangedLine));
    this.lineCount = Math.max(0, lineCount);
    this.getLine = getLine;
    // The state after line L reads lines 1..L, so a snapshot after a line before `first` stands.
    const keep = Math.floor((first - 1) / this.every) + 1;
    if (keep < this.valid) {
      this.valid = keep;
      this.snapshots.length = keep;
    }
    if (this.build !== null && this.build.line >= first) this.build = null;
    if (this.reader !== null && this.reader.line >= first) this.reader = null;
  }

  /** The snapshot a line's state starts from: the one at or before it. */
  private baseOf(line: number): number {
    return Math.floor(line / this.every);
  }

  /** The last snapshot the document needs: after it, every line is within `every - 1` lines of one. */
  private lastNeeded(): number {
    return this.baseOf(this.lineCount);
  }

  /** Steps a walk over one line. */
  private step(walk: Walk): void {
    const n = walk.line + 1;
    const text = this.getLine(n) ?? '';
    const result = tokenizeLine(text, this.cp, walk.lineState);
    walk.interp.update(result.tokens, n, maskComments(text, this.cp, walk.lineState?.comment === true));
    walk.lineState = result.state;
    walk.line = n;
  }

  /** A walk from snapshot `k`, in `interp`. */
  private walkFrom(k: number, interp: ModalInterpreter): Walk {
    const snap = this.snapshots[k];
    interp.restore(snap.interp);
    return { interp, line: k * this.every, lineState: snap.lineState };
  }

  /**
   * Builds snapshots forward from the last valid one for at most `budgetMs` and says whether
   * the whole document is covered. The service calls it from idle callbacks (≤ 16 ms each);
   * it checks the clock after every line, so it returns within the budget plus one line.
   */
  buildSome(budgetMs: number): boolean {
    if (this.ready()) {
      this.build = null;
      return true;
    }
    const deadline = now() + Math.max(0, budgetMs);
    if (this.build === null) this.build = this.walkFrom(this.valid - 1, this.builder);
    const walk = this.build;
    const target = this.lastNeeded();
    for (;;) {
      this.step(walk);
      if (walk.line % this.every === 0) {
        const k = walk.line / this.every;
        this.snapshots[k] = { interp: walk.interp.snapshot(), lineState: walk.lineState };
        this.valid = k + 1;
        if (k >= target) {
          this.build = null;
          return true;
        }
      }
      if (now() >= deadline) return false;
    }
  }

  /**
   * A walk that stands right after `line`'s base snapshot or later, but not after `line`; null
   * when none is valid. The line of a snapshot that is not valid (an edit on line k·every drops
   * snapshot k, which is the state after that very line) is read from snapshot k-1: exactly
   * `every` lines, so typing on that line never leaves it without a state.
   */
  private readerAt(line: number): Walk | null {
    let k = this.baseOf(line);
    if (k >= this.valid) {
      if (k !== this.valid || line !== k * this.every) return null;
      k -= 1;
    }
    const reader = this.reader;
    if (reader !== null && reader.line <= line && reader.line >= k * this.every) return reader;
    const walk = this.walkFrom(k, this.readerInterp);
    this.reader = walk;
    return walk;
  }

  /**
   * The state after `line` (1-based; 0 is the power-on state). Replays at most `every - 1`
   * lines from the nearest snapshot at or before it (`every` on the line of a snapshot an edit
   * has just dropped, see `readerAt`); `null` when no snapshot within that
   * distance exists yet (the idle build has not got there), so a caller never blocks for
   * more than one replay. A line past the end of the document is `null` as well.
   */
  stateAfter(line: number): ModalState | null {
    if (!Number.isInteger(line) || line < 0 || line > this.lineCount) return null;
    const walk = this.readerAt(line);
    if (walk === null) return null;
    while (walk.line < line) this.step(walk);
    return walk.interp.state();
  }

  /**
   * The states after each of the lines `first`…`last` (≤ 1,000 lines), or `null` as above.
   * `last` past the end of the document is read as the last line.
   */
  statesAfter(first: number, last: number): ModalState[] | null {
    if (!Number.isInteger(first) || !Number.isInteger(last)) return null;
    if (last - first + 1 > STATES_MAX) throw new RangeError(`ModalIndex.statesAfter: at most ${STATES_MAX} lines, not ${last - first + 1}`);
    if (first < 0 || first > this.lineCount) return null;
    const end = Math.min(last, this.lineCount);
    if (end < first) return [];
    const walk = this.readerAt(first);
    if (walk === null) return null;
    while (walk.line < first) this.step(walk);
    const out: ModalState[] = [walk.interp.state()];
    while (walk.line < end) {
      this.step(walk);
      out.push(walk.interp.state());
    }
    return out;
  }

  /**
   * The nearest valid snapshot at or before `line` (0 is the power-on state), as a frozen copy;
   * a reader walks on from it, at most `every - 1` lines to `line` once the build has got there
   * (all the way from the top where it has not: the answer is the same, only the walk is
   * longer). Never null: the power-on snapshot always stands. `line` past the end is the end.
   */
  snapshotAtOrBefore(line: number): ModalSnapshot {
    const wanted = Number.isFinite(line) ? Math.min(Math.max(Math.floor(line), 0), this.lineCount) : 0;
    const k = Math.min(this.baseOf(wanted), this.valid - 1);
    const snap = this.snapshots[k];
    this.copier.restore(snap.interp);
    const lineState = snap.lineState === undefined ? undefined : Object.freeze({ ...snap.lineState });
    return Object.freeze({ line: k * this.every, interp: Object.freeze(this.copier.snapshot() as object), lineState });
  }

  /**
   * The nearest valid snapshot at or before `line`, and whether a data entry is open behind it (rule 18): the
   * rest of the way is `dataEntryAfter`'s. Nothing is copied: Enter asks this.
   */
  dataEntryKnown(line: number): KnownDataEntry {
    const k = Math.max(0, Math.min(this.baseOf(Math.min(line, this.lineCount)), this.valid - 1));
    return { line: k * this.every, open: ModalInterpreter.dataOpen(this.snapshots[k].interp) };
  }

  /** The interpreter `snapshotAtOrBefore` copies through; neither a build's nor a reader's. */
  private readonly copier: ModalInterpreter;

  /** True once every snapshot up to the end of the document exists. */
  ready(): boolean {
    return this.valid - 1 >= this.lastNeeded();
  }
}
