// 5d-49: a wait that another rule answers (`SyncRule.answeredBy`), read with the Fagor preset as it
// ships. The programs are written for gEdit. The facts: docs/planning/syntax/syntax-fagor.md, 5.6
// (CNC 8065 programming manual, Ref. 1309, p. 348-350; CNC 8070 error manual, Ref. 0804, p. 56-57).

import { describe, expect, it } from 'vitest';
import { cpOf, profileOf } from '../../../../tests/unit/helpers/profiles';
import { computeFlow, computeJumpLines } from '$lib/app/outlineService';
import { checkSyncMarks } from './check';
import { findMarks } from './marks';
import { alignPanes, type MarkReason } from './panes';
import type { ChannelParams, SyncFinding, SyncHit } from './types';

const cp = cpOf('fagor-8065');
const preset = profileOf('fagor-8065').machineParams!.channels!.presets.find((p) => p.id === 'fagor-8065-2channel')!.value;
/** The preset with a third channel, as a user adds it by hand. */
const three: ChannelParams = { ...preset, list: [...preset.list, { id: '3', name: 'Channel 3' }] };

type Program = Record<string, string[]>;
const marksOf = (program: Program, p: ChannelParams): Record<string, SyncHit[]> =>
  Object.fromEntries(Object.entries(program).map(([channel, lines]) => [channel, findMarks(lines, cp, p, { channelOf: () => channel }).marks]));

/** Check Wait Codes on one program per channel, with the jumps and loops followed as the app does it. */
function check(program: Program, p: ChannelParams = preset): SyncFinding[] {
  const flow = Object.fromEntries(Object.entries(program).map(([channel, lines]) => [channel, computeFlow(lines, cp, () => channel)[channel]]));
  return checkSyncMarks(marksOf(program, p), p, { flow });
}
const brief = (program: Program, p?: ChannelParams) => check(program, p).map((f) => [f.kind, f.channel, f.line]);

/** The channel view: per channel the state and the reason of each blocking wait, and the lines lined up. */
function view(program: Program, p: ChannelParams = preset): { waits: [string, number, string, MarkReason | null][]; rows: number[][] } {
  const hits = marksOf(program, p);
  const panes = Object.keys(program).map((id) => ({ channel: { id, name: `Channel ${id}`, index: p.list.findIndex((c) => c.id === id) }, lineCount: program[id].length, marks: hits[id] }));
  const jumpLines = Object.fromEntries(Object.entries(program).map(([id, lines]) => [id, computeJumpLines(lines, cp, () => id)[id] ?? []]));
  const a = alignPanes(panes, p.syncMarks, { declared: p.list.map((c) => c.id), jumpLines });
  return {
    waits: panes.flatMap((pane, i) => pane.marks.flatMap((hit, j): [string, number, string, MarkReason | null][] => (hit.blocking ? [[pane.channel.id, hit.line, a.states[i][j], a.reasons[i][j]]] : []))),
    rows: a.groups.map((g) => g.marks.map((m) => m.line)),
  };
}

describe('the marks of the Fagor preset', () => {
  const read = (line: string) => findMarks([line], cp, preset, { channelOf: () => '1' }).marks.map((m) => [m.ruleId, m.mark, m.partners.join(' '), m.blocking]);

  it('reads the four statements, with blanks, a block number and a comment', () => {
    expect(read('#MEET [7,1,2]')).toEqual([['meet', '7', '1 2', true]]);
    expect(read('N10 #MEET [ 7 , 2 ] ; #SIGNAL [3]')).toEqual([['meet', '7', '2', true]]);
    expect(read('N20 #WAIT [100,2] (WAIT FOR THE PART)')).toEqual([['wait', '100', '2', true]]);
    expect(read('#SIGNAL [1,2]')).toEqual([['signal', '1', '1 2', false], ['signal', '2', '1 2', false]]);
    expect(read('#CLEAR [4,5]')).toEqual([['clear', '4', '1 2', false], ['clear', '5', '1 2', false]]);
    expect(read('N5 #CLEAR')).toEqual([['clear-all', '', '1 2', false]]);
    expect(read('#MEET [V.E.M[2],2]')).toEqual([['meet', 'V.E.M[2]', '2', true]]);
    expect(read('#WAIT [7]')).toEqual([['wait', '7', '', true]]);
  });

  it('takes no other statement and no comment for a wait', () => {
    for (const line of ['#WAIT FOR [V.P.READY==1]', '(#WAIT [7,2])', '#MSG ["#MEET [7,1,2]"]']) expect(read(line), line).toEqual([]);
  });
});

describe('a wait that another rule answers', () => {
  it('is answered by the signal of the channel it names', () => {
    const program = { '1': ['G0 X0', '#WAIT [7,2]'], '2': ['#SIGNAL [7]'] };
    expect(brief(program)).toEqual([]);
    expect(view(program)).toEqual({ waits: [['1', 2, 'none', { kind: 'answered', channels: ['2'] }]], rows: [] });
  });

  it('is missing without it, and the message names the signal', () => {
    const program = { '1': ['#WAIT [7,2]'], '2': ['#SIGNAL [8]'] };
    const findings = check(program);
    expect(findings.map((f) => [f.kind, f.channel, f.other, f.line])).toEqual([['missing', '1', '2', 1]]);
    expect(findings[0].message).toEqual({ key: 'channels.findings.missingAnswer', params: { mark: '7', channel: 'Channel 1', other: 'Channel 2', answer: '#SIGNAL' } });
    expect(view(program).waits).toEqual([['1', 1, 'unmatched', { kind: 'missing', channels: ['2'] }]]);
  });

  it('is not answered by a signal of its own channel', () => {
    const program = { '1': ['#SIGNAL [7]', '#WAIT [7,2]'], '2': ['G0 X0'] };
    expect(brief(program)).toEqual([['missing', '1', 2]]);
    expect(view(program).waits).toEqual([['1', 2, 'unmatched', { kind: 'missing', channels: ['2'] }]]);
  });

  it('never meets another wait: two that name each other both miss their signal', () => {
    const program = { '1': ['#WAIT [7,2]'], '2': ['G0 X0', '#WAIT [7,1]'] };
    expect(brief(program)).toEqual([['missing', '1', 1], ['missing', '2', 2]]);
    expect(view(program)).toEqual({
      waits: [['1', 1, 'unmatched', { kind: 'missing', channels: ['2'] }], ['2', 2, 'unmatched', { kind: 'missing', channels: ['1'] }]],
      rows: [],
    });
  });

  it('with one signal for the two, only the other one is missing', () => {
    const program = { '1': ['#WAIT [7,2]'], '2': ['#SIGNAL [7]', '#WAIT [7,1]'] };
    expect(brief(program)).toEqual([['missing', '2', 2]]);
    expect(view(program).waits.map((w) => w[2])).toEqual(['none', 'unmatched']);
  });

  it('is judged for each channel it names', () => {
    expect(brief({ '1': ['#WAIT [7,2,3]'], '2': ['#SIGNAL [7]'], '3': ['G0 X0'] }, three)).toEqual([['missing', '1', 1]]);
    expect(brief({ '1': ['#WAIT [7,2,3]'], '2': ['#SIGNAL [7]'], '3': ['#SIGNAL [6,7]'] }, three)).toEqual([]);
    // A channel whose program is not open is not judged.
    expect(brief({ '1': ['#WAIT [7,2,3]'], '2': ['#SIGNAL [7]'] }, three)).toEqual([]);
  });

  it('says nothing about how often and in which order: a mark stands until it is cleared', () => {
    expect(brief({ '1': ['#WAIT [1,2]', '#WAIT [2,2]', '#WAIT [1,2]'], '2': ['#SIGNAL [2]', '#SIGNAL [1]'] })).toEqual([]);
  });

  it('that names only its own channel, or none, waits for nothing', () => {
    expect(brief({ '1': ['#WAIT [7,1]', '#WAIT [7]'], '2': ['#SIGNAL [7]'] })).toEqual([['unmatched', '1', 1], ['unmatched', '1', 2]]);
    expect(view({ '1': ['#WAIT [7,1]'], '2': ['#SIGNAL [7]'] }).waits).toEqual([['1', 1, 'unmatched', { kind: 'alone' }]]);
  });

  it('is not answered by a #CLEAR; a signal that a #CLEAR takes back is not followed', () => {
    expect(brief({ '1': ['#WAIT [7,2]'], '2': ['#CLEAR [7]', '#CLEAR'] })).toEqual([['missing', '1', 1]]);
    expect(brief({ '1': ['#WAIT [7,2]'], '2': ['#SIGNAL [7]', '#CLEAR [7]'] })).toEqual([]);
  });

  it('on a block-skip line is compared as if it runs, without a word on the other side', () => {
    expect(brief({ '1': ['/#WAIT [7,2]'], '2': ['#SIGNAL [7]'] })).toEqual([]);
  });

  it('is answered by a signal that a jump may leave out: the jumps of this control are not followed', () => {
    expect(brief({ '1': ['#WAIT [7,2]'], '2': ['$GOTO N90', '#SIGNAL [7]', 'N90:', 'M30'] })).toEqual([]);
  });
});

describe('the marks of #MEET are a set of their own', () => {
  it('a signal of the same number does not answer it', () => {
    const program = { '1': ['#MEET [7,1,2]'], '2': ['#SIGNAL [7]'] };
    expect(brief(program)).toEqual([['missing', '1', 1]]);
    expect(view(program).waits).toEqual([['1', 1, 'unmatched', { kind: 'missing', channels: ['2'] }]]);
  });

  it('nor does it stop the comparing of the meetings of that number', () => {
    expect(brief({ '1': ['#MEET [7,2]', '#MEET [7,2]'], '2': ['#SIGNAL [7]', '#MEET [7,1]'] })).toEqual([['count-mismatch', '1', 2]]);
  });

  it('a #WAIT and a #MEET of one number do not meet', () => {
    expect(brief({ '1': ['#WAIT [7,2]'], '2': ['#MEET [7,1]'] })).toEqual([['missing', '1', 1], ['missing', '2', 1]]);
  });

  it('meets with the own channel written or left out', () => {
    const program = { '1': ['#MEET [7,1,2]', '#MEET [8,2]'], '2': ['G0 X0', '#MEET [7,1]', '#MEET [8,1,2]'] };
    expect(brief(program)).toEqual([]);
    expect(view(program)).toEqual({ waits: [['1', 1, 'matched', null], ['1', 2, 'matched', null], ['2', 2, 'matched', null], ['2', 3, 'matched', null]], rows: [[1, 2], [2, 3]] });
  });
});

describe('numbers and parameters', () => {
  it('warns about a mark outside 1 to 100', () => {
    expect(brief({ '1': ['#WAIT [101,2]', '#WAIT [100,2]', '#MEET [0,2]'], '2': ['#SIGNAL [100,101]', '#MEET [0,1]'] })).toEqual([
      ['mark-out-of-range', '1', 1],
      ['mark-out-of-range', '1', 3],
      ['mark-out-of-range', '2', 2],
    ]);
  });

  it('a wait whose number is a parameter is not compared', () => {
    const program = { '1': ['#WAIT [P1,2]', '#WAIT [7,2]'], '2': ['#SIGNAL [7]'] };
    const findings = check(program);
    expect(findings.map((f) => [f.kind, f.channel, f.line])).toEqual([['mark-number-not-known', '1', 1]]);
    expect(findings[0].message).toEqual({ key: 'channels.findings.waitNumber', params: { mark: 'P1', channel: 'Channel 1', answer: '#SIGNAL' } });
    expect(view(program).waits).toEqual([['1', 1, 'none', { kind: 'number' }], ['1', 2, 'none', { kind: 'answered', channels: ['2'] }]]);
  });

  it('a signal whose number is a parameter may be the one a wait misses', () => {
    const program = { '1': ['#WAIT [7,2]', '#WAIT [V.P.M,2]'], '2': ['#SIGNAL [V.P.M]'] };
    const findings = check(program);
    expect(findings.map((f) => [f.kind, f.channel, f.line])).toEqual([['mark-number-not-known', '2', 1]]);
    expect(findings[0].message).toEqual({ key: 'channels.findings.answerNumber', params: { mark: 'V.P.M', channel: 'Channel 2', answer: '#SIGNAL' } });
    expect(view(program).waits).toEqual([['1', 1, 'none', { kind: 'number' }], ['1', 2, 'none', { kind: 'answered', channels: ['2'] }]]);
  });

  it('two parameters in the waits of both sides do not answer each other', () => {
    expect(brief({ '1': ['#WAIT [P1,2]'], '2': ['#WAIT [P1,1]'] })).toEqual([['missing', '1', 1], ['missing', '2', 1]]);
    expect(view({ '1': ['#WAIT [P1,2]'], '2': ['#WAIT [P1,1]'] }).waits.map((w) => w[2])).toEqual(['unmatched', 'unmatched']);
  });

  it('a signal with a parameter leaves the meetings alone', () => {
    expect(brief({ '1': ['#MEET [7,2]'], '2': ['#SIGNAL [P1]'] })).toEqual([['missing', '1', 1]]);
  });

  it('a channel written as a parameter is not judged', () => {
    expect(brief({ '1': ['#WAIT [7,P1]'], '2': ['G0 X0'] })).toEqual([['partner-name-not-known', '1', 1]]);
    expect(brief({ '1': ['#WAIT [7,5]'], '2': ['G0 X0'] })).toEqual([['unknown-channel', '1', 1]]);
  });
});

describe('loops', () => {
  it('a meeting inside a loop is not counted', () => {
    const loops = [['$FOR P1=1,3,1', '$ENDFOR'], ['$WHILE P1<3', '$ENDWHILE'], ['$DO', '$ENDDO P1<3'], ['N10:', '$IF P1<3 $GOTO N10'], ['[PART]', '$IF P1<3 $GOTO [PART]'], ['[A]', '[B] #RPT [[A],[B],2]']];
    for (const [open, close] of loops) {
      expect(brief({ '1': [open, '#MEET [7,2]', close], '2': ['#MEET [7,1]', '#MEET [7,1]', '#MEET [7,1]'] }), open).toEqual([['count-not-checked', '2', 2]]);
    }
  });
});

describe('any rule may say it', () => {
  it('a wait of plain codes with all channels as partners pairs with its answer only', () => {
    const p: ChannelParams = {
      ...preset,
      syncMarks: [
        { id: 'w', label: 'Wait', answeredBy: 's', match: { kind: 'regex', pattern: '\\bM2(?<mark>\\d\\d)\\b' }, partners: { kind: 'word', address: 'P', decode: 'digits', whenAbsent: { kind: 'all' } } },
        { id: 's', label: 'Set', answers: true, blocking: false, match: { kind: 'regex', pattern: '\\bM3(?<mark>\\d\\d)\\b' }, partners: { kind: 'all' } },
      ],
    };
    // The P word names the other channel only, and the block holds more: neither is said of such a wait.
    expect(brief({ '1': ['M201 P2 G4', 'M202'], '2': ['M301', 'M202'] }, p)).toEqual([['missing', '1', 2], ['missing', '2', 2]]);
    expect(view({ '1': ['M201 P2', 'M202'], '2': ['M301', 'M202'] }, p)).toMatchObject({ rows: [], waits: [['1', 1, 'none'], ['1', 2, 'unmatched'], ['2', 2, 'unmatched']].map((w) => expect.arrayContaining(w)) });
  });
});
