// D7.7: the text commands on the Fagor CNC 8065/8070 language. The forms and their manual pages are
// in `docs/planning/syntax/syntax-fagor.md`; every program here is our own. What the commands must
// not do: number a comment, lose the colon of a jump target, change a reference they do not
// understand, or change the letters of a name.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { resolveCodeDbs } from '$lib/core/codes/resolve';
import { compareDefaults, normalizeLines } from '$lib/core/compare';
import { noMachine } from '$lib/core/machines/effective';
import { compileProfile } from '$lib/core/profiles/compile';
import type { Profile } from '$lib/core/profiles/types';
import { t } from '$lib/i18n';
import { blockSkipAdd } from './blockSkip';
import { convertCase } from './convertCase';
import { insertSpaces } from './insertSpaces';
import { removeBlockNumbers } from './removeBlockNumbers';
import { removeComments } from './removeComments';
import { removeSpaces } from './removeSpaces';
import { renumber } from './renumber';
import type { TransformDef } from './types';

const cp = compileProfile(BUILTIN_PROFILE_JSON.find((raw) => (raw as Profile).id === 'fagor-8065') as Profile);
const codes = resolveCodeDbs(BUILTIN_CODE_DB_JSON)['fagor-8065'];

function run(def: TransformDef, lines: string[], over: Record<string, unknown> = {}, place: Record<string, unknown> = {}) {
  const options = Object.fromEntries((def.options?.(cp) ?? []).map((field) => [field.id, (field as { default?: unknown }).default]));
  const ctx = { cp, codes, options: { ...options, ...over }, firstLine: 1, machine: noMachine(cp.profile), ...place } as never;
  const result = def.run(lines, ctx);
  return { ...result, said: t(result.summary.key, result.summary.params), asked: def.preflight?.(lines, ctx) ?? null };
}

const fixture = (name: string): string[] =>
  readFileSync(fileURLToPath(new URL(`../../../../tests/fixtures/nc/fagor-8065/${name}`, import.meta.url)), 'utf8').split('\n');

describe('Renumber', () => {
  it('writes the block numbers and every reference to them, and keeps the colon of a target', () => {
    const { lines } = run(renumber, fixture('f02-jumps.nc'), { start: 100, step: 5 });
    expect(lines).toEqual([
      '%L HOLE_ROW',
      '; WRITTEN FOR GEDIT: jumps, repeats and block numbers',
      'N100 G91',
      'N105 #RPT [N110,N115,3]',
      'N110: G1 X10 F500',
      'N115: G1 X-10',
      'N120 G90',
      'N125 #RET',
      '',
      '%JUMPS',
      'N100 G90 G71 G54',
      'N105 T4 D1 M6',
      'N110 S3000 M3',
      'N115 P1=0 P2=5',
      'N120 LL HOLE_ROW',
      'N125: P1=P1+1',
      'N130 G1 X[P1*10] Y0 F600',
      'N135 $IF P1<P2 $GOTO N125',
      '/N140 $GOTO [FINISH]',
      'N145 G1 Y20',
      'N150 #ABORT N160',
      'N155 [FINISH] G0 Z100',
      'N160: #ABORT OFF',
      'N165 #RPT [[BEGIN1],[END1]]',
      'N170 [BEGIN1] G91 G1 X5',
      'N175 [END1] G90',
      'N180 M30',
      '',
    ]);
  });

  it('numbers nothing inside a comment over several lines, and says so once per comment', () => {
    const before = fixture('f03-comments.nc');
    const { lines, skipped } = run(renumber, before, { start: 100, step: 5 });
    expect(lines.slice(0, 15)).toEqual([
      '%COMMENTS',
      '; WRITTEN FOR GEDIT: every kind of comment',
      'N100 G90 G71 (FIRST BLOCK)',
      'N105 #COMMENT BEGIN',
      'N30 T99 M6',
      'X10 this part is not run ( not closed',
      'G1 X500 S9999 F1',
      '',
      'N30 $GOTO N10',
      'N110 #COMMENT END',
      'N115 T5 D1 ; T7 IS SPARE',
      'N120 M6',
      '#COMMENT BEGIN',
      'Set-up by the night shift.',
      '#COMMENT END',
    ]);
    expect(skipped.filter((row) => row.line === 4 || row.line === 13).map((row) => [row.line, row.message])).toEqual([
      [4, t('ncNumbering.renumber.commentRow', { count: 7 })],
      [13, t('ncNumbering.renumber.commentRow', { count: 3 })],
    ]);
  });

  it('knows N10 and N10: as two blocks: a jump goes to the one with the colon', () => {
    const { lines } = run(renumber, ['%A', 'N10 G90', 'N10: X1', '$GOTO N10', '$GOTO N10:', 'M30'], { start: 1, step: 1 });
    expect(lines).toEqual(['%A', 'N1 G90', 'N2: X1', 'N3 $GOTO N2', 'N4 $GOTO N2:', 'N5 M30']);
  });

  it('follows a jump to a number without a colon, as the older programs write it', () => {
    const { lines } = run(renumber, ['%A', 'N10 G90', 'N20 X1', '$GOTO N20', '#RPT [N10,N20]', 'M30'], { start: 1, step: 1 });
    expect(lines).toEqual(['%A', 'N1 G90', 'N2 X1', 'N3 $GOTO N2', 'N4 #RPT [N1,N2]', 'N5 M30']);
  });

  it('leaves texts and names alone: a number in a message, in a name or in a stored text is none', () => {
    const block = ['%A', 'N10 #MSG ["GO TO N10, $GOTO N20"]', 'N20 LL N10', 'N30 #DEF "GO"="G0 X10"', 'N40 "GO"', 'N50 #EXEC ["N10.NC"]', 'M30'];
    const { lines } = run(renumber, block, { start: 1, step: 1 });
    expect(lines.slice(1, 6)).toEqual(['N1 #MSG ["GO TO N10, $GOTO N20"]', 'N2 LL N10', 'N3 #DEF "GO"="G0 X10"', 'N4 "GO"', 'N5 #EXEC ["N10.NC"]']);
  });

  it('says that the control stops at a number that stands twice, and not that it takes the first', () => {
    const document = ['%A', 'N10: X1', 'N20 X2', 'N30 X3', 'M30'];
    const part = run(renumber, ['N20 X2'], { start: 30, step: 10 }, { firstLine: 3, document });
    const wraps = run(renumber, ['%A', ...Array.from({ length: 12 }, (_, i) => `N${i + 1} X${i}`)], { start: 1, step: 1, max: 9, onOverflow: 'wrap' });
    const said = [...part.warnings, ...wraps.warnings].map((warning) => t(warning.key, warning.params));
    expect(said.filter((text) => text.includes('stops with an alarm'))).toHaveLength(2);
    expect([...said, ...part.skipped.map((row) => row.message)].filter((text) => /takes the first|M99/.test(text))).toEqual([]);
  });
});

/** Programs that Renumber and Remove Block Numbers cannot be sure of: nothing changes, and the line is named. */
const REFUSED: [why: string, reason: string, line: number, program: string[]][] = [
  ['a jump to a calculated number', 'reference', 3, ['%A', 'N10: X1', 'N20 $GOTO N[P1+10]', 'M30']],
  ['a jump to a number in a parameter', 'reference', 3, ['%A', 'N10: X1', 'N20 $GOTO NP1', 'M30']],
  ['a repeat between numbers in parameters', 'reference', 3, ['%A', 'N10: X1', 'N20 #RPT [NP1,N10]', 'M30']],
  ['a repeat with a third number that is a block', 'reference', 3, ['%A', 'N10: X1', 'N20 #RPT [N10,N10,N10]', 'M30']],
  ['a block to go on at that is calculated', 'reference', 3, ['%A', 'N10: X1', 'N20 #ABORT N[P1]', 'M30']],
  ['the contour of a lathe cycle, which S and E name by number', 'reference', 3, ['%A', 'N10 X1', 'N20 G68 X0 Z0 C1 S100 E200', 'M30']],
  ['a stored text with a jump in it', 'reference', 2, ['%A', 'N10 #DEF "BACK"="$GOTO N20"', 'N20 X1', 'N30 "BACK"', 'M30']],
  ['a stored text this program does not define', 'macro', 3, ['%A', 'N10 X1', 'N20 "BACK"', 'M30']],
  ['a stored text that uses one this program does not define', 'macro', 2, ['%A', 'N10 #DEF "A"="G0 \\"BACK\\""', 'N20 "A"', 'M30']],
  ['a stored text behind a keyword', 'macro', 3, ['%A', 'N5: X1', 'N7 $IF P1<4 "JUMP"', 'M30']],
  ['a stored text behind $CASE', 'macro', 3, ['%A', 'N5: X1', '$CASE 1 "JUMP"', 'M30']],
  ['a stored text behind $FOR', 'macro', 3, ['%A', 'N5: X1', '$FOR P1=1,10,1 "JUMP"', 'M30']],
  ['a stored text behind a message', 'macro', 3, ['%A', 'N5: X1', '#MSG ["text"] "JUMP"', 'M30']],
  ['a stored text behind one that is defined', 'macro', 3, ['%A', '#DEF "READY"="G0 X0"', 'N7 "READY" "JUMP"', 'M30']],
  ['a stored text beside a definition', 'macro', 2, ['%A', '#DEF "READY"="G0 X0", "GO"="X1"', 'N7 X1', 'M30']],
  ['a stored text run by #EXBLK', 'reference', 3, ['%A', 'N5: X1', '#EXBLK ["JUMP"]', 'M30']],
  ['a lathe contour in packed words', 'reference', 3, ['%A', 'N1 G0 X50 Z0', 'N2 G68X50Z0C2D1S5E7', 'N5 G1 X20', 'N7 Z-20', 'M30']],
  ['a lathe contour in packed words, G66', 'reference', 2, ['%A', 'G66X50S5E7', 'N5 X1', 'M30']],
  ['a lathe contour behind another G', 'reference', 2, ['%A', 'G90G68X50Z0C2D1S5E7', 'N5 X1', 'M30']],
  ['a lathe contour with the G at the end', 'reference', 2, ['%A', 'X50 S5 E7 G66', 'N5 X1', 'M30']],
  ['a lathe contour with a leading zero', 'reference', 2, ['%A', 'G068 X50 S5 E7', 'N5 X1', 'M30']],
  ['a program that asks for the last block number', 'reference', 3, ['%A', 'N1 G1 X1 F100', 'N8 $IF V.G.BLKN==1 $GOTO N20', 'N20: M30']],
  ['the same, of a channel and inside a word', 'reference', 3, ['%A', 'N1 G1 X1 F100', 'N8 G1X[V.[1].G.BLKN]', 'M30']],
  ['a jump in packed words', 'reference', 3, ['%A', 'N5: X1', '$IF P1==1$GOTON5', 'M30']],
  ['a number of more digits than gEdit reads', 'reference', 3, ['%A', 'N1000000000: G1 X1', 'N1000000001 $GOTO N1000000000', 'M30']],
  ['a block number behind other words', 'numberInBlock', 3, ['%A', 'N10 X1', 'X34 N20 S100', 'M30']],
  ['a comment that nothing closes', 'comment', 3, ['%A', 'N10 X1', 'N20 #COMMENT BEGIN', 'N30 X2', 'M30']],
];

describe('Renumber and Remove Block Numbers refuse, and name the line', () => {
  it.each(REFUSED)('%s', (_why, reason, line, program) => {
    for (const [def, key] of [
      [renumber, 'renumber'],
      [removeBlockNumbers, 'removeBlockNumbers'],
    ] as const) {
      const result = run(def, program);
      expect(result.lines).toEqual(program);
      expect(result.summary.key).toBe(`ncNumbering.${key}.refused.${reason}`);
      expect(result.summary.params?.line).toBe(line);
      expect(result.said).toContain(`line ${line}`);
      expect(result.said).toContain('Nothing was changed.');
    }
  });

  it('Renumber: a number of #ABORT that stands more than once in the file (5d-48)', () => {
    for (const program of [
      ['N500: T1 D1', 'M30', '%MAIN', 'N1 #ABORT N500', 'N2 G1 X1', 'N500 G0 X0', 'N7 M30'],
      ['N500: T1 D1', 'M30', '%MAIN', 'N1 #ABORT N500', 'N500: G0 X0', 'M30'],
      ['N500: T1 D1', '%L SUB', 'N500: X1', 'N1 #ABORT N500', 'M17', '%MAIN', 'M30'],
      ['N500: T1 D1', 'N500: T2 D1', '%MAIN', 'N1 #ABORT N500', 'M30'],
      ['N500 T1 D1', 'M30', '%MAIN', 'N1 #ABORT N500', 'N500 G0 X0', 'M30'],
    ]) {
      const result = run(renumber, program);
      expect(result.lines).toEqual(program);
      expect(result.summary).toEqual({ key: 'ncNumbering.renumber.refused.numberTwice', params: { line: 4, text: 'N1 #ABORT N500' } });
      expect(result.asked).toBeNull();
      // Remove Block Numbers keeps every number that is named, whatever part it stands in.
      expect(run(removeBlockNumbers, program).lines[0]).toBe(program[0]);
    }
  });

  it('follow a stored text that the program defines, also behind a keyword', () => {
    const program = ['%A', 'N1 #DEF "GO"="G0 X0" "UP"="Z9"', 'N2 $IF P1<4', 'N3 "GO" "UP"', 'N4 $ENDIF', 'N5 $CASE 1 "GO"', 'M30'];
    expect(run(renumber, program).lines.slice(1, 6).map((line) => line.split(' ')[0])).toEqual(['N10', 'N20', 'N30', 'N40', 'N50']);
  });

  it('look at the whole program when a part of it is selected', () => {
    const document = ['%A', 'N10: X1', 'N20 X2', 'N30 $GOTO N[P1]', 'M30'];
    const result = run(renumber, document.slice(1, 3), {}, { firstLine: 2, document });
    expect(result.lines).toEqual(document.slice(1, 3));
    expect(result.summary.params?.line).toBe(4);
  });
});

describe('Renumber follows #ABORT into the whole file (5d-48)', () => {
  const one = 'ncNumbering.renumber.numberedAsOne';
  const keys = (result: { warnings: { key: string }[] }): string[] => result.warnings.map((w) => w.key);

  it('a target above the main program: the parts are numbered in one run', () => {
    const result = run(renumber, ['N500: T1 D1', 'M30', '%MAIN', 'N1 #ABORT N500', 'N2 G1 X1', 'N7 M30']);
    expect(result.lines).toEqual(['N10: T1 D1', 'N20 M30', '%MAIN', 'N30 #ABORT N10', 'N40 G1 X1', 'N50 M30']);
    expect(result.asked).toBeNull();
    expect(result.warnings.find((w) => w.key === one)?.params).toEqual({ line: 4, text: 'N1 #ABORT N500' });
  });

  it('a target in a %L part, and one without its colon', () => {
    const result = run(renumber, ['%L SUB', 'N1 X1', 'N500: X2', 'N3 M17', '%MAIN', 'N1 #ABORT N500', 'N2 M30']);
    expect(result.lines).toEqual(['%L SUB', 'N10 X1', 'N20: X2', 'N30 M17', '%MAIN', 'N40 #ABORT N20', 'N50 M30']);
    expect(run(renumber, ['N500 T1 D1', 'M30', '%MAIN', 'N1 #ABORT N500', 'M30']).lines).toEqual(['N10 T1 D1', 'N20 M30', '%MAIN', 'N30 #ABORT N10', 'N40 M30']);
  });

  it('the same number in another part without the colon is no target: the one of the own part is followed', () => {
    const plain = run(renumber, ['%L SUB', 'N1 X1', 'N500 M17', '%MAIN', 'N1 #ABORT N500', 'N500: G0 X0', 'M30']);
    expect(plain.lines).toEqual(['%L SUB', 'N10 X1', 'N20 M17', '%MAIN', 'N10 #ABORT N20', 'N20: G0 X0', 'N30 M30']);
    expect(keys(plain)).not.toContain(one);
  });

  it('a target in its own part: the parts are numbered as one only where another colon would get its number', () => {
    const marked = run(renumber, ['%L SUB', 'N1 X1', 'N2: X2', 'N3 $GOTO N2', 'M17', '%MAIN', 'N1 #ABORT N500', 'N500: G0 X0', 'M30']);
    expect(marked.lines).toEqual(['%L SUB', 'N10 X1', 'N20: X2', 'N30 $GOTO N20', 'N40 M17', '%MAIN', 'N50 #ABORT N60', 'N60: G0 X0', 'N70 M30']);
    expect(keys(marked)).toContain(one);
    // N10: of the first part and N20: of the second one: each part starts over, as before.
    const apart = run(renumber, ['%L SUB', 'N2: X2', 'N3 $GOTO N2', 'M17', '%MAIN', 'N1 #ABORT N500', 'N500: G0 X0', 'M30']);
    expect(apart.lines).toEqual(['%L SUB', 'N10: X2', 'N20 $GOTO N10', 'N30 M17', '%MAIN', 'N10 #ABORT N20', 'N20: G0 X0', 'N30 M30']);
    expect(keys(apart)).not.toContain(one);
  });

  it('without a number to follow, each part starts over as before', () => {
    for (const abort of ['#ABORT OFF', '#ABORT ["OTHER.NC"]', '#ABORT [OUT]']) {
      const result = run(renumber, ['N5: T1 D1', 'M30', '%MAIN', `N1 ${abort}`, 'M30']);
      expect(result.lines).toEqual(['N10: T1 D1', 'N20 M30', '%MAIN', `N10 ${abort}`, 'N20 M30']);
    }
  });

  it('refuses a selection after which the number would stand twice', () => {
    const document = ['N10: T1 D1', 'M30', '%MAIN', 'N1 #ABORT N500', 'N500: X1', 'M30'];
    const bad = run(renumber, document.slice(3), { start: 5, step: 5 }, { firstLine: 4, document });
    expect(bad.lines).toEqual(document.slice(3));
    expect(bad.summary).toEqual({ key: 'ncNumbering.renumber.refused.numberTwiceAfter', params: { line: 4, text: 'N1 #ABORT N500' } });
    const good = run(renumber, document.slice(3), { start: 100 }, { firstLine: 4, document });
    expect(good.lines).toEqual(['N100 #ABORT N110', 'N110: X1', 'N120 M30']);
  });

  it('refuses a selection that writes the number of a target outside it, wherever the #ABORT stands', () => {
    // The #ABORT and its target both stand outside the selection.
    const apart = ['%L SUB', 'N500: #ABORT OFF', 'N510 #RET', '%L OTHER', 'N1: G1 X1', 'N2 $IF P1<3 $GOTO N1', 'N3 #RET', '%MAIN', 'N10 #ABORT N500', 'N20 G1 X5', 'N30 M30'];
    const bad = run(renumber, apart.slice(4, 7), { start: 500 }, { firstLine: 5, document: apart });
    expect(bad.lines).toEqual(apart.slice(4, 7));
    expect(bad.summary).toEqual({ key: 'ncNumbering.renumber.refused.numberTwiceAfter', params: { line: 9, text: 'N10 #ABORT N500' } });
    const good = run(renumber, apart.slice(4, 7), { start: 600 }, { firstLine: 5, document: apart });
    expect(good.lines).toEqual(['N600: G1 X1', 'N610 $IF P1<3 $GOTO N600', 'N620 #RET']);
    // Its number may not stand twice in its own part either.
    const part = ['%MAIN', 'N1 G1 X1', 'N2 #ABORT N1', 'M30'];
    const twice = run(renumber, part.slice(3), { start: 1 }, { firstLine: 4, document: part });
    expect(twice.lines).toEqual(['M30']);
    expect(twice.summary).toEqual({ key: 'ncNumbering.renumber.refused.numberTwiceAfter', params: { line: 3, text: 'N2 #ABORT N1' } });
    // A number that stands nowhere may not come to stand in its own part.
    const none = ['%MAIN', 'N1 #ABORT N500', 'N2 G1 X1', 'M30'];
    expect(run(renumber, none.slice(2), { start: 500 }, { firstLine: 3, document: none }).lines).toEqual(none.slice(2));
    expect(run(renumber, none.slice(2), { start: 600 }, { firstLine: 3, document: none }).lines).toEqual(['N600 G1 X1', 'N610 M30']);
    // A colon beside the plain number would take the #ABORT to another block.
    const taken = ['%MAIN', 'N10 M3 S100', '#ABORT N10', 'N30: G1 X1', 'M30'];
    const other = run(renumber, taken.slice(3), { start: 10 }, { firstLine: 4, document: taken });
    expect(other.lines).toEqual(taken.slice(3));
    expect(other.summary).toEqual({ key: 'ncNumbering.renumber.refused.numberTwiceAfter', params: { line: 3, text: '#ABORT N10' } });
    // With its colon the target stays clear beside a plain number.
    const colon = ['%MAIN', 'N1: G1 X1', 'N2 #ABORT N1', 'M30'];
    expect(run(renumber, colon.slice(3), { start: 1 }, { firstLine: 4, document: colon }).lines).toEqual(['N1 M30']);
    // The block that gets the number is the #ABORT itself.
    const own = ['%L A', 'N10: G1 X1', 'N20 #RET', '%MAIN', 'N50: #ABORT N10', 'N60 G1 X5', 'N70 M30'];
    const same = run(renumber, own.slice(4, 5), { start: 10 }, { firstLine: 5, document: own });
    expect(same.lines).toEqual(own.slice(4, 5));
    expect(same.summary).toEqual({ key: 'ncNumbering.renumber.refused.numberTwiceAfter', params: { line: 5, text: 'N50: #ABORT N10' } });
    expect(run(renumber, own.slice(4, 5), { start: 80 }, { firstLine: 5, document: own }).lines).toEqual(['N80: #ABORT N10']);
  });
});

describe('Remove Block Numbers', () => {
  it('keeps every number that is the target of a jump, a repeat or #ABORT, and no other one, colon or not', () => {
    const { lines } = run(removeBlockNumbers, fixture('f02-jumps.nc'));
    expect(lines.filter((line) => /^\/?N\d/.test(line))).toEqual([
      'N30: G1 X10 F500',
      'N40: G1 X-10',
      // The other program of the file repeats N30 to N40: too much stays, never too little.
      'N30 S3000 M3',
      'N40 P1=0 P2=5',
      'N60: P1=P1+1',
      'N130: #ABORT OFF',
    ]);
    expect(lines).toContain('/$GOTO [FINISH]');
    expect(run(removeBlockNumbers, ['%A', 'N5: G1 X1', 'N7: X2', '$GOTO N7', 'M30']).lines).toEqual(['%A', 'G1 X1', 'N7: X2', '$GOTO N7', 'M30']);
    expect(lines).toContain('[BEGIN1] G91 G1 X5');
  });

  it('leaves the lines of a comment over several lines as they are', () => {
    const { lines } = run(removeBlockNumbers, fixture('f03-comments.nc'));
    expect(lines.slice(3, 10)).toEqual(['#COMMENT BEGIN', 'N30 T99 M6', 'X10 this part is not run ( not closed', 'G1 X500 S9999 F1', '', 'N30 $GOTO N10', '#COMMENT END']);
  });
});

describe('Remove Comments', () => {
  it('takes a comment over several lines out as a whole, and reads both comment signs', () => {
    const { lines } = run(removeComments, fixture('f03-comments.nc'));
    expect(lines).toEqual([
      '%COMMENTS',
      'N10 G90 G71',
      'N20',
      'N40',
      'N50 T5 D1',
      'N60 M6',
      'N70 #MSG ["TOOL %D IN USE; (S500) \\"T9\\"", V.G.TOOL]',
      'N80 #WARNING ["CHECK [CLAMP]"]',
      'N90 #TIME [2]',
      'N100 G4 K1.5',
      'N110 M30',
      '',
    ]);
  });

  it('leaves one that reaches out of the selection or that nothing closes, and says so', () => {
    const document = ['%A', '#COMMENT BEGIN', 'X1 (A)', '#COMMENT END', 'X2 (B)'];
    const part = run(removeComments, document.slice(2), {}, { firstLine: 3, document });
    expect(part.lines).toEqual(['X1 (A)', '#COMMENT END', 'X2']);
    expect(part.skipped.map((row) => row.message)).toEqual([t('ncCleanup.removeComments.keptBlock')]);
    const open = run(removeComments, ['%A', 'X2 (B)', '#COMMENT BEGIN', 'X1 (A)']);
    expect(open.lines).toEqual(['%A', 'X2', '#COMMENT BEGIN', 'X1 (A)']);
  });
});

describe('Insert Spaces, Convert Case, Remove Spaces, Block Skip', () => {
  it('parts packed words and leaves names, texts, formulas and M3.S1 whole', () => {
    const { lines } = run(insertSpaces, ['N10G1X[P1*2]F100', '[LOOP1]T5M6', 'N20#MSG["USE T5M6"]M3.S1', 'XP1Y-P2', 'P1=SIN[30]*2', 'L C:\\A\\T5M6.NC', 'N30:G1X5', '#RPT[N1,N2]', 'SLOT5M6']);
    expect(lines).toEqual(['N10 G1 X[P1*2] F100', '[LOOP1]T5 M6', 'N20 #MSG ["USE T5M6"] M3.S1', 'XP1 Y-P2', 'P1=SIN[30]*2', 'L C:\\A\\T5M6.NC', 'N30: G1 X5', '#RPT [N1,N2]', 'SLOT5M6']);
  });

  it('writes words in the other case and leaves labels, variables, names and texts', () => {
    const lower = ['n10 g1 x5 m3.s1', '[Loop1] v.p.Len=5 #msg ["Part done"]', 'll Slot_x5', '$goto [Loop1]', '#pcall c:\\Sub.nc a5'];
    const upper = ['N10 G1 X5 M3.S1', '[Loop1] v.p.Len=5 #MSG ["Part done"]', 'LL Slot_x5', '$GOTO [Loop1]', '#PCALL c:\\Sub.nc A5'];
    expect(run(convertCase, lower).lines).toEqual(upper);
    expect(run(convertCase, upper, { case: 'lower' }).lines).toEqual(lower);
  });

  it('keeps the name of a variable wherever it stands, and writes P parameters like any word', () => {
    const lower = ['v.p.Len=5', 'g1 x[V.P.Len] f500', 'g1 xV.P.Len', 'y5 z[sin[V.P.Len]*p1]', '$if V.P.Len>4', '#pcall Sub a[V.P.Len]', 'p1=3', 'V.P.M[1][2]=5'];
    const upper = ['v.p.Len=5', 'G1 X[V.P.Len] F500', 'G1 XV.P.Len', 'Y5 Z[SIN[V.P.Len]*P1]', '$IF V.P.Len>4', '#PCALL Sub A[V.P.Len]', 'P1=3', 'V.P.M[1][2]=5'];
    const result = run(convertCase, lower);
    expect(result.lines).toEqual(upper);
    expect(run(convertCase, upper, { case: 'lower' }).lines).toEqual(lower);
    expect(result.skipped.map((row) => row.line)).toEqual([1, 2, 3, 4, 5, 6]);
    for (const row of result.skipped) expect(row.message).toBe(t('ncCleanup.convertCase.nameKept'));
    expect(result.warnings).toEqual([{ key: 'ncCleanup.convertCase.namesKept', params: { count: 6 } }]);
  });

  it('says nothing of a text in quotes, which is never code', () => {
    expect(run(convertCase, ['#msg ["Part done"]', '#MSG ["Part done"]']).skipped).toEqual([]);
  });

  it('asks before it writes lower case, because the manuals do not say that the control reads it', () => {
    expect(run(convertCase, ['G1'], { case: 'lower' }).asked?.key).toBe('ncCleanup.convertCase.lowerNotStated');
    expect(run(convertCase, ['G1']).asked).toBeNull();
  });

  it('leaves a variable with two indices whole', () => {
    expect(run(insertSpaces, ['V.P.M[1][2]=5', 'V.P.A[P[1]]=3']).lines).toEqual(['V.P.M[1][2]=5', 'V.P.A[P[1]]=3']);
  });

  it('does not offer Remove Spaces', () => {
    expect(removeSpaces.available(cp)).not.toBe(true);
  });

  it('puts the skip mark in front of the block number, and none into a comment over several lines', () => {
    expect(run(blockSkipAdd, ['N10 X1', '#COMMENT BEGIN', 'X2', '#COMMENT END', '[A] X3']).lines).toEqual(['/N10 X1', '#COMMENT BEGIN', 'X2', '#COMMENT END', '/[A] X3']);
  });
});

describe('Compare', () => {
  const normal = (lines: string[]) => normalizeLines(lines, cp, compareDefaults(cp.profile)).text;
  it('sees no difference in block numbers, blanks and comments, also in one over several lines', () => {
    expect(normal(['N10 G1 X10', '#COMMENT BEGIN', 'X1', '#COMMENT END', 'X2'])).toEqual(
      normal(['N20: G1  X10 ; NOTE', '#COMMENT BEGIN', 'X9 other text', '#COMMENT END', 'X2']),
    );
  });

  it('keeps every block number apart where a jump goes to a calculated one', () => {
    expect(normal(['N10: X1', '$GOTO N[P1]'])).not.toEqual(normal(['N20: X1', '$GOTO N[P1]']));
    expect(normal(['N10: X1', '$GOTO N10'])).not.toEqual(normal(['N20: X1', '$GOTO N10']));
  });

  it('sees a changed name, label or variable', () => {
    for (const [a, b] of [
      ['LL SLOT_1', 'LL SLOT_01'],
      ['[A1] X1', '[A2] X1'],
      ['V.P.A=1', 'V.P.B=1'],
      ['$GOTO N10', '$GOTO N20'],
      ['M3.S1', 'M3.S2'],
      ['#CALL T1.NC', '#CALL T01.NC'],
    ]) expect(normal([a]), a).not.toEqual(normal([b]));
  });
});
