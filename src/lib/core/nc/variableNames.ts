// D7.7 (`syntax.keepNameCase`): where the names of variables stand in a piece of code.
//
// The tokenizer gives a variable a token of its own only where nothing holds it: the Fagor
// `V.P.Len=5`. In `X[V.P.Len]`, `XV.P.Len` or `A[SIN[V.P.Len]]` it is part of the word, so a command
// that keeps the case of a name has to look into the text. A letter with a number (`P1`) is an
// address like any other and no name.

import type { CompiledProfile } from '$lib/core/profiles/types';

export interface NameSpan {
  start: number;
  end: number;
}

const NUMBERED = /^[A-Za-z]\d+$/;
const PATTERNS = new WeakMap<CompiledProfile, RegExp | null>();

function patternOf(cp: CompiledProfile): RegExp | null {
  let re = PATTERNS.get(cp);
  if (re === undefined) {
    const source = cp.re.variables?.source;
    re = source === undefined ? null : new RegExp(source, `${cp.flags}g`);
    PATTERNS.set(cp, re);
  }
  return re;
}

/** The variables with a name in `text`, in order. A text in quotes holds none. */
export function variableNamesIn(text: string, cp: CompiledProfile): NameSpan[] {
  const re = patternOf(cp);
  if (re === null) return [];
  const spans: NameSpan[] = [];
  for (const match of text.matchAll(re)) {
    if (match[0].length === 0 || NUMBERED.test(match[0])) continue;
    const start = match.index ?? 0;
    if ((text.slice(0, start).split('"').length - 1) % 2 === 1) continue;
    spans.push({ start, end: start + match[0].length });
  }
  return spans;
}
