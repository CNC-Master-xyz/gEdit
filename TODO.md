# TODO

The open items of gEdit, and only those. Last updated 2026-12-25, with the control help round (templates and code entries written from the manuals).

- The release of v1.2.0 followed [the finish plan](docs/planning/v1.2-finish.md): part A was the session, part B the owner's test of the release build. Part C is what stays marked after the tag, part D what comes after.
- The list as it stood on 2026-10-28, with its history of finished items, is [archived](docs/planning/archive/todo-2026-10.md). Nothing in it is open work unless it is repeated here or in part D of the finish plan.
- What is built, and why: [architecture](docs/planning/architecture.md). The plans: [the planning index](docs/planning/README.md).

An item marked "(state unknown since 2026-10-28)" was open in the archived list and nobody has checked it since. It stays open until someone does.

## Waiting on the owner or a control expert, after the tag

These stay marked in the app ("verify" on a machine fact, "review pending" on a template or a code entry) until someone with the control or the machine reads them. They have no date. See [part C of the finish plan](docs/planning/v1.2-finish.md#c-kept-marked-after-the-tag-no-longer-holds-the-tag).

- [ ] **The review pages** in [`docs/planning/reviews/`](docs/planning/reviews/README.md), the open boxes in each:
  - [templates](docs/planning/reviews/templates.md): 111
  - [code data](docs/planning/reviews/code-data.md): 322
  - [machine facts](docs/planning/reviews/machine-facts.md): 57
  - [manual checks](docs/planning/reviews/manual-checks.md): 103
  - [exit goldens](docs/planning/reviews/exit-goldens.md): 132
  - [the owner's public goldens](docs/planning/reviews/owner-public-goldens.md): 23
  - [the P4a flags](docs/planning/reviews/p4a-flags.md): 19
- [ ] **Machine facts per control**, as presets marked "verify", on the [machine facts page](docs/planning/reviews/machine-facts.md):
  - multi-channel (D64): Fanuc `M900`-`M999`, Okuma `G13`/`G14`, Sinumerik `WAITM`/`WAITMC`;
  - Fanuc lathes: G-code system A or B, number input and the two point-less feed parameters, the power-up modal state;
  - Okuma: the 1 mm unit system on each machine, the number of tool offsets;
  - Sinumerik: tool management, a turret `T` or `M6`, a spindle encoder (`CYCLE840` ENC);
  - Heidenhain: the control generation and NC software number, the form of cycle 19;
  - the facts of the fix round marked "verify" (the Fanuc `T12` short word, the lathe turret, the Fanuc `G86` restart direction, parameter 3405 bit 1, Klartext NC software 07/08, the German dwell text, the Sinumerik `G74` rapid).
- [ ] **Your private programs** are in the main checkout's `tests/real/` with a gitignored `manifest.json`. Add a machine to each manifest entry so the transforms and checks can be run over them (counts only).
- [ ] **More programs safe to publish** go to `tests/fixtures/nc/owner-public/<profileId>/`, after `node tests/gen/check-anonymized.mjs`.
- [ ] **The decisions of bug-fix round 1 you may veto**: the defaults are in [the record, section 2](docs/planning/archive/bugfix-round-1.md#2-owner-decisions-and-the-defaults-taken).
- [ ] **The Linux package name** (optional): the `.deb` is called `g-edit` (from the product name) and installs `/usr/bin/gedit-nc`. A change needs a decision on the product name, not on the code.
- [ ] **The manual checks that run a program on a machine** or in its simulation (P4a, P4b, P4d, P4e) in [the plan's section 10](docs/planning/phase-4-implementation.md#10-manual-checks-for-the-owner).

## Checks nobody has made on real systems (state unknown since 2026-10-28)

Open in the archived list; the release test in part B covers some of them only in part.

- [ ] Windows facts: whether `COM0` and `LPT0` are devices (`echo hi>COM0.txt`), whether the Store `python` alias returns 9009 and gives "Python was not found", one tab and one window per double-click.
- [ ] macOS: Dock then Quit and logout with an unsaved tab; Force Quit and restart (the backup history); a read-only file from a share; a Finder drop of files and folders.
- [ ] The ribbon scrollbar on a Mac with overlay scrollbars: the group names stay fully visible when the ribbon scrolls.
- [ ] Your machines in gEdit: set up each lathe and check one program with the machine and with "none" (F7, tool list, scale feed with a limit, renumber with `G71 P/Q`).
- [ ] Double-click and open requests with gEdit open and closed on Windows and Linux; a mapped or `subst` drive as a machine folder; the Linux file association.
- [ ] Edit Cycle on a drilling cycle in a real window: the form's preview and the one undo step.
- [ ] CI time limits (T002): set the job limits of `harness.yml` and `ci.yml` from the first hosted timings plus 30 %.
- [ ] A `cargo test` step for `harness.rs` in CI (its three scratch-path tests run only through `rustc --test`).

## Loose ends of 2026-12-05 and 2026-12-06

Left by the move of the built-in commands to Rust, the demo scripts, Backplot and the Insert panel.

- [ ] **Time the built-in commands on 300,000 lines.** Nobody has measured them since the port.
- [ ] **The demo scripts on Python 3.9**: they have not run there until CI does (every leg of the python job runs the demo-script tests, one of them on 3.9).
- [ ] **Retake the screenshots** in `docs/` on the release build (Insert panel, Backplot tab, the Dark Mode switch).
- [ ] **Split the user guide** into more pages; `docs/user/README.md` and `editing.md` have grown long.
- [ ] **A pressed state for the ribbon's toggle buttons** (Insert Panel, Dark Mode, the Backplot options).
- [ ] **Import preview, more than 50 refusals:** the row that stands for "and more" is shown as a refusal of "The whole file"; the message `configuration.preview.moreRefusals` exists and is not used.
- [ ] **Backplot** draws lines only. Arcs, a stock block and a simulation are not planned; see [the roadmap](docs/planning/roadmap.md#not-planned).

## Left by the control help round (2026-12-25)

- [ ] **Renumber and `G10 L50`/`L52` … `G11`** (Fanuc): between those blocks `N` is a parameter number, and Renumber has no handling for it (read in the code, not tried). Write a test that shows it, then the fix.
- [ ] **Okuma feed per revolution without `G95`:** the shipped `face-drill` (`G74`), `threading` (`G71`) and `lap-rough-finish` write none of their own.
- [ ] **Okuma `G178`/`G179`:** the words `LD` and `LK` are not in the entry, because the reader does not take `LD5` as the address `LD`.
- [ ] **Okuma cycle entries of before:** their hover parameters still allow 0 for `D`, `F`, `H` and `L`.
- [ ] **Fanuc `G8` and `G54.4`** cannot carry the "alone" flag yet: the check would report the code's own `P` word.
- [ ] **Fanuc lathe `rough-finish`:** the depth of cut still accepts 0.
- [ ] **Gaps per control:** [the control help coverage page](docs/planning/control-help-coverage.md).
- [ ] **Manuals that have arrived:** the OSP-P200M manual for an Okuma machining-centre profile (roadmap R9) and programming manuals for Citizen, Traub and WFL presets are in the knowledge base now; see the last section of [the coverage page](docs/planning/control-help-coverage.md#controls-in-the-knowledge-base-that-gedit-has-no-profile-for).

## After v1.2.0

One milestone at a time, each when the owner says so: [part D of the finish plan](docs/planning/v1.2-finish.md#d-after-v120).

- D1 NC correctness, D2 speed, D3 code leftovers, then the rest of part D.
- D7 more dialects: [the plan](docs/planning/more-dialects.md) is proposed; the owner confirmed the order (Okuma machining centre, then Haas and Mazak) on 2026-12-25. Not started: it waits for the owner's go and the answers to questions 2 to 8.
- Not planned: [the roadmap](docs/planning/roadmap.md#not-planned). Native menus on Windows and Linux are in it.

## Wave Y — later (left over from Wave X)

The tracker, harness and code leftovers named in the archived list are in [part D](docs/planning/v1.2-finish.md#d-after-v120) (D1 to D3). The ones with no home there:

- [ ] Runtime scenarios skip the risky paths: the quit dialog's Save All is never clicked, no dropped symlink, no dropped folder (state unknown since 2026-10-28).
- [ ] Harness gaps: window-geometry restore is untested, `expectExit` only queues, `h.disk` cannot remove or list (state unknown since 2026-10-28).
- [ ] Timing-sensitive tests: the wall-clock tests over 100,000 lines and the typing budgets run as the `test:slow` project; the first runner check of their budgets has not been made (state unknown since 2026-10-28).
- [ ] Guard leftovers: the regex guard does not cover the sibling reads of `check()`, `resolveLines`, the pattern tester and the touch path of the channel store (state unknown since 2026-10-28).
