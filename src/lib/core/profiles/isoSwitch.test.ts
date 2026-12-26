import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import type { CodeDb } from '$lib/core/codes/types';
import fanuc from '$lib/data/codes/fanuc.json';
import sinumerik from '$lib/data/codes/sinumerik.json';
import { t } from '$lib/i18n';
import { cpOf } from '../../../../tests/unit/helpers/profiles';
import { isoModeAfter, isoSwitch, isoSwitchRefusal, isoTextRefusal, SPEED_COMMANDS, TEXT_COMMANDS } from './isoSwitch';
import { POSITION_COMMANDS } from './positionsUnread';

const shared = JSON.parse(readFileSync(fileURLToPath(new URL('../../../../tests/fixtures/iso-switch.json', import.meta.url)), 'utf8')) as {
  cases: { name: string; lines: string[]; line: number | null; code?: string }[];
  taps: { name: string; lines: string[]; line: number }[];
  speedCommands: string[];
};
const cp = cpOf('sinumerik');
const codes = sinumerik as unknown as CodeDb;
const MIXED = shared.cases[0].lines;

describe('a program that switches to the ISO dialect (G291)', () => {
  it.each(shared.cases)('$name', ({ lines, line, code }) => {
    expect(isoSwitch(lines, cp, codes)).toEqual(line === null ? null : { code, line });
  });

  it('refuses the commands that need the positions, with the block that switches', () => {
    for (const name of POSITION_COMMANDS) expect(isoSwitchRefusal(() => MIXED, cp, codes, `bundled:${name}.py`, 'X')?.key, name).toBe('scripts.isoSwitch');
    const refusal = isoSwitchRefusal(() => MIXED, cp, codes, 'bundled:mirror.py', 'Mirror');
    expect(refusal && t(refusal.key, refusal.params)).toBe(
      'Mirror did not run: G291 in line 3 switches this program to the ISO dialect, and gEdit reads its positions in the Siemens language only',
    );
  });

  it.each(shared.taps)('refuses Scale Spindle Speeds on a tap of the ISO part: $name', ({ lines, line }) => {
    expect(SPEED_COMMANDS).toEqual(shared.speedCommands);
    const refusal = isoSwitchRefusal(() => lines, cp, codes, 'bundled:scale_speed.py', 'Scale Spindle Speeds');
    expect(refusal && t(refusal.key, refusal.params)).toBe(
      `Scale Spindle Speeds did not run: G291 in line ${line} switches this program to the ISO dialect, and gEdit reads its speeds in the Siemens language only`,
    );
    expect(isoSwitchRefusal(() => lines.filter((text) => !text.includes('G291')), cp, codes, 'bundled:scale_speed.py', 'X')).toBeNull();
  });

  it('counts only the blocks from a line on when it is asked to', () => {
    // MIXED: the switch in line 3, one ISO block in line 4, back in line 5.
    expect([1, 3, 4, 5, 6].map((from) => isoSwitch(MIXED, cp, codes, from)?.line ?? null)).toEqual([3, 3, 3, null, null]);
  });

  it('knows whether a line stands in the ISO part', () => {
    expect(MIXED.map((_, i) => isoModeAfter(() => MIXED.slice(0, i + 1), cp, codes)?.line ?? null)).toEqual([null, null, 3, 3, null, null]);
    const never = (): readonly string[] => {
      throw new Error('read');
    };
    expect(isoModeAfter(never, cpOf('fanuc-gcode'), fanuc as unknown as CodeDb)).toBeNull();
  });

  it('refuses the text commands that look for comments or jumps, by the lines they need', () => {
    const refusal = (id: string, startLine = 1, endLine = MIXED.length) =>
      isoTextRefusal((first, last) => MIXED.slice(first - 1, last), { startLine, endLine, lineCount: MIXED.length }, cp, codes, id, 'X');
    for (const [id, needs] of Object.entries(TEXT_COMMANDS)) {
      const jumps = needs === 'jumps';
      expect(refusal(id), id).toEqual({ key: jumps ? 'transforms.isoJumps' : 'transforms.isoComments', params: { action: 'X', code: 'G291', line: 3 } });
      expect(refusal(id, 4, 4), id).not.toBeNull();
      // The Siemens parts: a comment outside the selection does not matter, a jump may point into it.
      expect(refusal(id, 1, 3) !== null, id).toBe(jumps);
      expect(refusal(id, 5, 6) !== null, id).toBe(jumps);
    }
    for (const id of ['insert-spaces', 'remove-spaces', 'remove-empty-lines', 'block-skip-add', 'block-skip-remove']) expect(refusal(id), id).toBeNull();
  });

  it('lets the other commands, scripts of the user and the other controls run, and does not read their lines', () => {
    const never = (): readonly string[] => {
      throw new Error('read');
    };
    expect(isoSwitchRefusal(never, cp, codes, 'bundled:tool_list.py', 'Tool list')).toBeNull();
    expect(isoSwitchRefusal(never, cp, codes, 'user:mirror.py', 'Mine')).toBeNull();
    expect(isoSwitchRefusal(never, cpOf('fanuc-gcode'), fanuc as unknown as CodeDb, 'bundled:mirror.py', 'Mirror')).toBeNull();
  });
});
