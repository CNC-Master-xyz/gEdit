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
const PATTERNS = ['LAA', 'GRDX', 'GRDY', 'DGRDX', 'DGRDY', 'SQRX', 'SQRY', 'BHC', 'ARC'];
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
    for (const code of ['M46', 'M47', 'M138', 'M139', 'M140', 'M141', 'M235', 'M236', 'M237', 'M238', 'M239', 'M326', 'M327', 'M181', 'M211', 'M254', 'M311', 'M396', 'G301', 'G350', 'G442', 'G501']) {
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
    expect(codesWith((e) => e.group === 'offset')).toEqual(['G15', 'G16']);
    expect(entry('G15').modal).toBe(true);
    // One block only, and H0 is the machine's own system.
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
    expect(codesWith((e) => e.sets?.cycle === 'start').sort()).toEqual([...DRILLING, ...NAMED_CYCLES, ...PATTERNS, ...AREAS].sort());
    expect(codesWith((e) => e.expand !== undefined)).toEqual([]);
    expect(codesWith((e) => e.sets?.cycleReturn !== undefined)).toEqual([]);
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

  it('G71 is a height to look after, not a position the tool goes to and not a cycle', () => {
    expect(entry('G71').sets).toBeUndefined();
    expect(entry('G71').group).not.toBe('cycle');
    expect(axisWordsOf(entry('G71'))).toBe('data');
    expect(param('G71', 'Z')?.position).toBe('other');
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
