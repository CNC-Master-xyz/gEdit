// The work of the regular-expression guard (T171, T227), as plain data and one pure function.
//
// A pattern the user wrote (a channel pattern of a machine, a regular expression in Find All
// or Replace All) can run away: nested repeats such as `(a+)+$` take time that doubles with
// every character of a line, and JavaScript cannot interrupt a match once it has begun. The
// editor therefore never meets such a pattern first. The guard runs it in a Web Worker
// (`runner.ts`, `worker.ts`) over the same lines, with a time budget, and the worker is
// stopped and started again when the budget runs out. A pattern that came through the guard
// has run to the end once over these lines, so the plain, synchronous code that reads the
// document afterwards (`findMarks`, `findInLines`) does not freeze on it.
//
// A match can also end without running away: an engine that backtracks too much, or goes too
// deep, gives up and answers "no match" (WebKit, the web view of macOS and Linux, does; V8, of
// Windows, runs on). Nothing tells the two answers apart, so the guard asks a slow "no match"
// again in a form that cannot fail (`engineGaveUp`) and reports the line (5f-09).
//
// This file is what the worker runs. It imports nothing but the lookbehind prefilter, which has
// no imports itself, so the worker bundle stays small and the file runs in the unit tests too.

import { lookbehindPrefilter } from '../channels/prefilter';

/** One pattern to run over the lines of a job. */
export interface GuardProbe {
  /** Echoed back; names the pattern in a timeout (`GuardTimeout.probe`). */
  id: string;
  pattern: string;
  flags: string;
  /**
   * `first`: the pattern is asked once per line (`exec`), as the channel code does.
   * `all`: every match in a line is found, empty matches stepped over, as Find All and
   * Replace All do (`textScanner`).
   */
  scan: 'first' | 'all';
}

export interface GuardJob {
  probes: GuardProbe[];
  /** The lines every probe reads. A line the caller will never give to a pattern is `''`. */
  lines: string[];
}

export interface ProbeOutcome {
  id: string;
  /** `invalid`: the pattern does not compile (the code that reads the document reports that). */
  status: 'ok' | 'invalid';
  /** Lines the pattern matched. */
  matchedLines: number;
  /**
   * The first line (an index into the job's lines) on which the engine gave up: "no match"
   * there means nothing, and whatever the pattern found is not all of it.
   */
  gaveUp?: number;
}

export interface GuardJobResult {
  probes: ProbeOutcome[];
}

/**
 * A "no match" that took at least this long is asked again (`engineGaveUp`): giving up costs
 * the engine a great many steps, far more than an ordinary line does.
 */
export const SLOW_MISS_MS = 5;

/**
 * Whether `re`, asked about `line` from `from`, answered "no match" because the engine gave up.
 * With `|$` the pattern can always match at the end of the line, so it can only answer `null`
 * when the engine stopped trying. Group numbers and back references stay as they were.
 */
export function engineGaveUp(re: RegExp, line: string, from = 0, compile: CompileRegExp = compileRegExp): boolean {
  const sure = compile(`(?:${re.source})|$`, re.flags);
  sure.lastIndex = from;
  return sure.exec(line) === null;
}

type CompileRegExp = (source: string, flags: string) => RegExp;

const compileRegExp: CompileRegExp = (source, flags) => new RegExp(source, flags);

export interface GuardJobHooks {
  /** Told before each probe starts, so the one that was running when time ran out can be named. */
  onProbe?: (id: string) => void;
  /** Told before a slow "no match" is asked again, which takes as long again. */
  onSecondLook?: () => void;
  /** The engine and the clock; a test stands in for an engine that gives up. */
  compile?: CompileRegExp;
  now?: () => number;
}

/** Runs every probe over every line, one probe after the other. */
export function runGuardJob(job: GuardJob, hooks: GuardJobHooks = {}): GuardJobResult {
  const probes: ProbeOutcome[] = [];
  for (const probe of job.probes) {
    hooks.onProbe?.(probe.id);
    probes.push(runProbe(probe, job.lines, hooks));
  }
  return { probes };
}

function runProbe(probe: GuardProbe, lines: readonly string[], hooks: GuardJobHooks): ProbeOutcome {
  const compile = hooks.compile ?? compileRegExp;
  const now = hooks.now ?? ((): number => performance.now());
  let re: RegExp;
  try {
    // Global in `all` mode so `lastIndex` steps through the matches; never sticky.
    const flags = probe.flags.replace(/[gy]/g, '') + (probe.scan === 'all' ? 'g' : '');
    re = compile(probe.pattern, flags);
  } catch {
    return { id: probe.id, status: 'invalid', matchedLines: 0 };
  }
  // The same cheap test the readers put in front of a pattern with a lookbehind (see
  // `prefilter.ts`): a line it rejects is a line the pattern rejects, so the guard measures the
  // pattern the way the editor will run it.
  const pre = probe.scan === 'first' ? lookbehindPrefilter(re) : null;
  let matchedLines = 0;
  let gaveUp: number | undefined;
  let at = 0;
  /** A "no match" of `asked` on line `at`, asked at `started`: was it the engine that stopped? One such line is enough. */
  const miss = (asked: RegExp, from: number, started: number): void => {
    if (gaveUp !== undefined || now() - started < SLOW_MISS_MS) return;
    hooks.onSecondLook?.();
    if (engineGaveUp(asked, lines[at], from, compile)) gaveUp = at;
  };
  for (at = 0; at < lines.length; at++) {
    const line = lines[at];
    if (line === '') continue;
    if (pre !== null) {
      const started = now();
      if (!pre.test(line)) {
        miss(pre, 0, started);
        continue;
      }
    }
    if (probe.scan === 'first') {
      const started = now();
      if (re.exec(line) !== null) matchedLines++;
      else miss(re, 0, started);
      continue;
    }
    let any = false;
    re.lastIndex = 0;
    for (;;) {
      const from = re.lastIndex;
      const started = now();
      const m = re.exec(line);
      if (m === null) {
        miss(re, from, started);
        break;
      }
      any = true;
      // An empty match (`^`, `x*`) marks no text; step over it or the loop never ends.
      if (m[0].length === 0) re.lastIndex = m.index + 1;
    }
    if (any) matchedLines++;
  }
  return { id: probe.id, status: 'ok', matchedLines, ...(gaveUp === undefined ? {} : { gaveUp }) };
}

/**
 * A pattern with no regular-expression syntax in it: it is a plain literal, cannot run away,
 * and needs no worker. (`.` counts as syntax; a literal with a dot is sent to the worker, which
 * costs one round trip and is never wrong.)
 */
export function isLiteralPattern(pattern: string): boolean {
  return !/[\\^$.|?*+()[\]{}]/.test(pattern);
}
