// Remove spaces (plan §5 WP4.3).
//
// Goldens in `tests/fixtures/transforms/remove-spaces/<case>/` (plan §8.2); the case's
// `options.json` names its profile (`tests/unit/helpers/transformCases.ts`).
// Every line in them is synthetic, written for gEdit from `docs/planning/syntax/`.
//
// The case that matters most is `fanuc-would-merge`: `N10 G0 X10 5` would join into
// `N10G0X105`, one word instead of two, so the guard keeps the line and the results panel
// says why. A transform that got that one wrong would produce a file that looks fine and
// cuts in the wrong place.

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { cpOf } from '../../../../tests/unit/helpers/profiles';
import { readTransformCases } from '../../../../tests/unit/helpers/transformCases';
import { noMachine } from '$lib/core/machines/effective';
import type { CodeDb } from '$lib/core/codes/types';
import fanucJson from '$lib/data/profiles/fanuc-gcode.json';
import heidenhainJson from '$lib/data/profiles/heidenhain-klartext.json';
import okumaJson from '$lib/data/profiles/okuma-osp.json';
import sinumerikJson from '$lib/data/profiles/sinumerik.json';
import { compileProfile } from '$lib/core/profiles/compile';
import type { CompiledProfile, Profile } from '$lib/core/profiles/types';
import { removeSpaces } from './removeSpaces';
import type { TransformContext } from './types';

const fanuc = compileProfile(fanucJson as unknown as Profile);
const klartext = compileProfile(heidenhainJson as unknown as Profile);
const okuma = compileProfile(okumaJson as unknown as Profile);
const sinumerik = compileProfile(sinumerikJson as unknown as Profile);
const NO_CODES: CodeDb = { dialect: 'test', version: 1, addresses: {}, codes: [] };

const CASES = fileURLToPath(new URL('../../../../tests/fixtures/transforms/remove-spaces/', import.meta.url));

interface Golden {
  name: string;
  cp: CompiledProfile;
  input: string;
  options: Record<string, unknown>;
  expected: string;
}

function goldens(): Golden[] {
  const profiles: Record<string, CompiledProfile> = { 'fanuc-gcode': fanuc, 'heidenhain-klartext': klartext, 'okuma-osp': okuma, sinumerik: sinumerik };
  return readTransformCases(CASES).map((golden) => {
    const cp = profiles[golden.profile];
    if (!cp) throw new Error(`${golden.name}: no profile ${golden.profile} in this test`);
    return { name: golden.name, cp, input: golden.inputText, options: golden.options, expected: golden.expectedText };
  });
}

function context(cp: CompiledProfile, options: Record<string, unknown> = {}): TransformContext {
  return { cp, codes: NO_CODES, options, firstLine: 1, machine: noMachine(cp.profile) };
}

describe('removeSpaces goldens', () => {
  const cases = goldens();

  it('has a case per edge', () => {
    expect(cases.length).toBeGreaterThanOrEqual(3);
  });

  it.each(cases.map((golden) => [golden.name, golden] as const))('%s', (_name, golden) => {
    const result = removeSpaces.run(golden.input.split('\n'), context(golden.cp, golden.options));
    expect(result.lines.join('\n')).toBe(golden.expected);
  });

  // Only spaces and tabs may go, and nothing else may move: with the blanks taken out of
  // both sides the two texts are the same string.
  it.each(cases.map((golden) => [golden.name, golden] as const))('%s only removes blanks', (_name, golden) => {
    const strip = (text: string): string => text.replace(/[ \t]/g, '');
    const result = removeSpaces.run(golden.input.split('\n'), context(golden.cp, golden.options));
    expect(strip(result.lines.join('\n'))).toBe(strip(golden.input));
  });

  it('keeps the trailing empty element a final newline produces', () => {
    const result = removeSpaces.run('N10 G0\n'.split('\n'), context(fanuc));
    expect(result.lines).toEqual(['N10G0', '']);
  });
});

describe('removeSpaces rules', () => {
  const run = (line: string, cp = fanuc): string => removeSpaces.run([line], context(cp)).lines[0];

  // Owner decision of 2026-10-08: refused on Sinumerik (and its milling child), and on Okuma
  // the blank around a multi-letter address stays.
  it('is refused on Sinumerik, whose names and long addresses need their spaces', () => {
    expect(removeSpaces.available(sinumerik)).toEqual({
      key: 'ncCleanup.removeSpaces.refused',
      params: { profile: sinumerik.profile.name },
    });
    expect(removeSpaces.available(okuma)).toBe(true);
  });

  it('keeps the blank around an Okuma word with a multi-letter address', () => {
    expect(run('N100 G00 X80 SB=1200 M03', okuma)).toBe('N100 G00X80 SB=1200 M03');
    expect(run('G00 X100 Z50 SB=800', okuma)).toBe('G00X100Z50 SB=800');
    expect(run('CALL OSUB QA=1 QB=2', okuma)).toBe('CALL OSUB QA=1 QB=2');
    // Fanuc has no such rule.
    expect(run('N10 G0 X10. Y5.')).toBe('N10G0X10.Y5.');
  });

  // The tokenizer reads `X=50F0.3` as two words, but no manual says that the control does.
  it('keeps the blank behind a word written with an equals sign, in every dialect', () => {
    for (const cp of [okuma, cpOf('okuma-osp-mill')]) {
      expect(run('G1 X=50 F0.3', cp)).toBe('G1X=50 F0.3');
      expect(run('G1 X=50 Z=20 F0.3', cp)).toBe('G1X=50 Z=20 F0.3');
      expect(run('X=V1 Z5 M8', cp)).toBe('X=V1 Z5M8');
      expect(run('X=V1 Z=V2', cp)).toBe('X=V1 Z=V2');
      expect(run('G1 X=[V1+2] Z5 M8', cp)).toBe('G1X=[V1+2] Z5M8');
      expect(run('G1 X=V1*2 Z5 M8', cp)).toBe('G1X=V1*2 Z5M8');
      expect(run('X=V1 + 2 Z5 M8', cp)).toBe('X=V1 + 2 Z5M8');
      expect(run('G1 X=50 (A) Z5  ', cp)).toBe('G1X=50 (A)Z5');
      expect(run('G15 H=1 Z5 M8', cp)).toBe('G15H=1 Z5M8');
    }
    for (const id of ['fanuc-gcode', 'haas', 'mazak', 'brother']) {
      expect(run('#1=5 G1 X10. Y5.', cpOf(id)), id).toBe('#1=5 G1X10.Y5.');
      expect(run('#1 = 5 G1 X10. Y5.', cpOf(id)), id).toBe('#1 = 5 G1X10.Y5.');
      expect(run('#1 = #2 + 5 G1 X10. Y5.', cpOf(id)), id).toBe('#1 = #2 + 5 G1X10.Y5.');
      expect(run('#1=[#2+5] G1 X10. Y5.', cpOf(id)), id).toBe('#1=[#2+5] G1X10.Y5.');
    }
  });

  it('is not available where spaces separate the words', () => {
    expect(removeSpaces.available(fanuc)).toBe(true);
    expect(removeSpaces.available(klartext)).toEqual({
      key: 'ncCleanup.removeSpaces.unavailable',
      params: { profile: klartext.profile.name },
    });
  });

  it('never removes the space a keyword needs', () => {
    expect(run('N10 GOTO 100')).toBe('N10 GOTO 100');
    expect(run('IF [#1 EQ 1] THEN #2=3')).toBe('IF [#1 EQ 1] THEN #2=3');
  });

  it('leaves the space next to a block-skip mark', () => {
    expect(run('N120 / G0 Z-1.')).toBe('N120 / G0Z-1.');
    expect(run('/N100 G0 X10.')).toBe('/N100G0X10.');
  });

  it('keeps every space inside a comment', () => {
    expect(run('N10 G0 (TWO  SPACES) X0')).toBe('N10G0(TWO  SPACES)X0');
  });

  it('keeps a line whose words would merge, and says so', () => {
    const result = removeSpaces.run(['N10 G0 X10 5'], context(fanuc));
    expect(result.lines).toEqual(['N10 G0 X10 5']);
    expect(result.skipped).toEqual([
      { line: 1, message: expect.any(String) as unknown as string, severity: 'warning' },
    ]);
  });

  it('numbers a skipped line by the document line it came from', () => {
    const result = removeSpaces.run(['N10 G0 X10 5'], { ...context(fanuc), firstLine: 42 });
    expect(result.skipped[0].line).toBe(42);
  });

  it('trims indentation and trailing blanks', () => {
    expect(run('   N130 G1 X5.  ')).toBe('N130G1X5.');
    expect(run('   ')).toBe('');
  });

  it('reports nothing to do on a line that is already compact', () => {
    const result = removeSpaces.run(['N10G0X0'], context(fanuc));
    expect(result.summary).toEqual({ key: 'ncCleanup.removeSpaces.summaryNone' });
  });

  // M8 integration: the Okuma control needs the separator behind its sequence number as
  // much as behind a sequence name, so it survives on a profile with `sequenceNames`.
  it('keeps the separator behind a sequence number where the field also carries names', () => {
    expect(run('N100 G00 X80 Z5', okuma)).toBe('N100 G00X80Z5');
    expect(run('N1 (FACE)', okuma)).toBe('N1 (FACE)');
    expect(run('NLAP1 G81', okuma)).toBe('NLAP1 G81');
    // Everywhere else the rule is what it was.
    expect(run('N100 G00 X80 Z5')).toBe('N100G00X80Z5');
    expect(run('N100 G0 X80 Z5', sinumerik)).toBe('N100G0X80Z5');
  });

  // A name is one token (`syntax.names`), so nothing is joined to it: the letters of
  // `XNOW` stay a name and `GOTOF LAST_CUT` keeps its space.
  it('leaves the spaces around a name the program gives itself', () => {
    expect(run('N70 IF XNOW<=XBOT GOTOF LAST_CUT', sinumerik)).toBe('N70 IF XNOW<=XBOT GOTOF LAST_CUT');
    // The value of an assignment runs to the end of its word, so `X=XNOWF0.2` would be a
    // different value: that blank stays. `N60G0X=` is read word by word (5d-66).
    expect(run('N60 G0 X=XNOW F0.2', sinumerik)).toBe('N60G0X=XNOW F0.2');
  });
});
