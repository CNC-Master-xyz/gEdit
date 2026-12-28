// 5c-12: two waits that meet, one of them on a block-skip line.

import { describe, expect, it } from 'vitest';
import { cpOf, profileOf } from '../../../../tests/unit/helpers/profiles';
import { computeFlow } from '$lib/app/outlineService';
import { t } from '$lib/i18n';
import { checkSyncMarks } from './check';
import { findMarks, sectionOwners } from './marks';
import { findSections } from './resolve';
import type { ChannelFlow, ChannelParams, SyncFinding, SyncHit } from './types';

function presetOf(profile: string, id: string): ChannelParams {
  const found = profileOf(profile).machineParams?.channels?.presets.find((p) => p.id === id);
  if (!found) throw new Error(`${profile}: no preset ${id}`);
  return found.value;
}

function files(profile: string, p: ChannelParams, programs: string[][]): SyncFinding[] {
  const cp = cpOf(profile);
  const per: Record<string, SyncHit[]> = {};
  const flow: Record<string, ChannelFlow> = {};
  programs.forEach((lines, i) => {
    const ch = String(i + 1);
    per[ch] = findMarks(lines, cp, p, { channelOf: () => ch }).marks;
    flow[ch] = computeFlow(lines, cp, () => ch)[ch];
  });
  return checkSyncMarks(per, p, { flow });
}
const fanuc = (...programs: string[][]) => files('fanuc-lathe', presetOf('fanuc-lathe', 'fanuc-2path'), programs);
const siemens = (...programs: string[][]) => files('sinumerik', presetOf('sinumerik', 'sinumerik-2channel'), programs);
/** Both turrets in one Okuma program: `G13 …`, `G14 …`. */
function okuma(lines: string[]): SyncFinding[] {
  const cp = cpOf('okuma-osp');
  const p = presetOf('okuma-osp', 'okuma-2turret');
  // `sectionOwners` reads forward only: one for each reader.
  const owners = () => sectionOwners(findSections(lines, cp, p).sections);
  const per: Record<string, SyncHit[]> = {};
  for (const m of findMarks(lines, cp, p, { channelOf: owners() }).marks) (per[m.channel] ??= []).push(m);
  return checkSyncMarks(per, p, { flow: computeFlow(lines, cp, owners()) });
}
const kinds = (f: SyncFinding[]) => f.map((x) => x.kind);
const text = (f: SyncFinding) => t(f.message.key, f.message.params);

describe('the block skip of a mark', () => {
  const levels = (profile: string, preset: string, line: string) => findMarks([line], cpOf(profile), presetOf(profile, preset), { channelOf: () => '1' }).marks[0].skip;
  it('is kept with the hit, a bare / as the plain level of the dialect', () => {
    expect(levels('fanuc-lathe', 'fanuc-2path', 'M901 P3')).toBeUndefined();
    expect(levels('fanuc-lathe', 'fanuc-2path', 'M901 P3 (A/B)')).toBeUndefined();
    expect(levels('fanuc-lathe', 'fanuc-2path', '/M901 P3')).toEqual(['1']);
    expect(levels('fanuc-lathe', 'fanuc-2path', '/1 M901 P3')).toEqual(['1']);
    expect(levels('fanuc-lathe', 'fanuc-2path', '/3/2 M901 P3')).toEqual(['2', '3']);
    expect(levels('sinumerik', 'sinumerik-2channel', '/WAITM(1,1,2)')).toEqual(['0']);
    expect(levels('okuma-osp', 'okuma-2turret', '/M100')).toEqual(['/']);
  });
});

describe('Fanuc', () => {
  const w = (n: number, skip = '') => `${skip}M90${n} P3`;
  it('one side with / is one warning, at the line with the /', () => {
    const f = fanuc([w(1), w(2, '/'), w(3)], ['X1', w(1), w(2), w(3)]);
    expect(f).toHaveLength(1);
    expect(f[0]).toMatchObject({ kind: 'skipped-on-one-side', severity: 'warning', channel: '1', line: 2, other: '2', otherLine: 3, mark: 'M902', ruleId: 'wait' });
    expect(text(f[0])).toBe(
      'Warning: M902 in Path 1 (line 2) stands on a block-skip line (/), in Path 2 (line 3) it does not. With block skip on, the wait in Path 2 has no answer: that side stops there, and when Path 1 comes to another wait code, the control stops with an alarm. Write the / in both or in none.',
    );
    expect(fanuc([w(2)], [w(2, '/')])[0]).toMatchObject({ channel: '2', other: '1' });
  });
  it('two levels are one warning, the same level is none', () => {
    const f = fanuc([w(1, '/2 ')], [w(1, '/3 ')]);
    expect(f.map(text)).toEqual([
      'Warning: M901 stands on a block-skip line in Path 1 (/2, line 1) and in Path 2 (/3, line 1), but with different levels. When only one of the two is switched on, one side misses this wait. Write the same level in both.',
    ]);
    expect(fanuc([w(1, '/')], [w(1, '/1 ')])).toEqual([]);
    expect(kinds(fanuc([w(1, '/2 /3 ')], [w(1, '/3 /2 ')]))).not.toContain('skipped-on-one-side');
  });
  it('is silent where the partner is missing, the count differs or the P words differ', () => {
    expect(kinds(fanuc([w(1, '/'), w(2)], [w(2)]))).toEqual(['missing']);
    expect(kinds(fanuc([w(1, '/'), w(1)], [w(1)]))).toEqual(['count-mismatch']);
    expect(kinds(fanuc(['/M901 P3'], ['M901']))).toEqual(['partners-differ']);
  });
  it('is silent for a wait a jump passes over, and inside a loop the text does not count', () => {
    expect(kinds(fanuc(['GOTO 10', w(1, '/'), 'N10 X1'], ['X1']))).toEqual([]);
    expect(kinds(fanuc(['N10 X1', w(1, '/'), 'IF[#1LT3]GOTO 10'], [w(1)]))).toEqual([]);
  });
  it('the pairs are judged as before', () => {
    expect(kinds(fanuc([w(1, '/'), w(2)], [w(2), w(1)])).sort()).toEqual(['out-of-order', 'skipped-on-one-side']);
  });
  it('three paths are one row for the ones without the /', () => {
    const p: ChannelParams = { ...presetOf('fanuc-lathe', 'fanuc-2path') };
    p.list = ['1', '2', '3'].map((id) => ({ id, name: `Path ${id}` }));
    p.syncMarks = p.syncMarks!.map((r) => ({ ...r, partners: { kind: 'all' as const }, samePartners: false }));
    const f = files('fanuc-lathe', p, [[w(1)], ['X1', w(1, '/')], ['X1', 'X2', w(1)]]);
    expect(f).toHaveLength(1);
    expect(f[0]).toMatchObject({ channel: '2', line: 2, other: '1', otherLine: 1 });
    expect(text(f[0])).toContain('M901 in Path 2 (line 2) stands on a block-skip line (/), in Path 1, Path 3 (line 1, 3) it does not.');
  });
});

describe('Sinumerik', () => {
  it('WAITM: the other channel does not go on', () => {
    const f = siemens(['/WAITM(1,1,2)', 'WAITM(2,1,2)'], ['WAITM(1,1,2)', 'WAITM(2,1,2)']);
    expect(kinds(f)).toEqual(['skipped-on-one-side']);
    expect(text(f[0])).toContain('With block skip on, the wait in Channel 2 has no answer, and that side does not go on.');
  });
  it('a counted loop is one row', () => {
    expect(kinds(siemens(['FOR R1=1 TO 3', '/WAITM(1,1,2)', 'ENDFOR'], ['FOR R1=1 TO 3', 'WAITM(1,1,2)', 'ENDFOR']))).toEqual(['skipped-on-one-side']);
  });
  it('SETM and WAITE stay silent', () => {
    expect(siemens(['/WAITM(1,1,2)'], ['SETM(1)'])).toEqual([]);
    expect(siemens(['/WAITE(2)'], ['X1', 'M30'])).toEqual([]);
  });
});

describe('Okuma', () => {
  it('M100: the later waits shift', () => {
    const f = okuma(['G13', '/M100', 'X1', 'M100', 'G14', 'M100', 'M100', 'M02']);
    expect(kinds(f)).toEqual(['skipped-on-one-side']);
    expect(f[0]).toMatchObject({ line: 2, otherLine: 6 });
    expect(text(f[0])).toContain('With block skip on, Turret A has one M100 less, so from here on the two sides wait at the wrong places.');
  });
  it('a P code: the turret does not wait there', () => {
    const f = okuma(['G13', '/P10', 'P20', 'G14', 'P10', 'P20', 'M02']);
    expect(kinds(f)).toEqual(['skipped-on-one-side']);
    expect(text(f[0])).toContain('P10 in Turret A (line 2) stands on a block-skip line (/), in Turret B (line 5) it does not. With block skip on, the P10 in Turret B does not wait for Turret A.');
  });
  it('silent with the / on both sides, and for a number only one side has', () => {
    expect(okuma(['G13', '/P10', '/M100', 'G14', '/P10', '/M100', 'M02'])).toEqual([]);
    expect(kinds(okuma(['G13', '/P10', 'P20', 'G14', 'P20', 'M02']))).toEqual([]);
  });
});
