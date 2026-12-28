// 5f-09: an engine that gives up on a match answers "no match", as for a line that holds none.
// The guard asks a slow miss again in a form that cannot fail and reports the line. V8, which
// runs the tests, does not give up, so a stand-in engine does here; the last test asks
// JavaScriptCore itself, the engine of the web view on macOS and Linux, where the Mac has it.

import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';
import { describe, expect, it } from 'vitest';
import { engineGaveUp, runGuardJob, SLOW_MISS_MS, type GuardProbe } from './job';
import { guardJob } from './guard';
import { createInlineRunner, createWorkerRunner, type GuardRunner, type WorkerLike } from './runner';

const probe = (over: Partial<GuardProbe> = {}): GuardProbe => ({ id: 'p', pattern: 'G\\d', flags: 'i', scan: 'first', ...over });

/**
 * A stand-in engine: on a line that holds `DEEP` it takes `ms` and, when `gives` is true,
 * answers `null` whatever it was asked. On every other line it is the real engine, at once.
 */
function engine(o: { gives: boolean; ms?: number }) {
  let clock = 0;
  const asked: { source: string; line: string; from: number }[] = [];
  return {
    asked,
    hooks: {
      now: () => clock,
      compile: (source: string, flags: string): RegExp => {
        const re = new RegExp(source, flags);
        const real = re.exec.bind(re);
        re.exec = (line: string) => {
          asked.push({ source, line, from: re.lastIndex });
          if (!line.includes('DEEP')) return real(line);
          clock += o.ms ?? 1000;
          if (!o.gives) return real(line);
          re.lastIndex = 0;
          return null;
        };
        return re;
      },
    },
  };
}

describe('a line the engine gives up on', () => {
  it('is named, and the other lines are still read', () => {
    const e = engine({ gives: true });
    const r = runGuardJob({ probes: [probe()], lines: ['G1', '', 'DEEP G2', 'G3', 'DEEP'] }, e.hooks);
    expect(r.probes[0]).toEqual({ id: 'p', status: 'ok', matchedLines: 2, gaveUp: 2 });
    // One line is enough: it is asked again once, in the form that cannot fail.
    expect(e.asked.filter((a) => a.source === '(?:G\\d)|$')).toEqual([{ source: '(?:G\\d)|$', line: 'DEEP G2', from: 0 }]);
  });

  it('is named in a search for every match, after a match on the same line', () => {
    const e = engine({ gives: false });
    let calls = 0;
    const compile = (source: string, flags: string): RegExp => {
      const re = e.hooks.compile(source, flags);
      const exec = re.exec.bind(re);
      // The first match of the line is found; the next look, from behind it, is given up on.
      re.exec = (line: string) => {
        if (++calls === 1) return exec(line);
        e.hooks.compile('x', '').exec('DEEP'); // passes the time
        re.lastIndex = 0;
        return null;
      };
      return re;
    };
    const r = runGuardJob({ probes: [probe({ scan: 'all' })], lines: ['G1 G2'] }, { now: e.hooks.now, compile });
    expect(r.probes[0]).toMatchObject({ matchedLines: 1, gaveUp: 0 });
  });

  it('is not claimed for a slow line that simply holds no match', () => {
    const e = engine({ gives: false });
    const r = runGuardJob({ probes: [probe()], lines: ['DEEP X1'] }, e.hooks);
    expect(r.probes[0]).toEqual({ id: 'p', status: 'ok', matchedLines: 0 });
  });

  it('is not asked again when the miss was quick', () => {
    const e = engine({ gives: true, ms: SLOW_MISS_MS - 1 });
    runGuardJob({ probes: [probe()], lines: ['DEEP', 'X1'] }, e.hooks);
    expect(e.asked.every((a) => a.source === 'G\\d')).toBe(true);
  });

  it('a genuine miss is one with the real engine', () => {
    expect(engineGaveUp(/(a)\1b/, 'aaaa')).toBe(false);
    expect(engineGaveUp(/x/g, 'x y', 2)).toBe(false);
  });
});

describe('the answer to the caller', () => {
  it('carries the pattern and the line, counted from 1', async () => {
    const runner: GuardRunner = {
      run: () => Promise.resolve({ status: 'done', result: { probes: [{ id: 'a', status: 'ok', matchedLines: 0 }, { id: 'b', status: 'ok', matchedLines: 1, gaveUp: 3 }] } }),
      dispose() {},
    };
    expect(await guardJob(runner, { probes: [probe()], lines: ['x'] })).toEqual({ ok: true, guarded: true, gaveUp: { probe: 'b', line: 4 } });
    expect(await guardJob(createInlineRunner(), { probes: [probe()], lines: ['x'] })).toEqual({ ok: true, guarded: true });
  });

  it('a second look gets a budget of its own, once', async () => {
    const budgets: (() => void)[] = [];
    let cleared = 0;
    const worker: WorkerLike = {
      onmessage: null,
      onerror: null,
      terminate() {},
      postMessage(message) {
        const { seq } = message as { seq: number };
        queueMicrotask(() => {
          this.onmessage?.({ data: { seq, again: true } });
          this.onmessage?.({ data: { seq, again: true } });
          this.onmessage?.({ data: { seq, result: { probes: [] } } });
        });
      },
    };
    const runner = createWorkerRunner({ spawn: () => worker, timers: { set: (fn) => budgets.push(fn), clear: () => void cleared++ } });
    expect((await runner.run({ probes: [probe()], lines: ['x'] }, 500)).status).toBe('done');
    expect(budgets).toHaveLength(2); // the first one, and one for the second look
    expect(cleared).toBe(2); // the first one when the second look began, the second at the end
  });
});

const JSC = '/System/Library/Frameworks/JavaScriptCore.framework/Versions/A/Helpers/jsc';

describe.skipIf(!existsSync(JSC))('JavaScriptCore itself', () => {
  it('gives up on a nested repeat, and the job says on which line', async () => {
    const built = await build({
      entryPoints: [fileURLToPath(new URL('./job.ts', import.meta.url))],
      bundle: true,
      write: false,
      format: 'iife',
      globalName: 'guard',
      platform: 'neutral',
      target: 'es2022',
      logLevel: 'silent',
    });
    const job = { probes: [probe({ pattern: '(x+x+)+y' })], lines: ['O1000', 'x'.repeat(40), 'N10 xxy'] };
    const dir = mkdtempSync(join(tmpdir(), 'gedit-jsc-'));
    try {
      const script = join(dir, 'job.js');
      writeFileSync(script, `${built.outputFiles[0].text}\nprint(JSON.stringify(guard.runGuardJob(${JSON.stringify(job)}, { now: () => Date.now() })));\n`);
      const out = JSON.parse(execFileSync(JSC, [script], { encoding: 'utf8', timeout: 60_000 })) as unknown;
      expect(out).toEqual({ probes: [{ id: 'p', status: 'ok', matchedLines: 1, gaveUp: 1 }] });
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }, 60_000);
});
