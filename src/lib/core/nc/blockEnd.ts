// D7.4: the character that closes a block (`syntax.blockEnd`, Heidenhain DIN/ISO `*`).

import type { Profile } from '$lib/core/profiles/types';
import type { NcToken } from './types';

/**
 * Whether the token at `i` closes its block: the profile's end character with nothing behind it
 * but blanks, a comment or a continuation mark. `*` in the middle of a line multiplies.
 */
export function closesBlock(tokens: readonly NcToken[], i: number, profile: Profile): boolean {
  const mark = profile.syntax?.blockEnd;
  const token = tokens[i];
  if (mark === undefined || token === undefined || token.kind !== 'operator' || token.text !== mark) return false;
  for (let k = i + 1; k < tokens.length; k++) {
    const { kind } = tokens[k];
    if (kind !== 'whitespace' && kind !== 'comment' && kind !== 'continuation') return false;
  }
  return true;
}
