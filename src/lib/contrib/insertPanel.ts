// The Insert panel: what the Insert tab offers to insert, as a list in the left region, beside
// the Program Map. One feature per file (plan AD-3); see ./README.md.
//
// The panel (`components/panels/InsertPanel.svelte`, order 12: the tab after the Program Map)
// lists the active program's templates in the groups their database gives them, and Edit Cycle;
// a row runs the command the Insert tab's button runs (`insert.template:<id>` of
// `contrib/templates.ts`, `nc.editCycle` of `contrib/cycleForms.ts`), so this file adds no
// second way to insert. The Insert tab keeps everything it has, the template manager included.
//
// `view.toggleInsertPanel` shows the panel, or, when it is the one on show, the panel it
// replaced (the Bookmarks panel's toggle). View tab, group Panels; no key (§7.11 lists every
// default binding).

import ListPlus from 'lucide-svelte/icons/list-plus';
import { get } from 'svelte/store';
import { asIcon } from '$lib/app/icons';
import { panels } from '$lib/app/registry/panels';
import InsertPanel from '$lib/components/panels/InsertPanel.svelte';
import { layout } from '$lib/stores/layout';
import type { Contribution } from '$lib/app/types';

/** The id the panel registers under; `layout.show` takes it. */
export const INSERT_PANEL_ID = 'insertPanel';

/** Shows the Insert panel, or, when it is the panel on show, another panel of the left region. */
export function toggleInsertPanel(): void {
  const left = get(layout.state).left;
  if (left.visible && left.active === INSERT_PANEL_ID) {
    const other = get(panels.panels).find((panel) => panel.region === 'left' && panel.id !== INSERT_PANEL_ID);
    if (other) layout.show(other.id);
    else layout.hide('left');
    return;
  }
  layout.show(INSERT_PANEL_ID);
}

export default {
  id: 'insertPanel',
  commands: [
    {
      id: 'view.toggleInsertPanel',
      title: 'insertPanel.toggle',
      category: 'view.category',
      icon: asIcon(ListPlus),
      global: true,
      run: () => toggleInsertPanel(),
    },
  ],
  panels: [
    {
      id: INSERT_PANEL_ID,
      region: 'left',
      title: 'insertPanel.title',
      component: InsertPanel,
      order: 12,
    },
  ],
  // Between the side panel (10) and the Inspector (15).
  ribbon: [{ tab: 'view', group: 'view.groupPanels', command: 'view.toggleInsertPanel', order: 12 }],
} satisfies Contribution;
