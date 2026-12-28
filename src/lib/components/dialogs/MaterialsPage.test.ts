// Settings ▸ Materials: the page's actions against the real store over a fake file, and the
// markup rendered with `svelte/server` (no DOM) for the test ids of the build plan.

import { render } from 'svelte/server';
import { get } from 'svelte/store';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import MaterialsPage, {
  confirmMaterial,
  copyMaterial,
  openMaterialsFile,
  problemLine,
  removeMaterial,
  startAgain,
  submitMaterial,
  type MaterialsPageDeps,
} from './MaterialsPage.svelte';
import { draftOfRow } from '$lib/core/calculator/materials';
import { createMaterialsStore, materials, type MaterialsStore } from '$lib/stores/materials';
import { t } from '$lib/i18n';

let file: Record<string, unknown> | null;
let failLoad: string | null;
let store: MaterialsStore;
let messages: { text: string; error: boolean; detail?: string }[];
let asked: string[];
let answer: boolean;
let deps: MaterialsPageDeps;

beforeEach(async () => {
  file = {
    $version: 1,
    materials: [
      { id: 'a', name: 'Alpha', group: 'P', kc: 1000, note: 'first', verify: true },
      { id: 'z', name: 'Zed', kc: 2000 },
    ],
  };
  failLoad = null;
  store = createMaterialsStore({
    load: async () => ({
      materials: structuredClone(failLoad === null ? (file ?? {}) : {}),
      error: failLoad,
      missing: file === null && failLoad === null,
      path: '/cfg/materials.json',
    }),
    save: async (next) => {
      file = structuredClone(next);
    },
    replace: async () => {
      file = null;
      failLoad = null;
      return 'materials.json.bak';
    },
    grantFile: async () => '/cfg/materials.json',
    open: async () => {
      throw new Error('no editor');
    },
    docByPath: () => undefined,
    last: { read: () => null, write: () => {} },
  });
  await store.load();
  messages = [];
  asked = [];
  answer = true;
  deps = {
    materials: store,
    dialogs: {
      confirm: async (o) => {
        asked.push(o.title);
        return answer;
      },
    },
    status: {
      show: (text, options) => {
        messages.push({ text, error: options?.error === true, detail: options?.detail });
      },
    },
    t,
  };
});

afterEach(() => vi.restoreAllMocks());

const onDisk = (id: string) => (file?.materials as Record<string, unknown>[]).find((row) => row.id === id);

describe('saving the form', () => {
  it('adds a row, with a decimal comma', async () => {
    const ok = await submitMaterial({ id: null, values: { name: 'Beta', group: '', kc: '1500,5', note: '' } }, deps);
    expect(ok).toBe(true);
    expect(onDisk('beta')).toEqual({ id: 'beta', name: 'Beta', kc: 1500.5 });
    expect(messages.at(-1)).toMatchObject({ text: t('materials.page.added', { name: 'Beta' }), error: false });
  });

  it('empties a group and a note that were cleared, and takes the verify mark away', async () => {
    const values = { ...draftOfRow(store.get('a')!), group: '' as const, note: '' };
    await submitMaterial({ id: 'a', values }, deps);
    expect(onDisk('a')).toEqual({ id: 'a', name: 'Alpha', kc: 1000 });
  });

  it('keeps the form open and says why when the write is refused', async () => {
    const ok = await submitMaterial({ id: null, values: { name: 'zed', group: '', kc: '500', note: '' } }, deps);
    expect(ok).toBe(false);
    expect(messages.at(-1)).toMatchObject({ text: t('materials.page.saveFailed'), error: true });
    expect(messages.at(-1)?.detail).toContain('already a material');
  });
});

describe('the buttons of a row', () => {
  it('copies and confirms', async () => {
    await copyMaterial(store.get('z')!, deps);
    expect(onDisk('zed-2')).toMatchObject({ name: 'Zed (2)', kc: 2000 });
    await confirmMaterial(store.get('a')!, deps);
    expect(onDisk('a')).not.toHaveProperty('verify');
  });

  it('removes only after a yes', async () => {
    answer = false;
    expect(await removeMaterial(store.get('z')!, deps)).toBe(false);
    expect(onDisk('z')).toBeDefined();
    answer = true;
    expect(await removeMaterial(store.get('z')!, deps)).toBe(true);
    expect(onDisk('z')).toBeUndefined();
    expect(asked).toEqual([t('materials.page.removeTitle', { name: 'Zed' }), t('materials.page.removeTitle', { name: 'Zed' })]);
  });
});

describe('a file that cannot be used', () => {
  it('is put aside only after a yes, and the message names the copy', async () => {
    failLoad = 'materials.json: invalid JSON';
    await store.reload();
    answer = false;
    expect(await startAgain(deps)).toBe(false);
    expect(failLoad).not.toBeNull();
    answer = true;
    expect(await startAgain(deps)).toBe(true);
    expect(get(store.state).blocked).toBeNull();
    expect(messages.at(-1)?.text).toBe(t('materials.page.startedAgain', { name: 'materials.json.bak' }));
  });

  it('of a newer gEdit is never put aside', async () => {
    file = { $version: 2, materials: [] };
    await store.reload();
    expect(await startAgain(deps)).toBe(false);
    expect(asked).toEqual([]);
    expect(file.$version).toBe(2);
  });

  it('that cannot be opened is said', async () => {
    await openMaterialsFile(deps);
    expect(messages.at(-1)).toMatchObject({ text: t('materials.page.openFailed'), detail: 'no editor' });
  });
});

describe('problems of the file', () => {
  it('are told by the row of the file', () => {
    expect(problemLine({ id: 'x', path: 'materials[3].kc', message: 'bad' }, deps)).toBe(
      t('materials.problem.line', { row: 4, message: 'bad' }),
    );
    expect(problemLine({ id: null, path: '', message: 'bad' }, deps)).toBe('bad');
  });
});

describe('the markup', () => {
  // The page draws the application's own store; `onMount` does not run in a server render.
  it('has a row per material with its id, and marks the unchecked ones', async () => {
    await materials.load();
    const html = render(MaterialsPage, { props: {} }).body;
    expect(html).toContain('data-testid="materials-page"');
    expect(html.match(/data-testid="material-row"/g)).toHaveLength(10);
    expect(html).toContain('data-material="nickel-alloy"');
    expect(html.match(/data-verify="true"/g)).toHaveLength(10);
    expect(html).toContain('Typical values for a chip thickness of 0.2 mm');
    expect(html).toContain('data-action="confirm"');
    expect(html).toContain('data-action="add"');
  });
});
