// The grammar of Heidenhain DIN/ISO (`profile.grammar === 'heidenhain-iso'`), D7.4: the G-code
// language of the TNC controls. The facts and their manual pages are in
// `docs/planning/syntax/syntax-heidenhain-iso.md`.
//
// The words are packed like Fanuc's (`N10G01X+10`) and the vocabulary is mostly Klartext's, so
// this is neither the `iso` nor the `klartext` grammar. What it has to keep apart, and what
// decides the order of the rules:
//
//   - `( )` are the brackets of a formula, never a comment; only `;` opens one
//   - `*` ends a block and multiplies in a formula. The last one of the line is the end and has the
//     colour of the block number, one in front of anything else is an operator (5d-46).
//     `N20 * - TEXT` is a heading, by `syntax.sectionHeading`
//   - `%NAME` is the program of the first and the last block or a call, but only where the block
//     starts; behind a value `%` is the remainder of a division
//   - `L4,3` is a label call with its repeats, not the number 4.3, but only as the whole block;
//     behind `G98` an `L` names the label that is set
//   - the addresses of two and more characters (`syntax.longAddresses`) before every address of
//     one letter, or `MB40` paints a B axis and `DR-0,1` a D function
//   - `D` with one or two digits is a function code (`D01`, `D09`), like `G` and `M`, but not
//     behind a word that has a `D` of its own: the `D10` of `FL … D10` is a distance (5d-46)
//
// Monarch has no lookbehind, so everything that depends on the start of the block is a
// line-start rule with groups for what stands in front of it.

import type { CodeDb } from '$lib/core/codes/types';
import { isAddressAndVariable } from '$lib/core/profiles/addressKeyword';
import type { Profile } from '$lib/core/profiles/types';
import type { Role } from './roles';
import {
  addressNames,
  alternation,
  blockSkipPattern,
  commentMarkers,
  escapeClass,
  escapeLiteral,
  freeTextRules,
  keywordPattern,
  letterAddresses,
  lineStart,
  namesPattern,
  operatorClass,
  orderedKeywords,
  plainTextRule,
  STATE_EXIT,
  UNREAD_STATE,
  unknownStartPattern,
  unreadBlockRules,
  variablePattern,
  wholeLine,
  wordCodes,
  type GrammarRule,
  type GrammarStep,
  type MonarchGrammar,
} from './shared';

/** The letters of a function code; `D01` is the Q parameter function Klartext writes as `FN 1`. */
export const HEIDENHAIN_ISO_CODE_LETTERS = ['G', 'M', 'D'] as const;

/** The addresses of `syntax.longAddresses`, upper-cased, longest first, as the tokenizer tries them. */
export function longAddressNames(p: Profile): string[] {
  const names = (Array.isArray(p.syntax?.longAddresses) ? p.syntax.longAddresses : []).filter(
    (name): name is string => typeof name === 'string' && /^[A-Za-z][A-Za-z0-9]+_?$/.test(name),
  );
  return [...new Set(names.map((name) => name.toUpperCase()))].sort((a, b) => b.length - a.length || (a < b ? -1 : a > b ? 1 : 0));
}

/**
 * The role of a long address: an incremental axis (`IX`) is that axis, a word of the feed
 * (`FU`, `FZ`) the feed, everything else a plain value.
 */
export function longAddressRole(name: string, p: Profile): Role {
  const own = letterAddresses(p);
  const incremental = p.syntax?.incrementalPrefix?.toUpperCase();
  if (name.length === 2 && incremental !== undefined && name[0] === incremental && own.axes.includes(name[1])) return 'axis';
  if (own.feed !== null && name.length === 2 && name[0] === own.feed) return 'feed';
  return 'number';
}

/**
 * `syntax.programNames` for a rule that already knows it stands at the start of the block: the
 * pattern without the lookbehinds behind its `%`, which Monarch could not match.
 */
function programNamePattern(p: Profile): string | null {
  const source = p.syntax?.programNames;
  if (typeof source !== 'string' || source === '') return null;
  return source.replace(/^%\(\?:(?:\(\?<=(?:\\.|[^()\\])*\)\|?)+\)/, '%');
}

/** The state behind a word that has a `D` of its own (`ownWords` in the database: `FL`, `BLK FORM CYLINDER`). */
const OWN_D_STATE = 'ownD';

/** The keywords of the profile whose entry in the database takes a `D` word: a distance or a diameter there, no function. */
export function wordsWithOwnD(p: Profile, db: CodeDb): string[] {
  const own = new Set(db.codes.filter((entry) => entry.ownWords?.some((word) => word.toUpperCase() === 'D')).map((entry) => entry.code.toUpperCase()));
  return orderedKeywords(p).filter((word) => own.has(word.toUpperCase()));
}

/** Builds a `heidenhain-iso` grammar: the rules of `root` in the order Monarch tries them, and the state of a block that is not read. */
export function heidenhainIsoGrammar(p: Profile, db: CodeDb): MonarchGrammar['tokenizer'] {
  const rules: GrammarRule[] = [];
  /** The rules that paint a word of the tokenizer as a keyword, and what takes their place in a block that is not read. */
  const words = new Map<GrammarRule, GrammarRule>();
  const marks = [p.syntax?.decimalSeparator ?? '.', p.syntax?.decimalSeparatorAlt].filter(
    (mark): mark is '.' | ',' => typeof mark === 'string' && mark.length === 1,
  );
  const markClass = escapeClass(marks.join(''));
  const point = `[${markClass}]`;
  const unsigned = `(?:\\d+${point}?\\d*|${point}\\d+)`;
  const variables = variablePattern(p);
  /** What may stand behind an address: a number or a Q parameter, with a sign or without. */
  const value = variables === null ? `[+-]?${unsigned}` : `[+-]?(?:${unsigned}|${variables})`;

  // 1 heading, 2 comment (it leaves a `~` behind it alone), 3 continuation, 4 string
  const heading = p.syntax?.sectionHeading;
  if (typeof heading === 'string' && heading !== '') rules.push([wholeLine(heading), 'section']);
  const continuation = p.syntax?.continuation;
  const continued = typeof continuation === 'string' && continuation !== '' ? continuation : null;
  for (const marker of commentMarkers(p)) {
    const start = escapeLiteral(marker.start);
    if (marker.end !== null) {
      const end = escapeLiteral(marker.end);
      rules.push([`${start}[\\s\\S]*?${end}`, 'comment'], [`${start}[\\s\\S]*$`, 'comment']);
      continue;
    }
    if (continued !== null) rules.push([`${start}.*?(?=\\s*(?:${continued}))`, 'comment']);
    rules.push([`${start}.*$`, 'comment']);
  }
  if (continued !== null) rules.push([continued, 'operator']);
  rules.push(['"[^"]*"', 'string'], ['"[^"]*$', 'string']);
  // 5d-46: the block end, as `closesBlock` finds it: nothing behind it but a comment or `~`.
  const end = p.syntax?.blockEnd;
  if (typeof end === 'string' && end !== '') {
    const behind = ['$', ...commentMarkers(p).map((marker) => escapeLiteral(marker.start)), ...(continued === null ? [] : [continued])].join('|');
    rules.push([`${escapeLiteral(end)}(?=\\s*(?:${behind}))`, 'blockNumber']);
  }

  // 5 what stands at the start of the block and nowhere else. Every way to write the skip mark and
  // the block number is a rule of its own: two runs of blanks with only an optional part between
  // them would share one long run in every possible way (G8 M8).
  type Part = readonly [source: string, role: GrammarStep];
  const blank: Part = ['\\s*', ''];
  const prefix = namesPattern([p.syntax?.blockNumber?.prefix ?? 'N']) ?? 'N';
  const number: Part = [`${prefix}\\s*\\d+`, 'blockNumber'];
  const skip = blockSkipPattern(p);
  const mark: Part | null = skip === null ? null : [skip.pattern, 'skip'];
  const blockStart = (parts: readonly Part[], behind = ''): void => {
    rules.push([lineStart(`${parts.map(([source]) => `(${source})`).join('')}${behind}`), parts.map(([, role]) => role)]);
  };

  const programName = programNamePattern(p);
  if (programName !== null) {
    // The tokenizer looks back over at most two blanks for the block number, and over one for
    // the skip mark or the start of the line.
    const name: Part = [programName, 'programMarker'];
    const near: Part = [`${prefix}\\d{1,8}`, 'blockNumber'];
    if (mark !== null) {
      blockStart([blank, near, blank, mark, ['\\s?', ''], name]);
      blockStart([blank, mark, blank, near, ['\\s{0,2}', ''], name]);
      blockStart([blank, mark, ['\\s?', ''], name]);
    }
    blockStart([blank, near, ['\\s{0,2}', ''], name]);
    blockStart([['\\s?', ''], name]);
  }
  // The last block without its `%`: `N99999999 PLATE G71 *`. The name is no row of words.
  blockStart([blank, [`${prefix}9{6}(?:99)?`, 'blockNumber'], ['\\s', ''], ['(?!%)[^\\s*;]+', '']], '(?=\\s+G7[01](?!\\d))');
  // The label call, whole: `L4,3` is label 4, three more times.
  const ends = ['\\*', '$', ...commentMarkers(p).map((marker) => escapeLiteral(marker.start))].join('|');
  const call: Part = ['L\\s*(?:\\d+|"[^"]*")\\s*,\\s*\\d+', 'section'];
  const heads: readonly (readonly Part[])[] = [
    ...(mark === null ? [] : [[blank, mark, blank, number], [blank, number, blank, mark], [blank, mark]]),
    [blank, number],
  ];
  for (const head of [...heads, []]) blockStart([...head, blank, call], `(?=\\s*(?:${ends}))`);
  // 5d-31: a block that begins with letters gEdit does not know (`ABC S500`), in front of the rules
  // of the head alone, which would leave nothing to know the start of the block by.
  const longNames = longAddressNames(p);
  const unknownStart = unknownStartPattern(p, value, [variables, longNames.length === 0 ? null : `(?:${longNames.join('|')})(?:\\s*${value}|(?![A-Za-z_]))`]);
  if (unknownStart !== null) for (const head of [...heads, []]) blockStart([...head, blank, [unknownStart, { token: '', next: UNREAD_STATE }]]);
  for (const head of heads) blockStart(head);

  // 6 the text the control keeps and does not execute: the dialog name behind a cycle number, a
  // path. The patterns that look back (the last block) and the label call have their rules above.
  const texts = (p.syntax?.freeText ?? []).filter((source) => !source.includes('(?<=') && !source.startsWith('L'));
  rules.push(...freeTextRules({ ...p, syntax: { ...p.syntax, freeText: texts } }, new Set(orderedKeywords(p))));

  // 7 keywords; a signed number behind one is its value (`SIN -30`), not a subtraction.
  // `SQ5` is the speed in Q5 and no keyword, except behind an operator, as the tokenizer reads it.
  const doubtful = alternation(orderedKeywords(p).filter((word) => isAddressAndVariable(word, p)).map(keywordPattern));
  if (doubtful !== null) rules.push([`([=*/^(,+-])(\\s*)(${doubtful})(\\s*)(${unsigned})`, ['operator', '', 'keyword', '', 'number']]);
  const ownD = alternation(wordsWithOwnD(p, db).map(keywordPattern));
  if (ownD !== null) {
    const rule: GrammarRule = [`${ownD}(?![A-Za-z])`, { token: 'keyword', next: OWN_D_STATE }];
    rules.push(rule);
    words.set(rule, [rule[0], 'keyword']);
  }
  const keywords = alternation(orderedKeywords(p).map((word) => `${keywordPattern(word)}${isAddressAndVariable(word, p) ? '(?!\\d)' : ''}`));
  if (keywords !== null) {
    rules.push([`(${keywords})(\\s*)([+-]${unsigned})`, ['keyword', '', 'number']]);
    rules.push([`${keywords}(?![A-Za-z])`, 'keyword']);
  }

  // 8 the label that is set, `G98 L4` and `G98 L "SLOT"` (the name is a string of its own)
  rules.push(['(G\\s*98)(\\s*)(L\\s*\\d+|L(?=\\s*"))', ['gcode', '', 'section']]);

  // 9 the long addresses. One that ends in a digit takes no unsigned number directly behind it
  // (`DR20` is `DR` with 20), one that ends in a letter is not the start of a longer word.
  const long = longNames;
  const codeWords = new Set(wordCodes(db, HEIDENHAIN_ISO_CODE_LETTERS));
  const pushLong = (names: readonly string[], role: Role): void => {
    const numbered = names.filter((name) => /\d$/.test(name));
    const lettered = names.filter((name) => !/\d$/.test(name));
    const spaced = `\\s*${value}`;
    if (numbered.length > 0) rules.push([`${alternation(numbered)}(?![\\d${markClass}])(?:${spaced}|)`, role]);
    if (lettered.length > 0) rules.push([`${alternation(lettered)}(?:${spaced}|(?![A-Za-z_+-]))`, role]);
  };
  const pattern = alternation(long);
  if (pattern !== null) {
    const pushWord = (source: string): void => {
      const rule: GrammarRule = [source, 'keyword'];
      rules.push(rule);
      words.set(rule, [source, '']);
    };
    pushWord(`${pattern}[+-](?!${unsigned}${variables === null ? '' : `|${variables}`})`); // DR+ and DR-, the direction of an arc
    const codes = long.filter((name) => codeWords.has(name));
    if (codes.length > 0) pushWord(`${alternation(codes)}(?!\\s*${value})(?![A-Za-z_+-])`); // MB MAX
    // Longest first over all roles, so a role never takes the head of a longer name.
    for (let i = 0; i < long.length; ) {
      const role = longAddressRole(long[i], p);
      let end = i;
      while (end < long.length && longAddressRole(long[end], p) === role) end++;
      pushLong(long.slice(i, end), role);
      i = end;
    }
  }

  // 10 plain text, behind the long addresses (`DIST+5` is no text of four letters), then the
  // code letters
  const plainText = plainTextRule(p, keywords);
  if (plainText !== null) rules.push(plainText);
  rules.push([`G\\s*\\d{1,3}(?!\\d)`, 'gcode'], [`M\\s*\\d{1,3}(?!\\d)`, 'mcode']);
  const functionCode: GrammarRule = [`D\\s*\\d{1,2}(?![\\d${markClass}])`, 'gcode'];
  rules.push(functionCode);

  // 11 to 15 the addresses the profile gives a meaning, then the rest of the database. An axis
  // and the tool may stand without a value (`G28 X Y`, `T "MILL"`).
  const address = (names: readonly string[], role: Role, bare = false): void => {
    const source = namesPattern(names);
    if (source !== null) rules.push([`${source}(?:\\s*${value}${bare ? '|(?![A-Za-z_])' : ''})`, role]);
  };
  const own = letterAddresses(p);
  if (own.tool) address([own.tool], 'tool', true);
  address(own.axes, 'axis', true);
  address(own.arcCenter, 'arcCenter');
  if (own.feed) address([own.feed], 'feed');
  if (own.spindle) address([own.spindle], 'spindle');
  if (variables !== null) rules.push([variables, 'variable']);
  const used = [own.tool, own.feed, own.spindle, ...own.axes, ...own.arcCenter, ...long].filter((name): name is string => typeof name === 'string');
  const rest = addressNames(db, used).filter((name) => variables === null || !new RegExp(`^(?:${variables})$`, 'i').test(`${name}1`));
  address(rest, 'number');

  // 16 the sign of a number that has no address: behind `=`, a bracket or an operator it
  // belongs to the number (`Q201=-15`), behind a value it is the operator.
  rules.push([`([=*/^(,<>])(\\s*)([+-]${unsigned})`, ['operator', '', 'number']]);
  // 16b two or three letters that touch and are no long address (four and more are plain text): the
  // tokenizer reads them one by one, so the `MB` of `XMB40` is no retract distance. The last one
  // takes the number; in front of it only a row of axes has a colour (`G28 XYZ`).
  const lettersOf = (names: readonly string[]): string => [...new Set(names.filter((name) => /^[A-Za-z]$/.test(name)))].join('');
  const last = (letters: string, role: Role, digits: string = value): void => {
    if (letters !== '') rules.push([`([A-Za-z]{1,2})([${letters}]\\s*${digits})`, ['', role]]);
  };
  last('G', 'gcode', '\\d{1,3}(?!\\d)');
  last('M', 'mcode', '\\d{1,3}(?!\\d)');
  if (own.tool) last(lettersOf([own.tool]), 'tool');
  last(lettersOf(own.axes), 'axis');
  last(lettersOf(own.arcCenter), 'arcCenter');
  if (own.feed) last(lettersOf([own.feed]), 'feed');
  if (own.spindle) last(lettersOf([own.spindle]), 'spindle');
  last(lettersOf(rest), 'number');
  if (lettersOf(own.axes) !== '') rules.push([`[${lettersOf(own.axes)}]{2,3}(?![A-Za-z_])`, 'axis']);
  rules.push(['[A-Za-z]{2,3}(?![A-Za-z_])', '']);

  rules.push([unsigned, 'number']);
  // The line of a table: `G53 #5`, `FUNCTION CORRDATA TCS #1`.
  rules.push(['#(?=\\s*\\d)', 'number']);
  const operators = operatorClass(p, '[]');
  if (operators !== null) rules.push([operators, 'operator']);
  rules.push(['\\s+', '']);

  const states: MonarchGrammar['tokenizer'] = { root: rules };
  if (ownD !== null) {
    const here = rules.filter((rule) => !rule[0].startsWith('^') && rule !== functionCode);
    states[OWN_D_STATE] = [STATE_EXIT, ...here.map((rule): GrammarRule => (Array.isArray(rule[1]) || typeof rule[1] === 'string' ? rule : [rule[0], 'keyword']))];
  }
  if (unknownStart !== null) states[UNREAD_STATE] = unreadBlockRules(rules, words);
  return states;
}
