# TODO

The open items of gEdit, and only those. Last updated 2026-12-25, with the control help round (templates and code entries written from the manuals) and the command faults found while step D7 was reviewed.

- The release of v1.2.0 followed [the finish plan](docs/planning/v1.2-finish.md): part A was the session, part B the owner's test of the release build. Part C is what stays marked after the tag, part D what comes after.
- The list as it stood on 2026-10-28, with its history of finished items, is [archived](docs/planning/archive/todo-2026-10.md). Nothing in it is open work unless it is repeated here or in part D of the finish plan.
- What is built, and why: [architecture](docs/planning/architecture.md). The plans: [the planning index](docs/planning/README.md).

An item marked "(state unknown since 2026-10-28)" was open in the archived list and nobody has checked it since. It stays open until someone does.

## Faults in the built-in commands (found 2026-12-25, each confirmed by a run)

Found while the new dialects of [step D7](docs/planning/more-dialects.md) were reviewed, then checked on the shipped dialects by running the commands on small programs. "Silent" means no refusal, no row and no note. All are in v1.2.0 unless marked. The source files are in `src-tauri/crates/gedit-nc/src/`. Each fix needs a test that fails without it. They are fixed before any new dialect lands.

Blockers (a command changes a program wrongly, silently):

- [x] **Expand Drilling Cycles after a subprogram call.** `G0 X10. Y10.` / `G0 Z2.` / `M98 P100` / `G98 G81 X10. Y10. Z-10. R2. F100.`: the expansion drops the X/Y position and the approach to R, and takes the Z from before the call as the initial level. Also Sinumerik (`L100`, `EXTCALL`, `CALL`, a call by name) and Klartext (`CALL LBL`, `CALL PGM`). `G65` is refused correctly. Cause: the path tracker does not forget positions at a call (`path.rs` about l. 1901; only `walker.rs` `call` forgets). Fix: in the walks of `expand_cycles.rs`, Rotate and Mirror, including the lines above a selection, forget all positions where `geom::line_has_call` answers.
- [x] **Rotate or Mirror on a selection below a call** uses the companion axis from before the call (`G0 X10. Y20. Z50.` / `M98 P100` / `G1 X30. F100.`, last block selected, Rotate 90 writes `X-20. Y30.`). Same cause.
- [x] **A mirror cancelled for one axis is read as cancelled for all.** Fanuc mill and lathe: `G51.1 X0. Y0.` / `G1 X10. Y10.` / `G50.1 X0.` / `G1 X20. Y20.`: Address Arithmetic on the whole program, and Translate, Rotate and Mirror on a selection of the last block, change it as unmirrored; Extents counts it as normal. Cause: `modal.rs` `apply_frame` (about l. 1642) closes the group without looking at the axis words. Fix: keep the axes a mirror opened and close only when all are named or none is written.
- [x] **The repeat count of a cycle without an expansion is not read.** Fanuc mill `G74 G76 G84 G87 G88` (`K`), `G84.2 G84.3` (`L`); Fanuc lathe `G83 G84 G85 G87 G88 G89 G83.5 G83.6 G87.5 G87.6`. `G91 G99 G84 X10. Y10. Z-12. R-48. F100. K5`, then `G90 G1 X100.`: Rotate 90 writes `X-10. Y100.` where `X-50. Y100.` is right; Extents shows one repeat. With `K0` and a position, Extents reports a depth nobody cuts. Cause: `path.rs` `cycle_words` (about l. 3264) finds the repeat word only through `expandRole: "repeat"`, which the loader drops without `expand`. Fix: a role for the repeat word that does not depend on `expand`; with 0 and a position, X/Y unknown.
- [x] **`G31` (probing): the target is taken as reached. On `dev` only, not in v1.2.0** (opened when the entry was added to the Fanuc data). Rotate writes the unreached target as a position; Expand uses it as the initial level; inside an active cycle `G31` ends the cycle for gEdit, so a later `Z… R…` block has Z changed and R left. Fix: a mark "end point not known" on the entry; a non-modal motion code must not clear a cycle (`modal.rs` about l. 1497). **Close before the next release.**
- [x] **A tool change is treated as no move.** After `T2 M6`, Expand drops the X/Y of a cycle that drills the hole of the tool before, and Rotate takes its companion axis across `M6`. Right only where the change leaves X/Y alone. Decided: only Expand forgets the positions at a tool change; Rotate and Mirror read the other axis from before it, as the program itself does.
- [x] **Expand with `G98` and an initial level at or below the hole bottom** writes no retract; the next hole is approached at depth. Rare program.
- [x] **Sinumerik `MCALL` and Okuma `MODIN`:** positions below a modal call are changed by Address Arithmetic (and by Translate on a selection under `MCALL`), where the same case under Fanuc `G66` is refused.
- [x] **Okuma `G161` to `G170`:** on a lathe each runs a macro after every move, like `MODIN`, but positions below it were changed. On a machining centre `G169` and `G170` switch the tool-tip compensation; those programs now open with their own profile, so the lathe data marks these codes with `sets.callAfterMoves: "on"`.

Wrong reports (no program is changed):

- [x] **A tool number given as a variable** (`T#5 M6`, Sinumerik `T=R5 M6`) is booked to the `T` before it in the tool list, Extents, Statistics and Time and the program map. Fanuc lathe `T#5`, Okuma `T=V5` and Klartext `TOOL CALL Q5` are not seen as a change at all. Cause: `tool_list.rs` about l. 1023, `modal.rs` about l. 2018, `src/lib/core/profiles/outline.ts` about l. 694 fall back to the last tool. Fix: the existing "tool change without a tool number" path.
- [x] **Address Arithmetic says nothing about a call** (`M98`, `G65`, `MODIN`): the words it changes are right, the called program is not touched and no row says so.
- [x] **Extents merges work offsets that differ only in their number** (`G54.1 P1`/`P2`, Okuma `G15 H1`/`H2`, Klartext cycle 247) into one row. Cause: `extents.rs` `change_offset` (about l. 577) compares the code only.
- [x] **Sinumerik `TURN=R1`** (turns as a variable) is read as no extra turn by Extents, the time estimate and the backplot.
- [x] **`M19 S90`** (spindle orientation, an angle) was scaled by Scale Spindle Speed. It now honours the words an entry owns (`ownWords`), and the Sinumerik `M19` declares `S` (older Siemens manuals). Fanuc, Okuma and Klartext are left as they were: none of their manuals writes the angle as `M19 S…`, so an `S` there is still scaled.
- [x] **Sinumerik `G505`–`G599`** are not in the database; Extents counts their positions under `G54`.
- [x] **Address Arithmetic after a one-shot cycle inside a modal one** (constructed: an Okuma lathe `G74` inside `G181`) changes a block of the outer cycle without a row (`address_arithmetic.rs` about l. 2329).

Checked and found right: `G65` and `G66` (refused), a motion code after a cycle code in one block, Sinumerik `TURN=3`, Klartext cycle 8 and Sinumerik `MIRROR` cancelled per axis.

## Waiting on the owner or a control expert, after the tag

These stay marked in the app ("verify" on a machine fact, "review pending" on a template or a code entry) until someone with the control or the machine reads them. They have no date. See [part C of the finish plan](docs/planning/v1.2-finish.md#c-kept-marked-after-the-tag-no-longer-holds-the-tag).

- [ ] **The review pages** in [`docs/planning/reviews/`](docs/planning/reviews/README.md), the open boxes in each:
  - [templates](docs/planning/reviews/templates.md): 111
  - [code data](docs/planning/reviews/code-data.md): 325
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

- [ ] **Fanuc data lines (`G10 L52` … `G11`), what is left** (Renumber, Remove Block Numbers and the commands that change text are fixed): **Compare** with *Block numbers* on ignores the `N`, so two programs that differ only in a parameter number come out equal (`dropsBlockNumber` in `src/lib/core/compare/index.ts`; this one is silent). Go to Block and Block Range take a parameter number for a block number. The Program Map and the tool segments take a `T101` on a tool management line for a tool call, and the modal state behind the hover and the inspector keeps its `F`, `S` and `T` after the `G11` (both shown by a run on the lathe). Extents and Statistics count such lines as positions gEdit cannot read (shown by a run); Backplot uses the same reader (read in the code, not run). Translate, run on a selection that starts inside the data, would shift an `X`, `Y` or `Z` there (no Fanuc format has one). The rule to use is `src/lib/core/nc/dataEntry.ts`, in the crate `data_entry.rs`.
- [ ] **Okuma feed per revolution without `G95`:** the shipped `face-drill` (`G74`), `threading` (`G71`) and `lap-rough-finish` write none of their own.
- [ ] **Okuma `G178`/`G179`:** the words `LD` and `LK` are not in the entry, because the reader does not take `LD5` as the address `LD`.
- [ ] **Okuma cycle entries of before:** their hover parameters still allow 0 for `D`, `F`, `H` and `L`.
- [ ] **Fanuc `G8` and `G54.4`** cannot carry the "alone" flag yet: the check would report the code's own `P` word.
- [ ] **Fanuc lathe `rough-finish`:** the depth of cut still accepts 0.
- [ ] **Gaps per control:** [the control help coverage page](docs/planning/control-help-coverage.md).
- [ ] **Manuals that have arrived:** programming manuals for Citizen, Traub and WFL presets are in the knowledge base now; see the last section of [the coverage page](docs/planning/control-help-coverage.md#controls-in-the-knowledge-base-that-gedit-has-no-profile-for). (The OSP-P200M manual is used: the Okuma machining-centre dialect, roadmap R9, is done.)

## Okuma machining centre, still open

Dialect `okuma-osp-mill` ([D7.1](docs/planning/more-dialects.md#d71-okuma-osp-machining-centre)); nothing was tried on a machine.

- [ ] **`G301`–`G349` have no code entries** (builder macros): `G15 H1` / `G0 X0 Y0` / `G301` / `X10`, Address Arithmetic X +5 changes the `X10`, with only the unknown-code row.
- [x] **`G15 H=VC1`** was read as a work coordinate system: `VC1=0` / `G15 H=VC1` / `G0 Z300`, a shift in Z moved a machine position. The system is now unknown until the next `G15` with a plain number, and the positions are left.
- [ ] **A program without `G15`** is read as work coordinates, although the control restores the last choice: `G0 X0 Y0 Z300` on a machine left in `H0`.
- [ ] **A length offset in machine coordinates:** `G15 H0` / `G56 H1 Z100`; the travel check compares the `Z` as written. The manual does not say how the offset acts there.
- [ ] **Cycles under `G18` or `G19` are refused:** `G18` / `G81 X10 Z10 Y-10 R2 F100`.
- [ ] **A `G71` with `X` or `Y` is refused:** `G71 X50` / `X5 Y5`.
- [x] **The summary of Translate, Rotate and Mirror** counted a block under `G15 H0` among the returns to the reference point: `G15 H0` / `G0 X100`. It now says "1 position in machine coordinates".
- [ ] **Statistics and Time does not time feed per revolution:** `S1000 M3` / `G95 G1 X10 F0.1`; the unit of the spindle speed is not set.
- [x] **Address Arithmetic on `F`** knew no stored feed: `G1 X10 F100`, F ×0.05 wrote `F5`. It now writes `F5.` and leaves a stored `F5` with a row. The inspector and the cycle form write a one-digit result with a point too.
- [ ] **`T1 M6 T2`** gets no report, although the control takes `T2` and ignores `T1`.
- [x] **Extents, hover and inspector:** Extents lists `G15 H0` / `G16 H0` positions as machine positions (`G16 H0 X0`); hover and inspector show a stored feed without a rate (`G1 X10 F5`); the inspector keeps the speed and shows `S90` after `G297` as a spindle position.
- [ ] **Extents under an unknown system:** `G15 H=VC1` / `G0 X10`; the row says "coordinate frame of G15".
- [ ] **Three places track the spindle position themselves** (Scale Spindle Speed twice, Tool list, through `word_marks::set_spindle_word`) beside the modal interpreter. One reading would be enough.

## Haas and Mazak, still open

Dialects `haas` and `mazak` ([D7.2](docs/planning/more-dialects.md#d72-haas-milling-and-mazak-eiaiso)); nothing was tried on a machine or on real output. A `/` separates blocks.

- [ ] **Arcs with a turn count count one turn** (Haas): `G1 Z-20. F500.` / `G91 G3 I-10. Z2. L6` / `G90 G98 G81 X5. Y5. Z-22. R-19. F100.` / `G80`. Expand returns to `Z-18.` (should be `-8`); Extents and Time count one turn.
- [ ] **`G91` is read as modal** (Haas): `G0 X0. Y0. Z50.` / `G91 X10.` / `X20.`; with setting 29 on it holds for one block.
- [ ] **A `G31` entry without words before a drilling cycle** (both, only with a user's code file; the shipped data lists the words): `G31 …` / `G98 G81 …`; Expand writes `G31 Z-10.` for the cut.
- [ ] **`M96` jump** (Haas): `M96 P500 Q8` / `G1 X30. Y5. F100.` / `N500 G1 Y40.`, selection `N500`: rotated from the path that did not jump. `IF [..] GOTO500` is refused.
- [ ] **Local part called by `M97`** (Haas; plain Fanuc `M98 Q500` does the same): `M97 P500` / `G0 X5. Y5.` / `M30` / `N500 G1 X30. F100.` / `M99`, selection `N500`: rotated as if from `X5 Y5`.
- [ ] **False reports on a part behind `M30`** (Haas; the spindle warning on both marker fixtures): `O1000` / `N50 M97 P1000 L2` / `N60 M30` / `N1000 G1 X5. F100.` / `N1010 M99`: "never runs", and "spindle is stopped".
- [ ] **`M101 I1.`** (Haas): Rotate refuses, `word-unknown`.
- [ ] **Second feed `E`** (Mazak): `G98 G77 X5. Y5. R-22. Z-20. Q40. F100. E500. J1`, feeds 50 %: `E` left as written, with a note.
- [ ] **The alone check does not know a code's own words** (Mazak): `G68.2 X10. Y0. Z0. I0. J30. K0.`; the `wordsAreData` stand-in stays.
- [ ] **Address Arithmetic multiplies counts and numbers** (both): ×2 on `G34.1 X50. Y50. I20. J0. K6`, `G81 .. L3`, `G84 .. H100`, `G61.1 P3`, `G2 .. P2` (Mazak); `G12 .. D1 L3`, `G187 P2`, `G103 P5` (Haas).
- [ ] **Spiral follow-up is refused only through the frame mark** (Mazak, optional): `X30. Y0. I-20. J0. P1` under `G2.1`.
- [ ] **The tool tip note names a Fanuc parameter** (both): `G43.4 H1 Z20.` / `G1 X50. Y20. A5. F100.`, Translate: names 19696; on Mazak it is F85 bit 2.

Found while the guide was written (not in the list above):

- [ ] **Remove Comments removes Haas data:** the text of `G47 …`, `M95 (hh:mm)` and `M109 (…)`.
- [ ] **Extents counts the centre or start position only** (Haas): `G12 Z-5. I50. K60. Q2. D1 F100.` or `G70 I20. J0. L6`; nothing is "not resolved".
- [ ] **Statistics and Time counts one turn of a helix with `P`** (Mazak): `G2 X0. Y0. Z-12. I10. J0. P6 F100.` gives the same feed length as `P1`.

## After v1.2.0

One milestone at a time, each when the owner says so: [part D of the finish plan](docs/planning/v1.2-finish.md#d-after-v120).

- D1 NC correctness, D2 speed, D3 code leftovers, then the rest of part D.
- D7 more dialects: [the plan](docs/planning/more-dialects.md) is started on the owner's word (2026-12-25). D7.1 (Okuma machining centre) is built and documented, with its command changes; before it lands it needs the full gate on a pull request and your review of its 436 code entries and 31 templates ([D7.1](docs/planning/more-dialects.md#d71-okuma-osp-machining-centre)). D7.2 (Haas and Mazak milling) is built and documented on its branch; before it lands it needs the registration, the gaps under *Haas and Mazak, still open*, the full gate on a pull request and your review of its 274 code entries and 73 templates ([D7.2](docs/planning/more-dialects.md#d72-haas-milling-and-mazak-eiaiso)).
- Not planned: [the roadmap](docs/planning/roadmap.md#not-planned). Native menus on Windows and Linux are in it.

## Wave Y — later (left over from Wave X)

The tracker, harness and code leftovers named in the archived list are in [part D](docs/planning/v1.2-finish.md#d-after-v120) (D1 to D3). The ones with no home there:

- [ ] Runtime scenarios skip the risky paths: the quit dialog's Save All is never clicked, no dropped symlink, no dropped folder (state unknown since 2026-10-28).
- [ ] Harness gaps: window-geometry restore is untested, `expectExit` only queues, `h.disk` cannot remove or list (state unknown since 2026-10-28).
- [ ] Timing-sensitive tests: the wall-clock tests over 100,000 lines and the typing budgets run as the `test:slow` project; the first runner check of their budgets has not been made (state unknown since 2026-10-28).
- [ ] Guard leftovers: the regex guard does not cover the sibling reads of `check()`, `resolveLines`, the pattern tester and the touch path of the channel store (state unknown since 2026-10-28).
