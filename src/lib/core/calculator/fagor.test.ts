// The calculator on the Fagor CNC 8065/8070. The language and its manual pages are in
// docs/planning/syntax/syntax-fagor.md; every program line here is our own.

import { describe, expect, it } from 'vitest';
import { calculated, inserted, reads, replaced, result } from '../../../../tests/unit/helpers/calculatorProgram';

const F = 'fagor-8065';
const speed = result('3183', 'rpm', 'speed');

describe('a comment over several lines (#COMMENT BEGIN)', () => {
  it('has no blocks and no values', () => {
    expect(reads(F, '#COMMENT BEGIN\nG1 X5 F200')).toEqual(['noNumber']);
    expect(reads(F, '#COMMENT BEGIN\nP1 : width\n#COMMENT END\nG1 X5')).toEqual(['X5 = 5 mm']);
    expect(inserted(F, '#COMMENT BEGIN\nM3 X5|', speed, { asWord: true })).toBe('inComment');
    expect(inserted(F, '#COMMENT BEGIN\nA\n#COMMENT END\nM3|', speed, { asWord: true })).toBe('M3 S3183');
  });
});

const vf = result('480.5', 'mm/min', 'feed-per-min');
const f = result('0.25', 'mm/rev', 'feed-per-rev');
const mm = result('12.345', 'mm');
const deg = result('22.5', '°');
const last = (text: string): string => text.split('\n').at(-1)!;

describe('words that are no position, no feed and no speed in their block', () => {
  it.each([
    // The angle of the spindle stop, a scale factor, an order, an axis role, a parameter set, a percentage.
    ['S45 M19', 'S45', 'S45 = 45 deg'],
    ['M19 S45', 'S45', 'S45 = 45 deg'],
    ['G72 S2', 'S2', 'S2 = 2'],
    ['G74 X1 Y2', 'X1', 'X1 = 1'],
    ['G20 X1 Z2 Y3', 'Z2', 'Z2 = 2'],
    ['G112 X2 S3', 'S3', 'S3 = 3'],
    ['G130 X50', 'X50', 'X50 = 50'],
    ['G14 X-1', 'X-1', 'X-1 = -1'],
    // What a subroutine makes of its words.
    ['#PCALL A.NC X12', 'X12', 'X12 = 12'],
    ['G94\nG183 B3 F200', 'F200', 'F200 = 200'],
    // A number of points.
    ['G160 A30 X10 S5', 'S5', 'S5 = 5'],
  ])('%s: %s', (text, part, read) => {
    expect(reads(F, text, part)).toEqual([read]);
    for (const card of [mm, speed, vf]) expect(['otherKind', 'wrongMode']).toContain(replaced(F, text, part, card));
    expect(replaced(F, text, part, result('1'))).toBe(last(text).replace(part, part.replace(/-?\d+$/, part === 'X-1' ? '+1' : '1')));
  });

  it('keeps the words in front of such a code', () => {
    expect(reads(F, 'S2 G72', 'S2')).toEqual(['S2 = 2 rpm']);
    expect(reads(F, 'G94\nG1 X50 F400 G180 A2')).toEqual(['X50 = 50 mm', 'F400 = 400 mm/min', 'A2 = 2']);
    expect(replaced(F, 'S2 G72', 'S2', speed)).toBe('S3183 G72');
    expect(reads(F, 'G131 80 X50', 'X50')).toEqual(['X50 = 50 mm']);
  });

  it('takes an angle for an angle', () => {
    expect(replaced(F, 'S45 M19', 'S45', deg)).toBe('S22.5 M19');
    expect(replaced(F, 'G73 Q45', 'Q45', deg)).toBe('G73 Q22.5');
  });

  it('takes whole numbers from 0 up for a count, a place and an order', () => {
    for (const [text, part] of [['G91 X25 NR3', 'NR3'], ['T4 POS2', 'POS2'], ['G94\nG83 Z2 I-5 J3', 'J3'], ['G84 Z2 I-12 R1', 'R1'], ['G74 X1', 'X1']]) {
      expect(replaced(F, text, part, result('6'))).toBe(last(text).replace(part, part.replace(/\d+$/, '6')));
      expect(replaced(F, text, part, result('6.5'))).toBe('notExact');
      expect(replaced(F, text, part, result('-6'))).toBe('notExact');
    }
  });

  it('knows the time of G4 and the percentage of G131 without an address', () => {
    expect(replaced(F, 'G04 2', '2', result('0.75', 's'))).toBe('G04 0.75');
    expect(replaced(F, 'G04 2', '2', mm)).toBe('otherKind');
    for (const card of [mm, speed, vf]) expect(replaced(F, 'G131 80 X50', '80', card)).toBe('otherKind');
    expect(replaced(F, 'G131 80 X50', '80', result('60'))).toBe('G131 60 X50');
  });

  it('takes a speed and nothing else for S.POS=', () => {
    expect(replaced(F, 'S.POS=60', '60', speed)).toBe('S.POS=3183');
    for (const card of [mm, vf, deg]) expect(replaced(F, 'S.POS=60', '60', card)).toBe('otherKind');
    expect(inserted(F, 'S.POS=|', mm)).toBe('otherKind');
  });
});

describe('the words of the canned cycles', () => {
  it('reads sizes as sizes and feeds as feeds', () => {
    expect(reads(F, 'G94\nG82 Z2 I-14 D2 B3 H1 C0.5 L1')).toEqual(['Z2 = 2 mm', 'I-14 = -14 mm', 'D2 = 2', 'B3 = 3 mm', 'H1 = 1', 'C0.5 = 0.5 mm', 'L1 = 1']);
    expect(reads(F, 'G94\nG87 Z2 I-10 A30 J30 K20 Q5 B3 H100 V50')).toEqual([
      ...['Z2 = 2 mm', 'I-10 = -10 mm', 'A30 = 30 deg', 'J30 = 30 mm', 'K20 = 20 mm', 'Q5 = 5', 'B3 = 3 mm', 'H100 = 100 mm/min', 'V50 = 50 mm/min'],
    ]);
    expect(replaced(F, 'G94\nG87 Z2 I-10 J30 K20 V50', 'V50', vf)).toBe('G87 Z2 I-10 J30 K20 V480.5');
    expect(replaced(F, 'G94\nG87 Z2 I-10 J30 K20 V50', 'V50', mm)).toBe('otherKind');
    expect(replaced(F, 'G94\nG87 Z2 I-10 J30 K20 H100', 'H100', vf)).toBe('G87 Z2 I-10 J30 K20 H480.5');
    expect(replaced(F, 'G82 Z2 I-14 D2 B3', 'D2', mm)).toBe('G82 Z2 I-14 D12.345 B3');
    expect(replaced(F, 'G82 Z2 I-14 D2 B3', 'D2', result('2.5'))).toBe('G82 Z2 I-14 D2.5 B3');
    // In front of the cycle and in a later block they are axes, and D the offset of the tool.
    expect(reads(F, 'G1 B90 G82 Z2 I-14 B3', 'B90')).toEqual(['B90 = 90 deg']);
    expect(reads(F, 'G82 Z2 I-14 B3\nX10 B90', 'B90')).toEqual(['B90 = 90 deg']);
    expect(replaced(F, 'T4 D1', 'D1', result('2.5'))).toBe('notExact');
  });

  it('takes no feed of a cut for the pitch of a tap under G95', () => {
    for (const text of ['G95\nG84 Z2 I-12 F1.5', 'G95\nF1.5 G84 Z2 I-12', 'G95\nG63 Z-20 F1.5']) expect(replaced(F, text, 'F1.5', f)).toBe('threadLead');
    expect(replaced(F, 'G94\nF1000 G84 Z2 I-12', 'F1000', vf)).toBe('F480.5 G84 Z2 I-12');
  });
});

describe('Insert Word on Fagor', () => {
  const word = (text: string, card = speed): string => inserted(F, text, card, { asWord: true });

  it('puts the feed and the speed in front of a canned cycle', () => {
    expect(word('G94\nG81 Z2 I-12|', vf)).toBe('F480.5 G81 Z2 I-12');
    expect(word('N10 G81 Z2| I-12')).toBe('N10 S3183 G81 Z2 I-12');
    expect(word('G94\nG99 G0 X20 G84 Z2 I-14 R1|', vf)).toBe('G99 G0 X20 F480.5 G84 Z2 I-14 R1');
    expect(word('G94\nG1 X5| G81 Z2 I-12', vf)).toBe('G1 X5 F480.5 G81 Z2 I-12');
    expect(word('G94\nF200 G81 Z2 I-12|', vf)).toBe('wordThere');
  });

  it('writes nothing among the words of a call or a pattern', () => {
    expect(word('G94\nG183 B3|', vf)).toBe('ownFeed');
    expect(word('G183 B3|')).toBe('wrongBlock');
    expect(word('G94\nG160 A30 X10 K5|', vf)).toBe('ownFeed');
    expect(word('G160 A30 X10 K5|')).toBe('wrongBlock');
    for (const text of ['LL SLOT|', 'L SLOT.NC|', 'M29|', 'M17|', 'N90 M29|']) expect(word(text, vf)).toBe('wrongBlock');
    expect(word('G94\nG1 X50| G180 A2', vf)).toBe('G1 X50 F480.5 G180 A2');
  });

  it('writes no speed where S is an angle, a factor or data', () => {
    for (const text of ['M19|', '|M19', 'G72|', 'G74 X1|', 'G112 X2|', 'G130 X50|', 'G132 X50|', 'G174 X100|']) expect(word(text)).toBe('wrongBlock');
  });

  it('writes no speed beside the word or the function of another spindle', () => {
    expect(word('M3.S1|')).toBe('wrongBlock');
    expect(word('M3.S|')).toBe('M3.S S3183');
    expect(word('S1=500 M3|')).toBe('wordThere');
  });

  it('writes nothing into a block of a statement', () => {
    for (const text of ['#MCS X30|', '#TIME [5]|', '#RTCP ON|', '$IF P5>2 $GOTO N90|', '$ENDFOR|']) expect(word(text)).toBe('wrongBlock');
  });
});

describe('a number at a place on Fagor', () => {
  it('does not become the number of a code or of a parameter', () => {
    for (const text of ['G159=|', 'G263=|', 'G1 XP|', 'MP|', 'G1 X=|']) for (const value of ['6', '6.5', '-6']) expect(inserted(F, text, result(value))).toBe('needsAddress');
    expect(inserted(F, 'P1=|', mm)).toBe('P1=12.345');
    expect(inserted(F, 'V.S.A=|', mm)).toBe('V.S.A=12.345');
    expect(inserted(F, 'X2=|', result('-6'))).toBe('X2=-6');
  });
});

describe('Calculate Selection on Fagor', () => {
  it.each([
    ['P1=10+2*3', '10+2*3', 'P1=16'],
    ['P1=[10+2]*3', '10+2', 'P1=[12]*3'],
    ['P1=10+2 P2=5', '10+2', 'P1=12 P2=5'],
    ['G1 X[10+2] Y5', '10+2', 'G1 X[12] Y5'],
    ['P1=INT[7/2]', '7/2', 'P1=INT[3.5]'],
    ['$FOR P1=1,10+2,1', '10+2', '$FOR P1=1,12,1'],
    ['$IF P1>10+2 $GOTO N90', '10+2', '$IF P1>12 $GOTO N90'],
    // Operators and functions gEdit does not calculate, and parts of a longer calculation.
    ...['10 MOD 3', '2**3', 'SQRT[4]', '10+2 & 3'].map((text) => [`P1=${text}`, text, 'notArithmetic']),
    ['P1=10+2 MOD 3', '10+2', 'notArithmetic'],
    ['P1=10+2**3', '10+2', 'notArithmetic'],
    ['P1=10+2 & 3', '10+2', 'notArithmetic'],
    // In a condition `+` is "or" and `*` is "and".
    ['$IF P1==1+2==P2 $GOTO N90', '1+2', 'notArithmetic'],
    ['$IF P1>5+2+P3>4', '5+2', 'notArithmetic'],
    ['$WHILE P1<5*2<P3', '5*2', 'notArithmetic'],
  ])('%s: %s', (text, part, out) => expect(calculated(F, text, part)).toBe(out));
});

describe('an inch program on Fagor (G70)', () => {
  it('has its feed in inches', () => {
    expect(reads(F, 'G70 G94\nG1 X1.5 F20')).toEqual(['X1.5 = 1.5 inch', 'F20 = 20 inch/min']);
    expect(reads(F, 'G71 G94\nG1 X1.5 F20')).toEqual(['X1.5 = 1.5 mm', 'F20 = 20 mm/min']);
    expect(replaced(F, 'G70 G94\nG1 X1.5 F20', 'F20', result('18.75', 'in/min', 'feed-per-min'))).toBe('G1 X1.5 F18.75');
    expect(replaced(F, 'G70 G94\nG1 X1.5 F20', 'F20', vf)).toBe('otherUnits');
    expect(replaced(F, 'G70 G94\nG1 X1.5 F20', 'X1.5', mm)).toBe('otherUnits');
    expect(inserted(F, 'G70 G96\nM3|', result('600', 'ft/min', 'surface-speed'), { asWord: true })).toBe('M3 S600');
  });
});
