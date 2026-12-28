# More dialects: the plan

Status: **started on the owner's word on 2026-12-25.** The owner confirmed the order (D7.1,
then D7.2) and said to go on without waiting for answers, so the three decisions of the
prelude stood as proposed; the owner confirmed them on 2026-12-28. D7.0 is done. D7.1 is
on `dev` since 2026-12-26 (pull request #4) and D7.2 (Haas and Mazak) since 2026-12-26 (pull
request #5); the owner's review of both is open ([D7.1](#d71-okuma-osp-machining-centre),
[D7.2](#d72-haas-milling-and-mazak-eiaiso)). D7.3 (Brother) is on `dev` since 2026-12-26
(pull request #6), and Hurco is dropped ([D7.3](#d73-brother-and-hurco-nc)). D7.4 (Heidenhain
DIN/ISO, a first version) is on `dev` since 2026-12-26 (pull request #7;
[D7.4](#d74-heidenhain-diniso)). D7.6 is on `dev` since 2026-12-26 (pull request #8): two
channel presets, a correction and the Sinumerik ISO dialect; the rest of it was decided against
([D7.6](#d76-presets-and-small-profiles)). D7.5 (Philips MillPlus IT) is dropped. On 2026-12-26 the owner supplied
five manuals and said that what is not there now is dropped; what the manuals make possible
is [D7.7](#d77-the-manuals-of-2026-12-26).
Each finished part is committed to `dev`. This plan is step **D7** of
[part D of the finish plan of v1.2.0](archive/v1.2-finish.md#d-after-v120). What is still open of it
is in [Phase 5 of the roadmap, package 5d](roadmap.md#5d-the-dialects-added-since-v120).

gEdit reads nine dialects on `dev`, those of D7.1 and D7.2 included, ten with the Brother
dialect of D7.3, eleven with the Heidenhain DIN/ISO dialect of D7.4, twelve with Mazak series T of D7.7 and thirteen with the Fagor dialect of D7.7. The manuals knowledge base holds enough for more controls
and a set of machine presets. Which manuals are there, with pages, is on
[the control help coverage page](control-help-coverage.md#controls-in-the-knowledge-base-that-gedit-has-no-profile-for);
this page says in what order to build them, what each one costs and what has to be decided
first.

## In short

| Step | Control | What it is in gEdit | Size | Real programs to try it on |
|---|---|---|---|---|
| D7.0 | (all) | The prelude: three decisions and the shared rules | S | |
| D7.1 | Okuma OSP machining centre | A child of the Okuma profile with a code file of its own (roadmap R9) | L | Three milling programs in the public fixtures |
| D7.2 | Haas milling, Mazak EIA/ISO | Two children of the Fanuc mill profile | M each | None were available |
| D7.3 | Brother, Hurco NC | Brother: a child of the Fanuc mill profile. Hurco: dropped | M each | None known |
| D7.4 | Heidenhain DIN/ISO | A profile of its own, a fifth syntax family; first version, positions not read | L | None known |
| D7.5 | Philips MillPlus IT | Dropped (2026-12-26) | | |
| D7.6 | WFL, DMG MORI, Index; the Sinumerik ISO dialect. Citizen, Traub and Fagor 8070: not in this round | Two channel presets, a corrected one, one detection rule and a refusal | S each | None known |
| D7.7 | Fagor 8065/8070, Mazak Integrex (EIA/ISO turning), Okuma OSP-P300S additions | Fagor: a profile and syntax family of its own, first version; Okuma: tool words and code entries; Mazak series T: a child of the Fanuc lathe profile, first version built ([D7.7](#d77-the-manuals-of-2026-12-26)) | L, S, M | None known |

The order is by what a user gains per day of work. D7.1 removes a warning the user guide
carries today ("do not trust the code help" on an Okuma milling program). D7.2 adds two widely used
controls. From D7.2 on there is no real program to try the work on, so every dialect from
there ships marked "not tried on real output" until one arrives.

Not in the plan: the controls whose manuals are too thin (Selca, Star, Deckel Dialog 4,
Mitsubishi M700V, the Okuma OSP-P300 machining centre) and the conversational formats, which
are [not planned](roadmap.md#not-planned).

## What one dialect is made of

Every step delivers the same parts. A step is done when all of them are there.

| Part | Where | Note |
|---|---|---|
| Syntax note | `docs/planning/syntax/syntax-<control>.md` | Written first, from the manual: comments, block numbers, program start and end, tool call, the codes that differ from the parent. Every fact with manual and page; what the manual leaves open is marked "verify" |
| Profile | `src/lib/data/profiles/<id>.json` | A child (`extends`) wherever the syntax family is the same |
| Code file | `src/lib/data/codes/<id>.json` | A child that adds, replaces and removes entries, or a file of its own where the same number means something else. Every entry marked "review pending" |
| Detection | The profile's `detect` block, `contradiction.ts` | See [decision 1](#d70-the-prelude) |
| Templates | The code file's `templates`, `tests/fixtures/templates/<id>/` | Program start, tool change, the drilling cycles; more only where the manual is clear |
| Sample program | `src/lib/data/samples/` | Only for a new syntax family or machine type: samples go by those, and the Okuma and ISO milling samples exist. Written by us, never taken from a real program |
| The built-in commands | The crate `gedit-nc` | Tool list, Check Program, the transformations, cycle expansion and the backplot read the new dialect. A code the crate cannot read safely is refused, not guessed |
| Fixtures and tests | `tests/fixtures/nc/<id>/`, `tests/fixtures/tokens/<id>.json`, the resolved code file | Public programs become fixtures; private ones stay in `tests/real/` |
| Machine settings | The profile's `machineParams` | Only what the manual says is a machine setting |
| User guide | `docs/user/dialects.md`, `profiles.md`, `templates.md` | What ships, what is special, what is not covered |
| Records | `control-help-coverage.md`, the review pages, `CHANGELOG.md`, `roadmap.md` | The counts, and a review row per entry and template |

## The steps

### D7.0 The prelude

Three decisions that every later step builds on. Each is a question to the owner below.

1. **How a Fanuc-like control is chosen.** A Haas, Mazak, Brother or Hurco program is mostly
   plain ISO code, and most of its lines are also valid Fanuc. Proposed rule: a child of the
   Fanuc profile is picked automatically only on a marker that only that control writes (for
   Haas the five-axis cycles `G155`–`G165`, for Mazak the tool word `T01T00M06`, for Brother
   `G100`). Without such a marker the program stays "Fanuc", and the user sets the dialect by
   hand or through the machine, which gEdit remembers per file. This is the rule profiles of
   the user's own already follow. The markers named here are examples from the manuals; each
   step proves its markers against every fixture of the other dialects before they ship.
2. **Child profile or machine preset.** Proposed: a control with codes of its own gets a
   child profile, so the status bar names it and its code help is right. A machine builder on
   a control gEdit already reads (WFL, Index, DMG MORI on Sinumerik) gets a machine preset at
   most.
3. **What "done" means without a real program.** Proposed: such a dialect ships, with a
   line in the user guide that it was written from the manual and not tried on real output,
   and the detection stays on decisive markers only.

The prelude also reads the crate `gedit-nc` for what it assumes about the Okuma and ISO
families (lathe meanings, the tool word), so D7.1 and D7.2 start from a list and not from
surprises. No code changes in the prelude.

The full read is done (2026-12-25): the crate has no switch on a dialect, so both children are
data first, with four small code gaps and several inherited lists to restate. See
[what adding a dialect touches](#d70-findings-what-adding-a-dialect-touches).

### D7.1 Okuma OSP machining centre

- **From:** the OSP-P200M programming manual (2005 and 2011).
- **Profile:** a child of `okuma-osp`: the same comments, names, block numbers and
  highlighting. Milling defaults for plane and feed. The tool word changes: a `T` of up to
  four digits prepares the next tool and `M06` changes it, the same reading the Sinumerik
  milling profile already has.
- **Code file:** of its own, not a child. On these controls the same numbers mean different
  things than on the lathe (`G53`–`G59` are tool length compensation), so inheriting the
  lathe entries would be wrong by default.
- **Detection:** `G56 H` (tool length compensation, which the lathe does not write) is the
  marker that picks the new profile. `G15 H` and `G16 H` are not: the lathe writes them too
  (found by the prelude; the first version of this plan had it wrong). The syntax note names
  the other markers. The three public milling programs move to the new profile.
- **Closes:** roadmap R9 with T089 and T100, and the warnings in the user guide.
- **Stays open:** OSP-P300 machining centres, which have no manual in the knowledge base.

**Done:** the syntax note; the profile `okuma-osp-mill` with detection; the code file
`okuma-mill` (436 entries, 617 since 2026-12-28, 31 templates, 37 since then, all review pending); the fixtures and goldens; the
command changes (the machine system `G15 H0`, the return level `G71`/`M53`, the position after
hole patterns, areas and calls, nested `MODIN`, `G60`, `U`/`V`/`W` in a cycle, stored feeds,
spindle positions after `G297`, the travel check, two `T` words and `T=VC1`); the user guide,
the coverage page, the review pages and the changelog entry. Roadmap R9 is closed. Nothing was
tried on a machine.

**Landed** on `dev` through pull request #4 on 2026-12-26. **Still open:** the owner's review of
the 617 code entries and 37 templates.

**Open point for the owner: no manual page on the code entries.** The rules below ask for a
manual page behind every entry and the list in [Done means](#done-means) asks for every entry to
name it. The code file `okuma-mill` names none, and the
[review page](reviews/code-data.md#okuma-machining-centre-added-with-d71) lists the 617 entries
as group rows. The pages are in [the syntax note](syntax/syntax-okuma-mc.md), by section, not on
the entries. The owner decides whether that is enough or the pages are added per entry.

**Still open in the commands** (what a user sees is in
[the user guide](../user/dialects.md#what-the-commands-do-not-do-on-this-dialect); update both
together; the cases with their programs are in [the roadmap](roadmap.md#okuma-machining-centre)):

- A `G15 H=…` with a variable is left as an unknown system; Extents words its positions as a
  coordinate frame.
- Refused although a program could be moved: cycles under `G18`/`G19`, `G71` with `X` or `Y`,
  a hole pattern until `G80`, a `NOEX` cycle block.

### D7.2 Haas milling and Mazak EIA/ISO

- **From:** the Haas VF operating manual and training booklet (2006); the Mazak EIA/ISO
  programming manuals for Fusion 640M, Matrix, Matrix 2 and SmoothG.
- **Profiles and code files:** children of `fanuc-gcode`. Each adds its own codes, replaces
  the entries that differ and removes the Fanuc entries the control does not have.
- **Haas limit:** the manual is the control of 2006 and milling only. Codes of the newer
  control generation are not covered and are not added from memory.
- **Haas source gap** (found 2026-12-25): the knowledge base holds only pages 161 to 192 and
  206 to 211 of the operating manual as text. Every G code below `G154` rests on the training
  booklet alone, so those entries have the group, the words and a short meaning. See
  [the syntax note](syntax/syntax-haas.md).
- **Mazak scope:** EIA/ISO milling. Whether turning on an Integrex is part of a later step is a
  question below.
- **Real programs:** the plan named the owner's public Haas programs and private Mazak
  programs. No real output of either control was available to the step: both dialects were
  written from the manuals and tried on programs written for gEdit only. Nothing was tried on a
  machine.

**Done:** the syntax notes ([Haas](syntax/syntax-haas.md), [Mazak](syntax/syntax-mazak.md)); the
profiles `haas` and `mazak`, children of `fanuc-gcode` with priority below it and markers of
weight 8 (the plan's 20 was not used: the parent's best line is 5, and one certain Okuma or
Siemens rule outweighs 8); the code files `haas` (148 entries: 115 new, 33 replaced, 3 removed;
35 templates) and `mazak` (126 entries: 67 new, 59 replaced, 15 removed; 38 templates), every
entry and template review pending, each file read a second time against the manuals and the
findings applied; two fixtures each, one without a marker; command changes for repeat counts,
the mirror cancel by axis, probing moves, modal macro calls and positions after calls; the user
guide, the coverage page, the review pages and the changelog entries.

`T1 T2 M6` was tried as a Mazak marker and rejected: a Fanuc five-axis mill writes it.
Haas removes `G7.1`, `G12.1` and `G13.1` because of the clash with its `G107`, `G112` and
`G113`, not because an alarm is documented. Mazak removes its 15 codes because the manuals say
a code outside their list raises an alarm.

**Done since:** the registration of the two profiles and code files (test lists, goldens and
the dialect picker included), Remove Comments keeping the comments the control reads (also on the
shipped dialects), and the command changes: arcs with a repeat or turn count, pockets and hole
patterns in Extents, jump targets reached by number, counts in Address Arithmetic, Check Program
at a local subprogram, the times of `M101` and `M102`, the words of a code that stands alone, and
the setting named under tool centre point control.

**Landed** on `dev` through pull request #5 on 2026-12-26. **Still open:** the owner's review of
the 274 code entries and 73 templates.

**Still open in the commands** (what a user sees is in the user guide,
[Haas](../user/dialects.md#what-the-commands-do-on-haas) and
[Mazak](../user/dialects.md#what-the-commands-do-on-mazak); the cases with their programs are in
[the roadmap](roadmap.md#haas-and-mazak) under *Haas and Mazak*; update them together):

- Haas setting 29 (`G91` for one block) and an `L` on a straight move are not read.
- The Mazak second feed `E` is left as written; scaling it needs a data mark of its own and the
  owner's decision.
- A partial arc with a count is "not resolved"; the manual text does not say how its runs go.

**Open points for the owner:**

- **No manual page on the entries.** As for `okuma-mill`, the code files `haas` and `mazak` name
  no page per entry or template, although the rules below ask for one. The pages are in the
  syntax notes, by section.
- **A count chosen on its own** in Address Arithmetic is still calculated, as the guide says;
  leaving counts always would change that rule.
- **Settings the commands cannot read:** Haas setting 29 (`G91` for one block) and 33 (meaning
  of `G52`/`G92`), Mazak parameter F84 bit 5 (increments in high-speed mode).
- **Number defaults:** the Haas sources do not name the factory state of settings 162 and 77;
  gEdit assumes both off. The Mazak default step (0.0001 mm) follows one manual page where a
  cycle page says otherwise for one cycle.

### D7.3 Brother and Hurco NC

- **From:** the Brother NC programming manuals for CNC-C00 (with what the A00 and B00 papers
  add); the Hurco WinMax NC programming manuals. The A00 and B00 manuals are mostly unreadable
  in the knowledge base (of the A00 programming manual only the last pages have text; the first
  chapters of the B00 manuals have none). The Hurco Ultimax 4 manual covers only the BNC
  format, so it is no source for ISNC.
- **Brother:** one child of `fanuc-gcode` for CNC-C00, the newest control the manuals describe
  in full. C00 has nearly everything found on A00 and B00; what differs is help text. The
  markers are forms of a block: `G100` alone is **no** marker (other controls write it for other
  things), it counts with `T`, with `G43` and `H`, or with a move, a position, a speed and
  `M3`/`M4`.
- **Hurco:** two text formats, ISNC (Hurco's option, close to Fanuc) and BNC (Hurco's own, the
  standard equipment). Only ISNC can be a child of `fanuc-gcode`; BNC is left out.
  Conversational programs stay out.

**Brother, done** (on the branch `d7/brother-hurco`, not landed): the [syntax
note](syntax/syntax-brother.md); the profile `brother` with seven markers; the code file
`brother` (204 entries new, 71 replaced, 52 removed, 29 templates of its own, every one review
pending), read a second time against the manuals and the findings applied as far as data can;
fixtures and tests; the user guide, the coverage page, the review pages and the changelog entry.

**Since then:** the profile and the code file are registered, and the command changes are
merged into the branch, among them fixes that also apply to shipped dialects (the changelog
names them).

**Landed** on `dev` through pull request #6 on 2026-12-26 (nine of its ten checks passed; the
macOS debug bundle job never got a runner). **Still open:** the owner's review of the code
entries and the templates. What is still open is in [the roadmap](roadmap.md#brother) under
*Brother*. Nothing was tried on a machine, and no program written by a CAM system for this
control was available.

**Hurco, dropped** (2026-12-26, with everything else that was waiting:
[D7.7](#d77-the-manuals-of-2026-12-26)). The branch `d7/hurco-isnc` is kept as it is, not
deleted. What was found, for the record: The ISNC code file is written and read a second time (branch `d7/hurco-isnc`;
the [syntax note](syntax/syntax-hurco.md)), and it cannot be registered: without changes to the
core, commands would change programs wrongly and silently. Six changes block it:

1. **Repeats:** `K` and `L` as repeat words, in the cycle block and in lines below it, with the
   step under `G90` too.
2. **The arc centre stays in force:** an arc block without `I`, `J`, `K` takes them from the last
   arc block.
3. **The radius stays in force:** an `R` of an earlier arc is not multiplied on its own.
4. **A plane code beside `G43` or `G44`** does not change the plane.
5. **The tool direction** in `I`, `J`, `K` under tool centre point control is no arc centre.
6. **Jumps with a minus sign** (`GOTO -n`, a negative `P`) are jumps to block `n`.

ISNC is the optional format and BNC the standard equipment, so the dialect would not cover the
programs a Hurco shop normally writes, and the CAM samples found were BNC. Whether to build the
six changes, and whether a BNC profile is ever wanted (it needs core work of its own: absolute
arc centres, positive cycle depths), is **the owner's decision**. The user guide says that gEdit
has no Hurco dialect and what to watch.

### D7.4 Heidenhain DIN/ISO

- **From:** the DIN/ISO programming manuals for TNC 426/430, TNC 620, TNC 640 and iTNC 530.
- **Why it is large:** no shipped profile reads its structure. The program opens with
  `%NAME G71 *`, every block ends in `*`, and the G codes have Heidenhain's meanings, with
  cycles written as G codes with `Q` words. The syntax note decides between a fifth syntax
  family (a grammar module, the profile schema, the validator and the lexer of `gedit-nc`)
  and the ISO family with new profile options. The first is cleaner, the second smaller.
- **What carries over:** the cycle knowledge of the Klartext code file. The cycles are the
  same and only their spelling differs, so the entries are derived and not written twice.
- **Detection:** the header line decides alone, like `BEGIN PGM` does for Klartext; the
  extension `.i` counts.

**Decided** ([syntax note](syntax/syntax-heidenhain-iso.md), sections 9 and 10):

- A **syntax family of its own** in the editor (`heidenhain-iso`), read by the **existing
  lexer** with options: long addresses, a block-end character, unread positions and a last
  block that keeps its number. No second lexer.
- **One profile** for all the control generations, without `extends`; a code file of its own
  whose shared cycles are held to the Klartext file by a test.
- **A first version with positions not read** (`syntax.positionsUnread`): Translate, Rotate,
  Mirror, Address Arithmetic, Expand Drilling Cycles, Scale Feed Rates, Extents, Statistics
  and Time and the Backplot refuse the program. A wrong transformation would look right.

**Landed** on `dev` through pull request #7 on 2026-12-26, all ten checks passed. **Done:** the syntax note; the grammar, the
wrong-dialect warning, the print colours and detection; the profile `heidenhain-iso` and the
code file (423 entries, 105 addresses, no templates; every entry review pending); colouring, code
help, program map, tool list, renumbering, part of Check Program and Scale Spindle Speeds; fixtures
and tests; the user guide, the coverage page, the review pages and the changelog entry. Three
faults found in Klartext on the way are fixed (the changelog names them). Written from the
manuals of the TNC 426/430 to TNC 640: nothing was tried on a control, no real program of the
format was available, and nothing is claimed for the TNC7.

**Still open:** the owner's review (the second reading is done, its findings are fixed or
listed). Open items are in [the roadmap](roadmap.md#heidenhain-diniso) under
*Heidenhain DIN/ISO*.

**The second step,** which should wait until a real program was seen: scale feed, label checks,
then the path (centre in its own block, `G90`/`G91` within a block, polar blocks and the other
arc forms) with extents and the backplot, and only then translate, rotate and mirror.

**Questions for the owner** (syntax note, section 10.3): does anyone still use this format, and
can one real `.I` file be had; how is a `G200` definition saved in a file (one line, lines
with `~` or plain lines); one profile for all generations (built that way); inch feed in inch/min
or in tenths (open for Klartext too); is a first release worth shipping while every position
command refuses; is `TNC DIN/ISO` the right short name; can an English and a TNC7 manual be
added to the knowledge base.

### D7.5 Philips MillPlus IT

- **From:** the programming manuals for V410 to V600.
- **Shape:** probably the ISO family with a code file of its own: cycles are defined and then
  called with `G79`, and many numbers mean something else than on Fanuc.
- **Before it starts:** the owner says whether anyone still posts for this control. It is a
  large step for an old control with no real program to try it on.
- **Dropped** on 2026-12-26 with everything else that was waiting
  ([D7.7](#d77-the-manuals-of-2026-12-26)). Nothing was built.

### D7.6 Presets and small profiles

- **From:** [the paper on the presets](syntax/presets-d7-6.md), with the manual page of every fact.
- **Cut to what the manuals prove.** Two channel presets, one corrected preset, one detection
  rule and one refusal; no machine preset, no new profile.

**Decided, item by item:**

| Item | Decision | Why |
|---|---|---|
| Index | The shipped archive preset corrected: it also reads the short names `%_N_1_MPF` and `%_N_2_MPF`, and its label no longer calls `%_N_1_7_MPF` tool data (on these machines it is the bar program of channel 1) | The builder's books allow both names. A preset named Index would only repeat this one |
| DMG MORI | A channel preset: `1000.MPF`, `2000.MPF`, `WAIT_K1`, `WAIT_K2`. No machine preset | The builder's settings are the defaults of the profile. The names rest on training books only |
| WFL Millturn | A channel preset for `SYNC(n)`. No machine preset; the diameter question is a paragraph in the guide | `TLCH1` and `TLCH4` switch `X1` between diameter and radius by themselves, so neither value of the setting is right |
| Sinumerik ISO dialect | A program whose first block is `G291` and that holds no `G290` opens as Fanuc; every other program with one of the two codes alone in a block opens as Sinumerik (`detect.yields`). No code entries on the Fanuc side | Only the first kind is ISO from top to bottom. In all others Fanuc commands would change the Siemens part, while Sinumerik refuses. `G290` with its data in the same block is a turning cycle in the Mazak lists and stays with Fanuc |
| Mixed Sinumerik programs | The commands that need positions, and Scale spindle speeds, refuse the program; the text commands, Edit Cycle and templates refuse where they would get the ISO part wrong. The blocks above a first `G290` are an ISO part only when one of them shows a mark of the ISO dialect, such as `(TEXT)` or `G04 X2.` | Mirror and Address arithmetic changed a dwell; Extents and the Backplot took it for a position; the speed of a tap was scaled without its feed |
| Citizen Cincom | No preset; the guide gives the channel patterns (the owner's decision, 2026-12-26) | The tool list would be wrong for `T0300` |
| Traub TX8i | No preset | The everyday codes mean other things than on a Fanuc lathe, and no page shows how the channels stand in a file. A profile of its own, or nothing |
| Fagor 8070 | No profile in D7.6; since 2026-12-26 a first version as [D7.7](#d77-the-manuals-of-2026-12-26) | At the time there was no programming manual; the rules for comments are only hinted at (quick guide p. 40; alarm 8203, p. 139) |

**Done** (on the branch `d7/presets`, not landed): the five first rows, with tests and the user
guide. On the way, a fault of the shipped Sinumerik presets was fixed: a wait that names its
channels by words (`WAITM(2,WAIT_K1,WAIT_K2)`) was reported as an unknown channel. The control
allows a channel name or a variable there, so gEdit now says that it does not know the name.
Nothing was tried on a machine, and no real program of these builders was available.

**Questions for the owner:**

1. **Citizen:** ship a preset although the tool list is wrong for `T0300`, or leave it at the
   patterns in the guide? *Answered 2026-12-26: guide text only, no preset (as built).*
2. **Citizen and Traub:** can one program file be had as it leaves the machine or the post? It
   settles how `$1` stands in the file; two or three lines with invented numbers are enough.
3. **WFL:** gEdit reads `X1` wrongly in every program that relies on the switch inside `TLCH1` or `TLCH4`. Is
   a warning wanted, or is a paragraph in the guide enough (as built)?
4. **Builders' names in the labels of presets:** the Fanuc lathe has them already (Nakamura-Tome,
   Star). Are WFL and DMG MORI fine too (as built)?
5. **DMG MORI:** the names `1000.MPF` and `2000.MPF` come from training books. Are they what posts
   write?
6. **Mixed Sinumerik programs:** the commands that need positions refuse the whole program (as
   built), and so does Scale spindle speeds, which does not know the tapping cycles of the ISO
   part. Is that right?
7. **Fagor:** can the programming manual of the 8070 be found? If nobody asks for this control, it
   goes off the plan. Answered on 2026-12-26: the 8065 programming manual arrived ([D7.7](#d77-the-manuals-of-2026-12-26)).

Open items are in [the roadmap](roadmap.md#presets-and-sinumerik-in-iso-mode) under *Presets and Sinumerik in ISO mode*.

### D7.7 The manuals of 2026-12-26

On 2026-12-26 the owner supplied five manuals and wrote: what we do not have now is dropped.

**The manuals:**

| Manual | Pages | What it is |
|---|---|---|
| Fagor CNC 8065, Programming manual (Ref. 1309) | 738 | The whole text language, mill and lathe model. The manual that was missing for a Fagor profile |
| Fagor CNC 8070, Examples manual, M model (Ref. 0402) | 102 | Worked examples, partly conversational screens |
| Mazak, Programming Classbook for Integrex Mk IV Matrix (C740PT0001E) | 510 | Operation, parameters, alarms and conversational examples. It holds no EIA/ISO program; it proves parameters and the spindle table |
| Okuma OSP-P300S, tool magazine instruction manual (LE61-621-R1) | 61 | Tool change commands, system variables |
| Okuma OSP-P300S/P300L, DNC-T3/DT operation manual (LE32-153-R01a) | 38 | Program transfer and schedule programs |

They are not in the knowledge base; the papers cite them by title, number and PDF page.

**What they open,** each first as a paper with the page of every fact, then built only as far
as the paper proves:

- **Fagor 8065/8070:** [the syntax note](syntax/syntax-fagor.md) is written (2026-12-26). Its
  verdict: a syntax family of its own, milling first; the first version colours, explains,
  lists tools, renumbers and cleans up, and refuses every command that changes or computes
  positions, feeds or speeds. The 8060 is not named and the 8055 language is not covered.
  **On `dev` since 2026-12-27 (pull request #16), cut 1 of the note with Renumber.** Profile
  `fagor-8065` ("Fagor CNC 8065/8070, milling", `Fagor` in the status bar), syntax family `fagor`,
  344 code entries, no templates, no machine settings, no file extension. It runs the Tool List,
  part of Check Program, Renumber, Remove Block Numbers, Remove Comments, Insert Spaces, Convert
  Case, Block Skip, Edit Cycle and Compare. Translate, Rotate, Mirror, Address Arithmetic, Expand
  Drilling Cycles, both scale commands, Extents, Statistics and Time, the Backplot and Remove
  Spaces refuse. It opens by itself only on the marks of §8.1 of the note; a plain CAM program has
  to be set by hand. The reader learned comments over several lines, `#` and `$` words, `M3.S1`,
  `N90:` and references in brackets, each as a profile option that is off for every other dialect;
  the editor and the crate are held together by `tests/fixtures/fagor-8065/reader.json`. The name,
  the refusals and the cut were decided in the working session, not by the owner. Nothing was tried
  on a control, and no real program was available. Open: *Fagor* in
  [the roadmap](roadmap.md#fagor).
- **Mazak Integrex, EIA/ISO turning:** [the paper](syntax/mazak-integrex.md) is written
  (2026-12-26). The class book does not carry it; the facts come from the Matrix EIA/ISO
  manual for the Integrex IV that the knowledge base already held (H740PB0031E). Its verdict:
  a dialect of its own, "Mazak, G-code series T", a child of the Fanuc lathe profile and not
  of the milling `mazak` profile, in which 17 codes mean something else. Size M. A plain
  turning program carries no mark and has to be set by hand or through the machine. This
  answers the open question of D7.2 (milling only, or turning too).
  **Built as a first version** and on `dev` since 2026-12-26 (pull requests #12 and #13): profile `mazak-t`,
  shown as "Mazak EIA/ISO, G-code series T (turning)", 132 code entries, 13 templates and the
  channel preset for `G109 L1`/`L2` (the manual shows both parts in one file, p. 459 and 467 to
  469). Working decisions of the build, not the owner's: the name; the shipped `mazak` keeps its
  label and the guide calls it series M; a thread keeps its speed and its feed in force like a
  tap (p. 100-101), on this dialect only; the Z mirror refuses a move along `Y` until the machine
  says how `Y` runs on the second spindle; everything below a `G109` is refused by the commands
  that move positions. What went into the crate: the thread rule (`thread_words.rs`), which
  spindle the `S` belongs to for the time estimate (`spindles.rs`), `program.partStart`, a dwell
  in spindle turns, `A` of `G70` to `G72` as a call. Not in it: a mark that tells Scale Spindle
  Speeds which spindle an `S` is for. A second reading (2026-12-26) took `G109` out of the marks
  that choose the dialect, because series M has it too (p. 36), and made a code of series M rule
  the dialect out; a speed that a tap or a thread may run at now stays wherever two spindles or
  two parts leave it open. **Nothing was tried on a machine or on a real program, and
  the facts come from H740PB0031E, not from the class book.** The limits are in
  [the user guide](../user/dialects.md#what-the-commands-do-on-mazak-series-t), the open points in
  [the roadmap](roadmap.md#mazak-series-t) under *Mazak series T*.
- **Okuma OSP-P300S:** [the paper](syntax/okuma-p300s-additions.md) on what the two small
  manuals add to the Okuma lathe dialect, and the build from it (on `dev` since 2026-12-26,
  pull request #10): the tool list reads the tool words of a lathe with a tool changer (`TL=`,
  `TD=`, `TS=`), which it did not before, and the code file has 22 new entries. Open items
  are in [the roadmap](roadmap.md#okuma-osp-p300s) under *Okuma OSP-P300S*. Both manuals are for
  the lathe controls; neither is the programming manual of the OSP-P300 machining centre.

**Dropped,** as this session reads the owner's sentence (everything that was waiting for a
manual, a program or a decision and is not covered by the five manuals):

- Hurco ISNC and BNC ([D7.3](#d73-brother-and-hurco-nc)). The branch `d7/hurco-isnc` stays.
- Philips MillPlus IT ([D7.5](#d75-philips-millplus-it)).
- The OSP-P300 machining centre, the newer Haas control and the Haas lathes: no manual.
- A Traub TX8i profile and a Citizen preset; the guide text on both stays.
- The request for real programs of Citizen, Traub and Heidenhain DIN/ISO as a condition for
  anything. What is on `dev` stays marked as not tried on real output.

Not dropped: the open items of the dialects that are on `dev`, which are in
[the roadmap, package 5d](roadmap.md#5d-the-dialects-added-since-v120).

## D7.0 findings: what adding a dialect touches

Read on 2026-12-25 from the sources; no test was run. In short: a child profile with a code
file of its own can be read by the crate as it is, but a child inherits more lathe (or
Fanuc) meaning than it seems, because lists are inherited whole. Four small code gaps are in
[the table of assumptions](#what-the-code-assumes).

### The checklist

**Always, for every new built-in dialect:**

| What | Where |
|---|---|
| Profile and code file, each registered | `src/lib/data/profiles/<id>.json` and `index.ts` (the parent stands before the child: the order is the last tie-break); `src/lib/data/codes/<id>.json` and `index.ts` |
| Tests with a list of the profiles | `resolved.test.ts`, `p4fSecurity.test.ts` (`tests/unit/`); `compile`, `resolve` (`src/lib/core/profiles/`); `stores/profiles`, `monaco/languages`, `MachinesPage`; `autoSpace`, `tokenizer`, `tokenizer.keywords` (`src/lib/core/nc/`); `compareDefaults`, `channelPresets` (`src/lib/data/profiles/`) |
| Tests with a list of the code files | `load`, `resolve` (`src/lib/core/codes/`), `motion` (`src/lib/core/nc/`), `fanucLathe`, `expand`, `programNumbers`, `templates`, `flags` (`src/lib/data/codes/`) |
| Pinned syntax | A record per profile in `tests/fixtures/pins/m9-syntax.json` (`syntaxPins.test.ts`) |
| Tokens | `tests/fixtures/tokens/<id>.json`, written by hand, at least 60 lines; the crate reads the same file |
| Fixtures | `tests/fixtures/nc/<id>/` with the line `WRITTEN FOR GEDIT`, each file named in `tests/fixtures/README.md`; `expected/detect/<id>.json`; the outline goldens; `codes/flags.json` and its neighbours; one golden per template |
| Tests of its own | `src/lib/data/profiles/<id>.test.ts` and `src/lib/data/codes/<id>.test.ts`, as `sinumerikMill.test.ts` does; the grammar corpus in `src/lib/core/grammar/testCorpus.ts` |
| Generator | The `OWN` table in `tests/gen/random_cases.py` |
| Docs | `docs/user/dialects.md`, `profiles.md`, `scripts.md`, `README.md`, the main `README.md`, `architecture.md` and `roadmap.md` all say "six"; `CHANGELOG.md` under *Unreleased*, in the same commit as the `feat` |

**Only if it applies:** command goldens in `tests/fixtures/scripts/`, modal and motion
goldens, the profile lists in the crate's `tests/backplot.rs`, the runtime scenarios, the
file associations in `tauri.conf.json` (a new extension only), and the schemas and validators
(a new grammar or option only: the schemas hold no list of dialects). No sample program is
needed: samples go by grammar and machine type, and `okuma-mill.nc` and `iso-mill.nc` exist.

### What a child inherits

- **Profiles** (`mergeProfile` in `src/lib/core/profiles/resolve.ts`): objects merge member
  by member, **lists are replaced whole**, `id`, `name` and `shortName` must be its own.
- **Code files** (`src/lib/core/codes/resolve.ts`): an entry replaces the parent's entry of
  the same code whole, `remove` drops parent codes, templates merge by `id`, and
  `removeTemplates` drops parent templates by `id` (5h-06): a Haas file keeps every Fanuc
  template it neither rewrites nor lists there.
- **`codes` is a plain name.** A child of `okuma-osp` may name a file that does not extend
  `okuma.json`. That file then needs an entry in every group the profile lists in
  `machineParams.modalGroups`.
- **Dropping a machine setting.** The merge accepts `null`, but the validator refuses it for
  `machineParams`. A child writes `"variants": []` and `"channels": { "waitLetters": [],
  "presets": [] }`; `numberInput` needs at least one preset, so it restates its own list. Two
  leftovers show on the Machines page: an empty Channels step (`hasChannelsStep` asks only
  whether `channels` is there) and the diameter box (as on `sinumerik-mill` today).

### Detection

Every line adds the weight of the strongest rule it matches; a veto line sets a profile to 0;
a tie goes to the higher `priority`, then to the profile in use, then to the order in
`index.ts`. A dialect picked by hand, or through a machine, is remembered per file and
replaces detection.

**Nothing prefers a child to its parent.** `sinumerik-mill` wins only by rules of its own: it
restates the list, scores milling lines, vetoes turning words and has a lower priority, so a
tie stays with the parent. For the next steps:

- **Okuma.** `G15 H` and `G16 H` do not say "milling": the OSP lathe writes them too (they are
  in `okuma.json`). `G56 H` does; `M06`, `G17` and Y moves only point that way. Candidates for
  the veto are `G50 S`, LAP calls, `SB=` and six-digit `T` words (not four-digit ones: those
  are legal on a machining centre); the manual has to confirm each. The child restates `.min`,
  `.sub`, `.ssb` and the header rule.
- **Okuma guard.** `contradiction.ts` always names `okuma-osp`. It needs what
  `siemensProfileOf` does for Siemens. It compares syntax families, so it never warns about a
  child opened as its parent, nor about a Haas program opened as Fanuc.
- **Haas, Mazak.** A child without a `detect` block copies Fanuc's rules and its priority 1.
  It restates the rules, takes a priority below 0 and adds markers of weight 20 or more.

"No fixture moves" is held by `detect.test.ts`, `detect.slow.test.ts`, `contradiction.test.ts`,
`okuma.test.ts`, `fanucLathe.test.ts`, `sinumerik.test.ts`, `sinumerikMill.test.ts`,
`detectRp.test.ts`, `detectionLeftovers.test.ts`, `outline.test.ts` and `ownerPublic.test.ts`.
`okuma.test.ts` says today that no other profile scores on `G15 H` or claims `.min`: D7.1
rewrites those two tests.

**The three public Okuma milling programs** move to a folder named after the new profile. Then
change: `expected/detect/owner-public.json`, `expected/outline/owner-public/` (three known gaps
become goldens), `expected/owner-public/known-gaps.json`, both `modal-states/owner-public*.json`,
`flags.test.ts`, `okuma.test.ts`, `testCorpus.ts`, `reviews/owner-public-goldens.md`, and the
paths inside eight files of `recorded/commands/`. No update command renames those paths: replace
the text. The answers stay, because a recorded case carries its own profile.

### What the code assumes

| Where | Assumes | For a child |
|---|---|---|
| `okumaRules`, `TOOL_DIGITS` (`grammar/okuma.ts`) | A `T` word has four or six digits; others get no colour | **Code:** `T1` on a machining centre |
| `EVIDENCE` (`contradiction.ts`) | Okuma means `okuma-osp` | **Code**, see above |
| `CYCLE_RETURNS`, `levels_of` (`cycles.rs`); `SETS_VALUES` (`codes/load.ts`) | A cycle returns to the start or to R | **Code**, or no `expand`: Okuma returns to the `G71 Z` level with `M53`/`M54` |
| `TCP_SENTENCE` (`translate.rs`) | Names a Fanuc parameter | Text shown on Haas and Mazak while `syntax.tcpTableCoordinates` is inherited |
| `machine_type_of` (`modal.rs`), read by nearly every command | Diameter X, turning plane, no drilling cycles on a lathe | Data: `machineType: "mill"`, `addresses.diameter: []` |
| `numbering.references`, `outline`, `toolCall.ignore` (Okuma) | `G85`–`G88` are LAP calls to an `N` name, `G161`–`G176` are macros, `G71`–`G78` hide a `T` | Data: restate. On a machining centre `G85`–`G88` are boring cycles |
| `modal.initial`, `addresses` (Okuma) | `G18`, `G95`; arc centre `I`, `K` only | Data: `G17`, `G94`, add `J` |
| `OFFSET_GROUPS` (`translate.rs`), `shifts_zero` (`geom.rs`), `extents.rs`, `backplot.rs` | An offset code is in the group `offset` or `lengthComp` | Data: Haas `G110`–`G129` and `G154` go in `offset`, Okuma `G53`–`G59` in `lengthComp`. No command knows them by number |
| `is_packed_count` (`address_arithmetic.rs`) | `G76` with a two-block `P` is Fanuc threading | Reached only if the entry declares blocks |
| `two_tools_with_change` (`program_checks.rs`) | Two `T` words with `M6` are fine when the tool rule takes the first | `T01T00M06` works; the manual says which `T` is loaded |
| `numbering.calls`, entry `M97` (Fanuc) | `M97` ends a macro interrupt | Data: on Haas `M97 P` calls an `N` line. Replace the entry, restate the lists |

LAP, `tappingElsewhere` and the two-turret codes are flags or presets, never numbers in the
code. The crate has no switch on a profile id or on a grammar. Haas `G47`, `G103`, `G150`,
`G187` and the five-axis cycles are missing from `fanuc.json`, so the child only adds them.

### Regenerating

Put `taskpolicy -b` in front; the `cargo` commands run in `src-tauri/crates/gedit-nc`.

1. `UPDATE_RESOLVED=1 npx vitest run resolved`
2. Only if a **parent's** code file changed, before the commit: `python tests/gen/rebase_recorded.py`,
   then `UPDATE_RECORDED=1 cargo test --test recorded` and the same with `--test recorded_inner`.
   Never the random generator for a change of data only.
3. `npx vitest run outline -u` and `npx vitest run grammar -u`; read the diff.
4. Moved public programs: `UPDATE_MODAL_STATES=1 npm run test:slow` writes the list of
   profiles, then `UPDATE_MODAL_STATES=1 cargo test --test modal_states` the states, then the
   slow tests once more without the variable.

Then the unit and slow tests and the crate's tests have to pass.

### Risks found by the reading

- **An inherited list is silent.** Left alone, renumbering would treat an Okuma `G85` boring
  line as a LAP call. Each child gets a test that names every inherited list it accepts.
- **What users already have stays.** A machine, a remembered file, a user profile or a script
  header that names `okuma-osp` or `fanuc-gcode` does not move to the child.
- **The parent still reads milling.** The goldens `okuma-milling-as-lathe` and
  `okuma-machining-centre-tap` stay valid for a program opened as a lathe by hand.

## How a step runs

The protocol of the earlier milestones, unchanged: prelude with the contracts, work packages
in parallel, integration, the gates, one commit per step on `dev`.

| Task | Agent | Model, effort | Why |
|---|---|---|---|
| Syntax note, the profile's rules, detection markers | `gedit-nc-architect` | Opus, high | What a code means and how dialects are told apart is NC-critical |
| Code file and templates, one author per file | `gedit-nc-architect` | Opus, high | Every entry is read from a manual page |
| Second reader: every new entry and template against its manual page | `gedit-judge` | Opus, extra high | The one hard verify stage; the reader has not written the content |
| Grammar, validator, lexer and command changes with their tests | `gedit-impl` | Sonnet, high | Scoped implementation against goldens |
| Fixing what the reader found | by finding | Opus for NC findings, Sonnet medium for texts | |
| User guide, coverage page, review pages, changelog | `gedit-docs` | Sonnet, medium | Written from the hand-offs |
| Fixture registration, counts, renames | `gedit-mech` | Haiku, low | Exact recipes only, and the result is checked |

Tests stay light: `taskpolicy -b`, only the files a change touches, `--project unit`, one
full run at integration, the runtime harness on the GitHub runner only. The crate's long
tests (`recorded`, `recorded_inner`, `modal_states`, `owner_public`) run with
`--profile replay`, also when they regenerate, and one at a time on the machine.

## Rules for the content

- **Facts only.** Code numbers, word names, argument order and value ranges come from the
  manual; every label, description and sample value is our own. Nothing is copied.
- **A page behind every entry.** An entry or template without a manual page is not added.
  What the manual does not say is not filled in from memory.
- **Marked until checked.** Everything new is "review pending" on the review pages until
  someone reads it on a control.
- **Real programs.** Public programs may become fixtures. Private programs are run locally
  and reported as counts. Sample programs and test snippets are written by us.
- **Refuse, do not guess.** Where a command cannot read a new code safely, it refuses the
  block and says so.

## Risks

- **Detection gets worse for Fanuc.** Four new children share most of their lines with
  Fanuc. A marker that is too weak sends Fanuc programs to the wrong child. Decision 1 and a
  test of every marker against every other dialect's fixtures hold this.
- **Unproven dialects.** From D7.2 on nothing is tried on real output. The note in the user
  guide says so; a real program from a user is the first real test.
- **The commands.** The crate `gedit-nc` was written against six dialects. A child that
  changes the tool word or a code group can make a transformation silently wrong, which is
  the one kind of error that counts as a blocker. Each step adds goldens for the commands on
  the new dialect before the profile ships.
- **Old manuals.** The Haas and Okuma manuals are from 2005 to 2011. Newer controls may
  read more codes; the profile says which generation it was written from.
- **Size.** All of D7 is months of work, not weeks. It is cut so that every step ships on
  its own and the plan can stop after any of them.

## Questions for the owner

1. **The order.** Answered on 2026-12-25: D7.1 (Okuma machining centre), then D7.2 (Haas
   and Mazak). Still open: which of D7.3 to D7.6 are wanted at all.
2. **Choosing a Fanuc-like control** (decision 1): automatically only on a decisive marker,
   otherwise by hand or through the machine? Answered on 2026-12-28: as proposed.
3. **Child profile or preset** (decision 2): as proposed? Answered on 2026-12-28: as proposed.
4. **Shipping without a real program** (decision 3): as proposed, or wait for programs? Are
   there Brother, Hurco, DIN/ISO or MillPlus programs anywhere? Answered on 2026-12-28: as
   proposed; a dialect ships marked "not tried on real output", and Heidenhain DIN/ISO ships as a
   first version with the position commands refusing.
5. **Mazak:** milling only, or turning on an Integrex too? Answered on 2026-12-26 (turning too; the class
   book brought the question, the knowledge base's EIA/ISO manual the facts): [D7.7](#d77-the-manuals-of-2026-12-26).
6. **MillPlus IT:** still wanted? Answered on 2026-12-26: dropped.
7. **Manuals worth adding to the knowledge base:** an OSP-P300 machining-centre programming
   manual, a Haas manual of the newer control generation and one for the lathes, the Fagor
   8070 programming manual. Each turns a limit above into covered ground. Answered on
   2026-12-26: the Fagor 8065 programming manual has arrived; the others are dropped.
8. **Releases:** one release per step, or D7.1 and D7.2 together as the next one? Answered on
   2026-12-28: neither; `dev` is released together with Phase 6 of [the roadmap](roadmap.md).

## Done means

For each new dialect:

- A program of that control opens with the right dialect in the status bar, on its decisive
  marker or by the user's choice, and no fixture of another dialect moves to it.
- The program map, the tool list and the highlighting are right on the fixtures.
- Every code entry and template names its manual page and is on the review pages.
- The built-in commands either work on the dialect, shown by goldens, or refuse.
- The user guide says what ships, from which manual, and what is not covered.
- The gates are green: the type check with 0 errors and 0 warnings, the unit tests, the
  crate's format, lint and tests, the build, and the docs link check.
