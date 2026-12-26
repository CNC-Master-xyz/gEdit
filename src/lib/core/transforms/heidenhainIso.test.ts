// D7.4: what the text commands do to a Heidenhain DIN/ISO program, on the built-in profile and the
// three fixtures. The manuals do not say how a file writes a cycle definition, so gEdit reads three
// forms (one block, lines joined by `~`, one line per value; docs/planning/syntax/syntax-heidenhain-iso.md),
// and a command that rewrites text must leave each of them the block it was: after Remove Comments,
// Convert Case, Renumber or in Compare the tokenizer finds the same blocks with the same words.

import { describe, expect, it } from 'vitest';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { resolveCodeDbs } from '$lib/core/codes/resolve';
import { COMPARE_OPTION_KEYS, compareDefaults, normalizedWords, normalizeLines, prepareNormalize } from '$lib/core/compare';
import { noMachine } from '$lib/core/machines/effective';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { LineState, NcToken } from '$lib/core/nc/types';
import { compileProfile } from '$lib/core/profiles/compile';
import type { Profile } from '$lib/core/profiles/types';
import { openFixture } from '../../../../tests/unit/helpers/fixtures';
import { blockSkipAdd, blockSkipRemove } from './blockSkip';
import { convertCase } from './convertCase';
import { removeBlockNumbers } from './removeBlockNumbers';
import { removeComments } from './removeComments';
import { removeEmptyLines } from './removeEmptyLines';
import { removeSpaces } from './removeSpaces';
import { renumber } from './renumber';
import type { TransformDef } from './types';

const cp = compileProfile(BUILTIN_PROFILE_JSON.find((raw) => (raw as Profile).id === 'heidenhain-iso') as Profile);
const codes = resolveCodeDbs(BUILTIN_CODE_DB_JSON)['heidenhain-iso'];

const fixture = (name: string): string[] => {
  const opened = openFixture(`nc/heidenhain-iso/${name}`);
  if (opened.refused !== null) throw new Error(opened.refused);
  return opened.text.split('\n');
};
const PROGRAMS: Record<string, string[]> = Object.fromEntries(['i01-plate.i', 'i02-inch.i', 'i03-older-cycles.i'].map((name) => [name, fixture(name)]));

/** The options a command starts with in its form, with `over` in front. */
const run = (def: TransformDef, lines: string[], over: Record<string, unknown> = {}): string[] => {
  const options = Object.fromEntries((def.options?.(cp) ?? []).map((field) => [field.id, (field as { default?: unknown }).default]));
  return def.run(lines, { cp, codes, options: { ...options, ...over }, firstLine: 1, machine: noMachine(cp.profile) } as never).lines;
};

/** The words of every block, in capitals, without its number, its comments and its blanks. */
function blocks(lines: string[]): string[][] {
  const out: string[][] = [];
  let state: LineState | undefined;
  let first = true;
  for (const line of lines) {
    const tail = !first && (state?.continuation === true || cp.re.continuationStart!.test(line));
    const result = tokenizeLine(line, cp, state);
    state = result.state;
    first = false;
    const words = result.tokens
      .filter((token) => !['whitespace', 'comment', 'blockNumber', 'continuation'].includes(token.kind))
      .map((token) => `${token.kind}:${token.text.toUpperCase()}`);
    if (tail) out[out.length - 1].push(...words);
    else if (words.length > 0) out.push(words);
  }
  return out;
}

/** The three forms of one definition, each with the call that runs it. */
const VALUES = ['Q200=2', 'Q201=-12,5', 'Q206=150', 'Q203=+0', 'Q204=50'];
const FORMS: Record<string, string[]> = {
  'one block': [`N20 G200 DRILLING ${VALUES.join(' ')} * ;HOLES`, 'N30 X+10 Y+10 M99 *'],
  'lines joined by ~': ['N20 G200 DRILLING ~', ...VALUES.map((value, i) => `${value} ;VALUE ${i}${i < VALUES.length - 1 ? ' ~' : ''}`), 'N30 X+10 Y+10 M99 *'],
  'one line per value': ['N20 G200 DRILLING', ...VALUES.map((value, i) => `${value} ;VALUE ${i}`), 'N30 X+10 Y+10 M99 *'],
};
const WHOLE = (form: string[]): string[] => ['%PLATE G71 *', 'N10 T4 G17 S900 * ;DRILL', ...form, 'N40 M30 *', 'N99999999 %PLATE G71 *'];
const ALL: [string, string[]][] = [...Object.entries(FORMS).map(([name, form]): [string, string[]] => [name, WHOLE(form)]), ...Object.entries(PROGRAMS)];

describe('the blocks the tests compare', () => {
  it('are the same for the three forms of a definition', () => {
    const [one, joined, plain] = Object.values(FORMS).map((form) => blocks(form));
    const words = (block: string[]): string[] => block.filter((word) => word !== 'operator:*');
    expect(one).toHaveLength(2);
    expect(words(one[0]).filter((word) => /Q20/.test(word))).toHaveLength(VALUES.length);
    expect(joined.map(words)).toEqual(one.map(words));
    expect(plain.map(words)).toEqual(one.map(words));
  });
});

describe.each(ALL)('%s', (_name, lines) => {
  const before = blocks(lines);

  it('keeps its blocks through Remove Comments', () => {
    const after = run(removeComments, lines);
    expect(after.join('\n')).not.toContain(';');
    expect(blocks(after)).toEqual(before);
  });

  it('keeps its blocks through both case commands', () => {
    const small = run(convertCase, lines, { case: 'lower' });
    expect(small).not.toEqual(lines);
    expect(blocks(small)).toEqual(before);
    expect(blocks(run(convertCase, small, { case: 'upper' }))).toEqual(before);
  });

  it('keeps its blocks, its first line and its last block through Renumber', () => {
    const after = run(renumber, lines, { start: 5, step: 5 });
    expect(after).toHaveLength(lines.length);
    expect(blocks(after)).toEqual(before);
    expect(after[0]).toBe(lines[0]);
    const last = lines.findIndex((line) => /^N9{6,}/.test(line));
    expect(last).toBeGreaterThan(0);
    expect(after[last]).toBe(lines[last]);
    // Every block has a new number, and no line of a definition got one.
    const numbered = lines.map((line, i) => [line, i] as const).filter(([line, i]) => i !== last && /^\/?\s*N\d+/.test(line));
    expect(numbered.map(([, i]) => /^\/?\s*N(\d+)/.exec(after[i])![1])).toEqual(numbered.map((_, i) => String(5 * (i + 1))));
    for (const [i, line] of lines.entries()) if (/^Q\d/.test(line)) expect(after[i]).toBe(line);
  });

  it('keeps its blocks through Remove Empty Lines', () => {
    expect(blocks(run(removeEmptyLines, lines.flatMap((line) => [line, ''])))).toEqual(before);
  });

  it('gives Compare the same codes, addresses and parameters on every line, with every option', () => {
    // The values may be written another way there (`+0` and `0`); the names never change, and what a
    // line continues is read from the program as written, not from the text without its numbers.
    const named = (tokens: NcToken[]): string[] => tokens.filter((token) => ['word', 'variable', 'keyword'].includes(token.kind)).map((token) => (token.kind === 'word' ? (token.address ?? '') : token.text).toUpperCase());
    const defaults = compareDefaults(cp.profile);
    for (const key of COMPARE_OPTION_KEYS) {
      const options = { ...defaults, [key]: !defaults[key] };
      const context = prepareNormalize(lines, cp);
      let state: LineState | undefined;
      let read: LineState | undefined;
      for (const line of lines) {
        const result = normalizedWords(line, cp, options, context, state);
        const plain = tokenizeLine(line, cp, read);
        state = result.state;
        read = plain.state;
        expect(named(result.words), `${key}: ${line}`).toEqual(named(plain.tokens));
      }
      // A side is equal to itself, and a changed value of a definition is found on its own line.
      const side = normalizeLines(lines, cp, options);
      const at = lines.findIndex((line) => /Q201=-|P02 -/.test(line));
      if (at < 0) continue;
      const changed = normalizeLines(lines.map((line, i) => (i === at ? line.replace(/(Q201=|P02 )-/, '$1-9') : line)), cp, options);
      const [mine, theirs] = [side.text.split('\n'), changed.text.split('\n')];
      expect(mine.flatMap((line, i) => (line === theirs[i] ? [] : [side.lineMap[i]])), key).toEqual([at + 1]);
    }
  });
});

describe('the commands that are refused', () => {
  it('Remove Block Numbers: the control wants every block numbered', () => {
    expect(removeBlockNumbers.available(cp)).toMatchObject({ key: 'ncNumbering.removeBlockNumbers.mandatory' });
  });

  it('Remove Spaces: cycle names and words such as TURN need their blanks', () => {
    expect(removeSpaces.available(cp)).toMatchObject({ key: 'ncCleanup.removeSpaces.refused' });
  });

  it('and only those two', () => {
    for (const def of [removeComments, convertCase, renumber, removeEmptyLines, blockSkipAdd, blockSkipRemove]) expect(def.available(cp), def.id).toBe(true);
  });
});
