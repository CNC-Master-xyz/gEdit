// The lines of a program whose words are the arguments of a macro, for a reader that goes line by
// line without the modal state: the program map. `G65 P9010 T5` hands the macro its variable #20
// and calls no tool. Fanuc `G66.1` makes arguments of the blocks behind it too, up to `G67`. The
// code data says which codes these are (`ratesFor: 'macro'`, `argumentsBehind`).

import type { CodeDb } from './types';

/**
 * What a line does to the macro calls: it calls one and says nothing about the lines below
 * (`call`), begins one whose arguments go on below (`opens`), begins one that only nests
 * (`nests`: Fanuc `G66`), or ends the last one (`ends`).
 */
export type MacroLine = 'call' | 'opens' | 'nests' | 'ends';

export interface MacroLines {
  /** What the line does, one answer for each code in the order written (`G67 G66.1 P2`), or null. `masked` is the line with its comments blanked. */
  read(masked: string): readonly MacroLine[] | null;
  /** The codes behind the answers: two databases with the same key read alike. */
  readonly key: string;
}

const CODE = /^([A-Z]+)0*(\d+)((?:\.\d+)?)$/i;

/** `G65`, `G065` and `G 65` for `G65`, and neither `G65.1` nor `G650`. */
function patternOf(codes: readonly string[]): RegExp | null {
  const parts = codes.flatMap((code) => {
    const match = CODE.exec(code);
    if (match === null) return [];
    const [, letters, number, part] = match;
    return [`${letters}\\s*0*${number}${part === '' ? '(?![\\d.])' : `\\${part}(?!\\d)`}`];
  });
  return parts.length === 0 ? null : new RegExp(`(?<![A-Z_])(?:${parts.join('|')})`, 'gi');
}

const CACHE = new WeakMap<CodeDb, MacroLines | null>();

/** The macro calls of a code database, or null for a dialect without one. */
export function macroLinesOf(db: CodeDb): MacroLines | null {
  const known = CACHE.get(db);
  if (known !== undefined) return known;
  const macros = db.codes.filter((entry) => entry.ratesFor === 'macro');
  const nesting = macros.filter((entry) => entry.modal === true);
  const groups = new Set(nesting.map((entry) => entry.group));
  const lasting = nesting.some((entry) => entry.argumentsBehind === true);
  const codes = (entries: typeof macros): string[] => entries.flatMap((entry) => [entry.code, ...(entry.aliases ?? [])]);
  const lists: [MacroLine, string[]][] = [
    ['opens', codes(nesting.filter((entry) => entry.argumentsBehind === true))],
    ['nests', codes(nesting.filter((entry) => entry.argumentsBehind !== true))],
    ['call', codes(macros.filter((entry) => entry.modal !== true))],
    ['ends', lasting ? codes(db.codes.filter((entry) => entry.modal === true && entry.wordsAreData !== true && groups.has(entry.group))) : []],
  ];
  const patterns = lists.flatMap(([line, list]) => {
    const re = patternOf(list);
    return re === null ? [] : [{ line, re }];
  });
  const any = patternOf(lists.flatMap(([, list]) => list));
  const read = (masked: string): readonly MacroLine[] | null => {
    if (any === null || masked.search(any) < 0) return null;
    const all = patterns.flatMap(({ line, re }) => [...masked.matchAll(re)].map((match) => ({ line, at: match.index })));
    return all.sort((a, b) => a.at - b.at).map(({ line }) => line);
  };
  const found: MacroLines | null = any === null ? null : { read, key: JSON.stringify(lists) };
  CACHE.set(db, found);
  return found;
}
