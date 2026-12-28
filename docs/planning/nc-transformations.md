# NC transformations

Operations that rewrite NC code or report on it. For each one: what it does, its options, and the edge cases that matter for CAM output. Dialect details (comment syntax, block-number format, addresses) come from the profile ([dialect-profiles.md](dialect-profiles.md)). Syntax facts are in [syntax/](syntax/).

Tag format: `Priority · Size · Delivery`. **Core** = built into the app, works without Python. **Script** = bundled Python script ([scripting.md](scripting.md#bundled-script-library)).

> **Status.** Design note from 2026-09-19. What shipped is described in the user guide ([Transformations](../user/transformations.md) and [Scripts](../user/scripts.md)); where this note and the guide differ, the guide is right. The [roadmap](roadmap.md) gives the status of each item (its rows link to the sections below), and a *Status* line under a heading says what happened to it. In short: the transform framework, number formatting, the tokenizer and both modal interpreters (Python in M6, TypeScript in P3a), renumbering (with references) and the cleanups shipped in Phase 1 and M6; block skip, extents, program checks and address arithmetic in M10; scale feed, scale speed and tool list in Phase 1. Deferred to the backlog: text insert and removal by rule, batch replace, split, join, combined tool list. Cut: character cleanup (its reporting half is in the program checks). Phase 4 (tagged `P3` below): geometry transforms, drilling-cycle expansion, statistics and time estimate. Where a command is "disabled" below, the program does not offer it for that dialect and says why.
>
> **Note of 2026-12-06.** Where this note says *Script* or "bundled Python script", read the built-in commands: since 2026-12-05/06 the eleven commands are written in Rust (the crate `gedit-nc`), gEdit ships no Python, and the forms, results and refusals are as described here. For a summary of how gEdit is built, see [architecture.md](architecture.md).

## Shared foundations

### Transform framework
`P1 · M · Core`

**Status:** shipped in Phase 1.

All transforms (core and script) share the same behavior:

- **Scope:** the selection if there is one, otherwise the whole document. Partial lines in a selection are extended to whole lines.
- **Output target:** replace in place, or open the result in a new untitled tab with the same dialect. With a new tab and a selection, only the selected lines are copied.
- **One undo step:** the result is applied through Monaco edit operations. The app diffs old and new text and changes only the lines that differ, so bookmarks and folding outside the changed lines survive.
- **Summary:** each run reports what it did in the status bar, for example "Renumbered 1,284 blocks, skipped 12 lines" or "Scaled 310 feed words, 4 skipped (variables)". Skipped cases can be listed in the results panel.
- **Remember last parameters:** each transform form starts with the values used last time (stored in the state file).

### Number formatting
`P1 · S · Core`

**Status:** shipped in Phase 1.

All numeric transforms write numbers with the same rules, taken from the profile and adjustable per run:

- Decimals: fixed count, or keep each value's original number of decimals (default).
- Keep or drop trailing zeros (`10.500` → `10.5`), and keep a trailing decimal point (`10.`) when the original had one. On Fanuc-style controls a missing decimal point can change the meaning of a value ([syntax-fanuc.md](syntax/syntax-fanuc.md)), so never drop the point when the profile says it is significant.
- Leading zeros and explicit plus sign: kept as in the original (`X+10.5` stays signed, which Klartext requires).
- Decimal separator from the profile (point; comma only where the control accepts it).

### NC tokenizer and modal interpreter
`P1 · M · Core` (tokenizer) · `P2 · M · Core + Script` (modal interpreter)

**Status:** tokenizer shipped in Phase 1; Python modal interpreter in M6; TypeScript modal interpreter in P3a (roadmap, Phase 3 table).

Most functions need the same two building blocks. We build each once per language:

- **Tokenizer:** splits a line into block number, skip mark, address words, keywords, comments, strings and variable expressions, driven by the profile. It is used by the program map, navigation, hover, the code inspector, compare normalization and the core transforms.
- **Modal interpreter:** tracks absolute/incremental mode, plane, motion mode (G0–G3), active tool, feed, spindle state and speed, work offset, and canned-cycle state from the top of the file. It is used by NC-event navigation, the code inspector's "modal state at cursor", extents, checks and geometric transforms.

The core has a TypeScript version. Bundled scripts share a small standard-library-only Python module (`gedit_nc.py`, with its helper modules) with the same concepts. Both are tested against the same fixture files (sample CAM programs with expected tokens and modal states as JSON), so they do not drift apart. The TypeScript tokenizer shipped in Phase 1; the Python modal interpreter in M6; the TypeScript modal interpreter in P3a (it equals the Python one line by line on the shared goldens).

## Block numbers

### Renumber blocks
`P1 · M · Core` (basic) · `P2 · S · Core` (advanced options)

**Status:** basic options shipped in Phase 1 and M6; since bug-fix round 1 a line that continues the block above it (an Okuma `$` line) is never numbered, also when `$` is not in the skip list; the advanced options (fit to maximum, align to a column, `everyNth`, skip rules, start trigger) shipped in Phase 4 (P4d, plan §6.6 rules 1–7). Klartext has no dialog; see [Renumber Blocks…](../user/transformations.md#renumber-blocks).

Adds block numbers where missing and makes existing ones consecutive. It uses the profile's numbering settings. A small form can open before the run to change start and increment for this run only (setting).

Options:

- Prefix (`N`) and alternative prefixes that also count as block numbers (`:` on some ISO controls)
- Start value, increment, fixed digit count with zero padding (`N0010`)
- Maximum value (blank: the dialect's maximum, 99999 on Fanuc; a dialect that sets none has no maximum), and what happens beyond it: wrap to the start value, or stop with a warning. "Fit to maximum" picks the largest whole increment (not rounded, at least 1) so that the last numbered block stays at or below the maximum; without a maximum, or when even an increment of 1 does not fit, the run is refused and writes nothing.
- Spaces after the number, or pad to a fixed column so the code after the number lines up (a head that reaches the column gets one space; a tab counts as one character)
- Number every Nth block: the blocks in between lose their number, except the ones a reference names and main blocks (owner, 2026-10-19)
- Number only lines that already have a number, or all eligible lines
- Lines to skip: lines starting with any listed prefix (`%`, `O`, `(`), lines containing any listed text, empty lines, and a number of leading or trailing lines (protects a header and the final `%`)
- Restart the sequence at lines matching the program-start pattern (several programs in one file)
- Start trigger: begin at the first line containing a given text, or at the line after it; once per run, and a text that is not there refuses the run
- Order of the per-line decisions (plan §6.6 rule 7): continuation, empty line, program marker, first/last lines, before the trigger, skipped prefix, skipped text, block name, only-numbered, stopped at the maximum, every Nth, number

Edge cases:

- Only the number at the start of a block is touched, after an optional skip mark (`/N100` or `N100 /` depending on the profile). Never touch an `N` inside a comment or a string.
- Alphanumeric sequence names (Okuma `NLAP1`) are jump targets, not numbers, and are left alone.
- Klartext: every logical block is numbered consecutively from `0` (`BEGIN PGM`) in steps of 1, with no options. Continuation lines of multi-line cycle definitions (ending in `~`) have no number and are skipped ([syntax-heidenhain.md](syntax/syntax-heidenhain.md)).
- If the program contains block-number references (jumps, return targets, turning-cycle ranges), a plain renumber silently breaks them. Detect the profile's reference patterns and warn, then offer [reference-aware renumbering](#reference-aware-renumbering).
- Large files stay undoable (see [framework](#transform-framework)).

### Remove block numbers
`P1 · S · Core`

**Status:** shipped in Phase 1; since M6 it keeps the numbers that a jump or cycle points at (option on by default). Since bug-fix round 1 it also recognises the Sinumerik jump written without a blank (`GOTOB:20`, `GOTOF:20`) and writes a row for it.

Removes the block number and the space after it at the start of each block, in the selection or the whole file. Keeps skip marks (`/N100 G0` → `/G0`). The command is not offered for profiles where numbers are mandatory (Klartext), and says why.

### Reference-aware renumbering
`P3 · L · Core`

**Status:** shipped in M6 (pulled forward from Phase 3) for references inside the program; references across programs and files shipped in Phase 4 (P4d, plan §6.6 rules 8–13) and are described below. The user guide ([Transformations](../user/transformations.md#renumber-blocks)) is right where this note differs.

Renumbers and also rewrites references to block numbers, so jumps and cycle ranges still point to the right blocks. The profile lists reference rules: a trigger (for example a jump keyword, a subprogram return with a target, or a turning cycle with start/end blocks) and the addresses whose values are block numbers. It runs in two passes: build an old → new map, then rewrite the references. It warns about references to numbers that do not exist or that appear twice. Plain CAM milling output rarely needs it. Lathe cycles with start/end block ranges do.

**Across programs (P4d).** Each reference rule says whose block the value names: the program it stands in (`own`), the program the same line calls (`called`) or the program that calls the one it stands in (`caller`); a profile's `calls` rules say which lines call a program and in which address. A reference is rewritten only when its program is resolved and provable, one by one: `M99 P` when exactly one program of the file calls this one (the caller is looked for in this file only; owner E, 2026-10-22: callers in other open documents are not looked at); `M98 P… Q…` is followed into the called program but stays report-only (owner decision, 2026-10-19). A local call (`M98 Q30`, `CallRule.localAddress`) proves the caller only for an `M99 P` inside the part it runs, from block 30 to the next `M99`; a call code without its program word (`M96`, `G65` alone) is no call; an interrupt (`M96 P…`, `CallRule.interrupt`) never proves a caller and has its own row (owner D, 2026-10-22); `M198` stays a call (`P` is a file number on a control with parameter 3404 bit 2 off and a Handy File or floppy, a machine fact). A reference of a program whose block cannot be told is also reported, and asked about before the run, when it may point into the renumbered lines. The Fanuc packed `P` is read as the 30i manual does (`M98 P21010` = count 2, `O1010`). Every refusal has its own row: no readable call, program not in the file, program twice, no caller, several callers, interrupt. A kept reference has two wordings: another program's block (`M98 P… Q…`) and a turning cycle read with a milling profile. A number that the run put on more than one block of a program (a skipped line, or the lines above the start text, kept it) is a warning with a row on each block.

**Other open documents (P4d).** After a run that wrote, the references of other open documents of the same profile that point into the renumbered programs are listed in Results, and *Update References in Other Documents* writes the provable ones, each document as one undo step, all or nothing; a file that is not open is never read. Update finds the references again before it writes (changed rows: the fresh list is shown and nothing is written; the renumbered document changed: nothing is written and the status bar advises undoing the changes or the renumber); any later renumber that writes replaces the list, with a warning and a Results row when references of the earlier list were never updated (owner C); the command is enabled only while some row is marked to update. Kinds of row: update, gone, duplicate, lands, kept (reference never rewritten), several callers. Not covered, on purpose: a caller without a name (nameless main program), and a program that two open documents both hold (nothing is listed for it).

## Cleanup

### Insert spaces between words
`P1 · M · Core`

**Status:** shipped in Phase 1; nothing to do on Klartext.

`N10G1X10.Y-5.F500` → `N10 G1 X10. Y-5. F500`. Existing spaces are kept. Uses the tokenizer, so these stay intact: comments, strings, variable expressions (`#100=[#1+2]`, `R1=R2*2`), multi-letter keywords (`GOTO`, `IF`, `TOOL CALL`, `CYCLE81(...)`), comma-prefixed words (`,R1.`, `,C0.5`), and signs of numbers. Optionally apply this on open, as a display-independent command that marks the document modified.

### Remove spaces
`P1 · S · Core`

**Status:** shipped in Phase 1.

Removes spaces and tabs between words to make the code compact. It never changes comments or strings. It is not offered for profiles where spaces separate words (Klartext) or whose names and keywords need them (Sinumerik), and never removes the space that keywords need (`GOTOF LABEL`).

### Remove empty lines
`P1 · S · Core`

**Status:** shipped in Phase 1.

Removes empty and whitespace-only lines. For Klartext, offer to renumber afterwards.

### Remove comments
`P1 · S · Core`

**Status:** shipped in Phase 1; see [Remove Comments…](../user/transformations.md#remove-comments) for the options it has.

Removes comments according to the profile's comment syntax (`( )` for Fanuc, `;` to end of line for Klartext and Sinumerik). Options:

- Drop lines that become empty (default on).
- Keep the program-name comment on the program-number line (`O1001 (BRACKET)`), which the control shows in its directory.
- Keep comments in the first N lines (header).
- Klartext: keep or remove section headings (`* - ...`). A comment before a trailing `~` must leave the `~` in place.

### Convert case
`P1 · S · Monaco + Core`

**Status:** shipped in Phase 1; since M13 it asks before it writes lower case for a dialect whose controls expect upper case. Since bug-fix round 1 it keeps every program name and number as written (`<name>`, `O1234`, `:1234`, file headers, the target of an Okuma `CALL`), because the control may tell upper from lower case in them; the results panel says how many it left.

Uppercase or lowercase for the selection or the whole file. Monaco's actions cover the selection. The core version adds "exclude comments and strings", which is the default for uppercase.

### Insert and remove block skip
`P2 · S · Core`

**Status:** shipped in M10 (WP10.1), with levels where the control has them.

Adds the skip mark (usually `/`) to the selected lines, or removes it. The position before or after the block number comes from the profile. A line that already has a skip mark is not marked twice. Removal only touches the mark at the start of the block, never a `/` used as division (`#1=#2/2`, `R1=R2/2`). Numbered skip levels (`/1` to `/9`) are kept when removing marks of another level.

### Character cleanup
`P2 · S · Script`

**Status:** cut: the reporting part (characters the control cannot take, control characters, line length) is in the program checks; transliteration tables were not built.

Makes the file safe for the control, with a report of each change:

- Remove NUL and other control characters.
- Convert tabs to spaces.
- Transliterate non-ASCII characters in comments (`ä` → `ae`, `ø` → `D`, `°` → `DEG`) using a replaceable mapping table, or report them only.
- Optional whitelist of allowed characters from the profile. Anything else is reported with its line.
- Optional maximum line length check (some controls limit the characters per block).

## Rule-based text edits

The three sections below are the first idea, from 2026-09-19. The proposal to build is the note [5i-01](#note-5i-01) at the end of this part.

### Insert text by rule
`P2 · M · Script`

**Status:** deferred (backlog).

Inserts a given text into lines selected by a plain-text or regex match. Position: start of line, after the block number, end of line (before a trailing comment, as an option), before the match, after the match, replacing the match, or as a new line above or below the matching line. Typical uses: add `M8` after every tool call, add a safety line after each tool change, or put a marker comment before every `M1`. New lines get block numbers if the profile uses automatic numbering. For Klartext, the script renumbers afterwards.

### Remove text by rule
`P2 · S · Script`

**Status:** deferred (backlog).

Removes a plain or regex match, or the whole matching line, for example an M-code the machine does not support. It overlaps with regex replace but is a guided one-step action that reports its count.

### Batch replace from a mapping file
`P2 · S · Script`

**Status:** deferred (backlog).

Reads a text file with one `search<delimiter>replacement` pair per line. The delimiter can be tab, `;` or `,`. All pairs are applied **simultaneously** in a single pass, so `T1→T10` and `T10→T100` do not chain. Options: case-insensitive, whole-address matching (`T1` does not hit `T10`), regex pairs. It reports the count per pair. Typical use: remap tool numbers or work offsets for another machine.

<a id="note-5i-01"></a>

### 5i-01 Insert text by rule, remove text by rule, batch replace from a mapping file

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** Three commands on the NC tab. Each works on the selection, or on the whole program, as one undo step or into a new document. The search field reads the same as in [Find All](../user/README.md#searching): an NC word such as `M6` (which also finds `M06`), plain text, or a regular expression.

- **Insert by Rule:** a text, a search, and a place: behind the block number, at the end of the code (before a comment), before or after the match, or a new line above or below. "Replace the match" is not offered: Replace All does that.
- **Remove by Rule:** removes the match, or the whole line that holds it.
- **Replace from a File:** a text file with one `search` and `replacement` pair per line, split by a tab, `;` or `,`. All pairs are applied in one pass, so `T1→T10` and `T10→T100` do not chain.

Insert `M8` as a new line below `M6`:

```
N20 T5 M6            N20 T5 M6
N30 G0 X0 Y0         N25 M8
                     N30 G0 X0 Y0
```

The status bar gives the count, for Replace from a File per pair.

**What it refuses or leaves alone.** It reads words with the tokenizer and the code entries. It does not use positions, so it also works on dialects whose positions are not read (Fagor, Heidenhain DIN/ISO).

- Comments and strings stay, unless **Also in comments** is ticked (text searches only, as today).
- Lines of a data entry (Fanuc `G10 L52` to `G11`) are skipped: *Line 14: data entry, left as it is.*
- A new line never goes inside a block that continues (Klartext `~`, Okuma `$`); it goes above the first or below the last line of that block. Nothing goes before the opening `%` or behind the program end.
- Inserting a G or M code into a block that already has a code of the same group (from the code entries) skips the line: *Line 40: the block already has M9. Nothing inserted.* A code without an entry is inserted, and the line is listed.
- Removing a whole line that a jump or a call points at (`GOTO`, `M99 P`, a cycle range) is refused for that line. Removing one line of a continued block is refused.
- New block numbers only when the program is numbered: a free number between the neighbours, as auto-numbering picks it. No free number: the line gets none, and is listed. On Klartext the new blocks and all blocks below are renumbered in the same undo step. Heidenhain DIN/ISO: a new line gets the closing `*` when its neighbours have it.
- The mapping file is refused as a whole, with the line number, when a line has no delimiter or more than one, or when two pairs search the same thing (`T1` and `T01` are the same). Two text pairs that overlap in one program line: the line is left and listed.
- After a pair that changes a `T` word, a warning: *Tool numbers changed. H, D and tool offsets were not changed.*
- A locked document, a selection across channels and the dialect checks of Cleanup refuse here too. Commands that add or drop lines are not offered in the channel view, as Insert File.

**What it builds on and what it changes.**

- `parseQuery`, `findInLines`, `replaceInLines` in `core/search/index.ts`; the regex guard in `core/search/guard.ts`; `searchFields` in `core/search/replace.ts`.
- Three `TransformDef`s in `core/transforms`, run by `app/transforms.ts` (scope, lock check, undo step, Results list of skipped lines). No crate command. Their ids join `GUARDED_TRANSFORMS` in `core/profiles/contradiction.ts`.
- Block numbers: `decideAutoNumber` (`core/nc/autoNumber.ts`) and `consecutiveRenumbering` (`core/nc/blockNumbering.ts`). Data entry: `core/nc/dataEntry.ts`. Jump targets: `core/transforms/references.ts`.
- A new contribution in `contrib/`. It reads the mapping file as Insert File reads a file, and hands the pairs to the transform as an option (a `file` field in `core/forms/types.ts`).
- `replaceInLines` today replaces every hit. It needs a way to apply several queries to one line at once, and to leave named lines out.

**Steps.**

1. Replace from a File: parse and check the file, one pass, counts, data-entry skip, tests with chained and doubled pairs. S.
2. Remove by Rule, with the refusals for referenced and continued blocks. S.
3. Insert by Rule, places inside a line, with the same-group check. S.
4. Insert new lines: block numbers for each numbering mode, continued blocks, program head and end, tests for every dialect. M.

**What it waits for.** Can start now. The dialects lane changes how some programs are tokenized; these commands take that as it comes.

**Decisions for the owner.**

1. When tool numbers are remapped, should gEdit also offer to change `H` and `D`? Proposed: no, warn only. The other answer means gEdit must know which offset belongs to which tool, and a program does not always say.
2. Should Replace from a File accept regular expressions in the file? Proposed: no in the first version, words and plain text only. The other answer is more powerful, but a wrong expression in a file is hard to see.

**Recommendation.** Build it, size M together. Replace All cannot put a line under each tool change or remap several tools at once.

## Value changes

### Scale feed rates
`P1 · M · Script`

**Status:** shipped in Phase 1 (`scale_feed.py`); lathe-aware since M6; since bug-fix round 1 the `F` of a function (Klartext `M128 F`, `M140 … F`, `PLANE … F`, cycle 19) is left as written and reported, and the tool list does not count it as a feed.

Multiplies feed values by a percentage. Options: percentage, decimals (or keep original), minimum and maximum clamp, and "only change values above X" / "only below Y". Scope and output target come from the [framework](#transform-framework).

Edge cases:

- Leave rapid alone: Klartext `FMAX` and `FAUTO` are not numeric feeds.
- Feed modes: per-minute (G94) is scaled. Per-revolution (G95) and inverse-time (G93) are skipped by default and listed, with a separate option to scale them too. The modal interpreter tells which mode is active.
- Tapping and threading: in rigid tapping (G84/G74) and thread cutting (G32/G76/G33), the feed is tied to the pitch and spindle speed. Never scale it. Report these blocks. Which codes are tapping or threading comes from the code database (`pitchFeed` flag, [code-assistant.md](code-assistant.md#code-database-format)), not from fixed numbers: Okuma `G71` is a thread cycle, Fanuc lathe `G71` is roughing.
- Variables and expressions (`F#101`, `F=R5`, `FQ5`) are skipped and reported.
- Feeds inside cycle definitions (Klartext cycle Q parameters, Sinumerik cycle arguments) are listed and left unchanged in the first version.

### Scale spindle speeds
`P1 · S · Script`

**Status:** shipped in Phase 1 (`scale_speed.py`); lathe-aware since M6; since bug-fix round 1 it scales the Klartext cutting speed `VC:` under the constant-surface-speed choice, like `SVC=`.

Same options as feed scaling, with speeds written as integers by default.

Edge cases:

- Under constant surface speed (G96), `S` is a surface speed, and `G50 S`/`G92 S` is a speed limit. These are skipped by default, with separate options to scale them.
- Tapping blocks: warn, because scaling S without F breaks the pitch relation.
- Klartext: `S` is in the `TOOL CALL` line.
- Variables are skipped and reported.

### Arithmetic on address values
`P2 · M · Script`

**Status:** shipped in M10 (WP10.4), on the Python interpreter, with a refusal for every cycle it cannot judge. Since bug-fix round 1 it leaves the absolute points of a Klartext FK contour (`P1X`…`P3Z`, `CCX`, `CCY`) as written and lists them with a warning (moving them is on the backlog), and on the Fanuc lathe `G69` (turret mirror) no longer ends a coordinate rotation (`G68.1`/`G69.1`).

Adds, subtracts, multiplies or divides the values of selected addresses (checkboxes for X Y Z I J K A B C R F S, plus free text for other names). Options: clamp to a minimum and maximum, number format, and case handling of addresses. Typical uses: shift Z after a stock change, flip a sign, or convert a value scale.

Edge cases:

- Only literal numbers change, never comments, variable numbers (`#101`) or expressions.
- `G`, `M`, `N`, `O` and `T` are excluded by default.
- Adding an offset only makes sense in absolute mode. Incremental blocks (G91, or the Klartext `I` prefix such as `IX+10`) are skipped and reported, because shifting them would add the offset twice.
- Arc-centre words are incremental on most ISO controls, so shifting them would be wrong. They are unchecked by default when adding, and included when multiplying.
- Canned cycles: when shifting Z, the R plane usually needs the same shift. The form hints at this.

## Geometry transforms

**Status of the section:** built in Phase 4 (P4a; on `p4a/intB`, in review as of 2026-10-15) as three bundled scripts, `translate.py`, `rotate.py` and `mirror.py`, on the path tracker `_nc_path.py` and the transform rules `_nc_geom.py`. The user guide is [Scripts](../user/scripts.md#translate). The plan is [phase-4-implementation.md](phase-4-implementation.md#p4a-move-the-path) (AD-41 to AD-44). Where this note and the guide differ, the guide is right.

All three use the modal interpreter and share these options:

- ~~Arc-centre convention: auto (from profile), relative to arc start (default for ISO), or absolute.~~ **Dropped** (AD-43): the convention is a fact of the control (the profile's `arcCenterMode`, with `AC()` and `IC()` per word), not a choice per run.
- ~~Distance mode (absolute or incremental) to assume at the start, for files whose header does not set it.~~ **Dropped** (AD-43): the mode comes from the program or from the machine's power-on mode; a mode that is only assumed refuses the run (`distance-assumed`).
- Write every axis on every motion block after the transform, because axes that were omitted as modal may now change. **Built for rotate**, which writes `X` and `Y` on every block that moves in both; the axis mirrors write only the words that were there.
- Number format and output target from the framework. **Built:** each word is written back in its own form; the output replaces the text as one undo step.
- **Added:** a run is all or nothing. One block gEdit cannot judge refuses the whole run, nothing is written, and every refused block is listed (AD-41).

Common edge cases:

- Machine-coordinate moves (G53) and reference-point returns (G28/G30) are never transformed. They are reported.
- Radius-programmed arcs (`R`) keep their radius. Only the end points change.
- Only the XY plane (G17) is supported for rotate and mirror at first. Other planes are reported and left unchanged. **As built:** a plane other than XY refuses the run (`plane`); the one exception is the lathe Z mirror, which works in the ZX plane (`G18`).
- Klartext: `CC` is an absolute pole and is transformed like a point. Polar moves (`LP`, `CP`) change their angle. Incremental words are kept. **As built:** incremental words are kept under translate only; rotate and mirror turn or flip incremental moves, arc vectors and `IPA`, because an incremental move is a vector.
- Canned cycle positions (the XY words after a cycle call) are transformed. The R plane and depth are left unchanged unless Z is shifted.

### Translate coordinates
`P3 · M · Script`

**Status:** built in P4a (`translate.py`), in review; every built-in profile. On a lathe, `X` is shifted as the machine reads it (diameter or radius, per word under Sinumerik `DIAMON`/`DIAMOF`). Exact; a shift a word cannot hold refuses the run.

Shifts the path by dX, dY, dZ. Only absolute coordinates change. Incremental moves stay as they are. Absolute arc centres shift with the path.

### Rotate coordinates
`P3 · L · Script`

**Status:** built in P4a (`rotate.py`), in review; milling programs in the XY plane. Exact for multiples of 90 degrees; other angles round and every arc is checked (0.002 mm, 0.0001 in). A lathe program is refused.

Rotates the path in the XY plane around a given point by an angle. Arc-centre vectors rotate with the path, and arc direction does not change. X and Y are written on every move after rotation.

### Mirror coordinates
`P3 · L · Script`

**Status:** built in P4a (`mirror.py`), in review; X, Y and a line at an angle on a mill, and on a lathe a Z mirror for the counter spindle (Q4-2). One warning says climb milling became conventional milling; the path is not reversed. A lathe X mirror, and threads, roughing and turning cycles under the Z mirror, are refused.

Mirrors the path about an axis through a point at an angle (X or Y axis as presets). Mirroring swaps `G2`↔`G3` and `G41`↔`G42` (Klartext: `DR+`↔`DR-`, `RL`↔`RR`). This turns climb milling into conventional milling. Reversing the path direction to restore it is hard and is only offered for simple contours (lines and arcs without cycles) in a later version.

### Expand drilling cycles
`P3 · M · Script`

**Status:** not built (Phase 4).

Replaces standard canned drilling cycles (G73, G81–G89, cancelled by G80) with explicit rapid and feed moves. It respects the return plane (G98/G99), R plane, peck depth, dwell, modal repetition at the following XY positions, and absolute or incremental Z. Uses: controls without a certain cycle, checking what a cycle really does, and as input for the statistics. It only runs where the code database marks these codes as drilling cycles; on Okuma OSP, `G80`–`G88` are contour roughing calls. Machine-builder-specific and conversational cycles are out of scope.

## Program structure

### Split program by tool
`P2 · M · Script`

**Status:** not built; proposed in the note [5i-04](#note-5i-04). Selecting a tool segment is built (M10, `Cmd/Ctrl+F7`).

Writes one new document per tool segment, or extracts or deletes the segment at the cursor. Each output gets the program header (everything before the first tool call, with configurable detection) and a proper program end (`M30`, `%`, or `END PGM` with a matching name). It offers to renumber each output.

### Join programs
`P2 · S · Script`

**Status:** not built; proposed in the note [5i-04](#note-5i-04).

Combines several open documents in the chosen order into one program. It removes the intermediate end markers and headers (keeping the first header and the last end) and then renumbers. This complements [append file](editor-core.md#insert-file-and-append-file) for the simple case.

## Commands over several documents

<a id="note-5i-04"></a>

### 5i-04 Commands over several documents

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** Three commands on the Tools tab, beside Tool List. They read open documents, never write into them, and answer in Results or in new untitled tabs.

**Combined Tool List** (several documents in, one table out). You tick the documents; with one file for each channel, the open files of the set are ticked already. One row per tool, with the programs that use it. The finding it is made for:

| Tool | Description | Programs | First call |
|---|---|---|---|
| T5 | DRILL 8 | PART1 | 210 |
| T5 | END MILL 10 | PART2 | 96 |

*T5 is described differently in PART1 and PART2. Check the magazine.* Tools are compared only between documents of the same machine (without a machine: the same dialect).

**Split by Tool** (one in, several out). You tick the tool calls and choose one document for each, or one document with all ticked calls. From this program

```
O1000 (PLATE)
G21 G17 G40 G49 G80 G90
T1 M6 (FACE MILL)
G54 G0 X0. Y0. S2000 M3
...
G91 G28 Z0.
T2 M6 (DRILL 8)
G90 G0 X20. Y15. S3200 M3
G43 H2 Z50.
...
M30
```

tool 2 becomes

```
O1002 (PLATE)
G21 G17 G40 G49 G80 G90
G54
T2 M6 (DRILL 8)
G90 G0 X20. Y15. S3200 M3
G43 H2 Z50.
...
M30
```

`G54` was written under T1, so gEdit adds it and says so. `G91` was in force too, but T2 writes `G90` before its first move.

**Join Programs** (several in, one out). You tick the documents and give the order. The result has one head and one end.

**What it refuses or leaves alone.**

*What a tool takes from the lines above it* decides whether a split program is safe. A new program is the head (everything above the first tool call), the blocks of the tool with the comment lines directly above its call, the program end, and everything behind the end (subprograms, labels). What the head sets is in force. What the **tools in between** have set is missing. Where the tool sets a state itself before it first uses it, nothing is needed. Where not:

| Set under another tool | gEdit |
|---|---|
| Absolute or incremental, plane, units, feed per minute or per turn, diameter or radius, return level, work offset with its number | **writes** the code above the tool call |
| The tool of a change without `T` (`T2` earlier, then `M6` alone) | **writes** the `T` |
| A position: an axis the tool cuts with but does not position first; a rotary axis another tool moved and this one does not position | **refuses** |
| Spindle start, `S`, `F`, length offset | **refuses** |
| Still on at the call: cutter compensation, a cycle or modal call, a tilted plane, rotation, mirror, scale, a zero shift (`G52`, `G92`, `TRANS`), tool centre point control | **refuses** |
| A variable or Q parameter; a jump from one tool into another; a wait for another channel | **refuses** |
| Coolant, clamps, path and tolerance modes (`G64`, `CYCL DEF 32`); a code gEdit does not know; a variable set nowhere in the file; a tilt, compensation or cycle still on at the end of the tool | **lists** it, with the line |

The rule behind the table: gEdit writes only a code that selects a mode. It never writes a word that moves an axis, starts a spindle or gives a cutting value. A refusal names the remedy:

- *T3: the spindle is started above the tool call (line 40, M3). Move that block below the call and split again.*
- *T4: no Y is written before the first cut (line 311). It would come from T3 (line 250).*

Then gEdit reads the finished program from its first line, beside the original. Where a block would work with something else than in the original, or gEdit does not know, that program is not made (with one document for all: nothing is). Every run also says: *Each program starts from where the machine stands, as the original does for its first tool.*

Refused as a whole: a tool call inside a subprogram, two main programs in one file, no program end, several channels in one file (*Split into Channel Documents first*), a Sinumerik program that switches to ISO. Split and Join refuse Heidenhain DIN/ISO and Fagor, whose positions are not read; the other eleven dialects have them. The combined list is for all thirteen.

*Names.* The form asks for the first program number: a Fanuc 0i-F does not store the same number twice (alarm 73, B-64605EN, p. 625). Klartext gets the new name in `BEGIN PGM` and `END PGM`, and new block numbers. In other dialects the block numbers stay, so jumps stay right.

*Join refuses* different dialects, machines or units, and:

- a state the first program leaves on and the second uses without setting it: *PART1 ends with G91, and PART2 moves in line 8 before it writes G90.* What a program end clears depends on the control and its parameters (iTNC 530: MP 7300, 340490-05, p. 364), and Join takes that end away;
- a subprogram, or a jump target, that exists in both. A TNC 640 allows each label once (340590-05, p. 280);
- a variable the first program sets and the second reads without setting it.

It lists a tool number with two descriptions, spindle or coolant left on at the seam, and a second `BLK FORM`, which it leaves out.

*All three* stop when a document was edited meanwhile: *PART2 changed while the command ran. Run it again.* A channel file that is not open is named, not read. At most 50 new documents. A user's own script still gets one document and gives back one.

**What it builds on and what it changes.**

- **Combined list:** the crate's `tool_list`, run once for each document with that document's context; the rows are put together in TypeScript. No change in the crate.
- **A service** `app/severalDocuments.ts`: the form (tick boxes exist, field type `address-list`; an order for Join does not), the versions, and the new tabs with proposed names, as Split into Channel Documents makes them (`contrib/channels.ts`).
- **Contract, built-in commands only:** a result `documents: [{ name, text }]` with its own decision in `core/scripting/apply.ts`; for Join, the other texts in the context.
- **Crate:** a new module that answers "what does this block use, and which line set it". `modal.rs` knows codes, feed, speed and tool; `walker.rs` positions, rotary axes and work offsets; `ways.rs` and `in_force.rs` jumps, calls and skipped blocks. New is the reading of variables. A tool starts where the Tool List says; a test holds that equal to the program map.

**Steps.**

1. The service and Combined Tool List. S.
2. **What Each Tool Takes from Above:** a report with the findings of the table; it writes nothing. Tests: a program for each row and dialect, with skipped blocks and jumps. L.
3. Split by Tool, with the second reading. Test: every golden program split and compared with the original block by block. M.
4. Join Programs. M.

**What it waits for.** Step 1 can start now. Step 2 waits for the pos and feeds lanes, which change what gEdit knows about positions, feed and speed in force. Steps 3 and 4 need step 2.

**Decisions for the owner.**

1. May gEdit write a spindle start (`S1500 M3`) that stands above the tool call? Proposed: **no**, refuse and name the block to move. Yes would split more lathe programs, but gEdit would start a spindle where nobody wrote it.
2. Is Join wanted? Proposed: **last, after Split has run on your programs**. Without it, Append File stays, which joins the text and does not look at what is in force.

**Recommendation.** Build steps 1 to 3 in this order, then decide on Join. The report of step 2 is useful alone (to start again at a tool after a broken insert), and it shows on real programs whether the table is right before gEdit writes one.

## Reports and checks

Scripts that do not change the document. They return a table or a list of findings with line numbers, shown in the results panel. Click a row to jump.

### Tool list
`P1 · S · Script`

**Status:** shipped in Phase 1 (`tool_list.py`); per channel since M12.

Lists the tools in order of first use: number, description, line of the first call, number of calls, and optionally the feed and speed range used. Rules come from the profile's tool section:

- Tool trigger from the profile's `toolCall` rule: `T` with `M6`, any `T` word on turret lathes, `TOOL CALL` with a number or name, or a custom regex.
- Description: the nearest comment above or below the call, or a trailing comment. A filter regex skips decorative banner lines.
- Up to two extra fields extracted by regex from the call line (for example a radius or length word).
- Normalization: collapse lathe offset digits (`T0101` → tool 1), drop leading zeros, list each tool once.

Output: a table in the panel, or text/CSV in a new document for setup sheets. A printed sheet is proposed in [5i-06](program-views.md#note-5i-06).

### Combined tool list
`P2 · S · Script`

**Status:** not built; proposed in the note [5i-04](#note-5i-04).

The same for several open documents: one list of all tools, with the programs that use each. Needs the multi-document script input ([scripting.md](scripting.md#script-context)).

### Extents
`P2 · M · Script`

**Status:** shipped in M10 (WP10.2).

Minimum and maximum X, Y, Z (and rotary axes if present), per tool and overall. Arc extremes are included, not only end points. Incremental moves are resolved from a known start. Of a canned cycle, the axis words of its block count (the depth of a Fanuc `G81 Z-10.`); the `R` plane and the return level (`G98`/`G99`) are not computed, and a depth that is a parameter of the cycle (Klartext, Sinumerik) is reported as not resolved ([the user guide](../user/scripts.md#extents)). Work-offset changes start a new group, and G53 moves are listed separately. This is a quick check for wrong Z depths or stray coordinates without a backplot.

### Statistics and time estimate
`P3 · M · Script`

**Status:** not built (Phase 4).

Feed path length, rapid path length and estimated time per tool and overall, using an assumed rapid rate and tool change time (script parameters, defaults from the profile). Per-revolution feeds use the active spindle speed. Canned cycles are expanded internally. Output as a table, or CSV in a new document.

### Program checks
`P2 · M · Script`

**Status:** shipped in M10 (WP10.3) with 31 checks, 35 today, each data-driven.

One script with selectable checks that returns findings with severity:

- Feed move (G1–G3 or a cycle) while the spindle is stopped: after `M5`, or after a tool change without `M3`/`M4`.
- Program stops and optional stops (`M0`, `M1`) listed, so their positions can be reviewed.
- Program frame: missing or duplicated start/end markers, code after the end marker.
- Tool call without a following spindle start, or without length compensation where the profile expects it.
- Coordinate words without a decimal point where the profile says the point is significant.
- Lowercase addresses outside comments. Unclosed comments.
- Optional: axis values outside given travel limits (script parameters). Only meaningful in machine coordinates, so it stays a simple optional check.

Showing the same findings as editor markers while typing is proposed in the note [5i-08](#note-5i-08).

<a id="note-5i-08"></a>

### 5i-08 Live lint: findings of Check Program in the editor

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** While you edit, gEdit runs [Check Program](../user/scripts.md#program-checks) in the background and draws a wavy line under each block with a finding, red for an error and yellow for a warning. The scroll bar marks the same places. Hover shows the text of Check Program. The switch is **Live Checks** on the View tab (setting `assist.liveChecks`, beside Motion Colors).

A new item in the status bar says whether the wavy lines count:

| Status bar | Means |
|---|---|
| `Checks: 1 error, 2 warnings` | The text on the screen was checked |
| `Checks: no findings` | It was checked, and the live checks found nothing |
| `Checks: checking…` | The text changed; the lines are from the text before |
| `Checks: not checked (42,310 lines)` | Too long for a run while typing; no wavy lines |
| `Checks: not checked` | The run was refused or failed; hover gives the reason |

A click on the item runs the full Check Program. Live findings never go into Results.

Example: you delete `S1200 M3`, and after a short pause the first cut gets a yellow line:

```
N200 T5 M6 (DRILL 8)
N210 G54 G90 G0 X20. Y15.
N220 G43 H5 Z5.
N230 G1 Z-12. F180.        <- Spindle after tool change
```

**What it refuses or leaves alone.**

- It changes no text. It has no rules of its own: what Check Program does not see (it does not follow jumps), Live Checks does not see. So the item says "no findings", never "OK".
- **Left out while typing:** everything of severity *info* (Stop, Machine reading, Lower case), and Program frame, because a program being written has no end yet. The tooltip of the item names them. All other checks run, Jump target too: a missing target counts when you have just deleted the block.
- **Old lines are never shown as new.** The marks move with the text, but one deleted `M3` changes the findings of the blocks below. Until the new result is there, the item says "checking". The marks go at once when the program is too long, the run fails, or the profile or machine changes.
- **More than 20,000 lines:** no run while typing. This is the limit of the Backplot, not a measured one: nobody has timed Check Program on long programs (5e-01).
- **More than 1,000 findings:** the first 1,000 are drawn, and the item says so.

It works for all thirteen dialects, because Check Program does. Where positions are not read (Heidenhain DIN/ISO and Fagor), the Travel check is left out, as in Check Program.

**What it builds on and what it changes.**

- **The rules:** `program_checks::run` in the crate, unchanged. Its rows already carry `line`, `severity`, `message` and `checkId`; the checks left out are switched off by `params`, as with the tick boxes.
- **A Tauri command** `program_checks_live`, made like `backplot_compute` (`src-tauri/src/backplot.rs`), on a blocking thread. It cannot go through the script service: `app/scripts.ts` allows one run at a time, so a background run would answer "busy" to your Tool List.
- **A service** `app/liveChecks.ts` with the rules of `app/backplot.ts`: a pause after the last key, one run at a time, a result kept only for the version it was asked for, nothing listened to while it is off. It covers the active document.
- **The drawing** in `monaco/liveChecks.ts` with `setModelMarkers`. gEdit uses Monaco's markers nowhere yet; hover and the marks in the scroll bar come with them.
- **Columns:** a finding has a line and no column, so the whole block is underlined, without its indent. The word alone (step 3) needs `column` and `endColumn` in `Row`. They are written only when the context asks, or every recorded result of Check Program would change.
- Each run reads the whole program: what is in force comes from the lines above, so checking only the changed part is not possible.

**Steps.**

1. Time `program_checks` with the live choice of checks on 1,000, 20,000 and 300,000 lines, and set the limit from the numbers. S.
2. The command, the service, the markers, the status item, the setting. Tests: an edit during a run drops the result; over the limit no marks and the item says so; a refusal clears the marks; the live findings equal those of Check Program with the same boxes ticked. M.
3. The word instead of the block, for the checks that know it (Digits, Words in a block, Tool word, Brackets, Characters, Spindle speed limit). M.

**What it waits for.** Step 1 can start now and is a part of 5e-01. Step 2 waits for the checks lane: it changes `program_checks.rs`, and a wrong finding, one row in a table today, would stand under a block all day.

**Decisions for the owner.**

1. On or off for a new user? Proposed: **off** in the first version, and on after you have worked with it on real programs. On from the start would show every false finding to everybody at once.

**Recommendation.** Build steps 1 and 2; step 3 only if the underlined block is too coarse in use. The rules exist, so the work is timing and honest status, and a stopped spindle is seen when the line is deleted, not at the end.

## Features proposed to close, with a small form

<a id="note-5i-09"></a>

### 5i-09 Tool radius offset applied to the path

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** The item asked for a command that takes a contour under `G41` or `G42` and writes the path of the tool centre for a given radius. **This note says: do not build that.** A small report stays, which changes nothing. **Compensated Contours**, in the Built-in Commands group of the Tools tab, answers one question: which radius in the offset table is certainly too large for this program?

```
N150 G1 G41 X10. Y0. D4 F400
N155 X46.
N160 G3 X50. Y4. R4.
N165 G1 Y30.
N170 G3 X44. Y36. R6.
N175 G1 X30.
N180 G40 Y18.
```

It gives one row for each stretch from `G41`/`G42` (Klartext `RL`/`RR`) to its end. A click goes to the smallest arc.

| From line | To line | Tool | Side | Radius at most | At line | Not checked |
|---|---|---|---|---|---|---|
| 21 | 27 | T4 | left | 4 | 23 | 0 |

An inside arc has its centre on the side of the tool: `G41` with `G3`, `G42` with `G2`. A radius larger than the arc cannot follow it, and the control stops with an alarm (Fanuc 16i/18i-MB, B-63534EN, pages 356-357; iTNC 530 error messages, error 402, page 98).

**Why not the offset path itself:**

- **The radius is not in the program.** It is in the table of the control. Klartext also adds the oversize of the `TOOL CALL` and of the table (TNC 620 Klartext manual, page 177).
- **Each control makes another path.** On an outside corner a TNC runs an arc (TNC 620, page 179); a Sinumerik runs an arc or to the intersection, as `G450` or `G451` says (840D sl NC programming manual, page 270). The moves in and out, and how far the control looks ahead, are settings too (`MD20240`, page 288).
- **The operator loses the correction.** With the centre path written out and `G41` gone, the wear value no longer corrects the size. A CAM system writes the centre path when it is wanted.

Drawing the offset path in the Backplot has the same faults.

**What it refuses or leaves alone.** The report never says that a tool fits. The message is: *The radius in the offset table must not be larger than the value shown. A smaller radius can still be too large: slots, short steps and the moves in and out are not checked.* What it could wrongly pass, and the guide says so:

- a slot or a step made only of straight lines (step 2 finds some);
- a contour in a subprogram that runs under the `G41` of its caller, because calls are not followed. The call itself counts under **Not checked**;
- a program that already holds the path of the tool centre, with only the wear in the table. The value then limits the wear, not the tool. The program does not say which kind it is;
- a table with negative values, which exchange the sides (Fanuc 0i-D, B-64304EN-2, page 129), or with diameters (Haas setting 40, VF manual 96-0107, page 181).

The path tracker gives the arcs. An arc it does not know (a variable, `CT`, `FK`, `APPR`) counts under **Not checked**, with the line and the reason. So does a corner rounding (`RND`, `,R`), 3D compensation (`G41.2`), and every arc under a rotation, scaling, mirror or tilted plane: the code data does not say which of these change a radius. Without a stretch: *No contour under radius compensation found.*

It is offered for Fanuc, Haas, Mazak, Brother, Okuma machining centre, Sinumerik milling and Klartext. Heidenhain DIN/ISO and Fagor refuse, as for every position command. The four lathe dialects are left out: an insert has a nose and a tip direction, and the program does not hold them.

**What it builds on and what it changes.** `PathWalker` (`walker.rs`) gives a `Step` for each line, `Step.arc` (`path.rs`) the centre, direction and plane, `comp_side_of` (`modal.rs`) the side. New: a module `comp_contours.rs` with its `.header`, an entry in `COMMANDS` (`commands.rs`) and in `POSITION_COMMANDS` (`positionsUnread.ts`). No data contract changes. One correction comes first: the five `DEP` entries in `heidenhain.json` say in their text that they cancel the compensation, but their `sets` do not, so gEdit keeps it on.

**Steps.**

1. The report, with fixtures for the seven dialects, the `DEP` correction and the guide. M.
2. A straight line between two inside corners. With the length L and the turns a and b at its ends, the radius is at most L / (tan(a/2) + tan(b/2)); the end of a 10 mm slot gives 5. Only where both neighbours are straight lines. S.

**What it waits for.** The lanes pos and dialects, which change the path tracker and the code data. No other feature needs it.

**Decisions for the owner.**

1. Is the offset path closed and moved to Not planned? Proposed: yes. The other answer means a copy of the offset rules of every control, and a changed program that is right for one radius only.
2. Is the report worth a twelfth built-in command? Proposed: yes, step 1 first. If you never have to know whether a larger cutter still goes into a finished program, close the whole item.

**Recommendation.** Close the offset path and build the small report. It claims only what the program proves, and it needs no value from the user. It is not urgent.

<a id="note-5i-10"></a>

### 5i-10 Conversion between Klartext and ISO, and between ISO controls

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** The item asked for the program of one control to come out as the program of another. **This note says: do not build that, in any direction.** The moves can be translated; most of what stands around them cannot, and part of it looks the same and means something else. The proper way is to post again from the CAM system.

| | Klartext and ISO | ISO and ISO |
|---|---|---|
| **One to one** | `L` and `G1`; `CC` with `C`, and `G2`/`G3` with `I J`; `CR`, and `G2`/`G3` with `R` (negative above 180° on both); `RL` and `G41` as the side; comments | `G1`, `G2`, `G3` with `I J` as distances; `G17` to `G19`, `G90` and `G91` on mills |
| **Not one to one** | `FMAX` holds for one block, `G0` until the next `G1`; on `G0` each axis may run alone (Fanuc 0i-D, parameter 1401 LRP, B-64303EN-1, page 524); tool call and length; work offset and datum; cycles; `CT`, `RND`, `APPR`, `FK`; `Q` parameters; the feed in inch (tenths of an inch per minute on a TNC, *verify*: the manuals disagree) | Cycles (`G81`, `CYCLE81`); the arc radius (`R`, `CR=`); tool change and length; variables, jumps, subprograms; tilted plane; smoothing |
| **Same spelling, other meaning** | `M98` and `M99`: call and end of a subprogram on Fanuc, contour corners and cycle call on a TNC. `M89`: modal cycle call on a TNC, coolant through the spindle off on a Haas. The start of an arc (`C X+50`) and an axis (`C+45`) | `G54`: work offset, but tool length compensation on an Okuma machining centre. `G71`: millimetres on Sinumerik, holes on an arc on Haas, roughing on a Fanuc lathe. `G98`: return level on a mill, feed per minute on a Fanuc lathe. `X50` without a point: 50 mm or 0.050 mm. `M` codes of the machine builder |

Heidenhain DIN/ISO is a third language, with other meanings for `G28`, `G54` and `G80` ([the list](../user/dialects.md#how-it-is-chosen)). A TNC can call such a program from Klartext by its ending `.I` (TNC 640 Klartext manual, page 287).

One small form can be checked by gEdit itself: **Copy Contour as Klartext** on the Tools tab. It copies selected lines and arcs into a new document. Its use is an old program whose CAM file is gone.

```
N150 G1 G41 X10. Y0. F400
N155 X46.
N160 G3 X50. Y4. R4.
N165 G1 Y30.
```

becomes

```
1 ;CONTOUR ONLY, MM. NOT WRITTEN: G41, F400
2 L X+10 Y+0
3 L X+46
4 CR X+50 Y+4 R+4 DR+
5 L Y+30
```

An arc with `I J` becomes `CC` and `C`. The result is not a program: it has no `BEGIN PGM`, tool, speed, feed or compensation. You paste it into one of your own.

**What it refuses or leaves alone.** All or nothing. The selection holds feed moves in the XY plane: lines, also with Z, and flat arcs. It starts with a line to a written X and Y. Any other block refuses the run and is listed: *Nothing was copied: 2 blocks are more than a line or an arc.* That is a rapid, a cycle, a call, a jump, a skipped block, a variable, a rotary axis, a helix, `RND` or `,R`, `CT`, `FK`, a coordinate frame, machine coordinates, 3D compensation, and an `M`, `S` or `T` word. A point the path tracker does not know, or a number that depends on a machine not chosen, refuses with the tracker's reason.

Feed, compensation and comments are not copied. The first line of the result and a warning name the feeds and the compensation. Before the new document opens, gEdit reads the result as Klartext and compares every end point, centre and direction with the source. One difference, and nothing opens.

What it could still wrongly pass is the use of it. A contour from under `G41`, pasted without `RL`, cuts into the part by the tool radius. The zero point and the depth are the user's.

The source is Fanuc, Haas, Mazak, Brother, Okuma machining centre or Sinumerik milling. The way back (step 2) writes for the same six. Between two of them it is not offered: a plain contour is nearly the same text there. Heidenhain DIN/ISO and Fagor are left out (`syntax.positionsUnread`), and the lathes too.

**What it builds on and what it changes.** `PathTracker` (`path.rs`) gives the points in exact decimals, and `Step.arc` says whether an arc was written by its centre or its radius. New: a module `copy_contour.rs` and its entry in `COMMANDS`. The script contract changes in two places, for built-in commands only: `ScriptContextV2` gets an optional `target` (profile and codes of the other dialect, filled in `context.ts`), and the new document opens in that dialect. Today `scripts.ts` always takes the dialect of the source.

**Steps.**

1. Copy Contour as Klartext, with the reading back, the contract and the guide. M.
2. Copy Contour as G-Code from Klartext, with one field for the target dialect. Every number gets a decimal point, and the radius is `R` or `CR=`. S.

**What it waits for.** The lanes pos and dialects. It can be the last feature of 5i.

**Decisions for the owner.**

1. Is the conversion of whole programs closed and moved to Not planned? Proposed: yes. The other answer means a post-processor for each pair of controls, whose errors show at the machine.
2. Do you have to move contours of old programs, without a CAM file, between a TNC and a G-code machine? Proposed: build step 1 only if yes. If not, close the whole item.

**Recommendation.** Close the conversion of programs. The contour copy is safe, because it is read back, but few people need it: build it only on a yes to question 2, otherwise close the item.

## Backlog

Unscheduled ideas. They are good first contributions as scripts:

- ~~Split multi-channel lathe programs into one document per channel, and check that wait codes match across channels~~ (shipped in M12; see [Channels](../user/channels.md)).
- Chart of axis positions and feed over the program: the note [5i-07](program-views.md#note-5i-07) proposes to close it.
- Apply a tool radius offset to the path: the note [5i-09](#note-5i-09) proposes to close it, and to build a report in its place.
- Convert Klartext ↔ ISO, and ISO ↔ ISO: the note [5i-10](#note-5i-10) proposes to close it. Posting again from the CAM system is the proper way.
- Tool list output through a template for printable setup sheets: the note [5i-06](program-views.md#note-5i-06).
