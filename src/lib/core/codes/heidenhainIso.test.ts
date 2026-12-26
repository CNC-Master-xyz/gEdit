// D7.4: what the hover and the inspector say about a Heidenhain DIN/ISO program, on the
// profile of `tests/fixtures/heidenhain-iso/reader-profile.json` and the dialect's code file.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import codesJson from '$lib/data/codes/heidenhain-iso.json';
import type { Profile } from '$lib/core/profiles/types';
import { contextAt, openDoc, read, writtenOf, type Doc } from '../../../../tests/unit/helpers/hoverDoc';
import { compileProfile } from '$lib/core/profiles/compile';
import { applyCycleForm, CYCLE_FORM_REFUSALS, CYCLE_FORM_WHOLE, cycleFormAt, cycleFormFor } from '$lib/core/templates';
import { templateFromSelection } from '$lib/core/templates/fromSelection';
import type { CycleFormEdit } from '$lib/core/templates/types';
import { completionItems } from './completionItems';
import { inspectBlock, type BlockInspection } from './inspect';
import { loadCodeDb } from './load';

const { profile } = JSON.parse(
  readFileSync(fileURLToPath(new URL('../../../../tests/fixtures/heidenhain-iso/reader-profile.json', import.meta.url)), 'utf8'),
) as { profile: Profile };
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
