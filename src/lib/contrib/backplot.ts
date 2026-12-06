// The Backplot: the toolpath of the active program as lines, in a panel of the right region.
// One feature per file (plan AD-3); see ./README.md.
//
// The panel (`components/panels/BackplotPanel.svelte`) draws what `app/backplot.ts` computes
// (Rust, `backplot_compute`). This file declares the panel and its toggle, and tells the
// service when the panel is on show: it computes only then.
//
// `view.toggleBackplot` shows the panel, or, when it is the one on show, another panel of the
// right region (or hides the region). View tab, group Panels, after the existing toggles; no
// key (§7.11 lists every default binding).

import Spline from 'lucide-svelte/icons/spline';
import { derived, get } from 'svelte/store';
import { backplot } from '$lib/app/backplot';
import { asIcon } from '$lib/app/icons';
import { panels } from '$lib/app/registry/panels';
import BackplotPanel from '$lib/components/panels/BackplotPanel.svelte';
import { layout } from '$lib/stores/layout';
import type { Contribution, Disposable, LayoutState, PanelDef } from '$lib/app/types';

/** The id the panel registers under; `layout.show` takes it. */
export const BACKPLOT_PANEL_ID = 'backplot';

/** The panel the right region shows (as `PanelHost` picks it), or null when the region is hidden. */
export function shownRightPanel(state: LayoutState, list: readonly PanelDef[]): string | null {
  if (!state.right.visible) return null;
  const right = list.filter((panel) => panel.region === 'right');
  return (right.find((panel) => panel.id === state.right.active) ?? right[0])?.id ?? null;
}

/** Shows the Backplot, or, when it is the panel on show, another panel of the right region (else hides it). */
export function toggleBackplot(): void {
  if (shownRightPanel(get(layout.state), get(panels.panels)) === BACKPLOT_PANEL_ID) {
    const other = get(panels.panels).find((panel) => panel.region === 'right' && panel.id !== BACKPLOT_PANEL_ID);
    if (other) layout.show(other.id);
    else layout.hide('right');
    return;
  }
  layout.show(BACKPLOT_PANEL_ID);
}

export default {
  id: 'backplot',
  commands: [
    {
      id: 'view.toggleBackplot',
      title: 'backplot.toggle',
      category: 'view.category',
      icon: asIcon(Spline),
      global: true,
      run: () => toggleBackplot(),
    },
  ],
  panels: [
    {
      id: BACKPLOT_PANEL_ID,
      region: 'right',
      title: 'backplot.title',
      component: BackplotPanel,
      order: 10,
    },
  ],
  // After the other panel toggles (10-30) and before the Code group (40).
  ribbon: [{ tab: 'view', group: 'view.groupPanels', command: 'view.toggleBackplot', order: 35 }],
  activate(): Disposable {
    const shown = derived([layout.state, panels.panels], ([state, list]) => shownRightPanel(state, list) === BACKPLOT_PANEL_ID);
    const stop = shown.subscribe((visible) => backplot.setVisible(visible));
    return () => {
      stop();
      backplot.setVisible(false);
    };
  },
} satisfies Contribution;
