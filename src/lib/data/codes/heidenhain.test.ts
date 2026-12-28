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
import { loadCodeDb, type CodeDbProblem } from '$lib/core/codes/load';
import { lookupCode } from '$lib/core/codes/lookup';
import type { CodeEntry } from '$lib/core/codes/types';

const problems: CodeDbProblem[] = [];
const db = loadCodeDb(heidenhainJson, (p) => problems.push(p));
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
    expect(order('CYCL DEF 24')).toEqual(['Q9', 'Q10', 'Q11', 'Q12', 'Q14']);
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

  it('write every Q parameter the code database lists for the cycle, in its order, with ~ on every line but the last', () => {
    expect(cycles.length).toBeGreaterThanOrEqual(16);
    for (const { t, code } of cycles) {
      const lines = t.body.split('\n').filter((l) => !l.includes('M99'));
      expect(lines.slice(1).map((l) => /^ {4}(Q\d+)=/.exec(l)?.[1]), t.id).toEqual(order(code));
      expect(lines.map((l) => l.endsWith(' ~')), t.id).toEqual(lines.map((_, i) => i < lines.length - 1));
    }
  });

  it('refuse a positive depth, and leave the call to the patterns, which make it themselves', () => {
    for (const { t, code } of cycles) {
      const depth = t.params?.find((p) => p.id === 'q201');
      if (depth) expect(depth.max, t.id).toBe(0);
      expect(t.body.includes('M99'), t.id).toBe(entry(code)?.sets?.cycle === 'define');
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
