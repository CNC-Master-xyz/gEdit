// A tool number gEdit cannot read: a variable or an expression (`T#5`, `T=R5`,
// `TOOL CALL Q5`), or a `T` word the profile's `tool` pattern does not read. The tool of such
// a line is not known, so nothing may be booked to the tool before it. The program map and
// the modal state read it here; the built-in commands have the same rule in the Rust crate
// (`modal.rs`, `unread_tool`).

import type { CompiledProfile } from '$lib/core/profiles/types';
import type { NcToken } from './types';

export interface UnreadTool {
  /** The tool word as written, which is what the user is shown for the tool. */
  written: string;
  /**
   * The masked line with a numbered tool word in place of the unread one, so that the trigger
   * and ignore rules read it as they read a numbered tool. The line itself where a number is
   * written.
   */
  probe: string;
  /**
   * The tool the word names when it is a call, where no manual page says whether it is one
   * (`toolCall.unsettled`: `G180 T0202`). The tool in use stays when it is the same.
   */
  station?: string;
}

/** The tool word of a line that `toolCall.unsettled` names and `toolCall.ignore` does not. */
function unsettledCall(masked: string, cp: CompiledProfile, tokens: readonly NcToken[] | (() => readonly NcToken[])): UnreadTool | null {
  const re = cp.re;
  const address = rulesOf(cp).address;
  // Every line comes through here, so a line without the tool address costs no pattern.
  if (re.toolUnsettled === undefined || !(masked.includes(address) || masked.includes(address.toLowerCase()))) return null;
  if (!re.toolUnsettled.test(masked) || !re.toolTrigger.test(masked) || re.toolIgnore?.test(masked) === true) return null;
  const match = re.tool.exec(masked);
  const station = match?.groups?.tool;
  if (match === null || station === undefined || station === '') return null;
  const start = match.index + match[0].lastIndexOf(station);
  const word = (typeof tokens === 'function' ? tokens() : tokens).find((token) => token.start <= start && start < token.end);
  return word === undefined ? null : { written: word.text.trim(), probe: masked, station };
}

/** A line without a tool change that takes the tool away (`toolCall.putsAway`: Okuma `TD=0 M423`). */
export function putsAway(masked: string, cp: CompiledProfile): boolean {
  if (cp.re.toolPutsAway === undefined) return false;
  const address = rulesOf(cp).address;
  return (masked.includes(address) || masked.includes(address.toLowerCase())) && cp.re.toolPutsAway.test(masked);
}

/** Long enough for every tool word a profile reads, and with no zero that an ignore rule could take for an offset. */
const PROBE_NUMBER = '1111';

const DIGITS = /^\d+$/;
const LETTERS = /^[A-Z]+$/;

interface Rules {
  /** `addresses.tool` in upper case; empty on a dialect that writes the number behind a keyword (Klartext). */
  address: string;
  /** The `T` is kept for a later line (`'same-line-or-last'`, `'last-before'`). */
  keptForLater: boolean;
  /** A cheap test for a line whose tool word may hold no number, so that only such a line is tokenized. */
  notANumber: RegExp | null;
  /** A tool word with a number. */
  aNumber: RegExp | null;
  /** The tool address with letters behind it (`TDG=`, `TL=`), where the line itself changes the tool. */
  aNamedWord: RegExp | null;
  /** `syntax.variables`, global, for the keyword form. */
  variables: RegExp | null;
}

const RULES = new WeakMap<CompiledProfile, Rules>();

function rulesOf(cp: CompiledProfile): Rules {
  let rules = RULES.get(cp);
  if (rules === undefined) {
    const address = (cp.profile.addresses?.tool ?? '').toUpperCase();
    const escaped = address.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    const toolFrom = cp.profile.toolCall?.toolFrom;
    const variables = cp.re.variables;
    const value = ['[=#\\["]', '[+-](?!\\s*[\\d.])', ...(variables ? [`(?:${variables.source})`] : [])].join('|');
    rules = {
      address,
      keptForLater: toolFrom === 'same-line-or-last' || toolFrom === 'last-before',
      notANumber: address === '' ? null : new RegExp(`${escaped}\\d*(?:\\[[^\\]]*\\])?\\s*(?:${value})`, cp.flags),
      aNumber: address === '' ? null : new RegExp(`${escaped}\\s*[+-]?\\.?\\d`, cp.flags),
      aNamedWord: address === '' || toolFrom !== 'same-line' ? null : new RegExp(`${escaped}[A-Z]+\\s*=`, cp.flags),
      variables: variables ? new RegExp(variables.source, `${cp.flags.replace(/[gy]/g, '')}g`) : null,
    };
    RULES.set(cp, rules);
  }
  return rules;
}

/** True when the profile's `tool` pattern reads a tool number on the line. */
function patternReads(masked: string, cp: CompiledProfile): boolean {
  const tool = cp.re.tool.exec(masked)?.groups?.tool;
  return tool !== undefined && tool !== '';
}

/**
 * D7.7: `word` is a tool the `tool` pattern reads where it stands alone, on a control with
 * statements (`syntax.statements`): on a line where the pattern does not read it, it is an argument
 * of what stands before it (`#PCALL SUB T3`) and no tool.
 */
function isArgument(word: string, cp: CompiledProfile): boolean {
  return cp.profile.syntax?.statements !== undefined && patternReads(word, cp);
}

/**
 * The tool number of this line that gEdit cannot read, or null: the first tool word decides.
 * A caller without the line's tokens gives a function; it is asked only for a line that may
 * hold such a number, so that the program map does not tokenize every line.
 */
export function unreadTool(masked: string, cp: CompiledProfile, tokens: readonly NcToken[] | (() => readonly NcToken[])): UnreadTool | null {
  const unsettled = unsettledCall(masked, cp, tokens);
  if (unsettled !== null) return unsettled;
  const rules = rulesOf(cp);
  if (rules.address === '') return unreadArgument(masked, cp, rules);
  if (typeof tokens !== 'function') return unreadWord(masked, cp, rules, tokens);
  const maybe =
    rules.notANumber!.test(masked) || rules.aNamedWord?.test(masked) === true || (rules.keptForLater && rules.aNumber!.test(masked) && !patternReads(masked, cp));
  return maybe ? unreadWord(masked, cp, rules, tokens()) : null;
}

/** `T#5`, `T=R5`, `T="ROUGH_"<<R1`, or a `T` with a number the `tool` pattern does not read. */
function unreadWord(masked: string, cp: CompiledProfile, rules: Rules, tokens: readonly NcToken[]): UnreadTool | null {
  if (!tokens.some((token) => token.kind === 'word' && (token.address ?? '').toUpperCase().startsWith(rules.address))) return null;
  const words = tokens.filter((token) => token.kind !== 'whitespace');
  const isOperator = (at: number, text: string): boolean => words[at]?.kind === 'operator' && words[at].text === text;
  const isValue = (at: number): boolean => words[at]?.kind === 'variable' || words[at]?.kind === 'expression';
  const addressOf = (at: number): string => (words[at].kind === 'word' ? (words[at].address ?? '').toUpperCase() : '');
  const hasNumber = (at: number): boolean => words[at].value !== null && words[at].value !== undefined;
  // Where the value of a tool word ends, and where the whole word ends; null for a word that has none.
  const endsOf = (at: number): { to: number; end: number } | null => {
    const token = words[at];
    if (hasNumber(at)) return { to: token.end, end: token.end };
    if (token.valueText !== undefined) {
      let last = at;
      while (isOperator(last + 1, '<')) {
        while (isOperator(last + 1, '<')) last++;
        if (last + 1 < words.length) last++;
      }
      return { to: token.end, end: words[last].end };
    }
    // `T#[#1]`, `T=#5`: the value is a token of its own.
    const adjacent = isValue(at + 1) && words[at + 1].start === token.end;
    let last: number;
    if (adjacent) last = at;
    else if (isOperator(at + 1, '=') && at + 2 < words.length) last = at + 1;
    else return null;
    last++;
    while (isValue(last + 1) && words[last + 1].start === words[last].end) last++;
    return { to: words[last].end, end: words[last].end };
  };
  const textOf = (at: number, end: number): string => masked.slice(words[at].start, end).trim();

  // Okuma lathe `TL=050607`, `TDG=010012`: the words with letters behind the address that call a tool.
  const calls = namedCalls(words, addressOf, masked, cp, rules);
  if (calls.length > 0) {
    const plain = words.flatMap((_, at) => (addressOf(at) === rules.address && endsOf(at) !== null ? [at] : []));
    // One of them alone, or more: the first number counts. Next to a plain `T` word
    // (`T0202 TL=050607`) no manual says which tool the control takes, so neither counts.
    if (plain.length === 0 && patternReads(masked, cp)) return null;
    const written = [...plain, ...calls].sort((a, b) => a - b).map((at) => textOf(at, endsOf(at)?.end ?? words[at].end));
    let probe = masked;
    for (const at of plain.reverse()) probe = probe.slice(0, words[at].start) + rules.address + PROBE_NUMBER + probe.slice(endsOf(at)!.to);
    return { written: written.join(' '), probe };
  }

  for (let at = 0; at < words.length; at++) {
    const token = words[at];
    const found = addressOf(at);
    if (!found.startsWith(rules.address)) continue;
    // Sinumerik `T1=…`: the tool of spindle 1.
    const numbered = found !== rules.address && DIGITS.test(found.slice(rules.address.length)) && token.text.includes('=');
    if (found !== rules.address && !numbered) continue;
    if (hasNumber(at)) {
      // A number. Only a profile that keeps the `T` for a later line has to know that its
      // pattern cannot read it: else it would keep the tool before.
      if (!rules.keptForLater || patternReads(masked, cp) || isArgument(masked.slice(token.start, token.end), cp)) return null;
      return { written: textOf(at, token.end), probe: masked };
    }
    const value = token.valueText;
    const quoted = value !== undefined && value.length >= 2 && value.startsWith('"') && value.endsWith('"');
    if (quoted && !isOperator(at + 1, '<')) return null;
    const ends = endsOf(at);
    if (ends === null) continue;
    // `T1111`, however the word was written (`T=V5`, `T1=R5`).
    const probe = masked.slice(0, token.start) + rules.address + PROBE_NUMBER + masked.slice(ends.to);
    if (!patternReads(probe, cp) && isArgument(rules.address + PROBE_NUMBER, cp)) return null;
    return { written: textOf(at, ends.end), probe };
  }
  return null;
}

/**
 * The words of the tool address with letters behind it that make their line a tool line
 * (Okuma lathe `TL=050607`, `TDG=010012`): with every tool word taken out the trigger does not
 * match, with this one alone it does. So `MT=1 TDG=0012`, which only prepares, is none.
 */
function namedCalls(words: readonly NcToken[], addressOf: (at: number) => string, masked: string, cp: CompiledProfile, rules: Rules): number[] {
  if (rules.aNamedWord === null) return [];
  const toolWords = words.flatMap((_, at) => (words[at].kind === 'word' && addressOf(at).startsWith(rules.address) ? [at] : []));
  const named = toolWords.filter((at) => addressOf(at) !== rules.address && LETTERS.test(addressOf(at).slice(rules.address.length)));
  if (named.length === 0) return [];
  const triggers = (kept: number): boolean => {
    let line = masked;
    for (const at of toolWords) {
      const { start, end } = words[at];
      if (at !== kept) line = line.slice(0, start) + ' '.repeat(end - start) + line.slice(end);
    }
    return cp.re.toolTrigger.test(line);
  };
  return triggers(-1) ? [] : named.filter(triggers);
}

/** Klartext `TOOL CALL Q5`: a variable where the tool call's trigger wants the number. */
function unreadArgument(masked: string, cp: CompiledProfile, rules: Rules): UnreadTool | null {
  const variables = rules.variables;
  if (variables === null || cp.re.toolTrigger.test(masked)) return null;
  const trigger = cp.re.toolTrigger;
  variables.lastIndex = 0;
  for (let variable = variables.exec(masked); variable !== null; variable = variables.exec(masked)) {
    const start = variable.index;
    const end = start + variable[0].length;
    if (end <= start) break;
    const probe = masked.slice(0, start) + PROBE_NUMBER + masked.slice(end);
    const call = trigger.exec(probe);
    if (call !== null && call.index <= start && call.index + call[0].length > start) {
      return { written: masked.slice(call.index, end).trim(), probe };
    }
  }
  return null;
}
