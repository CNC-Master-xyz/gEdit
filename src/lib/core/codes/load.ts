// Loading a code database (plan §7.4). Owner: WP3.3.
//
// The file format is `docs/planning/code-assistant.md`, "Code database format". A built-in
// database goes through this function exactly like a user database from `<config>/codes/`, so
// the built-ins are checked by the same rules. Phase 3 (P3b prelude): the `templates` member is
// read by `core/templates/load.ts` (`loadTemplates`), its problems reported here with the path
// `templates[i]…`; `blocks: 2` marks a two-block cycle. B1: `CodeParam.block` (which block of
// such a cycle a parameter belongs to, checked by `checkBlockParams`) and `review: 'pending'`.
//
// Two levels of strictness, because a bad user database must not stop the app:
//   - the file itself has to be a database — an object with a `dialect` and a `codes`
//     array. If it is not, `loadCodeDb` throws `CodeDbError` and the caller falls back to
//     an empty database.
//   - a single broken entry, address or parameter is dropped and reported through
//     `onProblem`. The rest of the file still loads.
//
// `code` and `aliases` are stored normalised (`G01` → `G1`, `cycl def 200` →
// `CYCL DEF 200`), so the loaded database is canonical: completion inserts the canonical
// spelling and the duplicate check sees the same key the lookup will.

import { normalizeCode } from './lookup';
import { readDwell, readExpand, readExpandRole } from './expand';
import { loadTemplates } from '$lib/core/templates/load';
import type { CodeDb, CodeEntry, CodeParam, CodeSets, FrameParts, WordConflict } from './types';

/**
 * M6 (§7.2, AD-19). What a `sets` member may say, one list per member.
 *
 * The modal interpreter reads these and nothing else, so an unknown value has to be
 * dropped and reported rather than carried: a `feedUnit: "per-minutes"` that reached the
 * interpreter would leave the feed unit unknown on every block after it, and the reason
 * would be a typo nobody was told about.
 */
const SETS_VALUES = {
  feedUnit: ['per-minute', 'per-rev', 'per-tooth', 'inverse-time', 'travel-time'],
  speedUnit: ['rpm', 'surface'],
  distance: ['absolute', 'incremental'],
  units: ['mm', 'inch'],
  // Sinumerik `G70`/`G71`: checked against `units` in `readSets`.
  unitsFor: ['positions'],
  plane: ['XY', 'ZX', 'YZ'],
  // P9: `define`, `call` and `call-modal` are the "defined cycle" of §7.4 (Klartext);
  // Phase 3: `call-modal-next` makes the cycle written behind it modal (Sinumerik `MCALL`).
  cycle: ['start', 'cancel', 'define', 'call', 'call-modal', 'call-modal-next'],
  diameter: ['on', 'off', 'absolute-only'],
  // P9: which side a `speedLimit` bounds; checked against `speedLimit` in `readSets`.
  speedLimitBound: ['upper', 'lower'],
  // P10: tool centre point control on or off (decision of 2026-10-04, §7.16 #107).
  tcp: ['on', 'off'],
  // M10 (WP10.2, the program checks): the spindle, the driven tool's spindle, a rapid or a
  // feed move, radius and length compensation, the speed a code leaves behind, and the
  // language the control reads the program in.
  spindle: ['on', 'off'],
  toolSpindle: ['on', 'off'],
  motion: ['rapid', 'feed'],
  radiusComp: ['on', 'off'],
  lengthComp: ['on', 'off'],
  exitSpeed: ['zero'],
  language: ['iso', 'native'],
  // Phase 3 (P3a prelude, P3.7): an arc rather than a straight line, for the motion colours;
  // `cycle`: every block of the code is a whole pass (the lathe single-pass cycles).
  path: ['arc', 'cycle'],
  // Phase 4 (P4a prelude, plan §6.2, AD-42): what a mirror swaps. Each needs its partner
  // member (`path: 'arc'`, `radiusComp: 'on'`), checked in `readSets`.
  arcDirection: ['cw', 'ccw'],
  compSide: ['left', 'right'],
  // Phase 4 (P4b prelude, plan §6.3): the level a drilling cycle returns to while the code is
  // in force (Fanuc `G98` initial, `G99` the R point).
  cycleReturn: ['initial', 'r-plane', 'level', 'limit'],
  // Okuma `MODIN` and `MODOUT`: a program the control runs after every following move.
  callAfterMoves: ['on', 'off'],
  spindleWord: ['angle', 'speed'],
} as const satisfies Record<string, readonly string[]>;

/** P10: the `sets` members that are flags, `true` or absent (`false` is read as absent). */
const SETS_FLAGS = ['speedLimit', 'planeFromAxisWord'] as const;

/** M6 (§7.2, AD-31). How a cycle parameter's value is read, whatever its address suggests. */
const PARAM_UNITS: readonly NonNullable<CodeParam['unit']>[] = [
  'length',
  'angle',
  'feedPerMin',
  'feedPerRev',
  'dwell',
  'increment',
  'count',
  'feed',
];

/** P10 (R8, §7.2, §7.16 #106). What a parameter is to a program shift. */
const POSITIONS = ['tool-axis', 'none', 'other', 'mode'] as const;

/** P4a fix B1 (NC-2, §7 #311): an angle or a side of the working plane (`CodeParam.inPlane`). */
const IN_PLANE = ['angle', 'side'] as const;
/** What the count word of an arc code counts (`CodeParam.arcCount`). */
const ARC_COUNT = ['repeat', 'turns'] as const;
/** P4a fix B1 (NC-8, §7 #316): what the sign of a value is (`CodeParam.signOf`). */
const SIGN_OF = ['next-move'] as const;
/** D6-5: how an argument reads as no frame (`CodeParam.frameZero`). */
const FRAME_ZERO = ['zero', 'onesDigit'] as const;
/** `CodeEntry.keepsCycle`. */
const KEEPS_CYCLE = ['always', 'start-block'] as const;
/** `CodeEntry.ownSpindle`. */
const OWN_SPINDLE = ['starts', 'orients'] as const;
/** `CodeEntry.ratesFor`. */
const RATES_FOR = ['other-side', 'macro', 'next-program'] as const;
/** P4a fix B1 (NC-5, §7 #312): what a code does to the order the blocks run in (`CodeEntry.flow`). */
const FLOWS = ['jump', 'label', 'branch', 'else', 'branch-end', 'loop', 'loop-end', 'repeat'] as const;

/** P11 (§7.6). How a parameter's value names a program. */
const PROGRAM_NUMBERS = ['plain', 'packed'] as const;

/** P9 (R3, §7.2). What the axis words of a block are, where they are not a position. */
const AXIS_WORDS = ['data', 'machine'] as const;
/** P9 (R3, §7.2). Whether a code opens or closes a coordinate frame. */
const FRAMES = ['open', 'close'] as const;
/** M10 review (NC-2): `CodeEntry.pole`. */
const POLES = ['set', 'use'] as const;
/** v1.2.0 T144: `CodeEntry.machineType` (read only by the cycle form's filter), the values of a profile's `machineType`. */
const MACHINE_TYPES = ['mill', 'lathe'] as const;

/** M10 (WP10.2). The states `CodeEntry.conflicts` may name, besides `frame:<group>`. */
const CONFLICTS = ['tcp', 'radiusComp', 'lengthComp', 'cycle', 'surfaceSpeed', 'feedNotPerMinute'] as const;

/**
 * M10 (WP10.2). A list of conditions: one of `CONFLICTS`, `frame:<group>` or (manual-check fix
 * D6-3) `code:<code>`, that one code in force (`G43.4` refuses `G68`, not `G68.2`, which shares
 * its frame group); `!` in front to negate.
 */
function readConflicts(raw: unknown, path: string, report: (p: CodeDbProblem) => void): string[] | undefined {
  if (raw === undefined) return undefined;
  if (!Array.isArray(raw)) {
    report({ path, message: 'conflicts is not an array' });
    return undefined;
  }
  const out: string[] = [];
  raw.forEach((item, i) => {
    // P4.39b (the agreement with codes.schema.json): read exactly as written, as the Rust
    // crate compares it; " tcp" with a blank was read as "tcp" here and as nothing there.
    const text = typeof item === 'string' && item !== '' ? item : undefined;
    const name = text?.startsWith('!') ? text.slice(1) : text;
    const ok =
      name !== undefined &&
      ((CONFLICTS as readonly string[]).includes(name) || /^frame:[A-Za-z][A-Za-z0-9]*$/.test(name) || /^code:[A-Za-z][A-Za-z0-9.]*$/.test(name));
    if (ok && text !== undefined) out.push(text);
    else report({ path: `${path}[${i}]`, message: `has to be one of ${CONFLICTS.join(', ')}, frame:<group> or code:<code>` });
  });
  return out.length > 0 ? out : undefined;
}

/** Phase 5 (5d-20). `CodeEntry.wordConflicts`: a row with a fault is left out as a whole. */
function readWordConflicts(raw: unknown, path: string, report: (p: CodeDbProblem) => void): WordConflict[] | undefined {
  if (raw === undefined) return undefined;
  if (!Array.isArray(raw)) {
    report({ path, message: 'wordConflicts is not an array' });
    return undefined;
  }
  const out: WordConflict[] = [];
  raw.forEach((item, i) => {
    const at = `${path}[${i}]`;
    if (!isRecord(item)) {
      report({ path: at, message: 'has to be an object' });
      return;
    }
    let faults = 0;
    const count = (p: CodeDbProblem): void => {
      faults += 1;
      report(p);
    };
    const words = readWords(item.words, `${at}.words`, count);
    const conflicts = readConflicts(item.conflicts, `${at}.conflicts`, count);
    if (faults === 0 && (!words || !conflicts)) count({ path: at, message: 'needs words and conflicts' });
    const row: WordConflict = { words: words ?? [], conflicts: conflicts ?? [] };
    if (item.values !== undefined) {
      const values: unknown[] = Array.isArray(item.values) ? item.values : [];
      if (values.length === 0 || !values.every((v) => typeof v === 'string' && /^\d+$/.test(v))) {
        count({ path: `${at}.values`, message: 'has to be a list of whole numbers written as text' });
      } else {
        row.values = [...values] as string[];
      }
    }
    if (item.offsetInUse !== undefined) {
      const use = isRecord(item.offsetInUse) ? item.offsetInUse : {};
      const word = str(use.word);
      const codes = readWords(use.codes, `${at}.offsetInUse.codes`, count);
      if (word === undefined) count({ path: `${at}.offsetInUse.word`, message: 'has to be an address' });
      else row.offsetInUse = { word: word.toUpperCase(), ...(codes ? { codes } : {}) };
    }
    if (faults === 0) out.push(row);
  });
  return out.length > 0 ? out : undefined;
}

/** Phase 5 (5c-73). `CodeEntry.frameParts`. */
function readFrameParts(raw: unknown): FrameParts | undefined {
  if (!isRecord(raw)) return undefined;
  const word = str(raw.word);
  const number = str(raw.number);
  const values: unknown[] = Array.isArray(raw.values) ? raw.values : [];
  if (word === undefined || number === undefined || values.length === 0) return undefined;
  if (!values.every((v) => typeof v === 'string' && /^\d+$/.test(v))) return undefined;
  return { word: word.toUpperCase(), values: [...values] as string[], number: number.toUpperCase() };
}

/** M10 (WP10.2). A list of addresses or keywords, upper case. */
function readWords(raw: unknown, path: string, report: (p: CodeDbProblem) => void): string[] | undefined {
  if (raw === undefined) return undefined;
  if (!Array.isArray(raw)) {
    report({ path, message: 'is not an array' });
    return undefined;
  }
  const out: string[] = [];
  raw.forEach((item, i) => {
    const text = str(item);
    if (text !== undefined) out.push(text.toUpperCase());
    else report({ path: `${path}[${i}]`, message: 'has to be an address or a keyword' });
  });
  return out.length > 0 ? out : undefined;
}

/** D7.6: the blocks only the ISO dialect writes (`CodeEntry.isoMarks`). */
function readIsoMarks(raw: unknown, path: string, report: (p: CodeDbProblem) => void): CodeEntry['isoMarks'] {
  if (raw === undefined) return undefined;
  if (!Array.isArray(raw)) {
    report({ path, message: 'isoMarks is not an array' });
    return undefined;
  }
  const out: { codes: string[]; words: string[] }[] = [];
  raw.forEach((item: unknown, i) => {
    const mark = isRecord(item) ? item : {};
    const codes = readWords(mark.codes, `${path}[${i}].codes`, report);
    const words = readWords(mark.words, `${path}[${i}].words`, report);
    if (codes && words) out.push({ codes: codes.map(normalizeCode), words });
    else report({ path: `${path}[${i}]`, message: 'a mark needs codes and words' });
  });
  return out.length > 0 ? out : undefined;
}

/** The file is not a code database at all. */
export class CodeDbError extends Error {
  readonly path: string;
  constructor(path: string, message: string) {
    super(message);
    this.name = 'CodeDbError';
    this.path = path;
  }
}

/** One dropped entry, address or parameter. `path` points into the JSON. */
export interface CodeDbProblem {
  path: string;
  message: string;
}

function isRecord(v: unknown): v is Record<string, unknown> {
  return typeof v === 'object' && v !== null && !Array.isArray(v);
}

function str(v: unknown): string | undefined {
  return typeof v === 'string' && v.trim() !== '' ? v.trim() : undefined;
}

/**
 * A flag that is `true` or absent. A flag written as anything else (`"yes"`, `1`) is
 * reported and dropped: a typo that silently turns a check off is worse than one that
 * says so, and `false` is the same as not writing it.
 */
function flag(v: unknown, path: string, report: (p: CodeDbProblem) => void): true | undefined {
  if (v === true) return true;
  if (v !== undefined && v !== null && v !== false) report({ path, message: `${path.split('.').pop()} has to be true or false` });
  return undefined;
}

function num(v: unknown): number | undefined {
  return typeof v === 'number' && Number.isFinite(v) ? v : undefined;
}

/** A string member that has to be one of `allowed`; anything else is reported and dropped. */
function oneOf<T extends string>(
  raw: unknown,
  allowed: readonly T[],
  path: string,
  report: (p: CodeDbProblem) => void,
): T | undefined {
  if (raw === undefined) return undefined;
  // P4.39b (the agreement with codes.schema.json): the value as written. The scripts read the
  // file's own text (`param.get("position") == "none"`), so a value with blanks around it
  // (" none") was "none" here and nothing there; now it is reported here too.
  if (typeof raw === 'string' && (allowed as readonly string[]).includes(raw)) return raw as T;
  report({ path, message: `has to be one of ${allowed.join(', ')}` });
  return undefined;
}

/**
 * B1: the members of a parameter that change how its value is read or moved. On a two-block
 * entry an address declared once per block has to agree on all of them (`CodeParam.block`).
 */
const READING_MEMBERS = ['unit', 'position', 'axis', 'programNumber', 'lengthAlong', 'twin'] as const;

/**
 * B1 (`CodeParam.block`): on a two-block entry, an address is declared at most once per block
 * (a declaration without `block` counts for both), and two declarations of one address agree on
 * `READING_MEMBERS`, so a reader that does not know the block still reads the value right. A
 * declaration that breaks either rule is reported and dropped; the first one stays.
 *
 * P4h (plan §6.10 rule 11, the block-aware unit of AD-31; T118): `unit` alone may differ, and
 * only between a `block: 1` and a `block: 2` declaration (the `G76` `P`: a packed count in the
 * first block, the thread height in increments in the second). A reader that knows the block
 * reads that block's unit; one that does not finds two units and gives the word no class, so no
 * value is ever read with the other block's unit.
 */
function checkBlockParams(params: CodeParam[], path: string, report: (p: CodeDbProblem) => void): CodeParam[] {
  const kept: CodeParam[] = [];
  params.forEach((param, i) => {
    const blocks = param.block === undefined ? [1, 2] : [param.block];
    const others = kept.filter((k) => k.address === param.address);
    const clash = others.find((k) => k.block === undefined || blocks.includes(k.block));
    if (clash) {
      report({
        path: `${path}[${i}]`,
        message: `parameter ${param.address} is declared twice for the same block; declare it once per block with "block": 1 and "block": 2`,
      });
      return;
    }
    const perBlock = others.length > 0 && others[0].block !== undefined && param.block !== undefined;
    const differs =
      others.length > 0 ? READING_MEMBERS.find((m) => others[0][m] !== param[m] && !(m === 'unit' && perBlock)) : undefined;
    if (differs !== undefined) {
      report({
        path: `${path}[${i}].${differs}`,
        message: `parameter ${param.address} has to have the same ${differs} in both blocks; only its label may differ`,
      });
      return;
    }
    kept.push(param);
  });
  return kept;
}

/**
 * v1.2.0 NC fix round (NCR-9b, `CodeParam.twin`): a twin is kept only as half of a pair. The
 * parameter it names exists in the same code and names this one back, and of the two one is an
 * absolute position on the tool axis (`'tool-axis'`) and the other the same depth measured from
 * the reference plane (`'none'`). Anything else is reported and the twin dropped from both, so a
 * broken pair reads as two parameters without a twin, each an empty 0 on its own: a mistake can
 * only make a script refuse more.
 */
function checkTwins(params: CodeParam[], path: string, report: (p: CodeDbProblem) => void): void {
  const broken = new Set<CodeParam>();
  params.forEach((param, i) => {
    if (param.twin === undefined) return;
    const partner = params.find((p) => p !== param && p.address === param.twin);
    const roles = [param.position, partner?.position].sort().join(' ');
    let message: string | undefined;
    if (partner === undefined) message = `twin ${param.twin} is no other parameter of this code`;
    else if (partner.twin !== param.address) message = `twin ${param.twin} has to name ${param.address} as its twin too`;
    else if (roles !== 'none tool-axis') {
      message = `twin needs one parameter with "position": "tool-axis" and the other with "position": "none"`;
    }
    if (message === undefined) return;
    report({ path: `${path}[${i}].twin`, message });
    broken.add(param);
    if (partner !== undefined && partner.twin === param.address) broken.add(partner);
  });
  for (const param of broken) delete param.twin;
}

function readParams(
  raw: unknown,
  path: string,
  report: (p: CodeDbProblem) => void,
  twoBlocks = false,
): CodeParam[] | undefined {
  if (raw === undefined) return undefined;
  if (!Array.isArray(raw)) {
    report({ path, message: 'params is not an array' });
    return undefined;
  }
  const out: CodeParam[] = [];
  raw.forEach((item, i) => {
    const at = `${path}[${i}]`;
    if (!isRecord(item)) {
      report({ path: at, message: 'parameter is not an object' });
      return;
    }
    const address = str(item.address);
    const label = str(item.label);
    if (!address || !label) {
      report({ path: at, message: 'parameter needs an address and a label' });
      return;
    }
    const param: CodeParam = { address: address.toUpperCase(), label };
    if (flag(item.required, `${at}.required`, report)) param.required = true;
    const min = num(item.min);
    const max = num(item.max);
    if (min !== undefined) param.min = min;
    if (max !== undefined) param.max = max;
    // P4.39b (the agreement with codes.schema.json): a bound that is no number was dropped
    // without a word, so the form took any value; now it is reported.
    if (item.min !== undefined && min === undefined) report({ path: `${at}.min`, message: 'min has to be a number' });
    if (item.max !== undefined && max === undefined) report({ path: `${at}.max`, message: 'max has to be a number' });
    if (item.unit !== undefined) {
      // P4.39b: as written, like `oneOf`.
      const unit = item.unit;
      if (typeof unit === 'string' && (PARAM_UNITS as readonly string[]).includes(unit)) {
        param.unit = unit as CodeParam['unit'];
      } else {
        report({ path: `${at}.unit`, message: `unit has to be one of ${PARAM_UNITS.join(', ')}` });
      }
    }
    // B1 (NC-06): a count that is a real number; it means nothing without `unit: 'count'`.
    if (flag(item.decimals, `${at}.decimals`, report)) {
      if (param.unit === 'count') param.decimals = true;
      else report({ path: `${at}.decimals`, message: 'decimals needs "unit": "count"' });
    }
    // P10 (R8): an unknown role is dropped and reported, and the parameter is then "not
    // reviewed", which address arithmetic refuses: a typo can only make it refuse more.
    const position = oneOf(item.position, POSITIONS, `${at}.position`, report);
    if (position !== undefined) param.position = position;
    // M10 review (NC-3): the axis a parameter is a coordinate of; a letter or nothing.
    if (item.axis !== undefined) {
      const axis = str(item.axis);
      if (axis !== undefined && /^[A-Za-z]$/.test(axis)) param.axis = axis.toUpperCase();
      else report({ path: `${at}.axis`, message: 'axis has to be one axis letter' });
    }
    // P11: a parameter whose value names a program, for search; unknown values are dropped.
    const programNumber = oneOf(item.programNumber, PROGRAM_NUMBERS, `${at}.programNumber`, report);
    if (programNumber !== undefined) param.programNumber = programNumber;
    // P4a fix B1: an angle or a side of the plane (NC-2), the parameter whose 0 keeps the rotary
    // axes still (NC-11), a value whose sign is the direction of the next move (NC-8).
    const inPlane = oneOf(item.inPlane, IN_PLANE, `${at}.inPlane`, report);
    if (inPlane !== undefined) param.inPlane = inPlane;
    const arcCount = oneOf(item.arcCount, ARC_COUNT, `${at}.arcCount`, report);
    if (arcCount !== undefined) param.arcCount = arcCount;
    if (flag(item.keepsRotary, `${at}.keepsRotary`, report)) param.keepsRotary = true;
    // v1.2.0 manual-check fix round (D6-5, D6-6).
    if (flag(item.turnsRotary, `${at}.turnsRotary`, report)) param.turnsRotary = true;
    const frameZero = oneOf(item.frameZero, FRAME_ZERO, `${at}.frameZero`, report);
    if (frameZero !== undefined) param.frameZero = frameZero;
    if (item.frameCloses !== undefined) {
      const closes = typeof item.frameCloses === 'string' ? item.frameCloses : undefined;
      if (closes === undefined || closes === '') report({ path: `${at}.frameCloses`, message: 'has to be the argument as written, such as "\"0\""' });
      else param.frameCloses = closes;
    }
    if (item.machineValue !== undefined) {
      const value = typeof item.machineValue === 'string' ? item.machineValue.trim() : '';
      if (/^[+-]?\d+(\.\d+)?$/.test(value)) param.machineValue = value;
      else report({ path: `${at}.machineValue`, message: 'has to be a number written as text, such as "0"' });
    }
    const signOf = oneOf(item.signOf, SIGN_OF, `${at}.signOf`, report);
    if (signOf !== undefined) param.signOf = signOf;
    // v1.2 NC fix round (T009, T012): the axis a length lies along, or the working plane. A
    // length is no position: next to another role it is dropped, so address arithmetic reads
    // the parameter by that role alone.
    if (item.lengthAlong !== undefined) {
      const along = str(item.lengthAlong);
      if (along === undefined || !(along === 'plane' || /^[A-Za-z]$/.test(along))) {
        report({ path: `${at}.lengthAlong`, message: 'lengthAlong has to be one axis letter or "plane"' });
      } else if (param.position !== undefined && param.position !== 'none') {
        report({ path: `${at}.lengthAlong`, message: `lengthAlong needs no position or "position": "none", not "${param.position}"` });
      } else {
        param.lengthAlong = along === 'plane' ? along : along.toUpperCase();
      }
    }
    if (flag(item.lengthInForce, `${at}.lengthInForce`, report)) {
      if (param.lengthAlong !== undefined) param.lengthInForce = true;
      else report({ path: `${at}.lengthInForce`, message: 'lengthInForce needs lengthAlong' });
    }
    // v1.2 NC fix round (T013): the values that make a data setting write a tool offset; plain
    // whole numbers only. Checked against the entry's `shift` in `readEntry`.
    if (item.toolOffsetValues !== undefined) {
      const values = Array.isArray(item.toolOffsetValues) ? item.toolOffsetValues : null;
      if (values === null || values.length === 0 || !values.every((v) => typeof v === 'string' && /^\d+$/.test(v))) {
        report({ path: `${at}.toolOffsetValues`, message: 'toolOffsetValues has to be a list of whole numbers written as text' });
      } else {
        param.toolOffsetValues = [...values] as string[];
      }
    }
    // v1.2.0 NC fix round (NCR-9b): the parameter that gives the same depth the other way (DP and
    // DPR). Read as an address here; whether the two make a pair is checked over the whole list.
    if (item.twin !== undefined) {
      const twin = str(item.twin);
      if (twin !== undefined && twin.trim() !== '') param.twin = twin.trim().toUpperCase();
      else report({ path: `${at}.twin`, message: 'twin has to be the address of another parameter of this code' });
    }
    // Phase 4 (P4b prelude, plan §6.3): what the parameter is to the expansion of a drilling
    // cycle; kept only on an entry with `expand` (checked in `readEntry`).
    const expandRole = readExpandRole(item.expandRole, `${at}.expandRole`, report);
    if (expandRole !== undefined) param.expandRole = expandRole;
    // B1: the block of a two-block cycle this parameter belongs to; only on such an entry.
    if (item.block !== undefined) {
      if (item.block !== 1 && item.block !== 2) report({ path: `${at}.block`, message: 'block has to be 1 or 2' });
      else if (!twoBlocks) report({ path: `${at}.block`, message: 'block needs "blocks": 2 on the entry' });
      else param.block = item.block;
    }
    out.push(param);
  });
  checkTwins(out, path, report);
  const checked = twoBlocks ? checkBlockParams(out, path, report) : out;
  return checked.length > 0 ? checked : undefined;
}

function readAddresses(
  raw: unknown,
  report: (p: CodeDbProblem) => void,
): CodeDb['addresses'] {
  const out: CodeDb['addresses'] = {};
  if (raw === undefined) return out;
  if (!isRecord(raw)) {
    report({ path: 'addresses', message: 'addresses is not an object' });
    return out;
  }
  for (const [key, value] of Object.entries(raw)) {
    const at = `addresses.${key}`;
    const letter = str(key)?.toUpperCase();
    if (!letter) {
      report({ path: at, message: 'address has no name' });
      continue;
    }
    if (!isRecord(value)) {
      report({ path: at, message: 'address is not an object' });
      continue;
    }
    const label = str(value.label);
    if (!label) {
      report({ path: at, message: 'address has no label' });
      continue;
    }
    if (out[letter]) {
      report({ path: at, message: `duplicate address ${letter}` });
      continue;
    }
    const description = str(value.description);
    // P4.39b: a description that is no text was dropped without a word.
    if (value.description !== undefined && typeof value.description !== 'string') {
      report({ path: `${at}.description`, message: 'description has to be a text' });
    }
    out[letter] = description ? { label, description } : { label };
    // As on a code: written from the manuals and not reviewed by the owner yet.
    if (value.review === 'pending') out[letter].review = 'pending';
    else if (value.review !== undefined) report({ path: `${at}.review`, message: 'review has to be "pending"; read as reviewed' });
  }
  return out;
}

/**
 * M6 (§7.2, AD-19): what a code switches on. An unknown member or an unknown value is
 * dropped and reported; the rest of the entry still loads, because a wrong `sets` must not
 * take a label and a description with it.
 */
function readSets(raw: unknown, path: string, report: (p: CodeDbProblem) => void): CodeSets | undefined {
  if (raw === undefined) return undefined;
  if (!isRecord(raw)) {
    report({ path, message: 'sets is not an object' });
    return undefined;
  }

  const out: Record<string, unknown> = {};
  for (const [member, value] of Object.entries(raw)) {
    const at = `${path}.${member}`;
    if ((SETS_FLAGS as readonly string[]).includes(member)) {
      if (value === true) out[member] = true;
      else if (value !== false) report({ path: at, message: `${member} has to be true or false` });
      continue;
    }
    if (member === 'home') {
      const axes = Array.isArray(value) ? value.map((axis) => (typeof axis === 'string' ? axis.toUpperCase() : '')) : [];
      if (axes.length === 0 || !axes.every((axis) => /^[A-Z]$/.test(axis))) {
        report({ path: at, message: 'home has to be a list of axis letters' });
      } else if (new Set(axes).size < axes.length) report({ path: at, message: 'home names an axis twice' });
      else out.home = axes;
      continue;
    }
    const allowed = (SETS_VALUES as Record<string, readonly string[] | undefined>)[member];
    if (allowed === undefined) {
      report({ path: at, message: `${member} is not something a code sets` });
      continue;
    }
    // P4.39b: as written, like `oneOf`.
    if (typeof value !== 'string' || !allowed.includes(value)) {
      report({ path: at, message: `${member} has to be one of ${allowed.join(', ')}` });
      continue;
    }
    out[member] = value;
  }
  // P9: a bound without a limit says nothing a reader could act on, and a reader that
  // trusted it would have to guess which word is limited.
  if (out.speedLimitBound !== undefined && out.speedLimit !== true) {
    report({ path: `${path}.speedLimitBound`, message: 'speedLimitBound needs speedLimit: true' });
    delete out.speedLimitBound;
  }
  if (out.unitsFor !== undefined && out.units === undefined) {
    report({ path: `${path}.unitsFor`, message: 'unitsFor needs units' });
    delete out.unitsFor;
  }
  // Phase 4 (plan §6.2): a direction belongs to an arc and a side to a compensation that is
  // on; carried anywhere else, a mirror would swap a code that cuts no arc or compensates
  // nothing.
  if (out.arcDirection !== undefined && out.path !== 'arc') {
    report({ path: `${path}.arcDirection`, message: "arcDirection needs path: 'arc'" });
    delete out.arcDirection;
  }
  if (out.compSide !== undefined && out.radiusComp !== 'on') {
    report({ path: `${path}.compSide`, message: "compSide needs radiusComp: 'on'" });
    delete out.compSide;
  }
  return Object.keys(out).length > 0 ? (out as CodeSets) : undefined;
}

function readEntry(
  raw: unknown,
  path: string,
  report: (p: CodeDbProblem) => void,
): CodeEntry | null {
  if (!isRecord(raw)) {
    report({ path, message: 'entry is not an object' });
    return null;
  }
  const rawCode = str(raw.code);
  const label = str(raw.label);
  if (!rawCode) {
    report({ path, message: 'entry has no code' });
    return null;
  }
  if (!label) {
    report({ path: `${path}.label`, message: `entry ${rawCode} has no label` });
    return null;
  }

  const entry: CodeEntry = { code: normalizeCode(rawCode), label };
  const group = str(raw.group);
  if (group) entry.group = group;
  // P4.39b (the agreement with codes.schema.json): a group or a description that is no text
  // was dropped without a word; a group read as none changes the modal state.
  if (raw.group !== undefined && typeof raw.group !== 'string') report({ path: `${path}.group`, message: 'group has to be a text' });
  if (raw.description !== undefined && typeof raw.description !== 'string') {
    report({ path: `${path}.description`, message: 'description has to be a text' });
  }
  if (flag(raw.modal, `${path}.modal`, report)) entry.modal = true;
  if (flag(raw.pitchFeed, `${path}.pitchFeed`, report)) entry.pitchFeed = true;
  if (flag(raw.pitchFeedAmbiguous, `${path}.pitchFeedAmbiguous`, report)) entry.pitchFeedAmbiguous = true;
  if (flag(raw.tappingElsewhere, `${path}.tappingElsewhere`, report)) entry.tappingElsewhere = true;
  // P8: a dwell block's `F` is a time. The loader is what the scripts and the interpreter
  // read, so a flag the file sets and the loader drops would be a flag that does nothing.
  if (flag(raw.fNotFeed, `${path}.fNotFeed`, report)) entry.fNotFeed = true;
  // 2026-09: the scripts read these two from the loaded database as well.
  if (flag(raw.tapping, `${path}.tapping`, report)) entry.tapping = true;
  if (flag(raw.wordsAreData, `${path}.wordsAreData`, report)) entry.wordsAreData = true;
  if (flag(raw.argumentsBehind, `${path}.argumentsBehind`, report)) {
    if (raw.wordsAreData === true && raw.modal === true) entry.argumentsBehind = true;
    else report({ path: `${path}.argumentsBehind`, message: `argumentsBehind of ${entry.code} needs modal and wordsAreData` });
  }
  if (flag(raw.mayStopShort, `${path}.mayStopShort`, report)) entry.mayStopShort = true;
  const ownSpindle = oneOf(raw.ownSpindle, OWN_SPINDLE, `${path}.ownSpindle`, report);
  if (ownSpindle !== undefined) entry.ownSpindle = ownSpindle;
  if (flag(raw.actsAtDefinition, `${path}.actsAtDefinition`, report)) entry.actsAtDefinition = true;
  if (flag(raw.builderDatum, `${path}.builderDatum`, report)) entry.builderDatum = true;
  const keeps = oneOf(raw.keepsCycle, KEEPS_CYCLE, `${path}.keepsCycle`, report);
  if (keeps !== undefined) entry.keepsCycle = keeps;
  if (flag(raw.returnLevel, `${path}.returnLevel`, report)) entry.returnLevel = true;
  // P9 (R3): the two flags extents and address arithmetic read instead of code lists.
  const axisWords = oneOf(raw.axisWords, AXIS_WORDS, `${path}.axisWords`, report);
  if (axisWords !== undefined) {
    // Every word of a `wordsAreData` block is data already; calling its axis words a
    // machine position as well would be two answers to one question.
    if (entry.wordsAreData === true && axisWords !== 'data') {
      report({ path: `${path}.axisWords`, message: `axisWords of ${entry.code} contradicts wordsAreData` });
    } else {
      entry.axisWords = axisWords;
    }
  }
  const frame = oneOf(raw.frame, FRAMES, `${path}.frame`, report);
  if (frame !== undefined) entry.frame = frame;
  if (flag(raw.frameUnread, `${path}.frameUnread`, report)) {
    if (entry.frame === 'open') entry.frameUnread = true;
    else report({ path: `${path}.frameUnread`, message: `frameUnread of ${entry.code} needs frame "open"` });
  }
  const ratesFor = oneOf(raw.ratesFor, RATES_FOR, `${path}.ratesFor`, report);
  if (ratesFor !== undefined) {
    if (raw.wordsAreData === true) entry.ratesFor = ratesFor;
    else report({ path: `${path}.ratesFor`, message: `ratesFor of ${entry.code} needs wordsAreData` });
  }
  if (flag(raw.frameFromStart, `${path}.frameFromStart`, report)) {
    if (entry.frame === 'close' && entry.group !== undefined) entry.frameFromStart = true;
    else report({ path: `${path}.frameFromStart`, message: `frameFromStart of ${entry.code} needs frame "close" and a group` });
  }
  if (raw.frameEndsGroups !== undefined) {
    const groups = Array.isArray(raw.frameEndsGroups) ? raw.frameEndsGroups : [];
    const names = groups.filter((name): name is string => typeof name === 'string' && name.trim() !== '');
    if (names.length === 0 || names.length !== groups.length) report({ path: `${path}.frameEndsGroups`, message: 'has to be a list of group names' });
    else if (entry.frame === undefined) report({ path: `${path}.frameEndsGroups`, message: `frameEndsGroups of ${entry.code} needs frame` });
    else entry.frameEndsGroups = names;
  }
  // The frame opened axis by axis (Fanuc `G51.1 X0. Y0.`): the closing code ends it only for the
  // axes it names, so the axis words of the block have to be data.
  if (flag(raw.frameByAxis, `${path}.frameByAxis`, report)) {
    if (entry.frame !== 'open' || entry.axisWords !== 'data') {
      report({ path: `${path}.frameByAxis`, message: `frameByAxis of ${entry.code} needs frame "open" and axisWords "data"` });
    } else {
      entry.frameByAxis = true;
    }
  }
  // 5c-73: the blocks that open one frame together (Mazak `G68.2 P2`).
  if (raw.frameParts !== undefined) {
    const parts = readFrameParts(raw.frameParts);
    if (!parts) report({ path: `${path}.frameParts`, message: 'needs word, values (whole numbers written as text) and number' });
    else if (entry.frame !== 'open') report({ path: `${path}.frameParts`, message: `frameParts of ${entry.code} needs frame "open"` });
    else entry.frameParts = parts;
  }
  // P10: the close a code makes when it is written without values (`CYCLE800()`, `TRANS`).
  const bare = oneOf(raw.frameWithoutValues, ['close'] as const, `${path}.frameWithoutValues`, report);
  if (bare !== undefined) entry.frameWithoutValues = bare;
  // Owner decision of 2026-10-08 (M10-2): the angle words whose zero closes the frame.
  const zeroWords = readWords(raw.frameZeroWords, `${path}.frameZeroWords`, report);
  if (zeroWords) entry.frameZeroWords = zeroWords;
  // M12.5 (§7.16 #180): the sub-block whose empty block closes the tilt (`"1"`: an empty
  // `CYCL DEF 19.1`). Digits only, and only beside `frameZeroWords`, whose reading it ends.
  if (raw.frameEmptyCloses !== undefined) {
    const sub = typeof raw.frameEmptyCloses === 'string' ? raw.frameEmptyCloses.trim() : undefined;
    if (sub === undefined || !/^\d+$/.test(sub)) {
      report({ path: `${path}.frameEmptyCloses`, message: 'has to be a sub-block number such as "1"' });
    } else if (!entry.frameZeroWords) {
      report({ path: `${path}.frameEmptyCloses`, message: `frameEmptyCloses of ${entry.code} needs frameZeroWords` });
    } else {
      entry.frameEmptyCloses = sub;
    }
  }
  // P4a fix B1 (NC-15, §7 #317): the value at which the frameZeroWords read as no frame (a
  // scaling factor of 1); a plain number, and only beside frameZeroWords.
  if (raw.frameIdentity !== undefined) {
    const identity = typeof raw.frameIdentity === 'string' ? raw.frameIdentity.trim() : undefined;
    if (identity === undefined || !/^[+-]?\d+(\.\d+)?$/.test(identity)) {
      report({ path: `${path}.frameIdentity`, message: 'has to be a number written as text, such as "1"' });
    } else if (!entry.frameZeroWords) {
      report({ path: `${path}.frameIdentity`, message: `frameIdentity of ${entry.code} needs frameZeroWords` });
    } else {
      entry.frameIdentity = identity;
    }
  }
  // P4a fix B1: the order the blocks run in (NC-5), the workpiece blank (NC-12) and a code that
  // turns the rotary axes (NC-11); the geometry scripts read them from the loaded database.
  const flow = oneOf(raw.flow, FLOWS, `${path}.flow`, report);
  if (flow !== undefined) entry.flow = flow;
  if (flag(raw.blank, `${path}.blank`, report)) entry.blank = true;
  if (flag(raw.positionsRotary, `${path}.positionsRotary`, report)) entry.positionsRotary = true;
  // M10 (WP10.2): what the program checks read about a code besides its `sets`.
  const conflicts = readConflicts(raw.conflicts, `${path}.conflicts`, report);
  if (conflicts) entry.conflicts = conflicts;
  const wordConflicts = readWordConflicts(raw.wordConflicts, `${path}.wordConflicts`, report);
  if (wordConflicts) entry.wordConflicts = wordConflicts;
  if (flag(raw.alone, `${path}.alone`, report)) entry.alone = true;
  const requires = readWords(raw.requires, `${path}.requires`, report);
  if (requires) entry.requires = requires;
  const refusedWords = readWords(raw.refusedWords, `${path}.refusedWords`, report);
  if (refusedWords) entry.refusedWords = refusedWords;
  // Wave Y (T093): the cycles that read a DEF-active cycle's values (Klartext cycle 20 for the
  // SL cycles 21 to 24); address arithmetic reads it from the loaded database.
  const usedBy = readWords(raw.usedBy, `${path}.usedBy`, report);
  if (usedBy) entry.usedBy = usedBy;
  // B1 (A6): the words behind a code that are its own (Klartext `M128 F800`); the scripts read
  // them from the loaded database, so a member the loader dropped would be one they never see.
  const ownWords = readWords(raw.ownWords, `${path}.ownWords`, report);
  if (ownWords) entry.ownWords = ownWords;
  if (flag(raw.ownWordsBefore, `${path}.ownWordsBefore`, report)) entry.ownWordsBefore = true;
  const contour = oneOf(raw.contour, FRAMES, `${path}.contour`, report);
  if (contour !== undefined) entry.contour = contour;
  // M10 review: the pole, a program call and a coordinate shift (NC-2, NC-6, NC-7).
  const pole = oneOf(raw.pole, POLES, `${path}.pole`, report);
  if (pole !== undefined) entry.pole = pole;
  if (flag(raw.call, `${path}.call`, report)) entry.call = true;
  // P4b fix batch 3 (NC-6): a feed for this block only (`CYCL CALL POS … F300`); the modal
  // interpreters read it from the loaded database (rule 17).
  if (flag(raw.blockFeed, `${path}.blockFeed`, report)) entry.blockFeed = true;
  if (flag(raw.namesMainSpindle, `${path}.namesMainSpindle`, report)) entry.namesMainSpindle = true;
  if (flag(raw.shift, `${path}.shift`, report)) entry.shift = true;
  // P4a integration (§7 #299): a shift whose all-zero block is the reset (the Rust crate's `geom.rs` reads it).
  // P4a fix B1 (CODE-13): only on a shift or a data code of the offset group, as types.ts says.
  if (flag(raw.shiftZeroIsNone, `${path}.shiftZeroIsNone`, report)) {
    if (entry.shift === true || (entry.axisWords === 'data' && entry.group === 'offset')) entry.shiftZeroIsNone = true;
    else report({ path: `${path}.shiftZeroIsNone`, message: `shiftZeroIsNone of ${entry.code} needs shift or a data code of the offset group` });
  }
  if (flag(raw.verify, `${path}.verify`, report)) entry.verify = true;
  // B1: written from the manuals and not reviewed by the owner yet; changes nothing else.
  if (raw.review !== undefined) {
    if (raw.review === 'pending') entry.review = 'pending';
    else report({ path: `${path}.review`, message: 'review has to be "pending"; read as reviewed' });
  }
  // Phase 3 (P3b prelude): a cycle written in two blocks (the cycle form refuses it).
  if (raw.blocks !== undefined) {
    if (raw.blocks === 2) entry.blocks = 2;
    else report({ path: `${path}.blocks`, message: 'blocks has to be 2 (a cycle written in two blocks) or absent' });
  }
  const description = str(raw.description);
  if (description) entry.description = description;
  const params = readParams(raw.params, `${path}.params`, report, entry.blocks === 2);
  if (params) {
    // P4a fix B1 (NC-11): a parameter that keeps the rotary axes still means nothing on a code
    // that does not turn them.
    params.forEach((param, i) => {
      if (param.keepsRotary && entry.positionsRotary !== true) {
        report({ path: `${path}.params[${i}].keepsRotary`, message: 'keepsRotary needs positionsRotary on the entry' });
        delete param.keepsRotary;
      }
      if (param.turnsRotary && entry.positionsRotary !== true) {
        report({ path: `${path}.params[${i}].turnsRotary`, message: 'turnsRotary needs positionsRotary on the entry' });
        delete param.turnsRotary;
      }
      if ((param.frameZero !== undefined || param.frameCloses !== undefined) && entry.frame !== 'open') {
        report({ path: `${path}.params[${i}].frameZero`, message: 'frameZero and frameCloses need "frame": "open" on the entry' });
        delete param.frameZero;
        delete param.frameCloses;
      }
      // v1.2 NC fix round (T013): a tool-offset value only tells a shift code's blocks apart.
      if (param.toolOffsetValues !== undefined && entry.shift !== true) {
        report({ path: `${path}.params[${i}].toolOffsetValues`, message: 'toolOffsetValues needs shift on the entry' });
        delete param.toolOffsetValues;
      }
    });
    entry.params = params;
  }
  const sets = readSets(raw.sets, `${path}.sets`, report);
  if (sets) entry.sets = sets;
  const isoMarks = readIsoMarks(raw.isoMarks, `${path}.isoMarks`, report);
  if (isoMarks) {
    if (entry.sets?.language === 'iso') entry.isoMarks = isoMarks;
    else report({ path: `${path}.isoMarks`, message: `isoMarks of ${entry.code} needs sets.language "iso"` });
  }
  // Phase 4 (P4b prelude, plan §6.3): the expansion schema (after the parameters and `sets` it
  // refers to) and the dwell form. A role without a schema means nothing and is dropped, except
  // the repeat count: it says where the tool stands after the block, expanded or not.
  const expand = readExpand(raw.expand, entry, `${path}.expand`, report);
  if (expand !== undefined) entry.expand = expand;
  else {
    let repeats = false;
    entry.params?.forEach((param, i) => {
      if (param.expandRole === undefined) return;
      if (param.expandRole === 'repeat' && !repeats) {
        repeats = true;
        return;
      }
      report({ path: `${path}.params[${i}].expandRole`, message: `expandRole needs a schema (expand) on ${entry.code}` });
      delete param.expandRole;
    });
  }
  const dwell = readDwell(raw.dwell, entry, `${path}.dwell`, report);
  if (dwell !== undefined) entry.dwell = dwell;
  if (flag(raw.orient, `${path}.orient`, report)) entry.orient = true;
  // v1.2.0 T144: the machine type a code is for, where one database serves both. Its only
  // reader is the cycle form's `cycleEntries`, once the templates work's filter is merged
  // (until then nothing reads it); anything else is reported and dropped, so the entry is
  // offered to every program, as an unmarked one is.
  const machineType = oneOf(raw.machineType, MACHINE_TYPES, `${path}.machineType`, report);
  if (machineType !== undefined) entry.machineType = machineType;

  if (raw.aliases !== undefined) {
    if (!Array.isArray(raw.aliases)) {
      report({ path: `${path}.aliases`, message: `aliases of ${entry.code} is not an array` });
    } else {
      const aliases: string[] = [];
      raw.aliases.forEach((alias, i) => {
        const text = str(alias);
        if (!text) {
          report({ path: `${path}.aliases[${i}]`, message: 'alias is not a string' });
          return;
        }
        const key = normalizeCode(text);
        // An alias that only differs in zero padding or case is already covered by the
        // normalisation, so it is dropped without a word. It is a common way to write a
        // database and not a mistake.
        if (key === entry.code || aliases.includes(key)) return;
        aliases.push(key);
      });
      if (aliases.length > 0) entry.aliases = aliases;
    }
  }
  return entry;
}

/**
 * Reads and checks one code database file.
 *
 * Throws `CodeDbError` when the file is not a database. Broken or duplicated entries are
 * dropped and reported through `onProblem`; the shipped databases report nothing, which
 * is what `codes.data.test.ts` asserts.
 */
export function loadCodeDb(raw: unknown, onProblem?: (p: CodeDbProblem) => void): CodeDb {
  const report = onProblem ?? (() => {});

  if (!isRecord(raw)) throw new CodeDbError('', 'the code database is not an object');
  const dialect = str(raw.dialect);
  if (!dialect) throw new CodeDbError('dialect', 'the code database has no dialect id');
  if (!Array.isArray(raw.codes)) throw new CodeDbError('codes', 'codes is not an array');

  const version = num(raw.version);
  if (version === undefined) report({ path: 'version', message: 'version is missing; read as 1' });
  // P4.39b (the agreement with codes.schema.json): `remove` is consumed by `resolve.ts`, which
  // skips what it cannot read; a user file is read here on its own first (`stores/codes.ts`), so
  // a `remove` that removes nothing is said here.
  if (raw.remove !== undefined) {
    if (!Array.isArray(raw.remove)) report({ path: 'remove', message: 'remove has to be a list of codes' });
    else {
      raw.remove.forEach((code, i) => {
        if (str(code) === undefined) report({ path: `remove[${i}]`, message: 'has to be a code, such as "G81"' });
      });
    }
  }
  if (raw.removeTemplates !== undefined) {
    if (!Array.isArray(raw.removeTemplates)) report({ path: 'removeTemplates', message: 'removeTemplates has to be a list of template ids' });
    else {
      raw.removeTemplates.forEach((id, i) => {
        if (str(id) === undefined) report({ path: `removeTemplates[${i}]`, message: 'has to be the id of a template, such as "drill"' });
      });
    }
  }

  const addresses = readAddresses(raw.addresses, report);
  const codes: CodeEntry[] = [];
  const seen = new Map<string, string>();

  raw.codes.forEach((item, i) => {
    const path = `codes[${i}]`;
    const entry = readEntry(item, path, report);
    if (!entry) return;

    const clash = seen.get(entry.code);
    if (clash !== undefined) {
      report({ path, message: `duplicate code ${entry.code}, already defined by ${clash}` });
      return;
    }
    const kept: string[] = [];
    for (const alias of entry.aliases ?? []) {
      const owner = seen.get(alias);
      if (owner !== undefined) {
        report({
          path: `${path}.aliases`,
          message: `alias ${alias} of ${entry.code} is already defined by ${owner}`,
        });
        continue;
      }
      kept.push(alias);
    }
    if (kept.length > 0) entry.aliases = kept;
    else delete entry.aliases;

    seen.set(entry.code, path);
    for (const alias of kept) seen.set(alias, path);
    codes.push(entry);
  });

  const db: CodeDb = { dialect, version: version ?? 1, addresses, codes };
  // Phase 3 (P3b prelude): absent stays absent, so a database without templates is unchanged.
  if (raw.templates !== undefined) {
    db.templates = loadTemplates(raw.templates, (p) => report({ path: `templates${p.path}`, message: p.message }));
  }
  return db;
}

/** A database with nothing in it, for a dialect that has no file (or a broken one). */
export function emptyCodeDb(dialect: string): CodeDb {
  return { dialect, version: 0, addresses: {}, codes: [] };
}
