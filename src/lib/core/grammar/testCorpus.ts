// The built-in dialects of the grammar tests, and the lines they are held to (B1-G). Not used by
// the app; the `*.test.ts` files of this folder import it, as they import `monarchSim.ts`.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { generateGrammar } from './index';
import type { MonarchLike } from './monarchSim';
import { compileProfile } from '$lib/core/profiles/compile';
import { validateProfile } from '$lib/core/profiles/validate';
import { emptyCodeDb } from '$lib/core/codes/load';
import { resolveCodeDbs } from '$lib/core/codes/resolve';
import { unionCodeDb, variantDialects } from '$lib/monaco/languages';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import { listFixtures, openFixture } from '../../../../tests/unit/helpers/fixtures';
import type { CodeDb } from '$lib/core/codes/types';
import type { CompiledProfile, Profile } from '$lib/core/profiles/types';
import type { LineState } from '$lib/core/nc/types';

const RESOLVED = resolveCodeDbs(BUILTIN_CODE_DB_JSON);

export interface Dialect {
  id: string;
  profile: Profile;
  db: CodeDb;
  cp: CompiledProfile;
  grammar: MonarchLike;
  fixtures: string[];
  /** Lines written for the M12.5 shapes and the B1 additions, beside the goldens and fixtures. */
  extra: string[];
}

export const DIALECTS: Dialect[] = (
  [
    [
      'fanuc-gcode',
      ['nc/fanuc', 'nc/owner-public/fanuc-gcode'],
      [
        'M797 SPINDLE ONE DONE',
        'M797 SPINDLE ONE X10. DONE',
        'N10 CHECK INSERT G1 X5.',
        'SPINDLE',
        'G1 X10. (SPINDLE ONE) F100.',
        'IF [#1 GT 5] GOTO 10',
      ],
    ],
    ['fanuc-lathe', ['nc/fanuc-lathe', 'nc/owner-public/fanuc-lathe'], ['M797 SPINDLE ONE DONE', 'G96 S180 M3', 'T0101']],
    [
      'heidenhain-klartext',
      ['nc/heidenhain', 'nc/owner-public/heidenhain-klartext'],
      [
        '12 CYCL DEF 207 TAP.-RIGID NEW ~',
        '19 CYCL DEF 200 DRILLING ;CENTRE HOLES',
        '9 CYCL DEF 9.1 DWELL 1.5',
        '12 CYCL DEF 12.1 PGM SUBPGM1',
        '0 BEGIN PGM 7-AXLE PART MM',
        '0 BEGIN PGM 2.5D_MILLING MM',
        '99 END PGM 7-AXLE PART MM',
        '1 CALL PGM TNC:\\PARTS\\SUB1.H',
        '4 FN 16: F-PRINT TNC:\\FORMS\\REPORT.A / TNC:\\LOGS\\RUN.TXT',
        '13 CYCL DEF 32.2 HSC-MODE:1 TA0.5',
        '14 FUNCTION TURNDATA SPIN VCONST:ON VC:120 SMAX3000',
        '15 FUNCTION TURNDATA SPIN VCONST:OFF VC:Q5 SMAX3000',
        '20 PLANE POINTS P1X+0 P1Y+0 P1Z+0 P2X+10 P2Y+0 P2Z+0 P3X+0 P3Y+10 P3Z+0',
        '21 FK FPOL X+10 FC DR- R+5 CCX+0 P1X+3',
        '63 L X241,781 Y-5,5 FMAX',
        '64 CYCL DEF 7.1 #5',
        '65 CYCL DEF 7.1 #Q5',
        '22 PLANE POINTS P1X P1XY+1 P2Z+32.5',
        // 5d-31: a block that begins with letters gEdit does not know.
        '23 OPEN FILE S500 F200 M3 R0 DR+',
        '/24 ABC X+10 T5 Q5 = 3 FMAX "S500" ; S500',
        '25 / ABC_S500 S500 #5 G1',
        '26 DEF1 S500 L X+1',
        'ABC S500',
        '27 IX+10 F500',
        '28 FL X+10 D5 F500',
        '29 TCH PROBE 0.1 X+3 Z-5 F100',
        '30 VC:120 S500',
        // 5d-71: the brackets of a pattern.
        '31 PATTERN DEF POS1 (X+25 Y+33,5 Z+0)',
        '32 PATTERN DEF CIRC1 (X+25 Y+33 D80 START+45 NUM8 Z+0)',
        '33 POS1( X+1 IY+1 Z+0 )',
        '34 CYCL DEF 14.1 CONTOUR LABEL11/12',
        'RL F500 M3',
      ],
    ],
    [
      'heidenhain-iso',
      ['nc/heidenhain-iso'],
      [
        'N10G01G41X+10Y-8,5F500M3*',
        'N10 G200 DRILLING;CENTRE HOLES',
        'N10 G02 X+1 Y+1 R+5 DR-*',
        'N10 D09 P01 +Q8 P02 +0 P03 "END" *',
        'N10 X+Q10 Y-Q11 F Q12 S QL3 T QS5 *',
        'N10 Q1 = ( Q2 + 3,5 ) * SIN -30 / ( Q3 % 7 ) ^ 2 *',
        'N10 Q3 = SQRT ( SQ Q1 + SQ 5 ) *',
        'N10 T4 G17 SQ5 *',
        'N10 FUNCTION S-PULSE P-TIME10 SCALE5*',
        'N10 FUNCTION LIFTOFF TCS X+0 Y+0.5 Z+0.5 *',
        // 5d-33: the words behind FUNCTION.
        'N10 FUNCTION COUNT INC *',
        'N10 FUNCTION COUNT TARGET10*',
        'N10 FUNCTION COUNT REPEAT LBL "A" *',
        'N10 FUNCTION FEED DWELL RESET*',
        'N10 FUNCTION LIFTOFF ANGLE TCS SPB+20 *',
        'N10 FUNCTION PROG PATH IS CONTOUR *',
        'N10 %:PGM: "TNC:\\SUB.I" *',
        'N10 %:TAB: "ZERO.D" *',
        'N10 / %SUB *',
        '/ N10 %SUB *',
        'N10 G53 #5 *',
        // 5d-46: the distance D10 of a free contour, the block end and the multiplication.
        'N10 FL X+3 PDX+5 PDY+3 D10*',
        'N10 FCT DR- R15 D5 M3 F200 *',
        'N10 D10 P01 +Q5 P02 +3 P03 1 *',
        'N10 BLK FORM CYLINDER Z D50 L50 *',
        'N10 Q1 = Q2*3*Q4 * ; HALF * WIDTH',
        'N10 FUNCTION CORRDATA TCS #1 *',
        'N10 G01XMB40*',
        'N10 G01XDR+5Y3*',
        'N10 G28XYZ*',
        'N10 G28XY *',
        'N10 G01X+5MB40DR+2*',
        'N10 G28 X Y *',
        'N10 BLK FORM CYLINDER Z D105 L50 DI+20 *',
        'n10 g01 x+10 mb40 *',
        'N10 PLANE POINTS P1X+0 P1Y+0 P1Z+0 P2X+10 P3Z+0 MOVE *',
        'N99999999 PLATE_T7 G71 *',
        // 5d-31: a block that begins with letters gEdit does not know.
        'N10 ABC S500 F200 M3 G1 X+5 IX+2 MB MAX DR+ *',
        'N10 / ABCS500*',
        '/ N10 XY T5 Q5 = 3 + FMAX "S500" ; S500',
        'ABC G98 L4 D09',
        'N10 PART1 S500 SQ5 *',
        'N10 FQ10 S500 *',
        'N10 TQ5 G17 S500 *',
        'N10 TOOL CALL 5 G17 S500 *',
        'N10 IX+5 F200 *',
        'N10 PAQ5 F200 *',
        'N10 SQL BIND Q881 "TAB.X" *',
      ],
    ],
    [
      'okuma-osp',
      ['nc/okuma', 'nc/owner-public/okuma-osp'],
      [
        'CALL OABCD',
        'CALL OABCDEFGHIJKLMNO1 X10',
        'N100 CALL O1234 A1=2',
        'MODIN O12',
        'NOEX',
        'N10 NOEX',
        'NOEX /',
        '/NOEX',
        'NOT',
        'N100G0X5',
        'N10000 G0 X1',
        'NLAP1 /G0',
        'NLAP1',
        'GOTO NLAP1',
        'IF [V1 EQ 5] NLAP1',
        'CALRG',
        'DIA1=50',
        // 5d-09, 5d-58: a word behind an `=` word without a blank.
        'TD=010005M423',
        'TG=5OG=3M8',
        'P1FA=300M54',
        'X100Z50SB=800M13',
        'G1X=V1+3Z5F0.2',
        'X=SIN[30]M8',
        'X=DIA1F0.2',
        'X=DIA1Z=5F300',
        // 5d-72: blanks in a formula.
        'X = 12.3 + VC1 Z5',
      ],
    ],
    [
      'okuma-osp-mill',
      ['nc/okuma-osp-mill', 'nc/owner-public/okuma-osp-mill'],
      ['T1', 'T01 M06', 'T1234', 'T12345', 'BHC X0 Y0 I25. J0 K6', 'VC1=VC2+1', '& X10.', '/2 G0 X1.', 'NCYL G81 X1.', 'OMIT R3', 'GOTO NLOOP', 'TD=010005M423', 'F9FA=300M54', 'VC1=5M8', 'G1X=VC1+3Z5', 'X=DIA1F0.2', 'G1X=VC1Y5F200', 'X=VC1Y=5'],
    ],
    [
      'haas',
      ['nc/haas'],
      ['G154 P3', 'T4 M16', 'M97 P900 L1', 'G47 P0 X0 Y0 (TEXT)', 'M95 (01:30)', 'G187 P1 E0.12', '#3000=1 (BROKEN TOOL)', 'IF [#1 EQ 0] GOTO 20', '/2 M1'],
    ],
    [
      'mazak',
      ['nc/mazak'],
      ['T1 T2 M6', 'T3 T0 M6', 'G34.1 X45. Y32. I24. J30. K6', 'G43.4 H1', 'M998 P100', 'M98 H900', 'G1 X10. ,C2.', 'IF [#1 EQ 0] THEN #2=1', '/2 M1'],
    ],
    [
      'mazak-t',
      ['nc/mazak-t'],
      ['T001T002M6 D001', 'T011001T012000M06 D012', 'G109 L2', 'G122.1', 'G68.5 X50. Z0. I0 J1 K0 R-30.', 'G88.2 X60. R2. F1.25', 'G53.5 Z120. C0.', 'G112 M203', 'M950', 'P10', 'G76 P010060 Q50 R0.03', 'N100 G32 Z-10. E1.5 /M8'],
    ],
    [
      'brother',
      ['nc/brother'],
      ['G100 T1 L2 X-8. Y-8. G43 H1 S6400 M3', 'G54.1 P12', 'G98 G77 X12. Y10. Z-13. R5. I1. S900', 'M98 H5000', 'M98 P2000 L3 H10', 'G168 X10. Y20. Q1', 'G210 L31 P2', '#6000=1 (CHECK THE CLAMP)', 'IF [#1 EQ 0] GOTO 20', 'N100 /M8'],
    ],
    [
      'sinumerik',
      ['nc/sinumerik', 'nc/owner-public/sinumerik'],
      [
        'GOTOF SKIPSIM',
        'GOTOF:20',
        'GOTOF :20',
        'GOTOB LOOP_A',
        'GOTO "STEP_"<<N',
        'GOTOF N100',
        'GOTOB R10',
        'GOTO FOO(1)',
        'GOTO FOO=1',
        'IF R1>2 GOTOB LOOP_A ; BACK',
        'N10 DEF INT COUNTER',
        'DEF REAL WIDTH, DEPTH=2.5, AREA[3]',
        'DEF STRING[16] STEPNAME="AB"',
        'DEF INT A,B',
        '/1 DEF REAL B',
        'N10 LOOP_A: DEF INT A',
        'DEF REAL A=SIN(1,2), B',
        'DEF INT A ; B, C',
        'N20 R1=2',
        '   def int a, b',
        '/1 /3 DEF INT A',
        'DEF INT',
        'DEF',
        // 5d-66: a block that begins with packed words and ends in an `=` word.
        'G2X10Y20CR=15',
        'N10G1X10Y20RND=2',
        'G1X10Y=R1',
        'G1X=10F300',
        'G0X10Y20SPOS=90',
        'G1X10.5Y20CHF=2F300',
        'G1X10FA[Z]=100',
        'AB12=5',
        // 5d-70: packed words in front of a call.
        'G1X10F200S500CYCLE81(10,0,2,-5)',
        'N10G1X10.5F200MY_CYCLE(5)',
        'L100(5)',
        'X1_POS=5',
        'X1=100Y2=3',
        // 5d-67: a word behind a variable, a closed bracket or a function.
        'G1X=R1F300',
        'G1 X=R1+R2Y5F300',
        'G1 X=(R1+5)S500',
        'G1 X=2*R1Y=R2',
        'G1 X=10*SIN(30)F300',
        'G1 X=$AA_IM[X]F300',
        'G1 X=LAENGEF300',
        // 5d-72: blanks in a formula.
        'X=10 * 3 F=300 + R1',
        'X=10 DIV 3 Y5',
      ],
    ],
    [
      'fagor-8065',
      ['nc/fagor-8065'],
      [
        'N10: G91 Z-5',
        '/N20: [B] X1',
        'LL SUB1',
        'L C:\\DIR\\SUB1.NC ; COMMENT',
        '#CALL AX [V1,4,Y] ORGOF FIXOF',
        '#RPT[N1,N2,3]',
        '#RPT [[BEGIN],[END]]',
        '$GOTO N90:',
        '$FOR P1=1,P3,1',
        'G1 XP120 Z-P121 F1000',
        'P120= P100*COS [P101] P121=P100*SIN [P101]',
        'X2=100 S1=500 M3.S1 M19.POS.S2 M41.S',
        'S1.POS=60',
        'V.[2].TM.MZMODE=1 V.A.ORGT[1].X=12.5',
        'P1=800 "START" F450',
        '#MSG ["TOOL \\"T1\\" ; ] IS (WORN)"] ; X',
        '#PATH ["C:\\Cnc8070\\Users\\"] ; X',
        '#DEF "M2"="SIN [\\"M1\\"]" "S"="M5"',
        'T3 M6 POS24 MZ1',
        'G01G91X10F200',
        '#ROTATEMZ1 P5',
        'GP0 XP0 SP10 MP4',
        '#CS NEW KEEP [3] [MODE 1,2]',
        '#PROBE 1 X10 Z-3',
        '#LINK [X,U][Y,V,0.5]',
        '#HSC ON [FAST, E 0.05]',
        'MG183 A1',
        'G131 80 X50',
        'X[P1*2] Y-[P3+1] F[P2]',
        '$4A + $4AF',
      ],
    ],
    ['sinumerik-mill', ['nc/sinumerik-mill', 'nc/owner-public/sinumerik-mill'], ['GOTOF SKIPSIM', 'DEF INT A,B', 'TRAORI']],
  ] as [string, string[], string[]][]
).map(([id, fixtures, extra]) => {
  const raw = BUILTIN_PROFILE_JSON.find((entry) => (entry as { id?: string }).id === id);
  if (!raw) throw new Error(`no built-in profile ${id}`);
  const checked = validateProfile(raw);
  if (!checked.ok) throw new Error(`${id} does not validate: ${checked.errors.join('; ')}`);
  const profile = checked.profile;
  const db = unionCodeDb(variantDialects(profile).map((dialect) => RESOLVED[dialect] ?? emptyCodeDb(dialect)));
  return {
    id,
    profile,
    db,
    cp: compileProfile(profile),
    grammar: generateGrammar(profile, db) as unknown as MonarchLike,
    fixtures,
    extra,
  };
});

export function corpus(dialect: Dialect): { line: string; prev?: LineState }[] {
  const golden = JSON.parse(
    readFileSync(fileURLToPath(new URL(`../../../../tests/fixtures/tokens/${dialect.id}.json`, import.meta.url)), 'utf8'),
  ) as { line: string; prev?: LineState }[];
  const lines: { line: string; prev?: LineState }[] = [];
  const seen = new Set<string>();
  const add = (line: string, prev: LineState | undefined, shape: boolean): void => {
    if (line.length > 400) return;
    // The lines of the fixtures are many (a CAM program repeats its blocks with other numbers):
    // one line per shape, the digits of a run counting as one.
    const key = `${prev?.continuation === true ? '~' : ''}${prev?.comment === true ? '#' : ''}${shape ? line.replace(/\d+/g, '0') : line}`;
    if (seen.has(key)) return;
    seen.add(key);
    lines.push({ line, prev });
  };
  for (const entry of golden) add(entry.line, entry.prev, false);
  for (const line of dialect.extra) add(line, undefined, false);
  for (const dir of dialect.fixtures) {
    for (const rel of listFixtures(dir)) {
      const opened = openFixture(rel);
      if (opened.refused !== null) continue;
      let state: LineState | undefined;
      for (const line of opened.text.split('\n')) {
        add(line, state, true);
        state = tokenizeLine(line, dialect.cp, state).state;
      }
    }
  }
  return lines;
}
