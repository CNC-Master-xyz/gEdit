# gEdit planning

These documents say how gEdit is built and why, what was planned and what became of it, and what is still open. gEdit is an open-source desktop editor for NC code (Fanuc-style ISO code, Heidenhain Klartext, Okuma OSP and Sinumerik) with first-class scripting. They are working notes, not a promise. Every item has a priority and a rough size so contributors can pick up work.

**Phases 1, 2, 3 and 4 are built** (Phase 1 M0–M5, Phase 2 M6–M13, Phase 3 P3a and P3b, Phase 4 P4a–P4h) and ship in **v1.2.0**, the first public release. It contains everything up to 2026-12-06, including the owner's decision of that day: the eleven built-in commands are written in Rust and gEdit ships no Python scripts, demo scripts, the Backplot and the Insert panel. Since then the work is on the branch `dev`: seven more dialects, the control help round, the settings dialog and the calculator. The [roadmap](roadmap.md) says where the project stands and holds every open item: they are done in one phase, [Phase 5](roadmap.md#phase-5-clean-table), before the work on the user interface begins. For what the program actually does today, read the [user guide](../user/README.md): where a design note and the guide differ, the guide is right.

**Start with [architecture.md](architecture.md)**: a summary of how gEdit is built and why, an index of the architecture decisions AD-1 to AD-57 and of the contracts, and where to look. It is an index, not a replacement: the code, the tests and the data cite the plans by id, so the plans are kept unchanged.

## What is here

**Living** (kept up to date):

| Document | Content |
|---|---|
| [architecture.md](architecture.md) | How gEdit is built and why: the architecture as it is now, an index of AD-1 to AD-57, an index of the contracts (§7.x and §6.x of the plans) and where to look |
| [roadmap.md](roadmap.md) | The one page for where the project stands and what is open: the status, what is built, **Phase 5** with every open item and backlog feature (numbered), what waits on a fact, Phase 6 and the not-planned list. It replaced `TODO.md` and the finish plan on 2026-12-28 |
| [phase-5-features.md](phase-5-features.md) | The eighteen features of Phase 5 on one page: what is recommended for each, its size, what it waits for, the link to its design note, and every question to the owner with the proposed answer |
| [more-dialects.md](more-dialects.md) | The plan for more controls (step D7) and what each step built: seven dialects and two channel presets are on `dev` since 2026-12-26 and 27. What is left in them is in the roadmap, package 5d |
| [calculator.md](calculator.md) | Design note of the calculator for machinists (the owner, 2026-12-26): a page in a tab and a small panel, values from the program and results back as NC words, cards as data files, power and torque with a materials table. Step 1 is built and on `dev` (pull request #19), not released; the note records what was built and what differs from the plan |
| [control-help-coverage.md](control-help-coverage.md) | What the built-in help of each control covers (code entries and templates), measured against the manuals, with the gaps |
| [reviews/](reviews/README.md) | The owner's review pages (templates, code data, machine facts, manual checks, goldens) with the open sign-offs |
| [syntax/](syntax/syntax-fanuc.md) | The syntax notes of the four controls, which the dialect data was written from, with what is still marked "verify": [Fanuc](syntax/syntax-fanuc.md), [Heidenhain](syntax/syntax-heidenhain.md), [Sinumerik](syntax/syntax-sinumerik.md), [Okuma](syntax/syntax-okuma.md). For the dialects of step D7: [Okuma machining centre](syntax/syntax-okuma-mc.md), [Haas](syntax/syntax-haas.md), [Mazak EIA/ISO](syntax/syntax-mazak.md) |
| [GLOSSARY.md](../../GLOSSARY.md) | The words gEdit uses for its own things (channel, section, wait, channel view, change, aligned view, ...) and the words it avoids; the interface text and the docs use these terms |
| [CODING_STANDARDS.md](../../CODING_STANDARDS.md) | The judgement rules that review agents read (every reader of a changed code-data member, refuse rather than guess) |

**The record** (finished; the code cites their ids, so they are kept unchanged, each with a dated status note at its top):

| Document | Content |
|---|---|
| [phase-1-implementation.md](phase-1-implementation.md) | The plan of record for Phase 0 cleanup and Phase 1: architecture decisions AD-1 to AD-15 (§2), milestones M0–M5 (§5), the binding contracts (§7) and where the implementation deviated from them (§7.12), owner decisions (§9), deferred items (§10) |
| [phase-2-implementation.md](phase-2-implementation.md) | The plan of record for Phase 2: the scope decision per roadmap row (§2), AD-16 to AD-32 (§3), milestones M6–M13 (§6), the contracts (§7), with the test ids (§7.12) and the deviations (§7.16), the dialect and machine-parameter data (§8), fixtures (§9), the owner decisions (§10) and what was deferred or cut (§11) |
| [phase-3-implementation.md](phase-3-implementation.md) | The plan of record for Phase 3, "Understand and write": scope and exit criteria (§2), AD-33 to AD-40 (§3), milestones P3a and P3b with their work packages (§5), the contracts (§6) and where they changed (§7) |
| [phase-4-implementation.md](phase-4-implementation.md) | The plan of record for Phase 4, "Comfort and geometry": scope and exit criteria (§2), AD-41 to AD-57 (§3), milestones P4a–P4h (§5), the contracts (§6), where they changed (§7), and the owner questions with the owner's answers (§9) |
| [editor-core.md](editor-core.md) | Design note: documents, tabs, file handling, navigation, bookmarks, search, what Monaco provides for free |
| [nc-transformations.md](nc-transformations.md) | Design note: renumbering, cleanup, value scaling, coordinate transforms, reports and checks |
| [code-assistant.md](code-assistant.md) | Design note: hover help, code inspector, parametric templates, completion, code database format |
| [file-compare.md](file-compare.md) | Design note: comparing two NC files, NC-aware ignore options, merging |
| [dialect-profiles.md](dialect-profiles.md) | Design note: profile model and JSON schema with Fanuc and Heidenhain examples |
| [scripting.md](scripting.md) | Design note: script contract, metadata header, parameters, output modes, the former bundled library (since 2026-12-06 the commands are built in, in Rust, and Python is the user's own; see the note at its top); external commands (cut) and script packages (built in P4g) |
| [settings-ui.md](settings-ui.md) | Design note: preferences, storage layout, themes, shortcuts, UI layout |
| [program-views.md](program-views.md) | Design notes, proposed 2026-12-28: the path coloured by a value, path compare, operation cards, time strip, the printed tool sheet and the setup sheet with a picture |
| [backplot.md](backplot.md) | Design note and record of the Backplot (built 2026-12-06) |

**Archived** (finished records, kept because they are cited; see [archive/](archive/README.md)):

| Document | Content |
|---|---|
| [archive/bugfix-round-1.md](archive/bugfix-round-1.md) | The plan of record for the bug-fix round after Phase 3 (2026-10-10): the owner's decisions and the defaults taken, the packages and what each did, where the work deviated, the review outcomes |
| [archive/v1.2-triage.md](archive/v1.2-triage.md) | The sorting of every open item for v1.2.0, with the owner's answers of 2026-10-17 |
| [archive/source-review-2026-09.md](archive/source-review-2026-09.md) | What the control manuals, the builders' handbooks and the owner's example programs showed after M8: what gEdit missed, the corrections made, and the roadmap proposals R1 to R10 |
| [archive/todo-2026-10.md](archive/todo-2026-10.md) | The TODO list as it stood on 2026-10-28, unchanged |
| [archive/todo-2026-12.md](archive/todo-2026-12.md) | The last TODO list, as it stood on 2026-12-28 when its open items moved to the roadmap, unchanged |
| [archive/v1.2-finish.md](archive/v1.2-finish.md) | The finish plan of v1.2.0 (parts A to D); what was open of part D is in Phase 5 of the roadmap |
| [archive/roadmap-2026-12.md](archive/roadmap-2026-12.md) | The roadmap of Phases 0 to 4, row by row, with the releases, as it stood on 2026-12-28 |

## Vision

gEdit should be the tool you open after the post-processor has run: read the program, understand it, make small corrections, run a check or a transformation, compare it with the last version and save it in the format the control expects. It should be fast on large files and work offline. It should be easy to extend with a short Python script instead of a feature request.

## Principles

1. **Keep it simple.** Build a few features well instead of matching every feature of commercial editors. If a feature needs a long settings page to be useful, question it first.
2. **CAM output first.** The target is code that post-processors emit: rapid, linear and circular moves, feeds and speeds, tool changes, work offsets, standard drilling cycles, comments, block numbers, subprogram calls and simple variables. Hand-written shop-floor programs with proprietary or conversational cycles are not a design driver.
3. **Scripting-first extensibility.** When a function is a batch computation over the text (scale feeds, build a tool list, shift coordinates), it has the form of a script: a form, a program on stdin or in a context, and a table, new text or a new document back. The core stays small. Since 2026-12-06 the functions gEdit itself offers are built-in commands written in Rust, which need no Python; Python is left entirely to the user, who starts a script of their own from the demo scripts. See [scripting.md](scripting.md).
4. **Data-driven dialects.** What the editor knows about a control (comments, block numbers, tool calls, extensions, colors, code descriptions) lives in a JSON profile, not in scattered code. See [dialect-profiles.md](dialect-profiles.md).
5. **Everything is undoable.** Every transformation and every script result is applied as one undo step. Nothing overwrites the document without a way back.
6. **Never corrupt a program.** Keep encoding, line endings and bytes we do not understand unchanged unless the user asks to change them.
7. **Open source and original.** All texts, code descriptions, templates and illustrations are written by contributors in their own words. Control manuals serve only as a source of facts.

## Scope

In scope:

- Text editing and navigation for NC code (tabs, bookmarks, NC-aware search, go to block number, tool-change navigation)
- NC-specific text transformations (renumbering, cleanup, feed and speed scaling, coordinate math)
- Dialect profiles: file types, detection, highlighting, block numbering, tool-call rules, and profiles and code files of the user's own (M13)
- Context help for codes, a code inspector and parametric code templates
- File compare with NC-aware options
- The eleven built-in commands (checks, reports, scaling, geometry), Python scripts of the user's own, and demo scripts to start from (external commands were cut in Phase 2: a script can start a program itself)
- A Backplot: the tool path of a program drawn as lines, 2D for turning and 3D for milling
- Preferences, themes and keyboard shortcuts

Supported dialects: Fanuc-style ISO code for milling, Fanuc-style ISO code for turning, Heidenhain Klartext, Okuma OSP for turning and Siemens Sinumerik 840D for turning and for milling (milling since v0.3.0, M9, "Real programs read right"); Okuma milling is not covered yet (it waits for a machining-centre manual, roadmap R9). Alongside the dialect profile sits the **machine configuration** — how one particular control reads what the profile describes (number reading or unit system, G-code system, diameter programming, power-on modes); see the [user guide](../user/machines.md).

Profiles and code files of the user's own are covered as of M13: they start from a shipped profile, are laid over it, and are managed on a Profiles page; see the [user guide](../user/profiles.md).

Several channels in one control (two turrets, two paths) are covered as of M12: gEdit finds the channels, groups the program map and the tool list by channel, and checks that the wait codes written in the channels fit each other. It executes nothing and synchronizes nothing; see the [user guide](../user/channels.md).

## Non-goals

Not planned for now (full list in [roadmap.md](roadmap.md#not-planned)):

- Simulation of any kind, removal of material, stock and fixtures, tools drawn to size and collision checks (the Backplot of lines is built; it draws the programmed path only)
- Native application menus on Windows and Linux (the ribbon and the command palette carry every command; macOS keeps its menu)
- Sending or receiving programs to and from machines (DNC, serial, FTP)
- Program or document management, ERP/PDM integration
- Conversational shop-floor formats and machine-builder-specific cycles

## Conventions used in these documents

Each feature carries a tag line such as `P1 · M · Core`.

| Field | Values |
|---|---|
| Priority | **P1** Phase 1 (MVP) — **shipped**, except where §10 of the Phase 1 plan records it as deferred; **P2** Phase 2 — built, see §11 of the Phase 2 plan for what it deferred or cut; **P3** Phase 3 ("Understand and write") and Phase 4 ("Comfort and geometry") — the design notes were written before the re-cut of 2026-09-30 and tag both as P3, so the [roadmap](roadmap.md) says which is which; **B** backlog (unscheduled) — none of these exist yet, except reference-aware renumbering, which was pulled forward and shipped in M6 |
| Size | **S** a day or two, **M** one to two weeks, **L** several weeks (part-time contributor) |
| Delivery | **Monaco**: built into the editor component, needs wiring and UI only. **Core**: app code (TypeScript or Rust). **Script**: a batch computation with the contract of a script; it was a bundled Python script until 2026-12-05, and is a built-in Rust command since. **Profile**: data in the dialect profile, no new code. |

Rule of thumb for Core vs. Script: navigation, interactive editing, and cleanups that must work without Python are Core. Parameterized batch computations, reports and geometry work are Scripts (built-in commands). A script can move into the core later without changing its user interface, because both use the same parameter forms and output modes.

Ids you meet in the code and in these documents (`AD-n`, `plan §7.x`, `#n`, `WP…`, `D…`, `X…`) are explained in [architecture.md](architecture.md#4-the-other-ids-the-code-cites).

## Where the project stands

- **Phase 1** (M0–M5), the editor with profiles, transforms and the scripting backend; **Phase 2** (M6–M13), real CAM output safely: lathes, Okuma and Sinumerik, machine configurations, never losing work, checks, extents, address arithmetic, compare and search, multi-channel programs, user profiles and code files; **Phase 3** (P3a, P3b), understand and write: the inspector, hover in context, motion colours, templates; **Phase 4** (P4a–P4h), comfort and geometry: translate, rotate, mirror, drilling-cycle expansion and time, typing help, split and channel views, Find in Folder, your own keys and packages, the profile form. Each is built, reviewed and on `main`; the roadmap rows say how.
- **After Phase 4** (2026-12-05/06, the owner): the eleven commands as Rust built-in commands, no shipped Python, demo scripts, the Backplot, the Insert panel, the eight-tab ribbon.
- **v1.2.0** is the first public release, published on 2026-12-08 from what was on the branch `dev` on 2026-12-06 ([the finish plan](archive/v1.2-finish.md)). v1.0.0 and v1.1.0 were tagged and never published.
- **Since v1.2.0, on `dev`:** seven more dialects (thirteen in all), the control help round, the settings dialog in its new form and step 1 of the calculator.
- **Not done:** what the owner's review pages still hold open (templates, code data and machine facts are shown as "review pending" or "verify" in the app until the owner signs them off), and every open item and backlog feature, which are [Phase 5 of the roadmap](roadmap.md#phase-5-clean-table). The work on the user interface and on speed (Phase 6) follows it.
