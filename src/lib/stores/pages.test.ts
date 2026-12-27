// The page tabs (docs/planning/calculator.md, "Build plan of step 1"): opening, showing, closing,
// when a page goes behind the documents, the one row of tabs, and what happens to the editor area
// under a page.

import { get, writable } from 'svelte/store';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createLayoutStore } from './layout';
import { coverDocuments, createPageStore, neighbourTab, shownTabs, tabKey, type CoverDeps } from './pages';
import type { DocId, LayoutStore, PageDef, PageStore } from '$lib/app/types';

const page = (id: string): PageDef => ({ id, title: `t.${id}`, component: {} as never });

const registered = writable<PageDef[]>([]);
const activations = writable(0);
let layout: LayoutStore;
let changed: (id: DocId) => void = () => {};
let pages: PageStore;

beforeEach(() => {
  registered.set([page('calc'), page('notes')]);
  activations.set(3);
  layout = createLayoutStore({ regionOf: () => 'overlay' });
  pages = createPageStore({
    registry: { pages: registered, get: (id) => get(registered).find((p) => p.id === id) },
    activations,
    activeDocId: () => 'd1',
    onDidChangeContent: (cb) => {
      changed = cb;
      return () => {};
    },
    overlayRequests: layout.overlayRequests,
  });
});

const openIds = (): string[] => get(pages.open).map((p) => p.id);

describe('page tabs', () => {
  it('open once each, in the order opened, and the last one shown is on show', () => {
    expect(openIds()).toEqual([]);
    expect(pages.getActiveId()).toBeNull();
    expect(pages.show('notes')).toBe(true);
    expect(pages.show('calc')).toBe(true);
    expect(pages.show('notes')).toBe(true);
    expect(openIds()).toEqual(['notes', 'calc']);
    expect(get(pages.activeId)).toBe('notes');
    expect(pages.show('unknown')).toBe(false);
    expect(openIds()).toEqual(['notes', 'calc']);
  });

  it('close: the page on show gives way to the document, another one stays', () => {
    pages.show('calc');
    pages.show('notes');
    pages.close('calc');
    expect(openIds()).toEqual(['notes']);
    expect(pages.getActiveId()).toBe('notes');
    pages.close('notes');
    pages.close('notes');
    expect(openIds()).toEqual([]);
    expect(pages.getActiveId()).toBeNull();
  });

  it('go behind when a document is asked for, and keep their tab', () => {
    pages.show('calc');
    activations.update((n) => n + 1);
    expect(pages.getActiveId()).toBeNull();
    expect(openIds()).toEqual(['calc']);
  });

  it('go behind when the active document changes under them, not when another one does', () => {
    pages.show('calc');
    changed('d2');
    expect(pages.getActiveId()).toBe('calc');
    changed('d1');
    expect(pages.getActiveId()).toBeNull();
  });

  it('go when their contribution does', () => {
    pages.show('calc');
    pages.show('notes');
    registered.set([page('calc')]);
    expect(openIds()).toEqual(['calc']);
    expect(pages.getActiveId()).toBeNull();
  });
});

describe('the compare overlay', () => {
  it('puts the page away when it is asked for, and not when it closes', () => {
    pages.show('calc');
    layout.openOverlay('compare');
    expect(pages.getActiveId()).toBeNull();
    expect(openIds()).toEqual(['calc']);
    // A page opened over an open comparison stays on top of it.
    pages.show('calc');
    expect(pages.getActiveId()).toBe('calc');
    layout.closeOverlay();
    expect(pages.getActiveId()).toBe('calc');
  });

  it('puts the page away again for a comparison asked for under it', () => {
    layout.openOverlay('compare');
    pages.show('calc');
    layout.openOverlay('compare');
    expect(pages.getActiveId()).toBeNull();
    pages.show('calc');
    layout.show('compare');
    expect(pages.getActiveId()).toBeNull();
  });
});

describe('one row of tabs', () => {
  const tabs = shownTabs(['d1', 'd2'], ['calc']);

  it('lists the documents and then the pages', () => {
    expect(tabs).toEqual([
      { kind: 'document', id: 'd1' },
      { kind: 'document', id: 'd2' },
      { kind: 'page', id: 'calc' },
    ]);
  });

  it('goes round for Ctrl+Tab and stops at the ends for the arrow keys', () => {
    expect(neighbourTab(tabs, tabs[1], 1, true)).toEqual(tabs[2]);
    expect(neighbourTab(tabs, tabs[2], 1, true)).toEqual(tabs[0]);
    expect(neighbourTab(tabs, tabs[0], -1, true)).toEqual(tabs[2]);
    expect(neighbourTab(tabs, tabs[1], 1, false)).toEqual(tabs[2]);
    expect(neighbourTab(tabs, tabs[2], 1, false)).toBeUndefined();
    expect(neighbourTab(tabs, tabs[0], -1, false)).toBeUndefined();
    expect(neighbourTab([], tabs[0], 1, true)).toBeUndefined();
  });

  it('leaves a key on a button inside a tab to the button', () => {
    const tab = {};
    const button = {};
    const on = (key: string, target: object) => tabKey({ key, target, currentTarget: tab });
    expect([on('Enter', tab), on(' ', tab), on('ArrowLeft', tab), on('ArrowRight', tab), on('Tab', tab)]).toEqual([
      'show',
      'show',
      'previous',
      'next',
      null,
    ]);
    expect(on('Enter', button)).toBeNull();
    expect(on(' ', button)).toBeNull();
  });
});

describe('the editor area under a page', () => {
  function cover(over: Partial<CoverDeps> = {}) {
    const inside = { blur: vi.fn() };
    const area = { inert: false, style: { visibility: '' }, contains: (node: unknown) => node === inside };
    const focusEditor = vi.fn();
    const state = { focused: inside as { blur(): void } | null, lost: true };
    const stop = coverDocuments(pages.activeId, {
      area,
      focused: () => state.focused,
      focusLost: () => state.lost,
      focusEditor,
      afterUpdate: () => Promise.resolve(),
      ...over,
    });
    return { area, inside, focusEditor, state, stop };
  }

  it('is hidden with visibility and made inert while a page is on show, and loses the keyboard', () => {
    const { area, inside } = cover();
    expect(area).toMatchObject({ inert: false, style: { visibility: '' } });
    pages.show('calc');
    expect(area).toMatchObject({ inert: true, style: { visibility: 'hidden' } });
    expect(inside.blur).toHaveBeenCalledTimes(1);
  });

  it('leaves the keyboard where it is when it is not in the area', () => {
    const elsewhere = { blur: vi.fn() };
    cover({ focused: () => elsewhere });
    pages.show('calc');
    expect(elsewhere.blur).not.toHaveBeenCalled();
  });

  // `editor.reveal` asks for the document and focuses the editor in the same call.
  it('is uncovered inside the call that asks for a document, before any DOM update', () => {
    const { area } = cover();
    pages.show('calc');
    activations.update((n) => n + 1);
    expect(area).toMatchObject({ inert: false, style: { visibility: '' } });
  });

  it('gives the editor the keyboard afterwards when what had it went away with the page', async () => {
    const { focusEditor, state } = cover();
    pages.show('calc');
    pages.close('calc');
    expect(focusEditor).not.toHaveBeenCalled();
    await Promise.resolve();
    expect(focusEditor).toHaveBeenCalledTimes(1);

    state.lost = false; // a document tab or a panel row has it
    pages.show('calc');
    pages.hide();
    await Promise.resolve();
    expect(focusEditor).toHaveBeenCalledTimes(1);
  });

  it('does not take the keyboard for a page that is back before the update', async () => {
    const { focusEditor } = cover();
    pages.show('calc');
    pages.hide();
    pages.show('calc');
    await Promise.resolve();
    expect(focusEditor).not.toHaveBeenCalled();
  });
});
