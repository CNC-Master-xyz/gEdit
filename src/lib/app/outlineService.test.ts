// The outline service (plan §5 WP3.5, §7.3, AD-12), with a fake editor and a fake clock:
// the chunked first build, the incremental updates, the 150 ms debounce in front of the
// published items, and the lifecycle (profile change, flush, close).
//
// The document store is the real one (a plain svelte/store module); Monaco is replaced by
// a fake that only holds lines and fires the two events the service listens to.

import { get, writable } from 'svelte/store';
import { describe, expect, it } from 'vitest';
import { viewOf } from '../../../tests/unit/helpers/inspectView';
import { cpOf, profileOf } from '../../../tests/unit/helpers/profiles';
import { COMPILED, FANUC, KLARTEXT, META, big, harness, type Harness } from '../../../tests/unit/helpers/outlineHarness';
import { CHAIN_MS, computeJumpLines, groupByChannel, nextTurn, reuseRows, SYNC_ROWS_MAX } from './outlineService';
import { macroLinesOf, type MacroLines } from '$lib/core/codes/macroCalls';
import { compileProfile } from '$lib/core/profiles/compile';
import { OutlineIndex } from '$lib/core/profiles/outline';
import type { ChannelParams, ChannelSet } from '$lib/core/channels/types';
import type { CompiledProfile } from '$lib/core/profiles/types';
import type { DocId } from '$lib/app/types';

const PROGRAM = ['O1000 (MAIN)', '(ROUGH)', 'T1 M6', 'G0 X0.', 'M1', 'T2 M6', 'X10.', 'M30'].join('\n');

describe('the first build', () => {
  it('is empty until it has run, and never starts inside the call that asked', () => {
    const h = harness();
    const id = h.add(PROGRAM);
    expect(get(h.outline.items(id))).toEqual([]);
    expect(h.pending()).toBeGreaterThan(0);
    h.flush();
    expect(get(h.outline.items(id)).map((item) => item.line)).toEqual([1, 2, 3, 6]);
  });

  it('reads the document in chunks', () => {
    const h = harness();
    const id = h.add(PROGRAM); // 8 lines, 4 per chunk
    h.outline.items(id);
    expect(h.runChunks()).toBe(1);
    // The first chunk alone knows the program and the first tool call, not the second.
    expect(h.outline.toolLines(id)).toEqual([3]);
    h.flush();
    expect(h.outline.toolLines(id)).toEqual([3, 6]);
  });

  // B1 B2: the first build was 20,000 lines a slice, which is 150 ms and more on a slow engine
  // (a 388k-line program: 2.3 s in one stretch of 20 stalls). It is time-sliced like the modal
  // index now: runs of `chunkLines` lines until the budget is spent, on the idle scheduler.
  describe('time slices (B1 B2)', () => {
    // Tool changes on lines 3, 7, 13, 17, 23, 27, 33 and 37.
    const LONG = Array.from({ length: 40 }, (_, i) => (i % 10 === 2 || i % 10 === 6 ? `T${i} M6` : `G1 X${i}.`)).join('\n');
    const ALL = [3, 7, 13, 17, 23, 27, 33, 37];

    it('reads runs of lines while the budget lasts, and stops at the first look that finds it spent', () => {
      const h = harness();
      h.clock.tick = 0;
      h.clock.perLine = 1; // a run of 4 lines costs 4 ms; the budget is 8 ms
      const id = h.add(LONG);
      h.runChunks();
      // Two runs (lines 1..8) in the first slice, not one run and not the whole program.
      expect(h.outline.toolLines(id)).toEqual([3, 7]);
      h.runChunks();
      expect(h.outline.toolLines(id)).toEqual([3, 7, 13]); // lines 9..16
      h.flush();
      expect(h.outline.toolLines(id)).toEqual(ALL);
    });

    it('reads one run per slice at least, whatever the clock says, so the build always moves on', () => {
      const h = harness({ budgetMs: 0 });
      h.clock.tick = 0;
      const id = h.add(LONG);
      h.runChunks();
      expect(h.outline.toolLines(id)).toEqual([3]); // lines 1..4
      h.runChunks();
      expect(h.outline.toolLines(id)).toEqual([3, 7]); // lines 5..8
      h.runChunks();
      expect(h.outline.toolLines(id)).toEqual([3, 7]); // lines 9..12
      h.runChunks();
      expect(h.outline.toolLines(id)).toEqual([3, 7, 13]); // lines 13..16
    });

    it('never holds the thread longer than the budget plus one run', () => {
      const h = harness({ idleQueue: true });
      h.clock.tick = 0;
      h.clock.perLine = 1;
      const id = h.add(LONG);
      let slices = 0;
      let longest = 0;
      while (h.idleTasks.some((task) => !task.cancelled)) {
        const before = h.clock.at;
        h.runChunks();
        longest = Math.max(longest, h.clock.at - before);
        slices++;
      }
      expect(longest).toBeLessThanOrEqual(8);
      expect(slices).toBe(5); // 40 lines at 8 per slice
      expect(h.outline.toolLines(id)).toEqual(ALL);
    });

    it('takes the slices from the idle scheduler, and keeps the debounce on the timer', () => {
      const h = harness({ idleQueue: true });
      const id = h.add(PROGRAM);
      // One slice waits for idle time; the other pending task is the 150 ms publish.
      expect(h.idleTasks.filter((task) => !task.cancelled)).toHaveLength(1);
      expect(h.pending()).toBe(2);
      h.flush();
      expect(h.outline.toolLines(id)).toEqual([3, 6]);
      expect(get(h.outline.items(id)).map((item) => item.line)).toEqual([1, 2, 3, 6]);
    });

    it('rebuilds after a machine switch in slices as well, not inside the switch', () => {
      const machineRevision = writable(0);
      let key = 'a';
      // The machine's profile reads the program differently (T136: one that reads it the same keeps the index).
      const profile = structuredClone(profileOf(FANUC));
      profile.toolList = { ...profile.toolList, dropLeadingZeros: !(profile.toolList?.dropLeadingZeros === true) } as typeof profile.toolList;
      const views: Record<string, CompiledProfile> = { a: COMPILED.get(FANUC) as CompiledProfile, b: compileProfile(profile) };
      const h = harness({ idleQueue: true, machineRevision, effective: () => ({ cp: views[key], key }) });
      h.clock.tick = 0;
      h.clock.perLine = 1;
      const id = h.add(LONG);
      h.flush();
      expect(h.outline.toolLines(id)).toEqual(ALL);

      key = 'b';
      machineRevision.set(1);
      // The switch itself reads nothing: the index starts empty and the slices fill it.
      expect(h.outline.toolLines(id)).toEqual([]);
      const before = h.clock.at;
      h.runChunks();
      expect(h.clock.at - before).toBeLessThanOrEqual(8);
      expect(h.outline.toolLines(id)).toEqual([3, 7]);
      h.flush();
      expect(h.outline.toolLines(id)).toEqual(ALL);
    });
  });

  // B1 fixperf: B2's slices each waited for idle time, which on the macOS webview is a timer
  // 16 ms away, so 8 ms of work cost 24 ms and the map was ready three to four times later.
  describe('how the slices follow each other (B1 fixperf)', () => {
    const MANY = Array.from({ length: 400 }, (_, i) => (i % 10 === 2 ? `T${i} M6` : `G1 X${i}.`)).join('\n');
    const slicesOf = (h: Harness): string[] => {
      const seen: string[] = [];
      for (let i = 0; i < 2000; i++) {
        const from = h.nextSlice();
        if (from === null) break;
        seen.push(from);
      }
      return seen;
    };

    it('starts on idle time and then chains the slices without idle gaps', () => {
      const h = harness({ idleQueue: true, turnQueue: true, switchQuietMs: 0 });
      h.clock.tick = 0;
      h.clock.perLine = 1; // a slice is 2 runs of 4 lines = 8 ms
      const id = h.add(MANY);
      const seen = slicesOf(h);
      expect(seen[0]).toBe('idle');
      expect(seen.filter((from) => from === 'idle')).toHaveLength(1);
      expect(seen.filter((from) => from === 'turn').length).toBeGreaterThan(30);
      expect(h.outline.toolLines(id)).toHaveLength(40);
    });

    it('takes a timer turn after CHAIN_MS of chained work, so timers and painting are not starved', () => {
      const h = harness({ idleQueue: true, turnQueue: true, switchQuietMs: 0 });
      h.clock.tick = 0;
      h.clock.perLine = 1;
      h.add(MANY);
      const seen = slicesOf(h);
      expect(seen).toContain('timer');
      // 8 ms a slice: the third chained slice reaches CHAIN_MS (24) and is followed by a timer turn.
      let run = 0;
      let longest = 0;
      for (const from of seen.slice(1)) {
        run = from === 'timer' ? 0 : run + 1;
        longest = Math.max(longest, run);
      }
      expect(longest).toBeLessThanOrEqual(Math.ceil(CHAIN_MS / 8));
    });

    it('goes back to idle time while input is waiting, and chains again when it is served', () => {
      const h = harness({ idleQueue: true, turnQueue: true, switchQuietMs: 0 });
      h.clock.tick = 0;
      h.clock.perLine = 1;
      h.add(MANY);
      expect(h.nextSlice()).toBe('idle');
      expect(h.nextSlice()).toBe('turn');
      h.input.pending = true;
      expect(h.nextSlice()).toBe('turn'); // the slice that was already queued
      expect(h.nextSlice()).toBe('idle'); // it saw the input: the next one waits for idle time
      expect(h.nextSlice()).toBe('idle');
      h.input.pending = false;
      expect(h.nextSlice()).toBe('idle'); // still the one queued while input was waiting
      expect(h.nextSlice()).toBe('turn');
    });

    it('chains only where the engine can do it: without a next-turn scheduler every slice waits for idle time', () => {
      const h = harness({ idleQueue: true, switchQuietMs: 0 });
      h.clock.tick = 0;
      h.clock.perLine = 1;
      h.add(MANY);
      const seen = slicesOf(h);
      expect(new Set(seen)).toEqual(new Set(['idle']));
    });

    it('builds the active document first, and the others when it is ready', () => {
      const h = harness({ turnQueue: true, switchQuietMs: 0 });
      h.clock.tick = 0;
      h.clock.perLine = 1;
      const first = h.add(MANY); // active once added...
      const second = h.add(MANY); // ...until this one is
      expect(h.docs.getActiveId()).toBe(second);
      h.nextSlice();
      h.nextSlice();
      expect(h.outline.toolLines(second).length).toBeGreaterThan(0);
      expect(h.outline.toolLines(first)).toEqual([]);
      // Back to the first one: its build goes in front of the second's from now on.
      h.docs.activate(first);
      let spent = 0;
      while (h.outline.toolLines(first).length < 40 && spent++ < 500) {
        // the pause after a switch is off here
        h.nextSlice();
      }
      expect(h.outline.toolLines(first)).toHaveLength(40);
      expect(h.outline.toolLines(second).length).toBeLessThan(40);
      h.flush();
      expect(h.outline.toolLines(second)).toHaveLength(40);
    });

    it('does not build while a tab switch is on its way, and goes on after it', () => {
      const h = harness({ turnQueue: true, switchQuietMs: 100 });
      h.clock.tick = 0;
      h.clock.perLine = 1;
      const a = h.add(MANY);
      const b = h.add(MANY);
      h.nextSlice(); // b is active
      const before = h.reads.length;
      // The switch to a document that is open already.
      h.docs.activate(a);
      expect(h.nextSlice()).toBe('turn'); // the slice that was queued finds the pause and waits on a timer
      expect(h.reads.length).toBe(before);
      expect(h.waits().length).toBe(1);
      expect(h.waits()[0]).toBeGreaterThan(0);
      expect(h.waits()[0]).toBeLessThanOrEqual(100);
      // Nothing builds while the clock has not got there.
      expect(h.reads.length).toBe(before);
      h.clock.at += 200;
      h.flush();
      expect(h.outline.toolLines(a)).toHaveLength(40);
      expect(h.outline.toolLines(b)).toHaveLength(40);
    });

    it('does not hold back a document that is opened for the first time', () => {
      const h = harness({ turnQueue: true, switchQuietMs: 100 });
      h.clock.tick = 0;
      h.clock.perLine = 1;
      h.add(MANY);
      h.add(MANY);
      const before = h.reads.length;
      h.nextSlice();
      expect(h.reads.length).toBeGreaterThan(before); // it ran at once, no wait
      expect(h.waits()).toEqual([]);
    });

    it('sizes the runs by the measured cost of a line, between chunkLines and maxChunkLines, inside the budget', () => {
      const h = harness({ turnQueue: true, switchQuietMs: 0, chunkLines: 4, maxChunkLines: 64 });
      h.clock.tick = 0;
      h.clock.perLine = 0.1;
      const long = Array.from({ length: 3000 }, (_, i) => (i % 10 === 2 ? `T${i} M6` : `G1 X${i}.`)).join('\n');
      const id = h.add(long);
      // One slice: a first run of 4 lines to learn the cost, then runs sized to what is left of 8 ms.
      const at = h.clock.at;
      h.nextSlice();
      const sizes = h.reads.map(([from, to]) => to - from + 1);
      expect(sizes[0]).toBe(4);
      expect(Math.max(...sizes)).toBeGreaterThan(4);
      expect(Math.max(...sizes)).toBeLessThanOrEqual(64);
      expect(Math.min(...sizes)).toBeGreaterThanOrEqual(4);
      expect(h.clock.at - at).toBeLessThanOrEqual(8 + 4 * 0.1 + 1e-9); // the budget plus at most one smallest run
      h.flush();
      expect(h.outline.toolLines(id)).toHaveLength(300);
      // The runs follow one another with no gap and no overlap.
      let next = 1;
      for (const [from, to] of h.reads) {
        expect(from).toBe(next);
        next = to + 1;
      }
    });

    it('keeps runs of chunkLines when it is not told it may read more', () => {
      const h = harness({ turnQueue: true, switchQuietMs: 0 });
      h.clock.tick = 0;
      h.clock.perLine = 0.1;
      h.add(MANY);
      h.flush();
      expect(new Set(h.reads.map(([from, to]) => to - from + 1))).toEqual(new Set([4]));
    });

    it('runs a callback in the next turn, in order, and not a cancelled one', async () => {
      const order: number[] = [];
      nextTurn(() => order.push(1));
      const cancel = nextTurn(() => order.push(2));
      nextTurn(() => order.push(3));
      cancel();
      await new Promise<void>((resolve) => nextTurn(resolve));
      expect(order).toEqual([1, 3]);
    });
  });

  it('resolves whenReady once it has finished', async () => {
    const h = harness();
    const id = h.add(PROGRAM);
    let done = false;
    const ready = h.outline.whenReady(id).then(() => {
      done = true;
    });
    h.runChunks();
    expect(done).toBe(false);
    h.flush();
    await ready;
    expect(done).toBe(true);
  });

  it('waits for the model of a document that has none yet', async () => {
    const h = harness();
    const id = h.docs.add(META);
    h.outline.items(id);
    expect(h.flush()).toBe(0);
    expect(get(h.outline.items(id))).toEqual([]);

    const withText = h.add(PROGRAM);
    expect(withText).not.toBe(id);
  });

  it('builds when the Monaco model is created later', () => {
    const h = harness();
    const id = h.docs.add(META);
    h.outline.items(id);
    h.flush();
    expect(get(h.outline.items(id))).toEqual([]);

    const second = h.add(PROGRAM);
    h.createModel(second);
    h.flush();
    expect(h.outline.toolLines(second)).toEqual([3, 6]);
  });
});

// T136: the last stage of the first build (the marks into the tree), what is published while
// it runs, and the machine switch that leaves the map as it is.
describe('the last stage of the first build (T136)', () => {
  // Tool changes on lines 3, 7, 13, 17, 23, 27, 33 and 37: eight marks.
  const LONG = Array.from({ length: 40 }, (_, i) => (i % 10 === 2 || i % 10 === 6 ? `T${i} M6` : `G1 X${i}.`)).join('\n');

  /** Runs the slices one at a time and says how many it took until `done` holds. */
  function slicesUntil(h: Harness, done: () => boolean): number {
    let slices = 0;
    while (!done()) {
      if (h.nextSlice() === null) throw new Error('the build stopped');
      slices++;
      if (slices > 10_000) throw new Error('the build does not end');
    }
    return slices;
  }

  it('puts the marks into the tree in runs, one run a slice once the lines are read', () => {
    // The default clock moves 10 ms on every reading, so every slice is one run.
    const h = harness({ idleQueue: true, aggregateRun: { lines: 1000, marks: 2 } });
    const id = h.add(LONG);
    const items = h.outline.items(id);
    // 40 lines in runs of 4, and the first run of marks (two of eight) in the slice that read the last line.
    const readSlices = 10;
    const slices = slicesUntil(h, () => get(items).length > 0);
    // Three more slices of two marks: the build is ready after 13, where it was after 10.
    expect(slices).toBe(readSlices + 3);
    expect(get(items).map((item) => item.line)).toEqual([3, 7, 13, 17, 23, 27, 33, 37]);
  });

  it('is ready in the slice that read the last line when the marks fit in one run', () => {
    const h = harness({ idleQueue: true });
    const id = h.add(LONG);
    const items = h.outline.items(id);
    expect(slicesUntil(h, () => get(items).length > 0)).toBe(10);
  });

  it('publishes nothing while the build runs, and the whole map when it is done', async () => {
    const timers: { fn: () => void; ms: number; dead: boolean }[] = [];
    const fire = (ms: number): void => {
      const due = timers.filter((t) => !t.dead && t.ms === ms);
      for (const timer of due) timers.splice(timers.indexOf(timer), 1);
      for (const timer of due) timer.fn();
    };
    const h = harness({
      schedule: (fn, ms) => {
        const timer = { fn, ms, dead: false };
        timers.push(timer);
        return () => {
          timer.dead = true;
        };
      },
    });
    const id = h.add(LONG);
    const items = h.outline.items(id);
    fire(0); // the first slice: the first run of 4 lines holds a tool call (line 3)
    expect(h.outline.toolLines(id)).toEqual([3]);
    // The debounce that `rebuild` armed fires while the build is still reading: it must not
    // aggregate the part that is read and publish it (a stall that grows with the prefix).
    fire(150);
    expect(get(items)).toEqual([]);
    for (let i = 0; i < 100 && get(items).length === 0; i++) fire(0);
    expect(get(items).map((item) => item.line)).toEqual([3, 7, 13, 17, 23, 27, 33, 37]);
    await h.outline.whenReady(id);
  });

  it('keeps what was published until a rebuild is done (a reload does not blank the map or aggregate half of it)', () => {
    const h = harness({ idleQueue: true });
    const id = h.add(LONG);
    h.flush();
    const before = get(h.outline.items(id));
    expect(before).toHaveLength(8);

    h.setText(id, LONG.replace('T2 M6', '(CHANGED)'));
    const store = h.outline.items(id);
    expect(get(store)).toBe(before);
    expect(h.flush()).toBeGreaterThan(0);
    expect(get(store)).not.toBe(before);
    expect(get(store).map((item) => item.line)).toEqual([3, 7, 13, 17, 23, 27, 33, 37]);
    expect(get(store)[0].kind).toBe('comment');
  });

  /** The service stopped in the middle of the last stage: every line read, two of the eight marks in the tree. */
  function midStage() {
    const lines = LONG.split('\n');
    const h = harness({ idleQueue: true, aggregateRun: { lines: 1000, marks: 2 } });
    const id = h.add(LONG);
    const items = h.outline.items(id);
    slicesUntil(h, () => h.reads.length >= 10);
    expect(get(items)).toEqual([]);
    const fresh = (): OutlineIndex => {
      const index = new OutlineIndex(COMPILED.get(FANUC) as CompiledProfile);
      index.reset(lines);
      return index;
    };
    return { h, id, items, lines, fresh };
  }

  it('goes on with the marks after an edit below the walk', () => {
    const { h, id, items, lines, fresh } = midStage();
    lines[35] = 'T50 M6';
    h.edit(id, 36, 'T50 M6');
    // The walk is on its way still: the slices that are left are queued, and the tree is made by them.
    expect(h.idleTasks.some((task) => !task.cancelled)).toBe(true);
    expect(get(items)).toEqual([]);
    // Seven marks are left (the edit made the ninth), in runs of two.
    expect(slicesUntil(h, () => get(items).length > 0)).toBe(4);
    expect(get(items)).toEqual(fresh().items());
    expect(h.outline.toolLines(id)).toEqual(fresh().toolLines());
  });

  it('ends the first build at once after an edit above the walk, and publishes by the debounce like any edit', async () => {
    const { h, id, items, lines, fresh } = midStage();
    let ready = false;
    void h.outline.whenReady(id).then(() => {
      ready = true;
    });
    lines[4] = 'T51 M6';
    h.edit(id, 5, 'T51 M6');
    await Promise.resolve();
    expect(ready).toBe(true);
    // The map is the debounce's to publish; the index is current at once.
    expect(get(items)).toEqual([]);
    expect(h.outline.toolLines(id)).toEqual(fresh().toolLines());
    h.flush();
    expect(get(items)).toEqual(fresh().items());
  });

  // A keystroke every slice above the walk used to send it back to the first line each time,
  // and the build never ended while the typing went on (the typing test at 800,000 lines).
  it('is ready while a keystroke arrives between every two slices above the walk', async () => {
    const { h, id, lines } = midStage();
    let ready = false;
    void h.outline.whenReady(id).then(() => {
      ready = true;
    });
    for (let key = 0; key < 20 && !ready; key++) {
      lines[1] = `G1 X${key}.`;
      h.edit(id, 2, `G1 X${key}.`);
      h.nextSlice();
      await Promise.resolve();
    }
    expect(ready).toBe(true);
  });
});

describe('a machine switch (T136)', () => {
  function switching(views: Record<string, CompiledProfile>) {
    const machineRevision = writable(0);
    let key = 'a';
    const h = harness({ idleQueue: true, machineRevision, effective: () => ({ cp: views[key], key }) });
    return {
      h,
      switchTo(to: string) {
        key = to;
        machineRevision.update((n) => n + 1);
      },
    };
  }

  const base = COMPILED.get(FANUC) as CompiledProfile;

  it('keeps the index when the machine\'s profile reads the program the same way (another object, other power-on state)', () => {
    const profile = structuredClone(profileOf(FANUC));
    profile.modal = { ...profile.modal, initial: { ...profile.modal?.initial }, units: 'inch', diameter: 'on' };
    profile.name = 'Fanuc, some machine';
    const { h, switchTo } = switching({ a: base, b: compileProfile(profile) });
    const id = h.add(PROGRAM);
    h.flush();
    const published = get(h.outline.items(id));
    expect(published).toHaveLength(4);

    switchTo('b');
    // Nothing is queued: no first build, no publish.
    expect(h.pending()).toBe(0);
    expect(h.reads).toHaveLength(2); // the two runs of the first build, and none since
    expect(get(h.outline.items(id))).toBe(published);
    expect(h.outline.toolLines(id)).toEqual([3, 6]);
  });

  it('keeps the index when the key changes and the profile object does not', () => {
    const { h, switchTo } = switching({ a: base, b: base });
    const id = h.add(PROGRAM);
    h.flush();
    switchTo('b');
    expect(h.pending()).toBe(0);
  });

  it('keeps following later switches: the key it last saw is the one it compares with', () => {
    const profile = structuredClone(profileOf(FANUC));
    profile.outline = profile.outline.filter((rule) => rule.kind !== 'comment');
    const { h, switchTo } = switching({ a: base, b: compileProfile(structuredClone(profileOf(FANUC))), c: compileProfile(profile) });
    const id = h.add(PROGRAM);
    h.flush();
    switchTo('b');
    expect(h.pending()).toBe(0);
    switchTo('c');
    expect(h.pending()).toBeGreaterThan(0);
    h.flush();
    expect(get(h.outline.items(id)).some((item) => item.kind === 'comment')).toBe(false);
    switchTo('b');
    h.flush();
    expect(get(h.outline.items(id)).some((item) => item.kind === 'comment')).toBe(true);
  });
});

describe('updates', () => {
  it('applies a content change and publishes it after the debounce', () => {
    const h = harness();
    const id = h.add(PROGRAM);
    h.flush();
    expect(h.outline.toolLines(id)).toEqual([3, 6]);

    h.edit(id, 4, 'T7 M6');
    // The index is current at once: F7 must not step to a stale line.
    expect(h.outline.toolLines(id)).toEqual([3, 4, 6]);
    // The published store is not, until the 150 ms have passed.
    expect(get(h.outline.items(id)).map((item) => item.line)).toEqual([1, 2, 3, 6]);
    h.flush();
    expect(get(h.outline.items(id)).map((item) => item.line)).toEqual([1, 2, 3, 4, 6]);
  });

  it('coalesces a burst of keystrokes into one publish', () => {
    const h = harness();
    const id = h.add(PROGRAM);
    h.flush();
    let published = 0;
    const stop = h.outline.items(id).subscribe(() => published++);
    published = 0;

    for (let i = 0; i < 10; i++) h.edit(id, 4, `G1 X${i}.`);
    expect(published).toBe(0);
    h.flush();
    expect(published).toBe(1);
    stop();
  });

  it('rebuilds on a flush (setValue, reload, compare)', () => {
    const h = harness();
    const id = h.add(PROGRAM);
    h.flush();
    h.setText(id, ['O2000', 'T9 M6', 'M30'].join('\n'));
    h.flush();
    expect(h.outline.toolLines(id)).toEqual([2]);
    expect(get(h.outline.items(id)).map((item) => item.text)).toEqual(['O2000', 'T9']);
  });

  // A flush empties the index and starts over, so the promise the *first* build resolved
  // must not go on answering: the symbol and folding providers await it and would read an
  // empty tree, which drops every fold arrow and empties the quick outline until the next
  // keystroke.
  it('arms whenReady again on a flush, instead of answering from the emptied index', async () => {
    const h = harness();
    const id = h.add(PROGRAM);
    h.flush();
    await h.outline.whenReady(id);

    h.setText(id, ['O2000', 'T9 M6', 'M30'].join('\n'));
    let done = false;
    const ready = h.outline.whenReady(id).then(() => {
      done = true;
    });
    await Promise.resolve();
    expect(done, 'whenReady resolved while the index was empty').toBe(false);
    expect(h.outline.snapshot(id)).toEqual([]);

    h.flush();
    await ready;
    expect(done).toBe(true);
    expect(h.outline.toolLines(id)).toEqual([2]);
  });

  it('keeps the pending promise when a flush interrupts an unfinished build', async () => {
    const h = harness();
    const id = h.add(PROGRAM);
    let done = false;
    const ready = h.outline.whenReady(id).then(() => {
      done = true;
    });
    h.runChunks(); // the build has read the first chunk only
    h.setText(id, ['O2000', 'T9 M6', 'M30'].join('\n'));
    h.flush();
    await ready;
    expect(done, 'a waiter from before the flush was stranded').toBe(true);
  });

  // The same window opens on a profile change, which throws the index away as well.
  it('arms whenReady again when the profile changes', async () => {
    const h = harness();
    const id = h.add(PROGRAM);
    h.flush();
    await h.outline.whenReady(id);

    h.docs.update(id, { profileId: KLARTEXT });
    let done = false;
    void h.outline.whenReady(id).then(() => {
      done = true;
    });
    await Promise.resolve();
    expect(done).toBe(false);
    h.flush();
    await h.outline.whenReady(id);
  });

  it('ignores an edit below what the first build has read', () => {
    const h = harness();
    const id = h.add([...PROGRAM.split('\n'), 'T3 M6', 'M30'].join('\n'));
    h.outline.items(id);
    h.runChunks(); // lines 1..4 are indexed

    // Line 9 is not in the index yet; the build reads it in a later chunk.
    h.edit(id, 9, 'T8 M6');
    h.flush();
    expect(h.outline.toolLines(id)).toEqual([3, 6, 9]);
  });

  it('shifts the build cursor for an edit inside what it has read', () => {
    const h = harness();
    const id = h.add(PROGRAM);
    h.outline.items(id);
    h.runChunks(); // lines 1..4

    // An insertion inside the built prefix moves every later line down by one.
    const own = ['O1000 (MAIN)', '(ROUGH)', 'T1 M6', '(EXTRA)', 'G0 X0.', 'M1', 'T2 M6', 'X10.', 'M30'];
    h.setText(id, own.join('\n'), { startLine: 4, endLineOld: 3, endLineNew: 4, flush: false });
    h.flush();
    expect(h.outline.toolLines(id)).toEqual([3, 7]);
    expect(get(h.outline.items(id)).map((item) => item.line)).toEqual([1, 2, 3, 7]);
  });
});

describe('lifecycle', () => {
  it('rebuilds when the document changes its profile', () => {
    const h = harness();
    const id = h.add(['0 BEGIN PGM A MM', '1 * - ROUGH', '2 TOOL CALL 1 Z S100', '3 END PGM A MM'].join('\n'));
    h.flush();
    expect(h.outline.toolLines(id)).toEqual([]); // read as Fanuc: nothing matches

    h.docs.update(id, { profileId: KLARTEXT });
    h.flush();
    expect(h.outline.toolLines(id)).toEqual([3]);
  });

  it('classifies nothing when the profile id is unknown', () => {
    const h = harness();
    const id = h.add(PROGRAM, 'no-such-profile');
    h.flush();
    expect(get(h.outline.items(id))).toEqual([]);
    expect(h.outline.itemAt(id, 3)).toBeNull();
  });

  it('drops the index when the document closes', async () => {
    const h = harness();
    const id = h.add(PROGRAM);
    h.flush();
    expect(h.outline.toolLines(id)).toEqual([3, 6]);

    const ready = h.outline.whenReady(id);
    h.docs.remove(id);
    // A closed document resolves its waiters instead of leaving them hanging.
    await ready;
    expect(h.pending()).toBe(0);
    // Asking again starts from nothing, because the model is gone with the document.
    expect(get(h.outline.items(id))).toEqual([]);
  });

  it('stops listening when the service is stopped', () => {
    const h = harness();
    const id = h.add(PROGRAM);
    h.flush();
    h.stop();
    h.edit(id, 4, 'T7 M6');
    expect(h.pending()).toBe(0);
  });
});

describe('itemAt', () => {
  it('answers the innermost item, live', () => {
    const h = harness();
    const id = h.add(PROGRAM);
    h.flush();
    expect(h.outline.itemAt(id, 4)?.line).toBe(3);
    expect(h.outline.itemAt(id, 5)?.kind).toBe('stop');
    expect(h.outline.itemAt(id, 7)?.line).toBe(6);

    h.edit(id, 4, '(FINISH)');
    expect(h.outline.itemAt(id, 4)?.kind).toBe('comment');
  });
});

// --- M12: the grouped program map, the channel's tool lines, the jump lines --------------

const SECTIONS: ChannelSet = {
  layout: 'single-file',
  self: null,
  members: [
    { kind: 'section', channel: { id: '1', name: 'Turret A', index: 0 }, docId: 'd1', ranges: [{ startLine: 3, endLine: 6 }] },
    { kind: 'section', channel: { id: '2', name: 'Turret B', index: 1 }, docId: 'd1', ranges: [{ startLine: 7, endLine: 9 }, { startLine: 11, endLine: 12 }] },
  ],
  missing: [],
  outside: [{ startLine: 1, endLine: 2 }, { startLine: 10, endLine: 10 }],
  marks: [
    { ruleId: 'w', mark: 'M901', line: 5, channel: '1', partners: ['2'], blocking: true },
    { ruleId: 'w', mark: 'M902', line: 8, channel: '2', partners: ['1'], blocking: false },
    { ruleId: 'w', mark: 'M903', line: 12, channel: '2', partners: ['1'], blocking: true },
    { ruleId: 'stops-and-ends', mark: '', line: 12, channel: '2', partners: ['1'], blocking: true },
  ],
  problems: [],
  truncated: false,
};

describe('the program map with channels', () => {
  const lines = ['O1000 (MAIN)', '(HEAD)', 'G13', 'T1 M6', 'M901', 'X1.', 'G14', 'T2 M6', 'M902', '(SHARED)', 'G14', 'M903'].join('\n');

  it('groups the items by channel, from every range, with the blocking marks as sync rows', () => {
    const h = harness({
      channels: { forDoc: () => SECTIONS, revision: writable(0), ruleLabel: () => 'Waits' },
    });
    const id = h.add(lines);
    h.flush();
    const rows = get(h.outline.items(id));
    expect(rows.map((r) => [r.kind, r.text])).toEqual([
      ['channel', 'Turret A'],
      ['channel', 'Turret B'],
      ['channel', 'Outside the channels'],
    ]);
    const kids = (n: number): string[] => (rows[n].children ?? []).map((c) => `${c.kind}:${c.line}`);
    expect(kids(0)).toEqual(['tool:4', 'sync:5']);
    expect(kids(1)).toEqual(['tool:8', 'sync:12']);
    expect(kids(2)).toContain('program:1');
    expect((rows[2] as { channelId?: string }).channelId).toBe('');
    // The stops-and-ends mark is the program-end row already; the non-blocking mark is not a row.
    expect(groupByChannel([], SECTIONS, (m) => m.mark)[1].children?.map((c) => c.text)).toEqual(['M903']);
  });

  it('is the P1 tree for a document without channels, and republishes when the channels change', () => {
    const revision = writable(0);
    let set: ChannelSet = { ...SECTIONS, layout: 'none', members: [] };
    const h = harness({ channels: { forDoc: () => set, revision, ruleLabel: () => '' } });
    const id = h.add(lines);
    h.flush();
    expect(get(h.outline.items(id))[0].kind).toBe('program');
    set = SECTIONS;
    revision.update((n) => n + 1);
    h.flush();
    expect(get(h.outline.items(id))[0].kind).toBe('channel');
  });

  it('M13 review NC-10: names a prefix rule\'s marks with the prefix, and an id-less mark by its rule', () => {
    // `M1` + two digits keys `M130` as `30`; the row reads `M130`, not `30`, which looks like a block number.
    const params: ChannelParams = {
      layout: 'single-file',
      list: [
        { id: '1', name: 'Turret A' },
        { id: '2', name: 'Turret B' },
      ],
      syncMarks: [{ id: 'p', label: 'Waits', match: { kind: 'prefix', prefix: 'M1', idDigits: { min: 2, max: 2 } }, partners: { kind: 'all' } }],
    };
    const set: ChannelSet = {
      ...SECTIONS,
      marks: [
        { ruleId: 'p', mark: '30', line: 5, channel: '1', partners: ['2'], blocking: true },
        { ruleId: 'p', mark: '30', line: 12, channel: '2', partners: ['1'], blocking: true },
        { ruleId: 'other', mark: '', line: 8, channel: '2', partners: ['1'], blocking: true },
      ],
    };
    const h = harness({ channels: { forDoc: () => set, revision: writable(0), ruleLabel: (_id, ruleId) => (ruleId === 'other' ? 'Other waits' : ''), params: () => params } });
    const id = h.add(lines);
    h.flush();
    const rows = get(h.outline.items(id));
    const syncs = (n: number): string[] => (rows[n].children ?? []).filter((c) => c.kind === 'sync').map((c) => c.text);
    expect([...syncs(0), ...syncs(1)]).toEqual(['M130', 'Other waits', 'M130']);
    // Without the machine's channel block the ids show as they are keyed. (A copy of the set:
    // the sync rows are cached per set object.)
    const bareSet: ChannelSet = { ...set };
    const bare = harness({ channels: { forDoc: () => bareSet, revision: writable(0), ruleLabel: () => '' } });
    const b = bare.add(lines);
    bare.flush();
    expect((get(bare.outline.items(b))[0].children ?? []).filter((c) => c.kind === 'sync').map((c) => c.text)).toEqual(['30']);
  });

  it('toolLines(id) is the P1 list and toolLines(id, channel) the lines inside that channel', () => {
    const plain = harness();
    const a = plain.add(lines);
    plain.flush();
    const h = harness({ channels: { forDoc: () => SECTIONS, revision: writable(0), ruleLabel: () => '' } });
    const id = h.add(lines);
    h.flush();
    expect(h.outline.toolLines(id)).toEqual(plain.outline.toolLines(a));
    expect(h.outline.toolLines(id)).toEqual([4, 8]);
    expect(h.outline.toolLines(id, '1')).toEqual([4]);
    expect(h.outline.toolLines(id, '2')).toEqual([8]);
  });
});

describe('the program map of a big program with channels (M12 performance fix F1)', () => {
  it('lists a channel’s waits up to the cap, and past it one row with their number on the first wait', () => {
    const few = big(SYNC_ROWS_MAX * 15);
    const rows = groupByChannel([], few.set, (m) => m.mark);
    expect(rows[0].children?.filter((c) => c.kind === 'sync')).toHaveLength(SYNC_ROWS_MAX);
    const many = big(150_000);
    const grouped = groupByChannel([], many.set, (m) => m.mark);
    for (const [n, channel] of [[0, '1'], [1, '2']] as const) {
      const sync = (grouped[n].children ?? []).filter((c) => c.kind === 'sync');
      const first = many.set.marks.find((m) => m.channel === channel);
      expect(sync).toEqual([{ kind: 'sync', line: first?.line, text: '10000 wait codes (Alt+F7 steps through them)', count: 10_000 }]);
    }
  });

  it('keeps the rows an edit did not change, so the panel redraws only the changed ones', () => {
    const { lines, set } = big(150_000);
    const h = harness({ channels: { forDoc: () => set, revision: writable(0), ruleLabel: () => '' }, chunkLines: 20_000 });
    const id = h.add(lines.join('\n'));
    h.flush();
    const before = get(h.outline.items(id));
    expect(before[0].children?.length).toBeLessThan(SYNC_ROWS_MAX);
    // A tool written over a motion line of channel 1 (no line moves).
    h.edit(id, 20_000, 'T09 M6');
    h.flush();
    const after = get(h.outline.items(id));
    const tools = (n: number, rows: typeof after) => (rows[n].children ?? []).filter((c) => c.kind === 'tool').map((c) => c.line);
    expect(tools(0, after)).toContain(20_000);
    expect(after[1]).toBe(before[1]); // channel 2 untouched: the same object
    expect(after[0].children?.[0]).toBe(before[0].children?.[0]); // the rows before the edit too
    expect(reuseRows(after, groupByChannel([], set, (m) => m.mark))).not.toBe(after);
  });

  it('does not push an edit’s publish back when the channels change while it waits', () => {
    const revision = writable(0);
    const queue: { fn: () => void; ms: number; cancelled: boolean }[] = [];
    const schedule = (fn: () => void, ms: number) => {
      const task = { fn, ms, cancelled: false };
      queue.push(task);
      return () => {
        task.cancelled = true;
      };
    };
    const drain = (): void => {
      for (let task = queue.find((t) => !t.cancelled); task !== undefined; task = queue.find((t) => !t.cancelled)) {
        queue.splice(queue.indexOf(task), 1);
        task.fn();
      }
    };
    const h = harness({ schedule, channels: { forDoc: () => SECTIONS, revision, ruleLabel: () => '' } });
    const id = h.add(['O1000 (MAIN)', 'G13', 'T1 M6', 'M901', 'X1.'].join('\n'));
    drain();
    h.edit(id, 5, 'T3 M6');
    const waiting = queue.filter((t) => !t.cancelled && t.ms === 150);
    expect(waiting).toHaveLength(1);
    // The channels re-resolve on their own 150 ms, just before the map's publish runs.
    revision.update((n) => n + 1);
    expect(waiting[0].cancelled).toBe(false);
    expect(queue.filter((t) => !t.cancelled && t.ms === 150)).toEqual(waiting);
  });
});

describe('computeJumpLines', () => {
  const lathe = cpOf('fanuc-lathe');
  const channelOf = (line: number): string => (line <= 6 ? 'a' : 'b');

  it('names a targeted block number and a backward jump, and not a plain number', () => {
    const lines = ['N10 G0 X1.', 'N20 M901 P12', 'N30 G1 X2.', 'GOTO 10', 'N40 M902 P12', 'N50 G0'];
    expect(computeJumpLines(lines, lathe, () => 'a')).toEqual({ a: [1, 4] });
  });

  it('keeps a jump inside its own channel', () => {
    const lines = ['N10 G0', 'M901', 'GOTO 10', 'M902', 'G0', 'M903', 'N10 G1', 'M904'];
    expect(computeJumpLines(lines, lathe, channelOf)).toEqual({ a: [1, 3] });
  });

  it('counts a line of a shared section in each of its channels', () => {
    const lines = ['N10 G0', 'M901', 'GOTO 10', 'M902'];
    expect(computeJumpLines(lines, lathe, () => ['a', 'b'])).toEqual({ a: [1, 3], b: [1, 3] });
    // An empty list is "outside every section".
    expect(computeJumpLines(lines, lathe, () => [])).toEqual({ '': [1, 3] });
  });

  it('is empty for a program with no jump', () => {
    expect(computeJumpLines(['N10 M901', 'N20 M902'], lathe, () => 'a')).toEqual({});
  });

  it('names the first and the last line of a Fanuc WHILE/DO/END loop (NC-04)', () => {
    const lines = ['G0 X1.', 'WHILE[#1LT2]DO1', 'M901', '#1=#1+1', 'END1', 'M902'];
    expect(computeJumpLines(lines, lathe, () => 'a')).toEqual({ a: [2, 5] });
  });

  it('names the loop lines of a Sinumerik REPEAT, WHILE, FOR and LOOP, per channel', () => {
    const sinu = cpOf('sinumerik');
    const lines = ['REPEAT', 'WAITM(1,1,2)', 'UNTIL R1>3', 'N10 WHILE R1<3', 'R1=R1+1', 'ENDWHILE', 'LOOP', 'ENDLOOP', 'FOR R1=1 TO 3', 'ENDFOR', '; WHILE in a comment'];
    expect(computeJumpLines(lines, sinu, (line) => (line <= 6 ? 'a' : 'b'))).toEqual({ a: [1, 3, 4, 6], b: [7, 8, 9, 10] });
  });
});

// M13 (WP13.2, AD-29): a reload compiles every profile again. The index is rebuilt for a
// document whose profile reads differently, and only for that one.
describe('a profile reload', () => {
  /** The program map of a Fanuc profile whose comment rule is gone. */
  function withoutStops(): CompiledProfile {
    const profile = structuredClone(profileOf(FANUC));
    profile.outline = profile.outline.filter((rule) => rule.kind !== 'comment');
    return compileProfile(profile);
  }

  function reloading() {
    const revision = writable(0);
    const views = new Map<string, CompiledProfile>(COMPILED);
    const h = harness({
      effective: (id: DocId) => {
        const profileId = h.docs.get(id)?.profileId;
        const cp = profileId === undefined ? undefined : views.get(profileId);
        return cp === undefined ? null : { cp, key: profileId as string };
      },
      profileRevision: revision,
    });
    return { h, views, bump: () => revision.update((n) => n + 1) };
  }

  it('rebuilds the index of a document whose profile reads differently', () => {
    const { h, views, bump } = reloading();
    const id = h.add(PROGRAM);
    h.flush();
    expect(get(h.outline.items(id)).some((item) => item.kind === 'comment')).toBe(true);

    views.set(FANUC, withoutStops());
    bump();
    h.flush();
    expect(get(h.outline.items(id)).some((item) => item.kind === 'comment')).toBe(false);
  });

  it('keeps the index when a reload made an equal profile (a new object, the same content)', () => {
    const { h, views, bump } = reloading();
    const id = h.add(PROGRAM);
    h.flush();
    const before = get(h.outline.items(id));

    views.set(FANUC, cpOf(FANUC));
    bump();
    expect(h.pending()).toBe(0);
    expect(get(h.outline.items(id))).toBe(before);
  });

  it('5b-12: hands the macro calls of the code database on, and rebuilds only when they are others', () => {
    const revision = writable(0);
    const cp = cpOf(FANUC);
    let macros: MacroLines | null = null;
    const h = harness({ effective: () => ({ cp, key: 'k', macros }), profileRevision: revision });
    const id = h.add(['T1 M6', 'G65 P9010 T5 M6', 'M30'].join('\n'));
    h.flush();
    expect(h.outline.toolLines(id)).toEqual([1, 2]);

    macros = macroLinesOf(viewOf(FANUC).db);
    revision.set(1);
    h.flush();
    expect(h.outline.toolLines(id)).toEqual([1]);

    const before = get(h.outline.items(id));
    macros = macroLinesOf({ ...viewOf(FANUC).db });
    revision.set(2);
    expect(h.pending()).toBe(0);
    expect(get(h.outline.items(id))).toBe(before);
  });

  it('survives a document whose profile has gone for the moment of the bump', () => {
    const { h, views, bump } = reloading();
    const id = h.add(PROGRAM);
    h.flush();
    views.delete(FANUC);
    expect(() => bump()).not.toThrow();
    expect(get(h.outline.items(id)).length).toBeGreaterThan(0);
  });
});

// 5d-54: the service gives the index what finds the ISO parts of the document, and nothing where there is none.
describe('the lines a document leaves unread', () => {
  it('are one row of the published map', () => {
    const h = harness({ unread: () => () => [{ first: 3, last: 5, text: 'ISO part' }] });
    const id = h.add(PROGRAM);
    h.outline.items(id);
    h.flush();
    expect(get(h.outline.items(id)).map((item) => [item.line, item.text])).toContainEqual([3, 'ISO part']);
    expect(h.outline.toolLines(id)).toEqual([6]);
    const plain = harness({ unread: () => undefined });
    const other = plain.add(PROGRAM);
    plain.outline.items(other);
    plain.flush();
    expect(plain.outline.toolLines(other)).toEqual([3, 6]);
  });
});
