// The Okuma OSP machining-centre code database (D7.1). Facts: docs/planning/syntax/syntax-okuma-mc.md.
//
// It is a file of its own and extends nothing: on the machining centre many numbers of the lathe
// file mean something else (note §10). What is held here are the entries a command would act on
// wrongly if they were read as on the lathe, or as on a Fanuc control:
//
//   - G53 to G59 are the tool length compensation, not work offsets; G15 H and G16 H are those;
//   - G68 ends and G69 starts the tilted coordinate system;
//   - no cycle has an `expand` schema: the tool returns to the level of G71, M52, M53 or M54,
//     which no reader follows, so a command that would write the cycle out refuses it;
//   - tapping and thread cycles keep S and F together.
//
// The second reading ran the commands on this file (B1 to B15 below). Where a command would have changed
// half of a block, a mark makes it refuse the block or leave it with a row. Such a mark is stricter than
// the control: it can go once the command reads the case.

import { describe, expect, it } from 'vitest';
import raw from '$lib/data/codes/okuma-mill.json';
import lathe from '$lib/data/codes/okuma.json';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { axisWordsOf, frameOf, lookupCode } from '$lib/core/codes/lookup';
import { loadCodeDb, type CodeDbProblem } from '$lib/core/codes/load';
import type { CodeEntry } from '$lib/core/codes/types';
import { t } from '$lib/i18n';

const problems: CodeDbProblem[] = [];
const db = loadCodeDb(raw, (p) => problems.push(p));
const entry = (code: string): CodeEntry => {
  const found = lookupCode(db, code);
  if (!found) throw new Error(`no entry ${code}`);
  return found;
};
const codesWith = (predicate: (e: CodeEntry) => boolean): string[] => db.codes.filter(predicate).map((e) => e.code);
const param = (code: string, address: string) => entry(code).params?.find((p) => p.address === address);

const DRILLING = ['G73', 'G74', 'G76', 'G81', 'G82', 'G83', 'G84', 'G85', 'G86', 'G87', 'G89'];
/** The table names them; the manual does not give their words. */
const NAMED_CYCLES = ['G79', 'G88', 'G272', 'G273', 'G274', 'G281', 'G282', 'G283', 'G284', 'G336', 'G337'];
/** The macros of the machine builder that run after every move, and those that run once. */
const BUILDER_MODIN = Array.from({ length: 49 }, (_, i) => `G${301 + i}`).filter((code) => code !== 'G336' && code !== 'G337');
const BUILDER_CALL = Array.from({ length: 50 }, (_, i) => `G${350 + i}`);
/** The macros a setting of the machine makes run once or after every move. */
const SWITCH_MACROS = Array.from({ length: 80 }, (_, i) => `G${501 + i}`);
const PATTERNS = ['LAA', 'GRDX', 'GRDY', 'DGRDX', 'DGRDY', 'SQRX', 'SQRY', 'BHC', 'ARC'];
/** Undescribed too: a cycle without described words, so its blocks are refused. */
const THREADS = ['G33', 'G178', 'G179'];
const AREAS = ['FMILR', 'FMILF', 'PMIL', 'PMILR', 'RMILO', 'RMILI'];

describe('the file', () => {
  it('loads without a problem, stands alone and is registered', () => {
    expect(problems).toEqual([]);
    expect(db.dialect).toBe('okuma-mill');
    expect('extends' in raw).toBe(false);
    expect(BUILTIN_CODE_DB_JSON['okuma-mill']).toBe(raw);
  });

  it('names each code once, with a label, and waits for the review of the owner', () => {
    expect(new Set(db.codes.map((e) => e.code)).size).toBe(db.codes.length);
    for (const e of db.codes) {
      expect(e.label.length, e.code).toBeGreaterThan(0);
      expect(e.review, e.code).toBe('pending');
    }
  });

  it('gives every group a name the hover can show, but for the two that wait for one', () => {
    const unnamed = new Set(db.codes.flatMap((e) => (e.group && t(`assistant.group.${e.group}`) === `assistant.group.${e.group}` ? [e.group] : [])));
    for (const group of unnamed) expect(['comp3d', 'copy']).toContain(group);
  });

  it('leaves out what the manual contradicts itself on, prints twice alike or leaves to the machine builder', () => {
    for (const code of ['M46', 'M47', 'M138', 'M139', 'M140', 'M141', 'M235', 'M236', 'M237', 'M238', 'M239', 'M326', 'M327', 'M181', 'M211', 'M254', 'M311', 'M396', 'G442']) {
      expect(lookupCode(db, code), code).toBeNull();
    }
  });
});

describe('codes that mean something else on the lathe or on a Fanuc control', () => {
  it('G53 to G59 are the tool length compensation, G15 H and G16 H the work offset', () => {
    expect(codesWith((e) => e.group === 'lengthComp')).toEqual(['G53', 'G54', 'G55', 'G56', 'G57', 'G58', 'G59']);
    expect(entry('G53').sets).toEqual({ lengthComp: 'off' });
    for (const code of ['G54', 'G55', 'G56', 'G57', 'G58', 'G59']) {
      expect(entry(code).sets, code).toEqual({ lengthComp: 'on' });
      expect(param(code, 'H'), code).toBeDefined();
    }
    expect(axisWordsOf(entry('G53'))).toBeNull();
    expect(codesWith((e) => e.group === 'offset')).toEqual(['G15']);
    expect(entry('G15').modal).toBe(true);
    // One block only, so it is in the group of G53 on a Fanuc control: in `offset`, Extents listed every
    // position after the first retract under G16.
    expect(entry('G16').group).toBe('nonmodal');
    expect(entry('G16').modal).toBeUndefined();
    expect(axisWordsOf(entry('G16'))).toBe('machine');
  });

  it('G68 ends the tilted system and G69 starts it', () => {
    expect([frameOf(entry('G68')), frameOf(entry('G69'))]).toEqual(['close', 'open']);
  });

  it('holds no meaning of the lathe file', () => {
    // The turrets.
    expect(lookupCode(db, 'G13')).toBeNull();
    expect(entry('G14').group).toBe('nonmodal');
    expect(codesWith((e) => e.group === 'turret' || e.group === 'lap')).toEqual([]);
    // LAP: G85 to G88 are boring and drilling cycles here.
    for (const code of ['G85', 'G86', 'G87', 'G88']) expect(entry(code).sets, code).toEqual({ cycle: 'start' });
    // G50 ends the scaling: it takes no S and shifts nothing.
    expect(entry('G50').params).toBeUndefined();
    expect(entry('G50').shift).toBeUndefined();
    expect(codesWith((e) => e.sets?.speedLimit !== undefined)).toEqual([]);
    // Constant cutting speed is G196 and G197; G96 and G97 have to do with coordinates.
    expect([entry('G96').sets, entry('G97').sets]).toEqual([undefined, undefined]);
    expect([entry('G196').sets?.speedUnit, entry('G197').sets?.speedUnit]).toEqual(['surface', 'rpm']);
    // G20 and G21 are no home position.
    expect([axisWordsOf(entry('G20')), axisWordsOf(entry('G21'))]).toEqual([null, null]);
    const latheLabels = new Map((lathe.codes as { code: string; label: string }[]).map((e) => [e.code, e.label]));
    for (const code of ['G20', 'G21', 'G22', 'G30', 'G31', 'G33', 'G50', 'G71', 'G73', 'G74', 'G76', 'G81', 'G82', 'G83', 'G84', 'G85', 'G96', 'G97']) {
      expect(entry(code).label, code).not.toBe(latheLabels.get(code));
    }
  });
});

describe('the cycles', () => {
  it('start a cycle, and none has a schema to write it out as plain moves', () => {
    expect(codesWith((e) => e.sets?.cycle === 'start').sort()).toEqual([...DRILLING, ...NAMED_CYCLES, ...PATTERNS, ...AREAS, ...THREADS].sort());
    expect(codesWith((e) => e.expand !== undefined)).toEqual([]);
    // Where the tool goes after a hole (11-123): no schema reads it, so only the commands do.
    expect(['M52', 'M53', 'M54'].map((c) => entry(c).sets)).toEqual([{ cycleReturn: 'limit' }, { cycleReturn: 'level' }, { cycleReturn: 'r-plane' }]);
    // M52 is for its block alone.
    expect(['M52', 'M53', 'M54'].map((c) => entry(c).modal)).toEqual([undefined, true, true]);
    expect(codesWith((e) => e.sets?.cycleReturn !== undefined)).toEqual(['M52', 'M53', 'M54']);
    expect(entry('G80').sets).toEqual({ cycle: 'cancel' });
    // One modal cycle after another, but a pattern only runs the cycle that is on.
    for (const code of DRILLING) expect(entry(code).modal, code).toBe(true);
    for (const code of [...PATTERNS, ...AREAS]) expect(entry(code).modal, code).toBeUndefined();
  });

  it('say of every word of a drilling cycle whether it is a height, so a shift can move the R level and leave the rest', () => {
    for (const code of DRILLING) {
      expect(param(code, 'R')?.position, `${code} R`).toBe('tool-axis');
      for (const p of entry(code).params ?? []) if (!/^[XYZR]$/.test(p.address)) expect(p.position, `${code} ${p.address}`).toBe('none');
    }
  });

  it('tapping keeps S and F together', () => {
    const taps = ['G74', 'G84', 'G272', 'G273', 'G274', 'G282', 'G283', 'G284'];
    expect(codesWith((e) => e.tapping === true).sort()).toEqual([...taps].sort());
    expect(codesWith((e) => e.pitchFeed === true).sort()).toEqual([...taps, 'G33', 'G178', 'G179'].sort());
    // Nobody read whether F is a pitch there, so it is asked about and not scaled.
    expect(codesWith((e) => e.pitchFeedAmbiguous === true)).toEqual(['G79']);
  });

  it('G71 is the height M53 goes back to, not a position the tool goes to and not a cycle', () => {
    expect(entry('G71').sets).toBeUndefined();
    expect(entry('G71').group).not.toBe('cycle');
    expect(axisWordsOf(entry('G71'))).toBe('data');
    expect(codesWith((e) => e.returnLevel === true)).toEqual(['G71']);
    expect(param('G71', 'Z')?.position).toBe('tool-axis');
    // The level of a cycle in another plane, which no command moves.
    for (const axis of ['X', 'Y']) expect(param('G71', axis)?.position, axis).toBe('other');
  });

  it('patterns and areas keep their words out of the path, and no word claims a position', () => {
    for (const code of [...PATTERNS, ...AREAS]) {
      expect(axisWordsOf(entry(code)), code).toBe('data');
      expect((entry(code).params ?? []).filter((p) => p.position !== undefined), code).toEqual([]);
    }
  });
});

describe('the modal groups the profile lists', () => {
  it('each holds modal entries', () => {
    for (const group of ['feedmode', 'distance', 'plane']) expect(codesWith((e) => e.group === group && e.modal === true).length, group).toBeGreaterThan(1);
    expect(['G17', 'G18', 'G19'].map((c) => entry(c).sets?.plane)).toEqual(['XY', 'ZX', 'YZ']);
    expect(['G90', 'G91'].map((c) => entry(c).sets?.distance)).toEqual(['absolute', 'incremental']);
    expect(['G94', 'G95'].map((c) => entry(c).sets?.feedUnit)).toEqual(['per-minute', 'per-rev']);
  });

  it('F and P of G4 are a time', () => {
    expect(entry('G4').fNotFeed).toBe(true);
    expect(['F', 'P'].map((a) => param('G4', a)?.unit)).toEqual(['dwell', 'dwell']);
  });
});

/** The entries that open and close the frame of a group. */
const frames = (group: string | undefined) => ({
  open: codesWith((e) => e.group === group && frameOf(e) === 'open'),
  close: codesWith((e) => e.group === group && frameOf(e) === 'close'),
});
/** A value no block writes, so a 0 is not read as "nothing changes". */
const NEVER = '999999';

/** The runs are the tests of the Rust crate (`tests/okuma_mill.rs`). */
describe('blocks the commands would have changed wrongly (second reading; each proven by a run)', () => {
  it('B1, B10: G15 H0 and G16 H0 select the machine system, and no other word does', () => {
    expect(codesWith((e) => e.params?.some((p) => p.machineValue !== undefined) === true)).toEqual(['G15', 'G16']);
    expect(['G15', 'G16'].map((c) => param(c, 'H')?.machineValue)).toEqual(['0', '0']);
    // G16 is for its block alone, and opens no frame that would stay open.
    expect([entry('G15').modal, entry('G16').modal, frameOf(entry('G16'))]).toEqual([true, undefined, null]);
    expect(entry('G143').group).not.toBe('nonmodal');
  });

  it('B2: M53 opens no frame, the level of G71 moves with the cycles', () => {
    expect(frames('cyclereturn')).toEqual({ open: [], close: [] });
  });

  it('B3: a cycle block with NOEX is refused up to G80, run: translate Z20 of G81 Z-10 R5 F100 NOEX', () => {
    const noex = entry('NOEX');
    expect([noex.group, frameOf(noex), noex.frameIdentity]).toEqual(['cycle', 'open', NEVER]);
    // Without one of these words (NOEX VC1=5) nothing opens.
    expect(noex.frameZeroWords).toEqual(['X', 'Y', 'Z', 'U', 'V', 'W', 'A', 'B', 'C', 'R']);
    expect(axisWordsOf(noex)).toBe('data');
  });

  it('B4: a drilling cycle opens no frame; the commands refuse a U, V or W in it', () => {
    for (const code of DRILLING) expect(frameOf(entry(code)), code).toBeNull();
    expect(frames('cycle').close).toEqual(['G80']);
  });

  it('B5: G60 never ends a drilling cycle, G0 to G3 not in the block that starts it', () => {
    expect(codesWith((e) => e.keepsCycle === 'always')).toEqual(['G60']);
    expect(codesWith((e) => e.keepsCycle === 'start-block')).toEqual(['G0', 'G1', 'G2', 'G3']);
  });

  it('B13: G147, G172 and G173 are refused up to the next motion code', () => {
    expect(frames('motion')).toEqual({ open: ['G147', 'G172', 'G173'], close: ['G0', 'G1', 'G2', 'G3', 'G33', 'G178', 'G179'] });
    expect([entry('G147').modal, axisWordsOf(entry('G147'))]).toEqual([true, 'machine']);
  });

  it('B6: the blocks after a hole pattern are left up to G80, run: address arithmetic Z+20 after BHC', () => {
    for (const code of PATTERNS) expect([entry(code).group, frameOf(entry(code)), entry(code).frameZeroWords], code).toEqual(['cycle', 'open', undefined]);
    // An area word starts nothing that G80 ends.
    for (const code of AREAS) expect(frameOf(entry(code)), code).toBeNull();
  });

  it('B8: after G30 the tool position is unknown on every axis, run: translate Z20 of a selection after G30 P1', () => {
    expect([entry('G30').wordsAreData, entry('G30').axisWords]).toEqual([true, undefined]);
  });

  it('B9: moves between a modal call and its end are refused, run: translate X5 of the selection under MODIN O100, G101 and CALIN', () => {
    const modin = entry('MODIN');
    expect([modin.modal, modin.wordsAreData, modin.call]).toEqual([true, true, true]);
    expect(param('MODIN', 'O')?.programNumber).toBe('plain');
    expect([entry('MODOUT').modal, entry('MODOUT').group]).toEqual([true, modin.group]);
    const macros = Array.from({ length: 10 }, (_, i) => `G${101 + i}`);
    expect(codesWith((e) => e.sets?.callAfterMoves === 'on')).toEqual([...macros, ...BUILDER_MODIN, ...SWITCH_MACROS, 'MODIN', 'CALIN']);
    expect(codesWith((e) => e.sets?.callAfterMoves === 'off')).toEqual(['G100', 'G300', 'MODOUT', 'CALOUT']);
    // A code ends the last call of its own group: G300 those of the builder, G100 those of the user.
    const groups = (codes: string[]) => [...new Set(codes.map((c) => entry(c).group))];
    expect(groups([...macros, 'G100'])).toEqual(['macro']);
    expect(groups([...BUILDER_MODIN, 'G300'])).toEqual(['builderMacro']);
    expect(groups(['MODIN', 'MODOUT', 'CALIN', 'CALOUT'])).toEqual(['subprogram']);
    expect([frames('macro'), frames('subprogram')]).toEqual([{ open: [], close: [] }, { open: [], close: [] }]);
  });

  it('5d-01: G301 to G399 call programs of the machine builder, and the entries say that nobody described them', () => {
    // 11-195, 05-176: G301 to G349 work like MODIN until G300, G350 to G399 like CALL. The table
    // (11-277) gives G336 and G337 to a circle cycle.
    for (const code of [...BUILDER_MODIN, ...BUILDER_CALL]) {
      const e = entry(code);
      expect([e.wordsAreData, e.call, e.ratesFor], code).toEqual([true, true, 'macro']);
      expect(e.modal === true, code).toBe(BUILDER_MODIN.includes(code));
      expect(e.params, code).toBeUndefined();
      expect(e.description, code).toContain('the control manual does not describe it');
      // The page asks for a block of its own for the M codes only.
      expect(e.alone, code).toBeUndefined();
    }
    expect(BUILDER_MODIN).toHaveLength(47);
    expect(BUILDER_CALL).toHaveLength(50);
    for (const code of ['G336', 'G337']) expect(entry(code).group, code).toBe('cycle');
    // Every address but G, M, N and O hands over a value: S, F and T too.
    expect(codesWith((e) => e.ratesFor === 'macro')).toEqual([...Array.from({ length: 20 }, (_, i) => `G${101 + i}`), ...BUILDER_MODIN, ...BUILDER_CALL, ...SWITCH_MACROS]);
  });

  it('5h-17: G501 to G580 count as running after every move, because the manual leaves the kind and the end open', () => {
    // 11-277 has one line for them: a macro that changes between MODIN and CALL, in a group of its own.
    // No page names a code that ends one, so no code of the file does: neither G100 nor G300 nor MODOUT.
    for (const code of SWITCH_MACROS) {
      const e = entry(code);
      expect([e.wordsAreData, e.call, e.ratesFor, e.modal, e.sets?.callAfterMoves], code).toEqual([true, true, 'macro', true, 'on']);
      expect([e.params, e.alone, e.review], code).toEqual([undefined, undefined, 'pending']);
      expect(e.description, code).toMatch(/run it once, like CALL, or after every following move, like MODIN/);
      expect(e.description, code).toContain('The control manual does not say which program');
    }
    expect(SWITCH_MACROS.at(-1)).toBe('G580');
    expect(codesWith((e) => e.group === entry('G501').group)).toEqual(SWITCH_MACROS);
  });

  it('B12: S is a position of the spindle from G297 to G296, and no speed', () => {
    expect(codesWith((e) => e.sets?.spindleWord !== undefined)).toEqual(['G296', 'G297']);
    expect(['G296', 'G297'].map((c) => entry(c).sets?.spindleWord)).toEqual(['speed', 'angle']);
    expect(['G296', 'G297'].map((c) => entry(c).modal)).toEqual([true, true]);
    expect(entry('G297').description).toContain('no speed until G296');
  });

  it('B13: threads nobody described are cycles without positions, run: translate X5 of G33, G178 and G179', () => {
    for (const code of THREADS) {
      expect(entry(code).sets, code).toEqual({ motion: 'feed', path: 'cycle', cycle: 'start' });
      expect(entry(code).params, code).toBeUndefined();
    }
  });

  it('B13: G175 to G174 and G431 to G430 are refused, run: translate X5 of X20 between them', () => {
    expect(frames('cylindrical')).toEqual({ open: ['G175'], close: ['G174'] });
    expect(frames(undefined)).toEqual({ open: ['G431'], close: ['G430'] });
  });

  it('B14: a G22 refuses a transform and is no macro call, run: translate and address arithmetic X5 with G22 X500 I-500', () => {
    expect([axisWordsOf(entry('G22')), entry('G22').wordsAreData]).toEqual(['data', undefined]);
    // Every word has to say it: one without it, and the block is left without a message.
    expect(entry('G22').params?.map((p) => p.address)).toEqual(['X', 'Y', 'Z', 'A', 'B', 'C', 'U', 'V', 'W', 'I', 'J', 'K', 'P', 'Q', 'R']);
    for (const p of entry('G22').params ?? []) expect(p.position, p.address).toBe('other');
  });

  it('B15: R of OMIT and RSTRT is a point number, run: address arithmetic R+2', () => {
    for (const code of ['OMIT', 'RSTRT']) expect(axisWordsOf(entry(code)), code).toBe('data');
  });
});

describe('what the pages say (second reading, sections B to E)', () => {
  const text = (code: string): string => entry(code).description ?? '';

  it('4: G87 goes back to the start point, the other cycles to the R level', () => {
    expect(text('G87')).toContain('goes back to the start point, not to the R level');
    for (const code of DRILLING.filter((c) => c !== 'G87')) expect(text(code), code).toContain('M54 returns to the R level');
  });

  it('5: Q around a rectangle is the stock at the sides, and FA and FB say which feed they are', () => {
    for (const code of ['RMILO', 'RMILI']) {
      expect(param(code, 'Q')?.label, code).toContain('Stock at the sides');
      expect(param(code, 'FA')?.label, code).toContain('down to the depth');
    }
    expect(text('RMILI')).toContain('5 mm');
    for (const code of ['PMIL', 'PMILR']) {
      expect(param(code, 'Q')?.label, code).toContain('Depth of each pass');
      expect(param(code, 'FA')?.label, code).toContain('1 mm above the last depth');
      expect(param(code, 'FB')?.label, code).toContain('going down into the material');
      expect(param(code, 'R')?.label, code).toContain('depth passes are counted from it');
    }
  });

  it('6: a second G11 keeps the axis words, not the turn', () => {
    expect(text('G11')).toContain('without P it turns nothing');
  });

  it('7, 8: G300, G143 and G256 stay on, each apart from the other codes that end alone and the user macros', () => {
    const groups = ['G143', 'G256', 'G300'].map((code) => entry(code).group);
    expect(['G143', 'G256', 'G300'].map((code) => entry(code).modal)).toEqual([true, true, true]);
    for (const group of groups) expect(['nonmodal', 'macro']).not.toContain(group);
  });

  it('9: the spindle, gear, tool and coolant M codes that stay on say so, and none replaces M3, M6 or M8', () => {
    for (const code of ['M19', 'M118', 'M119']) expect(entry(code).modal, code).toBe(true);
    for (const code of ['M40', 'M41', 'M42', 'M43', 'M62', 'M72', 'M150', 'M151', 'M152', 'M153']) {
      expect([entry(code).modal, entry(code).group], code).toEqual([true, undefined]);
    }
  });

  it('10: M152 and M153 are the third and the fourth axis', () => {
    expect([entry('M152').label, entry('M153').label]).toEqual(['Coolant group: third axis', 'Coolant group: fourth axis']);
  });

  it('11: how G0 moves depends on a setting', () => {
    expect(text('G0')).toContain('Depending on a setting');
  });

  it('12, 13: conflicts are the ones the pages name', () => {
    for (const code of AREAS) expect(entry(code).conflicts, code).toEqual(['cycle', 'radiusComp', 'code:G2', 'code:G3', 'code:MODIN']);
    expect(entry('G92').conflicts).toEqual(['radiusComp', 'frame:frame', 'frame:scaling']);
    expect(text('G92')).toContain('always absolute');
    expect(entry('G11').conflicts).toEqual(['frame:scaling', 'frame:copy']);
    expect(entry('G97').alone).toBeUndefined();
  });

  it('14: F of a drilling cycle may stand in an earlier block', () => {
    for (const code of DRILLING) {
      expect(param(code, 'F')?.required, code).toBeUndefined();
      expect([param(code, 'Z')?.required, param(code, 'R')?.required], code).toEqual([true, true]);
      expect(text(code), code).toContain('F may stand in an earlier block');
    }
  });

  it('C: sentences no page holds are gone', () => {
    for (const code of ['G74', 'G84']) {
      expect(text(code), code).not.toContain('F is the speed times the pitch');
      expect(text(code), code).toContain('feed per revolution times the speed');
    }
    expect(text('G196')).not.toContain('turning');
    for (const code of ['G169', 'G171']) expect(text(code), code).not.toMatch(/5-axis|mirror/);
  });

  it('D: the limits the pages set stand in the text', () => {
    expect(text('G71')).toMatch(/reset clears.*coordinate system changes/);
    expect(text('M52')).toMatch(/minus Z.*last point/);
    for (const code of ['G76', 'G87']) expect(param(code, 'Q')?.label, code).toContain('only when the machine is set to Z');
    expect(text('G16')).toContain('next move of every axis has to be absolute');
    for (const code of ['G57', 'G58', 'G59']) expect(text(code), code).toContain('Not possible on a rotary axis');
    expect(text('G22')).toContain('limits stored last');
    expect(text('G39')).toContain('has to allow G39');
    for (const code of ['COPY', 'COPYE']) {
      expect(text(code), code).toContain('must not be an arc');
      expect(param(code, 'Z'), code).toBeDefined();
    }
  });

  it('5h-06: the area, boring and call codes say where the tool ends and what the control refuses', () => {
    // 11-171 to 11-183: the sizes an alarm refuses, and the end beside the walls.
    expect(text('PMIL')).toMatch(/longer than the cutter diameter plus twice K plus 7 mm/);
    expect(text('PMILR')).toMatch(/longer than the cutter diameter plus twice K plus 5 mm/);
    for (const code of ['PMIL', 'PMILR']) expect(text(code), code).toMatch(/goes straight down into the material/);
    expect(text('RMILO')).toContain('does not move away from the wall');
    // 11-144 lists M52 for G87, 11-123 rules it out.
    expect(text('G87')).toContain('do not count on M52 here');
    // 11-190.
    for (const code of ['MODIN', 'MODOUT']) expect(text(code), code).toMatch(/in the same program/);
  });

  it('5h-06: the codes of the last table rows wait for a look at the page, and only those a mark describes are there', () => {
    // 11-277: the rows are broken; the numbers are matched by elimination.
    const NEW = ['G445', 'G453', 'G467', 'G469'];
    for (const code of NEW) expect(entry(code).verify, code).toBe(true);
    for (const code of NEW) {
      expect(entry(code), code).toMatchObject({ frame: 'open', frameUnread: true, wordsAreData: true });
      expect(entry(code).params, code).toBeUndefined();
    }
    // Chatter control and the highest speed: with an entry nothing would name them any more.
    // The end codes the same: the words beside one would stay without a line.
    for (const code of ['G442', 'G443', 'G444', 'G450', 'G452', 'G468']) expect(lookupCode(db, code), code).toBeNull();
  });

  it('E: no template default stops the control with an alarm', () => {
    const variable = (template: string, id: string) => {
      const found = db.templates?.find((x) => x.id === template)?.params?.find((v) => v.id === id);
      if (!found) throw new Error(`no ${template} ${id}`);
      return found as { default?: string | number; min?: number };
    };
    // The allowance has to be smaller than the finished height without its sign.
    expect(Math.abs(Number(variable('face-rectangle', 'k').default))).toBeLessThan(Math.abs(Number(variable('face-rectangle', 'z').default)));
    // 5h-06: the same for a pocket and a rim, and their sizes for a cutter of 12 and of 16 mm (11-161, 11-171 to 11-183).
    const size = (template: string, id: string) => Math.abs(Number(variable(template, id).default));
    for (const id of ['pocket', 'rim']) expect(size(id, 'k'), id).toBeLessThan(size(id, 'z'));
    expect(size('pocket', 'j') - 2 * (1 + size('pocket', 'k') + 6)).toBeGreaterThan(5);
    expect(size('rim', 'q')).toBeGreaterThanOrEqual(size('rim', 'k'));
    expect((8 + size('rim', 'q') + 5) * 2).toBeLessThan(size('rim', 'j'));
    expect(variable('rim', 'q').min).toBeGreaterThan(0);
    expect(variable('back-boring', 'q').min).toBeGreaterThan(0);
    // The cut of a back boring goes upwards.
    expect(Number(variable('back-boring', 'r').default)).toBeLessThan(Number(variable('back-boring', 'z').default));
    expect(variable('arc-radius', 'r').min).toBeGreaterThan(0);
    expect(variable('bolt-circle', 'k').min).toBe(1);
  });
});
