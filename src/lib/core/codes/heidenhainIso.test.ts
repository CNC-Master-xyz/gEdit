// D7.4: what the hover and the inspector say about a Heidenhain DIN/ISO program, on the
// built-in profile and code file of the dialect.

import { describe, expect, it } from 'vitest';
import codesJson from '$lib/data/codes/heidenhain-iso.json';
import profileJson from '$lib/data/profiles/heidenhain-iso.json';
import type { Profile } from '$lib/core/profiles/types';
import { contextAt, openDoc, read, writtenOf, type Doc } from '../../../../tests/unit/helpers/hoverDoc';
import { compileProfile } from '$lib/core/profiles/compile';
import { applyCycleForm, CYCLE_FORM_REFUSALS, CYCLE_FORM_WHOLE, cycleFormAt, cycleFormFor } from '$lib/core/templates';
import { templateFromSelection } from '$lib/core/templates/fromSelection';
import type { CycleFormEdit } from '$lib/core/templates/types';
import { completionItems } from './completionItems';
import { inspectBlock, type BlockInspection } from './inspect';
import { loadCodeDb } from './load';

const profile = profileJson as unknown as Profile;
const db = loadCodeDb(codesJson);
const readPositions: Profile = { ...profile, syntax: { ...profile.syntax, positionsUnread: undefined } };

const open = (lines: string[], by: Profile = profile): Doc => openDoc(by, lines.join('\n'), { db });

function inspect(doc: Doc, line: number): BlockInspection {
  const { before, after } = contextAt(doc, line);
  const input = { line, lineCount: doc.lines.length, getLine: (n: number) => doc.lines[n - 1] ?? '' };
  return inspectBlock(input, { profile: doc.profile, cp: doc.cp, db, machine: doc.machine }, before, after);
}

describe('Heidenhain DIN/ISO: no view says where an axis word goes', () => {
  it('two distance modes in one block (`G90` and `G91` act on the words behind them)', () => {
    const lines = ['%P G71 *', 'N10 G01 G90 X+45 G91 Y-8 F500 *'];
    const doc = open(lines);
    for (const word of ['X+45', 'Y-8']) {
      // The text of the address is there, and no line on what the word is here.
      expect(read(doc, 2, word)).toMatch(/^\*\*[XY]\*\* — /);
      expect(read(doc, 2, word)).not.toMatch(/^[XY] — /m);
    }
    expect(inspect(doc, 2).words.find((w) => w.token.text === 'X+45')?.notes).toEqual([]);
    // Without the switch the X of the example is called incremental, which it is not.
    const other = open(lines, readPositions);
    expect(read(other, 2, 'X+45')).toMatch(/^X — target, incremental \(G91\)$/m);
    expect(inspect(other, 2).words.find((w) => w.token.text === 'X+45')?.notes).toContainEqual({ key: 'inspector.note.incremental' });
  });

  it('keeps an increment that is written on the word itself', () => {
    const doc = open(['%P G71 *', 'N10 G01 IX+10 Y+5 *']);
    expect(inspect(doc, 2).words.find((w) => w.token.text === 'IX+10')?.notes).toContainEqual({ key: 'inspector.note.incremental' });
    expect(inspect(doc, 2).words.find((w) => w.token.text === 'Y+5')?.notes).toEqual([]);
  });

  it('a rotation, a mirror and a scale that a value ended', () => {
    for (const [on, off] of [
      ['G73 G90 H+20', 'G73 G90 H+0'],
      ['G28 X', 'G28'],
      ['G72 F0,5', 'G72 F1'],
    ]) {
      const lines = ['%P G71 *', `N10 ${on} *`, `N20 ${off} *`, 'N30 G01 X+10 F500 *'];
      const doc = open(lines);
      expect(read(doc, 4, 'X+10'), on).not.toMatch(/G73|G28|G72/);
      expect(inspect(doc, 4).state.map((row) => row.key), on).not.toContain('frame');
      expect(inspect(open(lines, readPositions), 4).state.map((row) => row.key), on).toContain('frame');
    }
  });

  it('still says what a parameter of the block\'s own code is, the feed and the spindle', () => {
    const doc = open(['%P G71 *', 'N10 T4 G17 S6200 *', 'N20 G01 G91 X+10 F500 M3 *']);
    expect(read(doc, 3, 'F500')).toMatch(/^F — feed per minute \(M137/m);
    expect(inspect(doc, 3).state.map((row) => row.key)).toEqual(expect.arrayContaining(['motion', 'distance', 'plane', 'tool', 'speed', 'feed']));
  });
});

describe('Heidenhain DIN/ISO: what the hover says of a word', () => {
  const on = (block: string, at: string, before: string[] = []): string => read(open(['%P G71 *', ...before, block]), before.length + 2, at);

  it('counts the centre I, J, K from the last position under G91', () => {
    // 426 120; 530a 236; 640 160.
    for (const [word, block] of [['I+10', 'N20 I+10 J+0 *'], ['J+0', 'N20 I+10 J+0 *'], ['K+5', 'N20 K+5 *']]) {
      expect(on(block, word, ['N10 G91 *'])).toMatch(/Under G90 it is a point of the program, under G91 it is measured from the last programmed position/);
    }
    expect(on('N20 G02 X+1 Y+1 *', 'G02')).toContain('under G91 it is measured from the last programmed position');
  });

  it('gives the parts of a text function and of system data their own meaning', () => {
    // 640 295, 309-318. `ID210` is no D210 and `SRC_QS10` no spindle speed.
    const text = 'N20 Q50 = INSTR( SRC_QS10 SEA_QS13 BEG2 ) *';
    for (const [word, block, says] of [
      ['SRC_QS10', text, 'SRC_ — Text to work on'],
      ['SEA_QS13', text, 'SEA_ — Text to look for'],
      ['BEG2', text, 'BEG — Place in the text'],
      ['DAT', 'N20 QS1 = TOCHAR( DAT+Q50 DECIMALS4 ) *', 'DAT — Number to turn into text'],
      ['ID210', 'N20 D18 Q25 ID210 NR4 IDX3 *', 'ID — Group of system data'],
      ['IDX3', 'N20 D18 Q25 ID210 NR4 IDX3 *', 'IDX — Index'],
      ['F-TIME5', 'N20 FUNCTION FEED DWELL D-TIME0.5 F-TIME5 *', 'F-TIME — Cutting time between two pauses'],
      ['D-TIME', 'N20 FUNCTION FEED DWELL D-TIME0.5 F-TIME5 *', 'D-TIME — Pause between two cuts'],
      ['SQ20', 'N20 Q1 = SQ10+SQ20 *', 'SQ — Square'],
      ['IX+5', 'N20 FL IX+5 *', 'IX — X axis, incremental'],
    ]) {
      expect(on(block, word).split('\n')[0].replaceAll('*', ''), word).toBe(says);
    }
    expect(on('N20 T4 G17 SQ5 *', 'SQ5')).toMatch(/^\*\*S\*\* — Spindle speed/);
  });

  it('knows the words behind FUNCTION, whole (5d-33)', () => {
    // 892909-18 p. 353-354, 366-372, 422.
    for (const [word, block, says] of [
      ['INC', 'N20 FUNCTION COUNT INC *', 'Part counter'],
      ['TARGET', 'N20 FUNCTION COUNT TARGET10 *', 'Part counter'],
      ['REPEAT', 'N20 FUNCTION COUNT REPEAT LBL 11 *', 'Part counter'],
      ['RESET', 'N20 FUNCTION S-PULSE RESET *', 'Pulsing spindle speed'],
      ['RESET', 'N20 FUNCTION FEED DWELL RESET *', 'Repeated dwell while cutting'],
      ['ANGLE', 'N20 FUNCTION LIFTOFF ANGLE TCS SPB+20 *', 'Lift off at a stop, with a direction'],
      // Its entry is still to be confirmed (`verify`), so the hover names the words and no meaning.
      ['CONTOUR', 'N20 FUNCTION PROG PATH IS CONTOUR *', '**FUNCTION PROG PATH IS CONTOUR**'],
    ]) {
      expect(on(block, word), block).toContain(says);
    }
  });

  it('calls D a distance in a free contour and a diameter of the stock, not a Q parameter function (5d-33)', () => {
    // 892909-18 p. 184: `N20 FLT AN-70 PDX+50 PDY+53 D10*`.
    for (const d of ['D5', 'D10']) {
      for (const block of [`N20 FLT AN-70 PDX+50 PDY+53 ${d} *`, `N20 FC DR- R10 PDX+50 PDY+53 ${d} *`]) {
        const text = on(block, d);
        expect(text, block).toContain('Distance of the reference point');
        expect(text, block).not.toMatch(/root|jump/i);
      }
    }
    expect(on('N20 BLK FORM CYLINDER Z D50 L50 *', 'D50')).toContain('Diameter of the stock');
    expect(on('N20 D05 Q1 P01 +4 *', 'D05')).toMatch(/root/i);
  });

  it('calls no axis word a target that is none', () => {
    // 426 244 (G28), 160 (M94), 184 and following (G74 to G76), 233 (G60).
    for (const [word, block] of [['X', 'N20 G28 X *'], ['C', 'N20 M94 C *'], ['A', 'N20 M138 A C *']]) {
      expect(on(block, word)).not.toMatch(/target/i);
      expect(on(block, word)).toContain('Without a value it only names the axis');
    }
    expect(on('N20 G74 P01 2 P02 -20 P03 5 P04 80 P05 X+80 P06 Y+12 P07 200 *', 'X+80')).toContain('a value for G74, not a position');
    expect(on('N20 G60 P01 AREA.I P02 X+0 P03 Y+0 *', 'X+0')).toContain('a value for G60, not a position');
  });

  it('names the words of G60 by their order, because the manuals number them in two ways', () => {
    // 426 233; 530a 445-446.
    const g60 = on('N20 G60 P01 AREA.I P02 X+0 *', 'G60');
    expect(g60).toContain('go by the order and not by the number');
    expect(writtenOf(g60)).toEqual({ P01: 'AREA.I' });
  });

  it('names the value of an older cycle on the word itself', () => {
    const drill = 'N20 G83 P01 2 P02 -20 P03 5 P04 0 P05 120 *';
    expect(on(drill, 'P01')).toMatch(/Clearance height above the surface/);
    expect(on(drill, 'P05')).toMatch(/Plunging feed/);
  });

  it('puts the feed of `G79:G01` back behind its block', () => {
    // 530a 304: the feed counts for the move to the point only.
    const doc = open(['%P G71 *', 'N10 G01 X+1 F100 *', 'N20 G79:G01 X+3 F500 *', 'N30 M5 *']);
    const feed = (line: number): string => JSON.stringify(inspect(doc, line).state.find((row) => row.key === 'feed'));
    expect(feed(3)).toContain('F500');
    expect(feed(4)).toContain('F100');
  });
});

/**
 * A cycle definition as the manuals print it, and as a file may hold it
 * (docs/planning/syntax/syntax-heidenhain-iso.md section 5.2): in one block (TNC 426, p. 164-166),
 * one parameter per line without a mark (iTNC 530 cycles, p. 302 and following), and the same
 * lines joined by `~`, as Klartext files are.
 */
const FORMS: [string, string[]][] = [
  ['one block', ['N20 G200 Q200=2 Q201=-20 Q206=120 *']],
  ['one block with the name of the cycle', ['N20 G200 DRILLING Q200=2 Q201=-20 Q206=120 *']],
  ['one packed block', ['N20G200Q200=2Q201=-20Q206=120*']],
  ['lines', ['N20 G200 DRILLING', 'Q200=2 ;CLEARANCE', 'Q201=-20 ;DEPTH', 'Q206=120 ;FEED']],
  ['lines up to the `*`', ['N20 G200 DRILLING', 'Q200=2', 'Q201=-20', 'Q206=120 *']],
  ['lines joined by `~`', ['N20 G200 DRILLING ~', '    Q200=2 ;CLEARANCE ~', '    Q201=-20 ;DEPTH ~', '    Q206=120 ;FEED']],
  ['lines joined by `~` up to the `*`', ['N20 G200 DRILLING ~', 'Q200=2 ~', 'Q201=-20 ~', 'Q206=120 *']],
];

describe.each(FORMS)('Heidenhain DIN/ISO: a cycle definition in %s', (_name, block) => {
  const lines = ['%P G71 *', 'N10 T4 G17 S3000 M3 *', ...block, 'N30 X+10 M99 *', 'N99999999 %P G71 *'];
  const doc = open(lines);
  const last = 2 + block.length;

  it('shows every parameter with its value, on each line of the block', () => {
    expect(writtenOf(read(doc, 3, 'G200'))).toMatchObject({ Q200: '2', Q201: '-20', Q206: '120', Q202: null });
    for (let line = 3; line <= last; line++) {
      expect(inspect(doc, line)).toMatchObject({ firstLine: 3, lastLine: last });
    }
    expect(inspect(doc, last + 1)).toMatchObject({ firstLine: last + 1, lastLine: last + 1 });
  });

  const form = (values: Record<string, string>): CycleFormEdit => {
    const input = { line: last, lineCount: lines.length, getLine: (n: number) => lines[n - 1] ?? '' };
    const view = { profile: doc.profile, cp: doc.cp, db, machine: doc.machine };
    const { after } = contextAt(doc, last);
    const found = cycleFormAt(input, view, after);
    if (found?.ok !== true) throw new Error('no form');
    return applyCycleForm(found.form, { ...found.form.values, ...values }, input, view, after);
  };

  it('Edit Cycle changes a value where it stands', () => {
    const changed = block.map((line) => line.replace('Q206=120', 'Q206=90'));
    expect(form({ Q206: '90' })).toEqual({ ok: true, first: 3, last, lines: changed });
  });

  it('Edit Cycle adds no parameter and takes out no line', () => {
    const refused = { key: 'cycleForm.refused.definitionForm' };
    expect(form({ Q211: '0.5' })).toEqual({ ok: false, errors: { Q211: refused } });
  });
});

describe('Heidenhain DIN/ISO: what gEdit writes of a cycle', () => {
  it('reads an operator in the middle of a formula, and the end of the block behind a number', () => {
    const doc = open(['%P G71 *', 'N10 Q5=2 * 3 *', 'N20 Q6=2 *']);
    expect(inspect(doc, 2).words.map((w) => w.token.text)).not.toContain('Q5=2');
    expect(inspect(doc, 3).words.map((w) => w.token.text)).toContain('Q6=2');
  });

  it('a template from a selection offers the value in front of the end of the block', () => {
    const draft = templateFromSelection(['N20 G200 Q200=2 Q201=-20 *'], compileProfile(profile), db);
    expect(draft.candidates.map((c) => `${c.address}=${c.written}`)).toEqual(['Q200=2', 'Q201=-20']);
  });

  it('Edit Cycle does not take out the line of a parameter that may be left out', () => {
    const lines = ['%P G71 *', 'N10 G200 DRILLING', 'Q200=2', 'Q211=0,5', 'N20 G79 *'];
    const doc = open(lines);
    const view = { profile: doc.profile, cp: doc.cp, db, machine: doc.machine };
    const input = { line: 2, lineCount: lines.length, getLine: (n: number) => lines[n - 1] ?? '' };
    const found = cycleFormAt(input, view, null);
    if (found?.ok !== true) throw new Error('no form');
    expect(applyCycleForm(found.form, { ...found.form.values, Q211: '' }, input, view, null)).toEqual({
      ok: false,
      errors: { Q211: CYCLE_FORM_REFUSALS.definitionForm },
    });
  });

  it('Edit Cycle leaves the name in a cycle block as written', () => {
    // 530a 333, 336: the control writes the name of the cycle behind its number, also with a point.
    for (const [block, key, was, now] of [
      ['N10 G200 GEW.-S500 Q200=2 Q201=-20 *', 'Q201', 'Q201=-20', 'Q201=-15'],
      ['N10 G200 S500 T5 Q200=2 Q201=-20 *', 'Q201', 'Q201=-20', 'Q201=-15'],
      ['N10 G56 P01 +2 P02 -20 P03 5 P04 80 P05 +0 P06 500 *', 'P02', 'P02 -20', 'P02 -15'],
    ]) {
      const doc = open(['%P G71 *', block, 'N20 G79 *']);
      const view = { profile: doc.profile, cp: doc.cp, db, machine: doc.machine };
      const input = { line: 2, lineCount: 3, getLine: (n: number) => doc.lines[n - 1] ?? '' };
      const found = cycleFormAt(input, view, contextAt(doc, 2).after);
      if (found?.ok !== true) throw new Error(`no form: ${block}`);
      const result = applyCycleForm(found.form, { ...found.form.values, [key]: '-15' }, input, view, contextAt(doc, 2).after);
      expect(result).toEqual({ ok: true, first: 2, last: 2, lines: [block.replace(was, now)] });
    }
    // The name of a file cannot be written by the form: whatever is typed is refused.
    const block = 'N10 G39 P01 TNC:\\S500\\T5.H *';
    const doc = open(['%P G71 *', block]);
    const view = { profile: doc.profile, cp: doc.cp, db, machine: doc.machine };
    const input = { line: 2, lineCount: 2, getLine: (n: number) => doc.lines[n - 1] ?? '' };
    const found = cycleFormAt(input, view, contextAt(doc, 2).after);
    if (found?.ok !== true) throw new Error('no form');
    expect(applyCycleForm(found.form, found.form.values, input, view, contextAt(doc, 2).after)).toMatchObject({ ok: true, lines: [block] });
    for (const typed of ['OTHER.H', '5']) expect(applyCycleForm(found.form, { P01: typed }, input, view, contextAt(doc, 2).after).ok, typed).toBe(false);
  });

  it('Edit Cycle writes no new cycle', () => {
    const doc = open(['%P G71 *', 'N10 G90 *']);
    const view = { profile: doc.profile, cp: doc.cp, db, machine: doc.machine };
    const entry = db.codes.find((e) => e.code === 'G200')!;
    const input = { line: 2, lineCount: 2, getLine: (n: number) => doc.lines[n - 1] ?? '' };
    const values = Object.fromEntries((entry.params ?? []).map((p) => [p.address, '1']));
    expect(applyCycleForm(cycleFormFor(entry, view), values, input, view, null)).toEqual({
      ok: false,
      errors: { [CYCLE_FORM_WHOLE]: CYCLE_FORM_REFUSALS.definitionForm },
    });
  });

  it('completion writes the code of a Q cycle alone, and a blank behind `P01`', () => {
    const cp = compileProfile(profile);
    const insert = (code: string): string | undefined =>
      completionItems([db.codes.find((e) => e.code === code)!], { profile: cp })[0].insertText;
    expect(insert('G200')).toBe('G200');
    expect(insert('G84')).toBe('G84 P01 ${1} P02 ${2} P03 ${3} P04 ${4}');
  });
});
