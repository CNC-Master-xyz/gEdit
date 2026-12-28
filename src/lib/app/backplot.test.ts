// The backplot service with a fake editor, a fake command and fake timers: it computes only
// while the panel is on show, for the active program, at once on show and on a switch, 400 ms
// after the last edit up to AUTO_LINE_LIMIT lines and `stale` above it, one run at a time, never
// shows an outdated or another document's result, and turns every failure into `refused`.

import { get, writable } from 'svelte/store';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { makeData } from '$lib/core/backplot/testData';
import { AUTO_LINE_LIMIT, DEBOUNCE_MS, channelIndexOf, createBackplotRequest, createBackplotService, type BackplotService } from './backplot';
import type { DocumentContextRequest } from './documentContext';
import type { DocMeta } from './types';

interface Deferred {
  context: unknown;
  text: string;
  resolve(text: string): void;
  reject(error: unknown): void;
}

const DATA = JSON.stringify(makeData([{ from: [0, 0, 0], to: [10, 0, 0] }]));

function meta(id: string, path: string | null, profileId = 'fanuc-mill'): DocMeta {
  return { id, path, profileId, title: id } as unknown as DocMeta;
}

let metas: Map<string, DocMeta>;
let activeId: string | null;
let active: ReturnType<typeof writable<DocMeta | null>>;
let versions: Map<string, number>;
let lineCounts: Map<string, number>;
let contentListeners: ((id: string) => void)[];
let activateListeners: ((id: string | null) => void)[];
let revision: ReturnType<typeof writable<number>>;
let calls: Deferred[];
let requestError: Error | null;
let service: BackplotService;

function activate(id: string | null): void {
  activeId = id;
  active.set(id === null ? null : (metas.get(id) ?? null));
  for (const cb of activateListeners) cb(id);
}

function edit(id: string, lines?: number): void {
  versions.set(id, (versions.get(id) ?? 1) + 1);
  if (lines !== undefined) lineCounts.set(id, lines);
  for (const cb of contentListeners) cb(id);
}

async function settle(): Promise<void> {
  for (let i = 0; i < 5; i++) await Promise.resolve();
}

beforeEach(() => {
  vi.useFakeTimers();
  metas = new Map([
    ['a', meta('a', 'C:/jobs/a.nc')],
    ['b', meta('b', 'C:/jobs/b.nc')],
    ['json', meta('json', 'C:/cfg/settings.json')],
  ]);
  activeId = 'a';
  active = writable<DocMeta | null>(metas.get('a') ?? null);
  versions = new Map([
    ['a', 1],
    ['b', 1],
    ['json', 1],
  ]);
  lineCounts = new Map([
    ['a', 10],
    ['b', 10],
    ['json', 10],
  ]);
  contentListeners = [];
  activateListeners = [];
  revision = writable(0);
  calls = [];
  requestError = null;
  service = createBackplotService({
    docs: {
      getActiveId: () => activeId,
      get: (id) => metas.get(id),
      active: { subscribe: active.subscribe },
    },
    editor: {
      versionId: (id) => versions.get(id) ?? 0,
      getLineCount: (id) => lineCounts.get(id) ?? 0,
      onDidChangeContent: (cb) => {
        const listener = (id: string): void => cb(id, { startLine: 1, endLineOld: 1, endLineNew: 1, flush: false, versionId: versions.get(id) ?? 0 });
        contentListeners.push(listener);
        return () => (contentListeners = contentListeners.filter((x) => x !== listener));
      },
      onDidActivate: (cb) => {
        activateListeners.push(cb);
        return () => (activateListeners = activateListeners.filter((x) => x !== cb));
      },
    },
    request: (docId) => {
      if (requestError !== null) throw requestError;
      return { context: { doc: docId }, text: `text of ${docId}` };
    },
    compute: (context, text) =>
      new Promise<string>((resolve, reject) => {
        calls.push({ context, text, resolve, reject });
      }),
    revisions: [revision],
    schedule: (fn, ms) => {
      const handle = setTimeout(fn, ms);
      return () => clearTimeout(handle);
    },
    now: () => Date.now(),
    channelAt: (_id, line) => (line > 5 ? { id: 'ch2', name: 'Turret 2' } : { id: 'ch1', name: 'Turret 1' }),
  });
});

afterEach(() => {
  service.dispose();
  vi.useRealTimers();
});

describe('when it computes', () => {
  it('computes nothing while the panel is hidden, and the active program once it is on show', async () => {
    edit('a');
    vi.advanceTimersByTime(DEBOUNCE_MS * 2);
    expect(calls).toHaveLength(0);

    service.setVisible(true);
    expect(calls).toHaveLength(1);
    expect(calls[0].context).toEqual({ doc: 'a' });
    expect(calls[0].text).toBe('text of a');
    expect(get(service.state)).toMatchObject({ docId: 'a', status: 'computing', data: null });

    calls[0].resolve(DATA);
    await settle();
    const state = get(service.state);
    expect(state).toMatchObject({ docId: 'a', empty: null, status: 'ready', error: null, version: versions.get('a') });
    expect(state.data?.seg.line).toEqual([2]);
  });

  it('does not compute again on a second show when nothing changed', async () => {
    service.setVisible(true);
    calls[0].resolve(DATA);
    await settle();
    service.setVisible(false);
    service.setVisible(true);
    expect(calls).toHaveLength(1);
    expect(get(service.state).status).toBe('ready');
  });

  it('computes an edited program 400 ms after the last edit, once for a burst', async () => {
    service.setVisible(true);
    calls[0].resolve(DATA);
    await settle();

    edit('a');
    vi.advanceTimersByTime(DEBOUNCE_MS - 1);
    edit('a');
    vi.advanceTimersByTime(DEBOUNCE_MS - 1);
    expect(calls).toHaveLength(1);
    vi.advanceTimersByTime(1);
    expect(calls).toHaveLength(2);
    // The old plot stays on show while the new one is computed.
    expect(get(service.state)).toMatchObject({ status: 'computing' });
    expect(get(service.state).data).not.toBeNull();
  });

  it('leaves a long program stale after an edit, and computes it on refresh', async () => {
    expect(AUTO_LINE_LIMIT).toBe(20_000);
    lineCounts.set('a', AUTO_LINE_LIMIT + 1);
    service.setVisible(true);
    expect(calls).toHaveLength(1); // the show computes whatever the size
    calls[0].resolve(DATA);
    await settle();

    edit('a');
    vi.advanceTimersByTime(DEBOUNCE_MS * 3);
    expect(calls).toHaveLength(1);
    expect(get(service.state).status).toBe('stale');
    expect(get(service.state).data).not.toBeNull();

    service.refresh();
    expect(calls).toHaveLength(2);
    calls[1].resolve(DATA);
    await settle();
    expect(get(service.state)).toMatchObject({ status: 'ready', version: versions.get('a') });
  });

  it('counts the lines a program runs in calls: a short one that runs many is stale after an edit', async () => {
    const plot = JSON.parse(DATA);
    const n = AUTO_LINE_LIMIT + 1;
    const triple = [0, 0, 0];
    plot.pt = {
      line: new Array(n).fill(1),
      at: Array.from({ length: n }, () => triple).flat(),
      vec: Array.from({ length: n }, () => triple).flat(),
      vecSource: new Array(n).fill(0),
    };
    service.setVisible(true);
    calls[0].resolve(JSON.stringify(plot));
    await settle();
    expect(get(service.state).status).toBe('ready');
    edit('a');
    vi.advanceTimersByTime(DEBOUNCE_MS * 3);
    expect(calls).toHaveLength(1);
    expect(get(service.state).status).toBe('stale');
  });

  it('computes at once on a switch of the active program', async () => {
    service.setVisible(true);
    calls[0].resolve(DATA);
    await settle();
    activate('b');
    expect(calls).toHaveLength(2);
    expect(calls[1].context).toEqual({ doc: 'b' });
  });

  it('computes again after a profile change of the active program, and after a revision bump', async () => {
    service.setVisible(true);
    calls[0].resolve(DATA);
    await settle();

    metas.set('a', meta('a', 'C:/jobs/a.nc', 'fanuc-lathe'));
    active.set(metas.get('a') ?? null);
    expect(calls).toHaveLength(2);
    calls[1].resolve(DATA);
    await settle();

    revision.set(1);
    expect(calls).toHaveLength(2);
    vi.advanceTimersByTime(DEBOUNCE_MS);
    expect(calls).toHaveLength(3);
  });

  it('listens to nothing once hidden', async () => {
    service.setVisible(true);
    calls[0].resolve(DATA);
    await settle();
    service.setVisible(false);
    edit('a');
    activate('b');
    vi.advanceTimersByTime(DEBOUNCE_MS * 2);
    expect(calls).toHaveLength(1);
    expect(contentListeners).toHaveLength(0);
    expect(activateListeners).toHaveLength(0);
  });
});

describe('one run at a time, never an outdated plot', () => {
  it('waits for the running compute and then starts the newer one', async () => {
    service.setVisible(true);
    edit('a');
    vi.advanceTimersByTime(DEBOUNCE_MS);
    expect(calls).toHaveLength(1); // the second waits
    calls[0].resolve(DATA);
    await settle();
    expect(calls).toHaveLength(2);
  });

  it('drops a result for an older version of the program', async () => {
    service.setVisible(true);
    edit('a'); // version 2 while version 1 is computed
    calls[0].resolve(DATA);
    await settle();
    expect(get(service.state).data).toBeNull();
    expect(get(service.state).status).toBe('computing');
    vi.advanceTimersByTime(DEBOUNCE_MS);
    expect(calls).toHaveLength(2);
    calls[1].resolve(DATA);
    await settle();
    expect(get(service.state)).toMatchObject({ status: 'ready', version: 2 });
  });

  it('computes again when the text moved on without an edit being seen (a new document gets its model late)', async () => {
    service.setVisible(true);
    versions.set('a', 2); // the model is created while Rust reads the empty start: no content event
    calls[0].resolve(DATA);
    await settle();
    expect(calls).toHaveLength(2);
    expect(get(service.state).status).toBe('computing');
    calls[1].resolve(DATA);
    await settle();
    expect(get(service.state)).toMatchObject({ status: 'ready', version: 2 });
  });

  it('never shows the result of another program, and keeps it for that program', async () => {
    service.setVisible(true);
    activate('b'); // a is still running: b waits
    expect(calls).toHaveLength(1);
    expect(get(service.state)).toMatchObject({ docId: 'b', status: 'computing', data: null });
    calls[0].resolve(DATA);
    await settle();
    expect(get(service.state)).toMatchObject({ docId: 'b', status: 'computing', data: null });
    expect(calls).toHaveLength(2);
    expect(calls[1].context).toEqual({ doc: 'b' });

    calls[1].resolve(DATA);
    await settle();
    activate('a');
    expect(calls).toHaveLength(2); // a's plot was kept
    expect(get(service.state)).toMatchObject({ docId: 'a', status: 'ready' });
  });

  it('says since when it computes, for the elapsed seconds', async () => {
    const start = Date.now();
    service.setVisible(true);
    expect(get(service.state).computingSince).toBe(start);
    vi.advanceTimersByTime(3000);
    expect(get(service.state).computingSince).toBe(start);
    calls[0].resolve(DATA);
    await settle();
    expect(get(service.state).computingSince).toBeNull();
  });
});

describe('failures and empty states', () => {
  it('turns a rejection into refused with its text', async () => {
    service.setVisible(true);
    calls[0].reject('The backplot needs a dialect profile.');
    await settle();
    expect(get(service.state)).toMatchObject({ status: 'refused', error: 'The backplot needs a dialect profile.', data: null });
  });

  it('turns a context that cannot be built into refused, without calling Rust', () => {
    requestError = new Error('No profile');
    service.setVisible(true);
    expect(calls).toHaveLength(0);
    expect(get(service.state)).toMatchObject({ status: 'refused', error: 'No profile' });
  });

  it('turns data that does not pass the check into refused', async () => {
    service.setVisible(true);
    calls[0].resolve('{"units":"furlong"}');
    await settle();
    expect(get(service.state).status).toBe('refused');
    expect(get(service.state).error).toContain('units');
  });

  it('shows an empty state for a file that is not a program, and for no document', () => {
    activeId = 'json';
    active.set(metas.get('json') ?? null);
    service.setVisible(true);
    expect(calls).toHaveLength(0);
    expect(get(service.state)).toMatchObject({ docId: 'json', empty: 'not-nc', status: 'idle' });

    activate(null);
    expect(get(service.state)).toMatchObject({ docId: null, empty: 'no-document' });
  });
});

describe('per-document choices', () => {
  it('keeps the view mode per document', () => {
    expect(service.modeOf('a')).toBeNull();
    service.setMode('a', '3d');
    expect(service.modeOf('a')).toBe('3d');
    expect(service.modeOf('b')).toBeNull();
  });

  it('takes the channel of the cursor line by default, and the chosen one after a choice', () => {
    const data = makeData([{ from: [0, 0, 0], to: [1, 0, 0] }], { channels: ['Turret 1', 'Turret 2'] });
    expect(service.channelOf('a', data, 8)).toBe(1);
    expect(service.channelOf('a', data, 2)).toBe(0);
    expect(service.channelOf('a', data, null)).toBe(0);
    service.setChannel('a', null);
    expect(service.channelOf('a', data, 8)).toBeNull();
    expect(service.channelOf('a', makeData([{ from: [0, 0, 0], to: [1, 0, 0] }]), 8)).toBeNull();
  });

  it('matches a channel by name, then by id, ignoring case', () => {
    expect(channelIndexOf(['CH1', 'CH2'], { id: 'ch2', name: 'Lower' })).toBe(1);
    expect(channelIndexOf(['upper', 'lower'], { id: 'x', name: 'LOWER' })).toBe(1);
    expect(channelIndexOf(['a'], null)).toBe(-1);
  });
});

describe('the controls the panel and the ribbon share', () => {
  it('starts with the rapid moves on and the rest off, and merges a patch', () => {
    expect(get(service.controls)).toEqual({ rapids: true, points: false, vectors: false, caliper: false });
    service.setControls({ points: true });
    service.setControls({ caliper: true, rapids: false });
    expect(get(service.controls)).toEqual({ rapids: false, points: true, vectors: false, caliper: true });
  });

  it('keeps the toggles while the panel is hidden, and drops the caliper', () => {
    service.setVisible(true);
    service.setControls({ points: true, vectors: true, caliper: true });
    service.setVisible(false);
    expect(get(service.controls)).toEqual({ rapids: true, points: true, vectors: true, caliper: false });
  });

  it('drops the caliper on dispose as well', () => {
    service.setControls({ caliper: true });
    service.dispose();
    expect(get(service.controls).caliper).toBe(false);
  });

  it('numbers the requests for Fit and the standard views, so the panel runs each once', () => {
    expect(get(service.viewRequest)).toBeNull();
    service.requestView('fit');
    expect(get(service.viewRequest)).toEqual({ seq: 1, view: 'fit' });
    service.requestView('fit');
    service.requestView('iso');
    expect(get(service.viewRequest)).toEqual({ seq: 3, view: 'iso' });
  });

  it('bumps prefs when a mode or a channel is chosen', () => {
    const seen: number[] = [];
    const stop = service.prefs.subscribe((n) => seen.push(n));
    service.setMode('a', '2d');
    service.setChannel('a', 1);
    stop();
    expect(seen).toEqual([0, 1, 2]);
  });

  it('turns the plot’s mode the other way round: from the machine type’s default, then back', async () => {
    service.toggleMode();
    expect(service.modeOf('a')).toBeNull();
    service.setVisible(true);
    calls[0].resolve(DATA);
    await settle();
    // `makeData` is a mill: 3D by default.
    service.toggleMode();
    expect(service.modeOf('a')).toBe('2d');
    service.toggleMode();
    expect(service.modeOf('a')).toBe('3d');
  });

  it('turns a lathe plot to 3D first', async () => {
    service.setVisible(true);
    calls[0].resolve(JSON.stringify(makeData([{ from: [10, null, 0], to: [10, null, -30] }], { machineType: 'lathe' })));
    await settle();
    service.toggleMode();
    expect(service.modeOf('a')).toBe('3d');
  });
});

describe('the request for a document', () => {
  const effective = { profile: { id: 'fanuc-mill' } } as never;

  function requestOf(over: { doc?: DocMeta; effective?: () => never; lines?: number } = {}) {
    const built: DocumentContextRequest[] = [];
    const doc = over.doc ?? meta('a', '/a.nc');
    const request = createBackplotRequest({
      docs: { get: (id) => (id === doc.id ? doc : undefined) },
      machines: { effective: over.effective ?? (() => effective) },
      editor: { getLineCount: () => over.lines ?? 40, getText: (id) => `text of ${id}` },
      context: { build: (r) => (built.push(r), { contract: 2 } as never) },
    });
    return { request, built, doc };
  }

  it('asks for the context of the whole document, at line 1, with no parameters, and sends the text with it', () => {
    const { request, built, doc } = requestOf();
    expect(request('a')).toEqual({ context: { contract: 2 }, text: 'text of a' });
    expect(built).toEqual([{ doc, effective, input: { scope: 'document', startLine: 1, endLine: 40 }, cursor: { line: 1, column: 1 }, params: {} }]);
  });

  it('takes an empty document as one line', () => {
    const { request, built } = requestOf({ lines: 0 });
    request('a');
    expect(built[0].input).toEqual({ scope: 'document', startLine: 1, endLine: 1 });
  });

  it('refuses a document that is gone, and a profile that cannot be loaded, with a message', () => {
    expect(() => requestOf().request('b')).toThrow('Open a program');
    const failing = requestOf({
      effective: () => {
        throw new Error('no profile');
      },
    });
    expect(() => failing.request('a')).toThrow('"fanuc-mill" of this program cannot be loaded');
    expect(failing.built).toEqual([]);
  });
});
