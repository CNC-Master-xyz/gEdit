// The Insert panel's contribution: the panel in the left region, right after the Program Map,
// and `view.toggleInsertPanel` on the Insert tab (the way to where the templates are) and on the
// View tab (which lists every panel), with no key. The panel's markup is
// `components/panels/InsertPanel.test.ts`.

import { get } from 'svelte/store';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { panels, resetPanelsForTest } from '$lib/app/registry/panels';
import { hasKey } from '$lib/i18n';
import { defaultLayout, layout } from '$lib/stores/layout';
import type { Contribution } from '$lib/app/types';

vi.mock('$lib/components/panels/InsertPanel.svelte', () => ({ default: { fake: 'InsertPanel' } }));

const { default: contribution, toggleInsertPanel, INSERT_PANEL_ID } = await import('./insertPanel');
const declared: Contribution = contribution;

afterEach(() => {
  resetPanelsForTest();
  layout.restore(defaultLayout());
});

describe('the Insert panel contribution', () => {
  it('registers the panel in the left region, after the Program Map (10) and before Bookmarks (15)', () => {
    expect(declared.id).toBe('insertPanel');
    expect(declared.panels).toEqual([
      { id: 'insertPanel', region: 'left', title: 'insertPanel.title', component: { fake: 'InsertPanel' }, order: 12 },
    ]);
    expect(INSERT_PANEL_ID).toBe('insertPanel');
  });

  it('declares the toggle with no key, on the View tab (group Panels) and as the Insert tab’s first group', () => {
    expect(declared.commands?.map((c) => [c.id, c.title, c.category, c.keys ?? null, c.global])).toEqual([
      ['view.toggleInsertPanel', 'insertPanel.toggle', 'view.category', null, true],
    ]);
    expect(declared.ribbon).toEqual([
      { tab: 'view', group: 'view.groupPanels', command: 'view.toggleInsertPanel', order: 12 },
      { tab: 'insert', group: 'insertPanel.group', command: 'view.toggleInsertPanel', order: 10 },
    ]);
    expect(declared.ribbonGroups).toBeUndefined();
  });

  it('has a message for every title, category and group', () => {
    const keys = [
      ...(declared.commands ?? []).flatMap((c) => [c.title, c.category ?? '']),
      ...(declared.panels ?? []).map((p) => p.title),
      ...(declared.ribbon ?? []).map((r) => r.group),
    ];
    expect(keys.filter((key) => !hasKey(key))).toEqual([]);
  });
});

describe('view.toggleInsertPanel', () => {
  it('shows the panel, and on the second run the panel it replaced', async () => {
    const noop = {} as never;
    panels.add({ id: 'programMap', region: 'left', title: 'programMap.title', component: noop, order: 10 });
    for (const def of declared.panels ?? []) panels.add(def);

    await declared.commands?.[0].run({} as never);
    expect(get(layout.state).left).toMatchObject({ visible: true, active: 'insertPanel' });
    toggleInsertPanel();
    expect(get(layout.state).left).toMatchObject({ visible: true, active: 'programMap' });
    toggleInsertPanel();
    expect(get(layout.state).left.active).toBe('insertPanel');
  });

  it('shows the panel when the side panel is hidden', () => {
    for (const def of declared.panels ?? []) panels.add(def);
    layout.show(INSERT_PANEL_ID);
    layout.hide('left');
    toggleInsertPanel();
    expect(get(layout.state).left).toMatchObject({ visible: true, active: 'insertPanel' });
  });

  it('hides the side panel when there is no other panel to show', () => {
    for (const def of declared.panels ?? []) panels.add(def);
    toggleInsertPanel();
    expect(get(layout.state).left.visible).toBe(true);
    toggleInsertPanel();
    expect(get(layout.state).left.visible).toBe(false);
  });
});
