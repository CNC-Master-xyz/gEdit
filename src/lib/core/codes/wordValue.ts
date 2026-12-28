// What one word of a block is worth on this document's machine (Phase 3 plan §6.3, AD-35).
// Owner: P3.2a (the Phase 3 prelude wrote the contract). The inspector's rows (`inspect.ts`),
// the hover's context line (P3.3) and the edit of a value (`core/nc/rewriteWord.ts`) all read
// a word through this one module, so they can never disagree about it.
//
// The rules, binding:
//
//   1. A word is read in the state **after** its block, in which the block's own codes are
//      in force (`G91 X10.` is incremental, `G99 F.2` a feed per revolution), the way the
//      built-in commands read it (the Rust crate's `modal.rs`: `update`, then the state).
//   2. Its class is `numberClassOf` (AD-31) with the block's entries, the codes in force
//      (`after.activeCycle`, the cycle the block calls, the motion code, a pitch-feed mode, a
//      mode that redefines the arc-centre words such as `G43.5`: `inForce`) and the
//      pitch of the block or of the active cycle; its value is `resolveValue` with the
//      document's effective machine and the profile's `machineParams` declaration, so with no
//      machine and a reading that depends on one there is no value but the list of readings,
//      the assumed default first. A feed word while a cycle in force is `pitchFeedAmbiguous`
//      has no class: nothing says whether it is a feed or a lead. P4h (plan §6.10 rule 11;
//      T118): the block of a two-block cycle the block is (`blockCycleOf`) goes with it, so a
//      parameter declared with another unit per block (`G76` `P`) is read with this block's
//      unit, and has no class while the block cannot be told.
//   3. Diameter or radius (AD-19 rule 11) for a word of `addresses.diameter`:
//      `diameterReading`, never the diameter mode alone.
//   4. Incremental: an address of `addresses.incremental` (`U`, `W`), a Klartext `I` prefix,
//      or a distance mode `incremental` for an axis word. Not the mode where the positions are
//      not read (`syntax.positionsUnread`): `G90 X45 G91 Y-8` has both modes in one block,
//      and the state keeps the last.
//   3–4 do not apply to a word the block's code declares as a parameter of its own while
//      it makes the axis words data (`axisWords: 'data'`): `G71 U2.` is a depth of cut and
//      `G04 U1.5` a dwell time, neither a move nor a diameter. Such a word has no diameter
//      reading and is not incremental; what it is says its parameter's label.
//   5. A thread lead: the feed word of a block whose feed is a lead — a code of the block or
//      in force has `pitchFeed` **and** declares the feed word with `unit: 'feedPerRev'`, as
//      the database says. A tap's feed is no lead (its code declares no such unit).
//
// Examples (Fanuc lathe, G-code system A, no machine): `X50.` → 50 mm, diameter;
// `X50` → no value, three readings (calculator first: 50 mm; IS-B 0.05 mm; IS-C 0.005 mm);
// `U-2.` → -2 mm, incremental, diameter; `G76 X27.6 Z-30. P1200 Q300 F1.5` → `F` 1.5 mm/rev,
// a lead. The units of a word are those after its block (`G20 X1.` is an inch value); while
// the state says nothing, the machine's.
//
// No dialect name anywhere: everything comes from the profile, the database and the state.

import { numberClassOf, resolveValue } from '$lib/core/machines/numbers';
import type { EffectiveMachine, ParamSource, Reading, ResolvedClass } from '$lib/core/machines/types';
import { spindleAngleWords } from '$lib/core/nc/spindleAngle';
import type { ModalState, ModalValue, NcToken } from '$lib/core/nc/types';
import { positionsUnread } from '$lib/core/profiles/positionsUnread';
import type { Profile } from '$lib/core/profiles/types';
import { cycleBlockOf, declaresBlocks, type CycleBlock } from './blocks';
import { axisWordsOf, isAssignmentWord, lookupCode } from './lookup';
import type { CodeDb, CodeEntry, CodeLookup, CodeParam } from './types';

/** What `readWord` answers for a word with an address. */
export interface WordReading {
  cls: ResolvedClass;
  /** The effective value as decimal text, or null (no class, a variable, or it needs a machine). */
  value: string | null;
  /**
   * The unit `value` is in: `mm`, `inch`, `deg`, `s`, a feed unit (`mm/rev`, `mm/min`,
   * `mm/tooth`, `1/min`); null without a class. With `readings` it is the unit of every
   * reading (P3.2a: a widening of "null without a value", so the readings can be shown).
   */
  unit: string | null;
  /** Where the reading comes from: the machine, a detected variant, or the profile's default. */
  source: ParamSource | null;
  /** With no machine and a reading that depends on one: every reading, the assumed default first. */
  readings: Reading[];
  /** Rule 3; null for a word that is no diameter word. */
  diameter: 'diameter' | 'radius' | 'unknown' | null;
  /** Rule 4. */
  incremental: boolean;
  /** Rule 5. */
  lead: boolean;
  /**
   * The number of the feed stored on the machine this feed word picks (Okuma `F1` to `F9`
   * without a point, `addresses.storedFeedMax`). Such a word has no class, value or unit.
   */
  storedFeed?: number;
}

/** The document's effective view (AD-31). */
export interface WordView {
  profile: Profile;
  db: CodeDb;
  machine: EffectiveMachine;
}

// ---------------------------------------------------------------------------
// The block's codes, as the class rules see them
// ---------------------------------------------------------------------------

function upper(text: string | undefined): string {
  return typeof text === 'string' ? text.toUpperCase() : '';
}

function contentAfter(tokens: readonly NcToken[], from: number): NcToken | null {
  for (let i = from + 1; i < tokens.length; i++) {
    const kind = tokens[i].kind;
    if (kind === 'whitespace') continue;
    return tokens[i];
  }
  return null;
}

/** The digits of a bare value word: the `200` of `CYCL DEF 200`, the `19.1` of a sub-block. */
function bareNumber(token: NcToken | null): string | null {
  if (!token || token.kind !== 'word' || token.address !== undefined) return null;
  return /^\d+(?:\.\d+)?$/.test(token.text) ? token.text : null;
}

/**
 * The entry a keyword names, joined with the number behind it where the database has the
 * pair (`CYCL DEF` + `200`), a sub-block by its cycle (`CYCL DEF 19.1` → `CYCL DEF 19`), and
 * the keyword alone otherwise (`TOOL CALL`, `LBL`). `joined` says whether the number belongs
 * to the code.
 */
export function keywordEntry(
  tokens: readonly NcToken[],
  index: number,
  db: CodeDb,
): { entry: CodeEntry | null; joined: NcToken | null } {
  const keyword = tokens[index];
  const name = keyword.address ?? keyword.text;
  const next = contentAfter(tokens, index);
  const digits = bareNumber(next);
  if (digits !== null && next) {
    const whole = /^(\d+)\.\d+$/.exec(digits)?.[1];
    for (const code of [`${name} ${digits}`, ...(whole !== undefined ? [`${name} ${whole}`] : [])]) {
      const entry = lookupCode(db, code);
      if (entry) return { entry, joined: next };
    }
  }
  return { entry: lookupCode(db, name), joined: null };
}

const NO_WORDS: ReadonlyMap<NcToken, CodeEntry> = new Map();

/**
 * The words of the block that belong to a code in front of them (`ownWords`), with that code: the `M2` of the Fagor
 * pocket `G87 … M2` is the kind of corner and no end of the program.
 * Where the entry says so (`ownWordsBefore`) the words in front of the code too: `S45 M19`.
 */
export function ownedWords(tokens: readonly NcToken[], db: CodeDb): ReadonlyMap<NcToken, CodeEntry> {
  let out: Map<NcToken, CodeEntry> | null = null;
  let owner: { entry: CodeEntry; words: Set<string> } | null = null;
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i];
    let entry: CodeEntry | null = null;
    if (token.kind === 'word' && token.address !== undefined && token.valueText !== undefined && !isAssignmentWord(token)) {
      if (owner?.words.has(token.address.toUpperCase())) {
        (out ??= new Map()).set(token, owner.entry);
        continue;
      }
      entry = lookupCode(db, token.address + token.valueText);
    } else if (token.kind === 'keyword') {
      entry = keywordEntry(tokens, i, db).entry;
    }
    if (entry?.ownWords !== undefined) {
      owner = { entry, words: new Set(entry.ownWords.map((word) => word.toUpperCase())) };
      if (entry.ownWordsBefore === true) {
        for (const word of tokens.slice(0, i)) {
          if (word.kind === 'word' && !isAssignmentWord(word) && owner.words.has((word.address ?? '').toUpperCase())) (out ??= new Map()).set(word, entry);
        }
      }
    }
  }
  return out ?? NO_WORDS;
}

/**
 * The entries of `blockCodes` that can say what `token` is. The code that owns the word comes first,
 * and one that owns another word with this address is left out: in `L X+5 F125 M103 F20` the F20 is
 * the percentage of `M103`, and the F125 the feed of the block.
 */
export function entriesFor(token: NcToken, blockTokens: readonly NcToken[], blockCodes: readonly CodeEntry[], db: CodeDb): readonly CodeEntry[] {
  const address = upper(token.address);
  const owns = (entry: CodeEntry): boolean => entry.ownWords?.some((word) => word.toUpperCase() === address) === true;
  if (address === '' || isAssignmentWord(token) || !blockCodes.some(owns)) return blockCodes;
  const owner = ownedWords(blockTokens, db).get(token);
  const others = blockCodes.filter((entry) => !owns(entry));
  return owner === undefined ? others : [owner, ...others];
}

/**
 * What the word is beside an oriented spindle, or null: the parameter of the M function that owns the
 * speed word, for a speed word with the number of a spindle (`M19 S2=45`, an angle).
 */
export function spindleAngleParam(token: NcToken, tokens: readonly NcToken[], speedAddress: string, db: CodeDb): CodeParam | null {
  if (speedAddress === '' || !isAssignmentWord(token)) return null;
  const param = (code: string): CodeParam | null => {
    const entry = lookupCode(db, code);
    if (!entry?.ownWords?.some((word) => word.toUpperCase() === speedAddress)) return null;
    return entry.params?.find((p) => p.address.toUpperCase() === speedAddress) ?? null;
  };
  let found: CodeParam | null = null;
  const words = spindleAngleWords(tokens, speedAddress, (code) => {
    const own = param(code);
    found ??= own;
    return own !== null;
  });
  return words?.has(token) === true ? found : null;
}

const ENTRIES = new WeakMap<readonly NcToken[], WeakMap<CodeDb, CodeEntry[]>>();

/**
 * The database entries of the codes the block writes, in written order (the twin of
 * `block_entries` in the Rust crate's `block.rs`): a code word (`G76`), a keyword with its number
 * (`CYCL DEF 200`), a call by its name (`CYCLE83`). A word written with `=` is a value and
 * never a code (`M3=3` is not `M33`), and so is a word another code owns ([`ownedWords`]).
 * Cached per token array.
 */
export function blockEntries(tokens: readonly NcToken[], db: CodeDb): CodeEntry[] {
  let perDb = ENTRIES.get(tokens);
  const cached = perDb?.get(db);
  if (cached) return cached;
  const out: CodeEntry[] = [];
  const owned = ownedWords(tokens, db);
  tokens.forEach((token, i) => {
    if (owned.has(token)) return;
    let entry: CodeEntry | null = null;
    if (token.kind === 'word' && token.address !== undefined && token.valueText !== undefined) {
      if (!isAssignmentWord(token)) entry = lookupCode(db, token.address + token.valueText);
    } else if (token.kind === 'call') {
      entry = lookupCode(db, token.address ?? '');
    } else if (token.kind === 'keyword') {
      entry = keywordEntry(tokens, i, db).entry;
    }
    if (entry && !out.includes(entry)) out.push(entry);
  });
  if (!perDb) {
    perDb = new WeakMap();
    ENTRIES.set(tokens, perDb);
  }
  perDb.set(db, out);
  return out;
}

/**
 * The entries of the codes in force that the block does not write (rule 2): the modal cycle,
 * the cycle the block calls (a defined cycle), the motion code, a pitch-feed mode of any
 * other group (Fanuc `G63`, the tapping mode, in force until `G64`: `pitchFeed` on a modal
 * code outside the cycle and motion groups), which the Rust crate reads off the groups
 * as `FeedModeTracker`'s pitch mode (`modal.rs`) and hands to `number_class_of` (`machine.rs`)
 * the same way, and (T120) a mode that gives the arc-centre words a meaning of its own
 * (`redefinesArcCentre`). Such a mode lends the block those words only (FB-2,
 * `arcCentreEntry`): the `Q` angle of `G43.5` does not reach a block under a modal `G83`,
 * whose `Q` stays a length. The crate reads the same through `arc_centre_modes` (`machine.rs`).
 *
 * `profile` names the arc-centre words for that last rule; `null` leaves it out, for a caller
 * that only looks for the owner of a feed word (`feedUnitSource`), which it never names.
 */
export function inForceEntries(
  after: ModalState,
  blockCodes: readonly CodeEntry[],
  db: CodeDb,
  profile: Profile | null,
): CodeEntry[] {
  const out: CodeEntry[] = [];
  // `lent` is what the code gives the block: the entry itself, or a part of it.
  const add = (entry: CodeEntry | null | undefined, lent: CodeEntry | null | undefined = entry): void => {
    if (entry && lent && !blockCodes.includes(entry) && !out.includes(lent)) out.push(lent);
  };
  for (const code of [after.activeCycle?.code, after.block.cycle, after.groups.motion?.code]) {
    if (typeof code !== 'string' || code === '') continue;
    add(lookupCode(db, code));
  }
  for (const [group, value] of Object.entries(after.groups)) {
    if (group === 'cycle' || group === 'motion' || typeof value?.code !== 'string' || value.code === '') continue;
    const entry = lookupCode(db, value.code);
    if (entry?.modal !== true) continue;
    if (entry.pitchFeed === true) add(entry);
    else if (profile !== null) add(entry, arcCentreEntry(entry, profile));
  }
  return out;
}

/**
 * T120: a modal code that declares one of the profile's arc-centre words (`addresses.arcCenter`)
 * as a parameter of its own gives that word its meaning for as long as it is in force, in the
 * blocks after it too. Fanuc `G41.6`, `G42.6` and `G43.5` are such codes: in the blocks they
 * govern, `I`, `J` and `K` are the tool direction, and read by the block's own codes alone they
 * were called arc centres. A code of the cycle or motion group is not asked here (rule 2 reads
 * those already), and no code is named: the database says which codes declare the words.
 */
export function redefinesArcCentre(entry: CodeEntry, profile: Profile): boolean {
  return arcCentreEntry(entry, profile) !== null;
}

const LENT = new WeakMap<CodeEntry, Map<string, CodeEntry | null>>();

/**
 * FB-2 (WX-NC-6): what a mode in force that redefines the arc-centre words lends a block it
 * does not write — a copy of `entry` that keeps only the parameters written with one of the
 * profile's `addresses.arcCenter`, or null when it declares none of them. Its other
 * parameters stay its own: under `G43.5` and a modal `G83`, the `Q` of the cycle is a length
 * and not the angle `G43.5` declares, and the two never disagree (T212). The same copy every
 * time for the same entry. The twin is `arc_centre_entry` in the Rust crate's `machine.rs`.
 */
export function arcCentreEntry(entry: CodeEntry, profile: Profile): CodeEntry | null {
  const centres = listOf(profile.addresses?.arcCenter);
  if (centres.length === 0) return null;
  const key = centres.join(',');
  let perEntry = LENT.get(entry);
  if (perEntry?.has(key)) return perEntry.get(key) ?? null;
  const params = (Array.isArray(entry.params) ? entry.params : []).filter((param) => centres.includes(upper(param?.address)));
  const lent: CodeEntry | null =
    params.length > 0
      ? { code: entry.code, label: entry.label, ...(entry.group !== undefined ? { group: entry.group } : {}), modal: true, params }
      : null;
  if (!perEntry) {
    perEntry = new Map();
    LENT.set(entry, perEntry);
  }
  perEntry.set(key, lent);
  return lent;
}

/**
 * The entry of a word written with `=` under a name the database describes as an entry of
 * its own, not as an address (`CTOL=0.02`, `ADIS=0.5`, `SVC=100`): the value behind the `=`
 * is data, so the entry is the name's whatever value follows. The hover is headed by it and
 * (T138) the inspector's row says what it is by it. Null for every other token, for an indexed
 * word (`S[2]=500`, read by its address) and for an entry marked for verification. `lookup`
 * is what `lookupWord` answered for the token: a code or an address it found comes first.
 */
export function valueWordEntry(db: CodeDb, token: NcToken, lookup: CodeLookup | null): CodeEntry | null {
  if (token.kind !== 'word' || token.address === undefined || token.index !== undefined) return null;
  if (!isAssignmentWord(token) || lookup?.entry || lookup?.address) return null;
  const entry = lookupCode(db, token.address);
  return entry && entry.verify !== true ? entry : null;
}

/**
 * P4h (plan §6.10 rule 11; T118). Which block of a two-block cycle the block of `blockTokens`
 * is: `cycleBlockOf` of the entry of `blockCodes` that declares its blocks, read from the
 * addresses the block writes. Null when no entry of the block declares blocks, when the words
 * do not tell, and when two such entries in one block answer differently (refuse rather than
 * guess). The twin is `block_cycle_of` (the Rust crate's `modal.rs`): every caller of
 * `number_class_of` there passes its answer as `cycle_block`, read from the tokens of the whole block.
 */
export function blockCycleOf(blockCodes: readonly CodeEntry[], blockTokens: readonly NcToken[]): CycleBlock | null {
  const cycles = blockCodes.filter((entry) => declaresBlocks(entry));
  if (cycles.length === 0) return null;
  const written: string[] = [];
  for (const t of blockTokens) {
    if (t.kind === 'word' && t.address !== undefined && t.valueText !== undefined) written.push(t.address);
  }
  const answers = new Set(cycles.map((entry) => cycleBlockOf(entry, written)));
  if (answers.size !== 1) return null;
  const [only] = answers;
  return only ?? null;
}

/** The parameter of `entry` written with `address`, if it declares one. */
export function paramOf(entry: CodeEntry | null | undefined, address: string): CodeParam | null {
  const want = upper(address);
  for (const param of Array.isArray(entry?.params) ? entry.params : []) {
    if (upper(param?.address) === want) return param;
  }
  return null;
}

// ---------------------------------------------------------------------------
// What the profile says about an address
// ---------------------------------------------------------------------------

function listOf(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((item): item is string => typeof item === 'string').map(upper) : [];
}

/** The feed words: the profile's feed address and every `feedUnitWords` key. */
export function isFeedWord(profile: Profile, address: string): boolean {
  const a = profile.addresses;
  const word = upper(address);
  if (word !== '' && upper(a?.feed) === word) return true;
  return Object.keys(a?.feedUnitWords ?? {}).some((key) => upper(key) === word);
}

/**
 * The number of the stored feed that a number written without a point picks, on a profile
 * with `addresses.storedFeedMax` (Okuma machining centre: `F1` to `F9`); null for every
 * other number. The twin of `word_marks::stored_feed` in the Rust crate.
 */
export function storedFeedNumber(profile: Profile, literal: string): number | null {
  const max = profile.addresses?.storedFeedMax;
  if (typeof max !== 'number' || !/^\+?\d+$/.test(literal)) return null;
  const number = Number(literal);
  return number >= 1 && number <= max ? number : null;
}

/** An axis word: `addresses.axes` or an incremental twin (`addresses.incremental`). */
export function isAxisWord(profile: Profile, address: string): boolean {
  const word = upper(address);
  if (listOf(profile.addresses?.axes).includes(word)) return true;
  return Object.keys(profile.addresses?.incremental ?? {}).some((key) => upper(key) === word);
}

/** The axis an incremental twin moves (`U` → `X`), or null. */
export function incrementalAxisOf(profile: Profile, address: string): string | null {
  const word = upper(address);
  for (const [twin, axis] of Object.entries(profile.addresses?.incremental ?? {})) {
    if (upper(twin) === word && typeof axis === 'string') return axis;
  }
  return null;
}

/** The unit of a class in a program in `units`. */
export function unitOfClass(cls: ResolvedClass, units: 'mm' | 'inch'): string | null {
  switch (cls) {
    case 'length':
    case 'increment':
      return units;
    case 'angle':
      return 'deg';
    case 'dwell':
      return 's';
    case 'feedPerMin':
      return `${units}/min`;
    case 'feedPerRev':
      return `${units}/rev`;
    case 'feedPerTooth':
      return `${units}/tooth`;
    case 'inverseTime':
      return '1/min';
    default:
      return null;
  }
}

/** The classes a feed rate has. */
const CLASSES_OF_FEED: ReadonlySet<ResolvedClass> = new Set<ResolvedClass>(['feedPerMin', 'feedPerRev', 'feedPerTooth', 'inverseTime']);

/** The units a word is read in: those after its block, else the machine's (rule 1). */
export function unitsAfter(after: ModalState | null, machine: EffectiveMachine): 'mm' | 'inch' {
  const value = after?.units?.value;
  if (value === 'mm' || value === 'inch') return value;
  return machine?.params?.units === 'inch' ? 'inch' : 'mm';
}

/**
 * The units the word `token` of class `cls` is read in. A feed word can have units of its own (Sinumerik
 * `F500` after `G70`); the lead of a thread there (`K1.5`) is a length and follows the positions.
 */
export function unitsOfWord(token: NcToken, cls: ResolvedClass, after: ModalState | null, { profile, machine }: Pick<WordView, 'profile' | 'machine'>): 'mm' | 'inch' {
  const own = CLASSES_OF_FEED.has(cls) && isFeedWord(profile, upper(token.address)) ? after?.feedUnits : undefined;
  return unitsAfter(own === undefined || after === null ? after : { ...after, units: own }, machine);
}

/**
 * What a written "1" of a feed of class `cls` is worth in inch/min in an inch program, where the
 * profile says so for the control (`addresses.feedInchStep`, Heidenhain `0.1`); null where the
 * feed is as written or the machine's own number format decides.
 */
export function feedInchStepOf(cls: ResolvedClass, machine: EffectiveMachine, units: 'mm' | 'inch'): string | null {
  const params = machine?.params;
  return cls === 'feedPerMin' && units === 'inch' && params?.numberInput === null ? (params.feedInchStep ?? null) : null;
}

/**
 * The block moves rotary axes alone (`L A+90 F100`). Their feed is in degrees per minute, in an
 * inch program too (TNC 640 Klartext 892903-18, p. 96), so it is no count of tenths of an inch.
 */
function movesRotaryAxesOnly(blockTokens: readonly NcToken[], profile: Profile): boolean {
  const angular = listOf(profile.addresses?.angular);
  const axes = blockTokens.flatMap((t) => (t.kind === 'word' && t.valueText !== undefined && isAxisWord(profile, upper(t.address)) ? [upper(t.address)] : []));
  return axes.length > 0 && axes.every((axis) => angular.includes(axis));
}

/**
 * The feed word stands behind an M function the database does not describe, whose own word it may
 * be (a percentage, say): read as tenths of an inch, an edit would write it times ten.
 */
function behindUnknownFunction(token: NcToken, blockTokens: readonly NcToken[], db: CodeDb): boolean {
  const last = blockTokens.slice(0, blockTokens.indexOf(token)).findLast((t) => t.kind === 'word' && upper(t.address) === 'M' && !isAssignmentWord(t));
  return last !== undefined && lookupCode(db, `M${last.valueText ?? ''}`) === null;
}

// ---------------------------------------------------------------------------
// The contract
// ---------------------------------------------------------------------------

/**
 * The reading of `token`, one of `blockTokens` (every token of the block, over all of its
 * lines), in the state `after` the block (rule 1). Null for a token without an address or a
 * value (a comment, a keyword alone, the bare tool axis of `TOOL CALL 1 Z`). A word whose
 * value is a variable or an expression gets a reading without a value.
 */
export function readWord(
  token: NcToken,
  blockTokens: readonly NcToken[],
  after: ModalState,
  view: WordView,
): WordReading | null {
  if (token.address === undefined || token.address === '' || token.valueText === undefined) return null;
  const { profile, db, machine } = view;
  const address = upper(token.address);

  const blockCodes = blockEntries(blockTokens, db);
  const inForce = inForceEntries(after, blockCodes, db, profile);
  const pitchFeed = after.block.pitchFeed === true || after.activeCycle?.pitchFeed === true;
  const feedWord = isFeedWord(profile, address);

  const cycleBlock = blockCycleOf(blockCodes, blockTokens);
  const readBy = entriesFor(token, blockTokens, blockCodes, db);
  let cls = numberClassOf(address, { profile, feedUnit: after.feedUnit, blockCodes: readBy, pitchFeed, inForce, cycleBlock });
  // Rule 2: a cycle in force whose number is a threading cycle elsewhere tells nothing about F.
  if (feedWord && after.pitchFeedAmbiguous !== null && after.pitchFeedAmbiguous !== undefined) cls = null;

  const units = unitsOfWord(token, cls, after, view);
  // 5b-14: no count of tenths of an inch where the feed is no feed of a path in inches.
  if (feedInchStepOf(cls, machine, units) !== null && (movesRotaryAxesOnly(blockTokens, profile) || behindUnknownFunction(token, blockTokens, db))) cls = null;
  const literal = token.value ?? null;

  // A one-digit feed without a point is the number of a feed stored on the machine, not a
  // rate (unless the block reads the word as a time or a thread lead).
  const stored =
    feedWord && !pitchFeed && (cls === null || CLASSES_OF_FEED.has(cls)) && literal !== null && !literal.hasPoint
      ? storedFeedNumber(profile, token.valueText)
      : null;
  if (stored !== null) {
    return { cls: null, value: null, unit: null, source: null, readings: [], diameter: null, incremental: false, lead: false, storedFeed: stored };
  }

  const resolved =
    literal === null ? { value: null, readings: [] as Reading[] } : resolveValue(literal, cls, machine, profile.machineParams, units);
  const hasReading = resolved.value !== null || resolved.readings.length > 0;

  // Rules 3–4 do not apply to a value of a code that makes the axis words data.
  const dataParam = blockCodes.some((entry) => axisWordsOf(entry) === 'data' && paramOf(entry, address) !== null);

  const diameterWords = listOf(profile.addresses?.diameter);
  const diameter = !dataParam && diameterWords.includes(address) ? diameterReading(after, profile, address) : null;

  const incremental =
    !dataParam &&
    (incrementalAxisOf(profile, address) !== null ||
      token.incremental === true ||
      (!positionsUnread(profile) && after.distance === 'incremental' && isAxisWord(profile, address)));

  const lead =
    feedWord &&
    cls === 'feedPerRev' &&
    [...blockCodes, ...inForce].some((entry) => entry.pitchFeed === true && paramOf(entry, address)?.unit === 'feedPerRev');

  return {
    cls,
    value: resolved.value,
    unit: hasReading ? unitOfClass(cls, units) : null,
    source: hasReading && cls !== null && cls !== 'count' ? (machine?.source?.numberInput ?? 'profile') : null,
    readings: resolved.readings,
    diameter,
    incremental,
    lead,
  };
}

/** The class a feed-unit setting gives a plain feed word. */
const CLASS_OF_FEED_UNIT: Readonly<Record<string, ResolvedClass>> = {
  'per-minute': 'feedPerMin',
  'per-rev': 'feedPerRev',
  'per-tooth': 'feedPerTooth',
  'inverse-time': 'inverseTime',
};

/**
 * The code that gave a feed word of class `cls` its unit, for "feed per minute (G94)": the
 * code in force whose `sets.feedUnit` gives that class; else a code of the block or in
 * force that declares the word as a parameter with that unit (Okuma `G101 … F`, a feed per
 * minute whatever `G95` says); else null. A feed-unit code whose unit contradicts the class
 * is never named. `blockLine` is the line a code written in the block is reported on.
 */
export function feedUnitSource(
  after: ModalState,
  db: CodeDb,
  cls: ResolvedClass,
  address: string,
  blockCodes: readonly CodeEntry[],
  blockLine: number,
): ModalValue | null {
  if (cls === null) return null;
  for (const value of Object.values(after.groups)) {
    if (!value || typeof value.code !== 'string') continue;
    const unit = lookupCode(db, value.code)?.sets?.feedUnit;
    if (unit === undefined) continue;
    if (CLASS_OF_FEED_UNIT[unit] === cls) return value;
    break; // the feed-unit group says something else: never name it for this class
  }
  // A feed class is never what a mode of the arc-centre words declares, so that rule is left out.
  const owner = [...blockCodes, ...inForceEntries(after, blockCodes, db, null)].find((entry) => paramOf(entry, address)?.unit === cls);
  if (!owner) return null;
  for (const value of Object.values(after.groups)) {
    if (value && typeof value.code === 'string' && lookupCode(db, value.code) === owner) return value;
  }
  const active = after.activeCycle;
  if (active && lookupCode(db, active.code) === owner) return { code: owner.code, line: active.line, assumed: false };
  return { code: owner.code, line: blockLine, assumed: false };
}

/**
 * AD-19 rule 11, the twin of `ModalInterpreter::diameter_reading` in the Rust crate's `modal.rs`: whether a word of
 * `address` is a diameter or a radius value in the state `s`. A word the profile does not list
 * under `addresses.diameter` is a radius; `absolute-only` (`DIAM90`) is a diameter while the
 * distance is absolute and a radius while it is incremental; `unknown` while that is unknown.
 */
export function diameterReading(s: ModalState, profile: Profile, address?: string): 'diameter' | 'radius' | 'unknown' {
  if (address !== undefined && !listOf(profile.addresses?.diameter).includes(upper(address))) return 'radius';
  // A profile without the parameter: every coordinate is what it says it is.
  if (s.diameter === null || s.diameter === undefined) return 'radius';
  const mode = s.diameter.mode;
  if (mode === 'on') return 'diameter';
  if (mode === 'off') return 'radius';
  if (s.distance === 'absolute') return 'diameter';
  if (s.distance === 'incremental') return 'radius';
  return 'unknown';
}
