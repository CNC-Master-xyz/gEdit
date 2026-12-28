// The grammar of Heidenhain DIN/ISO (D7.4): the rules compile the way Monaco builds them and are
// stable, and a block comes out with the roles `docs/planning/syntax/syntax-heidenhain-iso.md`
// asks for. `differential.test.ts` holds the same grammar to the tokenizer, line by line.

import { describe, expect, it } from 'vitest';
import { HEIDENHAIN_ISO_CODE_LETTERS, heidenhainIsoGrammar, longAddressNames, longAddressRole } from './heidenhainIso';
import { allRules, emittedRoles, monarchRun, monarchTokens } from './monarchSim';
import { ROLES } from './roles';
import { orderedKeywords, type GrammarRule } from './shared';
import { DIALECTS } from './testCorpus';
import { generateGrammar } from './index';
import type { Profile } from '$lib/core/profiles/types';

const { profile, db, cp, grammar } = DIALECTS.find((dialect) => dialect.id === 'heidenhain-iso')!;

/** `role:text` for everything the grammar gives a role to; what it leaves uncoloured is dropped. */
const at = (line: string): string[] =>
  monarchTokens(grammar, line)
    .filter((token) => token.role !== '')
    .map((token) => `${token.role}:${token.text}`);

/** What the grammar leaves uncoloured, blanks aside. */
const plain = (line: string): string[] =>
  monarchTokens(grammar, line)
    .filter((token) => token.role === '' && token.text.trim() !== '')
    .map((token) => token.text);

describe('the rules', () => {
  it('are the ones generateGrammar builds, and not the iso ones', () => {
    expect(grammar.tokenizer).toEqual(heidenhainIsoGrammar(profile, db));
    const iso = generateGrammar({ ...profile, grammar: 'iso' }, db) as unknown as typeof grammar;
    expect(grammar.tokenizer.root).not.toEqual(iso.tokenizer.root);
  });

  it('compile as Monarch compiles them, with the line anchor only in front', () => {
    for (const [source] of allRules(grammar) as GrammarRule[]) {
      expect(() => new RegExp(`^(?:${source.replace(/^\^/, '')})`, 'i')).not.toThrow();
      expect(source.slice(1), source).not.toMatch(/(?<!\\)\^(?![^[\]]*\])/);
      // Monarch reads the rest of the line only: a pattern that looks back never matches there.
      expect(source, source).not.toContain('(?<');
    }
  });

  it('are stable', () => {
    expect(heidenhainIsoGrammar(profile, db)).toMatchSnapshot();
  });

  it('emit known roles only, never one for an error', () => {
    const roles = emittedRoles(grammar);
    for (const role of roles) expect(ROLES).toContain(role);
    expect(roles).not.toContain('invalid');
    for (const role of ['programMarker', 'blockNumber', 'section', 'comment', 'string', 'gcode', 'mcode', 'tool', 'axis', 'arcCenter', 'feed', 'spindle', 'variable', 'keyword', 'operator', 'number', 'skip']) {
      expect(roles, role).toContain(role);
    }
  });

  it('split keywords the way the tokenizer does', () => {
    expect(orderedKeywords(profile)).toEqual(cp.keywords);
  });
});

describe('the program frame', () => {
  it('paints the program name of the first and the last block', () => {
    expect(at('%PLATE_T7 G71 *')).toEqual(['programMarker:%PLATE_T7', 'gcode:G71', 'operator:*']);
    expect(at('N99999999 %PLATE_T7 G71 *')).toEqual(['blockNumber:N99999999', 'programMarker:%PLATE_T7', 'gcode:G71', 'operator:*']);
    expect(at('N999999 %PLATE_T7 G70 *')).toEqual(['blockNumber:N999999', 'programMarker:%PLATE_T7', 'gcode:G70', 'operator:*']);
  });

  it('leaves the name of a last block without % in one uncoloured piece: T7 is no tool there', () => {
    expect(at('N99999999 PLATE_T7 G71 *')).toEqual(['blockNumber:N99999999', 'gcode:G71', 'operator:*']);
    expect(plain('N99999999 PLATE_T7 G71 *')).toEqual(['PLATE_T7']);
  });

  it('paints a program call where the block starts, and % as the remainder behind a value', () => {
    expect(at('N120 %SUB_X5 *')).toEqual(['blockNumber:N120', 'programMarker:%SUB_X5', 'operator:*']);
    expect(at('N120%200*')).toEqual(['blockNumber:N120', 'programMarker:%200', 'operator:*']);
    expect(at('/N120 %SUB *')).toEqual(['skip:/', 'blockNumber:N120', 'programMarker:%SUB', 'operator:*']);
    expect(at('N120 / %SUB *')).toEqual(['blockNumber:N120', 'skip:/', 'programMarker:%SUB', 'operator:*']);
    expect(at('N120 %:PGM: "SUB.I" *')).toEqual(['blockNumber:N120', 'operator:%', 'operator::', 'keyword:PGM', 'operator::', 'string:"SUB.I"', 'operator:*']);
    expect(at('N120 Q1 = Q2 %7 *')).toEqual(['blockNumber:N120', 'variable:Q1', 'operator:=', 'variable:Q2', 'operator:%', 'number:7', 'operator:*']);
  });
});

describe('comments, brackets and the star', () => {
  it('opens a comment with ; and never with a bracket', () => {
    expect(at('N10 G01 X+5 ;SIDE (1)')).toEqual(['blockNumber:N10', 'gcode:G01', 'axis:X+5', 'comment:;SIDE (1)']);
    expect(at('N10 Q1 = (Q2 + 3,5) * 2 *')).toEqual([
      'blockNumber:N10', 'variable:Q1', 'operator:=', 'operator:(', 'variable:Q2', 'operator:+', 'number:3,5', 'operator:)', 'operator:*', 'number:2', 'operator:*',
    ]);
  });

  it('leaves the ~ behind a comment outside of it', () => {
    expect(at('Q200=2 ;CLEARANCE ~')).toEqual(['variable:Q200', 'operator:=', 'number:2', 'comment:;CLEARANCE', 'operator:~']);
  });

  it('paints a structure block whole, and an empty block as its star', () => {
    expect(at('N20 * - ROUGH X5')).toEqual(['section:N20 * - ROUGH X5']);
    expect(at('N20 *')).toEqual(['blockNumber:N20', 'operator:*']);
  });
});

describe('words', () => {
  it('reads packed words, a decimal comma and a sign', () => {
    expect(at('N10G01G41X+10Y-8,5F500M3*')).toEqual(['blockNumber:N10', 'gcode:G01', 'gcode:G41', 'axis:X+10', 'axis:Y-8,5', 'feed:F500', 'mcode:M3', 'operator:*']);
  });

  it('paints D01 as a code, and a long address as one word', () => {
    expect(HEIDENHAIN_ISO_CODE_LETTERS).toEqual(['G', 'M', 'D']);
    expect(at('N10 D01 Q9 P01 +Q8 P02 +3 *')).toEqual(['blockNumber:N10', 'gcode:D01', 'variable:Q9', 'number:P01 +Q8', 'number:P02 +3', 'operator:*']);
    expect(at('T4 G17 S900 DL+0,1 DR-0,1 DR2+0,05*')).toEqual(['tool:T4', 'gcode:G17', 'spindle:S900', 'number:DL+0,1', 'number:DR-0,1', 'number:DR2+0,05', 'operator:*']);
    expect(at('G01 B+20 MB40')).toEqual(['gcode:G01', 'axis:B+20', 'number:MB40']);
    expect(at('M140 MB MAX')).toEqual(['mcode:M140', 'keyword:MB', 'keyword:MAX']);
    expect(at('G26 R5 DR20')).toEqual(['gcode:G26', 'number:R5', 'number:DR20']);
    expect(at('G02 X+1 DR-')).toEqual(['gcode:G02', 'axis:X+1', 'keyword:DR-']);
    expect(at('G74 P05 X+80 P07 300')).toEqual(['gcode:G74', 'number:P05', 'axis:X+80', 'number:P07 300']);
  });

  it('gives an incremental axis the colour of the axis, a feed unit that of the feed', () => {
    expect(at('IX+5 IPA+30 I+40 FU0,2')).toEqual(['axis:IX+5', 'number:IPA+30', 'arcCenter:I+40', 'feed:FU0,2']);
    expect(longAddressNames(profile)[0].length).toBeGreaterThan(4);
    expect([longAddressRole('IB', profile), longAddressRole('IR', profile), longAddressRole('FZ', profile), longAddressRole('FNR', profile)]).toEqual(['axis', 'number', 'feed', 'number']);
  });

  it('paints a Q parameter as the value of its address, and alone as a variable', () => {
    expect(at('N10 X+Q10 F Q12 *')).toEqual(['blockNumber:N10', 'axis:X+Q10', 'feed:F Q12', 'operator:*']);
    expect(at('N10 QS5 = "A" *')).toEqual(['blockNumber:N10', 'variable:QS5', 'operator:=', 'string:"A"', 'operator:*']);
  });

  it('paints the Klartext words that stand in these programs', () => {
    expect(at('PLANE SPATIAL SPA+0 SPB+30 SPC+0 MOVE DIST60 SEQ- TABLE ROT')).toEqual([
      'keyword:PLANE SPATIAL', 'number:SPA+0', 'number:SPB+30', 'number:SPC+0', 'keyword:MOVE', 'number:DIST60', 'keyword:SEQ-', 'keyword:TABLE ROT',
    ]);
    expect(at('FUNCTION TCPM F TCP AXIS POS PATHCTRL AXIS')).toEqual(['keyword:FUNCTION TCPM', 'keyword:F TCP', 'keyword:AXIS POS', 'keyword:PATHCTRL AXIS']);
    expect(at('APPR LCT X+10 R5 G41 F300')).toEqual(['keyword:APPR LCT', 'axis:X+10', 'number:R5', 'gcode:G41', 'feed:F300']);
    expect(at('FCT DR+ R20 CCX+20')).toEqual(['keyword:FCT', 'keyword:DR+', 'number:R20', 'number:CCX+20']);
  });
});

describe('labels, calls and cycles', () => {
  it('paints the label that is set and the call as labels, and no other L', () => {
    expect(at('N10 G98 L4 *')).toEqual(['blockNumber:N10', 'gcode:G98', 'section:L4', 'operator:*']);
    expect(at('N10 G98 L "SLOT" *')).toEqual(['blockNumber:N10', 'gcode:G98', 'section:L', 'string:"SLOT"', 'operator:*']);
    expect(at('N10 L4,3*')).toEqual(['blockNumber:N10', 'section:L4,3', 'operator:*']);
    expect(at('N10 L "SLOT",2 *')).toEqual(['blockNumber:N10', 'section:L "SLOT",2', 'operator:*']);
    expect(at('N10 G99 T1 L+50,5 R+5 *')).toEqual(['blockNumber:N10', 'gcode:G99', 'tool:T1', 'number:L+50,5', 'number:R+5', 'operator:*']);
  });

  it('leaves the dialog name of a cycle in one piece', () => {
    expect(at('N10 G200 DRILLING Q200=2 Q201=-20 *')).toEqual([
      'blockNumber:N10', 'gcode:G200', 'variable:Q200', 'operator:=', 'number:2', 'variable:Q201', 'operator:=', 'number:-20', 'operator:*',
    ]);
    expect(plain('N10 G207 RIGID TAPPING NEW ~')).toEqual(['RIGID TAPPING NEW']);
    expect(at('N10 G79:G01 X+0')).toEqual(['blockNumber:N10', 'gcode:G79', 'operator::', 'gcode:G01', 'axis:X+0']);
    expect(plain('N10 D16 P01 TNC:\\FORM.A/SCREEN: *')).toEqual(['TNC:\\FORM.A/SCREEN:']);
  });
});

describe('what the profile leaves out', () => {
  it('builds from a profile without the optional members', () => {
    const bare = { ...profile, syntax: { ...profile.syntax, longAddresses: undefined, programNames: undefined, freeText: undefined, keywords: [], blockSkip: undefined, sectionHeading: undefined, continuation: undefined } } as unknown as Profile;
    const built = generateGrammar(bare, db) as unknown as typeof grammar;
    expect(monarchTokens(built, 'N10 G01 X+5 *').filter((t) => t.role !== '').map((t) => t.role)).toEqual(['blockNumber', 'gcode', 'axis', 'operator']);
  });
});

// The same budget as `grammar.test.ts` (G8 M8): eight times the text may not take sixty-four
// times as long.
describe('long lines', () => {
  const SHAPES: [string, (n: number) => string][] = [
    ['leading blanks', (n) => `${' '.repeat(n)}x`],
    ['blanks behind the block number', (n) => `N1${' '.repeat(n)}x`],
    ['blanks behind the skip mark', (n) => `/${' '.repeat(n)}N1${' '.repeat(n)}x`],
    ['letters', (n) => 'A'.repeat(n)],
    ['an address and blanks', (n) => `X${' '.repeat(n)}x`],
    ['a long address and blanks', (n) => `P01${' '.repeat(n)}x`],
    ['a keyword and blanks', (n) => `SIN${' '.repeat(n)}x`],
    ['packed words', (n) => 'G1X+1'.repeat(n / 5)],
    ['signs', (n) => '=-'.repeat(n / 2)],
    ['quotes', (n) => '"'.repeat(n + 1)],
    ['percent signs', (n) => `N1 ${'%'.repeat(n)}`],
    ['a cycle name', (n) => `N1 G200 ${'AB '.repeat(n / 3)}`],
    ['a cycle name that never ends', (n) => `N1 G200 ${'AB-'.repeat(n / 3)}~`],
    ['labels', (n) => 'G98 L'.repeat(n / 5)],
    ['a call and blanks', (n) => `N1 L4${' '.repeat(n)},3${' '.repeat(n)}x`],
    ['a last block', (n) => `N99999999 ${'A'.repeat(n)}`],
  ];

  it('are painted in time proportional to their length', () => {
    const cost = (line: string): number => {
      let best = Infinity;
      for (let run = 0; run < 3; run++) {
        const started = performance.now();
        monarchRun(grammar, line);
        best = Math.min(best, performance.now() - started);
      }
      return best;
    };
    for (const [name, make] of SHAPES) {
      const short = cost(make(4000));
      const long = cost(make(32000));
      expect(long, `${name}: ${short.toFixed(1)} ms for 4k, ${long.toFixed(1)} ms for 32k`).toBeLessThan(Math.max(250, 24 * short));
    }
  });
});
