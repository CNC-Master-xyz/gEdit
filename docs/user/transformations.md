# Transformations

The **NC** tab holds the changes you make to a whole program rather than to one line:
renumbering it, unpacking or packing it, throwing out empty lines or comments, fixing
the case, and marking lines to be skipped. It also selects the lines of one tool. They are
built into the editor, so they work whether or not Python is installed. Feeds, speeds, tool
lists, program checks, extents and arithmetic on address values are done by the built-in
commands on the Tools tab, which need no Python either — see [Scripts](scripts.md).

## In brief

- **Renumber Blocks…** and **Remove Block Numbers** (NC tab) rewrite the jumps, subprogram calls and cycle references whose target block they can prove, and ask before they leave one behind.
- The cleanups: insert or remove spaces, remove empty lines, remove comments (the program name stays), convert case.
- **Insert / Remove Block Skip** marks a selection with the skip mark, at a level where the control has several. **Select Tool Segment** (`Cmd/Ctrl+F7`) selects all the lines of a tool.
- On **Heidenhain DIN/ISO** Renumber keeps the number of the last block, and Remove Block Numbers and Remove Spaces refuse. The commands that change or compute positions refuse too ([details](dialects.md#what-refuses-and-why)).
- On **Fagor** Renumber keeps the colon of a jump target (`N90:`) and follows `$GOTO`, `#ABORT` and `#RPT`; Remove Block Numbers keeps every number that is named. Both refuse a program with a jump to a calculated number and name the line ([details](dialects.md#fagor-block-numbers)). Remove Spaces refuses.
- Each runs on the selection or the whole program, is **one undo step**, and lists in the Results panel every line it refused to touch and why.
- They work without Python.

| On this page | |
|---|---|
| [Four rules that hold for all of them](#four-rules-that-hold-for-all-of-them) | Selection or program, one undo step, what is refused, the dialect check |
| [Numbering](#numbering) | Renumber Blocks, the references it follows, Remove Block Numbers |
| [Cleanup](#cleanup) | Spaces, empty lines, comments, case |
| [Block skip](#block-skip), [Tool segments](#tool-segments) | Skip marks; the lines of one tool |
| [Where the rest is](#where-the-rest-is) | Feeds, checks, find and replace |

## Four rules that hold for all of them

**1. Selection or program.** With text selected, the transformation runs on the selected
lines; with nothing selected, on the whole program. A selection is always extended to
whole lines — half a block is not a block. With several cursors only the main selection
counts, and a selection that ends at the very start of a line does not take that line.

The scope is taken **when you pick the command**, before any options dialog opens. A click
in the dialog can never quietly widen a run to the whole program.

**2. One undo step.** However many lines a run changed, one `Cmd/Ctrl+Z` puts the program
back exactly as it was. Only the lines that actually differ are rewritten, so bookmarks
and folded sections outside the change survive. That holds on a big run too — a thousand
or more changed lines, such as renumbering a long program or removing the comments of a big
CAM file — and on the undo: the bookmarks and folds on lines the run did not change stay
where they are, going forward and coming back.

**3. It tells you what it did, and what it did not do.** The status bar gets a one-line
summary ("Renumbered 412 blocks"). Anything the run refused to touch goes to the
**Results** panel with the line number and the reason; click a row to jump there. A run
with nothing to report clears its own previous report.

When there is something to report, the panel opens by itself. Its heading repeats the
summary and adds what is worth knowing — how many jumps were rewritten, that the numbering
started over. Each row gives the line, a severity and the reason: **Info** for a line left
alone on purpose (a program marker, a skipped prefix, a kept comment, a number kept because
a jump points at it), **Warning** for one to check before the program goes to the machine.
Renumber Blocks and Remove Block Numbers list at most 200 rows and say how many there
were. **Copy CSV** and **Open as text** take the table elsewhere. Closing the program
clears its report.

**4. It asks before it does something you may not want.** A transformation that would
leave a jump pointing at the wrong block or delete its target, renumber only part of a
Klartext program, or write lower case for a dialect whose controls expect upper case, asks first
and lets you say no. Remove Empty Lines and Remove Comments, which can leave gaps in
Klartext's block numbers, say so afterwards and offer to renumber. That offer always
renumbers the whole program; after a run on a selection it says so and clears the
selection first.

**The options are remembered.** Every dialog on this tab opens with the answers you last
gave for that dialect, also after a restart. The first time in each dialect they come from
the dialect.

**A locked program is refused.** On a read-only document every command on this tab stops
before it asks anything, and the status bar says which lock is on and how to lift it.
Unlock on purpose, or work on a copy.

Behind all of this, gEdit reads each line the way the active dialect's control does: it
knows what is a comment, a string, a variable, an expression and a keyword, so a `G1`
inside `(FINISH G1 PASS)` is a comment and stays a comment. Where a rewrite is not provably
safe, the line is left as written and listed in Results rather than changed and hoped for.

---

## Numbering

### Renumber Blocks…

Writes a fresh set of block numbers. The dialog opens with your last answers for the
dialect, so an Okuma program never gets the Fanuc answers. The defaults are the ones of
the first run in a dialect:

| Option | What it does |
|---|---|
| **Start at** | The number the first block gets (default 10) |
| **Increment** | The step between blocks (default 10) |
| **Digits** | Pad with leading zeros to this width; 0 writes the number as short as it is. On a control with a hard limit, at most as many digits as its highest block number (Okuma: 4, Sinumerik: 10) |
| **Maximum** | Leave empty to use the dialect's maximum (99999 on Fanuc); a dialect that sets none has no maximum. On Okuma and Sinumerik it is required and at most the highest block number the control accepts: 9999 on Okuma, 2147483647 on Sinumerik (a whole number there, so real 5-axis posts that number past N3,700,000 still fit) |
| **Above the maximum** | Start over at the start value, or stop and warn (Okuma and Sinumerik: stop by default) |
| **Fit the increment to the maximum** | Off by default. Uses the largest whole increment (at least 1) that keeps the last numbered block at or below the **Maximum**, so **Increment** is not used. With several programs in the file and **Start over at each program start** on, the program with the most blocks decides. The increment is not rounded to a "round" number: 1,000 blocks from 10 with a maximum of 99999 get an increment of 100. Needs a maximum, and the blocks must fit even in steps of 1; otherwise nothing is renumbered and the status bar says why |
| **Spaces after the number** | Between `N120` and the rest of the block |
| **Start the code at column** | 0 is off. The code behind each new block number starts at this column (1-based, counted in characters from the start of the line, leading blanks and skip marks included). A block number that already reaches the column gets one space. It replaces **Spaces after the number**, and like it does not apply where a skip mark follows the number (`N120/ G0`). A tab counts as one character, so Results warns once when a tabbed line may not line up on screen |
| **Number every Nth block** | 1 numbers every block. With 5, the 1st, 6th, 11th … block gets the next number and the blocks between **lose** their number (the number and the gap behind it; skip marks stay). A block that a jump, a return or a cycle names always keeps a number, and so does a Sinumerik main block; Results says how many blocks lost one and how many kept one. Counts start over at each program when **Start over at each program start** is on |
| **Skip lines starting with** | Separated by spaces. Fanuc skips `%`, `O` and `(`; Okuma `$`, `%`, `O` and `(`; Sinumerik `%`, `;`, `PROC`, `DEF` and `EXTERN`. A program marker (`%`, `O1001`, Okuma's `$NAME.MIN%`, Sinumerik's `%_N_…`) is never numbered, whatever the list says — on Okuma only an `O` line with nothing behind it counts as one, so `O1001 (NAME)` is protected only by the `O` in the list. An Okuma line that starts with `$` continues the block above it and is never numbered either, even if you take `$` out of the list; Results lists it as *Skipped: this line continues the block above it.* |
| **Skip lines containing** | Separated by spaces. A line that contains one of these texts anywhere, comments included, keeps its text and is listed like a skipped prefix. Upper and lower case are told apart as the dialect does. Each text is one word without blanks (the field splits at blanks); a [profile](profiles.md) that sets a text with a blank in it is refused when it is loaded |
| **Skip the first lines**, **Skip the last lines** | That many lines at the start and at the end of the selection (or of the program) keep their text. Every line counts, empty ones too. Together they must be shorter than the run, otherwise there is nothing to renumber |
| **Start at the line containing**, **Start at the line after it** | Empty starts at the first line. Otherwise numbering starts at the first line that contains this text, or at the line after it. The lines above keep their text and their numbers, and Results says in one row where numbering started. It applies once per run, not once per program. A text that is not in the lines of the run stops the run |
| **Skip empty lines** | On by default |
| **Start over at each program start** | For files that hold several programs. On by default |
| **Only renumber blocks that already have a number** | Leaves unnumbered blocks unnumbered |
| **Also read these as a block number** | Other prefixes in the file; the new numbers are always written with the profile's own |

On Klartext there is no dialog: the control needs its blocks numbered from 0 in steps of 1,
so that is what the command writes, and the continuation lines of a `~` block get no number.

**Which option wins on a line.** A line is looked at in this order, and the first reason
that applies decides: it continues the block above, it is data between `G10 L52` and `G11`
([below](#lines-where-n-is-a-parameter-number-g10-l52--g11)), it is empty, it is a program marker,
it is among the first or last lines to skip, it is above the start line, it starts or ends a
channel section on a machine whose [section lines take no block
number](channels.md#section-lines-without-a-block-number), it starts with a
skipped prefix, it contains a skipped text, it has a name instead of a number, it has no
number and only numbered blocks are renumbered, numbering has stopped at the maximum,
**Number every Nth block** passes over it. A line an option leaves alone keeps its number,
and a jump that names it still finds it.

**A run an option cannot carry out writes nothing.** That is a refused run, not a
half-done one: *Fit the increment to the maximum* without a maximum, with blocks that do
not fit even in steps of 1, or a start text that is nowhere in the run. The document stays
as it was and the status bar gives the reason ("Not renumbered: …"). The options are
remembered per dialect with the other answers, and a [profile](profiles.md) can set their
defaults (`fitToMax`, `alignColumn`, `everyNth`, `skipContaining`, `skipFirst`, `skipLast`,
`startTrigger`, `startAfterTrigger`).

#### Jumps and cycles that point at a block number

`GOTO 100`, `M98 Q100`, `M99 P100`, `M98 P1000 Q100` and, on a lathe, the `P`/`Q` of
`G70`–`G73` all name a block by its number, and so do `GOTO N100`, `IF […] N100` and a LAP call on Okuma and
`GOTO`, `GOTOF`, `GOTOB` or `GOTOC` followed by `N100` on Sinumerik. **Renumbering rewrites
the ones it can prove and reports the rest.** A jump to a name — an Okuma sequence name such
as `NLOOP`, a Sinumerik label such as `LAST_CUT` — needs nothing, because names are never
renumbered.

A reference is rewritten when all four of these hold:

1. Exactly one block in the program carries that number — a number used twice is an
   ambiguity, not an answer.
2. That block is in the program the reference **names**. `GOTO 100` means the `N100` of
   the program it stands in, and a file can hold several programs. `M99 P100` names a block
   of the program that calls this one — see
   [References into other programs](#references-into-other-programs).
3. That block is inside the lines this run renumbers. A jump that points at a block outside
   the selection keeps its number, because that block keeps its number too.
4. The rule allows it at all. `M98 P2000 Q50` is the case that does not: the `Q` names a
   block of program 2000, not of this one, and gEdit reports it and never rewrites it,
   also when `O2000` is in the file. A rule of your own can forbid a rewrite the same way.

A turning program opened with the Fanuc **mill** profile is the same case: the mill does not
know `G70`–`G73` as turning cycles, so their `P` and `Q` are never rewritten — you are asked
first and the lines are listed, with a row that says why (on a mill, `G73 P… Q…` is a peck
drilling cycle, not a turning cycle) — while the blocks they name are renumbered like any
other, so afterwards `P` and `Q` point at numbers that are gone. Set the lathe profile first (see
[Dialects](dialects.md#which-dialect-a-file-gets)).

Anything else is left exactly as written and listed in Results with the reason: the target
is missing, the target occurs twice — **before or after** the run — the target is outside
the run, the jump itself is outside the run and points into it, the reference is a variable
or an expression (`GOTO #100`), the block carries the same address twice so nothing can say
which word is meant, or the rule forbids it. A jump target rewritten wrongly is worse than
one left behind — the program still runs, and lands in the wrong place.

##### References into other programs

A file can hold several programs, and some references name a block of a program other
than the one they stand in. Which program that is, is read from the file:

- **`M99 P30` in a subprogram** returns to block 30 of the program that **calls** the
  subprogram. It is rewritten when exactly one program in the file calls it and that
  program is renumbered by this run. It is reported, and left as it is, when no program of
  the file calls this one (a main program, where `M99 P` jumps inside it, reads the same
  way, so the file alone cannot say which applies), when the subprogram has no program
  number or name, or when several programs call it. The same goes for a call gEdit cannot
  read (`M98 P#100`): next to one known caller it is a second possible one, so nothing is
  rewritten. The caller is looked for **in this file only**. A main program in another open
  document that calls the same subprogram is not looked at, so when exactly one program of
  the file calls it, the `M99 P` is rewritten for that one. If you keep the main program in
  a file of its own, check those `M99 P` values after the run.
- **`M98 P1000 Q30`** starts program 1000 at its block 30. The program is the one the
  call names, and it has to be in the file exactly once. gEdit follows it and renumbers
  the blocks of `O1000` like any other, but **reports** the `Q` instead of rewriting it:
  Results says that this dialect never rewrites this reference. Check it by hand, or
  keep the numbers of that program.
- **`M98 Q30`** without a `P` is a **local call**: the program runs its own blocks from
  `N30` up to the next `M99` as a subprogram. The `Q` itself is rewritten as before (it names
  a block of its own program). As a caller it proves one thing only: an `M99 P` **inside that
  part** returns into the same program, so that `P` is rewritten with the program's own
  numbers. An `M99 P` anywhere else in the program is not proved by it and is reported like
  any other without a caller. When the part cannot be found (`M98 Q#100`, no block `N30`,
  `N30` twice, no `M99` behind it), the call proves nothing, and the program counts as a
  possible caller of every `M99 P` in it: next to another caller, those are reported.
- **A call code without its program** is no call. `M96`, `G65` or `G66` without a `P`, or
  with a `P` that is a variable, calls no program that can be read. Only `M98 Q` is a local
  call without a `P`.
- **`M96 P2000`** (a Fanuc interrupt) starts program 2000 when a signal arrives, and that
  program returns into whichever program it interrupted. An interrupt therefore **never
  proves which program an `M99 P` returns to**: an `M99 P` in a program that an interrupt of
  the file may start is reported with its own row (*This return is in a program that an
  interrupt (M96) starts…*) and left as it is, also when another program calls it by
  `M98`. The same goes for every `M99 P` of a file with an interrupt whose program cannot
  be named (`M96 P#100`). On some Fanuc machines `M96` means something else (parameters 6003,
  6033 and 6034); one row per run says so where it kept a return from being rewritten. A
  machine that starts the interrupt with **another M code** (parameter 6033) is not covered:
  gEdit reads that code as any other, so check the `M99 P` of such an interrupt program yourself.
- **`M198 P…`** (a subprogram call from a memory card or data server) is read like `M98 P`.
  On a control where parameter 3404 bit 2 is off and the program comes from a Handy File or
  floppy disk, its `P` is a file number, not a program number; gEdit does not know that
  setting. Where a return was rewritten only because an `M198` calls its program, one row per
  run says so, on the line of the `M198`. See the machine facts in
  [docs/planning/reviews/machine-facts.md](../planning/reviews/machine-facts.md).
- **`GOTO`, `IF […] GOTO`, the `P`/`Q` of `G70`–`G73` (lathe), Okuma's `GOTO N…` and
  Sinumerik's `GOTOF`/`GOTOB`** always name a block of their own program.

How a call names its program: on Fanuc the `P` of `M98` (also `M198`), `G65`, `G66`,
`G66.1`, `G72.1`, `G72.2` and `M96` (an interrupt, see above), or a bracketed name such as `<SHAFT_T12>`. The `M98 P`
follows the control's rule: up to four digits are the program number, and a longer value
without `L` is a repeat count followed by a four-digit program number, so `M98 P21010`
calls `O1010` twice. A program of five to eight digits is called with its count in `L`
(`M98 P12345 L2`). A variable or an expression (`P#100`) names no program that can be
read. Program numbers are compared as numbers (`O0100` is `P100`), names as upper case
text. A program without a name or number cannot be called from elsewhere, and a name
that two programs of the file carry is ambiguous.

Every reference that cannot be followed gets its own row in Results with the reason: the
line does not say which program it calls, the program is not in this file (if it is open in
another tab, renumber it there — see
[the next section](#references-in-other-open-documents)), two programs have the same name,
no program calls this one, several do, or an interrupt may start it. These are rows for
single references: a renumber of a correct program still renumbers it.

A reference like that **outside** the renumbered lines is listed too, and asked about
before the run, when one program it may point into has the block it names inside those
lines: an `M99 P` in a subprogram further down, whose caller cannot be told, may name a
block you are about to renumber.

The rules do not care in which order a block writes its words, and they allow a space
between an address and its value: `G71 P 100 Q 200` is read like `G71 P100 Q200`, and
`N50 P2000 M98 Q50` like `N50 M98 P2000 Q50`.

The references it **can** follow are not worth a dialog, so it does not raise one for them.
If there are any it cannot follow, you are asked before it starts, and afterwards the
Results panel says how many were rewritten and how many need your eye. Those are worth
checking before the program goes to the machine.

The search is over the whole document, not over your selection: a `GOTO` *above* a selection
points into it just as well. Such a jump is outside the lines the run may change, so it is
**not** rewritten: you are asked first, and afterwards it is listed as a warning. The same
goes for a jump below the selection. Renumber the whole program, or fix the jump by hand.

##### Main blocks and labels on Sinumerik

A main block, `:20 G1 X10`, is numbered like any other block: renumbering keeps its colon
and gives it the next number of the same count (`:110`). A jump that names it by its colon,
`GOTOF :20`, is rewritten with it. `GOTOF N20` names an ordinary `N20` only, never the main
block `:20`, so it is reported as missing when there is no `N20`. A jump written without a
blank, `GOTOF:20`, is read as a jump like `GOTOF :20` and is followed and rewritten with it.
A label that starts with `N`, such as `NEXT_PECK:`, gets a block number in front of it
(`N20 NEXT_PECK:`) like any other label.

##### Numbers or names

A Fanuc or Sinumerik control reads a block number as a number: `N0100` and `N100` are the
same block, and a rewritten `GOTO 0100` keeps the four digits it was written with (more only
if the new number needs them). An Okuma control reads its sequence numbers as names:
`N0100` and `N100` are two blocks. There a jump follows only the block written exactly like
it, is rewritten with exactly the text that block gets — also when only the zeros change —
and a jump whose zeros match no block is reported as a missing target.

#### References in other open documents

A subprogram is often a file of its own. When you renumber the file that holds `O1000`, a
main program open in another tab that says `M98 P1000 Q30` still points at the old block
30. After a Renumber Blocks run that wrote something, gEdit therefore looks at your **other
open documents that use the same dialect profile** (documents of another profile are not
read, and a file that is not open is never read or written) and lists the references in
them that point into a program you just renumbered:

- an `M98 P… Q…` of the other document that names a
  program the renumbered document holds and the other one does not;
- an `M99 P…` in a named subprogram of the other document that no program of the other
  document calls, when exactly one program among the open documents calls it, in the
  renumbered one. That program may be one without a name (a file without an `O` line).

Only values whose block the run changed, removed or created are listed. They appear in
Results below the renumber's own rows, with the columns **Document**, **Line**, **Line as
written** and **What happens**; a click opens the line. The status bar says how many there
are. The rows say:

| Row | Meaning |
|---|---|
| *{value} becomes {new value} (program …)* | The block has a new number; **Update References in Other Documents** can write it |
| *The renumber took away the number … pointed at* | The run removed the block's number (**Number every Nth block**). Not changed; check it |
| *The number now on … is on several blocks of program …* | Not changed; check it |
| *… named no block before and names one now* | Not changed; check it |
| *The block has a new number, but gEdit never rewrites … here* | The `Q` of `M98 P… Q…`, or a line that carries two words of the address. Left as it is; check it |
| *Several programs call this one* | Not changed; check it |
| *Program … is in the open documents more than once* | The same program is open twice, or stands twice in one file, so gEdit cannot tell which one is meant. Not changed; check it, or close the copy and renumber again |

When the program is known to be the caller from an `M198` only, the first row to update says that
the `P` of the `M198` may be the number of a file. Check that before you update.

**Update References in Other Documents…** (NC tab, Numbering group) is available only while
the list holds at least one row marked to update; with only *check it* rows it stays grey.
It asks once, saying how many references it writes in how many documents and how many it
cannot write, then rewrites the values marked to update. **Each document gets its own undo
step**, so Undo in a document takes back the update there only. The new value is written the
way the old one was (`0030` stays four digits). Rows that are not marked to update are never
written.

**It looks again before it writes.** The documents may have changed since the list was made,
so Update finds the references in them again, as they are now:

- The same rows: it writes.
- Other rows (you edited, opened or closed a listed document, or opened another one that
  now holds the program): nothing is written. The fresh list replaces the old one in
  Results and the status bar says so; check it and run Update again.
- The **renumbered** document changed after the run: nothing is written, and the list stays.
  The status bar says *Undo your changes in {name}, or undo the renumber and run it again.*
  If you undo only your changes, the list is right again and Update works. A closed
  renumbered document takes the list away.
- A listed document that is locked against editing, or that cannot be edited yet: nothing is
  written anywhere and the status bar says which one. Unlock it and run Update again.

Otherwise it is **all or nothing**. If a write still fails part-way, the status bar says
*Updated X of Y documents. Undo in each document to take it back.*; the list stays, and
documents are only counted when something was actually written to them.

**A new renumber replaces the list.** Any Renumber Blocks run that writes something, in any
document, drops the list that is waiting; the two runs are never combined, because the
second run's numbers are not the first run's. When the dropped list still held rows marked
to update, the status bar and one row in Results say so: *{count} references from the earlier
renumber of {name} were not updated and are no longer listed. Undo both renumbers, renumber
once, then update.* A run that writes nothing, or that you decline, leaves the list as it
is. The list also goes away after a successful update and when the renumbered document is
closed. A program that two open documents both hold cannot be told apart, so nothing is
listed for it.

#### Other things it tells you about

- If the numbers pass the maximum and start over (with **Above the maximum** set to
  **Start over at the start value**), the program then has **duplicate block numbers** —
  the control takes the first match, and block search, `GOTO` and `M99 P` become
  ambiguous. When the program has jumps or cycle calls you are asked before a run that might
  need more numbers than the maximum allows; without any, it runs and warns afterwards, and
  the block where the numbering starts over is listed. A jump whose new target number the
  program now carries twice is not rewritten but listed: a value that names several blocks
  is not an answer. Use a larger maximum, a smaller increment, or "Stop and warn".
- Renumbering a selection starts at **Start at** and does not look at the numbers around
  it. When a new number is one that a block outside the selection already carries — or a
  line the options leave alone (a skipped prefix, the lines above the start text), which
  keeps its number — the program now has that number twice. That is a warning, not a
  refusal, and Results lists those lines (*After this renumber, this block number is on more
  than one block of this program…*). A control takes the first one it finds, so block search,
  `GOTO` and `M99 P` may go to the wrong block. Choose a start above the numbers in front of
  the selection. (A run that started over at the maximum has said this already, with a row
  on each block.)
- On a dialect that numbers blocks consecutively (Klartext), renumbering only a selection
  does not fit the blocks around it, and you are asked first.
- A selection that starts inside a Klartext block (below a line that ends in `~`) is read
  together with the lines above it, so the rest of that block gets no number of its own.

Lines that get no new number are listed in Results with the reason: program markers, named
blocks, skipped prefixes, unnumbered blocks when only numbered ones are renumbered, and every
line from the one where the numbering stopped at the maximum; the block where the numbering
starts over is listed too.

#### Lines where N is a parameter number (`G10 L52` … `G11`)

A Fanuc program can write data into the control: `G10 L52` starts it and `G11` ends it. In
between, `N` is no block number: `N1420 P1 R20000` sets parameter 1420, and with another `N`
it would set another parameter. **Renumber Blocks and Remove Block Numbers leave every line
behind the `G10` as it is written, up to and including the line with the `G11`**, and Results
says so in one row. The `G10` block itself is an ordinary block and gets a number. A `GOTO`
is never bound to a parameter number, and a parameter that stands there twice (once per axis)
is not reported as a double block number.

- This holds for `G10` with `L3`, `L25`, `L30`, `L50`, `L51`, `L52`, `L53`, `L75`, `L76` and
  `L77`. On Mazak it holds for `L50` only, and Brother has no such data. On Haas the Fanuc list
  is used, but no Haas manual we have confirms it. A `G10`
  that writes one value in its own block (`G10 L2 P1 X0`, `G10 L10 P1 R5.`) needs no `G11` and
  changes nothing here.
- **The `G11` is missing:** the lines stay as they are down to the next program (`O2000`, `%`)
  or to the end, and the row in Results is a warning.
- A selection may start inside such data; gEdit looks at the lines above it.
- The lists come from the Fanuc and Mazak manuals and were not tried on a control. If yours has another
  code of this kind, add it to a [profile](profiles.md) of your own
  ([the setting](profiles.md#data-entry-where-n-is-not-a-block-number)).

**On Heidenhain DIN/ISO the last block keeps its number.** The control knows the end of the
program by it (`N99999999 %NAME G71 *`, six nines on the TNC 426), so Renumber leaves it alone
and says so in Results. It is not counted for **Number every Nth block** or **Fit the
increment to the maximum**. Jumps go to labels, so no number is pointed at.

**On Fagor a comment over several lines gets no numbers,** `N90:` keeps its colon, and the numbers
behind `$GOTO`, `#ABORT` and in `#RPT […]` change with their blocks. `#ABORT` is followed into another
part of the file when its number stands once in it; Renumber refuses when it stands more than once,
also when one of the two is in the same part. A program that names a block in
a way gEdit does not follow is not renumbered; the message names the line
([more](dialects.md#fagor-block-numbers)).

### Remove Block Numbers

Takes the numbers off. Available only where the dialect does not insist on them, so it is
offered on Fanuc, Okuma, Sinumerik and Fagor and refused on Klartext and Heidenhain DIN/ISO with the
reason.

| Option | What it does |
|---|---|
| **Keep numbers that are pointed at** | On by default. A block number that a jump, a return or a turning cycle names stays where it is; everything else goes |

Removing a number that something jumps to does not renumber the jump — it deletes the
target outright, and the control alarms. That is why the option above exists and why it is
on: with it, a program comes out clean except for the handful of blocks that have to keep
their numbers, and each of those is listed in Results with the reason.

Switch it off and every number goes. Then you are asked first, and afterwards every line in
the run that points at a block number is listed so you can fix the jumps by hand, a jump to a
Sinumerik main block (`GOTOB :20`, with or without a blank) included.

On Sinumerik a main block, `:20`, that a jump names (`GOTOF :20`) is one of the numbers that
stay; a main block nobody names loses its number like the others.

There is one pointer the option cannot keep: a **computed** jump such as `GOTO #100` works
its target out while the program runs, so there is no number to hold on to and that block
loses its number like any other. That case is asked about and listed whichever way the
option stands.

Lines that held nothing but their block number end up empty; they are counted and listed.

Between `G10 L52` and `G11` the `N` is a parameter number and stays: see
[above](#lines-where-n-is-a-parameter-number-g10-l52--g11).

---

## Cleanup

### Insert Spaces

Unpacks CAM output: `N10G0G90X0Y0` becomes `N10 G0 G90 X0 Y0`. Spaces only ever go
*between* two words gEdit found, so comments, strings, variables (`#101`, `V1`, `R1`),
expressions (`[#1+2.]`), keywords (`GOTO100` stays one word), signs (`X-10`) and a lathe's
`,R1.` are never pulled apart. Every rewritten line is read back and has to come out as the
same words; a line that does not is kept as it was and listed in Results.

On a dialect that already separates its words (Klartext) there is nothing to unpack: the
command changes nothing and says so ("Nothing to do: the words are already separated.").

### Remove Spaces

The other direction, and the dangerous one, because a space that carried meaning cannot
come back. Not available on Klartext, which needs its spaces, nor on Heidenhain DIN/ISO, whose
Klartext words inside a block need theirs, nor on Fagor, where a name stands behind a blank
(`LL HOLES`), nor on Sinumerik (milling and
turning), whose names, keywords and addresses of more than one letter need theirs.

A space is removed only when joining the two sides gives back exactly the same words.
`X10 5` would join into `X105`, so a line like `N10 G0 X10 5` is left exactly as written —
every space of it — and listed in Results.

Comments and strings keep every space inside them; the spaces around a comment go
(`O1001 (BRACKET)` becomes `O1001(BRACKET)`). A keyword keeps its own space and the ones on
either side of it (`GOTO 100`, `IF [#1 EQ 1] THEN`, Okuma `CALL O100`), and so do variables
and expressions, a call such as `MSG("…")`, a label or a sequence name (`LAST_CUT:`, Okuma
`NLOOP`), a name standing on its own (`GOTOF LAST_CUT`, `DEF REAL XNOW`) and a block-skip
mark. Leading indentation and trailing blanks go — making the program compact is the point.

The space behind a word with an equals sign stays on every dialect: `G1 X=50 F0.3` becomes
`G1X=50 F0.3`, and `X=V1 Z5` stays as it is.

On **Okuma** the space after a sequence number or name stays too, because the control
requires one (`N100 G00X50`, never `N100G00X50`), and so does the space on either side of a
word whose address has more than one letter, as the manual always writes it:
`N100 G00 X80 SB=1200 M03` becomes `N100 G00X80 SB=1200 M03`. Whether the control accepts
packed words anywhere else is not confirmed — check a packed Okuma program before it goes to
a machine. On **Sinumerik** the command is not offered: a name written against a block
number (`N30 XNOW=62` would become `N30XNOW=62`) reads as one longer name.

### Remove Empty Lines

Removes every line that holds nothing but whitespace. A line with only a block number is
not empty, and neither is a comment.

The final newline of the file is kept (on a selection, its last line stays even when it is
empty). On Klartext, where block numbers have to stay consecutive, the run warns that the
program needs renumbering and offers to do it — it does not renumber behind your back.

### Remove Comments…

Finds comments the way the control reads them, not with a search for `(`, so an unclosed
bracket at the end of a file or a `(` inside a string does not take half the program with
it.

| Option | What it does |
|---|---|
| **Remove lines that become empty** | A line that held nothing but a comment goes instead of being left blank. On by default |
| **Keep the program-name comment** | The comment that names the program: `O1001 (BRACKET)` on Fanuc, the comment behind the file header on Okuma and Sinumerik (`$MAIN.MIN% (…)`, `%_N_…_MPF ;…`) — on Okuma not the one behind an `O` line. On by default |
| **Keep comments in the first lines** | The header block your shop stamps on every program, counted from line 1 of the document even when you run on a selection. 0, the default, keeps none |
| **Keep section headings** | Klartext structure blocks such as `* - ROUGH`, offered only where the dialect has them. On by default |

On Fanuc, Okuma and Sinumerik a line left with nothing but its block number **stays**,
because that number may be the target of a `GOTO`. On Klartext, where the numbers are
positional and jumps go to labels, the line goes (with **Remove lines that become empty**
on), and the run warns that the program needs renumbering and offers to do it. A Klartext
continuation `~` behind a comment survives: `12 ; SETUP ~` becomes `12 ~`, and the block
stays one block.

On Sinumerik a whole-line comment such as `;$PATH=/_N_MPF_DIR`, which the control's transfer
format uses to file the program in its folder, is part of the file header and is always kept,
whatever the options say, and listed in Results as kept ("Comment kept: it is inside the
header"). The same text behind code is an ordinary comment. The rule is general: a whole-line
comment that the dialect's detection treats as a decisive mark of the dialect stays, because
removing it would also remove what identifies the file.

**Comments the control reads stay**, the same ones review mode keeps
([the list](README.md#comparing-two-programs)): alarm and stop messages (`#3000`, `#3006`), the
text of an Okuma `MSG (…)` or `G215 (…)`, the Sinumerik cycle markers `*RO*` and `*HD*`, and on
Haas the engraving text of `G47`, the time of `M95` and the prompt of `M109`, and on Brother the
comment on the program number line and the text of `#6000`. A line that stays
for this reason keeps all its comments. Two comments on that list still go: the program name
follows its own option, and a comment kept in review mode only because it holds a `%` is
removed, which is the cure.

Every comment that was kept is listed in Results with the reason.

### Convert Case…

Converts the program to upper or lower case. Comments are left alone unless you switch off
**Leave comments as they are**. Text in quotes in the code keeps its case — a tool name in
`TOOL CALL "MILL_D10"` or `T="drill_d8"`, the text of a `MSG("…")` — but inside a comment
you chose to convert, a quote is just a character and its text converts with the rest.

**Program names and numbers keep their case**, because the control may tell upper from lower
case in a name, and converting a call without the program it calls would break the call. That
covers a Fanuc name in angle brackets (`<mac_f1>`), a program number (`O1234`, `:1234`), a file
header (`%_N_part_MPF`, `$part.MIN%`) and the target of an Okuma `CALL`. Every line where a name
would have changed gets a row in Results (*Program name left as written: the control may tell
upper from lower case in it.*), and a warning gives the count (*2 program names and numbers
were left as written.*). So converting to upper case leaves an `o1001` as it is, and the row
says so; change such a name by hand if you want it in capitals.

| Option | What it does |
|---|---|
| **Convert to** | **UPPER CASE** (the default) or **lower case** |
| **Leave comments as they are** | On by default. Tool names and other text in quotes in the code are always left alone |

It runs on all thirteen shipped dialects; a profile that declares upper and lower case to be
different code refuses it. **Lower case asks first** on every profile that asks for upper
case while you type, which is all thirteen shipped ones and every profile of yours that starts
from one of them and keeps that option: a control that expects upper case may refuse a
program written any other way when it is loaded, so the question is *"… expects programs in
upper case … Convert to lower case anyway?"*. Say yes and the program is converted; say no
and nothing changes. A profile of your own that switches the typing option off
([Typing options](profiles.md#typing-options-in-a-profile)) is not asked.

A line whose converted form would not read back as the same words is kept as written and
listed. A word or comment whose conversion would change its length — `ß` becoming `SS`
moves every offset behind it — keeps its case while the rest of the line is converted, and
the line is listed.

The **Upper Case** and **Lower Case** buttons on the Edit tab are the editor's plain text
commands: they change the selected text as it is — with nothing selected, the word at the
cursor — comments and quoted tool names included. Use **Convert Case…** on a program.
Typing in upper case as you go is a different thing again: it is an option of the dialect, not
a command. See [Typing](README.md#typing-forced-upper-case-and-no-accidental-joins).

---

## Block skip

A block that starts with a slash is skipped when the control's skip switch is on: the
standard way to mark a prove-out section, a measuring pass or a part of the program that
runs only on some jobs. Two commands, in the **Block Skip** group of the NC tab, put the
mark on a selection and take it off again. Neither has a shortcut.

They are offered where the dialect has a block skip mark, and, like the other commands on this
tab, refused on a program that plainly belongs to another dialect.

### Insert Block Skip…

Marks every block of the selection that can take a mark.

| Option | What it does |
|---|---|
| **Skip level** | Only on a dialect with several skip switches (Fanuc, Sinumerik). **Plain (/)** writes the bare slash; a level writes `/1` to `/9`, followed by a blank (`/3 N10`) |

**Where the mark goes** is the dialect's habit. In front of a block number that starts with
a letter (`/N100 G0 X0`, an Okuma sequence name `/NLAP1`); behind a Klartext block number,
which is a plain integer (`12 /L X+0 Y+0`); at the head of a block that has no number. A
blank line is never marked.

- **With nothing selected** the command asks first, because every line of the program would
  be marked. A selection never asks, unless it covers the whole file.
- **A block that already carries a mark** — at any level, in front of or behind the number —
  is never marked twice. If its level is not the one you asked for it is listed, and the
  count is in the summary.
- **A continuation is part of the block that starts it.** A Klartext block continued with `~`
  and an Okuma `$` line carry no mark of their own: the first line has it. If your
  selection starts in the middle of such a block, that block is **not** marked and the
  summary says so; select from its first line to skip it.
- **Left unmarked, and listed:** a program number or name (`%`, `O1001`, the Okuma and
  Sinumerik file headers such as `$PART.MIN%` and `;$PATH=`), a Klartext `BEGIN PGM` and
  `END PGM`. Skipping the line that names or closes the program would hide it from the
  control. An `M30` is an ordinary block and is marked if it is in your selection.
- **Only the mark is written.** A slash that is division (`#1=#2/2`, `R1=R2/2`,
  `[#1/#2]`), and a mid-block mark on Fanuc (`/5` meaning "skip from here"), are never
  touched.

### Remove Block Skip…

Takes the mark off every block of the selection, and the blanks behind it.

| Option | What it does |
|---|---|
| **Skip level** | Only on Fanuc and Sinumerik. **All levels** (the default), **Plain**, or one digit. A mark of another level stays; it is counted in the summary and listed as information |

The bare `/` is level 1 on Fanuc, the same switch as `/1`, and level 0 on Sinumerik, the
same as `/0`; **Plain** takes off whichever of the two the dialect means. Remove never asks
before it runs.

Insert and then Remove on the same lines gives the program back **byte for byte**: Remove
cuts the blanks behind the mark, and keeps one only where the control needs the words
apart and the cut would glue two together.

Both commands are one undo step, say in the status bar what they did, and list in Results
what they left.

## Tool segments

**Select Tool Segment** (`Cmd/Ctrl+F7`, and the **Segments** group of the NC tab) selects
the lines that belong to one tool: from the line that calls it up to the line before the
next tool call, or to the end of the program for the last one. Trailing blank lines are left
out. Then copy it, move it, or run a command on it: every command on this tab works on the
selection, and so does Block Skip.

- **Cursor inside a segment**: that segment is selected.
- **Cursor outside every segment**, in the header before the first tool call: a question asks which tool, one choice
  for each tool that is used, with the line it starts at. A tool called more than once is
  one choice.
- **A tool used in several places** (a roughing and a finishing call, say): the first
  segment at or after the cursor, wrapping round; the status bar says how many segments
  that tool has.
- A program with no tool changes says so.

What a tool change is comes from the dialect, as in the program map and `F7`: `M6` on a
mill, the `T` word on a lathe, `TOOL CALL` in Klartext.

---

## Where the rest is

| You want | Where |
|---|---|
| Scale feeds or spindle speeds | A built-in command — [Scripts](scripts.md) |
| A tool list | A built-in command — [Scripts](scripts.md) |
| Program checks, the smallest and largest value of every axis | Built-in commands — [Program checks](scripts.md#program-checks) and [Extents](scripts.md#extents) |
| Adding to, subtracting from, multiplying or dividing the values of chosen addresses (a Z shift, say) | A built-in command — [Address arithmetic](scripts.md#address-arithmetic) |
| Moving, turning or mirroring the path | Built-in commands — [Translate](scripts.md#translate), [Rotate](scripts.md#rotate) and [Mirror](scripts.md#mirror) |
| Splitting by tool, joining programs | Not offered; write a [script of your own](scripts.md#your-own-scripts) |
| Find and replace | The editor's own: `Cmd/Ctrl+F` to find, `Ctrl+H` on Windows and Linux or `Cmd+Alt+F` on macOS to replace |
| Find an address or a value everywhere (`G1`, `S>12000`), list the hits, or replace them in place or into a new tab | **Find All…** and **Replace All…** on the Edit tab, which follow the four rules above — [Searching](README.md#searching), and [Regular expressions](regex.md) for patterns |
