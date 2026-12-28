// What a word is where neither its number class nor the unit of its parameter says it: a table per
// family of controls. The code data describes these words in its labels ("Angle the spindle stops
// at"), but gives them no unit, because the unit of a parameter also decides how the rest of gEdit
// checks and shows it. So the kinds stand here. The calculator reads all of them; the inspector and the
// hover read them through `readingByKind`, so that no angle and no factor is called a length.
//
// Every row comes from the label of the code data or from a manual, named beside it. A word that is
// not listed has no kind here: the calculator then refuses a result that has one.

import type { InspectView } from '$lib/core/codes/inspect';
import { axisWordsOf, isAssignmentWord, lookupCode, normalizeCode } from '$lib/core/codes/lookup';
import type { CodeEntry } from '$lib/core/codes/types';
import { blockEntries, inForceEntries, isAxisWord, unitOfClass, unitsAfter, type WordReading } from '$lib/core/codes/wordValue';
import { resolveValue } from '$lib/core/machines/numbers';
import type { ModalState, NcToken } from '$lib/core/nc/types';
import type { ProgramBlock } from './selection';

/** All that a kind is read from: the tokens of the whole block. */
type BlockTokens = { readonly tokens: readonly NcToken[] };

/**
 * `number` picks or counts something (an offset, a mode, repeats): never a count of steps.
 * `factor` is a ratio (a scaling, a percentage), and some controls count it in steps.
 * `argument` is what a subroutine makes of it.
 */
export type WordKind = 'length' | 'angle' | 'time' | 'speed' | 'feed-per-tooth' | 'number' | 'factor' | 'argument';

/** The kinds that are no quantity with a unit: only a number that carries none goes there. */
export const NO_QUANTITY: ReadonlySet<WordKind | null> = new Set<WordKind | null>(['number', 'factor', 'argument']);

export interface WordKindRow {
  kind: WordKind;
  /** The codes whose word it is, in their block; a row without them holds for the word everywhere. */
  codes?: readonly string[];
  /** The words, or `axes` for every axis word of the block, or `all`. */
  words: readonly string[] | 'axes' | 'all';
  /** Only behind the code: in front of it the word is that of the move, and in later blocks too. */
  behind?: true;
  /** Only where no code of the block or in force has the word for itself. */
  free?: true;
}

const FANUC: readonly WordKindRow[] = [
  // Code data: the number of a work offset, an entry, a table, a reference point, a stored error, a mode.
  { kind: 'number', codes: ['G54', 'G54.1', 'G154', 'G10', 'G5', 'G8', 'G4.1', 'G30', 'G30.2', 'G31', 'G54.4', 'G68.2', 'G68.4', 'G81.1', 'G210'], words: ['P'] },
  { kind: 'number', codes: ['G5.1', 'G68.2', 'G68.4', 'G136', 'G210'], words: ['Q'] },
  { kind: 'number', codes: ['G10', 'G81.1', 'G210'], words: ['L'] },
  // Code data: repeats of a call.
  { kind: 'number', codes: ['M97', 'M98', 'M198', 'G65', 'G66', 'G66.1'], words: ['L'] },
  // The repeats of a drilling cycle: `L` in the Series 10/11 format and on Haas and Mazak, `K` else (21i-TB,
  // B-63604EN-01, p. 338; 0i-D, B-64304EN-1-01, p. 213). `free`: Brother has a second feed or speed there.
  { kind: 'number', codes: ['G81', 'G82', 'G83', 'G84', 'G85', 'G86', 'G87', 'G88', 'G89'], words: ['L'], free: true },
  // The axis of the constant surface speed: 30i-B, B-64484EN, p. 235; Mazak SmoothG, H749PB0026E, p. 160.
  // Beside a spindle word the number of the spindle: 0i-D, B-64303EN-1-02, p. 699 (0 to 32767).
  { kind: 'number', codes: ['G96', 'G97', 'M3', 'M4', 'M5', 'S'], words: ['P'], free: true },
];

/**
 * The angle of a line on a lathe, with and without the comma: direct drawing dimension programming, 30i-B, B-64484EN-1,
 * p. 381-382 (`C`, `R`, `A` or `,C`, `,R`, `,A`). An A axis is one too.
 */
const FANUC_LATHE: readonly WordKindRow[] = [...FANUC, { kind: 'angle', words: ['A', ',A'] }];

/** On a lathe these three are turning cycles, and nothing says what an `L` is there. */
const FANUC_MILL: readonly WordKindRow[] = [...FANUC, { kind: 'number', codes: ['G73', 'G74', 'G76'], words: ['L'], free: true }];

const OKUMA: readonly WordKindRow[] = [
  // Speeds of the driven tool and of the C axis, in turns per minute: OSP-P300, LG33-019-R22, p. 74 and 286.
  // The unit system leaves a speed alone (p. 39).
  { kind: 'speed', words: ['SB', 'SA'] },
  // Code data: "How often each call repeats", "Turret synchronization code".
  { kind: 'number', codes: ['G161', 'G162', 'G163', 'G164', 'G165', 'G166', 'G167', 'G168', 'G169', 'G170', 'G171'], words: ['Q'] },
];

const OKUMA_LATHE: readonly WordKindRow[] = [...OKUMA, { kind: 'number', words: ['P'], free: true }];

const SINUMERIK: readonly WordKindRow[] = [
  // 840D sl, NC programming (EN 2020), p. 316: `ROT <1st GeoAx><angle> …`; solid angles: Programmierhandbuch
  // Grundlagen (DE 2013), p. 324-325.
  { kind: 'angle', codes: ['ROT', 'AROT', 'ROTS', 'AROTS', 'CROTS'], words: 'axes' },
  // The same (DE 2019), p. 328: a scale factor for each axis.
  { kind: 'factor', codes: ['SCALE', 'ASCALE'], words: 'axes' },
  // The radius and the angle about the pole: Grundlagen, p. 183 and 203; in the units in force: DE 2019, p. 166.
  { kind: 'length', words: ['RP'] },
  // `ANG`: Grundlagen, p. 227. `SPOS`, `SPOSA`: DE 2019, p. 123; the code data says "in degrees". `RPL`: EN 2020, p. 316.
  { kind: 'angle', words: ['AP', 'ANG', 'SPOS', 'SPOSA', 'RPL'] },
  // `G95 FZ=`: DE 2019, p. 143-144.
  { kind: 'feed-per-tooth', words: ['FZ'] },
];

/**
 * The cycles whose `Q` parameters the table below knows, by number: `CYCL DEF 200` and `G200` have the same ones.
 * They are listed, because a machine builder's own cycle gives the same number another meaning.
 */
const HEIDENHAIN_CYCLES = [
  ...[20, 21, 22, 23, 24, 25, 200, 201, 202, 203, 204, 205, 206, 207, 208, 209, 220, 221, 225, 232, 233, 240, 241],
  ...[251, 252, 253, 254, 256, 257, 258, 262, 263, 264, 265, 267],
].flatMap((n) => [`CYCL DEF ${n}`, `G${n < 100 ? n + 100 : n}`]);

const q = (...numbers: readonly number[]): string[] => numbers.map((n) => `Q${n}`);

const HEIDENHAIN: readonly WordKindRow[] = [
  // TNC 640, Klartext (892903-18, 2019), p. 168 (`PA`, `PR`), p. 126 (`DL`, `DR`, `DR2`: in mm); code data: "Retract distance".
  { kind: 'length', words: ['PR', 'DL', 'DR', 'DR2', 'MB'] },
  // The same, p. 415 (`SPA` …), 417 (`PROPR` …), 419 (`EULPR` …). `ROT`: the code data of cycle 10.
  { kind: 'angle', words: ['PA', 'SPA', 'SPB', 'SPC', 'PROPR', 'PROMIN', 'EULPR', 'EULNU', 'EULROT', 'ROT'] },
  // Code data: "the factor SCL in sub-block 11.1"; TNC 640, Zyklen (892905-18, 2019), p. 237.
  { kind: 'factor', words: ['SCL'] },
  // A factor for each axis, `26.1 X 1.4 Y 0.6 CCX+15`: the same, p. 239.
  { kind: 'factor', codes: ['CYCL DEF 26'], words: ['X', 'Y', 'Z'] },
  // The angle of the spindle stop, `13.1 ANGLE 180`: the same, p. 369.
  { kind: 'angle', codes: ['CYCL DEF 13'], words: ['ANGLE', 'WINKEL'] },
  // The parameters of the cycles, by the labels of the code data; each number but Q256 means the same in every cycle here.
  // Clearances, depths, positions, infeeds, allowances, sizes, and the thread pitch Q239. Not listed: a factor, a
  // choice, a count and a percentage (Q2, Q9, Q15, Q213-Q215, Q343, Q351, Q366, Q367, Q370, Q377, Q395 …).
  {
    kind: 'length',
    codes: HEIDENHAIN_CYCLES,
    words: q(
      ...[1, 3, 4, 5, 6, 7, 8, 10, 14, 200, 201, 202, 203, 204, 205, 212, 216, 217, 218, 219, 220, 222, 223, 225, 226, 227, 237, 238, 239],
      ...[244, 249, 250, 251, 252, 257, 258, 259, 334, 335, 338, 342, 344, 356, 357, 358, 359, 368, 369, 375, 379, 386],
      ...[424, 425, 435, 446, 447, 448, 513, 517, 571, 574],
    ),
  },
  // The way back at a chip break: a distance, but a factor of the pitch in cycle 209 (the same, p. 143, 144).
  { kind: 'length', codes: HEIDENHAIN_CYCLES.filter((code) => !code.endsWith('209')), words: q(256) },
  { kind: 'factor', codes: ['CYCL DEF 209', 'G209'], words: q(256) },
  { kind: 'angle', codes: HEIDENHAIN_CYCLES, words: q(224, 248, 336, 374, 376, 378) },
  // In seconds: TNC 640, Zyklen (892905-18, 2019), p. 71.
  { kind: 'time', codes: HEIDENHAIN_CYCLES, words: q(210, 211, 255) },
];

const FAGOR_CALLS = [...Array.from({ length: 10 }, (_, i) => `G${180 + i}`), ...Array.from({ length: 20 }, (_, i) => `G${380 + i}`), '#PCALL', '#MCALL', '#PROBE'];
const FAGOR_PATTERNS = ['G160', 'G161', 'G162', 'G163', 'G164', 'G165'];

/**
 * Fagor CNC 8065/8070. The pages are those of the 8065 programming manual, Ref. 1309, and of the 8070 cycles, Ref. 0809
 * (`CY`), as docs/planning/syntax/syntax-fagor.md gives them.
 */
const FAGOR: readonly WordKindRow[] = [
  // The words of a call are parameters, "as in G1 X50 F400 G180 A2": p. 220-221, 226-227.
  { kind: 'argument', codes: FAGOR_CALLS, words: 'all', behind: true },
  // The angle of the spindle stop, on either side of M19: p. 124.
  { kind: 'angle', codes: ['M19'], words: ['S', ...Array.from({ length: 9 }, (_, i) => `S${i + 1}`)] },
  // The angle of the rotation, p. 182, and of a point in polar form, p. 65.
  { kind: 'angle', codes: ['G73', 'G2', 'G3'], words: ['Q'] },
  { kind: 'angle', words: ['Q'], free: true },
  // A scale factor, p. 184; mirror on and off, p. 178-181; percentages of the acceleration and the jerk, p. 99-103.
  { kind: 'factor', codes: ['G72', 'G130', 'G132'], words: ['S'], behind: true },
  { kind: 'factor', codes: ['G14', 'G130', 'G132', 'G134', 'G135'], words: 'axes', behind: true },
  // The order of the reference moves, p. 57; the role of an axis in the plane, p. 71; a parameter set, p. 190.
  { kind: 'number', codes: ['G74', 'G20', 'G112'], words: 'axes', behind: true },
  { kind: 'number', codes: ['G74', 'G112'], words: ['S'], behind: true },
  // A machine coordinate of the spindle as an axis: p. 78.
  { kind: 'argument', codes: ['G174'], words: ['S'], behind: true },
  // Repeats of a block, p. 33 and 227; the place and the magazine of a tool, p. 106.
  { kind: 'number', words: ['NR', 'POS', 'MZ'] },
  // The cycles: code data and CY p. 20-41. The words there are no axes, whatever their letter.
  { kind: 'length', codes: ['G82'], words: ['D', 'B', 'H', 'C', 'L'], behind: true },
  { kind: 'number', codes: ['G82', 'G83'], words: ['J'], behind: true },
  { kind: 'length', codes: ['G83'], words: ['B'], behind: true },
  { kind: 'number', codes: ['G84', 'G86'], words: ['R'], behind: true },
  { kind: 'length', codes: ['G87', 'G88'], words: ['D', 'B', 'C', 'L'], behind: true },
  { kind: 'length', codes: ['G87'], words: ['Q'], behind: true },
  // The positions of a pattern, CY p. 47-66. P to V are points to leave out, written as decimals (`Q10.013`).
  { kind: 'number', codes: ['G160', 'G161', 'G162', 'G163', 'G164'], words: ['K'], behind: true },
  { kind: 'number', codes: ['G161', 'G162'], words: ['D'], behind: true },
  { kind: 'number', codes: ['G163', 'G164', 'G165'], words: ['C'], behind: true },
  { kind: 'angle', codes: ['G163', 'G164'], words: ['I'], behind: true },
  { kind: 'argument', codes: FAGOR_PATTERNS, words: ['Q', 'R', 'S', 'T', 'U', 'V'], behind: true },
];

/** The dialects of the code data, by the family whose table they share. */
export const WORD_KIND_TABLES: Readonly<Record<string, readonly WordKindRow[]>> = {
  fanuc: FANUC_MILL,
  'fanuc-lathe': FANUC_LATHE,
  'fanuc-lathe-b': FANUC_LATHE,
  haas: FANUC_MILL,
  mazak: FANUC_MILL,
  'mazak-t': FANUC,
  brother: FANUC_MILL,
  okuma: OKUMA_LATHE,
  sinumerik: SINUMERIK,
  'sinumerik-mill': SINUMERIK,
  heidenhain: HEIDENHAIN,
  'heidenhain-iso': HEIDENHAIN,
  'fagor-8065': FAGOR,
};

const upper = (text: string | null | undefined): string => (text ?? '').toUpperCase();

/** The axis that is the angle under the polar coordinate command: the second one of the plane. */
const POLAR_ANGLE_AXIS: Partial<Record<ModalState['plane'], string>> = { XY: 'Y', ZX: 'X', YZ: 'Z' };

/**
 * Fanuc `G16`: the word of the first axis of the plane is the radius, that of the second the angle
 * (30i-B, B-64484EN-2, p. 52-54; the code data says the same). Not in a block whose words are data
 * or machine positions (p. 53: `G4`, `G10`, `G52`, `G53`, `G92` …). The Mazak command of that name
 * works only inside another mode, so nothing is said of it.
 */
function isPolarAngle(address: string, block: BlockTokens, after: ModalState, view: InspectView): boolean {
  if (view.db.dialect !== 'fanuc' || after.groups.polarCommand?.code !== 'G16') return false;
  if (POLAR_ANGLE_AXIS[after.plane] !== address) return false;
  return !blockEntries(block.tokens, view.db).some((entry) => ['data', 'machine'].includes(axisWordsOf(entry) ?? ''));
}

/** The codes a block writes, also those the code data does not know; `S` for a block with a spindle word. */
function codesOf(block: BlockTokens, view: InspectView): Set<string> {
  const codes = new Set(blockEntries(block.tokens, view.db).map((entry) => entry.code));
  for (const { kind, address, valueText } of block.tokens) {
    if (kind !== 'word' || address === undefined) continue;
    if (/^[GM]$/i.test(address)) codes.add(normalizeCode(`${address}${valueText ?? ''}`));
    else if (upper(address) === upper(view.profile.addresses?.spindle)) codes.add('S');
  }
  return codes;
}

/**
 * What a number without an address stands for, behind the word that names it: `CHF 2`, `MB 50`, `RPL=45`, `SCL 0.99`, and the
 * seconds of the Klartext dwell, `CYCL DEF 9.1 DWELL 5` (TNC 640, Zyklen, 892905-18, p. 367). `tokens` are those of
 * the line, `start` is the place of the number. Null where nothing says it.
 */
export function bareNumberKind(tokens: readonly NcToken[], start: number, block: ProgramBlock, view: InspectView): { word: string; kind: WordKind } | null {
  if (WORD_KIND_TABLES[view.db.dialect] === undefined) return null;
  const before = tokens.filter((token) => token.end <= start && token.kind !== 'whitespace' && !(token.kind === 'operator' && token.text === '='));
  const named = (token: NcToken | undefined): boolean => token?.kind === 'word' && token.address !== undefined && (token.valueText ?? '') === '';
  // A sign that stands by itself, `ROT +35`, is one of the number.
  const last = /^[+-]$/.test(before.at(-1)?.text ?? '') && named(before.at(-2)) ? before.at(-2) : before.at(-1);
  if (last === undefined) return null;
  const word = upper(last.address ?? last.text);
  if (view.db.dialect === 'heidenhain' && named(last)) {
    // The control writes these names with a blank behind them: `SCL 0.75`, `ANGLE 180`, `X 1.4` of cycle 26.
    const codes = codesOf(block, view);
    const row = HEIDENHAIN.find((row) => row.words.includes(word) && (row.codes === undefined || row.codes.some((code) => codes.has(code))));
    if (row !== undefined) return { word, kind: row.kind };
  }
  if (view.db.dialect === 'fagor-8065' && upper(last.address) === 'G' && !isAssignmentWord(last)) {
    // `G04 2` in seconds; `G131 80` and `G133 80`, a percentage for every axis (8065, p. 99-103).
    const code = normalizeCode(last.text);
    if (code === 'G4') return { word: last.text, kind: 'time' };
    if (code === 'G131' || code === 'G133') return { word: last.text, kind: 'factor' };
  }
  if (last.kind === 'keyword') {
    if (view.db.dialect.startsWith('heidenhain') && ['CHF', 'MB'].includes(word)) return { word, kind: 'length' };
    if (view.db.dialect.startsWith('sinumerik') && word === 'RPL') return { word, kind: 'angle' };
  }
  const dwell = blockEntries(block.tokens, view.db).some((entry) => entry.code === 'CYCL DEF 9') && before.some((token) => token.text === '9.1');
  return dwell && !/^[-+.\d]/.test(last.text) ? { word: last.text, kind: 'time' } : null;
}

/** The parameter of a cycle that is the pitch of a thread: `Q239` of Heidenhain; its sign is the hand of the thread (TNC 640, Zyklen, 892905-18, p. 154). */
export const isPitchParam = (token: NcToken, block: ProgramBlock, after: ModalState, view: InspectView): boolean =>
  view.db.dialect.startsWith('heidenhain') && upper(token.address) === 'Q239' && wordKindOf(token, block, after, view) === 'length';

/** What the table says the word stands for in its block, or null. */
export function wordKindOf(token: NcToken, block: BlockTokens, after: ModalState, view: InspectView): WordKind | null {
  const address = upper(token.address);
  if (address === '') return null;
  if (isPolarAngle(address, block, after, view)) return 'angle';
  const names = ({ words }: WordKindRow): boolean => words === 'all' || (words === 'axes' ? isAxisWord(view.profile, address) : words.includes(address));
  const written = blockEntries(block.tokens, view.db);
  /** Whether the word stands behind one of the codes in its block. */
  const isBehind = (codes: readonly string[]): boolean => {
    const at = block.tokens.findIndex((other) => blockEntries([other], view.db).some((entry) => codes.includes(entry.code)));
    return at >= 0 && block.tokens[at].start < token.start;
  };
  const table = (WORD_KIND_TABLES[view.db.dialect] ?? []).filter((row) => names(row) && (row.behind !== true || isBehind(row.codes ?? [])));
  const inForce = inForceEntries(after, written, view.db, view.profile);
  const declares = (entry: CodeEntry): boolean => (entry.params ?? []).some((param) => upper(param.address) === address);
  const of = (rows: readonly WordKindRow[], codes: ReadonlySet<string>): WordKindRow[] => rows.filter((row) => row.codes?.some((code) => codes.has(code)) === true);
  const strict = table.filter((row) => row.free !== true);
  const everywhere = strict.find((row) => row.codes === undefined)?.kind ?? null;

  // The codes of the block come before those in force, as for the class of a number.
  for (const { codes, entries } of [
    { codes: codesOf(block, view), entries: written },
    { codes: new Set(inForce.map((entry) => entry.code)), entries: inForce },
  ]) {
    const rows = of(strict, codes);
    const kinds = new Set<WordKind | null>(rows.map((row) => row.kind));
    // Two codes that say different things, or one that the table does not know: nobody knows.
    if (entries.some((entry) => declares(entry) && of(rows, new Set([entry.code])).length === 0)) kinds.add(everywhere);
    if (kinds.size > 0) return kinds.size === 1 ? [...kinds][0] : null;
  }
  // A word that is a code of its own (`CHF=2`, `RND=2`): the code data gives its unit.
  const named = isAssignmentWord(token) ? lookupCode(view.db, address)?.params?.find((param) => upper(param.address) === address) : undefined;
  if (named?.unit === 'length' || named?.unit === 'angle') return named.unit;
  // An argument of a macro is what the macro makes of it.
  if (written.some((entry) => entry.wordsAreData === true)) return null;
  const codes = new Set([...codesOf(block, view), ...inForce.map((entry) => entry.code)]);
  return table.find((row) => row.codes === undefined || of([row], codes).length > 0)?.kind ?? null;
}

/**
 * The word as its kind says, where that is not the class of its address: the `Z` of `ROT Z45` is an
 * angle, the `X` of `SCALE X2` a factor, `FZ=` a feed per tooth.
 */
export function readAsKind(token: NcToken, reading: WordReading, kind: WordKind | null, view: InspectView, units: 'mm' | 'inch'): WordReading {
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

/** The reading of a word as its kind says, where the block and the state say it: for the inspector and the hover. */
export function readingByKind(token: NcToken, reading: WordReading, tokens: readonly NcToken[], after: ModalState, view: InspectView): WordReading {
  const kind = wordKindOf(token, { tokens }, after, view);
  // A unit without a value is for the tape alone.
  return kind === 'feed-per-tooth' ? reading : readAsKind(token, reading, kind, view, unitsAfter(after, view.machine));
}
