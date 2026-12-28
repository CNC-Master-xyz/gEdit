// The lines of a data entry (Fanuc `G10 L52` … `G11`) and everyone who reads a program: an `N` there is a
// parameter number, a `T`, `S`, `F` or `X` a value the control stores. One place for the readers of the app that
// only look; who writes (Renumber, Remove Block Numbers, Enter, templates) is tested with the command, and the rule
// itself in `dataEntry.test.ts`.

import { describe, expect, it } from 'vitest';
import { computeFlow, computeJumpLines } from '$lib/app/outlineService';
import { speedWordUnit } from '$lib/core/calculator/selection';
import { mayDecideJumps } from '$lib/core/channels/jumpCache';
import { hoverAt } from '$lib/core/codes/hoverText';
import { inspectBlock, type InspectView } from '$lib/core/codes/inspect';
import { noMachine } from '$lib/core/machines/effective';
import { findBlock } from '$lib/core/nav';
import { resolveBlockRange } from '$lib/core/nav/blockRange';
import { OutlineIndex } from '$lib/core/profiles/outline';
import { documentNumbers, documentNumbersByTokens } from '$lib/core/templates/blockNumbers';
import { hasKey, t } from '$lib/i18n';
import { ctx, type Ctx } from '../../../../tests/unit/helpers/modalIndex';
import { maskComments } from './mask';
import { ModalInterpreter } from './modal';
import { motionOfLine } from './motion';
import { tokenizeLine } from './tokenizer';
import type { ModalState } from './types';

const CONTROLS = ['fanuc-gcode', 'fanuc-lathe'] as const;

/** A program whose data lines carry every word a reader could take for one of the program. */
const PROGRAM = [
  'O1000 (SHAFT)', //                 1
  'N10 G21 G0 X50. Z5.', //           2
  'N20 T0101 M6', //                  3
  'N30 G97 S1000 M3', //              4
  'N40 G1 X10. F0.2', //              5
  'N50 G10 L75 P1', //                6
  'N20 (POCKET 20)', //               7
  'T303 C2 L500 (DRILL)', //          8
  'N100 S3000 F900. X1. Z2. M8', //   9
  'G96 G20 G2 M98 P40', //           10
  'N60 G11', //                      11
  'N70 X20.', //                     12
  'N100 G0 X60.', //                 13
  'N110 T0202 M6', //                14
  'M30', //                          15
];
const DATA = [7, 8, 9, 10, 11];
const read = (n: number): string => PROGRAM[n - 1] ?? '';

function statesOf(c: Ctx, lines: readonly string[]): ModalState[] {
  const interp = new ModalInterpreter(c.cp, c.db);
  return lines.map((line, i) => {
    interp.update(tokenizeLine(line, c.cp).tokens, i + 1, maskComments(line, c.cp));
    return interp.state();
  });
}

const viewOf = (c: Ctx): InspectView => ({ profile: c.cp.profile, cp: c.cp, db: c.db, machine: noMachine(c.cp.profile) });

describe.each(CONTROLS)('the readers of a program with a data entry (%s)', (id) => {
  const c = ctx(id);
  const { cp, db } = c;
  const states = statesOf(c, PROGRAM);

  it('Go to Block finds a block, never a parameter number', () => {
    expect(findBlock(read, PROGRAM.length, 100, 1, cp)).toBe(13);
    expect(findBlock(read, PROGRAM.length, 20, 4, cp)).toBe(3);
    expect(findBlock(read, PROGRAM.length, 60, 1, cp)).toBeNull();
  });

  it('Block Range knows the blocks only', () => {
    const range = (from: string, to: string) => resolveBlockRange(read, PROGRAM.length, cp, { kind: 'block', from, to });
    expect(range('20', '100')).toEqual({ ok: true, startLine: 3, endLine: 13, blocks: { from: 20, to: 100 } });
    expect(range('10', '60')).toMatchObject({ ok: false, reason: 'missingBlock', number: 60 });
  });

  it('the program map and the tool steps have no tool, no call and no stop of a data line', () => {
    const index = new OutlineIndex(cp);
    index.reset([...PROGRAM]);
    expect(index.toolLines()).toEqual([3, 14]);
    const rows = index.items().flatMap((item) => [item, ...(item.children ?? [])]);
    expect(rows.filter((row) => DATA.includes(row.line))).toEqual([]);
    // A comment behind a value describes no tool below it.
    const near = new OutlineIndex(cp);
    near.reset(['O1', 'G10 L75 P1', 'N1 T303 (DRILL)', 'G11', 'T0404 M6']);
    expect(near.items().find((item) => item.kind === 'tool')?.text).toBe(id === 'fanuc-lathe' ? 'T4' : 'T404');
  });

  it('the program map is the same after an edit as when it is read again', () => {
    const edits: [number, number, string[]][] = [
      [11, 11, ['N60 (G11)']], // the entry runs on to the end of the program
      [11, 11, ['N60 G11']],
      [6, 6, ['N50 G10 L2 P1']], // no entry: the T303 is a tool word again
      [6, 6, ['N50 G10 L75 P1']],
      [9, 9, ['N100 T505 M6']], // inside
      [9, 9, ['O2000', 'N1 T606 M6']], // a program start inside ends it
      [9, 10, ['O2000 G10 L75 P1', 'T707 M6']],
    ];
    const lines = [...PROGRAM];
    const index = new OutlineIndex(cp);
    index.reset([...lines]);
    for (const [from, to, fresh] of edits) {
      lines.splice(from - 1, to - from + 1, ...fresh);
      index.applyChange(from, to, fresh);
      const again = new OutlineIndex(cp);
      again.reset([...lines]);
      expect(index.toolLines(), fresh.join(' / ')).toEqual(again.toolLines());
      expect(index.items(), fresh.join(' / ')).toEqual(again.items());
    }
  });

  it('a jump goes to no parameter number', () => {
    const lines = ['O1', 'G10 L52', 'N100 P1 R1', 'G11', 'N100 G0 X0.', 'GOTO 100', 'M30'];
    expect(computeJumpLines(lines, cp, () => 'a').a).toEqual([5, 6]);
    expect(computeFlow(lines, cp, () => 'a')).toEqual(computeFlow(lines.map((line, i) => (i === 2 ? '' : line)), cp, () => 'a'));
    for (const line of ['G10 L52', 'G11']) expect(mayDecideJumps(line, cp), line).toBe(true);
  });

  it('a template takes no parameter number for a number of the program', () => {
    const lines = ['O1', 'N10 G10 L52', 'N9000 P1 R1', 'N20 G11', 'N30 G0 X0.'];
    for (const found of [documentNumbers(lines, cp), documentNumbersByTokens(lines, cp)]) {
      expect(found.max).toBe(30);
      expect([...found.blocks.keys()]).toEqual(['10', '30']);
    }
    expect(documentNumbers(['O1', 'G10 L52', 'M98 P100 Q200', 'G11'], cp, false).referenced.size).toBe(0);
  });

  it('the modal state behind the G11 is the one in front of the data', () => {
    const plain = statesOf(c, PROGRAM.map((line, i) => (DATA.includes(i + 1) && line !== 'N60 G11' ? '' : line)));
    expect(states.slice(11)).toEqual(plain.slice(11));
    expect(states.map((state, i) => (state.dataEntry === undefined ? 0 : i + 1)).filter((n) => n > 0)).toEqual(DATA);
    expect(states[8].dataEntry).toBe('G10');
  });

  it('the state is the same when the walk goes on from a snapshot inside the data', () => {
    const interp = new ModalInterpreter(cp, db);
    const other = new ModalInterpreter(cp, db);
    PROGRAM.forEach((line, i) => {
      interp.update(tokenizeLine(line, cp).tokens, i + 1, maskComments(line, cp));
      other.restore(interp.snapshot());
      expect(other.state()).toEqual(states[i]);
      interp.restore(other.snapshot());
    });
  });

  it('hover and inspector call a word of a data line a value for the control, and edit none', () => {
    const view = viewOf(c);
    for (const line of [7, 8, 9]) {
      const found = inspectBlock({ line, lineCount: PROGRAM.length, getLine: read }, view, states[line - 2], states[line - 1]);
      expect(found.words.length).toBeGreaterThan(0);
      expect(found.cycle).toBeNull();
      for (const word of found.words) {
        expect(word.kind, word.written).toBe('data');
        expect(word.value).toBeNull();
        expect(word.notes).toEqual([{ key: 'inspector.note.dataEntry', params: { code: 'G10' } }]);
        expect(word.edit).toEqual({ ok: false, reason: { key: 'inspector.why.dataEntry' } });
        const context = { before: states[line - 2], after: states[line - 1], profile: view.profile, machine: view.machine };
        const hover = hoverAt(read(line), word.token.start, cp, db, t, undefined, { context });
        // The hover is markdown: its brackets and points are escaped.
        const said = `**${word.written}** — ${t('assistant.context.dataEntry', { code: 'G10' })}`;
        expect(hover?.markdown.replace(/\\/g, '')).toBe(said);
      }
    }
    expect(hasKey('inspector.why.dataEntry') && hasKey('inspector.note.dataEntry')).toBe(true);
    // The line that ends the entry: its number is data, its G11 a code.
    const last = inspectBlock({ line: 11, lineCount: PROGRAM.length, getLine: read }, view, states[9], states[10]);
    expect(last.words.map((word) => [word.written, word.kind])).toEqual([['N60', 'data'], ['G11', 'code']]);
  });

  it('a data line has no motion mark and no speed the calculator could change', () => {
    PROGRAM.forEach((line, i) => {
      if (i === 0 || !DATA.includes(i + 1)) return;
      expect(motionOfLine(tokenizeLine(line, cp).tokens, states[i - 1], states[i], cp, db), line).toBeNull();
    });
    // The move behind the G11 is the feed move the program was in.
    expect(motionOfLine(tokenizeLine(read(12), cp).tokens, states[10], states[11], cp, db)).toBe('linear');
    const speed = tokenizeLine(read(9), cp).tokens.find((token) => token.address === 'S');
    expect(speedWordUnit(speed!, states[8], viewOf(c))).toBeNull();
  });
});
