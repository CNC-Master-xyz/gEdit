// The materials table's store (stores/materials.ts), over a fake of the Rust side: what
// `materials_load` answers for a missing, broken or newer file, and what is written back.

import { get } from 'svelte/store';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createMaterialsStore, type MaterialsStore, type MaterialsStoreDeps } from './materials';
import { STARTER_LIST } from '$lib/core/calculator/materials';
import type { MaterialsLoad } from '$lib/platform/commands';

interface Fake extends MaterialsStoreDeps {
  /** The file on disk, or null when there is none. */
  file: Record<string, unknown> | null;
  /** What Rust says is wrong with it; then `materials` is `{}` unless the file is a newer one. */
  error: string | null;
  saved: Record<string, unknown>[];
  opened: string[][];
  remembered: string | null;
  loads: number;
}

function fake(file: Record<string, unknown> | null = null, error: string | null = null): Fake {
  const state: Fake = {
    file,
    error,
    saved: [],
    opened: [],
    remembered: null,
    loads: 0,
    async load(): Promise<MaterialsLoad> {
      state.loads += 1;
      return structuredClone({
        materials: state.file ?? {},
        error: state.error,
        missing: state.file === null && state.error === null,
        path: '/cfg/materials.json',
      });
    },
    async save(next) {
      state.file = structuredClone(next);
      state.saved.push(state.file);
    },
    async replace() {
      const had = state.file !== null || state.error !== null;
      state.file = null;
      state.error = null;
      return had ? 'materials.json.bak' : null;
    },
    grantFile: async () => '/cfg/materials.json',
    async open(paths) {
      state.opened.push(paths);
    },
    docByPath: (path) => (path === '/cfg/materials.json' && state.opened.length > 0 ? 'doc-1' : undefined),
    last: {
      read: () => state.remembered,
      write: (id) => {
        state.remembered = id;
      },
    },
  };
  return state;
}

const rowsOnDisk = (deps: Fake): Record<string, unknown>[] => (deps.file?.materials ?? []) as Record<string, unknown>[];
const onDisk = (deps: Fake, id: string): Record<string, unknown> | undefined => rowsOnDisk(deps).find((row) => row.id === id);

const own = {
  $version: 1,
  later: 'kept',
  materials: [
    { id: 'a', name: 'Alpha', kc: 1000, verify: true, extra: 1 },
    { id: 'broken', name: 'No value' },
    { id: 'z', name: 'Zed', group: 'P', kc: 2000 },
  ],
};

let deps: Fake;
let store: MaterialsStore;
const rows = () => get(store.state).rows;

function start(file: Record<string, unknown> | null = null, error: string | null = null): void {
  deps = fake(file === null ? null : structuredClone(file), error);
  store = createMaterialsStore(deps);
}

describe('without a file', () => {
  beforeEach(() => start());

  it('shows the starter list and writes nothing', async () => {
    expect(get(store.state).loaded).toBe(false);
    await store.load();
    expect(get(store.state).loaded).toBe(true);
    expect(rows()).toHaveLength(STARTER_LIST.rows.length);
    expect(rows().every((row) => row.verify)).toBe(true);
    expect(get(store.info).source).toBe(STARTER_LIST.source);
    expect(deps.saved).toEqual([]);
  });

  it('writes the whole starter list with the first change', async () => {
    await store.load();
    await store.update('alloy-steel', { kc: 3300 });
    expect(deps.saved).toHaveLength(1);
    expect(rowsOnDisk(deps)).toHaveLength(STARTER_LIST.rows.length);
    expect(deps.file?.source).toBe(STARTER_LIST.source);
    expect(onDisk(deps, 'alloy-steel')?.kc).toBe(3300);
    expect(onDisk(deps, 'alloy-steel')).not.toHaveProperty('verify');
    expect(onDisk(deps, 'nickel-alloy')?.verify).toBe(true);
  });

  it('reads the file once however often load() is called, and again with reload()', async () => {
    await Promise.all([store.load(), store.load()]);
    await store.load();
    expect(deps.loads).toBe(1);
    deps.file = { materials: [{ id: 'x', name: 'X', kc: 500 }] };
    await store.reload();
    expect(rows().map((row) => row.id)).toEqual(['x']);
  });
});

describe('the verify mark', () => {
  beforeEach(async () => {
    start(own);
    await store.load();
  });

  it('goes with a change', async () => {
    await store.update('a', { note: 'mine' });
    expect(store.get('a')?.verify).toBeUndefined();
    expect(onDisk(deps, 'a')).toEqual({ id: 'a', name: 'Alpha', kc: 1000, note: 'mine', extra: 1 });
  });

  it('stays when nothing was changed, and nothing is written', async () => {
    await store.update('a', { name: ' Alpha ', kc: 1000, group: undefined, note: undefined });
    expect(deps.saved).toEqual([]);
    expect(store.get('a')?.verify).toBe(true);
  });

  it('goes with Confirm, which writes only then', async () => {
    await store.confirm('z');
    expect(deps.saved).toEqual([]);
    await store.confirm('a');
    expect(onDisk(deps, 'a')).toEqual({ id: 'a', name: 'Alpha', kc: 1000, extra: 1 });
    expect(store.get('a')?.verify).toBeUndefined();
  });
});

describe('changes', () => {
  beforeEach(async () => {
    start(own);
    await store.load();
  });

  it('keep the broken row, unknown members and the order of the file', async () => {
    const id = await store.add({ name: 'Beta', kc: 1500, group: 'K' });
    expect(id).toBe('beta');
    await store.remove('z');
    expect(rowsOnDisk(deps).map((row) => row.id)).toEqual(['a', 'broken', 'beta']);
    expect(deps.file?.later).toBe('kept');
    expect(onDisk(deps, 'broken')).toEqual({ id: 'broken', name: 'No value' });
    expect(onDisk(deps, 'a')?.extra).toBe(1);
    expect(get(store.state).problems.map((problem) => problem.id)).toEqual(['broken']);
  });

  it('clear a group or a note that is patched to undefined', async () => {
    await store.update('z', { group: undefined });
    expect(onDisk(deps, 'z')).toEqual({ id: 'z', name: 'Zed', kc: 2000 });
  });

  it('copy a row under a free name and id, with its mark', async () => {
    const id = await store.duplicate('a');
    expect(store.get(id)).toEqual({ id: 'alpha-2', name: 'Alpha (2)', kc: 1000, verify: true });
  });

  it('refuse what would be a broken row, and write nothing', async () => {
    await expect(store.add({ name: 'ALPHA', kc: 500 })).rejects.toThrow('already a material');
    await expect(store.add({ name: '', kc: 500 })).rejects.toThrow('name');
    await expect(store.update('z', { kc: 0 })).rejects.toThrow('cutting force');
    await expect(store.remove('nothing')).rejects.toThrow('no longer');
    expect(deps.saved).toEqual([]);
  });

  it('never give a new row the id of a broken one', async () => {
    expect(await store.add({ name: 'broken', kc: 500 })).toBe('broken-2');
  });

  it('start from the file as it is, so a hand edit in between survives', async () => {
    deps.file = { ...own, materials: [...own.materials, { id: 'hand', name: 'Hand', kc: 700 }] };
    await store.update('z', { kc: 2100 });
    expect(onDisk(deps, 'hand')).toBeDefined();
    expect(rows().map((row) => row.id)).toContain('hand');
  });

  it('made at once do not drop each other', async () => {
    await Promise.all([store.add({ name: 'One', kc: 100 }), store.add({ name: 'Two', kc: 200 })]);
    expect(rowsOnDisk(deps).map((row) => row.id)).toEqual(['a', 'broken', 'z', 'one', 'two']);
  });
});

describe('a file that cannot be used', () => {
  it('that is no JSON leaves no rows, refuses writes and says why', async () => {
    start(null, 'materials.json: invalid JSON (line 1)');
    await expect(store.load()).resolves.toBeUndefined();
    expect(get(store.state)).toMatchObject({ loaded: true, rows: [], blocked: 'materials.json: invalid JSON (line 1)' });
    await expect(store.add({ name: 'New', kc: 500 })).rejects.toThrow('invalid JSON');
    await expect(store.confirm('alloy-steel')).rejects.toThrow('invalid JSON');
    expect(deps.saved).toEqual([]);
  });

  it('gives way to the starter list on Start Again, which names the copy', async () => {
    start(null, 'materials.json: invalid JSON');
    await store.load();
    expect(await store.startAgain()).toBe('materials.json.bak');
    expect(get(store.state).blocked).toBeNull();
    expect(rows()).toHaveLength(STARTER_LIST.rows.length);
  });

  it('whose list is no list is blocked too', async () => {
    start({ materials: 'none' });
    await store.load();
    expect(get(store.state).blocked).toContain('not a list');
    await expect(store.add({ name: 'New', kc: 500 })).rejects.toThrow();
    expect(deps.saved).toEqual([]);
  });

  it('of a newer gEdit is used and never written', async () => {
    start({ $version: 2, materials: [{ id: 'a', name: 'A', kc: 500 }] }, 'materials.json: written by a newer gEdit');
    await store.load();
    expect(rows().map((row) => row.id)).toEqual(['a']);
    expect(get(store.info).newer).toBe(true);
    expect(get(store.state).blocked).toContain('newer');
    await expect(store.remove('a')).rejects.toThrow('newer');
    expect(deps.saved).toEqual([]);
  });

  it('of which even the reading fails does not make load() reject', async () => {
    start();
    deps.load = async () => {
      throw new Error('no backend');
    };
    await expect(store.load()).resolves.toBeUndefined();
    expect(get(store.state).blocked).toBe('no backend');
  });

  it('a failed write leaves the table as it was', async () => {
    start(own);
    await store.load();
    const save = vi.fn(async () => {
      throw new Error('disk full');
    });
    deps.save = save;
    await expect(store.remove('z')).rejects.toThrow('disk full');
    expect(save).toHaveBeenCalledTimes(1);
    expect(store.get('z')).toBeDefined();
  });
});

describe('the last pick', () => {
  it('is remembered, read again at the next start and null when the row is gone', async () => {
    start(own);
    await store.load();
    expect(get(store.last)).toBeNull();
    store.pick('z');
    expect(deps.remembered).toBe('z');
    expect(get(store.last)?.name).toBe('Zed');

    const next = createMaterialsStore(deps);
    await next.load();
    expect(get(next.last)?.name).toBe('Zed');
    await next.remove('z');
    expect(get(next.last)).toBeNull();
  });
});

describe('the file as a document', () => {
  it('is written first when there is none, then granted and opened', async () => {
    start();
    await store.load();
    expect(store.isMaterialsDocument('doc-1')).toBe(false);
    await store.openFile();
    expect(rowsOnDisk(deps)).toHaveLength(STARTER_LIST.rows.length);
    expect(deps.opened).toEqual([['/cfg/materials.json']]);
    expect(store.isMaterialsDocument('doc-1')).toBe(true);
    expect(store.isMaterialsDocument('doc-2')).toBe(false);
  });

  it('is opened as it is when there is one, also a broken one', async () => {
    start(null, 'materials.json: invalid JSON');
    await store.openFile();
    expect(deps.saved).toEqual([]);
    expect(deps.opened).toHaveLength(1);
  });
});
