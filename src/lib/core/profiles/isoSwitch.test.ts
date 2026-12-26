import { readFileSync } from 'node:fs';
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
    expect(at(['%_N_A_MPF', 'N10 G54', 'N20 G290', 'N30 M30'])).toEqual([3, 3, null, null]);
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
