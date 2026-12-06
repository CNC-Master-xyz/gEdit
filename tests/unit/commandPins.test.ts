// The commands and default keys the plan pins (plan §7.13), checked against every shortcut
// the shipped contributions declare.
//
// The command registry reports a key conflict as a `console.error`, which the runtime
// harness turns into a failed scenario (`app/registry/commands.ts`). This test runs that
// check without the app: it reads the shortcuts out of the contribution sources (the
// modules themselves reach for Tauri at load time and cannot be imported here) and runs the
// registry's own `findConflicts` over them, on both platforms. It also holds the pinned
// i18n keys to their catalog.
//
// Two ties keep the plan and the code from drifting:
//   - each pinned row must be declared by its owner, once, with the pinned key and title
//     (a command that is deleted or re-keyed fails here, not only in a hosted run). A row
//     marked `pending` is pinned by a prelude before its work package registers it: it may
//     be missing, but once declared it must match, and the work package that registers it
//     deletes the mark (and adds its key to `tests/runtime/lib/shortcuts.js`);
//   - the table the runtime scenario `m1-keys` compares the registry with
//     (`tests/runtime/lib/shortcuts.js`) must be exactly the keys the sources declare, so
//     a new default binding that is not in the table fails `npm test` and not a run that
//     only the hosted runner makes.

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import { findConflicts } from '$lib/core/keys/keySpec';
import { hasKey } from '$lib/i18n';
import { PROGRAM_START_TEMPLATE_ID, templateCommandId, templateIdOfCommand, TEMPLATE_COMMAND_PREFIX } from '$lib/core/templates';
import type { CommandDef, KeySpec } from '$lib/app/types';
import { SHORTCUTS } from '../runtime/lib/shortcuts.js';

const ROOT = fileURLToPath(new URL('../..', import.meta.url));
const CONTRIB = join(ROOT, 'src', 'lib', 'contrib');

type Keys = CommandDef['keys'];

interface Declared {
  id: string;
  keys?: Keys;
  title?: string;
  file: string;
}

/** `{ id: '…', keys: '…' | { mac, other }, title: '…' }` object literals in one source file. */
function declaredIn(file: string): Declared[] {
  const source = readFileSync(join(CONTRIB, file), 'utf8');
  const sf = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  const out: Declared[] = [];
  const text = (node: ts.Expression | undefined): string | undefined =>
    node && (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) ? node.text : undefined;
  const visit = (node: ts.Node): void => {
    if (ts.isObjectLiteralExpression(node)) {
      const props = new Map<string, ts.Expression>();
      for (const p of node.properties) {
        if (ts.isPropertyAssignment(p) && (ts.isIdentifier(p.name) || ts.isStringLiteral(p.name))) props.set(p.name.text, p.initializer);
      }
      const id = text(props.get('id'));
      // A command definition has a `run`; a keybinding removal has `command`, not `id`.
      if (id !== undefined && props.has('run')) {
        const keysNode = props.get('keys');
        let keys: Keys = text(keysNode);
        if (keysNode && ts.isObjectLiteralExpression(keysNode)) {
          const pair: Record<string, string> = {};
          for (const p of keysNode.properties) {
            if (ts.isPropertyAssignment(p) && ts.isIdentifier(p.name)) {
              const v = text(p.initializer);
              if (v !== undefined) pair[p.name.text] = v;
            }
          }
          keys = pair;
        }
        out.push({ id, keys, title: text(props.get('title')), file });
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(sf);
  return out;
}

const SHIPPED: Declared[] = readdirSync(CONTRIB)
  .filter((f) => f.endsWith('.ts') && !f.endsWith('.test.ts'))
  .sort()
  .flatMap(declaredIn);

/**
 * Plan §7.13: the rows of WP10.1 (M10, pinned by P10), of WP11.1 and WP11.3 (M11, pinned by
 * P11), of WP12.5 (M12, pinned by P12) and of WP13.3 and WP13.4 (M13, pinned by P13), with
 * the i18n keys of their titles; Phase 3 plan §6.7: the rows of P3.2b and P3.7 (P3a, pinned by
 * the Phase 3 prelude).
 */
const PINNED: { id: string; keys?: Keys; title: string; owner: string; pending?: true }[] = [
  // P4.20b, plan §6.6 rule 13 (NC tab, group `ncNumbering.group`, order 10; no key; enabled while a list from the last renumber is pending)
  { id: 'nc.updateOtherReferences', title: 'renumberOthers.update', owner: 'renumberOthers.ts' },
  { id: 'nc.blockSkip.add', title: 'ncBlockSkip.add', owner: 'ncBlockSkip.ts' },
  { id: 'nc.blockSkip.remove', title: 'ncBlockSkip.remove', owner: 'ncBlockSkip.ts' },
  { id: 'nav.selectToolSegment', keys: 'Mod+F7', title: 'segments.selectToolSegment', owner: 'segments.ts' },
  // M11, WP11.1 (Home tab, group `search.group`)
  { id: 'search.findAll', keys: 'Mod+Shift+F', title: 'search.findAll', owner: 'search.ts' },
  { id: 'search.replace', title: 'search.replace', owner: 'search.ts' },
  { id: 'search.wholeAddressInFind', title: 'search.wholeAddressInFind', owner: 'search.ts' },
  // M11, WP11.3 (the two copy keys only while a comparison is open: `enabled` reads
  // `compareOpen`; `compare.files` on the Tools tab, group `compare.group`)
  { id: 'compare.copyToModified', keys: 'Mod+Alt+Right', title: 'compare.copyToModified', owner: 'compare.ts' },
  { id: 'compare.copyToOriginal', keys: 'Mod+Alt+Left', title: 'compare.copyToOriginal', owner: 'compare.ts' },
  { id: 'compare.exportDiff', title: 'compare.exportDiff', owner: 'compare.ts' },
  { id: 'compare.files', title: 'compare.files', owner: 'compare.ts' },
  { id: 'compare.toggleReview', title: 'compare.toggleReview', owner: 'compare.ts' },
  // P4.25, the aligned view of a comparison (no default keys; enabled only while a comparison is open)
  { id: 'compare.toggleAligned', title: 'compare.toggleAligned', owner: 'compare.ts' },
  { id: 'compare.copyWordToModified', title: 'compare.copyWordToModified', owner: 'compare.ts' },
  { id: 'compare.copyWordToOriginal', title: 'compare.copyWordToOriginal', owner: 'compare.ts' },
  // M12, WP12.5 (P12; registered by WP12.5). Navigation on the NC tab, group
  // `channels.group`; the check on the Tools tab, group `channels.toolsGroup`. `Mod+Alt+P`
  // collides with Monaco's own "toggle preserve case" on macOS (Cmd+Option+P, editor focus,
  // no precondition), so WP12.5 also declares the keybinding removal
  // `{ keys: 'Mod+Alt+P', command: 'togglePreserveCase' }` (§7.16 #153).
  { id: 'channels.nextSyncPoint', keys: 'Alt+F7', title: 'channels.nextSyncPoint', owner: 'channels.ts' },
  { id: 'channels.prevSyncPoint', keys: 'Shift+Alt+F7', title: 'channels.prevSyncPoint', owner: 'channels.ts' },
  { id: 'channels.gotoPartner', keys: 'Mod+Alt+P', title: 'channels.gotoPartner', owner: 'channels.ts' },
  { id: 'channels.select', title: 'channels.select', owner: 'channels.ts' },
  { id: 'channels.assign', title: 'channels.assign', owner: 'channels.ts' },
  { id: 'channels.checkSync', title: 'channels.checkSync', owner: 'channels.ts' },
  { id: 'channels.splitToDocuments', title: 'channels.splitToDocuments', owner: 'channels.ts' },
  { id: 'channels.testOnDocument', title: 'channels.testOnDocument', owner: 'channels.ts' },
  // M13, WP13.3 (P13; registered by WP13.3, `contrib/userConfig.ts`). No default keys: each is
  // rare, and a key on New or Import would be a file in the config folder made by accident.
  // Palette, category `userConfig.category`, and the buttons of Settings ▸ Profiles;
  // `profile.testOnDocument` also on the Tools tab, group `userConfig.toolsGroup`, after the
  // Channels group. The two machine commands sit with them because the Machines page's
  // Import and Export run the same code (category `machines.category`).
  { id: 'profile.newFrom', title: 'userConfig.newFrom', owner: 'userConfig.ts' },
  { id: 'profile.open', title: 'userConfig.open', owner: 'userConfig.ts' },
  { id: 'profile.import', title: 'userConfig.import', owner: 'userConfig.ts' },
  { id: 'profile.export', title: 'userConfig.export', owner: 'userConfig.ts' },
  { id: 'profile.reload', title: 'userConfig.reload', owner: 'userConfig.ts' },
  // Added at the M13 integration: Settings dialog on the Profiles tab (`contrib/settings.ts`,
  // which already imports the dialog; the page imports `contrib/userConfig.ts`). No key.
  { id: 'profile.manage', title: 'userConfig.manage', owner: 'settings.ts' },
  { id: 'profile.testOnDocument', title: 'userConfig.testOnDocument', owner: 'userConfig.ts' },
  { id: 'machines.import', title: 'machines.import', owner: 'userConfig.ts' },
  { id: 'machines.export', title: 'machines.export', owner: 'userConfig.ts' },
  // Phase 4, P4g, P4.36 (plan §6.9 rule 45; `contrib/configuration.ts`): Export and Import of the whole
  // configuration as one zip, palette category `configuration.category` and the buttons of
  // Settings ▸ Configuration. No key: both are rare and an import changes many files.
  { id: 'config.export', title: 'configuration.exportTitle', owner: 'configuration.ts' },
  { id: 'config.import', title: 'configuration.importTitle', owner: 'configuration.ts' },
  // P4.40, plan §6.10 rule 7 (palette, category `profileForm.category`, and a button per profile on
  // Settings ▸ Profiles; no key)
  { id: 'profile.editInForm', title: 'profileForm.edit', owner: 'profileForm.ts' },
  // M13, WP13.4 (P13; registered by WP13.4, `contrib/typing.ts`): Home tab, group
  // `typing.group`, after the Edit group; no default key (a toggle that silently changes what
  // every keystroke does should not be one key press away).
  { id: 'edit.toggleForceUppercase', title: 'typing.toggleForceUppercase', owner: 'typing.ts' },
  // Phase 3, P3a (pinned by the Phase 3 prelude; Phase 3 plan §6.7). The inspector
  // (`contrib/inspector.ts`, P3.2b): its toggle on `Mod+Alt+A`, the key the spec names, on the
  // View tab, group `view.groupPanels`, after the side panel; editing the value at the cursor
  // has no key (palette, and double-click or Enter on a row). Monaco 0.55.1 binds no
  // `Mod+Alt+A` (its `A` keys are `Shift+Alt+A` block comment, `Mod+A` select all and, on
  // macOS, `Ctrl+A` line start); macOS has no system shortcut on `Cmd+Option+A`. On Windows
  // and Linux `Ctrl+Alt+A` is `AltGr+A` on some layouts (Polish programmer: `ą`): the AltGr
  // manual check of the Phase 2 plan §13. The motion colours (`contrib/motionColors.ts`,
  // P3.7): a toggle of the setting `assist.motionColors`, View tab, group `motionColors.group`.
  { id: 'view.toggleInspector', keys: 'Mod+Alt+A', title: 'inspector.toggle', owner: 'inspector.ts' },
  { id: 'inspector.editValue', title: 'inspector.editValue', owner: 'inspector.ts' },
  { id: 'view.toggleMotionColors', title: 'motionColors.toggle', owner: 'motionColors.ts' },
  // Phase 3, P3b (pinned by the P3b prelude; Phase 3 plan §6.7). None has a default key: each is
  // reached from the Insert tab and the palette, and the `Mod+Alt` letters left are on the AltGr
  // manual check. The templates (`contrib/templates.ts`, P3.5): one `insert.template:<id>` command
  // per template id, built at run time from the databases (`templateCommandId`, checked below),
  // and a quick pick of the active document's templates; the templates are inserted from the Insert panel
  // (the Insert tab keeps Edit Cycle and the manager). The cycle form
  // (`contrib/cycleForms.ts`, P3.5): Insert tab, group `cycleForm.group`. The manager
  // (`contrib/templateManager.ts`, P3.9): Insert tab, group `templateManager.group`.
  { id: 'templates.insert', title: 'templates.insert', owner: 'templates.ts' },
  { id: 'nc.editCycle', title: 'cycleForm.edit', owner: 'cycleForms.ts' },
  { id: 'templates.manage', title: 'templateManager.manage', owner: 'templateManager.ts' },
  { id: 'templates.fromSelection', title: 'templateManager.fromSelection', owner: 'templateManager.ts' },
  // Phase 4, P4e (pinned by the P4e prelude; Phase 4 plan §6.11). Split view
  // (`contrib/splitView.ts`, P4.21): View tab, group `splitView.group`, after the motion colours'
  // Lines group; no key for the split commands (the backslash of the usual split key needs AltGr on the owner's
  // Swiss German keyboard, and the `Mod+Alt` letters left are on the AltGr check). Moving between
  // panes is `F6` / `Shift+F6`: free in gEdit (`findConflicts` below), not bound by Monaco 0.55.1
  // (no `KeyCode.F6` binding in `monaco-editor/esm`), and the F-key row is where gEdit's
  // navigation keys live (F2, F7, F9). The channel view (`contrib/channelPanes.ts`, P4.22b) and
  // the merge (`contrib/channels.ts`, P4.23): NC tab, group `channels.group`, after Split into
  // Channel Documents (orders 94, 95).
  { id: 'view.splitEditor', title: 'splitView.split', owner: 'splitView.ts' },
  { id: 'view.splitEditorDown', title: 'splitView.splitDown', owner: 'splitView.ts' },
  { id: 'view.closeSplit', title: 'splitView.close', owner: 'splitView.ts' },
  { id: 'view.focusNextPane', keys: 'F6', title: 'splitView.focusNext', owner: 'splitView.ts' },
  { id: 'view.focusPreviousPane', keys: 'Shift+F6', title: 'splitView.focusPrevious', owner: 'splitView.ts' },
  { id: 'channels.sideBySide', title: 'channelPanes.sideBySide', owner: 'channelPanes.ts' },
  { id: 'channels.mergeBack', title: 'channels.mergeBack', owner: 'channels.ts' },
  // Phase 4, P4c (pinned at the P4c integration; Phase 4 plan §6.5). Typing (`contrib/typing.ts`,
  // P4.12): the two toggles beside Force Upper Case, Edit tab, group `typing.group`; no key
  // (like Force Upper Case, a switch that changes what every keystroke does is not one key press
  // away). Bookmarks (`contrib/bookmarks.ts`, P4.13): rename, Bookmark All Matches and the panel,
  // Edit tab, group `bookmarks.group` (the panel also on the View tab, group `view.groupPanels`);
  // no new key. Block range (`contrib/ranges.ts`, P4.14a): Edit tab, group `ranges.group`; no key.
  // Printing (`contrib/print.ts`, P4.15): File tab, group `print.group`; Print is `Mod+P` (owner
  // 2026-10-19; Monaco binds no `Mod+P` and the quick-open palette is `F1`), Export as HTML has no key.
  // Insert File and Append File (`contrib/insertFile.ts`, P4.14b): File tab, group `insertFile.group`
  // (orders 80 and 81, before Print's 90); no key (a file dialog behind a key is one mis-press from a
  // changed program).
  { id: 'edit.toggleAutoSpace', title: 'typing.toggleAutoSpace', owner: 'typing.ts' },
  { id: 'edit.toggleAutoNumber', title: 'typing.toggleAutoNumber', owner: 'typing.ts' },
  { id: 'bookmark.rename', title: 'bookmarks.rename', owner: 'bookmarks.ts' },
  { id: 'bookmark.addAllMatches', title: 'bookmarks.addAllMatches', owner: 'bookmarks.ts' },
  { id: 'view.toggleBookmarks', title: 'bookmarks.togglePanel', owner: 'bookmarks.ts' },
  { id: 'edit.selectBlockRange', title: 'ranges.select', owner: 'ranges.ts' },
  { id: 'edit.deleteBlockRange', title: 'ranges.delete', owner: 'ranges.ts' },
  { id: 'file.insertFile', title: 'insertFile.insert', owner: 'insertFile.ts' },
  { id: 'file.appendFile', title: 'insertFile.append', owner: 'insertFile.ts' },
  { id: 'file.print', keys: 'Mod+P', title: 'print.print', owner: 'print.ts' },
  { id: 'file.exportHtml', title: 'print.exportHtml', owner: 'print.ts' },
  // Phase 4, P4f (pinned at the P4f integration; Phase 4 plan §6.11). Find in Folder
  // (`contrib/findInFolder.ts`, P4.28): Edit tab, group `search.group`, order 133; no key
  // (`Mod+Shift+F` is Find All, and the `Mod+Alt` letters wait for the AltGr check). Save Channel
  // Files (`contrib/channels.ts`, P4.31): NC tab, group `channels.group`, order 96; no key; its
  // title is `channelScope.saveFiles`.
  { id: 'search.findInFolder', title: 'findInFolder.command', owner: 'findInFolder.ts' },
  { id: 'channels.saveChannelFiles', title: 'channelScope.saveFiles', owner: 'channels.ts' },
];
/**
 * The ribbon groups of those entries: NC tab (M10, M12 navigation), Edit tab (search, M13
 * typing), Tools tab (compare, M12 check, M13 profile tester), View tab (P3a: the inspector
 * beside the panels, the motion colours).
 */
const PINNED_GROUPS = [
  'ncBlockSkip.group',
  'segments.group',
  'search.group',
  'compare.group',
  'channels.group',
  'channels.toolsGroup',
  'userConfig.toolsGroup',
  'typing.group',
  'view.groupPanels',
  'motionColors.group',
  'insertPanel.group',
  'cycleForm.group',
  'templateManager.group',
  'splitView.group',
  'bookmarks.group',
  'ranges.group',
  'insertFile.group',
  'print.group',
];
/** The palette categories of those entries. */
const PINNED_CATEGORIES = [
  'ncBlockSkip.category',
  'segments.category',
  'search.category',
  'compare.category',
  'channels.category',
  'userConfig.category',
  'machines.category',
  'typing.category',
  'inspector.category',
  'motionColors.category',
  'templates.category',
  'cycleForm.category',
  'templateManager.category',
  'splitView.category',
  'channelPanes.category',
  'bookmarks.category',
  'ranges.category',
  'insertFile.category',
  'print.category',
  'configuration.category',
];

const asDefs = (rows: { id: string; keys?: Keys }[]): CommandDef[] =>
  rows.map((row): CommandDef => ({ id: row.id, keys: row.keys, title: row.id, run: () => {} }));

describe('the commands M10 to M13, P3a and P3b pin (plan §7.13; P10 item 2, P11 item 4, P12 item 8, P13; Phase 3 plan §6.7)', () => {
  it('reads the shipped shortcuts it checks against', () => {
    // A sanity floor: F7 and Shift+F7 (navigation), Mod+S (files), F9 (scripts) are there.
    const keys = SHIPPED.map((d) => d.keys).filter((k): k is KeySpec => typeof k === 'string');
    for (const key of ['F7', 'Shift+F7', 'Mod+S', 'F9', 'Mod+F2']) expect(keys, key).toContain(key);
    expect(SHIPPED.length).toBeGreaterThan(40);
  });

  it.each([true, false])('adds no key conflict to the shipped commands (macOS %s)', (isMac) => {
    const shipped = SHIPPED.filter((d) => !PINNED.some((p) => p.id === d.id));
    expect(findConflicts(asDefs(shipped), isMac)).toEqual([]);
    expect(findConflicts(asDefs([...shipped, ...PINNED]), isMac)).toEqual([]);
  });

  it('is declared by its owner, once, with the pinned key and title', () => {
    for (const pin of PINNED) {
      const found = SHIPPED.filter((d) => d.id === pin.id);
      if (pin.pending && found.length === 0) continue;
      expect(found, `${pin.id} is declared once, by ${pin.owner}`).toHaveLength(1);
      for (const d of found) {
        expect(d.file, pin.id).toBe(pin.owner);
        expect(d.keys, pin.id).toEqual(pin.keys);
        expect(d.title, pin.id).toBe(pin.title);
      }
    }
  });

  it('has a message for every pinned title and ribbon group', () => {
    for (const key of [...PINNED.map((p) => p.title), ...PINNED_GROUPS, ...PINNED_CATEGORIES]) {
      expect(hasKey(key), key).toBe(true);
    }
  });

  it('has a shortcut table (tests/runtime/lib/shortcuts.js) that is every default key the sources declare', () => {
    const declared = SHIPPED.filter((d) => d.keys !== undefined)
      .map((d): [string, string] => [d.id, typeof d.keys === 'string' ? d.keys : JSON.stringify(d.keys)])
      .sort((a, b) => a[0].localeCompare(b[0]));
    const table = [...(SHORTCUTS as ReadonlyArray<readonly [string, string]>)]
      .map((row): [string, string] => [row[0], row[1]])
      .sort((a, b) => a[0].localeCompare(b[0]));
    expect(declared).toEqual(table);
    // and every pinned key whose command is registered is in it
    for (const pin of PINNED) {
      if (pin.keys === undefined || (pin.pending && !SHIPPED.some((d) => d.id === pin.id))) continue;
      expect(table, pin.id).toContainEqual([pin.id, pin.keys]);
    }
  });

  it('builds the template commands from the template id (P3b prelude), and no source spells one out', () => {
    expect(templateCommandId(PROGRAM_START_TEMPLATE_ID)).toBe('insert.template:program-start');
    expect(templateIdOfCommand('insert.template:tool-start')).toBe('tool-start');
    expect(templateIdOfCommand('insert.template:Tool Start')).toBeNull();
    expect(templateIdOfCommand('insert.block:start')).toBeNull();
    // The ids come from the databases at run time, so a literal one in a contribution would be a
    // command that outlives its template.
    expect(SHIPPED.filter((d) => d.id.startsWith(TEMPLATE_COMMAND_PREFIX))).toEqual([]);
  });

  it('has no Phase 1 block command once the templates are in the Insert tab (AD-28; the deletion after P3.5)', () => {
    const files = readdirSync(CONTRIB).filter((f) => f.endsWith('.ts') && !f.endsWith('.test.ts'));
    if (!files.includes('templates.ts')) return; // until P3.5 lands, the blocks are still the Insert tab
    const spelled = files.filter((f) => readFileSync(join(CONTRIB, f), 'utf8').includes('insert.block:'));
    expect(spelled).toEqual([]);
    expect(files).not.toContain('blocks.ts');
  });

  it('has a row in the contributions README for every contribution file', () => {
    const readme = readFileSync(join(CONTRIB, 'README.md'), 'utf8');
    const files = readdirSync(CONTRIB).filter((f) => f.endsWith('.ts') && !f.endsWith('.test.ts'));
    expect(files.filter((f) => !readme.includes(`\`${f}\``))).toEqual([]);
  });
});
