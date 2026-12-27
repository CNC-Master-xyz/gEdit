// D7.4: the names of files, tables, paths, cycles and PLC operands a Heidenhain DIN/ISO block writes
// without quotes, against every text command. Packed words are read letter by letter, so `S500T5.TAB`
// holds an `S500` and a `T5` for a reader that does not know it is a name: Insert Spaces tore such
// names apart, Convert Case changed them and Compare called `T1.TAB` and `T01.TAB` equal. The forms
// and their pages are in `tests/fixtures/heidenhain-iso/name-forms.json`; the Rust tests put the same
// forms through Scale Spindle Speeds, Check Program and the Tool List.

import { describe, expect, it } from 'vitest';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { resolveCodeDbs } from '$lib/core/codes/resolve';
import { compareDefaults, normalizeLines } from '$lib/core/compare';
import { noMachine } from '$lib/core/machines/effective';
import { decideTyping } from '$lib/core/nc/autoSpace';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import { keepsCase } from '$lib/core/nc/typing';
import { hasUnreadText } from '$lib/core/nc/unreadText';
import { compileProfile } from '$lib/core/profiles/compile';
import type { Profile } from '$lib/core/profiles/types';
import FORMS from '../../../../tests/fixtures/heidenhain-iso/name-forms.json';
import { blockSkipAdd } from './blockSkip';
import { convertCase } from './convertCase';
import { insertSpaces } from './insertSpaces';
import { removeComments } from './removeComments';
import { renumber } from './renumber';
import type { TransformDef } from './types';

const profileOf = (id: string): Profile => BUILTIN_PROFILE_JSON.find((raw) => (raw as Profile).id === id) as Profile;
const cp = compileProfile(profileOf('heidenhain-iso'));
const codes = resolveCodeDbs(BUILTIN_CODE_DB_JSON)['heidenhain-iso'];

interface Form {
  form: string;
  page?: string;
  block: string;
  name?: string;
  /** The name is kept as text, and the block is listed as well (see the file). */
  listed?: boolean;
}
const forms = FORMS.forms as Form[];
const known = forms.filter((form): form is Form & { name: string } => form.name !== undefined && form.listed !== true);
const unknown = forms.filter((form) => form.name === undefined);
const listed = forms.filter((form): form is Form & { name: string } => form.listed === true);

const program = (line: string): string[] => ['%PLATE G71 *', line, 'N30G01X+5F100 *', 'N99999999 %PLATE G71 *'];

/** A command on a program with `line` in it, with the options its form starts with. */
function run(def: TransformDef, line: string, over: Record<string, unknown> = {}) {
  const options = Object.fromEntries((def.options?.(cp) ?? []).map((field) => [field.id, (field as { default?: unknown }).default]));
  return def.run(program(line), { cp, codes, options: { ...options, ...over }, firstLine: 1, machine: noMachine(cp.profile) } as never);
}

describe('Heidenhain DIN/ISO names without quotes', () => {
  it.each(known)('$form ($block): the name is one piece of text', ({ block, name }) => {
    for (const line of [`N20 ${block} *`, `/N20 ${block} *`, `N20 ${block}`]) {
      const kept = tokenizeLine(line, cp).tokens.filter((token) => ['text', 'string', 'programMarker'].includes(token.kind));
      expect(kept.map((token) => token.text), line).toContain(name);
      expect(hasUnreadText(tokenizeLine(line, cp).tokens, cp), line).toBe(false);
    }
  });

  it.each(known)('Insert Spaces leaves the name of $form ($block)', ({ block, name }) => {
    const result = run(insertSpaces, `N20 ${block} *`);
    expect(result.lines[1]).toContain(name);
    expect(result.lines[1].replaceAll(' ', '')).toBe(`N20${block}*`.replaceAll(' ', ''));
    expect(result.lines[2]).toBe('N30 G01 X+5 F100 *');
    expect(result.skipped).toEqual([]);
  });

  it.each(unknown)('Insert Spaces leaves the block of $form ($block) and lists it', ({ block }) => {
    const result = run(insertSpaces, `N20 ${block} *`);
    expect(result.lines).toEqual(['%PLATE G71 *', `N20 ${block} *`, 'N30 G01 X+5 F100 *', 'N99999999 %PLATE G71 *']);
    expect(result.skipped).toEqual([{ line: 2, message: expect.stringContaining('gEdit does not read every word'), severity: 'warning' }]);
  });

  it.each(known)('Convert Case leaves the name of $form ($block)', ({ block, name }) => {
    expect(run(convertCase, `N20 ${block} *`, { case: 'lower' }).lines[1]).toContain(name);
    const lower = name.toLowerCase();
    expect(run(convertCase, `n20 ${block.toLowerCase()} *`, { case: 'upper' }).lines[1]).toContain(lower);
  });

  it.each(unknown)('Convert Case leaves the block of $form ($block) and lists it', ({ block }) => {
    const result = run(convertCase, `N20 ${block} *`, { case: 'lower' });
    expect(result.lines[1]).toBe(`N20 ${block} *`);
    expect(result.skipped.filter((entry) => entry.line === 2)).toHaveLength(1);
  });

  it.each(listed)('Insert Spaces and Convert Case leave the whole block of $form ($block)', ({ block, name }) => {
    expect(tokenizeLine(`N20 ${block} *`, cp).tokens.find((token) => token.kind === 'text')?.text).toBe(name);
    expect(run(insertSpaces, `N20 ${block} *`).lines[1]).toBe(`N20 ${block} *`);
    expect(run(convertCase, `N20 ${block} *`, { case: 'lower' }).lines[1]).toBe(`N20 ${block} *`);
  });

  it.each(forms)('Renumber, Remove Comments and Block Skip leave the block of $form ($block)', ({ block }) => {
    expect(run(renumber, `N20 ${block} *`, { start: 1, step: 1 }).lines[1]).toBe(`N1 ${block} *`);
    expect(run(removeComments, `N20 ${block} * ;S500 T5`).lines[1].trimEnd()).toBe(`N20 ${block} *`);
    expect(run(blockSkipAdd, `N20 ${block} *`).lines[1]).toBe(`/N20 ${block} *`);
  });

  it.each(known.filter((form) => !form.name.startsWith('"')))('typing keeps the case of the name of $form ($block), and puts no blank into it', ({ block, name }) => {
    const line = `N20 ${block}`;
    const from = line.indexOf(name) + (name.startsWith('%') ? 1 : 0);
    for (let at = from + 1; at < line.indexOf(name) + name.length; at++) {
      const ch = line[at];
      if (!/[A-Z]/.test(ch)) continue;
      const site = { before: line.slice(0, at), after: '', previousLine: null };
      expect(decideTyping({ key: ch }, [site], cp, { uppercase: false, autoSpace: true }), `${site.before}|${ch}`).toEqual({ kind: 'pass' });
      expect(keepsCase({ ...site, after: line.slice(at + 1) }, ch, cp), `${site.before}|${ch}`).toBe(true);
    }
  });

  it('Compare tells the names of two files apart', () => {
    const read = (line: string): string => normalizeLines([line], cp, compareDefaults(cp.profile)).text;
    const same = (a: string, b: string): boolean => read(a) === read(b);
    // The same number written in two ways is equal, two names never are (B6 of the second read).
    expect(same('N20 X+10.0 *', 'N20 X+10 *')).toBe(true);
    for (const [a, b] of [
      [String.raw`D26 TNC:\T1.TAB`, String.raw`D26 TNC:\T01.TAB`],
      ['G60 P01 A1.I P02 X+0', 'G60 P01 A01.I P02 X+0'],
      ['%:TAB: S1', '%:TAB: S01'],
      ['%SUB1', '%SUB01'],
      ['D20: WAIT FOR M1==1', 'D20: WAIT FOR M01==1'],
    ]) {
      expect(same(`N20 ${a} *`, `N20 ${b} *`), a).toBe(false);
    }
  });

  it('finds text the dialect does not read, and none in a block of words', () => {
    const unread = (block: string): boolean => hasUnreadText(tokenizeLine(`N20 ${block} *`, cp).tokens, cp);
    for (const block of ['T5G17S500F200DL+0,1', 'G28XY', 'M94C', 'M138AC', 'G01X+QL1Y-Q2R0', 'G79:G01X+3F500', 'FC DR+ R10 CCX+0', 'Q3=SQ10+SQ20', 'Q1 = -5 % 2', 'L4,3']) {
      expect(unread(block), block).toBe(false);
    }
    for (const block of ['SET S500', 'S500.H', 'A-S500', '1S500', String.raw`X\S500`, 'A_S500']) expect(unread(block), block).toBe(true);
  });

  it('sets the switch on the two dialects that keep text they do not read', () => {
    expect(BUILTIN_PROFILE_JSON.filter((raw) => (raw as Profile).syntax?.keepUnreadBlocks !== undefined).map((raw) => (raw as Profile).id)).toEqual(['heidenhain-iso', 'fagor-8065']);
  });
});
