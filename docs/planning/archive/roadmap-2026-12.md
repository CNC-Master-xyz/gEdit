# Roadmap (as it stood on 2026-12-28)

> **Archived on 2026-12-28.** This is the roadmap of Phases 0 to 4, row by row, with the releases up to v1.2.0. It is kept as the record and is not updated. The living page is [the roadmap](../roadmap.md): it holds the status, every open item (Phase 5) and what is not planned. Where this page says "TODO.md", it means [the TODO list of 2026-12-28](todo-2026-12.md). The text is as it was written; only the relative links were corrected after the move.

A phased plan for a small team of part-time contributors. The phases are ordered by value for people who edit CAM output. Within a phase, items are listed roughly in build order. Dates are deliberately left out. A phase is done when its exit criteria are met, not when every item is finished.

Legend: size **S / M / L**, delivery **Core / Script / Monaco / Profile** (see [README](../README.md#conventions-used-in-these-documents)). Status in Phase 2: **shipped** (on `main`), **implemented** (built and tested, about to land on `main`), **planned** (a later Phase 2 milestone), **moved** (to Phase 3), **deferred** (moved to Phase 4 or the backlog), **cut** (no plan to build it). The milestones M6–M13 are those of [phase-2-implementation.md](../phase-2-implementation.md#6-milestones).

The open items and the decisions still to be made are collected in [TODO.md](todo-2026-12.md). How gEdit is built and why, with an index of the decisions and contracts the rows below cite, is in [architecture.md](../architecture.md).

## Status (2026-12-06)

- **Phases 0 to 4 are built.** **v1.2.0 is the first public release** and contains everything up to 2026-12-06 (the owner's decision of that day): Phase 4 (P4a to P4h) with the Wave X and Wave Y batches, the eleven built-in commands written in Rust with no shipped Python (the Python files were the test oracle until 2026-12-11), the demo scripts and **Add Demo Scripts**, the Backplot, the Insert panel and the eight-tab ribbon (see [After v1.2.0](#after-v120), whose heading is kept because the work was planned as coming after the release). v1.0.0 and v1.1.0 were tagged and never published. The owner's test of the release build holds the tag ([v1.2-finish.md](v1.2-finish.md), part B).
- **After v1.2.0:** the parts D1 to D6 of the finish plan (NC correctness, speed, code leftovers, tests and CI, items that wait on a fact, script ideas); splitting the user guide into more pages. The open items are in [TODO.md](todo-2026-12.md).
- **Proposed (2026-12-25, the owner):** five views of the program: path compare, the path coloured by a value, operation cards, a time strip and a setup sheet with a picture. Not designed and not scheduled; see [Views of the program](#views-of-the-program-proposed).
- **Proposed (2026-12-26, the owner):** a calculator for machinists that reads from the program and writes back to it, as a page in a tab and a small panel. Designed in [calculator.md](../calculator.md); step 1 is built and on `dev` since 2026-12-27 (pull request #19), not released; see [Calculator](#calculator-proposed).
- **Not planned** ([list below](#not-planned)): simulation, removal of material, DNC, program management, conversational formats, and native menus on Windows and Linux.

The history of each phase follows and is not rewritten; where a row says "planned" or "on `main` next", read the phase's own status line and this section.

## Phase 0: Foundation (done)

- Tauri 2 + SvelteKit app with a locally bundled Monaco (no CDN)
- Fanuc and Heidenhain Klartext highlighting (Monarch grammars), basic cycle completions
- Program map with tool calls and comments, click to jump
- Code blocks from JSON, inserted from the ribbon
- Python script runner: text on stdin, stdout and JSON shown in the output panel (replaced by the v2 script contract and removed at the end of Phase 1)
- Open / Save / Save As with unsaved-changes tracking and a close guard (including macOS Quit)
- Dialect detection on open (extension, then content), dialect selector, status bar with cursor info
- Platform-aware shortcut labels

The cleanup it left was done in Phase 1 (see [phase-1-implementation.md](../phase-1-implementation.md)):

| Item | Size | Link |
|---|---|---|
| Rewrite completion texts in English and move them toward the code database | S | [code-assistant](../code-assistant.md#dictionary-driven-completion) |
| Move document state out of `+page.svelte` into a document store (prepares tabs) | M | [editor-core](../editor-core.md#multiple-documents-in-tabs) |
| Test setup: fixture folder with sample CAM programs; unit tests for detection and program map | S | [dialect-profiles](../dialect-profiles.md#migration-steps) |
| CI builds for macOS, Windows and Linux; contributor guide; third-party license notices | S | [editor-core](../editor-core.md#about-and-licenses) |
| Keep UI strings in one place for later translation (rule for all new code) | S | [settings-ui](../settings-ui.md#internationalization) |

## Phase 1: MVP editor for CAM output (shipped)

Exit criteria: a user can open several posted programs, navigate them by tool and block number, clean up and renumber them, scale feeds and speeds, list the tools, compare with the previous version, and save without changing encoding or line endings. Python is only needed for the script features.

Status: shipped. Every row below exists, except what §10 of [phase-1-implementation.md](../phase-1-implementation.md) records as deferred. The exit scenarios pass on macOS; the last part of the exit condition, the owner's confirmation of the CI bundles on Windows and Linux, is still open.

| Area | Item | Size | Delivery |
|---|---|---|---|
| Editor | [Multiple documents in tabs](../editor-core.md#multiple-documents-in-tabs) | M | Core |
| Editor | [New untitled document](../editor-core.md#new-untitled-document), [close, close all, save all](../editor-core.md#close-close-all-save-all) | S | Core |
| Editor | [Open files](../editor-core.md#open-files) (multi-select, drag and drop, focus if already open) | S | Core |
| Editor | [Recent files](../editor-core.md#recent-files) | S | Core |
| Editor | [Encoding and line endings](../editor-core.md#encoding-and-line-endings) | M | Core |
| Editor | [External change detection](../editor-core.md#external-change-detection) | M | Core |
| Editor | [Go to line or block number](../editor-core.md#go-to-line-or-block-number) | S | Core |
| Editor | [Next and previous tool change](../editor-core.md#next-and-previous-tool-change) | S | Core |
| Editor | [Program map](../editor-core.md#program-map) from profile rules, plus quick outline, folding and sticky scroll | S | Core + Monaco |
| Editor | [Bookmarks](../editor-core.md#bookmarks): toggle, next/previous | M | Core |
| Editor | [Monaco features exposed](../editor-core.md#what-monaco-gives-us) in ribbon and command palette | S | Monaco |
| Editor | [About and licenses](../editor-core.md#about-and-licenses) | S | Core |
| Profiles | [Built-in profiles as JSON](../dialect-profiles.md#built-in-and-user-profiles) for Fanuc and Heidenhain | M | Core + Profile |
| Profiles | [Detection](../dialect-profiles.md#detection) and [outline runner](../dialect-profiles.md#outline-program-map) replace hardcoded logic | S | Core |
| Profiles | [Generated grammar and role colors](../dialect-profiles.md#tokenizer-and-colors) | M | Core |
| NC | [Transform framework](../nc-transformations.md#transform-framework) and [number formatting](../nc-transformations.md#number-formatting) | M | Core |
| NC | [NC tokenizer](../nc-transformations.md#nc-tokenizer-and-modal-interpreter) (TypeScript) | M | Core |
| NC | [Renumber blocks](../nc-transformations.md#renumber-blocks) (basic options), [remove block numbers](../nc-transformations.md#remove-block-numbers) | M | Core |
| NC | [Insert spaces](../nc-transformations.md#insert-spaces-between-words), [remove spaces](../nc-transformations.md#remove-spaces), [remove empty lines](../nc-transformations.md#remove-empty-lines), [remove comments](../nc-transformations.md#remove-comments), [convert case](../nc-transformations.md#convert-case) | M | Core |
| Assistant | [Hover explanations](../code-assistant.md#hover-explanations-for-codes) for codes and addresses | M | Core |
| Assistant | [Dictionary-driven completion](../code-assistant.md#dictionary-driven-completion) | S | Core |
| Compare | [Compare with an open document, a file or the saved version](../file-compare.md#compare-with-an-open-document-a-file-or-the-saved-version) using [Monaco's diff editor](../file-compare.md#what-monacos-diff-editor-provides) | S | Monaco + Core |
| Scripting | [Metadata header](../scripting.md#script-metadata-header), [parameters](../scripting.md#parameters), [context](../scripting.md#script-context), [output modes](../scripting.md#output-modes) | M | Core |
| Scripting | [Safe apply](../scripting.md#applying-results-safely), [timeout and cancel](../scripting.md#runtime-timeout-and-cancel), [security rules](../scripting.md#security), [script folders and menu](../scripting.md#script-folders-and-menu) | S | Core |
| Scripting | Bundled: [scale feed rates](../nc-transformations.md#scale-feed-rates), [scale spindle speeds](../nc-transformations.md#scale-spindle-speeds), [tool list](../nc-transformations.md#tool-list) | M | Script |
| Settings | [Storage layout](../settings-ui.md#storage-layout), [basic settings dialog](../settings-ui.md#settings-dialog) | S | Core |
| Settings | [Light/dark/system theme](../settings-ui.md#themes-and-colors), [default shortcuts](../settings-ui.md#keyboard-shortcuts), [window state](../settings-ui.md#session-and-state) | S | Core |

## Phase 2: Real CAM output, safely (done)

Status: **M13 on `main`; Phase 2 done** (2026-10-09). The exit criteria of §2.2 of [phase-2-implementation.md](../phase-2-implementation.md#22-phase-2-exit-criteria-testable) are checked by the cumulative runtime suite, with programs and golden results in `tests/fixtures/exit2/`. What was not built is listed under [What Phase 2 did not do](#what-phase-2-did-not-do). Release 1.0 (v1.0.0) was prepared on 2026-10-10: the tag is on `65d801a` and the release workflow built the draft, but v1.0.0 was **not published** (the owner, 2026-10-12): its draft was deleted that day and the tag stays as history. The first 1.x release is v1.1.0, after P4a (see [Releases](#phase-2-real-cam-output-safely-done)).

Exit criteria: users can open the real output of their posts in all six dialects of that phase (thirteen since the Okuma machining centre of [step D7.1](../more-dialects.md#d71-okuma-osp-machining-centre), Haas and Mazak of [step D7.2](../more-dialects.md#d72-haas-milling-and-mazak-eiaiso), Brother of [step D7.3](../more-dialects.md#d73-brother-and-hurco-nc) and Heidenhain DIN/ISO, in a first version, of [step D7.4](../more-dialects.md#d74-heidenhain-diniso) were added, and Mazak turning (G-code series T) and Fagor milling, both in a first version, of [step D7.7](../more-dialects.md#d77-the-manuals-of-2026-12-26)) and trust what the editor reads, check a program before it goes to the machine, shift an address value without corrupting cycle depths, compare re-posted programs without numbering noise, check that the wait codes of a multi-channel program match, and describe their own machines, dialects and codes. Fanuc lathe output and Okuma OSP and Sinumerik turning are supported; Sinumerik milling is added in M9. The testable version is §2.2 of [phase-2-implementation.md](../phase-2-implementation.md#22-phase-2-exit-criteria-testable), which also records the scope decision for every row below (§2.1) and what was deferred or cut (§11).

**Re-cut on 2026-09-30 (accepted 2026-10-01; [D69](../phase-2-implementation.md#101-decided-by-the-owner-2026-09-22)).** Reading the owner's real programs right had no milestone of its own, although every later feature (checks, extents, address arithmetic, compare) reads values; it now comes first, as M9. Address arithmetic needs only the Python interpreter that shipped in M6, and a Z shift is a daily task that can scrap parts on Klartext and Sinumerik cycle depths, so it moved to M10 beside the checks and extents. The code inspector, hover with modal context, the TypeScript modal interpreter and the templates help understanding and writing but do not make CAM output safer, so they moved to Phase 3. Nothing has been released yet, and Phase 2's exit was four large milestones away, so the plan now releases after each milestone (table below) and real use can steer the next one.

Status, milestone by milestone:

| Milestone | What it delivers | Status |
|---|---|---|
| M6 | The Fanuc lathe profile (G-code systems A and B), profile inheritance for the built-in profiles, machine configurations, the Python modal interpreter, reference-aware renumbering, lathe-aware bundled scripts, and the macOS quit guard | shipped |
| M7 | A backup before a save overwrites a file, crash recovery, session restore, per-file memory (cursor, bookmarks, a dialect or machine chosen by hand), read-only files and a lock per tab | shipped |
| Windows pass | One spelling per path, long file names in the backup history, Windows device names refused, an interpreter lookup that never takes the Microsoft Store placeholders; the Rust tests run on Windows in CI | shipped |
| M8 | Okuma OSP lathe and Sinumerik 840D turning: profiles, grammars and code databases, the Okuma unit systems as machine presets, the Sinumerik diameter default, and both dialects in the bundled scripts | shipped |
| [M9](../phase-2-implementation.md#m9-real-programs-read-right) | Real programs read right: a built-in Sinumerik milling profile, 5-axis and high-speed codes, the remaining tokenizer rules, per-machine `U`/`W` and tool-word choices, the values the editor reads wrong today, the detection leftovers and an automated check over the owner's local programs (exit X13) | shipped (on `main` since 2026-10-04; the Sinumerik milling profile is in v0.3.0) |
| [M10](../phase-2-implementation.md#m10-check-before-the-machine) | Check before the machine: block skip, selecting a tool segment, program checks, extents and address arithmetic (a shift that moves cycle depths with it, or refuses) | on `main` (2026-10-05); v0.4.0 is a draft |
| [M11](../phase-2-implementation.md#m11-compare-and-search) | Compare and search: review mode, merge in both directions, export, two files on disk; NC-aware search and replace; a regex help page | on `main` (2026-10-05); v0.5 follows |
| [M12](../phase-2-implementation.md#m12-multi-channel-programs) | Multi-channel programs: channels and wait codes in the machine configuration, the wait-code check, the map and tool list per channel, sync-point navigation, a one-way split into channel documents | on `main` (2026-10-08); v0.6 follows |
| [M13](../phase-2-implementation.md#m13-your-own-dialects-and-codes-and-the-phase-2-exit) | Your own dialects and codes, and the Phase 2 exit: user profiles and code files, the Profiles page, import and export of profiles and machines, typing options (upper case on every control) | on `main` (2026-10-09): user profiles and code files (two folders, a Profiles page, a test of a profile on the open program, reload on save, a profile of yours picked automatically only through rules it adds itself), machine import and export, and the typing options. **Phase 2 is done.** 1.0 follows the owner's bundle check |

Releases (accepted 2026-10-01; [D70](../phase-2-implementation.md#101-decided-by-the-owner-2026-09-22)). A tagged release follows each milestone that lands on `main`. A new CI release workflow builds the app for macOS, Windows and Linux on a version tag and attaches the bundles to a **draft** GitHub release; publishing it is the owner's call every time. Each release comes with a short owner checklist: open, edit, save byte-exact, the close guard, and one script with and without Python, on the three platforms. That checklist is also how the open Phase 1 exit check (the bundles on Windows and Linux) finally gets done; since 2026-10-12 that happens with v1.1.0.

**Superseded on 2026-10-17 (the owner): D70's release after each milestone no longer applies.** There are no incremental minor releases. The next public release is **v1.2.0** and it contains everything in [TODO.md](todo-2026-12.md): P4b, P4c, P4d, P4f, P4g, P4h, every backlog item and the owner's open reviews. Milestones still land on `main` one by one and the CHANGELOG's *Unreleased* entry grows until then; there are no dry-run builds per milestone, only one full local build and run at the end, then the tag. The release workflow, the draft and the owner's publishing stay as described above.

Decided by the owner on 2026-10-12: **v1.0.0 is never published**. It was built as a draft, the draft was deleted the same day, and the tag `v1.0.0` stays. The first 1.x release is **v1.1.0, after P4a**, with bug-fix round 1 and P4a; each later milestone that lands is the next minor version, a draft the owner publishes. (Superseded on 2026-10-17: the next release is v1.2.0, with everything in TODO.md.)

| Release | Contents | Status |
|---|---|---|
| v0.2 | M6–M8 with the fixes made since; the release workflow comes first (size S) | published |
| v0.3 | M9, with the Sinumerik milling profile | published |
| v0.4 | M10 | published |
| v0.5 | M11 | published |
| v0.6 | M12, the owner answers of 2026-10-07 and 2026-10-08 | not cut on its own: folded into 1.0 (owner decision of 2026-10-09, one release at the end) |
| 1.0 | M12, M12.5, M13, the Phase 2 exit, and Phase 3 (P3a, P3b); everything since v0.5.0 | tagged 2026-10-10 as v1.0.0 on `65d801a`; the release workflow built the draft with all its files; **never published** (the owner, 2026-10-12): the draft was deleted, the tag stays, and its changes ship in v1.1.0 |
| 1.1 | v1.0.0 (not published) with bug-fix round 1 (`71f38d7`, on `main`), then the docs check (`bc33039`) and the Sinumerik `SLOT2`/`CYCLE72`/`ADIS=` data (`9319959`), and P4a (translate, rotate, mirror) | P4a is on `main` (`733f2e1`); tagged 2026-10-17 as v1.1.0 on `315249a`; the release workflow built the draft with all seven files; waiting for the owner's installer check on the three platforms, then publish. **v1.1.0 stays unpublished** like v1.0.0 (the owner, 2026-10-17); the owner checks only the newest draft |
| 1.2 | **Everything in [TODO.md](todo-2026-12.md)** (the owner, 2026-10-17): P4e (split view, the channel view, Merge Channels Back, word marks, the aligned diff), P4b, P4c, P4d, P4f, P4g, P4h, the NC fix round, the Brand batch, every backlog item and the owner's open reviews | Wave X (P4b, P4c, P4d, backlog) built, reviewed and fixed (2026-10-22); **Wave Y (P4f, P4g, P4h and the Wave Y batches) built, reviewed and fixed on `v12/combine` (2026-10-28)**; next: the GitHub run, landing on `main`, one final local build and run (T046), the screenshots (T051), then the tag (the owner, T047); the owner checks only the newest draft; P4a's and P4e's manual checks are the checks of the phase plan §10 |

Row by row:

| Area | Item | Size | Delivery | Status |
|---|---|---|---|---|
| Profiles | [User profiles with `extends`](../dialect-profiles.md#built-in-and-user-profiles), [profile editor](../dialect-profiles.md#profile-editor) with pattern tester | M | Core | `extends` for the built-in profiles shipped (M6); user profiles with a lean editor (the JSON in a tab, a Profiles page, and a test of the profile on the open document) shipped (M13) |
| Profiles | [Editing options](../dialect-profiles.md#editing), [load and save formatting](../dialect-profiles.md#load-and-save-formatting), per-profile colors | S | Core | editing options shipped (M13); load and save formatting deferred (backlog); per-profile colors deferred (Phase 4) |
| Profiles | [Fanuc lathe child profile](../syntax/syntax-fanuc.md#41-profiles-the-same-code-means-different-things); Sinumerik and Okuma OSP profiles, grammars and code databases ([Sinumerik](../syntax/syntax-sinumerik.md), [Okuma](../syntax/syntax-okuma.md)) | L | Core + Profile | Fanuc lathe shipped (M6); Okuma and Sinumerik turning shipped (M8); Sinumerik milling shipped (M9, WP9.1, R2) in v0.3.0; Okuma milling shipped as its own dialect with [step D7.1](../more-dialects.md#d71-okuma-osp-machining-centre) (R9, under *Unreleased*) |
| Profiles | Real programs read right: 5-axis and high-speed codes, the remaining tokenizer rules, per-machine `U`/`W` and tool words, number classes, detection leftovers, and an automated check over the owner's local programs | L | Core + Profile | shipped (M9, v0.3.0); new in the re-cut |
| Machines | [Machine configurations](../../user/machines.md): how a control reads numbers (or its unit system), the G-code system, diameter programming and the power-on modes, with one machine chosen per document | L | Core + Profile | shipped (M6; the Okuma and Sinumerik data in M8); used by the checks and extents (M10), compare (M11) and channels (M12); import and export shipped (M13); the inspector follows in Phase 3 |
| NC | [Modal interpreter](../nc-transformations.md#nc-tokenizer-and-modal-interpreter) (TypeScript + `gedit_nc.py`) | M | Core + Script | Python shipped (M6); the TypeScript half is in the Phase 3 table |
| NC | [Reference-aware renumbering](../nc-transformations.md#reference-aware-renumbering) (pulled forward from Phase 3) | L | Core | shipped (M6) for references inside the program; `M99 P`, `M98 P… Q…` and references across files stay in Phase 4 |
| NC | [Renumber advanced options](../nc-transformations.md#renumber-blocks), [block skip](../nc-transformations.md#insert-and-remove-block-skip) | S | Core | advanced options deferred (Phase 4), except keeping the referenced numbers when block numbers are removed, shipped (M6); block skip implemented (M10, WP10.1) |
| NC | [Insert](../nc-transformations.md#insert-text-by-rule) / [remove text by rule](../nc-transformations.md#remove-text-by-rule), [batch replace](../nc-transformations.md#batch-replace-from-a-mapping-file), [address arithmetic](../nc-transformations.md#arithmetic-on-address-values), [character cleanup](../nc-transformations.md#character-cleanup) | M | Script | text by rule and batch replace deferred (backlog); address arithmetic implemented (M10, WP10.4, on the Python interpreter, with a parameter role for hole bottoms and a refusal for every cycle it cannot judge, R8); character cleanup cut, its reporting part is in the program checks (M10) |
| NC | [Split by tool](../nc-transformations.md#split-program-by-tool), [join programs](../nc-transformations.md#join-programs) | M | Script | deferred (backlog or Phase 4) |
| NC | [Extents](../nc-transformations.md#extents), [program checks](../nc-transformations.md#program-checks), [combined tool list](../nc-transformations.md#combined-tool-list) | M | Script | extents and program checks implemented (M10, WP10.2 and WP10.3); combined tool list deferred (backlog or Phase 4) |
| NC | [Multi-channel programs](../phase-2-implementation.md#m12-multi-channel-programs) (from the backlog): the channels and wait-code patterns of a machine in its configuration, a check that the wait codes of the channels match, the map and tool list per channel, sync-point navigation, a split into channel documents | L | Core + Script | shipped (M12), with the wait codes as a plain list per machine and presets marked *verify*; the side-by-side channel view is Phase 4 |
| Assistant | Hover with cycle parameters and modal context, the code inspector with value editing, parametric templates | M | Core | moved to Phase 3 (table below) |
| Editor | [NC-aware whole-address match](../editor-core.md#nc-aware-whole-address-match), [find-all results panel](../editor-core.md#find-all-results-panel), [search in open documents](../editor-core.md#search-in-all-open-documents), [replace into new document](../editor-core.md#replace-into-a-new-document) | M | Core | implemented (M11), with a replace count and word conditions (`S>2000`) |
| Editor | [Next and previous NC event](../editor-core.md#next-and-previous-nc-event), [bookmarks v2](../editor-core.md#bookmarks) (names, panel, persistence) | M | Core | bookmark persistence shipped (M7); names and panel deferred (Phase 4); NC event not built (the owner, 2026-10-12) |
| Editor | [Block range](../editor-core.md#select-or-delete-a-block-range), [tool segment](../editor-core.md#select-or-extract-a-tool-segment), [insert/append file](../editor-core.md#insert-file-and-append-file) | S | Core | selecting a tool segment implemented (M10, `Mod+F7`); the rest deferred (Phase 4) |
| Editor | [Read-only files](../editor-core.md#read-only-files), [backup and recovery](../editor-core.md#backup-on-save-and-crash-recovery) | S | Core | shipped (M7) |
| Editor | [OS file associations](../editor-core.md#os-file-associations) | S | Core | deferred (Phase 4) |
| Editor | macOS quit guard: Dock → Quit and logout stop at the unsaved-changes prompt (deferred from Phase 1) | S | Core | shipped (M6) |
| Editor | [Forced uppercase](../editor-core.md#forced-uppercase), [prevent joining blocks](../editor-core.md#prevent-joining-blocks) | S | Core | shipped (M13): letters typed in code are made upper case on every control (comments, strings and free text as typed), Backspace and Delete do not join two blocks of text, and a session switch |
| Editor | [Bundled user guide](../editor-core.md#bundled-user-guide), [regex help](../editor-core.md#regular-expression-help) | S | Core | in-app guide cut (the guide is `docs/user`); regex help is a page there, `docs/user/regex.md` (M11) |
| Compare | [Ignore options](../file-compare.md#ignore-options) via [review mode](../file-compare.md#nc-aware-review-mode), [word-level marking](../file-compare.md#word-level-marking) | M | Core | review mode implemented (M11), without a numeric tolerance (cut); word-level marking deferred (Phase 4) |
| Compare | [Merge in both directions](../file-compare.md#copy-differences-in-both-directions), [export differences](../file-compare.md#export-differences), two files on disk | M | Core | implemented (M11) |
| Scripting | [External commands](../scripting.md#external-commands) | M | Core | cut: a script can start a program itself |
| Settings | [Full settings dialog](../settings-ui.md#settings-dialog), [role color editor](../settings-ui.md#themes-and-colors), [session restore and per-file memory](../settings-ui.md#session-and-state), [profile import/export](../settings-ui.md#configuration-portability) | M | Core | session restore and per-file memory shipped (M7); the dialog grows by pages (Machines in M6, Profiles in M13), without a search box; import and export of profiles and machines shipped (M13); role color editor deferred (Phase 4) |

### What Phase 2 did not do

The exit criteria hold, and these things the original Phase 2 listed were moved or cut on purpose; §11 of [phase-2-implementation.md](../phase-2-implementation.md#11-deferred-or-cut-items-phase-2--phase-3-or-backlog) gives the reasons.

- **Moved to Phase 3:** the code inspector and editing values in it, hover with cycle parameters and modal context, the TypeScript modal interpreter, and parametric templates (exit criteria X7 and the templates half of X9).
- **Deferred to Phase 4** (the rows of the Phase 4 table): advanced renumber options, `M99 P` and cross-file references in reference-aware renumbering, word-level marking in compare, bookmark names and panel, selecting or extracting a block range, insert and append file, OS file associations, per-profile colors and the role color editor, and the **side-by-side channel view**.
- **Deferred to the backlog** (or to Phase 4, if asked for): insert and remove text by rule, batch replace from a mapping file, a combined tool list, split by tool and join programs, and load and save formatting.
- **Cut:** external commands (a script can start a program itself), a numeric tolerance in compare, an in-app copy of the user guide, character cleanup with transliteration tables, and a global viewer mode.
- **Not covered by a profile (then):** Okuma milling waited for a machining-centre programming manual (R9), and the user guide said its tool list was not reliable (manual check D3-3, 2026-10-25). Both are closed by [step D7.1](../more-dialects.md#d71-okuma-osp-machining-centre). The channel presets are generic and marked *verify*; the owner checks them on a real machine.

The release notes of 1.0 repeat this list.

## Phase 3: Understand and write (done)

Exit criteria: a user can put the cursor in any block and see what each word means and what is in force there (the code inspector), change a value from the inspector, read a cycle's parameters and the modal context in the hover, see at a glance how each line moves (motion colors), and insert parameterized templates in place of the old code blocks. The TypeScript modal interpreter gives the same answers as the Python one, line by line. These are exit criteria X7 (the inspector) and the templates half of X9 of the former Phase 2 plan, plus X14–X18 (hover, parity, motion colors, no regression within the budgets, cycle forms and the template manager); X9 keeps the user-profile and code-file half in Phase 2.

Status: **done (2026-10-10); the plan of record is [phase-3-implementation.md](../phase-3-implementation.md)**, with two milestones, both on `main`, reviewed and fixed: **P3a "Understand a block"** (on `main` 2026-10-09: P3.1, P3.2a/b, P3.3 and P3.7 with the user guide; two reviews, a skeptic pass and both fix batches; runtime suite 130 of 130 on the GitHub runner, run 37971477581) and **P3b "Write with templates"** (on `main` 2026-10-10: the prelude, P3.4 the engine, P3.6 the content of 49 templates for the six built-in sets, all still marked "review pending", P3.8 cycle forms, formulas and the engine of "from selection", P3.5 the Insert tab, completion and Edit Cycle, P3.5x the deletion of the Phase 1 blocks, P3.9 the template manager and New Template from Selection, with the user guide page [Writing with templates](../../user/templates.md); the NC review (17 findings), the code review (17), the skeptic pass (31 confirmed, 2 partly, none rejected), their fix batches and a fuzz review of the fast block-number scan; the harness scenarios of H3b and the 8 ms slices measured again; runtime suite 133 of 133 on the GitHub runner, run 38013719677). The owner's review of the template content is still to come (G10); the one release, v1.0.0, was prepared on 2026-10-10 as a draft and was not published (the owner, 2026-10-12); its changes ship in v1.1.0, after P4a. The designs that the Phase 2 plan kept for Phase 3 moved there.

| Area | Item | Size | Delivery | Plan | Status |
|---|---|---|---|---|---|
| NC | [Modal interpreter](../nc-transformations.md#nc-tokenizer-and-modal-interpreter), TypeScript half, matching the Python one on the shared goldens, line by line | M | Core | [P3a](../phase-3-implementation.md#p3a-understand-a-block): P3.1 | done: reviewed and fixed, on `main` |
| Assistant | [Code inspector panel](../code-assistant.md#code-inspector-panel), [edit values](../code-assistant.md#edit-values-in-the-inspector) | M | Core | P3a: P3.2a (reading a word, the rows, editing a value), P3.2b (the panel) | done: reviewed and fixed, on `main` |
| Assistant | [Hover with cycle parameters and modal context](../code-assistant.md#hover-explanations-for-codes) | S | Core | P3a: P3.3 | done: reviewed and fixed, on `main` |
| Profiles | Motion-mode line coloring from the modal interpreter ([tokenizer and colors](../dialect-profiles.md#tokenizer-and-colors)): a colored mark beside each line that moves (rapid, straight, arc, thread, cycle), with a setting | M | Core | P3a: P3.7 | done (AD-34): reviewed and fixed, on `main` |
| Assistant | [Parametric templates](../code-assistant.md#parametric-templates), [placeholders](../code-assistant.md#placeholders), [file-based templates](../code-assistant.md#template-files-and-management): the engine | M | Core | [P3b](../phase-3-implementation.md#p3b-write-with-templates): P3.4 | done (AD-37, AD-38): the engine, the file format, 8 ms index slices; reviewed and fixed, on `main` |
| Assistant | [Templates in completion](../code-assistant.md#templates-in-completion) and in the Insert tab, in place of the blocks JSON | M | Core | P3b: P3.5, then P3.5x deletes the blocks | done: the Insert tab by template group with Favorites, completion on an empty line, the palette, Edit Cycle; the blocks are deleted; reviewed and fixed, on `main` |
| Assistant | Template content for the built-in dialects, marked "review pending" until the owner's review | M | Profile | P3b: P3.6 | done: 49 templates in the six built-in sets, mill and lathe sets apart, all still marked "review pending"; reviewed and fixed, on `main`; the owner's review (G10) follows |
| Assistant | [Cycle forms](../code-assistant.md#cycle-forms), [formula parameters](../code-assistant.md#formula-parameters), [template manager UI and create from selection](../code-assistant.md#template-files-and-management) | M | Core | P3b: P3.8 (cycle forms, formulas, the engine half of "from selection"), P3.9 (the manager) | done (X18): Edit Cycle, formula fields, the manager with save through the file's document, New Template from Selection; reviewed and fixed, on `main` |
| Profiles | Form-generated profile editor with a live preview, beside the template manager UI ([phase-2-implementation.md §11 item 1](../phase-2-implementation.md#11-deferred-or-cut-items-phase-2--phase-3-or-backlog); D40) | M | Core | not in P3b (the session plan has the template manager only; [Phase 3 plan §9](../phase-3-implementation.md#9-owner-decisions-and-defaults) item 9) | deferred (Phase 4) — built in P4h (P4.40) |

### Bug-fix round 1 (done, no release)

Status: **done and on `main` (2026-10-10, `71f38d7`; CI and the runtime suite, 149 of 149 scenarios, green on `main`); the plan of record is [bugfix-round-1.md](bugfix-round-1.md).** Between Phase 3 and the release the owner asked for the known bugs and risks to be fixed first. The round is not a phase and adds no feature row: it fixed the items of the "Bugs and risks" part of [TODO.md](todo-2026-12.md) (data safety, scripts and platform, performance, NC correctness, UI), filled the Fanuc, Sinumerik, Klartext and Okuma code databases from the control manuals (every new entry marked for the owner's review), re-cut the ribbon into seven tabs, and was checked by an NC review, a code review and a skeptic pass with their fix batches. It is on `main` under *Unreleased* in the [CHANGELOG](../../../CHANGELOG.md); v1.0.0 was not published (the owner, 2026-10-12), and the round ships in v1.1.0, after P4a. What it left is in the backlog below and in [TODO.md](todo-2026-12.md).

## Phase 4: Comfort and geometry

Exit criteria: geometry transforms and cycle expansion work reliably on the fixture set, and the editor has the comfort features long-time users expect. This was Phase 3 before the re-cut of 2026-09-30.

Status in short (2026-12-06): **all eight milestones, P4a to P4h, are built, reviewed and fixed** (P4a, P4e and the Wave X and Wave Y milestones on `main`) and ship in v1.2.0; the transforms and the expansion are built-in Rust commands since 2026-12-05/06. The long paragraph below is the status as it stood on 2026-10-29 and is kept as written.

Status: **plan of record since 2026-10-12 ([phase-4-implementation.md](../phase-4-implementation.md)); the owner's answers to its 25 questions are in. P4a (translate, rotate, mirror on a shared path tracker) is on `main` (`733f2e1`, 2026-10-17) and released as v1.1.0 (the draft is built; the owner's installer check is open). P4e (split view, the channel view, Merge Channels Back, word marks and the aligned diff) is on `main` (`1c131ba`, 2026-10-17; runtime suite 154 of 154) ([P4e](../phase-4-implementation.md#p4e-side-by-side), the fixes in [§7 #451–#472](../phase-4-implementation.md#7-where-phase-4-deviated-from-the-contracts)). The order from here (the owner, 2026-10-17): no incremental releases, v1.2.0 contains everything in TODO.md. P4e lands; then the triage of every TODO item (the owner approves it), in parallel the owner's checklist pages (the G10 reviews, machine facts, manual checks) and the Brand batch (gEdit's look follows peterbuilds.dev, a new app icon the owner approves first); the owner approved the triage on 2026-10-17 ([v1.2-triage.md](v1.2-triage.md); the answers are in [phase-4-implementation.md §9](../phase-4-implementation.md#9-owner-decisions-and-defaults)); a **pre-wave step** beside the Brand batch (the NC fix round with its own NC review and skeptic: the taper `R` of `G90`/`G92`/`G94`, the Klartext plane lengths, the follow-up of NC-3, the all-zero `PLANE SPATIAL … TURN`; the fuzz review of the transforms); then **Wave X** (P4b, P4c and P4d side by side, with backlog batches in untouched areas; P4b's prelude branches from the NC fix round and starts with extracting `_nc_run.py`, CODE-6), then **Wave Y** (P4f, P4g, P4h), then one final local build and run and the tag v1.2.0.** **Wave X status (2026-10-22): built, reviewed and fixed on `v12/wave`:** P4b (drilling cycles and time: Expand Drilling Cycles, Statistics and Time, Motion and limits), P4c (editor comfort: auto-space, the automatic block number, bookmark names and panel, block range, Insert File and Append File, printing) and P4d (the advanced renumber options, references across programs, Update References in Other Documents), the backlog batches, the combined review of the wave (NC, code, skeptic) with its fix batches and the owner's answers of 2026-10-19 to 10-22; late in Wave X: the regular-expression guard in a background reader (T171, T227), the two-pane rows of `p4-perf` (T035), the IS-A preset and the Point-less feeds option (T083, T084); then Wave Y (P4f, P4g, P4h and the left-overs in [TODO.md](todo-2026-10.md#wave-y--later-left-over-from-wave-x)). **Wave Y status (2026-10-29): built, reviewed and fixed on `v12/combine` (round Y review fixes included):** P4f (Find in Folder, file associations and one running instance, a machine for a folder, channel files on disk, the job list and a check that follows jumps), P4g (your own keys, packages, Export and Import Configuration, the settings search, the language setting), P4h (the schemas, the profile form, role colours, `tabWidth` and `rulers` per profile, the Numbers table, extra axes and builder codes) and the Wave Y batches (BL-NC-data, BL-NC-scripts and the feed marker, BL-templates-data, BL-perf-python, BL-NC-geometry with its skeptic fixes, the Okuma plane codes, BL-docs), each with its reviews, skeptic and fix batches; the runtime suites `p4f`, `p4g` and `p4h` are written (190 scenarios) and run only on GitHub. Next: the GitHub run, landing on `main`, the final build (T046), the screenshots (T051) and the tag (the owner, T047). Cut by the owner on 2026-10-12: next and previous NC event, the channel sync timeline, moving the configuration folder (see [Not planned](#not-planned)). Closed: the `toolWord` variant.

| Area | Item | Size | Delivery |
|---|---|---|---|
| NC | [Translate](../nc-transformations.md#translate-coordinates), [rotate](../nc-transformations.md#rotate-coordinates), [mirror](../nc-transformations.md#mirror-coordinates) (with a Z mirror for the counter spindle on a lathe) | L | Script |
| NC | [Expand drilling cycles](../nc-transformations.md#expand-drilling-cycles), [statistics and time estimate](../nc-transformations.md#statistics-and-time-estimate) | M | Script |
| Compare | [Aligned NC-aware diff with merge](../file-compare.md#aligned-nc-aware-diff-with-merge) (decided in, owner 2026-10-12), [word-level marking](../file-compare.md#word-level-marking) | L | Core — built in P4e (P4.24, P4.25) |
| Editor | [Split view](../editor-core.md#split-view) (built in P4e, P4.21), [printing](../editor-core.md#printing), [find files in folders](../editor-core.md#find-files-in-folders) | M | Core — Find in Folder built in P4f (P4.28) |
| Editor | [Channel view](../phase-2-implementation.md#11-deferred-or-cut-items-phase-2--phase-3-or-backlog): the channels of a program in parallel editable panes, lined up at their wait codes (deferred from Phase 2's multi-channel milestone) | L | Core — built in P4e (P4.22) |
| Editor | [Auto-space while typing](../editor-core.md#auto-space-while-typing), [automatic block number on Enter](../editor-core.md#automatic-block-number-on-enter) | M | Core |
| Editor | [Bookmark names and panel](../editor-core.md#bookmarks), [block range](../editor-core.md#select-or-delete-a-block-range), [insert/append file](../editor-core.md#insert-file-and-append-file), [OS file associations](../editor-core.md#os-file-associations) | M | Core — file associations and one instance built in P4f (P4.29) |
| NC | [Renumber advanced options](../nc-transformations.md#renumber-blocks); `M99 P`, `M98 P… Q…` and cross-file references in [reference-aware renumbering](../nc-transformations.md#reference-aware-renumbering) | M | Core |
| Scripting | [Script packages](../scripting.md#plugins) enable/disable, per-script shortcuts | S | Core — built in P4g (P4.35) |
| Settings | [Keyboard shortcut customization](../settings-ui.md#keyboard-shortcuts), [full config export/import](../settings-ui.md#configuration-portability), [UI translations](../settings-ui.md#internationalization) | M | Core — built in P4g (P4.34, P4.36, P4.37) |
| Settings | Per-profile colors and the [role color editor](../settings-ui.md#themes-and-colors), a settings search box, JSON Schemas for profiles and machines | M | Core — built in P4g (search) and P4h (P4.39, P4.41) |
| Profiles | Form-generated profile editor with a live preview (D40; moved from Phase 3 by the P3b prelude, 2026-10-09) | M | Core — built in P4h (P4.40) |
| Profiles | Per-profile `tabWidth` and `rulers` (§11 item 21; the completion mode, the hover delay and modifier modes and a recently-used switcher are cut, the owner, 2026-10-12) | S | Core — built in P4h (P4.42) |
| Machines | The later machine parameters (§11 item 26): folder-to-machine rules, machine limits (top spindle speed, travel) used by the program checks, per-block parameter units (`G76` `P`), editing per-class number input in the dialog (or when asked for) | M | Core + Profile — folder rules built in P4f (P4.30a), the Numbers table, extra axes and the block-aware `G76` `P` in P4h (P4.43) |
| Editor | Multi-channel, the rest (§11 item 28): merging a split channel document back into its source (built in P4e, P4.23), channel-aware compare and search scope, writing the split channels to disk, a check that follows jumps, folder-aware sibling lookup, and sync presets per control | L | Core — built in P4f (P4.30b, P4.31, P4.32); sync presets per control: no new data (Q4f-6) |

Reference-aware renumbering, once a Phase 3 row, was pulled forward and shipped in Phase 2 (M6). The Phase 2 rows marked "deferred (Phase 4)" are in this table; §11 of [phase-2-implementation.md](../phase-2-implementation.md#11-deferred-or-cut-items-phase-2--phase-3-or-backlog) lists them with the reasons.

## After v1.2.0

Status: **built on `dev` (2026-12-06) and part of v1.2.0** (the owner's decision of 2026-12-06: v1.2.0 contains everything up to that day). Planned as work for a release after v1.2.0, which is why the heading says so. What does come after v1.2.0 is in [Status](#status-2026-12-06) above.

| Area | Item | Size | Delivery | Status |
|---|---|---|---|---|
| Editor | [Backplot](../backplot.md): the toolpath of the active program as lines in a panel in a new right region, 2D for turning and 3D for milling, tool vectors, a caliper, a link with the editor, and a list of what is not drawn | L | Core | built on `dev` (2026-12-06), in v1.2.0 |
| Scripting | The eleven bundled commands as built-in commands in Rust (the crate `gedit-nc`), without Python; no script files and no library shipped; demo scripts and **Add Demo Scripts** for the user's own Python scripts (the owner, 2026-12-06) | L | Core | built on `dev` (2026-12-06), in v1.2.0 |

**Scripting, 2026-12-06.** The Python scripts that used to ship with the app (`src-tauri/resources/scripts/`) were replaced by the built-in Rust commands of the crate `gedit-nc`, on the owner's decision that gEdit no longer ships Python scripts and leaves Python entirely to the user. The eleven commands keep their place, forms and results; the Python library `gedit_nc` is no longer provided, gEdit sets no `PYTHONPATH`, and a user script gets the program on stdin and the JSON context file named by `GEDIT_CONTEXT`. The contract of [scripting.md](../scripting.md) is otherwise unchanged. The old Python files moved to `tests/python/oracle/` and were not shipped. They stayed as the test oracle that the Rust crate was held equal to. On 2026-12-11 the oracle was retired: its answers are recorded fixtures that the crate's tests replay, and the Python is deleted (AD-60 in [architecture.md](../architecture.md), candidate 2 of [deepening.md](../deepening.md)). Rows above that name a script file (`extents.py` and the like) describe how the feature was first built.

## Views of the program (proposed)

Status: **on the roadmap since 2026-12-25 (the owner); not designed, not scheduled, not started.** Five features that show a program as a picture. They build on what exists: the segments of the [Backplot](../backplot.md), the compare, and the lengths and times of [Statistics and Time](../nc-transformations.md#statistics-and-time-estimate). No design note is written yet; each row gets one before it is built. The sizes are first guesses.

| # | Area | Item | Size | Delivery | Builds on |
|---|---|---|---|---|---|
| 1 | Backplot, Compare | **Path compare:** two versions of a program overlaid in the Backplot, the unchanged path grey, the removed path red, the added path green. A click on a difference jumps to that place in the compare. For a program that was posted again, where the text diff is thousands of lines and the picture shows that one pocket moved | L | Core | The Backplot, [the aligned diff](../file-compare.md#aligned-nc-aware-diff-with-merge) |
| 2 | Backplot | **Path coloured by a value:** the path coloured by tool, feed, spindle speed or time, with a legend. A feed that is out of line shows as one line of another colour | M | Core | The Backplot. A segment carries its tool today; feed, speed and time are new fields of [the data contract](../backplot.md#the-data-contract-in-brief) |
| 3 | Panels | **Operation cards:** a panel with one card per tool: a small picture of that tool's path, its time and its feed range. A click shows only that tool in the Backplot and moves the editor to it | M | Core | The Backplot, Statistics and Time, the [tool list](../nc-transformations.md#tool-list) |
| 4 | Editor | **Time strip:** a bar over the whole program where width is machining time, not the number of lines, coloured by tool. A click jumps to that place in the program | M | Core | Statistics and Time, which gives the times per tool today |
| 5 | Output | **Setup sheet with a picture:** one page to print, with the picture of the path, the tool list, the extents and the time per tool | M | Core | The Backplot, the tool list, [Extents](../../user/scripts.md#extents), Statistics and Time, [printing](../editor-core.md#printing) |

The numbers are those the items had when they were proposed, not a build order. A sensible order starts with 2: it is the smaller one, and 1 and 2 both change only how the segments are coloured. 3 and 4 use the time that 2 adds to a segment.

Open points, for the design notes:

- **How two programs are matched for the path compare:** by geometry with a tolerance, by the lines the aligned diff pairs, or both.
- **Time without machine data:** a time needs the machine's Motion data. Where it is not set, there is no colour by time, no time on a card and no time strip, and a note says which value is missing. gEdit never makes a number up.
- **The limits of the Backplot apply to all five:** one channel at a time, subprogram calls are not followed, and what is not drawn is listed and not guessed.
- **A tool moving along the path** is not part of this. Animation stays in [Not planned](#not-planned).

Two backlog items overlap and stay in the backlog until these are designed: the operation cards give the outline by tool without keywords in comments, and the setup sheet is the template-based tool list and setup sheet output with a picture.

## Calculator (proposed)

Status: **on the roadmap since 2026-12-26 (the owner); designed in [calculator.md](../calculator.md). Step 1 (1a to 1d) is built and on `dev` since 2026-12-27 (pull request #19), not released; steps 2 and 3 are not started.** A calculator that knows the program: it reads the state at the cursor and reads a number the way the machine does, and it writes a result back as an NC word. A full page in a tab of its own, a small panel beside the editor, and **Send Selection to Calculator** in the right-click menu. The sizes are first guesses.

| Step | Item | Size | Delivery | Builds on |
|---|---|---|---|---|
| 1a | The engine and the tape, the panel, and the page as a new kind of tab | L | Core | The [formula parameters](../code-assistant.md#formula-parameters) of the templates. A tab that is no document is new |
| 1b | Send Selection, Insert, Replace, Calculate Selection, Use State at Cursor | M | Core | The state at the cursor, the [number reading](../../user/machines.md#the-three-ways-a-control-reads-a-number) of the machine |
| 1c | Cards as data files and the first cards (speed, feed, tapping, triangle, taper, units), with the limit flag | M | Core | The template forms, the machine's [limits](../../user/machines.md#motion-and-limits) |
| 1d | Power and torque: a Materials page in the settings with a starter list marked *verify*, and spindle power, torque and efficiency as optional machine settings | M | Core | The settings pages, the machine's limits |
| 2 | The check of a block and a table per tool, the geometry cards, arcs and two blocks from the selection, the caliper link, a factor handed to the scale commands | L | Core | The [tool list](../nc-transformations.md#tool-list), the path tracker, the [Backplot](../backplot.md) |
| 3 | An editor for a user's own cards, and the first standard tables (ISO fits, thread series) | M | Core | The card format of step 1c |

The owner's decisions of 2026-12-26, what step 1 built differently and the open points are in the design note. The starter list names its source; the owner has not yet confirmed that it may be named.

## Backlog (unscheduled)

Good candidates for contributed scripts. See [nc-transformations backlog](../nc-transformations.md#backlog).

- Chart of axis positions and feed over the program
- Apply a tool radius offset to the path
- Klartext ↔ ISO and ISO ↔ ISO conversion for simple motion code
- Template-based (HTML) tool list and setup sheet output
- Multi-level outline from keywords in comments (tool → operation → step)
- Illustrations for templates and cycle parameters
- Findings from check scripts shown as editor markers while typing (live lint)
- A Klartext comment toggle that puts the `;` after the block number (the owner, 2026-10-08)
- The backlog stays out of v1.2.0 (the owner, 2026-10-17); R9 and R10 below wait on a fact only the owner can supply and stay here: nothing arrived by Wave Y, so T089, T100, R9 and R10 are one backlog milestone, *Okuma machining-centre profile* (the owner, 2026-10-27).
- R9, an Okuma machining-centre profile: **done** (2026-12-25), as [step D7.1 of the plan for more dialects](../more-dialects.md#d71-okuma-osp-machining-centre), written from the OSP-P200M programming manual. What the commands still refuse or miss there is listed in [the user guide](../../user/dialects.md#what-the-commands-do-not-do-on-this-dialect). OSP-P300 machining centres stay open ([source review §5](source-review-2026-09.md#5-roadmap-proposals)).
- R10, Klartext's Q-parameter feeds: when a real program shows such a feed (moved here from the open questions on 2026-10-08). The function feeds that R10 also named (`M128 F`, `M140 F`, `PLANE F`, cycle 19's `F`) were done in [bug-fix round 1](bugfix-round-1.md): they are no path feeds for Scale Feed, the tool list or the state
- Insert and remove text by rule, and batch replace from a mapping file (deferred from Phase 2; good first contributed scripts)
- A combined tool list over several channel files, and split by tool and join programs (deferred from Phase 2; they need scripts that take several documents, the `documents: all-open | pick` of P1 D16)
- Load and save formatting per profile (deferred from Phase 2)

Splitting multi-channel lathe programs by channel and checking their wait codes moved into Phase 2 and shipped there (M12). The Phase 2 rows marked "deferred (backlog)" joined this list when Phase 2 closed.

## Not planned

Out of scope for gEdit for now. We may revisit them later, but no design work is planned.

- **Native application menus on Windows and Linux:** the ribbon and the command palette carry every command, and macOS keeps its menu (the owner, 2026-12-06; it was a backlog item since 2026-10-08).
- **Toolpath display and simulation:** animation, material-removal simulation, comparison against a design model, machine kinematics and collision checks, machine and tool geometry libraries, simulation setup data (stock, fixtures, tool dimensions), toolpath export to drawing formats. The backplot itself, the tool path as lines, was moved to planned work by the owner on 2026-12-06 and is built (see [After v1.2.0](#after-v120)); what stays out is everything listed here, and with it the removal of material, stock and fixtures, tools drawn to size, the moves to and from the tool change and anything in the machine coordinate system.
- **Machine communication (DNC):** sending and receiving programs over serial lines, network or FTP transfer, and transfer monitors.
- **Program management:** program databases with machine assignment, revision servers, check-in/check-out, and ERP/PDM integration.
- **Conversational and proprietary formats:** conversational shop-floor formats and viewers for them, and machine-builder-specific cycles. gEdit ships no wait-code (sync) set of any machine builder either. The channel and wait-code patterns of your own machines, on the other hand, are a supported machine setting that you write yourself (built in M12; the presets are generic and marked *verify*), and your own M codes go in a code file of your own (M13).
- **Legacy conveniences:** line-printer output, punched-tape length display, serial print statements for data collection, launching the OS calculator (a calculator of gEdit's own is proposed, see [Calculator](#calculator-proposed)), auto-exit when idle, lock files for concurrent access, a settings password, warning sounds, and virtual space past the line end.
- **Cut from Phase 4 (the owner, 2026-10-12):** next and previous NC event, the channel sync timeline, and moving the configuration folder (export and import of the whole configuration are built).
- **Cut from Phase 2:** external commands (a script can start a program itself), a numeric tolerance in compare, an in-app copy of the user guide, character cleanup with transliteration tables, and a global viewer mode (cut by the owner, 2026-10-08).
- **Closed in the v1.2.0 triage (the owner approved the triage on 2026-10-17; the row numbers are in [the triage](v1.2-triage.md)).** Each with its reason:
  - A per-machine setting for the coordinate system of tool centre point control (T020): on the owner's 5-axis machines the program coordinates turn with the table (review answer Q-A, 2026-10-16), and no machine is known that differs.
  - A tool-word variant for a short Fanuc `T` word (T088): by decision D49 and Q4-20, a short word is the station alone.
  - One program-map item per line for Okuma, so `NEND M02` is listed as the end (T091): by decision ([syntax-okuma §8](../syntax/syntax-okuma.md)).
  - Okuma program names read up to 16 characters everywhere (T092): by decision; lenient, not wrong.
  - Sinumerik GUD variables (T122): their declarations live in GUD files gEdit does not read, so `unknown` is the safe answer.
  - The Siemens turning profile's exclusion of `Y` words reading a header-less mill-turn program as a lathe (T128): accepted at M12.5; it is flagged as uncertain, and nothing in such a program tells the two apart.
  - The six reasoned differences between the highlighting grammar and the tokens, stacked skip marks before `DEF` and a `DEF` name used on a later line (T130): by design, each pinned by a waiver in `differential.test.ts` (the owner, 2026-10-17).
  - The comment mask for Klartext `text` tokens (T131): no real program has shown a problem.
  - Backup expiry that is careful on purpose (T133): by design, bug-fix round 1 §4; the safe direction.
  - Reordering the built-in rows in the template manager (T151): the owner does not want it (2026-10-17).
  - Lines wider than about 300 characters cost replay time linearly (T168): within the budget; no real line is over 1,000 characters (M12-4).
  - Typing at 300,000 lines waits for at most one 8 ms index slice (T169): within the budget; the longest stall measured by H3b is 39 ms.
  - M12's NC-15, "needs one manual sentence" (T173): the finding was never recorded anywhere; closed by the owner (2026-10-17).
  - M13 CODE-15 (T229) and CODE-18 (T230): only plausible (the skeptic), left optional at M13; no defect recorded.
  - M13 NC-14(b), an imported `defaults[profileId]` not checked against the machine's profile chain (T231): no defect, `compatible()` ignores it.
  - M13 H13a-6 (T232): left optional on purpose; no content recorded.
  - M13 `syncRowsOf` caching by the set object alone (T233): harmless while a machine change always yields a new set.
