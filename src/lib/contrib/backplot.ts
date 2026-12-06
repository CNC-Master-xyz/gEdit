// The Backplot: the toolpath of the active program as lines, in a panel of the right region, and
// the Backplot ribbon tab that is its named home. One feature per file (plan AD-3); see ./README.md.
//
// The panel (`components/panels/BackplotPanel.svelte`) draws what `app/backplot.ts` computes
// (Rust, `backplot_compute`). This file declares the panel, its toggle and the tab's commands, and
// tells the service when the panel is on show: it computes only then.
//
// The Backplot tab (between NC and Tools; groups Panel, Show, Measure, View):
//   - Panel: `view.toggleBackplot` shows the panel, or, when it is the one on show, another panel
//     of the right region (or hides the region); `backplot.refresh` (Update) computes the plot again
//     and opens the panel first when it is not on show.
//   - Show, Measure, View: the panel's own buttons as commands (`backplot.rapids`, `.points`,
//     `.vectors`, `.caliper`, `.toggleMode`, `.fit`, `.viewTop|Front|Side|Iso`), category Backplot,
//     no keys (§7.11 lists every default binding). They drive the service's state, which the panel
//     follows, so the ribbon and the panel's buttons are one control each. They act on a plot that is
//     on show, so they are disabled while the panel is hidden or has no plot (the toggle and Update
//     are the way in); the vectors need a program that has tool vectors, the standard views need 3D.
//     The ribbon shows no pressed state for a toggle (none of its buttons does); the panel's buttons do.
//
// Future additions to the Backplot go to this tab: add a command here and a ribbon entry.

import ArrowUpRight from 'lucide-svelte/icons/arrow-up-right';
import Box from 'lucide-svelte/icons/box';
import CircleDot from 'lucide-svelte/icons/circle-dot';
import Cuboid from 'lucide-svelte/icons/cuboid';
import Maximize from 'lucide-svelte/icons/maximize';
import MoveUpRight from 'lucide-svelte/icons/move-up-right';
import PanelRight from 'lucide-svelte/icons/panel-right';
import PanelTop from 'lucide-svelte/icons/panel-top';
import RectangleHorizontal from 'lucide-svelte/icons/rectangle-horizontal';
import RefreshCw from 'lucide-svelte/icons/refresh-cw';
import Ruler from 'lucide-svelte/icons/ruler';
import Spline from 'lucide-svelte/icons/spline';
import { derived, get } from 'svelte/store';
import { backplot } from '$lib/app/backplot';
import { asIcon } from '$lib/app/icons';
import { notifyContextChanged } from '$lib/app/registry/commands';
import { panels } from '$lib/app/registry/panels';
import BackplotPanel from '$lib/components/panels/BackplotPanel.svelte';
import { defaultViewMode, hasToolVectors, type BackplotData, type StandardView } from '$lib/core/backplot';
import { isNcDocumentPath } from '$lib/core/profiles/ncDocument';
import { docs } from '$lib/stores/documents';
import { layout } from '$lib/stores/layout';
import type { CommandDef, Contribution, Disposable, LayoutState, PanelDef } from '$lib/app/types';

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

/** The plot on show: its data while the panel is the one on show and has a plot, else null. */
function plotOnShow(): BackplotData | null {
  if (shownRightPanel(get(layout.state), get(panels.panels)) !== BACKPLOT_PANEL_ID) return null;
  return get(backplot.state).data;
}

/** The view mode of the plot on show. */
function modeOnShow(data: BackplotData): '2d' | '3d' {
  const docId = get(backplot.state).docId;
  return (docId === null ? null : backplot.modeOf(docId)) ?? defaultViewMode(data);
}

const onPlot = (): boolean => plotOnShow() !== null;
const onVectors = (): boolean => {
  const data = plotOnShow();
  return data !== null && hasToolVectors(data);
};
const on3d = (): boolean => {
  const data = plotOnShow();
  return data !== null && modeOnShow(data) === '3d';
};

/** Update: opens the panel when it is not on show (it then computes), and computes the plot again. */
export function updatePlot(): void {
  if (shownRightPanel(get(layout.state), get(panels.panels)) !== BACKPLOT_PANEL_ID) layout.show(BACKPLOT_PANEL_ID);
  backplot.refresh();
}

/** Flips one of the toggles the panel's buttons flip. */
function flip(key: 'rapids' | 'points' | 'vectors' | 'caliper'): void {
  backplot.setControls({ [key]: !get(backplot.controls)[key] });
}

/** A command of the Backplot tab: category Backplot, no key, enabled by `enabled`. */
function command(id: string, title: string, icon: Parameters<typeof asIcon>[0], enabled: () => boolean, run: () => void): CommandDef {
  return { id, title, category: 'backplot.category', icon: asIcon(icon), enabled, run };
}

const view = (id: string, title: string, icon: Parameters<typeof asIcon>[0], which: StandardView): CommandDef =>
  command(id, title, icon, on3d, () => backplot.requestView(which));

/** What decides which of the tab's buttons are enabled, so a change of it re-reads them. */
function enablementKey(): string {
  const data = plotOnShow();
  const state = get(backplot.state);
  return [
    data !== null,
    data !== null && hasToolVectors(data),
    data !== null ? modeOnShow(data) : '',
    state.status === 'computing',
    state.docId ?? '',
  ].join('|');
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
    {
      id: 'backplot.refresh',
      title: 'backplot.command.refresh',
      category: 'backplot.category',
      icon: asIcon(RefreshCw),
      enabled: (c) =>
        c.activeDocId !== null && isNcDocumentPath(docs.get(c.activeDocId)?.path) && get(backplot.state).status !== 'computing',
      run: () => updatePlot(),
    },
    command('backplot.rapids', 'backplot.command.rapids', MoveUpRight, onPlot, () => flip('rapids')),
    command('backplot.points', 'backplot.command.points', CircleDot, onPlot, () => flip('points')),
    command('backplot.vectors', 'backplot.command.vectors', ArrowUpRight, onVectors, () => flip('vectors')),
    command('backplot.caliper', 'backplot.command.caliper', Ruler, onPlot, () => flip('caliper')),
    command('backplot.toggleMode', 'backplot.command.mode', Cuboid, onPlot, () => backplot.toggleMode()),
    command('backplot.fit', 'backplot.command.fit', Maximize, onPlot, () => backplot.requestView('fit')),
    view('backplot.viewTop', 'backplot.command.top', PanelTop, 'top'),
    view('backplot.viewFront', 'backplot.command.front', RectangleHorizontal, 'front'),
    view('backplot.viewSide', 'backplot.command.side', PanelRight, 'side'),
    view('backplot.viewIso', 'backplot.command.iso', Box, 'iso'),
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
  // The Backplot tab. A group's place in the tab is the smallest `order` its items carry.
  ribbon: [
    { tab: 'backplot', group: 'backplot.group.panel', command: 'view.toggleBackplot', order: 10 },
    { tab: 'backplot', group: 'backplot.group.panel', command: 'backplot.refresh', order: 11 },
    { tab: 'backplot', group: 'backplot.group.show', command: 'backplot.rapids', order: 20 },
    { tab: 'backplot', group: 'backplot.group.show', command: 'backplot.points', order: 21 },
    { tab: 'backplot', group: 'backplot.group.show', command: 'backplot.vectors', order: 22 },
    { tab: 'backplot', group: 'backplot.group.measure', command: 'backplot.caliper', order: 30 },
    { tab: 'backplot', group: 'backplot.group.view', command: 'backplot.toggleMode', order: 40 },
    { tab: 'backplot', group: 'backplot.group.view', command: 'backplot.fit', order: 41 },
    { tab: 'backplot', group: 'backplot.group.view', command: 'backplot.viewTop', order: 42 },
    { tab: 'backplot', group: 'backplot.group.view', command: 'backplot.viewFront', order: 43 },
    { tab: 'backplot', group: 'backplot.group.view', command: 'backplot.viewSide', order: 44 },
    { tab: 'backplot', group: 'backplot.group.view', command: 'backplot.viewIso', order: 45 },
  ],
  activate(): Disposable {
    const shown = derived([layout.state, panels.panels], ([state, list]) => shownRightPanel(state, list) === BACKPLOT_PANEL_ID);
    const stop = shown.subscribe((visible) => backplot.setVisible(visible));
    // The buttons' enablement reads the plot and the layout, which the command context does not
    // carry: tell the ribbon when what it depends on changed.
    let key = enablementKey();
    const watched = derived([layout.state, panels.panels, backplot.state, backplot.prefs], () => enablementKey());
    const stopKey = watched.subscribe((next) => {
      if (next === key) return;
      key = next;
      notifyContextChanged();
    });
    return () => {
      stop();
      stopKey();
      backplot.setVisible(false);
    };
  },
} satisfies Contribution;
