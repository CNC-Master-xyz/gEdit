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
  branches: (ProgramEnd | null)[];
  /** A branch without a condition was read (`ELSE`, `$DEFAULT`): one of the branches always runs. */
  otherwise: boolean;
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

/** True when leaving `kind` tells nothing about an end inside it: its blocks run at least once. */
export function runsOnce(kind: Kind): boolean {
  return RUNS_ONCE.has(kind);
}

/**
 * The program ends among the lines `from` to `to` that are ends for the block behind `to`, in order. An end inside
 * a structure that is closed again is none, unless every branch of it ends the program. A structure still open at
 * `to` holds the block behind `to` as well, so the end of the branch being read counts.
 */
export function programEnds(read: LineReader, from: number, to: number, cp: CompiledProfile): ProgramEnd[] {
  const out: ProgramEnd[] = [];
  if (cp.re.programEnd.length === 0) return out;
  const stepAt = structureReader(cp);
  const headOf = blockHeadReader(cp);
  const frames: Frame[] = [];
  /** Every end inside a structure: unsure ones when the structures do not match. */
  const inside: number[] = [];
  let matches = true;

  const add = (end: ProgramEnd): void => {
    const top = frames.at(-1);
    if (top === undefined) {
      out.push(end);
      return;
    }
    inside.push(end.line);
    const last = top.branches.length - 1;
    if (last >= 0 && (end.sure || top.branches[last]?.sure !== true)) top.branches[last] = end;
  };
  const close = (): void => {
    const frame = frames.pop();
    const last = frame?.branches.at(-1);
    if (frame === undefined || !last) return;
    if ((runsOnce(frame.kind) || frame.otherwise) && frame.branches.every((end) => end?.sure === true)) add(last);
  };

  for (let line = from; line <= to; line++) {
    const text = read(line);
    if (text.trim() === '') continue;
    if (isProgramStartLine(text, cp)) {
      // A structure does not reach into the next program.
      if (frames.length > 0) matches = false;
      frames.length = 0;
    }
    if (isProgramEndLine(text, cp)) {
      const masked = maskComments(text, cp);
      const { end } = headOf(masked, false);
      // A block with a skip mark is left out when the switch at the machine is on; `IF … THEN M30` is conditional.
      add({ line, sure: !masked.slice(0, end).includes('/') && !/^[\s:]*\$?IF(?![A-Z0-9_])/i.test(masked.slice(end)) });
    }
    const step = stepAt(text);
    if (step === null) continue;
    const top = frames.at(-1);
    if (step.does === 'open') {
      // The lines from `$SWITCH` to its first `$CASE` are no branch.
      frames.push({ kind: step.kind, branches: step.inElse ? [null, null] : step.kind === 'SWITCH' ? [] : [null], otherwise: step.inElse });
    } else if (top === undefined || !(top.kind === step.kind || (step.kind === 'DON' && top.kind === 'DO'))) {
      matches = false;
    } else if (step.does === 'close') {
      close();
    } else {
      top.branches.push(null);
      top.otherwise ||= step.otherwise;
      if (step.closes) close();
    }
  }

  for (const frame of frames) {
    const end = frame.branches.at(-1);
    if (end) out.push(end);
  }
  if (!matches) {
    const lines = new Set([...out.map((end) => end.line), ...inside]);
    return [...lines].sort((a, b) => a - b).map((line) => ({ line, sure: false }));
  }
  return out.sort((a, b) => a.line - b.line);
}
