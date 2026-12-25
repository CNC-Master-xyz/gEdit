// A feed stored on the machine (Okuma machining centre: `F1` to `F9` without a decimal point,
// `addresses.storedFeedMax`; OSP-P200M programming manual, page 37) is no feed value: the
// inspector and the hover say so, and no edit writes a one-digit feed without a point.

import { describe, expect, it } from 'vitest';
import { hasKey, t } from '$lib/i18n';
import { escapeMarkdown, hoverAt } from './hoverText';
import { checkEdit, inspectBlock, type InspectInput, type InspectView, type InspectedWord } from '$lib/core/codes/inspect';
import { ModalIndex } from '$lib/core/nc/modal';
import { rewriteWord, type RewriteHow } from '$lib/core/nc/rewriteWord';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { ModalState } from '$lib/core/nc/types';
import { applyCycleForm, cycleFormAt } from '$lib/core/templates/cycleForm';
import { preset, viewOf } from '../../../../tests/unit/helpers/inspectView';

const MILL = 'okuma-osp-mill';

/** The inspector's view, the cursor's line and the state after it, from the real modal index. */
function at(view: InspectView, lines: string[], line: number): { input: InspectInput; after: ModalState | null } {
  const index = new ModalIndex(view.cp, view.db);
  index.reset(lines.length, (n) => lines[n - 1] ?? '');
  while (!index.buildSome(1_000)) {
    // until the whole text is read
  }
  return { input: { line, lineCount: lines.length, getLine: (n) => lines[n - 1] ?? '' }, after: index.stateAfter(line) };
}

function word(view: InspectView, block: string, written: string): InspectedWord {
  const { input, after } = at(view, ['G15 H1', block], 2);
  const found = inspectBlock(input, view, null, after).words.find((w) => w.written === written);
  if (!found) throw new Error(`no row ${written}`);
  return found;
}

/** The new word of `block` for `typed`, by the inspector's way of writing it. */
function typed(view: InspectView, block: string, written: string, value: string): string {
  const row = word(view, block, written);
  if (!row.how) throw new Error(`${written} is not editable`);
  const result = rewriteWord(block, row.token, value, row.how);
  return result.ok ? result.line : `refused: ${result.reason.key}`;
}

describe('a one-digit feed without a point on the Okuma machining centre', () => {
  const view = viewOf(MILL, { params: { numberInput: preset(MILL, 'okuma-1mm') } });

  it('has no value and no unit in the inspector, and says what it is', () => {
    for (const [written, block] of [
      ['F5', 'G1 X10 F5'],
      ['F05', 'G1 X10 F05'],
      ['F9', 'G95 G1 X10 F9'],
    ]) {
      const row = word(view, block, written);
      expect(row.value, written).toMatchObject({ cls: null, effective: null, unit: null, readings: [] });
      expect(row.notes.map((n) => n.key)).toEqual(['inspector.note.storedFeed']);
      expect(row.edit).toEqual({ ok: false, reason: { key: 'inspector.why.storedFeed' } });
      expect(checkEdit(row)).toEqual(row.edit);
      for (const msg of [...row.notes, ...(row.edit.ok ? [] : [row.edit.reason])]) expect(hasKey(msg.key), msg.key).toBe(true);
    }
  });

  it('leaves every other feed a feed: two digits, a point, a dwell time', () => {
    expect(word(view, 'G1 X10 F10', 'F10').value).toMatchObject({ cls: 'feedPerMin', effective: '10', unit: 'mm/min' });
    expect(word(view, 'G1 X10 F5.', 'F5.').value).toMatchObject({ cls: 'feedPerMin', effective: '5', unit: 'mm/min' });
    expect(word(view, 'G4 F5', 'F5').value).toMatchObject({ cls: 'dwell', unit: 's' });
  });

  it('says it in the hover, without a unit', () => {
    const line = 'G1 X10 F5';
    const { input, after } = at(view, ['G15 H1', line], 2);
    const markdown = hoverAt(line, line.indexOf('F5'), view.cp, view.db, t, undefined, {
      context: { before: null, after, profile: view.profile, machine: view.machine, blockLines: { first: 2, last: 2, line: 2, lineCount: 2, getLine: input.getLine } },
    })?.markdown;
    expect(markdown).toContain(escapeMarkdown(t('assistant.context.storedFeed')));
    expect(markdown).not.toContain('mm/min');
  });

  it('is never written by an edit of a feed: the inspector adds a point', () => {
    expect(typed(view, 'G1 X10 F500', 'F500', '5')).toBe('G1 X10 F5.');
    expect(typed(view, 'G1 X10 F500', 'F500', '10')).toBe('G1 X10 F10');
    expect(typed(view, 'G1 X10 F500', 'F500', '2.5')).toBe('G1 X10 F2.5');
    // "The point decides", on an inch machine: without a point a feed counts tenths of an inch
    // a minute, so 0.5 would be written `F5` and 5. would be ten times the typed value.
    const inch = viewOf(MILL, { params: { numberInput: preset(MILL, 'okuma-real'), units: 'inch' } });
    expect(typed(inch, 'G20 G1 X1. F120', 'F120', '0.5')).toBe('G20 G1 X1. F0.5');
    expect(typed(inch, 'G20 G1 X1. F120', 'F120', '1.5')).toBe('G20 G1 X1. F15');
    // Every number scaled, point or not: the point changes nothing but the meaning of one digit.
    const um = viewOf(MILL, { params: { numberInput: preset(MILL, 'okuma-1um') } });
    expect(typed(um, 'G1 X10 F8000', 'F8000', '0.5')).toBe('G1 X10 F5.');
  });

  it('is never written by the cycle form either', () => {
    const lines = ['G15 H1', 'G56 H1 Z50', 'G81 X1 Y1 Z-5 R3 F500', 'G80'];
    const { input, after } = at(view, lines, 3);
    const form = cycleFormAt(input, view, after);
    if (!form?.ok) throw new Error('no form');
    expect(applyCycleForm(form.form, { F: '5' }, input, view, after)).toMatchObject({ ok: true, lines: ['G81 X1 Y1 Z-5 R3 F5.'] });
    // A feed the block does not have yet.
    const bare = ['G15 H1', 'G56 H1 Z50', 'G81 X1 Y1 Z-5 R3', 'G80'];
    const next = at(view, bare, 3);
    const empty = cycleFormAt(next.input, view, next.after);
    if (!empty?.ok) throw new Error('no form');
    expect(applyCycleForm(empty.form, { F: '5' }, next.input, view, next.after)).toMatchObject({ ok: true, lines: ['G81 X1 Y1 Z-5 R3 F5.'] });
  });

  it('is read as a feed on the dialects without stored feeds', () => {
    const fanuc = viewOf('fanuc-gcode', { params: { numberInput: preset('fanuc-gcode', 'calculator') } });
    const { input, after } = at(fanuc, ['G21', 'G1 X10. F5'], 2);
    const row = inspectBlock(input, fanuc, null, after).words.find((w) => w.written === 'F5')!;
    expect(row.value).toMatchObject({ cls: 'feedPerMin', effective: '5' });
    expect(row.edit).toEqual({ ok: true });
    const how = row.how as RewriteHow;
    const line = 'G1 X10. F500';
    const token = tokenizeLine(line, fanuc.cp).tokens.find((tk) => tk.text === 'F500')!;
    expect(rewriteWord(line, token, '5', how)).toMatchObject({ ok: true, line: 'G1 X10. F5' });
  });
});
