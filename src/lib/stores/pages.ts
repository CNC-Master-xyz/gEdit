// The page tabs: which pages are open, and which one is on show (docs/planning/calculator.md,
// "Build plan of step 1"). Owner: Shell (written by the prelude).
//
// A page is a tab beside the document tabs. While it is on show its component covers the editor
// area; the editors stay mounted under it and the active document stays what it was. Three rules:
//
//   1. **Whoever asks for a document sees it.** The page goes behind when a document is activated
//      (`docs.activations`: a tab, a new file, `editor.reveal` of a program map row or a search hit),
//      also when that document is the active one already. Closing a document activates its
//      neighbour without anyone asking for it, and leaves the page where it is.
//   2. **Nothing happens to the program unseen.** The page goes behind when the text of the active
//      document changes under it, whatever changed it (Insert, a ribbon button, a script, a
//      reload), and when the editor itself is asked for (`editor.onDidRequestEditor`: Find, Select
//      All, folding, split view). A command that changes something else the user has to see,
//      without either, calls `pages.hide()` (bookmarks, Edit Cycle).
//   3. **The compare overlay takes the editor's place,** so a page over it would hide what was just
//      asked for: asking for the overlay puts the page away, also when it is open already under the
//      page. The commands that work inside it (next difference, copy) put the page away themselves.
//
// An open page is not remembered: the next start shows the documents.
//
// The tab bar and the tab commands see documents and pages as one row of tabs (`shownTabs`), and
// `coverDocuments` is what the shell does to the editor area under a page.

import { derived, get, writable, type Readable } from 'svelte/store';
import { pageRegistry } from '$lib/app/registry/pages';
import { editor } from '$lib/monaco/editorService';
import { docs } from '$lib/stores/documents';
import { layout } from '$lib/stores/layout';
import type { Disposable, DocId, PageRegistry, PageStore } from '$lib/app/types';

export interface PageStoreDeps {
  registry: Pick<PageRegistry, 'get' | 'pages'>;
  /** `docs.activations`. */
  activations: Readable<number>;
  activeDocId(): DocId | null;
  /** `editor.onDidChangeContent`. */
  onDidChangeContent(cb: (id: DocId) => void): Disposable;
  /** `editor.onDidRequestEditor`. */
  onDidRequestEditor?(cb: () => void): Disposable;
  /** `layout.overlayRequests`. */
  overlayRequests?: Readable<number>;
}

export function createPageStore(deps: PageStoreDeps): PageStore {
  const state = writable<{ open: readonly string[]; active: string | null }>({ open: [], active: null });

  const hide = (): void => state.update((s) => (s.active === null ? s : { ...s, active: null }));

  // The store lives as long as the app, and so do these subscriptions.
  /** Puts the page away each time the counter goes up; its value at the start asks for nothing. */
  const hideOnRequest = (requests: Readable<number> | undefined): void => {
    let started = false;
    requests?.subscribe(() => {
      if (started) hide();
    });
    started = true;
  };
  hideOnRequest(deps.activations);
  hideOnRequest(deps.overlayRequests);
  deps.onDidChangeContent((id) => {
    if (id === deps.activeDocId()) hide();
  });
  deps.onDidRequestEditor?.(hide);
  // A page whose contribution went away has no component to show.
  deps.registry.pages.subscribe((list) => {
    const known = (id: string): boolean => list.some((page) => page.id === id);
    state.update((s) =>
      s.open.every(known) ? s : { open: s.open.filter(known), active: s.active !== null && known(s.active) ? s.active : null },
    );
  });

  return {
    open: derived([state, deps.registry.pages], ([s, list]) => s.open.flatMap((id) => list.find((page) => page.id === id) ?? [])),
    activeId: derived(state, (s) => s.active),
    getActiveId: () => get(state).active,
    show(id) {
      if (deps.registry.get(id) === undefined) return false;
      state.update((s) => ({ open: s.open.includes(id) ? s.open : [...s.open, id], active: id }));
      return true;
    },
    hide,
    close(id) {
      state.update((s) =>
        s.open.includes(id) ? { open: s.open.filter((other) => other !== id), active: s.active === id ? null : s.active } : s,
      );
    },
  };
}

/** One tab of the tab bar: a document, or an open page. */
export interface ShownTab {
  kind: 'document' | 'page';
  id: string;
}

/** The tabs in the order the tab bar draws them: the documents, then the open pages. */
export function shownTabs(docIds: readonly DocId[], pageIds: readonly string[]): ShownTab[] {
  return [
    ...docIds.map((id): ShownTab => ({ kind: 'document', id })),
    ...pageIds.map((id): ShownTab => ({ kind: 'page', id })),
  ];
}

/**
 * The tab `delta` places along from `from`. With `wrap` it goes round at both ends (Ctrl+Tab);
 * without, there is nothing beyond an end (the arrow keys in the tab bar).
 */
export function neighbourTab(tabs: readonly ShownTab[], from: ShownTab, delta: number, wrap: boolean): ShownTab | undefined {
  if (tabs.length === 0) return undefined;
  const found = tabs.findIndex((tab) => tab.kind === from.kind && tab.id === from.id);
  const at = Math.max(found, 0) + delta;
  if (wrap) return tabs[((at % tabs.length) + tabs.length) % tabs.length];
  return tabs[at];
}

/**
 * What a key on a focused tab asks for. Null for anything else, and for a key that was pressed on
 * something inside the tab: Enter on the close button has to close, not show the tab.
 */
export function tabKey(event: { key: string; target: unknown; currentTarget: unknown }): 'show' | 'previous' | 'next' | null {
  if (event.target !== event.currentTarget) return null;
  if (event.key === 'Enter' || event.key === ' ') return 'show';
  if (event.key === 'ArrowLeft') return 'previous';
  if (event.key === 'ArrowRight') return 'next';
  return null;
}

export interface CoverDeps {
  /** The element that holds the editors and everything else a page covers. */
  area: { inert: boolean; style: { visibility: string }; contains(node: never): boolean };
  /** `document.activeElement`. */
  focused(): { blur?(): void } | null;
  /** True when no element has the keyboard: what had it went away with the page. */
  focusLost(): boolean;
  focusEditor(): void;
  /** Resolves after the next DOM update (`tick`). */
  afterUpdate(): Promise<unknown>;
}

/**
 * Keeps the area under a page hidden, inert and without the keyboard, for as long as a page is on
 * show. Hidden with `visibility`, never `display: none` or unmounted: an editor without a size
 * lays itself out to nothing. It acts inside the store update and not after the next render, so
 * that `editor.reveal` from under a page can give the editor the focus in the same call.
 */
export function coverDocuments(activeId: Readable<string | null>, deps: CoverDeps): () => void {
  let covered = false;
  return activeId.subscribe((id) => {
    const on = id !== null;
    if (on === covered) return;
    covered = on;
    deps.area.inert = on;
    deps.area.style.visibility = on ? 'hidden' : '';
    if (on) {
      const focused = deps.focused();
      if (focused !== null && deps.area.contains(focused as never)) focused.blur?.();
      return;
    }
    void deps.afterUpdate().then(() => {
      if (!covered && deps.focusLost()) deps.focusEditor();
    });
  });
}

export const pages: PageStore = createPageStore({
  registry: pageRegistry,
  activations: docs.activations,
  activeDocId: () => docs.getActiveId(),
  onDidChangeContent: (cb) => editor.onDidChangeContent((id) => cb(id)),
  // Optional call: tests of other features stand in for the editor with a few of its methods.
  onDidRequestEditor: (cb) => editor.onDidRequestEditor?.(cb) ?? (() => {}),
  overlayRequests: layout.overlayRequests,
});
