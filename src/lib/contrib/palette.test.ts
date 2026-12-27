// F1: Monaco's palette opens inside the editor, so a page on show is put away first.

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { commands, resetCommandsForTest } from '$lib/app/registry/commands';
import { pageRegistry, resetPagesForTest } from '$lib/app/registry/pages';
import { pages } from '$lib/stores/pages';
import type { Contribution } from '$lib/app/types';

const fake = vi.hoisted(() => ({ calls: [] as string[], onPage: (): boolean => false }));

vi.mock('$lib/monaco/editorService', () => ({
  editor: {
    focus: () => fake.calls.push(fake.onPage() ? 'focus under the page' : 'focus'),
    triggerAction: (id: string) => fake.calls.push(id),
    onDidChangeContent: () => () => {},
  },
}));

const { default: contribution } = await import('./palette');
const declared: Contribution = contribution;

beforeEach(() => {
  resetCommandsForTest();
  commands.register(declared.commands ?? []);
  pageRegistry.add({ id: 'calc', title: 'calculator.title', component: {} as never });
  fake.calls.length = 0;
  fake.onPage = () => pages.getActiveId() !== null;
});

afterEach(() => {
  pages.close('calc');
  resetPagesForTest();
  resetCommandsForTest();
});

describe('view.commandPalette', () => {
  it('focuses the editor and opens the palette', async () => {
    await commands.run('view.commandPalette');
    expect(fake.calls).toEqual(['focus', 'editor.action.quickCommand']);
  });

  it('puts the page away first, and keeps its tab', async () => {
    pages.show('calc');
    await commands.run('view.commandPalette');
    expect(fake.calls).toEqual(['focus', 'editor.action.quickCommand']);
    expect(pages.getActiveId()).toBeNull();
    let open = 0;
    pages.open.subscribe((list) => (open = list.length))();
    expect(open).toBe(1);
  });
});
