// D7.4: a keyword that can also be read as an address with a variable behind it. Read by the
// tokenizer and the editor grammar; the Rust crate has the same rule (`is_address_and_variable`
// in `lex.rs`).

import type { Profile } from './types';

/**
 * True for a keyword that is an address of the profile with the letters of a variable behind it:
 * Heidenhain DIN/ISO `SQ`, which is `S` and the `Q` of a Q parameter. With a digit directly behind
 * it, it is that word: `SQ5` is the speed in Q5, `SQ 5` the square of 5. Behind an operator it is
 * the keyword all the same (`Q3=SQ10+SQ20`), because no word stands there. Packed profiles only; no
 * other built-in profile has such a keyword (`tokenizer.keywords.test.ts`).
 */
export function isAddressAndVariable(keyword: string, profile: Profile): boolean {
  const { syntax, addresses } = profile;
  const variables = syntax?.variables;
  if (syntax?.wordSeparatorRequired === true || typeof variables !== 'string' || variables === '' || keyword.length < 2) return false;
  const known = [addresses?.tool, addresses?.feed, addresses?.spindle, ...(addresses?.axes ?? []), ...(addresses?.arcCenter ?? [])];
  if (!known.some((address) => address?.toUpperCase() === keyword[0].toUpperCase())) return false;
  return new RegExp(`^(?:${variables})$`, syntax.caseSensitive === true ? '' : 'i').test(`${keyword.slice(1)}1`);
}
