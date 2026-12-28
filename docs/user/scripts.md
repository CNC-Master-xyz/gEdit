# Scripts

gEdit has two kinds of commands that read your NC code and give something back: new code, or
a table. This page covers both.

- **The built-in commands** are eleven commands that are part of gEdit. They need nothing
  else installed. Their buttons are in the **Built-in Commands** group of the **Tools** tab,
  and [The built-in commands](#the-built-in-commands) lists them and says what each one does
  and what it refuses.
- **Your own scripts** are small Python programs: ones you write, or one of the demo scripts
  that you have changed. They are how you extend gEdit. They need Python 3.9 or newer, and
  nothing else.

## In brief

- Press **F9** to pick a command or script and run it, **Cmd/Ctrl+F9** to run the last one again with the same values.
- The built-in commands run inside gEdit without Python: feeds, spindle speeds, the tool list, program checks, extents, address arithmetic, translate, rotate, mirror, drilling cycles written out, statistics and time. Where one leaves a value alone, it says so.
- Translate, rotate and mirror **stop and write nothing** when they meet a block they cannot judge, and list every such block.
- Your own scripts are Python files (3.9 or newer, standard library only). They get the program as text and a small JSON file about the run, and give back a table, new text or a new document. **Add Demo Scripts** puts six examples in your scripts folder.
- A script is an ordinary program with your rights, and gEdit cannot sandbox it. Run only scripts you trust ([Security](#security)).
- A run that takes longer than the time limit (60 seconds by default) is stopped and changes nothing.

| | |
|---|---|
| [What you need](#what-you-need) | Nothing for the built-in commands; Python for your own scripts |
| [Running a command or a script](#running-a-command-or-a-script) | The buttons, the keys, what comes back, and when nothing is applied |
| [The built-in commands](#the-built-in-commands) | The eleven commands, one section each, with what they refuse |
| [Your own scripts](#your-own-scripts) | Where they live, and [the demo scripts](#the-demo-scripts) to start from |
| [Writing a script](#writing-a-script) | The header, the parameters, what the script gets, the output, an example |
| [Script packages](#script-packages) | Folders of scripts, profiles and code files, switched on or off |
| [Security](#security) | What a script can do, and what gEdit does not promise |
| [When something does not work](#when-something-does-not-work) | The usual causes |

> **Only run scripts you trust.** A script of your own, or one you add from somebody else, is
> an ordinary program running with your rights: it can read and write your files and reach
> the network. gEdit does not sandbox it. See [Security](#security) at the end of this page.
> The built-in commands are not scripts in this sense: they run inside gEdit, start no other
> program, and need no file.

## What you need

**For the built-in commands: nothing.** They are written into gEdit itself. They run on a
machine that has no Python, and they give the same result on every machine.

**For your own scripts: Python 3.9 or newer.** Nothing else, no `pip install`, no packages.
gEdit gives a script no library to import: a script gets the program as plain text and a
small JSON file about the run, and the standard library of Python does the rest
([What the script gets](#what-the-script-gets)). If you want packages of your own, point the
interpreter setting at a virtual environment's interpreter.

gEdit looks for an interpreter at startup, in this order:

1. The `GEDIT_PYTHON` environment variable, if it is set.
2. `Settings ▸ Scripts ▸ Python interpreter`, if it names a file that exists. Point this
   at a virtual environment's interpreter if you want one.
3. The interpreter your own command line would run.
   - **macOS and Linux**: `python3`, looked up through your login shell — so a Homebrew or
     python.org install is found even when you started gEdit from the Dock — and then in
     the usual install locations.
   - **Windows**: the `py` launcher first, asked which interpreter `py -3` would start,
     then `python`, then `python3`. Each is looked for where a command prompt would find
     it — the Windows folder included, so a launcher installed for all users is found
     whatever is on `PATH`.

`GEDIT_PYTHON` is read from the environment gEdit was started with: a variable exported in
a shell profile reaches it only when gEdit is started from that shell, not from the Dock or
Finder; on Windows, set it as a user environment variable. gEdit looks again when you
change the interpreter setting; after installing Python while gEdit runs, restart it.

**The PATH a script runs with.** A program started from Finder or the Dock gets only the
system's short `PATH`, so a script that runs a tool of yours (a formatter, `git`) could fail
with "not found" although the tool works in your terminal. On macOS and Linux gEdit therefore
asks your login shell once for its `PATH` and adds the folders the script's own `PATH` is
missing, behind the ones it has. gEdit does not read `~/.zshrc` or any other file only an
interactive shell reads: something that is set up only there is still not found, and the way
out is to put its folder on the login `PATH` or to name the interpreter in
`Settings ▸ Scripts ▸ Python interpreter`. When `GEDIT_PYTHON` is set, or the interpreter
setting names a file, gEdit never starts your login shell at all, and the script keeps the
`PATH` gEdit was started with.

**If no interpreter is found — or only one older than 3.9 — the commands that run one of
your own scripts are disabled and say so. The built-in commands still run, and everything
else in gEdit keeps working**, writing and editing scripts included. On Windows that covers
the case that looks least like it: a
clean Windows 10 or 11 already has `python.exe` and `python3.exe` on `PATH` before Python
is installed, as placeholders that open the Microsoft Store instead of running anything.
gEdit never takes one of those for an interpreter, and the Scripts tab, if you have scripts
of your own, says "Python 3.9 or newer was not found, so the scripts that need it are off".
A Python you really did install from the Store is used as usual.

## Running a command or a script

The built-in commands are in the **Built-in Commands** group of the **Tools** tab, a button
with an icon for each. Your own scripts are in the **My Scripts** group of the **Scripts**
tab as buttons with the name only — a subfolder's scripts under its name, the rest
together — with the script's own description as the tooltip. A long name on the Tools tab is
cut short on its button; the tooltip has it in full. A command or script that declares which
dialects it is for is only offered on those.

| | |
|---|---|
| Pick a command or script from a list | **F9** |
| Run the last one again | **Cmd/Ctrl+F9** |
| Run a particular one | Its button on the Tools tab (built-in) or the Scripts tab (yours), or its own entry in the `F1` command palette |

**Cmd/Ctrl+F9 does not ask again.** It runs the last command or script straight away, with
the values you used last time — running the same thing again is what the key is for. To
change a parameter, start it from **F9** or from its button, which opens the form.

If a script of yours has taken the place of the one you ran last, for example after **Copy to My
Scripts**, **Cmd/Ctrl+F9** runs yours, with the same values. If more than one script has taken its
place, or the script you ran last is gone, nothing runs and gEdit says so.

What then happens, in order:

1. **Parameters.** If it declares any, a form opens, pre-filled with the values you used last
   time. One without parameters runs immediately.
2. **The input.** Most take the selection, or the whole program when nothing is selected. A
   selection is extended to whole lines. A script gets the text as UTF-8 with LF line
   endings, whatever the file's own encoding and line ending are.
3. **The run.** The status bar shows that a run is going: click it to stop the run. The
   **Script Output** panel has a **Stop** button too. One run goes at a time.
4. **The result.** What happens depends on the command or script — see below.

A run that takes longer than the time limit is stopped. The limit is
`Settings ▸ Scripts ▸ Script timeout` (60 seconds by default) unless the header of the
command or script sets one. A stopped or cancelled run changes nothing.

**Stopping ends what the script started.** The **Stop** button, the time limit and quitting
gEdit end the script and the programs it started: on macOS and Linux as a group, on Windows
because gEdit binds the script and its children together (a Job Object), so a program the
script started — a formatter that hangs, say — dies with it. A program the script left
running on purpose after it finished by itself is not touched. Quitting gEdit waits at most
a third of a second for a running script to end.

### What comes back

| It declares | What gEdit does with its output |
|---|---|
| `replace` | Replaces the input lines, as **one undo step** |
| `new-document` | Opens the text in a new untitled tab, in the same dialect |
| `report` | Shows a table and findings in the **Results** panel; a row with a line number jumps there when you click it |
| `panel` | Shows the raw output in the **Script Output** panel, with a **Structured result** section when it is JSON |

`panel` is also what a script with no header gets, and what a script with a header gEdit
could not read gets. That is deliberate: a half-understood script must never be treated as
one that may rewrite your program.

### When nothing is applied

The safety rules, in the order they are checked — so the message you get names the cause,
not whatever failed first:

1. **You cancelled it.**
2. **It ran out of time.**
3. **It ended with an error** (a non-zero exit code, or it was killed). Whatever it wrote
   on its error output is shown. When that text was cut at the size cap, the outcome line of
   the **Script Output** panel says *Error messages cut off*, so a short message is not
   mistaken for the whole of it.
4. **Its output was cut off** at the size cap, or the script left the output open (a
   program it started kept the pipe) so that gEdit stopped waiting for it. A prefix of a
   program is a program that ends in the middle of a cut, so it is refused rather than
   applied, and the reason is shown.
5. **It did not return a usable result**: a `report` whose JSON is not a report, or an
   envelope whose JSON is not `{"text", …}`.
6. **It produced nothing**, in `replace` mode. Otherwise a broken script would silently
   delete your selection.
7. **You edited the document while it ran.** The answer no longer fits the question: the
   lines it would overwrite have moved. Nothing is applied, and a dialog — *The program
   changed while the script ran* — offers **Open in new tab** so the work is not lost.
8. **You locked the document while it ran**, in `replace` mode. Nothing is written into it;
   the same **Open in new tab** is offered.

A run can also be refused before it starts: no program is open, the command or script is not
for this dialect, it needs a selection, its header asks to replace an input it does not take,
it would replace the text of a locked (read-only) program, another run is going, or it is
one of your own scripts and no Python was found. The status bar says which. One in any other
mode still runs on a locked program: it changes nothing there.

Nothing is ever applied silently: every run ends in a summary, a result, or a message
saying why not.

## The built-in commands

There are eleven, each with a section below:

| Command | What it does |
|---|---|
| [Scale feed rates](#scale-feed-rates), [Scale spindle speeds](#scale-spindle-speeds) | Multiply `F` or `S` values by a percentage, with limits |
| [Tool list](#tool-list) | The tools in order of first use, with feeds, speeds and line numbers |
| [Program checks](#program-checks) | What the control or the machine will not like |
| [Extents](#extents) | The smallest and largest value of every axis |
| [Expand Drilling Cycles](#expand-drilling-cycles) | Write a cycle out as the rapid and feed blocks it makes |
| [Statistics and Time](#statistics-and-time) | Counts, and an estimated running time |
| [Address arithmetic](#address-arithmetic) | Add, subtract, multiply or divide chosen addresses (a Z shift, say) |
| [Translate](#translate), [Rotate](#rotate), [Mirror](#mirror) | Move, turn or mirror the path |

There is no script file behind them, so there is
nothing to open, copy or change: **Edit Script** or **Copy to My Scripts** on one answers
that it *is built into gEdit and has no script file*, and points to **Add Demo Scripts**
([the demo scripts](#the-demo-scripts)) for a start on a script of your own. They are in the
**Built-in Commands** group of the **Tools** tab, in the `F1` palette and in the `F9` picker, and
they work without Python. Each takes the same kinds of input, gives the same kinds of
result and stops under the same rules as a script ([Running a command or a
script](#running-a-command-or-a-script)).

A script of yours with the same file name as one of them (a `tool_list.py`, say) is simply
your own script: it is listed on the **Scripts** tab beside the built-in command on the
**Tools** tab, and neither replaces the other.

**Commands that need positions.** On a dialect whose positions gEdit does not read
([Heidenhain DIN/ISO](dialects.md#heidenhain-diniso) and
[Fagor](dialects.md#fagor-cnc-8065-and-8070), or a profile of yours that says `syntax.positionsUnread`), Scale feed rates, Expand Drilling Cycles, Extents, Statistics and
Time, Address arithmetic, Translate, Rotate, Mirror and the Backplot refuse the whole program,
before any form opens: *gEdit does not yet read the positions of programs for Heidenhain
DIN/ISO.* (The message names your dialect, and in the app also the command that did not run.) This
holds wherever the command is started from, and for `gedit-nc run`. On Fagor, Scale spindle speeds refuses
in the same way (*gEdit does not yet read the spindle speeds of programs for …*; `syntax.speedsUnread` in a profile).

The same commands refuse a **Sinumerik program that switches to the ISO dialect**: *G291 in line 40
switches this program to the ISO dialect, and gEdit reads its positions in the Siemens language
only.* From that block on the control reads Fanuc-style code, where `G04 X2.` is a dwell and
brackets hold a comment, so a transformed program would be wrong from there on. Without a selection
the command does not run. A selection is refused when the `G291` stands in it or above it in the
same program, and a selection above the `G291` runs. When the first of the two codes in a program is
a `G290` and the blocks above it show that the control started in ISO mode (a comment in round
brackets, `G04 X2.`, an arc with `R12.5` and other [marks](dialects.md#sinumerik-in-iso-mode)), the
message says *the blocks above G290 in line 12 are written in the ISO dialect*, and a selection
above or below that `G290` is refused too. Without a mark these blocks are Siemens code and the
command runs, unless the [machine](machines.md#sinumerik-diameter-programming-and-the-rest) says that
the control starts in ISO mode. A `G291` with nothing but the program end behind it stops nothing. **Scale spindle
speeds** refuses such a program in the same way, because it does not know the taps of the ISO part.
The exact rules are under [Sinumerik in ISO mode](dialects.md#sinumerik-in-iso-mode).

`Settings ▸ Scripts ▸ Show the built-in commands` decides whether the built-in
commands are listed at all. Turned off, the Tools tab has no group of them and the palette
and the picker do not offer them; turn it on again to have them back.

### Scale feed rates

Multiplies `F` values by a percentage.

| Parameter | |
|---|---|
| Percentage | 0.1 to 1000; 100 % leaves every feed as it is |
| Decimal places | As written, or 0 to 4 |
| Smallest feed / Largest feed | A scaled feed outside the range is pulled back to it. Empty means no limit |
| Only feeds above / Only feeds below | Leaves the others as they are |
| The limits are in | Which feeds the four values above are compared with: *automatically* (per revolution on a turning dialect, per minute on a milling one), *feed per minute* or *feed per revolution*. A feed in the other unit is scaled **without** the limits, and the run says so, so a largest feed of 0.3 meant per revolution never lowers a feed per minute |
| Also scale per-revolution feeds | Automatically, yes or no. **Automatically** scales them on a turning dialect and leaves them alone on a milling one, which is what each of them usually wants |
| Also scale inverse-time feeds | `G93`, where `F` is the reciprocal of the time the block may take. Off by default |

With **As written** a value keeps the decimals it was written with. Whatever the decimals,
the run warns when rounding puts a result more than 5 % away from the exact value (`F0.3`
at 50 % becomes `F0.2`). Where the decimal point matters, a feed written without one never
gets one, and a value that would round to zero is left as it was and reported. That also holds
where the control counts feeds in steps although it reads positions in whole units (Haas with
setting 162 on and setting 77 off, or a Fanuc lathe's feed per revolution while no machine is
chosen): a fixed number of decimals does not add a point there.

With a limit or a filter set and no machine chosen, the run says once that it assumed mm for the feeds behind a
Sinumerik `G70` or `G71`: the control reads them in the units the machine is set up in.

It leaves alone, and reports, the feeds it must not touch: **thread leads** (in a tapping
or threading cycle the `F` carries a lead rather than a feed rate — the finding names the
code of the block, so you can see which cycle it was) and feeds written as a variable
(`F#101`, `F=R1`, `F=V1`): the control works out those values, gEdit cannot. A feed written
under an address of its own — a chamfer feed `FRC=`, the `FA=` of a change of cutting
conditions — is not the `F` word either; it is reported and left. An Okuma line that starts
with `$` belongs to the block above it, whether or not a blank follows the `$`, so the lead
a `G71` thread cycle carries on its `$` line is a thread lead like any other. Klartext
A second feed word that the code help of a cycle describes as a feed (on Brother the `E` and `L`
of the drilling cycles and the `E` of the drill-and-tap and boring cycles) is named in the results and
left as written. `FMAX` and `FAUTO` are not numbers and are never touched; an `F` on a rapid block (`G0 … F`)
is scaled like any other. A value written with a Klartext decimal comma (`F1000,5`) is
scaled like any other and written back with its comma; a limit compares it correctly too.

**A thread lead is a lead only where the database says so.** The `F` of a threading code is
never scaled. A tapping cycle is different: its `F` follows the feed unit in force, so under
`G94` it is a feed per minute and is scaled like one. Its speed is left, as below. A Sinumerik `G33`, `G331`, `G332`, `G335` or `G336` takes its lead from `I`,
`J` or `K`: the block's `F` does not cut the thread, stays the feed in force, and is left as
written with a finding that says so. After a Sinumerik `G931` an `F` is a travel time, not a
feed: it is never scaled, whatever the options, and each one is reported.

**A feed in another unit than the limits is scaled without the smallest and largest feed.**
A feed per tooth or an inverse-time feed has no unit the limits could be compared in; it is
scaled and reported. With no machine, a Fanuc feed written without a point and per revolution
has no value either ([machines.md](machines.md#not-every-word-is-read-the-same-way)); it is
scaled and not compared. This holds only when the run sets the smallest or largest feed and
no filter. **With "Only feeds above" or "Only feeds below" set, such a feed is left as
written** and reported as a warning, and the summary says how many were left because the
filter cannot be compared with them: a feed in another unit and one with no value are not
guessed at.

**A Fanuc lathe `G71`, `G72` or `G73` without a `P` is refused while no machine is chosen.**
On a Fanuc lathe these roughing cycles carry `P` and `Q` (or `U` and `R`), and the `F` is a
feed. The same `G71 X… Z… F2.` with no `P` is an Okuma thread cycle, whose `F` is the lead,
and a program whose dialect was only guessed could be either. The `F` is left with a warning
that says so; choose a machine for the document to have it scaled, or scale the block by
hand.

**A code that means two things is refused.** Some codes cut a thread on another kind of
machine, in the other G-code system or on another make of control — `G76` and `G92` on the
Fanuc mill profile, `G74` and `G78` (system A) or `G74` and `G92` (system B) on the Fanuc
lathe, `G76`, `G84`, `G88` and `G92` on an Okuma. Nothing in the block says which reading is
meant, so their `F` is left alone with a warning — "threading cycle" for the codes above,
and "**tapping** cycle" for Okuma's `G84` and `G88` and the Fanuc lathe's `G74`, whose other
reading is a tap rather than a thread (their speed is left too, below).

**An `F` under a code the dialect's database does not know is reported and left, not
scaled**, when that code is written under the letter the dialect writes its moves with
(`G` on the ISO dialects; Klartext has none). A builder's own cycle may take that word as
something other than a feed rate, and scaling it changed a real program's radial tapping
lead before this rule existed. With a selection below such a block the feeds of the selection are
scaled, and one warning names the code and its line: if the code is still in force there, an `F` can
be a lead.

**The words of a `G65`/`G66` macro call and a `G10` offset block are arguments or data, not
feeds.** They are reported and left, whatever letter they are written under.

**Fanuc data lines (`G10 L52` … `G11`).** The lines behind such a `G10`, up to and including the
`G11`, write parameters or the tool table: an `F`, `S`, `T` or `R` there is a value to store
and no feed, speed, tool call or radius. Scale feed rates, Scale spindle speeds and Address
arithmetic leave these lines as they are and list the words, Program checks does not take
their `N` for a jump target and does not check their words, and the Tool list counts nothing
in them. Extents, Statistics and Time and the Backplot find no move there, Expand Drilling
Cycles drills no hole there, and Translate, Rotate and Mirror leave the lines as they are
without listing them. A selection that holds the `G10` itself is still refused by these three,
because the block may write an offset. [Transformations](transformations.md#lines-where-n-is-a-parameter-number-g10-l52--g11)
says which `G10` this holds for.

**The `G11` is missing.** gEdit then reads every line below the `G10` as data, up to the next
`G11`, the next program (`O2000`, `%`) or the end of the file, and cannot tell where the program
goes on. A second `G10 L52` before a `G11` shows it too: the first one has no end. Translate,
Rotate, Mirror, Expand Drilling Cycles, Address arithmetic and the two scale commands change
nothing when the selection or the program holds such lines: one row, `data-entry-open`, stands at
the line of the `G10`. The same goes for a selection further down in this program, also behind a
second `G10` with its `G11`: what the lines before it set, a `G91` for example, is not known. Add
the `G11`, or select only lines above the `G10` or in the next program.

A selection above such a `G10` can be changed, but gEdit does not see what the program does behind
the `G10`. A warning at that line says so. The scale commands say it too when such a `G10` stands in
another program of the file that the changed value comes to, and name the value that is in force there. A move that waits on these lines (a rotary axis may turn
there) is refused by Translate and left by Address arithmetic, as when the lines below a selection
are not known. Extents, Statistics and Time and the Backplot leave the data lines out and list the
same reason as a warning. With more than 50,000 lines or about 4 MB of text below the selection,
only Address arithmetic and the two scale commands read those lines; the others do not notice then
that a `G11` is missing.

**A function's own `F` is not a path feed.** In Klartext the `F` behind `M128` (the feed of the
compensating moves), behind `M140` (the retract), in a `PLANE … MOVE` or `TURN` line (the
tilting move) and in cycle 19 (positioning the rotary axes) belongs to that function. It is
left as written with an information finding — *F800 is the feed for the compensating moves of
M128, not a path feed, so it is left as written.* — and the summary counts them (*N feeds of a
function left as written*). An `F` in front of the code in the same block (`L X+50 F600 M128
F900`) is the path feed and is scaled; the `F900` is not. The tool list leaves such a word out
of its feed range too, and so do the inspector's *Feed* row and the hover: the feed in force
stays the feed of the path.

**A stored feed number is not a feed.** On an Okuma machining centre one digit without a
decimal point, `F1` to `F9`, picks a feed stored on the machine. It is left as written and
reported, and no result is written as one. The Tool list shows such a number apart from the
feed range (`stored F5`), and Statistics and Time does not time a move at one: it counts it
under *Not estimated*. Address arithmetic on `F` leaves such a number too, and writes a result
that would land on one digit with a point (`F5.`), which the control reads as a feed.

**A dwell is not a feed.** In a dwell block the `F` word is a time — Okuma `G04 F2`,
Sinumerik `G4 F2` — so it is never scaled and not counted as a feed rate; the summary says
how many dwells it left as written.

**Cycles written as calls.** A Sinumerik cycle such as `CYCLE85(…)` or `CYCLE95(…)` carries
its feeds as arguments. They are listed and left as they are. A tapping cycle written that
way stands in a block of its own and has no `F` of its own; the one that can take its lead
from the feed in force (`CYCLE840`, tapping with a compensating chuck and no spindle
encoder, where the feed is the speed times the pitch) leaves that feed exactly as written,
wherever it stands, and says so — and while `MCALL` repeats such a call after every move,
every feed written in between is left too. If your call takes the lead from its own
arguments, scale that feed by hand. A cycle that always takes its lead from its arguments
(`CYCLE84`, `CYCLE99`) changes nothing about the feeds around it.

Feed *mode* is tracked as it goes, out of the dialect's own code database rather than out
of a table in the command: on the Fanuc mill that is `G93`/`G94`/`G95`; on a Fanuc lathe
`G98`/`G99` in G-code system A and `G94`/`G95` in system B; on an Okuma `G94`/`G95`; on a
Sinumerik `G93`/`G94`/`G95`, and there `G96`/`G97` (per revolution) and `G961`/`G971` (per
minute) switch the feed unit too. On a Fanuc lathe, a feed inside the finishing profile of
a `G71`–`G73` roughing cycle is an ordinary feed and is scaled like one; on an Okuma, `G71`
and `G72` are thread cycles and their `F` is a lead. **Fanuc `G63`** (tapping mode) is a
mode of its own, not a cycle: while it is in force — until `G61`, `G62` or `G64` — the
feed is a lead and is left, exactly as inside a tapping cycle.

**An Okuma `E` word that no code of its block, or the cycle in force, declares as a
parameter is reported and left.** LAP's high-speed bar turning cycle makes `E` a contour
feed only inside a finish-contour definition, and `E` can also be a lead or a dwell
elsewhere on this control — reporting it is the one reading that is safe everywhere.

**The limits are compared against real values.** If gEdit can work out what a feed is worth
on this document's [machine](machines.md), your limits and thresholds are compared against
that value, and a feed that has to be clamped is written back in the form the word was
written in. If it cannot — a feed whose reading depends on a machine nobody chose — the
feed is still **scaled** and simply not compared, and the run says which ones those were.
The summary names the machine it worked with, or says that none was chosen and the
dialect's defaults were assumed.

**With a selection, the whole program is still read.** The selection only says which lines may
change. Every feed in it is treated as in a run over the whole program: a `G95`, a `G96` or a
tapping cycle set higher up is in force, and a feed that a `CYCLE840` below the selection takes
as its lead is left as written and reported. The run tells you what it inherited from above, as
an ordinary note on its first line. This holds however long the program is.

**A tap that writes no `F` runs at the feed in force, and that feed is left as written too.**
`S500 M3` / `G1 Z5. F625.` / `G84 X0. Z-10. R2.`: the thread is cut at `F625.`, so the command
leaves it and lists it with the line of the tap (*1 feed of a tap left as written*). It is one
word in the program, so the other moves that run at it keep their feed as well: write the tap an
`F` of its own when you want to scale them. A feed that another `F` replaces before the tap is
scaled. What a tap takes when it writes no `F` comes from the control's manual:

| The tap | The feed in force |
|---|---|
| Fanuc `G74`, `G84` on a mill, `G84`, `G88` on a lathe; Okuma mill `G74`, `G84`; Sinumerik `G63`, `CYCLE840` | is the tap's feed, left as written |
| Klartext `CYCL DEF 206` with `Q206=AUTO` | is not used: the `F` of the `TOOL CALL` is the tap's feed and is left, also when the cycle is defined in a label and runs behind the call |
| Klartext `CYCL DEF 2`, the older tapping cycle with a compensating chuck | is not used: the `F` in sub-block 2.4 is the tap's feed and is left |
| Klartext `CYCL DEF 207` (`Q239`), `CYCL DEF 17` and `CYCL DEF 18` (the pitch in sub-block 17.3 or 18.2), Sinumerik `CYCLE84`, `G331`, `G332`, Brother `G77`, `G78`: the pitch stands in the cycle | is not used, scaled like any other |
| the taps of Haas, Mazak (milling and series T) and the Okuma lathe, Brother `G74`, `G84`, Okuma mill `G272` to `G284`, Fanuc `G63`, `G84.2`, `G84.3` | gEdit does not know: left as written, and the finding says so |

**A thread that writes no `F` keeps the feed in force the same way**, on every control.
`G99 G1 X0. Z5. F1.5` / `G32 Z-10.`: the thread can be cut with `F1.5` as its lead, so the command
leaves it and lists it with the line of the thread (*1 feed at a thread left as written*). This
covers the threading moves and cycles whose `F` is the lead (`G32`, `G33`, `G76`, `G92` on a
lathe, the Okuma `G31` to `G35`, `G71` and `G72`, Brother `G392`). A Mazak thread with its lead
under `E` and a Sinumerik `G33` with its lead under `I`, `J` or `K` take nothing from the feed in
force, so it is scaled. The `F` of a Sinumerik `G34` or `G35` is the change of the lead: at such a
block without an `F` the feed in force is left too. So is the one at a `G36` of a Fanuc lathe with an
arc (`I`, `K` or `R`) and no `F`: a setting of the control makes this code a thread.

The way to the tap or the thread is the one described [under the speeds](#scale-spindle-speeds):
jumps, calls and the active cycle are followed.

### Scale spindle speeds

The same, for `S`. Leaves alone, and reports, speeds written as a variable and — unless you
ask — speed limits and the speeds of other spindles.

**A tap's speed is left as written, and reported, like its feed.** Feed and speed are tied
by the thread's pitch, so scaling one without the other cuts a different thread. This covers
every speed word of a tapping block — a tapping code of the block itself, a modal tapping
cycle in force (Fanuc `G84`, Sinumerik `G331`…), a tapping mode in force (Fanuc `G63` until
`G61`/`G62`/`G64`), a modal call of a tapping cycle while it repeats (`MCALL CYCLE840`), or a
tapping cycle a keyword or word defines (Klartext `CYCL DEF 207` and the older 2, 17 and 18,
DIN/ISO `G207`) while a call of the database's `cycle` group that starts nothing runs it (`CYCL CALL`, `M99`, `M89`; a later `CYCL DEF`
under the same keyword, such as another parameter set of 207, does not end it) — plus, for a
tapping block with no speed word of its own, the speed in force there. The run counts these speeds and reports "N tapping speeds left as
written"; threading keeps the old behaviour, scaled with a warning, because it is not a tap
in the database's own reading. On **Mazak series T** a thread keeps its speed as well: the manual ties the axes to the spindle
there.
When such a program starts more than one spindle, has a part for each turret, or writes an `S`
beside an `M` code gEdit does not know, gEdit cannot tell which `S` a tap or a thread runs at; it
then leaves and lists every one it could be. **Okuma's `G84` and `G88`, and the Fanuc lathe's `G74`,
also keep their speed**: these numbers are a tapping cycle on a machining centre or a mill, even
though on a lathe they are LAP or a face-pecking cycle, and the pitch ties speed to feed there too.
A speed-only block under a modal tap — `S900` with no move — is treated as an ordinary speed and
scaled, and counted as the last speed written, so the next tap that runs with no `S` of its own
still leaves the right one.

On a **Sinumerik program that switches to the ISO dialect** (`G291`) the command does not run:
*G291 in line 20 switches this program to the ISO dialect, and gEdit reads its speeds in the
Siemens language only.* The `G84` behind the switch is no code of the Siemens language, so the
command would not see the tap. As with the commands that need positions, a selection above the
`G291` still runs. A speed in it that is still in force at the `G291` is left as written, with a
warning, because a tap in the ISO part may run at it; a speed that another one replaces before
the `G291` is scaled. The command also refuses a program with an ISO part above its first `G290`.

**Constant surface speeds** (`G96`) are a three-way choice like the per-revolution feeds:
**Also scale constant surface speeds**, automatically, yes or no. Under `G96` the `S` word
is a surface speed in metres or feet per minute, not revolutions per minute, so scaling it
is a different decision from scaling an rpm — and one you should make deliberately.
**Automatically** scales them on a turning dialect, where nearly every cut is one, and
leaves them alone, and reports them, on a milling one. On Sinumerik, `SVC=` and `SVC[n]=`
follow the same choice: the tool's cutting speed on the master spindle, or the spindle the
index names.

**A Klartext cutting speed is read too.** `VC:120` (behind `FUNCTION TURNDATA SPIN VCONST:ON`)
is the cutting speed of the tool, a constant surface speed like `SVC=`: it follows the
**Also scale constant surface speeds** choice. *Automatically* leaves it alone on the milling
Klartext profile and says so (*VC:120 is the cutting speed of the tool (VC), so it is not
scaled.*); with *yes* it is scaled (`VC:120` at 120 % is `VC:144`), and the `VC:` stays.

**A speed limit is not a speed.** The `S` of the block that clamps the top speed for
constant surface speed — `G50 S` on a Fanuc lathe in G-code system A and on an Okuma,
`G92 S` in system B, `G26 S` on a Sinumerik — is left alone by default and reported, and so is a clamp written as a word of its own (`LIMS=3000`,
`LIMS[2]=1800`). In such a block every speed word is a limit, the ones for other spindles
included (`G26 S3000 S2=2000`). Which code or word that is comes from the dialect's code
database and profile, so the command is right on every dialect without knowing any of them.
The Sinumerik `G25 S` is the **lowest** speed, not a clamp: it is never scaled, with "Also
scale spindle speed limits" or without it, and it is still counted as a limit left as written. A word
with an index — `S[2]=500`, `LIMS[2]=1800` — belongs to the spindle the index names: it is
never the main spindle's speed in force and never the main clamp.

**Other spindles are left alone unless you ask.** On a Sinumerik program, gEdit's main
spindle is spindle 1: a plain `S` while spindle 1 is the master (the default, `SETMS`, or
`SETMS(1)`), and `S1=`, are scaled by default; on a Fanuc lathe or an Okuma the master
spindle's plain `S` is scaled the same way. A speed written with an address of its own —
`SB=2000` for a driven tool, `S3=2400` for spindle 3, `S[SPI]=2400` for the spindle whose
number is in `SPI` — is reported and left, and so is a plain `S` while the program has made
another spindle the master (`SETMS(2)` on a Sinumerik, `G141` on an Okuma — the sub spindle
question there still needs the project's answer), because the command cannot tell which
spindle is your main one otherwise. **Also scale other spindles** scales them with the rest.
The `S` of a dwell is never a speed (`G4 S2` waits two spindle revolutions), and neither is
a word the dialect lists as an angle (the start angle `SF=` of a thread). An `S` that belongs
to a code of its block is left as written too, and said: the `S90` of `M19 S90` is the angle
the spindle stops at on some controls, not a speed. Only an `S` written behind the code counts.
On a Sinumerik `M19 S=45` is the same angle, and so is the `S45` of `S45 M1=19` when spindle 1 is the
master spindle.
On an Okuma machining centre an `S` from `G297` to `G296` is a position of the spindle: it is
left as written and reported, the Tool list keeps it out of the speed range, and Program checks
does not compare it with the top speed.

**A speed behind a variable that the same block sets** (`#1=5 S2000`, `V1=5 S2000`, `R1=5 S2000`) is
left as written, with a warning: no manual says that the control reads both in one block. The speed
above it may then still be in force, so a tap below keeps both. Scale Feed Rates does the same with a
feed (`#1=5 F300`), and the Tool List names the word instead of listing it. A variable that the
block only reads (`X#1 S2000`) changes nothing.

**Cycles written as calls** carry their speeds as arguments (the tapping speed of
`CYCLE84(…)`); they are listed and left as they are.

A value written with a Klartext decimal comma is scaled and written back with its comma,
like a feed.

Defaults to whole numbers, which is what nearly every control wants.

**With a selection, the whole program is still read**, as for the feeds: the selection only says
which lines may change. Select the line `S500 M3` alone, and when a tap below the selection runs at
that speed, it is left as written and listed with the line of the tap, exactly as in a run over the
whole program. When another `S` replaces it before the tap, it is scaled. When a thread below the
selection is cut at a speed the run changed, the warning stands on the line of the thread.

**A thread cycle that is defined first and called later** (Klartext `CYCL DEF 830` to `832`, DIN/ISO
`G830` to `G832` and `G86`) is cut at the speed in force at the call. When that `S` stands behind the
definition, the warning stands on the line of the call and names the cycle with its line. A cycle that
is called at several speeds gets a row for each, and from four on one row for all of them. A cycle
that the program never calls gets none, unless the program can come back to another one that may call it.

**Jumps and subprogram calls are followed**, for the speeds and for the feeds. With `S500 M3` /
`GOTO100` / `S900` and the tap at `N100`, the tap can run at `S500`, so `S500` is left as written.
Both the value and the active cycle are followed along the ways the program can take:

- a tap in a subprogram or a label, called with or without a repeat count (`M98 P100`,
  `CALL LBL 1 REP 3`, `TAPSUB P3`), and every return of it. With a count, an `S` or `F` at the end of
  the subprogram is the one the tap runs at in the next pass
- a cycle that is called in the main program and taps at the positions of a subprogram, or the
  other way round
- a modal call of your own subprogram (`G66 P9010`, `MCALL TAPSUB`, `MODIN OTAP`): it runs at the
  positions behind the call, so an `S` or `F` written there is the one that counts. When a
  subprogram switches the modal call on and returns without switching it off, the values behind its
  call are left as well
- the Klartext pattern cycles `CYCL DEF 220`, `221` and `224` (DIN/ISO `G220`, `G221`, `G224`): they
  run the cycle defined before them on their own, without `CYCL CALL` or `M99`
- a jump to the program start (`GOTOS`), also behind an `IF`
- loops, `REPEAT`, `REPEATB`, `CALL BLOCK`, `RET("LABEL")`, a skipped block, and an `M99` that
  starts the main program again

When a drill and a tap share one hole pattern in a subprogram, the drill's speed and feed are scaled
and the tap's are left: at the positions, each tool runs with its own cycle.

**When another program may run the tap.** A program that ends without `M30` or `M2`, or comes back
with `M17` or `RET`, may be called by another one. If a cycle such as `CYCL DEF 207` is still defined
there, or an `MCALL` is still on, the caller can tap at the speed in force there. That speed is left
as written, and the finding says so. The manuals we read do not say whether the cycle is still
defined behind the return. A `G84` that is surely still on at an `M99` counts the same way: the
speed in force at the `M99` is left. Where the `G84` only may still be on (its `G80` stands in a
skipped block), the speed is scaled, and a finding on the line of the return says so. A label or a subprogram behind the program end of the same
file goes back to its call (`LBL 0`, `M99`, `RET`, `RTS`), and only what runs behind that call counts.

**When gEdit cannot tell where a jump or a call goes** (`GOTO#1`, `M98 P#1`, `CALL NAME1`, a computed
label, a block number that is not in the file), a tap may be there. The speed or feed in force at it
is left as written when the file has a tap that it can reach, directly or through a further call,
and the finding names the jump or the call. A condition is not worked out: both ways count. So now
and then a value is left that no tap runs at. The finding says "is the speed in force" when the
program runs straight on to the tap, and "can be the speed in force" when the way there goes through
a jump, a call, a condition or a skipped block. You can change such a value by hand. A program with so many jumps, calls and skipped blocks that gEdit cannot follow it to the end
keeps the values it could not judge, and the finding says that.

**A program in another file is not read.** When the program calls one (`M98 P100`, `M198 P100`,
`CALL PGM`, `TAPSUB`) and a value that was scaled is in force there, one warning on the line of the
first call says so: *M98 P100 calls a program or a part that is not in this file. S500 (line 2) was
scaled and is in force there. In what it calls, a tap or a thread that writes no S of its own runs
at the new speed: check it by hand.* It names only
values that can be in force at that call, and counts the other calls of this kind. A program that
writes its own `S` and `F` is not affected. An interrupt program (`M96 P9010`) gets a warning of
its own, because a signal can start it at any time. A Sinumerik cycle that gEdit does not know
(`CYCLE899(…)`) is named as such, because it may tap. Scale Feed Rates and Address Arithmetic on `F`
say the same for the feed.

**A Klartext cycle that gEdit cannot read** (`CYCL DEF 380` of the machine builder, `SEL CYCLE`, a
program as a cycle with `CYCL DEF 12`, an unknown `G` of a DIN/ISO program) may be a tap as well. The
speed or the feed is changed, and one warning on the line of the first call names the cycle and the
value that is in force there. Check it by hand.

**Which spindle taps.** A tap runs at the speed of the master spindle. Where the program names
it (`SETMS(2)` on a Sinumerik), the speed of that spindle is left and the others are scaled as
usual. The `SETMS` is followed along the same ways: when it stands in an `IF`, the tap can run with
either spindle, and both speeds are left. With `S1=600 M1=3` / `S1000` / `SETMS(1)` both stay as well:
the machine data decides which spindle is the master at the start, so `S1000` may be a speed of
spindle 1 too. Where the program does not name it, and more than one
spindle has a speed (`S500 M3` / `S2=1000 M2=3` / `CYCLE84(…)`, or a second `S1000 P2` on a Fanuc
control), each of these speeds is left as written and the finding says why.

On a **Fanuc lathe** and in the **Mazak milling** dialect the machine builder starts the other
spindles and the driven tools with `M` codes of his own, and all of them share the word `S`. The
same number means something else on every machine: `M203` is the second spindle on one lathe, the
milling spindle on a Mazak series T and the turning spindle on an Integrex e. With `S500 M3` /
`S1000 M203` / `G84` gEdit cannot tell which of the two speeds the tap runs at, so it leaves both,
and the finding names the `M` code. With more than three such speeds there is one finding for all, at
the first of them: it lists the codes, the taps and the speeds with their lines. If you describe the
codes in [a code file of your own](profiles.md), gEdit knows them. The same holds when an `M` code stands in a block of its own.
The speed of a spindle that `M5` has stopped before the tap is scaled. An `M` code beside the start of the main spindle (`S500 M3
M41`) changes nothing, and a program that starts only one spindle has only one speed for its tap.
A profile of your own that extends one of the two does the same. For another machine of this kind,
write `"addresses": { "sharedSpindleWord": true }` in its profile.

On **Mazak series T** gEdit knows the codes, but not which `S` a spindle takes when it starts again
without one, so there too every speed the tap could run at is left: the last `S` written for that spindle, and the
last one written for another spindle.

**Speeds of more than one spindle are scaled together** where all of them are written with `S`. The
run then says once which they are: *The speeds this run scaled belong to more than one spindle:
S400 in line 1 (the main spindle) and S2000 in line 2 (the milling spindle).* To scale one spindle
only, select its lines.

On an Okuma lathe `G77`, `G78`, `G107` and `G108` tap with the main spindle
and its `S`, and `G178`, `G179`, `G184` and `G298` with the driven tool and its `SB=`.

### Tool list

One row per tool, in order of first use: the tool, the comment that describes it, the line
of its first call, how many times it is called, and — unless you switch it off — the range
of feeds and speeds each tool is used with. Click a row to jump to the call.

On a Fanuc or Okuma turning program it lists the **turret stations**, and an extra column
shows the offsets each station was called with (`01, 11`) — so a station used with two
different offsets is one row and tells you both. On a Fanuc lathe, `T0100` (and, with no
machine, the five-digit `T12000`; on a 3 + 2 machine `T12300`), which cancels the offset rather
than changing the tool, is not a call, unless the block also writes `M6` (`M06 T21000` loads
tool 21); a `T` in a machining block with a three-digit `G` code (`G183 Z-5. T5 F20`) is not a call
either, and the list says so when it names another tool. Without an axis word (`G180 T0202`) the
list cannot know whether the block calls a tool: it says that it cannot read the tool there, and
the feeds and speeds behind it are in no tool's row; on an Okuma, `T0100` is station 1 with offset 00, and only station `00` (`T0001`) is
no tool. A six-digit Okuma `T010203` is nose-radius set 01, station 02 and offset 03, and the
`T` of `G73` and `G74` only switches the offset; beside another cycle code (`G180 T0202`) the list
says that it cannot read the tool. On an Okuma lathe with a tool changer the
words `TL=`, `TD=` and `TS=` are calls too; `TG=`, `TDG=` and `TSG=` call a tool group, and
the list then warns that it cannot name the tool, as it does for a `T` and a `TL=` in one
block ([dialects.md](dialects.md#the-okuma-osp-lathe-profile)). A Sinumerik `T` carries no offset, so its
list has no such column. On a Fanuc mill, `T0` followed by `M6` is an unload — no tool T0 —
even when the two are on separate lines.

On Heidenhain DIN/ISO every `T` word is a call, with no `M6`, except in a tool definition
(`G99`), a preselection (`G51`), `G62` and `M124`. `TOOL CALL "NAME"` in turning mode is a call too. A `T` in
the name of a file or a table, in a text or in an operand of the PLC is no tool.

On an Okuma machining centre the tool is the `T` in the `M06` block, or the last one before it;
a `T` alone only prepares the next tool.

On a Brother program the tool is the `T` in the `G100` or `M6` block, or the last one before it.
`L` in that block names the tool after it, so a later change without `T` is that tool; `L0`
unloads.

On Fagor it is the `T` in the `M6` block, or the last one before it. A tool change in a stored text
(`"NAME"`), in a called part or by `#ROTATEMZ` is not followed; one row in the results says where the
first one stands and how many more there are.

On a Sinumerik milling program the tool is the `T` before `M6`, or, on a machine set to
change the tool by `T` alone, every `T`
([Machines](machines.md#sinumerik-diameter-programming-and-the-rest)). A Klartext
`TOOL CALL "END MILL 10"` with the name at the end of the line, or with a digit straight behind it, is read like one with more
words behind it; a tool number with more than one decimal is read as its whole number.

A Klartext `TOOL CALL` of the tool already in the spindle, written with no axis, is a speed
change rather than a second call: only a `TOOL CALL` that names a different tool, or names
the axis (a possible sister-tool swap on the same number), counts as a change and moves the
list on.

A range of constant surface speeds shows its unit and the code that set it, `220 m/min (G96)`
or `150 m/min (G961)` (`ft/min` in an inch program); a range of spindle speeds in rpm carries
no mark. A feed after a Sinumerik `G931` is a travel time and is left out of the feed range
with a note.

A speed or feed written **before** the turret indexes (`G97 S1500 M03`, then `T0202`)
belongs to the new tool: a value counts for the tool that moves next. Only a tool that has not
moved since its own call keeps what stands behind that call (`T5 M6`, `S500 M3`, then `T6 M6`:
the 500 is the speed of T5). A call, a repeat and a cycle count as a move, because they may cut
with the tool in use. Where gEdit cannot know that (a jump, a `G200` or `M200` of the machine
builder, a Sinumerik name such as `PART1` that may be a program or a statement), the list gives the value to neither tool, and a line under the table names it. A dwell is
in no range,
and neither is a driven tool's `SB=` or a numbered spindle's `S3=`: the speed column is the
plain `S` of the main spindle, so a driven tool shows no speed of its own. On Sinumerik and
Fagor an `S` beside `M19` is the angle the spindle turns to and no speed (on Sinumerik also `M19 S=45`
and `S45 M1=19`); one with the number of
a spindle (`M19 S2=45`) is named under the table.

The `S` and `F` of a macro call (`G65 P9010 S600`, `G66`) are values for the macro and no speed or
feed of a tool: they are in no row. One line under the table says how many such blocks there are
and where the first is. A `T` in such a call is a value for the macro as well: it is no tool of the
list, of the program map or of a later `M6`. Between `G66.1` and `G67` every word of every block goes
to the macro; the list, the scale commands, Address Arithmetic and the reports leave these blocks out.

A speed or feed by a parameter or a calculation (`S#5`, `SQ5`, `S=R5*2`, `F#5`, `FQ5`, `F=R5`) has a
value only when the program runs. It is not in the range, and a line under the table names it, one
line for the speeds and one for the feeds of a tool.

A range is in one unit: the one the control starts in — per revolution on a lathe, marked
`/rev` — or, for a tool with no value in that unit, the one it has (`/tooth` and `surface`
are marked as well; per minute and rpm carry no mark). A value in another unit is left out
of the range and listed under the table, and so are thread pitches and speed limits. A
Klartext value written with a decimal comma is read and shown the same as any other.

A tool named in quotation marks is a name, whatever it is made of: `T="007"` and tool
number 7 are two rows, and a name keeps its zeros and, when it is all digits, its quotation
marks.

Where the description comes from is a parameter — the dialect's rule; the end of the call
line, else above, else below; or only the lines above, the lines below or the end of the
call line — and a numbered tool without one takes it from a tool list comment elsewhere in
the program (`(T5 D12 FLAT END MILL)`), the first such line for each number. Another
parameter decides whether the list writes `T1` or `T01` (as the first call wrote it);
`T01` and `T1` are always the same tool.

The tools of an ISO part in a Sinumerik program are not read: one row names its lines
([Sinumerik in ISO mode](dialects.md#sinumerik-in-iso-mode)).

If a program has `T` words but no tool change at all, the list says so rather than coming
back silently empty. On a milling dialect that usually means the program is really a turning
program opened with a mill profile — switch the dialect in the status bar.

**On a program with channels** (a machine with [channel settings](channels.md)), and a
program that holds several channels in one file, the rows are grouped by channel. A
**Channel** column comes first, and the summary names the channels. A channel that has
several sections gets its rows from all of them, in program order. A tool called on lines
that belong to no channel (a shared subprogram, for instance) is listed last, under
**Outside the channels**; with no such tool there is no such group. With **one file for each channel** the list is for the
file in front of you. The summary names its channel and says that the others are separate
runs. A single list over several channel files is not possible, because a command sees one
document ([Channels in a script](#channels-in-a-script)). A program without channels gives
the list described above, unchanged.

### Program checks

Lists what a program does that the control or the machine will not like, before the
program goes to the machine. It changes nothing: the result is a table in the **Results**
panel, one row per finding, in line order, with the line, the check, a severity and the
finding. Click a row to jump to the line.

**Jumps, loops and calls.** Check Program reads the program from top to bottom. A finding that
rests on something further up is then checked against the ways the program can run: jumps (`GOTO`,
`IF`), loops, blocks with `/`, and calls of a program or a label in the same file. It goes only
where it is sure that no run brings that state to the block; in doubt it stays as it was written.
Where the state comes from another line than the last one written, the finding names that line. So
an `M5` that a `GOTO` always jumps over gives no *cut while the spindle is stopped*, and a
subprogram that starts the spindle counts at the place where it is called. This holds for the
checks of the spindle, the tool change in a cycle, the offset cancel, the speed after tapping, the
speed clamp, the thread under surface speed, the codes refused in a state, the cycle call and the
modal call. A condition is not worked out: both ways count. The limits:

- A problem that exists only on the way of a jump is not found: `G41`, a jump over the `G40`, and
  then a code the control refuses under compensation.
- What a program in another file does is not known (`M98 P100` without `O100` in the file, `M198`,
  `CALL PGM`, `CALL SELECTED PGM`, a Sinumerik `L100` or the name of a subprogram). Behind such a
  call nothing is said about the spindle, the cancelled tool offset, the modal cycle, the defined
  cycle and the speed clamp until the program sets them again, unless the call itself can be
  skipped (`/M98 P100`). On a Fagor a call that can be skipped counts like any other. A word of the control (`WORKPIECE`, `GROUP_BEGIN`) is no such call, and
  `SEL PGM` runs nothing yet. Radius and length compensation, frames, tool centre point control
  and a modal call (`MCALL`) are taken as the program left them.
- A call that does not say which program it runs (`M98 P#1`) may run any program in the file. Such a
  program is checked as one that is started by itself too, so a finding in it stays.
- Some branches and calls are not followed. A program with one of these is checked as it is written,
  from top to bottom:
  - Fagor: `$IF`, `$GOTO`, the loops, and a part called with `LL` or `#CALL`
  - Fanuc: `IF … THEN` over several blocks with `ELSE` and `ENDIF`, `LGOTO` and `LBL[…]`
  - Fanuc and Mazak: `M98 P2 Q#1` or `M98 P2 H#1`, where the program or the block it starts at is a
    variable
  - Okuma: `WHILE […] DO1` … `END1`
  - Sinumerik: `GOTOS`, `EXECSTRING`, and `CALL BLOCK` with labels that are not in the file

  The same holds for a program with so many calls that following them would take too long.
- For a frame or a code in force it is only asked whether a run comes from a line that switches it
  on. Whether another way cancels it in between is not checked, so such a finding may stay without
  need.
- After a tapping move that sets the speed to zero (`G331`, `G332`), a finding on the first cut
  stays even where a jump leads to another cut.
- Which cycle a cycle call runs is taken from the last definition written above it, also where a
  jump leads past that definition.
- For a selection the lines above and below it are read too. Where the document is too long for
  that, the selection is checked as it is written.

It is **a reading of the text, not a simulation**. It does not know where the tool is, what
the stock looks like or whether the tool fits the hole; it finds what a program says about
itself that cannot be right. A check that cries wolf on a correct program is worse than no
check, so each one is driven by the dialect, the code database and the machine, never by a
guess about what your post usually writes, and where a check cannot judge it says nothing
rather than flag every line.

| Severity | Means |
|---|---|
| **Error** | The control refuses the program, or it is broken where it stands: an unclosed comment, a `G70` target that is not there, code after the end |
| **Warning** | Almost certainly not what was meant: a cut with the spindle stopped |
| **Info** | A list you asked for (every stop), or a reading to confirm (the machine reading, lower case) |

Every check is a tick box on the form, all on; clear one and its rows go. A check whose
data the dialect does not have is not run; the general checks run on every dialect.

| Check | Severity | What it finds |
|---|---|---|
| **Program frame** | error, warning | A program that runs into the next start marker or the closing `%` with no end code; code after the end or after the closing `%`, which never runs; the end written twice; a tape with only one `%`. Also a file that stops short: a Klartext program with no `END PGM` (also when it has an `M30`), or with an `END PGM` that names another program than its `BEGIN PGM`; a Sinumerik main program (`.MPF`, or no header) that has no `M30`, `M2`, `M17` or `RET` anywhere. One row, on the last line. A Sinumerik subprogram (`.SPF`, `_SPF` or `PROC`, or a file whose first line is a commented subprogram header `;%_N_<name>_SPF`) is not judged, because it may end at its last block; nor is an untitled document, a main program whose last block is an unconditional jump (`GOTOB`, `GOTOF`, `GOTO`), or the data section of an archive (`%_N_<n>_<m>_MPF`, `<m>` not 0) On Brother, a list of `M98 P…` calls behind `M30` is allowed. On Heidenhain DIN/ISO: a program with no last block (`N99999999 %NAME G71 *`), also when it has an `M2` or `M30`, or whose last block names another program. In a file with several Heidenhain programs each one is checked, not only the last. The last block may have any number, or none. |
| **Spindle** | warning | A cut while the spindle is stopped (the row names the code that stopped it; a Klartext `L` with no coordinate word is no cut, and the words of a cycle definition written behind a bare `L`, such as `L CYCL DEF 32.1 T0.05`, are not read as a move), or a cut before the program starts a spindle. The second is reported only in a program that starts a spindle somewhere, because a subprogram runs under its caller's spindle |
| **Spindle after tool change** | warning | The first cut after a tool change with no spindle start in between. Only on a machining centre, whose tool change stops the spindle; a turret does not. On a Brother with a turning spindle the tool change stops only the milling spindle: after `M142` and `M303` the turning spindle runs on. `M141` and `M142` each stop the other spindle, and in a subprogram nothing is said until the program shows which one is selected. On a Heidenhain the call of a cycle that starts the spindle itself (17, 18, 207, 209, 241; DIN/ISO `G85`, `G86`, `G207`, `G209`, `G241`) needs no `M3`. Neither does one of a cycle whose spindle gEdit cannot follow: a program as the cycle (cycle 12, `G39`, `SEL CYCLE`), a cycle of the machine builder (300 to 399), turning by interpolation (291), measuring the machine (238), and every other cycle number gEdit does not know as a machining cycle. After those, and after a spindle orientation (`M19`), nothing is reported until the next `M3`, `M4`, `M5` or tool call. A cycle that works where it is defined (probing cycles, 239, 800, 801) leaves the cycle defined before it for the next call |
| **Tool change in a cycle** | warning | A tool change while a modal cycle, or a modal call such as `MCALL` or Klartext `M89`, is in force |
| **Pass repeated** | warning | Fanuc lathe, G-code system A or B: a block that moves nothing while a single pass (`G90`, `G92`, `G94`; system B `G77`, `G78`, `G79`) is in force. The control runs that pass again in such a block: an empty block, a line with a comment only, a block with only `M`, `S` or `T` words, a block with only an `F` word or only a modal `G` code (`G40`, `G97`, `G99`, `G96 S200`). A blank line counts as an empty block. A dwell (`G04`), a one-shot code (`G50 S`, `G28`) and a block with a word gEdit does not know do not. Not checked on an Okuma, whose fixed thread cycles `G31` to `G33` are not run again by a block without a move. Write `G00` or `G01` first. |
| **G-code system** | warning | Fanuc lathe: a block written the way G-code system C writes it (`G70` or `G71` alone for inch or metric input, `G20`, `G21` or `G24` with a position and a feed). gEdit reads systems A and B only, so the check says once per program that the program may be written in system C. It is a hint in this check and not a choice of the machine: gEdit has no system C to choose, so it cannot say so when the file is opened |
| **Offset cancel** | warning | Lathe: a cut after a lone tool word that cancels the offset (`T0100`) and before the next tool call |
| **Speed after tapping** | error | Sinumerik: a cut after leaving a tapping move that sets the speed to zero (`G331`, `G332`) with no new speed |
| **Speed clamp** | warning | Constant surface speed with no spindle-speed limit earlier in the program (once per program) |
| **Spindle speed limit** | warning | A spindle speed above the top speed set for the machine, or a speed clamp (`G50 S`, `LIMS=`) above it. Needs the machine's **Top spindle speed** (Motion and limits, [Machines](machines.md#motion-and-limits)). See below |
| **Travel** | error, warning | An absolute axis position outside the travel set for the machine: an error in machine coordinates; a warning, once per axis, when the positions in work coordinates span more than the travel. Needs the machine's **Travel**. A block with `M92` on a Heidenhain is not compared: its positions count from a point the machine builder set. See below |
| **Thread under surface speed** | warning | A thread cut under constant surface speed (once per stretch of it) |
| **Refused in this state** | warning | A code written in a state the control refuses it in. Examples: `G28` or `G53` under tool centre point control, a tilted working plane under compensation or inside another frame, a Heidenhain tool call (`TOOL CALL 5`, `TOOL CALL "DRILL"`, `TOOL CALL Q5`, `T5`) while `M128` or `FUNCTION TCPM` is on (not when a `CALL LBL`, a `CALL PGM` or a jump stands between the two: gEdit does not follow it here), or Klartext `M91` in the same state, Sinumerik `G75` under radius compensation, Okuma `G140` under constant surface speed, Okuma `M100` while radius compensation (`G41`, `G42`) is on. Some codes are refused only with certain words. On a Brother: a corner (`,C`, `,R`) under scaling (`G51`), a spiral or a cone (`G2`, `G3` with `L` or `Q`) under scaling or a mirror (`G51.1`), `G10 L2`, `L20`, `L98` and `L99` under both when `P` names the work offset in use; also `G17` to `G19` while a rotation from an earlier block is on |
| **Missing word** | error | A code whose block lacks the word the control needs with it: Klartext `PLANE` without `MOVE`, `TURN` or `STAY`, Okuma `G96` without `S`. Not on a line your machine's channel settings count as a wait code: a wait such as `M198` written without `P` is judged by the Channels settings, not here |
| **Alone in its block** | error | A code that has to stand in a block of its own does not: Fanuc `G53.1` and a `G65` macro call (its arguments may follow it, nothing may stand in front), Okuma `M110`. Not on a wait-code line of the machine's channels either |
| **Rigid tapping** | error | A speed word or a move between the rigid-tapping call (`M29`) and its cycle, or the call inside a running tapping cycle. `M29` counts as a tapping call only when a tapping cycle follows it, so on a lathe where that M number means something else nothing is reported |
| **Cycle call** | error | A cycle call with no cycle defined before it. A Klartext definition the database does not know still counts as a definition, so nothing is reported after one. A cycle that works where it is defined is none to call: a datum shift, the contour (14, `G37`), the contour data (20, `G120`), the tolerance (32, `G62`), a DIN/ISO probing cycle. A call after only such cycles is reported |
| **Modal call** | warning | A modal call still in force at the end of the program |
| **Control language** | warning | A code that switches the control to its ISO dialect (Sinumerik `G291`), and an ISO part above the first `G290` of a program. When the program has an ISO part with blocks in it, **Travel** is left out and the report says so |
| **Profile targets** | error | Lathe: the `P` and `Q` blocks of a roughing or finishing cycle missing, or `P` after `Q` |
| **Call in a profile** | error | Lathe: a subprogram call inside such a `P` to `Q` profile, on Fanuc also `M198` |
| **Jump target** | error, warning | A jump to a block or label that is not in the program; a target written on two lines; `GOTOF` to a label above, `GOTOB` to one below. A jump to a name that no label has but that begins labels which exist (`GOTOF TOOL` over `TOOL_1_0:`) is a string variable the check cannot see, and is not reported. A target that is worked out while the program runs (`GOTOF "STEP_"<<COUNTER`, `GOTOF R10`) is not judged either. On Fagor: `$GOTO`, `#RPT` and `#ABORT` with a number or a `[NAME]`. The target of `$GOTO` and `#ABORT` needs a colon (`N90:`), a target written twice is an alarm of the control, and the target of `#ABORT` may stand above the main program. A part called with `LL NAME` that is not in the file (`%L NAME`) is an error too; a name with a folder, a name in a parameter and a name that differs only in upper and lower case are not judged. On a Heidenhain, Klartext and DIN/ISO: a call or a repeat (`CALL LBL 4 REP 3`, `L4,3`) or a jump (`FN 9` to `FN 12`, `D09` to `D12`) to a label that stands nowhere in the program; a label set twice; a call of or a jump to label 0. A label from a parameter (`CALL LBL QS5`) is not judged, and nothing is said where a label name differs only in upper and lower case |
| **DO and END** | error | Loop numbers outside 1 to 3, an `END` with no `DO`, loops that cross, a `DO` never ended. On Fagor the check is called **$ words in pairs** and looks at `$IF`, `$SWITCH`, `$FOR`, `$WHILE` and `$DO`: an end with no beginning, a pair that is never closed, pairs that cross, `$ELSE` or `$CASE` in the wrong place. `$IF … $GOTO` in one block needs no `$ENDIF`. It runs on whole programs only |
| **Words in a block** | error, warning | Two speed words or two tool words in one block; more M codes than the control takes (Okuma: eight; Heidenhain: four, or two when the machine says so). Two `T` words with an `M6` (`N20 T7 T8 M6`, the tool in the spindle and the one to fetch) are fine on a milling profile. An Okuma machining centre takes the last of two `T` words and ignores the first, so there `T1 M6 T2` is a warning that says which tool goes into the spindle. The words of a message are fine too |
| **Tool word** | warning | A tool word the machine's tool-word format does not describe, and tool words of different lengths in one file. Only where the machine itself states the format. An Okuma machine set to *Three-digit offsets* states it, so a six-digit `T010101` is reported there: it is no tool change under that reading |
| **Program name** | error | A program name that shares its block with other words |
| **Sequence name** | error | A sequence name or block number with no space or tab behind it |
| **Digits** | error | A word with more digits than the control stores (Fanuc: eight), once converted to increments, under every reading the machine or the presets allow |
| **Machine reading** | info | A dimension word without a decimal point whose value depends on how the machine reads numbers, see below |
| **Tape marker** | error | A `%` inside a comment, which ends the program when the tape is read in. Not on Klartext, which has no tape marker: `; INPUT 50...150 %` is fine |
| **Comment** | error | A comment opened and not closed on its line. On Fagor also a `#COMMENT BEGIN` with no `#COMMENT END` behind it, and an end with no beginning |
| **Brackets** | error | Brackets or quotes that are not balanced in a block, or a `)` with no `(`. An unclosed string or `[` runs to the end of its line, so a comment behind it is read as part of it: *a string is opened with " and not closed on its line*, *a [ is opened and not closed on its line*, and on Sinumerik *a ( is opened and not closed on its line* |
| **Lower case** | info | Lower-case addresses outside comments and strings, on a control that reads upper case. Not on Fagor: the manuals do not say whether it reads lower case |
| **Characters** | warning, error | Characters outside ASCII outside comments (warning); blocks longer than the control takes (error) |
| **Stop** | info | Every program stop and optional stop, as a list |

**Small things that are not findings.** `F MAX` written apart is the rapid word `FMAX` and
not a feed. A thread cycle that carries a tool word starts the cycle, and `G80 T2 M6` ends
it, so neither is a tool change inside one. The blocks that describe an Okuma LAP shape are
not cuts.

**The decimal-point finding.** **Machine reading** names the words whose value depends on how
the machine reads a number without a decimal point
([why that matters](machines.md#why-it-matters-the-number-without-a-decimal-point)):

- With a machine whose numbers are **increments**, one row per such word says what it is
  read as on that machine ("0.050 mm on machine 'Lathe 2'") and what it would be with a
  point.
- A feed without a point follows the machine's **Point-less feeds** ([Machines](machines.md)):
  the row says what the feed is on that machine, also when that is another step than for the
  lengths. The feed of a tap is left out while the feed is per minute.
- With a machine that uses **calculator-type input**, or an Okuma **unit system**, no row:
  the machine reads every literal one way.
- With **no machine**, the rows list the readings of the dialect's presets, the assumed one
  first. On Fanuc that is one row per number without a point; on Okuma it is one row for
  the whole program, because every number there depends on the unit system. The report
  says "No machine chosen" and the way out is to choose one.

It is information and not a warning, so that a post which writes no points does not drown
the report. The tool direction `I`, `J`, `K` under Fanuc `G43.5`, `G41.6` and `G42.6` (until
`G49` or `G40`) is a count that every machine reads alike, so it is not read as a length and
gets no row.

**The machine's limits.** Spindle speed limit and Travel read the **Limits** of the machine
([Machines](machines.md#motion-and-limits)) and nothing else: no machine, or no limit set,
and they say nothing, like every check whose data is missing. Where a machine is chosen but
lacks a value the program needs (no top speed for a spindle it uses, no travel for an axis it
positions), the report says so once in a note instead of guessing.

- **Spindle speed limit** compares a speed in rpm with the top speed of its spindle: the
  plain `S` word with the main spindle's, `S2=` and the like with their own, and a clamp
  above it. A speed under constant surface speed is no rpm and is not compared; neither is
  a dwell's number of revolutions. Where the dialect has a code for rpm (`G97` on Fanuc), a speed written before the program says which unit it is in is read as rpm, and its
  row says so. A dialect with no such code (Klartext, where the speed is always rpm) has no
  such row. The control would hold the spindle at its top
  speed or stop; the check names what you wrote.
- **Travel** compares an absolute position with the lowest and highest position of its
  axis. A word in machine coordinates (`G53`, `G28`, `SUPA`, `M91`) is an **error**: the
  control will refuse it. The work offset of a word in work coordinates is not known, so one
  position says nothing: it may be fine. What can be told is the **span**. If the lowest and
  the highest position of an axis in the program are further apart than the travel of that axis,
  no work offset brings them all inside, and the check gives one **warning** for the axis, on the
  line where the span first grows past the travel. The message names the lowest and the highest
  position with their lines. A
  position is converted to the unit of the travel. On a lathe, the travel of **X is a
  diameter**, as the program writes it. Incremental words, words the machine reads
  differently, positions under a tilted or turned frame or tool centre point control, and the
  blocks of a contour definition are not compared; a stretch where the distance mode is not
  known is compared only where the program sets it, and a note says so.

**A selection** is read together with the lines above it, so the spindle, the cycle and the
other state at its first line are right. Some checks need the whole program, the program
frame and the jump and profile targets among them, and the report says so in a note when
you run on a selection.

**What it does not check, and why.**

- Okuma `G136` alone in its block, and the first blocks after `G137`: the manual states
  them for ending a conversion, and a post may write `G136 M109`; no rule says
  that is wrong.
- A code a Heidenhain TNC 640 refuses (`M104`, `FN 15`, cycles 1 to 6): which codes it
  refuses depends on a setting of the control generation, which the machine configuration
  does not have.
- The two-turret rules of Okuma (the `P` codes, `M100`, the spindle commands at a `P` code): a
  two-turret program is two channels, and
  [Check Wait Codes](channels.md#the-okuma-p-codes-and-m100) judges them.
- The Fanuc lathe's `G69` ending a tilted plane instead of `G69.1`, and `G53.1` standing
  directly after `G68.2`.

**Long reports are cut at 5,000 rows.** Errors are kept first, then warnings, then
information; what is kept stays in line order, and a note says how many were left out. An
error on the last line of a very long program is still there.

**It takes time on a long program.** Reading the program and following the modal state are
most of the cost. Program checks, Extents and Address arithmetic ask for 300 seconds, which
wins over `Settings ▸ Scripts ▸ Script timeout`; a run that takes longer is stopped and
changes nothing.

### Extents

The smallest and largest value of every axis, for the whole program, for each work offset
and for each tool. Also a table in the **Results** panel; click a row to jump to the line
of the largest value. It reads the program and changes nothing.

| Column | |
|---|---|
| **Where** | The program, a work offset (`G55 (line 14)`), a tool inside it (`G55, T2 (line 15)`), or a machine position |
| **Axis** | `X`, `Y`, `Z` and the rotary axes. On a **turning** dialect the X column is `X (diameter)`, see below |
| **Min**, **Max** and their lines | In the program's units, rounded to 0.0001 mm (0.00001 inch, 0.0001 degree) |
| **Not resolved** | How many positions of this axis in this scope could not be worked out |

Everything is in **effective values**: a word is converted by the way the machine reads
it, so a program that switches between millimetres and inches does not mix the two, and an
incremental move (`G91`, `U`/`W` on a lathe, a Klartext `I` prefix, a Sinumerik `IC()`) is
added to where the tool was. **Arcs count**: the largest and smallest values on a circle
are found from its centre or radius in the plane in force, so the bulge of an arc is in the
range and not only its end point.

**One X column on a lathe.** Every `X` is turned into a diameter, so a program that
switches between diameter and radius programming (`DIAMON`, `DIAMOF`) never mixes the two
in one minimum or maximum. A word written as a radius counts double. The message above the
table says which mode the program starts in and where that came from: the dialect, the
machine, or the program. A milling dialect keeps a plain `X`, in which a diameter word
counts half.

**Machine positions** (`G28`, `G30`, `G53`, `M91`, `M92`, Sinumerik `SUPA`) are listed in
rows of their own and never enter a range: they are places on the machine, not on the
part. The axes they moved are in an unknown place afterwards, which matters to a later
incremental move.

**Tool centre point control.** Under `G43.4`, `G43.5`, `M128`, `FUNCTION TCPM` or `TRAORI`
the `X`, `Y` and `Z` are the tool tip in the workpiece, and they are in the ranges.

**Work offsets and shifts.** A change of work offset starts a new group. So does a shift
written over it (a local shift `G52`, `G92`, Sinumerik `TRANS`), and the group is named for
both (`G54 + G52 (line 8)`), because the positions after it are in another system than
those before. A speed clamp such as `G50 S2000` is not a shift. Offsets that differ only in
their number are different offsets (`G54.1 P1` and `G54.1 P2`, `G15 H1` and `G15 H2`, the
`Q339` of Klartext cycle 247); a number written as a variable starts a group of its own each
time.

**"Not resolved"** means gEdit would have had to guess, so it counted instead. The
findings under the table say which and why, once per kind:

- **No machine is chosen**, and the dialect's presets read the word differently.
- A **variable** or an expression (`X#101`, `Z+Q5`).
- A position inside a **tilted plane, a rotation, a mirror, a scaling, `TRANSMIT`, polar
  coordinates (`G16`) or polar interpolation**: its numbers are not coordinates of the
  workpiece.
- A position written while a **rotary axis that turns it stands turned**, or at an angle
  nobody knows, with tool centre point control off: it is a position of the machine's axes
  (see [the rotary rule](#rotary-axes-and-tool-centre-point-control)).
- An **incremental move from an unknown start**: the first one of a run, or one after a
  machine position, a cycle, a shift or a value that was not resolved. A Fanuc `G10 L1`,
  `L10` to `L13` writes a tool offset and no coordinate system, so the positions stay known
  after it; any other `G10` (a work offset `L2`, `L20`, or one without `L`) is a setting.
- **A cycle that [Expand Drilling Cycles](#expand-drilling-cycles) refuses**, and a cycle
  gEdit has no description of (Klartext `203`, a tapping cycle): a depth that is a distance
  from another parameter would show a place the cycle may never reach, so it is counted
  as not resolved. On Fanuc such a cycle's bottom is its `Z` word under `G90`; under `G91`
  that word is measured from the R point, so it is not resolved. A cycle that expands is not
  in this list: see below.
- **Lathe roughing passes** (`G71` to `G73`): the control works the passes out.
- An **arc it cannot compute** (Klartext `CT`, `CIP`, a centre written as a variable, a
  radius shorter than half the chord, an Okuma arc by radius `L`).
- A **code the database does not know** under the move letter, because it may hide a
  machine position or a frame.
- A **move that may end somewhere else than at its words**: tool measuring (Fanuc `G37`, on the
  lathe also `G36`), `G45` to `G48`, `G60`, `G27` and the stroke of `G81.1`.

A Klartext `PATTERN DEF` moves nothing, so its points are in no range. A call on the pattern
(`CYCL CALL PAT`) is listed as not resolved, and behind it the position is not known until the
program writes it.

Klartext polar moves are worked out from the pole `CC`; with no pole, or no radius or angle
to start from, they are not resolved. Blocks whose words are values and not positions
(`G92`, `G52`, the `X` of a dwell, `CYCL DEF 7`, `BLK FORM`) are left out of the ranges and
listed once per code.

**A single pass of a lathe cycle** (`G90`, `G92`, `G94`; system B `G77`, `G78`, `G79`)
cuts to the point it writes and goes back to where it started, so the tool stands at the
start afterwards and an incremental move of the next pass counts from there. With a taper
`R` the first move of the pass goes to the end plus `R` along the axis `R` lies along: X for
`G90` and `G92` (`R` is a radius, so twice it in the diameter column), Z for `G94`. That
taper start is in the ranges. `X`, `Z` and `R` stay for the passes that follow until a
block writes them again, a block with only `R` runs the pass again, and a one-shot code
other than a dwell or a plane code ends them. A taper that cannot be read (no machine
chosen, a variable) is counted as not resolved, and so is the taper start of a pass that
does not write `R` after a subprogram call (`M98`), a macro call (`G65`) or the start of a
second program in the file: the called program may have written a taper. Whether a `G00` or
`G01` ends them on your control is not known yet; the extents keep `R` and do not trust the
end point. A pass that carries an `I` or a `K` (the taper of the older Series 15 tape
format, or the thread taper of an Okuma `G31` to `G33`) is not read for its taper: the
start of such a pass is counted as not resolved.

**Okuma `G31`, `G32` and `G33`** are fixed thread cycles: one block cuts one pass and the
tool returns to where it started, as for the Fanuc single passes, and a block with a new `X`
cuts the next pass. Their end point is in the ranges; the tapered start is not worked out
(the sign of `I` says rising or falling on an Okuma, and the Fanuc rule for `R` does not
apply). `K` (`G31`, `G33`) and `I` (`G32`) shift the start of the thread along its own axis,
and only that axis is counted as not resolved; the start shift is read for the block it is
written in. `E` is the change of the lead. `C` is the phase shift of the start for a thread
with several starts: it is an angle and no move of the C axis, so the extents do not move
the tool for it.

**Drilling cycles reach their depths.** A drilling, peck or boring cycle that [Expand
Drilling Cycles](#expand-drilling-cycles) can write out is read the way it would be written:
the depth is measured **from the surface**, so a Klartext `200` with `Q203` and `Q201`, or
a Sinumerik `CYCLE81` with `RFP` and `DPR`, reaches the place the drill reaches. So do the
set-up clearance, the return level, every hole of a repeat count and the point of a
`CYCL CALL POS`. The extents of a program and of its expansion are the same. On **Fanuc**
under `G91`, the `Z` word of a cycle block is the depth from the R point, and the R point
is measured from the initial level, so the word is no step from where the tool stood: the
depth is worked out from the holes. `K` is the number of holes, each one the plane
increment further under `G91`; `K0` drills none and moves nothing. The two peck values do not matter here, because they shape the moves between the
R point and the bottom and never a level outside them: the extents do not ask for them.
The `R` and `Z` of a stored cycle stay where they were written, also when the program goes on
under `G90` or `G91`. A back boring cycle (`G87` on Fanuc and Mazak, `G77` on Haas and Mazak)
counts its `R` point, which lies below the part.

A call of a program in the same file by its number (`M98 P2000`) is followed, with the words
behind the program name (`O2000 G91`). Not followed, and listed: a call with a repeat count, a
program that is not in the file or calls another one, one that can jump over its first `M99`, and
one that ends with `M30`. The called blocks are read again where they stand in the file. A selection is read with the lines above it, as in the program checks.

### Expand Drilling Cycles

Replaces the drilling, peck drilling and boring cycles of a **milling** program with the
plain moves they make, so that the program can be read, checked, timed or run on a control
that does not have the cycle. For each hole it writes the rapid move to the start, the feed
move to the depth (in one go or in pecks), the dwell, and the way out. It is **all or
nothing**: if one cycle cannot be written out safely, nothing is changed and every cycle
that stopped it is listed with its line and its reason.

| Dialect | Cycles it writes out |
|---|---|
| **Fanuc mill** | `G73`, `G81`, `G82`, `G83`, `G85`, `G86`, `G89` |
| **Haas** | `G73` (with `Q`; a block with `I`, `J`, `K` or `P` is refused), `G81`, `G85` |
| **Mazak EIA/ISO**, milling and series T | none |
| **Brother** | `G73`, `G83` (with `X`, `Y`, `Z`, `R`, `Q`, `F`, `K` only), `G81` (`X`, `Y`, `Z`, `R`, `F`, `K`), `G82` (the same and `P`) |
| **Heidenhain Klartext** | cycles `200` (drilling) and `201` (reaming), called with `M99`, `CYCL CALL` or `CYCL CALL POS` |
| **Heidenhain DIN/ISO**, **Fagor** | none: the command [refuses](#the-built-in-commands) |
| **Sinumerik** | `CYCLE81`, `CYCLE82`, `CYCLE83` (with `VARI=1`), `CYCLE85`, `CYCLE86`, `CYCLE89`, also under `MCALL` |

**What it writes.** On Fanuc, a cycle block and every block that runs the cycle again
become the moves of the hole: the rapid to the position, the move to the R point, the
feed to the bottom and the way out. A word of the block that is not the cycle's (an `M`, an
`S`, a comment, the block number) stays on the first written block. `G80`, `G98` and
`G99` stay as written, and the next block that needs the feed or the motion mode the cycle
left in force gets it written back. A block that moves on its own whatever the mode in force
(Fanuc `G28` and `G53`, Sinumerik `G74` and `G75`) does not get it; the next block that moves
does. On Klartext the cycle definition stays as written (it
does nothing without a call) and the call is replaced by the moves; the program is
renumbered from there to `END PGM`, because Klartext numbers every block. On Sinumerik
the `CYCLE…(…)` line becomes the moves; under `MCALL` the positions stay and the moves follow
each, and the `MCALL CYCLE…` line itself leaves. A motion code (`G0`, `G1`) is written only
where the mode in force is not the one the move needs, moves follow the distance mode in
force (`G90`/`G91`), and a number is written the way the cycle writes its own words. A
computed number gets the decimals of the longest word of the cycle. Nothing is rounded: a
value that does not fit its word refuses the cycle.

**The pecks.** A peck depth is measured from the surface of the hole, which on Fanuc is the
R point, in Klartext `Q203` and on Sinumerik the reference plane. A negative `Q` in `G73` or
`G83` is read without its sign on Brother, as its manual says; on Fanuc and Haas, whose manuals
do not say it clearly, it is refused. Two values of a
peck cycle are settings of the control and not of the program: how far a high-speed peck
cycle (`G73`) pulls back between pecks, and how far above the last depth a deep peck cycle
(`G83`) comes back down at rapid. The form asks for both. They are **prefilled from the
machine's Motion data** ([Machines](machines.md#motion-and-limits)) and you can change them
for the run. A program with such a cycle and an empty field is refused.

On Fanuc milling (the 0i-F Plus has it) the program can write this value itself, as `,D` in a
`G73` or `G83` block that drills: `G83 X10. Y10. Z-20. R2. Q5. ,D1.5 F100.`. It then counts in
place of the form's value, for this hole and the ones that follow until `G80` or a motion code,
and the form's value is not asked for. The block is refused when `,D` is 0 or below, when it
stands in a block that drills no hole, and when the cycle code changes (`G73` after `G83`) and
the new block does not write `,D` again: the manual does not say what the control does then.
Statistics and Time, the extents and the Backplot read `,D` the same way.

The field **Units of the peck values** (mm or inch) says in which unit the two values are
written. It is prefilled from the machine's units in Motion data. When the unit differs from
the unit of the program at the cycle, the values are converted (by 25.4, exactly). A value
that does not convert to a number the cycle's words can hold is refused, never rounded.
Left empty, the values are read in the units of the program.

**What it refuses**, each with a reason in the finding:

- **Tapping and thread cycles**, an oriented bore `G76`, a back bore `G87`, a manual-return
  `G88`, and any cycle gEdit has no description of. Klartext `203` (its full retract runs at
  its own feed) and `CYCLE83` with `VARI=0` are two of these on purpose: their moves are
  not plain ones. On a Heidenhain a call runs the cycle defined last, so an `M99` behind
  `CYCL DEF 272` is refused also when a cycle `200` is defined further up. The cycles 239,
  270, 271, 285, 800 and 801, the grinding cycles 1000 to 1002, 1030, 1032 and 1033, and the touch
  probe cycles (400 to 499, 600, 601, 1400 to 1499) work where they are defined; a call behind
  them runs the cycle defined before. After `SEL CYCLE`, 892 and a cycle number of the machine
  builder gEdit takes `M89` to go on, so every position there is refused.
- **A word the cycle does not know.** A Fanuc cycle block is refused when it carries an
  address word that is not a code, an `M`, `S`, `T` or `F` word, a block number or a
  parameter of that very cycle. Writing it out would put the stray word on a rapid move.
  Two cases are known: the `I` of the small-hole peck mode of `G83` (a mode set by an M code
  of the machine), and a `,D` on Haas or Brother, whose manuals do not have it (on Fanuc see
  *The pecks* above).
- **A return level that is only assumed.** A Fanuc cycle returns to the initial level
  after `G98` and to the R point after `G99`. If neither the program nor the machine's power-on
  codes say which is in force, the cycle is refused as *the return level is only assumed*:
  the two write different moves, and a wrong guess would put the tool somewhere else. Write
  `G98` or `G99`, or set the machine's power-on codes.
- **An unknown distance mode** for the same reason, a cycle under radius compensation, in
  another plane than XY, or in a tilted or turned frame, and a tool level that is not
  known where the cycle starts.
- **A value the cycle needs that is missing.** On Sinumerik an argument left empty is
  refused (*a value the cycle needs is not written and has no default*), although the control
  would read the empty argument as 0: gEdit does not guess on a cycle that moves a tool. A
  Klartext `201` with a retract feed `Q208` of 0 is read as the plunging feed `Q206`, as the
  manual says; a plunging feed `Q206` of 0 (a feed of 0 or less) is refused.
- **A value that is a variable or a calculation**, a value that changes how the cycle moves
  beyond its default (a feed factor, a display mode), and a value whose reading depends on the
  machine when no machine is chosen.
- **A call, a jump, a loop or a pattern while a cycle is in force.** A subprogram call
  (`M98`, `G65`, `CALL`, `CALL LBL`), a jump or a loop (`GOTO`, `IF`, `WHILE`) or a pattern
  cycle such as `HOLES1(…)` in a block that runs a cycle, or in a block under a cycle that
  stays in force (a Fanuc cycle, a Sinumerik `MCALL`, a Klartext `M89`): the control would run
  the cycle at the places the subprogram or the pattern gives, which gEdit does not follow.
- **A cycle after a subprogram call or a tool change, before the program writes its positions
  again.** The called program can leave the tool anywhere, and a tool change moves it, so gEdit
  does not use the positions from before. The same holds after a Fanuc probe move `G31` (the
  probe can stop it early) and after a Klartext label. Write the position and the level first
  (`G0 X10. Y10. Z50.`). The X and Y of the first hole after a tool change are always written.
  Where the tool change moves in its own block (Brother `G100 T1 X… Y… G43 Z… H…`), the
  positions it writes count. After Brother `M410` or `M411` write `Z` again.
- **A block that more than one way leads to** (the target of a `GOTO`, a loop, a call by block
  number, the block below one that `/` can skip). Where the level, the distance mode, the units,
  the plane, the return mode or the cycle data differ between the ways, the cycle is refused
  (`start-unknown` for a level) until the program writes it again. So it is when it takes its feed
  from above and the ways bring different feeds (`F100.`, then `/F150.`). It is also refused when a jump
  passes the block that would get back the motion code or the feed after the cycle.
- **An `R` point moved in the other distance mode** (`G90`/`G91`) while the depth is a distance
  from it (`param-unknown`). A stored cycle otherwise keeps its `R` and `Z` where they were
  written when the mode changes.
- **`G98` with a start level at or below the bottom of the hole.** The cycle returns to that
  level, so there would be no move out of the hole before the next one.
- **Blocks under `MCALL` that run the cycle without a position.** A block that writes only a
  feed or a spindle speed while `G0` or `G1` is in force, or only `G0`/`G1`, runs the cycle
  again on the control; written out, the hole would be missing.
- **A cycle below one that is not ended on every way** (`start-unknown`): the `G80`, the motion
  code or the `MCALL` that ends the cycle above the selection has a `/`, or a jump passes it. Where
  it does not run, that cycle is still on. Write the `G80` or `MCALL` again on a line that always
  runs. An operation with the same `/` on every line, from the cycle to its `/G80` or `/MCALL`, is
  fine: it is skipped as a whole. Do not turn the switch while it runs.
- **A block skip (`/`)** on the block that starts the cycle, on a line that holds cycle data (a
  definition, a Fanuc drilling-data line), on a cancel or return mode while a cycle is in force,
  or on a block that gets the motion code or the feed back from the cycle. Written out, the plain
  moves would not be skipped the same way. One case is written out, see
  *A hole that can be skipped* below.
- **A `/` in the middle of a block** (`X10. /Y20.`) that runs a cycle. Only what stands behind the
  slash is skipped, and the written lines would be skipped whole. Write the part with the `/` on a
  line of its own; take a `/` out that has nothing behind it. Above a cycle such a part counts like a line that can be skipped
  (`start-unknown`): the cycle is refused when it needs the position, the feed or the mode written
  there, until the program writes it again.
- **A position under a new `MCALL` while the one before is still on** (Sinumerik): when no hole
  was written out under the first `MCALL CYCLE…`, or when it stands above the selection, it stays
  in the program, and the control would drill it at the position as well. Cancel it with `MCALL`
  first.
- **A cycle called directly while an `MCALL` is on** (Sinumerik, `MCALL CYCLE81(…)`, then
  `CYCLE82(…)`): the control runs the cycle of the `MCALL` after every block that moves, so it would
  run it after each move written for the other cycle. Cancel it with `MCALL` first.
- **`K0` with a position** (Fanuc): the manual does not say whether the control still goes to
  the position. `K0` without a position is not refused: the control stores the values and
  drills nothing, so the block stays as written, block number and all, and an information row
  says so. The first move written after it carries `G0` and the feed, which ends the cycle on
  the control as `G80` does. A `K0` line without a cycle code of its own (`Z-20. K0`, Haas
  `L0`) below a hole that is written out is refused: the cycle has ended there, and the line
  would move the tool. Write the cycle code into it (`G81 Z-20. K0`).
  A **repeat count above 9999** is refused as well.
- **`G86` under any spindle code but `M3`.** After the stop the control starts the spindle
  clockwise again, whatever way it turned before, so `G86` is written out only while the
  clockwise spindle code (`M3`) is in force. Under `M4` it is refused (*variant-unknown*, "G86
  starts the spindle clockwise again; the program runs it counter-clockwise with M4"): check
  whether the program is meant that way. It is also refused under any other running-spindle
  code, and so it is when no spindle direction is known at the
  cycle (*value missing*, "the spindle direction in force").
- **`G85` and `G89` under `G98` with the R point above the initial level** (`G91 G85 … R5.`, or
  a high `R` under `G90`). The feed out ends at the R point, and the manuals do not show how the
  control gets from there down to the initial level. Statistics and Time does not time such a
  cycle and the Backplot does not draw it; both list it. The height behind it is not known until
  the program writes a `Z`.
- **`CYCLE85`, `CYCLE86` and `CYCLE89` with the retraction plane between the surface and the safety
  distance** (`CYCLE85(1,0,2,…)`). The cycle comes out to the safety distance first, and the manuals
  do not say what the control does when the retraction plane lies below it. Statistics and Time and
  the Backplot list such a cycle.
- **A hole behind a `G` code the code database does not have** (`G181` alone on a line under
  `G81`): the code may end the cycle or start another one. Write the cycle or `G80` again behind it,
  or add the code to your dialect.
- **`G43`, `G44` or `G49` in a cycle block.** A tool length offset in the block of the cycle
  is refused, because it changes the levels the cycle uses.
- **Levels and depths that cannot be right.** A set-up clearance or a return distance below
  0; a return level that is not above the surface; a depth of 0 and no other depth; a signed
  relative depth above 0 (the bottom would not be below the start); a missing `SDIR` on a
  Sinumerik `CYCLE86`.
- **A motion code that is not known before the cycle.** If the code in force before the cycle
  is not known, it could not be written back after it.
- **A Klartext call on a pattern** (`CYCL CALL PAT`) and a call from below the surface
  (the control would go to a safe height first, which the cycle does not give). `CYCL CALL POS`
  from above the surface is written out: the tool goes to the point of the call in the plane
  first, and a tool-axis value in the call shifts the surface of the cycle. The `F` of a
  `CYCL CALL POS` is the feed of the move to that point for **its own block only**: the next
  block runs at the feed in force before the call.
- **A selection that cuts a cycle** (its values above the selection, or blocks that run it
  below), a cycle whose mode would have to be restored below the selection, and a Klartext
  selection that does not reach `END PGM` (the blocks below would need new numbers).
  A selection may end while a `K0` block still holds its cycle, because that block stays as
  written; it is refused when a line that is written out ended the cycle or held a value the
  control still has, also one the stored cycle does not use itself (a `P` of `G82` above a
  stored `G85`): a block below the selection may count on it.

**Turning programs** are refused whole: the drilling cycles are written out on milling
programs only.

**A cycle that is still on above the selection.** The first move written in the selection then
carries `G0`, which ends that cycle on the control, and the feed is written again.

**Undo.** The program is replaced in one step, so one undo takes it back.

Under `CYCLE83` a further-peck reduction `_DAM` of 0 is read as no reduction. With
`_DIS1` at 0 the control works out itself how far above the last bottom the feed starts
again. In a metric program and a hole up to 30 mm deep, measured from the safety distance
above the surface, that is 0.6 mm, and gEdit writes the moves with it. For a deeper hole the
manuals do not agree, and for inch they give no value: such a `CYCLE83` is refused until you
write the distance into `_DIS1`. The newer arguments of `CYCLE82` (`_VARI`, `S_ZA`, `S_FA`, `S_ZD`, `S_FD`) are
accepted only when they are 0 or left out; any other value is refused until gEdit knows
what they do.

**A hole that can be skipped.** On Fanuc and Brother, and under `MCALL` on Sinumerik mill, a line
with a block skip that writes only the `X` and `Y` of one more hole is written out. Its lines
get the same `/` (or `/2`), except the last one, the move up to the return level:

```
X20.            X20.
                G1 Z-5.
                G0 Z20.
/X40.           /X40.
                /Z2.
                /G1 Z-5.
                G0 Z20.
```

The last line stays without the mark so that the tool always comes out of the hole, also when
somebody turns the switch on while the hole is drilled. With the hole skipped it moves nothing,
because the tool stands at that level already. gEdit does this only where that holds: a hole of
the same cycle was written out before, with no other move since; the return level is the same;
`G90` is in force; and the hole is one feed move down and a rapid up (`G81`, `G82`, `CYCLE81`,
`CYCLE82`, or a peck cycle that needs one peck only). A peck cycle with more pecks, `G85`, `G86`,
`G89`, their `CYCLE` forms, `G91`, and Haas (its manual does not say what a skipped line leaves)
stay refused. A line below that takes its `X` or `Y` from the skipped line is refused too.

A `CYCLE86` with a lift-off in `X` or `Y` (`RPA`, `RPO`) is refused (*start-unknown*) where that
axis comes from a line that can be skipped, or that a jump passes: the lift-off is a distance from
the hole, and gEdit writes it as a position. Write the `X` and `Y` of the hole again on a line
that always runs. Under `G91` the lift-off is written as a distance and needs nothing.

**The way out of `CYCLE86`.** The control brings the tool back to the centre of the hole
as part of its move up to the return plane. gEdit writes the move to the centre at the
safety distance above the surface first and then the rapid up to the return plane. Both
end at the same point, so the program is the same where it counts; the path between is not
the control's, so do not use the written-out moves to judge clearance beside a wall.

The expansion is also what the other commands read: the [time estimate](#statistics-and-time)
times the same moves, and [Extents](#extents) counts the depths of the holes.

### Statistics and Time

How long a program runs and how far it moves: the feed length and the rapid length per tool
(per channel where the program has channels), the tool changes, and a time estimate from
the machine's **Motion data** ([Machines](machines.md#motion-and-limits)). It opens a table
in a new document, or comma-separated values for a spreadsheet, and changes nothing. The
form takes the rapid rates of X, Y and Z (and A, B, C in degrees per minute where the
program turns them at rapid), the kind of rapid move, the top cutting feed, the tool-change
time and the two peck values; every field is prefilled from the machine and can be changed
for one run.

| Column | |
|---|---|
| **Feed length**, **Rapid length** | Always given, in the program's units |
| **Tool changes** | One per tool the program loads |
| **Feed time**, **Rapid time**, **Dwell time**, **Tool-change time** | The time of each kind; a dwell counts as written (seconds, revolutions at the speed in force, or the lines of a Klartext dwell) |
| **Total time** | The four times together |
| **Not estimated** | The blocks the estimate leaves out, with their lines |

**Never a number gEdit made up.** The lengths are always there. A time needs a value of the
machine: a rapid time needs the rapid rates of the axes that move, a tool-change time the
tool-change time. Where the machine does not give it, the cell says **not set**, a finding
names the missing value, and the total says **not set** too. A field left empty is never
replaced by a typical one. Fill the machine's Motion data in once and the form is ready.

**How a move is timed.**

- A **feed move** takes its length divided by its feed, at 100 %. A feed above the top
  cutting feed is timed at the top feed, and the message counts those moves. A feed per
  revolution is multiplied by the spindle speed in force. Under **constant surface speed**
  (`G96`) the speed follows the diameter along the move, held by the clamp in force
  (`G50 S`, `LIMS=`) or else by the machine's top spindle speed; the move is split where the
  clamp starts to hold. A move that stays at diameter 0 with neither of the two has no speed gEdit
  could take, so it is not estimated and listed. A move in inverse time (`G93`) takes 1 / F minutes. On Sinumerik `G931`
  (a feed given as the **travel time**) a block takes F seconds as written; if the length
  divided by that time is above the top feed, the move takes the length divided by the top
  feed instead.
- A **rapid move**, "Straight", moves all axes on one line at the rate of the slowest axis that
  moves: the longer, safer estimate. "Each axis at its own rate" takes the longest of
  each axis's distance divided by its rate. A rapid kind left empty is read as straight, and
  the message says so.
- A **drilling cycle** is timed move by move, the very moves [Expand Drilling Cycles](#expand-drilling-cycles)
  would write, so the estimate of a program and the estimate of its expansion agree. The two
  peck values and their units come from the form.

**Sinumerik `G70` and `G71`** set the units of the positions only: the control reads `F` in the units the
machine is set up in. With no machine chosen the estimate assumes mm for the feed and says so once, on the
line of the `G70` or `G71`. If the machine is set up in inch, the times are different. Choose the machine to
settle it. `G700` and `G710` set the units of the feed too, so they need no machine.

**Not estimated.** A block the estimate cannot time is never guessed: it is counted with its
line, in the table and as a finding. The kinds: a cycle the control works out the passes of
(the Fanuc lathe `G71` to `G73` and their contour blocks, a multi-pass thread cycle), a
thread, a Klartext free contour (FK), a cycle called on a pattern, an Okuma LAP block,
a move that may end somewhere else than at its words (Fanuc `G37`, `G45`),
a feed per tooth, on Mazak series T a dwell under `G99` (it counts spindle turns) and a feed per
revolution when it is not sure whose speed is in force, a subprogram call, a jump or a loop (each block counts once and is not
followed; the same detector as the expansion's, so it also covers `CALL LBL`, `CALL PGM`,
`PCALL`, `EXTCALL`), a move of a rotary axis without its rate, a cycle gEdit has no description of or
whose holes it refuses (the block is named by the reason the expansion gives, and a block under a
cycle that stays in force, such as a feed alone under `MCALL`, by that cycle), a peck cycle
without its peck value, a move whose start or end is not
known (the first move of an axis, or the first after a move to a machine position), a feed
move whose feed cannot be read, and a dwell whose time cannot be read. A **dwell** that
cannot be read in a drilling cycle leaves out
that dwell only: the moves of the holes are still counted.

**Block skip.** A block with a block skip (`/`) is timed like any other: the estimate is for a
run with the block skip **off**. If you run with it on, skipped blocks do not run and the
real time is shorter by what they take.

**The estimate is a lower bound**, and the message says so: it counts 100 % feed and rapid
override, no acceleration, no time to read a block and no look-ahead. A real cycle time is
longer, and longer still by what the listed blocks add. Use the figure to compare two
versions of a program or two tools, or to see roughly what a program costs, not to quote
a cycle time.

**Channels.** A program with channels is reported per channel. The channels run at the same
time, so the message names the longest channel's time and never adds the channels up.

**A selection** is read together with the lines above it, as in the program checks.

### Address arithmetic

Adds, subtracts, multiplies or divides the **written values** of the addresses you choose:
the part sits half a millimetre higher, so every `Z` moves; a flipped sign; a scale. It
replaces the text as one undo step and ends with a message that says what it changed and
what it left, so read the message.

| Field | |
|---|---|
| **Operation** | Add, Subtract, Multiply, Divide |
| **Value** | For add and subtract, in the program's units (millimetres or inches; degrees for a rotary axis). For multiply and divide, a plain factor. A factor of 0 is refused |
| **Addresses** | The words to change: `X Y Z U V W A B C I J K R`. `G`, `M`, `N`, `O` and `T` are never offered. Default `Z`. When multiplying both axes of the plane, add `R` if your arcs are written with a radius: then the radius is scaled with the positions. Without `R`, a block with an arc radius is left as written and listed. A shift never changes an arc radius |
| **Arc centres** | Also change the centre words of the chosen axes: `I` with `X`, `J` with `Y`, `K` with `Z`. *Automatically* means no for add and subtract, where a centre is a distance from the start point on most controls, and yes for multiply and divide |
| **The X value is** | On a turning dialect only: whether the value is a diameter or a radius. Each `X` word is converted by the mode it is written in, so a Sinumerik program that switches `DIAMON` and `DIAMOF` moves right. On a milling dialect the value is a plain coordinate: a radius word moves by it, a word read as a diameter by twice it |
| **Decimal places** | *As written* keeps the decimals each value had and adds what the result needs, at most four; or 0 to 4 |

**On `F`, the feed a tap runs at is left as written.** That is the `F` of the tapping block, and
the feed in force at a tap that writes none, by the same rules as in [Scale feed
rates](#scale-feed-rates), with a selection too. It is listed with the line of the tap (*1 feed a
tap runs at*): multiplied on its own it would cut a different thread. The `F` that a thread writes as its lead
(`G32 Z-10. F1.5`) and the feed in force at a thread that writes no `F` stay for the same reason.

It never guesses what a number is worth. Each word's value is read the way **the
machine** reads it ([Machines](machines.md)) and the result is written back in the word's
own form: a point stays a point, and a word without a point stays a whole number of
increments, rounded half away from zero and reported when it had to round. A change too
small for the form of its word rounds back to the value the word had: the word stays, a
*rounded* row says so, and the message begins *Changed nothing: 1 word rounded back to the
value it is written with* (`F200` plus 0.01 on an IS-B lathe stays `F200`). With **no
machine chosen**, a word whose value depends on the machine is left as written and listed,
unless every preset of the dialect would write the same result. A count or a number that
belongs to a code (the repeat count `K` or `L`, the `P` of a subprogram call) changes only
when its address is chosen without an axis or an arc centre; beside them it is left as
written and listed. The same holds for an angle a code writes under a letter that is no axis (the
`R` of Haas and Brother `M19`, `RS=` of an Okuma machining centre, the `A` of an Okuma lathe
taper): it is listed as an angle. A dwell or a block number changes only when you choose its
address.

**The tool direction is not an arc centre.** On a Fanuc mill, `I`, `J` and `K` under `G43.5`,
`G41.6` or `G42.6` are the direction of the tool, not the centre of an arc, and they stay so
in the blocks that follow until `G49` or `G40` ends the mode, also when those blocks do not
write the code again. A multiply or divide leaves them as written, even with the arc-centre
option on, and says so with a note (*… a parameter of G43.5, not an arc centre*); scaled,
the tool would tilt. After `G49` or `G40` the same words are arc centres again and are
scaled with the end point as before. Only the three words are read this way: the `Q` of a
modal `G83` under `G43.5` is still a length.

Examples: `Z1000` minus 0.5 is `Z500` on an increment machine (IS-B) and `Z999.5` on a
calculator-type one, and is left with no machine; `Z10.` becomes `Z9.5` on all three. On an
Okuma machine with 10 µm units, `Z1000` minus 0.5 is `Z950` and `Z10.` minus 0.5 is
`Z-40.`.

**Multiply and divide treat a distance like a position.** An incremental move is scaled
too, whatever the distance mode, and so are the cycle positions on a scaled tool axis. What
would be left unscaled while the positions around it are scaled is refused: a coordinate
shift or set written with a chosen axis, and, when the tool axis is chosen, a cycle that
writes a length parameter of its own (a peck depth `Q`, Klartext `Q201`, Sinumerik `SDIS`).
A Fanuc lathe cycle `G71` to `G76` is never scaled in part, on any axis: a multiply or
divide of a linear axis refuses (*not scaled*) a block of it that writes a length of the
cycle other than zero, and a block that scales its end point. Its blocks are left as written
and listed.

**Arcs need both axes of their plane.** Scaling one axis of the plane and not the other
would turn an arc into an ellipse, which no arc code can write: the centre or the radius no
longer fits the end points. So a multiply or divide that scales `X` but not `Y` (in the XY
plane; on a lathe `X` but not `Z`) leaves every arc block as written and lists it (*not
scaled*), and so does a block that writes a centre word `I`, `J` or `K` (the lathe chamfer
`G1 Z-10. I2.` too). While the plane is not known, all three axes count. Scaling `Z` alone
under `G17` leaves the arcs in the XY plane alone (a helix keeps its circle), and one factor
on both axes of the plane is fine, a lathe's diameter `X` included.

**The radius of an arc** (`G2 X… Y… R…`, Klartext `CR … R`) is scaled only when you choose
`R` **and** both axes of its plane are scaled. Without `R`, a multiply or divide of an axis
of the plane leaves such a block as written and lists it, because scaling the end point
alone would change the arc. With `R` chosen and neither axis of the plane scaled (only `Z`,
a helix), the radius is left and listed as a value of the arc; with only one of them scaled,
the block is left (above). A shift (add or subtract) never changes a radius: with `R` chosen
it is left and listed. A Sinumerik radius `CR=` and an Okuma radius `L` are always left and
listed under a multiply or divide of the plane.

**What else is left under a multiply or divide.** A size is not a position, so a multiply
or divide of its axis leaves what carries it as written and lists it (*not scaled*), as long
as the size is written and not 0:

- **The sizes of a cycle:** the side lengths, diameters, corner radii and stock sizes of the
  Klartext cycles 208, 225, 232, 240, 251 to 258 and 262 to 267, the sizes of the Sinumerik
  `CYCLE61`, `CYCLE70`, `CYCLE71`, `CYCLE72`, `CYCLE76` to `CYCLE79`, `CYCLE90`, `CYCLE93`,
  `CYCLE801`, `HOLES1`, `HOLES2`, `LONGHOLE`, `POCKET3`, `POCKET4`, `SLOT1` and `SLOT2`, and the taper and chamfer
  of the Okuma thread passes `G31` to `G33`. The cycle is left with every call of it. They
  would be right only for one factor on both axes of the plane, and gEdit does not decide
  that for you.
- **The taper of a lathe pass:** the taper `R` of `G90`, `G92`, `G94` (system B `G77`, `G78`,
  `G79`) lies along X (turning, threading) or Z (facing). The control keeps `X`, `Z` and `R`
  for the passes that follow, so the passes from the code until the next move are left
  together, as one series. A taper written in an earlier pass still counts for a later
  straight pass.
- **Corner and arc words:** Klartext `CHF`, `RND` and `CR`, Sinumerik `CHF=`, `CHR=`, `RND=`
  and `CR=`, the Fanuc arc radius `R`, and Okuma's `L` radius, chamfer and round. Choosing
  `R` scales a corner `R` (`RND R2`) as asked, and an arc radius as above.
- **Fanuc corner words:** the optional chamfer and rounding at the end of a move (`,C`, `,R`,
  and the angle `,A`), and on a lathe the chamfer and the rounding of a straight move
  (`G1 Z-10. R2.`, `G1 Z-10. C2.`). A block that writes one is left and listed when an axis
  of the plane is scaled. On a lathe a `C` word counts too, since a setting of the control
  decides whether `C2.` is a chamfer or a move of the C axis. A shift keeps them and moves
  the block.
- **`RNDM=`:** a Sinumerik `RNDM=2` rounds every following corner until `RNDM=0`, so every
  block that moves in between is left.

**The approach and the departure** (Klartext `APPR` and `DEP`) are not the contour: their
length `LEN` and their radius `R` say how the tool gets onto the contour and off it. A
multiply or divide of the plane scales their end points and keeps `LEN` and `R`, with a
warning row: *LEN15: a size of APPR LN, kept; check the approach fits the scaled contour.*
The summary counts them (*approach or departure sizes*). An approach on an arc (`APPR CT`,
`APPR LCT`) is an arc too: with only one axis of the plane scaled it is left (above).

A shift never changes any of them. Words that are feeds, smoothing distances or counts
(`ADIS=`, `ADISPOS=`, `FRC=`, `FRCM=`) are kept by every command.

**A tool offset is no shift.** A Fanuc `G10 L1` and `L10` to `L13` write a tool offset and
set no coordinate system, so they do not stop Translate, Rotate and Mirror. `G10 L2` and
`L20` (work offsets), a variable for `L`, and on a lathe a `G10` without `L` still do.

#### What a Z shift moves in a cycle

A drilling cycle holds absolute positions on the tool axis that are not axis words: the
`R` plane of a Fanuc `G81`, Klartext's `Q203`, the Sinumerik `RTP`, `RFP`, `DP` and `FDEP`.
Moving every `Z` and leaving those would move the surface and not the hole. So **a shift of
the tool axis moves them too**, while the plane in force is the one the tool axis stands
across (`Z` in the XY plane); in another plane, or one that is not known, the cycle is
refused.

| Dialect | What moves with `Z` |
|---|---|
| Fanuc mill | The `R` plane of `G73`, `G74`, `G76`, `G81` to `G89` (absolute under `G90`; under `G91` it is a distance and is left) |
| Klartext | `Q203` of cycles 200 to 209, 240, 241, 251 to 253, 256 to 258, 262 to 265 and 267 |
| Sinumerik | `RTP`, `RFP` and `DP` of `CYCLE81` to `CYCLE89` and `CYCLE840`, and `FDEP` of `CYCLE83` |

A call argument and a Klartext `Q` are absolute positions and move under `G91` as well.
The other parameters of those cycles are reviewed and left. A shift of `X` or `Y` does not
touch them: they are `Z` coordinates.

An **empty** Sinumerik argument counts as 0 on the control (`CYCLE81(10,,2,-10)` has its
reference plane at 0). A shift of `Z` cannot move it without writing a number there, so such
a call is left as written and listed (*cycle with an empty position on the tool axis*).
Where the depth can be given two ways, the one you wrote counts: `CYCLE81(10,0,2,,5)` leaves
the absolute depth `DP` empty and gives the depth `DPR` from the reference plane, which
follows the moved reference plane, so the call is moved. The same holds for `FDEP` and
`FDPR` of `CYCLE83`.

The `R` of a Fanuc drilling cycle is its `R` plane even when the last move before the cycle
was an arc (`G2 … R10.`, then `G81 … R2.`): it moves with `Z`. A block that writes a
drilling cycle and an arc code together is left as written.

A cycle and the blocks that run it are **moved in one piece, or not at all**: a modal cycle
and its positions, a Klartext definition and every call of it, an `MCALL` and its
positions. If one member cannot be moved, every member is left, and the row names the line
of the first refused one ("part of the same cycle as line 12"). A cycle that starts above
your selection cannot be moved from a selection, so its blocks inside the selection are
left and the row says why.

On a selection, an add or subtract of the tool axis leaves a word cycle that **starts before
any edited tool-axis word of the selection** unchanged, with a warning (`cycle-level-outside`):
its level comes from the lines above, which are not moved. Multiply and divide are not
affected.

#### What it refuses, and lists

A block it cannot judge is **left as written and listed, never shifted in part**: a shift
that moves the surface around a cycle but not the cycle scraps the part. There is one row
per refused block, with the block as written and the reason in plain words.

- **A machine position**: `G53`, `G28`, `G30`, `M91`, `M92`, `SUPA`. A place on the
  machine, not on the part.
- **Inside a frame**: a tilted plane, a rotation, a mirror, a scaling, polar coordinates
  (`G16`), `CYCLE800`, `G68`, and on a Sinumerik also `ROTS`, `AROTS` and `CROTS` (a rotation
  by solid angles), `TOFRAME` and `TOROT` with their `X`, `Y` and `Z` forms (the coordinate
  system turned along the tool) and `PAROT` (turned with the workpiece). A bare `ROT` or
  `TRANS` ends the first group, `TOROTOF` the second and `PAROTOF` the third. The numbers there are not the part's coordinates. A frame
  that is closed again (`G69`, `G15`, `PLANE RESET`, `CYCLE800()`) ends it, and so does a
  Klartext cycle 19 or `PLANE SPATIAL`, `PROJECTED` or `EULER` with every angle at zero, and a `CYCL DEF 19.1` that names no angle.
  A Fanuc mirror ends axis by axis: `G50.1 X0.` after `G51.1 X0. Y0.` leaves the mirror in `Y`,
  so the frame ends only when each mirrored axis is named, or with `G50.1` alone.
- **A block the program also reaches in another way** (`other-way`): a jump, the next pass of a
  loop, a call or a block that may be skipped (`/`) brings the program there with another distance
  mode, plane, unit, diameter reading or cycle. When it comes there inside a frame (a jump over
  the `G13.1`) or with a turned rotary axis (`B` turned at the end of a loop), the row gives that
  reason. Each row names the line the program comes from. This holds for a selection too: the
  lines above and below it are read.
- **A rotary axis without tool centre point control**, see the next section.
- **A cycle it has no role for**: every Okuma cycle (but the change points `XA=`, `XB=`, `ZA=`, `ZB=` of the LAP code `G84`: they move with their axis, `X` as a diameter, while the mode is known to be absolute) and every lathe cycle but the Fanuc
  drilling cycles `G83` to `G89` (their `Z`, and `X` for `G87` to `G89`, move with a shift; the
  `R` is a distance from the start level in system A and is left (on a machine set to the
  *Series 15 format* it can be an absolute position, parameter 5102 bit 6, and Translate says
  so in an information row), and in system B it can be
  absolute or incremental, so a block with `R` is refused there) and the multiple repetitive
  cycles `G70` to `G76` (their contour blocks and end points are moved,
  and their depths, allowances, the relief `R` of `G74` and `G75`, the taper `R` of `G76`, and
  counts are left as written **and listed** as values of the cycle), a Fanuc `G65` that hands a
  chosen address a number, a Sinumerik or Klartext cycle the database has not reviewed, and
  **a call it does not know that has a number among its arguments** (`CYCLE60(…)`, a
  subprogram `MYSUB(10)`), since its depth could be an absolute position nobody described.
  A call with no number (`MYSUB`, `CYCLE832()`) is not a cycle with positions and is not
  touched. **Every call of a program** (`M98`, `L100`, `CALL LBL`) gets a warning when the run
  changed something: the called program is changed only where its lines are part of the run.
  Positions under a call that runs after every move (`G66`, Okuma `MODIN`,
  Sinumerik `MCALL L100`) are left as written, and so is a drilling cycle with a probe move
  `G31` inside it. The Sinumerik milling cycles `CYCLE61`, `POCKET3`, `POCKET4` and `SLOT1`, the turning cycle `CYCLE95` (its contour is
  elsewhere) and the
  Klartext cycle 254 are known, but their points in the plane are positions of their own that a
  shift cannot judge, so such a call is refused with *has positions of its own*.
- **An FK contour point**: the absolute points of a Klartext FK contour (`P1X`, `P1Y`, `P1Z`,
  `P2X` … `P3Z`, and the circle centre `CCX`, `CCY`) are **left as written and listed with a
  warning** — *CCX+50: an absolute point of an FK contour; gEdit does not move it. Check the
  FK contour.* — when you shift or scale the axis they belong to, while the ordinary moves
  around them move. The summary counts them (*N FK contour points*). Look at the FK contour
  yourself before it goes to the machine.
- **A cycle with positions it cannot move**: Klartext `CYCL CALL POS` (its tool-axis
  position acts as a second datum shift on top of `Q203`, so moving both would move the hole
  twice) and `CYCL CALL PAT` (the points stand outside the block), and the points of
  `CYCLE800`. The definition is refused together with its call.
- **A mode argument** other than empty or 0 (`_AMODE`, `_DMODE`, `_GMODE`, `_AXN`), and a
  block that writes a drilling cycle and an arc code together (`G2 G81 …`).
- **An empty Sinumerik position on the tool axis** under a shift of `Z`, see above.
- **Another plane than XY**, or one that is not known: the tool axis is then not `Z` for
  sure.
- **A variable or an expression** where the shift would move a cycle position, or an axis
  word of a chosen address written as one inside a cycle block (`Z#101` under `G83`).
- **A pole and the moves around it, or an arc whose centre cannot be moved with its end
  point**, see "The Klartext pole and arc geometry" below.
- **A distance mode that is not known**: nothing before the block says `G90` or `G91`.
  Adding to an incremental word would add the offset twice, so a position word (an axis, its
  incremental twin, an arc centre, `R`) is moved only while the mode is known to be absolute.
  A feed, a dwell, a count or another word that is not a position does not depend on the
  mode and changes in any: `F200` plus 10 is `F210` under `G90`, under `G91` and with no
  distance mode written. A program that never writes `G90` falls under this
  unless the machine says what the control starts in
  ([Machines](machines.md#the-power-on-distance-mode)).
- **A code the database does not know** under the move letter (a `G` code), in a block it
  would otherwise change: it may be a machine position or a frame. A code it does not know
  in a block with nothing to change is listed once, as a note, with the number of blocks.
  A code it does not know above a selection does not stop the run; the first changed block then
  carries the same warning as for [Translate, rotate and mirror](#selections).

Words it leaves inside a block it does change are listed too, at information level: an
**incremental** word (`G91`, a lathe `U`/`W`, a Klartext `IZ`); a **variable** or an
expression (Okuma `X=V1+2`, Sinumerik `X=R1`); a **code whose words are values** (`G92`,
`G52`, `G10`, `CYCL DEF 7`, `TRANS`); a **count** reached through the arc centres; and a
word whose reading **depends on the machine**; and a **value of a cycle** of a chosen address
(the depths, allowances and taper of a Fanuc lathe cycle, which are not positions). A count
still changes when its address is chosen without an axis or an arc centre (`K` of `G83`). A word
that gEdit cannot tell from the name in front of it (the `Z5` of Okuma `X=DIA1Z5`, written
without a blank) is left too, as a warning (`word-unread`), and so
is a word behind a variable that the same block sets (`#1=5 G1 Z5.`, `V1=5 Z5.`, `R1=5 G1 Z5`): no
manual says that the control reads both in one block. A Sinumerik `Z=AC(3.25)` is an absolute
position and is moved; `Z=IC(2)` is an incremental distance and is left.

A word that is no position of the chosen axis is never changed, whatever its letter. With the
address C chosen, the phase shift `C` of an Okuma thread cycle `G31` to `G33` is an angle, not
a move of the C axis, and stays as written.

At most 500 rows are listed, and the message says how many more there were. Its last
sentence names the machine ("Machine 'Lathe 2': numbers without a point are increments of
0.001 mm; X is a diameter.") or says "No machine chosen: words whose reading depends on the
machine are left alone."

#### Rotary axes, and tool centre point control

A rotary axis that is turned changes what a `Z` word means: with `B` at 90 degrees, a move
along `Z` is a move along the workpiece's `X`. So a chosen linear word is **refused while a
rotary axis that turns it stands turned, or may, and tool centre point control is off**. A
rotary position stays in force after the block that wrote it, so the blocks behind it are
refused too.

- **Under tool centre point control** (`G43.4`, `G43.5`, `M128`, `FUNCTION TCPM`,
  `TRAORI`) the numbers are the tool tip in the workpiece, whatever the rotary axes do. A
  shift there is right and is made. Tool centre point control is not a frame and does not
  stop a shift.
- **Which axis turns which**, by the usual convention: `A` and `B` turn `Z`, `B` and `C`
  turn `X`, `A` and `C` turn `Y`. On a lathe `C` does not turn `X`, so a lathe `Z` or `X`
  shift is not stopped by it.
- **An axis at zero is not turned.** An axis the program first writes as 0 stays out of the
  way. An axis first written to a value other than 0 counts as unknown from the start of
  the run up to that line, and so does an axis the program moves by an expression or an
  incremental move. An axis the program never writes does not exist for it.
- **On a machine position** (`L A0 C0 M92`) a literal 0 is zero, so a program that parks
  its axes at 0 on the machine does not lose its whole three-axis part.
- A cycle's tool-axis positions under a tilt are refused as well. The row says "moves B
  together with Z" when the block writes the turning axis itself.

A rotary position written without any frame (`G0 B90.` and then plain 2D moves) is judged
like any other block. On a table whose axis is not the shifted one, check such a program
by hand.

#### The Klartext pole and arc geometry

A shift on `X` or `Y` has to move **the pole** `CC` together with the points around it, or
the polar moves and arcs would be drawn about the old centre. An absolute `CC X+50 Y+50`
moves with the axes of the plane; an incremental `CC IX+10` is left. The pole and the moves
around it up to the next pole (`C`, `LP`, `CP`, `CTP`) are refused **together** when a pole
word is a variable or has no value, the plane is not known, or the run multiplies or
divides (the polar radii would stay). A shift of `Z` alone leaves the pole alone.

Arc centres written as absolute coordinates move with the end point: Sinumerik `I=AC(…)`,
`J=AC(…)`, `K=AC(…)` and the `CIP` intermediate point `I1=`, `J1=`, `K1=`. An arc whose
centre cannot be computed (`I=AC(R1)`) or cannot be changed while the end point is, is
refused.

A Klartext value that changes sign is written without its plus: `Z-2` plus 5 becomes `Z3`.
That is the editor's number format for the dialect, not something this command chose.

#### Not covered yet

The Sinumerik milling cycles `CYCLE61`, `POCKET3`, `POCKET4`, `SLOT1` and `SLOT2` and the
Klartext cycle 254 are refused as a whole because their positions in the plane have no role in
the database (a Z shift would otherwise move the depth and leave the positions). `CYCLE72` is
refused for the same reason: the contour it mills is named by its first argument and lies in a
subprogram or another part of the program, where the call cannot judge it. Klartext cycles
251 to 253, 256 and 257 move together with their call like cycles 200 to 209 under a shift (a
multiply or divide leaves them because of their sizes, see above). A Klartext cycle the
database still lacks does not replace the earlier definition in the modal state, so address
arithmetic refuses it with its calls. The fix for this is database content, not the command.

### Translate

Moves the path by a shift in X, Y and Z: the part sits 12 mm further along the table, or
a second vice takes the same program. It replaces the text as one undo step and ends with a
message that says what it moved and what it left, so read the message. It works on every
built-in dialect, milling and turning.

| Field | |
|---|---|
| **X shift**, **Y shift**, **Z shift** | The shift per axis, in the program's units (millimetres or inches). A shift of 0 leaves the axis alone. On a turning dialect the **X shift** is read the way your machine reads `X`, see below |
| **Decimal places** | *As written*, the only choice: each word keeps its own form and gets the decimals the shift needs. A shift is never rounded |

**What moves.** Every absolute position: the end point of a move, an absolute arc centre
(Sinumerik `I=AC(…)`, or `I`/`J` on a control whose centres are absolute), the Klartext pole
`CC`, and the position of a drilling cycle (the `X`/`Y` of a block under `G81`, a Klartext
`CYCL CALL POS`, the positions behind a Sinumerik `MCALL`). A shift of `Z` also moves the
cycle positions on the tool axis: the `R` plane of a Fanuc cycle under `G90`, Klartext's
`Q203`, Sinumerik's `RTP`, `RFP` and `DP`. It is the same rule as in
[What a Z shift moves in a cycle](#what-a-z-shift-moves-in-a-cycle).

A Klartext **`CYCL CALL POS`** writes a position of its own, and its Z adds to the surface
coordinate of the cycle (`Q203`). A shift in **X and Y** moves the call's X and Y. A shift in
**Z** is refused: moving both the call and the definition would move the cycle twice, and
moving only one would leave the other behind. The call and the definition it runs are listed
together. Shift Z in another way, or use [Address arithmetic](#address-arithmetic) on the
cycle's own parameters.

**What stays.** Incremental words (`G91`, a lathe `U` and `W`, a Klartext `IX`), incremental
arc centres (`I`, `J`, `K` on most controls), radii, and Klartext polar radii and angles. A
shift does not change a distance, an angle or a length, so none of them is touched. A
cycle moves **in one piece** with the blocks that run it. A tool offset number (Sinumerik
`D`) is never changed by any of the three, and neither is the value of a Fanuc `G10 L1` or
`L10` to `L13`, which writes a tool offset and no coordinate system.

**An increment after a drilling cycle.** After `G98` the tool leaves a drilling cycle at its
start level, after `G99` at the `R` plane. An incremental move along the tool axis that
follows (`G91 G99 G81 …`) is moved when the program wrote the level the cycle started from:
the shift moves both the level and the move, so the increment stays as written and ends in
the right place. From a level nobody wrote it is refused (`axis-unwritten`). A Sinumerik
cycle (also behind `MCALL`) and a Klartext cycle definition give their levels in their
parameters (`RTP`, `RFP`; `Q203`): the increment after them is moved only when those are
written as numbers.

**An empty level of a cycle.** A Sinumerik cycle reads a parameter left empty, or left out at
the end, as 0. A Z shift cannot move a value that is not written, so a cycle call with an
empty retract plane, reference plane or depth (`CYCLE81(10,,2,-10)`, `CYCLE81(,0,2,-10)`)
refuses a Z shift (`cycle-level-empty`). Write the level as a number. An empty depth whose
relative depth is written is fine: `CYCLE81(10,0,2,,5)` takes its depth from `DPR` (the same
for `FDEP` and `FDPR` of `CYCLE83`). A shift in X and Y alone does not touch the levels.

A program in inches, or a block that switches units, gets the shift converted
(25.4 mm to the inch) in the units the block states.

**Exact.** No word is rounded. A word keeps its form: a point stays a point, a word with no
point stays a whole number of increments of your machine, a leading zero or its absence
(`Z-.5`) is kept, and Klartext keeps its plus signs. A shift that a word cannot hold, such
as 0.0005 on a machine that counts in whole thousandths, refuses the run. A shift of
0, 0, 0 gives the program back unchanged, byte for byte, and a shift by *d* followed by a
shift by *−d* gives every value back.

Examples, on a Fanuc mill with no machine chosen (X 1.25, Y −2, Z 0.5):
`G0 X0. Y0. Z5.` becomes `G0 X1.25 Y-2. Z5.5`, `G1 Z-1.` becomes `G1 Z-0.5`, and
`G90 G81 X20. Y20. Z-5. R2.` becomes `G90 G81 X21.25 Y18. Z-4.5 R2.5`. A `G91 G1 X-10.`
stays as it is.

**On a lathe the X shift is read as the machine reads `X`.** On a machine that programs `X`
as a diameter (the usual case, and what gEdit assumes when no machine is chosen) an X shift
of 1 moves a diameter word by 1. On a machine that programs `X` as a radius it moves it by 1
as a radius, which is 2 on the diameter. A Sinumerik program that switches between `DIAMON`
and `DIAMOF` is moved by the reading in force at each word: a diameter shift of 1 moves a
`DIAMON` word by 1 and a `DIAMOF` word by 0.5. `U` and `W` are incremental and stay. The
message names the reading ("Moved by X1 (diameter) Z-0.5") and its last sentence says
whether the machine reads `X` as a diameter or a radius.

**A rotary axis.** A rotary move by a value other than 0 from a position gEdit does not know
counts as turned, like an absolute one, and with tool centre point control off a shift is
refused while the axis stands turned. A block that tilts the plane (`PLANE … TURN`, `MOVE`,
`G53.1`, `G53.6`, `CYCLE800`) leaves the rotary axes not known until the program writes
them. A Sinumerik `CYCLE800` with every angle at 0 (the swivel to the home position, which
many programs start with) ends the tilt and leaves the axes as gEdit knew them. A Klartext
`CYCL DEF 19` turns the rotary axes only when its `19.1` writes a feed `F` or a clearance
`ABST`; with angles alone gEdit takes the axes as they were. On a 5-axis machine with tool
centre point control, where the program coordinates turn with the table, a shift stays
allowed with the table turned. That holds for the table coordinate system, which gEdit
assumes; check your machine. The message names the machine setting that chooses it where the
dialect has one: parameter 19696 bit 5 = 0 on a Fanuc mill, F85 bit 2 = 0 on a Mazak, and none
on a Haas. Translate says so once per
run, at the first block it moves under tool centre point control: an information row (*Block
under tool centre point control*) and a sentence at the end of the message, *Tool centre point
control: the shift assumes the table coordinate system (parameter 19696 bit 5 = 0). Check your
machine.* (the text of a Fanuc mill). Nothing is refused for it.

### Rotate

Turns the path of a **milling** program in the XY plane about a point, by an angle: a
fixture standing at 90 degrees, or a part machined on the other face. It replaces the text
as one undo step and ends with a message, like Translate.

| Field | |
|---|---|
| **Centre X**, **Centre Y** | The point the path turns about, in the program's units. Default 0 and 0 |
| **Angle (degrees)** | Counter-clockwise is positive, as the controls count it, seen from the positive end of Z. Required |
| **Decimal places** | Only for an angle that is not a multiple of 90. *As written* keeps each word's own decimals, with at least 3 in millimetres and 4 in inches; 3 or 4 writes every rounded word with a point with that many. A word without a point stays whole increments only on a machine that reads it in increments; on a machine that reads numbers as written it gets a point and 3 decimals (inches: 4) when it must be rounded |

**What turns.** Absolute positions about the centre. Incremental moves and arc centre
vectors (`I`, `J`) **turn too**: they are directions, and turning the path turns them.
Absolute arc centres turn like points, and so do the Klartext pole `CC` and the positions
of a cycle in the plane. The polar angle `PA` turns by the angle; `IPA` is a step and stays.

**What stays.** `G2` and `G3` (a rotation does not change the way round), radii with their
sign, the Sinumerik opening angle `AR=` and `TURN=`, the axes outside the plane (the `Z` of
a helix), and every cycle parameter on the tool axis. Also the corner and approach words
that are sizes: Klartext `CHF`, `RND` and the `LEN`, `R` and `CCA` of `APPR`/`DEP`
(`LT`, `LN`, `CT`, `LCT`), Sinumerik `CHF=`, `CHR=`, `RND=`, `RNDM=`, and the feeds `FRC=`
and `FRCM=`, and the smoothing distances `ADIS=` and `ADISPOS=`, and a Fanuc `H1` written without `G43`, which is the length offset number.

**`X` and `Y` are both written on every block that now moves in both.** A block that wrote
only `X` has to write a `Y` afterwards. gEdit takes it from where the tool is, in the
form of the `X` beside it. A block whose start gEdit does not know (the first move of the
program with no position before it, one after a machine position, one reached by a jump
with another position than the straight run has, or a cut from an axis the program has not
written yet) refuses the run.

**A rotary axis.** A rotary word that leaves its axis at 0 is accepted. A rotary axis that
moves to another angle, or stands at one, refuses the move. After a block that tilts the
plane (`PLANE … TURN`, `MOVE`, `G53.1`, `G53.6`, `CYCLE800`) the rotary axes count as not
known until the program writes them. A `PLANE` with every angle at 0, and `PLANE RESET`,
turn no axis for gEdit: it keeps what it knew about the rotary axes and does not assume the
home position the control turns them to (that depends on `M138` and the settings of the
machine).

A rotation by **360** degrees gives the program back byte for byte. A turning program
is refused: you can translate it, or mirror it in Z, but not rotate it. An Okuma
machining-centre program that opened with the lathe dialect is refused too: set its dialect
([Dialects](dialects.md#which-dialect-a-file-gets)).

### Mirror

Mirrors the path of a program, for the other hand: in X, in Y, about a line at an angle,
and on a lathe in Z for the counter spindle. It replaces the text as one undo step and
ends with a message, like Translate.

| Field | |
|---|---|
| **Mirror** | *In X (about a line parallel to Y)*, *In Y (about a line parallel to X)*, *About a line at an angle*, or *In Z for the counter spindle (turning)*. The form starts on **Automatic**: Z on a turning program, X on a milling program. A turning program can only be mirrored in Z |
| **Point X**, **Point Y** | The point the mirror line goes through. *In X* flips the X values about the line through **Point X** (`X' = 2 × Point X − X`); *In Y* flips the Y values about the line through **Point Y**. Default 0 |
| **Line angle (degrees)** | Only for a line at an angle: its angle from the X axis, counter-clockwise positive. Every multiple of 45 degrees is exact (0, 45, 90 and so on) |
| **Mirror Z (turning)** | Only for the Z mirror: the Z the program is mirrored about (`Z' = 2 × Mirror Z − Z`). Default 0 |
| **Decimal places** | As for Rotate, only for a line at an angle that is not a multiple of 90 |

**What mirrors.** Absolute positions in the line, incremental moves and arc centre vectors
as directions, absolute centres, the Klartext pole and the positions of a cycle in the
plane. The polar angle `PA` becomes `2 × angle − PA`, and `IPA` changes sign. Radii keep
their value and sign (the arc spans the same angle), and so do `AR=`, `TURN=`, the
Klartext `CCA` and `LEN`, and the axes outside the plane.

**What swaps.** The arc direction and the compensation side swap, because a mirror turns
a path the other way round: `G2` and `G3`, `G41` and `G42`, in Klartext `RL` and `RR` and
`DR+` and `DR-`. gEdit reads which codes belong together from the code database of the
dialect, never from a list in the command, and writes the new code in the style of the one it
replaces (`G02` becomes `G03`). A block with a code that has no single opposite in the database (Fanuc `G41.2` to `G42.6`,
Okuma `G102` and `G103`) or an arc gEdit cannot check afterwards (`CT`, `CTP`, `CIP`)
refuses the run.

**What the result tells you.** One warning, at the first block it changed: *Mirroring
reverses the cutting direction: climb milling is now conventional milling, and the other way
round. Check the cutting data.* gEdit does **not** reverse the path to bring the cutting
direction back. A second warning appears when a helical move (an arc with a move along the
third axis) is mirrored: *a thread milled with it is now the other hand.* Mirroring twice
gives every value back.

An axis mirror writes only the words that were there. The first block of a selection is the one exception, see [Selections](#selections).

#### The Z mirror for the counter spindle

A lathe program written for the main spindle, turned into one for the counter spindle.
It works in the ZX plane (`G18`), which a turning dialect starts in. A program that
selects another plane is refused.

| | |
|---|---|
| **Flips** | Every absolute `Z` about **Mirror Z**; an incremental `Z` and `W` change sign; the arc centre word along Z (`K`) changes sign |
| **Changes sign** | `Y`, about the turning axis (`Y' = −Y`, whatever **Mirror Z** is), and so do an incremental `Y` and the arc centre word `J`. This is the default, *Y turns with Z*; with the machine setting *Counter spindle: Y stays* ([Machines](machines.md#defining-a-machine)) `Y`, an incremental `Y` and `J` are left as written, and `Z`, `W` and `K` still turn. Lathes of Fanuc, Okuma and Sinumerik have the setting. On Mazak series T it starts as *Not known*, and a move along `Y` is refused until you choose |
| **Stays** | `X`, `U` and `I`, and the radii |
| **Swaps** | `G2` and `G3`, `G41` and `G42`, from the code database as above |

The Z mirror never reads `X`, so a diameter or a radius makes no difference to it, and
Sinumerik `DIAMON`, `DIAMOF` and `DIAM90` refuse nothing. A C axis word that leaves its axis
at 0 is accepted. A C word that moves the axis to another angle is refused: seen from the
counter spindle it turns the other way. In a selection, a first move that writes no Z, or
no Y while the tool stands away from Y0, is refused (`selection-start`), and so are a single
pass while the tool still stands where the lines above left it and a pass that takes its Z
from a block above the selection (see [Selections](#selections)).

Example, Z0: `G1 Z-10.` becomes `G1 Z10.`, `G2 X30. Z-15. R5.` becomes `G3 X30. Z15. R5.`,
`G3 X40. W-5. K-5. I0.` becomes `G2 X40. W5. K5. I0.`, and `G41` becomes `G42`.

**Always one warning:** *Mirrored for the counter spindle: the tool nose direction (the
cutting edge position in each tool's offset) is not in the program. Set it for the counter
spindle before this program runs.* The tool nose direction is a number in the tool's
offset on the control, not in the program, so gEdit cannot change it. Set it by hand.

**What it refuses, and why.** The result of these cycles is not just points, so mirroring
the numbers would make the cycle cut the wrong way. Each is refused, and the rows
(`thread`, `roughing-cycle`, `lathe-cycle`, `chamfer-sign`, `single-pass-taper`) are in
[the table below](#what-translate-rotate-and-mirror-refuse-and-list):

- **Threads** — thread cutting moves and cycles (`G32`, `G33`, `G76`, the single threading
  pass `G92` or, in system B, `G78`, with or without a taper, and their relatives in each
  dialect). The hand of a thread follows from the travel along Z
  together with the direction the spindle turns. The mirror reverses the travel, and
  whether the counter spindle turns the same way seen from the part is a fact of the
  machine that the program does not state. Write the threads for the counter spindle by hand.
- **Roughing cycles** (`G71` to `G73`, the Okuma contour cycles), whose finishing allowance
  along Z has a direction that depends on the contour.
- **Other turning, grooving and drilling cycles** (Fanuc `G70`, `G74`, `G75`, `G83`
  to `G89`; Sinumerik `CYCLE92` to `CYCLE99`, `CYCLE930` and `CYCLE940` to `CYCLE952`;
  the Okuma cycles). Their parameters hold the side and the direction of the machining.
- **A chamfer or a corner round whose sign is a direction** (Okuma `G75`, `G76` with `L`):
  the sign of `L` gives the direction of the next move along the other axis, which a Z
  mirror reverses.
- **A single turning or facing pass with a taper** (`G90`, `G94`, `G77`, `G79` with `R`):
  the taper of one changes sign and the taper of another does not, and the database does not
  say which is which. The passes keep `R` until a block writes it again, so a facing pass
  (`G94`, `G79`, taper along Z) is refused too while a taper written above it is still in
  force, also when that block is above the selection. A taper that is not known counts as a
  taper: one that cannot be read, and any after a subprogram or macro call. A one-shot code
  other than a dwell (`G04`), or a plane code, ends the taper. `R0` is no taper, and a
  turning taper (`G90`, `G77`, along X) in force does not change sign under the Z mirror. The
  same pass without a taper is points and is mirrored. A tapered threading pass (`G92`,
  `G78`) is refused as a thread, with that one reason.

The Z mirror is for turning programs only. A milling program is mirrored about a line in the
XY plane, and a turning program is not mirrored in X: both are refused with a row that says so.

### Rounding, exact and not

A result is **exact** when it comes out of decimal arithmetic on the written text:
translate; rotate by a multiple of 90 degrees; mirror in X or in Y, or about a line at any
multiple of 45 degrees (0, 45, 90, 135 and so on); and the Z mirror. No word is rounded. If the result does not fit the
form of a word (a point-less word that would need a fraction of an increment), the run is
refused instead of rounded.

Any other angle is **rounded**. Each word is computed and rounded half away from zero to its
own number of decimals, with at least 3 in millimetres and 4 in inches. A word with no
point stays a whole number of the machine's increments on a machine that reads it in
increments; on a machine that reads numbers as written it gets a point and 3 decimals (4 in
inches), like the absolute words around it. An incremental move is written as the difference
of the two rounded points it joins, so rounding does not add up along a path. The run lists
**one** information row, "rounded", at the first block with a rounded word, with the number of
rounded blocks.

Rounding can break an arc: a start and an end that were the same distance from the centre
may no longer be. So gEdit **reads the written program again** and checks every arc. The
start and the end must be the same distance from the centre within **0.002 mm (0.0001 inch)**,
and the chord of an arc written with a radius may exceed its diameter by no more. An arc
that fails refuses the run, at that arc: *after rounding, this arc's start and end are not
the same distance from its centre … Use more decimals or an angle of 90, 180 or 270.*
Choose **Decimal places** *4* and try again, or turn by a multiple of 90 (or mirror about a line at a multiple of 45).

Example, rotate by 30 degrees about X0 Y0: `G3 X0. Y10. I-10. J0.` becomes
`G3 X-5.000 Y8.660 I-8.660 J-5.000`, and a word that already had five decimals keeps them.

### What translate, rotate and mirror refuse, and list

They refuse **as a whole**. If one block cannot be moved, gEdit writes **nothing**,
hands the text back unchanged (so there is no undo step) and lists **every** block it
refused, so you see them all at once and not one after the other. A path moved except for
one block is a broken path. The message begins *Nothing was changed: N blocks cannot be
moved by …* and counts the reasons. In the **Results** panel there is one row per refused
block, with the block as written and the reason, and a click on a row jumps to the line.

This differs from [Address arithmetic](#address-arithmetic), which changes what it can judge
and lists the rest.

A row reads `<the block as written>: <reason>`. These are the reasons, in the words of the
rows. The second column is the id of the reason. Translate
words some of them in its own terms, for example for a cycle call with a position of its own
(see "What moves" under [Translate](#translate)).

**Frames, shifts and settings**

| Applies to | Id | A row says |
|---|---|---|
| All three | `frame` | A coordinate rotation, mirror, scaling, polar command or tilted plane is in force here; gEdit cannot tell where these positions are. Move the path without it, or cancel it first. |
| All three | `coordinate-shift` | This block sets or shifts the coordinate system: a local shift, a coordinate set, a data setting, or a write into a system variable. The positions after it are in another system, and gEdit cannot tell which. |
| All three | `intermediate-point` | The return to the reference point goes through this absolute intermediate point, which the transform would move; write it as an incremental zero return or check it by hand. |
| Rotate and mirror | `machine-distance` | A machine position written as a distance (under `G91`, or as `U`, `V` or `W`): the control takes no position from it, so gEdit cannot tell what the block does. Write it under `G90`, or turn the block by hand. |
| Rotate and mirror | `rotary-word` | A rotary axis moves to an angle other than 0 here, or stands at one; turning or mirroring the path would need its angle changed too, which gEdit does not do. |
| Translate | `rotary-turned` | A rotary axis stands turned here and tool centre point control is off, so a shift of the program is not a shift of these machine axes. |
| Rotate and mirror | `shift-increment` | An incremental move along an axis the program has not written absolutely since the zero point was shifted or the work offset changed (`TRANS`, `ATRANS`, `G54` to `G57`, `G500`); with the control's setting `SD42440` at 1 such a move also travels the change of the shift, which a turn or a mirror cannot carry over. Write the axis absolutely first. |

*About `shift-increment`.* gEdit does not know your `SD42440` and takes the safe side. Two cases
decide it block by block. A block that changes the work offset and moves to an absolute
position on an axis in the same block (`G54 G0 X0 Y0 Z100`) has taken the change along on those
axes, so the incremental moves after it are turned or mirrored as written. A block that changes
the work offset and moves incrementally itself (`G55 G91 G1 X5 Y5`) is refused, because its own
increments travel the change of the offset too. A `TRANS` written as data is no move and makes
no axis absolute.

A jump, a loop or a block marked with `/` that reaches a block with another distance mode,
plane, unit, frame or cycle than the lines above it is refused (`jump`); where the state is
the same, the program is moved as written. `G53`, `M91`, `SUPA` and an incremental return
(`G91 G28 Z0.`) are left as written and listed as information; a return through an
**absolute** intermediate point (`G90 G28 Z50.`) refuses the run (`intermediate-point`).
Rotate and Mirror refuse a `G53` written under `G91` (`machine-distance`) when the change would
alter the distance: a Fanuc-style control takes no position from it, and Mazak moves by the
values. A distance of 0, or along an axis the command does not change, stays as written, and
Translate leaves the block as it is.

**The program around the block**

| Applies to | Id | A row says |
|---|---|---|
| All three | `call` | A subprogram or macro call: the called program's positions are not in this document, so it cannot be moved with the rest. A position under a call that runs after every move (`G66`, `MODIN`, `MCALL L100`) gets it too. |
| All three | `cycle-probe` | A move that a signal can end (a probe move, Fanuc `G31`) while a drilling cycle is in force; the control's manual does not say what the block does there. Cancel the cycle before it. |
| All three | `jump` | A jump, a loop or a block that may be skipped reaches this block with another distance mode, plane, unit, frame or cycle than the program written above it has, or jumps to a block gEdit cannot find; gEdit cannot tell which one is in force. |
| All three | `expression` | A variable or a calculation in a word the transform has to change; gEdit only changes written numbers. |
| All three | `machine-dependent` | This number is read differently on the machines of this control; choose the machine of this document. |
| All three | `distance-assumed` | The program does not say whether its positions are absolute or incremental before this block, and the machine sets no power-on mode; add G90 or G91 (or the control's form) at the top. |
| Translate | `axis-unwritten` | The shift moves an axis the program has not written before this block, so where a cut starts is not known. |
| Rotate and mirror | `position-unknown` | gEdit does not know where the tool stands at the start of this block (an axis not written yet, a machine position, a calculation, a subprogram call, a pocket or a pattern of holes, a probe move, a repeat count of 0, a jump, a tilted plane) and the transform needs that point. A cut that starts from an axis the program has not written yet is the same case. |
| All three | `unknown-code` | A code the database for this control does not know; it may change how the positions after it are read. |
| All three | `word-unknown` | A word gEdit cannot place: it may be a position, an angle or a direction, and it would be left as written. Rotate and mirror also give it for the **tool direction** `I`, `J`, `K` under Fanuc `G43.5`, `G41.6` or `G42.6` (until `G49` or `G40`), in the block that writes the code and in the blocks it governs, when the component lies along an axis the operation moves and is not 0: the path would turn and the direction would not. Translate leaves the direction as written, as a shift does not change it. It also stands for a position that is written without a blank behind the name of a variable (Okuma `X=DIA1Z5`), where gEdit cannot tell where the name ends: put a blank between the two. And for a word behind a variable that the same block sets (`#1=5 G1 Z5.`, Okuma `V1=5 Z5.`, Sinumerik `R1=5 G1 Z5`), because no manual says that the control reads both in one block: write the assignment in a block of its own. |

**Selections**

| Applies to | Id | A row says |
|---|---|---|
| All three | `selection-inside` | The selection starts or ends inside a cycle or a block that runs over several lines; select the whole of it. |
| Mirror (in X, Y, a line and Z) | `selection-mode` | This block runs under an arc direction or a compensation side (G2/G3, G41/G42) set above the selection; the mirror would have to swap that code outside the selection. Start the selection at the block that sets it. |

**Cycles**

| Applies to | Id | A row says |
|---|---|---|
| All three | `cycle-not-reviewed` | A cycle whose parameters gEdit has not been told about (or one the database does not know); its positions could not be moved with the path. |
| All three | `cycle-position` | A cycle with positions of its own (a pattern, a pocket, a contour elsewhere) that gEdit does not move. |
| Rotate and mirror | `cycle-angle` | A cycle that turns or places what it cuts by an angle or a corner of its own (a pocket's angle, the corner the tool stands at); gEdit does not turn or mirror those values, so the cycle would cut in the old direction. |
| All three | `cycle-plane` | A cycle with a position on the tool axis while the working plane is not XY; the tool axis is not certain. |
| Translate | `cycle-level-empty` | A level of this cycle on the tool axis (its retract plane, reference plane or depth) is left empty, which the control reads as 0; a shift cannot move a value that is not written. Write the level as a number. |
| All three | `fk-contour` | A free contour (FK): its points depend on each other and on the elements around them; gEdit does not move them. |

**Arcs and numbers**

| Applies to | Id | A row says |
|---|---|---|
| Rotate and mirror | `arc-tangential` | A tangential arc or an arc through a point; gEdit cannot check it after the transform. |
| All three | `arc-unsupported` | An arc gEdit cannot compute (an arc by an L radius, a contour arc with the C axis). |
| Rotate and mirror | `swap-unknown` | This arc direction or compensation side has no single opposite code in the database, so the mirror cannot write it. |
| Rotate and mirror (not the Z mirror) | `arc-check` | After rounding, this arc's start and end are not the same distance from its centre (within 0.002 mm or 0.0001 in); a control rejects or misreads such an arc. Use more decimals or an angle of 90, 180 or 270. |
| All three | `resolution` | The result does not fit this word's form (its decimals, or whole increments of the machine) without rounding; give a shift the machine can write. |
| All three | `pole-unknown` | A move around the pole while the pole is not known or not moved with the path. |

**Planes and kinds of machine**

| Applies to | Id | A row says |
|---|---|---|
| Rotate and mirror | `plane` | The working plane is not the one this transform works in (XY on a milling program, ZX with G18 for the lathe Z mirror). |
| Rotate | `lathe-rotate` | A turning program cannot be rotated; translate it, or mirror it in Z for the counter spindle. |
| Mirror | `lathe-x-mirror` | A turning program can be mirrored in Z for the counter spindle, not in X. |
| Mirror, Z for the counter spindle | `mill-z-mirror` | The Z mirror for the counter spindle is for turning programs; a milling program is mirrored about a line in the XY plane. |

**The Z mirror for the counter spindle**

| Applies to | Id | A row says |
|---|---|---|
| Mirror, Z for the counter spindle | `thread` | A thread or tapping move or cycle: mirrored in Z it would cut the other hand of thread unless the counter spindle turns the other way, which the program does not say. Write the threads for the counter spindle by hand. |
| Mirror, Z for the counter spindle | `roughing-cycle` | A roughing cycle that works from a contour (its finishing allowance along Z has a direction); gEdit does not mirror it yet. |
| Mirror, Z for the counter spindle | `lathe-cycle` | A turning, grooving or drilling cycle; its parameters are not mirrored, so the cycle would work on the wrong side. |
| Mirror, Z for the counter spindle | `single-pass-taper` | A turning or facing pass with a taper (R): whether the taper changes sign depends on the cycle; write the taper for the counter spindle by hand. Also a facing pass under a taper written above it and still in force, or one that is not known. A tapered threading pass is a `thread` instead. |
| Mirror, Z for the counter spindle | `counter-spindle-y` | A move along Y: how Y runs on the counter spindle of this machine is not known. Choose it in the machine settings (Counter spindle), then mirror again. Only on Mazak series T |
| Mirror, Z for the counter spindle | `chamfer-sign` | A chamfer or a corner round whose sign gives the direction of the next move along the other axis; gEdit does not mirror it yet. Write it for the counter spindle by hand. |

**A run can also be refused as a whole.** These reasons belong to the run, not to a block:

| Applies to | Id | A row says |
|---|---|---|
| All three | `no-database` | This run had no code database for this control, so gEdit cannot tell a machine position, a frame or a cycle from a move. Nothing is moved. |
| All three | `data-entry-open` | A Fanuc data block (`G10 L52`, `G10 L3` …) in the program, the selection or above it in the same program has no `G11`, so gEdit cannot tell where the program goes on. The row stands at the `G10`, also when that is above the selection. Add the `G11`, or select only lines above the `G10` or in the next program. |
| All three | `selection-unprimed` | The lines above the selection were not sent, so the distance mode, the units, a frame and a cycle in force there are not known. Run it on the whole program. Rotate and mirror add the arc direction and the compensation side to that list. |
| Rotate and mirror | `selection-start` | The first move of the selection starts where the lines above leave the tool, and that point is not moved with the selection. An arc, an incremental move or (on a lathe) a move without Z, or without Y away from the turning axis, from there would miss the moved path. Start the selection at a block that moves to an absolute position, with Z on a lathe (and Y where Y is not 0). The Z mirror adds a single pass from there, and a pass that takes its Z from a block above the selection. |
| Translate | `selection-start` | The selection starts where the lines above it leave the tool, and that point is not moved with the selection. A move from there that does not go to a written position on every shifted axis, an arc, an incremental move, or a turning or facing pass (which goes back to that point) would miss the moved path, and so would a pass that takes its end point from a block above the selection. Start the selection at a block that moves to a position on every shifted axis, and give its first pass every value. |

**Information rows** do not stop a run. They list what is left as written:

| Row | |
|---|---|
| Machine position | A position in machine coordinates or an incremental return to the reference point; left as written |
| Word left | Translate only: a word gEdit cannot place; left as written (a shift does not change angles or lengths) |
| Block under tool centre point control | Translate on a mill: the shift assumes the table coordinate system; the row names the setting of the dialect (parameter 19696 bit 5 = 0 on a Fanuc mill, F85 bit 2 = 0 on a Mazak, none on a Haas). One row per run, at the first block the shift moves under tool centre point control |
| Drilling R point (Series 15 format) | Translate on a Fanuc lathe set to the *Series 15 format*: the `R` of a drilling cycle is left as written, but on such a machine it can be an absolute position (parameter 5102 bit 6). If yours reads it as absolute, shift it too. Also when only X is shifted |
| Rounded | Rotate and mirror: **one row per run**, at the first block with a rounded word, with the count of rounded blocks |
| Blank | Rotate and mirror, Klartext: the workpiece blank (`BLK FORM`) is left as written. It only sets the blank that the control's graphics show. Check it there. One row per run |

**Warnings** are the climb-milling warning, the helix warning and the tool nose warning
above. They appear **only in a run that writes**. A refused run lists no warning.

**Pocket cycles with an angle.** A Klartext pocket cycle that turns what it
cuts by an angle of its own, or places it by a corner (cycles 251, 253, 254, 256 and 257:
the pocket angle and the corner the tool stands at) is refused by rotate and mirror
(`cycle-angle`), with its definition and every call, because the angle would stay as it was. A shift does not change an angle, so translate does not refuse them for it.

#### Selections

All three work on a selection or on the whole program. A selection is read **with the lines
above it**, so the distance mode, the plane, the units, a frame and a cycle in force are
known, and only the selected lines change. A selection is refused when:

- it starts or ends **inside a cycle** (a block of a cycle started or defined above it, a
  modal cycle still in force at its end, a definition in it that is called below it) or
  **inside a block written over several lines** (Klartext `~`, Okuma `$`). Select the whole
  of it. The single passes of a lathe (`G90`, `G92`, `G94`; system B `G77` to `G79`) count
  as such a cycle at the end: a selection that ends while they are in force, and in which the
  run changed something, is refused (`selection-inside`), because a pass below it would run
  from a moved start point or to a moved end point. End the selection after the block that
  ends the passes (a `G00` or `G01`);
- for a mirror, a block of the selection **runs under an arc direction or a compensation
  side set above it**, which would have to be swapped outside the selection. Start the
  selection at the block that sets it.

A selection from **line 1** is a selection too: its end is judged like any other. One that
starts lower needs the lines above it, and all three commands refuse a run whose lines above
were not sent (`selection-unprimed`): run it on the whole program.

**A code gEdit does not know above the selection** (`unknown-code-note`) does not stop the run.
Nobody can tell from the text when such a code ends, so the first changed block carries a warning
that names the code and its line: if the code is still in force there and changes how positions are
read, the result is wrong. A `G` with a variable (`G#10`) is such a code too. A Klartext function gEdit
has no entry for (`FUNCTION POLARKIN`) is one as well. The warning also comes when a jump, a loop or a
call leads from such a code to the selection. A code above a program end
(`M30`) or in another program of the file that does not lead there says nothing. In the selected
lines, and in a run on the whole program, such a code still refuses the run (`unknown-code`). If
you describe the code in [a code file of your own](profiles.md), gEdit knows it.

**A word above the selection that rotate and mirror cannot place** (`word-unknown`, `G0 B30.` on a
lathe) refuses the selection, until the axis goes back to 0.

**A shift of the zero point above the selection** (`G52 X10. Y10.`, `G92`, a lathe `G50 X… Z…`)
does not stop a selection. Rotate and mirror add a warning that names the block and its line: the
centre and the mirror line you type count from the shifted zero point there. `G52 X0. Y0.` ends
it.

**Other ways to the selection.** The lines below a selection are read too. When a jump, a loop, a
call or a block that may be skipped (`/`) brings the program to a selected block with another state
than the lines above it, the selection is refused and the row names the line the program comes
from. What is followed: a frame that is still on, another distance mode, plane or unit, another
cycle, a macro call that runs behind every position (`jump`), a rotary axis that stands turned
(`rotary-turned`, `rotary-word`), and a tool that stands somewhere else (`selection-start`,
`position-unknown`). A called part counts with every call and every pass (`M98 P2 L6`). Where the
ways part above the selection and bring the tool to different points (a jump over a move, a `/` block
that moves, a loop that may not run), the next block has to write its position itself.
Blocks with the same skip mark count as one switch: they all run or none does, so a `/G68` that a
`/G69` closes is closed on both ways. `/2` is another switch than `/`. A program where the switch is
turned between two such blocks is not covered.
A called part that switches a frame off or turns the axes back is taken at its word, and a Sinumerik subprogram with
`SAVE` behind its `PROC` gives the modes and the programmable frame (`ROT`, `MIRROR`, `SCALE`)
back, but not a tilt by `CYCLE800`. The blocks of a subprogram that
stands below the end of the main program are read with the modes of its first call.

**A program that ends in `M99` and that nothing in the file calls** (`program-again`) may be a
subprogram of another file, or a main program that starts again. The text does not say which. The
selection is changed. When the program ends in another state than a changed block has (`G91` from
`G91 G28 Z0.`, a frame still on, `B` turned), one warning names both lines: check that block, or set
the modes at the start of the program. A program that the file itself calls is judged by its calls.

A jump with a computed target (`GOTO#1`) can go to any block, so a selection in such a program is
refused. A jump to a block number or a label that the program does not have counts as no way: the
control stops there. **Not followed:** a shift of the zero point and, on a lathe, a `B` axis that
come only in another way than the lines above; what a program in another file leaves on; and a jump
back from below when more than 50,000 lines stand below the selection, because these lines are not
sent.

**The first move of a selection** starts where the lines above leave the tool, and that
point is not moved with the selection. Rotate and mirror therefore refuse a first move that
would miss the moved path (`selection-start`): an arc, an incremental move or an incremental
polar move, and on a lathe a move that does not write Z (and Y, where the tool stands away
from Y0). A move to an absolute position is allowed. It writes both plane axes, also for an
axis mirror, where the first block of the selection would otherwise write only the axis it
had. The same holds in a selection or a whole program behind every place where the tool may come from
another point: a `/` block, the target of a jump, the start of a loop. Rotate writes both words
there (`G0 X5.` behind `/G1 X30.` becomes `G0 X-5. Y5.`), when the point the other word needs is the
same on every way. When it is not, because the loop steps on, the run is refused
(`position-unknown`) and the row names the block that has to write `X` and `Y`. When the text does not say where the tool stands (behind `M98 P2`, or behind `G0 X#1`) and the
first move is a distance or an arc, the selection is changed and one warning names that block
(`start-unwritten`) and the line that leaves the point open: the moves are turned or mirrored as they are written, the point they start
from is not. A first move that leaves out the mirrored axis there (`G0 X#1` / `G0 Y20.`, mirrored in X) is refused by mirror
(`position-unknown`), because it would run at the old X; where no line above writes that axis at all, it gets
the same warning instead. If you rotate the middle of a program, start the selection at such a block. The lines
before and after stay where they were.

A feed move down in front of the first X and Y of the selection, or a drilling cycle there, runs at the point
where the lines above leave the tool. In `G0 X30. Y10. Z50.` / `G1 Z-5. F100.` / `X50.`, selected from the
second line, the tool would plunge beside the turned contour. Rotate and mirror refuse that
(`selection-start`). When the point comes from a rapid move of the same tool, the row names that line: start
the selection there. Otherwise write X and Y in a move of its own in front of the plunge (`G0 X30. Y10.`), and start the selection
at that move. Written into the plunge itself, they would make it a ramp from the unturned point. `POS[Z]=-5` on a
Sinumerik counts as a feed move. A feed move up is
allowed, and so is a plunge at a point the run leaves where it is (on the mirror line, in the centre of the
rotation). A rapid move along Z (`G43 H2 Z50.`, `L Z+100 R0 FMAX`, `G91 G28 Z0.`) is no plunge when the
first move in X or Y is at rapid too, so you can select one tool from its change to the next. When that move
is at feed (`G0 Z-5.` / `G1 X50. F100.`, or `L X+50 Y+5 F100 M99`), the tool would go down at the point above
the selection and cut from there: that is refused, unless the rapid move goes up or the tool is back at its
first height before the cut.

Whether a move goes up has to show on every way to the block (a jump, a loop, a `/` line). Behind a tool
change, a retract such as `G30 P2` or `M140 MB MAX`, a new zero point and a Sinumerik or Klartext cycle the
height is not known, and the move counts as one down. Behind a Fanuc drilling cycle the tool stands at the
`R` point (`G99`) or at the height in front of the cycle (`G98`). A feed move down is allowed where the same
tool has already been as low at the same point and the next move in X or Y is at rapid.

A height written above counts only while tool, table and zero point stay the same. gEdit goes by it behind
moves in X, Y and Z, feed, speed, coolant, `G90`/`G91`, `G40` to `G42`, `G80`, a drilling cycle of the Fanuc
kind, a return in X, Y or Z (`G28 Z0.`), a dwell, a stop (`M0`, `M1`), jumps, comments and calculations with
the variables of the program (`#1=5`, `R1=SIN(R2)`, `Q1=5`). The `D1`, `G43 H1` or `G54` that is in force
may be written again, when the block names no second one; behind `G53`, `G28` or `G30`, `G43 H1` is a new
one. Behind anything else, such as an axis A, B, C, U, V or W, a `T`, another `D`, `H` or zero point, `G49`,
`G20`, `G10`, `#5223=`, `M60` or a code gEdit does not know, the height is not known until a block writes Z
again, and where the tool had been before no longer counts. The same holds behind a block with a word that
runs on from the name of a variable (Okuma `F=DIA1T2`), and behind one with a Z behind a variable that it
sets (`#1=5 G1 Z5.`).
A `G28` or `G30` that names no axis is no way up.

**Behind a new zero point** (`G54` to `G59`, `G54.1 P2`, `G154 P3`, `G52`, Okuma `G15 H2`, Sinumerik `G505`,
Klartext `CYCL DEF 247`) the last X and Y still count from the old one. Rotate needs both words of a move,
so `G54 G0 X5. Y5.` / `G55` / `G0 X20.` is refused (`position-unknown`), in a selection and in the whole
program, and the row names the line that sets the zero point: write X and Y in the first move behind it.
Mirror in X needs X only: `G0 X20.` is mirrored there, but `G0 Y20.`, an arc, a distance or a plunge in
front of the first X is refused. Selecting the same zero point again (`G54` behind `G54`) changes nothing. Behind a jump, a loop or a `/` line
that holds when the whole program has only this one zero point, selects it before the first move, shifts
nothing and calls no other program.
A loop that changes the zero point and comes back to a block that writes only one axis (`WHILE` / `G1 Y9.` /
`G55` / `END1`) is refused at the line that goes back.
Klartext also needs a new `CC` behind the new zero point. When only the lines above the selection shift the
zero point by an amount (`G52 X10.`), a selection that starts with a distance or an arc is changed as it is
written, with the warning `shift-above`.

**The first move behind a selection** can take a value from the end of the selection, which has moved.
Behind a turned `X50. Y20.`, `G1 X10.` takes its Y from there, and an arc or a distance counts from there.
Translate, rotate and mirror change the selection and give one warning (`move-behind`) that names the
line. Select on to a block that writes both axes of the plane, or check that block. For a shift in Z on
a mill the warning does not look at Z: a contour that goes on behind the selection stays at the shifted
depth until a block writes Z.

Translate refuses the same way: the first block that moves the tool must go to a written
position on **every shifted axis** (with a Z shift, `G0 X10. Y10.` alone runs at the old
height), and an arc, an incremental move or a polar move from there is refused. An axis the
program has not written above the selection, or not since a return to the reference point
or another machine position, stands where the whole run leaves it too, so it need not be
written. An exception is a subprogram that is called with other modes than the lines above it end
with (`G91` before `M30`, then `O2`): its first selected move has to write every shifted axis,
because it starts at a point of the caller. Start the selection at a block that writes every
shifted axis, or at the retract before it.

When the first move does not write a shifted axis but the lines above wrote it as a number
(absolute mode), translate **adds the word**, shifted, as they wrote it, and an information
row says so ("Z55. added: the move started at the unmoved Z of the lines above"). When the block wrote only Z (a plunge),
it now goes sideways too, as a ramp: a warning (`sideways`) says so and names the line that writes X
and Y above. Start the selection at that line to keep the plunge straight. When that line belongs to another tool or
is a cut, the row does not name it: write X and Y in a move of their own in front of the plunge. Translate never
adds a diameter word. After a subprogram call, a cycle, a tool change (also a lone `T`), a
work offset, a tool length compensation or a lone `D`/`H`, the position is not known as a
number and the block is refused as before.

Behind a retract that gEdit does not follow, the tool is not at the last Z of the program: Klartext `M140 MB`
and `PLANE` with `MB` or `MOVE`, a tool change that is a move (Brother `M6`, `G100`), a return without axis
words (`G28`, `G30 P2`), Sinumerik `G74 Z1=0`, `G75 Z1=0` and `CYCLE800` with a retraction. Translate adds no
Z there: the first move stays as written, and the next block that writes Z is shifted. When it cannot
tell whether the block takes Z away (`M6` on another control, a measurement), or when the first move is a
distance in Z, it refuses and names the line of the retract. The same behind a retract by a distance (`M140 MB+50`, `PLANE RESET TURN MB50`, `G100 T2` and then
`G91 G0 Z-100.`): the height it leaves is not in the program. A drilling cycle or a call that comes after the
retract moves Z again, so the retract does not count any longer.

A **cycle that runs while the tool axis still
stands at the level of the lines above** is refused too (`G98` and `G99` alike): start the
selection at the move that goes to the level, or include it.

**Single passes in a selection** (translate and the Z mirror). A single pass (`G90`, `G92`,
`G94`; system B `G77` to `G79`) goes back to the point it started from. While the tool still
stands where the lines above left it, a pass would go back to a point that is not moved, so
it is refused (`selection-start`), also when it writes nothing but `X`. A pass also takes the
end point it does not write from the pass before; one that takes a shifted (or, for the Z
mirror, its Z) end point from a block above the selection is refused. Start the selection at
the rapid before the passes, and end it after the block that ends them.

#### Undo

A run that writes is **one undo step**: a single Undo gives back the whole program. A refused
run changes nothing and has no undo step.

#### How long it may run

Translate, Rotate and Mirror are allowed 15 minutes (900 seconds), far more than the 60
seconds of an ordinary run. A run that goes past the limit is stopped and the document is
not touched.

#### What translate, rotate and mirror do not cover

Rotate and mirror work in the XY plane of a milling program, and the Z mirror in the ZX
plane of a lathe. Not covered: the other planes, rotating a lathe program, mirroring one in
X, five-axis programs, a program in a coordinate rotation, mirror, scaling or tilted plane,
subprogram and macro calls, positions that come from variables, Klartext free contours (FK) and
the arcs `CT`, `CTP` and `CIP` under rotate and mirror, Okuma arcs by an `L` radius, and the
cycles with positions of their own (pockets, patterns, `PATTERN DEF`), and the Klartext
pocket cycles with an angle under rotate and mirror. A block that starts with a keyword
gEdit does not know and that has no value (Klartext `TCH PROBE`, `FUNCTION …`, `DECLARE`,
`SEL`) is refused as a code the database does not know, and an assignment to a system
variable, or Klartext `FN 17`, as a coordinate shift. A scaling factor of 1 (Klartext cycles 11
and 26) ends the scaling, so it is no frame.
Under the Z mirror, also not covered: a roughing cycle with its contour in the selection.


## Your own scripts

A script of your own is a Python file in one of your script folders. It is listed on the
**Scripts** tab, runs when you ask, and gets the program as text. It can count, list, check,
make a new document or, if you let it, change the program. gEdit ships no script to start
from; the [demo scripts](#the-demo-scripts) below are six short examples that you can place
in a folder of yours and change.

### Where scripts live

| Folder | |
|---|---|
| **Your own folder**, `scripts`, in the folder that holds your settings ([Where things are](README.md#where-things-are)) | Created on first start. The settings dialog shows the path |
| **Extra folders** you add | `Settings ▸ Scripts ▸ Extra script folders`, or the **Add Folder** command. A shop can keep its scripts on a share this way |

[Packages](#script-packages) add a third place for scripts: one folder per package.

Rules worth knowing:

- **One level of subfolders** becomes the groups on the Scripts tab. Deeper folders are
  ignored.
- A script **takes the place of** one with the same file name in an earlier folder: yours
  wins over a package's, an extra folder wins over both. The built-in commands are not
  files and take no part in this: a `tool_list.py` of yours and the built-in **Tool list**
  are two commands, and both are listed.
- `gedit_nc.py`, and any file whose
  name starts with `_` or `.`, is not listed as a script, so a helper module of your own can
  sit beside your scripts. A subfolder whose name starts with `_` or `.` is skipped too.
- A folder that is missing — an unmounted share, say — is not an error: its scripts are
  simply not listed until it is back and the list is read again (**Rescan**, or a restart),
  and the rest of the list works.
- **The list is read when it is built, and the header is checked again at every run.** After
  you add a script outside gEdit, use **Rescan**. If you change a script's `input` or
  `output` — in gEdit or outside it — and run it without a Rescan, gEdit notices, says
  *<script> was changed since the script list was loaded. Reloading the list and running it
  again.*, reloads the list and runs the script with its new header (the parameter form
  opens again, with what you had just entered). A script switched to `panel` can no longer
  replace the document with its old mode. The name, the description, the dialects and the form
  are only read when the list is built, so **Rescan** after changing those; `timeout` is read
  again at every run, and the code itself always runs as it is saved.
- **A script's file name** is a plain name: **New Script** refuses `/`, `\`, `:`, `<`, `>`,
  `"`, `|`, `?` and `*` ("Use a plain file name: none of / \ : < > " | ? * and no leading _
  or ."). On Windows a file that carries one of these characters is not offered as a script
  either.

The commands on the **Scripts** tab, group **Manage**, and in the `F1` palette:

| Command | What it does |
|---|---|
| **New Script** | Writes a commented template into your folder, opens it for editing and lists it |
| **Edit Script** | Opens the source of a script in your own folder or an extra folder. On a script of a [package](#script-packages) it offers to copy it first (**Copy and edit**). On a built-in command it says that the command is built into gEdit and has no script file |
| **Copy to My Scripts** | In the palette only. Copies a script of a package into your own folder, where it takes the place of the original. A built-in command has no file to copy |
| **Rescan** | Reads the script folders again |
| **Add Folder** | Adds an extra script folder, and asks whether to place the demo scripts in it |
| **Add Demo Scripts** | Places the [demo scripts](#the-demo-scripts) in your own scripts folder. No key; it is in the palette too |

### The demo scripts

Six short scripts, for Fanuc and for Heidenhain, that show how a script of your own is
written. They are not installed until you ask, and they are yours to change or delete.

**Placing them.** There are two ways.

- **Add Demo Scripts** (Scripts tab, group **Manage**, after **Add Folder**; also in the
  palette) places them in your own scripts folder.
- **Add Folder** adds an extra script folder, and then asks *Place demo scripts in this
  folder?* — *Six short example scripts for Fanuc and Heidenhain, in a subfolder named
  demos. They are yours to change or delete.* **Yes** places them in the folder you added;
  **No** adds the folder and nothing else.

The files go into a subfolder named `demos`, so they appear on the Scripts tab under the
caption *demos*. A file that is already there is **never overwritten**: place the demos
again and a demo you deleted comes back, while one you changed stays as you left it. The
status bar says what happened: *Placed 7 demo files in <folder>* (the six scripts and a
`README.md`), or how many were skipped because they were already there, or *The demo
files are already in <folder>; nothing was changed*.

| File | Offered on | Result | What it does |
|---|---|---|---|
| `fanuc_tool_count.py` | Fanuc mill and lathe programs | Table in the **Results** panel | Lists every tool (`T` word), how often it is called and the line of its first call |
| `fanuc_feed_check.py` | Fanuc mill and lathe | Findings in the **Results** panel | Asks for a **Maximum feed** (1000 to start with) and lists every line with an `F` above it |
| `fanuc_add_header_comment.py` | Fanuc mill and lathe | **Replaces the program** | Asks for a text and puts it, in capitals, with today's date as a comment under the program number: `(PROGRAMMED BY ME 2026-03-14)` |
| `heidenhain_tool_count.py` | Klartext programs | Table in the **Results** panel | Lists every `TOOL CALL`, by number or by name, how often and where first |
| `heidenhain_feed_check.py` | Klartext | Findings in the **Results** panel | The same feed check, for Klartext blocks |
| `heidenhain_summary.py` | Klartext | A **new document** | A short text: program name, number of blocks, tool calls, `CYCL DEF`, `CYCL CALL` and the highest feed |
| `README.md` | | | The same notes, for somebody who opens the folder |

A demo is offered only on programs of its own kind: the Fanuc ones on Fanuc programs (mill
and lathe), the Heidenhain ones on Klartext programs. Run one like any script: from the
Scripts tab, with **F9**, or from the palette. The three that ask a question open a form
first.

Together the demos show three of the four kinds of output ([The output](#the-output)): a
table or findings (`report`), a new document (`new-document`) and a changed program
(`replace`, one undo step as always).

**What they leave out.** They are deliberately simple, and each says in its comments what it
does not handle. The tool counts ignore text in brackets (Fanuc) or after `;` (Klartext) and
nothing else; a `T` in a macro expression is counted as a tool, a tool prepared on one line
and changed on the next is counted twice, and on a lathe a real tool number ending in `00`
is taken for an offset cancel and missed. The Fanuc feed check only compares numbers: it does
not know a feed per minute from a feed per revolution, it skips a feed written as a variable,
and it reports the `F` of a thread cycle, which is a pitch. The Klartext feed check skips
`FMAX`, `F AUTO` and `FQ…` and does not look inside cycles. Where you need all of that right, use the
built-in **Tool list** and **Program checks**; the demos are for learning.

#### A walk through `fanuc_tool_count.py`

The script is about 90 lines, a third of them comments. These are its essential parts, as
they are in the file.

**The header.** A block of comments at the top tells gEdit what the script is called, which
programs it is for and what it gives back ([The header](#the-header) has every key):

```python
# /// gedit
# name = "Fanuc: tool count"
# description = "Lists every tool (T word) of the program, how often it is called and where it first appears."
# profiles = ["fanuc-gcode", "fanuc-lathe"]
# input = "document"
# output = "report"
# ///
```

`input = "document"` means the script always gets the whole program, selected or not.
`output = "report"` means that what it prints is a table for the **Results** panel.

**Reading the program.** gEdit puts the program on the script's standard input. Python reads
it as one text and splits it into lines:

```python
program_text = sys.stdin.read()            # the program, one string
lines = program_text.split("\n")           # now a list: one entry per line
```

**Going through the lines.** A regular expression finds the letter `T` followed by digits,
but not when another letter stands in front of it, so the `T` of `STOP` is no tool. The
comments are cut away first, and `T0100` and its kind, which only cancel an offset on a
lathe, are skipped:

```python
tool_word = re.compile(r"(?<![A-Z])T(\d+)")

line_number = 0
for line in lines:
    line_number = line_number + 1          # gEdit counts lines from 1

    # Throw away comments: everything between ( and ).
    block = re.sub(r"\([^)]*\)", "", line).upper()

    for number in tool_word.findall(block):
        # T0100, T0300 ... on a lathe only cancel the offset: not a tool.
        if len(number) == 4 and number.endswith("00"):
            continue
        tool = "T" + number
        if tool not in counts:
            counts[tool] = 0
            first_line[tool] = line_number
        counts[tool] = counts[tool] + 1
```

(`counts` and `first_line` are two empty dictionaries made just before the loop.)

**Giving the table back.** The result is one line of JSON: a title, the columns, the rows
and a message. A row with a `line` can be clicked to jump there:

```python
report = {
    "title": "Tool calls",
    "columns": [
        {"key": "tool", "label": "Tool"},
        {"key": "calls", "label": "Calls"},
        {"key": "line", "label": "First line"},
    ],
    "rows": rows,
    "message": str(len(rows)) + " different tool(s) found",
}
print(json.dumps(report))
```

On a Fanuc program with `T1`, `T2` and `T1` again, the **Results** panel shows a row for
`T1` (2 calls, first on line 4) and a row for `T2` (1 call, line 8), and the message *2
different tool(s) found*.

Now change something. Open `fanuc_tool_count.py` with **Edit Script**, change `"Tool calls"`
to a title of your own, save, and run it again. The code runs as it is saved; **Rescan** is
needed only after you change the name, the description, the dialects or the parameters in
the header. The docstring at the top of the file suggests two more changes to try.

## Writing a script

**New Script** gives you a working template with the whole header commented, written in the
same simple way as the [demo scripts](#the-demo-scripts): read the program, read the context,
go through the lines, print the result. What follows is the reference.

A script is a Python file that reads the program on its standard input and writes its
result to its standard output. Nothing is imported from gEdit; the standard library of
Python is all a script needs.

### The header

A comment block at the top of the file. The content is TOML. gEdit reads it; your script
never has to.

```python
#!/usr/bin/env python3
# /// gedit
# name = "Scale lathe feeds"
# description = "Multiply F values by a percentage."     # the tooltip
# profiles = ["fanuc-lathe", "okuma-osp", "sinumerik"]   # omit = offered everywhere
# input = "selection-or-document"                        # document | selection | selection-or-document | none
# output = "replace"                                     # panel | replace | new-document | report
# timeout = 60                                           # seconds; omit = the setting
# envelope = true                                        # stdout is {"text", "message", "findings"}
#
# [[params]]
# id = "percent"
# label = "Percentage"
# type = "number"
# default = 100
# min = 1
# max = 500
# ///
```

| Key | |
|---|---|
| `name` | The name on the button, in the list and in the palette. Required |
| `description` | The tooltip |
| `profiles` | The dialects the script is offered on. Omit it, or leave the list empty, for every dialect |
| `input` | What arrives on stdin: `document` (always the whole program), `selection` (the selection; the script is refused when there is none), `selection-or-document` (the selection, or the whole program when nothing is selected; the default) or `none` (nothing) |
| `output` | What the output means: `panel`, `replace`, `new-document` or `report` ([The output](#the-output)). The default is `panel` |
| `timeout` | Seconds, 1 to 86,400. Omit it to use `Settings ▸ Scripts ▸ Script timeout` |
| `envelope` | `true` if stdout is a JSON object with the text, a message and findings ([The output](#the-output)) |
| `[[params]]` | One block for each question the form asks ([Parameters](#parameters)) |

`profiles` lists dialect ids — `fanuc-gcode`, `haas`, `mazak`, `brother`, `fanuc-lathe`, `mazak-t`, `heidenhain-klartext`, `heidenhain-iso`,
`fagor-8065`, `okuma-osp`, `okuma-osp-mill`, `sinumerik`, `sinumerik-mill` — compared exactly: a script for `fanuc-gcode` is
not offered on `fanuc-lathe`, `haas`, `mazak` or `brother`, one for `fanuc-lathe` not on `mazak-t`, and one for `sinumerik` is not offered on `sinumerik-mill`. An
empty list means every dialect, and an id gEdit does not know is not reported.

The block has to come first: only blank lines, a `#!` line (line 1) and a coding line
(line 1 or 2) may stand above it. Every line of it is a comment, it ends at `# ///`, and it
has to close within the first 64 KiB of the file. `name` is required. A key gEdit does not
know is ignored, and the script still runs with everything else it declared, so a misspelt
`ouput = "replace"` leaves the script in panel mode. `documents` is accepted (`"active"`,
`"all-open"` or `"pick"`), but a script always gets the active document.

When gEdit refuses a header, the script is listed under its file name, runs in panel mode,
and its tooltip says that the header could not be read — not why. A script with no header
at all runs the same way: stdin in, raw output in the Script Output panel.

### Parameters

Each `[[params]]` block becomes one field of the form that opens before the run, and the
values arrive in the context as `params`. Fields are remembered per script.

| `type` | The field |
|---|---|
| `number`, `integer` | A number, with optional `min`, `max`, `decimals` |
| `text` | A line of text |
| `bool` | A checkbox |
| `choice` | One of `choices = [{ label = "...", value = ... }]` |
| `file`, `folder` | A path, picked with the system dialog |
| `address-list` | Check boxes over the `choices` you list; the value is the list of the checked values |

`label` is what the form shows, `help` the line under it, `default` the pre-filled value,
`required` whether it may be left empty.

Every field needs an `id` (ASCII letters, digits, `_` and `-`, not starting with a digit,
and not used twice), a `label` and a `type`. A field is optional unless it sets
`required = true`. A `choice` needs `choices`, and a `default` must suit the type.
Otherwise gEdit refuses the whole header, and the script runs in panel mode.

### What the script gets

A script gets exactly two things, and a few settings of its process.

- **stdin**: the input text, UTF-8, lines separated by LF, whatever the file's own encoding
  and line ending are. With `sys.stdin.read()` you have the text; `text.split("\n")` makes
  it a list of lines. A program that ends with a line break gives an empty last entry.
- **The environment variable `GEDIT_CONTEXT`**: the path of a JSON file, deleted after the
  run. Read it with `json.load`:

```python
import json
import os

context = {}
context_path = os.environ.get("GEDIT_CONTEXT")
if context_path:
    with open(context_path, encoding="utf-8") as context_file:
        context = json.load(context_file)
```

That is how the demo scripts do it. A script started by hand in a terminal has no
`GEDIT_CONTEXT`; the lines above then leave `context` empty, and the script should fall back
to defaults, or say what it is missing, rather than fail with a traceback.

What is in the file:

```json
{
  "contract": 2,
  "document": { "path": "/jobs/part42.nc", "name": "part42.nc", "profile": "fanuc-lathe",
                "encoding": "windows-1252", "hasBom": false, "lineEnding": "crlf", "modified": true },
  "input":    { "scope": "selection", "startLine": 120, "endLine": 180,
                "precedingLines": ["%", "O1000 (BRACKET)", "..."], "followingLines": ["..."] },
  "cursor":   { "line": 130, "column": 5 },
  "params":   { "percent": 90 },
  "profile":  { "id": "fanuc-lathe", "syntax": {}, "addresses": {}, "numbering": {} },
  "codes":    [ { "code": "G84", "group": "cycle", "pitchFeed": true } ],
  "machine":  { "id": "lathe-2", "name": "Lathe 2", "choice": "document",
                "params": { "numberInput": { "mode": "increment", "incrementMm": "0.001" },
                            "units": "mm", "diameter": "on",
                            "variants": { "gcodeSystem": "B" },
                            "modalInitial": { "feedmode": "G95" } },
                "source": { "numberInput": "machine", "units": "profile",
                            "diameter": "profile", "variants": { "gcodeSystem": "machine" },
                            "modalInitial": { "feedmode": "machine", "plane": "profile",
                                              "spindlemode": "profile" } } }
}
```

`document` describes the **file**, not stdin: `encoding`, `hasBom` and `lineEnding` say what
the bytes on disk look like, while stdin and stdout are always UTF-8 with LF. gEdit puts the
document's own line ending back when it saves. `modified` is true when the document has
unsaved changes of any kind.

`input.scope` is `"selection"`, `"document"` or `"none"`, already decided: a header's
`selection-or-document` never reaches the script. `startLine` and `endLine` are the lines
stdin covers, counted in the document, from 1 and including both ends. A selection is always
extended to whole lines first. For a whole-document run they are 1 and the last line; for
`none` they are 0.

A number field left empty — and a choice with no default that nobody picked — is not in
`params` at all: read it with `params.get(…)`. An empty text, file or folder field arrives
as `""`, an unticked box as `false`, an empty address list as `[]`.

`profile` is the dialect the document is read with, and `codes` is its code database: every
code with its group and, where it applies, whether its `F` is a thread pitch. A script can
look up what `G84` means **in this dialect** instead of assuming Fanuc. To see everything
that is there, print it once: `print(json.dumps(context["profile"], indent=2))` in a script
with the `panel` output shows it in the **Script Output** panel. `contract: 2` marks the
shape of the file.

Both of them arrive with the document's [machine](machines.md) **already applied**: the
G-code system the machine is set to has picked the code database, its power-on modes are in
the profile, and `syntax.decimalPointSignificant` follows how that control reads numbers.

`machine` is the machine itself. `source` says where each parameter came from — `"machine"`,
`"detected"` or `"profile"` — so a script can tell a value it was told from one it is
assuming. A document with no machine still gets the member: the dialect's documented
defaults, except a G-code system gEdit detected in the program, and the power-on feed mode
that system brings, whose source is then `"detected"`; every other source is `"profile"`.
When the machine has [motion data and limits](machines.md#motion-and-limits), they are in
`machine.motion` and `machine.limits`; a machine without them, or with a broken block, gives
no such member.

`choice` is `"document"` (chosen for this program or remembered for its file; `id` is
`null` when that choice was "none"), `"folder"` (the machine of the folder the program is
saved in), `"default"` (the dialect's default machine) or `"none"` (nothing chosen and no
default set). Test `id`, not `choice`.

`input.precedingLines` is the document lines above `startLine`, so that a script can work
out the modal state — feed mode, the active cycle, constant surface speed — that a selection
is really written in. `input.followingLines` is the lines below `endLine`. Both are for a
selection only. `precedingLines` is **absent** for a whole-document run, which already sees
everything, and for a selection that starts on line 1; for your own scripts both are **absent**
when more than 50,000 lines or about 4 MB of text would have to be sent. A script that needs them and finds
them missing should say so rather than guess. `followingLines` is `[]` for a selection that
ends at the end of the document.

`profile` is the dialect profile as gEdit reads it. A script that moves or computes positions
should stop when `profile["syntax"].get("positionsUnread")` is true: gEdit does not read the
positions of that dialect (Heidenhain DIN/ISO, Fagor), and it cannot call a built-in command to do
it for you. `speedsUnread` says the same of the spindle speeds (Fagor).

Also set for you: `PYTHONUTF8=1` and `PYTHONIOENCODING=utf-8` (so comments with umlauts
survive on Windows), and `PYTHONDONTWRITEBYTECODE=1`, which keeps `__pycache__` out of your
folders. The working directory is the script's own folder, so a helper module or a data file
next to it is found. gEdit sets no `PYTHONPATH`: one of your own reaches the script unchanged.

Write **the result** to stdout and anything else to stderr.

### The output

`output = "replace"` or `"new-document"`: stdout is the new text.

**The trailing-newline rule, in full**, because half of it is a trap. One trailing newline
is dropped **only when the input did not end with one**. So `print("\n".join(lines))` is
right on a program whose file has no final newline, and adds a blank line at the end of one
that has — which is the normal case, and invisible to the person running it. The rule
cannot be better than that: always dropping would eat the real trailing blank line of an
echo written with `sys.stdout.write(text)`.

Write the result with **`sys.stdout.write("\n".join(lines))`**, which is correct either
way, or as the `text` of an envelope (below), which is used exactly as you gave it.

gEdit puts every text it gets back into LF form itself. On Windows `print` writes a line
break as CR LF, and that is fine: the CR is removed before the text reaches the program.

`output = "report"`: stdout is one JSON object. In Python:

```python
print(json.dumps({
    "title": "Tool list",
    "columns": [{"key": "tool", "label": "T"}, {"key": "line", "label": "Line"}],
    "rows": [{"tool": 1, "line": 12}],
    "message": "8 tools, 2 without a description",
    "findings": [{"line": 250, "severity": "warning", "message": "Feed move while the spindle is stopped"}],
}))
```

`title`, `columns` (each with a `key` and a `label`) and `rows` are required; `message` and
`findings` are optional. A row or a finding that carries `line` is clickable. `severity` is
`info`, `warning` or `error`. `line` is a line number of the document, not of stdin: in a
selection run add `context["input"]["startLine"] - 1`. A finding needs `line` and `message`,
or the whole result is refused. At most 1000 findings and 5000 rows are taken, and the
panel says how many more there were.

`envelope = true` on a `replace` or `new-document` script: stdout is always one JSON object
`{"text": …, "message": …, "findings": […]}`, so a script can hand back new text **and** a
summary **and** warnings together. `text` is required and is used exactly as given: the
trailing-newline rule does not apply to it. `message` and `findings` are optional, and
`findings` are as in a report.

### Channels in a script

On a machine with [channel settings](channels.md), the context has one more member,
`channels`. A document with no channels does not have it, so a script that does not care
about channels needs no change, and `contract` stays 2.

```json
"channels": {
  "layout": "single-file",
  "self": null,
  "list": [ { "id": "a", "name": "Turret A", "ranges": [ { "startLine": 3, "endLine": 7 },
                                                         { "startLine": 13, "endLine": 14 } ] },
            { "id": "b", "name": "Turret B", "ranges": [ { "startLine": 8, "endLine": 12 } ] } ],
  "outside": [ { "startLine": 1, "endLine": 2 } ],
  "marks": [ { "id": "P10", "line": 5, "channel": "a", "partners": ["b"], "blocking": true } ]
}
```

- `layout` is `"single-file"` (one program, a section for each channel) or `"multi-file"`
  (one program for each channel).
- `self` is the channel this document is, in `multi-file`. In `single-file` it is `null`,
  because the document holds several.
- `list` has every channel the machine declares. In `single-file` each has `ranges`: every
  stretch of lines that belongs to it, in program order, empty if the channel was not found.
  In `multi-file` each has `file`, `path` and `open`.
- `outside` (`single-file`) holds the stretches that belong to no channel.
- `marks` are the waits found in **this document** only: the line, the channel the wait is
  in, the channels it waits for, and its number (`id`; `""` for a rule that only counts
  and has no code). `channel` is `""` for a wait outside every section. A script never
  receives the text of another file.

Line numbers are the document's, as everywhere in the context, counted from 1 and including
both ends. In a run on a selection the member still describes the whole document: a stretch
may reach beyond the selection, and the script compares it with `input.startLine` and
`input.endLine` itself.

To get the lines of one channel, a script walks its `ranges` over the document's lines. This
one counts the lines of each channel in a single-file program, using the context and the
text it already has:

```python
channels = context.get("channels")
if channels and channels["layout"] == "single-file":
    first = context["input"]["startLine"]          # line number of lines[0]
    for channel in channels["list"]:
        count = 0
        for stretch in channel["ranges"]:
            for number in range(stretch["startLine"], stretch["endLine"] + 1):
                if 0 <= number - first < len(lines):
                    count = count + 1
        print(channel["name"], count)
```

A tool list that groups its rows by channel is the built-in [Tool list](#tool-list); a
script of your own has to do that bookkeeping itself.

### Five rules that matter more than any feature

A script that **counts and lists** is simple, and a pattern that looks for words is enough:
the worst a wrong pattern does is give a wrong list. A script that **changes the program**
can scrap a part. These five rules are about that difference.

1. **For changing numbers, prefer the built-in commands.** **Scale feed rates**, **Scale
   spindle speeds**, **Address arithmetic**, **Translate**, **Rotate** and **Mirror** know
   what is a comment, a string, a variable and an expression in the dialect; they follow the
   modal state (the feed mode, the cycle that is running, constant surface speed), read a
   number the way your machine reads it, keep the precision each value was written with, and
   refuse and list a block they cannot judge. A script of your own has none of that unless
   you write it.
2. **A pattern over raw lines does not know what a comment is.** `re.sub(r"G1", …)` rewrites
   the `G1` inside `(FINISH G1 PASS)`, and a pattern for a number finds the digits of a
   message, a string or a program number. If you change the program in a script, **skip the
   comments** (the demo scripts cut them away before they look: `( … )` on Fanuc, `;` on
   Klartext and Sinumerik) **and keep every other character as it is.** How Python's `re`
   differs from the editor's find, with NC examples, is on
   [Regular expressions](regex.md#in-a-script).
3. **A selection is a fragment of a modal language.** A `G95` three hundred blocks above the
   selection still decides what every `F` in it means. A script that depends on that state
   reads `input.precedingLines` and works it out from there, and says so in a finding when
   the field is absent; or it asks to be run on the whole program (`input = "document"`).
4. **Never widen or narrow a number by accident.** Do not write a value back through a
   `float`: `float("10.")` is 10.0 and `10` is not `10.` on a control that reads a number
   without a point as a count of increments. Change only the characters of the number, keep
   the decimals it was written with, and leave a number alone that you cannot read with
   certainty (a variable, an expression). See [Numbers, and the machine](#numbers-and-the-machine).
5. **When you are not sure, leave the value alone and say so** in a finding on its line —
   the value, the reason, what to do — and **test on a copy** of the program first. Undo
   takes a run back in one step, but a program that has already gone to the machine cannot
   be taken back. Refusing a feed costs one edit; scaling a thread lead scraps the part.

Write for Python 3.9 as well as for the newest release: no `match` statement and no `X | Y`
for types outside annotations, and `from __future__ import annotations` at the top if you use
annotations. A script that you share with colleagues should use the standard library only, so
that it runs on any machine that has Python; one of your own may use a virtual
environment's interpreter.

### Numbers, and the machine

What a number without a decimal point is worth depends on a machine parameter rather than on
the dialect ([Machines](machines.md#why-it-matters-the-number-without-a-decimal-point)).

A script that only **looks for words** or **counts** them can ignore all of it. A script
that **compares** a value with a limit, or **computes** with one, has to ask. What it has
to go on, in the context:

- `machine.params.numberInput`, when the machine or the dialect states one: `mode` is
  `"increment"` (a number without a point counts increments), `"calculator"` (it is read as
  written) or `"scale"` (every number is multiplied by the unit), and `incrementMm` is the
  increment or unit, as text, in a metric program. It is text on purpose: `0.001` has to
  stay `0.001`, and a float cannot promise that.
- `machine.params.units` (`"mm"` or `"inch"`) and, on a lathe, `diameter`.
- `profile.syntax.decimalPointSignificant`, which already follows the machine.
- `machine.source`, to tell a value the machine states from one gEdit assumes.

**Never divide by a thousand yourself, and never assume a point-less word is a count.** The
machine decides, and where no machine was chosen (`machine["id"]` is `null`) gEdit refuses
to decide for it. A script that has to know what a point-less number is worth should list
the word in a finding and say that no machine was chosen, as the built-in commands do. The
built-in **Program checks** lists the readings of every number without a point under
*Machine reading*, and **Extents** counts a position it cannot read as not resolved.

### A minimal example

A script that lists the lines with an optional stop (`M1`), outside comments. It needs only
the standard library, it changes nothing, and it works on a selection as well as on the
whole program.

```python
#!/usr/bin/env python3
# /// gedit
# name = "Optional stops"
# description = "Lists the lines that contain an M1 (optional stop), outside comments."
# input = "selection-or-document"
# output = "report"
# ///
import json
import os
import re
import sys

text = sys.stdin.read()

# What gEdit tells the script about this run (see "What the script gets").
context = {}
context_path = os.environ.get("GEDIT_CONTEXT")
if context_path:
    with open(context_path, encoding="utf-8") as context_file:
        context = json.load(context_file)

# On a selection, the first line of the text is not line 1 of the program.
first_line = context.get("input", {}).get("startLine", 1)

# M1, M01 and M001, but not M10 or M12, and not the M of another word.
stop = re.compile(r"(?<![A-Z])M0*1(?!\d)")

rows = []
for number, line in enumerate(text.split("\n"), start=first_line):
    code = re.sub(r"\([^)]*\)", "", line)    # cut away (comments)
    code = code.split(";")[0]                # and ; comments
    if stop.search(code.upper()):
        rows.append({"line": number, "text": line.strip()})

print(json.dumps({
    "title": "Optional stops",
    "columns": [{"key": "line", "label": "Line"}, {"key": "text", "label": "Block"}],
    "rows": rows,
    "message": str(len(rows)) + " line(s) with M1",
}))
```

Save it as `optional_stops.py` in your scripts folder, **Rescan**, and run it from the Scripts
tab. Each row of the table jumps to its line when you click it.

To try a script without gEdit, give it a program on its standard input. In a terminal on
macOS or Linux:

```text
python3 optional_stops.py < part42.nc
```

and in PowerShell on Windows:

```text
Get-Content part42.nc | python optional_stops.py
```

It prints the JSON that gEdit would turn into the table. There is no `GEDIT_CONTEXT` then, so
the script reads line numbers from 1, which is also what gEdit gives for a whole program.

### Running another program from a script

A script is an ordinary program, so it can start another one: the shop's own formatter, a
checker that reads the NC text, a converter. gEdit has no "external commands" feature of its
own; this is how you get one. The example passes the selection through a tool and replaces
it with what the tool prints.

```python
#!/usr/bin/env python3
# /// gedit
# name = "Format with the shop tool"
# description = "Pass the selection through the shop's own formatter and replace it with the result."
# input = "selection-or-document"
# output = "replace"
# timeout = 60
# ///
import subprocess
import sys

TOOL = ["/opt/shop/bin/ncformat", "--stdin", "--stdout"]   # your program and its arguments

text = sys.stdin.read()
try:
    done = subprocess.run(
        TOOL,
        input=text,
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=45,          # shorter than the script's own `timeout`
    )
except (OSError, subprocess.TimeoutExpired) as err:
    print("Could not run %s: %s" % (TOOL[0], err), file=sys.stderr)
    sys.exit(1)
if done.returncode != 0 or not done.stdout.strip():
    print(done.stderr or "The tool returned nothing.", file=sys.stderr)
    sys.exit(1)
sys.stdout.write(done.stdout.rstrip("\n"))
```

Four habits keep it safe:

- **A list of arguments, never `shell=True`.** A file name or a program fragment must never
  be read as a command line.
- **A timeout on the child, shorter than the script's own.** Stopping a script ends the
  programs it started as well, but a child that hangs should fail with a clear message of
  its own instead of waiting for the script's limit.
- **A failure ends the script with an error.** A non-zero exit means gEdit applies nothing
  and shows what the script wrote on its error output; an empty result in `replace` mode is
  refused too. Never print half an answer.
- **The tool runs with your rights**, like the script. Read it before you trust it with a
  program, and see [Security](#security).

## Script packages

A package is a folder that holds scripts, profiles and code files that belong together, for
example everything one shop uses for its lathes. It is copied in, not installed: gEdit never
downloads a package and has no "install from a link".

Packages live in the `packages` folder next to your settings ([Where things
are](README.md#where-things-are)); **Settings ▸ Packages** shows its path. One package is one
folder inside it:

```text
packages/
  shop-a/
    package.json        optional: name, version, description (a label only)
    scripts/            .py files, one level of group folders
    profiles/           *.json  your profiles, as in the profiles guide
    codes/              *.json  code files, templates included
```

**The folder name is the package.** Use lower case letters, digits, `.`, `_` and `-`, starting
with a letter or digit, at most 64 characters. A folder with another name is listed with the
reason and not read. A name that starts with `.` is skipped. `package.json` only supplies the
name shown on the page, the version and a description; a missing one is a note, a wrong entry
in it is ignored with a note, and nothing in it decides what loads. At most 32 packages are
read, and a folder that is a link is listed with an error and not followed: copy the package
in. If the `packages` folder itself is a link, gEdit lists no packages and says so. Files inside
a package follow the rules of your own files (plain names, at most 1 MB each, UTF-8 text, no
links). Over all packages together gEdit reads at most 32 MB per listing; a file beyond that is
listed as not read.

**The Packages page** shows one row for each package: its name, version, description, how many
scripts, profiles and code files it holds, a switch and any problems. **Reload** reads the folder
again. The switch takes effect at once, without a restart: a package that is off contributes
nothing, no script, no profile and no code file, and its script commands disappear from the
Scripts tab and the palette. The switch is the setting `packages.disabled`, a list of folder
names; a name in it with no folder is kept in case the folder comes back.

**Which one wins.** Where two sources have the same name, the nearer to you wins:

- **Scripts.** The order is the packages by name, your own folder, then your
  extra folders. A script replaces one with the same file name from an earlier source, so your
  own scripts beat a package's, and a package further down the alphabet beats an earlier one.
  The replaced script stays listed, marked as hidden behind the other.
- **Profiles and code files.** A package sits between the built-in files and your own. A profile
  of yours with the id of a package profile replaces it, with a notice. Two packages with a
  profile of one id: the first package by name loads, the second is reported. A package profile
  that uses the id of a built-in profile is reported and not loaded. Code files are laid over the
  built-in ones package by package, then yours, member by member, as for [your own code
  files](profiles.md); every changed meaning is shown as a notice. A profile may extend a
  profile from any layer below it.

A problem says where it is, for example *package shop-a: lathe.json*.

**A package script cannot be edited in place.** Its commands in the Scripts tab are listed
under the package's name. **Edit Script** asks whether to copy it to your scripts folder and edit the copy, and
**Copy to My Scripts** in the palette makes the same copy. The copy goes
to your own folder, shadows the original, and is yours to change. A keyboard shortcut you gave the
original runs the copy from then on. To change the package itself, edit the files in its folder.

**Trust.** A package is as trusted as a script you wrote: its scripts run with your rights (see
[Security](#security)). Switching a package on is your decision, and nothing runs just because a
package is listed. A package that arrives in a [configuration
file](configuration.md#export-and-import) needs the trust tick when it holds scripts.


---

## Security

This is the honest version, because a comfortable one would be misleading.

**A script is an ordinary program with your rights.** It can read and write any file you
can, and reach the network. gEdit cannot sandbox it, and does not pretend to. This is about
every script that runs through Python: the ones you write, the demo scripts once you have
placed them, and the ones in a package or a folder somebody gave you. The built-in commands
are different: they run inside gEdit, start no other program and need no file.

What gEdit does guarantee:

- **Nothing runs by itself.** Not on open, not on save, not on a timer. A script runs
  because you asked for it. The demo scripts are placed only when you ask, and are not run
  when they are placed.
- **Only scripts in the listed folders run**, named by an id the editor validates: no
  path outside a script folder, no `..`, no symlink out of one, and no shell — the
  interpreter is started directly with the script as an argument, so a file name can never
  be read as a command line.
- **The built-in commands cannot be changed from outside.** They are part of gEdit and not
  files, so there is no file to swap.
- **A run is bounded**: a time limit, a **Stop** button, capped output (64 MiB of result,
  1 MiB of error output), and it is killed when the app exits. The processes the script
  started are stopped with it, on Windows too; only a program the script left running after
  it finished by itself stays.

What that does **not** mean: it bounds *which file* runs, for how long and how much it may
say — it says nothing about what is **in** that file. The interpreter and the script
folders are ordinary settings; anything that can change your settings file can point gEdit
at a different interpreter, and **New Script** creates a writable, runnable file by
design.

So the rule is the one at the top of this page: **only run scripts you trust.** Read a
script before you run it, the same way you would read a macro somebody mailed you. They
are short, and they are meant to be read.

## When something does not work

| | |
|---|---|
| The Scripts tab says "Python 3.9 or newer was not found, so the scripts that need it are off", and your own scripts are greyed out | No Python, or one older than 3.9. The built-in commands on the Tools tab still run. Set `Settings ▸ Scripts ▸ Python interpreter` to the interpreter's path |
| A built-in command is not on the Tools tab | It may be for other dialects, or `Settings ▸ Scripts ▸ Show the built-in commands` is off |
| A script of yours is not on the Scripts tab | It may be for other dialects (`profiles` in its header), it may be hidden behind a file of the same name in a later folder, its name or its subfolder's name starts with `_` or `.`, or it sits more than one folder deep. Use **Rescan** after adding it |
| **Edit Script** or **Copy to My Scripts** on a built-in command says *… is built into gEdit and has no script file* | A built-in command is not a file, so there is nothing to open or copy. To start a script of your own, use **Add Demo Scripts** and change one of the examples |
| A script stops with *ModuleNotFoundError: No module named 'gedit_nc'* | gEdit provides no library to import. Make the script read the program from standard input and the context from the `GEDIT_CONTEXT` file itself ([What the script gets](#what-the-script-gets)). A library of your own that you keep beside the script imports, since a script runs in its own folder, but gEdit does not provide or test it |
| It appears under its file name, and the tooltip says the header could not be read | gEdit refused the header (see [The header](#the-header)); it then runs in panel mode and shows raw output only. Fix it, then **Rescan** |
| *The program changed while the script ran* | You typed in the document while it ran, so nothing was applied. Run it again, or take **Open in new tab** |
| *<script> was changed since the script list was loaded* | You edited the script's `input` or `output` and ran it without Rescan. gEdit reloads the list and runs it again with the new header; nothing to do |
| New Script says *Use a plain file name* | The name has one of `/ \ : < > " | ? *` or starts with `_` or `.` |
| It is stopped every time | It needs longer than the time limit: raise `Settings ▸ Scripts ▸ Script timeout` (up to an hour), or set `timeout` in the script's header (up to a day) |
| Nothing comes back at all | Look in the **Script Output** panel: whatever the script wrote to its error output is there |
| The result has a blank line too many at the end | The script printed a final line break with `print` and the program already ended with one. Use `sys.stdout.write("\n".join(lines))` ([The output](#the-output)) |
