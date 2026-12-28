// What the shipped Klartext database says about the entries B1 (package a7s) added from the
// TNC 640 manuals: the cycle manual (Zyklenprogrammierung, 10/2017: ch. 5 pocket, slot and
// stud cycles, ch. 7 SL cycles, §10.9 cycle 19) and the Klartext manual (10/2017: PLANE
// POINTS p. 606–607, the PLANE positioning p. 611, M128 p. 625, M140 p. 501, FK auxiliary
// points p. 330, FUNCTION TURNDATA SPIN p. 682–683).
//
// Three things here decide what a script does with a program:
//   - the parameter **order and names** of a cycle (a Klartext cycle is written one Q
//     parameter per line, in this order; a snippet writes them so);
//   - which parameters are labelled as **feeds** (Scale Feed lists them by their label,
//     `scale_feed.FEED_PARAM_LABEL`, so a mode or a factor must not say "feed");
//   - the `VC` cutting speed (`sets.speedUnit: 'surface'`), which Scale Speed reads.
// The R8 position roles are held by `positions.test.ts` and `tests/fixtures/codes/positions.json`.

import { describe, expect, it } from 'vitest';
import heidenhainJson from '$lib/data/codes/heidenhain.json';
import isoJson from '$lib/data/codes/heidenhain-iso.json';
import { loadCodeDb, type CodeDbProblem } from '$lib/core/codes/load';
import { lookupCode } from '$lib/core/codes/lookup';
import type { CodeEntry } from '$lib/core/codes/types';

const problems: CodeDbProblem[] = [];
const db = loadCodeDb(heidenhainJson, (p) => problems.push(p));
const isoDb = loadCodeDb(isoJson, () => {});
/** The entries as written, so members the loader does not read yet (`review`) are visible. */
const RAW = (heidenhainJson as { codes: (CodeEntry & { review?: string })[] }).codes;
const raw = (code: string) => RAW.find((e) => e.code === code);
const entry = (code: string) => lookupCode(db, code);
const order = (code: string) => entry(code)?.params?.map((p) => p.address);
/** The same test as `scale_feed.FEED_PARAM_LABEL`. */
const feeds = (code: string) => (entry(code)?.params ?? []).filter((p) => /\bfeed/i.test(p.label)).map((p) => p.address);

const CYCLES = ['14', '21', '22', '23', '24', '25', '251', '252', '253', '254', '256', '257'].map((n) => `CYCL DEF ${n}`);
const CHANGED = ['M128', 'M140', 'PLANE SPATIAL', 'PLANE PROJECTED', 'PLANE EULER', 'PLANE VECTOR', 'PLANE POINTS', 'PLANE RELATIV', 'PLANE AXIAL', 'PLANE RESET', 'CYCL DEF 19'];

describe('B1 (a7s): the Klartext entries from the TNC 640 manuals', () => {
  it('load without a problem, and every new or changed entry is marked for the owner\'s review', () => {
    expect(problems).toEqual([]);
    for (const code of [...CYCLES, 'VC', ...CHANGED]) {
      expect(raw(code), code).toBeDefined();
      expect(raw(code)?.review, code).toBe('pending');
      expect(entry(code)?.verify, code).toBeUndefined();
      expect(entry(code)?.description?.length ?? 0, code).toBeGreaterThan(0);
    }
  });

  it('ends the radius compensation with DEP and with the definition of a rotation (5b-24)', () => {
    // TNC 640 Klartext 892903-18 (2019), p. 148; cycle 10: TNC 640 cycles 892905-18 (2019), p. 235-236.
    for (const code of ['DEP LT', 'DEP LN', 'DEP CT', 'DEP LCT', 'DEP PLCT', 'CYCL DEF 10']) expect(entry(code)?.sets?.radiusComp, code).toBe('off');
    for (const code of ['APPR LT', 'APPR LN', 'APPR CT', 'APPR LCT']) expect(entry(code)?.sets?.radiusComp, code).toBeUndefined();
  });

  it('knows the F behind M103 as a percentage (5b-41; TNC 128 Klartext 819494-15, p. 158-159)', () => {
    expect(entry('M103')?.ownWords).toEqual(['F']);
    expect(entry('M103')?.params).toEqual([{ address: 'F', label: 'Percentage of the feed for downward moves', min: 0, max: 100, unit: 'count' }]);
    // M136 and M137 go on beside it.
    expect(entry('M103')?.group).toBeUndefined();
  });

  it('defines the call-active cycles and leaves cycle 14 acting where it stands', () => {
    // §7.2: cycle 14 CONTOUR is DEF-active; 21–25 and 251–257 run when they are called.
    for (const code of CYCLES.filter((c) => c !== 'CYCL DEF 14')) expect(entry(code)?.sets?.cycle, code).toBe('define');
    expect(entry('CYCL DEF 14')?.sets).toBeUndefined();
    expect(entry('CYCL DEF 14')?.group).toBe('cycle');
    expect(entry('CYCL DEF 14')?.params).toBeUndefined();
    // Cycle 20 CONTOUR DATA is DEF-active too and holds tool-axis positions (Q5, Q7): since
    // Wave Y (T093) address arithmetic and the transforms judge it (`blNcData.test.ts`).
    expect(entry('CYCL DEF 20')?.sets).toBeUndefined();
    expect(entry('CYCL DEF 20')?.group).toBe('cycle');
  });

  it('lists the Q parameters of each cycle in the order the control writes them', () => {
    expect(order('CYCL DEF 251')).toEqual([
      'Q215', 'Q218', 'Q219', 'Q220', 'Q368', 'Q224', 'Q367', 'Q207', 'Q351', 'Q201', 'Q202', 'Q369', 'Q206', 'Q338', 'Q200',
      'Q203', 'Q204', 'Q370', 'Q366', 'Q385', 'Q439',
    ]);
    expect(order('CYCL DEF 252')).toEqual([
      'Q215', 'Q223', 'Q368', 'Q207', 'Q351', 'Q201', 'Q202', 'Q369', 'Q206', 'Q338', 'Q200', 'Q203', 'Q204', 'Q370', 'Q366',
      'Q385', 'Q439',
    ]);
    expect(order('CYCL DEF 253')).toEqual([
      'Q215', 'Q218', 'Q219', 'Q368', 'Q374', 'Q367', 'Q207', 'Q351', 'Q201', 'Q202', 'Q369', 'Q206', 'Q338', 'Q200', 'Q203',
      'Q204', 'Q366', 'Q385', 'Q439',
    ]);
    expect(order('CYCL DEF 254')).toEqual([
      'Q215', 'Q219', 'Q368', 'Q375', 'Q367', 'Q216', 'Q217', 'Q376', 'Q248', 'Q378', 'Q377', 'Q207', 'Q351', 'Q201', 'Q202',
      'Q369', 'Q206', 'Q338', 'Q200', 'Q203', 'Q204', 'Q366', 'Q385', 'Q439',
    ]);
    expect(order('CYCL DEF 256')).toEqual([
      'Q218', 'Q424', 'Q219', 'Q425', 'Q220', 'Q368', 'Q224', 'Q367', 'Q207', 'Q351', 'Q201', 'Q202', 'Q206', 'Q200', 'Q203',
      'Q204', 'Q370', 'Q437', 'Q215', 'Q369', 'Q338', 'Q385',
    ]);
    expect(order('CYCL DEF 257')).toEqual([
      'Q223', 'Q222', 'Q368', 'Q207', 'Q351', 'Q201', 'Q202', 'Q206', 'Q200', 'Q203', 'Q204', 'Q370', 'Q376', 'Q215', 'Q369',
      'Q338', 'Q385',
    ]);
    // Wave Y (T096): the tool names QS13 and QS18, written instead of Q13 and Q18.
    expect(order('CYCL DEF 21')).toEqual(['Q10', 'Q11', 'Q13', 'QS13']);
    expect(order('CYCL DEF 22')).toEqual(['Q10', 'Q11', 'Q12', 'Q18', 'QS18', 'Q19', 'Q208', 'Q401', 'Q404']);
    expect(order('CYCL DEF 23')).toEqual(['Q11', 'Q12', 'Q208']);
    expect(order('CYCL DEF 24')).toEqual(['Q9', 'Q10', 'Q11', 'Q12', 'Q14', 'Q438', 'QS438']);
    expect(order('CYCL DEF 25')).toEqual(['Q1', 'Q3', 'Q5', 'Q7', 'Q10', 'Q11', 'Q12', 'Q15', 'Q18', 'QS18', 'Q446', 'Q447', 'Q448']);
  });

  it('labels as feeds exactly the parameters that are feeds', () => {
    // Q439 (what the feeds refer to) and Q401 (a percentage of the milling feed) are not feeds.
    expect(feeds('CYCL DEF 251')).toEqual(['Q207', 'Q206', 'Q385']);
    expect(feeds('CYCL DEF 252')).toEqual(['Q207', 'Q206', 'Q385']);
    expect(feeds('CYCL DEF 254')).toEqual(['Q207', 'Q206', 'Q385']);
    expect(feeds('CYCL DEF 257')).toEqual(['Q207', 'Q206', 'Q385']);
    expect(feeds('CYCL DEF 21')).toEqual(['Q11']);
    expect(feeds('CYCL DEF 22')).toEqual(['Q11', 'Q12', 'Q19', 'Q208']);
    expect(feeds('CYCL DEF 25')).toEqual(['Q11', 'Q12']);
    for (const code of CYCLES) {
      expect(entry(code)?.pitchFeed, code).toBeUndefined();
      expect(entry(code)?.tapping, code).toBeUndefined();
    }
  });

  it('writes every depth as a negative number into the material, as the 200-series cycles do', () => {
    for (const code of ['CYCL DEF 251', 'CYCL DEF 252', 'CYCL DEF 253', 'CYCL DEF 254', 'CYCL DEF 256', 'CYCL DEF 257']) {
      expect(entry(code)?.params?.find((p) => p.address === 'Q201')?.max, code).toBe(0);
    }
    expect(entry('CYCL DEF 25')?.params?.find((p) => p.address === 'Q1')?.max).toBe(0);
  });

  it('marks the cutting speed of FUNCTION TURNDATA SPIN for Scale Speed', () => {
    // `VC:120` is a colon word; Scale Speed takes it like Sinumerik SVC= (package A6).
    const vc = entry('VC');
    expect(vc?.sets).toEqual({ speedUnit: 'surface' });
    expect(vc?.modal).toBeUndefined();
    expect(/^[A-Z]+$/.test(vc?.code ?? '')).toBe(true);
    expect(db.addresses.VC?.label).toMatch(/cutting speed/i);
  });

  it('describes the nine point words of PLANE POINTS, and their free-contour use', () => {
    for (const n of [1, 2, 3]) {
      for (const axis of ['X', 'Y', 'Z']) {
        const address = db.addresses[`P${n}${axis}`];
        expect(address?.label, `P${n}${axis}`).toBe(`Point ${n}, ${axis} coordinate`);
        expect(address?.description, `P${n}${axis}`).toMatch(/PLANE POINTS/);
        // FK blocks are two-dimensional: only X and Y have a free-contour meaning.
        expect(/free-contour/.test(address?.description ?? ''), `P${n}${axis}`).toBe(axis !== 'Z');
      }
    }
  });

  it('gives the PLANE functions and cycle 19 a feed of their own', () => {
    for (const code of CHANGED.filter((c) => c.startsWith('PLANE '))) {
      expect(entry(code)?.params?.find((p) => p.address === 'F')?.label, code).toBe('Feed for the tilting move');
    }
    expect(entry('CYCL DEF 19')?.params?.find((p) => p.address === 'F')?.label).toMatch(/rotary axes/);
    expect(entry('M128')?.params?.find((p) => p.address === 'F')?.label).toMatch(/compensating moves/);
    expect(entry('M140')?.params?.find((p) => p.address === 'F')?.label).toMatch(/retract/);
  });
});

describe('B1 fix NC (NC-08): cycles 22 and 23, cycle 19', () => {
  it('leaves Q208 optional on cycles 22 and 23, never negative, and says it may be rapid', () => {
    for (const code of ['CYCL DEF 22', 'CYCL DEF 23']) {
      const q208 = entry(code)?.params?.find((p) => p.address === 'Q208');
      expect(q208?.required, code).toBeUndefined();
      expect(q208?.min, code).toBe(0);
      expect(q208?.label, code).toMatch(/FMAX: rapid/);
    }
  });

  it('describes ABST of cycle 19 as a clearance, no position', () => {
    const abst = entry('CYCL DEF 19')?.params?.find((p) => p.address === 'ABST');
    expect(abst?.label).toMatch(/clearance/i);
    expect(abst?.position).toBe('none');
  });
});

describe('control help: the cycles added from the TNC 640 cycle manual (892905-18, 2019)', () => {
  const ADDED = ['12', '13', '204', '225', '232', '241', '258', '263', '264', '265', '267'].map((n) => `CYCL DEF ${n}`);

  it('are marked for the review, and all but the spindle orientation are run by a call', () => {
    for (const code of ADDED) {
      expect(raw(code)?.review, code).toBe('pending');
      expect(entry(code)?.sets?.cycle, code).toBe(code === 'CYCL DEF 13' ? undefined : 'define');
      expect(entry(code)?.pitchFeed, code).toBeUndefined();
      expect(entry(code)?.tapping, code).toBeUndefined();
    }
  });

  it('list their Q parameters in the order the control writes them', () => {
    const thread = ['Q335', 'Q239', 'Q201'];
    expect(order('CYCL DEF 204')).toEqual(['Q200', 'Q249', 'Q250', 'Q251', 'Q252', 'Q253', 'Q254', 'Q255', 'Q203', 'Q204', 'Q214', 'Q336']);
    expect(order('CYCL DEF 225')).toEqual([
      'QS500', 'Q513', 'Q514', 'Q515', 'Q516', 'Q374', 'Q517', 'Q207', 'Q201', 'Q206', 'Q200', 'Q203', 'Q204', 'Q367', 'Q574',
    ]);
    expect(order('CYCL DEF 232')).toEqual([
      'Q389', 'Q225', 'Q226', 'Q227', 'Q386', 'Q218', 'Q219', 'Q202', 'Q369', 'Q370', 'Q207', 'Q385', 'Q253', 'Q200', 'Q357', 'Q204',
    ]);
    expect(order('CYCL DEF 241')).toEqual([
      'Q200', 'Q201', 'Q206', 'Q211', 'Q203', 'Q204', 'Q379', 'Q253', 'Q208', 'Q426', 'Q427', 'Q428', 'Q429', 'Q430', 'Q435', 'Q401',
      'Q202', 'Q212', 'Q205',
    ]);
    expect(order('CYCL DEF 258')).toEqual([
      'Q573', 'Q571', 'Q222', 'Q572', 'Q224', 'Q220', 'Q368', 'Q207', 'Q351', 'Q201', 'Q202', 'Q206', 'Q200', 'Q203', 'Q204', 'Q370',
      'Q215', 'Q369', 'Q338', 'Q385',
    ]);
    expect(order('CYCL DEF 263')).toEqual([
      ...thread, 'Q356', 'Q253', 'Q351', 'Q200', 'Q357', 'Q358', 'Q359', 'Q203', 'Q204', 'Q254', 'Q207', 'Q512',
    ]);
    expect(order('CYCL DEF 264')).toEqual([
      ...thread, 'Q356', 'Q253', 'Q351', 'Q202', 'Q258', 'Q257', 'Q256', 'Q358', 'Q359', 'Q200', 'Q203', 'Q204', 'Q206', 'Q207', 'Q512',
    ]);
    expect(order('CYCL DEF 265')).toEqual([...thread, 'Q253', 'Q358', 'Q359', 'Q360', 'Q200', 'Q203', 'Q204', 'Q254', 'Q207']);
    expect(order('CYCL DEF 267')).toEqual([
      ...thread, 'Q355', 'Q253', 'Q351', 'Q200', 'Q358', 'Q359', 'Q203', 'Q204', 'Q254', 'Q207', 'Q512',
    ]);
  });

  it('label as feeds exactly the feeds: not a speed, a percentage or a strategy', () => {
    expect(feeds('CYCL DEF 204')).toEqual(['Q253', 'Q254']);
    expect(feeds('CYCL DEF 225')).toEqual(['Q207', 'Q206']);
    expect(feeds('CYCL DEF 232')).toEqual(['Q207', 'Q385', 'Q253']);
    expect(feeds('CYCL DEF 241')).toEqual(['Q206', 'Q253', 'Q208']);
    expect(feeds('CYCL DEF 258')).toEqual(['Q207', 'Q206', 'Q385']);
    expect(feeds('CYCL DEF 264')).toEqual(['Q253', 'Q206', 'Q207', 'Q512']);
    for (const code of ADDED) {
      const marked = (entry(code)?.params ?? []).filter((p) => p.unit === 'feed').map((p) => p.address);
      expect(marked, code).toEqual(feeds(code));
    }
  });
});

describe('control help: the Klartext cycle templates', () => {
  const cycles = (db.templates ?? []).flatMap((t) => {
    const m = /CYCL DEF (\d{3}) /.exec(t.body);
    return m ? [{ t, code: `CYCL DEF ${m[1]}` }] : [];
  });

  /** Words of a newer or an optional part of the cycle that its template leaves to the control. */
  const NOT_WRITTEN: Record<string, string[]> = {
    'CYCL DEF 225': ['Q367', 'Q574'],
    'CYCL DEF 256': ['Q215', 'Q369', 'Q338', 'Q385'],
    'CYCL DEF 257': ['Q215', 'Q369', 'Q338', 'Q385'],
  };

  it('write every Q parameter the code database lists for the cycle, in its order, with ~ on every line but the last', () => {
    expect(cycles.length).toBeGreaterThanOrEqual(22);
    for (const { t, code } of cycles) {
      const lines = t.body.split('\n').filter((l) => !/M99|CYCL CALL/.test(l));
      // A last word that older controls do not know is a parameter that writes its whole line (`{{q439}}`).
      const words = lines.slice(1).map((l) => /^ {4}(?:(QS?\d+)=|\{\{(q\d+)\}\})/.exec(l)).map((m) => m?.[1] ?? m?.[2]?.toUpperCase());
      expect(words, t.id).toEqual(order(code)?.filter((address) => !(NOT_WRITTEN[code] ?? []).includes(address)));
      for (const address of NOT_WRITTEN[code] ?? []) expect(entry(code)?.params?.find((p) => p.address === address)?.required, `${code} ${address}`).toBeUndefined();
      expect(lines.map((l) => l.endsWith(' ~')), t.id).toEqual(lines.map((_, i) => i < lines.length - 1));
    }
  });

  it('refuse a positive depth, and leave the call to the patterns, which make it themselves', () => {
    for (const { t, code } of cycles) {
      const depth = t.params?.find((p) => p.id === 'q201');
      if (depth) expect(depth.max, t.id).toBe(0);
      expect(/M99|CYCL CALL/.test(t.body), t.id).toBe(entry(code)?.sets?.cycle === 'define');
    }
  });

  it('write TURN, never MOVE, into a tilt: MOVE needs a distance word of its own', () => {
    for (const id of ['tilt-plane', 'tilt-reset']) {
      const move = db.templates?.find((t) => t.id === id)?.params?.find((p) => p.id === 'move');
      expect(move?.choices?.map((c) => c.value), id).toEqual(['TURN MB MAX FMAX', 'TURN FMAX', 'STAY']);
    }
  });
});

describe('control help: the findings of the NC review', () => {
  const template = (id: string) => db.templates?.find((t) => t.id === id);
  const help = (id: string, param: string) => template(id)?.params?.find((p) => p.id === param)?.help ?? '';
  const word = (code: string, address: string) => entry(code)?.params?.find((p) => p.address === address);

  it('warn where a value the form takes can drive the tool wrong', () => {
    // Q386 above Q227 reverses cycle 233; the format has no check across two fields.
    expect(help('face-milling', 'q386')).toMatch(/lower than Q227.*rapid below the surface/);
    expect(help('face-milling', 'q227')).toMatch(/Q386 has to be lower/);
    // Q342=0 mills one helix only before the TNC 640.
    expect(help('bore-mill', 'q342')).toMatch(/iTNC 530.*one helix only.*must be drilled first/);
    // The tool moves clear away from its cutting edge, so the edge points the other way.
    expect(help('bore', 'q336')).toMatch(/opposite to the direction in Q214/);
    expect(help('thread-mill', 'q355')).toMatch(/single-row cutter needs 1/);
    expect(help('thread-mill', 'q201')).toMatch(/half a pitch/);
    expect(help('thread-mill', 'q239')).toMatch(/0 is not a pitch/);
    expect(help('face-milling', 'q367')).toMatch(/TNC 620 does not know Q367/);
    expect(template('face-milling')?.description).toMatch(/safe height first/);
  });

  it('say the rest of what the cycle or the control needs', () => {
    expect(template('bore')?.description).toMatch(/can leave a mark/);
    expect(help('bore', 'q214')).toMatch(/a rotation does/);
    expect(help('deep-drill', 'q253')).toMatch(/after a chip break/);
    expect(help('deep-drill', 'q205')).toMatch(/Q212 is not 0/);
    for (const id of ['rectangular-pocket', 'circular-pocket']) expect(help(id, 'q366'), id).toMatch(/helix also needs room/);
    expect(template('tilt-plane')?.description).toMatch(/first about X, then Y, then Z/);
    for (const id of ['pattern-circle', 'pattern-lines']) {
      expect(template(id)?.description, id).toMatch(/does not list cycles 233, 241 and 258/);
      expect(template(id)?.body, id).toContain(';TRAVEL HEIGHT');
    }
    expect(template('pattern-lines')?.description).toMatch(/Q367 must not be 0/);
    expect(template('repeat')?.description).toMatch(/infeed incrementally/);
    expect(template('subprogram')?.description).toMatch(/M30 or M2/);
    expect(help('subprogram-call', 'label')).toMatch(/LBL to run/);
    expect(help('slot', 'q219')).not.toMatch(/twice/);
    expect(help('tap-floating', 'q211')).not.toMatch(/jam/);
    for (const t of db.templates ?? []) {
      for (const p of t.params ?? []) expect(p.help ?? '', t.id).not.toMatch(/cannot hit/);
    }
  });

  it('refuse a positive countersink depth, and keep speeds and counts from being converted', () => {
    for (const code of ['CYCL DEF 263', 'CYCL DEF 264']) expect(word(code, 'Q356')?.max, code).toBe(0);
    for (const code of ['CYCL DEF 263', 'CYCL DEF 264', 'CYCL DEF 265', 'CYCL DEF 267']) {
      expect(word(code, 'Q358')?.max, code).toBe(0);
      expect(word(code, 'Q358')?.label, code).toMatch(/negative into the material/);
    }
    expect(word('CYCL DEF 241', 'Q427')?.unit).toBe('count');
    expect(word('CYCL DEF 241', 'Q428')?.unit).toBe('count');
    expect(word('CYCL DEF 262', 'Q355')?.unit).toBe('count');
    expect(word('CYCL DEF 267', 'Q355')?.unit).toBe('count');
  });

  it('give the code entries the meanings of the manual', () => {
    expect(word('CYCL DEF 262', 'Q355')?.label).toBe(word('CYCL DEF 267', 'Q355')?.label);
    expect(word('CYCL DEF 262', 'Q355')?.label).toMatch(/1 an unbroken helix from one end of the thread to the other/);
    expect(word('CYCL DEF 262', 'Q512')?.label).toBe('Feed for approaching the thread');
    expect(entry('CYCL DEF 232')?.description).toMatch(/Q227 must be higher than Q386/);
    // Neither label may say "feed": Scale Feed would then scale a strategy and a percentage.
    expect(word('CYCL DEF 232', 'Q389')?.label).toMatch(/at the edge of the face, at the rate of Q207/);
    expect(word('CYCL DEF 241', 'Q401')?.label).toMatch(/100 no change/);
    expect(word('CYCL DEF 258', 'Q368')?.label).toMatch(/may be negative/);
  });
});

// 5h-06: the facts are in the TNC 640 cycle manual 892905-18 (2019): p. 141-144 (209), 191-205
// (254, 256, 257), 294-304 (275, 276), 315-324 (271-274), 333-345 (27, 28, 29, 39), 382-387 (292), 406-420 (285-287),
// 446-568 (turning); the TNC 640 Klartext manual 892903-18, p. 147, 148 (APPR), 444-455 (TCPM).
describe('5h-06: the Klartext faults the manuals show', () => {
  const word = (code: string, address: string) => entry(code)?.params?.find((p) => p.address === address);

  it('Q256 of cycle 209 is a factor of the pitch, where 203 and 205 take a distance', () => {
    expect(word('CYCL DEF 209', 'Q256')?.label).toMatch(/factor of the pitch and not a distance/);
    expect(word('CYCL DEF 209', 'Q256')?.min).toBe(0);
    for (const code of ['CYCL DEF 203', 'CYCL DEF 205']) expect(word(code, 'Q256')?.label, code).toMatch(/distance/i);
    expect(entry('CYCL DEF 209')?.description).toMatch(/only if M3 or M4 was on before it; on an iTNC 530 it always stands still/);
  });

  it('the F of FUNCTION TCPM is a feed of its own, as the F of M128', () => {
    for (const code of ['FUNCTION TCPM', 'M128']) {
      expect(entry(code)?.ownWords, code).toEqual(['F']);
      expect(word(code, 'F')?.unit, code).toBe('feed');
      expect(word(code, 'F')?.label, code).toMatch(/compensating moves/);
    }
  });

  it('cycle 24 knows the coarse tool, and cycle 254 plunges back and forth with 1 or 2', () => {
    for (const address of ['Q438', 'QS438']) {
      expect(word('CYCL DEF 24', address)?.required, address).toBeUndefined();
      expect(word('CYCL DEF 24', address)?.position, address).toBe('none');
      expect(word('CYCL DEF 24', address)?.unit, address).toBe('count');
    }
    expect(word('CYCL DEF 254', 'Q366')?.label).toMatch(/1/);
  });

  it('the tolerance of cycle 32 is in the unit of the program', () => {
    expect(entry('CYCL DEF 32')?.description).toMatch(/millimetres or inches/);
  });

  it('an approach on a straight line or an arc says with which feed the way to it runs', () => {
    for (const code of ['APPR LT', 'APPR LN', 'APPR CT', 'APPR PLT', 'APPR PLN', 'APPR PCT']) {
      expect(entry(code)?.description, code).toMatch(/feed programmed last, and at rapid after FMAX/);
    }
  });
});

describe('5h-06: the cycles added from the manuals', () => {
  const NUMBERS = [
    810, 811, 812, 813, 814, 815, 820, 821, 822, 823, 824, 830, 831, 832, 840, 841, 842, 850, 851, 852, 860, 861, 862, 870, 871, 872, 880, 883,
  ];
  const TURNING = NUMBERS.map((n) => `CYCL DEF ${n}`);
  const WITH_WORDS: Record<string, string> = {
    'CYCL DEF 27': 'Q1 Q3 Q6 Q10 Q11 Q12 Q16 Q17',
    'CYCL DEF 28': 'Q1 Q3 Q6 Q10 Q11 Q12 Q16 Q17 Q20 Q21',
    'CYCL DEF 29': 'Q1 Q3 Q6 Q10 Q11 Q12 Q16 Q17 Q20',
    'CYCL DEF 39': 'Q1 Q3 Q6 Q10 Q11 Q12 Q16 Q17',
    'CYCL DEF 271': 'Q203 Q201 Q368 Q369 Q260 Q578 Q569',
    'CYCL DEF 272': 'Q202 Q370 Q207 Q568 Q253 Q200 Q438 QS438 Q577 Q351',
    'CYCL DEF 273': 'Q370 Q385 Q568 Q253 Q200 Q438 QS438',
    'CYCL DEF 274': 'Q338 Q385 Q253 Q200 Q14 Q438 QS438 Q351',
    'CYCL DEF 275': 'Q215 Q219 Q368 Q436 Q207 Q351 Q201 Q202 Q206 Q338 Q385 Q200 Q203 Q204 Q366 Q369 Q439',
    'CYCL DEF 276': 'Q1 Q3 Q7 Q10 Q11 Q12 Q15 Q18 QS18 Q446 Q447 Q448',
    'CYCL DEF 285': 'Q551 Q552 Q540 Q541 Q542 Q563 Q543 Q544',
    // 5h-31: 892905-18 p. 412-414, 418-420, 377, 386.
    'CYCL DEF 286': 'Q215 Q200 Q260 Q545 Q546 Q547 Q550 Q533 Q530 Q253 Q553 Q554 Q548 Q463 Q488 Q478 Q483 Q505 Q549',
    'CYCL DEF 287': 'Q240 Q584 Q585 Q200 Q260 Q545 Q546 Q547 Q550 Q533 Q530 Q253 Q586 Q587 Q588 Q589 Q580',
    'CYCL DEF 291': 'Q560 Q336 Q216 Q217 Q561',
    'CYCL DEF 292': 'Q560 Q336 Q546 Q529 Q221 Q441 Q449 Q491 Q357 Q445',
    // 5h-33: 670388-12 p. 264, 267-268.
    'CYCL DEF 230': 'Q225 Q226 Q227 Q218 Q219 Q240 Q206 Q207 Q209 Q200',
    'CYCL DEF 231': 'Q225 Q226 Q227 Q228 Q229 Q230 Q231 Q232 Q233 Q234 Q235 Q236 Q240 Q207',
  };
  const AT_ONCE = ['CYCL DEF 271', 'CYCL DEF 285'];

  it('list their words in the order the control writes them', () => {
    for (const [code, words] of Object.entries(WITH_WORDS)) expect(order(code)?.join(' '), code).toBe(words);
  });

  it('are marked for the review, and need a call unless the manual says that they act at once', () => {
    for (const code of [...Object.keys(WITH_WORDS), ...TURNING]) {
      expect(raw(code)?.review, code).toBe('pending');
      expect(entry(code)?.group, code).toBe('cycle');
      expect(entry(code)?.description?.length ?? 0, code).toBeGreaterThan(0);
      expect(entry(code)?.sets?.cycle, code).toBe(AT_ONCE.includes(code) ? undefined : 'define');
      expect(entry(code)?.actsAtDefinition, code).toBe(AT_ONCE.includes(code) ? true : undefined);
    }
  });

  it('the turning cycles have the words of the DIN/ISO file, and no command moves one of them (5h-33)', () => {
    const at = (code: string, role: string | undefined) => (entry(code)?.params ?? []).filter((p) => p.position === role).map((p) => p.address);
    // 892905-18 p. 470-571: the contour of these comes from cycle 14 or SEL CONTOUR, so nothing is reviewed.
    const CONTOUR = [810, 815, 820, 830, 840, 850, 860, 870, 883];
    for (const n of NUMBERS) {
      const code = `CYCL DEF ${n}`;
      const iso = lookupCode(isoDb, `G${n}`);
      expect(order(code), code).toEqual(iso?.params?.map((p) => p.address));
      expect(entry(code)?.label, code).toBe(iso?.label);
      expect(entry(code)?.description, code).not.toMatch(/no help for its words|G37|%:CNT/);
      if (CONTOUR.includes(n)) {
        expect(entry(code)?.description, code).toContain('comes from cycle 14 or SEL CONTOUR');
        expect(at(code, undefined), code).toEqual(order(code));
        continue;
      }
      // The start and the end of the contour are absolute, X as a diameter: the block is left as written.
      expect(at(code, undefined), code).toEqual([]);
      expect(at(code, 'tool-axis'), code).toEqual([]);
      const ends = n === 880 ? ['Q260', 'Q551', 'Q552'] : ['Q491', 'Q492', 'Q493', 'Q494'].filter((a) => order(code)?.includes(a));
      expect(at(code, 'other'), code).toEqual(ends);
      expect(ends.length, code).toBeGreaterThan(1);
    }
  });

  it('the threads of 830 to 832 follow their pitch, and the rate in percent is no feed (892905-18 p. 556-567)', () => {
    expect(TURNING.filter((code) => entry(code)?.pitchFeed)).toEqual(['CYCL DEF 830', 'CYCL DEF 831', 'CYCL DEF 832']);
    expect(TURNING.filter((code) => entry(code)?.tapping)).toEqual([]);
    for (const n of [860, 861, 862, 870, 871, 872]) {
      const rate = entry(`CYCL DEF ${n}`)?.params?.find((p) => p.address === 'Q511');
      expect([rate?.unit, rate?.decimals, rate?.min, rate?.max], `${n}`).toEqual(['count', true, 0.001, 150]);
      expect(rate?.label, `${n}`).toMatch(/^Rate in percent/);
    }
    for (const code of TURNING) expect((entry(code)?.params ?? []).filter((p) => p.unit === 'feed').map((p) => p.address), code).toEqual(feeds(code));
  });

  it('the two gear cycles say that the rotary axes stay tilted after a helical gear', () => {
    for (const n of [286, 287]) expect(entry(`CYCL DEF ${n}`)?.description, `${n}`).toMatch(/helical gear the rotary axes stay tilted/);
  });

  it('a contour read elsewhere, or wrapped on a cylinder, has no reviewed position', () => {
    for (const code of Object.keys(WITH_WORDS).filter((c) => ![...AT_ONCE, 'CYCL DEF 286', 'CYCL DEF 287', 'CYCL DEF 291', 'CYCL DEF 230', 'CYCL DEF 231'].includes(c))) {
      expect(entry(code)?.params?.filter((p) => p.position !== undefined).map((p) => p.address), code).toEqual([]);
    }
  });

  it('cycle 271 holds the levels of the OCM cycles, and 285 the ends of the gear the two gear cycles read', () => {
    const at = (code: string, role: string) => entry(code)?.params?.filter((p) => p.position === role).map((p) => p.address);
    expect(at('CYCL DEF 271', 'tool-axis')).toEqual(['Q203', 'Q260']);
    expect(entry('CYCL DEF 271')?.usedBy).toEqual(['CYCL DEF 272', 'CYCL DEF 273', 'CYCL DEF 274']);
    expect(at('CYCL DEF 285', 'other')).toEqual(['Q551', 'Q552']);
    expect(entry('CYCL DEF 285')?.usedBy).toEqual(['CYCL DEF 286', 'CYCL DEF 287']);
  });

  it('the gear cycles and the coupling hold absolute positions no shift may move alone (5h-31)', () => {
    const at = (code: string, role: string) => entry(code)?.params?.filter((p) => p.position === role).map((p) => p.address);
    for (const n of [286, 287]) expect(at(`CYCL DEF ${n}`, 'other'), `${n}`).toEqual(['Q260']);
    expect(at('CYCL DEF 291', 'other')).toEqual(['Q216', 'Q217']);
    // The rest is reviewed, so the reports name the reason and not a word nobody has read.
    for (const n of [286, 287, 291]) expect(entry(`CYCL DEF ${n}`)?.params?.filter((p) => p.position === undefined), `${n}`).toEqual([]);
  });

  it('the older face milling cycles hold a start of their own, so the commands leave them (5h-33)', () => {
    const at = (code: string, role: string) => entry(code)?.params?.filter((p) => p.position === role).map((p) => p.address);
    expect(at('CYCL DEF 230', 'other')).toEqual(['Q225', 'Q226']);
    expect(at('CYCL DEF 230', 'tool-axis')).toEqual(['Q227']);
    expect(at('CYCL DEF 231', 'other')).toEqual(['Q225', 'Q226', 'Q228', 'Q229', 'Q231', 'Q232', 'Q234', 'Q235']);
    expect(at('CYCL DEF 231', 'tool-axis')).toEqual(['Q227', 'Q230', 'Q233', 'Q236']);
    for (const n of [230, 231]) {
      expect(entry(`CYCL DEF ${n}`)?.params?.filter((p) => p.position === undefined), `${n}`).toEqual([]);
      expect(order(`CYCL DEF ${n}`), `${n}`).toEqual(lookupCode(isoDb, `G${n}`)?.params?.map((p) => p.address));
    }
  });

  it('cycle 30 is written in numbered sub-blocks and has no list of words (670388-12 p. 261-262)', () => {
    const cycle = entry('CYCL DEF 30');
    expect(cycle).toMatchObject({ group: 'cycle', sets: { cycle: 'define' } });
    expect(raw('CYCL DEF 30')?.review).toBe('pending');
    expect(cycle?.params).toBeUndefined();
    // Marked as values, X, Y and Z of 30.2 and 30.3 would leave Time quieter than for an unknown cycle.
    expect(cycle?.axisWords).toBeUndefined();
    for (const block of ['30.1', '30.2', '30.3', '30.4', '30.5', '30.6']) expect(cycle?.description).toContain(block);
  });

  it('takes the distance between two areas of cycle 276 up to 999.9999 (892905-18 p. 300-304)', () => {
    expect(entry('CYCL DEF 276')?.params?.find((p) => p.address === 'Q447')?.max).toBe(999.9999);
  });

  it('the feeds of the gear cycles say in which unit they count (892905-18 p. 412-414, 418-420)', () => {
    const label = (code: string, address: string) => entry(code)?.params?.find((p) => p.address === address)?.label;
    for (const address of ['Q488', 'Q478', 'Q505']) expect(label('CYCL DEF 286', address), address).toMatch(/always per turn/);
    for (const address of ['Q588', 'Q589']) expect(label('CYCL DEF 287', address), address).toMatch(/always per turn/);
    for (const n of [286, 287]) expect(label(`CYCL DEF ${n}`, 'Q253'), `${n}`).toMatch(/in mm\/min/);
  });

  it('name their feeds, so Scale Feed finds them, and nothing else as a feed', () => {
    const FEEDS: Record<string, string> = {
      'CYCL DEF 27': 'Q11 Q12', 'CYCL DEF 28': 'Q11 Q12', 'CYCL DEF 29': 'Q11 Q12', 'CYCL DEF 39': 'Q11 Q12', 'CYCL DEF 271': '',
      'CYCL DEF 272': 'Q207 Q253', 'CYCL DEF 273': 'Q385 Q253', 'CYCL DEF 274': 'Q385 Q253', 'CYCL DEF 275': 'Q207 Q206 Q385',
      'CYCL DEF 276': 'Q11 Q12', 'CYCL DEF 285': '',
      'CYCL DEF 286': 'Q253 Q488 Q478 Q505', 'CYCL DEF 287': 'Q253 Q588 Q589', 'CYCL DEF 291': '', 'CYCL DEF 292': 'Q449',
      'CYCL DEF 230': 'Q206 Q207 Q209', 'CYCL DEF 231': 'Q207',
    };
    for (const [code, expected] of Object.entries(FEEDS)) {
      expect(feeds(code).join(' '), code).toBe(expected);
      expect((entry(code)?.params ?? []).filter((p) => p.unit === 'feed').map((p) => p.address), code).toEqual(feeds(code));
    }
  });

  it('what no mark can describe stays unknown, so that the commands go on refusing it', () => {
    // 270, 239: they act at once and hold no position, so Translate, Rotate and Mirror would pass
    // them, though 270 names the side of the contour and 239 moves axes. 238: the machine builder's
    // program. 800, 801, 892: they set the turning up.
    for (const n of [238, 239, 270, 800, 801, 892]) expect(raw(`CYCL DEF ${n}`), `${n}`).toBeUndefined();
  });

  it('a probing cycle nobody could read a page of has no entry (5h-34)', () => {
    // 482 and the rest of the 4xx are there; a number of the machine builder is not.
    for (const code of ['TCH PROBE', 'TCH PROBE 499', 'TCH PROBE 5']) expect(entry(code), code).toBeNull();
  });
});

describe('the probing cycles (5h-34)', () => {
  const probes = RAW.filter((e) => e.code.startsWith('TCH PROBE '));
  const number = (e: { code: string }) => Number(e.code.split(' ').at(-1));
  const iso = (isoJson as { codes: (CodeEntry & { review?: string })[] }).codes.filter((e) => /^G(4\d\d|14\d\d|60[01])$/.test(e.code));

  it('has the cycles of DIN/ISO under their number, and the old ones of the TNC 640 and the iTNC 530', () => {
    const old = probes.filter((e) => number(e) < 400).map(number);
    // TNC 640 cycles 892905-18 p. 736-783, 878-891; 2 and 9: iTNC 530 cycles 670388-12 p. 461-462.
    expect(old).toEqual([0, 1, 2, 3, 4, 9, 30, 31, 32, 33]);
    expect(probes.filter((e) => number(e) >= 400).map(number)).toEqual(iso.map((e) => Number(e.code.slice(1))).sort((a, b) => a - b));
    for (const n of [2, 9]) expect(entry(`TCH PROBE ${n}`)?.description, `${n}`).toContain('Described for the iTNC 530.');
  });

  it('says that its positions are not read, on every one but 441, which only sets how the probe moves', () => {
    // 892905-18 p. 789; 340590-11 p. 231: 441 moves nothing.
    for (const e of probes) {
      expect(e.effectUnread, e.code).toBe(e.code === 'TCH PROBE 441' ? undefined : true);
      expect([e.group, e.actsAtDefinition, e.review], e.code).toEqual(['cycle', true, 'pending']);
      expect(e.sets, e.code).toBeUndefined();
      expect(e.positions, e.code).toBeUndefined();
    }
  });

  it('has the words of the DIN/ISO cycle, in Klartext', () => {
    for (const e of probes) {
      const twin = iso.find((other) => other.code === `G${number(e)}`);
      if (twin) {
        expect(e.label, e.code).toBe(twin.label);
        const words = (of: CodeEntry) => (of.params ?? []).map(({ label: _, ...rest }) => rest);
        expect(words(e), e.code).toEqual(words(twin));
      }
      for (const text of [e.description ?? '', ...(e.params ?? []).map((p) => p.label)]) expect(text, e.code).not.toMatch(/\bG\d/);
    }
    // 892905-18 p. 648: cycles 7, 8, 10, 11 and 26 have to be off.
    expect(entry('TCH PROBE 410')?.description).toContain('cycles 7, 8, 11 and 26 have to be off');
    expect(entry('TCH PROBE 420')?.description).toContain('cycles 7, 8, 10, 11 and 26 have to be off');
    expect(entry('TCH PROBE 410')?.description).toContain('needs cycle 247, a line of the datum table cycle 7');
  });
});
