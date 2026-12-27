// Next Tab, Previous Tab and Switch Tab over the one row of tabs: the documents, then the open pages.

import { get } from 'svelte/store';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { commands, resetCommandsForTest } from '$lib/app/registry/commands';
import { pageRegistry, resetPagesForTest } from '$lib/app/registry/pages';
import { docs } from '$lib/stores/documents';
import { pages } from '$lib/stores/pages';
import type { Contribution, DocId, NewDocMeta, QuickPickItem } from '$lib/app/types';

const fake = vi.hoisted(() => ({
  focused: 0,
  items: [] as { label: string; value: unknown }[],
  initial: -1,
  pick: -1,
}));

vi.mock('$lib/monaco/editorService', () => ({
  editor: { focus: () => (fake.focused += 1), onDidChangeContent: () => () => {} },
}));
vi.mock('$lib/app/modals', () => ({
  modals: {
    quickPick: async (items: QuickPickItem<unknown>[], o: { initialIndex: number }) => {
      fake.items = items;
      fake.initial = o.initialIndex;
      return items[fake.pick]?.value;
    },
  },
}));

const { default: contribution } = await import('./tabs');
const declared: Contribution = contribution;

const meta = (path: string): NewDocMeta => ({
  path,
  untitledIndex: 0,
  profileId: 'fanuc-gcode',
  encoding: { encoding: 'utf-8', hasBom: false },
  eol: 'lf',
  eolMixedOnLoad: false,
  nul: { leader: 0, trailer: 0, stripped: 0 },
  textDirty: false,
  metaDirty: false,
  disk: null,
  external: 'none',
  readOnly: false,
  readOnlyReason: null,
});

let ids: DocId[] = [];

beforeEach(() => {
  resetCommandsForTest();
  commands.register(declared.commands ?? []);
  pageRegistry.add({ id: 'calc', title: 'calculator.title', component: {} as never });
  ids = [docs.add(meta('/jobs/a.nc'))];
  fake.focused = 0;
  fake.pick = -1;
});

afterEach(() => {
  pages.close('calc');
  resetPagesForTest();
  resetCommandsForTest();
  for (const id of ids) docs.remove(id);
});

const shown = (): string => pages.getActiveId() ?? docs.getActiveId() ?? '';

describe('the tab commands with a page open', () => {
  it('are enabled with one document and one page, and not with one document alone', () => {
    for (const id of ['view.nextTab', 'view.prevTab', 'view.switchTab']) expect(commands.isEnabled(id), id).toBe(false);
    pages.show('calc');
    for (const id of ['view.nextTab', 'view.prevTab', 'view.switchTab']) expect(commands.isEnabled(id), id).toBe(true);
    pages.close('calc');
    expect(commands.isEnabled('view.nextTab')).toBe(false);
  });

  it('Next and Previous go through the documents and the page and wrap', async () => {
    ids.push(docs.add(meta('/jobs/b.nc')));
    pages.show('calc');
    docs.activate(ids[1]);
    const walked: string[] = [];
    for (let i = 0; i < 3; i++) {
      await commands.run('view.nextTab');
      walked.push(shown());
    }
    expect(walked).toEqual(['calc', ids[0], ids[1]]);
    await commands.run('view.prevTab');
    await commands.run('view.prevTab');
    expect(shown()).toBe('calc');
    // Under the page the active document is the one it was on the way in.
    expect(docs.getActiveId()).toBe(ids[0]);
  });

  it('give the editor the keyboard for a document only', async () => {
    pages.show('calc');
    await commands.run('view.nextTab');
    expect(shown()).toBe(ids[0]);
    expect(fake.focused).toBe(1);
    await commands.run('view.nextTab');
    expect(shown()).toBe('calc');
    expect(fake.focused).toBe(1);
  });

  it('Switch Tab lists the page by its title, starting on it while it is on show', async () => {
    pages.show('calc');
    fake.pick = 0;
    await commands.run('view.switchTab');
    expect(fake.items.map((item) => item.label)).toEqual(['a.nc', 'Calculator']);
    expect(fake.initial).toBe(1);
    expect(shown()).toBe(ids[0]);
    expect(get(pages.open).map((p) => p.id)).toEqual(['calc']);
    fake.pick = 1;
    await commands.run('view.switchTab');
    expect(fake.initial).toBe(0);
    expect(shown()).toBe('calc');
  });

  it('tell the ribbon when a page opens or closes, until disposed', () => {
    let count = 0;
    const stop = commands.changed.subscribe(() => count++);
    const dispose = declared.activate?.() as () => void;
    const base = count;
    pages.show('calc');
    pages.close('calc');
    expect(count - base).toBe(2);
    dispose();
    pages.show('calc');
    expect(count - base).toBe(2);
    stop();
  });
});
