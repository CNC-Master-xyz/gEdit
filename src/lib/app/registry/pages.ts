// The page registry: the pages contributions declare (`Contribution.pages`), in the order they
// were registered. Which of them are open as tabs is `stores/pages.ts`. A duplicate id throws, as
// for a panel: ids address pages in `pages.show()`.

import { derived, get, writable } from 'svelte/store';
import type { Disposable, PageDef, PageRegistry } from '$lib/app/types';

const defs = writable<PageDef[]>([]);

export const pageRegistry: PageRegistry = {
  add(p: PageDef): Disposable {
    if (!p.id) throw new Error('page registration: a page has no id');
    if (get(defs).some((d) => d.id === p.id)) throw new Error(`page "${p.id}" is already registered`);
    defs.update((list) => [...list, p]);
    return () => defs.update((list) => (list.includes(p) ? list.filter((d) => d !== p) : list));
  },
  get: (id) => get(defs).find((d) => d.id === id),
  pages: derived(defs, (list) => list),
};

/** Test seam: drops every registration. */
export function resetPagesForTest(): void {
  defs.set([]);
}
