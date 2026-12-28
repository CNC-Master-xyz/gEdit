# Roadmap

What gEdit has, what is open and what comes next, on one page. Since 2026-12-28 this page is also the list of open items: it replaces `TODO.md` and the finish plan of v1.2.0. Nothing is open work unless it is on this page.

- The history of Phases 0 to 4, row by row, with the releases: [the roadmap as it stood on 2026-12-28](archive/roadmap-2026-12.md).
- The lists this page was made from, with their finished items: [the TODO list of 2026-12-28](archive/todo-2026-12.md) and [the finish plan of v1.2.0](archive/v1.2-finish.md).
- How gEdit is built and why: [architecture.md](architecture.md). The other plans: [the planning index](README.md).

Legend: size **S** a day or two, **M** one to two weeks, **L** several weeks, for a part-time contributor ([conventions](README.md#conventions-used-in-these-documents)). The sizes on this page are first guesses.

## Status (2026-12-28)

- **Released:** v1.2.0 (2026-12-08), the first public 1.x release. It holds Phases 0 to 4, the eleven built-in commands written in Rust, the Backplot and the Insert panel. It is on `main`.
- **On `dev`, not released:** the control help round, seven more dialects (thirteen in all), the settings dialog in its new form, step 1 of the calculator and the fault fixes in the built-in commands of 2026-12-25 to 2026-12-28. The [CHANGELOG](../../CHANGELOG.md) lists them under *Unreleased*.
- **Now: [Phase 5, Clean table](#phase-5-clean-table).** Every open item and every backlog item is done or closed in one phase, on `dev` (the owner, 2026-12-28). The owner's answers of the same day put the views of the program and steps 2 and 3 of the calculator into the phase too ([5k](#5k-views-of-the-program-and-the-calculator)).
- **Next: [Phase 6, UI improvement and optimisation](#phase-6-ui-improvement-and-optimisation-next).** It starts from an empty list when Phase 5 has met its exit. `dev` is released together with it, not before (the owner, 2026-12-28).
- **Not planned** ([list below](#not-planned)): simulation, removal of material, DNC, program management, conversational formats and native menus on Windows and Linux.

## What is built

| Phase | What it gave | Plan of record | State |
|---|---|---|---|
| 0 Foundation | The Tauri and SvelteKit app with a bundled Monaco, Fanuc and Klartext highlighting, the program map, open and save | [Phase 1 plan](phase-1-implementation.md) | released |
| 1 MVP editor for CAM output | Tabs, encoding and line endings kept, profiles as data, renumber and clean-up, hover help, compare, the script contract | [Phase 1 plan](phase-1-implementation.md) | released |
| 2 Real CAM output, safely | Lathes, Okuma and Sinumerik, machine configurations, backup and recovery, program checks, extents, address arithmetic, NC-aware compare and search, multi-channel programs, profiles and code files of the user's own | [Phase 2 plan](phase-2-implementation.md) | released |
| 3 Understand and write | The modal interpreter in the app, the code inspector, hover in context, motion colours, parametric templates | [Phase 3 plan](phase-3-implementation.md) | released |
| 4 Comfort and geometry | Translate, rotate and mirror, drilling-cycle expansion and time, typing help, split and channel views, Find in Folder, keys and packages of the user's own, the profile form | [Phase 4 plan](phase-4-implementation.md) | released |
| After Phase 4 | The eleven commands built in, in Rust, with no shipped Python; demo scripts; the [Backplot](backplot.md); the Insert panel | [architecture.md](architecture.md), [deepening.md](deepening.md) | released in v1.2.0 |
| Since v1.2.0 | [More dialects](more-dialects.md): Okuma machining centre, Haas, Mazak milling and series T, Brother, Heidenhain DIN/ISO, Fagor, and Sinumerik programs in ISO mode; [the control help round](control-help-coverage.md); [the settings dialog](settings-ui.md); [the calculator](calculator.md), step 1 | the notes linked in this row | on `dev` |

## Phase 5: Clean table

**Goal.** Every open item and every backlog item is done or closed, so that Phase 6 starts from an empty list. One phase, no releases in between.

Decided by the owner on 2026-12-28: all open positions and all backlog items are done in one phase; the work is merged on `dev`, not on `main`; the reason is a clean table before the work on the user interface and on speed begins.

### Rules

- **Where the work goes.** Each piece is built on a branch from `dev` and merged into `dev`. Nothing of Phase 5 goes to `main`, and no release is cut inside the phase or at its end: `dev` is released together with Phase 6 (the owner, 2026-12-28).
- **An item leaves this page in one of three ways.** *Done:* the box is ticked in the commit that does the work. *Closed:* the owner decides against it, and it moves to [Not planned](#not-planned) with the reason. *Parked:* it moves to [Waiting on a fact](#waiting-on-a-fact-not-open-work), and only when the missing thing is a fact nobody here has (a machine, a real program, a manual page) and gEdit is on the safe side until then: it refuses, or leaves the text as written and says so, or shows the value as *verify*.
- **A fault that changes a program wrongly without a word comes first** in its package. "Without a word" means no refusal, no row and no note.
- **Every fix has a test that fails without it.** The built-in commands are in `src-tauri/crates/gedit-nc/src/`. A change of code data or of the modal state is a change of its own, with every reader of the changed member listed ([CODING_STANDARDS.md](../../CODING_STANDARDS.md)).
- **No new feature** beyond the ones listed in [5i](#5i-backlog-features) and [5k](#5k-views-of-the-program-and-the-calculator).
- **What the work finds on the way.** A new fault that changes a program wrongly without a word is added to its package and fixed in the phase. Any other finding is added at the end of its package; at the exit the owner says for each: fix it now, close it or park it.
- **An item has a number** (`5a-07`). A commit, a test and a pull request name the number of the item they close. A new item gets the next free number of its package; numbers are not used twice.

### Exit

Phase 5 is done when all of this holds:

1. No box is open in 5.0 to 5j: each is ticked, or the item has moved to Not planned or to Waiting on a fact, with its reason.
2. Every question to the owner in [5.0](#50-prelude-the-owners-answers) has an answer.
3. The gates pass on `dev`: the type check with 0 errors and 0 warnings, the unit tests, the crate's format, lint and tests, the build and the docs link check; CI on GitHub for `dev`; the macOS runtime suite on GitHub, the whole of it, once.
4. The CHANGELOG has a line under *Unreleased* for every change a user can see, and the user guide says what the app does.
5. Every item under Waiting on a fact names the fact it waits for.

### Packages and order

| Package | What | Open items | Size |
|---|---|---|---|
| [5.0](#50-prelude-the-owners-answers) | The owner's answers to the collected questions | 1 (14 answered on 2026-12-28) | S |
| [5a](#5a-position-commands) | Translate, Rotate, Mirror and Address Arithmetic | 46 | L |
| [5b](#5b-feeds-speeds-taps-and-the-tool-list) | The two scale commands, the taps, the tool list and what the modal state reads as a feed or a speed | 23 | L |
| [5c](#5c-cycles-reports-checks-and-the-backplot) | Expand Drilling Cycles, Extents, Statistics and Time, Check Program, Renumber, the Fanuc data lines and the Backplot | 26 | L |
| [5d](#5d-the-dialects-added-since-v120) | What is left in each dialect added since v1.2.0 | 56 | L |
| [5e](#5e-speed) | Timings and the slow paths | 10 | M |
| [5f](#5f-app-settings-and-code-leftovers) | The app window, the settings dialog and code leftovers | 21 | M |
| [5g](#5g-tests-ci-and-checks-in-the-app-window) | Tests, CI, the runtime suite and the checks nobody has made in a real window | 11 | M |
| [5h](#5h-control-help) | Code entries and templates: the known faults and the gaps per control | 10 | L |
| [5i](#5i-backlog-features) | The eleven backlog features | 11 | L, several times |
| [5j](#5j-docs-and-the-exit) | The user guide, the screenshots, the records and the exit gates | 6 | M |
| [5k](#5k-views-of-the-program-and-the-calculator) | The five views of the program and steps 2 and 3 of the calculator | 7 | L, several times |
| | **Together** | **226** | |

The counts are those of 2026-12-28, after the owner's answers. The number of today: `grep -c '^- \[ \] 5' docs/planning/roadmap.md`.

### How the phase is run

The owner asked on 2026-12-28 for the phase to be done as fast as possible, with the work in parallel. So the order of before (5a, 5b, 5c and 5d one after the other) is given up. The items are worked in *lanes*. A lane is cut by the part of the code it changes, not by package, so that two lanes rarely change the same file. The lanes run side by side, each in a session and a work tree of its own, on a branch from `dev`, and each merges into `dev` in pull requests of a few items. An item keeps its number and its place on this page; the table says which lane takes it.

| Lane | What it changes | Items |
|---|---|---|
| pos | Translate, Rotate, Mirror, Address Arithmetic and the ways to a block | 5a-04 to 5a-58; 5c-13; 5d-02, 5d-12, 5d-15, 5d-25, 5d-26 |
| feeds | The two scale commands, the taps and threads, the Tool List, the feed and speed in force, the inspector | 5b-01 to 5b-23; 5d-08, 5d-10, 5d-23, 5d-34, 5d-35, 5d-37, 5d-41, 5d-47, 5d-51, 5d-57 |
| cycles | Expand Drilling Cycles, Extents, Statistics and Time, Edit Cycle, the Backplot | 5c-01, 5c-02, 5c-04, 5c-14 to 5c-18, 5c-22 to 5c-26; 5d-03, 5d-04, 5d-05, 5d-07, 5d-13, 5d-17, 5d-18, 5d-19, 5d-21, 5d-27, 5d-28 |
| checks | Check Program, Check Wait Codes, Renumber, the Fanuc data lines, the program map | 5c-03, 5c-05 to 5c-12, 5c-19 to 5c-21; 5d-06, 5d-20, 5d-29, 5d-30, 5d-32, 5d-36, 5d-44, 5d-45, 5d-48, 5d-50, 5d-53 |
| dialects | How a program is read, coloured, searched and recognised | 5d-09, 5d-16, 5d-22, 5d-24, 5d-31, 5d-33, 5d-38, 5d-39, 5d-40, 5d-42, 5d-43, 5d-46, 5d-49, 5d-52, 5d-54, 5d-55, 5d-56 |
| app | The app window, the settings dialog and code leftovers | 5f-01 to 5f-21 |
| help | Code entries and templates | 5h-01 to 5h-10; 5d-01, 5d-11 |
| ci | Tests, CI and the runtime suite on GitHub | 5g-01 to 5g-05; of 5g-10 and 5g-11 what a hosted runner can answer |
| design | The design notes of the features, for the owner to read | one note for each of 5i-01 to 5i-11 and 5k-01 to 5k-07 |

What comes after these lanes, started by the coordinating session:

- **5e, speed,** when the lanes pos, feeds, cycles, checks and dialects have merged, so that the code it measures is the code that stays.
- **The features of 5i and 5k,** each when its design note is read by the owner. A feature that reads NC values, or builds on the Backplot, also waits for the lane that changes that code.
- **5g-06 to 5g-09,** the checks in a real window on the owner's Mac, at a time the owner names, because they take the mouse and the keyboard.
- **5j, the docs and the exit gates,** last.

What the parallel work costs, and the rule for it: two lanes can change the same recorded run. A recorded run or a resolved fixture is regenerated, never merged by hand. A pull request that changes the crate, the code data or the fixtures is merged only with a green CI run on a head that holds every such change of `dev`. A new item gets its number from a range of its lane, so that no number is used twice.

### 5.0 Prelude: the owner's answers

Questions collected from the items below and from the design notes. Each is asked once; the answer is written here, and the item it belongs to is then done, closed or parked.

- [x] 5.0-01 **The decisions of bug-fix round 1 you may veto**: the defaults are in [the record, section 2](archive/bugfix-round-1.md#2-owner-decisions-and-the-defaults-taken). **Answered on 2026-12-28:** All stand.
- [x] 5.0-02 **The Linux package name** (optional): the `.deb` is called `g-edit` (from the product name) and installs `/usr/bin/gedit-nc`. A change needs a decision on the product name, not on the code. **Answered on 2026-12-28:** The package keeps the name `g-edit` and the command `gedit-nc`.
- [x] 5.0-03 Settings dialog: **The list of machines or profiles beside the form** was left out on purpose (the form keeps the whole width). Say so if you want it after all. **Answered on 2026-12-28:** It stays as it is, without the list ([Not planned](#not-planned)).
- [x] 5.0-04 Okuma OSP-P300S: **`TL=` on a machine with 200 or more offsets:** without a machine `TL=012112` is read as tool 21, not tool 12. The program does not show which is meant. Should the tool list say once that it assumed two-digit offsets? **Answered on 2026-12-28:** Yes: the tool list says once that it assumed two-digit offsets (5d-57).
- [x] 5.0-05 Heidenhain DIN/ISO: **D7 line:** which of the rest of D7 are wanted, and whether a first release with every position command refusing is worth shipping. **Answered on 2026-12-28:** It ships as a first version, marked so, with the position commands refusing. What else of D7 was wanted is settled by what was built and what was dropped on 2026-12-26.
- [x] 5.0-06 Fagor: **Decided in the working session, for you to confirm:** the name "Fagor CNC 8065/8070, milling"; milling before turning; no file extension; Scale Spindle Speeds refuses. The 8060 is not named, because no manual proves it. **Answered on 2026-12-28:** All four stand.
- [x] 5.0-07 Fagor: **A plain program cannot be told from Fanuc or Sinumerik.** Is a question wanted when a program has the cycle form with `Z` and `I` and no `R` (`G81 Z2 I-10`)? **Answered on 2026-12-28:** No question: the program opens as Fanuc or Sinumerik, and the user sets Fagor by hand or through the machine ([Not planned](#not-planned)).
- [x] 5.0-08 **WFL:** is a warning wanted for the diameter switch inside `TLCH1` and `TLCH4`, or is the paragraph in the guide enough? **Answered on 2026-12-28:** The paragraph in the guide is enough ([Not planned](#not-planned)).
- [x] 5.0-09 **Mazak, the second feed `E`** ([5d](#haas-and-mazak)): does Scale Feed Rates scale it with the feeds, or leave it as written with a note, as now? **Answered on 2026-12-28:** `E` is left as written, with the note, as now. The item 5d-14 is closed ([Not planned](#not-planned)).
- [x] 5.0-10 **Calculator, the source of the starter values:** may the materials table name the book its ten starter rows were calculated from ([calculator.md](calculator.md#open-points))? **Answered on 2026-12-28:** No: the source is not named. The name goes out of the app and the user guide (5f-19).
- [x] 5.0-11 **More dialects, the three working decisions of the prelude**, taken as proposed on 2026-12-25 and never confirmed ([more-dialects.md](more-dialects.md#questions-for-the-owner)): a Fanuc-like control is chosen automatically only on a decisive marker; a control is a child profile or a preset as the plan proposes; a dialect ships without a real program, marked "not tried on real output". **Answered on 2026-12-28:** All three stand.
- [x] 5.0-12 **`@lucide/svelte`:** may the dependency be downloaded, so that the icons move from `lucide-svelte` to it ([5f](#5f-app-settings-and-code-leftovers))? **Answered on 2026-12-28:** Yes (5f-18).
- [x] 5.0-13 **The proposed features:** do the views of the program and steps 2 and 3 of the calculator stay outside Phase 5, or are they part of it? **Answered on 2026-12-28:** They are part of Phase 5, all of them: package [5k](#5k-views-of-the-program-and-the-calculator).
- [x] 5.0-14 **The release after Phase 5:** is `dev` released when the phase has met its exit, or together with Phase 6? This page plans no release. **Answered on 2026-12-28:** Together with Phase 6. No release at the end of Phase 5.
- [ ] 5.0-15 **Decided in the working sessions of 2026-12-27 and 28, for you to confirm** (all are built and on `dev`): (1) Rotate and Mirror *refuse* a selection that starts with a plunge in front of its first X or Y (5a-01); the other way would be to write X and Y into the plunge, which makes it a slanted move through the part. Translate does write the word there, as before, and warns that the plunge became a ramp. (2) An unknown code above a selection is a *warning* that names the code and its line, and the position command still runs; it refuses only for what gEdit knows to be in force. (3) A program that nothing in the file calls and that ends with `G91 G28 Z0.` or `M99` is changed with one warning, not refused. (4) An incremental move in Mirror or Rotate below a position the text does not give is a warning (`start-unwritten`), not a refusal. (5) The scripts that wrote the code files of the dialects added since v1.2.0 are not in the repository; say so if they should be taken in under `scripts/`.

### 5a Position commands

Translate, Rotate, Mirror and Address Arithmetic. All of these are in v1.2.0 unless an item says otherwise; "pull request #17" is the change of 2026-12-27 that made the commands read every way to a block (a jump, a loop, a call). A `[` and a `]` in a sample mark the selection, and a `/` separates blocks.

The branch `fix/position-silent-three` (2026-12-27 and 28) closed the first three items. Its own findings are 5a-34 to 5a-49, at the end of this package.

Changed or left wrongly without a word; these come first:

- [x] 5a-01 **Next fix: Mirror and Rotate plunge at the unturned point when the first selected move writes only Z.** An ordinary selection: `G0 X30. Y10. Z50.` / `[G1 Z-5. F100.` / `X50.` / `Y40.` / `G0 Z50.]`. Rotate by 90 degrees leaves `G1 Z-5.` at X30 Y10 and writes `X-10. Y50.` behind it, so the tool plunges beside the turned contour and cuts across the part; Mirror the same (`X-50.`). Nothing says so. Older than pull request #17. Translate adds the missing word and is right. *In work on the branch `fix/position-silent-three` (2026-12-28).* *Done 2026-12-28:* Rotate and Mirror refuse a selection that feeds down or drills in front of its first X or Y, and a rapid move down in front of a cut; Translate keeps adding the word and warns that the plunge became a ramp.
- [x] 5a-02 **Translate in Z adds a Z word behind a retract that gEdit does not follow.** Klartext `L Z-5 F100` / `L X+30` / `L M140 MB MAX` / `[L X+9 Y+9 R0 FMAX` / `L Z-3 F100]` becomes `L X+9 Y+9 Z-4 R0 FMAX`: a rapid at depth (`M140 MB` moves away along the tool axis, TNC 640 technical manual, NC software 34059x-09, p. 2819); `PLANE ... MB MAX` the same. Brother `G0 Z50.` / `T2 M6` / `[G0 X9. Y9.` / `G43 H2 Z50.]` becomes `G0 X9. Y9. Z51.` without a length offset; `G100 T2` and `G30 P2` the same. Sinumerik `G74 Z1=0` and `G75`: `G0 X9 Y9 Z51`. Older than pull request #17, which closed it only where the selection starts on a block that `/` or an `IF` can pass over, or where a jump comes in below its first move (`note_retract` in `translate.rs`); the plain form needs the same rule. *In work on the branch `fix/position-silent-three` (2026-12-28).* *Done 2026-12-28:* no Z is added behind such a retract; a cycle or a call ends the retract; where the height is then not known, the run refuses.
- [x] 5a-03 **Rotate and Mirror over a change of the zero point:** `G54 G0 X5. Y5.` / `G55` / `G0 X20.`, turned by 90 degrees, becomes `G0 X-5. Y20.`: the 5 is the Y of `G54`, not of `G55`. Every mill dialect, a whole program and a selection, without a word. Older than pull request #17. A block behind such a change has to write both words, or the run refuses it. *In work on the branch `fix/position-silent-three` (2026-12-28).* *Done 2026-12-28:* a block behind the change that needs a word it does not write is refused with the line of the change; Translate refuses where it would add a word of the old zero point.
- [ ] 5a-04 **Sinumerik, `/` and `/1` are two skip levels** (`/` is `/0`, the first one; 840D sl NC programming 2019, p. 53), but gEdit takes them as one switch, as other controls do: `/1 ROT RPL=30` / `/ ROT` / `[G0 X20 Y3]` is changed by all four position commands, although the frame can still be on. Older than pull request #17. The other way round `/0 ROT RPL=30` / `/ ROT` is refused, although it is one level.
- [ ] 5a-05 **What the position commands still do not see on another way to a block** (a jump, a loop, a call; all found by runs, the lines above the block are judged): a `B` axis a Fanuc lathe profile does not have (`G0 B30.` at the end of a loop, Mirror is silent); a shift of the zero point (`G52 X5. Y5.` at the end of a loop, Mirror and Rotate do not warn); a Sinumerik lathe `MCALL CYCLE81(...)` at the end of a loop (Translate and Address Arithmetic change `X`; Mirror refuses).
- [ ] 5a-06 **Address Arithmetic on a whole program with a Klartext keyword gEdit does not know** (`FUNCTION PARAXMODE X Y W`): no warning. On a selection all four commands give one, on every way that leads there. The warning names `FUNCTION` only.
- [ ] 5a-07 **`G91 G28 B0.` after `G0 B30.`**: Translate still takes the table for turned, after `G0 B#1` it does not.
- [ ] 5a-08 **A subprogram nothing in the file calls, above another one** (`O2` … `N10 M98 P3 L3` / `G91 G0 Z50.` / `M99` / `O3` / `G0 X3. Y7.` / `G0 X0. Y20.` / `[N20 G90 G0 Z5.]`): the second pass of `O3` comes from `G91`, but no way that begins at `O1` leads there, so Translate changes the block without a word. The warning for a program that nothing calls (`program-again`) is not given for it either, nor for one that ends in Sinumerik `RET` or Okuma `RTS`.
- [ ] 5a-09 **Translate, a subprogram whose first selected move leaves out a shifted axis** (`G90 G0 X0. Y0. Z50.` / `M98 P2` / `M30` / `O2` / `G0 X0. Y0.` / `G0 Z50.` / `M99`, the two moves selected, a shift in Z): it is changed without a word, although the first move runs at the height of the caller, which does not move. It is refused only where the lines above `O2` end with other modes than the call has. As before; found 2026-12-27.
- [ ] 5a-10 **A jump or a loop inside the selection that passes over its first moving block** (`IF[#1EQ1]GOTO9` / `G90 G0 X0. Y7.` / `N9 G91 G0 X5.`, all selected; a `WHILE` whose body does not run once): the block behind it starts at the unmoved point of the lines above, and Translate, Mirror and Rotate do not say so. As before; found 2026-12-27 by random programs. Refusing every loop that might not run once would refuse plain programs.
- [ ] 5a-11 **A code inside a macro called by `G66`** (`G66 P9010`, and `O9010` in the same file holds `G91` or `G68`): the position commands do not see it at the blocks the macro runs behind.
- [ ] 5a-12 **`IF[...]THEN G69`** is believed: the position commands take the frame for ended, as before, although the block may not run it.
- [ ] 5a-13 **Rotate on a whole program, a move behind `IF[...]THEN`** (`IF[#1EQ1]THEN G0 X5. Y7.` / `G1 X5.`): the block is taken as one that always runs, so the block behind it is turned from Y7 only. In a selection it is judged as one that may not run. As before; found 2026-12-27 by random programs.
- [ ] 5a-14 **A jump back from more than 50,000 lines below a selection** is not seen by Translate, Mirror and Rotate, because these lines are not sent and nothing says so. They could get every line (`WHOLE_PROGRAM_COMMANDS`).
- [ ] 5a-15 **A `B` axis on a Fanuc lathe:** the profile has no `B`, so Translate moves the blocks below `G0 B30.` and only lists the word as left; Mirror refuses. A mill refuses both. The same holds on the Okuma and Sinumerik lathes, and on Mazak series T for an added word (found 2026-12-28 by random programs). On a turning centre `B` often turns the tool and not the part, and then the shift is right: to decide first.
- [ ] 5a-16 **Translate, a selection in the other unit:** in a `G21` program with `G20` above the selected lines the shift counts in inches there, where a run over the whole program converts it from millimetres. The message does not name the unit.
- [ ] 5a-17 **What a program called from another file leaves on** (a frame, a mode, a turned axis): the position commands take it as unchanged behind the call.
- [ ] 5a-18 **Address Arithmetic changes the lead of a thread** (Fanuc lathe, found 2026-12-26 by a run): `F` times 0.5 turns `G99 G32 Z-10. F1.5` into `F0.75` without a word; `G34`, `G92` and a tap under `G63` the same. Mazak series T leaves them and says so.

Refused or warned without need, or with a reason that is not true:

- [ ] 5a-19 **A selection of a part of a loop is refused with an untrue reason.** `G0 Z5.` / `WHILE[#1LT3]DO1` / `[G0 X20. Y5.` / `G1 Z-5. F100.` / `Y30.` / `G0 Z5.]` / `END1`: Translate in Z refuses (`selection-start`) because the next pass comes from `END1`, although it comes from the `Z5.` that moves with it. The same for Translate in X (`[G1 Y10.` / `X20.` / `Y0.` / `X0.]`) and Mirror (`position-unknown`). Before pull request #17 they were changed, and rightly. Selecting `WHILE` to `END1` works; the message should say that. It is most of the 1.3 % of random runs that were right before pull request #17 and are refused now.
- [ ] 5a-20 **Mirror and Rotate, a block reached under `G90` and under `G91`** are refused, although the same words are right for both where the shift of the centre is zero.
- [ ] 5a-21 **Address Arithmetic, a Sinumerik `MCALL` that `/` can skip** (`/N40 MCALL CYCLE81(...)` / `N50 X10 Y10`): the block behind it is left and listed, because the other way has no cycle there, where it was changed before. Both ways would take the same change. The program was made for a test.
- [ ] 5a-22 **A block with both words that runs under `G90` and under `G91`**: `X0. Y0.` is a point on one way and no move on the other; the position commands judge the modes, not the values.
- [ ] 5a-23 **Translate and Address Arithmetic refuse a subprogram below another one that ends with a turned axis** (`O2` … `G0 B30.` / `M99` / `O3` …, blocks of `O3` selected), although `O3` is called with `B` at 0. As before.
- [ ] 5a-24 **Position commands, a frame closed under crossed skip marks:** `/G68 X0. Y0. R30.` / `/2 G91` / `/2 G90` / `/G69` refuses everything below, in all four position commands, although all is closed on every way; it was changed before pull request #17. Safe, but a refusal without need.
- [ ] 5a-25 **Klartext, a label in front of the selection:** `L X+0 Y+0 Z+50` / `LBL 1` / `[L IX+20]` / `CALL LBL 1 REP 5`: Rotate refuses, and Mirror says that `LBL 1` leaves the position open, which is not so. Before pull request #17 both were changed, and the same loop on Fanuc is right.
- [ ] 5a-26 **Fanuc lathe, `G10 P1 X0.1 Z0.05` is a tool wear offset** (`P0` alone shifts the coordinate system; 0i-F operator's manual for lathes, B-64604EN-1, p. 165), but Mirror warns below it that the coordinate system is shifted. The text it writes is right.
- [ ] 5a-27 **A Sinumerik jump to a main block** (`GOTOB :20`) is not followed by the ways of the program; the position commands say that the target is not known and refuse a selection it could reach.
- [ ] 5a-28 **A rotary position after a local call is unknown** (all Fanuc-family mills): `M98 H500` / `N500 G1 X10.` with a rotary axis; Rotate and Mirror refuse behind it until `A`, `B` or `C` is written.

Carried from part D of the finish plan of v1.2.0 (2026-10-30) and checked against the code on 2026-12-28:

- [ ] 5a-29 **Sinumerik `POS` and `POSA`** are not read by Translate and Address Arithmetic (WY-NC-7): the crate does not handle them, and the Sinumerik code data has no entry.
- [ ] 5a-30 **Tool direction under `G43.5`, `G41.6` and `G42.6`:** `I`, `J` and `K` are read as a direction, so Rotate and Mirror refuse and Address Arithmetic leaves them. Left: a refusal reason of its own (it is `word-unknown` today), and turning the vector.
- [ ] 5a-31 **The modal state under `MCALL`:** a block with only `S` or `F`, or only `G0` or `G1`, does not count as a block that runs the cycle (`positions()` in `modal.rs`).
- [ ] 5a-32 **The information row for an extra axis** is written by Translate only, not by Rotate and Mirror (WY-NC-6).
- [ ] 5a-33 **`CYCL CALL POS` on a shift along the tool axis** is refused, with its definition. The variant that moves the Z of the call and keeps `Q203` is not built.

Found while 5a-01 to 5a-03 were fixed (2026-12-27 and 28). The first eight change or leave a program wrongly without a word, as in v1.2.0; the last two are a warning that is missing and refusals without need:

- [x] 5a-34 **Mirror, a selection whose first move does not write the mirrored axis, and the lines above do not say where the tool stands in it** (`G0 X#1 Y5.` / `[G0 Y20.` / `X3.]`, the same behind `M98 P100` and behind `G68` ... `G69`): the selection is changed to `G0 Y20.` / `X-3.` without a word, but the first move runs at the unmirrored X. Rotate refuses it (`position-unknown`), and behind a new zero point Mirror does too. Behind `G28 X0. Y0.` the tool stands at home, and the change is right. Every mill dialect; as in v1.2.0; found 2026-12-27. *Done 2026-12-28:* Mirror refuses such a block (`position-unknown`) when a line above has left the axis at a place the text does not give; where no line above writes the axis at all (a subprogram alone in its file) it changes the selection and warns (`start-unwritten`); behind `G28 X0. Y0.` and `G53` it stays right without a word.
- [ ] 5a-35 **Position commands, a selection behind a return of all axes** (`G28` or `G30 P2` without axis words, Haas and Mazak): Translate in Z adds no Z there, but in X and Y the word above still counts: `G28` / `[G90 G1 Y5.` shifted in X becomes `X6. Y5.`, although X stands at the reference point. Mirror and Rotate do the same. Whether the words without an axis move all axes needs a manual page per control. As in v1.2.0; found 2026-12-27 by random programs. Not followed either: `G20 HP=1` on an Okuma lathe (`G0 X9. Z0.` / `G20 HP=1` / `[G0 X5.]`, Z by 1, gives `X5. Z1.`; OSP-P200 LG61-094-R2, PDF p. 25; OSP-P300 LG32-163-R10, p. 185) and Sinumerik `G74 X1=0 Y1=0` (840D sl NC programming 2020, p. 357-358).
- [ ] 5a-36 **Translate, a selection behind a return that may be skipped** (`/G91 G28 Z0.` / `[G90 G0 X20.` / `G0 Z5.]`, in Z; `/G28 U0 W0` on a lathe): the first move stays without Z, which is right only where the `/` block runs. Left out, the tool goes on at the unshifted Z until `Z6.`. `/T2 M6` on a Brother is refused there. As in v1.2.0; found 2026-12-27 by random programs. The same for a skipped `SUPA`, `G53` or `G74`, and inside the selection (`[/X20` / `/SUPA Z0` / `X30]`).
- [ ] 5a-37 **Rotate and Mirror, a selection inside a loop that changes the zero point below it** (`WHILE` / `[G1 Y9.]` / `G55` / `END1`): the second pass starts from an X of the other zero point, and nothing says so. In the whole program, and with the end of the loop in the selection, both commands refuse.
- [ ] 5a-38 **Rotate and Mirror, a way down that counts as a way up:** behind a tool change or another retract that gEdit does not follow (`G1 Z-20.` / `G30 P2` / `[G1 Z-5. F100.` / `X50.`), a move to a Z above the last one of the program is taken for a way up and is not named.
- [ ] 5a-39 **Rotate and Mirror, moves down that are not seen as such:** `POS[Z]=-5` on a Sinumerik, `G37 Z-5.` on Haas, Mazak and Okuma.
- [ ] 5a-40 **Mirror, Klartext, a jump back over a new datum** (`LBL 5` / `L Y+9 F100` / `CYCL DEF 247 .. Q339=+2` / `FN 12: IF +Q1 LT +3 GOTO LBL 5`): nothing says that the second pass starts from an X of the other datum. Rotate refuses.
- [ ] 5a-41 **Translate in Z, a contour that goes on behind the selection:** `[G1 Z-5. F100.` / `X50.]` / `Y40.`: the lines behind stay at the shifted depth until a block writes Z. The warning `move-behind` covers the plane only (X and Y on a mill, Z and X on a lathe): with Z it would come on nearly every selection that ends with a retract. A warning only where the first move behind runs at feed could work.
- [ ] 5a-42 **The warning `move-behind` does not see every move that takes its start from the end of the selection:** a plunge or a drilling cycle there (`[.. X10.]` / `G1 Z-5. F100.`), a Klartext arc behind its `CC` and a polar move behind `G111`, the first move behind `WHILE`, `IF .. GOTO`, `G52`, `G10 L2` or `G92`, and on a lathe Mirror in Z (`[G1 Z-20.]` / `X40.`). The change itself is right. Nor behind the call itself, behind the end of the called program, at the end of a loop (`END1`, `ENDWHILE`, `CALL LBL .. REP`), behind `G68`, `G11` or `CYCL DEF 10`, and with `G91` in the block itself (`[X5.]` / `G91 X2.`). A setting of the zero point from the place of the tool is more than a way that changed: 5a-56.
- [ ] 5a-43 **Rotate and Mirror, a feed move along Z that is refused without need:** a move up when the height in front of it is not known (behind a drilling cycle, a call or `G55`: `[G1 Z30. F5000.` / `G0 X60. Y9.`), and a move down in the air behind a tool change (`[T2 M6` / `G43 H2 Z50.` / `G1 Z10. F5000.` / `G0 X60. Y9.`). The same for a rapid move in front of a feed move in X or Y: behind a drilling cycle (`G80` / `[G0 Z50.` / `G1 X5. F100.`), or when a retract stands between the two.

From the last check of that work (2026-12-28). All four are changed without a word, and v1.2.0 does the same:

- [ ] 5a-44 **Rotate and Mirror, a rapid move down in front of a block at feed that calls a cycle:** `[G0 Z-5` / `MCALL CYCLE81(5,0,2,-9)` / `G1 X50 Y5 F100` / `MCALL]` on a Sinumerik, `[CYCL DEF 200 ..` / `L Z-5 FMAX` / `L X+50 Y+5 F100 M99]` in Klartext. A rapid move down passes when the next move is a drilling cycle, because the cycle goes to its hole at rapid; here the calling block is an ordinary move with its own feed (840D sl NC programming 2019, p. 539; TNC 640 cycles 892905-18, p. 66; that the block keeps its feed is a reading of these pages). Without the cycle the selection is refused. No such gap was found in the Fanuc family.
- [ ] 5a-45 **Rotate and Mirror, a rapid move down that a call or a loop hides:** behind a call it is not named, where a feed move down gets `start-unwritten` (`G0 Z-5.` / `M98 P2` / `[G0 Z-5.` / `G1 X50. Y5. F100.]`). And what counts as surely up and as the next move follows the written order and `/`, but no jump and no loop: `G0 Z-5.` / `WHILE..` / `[G0 Z2.` / `G1 X50. Y5. F100.]` / `G0 Z90.` / `X30. Y7.` / `END1`.
- [ ] 5a-46 **Rotate and Mirror, a distance up when one way comes in `G90`:** with `/G91`, or a jump over the `G91`, in front of `[G1 Z5. F100.` / `G90 G0 X50. Y5.]`, the way without `G91` is a plunge, and nothing names it.
- [ ] 5a-47 **Rotate and Mirror, the rule for the program's only zero point reads the file, not the program:** the `G54` of `O1` counts for an `O2` that moves before its own `G54`; `O2` alone in a file is refused. Not seen as a shift of the zero point: `#[5200+21]=`, `G54.2 P1`, `G54.4 P1` and Klartext `FN 27: TABWRITE`.
- [ ] 5a-50 **Sinumerik `POS[X]=50` and `POSP[X]=(..)` stay as they are** when Mirror, Rotate or Translate changes the blocks around them, without a word. Belongs to 5a-29. Found 2026-12-28.
- [ ] 5a-51 **Mirror and Rotate, a selection where no word changes** (`G0 X30. Y10. Z50.` / `[G1 Z-5. F100.` / `X0. Y40.]`, Mirror in X): the answer is "nothing to change", but the plunge stays at X30 where the mirrored contour needs X-30. With `X2.` for `X0.` the same selection is refused (`selection-start`). The same for a rapid move down and for a drilling cycle. All mills. This and the items to 5a-58 were found 2026-12-28 by the random comparison `position_compare.rs`.
- [ ] 5a-52 **Okuma lathe, Translate never warns of `move-behind`** (`G90 G0 X50. Z2.` / `[X9.]` / `G1 Z0. F0.2`, in X). The Fanuc and Sinumerik lathes and the Okuma mill do.
- [ ] 5a-53 **Translate adds a word behind a turned table** (`G0 X5. Y5. Z50.` / `G0 B30.` / `[Z30.]`, in X, becomes `X6. Z30.`). A written `X30.` in the same place is refused (`rotary-turned`). All mills.
- [ ] 5a-54 **Klartext, Translate and Rotate behind a rotation that is closed again** (`L X-10 Y+7 Z+50` / `CYCL DEF 10.1 ROT+30` / `L Y+5` / `CYCL DEF 10.1 ROT+0` / `[L Y+0 FMAX]`): the X above the rotation is taken for the place of the tool. Behind `G68` ... `G69` and behind a Sinumerik `ROT` it is refused.
- [ ] 5a-55 **Mirror, an arc behind the selection that takes its `G2` or `G3` from there** (`[G0 X9. Y0.` / `G2 X20. Y0. R60. F100.]` / `X5. Y10. R60.`): the selection ends with `G3` now, so the arc behind it runs the other way round. Where its start point moves, `move-behind` comes but does not say this; where it does not move, nothing comes. All dialects but Klartext.
- [ ] 5a-56 **A zero point set from the place of the tool, behind the selection** (`[X30.]` / `G92 X10. Y5.` / `X50. Y7.`; `G50 X Z` on a lathe): the tool stands at another place, so the zero point and every block behind it move along, also a block with all its words. Nothing says so. In a loop the selection itself is then wrong.
- [ ] 5a-57 **Translate, a first move without the shifted axis, where no line above writes the axis but the program comes from somewhere** (`G90` / `M98 P900` / `[G0 X9.` / `Z2.]`, in Z): it is changed without a word. With any `Z` above the call it is refused.
- [ ] 5a-58 **Rotate and Mirror, a feed move down that another way hides** (`Z50.` / `IF[#1EQ1]GOTO10` / `G1 Z-10.` / `N10 G0 X9. Y40.` / `[G1 Z-5.` / `X9.]`: with the jump it is a plunge from Z50): the same behind a loop that may not run, behind a `/` block with the depth, and with `/G0` above the selection. 5a-45 names rapid moves only.

Left by the same work, not faults in a program:

- [ ] 5a-48 **Rotate and Mirror refuse the first block behind a zero code when it writes one plane word** (the cost of 5a-03): `G0 X0. Y0. Z50.` / `G54` / `X5.` / `Y9.`; `G55` / `G0 Z60.` / `G54` / `G0 X9.`; the same zero code again at a jump target; a change with `/`. About 0.3 % of the random runs that were right before. For the first zero code of a program the caution is fair, because the control's setting decides which zero point counts above it (Fanuc parameter WZR, B-63530EN-03, PDF p. 71-72). The rule could be narrower where the program shows that the same zero point was in force, or that no move was made under the other one.
- [ ] 5a-49 **What the random comparisons of 5a-01 to 5a-03 did not cover:** the runs that are wrong before and after (685 of 180,237 in the last comparison) were only sampled; in an earlier sample the largest group (115 of 219) was a rapid move along Z behind a new zero point; whether the rule for a rapid move down, built after it, closed that group was not counted. The generator of that comparison writes no loops. The second simulator, the one for jumps and calls, was run on Klartext, Haas and Fanuc mill only: not on the two lathes, Mazak milling, Okuma, Sinumerik and Brother.

### 5b Feeds, speeds, taps and the tool list

Scale Feed Rates, Scale Spindle Speeds, Address Arithmetic on `F` and `S`, the Tool List, and the feed and speed in force that the inspector, the calculator and the commands read.

Scaled or listed wrongly without a word; these come first:

- [ ] 5b-01 **A tap in a program of another file** (`M98 P100`, `CALL PGM`, `TAPSUB` that is not in the file): if it writes no speed or feed of its own, it runs at the caller's, which is scaled. Only a cycle that is defined in the other file and called here gets a warning. The guide says to check it. The same for interrupt programs (`M96 P…`).
- [ ] 5b-02 **A modal tap that is still on when a subprogram comes back to a program of another file** (`G84 …`, `S400`, `M99` without `G80`, and the positions follow in the main program): `S400` is scaled without a word. A cycle that is only defined there (`CYCL DEF 207`, `G207`), `MCALL CYCLE84(…)` and a modal call (`MCALL TAPSUB`, `G66`, `MODIN`) are left. Leaving the `S` too costs about 5 % more values left without a tap in random programs. Found 2026-12-26 by a run.
- [ ] 5b-03 **A thread that writes no `F`** (Fanuc lathe, `G99 G1 X0. Z5. F1.5` / `G32 Z-10.`): Scale Feed Rates at 50 % scales the `F` without saying that a thread is cut with it, so the thread gets a wrong pitch. The same class as the taps, not a tap, so not fixed with them. Found 2026-12-26 by a run.
- [ ] 5b-04 **A second spindle with an `M` code of the machine builder** (Fanuc lathe and Mazak, `S500 M3` / `S1000 M203` / `G84`): the tap counts as running at the last `S`, `S1000`, and `S500` is scaled. gEdit does not know which spindle `M203` turns, and driven tools are started this way as a rule, so leaving both would keep the speed of the turning cut before it. With `P2` in the block both are left.
- [ ] 5b-05 **Mazak, which spindle `M203` turns:** on a series T machine it is the milling spindle, on the Integrex e- and j-series the turning spindle ([the paper](syntax/mazak-integrex.md)). The program does not say which; this belongs to the entry on a second spindle above.
- [ ] 5b-06 **`G66.1` on the Fanuc dialects and Mazak: the blocks behind it are arguments** (0i-F Plus operator's manual B-64694EN, p. 486; Mazak H740PB6043G, p. 284). In `G66.1 P9010` / `X20. S700 F800` / `G67` the tool list still shows S700 and F800, they count as in force, and Scale Spindle Speeds and Scale Feed Rates change them, without a word.
- [ ] 5b-07 **Klartext: a program or pattern name behind `CYCL DEF 12.1 PGM` and `SEL PATTERN`** is read as words (`CYCL DEF 12.1 PGM PART S500`, `SEL PATTERN PART S500`): the tool list shows 500 as a speed, and Scale Spindle Speeds at 50 % writes `S250` into the name. The names behind `FUNCTION FILE` are right.
- [ ] 5b-08 **Sinumerik: the angle beside `M19` written as an assignment, or beside a numbered `M19`, is still a speed.** `T1 D1` / `S1000 M3` / `G1 X1 F.1` / `M19 S=45` / `X2` / `M30`: the Tool List shows 45 to 1000, and Scale Spindle Speeds at 50 % writes `S=23` without a word. `S45 M1=19` does the same. The forms `M19 S45`, `S45 M19`, `M19 S1=45` and `S2=45 M19` are read as an angle. In v1.2.0 too.
- [ ] 5b-09 **The two scale commands below a code gEdit does not know:** a selection below it is scaled without a word, where the whole program gets the note at the block of the code.
- [ ] 5b-10 **Mazak series T, a turret number in a variable** (`G109 L#1` / `G109 L#2`, found 2026-12-26 by a run): gEdit does not see the parts, so Scale Spindle Speeds changes a speed in the second part that can drive the tap of the first. The manual shows only a plain number behind `L` (H740PB0031E, p. 459).
- [ ] 5b-11 **Tool list: a call is not seen as "something moved"** (found 2026-12-27 by the second reading; the rule of the line above). In `T5 M6` / `S500 M3` / `L100 P3` / `S600 M3` / `T6 M6` / `G1 X1` on Sinumerik the program `L100` may cut with T5, and `S600` is then written for T6, but the list gives T5 500 to 600 and T6 no speed. The same with `REPEAT`, `REPEATB`, `ISOCALL`, `G1 AP= RP=` and `POS[Z]=` (Sinumerik); `L SUB.nc`, `LL`, `#CALL`, `#MCALL`, `#EXEC`, `#RPT` and `G1 Z=P1` (Fagor); `L1,0`, `G79`, `M99` and `%SUB` (DIN/ISO); `CYCL CALL`, `M99`, `LP` and `CP` (Klartext); `G85` and `G87` with `NLAP` (Okuma); `G70 P… Q…` (Fanuc lathe); a `G200` or `M200` of the machine builder. It needs a tool that writes no axis word in the main program, and the next speed in front of the next tool call. `runs_a_program` in `tool_list.rs` is the list to extend.
- [ ] 5b-12 **The `T` of a macro call:** in `G65 P9010 T5` the `T` is the variable #20 of the macro, but the tool list and the program map take it for a tool: a call on the Fanuc lathe, the prepared tool of a later `M6` on the mills (Fanuc, Haas, Brother, Mazak; found by a run). Mazak series T reads it right.
- [ ] 5b-13 **Tool List, a feed by a parameter** (`FQ5`, `F#5`, `F=R5`) is still left out of the range without a word, on every dialect.

What the modal state reads wrongly. Found by the NC review of the calculator (2026-12-26) in code the calculator only reads; each was confirmed by a probe, and each is in v1.2.0:

- [ ] 5b-14 **Heidenhain, the feed of an inch program is read ten times too large.** In `BEGIN PGM … INCH`, `F100` is shown as 100 inch/min; the control runs 10, because it counts `F` in tenths of an inch per minute there (TNC 640 Klartext 340590-05, p. 170; TNC 640 DIN/ISO, 2019, p. 124; iTNC 530 Klartext 606420-01, p. 162; TNC 620 734980-02, p. 152; TNC 426/430, p. 468). The code data and the syntax notes of Klartext say tenths; the number reading (`readingFor` in `src/lib/core/machines/numbers.ts`) and the unit of the word class (`src/lib/core/codes/wordValue.ts`) say inch/min. The note of the DIN/ISO dialect that the manuals disagree found no manual that does. Not checked: the Rust side (time estimate, program checks). The calculator refuses such a feed in both directions.
- [ ] 5b-15 **Sinumerik, `G70`/`G71` are taken as the unit of `F`.** `G70 G94` with `F500` reads as 500 inch/min. The control reads `F` in its basic system; only `G700`/`G710` switch the feed (840D sl/828D Grundlagen, 2013, p. 166 and 167, and the syntax note of Sinumerik). The cause is the entry of `G70` in the Sinumerik code data.
- [ ] 5b-16 **The modal state takes an `F` or `S` that is no feed or speed.** Klartext `L X+5 F800 M103 F20`: the feed becomes 20, but the `F` behind `M103` is a percentage (TNC 640 Klartext 340590-05, p. 375). `M19 S90` on Fanuc and similar controls: speed 90, which is a spindle position. (The arguments of a macro call, Fanuc `G65 P9010 S5 F3.` and Mazak `G136 S5`, are left out since the tool list fixes.) The inspector, Use State at Cursor of the calculator and every command that reads the state are affected.
- [ ] 5b-17 **Fagor 8065, an `F` that is no cutting feed becomes the feed in force.** Under `G95` the `F` in a hole position behind `G84` is a pitch, and the `F` of `G160` belongs to that cycle; both count as the feed in force, and Use State at Cursor fills them into a card as a feed per revolution. Reported by the third fix round of the calculator (2026-12-27) from its Fagor probe; not probed a second time. The calculator itself refuses a card feed in those blocks.
- [ ] 5b-18 **Unit labels of words that are no length.** Sinumerik `ROT Z45` and `AROT X30` are labelled mm, `SCALE X2` as 2 mm, Fanuc `G16` with `Y45.` as mm, in the inspector and on the calculator's tape. The numbers are right.

The rest:

- [ ] 5b-19 **Scale Spindle Speed with a fixed number of decimals** can write `S956.0` (one decimal chosen): left unchanged.
- [ ] 5b-20 **The note "This run saw only the selection, from line N, but the … lines above it were read"** is out of date: the lines below are read too. Many frozen answers hold its text, so it is a change of its own.
- [ ] 5b-21 **Three places track the spindle position themselves** (Scale Spindle Speed twice, Tool list, through `word_marks::set_spindle_word`) beside the modal interpreter. One reading would be enough.

Carried from part D of the finish plan of v1.2.0 (2026-10-30) and checked against the code on 2026-12-28:

- [ ] 5b-22 **Klartext `VC:`** (a cutting speed) does not reset the spindle speed in force: an `S` from before stays.
- [ ] 5b-23 **A number word with a point that the control reads without one** (NC-3 of P4h): on a machine that counts increments the word is read as written. It should have no value, and a line in Check Program.

### 5c Cycles, reports, checks and the Backplot

Expand Drilling Cycles, Extents, Statistics and Time, Check Program, Check Wait Codes, Renumber, Edit Cycle, the Fanuc data lines and the Backplot.

- [x] 5c-01 **Sinumerik full circle with `TURN=`** (start = end): `G3 X10 Y0 I-10 J0 TURN=2`: Time counts 2 turns, the Backplot draws 3. *Done 2026-12-28:* Statistics and Time counts 3 turns too; the Backplot was right, because an arc that ends at its start is a full circle and `TURN=` counts the circles beside it (840D sl NC programming, 2020, p. 106, 189, 205 and 206).
- [x] 5c-02 **A stored Fanuc cycle without a position** (`G81 Z-15. R1. F100. K0`) on a machine with parameter K0D = 1: the hole at the present position is not reported. *Done 2026-12-28:* milling stays as it was: `K0` only stores (0i-D machining center B-64304EN-2, p. 42; 0i-F Plus milling B-64694EN-2, p. 40), and the parameter book lists K0D (No. 5105 bit 4) for turning only (0i-D B-64310EN-01, p. 218 and 219: 0 stores, 1 drills one hole). The appendix of the milling book (B-64304EN-2, p. 311) names K0D for milling too; B-64304EN, p. 1231, gives the choice to turning and "stores" to milling. On the older 16/18-B it is K0E (No. 5102 bit 5) with the opposite sense, also turning only (B-63530EN-03, p. 350 and 351). On the Fanuc lathe Extents, the Backplot and Statistics and Time list the block as not worked out, and Statistics and Time says that the parameter decides. No page speaks of a block without a position.
- [x] 5c-03 **Check Program on Klartext cycle 18 without `M3`:** the control switches the spindle on itself for this cycle (340 135-17, p. 259), and "no spindle start between them" is reported at its call. The cycle became known as a tap with the second reading. *Done 2026-12-28:* No finding at the call of 17, 18, 207, 209 and 241 (`G85`, `G86`, `G207`, `G209`, `G241`), by the new mark `ownSpindle` of the code data; nothing after `M19` until the next spindle code or tool call (cycle 13 and `G36` only store the angle). The cycle defined last counts, also one the code data does not know; a program as the cycle and the cycles of a machine builder are not judged, and 291 couples the spindle itself. New mark `builderDatum`: `M92` is not compared with the travel.
- [x] 5c-04 **Edit Cycle on the Okuma machining centre:** an `FA` value added to a `G85` block was refused ("could not be written into the block"). A refusal, not a wrong value; not checked whether it is older than the decimal-point fix. *Done 2026-12-28:* a new word that the control reads only with `=` is written so (`FA=`, `FB=`, `DA=`), with the spaces a packed block needs; the refusal was older than the decimal-point fix.
- [x] 5c-05 **Fanuc data lines (`G10 L52` … `G11`), what is left** (Renumber, Remove Block Numbers, the commands that change text and Compare are fixed): Go to Block and Block Range take a parameter number for a block number. The Program Map and the tool segments take a `T101` on a tool management line for a tool call, and the modal state behind the hover and the inspector keeps its `F`, `S` and `T` after the `G11` (both shown by a run on the lathe). Extents and Statistics count such lines as positions gEdit cannot read (shown by a run); Backplot uses the same reader (read in the code, not run). Translate, run on a selection that starts inside the data, would shift an `X`, `Y` or `Z` there (no Fanuc format has one). The rule to use is `src/lib/core/nc/dataEntry.ts`, in the crate `data_entry.rs`. *Done 2026-12-28:* every reader asks the one rule: the views of the app, the modal state in both twins, Tool List, and through the path tracker Extents, Statistics and Time, the Backplot, Expand Drilling Cycles, Translate, Rotate and Mirror. A data line moves nothing, calls no tool and names no block.
- [x] 5c-06 Fanuc data lines: **Haas, Mazak and Brother take the declaration from the Fanuc profile.** Whether these controls have the same data entry (`L52`, `L50`, `L75` to `L77`) was not looked up in their manuals. *Done 2026-12-28:* Fanuc has `L51` and `L53` too (Renumber rewrote the point numbers behind them). Mazak has `L50` only, Brother has no data entry and switches the inherited one off with `null`. No Haas manual in the base shows one, so Haas keeps the Fanuc list, and the guide says so.
- [x] 5c-07 Fanuc data lines: **A data entry without its `G11`** ends at a program marker in the crate (`data_entry.rs`) and also at a line the profile starts a program with in the app (`dataEntry.ts`). The same on Fanuc, where `O1234` is a marker (read in the code, no test compares the two). *Done 2026-12-28:* both read the lines a program starts with from the profile (`program.start`), and one list of cases (`tests/fixtures/data-entry/cases.json`) is run by both.
- [x] 5c-08 Fanuc data lines: **Enter and templates look at most 5,000 lines up** for the opening `G10`; in a longer data entry a new line could still get a block number. *Done 2026-12-28:* the look upwards has no limit any more. Enter and templates start it at the last line the modal index knows about (one every thousand lines), so a key press in a program without such data stays cheap.
- [x] 5c-09 Fanuc data lines: **Compare shows a parameter number written with leading zeros as a difference** (`N01420` against `N1420`, and `R010` against `R10`), although the control reads them alike. It shows one difference too many and hides none. *Done 2026-12-28:* with the number format left out, the `N` and the whole numbers of a data line lose their leading zeros. A sign, a decimal point, a variable and the tool word still count as written.

Carried from part D of the finish plan of v1.2.0 (2026-10-30) and checked against the code on 2026-12-28:

- [ ] 5c-10 **Check Program reads the program from top to bottom** and does not follow jumps (WY-NC-5).
- [x] 5c-11 **Check Wait Codes, the flow forms it does not read:** `GOTOS`, `LGOTO`, `CALL BLOCK`, `M99` without `P` as a jump back, and Okuma `WHILE` and `DO`, which are never counted. *Done 2026-12-28:* `GOTOS`, `LGOTO[NAME]`, `CALL BLOCK … TO …` and the Okuma loops are read, a `GOTOC` without its target does nothing, and one path that starts again with `M99` beside one that ends is a warning. The Okuma profiles stay without the keywords `WHILE`, `DO` and `THEN`: with them Translate and Mirror change blocks they refuse today.
- [x] 5c-12 **Check Wait Codes, a wait on a block-skip line whose partner has none** is not reported (NC-6). *Done 2026-12-28:* two waits that meet with a different block skip (`/` on one side only, or two levels) are one warning, with a text for each kind of wait; the pairs are judged as before.
- [ ] 5c-13 **Okuma lathe, the plane:** `M109` and a reset do not put `G18` back. Under `G17` or `G19` the Z mirror refuses only arcs; straight moves are mirrored as before.
- [x] 5c-14 **Expand Drilling Cycles, a kept `K0` block at the end of a selection** is refused as `selection-inside`. *Done 2026-12-28:* the block stays as written and the selection is accepted; still refused when a line written out in the selection ended the stored cycle or held a value the control still has, also one the stored cycle does not use (`P` of `G82` above a stored `G85`).
- [x] 5c-15 **Expand Drilling Cycles refuses a cycle on a block-skip line** (`block-skip`). *Done 2026-12-28:* a line that writes only the position of one more hole is written out on Fanuc, Brother and, under `MCALL`, Sinumerik mill: every line gets the mark but the last, the move up to the return level. Refused as before: the line that starts the cycle or writes anything else, the first hole after a change of the return level or a stored cycle, `G91`, more than one peck, `G85`, `G86`, `G89` and their `CYCLE` forms, and Haas. The lift-off of a `CYCLE86` (`RPA`, `RPO`) below a skipped `X` or `Y` is refused as well, because it is written as a position.
- [ ] 5c-16 **Expand Drilling Cycles writes out `G86` only under `M3`,** not under another spindle code.
- [x] 5c-17 **Expand Drilling Cycles refuses the Fanuc `,D`** of `G73` and `G83`. *Done 2026-12-28:* on the Fanuc mill `,D` counts in place of the form's peck value until the cycle ends, in Expand, Statistics and Time, Extents and the Backplot (0i-F Plus B-64694EN-2, p. 40, 42 and 51); refused at 0 or below, in a block that drills no hole, and when the cycle code changes without a new `,D`.
- [x] 5c-18 **Expand Drilling Cycles refuses `CYCLE83` with `_DIS1` = 0.** *Done 2026-12-28:* written out with the 0.6 mm of the control where all manuals agree: metric, up to 30 mm from the safety distance to the bottom. Deeper holes, inch and any `_AMODE` but 0 stay refused, and the reason now says why.
- [x] 5c-19 **Fanuc `M198`:** the code entry and the call rule are there; the pattern of the program map for subprogram calls has only `M98` and `G65` (WY-NC-8). *Done 2026-12-28:* The program map and the call rules of Fanuc, mill and lathe, know `M198 P…` and `M198 <NAME>`, so Scale Feed Rates, Scale Spindle Speeds and Check Program treat it as a call.
- [x] 5c-20 **Check Program, the rows on how the machine reads numbers** are built from the number presets only; the Point-less feeds choice of the machine is not in them. *Done 2026-12-28:* A feed without a point gets its row by the machine's Point-less feeds choice.
- [x] 5c-21 **Renumber, what it does not know:** a caller without a name, `M198 P` as a file number (parameter 3404), `M96` given another meaning (parameter 6033), and a program that two open documents hold (nothing is listed then). *Done 2026-12-28:* One row says when a return was rewritten only because of an `M198`, or left because of an `M96`; a caller without a name is found in the other open documents, and a program that is open twice gets a row. An interrupt with another M code (parameter 6033) is not seen.

The Backplot, from the open points of [its design note](backplot.md#open-points):

- [ ] 5c-22 **Backplot, subprogram calls inside the file** are not followed, as Extents follows them.
- [ ] 5c-23 **Backplot, 5-axis kinematics:** a machine setting, so that the assumption behind the tool vectors drawn from angles can go. *Design (2026-12-28):*
  - A machine keeps a block `rotary`, stored beside `motion` and `limits` and like them only in the machine's own values: it does not change how a program is read, so it stays out of the effective key. `MACHINES_VERSION` stays 1. The Backplot command gets it as `context.machine.rotary`.
  - The block is a list of one to three entries, in the order from the workpiece to the tool: `word` (`A`, `B` or `C`), `on` (`table` or `head`) and `about` (the direction the axis turns about at zero, three numbers in the workpiece system, so a swivel axis at 45° is `0 1 1` and an axis that turns the other way has the opposite sign). Example of a table with `A` that carries `C`: `C` table `0 0 1`, then `A` table `1 0 0`.
  - One rule for the vector: the turns multiplied in the order of the list, a table axis with the negative angle and a head axis with the positive one, applied to the tool axis of the plane. With `C`, `B`, `A` all on the table this is the formula of today.
  - With the block set, a vector from angles is drawn as a normal line, without the note `vector-from-angles`. A rotary word of the program that is not in the list makes the vector unknown, and the block is listed under `vector`. Without the block nothing changes.
  - A broken block (a word twice, a table axis behind a head axis, a direction of length 0) costs the block and not the machine, as with `motion`.
  - Machine page: one row per axis with presets (table `A`/`C`, table `B`/`C`, head `B` and table `C`, head `A`/`C`, head `B`/`C`), each marked *verify*: the sign and the zero position of the axes are the machine's.
  - Not part of it: the travel of the pivot point without tool centre point control, the positions of the drawn points, and lathes.
- [ ] 5c-24 **Backplot, lathe cycles other than the single passes** (`G70`, `G76`, drilling on a lathe profile) are listed, not drawn.
- [x] 5c-25 **Backplot, a block that writes the position the tool already stands at** gives a segment of length zero. *Done 2026-12-28:* such a block has its programmed point and no segment, in a plain move, a hole under the tool and a single pass that starts at its cut diameter; a full circle keeps its segment. The next line still begins at the block that brought the tool there. A point without a segment now takes the channel of the point before it, else it would show in every channel.
- [ ] 5c-26 **Backplot, turning very large programs:** a WebGL line layer, if the measurement of [5e](#5e-speed) shows that Canvas 2D is not smooth; otherwise this item is closed with the numbers.
- [x] 5c-27 **Backplot, a click while a comparison is open does nothing:** the plot and the rows under *Not drawn* ask the editor to go to a block, and the editor does nothing and says nothing while a comparison is shown in its place (read in the code, not run). No program is changed. *Done 2026-12-28:* a click and a row go to the block in the comparison when it shows the plotted program.
- [x] 5c-28 **Backplot, a corner rounding or a chamfer is left out without a word:** Klartext `RND R5` and `CHF 2` have no row under *Not drawn*, and the plot shows a sharp corner (read in the code, not run). To probe as well: Fanuc `,R` and `,C`, Sinumerik `RND=` and `CHF=`. The guide does not name roundings and chamfers. No program is changed. *Done 2026-12-28:* each block that writes one has a row of its own reason under *Not drawn* (Klartext, Fanuc, Haas, Mazak, Brother, Sinumerik, Okuma lathe and mill, plain letters on a lathe); `RNDM=` has one row, at the block that switches it on. The moves are drawn to the corner, and the guide says so. The Fagor and the Heidenhain DIN/ISO dialect have no plot at all.
- [x] 5c-29 **Edit Cycle takes every `D` and `H` for the number of an offset:** on the Okuma lathe `G71 … D0.4 H1.84` and `G74 … D3.5` are "not an integer", also when nothing was changed. There they are lengths, and the code entry says so. A refusal, not a wrong value. *Done 2026-12-28:* a `D` or `H` the code entry gives a unit is that amount and takes decimals, also in the Mazak cycles; one without a unit is still a whole number.
- [ ] 5c-30 **Fanuc, a cone by the third centre letter:** `G2 X20. Y0. Z-6. I5. J0. K2.` is counted as a plain half turn by Extents, Statistics and Time and the Backplot, as on Brother before 5d-18 (30i-B B-64484EN, p. 86 and 90). Spiral interpolation is an option there, so it needs a mark in the code data.
- [ ] 5c-31 **An arc whose start and end radius differ is read as a plain arc without a word:** `G2 X20. Y0. I5. J0.` from X0 Y0 (radius 5 at the start, 15 at the end). The tolerance of the controls was not looked up.
- [ ] 5c-32 **The message for an arc that is not resolved can name the wrong thing:** it takes the first code of the block (`G91` for `G91 G2 … L3`, `G18` for `G18 G2 …`), for a Brother arc with `Q` it names the centre and not the turns, and `G91 G2 Z-1. L3` is called a straight move.
- [ ] 5c-33 **Edit Cycle reads back only the values it changed,** not the untouched words of the block. No fault is known (34,650 random edits left the other words alone); a comparison of the whole block would be a further safety net.
- [x] 5c-34 **Expand Drilling Cycles, a kept `Z-20. K0` below a hole written out** ran down to Z-20 at rapid, because the `G0` of the hole had ended the cycle. *Done 2026-12-28:* a `K0` line (Haas `L0`) without a cycle code of its own is refused there; it stays while its cycle is still on.
- [x] 5c-35 **Expand Drilling Cycles, a cycle still on above the selection:** the first written move had no `G0`, so the control drilled that cycle at the new position. *Done 2026-12-28:* the move carries `G0` and the feed is written again (Fanuc, Haas, Brother); on Sinumerik the position is refused when an earlier `MCALL` stays in the program and is still on: one from above the selection, or one in it without a position.
- [x] 5c-36 **Expand Drilling Cycles, `G85` and `G89` under `G98` with the R point above the initial level** (`G91` with a positive `R`): the written hole ended at the R point. *Done 2026-12-28:* refused; Statistics and Time and the Backplot list it, Extents counts its levels as before under `G90` and lists the cycle as not resolved under `G91`, and the height behind it counts as unknown; no page shows the way from the R point down to the initial level (0i-F Plus B-64694EN-2, p. 40 and 59). `G81`, `G82`, `G73` and `G83` go from the bottom to the initial level and are written out as before.
- [ ] 5c-37 **Sinumerik `TURN=1.5`,** which the control does not allow, counts 2.5 turns in Statistics and Time and 2 in the Backplot.
- [x] 5c-38 **Backplot, the plot did not come back after a tab that is no NC program:** switch to such a tab and back, and the plot stayed empty, also for a program opened after that. Found by the runtime scenarios of 5g-05 on macOS. *Done 2026-12-28:* the panel reads the `null` Svelte leaves when the plot goes away; `p5-backplot-states` has its section again.
- [ ] 5c-39 **Lathes, `G97` without a new `S` after `G96`:** `G96 S200` / `G97` is timed with 200 as revolutions per minute (read in the code, not run). On the Okuma machining centre this is fixed with 5d-05.
- [ ] 5c-40 **Mills under `G95` without a `G97`** (Fanuc, Haas, Mazak, Brother, Fagor): Statistics and Time does not estimate, because it does not know the unit of `S`, although the calculator reads the same `S` as revolutions per minute.
- [ ] 5c-41 **Brother, the axis words of an `M98` block:** the commands that change text still take them as positions (`M98 P100 X99.`). The control ignores them, so the machine does the same as before; the text changes for nothing.
- [ ] 5c-43 **Okuma machining centre, `G43` clears the radius compensation in the reading of the drilling cycles** (`cycles.rs`), although `G41` stays on (read in the code by the lane feeds, not run). To follow the modal state, once the pull request of that lane is on `dev`.
- [ ] 5c-44 **Sinumerik `CYCLE85` with the return level below the safety distance:** `CYCLE85(1,0,2,-15,,0.5,100,100)` is written out with its end at Z2 and not at the return level Z1, without a word. `CYCLE81` ends at Z1.
- [ ] 5c-60 **Replace All changes numbers in the Fanuc data lines** (`replaceInLines` in `src/lib/core/search/index.ts`): the word `N1420` replaced by `N50` also changes the `N1420 P1 R20000` between `G10 L52` and `G11`, where it is parameter 1420 (shown by a run). Renumber and Compare leave such a line alone. The user asked for the replace; whether it leaves the data lines out, warns or stays as it is, is a question to the owner.
- [ ] 5c-61 **Select Tool Segment on the last tool** also takes the `M30`, the `%` and the labels behind the end of the program (the guide says "to the end of the program"). Deleting that selection deletes the program end (read in the code, not run).
- [x] 5c-62 **Check Program on a file with two Klartext programs:** when the first has an `M30` but no `END PGM`, nothing is reported for it. *Done 2026-12-28:* Each program of the file is checked for its last block, not only the last one.
- [ ] 5c-63 **Klartext cycles 270, 271 and 285 have no code entry,** so a cycle call after only one of them is not reported (they work where they are defined). In DIN/ISO they are known.
- [ ] 5c-64 **DIN/ISO, the travel of a machine:** `G01 X+900 M91` outside the travel set for the machine is not reported; Klartext reports it.
- [ ] 5c-65 **Renumber, a number kept on a section line is given out again** (a machine whose section lines take no number, 5d-53): `N5 G0 X0` / `N10 $1` / `N15 GOTO 10` becomes `N10 G0 X0` / `N10 $1` / `N20 GOTO 10`, so the jump finds another block first. The results warn about it.
- [ ] 5c-66 **Renumber, the end pattern of a section is matched outside a section too** (5d-53): with an end pattern that finds `M99`, a line `IF [#1 EQ 1] M99` in front of the first `$1` gets no number, and the results call it a section line.
- [ ] 5c-67 **Check Wait Codes, a false *Shares its block*:** Fanuc `/2 /3 M901 P3`, with a blank between two skip marks, gets this warning.
- [ ] 5c-68 **Check Program, a false *cut while the spindle is stopped* behind a subprogram call** (read in the code, not probed): Fanuc `M5` / `M98 P100` / `G1 X10. F100`, where `O100` starts the spindle. The spindle check has no rule for a call, so `M5` still counts at the cut. It makes no difference whether `O100` stands in the open file: its lines are read where they stand, and each program start sets the state back. The same holds for the first cut after a tool change (`M6` / `M98 P100` / cut), and by the same code for the calls of the other dialects. Fagor forgets the state behind a call since 5d-50.
- [ ] 5c-69 **Okuma mill, `G43` in Check Program:** it ends only the 3D compensation of `G44`, but the check takes the radius compensation of `G41` for ended too, so `G41`, `G43`, `G15 H2` gives no warning (probed). The check has to follow the modal state instead of a rule of its own, once the rule of 5b-22 for two compensations is on `dev`.
- [ ] 5c-70 **DIN/ISO, cycles that work where they are defined:** `G239`, `G600`, `G601`, `G800`, `G801` and `G892` do not have the mark `actsAtDefinition` that their Klartext forms have, so *Cycle call* says nothing when only such a cycle stands before a `G79` (read in the code data, not run).
- [ ] 5c-71 **`M198` as a wait code of the machine:** three machine presets take `M198 P12` as a wait. Scale Spindle Speeds still reads it as a call: with a tapping cycle on it leaves an `S` in force there and says so (a refusal too many, no wrong value). The program map also lists it as a call (read in the code, not run).

### 5d The dialects added since v1.2.0

On `dev` since 2026-12-26 and 27. Nothing was tried on a machine, and for most of them no program written by a CAM system was available. The plan and what each step built: [more-dialects.md](more-dialects.md). An item here that changes a built-in command follows the rules of 5a to 5c.

Before the phase closes, each of these dialects passes the full gate with the others (exit, point 3). The owner's reading of their code entries and templates is on the [review pages](reviews/README.md) and does not hold the phase.

#### Okuma machining centre

Dialect `okuma-osp-mill` ([D7.1](more-dialects.md#d71-okuma-osp-machining-centre)).

- [x] 5d-01 **`G301`–`G349` have no code entries** (builder macros): `G15 H1` / `G0 X0 Y0` / `G301` / `X10`, Address Arithmetic X +5 changes the `X10`, with only the unknown-code row. *Done 2026-12-28:* `G301` to `G349` (without the circle cycles `G336` and `G337`) run a program of the machine builder after every move until `G300`, `G350` to `G399` run one once, as the manual lists them; their entries say so, and the positions behind them are left with a row that says why.
- [ ] 5d-02 **A program without `G15`** is read as work coordinates, although the control restores the last choice: `G0 X0 Y0 Z300` on a machine left in `H0`.
- [ ] 5d-03 **Cycles under `G18` or `G19` are refused:** `G18` / `G81 X10 Z10 Y-10 R2 F100`.
- [ ] 5d-04 **A `G71` with `X` or `Y` is refused:** `G71 X50` / `X5 Y5`.
- [x] 5d-05 **Statistics and Time does not time feed per revolution:** `S1000 M3` / `G95 G1 X10 F0.1`; the unit of the spindle speed is not set. *Done 2026-12-28:* on the Okuma machining centre `S` counts as 1/min until the program says otherwise (OSP-P200M MG33-018-R11, p. 274 and 276; `G96` and `G97` have another meaning there). Still not estimated: after `G196` until a new `S` in 1/min, after `G297`, with `S` from a variable, without an `S`, and `F0` to `F9` under `G95`.
- [x] 5d-06 **`T1 M6 T2`** gets no report, although the control takes `T2` and ignores `T1`. *Done 2026-12-28:* A warning on the Okuma machining centre says that the last `T` counts and, with `M6`, that it goes into the spindle.
- [ ] 5d-07 **Extents under an unknown system:** `G15 H=VC1` / `G0 X10`; the row says "coordinate frame of G15".

#### Okuma OSP-P300S

The tool words of a lathe with a tool changer, in `okuma-osp` ([the paper](syntax/okuma-p300s-additions.md#6-what-was-built)).

- [ ] 5d-08 **Two words of the tool changer in one block** (`TL=050607 TDG=010012`): the first number counts, without a warning. No page shows such a block.
- [ ] 5d-09 **`TD=010005M423` without a space:** the tool is read, the `M423` has no colour and no help.
- [ ] 5d-10 **`TD=0`:** feeds behind it, before the next call, stay with the tool before, as after a plain `T0000`.
- [x] 5d-11 **Words without a help text:** `BT=`, `BA=`, `OF=`, `OS=`, `TDS=`, `TP=`. *Done 2026-12-28:* all six have a help text from the manuals; `BA=` turns the B axis, alone in a block from the basic cutting position, and no command follows it.
- [ ] 5d-57 **`TL=` read without a machine:** the tool list says once that it assumed two-digit offsets (`TL=012112` is tool 21 then, and tool 12 on a machine with 200 or more offsets). The owner's answer 5.0-04.

#### Haas and Mazak

Dialects `haas` and `mazak` ([D7.2](more-dialects.md#d72-haas-milling-and-mazak-eiaiso)).

- [ ] 5d-12 **`G91` is read as modal** (Haas): `G0 X0. Y0. Z50.` / `G91 X10.` / `X20.`; with setting 29 on it holds for one block. Needs a variant of the machine settings and a "for one block" distance mode in both modal readers.
- [x] 5d-13 **`L` on a straight move is not read** (Haas): `G91 G1 X10. L3` / `M30` counts one move. *Done 2026-12-28:* the end of such a move is taken as not known: Extents, Statistics and Time and the Backplot name the block, and a change that needs the end refuses. The Haas manuals at hand give `L` to arcs, cycles and calls and do not mention it for `G0` and `G1` (training book V1.3, p. 11, 20 to 38 and 56); a machine or a full manual can settle whether the block repeats.
- [ ] 5d-15 **Spiral follow-up is refused only through the frame mark** (Mazak, optional): `X30. Y0. I-20. J0. P1` under `G2.1`; a pattern or cycle behind it with no `G0` or `G1` is left out too.
- [ ] 5d-16 **Mazak spirals are coloured as a straight feed move:** `G2.1 X30. Y0. I-20. J0. P1`.

#### Brother

Dialect `brother` ([D7.3](more-dialects.md#d73-brother-and-hurco-nc)).

- [ ] 5d-17 **`M200`:** `G0 Z20.` / `M200` / a drilling cycle: Expand returns to Z20. No CNC-C00 page says where Z stands. A refusal mark is possible.
- [x] 5d-18 **A cone by the third centre letter:** `G2 X20. Y0. Z-6. I5. J0. K2.` is three turns; Extents and Time count a half turn. *Done 2026-12-28:* Extents, Statistics and Time and the Backplot call such a cone not resolved, as they do with `L` and `Q`: the letter is the height of one turn (CNC-C00 NC programming, 2012, p. 41 to 45), the radius changes from turn to turn, and gEdit does not work out spirals.
- [x] 5d-19 **Extents:** `G81 … K0` / `G36 …` gives no depth and lists no later holes; `M98 P100 X99.` counts `X99.`, which the control ignores. *Done 2026-12-28:* Extents drills the stored cycle at every point of `G36` to `G39` (CNC-C00 NC programming, 2012, p. 188 to 192), the Backplot draws `G36` to `G38`, and Statistics and Time lists the block. The order of the holes of `G39` is not in the manual, so the position after it stays unknown and the Backplot lists it. A pattern with a variable, under `G91`, in a turned frame or on another plane is listed as not resolved. The axis words of an `M98` block move nothing in the three reports (the same book, p. 253); the commands that change text work as before.
- [x] 5d-20 **Check Program:** `M142` / `M303 S500` / `G100 T2` / `G1 X40.` warns about a spindle start; alarms not reported for `G10 L2`/`L20`/`L98`/`L99`, corner `C` and `R`, spiral and cone under scaling, mirroring or rotation, and `G17`–`G19` under `G68`. *Done 2026-12-28:* a tool change stops only the milling spindle; refused words are data now (`wordConflicts`), and Check Program reports the plane codes under a rotation, corners under scaling, spirals and cones under scaling or a mirror, and `G10` there on the work offset in use. Left out because the manuals contradict each other: `G60` under a rotation, `G10` for a work offset not in use, moves of the C axis and cycles under `M142`; not found in them: corners under a mirror or a rotation, spirals, cones and `G10` under a rotation. A cycle under scaling or a mirror of Z is not read.
- [ ] 5d-21 **Refused more than needed:** a negative `Q` in `G73`/`G83` (`G83 … Q-4.`); the reason given for `G120` is wrong. *Part done 2026-12-28:* on Brother the sign of `Q` is ignored; on Fanuc it stays refused, because the manual says that a negative `Q` of `G83` is ignored, not that its sign is (0i-F Plus B-64694EN-2, p. 51). Open: the reason for `G120`, which needs a change of the code data.
- [ ] 5d-22 **Not expressible today:** one or three `M` codes in a block as a machine setting; the meaning of `R` in `G100`; the control generation; hiding the parent's template `tilted-plane` (its id now carries the mirror).

#### Mazak series T

Dialect `mazak-t` ([D7.7](more-dialects.md#d77-the-manuals-of-2026-12-26)), the Integrex IV with the Matrix control. Facts and pages: [the paper](syntax/mazak-integrex.md).

- [ ] 5d-23 **Which spindle an `S` belongs to:** `S400 M3` / `S2000 M203` at 50 % scales both and does not say which is which. With a tap or a thread in the program every speed it could run at stays, also where the `M` code in the tapping block names the spindle (`G84 … M203`), and one thread in a two-turret file keeps every speed of the other part. A mark on `M3`, `M203` and `M303` would settle most of it; the time estimate has a first reading (`src/spindles.rs`).
- [ ] 5d-24 **`G31` behind a thread** is coloured as a thread until the next motion code.
- [ ] 5d-25 **A program written wholly under `G53.5`** (one sample of the manual starts so): the commands refuse all of it. Moving it would need to know that no tool change and no second zero point stands inside.
- [ ] 5d-26 **Commands inside one turret's part:** everything below a `G109` is refused. A reading per part needs the zero point of each.
- [ ] 5d-27 **Positions of the hole patterns** `G234.1`, `G235`, `G236`, `G237.1`: named, not worked out.
- [ ] 5d-28 **Series M, found on the way:** the dwell of the shipped `mazak` under `G95` is timed as seconds, where the manual lets a parameter make it spindle turns; `G95` and the turning codes of the e-series are not read.

#### Heidenhain DIN/ISO

Dialect `heidenhain-iso` ([D7.4](more-dialects.md#d74-heidenhain-diniso)), a first version with positions not read. Some items hold for Klartext too and say so.

- [x] 5d-29 **Labels are not checked:** `L4,0` with no `G98 L4`, `G98 L4` set twice, a call of `L0`. *Done 2026-12-28:* Check Program reports a label called or jumped to that stands nowhere, a label set twice and label 0 called, in Klartext and DIN/ISO; labels from a parameter, a selection and names that differ only in upper and lower case stay silent.
- [x] 5d-30 **Jumps by `D09` to `D12`** are not followed or checked: `D09 P01 +Q1 P02 +0 P03 9` with no `G98 L9`. *Done 2026-12-28:* Check Program reads the target of `D09` to `D12` (`P03`) and of `FN 9` to `FN 12` and reports one that stands nowhere, or label 0.
- [ ] 5d-31 **Names without quotes** are kept as one text. In a kind of block gEdit does not know, a name between words that all read as words (`ABC S500`) is still taken for a speed.
- [x] 5d-32 **Klartext: a program without `END PGM`** is not reported when it has an `M30`. *Done 2026-12-28:* A warning, as in DIN/ISO. There the last block may have any number, or none.
- [ ] 5d-33 **Words that are split:** `FUNCTION COUNT INC` (read as `I`, `N`, `C`), `RESET`, `ANGLE`, `REPEAT`, `TARGET`; the hover calls the distance `D5` of a free contour a square root.
- [ ] 5d-34 **Turning mode:** `FUNCTION MODE TURN`, `FUNCTION MODE MILL` and `FUNCTION TURNDATA` are not read; a cutting speed (`VC:100`), `SMAX` and the speeds in cycles (`Q427`) are neither scaled nor listed.
- [ ] 5d-35 **Inspector:** `G01` stays shown after `G79:G01 X+3`, the radius compensation after `G73`, and the feed of an inch program as inch/min (most manuals say tenths, the one of the TNC 426 does not; Klartext too).
- [x] 5d-36 **A tool call while `M128` is on** is not reported by Check Program. *Done 2026-12-28:* Reported in both dialects for a tool number, a name or a Q parameter, when the state is certain; a `TOOL CALL` with only a speed or an allowance is no longer reported.
- [ ] 5d-37 **The `S500` of a block gEdit does not know** is still the speed in force for the inspector and the time estimate (DIN/ISO `OPEN FILE S500.H`), and in Klartext (`OPEN FILE S500`) for the tool list too.
- [ ] 5d-38 **Edit Cycle** has no form for `G220`, `G221`, `G224`, `G120`, `G270`, `G247`, `G418`, `G800`; a comment line between two value lines hides the values below it (Klartext too).
- [ ] 5d-39 **Search by word:** `L4` does not find the call `L4,3`; `%NAME` and `P02 -10` cannot be searched as words.
- [ ] 5d-40 **Detection:** a line `%MPF100 G71` in a Sinumerik piece opens it as DIN/ISO; a short Fanuc piece without `O…` gets no warning under this dialect.
- [ ] 5d-41 **Decimals:** half of `S3000,5` is written `S1500,` (Klartext too).
- [ ] 5d-42 **Polar moves** (`G10` to `G16`) get no motion colour.
- [ ] 5d-43 **File associations:** `.i` (and `.h`) are not among the installer's file types.
- [x] 5d-44 **`M` codes on an older control:** four are allowed; an iTNC 530 (and probably a TNC 426/430) takes two: `N10 M3 M8 M91 *` is not reported. *Done 2026-12-28:* Klartext counts to four as well; the machine setting "M functions in one block" makes it two on both dialects.
- [x] 5d-45 **A cycle call after only probing or contour data** is not reported by Check Program. *Done 2026-12-28:* The new mark `actsAtDefinition` names the cycles that are never called; a cycle number the data does not know makes the check silent.
- [ ] 5d-46 **Colouring** cannot tell `D10` of a free contour from the function, `*` as block end from multiplication; a long address in the middle of a letter run and the `#` in `G53 #5` are not coloured.

#### Fagor

Dialect `fagor-8065` ([D7.7](more-dialects.md#d77-the-manuals-of-2026-12-26); [the syntax note](syntax/syntax-fagor.md)), milling, a first version with positions, feeds and speeds not read.

- [ ] 5d-47 **Second step:** Scale Spindle Speeds (an `S` behind `G72`, with `M19`, in `G160`, behind `G180` or `#PCALL` is no speed), then a lathe profile of its own (`G66`, `G68`, `G69`, `G81` to `G89` and `G160` to `G163` mean other things there).
- [x] 5d-48 **`#ABORT` with its target above the main program:** Renumber refuses, because no manual says how the numbers of the two parts are told apart. To follow it, the two parts have to be numbered as one. *Done 2026-12-28:* Renumber follows `#ABORT` into another part when its number stands once in the file, and numbers the parts as one where that keeps it clear; it refuses when the number stands more than once.
- [ ] 5d-49 **Later:** the waits between channels in separate files (`#MEET`, `#WAIT`, `#SIGNAL`); positions, only with real programs.
- [x] 5d-50 **Stored texts** (`#DEF "NAME"="…"`), called programs and `#ROTATEMZ`: a tool change or an end in one is not seen by the Tool List and Check Program. A missing `%L` part is not reported. *Done 2026-12-28:* Check Program reports `LL NAME` without its part and takes the state behind a call, a stored text or `#ROTATEMZ` as not known; the Tool List says in one row that they can change the tool. They are not followed.
- [ ] 5d-51 **Inspector:** a scale stays shown after `#SCALE [1]`; `S1=1500` does not change the speed shown; `G1 X=P1` has no motion colour. The spindle check is silent after `M3.S1`.
- [ ] 5d-52 **The refusal sentence** reads "… of Fagor CNC 8065/8070, milling programs yet", because it takes the name of the dialect as it is.

#### Presets and Sinumerik in ISO mode

[D7.6](more-dialects.md#d76-presets-and-small-profiles).

- [x] 5d-53 **Citizen, Renumber:** on a machine set up by hand with the patterns of the guide, Renumber numbers the group lines (`N10 $1`, `N70 $2`), and then no group is found. The guide says it. A fix needs a way for a machine to say that its section lines take no number. (No Citizen preset: decided 2026-12-26.) *Done 2026-12-28:* a machine with one program for all channels can tick **Section lines take no block number**, and Renumber, the number on Enter and templates then write none on the lines that start or end a section.
- [ ] 5d-54 **Mixed Sinumerik programs, what only shows the program:** the tool list, the program map, hover and completion read the ISO part as Siemens code. The guide says what is wrong ([dialects.md](../user/dialects.md#sinumerik-in-iso-mode)).
- [ ] 5d-55 **A Sinumerik program that starts in ISO mode without a `G291`** and shows no mark of it above its first `G290` is read as Siemens code there: nothing in the text tells it from a Siemens program with a `G290`. A setting of the machine ("starts in ISO mode") would. The guide names the marks and says what is not recognised.
- [ ] 5d-56 **Compare and an ISO part:** with comments or block numbers ignored, two different programs can look equal (`(A ; B) Y5.` and `(A ; B) Y7.`). Review mode says so in a note; it does not read the comments of the ISO part.

### 5e Speed

Measured after 5a to 5d, on a quiet machine. An item is done when the number is written down and is inside its budget, or the slow path is made faster.

- [ ] 5e-01 **Time the built-in commands on 300,000 lines.** Nobody has measured them since the port.
- [ ] 5e-02 **The other commands on a selection in a very long program:** more than 50,000 lines above or below the selection are not sent. The commands that need positions refuse or leave the blocks then, and say so. The two scale commands and Address Arithmetic get every line (`WHOLE_PROGRAM_COMMANDS` in `core/scripting/context.ts`); the others could too.
- [ ] 5e-03 **Cost of extreme programs on a selection:** 3,000 loops in 300,000 lines took 16 s before the other ways were read and 38 s after (second reading, 2026-12-27), 5,000 jumps among 20 codes in 15,000 lines 1.1 s and 18 s. With the limit of the walk set lower the same two shapes take 5.8 s and 6.4 s, and 0.3 s and 2.5 s, on a quiet machine. A real program does not reach this: 200 operations in 103,000 lines take 5.5 s and 6.7 s for six runs. A second reading of the whole branch (seconds a run, before and now): 59,500 lines of plain operations 0.5 and 2.4; 3,000 calls of a subprogram with 1,000 lines 0.3 and 5; 300,000 plain lines the same as before.
- [ ] 5e-04 **Statistics and Time is slow with very many tools that cannot be read:** each has a row of its own, and every block walks all rows. 300,000 lines with 15,000 `G180 T…` take 10 s, as before; 300,000 such calls took 940 s. `row()` in `time_estimate.rs`.
- [ ] 5e-05 **The first build of the program map** at 300,000 lines: the time until the map is ready, measured in the app window against a target. The map stays blank until it is ready (the owner's choice).
- [ ] 5e-06 **Compare, the first deep copy** of a large program: no copy in the background and no snapshot.
- [ ] 5e-07 **The channel view at 20,000 waits** is inside its budget on the runner; the pause of about 270 ms was not measured again.
- [ ] 5e-08 **Klartext, Enter near 5,000 lines:** the owner accepted it as it is on 2026-10-20. It is measured once more here, and closed when the number holds.
- [ ] 5e-09 **Backplot, the speed of the path tracker** on very large programs ([backplot.md](backplot.md#open-points)).
- [ ] 5e-10 **The position commands after the fixes of 2026-12-27 and 28** (5a-01 to 5a-03), on 300,000 lines, measured on a busy machine: Mirror on the whole program 12.4 s before and 14.7 s after; a Translate selection 5.3 s and 6.8 s; Rotate and Translate on the whole program about as before. Not measured: the second walk that decides whether a zero code is the program's only one; it runs only when a zero point refusal comes up. The crate test `a_program_beyond_the_limit_of_the_walk_is_left_as_written` has a bound of 30 s and takes about 16 s, but about 35 s at background priority.

### 5f App, settings and code leftovers

- [x] 5f-01 **`null` in a profile and the file `schemas/profile.schema.json`:** gEdit takes `null` for every member a profile inherits; the schema allows it for `ignore`, `unsettled` and `next` of `toolCall` only, so another editor may underline it elsewhere. *Done 2026-12-28:* With `extends` the schema allows `null` for every member a profile may leave out, and without it flags a `null` outside a list; the profile form merges as the registry does, so such a file can be saved there.
- [x] 5f-02 **A pressed state for the ribbon's toggle buttons** (Insert Panel, Dark Mode, the Backplot options). *Done 2026-12-28:* Every ribbon button that switches something on and off shows whether it is on and says so with `aria-pressed`, whichever way it was switched.
- [x] 5f-03 **Import preview, more than 50 refusals:** the row that stands for "and more" is shown as a refusal of "The whole file"; the message `configuration.preview.moreRefusals` exists and is not used. *Done 2026-12-28:* The last row of a cut list says *and more*; it has a reason of its own instead of the first refusal's.
- [x] 5f-04 Settings dialog: **Long pages that are left:** Appearance is 1.9 screens and the machine form's part "Motion and limits" 2.9 screens at 1440 × 900. *Done 2026-12-28:* The code colours stand two to a line on a wide page and Motion and limits has two halves; at 1440 × 900 Appearance is 1.4 screens, Motion 1.7 and Limits 1.9.
- [ ] 5f-05 Guard leftovers: the regex guard does not cover the sibling reads of `check()`, `resolveLines`, the pattern tester and the touch path of the channel store (state unknown since 2026-10-28). *Partly done 2026-12-28:* the check's reading of a program and of its other channel files (`check()`, `resolveLines`), Merge Channels Back, the comparison of one channel with the saved version and the pattern tester now run the patterns in the guard worker first; left is the touch path (`editKeepsChannels`, and `fresh` reading a pending change), which runs inside the channel view's edit and needs that edit to wait before it can be guarded.

Carried from part D of the finish plan of v1.2.0 (2026-10-30) and checked against the code on 2026-12-28:

- [x] 5f-06 **Start-up, calls one after the other** (CODE-4): the keys load in parallel now; the settings, the language, the window state, the user's configuration and the machines still load in a row. *Done 2026-12-28:* The user's files, the packages and the key bindings are asked for together with the settings and applied in the order as before, so one round trip to the backend is waited for where there were two (machines and window state come with the settings' own answer). Measured with delayed fakes (`bootstrap.startup.test.ts`), not in the running app.
- [x] 5f-07 **A key of the user's own is orphaned when a script is copied** to the user's folder (CODE-8). *Done 2026-12-28:* Copy to My Scripts gives the copy the key you set for the original, unless the copy already has one.
- [x] 5f-08 **Import Configuration, two names in a zip that differ only in their Unicode form** (NFC and NFD) are not seen as one (SEC-3); only upper and lower case are folded. *Done 2026-12-28:* Names are compared decomposed and with case folded, so NFC and NFD, `ß` and `ss`, `ſ` and `s` are one name; import refuses such a zip and export leaves the second file out.
- [x] 5f-09 **A regular expression the web engine gives up on** misses quietly: no note says so. *Done 2026-12-28:* A line that was slow to answer "no match" is asked again in a form that cannot fail, and where the engine gave up, Find All and Find in Folder say the search is not complete, Replace All changes nothing and channels are off, each naming the line.
- [x] 5f-10 **Find in Folder skips every Windows reparse point,** so the files of OneDrive and of some mapped shares are not searched; the user guide says so. *Done 2026-12-28:* Only an entry whose reparse tag is a name surrogate (symbolic links, junctions, mount points) counts as a link; other reparse points are searched, except files that are not on the computer (offline or recall attributes), which are counted and not opened. Not yet tried on a real Windows machine.
- [x] 5f-11 **Linux has no file association** for NC files: the bundle names no MIME type. *Done 2026-12-28:* The deb, the rpm and the AppImage carry a shared-mime-info file (`text/x-nc-program`, `*.nc` above netCDF's weight), and the deb and rpm a desktop entry with `Exec=… %F`, that type and `Categories=Utility;TextEditor;`, all in `tauri.linux.conf.json`. No bundle was built here: the package's contents and what a desktop does with them are for the ci lane's Linux probe (5g-11).
- [x] 5f-12 **The Tailwind prefix** (T215): the style sheet imports Tailwind without one. *Done 2026-12-28:* Not with a prefix: the sheet takes Tailwind's theme and base reset and no utilities, which no component used. The utility rules `.contents`, `.invisible` and `.shadow` had changed Monaco's suggestion list and scroll bars.
- [x] 5f-13 **`--nc-tool` and `--nc-comment` are written twice** (T216): in the style sheet and in `core/grammar/roles.ts`; a test holds them equal. *Done 2026-12-28:* They are written in `core/grammar/roles.ts` only, and `app/theme.ts` sets the two variables on the document with the theme.
- [x] 5f-14 **A warning level for the status bar:** it knows an error and a plain message only. *Done 2026-12-28:* The status bar shows a warning with a frame and a sign, and the messages that are neither an error nor plain news use it.
- [x] 5f-15 **Insert File and a conditional `RET`:** an end inside `IF` … `ENDIF` counts as the end of the program above. *Done 2026-12-28:* An end inside `IF` … `ENDIF` or a loop counts only for the blocks behind it in the same branch (Sinumerik, Fagor, Fanuc and its children, the loops of Okuma), and where the structures do not match or the block has a skip mark the status bar says that gEdit cannot tell.
- [x] 5f-16 **Completion writes every required word of an entry,** also the words that belong to another block of the cycle. *Done 2026-12-28:* Of a cycle in two blocks (`blocks: 2`: Fanuc lathe `G71`, `G72`, `G73`, `G76`) completion writes the second block's words only when the block above is the first block of the same cycle, else the first block's, and the note names the words left out.
- [x] 5f-17 **Machines, an extra axis can be named like a reserved Siemens word** (`AP`, `RP`, `TURN`, `POS`, `POSA`): the clash list does not have them (NC-6 of P4h). *Done 2026-12-28:* A machine cannot name an extra axis like a word of the Sinumerik language that takes a value; the list is in `src/lib/core/machines/sinumerikWords.ts` with the pages of the programming manual.
- [x] 5f-18 **`@lucide/svelte`:** the icons still come from `lucide-svelte`. The dependency may be downloaded and the imports moved (the owner's answer 5.0-12). *Done 2026-12-28:* Every icon comes from `@lucide/svelte` 1.96.0, `lucide-svelte` and the `asIcon()` cast are gone, and the licence list is written again.
- [x] 5f-19 **Calculator, the materials table does not name its source** (the owner's answer 5.0-10): the name of the book goes out of `STARTER_LIST` in `src/lib/core/calculator/materials.ts`, out of the tests that expect it and out of the user guide ([calculator.md](../user/calculator.md)). The rows stay *verify*, as typical values to check against the user's own data. *Done 2026-12-28:* The note under the table says what the values are good for and names no source.
- [x] 5f-20 **Calculator, Use State at Cursor can mix two blocks on one card without a word:** at a block whose speed is a variable (`S#101 F800`) the speed of the block before stays beside the new feed, and the pair can be written into a program. *Done 2026-12-28:* A field that an earlier use filled and this one does not is emptied, a value typed by hand stays, and the status bar names what was not taken and why.
- [ ] 5f-21 **Windows, several starts at the same instant while gEdit is closed** open a second to fourth window, split the files and in some trials leave files in no window, without a word (probe run 52247007748, release build, Windows 11 and Server 2025: 5 of 15 trials wrong with 5 starts, 3 of 5 with 20; starts one after another, a double-click, five quick double-clicks and *Open* on five selected files were right every time). One cause read in the source: `tauri-plugin-single-instance` 2.4.5 (`windows.rs`, `init`) lets a start that finds the mutex but not yet the window run as a normal second instance; why files get lost without a second window is not known. A fix needs a newer version of the plugin or a wait and retry of our own. It changes no program and loses no saved work, so the owner decides on it at the exit (found by the lane ci, 2026-12-28).

### 5g Tests, CI and checks in the app window

Tests and CI:

- [x] 5g-01 A `cargo test` step for `harness.rs` in CI (its three scratch-path tests run only through `rustc --test`). *Done 2026-12-28:* the Harness workflow runs them after the build of the patched app and before the suite (`tests/runtime/rust-tests.sh`, which fails when fewer tests run than `harness.rs` declares). That workflow runs on a push to `main` and by hand, not on every pull request.
- [x] 5g-02 **Run the runtime scenario `m2-settings`** on GitHub (`gh workflow run harness.yml -f scenarios="m2-settings"`): it was changed for the new page order and the four group headings and has not run since. The last Harness run is of 2026-12-11. *Done 2026-12-28:* it failed on `dev` (run 52238609621, 54 of 55: the list of settings pages had not learnt the Materials page of the calculator) and passes with the page added (run 52239754192, 55 of 55). No fault of the app.
- [x] 5g-03 **CI has not run on the Compare fix** (`cb98506`): a push to `dev` starts none. The run on `2958349`, which holds the settings steps and the first data line fix, passed; the slow Compare tests ran neither here nor there on the fix. *Done 2026-12-28:* `ci.yml` runs on every push to `dev` now. The first such run, 52244358396, holds the fix and passed, the three slow Compare test files included (`npm run test:slow`: 36 files passed, 1 skipped, which needs programs that are not in the repository).
- [x] 5g-04 **The comments in `harness.yml`** still say that some scenarios never ran on a runner; they have (run 48685667519 on `dev`, 2026-12-11). *Done 2026-12-28:* the comments give the measured times of run 48685667519 (190 passed, 58 minutes) in place of the estimates, and the runtime README no longer says that suites never ran on a runner.
- [x] 5g-05 **The runtime scenarios of the Backplot panel** are not written ([backplot.md](backplot.md#open-points)). *Done 2026-12-28:* `p5-backplot`, `p5-backplot-lathe` and `p5-backplot-states` (suite `p5`, run 52254040084) cover opening, the pixels drawn, the toolbar and the Backplot tab, cursor and click in both directions, the caliper, views, zoom, pan and rotate, the Not drawn list, a refused and a long program, an edit and channels. Added after that run: a file that is not an NC program and back (5c-38), and clicks while a comparison is open (5c-27); run 52297612380, 141 of 141 checks. Left out: a native drag and wheel (sent as page events).
- [x] 5g-12 **The macOS runners hold up every pull request:** each takes two, also one that changes documentation only. *Done 2026-12-28:* a pull request that changes `docs/**` and root `.md` files only leaves out the Rust and debug bundle jobs (`scripts/ci-docs-only.mjs`); in any doubt, and on a push to `dev` or `main`, everything runs.
- [x] 5g-13 **May CI skip the macOS debug bundle on pull requests and build it only on a push to `dev`?** The owner on 2026-12-28: "Yes, skip it". *Done 2026-12-28:* a pull request builds the Windows and Linux debug bundles only, a push to `dev` the macOS one, a push to `main` and a run by hand all three; `Rust (macos-15)` stays on every pull request with code. A change that breaks only the macOS bundle shows on `dev` after the merge, not before.
- [x] 5g-14 **Shall the macOS Rust job run only on a push to `dev`, like the bundle, so that pull requests need no macOS runner at all?** The owner on 2026-12-28: "Yes". *Done 2026-12-28:* a pull request runs the Rust job on Windows and Linux only; a push to `dev` or `main`, a run by hand and a release run it on all three. A crate or app test that fails only on macOS is seen on `dev` after the merge, not before, so the run on `dev` after a merge has to be looked at.
- [x] 5g-15 **A run on `dev` loses one of its two macOS jobs:** GitHub cancels a job that gets no runner within 15 minutes, and on 2026-12-28 the bundle was lost four times after the same run's macOS tests had passed. *Done 2026-12-28:* the macOS leg of the job `rust` builds the debug bundle after its tests, also when a test failed, so a run asks for a macOS runner once; the job `bundle` builds Windows and Linux. The macOS bundle no longer waits for the job `checks`.
- [x] 5g-16 **Five scenarios of the whole runtime suite were out of date** (run 52261138562 on 2026-12-28: 188 passed, 5 failed): `m3-assistant`, `m8-sinumerik`, `m13-user-profile`, `p3-templates` and `p4-machines`. *Done 2026-12-28:* none was a fault of the app; each commit names the change that made its scenario stale (the calculator's step 1, the control help round), and the five pass on a hosted runner (run 52284787299). The run that counts for the exit of the phase is still to come.

Checks nobody has made in a real window. The macOS rows are made on the owner's Mac during the phase. The Windows and Linux rows need such a desktop: a hosted runner answers what a shell can answer, and a row that needs a person at the window is parked at the exit if nobody had one.

- [ ] 5g-06 Settings dialog: **Look at the dialog in the app window.** All three steps were checked in a browser pane at 1440 × 900 and 820 × 560, not in the app, which draws with another web engine (fonts, select boxes and the sticky head of the machine form may differ).
- [ ] 5g-07 macOS: Dock then Quit and logout with an unsaved tab; Force Quit and restart (the backup history); a read-only file from a share; a Finder drop of files and folders.
- [ ] 5g-08 The ribbon scrollbar on a Mac with overlay scrollbars: the group names stay fully visible when the ribbon scrolls.
- [ ] 5g-09 Edit Cycle on a drilling cycle in a real window: the form's preview and the one undo step.
- [x] 5g-10 Windows facts: whether `COM0` and `LPT0` are devices (`echo hi>COM0.txt`), whether the Store `python` alias returns 9009 and gives "Python was not found", one tab and one window per double-click. *Done 2026-12-28:* answered on hosted runners by a probe workflow that is not merged (branch `ci-probe`). `COM0` and `LPT0` are not devices on Windows Server 2022, Server 2025 and Windows 11, while `COM1` to `COM9` and `LPT1` to `LPT9` are (run 52240083519). The Store `python` alias returns 9009 and prints "Python was not found" on Windows 11 and Server 2025 (same run; Server 2022 has no alias). The shell's open, which a double-click runs, gave one window and one tab per file on Windows 11 and Server 2025, with gEdit closed and open, also for five files selected together (run 52247007748). Not observed: whether the window comes to the front on a user's desktop. *Also 2026-12-28, for 5f-10* (run 52295492928, Windows Server 2025): Find in Folder followed no junction, directory link, file link or loop, counted a file with the offline attribute without opening it, and read a file compressed by the system, which an application does not see as a reparse point; cloud placeholders and deduplicated files were not tried.
- [ ] 5g-11 Double-click and open requests with gEdit open and closed on Windows and Linux; a mapped or `subst` drive as a machine folder; the Linux file association. *So far (2026-12-28, hosted runners):* open requests gave one window and one tab per file with gEdit closed and open, on Windows (run 52247007748) and on Linux, up to twenty starts at once (run 52240541628); on Windows, processes started at the same instant, which Explorer does not do, can lose files or open a second window (reported to the lane `app`). A `subst` letter or a mapped drive works as a machine folder for a file opened under that spelling; under the other spelling (the local path, `\\server\share`) the status bar says *Machine: none (assumed)*, as [the guide](../user/machines.md#folders-of-a-machine) says. With 5f-11 (run 52295492928, Ubuntu 22.04): the installed `.deb` types all ten NC extensions `text/x-nc-program` with gEdit as the default, and `gio open` and `xdg-open` inside a desktop session open them with gEdit closed and running, also a path with an umlaut, spaces and `&`, `%`, `;`, `#`; the `.rpm` and the AppImage carry the same desktop entry and type file (not installed). `xdg-open` without a desktop session takes an NC file for plain text, so it does not reach gEdit; a netCDF data file named `.nc` is taken for an NC program, as the type file intends. **Needs a person at the window:** that the running window comes to the front, opening from a real file manager on a Linux desktop, and Find in Folder over files of OneDrive or a deduplicating server (5f-10).

### 5h Control help

Code entries and templates. Everything written here comes from the manuals knowledge base, in our own words, names its manual page on the [review pages](reviews/README.md) and is marked *review pending*.

- [x] 5h-01 **Okuma feed per revolution without `G95`:** the shipped `face-drill` (`G74`), `threading` (`G71`) and `lap-rough-finish` write none of their own. *Done 2026-12-28:* the three write `G95` in a block of its own before the cycle, for LAP between the contour and the calls, so an earlier `G94` no longer changes the feed.
- [x] 5h-02 **Okuma `G178`/`G179`:** the words `LD` and `LK` are not in the entry, because the reader does not take `LD5` as the address `LD`. *Done 2026-12-28:* the lathe profile reads `LD` and `LK` as words of their own (`syntax.longAddresses`, no change of the readers), and `G178` and `G179` explain them, in the hover and in Edit Cycle.
- [x] 5h-03 **Okuma cycle entries of before:** their hover parameters still allow 0 for `D`, `F`, `H` and `L`. *Done 2026-12-28:* every depth, thread height, lead and feed the control refuses at 0 must be above 0, and where 0 has a meaning (allowance, chamfer, dwell, tapping in one go) it stays and the label says so ([rows](reviews/code-data.md#okuma-limits-of-the-cycle-words-2026-12-28-15)). The arc radius `L` followed the same day, with 0.0001 as the lowest limit everywhere and `X`, `Z` and `D` of `G71` to `G74` and `H` of `G71` and `G72` marked as required, and so are `D` of `G85`, `G86`, `G88` and `G183` and `H` of `G88`.
- [x] 5h-04 **Fanuc `G8` and `G54.4`** cannot carry the "alone" flag yet: the check would report the code's own `P` word. *Done 2026-12-28:* both carry it on the Fanuc mill and lathes and on Haas, `G54.4` on Mazak too; Check Program reports a move or an M code beside them and leaves their own `P` and `R` alone.
- [x] 5h-05 **Fanuc lathe `rough-finish`:** the depth of cut still accepts 0. *Done 2026-12-28:* the depth of cut must be above 0, and so must the feeds, pecks, thread height, first cut and lead of the other Fanuc lathe cycles; the retracts and the finishing allowance of the thread may be 0, as the control takes it.
- [ ] 5h-06 **Gaps per control:** [the control help coverage page](control-help-coverage.md).
- [x] 5h-07 **Okuma lathe: `DEF WORK`, `PS` and `LC`** are not among the keywords of the profile and not in the code data (T125). *Done 2026-12-28:* `DEF WORK`, `DEF WORKF`, the five `PAINT` commands and the short forms `PS`, `PP` and `PT` with the word behind them are keywords with a help text; the numbers of a drawing line stand in brackets, so no command changes them, and the position of the tool is kept across the blank. `PF`, `PI` and the bare corner words stay names, because they can be variables.
- [x] 5h-08 **New Template from Selection, a kept mill `G73 Q… P…`** gets the note that these words "point at blocks outside the selection", which is wrong for a peck and a dwell. *Done 2026-12-28:* where the code of the block reads `Q` or `P` as a length or a time (a mill `G73`), they are ordinary numbers with no note, unless both name a block of the selection or a `U` or `W` stands beside them (a turning program opened as Fanuc milling); a mill `G70` to `G72`, which the code data does not have, keeps the note.
- [x] 5h-09 **New Template from Selection reads the contour list of `CYCL DEF 14.1` only,** not the `CONTOUR DEF` forms. *Done 2026-12-28:* a label number named by `CONTOUR DEF` (with or without blanks, over `~` lines) stays as written with a note, a list that names a label outside the selection says so, and a list that cannot be read keeps every label.
- [ ] 5h-10 **Templates, a block-number reference that is never rewritten** still counts as a reference. This is the recorded decision of the session that built it; the owner may leave it so.
- [ ] 5h-11 **New Template from Selection offers the names of the partial contours of `CONTOUR DEF`** (`P1`, `I2`) as numbers to tick; a ticked one changes the index, not a value. Found with 5h-09.
- [ ] 5h-12 **New Template from Selection, `BLK FORM ROTATION … LBL n`:** the label stays as written, but there is no note when it is outside the selection, and `LBL QS…` there does not keep the other labels. Found with 5h-09.
- [ ] 5h-13 **New Template from Selection, a label held in a string** (`CALL LBL QS1`, `SEL CONTOUR LBL QS1`, `FN 9: … GOTO LBL QS1`): the numbered labels of the selection still become fields, although the string may name one of them. Found with 5h-09.
- [x] 5h-14 **User guide, templates:** the page says a block number behind a block-delete slash (`/N40`) stays as written; it is written `/{{N}}` when nothing points at it. Found with 5h-09. *Done 2026-12-28:* the page says so now.
- [x] 5h-15 **Sinumerik templates `grooving` and `part-off`:** they wrote `G95`, which ends the constant cutting speed of the shipped tool start, so its `S220` counted as 220 rpm. *Done 2026-12-28:* `grooving` asks for the cutting speed and writes `G96 S… F…`, with `LIMS=` only when a limit is typed (an empty field keeps the limit of before), `part-off` writes `G97`, which keeps the speed the spindle has and also reads the feeds in mm per revolution; the other templates write no `G94` or `G95` behind a speed.
- [x] 5h-16 **Limits of the lathe cycle words, Fanuc and Mazak:** the hover text and Edit Cycle took 0 for depths, pecks and feeds the control refuses; the templates of the Fanuc lathes were fixed with 5h-05. *Done 2026-12-28:* they must be above 0 wherever a page says so, and where 0 has a meaning it stays and the label says it; the lead and the feeds of the Mazak templates `threading`, `grooving`, `face-grooving`, `face-drill` and `side-drill` and the infeed and the feeds of the Sinumerik `stock-removal` template too ([rows](reviews/code-data.md#fanuc-lathe-limits-of-the-cycle-words-2026-12-28-2)). For the depths of the Mazak cycles and `Q0` of the Fanuc lathe peck no page was found; they are as before.
- [x] 5h-17 **Okuma machining centre, `G501` to `G580`** had no code entries: like `G301` before 5d-01, Address Arithmetic changed the positions behind one, and Scale Spindle Speed its `S`. *Done 2026-12-28:* they have entries. The manual (MG33-018-R11 p. 277) only says that they change between `MODIN` and `CALL`, so gEdit takes the careful reading: a program after every move, with no known end.
- [x] 5h-18 **Fanuc `G5` and `G5.1` stand in a block of their own**, like `G8` (5h-04): the help said so, Check Program said nothing about a move beside them, and called their `R` a length. *Done 2026-12-28:* a word that is not theirs is reported, also on Haas and the lathes. Every form of the manuals passes: the level `R`, the speed `F`, the axes with 0, the stored high-speed cycles `P10001` to `P10999` with `L`, and `G5` alone.
- [x] 5h-19 **Limits of the drilling cycle words, Fanuc and Mazak mills:** the hover text, Edit Cycle and the templates took 0 for the peck `Q` of `G73` and `G83`, the drilling feeds and the leads of `G32` to `G34`, which the control refuses. *Done 2026-12-28:* they must be above 0 on Fanuc; on Mazak the feeds, the leads and the `Q` of `G71.1`, `G72.1`, `G73` and `G83` ([rows](reviews/code-data.md#fanuc-and-mazak-mills-limits-of-the-cycle-words-2026-12-28-10)). The lowest value in the entries is 0.000001, the smallest inch lead. For Haas and Brother no page was found; they are as before.
- [x] 5h-20 **Check Program, a `;` written at the end of a block** (`G8 P1;`, `G5.1 Q1;`, `G11;`) counted as another word beside a code that stands in a block of its own, a false error on Fanuc and Haas. *Done 2026-12-28:* an end of block with nothing or only a comment behind it is no word; words behind a `;` are still reported.
- [ ] 5h-21 **Edit Cycle, the lowest value of a Fanuc word in least increments** (the peck `Q` of the lathe `G74`): the message names 0.000001, but a decimal typed there is refused as rounded, because the control counts whole steps. It should name one step of the machine.

### 5i Backlog features

The backlog of the old roadmap, all of it. Each feature gets a short design note first (what it does, what it refuses, what it costs), and the owner reads the note before the feature is built; a note can also end with "close it". Where a design section exists, it is linked. A feature that reads or changes NC values follows the rules of 5a to 5c. Since 2026-12-06 gEdit ships no Python, so each of these is a built-in command or a part of the app, not a script.

**The design notes** (2026-12-28) are proposed and not read by the owner yet. [The features on one page](phase-5-features.md) has the recommendation for each and all questions to the owner.

- [ ] 5i-01 **Insert text by rule, remove text by rule, and batch replace from a mapping file** ([design](nc-transformations.md#rule-based-text-edits)). M. Note, for the owner to read: [5i-01](nc-transformations.md#note-5i-01).
- [ ] 5i-02 **A Klartext comment toggle that puts the `;` behind the block number** (the owner, 2026-10-08). S. Note, for the owner to read: [5i-02](editor-core.md#note-5i-02).
- [ ] 5i-03 **Load and save formatting per profile** ([design](dialect-profiles.md#load-and-save-formatting)). M. Note, for the owner to read: [5i-03](dialect-profiles.md#note-5i-03).
- [ ] 5i-04 **Commands over several documents:** a combined tool list over several channel files ([design](nc-transformations.md#combined-tool-list)), split a program by tool ([design](nc-transformations.md#split-program-by-tool)) and join programs ([design](nc-transformations.md#join-programs)). They need a command that takes more than one document, which no command does today. L. Note, for the owner to read: [5i-04](nc-transformations.md#note-5i-04).
- [ ] 5i-05 **A multi-level outline from keywords in comments** (tool, operation, step) in the program map. M. Note, for the owner to read: [5i-05](editor-core.md#note-5i-05).
- [ ] 5i-06 **A tool list and a setup sheet written through a template** (HTML), to print. The picture of the path on the sheet is view 5 (5k-05) and not part of this item. M. Note, for the owner to read: [5i-06](program-views.md#note-5i-06).
- [ ] 5i-07 **A chart of axis positions and feed over the program.** M. Note, for the owner to read: [5i-07](program-views.md#note-5i-07).
- [ ] 5i-08 **Live lint:** the findings of Check Program shown as editor markers while typing. L. Note, for the owner to read: [5i-08](nc-transformations.md#note-5i-08).
- [ ] 5i-09 **A tool radius offset applied to the path.** Geometrically hard, and the CAM system already does it; the design note says first what is refused. L. Note, for the owner to read: [5i-09](nc-transformations.md#note-5i-09).
- [ ] 5i-10 **Klartext ↔ ISO and ISO ↔ ISO conversion** for simple motion code. Posting again from the CAM system is the proper way; the design note says first what is converted and what is refused. L. Note, for the owner to read: [5i-10](nc-transformations.md#note-5i-10).
- [ ] 5i-11 **Illustrations for templates and cycle parameters**, drawn by us. The design note says first which of the 257 templates get one. L. Note, for the owner to read: [5i-11](code-assistant.md#note-5i-11).

### 5j Docs and the exit

- [ ] 5j-01 **Retake the screenshots** in `docs/` on the release build (Insert panel, Backplot tab, the Dark Mode switch).
- [ ] 5j-02 **Split the user guide** into more pages; `docs/user/README.md` and `editing.md` have grown long.
- [ ] 5j-03 **The status lines of the design notes** checked against the code, and the planning index brought up to date (it still calls some of the built dialects "not built yet").
- [ ] 5j-04 **The changelog and the user guide** read against what Phase 5 changed (exit, point 4).
- [ ] 5j-05 **The exit gates** on `dev` (exit, point 3), and this page with no open box (exit, point 1).
- [ ] 5j-06 **The page `TODO.md` in the root** is deleted: the last branch that edited the old list is merged (pull request #20), so the pointer page has done its work.

### 5k Views of the program and the calculator

New features the owner proposed on 2026-12-25 and 26 and put into Phase 5 on 2026-12-28 (answer 5.0-13). As in 5i, each gets a short design note that the owner reads before it is built. The notes and the questions are listed on the same page as those of 5i: [the features on one page](phase-5-features.md).

The views of the program are five features that show a program as a picture. They build on what exists: the segments of the [Backplot](backplot.md), the compare, and the lengths and times of [Statistics and Time](nc-transformations.md#statistics-and-time-estimate). The items are in build order: view 2 is the smallest, views 1 and 2 both change only how the segments are coloured, and views 3 and 4 use the time that view 2 adds to a segment.

- [ ] 5k-01 **View 2, path coloured by a value:** the path coloured by tool, feed, spindle speed or time, with a legend. A feed that is out of line shows as one line of another colour. M. Builds on: the Backplot. A segment carries its tool today; feed, speed and time are new fields of [the data contract](backplot.md#the-data-contract-in-brief). Note, for the owner to read: [5k-01](program-views.md#note-5k-01).
- [ ] 5k-02 **View 1, path compare:** two versions of a program overlaid in the Backplot, the unchanged path grey, the removed path red, the added path green. A click on a difference jumps to that place in the compare. For a program that was posted again, where the text diff is thousands of lines and the picture shows that one pocket moved. L. Builds on: the Backplot, [the aligned diff](file-compare.md#aligned-nc-aware-diff-with-merge). Note, for the owner to read: [5k-02](program-views.md#note-5k-02).
- [ ] 5k-03 **View 3, operation cards:** a panel with one card per tool: a small picture of that tool's path, its time and its feed range. A click shows only that tool in the Backplot and moves the editor to it. M. Builds on: the Backplot, Statistics and Time, the [tool list](nc-transformations.md#tool-list). Note, for the owner to read: [5k-03](program-views.md#note-5k-03).
- [ ] 5k-04 **View 4, time strip:** a bar over the whole program where width is machining time, not the number of lines, coloured by tool. A click jumps to that place in the program. M. Builds on: Statistics and Time, which gives the times per tool today. Note, for the owner to read: [5k-04](program-views.md#note-5k-04).
- [ ] 5k-05 **View 5, setup sheet with a picture:** one page to print, with the picture of the path, the tool list, the extents and the time per tool. M. Builds on: the Backplot, the tool list, [Extents](../user/scripts.md#extents), Statistics and Time, [printing](editor-core.md#printing). Note, for the owner to read: [5k-05](program-views.md#note-5k-05).

Open points, for the design notes:

- **How two programs are matched for the path compare:** by geometry with a tolerance, by the lines the aligned diff pairs, or both.
- **Time without machine data:** a time needs the machine's Motion data. Where it is not set, there is no colour by time, no time on a card and no time strip, and a note says which value is missing. gEdit never makes a number up.
- **The limits of the Backplot apply to all five:** one channel at a time, subprogram calls are not followed, and what is not drawn is listed and not guessed.
- **A tool moving along the path** is not part of this. Animation stays in [Not planned](#not-planned).

Two features of [5i](#5i-backlog-features) come first: the operation cards (5k-03) give an outline by tool beside the outline from keywords in comments (5i-05), and the setup sheet with a picture (5k-05) is the sheet written through a template (5i-06) plus the picture.

The calculator is designed in [calculator.md](calculator.md). Step 1 (the engine and the tape, the page and the panel, values from the program and results back as NC words, 17 cards, power and torque with a materials table) is on `dev` since 2026-12-27 (pull request #19).

- [ ] 5k-06 **Calculator, step 2:** the check of a block and a table per tool, the geometry cards, arcs and two blocks from the selection, the caliper link, a factor handed to the scale commands. L. Builds on: the [tool list](nc-transformations.md#tool-list), the path tracker, the [Backplot](backplot.md). Note, for the owner to read: [5k-06](calculator.md#note-5k-06).
- [ ] 5k-07 **Calculator, step 3:** an editor for a user's own cards, and the first standard tables (ISO fits, thread series). M. Builds on: the card format of step 1c. The design note settles first the names of a user's own card files and their folder, and whether a package can carry cards. Note, for the owner to read: [5k-07](calculator.md#note-5k-07).

### Found done when the lists were merged

Open in the old lists, and found done when each old item was checked against the code on 2026-12-28. They are here as the record; the finished items of before are in the archived lists.

- [x] CI time limits (T002): set the job limits of `harness.yml` and `ci.yml` from the first hosted timings plus 30 %. *Done: every job of `ci.yml`, `harness.yml` and `release.yml` has its limit.*
- [x] **The demo scripts on Python 3.9**: they have not run there until CI does (every leg of the python job runs the demo-script tests, one of them on 3.9). *Done: the Python 3.9 leg of the CI job runs the demo-script tests.*
- [x] Runtime scenarios skip the risky paths: the quit dialog's Save All is never clicked, no dropped symlink, no dropped folder (state unknown since 2026-10-28). *Done: `m1-quit-save-all`, `m1-save-changed` and the dropped link and folder of `m1-open`.*
- [x] Harness gaps: window-geometry restore is untested, `expectExit` only queues, `h.disk` cannot remove or list (state unknown since 2026-10-28). *Done: `m2-window-state`, `h.disk.remove` and `h.disk.list`, and `expectExit` waits.*
- [x] Timing-sensitive tests: the wall-clock tests over 100,000 lines and the typing budgets run as the `test:slow` project; the first runner check of their budgets has not been made (state unknown since 2026-10-28). *Done: CI runs `npm run test:slow`.*
- [x] Klartext `RND` and `CHF` carry a motion mark (the code data; T163).
- [x] The Klartext cycles that were missing (20, 220, 221, 233 and others) are in the code data (Wave Y).
- [x] The Fanuc feed option that counts 0.001 is the *Point-less feeds* choice of the machine (T084).
- [x] Sinumerik `G931`: Statistics and Time reads its `F` as seconds; a conversion in the checks was dropped by decision (T085).
- [x] The budgets of `p4-perf` and `m12-perf` ran on a runner (run 48685667519 on `dev`, 2026-12-11: 114 of 114 and 23 of 23).
- [x] The low findings of the second review of M8 (T177, T178).
- [x] The macOS runtime suite and the changed CI jobs ran on GitHub after the Python oracle was retired ([deepening.md](deepening.md), "Left open").

## Waiting on a fact (not open work)

Nothing here is work for a session, and nothing here holds Phase 5. Each item waits for something nobody on the project has: a machine, a control, a real program or a manual page. Until it arrives, gEdit is on the safe side: it refuses, or leaves the text as written and says so, or shows the value as *verify* or *review pending*. When the fact arrives, the item becomes an open item of the phase that is running then.

### The owner's review pages

The pages in [`reviews/`](reviews/README.md) hold the sign-offs of someone who knows the control. They have no date (the owner, 2026-10-30 and 2026-12-06). Open boxes on 2026-12-28:

- [templates](reviews/templates.md): 257
- [code data](reviews/code-data.md): 369
- [machine facts](reviews/machine-facts.md): 57
- [manual checks](reviews/manual-checks.md): 103
- [exit goldens](reviews/exit-goldens.md): 132
- [the owner's public goldens](reviews/owner-public-goldens.md): 23
- [the P4a flags](reviews/p4a-flags.md): 19

### Machine facts per control

Shipped as presets marked *verify*, on the [machine facts page](reviews/machine-facts.md):

- multi-channel (D64): Fanuc `M900`-`M999`, Okuma `G13`/`G14`, Sinumerik `WAITM`/`WAITMC`;
- Fanuc lathes: G-code system A or B, number input and the two point-less feed parameters, the power-up modal state;
- Okuma: the 1 mm unit system on each machine, the number of tool offsets;
- Sinumerik: tool management, a turret `T` or `M6`, a spindle encoder (`CYCLE840` ENC);
- Heidenhain: the control generation and NC software number, the form of cycle 19;
- the facts of the fix round marked "verify" (the Fanuc `T12` short word, the lathe turret, the Fanuc `G86` restart direction, parameter 3405 bit 1, Klartext NC software 07/08, the German dwell text, the Sinumerik `G74` rapid).
- Backplot: the single passes of a lathe (`G90`, `G92`, `G94` and the system B codes) are drawn as four moves in the order of the Fanuc manual; neither the code files nor Statistics and Time state these moves. The Okuma passes `G31` to `G33` stay listed until the code file says which word is the taper ([backplot.md](backplot.md#open-points)).

### Checks on a machine, or by someone who runs one

- **The manual checks that run a program on a machine** or in its simulation (P4a, P4b, P4d, P4e) in [the plan's section 10](phase-4-implementation.md#10-manual-checks-for-the-owner).
- Your machines in gEdit: set up each lathe and check one program with the machine and with "none" (F7, tool list, scale feed with a limit, renumber with `G71 P/Q`).
- Okuma OSP-P300S: **Review of the 22 new and 3 changed entries** by someone who runs such a machine.

### Programs and manuals that would help

- **Your private programs** are in the main checkout's `tests/real/` with a gitignored `manifest.json`. Add a machine to each manifest entry so the transforms and checks can be run over them (counts only).
- **More programs safe to publish** go to `tests/fixtures/nc/owner-public/<profileId>/`, after `node tests/gen/check-anonymized.mjs`.
- Heidenhain DIN/ISO: **One real `.I` file** (your machine, post processor or a programming station).
- Fagor: **One real program** (your machine, a post-processor or a programming station), and the file extension it has.
- Fagor: **The cycle manual of the 8065**, milling and turning. The words of `G81` to `G88`, `G160` to `G165` and `#PROBE` are from 8070 manuals; `G210` to `G212` have none.
- **A real Citizen file and a real Traub file**, as they leave the machine or the post. A few lines with invented numbers are enough.
- **An Okuma lathe with three saddles:** a channel preset needs its manual; only the two-turret preset ships.
- **Klartext, feeds given by a Q parameter** (R10): when a real program shows such a feed.

### Facts no manual page settles

Each was looked for in the manuals knowledge base and not found, or the pages contradict each other. A look at the control, or at a program that ran on it, answers it.

- **`G91` with `G53`, `G153` or `SUPA` on Sinumerik** (`G91 G53 X10.`): Rotate and Mirror leave the block as before. No manual statement was found on what the control does with a distance there.
- **Fanuc `M19 S90` between the speed and the tap** (`S500 M3` / `M19 S90` / `G84 …`): `S90` counts as the tap's speed and is left, `S500` is scaled. No manual page was found that says what the `S` beside `M19` means on a Fanuc control. Sinumerik is right.
- **What a tap takes when it writes no `F`, not settled by a manual page we have:** Haas and Mazak `G74`, `G84`, `G84.2`, `G84.3`, Brother `G74`, `G84`, Okuma mill `G272` to `G284`, Okuma lathe `G77`, `G78`, `G178`, `G179`, `G184`, `G298`, Fanuc `G63`, `G84.2`, `G84.3`. The feed in force is left as written and the finding says that gEdit does not know. `page_settles` in `tap_words.rs` is the list to extend.
- **(verify) Okuma lathe, a `T` beside `G75` or `G76`** (`G01 X40 G75 L2 T0101`) is read as a tool change. The manual shows the two codes as a chamfer and a rounding in a `G01` block and names no `T` there (OSP-P300 LG33-019-R22, p. 56-60), so this is our reading.
- **(verify) `S2=` beside `M19` on a Sinumerik 840D sl:** its manual takes the angle of `M19` from the settings (NC Programming 2020, p. 118-119), so an `S2=900` there could be a speed. The Tool List names each such word it leaves out, and Scale Spindle Speeds each it leaves as written. The same holds for a plain `S` in front of or behind `M19`.
- Fanuc data lines (`G10 L52` … `G11`): **`L30` in the list of values** comes from the manual of a punch press control only; no manual of a milling or turning control that was read has it. With it in the list a `G10 L30` leaves the lines behind it alone, which is the safe side.
- Okuma machining centre: **A length offset in machine coordinates:** `G15 H0` / `G56 H1 Z100`; the travel check compares the `Z` as written. The manual does not say how the offset acts there.
- Okuma OSP-P300S: **`TD=` alone in its block:** counted as a call, after three examples of the operation manual; another page of it says the control stops with an alarm.
- Okuma OSP-P300S: **`MTM=0 TD=03`:** not counted as a call. Is it a misprint for `TG=` in the manual?
- Okuma OSP-P300S: **`G21 HP=6`:** is it allowed? The code file stops at 5.
- **Partial and `R` arcs with a count** (Mazak `P`, Haas `L`): "not resolved"; how the runs go is not readable in the manual text.
- Mazak series T: **The M code list of the machine is missing.** The manual points to the machine's operating manual. gEdit has the 37 codes that the manual's samples use; the clamp codes of `C` disagree between two pages (code + 1 or + 2), so the unclamp codes of spindle 1 are not in.
- Mazak series T: **(verify) A one-line `G71`** (`G71 P210 Q220 I0.2 K0.2 D0.5 F0.3`, manual p. 31): no page says what `I`, `K` and `D` do, so Mirror refuses the block.
- Mazak series T: **(verify) `G123` and `G122.1`:** one page says that `G123` brings back the `X` reading before `G122` (p. 48), another that it ends `G122.1` (p. 50). gEdit keeps refusing until `G123.1`.
- Mazak series T: **(verify) Start values:** the feed mode at power-on is parameter `F93`; gEdit assumes `G99`.
- Mazak series T: **(verify) Second spindle:** how `Z`, `C` and `Y` run behind `M902`, and how `Y` runs for the Z mirror (*Counter spindle: not known* until the machine says so).
- Mazak series T: **(verify) A turned `B`** without `G68.5`: where `X` and `Z` go is not stated; the commands refuse.
- Mazak series T: **(verify) `F` of `G84.2`, `G88.2` under `G98`**, and what a tap takes that writes no `F`: left as written.
- Mazak series T: **(verify) `Q` without a point in `G83`, `G87`:** one sample has `Q5000`.
- Mazak series T: **(verify) `G43.4`, `G43.5`:** in the list, not described. No setting for the table coordinates is named, and `G93` together with them is reported as on a Fanuc.
- Heidenhain DIN/ISO: **Not settled by any manual; one look at a control or its programming station answers them:** the place of `/` (before or behind the number); whether capital and small letters differ in the names of files, tables and labels; whether `S1500,` or `S450.` is read; whether `L1` without a count is a call; whether `% NAME G71` may have the blank; whether `SQ10` without a blank is the square; whether `%:PGM:` takes a name without quotes.
- Heidenhain DIN/ISO: **Templates:** none, until the file form of a cycle definition is known; Edit Cycle then also adds and removes parameters.
- Heidenhain DIN/ISO: **How is a `G200` definition saved** in a file: one line, lines with `~`, or plain lines?
- Fagor: **Not settled by any manual; a look at a control answers them:** whether small letters are read and whether names differ by case; the order of execution inside one block; nested brackets in a comment and a comment behind a `#` statement; how conversational cycles are stored; whether a repeat target without a colon is taken (the 8065 manual says no, the 8070 examples show it); the longest name.
- **DMG MORI:** the file names `1000.MPF` and `2000.MPF` come from training books. Are they what posts write?
- **On a Sinumerik with ISO mode:** in which language does the second program of a file start (gEdit takes the Siemens language), and does the control read `X1 0` as one number?
- **Klartext `CYCL CALL PAT`:** the feed of the call is not read, because no manual page states it.
- **A Fanuc mill program read as Okuma** is refused only when it uses `#` variables or a lathe cycle with `P` and `Q`: the guard needs evidence that tells the two controls apart ([the user guide](../user/dialects.md)).

## More controls (none proposed)

The manuals knowledge base holds enough for more controls and presets; which ones, and what each would need, is on [the control help coverage page](control-help-coverage.md#controls-in-the-knowledge-base-that-gedit-has-no-profile-for). None is proposed.

## Phase 6: UI improvement and optimisation (next)

Not planned in detail. The owner named it on 2026-12-28 as what follows the clean table: improvement of the user interface, and optimisation. Its plan is written when Phase 5 has met its exit, and its items are added here then. `dev` is released to `main` together with this phase (the owner, 2026-12-28): the next release holds Phase 5 and Phase 6. Phase 5 does the measurements of [5e](#5e-speed) and the leftovers of the window and the settings dialog in [5f](#5f-app-settings-and-code-leftovers), so that Phase 6 starts with numbers and without old faults.

## Not planned

Out of scope for gEdit for now. We may revisit them later, but no design work is planned.

- **Native application menus on Windows and Linux:** the ribbon and the command palette carry every command, and macOS keeps its menu (the owner, 2026-12-06; it was a backlog item since 2026-10-08).
- **Toolpath display and simulation:** animation, material-removal simulation, comparison against a design model, machine kinematics and collision checks, machine and tool geometry libraries, simulation setup data (stock, fixtures, tool dimensions), toolpath export to drawing formats. The backplot itself, the tool path as lines, was moved to planned work by the owner on 2026-12-06 and is built (see [the old roadmap](archive/roadmap-2026-12.md#after-v120)); what stays out is everything listed here, and with it the removal of material, stock and fixtures, tools drawn to size, the moves to and from the tool change and anything in the machine coordinate system.
- **Machine communication (DNC):** sending and receiving programs over serial lines, network or FTP transfer, and transfer monitors.
- **Program management:** program databases with machine assignment, revision servers, check-in/check-out, and ERP/PDM integration.
- **Conversational and proprietary formats:** conversational shop-floor formats and viewers for them, and machine-builder-specific cycles. gEdit ships no wait-code (sync) set of any machine builder either. The channel and wait-code patterns of your own machines, on the other hand, are a supported machine setting that you write yourself (built in M12; the presets are generic and marked *verify*), and your own M codes go in a code file of your own (M13).
- **Legacy conveniences:** line-printer output, punched-tape length display, serial print statements for data collection, launching the OS calculator (gEdit has a calculator of its own since 2026-12-27, see [calculator.md](calculator.md)), auto-exit when idle, lock files for concurrent access, a settings password, warning sounds, and virtual space past the line end.
- **Cut from Phase 4 (the owner, 2026-10-12):** next and previous NC event, the channel sync timeline, and moving the configuration folder (export and import of the whole configuration are built).
- **Cut from Phase 2:** external commands (a script can start a program itself), a numeric tolerance in compare, an in-app copy of the user guide, character cleanup with transliteration tables, and a global viewer mode (cut by the owner, 2026-10-08).
- **Closed in the v1.2.0 triage (the owner approved the triage on 2026-10-17; the row numbers are in [the triage](archive/v1.2-triage.md)).** Each with its reason:
  - A per-machine setting for the coordinate system of tool centre point control (T020): on the owner's 5-axis machines the program coordinates turn with the table (review answer Q-A, 2026-10-16), and no machine is known that differs.
  - A tool-word variant for a short Fanuc `T` word (T088): by decision D49 and Q4-20, a short word is the station alone.
  - One program-map item per line for Okuma, so `NEND M02` is listed as the end (T091): by decision ([syntax-okuma §8](syntax/syntax-okuma.md)).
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
- **Dropped on 2026-12-26** (the owner: what is not there now is dropped; [more-dialects.md](more-dialects.md)):
  - Hurco: the `hurco-isnc` code file is written (branch `d7/hurco-isnc`, kept) and cannot be registered without six core changes; BNC, the standard format, is not covered ([D7.3](more-dialects.md#d73-brother-and-hurco-nc)).
  - Philips MillPlus IT (D7.5).
  - An Okuma OSP-P300 machining-centre profile, a newer Haas control generation and the Haas lathes: no manual.
  - A preset for Citizen, and Traub as a preset on the Fanuc lathe: the user guide gives the channel patterns ([D7.6](more-dialects.md#d76-presets-and-small-profiles)).
- **Closed by the owner's answers of 2026-12-28** ([5.0](#50-prelude-the-owners-answers)):
  - A list of the machines or the profiles beside the form in the settings dialog (5.0-03): the form keeps the whole width.
  - A question at open for a plain Fagor program (5.0-07): it cannot be told from Fanuc or Sinumerik, so the user sets the dialect by hand or through the machine, as for Haas, Mazak and Brother.
  - A warning for the diameter switch inside `TLCH1` and `TLCH4` on a WFL Millturn (5.0-08): the paragraph in the user guide is enough.
  - Scaling the second feed `E` of Mazak (5.0-09, item 5d-14): it stays as written, with the note. The item was: **Second feed `E`** (Mazak): `G98 G77 X5. Y5. R-22. Z-20. Q40. F100. E500. J1`, feeds 50 %: `E` left as written, with a note. `E` left out or 0 means 0.5 mm per turn, so scaling it needs its own data mark and the owner's decision.
  - Another name for the Linux package (5.0-02): it stays `g-edit`, with the command `gedit-nc`.
- **Closed when the lists were merged into this page (2026-12-28):**
  - "Manuals that have arrived: Citizen, Traub and WFL" (the control help round): answered by step D7.6, which built the WFL channel preset and decided against the other two.
  - "The Backplot draws lines only": a statement, not an item; arcs as arcs, a stock block and a simulation are in the list above.
