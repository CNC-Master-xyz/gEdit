// D7.4: the reader of Heidenhain DIN/ISO, on the built-in profile and the golden lines of
// `tests/fixtures/heidenhain-iso/reader-tokens.json`. The crate reads the same two files
// (`src-tauri/crates/gedit-nc/tests/heidenhain_iso.rs`). Every line is synthetic.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { compileProfile } from '$lib/core/profiles/compile';
import type { CompiledProfile, Profile } from '$lib/core/profiles/types';
import { validateProfile } from '$lib/core/profiles/validate';
import profileJson from '$lib/data/profiles/heidenhain-iso.json';
import { findInLines, parseQuery } from '$lib/core/search';
import type { NcToken } from './types';
import { tokenizeLine } from './tokenizer';

const fixture = (name: string): string => fileURLToPath(new URL(`../../../../tests/fixtures/heidenhain-iso/${name}`, import.meta.url));
const profile = profileJson as unknown as Profile;
const cp = compileProfile(profile);

/** The profile with other `syntax` members; `undefined` takes one away. */
function syntax(change: Partial<Profile['syntax']>): CompiledProfile {
  return compileProfile({ ...profile, syntax: { ...profile.syntax, ...change } });
}

/** `kind:text`, and for a word its address and value: `word:MB40|MB|40`, `+I` for an incremental one. */
function written(token: NcToken): string {
  const word = token.kind === 'word' ? `|${token.address ?? ''}|${token.valueText ?? ''}${token.incremental === true ? '|+I' : ''}` : '';
  return `${token.kind}:${token.text}${word}`;
}
const read = (line: string, by: CompiledProfile = cp): string[] =>
  tokenizeLine(line, by).tokens.filter((token) => token.kind !== 'whitespace').map(written);

interface Golden {
  lines: { line: string; tokens: string[] }[];
}

describe('Heidenhain DIN/ISO: the words of a line', () => {
  it('validates the profile the tests run on', () => {
    expect(validateProfile(profile)).toMatchObject({ ok: true });
  });

  it('reads every line as the golden the crate reads too', () => {
    const golden = JSON.parse(readFileSync(fixture('reader-tokens.json'), 'utf8')) as Golden;
    expect(golden.lines.length).toBeGreaterThanOrEqual(45);
    for (const { line, tokens } of golden.lines) expect(read(line), line).toEqual(tokens);
  });
});

describe('`syntax.longAddresses`', () => {
  // Without the words a block may begin with: here the letters behind the block's start are the subject.
  const syntaxOnly = (over: Parameters<typeof syntax>[0]) => syntax({ blockStartWords: undefined, ...over });
  const short = syntaxOnly({ longAddresses: undefined });

  it('reads a listed address as one word, and without the list letter by letter', () => {
    expect(read('MB40')).toEqual(['word:MB40|MB|40']);
    expect(read('MB40', short)).toEqual(['word:M|M|', 'word:B40|B|40']);
    expect(read('DR-0,1')).toEqual(['word:DR-0,1|DR|-0,1']);
    expect(read('DR-0,1', short)).toEqual(['word:D|D|', 'word:R-0,1|R|-0,1']);
    expect(read('S4000*')).toEqual(['word:S4000|S|4000', 'operator:*']);
  });

  it('takes the longest name, only where a word can start, and not the start of a longer word', () => {
    expect(read('DR2+0.05')).toEqual(['word:DR2+0.05|DR2|+0.05']);
    expect(read('DR20')).toEqual(['word:DR20|DR|20']);
    expect(read('XMB40', syntaxOnly({ longAddresses: ['MB'] }))).toEqual(['word:X|X|', 'word:M|M|', 'word:B40|B|40']);
    expect(read('SPATIAL', syntaxOnly({ longAddresses: ['SPA'], keywords: [], plainTextRun: undefined }))[0]).toBe('word:S|S|');
  });

  it('is not read by a profile that separates its words', () => {
    const spaced = syntax({ wordSeparatorRequired: true });
    const spacedShort = syntax({ wordSeparatorRequired: true, longAddresses: undefined });
    for (const line of ['N10 MB40 DR-0,1', 'P01 +2', 'DR2+0.05']) expect(read(line, spaced), line).toEqual(read(line, spacedShort));
  });

  it('finds the B axis, and no MB', () => {
    const lines = ['N10 G01 X+10 M140 MB40 *', 'N20 G01 B+40 *', 'N30 G01 IB+5 *'];
    const found = (query: string): number[] => {
      const q = parseQuery(query, cp, { wholeAddress: true, regex: false, caseSensitive: false, inComments: false });
      if ('error' in q) throw new Error(query);
      return findInLines(lines, cp, q).hits.map((hit) => hit.line);
    };
    expect(found('B')).toEqual([2]);
    expect(found('IB')).toEqual([3]);
    expect(found('B40')).toEqual([2]);
    expect(found('MB')).toEqual([1]);
  });
});
