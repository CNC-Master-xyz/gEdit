// What the shipped Fanuc databases say about turning (plan §8.2, §8.3, AD-17, AD-19,
// AD-31; gate G10 §8.7 items 3 and 5a). Owner: WP6.2.
//
// The assertions are about **data**, and every one of them decides what the editor tells a
// machinist. `pitchFeed` on the wrong entry scraps a thread; a repeat count read as an arc
// centre puts a wrong number in a hover; a `sets` member nobody spelled right leaves the
// modal interpreter without a feed unit.
//
// Everything is read through `resolveCodeDbFiles`, not off the files: `fanuc-lathe`
// extends `fanuc` and `fanuc-lathe-b` extends `fanuc-lathe` (AD-17), and it is the merge
// result the app uses. The **file** form is what is checked rather than the loaded
// `CodeDb`, because `loadCodeDb` does not carry `sets` and `CodeParam.unit` through yet
// (P6 hand-off gap G1, WP6.1); the data is in the files, the resolved fixtures and the
// Python side today, and reading the files here keeps this test honest about all four.

import { describe, expect, it } from 'vitest';
import { resolveCodeDbFiles, resolveCodeDbs } from '$lib/core/codes/resolve';
import { normalizeCode } from '$lib/core/codes/lookup';
import { addressNames, wordCodes } from '$lib/core/grammar/shared';
import { unionCodeDb, variantDialects } from '$lib/monaco/languages';
import { validateProfile } from '$lib/core/profiles/validate';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import type { CodeDb, CodeEntry, CodeParam, CodeSets } from '$lib/core/codes/types';
import type { Profile } from '$lib/core/profiles/types';

const MILL = 'fanuc';
const A = 'fanuc-lathe';
const B = 'fanuc-lathe-b';

const problems: string[] = [];
const FILES = resolveCodeDbFiles(BUILTIN_CODE_DB_JSON, (dialect, p) => problems.push(`${dialect}: ${p.path}: ${p.message}`));
const LOADED: Record<string, CodeDb> = resolveCodeDbs(BUILTIN_CODE_DB_JSON);

/** The resolved entries of one database, as they are written in JSON. */
function entriesOf(dialect: string): CodeEntry[] {
  const file = FILES[dialect];
  if (!file) throw new Error(`no database ${dialect}`);
  return (file.codes as CodeEntry[]).map((entry) => ({ ...entry, code: normalizeCode(entry.code) }));
}

function entry(dialect: string, code: string): CodeEntry | undefined {
  return entriesOf(dialect).find((e) => e.code === normalizeCode(code));
}

function addressesOf(dialect: string): Record<string, { label: string; description?: string }> {
  return (FILES[dialect]?.addresses ?? {}) as Record<string, { label: string; description?: string }>;
}

const FANUC_DIALECTS = [MILL, A, B];

// ---------------------------------------------------------------------------
// The parameter-unit table of §8.2
// ---------------------------------------------------------------------------
//
// §8.2 is the **one** place these are written down, so the table is repeated here as data
// and checked in both directions: every parameter it names carries exactly that unit, and
// no other parameter carries one at all. A `K` repeat count that keeps the arc-centre
// class of its address is read as a distance, which is the mistake the table exists to
// stop (`G83 … K3` is three holes, not three millimetres).
//
// The mill rows of the table say "`G81`–`G89`"; they are read here as the mill's canned
// cycles, which is the set `G73`, `G74`, `G76` and `G81`–`G89` (syntax-fanuc §6.1 lists
// them together). `G73 R` is one row the table does not have — see the hand-off note.

/** The mill's canned cycles: the `G81`–`G89` rows of §8.2 cover all of them. */
// 2026-09: with the older-format rigid tapping cycles `G84.2` and `G84.3`.
const MILL_CYCLES = ['G73', 'G74', 'G76', 'G81', 'G82', 'G83', 'G84', 'G84.2', 'G84.3', 'G85', 'G86', 'G87', 'G88', 'G89'];

type Unit = NonNullable<CodeParam['unit']>;

/** The unit §8.2 gives `<dialect>` `<code>` `<address>`, or undefined for "by class". */
/** T210: the codes whose `F` carries the feed marker, per resolved database (NURBS G6.2 is inherited). */
const FEED_MARKED: Record<string, string[]> = {
  fanuc: ['G6.2', 'G73', 'G74', 'G76', 'G81', 'G82', 'G83', 'G84', 'G84.2', 'G84.3', 'G85', 'G86', 'G87', 'G88', 'G89'],
  'fanuc-lathe': ['G6.2', 'G71', 'G72', 'G73', 'G74', 'G75', 'G77', 'G79', 'G83', 'G83.5', 'G83.6', 'G85', 'G87', 'G87.5', 'G87.6', 'G89', 'G90', 'G94'],
  'fanuc-lathe-b': ['G6.2', 'G71', 'G72', 'G73', 'G74', 'G75', 'G77', 'G79', 'G83', 'G83.5', 'G83.6', 'G85', 'G87', 'G87.5', 'G87.6', 'G89', 'G90', 'G94'],
};

/** 5h-06: the units of the words the mill set got on 2026-12-28, by code and address. */
const MILL_5H06: Record<string, Unit> = {
  'G2.3 Q': 'feed', 'G3.3 Q': 'feed',
  'G2.3 I': 'angle', 'G3.3 I': 'angle', 'G2.3 J': 'angle', 'G3.3 J': 'angle', 'G2.3 K': 'length', 'G3.3 K': 'length',
  'G10 Q': 'count',
  'G72.1 L': 'count', 'G72.1 R': 'angle', 'G72.2 L': 'count', 'G72.2 I': 'length', 'G72.2 J': 'length', 'G72.2 K': 'length',
  'G74 Q': 'length', 'G74 ,D': 'length', 'G84 ,D': 'length',
  'G75 R': 'feed', 'G77 R': 'feed', 'G79 R': 'feed',
  ...Object.fromEntries(['G75', 'G77', 'G78', 'G79'].flatMap((code) => ['I', 'J', 'K'].map((a) => [`${code} ${a}`, 'length' as Unit]))),
  'G81.4 T': 'count', 'G81.4 R': 'count', 'G81.4 L': 'count', 'G81.4 P': 'angle',
  'G81.5 T': 'count', 'G81.5 P': 'count', 'G81.5 L': 'count',
  'G161 R': 'length',
};
/** The codes the lathe files write themselves; every other code they take over from the mill. */
const OWN_LATHE_CODES = new Set(['fanuc-lathe', 'fanuc-lathe-b'].flatMap((db) => (BUILTIN_CODE_DB_JSON as Record<string, { codes: { code: string }[] }>)[db].codes.map((e) => e.code)));

function tableUnit(dialect: string, code: string, address: string, block?: number): Unit | undefined {
  const mill5h06 = MILL_5H06[`${code} ${address}`];
  if (mill5h06 !== undefined && (dialect === MILL || !OWN_LATHE_CODES.has(code))) return mill5h06;
  // Rows without a dialect in §8.2 hold wherever the code is defined.
  if (code === 'G4') return address === 'P' ? 'count' : address === 'X' || address === 'U' ? 'dwell' : undefined;
  if (code === 'M98') return address === 'P' || address === 'L' ? 'count' : undefined;
  // The machining level of G8 and the torque limit of G31 are plain numbers, not lengths.
  if ((code === 'G8' && address === 'R') || (code === 'G31' && address === 'Q')) return 'count';
  // 5h-18: the level and the repeat count of G5 and G5.1, and the speed beside them.
  if (code === 'G5' || code === 'G5.1') return address === 'R' || address === 'L' ? 'count' : address === 'F' ? 'feed' : undefined;
  // The spindle speed check: times, percentages, rpm.
  if (code === 'G26') return ['P', 'Q', 'R', 'I'].includes(address) ? 'count' : undefined;
  // Wave Y (FZ-8): the optional chamfer and corner rounding between two moves, unsigned lengths.
  if (['G1', 'G2', 'G3'].includes(code) && (address === ',C' || address === ',R')) return 'length';
  // M9 (WP9.5a): the F of a code that cuts a thread is its lead, a feed per revolution
  // whatever the feed mode says, and the database says so (`numberClassOf` rule 1). A tap's
  // F is not a lead (`G84`, `G74`, `G63`): it follows the feed unit in force.
  if (address === 'F' && ['G32', 'G33', 'G34'].includes(code)) return 'feedPerRev';
  // T210: the feed marker on the F of every cycle that cuts at a feed rate in the unit in
  // force (a tap's F included); the lathe tapping cycles G84/G88 name it a lead and carry none.
  if (address === 'F' && (FEED_MARKED[dialect] ?? []).includes(code)) return 'feed';
  if (address === 'F' && dialect !== MILL && code === 'G76') return 'feedPerRev';
  // 5h-06: the start angle Q of a single threading stroke is counted in 0.001° (B-64694EN-1 p.31-36),
  // the peck of a tap in least increments, the back-off ,D of a 0i-F Plus is a length (p.93-104).
  if (address === 'Q' && dialect !== MILL && (code === 'G32' || code === 'G36' || (dialect === B && code === 'G33'))) return 'count';
  if (dialect !== MILL && address === 'Q' && (code === 'G84' || code === 'G88')) return 'increment';
  // The clamp code of the C axis in the hole cycles is an M code, no length.
  if (dialect !== MILL && address === 'M') return 'count';
  if (dialect !== MILL && address === ',D' && ['G83', 'G83.5', 'G83.6', 'G84', 'G87', 'G87.5', 'G87.6', 'G88'].includes(code)) return 'length';
  // v1.2.0 (NCR-4): system A reads G78 as system B's threading pass, lead and all.
  if (address === 'F' && ((dialect === A && (code === 'G92' || code === 'G78')) || (dialect === B && code === 'G78'))) return 'feedPerRev';
  // Manual-check fix D5-9: the start-angle shift Q of the threading pass, in 0.001° without a
  // point whatever the increment system (0i-F Plus lathe, the threading cycle G92).
  if (address === 'Q' && ((dialect === A && (code === 'G92' || code === 'G78')) || (dialect === B && code === 'G78'))) return 'count';
  // M9 (WP9.2), the 5-axis entries, wherever they are defined: a tool direction, a scale factor
  // and a rotation axis direction are plain numbers that no reading touches, and a rotation
  // or tilt is an angle.
  if (['G43.5', 'G51', 'G68', 'G68.2', 'G68.4'].includes(code) && ['I', 'J', 'K'].includes(address)) return 'count';
  if (code === 'G43.5' && address === 'Q') return 'angle';
  // 5b-16: the angle the spindle turns to.
  if (code === 'M19' && address === 'S') return 'angle';
  if (['G68', 'G68.2', 'G68.3', 'G68.4'].includes(code) && address === 'R') return 'angle';
  // B1 (the 30i manuals): the lathe's coordinate rotation, NURBS (order, knots and weights are
  // plain numbers no reading touches) and the tilt angle of the five-axis compensation G41.6/G42.6.
  if (code === 'G68.1') return address === 'R' ? 'angle' : ['I', 'J', 'K'].includes(address) ? 'count' : undefined;
  if (code === 'G6.2') return ['P', 'K', 'R'].includes(address) ? 'count' : undefined;
  if ((code === 'G41.6' || code === 'G42.6') && address === 'Q') return 'angle';
  // B1 fix NC (NC-04): their I, J, K are the tool direction, a plain number like G43.5's.
  if ((code === 'G41.6' || code === 'G42.6') && ['I', 'J', 'K'].includes(address)) return 'count';

  if (dialect === A || dialect === B) {
    // M9 (WP9.2): the other face and side cycles count their dwell and repeats too, like G83 and G87.
    if (['G84', 'G85', 'G88', 'G89'].includes(code)) return address === 'P' || address === 'K' ? 'count' : undefined;
    // The polygon ratio is a plain number.
    if (code === 'G51.2') return address === 'R' ? 'angle' : address === 'P' || address === 'Q' ? 'count' : undefined;
    if (code === 'G74' || code === 'G75') return address === 'P' || address === 'Q' ? 'increment' : undefined;
    // P4h (T118): the P of the second block is the thread height in least increments; the packed P of the first stays a count.
    if (code === 'G76') return address === 'Q' ? 'increment' : address === 'P' ? (block === 2 ? 'increment' : 'count') : undefined;
    // The pecking cycles with a fixed retract (G83.5, G83.6, G87.5, G87.6) are written like G83 and G87.
    if (['G83', 'G83.5', 'G83.6', 'G87', 'G87.5', 'G87.6'].includes(code)) {
      if (address === 'Q') return 'increment';
      if (address === 'P' || address === 'K') return 'count';
      return undefined;
    }
    if (['G70', 'G71', 'G72', 'G73'].includes(code)) {
      if (address === 'P' || address === 'Q') return 'count';
      // Added by WP6.2 and not in the §8.2 table: the `R` of the first `G73` block is the
      // number of passes, and every other cycle `R` is a length (syntax-fanuc §6.4).
      if (code === 'G73' && address === 'R') return 'count';
      return undefined;
    }
    return undefined;
  }

  if (dialect === MILL && MILL_CYCLES.includes(code)) {
    if (address === 'Q' && ['G73', 'G76', 'G83', 'G84', 'G87'].includes(code)) return 'length';
    return address === 'P' || address === 'K' || address === 'L' ? 'count' : undefined;
  }
  return undefined;
}

describe('the shipped Fanuc databases', () => {
  it('resolve without a problem, and hold the Fanuc dialects', () => {
    expect(problems).toEqual([]);
    expect(Object.keys(FILES).sort()).toEqual([
      'brother',
      'fagor-8065',
      'fanuc',
      'fanuc-lathe',
      'fanuc-lathe-b',
      'haas',
      'heidenhain',
      'heidenhain-iso',
      'mazak',
      'mazak-t',
      'okuma',
      'okuma-mill',
      'sinumerik',
      'sinumerik-mill',
    ]);
  });

  it.each(FANUC_DIALECTS)('%s has no duplicate code and no duplicate alias after resolution', (dialect) => {
    const keys = entriesOf(dialect).flatMap((e) => [e.code, ...(e.aliases ?? []).map(normalizeCode)]);
    expect(new Set(keys).size, keys.filter((k, i) => keys.indexOf(k) !== i).join(', ')).toBe(keys.length);
  });

  it.each(FANUC_DIALECTS)('%s gives every entry a label and a group', (dialect) => {
    for (const e of entriesOf(dialect)) {
      expect(typeof e.label, e.code).toBe('string');
      expect(e.label.length, e.code).toBeGreaterThan(0);
      expect(typeof e.group, e.code).toBe('string');
    }
  });

  it.each(FANUC_DIALECTS)('%s ties the feed to a pitch only in a cycle or a motion block', (dialect) => {
    // Anything that scales a feed refuses a `pitchFeed` block (AD-19). A flag on an entry
    // that is neither a cycle nor a motion — a coolant code, a work offset — would refuse
    // a whole program's feeds for no reason, and a missing one scraps a thread.
    for (const e of entriesOf(dialect)) {
      if (e.pitchFeed !== true) continue;
      // 2026-09: or a modal **mode** of its own group, the tapping mode `G63` (in force
      // until `G61`, `G62` or `G64` replaces it; `FeedModeTracker.pitch_mode`).
      if (e.code === 'G63') {
        expect(e.group, `${dialect} ${e.code}`).toBe('pathmode');
        expect(e.modal, `${dialect} ${e.code}`).toBe(true);
        continue;
      }
      expect(e.group, `${dialect} ${e.code}`).toMatch(/^(cycle|motion)$/);
      // A cycle that cuts a thread starts one; a motion that does is one block.
      if (e.group === 'cycle') expect(e.sets?.cycle, `${dialect} ${e.code}`).toBe('start');
    }
    // `pitchFeedAmbiguous` is the other half: the entry says what the code means **here**
    // and warns that another G-code system of the same dialect cuts a thread with it. The
    // mill's `G92` is a non-modal coordinate set, which is why it is ambiguous and not
    // certain, so its group is the mill meaning and not the lathe one (§8.3).
    for (const e of entriesOf(dialect)) {
      if (e.pitchFeedAmbiguous !== true) continue;
      expect(e.pitchFeed, `${dialect} ${e.code}`).toBeUndefined();
      expect(e.group, `${dialect} ${e.code}`).toMatch(/^(cycle|motion|nonmodal)$/);
    }
    // 2026-09 (review finding NC1): of those, the lathe's G74 is a tap on the other kind of
    // machine (the mill's left-hand tapping cycle), so its speed is left like its feed. The
    // mill's G76 and G92 are threads on a lathe, whose speed stays scaled with a warning.
    const elsewhere = entriesOf(dialect).filter((e) => e.tappingElsewhere === true).map((e) => e.code);
    expect(elsewhere, dialect).toEqual(dialect === MILL ? [] : ['G74']);
    for (const code of elsewhere) expect(entry(dialect, code)?.pitchFeedAmbiguous, code).toBe(true);
  });

  // Owner decision of 2026-09-27: scale_speed leaves the speed of a tap as written, and it
  // knows a tap by this flag alone. System B inherits the tapping cycles of system A.
  it.each(FANUC_DIALECTS)('%s marks its tapping codes, and only them, as tapping', (dialect) => {
    const tapping = entriesOf(dialect).filter((e) => e.tapping === true).map((e) => e.code).sort();
    const want =
      dialect === 'fanuc'
        ? ['G63', 'G74', 'G84', 'G84.2', 'G84.3', 'M29']
        : ['G63', 'G84', 'G84.2', 'G88', 'M29'];
    expect(tapping, dialect).toEqual(want);
    // A tap that is not a mode or an M code takes its lead from F.
    for (const code of tapping) {
      if (code === 'M29') continue;
      expect(entry(dialect, code)?.pitchFeed, `${dialect} ${code}`).toBe(true);
    }
  });

  it.each(FANUC_DIALECTS)('%s spells every sets member the way §7.2 does', (dialect) => {
    const allowed: Record<keyof CodeSets, readonly unknown[]> = {
      feedUnit: ['per-minute', 'per-rev', 'per-tooth', 'inverse-time'],
      speedUnit: ['rpm', 'surface'],
      distance: ['absolute', 'incremental'],
      units: ['mm', 'inch'],
      // 5b-15: Sinumerik `G70` and `G71` switch the positions alone.
      unitsFor: [],
      plane: ['XY', 'ZX', 'YZ'],
      cycle: ['start', 'cancel'],
      speedLimit: [true],
      // P9 (§7.2): spelled here because the map lists every member of `CodeSets`.
      speedLimitBound: ['upper', 'lower'],
      diameter: ['on', 'off', 'absolute-only'],
      // P10 (§7.2): tool centre point control (G43.4, G43.5 on, G49 off), and the Klartext
      // tool-axis plane, which no Fanuc entry sets.
      tcp: ['on', 'off'],
      planeFromAxisWord: [],
      // M10 (WP10.2): what the program checks read. No Fanuc code drives a tool spindle of
      // its own, leaves a zero speed behind or switches the language.
      spindle: ['on', 'off'],
      toolSpindle: [],
      motion: ['rapid', 'feed'],
      radiusComp: ['on', 'off'],
      lengthComp: ['on', 'off'],
      exitSpeed: [],
      language: [],
      // Phase 3 (P3a prelude; P3.7 sets it on G2 and G3): an arc, for the motion colours; a
      // single-pass turning or facing cycle (A G90, G94; B G77, G79), a cycle to the colours.
      path: ['arc', 'cycle'],
      // Phase 4 (P4a prelude, plan §6.2): what a mirror swaps, on G2/G3 and G41/G42.
      arcDirection: ['cw', 'ccw'],
      compSide: ['left', 'right'],
      // Phase 4 (P4b prelude, plan §6.3): the return level of a drilling cycle (mill G98/G99).
      cycleReturn: ['initial', 'r-plane'],
      // A program after every move (Okuma MODIN). Fanuc G66 is marked with wordsAreData.
      callAfterMoves: [],
      // Whether S is a speed or a position of the spindle (Okuma machining centre G296, G297).
      spindleWord: [],
      // An axis a code takes to its zero point by itself (Brother M410).
      home: [],
    };
    for (const e of entriesOf(dialect)) {
      for (const [member, value] of Object.entries(e.sets ?? {})) {
        const choices = allowed[member as keyof CodeSets];
        expect(choices, `${dialect} ${e.code}: sets.${member}`).toBeDefined();
        expect(choices, `${dialect} ${e.code}: sets.${member}`).toContain(value);
      }
    }
  });

  it.each(FANUC_DIALECTS)('%s carries exactly the parameter units of §8.2, and no others', (dialect) => {
    for (const e of entriesOf(dialect)) {
      for (const param of e.params ?? []) {
        expect(param.unit, `${dialect} ${e.code} ${param.address}`).toBe(tableUnit(dialect, e.code, param.address, param.block));
      }
    }
  });

  it('covers every parameter the table names that the database really defines', () => {
    // The other direction: the table must not point at a code or an address that is not
    // there any more, which is how a unit quietly stops being applied.
    const covered: string[] = [];
    for (const dialect of FANUC_DIALECTS) {
      for (const e of entriesOf(dialect)) {
        for (const param of e.params ?? []) {
          if (tableUnit(dialect, e.code, param.address) !== undefined) covered.push(`${dialect} ${e.code} ${param.address}`);
        }
      }
    }
    // `G4 X/U/P`, `M98 P/L` and the cycle rows, in all three databases.
    expect(covered.length).toBeGreaterThan(40);
    expect(covered).toContain('fanuc-lathe G83 Q');
    expect(covered).toContain('fanuc-lathe-b G83 Q');
    expect(covered).toContain('fanuc G83 K');
    expect(covered).toContain('fanuc-lathe G4 U');
  });
});

describe('the mill corrections of §8.3', () => {
  it('gives the tool length offset a group of its own', () => {
    // F25: `G43`/`G44`/`G49` sat with `G40`–`G42`, so switching the length offset looked
    // like cancelling radius compensation to anything that reads modal groups.
    for (const code of ['G43', 'G44', 'G49']) expect(entry(MILL, code)?.group, code).toBe('lengthComp');
    for (const code of ['G40', 'G41', 'G42']) expect(entry(MILL, code)?.group, code).toBe('compensation');
    // The source review (2026-09): the control's G-code list confirms G44.
    expect(entry(MILL, 'G44')?.verify).toBeUndefined();
  });

  it('keeps reading the S of a mill G50 or G92 block as a clamp', () => {
    // The control's G-code list settles both mill meanings (source review, 2026-09): G50
    // cancels scaling, G92 sets the coordinate system or clamps the top speed. A lathe
    // program opened with the mill profile by hand has to stay protected all the same:
    // the `S` clamp and the pitch-feed warning are what protect it (§8.3).
    for (const code of ['G50', 'G92']) {
      expect(entry(MILL, code)?.sets, code).toEqual({ speedLimit: true });
      expect(entry(MILL, code)?.verify, code).toBeUndefined();
    }
    expect(entry(MILL, 'G50')?.label).toBe('Scaling cancel');
    expect(entry(MILL, 'G92')?.pitchFeedAmbiguous).toBe(true);
    expect(entry(MILL, 'G76')?.pitchFeedAmbiguous).toBe(true);
    // Ambiguous, not certain: the mill entries must not claim to know it is a pitch.
    expect(entry(MILL, 'G92')?.pitchFeed).toBeUndefined();
    expect(entry(MILL, 'G76')?.pitchFeed).toBeUndefined();
  });

  it('counts the repeats and dwells of the mill cycles instead of measuring them', () => {
    const unitOf = (code: string, address: string): Unit | undefined =>
      entry(MILL, code)?.params?.find((p) => p.address === address)?.unit;
    expect(unitOf('G83', 'K')).toBe('count');
    expect(unitOf('G82', 'P')).toBe('count');
    expect(unitOf('G4', 'P')).toBe('count');
    expect(unitOf('G4', 'X')).toBe('dwell');
    expect(unitOf('M98', 'P')).toBe('count');
    expect(unitOf('M98', 'L')).toBe('count');
    // An R plane is a length by class (`R` is one by name). A peck and a shift (`Q`) are lengths
    // too, but no class names `Q`, so the database says so outright (P3b intA): a point-less
    // `Q` is read the way the machine reads any other length (input increments on an IS-B
    // control), never as a bare number. On the lathe `Q` is micrometres (`increment`).
    for (const code of ['G73', 'G76', 'G83', 'G84', 'G87']) expect(unitOf(code, 'Q'), code).toBe('length');
    expect(unitOf('G83', 'R')).toBeUndefined();
  });
});

describe('the lathe database of G-code system A (§8.2)', () => {
  it('drops the mill codes a turret lathe does not have', () => {
    // P10: the tool centre point codes are length offsets too, and the lathe has no G49 to
    // end them, so their tool centre point control would never read as off (§7.16 #107).
    for (const code of ['G43', 'G43.4', 'G43.5', 'G44', 'G49', 'G81', 'G82', 'G86', 'G91', 'G95']) {
      expect(entry(A, code), code).toBeUndefined();
      expect(entry(MILL, code), code).toBeDefined();
    }
    // The source review (2026-09): the lathe's own G-code list has the extended work
    // offsets and inverse-time feed in all three G-code systems, so they stay.
    for (const code of ['G54.1', 'G93']) expect(entry(A, code), code).toEqual(entry(MILL, code));
  });

  it('reads G98 and G99 as the feed modes, and G94 and G90 as single cycles', () => {
    expect(entry(A, 'G98')?.sets).toEqual({ feedUnit: 'per-minute' });
    expect(entry(A, 'G99')?.sets).toEqual({ feedUnit: 'per-rev' });
    expect(entry(A, 'G98')?.group).toBe('feedmode');
    expect(entry(A, 'G99')?.group).toBe('feedmode');
    for (const code of ['G90', 'G92', 'G94']) expect(entry(A, code)?.group, code).toBe('motion');
    // M10 (WP10.2): single cycles cut, so they are feed moves to the program checks; each
    // block is a whole pass, which the motion colours show as a cycle (`path: 'cycle'`).
    expect(entry(A, 'G90')?.sets).toEqual({ motion: 'feed', path: 'cycle' });
    expect(entry(A, 'G94')?.sets).toEqual({ motion: 'feed', path: 'cycle' });
  });

  it('5h-24: the threads and passes of G code group 01 end a curve such as G2.2, each in its own system', () => {
    // B-64484EN-1 p.25-28: G32, G90, G92, G94 of system A are G33, G77, G78, G79 of system B.
    const closes = (dialect: string, codes: string[]) => codes.filter((code) => entry(dialect, code)?.frame === 'close');
    const SHARED = ['G0', 'G1', 'G2', 'G3', 'G34'];
    expect(closes(A, [...SHARED, 'G32', 'G90', 'G92', 'G94', 'G77', 'G78', 'G79', 'G6.2', 'G31'])).toEqual([...SHARED, 'G32', 'G90', 'G92', 'G94']);
    expect(closes(B, [...SHARED, 'G33', 'G77', 'G78', 'G79', 'G90', 'G92', 'G94', 'G6.2', 'G31'])).toEqual([...SHARED, 'G33', 'G77', 'G78', 'G79']);
  });

  it('knows that G92 is a thread here and not a coordinate set', () => {
    // The one entry that decides whether a thread survives feed scaling on this dialect.
    expect(entry(A, 'G92')?.pitchFeed).toBe(true);
    expect(entry(A, 'G92')?.pitchFeedAmbiguous).toBeUndefined();
    expect(entry(A, 'G32')?.pitchFeed).toBe(true);
    expect(entry(A, 'G50')?.sets).toEqual({ speedLimit: true });
    // G8 M6: and the S of a G92 block is read as a clamp here as well. A threading pass
    // carries no S word, so this costs nothing in system A — and it is what keeps a
    // system-B program opened with a system-A machine from having its `G92 S3000` top
    // speed multiplied by a speed scaling run.
    // v1.2.0 (NCF-C): a whole pass too, which the path tracker returns to its start.
    expect(entry(A, 'G92')?.sets).toEqual({ speedLimit: true, motion: 'feed', path: 'cycle' });
    expect(entry(B, 'G78')?.sets).toEqual({ motion: 'feed', path: 'cycle' });
  });

  it('v1.2.0 (NCF-C): reads the arc radius R as a length in the plane, on the mill and both lathe systems', () => {
    // Owner decision 2026-10-18: a multiply of a plane axis leaves an arc written with R unless
    // R is chosen, as the Klartext CR and the Sinumerik CR= do.
    for (const dialect of FANUC_DIALECTS) {
      for (const code of ['G2', 'G3']) {
        // Wave Y (FZ-8): followed by the corner words ,C and ,R, which are no radius of the arc.
        expect(entry(dialect, code)?.params?.[0], `${dialect} ${code}`).toEqual(expect.objectContaining({ address: 'R', lengthAlong: 'plane' }));
        expect(entry(dialect, code)?.params?.slice(1).map((p) => p.address), `${dialect} ${code}`).toEqual([',C', ',R']);
        expect((entry(dialect, code) as (CodeEntry & { review?: string }) | undefined)?.review, `${dialect} ${code}`).toBe('pending');
      }
    }
  });

  it('protects a system-B thread lead even while the program is read as system A', () => {
    // G8 M6. `G78` is the single-pass threading cycle of G-code system B and its `F` is
    // the lead (syntax-fanuc §6.3). A B program whose post writes no `G92 S` clamp can
    // miss the variant margin and be read as A — and system A has no G77/G78/G79 at all,
    // so the lead used to be scaled as an ordinary feed with nothing said. The three
    // entries below make that refusal independent of which system detection picked.
    // v1.2.0 (NCR-4, owner decision 2026-10-18): system A describes them the way system B
    // does, so `G78` is a thread outright (`pitchFeed`) — which is what the lathe Z mirror's
    // thread check reads — and no longer only an ambiguous feed.
    for (const code of ['G77', 'G78', 'G79']) expect(entry(A, code), code).toBeDefined();
    expect(entry(A, 'G78')?.pitchFeed).toBe(true);
    for (const code of ['G77', 'G78', 'G79']) expect(entry(A, code)?.pitchFeedAmbiguous, code).toBeUndefined();
    expect(entry(A, 'G77')?.pitchFeed).toBeUndefined();
    expect(entry(A, 'G79')?.pitchFeed).toBeUndefined();
    // They describe a system this database is not, so they stay out of hover, and they say so.
    for (const code of ['G77', 'G78', 'G79']) {
      expect(entry(A, code)?.verify, code).toBe(true);
      expect(entry(A, code)?.label, code).toMatch(/\(G-code system B\)$/);
      expect(entry(A, code)?.description, code).toMatch(/^G-code system A does not use this number; in system B/);
    }
    // In system B they are the real thing, and B says so without the hedge.
    expect(entry(B, 'G78')?.pitchFeed).toBe(true);
    expect(entry(B, 'G78')?.pitchFeedAmbiguous).toBeUndefined();
    for (const code of ['G77', 'G78', 'G79']) expect(entry(B, code)?.verify, code).toBeUndefined();
  });

  it('v1.2.0 (NCR-4): reads every single pass of both lathe systems as a whole pass with its taper', () => {
    // The single passes: system A's own G90/G92/G94 and system B's G77/G78/G79, which system A
    // reads the same way. A pass without `path: 'cycle'` is read as a straight move (its start
    // point and its taper start are lost to the extents, the mirror and the shifts), and a taper
    // `R` without `lengthAlong` is scaled or mirrored as if it were a position.
    const passes: Record<string, Record<string, string>> = {
      [A]: { G90: 'X', G92: 'X', G94: 'Z', G77: 'X', G78: 'X', G79: 'Z' },
      [B]: { G77: 'X', G78: 'X', G79: 'Z' },
    };
    for (const [dialect, codes] of Object.entries(passes)) {
      for (const [code, along] of Object.entries(codes)) {
        const e = entry(dialect, code);
        expect(e?.group, `${dialect} ${code}`).toBe('motion');
        expect(e?.modal, `${dialect} ${code}`).toBe(true);
        expect(e?.sets?.path, `${dialect} ${code}`).toBe('cycle');
        expect(e?.sets?.motion, `${dialect} ${code}`).toBe('feed');
        // D5-9: a threading pass also takes the start-angle shift Q.
        const thread = code === 'G92' || code === 'G78';
        expect(e?.params?.map((p) => p.address), `${dialect} ${code}`).toEqual(thread ? ['X', 'Z', 'R', 'F', 'Q'] : ['X', 'Z', 'R', 'F']);
        expect(e?.params?.find((p) => p.address === 'R')?.lengthAlong, `${dialect} ${code}`).toBe(along);
        expect((e as (CodeEntry & { review?: string }) | undefined)?.review, `${dialect} ${code}`).toBe('pending');
      }
      // And nothing else in a lathe database is a whole pass.
      const cycles = entriesOf(dialect).filter((e) => e.sets?.path === 'cycle').map((e) => e.code).sort();
      expect(cycles, dialect).toEqual(Object.keys(codes).sort());
    }
    // The threading passes carry the lead: the feed scalings leave it and the mirror refuses them.
    for (const [dialect, code] of [[A, 'G92'], [A, 'G78'], [B, 'G78']]) {
      expect(entry(dialect, code)?.pitchFeed, `${dialect} ${code}`).toBe(true);
      expect(entry(dialect, code)?.params?.find((p) => p.address === 'F')?.unit, `${dialect} ${code}`).toBe('feedPerRev');
    }
    // System A's G77-G79 are system B's, apart from the words that say which system they belong to, and
    // from the mark that ends a curve (5h-24): the G code list of system A does not have them.
    for (const code of ['G77', 'G78', 'G79']) {
      const strip = (e: CodeEntry | undefined) => {
        const { label: _label, description: _description, verify: _verify, frame: _frame, ...rest } = (e ?? {}) as CodeEntry;
        return rest;
      };
      expect(strip(entry(A, code)), code).toEqual(strip(entry(B, code)));
    }
  });

  it('does not call the face pecking cycle a tapping cycle', () => {
    // On a mill `G74` cuts a left-hand thread and its `F` is the pitch; on a lathe in
    // system A it pecks or grooves a face and its `F` is an ordinary feed (§8.2). Keeping
    // the mill's `pitchFeed` here would silently refuse to scale a real feed.
    expect(entry(MILL, 'G74')?.pitchFeed).toBe(true);
    expect(entry(A, 'G74')?.pitchFeed).toBeUndefined();
    expect(entry(A, 'G75')?.pitchFeed).toBeUndefined();
    // G8 M6: the other direction of the same problem. A mill-turn program opened with
    // this profile writes `G74 … F1.25` for a left-hand tap, and here that number is an
    // ordinary pecking feed — so gEdit refuses it and says why, exactly as the mill
    // database refuses the lathe's `G76` and `G92`. Refusing a real pecking feed costs
    // one edit by hand; scaling a tapping pitch cuts a different thread.
    expect(entry(A, 'G74')?.pitchFeedAmbiguous).toBe(true);
    expect(entry(A, 'G75')?.pitchFeedAmbiguous).toBeUndefined();
    // G8 M6, then P4h (T118, plan §6.10 rule 11): `G76`'s `P` is six packed digits in the first
    // block of the cycle and the thread height in least increments in the second. Each block has
    // its own `P` with its own label (`CodeParam.block`). The first stays a `count`, so the packed
    // digits can never be converted; the second is an `increment` like `Q`, read with the block
    // aware unit (`P1500` is 1.5 mm on a metric IS-B machine).
    const p76 = entry(A, 'G76')?.params?.filter((param) => param.address === 'P') ?? [];
    expect(p76.map((p) => [p.block, p.unit])).toEqual([
      [1, 'count'],
      [2, 'increment'],
    ]);
    expect(p76[0].label).toContain('Counted, never converted');
    expect(p76[1].label).toBe('Thread height, a radius value in least increments without a point (µm on a metric IS-B machine)');
    expect(entry(A, 'G76')?.description).toMatch(/never converts it; the thread height P of the second block is read in least increments, like Q\.$/);
    // Tapping and threading are the only lathe entries that carry it. The source review
    // (2026-09) added the variable-lead thread G34 and the older-format rigid tap G84.2,
    // both in the lathe's own G-code list, and the 2026-09 scaling pass the tapping mode
    // G63, which the lathe's list has in all three G-code systems.
    expect(
      entriesOf(A)
        .filter((e) => e.pitchFeed === true)
        .map((e) => e.code)
        .sort(),
    ).toEqual(['G32', 'G33', 'G34', 'G63', 'G76', 'G78', 'G84', 'G84.2', 'G88', 'G92']);
    // The left-hand older-format tap is a mill code only.
    expect(entry(A, 'G84.3')).toBeUndefined();
  });

  it('starts a cycle on every code that starts one, and only there', () => {
    const starts = entriesOf(A)
      .filter((e) => e.sets?.cycle === 'start')
      .map((e) => e.code)
      .sort();
    expect(starts).toEqual(['G70', 'G71', 'G72', 'G73', 'G74', 'G75', 'G76', 'G83', 'G83.5', 'G83.6', 'G84', 'G84.2', 'G85', 'G87', 'G87.5', 'G87.6', 'G88', 'G89']);
    expect(entriesOf(A).filter((e) => e.sets?.cycle === 'cancel').map((e) => e.code)).toEqual(['G80']);
    // AD-19 rule 2: the multi-pass cycles are one-shot, so their `start` applies to their
    // own block only; the drilling cycles stay active until `G80`.
    for (const code of ['G70', 'G71', 'G72', 'G73', 'G74', 'G75', 'G76']) {
      expect(entry(A, code)?.modal, code).toBeUndefined();
    }
    for (const code of ['G80', 'G83', 'G83.5', 'G83.6', 'G84', 'G84.2', 'G85', 'G87', 'G87.5', 'G87.6', 'G88', 'G89']) {
      expect(entry(A, code)?.modal, code).toBe(true);
    }
    // The source review (2026-09): the lathe list confirms both boring cycles.
    for (const code of ['G85', 'G89']) expect(entry(A, code)?.verify, code).toBeUndefined();
  });

  it('declares no distance code at all, which is what makes its positions absolute', () => {
    // AD-19 rule 8: system A has no `G91`, so "absolute" is the only reading the database
    // allows and the interpreter states it instead of assuming it. One `sets.distance`
    // anywhere in this database would turn that certainty back into a guess.
    expect(entriesOf(A).filter((e) => e.sets?.distance !== undefined)).toEqual([]);
    expect(entriesOf(MILL).filter((e) => e.sets?.distance !== undefined).map((e) => e.code)).toEqual(['G90', 'G91']);
  });

  it('describes the addresses that mean something else on a lathe', () => {
    const mill = addressesOf(MILL);
    const lathe = addressesOf(A);
    for (const letter of ['X', 'U', 'W', 'C', 'P', 'Q', 'R', 'F', 'T', 'H', 'D']) {
      expect(lathe[letter]?.label, letter).toBeDefined();
      expect(lathe[letter], letter).not.toEqual(mill[letter]);
    }
    // `E` is a lathe-only address; the mill database never had one.
    expect(mill.E).toBeUndefined();
    expect(lathe.E?.label).toBeDefined();
    // A letter the lathe says nothing about keeps the mill's text (AD-17).
    expect(lathe.N).toEqual(mill.N);
  });
});

describe('the system-B variant database (§8.2)', () => {
  it('renumbers the codes that B numbers differently, and nothing else', () => {
    expect(entry(B, 'G94')?.sets).toEqual({ feedUnit: 'per-minute' });
    expect(entry(B, 'G95')?.sets).toEqual({ feedUnit: 'per-rev' });
    expect(entry(B, 'G94')?.group).toBe('feedmode');
    expect(entry(B, 'G98')?.group).toBe('cyclereturn');
    expect(entry(B, 'G99')?.group).toBe('cyclereturn');
    expect(entry(B, 'G98')?.sets).toBeUndefined();
    expect(entry(B, 'G90')?.sets).toEqual({ distance: 'absolute' });
    expect(entry(B, 'G91')?.sets).toEqual({ distance: 'incremental' });
    // The single cycles move from G90/G92/G94 to G77/G78/G79 …
    for (const code of ['G77', 'G78', 'G79']) expect(entry(B, code)?.group, code).toBe('motion');
    expect(entry(B, 'G78')?.pitchFeed).toBe(true);
    expect(entry(B, 'G77')?.pitchFeed).toBeUndefined();
    expect(entry(B, 'G33')?.pitchFeed).toBe(true);
    // … and the clamp moves from G50 to G92.
    expect(entry(B, 'G92')?.sets).toEqual({ speedLimit: true });
    expect(entry(B, 'G92')?.pitchFeed).toBeUndefined();
    // G8 M6, the two mirror cases of a system-A program opened with a system-B machine.
    //
    // `G92 X… Z… F1.5` is the single-pass threading cycle in system A and its F is the
    // lead. Here the same number is the coordinate set, so nothing marked the F and a
    // feed scaling run multiplied a thread lead without a word.
    expect(entry(B, 'G92')?.pitchFeedAmbiguous).toBe(true);
    // `G50 S2500` is the top-speed clamp in system A. Dropping the entry took the
    // `speedLimit` flag with it, and a speed scaling run **raised** the clamp of a
    // constant-surface-speed program — the change that lets the spindle run away as the
    // diameter falls. In B the number cancels scaling (the control's G-code list, source
    // review 2026-09), so the entry says so and keeps the conservative reading.
    expect(entry(B, 'G50')?.sets).toEqual({ speedLimit: true });
    expect(entry(B, 'G50')?.verify).toBeUndefined();
    expect(entry(B, 'G50')?.label).toMatch(/^Scaling cancel/);
    // The multi-pass cycles are the same as in A (syntax-fanuc §4.1).
    for (const code of ['G70', 'G71', 'G72', 'G73', 'G74', 'G75', 'G76']) {
      expect(entry(B, code), code).toEqual(entry(A, code));
    }
    // Manual-check fix D5-8: the drilling cycles are the same but for their R point, which is
    // incremental in A (the shift leaves it, `position: 'none'`) and follows G90/G91 in
    // B, where gEdit cannot tell which, so a shift refuses the cycle (`'other'`).
    for (const code of ['G83', 'G83.5', 'G83.6', 'G84', 'G85', 'G87', 'G87.5', 'G87.6', 'G88', 'G89']) {
      const withoutR = (e: CodeEntry | undefined) => ({ ...e, params: e?.params?.filter((p) => p.address !== 'R') });
      expect(withoutR(entry(B, code)), code).toEqual(withoutR(entry(A, code)));
      expect(entry(A, code)?.params?.find((p) => p.address === 'R')?.position, code).toBe('none');
      expect(entry(B, code)?.params?.find((p) => p.address === 'R')?.position, code).toBe('other');
      // NC-9 (owner 2026-10-26): R is not always incremental in system A. In the Series 15
      // drilling format with parameter 5102#6 = 1 it is absolute (0i-F Plus lathe B-64694EN-1
      // p.97), so the label names the standard format and that machine setting.
      const label = entry(A, code)?.params?.find((p) => p.address === 'R')?.label ?? '';
      expect(label, code).not.toMatch(/always/);
      expect(label, code).toMatch(/incremental in G-code system A in the standard drilling format/);
      expect(label, code).toMatch(/Series 15 format .*absolute position, parameter 5102 bit 6/);
      // Control help review (R16): in system B only G91 is certain. The lathe manual contradicts
      // itself about R under G90 (p.97, cautions 2 and 3), so the label does not call it absolute.
      const labelB = entry(B, code)?.params?.find((p) => p.address === 'R')?.label ?? '';
      expect(labelB, code).toMatch(/a distance from the start level under G91\. Under G90 it depends on the control and on parameter 5102 bit 6/);
    }
  });

  it('changes no address and no word code, so one grammar serves both systems', () => {
    // The Monarch rules are generated from the addresses and the word-shaped codes of the
    // **union** of a profile's databases (`variantDialects`), because a document is
    // painted before anybody has picked a machine. If a variant added an address or a
    // keyword, one system's file would be painted with the other one's alphabet.
    const profile = BUILTIN_PROFILE_JSON.map((raw) => {
      const checked = validateProfile(raw);
      if (!checked.ok) throw new Error(checked.errors.join('; '));
      return checked.profile;
    }).find((p: Profile) => p.id === 'fanuc-lathe');
    expect(profile).toBeDefined();
    expect(variantDialects(profile as Profile)).toEqual([A, B]);

    expect(addressesOf(B)).toEqual(addressesOf(A));
    const union = unionCodeDb([LOADED[A], LOADED[B]]);
    const letters = ['G', 'M', 'N', 'O', 'T'];
    for (const db of [LOADED[A], LOADED[B]]) {
      expect(addressNames(db)).toEqual(addressNames(union));
      expect(wordCodes(db, letters).sort()).toEqual(wordCodes(union, letters).sort());
    }
    // Only numeric G-codes differ between the two.
    const codesOf = (dialect: string): string[] => entriesOf(dialect).map((e) => e.code).sort();
    const changed = [...new Set([...codesOf(A), ...codesOf(B)])].filter(
      (code) => JSON.stringify(entry(A, code)) !== JSON.stringify(entry(B, code)),
    );
    expect(changed.every((code) => /^G\d+(\.\d+)?$/.test(code)), changed.join(', ')).toBe(true);
    // B1: the work coordinate system preset is G50.3 in system A and G92.1 in system B.
    // D5-8: the R point of the drilling cycles G83–G89 follows G90/G91 in system B.
    expect(changed.sort()).toEqual([
      'G33', 'G50', 'G50.3', 'G77', 'G78', 'G79', 'G83', 'G83.5', 'G83.6', 'G84', 'G85', 'G87', 'G87.5', 'G87.6', 'G88', 'G89',
      'G90', 'G91', 'G92', 'G92.1', 'G94', 'G95', 'G98', 'G99',
    ]);
  });
});

describe('the profile and its databases agree', () => {
  const profiles = BUILTIN_PROFILE_JSON.map((raw) => {
    const checked = validateProfile(raw);
    if (!checked.ok) throw new Error(checked.errors.join('; '));
    return checked.profile;
  });

  it.each(profiles.map((p) => [p.id, p] as const))('%s names groups and codes its databases have', (_id, profile) => {
    for (const dialect of variantDialects(profile)) {
      const groups = new Set(entriesOf(dialect).map((e) => e.group));
      for (const group of profile.machineParams?.modalGroups ?? []) {
        expect(groups, `${profile.id}/${dialect}: modalGroups ${group}`).toContain(group);
      }
      const codes = new Set(entriesOf(dialect).map((e) => e.code));
      // The power-on state of a variant is the profile's with the choice's overlay on top.
      const overlay = profile.machineParams?.variants
        ?.flatMap((v) => v.choices)
        .find((c) => c.codes === dialect)?.overlay?.modal?.initial;
      const initial = { ...(profile.modal?.initial ?? {}), ...(overlay ?? {}) };
      for (const [group, code] of Object.entries(initial)) {
        const found = entriesOf(dialect).find((e) => e.code === normalizeCode(code));
        expect(codes, `${profile.id}/${dialect}: modal.initial.${group} = ${code}`).toContain(normalizeCode(code));
        expect(found?.group, `${profile.id}/${dialect}: modal.initial.${group} = ${code}`).toBe(group);
      }
    }
  });
});

describe('control help review: the codes the mill and the lathes share', () => {
  it('has the spindle speed check and the quick reference returns once, in the mill file (R14)', () => {
    const own = (dialect: string): string[] => (BUILTIN_CODE_DB_JSON[dialect] as { codes: { code: string }[] }).codes.map((e) => e.code);
    for (const code of ['G25', 'G26', 'G28.2', 'G30.2']) {
      expect(own(MILL), code).toContain(code);
      for (const dialect of [A, B]) {
        expect(own(dialect), `${dialect} ${code}`).not.toContain(code);
        expect(entry(dialect, code), `${dialect} ${code}`).toEqual(entry(MILL, code));
      }
    }
  });

  it('refuses machine coordinates at feed (G53.2) under tool centre point control, as G53 (R4)', () => {
    for (const dialect of FANUC_DIALECTS) expect(entry(dialect, 'G53.2')?.conflicts, dialect).toEqual(['tcp']);
  });

  it('wants G11, G8 and G54.4 in a block of their own (R12, R13, 5h-04)', () => {
    // B-64694EN p.598 (G8) and p.1626 (G54.4, alarm PS0437), B-64484EN p.380. Check Program leaves
    // the words a code names itself out, so the P and the R of `G8 P1 R5` are no strangers.
    for (const dialect of FANUC_DIALECTS) {
      for (const code of ['G11', 'G8', 'G54.4']) {
        expect(entry(dialect, code)?.alone, `${dialect} ${code}`).toBe(true);
        expect(entry(dialect, code)?.description, code).toMatch(/in a block of its own/);
      }
      expect(entry(dialect, 'G8')?.params?.map((p) => p.address), dialect).toEqual(['P', 'R']);
      expect(entry(dialect, 'G54.4')?.params?.map((p) => p.address), dialect).toEqual(['P']);
    }
  });

  it('wants G5 and G5.1 in a block of their own and knows every word their forms have (5h-18)', () => {
    // B-64694EN p.597-598: an independent block, R 1 to 10. F: B-63534EN-02 p.536-537. P10001 to P10999 with
    // L: B-64484EN p.652. G5 without P: B-64484EN p.653. P1 with Q0: B-63324GE-03 p.710.
    // A, B and C of the nano smoothing: B-64604EN-2 p.33; a lathe counts A and B as no axes of its own.
    for (const dialect of FANUC_DIALECTS) {
      expect([entry(dialect, 'G5')?.alone, entry(dialect, 'G5.1')?.alone], dialect).toEqual([true, true]);
      expect(entry(dialect, 'G5')?.params?.map((p) => p.address), dialect).toEqual(['P', 'R', 'F', 'L']);
      expect(entry(dialect, 'G5.1')?.params?.map((p) => p.address), dialect).toEqual(['Q', 'R', 'F', 'P', 'A', 'B', 'C']);
      for (const code of ['G5', 'G5.1']) expect(entry(dialect, code)?.params?.find((p) => p.address === 'R'), `${dialect} ${code}`).toMatchObject({ min: 1, max: 10 });
      // The bare G5 is a form of its own.
      expect(entry(dialect, 'G5')?.params?.some((p) => p.required), dialect).toBe(false);
    }
  });
});

describe('B1 fix NC: the lathe frames, turret mirror and two-block words', () => {
  it('keeps the turret mirror G68/G69 in a group of its own, apart from G68.1/G68.2/G69.1 (NC-02)', () => {
    for (const dialect of [A, B]) {
      const mirror = entry(dialect, 'G68');
      expect(mirror?.group, dialect).toBe('turretMirror');
      expect(entry(dialect, 'G69')?.group, dialect).toBe('turretMirror');
      expect(mirror?.frame).toBe('open');
      expect(entry(dialect, 'G69')?.frame).toBe('close');
      for (const code of ['G68.1', 'G68.2', 'G68.3', 'G68.4', 'G69.1']) expect(entry(dialect, code)?.group, `${dialect} ${code}`).toBe('frame');
      expect(mirror?.group).not.toBe(entry(dialect, 'G68.1')?.group);
    }
    // The mill keeps G68/G69 as the rotation of the frame group.
    expect(entry(MILL, 'G68')?.group).toBe('frame');
  });

  it('says that G69.1 ends the tilted planes on the lathe, not G69 (NC-05)', () => {
    for (const dialect of [A, B]) {
      for (const code of ['G68.2', 'G68.3', 'G68.4']) {
        const text = entry(dialect, code)?.description ?? '';
        expect(text, `${dialect} ${code}`).toContain('G69.1 ends it');
        expect(text).not.toMatch(/(^|[^.\d])G69 ends it/);
      }
    }
    expect(entry(MILL, 'G68.2')?.description).toContain('G69 ends it');
  });

  it('reads the rotation direction of G68.1 as a real number (NC-06)', () => {
    for (const address of ['I', 'J', 'K']) {
      expect(entry(A, 'G68.1')?.params?.find((p) => p.address === address)).toMatchObject({ unit: 'count', decimals: true });
    }
  });

  it('marks exactly the counts that are real numbers with decimals (NC-06)', () => {
    const real = new Set<string>();
    // 5h-06: not G51, whose factors take no decimal point (B-64694EN p. 372-379).
    for (const code of ['G43.5', 'G68', 'G68.2', 'G68.4', 'G41.6', 'G42.6']) for (const a of ['I', 'J', 'K']) real.add(`${code} ${a}`);
    real.add('G6.2 K');
    real.add('G6.2 R');
    for (const dialect of FANUC_DIALECTS) {
      for (const e of entriesOf(dialect)) {
        for (const param of e.params ?? []) {
          const key = `${e.code} ${param.address}`;
          // The lathe's own G68 is the turret mirror (no params); its G68.1 rotation direction is real too.
          const want = real.has(key) || (dialect !== MILL && e.code === 'G68.1' && ['I', 'J', 'K'].includes(param.address));
          expect(param.decimals === true, `${dialect} ${key}`).toBe(want);
        }
      }
    }
  });

  it('declares S and T in the second block of G71 to G73 (NC-10)', () => {
    for (const code of ['G71', 'G72', 'G73']) {
      const second = (entry(A, code)?.params ?? []).filter((p) => p.block === 2).map((p) => p.address);
      expect(second, code).toEqual(expect.arrayContaining(['F', 'S', 'T']));
      expect((entry(A, code)?.params ?? []).filter((p) => p.block === 1).map((p) => p.address), code).not.toContain('S');
    }
  });
});
