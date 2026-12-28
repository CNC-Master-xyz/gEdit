// The program ends of a stretch of lines, read with the structures around them (5f-15). `cp.re.programEnd` tells
// which block can end a program; whether it does depends on where it stands: `RET` between `IF` and `ENDIF` ends
// the program only when the condition holds, and the blocks behind the `ENDIF` run otherwise.
//
// Which structures a profile has is read from its `syntax.keywords`, so a profile without them is never affected:
// - `ENDIF` (Sinumerik): `IF`/`ELSE`/`ENDIF`, `WHILE`/`ENDWHILE`, `FOR`/`ENDFOR`, `LOOP`/`ENDLOOP`, `REPEAT`/`UNTIL`
//   (840D sl NC programming 2019, p. 482-489). An `IF` with a jump in its block opens nothing, and neither does
//   `REPEAT LABEL`, the repetition of a program section.
// - `$ENDIF` (Fagor): the same with `$`, `$DO`/`$ENDDO` and `$SWITCH`/`$CASE`/`$DEFAULT`/`$ENDSWITCH`
//   (8065 programming, p. 359-365).
// - `IF` alone (Fanuc and its children, Okuma): `IF[…]THEN` with nothing behind `THEN`, up to `ENDIF`, and `DO n` to
//   `END n`. `ELSE` and `ENDIF` are words of a newer control and in no keyword list (0i-F Plus, B-64694EN, p. 461-465).
//   With one statement behind `THEN` or `ELSE` the `ENDIF` may be missing; an `ELSE` or `ENDIF` right below belongs
//   to that `IF`.
//
// A skip mark on a block of the structure (`/ELSE`) is followed as if the control skipped that block. Sinumerik does not
// skip these blocks and reports the mark (840D sl NC programming 2020, p. 477, alarm 12630).
//
// Where the structures do not match (an `ENDIF` without its `IF`), every end found is unsure rather than left out.

import type { CompiledProfile } from '$lib/core/profiles/types';
import { isProgramEndLine, isProgramStartLine, type LineReader } from './blockNumbering';
import { maskComments } from './mask';
import { blockHeadReader } from './tokenizer';

export interface ProgramEnd {
  line: number;
  /** The program ends there on every way. False: it may, and gEdit cannot tell (a skipped block, structures that do not match). */
  sure: boolean;
}

/** The structure words, by the way they are read. */
type Dialect = 'plain' | 'dollar' | 'then';

type Kind = 'IF' | 'SWITCH' | 'WHILE' | 'FOR' | 'LOOP' | 'REPEAT' | 'DO' | 'DON';

interface Frame {
  kind: Kind;
  /** The nearest end of each branch so far, or null; the last entry is the branch being read. */
  branches: (ReachingEnd | null)[];
  /** A branch without a condition was read (`ELSE`, `$DEFAULT`): one of the branches always runs. */
  otherwise: boolean;
  /**
   * The skip levels of the blocks of the structure itself (`/IF …`, `/2ENDIF`), one entry for each marked block. With
   * the switch at the machine on, the control skips these blocks, and what stands inside runs on every way.
   */
  marks: string[];
  /** The skip levels of the block that opened it, or null. */
  openSkip: string | null;
  /** The skip levels of its `ELSE` or `$DEFAULT`, or null. */
  elseSkip: string | null;
}

/** What one block does to the structures, before the blocks around it are asked. */
type Word =
  | { does: 'open' | 'close'; kind: Kind }
  /** `IF[…]THEN #1=0`: closed by itself, or by an `ELSE` or `ENDIF` right below. */
  | { does: 'single' }
  /** `single`: one statement behind the `ELSE`, so the structure ends with this block. */
  | { does: 'branch'; kind: Kind; otherwise: boolean; single: boolean };

export type StructureStep =
  /** `inElse`: the first branch was the one statement of the block above. */
  | { does: 'open'; kind: Kind; inElse: boolean }
  /** `closes`: the structure ends with this block too. */
  | { does: 'branch'; kind: Kind; otherwise: boolean; closes: boolean }
  | { does: 'close'; kind: Kind };

/** A line without one of these words is no step (the cheap look before the line is masked). */
const ANY_WORD = /IF|ELSE|WHILE|FOR|LOOP|REPEAT|UNTIL|DO|END|SWITCH|CASE|DEFAULT/i;
const WORD = /^\$?([A-Z]+)(?![A-Z0-9_])/i;
const JUMP = /(?<![A-Z0-9_])GOTO[FBCS]?(?![A-Z_])/i;
const THEN = /(?<![A-Z0-9_])THEN(?![A-Z0-9_])\s*(;?\s*\S)?/i;
const DO_LOOP = /(?<![A-Z0-9_])DO\s*\d+\s*;?\s*$/i;
const END_LOOP = /^END\s*\d+\s*;?\s*$/i;

/** These run their blocks at least once, so an end inside is an end. `DO n` without `WHILE` is one too. */
const RUNS_ONCE: ReadonlySet<Kind> = new Set<Kind>(['LOOP', 'REPEAT', 'DO']);

const CLOSES: Readonly<Record<string, Kind>> = {
  ENDIF: 'IF',
  ENDWHILE: 'WHILE',
  ENDFOR: 'FOR',
  ENDLOOP: 'LOOP',
  UNTIL: 'REPEAT',
};
const DOLLAR_CLOSES: Readonly<Record<string, Kind>> = {
  ENDIF: 'IF',
  ENDWHILE: 'WHILE',
  ENDFOR: 'FOR',
  ENDDO: 'DO',
  ENDSWITCH: 'SWITCH',
};

function dialectOf(cp: CompiledProfile): Dialect | null {
  if (cp.keywords.includes('$ENDIF')) return 'dollar';
  if (cp.keywords.includes('ENDIF')) return 'plain';
  return cp.keywords.includes('IF') ? 'then' : null;
}

/** What a block does; `body` is the masked block behind its number, label and skip mark. */
function wordOf(body: string, dialect: Dialect): Word | null {
  const word = WORD.exec(body);
  if (dialect === 'then') {
    if (END_LOOP.test(body)) return { does: 'close', kind: 'DON' };
    if (DO_LOOP.test(body)) return { does: 'open', kind: /^DO/i.test(body) ? 'DO' : 'DON' };
    const name = word?.[1].toUpperCase();
    if (name === 'ENDIF') return { does: 'close', kind: 'IF' };
    if (name === 'ELSE') return { does: 'branch', kind: 'IF', otherwise: true, single: /^ELSE\s*;?\s*\S/i.test(body.replace(/\s*;\s*$/, '')) };
    if (!/^IF(?![A-Z0-9_])/i.test(body)) return null;
    const then = THEN.exec(body.replace(/\s*;\s*$/, ''));
    if (then === null) return null;
    return then[1] === undefined ? { does: 'open', kind: 'IF' } : { does: 'single' };
  }
  if (word === null || body.startsWith('$') !== (dialect === 'dollar')) return null;
  const name = word[1].toUpperCase();
  const close = (dialect === 'dollar' ? DOLLAR_CLOSES : CLOSES)[name];
  if (close !== undefined) return { does: 'close', kind: close };
  switch (name) {
    case 'IF':
      return JUMP.test(body) ? null : { does: 'open', kind: 'IF' };
    case 'ELSE':
      return { does: 'branch', kind: 'IF', otherwise: true, single: false };
    case 'WHILE':
    case 'FOR':
      return { does: 'open', kind: name };
    case 'LOOP':
      return dialect === 'plain' ? { does: 'open', kind: 'LOOP' } : null;
    case 'REPEAT':
      return dialect === 'plain' && body.trim().length === word[0].length ? { does: 'open', kind: 'REPEAT' } : null;
    case 'ELSEIF':
      return dialect === 'dollar' ? { does: 'branch', kind: 'IF', otherwise: false, single: false } : null;
    case 'DO':
    case 'SWITCH':
      return dialect === 'dollar' ? { does: 'open', kind: name } : null;
    case 'CASE':
    case 'DEFAULT':
      return dialect === 'dollar' ? { does: 'branch', kind: 'SWITCH', otherwise: name === 'DEFAULT', single: false } : null;
    default:
      return null;
  }
}

/**
 * What each block does to the structures around it, for lines read in order (the reader remembers an `IF` with one
 * statement for the block below it). Null for a line that opens, divides and closes nothing.
 */
export function structureReader(cp: CompiledProfile): (line: string) => StructureStep | null {
  const dialect = dialectOf(cp);
  if (dialect === null) return () => null;
  const head = blockHeadReader(cp);
  let single = false;
  return (line) => {
    const above = single;
    let word: Word | null = null;
    if (ANY_WORD.test(line)) {
      const masked = maskComments(line, cp);
      word = wordOf(masked.slice(head(masked, false).end).replace(/^[\s:]+/, ''), dialect);
    }
    if (word === null) {
      if (above && maskComments(line, cp).trim() !== '') single = false;
      return null;
    }
    single = word.does === 'single' || (word.does === 'branch' && word.single);
    switch (word.does) {
      case 'single':
        return null;
      case 'open':
        return { does: 'open', kind: word.kind, inElse: false };
      case 'close':
        return above && word.kind === 'IF' ? null : { does: 'close', kind: word.kind };
      case 'branch':
        if (!above) return { does: 'branch', kind: word.kind, otherwise: word.otherwise, closes: word.single };
        return word.single ? null : { does: 'open', kind: word.kind, inElse: true };
    }
  };
}

/** A program end with what it came from. */
export interface ReachingEnd extends ProgramEnd {
  /** Every end it stands for: when all branches of an `IF` end the program, one of each branch. */
  by: readonly number[];
  /** The skip levels of the block (`skipLevelsOf`), or null. */
  skip: string | null;
}

/**
 * The levels a block head is skipped on, as their digits in order (`/3 /1` is `13`), or null without a mark. The block
 * is skipped when the switch of any of them is on. A bare `/` is the profile's `plainLevel`: `/` and `/1` are one
 * switch on Fanuc (30i-B, B-64484EN, p. 327).
 */
function skipLevelsOf(head: string, cp: CompiledProfile): string | null {
  const plain = cp.profile.syntax.blockSkip?.plainLevel ?? '0';
  const levels = new Set([...head.matchAll(/\/(\d?)/g)].map((mark) => mark[1] || plain));
  return levels.size === 0 ? null : [...levels].sort().join('');
}

/** True when a block with the levels `skip` is skipped whenever one with the levels `by` is. */
function skippedWith(skip: string | null, by: string): boolean {
  return skip !== null && [...by].every((level) => skip.includes(level));
}

export interface EndReader {
  /** The next line of the program; answers what it does to the structures. */
  read(line: number, text: string): StructureStep | null;
  /** The ends that count for a block standing right behind the lines read, in order. */
  ends(): ReachingEnd[];
  /** True while an end that `mine` picks counts for that block, or can still count behind the structures that are open. */
  pending(mine: (line: number) => boolean): boolean;
}

/**
 * Reads a program line by line and knows which ends count behind them. An end inside a structure that is closed again
 * is none, unless every branch of it has one; it is sure when all of them are. A structure that is still open holds the block behind the
 * lines read as well, so the end of the branch being read counts.
 */
export function endReader(cp: CompiledProfile): EndReader {
  const stepAt = structureReader(cp);
  const headOf = blockHeadReader(cp);
  const out: ReachingEnd[] = [];
  const frames: Frame[] = [];
  /** Every end inside a structure: unsure ones when the structures do not match. */
  const inside: ReachingEnd[] = [];
  let matches = true;

  const add = (end: ReachingEnd): void => {
    const top = frames.at(-1);
    if (top === undefined) {
      out.push(end);
      return;
    }
    const last = top.branches.length - 1;
    if (last < 0) return;
    const under = top.branches[last];
    if (!end.sure && under?.sure === true) return;
    // Two unsure ends that count under different switch states: neither is skipped with the structure.
    top.branches[last] = under && !end.sure && under.skip !== end.skip ? { ...end, skip: null } : end;
  };
  /** The ends of `frame` that count when a block of its own is skipped: those that are not skipped with it. */
  const leftOver = (frame: Frame): ReachingEnd[] =>
    frame.branches.flatMap((end) => (end && frame.marks.some((mark) => !skippedWith(end.skip, mark)) ? [{ ...end, sure: false }] : []));
  const close = (skipOfClose: string | null): void => {
    const frame = frames.pop();
    if (frame === undefined) return;
    const ends = frame.branches.filter((end) => end !== null);
    const last = frame.branches.at(-1);
    if (last && (RUNS_ONCE.has(frame.kind) || frame.otherwise) && ends.length === frame.branches.length) {
      // Every way through has an end. It is a sure one only when each of them is.
      // An `ELSE` that can be skipped without its `IF` and `ENDIF` (`IF …`, `/ELSE`, `ENDIF`) hands its blocks to the
      // branch above, and then they run only when the condition holds (5f-24).
      const { openSkip, elseSkip } = frame;
      const elseAlone = elseSkip !== null && !(skippedWith(openSkip, elseSkip) && skippedWith(skipOfClose, elseSkip));
      const skip = ends.every((end) => end.skip === last.skip) ? last.skip : null;
      add({ line: last.line, sure: !elseAlone && ends.every((end) => end.sure), by: ends.flatMap((end) => end.by), skip });
    } else {
      leftOver(frame).forEach(add);
    }
  };

  return {
    read(line, text) {
      if (text.trim() === '') return null;
      if (isProgramStartLine(text, cp)) {
        // A structure does not reach into the next program.
        if (frames.length > 0) matches = false;
        frames.length = 0;
      }
      const step = stepAt(text);
      const isEnd = isProgramEndLine(text, cp);
      if (step === null && !isEnd) return null;
      const masked = maskComments(text, cp);
      const { end: headEnd } = headOf(masked, false);
      const skip = skipLevelsOf(masked.slice(0, headEnd), cp);

      const top = frames.at(-1);
      let closes = false;
      if (step?.does === 'open') {
        // The lines from `$SWITCH` to its first `$CASE` are no branch.
        frames.push({ kind: step.kind, branches: step.inElse ? [null, null] : step.kind === 'SWITCH' ? [] : [null], otherwise: step.inElse, marks: skip === null ? [] : [skip], openSkip: skip, elseSkip: null });
      } else if (step !== null) {
        if (top === undefined || !(top.kind === step.kind || (step.kind === 'DON' && top.kind === 'DO'))) {
          matches = false;
        } else {
          if (skip !== null) top.marks.push(skip);
          closes = step.does === 'close' || step.closes;
          if (step.does === 'branch') {
            top.branches.push(null);
            top.otherwise ||= step.otherwise;
            if (step.otherwise) top.elseSkip ??= skip;
          }
        }
      }
      if (isEnd) {
        // A block with a skip mark is left out when the switch at the machine is on; `IF … THEN M30` and the `ELSE M30`
        // below such an `IF` are conditional.
        const conditional = step === null && /^[\s:]*\$?(?:IF|ELSE)(?![A-Z0-9_])/i.test(masked.slice(headEnd));
        const end: ReachingEnd = { line, sure: skip === null && !conditional, by: [line], skip };
        if (frames.length > 0) inside.push(end);
        add(end);
      }
      if (closes) close(skip);
      return step;
    },
    ends() {
      if (!matches) {
        const byLine = new Map([...out, ...inside].map((end) => [end.line, { ...end, sure: false }]));
        return [...byLine.values()].sort((a, b) => a.line - b.line);
      }
      const open = frames.flatMap((frame) => {
        const end = frame.branches.at(-1);
        return end?.sure ? [end] : [...leftOver(frame), ...(end ? [end] : [])];
      });
      return [...out, ...open].sort((a, b) => a.line - b.line);
    },
    pending(mine) {
      const picked = (end: ReachingEnd | null): boolean => end !== null && end.by.some(mine);
      return out.some(picked) || frames.some((frame) => frame.branches.some(picked)) || (!matches && inside.some(picked));
    },
  };
}

/** The program ends among the lines `from` to `to` that are ends for the block behind `to`, in order (`endReader`). */
export function programEnds(read: LineReader, from: number, to: number, cp: CompiledProfile): ProgramEnd[] {
  if (cp.re.programEnd.length === 0) return [];
  const reader = endReader(cp);
  for (let line = from; line <= to; line++) reader.read(line, read(line));
  return reader.ends();
}
