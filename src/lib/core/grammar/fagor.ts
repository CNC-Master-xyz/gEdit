// The grammar of the Fagor text language (`profile.grammar === 'fagor'`), D7.7: the CNC 8065 and
// 8070. The facts and their manual pages are in `docs/planning/syntax/syntax-fagor.md`.
//
// The words are packed like Fanuc's and `( )` is a comment, but nothing else is: `;` opens one too,
// `#` and `$` start the statements of the control's own language, and `P12` is a parameter that may
// stand behind any address. What decides the order of the rules:
//
//   - a comment over several lines (`#COMMENT BEGIN` … `#COMMENT END`) is the one state of this
//     grammar that outlives its line. The two statements count only where a block starts, like in
//     the tokenizer, so they are line-start rules with groups for what stands in front of them
//   - the name behind `LL`, `L` or `#CALL` is no row of words (`LL SLOT_X5`), and only where the
//     block starts: `L2` in a `G82` is a word of the cycle
//   - `S1.POS` and the variables before every address, `X2=` before `X2`
//   - `M3.S1` is one function: the point ties the spindle to it
//   - `NR3` and `POS24` before the addresses of one letter
//
// Monarch has no lookbehind, so everything that depends on the start of the block is a
// line-start rule.

import type { Profile } from '$lib/core/profiles/types';
import type { Role } from './roles';
import {
  alternation,
  blockSkipPattern,
  commentMarkers,
  escapeLiteral,
  keywordPattern,
  letterAddresses,
  lineStart,
  namesPattern,
  nonCapturing,
  numberPattern,
  operatorClass,
  orderedKeywords,
  plainTextRule,
  variablePattern,
  type GrammarEntry,
  type GrammarRule,
  type GrammarStep,
} from './shared';

/** The state of the lines inside a comment over several lines. */
const COMMENT_STATE = 'blockComment';

type Part = readonly [source: string, role: Role | ''];

const text = (source: unknown): string | null => (typeof source === 'string' && source !== '' ? source : null);

/** A string of the dialect: with `syntax.stringEscape` a `\"` belongs to it, unless it is the last quote mark of the line. */
function stringPattern(p: Profile): string {
  const escape = text(p.syntax?.stringEscape);
  if (escape === null) return '"[^"]*(?:"|$)';
  const sign = escapeLiteral(escape);
  return `"(?:(?!${sign})[^"]|${sign}(?!"(?=.*"))|${sign}"(?=.*"))*(?:"|$)`;
}

/** Every way a block may start, longest first: skip mark, block number, label, each one optional. */
function blockHeads(p: Profile): Part[][] {
  const blank: Part = ['\\s*', ''];
  const skip = blockSkipPattern(p);
  const prefix = namesPattern([p.syntax?.blockNumber?.prefix ?? 'N']) ?? 'N';
  const mark = text(p.syntax?.blockNumber?.targetMark);
  const number: Part = [`${prefix}\\s*\\d+${mark === null ? '' : `(?:\\s*${escapeLiteral(mark)})?`}`, 'blockNumber'];
  const label: Part = ['\\[[A-Za-z0-9]+\\]', 'section'];
  const heads: Part[][] = [];
  for (const withSkip of skip === null ? [false] : [true, false]) {
    for (const withNumber of [true, false]) {
      for (const withLabel of p.syntax?.labels === undefined ? [false] : [true, false]) {
        const parts: Part[] = [];
        if (withSkip && skip !== null) parts.push(blank, [skip.pattern, 'skip']);
        if (withNumber) parts.push(blank, number);
        if (withLabel) parts.push(blank, label);
        heads.push(parts);
      }
    }
  }
  return heads;
}

const rule = (parts: readonly Part[], last?: readonly [source: string, step: GrammarStep]): GrammarRule => [
  lineStart(`${parts.map(([source]) => `(${source})`).join('')}${last === undefined ? '' : `(${last[0]})`}`),
  [...parts.map(([, role]) => role as GrammarStep), ...(last === undefined ? [] : [last[1]])],
];

/** The state of a comment over several lines: only its closing statement, at the start of a block, ends it. */
export function fagorStates(p: Profile): Record<string, GrammarEntry[]> {
  const end = text(p.syntax?.blockComment?.end);
  if (end === null) return {};
  const close = blockHeads(p).map((head) => rule([...head, ['\\s*', '']], [nonCapturing(end), { token: 'comment', next: '@pop' }]));
  return { [COMMENT_STATE]: [...close, ['.+$', 'comment']] };
}

/** Builds the rules of a `fagor` grammar, in the order Monarch tries them. */
export function fagorRules(p: Profile): GrammarRule[] {
  const rules: GrammarRule[] = [];
  const unsigned = numberPattern(p, { signed: false });
  const variables = variablePattern(p);
  /** What may stand behind an address: a number or a parameter, with a sign or without. */
  const value = `(?:[+-]\\s*)?(?:${unsigned}${variables === null ? '' : `|${variables}`})`;
  const own = letterAddresses(p);
  const heads = blockHeads(p);
  const blank: Part = ['\\s*', ''];

  // 1 the comment over several lines; its closing statement alone is a comment as well
  const begin = text(p.syntax?.blockComment?.start);
  const end = text(p.syntax?.blockComment?.end);
  if (begin !== null && end !== null) {
    for (const head of heads) {
      rules.push(rule([...head, blank], [nonCapturing(end), 'comment']));
      rules.push(rule([...head, blank], [`${nonCapturing(begin)}.*$`, { token: 'comment', next: COMMENT_STATE }]));
    }
  }

  // 2 the text behind a statement at the start of a block: a name, a path, an axis letter
  let call: Part | null = null;
  // The bracket in the class of the name as a code, so that every bracket Monarch sees closes.
  const nameOf = (source: string, open: number): string => nonCapturing(source.slice(open + '(?<text>'.length, -1).replaceAll('\\[', '\\x5b'));
  for (const source of p.syntax?.freeText ?? []) {
    const open = source.indexOf('(?<text>');
    if (open < 0 || !source.endsWith(')')) continue;
    if (source.startsWith('(?:\\(')) {
      // `X20 LL SLOT`: a call behind other words. The words in front of it have rules of their own.
      call = [nameOf(source, open), ''];
      continue;
    }
    const statement: Part = [nonCapturing(source.slice(0, open)), 'keyword'];
    const name: Part = [nameOf(source, open), ''];
    for (const head of heads) rules.push(rule([...head, blank, statement, name]));
  }

  // 3 skip mark, block number and label
  for (const head of heads) if (head.length > 0) rules.push(rule(head));

  if (call !== null) rules.push([`(LL|#[PM]?CALL)(\\s+)(${call[0]})`, ['keyword', 'keyword', '']]);

  // 4 comments and strings, 5 program names
  for (const marker of commentMarkers(p)) {
    const start = escapeLiteral(marker.start);
    if (marker.end === null) rules.push([`${start}.*$`, 'comment']);
    else rules.push([`${start}[\\s\\S]*?${escapeLiteral(marker.end)}`, 'comment'], [`${start}[\\s\\S]*$`, 'comment']);
  }
  if (p.syntax?.strings === true) rules.push([stringPattern(p), 'string']);
  const names = text(p.syntax?.programNames);
  if (names !== null) rules.push([`(?:${names})`, 'programMarker']);

  // 6 keywords, then any other statement by its form. A signed number behind one is its value.
  const keywords = alternation(orderedKeywords(p).map((word) => `${keywordPattern(word)}${/^[A-Z]/.test(word) ? '' : '(?![A-Za-z0-9_])'}`));
  if (keywords !== null) {
    rules.push([`(${keywords})(\\s*)([+-]${unsigned})`, ['keyword', '', 'number']]);
    rules.push([`${keywords}(?![A-Za-z])`, 'keyword']);
  }
  const statements = text(p.syntax?.statements);
  if (statements !== null) rules.push([`(?:${statements})`, 'keyword']);

  // 7 variables, 8 the words written with `=`: an axis or a spindle with a digit keeps its colour
  const system = text(p.syntax?.systemVariables);
  if (system !== null) rules.push([`(?:${system})`, 'variable']);
  if (variables !== null) rules.push([variables, 'variable']);
  if (text(p.syntax?.assignment) !== null) {
    const assign = (letters: readonly (string | null)[], role: Role): void => {
      const source = namesPattern(letters.filter((letter): letter is string => letter !== null));
      if (source !== null) rules.push([`${source}\\d(?=\\s*=(?!=))`, role]);
    };
    assign(own.axes, 'axis');
    assign([own.spindle], 'spindle');
    rules.push(['G\\d+(?=\\s*=(?!=))', 'gcode'], ['[QR]1(?=\\s*=(?!=))', 'number']);
  }

  // 9 the addresses of two and more letters, then plain text
  const long = namesPattern([...(p.syntax?.longAddresses ?? [])].sort((a, b) => b.length - a.length));
  if (long !== null) rules.push([`${long}\\s*${value}`, 'number']);
  const plainText = plainTextRule(p, keywords);
  if (plainText !== null) rules.push(plainText);

  // 10 the functions, 11 the addresses. Behind each a parameter or an expression may stand; an axis
  // and the tool may stand alone (`G157 X`).
  const suffix = text(p.syntax?.codeSuffix?.pattern);
  const tied = p.syntax?.codeSuffix?.address?.toUpperCase();
  const behind = `(?:\\s*${value}|\\s*[+-]\\s*(?=\\[)|(?=\\s*\\[))`;
  for (const [letter, role] of [['G', 'gcode'], ['M', 'mcode']] as const) {
    if (suffix !== null && tied === letter) rules.push([`${letter}\\s*\\d+${nonCapturing(suffix)}`, role]);
    rules.push([`${letter}${behind}`, role]);
  }
  const address = (letters: readonly string[], role: Role, bare = false): void => {
    const source = namesPattern(letters);
    if (source !== null) rules.push([`${source}(?:${behind}${bare ? '|(?![A-Za-z_])' : ''})`, role]);
  };
  if (own.tool) address([own.tool], 'tool', true);
  address(own.axes, 'axis', true);
  address(own.arcCenter, 'arcCenter');
  if (own.feed) address([own.feed], 'feed');
  if (own.spindle) address([own.spindle], 'spindle');
  address(['N'], 'blockNumber');
  // Every other letter with a value is a word of a cycle or a parameter of a call.
  rules.push([`[A-Za-z]${behind}`, 'number']);

  // 12 a sign belongs to the number behind an operator (`P1=-5`), else it is one itself
  rules.push([`([=*/(^,<>\\x5b])(\\s*)([+-]${unsigned})`, ['operator', '', 'number']]);
  rules.push([unsigned, 'number']);
  const operators = operatorClass(p, '[]');
  if (operators !== null) rules.push([operators, 'operator']);
  rules.push(['\\s+', '']);
  return rules;
}
