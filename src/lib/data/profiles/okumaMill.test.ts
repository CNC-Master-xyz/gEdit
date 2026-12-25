// What the shipped Okuma machining-centre profile decides about a file (D7.1,
// docs/planning/more-dialects.md; facts: docs/planning/syntax/syntax-okuma-mc.md).
//
// `okuma-osp-mill` is a child of the lathe profile `okuma-osp` (AD-16): the same language, the
// same header and extensions, another machine. What it changes, a machinist sees:
//
//   1. **Which of the two Okuma profiles?** The two share every Okuma marker, `G15 H1` among
//      them (a lathe can have it as an option), so only a word that a machining centre alone
//      writes decides: `G54`-`G59` with `H` (a tool length offset), `G16 H0` with an axis, a
//      drilling cycle with `R` and `M52`-`M54`, an area word. Such a word weighs little more
//      than the lathe profile gives the line: it separates the two Okuma profiles and does not
//      pull a Fanuc program over (`G54 H1`). On every other line the child scores what its
//      parent scores, or less (but for a block name of five characters), so a program without such a word ties at best and the tie goes
//      to the lathe (`detect.priority` -2 here, -1 there). A lathe word (a six-digit `T`,
//      `G50 S`, `G96 S`, `SB=` with a driven-tool code or a move, a LAP call, an arc with `L`,
//      a thread or turret tapping cycle) is a veto and takes the machining centre out.
//   2. **When does the tool change?** At `M06`, or at another tool-change code of the control
//      (`M67`, `M70`, `M71`, `M77`, `M172`, `M177`), with the `T` of that block or the last one
//      before it. A `T` alone prepares the next tool; on the lathe `T0202` is the change.
//   3. **What is a contour call?** Nothing: `G85`-`G88` are boring cycles here. As on the
//      lathe they would make renumbering follow an `N` that is not a reference.
//   4. **What are the numbers and the state at the start?** `G17`, `G94`, `G90` and one unit
//      system of four. All of it is a setting of the machine (verify): the manuals name the
//      parameters, and no machine of the owner's has confirmed them.

import { describe, expect, it } from 'vitest';
import { applyMachine, noMachine } from '$lib/core/machines/effective';
import { emptyCodeDb } from '$lib/core/codes/load';
import { modalGroupsOf, resolveCodeDbs } from '$lib/core/codes/resolve';
import { maskComments } from '$lib/core/nc/mask';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import { compileProfile } from '$lib/core/profiles/compile';
import { detectProfile, detectResult, detectScores } from '$lib/core/profiles/detect';
import { OutlineIndex } from '$lib/core/profiles/outline';
import { validateProfile } from '$lib/core/profiles/validate';
import { renumber } from '$lib/core/transforms/renumber';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { listFixtures, openFixture } from '../../../../tests/unit/helpers/fixtures';
import type { CompiledProfile } from '$lib/core/profiles/types';

const MILLING = 'okuma-osp-mill';
const TURNING = 'okuma-osp';
const FANUC = 'fanuc-gcode';

/** The distance the detection gate asks for between the winner and the runner-up. */
const MIN_MARGIN = 3;

const BUILTINS: CompiledProfile[] = BUILTIN_PROFILE_JSON.map((raw) => {
  const checked = validateProfile(raw);
  if (!checked.ok) throw new Error(`a built-in profile does not validate: ${checked.errors.join('; ')}`);
  return compileProfile(checked.profile);
});

function compiled(id: string): CompiledProfile {
  const found = BUILTINS.find((cp) => cp.profile.id === id);
  if (!found) throw new Error(`no profile ${id}`);
  return found;
}

const mill = compiled(MILLING);
const turn = compiled(TURNING);

function readFixture(rel: string): string {
  const opened = openFixture(rel);
  if (opened.refused !== null) throw new Error(`${rel} was refused: ${opened.refused}`);
  return opened.text;
}

/** One profile's score for a text, through the detection the app uses. */
const score = (id: string, path: string | null, text: string): number => detectScores([compiled(id)], path, text)[0];
const lineScore = (id: string, line: string): number => score(id, null, line);

/** Every Okuma fixture, by the folder that names its profile. */
const OKUMA = [...listFixtures('nc'), ...listFixtures('channels/nc')].filter((rel) =>
  /\/(?:okuma|okuma-osp|okuma-osp-mill)\//.test(rel),
);
/** The milling program with no word that only a machining centre writes. */
const NO_MARKER = 'nc/okuma-osp-mill/k02-no-marker.MIN';
/** The one lathe fixture without a lathe word: its header is all it says. */
const NEUTRAL = [NO_MARKER, 'nc/okuma/o06-nend-comment.MIN'];
const wantOf = (rel: string): string => (/\/okuma-osp-mill\//.test(rel) && rel !== NO_MARKER ? MILLING : TURNING);

// ---------------------------------------------------------------------------
// 1. Which of the two Okuma profiles
// ---------------------------------------------------------------------------

describe('machining centre against lathe', () => {
  it('has the programs of both machines', () => {
    expect(OKUMA.filter((rel) => wantOf(rel) === MILLING)).toEqual([
      'nc/okuma-osp-mill/detect-okuma-osp-mill.txt',
      'nc/okuma-osp-mill/k01-bracket.MIN',
      'nc/owner-public/okuma-osp-mill/2.5D_MILLING.min',
      'nc/owner-public/okuma-osp-mill/5X_MILLING.min',
      'nc/owner-public/okuma-osp-mill/DRILLING.min',
    ]);
    expect(OKUMA.filter((rel) => wantOf(rel) === TURNING).length).toBeGreaterThanOrEqual(12);
    expect(OKUMA).toContain('nc/owner-public/okuma-osp/TURN.min');
  });

  it.each(OKUMA)('%s opens with the right one, whatever it is called and whatever was open before', (rel) => {
    const text = readFixture(rel);
    const want = wantOf(rel);
    const other = want === MILLING ? TURNING : MILLING;
    for (const path of [`/work/${rel}`, '/work/prog.nc', '/work/prog.min', null]) {
      for (const fallback of [FANUC, MILLING, TURNING]) {
        expect(detectProfile(BUILTINS, path, text, fallback), `${String(path)} after ${fallback}`).toBe(want);
      }
      const margin = score(want, path, text) - score(other, path, text);
      if (NEUTRAL.includes(rel)) expect(margin, `${rel}: a tie`).toBe(0);
      else expect(margin, `${rel} ${String(path)}`).toBeGreaterThanOrEqual(20);
    }
  });

  it('takes the machining centre out of every lathe program that writes a lathe word', () => {
    for (const rel of OKUMA.filter((r) => wantOf(r) === TURNING && !NEUTRAL.includes(r))) {
      expect(score(MILLING, `/work/${rel}`, readFixture(rel)), rel).toBe(0);
    }
  });

  it('gives a tie to the lathe by priority: gEdit does not guess a machining centre', () => {
    expect([mill.profile.detect.priority, turn.profile.detect.priority]).toEqual([-2, -1]);
    const text = readFixture(NO_MARKER);
    // The words are milling ones to a reader: `G17`, `T1 M6`, a cycle with `R`, `G15 H1`.
    expect(text).toMatch(/G15 H1/);
    expect(text).toMatch(/T1 M6/);
    expect(text).toMatch(/G81 X20\. Y15\. Z-12\. R3\./);
    expect(score(MILLING, null, text)).toBe(score(TURNING, null, text));
    // One tool length offset decides it.
    expect(detectProfile(BUILTINS, null, text.replace('N70 Z5.', 'N70 G56 Z5. H1'), TURNING)).toBe(MILLING);
  });

  it('scores the words only a machining centre writes above the lathe profile', () => {
    for (const line of [
      'N60 G56 H1', 'G56H12', 'N60 G56 Z100. H1', 'G54 X-10.5 H3', 'G059 H1',
      // The control's block form: any words between the code and `H`, and an expression behind it.
      'G0 G90 G56 X0 Y0 Z100. H1', 'G81 G56 X0 Y0 R3. Z-5. F100 H1', 'G56 X10. Y10. Z50. H1', 'G56 Z50. S3000 H1',
      'G56 H=VC1', 'G56 Z=VC2 H1',
      'G16 H0 Z1000.', 'N2130 G16 H0 X0 Y0', 'G16 X0 Y0 H0', 'G16 H0 Z=VC1',
      'N110 G81 Z-4.887 R52. P0 F637 M54', 'G73 Z-5. R3. Q2. M52', 'N10 G85 X1. Y1. Z-5. R3. F50 M53', 'G76 R3. Q.2 M54',
      'OMIT R3', 'FMILR X0 Y0 Z0', 'PMIL X0 Y0', 'RMILO X0 Y0',
    ]) {
      expect(lineScore(MILLING, line), line).toBeGreaterThan(lineScore(TURNING, line));
    }
  });

  it('never scores any other line above the lathe profile, so a program without such a word stays there', () => {
    // The two offset rules and the two `G16` rules, the return level and the area words.
    const decisive = mill.re.detectContent.filter((rule) => /G0\*5(?:6|\[4-9\])|G0\*16|M0\*5\[2-4\]|FMIL/.test(rule.re.source));
    expect(decisive).toHaveLength(6);
    // One line per shape: a program repeats its blocks with other numbers.
    const lines = new Map(OKUMA.flatMap((rel) => readFixture(rel).split(/\r?\n/)).map((line) => [line.trim().replace(/\d/g, '0'), line.trim()]));
    for (const line of [
      ...lines.values(),
      'N20 G15 H1', 'G16 H2', 'G56', 'G56 X10.', 'G56 G43 Z50. H1', 'T1 M6', 'G81 X1. R3. F100', 'G81 X1. M54', 'G71 Z50.',
      '(G56 H1)', 'G0 X1. (G81 R3. M54)', 'ARC X0 Y0', 'G16 H0', 'VC1=5', '& LONG=60', '$ X10.', 'NCYL G81 X1.',
      'G56 HA=1', 'SB=5', 'HP=5', 'G0 G50 S3000 M3',
    ]) {
      if (decisive.some((rule) => rule.re.test(line))) continue;
      expect(lineScore(MILLING, line), line).toBeLessThanOrEqual(lineScore(TURNING, line));
    }
  });

  it.each([
    ['a tool word with a nose radius offset', 'N10 T010101'],
    ['a spindle limit', 'N10 G50 S2000'],
    ['a cutting speed', 'N10 G96 S180 M3'],
    ['a driven-tool speed', 'N10 SB=1200 M13'],
    ['a contour call', 'N10 G85 NLAP1 D2 F0.3'],
    ['an arc with its radius in L', 'N10 G2 X50 Z-10 L5 F0.1'],
    ['a thread cycle', 'N10 G71 X27.55 Z-30 B60 D0.7 U0.1 H2.45 L2 F2'],
    ['a turret tapping cycle', 'N10 G77 X0 Z-20 K5 F1.25'],
  ])('is vetoed by %s, and not in a comment', (_what, line) => {
    const program = ['G15 H1', 'G56 H1', 'G16 H0 Z1000.', line].join('\n');
    expect(score(MILLING, '/work/a.min', program)).toBe(0);
    expect(detectProfile(BUILTINS, '/work/a.min', program, MILLING)).toBe(TURNING);
    const inComment = program.replace(line, `(${line})`);
    expect(detectProfile(BUILTINS, '/work/a.min', inComment, TURNING)).toBe(MILLING);
  });

  // Each line is legal on the machining centre (OSP-P200M, MG33-018-R11) and has the letters of
  // a lathe word (NC review, blocker 1).
  it.each([
    ['a local variable SB (p. 208, 291)', 'SB=5'],
    ['SB handed to a subprogram', 'N50 CALL O2 SB=5'],
    ['SB handed to a subprogram, with a move', 'MODIN O2 SB=5 X1.'],
    ['SB in a macro call', 'G111 X1. SB=5'],
    ['NCYL in a cycle block (p. 124)', 'G85 NCYL X10. Y10. Z-5. R3. F50'],
    ['NCYL in a cycle block without a hole position', 'G86 NCYL X1.'],
    ['NOEX in a cycle block (p. 124)', 'G85 NOEX X10.'],
    ['scaling off among other G codes (p. 66)', 'N10 G17 G40 G80 G50 S5000'],
    ['scaling off in a rapid move', 'G0 G50 S3000 M3'],
    ['scaling off with the spindle start', 'G50 S3000 M3'],
    ['the return level', 'G71 Z50.'],
  ])('is not vetoed by %s', (_what, line) => {
    const program = ['O1', 'N10 G15 H1', 'N20 T1 M6', 'N30 G56 H1', 'N40 G16 H0 Z1000.', line].join('\n');
    expect(detectProfile(BUILTINS, '/work/a.min', program, TURNING)).toBe(MILLING);
    // And the line is no point for the lathe: one marker in the control's long form is enough.
    const short = ['O1', 'N10 G15 H1', 'G0 G90 G56 X0 Y0 Z100. H1', line].join('\n');
    expect(detectProfile(BUILTINS, '/work/a.min', short, TURNING)).toBe(MILLING);
  });

  it('still takes the driven-tool speed of a lathe for one, with its M code, a G code or an axis word', () => {
    for (const line of ['SB=1200 M13', 'M14 SB=600', 'N10 G94 X50 SB=1200', 'G0 X0 SB=900', 'G101 X20 C90 SB=800 M13', 'SB=1200 Z-5']) {
      expect(score(MILLING, '/work/a.min', `G56 H1\n${line}\n`), line).toBe(0);
    }
  });

  it.each([
    'G0 G90 G56 X0 Y0 Z100. H1', 'G81 G56 X0 Y0 R3. Z-5. F100 H1', 'G56 Z50. S3000 H1', 'G56 H=VC1', 'G56 Z=VC2 H1', 'G16 X0 Y0 H0',
  ])('opens a program whose only marker is %s as a milling one', (line) => {
    expect(detectProfile(BUILTINS, '/work/a.min', `O1\nN10 G15 H1\nN20 T1 M6\n${line}\n`, TURNING)).toBe(MILLING);
  });

  it.each(['G54 H1', 'G55 H2 D1', 'G54 X0 H90', 'G56 X0 H1'])('leaves a Fanuc program with the one line %s to Fanuc', (line) => {
    // `H` without `G43` in its block is rare on a Fanuc mill and legal while `G43` is active.
    const program = ['%', 'O0001', 'N10 G21 G17 G40 G49 G80', 'N20 T1 M6', line, 'N30 G43 Z50. H1', 'N40 G1 X10. F200', 'M30'].join('\n');
    expect(detectProfile(BUILTINS, '/work/a.nc', program, FANUC)).toBe(FANUC);
    expect(score(FANUC, '/work/a.nc', program) - score(MILLING, '/work/a.nc', program)).toBeGreaterThanOrEqual(MIN_MARGIN);
    // The same line for every tool changes nothing: each tool brings its own Fanuc words.
    const tool = (n: number): string => [`N${n}0 T${n} M6`, `N${n}1 G54 X0 Y0 H${n}`, `N${n}2 G43 Z50. H${n}`, `N${n}3 G1 Z-5. F200`].join('\n');
    expect(detectProfile(BUILTINS, null, ['%', 'O0001', ...[1, 2, 3, 4, 5, 6].map(tool), 'M30'].join('\n'), MILLING)).toBe(FANUC);
  });

  it('gives a hole pattern the same weight in both profiles: the P300 lathe has them too', () => {
    // OSP-P300 special machine functions LG32-164-R30, chapter 41 (p. 333-337).
    for (const line of [
      'BHC X0 Y0 I25 J0 K6', 'GRDX X0 Y0 I10. J10. K3 P2', 'GRDY X0 Y0', 'DGRDX X0', 'DGRDY X0', 'LAA X0 Y0 I10. K3 J45.', 'SQRX I1.',
      'SQRY X0 Y0', 'ARC X0 Y0 I10 Q10 K5 J0', 'RSTRT R4',
    ]) {
      expect(lineScore(MILLING, line), line).toBe(100);
      expect(lineScore(TURNING, line), line).toBe(100);
    }
    const lathe = 'O1\nG15 H1\nT0101\nG0 X100 Z100\nG137 C0\nG101 X10\nBHC X0 Y0 I25 J0 K6\nM2\n';
    expect(detectProfile(BUILTINS, '/work/a.min', lathe, MILLING)).toBe(TURNING);
    expect(detectProfile(BUILTINS, '/work/a.sub', 'O1\nBHC X0 Y0 I25 J0 K6\nRTS\n', MILLING)).toBe(TURNING);
  });

  it('matches every content rule on some Okuma fixture line', () => {
    const own = OKUMA.flatMap((rel) => readFixture(rel).split(/\r?\n/)).map((line) => line.trim());
    // No program of ours writes these; the tests above hold them.
    own.push('G16 X0 Y0 H0', 'PMIL X0 Y0');
    for (const rule of mill.re.detectContent) {
      expect(own.some((line) => rule.re.test(line)), `${rule.re.source} matches no fixture line`).toBe(true);
    }
  });

  it('never outscores another control on its own file, a Fanuc program saved as .MIN among them', () => {
    const others = listFixtures('nc').filter((rel) => {
      if (OKUMA.includes(rel)) return false;
      const opened = openFixture(rel);
      return opened.refused === null && !detectResult(BUILTINS, `/work/${rel}`, opened.text, FANUC).uncertain;
    });
    expect(others).toContain('nc/fanuc/f08-tapping.MIN');
    for (const rel of others) {
      const text = readFixture(rel);
      const all = detectScores(BUILTINS, `/work/${rel}`, text);
      if (Math.max(...all) === 0) continue;
      expect(detectProfile(BUILTINS, `/work/${rel}`, text, MILLING), rel).not.toBe(MILLING);
      expect(Math.max(...all) - score(MILLING, `/work/${rel}`, text), rel).toBeGreaterThanOrEqual(MIN_MARGIN);
    }
    // Fanuc's own spellings are no Okuma marker: a work offset with its length offset, and
    // polar coordinates.
    for (const line of ['G56 G43 Z50. H1', 'G43 H1 Z50. G56', 'G54 X0 Y0 G43 Z50. H1', 'G16 X50. Y30.', 'N10 G15', 'G54 X0 Y0']) {
      expect(lineScore(MILLING, line), line).toBeLessThanOrEqual(1);
    }
  });

  it('reads a long line in time proportional to its length, with every rule', () => {
    const cost = (re: RegExp, line: string): number => {
      let best = Infinity;
      for (let run = 0; run < 3; run++) {
        const started = performance.now();
        re.test(line);
        best = Math.min(best, performance.now() - started);
      }
      return best;
    };
    const rules = [
      ...mill.re.detectContent.map((rule) => rule.re),
      ...mill.re.detectVetoes,
      ...mill.re.outline.map((rule) => rule.re),
      mill.re.toolTrigger,
      mill.re.tool,
      ...(mill.re.toolIgnore ? [mill.re.toolIgnore] : []),
    ];
    for (const re of rules) {
      for (const unit of [' ', 'A', 'NA ', 'IF [', 'G56 ', 'G16 H0 ', 'G81 R3 ', 'T1 ', 'T0', 'M54 ', 'VC1', '$ ', 'M06 ', 'G50 ', 'G50 S1 ', 'SB=', 'SB=1 G111 ', 'H0 ', 'BHC ', 'NCYL ']) {
        const short = cost(re, unit.repeat(4000 / unit.length));
        const long = cost(re, unit.repeat(32000 / unit.length));
        expect(long, `${re.source} on "${unit}"`).toBeLessThan(Math.max(50, 24 * short));
      }
    }
  });
});

// ---------------------------------------------------------------------------
// 2. The tool change
// ---------------------------------------------------------------------------

describe('the tool change', () => {
  function toolRows(cp: CompiledProfile, lines: string[]): [number, string | undefined][] {
    const index = new OutlineIndex(cp);
    index.reset(lines);
    return index
      .items()
      .flatMap((item) => [item, ...(item.children ?? [])])
      .filter((item) => item.kind === 'tool')
      .map((item) => [item.line, item.tool]);
  }

  it('is M06, with the T of its block or the last one before it', () => {
    expect(mill.profile.toolCall.toolFrom).toBe('same-line-or-last');
    expect(
      toolRows(mill, ['N10 T1 M6', 'N20 T2', 'N30 S3000 M3', 'N40 M06', 'N50 T3', 'N60 T0012 M6', 'M6 T7', 'N80T9M6', '/N90 T4 M6']),
    ).toEqual([
      [1, '1'],
      [4, '2'],
      [6, '0012'],
      [7, '7'],
      [8, '9'],
      [9, '4'],
    ]);
  });

  it('is every tool-change code of the control, but M66, which keeps the tool', () => {
    // OSP-P200M p. 282-286: M67 the other spindle takes another tool, M70/M71 by hand, M77 the
    // horizontal spindle, M172 a long tool, M177 in the angle attachment.
    expect(toolRows(mill, ['T1 M6', 'T2', 'M77', 'T3', 'M6'])).toEqual([[1, '1'], [3, '2'], [5, '3']]);
    expect(toolRows(mill, ['T1 M6', 'T2 M177'])).toEqual([[1, '1'], [2, '2']]);
    expect(toolRows(mill, ['T4 M172', 'T5 M70', 'T6 M71', 'T7 M67', 'T8 M06'])).toEqual([[1, '4'], [2, '5'], [3, '6'], [4, '7'], [5, '8']]);
    expect(toolRows(mill, ['T1 M66', 'T2 M670', 'T3 M7', 'T4 M170', 'T5 M171', 'T6 M173', 'T7 M72'])).toEqual([]);
  });

  // T0 (verify): the manual gives the range 0 to 9999 and does not say what 0 does (p. 68).
  it('is no change on a T alone, on M60 or in a comment, and T0 with M06 gives no row (verify)', () => {
    expect(toolRows(mill, ['T1', 'N20 T2 S500 M3', 'N30 M60', 'N40 M61', '(T5 M6)', 'N50 G0 X1. M8 (M6)'])).toEqual([]);
    expect(toolRows(mill, ['N10 T0 M6', 'N20 T00 M06'])).toEqual([]);
    expect(toolRows(mill, ['N10 T1 M6', 'N20 T0', 'N30 M6'])).toEqual([[1, '1']]);
  });

  it('reads a tool number of one to four digits, not the turret words of the lathe', () => {
    const tool = (line: string): string | undefined => mill.re.tool.exec(maskComments(line, mill))?.groups?.tool;
    for (const [line, want] of [['T1', '1'], ['T12 M6', '12'], ['T0101 M6', '0101'], ['T1234 M6', '1234']]) expect(tool(line), line).toBe(want);
    for (const line of ['T12345 M6', 'T010101', 'OUT1', '(T1)']) expect(tool(line), line).toBeUndefined();
    // With two in the block of the change the last one counts (syntax-okuma-mc.md §4).
    expect(tool('T1 M6 T2')).toBe('2');
  });

  it('lists the tools of the owner\'s programs, where the lathe rule listed every prepared one or none', () => {
    const rows = (rel: string) => toolRows(mill, readFixture(`nc/owner-public/okuma-osp-mill/${rel}`).split(/\r?\n/));
    expect(rows('2.5D_MILLING.min')).toEqual([[6, '1'], [222, '2'], [638, '3'], [747, '4']]);
    expect(rows('5X_MILLING.min')).toEqual([[6, '1']]);
    expect(rows('DRILLING.min')).toEqual([[6, '1'], [73, '2'], [4982, '3'], [5008, '5'], [5027, '4']]);
  });
});

// ---------------------------------------------------------------------------
// 3. References, arcs and the program map
// ---------------------------------------------------------------------------

describe('what a word means on a machining centre', () => {
  it('follows no contour call: G85-G88 are boring cycles', () => {
    const rules = mill.profile.numbering.references ?? [];
    expect(rules.map((rule) => rule.trigger)).toEqual(['(?<![A-Z])GOTO(?![A-Z0-9])', '(?<![A-Z])IF(?![A-Z0-9])']);
    const fires = (cp: CompiledProfile, line: string): boolean => cp.re.references.some((rule) => rule.trigger.test(line));
    for (const code of ['G85', 'G86', 'G87', 'G88', 'G085']) {
      expect(fires(mill, `${code} X1. Y1. Z-5. R3.`), code).toBe(false);
      expect(fires(turn, `${code} N100 D2`), code).toBe(true);
    }
    expect(fires(mill, 'IF [VC1 LT 3] N100')).toBe(true);
    expect(fires(mill, 'GOTO N100')).toBe(true);
  });

  it('renumbers a program with a boring cycle and a jump: the jump follows, the cycle stays', () => {
    const lines = ['N1 VC1=0', 'N2 G85 X1. Y1. Z-5. R3. F50 M54', 'N3 VC1=VC1+1', 'N4 IF [VC1 LT 3] N2', '& LONG=5', 'N5 M2'];
    const result = renumber.run(lines, {
      cp: mill,
      codes: emptyCodeDb('none'),
      options: { start: 10, step: 10 },
      firstLine: 1,
      machine: noMachine(mill.profile),
    });
    expect(result.lines).toEqual([
      'N10 VC1=0',
      'N20 G85 X1. Y1. Z-5. R3. F50 M54',
      'N30 VC1=VC1+1',
      'N40 IF [VC1 LT 3] N20',
      '& LONG=5',
      'N50 M2',
    ]);
  });

  it('reads arcs with I, J and K or R, on plain coordinates', () => {
    expect(mill.profile.addresses?.axes).toEqual(['X', 'Y', 'Z', 'A', 'B', 'C', 'U', 'V', 'W']);
    expect(mill.profile.addresses?.arcCenter).toEqual(['I', 'J', 'K']);
    expect(turn.profile.addresses?.arcCenter).toEqual(['I', 'K']);
    // Merging takes a list whole, so a list left out would still be the lathe's.
    expect(mill.profile.addresses?.diameter).toEqual([]);
    expect(turn.profile.addresses?.diameter).not.toEqual([]);
    const words = (line: string) => tokenizeLine(line, mill).tokens.filter((token) => token.kind === 'word').map((token) => `${token.address}:${token.valueText}`);
    expect(words('G2 X10. Y20. R5.')).toEqual(['G:2', 'X:10.', 'Y:20.', 'R:5.']);
    expect(words('G3 X10. Y20. I-5. J0')).toEqual(['G:3', 'X:10.', 'Y:20.', 'I:-5.', 'J:0']);
  });

  it('reads the keyword VSET before the system variables, and VC1 as a common variable', () => {
    const kinds = (line: string) => tokenizeLine(line, mill).tokens.filter((token) => token.kind !== 'whitespace').map((token) => `${token.kind}:${token.text}`);
    expect(kinds('VSET')).toEqual(['keyword:VSET']);
    expect(kinds('VC1=VZOFX')).toEqual(['variable:VC1', 'operator:=', 'variable:VZOFX']);
  });

  it('takes a name of five characters behind N, the lathe four', () => {
    // OSP-P200M p. 14: "bis zu fünf Zeichen".
    expect(mill.profile.syntax.sequenceNameLength).toBe(5);
    expect(turn.profile.syntax.sequenceNameLength).toBeUndefined();
    const labels = (line: string, cp = mill) => tokenizeLine(line, cp).tokens.filter((token) => token.kind === 'label').map((token) => token.address);
    for (const line of ['NSTART G0 X1.', 'GOTO NSTART', 'IF [VC1 LT 3] NSTART', '/NSTART']) {
      expect(labels(line), line).toEqual(['START']);
      expect(labels(line, turn), line).toEqual([]);
    }
    expect(labels('NLOOP G0 X1.')).toEqual(['LOOP']);
    expect(labels('NSTARTS G0 X1.')).toEqual([]);
    // Detection knows them as well: a name and a jump the lathe does not have.
    for (const line of ['NSTART G0 X1.', 'IF [VC1 LT 3] NSTART', 'IF [VC1 LT 3] N10000']) {
      expect(lineScore(MILLING, line), line).toBeGreaterThan(lineScore(TURNING, line));
    }
  });

  it('lists no command as a named block: NOEX, NCYL and NMSG', () => {
    const names = (cp: CompiledProfile, lines: string[]) => {
      const index = new OutlineIndex(cp);
      index.reset(lines);
      return index.items().flatMap((item) => [item, ...(item.children ?? [])]).map((item) => `${item.line} ${item.kind}`);
    };
    expect(names(mill, ['NOEX VC1=5', 'NCYL X10. Y10.', 'NMSG', 'NCYL X1. M2', 'NCYL1 X1.', 'NSTART X1.'])).toEqual(['4 end', '5 label', '6 label']);
    // The lathe has NOEX; the other two are names there.
    expect(names(turn, ['NOEX V1=5', 'NOEX1 X1', 'NCYL X1'])).toEqual(['2 label', '3 label']);
  });

  it('lists the program, a named block, calls and the end in the map, and no lathe macro as a call', () => {
    const index = new OutlineIndex(mill);
    index.reset(['O1000', 'N10 CALL O2000 Q1', 'NLOOP G0 X1.', 'N20 MODIN O3000', 'N30 G116', 'N40 M203', 'N50 G171 X1.', 'N60 M2', 'O2000', 'NEND RTS']);
    const rows = index.items().flatMap((item) => [item, ...(item.children ?? [])]).map((item) => `${item.line} ${item.kind}`);
    expect(rows).toEqual([
      '1 program', '2 subprogram-call', '3 label', '4 subprogram-call', '5 subprogram-call', '6 subprogram-call', '8 end', '9 program', '10 end',
    ]);
  });
});

// ---------------------------------------------------------------------------
// 4. The state at the start and the machine parameters
// ---------------------------------------------------------------------------

describe('what the profile assumes about the machine', () => {
  const decl = mill.profile.machineParams;

  it('starts in G17 with feed per minute and absolute positions, and X is no diameter', () => {
    // A setting of the machine (syntax-okuma-mc.md §3): verify.
    expect(mill.profile.modal?.initial).toEqual({ plane: 'G17', feedmode: 'G94', distance: 'G90' });
    expect(turn.profile.modal?.initial).toEqual({ plane: 'G18', feedmode: 'G95', distance: 'G90' });
    expect(decl?.diameter).toBe('off');
    expect(applyMachine(mill.profile, noMachine(mill.profile)).profile.modal?.diameter).toBe('off');
  });

  it('offers four ways to read a number, each marked verify with its source', () => {
    const input = decl?.numberInput;
    expect(input?.default).toBe('okuma-1mm');
    expect(input?.presets.map((entry) => [entry.id, entry.value.mode, entry.verify, entry.source])).toEqual([
      ['okuma-1mm', 'calculator', true, 'syntax-okuma-mc.md §5.5'],
      ['okuma-1um', 'scale', true, 'syntax-okuma-mc.md §5.5'],
      ['okuma-10um', 'scale', true, 'syntax-okuma-mc.md §5.5'],
      ['okuma-real', 'increment', true, 'syntax-okuma-mc.md §5.5'],
    ]);
    // Only under the last one does the point change the value.
    for (const entry of input?.presets ?? []) {
      const machine = noMachine(mill.profile);
      machine.params.numberInput = entry.value;
      const applied = applyMachine(mill.profile, machine);
      expect(applied.profile.syntax.decimalPointSignificant, entry.id).toBe(entry.id === 'okuma-real');
      const checked = validateProfile(applied.profile, { applied: true });
      expect(checked.ok, checked.ok ? '' : checked.errors.join('; ')).toBe(true);
    }
  });

  it('reads an angle in 0.001 degree on the 10 µm unit too, and says that feed and dwell are set apart', () => {
    // OSP-P200M p. 27 and 29: the angle is 0.001 or 0.0001 degree, whatever the length unit is;
    // the feed (bits 3.3, 3.4) and the dwell (3.5, 3.7) have parameters of their own.
    const presets = decl?.numberInput?.presets ?? [];
    expect(presets.map((entry) => [entry.id, entry.value.incrementDeg])).toEqual([
      ['okuma-1mm', '1'],
      ['okuma-1um', '0.001'],
      ['okuma-10um', '0.001'],
      ['okuma-real', '0.001'],
    ]);
    for (const entry of presets.filter((preset) => preset.id !== 'okuma-1mm')) {
      expect(entry.label, entry.id).toContain('feed and dwell units are set separately on the machine');
    }
  });

  it('knows no limit of M codes in a block', () => {
    // The manual names none for this control. The field takes a number, so it holds one no block
    // can reach: as many as a block has characters.
    expect(mill.profile.syntax.maxMCodes).toBe(158);
    expect(mill.profile.syntax.maxMCodes).toBe(mill.profile.syntax.maxLineLength);
    expect(turn.profile.syntax.maxMCodes).toBe(8);
  });

  it('inherits none of the lathe\'s machine choices', () => {
    expect(turn.profile.machineParams?.variants?.length).toBeGreaterThan(0);
    expect(decl?.variants).toEqual([]);
    expect(decl?.channels).toEqual({ waitLetters: [], presets: [] });
    // Every modal group it offers is one of its own code file.
    const groups = modalGroupsOf(BUILTIN_CODE_DB_JSON as Record<string, unknown>, mill.profile.codes);
    for (const group of decl?.modalGroups ?? []) expect(groups, group).toContain(group);
    expect(decl?.modalGroups).not.toContain('spindlemode');
  });

  it('is a milling profile with a code set of its own, in the lathe\'s files and language', () => {
    expect(mill.profile.machineType).toBe('mill');
    expect(mill.profile.codes).toBe('okuma-mill');
    expect(resolveCodeDbs(BUILTIN_CODE_DB_JSON)['okuma-mill']).toBeDefined();
    expect(mill.profile.extends).toBe(TURNING);
    expect(mill.profile.grammar).toBe(turn.profile.grammar);
    expect(mill.profile.files.extensions).toEqual(turn.profile.files.extensions);
    expect(mill.profile.files.filterName).toBe('Okuma OSP milling');
    // `N` and five digits here, four on the lathe; `/2` is a skip level.
    expect(mill.profile.numbering.max).toBe(99999);
    expect(mill.profile.syntax.blockSkip?.levels).toBe(true);
  });
});
