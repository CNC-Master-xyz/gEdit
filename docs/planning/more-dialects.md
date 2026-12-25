# More dialects: the plan

Status: **proposed on 2026-12-25; the owner confirmed the order the same day (D7.1, then
D7.2). Nothing is started.** Like every milestone after v1.2.0, a step starts only when the
owner says so ([part D of the finish plan](v1.2-finish.md#d-after-v120)); this plan is step
**D7** there.

gEdit reads six dialects. The manuals knowledge base holds enough to add nine more controls
and a set of machine presets. Which manuals are there, with pages, is on
[the control help coverage page](control-help-coverage.md#controls-in-the-knowledge-base-that-gedit-has-no-profile-for);
this page says in what order to build them, what each one costs and what has to be decided
first.

## In short

| Step | Control | What it is in gEdit | Size | Real programs to try it on |
|---|---|---|---|---|
| D7.0 | (all) | The prelude: three decisions and the shared rules | S | |
| D7.1 | Okuma OSP machining centre | A child of the Okuma profile with a code file of its own (roadmap R9) | L | Three milling programs in the public fixtures |
| D7.2 | Haas milling, Mazak EIA/ISO | Two children of the Fanuc mill profile | M each | Haas: the owner's public examples. Mazak: the private examples |
| D7.3 | Brother, Hurco NC | Two more children of the Fanuc mill profile | M each | None known |
| D7.4 | Heidenhain DIN/ISO | A profile of its own, probably a fifth syntax family | L | None known |
| D7.5 | Philips MillPlus IT | A profile with a code file of its own | L | None known |
| D7.6 | Citizen, Traub; WFL, Index, DMG MORI; the Sinumerik ISO dialect; Fagor 8070 | Channel presets, machine presets and two small profiles | S to M each | None known |

The order is by what a user gains per day of work. D7.1 removes a warning the user guide
carries today ("do not trust the code help" on an Okuma milling program). D7.2 adds two widely used
controls, and both have real programs. From D7.3 on there is no real program to try the work on, so every dialect from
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
| Sample program | `src/lib/data/samples/` | Written by us, never taken from a real program |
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

A first look on 2026-12-25, by searching the sources and not by reading them through: the
crate names Okuma only where it describes something the profile or the code file sets (the
`$` continuation line, the LAP contour as a code group, the feed-unit word), and no Okuma
lathe meaning is written into it by name. Klartext has handling of its own in most modules.
That makes a child of the Okuma profile with a code file of its own look like the Sinumerik
milling profile did: data first, code only where a test shows a gap. The prelude's reading
still has to confirm it.

### D7.1 Okuma OSP machining centre

- **From:** the OSP-P200M programming manual (2005 and 2011).
- **Profile:** a child of `okuma-osp`: the same comments, names, block numbers and
  highlighting. Milling defaults for plane and feed. The tool word changes: a `T` of up to
  four digits prepares the next tool and `M06` changes it, the same reading the Sinumerik
  milling profile already has.
- **Code file:** of its own, not a child. On these controls the same numbers mean different
  things than on the lathe (`G53`–`G59` are tool length compensation), so inheriting the
  lathe entries would be wrong by default.
- **Detection:** the guard that exists today (`G15 H`, `G16 H`, `G56 H`) becomes the rule
  that picks the new profile, and the three public milling programs move to it.
- **Closes:** roadmap R9 with T089 and T100, and the two warnings in the user guide.
- **Stays open:** OSP-P300 machining centres, which have no manual in the knowledge base.

### D7.2 Haas milling and Mazak EIA/ISO

- **From:** the Haas VF operating manual and training booklet (2006); the Mazak EIA/ISO
  programming manuals for Fusion 640M, Matrix, Matrix 2 and SmoothG.
- **Profiles and code files:** children of `fanuc-gcode`. Each adds its own codes, replaces
  the entries that differ and removes the Fanuc entries the control does not have.
- **Haas limit:** the manual is the control of 2006 and milling only. Codes of the newer
  control generation are not covered and are not added from memory.
- **Mazak scope:** milling first. Whether turning on an Integrex is part of this step is a
  question below.
- **Real programs:** the Haas programs of the owner's public examples become fixtures. The
  Mazak programs are private: they are run in `tests/real/` and only counts are reported.

### D7.3 Brother and Hurco NC

- **From:** the Brother NC programming manuals for CNC-A00, B00 and C00; the Hurco NC
  programming manuals for Ultimax 4 and WinMax.
- **Brother:** one child of `fanuc-gcode`. The three control generations are compared in the
  syntax note first; if they differ in what a CAM program writes, the newest (C00) is the
  profile and the differences become machine settings.
- **Hurco:** two text dialects. ISNC is close to Fanuc and becomes a child of `fanuc-gcode`.
  BNC is Hurco's own format; the syntax note decides whether it is a second child or left
  out. The conversational programs stay out.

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

### D7.5 Philips MillPlus IT

- **From:** the programming manuals for V410 to V600.
- **Shape:** probably the ISO family with a code file of its own: cycles are defined and then
  called with `G79`, and many numbers mean something else than on Fanuc.
- **Before it starts:** the owner says whether anyone still posts for this control. It is a
  large step for an old control with no real program to try it on.

### D7.6 Presets and small profiles

Each is independent and small; any of them can also be done earlier.

- **Citizen Cincom and Traub TX8i:** gEdit reads channels as sections of one file, and a
  machine's channel settings name the section start and the wait marks as patterns (the
  Okuma two-turret and the Sinumerik tagged-section presets work this way). No shipped
  preset has `$1`/`$2` section starts or `!` wait marks (checked 2026-12-25), so the step
  adds one generic preset per control on the Fanuc lathe profile, marked *verify*, and
  checks that the highlighting does not flag `$1` and `!` lines. No new channel code is
  expected. No builder's own wait-code set ships; that stays
  [not planned](roadmap.md#not-planned).
- **WFL, Index, DMG MORI:** machine presets on the Sinumerik profiles, with only what the
  manuals name as machine settings.
- **The Sinumerik ISO dialect:** a program in that mode is Fanuc code. The step is a
  detection rule for `G291` and a note; `G290` and `G291` become code entries.
- **Fagor 8070 milling:** a basic profile with the code list and the canned cycles. The `#`
  statements and the `V.` variables are highlighted and get no code help until the
  programming manual is there.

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
full run at integration, the runtime harness on the GitHub runner only.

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
- **Unproven dialects.** From D7.3 on nothing is tried on real output. The note in the user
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
   otherwise by hand or through the machine?
3. **Child profile or preset** (decision 2): as proposed?
4. **Shipping without a real program** (decision 3): as proposed, or wait for programs? Are
   there Brother, Hurco, DIN/ISO or MillPlus programs anywhere?
5. **Mazak:** milling only, or turning on an Integrex too?
6. **MillPlus IT:** still wanted?
7. **Manuals worth adding to the knowledge base:** an OSP-P300 machining-centre programming
   manual, a Haas manual of the newer control generation and one for the lathes, the Fagor
   8070 programming manual. Each turns a limit above into covered ground.
8. **Releases:** one release per step, or D7.1 and D7.2 together as the next one?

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
