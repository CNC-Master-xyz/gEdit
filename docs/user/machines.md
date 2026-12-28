# Machines

A [dialect profile](dialects.md) says how a program is **written**: what a comment looks
like, where the block number goes, which codes exist. A **machine configuration** says how
one particular control **reads** it.

Those are two different questions, and the second one has no answer that holds for a whole
control family. Whether `X50` is fifty millimetres or five hundredths of one, whether the
lathe is set up for G-code system A or B, whether `X` is a diameter when the program
starts, whether the spindle is in feed per revolution before the program says anything —
none of that is a property of "Fanuc", "Okuma" or "Sinumerik". It is a property of the
machine standing in your workshop, set by its parameters when it was commissioned. So it is
yours to tell gEdit, once per machine.

A machine is also not the place for how your programs are *written*. The folder a post
writes into, the numbering step, your own M codes: those belong to a
[profile of your own](profiles.md#profile-or-machine), and a machine can be set up for one.

You do not have to. Everything in this editor works without a single machine configured:
the highlighting, the program map, the code help, the renumbering, the cleanups, the tool
list, the scaling commands, the program checks, the extents and address arithmetic.
What a machine buys you is that gEdit stops saying "I cannot
know that" about the values in your program. A control that runs several programs at once, such as a
twin-turret lathe, has [channel settings](#channels) as well; those are the one thing that needs a machine.

## In brief

- A **dialect** says how a program is written. A **machine** says how one control reads it: whether `X50` is 50 mm or 0.050 mm, which G-code system a lathe uses, whether `X` is a diameter, what is in force at power-on.
- **No machine, no guess.** Where the readings disagree and you have not said which control a program is for, a word gets no value, only the list of readings. Everything else works without a machine.
- Define a machine once under **Settings ▸ Machines**, then pick it in the status bar for a program, or make it the default for its dialect. A machine can also own a folder.
- Your machines are one file. Export and import move them to another computer; an import only adds.
- gEdit never reads your control and never rewrites your program because of a machine setting.

| On this page | |
|---|---|
| [Why it matters](#why-it-matters-the-number-without-a-decimal-point), [The three ways a control reads a number](#the-three-ways-a-control-reads-a-number) | The number without a decimal point |
| [The Numbers table](#the-numbers-table), [What "none" means](#what-none-means) | How a machine's number rule is stated |
| [Defining a machine](#defining-a-machine), [Choosing the machine for a document](#choosing-the-machine-for-a-document), [Folders of a machine](#folders-of-a-machine) | Set up and use a machine |
| [The Fanuc mill](#the-fanuc-mill-the-t-word-and-m6), [The Fanuc lathe](#the-fanuc-lathe), [Okuma](#okuma-the-unit-system-scales-every-number), [Sinumerik](#sinumerik-diameter-programming-and-the-rest) | What each family needs from a machine |
| [Motion and limits](#motion-and-limits), [Channels](#channels) | Rapid rates, travel, channel settings |
| [Where the file is](#where-the-file-is-and-how-to-back-it-up), [Moving machines to another computer](#moving-machines-to-another-computer) | The file, backup, import and export |
| [What gEdit assumes](#what-gedit-assumes-and-what-it-does-not-know) | The defaults, and what is not known |

---

## Why it matters: the number without a decimal point

This is the whole reason the feature exists.

```
G00 X50.  Z2.
G01 X50   Z2   F0.2
```

On a control set to **calculator-type input**, both lines go to the same place: 50 mm in X.
On the same control with that switch off, the second line goes to **0.050 mm** — the digits
are counted in least input increments, and on a metric IS-B machine one increment is a
thousandth of a millimetre. One factor of a thousand, decided by a machine parameter, on
two lines that look almost identical.

CAM output usually writes the point, so most of the time the question never comes up. It
comes up in the programs people edit by hand, in the ones an older post writes, and in the
cycle parameters — a peck depth written as `Q6000` is six millimetres on one machine and
six metres of nonsense on another.

On an Okuma control the point does not even help: there, both lines above can be 50 mm,
0.5 mm or 0.05 mm, depending on the machine's unit system — see
[Okuma](#okuma-the-unit-system-scales-every-number).

gEdit's rule for this is short and it does not bend:

> **No machine, no guess.** Where the presets a dialect knows would read a word
> differently, and you have not said which control this program is for, the word gets no
> value at all. It is reported, not converted.

That is why the status bar says **assumed** next to "Machine: none". It is not a nag. It is
the difference between an editor that is honest and one that is confidently wrong.

## The three ways a control reads a number

gEdit knows three. A machine configuration picks one of the dialect's named presets; a
preset can read some kinds of word differently (below), and a rule of your own can be
written into the file.

| Reading | A word **with** a point | A word **without** a point |
|---|---|---|
| **In increments** | as written | a count of least input increments |
| **As written** | as written | as written |
| **Scaled** | multiplied by the unit | multiplied by the unit |

**In increments** — Fanuc's IS-B and IS-C, with calculator-type input off. `X50.` is
50 mm; `X50` is 50 increments, so 0.050 mm on IS-B (0.001 mm per increment) and 0.0050 mm
on IS-C (0.0001 mm). The point is what makes the difference.

**As written** — Fanuc's calculator-type input. `X50` and `X50.` are both 50 mm, and `G04
U2` is a two-second dwell. This is the default gEdit assumes for the Fanuc lathe profile,
because the turning manuals the project worked from write `G0 X40 W-40` for 40 mm in
exactly this way; it is also the only reading of the Sinumerik profile and what an Okuma
control set to a 1 mm unit does. On the Fanuc lathe, the cycle parameters written in
microns are the exception and are still counted; see
[Not every word is read the same way](#not-every-word-is-read-the-same-way).

**Scaled** — the whole program is measured in a unit the machine parameter names, and the
decimal point changes nothing at all. On an Okuma control set to 10 µm, `X2500` is 25 mm
**and** `X0.5` is 0.005 mm. The Okuma profile offers this reading for its 1 µm and 10 µm
unit systems.

The difference between the first and the third is worth a second look, because they are
easy to confuse. In the first, a decimal point rescues you. In the third, it does not: a
value with a point is scaled exactly like one without.

### Not every word is read the same way

A control can distinguish kinds of word, and gEdit follows it. The classes are:

| Class | Which words | Unit |
|---|---|---|
| Length | axis words, their incremental twins, arc centres, `R`, and the cycle lengths the code database marks as such | mm or inch |
| Angle | the words the profile lists as angular: `C` on a lathe, and on Sinumerik also `AR` and `SF` | degrees |
| Dwell | the dwell word of `G04` — `X` or `U` on Fanuc, `F` on Okuma and Sinumerik — and the `E` dwell of an Okuma cycle | seconds |
| Feed per minute | the feed word while feed per minute is in force | mm/min or in/min |
| Feed per revolution | the feed word while feed per revolution is in force | mm/rev or in/rev |

On the Fanuc presets that count increments, a feed written **without a point** is counted
too, in its own unit: a feed per minute in steps of 1 mm/min (0.01 in/min), a feed per
revolution in steps of 0.01 mm/rev (0.0001 in/rev) on a mill and of 0.0001 mm/rev
(0.000001 in/rev) on a lathe, where a thread lead counts the same way. So `F155` is 155
mm/min whatever the decimal-point setting is, and `F25` as a feed per revolution is 0.25
mm/rev on an IS-B or IS-C mill (on an IS-B lathe `F2500` is 0.25 mm/rev) and 25 mm/rev with
calculator-type input. A feed written with a point is read as written.
That is why the feed limits in the scaling script keep working for a feed per minute even
with no machine chosen, and why a point-less feed per revolution has **no value** until a
machine says which reading applies (the two presets disagree by a factor of a hundred). The
step sizes come from the control's two feed parameters at their documented defaults; they
are marked "verify" with the preset. On Okuma the unit system scales the feeds too, and by a
different factor for a feed per minute than for a feed per revolution.

A feed is not always a feed in the unit that is in force. A thread cutting code's `F` is a
lead, a feed per revolution, only where the code database says the `F` is a lead; a tapping
cycle's `F` follows the feed unit in force (under `G94` it is a feed per minute). On Okuma,
the `F` of `G101`–`G103` is a feed per minute whatever the feed mode is.

Angles and dwells do not follow the metric/inch switch: degrees are degrees and seconds are
seconds in an inch program too. On a Fanuc, a dwell `G04 X…` or `U…` is read as seconds, with
the control's dwell parameters at their defaults; a control set to dwell in revolutions under
feed per revolution (parameter 3405 bit 1), or to a fixed 1 ms step for `P` (parameter 1015
bit 7), is not modelled. On a lathe control that counts in thousandths, `C90000` is
90° and `G04 X2500` is a dwell of 2.5 seconds — in a millimetre program and in an inch
program alike. The Fanuc mill lists `A`, `B` and `C` as angular words, so on an IS-B mill
`C90000` is 90° as well, not 90 mm or 9 inches. The Okuma 10 µm preset has no inch reading
at all (the control has no 10 µm inch system), so an inch value read with it has no value
rather than an invented one.

A few cycle parameters are counts of increments **whatever** the machine's general setting
is: the µm depths and steps (`P`, `Q`) of the Fanuc lathe's `G74`, `G75`, `G76`, `G83` and
`G87`. gEdit knows which ones from the code database, and treats them as counts rather
than as millimetres. That holds on a control that reads positions as written too: the
documentation the project worked from describes one machine on which `X50` is 50 mm *and*
the peck `Q6000` is 6 mm, so "as written" is a statement about positions and not about the
micron parameters of a cycle. The Fanuc lathe's "as written" preset therefore names an
increment of 0.001 mm for those parameters, and its label says so; the mill's label does not,
because the mill has no such parameters (*As written: X50 and X50. are both 50 mm*). The Fanuc mill profile has no such
parameters: there the `Q` of `G73`, `G76`, `G83`, `G84` and `G87` (the peck depth, the shift at
the hole bottom) is an ordinary **length**. Written with a decimal point it is what it says; a `Q`
without a point follows the machine's input increment like any other point-less length (`Q4000` is
4 mm on an IS-B machine), and with no machine chosen it has no value.

A spindle speed is never converted, on any control: `S` is revolutions per minute, or a
cutting speed under constant surface speed, whatever the machine's number settings are.
Counts — a repeat count, a number of holes, a block number, a program number — are never
converted either.

## The Numbers table

Under the choice of how the control reads numbers, the machine's page has a table **Numbers**
with one row for each kind of number: **Length**, **Angle**, **Feed per minute**, **Feed per
revolution** and **Dwell**. It shows what the machine reads, the same answer the hover gives
for a word, never a copy of what is stored. Choosing a number input fills it; a row you change
by hand is saved with the machine, and the choice above then reads **Custom** because no preset
has exactly those rules. You no longer need the file to change a rule. Saving writes the whole number rule, checked by the same rules as the file, and a problem
shows at its row.

| | |
|---|---|
| **Reading** | **In steps of the increment (a number without a point)**: a word with a point is as written, a word without one counts steps. **As written**: both are as written. **Every number times the unit**: the point changes nothing; the increment is the value of a written 1 |
| **Increment** | The step in mm (length and the two feeds), degrees (angle) or seconds (dwell). A decimal number above zero, such as `0.001`. A dwell left without a step of its own counts in the same digits as the length step; the angle step is not used for it |
| **Increment in inch programs** | Only the kinds that follow the program's units: length and the two feeds. See below |

**The inch step.** For a **length**, leave the field empty and gEdit takes a tenth of the metric
step (0.001 mm is 0.0001 inch), which is right on all the controls the project has the manuals
of. For a **feed**, no single rule fits: a Fanuc counts a hundredth of the metric step (1 mm/min
is 0.01 inch/min; 0.0001 mm/rev is 0.000001 inch/rev), an Okuma a tenth. So a feed row that is
read in steps needs its **inch step written**: if you empty it, or change the metric step and
leave the old one, the table refuses to save and says what is missing. The presets that come
with gEdit always carry their inch steps and are never refused. A feed set to "As written" or
"Every number times the unit" needs no inch step to be saved.

**"As written" still counts the cycle values.** On the Fanuc lathe the length step stays in use
under "As written", because the control always takes some cycle values in steps: the `P` and `Q`
of `G74` and `G75`, `P` and `Q` of `G76` (second block) and `Q` of `G83`. That is why the preset
names 0.001 mm even though every position is read as written. If you change that step, those
cycle values read differently; a step that does not match the control's parameters makes them
wrong.

**A word that is read by the block it stands in.** The two blocks of a lathe thread cycle give the
same letter two readings. In `G76 P010060 R0.1` the `P` packs three two-digit numbers (finishing
passes, chamfer, tool angle) and is a count, shown as written and never converted. In
`G76 X.. Z.. P1500 Q300 F1.5` the `P` is the thread height in steps of the least increment of the
axis, as a radius, so on a metric IS-B machine `P1500` is 1.5 mm. The control takes no decimal
point in that word. gEdit tells the block apart by its words and, when it cannot (a block with
neither block's words), gives no value rather than guessing. Hover, the inspector and every
script read the two blocks the same way, and the scripts treat both words as values of the cycle:
Address Arithmetic leaves them as written and lists them.

## What "none" means

"Machine: none" is a perfectly good state. It means: read this program with what the
**dialect** documents, and mark every one of those values as assumed.

Concretely, with no machine:

- Anything that does not depend on the machine is unaffected. Highlighting, the program
  map, hover help, completion, every transformation on the NC tab, comparing, saving — none
  of it changes. (On a Fanuc lathe the hover and completion follow the G-code system in
  force, which gEdit reads off the program when no machine names it.)
- **Scaling still works.** Multiplying a feed by 90 % is unit-free: `F155` becomes `F140`
  whether that `F` means 155 mm/min or 0.155. The scripts do the arithmetic on the number
  as it is written.
- **Comparing with a limit needs a value.** If a feed cannot be given one, the scaling
  script still scales it and tells you it could not check it against your minimum or
  maximum.
- A word whose value depends on the machine is **listed, never converted**. Where gEdit can
  show you what each preset would make of it, it does — the assumed default first.
- The three built-in commands that came with the checks follow the same rule. **Program checks** lists
  the readings of every preset for a word without a point (the **Machine reading** rows);
  **Extents** counts a position it cannot read as "not resolved" instead of putting a guess
  into a minimum or maximum; **Address arithmetic** leaves such a word as written and lists
  it, unless every preset would write the same result.

What that leaves with a value depends on the dialect:

| | With a value, even with no machine | Without a value until you choose a machine |
|---|---|---|
| Fanuc mill | every word written with a point; point-less feeds per minute | point-less lengths, angles and dwells (`X50`, `C90000`, `G04 X2500`), point-less feeds per revolution, and the point-less `Q` of `G73`/`G83` and the other drilling cycles |
| Fanuc lathe | every word written with a point; point-less feeds per minute | point-less lengths, angles and dwells (`X50`, `C90000`, `G04 X2500`), point-less feeds per revolution, and the cycle steps counted in microns (`G83 … Q6000`, `G74`/`G75` `P`/`Q`, `G76 Q`) |
| Okuma OSP lathe | nothing that has a unit: no length, feed, angle or dwell | every length, feed, angle and dwell, `X64.` included |
| Sinumerik 840D (turning) | every word: the control's own language reads a number as written, with or without a point | nothing |

Two things in that table surprise people.

On the **Fanuc lathe**, whose assumed reading is "as written", a cycle parameter that is a
count of increments has **no** value. `G83 ... Q6000` is a six-millimetre peck on a machine
set to thousandths and something else entirely on a machine set up differently, and "as
written" does not answer the question. gEdit says so instead of picking one.

The **IS-A preset** (Fanuc mill and lathe: increments of 0.01 mm, 0.001 inch, 0.01 degree and
0.01 second; feeds as on IS-B) is listed among the readings of a word with no machine, like
IS-B and IS-C. The **Digits** check of Check Program leaves it out when no machine is
chosen, because a word is reported only when it has too many digits under every reading,
and the coarse IS-A reading, which few machines run, would hide every such word under the
others. With a machine set to IS-A the check uses it.

On **Okuma**, nothing with a unit has a value until you choose a machine, not even a word
with a decimal point: the three unit systems read `X64.` as 64 mm, 0.64 mm or 0.064 mm, and
none of them is safer to assume than the others. The scale-feed limits are therefore
skipped, and reported, for every feed of an Okuma program with no machine.

One machine configuration, set up once, ends all of this for every program you open for
that machine.

## Defining a machine

`Settings ▸ Machines`, or **Manage Machines…** from the command palette (`F1`).

1. **Add…**, and pick the dialect this machine runs. It cannot be changed afterwards — a
   machine is a setup of one dialect. (Only dialects that have machine parameters are
   offered. Every built-in dialect has some; Fagor has only the units, the channels and the
   values under **Motion and limits**. A [profile of yours](profiles.md) is offered when the profile it starts from has
   them, with the same fields as that profile.)
2. Fill in the form. What it offers comes from the dialect, so a lathe gets fields a mill
   does not. The form is shown a part at a time: **General**, **Channels** (where the dialect
   has them), **Numbers** and **Motion and limits** are tabs at its top, which stay in place
   while the part scrolls, as do **Save machine** and **Cancel** at its bottom. A part you
   are not looking at keeps what you entered, and a part with a wrong entry has a `!` on its
   tab. The table lists the fields of all parts:

| Field | |
|---|---|
| **Name** | What the status bar and the picker call it. Yours to choose, up to 64 characters and different from every other machine's name, capitals aside: "Lathe 2", "Mill 3", "the old one" |
| **How the control reads numbers** | One of the dialect's presets — on Okuma, the control's unit system; Sinumerik has only one. Every preset's name says what it does to a word with and without a point, so you can pick it without knowing the jargon. A preset the project has taken from a manual and not checked against a machine says **(unconfirmed)** after its name, and the help under the choice says it is the usual setting for this kind of control, not one checked against yours: compare it with your machine's parameters before you rely on it |
| **Point-less feeds** | Fanuc only, and only with one of the increment presets (not *as written*): how the control counts a feed written without a decimal point. The choices differ for a mill and a lathe, because the control's two parameters for it belong to one kind of machine each. **Mill:** *Standard* is a feed per minute in 1 mm/min and a feed per revolution in 0.01 mm/rev; the other choice counts the feed per revolution in thousandths (0.001 mm/rev; parameter 1405 bit 1). **Lathe:** *Standard* is a feed per minute in 1 mm/min and a feed per revolution and thread lead in 0.0001 mm/rev (`F2500` is 0.25 mm/rev); *per minute in thousandths* counts the feed per minute in 0.001 mm/min (parameter 1404 bit 2); *Series 15 format* counts the feed per revolution and the thread lead in 0.01 mm/rev (the old format, parameter 0001 bit 1); *both* does both. You read the parameters off your machine; gEdit does not assume a change. A choice marked **(unconfirmed)** is a documented default, not one checked against a machine. A feed with an inverse-time or per-tooth meaning gets no value in any choice. Without a machine gEdit never applies it |
| **Numbers** | A table on the machine's page, one row for each kind of number: how the control reads it and by what step. Choosing a number input above fills the table; a row you change is saved with the machine. See [The Numbers table](#the-numbers-table) |
| **Units at power-on** | Millimetres or inches — what the control measures in until the program says otherwise |
| **X and U are diameters at power-on** (Fanuc lathe), **X is a diameter at power-on** (Okuma, Sinumerik turning and milling) | Off for a control set to radius programming. The label names the dialect's diameter words, and on Sinumerik this is the diameter programming (`DIAMON`) a program starts with; it defaults to on for turning and to off for the Sinumerik milling profile |
| **G-code system** | Fanuc lathe only: A or B. See [the Fanuc lathe](#the-fanuc-lathe) |
| **U, W, V and H move incrementally** | Fanuc lathe only: *U and W* (the default in G-code system A), *U, W, V and H*, or *none* (the default in system B). See [the Fanuc lathe](#the-fanuc-lathe) |
| **Tool word: offset digits** | Fanuc lathe and Okuma: how a `T` word splits into station and offset. See [the Fanuc lathe](#the-fanuc-lathe) and [Okuma](#okuma-the-unit-system-scales-every-number) |
| **Tool change** | Fanuc lathe: *Turret* (the `T` word changes the tool; the default) or *Tool changer* (`T` selects, `M6` changes); see [the Fanuc lathe](#the-fanuc-lathe). Sinumerik turning (the `T` word changes the tool; the default) and milling (`M6` changes it; the default): whether `M6` changes the tool or a `T` alone does; see [Sinumerik](#sinumerik-diameter-programming-and-the-rest) |
| **Lower turret: tool word** | Mazak series T: how many digits at the end of a `T` without `M6` are the offset. See [Mazak series T](#mazak-series-t-turning) |
| **Counter spindle** | Lathes (Fanuc, Okuma, Sinumerik; on Mazak series T there is a third choice, *Not known*, which is the default there): *Y turns with Z* (the default, verify) or *Y stays*. What the Z mirror for the counter spindle does with `Y`, an incremental `Y` and `J`; see [the Z mirror](scripts.md#the-z-mirror-for-the-counter-spindle) |
| **Language at power-on** | Sinumerik only: *The control starts in the Siemens language* (the default) or *The control starts in ISO mode*. See [Sinumerik](#sinumerik-diameter-programming-and-the-rest) |
| **T on the M6 line** | Fanuc mill only: whether the `T` written on the `M6` line is the tool loaded (the default) or the next tool. See [the Fanuc mill](#the-fanuc-mill-the-t-word-and-m6) |
| **M functions in one block** | Heidenhain (Klartext and DIN/ISO): *Four* (the default: TNC 640, TNC 620 with newer software, TNC 128) or *Two* (iTNC 530, TNC 426 and 430, TNC 320, older TNC 620 and TNC 640). Check Program reports a block with more |
| **Feed mode at power-on**, **Spindle-speed mode at power-on**, **Plane at power-on** and **Positioning at power-on** | What is in force before the program sets it, as far as the dialect offers them — Fanuc mill: feed mode, positioning, plane; Fanuc lathe: feed mode, spindle-speed mode, plane; Okuma: feed mode, positioning, spindle-speed mode; Sinumerik turning and milling: feed mode (the feed type), plane, positioning. "Dialect default" leaves it to the profile |
| **Extra axes** | Sinumerik only: axis names of more than one letter that the machine builder set up, such as `AA`. See [Sinumerik: extra axes and machine builder codes](#sinumerik-extra-axes-and-machine-builder-codes) |
| **Machine builder codes** | Sinumerik only: the G codes the machine builder added (`G810-G829`); hover names them. Same section |
| **Motion and limits** | A page of its own: rapid rates, top feed, tool-change time, peck values, top spindle speed, travel, and the spindle's power, torque and efficiency, all optional and none assumed. See [Motion and limits](#motion-and-limits) |
| **Notes** | Your own note, up to 500 characters. gEdit only stores it |

The feed modes a Fanuc lathe is offered follow its G-code system: `G98`/`G99` in A,
`G94`/`G95` in B. Switching the system resets a power-on code the other system does not have
to "Dialect default", and says which.

The form stops a name over 64 characters and a note over 500 (*Use at most 500 characters.*).
A note that a hand edit of the file made longer makes the machine unusable from the next
start — it is then listed on the Machines page with the reason and cannot be picked until
the note is shortened in the file.

3. **Save machine.**

Afterwards:

- **Edit…** changes a machine.
- **Duplicate…** asks only for a name and copies everything else — the fast way to a second
  machine that differs in one setting, which you then change with **Edit…**.
- **Remove** asks first, because it cannot be undone. A removed machine does not break the
  documents that used it; they fall back to the defaults and say so.
- **Default for its dialect** makes it the machine a document of that dialect gets when
  nothing else applies. On the default machine the same button reads **Not the default any
  more**.

### The power-on distance mode

Whether a program is absolute or incremental before it says so (`G90` or `G91`) is the
**Positioning at power-on** field. It matters to the scripts that add to, or total up,
positions. **Address arithmetic** moves a word only while it knows the program is absolute,
because adding to an incremental word would add the offset twice; **Extents** cannot place
an axis word at all while the mode is not known. A program whose post always writes `G90`
is fine. A program that never does, such as the Fanuc programs of some posts, is read as
"not known" and every word is left as written and listed. The profiles of Fanuc assume
nothing here (Okuma and Sinumerik start absolute, `G90`), because the state after a reset is
a machine setting: if your Fanuc control starts in `G90`, say so in the machine and the
arithmetic and the extents work on those programs.

## Choosing the machine for a document

The status bar, on the right, shows **Machine:** and the machine's name —
**Machine: Lathe 2**, say — or **Machine: none (assumed)**. Click it, or use
**Change Machine…** in the command palette:

- **None (dialect defaults)** — the explicit choice, not the same as never having chosen.
- Every machine of this document's dialect, with the default marked.
- **Other machines…** — the machines of the other dialects, shown when there are any.
  Picking one also switches the document's dialect, because a machine is a setup of one
  dialect.
- **Manage machines…**

A Fanuc lathe document is also offered the Fanuc mill machines, because the lathe profile is
built on the mill one, and with no default of its own it takes the mill's default machine.
A mill machine sets no diameter and no G-code system, so those stay what the lathe profile
assumes. The other way round works too: a Fanuc lathe machine can be chosen for a Fanuc mill
program. Every machine of the same control is offered, and when the machine is for a mill and
the program is for a lathe (or the reverse), gEdit warns you: the picker marks it
**Machine type differs**, the status bar item shows a warning sign, and its hover says that
the machine's diameter and G-code system settings do not apply. Nothing is refused.

Hover the status item and it lists every effective parameter with **where it came from**:
"set by the machine", "detected in this program" or "dialect default, assumed". Nothing in
that list has to be believed; it says who claimed it.

The item is not shown at all for a dialect that has no machine parameters.

A program saved in one of a machine's [folders](#folders-of-a-machine) uses that machine when
you have not chosen one for the file.

**The choice is remembered for that file.** Pick a machine for `WELLE.NC` and it is there
again the next time you open `WELLE.NC`, this afternoon or next month — **None (dialect
defaults)** included, which is why it is a choice of its own rather than the absence of
one. gEdit keeps that for the last 500 files you opened, in its own state file; nothing is
written into the program, and a copy of the file on another computer knows nothing about
it. Once a file has a choice, it keeps it: making another machine the default later does
not change that file. `Settings ▸ Files ▸ Remember where you were in each file` turns the
memory off, and the dialect's default machine takes over again.

A default machine that cannot be used is left out in the same way, and gEdit says so once for
each document: the program is then read with the dialect's defaults.

A remembered machine that is no longer there — you removed it, or you replaced
`machines.json` with a copy that does not have it — is not used: the document falls back to
the dialect's default machine, or to none, and gEdit says so once. Changing a document's
dialect by hand does the same to a machine the new dialect cannot use: gEdit says once that
the machine is not for this profile, and the document takes the new dialect's default
machine, or none.

If the program's content and the machine disagree — a program that reads like G-code system
B opened with a machine set to A — gEdit tells you once and **changes nothing**. The
machine you chose wins. It is your machine; a text file does not get to overrule it. The
notice carries a **Choose Machine…** button that opens the machine picker for the document, in
case the program is the right one and the machine is not; it stays for about ten seconds.

Changing the machine through **Other machines…** changes the dialect and the machine in one
step, so you see only the final message (*now uses machine … and the … dialect*), not a
"not for this profile" notice first.

## Folders of a machine

Many shops keep one folder for each machine, usually the DNC folder the program is sent from.
You can tell gEdit which folders belong to a machine, and a program saved there then uses that
machine **without you picking it**.

On the Machines page (`Settings ▸ Machines`), a machine has a **Folders** section. **Choose folder…** opens the
folder dialog; or type the folder in the field and press **Add folder**. Each folder has
**Include subfolders** (on by default) and **Remove**. A folder is written as a full path: a
drive letter (`D:\DNC\Lathe1`), a network share (`\\server\share\Lathe1`) or a path from the
root (`/dnc/lathe1`). Not a relative path, and not with `..`. A machine has at most 16
folders, each at most 1,024 characters. Each change is saved at once.

Where this sits in the order of choice, from the strongest:

1. **The machine you picked for the document**, including *None*. This is the one remembered
   for the file.
2. **The machine of its folder.** The status bar's hover says *Machine chosen by its folder:
   `\\dnc\lathe1`*.
3. The default machine of the dialect.
4. None.

A program that is not saved yet has no folder, and no folder rule applies to it. A machine
that does not fit the program's dialect is not applied; gEdit says so once and goes on to the
default.

**The longest folder wins.** If `D:\DNC` belongs to *Mill 1* and `D:\DNC\Lathe1` to *Lathe 1*,
a program in `D:\DNC\Lathe1\old` uses *Lathe 1* and one in `D:\DNC\Mill1` uses *Mill 1*. A
folder with *Include subfolders* off holds only the files directly in it.

**Two machines on one folder give none.** If the longest folder that holds a program is
claimed by two machines, gEdit uses neither. It does not guess. The program takes the
dialect's default, the hover names both machines (*The folder … belongs to more than one
machine (…); the profile's default machine is used.*), and the Machines page marks the
folder *Same folder on two machines* where you made it. Take it off one of them.

**gEdit compares the folder as text and does not look at the disk.**

- The letters of a Windows drive or a share name are compared without regard to capitals; on
  Windows and macOS the rest of the path is too; on Linux it is not. `/` and `\` are the same.
- The two ways of writing a letter with an accent (macOS writes "ä" in file names as `a`
  and a dot, a Windows or Linux keyboard writes the single letter) are the same folder.
- A **link** is not followed. A program opened through another spelling of the same folder
  (a mapped drive `Z:\DNC` against the share `\\server\dnc`, a SUBST letter, a link) does not match
  the other spelling: **add each spelling you use**. A program you open from the system
  (a double-click) keeps the spelling it was written with, so `Z:\DNC\part.nc` matches a folder
  written `Z:\DNC`.
- A folder on a share that does not answer costs nothing here, because gEdit never opens it
  for this.

**Duplicate… does not copy the folders.** A folder belongs to one machine, and a
copy with the same folders would put two machines on one folder.

If the folder list in `machines.json` cannot be used (you edited it by hand and the shape is
wrong), only that machine's folders are off: the page shows *The folder list in machines.json
cannot be used, so this machine has no folders*, with **Start the list again**. The rest of
the machine and its file are kept.

Choosing a folder with the dialog also lets gEdit read that folder until you quit, since the
dialog is the way gEdit is told a folder may be used. Typing a path gives gEdit nothing: the
rule only compares text.

## Reading the settings off your machine

gEdit cannot look at your control, and this guide will not print parameter numbers the
project has not verified. What to look for:

- **How numbers are read.** In the control's parameter list, the setting is usually
  described as *calculator-type decimal point input*, *decimal point input*, or as the
  *least input increment* / *increment system* of the axes (IS-A to IS-C on Fanuc). Some
  controls express the same thing as an *input unit* per axis. On a control that scales
  everything, it is a single *unit* parameter for the program — on Okuma, the unit system
  among the control's optional parameters, which has a screen of its own.
- **The G-code system**, on a Fanuc lathe, is its own parameter. The machine's manual
  usually prints the A/B/C table next to it. gEdit offers systems A and B; a system-C lathe
  has no matching choice.
- **The power-on modes** — feed per minute or per revolution, constant surface speed or
  direct rpm, the plane — are parameters too, and on many machines the same list also says
  what a reset restores. On a Sinumerik control they are machine data.
- **Diameter or radius programming** for the turning axis is a parameter as well; on a
  Sinumerik control it is machine data, and the program can switch it with `DIAMON` and
  `DIAMOF`.

If you cannot get at the parameters, the safest test is a program: write the same move with
and without the decimal point, run it dry, and see which one moves how far. Then set gEdit
to match what you saw. On Okuma that test tells you nothing, because the point makes no
difference there; look at a program that is known to be right for that machine instead
(see [Okuma](#okuma-the-unit-system-scales-every-number)).

**Your control's manual and its parameter list are the authority. gEdit is not.**

## The Fanuc mill: the T word and M6

A Fanuc machining centre selects a tool with `T` and changes it with `M6`, and the program
map and the tool list show one entry for each change. Which tool the change loads is a
matter of how the machine builder set up the changer, so gEdit offers two readings of the
`T` that stands on the same line as `M6`, in **T on the M6 line**:

- **Is the tool M6 loads** (the default, verify): `T5 M6` changes to tool 5, and a `T` on
  an earlier line only prepares the next tool.
- **Is the next tool**: `M6` loads the tool of the last `T` written before it, and
  `M6 T5` or `T5 M6` preselects tool 5 for the *next* change. With this reading the first
  `M6` of a program with no `T` before it loads a tool gEdit does not know, and `T0 M6` is
  no tool change.

Tool life management can change the meaning again (the tool going back, or the next tool of
a group), so the machine builder's documentation decides which reading is yours.

## Haas, Mazak and Brother milling

These three are children of the Fanuc mill, each with number presets of its own. Haas has
**Setting 162 off** (assumed) and **on**, with setting 77 for feeds; Mazak has steps of 0.0001 mm
(assumed), steps of 0.001 mm and whole millimetres, after parameter F91. Brother has whole units
(assumed), the smallest step and a finer step, with a choice of its own for feeds. What each
preset does is in [Haas](dialects.md#the-haas-milling-profile),
[Mazak](dialects.md#the-mazak-eiaiso-milling-profile) and
[Brother](dialects.md#the-brother-milling-profile). Fanuc mill machines are offered for their
programs too, and your default Fanuc mill machine is used when the dialect has no default of its
own: its number reading then replaces the dialect's, so give a Haas, Mazak or Brother machine a
configuration of its own.

## Mazak series T, turning

[Mazak EIA/ISO, G-code series T](dialects.md#the-mazak-series-t-turning-profile) is a child of the
Fanuc lathe. A plain turning program of such a machine opens as the Fanuc lathe, so a machine of
this dialect is also a way to get the right one: pick it under **Other machines…** and the
document changes to this dialect. A folder of the machine does not do that, because a folder
applies only when the dialect already fits; for a whole folder of such programs make a
[profile of your own](profiles.md) that starts from this one and names the folder. Everything here comes from the manual and is marked *verify*.

| Setting | What to choose |
|---|---|
| **How numbers are read** | Steps of 0.0001 mm (assumed), steps of 0.001 mm (parameter `F91` bit 0 at 1) or whole millimetres (`F91` bit 5) |
| **Lower turret: tool word** | *By length* (the default): `T0101` is tool 1 with offset 01, `T001001` is tool 1 with offset 001. *The last three digits are the offset* (parameter `F162` bit 4 at 1): `T1001` is tool 1 with offset 001. The tool of the upper turret, in front of `M6`, is read the same way on both |
| **Counter spindle** | *Not known* (the default): the Z mirror refuses a program that moves `Y`, because the manual does not say how `Y` runs on the second spindle. Look at the machine and choose *Y turns with Z* or *Y stays* |
| **Power-on codes** | Feed per minute (`G98`) or per revolution (`G99`, assumed) at the start is parameter `F93` |
| **Channels** | *Two turrets in one file* for programs with `G109 L1` and `G109 L2`: each turret gets its own rows in the tool list, and Check Wait Codes compares the waits `M950` to `M997` and the `P` words that stand alone in a block |

Fanuc lathe machines are offered for these programs too, and your default Fanuc lathe machine is
used when this dialect has no default of its own. Its number reading, its *Counter spindle*, its unit,
its diameter setting and its power-on codes then count: with a machine that starts in `G98`, every feed
of the Mazak program is read per minute. So give the Mazak a configuration of its own.

## The Fanuc lathe

Turning brings four things a mill program does not have.

**X is a diameter.** On the Fanuc lathe profile gEdit assumes diameter programming is on at
power-on, which is the usual setup for turning, and a machine configuration can say
otherwise.

**G-code system A or B.** On a Fanuc lathe the same numbers mean different things depending
on a parameter: the feed-mode codes, the speed clamp and some of the threading cycles change
with it ([dialects.md](dialects.md#the-fanuc-iso-lathe-profile) lists them). Same program
text, different meaning. gEdit treats this as a machine setting, because that is what it is.

With no machine, gEdit reads the program and decides from what is in it — a `G50 S2500`
points at A; a `G92 S2500` or a `G77`, `G78` or `G79` points at B; the feed-mode codes count
a little — and it needs a clear margin before it acts on that. A program that says nothing
either way, or not clearly enough, is read in system A. The status item's tooltip shows
what it settled on: "detected in this program" when the program pointed clearly one way,
"dialect default, assumed" when it fell back to A. **A machine that names the system always
wins over what the text looks like.**

**The tool word changes the tool.** A turret lathe has no `M6`: a `T` word is station plus
offset, and a `T…00` offset cancel is not a change — see
[dialects.md](dialects.md#the-fanuc-iso-lathe-profile). How many of the digits are the
offset depends on the machine's tool offset memory, so it is a setting:

| *Tool word: offset digits* | `T12` | `T0101` | `T12012` | `T12345` |
|---|---|---|---|---|
| **By length** (the default, verify) | the station alone | station 1, offset 01 | station 12, offset 012 | station 12, offset 345 |
| **The last two digits** ("3 + 2") | the station alone | station 1, offset 01 | station 120, offset 12 | station 123, offset 45 |
| **The last three digits** ("2 + 3") | the station alone | station 0, offset 101 | station 12, offset 012 | station 12, offset 345 |
| The last digit | station 1, offset 2 | station 010, offset 1 | station 1201, offset 2 | station 1234, offset 5 |

**By length** is what you get with no machine, or a machine that has not set this: one or two
digits are the station, three or four digits are the station and a two-digit offset
(`T101`, `T0101`), and five digits are a two-digit station and a three-digit offset
(`T12012`, `T21000`). For most posts that is right, and you need not set anything.

One reading here is a choice and not a fact. A control with two-digit offsets reads the short
word `T12` as tool 0 with offset 12; gEdit reads it as station 12, because the posts that
write short words mean the station (marked "verify"). If your machine reads `T12` the way
the manual says, choose the setting that matches your offsets.

Set the choice when your machine's offset memory is arranged otherwise:

- **3 + 2** when five-digit words are three digits of station and two of offset, as on a
  turret with more than a hundred stations. With it, `T12345` is station 123, and the
  program map and the tool list show 123.
- **2 + 3** when the offset is always three digits, also in the short words. Then a
  four-digit `T0101` is tool 0, offset 101, which is no tool change; do not pick it for a
  machine that writes four-digit words with two-digit offsets.

A word whose offset is all zeros (`T0100`, `T12000` by length, `T120` under the last-digit
reading) cancels the offset and is no tool change, in every reading. That holds for a `T0100`
after a tool is in the turret; a program that begins with `T0300` and no tool before it
still selects station 3 on the control, and gEdit does not show it as a change. Two more rules hold in
every reading: **a zero offset next to `M6` is a tool change** (`M06 T21000` loads tool 21, as
a mill-turn does for its milling spindle), and **a machining block with a three-digit `G` code
has no tool change**, because the `T` in `G183 Z-5. T5 F20` belongs to the builder's cycle.
Without an axis word (`G180 T0202`) gEdit cannot say whether the `T` calls a tool, and shows it as
a tool it cannot read.

**The G-code system also decides what some blocks are.** A `G92` with `I` and `K` is a
thread cycle in system A and the coordinate system in B; read as system A, a program that
is really system B shows a thread under constant surface speed in the **Program checks**
where there is none. A program that carries no marker of its system is read as A, so
choose the machine for such a program rather than trust the guess.

**Which words are incremental.** `U` and `W` are the incremental twins of `X` and `Z` in
G-code system A, where `G90`/`G91` are cycles, and the documented default is that they are in
system B as well. Some system-B machines do not accept them, and a lathe with a Y axis may
also use `V` (for `Y`) and `H` (for `C`). *U, W, V and H move incrementally* has three
choices: *U and W* (the default in system A, verify), *U, W, V and H*, and *none* — `G91` is
then the only incremental mode, and `U` is no longer an incremental diameter. When you choose
G-code system B, the choice moves to *none* by itself, as the cycle formats of system B have
no `U` and `W`; set it by hand if your system-B machine accepts them, and your choice stays
when you switch the system afterwards. The choice decides what a script or a check makes of
those words; a program is never rewritten by it.

**Turret or tool changer.** *Tool change* has two choices. **Turret** (the default, verify):
the `T` word indexes the station and changes the tool, as described above. **Tool changer**:
`T` only selects the tool and `M6` changes it (the control's parameter 5040 bit 3 says which
your machine is). With the second choice the tool is the `T` on the `M6` line or the last one
before it, and a `T0 M6` is no change.

**The counter spindle.** The Z mirror turns a program for the main spindle into one for the
counter spindle. On some machines `Y` changes sign with `Z` there, on others it stays as it
is, and the manuals of the controls differ. *Counter spindle* sets which your machine does:
**Y turns with Z** (the default, marked "verify": `Y`, an incremental `Y` and the arc centre
word `J` change sign about the turning axis) or **Y stays**. Look at the counter spindle of
your machine before you rely on a mirrored program that uses `Y`. With **Y stays** the Z mirror
leaves `Y`, an incremental `Y` and `J` as written; `Z`, `W` and `K` turn in both cases. A machine
that was saved before the setting existed reads as **Y turns with Z**.

**Feeds without a decimal point.** On the increment presets a lathe counts a feed per
revolution written without a point (and a thread lead) in steps of 0.0001 mm: `G99 F2500` is
0.25 mm/rev, and the feed per minute in steps of 1 mm/min. A control set to the older Series
15 format counts the feed per revolution in 0.01 mm/rev (`F25`); choose *Series 15 format* in
**Point-less feeds** for it ([the field table](#defining-a-machine)). A lathe machine stored
before this was a choice shows *Series 15 format*, so its program reads as before. On such a
machine the `R` of a drilling cycle (`G83` to `G89`) can be an absolute position (parameter 5102
bit 6), so [Translate](scripts.md#translate) leaves it as written and lists it in an information
row, with no refusal.

**Three things Check Program says about a lathe.** *Pass repeated* (Fanuc lathes only) warns about a block that
moves nothing, such as an empty or blank line, a comment, a block with only `M`, `S`, `T` or `F` words or only a modal `G` code, while a single pass (`G90`, `G92`, `G94`; system B `G77`, `G78`, `G79`) is in
force: the control runs the pass again there. *G-code system* warns once when a program is
written the way G-code system C writes it (`G70` or `G71` alone, `G20`, `G21` or `G24` with a
position and a feed), which gEdit does not read: the hint is in the check and not at file
open, because a machine cannot be set to system C. And *Tool word* reports words the
machine's tool-word format does not describe. See
[Program checks](scripts.md#program-checks).

**What the tool-word reading does not cover.** A Fanuc `T` word can have up to eight digits
(parameter 3032); gEdit reads up to five. `T0300` with no tool before it still selects
station 3 on the control, and gEdit does not show it as a tool change.

**A feed can be a thread lead.** In a threading or tapping cycle the `F` word carries a lead
rather than a feed rate, and scaling it cuts a different thread. Which codes those are
depends on the G-code system, which is one more reason to get the system right — but gEdit
also refuses the codes that thread in the other system, so the protection does not hang on
it. Hover says so on the block, and the scaling script refuses those blocks and lists them.
The codes are in [dialects.md](dialects.md#the-fanuc-iso-lathe-profile).

The power-on state the Fanuc lathe profile assumes is feed per revolution, direct rpm and
the ZX plane (in system B, feed per revolution is written `G95`). Those are documented
defaults, and a machine configuration is how you correct them.

## Okuma: the unit system scales every number

An Okuma OSP control neither counts increments nor cares about the decimal point. It has one
setting — the **unit system** — that says what a written "1" is worth, and it multiplies
every number of the program by it: 1 mm, 10 µm or 1 µm on a metric machine, 1 inch or
1/10000 inch on an inch machine. What that does to a program:

| | Unit 1 mm | Unit 10 µm | Unit 1 µm |
|---|---|---|---|
| 10 mm in X is written | `X10` or `X10.` | `X1000` | `X10000` |
| `X64.` is | 64 mm | 0.64 mm | 0.064 mm |
| A feed of 0.25 mm/rev is written | `F0.25` | `F25` | `F250` |
| A dwell of 2 seconds is written | `G04 F2` | `G04 F20` | `G04 F200` |

> **A decimal point does not protect you on this control.** A program full of points —
> `G01 X64. Z-40. F0.25` — is 64 mm on a machine set to 1 mm and 0.064 mm on one set to
> 1 µm. The unit system is not a question about hand-written programs without points; it
> decides what **every** number in **every** program means, and it has to be right for
> each Okuma machine you set up.

What a written "1" is worth also depends on the kind of word:

| Unit system | Length, feed per revolution | Feed per minute | Angle | Dwell |
|---|---|---|---|---|
| 1 mm | 1 mm, 1 mm/rev | 1 mm/min | 1° | 1 s |
| 10 µm (metric only) | 0.01 mm, 0.01 mm/rev | 1 mm/min | 0.01° | 0.1 s |
| 1 µm | 0.001 mm, 0.001 mm/rev | 0.1 mm/min | 0.001° | 0.01 s |
| 1 inch | 1 in, 1 in/rev | 1 in/min | 1° | 1 s |
| 1/10000 inch | 0.0001 in, 0.0001 in/rev | 0.01 in/min | 0.001° | 0.01 s |

A length is a position, an arc centre or a length inside a cycle; a dwell is the `F` of
`G04` or the `E` dwell of a cycle. `S`, a spindle or cutting speed, is never scaled.

The Okuma profile offers three presets, named after the unit and each with its own examples
in the name:

- **Unit 1 mm** — every number as written. The assumed default.
- **Unit 1 µm** — every number scaled, point or not.
- **Unit 10 µm, metric only** — every number scaled, point or not. There is no 10 µm inch
  system on this control, so do not combine this preset with inches.

An inch machine takes "Unit 1 mm" for a 1-inch system and "Unit 1 µm" for a 1/10000-inch
one, and sets **Units at power-on** to inches.

**With no machine, no Okuma value is computed at all** (see
[What "none" means](#what-none-means)). That is not caution for its own sake: the three
presets disagree about every length, feed, angle and dwell by factors of ten to a thousand,
with or without a point, so there is no reading that is safe to assume.

**How to tell which unit system a machine uses.** The control shows it on the screen of its
optional parameters; that is the authority. If you cannot get at it, look at a program that
is known to run correctly on that machine: a 64 mm diameter written as `X64` or `X64.` is a
1 mm machine, `X6400` a 10 µm machine and `X64000` a 1 µm machine. Do not find out by
moving the machine.

**Tool word: offset digits.** A machine with up to 99 tool offsets writes a tool as
station plus a two-digit offset (`T0101`); the default is that reading, marked "verify", and
it fits a lathe that uses a few of about 64 offsets. Under it a word has three, four or six
digits: `T0101` and `T101` are station 1 with offset 01, and `T100` is a tool change too
(station 1, offset 00), because the control indexes turret 1 on it; a word of one, two or five
digits is not read, and `T012` (station 0) is no tool. A machine with 200 or more offsets
writes the offset with three digits, and `T2000` is then station 2 and not tool 20: choose
*Three-digit offsets*. Under that reading a word has three, four, five or seven digits
(`T100`, `T2000`, `T12345`, `T0102003`); a six-digit word fits neither split and is not read
as a tool change. So an Okuma `T010101` in a program for such a machine is no tool change in
the program map or the tool list, and [Check Program](scripts.md#program-checks) warns about
it in its *Tool word* check ("not a tool word this machine's tool-word format describes").

**The setting also splits `TL=`**, the tool call of a lathe with a tool changer. It has six
digits either way: `TL=012112` is tool 21 with offset 12 under two-digit offsets, and tool 12
with offset 112 under three-digit offsets. gEdit cannot see from the program which one is
meant, so set this for a machine with 200 or more offsets. `TD=` and `TS=` do not depend on
it: their last four digits are the tool. The other tool words of such a lathe are in
[dialects.md](dialects.md#the-okuma-osp-lathe-profile). A milling program uses the
[machining-centre dialect](dialects.md#the-okuma-osp-machining-centre-profile), where `T`
prepares the next tool and `M06` changes it; it has no tool-word setting.

**The machining centre** has the same three unit systems and a fourth preset, **The point
decides**: `X50.` is 50 mm and `X50` is 0.05 mm. Its angle unit at 10 µm is 0.001°, not the
lathe's 0.01°. Feed and dwell units are set separately on the machine, so check them.

The other Okuma parameters are simpler: **X is a diameter**, in incremental mode too, and
the profile assumes the state after a reset that the manual describes — feed per revolution
(`G95`) and absolute positions (`G90`). The form also offers **Spindle-speed mode at
power-on** (`G96` or `G97`), for which the profile assumes nothing.

## Sinumerik: diameter programming and the rest

**Diameter programming is on at the start of a program.** On a Sinumerik turning machine,
`X` can be written as a diameter (`DIAMON`) or as a radius (`DIAMOF`), and which one the
control starts with is machine data. Out of the box the control starts with radius
programming (`DIAMOF`); the machine builder can change that, and turning machines are often
set up with diameter programming on. gEdit's turning profile assumes **on** — a decision
taken for this turning profile, and its documented default. The status item shows it as
assumed until a machine says otherwise; a machine whose control starts with radius
programming switches off the setting that makes `X` a diameter at power-on.

From there the program's own codes decide, block by block, and the modal state a script
sees follows them:

- `DIAMON` — `X` is a diameter from here on;
- `DIAMOF` — `X` is a radius from here on;
- `DIAM90` — an absolute `X` is a diameter and an incremental one (under `G91`) a radius.
  `G91 X-1` after `DIAM90` moves the tool 1 mm towards the axis, not 0.5 mm.

**How numbers are read.** **As written**: `X50` and `X50.` are both 50 mm, `F0.2` is
0.2 mm/rev and `G4 F2` waits two seconds. The control's programming manual settles this for
its own language — a number without a point is that number, not a count of increments — so
it is the one reading the profile offers, and a Sinumerik program has its values with no
machine chosen. A program written for the control's ISO mode is Fanuc-style code and belongs to a
Fanuc profile and a Fanuc machine: numbers **As written**, and for turning G-code system B,
unless your control is set otherwise. How such a program opens is under
[Sinumerik in ISO mode](dialects.md#sinumerik-in-iso-mode).

**Language at power-on.** A Siemens control can be set to start every program in ISO mode, where it
reads Fanuc-style code until a `G290` (machine data 20150, `$MC_GCODE_RESET_VALUES[46]`: 1 is the
Siemens language, 2 is ISO mode; look it up on your control). The default is the Siemens language. For
a control that starts in ISO mode choose **The control starts in ISO mode**: gEdit then takes each
program as ISO code from its first line to its first `G290`, and the commands that would read these
lines wrongly refuse. A program that starts with `PROC` is Siemens code on both. What refuses, and
what to do with a program that has no `G290`, is under
[Sinumerik in ISO mode](dialects.md#sinumerik-in-iso-mode). Without a machine, or with the default,
nothing changes.

**WFL Millturn.** Neither choice of *X is a diameter at power-on* fits these machines: the
builder's tool changes `TLCH1` and `TLCH4` switch `X1` between diameter and radius by themselves,
and gEdit does not know that. See [Machine builders on Sinumerik](dialects.md#machine-builders-on-sinumerik).

**Sinumerik turning: the tool change.** The turning profile has the same *Tool change* choice
as milling, with the other default: **`T` changes the tool, no `M6`** (a turret, machine data
`MD22550` = 0; verify). A machine with a chain, disc or plane magazine, where `T` selects and
`M6` changes (`MD22550` = 1, which also happens on a mill-turn), chooses **`M6` loads the
tool selected with `T`**. With tool management on, `T=5` is a magazine location and not
tool number 5; gEdit shows it as tool 5.

**Sinumerik milling.** The milling profile has the same parameters. Its diameter setting
defaults to off, and it assumes the plane `G17` and feed per minute (`G94`) at power-on, where
the turning profile assumes `G18` and `G95`.

**How the tool is changed (milling).** *Tool change* has two choices. **`M6` loads the tool
selected with `T`** is the default (verify): `T="DRILL_D8" M6` changes the tool, and a `T`
alone only selects the next one, so the program map and the tool list show one entry for each
tool. **`T` changes the tool, no `M6`** is for a machine that is set up to change the tool at
the `T` word itself, as a lathe does (`N10 T5` is the change). The Siemens programming manual
says that the machine builder sets the type of tool change, so gEdit cannot know it from the
program alone. Without a machine, gEdit looks at the program: any `M6` means the first
choice; a program with lone `T` words and no `M6` is read as the second. A machine you set
up wins over both. gEdit never reads `L6` as a tool change; it stays a subprogram call in
the map.

**Power-on state.** The turning profile assumes the turning plane (`G18`) and feed per
revolution (`G95`). Both are machine data on the control, and both can be corrected per machine, under
**Feed mode at power-on** and **Plane at power-on**; the positioning (`G90`/`G91`) under
**Positioning at power-on**. On this control the constant cutting speed is part of the feed
type — `G96` is a feed per revolution with a cutting speed, `G961` the same with a feed per
minute — so a machine that powers on in one of them sets it in the same field as the feed
mode.

**Tools.** Whether a post writes `T="ROUGH_80"` or `T3 D1` depends on whether the control
is set up to manage its tools by name — a setup of the control, like the others here — but
it is not a setting in gEdit, because gEdit reads both forms as a tool change (see
[dialects.md](dialects.md#the-sinumerik-840d-turning-profile)).

## Sinumerik: extra axes and machine builder codes

Two fields of a Sinumerik machine (turning and milling) describe what the machine builder added
to the control. Both are empty by default, and a machine without them reads a program as before.

**Extra axes.** The control names its axes with one letter (`X`, `Y`, `Z`, `A`, `B`, `C`), and the
machine builder can add axes with longer names, such as `AA` or `BB`. The control's programming
manual says an equals sign belongs between an address of more than one letter and its value, so
the form to write is **`AA=90`**. List the name (2 to 8 capital letters) under **Extra axes**,
separated by commas, and write `rotary` after a name that turns in degrees (`AA, BB rotary`):
gEdit then reads `AA=90` as a move of the axis `AA`, with a length (or an angle for a rotary one),
shows it in hover and the inspector and counts it in the extents. Without the entry `AA=90` is an
assignment.

Some programs write the value directly, `AA90`. A standard control reads that as the name of a
program, not as the axis `AA` with the value 90; the manual has no such form. Listing a name
nevertheless makes gEdit read both `AA=90` and `AA90` as axis words, because programs of this
kind exist, so list a name only if your machine reads it as an axis. `AA90X10` reads as `AA90`
and `X10`; `AAX1`, a name without a value and anything in a comment stay what they were. The
colour of such a word in the editor does not change: the colouring belongs to the dialect and
not to the machine.

A name may not be a word the dialect already reads: an axis, centre, feed or tool address, a
keyword such as `TRANS` or `MCALL`, a code, or a word of the Sinumerik language that takes a value,
such as `AP`, `RP`, `TURN`, `POS` or `POSA`. The control does not take its fixed words (`POS`) as an
axis name either. Some addresses (`AP`, `TURN`) the machine builder can rename; gEdit cannot see
that and refuses them all. The form says what the word already is.
The scripts that move a program treat an extra axis like the axes they do not move (a Fanuc
mill's `U`, `V` or `W`): **Translate, Rotate and Mirror leave its words as written.** Translate
says so in an information row that names the words it left, so that a user whose `AA` runs along
`X` sees that it did not move and changes it by hand. A rotary extra axis is left without a row,
as `C` is, and while it stands away from 0 it stops Translate, Rotate, Mirror and Address
Arithmetic as `A`, `B` and `C` do: gEdit cannot know what it turns. A script that cannot tell what a word is still refuses; nothing here makes it guess.

**Machine builder codes.** The control reserves two groups of G codes for the machine builder,
`G810` to `G819` and `G820` to `G829`, and `OEMIPO1` and `OEMIPO2` for the same purpose among the
interpolation codes. Under **Machine builder codes** write the ones your machine uses, in the
form of the wait codes: `G810-G829`. Only G codes can be listed. A code the code database
already knows is refused. The only difference is **hover and the inspector**: such a code is
named *a code of the machine builder (its meaning is in the machine's documentation)* instead of
*unknown code*. Every script and check still reads it as a code gEdit does not know, so a
script that needs to know what a block does still refuses it.

## Motion and limits

The page **Motion and limits** of the machine form holds what the machine's own documentation
says about how fast it moves, how far it goes and how strong its spindle is. The page has two halves,
**Motion** (the rates, the tool change and the peck values) and **Limits** (the spindle and the
travel); the buttons under **Units** show one or the other. A half with a value that cannot be
saved has a `!` on its button. Three built-in
commands read it: [Statistics and Time](scripts.md#statistics-and-time) for the estimated time,
[Expand Drilling Cycles](scripts.md#expand-drilling-cycles) for the two peck values, and the
**Spindle speed limit** and **Travel** checks of
[Program checks](scripts.md#program-checks). The [calculator's power and torque cards](calculator.md#power-and-torque) read
the spindle power, the spindle torque and the efficiency.

**Every value is optional and none has a default.** gEdit never fills in a typical rapid
rate or a typical travel: the number is on your machine's data sheet or parameter list, or it
is not set. A field left empty is *not set*, and whatever needs it says so, rather than
assuming. The page never changes a program; it only decides what the scripts may tell you.

| Field | What it is |
|---|---|
| **Units** | **Millimetres** or **Inches**, or *Not set*. Every length and rate on the page is read in it, the two peck values included. Choose it first: the numbers are refused until you have. Expand Drilling Cycles prefills its field **Units of the peck values** from it and converts the peck values to the units of the program |
| **Rapid rate** of each axis (per minute; for a rotary axis, degrees per minute) | How fast that axis moves at rapid. The estimate needs the rate of every axis a rapid move uses |
| **How a rapid move runs** | *Straight line: all axes arrive together*, or *Each axis at its own rate*. Left empty, a straight line is assumed and the time estimate says so |
| **Top cutting feed** (per minute) | A programmed feed above it is cut back to it in the estimate |
| **Tool change time** (seconds) | How long one tool change takes |
| **Retract of a high-speed peck, G73** and **Clearance of a deep peck, G83** | The two settings of the control that a peck cycle needs. They only **fill in** the forms of Expand Drilling Cycles and Statistics and Time; you can change them there for a run (with their units, in Expand Drilling Cycles) |
| **Top spindle speed**: main spindle (rpm), other spindles | The most the spindle turns. The main spindle is the one the plain `S` word drives. Other spindles are written one per entry as the speed address, `=`, the top speed: `S2=4000`, `SB=3000` |
| **Spindle power** (kW) | The rated power of the main spindle. The calculator's power and torque cards flag a result that needs more |
| **Spindle torque** (Nm) | The most torque the main spindle gives. The power and torque cards flag a result that needs more |
| **Efficiency** (%) | How much of the drive's power reaches the tool, above 0 and at most 100. With it the cards work out the power at the spindle; without it a power is labelled *at the tool* |
| **Travel** in machine coordinates, lowest and highest of each axis | How far the axis can go. Enter **both ends or neither**, and the lowest has to be below the highest. Program checks compares a position in machine coordinates (`G53`, `SUPA`, `M91`; `G15 H0` and `G16 H0` on an Okuma machining centre) with it (an error), and the span of the positions in work coordinates (a warning when the program spans more than the travel) |

**Power, torque and efficiency** are for the calculator: no built-in command reads them, and
they change nothing in Program checks or in the time estimate. All three are optional, one
number each, and always in kW, Nm and percent, on a machine set to inches too. A field left
empty flags nothing. A spindle has less power at low speed than its rated power, which one
number cannot show: the power flag is a rough check, so compare a slow cut with the power
curve in the machine's manual.

**gEdit 1.2.0 or earlier** does not know these three settings. When the file holds one of
them, that version shows the machine's limits block as one it cannot use. The machine keeps
working, but the old version **checks neither the top spindle speed nor the travel** for it,
and Program checks does not say so. The settings stay in the file. They are lost only if you
change a field on the **Motion and limits** page of the old version and save.

**A lathe's X travel is a diameter.** The X travel is entered the way the program writes X on
that lathe, as a diameter, not as the radius the slide moves. A travel of 0 to 200 on a lathe
whose `X` is a diameter means a part up to 200 mm across. On a machine whose `X` is a radius
word, enter the radius.

**Help from the form.** A number that cannot be right is stopped where you type it and says
what is expected: a rate above 0, a time of 0 or more, both ends of a travel, a spindle
entry that is not a speed address followed by `=` and a number.

**A block that cannot be used.** If you edit the file by hand and the motion or limits block
is broken, the machine keeps working without it, the scripts get no value from it, and the
page shows the block in a box (*This block is kept as written but cannot be used*) so that
nothing is lost silently. Changing a field rewrites the block from the fields, which removes
what the fields do not show; **Start this page again** clears it.

**What it is not.** It is not a simulation and it is not read from the control. The time
estimate stays a lower bound however well the page is filled in
([Statistics and Time](scripts.md#statistics-and-time)).

## Channels

A control that runs more than one program at once — two turrets, two paths, two channels —
needs a few more settings from you: where the channels are in the program, and which codes
make one wait for another. What channels are, and what gEdit does with them, is in
[Channels](channels.md). This section is the form.

The **Channels** step sits under the other fields of a machine of the Fanuc lathe, Mazak series T,
Okuma, Sinumerik (turning or milling) or Fagor dialect. A Fanuc mill, Klartext and Heidenhain DIN/ISO have none. A machine
with no channel settings, or with *No channels*, reads every program as one stream.

For Sinumerik there are six presets. Two of them are named after a machine builder: **DMG MORI
structure programs** (the files `1000.MPF` and `2000.MPF`, waits that name `WAIT_K1` and
`WAIT_K2`) rests on the builder's training books, and **WFL Millturn** (the wait cycle `SYNC(n)`)
on the builder's programming manual. Neither was tried on a machine. The one for an archive with
`%_N_1_0_MPF` and `%_N_2_0_MPF` also reads the short names `%_N_1_MPF` and `%_N_2_MPF`. A machine
you set up with it earlier keeps its old patterns: press **Use this preset** again.

| Part of the step | What it holds |
|---|---|
| **Start from a preset** | The documented defaults of the control, each marked *verify*. **Use this preset** copies it into this machine. On a machine that already has settings it asks first: *Replace the channel settings below with this preset?* with **Replace** and **Keep mine**. The preset is never applied without that button. See [the presets](channels.md#presets-and-what-to-check-on-your-machine) |
| **How are the channels stored?** | *No channels*, *All in one program, one section for each …* or *One program for each …*. The word is the one your channels use: path, turret or channel |
| **Stops and ends count as waits** | A tick, off by default. See [stops and ends](channels.md#stops-and-ends) |
| **The channels** | A short name, a name for reports, and **Also written as** for the other spellings (`G13`). Two to 32 channels, in the order they are shown. For one program per channel, also the file name of each. **Add a path**, and the arrows and **Remove** on each row |
| **Wait codes** | One block for each kind of wait: its name, **Wait codes** (a list like `M900-M999, M300` with a live preview), *What is checked*, *Paths named by* and *A wait without a P word means*, and a tick *These codes make a path wait* (untick it for a code that only sets a flag; it is shown but never checked). See [the wait codes](channels.md#the-wait-codes) and [what kind of wait it is](channels.md#what-kind-of-wait-it-is) |
| **File name of the first path** (Advanced, one program per channel) | For a control that writes the program of the first path **without** an extension, `SHAFT`, while the others have one (`SHAFT.P-2`). A pattern with `(?<stem>…)` and no `(?<channel>…)`, such as `^(?<stem>[^.]+)$`. Empty: no file is taken as the first path by this rule. Mark it *verify* until you have seen your own machine write it; a program in a folder without an extension then reads as path 1. See [when the names do not tell](channels.md#when-the-names-do-not-tell) |
| **Advanced** | Closed unless the settings need it. The patterns that find a section start and end, the tick **Section lines take no block number** (one program only, off by default: [see the channels page](channels.md#section-lines-without-a-block-number)), the file names, a marker in the program, and, per rule, a start and digits or a pattern, and a pattern for the partners. **Help with patterns** says where [Regular expressions](regex.md) is |

Everything a field needs is said under it in plain words, and a wrong entry is quoted back
to you: “M3OO”: not a number. **Save machine** stays disabled while a field is wrong, and the
step lists what to fix. That holds for the whole machine: you cannot save its unit or its
name either until the channel settings are fixed or removed with *No channels*.

### Try these settings on a program

Under the step is **Try these settings on a program**. Paste some lines, or press **Take the
active document**, and gEdit shows what the settings above make of them, without saving
anything:

- each channel with its sections and the number of lines in each (a channel with four
  sections is shown as four sections, not as a problem),
- the lines that belong to no channel,
- every wait code found, with its line, the rule that found it, the channel it is in and the
  channels it waits for,
- the problems, such as a start line that names a channel the machine does not have,
- how long each pattern took. A rule over 50 ms is marked *Slower than 50 ms; shorten the
  pattern.*

For one program per channel, type the **file name** of the file you pasted, so gEdit can say
which channel it is.

Use it until the sections and the waits are the ones you know are in that program. Then
check a whole program with [Check Wait Codes](channels.md#check-wait-codes).

### A broken pattern costs the channels, not the machine

A pattern that is not valid, a wait rule for a channel that does not exist, and the like,
are caught on the page. If such a mistake gets into the file anyway (you edited
`machines.json` by hand), then **only the channel settings** are off. The machine stays
selectable, the way it reads numbers and everything else about it keep working, and the page
lists what is wrong in the channel block. The channel settings stay in the file untouched.
They are fixed on the page, or removed with **Remove the channel settings** if they are not
in a form the page can show.

## Where the file is, and how to back it up

Machine configurations live in **`machines.json`**, next to `settings.json` in gEdit's
configuration folder — where that folder is on your system is in
[Where things are](README.md#where-things-are). They are deliberately *not* in
`settings.json`: they are records with their own names, not preferences.

To back them up, copy that one file. To move machines to another computer or to share a
shop's setup, **Export…** and **Import…** on the Machines page do it while gEdit runs (next
section). If you copy the file into place by hand instead, do it while gEdit is closed: a
file put in place while gEdit runs is not seen, and the next change on the Machines page
writes over it.

It is plain JSON and hand-editing is supported:

```json
{
  "$version": 1,
  "machines": [
    {
      "id": "lathe-2",
      "name": "Lathe 2",
      "profile": "fanuc-lathe",
      "params": {
        "numberInput": { "mode": "calculator", "incrementMm": "0.001" },
        "units": "mm",
        "diameter": "on",
        "variants": { "gcodeSystem": "B", "incrementalAddresses": "uw", "toolWord": "offset2" },
        "modalInitial": { "feedmode": "G95" }
      },
      "notes": "The big chuck; set up for G-code system B."
    },
    {
      "id": "lathe-3",
      "name": "Lathe 3",
      "profile": "okuma-osp",
      "params": {
        "numberInput": {
          "mode": "scale",
          "incrementMm": "0.01",
          "incrementDeg": "0.01",
          "incrementSec": "0.1",
          "classes": {
            "feedPerRev": { "increment": "0.01" },
            "feedPerMin": { "increment": "1" }
          }
        },
        "units": "mm",
        "diameter": "on"
      },
      "notes": "Unit system 10 µm, read off the parameter screen."
    }
  ],
  "defaults": { "fanuc-lathe": "lathe-2", "okuma-osp": "lathe-3" }
}
```

A machine made on the Machines page stores every variant (the G-code system, the `U`/`W`
choice and the tool word for a Fanuc lathe; the tool change for Sinumerik milling); one
written by hand may name only some of them, and the profile's default fills the rest.
The tool word values are `byLength` (the default), `offset2` ("3 + 2", the example above),
`offset3` ("2 + 3") and `offset1`; the Sinumerik milling `toolChange` values are `m6` and `t`.

A machine stores the whole rule set of the preset it was given — the first machine above is
what the Fanuc lathe's "As written" preset writes, the second what "Unit 10 µm, metric
only" writes — so a later change to a preset never changes a machine you already have. The
`0.001` in the first one is not a slip: it is the increment the micron parameters of the
turning cycles are counted in, while every position is read as written. A machine is
matched to a preset only when every rule is the same, so one made from an older version of
a preset shows as "Custom (edited in the file)" until you pick a preset again; its rules are in [the Numbers table](#the-numbers-table).

What the file must hold:

- The readings are `"increment"`, `"calculator"` (as written) and `"scale"`. Every increment
  is decimal text in quotes (`"0.001"`, not `0.001`) and above zero, and `classes` may give
  `length`, `angle`, `feedPerMin`, `feedPerRev` or `dwell` a reading or an increment of its
  own.
- An `id` is 1–64 lower-case letters, digits and hyphens, not starting with a hyphen. Do not
  change it: the memory of which file uses which machine points at it.
- A name is at most 64 characters and unique, capitals aside; notes are at most 500
  characters; a file holds at most 100 machines.

**Open machines file** on the Machines page, or **Open Machines File** in the command
palette, opens it as a document in gEdit. Saving it makes gEdit re-read it, so the next thing you do on the Machines page is written on top of
your edit rather than over it. A number rule you wrote by hand that matches no preset shows
in the form as "Custom (edited in the file)", with its rules in the Numbers table, and survives an edit of the name — gEdit does
not quietly replace what it did not offer you.

A single machine the file holds but gEdit cannot use — a typo in its number rule, a power-on
code its G-code system does not have, a dialect this version does not know, a duplicate
name — is kept as written and listed on the Machines page with the reason and its place in
the file. It cannot be picked, edited, removed or made the default until the file is fixed;
the other machines keep working.

If the file as a whole cannot be used — a stray comma, something that is not a JSON object,
a file over 1 MiB, or a `machines` or `defaults` member of the wrong shape — then:

- no machine configuration is in use, and every document falls back to the documented
  defaults, with one notice saying so;
- the Machines page disables everything that writes, and offers only **Open machines file**
  and **Replace with an empty file**. A hand edit is never overwritten behind your back;
- **Replace with an empty file** always keeps the old file first, whatever was wrong with it
  (broken JSON, not an object, a member of the wrong shape, too big, even empty), as
  `machines.json.bak` next to it. An earlier `.bak` is never overwritten: when one exists the
  copy is named with the date and time, `machines.json.20261010-143200.bak`. The message after
  the replacement names the copy (*The old file is kept as …*). If the copy cannot be made,
  nothing is replaced and the page says so.

A file written by a newer version of gEdit is different: its machines are used as they are,
but gEdit never writes it — the Machines page changes nothing, shows its own notice (it was
written by a newer version; open the file to look at it, or update gEdit) and offers no
**Replace with an empty file** at all. A file gEdit cannot open at all (no permission, or not a regular
file) is not replaced either. To start over in either case, move the file away yourself
while gEdit is closed.

Writes are atomic: the file is written whole or not at all.

Which machine a *document* uses is remembered per file, and that is kept somewhere else —
in gEdit's own state file, not in `machines.json` (see
[Choosing the machine for a document](#choosing-the-machine-for-a-document)). Copying
`machines.json` to another computer therefore brings the machines and the dialect defaults
across, but not "this program is for Lathe 2". A default for the dialect is the answer
that does travel with that one file, which is what makes it the right setting for a shop
where every lathe program goes to the same lathe.

## Moving machines to another computer

`Settings ▸ Machines` has **Import…** and **Export…** buttons, and the command palette
(`F1`) has **Import Machines…** and **Export Machines…** (neither has a shortcut).

**Export…** asks where to save and writes a copy of the whole machines file — every
machine, with its notes, and the choice of default machine for each dialect. Your machines
are not touched. The copy is an ordinary machines file, the same JSON as
[the file itself](#where-the-file-is-and-how-to-back-it-up).

**Import…** asks for a machines file and **adds** its machines to the ones you have. Nothing
you have is replaced or removed. Each machine of the file is checked as if you had typed it
into the file by hand, and then:

- A machine whose **name** you already have gets `(2)` (or the next free number) after it.
  A machine whose internal id is taken gets a new id; the default markers of the file follow.
- The **defaults** of the file are taken over only for a dialect where you have none
  yet. An import never changes which machine is your default.
- A machine that is **not valid** (an id that does not fit, a duplicate name inside the file,
  something that is not a machine at all) is left out, and counted.
- A machine set up for a **profile that is not loaded here** — a [profile of
  yours](profiles.md) that is still on the other computer, say — or whose settings the
  profile does not accept, is imported anyway and **kept**. It is listed on the Machines page
  with the reason as not usable yet, and it becomes usable by itself when the profile
  appears. Nothing is lost by importing before the profile file is in place.
- A file may bring a total of 100 machines at most; the rest are left out and counted.

One line in the status bar sums up what happened: how many machines were imported, how
many were renamed, how many cannot be used yet, how many were left out.

A file over 1 MiB, one that is not UTF-8 text or not valid JSON, or one that is not a
machines file is refused with a message and nothing is changed. **Import…** is also off while
your own machines file cannot be used (see above): fix or replace that first.

Which machine each *program* uses is not part of the file (it is remembered per file, in
gEdit's own state), so an export and an import carry the machines and the defaults but not
"this program is for Lathe 2". For a shop, set the default.

## What gEdit assumes, and what it does not know

Everything below is a **documented default, not a fact about your machine.** It comes from
the project's own notes on each control, which were written from control documentation
and, where that ran out, from general knowledge; where those notes leave a question open,
this page says so rather than dress it up as knowledge. Nothing here has been checked
against a machine on a shop floor. Until a machine sets a value, the status item's tooltip
shows it as "dialect default, assumed" — or, for a G-code system read off the program, as
"detected in this program".

| | Fanuc (ISO) mill | Fanuc (ISO) lathe | Okuma OSP lathe | Sinumerik 840D (turning) | Sinumerik 840D (milling) |
|---|---|---|---|---|---|
| How numbers are read | Increments of 0.001 mm (IS-B); point-less feeds in 1 mm/min and 0.01 mm/rev | Positions as written; cycle parameters in microns | Unit 1 mm: everything as written | As written | As written |
| Other presets offered | Increments of 0.01 mm (IS-A); increments of 0.0001 mm (IS-C); as written | Increments of 0.01 mm (IS-A); increments of 0.001 mm (IS-B); increments of 0.0001 mm (IS-C) | Unit 1 µm; Unit 10 µm (metric only) | none: the control's own language has only this reading | none |
| Units at power-on | Millimetres | Millimetres | Millimetres | Millimetres | Millimetres |
| X is a diameter | not a parameter of this dialect | on (`X` and `U`) | on | on (`DIAMON`) | off |
| G-code system | not a parameter of this dialect | A | not a parameter of this dialect | not a parameter of this dialect | not a parameter of this dialect |
| `U`, `W`, `V`, `H` incremental | not a parameter of this dialect | `U` and `W` (verify) | not a parameter of this dialect | not a parameter of this dialect | not a parameter of this dialect |
| Tool word: offset digits | not a parameter of this dialect | by length: 1–2 digits station, 3–4 digits station + 2, 5 digits 2 + 3 (verify) | two-digit offsets (verify) | not a parameter of this dialect | not a parameter of this dialect |
| Tool change | `T` on the `M6` line is the tool loaded (verify) | turret: `T` changes the tool (verify) | not a parameter of this dialect | `T` changes the tool, no `M6` (verify) | `M6` (verify) |
| Power-on codes | feed per minute (`G94`) | feed per revolution (`G99`), direct rpm (`G97`), ZX plane (`G18`) | feed per revolution (`G95`), absolute (`G90`); no spindle-speed mode | feed per revolution (`G95`), ZX plane (`G18`), absolute (`G90`) | feed per minute (`G94`), XY plane (`G17`), absolute (`G90`) |

Known soft spots in that table, said plainly:

- The **mill default** is increments of 0.001 mm. It is the reading the project's notes
  describe first, and both readings occur on real controls. If your mill is set to
  calculator-type input, configure it — the dialect profile knows nothing about your
  machine.
- The **lathe default** is "as written" for positions, feeds and dwells, with the cycle
  steps still counted in microns — taken from turning manuals that write `G0 X40 W-40` for
  40 mm and `G4 U2` for two seconds. It is a reading of those manuals, not a measurement,
  and it is exactly the sort of thing to confirm per machine.
- The **point-less feeds** of the Fanuc increment presets — 1 mm/min per step for a feed
  per minute, 0.01 mm/rev for a feed per revolution on a mill and 0.0001 mm/rev on a lathe —
  are the documented defaults of the control's feed parameters, marked "verify". A machine whose control counts them in thousandths says so
  in its **Point-less feeds** choice (see [the field table](#defining-a-machine)); the
  presets alone do not know. The choice is marked unconfirmed like the presets, and the
  Machine reading rows of Check Program do not list it yet.
- The **`U`/`W` choice**, the **tool word** (by length on a Fanuc lathe) and the **Sinumerik
  milling tool change** (`M6`) defaults follow the documented default of both G-code systems,
  the usual two-digit offset and the common way a milling post writes a tool change; the
  project has no machine data for them and marks all three "verify". The Okuma default of two-digit offsets matches a lathe that uses a few of
  about 64 offsets.
- The **Okuma default of 1 mm** is the one of the three unit systems that reads a program
  the way it looks. It is **not** known to be what your Okuma machines are set to, and it
  is still to be checked. The metric values inside the three presets come from the unit
  table of the control's programming manual — the 10 µm preset has no inch values, because
  the control has no 10 µm inch system — and the choice among them is the assumption. That
  choice decides every number, so it is the first thing to set when you configure an Okuma
  machine.
- The **Sinumerik reading "as written"** is settled by the control's programming manual for
  its own language, which is why it is the only reading offered.
- **Diameter programming on** for the Sinumerik turning profile is a decision taken for
  this turning profile, not something read off a control, and it differs from the control's
  delivery state, which is radius programming. It holds for the usual turning setup; a
  control that starts with radius programming needs a machine that says so.
- The Okuma **power-on state** — `G95` and `G90` — is the state after a reset that the
  manual describes. The Sinumerik one — `G95`, `G18` and `G90` — is what turning programs are
  written in, and it is machine data on the control. Neither has been checked on a machine.
- **Motion and limits** have no defaults at all, by design: a rapid rate, a top feed or a travel
  that is not set is shown as *not set* and never replaced by a typical number.
- The **power-on modes** and the assumed **millimetres** of the other profiles are what the
  notes describe as usual, not what your machine does after a reset.
- The default **G-code system A** is a fallback for a program that shows no sign either
  way. The project's Fanuc notes were written mostly from system B material.

### Correcting a default

A default is only what gEdit assumes while nobody has said otherwise. You say otherwise by
defining the machine, once, in `Settings ▸ Machines`, with the values off its control: what
you set in the form replaces the dialect's default for that machine, the status item then
shows the machine's name, and its tooltip says "set by the machine" instead of "dialect
default, assumed". (A power-on code left at "Dialect default" keeps the dialect's.) Then put
the machine to use:

- **for one program**, by picking it in the status bar — the choice is remembered for that
  file;
- **for every program of its dialect**, by making it the **Default for its dialect**. A shop
  whose Okuma programs all go to machines with the same unit system sets this once.

If a default turns out to be wrong for the machines it was meant for — not for one of
yours, but in general — tell the project. Each default is one entry in the dialect's
profile, so it is corrected there once, for everybody.

And three things gEdit does not do at all, so that nothing here is oversold:

- **It does not read your control.** There is no connection to a machine, and no import of a
  parameter file. What gEdit knows is what you typed into the form.
- **It does not simulate.** A machine configuration changes how a value is *read*, not where
  the tool goes. The [Backplot](backplot.md) draws the programmed path and knows no machine.
- **It does not correct your program.** Choosing a machine never rewrites a single byte.
  What changes is what gEdit is willing to tell you about the bytes that are there.
