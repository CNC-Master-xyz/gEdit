// The angle of a spindle named by its number beside the M function that orients it (`M19 S2=45`):
// no speed. Read by the modal state, the inspector and the hover; the built-in commands have the same
// rule in the Rust crate (`modal.rs`, `angle_words`), which names the manual pages.

import type { NcToken } from './types';

/** `is_assignment`: an address written with `=` (`SB=1200`, `S3=2500`, `S[2]=500`, `F=R1`). */
export function isAssignment(token: NcToken): boolean {
  if (token.kind !== 'word' || !token.address) return false;
  if (token.index !== undefined) return true;
  const eq = token.text.indexOf('=');
  return eq >= 0 && token.text.slice(0, eq).trim().toUpperCase() === token.address.toUpperCase();
}

/** D7.7 (`syntax.codeSuffix`): `M19.S1`, a code with a name tied to it by a point, and no assignment. */
export function isSuffixed(token: NcToken): boolean {
  return token.kind === 'word' && !!token.index && token.text.endsWith(`.${token.index}`);
}

/** The number of a spindle without its leading zeros (`S01=` is `S1=`). */
export function spindleNumber(text: string): string {
  return text.trim().replace(/^0+/, '');
}

/** The number of the spindle a speed word names (`S2=900`, `S[2]=900`), or null. */
export function numberedSpeed(token: NcToken, speedAddress: string): string | null {
  if (token.kind !== 'word' || !isAssignment(token) || isSuffixed(token)) return null;
  const address = (token.address ?? '').toUpperCase();
  if (!address.startsWith(speedAddress)) return null;
  const rest = address.slice(speedAddress.length);
  if (token.index !== undefined && rest !== '') return null;
  const number = token.index?.trim() ?? rest;
  return /^[0-9]+$/.test(number) ? spindleNumber(number) : null;
}

/**
 * The speed words with the number of a spindle that are the angle of an oriented one, or null. `orients`
 * says whether a code is the M function that owns the speed word (`M19`). The spindle is every one of the
 * line, the one in front of the value (`M2=19`) or the one behind the point (`M19.S2`); a spindle the same
 * line starts (`M2=3`, `M3.S2`) keeps its speed. A plain `S` there is a word of the code (`ownWords`).
 */
export function spindleAngleWords(tokens: readonly NcToken[], speedAddress: string, orients: (code: string) => boolean): ReadonlySet<NcToken> | null {
  if (!tokens.some((token) => numberedSpeed(token, speedAddress) !== null)) return null;
  const turned: (string | null)[] = [];
  const started: string[] = [];
  for (const token of tokens) {
    const address = (token.address ?? '').toUpperCase();
    if (token.kind !== 'word' || !address.startsWith('M')) continue;
    const index = token.index?.toUpperCase();
    let spindle: string | null = null;
    if (isSuffixed(token)) {
      const name = (index ?? '').split('.')[0];
      if (name.startsWith('S')) spindle = spindleNumber(name.slice(1));
    } else if (isAssignment(token)) spindle = spindleNumber(index ?? address.slice(1));
    const value = (token.valueText ?? '').trim().replace(/^0+/, '');
    if (value === '3' || value === '4') {
      if (spindle !== null) started.push(spindle);
    } else if (value !== '' && orients(`M${value}`)) turned.push(spindle);
  }
  if (turned.length === 0) return null;
  return new Set(
    tokens.filter((token) => {
      const number = numberedSpeed(token, speedAddress);
      return number !== null && !started.includes(number) && turned.some((spindle) => spindle === null || spindle === number);
    }),
  );
}
