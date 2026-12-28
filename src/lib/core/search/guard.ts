// A regular expression in Find All or Replace All that runs away (T227, M11 review CODE-4).
//
// `findInLines` and `replaceInLines` are synchronous and cannot be interrupted, so a pattern
// such as `(a+)+$` on a long line froze the editor. These wrappers first run the query's
// pattern over the same lines in the guard worker (`core/regexGuard`), with a time budget; a
// pattern that passes has run to the end once, and the synchronous scanner then reads the
// document as before. A pattern that does not pass is stopped, and the answer is a message in
// plain words, never a hang.
//
// Synchronous fast paths: a word query and a text query that is not a regular expression
// never go to the worker (they cannot run away), nor does a regular expression that has no
// regular-expression syntax in it.
//
// This file is the only part of the search code that knows the worker; `index.ts` only exports `patternOf`.

import type { Msg } from '$lib/app/types';
import type { CompiledProfile } from '$lib/core/profiles/types';
import { GUARD_BUDGET_MS, guardJob } from '$lib/core/regexGuard/guard';
import { isLiteralPattern } from '$lib/core/regexGuard/job';
import type { GuardRunner } from '$lib/core/regexGuard/runner';
import { findInLines, linesInRanges, patternOf, replaceInLines } from './index';
import type { SearchHit, SearchOptions, SearchQuery } from './types';

/** Why a guarded search or replace did not run: a message for the status bar. */
export type GuardedRefusal = { refused: Msg };

/** Whether `q` needs the worker at all. */
export function needsGuard(q: SearchQuery): q is Extract<SearchQuery, { kind: 'text' }> {
  return q.kind === 'text' && q.regex && !isLiteralPattern(q.text);
}

/** What the guard worker made of a query over some lines. */
interface Judged {
  /** It ran out of time and was stopped. */
  stopped: Msg | null;
  /** The engine gave up on this line (of `lines`, from 1), so what it finds is not all of it (5f-09). */
  gaveUp: number | null;
}

async function judge(
  runner: GuardRunner | null,
  lines: readonly string[],
  q: SearchQuery,
  o?: { budgetMs?: number },
): Promise<Judged> {
  const through: Judged = { stopped: null, gaveUp: null };
  if (!needsGuard(q)) return through;
  // The very pattern the scanner runs (`patternOf`); one that does not compile is the scanner's to report.
  let re: RegExp;
  try {
    re = patternOf(q);
  } catch {
    return through;
  }
  const verdict = await guardJob(
    runner,
    { probes: [{ id: 'query', pattern: re.source, flags: re.flags, scan: 'all' }], lines: lines as string[] },
    o?.budgetMs ?? GUARD_BUDGET_MS,
  );
  if (verdict.ok) return { stopped: null, gaveUp: verdict.gaveUp?.line ?? null };
  return { stopped: { key: 'search.errorRegexSlow', params: { seconds: Math.max(1, Math.round(verdict.budgetMs / 1000)) } }, gaveUp: null };
}

/**
 * Runs the pattern of `q` over `lines` in the guard worker, for a caller that changes the text.
 * `null`: every line was read (or there was nothing to check); else the message that says why
 * nothing may be changed: the pattern was stopped, or the engine gave up on a line, where
 * "no match" means nothing (5f-09).
 */
export async function guardQuery(
  runner: GuardRunner | null,
  lines: readonly string[],
  q: SearchQuery,
  o?: { budgetMs?: number },
): Promise<Msg | null> {
  const judged = await judge(runner, lines, q, o);
  if (judged.gaveUp !== null) return { key: 'search.errorRegexGaveUp', params: { line: judged.gaveUp } };
  return judged.stopped;
}

/** The document line of line `index` (from 1) of the lines inside `ranges`. */
function documentLine(index: number, lines: readonly string[], ranges: NonNullable<SearchOptions['ranges']>): number {
  const numbers = linesInRanges(
    lines.map((_line, i) => String(i + 1)),
    ranges,
  );
  return Number(numbers[index - 1]);
}

/**
 * `findInLines`, after the guard. With `ranges` (channel scope, P4.31) the guard reads the lines
 * the search will read. `gaveUp`: a line of the document on which the engine gave up, so the
 * hits are not all of them (5f-09).
 */
export async function findInLinesGuarded(
  runner: GuardRunner | null,
  lines: string[],
  cp: CompiledProfile,
  q: SearchQuery,
  o?: SearchOptions & { budgetMs?: number },
): Promise<{ hits: SearchHit[]; truncated: boolean; gaveUp?: number } | GuardedRefusal> {
  const ranges = o?.ranges;
  const judged = await judge(runner, ranges === undefined || !needsGuard(q) ? lines : linesInRanges(lines, ranges), q, o);
  if (judged.stopped !== null) return { refused: judged.stopped };
  const found = findInLines(lines, cp, q, o);
  if (judged.gaveUp === null) return found;
  return { ...found, gaveUp: ranges === undefined ? judged.gaveUp : documentLine(judged.gaveUp, lines, ranges) };
}
/** `replaceInLines`, after the guard. */
export async function replaceInLinesGuarded(
  runner: GuardRunner | null,
  lines: string[],
  cp: CompiledProfile,
  q: SearchQuery,
  replacement: string,
  o?: { budgetMs?: number },
): Promise<{ lines: string[]; count: number } | GuardedRefusal> {
  const refused = await guardQuery(runner, lines, q, o);
  if (refused !== null) return { refused };
  return replaceInLines(lines, cp, q, replacement);
}
