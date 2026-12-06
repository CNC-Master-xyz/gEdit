// Where the shipped contributions put their ribbon buttons (B1 A9, then the Backplot tab): the
// eight tabs File · Edit · Insert · NC · Backplot · Tools · Scripts · View.
//
// The modules reach for Tauri when they load and cannot be imported here, so this reads the
// `{ tab, group, command }` literals out of the contribution sources (the same approach as
// `commandPins.test.ts`). It holds the owner's layout of 2026-10-10: a command that moves to
// another tab, or a retired `home` tab coming back, fails here and not only in a hosted run.

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { TAB_ORDER } from '$lib/components/shell/ribbonModel';
import { hasKey } from '$lib/i18n';

const CONTRIB = join(fileURLToPath(new URL('../..', import.meta.url)), 'src', 'lib', 'contrib');

interface Placed {
  tab: string;
  group: string;
  /** A command id, or `component:<name>` for a custom group. */
  what: string;
  file: string;
}

const placed: Placed[] = [];
for (const file of readdirSync(CONTRIB).filter((name) => name.endsWith('.ts') && !name.endsWith('.test.ts'))) {
  const source = readFileSync(join(CONTRIB, file), 'utf8');
  for (const m of source.matchAll(/\{\s*tab:\s*'(\w+)',\s*group:\s*'([\w.]+)',\s*command:\s*'([\w.:-]+)'/g)) {
    placed.push({ tab: m[1], group: m[2], what: m[3], file });
  }
  for (const m of source.matchAll(/\{\s*tab:\s*'(\w+)',\s*group:\s*'([\w.]+)',\s*order:\s*\d+,\s*component:\s*(\w+)/g)) {
    placed.push({ tab: m[1], group: m[2], what: `component:${m[3]}`, file });
  }
  // `ribbonItems(SPECS, 'tab', 'group', base)` in editing.ts.
  for (const m of source.matchAll(/ribbonItems\((\w+),\s*'(\w+)',\s*'([\w.]+)'/g)) {
    placed.push({ tab: m[2], group: m[3], what: `specs:${m[1]}`, file });
  }
}

const groupsOf = (tab: string): string[] => [...new Set(placed.filter((p) => p.tab === tab).map((p) => p.group))];
const inGroup = (group: string): string[] => placed.filter((p) => p.group === group).map((p) => p.what);

describe('the ribbon layout', () => {
  it('only uses the eight tabs, in the order File, Edit, Insert, NC, Backplot, Tools, Scripts, View, and no `home`', () => {
    expect([...TAB_ORDER]).toEqual(['file', 'edit', 'insert', 'nc', 'backplot', 'tools', 'scripts', 'view']);
    const used = new Set(placed.map((p) => p.tab));
    expect(used.has('home')).toBe(false);
    for (const tab of used) expect(TAB_ORDER as readonly string[], tab).toContain(tab);
    expect(placed.length).toBeGreaterThan(40);
  });

  it('File: New, Open, Save, Save As, Save All, Close, Reload, Insert File, Print and Recent', () => {
    expect(groupsOf('file')).toEqual(['files.groupFile', 'insertFile.group', 'print.group', 'recent.groupRecent']);
    expect(inGroup('insertFile.group')).toEqual(['file.insertFile', 'file.appendFile']);
    expect(inGroup('print.group')).toEqual(['file.print', 'file.exportHtml']);
    expect(inGroup('files.groupFile')).toEqual([
      'file.new',
      'file.open',
      'file.save',
      'file.saveAs',
      'file.saveAll',
      'file.close',
      'file.reload',
    ]);
    expect(inGroup('recent.groupRecent')).toEqual(['component:RecentMenu']);
  });

  it('Edit: the edit commands, Find and Replace, Go to Line, bookmarks, block ranges and the typing options', () => {
    expect(groupsOf('edit').sort()).toEqual(
      [
        'bookmarks.group',
        'editing.groupEdit',
        'navigation.groupGoto',
        'ranges.group',
        'search.group',
        'typing.group',
      ].sort(),
    );
    expect(inGroup('navigation.groupGoto')).toEqual(['nav.goto']);
    expect(inGroup('typing.group')).toEqual(['edit.toggleForceUppercase', 'edit.toggleAutoSpace', 'edit.toggleAutoNumber']);
    expect(inGroup('bookmarks.group')).toEqual([
      'bookmark.toggle',
      'bookmark.next',
      'bookmark.prev',
      'bookmark.rename',
      'bookmark.addAllMatches',
      'view.toggleBookmarks',
    ]);
    expect(inGroup('ranges.group')).toEqual(['edit.selectBlockRange', 'edit.deleteBlockRange']);
    // P4.28: Find in Folder joins the group (plan §6.8 table: Edit tab, Search group, order 133). `inGroup` lists
    // by contribution file name, the ribbon by `order`: the orders are read out of the sources.
    expect(inGroup('search.group').sort()).toEqual(['search.findAll', 'search.findInFolder', 'search.replace', 'search.wholeAddressInFind']);
    const searchOrder = (id: string): number => {
      const file = placed.find((p) => p.what === id)?.file ?? '';
      const m = readFileSync(join(CONTRIB, file), 'utf8').match(new RegExp(`command:\\s*'${id.replace('.', '\\.')}',\\s*order:\\s*(\\d+)`));
      return m === null ? -1 : Number(m[1]);
    };
    expect(['search.findAll', 'search.replace', 'search.wholeAddressInFind', 'search.findInFolder'].map(searchOrder)).toEqual([130, 131, 132, 133]);
  });

  it('Insert: the Insert Panel button, Edit Cycle and Manage Templates, and no template button', () => {
    expect(groupsOf('insert').sort()).toEqual(['cycleForm.group', 'insertPanel.group', 'templateManager.group'].sort());
    expect(inGroup('insertPanel.group')).toEqual(['view.toggleInsertPanel']);
    expect(inGroup('cycleForm.group')).toEqual(['nc.editCycle']);
    expect(inGroup('templateManager.group')).toEqual(['templates.fromSelection', 'templates.manage']);
    // What is on the ribbon is not in the Insert panel and the other way round: the templates are
    // inserted from the panel (and the palette), so no ribbon entry names one, and no component
    // draws template buttons in any tab.
    expect(placed.filter((p) => p.what.startsWith('insert.template'))).toEqual([]);
    expect(placed.filter((p) => p.what.includes('program-start'))).toEqual([]);
    expect(placed.filter((p) => p.group.startsWith('templates.'))).toEqual([]);
    expect(placed.filter((p) => p.tab === 'insert' && p.what.startsWith('component:'))).toEqual([]);
    expect(readFileSync(join(CONTRIB, 'templates.ts'), 'utf8')).not.toMatch(/ribbonGroups|ribbon:/);
  });

  it('The Insert Panel button is on the View tab, group Panels, as well: View lists every panel', () => {
    expect(placed.filter((p) => p.what === 'view.toggleInsertPanel').map((p) => [p.tab, p.group]).sort()).toEqual([
      ['insert', 'insertPanel.group'],
      ['view', 'view.groupPanels'],
    ]);
  });

  it('Backplot: the panel toggle, Update, Show, Measure and View, and the toggle is not on the View tab any more', () => {
    expect(groupsOf('backplot')).toEqual(['backplot.group.panel', 'backplot.group.show', 'backplot.group.measure', 'backplot.group.view']);
    expect(inGroup('backplot.group.panel')).toEqual(['view.toggleBackplot', 'backplot.refresh']);
    expect(inGroup('backplot.group.show')).toEqual(['backplot.rapids', 'backplot.points', 'backplot.vectors']);
    expect(inGroup('backplot.group.measure')).toEqual(['backplot.caliper']);
    expect(inGroup('backplot.group.view')).toEqual([
      'backplot.toggleMode',
      'backplot.fit',
      'backplot.viewTop',
      'backplot.viewFront',
      'backplot.viewSide',
      'backplot.viewIso',
    ]);
    expect(placed.filter((p) => p.what === 'view.toggleBackplot').map((p) => p.tab)).toEqual(['backplot']);
    expect(inGroup('view.groupPanels')).not.toContain('view.toggleBackplot');
    // Nothing but the Backplot's own file puts a button on that tab.
    expect([...new Set(placed.filter((p) => p.tab === 'backplot').map((p) => p.file))]).toEqual(['backplot.ts']);
  });

  it('NC: numbering, cleanup, block skip, segments and channels', () => {
    expect(groupsOf('nc').sort()).toEqual(
      ['channels.group', 'ncBlockSkip.group', 'ncCleanup.group', 'ncNumbering.group', 'segments.group'].sort(),
    );
    // P4.20b: Update References in Other Documents joins them (the list here is by file name).
    expect(inGroup('ncNumbering.group').sort()).toEqual(['nc.removeBlockNumbers', 'nc.renumber', 'nc.updateOtherReferences']);
    // ... and sits between the two: the ribbon orders a group's buttons by `order` (ribbonModel.ts).
    const orderOf = (id: string): number => {
      const file = placed.find((p) => p.what === id)?.file ?? '';
      const m = readFileSync(join(CONTRIB, file), 'utf8').match(new RegExp(`command:\\s*'${id.replace('.', '\\.')}',\\s*order:\\s*(\\d+)`));
      return m === null ? -1 : Number(m[1]);
    };
    expect(['nc.renumber', 'nc.updateOtherReferences', 'nc.removeBlockNumbers'].map(orderOf)).toEqual([5, 10, 15]);
  });

  it('Tools: Compare and the built-in NC scripts (program checks, scale feed and speed, tool list, extents, address arithmetic)', () => {
    expect(groupsOf('tools')).toContain('compare.group');
    expect(inGroup('compare.group')).toEqual(['compare.with', 'compare.files']);
    expect(placed.filter((p) => p.tab === 'tools' && p.what === 'component:BundledScriptsMenu')).toHaveLength(1);
    expect(groupsOf('tools')).not.toContain('scripts.groupManage');
    expect(groupsOf('tools')).not.toContain('scripts.groupScripts');
  });

  it('Scripts: Run, Rescan, New Script, Edit Script, Add Folder and the user\'s own scripts', () => {
    expect(groupsOf('scripts').sort()).toEqual(['scripts.groupManage', 'scripts.groupOwn', 'scripts.groupScripts'].sort());
    expect(inGroup('scripts.groupScripts')).toEqual(['script.runPicker', 'script.cancel']);
    expect(inGroup('scripts.groupManage')).toEqual(['script.new', 'script.openSource', 'script.rescan', 'script.addFolder', 'script.addDemos']);
    expect(inGroup('scripts.groupOwn')).toEqual(['component:OwnScriptsMenu']);
  });

  it('View: panels, inspector, motion colours, theme, settings and help', () => {
    const view = groupsOf('view');
    for (const group of ['view.groupPanels', 'motionColors.group', 'theme.group', 'settings.group', 'help.group']) {
      expect(view, group).toContain(group);
    }
    expect(inGroup('view.groupPanels')).toEqual(
      expect.arrayContaining(['view.toggleSidePanel', 'view.toggleInspector', 'view.toggleBottomPanel', 'view.showOutput', 'view.toggleInsertPanel']),
    );
  });

  it('has a caption for every group', () => {
    const missing = [...new Set(placed.map((p) => p.group))].filter((key) => !hasKey(key));
    expect(missing).toEqual([]);
  });
});
