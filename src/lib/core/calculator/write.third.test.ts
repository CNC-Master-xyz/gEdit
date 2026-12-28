// What the third reading of the calculator's NC rules found in the writing, control by control, with
// the states of the real modal index. Every line here was written for these tests. In a write, the
// last line of the text is the one that is changed; `|` is the cursor.

import { describe, expect, it } from 'vitest';
import { toTextSelection } from './selection';
import { DEFAULT_ROUNDING } from './types';
import { planCalculate } from './write';
import { calculated, inserted, programOf, reads, replaced, result } from '../../../../tests/unit/helpers/calculatorProgram';

/** Calculate Selection over `part` of the first line of a text whose block goes on below. */
function calculatedFirst(control: string, text: string, part: string): string {
  const picked = toTextSelection({ startLine: 1, startColumn: text.indexOf(part) + 1, text: part, selections: 1 });
  if (!picked.ok) throw new Error(picked.issue.reason);
  const write = planCalculate(programOf(control, text), picked.selection, DEFAULT_ROUNDING, (issue) => issue.reason);
  return write.ok ? write.text : write.issue.reason;
}

describe('a sum of an Okuma block that goes on behind a line with only the mark', () => {
  const controls = ['okuma-osp', 'okuma-osp-mill'];

  it('is not calculated: the rest of it stands further down', () => {
    for (const control of controls)
      for (const first of ['V1=10+2', 'G1 X=10+2'])
        for (const between of ['$(NOTE)', '$', '$ (NOTE)', '$(A)\n$(B)', '$(NOTE)\n\n(NOTE)'])
          for (const rest of ['$*3', '$/3']) expect(calculatedFirst(control, `${first}\n${between}\n${rest}`, '10+2')).toBe('notArithmetic');
  });

  it('is calculated where the block ends there, or goes on with a new word', () => {
    for (const control of controls)
      for (const below of ['$(NOTE)', '$(NOTE)\nX5', '$(NOTE)\n$ Z5', '$\n$ Z5']) expect(calculatedFirst(control, `V1=10+2\n${below}`, '10+2')).toBe('V1=12');
  });
});

describe('the F behind M103 of Heidenhain is a factor in per cent', () => {
  const klartext = (line: string, units = 'MM'): string => `BEGIN PGM A ${units}\nTOOL CALL 1 Z S3000 F400\n${line}`;
  const iso = (line: string): string => `%A G71 *\nG90 *\n${line}`;
  const feed = result('480.5', 'mm/min', 'feed-per-min', 1);

  it('takes no feed of a card, however it is written', () => {
    for (const value of [feed, result('0.2', 'mm/rev', 'feed-per-rev'), result('12.345', 'mm'), result('3183', 'rpm', 'speed')]) {
      expect(inserted('heidenhain-klartext', klartext('L X+5 M103 F|'), value)).toBe('ownFeed');
      expect(inserted('heidenhain-iso', iso('G01 X+5 M103 F| *'), value)).toBe('ownFeed');
      expect(replaced('heidenhain-klartext', klartext('L X+5 M103 F20'), '20', value)).toBe('ownFeed');
    }
  });

  it('takes a typed number, in an inch program too', () => {
    for (const units of ['MM', 'INCH']) {
      expect(inserted('heidenhain-klartext', klartext('L X+5 M103 F|', units), result('30'))).toBe('L X+5 M103 F30');
      expect(replaced('heidenhain-klartext', klartext('L X+5 M103 F20', units), 'F20', result('30'))).toBe('L X+5 M103 F30');
    }
  });

  it('is sent without a unit, and the feed in front of it with its own', () => {
    expect(reads('heidenhain-klartext', klartext('L X+5 F125 M103 F20'))).toEqual(['X+5 = 5 mm', 'F125 = 125 mm/min', 'F20 = 20']);
    expect(reads('heidenhain-klartext', klartext('L X+5 M103 F20', 'INCH'), 'F20')).toEqual(['F20 = 20']);
    expect(reads('heidenhain-iso', iso('G01 X+5 F125 M103 F20 *'), 'F20')).toEqual(['F20 = 20']);
    // Whose F it is behind the next M function is not known.
    expect(reads('heidenhain-klartext', klartext('L X+5 M103 M3 F20'), 'F20')).toEqual(['F20: wrongMode']);
  });

  it('leaves the feed of M128 and M140 as it is', () => {
    expect(inserted('heidenhain-klartext', klartext('L X+5 M128 F|'), feed)).toBe('L X+5 M128 F480.5');
    expect(reads('heidenhain-klartext', klartext('L X+5 M140 MB 50 F750'), 'F750')).toEqual(['F750 = 750 mm/min']);
  });
});

describe('Replace keeps the keyword', () => {
  const head = 'BEGIN PGM A MM\nTOOL CALL 1 Z S3000 F400\n';
  const klartext = (line: string, part: string, value = result('600')): string => replaced('heidenhain-klartext', head + line, part, value);

  it.each([
    ['L X+5 M140 MB 50 F750', 'MB 50', 'L X+5 M140 MB 600 F750'],
    ['CHF 2', 'CHF 2', 'CHF 600'],
    ['CHF 2 F100', 'CHF 2', 'CHF 600 F100'],
    ['CYCL DEF 9.1 DWELL 5', 'DWELL 5', 'CYCL DEF 9.1 DWELL 600'],
  ])('%s, [%s] selected: only the number changes', (line, part, expected) => {
    expect(klartext(line, part)).toBe(expected);
  });

  it('holds the kind of the word then too', () => {
    expect(klartext('CHF 2', 'CHF 2', result('12.345', 'mm'))).toBe('CHF 12.345');
    expect(klartext('CHF 2', 'CHF 2', result('480.5', 'mm/min', 'feed-per-min'))).toBe('otherKind');
    expect(klartext('L X+5 M140 MB 50', 'MB 50', result('22.5', '°'))).toBe('otherKind');
    expect(replaced('sinumerik/', 'ROT RPL=45', 'RPL=45', result('22.5', '°'))).toBe('ROT RPL=22.5');
    expect(replaced('sinumerik/', 'ROT RPL=45', 'RPL=45', result('12.345', 'mm'))).toBe('otherKind');
  });

  it.each([
    ['heidenhain-klartext', 'CYCL DEF 9.0 DWELL TIME', 'DWELL TIME'],
    ['heidenhain-klartext', 'CALL LBL 5 REP 3', 'REP 3'],
    ['heidenhain-klartext', 'CALL LBL 5 REP 3', 'CALL LBL 5'],
    ['heidenhain-klartext', 'L X+5 M140 MB MAX', 'MB MAX'],
    ['heidenhain-klartext', 'L X+5 R0 FMAX M3', 'FMAX M3'],
    ['sinumerik/', 'G1 G41 CFC X50', 'G41 CFC'],
    ['sinumerik/', 'N20 CFC X50', 'N20 CFC'],
  ])('%s: %s, no number over [%s]', (control, line, part) => {
    const text = control === 'heidenhain-klartext' ? head + line : line;
    expect(replaced(control, text, part, result('600'))).toBe('needsAddress');
    expect(replaced(control, text, part, result('480.5', 'mm/min', 'feed-per-min'))).toBe('needsAddress');
  });

  it('still writes a number over a function that is a value', () => {
    expect(klartext('Q1 = SIN 30', 'SIN 30')).toBe('Q1 = 600');
    expect(replaced('fanuc-gcode/calculator', '#1=SIN[30]', 'SIN[30]', result('600'))).toBe('#1=600');
  });
});

describe('a number that picks or counts something takes whole numbers from 0 up', () => {
  it.each([
    ['fanuc-gcode/is-b', 'G54.1 P5', 'P5'],
    ['fanuc-gcode/is-b', 'G10 L2 P1 X0 Y0', 'P1'],
    ['fanuc-gcode/is-b', 'G10 L2 P1 X0 Y0', 'L2'],
    ['fanuc-gcode/is-b', 'G5.1 Q1', 'Q1'],
    ['fanuc-gcode/is-b', 'G81 X10. Z-5. R2. L3 F100', 'L3'],
    ['fanuc-gcode/is-b', 'M98 P1000 L2', 'L2'],
    ['fanuc-gcode/is-b', 'M3 S500 P11', 'P11'],
    ['fanuc-gcode', 'G54.1 P5', 'P5'],
    ['haas/', 'G154 P5', 'P5'],
    ['mazak/', 'G54.1 P5', 'P5'],
  ])('%s: %s, [%s]', (control, line, part) => {
    const put = (value: string): string => replaced(control, line, part, result(value));
    expect(put('6')).toBe(line.replace(part, `${part[0]}6`));
    expect(put('6.5')).toBe('notExact');
    expect(put('-6')).toBe('notExact');
    // Behind the address alone, and out of a calculation, the same.
    const open = line.replace(part, `${part[0]}|`);
    expect(inserted(control, open, result('6'))).toBe(line.replace(part, `${part[0]}6`));
    expect(inserted(control, open, result('6.5'))).toBe('notExact');
    expect(calculated(control, line.replace(part, `${part[0]}13/2`), '13/2')).toBe('notExact');
    expect(calculated(control, line.replace(part, `${part[0]}12/2`), '12/2')).toBe(line.replace(part, `${part[0]}6`));
  });

  it('takes 0 where the code data has no lower bound', () => {
    expect(replaced('fanuc-gcode/is-b', 'G10 L2 P1 X0 Y0', 'P1', result('0'))).toBe('G10 L2 P0 X0 Y0');
  });

  it('leaves the dwell of a cycle and a size alone', () => {
    expect(replaced('fanuc-gcode/calculator', 'G83 Z-5. R2. Q1. F100', 'Q1.', result('6.5'))).toBe('G83 Z-5. R2. Q6.5 F100');
    expect(replaced('haas/', 'G4 P2.', 'P2.', result('0.75'))).toBe('G4 P0.75');
  });
});

describe('a number behind a name with a blank, in the old cycles of Klartext', () => {
  const klartext = (line: string, part: string, value: ReturnType<typeof result>): string => replaced('heidenhain-klartext', `BEGIN PGM A MM\nTOOL CALL 1 Z S3000 F400\n${line}`, part, value);
  const length = result('12.345', 'mm');
  const angle = result('22.5', '°');
  const others = [result('0.75', 's'), result('480.5', 'mm/min', 'feed-per-min', 1), result('3183', 'rpm', 'speed'), result('0.2', 'mm/rev', 'feed-per-rev')];

  it.each([
    ['CYCL DEF 11.1 SCL 0.99', '0.99'],
    ['CYCL DEF 11.1 SCL0.99', '0.99'],
    ['CYCL DEF 26.1 X 1.4 Y 0.6 CCX+15 CCY+20', '0.6'],
  ])('%s: a factor takes a typed number only', (line, part) => {
    for (const value of [length, angle, ...others]) expect(klartext(line, part, value)).toBe('otherKind');
    expect(klartext(line, part, result('0.985'))).toBe(line.replace(part, '0.985'));
  });

  it.each([
    ['CYCL DEF 13.1 ANGLE 180', '180', 'CYCL DEF 13.1 ANGLE 22.5'],
    ['CYCL DEF 13.1 WINKEL 180', '180', 'CYCL DEF 13.1 WINKEL 22.5'],
    ['CYCL DEF 13.1 ANGLE 180', 'ANGLE 180', 'CYCL DEF 13.1 ANGLE 22.5'],
    ['CYCL DEF 10.1 ROT +35', '35', 'CYCL DEF 10.1 ROT +22.5'],
  ])('%s, [%s]: an angle takes degrees and a typed number', (line, part, expected) => {
    for (const value of [length, ...others]) expect(klartext(line, part, value)).toBe('otherKind');
    expect(klartext(line, part, angle)).toBe(expected);
    expect(klartext(line, part, result('22.5'))).toBe(expected);
  });

  it('holds for Insert Result behind the name', () => {
    const at = (line: string, value: ReturnType<typeof result>): string => inserted('heidenhain-klartext', `BEGIN PGM A MM\n${line}`, value);
    expect(at('CYCL DEF 11.1 SCL |', length)).toBe('otherKind');
    expect(at('CYCL DEF 13.1 ANGLE |', length)).toBe('otherKind');
    expect(at('CYCL DEF 13.1 ANGLE |', angle)).toBe('CYCL DEF 13.1 ANGLE 22.5');
  });
});

describe('a Sinumerik block that has a feed of its own beside F', () => {
  const minute = result('480.5', 'mm/min', 'feed-per-min', 1);
  const turn = result('0.25', 'mm/rev', 'feed-per-rev', 3);
  const speed = result('3183', 'rpm', 'speed');

  it('takes no F beside FB= and FZ=', () => {
    for (const control of ['sinumerik/', 'sinumerik-mill/']) {
      expect(inserted(control, 'G94\nG1 X20 FB=80|', minute, { asWord: true })).toBe('wordThere');
      expect(inserted(control, 'G94\nG1| X20 FB = 80', minute, { asWord: true })).toBe('wordThere');
      expect(inserted(control, 'G95\nG1 X20 FB=0.1|', turn, { asWord: true })).toBe('wordThere');
      expect(inserted(control, 'G95\nG1 X20 FZ=0.1|', turn, { asWord: true })).toBe('wordThere');
    }
  });

  it('takes the S there, and the F beside a feed for a chamfer or an axis', () => {
    expect(inserted('sinumerik-mill/', 'G94\nG1 X20 FB=80|', speed, { asWord: true })).toBe('G1 X20 FB=80 S3183');
    expect(inserted('sinumerik-mill/', 'G94\nG1 X20 CHF=2 FRC=100|', minute, { asWord: true })).toBe('G1 X20 CHF=2 FRC=100 F480.5');
    expect(inserted('sinumerik-mill/', 'G94\nG1 X20 FA[A]=100|', minute, { asWord: true })).toBe('G1 X20 FA[A]=100 F480.5');
  });
});

describe('DIN/ISO: the feed stands in the tool call and in a block that moves, the speed in the tool call', () => {
  const feed = result('480.5', 'mm/min', 'feed-per-min', 1);
  const speed = result('3183', 'rpm', 'speed');
  const at = (line: string, value: typeof feed): string => inserted('heidenhain-iso', `%A G71 *\nN10 T1 G17 S1000 *\nG90 *\n${line}`, value, { asWord: true });

  it.each(['N20 M3| *', 'N20 M30| *', 'N20 M99| *', 'N20 M128| *', 'N20 I+50 J+50| *', 'N20 G29| *', 'N20 G36 S45| *', 'N20 G40| *', 'N20 G90| *', 'N20 S500| *', 'N20 FPOL X+0 Y+0| *', 'N20 M124 T0.01| *'])('%s takes neither', (line) => {
    expect(at(line, feed)).toBe('feedBlock');
    expect(at(line, speed)).toBe('speedBlock');
  });

  it.each(['N20 G01 X+5| *', 'N20 X+5| *', 'N20 X+Q5 M3| *', 'N20 G02 X+5 Y+5 R+10| *', 'N20 G11 H+60| *', 'N20 H+60| *', 'N20 G91 G13 H+1080 Z+5| *', 'N20 G26 R5| *', 'N20 G40 G90 X+5| *'])('%s takes the feed and no speed', (line) => {
    expect(at(line, feed)).toBe(line.replace('|', ' F480.5'));
    expect(at(line, speed)).toBe('speedBlock');
  });

  it.each(['N20 T5 G17| *', 'N20 T"D10" G17| *', 'N20 T G17| *'])('%s takes both', (line) => {
    expect(at(line, feed)).toBe(line.replace('|', ' F480.5'));
    expect(at(line, speed)).toBe(line.replace('|', ' S3183'));
  });

  it('still changes a word that is there', () => {
    expect(replaced('heidenhain-iso', '%A G71 *\nN20 M3 F100 *', 'F100', feed)).toBe('N20 M3 F480.5 *');
    expect(replaced('heidenhain-iso', '%A G71 *\nN20 S500 M3 *', 'S500', speed)).toBe('N20 S3183 M3 *');
  });
});

describe('Insert as Word at a comment', () => {
  const speed = result('3183', 'rpm', 'speed');
  const at = (control: string, line: string): string => inserted(control, `G97\n${line}`, speed, { asWord: true });
  const brackets = ['fanuc-gcode/calculator', 'fanuc-lathe/calculator', 'haas/', 'mazak/', 'brother/', 'okuma-osp-mill/okuma-1mm'];

  it('puts the word in front of the comments at the end of the block', () => {
    for (const control of brackets) {
      expect(at(control, 'M3 (NOTE)|')).toBe('M3 S3183 (NOTE)');
      expect(at(control, 'M3 (NOTE)  |')).toBe('M3 S3183 (NOTE)  ');
      expect(at(control, 'N10 M3(NOTE)|')).toBe('N10 M3 S3183 (NOTE)');
      expect(at(control, 'M3 (A) (B)|')).toBe('M3 S3183 (A) (B)');
      expect(at(control, 'M3 (A)| (B)')).toBe('M3 S3183 (A) (B)');
      expect(at(control, 'M3 | (NOTE)')).toBe('M3 S3183 (NOTE)');
      // A comment inside the block is no end of it.
      expect(at(control, 'M3 (NOTE)| M8')).toBe('M3 (NOTE) S3183 M8');
    }
    expect(at('fanuc-gcode/calculator', 'M3 (NOTE);|')).toBe('M3 S3183 (NOTE);');
  });

  it('refuses inside a comment, and in a line that has nothing else', () => {
    for (const control of brackets) for (const line of ['M3 (NO|TE)', 'M3 (NOTE|)', 'M3 (NO|TE) M8', '(NOTE)|', '|(NOTE)', '(NO|TE)', 'N10 (NOTE)|']) expect(at(control, line)).toBe('inComment');
    for (const line of ['M3 ; NO|TE', '; NOTE|', '|; NOTE', 'N10 ; NOTE|']) expect(at('sinumerik/', line)).toBe('inComment');
    expect(at('heidenhain-klartext', 'TOOL CALL 5 Z ; NO|TE')).toBe('inComment');
  });

  it('writes in front of a comment of a control with ;, and the plain number into a comment', () => {
    expect(at('sinumerik/', 'M3 ; NOTE|')).toBe('M3 S3183 ; NOTE');
    expect(inserted('fanuc-gcode/calculator', 'G1 X5. (WAS |)', result('5'))).toBe('G1 X5. (WAS 5)');
  });
});

describe('the pitch of a tap in a Heidenhain cycle', () => {
  const card = (value: string, unit: string, cardId: string) => {
    const given = result(value, unit, 'feed-per-rev', 4);
    return { ...given, row: { ...given.row, source: { kind: 'card' as const, cardId, title: '', label: '' } } };
  };
  const cycle = (units: string, line: string): string => `BEGIN PGM A ${units}\nTOOL CALL 1 Z S500\n${line}`;

  it('takes the feed per revolution of the tapping card, and no other', () => {
    const line = 'CYCL DEF 207 Q200=2 Q201=-20 Q239=+1.5 Q203=0 Q204=50';
    const put = (value: ReturnType<typeof card>, units = 'MM', part = 'Q239=+1.5'): string => replaced('heidenhain-klartext', cycle(units, line), part, value);
    expect(put(card('1.25', 'mm/rev', 'tapping-feed'))).toBe(line.replace('+1.5', '+1.25'));
    expect(put(card('0.05', 'in/rev', 'tapping-feed'), 'INCH')).toBe(line.replace('+1.5', '+0.05'));
    expect(put(card('1.25', 'mm/rev', 'tapping-feed'), 'INCH')).toBe('otherUnits');
    expect(put(card('0.2', 'mm/rev', 'milling-feed'))).toBe('otherKind');
    expect(put(card('1.25', 'mm/rev', 'tapping-feed'), 'MM', 'Q201=-20')).toBe('otherKind');
    // The sign is the hand of the thread, and the card knows only the pitch.
    expect(replaced('heidenhain-klartext', cycle('MM', line.replace('+1.5', '-1.5')), 'Q239=-1.5', card('1.25', 'mm/rev', 'tapping-feed'))).toBe('threadLead');
    expect(replaced('heidenhain-iso', '%A G71 *\nG207 Q200=2 Q201=-20 Q239=+1.5 *', 'Q239=+1.5', card('1.25', 'mm/rev', 'tapping-feed'))).toBe('G207 Q200=2 Q201=-20 Q239=+1.25 *');
  });
});

describe('the lead of a Sinumerik thread after G70 and G71', () => {
  const inch = result('0.05', 'in');
  const mm = result('1.25', 'mm');

  it.each(['G33 Z-20 K1.5', 'G331 Z-20 K1.5', 'G332 Z20 K1.5', 'G33 X10 I1.5', 'G34 Z-20 K1.5 F0.1'])('%s: is in the units the program has switched to', (line) => {
    const [part] = /[IK]1\.5/.exec(line)!;
    for (const [units, code, right, wrong, unit] of [['mm', 'G70', inch, mm, 'inch/rev'], ['inch', 'G71', mm, inch, 'mm/rev']] as const) {
      const text = `${code}\n${line}`;
      expect(reads('sinumerik/', text, part, { units })).toEqual([`${part} = 1.5 ${unit}`]);
      expect(replaced('sinumerik/', text, part, right, { params: { units } })).toBe(line.replace(part, `${part[0]}${right.row.value}`));
      expect(replaced('sinumerik/', text, part, wrong, { params: { units } })).toBe('otherUnits');
      expect(replaced('sinumerik/', text, part, result('0.07'), { params: { units } })).toBe(line.replace(part, `${part[0]}0.07`));
    }
  });

  it('leaves the feed as it was: nothing says its unit there', () => {
    expect(reads('sinumerik/', 'G70 G95\nG1 X10 F0.1', 'F0.1')).toEqual(['F0.1: mmOrInch']);
    expect(reads('sinumerik/', 'G70 G95\nG1 X10 CHF=2 FRC=0.1', 'FRC=0.1')).toEqual(['FRC=0.1: mmOrInch']);
  });
});

describe('Calculate Selection at a comment and behind IF', () => {
  it('takes a sum with a comment directly behind it', () => {
    expect(calculated('fanuc-gcode/calculator', '#1=10+2(NOTE)', '10+2')).toBe('#1=12(NOTE)');
    expect(calculated('haas/', '#1=10+2(NOTE)', '10+2')).toBe('#1=12(NOTE)');
    expect(calculated('okuma-osp/', 'V1=10+2(NOTE)', '10+2')).toBe('V1=12(NOTE)');
    // The rest of the sum behind the comment still counts, and so does the block below.
    expect(calculated('fanuc-gcode/calculator', '#1=10+2(NOTE)*3', '10+2')).toBe('notArithmetic');
    expect(calculatedFirst('okuma-osp/', 'V1=10+2(NOTE)\n$*3', '10+2')).toBe('notArithmetic');
    // A bracket of the control is no comment.
    expect(calculated('sinumerik/', 'R1=10+2(3)', '10+2')).toBe('notArithmetic');
  });

  it('takes the first sum of a condition', () => {
    expect(calculated('sinumerik/', 'IF 10+2>R1 GOTOF A', '10+2')).toBe('IF 12>R1 GOTOF A');
    expect(calculated('sinumerik/', 'N10 IF 10+2 == R1', '10+2')).toBe('N10 IF 12 == R1');
    expect(calculated('sinumerik/', 'IF -10+2>R1', '-10+2')).toBe('IF -8>R1');
    expect(calculated('sinumerik/', 'WHILE 10+2>R1', '10+2')).toBe('WHILE 12>R1');
    expect(calculated('sinumerik/', 'UNTIL 10+2>R1', '10+2')).toBe('UNTIL 12>R1');
  });

  it('does not take a part of one', () => {
    for (const line of ['IF 10+2*3>R1', 'IF 10+2 DIV 3>R1', 'IF NOT 10+2>R1', 'IF 5*10+2>R1', 'IF 10+2<<R1']) expect(calculated('sinumerik/', line, '10+2')).toBe('notArithmetic');
  });
});

describe('a dwell beside a code that has the same word for a number', () => {
  it('takes a fraction of a second on Haas', () => {
    for (const line of ['G54 G4 P2000', 'G4 G54 P2000', 'G54 G4 P2.']) {
      const [part] = /P\S+/.exec(line)!;
      expect(replaced('haas/', line, part, result('0.75', 's'))).toBe(line.replace(part, 'P0.75'));
      expect(replaced('haas/', line, part, result('0.75'))).toBe(line.replace(part, 'P0.75'));
      expect(replaced('haas/', line, part, result('-0.75'))).toBe('notExact');
    }
    // Two numbers with the same letter: each belongs to the code in front of it.
    for (const control of ['haas/', 'brother/']) {
      expect(replaced(control, 'G54.1 P5 G4 P2000', 'P2000', result('0.75', 's'))).toBe('G54.1 P5 G4 P0.75');
      for (const value of [result('0.75', 's'), result('6.5', 's'), result('6.5')]) {
        expect(replaced(control, 'G54.1 P5 G4 P2000', 'P5', value)).toBe('notExact');
        expect(replaced(control, 'G4 P2000 G54.1 P5', 'P5', value)).toBe('notExact');
      }
    }
    // The offset number itself stays a whole one.
    expect(replaced('haas/', 'G154 P5', 'P5', result('0.75'))).toBe('notExact');
  });
});

describe('the time of the sleep mode on Haas', () => {
  it('stays directly behind M95', () => {
    for (const text of ['M95 (00:10)|', 'M95(00:10)|', 'M95| (00:10)']) expect(inserted('haas/', `G97\n${text}`, result('3183', 'rpm', 'speed'), { asWord: true })).toBe('wrongBlock');
    expect(inserted('haas/', 'G97\nM3 (NOTE)|', result('3183', 'rpm', 'speed'), { asWord: true })).toBe('M3 S3183 (NOTE)');
  });
});

describe('a block of a code that stands alone takes no speed and no feed of a card', () => {
  const speed = result('3183', 'rpm', 'speed');
  const feed = result('480.5', 'mm/min', 'feed-per-min', 1);

  it('leaves G5, G5.1, G8 and G54.4 of the Fanuc controls and G54.4 of the Mazak as they are (5h-04, 5h-18)', () => {
    const o = { asWord: true };
    for (const control of ['fanuc-gcode/is-b', 'fanuc-lathe/is-b', 'haas/', 'mazak/']) {
      const head = control === 'fanuc-lathe/is-b' ? 'G97 G98' : 'G97 G94';
      for (const block of control === 'mazak/' ? ['G54.4 P1'] : ['G8 P1', 'G8 P1 R5', 'G54.4 P1', 'G5 P10000', 'G5.1 Q1 R5']) {
        for (const value of [speed, feed]) expect(inserted(control, `${head}\n${block} |`, value, o), `${control}: ${block}`).toBe('wrongBlock');
      }
      expect(inserted(control, `${head}\nM3 |`, speed, o), control).toBe('M3 S3183');
    }
  });
});
