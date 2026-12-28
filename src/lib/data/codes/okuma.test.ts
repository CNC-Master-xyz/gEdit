// What the shipped Okuma OSP database says (plan §8.4, AD-19, AD-31; gate G10 §8.7 items 3
// and 5a). Owner: WP8.3.
//
// Every assertion here decides what the editor tells a machinist, and most of them decide
// whether a program survives a script. This control reuses the Fanuc numbers for other
// things, and each of those is a trap:
//
//   - `G71`/`G72` are **thread** cycles here, not roughing cycles: their `F` is a lead.
//   - `G75`/`G76` add a chamfer or a round to a `G01` move; they are not cycles at all.
//   - `G80`–`G88` define and call the automatic roughing (LAP); `G80` cancels nothing.
//   - `G20`/`G21` return to a home position; they do not switch inch and millimetres.
//   - `G04` takes its time in `F`, so the `F` of a dwell block is not a feed.
//   - `U`/`W` are allowances, and `SB=` is the driven-tool spindle, not the main one.
//   - `M98`/`M99` set the pushing force of the tailstock quill; they call and end nothing
//     (G10 M8). `G92` has no function at all, and is a thread pass on a Fanuc lathe.
//
// `pitchFeed` on the wrong entry, or missing from the right one, scraps a thread, so those
// lists are written out in full and compared, not spot-checked. The parameter units are
// written out the same way: they are what AD-31 reads first when it decides what a number
// is worth in the machine's unit system (syntax-okuma.md §3.3).
//
// The file form comes through `resolveCodeDbFiles` (AD-17), so it is the merge result the
// app uses that is checked, and the loaded form through `loadCodeDb`.

import { describe, expect, it } from 'vitest';
import okumaJson from '$lib/data/codes/okuma.json';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { compileProfile } from '$lib/core/profiles/compile';
import { validateProfile } from '$lib/core/profiles/validate';
import { noMachine } from '$lib/core/machines/effective';
import { numberClassOf } from '$lib/core/machines/numbers';
import { t } from '$lib/i18n';
import { loadCodeDb, type CodeDbProblem } from '$lib/core/codes/load';
import { hoverAt } from '$lib/core/codes/hoverText';
import { lookupCode, normalizeCode } from '$lib/core/codes/lookup';
import { resolveCodeDbFiles } from '$lib/core/codes/resolve';
import type { CodeDb, CodeEntry, CodeParam } from '$lib/core/codes/types';
import type { FeedUnit, Profile } from '$lib/core/profiles/types';
import { ModalInterpreter } from '$lib/core/nc/modal';
import { renumber } from '$lib/core/transforms/renumber';
import { maskComments } from '$lib/core/nc/mask';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { LineState } from '$lib/core/nc/types';
import { ctx } from '../../../../tests/unit/helpers/modalIndex';

const DIALECT = 'okuma';

const problems: CodeDbProblem[] = [];
const db: CodeDb = loadCodeDb(okumaJson, (p) => problems.push(p));

const fileProblems: string[] = [];
const FILES = resolveCodeDbFiles(BUILTIN_CODE_DB_JSON, (dialect, p) =>
  fileProblems.push(`${dialect}: ${p.path}: ${p.message}`),
);

/** The resolved entries as they are written in JSON, codes normalised. */
const ENTRIES: CodeEntry[] = ((FILES[DIALECT]?.codes ?? []) as CodeEntry[]).map((entry) => ({
  ...entry,
  code: normalizeCode(entry.code),
}));

function entry(code: string): CodeEntry {
  const found = ENTRIES.find((e) => e.code === normalizeCode(code));
  if (!found) throw new Error(`no entry ${code}`);
  return found;
}

const codesWith = (predicate: (e: CodeEntry) => boolean): string[] =>
  ENTRIES.filter(predicate)
    .map((e) => e.code)
    .sort((a, b) => a.localeCompare(b, 'en', { numeric: true }));

const range = (from: number, to: number, prefix = 'G'): string[] =>
  Array.from({ length: to - from + 1 }, (_, i) => `${prefix}${from + i}`);

const OKUMA_PROFILE: Profile = (() => {
  const raw = BUILTIN_PROFILE_JSON.find((p) => (p as { id?: string }).id === 'okuma-osp');
  const checked = validateProfile(raw);
  if (!checked.ok) throw new Error(checked.errors.join('; '));
  return checked.profile;
})();

/** The modal group names §7.2 fixes; a modal entry may use no other. */
const MODAL_GROUPS = [
  'motion',
  'plane',
  'units',
  'distance',
  'feedmode',
  'spindlemode',
  'spindle',
  'coolant',
  'compensation',
  'lengthComp',
  'offset',
  'cycle',
  'cyclereturn',
  'diametermode',
];

describe('the shipped Okuma database', () => {
  it('loads and resolves without a single problem', () => {
    expect(problems).toEqual([]);
    expect(fileProblems).toEqual([]);
    expect(db.dialect).toBe(DIALECT);
    // It stands on its own: sharing numbers with the Fanuc databases is exactly what it
    // must not do, so it extends nothing (AD-17).
    expect((FILES[DIALECT] as { extends?: string }).extends).toBeUndefined();
    expect(db.codes.length).toBe(ENTRIES.length);
  });

  it('has no duplicate code and no duplicate alias', () => {
    const keys = ENTRIES.flatMap((e) => [e.code, ...(e.aliases ?? []).map(normalizeCode)]);
    expect(new Set(keys).size, keys.filter((key, i) => keys.indexOf(key) !== i).join(', ')).toBe(keys.length);
  });

  it('gives every entry and every address a label, and every parameter one too', () => {
    for (const e of ENTRIES) {
      expect(e.label?.length, e.code).toBeGreaterThan(0);
      expect(e.code, e.code).toBe(e.code.toUpperCase());
      for (const param of e.params ?? []) expect(param.label.length, `${e.code} ${param.address}`).toBeGreaterThan(0);
    }
    for (const [letter, address] of Object.entries(db.addresses)) {
      expect(address.label.length, letter).toBeGreaterThan(0);
    }
  });

  it('puts every modal code in a modal group §7.2 names', () => {
    for (const e of ENTRIES.filter((row) => row.modal)) {
      expect(MODAL_GROUPS, `${e.code} is modal in "${String(e.group)}"`).toContain(e.group);
    }
    // The profile's machine may set the power-on code of exactly these groups (§8.8).
    for (const group of OKUMA_PROFILE.machineParams?.modalGroups ?? []) {
      expect(ENTRIES.some((e) => e.modal && e.group === group), group).toBe(true);
    }
  });

  it('names every group hover shows', () => {
    // A code the owner has not confirmed never reaches hover (WP3.6), so its group needs no
    // message yet. Since G10 M8 the turret selection and the LAP codes are confirmed by the
    // manual and shown, so their groups have to be named like every other.
    for (const e of ENTRIES) {
      if (e.group === undefined) continue;
      const key = `assistant.group.${e.group}`;
      if (e.verify) continue;
      expect(t(key), `${e.code} is in group "${e.group}"`).not.toBe(key);
    }
    for (const group of ['turret', 'lap', 'pathmode']) {
      const shown = ENTRIES.filter((e) => e.group === group && e.verify !== true);
      expect(shown.length, group).toBeGreaterThan(0);
    }
  });

  it('describes every keyword the profile tokenizes', () => {
    const cp = compileProfile(OKUMA_PROFILE);
    const missing = (cp.profile.syntax.keywords ?? []).filter((keyword) => lookupCode(db, keyword) === null);
    expect(missing, 'keywords without an entry').toEqual([]);
  });

  it('ships the lathe subset of §8.4', () => {
    const codes = new Set(ENTRIES.map((e) => e.code));
    const expected = [
      'G0', 'G1', 'G2', 'G3', 'G4', 'G13', 'G14', 'G20', 'G21', ...range(31, 35),
      'G40', 'G41', 'G42', 'G50', 'G64', 'G65', ...range(71, 78), ...range(80, 88),
      'G90', 'G91', 'G94', 'G95', 'G96', 'G97', ...range(180, 189),
      'CALL', 'RTS', 'GOTO', 'IF', 'MODIN', 'MODOUT',
    ];
    expect(expected.filter((code) => !codes.has(code))).toEqual([]);
  });

  it('ships every M code of syntax-okuma.md §4.2, under its own meaning', () => {
    const expected = [
      'M0', 'M1', 'M2', 'M30', 'M3', 'M4', 'M5', 'M6', 'M8', 'M9', 'M12', 'M13', 'M14', 'M15', 'M16',
      'M17', 'M19', 'M22', 'M23', 'M24', 'M25', 'M26', 'M27', 'M32', 'M33', 'M34', ...range(40, 44, 'M'),
      'M48', 'M49', 'M55', 'M56', 'M60', 'M61', 'M73', 'M74', 'M75', 'M83', 'M84', 'M85', 'M88', 'M89',
      'M98', 'M99', 'M109', 'M110', 'M146', 'M147',
      // NC-5: the turret wait of the two-turret models (programming manual, simultaneous
      // machining), so Check Program can refuse it under nose radius compensation.
      'M100',
      // Control help round: standard and common option codes the programming manual describes
      // (its Section 5 and its M-code table).
      'M20', 'M21', 'M57', 'M58', 'M59', 'M63', 'M86', 'M87', 'M136', 'M140', 'M141',
      ...range(160, 165, 'M'),
      // A lathe with a tool changer (okuma-p300s-additions.md).
      'M228', 'M321', 'M323', 'M421', 'M423', 'M652',
      // 5h-06: how the keyway cycle G190 cuts.
      ...range(211, 214, 'M'),
    ];
    const codes = new Set(ENTRIES.map((e) => e.code));
    expect(expected.filter((code) => !codes.has(code))).toEqual([]);
    // Nothing a machine builder numbers for themselves: every other M number stays "machine
    // specific" in hover, never an error and never a guess (§8 header).
    expect(codesWith((e) => e.code.startsWith('M') && /^M\d+$/.test(e.code) && !expected.includes(e.code))).toEqual([]);
  });

  it('names no control maker and no machine builder in what it shows', () => {
    const brands = /\b(?:okuma|fanuc|siemens|sinumerik|heidenhain|mazak|dmg|haas|doosan|nakamura|traub|emco|biglia|mitsubishi|hurco|hardinge|tsugami)\b/i;
    const texts = [
      ...ENTRIES.flatMap((e) => [e.label, e.description ?? '', ...(e.params ?? []).map((p) => p.label)]),
      ...Object.values(db.addresses).flatMap((a) => [a.label, a.description ?? '']),
    ];
    expect(texts.filter((text) => brands.test(text))).toEqual([]);
  });
});

describe('the numbers this control uses for something else', () => {
  it('reads G71 and G72 as thread cycles whose F is a lead', () => {
    for (const code of ['G71', 'G72']) {
      expect(entry(code).pitchFeed, code).toBe(true);
      expect(entry(code).group, code).toBe('cycle');
      expect(entry(code).sets, code).toEqual({ cycle: 'start' });
    }
    expect(entry('G71').description).toMatch(/not a roughing cycle/);
  });

  it('reads G75 and G76 as a chamfer and a round of a G01 move, not as cycles', () => {
    for (const code of ['G75', 'G76']) {
      expect(entry(code).group, code).toBe('nonmodal');
      expect(entry(code).modal, code).toBeUndefined();
      expect(entry(code).sets, code).toBeUndefined();
      expect(entry(code).pitchFeed, code).toBeUndefined();
    }
    expect(entry('G75').description).toMatch(/not a grooving cycle/);
    expect(entry('G76').description).toMatch(/not a threading cycle here/);
  });

  it('reads G80 to G88 as the LAP shape and its calls, which cancel and drill nothing', () => {
    for (const code of range(80, 88)) {
      expect(entry(code).group, code).toBe('lap');
      expect(entry(code).sets, code).toBeUndefined();
      expect(entry(code).modal, code).toBeUndefined();
      // G10 M8: the manual describes LAP in full (its Section 8), so hover shows it.
      expect(entry(code).verify, code).toBeUndefined();
    }
    // The change of cutting conditions stands on the `$` lines of the G85 block, and its
    // new feeds are FA= and FB=, not F (syntax-okuma.md §3.1, §6.4).
    expect(entry('G84').description).toMatch(/starts with \$ and continues the G85 block/);
    expect((entry('G84').params ?? []).map((p) => p.address)).toEqual(['XA', 'ZA', 'DA', 'FA', 'XB', 'ZB', 'DB', 'FB']);
    expect(entry('G85').description).toMatch(/start with \$/);
    expect(entry('G80').description).toMatch(/does not cancel a drilling cycle/);
    for (const code of ['G81', 'G82', 'G83']) expect(entry(code).description, code).toMatch(/not a drilling cycle/);
    // G89 is no code of this control at all.
    expect(ENTRIES.some((e) => e.code === 'G89')).toBe(false);
  });

  it('reads G20 and G21 as home returns, and has no inch/metric code at all', () => {
    expect(entry('G20').description).toMatch(/not the inch switch/);
    expect(entry('G21').description).toMatch(/not the metric switch/);
    // The unit is the machine's parameter on this control (§8.8), never a program's code.
    expect(codesWith((e) => e.sets?.units !== undefined)).toEqual([]);
  });

  it('has no work-offset codes: the zero point lives in the control and G50 shifts it', () => {
    for (const code of range(54, 59)) expect(ENTRIES.some((e) => e.code === code), code).toBe(false);
    expect(entry('G50').description).toMatch(/shifts the zero point/);
  });
});

describe('what a code does to the modal state', () => {
  it('switches the distance mode, the feed unit and the speed unit', () => {
    expect(entry('G90').sets).toEqual({ distance: 'absolute' });
    expect(entry('G91').sets).toEqual({ distance: 'incremental' });
    expect(entry('G94').sets).toEqual({ feedUnit: 'per-minute' });
    expect(entry('G95').sets).toEqual({ feedUnit: 'per-rev' });
    expect(entry('G96').sets).toEqual({ speedUnit: 'surface' });
    expect(entry('G97').sets).toEqual({ speedUnit: 'rpm' });
    for (const code of ['G90', 'G91', 'G94', 'G95', 'G96', 'G97']) expect(entry(code).modal, code).toBe(true);
    // Nothing on this control switches the plane in a way the notes confirm. Diameter
    // programming is switched off by coordinate conversion (G137) and the Y-axis mode
    // (G138), where X is a radius, and back on by G136 (source review 2026-09, §4.1).
    expect(codesWith((e) => e.sets?.plane !== undefined)).toEqual([]);
    expect(codesWith((e) => e.sets?.diameter !== undefined)).toEqual(['G136', 'G137', 'G138']);
    expect(entry('G136').sets).toEqual({ diameter: 'on' });
    for (const code of ['G137', 'G138']) expect(entry(code).sets, code).toEqual({ diameter: 'off' });
    for (const code of ['G136', 'G137', 'G138']) {
      expect(entry(code).modal, code).toBe(true);
      expect(entry(code).group, code).toBe('diametermode');
    }
  });

  it('marks G50 as the spindle clamp, and nothing else', () => {
    expect(codesWith((e) => e.sets?.speedLimit === true)).toEqual(['G50']);
    expect(entry('G50').group).toBe('nonmodal');
  });

  it('keeps the moves and the thread passes in one modal group', () => {
    // A thread pass is a mode: the blocks after `G33 X29.4 Z-30 F2` that only change X cut
    // the next passes (syntax-okuma.md §6.2). `G00` or `G01` ends it. The synchronized feed
    // G36/G37 and the arc threads G112/G113 are motions of the same kind (G10 M8), and so
    // are the contour moves G101-G103 of a driven tool (M9, WP9.5a), and the side contour
    // arcs G132/G133, which the manual calls "G code modes" like G00 and G01 (B1).
    expect(codesWith((e) => e.group === 'motion')).toEqual([
      'G0', 'G1', 'G2', 'G3', ...range(31, 37), 'G101', 'G102', 'G103', 'G112', 'G113', 'G132', 'G133',
    ]);
    for (const code of codesWith((e) => e.group === 'motion')) expect(entry(code).modal, code).toBe(true);
  });

  it('starts a cycle on every cycle entry and cancels the driven-tool cycles with G180', () => {
    expect(codesWith((e) => e.sets?.cycle === 'start')).toEqual([
      'G71', 'G72', 'G73', 'G74', 'G77', 'G78', 'G107', 'G108', 'G178', 'G179',
      ...range(181, 191), 'G296', 'G297', 'G298',
    ]);
    expect(codesWith((e) => e.sets?.cycle === 'cancel')).toEqual(['G180']);
    // The turning cycles run once from their block; the driven-tool cycles repeat at every
    // following position until G180 (§6.3 of the notes).
    // The manual does not say whether G107 and G108 stay on (LG32-164-R30 p. 401-408). They count as
    // staying on, so a position alone in the next block is refused and not changed.
    for (const code of ['G71', 'G72', 'G73', 'G74', 'G77', 'G78']) expect(entry(code).modal, code).toBeUndefined();
    for (const code of ['G107', 'G108', 'G178', 'G179', 'G180', ...range(181, 191), 'G296', 'G297', 'G298']) {
      expect(entry(code).modal, code).toBe(true);
      expect(entry(code).group, code).toBe('cycle');
    }
  });
});

describe('the words a script must not scale', () => {
  it('marks every thread and tapping code as pitchFeed, and nothing else', () => {
    expect(codesWith((e) => e.pitchFeed === true)).toEqual([
      ...range(31, 37), 'G71', 'G72', 'G77', 'G78', 'G107', 'G108', 'G112', 'G113', 'G178', 'G179', ...range(184, 188), 'G298',
    ]);
    for (const code of codesWith((e) => e.pitchFeed === true)) {
      expect(['motion', 'cycle'], code).toContain(entry(code).group);
    }
  });

  // Owner decision of 2026-09-27: the speed of a tap is not scaled. The OSP manuals name
  // G77/G78 (compound tapping), G107/G108 (spindle synchronized tapping), G178/G179 and
  // G184/G298 (driven-tool tapping, right- and left-hand) and G36/G37 (synchronized tapping of the driven tool); the
  // driven-tool threads G185–G188 and the thread passes are threading, not tapping.
  it('marks the tapping codes, and no threading code, as tapping', () => {
    expect(codesWith((e) => e.tapping === true)).toEqual([
      'G36', 'G37', 'G77', 'G78', 'G107', 'G108', 'G178', 'G179', 'G184', 'G298',
    ]);
    for (const code of codesWith((e) => e.tapping === true)) {
      expect(entry(code).pitchFeed, code).toBe(true);
    }
  });

  it('refuses the F of a code that is a thread or a tap on other lathe controls', () => {
    // A Fanuc lathe program opened as Okuma — a `.MIN` file decides on its extension — would
    // otherwise have the lead of its G76 threading cycle scaled as a corner-round feed.
    // G10 M8: and of its G92 thread passes, a code this control does not assign at all.
    expect(codesWith((e) => e.pitchFeedAmbiguous === true)).toEqual(['G76', 'G84', 'G88', 'G92']);
    // 2026-09 (review finding NC1): G84 is the tapping cycle of the machining centres, whose
    // programs open with this profile (their `G15 H`/`G56 H` offsets), and G88 a tapping
    // cycle on other lathe controls. Their feed is refused, so their speed is left too;
    // G76 and G92 are threads elsewhere, whose speed stays scaled with a warning.
    expect(codesWith((e) => e.tappingElsewhere === true)).toEqual(['G84', 'G88']);
    expect(entry('G92').label).toBe('Not assigned on this control');
    expect(entry('G92').group).toBeUndefined();
    expect(entry('G92').modal).toBeUndefined();
    expect(entry('G92').verify).toBeUndefined();
  });

  it('reads the tailstock codes M98 and M99 as what they are here, not as a call and a return', () => {
    // G10 M8: a misdetected file used to show them as subprogram calls, and hover here said
    // nothing. On this control a subprogram is CALL and RTS.
    for (const code of ['M98', 'M99']) {
      expect(entry(code).label, code).toMatch(/^Tailstock quill/);
      expect(entry(code).verify, code).toBeUndefined();
      expect(entry(code).group, code).toBeUndefined();
    }
    expect(entry('M98').description).toMatch(/not a subprogram call/);
    expect(entry('M99').description).toMatch(/does not end a subprogram/);
    // M17 is an optional function; the lathe manual of 2020 describes it (source review).
    expect(entry('M17').verify).toBeUndefined();
    expect(entry('M17').description).toMatch(/does not end a subprogram/);
  });

  it('keeps the optional synchronized and arc-thread feeds away from the feed script', () => {
    // G36/G37 tie the feed to the driven tool, G112/G113 cut a thread along an arc. Their
    // F is never scaled. The special-functions manual gives the format of G112/G113, so
    // they are shown; no manual gives the format of G36/G37, so they stay out of hover.
    for (const code of ['G36', 'G37', 'G112', 'G113']) {
      expect(entry(code).pitchFeed, code).toBe(true);
      expect(entry(code).modal, code).toBe(true);
      expect(entry(code).group, code).toBe('motion');
    }
    for (const code of ['G36', 'G37']) expect(entry(code).verify, code).toBe(true);
    for (const code of ['G112', 'G113']) expect(entry(code).verify, code).toBeUndefined();
  });

  it('names the spindle selection of multi-spindle machines without making it a spindle state', () => {
    // G140-G143 decide which spindle the following words drive (compare Sinumerik SETMS).
    // Not modal: a modal entry in `spindle` would replace M3 as the main spindle's state.
    for (const code of ['G140', 'G141', 'G142', 'G143']) {
      expect(entry(code).group, code).toBe('spindle');
      expect(entry(code).modal, code).toBeUndefined();
    }
    // The multi-tasking operation manual describes G140/G141; G142/G143 appear only in the
    // code table of the older lathe manual (source review 2026-09).
    for (const code of ['G140', 'G141']) expect(entry(code).verify, code).toBeUndefined();
    for (const code of ['G142', 'G143']) expect(entry(code).verify, code).toBe(true);
  });

  it('marks G4 as the one code whose F is a time', () => {
    expect(codesWith((e) => e.fNotFeed === true)).toEqual(['G4']);
    expect(entry('G4').group).toBe('nonmodal');
    expect(entry('G4').description).toMatch(/not a feed/);
    expect(db.addresses.F.description).toMatch(/With G04 it is the dwell time/);
  });

  it('keeps the driven-tool speed away from the main spindle', () => {
    expect(db.addresses.SB.label).toBe('Driven-tool speed');
    expect(db.addresses.SB.description).toMatch(/not of the main spindle/);
    expect(db.addresses.S.description).toMatch(/unit system of the machine does not change it/);
    for (const code of ['M12', 'M13', 'M14']) {
      expect(entry(code).label, code).toMatch(/^Driven-tool spindle/);
      // Not modal: a modal entry would replace `M3` as the state of the *main* spindle.
      expect(entry(code).modal, code).toBeUndefined();
    }
    for (const code of ['M3', 'M4', 'M5']) expect(entry(code).modal, code).toBe(true);
  });

  it('reads U and W as allowances and L as the arc radius', () => {
    expect(db.addresses.U.description).toMatch(/not an incremental move/);
    expect(db.addresses.W.description).toMatch(/not an incremental move/);
    expect(db.addresses.L.description).toMatch(/does not take R/);
    expect(db.addresses.T.description).toMatch(/Four digits .* six digits/);
  });
});

// ---------------------------------------------------------------------------
// The parameter units (AD-31 step 1, syntax-okuma.md §3.3)
// ---------------------------------------------------------------------------
//
// The unit table of the notes gives every kind of word its own unit — lengths `X Z I K D
// H L U W`, feeds `F E`, angles `A B C`, times `F E` — and only the address classes of the
// profile (`X Z C Y`, `I K`) reach a class on their own. Everything else gets it here,
// per code, and this table is the one place it is written down, checked in both
// directions: every parameter it names carries exactly that unit, and no other one does.

type Unit = NonNullable<CodeParam['unit']>;

const DRIVEN_TOOL: Record<string, Unit> = { Q: 'count', E: 'dwell' };
/** T210: the feed marker on the driven-tool tapping feed (its F is tied to the pitch). */
const DRIVEN_TOOL_FEED: Record<string, Unit> = { ...DRIVEN_TOOL, F: 'feed' };
/**
 * Owner 2026-10-30: the drilling, boring, deep-hole and reaming cycles of the driven tool take
 * their feed per minute only; a feed per revolution is not allowed (LG33-019-R22 p.210, note 2).
 */
const DRIVEN_TOOL_FEED_PER_MIN: Record<string, Unit> = { ...DRIVEN_TOOL, F: 'feedPerMin' };
/** G178/G179: F follows the feed mode; D is the start angle, J the threads within the lead. */
const SYNCHRONIZED_TAPPING: Record<string, Unit> = { F: 'feed', D: 'angle', J: 'count', Q: 'count', L: 'length', LD: 'length', LK: 'length' };

const PARAM_UNITS: Record<string, Record<string, Unit>> = {
  G2: { L: 'length' },
  G3: { L: 'length' },
  G4: { F: 'dwell' },
  // B1: the number of a home or tool-change position stored in the machine's parameters.
  G20: { HP: 'count' },
  G21: { HP: 'count' },
  G24: { HP: 'count' },
  G171: { ATP: 'count', AHP: 'count' },
  // M9 (WP9.5a): the F of every thread code is its lead, a feed per revolution whatever the
  // feed mode says; a tap's F (G77, G78, G184) is not, it follows the feed unit in force.
  // NC-6: the lead change E and the phase shift C of the fixed thread cycles.
  G31: { F: 'feedPerRev', A: 'angle', E: 'feedPerRev', L: 'length', J: 'count', C: 'angle' },
  G32: { F: 'feedPerRev', A: 'angle', E: 'feedPerRev', L: 'length', J: 'count', C: 'angle' },
  G33: { F: 'feedPerRev', A: 'angle', E: 'feedPerRev', L: 'length', J: 'count', C: 'angle' },
  G34: { F: 'feedPerRev', E: 'feedPerRev', J: 'count' },
  G35: { F: 'feedPerRev', E: 'feedPerRev', J: 'count' },
  G71: { A: 'angle', B: 'angle', D: 'length', U: 'length', H: 'length', L: 'length', E: 'feedPerRev', F: 'feedPerRev', J: 'count', Q: 'count' },
  G72: { A: 'angle', B: 'angle', D: 'length', W: 'length', H: 'length', L: 'length', E: 'feedPerRev', F: 'feedPerRev', J: 'count', Q: 'count' },
  // T210: the feed marker on every feed rate whose unit is the one in force (a tap's F too).
  G73: { D: 'length', L: 'length', DA: 'length', E: 'dwell', F: 'feed' },
  G74: { D: 'length', L: 'length', DA: 'length', E: 'dwell', F: 'feed' },
  G75: { L: 'length' },
  G76: { L: 'length' },
  G77: { F: 'feed' },
  G78: { F: 'feed' },
  // 5h-06: like G77 and G78 the F follows the feed mode (LG32-164-R30 p. 401-408); D is a spindle angle.
  G107: { F: 'feed', D: 'angle' },
  G108: { F: 'feed', D: 'angle' },
  G84: { XA: 'length', ZA: 'length', DA: 'length', XB: 'length', ZB: 'length', DB: 'length', FA: 'feed', FB: 'feed' },
  G85: { D: 'length', U: 'length', W: 'length', F: 'feed' },
  G86: { D: 'length', U: 'length', W: 'length', F: 'feed' },
  G87: { U: 'length', W: 'length' },
  G88: { D: 'length', H: 'length', B: 'angle', U: 'length', W: 'length' },
  // M9 (WP9.5a): the contour moves of a driven tool cut at a feed per minute whatever the
  // feed mode is (LG33-019 chapter 9).
  G101: { F: 'feedPerMin' },
  G102: { L: 'length', F: 'feedPerMin' },
  G103: { L: 'length', F: 'feedPerMin' },
  G112: { F: 'feedPerRev' },
  G113: { F: 'feedPerRev' },
  // B1: the side contour arcs, whose format gives F in mm/min (LG33-019 chapter 9).
  G132: { L: 'length', F: 'feedPerMin' },
  G133: { L: 'length', F: 'feedPerMin' },
  G178: SYNCHRONIZED_TAPPING,
  G179: SYNCHRONIZED_TAPPING,
  G181: DRIVEN_TOOL_FEED_PER_MIN,
  G182: DRIVEN_TOOL_FEED_PER_MIN,
  G183: { ...DRIVEN_TOOL_FEED_PER_MIN, D: 'length', L: 'length' },
  G184: DRIVEN_TOOL_FEED,
  G185: { F: 'feedPerRev' },
  G186: { F: 'feedPerRev' },
  G187: { F: 'feedPerRev' },
  G188: { F: 'feedPerRev' },
  G189: DRIVEN_TOOL_FEED_PER_MIN,
  // 5h-06: E is the feed while going deeper, no dwell (LG33-019-R22 p. 215-218, LG32-113-R5 p. 284).
  G190: { D: 'length', U: 'length', W: 'length', F: 'feedPerMin', E: 'feedPerMin', Q: 'count' },
  G191: { F: 'feedPerMin', Q: 'count' },
  G296: DRIVEN_TOOL_FEED_PER_MIN,
  G297: DRIVEN_TOOL_FEED_PER_MIN,
  G298: DRIVEN_TOOL_FEED,
  // 5h-06: the codes that move or turn the coordinate system, and the repeated blocks.
  G11: { C: 'angle', A: 'angle' },
  G255: { C: 'angle', B: 'angle' },
  G254: { C: 'angle', B: 'angle' },
  G127: { B: 'angle' },
  G303: { CP: 'angle', CQ: 'angle', CR: 'angle', H: 'count' },
  COPY: { C: 'angle', A: 'angle', Q: 'count' },
  COPYE: { C: 'angle', A: 'angle' },
  CALL: { Q: 'count' },
  MODIN: { Q: 'count' },
};

describe('the parameter units', () => {
  it('carries exactly the unit of the table on every parameter, and none elsewhere', () => {
    const found: Record<string, Record<string, Unit>> = {};
    for (const e of ENTRIES) {
      for (const param of e.params ?? []) {
        if (param.unit === undefined) continue;
        (found[e.code] ??= {})[param.address] = param.unit;
      }
    }
    expect(found).toEqual(PARAM_UNITS);
  });

  it('uses no micron parameter: this control has none', () => {
    // `increment` is the Fanuc cycles' micron step (§8.2); here every length is read in the
    // machine's unit system like any other.
    expect(codesWith((e) => (e.params ?? []).some((p) => p.unit === 'increment'))).toEqual([]);
  });

  /** The class AD-31 gives `address` in a block of `codes` under `feedUnit`. */
  function classOf(address: string, codes: string[], feedUnit: FeedUnit = 'per-rev'): string | null {
    const blockCodes = codes.map((code) => {
      const found = lookupCode(db, code);
      if (!found) throw new Error(`no entry ${code}`);
      return found;
    });
    return numberClassOf(address, { profile: OKUMA_PROFILE, feedUnit, blockCodes, pitchFeed: false });
  }

  it.each([
    // Lengths: the profile's axes and arc centres on their own, the rest through a code.
    ['X', [], 'length'],
    ['Z', [], 'length'],
    ['I', [], 'length'],
    ['K', ['G77'], 'length'],
    ['D', ['G71'], 'length'],
    ['H', ['G72'], 'length'],
    ['L', ['G2'], 'length'],
    ['U', ['G71'], 'length'],
    ['W', ['G72'], 'length'],
    ['DA', ['G74'], 'length'],
    ['R', ['G181'], 'length'],
    // Feeds, by the feed mode — and a thread lead is per revolution whatever it says.
    ['F', [], 'feedPerRev'],
    ['E', ['G34'], 'feedPerRev'],
    // Angles.
    ['C', [], 'angle'],
    ['A', ['G71'], 'angle'],
    ['B', ['G71'], 'angle'],
    // Times: the F of G04 and the E of a cycle bottom.
    ['F', ['G4'], 'dwell'],
    ['E', ['G74'], 'dwell'],
    ['E', ['G181'], 'dwell'],
    ['E', ['G190'], 'feedPerMin'],
    // Counts, which no unit system touches.
    ['Q', ['CALL'], 'count'],
    ['Q', ['G181'], 'count'],
    ['J', ['G33'], 'count'],
    // No class at all: never converted.
    ['S', [], null],
    ['SB', [], null],
    ['SA', ['G185'], null],
    ['T', ['G74'], null],
    ['P', [], null],
    ['E', [], null],
  ] as const)('%s in a block of %j reads as %s', (address, codes, expected) => {
    expect(classOf(address, [...codes])).toBe(expected);
  });

  it('reads F by the feed mode, and as a lead in a thread block whatever the mode', () => {
    expect(classOf('F', [], 'per-minute')).toBe('feedPerMin');
    expect(classOf('F', ['G181'], 'per-minute')).toBe('feedPerMin');
    // Owner 2026-10-30 (LG33-019-R22 p.210): the driven-tool drilling, boring, deep-hole and
    // reaming feeds are per minute whatever the feed mode says; the tapping feed follows it.
    for (const code of ['G181', 'G182', 'G183', 'G189']) {
      expect(classOf('F', [code], 'per-rev'), code).toBe('feedPerMin');
      expect(classOf('F', [code], 'unknown'), code).toBe('feedPerMin');
    }
    expect(classOf('F', ['G184'], 'per-rev')).toBe('feedPerRev');
    expect(classOf('F', ['G33'], 'per-minute')).toBe('feedPerRev');
    expect(classOf('F', ['G71'], 'per-minute')).toBe('feedPerRev');
    expect(classOf('F', [], 'unknown')).toBeNull();
    // The dwell is a time under any feed mode.
    expect(classOf('F', ['G4'], 'per-minute')).toBe('dwell');
  });
});

describe('what is confirmed and what is not', () => {
  it('marks for verification exactly what the notes do not settle', () => {
    // G10 M8: the manual settles the turret selection (its Section 11), droop control
    // (Section 4), LAP (Section 8), the turret the constant cutting speed follows, and the
    // driven-tool tapping and threading cycles (Section 7 §8). The source review (2026-09)
    // read the 2020 lathe manual and two option manuals, which settle G17-G21, G112/G113,
    // G140/G141, G190/G191, M17 and the schedule and serial-line statements. 5h-06: the
    // words of G107/G108 are settled. Left: the format of G36/G37, the modality of G107/G108,
    // and G142/G143, which only the older code table names.
    expect(codesWith((e) => e.verify === true)).toEqual(['G36', 'G37', 'G107', 'G108', 'G142', 'G143']);
  });

  it('keeps the turning core in hover', () => {
    // The words of every program the notes show (§2.1, §6): a hover that stayed silent on
    // G71 or G95 would be no help where help matters most.
    for (const code of [
      'G0', 'G1', 'G2', 'G3', 'G4', 'G33', 'G40', 'G42', 'G50', 'G71', 'G74', 'G77', 'G90', 'G94', 'G95',
      'G96', 'G97', 'G180', 'G181', 'G183', 'G184', 'M3', 'M8', 'M13', 'M110', 'CALL', 'RTS', 'GOTO', 'IF',
      // G10 M8: confirmed by the manual.
      'G13', 'G14', 'G64', 'G65', 'G81', 'G84', 'G85', 'G87', 'G88', 'G92', 'G110', 'G111', 'G178', 'G185', 'M98', 'M99',
    ]) {
      expect(entry(code).verify, code).toBeUndefined();
    }
  });
});

/** The owner's review mark of a B1 entry (`CodeEntry.review`, schema of package A7-F). */
const reviewOf = (e: CodeEntry): unknown => (e as { review?: unknown }).review;

describe('B1: the lathe codes added from the manuals', () => {
  it('reads G20 and G21 as moves to positions in machine coordinates, numbered by HP', () => {
    // Like Fanuc G28/G30/G53: their positions are not in the program's frame, so extents
    // list such a block apart and address arithmetic leaves it as written.
    for (const code of ['G20', 'G21']) {
      expect(entry(code).axisWords, code).toBe('machine');
      expect(entry(code).group, code).toBe('nonmodal');
      expect(entry(code).modal, code).toBeUndefined();
      expect(entry(code).params?.map((p) => [p.address, p.unit]), code).toEqual([['HP', 'count']]);
      expect(lookupCode(db, code)?.axisWords, code).toBe('machine');
    }
    // The manual says the home position is reached at rapid; for the tool-change position
    // it does not say, so G21 claims no motion.
    expect(entry('G20').sets).toEqual({ motion: 'rapid' });
    expect(entry('G21').sets).toBeUndefined();
  });

  it('reads G93 as the inverse-time feed mode, beside G94 and G95', () => {
    expect(entry('G93').group).toBe('feedmode');
    expect(entry('G93').modal).toBe(true);
    expect(entry('G93').sets).toEqual({ feedUnit: 'inverse-time' });
    expect(codesWith((e) => e.group === 'feedmode')).toEqual(['G93', 'G94', 'G95']);
  });

  it('reads G119 as the side compensation plane, beside G17 to G19', () => {
    expect(codesWith((e) => e.group === 'plane')).toEqual(['G17', 'G18', 'G19', 'G119']);
    // Wave Y data batch: G119 stays in force until another plane code, like G17 to G19.
    expect(entry('G119').modal).toBe(true);
    expect(entry('G119').sets).toBeUndefined();
  });

  it('reads G132 and G133 as feed arcs on the side with a radius L', () => {
    for (const code of ['G132', 'G133']) {
      expect(entry(code).sets, code).toEqual({ motion: 'feed', path: 'arc' });
      expect(entry(code).pitchFeed, code).toBeUndefined();
      expect(entry(code).params?.map((p) => p.address), code).toEqual(['Z', 'C', 'L', 'F']);
      expect(entry(code).params?.find((p) => p.address === 'L')?.required, code).toBe(true);
    }
    expect(entry('G132').label).toMatch(/clockwise/);
    expect(entry('G133').label).toMatch(/counter-clockwise/);
  });

  it('reads G313 as the third turret, beside G13 and G14', () => {
    // Wave Y (T102): G314, turret D (OSP-P300 G-code list, 2014).
    expect(codesWith((e) => e.group === 'turret')).toEqual(['G13', 'G14', 'G313', 'G314']);
    expect(entry('G313').label).toBe('Turret C');
  });

  it('reads M85 as the LAP roughing that does not return, allowed in the G85 and G86 block', () => {
    expect(entry('M85').label).toMatch(/LAP roughing/);
    expect(entry('M85').sets).toBeUndefined();
    for (const code of ['G85', 'G86']) expect(entry(code).description, code).toMatch(/except M85/);
  });

  it('marks every entry B1 added or changed for the owner\'s review, and no other', () => {
    // And the four the P4a prelude flagged for the mirror (plan §6.2): G2, G3, G41, G42.
    expect(codesWith((e) => reviewOf(e) !== undefined)).toEqual([
      // P4a fix B1 (§7 #312, #316): the chamfer and corner round (G75, G76) and the jumps.
      // v1.2 NC fix round (NCF-A follow-up): the thread passes and the L-radius arcs (lengthAlong).
      // Manual-check fix D5-1: the change points of G84 as coordinates.
      // NC-5: the turret wait M100 refused under nose radius compensation.
      // Wave Y (T101, T102): G24, G25 and G314.
      // Wave Y data batch: G17, G18 and G19 held in force (modal), G18 at power-on.
      // Control help round: the M codes are new, G178/G179 say how F is worked out, and
      // G183 has the meaning of its L; G190 cuts on the side too, and G298 is new.
      // 5h-03: the cycles whose D, F, H, L and DA no longer take 0, or whose labels say what 0 does.
      // The lathe with a tool changer: G171, the M codes from M228 and TLID are new; G21, G24 and M6 say more.
      // 5h-07: the blank for the graphic; DRAW and END have a new text.
      // 5h-06: the frame codes, the words of the driven-tool cycles, G296 and G297.
      // 5h-30: G150 and G151.
      'COPY', 'COPYE',
      'DEF WORK', 'DEF WORKF', 'DRAW', 'END',
      'G2', 'G3', 'G10', 'G11', 'G17', 'G18', 'G19', 'G20', 'G21', 'G24', 'G25', ...range(31, 35), 'G41', 'G42',
      ...range(71, 78), 'G82', ...range(84, 88), 'G93', 'G102', 'G103', 'G105', 'G107', 'G108', 'G119', 'G126', 'G127',
      'G132', 'G133', 'G136', ...range(148, 151), 'G158', 'G159', 'G160', 'G171', 'G178', 'G179', ...range(180, 191),
      'G224', 'G254', 'G255', 'G296', 'G297', 'G298', 'G302', 'G303', 'G313', 'G314',
      'GOTO', 'IF', 'M6', 'M20', 'M21', 'M57', 'M58', 'M59', 'M63', 'M85', 'M86', 'M87', 'M100', 'M136', 'M140', 'M141', ...range(160, 165, 'M'),
      ...range(211, 214, 'M'), 'M228', 'M321', 'M323', 'M421', 'M423', 'M652',
      'PAINT', 'PAINTI', 'PAINTP', 'PAINTS', 'PAINTT', 'TLID',
    ]);
    for (const e of ENTRIES.filter((row) => reviewOf(row) !== undefined)) expect(reviewOf(e), e.code).toBe('pending');
  });
});

describe('B1 fix NC (NC-09): Okuma details', () => {
  it('names G21 positions as tool-change or return positions, HP up to 5; G20 HP up to 8', () => {
    expect(entry('G21').description).toMatch(/tool-change or return position/);
    expect(entry('G21').params?.find((p) => p.address === 'HP')).toMatchObject({ min: 1, max: 5 });
    expect(entry('G20').params?.find((p) => p.address === 'HP')).toMatchObject({ min: 1, max: 8 });
  });
  it('says M85 is LAP4 only', () => {
    expect(entry('M85').description).toMatch(/LAP4/);
  });
  it('refuses a plane change while nose-radius compensation is on (G17, G18, G119)', () => {
    for (const code of ['G17', 'G18', 'G119']) expect(entry(code).conflicts, code).toEqual(['radiusComp']);
  });
});

describe('manual-check fixes (2026-10-25): LAP, the fixed thread cycles and the third turret', () => {
  it('reads the change points of G84 as coordinates of X and Z, so a shift moves them (D5-1)', () => {
    // XA=/XB= are X coordinates written as a diameter, ZA=/ZB= Z coordinates (lathe manual,
    // LAP parameters). Address arithmetic and translate move them with their axis.
    const axes = Object.fromEntries((entry('G84').params ?? []).map((p) => [p.address, p.axis]));
    expect(axes).toEqual({ XA: 'X', ZA: 'Z', DA: undefined, FA: undefined, XB: 'X', ZB: 'Z', DB: undefined, FB: undefined });
    for (const address of ['XA', 'ZA', 'XB', 'ZB']) {
      expect(lookupCode(db, 'G84')?.params?.find((p) => p.address === address)?.axis, address).toBe(address[0]);
    }
  });

  it('reads G31, G32 and G33 as fixed thread cycles that go back to their start (D5-6)', () => {
    for (const code of ['G31', 'G32', 'G33']) {
      expect(entry(code).sets, code).toEqual({ motion: 'feed', path: 'cycle' });
      expect(lookupCode(db, code)?.sets?.path, code).toBe('cycle');
      expect(entry(code).description, code).toMatch(/goes back to the point it started from/);
      expect(entry(code).description, code).toMatch(/does not work out where a tapered pass starts/);
      expect(entry(code).pitchFeed, code).toBe(true);
    }
    // The sign of the taper says rising or falling, which is not the rule of other lathes.
    expect(entry('G33').params?.find((p) => p.address === 'I')?.label).toMatch(/plus for a rising taper, minus for a falling one/);
    expect(entry('G31').params?.find((p) => p.address === 'I')?.label).toMatch(/plus for a rising taper/);
    expect(entry('G32').params?.find((p) => p.address === 'K')?.label).toMatch(/plus for a rising slope/);
  });

  it('describes the start shift, the lead change and the phase shift of G31, G32 and G33 (NC-6)', () => {
    // OSP-P300 programming manual, fixed thread cycles: G33/G31 shift the start along Z by K,
    // G32 along X by I; E changes the lead per lead; C shifts the phase for a thread with
    // several starts. C is an angle and no position, so it is no move of a C axis.
    const param = (code: string, address: string) => lookupCode(db, code)?.params?.find((p) => p.address === address);
    for (const code of ['G31', 'G33']) {
      expect(param(code, 'K'), code).toMatchObject({ lengthAlong: 'Z' });
      expect(param(code, 'K')?.label, code).toMatch(/start along Z/);
    }
    expect(param('G32', 'I')).toMatchObject({ lengthAlong: 'X' });
    expect(param('G32', 'I')?.label).toMatch(/start along X/);
    for (const code of ['G31', 'G32', 'G33']) {
      expect(param(code, 'E'), code).toMatchObject({ unit: 'feedPerRev' });
      expect(param(code, 'C'), code).toMatchObject({ unit: 'angle', position: 'none' });
    }
  });

  it('refuses the turret wait M100 while nose radius compensation is on (NC-5, D2-4 b)', () => {
    // OSP-P300 programming manual, simultaneous machining: M100 during nose radius
    // compensation is an alarm. Check Program reports it as a state conflict.
    expect(entry('M100').conflicts).toEqual(['radiusComp']);
    expect(lookupCode(db, 'M100')?.conflicts).toEqual(['radiusComp']);
    expect((entry('M100') as { review?: unknown }).review).toBe('pending');
  });

  it('says which LAP values are diameters and increments (D5-9)', () => {
    const label = (code: string, address: string): string =>
      entry(code).params?.find((p) => p.address === address)?.label ?? '';
    for (const [code, address] of [
      ['G85', 'D'], ['G86', 'D'], ['G84', 'DA'], ['G84', 'DB'], ['G88', 'D'], ['G88', 'H'],
    ]) {
      expect(label(code, address), `${code} ${address}`).toMatch(/as a diameter and incremental$/);
    }
    for (const [code, address] of [['G84', 'XA'], ['G84', 'XB'], ['G85', 'U'], ['G86', 'U'], ['G87', 'U'], ['G88', 'U']]) {
      expect(label(code, address), `${code} ${address}`).toMatch(/as a diameter/);
    }
  });

  it('keeps G313 as turret C for review and says where the number means something else (D2-6)', () => {
    expect((entry('G313') as { review?: unknown }).review).toBe('pending');
    expect(entry('G313').description).toMatch(/G312 and G313 are contour codes for the side face/);
    expect(entry('G313').description).toMatch(/G314 for turret D/);
  });
});

describe('Wave Y: the plane code in force', () => {
  /** The plane group of the modal state after each line (index 0: the power-on state). */
  function planes(lines: readonly string[]): (string | undefined)[] {
    const c = ctx('okuma-osp');
    const interp = new ModalInterpreter(c.cp, c.db);
    let state: LineState | undefined;
    const out = [interp.state().groups.plane?.code];
    lines.forEach((line, i) => {
      const r = tokenizeLine(line, c.cp, state);
      state = r.state;
      interp.update(r.tokens, i + 1, maskComments(line, c.cp));
      out.push(interp.state().groups.plane?.code);
    });
    return out;
  }

  it('holds G17, G18, G19 and G119 until another plane code, from G18 at power-on', () => {
    // The control selects G18 at power-on and after a reset; G17 and G19 work in the Y-axis
    // mode (M110), G119 is a plane of its own, and each stays until another plane code.
    for (const code of ['G17', 'G18', 'G19', 'G119']) {
      expect(entry(code).modal, code).toBe(true);
      expect(entry(code).group, code).toBe('plane');
      expect(entry(code).sets, code).toBeUndefined();
    }
    expect(OKUMA_PROFILE.modal?.initial?.plane).toBe('G18');
    expect(planes(['G0 X100. Z5.', 'M110', 'G17', 'G1 X40. Y0 F100', 'G19', 'G1 Z-2.', 'G119', 'G1 X0', 'G18', 'G0 X200.'])).toEqual([
      'G18', 'G18', 'G18', 'G17', 'G17', 'G19', 'G19', 'G119', 'G119', 'G18', 'G18',
    ]);
    // They choose the compensation plane only: no working plane is set, the turning plane
    // ZX stays the one the geometry reads.
    const c = ctx('okuma-osp');
    expect(new ModalInterpreter(c.cp, c.db).state().plane).toBe('unknown');
  });
});

describe('control help round: the entries added from the manuals', () => {
  it('says that L of G183 is the depth after which the drill comes right out, not a relief', () => {
    // OSP-P300 programming manual, deep-hole drilling: pecks of D with a small pull-back until
    // the depth L is reached, then back to the start of the cut. The pull-back is a setting.
    const l = entry('G183').params?.find((p) => p.address === 'L');
    expect(l?.label).toMatch(/comes right out/);
    expect(entry('G183').description).not.toMatch(/reliev/);
  });

  it('says how the F of the synchronized tapping cycles is worked out', () => {
    for (const code of ['G178', 'G179']) {
      expect(entry(code).description, code).toMatch(/pitch times SB; in feed per revolution \(G95\) F is the pitch/);
    }
  });

  it('gives the new M codes no modal state', () => {
    // They set overrides, interlocks and waits. A modal entry in `spindle` would replace M3.
    for (const code of ['M20', 'M21', 'M57', 'M58', 'M59', 'M63', 'M86', 'M87', 'M136', 'M140', 'M141', ...range(160, 165, 'M')]) {
      expect(entry(code).modal, code).toBeUndefined();
      expect(entry(code).sets, code).toBeUndefined();
    }
  });

  it('describes the words of G178 and G179, with LD and LK of the deep holes (5h-02)', () => {
    // LG33-019-R22 p. 237-238: L, LD and LK stand behind the other words, without an equals sign.
    // LD left out: L is the depth of one cut. L left out: the tap comes back only at the end.
    for (const code of ['G178', 'G179']) {
      expect(entry(code).params?.map((p) => p.address), code).toEqual(['X', 'Z', 'C', 'R', 'I', 'K', 'F', 'D', 'J', 'Q', 'L', 'LD', 'LK']);
      expect(entry(code).params?.find((p) => p.address === 'D')?.label, code).toMatch(/one-point clutch/);
      for (const address of ['LD', 'LK']) {
        const param = entry(code).params?.find((p) => p.address === address);
        // A length, 0 allowed, and no position along an axis: nothing moves to it.
        expect(param, `${code} ${address}`).toMatchObject({ min: 0, unit: 'length' });
        expect(param?.lengthAlong, `${code} ${address}`).toBeUndefined();
      }
    }
    for (const address of ['LD', 'LK']) expect(db.addresses[address].review, address).toBe('pending');
    const c = ctx('okuma-osp');
    const words = (line: string) => tokenizeLine(line, c.cp).tokens.filter((token) => token.kind === 'word').map((token) => token.text);
    expect(words('G178 X50 L10 LD5 LK1')).toEqual(['G178', 'X50', 'L10', 'LD5', 'LK1']);
    const line = 'G178 X50 Z-20 F1200 L10 LD5 LK1';
    expect(hoverAt(line, line.indexOf('LD5'), c.cp, c.db, t)?.markdown).toMatch(/Depth of one cut/i);
    // The machining centre has no such word: `LD5` stays unknown there.
    expect(tokenizeLine('G84 LD5', ctx('okuma-osp-mill').cp).tokens.some((token) => token.address === 'LD')).toBe(false);
  });

  it('reads G298 as the left-hand twin of G184, with a feed per minute', () => {
    const { code: _a, label: _b, description: _c, review: _d, params: right, ...flags } = entry('G184');
    expect(entry('G298')).toMatchObject(flags);
    expect(entry('G298').params?.map((p) => p.address)).toEqual(right?.map((p) => p.address));
    expect(entry('G298').label).toMatch(/left-hand/);
    expect(entry('G298').description).toMatch(/per minute \(G94\)/);
  });

  it('says that G190 cuts on the face and on the side', () => {
    expect(entry('G190').label).toMatch(/on the side or the face/);
  });
});

describe('the words of a lathe with a tool changer (okuma-p300s-additions.md)', () => {
  const WORDS = ['MT', 'MTM', 'MTS', 'MG', 'MGS', 'TC', 'TL', 'TD', 'TDG', 'TG', 'TS', 'TSG', 'OG', 'HP'];

  it('marks every new entry for the review of the owner', () => {
    for (const code of ['M228', 'M321', 'M323', 'M421', 'M423', 'M652', 'G171', 'TLID', 'M6', 'G21', 'G24']) {
      expect(reviewOf(entry(code)), code).toBe('pending');
    }
    for (const word of WORDS) expect(db.addresses[word].review, word).toBe('pending');
  });

  it('says of every word that prepares or moves a tool that it changes none', () => {
    expect(db.addresses.MT.description).toMatch(/changes nothing yet/);
    for (const word of ['MTM', 'MTS', 'MG', 'MGS', 'TC']) expect(db.addresses[word].description, word).toMatch(/It changes no tool\./);
    for (const word of ['TDG', 'TG', 'TSG']) expect(db.addresses[word].description, word).toMatch(/not in the program/);
  });

  it('reads G171 as a macro call whose words are data', () => {
    // The turret stands elsewhere after it, so a position from before it must not be used.
    expect(entry('G171')).toMatchObject({ call: true, wordsAreData: true });
    expect(entry('G171').params?.map((p) => [p.address, p.min, p.max])).toEqual([['ATP', 1, 12], ['AHP', 1, 5]]);
    expect(entry('G171').description).toMatch(/depends on the machine/);
  });

  it('leaves the positions alone after G171 while the Y mode stays on, and reads them after AHP=4 (5h-06, 5h-29)', () => {
    // LG32-163-R10 p. 123-124: after ATP= and after AHP=1 or 2 the Y mode is on and X is a radius until
    // G136; after AHP=4 it is off, whatever was on before.
    expect(entry('G171').params?.map((p) => p.frameCloses ?? null)).toEqual([null, '4']);
    expect(entry('G171')).toMatchObject({ group: 'diametermode', frame: 'open' });
    expect(entry('G171').modal).toBeUndefined();
    expect(entry('G171').sets).toBeUndefined();
    expect(entry('G136')).toMatchObject({ group: 'diametermode', frame: 'close' });
    expect(entry('G171').description).toMatch(/After ATP=, AHP=1 and AHP=2 it stays on: X is a radius until G136/);
    expect(entry('G171').description).toMatch(/After AHP=4 the Y mode is off and X is a diameter again, also when the Y mode was on before/);
    expect(entry('G136').description).toMatch(/the Y mode that G171 leaves on/);
    expect(db.addresses.X.description).toMatch(/in the Y mode .* it is a radius, until G136/);
  });

  it('G151 and G150 stand for the codes they switch, and each of those is in the file (5h-30)', () => {
    // LG32-163-R10 p. 376: G151 is M110, G138, G149 and M625; G150 is M404, G148, G136 and M109.
    expect(entry('G151')).toMatchObject({ actsAs: ['M110', 'G138', 'G149'], frame: 'open', group: 'diametermode', wordsAreData: true });
    expect(entry('G150')).toMatchObject({ actsAs: ['G148', 'G136', 'M109'], frame: 'close', group: 'diametermode', wordsAreData: true });
    for (const code of ['G150', 'G151']) {
      for (const name of entry(code).actsAs ?? []) expect(entry(name).actsAs, name).toBeUndefined();
    }
    // The clamp and the release of the B axis have no entry: they change no position, and the text names them.
    for (const [code, name] of [['G150', 'M404'], ['G151', 'M625']]) {
      expect(lookupCode(db, name), name).toBeNull();
      expect(entry(code).description, code).toContain(name);
    }
  });

  it('knows the HP of G24, up to 6, and leaves G21 at 5', () => {
    expect(entry('G24').params?.map((p) => [p.address, p.min, p.max])).toEqual([['HP', 1, 6]]);
    expect(entry('G21').params?.map((p) => [p.address, p.min, p.max])).toEqual([['HP', 1, 5]]);
  });

  it('gives the tool change codes no state', () => {
    for (const code of ['M228', 'M321', 'M323', 'M421', 'M423']) {
      expect(entry(code).group, code).toBe('tool');
      expect(entry(code).modal, code).toBeUndefined();
    }
  });
});

describe('control help round: the blocks of the built-in templates', () => {
  interface Param { id: string; label: string; min?: number; max?: number; help?: string; choices?: { label: string; value: string }[] }
  const TEMPLATES = okumaJson.templates as unknown as { id: string; body: string; description: string; params: Param[] }[];
  const template = (id: string) => {
    const found = TEMPLATES.find((row) => row.id === id);
    if (!found) throw new Error(`no template ${id}`);
    return found;
  };
  /** The lines of a body without the block number placeholder. */
  const lines = (body: string): string[] => body.split('\n').map((line) => line.replace('{{N}}', ''));

  it('stops the turning spindle before M110 and releases the C axis before the first C move', () => {
    // Alarm list 1727: M110 while the spindle turns; 1726: a C move while the C axis is clamped.
    // A reset does not clear the clamp (OSP-P300 programming manual, M words of the C axis).
    const withC = TEMPLATES.filter((row) => /\bM110\b/.test(row.body));
    expect(withC.map((row) => row.id)).toEqual([
      'live-drill', 'live-peck-drill', 'live-tap', 'live-sync-tap',
      // 5h-06
      'live-side-drill', 'live-side-peck-drill', 'live-side-tap', 'live-side-sync-tap', 'live-ream', 'live-side-ream',
      'live-side-keyway', 'live-face-keyway', 'live-thread',
    ]);
    for (const { id, body, description } of withC) {
      const at = lines(body);
      const on = at.indexOf('M110'); // alone in its block
      const release = at.indexOf('M146');
      expect(at.slice(0, on), id).toContain('M5');
      expect(release, id).toBeGreaterThan(on);
      expect(at.findIndex((line) => /\bC\{\{/.test(line)), id).toBeGreaterThan(release);
      expect(description, id).toMatch(/stopped first \(M5\).*M146 releases the C axis/);
      // The control is back in M146 after G180, so only the driven tool is stopped before M109.
      expect(at.indexOf('M12'), id).toBeGreaterThan(at.indexOf('G180'));
      expect(at.indexOf('M109'), id).toBeGreaterThan(at.indexOf('M12'));
      expect(body, id).not.toMatch(/M147/);
    }
  });

  it('writes G95 before the cycle where F is a feed per revolution and an earlier G94 would change it', () => {
    const cycles = {
      tapping: '{{hand}} ', grooving: 'G73 ', 'face-threading': 'G72 ',
      // 5h-01: the three that wrote none.
      'face-drill': 'G74 ', threading: 'G71 ', 'lap-rough-finish': '{{kind}} ',
      // 5h-06
      'sync-tapping': '{{hand}} ', 'lap-face': 'G85 ', 'thread-passes': '{{kind}} ', 'face-thread-passes': 'G32 ', 'live-thread': 'G185 ',
    };
    for (const [id, cycle] of Object.entries(cycles)) {
      const at = lines(template(id).body);
      expect(at, id).toContain('G95');
      expect(at.indexOf('G95'), id).toBeLessThan(at.findIndex((line) => line.startsWith(cycle)));
    }
    // No other template has a field for a feed per revolution.
    const perRev = TEMPLATES.filter((row) => row.params.some((p) => /mm\/rev/.test(p.label)));
    expect(perRev.map((row) => row.id).filter((id) => !(id in cycles))).toEqual([]);
  });

  it('writes the G95 of LAP between the contour and the roughing call', () => {
    // The mode cannot change inside G81 to G80; the call takes the mode in force
    // (OSP-P300 programming manual, notes on LAP).
    for (const id of ['lap-rough-finish', 'lap-face']) {
      const at = lines(template(id).body);
      const mode = at.indexOf('G95');
      expect(mode, id).toBeGreaterThan(at.indexOf('G80'));
      const calls = at.filter((row) => /^(?:\{\{kind\}\}|G85|G87) /.test(row));
      expect(calls, id).toHaveLength(2);
      expect(at.indexOf(calls[0]), id).toBeGreaterThan(mode);
      // The calls carry no S, T or M word.
      for (const line of calls) expect(line, id).not.toMatch(/ [STM]/);
    }
  });

  it('takes no 0 where the control needs more than 0', () => {
    // Alarm list 2376, 2393 to 2395, 2399 and 2419 to 2421 (LAP, turning and driven-tool cycles).
    const fields: Record<string, string[]> = {
      tapping: ['f'],
      threading: ['d', 'h', 'f'],
      'face-threading': ['d', 'h', 'f'],
      grooving: ['d', 'l', 'f'],
      'face-drill': ['d', 'f'],
      'lap-rough-finish': ['d', 'f'],
      'live-drill': ['f'],
      'live-peck-drill': ['d', 'l', 'f'],
      'live-tap': ['pitch'],
      'live-sync-tap': ['pitch'],
      // 5h-06; alarm 2423: SA= is above 0 and at most 20.
      'sync-tapping': ['s', 'f'],
      'lap-face': ['d', 'f'],
      'live-side-drill': ['f'],
      'live-side-peck-drill': ['d', 'l', 'f'],
      'live-side-tap': ['pitch'],
      'live-side-sync-tap': ['pitch'],
      'live-ream': ['f'],
      'live-side-ream': ['f'],
      'live-side-keyway': ['d', 'u', 'e', 'f'],
      'live-face-keyway': ['d', 'w', 'e', 'f'],
      'live-thread': ['f', 'sa'],
      'thread-passes': ['f'],
      'face-thread-passes': ['f'],
    };
    for (const [id, ids] of Object.entries(fields)) {
      for (const field of ids) expect(template(id).params.find((p) => p.id === field)?.min, `${id} ${field}`).toBeGreaterThan(0);
    }
    for (const code of ['G178', 'G179', 'G298']) {
      expect(entry(code).params?.find((p) => p.address === 'F')?.min, code).toBeGreaterThan(0);
    }
  });

  it('keeps C between -360 and 360, both left out (alarm 2416)', () => {
    for (const { id, params } of TEMPLATES) {
      for (const p of params.filter((row) => row.id === 'c')) {
        expect(p.min, id).toBeGreaterThan(-360);
        expect(p.max, id).toBeLessThan(360);
      }
    }
  });

  it('starts the LAP contour with X and Z in one block', () => {
    for (const id of ['lap-rough-finish', 'lap-face']) {
      const at = lines(template(id).body);
      expect(at[at.findIndex((line) => /\bG8[12]$/.test(line)) + 1], id).toMatch(/^G0 X\{\{\w+\}\} Z\{\{\w+\}\}$/);
    }
  });

  it('says that a thread cycle without M73, M74 or M75 takes pattern 1', () => {
    const empty = template('threading').params.find((p) => p.id === 'pattern')?.choices?.find((c) => c.value === '');
    expect(empty?.label).toMatch(/M73/);
  });
});

describe('5h-03: a cycle word takes 0 only where 0 means something', () => {
  const CYCLES = ENTRIES.filter((e) => e.group === 'cycle' || e.group === 'lap' || e.group === 'motion' && /thread/i.test(e.label));
  const words = (pick: (p: CodeParam) => boolean): string[] =>
    CYCLES.flatMap((e) => (e.params ?? []).filter(pick).map((p) => `${e.code} ${p.address}`));

  it('allows 0 for these words only: allowances, chamfers, dwells, the change of a lead, tapping in one go', () => {
    expect(words((p) => p.min === 0)).toEqual([
      'G31 L', 'G32 L', 'G33 L', 'G34 E', 'G35 E', 'G71 U', 'G71 L', 'G72 W', 'G72 L', 'G73 E', 'G74 E',
      'G85 U', 'G85 W', 'G86 U', 'G86 W', 'G87 U', 'G87 W', 'G88 U', 'G88 W',
      'G178 Q', 'G178 L', 'G178 LD', 'G178 LK', 'G179 Q', 'G179 L', 'G179 LD', 'G179 LK',
      'G181 Q', 'G181 E', 'G182 Q', 'G182 E', 'G183 Q', 'G183 E', 'G184 Q', 'G184 E', 'G189 Q', 'G189 E',
      // 5h-06: the approach and the allowance of a keyway; Q 0 is 1 (LG33-019-R22 p. 215-218, 247).
      'G190 I', 'G190 K', 'G190 U', 'G190 W', 'G190 Q', 'G191 Q', 'G296 Q', 'G296 E', 'G297 Q', 'G297 E', 'G298 Q', 'G298 E',
    ]);
  });

  it('refuses 0 for the feeds, leads and depths the control refuses (OSP-P300 alarm list)', () => {
    // 2239 (lead of a thread pass), 2376 to 2378 (LAP), 2393 to 2395 and 2399 (thread and
    // grooving cycles), 2419 to 2421 (driven-tool cycles).
    expect(words((p) => p.min !== undefined && p.min > 0 && p.min < 1)).toEqual([
      'G31 F', 'G32 F', 'G33 F', 'G34 F', 'G35 F', 'G71 D', 'G71 H', 'G71 F', 'G72 D', 'G72 H', 'G72 F',
      'G73 D', 'G73 L', 'G73 DA', 'G73 F', 'G74 D', 'G74 L', 'G74 DA', 'G74 F', 'G77 F', 'G78 F',
      'G84 DA', 'G84 FA', 'G84 DB', 'G84 FB', 'G85 D', 'G85 F', 'G86 D', 'G86 F', 'G88 D', 'G88 H',
      'G107 F', 'G108 F', 'G178 F', 'G179 F', 'G181 F', 'G182 F', 'G183 D', 'G183 L', 'G183 F', 'G184 F',
      // 5h-06: alarms 2419 (F), 2421 (D) and 2423 (SA=).
      'G185 F', 'G185 SA', 'G186 F', 'G186 SA', 'G187 F', 'G187 SA', 'G188 F', 'G188 SA', 'G189 F',
      'G190 D', 'G190 F', 'G190 E', 'G191 F', 'G296 F', 'G297 F', 'G298 F',
    ]);
  });

  it('lets the smallest number of every unit setting pass', () => {
    // The limit is read against the number as it stands in the program. The finest setting
    // counts in 0.0001 inch; a setting in increments writes whole numbers, so 1 is its smallest.
    for (const e of CYCLES) {
      for (const p of e.params ?? []) {
        if (p.address === 'D' || p.address === 'H') expect(p.min ?? 0, `${e.code} ${p.address}`).toBeLessThanOrEqual(0.0001);
      }
    }
  });

  it('refuses an arc radius of 0 and lets the smallest inch value pass everywhere', () => {
    // LG33-019-R22 p. 46: L is written with a positive value. Page 39: the finest setting
    // counts lengths and feeds in 0.0001 inch, so no limit above 0 may be larger.
    for (const code of ['G2', 'G3', 'G102', 'G103', 'G132', 'G133']) {
      expect(entry(code).params?.find((p) => p.address === 'L')?.min, code).toBe(0.0001);
    }
    for (const e of ENTRIES) {
      for (const p of e.params ?? []) {
        if (p.min !== undefined && p.min > 0 && p.min < 1) expect(p.min, `${e.code} ${p.address}`).toBe(0.0001);
      }
    }
    const fields = (okumaJson.templates as unknown as { id: string; params?: { id: string; min?: number }[] }[]).flatMap((template) => (template.params ?? []).map((field) => ({ template: template.id, field })));
    expect(fields.length).toBeGreaterThan(50);
    for (const { template, field } of fields) {
      if (field.min !== undefined && field.min > 0 && field.min < 1) expect(field.min, `${template} ${field.id}`).toBe(0.0001);
    }
  });

  it('marks the words the control always wants in the block as required, and no word that can stay in force', () => {
    // Alarms 2393 (D), 2394 (F), 2395 (H) and 2403 (X and Z), LG37-005-R4 p. 285-288.
    const required = (code: string) => (entry(code).params ?? []).filter((p) => p.required).map((p) => p.address);
    expect(required('G71')).toEqual(['X', 'Z', 'D', 'H', 'F']);
    expect(required('G72')).toEqual(['X', 'Z', 'D', 'H', 'F']);
    // F is the feed of a groove, and a feed stays in force: a block without it may be right.
    expect(required('G73')).toEqual(['X', 'Z', 'D']);
    expect(required('G74')).toEqual(['X', 'Z', 'D']);
    // LAP: D and H have to stand in the block of the call (LG33-019-R22 p. 304, 306, 307, 309, 311;
    // alarms 2376 and 2378). An F left out is the feed in force (p. 307, 309).
    expect(required('G85')).toEqual(['D']);
    expect(required('G86')).toEqual(['D']);
    expect(required('G87')).toEqual([]);
    expect(required('G88')).toEqual(['D', 'H']);
    // The LAP codes have no form in Edit Cycle: the hover is where a user reads it.
    const c = ctx('okuma-osp');
    expect(hoverAt('G88 NLAP1 D0.8 H2.6 B60', 1, c.cp, c.db, t)?.markdown).toMatch(/Required: D, H/);
    // Alarms 2421 (D of G183) and 2419 (F) name a missing word, but no page says whether a second
    // block may take the D or the F of the one before, so nothing is asked for.
    for (const code of ['G181', 'G182', 'G183', 'G189']) expect(required(code), code).toEqual([]);
  });

  it('says what 0 or a missing word does where that is not plain', () => {
    const label = (code: string, address: string) => entry(code).params?.find((p) => p.address === address)?.label ?? '';
    for (const code of ['G31', 'G32', 'G33', 'G71', 'G72']) expect(label(code, 'L'), code).toMatch(/left out: one lead/);
    expect(label('G71', 'U')).toMatch(/0 or left out: no finishing pass/);
    expect(label('G72', 'W')).toMatch(/0 or left out: no finishing pass/);
    for (const code of ['G34', 'G35']) expect(label(code, 'E'), code).toMatch(/0: the lead stays the same/);
    for (const code of ['G73', 'G74']) {
      expect(label(code, 'L'), code).toMatch(/left out: it does not/);
      expect(label(code, 'DA'), code).toMatch(/left out: a machine setting/);
    }
    for (const code of ['G85', 'G86', 'G87', 'G88']) {
      for (const address of ['U', 'W']) expect(label(code, address), code).toMatch(/0 or left out: none/);
    }
    for (const code of ['G178', 'G179']) {
      expect(label(code, 'L'), code).toMatch(/0 or left out: only at the end/);
      expect(label(code, 'LD'), code).toMatch(/0 or left out: L is the cut; without L too, in one go/);
    }
  });
});

describe('5h-07: the blank for the graphic (DEF WORK to END)', () => {
  const c = ctx('okuma-osp');
  const tokens = (line: string) => tokenizeLine(line, c.cp).tokens.filter((token) => token.kind !== 'whitespace');
  const help = (line: string, at: string) => hoverAt(line, line.indexOf(at), c.cp, c.db, t)?.markdown ?? '';

  it('explains the words of the description, the short forms too', () => {
    expect(help('DEF WORK', 'WORK')).toMatch(/END closes the description and DRAW shows it/);
    expect(help('DEF WORKF [M]', 'DEF')).toMatch(/view from the front/);
    expect(help('PAINTS LC,[0,0],[84,62],4', 'PAINTS')).toMatch(/Rectangle of the blank/);
    for (const corner of ['LL', 'LC', 'LU', 'CU', 'RU', 'RC', 'RL']) {
      expect(help(`PS ${corner},[0,0],[84,62],4`, 'PS'), corner).toMatch(/Rectangle of the blank/);
    }
    expect(help('PT LF,LC,[0,0],[90,64],[35,0]', 'PT')).toMatch(/Tapered or rounded piece/);
    expect(help('PP LC,[0,0],[84,62],1', 'PP')).toMatch(/angle code/);
    expect(help('END', 'END')).toMatch(/closes the description of the blank/);
    expect(help('DRAW', 'DRAW')).toMatch(/It moves nothing/);
    // LG32-163-R10 p. 433: an alarm in the TD mode, no function in the TL mode.
    expect(help('DEF WORK', 'WORK')).toMatch(/works with TD the control refuses it; on one that works with TL it does nothing/);
    expect(help('DRAW', 'DRAW')).toMatch(/works with TL it does nothing/);
  });

  it('moves nothing, and no word of a drawing line has a value a command could change', () => {
    // The numbers stand in brackets. `wordsAreData` would protect nothing and make the commands
    // forget where the tool stands (tests/okuma_lathe.rs of the crate, `a_blank_changes_no_answer`).
    for (const code of ['PAINT', 'PAINTI', 'PAINTS', 'PAINTP', 'PAINTT']) expect(entry(code).wordsAreData, code).toBeUndefined();
    for (const code of ['DEF WORK', 'DEF WORKF', 'PAINT', 'PAINTI', 'PAINTS', 'PAINTP', 'PAINTT', 'DRAW', 'END']) {
      expect(entry(code).review, code).toBe('pending');
      expect(entry(code).sets, code).toBeUndefined();
      expect(entry(code).params, code).toBeUndefined();
    }
    // No address on the line has a value, so no command takes `LC` or `LL` for a radius.
    for (const line of ['DEF WORK [M]', 'PS LC,[-15,0],[210,140],4', 'PAINTS LL,[0,0],[84,62],0', 'PT SD,LC,[84,0],[52,40],[6,6]']) {
      expect(tokens(line).filter((token) => token.address !== undefined && token.kind === 'word' && token.valueText !== undefined), line).toEqual([]);
    }
  });

  it('is not renumbered: only the block numbers in front change', () => {
    const program = ['N1 DEF WORK', 'N2 PS LC,[0,0],[84,62],4', 'N3 PT LF,LC,[0,0],[90,64],[35,0]', 'N4 PF 3,[0,0],[18,0],[0,14]', 'N5 END', 'N6 G0 X60'];
    const { lines } = renumber.run(program, {
      cp: c.cp, codes: c.db, options: { start: 10, step: 10 }, firstLine: 1, document: program, machine: noMachine(c.cp.profile),
    });
    expect(lines).toEqual(program.map((line, i) => line.replace(/^N\d+/, `N${(i + 1) * 10}`)));
  });

  it('leaves a local variable with such a name a variable', () => {
    for (const name of ['PS', 'PP', 'PT', 'PF', 'PI', 'LC', 'LL', 'RC', 'CU', 'SS', 'DEF', 'WORK']) {
      expect(tokens(`${name}=5`)[0], name).toMatchObject({ kind: 'word', address: name, valueText: '5' });
    }
    expect(tokens('X=LC')[0]).toMatchObject({ kind: 'word', address: 'X' });
    expect(tokens('CL=2')[0]).toMatchObject({ kind: 'word', address: 'CL' });
  });
});

describe('5d-11: the words that go with a tool call (OSP-P300S)', () => {
  const c = ctx('okuma-osp');
  const help = (line: string, at: string) => hoverAt(line, line.indexOf(at), c.cp, c.db, t)?.markdown ?? '';

  it('explains each of them, and calls none a variable of the program', () => {
    for (const [line, at, text] of [
      ['TL=030303 BT=1', 'BT', /Cutting position of the turret/],
      ['T0101 TP=1', 'TP', /Cutting position of the turret/],
      ['TL=030303 BA=30', 'BA', /Angle of the B axis/],
      ['OF=12', 'OF', /Another offset number/],
      ['G73 X50 Z-20 K3 D2 F0.1 OS=2', 'OS', /Edge of a grooving tool/],
      ['TDS=2', 'TDS', /Posture for the offset/],
    ] as const) {
      expect(help(line, at), line).toMatch(text);
      expect(help(line, at), line).not.toMatch(/variable/i);
    }
    for (const word of ['BT', 'BA', 'OF', 'OS', 'TDS', 'TP']) expect(db.addresses[word].review, word).toBe('pending');
  });

  it('says that BA turns an axis and that the others change no tool', () => {
    expect(db.addresses.BA.description).toMatch(/The machine moves/);
    // LG32-163-R10 p. 56-58: a block with BA= alone takes the basic cutting position, whatever BT= was
    // before, and only the H1 turret has this form. Page 23 and 25: each machine has limits of its own.
    expect(db.addresses.BA.description).toMatch(/Alone in a block it counts from the basic cutting position, also when the last tool call had BT=1/);
    expect(db.addresses.BA.description).toMatch(/H1 turret only/);
    expect(db.addresses.BA.description).toMatch(/How far the axis turns depends on the machine/);
    expect(db.addresses.BA.description).not.toMatch(/359/);
    expect(db.addresses.OF.description).toMatch(/The turret does not turn/);
    expect(db.addresses.TDS.description).toMatch(/It changes no tool and turns nothing/);
  });
});

describe('5h-06: the codes and words added from the manuals', () => {
  const labels = (code: string) => Object.fromEntries((entry(code).params ?? []).map((p) => [p.address, p.label]));

  it('reads every code that moves or turns the coordinate system as a frame of its own group', () => {
    // LG32-164-R30 p. 311-316 (G11, COPY), p. 418-424 (G303); LG32-163-R10 p. 208-213 (G127), p. 376-381
    // (G149, G158 to G160); LG32-164-R8 p. 491-494 (G255). Before, the
    // positions behind them went through the commands with one row for the unknown code.
    const PAIRS: [string, string][] = [['G11', 'G10'], ['COPY', 'COPYE'], ['G127', 'G126'], ['G149', 'G148'], ['G158', 'G160'], ['G159', 'G160'], ['G255', 'G254']];
    for (const [open, close] of PAIRS) {
      // G148 and G160 end their mode in a block without a word only: no page shows one beside them.
      const ends = entry(close).frameWithoutValues ?? entry(close).frame;
      expect([entry(open).frame, ends], open).toEqual(['open', 'close']);
      expect(entry(open).group, open).toBe(entry(close).group);
      // Non-modal as entries: what stays on is the frame.
      expect([entry(open).modal, entry(close).modal], open).toEqual([undefined, undefined]);
    }
    // No word in these blocks is a feed or the target of a move, also where the manual names the code only.
    for (const e of ENTRIES.filter((row) => row.frame && !['G136', 'G137', 'G138', 'G180', 'G297'].includes(row.code))) {
      expect(entry(e.code).wordsAreData, e.code).toBe(true);
    }
  });

  it('ends the modes of the B axis with their own codes, and names a position beside such an end', () => {
    // LG32-163-R10 p. 376-381, LG32-164-R8 p. 491-494: G254 names all axes, on the workpiece that turns.
    for (const code of ['G149', 'G158', 'G159', 'G255']) {
      expect(entry(code), code).toMatchObject({ frame: 'open', frameUnread: true });
      expect(entry(code).description, code).toMatch(/leaves (?:the positions|them) alone up to G(?:148|160|254)\./);
    }
    for (const code of ['G148', 'G160']) {
      expect(entry(code), code).toMatchObject({ frame: 'open', frameUnread: true, frameWithoutValues: 'close', wordsAreData: true });
    }
    // The positions behind G254 count in another system than those before it, so its block is refused by itself.
    // So is a position beside G10 and G126. They always end their system: a frame left open there would make
    // Check Program report the next G127, G11 or COPY as refused.
    for (const code of ['G10', 'G126', 'G254']) expect(entry(code), code).toMatchObject({ frame: 'close', shift: true, wordsAreData: true });
    // Two modes with two ends: G160 does not end the B-axis mode.
    expect(entry('G149').group).not.toBe(entry('G158').group);
  });

  it('gives the mirrored X the manual only names no end, because nothing describes the words of G104', () => {
    // LG33-019-R22 p. 521.
    expect(entry('G105')).toMatchObject({ frame: 'open', frameUnread: true, wordsAreData: true });
    expect(entry('G105').description).toMatch(/to the end of the program/);
    expect(lookupCode(db, 'G104')).toBeNull();
  });

  it('says what a left-out word of COPY means, and refuses COPY where the control does', () => {
    // LG32-164-R30 p. 313-314: a left-out A keeps the angle of the G11 before it; 0 for a left-out word counts for COPYE.
    expect(labels('COPY').A).toMatch(/left out: the angle of a G11 before it/);
    for (const address of ['X', 'Y', 'Z', 'C']) expect(labels('COPY')[address], address).not.toMatch(/left out/);
    for (const address of ['X', 'Y', 'Z', 'C', 'A']) expect(labels('COPYE')[address], address).toMatch(/left out: 0/);
    expect(entry('COPY').conflicts).toEqual(['cycle', 'radiusComp', 'frame:copy', 'frame:tilt']);
    expect(entry('G11').conflicts).toEqual(entry('COPY').conflicts);
  });

  it('gives Q of every driven-tool cycle the same meaning and limits', () => {
    // LG33-019-R22 p. 248 (0 or none is 1), alarm 2418 (up to 9999).
    for (const code of ['G178', 'G179', ...range(181, 184), 'G189', 'G190', 'G191', 'G296', 'G297', 'G298']) {
      const q = entry(code).params?.find((p) => p.address === 'Q');
      expect(q, code).toMatchObject({ min: 0, max: 9999, unit: 'count' });
      expect(q?.label, code).toMatch(/\(0 or left out: 1\)$/);
    }
  });

  it('never takes G302 for the end of G303', () => {
    // LG32-164-R30 p. 421-422: G302 takes off the last of up to three steps.
    for (const code of ['G302', 'G303']) {
      expect(entry(code), code).toMatchObject({ group: 'rotation', frame: 'open', frameUnread: true });
      expect(entry(code).description, code).toMatch(/to the end of the program it leaves the positions alone/);
    }
    expect(codesWith((e) => e.group === 'rotation' && e.frame === 'close')).toEqual([]);
  });

  it('leaves the positions of G297 alone up to G180, and G180 stands alone', () => {
    // LG33-019-R22 p. 243-245: the tool goes through the bore, so the cut starts where no word says.
    expect(entry('G297')).toMatchObject({ frame: 'open', frameUnread: true });
    expect(entry('G296').frame).toBeUndefined();
    expect(entry('G180')).toMatchObject({ frame: 'close', alone: true });
  });

  it('leaves out the machine macros the manual only names, so that a command still names them', () => {
    // LG33-019-R22 p. 523. A macro can leave a mode on, as G171 does, and no mark says that it might.
    for (const code of [...range(172, 176), ...range(205, 214)]) expect(lookupCode(db, code), code).toBeNull();
  });

  it('describes G107 and G108 as rigid tapping from one block', () => {
    for (const code of ['G107', 'G108']) {
      expect(entry(code).params?.map((p) => p.address), code).toEqual(['X', 'Z', 'K', 'F', 'D']);
      expect(entry(code).params?.filter((p) => p.required).map((p) => p.address), code).toEqual(['Z', 'F']);
    }
    expect(entry('G107').label).toMatch(/right-hand/);
    expect(entry('G108').label).toMatch(/left-hand/);
  });

  it('gives the driven-tool threads their words, with SA= up to 20', () => {
    // LG33-019-R22 p. 216-218, 224-228; alarm 2423.
    for (const code of range(185, 188)) {
      expect(entry(code).params?.map((p) => p.address), code).toEqual(['X', 'Z', 'C', 'I', 'K', 'F', 'SA']);
      expect(entry(code).params?.find((p) => p.address === 'SA'), code).toMatchObject({ min: 0.0001, max: 20 });
      expect(entry(code).description, code).toMatch(/G95 has to be on/);
      // No page says whether I, along X, is a radius or a diameter value; K lies along Z.
      expect(labels(code).I, code).toMatch(/does not say whether it counts as a radius or a diameter/);
      expect(labels(code).K, code).not.toMatch(/diameter/);
    }
    // G187 and G188 stay at the end of the thread; G185 and G186 go back.
    for (const code of ['G187', 'G188']) expect(entry(code).description, code).toMatch(/the tool stays at the end/);
    for (const code of ['G185', 'G186']) expect(entry(code).description, code).toMatch(/goes back to the start point after every pass/);
  });

  it('says which end of a keyway X and Z are, and that E is a feed', () => {
    const label = labels('G190');
    expect(label.X).toMatch(/Side: bottom .* Face: its far end/);
    expect(label.Z).toMatch(/Side: far end .* Face: its bottom/);
    expect(label.E).toMatch(/feed/i);
    expect(entry('G191').description).toMatch(/only in the Y mode \(G138\)/);
    // LG32-163-R10 p. 207 and LG61-094-R2 p. 34 list R for G191 and do not explain it.
    expect(labels('G191').R).toMatch(/without saying what it means/);
    // LG32-113-R5 p. 284.
    for (const address of ['D', 'U']) expect(label[address], address).toMatch(/in the Y mode a radius value/);
  });

  it('says that X of a side hole is a radius in the Y mode, and what R can be', () => {
    for (const code of ['G178', 'G179', 'G181', 'G182', 'G183', 'G184', 'G189', 'G296', 'G298']) {
      expect(labels(code).X, code).toMatch(/a radius in the Y mode/);
      expect(labels(code).R, code).toMatch(/a machine setting can make it the position where cutting starts/);
    }
    // LG33-019-R22 p. 249, 283-284.
    for (const address of ['D', 'L']) expect(labels('G183')[address], address).toMatch(/for a hole from the side a diameter value/);
    expect(entry('G182').description).toMatch(/stops the driven tool and goes back at rapid/);
    expect(entry('G189').description).toMatch(/goes back out at the feed/);
  });

  it('says how the shape of a LAP on the face runs', () => {
    // LG32-162-R2 p. 44.
    expect(entry('G82').description).toMatch(/from the outside to the centre: its first point stands at the finished Z/);
    expect(entry('G86').description).toMatch(/largest diameter on an outside contour and its smallest in a bore/);
  });

  it('leaves out the codes no mark can describe, so a command still names them as unknown', () => {
    // With an entry one of the commands would pass a block it reports today (tests/okuma_lathe.rs).
    for (const code of ['G22', 'G28', 'G29', 'G62', 'G69', 'G70', 'G79', 'G304', 'G305', 'G310', 'G322', 'G460', 'G461', 'G475', 'G476', 'G467', 'G468', 'G469']) {
      expect(lookupCode(db, code), code).toBeNull();
    }
  });
});
