// 5d-53: on a machine whose section lines take no block number (Citizen `$1`, `$2`), Renumber writes none on
// them, so the channel sections are still found. The patterns are the ones the guide gives (dialects.md).

import { describe, expect, it } from 'vitest';
import { resolveDocument } from '$lib/core/channels/marks';
import type { ChannelParams } from '$lib/core/channels/types';
import { effectiveMachine, noMachine } from '$lib/core/machines/effective';
import type { MachineConfig } from '$lib/core/machines/types';
import { t } from '$lib/i18n';
import { cpOf, profileOf } from '../../../../tests/unit/helpers/profiles';
import { renumber } from './renumber';
import type { TransformContext } from './types';
import type { CodeDb } from '$lib/core/codes/types';

const CP = cpOf('fanuc-lathe');
const CHANNELS: ChannelParams = {
  layout: 'single-file',
  list: [{ id: '1', name: '$1' }, { id: '2', name: '$2' }],
  sectionStart: '^\\s*\\$(?<channel>[1-9])(?!\\d)',
  sectionEnd: '^\\s*\\$0(?!\\d)',
  syncMarks: [],
};

const PROGRAM = ['O0345', '$1', 'M03 S1=2500', 'G01 Z5. F0.05', 'M02', '%', '$2', 'G00 X10.', 'M02', '%'];

function machineOf(channels: Partial<ChannelParams>) {
  const m: MachineConfig = { id: 'citizen', name: 'Citizen', profile: 'fanuc-lathe', params: { channels: { ...CHANNELS, ...channels } } };
  return effectiveMachine(profileOf('fanuc-lathe'), m, 'document', {});
}

function run(lines: string[], channels: Partial<ChannelParams> | null, scope?: { start: number; end: number }) {
  const slice = scope ? lines.slice(scope.start - 1, scope.end) : lines;
  const ctx: TransformContext = {
    cp: CP,
    codes: { dialect: 'fanuc', codes: [] } as unknown as CodeDb,
    machine: channels === null ? noMachine(CP.profile) : machineOf(channels),
    options: {},
    firstLine: scope?.start ?? 1,
    document: lines,
  };
  return renumber.run(slice, ctx);
}

const groups = (lines: string[]) => resolveDocument('345.PRG', lines, CP, CHANNELS).sections.map((s) => [s.channel.id, s.ranges[0].startLine]);
const rows = (r: ReturnType<typeof run>) => r.skipped.map((row) => [row.line, row.message, row.severity]);

describe('Renumber with section lines that take no block number (5d-53)', () => {
  it('keeps $1 and $2 as written, goes on numbering behind them, and both groups are still found', () => {
    const result = run(PROGRAM, { sectionLinesUnnumbered: true });
    expect(result.lines).toEqual(['O0345', '$1', 'N10 M03 S1=2500', 'N20 G01 Z5. F0.05', 'N30 M02', '%', '$2', 'N40 G00 X10.', 'N50 M02', '%']);
    expect(groups(result.lines)).toEqual([['1', 2], ['2', 7]]);
    const why = t('ncNumbering.renumber.skippedSectionLine');
    expect(rows(result).filter((row) => row[1] === why)).toEqual([[2, why, 'info'], [7, why, 'info']]);
    expect(result.summary).toEqual({ key: 'ncNumbering.renumber.summarySkipped', params: { count: 5, skipped: 5 } });
  });

  it('with the setting off, or without a machine, numbers them as before', () => {
    for (const channels of [{}, { sectionLinesUnnumbered: false }, null]) {
      const result = run(PROGRAM, channels);
      expect(result.lines[1]).toBe('N10 $1');
      expect(result.lines[6]).toBe('N50 $2');
      expect(groups(result.lines)).toEqual([]);
    }
  });

  it('holds for a selection as well', () => {
    const result = run(PROGRAM, { sectionLinesUnnumbered: true }, { start: 7, end: 9 });
    expect(result.lines).toEqual(['$2', 'N10 G00 X10.', 'N20 M02']);
  });

  it('a section end line takes none either', () => {
    const lines = ['$1', 'G0 X1', '$0', 'G0 X2'];
    expect(run(lines, { sectionLinesUnnumbered: true }).lines).toEqual(['$1', 'N10 G0 X1', '$0', 'N20 G0 X2']);
  });

  it('leaves a number that is already there, and says that it hides the section', () => {
    const lines = ['N5 G0 X0', 'N10 $1', 'G0 X1', 'N70 $2 (BACK)', 'G0 X2'];
    const result = run(lines, { sectionLinesUnnumbered: true });
    expect(result.lines).toEqual(['N10 G0 X0', 'N10 $1', 'N20 G0 X1', 'N70 $2 (BACK)', 'N30 G0 X2']);
    const why = t('ncNumbering.renumber.skippedSectionHidden');
    expect(rows(result).filter((row) => row[1] === why)).toEqual([[2, why, 'warning'], [4, why, 'warning']]);
  });

  it('keeps a number the pattern reads through, without calling the section hidden', () => {
    const result = run(['N7 G13', 'G0 X1'], { sectionStart: '(?<![A-Z0-9.])(?<channel>G1[34])(?![\\d.])', sectionLinesUnnumbered: true });
    expect(result.lines).toEqual(['N7 G13', 'N10 G0 X1']);
    expect(rows(result)).toEqual([[1, t('ncNumbering.renumber.skippedSectionNumbered'), 'info']]);
  });

  it('reads the patterns as the resolver does: not inside a comment or a string', () => {
    const lines = ['(G13)', 'G0 X1 (G13)'];
    const result = run(lines, { sectionStart: '(?<channel>G13)', sectionLinesUnnumbered: true });
    expect(result.lines[1]).toBe('N10 G0 X1 (G13)');
  });

  it('asks only about the section patterns, and runs none that the validator refuses', () => {
    const on = { sectionLinesUnnumbered: true };
    expect(machineOf(on).unnumberedSections).toEqual({ sectionStart: CHANNELS.sectionStart, sectionEnd: CHANNELS.sectionEnd });
    expect(machineOf({}).unnumberedSections).toBeUndefined();
    // A wait code with a typo breaks the block, not this: no numbers come back onto the section lines.
    expect(machineOf({ ...on, syncMarks: [{ id: 'w', label: 'w', match: { kind: 'codes', codes: 'M2O0' }, partners: { kind: 'all' } }] }).unnumberedSections).toBeDefined();
    expect(machineOf({ ...on, sectionStart: '(a+)+$' }).unnumberedSections).toBeUndefined();
    expect(machineOf({ ...on, layout: 'multi-file' }).unnumberedSections).toBeUndefined();
  });
});
