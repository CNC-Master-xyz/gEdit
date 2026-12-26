// The ISO mode of a Siemens control (D7.6): `G291` alone in its block switches to Fanuc-style code,
// `G290` alone switches back (840D sl programming manual, 2020, p. 1010-1011; ISO turning, 840D sl /
// 828D, 2012, p. 8). Only a program whose first block is the `G291` and that holds no `G290` is Fanuc
// code from top to bottom; every other program with one of the two is a Siemens program, in which the
// commands refuse the ISO part (`isoSwitch.ts`). No weight can say that, so it is rule 6 of
// `detect.ts` (`detect.yields`).

import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { detectProfile, detectResult } from '$lib/core/profiles/detect';
import type { CompiledProfile } from '$lib/core/profiles/types';
import { FIXTURES_DIR, listFixtures, openFixture } from '../../../../tests/unit/helpers/fixtures';
import { builtinProfiles } from '../../../../tests/unit/helpers/margins';

const PROFILES = builtinProfiles();
const opens = (path: string | null, lines: string[], profiles = PROFILES): string => detectProfile(profiles, path, lines.join('\n'), 'fanuc-gcode');

/** Dialect, file name (null: none), what it is, the blocks. Every piece is synthetic. */
const PIECES: [string, string | null, string, string][] = [
  // ISO code from top to bottom: `G291` is the first block and there is no `G290`.
  ['fanuc-lathe', 'a.mpf', `01 ISO turning .mpf with G291`, 'N10 G291 / N20 G90 G95 G18 / N30 G92 S3000 / N40 T0101 / N50 G96 S200 M03 / N60 G00 X60. Z2. / N70 G01 Z-20. F0.2 / N80 G00 X100. Z100. / N90 M30'],
  ['fanuc-gcode', 'a.mpf', `03 ISO milling .mpf with G291`, 'G291 / T1 M06 / G90 G54 G00 X0. Y0. S1000 M03 / G43 H1 Z50. / G01 Z-5. F200 / G01 X50. / G00 Z50. / M30'],
  ['fanuc-gcode', null, `04 ISO milling no ext G291`, 'G291 / T1 M06 / G90 G54 G00 X0. Y0. S1000 M03 / G43 H1 Z50. / G01 Z-5. F200 / M30'],
  ['fanuc-gcode', null, `19 clipboard piece: G291 only`, 'G291'],
  ['fanuc-gcode', 'a.spf', `23 subprogram .spf in ISO`, 'G291 / G91 G01 X10. F100 / Y10. / G90 / M99'],
  ['fanuc-gcode', 'a.mpf', `25 G291 (ISO MODE)`, 'N10 G291 (ISO MODE) / G43 H1 Z10. / G01 X1. Y1. / M30'],
  ['fanuc-lathe', 'a.mpf', `28 ISO turning system A .mpf G291`, 'G291 / G50 S3000 / G96 S200 M03 / T0101 / G00 X60. Z2. / G71 U2. R1. / G71 P10 Q20 U0.5 W0.1 F0.3 / N10 G00 X20. / G01 Z-20. F0.1 / N20 X60. / M30'],
  ['fanuc-gcode', 'a.nc', `14 Haas with G291`, '% / O00001 / G291 / G90 G54 G00 X0. Y0. / M30 / %'],
  // N-C1: the tape start and the program number on one line.
  ['fanuc-gcode', 'a.nc', `33 %O0001 on one line, .nc`, '%O0001 / G291 / G90 G54 G00 X0. Y0. / G43 H1 Z50. / M30 / %'],
  ['fanuc-gcode', 'a.txt', `33b the same .txt`, '%O0001 / G291 / G90 G54 G00 X0. Y0. / G43 H1 Z50. / M30 / %'],
  ['fanuc-gcode', 'a.mpf', `33c the same .mpf`, '%O0001 / G291 / G90 G54 G00 X0. Y0. / G43 H1 Z50. / M30 / %'],
  ['fanuc-gcode', 'a.nc', `34 %100 on one line, .nc`, '%100 / G291 / G90 G54 G00 X0. Y0. / G43 H1 Z50. / M30'],
  ['fanuc-gcode', 'a.txt', `34b the same .txt`, '%100 / G291 / G90 G54 G00 X0. Y0. / G43 H1 Z50. / M30'],
  ['brother', 'a.nc', `22 Brother with M06 and G291`, 'O0100 / G291 / G100 T1 X0. Y0. Z50. G43 H1 / M30'],
  ['fanuc-lathe', 'a.nc', `29 Fanuc lathe with G291`, 'O0001 / G291 / G50 S2000 / T0101 / G96 S180 M03 / M30'],
  // A Siemens program with an ISO part: blocks stand above the `G291`.
  ['sinumerik-mill', 'a.mpf', `05 Siemens prelude, G291, ISO to end`, 'N10 G17 G54 G90 G71 / N20 T1 D1 / N30 S1000 M3 / N40 G0 X10 Y10 / N50 G1 Z-5 F200 / N60 G291 / N70 G01 X40. Y10. F500 / N80 G04 X2. / N90 G81 X50. Y30. Z-10. R2. F200 / N100 G80 / N110 M30'],
  ['sinumerik-mill', 'a.nc', `05b the same .nc`, 'N10 G17 G54 G90 G71 / N20 T1 D1 / N30 S1000 M3 / N40 G0 X10 Y10 / N50 G1 Z-5 F200 / N60 G291 / N70 G01 X40. Y10. F500 / N80 G04 X2. / N90 G81 X50. Y30. Z-10. R2. F200 / N100 G80 / N110 M30'],
  ['sinumerik-mill', null, `05c the same no name`, 'N10 G17 G54 G90 G71 / N20 T1 D1 / N30 S1000 M3 / N40 G0 X10 Y10 / N50 G1 Z-5 F200 / N60 G291 / N70 G01 X40. Y10. F500 / N80 G04 X2. / N90 G81 X50. Y30. Z-10. R2. F200 / N100 G80 / N110 M30'],
  ['sinumerik-mill', 'a.mpf', `06 Siemens prelude with D and ; comment, G291, end`, '; TEIL 4711 / N10 G17 G54 G90 / N20 T1 D1 M6 / N30 G0 X10 Y10 S1000 M3 / N40 G291 / N50 G01 X40. Y10. F500 / N60 G43 H1 Z10. / N70 T2 M06 / N80 G43 H2 Z10. / N90 M30'],
  ['sinumerik', 'a.mpf', `26 Siemens two-channel WAITM with G291 no G290`, 'N10 G18 G90 / N20 WAITM(1,1,2) / N30 G291 / N40 G00 X50. Z2. / N50 G01 Z-20. F0.2 / N60 M30'],
  ['sinumerik', 'a.mpf', `32 prelude with SPOS and G291 no G290`, 'N10 G54 / N20 SPOS=0 / N30 G291 / N40 T0101 / N50 G00 X20. Z2. / N60 G01 Z-5. F0.1 / N70 M30'],
  // Both codes.
  ['sinumerik-mill', 'a.mpf', `07 manual form, mostly ISO, one insert`, 'N10 G90 G54 G00 X0. Y0. / N20 T1 M06 / N30 G43 H1 Z50. / N40 G290 / N50 COMPCAD / N60 G291 / N70 T2 M06 / N80 G43 H2 Z50. / N90 G01 X100. Y100. F1000 / N100 T3 M06 / N110 G43 H3 Z50. / N120 M30'],
  ['sinumerik-mill', 'a.nc', `07b the same .nc`, 'N10 G90 G54 G00 X0. Y0. / N20 T1 M06 / N30 G43 H1 Z50. / N40 G290 / N50 COMPCAD / N60 G291 / N70 T2 M06 / N80 G43 H2 Z50. / N90 G01 X100. Y100. F1000 / N100 T3 M06 / N110 G43 H3 Z50. / N120 M30'],
  ['sinumerik-mill', 'a.mpf', `08 G291 top, G290 at the end, ISO between`, 'N5 G291 / N10 G90 G54 G00 X0. Y0. / N20 T1 M06 / N30 G43 H1 Z50. / N70 T2 M06 / N80 G43 H2 Z50. / N90 G01 X100. Y100. F1000 / N100 T3 M06 / N110 G43 H3 Z50. / N115 G290 / N120 M30'],
  ['sinumerik-mill', 'a.nc', `08b the same .nc`, 'N5 G291 / N10 G90 G54 G00 X0. Y0. / N20 T1 M06 / N30 G43 H1 Z50. / N70 T2 M06 / N80 G43 H2 Z50. / N90 G01 X100. Y100. F1000 / N100 T3 M06 / N110 G43 H3 Z50. / N115 G290 / N120 M30'],
  ['sinumerik', 'a.mpf', `18 Siemens turning, G291 two blocks, G290`, 'N10 G18 G54 G90 DIAMON / N20 T="ROUGH" D1 / N30 G96 S200 LIMS=2500 M4 / N40 G291 / N50 G00 X50. Z2. / N60 G290 / N70 M30'],
  ['sinumerik-mill', 'a.spf', `23b subprogram .spf in ISO, back with G290`, 'G291 / G91 G01 X10. F100 / Y10. / G90 / G290 / M17'],
  ['sinumerik-mill', 'a.nc', `27 Siemens, many G291/G290 pairs`, 'N10 G17 G54 / N20 G0 X10 Y10 / N30 G291 / N40 G43 H1 Z5. / N50 G290 / N60 G0 X20 Y20 / N70 G291 / N80 G43 H2 Z5. / N90 G290 / M30'],
  // A `G290` alone. 09 to 09d are Siemens programs, also in the group `plainSiemens` of iso-switch.json.
  ['sinumerik-mill', 'a.mpf', `09 short Siemens that ends with G290`, 'G17 G54 / T1 M6 / G0 X10 Y10 / G1 Z-5 F200 / G290 / M30'],
  ['sinumerik-mill', 'a.mpf', `09b plain Siemens: milling with a cycle call, G290 further down`, 'N10 G17 G54 G90 G71 / N20 T="DRILL8" M6 / N30 S2500 M3 F200 / N40 G0 X10 Y10 Z5 / N50 MCALL CYCLE81(10,0,2,-10,0) / N60 X30 Y10 / N70 X30 Y40 / N80 MCALL / N90 G290 / N100 G0 Z100 M5 / N110 M30'],
  ['sinumerik-mill', 'a.mpf', `09c plain Siemens: comments and R parameters, G290 further down`, '; PLATE (120 X 80) #4 / N10 G17 G54 G90 ; ZERO (TOP) / N20 R1=5 R2=R1*(2+1) ; X (MM) / N30 T2 D1 M6 / N40 S3000 M3 / N50 G0 X=R1 Y=R2 Z5 / N60 G1 Z-2 F150 / N70 X=(R1+20) F400 / N80 G4 F0.5 ; WAIT (S) / N90 G290 / N100 G0 Z100 / N110 M30'],
  ['sinumerik', 'a.mpf', `09d plain Siemens: turning, G290 further down`, 'N10 G18 G54 G90 G95 DIAMON / N20 T1 D1 / N30 LIMS=3000 / N40 G96 S200 M4 / N50 G0 X50 Z2 / N60 G1 X40 Z-20 F0.2 / N70 CYCLE95("CONT1",2,0.1,0.2,0.1,0.3,0.15,0.2,9,0,0,0.5) / N80 G290 / N90 G0 X100 Z100 / N100 M5 / N110 M30'],
  ['sinumerik-mill', 'a.nc', `10 the same .nc`, 'G17 G54 / T1 M6 / G0 X10 Y10 / G1 Z-5 F200 / G290 / M30'],
  ['sinumerik-mill', null, `11 the same no name`, 'G17 G54 / T1 M6 / G0 X10 Y10 / G1 Z-5 F200 / G290 / M30'],
  ['sinumerik', null, `20 clipboard piece: G290 only`, 'G290'],
  ['sinumerik-mill', null, `21 clipboard Siemens piece with G290`, 'N10 G290 / N20 G0 X10 / N30 G1 Y5 F200'],
  // A header of the Siemens archive decides, whatever follows.
  ['sinumerik', 'a.txt', `24 header %_N_ and G291`, '%_N_ISO_MPF / ;$PATH=/_N_WKS_DIR / G291 / G43 H1 Z10. / G01 X1. / M30'],
  // Other controls: a lone `G290` or `G291` is no block of theirs, so the rule holds.
  ['sinumerik-mill', 'a.eia', `12b G290 alone, data in the next block`, 'O1000 / G90 G94 / T01T00 M06 / G290 / X50. Z-40. F0.2 / X45. / M30'],
  ['sinumerik-mill', null, `12c G290 alone no name`, 'G90 G94 / T01T00 M06 / G290 / X50. Z-40. F0.2 / X45. / M30'],
  ['sinumerik', 'a.nc', `13 Fanuc milling with a lone G290 (nc)`, '% / O0001 / G90 G54 / G290 / X10. / M30 / %'],
  ['sinumerik-mill', 'a.nc', `13b the same without O and %`, 'G90 G54 G00 X0. Y0. / G290 / G01 X10. F100. / M30'],
  ['sinumerik', null, `15c Okuma no name lone G291`, 'G50 S2000 / G291 / G00 X100 Z100 / G96 S100 / M02'],
  ['sinumerik', 'a.nc', `30 Traub-like with G290`, '$1 / N10 G290 / N20 T0101 / N30 G59 Z100 / $2 / N10 G290'],
  // Nothing to read: neither code alone in its block, or a control with codes of its own.
  ['sinumerik', 'a.mpf', `02 the same without G291`, 'N20 G90 G95 G18 / N30 G92 S3000 / N40 T0101 / N50 G96 S200 M03 / N60 G00 X60. Z2. / N70 G01 Z-20. F0.2 / N80 G00 X100. Z100. / N90 M30'],
  ['fanuc-gcode', 'a.eia', `12 Mazak Integrex turning with G290 X Z F`, 'O1000 / G90 G94 / T01T00 M06 / G290 X50. Z-40. F0.2 / X45. / X40. / M30'],
  ['fanuc-gcode', 'a.nc', `31 Siemens inline G290 G17 not alone`, 'G290 G17 G54 / T1 M06 / G43 H1 Z5. / M30'],
  ['okuma-osp', 'a.min', `15 Okuma lathe .MIN lone G290`, 'O1000 / G290 / G00 X100 Z100 / M02'],
  ['okuma-osp', 'a.min', `15b Okuma lathe .MIN lone G291`, 'O1000 / G291 / G00 X100 Z100 / M02'],
  ['heidenhain-klartext', 'a.h', `16 Klartext piece holding a comment G291`, '1 L X+10 Y+10 R0 FMAX / 2 L Z-5 F200 / ; G291 / 3 L X+50'],
  ['heidenhain-klartext', 'a.h', `16b Klartext, a line G291 in a piece`, '1 L X+10 Y+10 R0 FMAX / G291'],
  ['heidenhain-iso', 'a.i', `17 Heidenhain ISO with G290 *`, '%TEST G71 * / N10 G90 G00 X+0 Y+0 * / N20 G290 * / N99999999 %TEST G71 *'],
  ['heidenhain-iso', 'a.i', `17b Heidenhain ISO piece`, 'N10 G90 G00 X+0 Y+0 * / N20 G290 * / N30 G291 *'],
];

const ISO_TURN = ['N10 G50 S3000', 'N20 G96 S200 M03', 'N30 G00 X50. Z2.', 'N40 G01 Z-20. F0.2', 'N50 X52.', 'N60 G00 X100. Z100.', 'N70 M30'];
const ISO_MILL = ['N10 T1 M6', 'N20 G54 G90 G00 X10. Y10. S5000 M03', 'N30 G43 Z50. H1', 'N40 G01 Z-5. F500', 'N50 M30'];

describe('a program in the ISO mode of a Siemens control (G291, G290)', () => {
  it.each(PIECES)('opens as %s: %s, %s', (dialect, path, _what, blocks) => {
    expect(opens(path, blocks.split(' / '))).toBe(dialect);
  });

  it('is not called uncertain when one of the two codes decided it', () => {
    const result = (path: string, lines: string[]) => detectResult(PROFILES, path, lines.join('\n'), 'fanuc-gcode');
    const milling = ['N10 G90 G54 G00 X0. Y0.', 'N20 T1 M06', 'N30 G43 H1 Z50.', 'N40 G01 Z-5. F200', 'N50 G290', 'N60 M30'];
    expect(result('/work/a.nc', milling)).toMatchObject({ id: 'sinumerik-mill', by: 'content', certain: true, uncertain: false });
    expect(result('/work/a.spf', ['G291', 'G91 G01 X10. F100', 'Y10.', 'G90', 'M99'])).toMatchObject({ id: 'fanuc-gcode', certain: true, uncertain: false });
  });

  it('cannot know the mode of a short .MPF program without either code: it opens as Sinumerik', () => {
    expect(opens('A.MPF', ISO_TURN)).toBe('sinumerik');
    expect(opens('A.MPF', ['N5 G291', ...ISO_TURN])).toBe('fanuc-lathe');
    expect(opens('A.MPF', ['N5 G291', ...ISO_MILL])).toBe('fanuc-gcode');
  });

  it('reads the head of the program: comments, a tape mark and a program number are no blocks, an archive header decides', () => {
    for (const head of ['%', '%O0001', '%100', '% 100 (PART)', '%:100', 'O0815 (PART)', '(PART)', '; PART', 'N1', '']) expect(opens('A.MPF', [head, 'G291', ...ISO_MILL]), head).toBe('fanuc-gcode');
    for (const head of ['%_N_A_MPF', '%100 G17', ';$PATH=/_N_WKS_DIR', 'PROC A', 'G17']) expect(opens('A.MPF', [head, 'G291', ...ISO_MILL]), head).toMatch(/^sinumerik/);
  });

  it('finds the G290 behind the lines that are scored', () => {
    const long = ['G291', ...Array.from({ length: 3000 }, (_, i) => `G01 X${i}. Y1. F500.`)];
    expect(opens('a.nc', [...long, 'M30'])).toBe('fanuc-gcode');
    expect(opens('a.nc', [...long, 'G290', 'M30'])).toBe('sinumerik-mill');
  });

  it('counts the code only alone in its block and outside a comment', () => {
    // Mazak writes the data of G290 in the same block (SmoothG EIA/ISO, H749PB0026E, p. 294-295).
    for (const line of ['G290 X40. Z-20. F0.2', 'N20 G290 U1. W-2.', 'G291 Q200=2', '(G290)', '(G291)', 'G2910', 'X10 G291']) {
      expect(opens('a.eia', ['O1000', 'G90 G94', 'T01T00 M06', line, 'X45.', 'M30']), line).toBe('fanuc-gcode');
    }
    for (const line of ['/G290', 'N20/2 G290 (BACK)', 'n20 g290 ; back']) expect(opens('a.eia', ['O1000', 'G90 G94', line, 'M30']), line).toMatch(/^sinumerik/);
  });

  it('is the same for the profiles built on the Fanuc mill, and leaves the folder of a machine alone', () => {
    const of = (id: string): CompiledProfile => PROFILES.find((cp) => cp.profile.id === id)!;
    for (const id of ['haas', 'mazak', 'brother', 'fanuc-lathe', 'mazak-t']) expect(of(id).profile.detect.yields, id).toEqual(of('fanuc-gcode').profile.detect.yields);
    expect(of('sinumerik-mill').profile.detect.yields).toEqual(of('sinumerik').profile.detect.yields);
    // Every family a rule names has a profile.
    for (const cp of PROFILES) for (const rule of cp.re.detectYields) expect(PROFILES.some((other) => other.profile.grammar === rule.to)).toBe(true);
    const fanuc = of('fanuc-gcode');
    const own = { ...fanuc, profile: { ...fanuc.profile, detect: { ...fanuc.profile.detect, folders: ['/mill3'] } } };
    expect(opens('/mill3/a.nc', ['G17', 'G291'], [own, of('sinumerik')])).toBe('fanuc-gcode');
  });

  it('opens every fixture as before, and those with one of the codes as their test says', () => {
    const without = PROFILES.map((cp) => ({ ...cp, re: { ...cp.re, detectYields: [] } }));
    const programs = ['nc', 'channels/nc', 'scripts', 'transforms', 'exit', 'exit2', 'modal', 'p4b', 'p4c', 'p4e', 'p4f', 'compare', 'backplot'].flatMap(listFixtures);
    let read = 0;
    const holding: string[] = [];
    for (const rel of programs.filter((file) => !/\.(?:json|md|py)$/.test(file))) {
      const opened = openFixture(rel);
      if (opened.refused !== null) continue;
      read++;
      const id = detectProfile(PROFILES, `/work/${rel}`, opened.text, 'fanuc-gcode');
      expect(id, rel).toBe(detectProfile(without, `/work/${rel}`, opened.text, 'fanuc-gcode'));
      if (!/^(?:N\d+ )?G29[01]$/m.test(opened.text)) continue;
      const own = join(FIXTURES_DIR, rel, '../case.json');
      holding.push(`${rel} ${id}`);
      if (existsSync(own)) expect(id, rel).toBe((JSON.parse(readFileSync(own, 'utf8')) as { profile: string }).profile);
    }
    expect(read).toBeGreaterThan(1000);
    expect(holding).toEqual(['scripts/program_checks/sinumerik-fixed-point/input.nc sinumerik-mill', 'exit2/checks-sinumerik.MPF sinumerik']);
  });
});
