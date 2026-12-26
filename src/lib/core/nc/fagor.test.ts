// D7.7: one program with every form of the Fagor CNC 8065/8070 language the reader has a rule for,
// read from line 1. The crate reads the same file (`tests/fagor_8065.rs` in
// `src-tauri/crates/gedit-nc`), so the editor and the built-in commands cannot drift apart.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import profileJson from '$lib/data/profiles/fagor-8065.json';
import { compileProfile } from '$lib/core/profiles/compile';
import type { Profile } from '$lib/core/profiles/types';
import { maskComments, maskReader } from './mask';
import { blockNumberOf, commentStepOf, inBlockComment, stateAbove, tokenizeLine } from './tokenizer';
import type { LineState, NcToken } from './types';

interface Row {
  line: string;
  tokens: string[];
  mask: string;
  block: [string, number, number, string?] | null;
  /** The line below stands in a comment over several lines. */
  comment: boolean;
}

const rows = (
  JSON.parse(readFileSync(fileURLToPath(new URL('../../../../tests/fixtures/fagor-8065/reader.json', import.meta.url)), 'utf8')) as {
    lines: Row[];
  }
).lines;
const cp = compileProfile(profileJson as unknown as Profile);

function written(token: NcToken): string {
  let out = `${token.kind}:${token.text}`;
  if (token.address !== undefined || token.valueText !== undefined) out += `|${token.address ?? ''}|${token.valueText ?? ''}`;
  if (token.index !== undefined) out += `|index ${token.index}`;
  if (token.mark !== undefined) out += `|mark ${token.mark}`;
  return out;
}

describe('the Fagor language, read line by line', () => {
  it('gives the tokens, the line without comments and the block number of the shared file', () => {
    expect(rows.length).toBeGreaterThan(60);
    const mask = maskReader(cp);
    let state: LineState | undefined;
    for (const row of rows) {
      const read = tokenizeLine(row.line, cp, state);
      state = read.state;
      expect(read.tokens.filter((token) => token.kind !== 'whitespace').map(written), row.line).toEqual(row.tokens);
      expect(mask(row.line), row.line).toBe(row.mask);
      expect(state.comment === true, row.line).toBe(row.comment);
      const block = blockNumberOf(row.line, cp);
      expect(block && [block.text, block.start, block.end, ...(block.mark === undefined ? [] : [block.mark])], row.line).toEqual(row.block);
    }
  });

  it('knows for a single line whether it stands in a comment', () => {
    const textOf = (n: number): string => rows[n - 1].line;
    rows.forEach((row, i) => {
      const inside = i > 0 && rows[i - 1].comment;
      expect(inBlockComment(textOf, i + 1, cp), row.line).toBe(inside);
      expect(stateAbove(textOf, i + 1, cp)?.comment === true, row.line).toBe(inside);
      expect(maskComments(row.line, cp, inside), row.line).toBe(row.mask);
    });
  });

  it('reads an opened comment that is opened once more as one comment', () => {
    expect(commentStepOf('N10 #COMMENT BEGIN', cp)).toBe('open');
    expect(commentStepOf('/N10: #COMMENT END', cp)).toBe('close');
    expect(commentStepOf('X10 #COMMENT END', cp)).toBeNull();
    expect(commentStepOf('#COMMENTS BEGIN', cp)).toBeNull();
  });
});
