// The feed of a Heidenhain inch program (`addresses.feedInchStep`, 5b-14): `F100` is 10 inch/min, in
// Klartext and in DIN/ISO (TNC 640 Klartext 892903-18, p. 122; DIN/ISO 892909-18, p. 124; TNC 426/430
// 340 135-17, p. 468). FU and FZ are in inches (892903-18, p. 96). Every reader of the unit is here or in
// the tests of the calculator; the motion colours read no feed.

import { describe, expect, it } from 'vitest';
import { hasKey, t } from '$lib/i18n';
import { inspectBlock, type InspectInput, type InspectView, type InspectedWord } from '$lib/core/codes/inspect';
import { ModalIndex } from '$lib/core/nc/modal';
import { rewriteWord } from '$lib/core/nc/rewriteWord';
import type { ModalState } from '$lib/core/nc/types';
import { viewOf } from '../../../../tests/unit/helpers/inspectView';
import { escapeMarkdown, hoverAt } from './hoverText';

const KLARTEXT = viewOf('heidenhain-klartext');
const ISO = viewOf('heidenhain-iso');

/** The last line of `text` with the state after it, from the real modal index. */
function at(view: InspectView, text: string): { input: InspectInput; after: ModalState | null; line: string } {
  const lines = text.split('\n');
  const index = new ModalIndex(view.cp, view.db);
  index.reset(lines.length, (n) => lines[n - 1] ?? '');
  while (!index.buildSome(1_000)) {
    // until the whole text is read
  }
  return { input: { line: lines.length, lineCount: lines.length, getLine: (n) => lines[n - 1] ?? '' }, after: index.stateAfter(lines.length), line: lines[lines.length - 1] };
}

function word(view: InspectView, text: string, written: string): InspectedWord {
  const { input, after } = at(view, text);
  const found = inspectBlock(input, view, null, after).words.find((w) => w.written === written);
  if (!found) throw new Error(`no row ${written}`);
  return found;
}

const inch = (line: string): string => `BEGIN PGM A INCH\nTOOL CALL 1 Z S3000 F400\n${line}`;
const iso = (line: string, units = 'G70'): string => `%A ${units} *\nN10 G90 *\n${line}`;

const value = (view: InspectView, text: string, written: string) => {
  const { cls, effective, unit } = word(view, text, written).value!;
  return [cls, effective, unit];
};

/** The new line for `typed`, by the inspector's way of writing it. */
function typed(view: InspectView, text: string, written: string, number: string): string {
  const row = word(view, text, written);
  if (!row.how) throw new Error(`${written} is not editable`);
  const result = rewriteWord(at(view, text).line, row.token, number, row.how);
  return result.ok ? result.line : `refused: ${result.reason.key}`;
}

describe('the feed of a Heidenhain inch program', () => {
  it('is shown in inch per minute by the inspector, and the row says what one step is', () => {
    expect(value(KLARTEXT, inch('L X+1 F100'), 'F100')).toEqual(['feedPerMin', '10', 'inch/min']);
    expect(value(KLARTEXT, 'BEGIN PGM A INCH\nTOOL CALL 1 Z S3000 F400', 'F400')).toEqual(['feedPerMin', '40', 'inch/min']);
    expect(value(ISO, iso('N20 G01 X+1 F100 *'), 'F100')).toEqual(['feedPerMin', '10', 'inch/min']);
    const scaled = word(KLARTEXT, inch('L X+1 F100'), 'F100').notes.find((n) => n.key === 'inspector.note.scaled');
    expect(scaled?.params).toMatchObject({ step: '0.1', unit: 'inch/min' });
  });

  it('is as written in a mm program, and FU and FZ are in every program', () => {
    expect(value(KLARTEXT, inch('L X+1 F100').replace('INCH', 'MM'), 'F100')).toEqual(['feedPerMin', '100', 'mm/min']);
    expect(value(ISO, iso('N20 G01 X+1 F100 *', 'G71'), 'F100')).toEqual(['feedPerMin', '100', 'mm/min']);
    expect(value(KLARTEXT, inch('L X+1 FU0.01'), 'FU0.01')).toEqual(['feedPerRev', '0.01', 'inch/rev']);
    expect(value(KLARTEXT, inch('L X+1 FZ0.002'), 'FZ0.002')).toEqual(['feedPerTooth', '0.002', 'inch/tooth']);
  });

  it('is written back in tenths by an edit in the inspector', () => {
    expect(typed(KLARTEXT, inch('L X+1 F100'), 'F100', '12')).toBe('L X+1 F120');
    expect(typed(KLARTEXT, inch('L X+1 F100'), 'F100', '12.25')).toBe('L X+1 F122.5');
    expect(typed(ISO, iso('N20 G01 X+1 F100 *'), 'F100', '0.5')).toBe('N20 G01 X+1 F5 *');
    expect(typed(KLARTEXT, inch('L X+1 F100').replace('INCH', 'MM'), 'F100', '12')).toBe('L X+1 F12');
  });

  it('has no value for rotary axes alone (degrees per minute) and behind an M function nobody describes', () => {
    for (const line of ['L A+90 F100', 'L IC+90 F100', 'L X+1 M103 F100']) {
      expect(value(KLARTEXT, inch(line), 'F100'), line).toEqual([null, null, null]);
      expect(typed(KLARTEXT, inch(line), 'F100', '30'), line).toBe(line.replace('F100', 'F30'));
    }
    expect(value(KLARTEXT, inch('L X+1 A+90 F100'), 'F100')).toEqual(['feedPerMin', '10', 'inch/min']);
    expect(value(KLARTEXT, inch('L X+1 M3 F100'), 'F100')).toEqual(['feedPerMin', '10', 'inch/min']);
  });

  it('is said by the hover, in an inch program only', () => {
    const hover = (text: string): string => {
      const { input, after, line } = at(KLARTEXT, text);
      const blockLines = { first: input.line, last: input.line, line: input.line, lineCount: input.lineCount, getLine: input.getLine };
      const context = { before: null, after, profile: KLARTEXT.profile, machine: KLARTEXT.machine, blockLines };
      return hoverAt(line, line.indexOf('F100'), KLARTEXT.cp, KLARTEXT.db, t, undefined, { context })?.markdown ?? '';
    };
    const said = escapeMarkdown(t('assistant.context.value.feedInch', { word: 'F100', value: '10', unit: 'inch/min', step: '0.1' }));
    expect(hasKey('assistant.context.value.feedInch')).toBe(true);
    expect(hover(inch('L X+1 F100'))).toContain(said);
    expect(hover(inch('L X+1 F100').replace('INCH', 'MM'))).not.toContain('10 ');
    expect(hover(inch('L A+90 F100'))).not.toContain(said);
  });
});

describe('the cycle form', () => {
  it('has no feed word to read in tenths: the feeds of these cycles are parameters of their own', () => {
    for (const { db } of [KLARTEXT, ISO]) {
      const cycles = db.codes.filter((entry) => entry.sets?.cycle !== undefined);
      expect(cycles.length).toBeGreaterThan(10);
      expect(cycles.flatMap((entry) => (entry.params ?? []).filter((param) => param.address === 'F'))).toEqual([]);
    }
  });
});
