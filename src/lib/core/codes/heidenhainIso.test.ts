// D7.4: what the hover and the inspector say about a Heidenhain DIN/ISO program, on the
// profile of `tests/fixtures/heidenhain-iso/reader-profile.json` and the dialect's code file.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import codesJson from '$lib/data/codes/heidenhain-iso.json';
import type { Profile } from '$lib/core/profiles/types';
import { contextAt, openDoc, read, tableOf, type Doc } from '../../../../tests/unit/helpers/hoverDoc';
import { inspectBlock, type BlockInspection } from './inspect';
import { loadCodeDb } from './load';

const { profile } = JSON.parse(
  readFileSync(fileURLToPath(new URL('../../../../tests/fixtures/heidenhain-iso/reader-profile.json', import.meta.url)), 'utf8'),
) as { profile: Profile };
const db = loadCodeDb(codesJson);
const readPositions: Profile = { ...profile, syntax: { ...profile.syntax, positionsUnread: undefined } };

const open = (lines: string[], by: Profile = profile): Doc => openDoc(by, lines.join('\n'), { db });

function inspect(doc: Doc, line: number): BlockInspection {
  const { before, after } = contextAt(doc, line);
  const input = { line, lineCount: doc.lines.length, getLine: (n: number) => doc.lines[n - 1] ?? '' };
  return inspectBlock(input, { profile: doc.profile, cp: doc.cp, db, machine: doc.machine }, before, after);
}

describe('Heidenhain DIN/ISO: no view says where an axis word goes', () => {
  it('two distance modes in one block (`G90` and `G91` act on the words behind them)', () => {
    const lines = ['%P G71 *', 'N10 G01 G90 X+45 G91 Y-8 F500 *'];
    const doc = open(lines);
    for (const word of ['X+45', 'Y-8']) {
      // The text of the address is there, and no line on what the word is here.
      expect(read(doc, 2, word)).toMatch(/^\*\*[XY]\*\* — /);
      expect(read(doc, 2, word)).not.toMatch(/^[XY] — /m);
    }
    expect(inspect(doc, 2).words.find((w) => w.token.text === 'X+45')?.notes).toEqual([]);
    // Without the switch the X of the example is called incremental, which it is not.
    const other = open(lines, readPositions);
    expect(read(other, 2, 'X+45')).toMatch(/^X — target, incremental \(G91\)$/m);
    expect(inspect(other, 2).words.find((w) => w.token.text === 'X+45')?.notes).toContainEqual({ key: 'inspector.note.incremental' });
  });

  it('keeps an increment that is written on the word itself', () => {
    const doc = open(['%P G71 *', 'N10 G01 IX+10 Y+5 *']);
    expect(inspect(doc, 2).words.find((w) => w.token.text === 'IX+10')?.notes).toContainEqual({ key: 'inspector.note.incremental' });
    expect(inspect(doc, 2).words.find((w) => w.token.text === 'Y+5')?.notes).toEqual([]);
  });

  it('a rotation, a mirror and a scale that a value ended', () => {
    for (const [on, off] of [
      ['G73 G90 H+20', 'G73 G90 H+0'],
      ['G28 X', 'G28'],
      ['G72 F0,5', 'G72 F1'],
    ]) {
      const lines = ['%P G71 *', `N10 ${on} *`, `N20 ${off} *`, 'N30 G01 X+10 F500 *'];
      const doc = open(lines);
      expect(read(doc, 4, 'X+10'), on).not.toMatch(/G73|G28|G72/);
      expect(inspect(doc, 4).state.map((row) => row.key), on).not.toContain('frame');
      expect(inspect(open(lines, readPositions), 4).state.map((row) => row.key), on).toContain('frame');
    }
  });

  it('still says what a parameter of the block\'s own code is, the feed and the spindle', () => {
    const doc = open(['%P G71 *', 'N10 T4 G17 S6200 *', 'N20 G01 G91 X+10 F500 M3 *']);
    expect(read(doc, 3, 'F500')).toMatch(/^F — feed per minute \(M137/m);
    expect(inspect(doc, 3).state.map((row) => row.key)).toEqual(expect.arrayContaining(['motion', 'distance', 'plane', 'tool', 'speed', 'feed']));
  });
});
