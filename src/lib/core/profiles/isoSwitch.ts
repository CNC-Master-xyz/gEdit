// D7.6: a Sinumerik program with a part in the ISO dialect of the control (`G291`, `G290`).
//
// In such a part the control reads Fanuc-style code. The document has one profile, and the
// Siemens profile reads the words, the codes and the comments of that part as something else
// (`G04 X2.` is a dwell there, `( … )` a comment, `G84` a tap), so a command that would change
// such a program wrongly refuses it:
//
//  - the built-in commands that need the positions, and Scale Spindle Speeds. The crate decides
//    it (`program_refusal` and `iso_refusal` in `run.rs`), for every way into a command; the
//    functions here find the same part, so that the app can say it before it opens the form.
//  - the text commands that have to find the comments, the words or the jumps (`TEXT_COMMANDS`).
//  - Edit Cycle and the templates, at a cursor in that part (`isoPartAt`).
//
// Compare refuses nothing: it reads the lines of that part as ISO mode does (`isoLinesOf`, `isoTokens`).
// What only shows the program leaves the part unread and says so (5d-54): the hover and the
// completion (`isoPartAtLine`), the program map (`OutlineIndex`, `unread`), and the tool list
// (`iso_lines` in `run.rs`).
//
// The model, the same here and in `iso_parts` of `run.rs`; `tests/fixtures/iso-switch.json` holds
// the two to each other. Pages: ISO turning and ISO milling, 840D sl / 828D (2012), and the 840D sl
// programming manual.
//
//  - A line is in an ISO part when it stands behind a `G291` and before the next `G290`.
//  - It is in one too when it stands above the first `G290` of a program that has no `G291` above
//    that `G290`, has a code block there, and one of these lines carries a mark of the ISO dialect
//    (`marked`): the control came up in ISO mode by machine data (ISO turning p. 7). Without a mark
//    the lines are Siemens code: a Siemens program may write a `G290` anywhere, and nothing else
//    in the text tells the two apart. A program that starts with `PROC` starts in the Siemens
//    language (ISO milling p. 136), so nothing above is ISO.
//  - 5d-55: the machine can say that the control starts in ISO mode (`modal.language`, the variant
//    `startLanguage` of the Sinumerik profiles). Every program without a `PROC` is then in an ISO
//    part from its first line to its first `G290`, without a mark, and as a whole when it has none.
//    The setting on the control is machine data 20150, entry 46: G group 47, 1 = `G290`,
//    2 = `G291` (NC programming, 840D sl (2020), p. 1304; the entries count from 0, ISO milling p. 174).
//  - In an ISO part round brackets hold a comment, nested ones too (ISO turning p. 11). A code in
//    round brackets switches nothing in either language: a switch stands alone in its block (p. 8).
//  - A block skip in front of a switch: the control reads the block or not (ISO milling p. 11). A
//    skipped `G291` counts as a switch, and a skipped `G290` ends no part, so the lines behind it
//    still count as ISO code. Only when the `G291` of the part has the same skip level does it end
//    the part: the control then skips both or none.
//  - A program ends the ISO part of the one above it: `%_N_…_MPF`, `PROC NAME`, a section tag. In
//    which language the next one starts is machine data; without the setting above it is taken for
//    the Siemens language.
//  - On a machine that starts in ISO mode a program may also start with a head of the ISO dialect:
//    `O0002`, `:0002`, or a line that begins with `%` (tape mark, `%MPF200`). The start language
//    counts again at a program end (MD20150: ISO milling, 840D sl / 828D / 802D sl (2009), p. 168-169), so
//    the lines behind the first such head behind `M30`, `M2`, `M17`, `RET` or `M99` are ISO code
//    again. Code behind a program end without a head stays in its program: a Siemens program may jump
//    there. In Siemens code `:20` is a main block, so it needs the program end in front; `O0002` and
//    `%` are nothing there and start a program without one, too.
//  - A block with nothing but the program end or the return (`M30`, `M02`, `M17`, `RET`, `M99`
//    without a `P`) means the same in both languages. A part that holds nothing else stops nothing:
//    the macro of ISO milling p. 137 and the subprograms of p. 139 switch right before their end.

import type { Msg } from '$lib/app/types';
import { normalizeCode } from '$lib/core/codes/lookup';
import type { CodeDb } from '$lib/core/codes/types';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { NcToken, TokenKind } from '$lib/core/nc/types';
import { needsPositions } from './positionsUnread';
import type { CompiledProfile } from './types';

/** What stands in a block and is no part of what it does. */
const APART: readonly TokenKind[] = ['blockNumber', 'skip', 'comment', 'whitespace'];

/**
 * The word that switched, as written, and its 1-based line. `code` is null when the machine starts
 * in ISO mode and the program has no `G290`: `line` is then the first line of the part.
 */
export interface IsoSwitch {
  code: string | null;
  line: number;
}

/** One part of a program in the ISO dialect. The lines are 1-based. */
export interface IsoPart extends IsoSwitch {
  /** The part starts with its program and stands above `code`, the first `G290`; otherwise below `code`, a `G291`. */
  above: boolean;
  /** The lines of the part: from the `G291` on, or from the first line of the program on. */
  first: number;
  last: number;
  /** The first line with something of the ISO dialect in it; null: nothing but program ends. */
  block: number | null;
}

/** What a line of an ISO part holds: a block, a comment in round brackets only, or neither. */
type Holds = 'block' | 'comment' | 'nothing';

/** A tag line that starts or ends a section of a file with several programs (`<PROG_BEGIN_C1>`). */
const SECTION_TAG = /^\s*<[^<>]*>\s*$/;
const PROC = /^\s*(?:N\d+\s*)?PROC(?![A-Z0-9_])/i;
/** Nothing but skip marks and a block number. */
const EMPTY_BLOCK = /^\s*(?:(?:\/\s*\d?|N\d+)\s*)*$/i;
/** The program end or the return, a tape mark, or a program number, with nothing else in the block. */
const PROGRAM_FRAME = /^\s*(?:(?:\/\s*\d?|N\d+)\s*)*(?:M\s*0*(?:2|17|30|99)|RET|%|[O:]\d+)\s*$/i;

/**
 * `line` as ISO mode reads it: its code without the comments in round brackets and behind a `;`,
 * whether there is a comment in round brackets, and whether a `;` stands inside one.
 */
function isoReading(line: string): { code: string; bracket: boolean; inner: boolean } {
  let code = '';
  let depth = 0;
  let bracket = false;
  let inner = false;
  for (const c of line) {
    if (depth === 0 && c === ';') break;
    if (c === '(') {
      depth++;
      bracket = true;
    } else if (depth === 0) code += c;
    // A blank for the comment, so that the words beside it do not run together.
    else if (c === ')' && --depth === 0) code += ' ';
    else if (c === ';') inner = true;
  }
  return { code, bracket, inner };
}

/** The return of the ISO dialect; the other program ends are in the profile. */
const ISO_RETURN = 'M99';
/** A program number of the ISO dialect at the head of a block, and one that can be a Siemens main block. */
const PROGRAM_NUMBER = /^O\s*\d+(?!\d|\s*[=:])/i;
const MAIN_NUMBER = /^:\s*\d/;
/** Skip marks and a block number at the head of a block. */
const BLOCK_HEAD = /^\s*(?:(?:\/\s*\d?|N\d+)\s*)*/i;
/** What a bracket of the Siemens language stands behind: a name, a letter without a number, an operator, a comma. */
const NATIVE_BEFORE = /(?:[A-Z_]{2}\w*|_\w*|[A-Z]|[-+*/<>=,])\s*$/i;
/** A jump and a loop of an ISO macro, whose bracket holds a comment: `GOTO100(BACK)`, `WHILE[…]DO1(LOOP)`. */
const MACRO_BEFORE = /(?:(?<![A-Z_])GOTO|\]\s*DO)\s*\d+\s*$/i;
/** A call with arguments that opens the block: `L10(5)`. */
const CALL_BEFORE = /^L\d+\s*$/i;

/**
 * Whether a line of an ISO part has a string or a round bracket of the Siemens language: `MSG("A")`,
 * `CYCLE81(50,0,1,-5)`, `X=AC(10)`, `R1=R2*(R3+1)`. gEdit takes such a line for ISO code where the
 * machine starts in ISO mode and a Siemens program does not say so, and behind a skipped `G291`. A
 * comment behind a plain word (`M30(END)`, `G0X10(ROUGH)`) is no such bracket. Where a line can be
 * both (`END1(LOOP)`, `POPEN(A)`), it is taken for the Siemens language: Compare then shows the bracket.
 */
function writtenNative(line: string): boolean {
  const head = BLOCK_HEAD.exec(line)?.[0].length ?? 0;
  let depth = 0;
  for (let i = head; i < line.length; i++) {
    const c = line[i];
    if (c === ')') depth = Math.max(0, depth - 1);
    else if (c === '(') {
      const before = line.slice(head, i);
      if (depth === 0 && ((NATIVE_BEFORE.test(before) && !MACRO_BEFORE.test(before)) || CALL_BEFORE.test(before))) return true;
      depth++;
    } else if (depth === 0) {
      if (c === ';') return false;
      if (c === '"') return true;
    }
  }
  return false;
}

/** A line read as a whole, so that nothing of it gets lost. */
const wholeLine = (line: string): NcToken[] => [{ kind: 'unknown', text: line, start: 0, end: line.length }];

/** `:12` is a program number in ISO mode, and no main block of the Siemens language. */
const isoNumber = (token: NcToken): NcToken => (token.kind === 'blockNumber' && !/^N/i.test(token.text) ? { ...token, kind: 'unknown' } : token);

/**
 * The tokens of a line of an ISO part (5d-56): the comments of ISO mode as comments, and what is
 * left read word by word. A line where a comment stands inside a word is one `unknown` token, so
 * that nothing of it gets lost. A line that is written in the Siemens language (`writtenNative`) has
 * no comment in round brackets, only one behind a `;`.
 */
export function isoTokens(line: string, cp: CompiledProfile): NcToken[] {
  if (writtenNative(line)) return cutsBracket(line, cp) ? wholeLine(line) : tokenizeLine(line, cp).tokens.map(isoNumber);
  const comments: { start: number; end: number }[] = [];
  let depth = 0;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (depth === 0 && c === ';') {
      comments.push({ start: i, end: line.length });
      break;
    }
    if (c === '(' && depth++ === 0) comments.push({ start: i, end: line.length });
    else if (c === ')' && depth > 0 && --depth === 0) comments[comments.length - 1].end = i + 1;
  }
  let code = line;
  for (const { start, end } of comments) code = code.slice(0, start) + ' '.repeat(end - start) + code.slice(end);
  const out: NcToken[] = [];
  const piece = (kind: TokenKind, start: number, end: number): void => {
    if (end > start) out.push({ kind, text: line.slice(start, end), start, end });
  };
  let next = 0;
  for (const token of tokenizeLine(code, cp).tokens) {
    if (token.kind !== 'whitespace') {
      out.push(isoNumber(token));
      continue;
    }
    let at = token.start;
    for (; next < comments.length && comments[next].start < token.end; next++) {
      const { start, end } = comments[next];
      if (start < at || end > token.end) break;
      piece('whitespace', at, start);
      piece('comment', start, end);
      at = end;
    }
    piece('whitespace', at, token.end);
  }
  return next === comments.length ? out : wholeLine(line);
}

function holds(line: string): Holds {
  const { code, bracket } = isoReading(line);
  if (EMPTY_BLOCK.test(code)) return bracket ? 'comment' : 'nothing';
  return PROGRAM_FRAME.test(code) ? 'nothing' : 'block';
}

/**
 * A skip mark, a blank, or one letter with a number: what a block of the ISO dialect is made of. The
 * chamfer and the corner radius have a comma in front (ISO milling p. 25-26).
 */
const PLAIN = /\s+|\/\d?|(,\s*(?=[CR]))?([A-Z])\s*([-+]?(?:\d+\.?\d*|\.\d+))/y;

/** The codes of `isoMarks` with the words of which their block writes one. */
function marksOf(codes: CodeDb): Map<string, Set<string>> {
  const marks = new Map<string, Set<string>>();
  for (const { codes: group, words } of codes.codes.flatMap((entry) => (entry.sets?.language === 'iso' ? (entry.isoMarks ?? []) : []))) {
    for (const code of group) marks.set(code, new Set([...(marks.get(code) ?? []), ...words]));
  }
  return marks;
}

/**
 * Whether a line holds something that the ISO dialect writes and the Siemens language does not.
 * Pages: ISO milling and ISO turning, 840D sl / 828D (2012); Siemens language: NC programming
 * fundamentals, 840D sl / 828D (2013).
 *
 *  - `#`: a macro variable there (list manual of the system variables, 2012, p. 436); not in the
 *    character set of the Siemens language (p. 44-45).
 *  - `(` at the start of a block or behind plain words: a comment (ISO milling p. 10). In the
 *    Siemens language it stands behind a name, `=` or an operator (p. 38, 44), and behind `L10`.
 *  - `O1234` first in the block: a program number. The letter is free in the Siemens language
 *    (p. 483), and a program called by its name alone starts with two letters or `_` (p. 33).
 *  - A G number with decimals (`G54.1`, `G12.1`; ISO milling p. 154-155): whole numbers only in the
 *    Siemens language (p. 484).
 *  - `R` with a number (`R2.`, `R-3`, `R 12.5`) in a block of plain words only: a radius, or a value of
 *    a cycle, there (ISO milling p. 10, 24, 106). In the Siemens language `R` with a number is the name
 *    of an R parameter (p. 483; job planning p. 19-21), and behind such a name stands `=`, a bracket,
 *    a comma or an operator (p. 38-39), so no block that uses one is made of plain words only. `RP=`,
 *    `RPL=`, `RND=`, `RNDM=`, `CR=` and `AR=` are other words. The exception is a machine whose builder
 *    made `R` the name of an axis or of the corner radius (MD10654; the default is `RND`, ISO milling
 *    p. 158): gEdit reads `R12.5` as the parameter `R12` there too, so refusing is right.
 *  - `,C` or `,R` with a number: a chamfer or a corner radius (ISO milling p. 25-26). In the Siemens
 *    language no comma stands in front of them (p. 26).
 *  - A code of `isoMarks` with one of its words, in a block of plain words only (ISO milling p. 118,
 *    131, 153-155; ISO turning p. 141-143). None of them is in the G groups of the Siemens language
 *    (p. 494-517); `G4` is, but with `F` or `S` only (p. 387). They need the word because a machine
 *    builder can give a free G number a meaning of its own: the manual shows `G81` as a macro
 *    (840D sl p. 214) that stands for a call, which has none of these words. A number alone
 *    (`G80`, `G49`, `G21`, `G98`) is no mark for that reason.
 */
function marked(line: string, marks: ReadonlyMap<string, ReadonlySet<string>>): boolean {
  let quoted = false;
  for (const c of line) {
    if (c === '"') quoted = !quoted;
    else if (!quoted && c === ';') break;
    else if (!quoted && c === '#') return true;
  }
  const text = line.toUpperCase();
  const words: { letter: string; number: string }[] = [];
  let corner = false;
  let at = 0;
  for (;;) {
    PLAIN.lastIndex = at;
    const found = PLAIN.exec(text);
    if (found === null) break;
    at = PLAIN.lastIndex;
    corner ||= found[1] !== undefined;
    if (found[2] !== undefined && found[2] !== 'N') words.push({ letter: found[2], number: found[3] });
  }
  const call = words.findIndex(({ letter }) => letter === 'L');
  if (text[at] === '(') return call < 0;
  if (at < text.length && text[at] !== ';') return false;
  if (corner) return true;
  return words.some(({ letter, number }, i) => {
    if (letter === 'O') return i === 0 && /^\d+$/.test(number);
    if (letter === 'R') return true;
    if (letter === 'G' && /\.\d/.test(number)) return true;
    const needs = marks.get(normalizeCode(`${letter}${number}`));
    // `L10 P3 M98`: the P belongs to the call in front.
    return needs !== undefined && (call < 0 || call > i) && words.some((word, j) => j !== i && needs.has(word.letter));
  });
}

/** The tokens of a block outside round brackets, without its number, skip marks and comments. */
function wordsOf(text: string, cp: CompiledProfile): NcToken[] {
  let depth = 0;
  return tokenizeLine(text, cp).tokens.filter((token) => {
    if (token.text === '(') depth++;
    else if (token.text === ')') depth = Math.max(0, depth - 1);
    else return depth === 0 && !APART.includes(token.kind);
    return false;
  });
}

const codesTo = (codes: CodeDb, language: 'iso' | 'native'): string[] => codes.codes.filter((entry) => entry.sets?.language === language).map((entry) => normalizeCode(entry.code));

/** Whether the control has a code that switches to the ISO dialect: Sinumerik. Asked before any line is read. */
export const switches = (codes: CodeDb): boolean => codes.codes.some((entry) => entry.sets?.language === 'iso');

/** The level of the block skip in `text`, the part of a block in front of a word: `/` is `/0` (ISO milling p. 11). */
const skipLevel = (text: string): string | null => {
  const skip = /\/\s*(\d?)/.exec(text);
  return skip && (skip[1] || '0');
};

/** What `isoParts` finds in a document. The lines are 1-based. */
interface IsoReading {
  /** The ISO parts, in order. */
  parts: IsoPart[];
  /** The lines the programs start at. */
  programs: number[];
  /** The lines with a `G290` or `G291`. */
  switched: number[];
}

/** The ISO parts of a whole document. */
export function isoParts(lines: readonly string[], cp: CompiledProfile, codes: CodeDb): IsoReading {
  const iso = codesTo(codes, 'iso');
  const native = codesTo(codes, 'native');
  const parts: IsoPart[] = [];
  const programs = [1];
  const switched: number[] = [];
  // The number of each code: a line without one is not read word by word.
  const numbers = [...iso, ...native].map((code) => code.replace(/^\D+/, ''));
  // `G290(BACK)` without a blank reads as a call of that name.
  const codeOf = (token: NcToken): string => (token.kind === 'word' ? normalizeCode(token.text) : token.kind === 'call' ? normalizeCode(token.address ?? '') : '');
  const switchOf = (token: NcToken): 'iso' | 'native' | null => {
    const code = codeOf(token);
    return iso.includes(code) ? 'iso' : native.includes(code) ? 'native' : null;
  };
  const maySwitch = (line: string): boolean => numbers.some((number) => line.includes(number));
  // The first switch of a document is read in the Siemens language, so a document without one ends here.
  // With a machine that starts in ISO mode every program is read.
  const startsIso = cp.profile.modal?.language === 'iso';
  if (iso.length === 0 || (!startsIso && !lines.some((line) => maySwitch(line) && wordsOf(line, cp).some((token) => switchOf(token) !== null)))) return { parts, programs, switched };

  /** Whether the last block above line `i` (from 0) holds a program end or a return. */
  const endsAbove = (i: number, iso: boolean): boolean => {
    let last = i - 1;
    while (last >= 0 && EMPTY_BLOCK.test(isoReading(lines[last]).code)) last--;
    if (last < 0) return false;
    return wordsOf(iso ? isoReading(lines[last]).code : lines[last], cp).some((token) => {
      const code = codeOf(token) || token.text;
      return code === ISO_RETURN || cp.re.programEnd.some((re) => re.test(code));
    });
  };
  /** The head of the ISO dialect that line `i` (from 0) starts a program with, on a machine that starts in ISO mode; `iso`: the lines above are ISO code. */
  const isoHead = (i: number, iso: boolean): 'tape' | 'number' | null => {
    if (!startsIso || !/[%:O]/i.test(lines[i])) return null;
    const block = isoReading(lines[i]).code.replace(BLOCK_HEAD, '');
    const alone = block.startsWith('%') || PROGRAM_NUMBER.test(block);
    if (!alone && !MAIN_NUMBER.test(block)) return null;
    // Within ISO code a head changes nothing until the program has ended: `%`, then `O0001`.
    if (!(alone && !iso) && !endsAbove(i, iso)) return null;
    return block.startsWith('%') ? 'tape' : 'number';
  };

  const starts = [cp.re.header, ...cp.re.programStart, SECTION_TAG].filter((re) => re !== undefined);
  let open: IsoPart | null = null;
  /** The skip level of the `G291` that `open` starts with; null: the control reads it always. */
  let skippedAt: string | null = null;
  // Until its first switch, a program may be one the control reads in ISO mode from the start.
  let unknown = true;
  const close = (last: number): void => {
    // Nothing stands above a `G290` in the first line, or between two program headers.
    if (open !== null && (!open.above || open.first <= last)) parts.push({ ...open, last });
    open = null;
  };
  /** Opens the part that a program behind line `at` starts with, on a machine that starts in ISO mode. */
  const startInIso = (at: number): void => {
    open = { code: null, line: at + 1, above: true, first: at + 1, last: at, block: null };
    skippedAt = null;
    unknown = false;
  };
  if (startsIso && !starts.some((re) => lines[0].search(re) === 0)) startInIso(0);
  const marks = marksOf(codes);
  // The lines above a `G290` are looked at when one comes: most programs have none, and this runs
  // for every hover. `seen`: the first line (from 0) not looked at yet; `block`: the first code block.
  const above: { seen: number; block: number | null; iso: boolean } = { seen: 0, block: null, iso: false };
  const lookAbove = (end: number): void => {
    for (; above.seen < end; above.seen++) {
      const line = lines[above.seen];
      if (above.block === null && holds(line) === 'block') above.block = above.seen + 1;
      above.iso ||= marked(line, marks);
    }
  };
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const at = i + 1;
    const head = isoHead(i, open !== null);
    if (head === 'tape' || starts.some((re) => line.search(re) === 0)) {
      close(i);
      programs.push(at);
      unknown = !PROC.test(line);
      Object.assign(above, { seen: at, block: null, iso: false });
      if (startsIso && unknown && at < lines.length) startInIso(at);
      continue;
    }
    if (head === 'number') {
      // Code can stand behind the number, so the part starts with this line.
      close(i);
      programs.push(at);
      startInIso(i);
    }
    if (maySwitch(line)) {
      // An ISO block is read without its comments; what is left are words both languages have.
      const text = open === null ? line : isoReading(line).code;
      for (const token of wordsOf(text, cp)) {
        const to = switchOf(token);
        const skip: string | null = to === null ? null : skipLevel(text.slice(0, token.start));
        const code: string = token.kind === 'call' ? token.text.slice(0, token.text.indexOf('(')).trim() : token.text;
        if (to !== null) switched.push(at);
        if (to === 'iso') {
          if (open === null) {
            open = { code, line: at, above: false, first: at, last: at, block: null };
            skippedAt = skip;
          } else if (skip !== skippedAt) skippedAt = null;
        } else if (to === 'native') {
          const part = open as IsoPart | null;
          if (part !== null && part.code === null) open = { ...part, code, line: at };
          if (open === null && unknown) lookAbove(i);
          if (open === null && unknown && above.iso && above.block !== null) {
            // The first line behind the head of the program.
            const start = programs.length > 1 ? programs[programs.length - 1] + 1 : 1;
            open = { code, line: at, above: true, first: start, last: i, block: above.block };
            skippedAt = null;
          } else if (open === null && skip !== null) continue;
          if (skip === null || skip === skippedAt) {
            close(i);
          }
        } else {
          if (open !== null) open.block ??= at;
          continue;
        }
        unknown = false;
      }
    } else if (open !== null) {
      if (open.block === null && holds(line) !== 'nothing') open.block = at;
    }
  }
  close(lines.length);
  return { parts, programs, switched };
}

/** The ISO parts of the programs that the lines `from` to `to` are in. */
function partsOf({ parts, programs }: IsoReading, from: number, to: number): IsoPart[] {
  const start = programs.filter((line) => line <= from).pop() ?? 1;
  const end = programs.find((line) => line > Math.max(from, to)) ?? Infinity;
  return parts.filter((part) => part.line >= start && part.line < end);
}

/**
 * The ISO part that keeps the lines `from` to `to` of a document from being read as Siemens code:
 * the first one of their program that starts in them or above them. It counts above a selection
 * too, because the control reads the selection with what that part left behind. A part below them
 * does not count.
 */
export function isoSwitch(lines: readonly string[], cp: CompiledProfile, codes: CodeDb, from = 1, to = lines.length): IsoPart | null {
  return partsOf(isoParts(lines, cp, codes), from, to).find((part) => part.block !== null && part.block <= to) ?? null;
}

/**
 * The ISO part that a block written behind line `at` would stand in, whatever that part holds.
 * `lines` is the whole document. Behind the head of a program whose first part is ISO is in it.
 */
export function isoPartAt(lines: () => readonly string[], at: number, cp: CompiledProfile, codes: CodeDb): IsoPart | null {
  if (!switches(codes)) return null;
  return isoParts(lines(), cp, codes).parts.find((part) => (part.above ? part.first - 1 : part.first) <= at && at <= part.last) ?? null;
}

/** The ISO part among `parts` that line `at` is written in. The `G291` and the `G290` themselves are read. */
export function isoPartAtLine(parts: readonly IsoPart[], at: number): IsoPart | null {
  return parts.find((part) => (part.above ? part.first : part.first + 1) <= at && at <= part.last) ?? null;
}

/**
 * The built-in commands that change speeds, by the crate's name (`Command::speeds` in
 * `commands.rs`): the tapping cycles of the ISO part are no codes of the Siemens language, and the
 * feed of a tap fits one speed only.
 */
export const SPEED_COMMANDS: readonly string[] = ['scale_speed'];

/** Whether the script `id` is a built-in command that changes speeds. */
export const needsSpeeds = (id: string): boolean => SPEED_COMMANDS.some((name) => id === `bundled:${name}.py`);

/**
 * The key of a text about an ISO part: it names the code the part stands below (`G291`) or above
 * (`G290`), or says that the machine starts in ISO mode and nothing switches back (`…Start`).
 */
export const isoKeyOf = (key: string, part: IsoPart): string => (part.code === null ? `${key}Start` : part.above ? `${key}Above` : key);

/** What the text of `isoKeyOf` names, for `t`. */
export const isoParams = ({ code, line }: IsoSwitch): { code: string; line: number } | Record<string, never> => (code === null ? {} : { code, line });

/**
 * Why the script `id`, shown as `script`, does not run over the lines `startLine` to `endLine`, or
 * null when it may. `lines` is the whole document: an ISO part above the first `G290` shows only
 * at that `G290`, which can stand below a selection.
 */
export function isoSwitchRefusal(lines: () => readonly string[], scope: { startLine: number; endLine: number }, cp: CompiledProfile, codes: CodeDb, id: string, script: string): Msg | null {
  const key = needsPositions(id) ? 'scripts.isoSwitch' : needsSpeeds(id) ? 'scripts.isoSwitchSpeeds' : null;
  // Asked before the lines are read: no other control has such a code.
  if (key === null || !switches(codes)) return null;
  const found = isoSwitch(lines(), cp, codes, scope.startLine, scope.endLine);
  return found === null ? null : { key: isoKeyOf(key, found), params: { script, ...isoParams(found) } };
}

/**
 * The text commands that would change the ISO part wrongly, and what they have to find in it.
 *
 *  - `comments`: `( … )` is a comment there and an expression in the Siemens language, and a `;`
 *    inside it starts none. Remove Comments cut `(A ; B) X6.` down to `(A`, and Convert Case
 *    changed the text of the comments it promises to leave.
 *  - `words`: `R2.5` is one word there and the parameter `R2` in the Siemens language. Insert
 *    Spaces wrote `R2 .5`.
 *  - `jumps`: `G71 P5 Q7` and `M99 P6` name block numbers there. Renumber left them as they were and
 *    Remove Block Numbers took the numbers they name.
 */
export const TEXT_COMMANDS: Readonly<Record<string, 'comments' | 'words' | 'jumps'>> = {
  'remove-comments': 'comments',
  'convert-case': 'comments',
  'insert-spaces': 'words',
  renumber: 'jumps',
  'remove-block-numbers': 'jumps',
};

/**
 * Whether a comment starts in an open round bracket when the line is read in the Siemens language:
 * `(PART ; REV B)`. No Siemens block is written like that, and in ISO mode it is one comment.
 */
function cutsBracket(line: string, cp: CompiledProfile): boolean {
  if (!line.includes('(')) return false;
  const comment = tokenizeLine(line, cp).tokens.find((token) => token.kind === 'comment');
  if (comment === undefined) return false;
  let depth = 0;
  for (const c of line.slice(0, comment.start).replace(/"[^"]*"/g, '')) {
    if (c === '(') depth++;
    else if (c === ')') depth = Math.max(0, depth - 1);
  }
  return depth > 0;
}

/**
 * The first line from `from` to `to` that a command for comments or words would cut inside a bracket
 * although no ISO part holds it, and the switch that says so: up to the last `G290` or `G291` of its
 * program (the `G290` that ends a part is still read in ISO mode, and above the first switch the
 * control may be in it without a mark). A program without either code has no such line.
 */
function bracketCut({ programs, switched }: IsoReading, lines: readonly string[], from: number, to: number, cp: CompiledProfile): { at: number; line: number } | null {
  for (let i = 0; i < programs.length; i++) {
    const end = programs[i + 1] ?? Infinity;
    const below = switched.filter((line) => line >= programs[i] && line < end);
    for (let at = Math.max(from, programs[i]); at <= Math.min(to, below[below.length - 1] ?? 0); at++) {
      if (cutsBracket(lines[at - 1], cp)) return { at, line: below.find((line) => line >= at)! };
    }
  }
  return null;
}

/**
 * The lines of a document that Compare reads as ISO mode does: 1 per such line (0-based), null when
 * there is none. They are the lines of the ISO parts, the `G290` that ends one (the control still
 * reads it in ISO mode), and the lines of `bracketCut`.
 */
export function isoLinesOf(lines: readonly string[], cp: CompiledProfile, codes: CodeDb): Uint8Array | null {
  if (!switches(codes)) return null;
  const { parts, programs, switched } = isoParts(lines, cp, codes);
  if (parts.length === 0 && switched.length === 0) return null;
  const out = new Uint8Array(lines.length);
  const ends = new Set(switched);
  for (const { first, last } of parts) out.fill(1, first - 1, ends.has(last + 1) ? last + 1 : last);
  for (let i = 0; i < programs.length; i++) {
    const end = programs[i + 1] ?? Infinity;
    const below = switched.filter((line) => line >= programs[i] && line < end).pop() ?? 0;
    for (let at = programs[i]; at <= below; at++) if (out[at - 1] === 0 && cutsBracket(lines[at - 1], cp)) out[at - 1] = 1;
  }
  return out.includes(1) ? out : null;
}

const JUMP = /(?:GOTO|[PQ])\s*(\d+)/gi;
const COMPUTED_JUMP = /GOTO\s*[#[]|(?<![A-Z\d])(?:M0*9[89]|G0*7[0-3])(?!\d).*[PQ]\s*[#[]/i;

/** A line of an ISO part with blanks for its comments (`isoTokens`). */
export const isoCode = (line: string, cp: CompiledProfile): string =>
  isoTokens(line, cp)
    .map(({ kind, text }) => (kind === 'comment' ? ' '.repeat(text.length) : text))
    .join('');

/**
 * The numbers that may name a block in the code of a line of an ISO part (`isoCode`), as written
 * (`G71 P50 Q60`, `M99 P60`, `GOTO 100`), or null when a jump computes its target. A `P` that means
 * something else counts too: Compare then keeps one block number more. The jumps of the Siemens
 * language (`GOTOF N50`) are found as in any other line of it.
 */
export function isoTargets(code: string): string[] | null {
  return COMPUTED_JUMP.test(code) ? null : Array.from(code.matchAll(JUMP), (match) => match[1]);
}

const TEXT_KEYS = { comments: 'transforms.isoComments', words: 'transforms.isoSpaces', jumps: 'transforms.isoJumps' } as const;

/**
 * Why the text command `id`, shown as `action`, does not run over the lines `startLine` to
 * `endLine` of a program, or null when it may. A command that looks for comments or words is
 * refused when one of these lines is in an ISO part, or holds a bracket it would cut (`bracketCut`). One that needs the jumps is refused wherever
 * an ISO part stands in the same program: a jump outside a selection can name a block inside it.
 */
export function isoTextRefusal(
  read: () => readonly string[],
  scope: { startLine: number; endLine: number },
  cp: CompiledProfile,
  codes: CodeDb,
  id: string,
  action: string,
): Msg | null {
  const needs = Object.prototype.hasOwnProperty.call(TEXT_COMMANDS, id) ? TEXT_COMMANDS[id] : undefined;
  if (needs === undefined || !switches(codes)) return null;
  const lines = read();
  const { startLine, endLine } = scope;
  const inPart = (part: IsoPart): boolean => {
    for (let at = Math.max(part.first, startLine); at <= Math.min(part.last, endLine); at++) {
      const { code, bracket, inner } = isoReading(lines[at - 1]);
      // A `;` in a comment beside a program end is cut there as well.
      if (part.block === null ? inner : bracket || at === part.block || (at !== part.line && code.trim() !== '')) return true;
    }
    return false;
  };
  const reading = isoParts(lines, cp, codes);
  const found = partsOf(reading, startLine, endLine).find((part) => (needs === 'jumps' ? part.block !== null : inPart(part)));
  if (found !== undefined) return { key: isoKeyOf(TEXT_KEYS[needs], found), params: { action, ...isoParams(found) } };
  const cut = needs === 'jumps' ? null : bracketCut(reading, lines, startLine, endLine, cp);
  return cut && { key: 'transforms.isoBracket', params: { action, line: cut.at, codeLine: cut.line } };
}

/**
 * `read` for the search for the syntax of another dialect (`contradictionRefusal`): of a program with
 * an ISO part it gives only the lines `startLine` to `endLine` when none of them is in that part; the
 * others are empty. The ISO part is written in Fanuc style (`O0815`, `#1=5`, `G71 P50 Q60`), which
 * says nothing about the Siemens lines the command changes.
 */
export function siemensLines(
  read: (first: number, last: number) => string[],
  lineCount: number,
  { startLine, endLine }: { startLine: number; endLine: number },
  cp: CompiledProfile,
  codes: CodeDb,
): (first: number, last: number) => string[] {
  if (!switches(codes) || (startLine === 1 && endLine === lineCount)) return read;
  const { parts } = isoParts(read(1, lineCount), cp, codes);
  if (parts.length === 0 || parts.some((part) => part.first <= endLine && startLine <= part.last)) return read;
  return (first, last) => read(first, last).map((line, i) => (startLine <= first + i && first + i <= endLine ? line : ''));
}
