// The pressed state of the ribbon's toggle buttons (5f-02): which commands have one, that it reads
// the thing itself (so a change from a panel, a key or the settings shows too), that the ribbon is
// told to read again, and what the button says to assistive technology. The Backplot's switches are
// in `backplot.test.ts`, the typing switches in `typing.test.ts`.

import { get } from 'svelte/store';
import { render } from 'svelte/server';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { commands, resetCommandsForTest } from '$lib/app/registry/commands';
import { panels, resetPanelsForTest } from '$lib/app/registry/panels';
import { resetRibbonForTest, ribbon } from '$lib/app/registry/ribbon';
import { applyTheme } from '$lib/app/theme';
import { DEFAULTS } from '$lib/core/settings/schema';
import Ribbon from '$lib/components/shell/Ribbon.svelte';
import { defaultLayout, layout } from '$lib/stores/layout';
import { settings } from '$lib/stores/settings';
import type { Contribution } from '$lib/app/types';

vi.mock('$lib/monaco/editorOptions', () => ({ installEditorSettings: () => () => {} }));

const load = async (name: string): Promise<Contribution> => (await import(`./${name}.ts`)).default as Contribution;
const view = await load('view');
const insertPanel = await load('insertPanel');
const inspector = await load('inspector');
const bookmarks = await load('bookmarks');
const calculator = await load('calculator');
const theme = await load('theme');
const motionColors = await load('motionColors');
const editing = await load('editing');

const all = [view, insertPanel, inspector, bookmarks, calculator, theme, motionColors, editing];
const pressed = (id: string): boolean | undefined => commands.isPressed(id);

/** A panel the other toggles can fall back to, as the Program Map is in the app. */
const stub = (id: string, region: 'left' | 'bottom') => ({ id, region, title: id, component: (() => {}) as never, order: 1 });

let stop: (() => void)[] = [];

beforeEach(async () => {
  resetCommandsForTest();
  resetPanelsForTest();
  resetRibbonForTest();
  for (const c of all) commands.register(c.commands ?? []);
  panels.add(stub('programMap', 'left'));
  panels.add(stub('output', 'bottom'));
  for (const c of [insertPanel, inspector, bookmarks, calculator]) for (const p of c.panels ?? []) panels.add(p);
  layout.restore(defaultLayout());
  await settings.save({ ...DEFAULTS });
  applyTheme('dark');
});

afterEach(() => {
  for (const d of stop.splice(0)) d();
  layout.restore(defaultLayout());
});

describe('the panel toggles', () => {
  it('follow the region: the ribbon, the ✕ of the panel and another panel over it', () => {
    expect(pressed('view.toggleSidePanel')).toBe(true);
    layout.hide('left');
    expect(pressed('view.toggleSidePanel')).toBe(false);

    expect(pressed('view.toggleBottomPanel')).toBe(false);
    layout.show('output');
    expect(pressed('view.toggleBottomPanel')).toBe(true);
  });

  it.each([
    ['view.toggleInsertPanel', 'insertPanel', 'left'],
    ['view.toggleInspector', 'inspector', 'left'],
    ['view.toggleBookmarks', 'bookmarks', 'left'],
    ['view.toggleCalculator', 'calculator', 'right'],
  ] as const)('%s is pressed only while its panel is the one on show', (id, panel, region) => {
    expect(pressed(id)).toBe(false);
    layout.show(panel); // as a panel tab does
    expect(pressed(id)).toBe(true);
    layout.hide(region);
    expect(pressed(id)).toBe(false);
  });

  it('shows the other panel of the region as not pressed', () => {
    layout.show('inspector');
    expect([pressed('view.toggleInspector'), pressed('view.toggleBookmarks'), pressed('view.toggleInsertPanel')]).toEqual([true, false, false]);
  });
});

describe('the switches that are settings', () => {
  it.each([
    ['view.toggleWhitespace', { 'editor.renderWhitespace': 'none' }, { 'editor.renderWhitespace': 'boundary' }],
    ['view.toggleWordWrap', { 'editor.wordWrap': false }, { 'editor.wordWrap': true }],
    ['view.toggleMinimap', { 'editor.minimap': false }, { 'editor.minimap': true }],
    ['view.toggleStickyScroll', { 'editor.stickyScroll': false }, { 'editor.stickyScroll': true }],
    ['view.toggleMotionColors', { 'assist.motionColors': false }, { 'assist.motionColors': true }],
  ] as const)('%s follows a change from the settings dialog', async (id, off, on) => {
    await settings.save(off);
    expect(pressed(id)).toBe(false);
    await settings.save(on);
    expect(pressed(id)).toBe(true);
  });

  it('Dark Mode is pressed while the dark theme is in force', () => {
    expect(pressed('view.toggleDarkMode')).toBe(true);
    applyTheme('light');
    expect(pressed('view.toggleDarkMode')).toBe(false);
  });

  it('tell the ribbon to read again', async () => {
    let bumps = 0;
    stop.push(commands.changed.subscribe(() => bumps++));
    for (const c of [editing, theme]) stop.push((await c.activate?.()) as () => void);
    for (const patch of [{ 'editor.wordWrap': true }, { 'editor.minimap': true }] as const) {
      const before = bumps;
      await settings.save(patch);
      expect(bumps).toBeGreaterThan(before);
    }
    const before = bumps;
    applyTheme('light');
    expect(bumps).toBeGreaterThan(before);
  });

  it('tell the ribbon to read again when Motion Colors is switched', async () => {
    let bumps = 0;
    stop.push(commands.changed.subscribe(() => bumps++));
    stop.push((await motionColors.activate?.()) as () => void);
    const before = bumps;
    await settings.save({ 'assist.motionColors': !get(settings.values)['assist.motionColors'] });
    expect(bumps).toBeGreaterThan(before);
  });
});

describe('the ribbon button', () => {
  const button = (html: string, id: string): string => new RegExp(`<button[^>]*data-command="${id.replace('.', '\\.')}"[^>]*>`).exec(html)?.[0] ?? '';

  it('says whether a toggle is on, and says nothing on a button that is none', () => {
    ribbon.add([
      { tab: 'file', group: 'view.groupPanels', command: 'view.toggleSidePanel', order: 1 },
      { tab: 'file', group: 'view.groupPanels', command: 'view.toggleBottomPanel', order: 2 },
      { tab: 'file', group: 'view.groupPanels', command: 'view.showOutput', order: 3 },
    ]);
    const html = render(Ribbon).body;
    expect(button(html, 'view.toggleSidePanel')).toContain('aria-pressed="true"');
    expect(button(html, 'view.toggleBottomPanel')).toContain('aria-pressed="false"');
    expect(button(html, 'view.showOutput')).not.toBe('');
    expect(button(html, 'view.showOutput')).not.toContain('aria-pressed');
  });
});
