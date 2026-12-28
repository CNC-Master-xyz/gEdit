// Data entry blocks: the part of a program where the block-number address carries data
// (`syntax.blockNumber.dataEntry`). Pure, no Monaco and no stores.
//
// On a Fanuc control `G10 L52` starts parameter entry and `G11` ends it. In between
// `N1420 P1 R20000` means parameter 1420, not block 1420, so a renumber that rewrites the
// `N` writes the program into the wrong parameters. Other `L` values enter other data the
// same way (pitch error compensation, tool management). The profile says which code, which
// word and which values open the mode, and which code ends it; nothing here knows a dialect.
//
// The tokenizer is not changed by this: `N1420` at the head of such a line stays a
// `blockNumber` token. Whoever **writes or counts** block numbers asks this module first.
//
// The rules:
//
//  - The opening block (`G10` with `L52`, plain numbers only: a variable proves nothing and
//    opens nothing) is an ordinary block. The mode is on behind it. A code in a comment is
//    a comment token, so `(G10 L52)` opens nothing.
//  - Every line behind it is **inside**, up to and including the line with the end code: the
//    control still reads that line in the mode. A line inside is left as it is written.
//  - A program marker (`%`, `O1234`), or any line the profile starts a program with
//    (`program.start`), is outside and ends a data entry that has no end code. Without one it runs to the end of the text: a line left without a
//    number is seen, a changed parameter number is not.
//
// What a line does to the mode does not depend on the lines above it (it opens, it ends, or
// it does nothing), so a caller that stands in the middle of a program may also look
// **upwards** for the nearest line that does something (`dataEntryAfter`) and gets the
// answer a walk from the top gives.
//
// The twin in the crate is `src-tauri/crates/gedit-nc/src/data_entry.rs`; both are held to
// `tests/fixtures/data-entry/cases.json`.
//
// Cost: a profile without the declaration costs one lookup per run. With it, a line costs
// one pass over its tokens and no object of its own.

import type { CompiledProfile } from '$lib/core/profiles/types';
import { isProgramStartLine, type LineReader } from './blockNumbering';
import { tokenizeLine } from './tokenizer';
import type { NcToken } from './types';

/** `syntax.blockNumber.dataEntry`, taken apart once per compiled profile. */
export interface DataEntryRule {
  /** The address and the number of the opening code (`G`, 10) and of the end code (`G`, 11). */
  open: { address: string; value: number };
  end: { address: string; value: number };
  /** The word beside the opening code, and the values of it that open the mode. */
  word: string;
  values: ReadonlySet<number>;
  /** The codes as the profile writes them, for a message. */
  openText: string;
  endText: string;
  /** Finds every line that may hold one of the two codes: a cheap test in front of the tokenizer. */
  candidate: RegExp;
}

/** What one line is, and what holds behind it. */
export interface DataEntryStep {
  /** The line stands in a data entry (the end line included): its `N` is no block number. */
  inside: boolean;
  /** The mode is on for the line below. */
  after: boolean;
}

const OUTSIDE: DataEntryStep = Object.freeze({ inside: false, after: false });
const OPENING: DataEntryStep = Object.freeze({ inside: false, after: true });
const INSIDE: DataEntryStep = Object.freeze({ inside: true, after: true });
const LAST: DataEntryStep = Object.freeze({ inside: true, after: false });

const RULES = new WeakMap<CompiledProfile, DataEntryRule | null>();

const CODE = /^([A-Za-z]+)(\d+)$/;
/** A plain number: digits, a point with nothing but zeros behind it allowed (`52`, `052`, `52.`). */
const PLAIN = /^\d+(?:\.0*)?$/;

/** The data entry rule of a profile, or null where `N` is always a block number. */
export function dataEntryOf(cp: CompiledProfile): DataEntryRule | null {
  const known = RULES.get(cp);
  if (known !== undefined) return known;
  const rule = readRule(cp);
  RULES.set(cp, rule);
  return rule;
}

function readRule(cp: CompiledProfile): DataEntryRule | null {
  const blockNumber = cp.profile.syntax?.blockNumber;
  const decl = blockNumber?.dataEntry;
  // A block number without an address (a leading integer) is nothing a data line could carry.
  if (decl === undefined || decl === null || blockNumber?.mode === 'leading-integer') return null;
  const upper = (text: string): string => (cp.flags === '' ? text : text.toUpperCase());
  const open = CODE.exec(String(decl.code));
  const end = CODE.exec(String(decl.end));
  if (open === null || end === null || !Array.isArray(decl.values)) return null;
  const digits = (text: string): string => String(Number(text));
  return {
    open: { address: upper(open[1]), value: Number(open[2]) },
    end: { address: upper(end[1]), value: Number(end[2]) },
    word: upper(String(decl.word)),
    values: new Set(decl.values),
    openText: decl.code,
    endText: decl.end,
    // The address and the number, blanks and leading zeros between them, no digit behind.
    candidate: new RegExp(`(?:${open[1]}\\s*0*${digits(open[2])}|${end[1]}\\s*0*${digits(end[2])})(?!\\d)`, cp.flags),
  };
}

/** The value of `token` when it is a word of `address` with a plain number, else null. */
function plainValueOf(token: NcToken, address: string): number | null {
  if (token.kind !== 'word' || token.address !== address || token.valueText === undefined) return null;
  return PLAIN.test(token.valueText) ? Number(token.valueText) : null;
}

/** True when the line carries the end code. */
export function endsEntry(tokens: readonly NcToken[], rule: DataEntryRule): boolean {
  for (const token of tokens) if (plainValueOf(token, rule.end.address) === rule.end.value) return true;
  return false;
}

/**
 * True when the line opens a data entry and does not end it again. The word is looked for
 * first: it is rare (`L`), the address of the code (`G`) is on most lines.
 */
function opensEntry(tokens: readonly NcToken[], rule: DataEntryRule): boolean {
  let word = false;
  for (const token of tokens) {
    const value = plainValueOf(token, rule.word);
    if (value !== null && rule.values.has(value)) word = true;
  }
  if (!word) return false;
  let code = false;
  for (const token of tokens) if (plainValueOf(token, rule.open.address) === rule.open.value) code = true;
  return code && !endsEntry(tokens, rule);
}

/** True for a program marker (`%`, `O1000`), and for any line the profile starts a program with. */
function leavesEntry(line: string, tokens: readonly NcToken[], cp: CompiledProfile): boolean {
  for (const token of tokens) {
    if (token.kind === 'whitespace') continue;
    if (token.kind === 'programMarker') return true;
    break;
  }
  return isProgramStartLine(line, cp);
}

/** Letters, digits, a block skip and blanks: no program marker but a program number starts with one. */
const NO_MARK = /^\s*(?:[A-Za-z0-9/#]|$)/;

/** `leavesEntry` for a caller that has the text only: a line of words is answered without the tokenizer. */
function leavesEntryOf(line: string, cp: CompiledProfile): boolean {
  return NO_MARK.test(line) ? isProgramStartLine(line, cp) : leavesEntry(line, tokenizeLine(line, cp).tokens, cp);
}

/**
 * One line of a walk from the top: `on` is whether the mode was on before it (`after` of the
 * line above), `tokens` are the line's own. The answer is one of four shared objects.
 */
export function dataEntryStep(on: boolean, line: string, tokens: readonly NcToken[], cp: CompiledProfile, rule: DataEntryRule): DataEntryStep {
  if (!on || leavesEntry(line, tokens, cp)) return opensEntry(tokens, rule) ? OPENING : OUTSIDE;
  return endsEntry(tokens, rule) ? LAST : INSIDE;
}

/** `dataEntryStep` for a caller that has the text only: most lines are answered without the tokenizer. */
export function dataEntryStepOf(on: boolean, line: string, cp: CompiledProfile, rule: DataEntryRule): DataEntryStep {
  if (!on && !rule.candidate.test(line)) return OUTSIDE;
  return dataEntryStep(on, line, tokenizeLine(line, cp).tokens, cp, rule);
}

/**
 * What a line does to a data entry, whatever stands above it: `open` and `end` as the words say, `leave` for a line
 * that starts a program (it stands in none and ends one that has no end code), `restart` for a line that does so and
 * opens one itself. For a caller that keeps an answer for each line and splices it (`core/profiles/outline.ts`).
 */
export type DataEntryEffect = 'open' | 'end' | 'leave' | 'restart';

/** The effect of one line, or null for a line that changes nothing (nearly all): the text answers those. */
export function dataEntryEffectOf(line: string, cp: CompiledProfile, rule: DataEntryRule): DataEntryEffect | null {
  const candidate = rule.candidate.test(line);
  const leaves = leavesEntryOf(line, cp);
  if (!candidate) return leaves ? 'leave' : null;
  const { tokens } = tokenizeLine(line, cp);
  const opens = opensEntry(tokens, rule);
  if (leaves) return opens ? 'restart' : 'leave';
  return opens ? 'open' : endsEntry(tokens, rule) ? 'end' : null;
}

/** Whether the mode is on behind 1-based `line`, as somebody knows it who has read the program (the modal index). */
export interface KnownDataEntry {
  line: number;
  open: boolean;
}

/** The nearest line at or above `line` whose answer is known, or null. */
export type KnownDataEntryReader = (line: number) => KnownDataEntry | null;

/**
 * Whether the mode is on behind 1-based `line`: from there upwards, the nearest line that
 * opens or ends it answers, and a program start below an opening block ends it too.
 *
 * The look upwards has no limit, because the `N` a key press would write into a long data entry is
 * a parameter number. In a program without data entries that is every line above (about 20 ms at
 * line 153,000), too much for a key press, so whoever is asked per key gives `known`: the modal
 * index has an answer every thousand lines, and only the lines below that one are read.
 */
export function dataEntryAfter(read: LineReader, line: number, cp: CompiledProfile, known?: KnownDataEntryReader): boolean {
  const rule = dataEntryOf(cp);
  if (rule === null) return false;
  const base = known?.(line) ?? null;
  const top = base === null ? 0 : Math.max(0, Math.min(base.line, line));
  /** Open since line `n`, unless a program starts below it. */
  const lasts = (n: number): boolean => {
    for (let m = n + 1; m <= line; m++) if (leavesEntryOf(read(m), cp)) return false;
    return true;
  };
  for (let n = line; n > top; n--) {
    const text = read(n);
    if (!rule.candidate.test(text)) continue;
    const { tokens } = tokenizeLine(text, cp);
    if (endsEntry(tokens, rule)) return false;
    if (opensEntry(tokens, rule)) return lasts(n);
  }
  return base !== null && base.open && lasts(top);
}

/**
 * For a reader that goes through a program from its first line: takes the lines one after the other and says of
 * each whether it stands in a data entry, so its `N` is no block number and its words are no program words.
 */
export function dataEntryWalk(cp: CompiledProfile): (line: string) => boolean {
  const rule = dataEntryOf(cp);
  if (rule === null) return () => false;
  let on = false;
  return (line) => {
    const step = dataEntryStepOf(on, line, cp, rule);
    on = step.after;
    return step.inside;
  };
}

/** Whether 1-based `line` stands in a data entry, for a reader that stands in the middle of a program. */
export function inDataEntry(read: LineReader, line: number, cp: CompiledProfile): boolean {
  const rule = dataEntryOf(cp);
  if (rule === null || line <= 1) return false;
  return dataEntryStepOf(dataEntryAfter(read, line - 1, cp), read(line), cp, rule).inside;
}

/** The first and the last row of a data entry, and whether its end code was missing. */
export interface DataEntryRegion {
  first: number;
  last: number;
  /** The last row carries the end code. */
  closed: boolean;
}

/**
 * The data entries of a run, collected row by row for the results table: one entry for each,
 * however many lines it has.
 */
export class DataEntryRegions {
  readonly list: DataEntryRegion[] = [];
  private open: DataEntryRegion | null = null;

  /** Takes the step of `row`; rows come in ascending order. */
  add(row: number, step: DataEntryStep): void {
    if (!step.inside) {
      this.open = null;
      return;
    }
    if (this.open === null) {
      this.open = { first: row, last: row, closed: false };
      this.list.push(this.open);
    }
    this.open.last = row;
    if (!step.after) {
      this.open.closed = true;
      this.open = null;
    }
  }
}
