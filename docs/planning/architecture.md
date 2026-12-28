# How gEdit is built and why

A summary and an index of the architecture, written on 2026-12-06 for a new contributor or for the owner a year from now.

> **What this page is, and is not.** It is an **index and a summary**, never a replacement. The four phase plans ([P1](phase-1-implementation.md), [P2](phase-2-implementation.md), [P3](phase-3-implementation.md), [P4](phase-4-implementation.md)) hold the full text of every decision and contract, and the source code, the tests and the data cite them by id: `AD-n` (an architecture decision), `plan §7.x` and `§6.x` (a contract), `#n` (a recorded deviation), `WP` and `P4.n` (a work package). The ids on this page are the original ones, exactly; nothing is renumbered, and the plans are not moved, merged or rewritten. Where this page and a plan differ about **the present**, this page and the code are right (a decision that was later reversed says so below, with its date); where they differ about **what was decided and why**, the plan is right. For what the program does today, read the [user guide](../user/README.md).

The sections: [1. The architecture as it is now](#1-the-architecture-as-it-is-now), [2. Index of the architecture decisions AD-1 to AD-60](#2-index-of-the-architecture-decisions-ad-1-to-ad-60), [3. Index of the contracts](#3-index-of-the-contracts), [4. The other ids the code cites](#4-the-other-ids-the-code-cites), [5. Where to look](#5-where-to-look).

## 1. The architecture as it is now

gEdit is a desktop editor for NC programs (Fanuc-style ISO code, Heidenhain Klartext and DIN/ISO, Okuma OSP, Siemens Sinumerik, Fagor) built as a **Tauri 2** app: a small **Rust** shell around a **SvelteKit/TypeScript** application that hosts the **Monaco** editor. Everything the editor knows about a control is **data** (JSON profiles, code databases, machine configurations); the NC commands run in a **Rust crate** of their own; the user's own scripts are **Python** run as a separate process. It works offline, ships no Python and has no network code.

```
 webview (SvelteKit, static)                         Rust (src-tauri)
 ┌──────────────────────────────────────────┐        ┌─────────────────────────────────────────┐
 │ contrib/   one file per feature          │        │ lib.rs  plugins, commands, macOS menu   │
 │ components/ shell, panels, dialogs       │ invoke │ files, config, state, machines, session │
 │ app/       services (files, modal, ...)  │◄──────►│ backup, recovery, userfiles, packages   │
 │ stores/    svelte/store state            │ (typed │ configzip, keybindings, folders,        │
 │ monaco/    the only code that talks to  │  wrap- │ open_requests, quit (macOS)             │
 │            Monaco                        │  pers  │ scripts/ header, discovery, runner      │
 │ core/      pure TypeScript, node-tested  │ in     │ backplot_compute                        │
 │ data/      profiles/*.json, codes/*.json │ plat-  │        │ in-process                     │
 │ platform/  commands.ts (all invokes)     │ form/) │        ▼                                │
 └──────────────────────────────────────────┘        │ crates/gedit-nc   the 11 commands, the  │
                                                     │ Backplot geometry, the NC readers       │
                                                     └─────────────────────────────────────────┘
                              a user's Python script ◄── stdin + a JSON context file (a child process)
```

### 1.1 The Rust shell (`src-tauri/src`)

Rust owns everything that touches the disk or the operating system, so that the webview needs almost no permissions (AD-7, AD-8; the security rules are in [CONTRIBUTING.md](../../CONTRIBUTING.md#security-rules)):

- **Files and the app's own data.** `files` (`files_stat`, the one command the editor core calls on a path), `atomic` (crash-safe writes), `config` (`settings.json`), `machines` (`machines.json`), `state` (`state.json`: the recent list and the webview's UI state), `keybindings`, `session`, `paths` (where the config, data and user-script folders are, and one spelling per path). Writes are atomic, size-limited JSON objects with a `.bak` rescue; a file with a newer `$version` is read and never written (AD-8).
- **Never losing work.** `backup` (a copy before a save overwrites a file, history by default), `recovery` (snapshots of unsaved documents, a liveness heartbeat, a restore dialog at the next start), `session` (the files that were open) (AD-21, AD-22).
- **User files.** `userfiles` (the user's own profiles and code files, at most 64 files of 1 MiB per folder, no link followed), `packages` (script packages under `<config>/packages`), `configzip` (Export and Import Configuration: gEdit reads the zip itself under limits and never calls an extractor) (AD-29, AD-56, AD-55).
- **Folders and the system.** `folders` (Find in Folder: one read-only walk, no link followed, streamed and cancellable; the sibling names of a channel set; the grant of one file) (AD-53), `open_requests` (files the system asks gEdit to open, and one running instance on Windows and Linux) (AD-54), `quit` and `menu` (macOS only: the quit guard and the menu; native menus on Windows and Linux are not planned) (AD-20).
- **Scripts.** `scripts/` (the `# /// gedit` TOML header, discovery of the user's script folders and packages, the runner with deadline, cancel, capped output and process-group or job-object kill, the demo scripts, and the **built-in commands**, which it runs in-process through the crate) and `python` (finding the user's interpreter and login `PATH`). The webview sends a script **id**, never a path or an interpreter (AD-13, rule 6 of the security rules).
- **The Backplot.** `backplot_compute` takes the document's text and script context and returns the tool path from the crate, on a blocking thread, so that the window stays responsive.
- **Plugins.** Tauri dialog, fs and window-state (window geometry, AD-9), and the single-instance plugin on Windows and Linux. The Content Security Policy has no `unsafe-eval`, `fetch()` of bundled files is blocked, and the only capability added to the defaults is `core:window:allow-set-theme`.

What Rust does **not** do: it does not edit text and it does not interpret NC code for the editor (that is TypeScript, §1.2); it reads NC only through the crate, for the commands and the Backplot.

**What lives where on the user's disk** (`paths.rs` is the one place that names them; the webview never gets fs scope on either folder):

| File or folder | Folder | Holds | Owner |
|---|---|---|---|
| `settings.json` | config | flat dotted keys, only values that differ from the default | `config` |
| `machines.json` | config | the user's machine configurations, with their own version | `machines` |
| `keybindings.json` | config | the user's key overrides | `keybindings` |
| `profiles/`, `codes/` | config | the user's own profiles and code files (templates ride in the code files) | `userfiles` |
| `scripts/`, `packages/` | config | the user's own Python scripts; script packages | `scripts`, `packages` |
| `state.json` | data | the recent list, the session, per-file memory and UI state | `state`, `session` |
| `backups/` | data | the history of a file's earlier versions, one folder per source folder | `backup` |
| `recovery/` | data | snapshots of unsaved documents, one folder per running session | `recovery` |
| `.window-state.json` | config | window size, position and maximised state (the plugin's file) | window-state plugin |

### 1.2 The application (`src/lib`)

- **Layers (AD-1, AD-2).** `core/` is pure TypeScript with no Svelte, Monaco or Tauri at run time, tested in node: text codecs, key specs, the NC tokenizer and modal interpreter, profiles and grammar generators, the code databases, machines (number reading, the effective profile), channels, templates, compare, search, renumbering, scripting (context, safe apply), folders, packages, the regex guard and the Backplot's geometry (camera, picking, measuring). `app/` holds services (file operations, the modal service, the outline service, scripts, compare, recovery, the Backplot service) created as `createX(deps)` factories with a default singleton. `stores/` are `svelte/store` modules in plain `.ts` (never `.svelte.ts`); Monaco objects never go into a store. `monaco/` is the only code that talks to Monaco (the editor service with editor groups, `applyLines`, decorations, providers, the diff and aligned views); the editor is loaded dynamically from a local bundle, never from a CDN. `platform/commands.ts` is the typed wrapper of every custom Rust command. `components/` are runes-based Svelte components. `i18n/` is `t('ns.key')` with one English namespace file per feature (AD-14).
- **Registries and one file per feature (AD-3, AD-4).** A feature is `src/lib/contrib/<name>.ts`, which default-exports a `Contribution` (commands, ribbon items and groups, panels in the regions `left`, `right`, `bottom`, `overlay`, `banner`, status items, key removals, `activate()`). `app/contributions.ts` loads them with `import.meta.glob`, sorted by file name; a contribution that throws is logged and skipped. One command registry feeds the ribbon (eight tabs: File, Edit, Insert, NC, Backplot, Tools, Scripts, View), the window key dispatcher, Monaco's F1 palette and the test harness; a key conflict is a `console.error` and fails the harness. Adding a feature never edits the ribbon, the status bar or `+page.svelte`; the rules are in [`src/lib/contrib/README.md`](../../src/lib/contrib/README.md).
- **Documents and the editor (AD-5, AD-7).** One Monaco model per document (a second editor pane shares it, AD-50), text LF-normalised, saved with the document's own line ending, encoding and NUL tape leader unchanged; **every rewrite is one undo step** (`pushStackElement`, edits, `pushStackElement`); files are written in place, with a backup first.
- **The rules of `core/` that everything else relies on.** Numbers are **decimal strings**, rounded half away from zero, never floats (AD-12, AD-38, AD-44). A word is read in the state **after** its block (AD-35). The same number is read through one function that knows the machine (AD-31). A value that cannot be written the way the machine reads it is **refused, never rounded or guessed** ("no machine, no guess"); a transform that cannot judge one block writes nothing and lists every refused block (AD-41). Profile patterns stay in the subset that ECMAScript and Python `re` share (AD-11). Every user-visible string goes through `t()`.
- **Dialects, codes, machines as data (AD-11, AD-16–AD-18, AD-29–AD-32).** Thirteen built-in profiles (`fanuc-gcode`, `haas`, `mazak` and `brother` as its milling children, `fanuc-lathe` with its child `mazak-t`, `heidenhain-klartext`, `heidenhain-iso`, `fagor-8065`, `okuma-osp`, `okuma-osp-mill`, the Okuma machining centre, `sinumerik`, `sinumerik-mill`) in `src/lib/data/profiles`, with code databases in `src/lib/data/codes` (Fanuc mill, Haas, Mazak, Brother, lathe system A and B, Mazak series T, Klartext, Heidenhain DIN/ISO, Fagor milling, Okuma lathe and machining centre, Sinumerik turning and milling): what each code and address means, its parameters and roles, and flags the readers consume (modal group, `sets`, arc direction, compensation side, expansion schema, templates). A child profile or database `extends` a parent; the user's own profiles and code files are laid over them (the built-in profile wins every tie). A **machine configuration** is a named setup on a base profile: how the control reads numbers (increments, calculator, or a unit system such as Okuma's), the G-code system, diameter programming, power-on modes, channels, motion data and limits, a numbers table. One document has at most one machine; `machines.effective(docId)` is the single effective view every consumer reads, and each parameter carries its source (`machine`, `detected`, `profile`).
- **Reading a program.** The tokenizer and a **modal interpreter** (`core/nc`) read every line from the profile and code database, never from dialect names in code; `ModalService` keeps one index per document with snapshots every 1,000 lines, built in idle time and never waited for (AD-33). The program map, the code inspector, hover with modal context, motion colours, the Check Wait Codes of multi-channel programs and the channel and split views all read it. Highlighting is a Monarch grammar generated from the profile. There are six syntax families (`iso`, `heidenhain-iso`, `klartext`, `okuma`, `sinumerik`, `fagor`), which pick the grammar, the sample program and the wrong-dialect warning; the tokenizer and the crate take their differences from profile options. A profile can say that positions are not read (`syntax.positionsUnread`: Heidenhain DIN/ISO and Fagor) or that spindle speeds are not (`syntax.speedsUnread`: Fagor), and the commands that need them then refuse.
- **Writing a program.** Transforms (renumber, cleanup, block skip) are pure functions applied through `applyLines`; **templates** are data in the code databases, shown in the Insert panel (left region), in completion and in the palette, and rendered by one pure engine with exact decimal formulas (AD-28, AD-37, AD-38); **Edit Cycle** rewrites only the changed words of one block (AD-39); typing help (upper case, auto-space, automatic block number) is a profile option (AD-30).
- **Compare, search and files.** Compare has a review mode that hides what a re-post changes, merge in both directions, word marks and an aligned view (AD-26, AD-52); search is token-based (AD-25); Find in Folder streams from Rust and is matched in the webview with a guarded regular-expression worker (AD-53).
- **The Backplot** (2026-12-06, [backplot.md](backplot.md)). The tool path of the active program as lines in a panel in the **right region**: Rust computes segments, arcs and a list of what could not be drawn (`gedit_nc::backplot`, walking the path with the same path walker as Extents); TypeScript draws it on a Canvas 2D (camera, picking, caliper, link with the editor in `core/backplot`), 2D for a lathe and 3D for a mill. It never simulates material, stock or tools.

### 1.3 The Rust crate `gedit-nc` and the eleven built-in commands (`src-tauri/crates/gedit-nc`)

A crate of its own with no dependencies: the NC readers (`re` with the semantics of Python's `re`, `json` that keeps key order, `lex`, `decimal`, `machine`, `modal`, `channels`) and the commands built on them. The eleven built-in commands are **Tool list, Scale feed rates, Scale spindle speeds, Address arithmetic, Program checks, Translate, Rotate, Mirror, Extents, Expand Drilling Cycles and Statistics and Time** (`gedit_nc::commands::COMMANDS`, the one list of them: the name, the header and the run of each). The app runs them in-process, on a machine without Python. Each keeps its place on the Tools tab and the form and result of its header (`src-tauri/crates/gedit-nc/src/<name>.header`, next to the command, embedded in the app and read by the same header reader as a user script's header). `gedit-nc run <command>` runs one from a shell. The commands share one path tracker (`path`), one set of transform rules (`geom`), one run frame (`run`), one drilling-cycle model (`cycles`) and one reading of the code database (`code_entry`): the run frame reads it into code entries once, and the commands read every data mark there, never from the JSON (AD-59). Every command starts and ends its run in the run frame, and the Backplot (`backplot`), the one part with no Python ancestor, starts in it too (AD-58). Extents and the Backplot follow the path through the one path walker (`walker`): the tracker with the subprogram calls, the rotary tilt and the holes of drilling cycles (AD-58).

### 1.4 User scripts

gEdit ships no Python, and a script is **the user's own file**. A script gets the program on stdin and a JSON context file named by `GEDIT_CONTEXT` (the resolved profile, code database, machine, channels, selection, parameters); it answers with a table, new text or a new document (the output modes `panel`, `replace`, `new-document`, `report`). The `# /// gedit` TOML header declares name, parameters (a form is generated), input and output modes and a timeout. A script is found in the user folder, the extra folders and the packages; **Add Demo Scripts** puts six small Fanuc and Heidenhain examples (`src-tauri/demo-scripts`) into a folder of the user's. gEdit does not sandbox a script; "only run scripts you trust" is the security model, and the runner's rules (id not path, no shell, a deadline, capped output, killed on exit) are in the module documentation of `src-tauri/src/scripts`. The contract is [scripting.md](scripting.md) and the user guide's [Scripts](../user/scripts.md).

### 1.5 The retired Python oracle

The eleven commands were Python scripts until 2026-12-05/06. Those files moved to `tests/python/oracle/` and were **not shipped**; they were the **oracle** the Rust crate was held byte for byte equal to. On 2026-12-11 the oracle was retired (AD-60). Its answers are recorded under `tests/fixtures/recorded/`, and the crate's tests replay them byte for byte (`tests/recorded.rs`, `tests/recorded_inner.rs`). The per-line modal states of the goldens are in `tests/fixtures/modal-states/`, written by the crate and read by the TypeScript tests. The crate's command interface (`gedit-nc run <command>` and its dump commands) is now the test surface. A wanted change of output updates the fixture in the same commit; the generator `tests/gen/random_cases.py` writes new random cases through the crate's binary. A Rust test (`src-tauri/src/scripts/builtin.rs`) holds each header against the crate's list of commands, the goldens' parameters and the commands' defaults. The Backplot never had an oracle. The last commit with the oracle is `d769a11`.

### 1.6 The tests

- **Unit** (vitest, node): `*.test.ts` next to the module and under `tests/unit`; `core/` and the services (through their `createX(deps)` factories) are tested without Monaco or Tauri. The same golden files hold the TypeScript and Rust sides to one answer (`tests/fixtures/tokens`, `numberformat.cases.json`, `machines/numbers.json`, `modal/`, `motion/`, `resolved/`).
- **Slow** (`*.slow.test.ts`, run alone with two workers): wall-clock budgets over 100,000 lines or more and typing budgets.
- **Python** (`unittest` under `tests/python`): the demo scripts, on Python 3.12 and 3.9 and on Windows.
- **Crate** (`cargo test` in `src-tauri/crates/gedit-nc`): the command goldens (`tests/fixtures/scripts`, `exit2/expected`), the recorded runs of the retired oracle, the modal states, and the token, number, modal, machine and Backplot goldens against the same fixtures as TypeScript. `cargo test` in `src-tauri` covers the shell (it runs on Windows too).
- **The macOS runtime harness** (`tests/runtime`): the real app built with a harness patched in, driven by native key and mouse events, 190 scenarios in 26 suites (`m0` to `m13`, `rp`, `b1`, `p3a`, `p3b`, `p4a` to `p4h`), found through `data-testid` and `window.__gedit` (AD-15). It runs on a GitHub macOS runner, not on pull requests.
- **Repository checks** (`scripts/`): the bundle has no `eval`, an exact licence list, no control characters, versions agree, and the links between the Markdown documents resolve (`node scripts/check-docs-links.mjs`).
- **Fixtures** are synthetic and byte-exact (`.gitattributes` marks them `-text`); the owner's own programs stay local in `tests/real/` and are reported as counts only.

### 1.7 Three walks through the code

**Opening a file and typing in it.** The dialog (or a drop, or the operating system through `open_requests`) grants the path to the fs scope; `fileOps` reads the bytes through the fs plugin and `core/text` decodes them (encoding, line ending, tape leader) into a document; per-file memory supplies the remembered profile and machine, otherwise detection scores the extension and the first 400 non-empty lines of content; `machines.effective(docId)` gives the effective profile and code database; the editor service shows the model; the outline service and the modal service build their indexes in idle slices. Typing goes to Monaco; typing help is a handler of the `typing` contribution; the recovery service snapshots the dirty document every 30 s from idle time. Save asks Rust for a backup (`files_backup`), joins the lines with the document's line ending, writes in place and records the new disk stamp.

**Running Translate.** The Tools tab entry is a command `script.run:bundled:translate.py`: the same id every script has, which the webview keeps its last run, favourites and key under. `app/scripts.ts` builds the form from the command's header, builds the context (the effective profile, code database, machine, channels, the selection and the parameters) and sends the id with it. The context goes as JSON text, so the IPC does not sort its keys. In Rust the runner sees a built-in command and runs the crate in-process, on the input text and the context text without a change; for a user script it would start the user's Python with the text on stdin and the context in a private temporary folder (keys sorted, as always). The result is an outcome (a report, replacement text, a new document); `core/scripting/apply` decides whether it may be applied (a refusal writes nothing, a read-only document refuses) and `applyLines` applies it as one undo step.

**Opening the Backplot.** `view.toggleBackplot` shows the panel in the right region; the service computes only while the panel is on show. It sends the document text and the same context text to `backplot_compute`; Rust runs `gedit_nc::backplot` on a blocking thread and returns one JSON text (segments, arcs, programmed points, what was not drawn and why); the panel parses and checks it once and draws it on a canvas. A click in the plot selects the block where that line starts, and the cursor in the editor marks its point in the plot. An edit waits for a pause and recomputes up to 20,000 lines; a longer program shows "out of date" until Update.

### 1.8 Rules that are easy to break

They are written in full in [CONTRIBUTING.md](../../CONTRIBUTING.md) and [CODING_STANDARDS.md](../../CODING_STANDARDS.md); the ones that cost a bug before:

1. A new code-data member, mark or tracker state lists **every reader** of the same entries, and each reader has a probe that fails without the change (CODING_STANDARDS).
2. Refuse rather than guess: a value is written the way the machine reads it or not at all; a command that cannot judge one block writes nothing.
3. A change of a built-in command's output is shown by the recorded fixtures and the goldens; a wanted change updates them in the same commit (`UPDATE_RECORDED=1`, the generator), an unwanted one is fixed in the crate.
4. A change to a golden is made by the script that generates it and read against its criterion, never edited by hand.
5. Content (descriptions, templates, help) is written in the contributor's own words; evidence from real programs stays in `docs/planning/` and nowhere else (`tests/unit/evidenceGate.test.ts`).
6. The CSP and the capabilities are not widened; every Rust command that takes a path checks the fs scope or takes an id; no `{@html}` of file content; no dependency that uses `eval` or `Function`.
7. Text files are LF on every platform (`.gitattributes`: `* text=auto eol=lf`); fixtures are `-text` and byte-exact.

### 1.9 Decided, then changed

These are the places where a plan says one thing and the code does another. The entries below repeat each one next to its AD.

| What the plan says | What is true now | Since |
|---|---|---|
| Bundled Python scripts and the `gedit_nc` library, a Rust runner with `PYTHONPATH` (AD-13, AD-41–AD-48) | Eleven built-in Rust commands, no shipped Python, no library, demo scripts; the Python files are the test oracle until 2026-12-11, then recorded fixtures (AD-60) | 2026-12-05/06 (the owner) |
| "No backplot" (the roadmap's Not planned, P4 §0) | The Backplot of lines is built: a right-hand panel and the Backplot tab; simulation, material removal, stock, tools drawn to size and machine coordinates stay out | 2026-12-06 (the owner) |
| Template buttons on the Insert tab (AD-28, P3b) | The Insert panel in the left region lists the templates; the Insert tab keeps Edit Cycle, the template manager and the panel's toggle | 2026-12-06 |
| Ribbon of Home, Insert, NC, Tools, View (AD-6) | Seven tabs after bug-fix round 1, eight with Backplot | 2026-10-10, 2026-12-06 |
| Native menus on Windows and Linux deferred to Phase 2, then a backlog item | Not planned: the ribbon and the palette carry every command; macOS keeps its menu | 2026-12-06 (the owner) |
| "No single-instance plugin is needed" (AD-21) | One running instance on Windows and Linux for file associations (AD-54); the recovery heartbeat stays | P4f, 2026-10 |
| Release after each milestone (D70); v1.0.0 and v1.1.0 as the first 1.x releases | v1.0.0 and v1.1.0 were tagged and never published; v1.2.0 is the first public release and contains everything up to 2026-12-06 | 2026-10-12, 2026-10-17, 2026-12-06 |

### 1.10 The plans at a glance

| Phase | Plan | Milestones | What it delivered | ADs |
|---|---|---|---|---|
| 0 and 1 | [P1](phase-1-implementation.md) | M0–M5 | The cleanup of the first prototype and the MVP editor: tabs, files byte-exact, profiles, the tokenizer and code database, program map, transforms, the scripting backend with three bundled scripts, settings, compare, the runtime harness | AD-1–AD-15 |
| 2 | [P2](phase-2-implementation.md) | M6–M13 (and M12.5) | Real CAM output, safely: the Fanuc lathe, Okuma and Sinumerik, machine configurations, backups and recovery, program checks, extents and address arithmetic, compare review mode and NC-aware search, multi-channel programs, user profiles and code files | AD-16–AD-32 |
| 3 | [P3](phase-3-implementation.md) | P3a, P3b | Understand and write: the TypeScript modal interpreter, the code inspector, hover in context, motion colours, templates with forms and formulas, Edit Cycle, the template manager | AD-33–AD-40 |
| 4 | [P4](phase-4-implementation.md) | P4a–P4h | Comfort and geometry: Translate, Rotate and Mirror, drilling-cycle expansion and time, typing help, bookmarks, printing, renumber options, split and channel views, the aligned diff, Find in Folder, file associations, your own keys, packages and configuration export, the profile form | AD-41–AD-57 |
| 2026-12 | [roadmap](archive/roadmap-2026-12.md#after-v120), [backplot.md](backplot.md) | – | The Backplot, the built-in Rust commands without Python, demo scripts, the Insert panel, the eight-tab ribbon (2026-12-05/06, the owner's decision; part of v1.2.0) | – |

Between the phases sit [bug-fix round 1](archive/bugfix-round-1.md) (2026-10-10), the [source review](archive/source-review-2026-09.md) that corrected the control data, and the [v1.2.0 triage](archive/v1.2-triage.md) that sorted every open item. The order of work after v1.2.0 is [v1.2-finish.md](archive/v1.2-finish.md).

## 2. Index of the architecture decisions AD-1 to AD-60

One or two sentences each: what was decided and why. The last part names where the full text is: **P1 §2** is the section "Architecture decisions" of [the Phase 1 plan](phase-1-implementation.md#2-architecture-decisions), **P2 §3**, **P3 §3** and **P4 §3** those of the [Phase 2](phase-2-implementation.md#3-architecture-decisions), [Phase 3](phase-3-implementation.md#3-architecture-decisions) and [Phase 4](phase-4-implementation.md#3-architecture-decisions) plans; the contract that goes with a decision is named after it.

### Phase 1: the editor itself (P1 §2)

- **AD-1: Folder layout.** `core` (pure TypeScript, no Svelte, Monaco or Tauri), `app` (services), `stores`, `monaco` (adapters), `platform` (typed command wrappers), `contrib` (one file per feature), `components`, `i18n`, `data`. Pure code in `core` is tested in node, and parallel work does not collide. *Since:* `core/` gained `backplot`, `channels`, `templates`, `machines`, `folders`, `packages` and `regexGuard`; `src-tauri/resources/scripts/` and `data/blocks/` are gone. (P1 §2, §7.1)
- **AD-2: Svelte and state.** Runes everywhere; shared state in `svelte/store` inside plain `.ts` modules, never `.svelte.ts` classes; Monaco objects never in a store; a service with dependencies is a `createX(deps)` factory plus a default instance, so tests inject fakes. (P1 §2)
- **AD-3: Contributions.** A feature is one file in `src/lib/contrib` that default-exports a `Contribution`, loaded by glob in file-name order; a contribution that throws is skipped. Adding a feature never edits a central list. (P1 §2, §7.1; the rules in `src/lib/contrib/README.md`)
- **AD-4: Command registry.** One registry drives the ribbon, the window key dispatcher, Monaco's F1 palette and the harness; keys are written `Mod+S` and a conflict is a console error that fails the harness, so conflicts cannot ship. (P1 §2, §7.11)
- **AD-5: Documents and editor.** One editor, one model per document; text is LF-normalised and saved with the document's own line ending (so CR-only files keep their bytes); dirty means "differs from the saved version"; every rewrite is one undo step. Two panes share a model since AD-50. (P1 §2, §7.2)
- **AD-6: Layout.** Ribbon, tab bar, a left panel (program map) and the centre, a bottom panel (Output, Results), the status bar; panels live in regions, splitters use pointer events, modals go through one host, the window works at 1366×768. *Changed:* seven ribbon tabs after bug-fix round 1 (2026-10-10) and eight with Backplot (2026-12-06), and a **right** region for the Backplot. (P1 §2, §7.1)
- **AD-7: Text I/O.** Bytes are read and written through the fs plugin and decoded in `core/text`: UTF-8 with or without BOM, Windows-1252, UTF-16 with BOM; the majority line ending; NUL tape leader and trailer kept outside the text and written back; a file is written in place (file identity and ACLs on shares survive); the macOS dialogs carry no filter because `rfd` merges filters into one list that hides files without an extension. (P1 §2, §7.2)
- **AD-8: Settings and state.** Rust owns every read and write of `settings.json` (flat dotted keys, only non-default values) and `state.json` through fixed-name commands; writes are atomic, at most 1 MiB, JSON objects; a broken file never blocks the start (it is renamed `.bak`); a file with a newer `$version` is read and never written. (P1 §2, §7.7)
- **AD-9: Recent files and window.** Rust owns the recent list and re-grants it at start, which is a bounded widening of the fs scope; window size and position use the official window-state plugin. (P1 §2, §3)
- **AD-10: External change detection.** The webview polls a batched `files_stat` every 2 s while focused and on focus, compares time and size and then a hash, and shows a banner (Reload, Keep mine, Compare), or reloads a clean document silently; a file watcher is not used because it is unreliable on shares and with atomic-rename saves. (P1 §2, §7.3)
- **AD-11: Dialect profiles.** A dialect is JSON data (extensions, detection by extension and content score, comment and block-number syntax, tool-call rules, outline, numbering, colours), validated by a hand-written validator because the CSP forbids code-generating ones; the highlighting grammar is generated from it; patterns stay in the subset shared by ECMAScript and Python `re`, so every implementation agrees. (P1 §2, §7.4)
- **AD-12: NC core.** A stateful line tokenizer; numbers as decimal strings rounded half away from zero; an incremental outline index built in chunks, no worker; transforms are pure functions applied by `applyLines` as minimal per-line edits, so bookmarks and folds on untouched lines survive. (P1 §2, §7.4–§7.5)
- **AD-13: Scripting.** Rust runs scripts: TOML header, discovery by id (never by path), the context in a private temporary folder, a deadline and cancel, capped output, process-group kill, the interpreter looked up in a fixed order. *Reversed in part, 2026-12-05/06:* the scripts that shipped with the app (and the `gedit_nc` library with `PYTHONPATH`) are gone; the runner, header and contract serve the user's own scripts only. (P1 §2, §7.5, §7.10; scripting.md)
- **AD-14: UI strings.** Every string is `t('ns.key')` with `{name}` parameters and `key_one`/`key_other` plurals, one namespace file per feature, a test that scans the keys; Rust returns English detail under a translated summary. (P1 §2, §7.8)
- **AD-15: Test seams.** `data-testid` attributes and a `window.__gedit` hook that exists only in builds made with `VITE_GEDIT_TEST=1`; `lib.rs` keeps one `Builder` and one `generate_handler!`, the only two anchors the harness patches. (P1 §2, §7.9)

### Phase 2: real programs, safely (P2 §3)

- **AD-16: Profile inheritance (`extends`).** A child profile merges over its resolved parent (objects key by key, lists and scalars replace), parents resolve first, and resolution runs before validation, so a child is checked like a built-in; a cycle, a missing parent or a clash with a built-in id skips that source with a problem. (P2 §3, §7.1)
- **AD-17: Code-database inheritance.** A database may extend a parent and remove codes; the child's entries replace the parent's whole entry (a user code file merges member by member unless it says `"replace": true`). There is one merge implementation, and its output is written as fixtures the other tests read. (P2 §3, §7.2)
- **AD-18: The Fanuc lathe is one child profile, described by data.** It extends `fanuc-gcode`; G-code system A or B is a machine setting, not a second profile, and turret `T` words are told by patterns alone. (P2 §3, §8.1–§8.2)
- **AD-19: One modal interpreter, driven by data, in every language.** What is in force after a block (modal groups, units, feed and speed units, tool, active cycle, diameter mode) is computed from the code database and the effective profile and never from a dialect name; `reset()` applies the machine's power-on state. It was written in Python first, then TypeScript (the app's) and, in 2026-12, Rust (the commands'), all held to the same goldens. (P2 §3, §7.4; P3 §6.1)
- **AD-20: The macOS quit path.** `quit.rs` adds `applicationShouldTerminate:` to the app delegate so that Dock → Quit and a logout meet the one unsaved-changes prompt; a clean state ends at once. Windows and Linux cannot veto a session end, so the recovery snapshots are the protection there. (P2 §3, §4)
- **AD-21: Backup before write; recovery by snapshots.** A copy of the old file goes to a backup history before an overwriting save (default five per file); every dirty document is snapshotted every 30 s from idle time with its disk stamp, a heartbeat tells a crash from a second running gEdit, and the restore dialog offers the leftovers. *Overtaken in part:* AD-54 added a single-instance plugin on Windows and Linux; the heartbeat stays. (P2 §3, §7.9)
- **AD-22: Session restore and per-file memory.** Rust owns the list of open files; the webview owns cursor, bookmarks and the manual choice of profile and machine per file. A file that is offline at start stays in the list for five starts. (P2 §3, §7.9)
- **AD-23: Read-only documents.** A lock from the file attribute or the user; every writer that goes around the editor refuses a locked document, and a NUL-heavy file opens read-only as it is (a change made in M7 to P1 AD-7). (P2 §3)
- **AD-24: Tokenizer extensions for Okuma and Sinumerik.** Opt-in `syntax` fields (sequence names, assignment words, labels, calls, system variables, program headers) and two token kinds, `label` and `call`, with generators following the notes of each dialect; defaults off, so the Fanuc and Klartext goldens are the regression gate. The plan records that the list grew and that roles were extended after all. (P2 §3, §7.1, §7.5, §7.16 #10, #13)
- **AD-25: NC-aware search is token-based.** A query is an address word with an optional value condition (`S>12000`, compared as a decimal, comments and strings never match) or text and regular expressions; Find All fills the Results panel, and Replace is a transform with one undo step. (P2 §3, §7.6)
- **AD-26: Compare review mode and merge.** Review mode normalises both sides line by line (block numbers, whitespace, comments, case, number format on each side's machine) into read-only temporary models, with defaults per dialect and no numeric tolerance; merge works on raw text in both directions as one undo step; export is a unified diff. (P2 §3, §7.7, §8.11)
- **AD-27: Code inspector.** A left-region panel (`Mod+Alt+A`) with one row per word of the current block, its meaning, its effective value on the document's machine and what is in force after the block; editing a value rewrites exactly that word in its own number form, or refuses with the reason; nothing is rounded silently. Built in P3a. (P2 §3; P3 §6.3–§6.4)
- **AD-28: Templates replace the blocks JSON.** Templates are data in the code databases (the user's in `<config>/codes`), rendered by one pure function and listed from the document's effective database. *Changed 2026-12-06:* they are listed in the **Insert panel** and in completion and the palette, and no longer as buttons on the Insert tab. (P2 §3, §7.8; P3 §6.11)
- **AD-29: User profiles and code files.** Two user folders read by Rust; the profile registry and the code service reload without a restart (Monaco languages are re-registered, outlines rebuilt, a document whose profile vanished is re-detected); commands to create, open, import, export and test a profile on the open program. (P2 §3, §7.3)
- **AD-30: Typing options.** `forceUppercase` (letters typed in code come out in upper case, comments and strings as typed) and `preventLineJoin` (Backspace and Delete do not join two blocks of text) are profile values, on for every built-in. (P2 §3, §7.11)
- **AD-31: Machine configurations.** How a particular control reads a program (number input, units, the Fanuc G-code system, diameter programming, power-on modes) is a named setup on a base profile, chosen per document, stored in `machines.json`, and read through **one effective view** in which every parameter carries its source (machine, detected, profile). With no machine, a number whose reading depends on one gets no value: no machine, no guess. (P2 §3, §7.15, §8.8)
- **AD-32: Multi-channel programs.** The channels of a machine (one file or sections of one file; sync marks the user writes as patterns) belong to the machine configuration, not the profile. gEdit finds the channels, groups the map and the tool list by channel and checks that the wait codes of the channels fit each other (three mechanisms: rendezvous, count, ordered) by comparing sequences; it executes and synchronises nothing, and the shipped presets are marked "verify". The side-by-side view that this plan deferred was built as AD-50 and AD-51. (P2 §3, §7.17, §8.9)

### Phase 3: understand and write (P3 §3)

- **AD-33: One modal index per document, built in idle time, never waited for.** The service keeps snapshots every 1,000 lines, drops the ones after an edit, rebuilds in short idle slices and answers "not known yet" rather than something stale; there is no worker. (P3 §3, §6.1–§6.2)
- **AD-34: Motion colours are line decorations, not semantic tokens.** A mark beside each moving line (rapid, straight, arc, thread, cycle) for the visible lines only, so the role colours of the words are kept; arcs come from the data (`CodeSets.path`); a setting turns it off. (P3 §3, §6.6)
- **AD-35: A word is read in the state after its block.** The inspector, the hover and the edit all read a word in the state that includes its own block's codes (`G91 X10.` is incremental), through one module so that they cannot disagree. (P3 §3, §6.3)
- **AD-36: The inspector's rules come before every consumer of them.** Reading a word, the rows and `rewriteWord` are written and tested first, pure, and the panel and the hover are built on them. (P3 §3)
- **AD-37: Templates are data of the code database, read by one gate.** Built-in and user templates pass the same checks and limits; a broken user template is reported and never hides the built-in of the same id; a `machineType` filter keeps a mill template away from a lathe document; `review: 'pending'` marks content the owner has not reviewed. (P3 §3, §6.11)
- **AD-38: Formulas are a small exact language, never `eval`.** A formula parameter computes from the template's other numbers on exact decimal text (`0.1 + 0.2` is `0.3`) with bounded parsing and fourteen functions in degrees. (P3 §3, §6.11)
- **AD-39: A cycle form edits the parsed words of one block, never a template match.** Edit Cycle rewrites only the words whose values changed, each in its own number form; confirming without a change is no edit; a lathe cycle written over two blocks is refused with the reason. (P3 §3, §6.11)
- **AD-40: The template manager writes user code files through the document save path.** It changes the file's own document and saves it, so the backup, the external-change check and the reload all apply and the change is undoable; no new Rust command was needed. (P3 §3, §6.11)

### Phase 4: comfort and geometry (P4 §3)

- **AD-41: The geometry transforms share one module, and a refusal means nothing is written.** Translate, Rotate and Mirror classify every word of a block, transform it and write it back through the machine's number reading; one refused block stops the whole run and every refused block is listed, because a contour moved except for one block is broken. They were bundled Python scripts; since 2026-12-06 they are built-in Rust commands (`geom`, `run`). (P4 §3, §6.1)
- **AD-42: Mirroring swaps what the data says to swap.** Flags in the code database (`arcDirection`, `compSide`) say what `G2`/`G3` and `G41`/`G42` (Klartext `DR±`, `RL`/`RR`) mean, so no code list lives in a command (the crate reads them in the code entry, AD-59); a mirror also reverses climb and conventional milling, and the run says so. (P4 §3, §6.2)
- **AD-43: Every number is read on the machine; a lathe's X is a diameter when the machine says so.** The transforms refuse a point-less word whose reading differs between the presets when no machine is chosen; the lathe Z mirror turns a main-spindle program into one for the counter spindle in the ZX plane. (P4 §3, §6.1)
- **AD-44: Exact where it can be, rounded where it must be, arcs checked after rounding.** Translate, axis mirrors and multiples of 90° are exact on decimal text; other angles round each word to its resolution, count the roundings, and every arc must keep its radius within a tolerance or the run is refused. (P4 §3, §6.1)
- **AD-45: Drilling cycles expand from a schema in the database, never from a code list.** `CodeEntry.expand` and `CodeParam.expandRole` say what a cycle does (approach, feed in or peck, dwell, way out, return level); tapping, oriented and back boring and lathe cycles have no schema and are refused; the two machine-dependent peck values are asked on each run. (P4 §3, §6.3)
- **AD-46: A machine's motion data and limits are an optional block of its configuration, outside the effective key.** Rapid rates, top feed, tool-change time, top spindle speed and travel; changing a rate rebuilds no modal index, and a missing value is "not set", never a number that looks like a machine's. (P4 §3, §6.4)
- **AD-47: The time estimate is a lower bound and says so.** Length over feed at 100 % with no acceleration; what cannot be estimated (multi-pass and thread cycles, calls, a feed per tooth) is counted and listed, never guessed. (P4 §3, §6.3–§6.4)
- **AD-48: The path tracker is taken out of the extents code before anything else uses it.** One tracker (where the tool is before and after each block, arcs, polar moves) serves Extents, the transforms, the expansion, the statistics and, since 2026-12-06, the Backplot, so two trackers cannot drift; it is `path.rs` in the crate (`_nc_path.py` in the oracle). (P4 §3, §6.1)
- **AD-49: Renumbering rewrites `M99 P` and `M98 Q` inside the file, reports `M98 P… Q…`, and lists what points in from outside.** References from other open documents are listed and updated only on request, each as its own undo step; a file that is not open is never read. (P4 §3, §6.6)
- **AD-50: Editor groups.** One model per document and one editor per pane: two panes for split view, one per channel (up to four) for the channel view; the focused pane is the editor every command and decoration follows. (P4 §3, §6.7)
- **AD-51: A channel pane is a model of its own with a two-way mapping into the document.** An edit in a pane is the minimal edit of the mapped lines (one undo step of the document), alignment at the wait codes uses public Monaco API only (no hidden areas, so 300,000 lines work), and Merge Channels Back uses the same mapping. (P4 §3, §6.7)
- **AD-52: Word marks come from the tokenizer of each side.** A changed line pair is tokenised, the words are aligned by a small diff and a differing word is marked whole, on the normalised text in review mode. (P4 §3, §6.7)
- **AD-53: One read-only folder walk in Rust serves every folder feature.** `folder_search` (streamed, cancellable, a folder the user picked, no link followed, binary and oversized files skipped and counted) and the narrower `folder_siblings` keep the webview's grant narrow; the query itself is matched in the webview. (P4 §3, §6.8)
- **AD-54: File associations need one running instance.** The installers register the owner's extensions; a second process hands its paths to the first and ends (the single-instance plugin on Windows and Linux; macOS already keeps one instance); the arguments are untrusted and the webview learns only a list of paths. (P4 §3, §6.8.2)
- **AD-55: User keys are one file of overrides, checked like the defaults.** `keybindings.json` maps a command id to a key (or `null`); conflicts are checked on both platforms and shown, never silently resolved; a script can have a key. (P4 §3, §6.9)
- **AD-56: A script package is a folder that adds user files, and switching it off removes them.** `<config>/packages/<name>` with scripts, profiles and code files as a layer between the built-ins and the user's own, switched on and off without a restart; Export and Import Configuration is one zip that gEdit reads itself under limits. (P4 §3, §6.9)
- **AD-57: The JSON Schemas drive the profile form and are held to the hand-written validators.** `schemas/profile.schema.json` and `machines.schema.json` (a third, `codes.schema.json`, was added later) generate the form's sections and help, and a test keeps schema and validator to the same answer on every built-in and fixture profile. (P4 §3, §6.10)

### After v1.2.0 ([deepening.md](deepening.md))

- **AD-58: Every built-in command and the Backplot enter and leave through the run frame.** One frame (`run.rs`) starts every run: it checks the profile, compiles it, builds the form, reads the code database into code entries (AD-59) and works out the scope (the selection and the lines above it) and the walks over the channels. It also holds the end of a run: the findings with the cap each command gives it, the sentence for the findings left out, the machine sentence in the command's own words and the refusal of a selection whose lines above were not sent. A command hands its wording and its cap to the frame as data, so every output stays byte for byte the same. The Backplot starts in it (profile, code database, channels) and writes no envelope. Before, six commands copied the start by hand and the channel grouping existed three times. Extents and the Backplot follow the path through one path walker (`walker.rs`): the path tracker with the subprogram calls (a program of the scope that Extents follows, any other call that leaves every axis not known), the rotary tilt and the holes of drilling cycles. Each keeps only its own part: the ranges of Extents, the segments of the Backplot. Before, the Backplot copied the walk of Extents. ([deepening.md](deepening.md#candidate-1-one-run-frame-and-one-path-walker), steps 1 and 2)
- **AD-59: A command reads the code data through the code entry.** The run frame reads the code database of a run into typed code entries once (`code_entry.rs`): `sets`, `call` and the program-number parameter, `modal`, `wordsAreData`, `axisWords`, `mayStopShort`, `fNotFeed`, `pitchFeed`, `tapping`, `expand`, the word that holds a repeat count, each with one reading and its own test, and Python's truth value once (`Json::truthy`). The commands, the path walker and the Backplot get these entries and do not read a mark from the JSON. Where a command read a mark another way (its truth value, the parameters with an address only), the entry keeps that reading as a named variant, so every output stays byte for byte the same. "May this block call" has one home (`code_entry::may_call`) with the reading of the walker and the one of Translate. A test searches the sources for a mark read outside the code entry. Before, each command read the marks where it used them: `sets` in three spellings and seven copies, the truth value in eight. ([deepening.md](deepening.md#candidate-3-a-typed-code-entry-in-the-crate))
- **AD-60: The crate's command interface is the test surface; the Python oracle is retired.** The tests hold the built-in commands through the crate's own interface: `gedit-nc run <command>` with a context and a program, and the dump commands of the inner parts (`lex-dump`, `misc-dump`, `modal-dump`, `path-dump`, `cycles-dump`, `geom-dump`, `geom-calls`). What the Python oracle answered in its own tests is recorded under `tests/fixtures/recorded/` and replayed byte for byte (`tests/recorded.rs`, `tests/recorded_inner.rs`); 50 generated runs per command join them (`tests/gen/random_cases.py`, which asks the crate's binary). The modal state of every line of the goldens is written by the crate and read by the TypeScript interpreter's test (`tests/fixtures/modal-states/`). The few checks of the Python suite that guarded something of their own (the exit-criteria goldens, the code goldens, the owner's public programs, the turning fields of the profiles) are Rust tests now. A wanted change of output updates the fixture in the same commit (`UPDATE_RECORDED=1`, `UPDATE_MODAL_STATES=1`, the generator); a fix is made in the crate only. The list of the built-in commands is the crate's (`commands::COMMANDS`), with each header next to its command. Only the demo scripts keep Python tests. Before, every fix was made twice, in the crate and in the oracle, and the 13- to 19-minute Python suite and the comparison scripts held the two equal. ([deepening.md](deepening.md#candidate-2-the-command-interface-of-the-crate-is-the-test-surface))

## 3. Index of the contracts

A contract is a section that **pins a shape** (a type, a file format, a command, a test id) that code, tests and data are written against; the plans call them binding. Each line says what the section pins. The plans also number every place where the code deviated: **P1 §7.12** (a short table), **P2 §7.16** (`#1`–`#203`), **P3 §7** (`#204`–`#291`) and **P4 §7** (`#292`–`#645`); "plan §7 #308" in a source comment is a row of one of them.

### Phase 1 ([§7](phase-1-implementation.md#7-shared-contracts-binding-written-by-the-preludes))

- **§7.1** Registries and contributions (`app/types.ts`): `Contribution`, `CommandDef`, ribbon items and groups, panels, status items, key specs.
- **§7.2** Documents, editor, files, dialogs, status, layout: `DocId`, the document and its metadata, `EditorService`, file operations, `Modals`, `StatusService`, the layout state.
- **§7.3** Services added in M2 to M5: the settings store, state, the external-change and compare services, the theme, the outline service, transforms and scripts.
- **§7.4** Profiles, NC tokens, outline and code database: the profile JSON subset, token kinds, outline items, the code-database types.
- **§7.5** Forms, transforms and scripting: the field types of a form, `TransformDef` and its result, the script header, the context v2 and the output modes.
- **§7.6** Tauri commands and TS wrappers: every custom Rust command, camelCase, and its wrapper in `platform/commands.ts`.
- **§7.7** Settings keys and file formats: the key table of `core/settings/schema.ts`, `settings.json` and `state.json`.
- **§7.8** i18n: `t()`, the namespaces and plural keys.
- **§7.9** Test seams, test ids and the harness API: `data-testid` names and `window.__gedit`.
- **§7.10** The Python `gedit_nc` API user scripts imported. History since 2026-12-06: gEdit no longer provides the library.
- **§7.11** Command ids and default shortcuts, the list to read before inventing a shortcut.
- **§7.12** Where Phase 1 deviated from these contracts (a numbered table).

### Phase 2 ([§7](phase-2-implementation.md#7-shared-contracts-binding-written-by-the-preludes), with the content in §8)

- **§7.1** Profile additions (`core/profiles/types.ts`): `extends`, `machineType`, `modal.initial`, the opt-in `syntax` fields, `machineParams`, `compare`, and the pins of the M9 syntax rules.
- **§7.2** Code-database additions (`core/codes/types.ts`): `sets`, `CodeParam` roles and units, `extends` and `remove`, the flags the readers consume.
- **§7.3** Registries and services: reloadable profile and code registries, the machine and channel services, `ModalService`.
- **§7.4** The modal interpreter: `ModalState`, the rules, the golden format, the Python classes.
- **§7.5** Tokens: the token kinds (`label`, `call`, and the rest).
- **§7.6** Search (`core/search/types.ts`): the query forms, results and caps.
- **§7.7** Compare (`core/compare/types.ts`, `CompareService`): review-mode normalisation, line maps, merge, export.
- **§7.8** Templates (`core/templates/types.ts`): the template format and `renderTemplate`.
- **§7.9** Documents, recovery, session and memory: the snapshot format, the disk stamp, the session list, the per-file memory.
- **§7.10** Tauri commands added in Phase 2, all structs `camelCase`.
- **§7.11** Settings keys and state of M7 and after.
- **§7.12** Test ids and harness additions of Phase 2.
- **§7.13** Command ids and default shortcuts of Phase 2.
- **§7.14** Changes to Phase 1 contracts.
- **§7.15** Machine configurations (AD-31): `MachineParams`, `EffectiveMachine`, `effectiveKey`, `readingsOf`, `machines.json` and its version, the number-reading rules.
- **§7.16** Where Phase 2 deviated (`#1`–`#203`).
- **§7.17** Channels (AD-32): the channel block of a machine, `ChannelSet`, `checkSyncMarks`, the channel service and its commands.
- **§8** Content (our own words, gate G10): **§8.1–§8.5** the dialect data of each control, **§8.8** the machine parameters per profile and the defaults "none" assumes, **§8.9** what channel and sync data ships and what does not, **§8.10** the R8 roles of cycle parameters, **§8.11** the review-mode defaults.

### Phase 3 ([§6](phase-3-implementation.md#6-shared-contracts-binding-written-by-the-preludes))

- **§6.1** The modal interpreter and its index (`core/nc/modal.ts`): snapshots, replay and the TypeScript classes.
- **§6.2** The modal service (`app/modalService.ts`): `stateAfter`, `statesAfter`, `changed`, the idle slices.
- **§6.3** Reading a word and the inspector's rows (`core/codes/wordValue.ts`, `inspect.ts`): the one reader, the row model and its checks.
- **§6.4** Rewriting one word (`core/nc/rewriteWord.ts`): a value in the word's own form, or a refusal.
- **§6.5** The hover in context (`core/codes/hoverText.ts`): the cycle table, the context line, escaped untrusted text.
- **§6.6** Motion colours (`core/nc/motion.ts`, `CodeSets.path`): the five kinds, the rules, the palette and limits.
- **§6.7** Commands and keys of Phase 3.
- **§6.8** Test ids and the harness hook of Phase 3.
- **§6.9** The parity harness: TypeScript against Python on every golden and line. History since 2026-12-11: the crate writes the modal state of every line (`tests/fixtures/modal-states/`), and the TypeScript test reads it (AD-60).
- **§6.10** Settings and i18n of Phase 3.
- **§6.11** Templates, formulas, cycle forms and "from selection" (`core/templates/`): the file limits, the formula language, the form, the manager.
- **§7** Where Phase 3 deviated (`#204`–`#291`).

### Phase 4 ([§6](phase-4-implementation.md#6-shared-contracts-binding-once-the-preludes-write-them))

- **§6.1** The path tracker and the transform rules (P4a): the roles of a word, the refusal reasons, the run frame.
- **§6.2** Arc direction and compensation side (`CodeSets.arcDirection`, `compSide`).
- **§6.3** Expansion schemas (`CodeEntry.expand`, `CodeParam.expandRole`) and the shared run and cycle modules.
- **§6.4** Machine motion and limits (`MachineConfig.params.motion`, `.limits`).
- **§6.5** Typing help and bookmarks (P4c): auto-space, the automatic block number, bookmark names and the panel, block ranges, Insert File, printing.
- **§6.6** Renumber options and references (P4d).
- **§6.7** Editor groups and channel panes (P4e): groups, the pane mapping, view undo, word marks, the aligned diff.
- **§6.8** Folder commands, file associations and channel files (P4f): **§6.8.1** what the prelude decided, **§6.8.2** the security limits, **§6.8.3** Find in Folder, **§6.8.4** folder rules, **§6.8.5** siblings and the job list, **§6.8.6** channels on disk and channel scope, **§6.8.7** the check follows jumps, **§6.8.8** the proofs.
- **§6.9** Keys, packages and the configuration zip (P4g): `keybindings.json`, package layout, the zip's limits and its order of import, the settings search, the language switch.
- **§6.10** Schemas, profile colours and the block-aware unit (P4h): the JSON Schemas, the profile form, role colours, the numbers table, extra axes.
- **§6.11** Commands, keys and test ids of Phase 4.
- **§7** Where Phase 4 deviated (`#292`–`#645`).

## 4. The other ids the code cites

- **`D…` and `Q4-…`: owner decisions.** P1 §9 (D1 to D22), P2 §10.1 (the dated answers, D17 to D70) and P4 §9 (the 25 questions `Q4-1`…`Q4-25` with the owner's answers, and the later decisions of 2026-10-17 to 10-30).
- **`F…`: verified facts** a plan relied on, with their evidence: P1 §1 (F1–F19), P2 §1, P3 §1 (F100–F109), P4 §1 (F110–F127).
- **`X…`: exit criteria**: P1 (the exit scenarios), P2 §2.2, P3 §2.2 (X7, X9t, X14–X18), P4 §2.2 (X19–X34).
- **`G0`–`G11`: the gates** a milestone must pass (types, unit, Rust, Python, build, runtime, performance, security and content review `G8`/`G10`, the owner's local programs `G11`); defined in P1 §4.3 and amended by P2 §5, P3 §4 and P4 §4.
- **`M0`–`M13`, `P3a`, `P3b`, `P4a`–`P4h`: milestones**; `WP…` and `P3.n`, `P4.n`: their work packages (P1 §5, P2 §6, P3 §5, P4 §5).
- **`R1`–`R14`, `T001`–`T267`**: the roadmap proposals of the [source review](archive/source-review-2026-09.md) and the rows of the [v1.2.0 triage](archive/v1.2-triage.md).
- **`BL-…`, `NC-n`, `CODE-n`, `SEC-n`, `WY-NC-n`**: batch names and review-finding labels of the v1.2.0 waves, recorded in P4 §7, in the archived TODO lists ([2026-12](archive/todo-2026-12.md), [2026-10](archive/todo-2026-10.md)) and, for what is still open, in [the roadmap](roadmap.md#phase-5-clean-table).

## 5. Where to look

| You want to know | Look at |
|---|---|
| What the program does, in a CNC programmer's words | [docs/user](../user/README.md) |
| What a word means here (channel, section, wait, demo script, ...) | [GLOSSARY.md](../../GLOSSARY.md) |
| How the code is laid out, and why | this page; the module header of the file; [src/lib/contrib/README.md](../../src/lib/contrib/README.md) |
| The full text of a decision `AD-n` | the plan and section named in [§2](#2-index-of-the-architecture-decisions-ad-1-to-ad-60) |
| The exact shape of a type, a file, a command, a test id | the contract section in [§3](#3-index-of-the-contracts); `src-tauri/src/*.rs` module headers |
| Why a contract was changed, and what a `#n` is | the deviations table at the end of each plan |
| What a control's syntax is, and what is still marked "verify" | [syntax/](syntax/syntax-fanuc.md) (Fanuc, [Heidenhain](syntax/syntax-heidenhain.md), [Sinumerik](syntax/syntax-sinumerik.md), [Okuma](syntax/syntax-okuma.md)); the machine facts page in [reviews/](reviews/README.md) |
| The design of a feature that was a note first | [editor-core](editor-core.md), [nc-transformations](nc-transformations.md), [code-assistant](code-assistant.md), [file-compare](file-compare.md), [dialect-profiles](dialect-profiles.md), [scripting](scripting.md), [settings-ui](settings-ui.md), [backplot](backplot.md) |
| What is planned, built, cut, and not planned | [roadmap.md](roadmap.md), [roadmap, Not planned](roadmap.md#not-planned) |
| What is open now | [roadmap.md, Phase 5](roadmap.md#phase-5-clean-table): every open item, with its number, and the order of work |
| What waits for the owner's sign-off | the owner review pages in [reviews/](reviews/README.md) |
| Old records (the bug-fix round, the v1.2.0 triage, the source review, the finish plan of v1.2.0, the roadmap of Phases 0 to 4, the TODO lists of 2026-10 and 2026-12) | [archive/](archive/README.md) |
| How to build, test, release and contribute | [CONTRIBUTING.md](../../CONTRIBUTING.md); [CODING_STANDARDS.md](../../CODING_STANDARDS.md); [docs/releases](../releases/checklist.md) |
| How the tests are made, and what the fixtures are | [tests/fixtures/README.md](../../tests/fixtures/README.md); [tests/runtime/README.md](../../tests/runtime/README.md); [the recorded runs](../../tests/fixtures/recorded/README.md) |
| What changed in which version | [CHANGELOG.md](../../CHANGELOG.md) |
