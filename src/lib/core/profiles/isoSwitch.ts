// D7.6: a Sinumerik program that switches the control to its ISO dialect (`G291`).
//
// From that block on the control reads Fanuc-style code. The document has one profile, and the
// Siemens profile reads the words, the codes and the comments of that part as something else
// (`G04 X2.` is a dwell there), so the commands that need the positions refuse the program as a
// whole. The crate decides it (`program_refusal` in `run.rs`), for every way into a command; the
// function here finds the same block, so that the app can say it before it opens the command's
// form. `tests/fixtures/iso-switch.json` holds the two to each other.

import type { Msg } from '$lib/app/types';
import { normalizeCode } from '$lib/core/codes/lookup';
import type { CodeDb } from '$lib/core/codes/types';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { TokenKind } from '$lib/core/nc/types';
import { needsPositions } from './positionsUnread';
import type { CompiledProfile } from './types';

/** What stands in a block and is no part of what it does. */
const APART: readonly TokenKind[] = ['blockNumber', 'skip', 'comment', 'whitespace'];

/**
 * The first word of `lines` that switches to the ISO dialect (an entry with `sets.language: 'iso'`)
 * and has a block behind it before the control is back in its own language (`G290`): as written,
 * and its 1-based line.
 */
export function isoSwitch(lines: readonly string[], cp: CompiledProfile, codes: CodeDb): { code: string; line: number } | null {
  const codesTo = (language: 'iso' | 'native'): string[] => codes.codes.filter((entry) => entry.sets?.language === language).map((entry) => normalizeCode(entry.code));
  const iso = codesTo('iso');
  if (iso.length === 0) return null;
  const native = codesTo('native');
  // The number of each code: a line without one is not read word by word.
  const numbers = iso.map((code) => code.replace(/^\D+/, ''));
  let switched: { code: string; line: number } | null = null;
  for (let i = 0; i < lines.length; i++) {
    if (switched === null && !numbers.some((number) => lines[i].includes(number))) continue;
    for (const token of tokenizeLine(lines[i], cp).tokens) {
      if (APART.includes(token.kind)) continue;
      const code = token.kind === 'word' ? normalizeCode(token.text) : '';
      if (iso.includes(code)) switched ??= { code: token.text, line: i + 1 };
      else if (native.includes(code)) switched = null;
      else if (switched !== null) return switched;
    }
  }
  return null;
}

/**
 * Why the script `id`, shown as `script`, does not run over a program, or null when it may.
 * `lines` are the document's lines down to the last one the script gets: the switch counts above a
 * selection too, because the control reads the selection in the mode those lines left.
 */
export function isoSwitchRefusal(lines: () => readonly string[], cp: CompiledProfile, codes: CodeDb, id: string, script: string): Msg | null {
  // Asked before the lines are read: no other control has such a code.
  if (!needsPositions(id) || !codes.codes.some((entry) => entry.sets?.language === 'iso')) return null;
  const found = isoSwitch(lines(), cp, codes);
  return found === null ? null : { key: 'scripts.isoSwitch', params: { script, code: found.code, line: found.line } };
}
