// What kind of value a word takes, control by control, in both directions: the results that belong
// there are written, every other one is refused. In a write, the last line of the text is the one
// that is changed; `|` is the cursor. Every line here was written for these tests.

import { describe, expect, it } from 'vitest';
import { inserted, reads, replaced, result, sent } from '../../../../tests/unit/helpers/calculatorProgram';

const MM = result('12.345', 'mm');
const DEG = result('22.5', '°');

const KLARTEXT = 'heidenhain-klartext';

describe('an axis word that is no position', () => {
  it('is an angle behind a rotation of the coordinate system', () => {
    for (const code of ['ROT', 'AROT', 'ROTS', 'AROTS', 'CROTS']) {
      expect(replaced('sinumerik/', `${code} Z45`, 'Z45', DEG)).toBe(`${code} Z22.5`);
      expect(replaced('sinumerik-mill/', `${code} X45 Y30`, 'X45', DEG)).toBe(`${code} X22.5 Y30`);
      expect(replaced('sinumerik/', `${code} Z45`, 'Z45', MM)).toBe('otherKind');
      expect(inserted('sinumerik/', `${code} Z|`, MM)).toBe('otherKind');
      expect(reads('sinumerik/', `${code} Z45`, 'Z45')).toEqual(['Z45 = 45 deg']);
    }
  });

  it('is an angle in an inch program too', () => {
    expect(replaced('sinumerik/', 'G700\nROT Z45', 'Z45', DEG)).toBe('ROT Z22.5');
    expect(reads('sinumerik/', 'G700\nROT Z45', 'Z45')).toEqual(['Z45 = 45 deg']);
  });

  it('is a factor behind a scaling', () => {
    for (const code of ['SCALE', 'ASCALE']) {
      expect(replaced('sinumerik/', `${code} X2 Y2`, 'X2', MM)).toBe('otherKind');
      expect(replaced('sinumerik/', `${code} X2 Y2`, 'X2', DEG)).toBe('otherKind');
      expect(replaced('sinumerik/', `${code} X2 Y2`, 'X2', result('1.5'))).toBe(`${code} X1.5 Y2`);
      expect(reads('sinumerik/', `${code} X2`, 'X2')).toEqual(['X2 = 2']);
    }
  });

  it('stays a length behind a shift, and a rotary axis an angle', () => {
    expect(replaced('sinumerik/', 'TRANS Z45', 'Z45', MM)).toBe('TRANS Z12.345');
    expect(replaced('sinumerik/', 'ATRANS Z45', 'Z45', DEG)).toBe('otherKind');
    expect(replaced('sinumerik-mill/', 'G0 A45', 'A45', DEG)).toBe('G0 A22.5');
    expect(replaced('sinumerik/', 'ROT Z45\nG1 Z5', 'Z5', MM)).toBe('G1 Z12.345');
  });

  it('takes an angle that was read from the program, and gives none to a length', () => {
    const angle = sent('sinumerik/', 'ROT Z45', 'Z45');
    expect(replaced('sinumerik/', 'G1 Z5', 'Z5', angle)).toBe('otherKind');
    expect(replaced('sinumerik/', 'AROT Z5', 'Z5', angle)).toBe('AROT Z45');
  });
});

describe('the second axis of the plane under G16', () => {
  const mill = 'fanuc-gcode/calculator';

  it('is the angle, and the first one the radius', () => {
    for (const [plane, radius, angle] of [
      ['G17', 'X', 'Y'],
      ['G18', 'Z', 'X'],
      ['G19', 'Y', 'Z'],
    ]) {
      const text = `${plane} G90 G16\nG81 ${radius}100. ${angle}45. R5. F200`;
      expect(replaced(mill, text, `${angle}45.`, DEG)).toBe(`G81 ${radius}100. ${angle}22.5 R5. F200`);
      expect(replaced(mill, text, `${angle}45.`, MM)).toBe('otherKind');
      expect(replaced(mill, text, `${radius}100.`, MM)).toBe(`G81 ${radius}12.345 ${angle}45. R5. F200`);
      expect(replaced(mill, text, `${radius}100.`, DEG)).toBe('otherKind');
      expect(reads(mill, text, `${angle}45.`)).toEqual([`${angle}45. = 45 deg`]);
    }
  });

  it('is so only while G16 is in force, and not in a block whose words the command does not turn', () => {
    expect(replaced(mill, 'G17 G90 G16\nG15\nG0 Y45.', 'Y45.', MM)).toBe('G0 Y12.345');
    for (const code of ['G52', 'G53', 'G92', 'G51.1']) {
      expect(replaced(mill, `G17 G90 G16\n${code} X0. Y45.`, 'Y45.', MM)).toBe(`${code} X0. Y12.345`);
    }
    expect(replaced(mill, 'G17 G90 G16\nG4 X2.', 'X2.', result('1.5', 's'))).toBe('G4 X1.5');
  });

  it('counts the steps of an angle, not those of an inch', () => {
    expect(reads('fanuc-gcode/is-b', 'G20 G17 G90 G16\nX4. Y45000', 'Y45000')).toEqual(['Y45000 = 45 deg']);
    expect(replaced('fanuc-gcode/is-b', 'G17 G90 G16\nX100. Y45000', 'Y45000', DEG)).toBe('X100. Y22.5');
  });
});

describe('a Klartext frame', () => {
  it('takes an angle for the rotation and no result for the factor', () => {
    expect(replaced(KLARTEXT, 'CYCL DEF 10.1 ROT+35', 'ROT+35', DEG)).toBe('CYCL DEF 10.1 ROT+22.5');
    expect(replaced(KLARTEXT, 'CYCL DEF 10.1 ROT+35', 'ROT+35', MM)).toBe('otherKind');
    expect(replaced(KLARTEXT, 'CYCL DEF 11.1 SCL0.9', 'SCL0.9', MM)).toBe('otherKind');
  });
});

const INCH = result('0.45', 'in');
const SECONDS = result('0.75', 's');
const TOOTH = result('0.08', 'mm', 'feed-per-tooth', 3);
const SPEED = result('3183', 'rev/min', 'speed', 0);
const FEED = result('480', 'mm/min', 'feed-per-min', 1);

/** Every kind of result a card or the program can give; the last one in the other units. */
const RESULTS = { length: MM, angle: DEG, time: SECONDS, tooth: TOOTH, speed: SPEED, feed: FEED };

const DRILL = 'CYCL DEF 200 Q200=2 Q201=-20 Q206=150 Q202=5 Q210=0 Q203=+0 Q204=50 Q211=0';
const DWELL = 'CYCL DEF 9.0 DWELL TIME\nCYCL DEF 9.1 DWELL 5';

describe('a word takes the results of its own kind, and no other', () => {
  it.each<[control: string, text: string, word: string, kind: keyof typeof RESULTS, written: string]>([
    ['sinumerik/', 'G1 X30 CHF=2', 'CHF=2', 'length', 'CHF=12.345'],
    ['sinumerik/', 'G1 X30 CHR=2', 'CHR=2', 'length', 'CHR=12.345'],
    ['sinumerik/', 'G1 X30 RND=2', 'RND=2', 'length', 'RND=12.345'],
    ['sinumerik/', 'RNDM=2', 'RNDM=2', 'length', 'RNDM=12.345'],
    ['sinumerik/', 'G2 X30 Z-5 CR=10', 'CR=10', 'length', 'CR=12.345'],
    ['sinumerik/', 'G641 ADIS=0.5', 'ADIS=0.5', 'length', 'ADIS=12.345'],
    ['sinumerik/', 'G111 X0 Z0\nG1 AP=30 RP=20', 'RP=20', 'length', 'RP=12.345'],
    ['sinumerik/', 'G111 X0 Z0\nG1 AP=30 RP=20', 'AP=30', 'angle', 'AP=22.5'],
    ['sinumerik/', 'G1 X30 ANG=45', 'ANG=45', 'angle', 'ANG=22.5'],
    ['sinumerik/', 'G2 X30 CR=10 AR=60', 'AR=60', 'angle', 'AR=22.5'],
    ['sinumerik/', 'SPOS=45', 'SPOS=45', 'angle', 'SPOS=22.5'],
    ['sinumerik/', 'SPOS[2]=45', 'SPOS[2]=45', 'angle', 'SPOS[2]=22.5'],
    ['sinumerik/', 'SPOSA=45', 'SPOSA=45', 'angle', 'SPOSA=22.5'],
    ['sinumerik/', 'ROT RPL=45', '45', 'angle', 'RPL=22.5'],
    ['sinumerik/', 'G95 FZ=0.1', 'FZ=0.1', 'tooth', 'FZ=0.08'],
    ['sinumerik-mill/', 'G95\nG1 X5 FZ=0.1', 'FZ=0.1', 'tooth', 'FZ=0.08'],

    [KLARTEXT, 'CHF 2', '2', 'length', 'CHF 12.345'],
    [KLARTEXT, 'TOOL CALL 5 Z S3000 F400 DL+0.1 DR-0.2 DR2+0.3', 'DL+0.1', 'length', 'DL+12.345'],
    [KLARTEXT, 'TOOL CALL 5 Z S3000 F400 DL+0.1 DR-0.2 DR2+0.3', 'DR-0.2', 'length', 'DR+12.345'],
    [KLARTEXT, 'TOOL CALL 5 Z S3000 F400 DL+0.1 DR-0.2 DR2+0.3', 'DR2+0.3', 'length', 'DR2+12.345'],
    [KLARTEXT, 'LP PR+30 PA+45', 'PR+30', 'length', 'PR+12.345'],
    [KLARTEXT, 'LP IPR+30 PA+45', 'IPR+30', 'length', 'IPR+12.345'],
    [KLARTEXT, 'LP PR+30 PA+45', 'PA+45', 'angle', 'PA+22.5'],
    [KLARTEXT, 'CP IPA+360 IZ-2 DR-', 'IPA+360', 'angle', 'IPA+22.5'],
    [KLARTEXT, 'PLANE SPATIAL SPA+30 SPB+10 SPC+20 STAY', 'SPA+30', 'angle', 'SPA+22.5'],
    [KLARTEXT, 'PLANE SPATIAL SPA+30 SPB+10 SPC+20 STAY', 'SPB+10', 'angle', 'SPB+22.5'],
    [KLARTEXT, 'PLANE SPATIAL SPA+30 SPB+10 SPC+20 STAY', 'SPC+20', 'angle', 'SPC+22.5'],
    [KLARTEXT, 'PLANE PROJECTED PROPR+24 PROMIN+25 ROT+30 STAY', 'PROMIN+25', 'angle', 'PROMIN+22.5'],
    [KLARTEXT, 'PLANE EULER EULPR+45 EULNU+20 EULROT+22 STAY', 'EULNU+20', 'angle', 'EULNU+22.5'],
    [KLARTEXT, 'CYCL DEF 10.1 ROT+35', 'ROT+35', 'angle', 'ROT+22.5'],
    [KLARTEXT, 'L Z+100 R0 FMAX M140 MB 50', '50', 'length', 'MB 12.345'],
    [KLARTEXT, DWELL, '5', 'time', 'DWELL 0.75'],
    [KLARTEXT, 'CYCL DEF 9.0 VERWEILZEIT\nCYCL DEF 9.1 V.ZEIT 5', '5', 'time', 'V.ZEIT 0.75'],
    [KLARTEXT, DRILL, 'Q200=2', 'length', 'Q200=12.345'],
    [KLARTEXT, DRILL, 'Q202=5', 'length', 'Q202=12.345'],
    [KLARTEXT, DRILL, 'Q203=+0', 'length', 'Q203=+12.345'],
    [KLARTEXT, DRILL, 'Q204=50', 'length', 'Q204=12.345'],
    [KLARTEXT, DRILL, 'Q211=0', 'time', 'Q211=0.75'],
    [KLARTEXT, DRILL, 'Q210=0', 'time', 'Q210=0.75'],
    [KLARTEXT, 'CYCL DEF 200 ~\nQ200=2 ~\nQ201=-20 ~\nQ211=0.5', 'Q211=0.5', 'time', 'Q211=0.75'],
    [KLARTEXT, 'CYCL DEF 207 Q200=+2 Q201=-20 Q239=+1.5', 'Q239=+1.5', 'length', 'Q239=+12.345'],
    [KLARTEXT, 'CYCL DEF 251 Q218=60 Q219=20 Q220=5 Q224=+15', 'Q218=60', 'length', 'Q218=12.345'],
    [KLARTEXT, 'CYCL DEF 251 Q218=60 Q219=20 Q220=5 Q224=+15', 'Q224=+15', 'angle', 'Q224=+22.5'],
    [KLARTEXT, 'CYCL DEF 20 Q1=-20 Q2=1 Q3=+0.5', 'Q3=+0.5', 'length', 'Q3=+12.345'],
    ['heidenhain-iso', 'G200 Q200=2 Q201=-20 Q211=0.5', 'Q200=2', 'length', 'Q200=12.345'],
    ['heidenhain-iso', 'G200 Q200=2 Q201=-20 Q211=0.5', 'Q211=0.5', 'time', 'Q211=0.75'],

    ['fanuc-lathe/is-b', 'G1 X50. A45.', 'A45.', 'angle', 'A22.5'],
    ['fanuc-lathe/calculator', 'G1 X50. A45.', 'A45.', 'angle', 'A22.5'],
    ['fanuc-lathe/calculator', 'G1 X50. ,A45.', ',A45.', 'angle', ',A22.5'],
    ['mazak-t/', 'G1 X50. A45.', 'A45.', 'angle', 'A22.5'],
  ])('%s: %s, %s is a %s', (control, text, word, kind, written) => {
    const last = text.split('\n').at(-1)!;
    const at = last.lastIndexOf(word);
    // A number without an address (`CHF 2`) stands behind the word that names it.
    const from = /^\d/.test(word) ? last.lastIndexOf(written.replace(/[ =]?[\d.]+$/, ''), at) : at;
    const cycle = /^CYCL DEF (?!9|1)/.test(text) ? 'TOOL CALL 1 Z S3000 F400\n' : '';
    expect(replaced(control, cycle + text, word, RESULTS[kind])).toBe(last.slice(0, from) + written + last.slice(at + word.length));
    for (const other of Object.keys(RESULTS) as (keyof typeof RESULTS)[]) {
      if (other === kind) continue;
      expect([other, replaced(control, cycle + text, word, RESULTS[other])]).toEqual([other, word.startsWith('FZ') && other === 'feed' ? 'wrongMode' : 'otherKind']);
    }
    if (kind === 'length') expect(replaced(control, cycle + text, word, INCH)).toBe('otherUnits');
    // A number of the input line carries nothing: the user says what it is.
    expect(replaced(control, cycle + text, word, result('7.5'))).toMatch(/7\.5/);
  });

  it('is a depth with its sign, which the code data keeps below zero', () => {
    expect(replaced(KLARTEXT, DRILL, 'Q201=-20', result('-12.345', 'mm'))).toBe(DRILL.replace('-20', '-12.345'));
    expect(replaced(KLARTEXT, DRILL, 'Q201=-20', MM)).toBe('notExact');
    expect(replaced(KLARTEXT, DRILL, 'Q201=-20', DEG)).toBe('otherKind');
  });

  it('reads a feed per tooth with its unit, and takes none while the units of a feed are not clear', () => {
    expect(reads('sinumerik/', 'G95 FZ=0.1', 'FZ=0.1')).toEqual(['FZ=0.1 = 0.1 mm/tooth']);
    expect(reads('sinumerik/', 'G70 G95 FZ=0.1', 'FZ=0.1')).toEqual(['FZ=0.1: mmOrInch']);
  });

  it('holds at the cursor too', () => {
    expect(inserted(KLARTEXT, 'CYCL DEF 200 Q200=|', MM)).toBe('CYCL DEF 200 Q200=12.345');
    expect(inserted(KLARTEXT, 'CYCL DEF 200 Q200=2 Q211=|', SECONDS)).toBe('CYCL DEF 200 Q200=2 Q211=0.75');
    expect(inserted(KLARTEXT, 'CYCL DEF 200 Q200=2 Q211=|', MM)).toBe('otherKind');
    expect(inserted(KLARTEXT, 'CYCL DEF 9.0 DWELL TIME\nCYCL DEF 9.1 DWELL |', SECONDS)).toBe('CYCL DEF 9.1 DWELL 0.75');
    expect(inserted(KLARTEXT, 'CYCL DEF 9.0 DWELL TIME\nCYCL DEF 9.1 DWELL TIME |', MM)).toBe('otherKind');
    expect(inserted(KLARTEXT, 'CHF |', MM)).toBe('CHF 12.345');
    expect(inserted('sinumerik/', 'G1 X30 CHF=|', MM)).toBe('G1 X30 CHF=12.345');
    expect(inserted('sinumerik/', 'AROT RPL=|', DEG)).toBe('AROT RPL=22.5');
    expect(inserted('sinumerik/', 'AROT RPL=|', MM)).toBe('otherKind');
  });

  it('refuses a result where the word has no kind', () => {
    // A Q parameter that is set by itself, and one that is a choice, a factor or a number.
    expect(replaced(KLARTEXT, 'L X+5\nQ200=2', 'Q200=2', MM)).toBe('Q200=12.345');
    for (const [text, word] of [
      ['CYCL DEF 251 Q215=0 Q218=60', 'Q215=0'],
      ['CYCL DEF 251 Q218=60 Q370=1', 'Q370=1'],
      ['CYCL DEF 251 Q218=60 Q351=+1', 'Q351=+1'],
      ['CYCL DEF 203 Q200=2 Q213=3', 'Q213=3'],
    ]) {
      for (const value of [MM, DEG, SECONDS]) expect(replaced(KLARTEXT, text, word, value)).toBe('otherKind');
    }
    expect(replaced('fanuc-lathe/calculator', 'G65 P9010 A45.', 'A45.', DEG)).toBe('otherKind');
  });

  it('keeps the lengths of an inch program in inch', () => {
    expect(replaced('sinumerik/', 'G700\nG1 X1 CHF=0.1', 'CHF=0.1', INCH)).toBe('G1 X1 CHF=0.45');
    expect(replaced('sinumerik/', 'G70\nG1 X1 RP=0.1', 'RP=0.1', INCH)).toBe('G1 X1 RP=0.45');
    expect(replaced('sinumerik/', 'G70\nG1 X1 RP=0.1', 'RP=0.1', MM)).toBe('otherUnits');
    expect(replaced(KLARTEXT, 'BEGIN PGM A INCH\nCYCL DEF 200 Q200=.1 Q201=-1', 'Q200=.1', INCH)).toBe('CYCL DEF 200 Q200=.45 Q201=-1');
  });
});
