// The Backplot's contribution: the panel in the right region, `view.toggleBackplot` on the View
// tab with no key, and the service told when the panel is on show. The panel's markup is
// `components/panels/BackplotPanel.test.ts`, the service `app/backplot.test.ts`.

import { get } from 'svelte/store';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { panels, resetPanelsForTest } from '$lib/app/registry/panels';
import { hasKey } from '$lib/i18n';
import { defaultLayout, layout } from '$lib/stores/layout';
import type { Contribution } from '$lib/app/types';

const visible = vi.hoisted(() => [] as boolean[]);

vi.mock('$lib/components/panels/BackplotPanel.svelte', () => ({ default: { fake: 'BackplotPanel' } }));
vi.mock('$lib/app/backplot', () => ({ backplot: { setVisible: (on: boolean) => visible.push(on) } }));

const { default: contribution, toggleBackplot, BACKPLOT_PANEL_ID } = await import('./backplot');
const declared: Contribution = contribution;

afterEach(() => {
  resetPanelsForTest();
  layout.restore(defaultLayout());
  visible.length = 0;
});

describe('the Backplot contribution', () => {
  it('registers the panel in the right region', () => {
    expect(declared.id).toBe('backplot');
    expect(declared.panels).toEqual([
      { id: 'backplot', region: 'right', title: 'backplot.title', component: { fake: 'BackplotPanel' }, order: 10 },
    ]);
    expect(BACKPLOT_PANEL_ID).toBe('backplot');
  });

  it('declares the toggle on the View tab, group Panels, after the other toggles, with no key', () => {
    expect(declared.commands?.map((c) => [c.id, c.title, c.category, c.keys ?? null, c.global])).toEqual([
      ['view.toggleBackplot', 'backplot.toggle', 'view.category', null, true],
    ]);
    expect(declared.commands?.[0].icon).toBeDefined();
    expect(declared.ribbon).toEqual([{ tab: 'view', group: 'view.groupPanels', command: 'view.toggleBackplot', order: 35 }]);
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

describe('view.toggleBackplot', () => {
  it('shows the right panel, and hides it on the second run', async () => {
    for (const def of declared.panels ?? []) panels.add(def);
    await declared.commands?.[0].run({} as never);
    expect(get(layout.state).right).toMatchObject({ visible: true, active: 'backplot' });
    toggleBackplot();
    expect(get(layout.state).right.visible).toBe(false);
    toggleBackplot();
    expect(get(layout.state).right).toMatchObject({ visible: true, active: 'backplot' });
  });

  it('shows another panel of the right region when there is one', () => {
    for (const def of declared.panels ?? []) panels.add(def);
    panels.add({ id: 'other', region: 'right', title: 'backplot.title', component: {} as never, order: 20 });
    toggleBackplot();
    toggleBackplot();
    expect(get(layout.state).right).toMatchObject({ visible: true, active: 'other' });
  });
});

describe('activate', () => {
  it('tells the service while the panel is on show, and stops on dispose', () => {
    for (const def of declared.panels ?? []) panels.add(def);
    const dispose = declared.activate?.() as () => void;
    expect(visible).toEqual([false]);
    toggleBackplot();
    expect(visible.at(-1)).toBe(true);
    layout.hide('right');
    expect(visible.at(-1)).toBe(false);
    toggleBackplot();
    expect(visible.at(-1)).toBe(true);
    dispose();
    expect(visible.at(-1)).toBe(false);
    const count = visible.length;
    toggleBackplot();
    expect(visible).toHaveLength(count);
  });
});
