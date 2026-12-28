import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import type { CodeDb } from '$lib/core/codes/types';
import fanuc from '$lib/data/codes/fanuc.json';
import sinumerik from '$lib/data/codes/sinumerik.json';
import type { Msg } from '$lib/app/types';
import { hasKey, t } from '$lib/i18n';
import { applyMachine, effectiveMachine } from '$lib/core/machines/effective';
import { compileProfile } from './compile';
import { cpOf, profileOf } from '../../../../tests/unit/helpers/profiles';
import { isoKeyOf, isoParams, isoPartAt, isoParts, isoSwitch, isoSwitchRefusal, isoTextRefusal, siemensLines, SPEED_COMMANDS, TEXT_COMMANDS } from './isoSwitch';
import { POSITION_COMMANDS } from './positionsUnread';

const shared = JSON.parse(readFileSync(fileURLToPath(new URL('../../../../tests/fixtures/iso-switch.json', import.meta.url)), 'utf8')) as {
  cases: { name: string; lines: string[]; line: number | null; code?: string; above?: boolean; iso: number[]; selection?: [number, number] }[];
  startsIso: { name: string; lines: string[]; line: number | null; code?: string; above?: boolean; iso: number[]; selection?: [number, number] }[];
  taps: { name: string; lines: string[]; line: number }[];
  speedCommands: string[];
  rMarks: string[];
  rNoMarks: string[];
  plainSiemens: { name: string; lines: string[] }[];
};
const cp = cpOf('sinumerik');
const codes = sinumerik as unknown as CodeDb;
/** `id` on a machine whose control starts in ISO mode (5d-55). */
const startsIso = (id: string) => {
  const profile = profileOf(id);
  const machine = { id: 'm', name: 'm', profile: id, params: { variants: { startLanguage: 'iso' } } };
  return compileProfile(applyMachine(profile, effectiveMachine(profile, machine, 'document', {})).profile);
};
const isoCp = startsIso('sinumerik');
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

  // N-A1, N-A2. Fundamentals, 840D sl / 828D (2013): behind the name of an R parameter stands `=`, a bracket,
  // a comma or an operator (p. 38-39, 483); job planning (2013) p. 19-21: `R10`, `R[…]`, `$R10`, `$R[…]`.
  // ISO milling, 840D sl / 828D (2012): `R12.5` is the radius (p. 10, 24), `G74 … R` a left-hand tap (p. 106),
  // `, R` and `, C` the corner (p. 25-26).
  it('takes R with a number for a mark, and no R of the Siemens language', () => {
    const around = (block: string): string[] => ['N10 G17 G90 G54', block, 'N30 G290', 'N40 M30'];
    expect(shared.rMarks.length).toBeGreaterThanOrEqual(8);
    expect(shared.rNoMarks.length).toBeGreaterThanOrEqual(15);
    for (const block of shared.rMarks) expect(isoParts(around(block), cp, codes).parts, block).toEqual([{ code: 'G290', line: 3, above: true, first: 1, last: 2, block: 1 }]);
    for (const block of shared.rNoMarks) {
      const lines = around(block);
      expect(isoParts(lines, cp, codes).parts, block).toEqual([]);
      for (const id of Object.keys(TEXT_COMMANDS)) expect(isoTextRefusal(() => lines, whole(lines), cp, codes, id, 'X'), `${id} ${block}`).toBeNull();
    }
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

  // N-A3. ISO milling, 840D sl / 828D (2012) p. 10: a comment ends with its last bracket, whatever stands in it.
  it('refuses to cut a bracket that holds a semicolon, up to the last switch of the program', () => {
    const CUT = [
      { lines: ['N10 G54', 'N20 G291', 'N30 G01 X5.', 'N40 G290 (back ; to siemens)', 'N50 G1 X4'], from: 4, at: 4, codeLine: 4 },
      { lines: ['N5 G290 (siemens ; from here)', 'N50 G1 X4'], from: 1, at: 1, codeLine: 1 },
      { lines: ['(PART ; REV B)', 'N5 G290', 'N50 G1 X4'], from: 1, at: 1, codeLine: 2 },
      { lines: ['(PART ; REV B)', 'N5 G54', 'N10 G291', 'N20 M30'], from: 1, at: 1, codeLine: 3 },
      { lines: ['%_N_ONE_MPF', 'N10 M30', '%_N_TWO_MPF', '(PART ; REV B)', 'N5 G290'], from: 1, at: 4, codeLine: 5 },
    ];
    for (const { lines, from, at, codeLine } of CUT) {
      for (const id of ['remove-comments', 'convert-case', 'insert-spaces']) {
        const refusal = text(lines, id, from);
        expect(refusal, `${id} ${lines.join(' / ')}`).toEqual({ key: 'transforms.isoBracket', params: { action: 'X', line: at, codeLine } });
        expect(t(refusal!.key, refusal!.params)).toContain(`line ${at} has a “;” inside round brackets`);
      }
      // The same line in a program without either code: a bracket is no comment there.
      const plain = lines.map((line) => line.replace(/G29[01]/, 'G17'));
      for (const id of Object.keys(TEXT_COMMANDS)) expect(text(plain, id), id).toBeNull();
      // And below the last switch the program is Siemens code.
      const below = [...lines.map((line) => line.replace(/\(.*\)/, '')), 'N90 G290', '(PART ; REV B)'];
      expect(text(below, 'remove-comments', below.length)).toBeNull();
    }
  });

  it('reads brackets and semicolons of the Siemens language as that language does', () => {
    const siemens = ['N10 G54 ; SETUP (A ; B)', 'MSG("TOOL (A ; B)")', 'MSG ("A (" ) ; B', 'DEF STRING[9] A="(;" ; TEXT', 'N20 X=(R1+5) ; (a ; b)', 'CYCLE81(1,(R1+2)) ; x', 'N30 G290', 'N40 M30'];
    for (const id of Object.keys(TEXT_COMMANDS)) expect(text(siemens, id), id).toBeNull();
  });

  // N-D1: the ISO part says nothing about the dialect of the Siemens lines around it.
  it('hands over only the selected lines, when they lie outside the ISO part', () => {
    const lines = ['O0815', 'N10 G291', 'N20 #1=5', 'N30 G290', 'N40 G1 X1', 'N50 G1 X2'];
    const read = (first: number, last: number) => lines.slice(first - 1, last);
    const seen = (startLine: number, endLine: number, program = codes) => siemensLines(read, lines.length, { startLine, endLine }, cp, program)(1, 6);
    expect(seen(5, 6)).toEqual(['', '', '', '', 'N40 G1 X1', 'N50 G1 X2']);
    expect(siemensLines(read, 6, { startLine: 5, endLine: 5 }, cp, codes)(4, 5)).toEqual(['', 'N40 G1 X1']);
    for (const [from, to] of [[1, 6], [3, 3], [3, 5], [2, 2]]) expect(seen(from, to), `${from}-${to}`).toEqual(lines);
    expect(seen(5, 6, fanuc as unknown as CodeDb)).toEqual(lines);
    // Without an ISO part it is one program in one language.
    lines.splice(0, 3, 'N5 G17', 'N10 G54', 'N20 X5');
    expect(seen(5, 6)).toEqual(lines);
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

// 5d-55. MD20150[46]: G group 47, 1 = G290, 2 = G291 (NC programming, 840D sl (2020), p. 1304).
describe('a machine whose control starts in ISO mode', () => {
  const whole = (lines: readonly string[]) => ({ startLine: 1, endLine: lines.length });
  const text = (msg: Msg | null) => msg && t(msg.key, msg.params);

  it.each(shared.startsIso)('$name', ({ lines, line, code = null, above = code === null, iso, selection = [1, lines.length] }) => {
    for (const profile of [isoCp, startsIso('sinumerik-mill')]) {
      const found = isoSwitch(lines, profile, codes, ...selection);
      expect(found && { code: found.code, line: found.line, above: found.above }).toEqual(line === null ? null : { code, line, above });
      const { parts } = isoParts(lines, profile, codes);
      expect(lines.map((_, i) => i + 1).filter((at) => parts.some((part) => part.first <= at && at <= part.last))).toEqual(iso);
      for (const part of parts) expect(part.last).toBeGreaterThanOrEqual(part.first);
    }
  });

  it('names no code in a program that has none, and says why it refuses', () => {
    const lines = ['N10 G54', 'N20 G01 X10. F200', 'N30 M30'];
    const why = 'the machine starts in ISO mode and nothing switches this program to the Siemens language';
    const said = [
      text(isoSwitchRefusal(() => lines, whole(lines), isoCp, codes, 'bundled:mirror.py', 'X')),
      text(isoSwitchRefusal(() => lines, whole(lines), isoCp, codes, 'bundled:scale_speed.py', 'X')),
      ...Object.keys(TEXT_COMMANDS).map((id) => text(isoTextRefusal(() => lines, whole(lines), isoCp, codes, id, 'X'))),
    ];
    expect(said).toHaveLength(7);
    const part = isoPartAt(() => lines, 2, isoCp, codes)!;
    for (const key of ['cycleForm.isoPart', 'templates.isoPart']) {
      expect(hasKey(isoKeyOf(key, part)), key).toBe(true);
      said.push(t(isoKeyOf(key, part), { label: 'X', ...isoParams(part) }));
    }
    for (const sentence of said) {
      expect(sentence?.toLowerCase()).toContain(why.toLowerCase());
      expect(sentence).not.toMatch(/G29[01]|\{|undefined|null/);
    }
  });

  it('refuses the text commands in a second program that starts with an O number', () => {
    const { lines } = shared.startsIso.find(({ name }) => name === 'a second program with an O number behind the program end')!;
    for (const id of Object.keys(TEXT_COMMANDS)) {
      expect(isoTextRefusal(() => lines, whole(lines), isoCp, codes, id, 'X'), id).toMatchObject({ key: expect.stringMatching(/Start$/) });
      expect(isoTextRefusal(() => lines, { startLine: 2, endLine: 6 }, isoCp, codes, id, 'X'), id).toBeNull();
      expect(isoTextRefusal(() => lines, whole(lines), cp, codes, id, 'X'), id).toBeNull();
    }
    // Without the setting it is one program, as before.
    expect(isoParts(lines, cp, codes).programs).toEqual([1]);
    expect(isoParts(lines, isoCp, codes).programs).toEqual([1, 7]);
  });

  it('reads the default choice as before, and a control without such codes not at all', () => {
    for (const { lines } of shared.startsIso) {
      const siemens = applyMachine(profileOf('sinumerik'), effectiveMachine(profileOf('sinumerik'), { id: 'm', name: 'm', profile: 'sinumerik', params: { variants: { startLanguage: 'siemens' } } }, 'document', {})).profile;
      expect(siemens.modal?.language).toBeUndefined();
      expect(isoParts(lines, compileProfile(siemens), codes)).toEqual(isoParts(lines, cp, codes));
    }
    expect(isoParts(['N10 G54'], isoCp, fanuc as unknown as CodeDb).parts).toEqual([]);
  });
});
