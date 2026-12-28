// What the shipped code databases say about absolute positions in cycle parameters (plan
// §6 M10 P10 item 1, roadmap R8 accepted 2026-10-01, §7.2 `CodeParam.position`, §7.16 #106;
// gate G10). Written by the M10 prelude.
//
// Address arithmetic (WP10.4) shifts a program on the tool axis. The axis words move by the
// ordinary rule; a cycle parameter moves only where the database gives it the role
// `'tool-axis'` (an absolute coordinate on the tool axis), and a cycle that holds any
// absolute position the role does not cover is refused and listed, never shifted in part.
// A role that goes missing would leave a hole depth where it was while the rest of the
// program moves — a scrapped part — so the roles are a golden, held in both directions:
//
//   - `tests/fixtures/codes/positions.json` lists every entry with a role, its parameters
//     in order and the role each declares (`null`: not reviewed). The shipped files have to
//     equal it; the crate's `tests/code_goldens.rs` holds `position_of` to it.
//   - the decisions that are not obvious from a list are sentences below.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { lookupCode, positionOf } from '$lib/core/codes/lookup';
import { resolveCodeDbs } from '$lib/core/codes/resolve';
import type { CodeDb, CodeEntry, CodeParam } from '$lib/core/codes/types';
import { FIXTURES_DIR } from '../../../../tests/unit/helpers/fixtures';
import { databasesWithoutPositions } from '../../../../tests/unit/helpers/positionsUnread';

type Role = ReturnType<typeof positionOf>;
interface Row {
  code: string;
  params: [string, Role][];
}

const GOLDEN = JSON.parse(readFileSync(join(FIXTURES_DIR, 'codes', 'positions.json'), 'utf8')) as {
  databases: Record<string, Row[]>;
};
const OWN = BUILTIN_CODE_DB_JSON as Record<string, { codes: CodeEntry[] }>;
const LOADED: Record<string, CodeDb> = resolveCodeDbs(BUILTIN_CODE_DB_JSON);
const DIALECTS = Object.keys(OWN);

const rowsOf = (dialect: string): Row[] =>
  OWN[dialect].codes
    .filter((e) => (e.params ?? []).some((p) => p.position !== undefined))
    .map((e) => ({ code: e.code, params: (e.params ?? []).map((p): [string, Role] => [p.address, p.position ?? null]) }));

const loaded = (dialect: string, code: string): CodeEntry => {
  const entry = lookupCode(LOADED[dialect], code);
  if (!entry) throw new Error(`no entry ${code} in ${dialect}`);
  return entry;
};
const rolesOf = (dialect: string, code: string): Record<string, Role> =>
  Object.fromEntries((loaded(dialect, code).params ?? []).map((p: CodeParam) => [p.address, positionOf(p)]));
const withRole = (dialect: string, role: Role): string[] =>
  rowsOf(dialect).flatMap((row) => row.params.filter(([, r]) => r === role).map(([a]) => `${row.code} ${a}`));

describe('the owner\'s answers of 2026-10-08 on Klartext M functions (M9-4, M98)', () => {
  const heidenhain = resolveCodeDbs(BUILTIN_CODE_DB_JSON).heidenhain;
  it('describes M89 as the modal cycle call it is, without a verify mark', () => {
    const m89 = lookupCode(heidenhain, 'M89');
    expect(m89?.verify).toBeUndefined();
    expect(m89?.sets?.cycle).toBe('call-modal');
    expect(m89?.description).toMatch(/every positioning block/);
    expect(m89?.description).not.toMatch(/machine parameter/);
  });

  it('knows M98, the complete machining of open contour corners, for its own block only', () => {
    const m98 = lookupCode(heidenhain, 'M98');
    expect(m98?.label).toMatch(/open contour corners/i);
    expect(m98?.modal).toBeUndefined();
    expect(m98?.verify).toBeUndefined();
    expect(m98?.description).toMatch(/only for the block it is written in/);
  });
});

describe('the R8 roles of the shipped databases', () => {
  it('has one list per database file', () => {
    expect(Object.keys(GOLDEN.databases).sort()).toEqual([...DIALECTS].sort());
  });

  it.each(DIALECTS)('%s declares exactly the roles the golden lists, in file order', (dialect) => {
    expect(rowsOf(dialect)).toEqual(GOLDEN.databases[dialect]);
  });

  // D7.4: address arithmetic and the shifts refuse a DIN/ISO program as a whole, so its cycles have no
  // roles. When its positions are read, its profile drops `syntax.positionsUnread` and this fails:
  // then the roles have to be written (Klartext has them for the same cycles).
  it('leaves DIN/ISO and Fagor without roles only while their profiles say that its positions are not read', () => {
    expect(databasesWithoutPositions()).toEqual(['heidenhain-iso', 'fagor-8065']);
    expect(rowsOf('heidenhain-iso')).toEqual([]);
    expect(rowsOf('fagor-8065')).toEqual([]);
  });

  it.each(DIALECTS)('%s: the reader gives the roles the golden lists, through the loader', (dialect) => {
    for (const row of GOLDEN.databases[dialect]) {
      // A two-block cycle may declare an address once per block (`U` of G71); the roles agree
      // between the two (the loader holds them to it), so the reader answers once per address.
      expect(Object.entries(rolesOf(dialect, row.code)), `${dialect} ${row.code}`).toEqual(Object.entries(Object.fromEntries(row.params)));
    }
  });
});

describe('what the roles decide (the reasons are in the G10 table, plan §8.7)', () => {
  it('Fanuc mill: R is the one tool-axis position of every drilling cycle, and the axis words carry no role', () => {
    // X, Y and Z are axis words and move as axis words; under G91 the whole block is
    // incremental and address arithmetic skips it, so R is absolute wherever it is judged.
    const drilling = ['G73', 'G74', 'G76', 'G81', 'G82', 'G83', 'G84', 'G84.2', 'G84.3', 'G85', 'G86', 'G87', 'G88', 'G89'];
    // The way of waiting of G4.1 and the spindle speed check G26: modes, distances to go, times and
    // percentages, no positions. The lathes inherit both.
    // 5h-06: the codes whose words are not the place the tool ends at.
    const NEW = ['G2.1', 'G3.1', 'G2.2', 'G3.2', 'G2.3', 'G3.3', 'G2.4', 'G3.4', 'G27', 'G37', 'G45', 'G46', 'G47', 'G48', 'G60', 'G75', 'G77', 'G78', 'G79', 'G81.1'];
    expect(GOLDEN.databases.fanuc.map((row) => row.code).filter((code) => !NEW.includes(code))).toEqual(['G4.1', 'G26', ...drilling]);
    for (const code of NEW) expect(withRole('fanuc', 'other').some((name) => name.startsWith(`${code} `)), code).toBe(true);
    expect(withRole('fanuc', 'tool-axis')).toEqual(drilling.map((code) => `${code} R`));
    for (const row of GOLDEN.databases.fanuc.filter((r) => [...drilling, 'G4.1', 'G26'].includes(r.code))) {
      for (const [address, role] of row.params) {
        expect(role, `${row.code} ${address}`).toBe(['X', 'Y', 'Z'].includes(address) ? null : role ?? 'missing');
      }
    }
  });

  it('Fanuc lathe: G70 to G76, the drilling cycles G83 to G89 and the start angle of a threading pass', () => {
    // P4a integration (§7 #305): the multiple repetitive cycles G70 to G76 are reviewed from
    // the lathe manual — depths, retracts, allowances, block numbers, counts and feeds, no
    // positions; their X and Z are axis words. Manual-check fix D5-8 (owner 2026-10-25): the
    // drilling cycles G83 to G89 too. Their hole bottom (Z, X for G87 to G89) is an axis word
    // and moves with a shift; R is incremental in G-code system A (`'none'`; NC-9: in the standard
    // drilling format, the Series 15 format can make it absolute), and follows
    // G90/G91 in system B, where gEdit cannot tell which (`'other'`: a shift refuses the cycle).
    // D5-9: the start-angle shift Q of the threading passes G92 and G78 is no position. Okuma:
    // NC-6, only the phase shift C of the fixed thread cycles G31 to G33 (an angle, no
    // position, so the path does not read it as a C-axis move); nobody reviewed the rest.
    const repetitive = ['G70', 'G71', 'G72', 'G73', 'G74', 'G75', 'G76'];
    const drilling = ['G83', 'G83.5', 'G83.6', 'G84', 'G85', 'G87', 'G87.5', 'G87.6', 'G88', 'G89'];
    const threads = ['G78', 'G92'];
    // 5h-06: the start angle Q of a single stroke (G32, system B G33) and of the thread G36 can be;
    // the hole angle C is a position of the C axis, the clamp code M, the way back ,D and the peck
    // Q of a tap are none.
    const strokes = ['G32', 'G36'];
    // The polygon ratio, and from the mill file the way of waiting of G4.1 and the spindle speed
    // check G26: times, percentages and ratios, no positions.
    // 5h-06, from the mill file: the words of the curves.
    const plain = ['G4.1', 'G26', 'G51.2', 'G2.2', 'G3.2', 'G2.3', 'G3.3', 'G2.4', 'G3.4'];
    expect(GOLDEN.databases['fanuc-lathe'].map((row) => row.code)).toEqual([...strokes, 'G51.2', ...repetitive, 'G78', ...drilling, 'G92']);
    expect(GOLDEN.databases['fanuc-lathe-b'].map((row) => row.code)).toEqual(['G33', 'G78', ...drilling]);
    for (const dialect of ['fanuc-lathe', 'fanuc-lathe-b']) {
      for (const row of GOLDEN.databases[dialect]) {
        for (const [address, role] of row.params) {
          let wanted: Role = ['X', 'Z', 'U', 'W', 'C'].includes(address) ? null : 'none';
          if ([...threads, ...strokes, 'G33'].includes(row.code)) wanted = address === 'Q' ? 'none' : null;
          if (drilling.includes(row.code) && address === 'R') wanted = dialect === 'fanuc-lathe' ? 'none' : 'other';
          expect(role, `${dialect} ${row.code} ${address}`).toBe(wanted);
        }
      }
    }
    const okumaThreads = ['G31', 'G32', 'G33'];
    expect(GOLDEN.databases.okuma.map((row) => row.code)).toEqual(okumaThreads);
    for (const row of GOLDEN.databases.okuma) {
      for (const [address, role] of row.params) expect(role, `okuma ${row.code} ${address}`).toBe(address === 'C' ? 'none' : null);
    }
    const inherited = (dialect: string) =>
      LOADED[dialect].codes.filter((e) => (e.params ?? []).some((p) => positionOf(p) !== null)).map((e) => e.code).sort();
    expect(inherited('fanuc-lathe')).toEqual([...plain, ...strokes, ...repetitive, ...drilling, ...threads].sort());
    expect(inherited('fanuc-lathe-b')).toEqual([...plain, ...strokes, 'G33', ...repetitive, ...drilling, 'G78'].sort());
    expect(inherited('okuma')).toEqual(okumaThreads);
  });

  it('Klartext: Q203 is the one tool-axis position, every depth and clearance is measured from it', () => {
    // P10 added 202 (boring), 208 (bore milling) and 262 (thread milling), §7.16 #110. B1 (a7s)
    // added the pocket, slot and stud cycles 251–254, 256 and 257 (TNC 640 cycle manual
    // 10/2017, ch. 5) and the SL cycles 21–25 (ch. 7): cycle 25 names its surface Q5 and its
    // clearance height Q7 (both absolute); 21–24 take theirs from cycle 20, which stays out.
    // Wave Y: the pattern calls 220 and 221 (T094), the face milling cycle 233 (Q227 start,
    // Q386 end level; T095) and the DEF-active cycle 20 (Q5 surface, Q7 clearance height;
    // T093), TNC 640 cycle manual 2019, §6.9, §8.2-8.3, §9.4.
    // Control help: 204, 241, 258, 263 to 265 and 267 like their siblings; 232 like 233, with
    // its start point Q225, Q226 as in 221; 225 (engraving) with Q203. TNC 640 cycle manual 2019.
    const cycles = [
      '200', '201', '202', '203', '204', '205', '206', '207', '208', '209', '240', '241', '262', '263', '264', '265', '267', '251',
      '252', '253', '254', '256', '257', '258',
    ];
    expect(withRole('heidenhain', 'tool-axis')).toEqual([
      ...cycles.map((n) => `CYCL DEF ${n} Q203`),
      'CYCL DEF 220 Q203',
      'CYCL DEF 221 Q203',
      'CYCL DEF 224 Q203',
      'CYCL DEF 232 Q227',
      'CYCL DEF 232 Q386',
      'CYCL DEF 233 Q227',
      'CYCL DEF 233 Q386',
      // 5h-33: 670388-12 p. 264, 267. Their start points in the plane are `other`, so no command moves these.
      'CYCL DEF 230 Q227',
      'CYCL DEF 231 Q227',
      'CYCL DEF 231 Q230',
      'CYCL DEF 231 Q233',
      'CYCL DEF 231 Q236',
      'CYCL DEF 225 Q203',
      'CYCL DEF 20 Q5',
      'CYCL DEF 20 Q7',
      'CYCL DEF 25 Q5',
      'CYCL DEF 25 Q7',
      // 5h-06: the surface and the clearance height of the OCM cycles (892905-18 p. 315, 316).
      'CYCL DEF 271 Q203',
      'CYCL DEF 271 Q260',
    ]);
    for (const n of cycles) {
      const roles = rolesOf('heidenhain', `CYCL DEF ${n}`);
      // The back boring cycle 204 has no Q201: its depth is Q249.
      expect(roles[n === '204' ? 'Q249' : 'Q201'], n).toBe('none');
      expect(roles.Q204, n).toBe('none');
      expect(Object.values(roles), `${n}: every parameter reviewed`).not.toContain(null);
    }
  });

  it('Klartext: a call at a position or at a pattern holds positions the role does not cover', () => {
    // The tool-axis coordinate of CYCL CALL POS works like an extra datum shift on top of
    // the cycle's own Q203 (and a start point the cycle defines adds to its X and Y), so
    // moving both would move the hole twice; the points of a pattern are outside the block.
    for (const code of ['CYCL CALL POS', 'CYCL CALL PAT']) {
      expect(rolesOf('heidenhain', code), code).toEqual({ X: 'other', Y: 'other', Z: 'other' });
    }
    // A call at the current position, M99 and M89 run the defined cycle where the tool is.
    for (const code of ['CYCL CALL', 'M99', 'M89']) expect(loaded('heidenhain', code).params, code).toBeUndefined();
    // A cycle the database lacks falls to the generic entry, which no one reviewed.
    expect(loaded('heidenhain', 'CYCL DEF').params).toBeUndefined();
  });

  it('Sinumerik: RTP, RFP, DP and FDEP are the tool-axis positions; the mode arguments refuse when set', () => {
    const drilling = ['CYCLE81', 'CYCLE82', 'CYCLE83', 'CYCLE84', 'CYCLE840', 'CYCLE85', 'CYCLE86', 'CYCLE87', 'CYCLE88', 'CYCLE89'];
    for (const code of drilling) {
      const roles = rolesOf('sinumerik', code);
      expect([roles.RTP, roles.RFP, roles.DP, roles.SDIS, roles.DPR], code).toEqual(['tool-axis', 'tool-axis', 'tool-axis', 'none', 'none']);
      expect(Object.values(roles), `${code}: every parameter reviewed`).not.toContain(null);
    }
    // B1 (a7s): the milling cycles write their names with an underscore, and their chamfering
    // depth _ZFS is a tool-axis position too while _AMODE reads it as absolute.
    expect(withRole('sinumerik', 'tool-axis').filter((p) => !/ _?(RTP|RFP|DP)$/.test(p))).toEqual([
      'CYCLE83 FDEP', 'POCKET3 _ZFS', 'POCKET4 _ZFS', 'SLOT1 _ZFS', 'SLOT2 _ZFS', 'CYCLE72 _ZFS',
      'CYCLE76 _ZFS', 'CYCLE77 _ZFS', 'CYCLE79 _ZFS',
      // 5h-32: the contour pocket cycles name their planes _RP, _Z0 and _Z1.
      'CYCLE63 _RP', 'CYCLE63 _Z0', 'CYCLE63 _Z1', 'CYCLE63 _ZFS', 'CYCLE64 _RP', 'CYCLE64 _Z0', 'CYCLE64 _Z1', 'CYCLE899 _ZFS',
    ]);
    // The drilling axis, the plane and whether the depth is absolute can each be chosen by a
    // mode argument; anything but 0 there is a reading the role does not describe.
    for (const code of ['CYCLE81', 'CYCLE82', 'CYCLE83', 'CYCLE85']) {
      expect([rolesOf('sinumerik', code)._GMODE, rolesOf('sinumerik', code)._DMODE, rolesOf('sinumerik', code)._AMODE], code)
        .toEqual(['mode', 'mode', 'mode']);
    }
    for (const code of ['CYCLE83', 'CYCLE84', 'CYCLE840']) expect(rolesOf('sinumerik', code)._AXN, code).toBe('mode');
    // CYCLE86's _GMODE only says whether the tool lifts off the wall.
    expect(rolesOf('sinumerik', 'CYCLE86')._GMODE).toBe('none');
  });

  it('B1: a Sinumerik milling or turning cycle with a point in the plane is refused, never shifted in part', () => {
    // POCKET3, POCKET4, SLOT1 and CYCLE61 place the machining at a point of their own in the
    // plane (840D sl NC programming manual 06/2019, §3.25.1.5–3.25.1.11); CYCLE93 and CYCLE97 at
    // a start point and diameters on the turning axes (cycles manual 01/2008, §4.3, §4.7).
    const own: Record<string, string[]> = {
      CYCLE61: ['_PA', '_PO'],
      POCKET3: ['_PA', '_PO'],
      POCKET4: ['_PA', '_PO'],
      SLOT1: ['_CPA', '_CPO'],
      // SLOT2 (2026-10-12) mills its slots on a circle around a centre of its own; CYCLE72 mills a
      // contour named by _KNAME, whose points are in a subprogram or a part of a program the call
      // cannot see, so the name counts as positions of its own and the call is refused and listed.
      SLOT2: ['_CPA', '_CPO'],
      CYCLE72: ['_KNAME'],
      // 5h-32: engraving and the open slot have a point of their own. The points of CYCLE63 and CYCLE64
      // stand in the contour that CYCLE62 names and in the program the control writes (_PRG).
      CYCLE60: ['_PA', '_PO', '_CP1', '_CP2'],
      CYCLE63: ['_PRG', '_XS', '_YS'],
      CYCLE64: ['_PRG'],
      CYCLE899: ['_PA', '_PO'],
      CYCLE93: ['SPD', 'SPL'],
      CYCLE97: ['SPL', 'FPL', 'DM1', 'DM2'],
    };
    for (const [code, addresses] of Object.entries(own)) {
      const roles = rolesOf('sinumerik', code);
      expect(Object.entries(roles).filter(([, r]) => r === 'other').map(([a]) => a), code).toEqual(addresses);
      expect(Object.values(roles), `${code}: every parameter reviewed`).not.toContain(null);
    }
    // The plane, the depth reading and the dimensioning are mode arguments, as on the drilling cycles.
    for (const code of ['POCKET3', 'POCKET4', 'SLOT1', 'SLOT2', 'CYCLE72', 'CYCLE60', 'CYCLE63', 'CYCLE64', 'CYCLE899']) {
      const roles = rolesOf('sinumerik', code);
      expect([roles._GMODE, roles._DMODE, roles._AMODE], code).toEqual(['mode', 'mode', 'mode']);
    }
    expect([rolesOf('sinumerik', 'CYCLE61')._DMODE, rolesOf('sinumerik', 'CYCLE61')._AMODE]).toEqual(['mode', 'mode']);
  });

  it('B1: Klartext cycle 254 places its slots around a centre of its own', () => {
    // Q216, Q217 (absolute) are used when Q367 is 0; the role cannot depend on another
    // parameter, so the cycle is refused and listed whatever Q367 says.
    const roles = rolesOf('heidenhain', 'CYCL DEF 254');
    expect(Object.entries(roles).filter(([, r]) => r === 'other').map(([a]) => a)).toEqual(['Q216', 'Q217']);
    for (const n of ['251', '252', '253', '256', '257', '21', '22', '23', '24', '25']) {
      expect(Object.values(rolesOf('heidenhain', `CYCL DEF ${n}`)), n).not.toContain('other');
      expect(Object.values(rolesOf('heidenhain', `CYCL DEF ${n}`)), `${n}: every parameter reviewed`).not.toContain(null);
    }
  });

  it('Sinumerik: the swivel points of CYCLE800 are positions the role does not cover', () => {
    // The point before the rotation may be in the previous swivel (_ST ones digit 1), and
    // the one after it is in the rotated frame: neither is a coordinate of the program's
    // own tool axis. CYCLE800 opens a frame as well, so its block is refused either way.
    const roles = rolesOf('sinumerik', 'CYCLE800');
    expect(['_X0', '_Y0', '_Z0', '_X1', '_Y1', '_Z1'].map((a) => roles[a])).toEqual(Array(6).fill('other'));
    expect([roles._ST, roles._MODE, roles._DMODE]).toEqual(['mode', 'mode', 'mode']);
  });

  it('gives no unit to a position: what a cycle position is worth is the address reading, untouched', () => {
    // D7.2: words that are a count or an angle and carry `position: 'other'` all the same, on
    // purpose. The role refuses the whole block: the Haas contour program of G150 and the holes of a
    // Mazak spiral or hole pattern lie at positions no command can work out from the block.
    const REFUSING = [
      'haas G150 P',
      'mazak G2.1 P', 'mazak G3.1 P',
      'mazak G34.1 J', 'mazak G34.1 K',
      'mazak G35 J', 'mazak G35 K',
      'mazak G36 J', 'mazak G36 P', 'mazak G36 K',
      'mazak G37.1 P', 'mazak G37.1 K',
      // D7.7, series T: the angle of a straight line, the turns of a spiral, the order of a curve and
      // the hole patterns.
      'mazak-t G1 A', 'mazak-t G2.1 P', 'mazak-t G3.1 P', 'mazak-t G6.2 P',
      'mazak-t G234.1 J', 'mazak-t G234.1 K', 'mazak-t G235 J', 'mazak-t G235 K',
      'mazak-t G236 J', 'mazak-t G236 P', 'mazak-t G236 K', 'mazak-t G237.1 P', 'mazak-t G237.1 K',
      // 5h-06: the taper and the helix angle of the Fanuc groove on a cone.
      'fanuc G2.3 I', 'fanuc G2.3 J', 'fanuc G3.3 I', 'fanuc G3.3 J',
    ];
    // 5h-06: the step of that curve and the infeeds of the Fanuc grinding cycles are lengths under
    // centre letters. The unit says that they name no centre (`namesCentre` in nc/motion.ts); the
    // role refuses the block all the same.
    const LENGTHS = ['G2.3 K', 'G3.3 K', ...['G75', 'G77', 'G78', 'G79'].flatMap((code) => ['I', 'J', 'K'].map((word) => `${code} ${word}`))].map(
      (name) => `fanuc ${name}`,
    );
    const met: string[] = [];
    for (const dialect of DIALECTS) {
      for (const entry of OWN[dialect].codes) {
        for (const p of entry.params ?? []) {
          if (p.position !== 'tool-axis' && p.position !== 'other') continue;
          const name = `${dialect} ${entry.code} ${p.address}`;
          if (REFUSING.includes(name)) {
            expect([p.position, p.unit === 'count' || p.unit === 'angle'], name).toEqual(['other', true]);
            met.push(name);
          } else if (LENGTHS.includes(name)) {
            expect([p.position, p.unit], name).toEqual(['other', 'length']);
            met.push(name);
          } else expect(p.unit, name).toBeUndefined();
        }
      }
    }
    expect(met.sort()).toEqual([...REFUSING, ...LENGTHS].sort());
  });
});
