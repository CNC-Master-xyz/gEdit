// D7.4: a block that holds text the dialect does not read (`syntax.keepUnreadBlocks`).
//
// Where words are packed, a name without quotes that no rule of the profile knows is read letter
// by letter: `OPEN FILE S500.H` has an `S500` in it that is no spindle speed. A command that
// rewrites words by their address cannot tell the two apart, so on a dialect that sets the flag it
// leaves such a block as written and says so. The Rust crate has the same rule
// (`unread_text` in `unread.rs`); `tests/fixtures/heidenhain-iso/name-forms.json` holds the two to
// each other.
//
// What gives such text away, by the tokens of the block:
//   - an `unknown` token: a run of letters that is no word (`FILE`), a `\`, a `_`, a lone `.`;
//   - a number without an address that runs into a word (`50S500.I`);
//   - a one-letter address without a value that touches its neighbour as in the middle of a name:
//     another such letter (`SEL`), a word that ends in a point (`S500.H`), or a sign (`A-S500`).
//     Axis letters may stand together without values (`G28XY`, `M94C`).

import type { CompiledProfile } from '$lib/core/profiles/types';
import type { NcToken } from './types';

/** Does this dialect keep a block whose text it does not read? */
export function keepsUnreadBlocks(cp: CompiledProfile): boolean {
  return cp.profile.syntax?.keepUnreadBlocks === true;
}

/** True when `token` is one letter with no value: `N`, `C` of `TNC`, or the `X` of `G28 X`. */
function isBareLetter(token: NcToken): boolean {
  return token.kind === 'word' && token.text.length === 1 && token.address !== undefined && !token.valueText;
}

/** True when the block of `tokens` holds text that is no row of words of the dialect. */
export function hasUnreadText(tokens: readonly NcToken[], cp: CompiledProfile): boolean {
  const { axes, arcCenter } = cp.profile.addresses;
  const plain = new Set([...axes, ...(arcCenter ?? [])].map((name) => name.toUpperCase()));
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i];
    if (token.kind === 'unknown') return true;
    if (token.kind !== 'word') continue;
    // Tokens touch unless a `whitespace` token stands between them.
    const before = tokens[i - 1];
    const after = tokens[i + 1];
    if (!token.address) {
      if (after?.kind === 'word' && after.address && !after.address.startsWith(',')) return true;
      continue;
    }
    if (!isBareLetter(token)) continue;
    if (before?.kind === 'word' && /[.,]$/.test(before.text)) return true;
    if (before !== undefined && isBareLetter(before) && !(plain.has(before.text.toUpperCase()) && plain.has(token.text.toUpperCase()))) return true;
    if (after?.kind === 'operator' && /^[+\-=/]$/.test(after.text)) return true;
  }
  return false;
}
