# `src/lib/contrib` — one file per feature

A contribution is the only place a feature plugs into the app. Adding a feature never
touches the ribbon, the status bar, `+page.svelte` or any central list (plan AD-3).

`src/lib/app/contributions.ts` loads every `*.ts` in this folder with
`import.meta.glob(['../contrib/*.ts', '!../contrib/*.test.ts'], { eager: true })`, **sorted
by file name**, registers what the default export declares, and then calls `activate()`.
A contribution that throws
is logged and skipped, so one broken feature cannot take the window down.

## Shape

```ts
import type { Contribution } from '$lib/app/types';

export default {
  id: 'files',
  commands: [ /* CommandDef[] */ ],
  ribbon: [ /* RibbonItemDef[] */ ],
  ribbonGroups: [ /* RibbonGroupDef[] — a group that renders its own component */ ],
  panels: [ /* PanelDef[] — region 'left' | 'right' | 'bottom' | 'overlay' | 'banner' */ ],
  statusItems: [ /* StatusItemDef[] */ ],
  keybindingRemovals: [{ keys: 'F2', command: 'editor.action.rename' }],
  activate() {
    // Listeners, timers, the window title, …
    // Return a disposer; it runs when the app tears the contributions down.
    return () => { /* … */ };
  },
} satisfies Contribution;
```

`satisfies Contribution` (not `: Contribution`) keeps the literal types, so a typo in a
command id stays visible in this file.

## Rules

1. **One file per feature.** The file name is the feature name and, by convention, the
   contribution `id` and the i18n namespace: `contrib/files.ts` ↔ `i18n/en/files.ts` ↔
   keys `files.*`.
2. **Import services directly** (`import { files } from '$lib/app/fileOps'`). Do not reach
   for `$lib/app/context`: `ctx` exists only so the runtime harness can drive the app.
3. **Every string goes through `t()`** with a literal key, so `i18n/keys.test.ts` can scan
   it. `CommandDef.title` and `PanelDef.title` are i18n **keys**, not text — the renderer
   translates them. Script and profile labels are data and stay untranslated (AD-14).
4. **Command ids** are stable dotted names (`file.save`, `view.nextTab`). The palette
   action id is `gedit.<id>`. The ids and default shortcuts that are already assigned are
   listed in plan §7.11 — check it before inventing a new shortcut. A conflict is a
   `console.error`, and the runtime harness fails on unexpected console errors.
5. **Shortcuts** are `KeySpec` strings: `Mod+S`, `Ctrl+G`, `F7`, `Shift+F7`, `Mod+Alt+S`,
   `Mod+,`. `Mod` is Cmd on macOS and Ctrl elsewhere; `Ctrl` is always the literal Control
   key. Use `{ mac, other }` only when the two platforms really differ.
6. **`global: true`** means the window dispatcher also runs the command when focus is
   outside Monaco. Leave it off for commands that only make sense in the editor.
7. **`palette: false`** for a command that only wraps a Monaco action F1 already lists, so
   the palette shows no duplicates.
8. **`activate()` returns a disposer** for everything it installs. No global listener
   without one.
9. **Keep `activate()` cheap.** It runs during startup, before the first render. Anything
   slow belongs behind a command or a panel's own `onMount`.
10. **No Monaco import at module level.** Go through `$lib/monaco/editorService`; the
    Monaco bundle is loaded dynamically (see `monaco/core.ts`).

    A contribution that registers a *language provider* (hover, completion, symbols,
    folding) needs the Monaco namespace itself, and `await getMonaco()` from
    `$lib/monaco/setup` is the way to it: it is the same promise `EditorService` holds, so
    awaiting it inside `activate()` loads nothing early and nothing twice. What stays
    forbidden is a static `import … from '$lib/monaco/core'` (or from `monaco-editor`),
    which would put the editor in the initial bundle and evaluate it during prerender.
    `contrib/programMap.ts` and `contrib/assistant.ts` are the two examples.
11. **Icons go through `asIcon`** (`$lib/app/icons`), and are imported from
    `lucide-svelte/icons/<name>`, never from the `lucide-svelte` barrel:

    ```ts
    import Save from 'lucide-svelte/icons/save';
    import { asIcon } from '$lib/app/icons';
    // …
    { id: 'file.save', title: 'files.save', icon: asIcon(Save), run: … }
    ```

    lucide-svelte 1.0.1 still ships Svelte 4 class typings, so a bare `icon: Save` is a
    type error; `asIcon` holds that cast in one place (I1). The barrel costs seconds of
    vite transform in every test file that reaches a contribution.

## Test ids

Components a contribution registers carry the `data-testid` attributes of plan §7.9. They
are a contract with the runtime harness: renaming one breaks scenarios in `tests/runtime/`.

## Current files

Each row names the owning work package and the feature.

| File | Owner | Feature |
| --- | --- | --- |
| `assistant.ts` | WP3.6 | hover and completion providers over the code database |
| `backplot.ts` | after v1.2.0 | the Backplot panel (right region): the toolpath of the active program as lines, 2D for turning and 3D for milling, computed by Rust (`backplot_compute`, service `app/backplot.ts`, drawing `core/backplot`) only while the panel is on show; a click on a line goes to its block, the cursor line is highlighted, a caliper, and a "Not drawn" list; the Backplot ribbon tab (between NC and Tools): `view.toggleBackplot` and `backplot.refresh` (Update) in Panel, `backplot.rapids|points|vectors` in Show, `backplot.caliper` in Measure, `backplot.toggleMode|fit|viewTop|viewFront|viewSide|viewIso` in View, category Backplot, no keys; they drive the service's shared controls, which the panel's own buttons follow, and are enabled only while the panel shows a plot (Update: for any NC program, opening the panel first) |
| `bookmarks.ts` | WP4.4, P4.13 | `bookmark.toggle` / `next` / `prev` / `clear` and the F2 removals; P4.13: named bookmarks (`bookmark.rename`), `bookmark.addAllMatches`, the Bookmarks panel (left region) and `view.toggleBookmarks` (Edit tab group Bookmarks, View tab group Panels; no new key) (Phase 4, P4c) |
| `calculator.ts` | calculator step 1 | the calculator page (a page tab, `Contribution.pages`) and the calculator panel (right region, order 20): `calculator.open` and `calculator.clearTape` (Tools tab, group Calculator), `view.toggleCalculator` (View tab, group Panels); no keys (docs/planning/calculator.md) |
| `calculatorLink.ts` | calculator step 1 | between the program and the calculator: `calculator.sendSelection` (also in the editor's right-click menu, `CommandDef.contextMenu`), `calculator.insertResult`, `calculator.replaceSelection`, `calculator.calculateSelection`, `calculator.useState` (Tools tab, group Calculator; no keys); the work is in `app/calculatorLink.ts` |
| `channels.ts` | WP12.5 | multi-channel programs: channel status item, sync-point navigation (`Alt+F7`, `Shift+Alt+F7`, `Mod+Alt+P`), `channels.checkSync`, `channels.assign`, `channels.splitToDocuments`, the `togglePreserveCase` removal |
| `compare.ts` | WP2.5 | compare with a document, a file or the saved version (overlay) |
| `configuration.ts` | P4.36 | `config.export` and `config.import` (palette category Configuration; no key): the whole configuration folder as one zip, and a zip taken in after a preview of what it would change (the same actions as Settings ▸ Configuration); the zip is read, checked and written by Rust (`src-tauri/src/configzip.rs`), never extracted, and code in it needs the "I trust this file" tick (Phase 4, P4g; §6.9 rules 16–36) |
| `cursor.ts` | WP1.2 | cursor status item |
| `cycleForms.ts` | P3.5 | Edit Cycle: the form of the cycle at the cursor, or a new cycle, `nc.editCycle` (Insert tab, group Cycles; not in the Insert panel) (Phase 3, P3b; the prelude pinned it; engine `core/templates/cycleForm.ts`, P3.8) |
| `editing.ts` | WP4.4 | Edit-tab "Edit" and View-tab wrappers around Monaco actions |
| `encoding.ts` | WP1.6 | encoding and EOL status items and pickers |
| `externalChange.ts` | WP2.3 | the external-change banner and the poll |
| `files.ts` | WP1.6 | file commands, close guard, drag and drop, window title |
| `findInFolder.ts` | P4.28 | `search.findInFolder` (Edit tab, group Search, order 133; no key): the folder dialog, the form, then `folderSearch` (Rust walks the folder and sends each file's bytes); the files are read here with their own profile and the regular-expression guard; hits go to Results, a row opens its file through `folder_grant`; progress and Stop in the status bar (Phase 4, P4f; engine `core/folders/*`) |
| `help.ts` | WP2.4 | About and the shortcut reference |
| `layoutPersist.ts` | WP2.3 | restores `ui.layout` and then follows it |
| `inspector.ts` | P3.2b | the code inspector (left panel): `view.toggleInspector` (Mod+Alt+A), `inspector.editValue` (Phase 3, P3a; the prelude pinned them) |
| `insertPanel.ts` | after v1.2.0 | the Insert panel (left region, the tab after the Program Map): the active program's templates (and only them) in the groups of their database, Favorites first, the `toolbar` ones first in a group; a row runs `insert.template:<id>`; `view.toggleInsertPanel` (Insert tab, group Templates, and View tab, group Panels; no key) |
| `insertFile.ts` | P4.14b | `file.insertFile` and `file.appendFile` (File tab, group Insert; no key): one file from the dialog, read the way Open reads it, put in as one undo step and selected; the placement, the program-end warning and the Klartext numbering are `core/nc/insertFile.ts` (Phase 4, P4c) |
| `machineSelect.ts` | WP6.10 | machine status item and picker, `file.setMachine`, `machines.manage`, `machines.openFile` |
| `materials.ts` | calculator step 1 | `materials.manage` ("Edit Materials…", palette only, no key): Settings on the Materials page |
| `modal.ts` | P3.1 | starts the modal service (`app/modalService.ts`), which keeps the modal state of every open document for the inspector, the hover and the motion colors (Phase 3, P3a) |
| `motionColors.ts` | P3.7 | the motion colors beside every line that moves, `view.toggleMotionColors` (Phase 3, P3a; the prelude pinned it) |
| `navigation.ts` | WP3.5 | `nav.goto` (Ctrl+G), `nav.nextTool` / `nav.prevTool` (F7 / Shift+F7) |
| `ncBlockSkip.ts` | WP10.1 | NC tab "Block Skip": `nc.blockSkip.add` / `nc.blockSkip.remove` |
| `ncCleanup.ts` | WP4.3 | NC tab "Cleanup": spaces, empty lines, comments, case |
| `ncNumbering.ts` | WP4.2 | NC tab "Numbering": `nc.renumber`, `nc.removeBlockNumbers` |
| `renumberOthers.ts` | P4.20b | NC tab "Numbering": `nc.updateOtherReferences` (Update References in Other Documents…; no key; enabled while a list from the last Renumber Blocks is pending): rewrites the references into the renumbered program that other open documents of the dialect still hold, one confirmation, each document its own undo step, all or nothing (Phase 4, P4d; the prelude pinned it; service `app/renumberOthers.ts`, rules `core/transforms/otherReferences.ts`, P4.20a) |
| `openRequests.ts` | P4.29 | the files the system asks gEdit to open (a double-click or Open With; a second start of gEdit on Windows and Linux): listens for `gedit-open-requests`, asks `open_requests_ready` once after the listener is registered, opens the paths with `files.open` behind any open dialog and only after every contribution has activated, crash recovery has decided and the session restore has put up its front tab (independent of file-name order; `contributionsLoaded` in `app/contributions.ts`, `awaitSessionRestore` in `app/session.ts`), and says in one status line what was skipped; no command, no key (Phase 4, P4f; the checks and the grant are `src-tauri/src/open_requests.rs`, plan section 6.8.2 S7) |
| `palette.ts` | WP1.1 | `view.commandPalette` (F1) |
| `profileForm.ts` | P4.40 | `profile.editInForm` ("Edit Profile in Form", palette and a button per profile on Settings ▸ Profiles; no key): the profile of the active program when it is one of yours, a built-in one read-only; the form comes from `schemas/profile.schema.json`, saves through the file's document, shows a live preview on a sample program (Phase 4, P4h; model `app/profileForm.ts`) |
| `profileSelect.ts` | WP1.6 | dialect profile status item and picker |
| `programMap.ts` | WP1.5 | program map (left panel) |
| `quitGuard.ts` | WP6.5 | reports "any document dirty" to the macOS quit guard |
| `print.ts` | P4.15 | `file.print` (`Mod+P`) and `file.exportHtml` (File tab, group Print): the options form, then the hidden print view and the system print dialog, or a saved HTML file (Phase 4, P4c; engine `app/print.ts`, view `components/print/`) |
| `ranges.ts` | P4.14a | `edit.selectBlockRange` and `edit.deleteBlockRange` (Edit tab, group Block Range; no key): the range form with its remembered kind, the resolver in `core/nav/blockRange.ts` (Phase 4, P4c) |
| `readOnly.ts` | WP7.3 | `file.toggleReadOnly` and the read-only status item |
| `recent.ts` | WP2.3 | Recent dropdown, `file.openRecent`, `file.clearRecent` |
| `recovery.ts` | WP7.4 | crash-recovery snapshots, the restore dialog, `recovery.showPending` |
| `results.ts` | WP4.1 | the Results panel (bottom region) |
| `scripts.ts` | WP5.2 | the script UI: Scripts tab (own scripts, Manage incl. Add Folder and Add Demo Scripts), Built-in Commands group of the Tools tab (the eleven commands gEdit runs itself, written in Rust, no script file: Edit Script and Copy to My Scripts only say so; Copy works for package scripts), `script.*` commands, Output panel, status item |
| `search.ts` | WP11.1 | Edit tab "Search": `search.findAll` (Mod+Shift+F), `search.replace`, `search.wholeAddressInFind` |
| `segments.ts` | WP10.1 | `nav.selectToolSegment` (Mod+F7): select from one tool change to the next |
| `session.ts` | WP7.5 | session restore at start, and the per-file memory that follows the tabs; claims the restore at activation and marks it over in a `finally` (`claimSessionRestore` / `markSessionRestored`), which `openRequests.ts` waits on |
| `settings.ts` | WP2.7 | the settings dialog, `settings.open` (Mod+,), `profile.manage` (Settings on the Profiles page, no key; M13 integration), reload on save |
| `splitView.ts` | P4.21 | split view: `view.splitEditor`, `view.splitEditorDown`, `view.closeSplit` (View tab, group Editor; no key), `view.focusNextPane` / `view.focusPreviousPane` (`F6` / `Shift+F6`); the groups are `monaco/editorService.ts` (Phase 4, P4e; the prelude pinned them) |
| `channelPanes.ts` | P4.22b | the channel view: `channels.sideBySide` (NC tab, group Channels; no key) opens one pane per channel (sections of one program, or the open channel documents, the other channel files offered through the file dialog) lined up at the wait codes; the bar above the panes is a `banner` panel; the panes are `monaco/channelPanes.ts` (Phase 4, P4e) |
| `tabs.ts` | WP1.2 | next/previous/switch tab |
| `templates.ts` | P3.5 | the templates of the active document's effective database, `insert.template:<id>` per template (inserted from the Insert panel, the palette and completion; no ribbon button), `templates.insert` (Phase 3, P3b; the prelude pinned them) |
| `templateManager.ts` | P3.9 | the template manager and New Template from Selection: `templates.manage`, `templates.fromSelection` (Insert tab, group Manage) (Phase 3, P3b; the prelude pinned them) |
| `theme.ts` | WP2.6 | `view.setTheme`, `view.toggleDarkMode` (the button beside Theme and the sun or moon at the right end of the status bar; no key), the settings → editor-option bridge |
| `typing.ts` | WP13.4, P4.12 | upper-case typing and no join of two blocks (AD-30), `edit.toggleForceUppercase` (M13; P13 pinned it); P4.12: automatic space between words and the automatic block number on Enter, `edit.toggleAutoSpace` / `edit.toggleAutoNumber` (Edit tab group Typing; no key; engine `core/nc/{autoSpace,autoNumber,blockNumbering}.ts`) (Phase 4, P4c) |
| `userConfig.ts` | WP13.3 | the user's own profiles and code files: `profile.*`, `machines.import` / `machines.export`, the reload after a save in either folder (M13; P13 pinned them) |
| `view.ts` | WP1.5 | panel toggles |
