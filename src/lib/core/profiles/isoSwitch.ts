// D7.6: a Sinumerik program that switches the control to its ISO dialect (`G291`).
//
// From that block on the control reads Fanuc-style code. The document has one profile, and the
// Siemens profile reads the words, the codes and the comments of that part as something else
// (`G04 X2.` is a dwell there, `( … )` a comment, `G84` a tap), so a command that would change
// such a program wrongly refuses it as a whole:
//
//  - the built-in commands that need the positions, and Scale Spindle Speeds. The crate decides
//    it (`program_refusal` and `iso_refusal` in `run.rs`), for every way into a command; the
//    function here finds the same block, so that the app can say it before it opens the form.
//    `tests/fixtures/iso-switch.json` holds the two to each other.
//  - the text commands that have to find the comments or the jumps (`TEXT_COMMANDS`).
//  - Edit Cycle, at a cursor in that part (`isoModeAfter`).

import type { Msg } from '$lib/app/types';
import { normalizeCode } from '$lib/core/codes/lookup';
import type { CodeDb } from '$lib/core/codes/types';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { TokenKind } from '$lib/core/nc/types';
import { needsPositions } from './positionsUnread';
import type { CompiledProfile } from './types';

/** What stands in a block and is no part of what it does. */
const APART: readonly TokenKind[] = ['blockNumber', 'skip', 'comment', 'whitespace'];

/** The word that switched, as written, and its 1-based line. */
export interface IsoSwitch {
  code: string;
  line: number;
}

const switches = (codes: CodeDb): boolean => codes.codes.some((entry) => entry.sets?.language === 'iso');

/** Walks `lines`; `block` is called for a block behind a switch, and `true` from it ends the walk. */
function walk(lines: readonly string[], cp: CompiledProfile, codes: CodeDb, block: (line: number) => boolean): IsoSwitch | null {
  const codesTo = (language: 'iso' | 'native'): string[] => codes.codes.filter((entry) => entry.sets?.language === language).map((entry) => normalizeCode(entry.code));
  const iso = codesTo('iso');
  if (iso.length === 0) return null;
  const native = codesTo('native');
  // The number of each code: a line without one is not read word by word.
  const numbers = iso.map((code) => code.replace(/^\D+/, ''));
  let switched: IsoSwitch | null = null;
  for (let i = 0; i < lines.length; i++) {
    if (switched === null && !numbers.some((number) => lines[i].includes(number))) continue;
    for (const token of tokenizeLine(lines[i], cp).tokens) {
      if (APART.includes(token.kind)) continue;
      const code = token.kind === 'word' ? normalizeCode(token.text) : '';
      if (iso.includes(code)) switched ??= { code: token.text, line: i + 1 };
      else if (native.includes(code)) switched = null;
      else if (switched !== null && block(i + 1)) return switched;
    }
  }
  return switched;
}

/**
 * The first word of `lines` that switches to the ISO dialect (an entry with `sets.language: 'iso'`)
 * and has a block behind it before the control is back in its own language (`G290`). With `from`,
 * only a block in that line or below it counts.
 */
export function isoSwitch(lines: readonly string[], cp: CompiledProfile, codes: CodeDb, from = 1): IsoSwitch | null {
  let found = false;
  const last = walk(lines, cp, codes, (line) => (found = line >= from));
  return found ? last : null;
}

/** The word that switched to the ISO dialect and is still in force behind the last of `lines`. */
export function isoModeAfter(lines: () => readonly string[], cp: CompiledProfile, codes: CodeDb): IsoSwitch | null {
  return switches(codes) ? walk(lines(), cp, codes, () => false) : null;
}

/**
 * The built-in commands that change speeds, by the crate's name (`Command::speeds` in
 * `commands.rs`): the tapping cycles of the ISO part are no codes of the Siemens language, and the
 * feed of a tap fits one speed only.
 */
export const SPEED_COMMANDS: readonly string[] = ['scale_speed'];

const needsSpeeds = (id: string): boolean => SPEED_COMMANDS.some((name) => id === `bundled:${name}.py`);

/**
 * Why the script `id`, shown as `script`, does not run over a program, or null when it may.
 * `lines` are the document's lines down to the last one the script gets: the switch counts above a
 * selection too, because the control reads the selection in the mode those lines left.
 */
export function isoSwitchRefusal(lines: () => readonly string[], cp: CompiledProfile, codes: CodeDb, id: string, script: string): Msg | null {
  const key = needsPositions(id) ? 'scripts.isoSwitch' : needsSpeeds(id) ? 'scripts.isoSwitchSpeeds' : null;
  // Asked before the lines are read: no other control has such a code.
  if (key === null || !switches(codes)) return null;
  const found = isoSwitch(lines(), cp, codes);
  return found === null ? null : { key, params: { script, code: found.code, line: found.line } };
}

/**
 * The text commands that would change the ISO part wrongly, and what they have to find in it.
 *
 *  - `comments`: `( … )` is a comment there and an expression in the Siemens language, and a `;`
 *    inside it starts none. Remove Comments cut `(A ; B) X6.` down to `(A`, and Convert Case
 *    changed the text of the comments it promises to leave.
 *  - `jumps`: `G71 P5 Q7` and `M99 P6` name block numbers there. Renumber left them as they were and
 *    Remove Block Numbers took the numbers they name.
 */
export const TEXT_COMMANDS: Readonly<Record<string, 'comments' | 'jumps'>> = {
  'remove-comments': 'comments',
  'convert-case': 'comments',
  renumber: 'jumps',
  'remove-block-numbers': 'jumps',
};

/**
 * Why the text command `id`, shown as `action`, does not run over the lines `startLine` to
 * `endLine` of a program, or null when it may. A command that looks for comments is refused when
 * one of these lines is in the ISO part. One that needs the jumps is refused wherever the ISO part
 * stands: a jump outside a selection can name a block inside it.
 */
export function isoTextRefusal(
  read: (first: number, last: number) => readonly string[],
  scope: { startLine: number; endLine: number; lineCount: number },
  cp: CompiledProfile,
  codes: CodeDb,
  id: string,
  action: string,
): Msg | null {
  const needs = Object.prototype.hasOwnProperty.call(TEXT_COMMANDS, id) ? TEXT_COMMANDS[id] : undefined;
  if (needs === undefined || !switches(codes)) return null;
  const found = needs === 'jumps' ? isoSwitch(read(1, scope.lineCount), cp, codes) : isoSwitch(read(1, scope.endLine), cp, codes, scope.startLine);
  if (found === null) return null;
  return { key: needs === 'jumps' ? 'transforms.isoJumps' : 'transforms.isoComments', params: { action, code: found.code, line: found.line } };
}
