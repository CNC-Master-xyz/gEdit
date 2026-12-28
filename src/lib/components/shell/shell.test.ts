// The shell's markup contract (plan §7.9). Renaming one of these test ids breaks the
// runtime scenarios in `tests/runtime/`, so they are pinned here too.
//
// Rendered with `svelte/server`, which needs no DOM and runs no `onMount` or `$effect`:
// it covers the structure, the test ids and what the registries put where. The live
// behaviour (startup, splitters, panel switching) is covered by the M1 runtime scenarios.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { render } from 'svelte/server';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { commands, resetCommandsForTest } from '$lib/app/registry/commands';
import { pageRegistry, resetPagesForTest } from '$lib/app/registry/pages';
import { panels, resetPanelsForTest } from '$lib/app/registry/panels';
import { ribbon, resetRibbonForTest } from '$lib/app/registry/ribbon';
import { resetStatusItemsForTest, statusItems } from '$lib/app/registry/statusItems';
import { layout } from '$lib/stores/layout';
import { uiState } from '$lib/stores/uiState';
import { pages } from '$lib/stores/pages';
import ProgramMapPanel from '$lib/components/panels/ProgramMapPanel.svelte';
import ScriptOutputPanel from '$lib/components/panels/ScriptOutputPanel.svelte';
import ScriptStatusItem from '$lib/components/status/ScriptStatusItem.svelte';
import FileStatus from '$lib/components/status/FileStatus.svelte';
import AppShell from './AppShell.svelte';
import Ribbon from './Ribbon.svelte';
import StatusBar from './StatusBar.svelte';

function reset(): void {
  resetCommandsForTest();
  resetRibbonForTest();
  resetPanelsForTest();
  resetStatusItemsForTest();
  resetPagesForTest();
  layout.restore({ left: { visible: true, width: 260, active: null }, bottom: { visible: false, height: 200, active: null }, right: { visible: false, width: 480, active: null }, overlay: null });
}

/** A small stand-in for the contributions the real app loads. */
function contribute(): void {
  commands.register([
    { id: 'file.open', title: 'common.open', keys: 'Mod+O', global: true, run: () => {} },
    { id: 'file.save', title: 'common.save', enabled: () => false, run: () => {} },
  ]);
  ribbon.add([
    { tab: 'file', group: 'shell.panels', command: 'file.open', order: 10 },
    { tab: 'file', group: 'shell.panels', command: 'file.save', order: 20 },
    { tab: 'view', group: 'view.groupPanels', command: 'file.open', order: 10 },
  ]);
  panels.add({ id: 'programMap', region: 'left', title: 'programMap.title', component: ProgramMapPanel, order: 10 });
  panels.add({ id: 'output', region: 'bottom', title: 'scripts.outputTitle', component: ScriptOutputPanel, order: 10 });
  statusItems.add({ id: 'script', side: 'right', order: 50, component: ScriptStatusItem });
}

beforeEach(reset);
afterEach(reset);

describe('AppShell', () => {
  it('carries the app-shell seam and starts not ready', () => {
    const html = render(AppShell).body;
    expect(html).toContain('data-testid="app-shell"');
    expect(html).toContain('data-ready="0"');
  });

  it('renders the ribbon, the tab bar, the editor and the status bar', () => {
    const html = render(AppShell).body;
    for (const id of ['ribbon', 'tab-bar', 'editor-host', 'status-bar']) {
      expect(html, id).toContain(`data-testid="${id}"`);
    }
  });

  it('shows a region only once a panel is registered for it', () => {
    expect(render(AppShell).body).not.toContain('data-testid="panel"');
    contribute();
    const html = render(AppShell).body;
    expect(html).toContain('data-region="left"');
    expect(html).toContain('data-panel="programMap"');
    // The bottom region is closed until something shows it.
    expect(html).not.toContain('data-region="bottom"');
  });

  it('opens the bottom region when a panel there is shown', () => {
    contribute();
    layout.show('output');
    const html = render(AppShell).body;
    expect(html).toContain('data-region="bottom"');
    expect(html).toContain('data-panel="output"');
    expect(html).toContain('data-testid="output-panel"');
  });

  it('renders the right region, with its splitter, only while it is shown', () => {
    contribute();
    panels.add({ id: 'plot', region: 'right', title: 'common.open', component: ScriptOutputPanel, order: 10 });
    const closed = render(AppShell).body;
    expect(closed).not.toContain('data-region="right"');
    expect(closed).not.toContain('Resize the right panel');
    layout.show('plot');
    const html = render(AppShell).body;
    expect(html).toContain('data-region="right"');
    expect(html).toContain('data-panel="plot"');
    expect(html).toContain('Resize the right panel');
    expect(html).toContain('width: 480px');
    layout.hide('right');
    expect(render(AppShell).body).not.toContain('data-region="right"');
  });

  it('renders nothing for the right region when no panel is registered there', () => {
    contribute();
    layout.restore({ right: { visible: true, width: 480, active: null } });
    expect(render(AppShell).body).not.toContain('data-region="right"');
  });

  it('hides the editor behind the overlay panel', () => {
    contribute();
    panels.add({ id: 'compare', region: 'overlay', title: 'common.open', component: ScriptOutputPanel, order: 10 });
    layout.openOverlay('compare');
    const html = render(AppShell).body;
    expect(html).toContain('data-region="overlay"');
    expect(html).not.toContain('data-testid="editor-host"');
    layout.closeOverlay();
  });
});

describe('AppShell with a page', () => {
  /** The opening tag of the element that holds what a page covers. */
  const covered = (html: string): string => /<div class="documents[^>]*>/.exec(html)?.[0] ?? '';

  function addPage(): void {
    pageRegistry.add({ id: 'calc', title: 'common.open', component: ScriptOutputPanel });
  }

  it('has neither a page host nor a covered editor while no page is on show', () => {
    addPage();
    const html = render(AppShell).body;
    expect(html).not.toContain('data-testid="page-host"');
    expect(covered(html)).not.toBe('');
    expect(covered(html)).not.toContain('inert');
    expect(covered(html)).not.toContain('visibility');
  });

  it('draws the page over the editor, which stays mounted, hidden with visibility and inert', () => {
    contribute();
    addPage();
    pages.show('calc');
    const html = render(AppShell).body;
    expect(html).toContain('data-testid="page-host" data-page="calc"');
    expect(html).toContain('data-testid="output-panel"');
    expect(html).toContain('data-testid="editor-host"');
    expect(covered(html)).toContain('inert');
    expect(covered(html)).toMatch(/visibility:\s*hidden/);
    expect(covered(html)).not.toContain('display');
    // The editor is inside what is covered, the page is not.
    expect(html.indexOf('class="documents')).toBeLessThan(html.indexOf('data-testid="editor-host"'));
    expect(html.indexOf('data-testid="editor-host"')).toBeLessThan(html.indexOf('data-testid="page-host"'));
    pages.close('calc');
  });

  it('never takes the editor out with a condition or with display none', () => {
    const source = readFileSync(fileURLToPath(new URL('./AppShell.svelte', import.meta.url)), 'utf8');
    const center = source.slice(source.indexOf('<div class="center">'), source.indexOf('{#if rightOpen}'));
    expect(center.match(/\{#if [^}]*\}/g)).toEqual(['{#if overlay}', '{#if page}']);
    expect(source.split('<style>')[1]).not.toContain('display: none');
  });

  it('gives the right region a tab per panel once it has two', () => {
    contribute();
    panels.add({ id: 'plot', region: 'right', title: 'common.open', component: ScriptOutputPanel, order: 10 });
    panels.add({ id: 'calc', region: 'right', title: 'common.save', component: ScriptOutputPanel, order: 20 });
    layout.show('calc');
    const html = render(AppShell).body;
    const region = html.slice(html.indexOf('data-region="right"'));
    const tabs = [...region.matchAll(/<button[^>]*role="tab"[^>]*>(?:<!--[^>]*-->)*([^<]*)/g)].slice(0, 2);
    expect(tabs.map((tab) => tab[1])).toEqual(['Open', 'Save']);
    expect(tabs[0][0]).toContain('aria-selected="false"');
    expect(tabs[1][0]).toContain('aria-selected="true"');
    expect(region).toContain('data-panel="calc"');
  });
});

describe('Ribbon', () => {
  it('renders one tab per used tab and selects File', () => {
    contribute();
    const html = render(Ribbon).body;
    expect(html.match(/data-testid="ribbon-tab"/g)).toHaveLength(2);
    expect(html).toContain('data-tab="file"');
    expect(html).toContain('data-tab="view"');
    expect(html).not.toContain('data-tab="nc"');
    expect(/data-tab="file"[^>]*aria-selected="true"|aria-selected="true"[^>]*data-tab="file"/.test(html)).toBe(true);
  });

  it('opens on the tab the last session ended on, and on File when that tab is gone (T141)', () => {
    contribute();
    const selected = (html: string) => /data-tab="(\w+)"[^>]*aria-selected="true"|aria-selected="true"[^>]*data-tab="(\w+)"/.exec(html)?.slice(1).find(Boolean);
    try {
      uiState.update((s) => ({ ...s, ribbonTab: 'view' }));
      expect(selected(render(Ribbon).body)).toBe('view');
      // 'nc' has no entry in this test, so the ribbon opens on File; the choice is kept
      uiState.update((s) => ({ ...s, ribbonTab: 'nc' }));
      expect(selected(render(Ribbon).body)).toBe('file');
      uiState.update((s) => ({ ...s, ribbonTab: 'home' }));
      expect(selected(render(Ribbon).body)).toBe('file');
    } finally {
      uiState.update(({ ribbonTab: _gone, ...s }) => s);
    }
    expect(selected(render(Ribbon).body)).toBe('file');
  });

  it('shows the Backplot tab between NC and Tools, opens on it when it was the last tab, and falls back to File when it is gone', () => {
    contribute();
    ribbon.add([
      { tab: 'tools', group: 'compare.group', command: 'file.open', order: 10 },
      { tab: 'nc', group: 'segments.group', command: 'file.open', order: 10 },
      { tab: 'backplot', group: 'backplot.group.panel', command: 'file.open', order: 10 },
    ]);
    const selected = (html: string) => /data-tab="(\w+)"[^>]*aria-selected="true"|aria-selected="true"[^>]*data-tab="(\w+)"/.exec(html)?.slice(1).find(Boolean);
    const tabs = (html: string) => [...html.matchAll(/data-testid="ribbon-tab" data-tab="(\w+)"/g)].map((m) => m[1]);
    try {
      let html = render(Ribbon).body;
      expect(tabs(html)).toEqual(['file', 'nc', 'backplot', 'tools', 'view']);
      expect(html).toContain('>Backplot</button>');
      uiState.update((s) => ({ ...s, ribbonTab: 'backplot' }));
      html = render(Ribbon).body;
      expect(selected(html)).toBe('backplot');
      expect(html).toContain('>Panel</div>');
      uiState.update((s) => ({ ...s, ribbonTab: 'backplott' }));
      expect(selected(render(Ribbon).body)).toBe('file');
    } finally {
      uiState.update(({ ribbonTab: _gone, ...s }) => s);
    }
  });

  it('does not repeat the app name above the tabs: the window title bar has it (B1 A9)', () => {
    contribute();
    const html = render(Ribbon).body;
    expect(html).not.toContain('app-title');
    expect(html).not.toContain('app-header');
    expect(html).not.toContain('>gEdit<');
    // The tabs are the first thing in the ribbon.
    expect(html.indexOf('role="tablist"')).toBeLessThan(html.indexOf('role="tabpanel"'));
    expect(/<div class="ribbon[^"]*" data-testid="ribbon"><div class="ribbon-tabs/.test(html)).toBe(true);
  });

  it('gives the scrollbar of the button row its own room, so it never lies over the group labels (B1 A9)', () => {
    const source = readFileSync(fileURLToPath(new URL('./Ribbon.svelte', import.meta.url)), 'utf8');
    const css = source.split('<style>')[1] ?? '';
    // The row scrolls sideways when it is too narrow, and the bar is in its box from the
    // first layout on: `auto` brings it in only once the row overflows, and on the tab drawn
    // first (File) the bar then lay over the label row (b1-ribbon-narrow, hosted macOS 14) ...
    expect(/\.ribbon-body\s*\{[^}]*overflow-x:\s*scroll\s*;/.test(css)).toBe(true);
    // ... the row has no `min-height` of its own, which counts the bar and the padding in and
    // left the content what remained (the groups carry the minimum) ...
    expect(/\.ribbon-body\s*\{[^}]*min-height/.test(css)).toBe(false);
    expect(/\.ribbon-group\s*\{[^}]*min-height:\s*\d+px/.test(css)).toBe(true);
    // ... room below the labels is the row's own padding ...
    expect(/\.ribbon-body\s*\{[^}]*padding:\s*\d+px \d+px\s*;/.test(css)).toBe(true);
    // ... the bar needs a thumb of its own (a styled bar draws none otherwise), and an
    // invisible track, since the strip is there on a wide window too ...
    expect(/\.ribbon-body::-webkit-scrollbar-thumb\s*\{[^}]*background:/.test(css)).toBe(true);
    expect(/\.ribbon-body::-webkit-scrollbar-track\s*\{[^}]*background:\s*transparent/.test(css)).toBe(true);
    // ... with a styled scrollbar, which is never an overlay (WebKit on macOS draws a native
    // thin one over the labels) ...
    expect(/\.ribbon-body::-webkit-scrollbar\s*\{[^}]*height:\s*\d+px/.test(css)).toBe(true);
    // ... and `scrollbar-width` on the row only for a browser without the styled one: in
    // Chromium it would win over the styled scrollbar and bring the overlay back.
    const withoutFallback = css.replace(/@supports not selector\(::-webkit-scrollbar\)\s*\{[\s\S]*?\}\s*\}/, '');
    expect(/\.ribbon-body\s*\{[^}]*scrollbar-width/.test(withoutFallback)).toBe(false);
  });

  it('renders a cmd-button per item of the selected tab, with its command id', () => {
    contribute();
    const html = render(Ribbon).body;
    expect(html.match(/data-testid="cmd-button"/g)).toHaveLength(2);
    expect(html).toContain('data-command="file.open"');
    expect(html).toContain('data-command="file.save"');
  });

  it('disables a command whose enablement says no', () => {
    contribute();
    const html = render(Ribbon).body;
    const save = html.slice(html.indexOf('data-command="file.save"'));
    expect(save.slice(0, save.indexOf('</button>'))).toContain('disabled');
  });

  it('puts the shortcut into the tooltip', () => {
    contribute();
    const html = render(Ribbon).body;
    expect(html).toMatch(/title="Open \((⌘O|Ctrl\+O)\)"/);
  });
});

describe('StatusBar', () => {
  it('always shows the message slot', () => {
    const html = render(StatusBar).body;
    expect(html).toContain('data-testid="status-bar"');
    expect(html).toContain('data-item="message"');
    // Nothing is open yet, so there is no message element inside the slot.
    expect(html).not.toContain('data-testid="status-message"');
  });

  it('marks a warning with a sign that is read out, not by colour alone, and marks no other message (5f-14)', async () => {
    const { status } = await import('$lib/app/status');
    try {
      status.show('Saved without a backup', { warning: true });
      const warned = render(StatusBar).body;
      expect(warned).toContain('data-warning="1"');
      expect(warned).toContain('data-error="0"');
      expect(warned).toContain('role="img" aria-label="Warning"');
      for (const options of [{ error: true }, {}]) {
        status.show('Saved', options);
        const html = render(StatusBar).body;
        expect(html).toContain('data-warning="0"');
        expect(html).not.toContain('aria-label="Warning"');
      }
    } finally {
      status.clear();
    }
  });

  it('renders the registered items', () => {
    contribute();
    expect(render(StatusBar).body).toContain('data-item="script"');
  });

  // B1 A4: a message can carry a button (the machine mismatch notice: "Choose Machine…").
  it('draws the button of a message that has an action, and only then', async () => {
    const { status } = await import('$lib/app/status');
    try {
      status.show('Looks like B', { action: { label: 'Choose Machine…', run: () => {} } });
      const html = render(StatusBar).body;
      expect(html).toContain('data-testid="status-message-action"');
      expect(html).toContain('Choose Machine…');
      status.show('Plain');
      expect(render(StatusBar).body).not.toContain('data-testid="status-message-action"');
    } finally {
      status.clear();
    }
  });

  // The button of a message (Stop in Find in Folder, Choose Machine…) clears the message and then runs
  // its action. `{@const action}` follows the message, so reading it after `status.clear()` throws
  // ("null is not an object") and the action never ran. The test has no DOM to click in, so it holds
  // the order in the source: the action is read before the bar is cleared and never read after.
  it('reads the action of a message button before it clears the message', () => {
    const source = readFileSync(fileURLToPath(new URL('./StatusBar.svelte', import.meta.url)), 'utf8');
    const handler = /data-testid="status-message-action"\s+onclick=\{\(\) => \{([\s\S]*?)\}\}>/.exec(source)?.[1] ?? '';
    expect(handler, 'the onclick of the button was not found').not.toBe('');
    const code = handler.replace(/\/\/.*$/gm, '');
    const clear = code.indexOf('status.clear()');
    expect(clear).toBeGreaterThan(-1);
    expect(code.indexOf('action.run'), 'the action is read before the message is cleared').toBeGreaterThan(-1);
    expect(code.indexOf('action.run')).toBeLessThan(clear);
    expect(code.slice(clear), 'nothing reads the action after the message is cleared').not.toContain('action');
  });

  // I2: the file name is `contrib/files.ts`'s registered item, not shell chrome. The bar
  // used to hard-code a second one, which put two `data-item="file"` elements in the DOM
  // and made `h.q('status-item', { item: 'file' })` ambiguous.
  it('leaves the file item to the registry', () => {
    expect(render(StatusBar).body).not.toContain('data-item="file"');
    statusItems.add({ id: 'file', side: 'left', order: 10, component: FileStatus });
    const html = render(StatusBar).body;
    expect(html.match(/data-item="file"/g)).toHaveLength(1);
  });
});
