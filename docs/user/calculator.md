# Calculator: speeds, feeds, geometry, power

The calculator is for the sums you do beside a program: a spindle speed, a feed, a taper, the
power a cut needs. It takes values from the program as your machine reads them, and it writes a
result back into the program.

## In brief

- The **calculator page** is a tab beside your programs: **Calculator** on the **Tools** tab. It has the cards, the input line and the whole tape.
- The **calculator panel** is small and stays beside the editor: **View ▸ Panels ▸ Calculator**.
- **Send Selection to Calculator** (right-click in the program) puts the selected values on the tape.
- **Insert Result** and **Replace with Result** write a value back, as one undo step. gEdit refuses a value that does not fit the word.
- It does not suggest cutting speeds or feeds, and it never calculates what your control calculates.

| On this page | |
|---|---|
| [Opening it](#opening-it) | The page, the panel, the commands |
| [The input line and the tape](#the-input-line-and-the-tape) | What you can type, and what is kept |
| [From the program to the calculator](#from-the-program-to-the-calculator) | Send Selection to Calculator |
| [From the calculator to the program](#from-the-calculator-to-the-program) | Insert, Replace, Calculate Selection |
| [The cards](#the-cards), [Use State at Cursor](#use-state-at-cursor) | Small forms for the usual sums |
| [Power and torque](#power-and-torque), [The materials table](#the-materials-table) | The estimate and where its numbers come from |
| [On Fagor](#on-fagor) | What is special to the Fagor CNC 8065 and 8070 |
| [What it does not do](#what-it-does-not-do), [Known limits](#known-limits) | What is left out, and what is still wrong |

**Check every value before it goes to the machine.**

---

## Opening it

### The page

- **Calculator** on the **Tools** tab of the ribbon (group *Calculator*), or
- `F1`, then *Calculator: Calculator*, or
- **Open Calculator** in the panel.

The page opens in a tab of its own and covers the editor. There is one calculator page. Close it
with the button on its tab, or with `Cmd/Ctrl+W`.

The input line and the tape have a column of their own beside the cards. A long tape scrolls inside
itself, so the input line and **Insert** stay where they are. In a narrow window the page is one
column, with the input line and the tape first.

The page is put away and the program shown as soon as you need the program, so that nothing happens
where you cannot see it: when you click a program's tab or go to a line, when its text changes (for
example after **Insert**), and with a command that works on the program, such as **Find**,
**Replace**, **Select All**, folding, split view or a comparison. The calculator tab stays open.

The page works with the program that was active last: its dialect, its machine, its units and the
cursor in it. With no program open it still calculates.

### The panel

- **Calculator** on the **View** tab (group *Panels*), or *View: Calculator* in the palette.

The panel is on the right, where the [Backplot](backplot.md) is too. It has the input line, the
last six rows of the tape, **Insert**, **Replace** and **Open Calculator**. The cards are on the
page only.

The page and the panel show the same input line and the same tape.

### The commands

On the **Tools** tab, group *Calculator*: **Calculator**, **Send Selection to Calculator**,
**Insert Result**, **Replace with Result**, **Calculate Selection**, **Use State at Cursor** and
**Clear Tape**. All are in the palette (`F1`) too. None has a key of its own; you can give one in
the [shortcuts](shortcuts.md). **Send Selection to Calculator** is also in the right-click menu of
the editor.

---

## The input line and the tape

Type a calculation and press `Enter`. The result goes on the tape and the line empties. If the line
cannot be calculated, the reason stands under it and the line stays.

| | |
|---|---|
| Numbers | `12`, `0.05`, `.5`. Write a decimal **point**, not a comma |
| Operators | `+  -  *  /`, `%` (remainder), brackets, a minus in front |
| Functions | `abs floor ceil round sign sqrt ln log sin cos tan asin acos atan`. `round(x)` or `round(x, 3)`; `log` is to base 10 |
| Constant | `pi` |
| Angles | In **degrees** |
| Names | The names on the tape, for example `r1` or `x`. Capitals make no difference |

There is no `^`, no `2(3)` and no unit text such as `mm`. To convert units, use a
[card](#the-cards).

A spindle speed from a cutting speed of 100 m/min and a diameter of 10 mm:

```text
100 * 1000 / (pi * 10)          gives r1, a long decimal number
round(r1)                       gives r2 = 3183
```

### The tape

Every row has a **name** that the next line can use:

- A result of the input line or of a card is `r1`, `r2` and so on.
- A value from the program takes its address in small letters: `x`, `z`, `f`, `s`. When two rows
  have the same name, the name stands for the **last** one. An address that would look like a
  result name or a function gets `_` behind it (`R1` becomes `r1_`).

A row also shows where the value came from: what you typed, the card and field, or the program and
line. A value from the program shows how it was read, for example
*X50, in increments, 0.05 mm*, with *diameter* or *incremental* where that applies.

- Click a **value** to make it the one that **Insert** and **Replace** write. Without a click it is
  the newest value.
- Click the **line** under a value from the program to go there. The link moves with the line when
  you edit above it. When you close the program, the value stays and the link is gone. The same
  happens to a link when a reload from disk changed its line.
- **Clear Tape** empties the tape. The names start at `r1` again.

There is one tape for all programs. It holds up to 500 rows (the oldest go first) and is **not
kept** when you close gEdit.

---

## From the program to the calculator

Select in the program, then **Send Selection to Calculator**. The panel opens if neither the panel
nor the page is on show, and the cursor stays in the editor.

| You select | What arrives |
|---|---|
| One word, or a part of it (`X12.5`, or only `12.5` in it) | One value |
| Several words of one block, or the whole block | One value for each word with a number |
| Plain arithmetic, such as `12.5+3.2` | The text goes to the input line. Press `Enter` to calculate it |

Only **one block** at a time. For two or more you read *Too much is selected. Only 1 block can be
sent at a time.*

For example, this block has three values, `x`, `y` and `f`:

```text
N120 G1 X50 Y-12.5 F250 (SIDE 2)
```

### A number is read as your machine reads it

`X50` is 50 mm on one control and 0.050 mm on another
([why this matters](machines.md#why-it-matters-the-number-without-a-decimal-point)). The calculator
follows the machine chosen for the program, address by address, and the tape says what it did.
When no machine is chosen and the reading depends on it, there is no value. In a Fanuc program with
no machine, the block above gives `y` and `f`, and the row for `X50` says that you have to choose
a machine.

Other points:

- A diameter **stays a diameter**, and the row says so. Nothing is halved.
- A speed word is a spindle speed or a cutting speed, as the program says at that place.
- A word that is no position arrives as what it is: the `Z` of Sinumerik `ROT Z45` as an angle, the
  `X` of `SCALE X2` as a plain number (a factor), `FZ=` as a feed per tooth, and under Fanuc `G16`
  the second axis of the plane as an angle.
- A tool number, a count and other words without a unit are taken as they are written. So are the
  words that pick or count something, such as the `P` of `G54.1` or `G10`, or the repeats `L` of
  `M98`, also on a machine that counts in steps. There are two exceptions, both in the table below: a
  dwell that is a count of the control, and a number on a machine that counts in steps when gEdit
  does not know the step of that word.
- The `F` and `S` of a macro call (`G65 P9010 S5 F3.`) are arguments of the macro. They arrive as
  plain numbers without a unit. So does the `F` behind Heidenhain `M103`, which is a percentage.

### What is not taken

| In the selection | What happens |
|---|---|
| A variable or a calculation of the control (`#101`, `Q5`, `X=R1+2`) | A row that says it is not known here. gEdit does not calculate it |
| A feed that picks a feed stored on the machine | A row that says so |
| A number whose reading depends on a machine that is not chosen | A row that says so |
| A dwell that the control counts in its smallest step (`G4 P1000`) | A row that says gEdit does not convert it |
| A word whose step gEdit does not know, on a machine that counts in steps (`A45000`) | A row that says its value is not known here |
| A Sinumerik feed after `G70` or `G71` while the program's units differ from those of the machine | A row that says it is not clear whether it is in mm or in inch |
| In a Heidenhain inch program, the feed of a cycle (`Q206`) or of a rotary axis alone (`L A+90 F100`) | A row that says why, see below |
| The feed of a Heidenhain cycle (`Q206`) while `M136` is in force, where it is a variable or calculation | A row that says the unit is not clear |
| `G` and `M` codes, block and program numbers, also where another word names one (`M98 P1000`), labels, comments | Nothing, without a row |

A number that a variable is set to (`#101=5`) is taken as a value.

On an Okuma lathe that counts in 1 µm, `A45.` and `B45.` are not taken either, although they have a
decimal point: that control counts every number in its unit, with a point or without, and gEdit does
not know the step of these two words.

After Sinumerik `G700` or `G710` a feed is read in inch or in mm: these two switch the feed with the
positions. After `G70` or `G71` it stays in the units of the machine, which gEdit cannot be sure of.
A cutting speed under `G96` and the lead of a thread (`K` or `I` of `G33`, `G34`, `G331`, `G332`) follow
all four codes.

In a Heidenhain inch program the control counts `F` in tenths of an inch per minute. `F100` comes to the
tape as 10 inch/min, and 12 inch/min is written as `F120`, 10.25 inch/min as `F102.5`. `FU`, `FZ` and
positions are in inch. Behind a bare `F` the calculator writes no number: insert the result as a word.

The feed of a cycle (`Q206`) and the feed of a block that moves only rotary axes are refused there: *In an
inch program it is not certain what {word} counts here. This control counts the F of a path in tenths of
an inch per minute, but the manuals do not say it for the feed of a cycle, and the F of a rotary axis is
in degrees per minute. The calculator takes no such feed and writes none.* The same holds for an `F`
behind an `M` function gEdit does not know. No machine setting changes that. **Calculate Selection** still
works on a sum in such a feed.

If there is nothing to take at all, you read *The selection has no value the calculator can take.*

A block that is too long to read whole (a line of more than 4000 characters, or a block over more
than 500 lines) is refused both here and when writing: *The block here is too long for gEdit to read
it whole: a line has more than 4000 characters, or the block goes over more than 500 lines. Nothing
was taken or written.*

---

## From the calculator to the program

Every one of these changes is **one undo step**. None of them works on a read-only document, or on a
file that is not an NC program.

gEdit reads the new word back the way your machine will read it. If it does not read as the value on
the tape, or if the result does not fit what the word stands for, nothing is written and the status
bar says why.

### How a value is rounded

- A value **from the program** is written with the decimals it has.
- A **card** result is written with the decimals of its field where the card sets them, for example
  whole numbers for a spindle speed.
- Any other result is written with **3** decimals in a mm program and **4** in an inch program. You
  can set 0 to 6 on the calculator page, under *Decimals of a result written into the program*. The
  setting lasts until you close gEdit.

A result that is not 0 but would be written as 0 is refused: *The result is not 0, but rounded to the
decimals it is written with it would be 0. Nothing was written.*

### A result has to fit the word

A result can carry a unit (`mm`, `mm/rev`, `m/min`, `rev/min` and so on). A card result has the
unit of its field, and a value from the program has the unit it was read with. gEdit checks every
result with a unit against the word you write it into.

| You read | Meaning |
|---|---|
| *The result is in {unit}, and the program is in {units} here. Convert it first.* | A result in inch into a mm program, or the reverse |
| *{word} takes another kind of value than one in {unit}, or gEdit does not know what it takes. To write the number anyway, type its name from the tape into the input line, press Enter and write that result.* | For example a feed per revolution over `X50.` |
| *{word} is not in this unit at this place in the program, or the program does not say which unit it is in.* | A feed per revolution under feed per minute, or a speed in rev/min under constant surface speed |
| *{word} is the lead of a thread here, not a feed. To write a lead, type it into the input line, press Enter and write that result.* | A feed does not go into the `F` of a thread or of a tap under feed per revolution, see [Tapping](#tapping) |
| *The value is a diameter, and {word} is not a diameter here.* | A diameter from the program into a radius word |
| *{word} is a diameter here, and the value from the program is not one.* | A length from the program into a diameter word |

**A number from the input line has no unit.** gEdit cannot see what you mean by it and writes it
where you put it, as long as the word can hold it. That is also the way to write a number anyway: type
its tape name (for example `r2`) into the input line, press `Enter`, and write the new result.

### What a word takes

A position takes a length, a rotary axis an angle, `F` a feed in the unit in force, `S` a speed or a
cutting speed as the program says, a dwell a time (or revolutions, where it counts turns). Beyond
those:

| Control | Word | Takes |
|---|---|---|
| Sinumerik | `CHF`, `CHR`, `RND`, `RNDM`, `CR`, `ADIS`, `RP` | A length |
| | `AP`, `ANG`, `AR`, `RPL`, `SPOS`, `SPOSA`; the axis words of `ROT`, `AROT`, `ROTS`, `AROTS`, `CROTS` | An angle |
| | The axis words of `SCALE`, `ASCALE` | A factor: no card result |
| | `FZ=` | A feed per tooth |
| Klartext and DIN/ISO | `CHF`, `PR`, `DL`, `DR`, `DR2`, `MB` (of `M140`) | A length |
| | `PA`, `SPA`, `SPB`, `SPC`, `PROPR`, `PROMIN`, `EULPR`, `EULNU`, `EULROT`, `ROT` (cycle 10), `ANGLE` (cycle 13) | An angle |
| | `SCL` (cycle 11), the axis words of cycle 26 | A factor: no card result |
| | The seconds of the dwell cycle 9 (`CYCL DEF 9.1 DWELL 5`) | A time in seconds |
| Fanuc lathe | `A`, `,A` | An angle |
| Fanuc, under `G16` | The second axis of the plane (`Y` in `G17`, `X` in `G18`, `Z` in `G19`) | An angle; the first axis is the radius, a length. Not in blocks such as `G4`, `G10`, `G52`, `G53`, `G92` |
| Okuma | `SB=`, `SA=` | A spindle speed |
| Fagor | Sizes of the cycles `G81` to `G88` | A length |
| | `K` of `G4`, `K` of `G81`, the number behind `G04` | A time in seconds |
| | `H` and `V` of `G87` and `G88` | A feed per minute |
| | `S` of `M19`, `Q` of `G73` | An angle |
| | `S` of `G72`, the axis words of `G14` and `G130` | A factor: no card result |

A word that picks or counts something (an offset or entry number, a mode, repeats) takes no card
result with a unit, and from the input line only a whole number from 0 up: `6.5` or `-6` for the `P` of
`G54.1` is refused.

**Heidenhain cycle parameters** have a kind in these cycles: 20 to 25, 200 to 209, 220, 221, 225, 232,
233, 240, 241, 251 to 254, 256 to 258, 262 to 265 and 267 (`CYCL DEF 200` and `G200` alike). In them:

- Clearances, depths, positions, infeeds, allowances, sizes and the pitch `Q239` take a length. `Q239`
  also takes the feed per revolution of the card **Tapping feed**, which is the pitch. Over a negative
  `Q239` that one is refused, because the sign is the hand of the thread.
- `Q224`, `Q248`, `Q336`, `Q374`, `Q376` and `Q378` take an angle.
- `Q210`, `Q211` and `Q255` take seconds.
- A parameter that is a factor, a choice, a count or a percentage (`Q215`, `Q351`, `Q370`, `Q213`, …),
  and any `Q` in another cycle, takes no card result.

A word that is not named here and for which gEdit has no kind takes no result with a unit: you read
the *another kind of value* message, and the way through the input line writes the number.

### What is not checked

- A diameter in a **card result** or a typed number. gEdit cannot tell a diameter from a radius there.
  The diameter check works for values taken from the program only.
- A number written into a **comment**.
- A variable (`#101=`, `R1=`) takes a result of any kind, in the units of the program. On a machine
  that counts every number in steps, a result with a unit is refused there. A `Q` parameter that is
  set on its own, outside a cycle (`Q200=2`), is such a variable.

### Insert Result

**Insert Result** (**Insert** in the panel and on the page) writes the value **at the cursor**, as
a number without an address.

With the cursor directly behind `X`, inserting `12.5`:

```text
G1 X F200          becomes          G1 X12.5 F200
```

Where your machine counts a number without a point in increments, gEdit writes the point:
inserting `12` as the value of a word there gives `12.`.

It refuses when a number alone cannot stand at that place, for example where it would run into the
number beside it, or in front of the `$` that carries a block on in an Okuma program. Then select a word and replace it, or for a speed or a feed use
[**Insert Word** on a card](#insert-from-a-card). It also refuses when there is more than one cursor.
Directly behind an address the result has to [fit that word](#a-result-has-to-fit-the-word).
Elsewhere only its units are checked, and a number behind a word such as `CHF`, `MB` or `RPL=` has
to fit that word.

### Replace with Result

**Replace with Result** (**Replace**) writes the value over the selection, within one line.

If you select a word, or a part of one, **the address stays and only the number changes**. The new
number keeps the way the old one was written:

```text
select X50,      value 12.5:    G1 X50 F200      becomes     G1 X12.5 F200
select X10.500,  value 12:      G1 X10.500       becomes     G1 X12.000
select X50,      value 12,      on a machine that counts increments:
                                G1 X50           becomes     G1 X12.
```

A keyword stays as well: select `MB 50` or `CHF 2` in Klartext, or `RPL=45` on Sinumerik, and only the
number changes.

Typical refusals:

| Example | Why |
|---|---|
| `T5` with the value `2.5` | A tool number takes no fraction |
| `S3000` with the value `3183.0989` | Here the spindle word takes no such fraction. Round first: `round(r1)` |
| `F200` in feed per minute, with a feed **per revolution** from a card | The word is in another unit at this place |
| `X#101` | The word is a variable |
| `X50` on an Okuma control with no machine chosen | gEdit does not know how the number would be read |
| `X50. Y20.` as one selection, or a Sinumerik radius `R2.` | A number there would leave no address: *A number cannot stand here without its address, …* |

A selection that is not one word is replaced by the number only where no address is lost, for example
behind `=`, behind an operator or behind an opening bracket (`R1=R2+5`, select `R2+5`). In a
Klartext `TOOL CALL`, you can select `S(VC=200)` whole and replace it with a spindle speed in
rev/min: the block gets `S3183`.

### Calculate Selection

**Calculate Selection** works out arithmetic that is written in the program and replaces it with the
result. You do not need to open the calculator, and nothing goes on the tape.

```text
select 12.5+3.2:          G1 X12.5+3.2 F200         becomes     G1 X15.7 F200
```

Select the whole calculation and nothing else: numbers, `+ - * / %` and brackets, with at least one
operator, in one line. The calculation also has to stand by itself:

- **In front of it** there is the start of the block, an address (`X`), a single `=`, an opening
  bracket, a comma between arguments, a comparison, a `+`, or Sinumerik `IF`, `WHILE` or `UNTIL`.
- **Behind it** there is the end of the block (also a `;` that ends it), a comment, a closing bracket, a
  `+` or `-`, a comma, a comparison, the next word of the block, or a jump word such as `GOTOF`.

Comparisons are `==`, `<>`, `<`, `>`, `<=`, `>=`, and `EQ`, `NE`, `GT`, `GE`, `LT`, `LE` on controls
that have them. In a block that goes on over several lines, gEdit looks past comment lines, empty
lines and Okuma lines with only the `$` to see what comes next. Where the decimal comma is in use, a comma does not separate.

Everything else is refused:

- an address, a variable, a name or a function in the selection. `#101+2.` stays as it is: gEdit
  does not calculate what the control would calculate.
- a part of a larger calculation. In `X10*2+3` you cannot calculate `2+3` alone, and neither can
  you beside `DIV`, `MOD`, `AND` or a function written without brackets (`SQRT 9 + 16`).
- a calculation that the block continues from the line before or into the next line, unless gEdit
  can see that it stands alone.
- a calculation that stands directly behind a keyword, such as `TO 5+2` in `FOR R1=1 TO 5+2`.
- a calculation without a result, such as a division by zero.
- a result that is not 0 but would be written as 0.
- a result that the word cannot hold, by the same rules as **Replace**: no fraction of a tool
  number, no negative speed or feed. On a machine that counts increments, `X25/2` is refused,
  because `25` and `2` have no decimal point and `12.5` needs one. `X25./2` works.
- a dwell that the control counts in its smallest step (`G4 P1.5*2`).

For a calculation that does not stand alone you read *The selection is not plain arithmetic that
stands by itself. gEdit does not calculate addresses, variables or functions of the control.*

---

## The cards

A card is a small form on the calculator page. Type the values you know. The result is worked out
as you type. Nothing is shown while a value that it needs is empty.

- The field marked **calculated** is the result. You cannot type into it.
- The **=** button beside a field makes *that* field the result. The old result keeps its value and
  becomes a field you can change. Only fields with the button can be calculated.
- Further results stand beside the fields, under their own names.
- **To Tape** puts a value on the tape. **Insert** and **Insert Word** write it into the program.
- In a card field a decimal comma is accepted as well as a point. It is never a separator for the
  thousands: `2,500` is 2.5.
- When **=** moves the result, the old result shows its rounded number but still counts with the
  exact one, until you type over it. A field for a whole number counts with the number shown.

Type into **Filter cards** to narrow the list.

| Group | Card | What it calculates |
|---|---|---|
| Cutting data | Spindle speed | Spindle speed, cutting speed or diameter, from the other two |
| Cutting data | Feed from feed per tooth | Feed per minute, feed per tooth, number of teeth or spindle speed, from the other three |
| Cutting data | Feed per revolution and per minute | Feed per minute, feed per revolution or spindle speed, from the other two |
| Power and torque | [Power and torque, milling](#power-and-torque) | Power and torque of a milling cut |
| Power and torque | [Power and torque, turning](#power-and-torque) | Power, torque and spindle speed of a turning cut |
| Power and torque | [Power and torque, drilling](#power-and-torque) | Power, torque and cutting speed of a drill |
| Threads | Tapping feed | Feed per minute, spindle speed or pitch (in inch: threads per inch); also the feed per revolution |
| Threads | Pitch and threads per inch | One from the other |
| Geometry | Right triangle from two sides | The third side and both angles |
| Geometry | Right triangle from an angle and a side | The other sides and the other angle |
| Geometry | Taper | Angle, length or one of the two diameters; the full cone angle, the change in X as a diameter and as a radius, and the taper *1 to …* |
| Geometry | Chamfer | Change in X, length in Z or angle; the length of the slope, and the diameters at the face |
| Units | mm and inch | One from the other |
| Units | m/min and ft/min | One from the other |
| Units | Degrees, minutes, seconds to decimal degrees | Decimal degrees |
| Units | Decimal degrees to degrees, minutes, seconds | Degrees, minutes and seconds (seconds to 0.01) |
| Units | Dwell in seconds and revolutions | Time, revolutions or spindle speed, from the other two |

The taper and chamfer cards do not look at whether your program uses diameters. They give the change
in X both ways; take the one your machine reads.

### Units on a card

The **Units** switch above the card has *As the program*, *mm* and *inch*. It applies to all cards
and lasts until you close gEdit. *As the program* follows the units at the cursor. A mark
*Assumed* says that the program does not state them. With no program open the cards are in mm.

Changing the units **converts nothing**. A field whose unit changes (mm and in, m/min and ft/min)
keeps a value of its own for each.

### Limits of the machine

With a machine chosen that has these values set
([Motion and limits](machines.md#motion-and-limits)), a card marks:

- a spindle speed above the **top spindle speed** of the main spindle,
- a power above the **spindle power**,
- a torque above the **spindle torque**.

The mark names the limit. Without the value on the machine, nothing is marked. Only the cards do this:
the input line, the tape and the writing commands check no limit.

### Insert from a card

**Insert** on a card puts the value on the tape and writes it at the cursor. If the current tape row
already is this value of this card, it is used again; **To Tape** always adds a row. For a value that
is a speed or a feed, the button is **Insert Word**: it writes the address too.

```text
spindle speed 3183, cursor at the start:      M3                becomes     S3183 M3
feed 477.5, cursor at the end:                G1 X50. Y10.      becomes     G1 X50. Y10. F477.5
```

**Insert Word** puts the word where the block has it:

- behind the word the cursor is in, never in front of the block number, and behind the `$` of an
  Okuma block that goes on;
- in front of the comment at the end of the block, if the cursor is behind it: `M3 (NOTE)` becomes
  `M3 S3183 (NOTE)`. The same goes for `; NOTE`. In a Haas block with `M95`, whose comment is the time
  to sleep, the word is refused;
- Sinumerik: beside mode words such as `CFC`, `SOFT` or `KONT`, and in a block that begins with
  `LIMS=`. `TRAORI`, `TRANSMIT` and `TRACYL` must stand alone and take no word;
- Klartext: `S` only into `TOOL CALL`, behind the tool and its axis. `F` into `TOOL CALL`, into blocks
  that move and into `CYCL CALL POS`, `FL`, `FLT` and `SPL` (behind the positions, in front of the `M`
  functions), and into the few other blocks that have an `F` of their own, such as `PLANE`. `FC` and
  `FCT` are refused, because gEdit does not know what they take;
- Heidenhain DIN/ISO: `S` only into a block with a `T`. `F` into a block with a `T` and into blocks that
  move (`N20 G01 X+5 *`, `N20 X+5 *`).

**Feeds that belong to an `M` function** (Klartext and DIN/ISO):

- Behind `M128` or `M140`, an `F` is the feed of that function. A feed per minute (under feed per
  minute) is written there, behind its own words (`M140 MB 50 F750`). Any other feed is refused:
  *{word} behind {code} belongs to {code} and is not the feed of the cut. Put the cursor in front of
  {code}, or into a block that moves.* With the cursor in front of the function, the feed goes in front
  of the first `M` as the feed of the cut.
- Behind `M103` every card feed is refused, because its `F` is a percentage. A number from the input
  line is written there. **Insert Result** follows the same rule directly behind that `F`.
- The same message appears where another `M` function stands between the function and the cursor.

**It refuses:**

- where the word would mean something else, for example a speed in rev/min while constant surface
  speed is in force, or a feed per revolution under feed per minute.
- where the block takes no such word, such as a program number, a jump, a call, a label, a variable
  that is set or a Heidenhain cycle definition: *This block takes no {word}. Put the cursor into the
  block it belongs to.* In Heidenhain DIN/ISO this includes the blocks of parameters (`D00`), the
  blank (`G30`), a tool definition (`G99`), a datum shift and the other coordinate cycles (`G54`,
  `G28`, `G73`) and a cycle or its call (`G79`). `G80` and `G72` have an `F` of their own, so you get
  the message about that feed.
- in Klartext and DIN/ISO, where the control has the word in another block, such as a block with only
  `M` functions or only a circle centre. For a feed: *This block takes no {word}. On this control the
  feed stands in the tool call or in a block that moves. Put the cursor there.* For a speed: *This
  block takes no {word}. On this control the speed stands in the tool call. Put the cursor there.*
- in a comment: *The cursor is in a comment, or in a line that holds only a comment. Put it into a
  block.*
- where the block has the word already: *This block already has {word}. Select it and use Replace.* A
  cutting speed `S(VC=200)` in a `TOOL CALL` counts as the speed of that block, and on Sinumerik
  `FB=` or `FZ=` counts as its feed.
- a feed over the pitch of a tap, see below.

The **Insert Result** command and the **Insert** button of the panel write the number only, also
for a card value.

#### Tapping

Under feed per revolution, the `F` of a tap is its pitch. In a tapping block, and in the hole
positions behind it, **Replace** and **Insert Word** therefore take no feed per revolution from a
card other than **Tapping feed**: you read the *lead of a thread* message. The feed per revolution of
**Tapping feed** (which is the pitch) is written, and so is a number from the input line. Under feed
per minute `F` is pitch times speed, a feed like any other.

## Use State at Cursor

**Use State at Cursor** fills the open card with the speed and the feed that are in force after the
block at the cursor, the same state the [inspector](inspector.md) shows. The card has the button
when it has a field for them.

For example, on a Fanuc lathe with the card *Feed per revolution and per minute* open:

```text
G99 G97 S1200 M3
G1 X40. F0.2          cursor here: fills the spindle speed 1200 and the feed per revolution 0.2
```

- Under constant surface speed, the `S` word is a **cutting speed** and fills that field. The
  spindle speed is then not filled.
- It never fills the result field.
- If you set the units switch against the program, it leaves out the fields whose unit differs, and
  the status bar names them.
- When you use it again at another block, a field that it filled before and cannot fill now is
  **emptied**, so a card never holds the speed of one block and the feed of another. The status bar
  says which field, and why the word there was not taken (`S#101` is a variable). A value you typed
  yourself stays, and so does a calculated one once you have moved the result mark to another field:
  take the feed per tooth from one block, mark the feed per minute, and use the speed of the next.
- It does not take a variable, the lead of a thread or the feed of a tap. It also does not take a
  speed or feed that was written before the unit changed (for example feed per minute to feed per
  revolution).
- It fills no tool number and no diameter. Type the diameter yourself.

It refuses when no card is open, or when the card has no field for what is in force. When it has
filled a card, gEdit shows the calculator page, also if you started it from the ribbon or the
palette.

---

## Power and torque

Three cards, for **milling**, **turning** and **drilling**. They use one number for each material,
the **specific cutting force** `kc`.

| Card | Power | You give |
|---|---|---|
| Milling | `P = ap × ae × vf × kc / 60 000 000` | Depth and width of cut, feed per minute, material |
| Turning | `P = ap × f × vc × kc / 60 000` | Depth of cut (on the radius), feed per revolution, cutting speed, material |
| Drilling | `P = D × f × vc × kc / 240 000`, with `vc = π × D × n / 1000` | Drill diameter, feed per revolution, spindle speed, material |

The torque is `M = P × 9549 / n`.

`P` is in kW, `M` in Nm, `ap`, `ae` and `D` in mm, `vf` in mm/min, `f` in mm/rev, `vc` in m/min,
`kc` in N/mm², `n` in rev/min.

The milling card needs the spindle speed for the torque only. The turning card needs the diameter
for the spindle speed and the torque only. Power and torque are shown with two decimals.

On an inch card you type inches, in/min, in/rev and ft/min. The material value stays in N/mm². The
results are also shown in **hp** and **lbf·ft**.

### At the tool, and at the spindle

The **Cutting power** is the power at the cutting edge. If your machine has an **efficiency** set,
the card also shows **Power at the spindle** (cutting power divided by the efficiency), and the
power limit is held against that. Without an efficiency the cutting power is labelled
**at the tool**. The torque is not divided by the efficiency.

### It is an estimate

The card says *The results are an estimate.* In particular:

- A **worn tool** needs more power than the estimate says.
- A spindle has **less power at low speed** than its rated power. One number on the machine cannot
  show that, so the comparison is a rough check. Look at the power curve in your machine's manual
  for a slow cut.
- There is one force value per material, whatever the chip thickness.

### The materials table

Pick the material from the list on the card. Type to find one by name or by group letter. The list
shows the value beside the name, and the last pick is remembered, also after a restart. You can type
a value into the field instead. If the materials file cannot be read and there is no row to pick,
the list says so.

A cutting force below 50 N/mm² is refused, in the table and in the card field, because it is nearly
always a thousands separator. Write `2500`, not `2,500` or `2.500`. On a card you read *The cutting
force is at least 50 N/mm². Write it without a separator for the thousands: 2500, not 2,500 or
2.500.*

Enter the force in **N/mm²**. Older handbooks give it in kg/mm²: multiply such a value by 9.81.
The check above does not catch this, because values such as 295 to 450 are above 50 and give a power
about ten times too small.

**Settings ▸ Materials** holds the table (also **Edit Materials…** at the foot of the list, or in
the palette). How to edit it and the file behind it:
[The materials table](configuration.md#the-materials-table).

gEdit starts with a short **starter list**: unalloyed steel, alloy steel, austenitic stainless
steel, grey cast iron, aluminium wrought and cast alloy, free-cutting brass, titanium alloy, nickel
alloy and hardened steel. Each is marked **verify**. The values are **typical values for roughing**,
without tool wear. While a row is still marked **verify**, the Materials page says so: *Typical values for a chip
thickness of 0.2 mm, for roughing, without tool wear. Verify them before you rely on them.*

**Check each value against your own data** or your tool maker's before you rely on it. Then press
**Confirm**, or change the row.

---

## On Fagor

The calculator works in a program for the [Fagor CNC 8065 and 8070](dialects.md#fagor-cnc-8065-and-8070).
The rules come from the manuals. **Nothing was tried on a control.**

- `G70` is inch and `G71` is mm, for positions and for the feed.
- An `F` has a unit only when `G94` or `G95` stands in the program. Without one it arrives as a plain
  number, and no card feed is written.
- **Insert Word** puts `S` and `F` in front of a cycle such as `G81`, because the words behind it belong
  to the cycle. It writes nothing into blocks with `#` or `$`, into subroutine calls and into blocks
  that set a variable. It writes no `S` where `S` is no speed: beside `M19`, `G72`, `G74`, `G112`, `G130`,
  `G132` and `G174`, and beside `M3.S1`.
- The words behind a call (`G180` to `G189`, `#PCALL`) are what the subroutine makes of them. They
  arrive without a unit and take only a number from the input line. So do `S1=` and `X2=`, and the
  lead `K` of `G33`.
- A variable such as `P1=` takes any result, in the units of the program.
- **Calculate Selection** works in brackets (`X[10+2]`), in the limits of `$FOR` and behind the comparison
  of a condition (`$IF P1>10+2`). A sum in front of the comparison, `MOD`, `**` and functions are refused.
- The lines from `#COMMENT BEGIN` to `#COMMENT END` are a comment.

---

## What it does not do

- **A number from the input line is not checked** for units or for diameter and radius, and a card
  result is not checked for diameter and radius. Check before you write it.
- **Variables and expressions of the control are never calculated.**
- **Arcs** (radius, angle, length) and the **distance between two blocks** are not calculated yet.
- **Only the built-in cards** exist. You cannot make your own.
- An open calculator page is **not opened again** at the next start.
- The page **cannot be shown in a split view** beside a program. Use the panel for that.
- It gives **no recommended cutting speeds or feeds**. The materials table holds one number for the
  power estimate, nothing else.
- It does not write whole cycles or hole patterns. That is what
  [templates](templates.md) are for.

## Known limits

Not fixed in this version.

In the reading of the program that the calculator builds on:

- **Heidenhain inch programs, the feed of a cycle.** No manual we found says whether `Q206` and the
  other feeds of a cycle count tenths of an inch there, as `F` does. The calculator **refuses** them, to
  the tape and into the program.
- **Sinumerik, `G70` and `G71`.** After them the control goes on reading `F` in its basic system; only
  `G700` and `G710` switch the feed. gEdit takes the units of the machine for the basic system, in mm
  when no machine is chosen, but it cannot know that of your control: set the units of the machine to it.
  The calculator **refuses** a feed after `G70` or `G71` while the program's units differ from those of
  the machine. If the machine is set wrong, a feed can be **taken** in the wrong unit.
- **`M19 S90`** is a spindle position on a Fanuc mill or lathe, a Mazak mill, Sinumerik and Fagor: an
  angle, and the speed written before stays in force. On an Okuma lathe gEdit does not know what an `S`
  beside `M19` is, and takes it for a speed.
- **`M103 F20`** in Klartext is a percentage. The calculator sends it as a plain number and writes no
  card feed there, and **Use State at Cursor** goes on with the feed written before.
- **`VC:120`** in Klartext is a cutting speed. The `S` written before it is not in force any more, so
  **Use State at Cursor** fills no speed until the program has the next `S`.
- **Arguments of a macro** (Fanuc `G65 P9010 S5 F3.`, Mazak `G136 S5`). They are no speed and no feed:
  the speed and the feed written above the call stay in force, and **Use State at Cursor** fills those.
  What the macro itself sets, gEdit does not know. The calculator sends the arguments as plain numbers,
  and a card speed or feed is **refused** there. A number from the input line is written.

In writing:

- **A number in a comment.** **Insert Result** and **Replace** write a number into the text of a comment
  when the cursor or the selection is there. The control does not read it.
- **`FMAX` and `FB=`.** Beside them **Insert Word** tells you to select the word and use **Replace**, but
  **Replace** takes no feed from a card there. Type the new word in the program.
- **The pitch of a tap, sent from the program.** An `F` taken from a tapping block such as `G84` under
  feed per revolution arrives as a feed per revolution, not marked as a pitch. Writing it into another
  tap or thread is refused with the *lead of a thread* message (type the number instead), and it is
  **written over an ordinary cutting feed** without a warning.
- **A Heidenhain depth with the wrong sign.** A positive card length over `Q201` is refused with
  *{value} does not fit here: the word cannot hold this value on this machine.* The reason is the sign:
  the depth is negative.
