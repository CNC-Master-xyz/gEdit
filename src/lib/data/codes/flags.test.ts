// What the shipped code databases flag, and what the flags say (plan M9 WP9.2, roadmap R3,
// §7.2, §7.16 #47 and #48; gate G10). Owner: WP9.2.
//
// The flags are `wordsAreData` and `axisWords` (are the axis words of this block positions
// in the program's frame, values, or machine positions?), `frame` (does this code open or
// close a coordinate frame that is not the program's own?) and `sets.speedLimit` with its
// bound. Extents (WP10.3) and address arithmetic (WP10.4) read them instead of a hard-coded
// `G53`/`G28` list, so a flag that goes missing changes what a script does to a program
// without anything failing. Three things stop that here:
//
//   - `tests/fixtures/codes/flags.json` lists every flagged entry of every database file,
//     with the members the file declares and the answers the readers must give. The shipped
//     data has to equal it, in both directions: an entry that loses a flag fails, and so
//     does one that gains a flag nobody reviewed. The crate's `tests/code_goldens.rs` holds
//     the Rust readers to the same list.
//   - a child database that overrides an entry of its parent must not drop a flag silently
//     (the Fanuc lathe replaces `G4`, `G50`, `G92`); the golden lists each drop with its
//     reason.
//   - the decisions that are not obvious from a list are stated as sentences below.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { compileProfile } from '$lib/core/profiles/compile';
import { axisWordsOf, frameOf, lookupCode, normalizeCode, speedLimitBoundOf, tcpOf } from '$lib/core/codes/lookup';
import { resolveCodeDbFiles, resolveCodeDbs } from '$lib/core/codes/resolve';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { LineState } from '$lib/core/nc/types';
import type { Profile } from '$lib/core/profiles/types';
import type { CodeDb, CodeEntry } from '$lib/core/codes/types';
import { FIXTURES_DIR } from '../../../../tests/unit/helpers/fixtures';

interface Reads {
  axisWords: 'data' | 'machine' | null;
  frame: 'open' | 'close' | null;
  speedLimitBound: 'upper' | 'lower' | null;
  /** P10: tool centre point control on or off (`sets.tcp`). */
  tcp: 'on' | 'off' | null;
}
interface Row {
  code: string;
  declared: Record<string, unknown>;
  reads: Reads;
}
interface Golden {
  databases: Record<string, Row[]>;
  droppedByOverride: Record<string, { code: string; why: string }[]>;
}

const GOLDEN = JSON.parse(readFileSync(join(FIXTURES_DIR, 'codes', 'flags.json'), 'utf8')) as Golden;

/** The databases as the app resolves them: parents merged in, every entry validated. */
const LOADED: Record<string, CodeDb> = resolveCodeDbs(BUILTIN_CODE_DB_JSON);
/** The same, as written in JSON. */
const FILES = resolveCodeDbFiles(BUILTIN_CODE_DB_JSON) as Record<string, { codes: CodeEntry[]; extends?: string }>;
/** Each database file on its own, before its parent is merged in. */
const OWN = BUILTIN_CODE_DB_JSON as Record<string, { codes: CodeEntry[]; extends?: string }>;
const DIALECTS = Object.keys(OWN);

/** The flag members one entry declares, in the shape the golden uses. */
function declaredOf(entry: CodeEntry): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  if (entry.wordsAreData !== undefined) out.wordsAreData = entry.wordsAreData;
  if (entry.axisWords !== undefined) out.axisWords = entry.axisWords;
  if (entry.frame !== undefined) out.frame = entry.frame;
  if (entry.frameByAxis !== undefined) out.frameByAxis = entry.frameByAxis;
  if (entry.frameWithoutValues !== undefined) out.frameWithoutValues = entry.frameWithoutValues;
  // Owner decision of 2026-10-08 (M10-2): the tilt that reads as none at all-zero angles.
  if (entry.frameZeroWords !== undefined) out.frameZeroWords = entry.frameZeroWords;
  // M12.5 (B-3): a block of the tilt that writes no angle at all, with this sub-block, ends it.
  if (entry.frameEmptyCloses !== undefined) out.frameEmptyCloses = entry.frameEmptyCloses;
  // D7.7 (Mazak series T): a frame that may be in force from the start, and a code that ends the
  // frame of another group as well.
  if (entry.frameFromStart !== undefined) out.frameFromStart = entry.frameFromStart;
  if (entry.frameEndsGroups !== undefined) out.frameEndsGroups = entry.frameEndsGroups;
  // M10 review: the pole (NC-2), a program call (NC-6) and a coordinate shift (NC-7).
  if (entry.pole !== undefined) out.pole = entry.pole;
  if (entry.call !== undefined) out.call = entry.call;
  // P4b fix batch 3 (NC-6): a feed for that block only (`CYCL CALL POS`).
  if (entry.blockFeed !== undefined) out.blockFeed = entry.blockFeed;
  if (entry.shift !== undefined) out.shift = entry.shift;
  // P4a integration (§7 #299): a shift whose all-zero block sets no shift.
  if (entry.shiftZeroIsNone !== undefined) out.shiftZeroIsNone = entry.shiftZeroIsNone;
  // P4a fix B1 (§7 #312, #315, #317, #318): the flow codes, a code that turns the rotary axes,
  // the identity of a scaling and the workpiece blank.
  if (entry.frameIdentity !== undefined) out.frameIdentity = entry.frameIdentity;
  if (entry.flow !== undefined) out.flow = entry.flow;
  if (entry.positionsRotary !== undefined) out.positionsRotary = entry.positionsRotary;
  if (entry.blank !== undefined) out.blank = entry.blank;
  const sets: Record<string, unknown> = {};
  if (entry.sets?.speedLimit !== undefined) sets.speedLimit = entry.sets.speedLimit;
  if (entry.sets?.speedLimitBound !== undefined) sets.speedLimitBound = entry.sets.speedLimitBound;
  if (entry.sets?.tcp !== undefined) sets.tcp = entry.sets.tcp;
  if (Object.keys(sets).length > 0) out.sets = sets;
  return out;
}

const readsOf = (entry: CodeEntry): Reads => ({
  axisWords: axisWordsOf(entry),
  frame: frameOf(entry),
  speedLimitBound: speedLimitBoundOf(entry),
  tcp: tcpOf(entry),
});

const loadedEntry = (dialect: string, code: string): CodeEntry => {
  const found = lookupCode(LOADED[dialect], code);
  if (!found) throw new Error(`no entry ${code} in ${dialect}`);
  return found;
};

describe('the flagged entries of the shipped databases', () => {
  it('has one list per database file, in the golden and in the data', () => {
    expect(Object.keys(GOLDEN.databases).sort()).toEqual([...DIALECTS].sort());
  });

  it.each(DIALECTS)('%s declares exactly the flags the golden lists, in file order', (dialect) => {
    const shipped = OWN[dialect].codes
      .map((entry) => ({ code: entry.code, declared: declaredOf(entry) }))
      .filter((row) => Object.keys(row.declared).length > 0);
    expect(shipped).toEqual(GOLDEN.databases[dialect].map(({ code, declared }) => ({ code, declared })));
  });

  it.each(DIALECTS)('%s: the readers give the answers the golden lists, through the loader', (dialect) => {
    for (const row of GOLDEN.databases[dialect]) {
      expect(readsOf(loadedEntry(dialect, row.code)), `${dialect} ${row.code}`).toEqual(row.reads);
    }
  });

  it('is not empty where the contract needs it: the two milling databases that this package fills', () => {
    expect(GOLDEN.databases.fanuc.length).toBeGreaterThanOrEqual(24);
    expect(GOLDEN.databases.heidenhain.length).toBeGreaterThanOrEqual(18);
  });

  it('keeps a flag when a child database overrides a flagged entry, or says why not', () => {
    const dropped: string[] = [];
    for (const dialect of DIALECTS) {
      const parent = OWN[dialect].extends;
      if (parent === undefined) continue;
      for (const entry of OWN[dialect].codes) {
        const before = FILES[parent].codes.find((e) => normalizeCode(e.code) === normalizeCode(entry.code));
        if (!before) continue;
        const was = readsOf(before);
        const now = readsOf(entry);
        const lost =
          (was.axisWords !== null && now.axisWords !== was.axisWords) ||
          (was.frame !== null && now.frame !== was.frame) ||
          (was.speedLimitBound !== null && now.speedLimitBound !== was.speedLimitBound) ||
          (was.tcp !== null && now.tcp !== was.tcp);
        if (lost) dropped.push(`${dialect} ${normalizeCode(entry.code)}`);
      }
    }
    const listed = Object.entries(GOLDEN.droppedByOverride).flatMap(([dialect, rows]) =>
      rows.map((row) => `${dialect} ${normalizeCode(row.code)}`),
    );
    expect(dropped.sort()).toEqual(listed.sort());
    for (const rows of Object.values(GOLDEN.droppedByOverride)) {
      for (const row of rows) expect(row.why.length, row.code).toBeGreaterThan(20);
    }
  });
});

describe('what the flags decide (the reasons are in the entries and in the G10 table)', () => {
  const codesWith = (dialect: string, predicate: (e: CodeEntry) => boolean): string[] =>
    OWN[dialect].codes.filter(predicate).map((e) => e.code);

  it('Fanuc mill: the machine-position codes are the reference-point returns and G53', () => {
    // G28, G30 and G30.1: the block's words are the intermediate point, and the block ends at
    // a reference point, so no word of it is a position the program's frame can list. B1: G29
    // runs the other way, from the reference point through the stored intermediate point, and
    // an incremental word counts from that point, so it is listed the same way.
    expect(codesWith('fanuc', (e) => e.axisWords === 'machine')).toEqual(['G28', 'G28.2', 'G29', 'G30', 'G30.1', 'G30.2', 'G53', 'G53.2']);
  });

  it('Fanuc mill: the codes whose axis words are values, not positions', () => {
    expect(codesWith('fanuc', (e) => e.axisWords === 'data')).toEqual([
      'G4', // the X is a time
      'G5.1', // X0 Y0 Z0 name the axes of the mode
      'G7.1', // the rotary axis word is the cylinder radius
      'G12.1', // the centre of the rotary axis on the plane
      'G50', // lathe A: the coordinates it sets (and, on the mill, nothing)
      'G50.1',
      'G51',
      'G51.1',
      'G52',
      'G68',
      'G68.2',
      'G68.3',
      'G68.4',
      'G80.5', // 5h-06: the axis whose gear box ends, written with 0
      'G92',
      'G92.1', // B1: the axes to preset, each written with 0
    ]);
  });

  it('Fanuc mill: every code that opens a frame has a code that closes it', () => {
    expect(codesWith('fanuc', (e) => e.frame === 'open')).toEqual([
      'G2.1', 'G3.1', 'G2.2', 'G3.2', 'G2.3', 'G3.3', 'G2.4', 'G3.4',
      'G7.1', 'G12.1', 'G16', 'G41.1', 'G42.1', 'G51', 'G51.1', 'G68', 'G68.2', 'G68.3', 'G68.4',
      'G75', 'G77', 'G78', 'G79', 'G81.4', 'G81.5', 'G161',
    ]);
    // 5h-06: the curves and grinding cycles belong to the motion group, so a motion code ends them; the
    // tool square to the path ends with G40.1, the gear boxes with G80.4 and G80.5, the infeed with
    // G160. gEdit cannot read the positions under any of them.
    for (const e of OWN.fanuc.codes.filter((c) => c.frame === 'open')) {
      if (e.code === 'G7.1') continue;
      expect(OWN.fanuc.codes.some((c) => c.frame === 'close' && c.group === e.group), e.code).toBe(true);
    }
    // G69 ends the rotations and tilts, G69.1 is the lathe spelling; G50 and G50.1 end the
    // scaling and the mirror; G13.1 ends the polar interpolation and G15 the polar coordinate
    // command of G16 (M10 review, NC-5). G7.1 ends itself (a zero radius), which is why it is
    // only ever `open`.
    // The mirror is the one frame that opens and closes axis by axis.
    expect(codesWith('fanuc', (e) => e.frameByAxis === true)).toEqual(['G51.1']);
    expect(codesWith('fanuc', (e) => e.frame === 'close')).toEqual([
      'G0', 'G1', 'G13.1', 'G15', 'G33', 'G40.1', 'G50', 'G50.1', 'G69', 'G69.1', 'G80.4', 'G80.5', 'G160',
    ]);
  });

  it('tool centre point control is no frame: the positions under it are tool tip positions of the program', () => {
    // Plan M10 WP10.4 refuses "simultaneous rotary moves *without* a TCP mode" and a block
    // inside a tilted frame, which presupposes that a block under tool centre point control
    // can be judged: its X, Y and Z are the tool tip in the workpiece, so a shift moves the
    // tip by the shift. Flagging these codes `frame: open` would refuse all of them.
    for (const code of ['G43.4', 'G43.5', 'G49']) expect(loadedEntry('fanuc', code).frame, code).toBeUndefined();
    for (const code of ['FUNCTION TCPM', 'FUNCTION RESET TCPM', 'M128', 'M129']) {
      expect(loadedEntry('heidenhain', code).frame, code).toBeUndefined();
    }
    // P10 (decision of 2026-10-04): Sinumerik TRAORI is the same control and is no frame
    // either; one shared flag, `sets.tcp`, says on or off in all three dialects. TRAFOOF
    // keeps its close, because it also ends TRANSMIT, TRACYL and TRAANG, which are frames.
    expect(loadedEntry('sinumerik', 'TRAORI').frame).toBeUndefined();
    expect(loadedEntry('sinumerik', 'TRAFOOF').frame).toBe('close');
    const switching = (dialect: string, value: 'on' | 'off') => codesWith(dialect, (e) => tcpOf(e) === value);
    expect([switching('fanuc', 'on'), switching('fanuc', 'off')]).toEqual([['G43.4', 'G43.5'], ['G49']]);
    expect([switching('heidenhain', 'on'), switching('heidenhain', 'off')]).toEqual([
      ['FUNCTION TCPM', 'M128'],
      ['FUNCTION RESET TCPM', 'M129'],
    ]);
    expect([switching('sinumerik', 'on'), switching('sinumerik', 'off')]).toEqual([['TRAORI'], ['TRAFOOF']]);
    // The lathe has no G49 to end it (no length offset on a turret lathe), so it has neither
    // of the codes that would start it: tool centre point control can never read as on there.
    for (const code of ['G43.4', 'G43.5', 'G49']) expect(lookupCode(LOADED['fanuc-lathe'], code), code).toBeNull();
    for (const dialect of ['okuma', 'okuma-mill', 'fanuc-lathe', 'fanuc-lathe-b']) {
      expect([switching(dialect, 'on'), switching(dialect, 'off')], dialect).toEqual([[], []]);
    }
  });

  it('Fanuc mill: the macro calls stay the whole-block data they were, G66.1 joins them', () => {
    expect(codesWith('fanuc', (e) => e.wordsAreData === true)).toEqual(['G10', 'G22', 'G26', 'G65', 'G66', 'G66.1', 'G72.1', 'G72.2', 'G81.4', 'G81.5', 'G161']);
    // G67 ends the modal call; its block has no arguments.
    expect(loadedEntry('fanuc', 'G67').wordsAreData).toBeUndefined();
  });

  it('only the probe and signal moves of Fanuc, Haas, Mazak, Brother and the Okuma machining centre can stop before the position they write', () => {
    // D7.2: the skip functions of the two Fanuc-like mills beside G31. Haas G36 and G37 measure the
    // work offset and the tool length by touching a probe, Mazak G31.1 to G31.3 are the skip moves
    // with several signals and G37 measures the tool length; none is sure to reach the written point.
    const OWN_SKIPS: Record<string, string[]> = {
      // 5h-06: G37 stops where the sensor answers, the stroke of G81.1 goes on by itself. G27, G60 and
      // G45 to G48 carry the mark too: they reach another place than the one written, or go there by
      // another way, so no hole of a cycle may be written out from it.
      fanuc: ['G27', 'G31', 'G37', 'G45', 'G46', 'G47', 'G48', 'G60', 'G81.1'],
      haas: ['G31', 'G37', 'G36'],
      mazak: ['G31', 'G37', 'G31.1', 'G31.2', 'G31.3'],
      'mazak-t': ['G31', 'G31.1', 'G31.2', 'G31.3'],
      // 5h-06: the tool measuring codes of the lathe, G36 also as the thread it can be.
      ...Object.fromEntries(['fanuc-lathe', 'fanuc-lathe-b'].map((db) => [db, ['G31', 'G37', 'G36', 'G37.1', 'G37.2']])),
      // D7.3, Brother: G31 skips on a signal, G131 and G132 are measuring moves and G121 to G129 are
      // the measuring cycles: each ends where the probe or the signal ends it.
      brother: ['G31', 'G131', 'G132', 'G121', 'G129', 'G122', 'G123', 'G124', 'G125', 'G126', 'G127', 'G128'],
    };
    for (const dialect of DIALECTS) {
      const marked = LOADED[dialect].codes.filter((e) => e.mayStopShort === true).map((e) => e.code);
      // The lathes take the entry from the mill.
      expect(marked, dialect).toEqual(OWN_SKIPS[dialect] ?? (dialect.startsWith('fanuc') || dialect === 'okuma-mill' ? ['G31'] : []));
    }
  });

  it('marks the cycles that start the spindle themselves and the codes that stop it at an angle (5c-03)', () => {
    // TNC 640 cycles p. 136 (207), 142 (209), 120 (241), 374-376 (291), 427 (18); 13 only stores the angle (p. 369); TNC 426 p. 259; iTNC 530 DIN/ISO p. 359.
    const OWN: Record<string, Record<string, string[]>> = {
      heidenhain: {
        starts: ['CYCL DEF 17', 'CYCL DEF 18', 'CYCL DEF 207', 'CYCL DEF 209', 'CYCL DEF 241'],
        orients: ['CYCL DEF 291'],
      },
      // LG33-019-R22 p. 219-237 and 247: after the positioning the control turns the driven tool.
      okuma: {
        starts: ['G178', 'G179', 'G181', 'G182', 'G183', 'G184', 'G185', 'G186', 'G187', 'G188', 'G189', 'G190', 'G298'],
        orients: [],
      },
      'heidenhain-iso': { starts: ['G207', 'G209', 'G241', 'G85', 'G86'], orients: ['G291', 'M19', 'M20'] },
    };
    for (const dialect of DIALECTS) {
      for (const kind of ['starts', 'orients'] as const) {
        const marked = LOADED[dialect].codes.filter((e) => e.ownSpindle === kind).map((e) => e.code);
        expect(marked.sort(), `${dialect} ${kind}`).toEqual(OWN[dialect]?.[kind] ?? []);
      }
      // Only a cycle can start the spindle: at its call, or in the block it stands in.
      for (const e of LOADED[dialect].codes) if (e.ownSpindle === 'starts') expect(['define', 'start'], e.code).toContain(e.sets?.cycle);
    }
  });

  it('marks M92, whose positions do not count from the machine datum (5c-03)', () => {
    // TNC 640 Klartext p. 371, TNC 426 Klartext p. 204.
    for (const dialect of DIALECTS) {
      const marked = LOADED[dialect].codes.filter((e) => e.builderDatum).map((e) => e.code);
      expect(marked, dialect).toEqual(dialect.startsWith('heidenhain') ? ['M92'] : []);
    }
  });

  it('marks the codes whose positions gEdit does not read (5h-34, 5h-37)', () => {
    const unread = (dialect: keyof typeof LOADED) => LOADED[dialect].codes.filter((e) => e.effectUnread === true).map((e) => e.code);
    for (const dialect of DIALECTS) if (!dialect.startsWith('heidenhain')) expect(unread(dialect), dialect).toEqual([]);
    // A probing cycle of the 4xx and 14xx, the camera 600 and 601, and G55, the old cycle 0. G441 sets how the probe moves and moves nothing.
    const probing = LOADED['heidenhain-iso'].codes.map((e) => e.code).filter((c) => /^G(4\d\d|14\d\d|60[01]|55)$/.test(c));
    expect(unread('heidenhain-iso')).toEqual(probing.filter((c) => c !== 'G441'));
    const klartext = LOADED.heidenhain.codes.map((e) => e.code).filter((c) => c.startsWith('TCH PROBE '));
    expect(klartext).toHaveLength(60);
    expect(unread('heidenhain')).toEqual(klartext.filter((c) => c !== 'TCH PROBE 441'));
  });

  it('marks the cycles that work where they are defined (5d-45)', () => {
    // TNC 640 cycles p. 64: 14, 20, 32, 220, 221, the coordinate cycles and the touch probe cycles; 270, 271, 285 at the cycle.
    const actsAtDefinition = (dialect: string) =>
      LOADED[dialect as keyof typeof LOADED].codes.filter((e) => e.actsAtDefinition === true).map((e) => e.code);
    expect(actsAtDefinition('heidenhain').filter((c) => !c.startsWith('TCH PROBE ')).sort()).toEqual(['CYCL DEF 13', 'CYCL DEF 14', 'CYCL DEF 20', 'CYCL DEF 271', 'CYCL DEF 285', 'CYCL DEF 32']);
    const iso = actsAtDefinition('heidenhain-iso');
    // 5h-06: the table of all cycles (TNC 640 cycles p. 897-901) marks 239, 600, 601, 800, 801 and the grinding cycles as DEF-active; 892 stands there too, but its chapter says nothing.
    expect(iso.filter((c) => !/^G(4\d\d|14\d\d)$/.test(c)).sort()).toEqual([
      'G1000', 'G1001', 'G1002', 'G1010', 'G1015', 'G1030', 'G1032', 'G1033', 'G120', 'G239', 'G270', 'G271', 'G285', 'G37', 'G55', 'G600', 'G601', 'G62', 'G800', 'G801',
    ]);
    // Page 423 calls 238 CALL-active and the table DEF-active, so it is not marked.
    expect(iso).not.toContain('G238');
    expect(iso).not.toContain('G892');
    for (const dialect of DIALECTS) {
      if (!dialect.startsWith('heidenhain')) expect(actsAtDefinition(dialect), dialect).toEqual([]);
      for (const e of LOADED[dialect].codes) if (e.actsAtDefinition) expect(e.sets?.cycle, `${dialect} ${e.code}`).toBeUndefined();
    }
  });

  it('Okuma lathe: MODIN and the macros G161 to G170 run a program after every move, until MODOUT or G224', () => {
    // On the machining centre G169 and G170 switch the tool-tip compensation; it has a file of its own.
    const macros = Array.from({ length: 10 }, (_, i) => `G${161 + i}`);
    expect(codesWith('okuma', (e) => e.sets?.callAfterMoves === 'on')).toEqual([...macros, 'MODIN']);
    expect(['G169', 'G170'].map((code) => loadedEntry('okuma-mill', code).sets)).toEqual([undefined, undefined]);
    expect(codesWith('okuma', (e) => e.sets?.callAfterMoves === 'off').sort()).toEqual(['G224', 'MODOUT']);
  });

  it('Fanuc mill: the 5-axis entries are there, with the readings of their parameters', () => {
    for (const code of ['G43.4', 'G43.5', 'G53.1', 'G68', 'G68.2', 'G68.3', 'G68.4', 'G69', 'G69.1', 'G5', 'G5.1', 'G7.1', 'G12.1', 'G13.1']) {
      expect(lookupCode(LOADED.fanuc, code), code).not.toBeNull();
    }
    // The control's own alternative spellings.
    expect(lookupCode(LOADED.fanuc, 'G107')?.code).toBe('G7.1');
    expect(lookupCode(LOADED.fanuc, 'G112')?.code).toBe('G12.1');
    expect(lookupCode(LOADED.fanuc, 'G113')?.code).toBe('G13.1');
    const unit = (code: string, address: string) =>
      loadedEntry('fanuc', code).params?.find((p) => p.address === address)?.unit;
    // A tool direction, a scale factor and a rotation axis direction are plain numbers; the
    // arc-centre reading of I, J and K (a length) would turn `I1` into a thousandth under IS-B.
    for (const code of ['G43.5', 'G51', 'G68', 'G68.2', 'G68.4']) {
      for (const address of ['I', 'J', 'K']) expect(unit(code, address), `${code} ${address}`).toBe('count');
    }
    // A rotation or a tilt is an angle, not the length that R means on a G2 block.
    for (const code of ['G68', 'G68.2', 'G68.3', 'G68.4']) expect(unit(code, 'R'), `${code} R`).toBe('angle');
    expect(unit('G43.5', 'Q')).toBe('angle');
    // The tool length offset register of the tool centre point codes is required.
    for (const code of ['G43.4', 'G43.5']) {
      expect(loadedEntry('fanuc', code).params?.find((p) => p.address === 'H')?.required, code).toBe(true);
      expect(loadedEntry('fanuc', code).group, code).toBe('lengthComp');
    }
  });

  it('Fanuc mill: nothing here changes which S word is a clamp', () => {
    expect(codesWith('fanuc', (e) => e.sets?.speedLimit === true)).toEqual(['G50', 'G92']);
    for (const e of OWN.fanuc.codes) {
      if (e.axisWords === 'machine') expect(e.sets?.speedLimit, e.code).toBeUndefined();
    }
  });

  it('Klartext: the machine-position M codes, and the datum shift as values', () => {
    expect(codesWith('heidenhain', (e) => e.axisWords === 'machine')).toEqual(['M91', 'M92']);
    // M9 review F5/F11: the stock form's corners and the pole are values too, so a CC under
    // M89 is no positioning block and runs no cycle.
    expect(codesWith('heidenhain', (e) => e.axisWords === 'data')).toEqual([
      'BLK FORM',
      'CC',
      'CYCL DEF 7',
      'CYCL DEF 8',
      'CYCL DEF 19',
      'CYCL DEF 26',
      'PLANE AXIAL',
      'TRANS DATUM',
    ]);
  });

  it('Klartext: every way to tilt, rotate, mirror or scale opens a frame, and the resets close it', () => {
    expect(codesWith('heidenhain', (e) => e.frame === 'open')).toEqual([
      'CYCL DEF 8',
      'CYCL DEF 10',
      'CYCL DEF 11',
      'CYCL DEF 19',
      'CYCL DEF 26',
      'PLANE SPATIAL',
      'PLANE PROJECTED',
      'PLANE EULER',
      'PLANE VECTOR',
      'PLANE POINTS',
      'PLANE RELATIV',
      'PLANE AXIAL',
    ]);
    // Cycle 247 resets the datum shift, the mirror image, the rotation and the scaling; a
    // datum shift (cycle 7) and a dwell (cycle 9) open nothing.
    expect(codesWith('heidenhain', (e) => e.frame === 'close')).toEqual(['CYCL DEF 247', 'PLANE RESET']);
  });

  it('Klartext: a cycle that acts where it is defined is never called, so it starts and cancels nothing', () => {
    // §7.4: such a cycle carries none of the cycle values of `sets`, and it stays out of the
    // `cycle` group, which `scale_speed` and the modal interpreter read as "runs when called".
    const defined = ['CYCL DEF 7', 'CYCL DEF 8', 'CYCL DEF 9', 'CYCL DEF 10', 'CYCL DEF 11', 'CYCL DEF 19', 'CYCL DEF 26', 'CYCL DEF 247'];
    for (const code of defined) {
      const entry = loadedEntry('heidenhain', code);
      // 5b-24: the definition of a rotation ends the radius compensation.
      expect(entry.sets, code).toEqual(code === 'CYCL DEF 10' ? { radiusComp: 'off' } : undefined);
      expect(entry.group, code).not.toBe('cycle');
    }
    for (const code of ['PLANE SPATIAL', 'PLANE PROJECTED', 'PLANE EULER', 'PLANE VECTOR', 'PLANE POINTS', 'PLANE RELATIV', 'PLANE AXIAL', 'PLANE RESET']) {
      expect(loadedEntry('heidenhain', code).sets, code).toBeUndefined();
      expect(loadedEntry('heidenhain', code).group, code).toBe('tilt');
    }
    const preset = loadedEntry('heidenhain', 'CYCL DEF 247').params?.find((p) => p.address === 'Q339');
    expect(preset).toMatchObject({ required: true, min: 0, max: 65535, unit: 'count' });
  });

  it('Fanuc lathe: the dwell and the coordinate set keep the mill\'s reading, the mirror image is its own', () => {
    // M9 hand-off: the lathe overrides replaced G4, G50 and G92 before the flags existed.
    // M9 review F10: the U and W of the roughing and pattern cycles are a depth of cut, a
    // relief and the finishing allowances, never an incremental X or Z move.
    // B1: G50.3 (the preset, system A's spelling of G92.1) and the lathe's G68.1 rotation, whose
    // two axis words are the centre.
    // B1 fix NC (NC-05): the lathe states G68.2-G68.4 itself, only to say that G69.1 ends them;
    // their flags are the mill's.
    expect(codesWith('fanuc-lathe', (e) => e.axisWords === 'data')).toEqual(['G4', 'G7.1', 'G12.1', 'G50', 'G50.3', 'G68.1', 'G68.2', 'G68.3', 'G68.4', 'G71', 'G72', 'G73']);
    // 5h-06: G7.1 and G12.1 keep the mill's reading, with the words that end the cylinder.
    expect(codesWith('fanuc-lathe', (e) => e.frame !== undefined)).toEqual(['G7.1', 'G12.1', 'G68', 'G68.1', 'G68.2', 'G68.3', 'G68.4', 'G69', 'G69.1']);
    for (const dialect of ['fanuc', 'fanuc-lathe', 'fanuc-lathe-b']) {
      // B-64694EN p.89-94: the word of the rotary axis with 0 ends the cylinder, in a block of its own.
      // System B takes the entry of system A.
      expect(codesWith(dialect, (e) => e.frameZeroWords !== undefined), dialect).toEqual(dialect === 'fanuc-lathe-b' ? [] : ['G7.1']);
      expect(loadedEntry(dialect, 'G7.1').frameZeroWords, dialect).toEqual(['A', 'B', 'C']);
      expect(loadedEntry(dialect, 'G7.1').alone, dialect).toBe(true);
    }
    expect(codesWith('fanuc-lathe-b', (e) => e.axisWords === 'data')).toEqual(['G50', 'G92', 'G92.1']);
    // System A's G92 is the threading cycle: its X and Z are positions.
    expect(loadedEntry('fanuc-lathe', 'G92').axisWords).toBeUndefined();
  });

  it('Okuma: the coordinate conversion of the mill-turn codes is a frame, the G-code macros are data', () => {
    // 5h-06: with the local system G11, the slant G127, the 3D conversion G303, the repeated blocks and
    // the codes the manual only names; G171 can leave the Y mode on; G297 cuts from an unknown point.
    expect(codesWith('okuma', (e) => e.axisWords === 'data').sort()).toEqual(['G50']);
    // 5h-06: the ends that take no other word.
    expect(codesWith('okuma', (e) => e.frameWithoutValues === 'close')).toEqual(['G148', 'G160']);
    expect(codesWith('okuma', (e) => e.shift === true)).toEqual(['G10', 'G50', 'G126', 'G254']);
    expect(codesWith('okuma', (e) => e.frame === 'open').sort()).toEqual([
      'COPY', 'G105', 'G11', 'G127', 'G137', 'G138', 'G148', 'G149', 'G151', 'G158', 'G159', 'G160', 'G171', 'G255', 'G297', 'G302', 'G303',
    ]);
    expect(codesWith('okuma', (e) => e.frame === 'close').sort()).toEqual([
      'COPYE', 'G10', 'G126', 'G136', 'G150', 'G180', 'G254',
    ]);
    expect(codesWith('okuma', (e) => e.frameUnread === true).sort()).toEqual(['G105', 'G127', 'G148', 'G149', 'G158', 'G159', 'G160', 'G255', 'G297', 'G302', 'G303']);
    // No end: G302 takes off one step of up to three, and the manual only names G104.
    const closed = new Set(codesWith('okuma', (e) => (e.frameWithoutValues ?? e.frame) === 'close').map((code) => loadedEntry('okuma', code).group));
    expect(codesWith('okuma', (e) => e.frame === 'open' && !closed.has(e.group)).sort()).toEqual(['G105', 'G302', 'G303']);
    expect(codesWith('okuma', (e) => e.wordsAreData === true).sort()).toEqual(
      [
        'COPY', 'COPYE', 'G10', 'G11', 'G105', 'G126', 'G127', 'G148', 'G149', 'G150', 'G151', 'G158', 'G159', 'G160', 'G254', 'G255',
        'G302', 'G303',
        ...Array.from({ length: 11 }, (_, i) => `G${161 + i}`),
      ].sort(),
    );
    // 5h-29, 5h-30: the word that ends the Y mode, and the two macros that switch three modes at once.
    expect(codesWith('okuma', (e) => (e.params ?? []).some((p) => p.frameCloses !== undefined))).toEqual(['G171']);
    expect(DIALECTS.filter((d) => codesWith(d, (e) => e.actsAs !== undefined).length > 0)).toEqual(['okuma']);
    expect(codesWith('okuma', (e) => e.actsAs !== undefined)).toEqual(['G150', 'G151']);
    expect(lookupCode(LOADED.okuma, 'CALRG')).not.toBeNull();
  });

  it('Okuma machining centre (D7.1): machine moves, values, and one group for each frame and its end', () => {
    // G16 H0 is the machine's own system for one block; G147 is a machine position. G30 may name only
    // the number of the position, so it reads as values and the tool position is unknown after it.
    expect(codesWith('okuma-mill', (e) => e.axisWords === 'machine')).toEqual(['G16', 'G147']);
    const opens = codesWith('okuma-mill', (e) => e.frame === 'open');
    const closes = codesWith('okuma-mill', (e) => e.frame === 'close');
    const groupOf = (code: string) => loadedEntry('okuma-mill', code).group;
    // The frames of the control. The reverse of Fanuc: G68 ends the tilted system, G69 starts it.
    const PAIRS = [['G11', 'G10'], ['G51', 'G50'], ['G69', 'G68'], ['COPY', 'COPYE']];
    for (const [open, close] of PAIRS) {
      expect(groupOf(open), open).toBe(groupOf(close));
      expect([opens.includes(open), closes.includes(close)], open).toEqual([true, true]);
    }
    expect(opens).toContain('G62');
    expect(new Set(['G11', 'G51', 'G62', 'G69', 'COPY'].map(groupOf)).size).toBe(5);
    // The other marks only keep the commands off blocks they cannot read yet (okumaMill.test.ts, B2 to
    // B13); none of them is in the group of a frame of the control, where it would end that frame.
    const own = new Set(['G11', 'G51', 'G62', 'G69', 'COPY'].map(groupOf));
    const rest = [...opens, ...closes].filter((c) => !['G62', ...PAIRS.flat()].includes(c));
    expect(rest.length).toBeGreaterThan(0);
    expect(rest.filter((c) => own.has(groupOf(c)))).toEqual([]);
    // Every one of them says that it is no rotation, mirror or scaling. 5h-06: the four of the last table
    // rows have no end, because the table names the end codes only (okumaMill.test.ts).
    const NO_END = ['G445', 'G453', 'G467', 'G469'];
    expect(rest.filter((c) => opens.includes(c) && !closes.some((x) => groupOf(x) === groupOf(c)))).toEqual(NO_END);
    expect(codesWith('okuma-mill', (e) => e.frameUnread === true)).toEqual(rest.filter((c) => opens.includes(c)));
    expect(codesWith('okuma-mill', (e) => e.shift === true)).toEqual(['G92', 'G96']);
    // The macros and MODIN give every word to a program.
    expect(codesWith('okuma-mill', (e) => e.wordsAreData === true)).toEqual([
      'G30',
      ...Array.from({ length: 20 }, (_, i) => `G${101 + i}`),
      // 5d-01: the machine builder's, without the circle cycles G336 and G337.
      ...Array.from({ length: 99 }, (_, i) => `G${301 + i}`).filter((code) => code !== 'G336' && code !== 'G337'),
      // 5h-17: once or after every move, as the machine is set.
      ...NO_END,
      ...Array.from({ length: 80 }, (_, i) => `G${501 + i}`),
      'MODIN',
    ]);
  });

  it('Sinumerik (WP9.1): machine positions, shifts as data, the transformations and rotations as frames', () => {
    expect(codesWith('sinumerik', (e) => e.axisWords === 'machine')).toEqual(['G53', 'G153', 'G74', 'G75', 'SUPA']);
    // M9 review F10: G25/G26 with axis words limit the working area; the words are limits.
    expect(codesWith('sinumerik', (e) => e.axisWords === 'data')).toEqual(
      ['G25', 'G26', 'TRANS', 'ATRANS', 'ROT', 'AROT', 'SCALE', 'ASCALE', 'MIRROR', 'AMIRROR', 'ROTS', 'AROTS', 'CROTS'],
    );
    // TRANS and ATRANS shift the program's own frame (like Fanuc G52): data words, no frame of their own.
    expect(loadedEntry('sinumerik', 'TRANS').frame).toBeUndefined();
    expect(codesWith('sinumerik', (e) => e.frame === 'open')).toEqual(
      [
        'CYCLE800', 'TRANSMIT', 'TRACYL', 'TRAANG', 'ROT', 'AROT', 'SCALE', 'ASCALE', 'MIRROR', 'AMIRROR',
        // v1.2.0 manual-check fix round (D6-1): the rotations by solid angles write the
        // programmable frame, so ROT or TRANS alone ends them; the frames along the tool (ended by
        // TOROTOF) and PAROT (ended by PAROTOF) are groups of their own.
        'ROTS', 'AROTS', 'CROTS', 'TOFRAME', 'TOFRAMEZ', 'TOFRAMEY', 'TOFRAMEX', 'TOROT', 'TOROTZ', 'TOROTY', 'TOROTX', 'PAROT',
      ],
    );
    expect(codesWith('sinumerik', (e) => e.frame === 'close')).toEqual(['TRAFOOF', 'TOROTOF', 'PAROTOF']);
    expect(loadedEntry('sinumerik', 'TOROT').group).toBe('toolFrame');
    expect(loadedEntry('sinumerik', 'PAROT').group).toBe('rotation');
    // P10 (decided 2026-10-04, the open question M9 left): TRAORI is tool centre point
    // control, as G43.4 and M128 are, so it carries `sets.tcp: 'on'` and no frame. Address
    // arithmetic judges a block under it, and refuses a simultaneous rotary move without it.
    expect(loadedEntry('sinumerik', 'TRAORI').frame).toBeUndefined();
    expect(tcpOf(loadedEntry('sinumerik', 'TRAORI'))).toBe('on');
    // P10 (§7.4 rule 13): written without values these close the frames of their group, as
    // the Siemens manuals say — CYCLE800() clears the swivel, a frame instruction without an
    // axis the programmable frame. CYCLE800 is in its own group ('tilt'), so CYCLE800() does
    // not end a ROT, and TRANS alone ends ROT, SCALE and MIRROR but not the swivel.
    expect(codesWith('sinumerik', (e) => e.frameWithoutValues === 'close')).toEqual(['CYCLE800', 'TRANS', 'ROT', 'SCALE', 'MIRROR']);
    expect(loadedEntry('sinumerik', 'CYCLE800').group).toBe('tilt');
    for (const code of ['TRANS', 'ROT', 'SCALE', 'MIRROR', 'AROT', 'ASCALE', 'AMIRROR', 'ROTS', 'AROTS', 'CROTS']) {
      expect(loadedEntry('sinumerik', code).group, code).toBe('frame');
    }
    // D7.1: G62 names every axis it mirrors; an axis not named is normal. D7.7: Fagor G72 and G73
    // without a word end the scaling and the rotation (CNC 8065 Programming manual, Ref. 1309).
    const CLOSES_EMPTY: Record<string, string[]> = { okuma: ['G148', 'G160'], 'okuma-mill': ['G62'], 'fagor-8065': ['G72', 'G73'] };
    for (const dialect of DIALECTS.filter((d) => d !== 'sinumerik')) {
      expect(codesWith(dialect, (e) => e.frameWithoutValues !== undefined), dialect).toEqual(CLOSES_EMPTY[dialect] ?? []);
    }
  });

  it('Klartext (owner decision of 2026-10-08, M10-2): the tilts that read as none at all-zero angles', () => {
    // P4a integration (§7 #299): cycle 8 (its mirrored axes, named without a value) and cycle 10
    // (ROT; IROT is an increment of it) read the same way, each in a group of its own.
    // P4a fix B1 (NC-15, §7 #317): the scalings 11 and 26 read as none at the factor 1
    // (`frameIdentity`), cycle 11 in a group of its own so the reset of one leaves the other.
    expect(codesWith('heidenhain', (e) => e.frameZeroWords !== undefined)).toEqual([
      'CYCL DEF 8', 'CYCL DEF 10', 'CYCL DEF 11', 'CYCL DEF 19', 'CYCL DEF 26', 'PLANE SPATIAL', 'PLANE PROJECTED', 'PLANE EULER',
    ]);
    expect(codesWith('heidenhain', (e) => e.frameIdentity !== undefined)).toEqual(['CYCL DEF 11', 'CYCL DEF 26']);
    expect(loadedEntry('heidenhain', 'CYCL DEF 11').group).toBe('scaling');
    expect(loadedEntry('heidenhain', 'CYCL DEF 10').frameZeroWords).toEqual(['ROT']);
    expect(loadedEntry('heidenhain', 'CYCL DEF 10').group).toBe('rotation');
    expect(loadedEntry('heidenhain', 'CYCL DEF 8').group).toBe('mirror');
    expect(loadedEntry('heidenhain', 'CYCL DEF 19').frameZeroWords).toEqual(['A', 'B', 'C']);
    expect(loadedEntry('heidenhain', 'PLANE SPATIAL').frameZeroWords).toEqual(['SPA', 'SPB', 'SPC']);
    // M12.5 (B-3): an empty `CYCL DEF 19.1` ends the tilt; since the P4a integration an empty
    // `CYCL DEF 8.1` ends the mirror the same way.
    expect(codesWith('heidenhain', (e) => e.frameEmptyCloses !== undefined)).toEqual(['CYCL DEF 8', 'CYCL DEF 19']);
    expect(loadedEntry('heidenhain', 'CYCL DEF 19').frameEmptyCloses).toBe('1');
    for (const dialect of DIALECTS.filter((d) => d !== 'heidenhain')) {
      expect(codesWith(dialect, (e) => e.frameEmptyCloses !== undefined), dialect).toEqual([]);
    }
    // PLANE AXIAL is left out on purpose: the manual says a zero axis angle does not end it.
    expect(loadedEntry('heidenhain', 'PLANE AXIAL').frameZeroWords).toBeUndefined();
    // D7.1: the Okuma machining centre's G62 mirrors the axes written with 1; all 0 is no mirror.
    // NOEX opens one only where a position is written (held in okumaMill.test.ts).
    expect(codesWith('okuma-mill', (e) => e.frameZeroWords !== undefined)).toEqual([
      'G62', 'NOEX',
    ]);
    // D7.2, Mazak: G5 P0 ends the high-speed mode, G7 ends with a 1 behind every axis it names (its
    // identity) and G92.5 with R0 or no direction at all. G7.1 has its words from the Fanuc mill (5h-06).
    expect(codesWith('mazak', (e) => e.frameZeroWords !== undefined)).toEqual(['G5', 'G7', 'G92.5']);
    expect(loadedEntry('mazak', 'G7.1').frameZeroWords).toEqual(['A', 'B', 'C']);
    expect(loadedEntry('mazak', 'G7').frameIdentity).toBe('1');
    // D7.7, series T: G5 P0 as there, G7 with all 0 and G7.1 with C0 end the mode they open.
    expect(codesWith('mazak-t', (e) => e.frameZeroWords !== undefined)).toEqual(['G5', 'G7', 'G7.1']);
    for (const dialect of DIALECTS.filter((d) => !['heidenhain', 'okuma-mill', 'mazak', 'mazak-t', 'fanuc', 'fanuc-lathe', 'fanuc-lathe-b'].includes(d))) {
      expect(codesWith(dialect, (e) => e.frameZeroWords !== undefined), dialect).toEqual([]);
    }
  });

  it('Fanuc mill (P10): each frame family has a group of its own, so a close ends only its own family', () => {
    // §7.4 rule 13: a close ends the open frames of its group. G69 ends the rotations and
    // tilts; G50 the scaling; G50.1 the mirror; G13.1 the polar interpolation. In one group,
    // G69 would have ended the scaling of G51 too, and a later shift would have moved
    // positions that the control still scales.
    const groupOf = (code: string) => loadedEntry('fanuc', code).group;
    expect(['G68', 'G68.2', 'G68.3', 'G68.4', 'G69', 'G69.1'].map(groupOf)).toEqual(Array(6).fill('frame'));
    expect(['G51', 'G50'].map(groupOf)).toEqual(['scaling', 'scaling']);
    expect(['G51.1', 'G50.1'].map(groupOf)).toEqual(['mirror', 'mirror']);
    expect(['G12.1', 'G13.1'].map(groupOf)).toEqual(['polar', 'polar']);
    // Ended by G7.1 with a zero radius only, a value: so nothing closes it, the safe reading.
    expect(groupOf('G7.1')).toBe('cylindrical');
    for (const code of ['G7.1', 'G12.1', 'G13.1', 'G50', 'G50.1', 'G51', 'G51.1', 'G68', 'G69']) {
      expect(loadedEntry('fanuc', code).modal, code).toBeUndefined();
    }
  });
});

describe('X13: the 5-axis programs of the owner-public set name no unknown code', () => {
  // A G or M code that no entry describes, or a Klartext word that is a keyword and no
  // entry describes. Unknown tokens that are no codes (program names, cycle names in the
  // dialog language) are WP9.3's and WP9.6's.
  const PROFILE_OF: Record<string, string> = {
    'fanuc-gcode': 'fanuc-gcode',
    'heidenhain-klartext': 'heidenhain-klartext',
    'okuma-osp-mill': 'okuma-osp-mill',
  };
  const publicDir = join(FIXTURES_DIR, 'nc', 'owner-public');

  function unknownCodes(folder: string, files: string[]): string[] {
    const raw = BUILTIN_PROFILE_JSON.find((p) => (p as Profile).id === PROFILE_OF[folder]) as Profile;
    const cp = compileProfile(raw);
    const db = LOADED[raw.codes as string];
    const unknown = new Set<string>();
    for (const file of files) {
      let state: LineState | undefined;
      for (const line of readFileSync(join(publicDir, folder, file), 'latin1').split(/\r?\n/)) {
        const result = tokenizeLine(line, cp, state);
        state = result.state;
        const tokens = result.tokens.filter((t) => t.kind !== 'whitespace');
        tokens.forEach((token, i) => {
          if (token.kind === 'word' && /^[GM]$/.test(token.address ?? '') && token.valueText !== undefined) {
            if (!lookupCode(db, `${token.address}${token.valueText}`)) unknown.add(`${token.address}${token.valueText}`);
          } else if (token.kind === 'keyword') {
            const name = token.address ?? token.text;
            if (!lookupCode(db, name)) unknown.add(name);
            // A cycle is known by its number, whole or with a sub-block (`CYCL DEF 7.1`).
            const next = tokens[i + 1];
            const number = next && next.address === undefined ? /^(\d+)(?:\.\d+)?$/.exec(next.text) : null;
            if (name === 'CYCL DEF' && number && !lookupCode(db, `${name} ${number[1]}`)) unknown.add(`${name} ${number[1]}`);
          }
        });
      }
    }
    return [...unknown].sort();
  }

  it('Fanuc mill: G43.4 and G69 are there now', () => {
    expect(unknownCodes('fanuc-gcode', ['2.5D_MILLING.NC', '5X_MILLING.NC', '5-Axis.NC'])).toEqual([]);
  });

  it('Klartext: the tilt and datum cycles (7, 19, 247) and the PLANE and TCPM words are there', () => {
    expect(
      unknownCodes('heidenhain-klartext', ['2.5D_MILLING.H', '5X_MILLING.H', '5X_MILLING_VECTOR.H', '5-Axis-1.H', 'Demo_1.H']),
    ).toEqual([]);
  });

  it('Klartext: the drilling program names no unknown cycle (P10 added 202, 208 and 262)', () => {
    // §10.2 / P10 item 4: a CYCL CALL after a definition the database lacked read as
    // "nothing defined", which the program check (WP10.2) would have reported, and address
    // arithmetic could not judge the call. P10 added the three cycles the M9 review named,
    // with their R8 roles (§7.16 #110).
    expect(unknownCodes('heidenhain-klartext', ['DRILLING.H'])).toEqual([]);
  });

  it('Okuma milling: G56, M54 and the rest are there (D7.1)', () => {
    // Before D7.1 the lathe database read these programs, and G56 and M54 were unknown (R9).
    expect(unknownCodes('okuma-osp-mill', ['2.5D_MILLING.min', '5X_MILLING.min', 'DRILLING.min'])).toEqual([]);
  });
});
