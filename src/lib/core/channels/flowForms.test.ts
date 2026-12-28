// 5c-11: the jump and loop forms Check Wait Codes did not read. Each program goes the way
// `channels.check` takes it: the marks, the flow and the program ends of every channel's file.

import { describe, expect, it } from 'vitest';
import { cpOf, profileOf } from '../../../../tests/unit/helpers/profiles';
import { computeFlow, computeJumpLines } from '$lib/app/outlineService';
import { t } from '$lib/i18n';
import { checkSyncMarks } from './check';
import { mayDecideJumps } from './jumpCache';
import { findMarks, sectionOwners } from './marks';
import { programEnd } from './programEnd';
import { findSections } from './resolve';
import type { ChannelFlow, ChannelParams, SyncHit } from './types';

function presetOf(profile: string, id: string): ChannelParams {
  const found = profileOf(profile).machineParams?.channels?.presets.find((p) => p.id === id);
  if (!found) throw new Error(`${profile}: no preset ${id}`);
  return found.value;
}

function check(profile: string, preset: string, files: Record<string, string[]>) {
  const cp = cpOf(profile);
  const p = presetOf(profile, preset);
  const per: Record<string, SyncHit[]> = {};
  const flow: Record<string, ChannelFlow> = {};
  for (const [ch, lines] of Object.entries(files)) {
    per[ch] = findMarks(lines, cp, p, { channelOf: () => ch }).marks;
    flow[ch] = computeFlow(lines, cp, () => ch)[ch];
  }
  const ends = Object.fromEntries(Object.entries(files).map(([ch, lines]) => [ch, programEnd(lines, cp)]));
  return checkSyncMarks(per, p, { flow, ends });
}
const siemens = (one: string[], two: string[]) => check('sinumerik', 'sinumerik-2channel', { '1': one, '2': two }).map((f) => f.kind);
const fanuc = (one: string[], two: string[]) => check('fanuc-lathe', 'fanuc-2path', { '1': one, '2': two });
const flowOf = (lines: string[], profile: string) => computeFlow(lines, cpOf(profile), () => 'a').a;
const W = (n: number) => `WAITM(${n},1,2)`;

describe('Sinumerik GOTOS', () => {
  it('is opaque on its own line, with and without a condition', () => {
    expect(flowOf([W(1), 'GOTOS', 'M30'], 'sinumerik')).toEqual({ jumps: [], loops: [], opaque: [2] });
    expect(flowOf([W(1), 'N20 IF R1==1 GOTOS ; NEXT PART', 'M30'], 'sinumerik')).toEqual({ jumps: [], loops: [], opaque: [2] });
    expect(flowOf([W(1), 'MSG("GOTOS")', '; GOTOS', 'M30'], 'sinumerik')).toEqual({ jumps: [], loops: [], opaque: [] });
  });
  it('does not judge the order across it, and judges the pairs in front of it', () => {
    expect(siemens([W(1), 'GOTOS', W(2), 'M30'], [W(2), W(1), 'M30'])).toEqual(['order-not-checked']);
    expect(siemens([W(1), W(2), 'GOTOS', 'M30'], [W(2), W(1), 'M30'])).toEqual(['out-of-order']);
    expect(siemens([W(1), W(1), 'GOTOS', 'M30'], [W(1), 'M30'])).toEqual(['count-mismatch']);
  });
});

describe('Sinumerik GOTOC', () => {
  it('does nothing when its target is not in the program', () => {
    expect(flowOf(['GOTOC L9', W(1)], 'sinumerik')).toEqual({ jumps: [], loops: [], opaque: [] });
    expect(flowOf(['GOTOC N900', W(1)], 'sinumerik')).toEqual({ jumps: [], loops: [], opaque: [] });
    expect(siemens([W(1), 'GOTOC L9', W(2)], [W(2), W(1)])).toEqual(['out-of-order']);
  });
  it('stays opaque when the name is a variable of the program or the target is computed', () => {
    expect(flowOf(['DEF STRING[8] DEST', 'GOTOC DEST', 'L1: X1'], 'sinumerik').opaque).toEqual([2]);
    expect(flowOf(['DEST="L1"', 'GOTOC DEST', 'L1: X1'], 'sinumerik').opaque).toEqual([2]);
    expect(flowOf(['GOTOC "N"<<R10', 'L1: X1'], 'sinumerik').opaque).toEqual([1]);
    // `GOTOF` without its target is an alarm, not a line that does nothing.
    expect(flowOf(['GOTOF L9', 'X1'], 'sinumerik').opaque).toEqual([1]);
  });
});

describe('Sinumerik CALL BLOCK without a program name', () => {
  const call = 'CALL BLOCK FROM1 TO TO1';
  const def = 'DEF STRING[10] FROM1="LA", TO1="LB"';
  it('names the part, through the string variables or by the labels themselves', () => {
    expect(flowOf([def, 'LA: X1', 'LB: X2', call], 'sinumerik').parts).toEqual([{ line: 4, start: 2, end: 3 }]);
    expect(flowOf(['LA: X1', 'LB: X2', 'CALL BLOCK LA TO LB'], 'sinumerik').parts).toEqual([{ line: 3, start: 1, end: 2 }]);
  });
  it('does not name it where a text is not one label', () => {
    for (const lines of [
      ['DEF STRING[10] FROM1, TO1', 'LA: X1', 'LB: X2', call],
      [def, 'FROM1="LB"', 'LA: X1', 'LB: X2', call],
      ['FROM1="L"<<R1', 'TO1="LB"', 'LA: X1', 'LB: X2', call],
      [def, 'LA: X1', 'LA: X3', 'LB: X2', call],
      ['LB: X1', 'LA: X2', 'CALL BLOCK LA TO LB'],
    ])
      expect(flowOf(lines, 'sinumerik').parts, lines.join(' | ')).toEqual([{ line: lines.length }]);
  });
  it('leaves a call with a program name alone', () => {
    expect(flowOf(['CALL "TOOLS" BLOCK LA TO LB', 'X1'], 'sinumerik').parts).toBeUndefined();
  });
  it('is opaque only where the part holds a wait', () => {
    // The part holds no wait: the pairs around the call are judged.
    expect(siemens(['LA: X1', 'LB: X2', W(1), 'CALL BLOCK LA TO LB', W(2)], [W(2), W(1)])).toEqual(['out-of-order']);
    // It holds WAITM(1): the call runs it again, so neither its count nor the order across the call is judged.
    expect(siemens(['LA: X1', W(1), 'LB: X2', 'CALL BLOCK LA TO LB', W(2)], [W(1), W(1), W(2)])).toEqual(['count-not-checked']);
    expect(siemens(['LA: X1', W(1), 'LB: X2', 'CALL BLOCK LA TO LB', W(2)], [W(2), W(1)])).toEqual(['order-not-checked']);
    // The text does not say which part: it may be any.
    expect(siemens(['LA: X1', W(1), 'LB: X2', 'CALL BLOCK LA TO LX', W(2)], [W(1), W(1), W(2)])).toEqual(['count-not-checked']);
  });
});

describe('Fanuc 0i-F Plus LGOTO[NAME] and LBL[NAME]', () => {
  it('is read like GOTO', () => {
    expect(flowOf(['N1 LGOTO[BBB]', 'M902', 'N22 LBL[BBB] G90 G0 X50.'], 'fanuc-lathe')).toEqual({ jumps: [{ line: 1, target: 3 }], loops: [], opaque: [] });
    expect(flowOf(['LBL[A_1] M901', 'M902', 'LGOTO[A_1]'], 'fanuc-lathe')).toEqual({ jumps: [], loops: [], opaque: [1, 3] });
    // A condition opens no block of its own, two targets and a name that is none are not followed.
    expect(flowOf(['IF[#1EQ1]LGOTO[B]', 'M902', 'LBL[B] X1', 'GOTO 30', 'M903', 'N30 X2'], 'fanuc-lathe')).toEqual({ jumps: [{ line: 4, target: 6 }], loops: [], opaque: [3] });
    expect(flowOf(['LGOTO[B]', 'LBL[B]', 'LBL[B]'], 'fanuc-lathe')).toEqual({ jumps: [], loops: [], opaque: [2, 3] });
    expect(flowOf(['LGOTO[#1]', 'LBL[B]'], 'fanuc-lathe').opaque).toEqual([1]);
  });
  it('does not answer with a wait the jump passes over', () => {
    const f = fanuc(['LGOTO[E]', 'M901 P3', 'LBL[E] X1', 'M30'], ['M901 P3', 'M30']);
    expect(f.map((x) => [x.kind, x.channel])).toEqual([['missing', '2']]);
  });
});

describe('Okuma WHILE … DO m and DO m (OSP-P300, user macro 3)', () => {
  it('are loop lines, never counted', () => {
    expect(flowOf(['V1=1', 'WHILE [V1 LE 3] DO 1', 'P10', 'V1=V1+1', 'END 1'], 'okuma-osp')).toEqual({ jumps: [], loops: [], opaque: [2, 5] });
    expect(flowOf(['DO 1', 'P10', 'END 1'], 'okuma-osp')).toEqual({ jumps: [], loops: [], opaque: [1, 3] });
    expect(flowOf(['DO1', 'P10', 'END1'], 'okuma-osp')).toEqual({ jumps: [], loops: [], opaque: [1, 3] });
    expect(flowOf(['N5 WHILE[V1 LE 3]DO1', 'P10', 'N7 END1'], 'okuma-osp').opaque).toEqual([1, 3]);
    // A variable with such a name, and the words in a comment, are none.
    expect(flowOf(['DO1=5', 'DO=5', 'P10', 'X=DO', '(DO 1)'], 'okuma-osp').opaque).toEqual([]);
  });
  it('THEN opens no block, and a jump over a loop is not followed', () => {
    expect(flowOf(['IF [V1 EQ 1] THEN V2=3', 'GOTO N100', 'P10', 'N100 X1'], 'okuma-osp').jumps).toEqual([{ line: 2, target: 4 }]);
    expect(flowOf(['GOTO N100', 'WHILE [V1 LE 3] DO 1', 'P10', 'END 1', 'N100 X1'], 'okuma-osp').jumps).toEqual([]);
  });
  it('an M100 inside one is not counted', () => {
    const cp = cpOf('okuma-osp');
    const p = presetOf('okuma-osp', 'okuma-2turret');
    const lines = ['G13', 'WHILE [V1 LE 2] DO 1', 'M100', 'V1=V1+1', 'END 1', 'G14', 'M100', 'M100', 'M02'];
    // `sectionOwners` reads forward only: one for each reader.
    const owners = () => sectionOwners(findSections(lines, cp, p).sections);
    const per: Record<string, SyncHit[]> = {};
    for (const m of findMarks(lines, cp, p, { channelOf: owners() }).marks) (per[m.channel] ??= []).push(m);
    expect(checkSyncMarks(per, p, { flow: computeFlow(lines, cp, owners()) }).map((f) => f.kind)).toEqual(['count-not-checked']);
  });
});

describe('the channel view and the cache know the same lines', () => {
  it('computeJumpLines holds them, mayDecideJumps asks for them', () => {
    const jl = (lines: string[], profile: string) => computeJumpLines(lines, cpOf(profile), () => 'a').a ?? [];
    expect(jl([W(1), 'GOTOS'], 'sinumerik')).toEqual([2]);
    expect(jl(['LA: X1', 'LB: X2', 'CALL BLOCK LA TO LB'], 'sinumerik')).toEqual([3]);
    expect(jl(['LGOTO[B]', 'X1', 'LBL[B] X2'], 'fanuc-lathe')).toEqual([3]);
    expect(jl(['DO1', 'P10', 'END 1'], 'okuma-osp')).toEqual([1, 3]);
    for (const [profile, line] of [['sinumerik', 'GOTOS'], ['sinumerik', 'CALL BLOCK LA TO LB'], ['fanuc-lathe', 'LGOTO[B]'], ['fanuc-lathe', 'LBL[B] X2'], ['okuma-osp', 'DO1'], ['okuma-osp', 'WHILE [V1 LE 3] DO 1']])
      expect(mayDecideJumps(line, cpOf(profile)), line).toBe(true);
    expect(mayDecideJumps('X1 M8', cpOf('fanuc-lathe'))).toBe(false);
  });
});

describe('programEnd: M99 without P', () => {
  const end = (...lines: string[]) => programEnd(lines, cpOf('fanuc-lathe'));
  it('reads how the first program of the file ends', () => {
    expect(end('%', 'O1', 'X1', 'M99', '%')).toEqual({ line: 4, how: 'again', code: 'M99' });
    expect(end('O1', 'X1', 'M30', 'O9001', 'X1', 'M99')).toEqual({ line: 3, how: 'ends', code: 'M30' });
    expect(end('O1', 'X1', '/M99', 'M02')).toEqual({ line: 3, how: 'againUnlessSkipped', code: 'M99' });
  });
  it('says nothing where the text does not', () => {
    for (const lines of [
      ['O1', 'X1'],
      ['O1', 'X1', 'M99 P10'],
      ['O1', 'IF[#1LT5]THEN M99', 'M30'],
      ['O1', 'IF[#1LT5]THEN', 'M99', 'ENDIF', 'M30'],
      ['O1', 'IF[#1GE5]GOTO90', 'M99', 'N90 M30'],
      ['O1', 'X1', '/M30', 'M99'],
      ['O1', 'X1', '/M99'],
      ['O9001', 'X1', 'M99', 'O1', 'X1', 'M30'],
      ['O1', 'N10 X1', 'GOTO 10', 'M30'],
      ['O1', 'G65 P9010 M99'],
    ])
      expect(end(...lines), lines.join(' | ')).toBeNull();
    // Another control: M99 is no jump back there.
    expect(programEnd(['X1', 'M30'], cpOf('sinumerik'))).toBeNull();
  });
});

describe('one path starts again, the other one ends', () => {
  const body = ['O1', 'M901 P3', 'X1'];
  it('is one warning, at the M99', () => {
    const f = fanuc([...body, 'M99'], [...body, 'M30']);
    expect(f).toHaveLength(1);
    expect(f[0]).toMatchObject({ kind: 'repeats-alone', channel: '1', other: '2', line: 4, otherLine: 4, mark: 'M901', severity: 'warning' });
    expect(t(f[0].message.key, f[0].message.params)).toBe(
      'Warning: Path 1 starts again from the top with M99 (line 4), but Path 2 ends with M30 (line 4). In its second pass Path 1 waits at M901 for Path 2, which no longer runs. Check whether both programs are meant to end like this.',
    );
    const slash = fanuc([...body, 'M30'], [...body, '/M99', 'M30']);
    expect(slash.map((x) => [x.kind, x.channel, x.line, x.message.key])).toEqual([['repeats-alone', '2', 4, 'channels.findings.repeatsAloneSkip']]);
  });
  it('is silent when both start again, both end, neither waits, or one end is not known', () => {
    for (const [one, two] of [
      [[...body, 'M99'], [...body, 'M99']],
      [[...body, '/M99', 'M30'], [...body, 'M99']],
      [[...body, 'M30'], [...body, 'M02']],
      [['O1', 'X1', 'M99'], ['O1', 'X1', 'M30']],
      [[...body, 'M99'], [...body, 'IF[#1LT5]THEN M99', 'M30']],
    ])
      expect(fanuc(one, two), JSON.stringify([one, two])).toEqual([]);
  });
});
