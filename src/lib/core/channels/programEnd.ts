// How the program of one path ends, for the wait-code check (5c-11), pure.
//
// `M99` without `P` in a main program jumps back to its first block and runs it again, without end;
// `/M99` does so only while block skip is off, then the block behind it runs (Fanuc 30i-B operator's
// manual, p. 331). When one path starts again and its partner has ended with `M02` or `M30`, the
// first one waits in its second pass for a path that no longer runs.
//
// Only the first program of a path's own file is read. The answer is null wherever the text does
// not say how that program ends: an `M99` under an `IF`, one with an end behind it, an `M99` in
// front of other programs (the file may hold subprograms only), an `M99 P`, a jump back that always
// happens.

import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { CompiledProfile } from '$lib/core/profiles/types';
import { maskedOf } from '$lib/core/transforms/references';
import { knowsM99 } from './flowWords';

export interface ProgramEnd {
  /** The line of the code that ends the program or starts it again. */
  line: number;
  /** `again`: `M99`. `againUnlessSkipped`: `/M99` with an end behind it. `ends`: `M02` or `M30`. */
  how: 'again' | 'againUnlessSkipped' | 'ends';
  /** The code as a message names it: `M99`, `M30`, `M02`. */
  code: string;
}

/** The lines worth reading: an end, a jump, an `IF` block, the start of a program. */
const MAY_MATTER = /M\s*0*(?:99|30|2)(?!\d)|GOTO|ENDIF|IF\s*\[|^\s*[O:<]/i;

export function programEnd(lines: readonly string[], cp: CompiledProfile): ProgramEnd | null {
  if (!knowsM99(cp)) return null;
  const ends: { line: number; code: string; skip: boolean }[] = [];
  let depth = 0;
  let programs = 0;
  for (let i = 0; i < lines.length; i++) {
    if (!MAY_MATTER.test(lines[i])) continue;
    const tokens = tokenizeLine(lines[i], cp).tokens;
    const first = tokens.find((t) => t.kind !== 'whitespace');
    if (first?.kind === 'programMarker' && !first.text.startsWith('%')) {
      if (++programs > 1) break;
      continue;
    }
    const words = tokens.filter((t) => t.kind === 'word' && t.address !== undefined && t.valueText !== undefined && /^\d+$/.test(t.valueText)).map((t) => ({ letter: (t.address as string).toUpperCase(), value: Number(t.valueText) }));
    const has = (letter: string, ...values: number[]): boolean => words.some((w) => w.letter === letter && values.includes(w.value));
    // An M code behind a macro call is an argument of the call.
    if (has('G', 65, 66)) continue;
    const body = maskedOf(lines[i], tokens).replace(/^\s*(?:\/\d?\s*)*(?:N\s*\d+\s*)?/i, '');
    const branch = /^IF(?![A-Z0-9_])/i.test(body);
    if (branch && /(?<![A-Z0-9_])THEN\s*;?\s*$/i.test(body)) depth++;
    else if (/^ENDIF(?![A-Z0-9_])/i.test(body)) depth = Math.max(0, depth - 1);
    const sure = !branch && depth === 0;
    const jump = tokens.find((t) => t.kind === 'keyword' && t.address?.toUpperCase() === 'GOTO');
    if (jump !== undefined && sure && jump.valueText !== undefined && /^\d+$/.test(jump.valueText)) {
      // `GOTO 10` back to a block above: the end behind it may never run.
      const target = new RegExp(`^\\s*(?:/\\d?\\s*)*N\\s*0*${Number(jump.valueText)}(?!\\d)`, 'i');
      for (let k = 0; k < i; k++) if (target.test(lines[k])) return null;
    }
    const again = has('M', 99);
    if (!again && !has('M', 2, 30)) continue;
    if (again && (!sure || tokens.some((t) => t.kind === 'word' && t.address?.toUpperCase() === 'P'))) return null;
    if (!sure) continue;
    ends.push({ line: i + 1, code: again ? 'M99' : has('M', 30) ? 'M30' : 'M02', skip: tokens.some((t) => t.kind === 'skip') });
  }
  const last = ends[ends.length - 1];
  if (last === undefined || last.skip) return null;
  const first = ends.find((e) => e.code === 'M99');
  if (first === undefined) return { line: last.line, how: 'ends', code: last.code };
  if (programs > 1) return null;
  if (first === last) return ends.length === 1 ? { line: first.line, how: 'again', code: 'M99' } : null;
  // `/M99`, then `M30`: a part loop the operator ends with block skip.
  return first.skip && ends.filter((e) => e !== last).every((e) => e.code === 'M99' && e.skip) && last.code !== 'M99' ? { line: first.line, how: 'againUnlessSkipped', code: 'M99' } : null;
}
