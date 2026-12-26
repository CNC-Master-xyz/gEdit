import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import type { CodeDb } from '$lib/core/codes/types';
import fanuc from '$lib/data/codes/fanuc.json';
import sinumerik from '$lib/data/codes/sinumerik.json';
import { t } from '$lib/i18n';
import { cpOf } from '../../../../tests/unit/helpers/profiles';
import { isoSwitch, isoSwitchRefusal } from './isoSwitch';
import { POSITION_COMMANDS } from './positionsUnread';

const shared = JSON.parse(readFileSync(fileURLToPath(new URL('../../../../tests/fixtures/iso-switch.json', import.meta.url)), 'utf8')) as {
  cases: { name: string; lines: string[]; line: number | null; code?: string }[];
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

  it('lets the other commands, scripts of the user and the other controls run, and does not read their lines', () => {
    const never = (): readonly string[] => {
      throw new Error('read');
    };
    expect(isoSwitchRefusal(never, cp, codes, 'bundled:tool_list.py', 'Tool list')).toBeNull();
    expect(isoSwitchRefusal(never, cp, codes, 'user:mirror.py', 'Mine')).toBeNull();
    expect(isoSwitchRefusal(never, cpOf('fanuc-gcode'), fanuc as unknown as CodeDb, 'bundled:mirror.py', 'Mirror')).toBeNull();
  });
});
