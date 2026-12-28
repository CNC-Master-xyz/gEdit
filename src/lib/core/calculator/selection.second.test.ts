// What the calculator reads from a program: the numbers that pick or count something, whatever the
// machine's number setting. In a write, the last line of the text is the one that is changed; `|` is
// the cursor. Every line here was written for these tests.

import { describe, expect, it } from 'vitest';
import { calculated, inserted, reads, replaced, result } from '../../../../tests/unit/helpers/calculatorProgram';

// The Fanuc family, with the setting a machine of that make has at first and the one with real numbers.
const FANUC = ['fanuc-gcode/is-b', 'fanuc-gcode/calculator', 'fanuc-gcode', 'fanuc-lathe/is-b', 'fanuc-lathe', 'haas/', 'haas', 'mazak/', 'mazak', 'mazak-t/'];

describe('a number that picks or counts something', () => {
  it.each<[string, string]>([
    ['G54.1 P5', 'P5'],
    ['G154 P5', 'P5'],
    ['G10 L2 P1 X0', 'P1'],
    ['G10 L2 P1 X0', 'L2'],
    ['G5.1 Q1', 'Q1'],
    ['G5 P10000', 'P10000'],
    ['G96 S200 P1', 'P1'],
    ['G97 S500 P1', 'P1'],
    ['M3 S500 P11', 'P11'],
    ['M3 P11', 'P11'],
    ['S500 P11', 'P11'],
    ['G0 X5. Y5. L3', 'L3'],
    ['M98 P1000 L2', 'L2'],
    ['M198 P1000 L2', 'L2'],
    ['M97 P10 L3', 'L3'],
    ['G65 P9010 L2 A1.', 'L2'],
    ['G30 P2 X0', 'P2'],
  ])('%s is read and written as it stands', (line, word) => {
    for (const control of FANUC) {
      // The repeats of a drilling cycle, in the block of the cycle and in one behind it.
      const lathe = /lathe|mazak-t/.test(control);
      const text = word === 'L3' && line.startsWith('G0') ? `G99\n${lathe ? 'G83' : 'G81'} X5. Z-5. R2. F100. L3` : line;
      // Every one of these may be 2 or 3.
      const other = word.endsWith('2') ? '3' : '2';
      const last = text.split('\n').at(-1)!;
      expect([control, ...reads(control, text, word)]).toEqual([control, `${word} = ${word.slice(1)}`]);
      expect([control, replaced(control, text, word, result(other))]).toEqual([control, last.replace(word, word[0] + other)]);
      expect([control, replaced(control, text, word, result('12', 'mm'))]).toEqual([control, 'otherKind']);
    }
  });

  it('is so in a block behind the cycle too', () => {
    expect(reads('fanuc-gcode/is-b', 'G81 X5. Z-5. R2. F100.\nX10. L3', 'L3')).toEqual(['L3 = 3']);
    expect(reads('fanuc-gcode/is-b', 'G76 X5. Z-5. R2. Q0.1 F100. L3', 'L3')).toEqual(['L3 = 3']);
    expect(inserted('fanuc-gcode/is-b', 'G81 X5. Z-5. R2. F100. L|', result('4'))).toBe('G81 X5. Z-5. R2. F100. L4');
  });

  it('is a number on an Okuma that counts in micrometres', () => {
    const lathe = 'okuma-osp/okuma-1um';
    expect(reads(lathe, 'M13 SB=500', 'SB=500')).toEqual(['SB=500 = 500']);
    expect(replaced(lathe, 'M13 SB=500', 'SB=500', result('800'))).toBe('M13 SB=800');
    expect(replaced(lathe, 'M13 SB=500', 'SB=500', result('1200', 'rev/min', 'speed', 0))).toBe('M13 SB=1200');
    expect(replaced(lathe, 'M13 SB=500', 'SB=500', result('12', 'mm'))).toBe('otherKind');
    expect(reads(lathe, 'P20')).toEqual(['P20 = 20']);
    expect(reads(lathe, 'G15 H3', 'H3')).toEqual(['H3 = 3']);
    expect(reads('okuma-osp-mill/okuma-1um', 'G15 H3', 'H3')).toEqual(['H3 = 3']);
  });
});

describe('a number that may count steps of the machine', () => {
  it('stays refused beside the ones that do not', () => {
    // A scale factor: without a decimal point it is a count of a step that a parameter sets.
    for (const control of ['fanuc-gcode/is-b', 'mazak/']) expect(reads(control, 'G51 X0 Y0 P2000', 'P2000')).toEqual(['P2000: unknownStep']);
    // The same letter with two meanings in one block.
    expect(reads('fanuc-gcode/is-b', 'G51 X0 Y0 P2000 M3 S500', 'P2000')).toEqual(['P2000: unknownStep']);
    expect(reads('fanuc-lathe/is-b', 'G1 X50. A45000', 'A45000')).toEqual(['A45000: unknownStep']);
    expect(reads('fanuc-gcode/is-b', 'G65 P9010 A1. E5', 'E5')).toEqual(['E5: unknownStep']);
    expect(reads('fanuc-gcode/is-b', 'G1 X50. L5000', 'L5000')).toEqual(['L5000: unknownStep']);
    // A turning cycle of a lathe has no repeats.
    expect(reads('fanuc-lathe/is-b', 'G99\nG76 X20. Z-10. L5000 F1.5', 'L5000')).toEqual(['L5000: unknownStep']);
    // A dwell stays one, also beside a spindle that is started.
    expect(reads('fanuc-gcode/is-b', 'G4 P1000 M3', 'P1000')).toEqual(['P1000: timeSteps']);
    expect(reads('mazak/', 'G82 X5. Z-3. R2. P500 F100. M3', 'P500')).toEqual(['P500: timeSteps']);
  });

  it('is one on an Okuma in micrometres also with a decimal point', () => {
    // OSP-P300 LG33-019-R22, p. 39-40: the unit multiplies every number, X100010. and X100010 alike.
    for (const word of ['A45.', 'B45.', 'A45000']) expect(reads('okuma-osp/okuma-1um', `G1 ${word}`, word)).toEqual([`${word}: unknownStep`]);
  });
});

describe('the feed and the cutting speed after a Sinumerik code for the units', () => {
  const perMinute = { mm: result('480', 'mm/min', 'feed-per-min', 1), inch: result('18.5', 'in/min', 'feed-per-min', 1) };

  it.each<[string, { units: 'mm' | 'inch' }, 'mm' | 'inch']>([
    ['G700', { units: 'mm' }, 'inch'],
    ['G700', { units: 'inch' }, 'inch'],
    ['G710', { units: 'inch' }, 'mm'],
    ['G710', { units: 'mm' }, 'mm'],
  ])('%s switches the feed too, on a machine in %o', (code, params, units) => {
    for (const control of ['sinumerik/', 'sinumerik-mill/']) {
      const text = `${code} G94\nG1 X2 F500`;
      const value = perMinute[units].row.value;
      expect(reads(control, text, 'F500', params)).toEqual([`F500 = 500 ${units}/min`]);
      expect(replaced(control, text, 'F500', perMinute[units], { params })).toBe(`G1 X2 F${value}`);
      expect(inserted(control, `${code} G94\nG1 X2|`, perMinute[units], { params, asWord: true })).toBe(`G1 X2 F${value}`);
      expect(replaced(control, text, 'F500', perMinute[units === 'mm' ? 'inch' : 'mm'], { params })).toBe('otherUnits');
      expect(reads(control, `${code} G95\nG1 X2 F0.1`, 'F0.1', params)).toEqual([`F0.1 = 0.1 ${units}/rev`]);
      expect(reads(control, `${code} G95 FZ=0.1`, 'FZ=0.1', params)).toEqual([`FZ=0.1 = 0.1 ${units}/tooth`]);
    }
  });

  it('G70 and G71 leave the feed in the units of the machine, and the calculator takes none', () => {
    for (const [code, units] of [
      ['G70', 'mm'],
      ['G71', 'inch'],
    ] as const) {
      const text = `${code} G94\nG1 X2 F500`;
      expect(reads('sinumerik/', text, 'F500', { units })).toEqual(['F500: mmOrInch']);
      for (const value of Object.values(perMinute)) expect(['mmOrInch', 'otherUnits']).toContain(replaced('sinumerik/', text, 'F500', value, { params: { units } }));
      expect(replaced('sinumerik/', text, 'F500', result('300'), { params: { units } })).toBe('mmOrInch');
      // The last code counts.
      expect(reads('sinumerik/', `${units === 'mm' ? 'G700' : 'G710'}\n${text}`, 'F500', { units })).toEqual(['F500: mmOrInch']);
    }
  });

  it('the cutting speed under G96 follows all four', () => {
    const feet = result('600', 'ft/min', 'surface-speed', 0);
    const metres = result('180', 'm/min', 'surface-speed', 0);
    for (const [code, unit, right, wrong] of [
      ['G70', 'ft/min', feet, metres],
      ['G700', 'ft/min', feet, metres],
      ['G71', 'm/min', metres, feet],
      ['G710', 'm/min', metres, feet],
    ] as const) {
      for (const units of ['mm', 'inch'] as const) {
        const text = `${code} G96\nS200 M3`;
        expect(reads('sinumerik/', text, 'S200', { units })).toEqual([`S200 = 200 ${unit}`]);
        expect(replaced('sinumerik/', text, 'S200', right, { params: { units } })).toBe(`S${right.row.value} M3`);
        expect(replaced('sinumerik/', text, 'S200', wrong, { params: { units } })).toBe('otherUnits');
      }
    }
  });
});

describe('a Heidenhain feed in an inch program', () => {
  const head = 'BEGIN PGM A INCH\nTOOL CALL 1 Z S3000 F400\n';
  const feed = result('10', 'in/min', 'feed-per-min');

  it('is read in tenths of an inch per minute, with a machine and without', () => {
    for (const [control, text, word] of [
      ['heidenhain-klartext', `${head}L X+1 F100`, 'F100'],
      ['heidenhain-klartext/', `${head}L X+1 F100`, 'F100'],
      ['heidenhain-klartext', 'BEGIN PGM A INCH\nTOOL CALL 1 Z S3000 F100', 'F100'],
      ['heidenhain-iso', 'N10 G70 G90\nN20 G01 X1 F100', 'F100'],
    ]) {
      expect(reads(control, text, word)).toEqual(['F100 = 10 inch/min']);
      expect(replaced(control, text, word, result('12', 'in/min', 'feed-per-min'))).toBe(text.split('\n').at(-1)!.replace('F100', 'F120'));
      expect(replaced(control, text, word, result('12'))).toBe(text.split('\n').at(-1)!.replace('F100', 'F120'));
    }
  });

  it('is written in tenths, with a point for a part of one, and nothing is rounded', () => {
    const replace = (value: string, word = 'F100') => replaced('heidenhain-klartext', `${head}L X+1 ${word}`, word, result(value, 'in/min', 'feed-per-min', 4));
    expect(replace('10.25')).toBe('L X+1 F102.5');
    expect(replace('0.05')).toBe('L X+1 F0.5');
    expect(replace('10.25', 'F100.0')).toBe('L X+1 F102.5');
    expect(inserted('heidenhain-klartext', `${head}L X+1|`, feed, { asWord: true })).toBe('L X+1 F100');
    // A bare number behind the address would say 10 tenths: it goes in as a word.
    expect(inserted('heidenhain-klartext', `${head}L X+1 F|`, feed)).toBe('needsAddress');
    // What goes in comes back.
    expect(reads('heidenhain-klartext', `${head}L X+1 F102.5`, 'F102.5')).toEqual(['F102.5 = 10.25 inch/min']);
  });

  it('is refused where the manuals do not say tenths: the feed of a cycle, and of a rotary axis alone', () => {
    for (const [line, word] of [
      ['CYCL DEF 200 Q200=.1 Q206=150', 'Q206=150'],
      ['L A+90 F100', 'F100'],
      ['L IC+90 B+10 F100', 'F100'],
      ['L X+1 M777 F100', 'F100'],
    ]) {
      expect(reads('heidenhain-klartext', head + line, word)).toEqual([`${word}: inchFeed`]);
      expect(replaced('heidenhain-klartext', head + line, word, feed)).toBe('inchFeed');
      expect(replaced('heidenhain-klartext', head + line, word, result('10'))).toBe('inchFeed');
    }
    // With a linear axis beside it the feed is that of the path.
    expect(reads('heidenhain-klartext', `${head}L X+1 A+90 F100`, 'F100')).toEqual(['F100 = 10 inch/min']);
  });

  it('is still calculated: a sum has the unit its numbers have', () => {
    expect(calculated('heidenhain-klartext', `${head}CYCL DEF 200 Q200=.1 Q206=100+50`, '100+50')).toBe('CYCL DEF 200 Q200=.1 Q206=150');
  });

  it('leaves the feed per revolution, the positions and the mm program alone', () => {
    expect(reads('heidenhain-klartext', `${head}L X+1 FU0.01`)).toEqual(['X+1 = 1 inch', 'FU0.01 = 0.01 inch/rev']);
    expect(reads('heidenhain-klartext', `${head}L X+1 FZ0.002`, 'FZ0.002')).toEqual(['FZ0.002 = 0.002 inch/tooth']);
    expect(reads('heidenhain-klartext', 'BEGIN PGM A MM\nL X+1 F100', 'F100')).toEqual(['F100 = 100 mm/min']);
    // A word that does depend on the machine still says so.
    expect(reads('okuma-osp', 'G1 X50', 'X50')).toEqual(['X50: needsMachine']);
  });
});
