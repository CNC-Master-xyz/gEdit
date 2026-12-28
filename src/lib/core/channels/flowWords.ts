// The jump and loop forms the wait-code check reads from the tokens of a line, pure (5c-11).
//
// `computeFlow` and `computeJumpLines` (`app/outlineService.ts`) read them, and `mayDecideJumps`
// (jumpCache.ts) has to know every one of them: a line it calls irrelevant is not read again.

import type { NcToken } from '$lib/core/nc/types';
import type { CompiledProfile } from '$lib/core/profiles/types';

type Tok = Pick<NcToken, 'kind' | 'address' | 'text' | 'valueText'>;

/** The keywords that open (`WHILE`, `DO`, `FOR`, `LOOP`, `REPEAT`) or close (`END`, `ENDWHILE`, `ENDFOR`, `ENDLOOP`, `UNTIL`) a loop. */
const LOOP_KEYWORDS = new Set(['WHILE', 'DO', 'FOR', 'LOOP', 'REPEAT', 'END', 'ENDDO', 'ENDWHILE', 'ENDFOR', 'ENDLOOP', 'UNTIL']);
/** The keyword of a token without the `$` that some controls write in front of it (Fagor `$FOR`, `$ENDDO`). */
const loopWord = (address: string): string => address.toUpperCase().replace(/^\$/, '');
/** The same words where the profile does not list them (Okuma), also without the blank (`DO1`, `END1`): one name for the tokenizer. */
const LOOP_NAME = /^(?:WHILE|DO|(?:DO|END)[1-9])$/i;

/**
 * Does the line start or end a structured loop? Read from the keyword tokens, so a comment or a
 * string never counts. On an Okuma the loop is `WHILE […] DO m` … `END m`, m = 1 to 3, and `DO m`
 * alone repeats without end (OSP-P300 special functions LG32-164-R30, p. 658 to 659, option user
 * macro 3). The Okuma profile has `END` only, because a keyword more changes which blocks the position
 * commands take; the other words count at the head of the block, where no variable stands alone.
 */
export function isLoopLine(tokens: readonly Tok[]): boolean {
  if (tokens.some((tok) => tok.kind === 'keyword' && tok.address !== undefined && LOOP_KEYWORDS.has(loopWord(tok.address)))) return true;
  const head = tokens.find((tok) => tok.kind !== 'whitespace' && tok.kind !== 'skip' && tok.kind !== 'blockNumber');
  return head !== undefined && head.kind === 'unknown' && LOOP_NAME.test(head.text);
}

/**
 * Sinumerik `GOTOS`: back to the start of the program, when a signal of the machine says so
 * (840D sl programming manual BS.000504, p. 101; DB21,… DBX384.0). The text does not say how often.
 */
export function jumpsToStart(tokens: readonly Tok[]): boolean {
  return tokens.some((tok) => (tok.kind === 'call' || tok.kind === 'unknown' || tok.kind === 'keyword') && tok.valueText === undefined && tok.text.toUpperCase() === 'GOTOS');
}

/** A label of the Fanuc 0i-F Plus: a letter or `_` first, at most 31 characters (B-64694EN, p. 458). */
const BRACKET_LABEL = /^\[\s*([A-Z_][A-Z0-9_]{0,30})\s*\]$/i;

/** The word `head` with a bracket behind it: the two tokens, and the name as the flow keys it (`LBL[NAME]`), null for one that is no label. */
export interface BracketWord<T> {
  word: T;
  bracket: T;
  name: string | null;
}

/**
 * `LGOTO[NAME]` and `LBL[NAME]` of the Fanuc 0i-F Plus (B-64694EN, p. 458 to 459): the jump to the
 * block with that label. The profile does not list the two words, so the tokenizer reads a name and
 * a bracket.
 */
export function bracketWords<T extends Tok>(tokens: readonly T[], head: 'LGOTO' | 'LBL'): BracketWord<T>[] {
  const out: BracketWord<T>[] = [];
  for (let i = 0; i + 1 < tokens.length; i++) {
    const word = tokens[i];
    if (word.kind !== 'unknown' || word.text.toUpperCase() !== head) continue;
    const bracket = tokens[i + 1].kind === 'whitespace' ? tokens[i + 2] : tokens[i + 1];
    if (bracket === undefined || bracket.kind !== 'expression') continue;
    const m = BRACKET_LABEL.exec(bracket.text);
    out.push({ word, bracket, name: m === null ? null : `LBL[${m[1].toUpperCase()}]` });
  }
  return out;
}

/** A name in brackets inside a bracket: Fagor `$GOTO [PART]`, `#RPT [[A],[B],3]`. */
const BRACKET_NAME = /\[\s*([A-Z0-9_]+)\s*\]/gi;

/**
 * The bracketed names of a line, as the tokenizer keys a label that is written so (`[PART]`). They are
 * targets only on a line that a reference rule of the profile matches and only where the program has
 * such a label; the caller looks both up (5d-49).
 */
export function bracketTargets(tokens: readonly Tok[]): string[] {
  return tokens.flatMap((tok) => (tok.kind === 'expression' ? [...tok.text.matchAll(BRACKET_NAME)].map((m) => `[${m[1].toUpperCase()}]`) : []));
}

const PART = /(?<![A-Z0-9_])CALL\s+BLOCK(?![A-Z0-9_])/i;
const PART_LABELS = /(?<![A-Z0-9_])CALL\s+BLOCK\s+("?)([A-Z_][A-Z0-9_]*)\1\s+TO\s+("?)([A-Z_][A-Z0-9_]*)\3\s*$/i;

/**
 * Sinumerik `CALL BLOCK s TO e` without a program name: runs the part between two labels of this
 * program (840D sl programming manual BS.000504, p. 199 to 200). The two names, or null for each
 * when they are written in another way; null when the line holds no such call. With a program name
 * (`CALL "SUB" BLOCK …`) it is a call like any other. `masked`: the line without its comments.
 */
export function partCall(masked: string): { from: string | null; to: string | null } | null {
  if (!PART.test(masked)) return null;
  const m = PART_LABELS.exec(masked);
  return m === null ? { from: null, to: null } : { from: m[2].toUpperCase(), to: m[4].toUpperCase() };
}

/** What a name stands for in the program's text ([`textValues`]): the only text it is given, or null. */
export type TextValues = ReadonlyMap<string, string | null>;

/**
 * Which of `names` are variables of the program, and the text each holds: the one string constant
 * it is given everywhere (`DEF STRING[20] A="L1"`, `A="L1"`), null where it is something else, more
 * than one text or only declared. A name without an entry is no variable the text shows.
 */
export function textValues(masked: readonly string[], names: ReadonlySet<string>): TextValues {
  const out = new Map<string, string | null>();
  if (names.size === 0) return out;
  const uses = [...names].map((name) => ({ name, re: new RegExp(`(?<![A-Z0-9_$])${name}(?![A-Z0-9_])\\s*(=(?!=)\\s*(?:"([^"]*)"\\s*(?=$|,))?)?`, 'gi') }));
  for (const line of masked) {
    const declares = /^\s*(?:N\d+\s+)?(?:DEF|PROC|EXTERN)(?![A-Z0-9_])/i.test(line);
    for (const { name, re } of uses) {
      re.lastIndex = 0;
      for (let m = re.exec(line); m !== null; m = re.exec(line)) {
        if (m[1] === undefined) {
          if (declares && !out.has(name)) out.set(name, null);
          continue;
        }
        const text = m[2] === undefined ? null : m[2].toUpperCase();
        out.set(name, out.has(name) && out.get(name) !== text ? null : text);
      }
    }
  }
  return out;
}

/** Whether a line holds one of the forms above that is no keyword of its profile (`mayDecideJumps`). */
export function hasFlowWord(tokens: readonly Tok[]): boolean {
  return isLoopLine(tokens) || jumpsToStart(tokens) || bracketWords(tokens, 'LGOTO').length > 0 || bracketWords(tokens, 'LBL').length > 0;
}

/** Whether the control of `cp` reads `M99` as the end of a subprogram that a jump target may follow (the Fanuc family). */
export const knowsM99 = (cp: CompiledProfile): boolean => (cp.profile.numbering?.references ?? []).some((rule) => rule.program === 'caller');
