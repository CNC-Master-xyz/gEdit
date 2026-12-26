// Remove comments (plan §5 WP4.3).
//
// Goldens in `tests/fixtures/transforms/remove-comments/<case>/` (plan §8.2); the case's
// `options.json` names its profile (`tests/unit/helpers/transformCases.ts`). Every line in them is
// synthetic, written for gEdit from `docs/planning/syntax/`.
//
// The cases that carry the risk:
//  - `klartext-sections` — a comment in front of a trailing `~`. Dropping the marker
//    would fuse the cycle definition with the block below it.
//  - `klartext-semicolon-in-string` — a `;` inside `"TNC:\SUB;1.H"` is part of the path,
//    not the start of a comment. This is the line a regex gets wrong.
//  - `fanuc-default` — `N30 (ONLY)` keeps its bare `N30`, because a Fanuc block number is
//    a jump target; `/N100 (SKIP ME) G0` keeps its skip mark.
//  - `fanuc-unclosed-comment` — an unclosed `(` runs to the end of the line.

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { readTransformCases } from '../../../../tests/unit/helpers/transformCases';
import { noMachine } from '$lib/core/machines/effective';
import type { CodeDb } from '$lib/core/codes/types';
import fanucJson from '$lib/data/profiles/fanuc-gcode.json';
import heidenhainJson from '$lib/data/profiles/heidenhain-klartext.json';
import sinumerikJson from '$lib/data/profiles/sinumerik.json';
import { compileProfile } from '$lib/core/profiles/compile';
import { resolveProfiles } from '$lib/core/profiles/resolve';
import { BUILTIN_PROFILE_SOURCES } from '$lib/data/profiles';
import type { CompiledProfile, Profile } from '$lib/core/profiles/types';
import { removeComments } from './removeComments';
import type { TransformContext } from './types';

const fanuc = compileProfile(fanucJson as unknown as Profile);
const klartext = compileProfile(heidenhainJson as unknown as Profile);
const sinumerik = compileProfile(sinumerikJson as unknown as Profile);
const NO_CODES: CodeDb = { dialect: 'test', version: 1, addresses: {}, codes: [] };

const CASES = fileURLToPath(new URL('../../../../tests/fixtures/transforms/remove-comments/', import.meta.url));

interface Golden {
  name: string;
  cp: CompiledProfile;
  input: string;
  options: Record<string, unknown>;
  expected: string;
}

function goldens(): Golden[] {
  const profiles: Record<string, CompiledProfile> = { 'fanuc-gcode': fanuc, 'heidenhain-klartext': klartext, sinumerik };
  return readTransformCases(CASES).map((golden) => {
    const cp = profiles[golden.profile];
    if (!cp) throw new Error(`${golden.name}: no profile ${golden.profile} in this test`);
    return { name: golden.name, cp, input: golden.inputText, options: golden.options, expected: golden.expectedText };
  });
}

function context(cp: CompiledProfile, options: Record<string, unknown> = {}): TransformContext {
  return { cp, codes: NO_CODES, options, firstLine: 1, machine: noMachine(cp.profile) };
}

describe('removeComments goldens', () => {
  const cases = goldens();

  it('has a case per dialect and option', () => {
    expect(cases.length).toBeGreaterThanOrEqual(6);
  });

  it.each(cases.map((golden) => [golden.name, golden] as const))('%s', (_name, golden) => {
    const result = removeComments.run(golden.input.split('\n'), context(golden.cp, golden.options));
    expect(result.lines.join('\n')).toBe(golden.expected);
  });

  // A line the transform kept is the input's line; a line it rewrote is shorter. Nothing
  // it produces was ever longer than what it read.
  it.each(cases.map((golden) => [golden.name, golden] as const))('%s only deletes', (_name, golden) => {
    const input = golden.input.split('\n');
    const result = removeComments.run(input, context(golden.cp, golden.options));
    const lineMap = result.lineMap as Int32Array;
    expect(lineMap).toHaveLength(input.length);
    for (let i = 0; i < input.length; i++) {
      if (lineMap[i] === -1) continue;
      expect(result.lines[lineMap[i]].length).toBeLessThanOrEqual(input[i].length);
    }
  });
});

describe('removeComments options', () => {
  it('offers the section-heading switch only where the profile has headings', () => {
    expect((removeComments.options?.(fanuc) ?? []).map((field) => field.id)).toEqual([
      'dropEmptied',
      'keepProgramName',
      'keepFirstLines',
    ]);
    expect((removeComments.options?.(klartext) ?? []).map((field) => field.id)).toEqual([
      'dropEmptied',
      'keepProgramName',
      'keepFirstLines',
      'keepSectionHeadings',
    ]);
  });

  it('defaults to dropping emptied lines and keeping the program name', () => {
    const fields = removeComments.options?.(fanuc) ?? [];
    expect(fields.find((field) => field.id === 'dropEmptied')?.default).toBe(true);
    expect(fields.find((field) => field.id === 'keepProgramName')?.default).toBe(true);
    expect(fields.find((field) => field.id === 'keepFirstLines')?.default).toBe(0);
  });

  it('is not available for a profile without comment syntax', () => {
    expect(removeComments.available(fanuc)).toBe(true);
    const silent = compileProfile({
      ...(fanucJson as unknown as Profile),
      syntax: { ...(fanucJson as unknown as Profile).syntax, comments: [] },
    });
    expect(removeComments.available(silent)).toEqual({
      key: 'ncCleanup.removeComments.unavailable',
      params: { profile: silent.profile.name },
    });
  });
});

describe('removeComments rules', () => {
  const run = (lines: string[], options: Record<string, unknown> = {}, cp = fanuc): string[] =>
    removeComments.run(lines, context(cp, options)).lines;

  it('leaves the continuation marker of a Klartext block in place', () => {
    expect(run(['5   Q200=+2 ; CLEARANCE ~'], {}, klartext)).toEqual(['5   Q200=+2 ~']);
    expect(run(['; ONLY A COMMENT ~'], {}, klartext)).toEqual(['~']);
  });

  it('does not read a comment marker that sits inside a string', () => {
    expect(run(['1 CALL PGM "TNC:\\SUB;1.H" ; NOTE'], {}, klartext)).toEqual(['1 CALL PGM "TNC:\\SUB;1.H"']);
  });

  it('keeps a bare Fanuc block number but drops a bare Klartext one', () => {
    expect(run(['N30 (ONLY)', 'N40 G0'])).toEqual(['N30', 'N40 G0']);
    expect(run(['0 BEGIN PGM T MM', '1 ; ONLY', '2 END PGM T MM'], {}, klartext)).toEqual([
      '0 BEGIN PGM T MM',
      '2 END PGM T MM',
    ]);
  });

  it('keeps indentation when the comment stood at the head of the line', () => {
    expect(run(['  (INDENTED) G0'])).toEqual(['  G0']);
    expect(run(['(A) (B) G1'])).toEqual(['G1']);
  });

  it('counts keepFirstLines in document lines, not in scope lines', () => {
    const lines = ['N10 (A)', 'N20 (B)'];
    expect(removeComments.run(lines, { ...context(fanuc, { keepFirstLines: 1 }), firstLine: 1 }).lines).toEqual([
      'N10 (A)',
      'N20',
    ]);
    expect(removeComments.run(lines, { ...context(fanuc, { keepFirstLines: 1 }), firstLine: 5 }).lines).toEqual([
      'N10',
      'N20',
    ]);
  });

  it('keeps the Sinumerik path line of the transfer header whatever the options say (M9)', () => {
    // `;$PATH=` is the second line of the transfer header: the control files the program
    // in that folder on import. It is a decisive detection pattern of the profile, which
    // is what marks it, so the same text behind code is an ordinary comment.
    const input = ['%_N_PART_MPF', ';$PATH=/_N_WKS_DIR/_N_PART_WPD', '  ;$PATH=/_N_MPF_DIR', 'G0 X0 ;$PATH=/_N_MPF_DIR', 'M30'];
    const result = removeComments.run(input, context(sinumerik, { keepProgramName: false, keepFirstLines: 0 }));
    expect(result.lines).toEqual(['%_N_PART_MPF', ';$PATH=/_N_WKS_DIR/_N_PART_WPD', '  ;$PATH=/_N_MPF_DIR', 'G0 X0', 'M30']);
    expect(result.skipped.map((row) => [row.line, row.message])).toEqual([
      [2, 'Comment kept: it is inside the header.'],
      [3, 'Comment kept: it is inside the header.'],
    ]);
    // Any other whole-line comment of the same program goes, and so does the path line
    // under a profile that does not mark it (Fanuc reads `;` as no comment at all, so the
    // check runs on Klartext, whose comments also start with `;`).
    expect(removeComments.run(['; T1 FACE MILL', 'M30'], context(sinumerik)).lines).toEqual(['M30']);
    expect(removeComments.run(['0 BEGIN PGM A MM', ';$PATH=/_N_MPF_DIR', '1 END PGM A MM'], context(klartext)).lines).toEqual([
      '0 BEGIN PGM A MM',
      '1 END PGM A MM',
    ]);
  });

  it('lists every comment it kept, with the reason', () => {
    const result = removeComments.run(['O1001 (BRACKET)', '(HEADER)', 'N10 (GONE)'], {
      ...context(fanuc, { keepFirstLines: 2 }),
      firstLine: 1,
    });
    expect(result.skipped).toEqual([
      { line: 1, message: expect.any(String) as unknown as string, severity: 'info' },
      { line: 2, message: expect.any(String) as unknown as string, severity: 'info' },
    ]);
  });

  it('keeps an emptied line when asked to', () => {
    expect(run(['(A)', 'N10 G0 (B)'], { dropEmptied: false })).toEqual(['', 'N10 G0']);
    expect(run(['(A)', 'N10 G0 (B)'])).toEqual(['N10 G0']);
  });

  it('never deletes the last line, which carries the trailing newline', () => {
    expect(run(['N10 G0', '(TAIL)', ''])).toEqual(['N10 G0', '']);
    expect(run(['N10 G0', '(TAIL)'])).toEqual(['N10 G0', '']);
  });

  it('reports nothing to do on a program without comments', () => {
    const result = removeComments.run(['N10 G0', 'N20 G1'], context(fanuc));
    expect(result.summary).toEqual({ key: 'ncCleanup.removeComments.summaryNone' });
    expect(result.warnings).toEqual([]);
  });
});

// A comment the control reads is data: an alarm or message text, an engraving text, a time.
// The list is the profile's `compare.keepComments`, shared with review mode.
describe('removeComments leaves the comments the control reads', () => {
  const builtins = resolveProfiles(BUILTIN_PROFILE_SOURCES).resolved;

  function run(id: string, lines: string[], options: Record<string, unknown> = {}) {
    const cp = compileProfile(builtins.find((r) => r.profile.id === id)!.profile as unknown as Profile);
    return removeComments.run(lines, context(cp, options));
  }

  it.each([
    ['fanuc-gcode', '#3000=1 (BROKEN TOOL)'],
    ['fanuc-gcode', 'N20 #3006 = 1 (TURN THE PART)'],
    ['fanuc-lathe', '#3000=1 (BROKEN TOOL)'],
    ['mazak', '#3000=1 (BROKEN TOOL)'],
    ['haas', '#3000=1 (BROKEN TOOL)'],
    ['haas', 'G47 P0 (PART 7) X1. Y2. I0. J0.25 Z-0.01 R0.1 F10.'],
    ['haas', 'N40 M95 (01:30)'],
    ['haas', 'M109 P501 (ENTER VALUE)'],
    ['mazak-t', '#3000=1 (BROKEN TOOL)'],
    ['brother', '#3000=1 (BROKEN TOOL)'],
    // D7.3: `#6000` shows its text to the operator too.
    ['brother', '#6000=1 (CHECK THE CLAMP)'],
    ['okuma-osp', 'MSG (CHECK CHUCK)'],
    ['okuma-osp', 'G215 (LOAD BAR)'],
    ['okuma-osp-mill', 'MSG (CHECK CLAMP)'],
    ['sinumerik', 'CYCLE81(5,0,2,-10) ;*RO*'],
    ['sinumerik', ';*HD*'],
    ['sinumerik-mill', ';*RO*'],
  ])('%s: %s', (id, line) => {
    const result = run(id, [line, 'M30']);
    expect(result.lines).toEqual([line, 'M30']);
    expect(result.skipped).toEqual([{ line: 1, message: 'Comment kept: the control reads it.', severity: 'info' }]);
  });

  it('still removes the ordinary comments around them', () => {
    const result = run('haas', ['(ENGRAVE THE PLATE)', 'G0 X0 Y0 (START)', 'M97 P100 (LOCAL CALL)', 'M109 P501 (ENTER VALUE)']);
    expect(result.lines).toEqual(['G0 X0 Y0', 'M97 P100', 'M109 P501 (ENTER VALUE)']);
  });

  it('does not keep a comment only for its %, which would end the program on input', () => {
    expect(run('fanuc-gcode', ['N110 (50% FEED) G1', 'M30']).lines).toEqual(['N110 G1', 'M30']);
    expect(run('okuma-osp', ['G0 X0 (100%)', 'M02']).lines).toEqual(['G0 X0', 'M02']);
    expect(run('fanuc-gcode', ['#3000=1 (LOAD OVER 90%)']).lines).toEqual(['#3000=1 (LOAD OVER 90%)']);
  });

  it.each(['fanuc-gcode', 'haas', 'mazak'])('%s: leaves the program name to its own option', (id) => {
    for (const line of ['O1001 (PLATE)', '<PLATE> (FIRST SIDE)']) {
      expect(run(id, [line, 'M30']).lines[0]).toBe(line);
      expect(run(id, [line, 'M30'], { keepProgramName: false }).lines[0]).toBe(line.slice(0, line.indexOf(' (')));
    }
  });
});
