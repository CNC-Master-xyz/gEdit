// What a program gives the calculator and what it takes from it, control by control, with the states
// of the real modal index. Every line here was written for these tests. In a write, the last line of
// the text is the one that is changed; `|` is the cursor.

import { describe, expect, it } from 'vitest';
import { toTextSelection } from './selection';
import { DEFAULT_ROUNDING } from './types';
import { planCalculate } from './write';
import { calculated, inserted, programOf, reads, replaced, replacePlan, result, sent } from '../../../../tests/unit/helpers/calculatorProgram';

describe('the feed of a cycle has the rules of F', () => {
  const cycle = (units: string, line: string) => `BEGIN PGM A ${units}\nTOOL CALL 1 Z S3000 F400\n${line}`;

  it('is read with its unit', () => {
    expect(reads('heidenhain-klartext', cycle('MM', 'CYCL DEF 200 Q200=2 Q206=150'), 'Q206=150')).toEqual(['Q206=150 = 150 mm/min']);
    expect(reads('heidenhain-klartext', cycle('MM', 'CYCL DEF 200 Q200=2 Q206=150'), 'Q200=2')).toEqual(['Q200=2 = 2']);
    expect(reads('heidenhain-klartext', cycle('MM', 'CYCL DEF 204 Q253=750'), 'Q253=750')).toEqual(['Q253=750 = 750 mm/min']);
    expect(reads('sinumerik/', 'G95\nG1 X5 CHR=2 FRC=0.1', 'FRC=0.1')).toEqual(['FRC=0.1 = 0.1 mm/rev']);
  });

  it('is not known in an inch program, where the control counts tenths, and is not written there', () => {
    const inch = cycle('INCH', 'CYCL DEF 200 Q200=.1 Q206=150');
    expect(reads('heidenhain-klartext', inch, 'Q206=150')).toEqual(['Q206=150: inchFeed']);
    expect(replaced('heidenhain-klartext', inch, 'Q206=150', result('10'))).toBe('inchFeed');
    expect(replaced('heidenhain-klartext', inch, '150', result('10', 'in/min', 'feed-per-min'))).toBe('inchFeed');
  });

  it('is not known after M136: the parameter is a feed per minute, and nothing says that it follows', () => {
    const text = cycle('MM', 'L X+1 F0.2 M136\nCYCL DEF 200 Q200=2 Q206=150');
    expect(reads('heidenhain-klartext', text, 'Q206=150')).toEqual(['Q206=150: wrongMode']);
    expect(replaced('heidenhain-klartext', text, 'Q206=150', result('0.2', 'mm/rev', 'feed-per-rev'))).toBe('wrongMode');
  });

  it('takes a feed of its own unit only', () => {
    const at = cycle('MM', 'CYCL DEF 200 Q200=2 Q206=150');
    expect(replaced('heidenhain-klartext', at, 'Q206=150', result('200', 'mm/min', 'feed-per-min'))).toBe('CYCL DEF 200 Q200=2 Q206=200');
    expect(replaced('heidenhain-klartext', at, 'Q206=150', result('0.2', 'mm/rev', 'feed-per-rev'))).toBe('wrongMode');
    expect(replaced('heidenhain-klartext', at, 'Q206=150', result('3183', 'rev/min', 'speed'))).toBe('otherKind');
  });
});

describe('a result in the other unit system', () => {
  it('is refused in every word, and with it the cutting speed', () => {
    const mill = 'G21 G94 G97\n';
    expect(replaced('fanuc-gcode/calculator', `${mill}G1 X5. F200`, 'F200', result('48', 'in/min', 'feed-per-min'))).toBe('otherUnits');
    expect(inserted('fanuc-gcode/calculator', `${mill}G1 X5.|`, result('48', 'in/min', 'feed-per-min'), { asWord: true })).toBe('otherUnits');
    expect(replaced('fanuc-lathe/calculator', 'G21 G96\nS180 M3', 'S180', result('600', 'ft/min', 'surface-speed'))).toBe('otherUnits');
    expect(replaced('fanuc-gcode/calculator', `${mill}G1 X38.1`, 'X38.1', result('1.5', 'in'))).toBe('otherUnits');
    expect(replaced('fanuc-gcode/calculator', `${mill}G1 X38.1`, 'X38.1', sent('fanuc-gcode/calculator', 'G20\nG1 X1.5', 'X1.5'))).toBe('otherUnits');
    expect(replaced('fanuc-gcode/calculator', 'G20 G94\nG1 X1.5', 'X1.5', result('38.1', 'mm'))).toBe('otherUnits');
    expect(inserted('fanuc-gcode/calculator', `${mill}#101=|`, result('1.5', 'in'))).toBe('otherUnits');
    expect(inserted('fanuc-gcode/calculator', `${mill}G1 |`, result('1.5', 'in'))).toBe('otherUnits');
  });

  it('is written where the program is in the same units, and into a comment', () => {
    expect(replaced('fanuc-gcode/calculator', 'G20 G94\nG1 X5. F20.', 'F20.', result('48', 'in/min', 'feed-per-min'))).toBe('G1 X5. F48.');
    expect(replaced('fanuc-gcode/calculator', 'G20\nG1 X1.5', 'X1.5', sent('fanuc-gcode/calculator', 'G20\nG1 X2.25', 'X2.25'))).toBe('G1 X2.25');
    expect(inserted('fanuc-gcode/calculator', 'G21\nG1 X5. (WAS |)', result('1.5', 'in'))).toBe('G1 X5. (WAS 1.5)');
  });
});

describe('a result of another kind than the word', () => {
  const feed = result('0.2', 'mm/rev', 'feed-per-rev');
  const speed = result('3183', 'rev/min', 'speed');
  const surface = result('120', 'm/min', 'surface-speed');

  it.each<[string, string, string, ReturnType<typeof result>, string]>([
    ['fanuc-gcode/calculator', 'G94 G97\nG1 X50. F200', 'X50.', feed, 'otherKind'],
    ['fanuc-gcode/calculator', 'G94 G97\nG1 X50. F200', 'F200', result('12', 'mm'), 'otherKind'],
    ['fanuc-gcode/calculator', 'G94 G97\nG1 X50. F200', 'F200', result('3.2', 'kW'), 'otherKind'],
    ['fanuc-gcode/calculator', 'G94 G97\nS200 M3', 'S200', result('12', 'mm'), 'otherKind'],
    ['fanuc-gcode/calculator', 'T5 M6', 'T5', result('12', 'mm'), 'otherKind'],
    ['fanuc-gcode/calculator', 'G4 X2.', 'X2.', result('12', 'mm'), 'otherKind'],
    ['fanuc-gcode/calculator', 'G65 P9010 A1. X5.', 'X5.', result('12', 'mm'), 'otherKind'],
    ['sinumerik/', 'G95\nLIMS=2500', 'LIMS=2500', surface, 'wrongMode'],
    ['sinumerik/', 'G95\nSPOS=90', 'SPOS=90', speed, 'otherKind'],
    ['sinumerik/', 'G95\nG1 FB=0.1', 'FB=0.1', feed, 'otherKind'],
    ['sinumerik/', 'G95\nFA[Z]=100', 'FA[Z]=100', feed, 'otherKind'],
    ['haas/', 'M19 P90', 'P90', speed, 'otherKind'],
    ['heidenhain-klartext', 'CYCL DEF 200 Q200=2', 'Q200=2', result('3', 's'), 'otherKind'],
  ])('%s: %s, %s', (control, text, part, value, reason) => {
    expect(replaced(control, text, part, value)).toBe(reason);
  });

  it('is said with the word and the unit the row shows', () => {
    const plan = replacePlan('fanuc-gcode/calculator', 'G94\nG1 X50.', 'X50.', feed);
    expect(plan).toEqual({ ok: false, issue: { reason: 'otherKind', params: { word: 'X', unit: 'mm/rev' } } });
  });

  it('leaves the results that belong there, and a variable', () => {
    expect(replaced('sinumerik/', 'G95\nLIMS=2500', 'LIMS=2500', speed)).toBe('LIMS=3183');
    expect(replaced('fanuc-gcode/calculator', 'G4 X2.', 'X2.', result('1.5', 's'))).toBe('G4 X1.5');
    expect(replaced('sinumerik/', 'G4 S30', 'S30', result('5', 'rev'))).toBe('G4 S5');
    expect(replaced('sinumerik/', 'G4 S30', 'S30', speed)).toBe('otherKind');
    expect(inserted('fanuc-gcode/calculator', '#101=|', result('12.5', 'mm'))).toBe('#101=12.5');
    expect(inserted('sinumerik/', 'R1=|', result('12.5', 'mm'))).toBe('R1=12.5');
  });

  it('does not go into a variable where every number is a count of steps', () => {
    expect(replaced('okuma-osp/okuma-1um', 'V1=50000', 'V1=50000', result('5', 'mm'))).toBe('otherKind');
    expect(replaced('okuma-osp/okuma-1mm', 'V1=50', 'V1=50', result('5', 'mm'))).toBe('V1=5');
  });

  it('is no matter for a number of the input line: it carries nothing, and the user says what it is', () => {
    for (const [control, text, part, expected] of [
      ['sinumerik/', 'SPOS=90', 'SPOS=90', 'SPOS=45'],
      ['fanuc-gcode/calculator', 'G94\nG1 X5. F200', 'F200', 'G1 X5. F45'],
      ['heidenhain-klartext', 'CYCL DEF 200 Q200=2', 'Q200=2', 'CYCL DEF 200 Q200=45'],
    ]) {
      expect(replaced(control, text, part, result('45'))).toBe(expected);
    }
  });

  it('does not go behind a keyword, whose number is a name', () => {
    expect(inserted('heidenhain-klartext', 'LBL |', result('12', 'mm'))).toBe('otherKind');
  });
});

describe('the lead of a thread', () => {
  const feed = result('0.2', 'mm/rev', 'feed-per-rev');

  it.each([
    ['fanuc-lathe/calculator', 'G99 G97 S500 M3\nG32 Z-20. F1.5'],
    ['fanuc-lathe/calculator', 'G99 G97 S500 M3\nG92 X20. Z-20. F1.5'],
    ['fanuc-gcode/calculator', 'G95 G97 S500 M3\nG33 Z-20. F1.5'],
  ])('%s: %s takes no feed', (control, text) => {
    expect(replaced(control, text, 'F1.5', feed)).toBe('threadLead');
    expect(replaced(control, text, 'F1.5', sent(control, 'G99 G95\nG1 F0.2', 'F0.2'))).toBe('threadLead');
  });

  it('takes a pitch, a lead of the program and a number of the input line', () => {
    const text = 'G99 G97 S500 M3\nG32 Z-20. F1.5';
    expect(replaced('fanuc-lathe/calculator', text, 'F1.5', result('2', 'mm'))).toBe('G32 Z-20. F2.0');
    expect(replaced('fanuc-lathe/calculator', text, 'F1.5', result('2'))).toBe('G32 Z-20. F2.0');
    expect(replaced('fanuc-lathe/calculator', text, 'F1.5', sent('fanuc-lathe/calculator', 'G99\nG32 Z-5. F1.75', 'F1.75'))).toBe('G32 Z-20. F1.75');
  });

  it('is no feed of a turning pass', () => {
    expect(replaced('fanuc-lathe/calculator', 'G99\nG1 F0.2', 'F0.2', sent('fanuc-lathe/calculator', 'G99\nG32 Z-5. F1.75', 'F1.75'))).toBe('otherKind');
  });
});

describe('a diameter of the program', () => {
  const X50 = sent('fanuc-lathe/calculator', 'G1 X50.', 'X50.');

  it('is not written into a radius word', () => {
    expect(replaced('fanuc-lathe/calculator', 'G2 X30. Z-5. I10. K0', 'I10.', X50)).toBe('isDiameter');
    expect(replaced('fanuc-lathe/calculator', 'G1 Z-5.', 'Z-5.', X50)).toBe('isDiameter');
    expect(replaced('fanuc-lathe/calculator', 'G71 U2. R1.', 'U2.', X50)).toBe('isDiameter');
    expect(replaced('sinumerik/', 'DIAMOF\nG1 X25', 'X25', sent('sinumerik/', 'DIAMON\nG1 X50', 'X50'))).toBe('isDiameter');
  });

  it('goes into a diameter word, and nothing else of the program does', () => {
    expect(replaced('fanuc-lathe/calculator', 'G1 X30.', 'X30.', X50)).toBe('G1 X50.');
    expect(replaced('fanuc-lathe/calculator', 'G1 X30.', 'X30.', sent('fanuc-lathe/calculator', 'G1 Z20.', 'Z20.'))).toBe('notDiameter');
    expect(replaced('sinumerik/', 'DIAMON\nG1 X50', 'X50', sent('sinumerik/', 'DIAMOF\nG1 X25', 'X25'))).toBe('notDiameter');
  });

  it('is not known of a card result or a typed one', () => {
    expect(replaced('fanuc-lathe/calculator', 'G1 X30.', 'X30.', result('25', 'mm'))).toBe('G1 X25.');
  });
});

describe('a word nobody gave a kind, on a machine that counts steps', () => {
  const DRILL = 'G95 G0 X50.\nG85 N100 F300 E150';

  it('has no known value', () => {
    expect(reads('okuma-osp/okuma-1um', DRILL, 'E150')).toEqual(['E150: unknownStep']);
    expect(reads('okuma-osp/okuma-1um', 'G1 A45000', 'A45000')).toEqual(['A45000: unknownStep']);
    expect(reads('fanuc-lathe/is-b', 'G1 X50. A45000', 'A45000')).toEqual(['A45000: unknownStep']);
    expect(reads('fanuc-gcode/is-b', 'G68.2 X0 Y0 Z0 I45000 J0 K0', 'I45000')).toEqual(['I45000: unknownStep']);
    expect(reads('okuma-osp', DRILL, 'E150')).toEqual(['E150: needsMachine']);
  });

  it('has one where every way to read it agrees', () => {
    expect(reads('fanuc-lathe/is-b', 'G1 X50. A45.', 'A45.')).toEqual(['A45. = 45']);
    expect(reads('fanuc-lathe/calculator', 'G1 X50. A45', 'A45')).toEqual(['A45 = 45']);
    expect(reads('okuma-osp/okuma-1mm', DRILL, 'E150')).toEqual(['E150 = 150']);
    expect(reads('fanuc-gcode/is-b', 'G68.2 X0 Y0 Z0 I0 J0 K0', 'I0')).toEqual(['I0 = 0']);
  });

  it('takes no number either', () => {
    expect(replaced('okuma-osp/okuma-1um', DRILL, 'E150', result('0.2'))).toBe('unknownStep');
    expect(replaced('okuma-osp/okuma-1um', 'G1 A45000', 'A45000', result('30'))).toBe('unknownStep');
    expect(replaced('fanuc-lathe/is-b', 'G1 X50. A45000', 'A45000', result('30'))).toBe('unknownStep');
    expect(inserted('fanuc-gcode/is-b', 'G68.2 X0 Y0 Z0 I| J0 K0', result('45'))).toBe('unknownStep');
    expect(inserted('fanuc-gcode/is-b', 'G68.2 X0 Y0 Z0 I| J0 K0', result('45.5'))).toBe('G68.2 X0 Y0 Z0 I45.5 J0 K0');
  });

  it('keeps the point of a calculation, and the steps of one without', () => {
    expect(calculated('fanuc-lathe/is-b', 'G1 X50. A45.+5', '45.+5')).toBe('G1 X50. A50.');
    expect(calculated('fanuc-lathe/is-b', 'G1 X50. A45000+500', '45000+500')).toBe('G1 X50. A45500');
    expect(calculated('fanuc-lathe/is-b', 'G1 X50. A45001/2', '45001/2')).toBe('notExact');
  });

  it('leaves tools, offsets, speeds, counts and variables alone', () => {
    expect(reads('fanuc-gcode/is-b', 'T5 M6')).toEqual(['T5 = 5']);
    expect(reads('fanuc-gcode/is-b', 'G43 H12')).toEqual(['H12 = 12']);
    expect(reads('fanuc-gcode/is-b', 'G41 D7')).toEqual(['D7 = 7']);
    expect(reads('fanuc-gcode/is-b', '#101=4500')).toEqual(['#101=4500 = 4500']);
    expect(reads('okuma-osp/okuma-1um', 'G97 S1500 M3', 'S1500')).toEqual(['S1500 = 1500 rpm']);
  });
});

describe('a dwell that is a count of the control', () => {
  it('is neither read nor written as a number', () => {
    expect(reads('fanuc-gcode/calculator', 'G4 P1000')).toEqual(['P1000: timeSteps']);
    expect(reads('fanuc-lathe/is-b', 'G4 P1000')).toEqual(['P1000: timeSteps']);
    expect(reads('mazak/', 'G82 X5. Z-3. R2. P500 F100.', 'P500')).toEqual(['P500: timeSteps']);
    expect(reads('mazak-t/', 'G4 P1000')).toEqual(['P1000: timeSteps']);
    expect(inserted('fanuc-gcode/calculator', 'G4 P|', result('2'))).toBe('timeSteps');
    expect(inserted('mazak/', 'G82 X5. Z-3. R2. P| F100.', result('2'))).toBe('timeSteps');
    expect(replaced('fanuc-gcode/calculator', 'G4 P1000', 'P1000', result('2'))).toBe('timeSteps');
    expect(calculated('fanuc-gcode/calculator', 'G4 P1.5*2', '1.5*2')).toBe('timeSteps');
  });

  it('is a time in seconds under the letters that say so', () => {
    expect(reads('fanuc-gcode/calculator', 'G4 X2.5')).toEqual(['X2.5 = 2.5 s']);
    expect(inserted('fanuc-gcode/calculator', 'G4 X|', result('2'))).toBe('G4 X2');
  });

  it('is found by what the code data says of it', () => {
    // Other counts named P: a work offset, a repeat.
    expect(reads('fanuc-gcode/calculator', 'G54.1 P12')).toEqual(['P12 = 12']);
  });
});

describe('a feed after a change of the units, on a control with two codes for it', () => {
  // G70 and G71 switch the positions alone; G700 and G710 the feeds too: `selection.second.test.ts`.
  it('is not read, not offered and not written', () => {
    expect(reads('sinumerik/', 'G70 G94 S500\nG1 X2 F500')).toEqual(['X2 = 2 inch', 'F500: mmOrInch']);
    expect(replaced('sinumerik/', 'G70 G94\nG1 X2 F500', 'F500', result('10', 'in/min', 'feed-per-min'))).toBe('mmOrInch');
  });

  it('is read in the units of the machine, and where one code changes everything', () => {
    expect(reads('sinumerik/', 'G71 G94\nG1 X2 F500', 'F500')).toEqual(['F500 = 500 mm/min']);
    expect(reads('sinumerik/', 'G70 G94\nG1 X2 F500', 'F500', { units: 'inch' })).toEqual(['F500 = 500 inch/min']);
    expect(reads('fanuc-gcode/calculator', 'G20 G94\nG1 X2. F50.', 'F50.')).toEqual(['F50. = 50 inch/min']);
  });
});

describe('the arguments of a macro call', () => {
  it('are no feed and no speed', () => {
    expect(reads('fanuc-gcode/calculator', 'G94\nG65 P9010 S5 F3.')).toEqual(['S5 = 5', 'F3. = 3']);
  });
});

describe('Calculate Selection leaves the sum around it as it was', () => {
  it.each([
    // An operator written as a word, behind and in front.
    ['sinumerik/', 'R1=10+2 DIV 3', '10+2'],
    ['sinumerik/', 'R1=10+7 MOD 3', '10+7'],
    ['sinumerik/', 'R1=7 DIV 2+3', '2+3'],
    ['sinumerik/', 'R1=R2 B_AND 2+3', '2+3'],
    ['sinumerik/', 'IF R1==5+3 AND R2', '5+3'],
    ['fanuc-gcode/calculator', '#1=[10+7 MOD 3]', '10+7'],
    ['fanuc-gcode/calculator', '#1=[10+6 AND 3]', '10+6'],
    ['fanuc-gcode/calculator', '#1=[7 MOD 2+3]', '2+3'],
    ['fanuc-gcode/calculator', '#1=[1 OR 2+3]', '2+3'],
    ['fanuc-gcode/calculator', '#1=[1 XOR 2+3]', '2+3'],
    ['fanuc-gcode/calculator', 'G1 X[10+7 MOD 3]', '10+7'],
    ['haas/', '#1=[10+7 MOD 3]', '10+7'],
    ['mazak/', '#1=[10+7 MOD 3]', '10+7'],
    ['brother/', '#1=[10+7 MOD 3]', '10+7'],
    ['okuma-osp/', 'V1=[10+7 MOD 3]', '10+7'],
    ['okuma-osp/', 'V1=[10+6 EOR 3]', '10+6'],
    ['heidenhain-klartext', 'FN 4: Q1 = +10+5 DIV +5', '10+5'],
    ['heidenhain-klartext', 'Q1 = 17 % 10+2', '10+2'],
    ['heidenhain-iso', 'Q1 = 10 DIV 2+3', '2+3'],
    // A function without brackets.
    ['heidenhain-klartext', 'Q1 = SQRT 9 + 16', '9 + 16'],
    ['heidenhain-klartext', 'Q1 = COS 10*2', '10*2'],
    ['heidenhain-klartext', 'Q1 = SIN 10 + 20', '10 + 20'],
    ['heidenhain-iso', 'Q1 = SIN 10 + 20', '10 + 20'],
    ['heidenhain-klartext', 'Q1 = SIN10+20', '10+20'],
    // The signs and the tight operators.
    ['sinumerik/', 'R1=20-10+2', '10+2'],
    ['heidenhain-klartext', 'Q1 = 1,5+2', '5+2'],
    ['heidenhain-klartext', 'Q1 = 5+2,5', '5+2'],
    ['fanuc-gcode/calculator', '(DEPTH 1,5+2 )', '5+2'],
    ['sinumerik/', 'R1=20+2-10', '2-10'],
    ['sinumerik/', 'R1=2**3+1', '3+1'],
    ['sinumerik/', 'R1=2*(3+4)*2+3', '2+3'],
  ])('%s: %s, [%s]', (control, text, part) => {
    expect(calculated(control, text, part)).toBe('notArithmetic');
  });

  it.each([
    ['sinumerik/', 'R1=10+2', '10+2', 'R1=12'],
    ['sinumerik/', 'R1=(10+2) DIV 3', '10+2', 'R1=(12) DIV 3'],
    ['sinumerik/', 'R1=R2+10+2', '10+2', 'R1=R2+12'],
    ['sinumerik/', 'R1=10+2-R2', '10+2', 'R1=12-R2'],
    ['sinumerik/', 'R1=SIN(10+20)', '10+20', 'R1=SIN(30)'],
    ['sinumerik/', 'R1=ATAN2(10+20,5)', '10+20', 'R1=ATAN2(30,5)'],
    ['sinumerik/', 'G1 X=10+2 F=100+20 ; PASS', '100+20', 'G1 X=10+2 F=120 ; PASS'],
    ['sinumerik/', 'LIMS=2000+500', '2000+500', 'LIMS=2500'],
    ['sinumerik/', 'G2 X5 CR=10+2 F100', '10+2', 'G2 X5 CR=12 F100'],
    ['fanuc-gcode/calculator', '#1=[10+7] MOD 3', '10+7', '#1=[17] MOD 3'],
    ['fanuc-gcode/calculator', '#1=#2+10+7', '10+7', '#1=#2+17'],
    ['fanuc-gcode/calculator', 'G1 X[10+7] F200', '10+7', 'G1 X[17] F200'],
    ['okuma-osp/okuma-1mm', 'G1 X=10+7 F0.2', '10+7', 'G1 X=17 F0.2'],
    ['heidenhain-klartext', 'Q1 = 10+7', '10+7', 'Q1 = 17'],
    ['heidenhain-klartext', 'Q1 = Q2 + 10+7', '10+7', 'Q1 = Q2 + 17'],
    ['heidenhain-iso', 'Q1 = 10+7 *', '10+7', 'Q1 = 17 *'],
  ])('%s: %s, [%s] becomes %s', (control, text, part, expected) => {
    expect(calculated(control, text, part)).toBe(expected);
  });

  it.each([
    // The character that ends a block, a chamfer, a comparison, a jump.
    ['fanuc-gcode/calculator', '#1=10+7;', '10+7', '#1=17;'],
    ['fanuc-gcode/calculator', '#1=10+7 ; (NOTE)', '10+7', '#1=17 ; (NOTE)'],
    ['haas/', '#1=10+7;', '10+7', '#1=17;'],
    ['fanuc-gcode/is-b', 'G1 X10.+7.;', '10.+7.', 'G1 X17.;'],
    ['fanuc-gcode/is-b', 'G1 X10. ,C5.+1.', '5.+1.', 'G1 X10. ,C6.'],
    ['fanuc-gcode/is-b', 'G1 X10. ,C5.+1. F200', '5.+1.', 'G1 X10. ,C6. F200'],
    ['fanuc-gcode/calculator', 'IF[#1 GT 10+2]GOTO 5', '10+2', 'IF[#1 GT 12]GOTO 5'],
    ['fanuc-gcode/calculator', 'IF[10+2 LE #1]GOTO 5', '10+2', 'IF[12 LE #1]GOTO 5'],
    ['fanuc-gcode/calculator', 'WHILE[#1 LT 10+2]DO1', '10+2', 'WHILE[#1 LT 12]DO1'],
    ['haas/', 'IF[#1 GT 10+2]GOTO 5', '10+2', 'IF[#1 GT 12]GOTO 5'],
    ['mazak/', 'WHILE[#1 LT 10+2]DO1', '10+2', 'WHILE[#1 LT 12]DO1'],
    ['sinumerik/', 'G1 X=5+2 RND=2', '5+2', 'G1 X=7 RND=2'],
    ['sinumerik/', 'G1 X=5+2 CHF=2', '5+2', 'G1 X=7 CHF=2'],
    ['sinumerik/', 'G1 X=5+2 SOFT', '5+2', 'G1 X=7 SOFT'],
    ['sinumerik/', 'G96 S=100+20 LIMS=2500', '100+20', 'G96 S=120 LIMS=2500'],
    ['sinumerik/', 'R1=5+2 R2=3', '5+2', 'R1=7 R2=3'],
    ['sinumerik/', 'AP=30+15 RP=5', '30+15', 'AP=45 RP=5'],
    ['sinumerik/', 'IF R1>5+2 GOTOF LAB', '5+2', 'IF R1>7 GOTOF LAB'],
    ['sinumerik/', 'IF R1<=5+2 GOTOF LAB', '5+2', 'IF R1<=7 GOTOF LAB'],
    ['sinumerik/', 'IF R1==5+2 GOTOF LAB', '5+2', 'IF R1==7 GOTOF LAB'],
    ['sinumerik/', 'IF R1<>5+2 GOTOB LAB', '5+2', 'IF R1<>7 GOTOB LAB'],
    ['sinumerik/', 'R2=R1+5+2>R3', '5+2', 'R2=R1+7>R3'],
    ['sinumerik/', 'FOR R1=5+2 TO 10', '5+2', 'FOR R1=7 TO 10'],
    ['okuma-osp/', 'V1=10+7 V2=3', '10+7', 'V1=17 V2=3'],
    ['okuma-osp/okuma-1mm', 'G1 X=10+7 CA=5', '10+7', 'G1 X=17 CA=5'],
    ['okuma-osp/', 'IF [V1 GT 10+7] N100', '10+7', 'IF [V1 GT 17] N100'],
    ['heidenhain-klartext', 'L X+10+2 F AUTO', '10+2', 'L X+12 F AUTO'],
    ['heidenhain-klartext', 'L X+10+2 R0 FMAX', '10+2', 'L X+12 R0 FMAX'],
    ['heidenhain-klartext', 'PLANE SPATIAL SPA+30+15 SPB+0 SPC+0 STAY', '30+15', 'PLANE SPATIAL SPA+45 SPB+0 SPC+0 STAY'],
  ])('%s: %s, [%s] stands alone and becomes %s', (control, text, part, expected) => {
    expect(calculated(control, text, part)).toBe(expected);
  });

  it.each([
    // The words around a comparison and a new word are no licence for an operator beside the sum.
    ['fanuc-gcode/calculator', 'IF[#1*10+2 GT 5]GOTO 5', '10+2'],
    ['fanuc-gcode/calculator', 'IF[#1 GT 10+7 MOD 3]GOTO 5', '10+7'],
    ['fanuc-gcode/calculator', 'IF[#1 GT 10+6 AND 3]GOTO 5', '10+6'],
    ['fanuc-gcode/calculator', '#1=10+7; *3', '10+7'],
    ['sinumerik/', 'IF R1>5+2*R2 GOTOF LAB', '5+2'],
    ['sinumerik/', 'IF R1>5+2 DIV R2 GOTOF LAB', '5+2'],
    ['sinumerik/', 'IF R1>R2*5+2 GOTOF LAB', '5+2'],
    ['sinumerik/', 'R1=5+2 R2', '5+2'],
    ['sinumerik/', 'R1=5+2 FOO', '5+2'],
    ['sinumerik/', 'MSG("A"<<5+2)', '5+2'],
    ['sinumerik/', 'MSG(5+2<<"A")', '5+2'],
    ['okuma-osp/', 'V1=10+7 V2', '10+7'],
    ['heidenhain-klartext', 'Q1 = SPA 10+2', '10+2'],
    ['heidenhain-klartext', 'Q1 = 10+2 SPA+5', '10+2'],
    ['heidenhain-klartext', 'Q1 = SQRT+10+2', '10+2'],
  ])('%s: %s, [%s] does not', (control, text, part) => {
    expect(calculated(control, text, part)).toBe('notArithmetic');
  });

  it('knows the mark Okuma carries a block on with', () => {
    const plan = (text: string): string => {
      const picked = toTextSelection({ startLine: 1, startColumn: text.indexOf('10+7') + 1, text: '10+7', selections: 1 });
      if (!picked.ok) throw new Error(text);
      const done = planCalculate(programOf('okuma-osp/okuma-1mm', text), picked.selection, DEFAULT_ROUNDING, (issue) => issue.reason);
      return done.ok ? done.text : done.issue.reason;
    };
    expect(plan('G1 X=10+7\n$ Z=5')).toBe('G1 X=17');
    expect(plan('G1 X=10+7\n$ F0.2')).toBe('G1 X=17');
    expect(plan('G1 X=10+7\n$ *5')).toBe('notArithmetic');
    expect(plan('V1=10+7\n$ MOD 3')).toBe('notArithmetic');
  });

  it('looks at the line a block goes on in', () => {
    const plan = (text: string, line: number, part: string): string => {
      const picked = toTextSelection({ startLine: line, startColumn: text.split('\n')[line - 1].indexOf(part) + 1, text: part, selections: 1 });
      if (!picked.ok) throw new Error(part);
      const done = planCalculate(programOf('heidenhain-klartext', text), picked.selection, DEFAULT_ROUNDING, (issue) => issue.reason);
      return done.ok ? done.text : done.issue.reason;
    };
    expect(plan('CYCL DEF 200 ~\nQ200=10+2 ~\nQ201=-20', 2, '10+2')).toBe('Q200=12 ~');
    expect(plan('Q1 = 10+7 ~\nMOD 3', 1, '10+7')).toBe('notArithmetic');
    expect(plan('Q1 = SQRT ~\n9+16', 2, '9+16')).toBe('notArithmetic');
  });

  it('looks past a comment and an empty line to where the block goes on', () => {
    const plan = (control: string, text: string, line: number, part: string): string => {
      const picked = toTextSelection({ startLine: line, startColumn: text.split('\n')[line - 1].indexOf(part) + 1, text: part, selections: 1 });
      if (!picked.ok) throw new Error(part);
      const done = planCalculate(programOf(control, text), picked.selection, DEFAULT_ROUNDING, (issue) => issue.reason);
      return done.ok ? done.text : done.issue.reason;
    };
    const klartext = 'heidenhain-klartext';
    // Behind the sum.
    expect(plan(klartext, 'Q1 = 10+7 ~\n; NOTE ~\n* 3', 1, '10+7')).toBe('notArithmetic');
    expect(plan(klartext, 'Q1 = 10+7 ~\n; NOTE\n* 3', 1, '10+7')).toBe('notArithmetic');
    expect(plan(klartext, 'Q1 = 10+7 ~\n\n* 3', 1, '10+7')).toBe('notArithmetic');
    expect(plan(klartext, 'Q1 = 10+7 ~ \n; A ~\n\n; B ~\n/ 3', 1, '10+7')).toBe('notArithmetic');
    expect(plan('okuma-osp/', 'V1=10+7\n(NOTE)\n$ *3', 1, '10+7')).toBe('notArithmetic');
    // In front of it.
    expect(plan(klartext, 'Q1 = 2 * ~\n; NOTE ~\n10+7', 3, '10+7')).toBe('notArithmetic');
    expect(plan(klartext, 'Q1 = 2 * ~\n\n10+7', 3, '10+7')).toBe('notArithmetic');
    expect(plan(klartext, 'Q1 = 2 * ~\n; NOTE\n10+7', 3, '10+7')).toBe('notArithmetic');
    // A comment in the middle of the line.
    expect(calculated('fanuc-gcode/calculator', '#1=10+7 (NOTE) *3', '10+7')).toBe('notArithmetic');
    expect(calculated('fanuc-gcode/calculator', '#1=10+7 (NOTE)', '10+7')).toBe('#1=17 (NOTE)');
    // The next parameter of a cycle is no part of the sum.
    expect(plan(klartext, 'CYCL DEF 200 ~\nQ200=10+2 ~\n; NOTE ~\nQ201=-20', 2, '10+2')).toBe('Q200=12 ~');
    expect(plan(klartext, 'CYCL DEF 200 ~\nQ200=10+2 ~\n\nQ201=-20', 2, '10+2')).toBe('Q200=12 ~');
    expect(plan(klartext, 'Q1 = 10+7\n\nL X+3', 1, '10+7')).toBe('Q1 = 17');
    expect(plan(klartext, 'Q1 = 10+7 ; NOTE\nQ2 = 3', 1, '10+7')).toBe('Q1 = 17 ; NOTE');
  });

  it('holds for Replace over the arithmetic of a word too', () => {
    expect(replaced('sinumerik/', 'G1 X=10+7 MOD 3', '10+7', result('17'))).toBe('variable');
    expect(replaced('sinumerik/', 'G1 X=10+7', '10+7', result('17'))).toBe('G1 X=17');
  });
});

describe('a value that rounding would take away', () => {
  it('is not written as 0', () => {
    expect(calculated('sinumerik/', 'R1=0.0001*2', '0.0001*2')).toBe('roundsToZero');
    expect(calculated('sinumerik/', '; DEPTH 0.0001*2', '0.0001*2')).toBe('roundsToZero');
    expect(replaced('fanuc-gcode/is-b', 'G1 X5.', 'X5.', result('0.0004'))).toBe('roundsToZero');
    expect(replaced('fanuc-gcode/is-b', 'G1 X5.', 'X5.', result('-0.0004'))).toBe('roundsToZero');
    expect(inserted('fanuc-gcode/calculator', 'G1 X|', result('0.0004'))).toBe('roundsToZero');
    expect(inserted('fanuc-gcode/calculator', 'M3|', result('0.4', 'rev/min', 'speed', 0), { asWord: true })).toBe('roundsToZero');
  });

  it('is written as 0 when it is 0, and as itself with enough decimals', () => {
    expect(calculated('sinumerik/', 'R1=2-2', '2-2')).toBe('R1=0');
    expect(replaced('fanuc-gcode/calculator', 'G1 X5.', 'X5.', result('0'))).toBe('G1 X0.');
    expect(inserted('fanuc-gcode/calculator', 'G20\nG1 X|', result('0.0004'))).toBe('G1 X0.0004');
  });
});

describe('Calculate Selection has the rules of Replace', () => {
  it.each([
    ['fanuc-gcode/calculator', 'S1001/2 M3', '1001/2'],
    ['fanuc-lathe/is-b', 'G97 S1001/2 M3', '1001/2'],
    ['fanuc-gcode/calculator', 'S100-200 M3', '100-200'],
    ['fanuc-gcode/calculator', 'G94 F100-200', '100-200'],
    ['fanuc-gcode/calculator', 'T5/2 M6', '5/2'],
  ])('%s: %s is refused', (control, text, part) => {
    expect(calculated(control, text, part)).toBe('notExact');
  });

  it('keeps the sign Klartext writes on a number', () => {
    expect(calculated('heidenhain-klartext', 'L X-12+20 Y+5', '-12+20')).toBe('L X+8 Y+5');
    expect(calculated('fanuc-gcode/calculator', 'G1 X-12+20 Y5', '-12+20')).toBe('G1 X8 Y5');
  });

  it('does not write a subprogram number with a point', () => {
    expect(inserted('sinumerik/', 'L|', result('5'))).toBe('needsAddress');
    expect(replaced('sinumerik/', 'L5', 'L5', result('6'))).toBe('noNumber');
  });
});

describe('a sign beside the cursor', () => {
  it.each([
    ['fanuc-gcode/calculator', 'G1 X-|', '-5'],
    ['fanuc-gcode/calculator', 'G1 X|-5.', '5'],
    ['fanuc-gcode/calculator', 'G1 X| -5.', '5'],
    ['fanuc-gcode/calculator', '#1=2-|', '-5'],
    ['sinumerik/', 'R1=R2+|', '-5'],
    ['sinumerik/', 'R1=|*2', '5'],
    ['heidenhain-klartext', 'L X-|', '-5'],
  ])('%s: %s takes no %s', (control, text, value) => {
    expect(['needsAddress', 'notExact']).toContain(inserted(control, text, result(value)));
  });

  it('is no reason to refuse where the number stands free', () => {
    expect(inserted('fanuc-gcode/calculator', '#1=#2+|', result('5'))).toBe('#1=#2+5');
    expect(inserted('heidenhain-iso', 'G01 X| *', result('5'))).toBe('G01 X5 *');
    expect(inserted('fanuc-gcode/calculator', 'G1 X|(-5.)', result('5'))).toBe('G1 X5(-5.)');
  });
});

describe('Insert as Word looks at the block', () => {
  const speed = result('3183', 'rev/min', 'speed', 0);
  const feed = result('400', 'mm/min', 'feed-per-min', 0);
  const word = (control: string, text: string, value: ReturnType<typeof result>): string => inserted(control, text, value, { asWord: true });
  const klartext = (line: string): string => `BEGIN PGM A MM\nTOOL CALL 1 Z S3000 F400\n${line}`;

  it.each([
    ['fanuc-gcode/calculator', '%|'],
    ['fanuc-gcode/calculator', 'O1000|'],
    ['fanuc-gcode/calculator', 'GOTO 100|'],
    ['fanuc-gcode/calculator', 'IF [#1 EQ 5] GOTO 10|'],
    ['fanuc-gcode/calculator', 'WHILE [#1 LT 5] DO1|'],
    ['fanuc-gcode/calculator', '#1=5|'],
    ['fanuc-gcode/calculator', 'M98 P1000|'],
    ['fanuc-gcode/calculator', 'M99 P30|'],
    ['fanuc-gcode/calculator', 'G65 P9010 A1.|'],
    ['fanuc-gcode/calculator', 'G10 L2 P1 X0|'],
    ['haas/', 'M97 P100|'],
    ['mazak/', 'G65 P9010 A1.|'],
    ['brother/', 'M98 P1000|'],
    ['okuma-osp/', 'CALL O1000|'],
    ['okuma-osp/', 'V1=5|'],
    ['sinumerik/', 'R1=5|'],
    ['sinumerik/', 'GOTOF LAB|'],
    ['sinumerik/', 'IF R1==5 GOTOF LAB|'],
    ['sinumerik/', 'L10 P2|'],
    ['sinumerik/', 'CYCLE83(1,2)|'],
    ['sinumerik/', 'TRANS X5|'],
    ['heidenhain-iso', '%A G71 *|'],
    ['heidenhain-iso', 'G98 L1 *|'],
    ['heidenhain-iso', 'L1,1 *|'],
    ['heidenhain-iso', 'G200 Q200=2 Q201=-20 *|'],
  ])('%s: %s takes no speed and no feed', (control, text) => {
    expect(word(control, `G97 G94\n${text}`, speed)).toBe(control === 'heidenhain-iso' ? 'speedBlock' : 'wrongBlock');
    expect(word(control, `G97 G94\n${text}`, feed)).toBe(control === 'heidenhain-iso' ? 'feedBlock' : 'wrongBlock');
  });

  it.each(['L X+5 R0|', 'CYCL DEF 200 Q200=2|', 'LBL 5|', 'CALL LBL 1|', 'CC X+5|', 'M3|', 'Q1 = 5|', 'FN 0: Q1 = +5|', 'STOP M5|', '|', 'END PGM A MM|'])('Klartext: %s takes no speed', (line) => {
    expect(word('heidenhain-klartext', klartext(line), speed)).toBe('speedBlock');
  });

  it.each(['CYCL DEF 200 Q200=2|', 'LBL 5|', 'CALL LBL 1|', 'CC X+5|', 'M3|', 'Q1 = 5|', '|'])('Klartext: %s takes no feed', (line) => {
    expect(word('heidenhain-klartext', klartext(line), feed)).toBe('feedBlock');
  });

  it.each(['G17 G54 G64 CFTCP', 'G64 SOFT', 'COMPCAD', 'FFWON', 'G642 COMPSURF', 'DYNFINISH', 'G1 X5 G41 KONT', 'ORIWKS', 'LIMS=2500 M3'])('Sinumerik: %s takes a speed and a feed', (line) => {
    expect(word('sinumerik/', `G97 G94\n${line}|`, speed)).toBe(`${line} S3183`);
    expect(word('sinumerik/', `G97 G94\n${line}|`, feed)).toBe(`${line} F400`);
  });

  it.each(['TRAORI|', 'TRANS X5 SOFT|', 'SOFT GOTOF LAB|', 'FINISH(1)|', 'DYNFINISH(1)|', 'FOO=2500|', 'R1=5 SOFT|'])('Sinumerik: %s takes none', (line) => {
    expect(word('sinumerik/', `G97 G94\n${line}`, speed)).toBe('wrongBlock');
    expect(word('sinumerik/', `G97 G94\n${line}`, feed)).toBe('wrongBlock');
  });

  it('writes no second word', () => {
    expect(word('fanuc-gcode/calculator', 'G94\nG1 X5. F200|', feed)).toBe('wordThere');
    expect(word('fanuc-gcode/calculator', 'G97\n|M3 S200', speed)).toBe('wordThere');
    expect(word('heidenhain-klartext', klartext('L X+5 R0 FMAX|'), feed)).toBe('wordThere');
    expect(word('heidenhain-klartext', klartext('L X+5 F AUTO|'), feed)).toBe('wordThere');
    expect(word('heidenhain-klartext', klartext('TOOL CALL 5 Z S800|'), speed)).toBe('wordThere');
    expect(word('sinumerik/', 'G97\nS1=200 M3|', speed)).toBe('wordThere');
    // The word of the other kind, or of another spindle, is no such word.
    expect(word('fanuc-gcode/calculator', 'G94\nG1 X5. S200|', feed)).toBe('G1 X5. S200 F400');
    expect(word('sinumerik/', 'G97\nS2=200 M3|', speed)).toBe('S2=200 M3 S3183');
  });

  it.each([
    ['|TOOL CALL Q5 Z', 'TOOL CALL Q5 Z S3183'],
    ['TOOL CALL| QS1 Z', 'TOOL CALL QS1 Z S3183'],
    ['TOOL CALL Q5| Z DL+0.1', 'TOOL CALL Q5 Z S3183 DL+0.1'],
  ])('Klartext: %s has the tool in a parameter', (line, expected) => {
    expect(word('heidenhain-klartext', klartext(line), speed)).toBe(expected);
  });

  it.each([
    ['CYCL CALL POS X+5 Y+5 Z+0|', 'CYCL CALL POS X+5 Y+5 Z+0 F400'],
    ['CYCL CALL POS| X+5 Y+5 Z+0 M3', 'CYCL CALL POS X+5 Y+5 Z+0 F400 M3'],
    ['FL IX+10 Y+20 RR|', 'FL IX+10 Y+20 RR F400'],
    ['12 FL| IX+10 Y+20 RR M8', '12 FL IX+10 Y+20 RR F400 M8'],
    ['FLT X+25 LEN 12.5 AN+35 RL|', 'FLT X+25 LEN 12.5 AN+35 RL F400'],
    ['SPL X+5 K1X+1 K2X+2|', 'SPL X+5 K1X+1 K2X+2 F400'],
  ])('Klartext: %s takes a feed', (line, expected) => {
    expect(word('heidenhain-klartext', klartext(line), feed)).toBe(expected);
    expect(word('heidenhain-klartext', klartext(line), speed)).toBe('speedBlock');
  });

  it('writes no second feed there, and says that it does not know the feed of FC', () => {
    expect(word('heidenhain-klartext', klartext('CYCL CALL POS X+5 FMAX|'), feed)).toBe('wordThere');
    expect(word('heidenhain-klartext', klartext('FL X+5 RR F100|'), feed)).toBe('wordThere');
    expect(word('heidenhain-klartext', klartext('CYCL CALL|'), feed)).toBe('feedBlock');
    expect(word('heidenhain-klartext', klartext('CYCL CALL PAT|'), feed)).toBe('feedBlock');
    expect(word('heidenhain-klartext', klartext('FC DR- R10|'), feed)).toBe('otherKind');
    expect(word('heidenhain-klartext', klartext('FCT DR- R10|'), feed)).toBe('otherKind');
    expect(word('heidenhain-klartext', klartext('FC DR- R10|'), speed)).toBe('speedBlock');
  });

  it.each([
    ['heidenhain-klartext', 'TOOL CALL 5 Z ; ROUGHER|', speed, 'TOOL CALL 5 Z S3183 ; ROUGHER'],
    ['heidenhain-klartext', 'L X+5 R0 M3 ;NOTE|', feed, 'L X+5 R0 F400 M3 ;NOTE'],
    ['heidenhain-klartext', 'L X+0 F125 M128 ; NOTE  |', feed, 'L X+0 F125 M128 F400 ; NOTE  '],
    ['sinumerik/', 'M3 ; NOTE|', speed, 'M3 S3183 ; NOTE'],
    ['sinumerik/', 'M3; NOTE|', speed, 'M3 S3183 ; NOTE'],
    // The `;` that ends a block is a mark, also with a comment behind it.
    ['fanuc-gcode/calculator', 'M3 ;|', speed, 'M3 S3183 ;'],
    ['fanuc-gcode/calculator', 'M3;(NOTE)|', speed, 'M3 S3183 ;(NOTE)'],
  ])('%s: %s has the word in front of the comment and the end of the block', (control, line, value, expected) => {
    expect(word(control, control === 'heidenhain-klartext' ? klartext(line) : `G97 G94\n${line}`, value)).toBe(expected);
  });

  it('looks at the block in front of the comment', () => {
    expect(word('heidenhain-klartext', klartext('L X+5 F100 ; NOTE|'), feed)).toBe('wordThere');
    expect(word('heidenhain-klartext', klartext('LBL 1 ; NOTE|'), feed)).toBe('feedBlock');
  });

  it.each([
    ['|$ Z5', '$ F0.25 Z5'],
    ['|  $ Z5', '  $ F0.25 Z5'],
    ['$| Z5', '$ F0.25 Z5'],
    ['$|Z5', '$ F0.25 Z5'],
    ['$ Z5|', '$ Z5 F0.25'],
  ])('Okuma: %s keeps the mark that carries the block on in front', (line, expected) => {
    expect(word('okuma-osp/okuma-1mm', `G95\nG1 X50\n${line}`, result('0.25', 'mm/rev', 'feed-per-rev'))).toBe(expected);
  });

  it('writes no number in front of that mark', () => {
    expect(inserted('okuma-osp/okuma-1mm', 'G1 X50\n|$ Z5', result('5'))).toBe('needsAddress');
    expect(inserted('okuma-osp/okuma-1mm', 'G1 X50\n$ Z|', result('5'))).toBe('$ Z5');
  });

  it.each(['TOOL CALL 5 Z S(VC=200)|', 'TOOL CALL 5 Z S( VC = 200 )|', '|TOOL CALL 5 Z S(VC=200)', 'TOOL CALL 5 Z| S (VC=200) F400'])('Klartext: %s has its speed as a cutting speed', (line) => {
    expect(word('heidenhain-klartext', klartext(line), speed)).toBe('wordThere');
  });

  it('puts the speed over that cutting speed where it is selected', () => {
    expect(replaced('heidenhain-klartext', klartext('TOOL CALL 5 Z S(VC=200) F400'), 'S(VC=200)', speed)).toBe('TOOL CALL 5 Z S3183 F400');
    expect(replaced('heidenhain-klartext', klartext('TOOL CALL 5 Z S( VC = 200 )'), 'S( VC = 200 )', speed)).toBe('TOOL CALL 5 Z S3183');
  });

  it.each(['D00 Q1 P01 +5 *|', 'N20 D01 Q1 P01 +5 P02 +3| *', 'N20 G99 T1 L+0 R+5 *|', 'N20 G30 G17 X+0 Y+0 Z-40 *|', 'N20 G31 X+100 Y+100 Z+0| *', 'N20 G54 X+5 *|', 'N20 G28 X *|', 'G73 G90 H+35 *|', 'N20 G79 *|'])('DIN/ISO: %s takes no feed and no speed', (line) => {
    expect(word('heidenhain-iso', `%A G71 *\nG90 *\n${line}`, feed)).toBe('feedBlock');
    expect(word('heidenhain-iso', `%A G71 *\nG90 *\n${line}`, speed)).toBe('speedBlock');
  });

  it('DIN/ISO: the F of G80 and G72 is their own', () => {
    expect(word('heidenhain-iso', '%A G71 *\nN20 G80 A+30 *|', feed)).toBe('ownFeed');
    expect(word('heidenhain-iso', '%A G71 *\nN20 G72 *|', feed)).toBe('ownFeed');
    expect(word('heidenhain-iso', '%A G71 *\nN20 G80 A+30 *|', speed)).toBe('speedBlock');
  });

  it.each([
    ['N20 G01 G40 G90 X+5 M99 *|', 'N20 G01 G40 G90 X+5 M99 F400 *'],
    ['N20 X+5 M101| *', 'N20 X+5 M101 F400 *'],
    ['N20 G26 R5| *', 'N20 G26 R5 F400 *'],
    ['N20 T5 G17 S3000 *|', 'N20 T5 G17 S3000 F400 *'],
    ['N20 FL X+5| *', 'N20 FL X+5 F400 *'],
  ])('DIN/ISO: %s takes a feed', (line, expected) => {
    expect(word('heidenhain-iso', `%A G71 *\nG90 *\n${line}`, feed)).toBe(expected);
  });

  it('writes it where the block has it', () => {
    expect(word('heidenhain-klartext', klartext('TOOL CALL 5 Z|'), speed)).toBe('TOOL CALL 5 Z S3183');
    expect(word('heidenhain-klartext', klartext('|TOOL CALL 5 Z'), speed)).toBe('TOOL CALL 5 Z S3183');
    expect(word('heidenhain-klartext', klartext('TOOL CALL "D10" Z| F400'), speed)).toBe('TOOL CALL "D10" Z S3183 F400');
    expect(word('heidenhain-klartext', klartext('|10 L X+5 R0 M3'), feed)).toBe('10 L X+5 R0 F400 M3');
    expect(word('heidenhain-klartext', klartext('L X+5 R0 M3| ; PASS'), feed)).toBe('L X+5 R0 F400 M3 ; PASS');
    expect(word('fanuc-gcode/calculator', 'G97\n|', speed)).toBe('S3183');
    expect(word('sinumerik/', 'G97\nLAB: M3|', speed)).toBe('LAB: M3 S3183');
    expect(word('fanuc-lathe/calculator', 'G99\nG71 P10 Q20 U0.4 W0.1|', result('0.2', 'mm/rev', 'feed-per-rev'))).toBe('G71 P10 Q20 U0.4 W0.1 F0.2');
  });
});

describe('Insert as Word behind an M function with a feed of its own', () => {
  const feed = result('750', 'mm/min', 'feed-per-min', 0);
  const at = (line: string, value = feed): string => inserted('heidenhain-klartext', `BEGIN PGM A MM\nTOOL CALL 1 Z S3000 F400\n${line}`, value, { asWord: true });
  const iso = (line: string, value = feed): string => inserted('heidenhain-iso', `%A G71 *\nG90 *\n${line}`, value, { asWord: true });

  it.each([
    ['L X+0 Y+38.5 F125 M140 MB 50|', 'L X+0 Y+38.5 F125 M140 MB 50 F750'],
    ['L X+0 Y+38.5 M140 MB 50|', 'L X+0 Y+38.5 M140 MB 50 F750'],
    ['L X+0 Y+38.5 M140| MB 50', 'L X+0 Y+38.5 M140 MB 50 F750'],
    ['L X+0 FMAX M140 MB MAX|', 'L X+0 FMAX M140 MB MAX F750'],
    ['L X+0 IB-15 RL F125 M128|', 'L X+0 IB-15 RL F125 M128 F750'],
    ['L X+0 M3 M128| ; TILTED', 'L X+0 M3 M128 F750 ; TILTED'],
    // In front of the function it is the feed of the cut, also where the function has its own.
    ['L X+0 Y+38.5 R0| M140 MB 50 F750', 'L X+0 Y+38.5 R0 F750 M140 MB 50 F750'],
    ['|L X+0 M128', 'L X+0 F750 M128'],
    ['L X+0 M3| M128', 'L X+0 F750 M3 M128'],
  ])('Klartext: %s', (line, expected) => {
    expect(at(line)).toBe(expected);
  });

  it('writes no second one, and nothing else than such a feed', () => {
    expect(at('L X+0 M140 MB 50| F750')).toBe('wordThere');
    expect(at('L X+0 F125 M128 F1000|')).toBe('wordThere');
    expect(at('L X+0 F125| M128')).toBe('wordThere');
    expect(at('L X+0 M128|', result('0.2', 'mm/rev', 'feed-per-rev'))).toBe('ownFeed');
    expect(at('L X+0 M136 M140 MB 50|', result('0.2', 'mm/rev', 'feed-per-rev'))).toBe('ownFeed');
    expect(at('L X+0 M136 M140 MB 50|')).toBe('ownFeed');
  });

  it('does not guess which function a feed behind the next one belongs to', () => {
    expect(at('L X+0 M128 M3|')).toBe('ownFeed');
    expect(iso('G01 X+0 M128 M3| *')).toBe('ownFeed');
  });

  it('does not take the factor of M103 for a feed', () => {
    expect(at('L X+0 M103|')).toBe('ownFeed');
    expect(iso('G01 X+0 M103| *')).toBe('ownFeed');
    expect(at('L X+0| M103 F20')).toBe('L X+0 F750 M103 F20');
    expect(replaced('heidenhain-klartext', 'BEGIN PGM A MM\nL X+0 F100 M103 F20', 'F20', feed)).toBe('ownFeed');
    expect(replaced('heidenhain-klartext', 'BEGIN PGM A MM\nL X+0 F100 M103 F20', 'F20', result('30'))).toBe('L X+0 F100 M103 F30');
  });

  it('holds for DIN/ISO', () => {
    expect(iso('G01 X+0 F125 M140 MB50| *')).toBe('G01 X+0 F125 M140 MB50 F750 *');
    expect(iso('G01 X+0 M128 F1000| *')).toBe('wordThere');
    expect(iso('G01 X+0| M128 F1000 *')).toBe('G01 X+0 F750 M128 F1000 *');
  });

  it('leaves the other M functions as they are', () => {
    expect(at('L X+0 M118 X1 Y1 B5|')).toBe('L X+0 F750 M118 X1 Y1 B5');
    expect(at('L X+0 R0 M3 M8|')).toBe('L X+0 R0 F750 M3 M8');
  });
});

describe('Replace keeps the address', () => {
  it.each([
    ['sinumerik/', 'G1 X50. R2.', 'R2.'],
    ['sinumerik/', 'G1 X50. R2.5', 'R2.5'],
    ['fanuc-gcode/calculator', 'G1 X50. Y20.', 'X50. Y20.'],
    ['heidenhain-klartext', 'L X+50 Y+20 R0', 'X+50 Y+20'],
  ])('%s: %s, no number over [%s]', (control, text, part) => {
    expect(replaced(control, text, part, result('40'))).toBe('needsAddress');
  });

  it('still takes an expression that is a value, and text of a comment', () => {
    expect(replaced('sinumerik/', 'R1=R2+5', 'R2+5', result('40'))).toBe('R1=40');
    expect(replaced('fanuc-gcode/calculator', '#1=#2+5', '#2+5', result('40'))).toBe('#1=40');
    expect(replaced('heidenhain-klartext', 'Q1 = Q2 * 3', 'Q2 * 3', result('40'))).toBe('Q1 = 40');
    expect(replaced('sinumerik/', 'R2=5', 'R2', result('40'))).toBe('R2=40');
    expect(replaced('sinumerik/', '; WAS R2 HERE', 'R2', result('40'))).toBe('; WAS 40 HERE');
  });
});

describe('the pitch of a tap is no cutting feed', () => {
  const perRev = result('0.25', 'mm/rev', 'feed-per-rev', 3);
  const perMin = result('1500', 'mm/min', 'feed-per-min', 0);
  /** The feed per revolution of the tapping card is the pitch. */
  const pitch = { ...perRev, row: { ...perRev.row, value: '1.25', source: { kind: 'card' as const, cardId: 'tapping-feed', title: 'Tapping', label: 'Feed per revolution' } } };

  it.each([
    ['fanuc-gcode/calculator', 'G21 G95\nG84 Z-20. R2. F1.5', 'G84 Z-20. R2. F1.25'],
    ['fanuc-gcode/calculator', 'G21 G95\nM29 S1000\nG84 Z-20. R2. F1.5', 'G84 Z-20. R2. F1.25'],
    ['fanuc-gcode/calculator', 'G21 G95\nG84.2 Z-20. R2. F1.5', 'G84.2 Z-20. R2. F1.25'],
    ['fanuc-gcode/calculator', 'G21 G95\nG84 Z-20. R2. F1.5\nX10. F1.5', 'X10. F1.25'],
    ['fanuc-lathe/calculator', 'G21 G99\nG84 Z-20. F1.5', 'G84 Z-20. F1.25'],
    ['haas/', 'G21 G95\nG84 Z-20. R2. F1.5', 'G84 Z-20. R2. F1.25'],
    ['mazak/', 'G21 G95\nG84.2 Z-20. R2. F1.5', 'G84.2 Z-20. R2. F1.25'],
    ['okuma-osp/okuma-1mm', 'G95\nG184 X50 Z-20 F1.5', 'G184 X50 Z-20 F1.25'],
    ['sinumerik/', 'G95\nG63 Z-20 F1.5', 'G63 Z-20 F1.25'],
  ])('%s, feed per revolution: %s', (control, text, expected) => {
    expect(replaced(control, text, 'F1.5', perRev)).toBe('threadLead');
    expect(inserted(control, text.replace(/ F1\.5$/, '|'), perRev, { asWord: true })).toBe('threadLead');
    expect(replaced(control, text, 'F1.5', pitch)).toBe(expected);
    // The user's own number is his business.
    expect(replaced(control, text, 'F1.5', result('1.25'))).toBe(expected);
  });

  it('takes a feed per minute where F is one', () => {
    expect(replaced('fanuc-gcode/calculator', 'G21 G94\nG84 Z-20. R2. F1000.', 'F1000.', perMin)).toBe('G84 Z-20. R2. F1500.');
    expect(replaced('haas/', 'G21 G94\nG84 Z-20. R2. F1000.', 'F1000.', perMin)).toBe('G84 Z-20. R2. F1500.');
  });

  it('leaves every other feed per revolution alone', () => {
    expect(replaced('fanuc-gcode/calculator', 'G21 G95\nG84 Z-20. R2. F1.5\nG80\nG1 X5. F0.1', 'F0.1', perRev)).toBe('G1 X5. F0.25');
    expect(replaced('fanuc-gcode/calculator', 'G21 G95\nG81 Z-20. R2. F0.1', 'F0.1', perRev)).toBe('G81 Z-20. R2. F0.25');
    expect(replaced('heidenhain-klartext', 'BEGIN PGM A MM\nCYCL DEF 206 Q200=2 Q201=-20 Q206=150\nM136\nL X+5 F0.1', 'F0.1', perRev)).toBe('L X+5 F0.25');
  });
});
