import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import type { CodeDb } from '$lib/core/codes/types';
import fanuc from '$lib/data/codes/fanuc.json';
import sinumerik from '$lib/data/codes/sinumerik.json';
import type { Msg } from '$lib/app/types';
import { hasKey, t } from '$lib/i18n';
import { cpOf } from '../../../../tests/unit/helpers/profiles';
import { isoPartAt, isoParts, isoSwitch, isoSwitchRefusal, isoTextRefusal, SPEED_COMMANDS, TEXT_COMMANDS } from './isoSwitch';
import { POSITION_COMMANDS } from './positionsUnread';

const shared = JSON.parse(readFileSync(fileURLToPath(new URL('../../../../tests/fixtures/iso-switch.json', import.meta.url)), 'utf8')) as {
  cases: { name: string; lines: string[]; line: number | null; code?: string; above?: boolean; iso: number[]; selection?: [number, number] }[];
  taps: { name: string; lines: string[]; line: number }[];
  speedCommands: string[];
  plainSiemens: { name: string; lines: string[] }[];
};
const cp = cpOf('sinumerik');
const codes = sinumerik as unknown as CodeDb;
const MIXED = shared.cases[0].lines;

describe('a program that switches to the ISO dialect (G291)', () => {
  const whole = (lines: readonly string[]) => ({ startLine: 1, endLine: lines.length });

  it.each(shared.cases)('$name', ({ lines, line, code, above = false, iso, selection = [1, lines.length] }) => {
    const found = isoSwitch(lines, cp, codes, ...selection);
    expect(found && { code: found.code, line: found.line, above: found.above }).toEqual(line === null ? null : { code, line, above });
    const parts = isoParts(lines, cp, codes).parts;
    expect(lines.map((_, i) => i + 1).filter((at) => parts.some((part) => part.first <= at && at <= part.last))).toEqual(iso);
  });

  // A G290 in a Siemens program is no sign of an ISO part: these ran before D7.6 and run again.
  it.each(shared.plainSiemens)('lets every command run over a Siemens program with a G290 further down: $name', ({ lines }) => {
    expect(lines.findIndex((line) => line.includes('G290'))).toBeGreaterThan(2);
    expect(isoParts(lines, cp, codes).parts).toEqual([]);
    for (const name of [...POSITION_COMMANDS, ...SPEED_COMMANDS]) expect(isoSwitchRefusal(() => lines, whole(lines), cp, codes, `bundled:${name}.py`, 'X'), name).toBeNull();
    for (const id of Object.keys(TEXT_COMMANDS)) expect(isoTextRefusal(() => lines, whole(lines), cp, codes, id, 'X'), id).toBeNull();
    for (let at = 0; at <= lines.length; at++) expect(isoPartAt(() => lines, at, cp, codes), `line ${at}`).toBeNull();
  });

  // The blocks of the shipped database and of the fixtures: in front of a G290 none of them may
  // turn a Siemens program into one with an ISO part.
  it('finds no mark in the Siemens programs of the fixtures and the templates', () => {
    const all = readdirSync('tests/fixtures', { recursive: true, encoding: 'utf8' });
    const files = all.filter((name) => /[\\/]sinumerik[^\\/]*[\\/][^\\/]+\.(?:nc|mpf|spf|MPF|SPF)$/.test(name));
    expect(files.length).toBeGreaterThan(50);
    const bodies = sinumerik.templates.map(({ body }) => body.replace(/\{[^{}]*\}/g, '1'));
    const programs = [...files.map((name) => readFileSync(`tests/fixtures/${name}`, 'utf8')), ...bodies].filter((text) => !/G29[01]/.test(text));
    for (const text of programs) {
      const lines = ['G17', ...text.split(/\r?\n/).filter((line) => !/^\s*(?:%|PROC)/i.test(line)), 'G290'];
      expect(isoParts(lines, cp, codes).parts, text).toEqual([]);
    }
  });

  // Written in both languages, so no mark: the G groups of the Siemens language, fundamentals
  // 840D sl / 828D (2013) p. 494-517. G4 is one of them; its words X, U and P are not (p. 387).
  it('names no G number of the Siemens language as a mark', () => {
    const siemens = [
      ...[0, 1, 2, 3, 5, 7, 9, 17, 18, 19, 25, 26, 33, 34, 35, 40, 41, 42, 53, 54, 55, 56, 57, 58, 59, 60, 62, 63, 64, 70, 71, 74, 75, 90, 91, 93, 94, 95, 96, 97],
      ...[110, 111, 112, 140, 141, 142, 143, 147, 148, 153, 247, 248, 290, 291, 331, 332, 335, 336, 340, 341, 347, 348, 450, 451, 460, 461, 462, 500],
      ...[601, 602, 603, 621, 641, 642, 643, 644, 645, 700, 710, 931, 942, 952, 961, 962, 971, 972, 973],
    ].map((number) => `G${number}`);
    const marks = codes.codes.flatMap((entry) => entry.isoMarks ?? []).flatMap((mark) => mark.codes);
    expect(marks.length).toBeGreaterThan(0);
    const known = new Set([...siemens, ...codes.codes.map(({ code }) => code)]);
    expect(marks.filter((code) => known.has(code))).toEqual(['G4']);
  });

  it('refuses the commands that need the positions, with the block that switches', () => {
    for (const name of POSITION_COMMANDS) expect(isoSwitchRefusal(() => MIXED, whole(MIXED), cp, codes, `bundled:${name}.py`, 'X')?.key, name).toBe('scripts.isoSwitch');
    const refusal = isoSwitchRefusal(() => MIXED, whole(MIXED), cp, codes, 'bundled:mirror.py', 'Mirror');
    expect(refusal && t(refusal.key, refusal.params)).toBe(
      'Mirror did not run: G291 in line 3 switches this program to the ISO dialect, and gEdit reads its positions in the Siemens language only',
    );
  });

  it.each(shared.taps)('refuses Scale Spindle Speeds on a tap of the ISO part: $name', ({ lines, line }) => {
    expect(SPEED_COMMANDS).toEqual(shared.speedCommands);
    const refusal = isoSwitchRefusal(() => lines, whole(lines), cp, codes, 'bundled:scale_speed.py', 'Scale Spindle Speeds');
    expect(refusal && t(refusal.key, refusal.params)).toBe(
      `Scale Spindle Speeds did not run: G291 in line ${line} switches this program to the ISO dialect, and gEdit reads its speeds in the Siemens language only`,
    );
    // Without both switches the tap is read as Siemens code.
    const siemens = lines.filter((text) => !/G29[01]/.test(text));
    expect(isoSwitchRefusal(() => siemens, whole(siemens), cp, codes, 'bundled:scale_speed.py', 'X')).toBeNull();
  });

  it('says of a part above the first G290 that it stands above it', () => {
    const { lines } = shared.cases.find((entry) => entry.above === true)!;
    const text = (msg: Msg | null) => msg && t(msg.key, msg.params);
    expect(text(isoSwitchRefusal(() => lines, whole(lines), cp, codes, 'bundled:mirror.py', 'Mirror'))).toBe(
      'Mirror did not run: the blocks above G290 in line 4 are written in the ISO dialect, and gEdit reads their positions in the Siemens language only',
    );
    expect(isoSwitchRefusal(() => lines, whole(lines), cp, codes, 'bundled:scale_speed.py', 'X')?.key).toBe('scripts.isoSwitchSpeedsAbove');
    for (const [id, key] of [['remove-comments', 'isoCommentsAbove'], ['insert-spaces', 'isoSpacesAbove'], ['renumber', 'isoJumpsAbove']]) {
      const refusal = isoTextRefusal(() => lines, whole(lines), cp, codes, id, 'X');
      expect(refusal, id).toEqual({ key: `transforms.${key}`, params: { action: 'X', code: 'G290', line: 4 } });
      expect(text(refusal), id).toContain('the blocks above G290 in line 4');
    }
    // Every key is in the catalogue.
    for (const key of ['cycleForm.isoPartAbove', 'templates.isoPart', 'templates.isoPartAbove', 'scripts.isoSwitchSpeedsAbove']) expect(hasKey(key), key).toBe(true);
  });

  it('knows whether a new block behind a line stands in the ISO part', () => {
    const at = (lines: readonly string[]) => lines.map((_, i) => isoPartAt(() => lines, i + 1, cp, codes)?.line ?? null);
    expect(at(MIXED)).toEqual([null, null, 3, 3, null, null]);
    expect(at(['%_N_A_MPF', 'N10 G54 G49 (T1)', 'N20 G290', 'N30 M30'])).toEqual([3, 3, null, null]);
    // A part that holds nothing yet is one too: this is where the new block goes.
    expect(at(['N10 G54', 'N20 G291', '', 'N30 G290'])).toEqual([null, 2, 2, null]);
    const never = (): readonly string[] => {
      throw new Error('read');
    };
    expect(isoPartAt(never, 1, cpOf('fanuc-gcode'), fanuc as unknown as CodeDb)).toBeNull();
  });

  const KEYS = { comments: 'transforms.isoComments', words: 'transforms.isoSpaces', jumps: 'transforms.isoJumps' } as const;
  const text = (lines: readonly string[], id: string, startLine = 1, endLine = lines.length) => isoTextRefusal(() => lines, { startLine, endLine }, cp, codes, id, 'X');

  it('refuses the text commands that look for comments, words or jumps, by the lines they need', () => {
    for (const [id, needs] of Object.entries(TEXT_COMMANDS)) {
      const jumps = needs === 'jumps';
      expect(text(MIXED, id), id).toEqual({ key: KEYS[needs], params: { action: 'X', code: 'G291', line: 3 } });
      expect(text(MIXED, id, 4, 4), id).not.toBeNull();
      // The Siemens parts: a comment outside the selection does not matter, a jump may point into it.
      expect(text(MIXED, id, 1, 3) !== null, id).toBe(jumps);
      expect(text(MIXED, id, 5, 6) !== null, id).toBe(jumps);
    }
    for (const id of ['remove-spaces', 'remove-empty-lines', 'block-skip-add', 'block-skip-remove']) expect(text(MIXED, id), id).toBeNull();
  });

  it('reads the comments of an ISO part in the text commands, and not the other programs of the file', () => {
    // A comment on the block of the switch.
    expect(text(['N10 G291 (A ; B)', 'N20 G01 X1.'], 'remove-comments', 1, 1)).not.toBeNull();
    // Only program ends: nothing to misread, but a `;` inside a comment beside one.
    const ends = ['N10 G1 X10', 'N20 G291', 'N30 M99 (END)'];
    for (const id of Object.keys(TEXT_COMMANDS)) expect(text(ends, id), id).toBeNull();
    expect(text([...ends.slice(0, 2), 'N30 M99 (END ; X)'], 'remove-comments')).not.toBeNull();
    const two = ['%_N_ONE_MPF', 'N10 G291', 'N20 G71 P30 Q40', '%_N_TWO_MPF', 'N10 GOTOF N30', 'N30 M30'];
    for (const id of Object.keys(TEXT_COMMANDS)) {
      expect(text(two, id, 5, 6), id).toBeNull();
      expect(text(two, id), id).not.toBeNull();
    }
  });

  it('lets the other commands, scripts of the user and the other controls run, and does not read their lines', () => {
    const never = (): readonly string[] => {
      throw new Error('read');
    };
    expect(isoSwitchRefusal(never, whole(MIXED), cp, codes, 'bundled:tool_list.py', 'Tool list')).toBeNull();
    expect(isoSwitchRefusal(never, whole(MIXED), cp, codes, 'user:mirror.py', 'Mine')).toBeNull();
    expect(isoSwitchRefusal(never, whole(MIXED), cpOf('fanuc-gcode'), fanuc as unknown as CodeDb, 'bundled:mirror.py', 'Mirror')).toBeNull();
  });
});
