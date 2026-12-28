# Okuma OSP (machining centre): syntax notes

The note for step D7.1 of the [plan for more dialects](../more-dialects.md): a milling profile as a child of `okuma-osp`, with a code file of its own. The lathe note is [syntax-okuma.md](syntax-okuma.md); "lathe note §x" below means that file. The profile and the code file built from it are in the repository ([the plan](../more-dialects.md#d71-okuma-osp-machining-centre) says what is open).

**How to read the page numbers.** `[11:133 05:116]` means PDF page 133 of the 2011 edition and PDF page 116 of the 2005 edition. The printed page is the PDF page minus 11 (2011) or minus 12 (2005). One edition alone means that only that edition was found to state it, or that only its page was noted.

**(verify)** marks what the manuals leave open, contradict, or print unreadably in the text we have. Do not turn such a point into an entry, a check or a template without a second source.

---

## 1. Scope and sources

| Source | What it gives |
|---|---|
| OSP-P200M programming manual MG33-018-R11 (German, October 2011, 297 PDF pages). The title also covers OSP-P200MA and OSP-P20M and their "-R" variants | The main source. All chapters and the appendix tables were read |
| OSP-P200M programming manual MG33-018-R1 (German, October 2005, 265 PDF pages) | The same book six years older; used to confirm and to find differences (§13.2) |
| OSP-P200M measuring manual MG61-012-R7 (German, 2011) | Only for the shape of measuring calls (§3.3) |
| Three public programs in `tests/fixtures/nc/owner-public/okuma-osp-mill/`: `2.5D_MILLING.min`, `5X_MILLING.min`, `DRILLING.min` | What a post writes. "Fixture" below means these three |
| `src/lib/data/samples/okuma-mill.nc` | The shipped sample; one word in it is wrong for this control (§2.6) |

**Covered:** the OSP-P200M family.

**Not covered:**

- **OSP-P300M** and newer: there is no manual for them. The profile may open such programs, but nothing here proves a code for them.
- The **special-functions manual** of the machining centre is missing too. Many codes in the G table (5-axis work, high-speed control, turning on the mill) are only named in the table. §6 says so for each.
- Interactive programming (I-MAP), backplot, DNC, and what a machine builder adds.

The knowledge base holds machine-read text. Some rows of the 2011 tables are shuffled there; the affected codes are listed in §6.3 and §13.1.

---

## 2. Lexical syntax

As the lathe note §3, except for what follows.

### 2.1 Names, numbers, labels

| Item | Rule | Against the lathe |
|---|---|---|
| Block length | at most 158 characters [11:14–15 05:15–16] | same |
| Program name | `O` + up to 4 characters; letters are allowed only if the first character is a letter; no blanks; nothing else in the block; compared as text. Names `OO…` are reserved for the builder and the control [11:13 05:14] | same |
| Sequence name | `N` + up to **5** characters, `N00000` to `N99999`, or a name that starts with a letter; compared as text (`N0123` is not `N123`); a blank or tab must follow it when it is a label [11:14, 16 05:15, 17] | lathe: 4 characters |
| Block skip | `/` at the **start of the block** only; in the middle of a block it raises an alarm. Option: `/1` to `/9`, and `/` alone is `/1` [11:19] | lathe: no numbered levels |
| Comment | `( … )` [11:20] | same |
| Message (option) | `MSG (text)`, at most 128 characters; `NMSG` returns to the screen before [11:21, 279 05:251] | lathe: not in the database |

The fixture `5X_MILLING.min` counts its blocks up to `N46260`, so five digits are used in practice. Numbering in the child profile: maximum 99999.

### 2.2 Files and extensions

| Extension | Meaning |
|---|---|
| `.MIN` | main program |
| `.SUB` | user subprogram |
| `.SSB` | system subprogram, supplied with the control |
| `.MSB` | builder subprogram |
| `.SDF` | schedule program |
| `.LIB` | library file |

[11:12, 272 05:13, 246]. The file name starts with a letter and has at most 16 characters, the extension at most 3. The extensions are the same as on the lathe, so **the extension does not tell a mill from a lathe**.

### 2.3 Words and values

- A letter and a number; or a letter, `=` and an expression: the `=` is required in front of an expression or a variable (`X=VC1+10`) [11:14–15 05:15–16].
- Two-letter addresses always take `=`. The ones this manual uses: `FA=`, `FB=` (feeds, §8, §9), `RS=` (orientation angle, §7.1), `AG=` (angle command, §9), `PN=` (call by parameter, §3.2).
- Hexadecimal values: `X#1000H` [11:15]. The functions `BIN` and `BCD` are shown with `$25` [11:17]. So a `#` or `$` inside a block can be a value.

Value ranges [11:16 05:17]:

| Address | Range |
|---|---|
| `G` | 0–399 (the 2011 table goes on to `G580`) |
| `M` | 0–511 |
| `X Y Z U V W`, `I J K`, `R` | ±99999.999 mm |
| `A B C` | ±360.0000°; a multi-turn axis ±9999.9999° |
| `F` | 0.1–24000.0 mm/min; 0.001–500.000 mm/rev |
| `S` | 0–65535 |
| `T` | 1–9999 in the table; the tool chapter says 0–9999 [11:68 05:63] |
| `H`, `D` | from 1 (0 = no offset) to the number the machine has: §4 |
| `P`, `Q` as a dwell | 0.001–99999.999 s |
| `Q` as a depth of cut | 0–99999.999 mm |
| `Q` as a repeat count | 1–9999 |

`5X_MILLING.min` writes `C86391.963`: a C value that keeps counting beyond the range in the table. **Do not check rotary values against this range.**

### 2.4 Continuation lines

The two sources inside the same manual disagree:

- The subprogram chapter continues a long `CALL` with a line that starts with `&` [11:189, 196 05:170, 177].
- The schedule-program chapter names `$` as the continuation sign [11:255].

Treat a line that starts with **`&` or `$`** as part of the block above **(verify)**. The header line `$NAME.MIN%` stays the exception, as on the lathe (lathe note §3.1).

### 2.5 Expressions and control statements

- Operators `+ - * /`, `EOR OR AND NOT`, comparison `LT LE EQ NE GE GT` with blanks around them; brackets `[ ]` [11:17–18, 201–203 05:18, 182–184].
- Functions: `SIN COS TAN ATAN ATAN2[b,a] SQRT ABS BIN BCD ROUND FIX FUP DROUND DFIX DFUP MOD` [11:17–18 05:18].
- `GOTO N…`; `IF [ … ] N…`; `IF [ … ] GOTO N…` [11:201–203 05:182–184].
- `CALL`, `RTS`, `MODIN`, `MODOUT`: §3.2. A control statement stands at the start of the block, after the sequence name [11:57 05:52].
- Option: a branch by switch on the panel, `IF VPBR1 N…` (also `VPBR2`) without brackets [11:20].
- `NOEX`: the table says the block is read but not executed [11:278 05:251]. The cycle chapter uses it for a block that must not move the axes [11:124]. It is the usual way to set variables. The lathe entry describes it as "calculate without single-block stops"; the two texts do not contradict each other, but the milling entry should have its own wording.

### 2.6 Variables

| Kind | Form | Notes |
|---|---|---|
| Common | **`VC1`–`VC200`**, option to `VC1000`; `VC001` is `VC1`; index by expression `VC[ … ]` | [11:204–207 05:185–187]. **The lathe writes `V1`** |
| Local | 2 to 4 characters; the first is a letter other than `O`, `N`, `V`. A name `P` + letter is an argument of a macro call. At most 255 | [11:204–206 05:185–187] |
| System | `V` + a letter other than `C`, e.g. `VZOFX[n]`, `VTOFH[n]`, `VTOFD[n]`, `VATOL` (tool in use), `VNTOL` (next tool), `VACOD` (coordinate system in use) | list [11:292–297]; some names have an axis letter at the end |
| Input/output | `VDIN[n]`, `VDOUT[n]`, `VUACM[n]='text'` | [11:246–250] |
| Empty | `EMPTY` | [11:204–210] |

- System variable names are longer than on the lathe and more varied. The profile's pattern `V[A-Z][A-Z0-9]{3}` is too narrow; `V[ABD-Z][A-Z0-9]{2,4}` covers the names seen in the list (`VOK1`, `VTFGH`, `VTLD1`) **(verify against the list when the pattern is written)**.
- Names that may not be used for local variables: [11:291 05:259].
- `src/lib/data/samples/okuma-mill.nc` uses `V1`. On this control it must be `VC1`. The sample also has no `G15 H` and no `G56 H`, so it does not show the markers of §11.

### 2.7 What the child profile must change in the syntax

Sequence names to 5 characters; skip levels 1–9; `&` as a second continuation sign; variable patterns; axes `X Y Z` plus `A B C U V W` (at most six at a time [11:26 05:28]); no diameter axis; arc centre `I J K` and radius `R` (not `L`); value reading by machine setting (§5.5). Everything else can be inherited.

---

## 3. Program structure

### 3.1 Start and end

| Program | Starts with | Ends with |
|---|---|---|
| Main program | `O` name | `M02` or `M30` |
| Subprogram | `O` name, required | `RTS` |
| Schedule program | no name | `END` |

[11:12 05:13]. A `.MIN` file may also hold the subprograms it calls; the control looks in the file itself first [11:184–187]. The fixtures have no `O` name at all: they begin with a comment such as `(DRILLING)`, and end `M5` / `M2`.

`M02` and `M30` both end the program and reset the control [11:69 05:64].

Head and end of the public programs, for the program map and for §11:

```
(DRILLING)
N10 G0 G40
N20 G15 H1
(SPIRALBOHRER D10 L57 SD10)
N30 T1 M6
N40 T2
N50 S6366 M3
N60 G56 H1
N70 G94
N80 G0 G17 X20. Y20.
…
N46230 G16 H0 Z1000.
N46240 G16 H0 X0 Y0
N46250 M5
N46260 M2
```

(the last four lines are from `5X_MILLING.min`)

### 3.2 Subprogram calls

| Form | Meaning | Page |
|---|---|---|
| `CALL O… Q… var=value …` | Call once; `Q` repeats; the assignments hand over local variables. Alone in the block | 11:188 05:169 |
| `MODIN O… Q… var=value …` | Call after every following move; can be nested 8 deep | 11:190 05:171 |
| `MODOUT` | End the last `MODIN` | 11:191 05:172 |
| `RTS` | Return | 11:184–187 05:166 |
| `CALL O=[expr] Q… PN=n`, `MODIN O=[expr] …` | Program name from an expression | 11:199 05:179–180 |
| `G101`–`G110` | Macro of the user, works like `MODIN`; `G100` ends it | 11:195, 274–275 05:176, 249 |
| `G111`–`G120` | Macro of the user, works like `CALL` | 11:195, 275 05:176, 249 |
| `G301`–`G349`, ended by `G300` | Builder macro like `MODIN` | 11:195, 277 05:176 |
| `G350`–`G399` | Builder macro like `CALL` | 11:195 05:176 |
| `M201`–`M210` | Macro like `CALL`, alone in the block | 11:71, 195 05:66, 176 |
| `G501`–`G580` | Macros that switch between the two kinds; named in the table only | 11:277 **(verify)** |
| `PREG O…, O…` | Store subprograms beforehand | 11:200 05:181 |

- Nesting: **16** levels in the 2011 edition, **8** in the 2005 edition [11:184 05:166].
- Macro words: every address except `G`, `M`, `N`, `O` hands its value over as a local variable `P` + the address letter [11:195–198 05:176–178].
- Which program a macro code runs is set in the machine, not in the program.
- What the program map lists as a call: `CALL`, `MODIN`, `G101`–`G120`, `G301`–`G399`, `M201`–`M210`. The lathe profile's list (`G161`–`G176`, `G205`–`G214`) is **wrong here**: `G169`, `G174` and others mean something else.

### 3.3 Measuring cycles

Touch-probe cycles are system subprograms: `CALL OO10 PMOD=15 PAXI=3`, `CALL OO30 …` (measuring manual p. 146, 179, 202). They need a work coordinate system; `H0` is refused there. They need no special treatment: they are `CALL`s with a name of the reserved kind `OO…`.

### 3.4 Schedule programs

Only five statements: `PSELECT` with the main program, its name, a subprogram file, `;OP` options and `Qn` repeats; `GOTO`; `IF [ … ] N…`; `VSET variable=value …`; `END` [11:255–260]. Comments and continuation lines are allowed.

### 3.5 Operating methods

The control reads programs in method A, B or S. Method S allows no subprograms and no branches [11:21–23]. In method B the number of labels is limited to 30, and the 2005 edition allows no plain number as a jump target [11:203, 258 05:184]. A setting of the machine; gEdit does not check it.

---

## 4. Tool function

### 4.1 `T` and `M06`

- `T` has up to **4 digits** and means a **tool number only**: no offset numbers in it [11:68 05:63].
- `T` **prepares the next tool** in the magazine. **`M06` puts it into the spindle** [11:68–69 05:63–64].
- 2011 only: with two `T` words in one block the last one counts; `M6 T1 T2` works like `M6 T2` [11:68].
- Both editions also print that a block takes only one word of the kinds `S`, `T`, `M`. That contradicts the manual's own `M6 T1 T2` and the fixtures' `T1 M6` and `S480 M3`. **Do not build a check on it (verify).**

**The reading a tool list should use:**

1. The tool change is the block with **`M06`** (`M6`).
2. The tool is the last `T` of that block. If the block has none, it is the last `T` before it.
3. A `T` without `M06` is a **pre-select**. It is not a change and gets no row of its own; it may be shown as "next tool".
4. `T0` is written as the last pre-select (`DRILLING.min` `N50070`, `5X_MILLING.min` `N40`) and does not select a tool. The manual's range includes 0 but does not explain it **(verify)**.
5. A tool number never has to be split. Leading zeros do not matter for the number itself.

`DRILLING.min` shows the usual order: `N30 T1 M6`, `N40 T2`, …, `N640 T2 M6`, `N650 T3`.

`M06` is the vertical spindle. Machines with a second (horizontal) spindle or an angle head use other codes for the change: `M66`, `M67`, `M70`, `M71`, `M77`, `M172`, `M177` (§7.2). They need the same reading [11:282–286], except `M66`, which keeps the tool. The profile takes `M06`, `M67`, `M70`, `M71`, `M77`, `M172` and `M177` as a change.

`M06` is not allowed while a drilling cycle is active [11:131 05:114].

### 4.2 Tool length compensation: `G53`–`G59` with `H`

`G53`–`G59` are **not work offsets** on this control.

| Code | Length compensation on |
|---|---|
| `G54` | X axis |
| `G55` | Y axis |
| `G56` | **Z axis, the usual one** |
| `G57` / `G58` / `G59` | 4th / 5th / 6th axis |
| `G53` | off |

Form `G56 Z… H…`; `H` alone is enough (`N60 G56 H1`) [11:72 05:67].

- `H00` is always zero. Standard `H00`–`H100` in the 2011 edition, `H00`–`H50` in the 2005 edition; more as an option.
- One axis at a time. Changing from one of `G54`–`G59` to another needs no `G53` between.
- After a reset the control is at `H00`.
- Group 10. Whether `G53` or `G56` is active at power-on is a parameter [11:274 05:248].

### 4.3 Cutter radius compensation: `G40`–`G42` with `D`

- `G17 G41 X… Y… D…`, `G42` the same for the right side, `G40` off; `G40` at power-on [11:73, 97 05:68–69].
- Starts only in a `G00` or `G01` block.
- `D` left out: the last `D` stays. `2.5D_MILLING.min` does that: `D3` in `N6360`, no `D` in `N6430`.
- `D00`–`D100` in 2011; the 2005 edition gives `D00`–`D50` as standard.
- `G39` (2011 only) makes the corner follow an arc for one block: `G39`, or `G39 I… J…` (`I K`, `J K` in the other planes) [11:109–113].

### 4.4 3D compensation: `G43`, `G44` (option)

`G44 X… Y… Z… I… J… K… D…` starts it, `G43` ends it [11:114–118 05:97–101]. `I J K` is the direction of the offset. Not together with `G15`, `G16`, `G40`–`G42`, `G92`, `G11`, cycles or area machining.

**`G43` is a cancel code here, not a length offset with `H`** as on Fanuc.

### 4.5 Orientation

`M19 RS=…` turns the spindle to an angle of 0 to 360 in whole degrees; `RS` must be in the same block. `M118` turns the other way, `M119` the shorter way [11:69 05:64].

---

## 5. Coordinate systems

### 5.1 Work coordinate system: `G15 H`, `G16 H`

| Form | Meaning |
|---|---|
| `G15 H…` | Choose a work coordinate system; **modal** |
| `G16 H…` | Use a work coordinate system for **this block only** |
| `H0` | the **machine coordinate system** |

[11:60 05:55]. `H` from 0 to 200; 20 systems are standard, 50, 100 or 200 are options. After power-on and after a reset the last `G15` system is active.

- **`G16 H0 Z1000.`** is therefore a move in machine coordinates for one block. The fixtures use it to retract before a tool change and at the end.
- Not allowed in cutter radius compensation, 3D compensation, scaling or while `G11` is active. The next move after it must be absolute [11:60 05:55].
- For the program map and the "work offset" column: `G15 Hn` is the work offset. `G16 H0` is not a change of the work offset.

### 5.2 Other zero and machine moves

| Form | Meaning | Page |
|---|---|---|
| `G92 X… Y… Z…` | Give the present position new coordinates: shifts the work coordinate system | 11:60–61 05:55–56 |
| `G30 P…` | Move to a fixed position of the machine, `P1`–`P32`. The next move of every axis must be absolute | 11:34 05:36 |
| `G147` | Position in machine coordinates; named in the table only | 11:275 **(verify words)** |
| `G97` | Calculate the coordinates again; alone in the block; 2011 only | 11:35, 274 |
| `G96` | "Setting the local coordinate system"; named in the table only, 2011 only | 11:274 **(verify words)** |
| `MITCAN` | Cancel the shift made by hand; alone in the block | 11:267–269 |

There is no `G28` on this control [05:247; not in the 2011 table].

### 5.3 Shift, rotation, copy, scale, mirror

| Form | Meaning | Page |
|---|---|---|
| `G11 X… Y… Z… P…` | Local coordinate system: shift to an absolute position and turn by `P` degrees, counter-clockwise, in the active plane. A second `G11` keeps the words it does not name | 11:62–63 05:57–58 |
| `G10` | Cancel `G11`; active at power-on. No other G code in the block | 11:62–63 05:57–58 |
| `COPY X… Y… P… Q…` … `COPYE X… Y… P…` | Repeat the blocks between, `Q` times (1–9999), each time shifted and turned further | 11:64–65 |
| `G51 X… Y… Z… P…` / `G50` (option) | Scale by `P` (0.000001–99.999999) / off | 11:66–67 05:61–62 |
| `G62 X1 Y0 …` (option) | Mirror image: 1 = this axis mirrored, 0 = normal; an axis not named is normal. Alone in the block, modal | 11:58 05:53 |

### 5.4 Planes, absolute and incremental

- `G17` XY, `G18` ZX, `G19` YZ [11:51–52 05:46–47]. The axis letters written in the block choose the parallel axis (`U`, `V`, `W`).
- `G90` absolute, `G91` incremental [11:35 05:37].
- **Both are set at power-on by a parameter.** The public programs write `G17` and `G94` but **never `G90`**: they rely on the parameter. Starting state for the profile: `G17`, `G90`, `G94` **(verify; machine setting)**. gEdit must not warn about a missing `G90`.

### 5.5 Inch, metric, and a number without a decimal point

`G20` and `G21` **do not switch** the unit. They only check that the machine is set to inch or to metric and raise an alarm if not [11:61 05:56]. Option, one block.

What a number means is set in the parameter "input system" (NC optional parameter bit No. 3, bits 0–7, and No. 4, bit 0) [11:27–31 05:29–33]:

| Bit | Chooses |
|---|---|
| 3.0 | inch or millimetre |
| 3.1 | whole units: 1 mm, 1 inch, 1°, 1 s |
| 3.2 | 0.01 or 0.001 mm |
| 3.3 | feed per minute in 0.1 or 1 mm/min |
| 3.4 | feed per revolution in 0.001 or 0.01 mm |
| 3.5 | dwell in 0.01 or 0.1 s |
| 3.6 | **real-number reading: with a point = mm, inch, degrees, seconds; without = smallest units** |
| 3.7 | dwell in 0.001 or 0.1 s |
| 4.0 | angle in 0.0001° or 0.001° |

- With 3.6 set, `X100` is 0.1 mm and `X100.` is 100 mm. **There the point decides**; on the lathe it never does (lathe note §3.3).
- Without 3.6 the number is multiplied by the chosen unit, with or without a point.
- An expression or a variable always counts in whole units [11:30].
- `O`, `N`, `G` and `M` take no point [11:28].

**So it stays a machine setting**, as for the lathe. The number presets must include one where the point decides. The fixtures write a point on every coordinate, so for them all settings with millimetres as unit agree.

---

## 6. G codes: the complete table

All codes of the 2011 table [11:273–277], 187 in number (92 in §6.1, 85 in §6.2, 10 unreadable in §6.3) and the range `G501`–`G580`. "05" says whether the 2005 table has the code too [05:247–250]. The words come from the chapters, the page is in the last column; "table only" means that neither edition describes the code beyond its name, so **no words may be given for it**.

**Default:** `yes` = active at power-on; `param` = chosen by a parameter; blank = not active. **Kind:** `M` modal, `1` one block only. Where the table's text is shuffled, the group is marked `?`.

### 6.1 Codes a program uses

| Code | Group | Kind | Default | Words | Meaning | 05 | Page |
|---|---|---|---|---|---|---|---|
| `G0` | 1 | M | param | axes | Rapid move | yes | 11:42, 273 |
| `G1` | 1 | M | param | axes, `F` | Straight cut | yes | 11:50 05:45–46 |
| `G2` | 1 | M | | plane axes, `R` or `I J K`, `F`; a third axis = helix | Arc or helix, clockwise | yes | 11:53–56 05:48–51 |
| `G3` | 1 | M | | as `G2` | Arc or helix, counter-clockwise | yes | 11:53–56 05:48–51 |
| `G4` | 2 | 1 | | `F` or `P` (time) | Dwell | yes | 11:57 05:52 |
| `G9` | 18 | 1 | | with a move | Exact stop for this block | yes | 11:39 05:40 |
| `G10` | 3 | M | yes | none | Cancel the local shift and rotation | yes | 11:62–63 05:57–58 |
| `G11` | 3 | M | | axes, `P` angle | Local shift and rotation | yes | 11:62–63 05:57–58 |
| `G14` | 64 | 1 | | table only | Names an axis | no | 11:273 (verify) |
| `G15` | 4 | M | | `H` 0–200 | Work coordinate system | yes | 11:60 05:55 |
| `G16` | 4 | 1 | | `H` 0–200, axes | Work coordinate system for one block; `H0` = machine | yes | 11:60 05:55 |
| `G17` | 5 | M | param | — | Plane XY | yes | 11:51–52 05:46–47 |
| `G18` | 5 | M | param | — | Plane ZX | yes | 11:51–52 05:46–47 |
| `G19` | 5 | M | param | — | Plane YZ | yes | 11:51–52 05:46–47 |
| `G20` | 15 | 1 | | none | Check: the machine is set to inch | yes | 11:61 05:56 |
| `G21` | 15 | 1 | | none | Check: the machine is set to metric | yes | 11:61 05:56 |
| `G22` | 6 | M | param | axes = plus limits; `I J K` = minus limits of X Y Z, `P Q R` = minus limits of the 4th–6th axis | Programmed travel limits on; alone: the limits of the parameters | yes | 11:32–33 |
| `G23` | 6 | M | param | none | Programmed travel limits off | yes | 11:32–33 |
| `G30` | 16 | 1 | | `P` 1–32 | Move to a fixed machine position | yes | 11:34 05:36 |
| `G31` | 17 | 1 | | table only | Skip function (a move that ends at a signal) | yes | 11:273 05:247 (verify words) |
| `G33` | 1 | M? | | table only | Thread cutting cycle | no | 11:273 (verify) |
| `G37` | 22 | M | | table only | Reduced air cutting off | no | 11:273 |
| `G38` | 22 | M | | table only | Reduced air cutting on | no | 11:273 |
| `G39` | 84 | 1 | | none, or two of `I J K` | Corner arc in radius compensation | no | 11:109–113 |
| `G40` | 7 | M | yes | plane axes | Radius compensation off; also ends `G45`–`G47` | yes | 11:73–97 05:68–69 |
| `G41` | 7 | M | | plane axes, `D` | Radius compensation, tool left | yes | 11:73–97 05:68–69 |
| `G42` | 7 | M | | plane axes, `D` | Radius compensation, tool right | yes | 11:73–97 05:68–69 |
| `G43` | 8 | M | yes | none | 3D compensation off | yes | 11:114–118 05:97–101 |
| `G44` | 8 | M | | `X Y Z I J K D` | 3D compensation on | yes | 11:114–118 05:97–101 |
| `G45` | 7 | M | | table only | Tool-side compensation for 5 axes, left | no | 11:273 |
| `G46` | 7 | M | | table only | Tool-side compensation for 5 axes, right | no | 11:273 |
| `G47` | 7 | M | | table only | Leading-edge compensation on | no | 11:273 |
| `G50` | 9 | M | yes | none | Scaling off | yes | 11:66–67 05:61–62 |
| `G51` | 9 | M | | axes, `P` factor | Scaling on | yes | 11:66–67 05:61–62 |
| `G53` | 10 | M | param | none | Tool length compensation off | yes | 11:72 05:67 |
| `G54` | 10 | M | | `X`, `H` | Tool length compensation, X axis | yes | 11:72 05:67 |
| `G55` | 10 | M | | `Y`, `H` | Tool length compensation, Y axis | yes | 11:72 05:67 |
| `G56` | 10 | M | param | `Z`, `H` | Tool length compensation, Z axis | yes | 11:72 05:67 |
| `G57` | 10 | M | | 4th axis, `H` | Tool length compensation, 4th axis | yes | 11:72 05:67 |
| `G58` | 10 | M | | 5th axis, `H` | Tool length compensation, 5th axis | yes | 11:72 05:67 |
| `G59` | 10 | M | | 6th axis, `H` | Tool length compensation, 6th axis | yes | 11:72 05:67 |
| `G60` | 1 | M | | axes | Rapid positioning, always from the same side | yes | 11:43 |
| `G61` | 14 | M | | — | Exact stop on | yes | 11:39 05:40 |
| `G62` | 19 | M | | axes with 0 or 1 | Mirror image | yes | 11:58 05:53 |
| `G64` | 14 | M | yes | — | Cutting mode: exact stop off | yes | 11:39 05:40 |
| `G68` | 24 | M | | table only | Tilted coordinate system **off** | no | 11:274 |
| `G69` | 24 | M | | table only | Tilted coordinate system **on** | no | 11:274 |
| `G71` | 21 | see §8.3 | | `Z` (the cycle axis) | Return level for `M53` | yes | 11:133 05:116 |
| `G72` | 23 | 1 | | table only | Reference point of a hole pattern | no | 11:274 |
| `G73` | 11 | M | | `X Y Z R P Q F` | Peck drilling, small retract | yes | 11:133–134 05:116–117 |
| `G74` | 11 | M | | `X Y Z R P Q F` | Tapping, left-hand | yes | 11:135 05:118 |
| `G76` | 11 | M | | `X Y Z R Q` or `I J`, `P F` | Fine boring | yes | 11:136–137 05:119–120 |
| `G79` | 11 | M | | table only | Cycle with variable pitch | no | 11:274 |
| `G80` | 11 | M | yes | axes allowed | Cycle off | yes | 11:137 05:120 |
| `G81` | 11 | M | | `X Y Z R P F` | Drilling | yes | 11:138 05:121 |
| `G82` | 11 | M | | `X Y Z R P F` | Drilling, same as `G81` | yes | 11:138 05:121 |
| `G83` | 11 | M | | `X Y Z R Q` or `I J`, `P F` | Deep-hole drilling | yes | 11:139–140 05:122–123 |
| `G84` | 11 | M | | `X Y Z R P Q F` | Tapping, right-hand | yes | 11:141 05:124 |
| `G85` | 11 | M | | `X Y Z R P F FA=` | Boring, feed out | yes | 11:142 05:125 |
| `G86` | 11 | M | | `X Y Z R P F` | Boring, spindle stops, rapid out | yes | 11:143 05:126 |
| `G87` | 11 | M | | `X Y Z R Q` or `I J`, `P F` | Back boring | yes | 11:144 05:127 |
| `G88` | 11 | M | | table only | Drilling cycle in several steps | no | 11:274 |
| `G89` | 11 | M | | `X Y Z R P F FA=` | Boring, same as `G85` | yes | 11:142 05:125 |
| `G90` | 12 | M | param | — | Absolute positions | yes | 11:35 05:37 |
| `G91` | 12 | M | param | — | Incremental positions | yes | 11:35 05:37 |
| `G92` | 20 | 1? | | axes | Set the work coordinate system from the present position | yes | 11:60–61 05:55–56 |
| `G93` | 13 | M | | table only | Inverse-time feed | no | 11:274 |
| `G94` | 13 | M | param | — | Feed per minute | yes | 11:36 05:38 |
| `G95` | 13 | M | param | — | Feed per revolution | yes | 11:36 05:38 |
| `G96` | 74 | 1 | | table only | Set the local coordinate system | no | 11:274 (verify) |
| `G97` | 20 | 1 | | none | Calculate the coordinates again | no | 11:35, 274 |
| `G100` | 32 | 1 | | none | End the user macro of `G101`–`G110` | yes | 11:195, 274 05:176 |
| `G101`–`G110` | 32 | 1 mark | | the macro's own | User macro after every move | yes | 11:195, 275 05:176 |
| `G111`–`G120` | 32 | 1 | | the macro's own | User macro, called once | yes | 11:195, 275 05:176 |

### 6.2 Special functions, named in the table only

None of these has its words in the programming manuals. A code entry can give the name; it must not give a form.

| Code | Group | Kind | Default | Meaning | 05 | Page |
|---|---|---|---|---|---|---|
| `G130` / `G131` | 92 | M | `G130` | High-speed contour control off / on | no | 11:275 |
| `G133` / `G134` | 89 | M | `G133` | Constant rim-speed control off / on | no | 11:275 |
| `G137` / `G138` | 61 | M | `G137` | Contour machining mode off / on | no | 11:275 |
| `G139` / `G140` | 90 | M | `G139` | Special straight-line `G00` off / on | no | 11:275 |
| `G141` / `G142` | 91 | M | `G141` | Plunging with the tool off / on | no | 11:275 |
| `G143` | 66 | ? | | Rotary-axis move under the high-speed control | no | 11:275 |
| `G145` / `G146` | 93? | M | | Hole pattern: return to the reference point / to the end point | no | 11:275 |
| `G147` | 1? | ? | | Positioning in machine coordinates | no | 11:275 |
| `G148` / `G149` | 91? | M | `G148` | Slitting function off / on | no | 11:275 |
| `G150` / `G151` | 89? | M | `G151` | Self-acceleration and self-deceleration **on / off** | no | 11:275 |
| `G152` / `G153` | 89? | 1 | | Self-acceleration / self-deceleration | no | 11:275 |
| `G154` / `G155` | 91? | M | `G154` | Spindle path control off / on | no | 11:275 |
| `G159` | 50? | 1 | | In-position check off for this block | no | 11:275 |
| `G164` | 95 | 1 | | Turning cut: stop the continuous circular travel | no | 11:276 |
| `G165` / `G166` | 95 | 1 | | Turning cut: start the continuous circular travel clockwise / counter-clockwise | no | 11:276 |
| `G167` / `G168` | 91 | M | `G167` | Rotary table and spindle control off / on | no | 11:276 |
| `G169` | 90 | M | | Tool length compensation at the cutting edge on (5-axis work, §9.6) | no | 11:276 |
| `G170` | 90 | M | yes | Ends `G169` and `G171` | no | 11:276 |
| `G171` | 90 | M | | Tool length compensation along the tool axis on | no | 11:276 |
| `G172` / `G173` | 1 | M? | | 3D arc: single / consecutive | no | 11:276 |
| `G174` / `G175` | 78 | M | `G174` | Side cutting on a cylinder off / on | yes | 11:276 05:250 |
| `G176` / `G177` | 72 | M | `G176` | Ignore `F` and `S` words off / on | no | 11:276 |
| `G178` / `G179` | 1 | M? | `G178` as printed **(verify)** | Thread cutting cycle along the 1st / 2nd axis of the plane | no | 11:276 |
| `G180` | 65 | M | yes | Angle-head compensation off | no | 11:276 |
| `G181` / `G182` / `G183` / `G184` / `G185` | 65 | M | | Angle head points to the front / left / rear / right / down | no | 11:276 |
| `G186` / `G187` | 66 | M | `G186` | Tolerance control off / on | yes | 11:276 05:250 |
| `G188` / `G189` | 70 | M | `G188` | Tool length compensation off / on (a second pair beside `G53`–`G59`) | no | 11:276 (verify use) |
| `G192` / `G193` | 68 | M | `G192` | Cycle that finds the top face off / on | no | 11:276 |
| `G194` / `G195` | 69 | M | `G194` | Cycle with tool-breakage detection off / on | no | 11:276 |
| `G196` / `G197` | 81 | M | | Constant cutting speed **on / off** (turning on the mill) | no | 11:276 |
| `G256` | 79 | ? | | Projection plane for the 3D arc | no | 11:276 |
| `G260` / `G261` | 81 | M | `G260` | Compensation of spindle deflection off / on | no | 11:276 |
| `G266` / `G267` | 83 | M | `G266` | Limit switch checked / not checked | no | 11:276 |
| `G272` | 11 | M | | Cycle: deep-hole tapping, left-hand | no | 11:277 |
| `G273` | 11 | M | | Cycle: fast deep-hole tapping, left-hand | no | 11:277 |
| `G274` | 11 | M | | Cycle: synchronized tapping, left-hand | yes | 11:277 05:250 |
| `G281` | 11 | M | | Cycle: deep holes of small diameter | no | 11:277 |
| `G282` | 11 | M | | Cycle: synchronized deep-hole tapping | no | 11:277 |
| `G283` | 11 | M | | Cycle: fast synchronized deep-hole tapping | no | 11:277 |
| `G284` | 11 | M | | Cycle: synchronized tapping, right-hand | yes | 11:277 05:250 |
| `G296` / `G297` | 61 | M | `G296` | `S` counts as a spindle position (C-axis mode) off / on | no | 11:277 |
| `G300` | 33 | 1 | | End a builder macro of `G301`–`G349` | no (chapter: yes) | 11:195, 277 05:176 |
| `G336` / `G337` | 33 | 1 | | Interactive function: milling a circle clockwise / counter-clockwise | no | 11:277 |
| `G414` / `G415` | 100 | M | | Retract off / on | no | 11:277 |
| `G424` | 98 | 1 | | Start measuring the scale error | no | 11:277 |
| `G429` | 60 | 1 | | Other parameters for a heavy workpiece | no | 11:277 |
| `G430` / `G431` | 54 | M | | Turning mode off / on | no | 11:277 |
| `G432` / `G433` | 55 | M | | Turning-tool compensation off / on | no | 11:277 |
| `G434` / `G435` | 97 | M | | Cutting without the look-ahead collision result off / on | no | 11:277 |
| `G436` / `G437` | 99 | M | | Axis for the time-constant setting: cancel / choose | no | 11:277 |
| `G438` | 101 | 1 | | Set the count of a multi-turn table back | no | 11:277 |
| `G501`–`G580` | 77 | ? | | Macros that switch between the `MODIN` and the `CALL` kind | no | 11:277 |

Only in the chapter, not in the table: `G301`–`G349` and `G350`–`G399` (builder macros, §3.2) [11:195 05:176].

### 6.3 Rows that cannot be read safely

The end of the table [11:277] lists the codes `G442`, `G443`, `G444`, `G445`, `G450`, `G452`, `G453`, `G467`, `G468`, `G469` and, separated from them, these functions: control of the chatter-avoidance machining; tool-posture correction off / on; a command for the highest speed in turning; compensation of geometric errors, reference-point mode off / on; an automatic function off / on whose name is cut; for tilted-plane 5-axis work a command that turns the tool to the plane, and the tilted plane off / on. The groups 85, 104, 105, 106, 108 and 109 belong to them.

**Which code has which function is not readable (verify with a printed copy).** *Note of 2026-12-28 (roadmap 5h-06):* the ten codes and the ten functions match one to one by elimination, and the lathe lists give the same numbers the same functions (LG33-019-R22 p.524, LG33-019-R6 p.442). `G445`, `G453`, `G467` and `G469` ship as not verified; the other six have no entry, so that the commands go on reporting them.

### 6.4 Not assigned

The 2005 table prints the unused numbers with an empty field: `G5`–`G8`, `G12`–`G14`, `G24`–`G29`, `G32`–`G39`, `G45`–`G49`, `G52`, `G63`, `G65`–`G70`, `G72`, `G75`, `G77`–`G79`, `G88`, `G93`, `G96`–`G99` [05:247–249]. The 2011 table does not list `G5`–`G8`, `G12`, `G13`, `G24`–`G29`, `G32`, `G34`–`G36`, `G48`, `G49`, `G52`, `G63`, `G65`–`G67`, `G70`, `G75`, `G77`, `G78`, `G98`, `G99` at all [11:273–277]. So on this control **`G28`, `G49`, `G65`, `G98` and `G99` do not exist**; they point to a Fanuc program.

### 6.5 Mnemonic words

| Words | Group | Meaning | 05 | Page |
|---|---|---|---|---|
| `CALL` `RTS` `MODIN` `MODOUT` | 27 | Subprogram | yes | 11:279 05:251 |
| `CALIN` `CALOUT` | 27 | Call a subprogram for every block, on / off | no | 11:278 |
| `GOTO` `IF` | 28 | Jumps | yes | 11:279 05:251 |
| `NOEX` | 34 | Block is read, not executed | yes | 11:278 05:251 |
| `NCYL` | 36 | Cycle: position without the hole | yes | 11:124, 279 05:251 |
| `OMIT` `RSTRT` | 29 | Hole pattern: leave out points / start at a point | yes | 11:149–150 05:251 |
| `LAA` `ARC` `GRDX` `GRDY` `DGRDX` `DGRDY` `SQRX` `SQRY` `BHC` | 30 | Hole patterns, §9.4 | yes | 11:151–158 05:251 |
| `FMILR` `FMILF` `PMIL` `PMILR` `RMILO` `RMILI` | 31 | Area machining, §9.5 | yes | 11:159–182 05:251 |
| `COPY` `COPYE` | 39 | Repeat with shift and rotation, §5.3 | yes | 11:64–65, 279 05:251 |
| `CHFC` `CHFR` | 76 | Chamfer / rounding at any angle, §9.3 | yes | 11:279 05:251 |
| `MSG` `NMSG` | 35 | Message on the screen | yes | 11:21, 279 05:251 |
| `MITCAN` | 26 | Cancel the shift made by hand | no | 11:267–269, 278 |
| `PREG` | 60 | Store subprograms | no | 11:200, 279 |
| `READ` `WRITE` | 63 | Read from / write to a device | no | 11:278 |
| `FOPENA` `FOPENB` `FWRITC` `CLOSE` | 88 | Files | no | 11:278 |
| `PRINT` `LPRINT` `SPRINT` `PRINTF` `SPRINTF` | 41 | Print | no | 11:270, 279 |
| `EIN` `DIN` `RTI` | 73 | Program interrupt allowed / not allowed / end | no | 11:278 |
| `NURBS` | 1 | NURBS curve | no | 11:278 |
| `TRDL` `TRDT` | 71 | Compound thread cycle along the 1st / 2nd axis | no | 11:278 |
| `TPRF` | 85 | Fast profile milling | no | 11:279 |
| `TLFON` `TLFOFF` `TLFR` `TLOK` `TLCO` `TLID` `TLDC` | 48, 86, 87 | Tool-life management; the words `DA` `DB` `DC` `HA` `HB` `HC` belong to it | no | 11:280 |
| `GRON` `GROF` `GRSK` `GRER` `GRST` `GRCI` `GRCV`, `DRAW` `CLEAR`, `DEF` `DELETE` `SAVE` | 56–59, 62 | Graphics | no | 11:278–279 |
| `MOPLD` `MHPS` | 60, 61 | Tool data for the adaptive control / loader program | no | 11:279 |
| `NOINC` `RTMCR` `RTMDI` `RQNFL` | 37–40, 60 | Used by the control itself | part | 11:278–279 05:251 |
| `PRMDO` `PRMDI` `CONEO` `CONEI` `CAMCV` `PGEND` `PCIR` `RCIRO` `RCIRI` `RSQRO` `RSQRI` `RSQCO` `TAPR` `PRSOL` `HORN` `BOUNS` `SPHRO` `SPHRI` `LCONO` `LCONI` `RLDPN` | 33, 43, 44, 46, 47 | Interactive functions | no | 11:280 |

---

## 7. M codes: the complete table

242 codes from the 2011 table [11:281–289 05:252–257]. **When:** `after` = after the axis move of the block, `with` = at the same time. **Kind:** `M` modal, `1` not modal. **05** says whether the 2005 table has the code. The table prints a group number only once for a block of codes; the group is given where the row shows it, with `?` where it is read from the neighbours.

The builder decides what the machine really has. Codes **marked "builder"** are explicitly outputs or macros for the builder or the user.

### 7.1 Codes that matter to gEdit

| Code | Group | When | Kind | Meaning | Use in gEdit |
|---|---|---|---|---|---|
| `M0` | 1 | after | 1 | Program stop; spindle and coolant stop | stop |
| `M1` | 1 | after | 1 | Optional stop | stop |
| `M2` | 18 | after | 1 | End of program, reset | end |
| `M30` | 18 | after | 1 | End of program, reset | end |
| `M3` | 2 | with | M | Spindle clockwise | spindle |
| `M4` | 2 | with | M | Spindle counter-clockwise | spindle |
| `M5` | 2 | after | M | Spindle stop | spindle |
| `M19` | 2 | after | M | Orient the spindle, `RS=` angle | spindle |
| `M118` | 2 | after | M | Orient, turning the other way | spindle |
| `M119` | 2? | after | M | Orient, the shorter way | spindle |
| `M6` | 3 | after | 1 | Tool change (vertical spindle) | **tool change** |
| `M7` | 8 | with | M | Oil mist on | coolant |
| `M8` | 10 | with | M | Coolant on | coolant |
| `M9` | 24 | after | M | Coolant off: ends `M7`, `M8`, `M12`, `M50`, `M51`, `M59` | coolant |
| `M12` | 22 | with | M | Air blast for chips on | coolant |
| `M50` / `M51` | 23 | with | M | Coolant through the tool, low / high pressure | coolant |
| `M59` | 25 | with | M | Air blast for chips on | coolant |
| `M93` | – | with | M | Coolant through the spindle at medium pressure, or second coolant; 2011 only | coolant |
| `M339` | – | with | M | Air through the spindle on; 2011 only | coolant |
| `M52` | 12 | with | 1 | Cycle return: to the top travel limit | cycle, §8.3 |
| `M53` | 13 | with | M | Cycle return: to the `G71` level | cycle, §8.3 |
| `M54` | 13 | with | M | Cycle return: to the `R` level | cycle, §8.3 |
| `M130` / `M131` | 9 | with | M | A cutting move does not need / needs a turning spindle | check of missing spindle start |
| `M136` / `M137` | 17 | with | M | Feed override ignored / active | feed |
| `M134` / `M135` | 16 | with | M | Spindle override ignored / active | spindle |
| `M201`–`M210` | 26 | with | 1 | Macro, called once (user or builder); 2005: chapter only | subprogram call |

`M3`: clockwise as seen from the spindle; the table describes it as counter-clockwise seen from the workpiece [11:281].

All of these stand in both editions except where noted. Text of `M19`, `M52`–`M54`, `M130`–`M141`, `M201`–`M210` and others: [11:69–71 05:64–66].

### 7.2 Tool change, attachments, pallets

| Code | Group | When | Kind | Meaning | 05 |
|---|---|---|---|---|---|
| `M62` | – | after | M | Prepare a change in the vertical spindle | yes |
| `M63` / `M64` / `M65` | 21? | with | 1 | Tool changer: no next tool / put the next tool back / prepare | yes |
| `M66` / `M67` | 14? | with | 1 | Change between vertical and horizontal spindle, same / other tool | yes |
| `M68` / `M69` | – | after | M | Clamp / unclamp the tool in the vertical spindle | yes |
| `M70` | 3 | after | 1 | Tool change by hand | yes |
| `M71` | 3? | after | 1 | Tool change by hand in an attachment | yes |
| `M72` | – | after | M | Prepare a change in the horizontal spindle | yes |
| `M77` | 3 | after | 1 | Tool change, horizontal spindle | yes |
| `M78` / `M79` | – | after | M | Clamp / unclamp the tool in the horizontal spindle | yes |
| `M157` / `M158` / `M159` | – | after | 1 | Attachment changer (two-station): none / ready / prepare | yes |
| `M163` / `M165` | – | with | 1 | Long tool: none next / prepare | yes |
| `M166` | – | with | 1 | Return mode for the tool in the changer | yes |
| `M170` / `M171` | 3? | after | 1 | Attachment change, floor type / table type | yes |
| `M172` | 3? | after | 1 | Change of a long tool | yes |
| `M173` | 3? | after | 1 | Attachment change, two-station | yes |
| `M177` | 3 | after | 1 | Tool change in an angle attachment | yes |
| `M44` / `M45` / `M46` / `M47` | 38? | with | 1 | Attachment changer, floor type: ready / prepare / none / none (both printed alike) | yes |
| `M48` / `M49` | 38? | with | 1 | Attachment changer, table type: ready / prepare | yes |
| `M94` / `M95` | 3 | with | 1 | Index the attachment forward / backward | no |
| `M17` | 7 | with | 1 | Swivel the head counter-clockwise; only for `M73`–`M76` | yes |
| `M73` / `M74` / `M75` / `M76` | 15 | after | 1 | Swivel head to the front / left / rear / right | yes |
| `M306` | – | with | 1 | Index the attachment on the B axis | no |
| `M328` / `M329` | – | with | M | Lock when the spindle has no tool: active / not active | no |
| `M351` / `M352` | – | with | 1 | Put the attachment / the adapter back into the magazine | no |
| `M356` | – | with | 1 | Swing the magazine pot to the change position | no |
| `M60` | 4 | after | 1 | Pallet change | yes |
| `M101`–`M112` | – | after | 1 | Choose pallet 1–12 | no |
| `M160` / `M161` | 4? | after | 1 | Load / unload a pallet | yes |
| `M289` | – | with | 1 | Mark the pallet | no |

### 7.3 Axes, ranges, clamps

| Code | Group | When | Kind | Meaning | 05 |
|---|---|---|---|---|---|
| `M10` / `M11` | 30 | after | M | A axis clamp / unclamp | yes |
| `M20` / `M21` | 31 | after | M | B axis clamp / unclamp | yes |
| `M22` / `M23` | 32 | after | M | Y axis clamp / unclamp | yes |
| `M24` / `M25` | 33 | after | M | Z axis clamp / unclamp | yes |
| `M26` / `M27` | 35 | after | M | C axis clamp / unclamp | yes |
| `M57` / `M58` | 34 | after | M | W axis clamp / unclamp | yes |
| `M15` / `M16` | 5 | with | M | 4th axis turns clockwise / counter-clockwise | yes |
| `M115` / `M116` | 6 | with | M | 5th axis turns clockwise / counter-clockwise | yes |
| `M331` / `M332` | 57 | with | M | 6th axis turns clockwise / counter-clockwise | no |
| `M40` | 11 | with | M | Spindle range: all four gears allowed | yes |
| `M41` | 11 | with | M | Spindle range: the three upper gears | yes |
| `M42` | 11 | with | M | Spindle range: the two upper gears | yes |
| `M43` | 11 | with | M | Spindle range: the top gear | yes |
| `M81`–`M85` | 27 | after | 1 | W axis to stored position 1–5 | yes |
| `M190`–`M199` | – | after | 1 | W axis to stored position 1–10 | yes |
| `M315` / `M316` | – | after | M | U axis coupled: off / on | no |
| `M320` / `M321` | – | with | M | Tailstock forward / back | no |
| `M346` / `M347` | 59 | with | M | Lock of the B-axis rotation: active / not active | no |
| `M148` / `M149` | – | with | M | Workpiece clamp / unclamp, fixture 1 | no |
| `M281` / `M282` | – | with | M | Workpiece clamp / unclamp, fixture 2 | no |
| `M287` / `M288` | – | with | M | Workpiece clamp / unclamp, fixture 3 | no |
| `M385` | – | with | M | Workpiece clamp by vacuum, fixture 1 | no |

The gear within the range is chosen from the `S` word by itself [11:282 05:253].

### 7.4 Modes and switches

| Code | Group | When | Kind | Meaning | 05 |
|---|---|---|---|---|---|
| `M132` / `M133` | 37 | with | M | Single block ignored / active | yes |
| `M138` / `M139` | 35 as printed | with | M | Dry run **not allowed / allowed** by the table; the chapter says the reverse **(verify)** | chapter |
| `M140` / `M141` | 39 | with | M | Slide hold **off / on** by the table; the chapter says the reverse **(verify)** | yes |
| `M142` / `M143` | – | with | M | Spindle overload detection off / on | yes |
| `M230` / `M231` | 42 | with | M | Direction of the tool length compensation: as it is / reversed | no |
| `M232` / `M233` | 41 | with | M | Direction of the 3D tool length compensation: as it is / reversed | no |
| `M234`–`M237` | 51 | with | 1 | Gears allowed for synchronized tapping, from all four (`M234`) to the upper ones; the table prints `M236` and `M237` alike **(verify)** | chapter |
| `M238` / `M239` | 40 | with | M | Software override **not allowed / allowed** by the table; the chapter says the reverse **(verify)** | chapter |
| `M292` / `M293` | 45 | with | M | Chamfering off / on | no |
| `M294` / `M295` / `M296` | 44 | with | – | Compound cycle: cutting pattern 1 / 2 / 3 | no |
| `M297` | 55 | with | 1 | Hand over the thermal deformation value | no |
| `M300` | – | with | 1 | Do not wait for the spindle's answer | no |
| `M301` / `M302` | 46 | with | 1 | Do not wait for the answer of other M codes / check the answer of `M301` | no |
| `M319` | 53 | with | 1 | Hand over the operating time | no |
| `M326` / `M327` | 52 | with | M | Monitoring of synchronized tapping **off / on** by the table; the chapter says the reverse **(verify)** | chapter |
| `M280` | – | after | 1 | Count a workpiece | no |

### 7.5 Coolant groups, air, doors, chips, sensors

| Code | Group | When | Kind | Meaning | 05 |
|---|---|---|---|---|---|
| `M32` / `M33` | 38? | with | M | Splash door close / open | yes |
| `M87` | – | with | 1 | Oil mist or air on; for `M90`, `M91`, `M98` | yes |
| `M90` / `M98` | – | with | M | Oil mist in the cycle rhythm, vertical / horizontal spindle | yes |
| `M91` | – | with | M | Air blast in the cycle rhythm for tapped holes; `M90` ends it | yes |
| `M88` / `M89` | – | with | M | Dust collector on / off | yes |
| `M176` | – | with | 1 | Dust collector: air | yes |
| `M178` / `M179` | – | with | M | Dust collector mode on / off | yes |
| `M120` | – | with | M | Rinse the workpiece, on | yes |
| `M121` | – | with | M | Air on the attachment or the cutting edge, on | no |
| `M146` / `M147` | – | after / with | M | Air on the workpiece off / on | no |
| `M150` / `M151` / `M152` / `M153` | 28 | with | M | Choose the coolant group: vertical spindle / horizontal spindle / 3rd / 4th | yes |
| `M127` | – | with | M | Touch probe on | no |
| `M144` / `M145` | 19 | after | M | Touch sensor out / back | yes |
| `M154` / `M155` | 20 | after / with | M | Air on the sensor off / on | yes |
| `M278` / `M279` | – | with | M | Chip conveyor off / on | no |
| `M317` / `M318` | – | with | M | Air on the U axis off / on | no |
| `M340` / `M341` | – | with | M | Check of the workpiece seat on / off | no |
| `M342` / `M343` | – | with | M | Air for the seat check on / off | no |
| `M354` / `M355` | – | with | M | Chip flushing off / on | no |
| `M368` / `M369` | – | with | M | Mist collector off / on | no |
| `M374` / `M375` | – | with | M | Laser sensor off / on | no |
| `M378` / `M379` | – | with | M | Coolant flow monitoring **on / off** | no |

### 7.6 Builder and user codes

| Code | Group | When | Kind | Meaning | 05 |
|---|---|---|---|---|---|
| `M181`–`M188` | 38? | with | 1 | **Builder:** signal to an outside device | yes |
| `M201`–`M220` | 26 | with | 1 | **Builder/user:** M-code macros. The chapter describes only `M201`–`M210` [11:71, 195]; `M211`–`M220` stand in the 2011 table only **(verify)** | chapter to `M210` |
| `M311`–`M314` | 4? | with | 1 | **Builder:** robot request 1–4 | no |

Only in the text, not in the table: `M396`–`M399`, produced by the control itself [11:71]. Only in the list of codes the screen can show: `M254` (both editions) and `M13`, `M14`, `M18`, `M34`–`M37` (2005) [11:289 05:257]; no meaning is given, so **no entry**.

---

## 8. Fixed cycles

Both editions describe the cycles the same way [11:119–144 05:102–127].

### 8.1 The words

| Word | Meaning |
|---|---|
| `X Y` | Hole position (the two axes of the plane). May be left out: then the hole is at the present position |
| `Z` | **Bottom of the hole.** `G90`: a position. `G91`: distance from the `R` level. The axis letter must be written; the plane chooses the cycle axis [11:121–128 05:104–110] |
| `R` | **Start level**: rapid ends and feed begins here. `G90`: a position. `G91`: distance from the start point. **An absolute height, not a clearance** |
| `P` | Dwell at the bottom, in seconds or the dwell unit of the machine (as `G04`) |
| `Q` | Depends on the cycle: peck depth (`G73`, `G83`), second dwell (`G74`, `G84`), sideways shift (`G76`, `G87`) |
| `I`, `J` | In `G83`: another way to peck. In `G76`, `G87`: the shift in X and Y |
| `F` | Feed |
| `FA=` | Feed of the way out from the bottom to the `R` level (`G85`, `G89`); left out: `F` |
| `M52` `M53` `M54` | Return level (§8.3) |

`Z`, `R` and `F` must be given in the block or before it; `Q` (or `I`) is required for `G83`, the shift is required for `G76` and `G87` or an alarm follows. `P` and `Q` stay in force for the following cycles [11:127 05:109]. `P Q I J K` count only in a block that drills a hole. The hole data are lost when the cycle ends or the control is reset; `F` stays until a reset.

### 8.2 The cycles

| Code | Words in order | What it does | Page |
|---|---|---|---|
| `G73` | `X Y Z R P Q F` | Peck drilling: feed `Q`, small retract (a parameter), feed again; dwell `P`; rapid out | 11:133–134 05:116–117 |
| `G74` | `X Y Z R P Q F` | **Left-hand tapping.** Spindle runs counter-clockwise; at the bottom it reverses, feeds out to `R`, reverses again. `P` dwell at the bottom, `Q` dwell at `R` | 11:135 05:118 |
| `G76` | `X Y Z R Q P F` or `X Y Z R I J P F` | Fine boring: dwell, spindle orients, tool moves aside by `Q` (or `I J`), rapid out, moves back, spindle on. `Q` wins over `I J`. In `G18` the shift is `K I`, in `G19` `J K` | 11:136–137 05:119–120 |
| `G81` | `X Y Z R P F` | Drilling; dwell `P`; rapid out | 11:138 05:121 |
| `G82` | `X Y Z R P F` | The same as `G81` | 11:138 05:121 |
| `G83` | `X Y Z R Q P F` or `X Y Z R I J P F` | Deep-hole drilling. With `Q`: after every peck out to `R`. With `I J`: peck `I` with a small retract, and out to `R` after every depth `J` | 11:139–140 05:122–123 |
| `G84` | `X Y Z R P Q F` | **Right-hand tapping**, otherwise as `G74` | 11:141 05:124 |
| `G85` | `X Y Z R P F FA=` | Boring: dwell; **feed out** to `R` with `FA` (without `FA` with `F`); rapid from `R` to the return level. A remark on the same page ties `F` to the way above `R` instead, against its own list of steps **(verify)** | 11:142 05:125 |
| `G86` | `X Y Z R P F` | Boring: dwell, spindle stops, rapid out, spindle on | 11:143 05:126 |
| `G87` | `X Y Z R Q P F` or `X Y Z R I J P F` | Back boring: the tool goes down beside the hole to `R` **below**, moves in, feeds **up** to `Z`. The only cycle where `R` is below `Z` | 11:144 05:127 |
| `G89` | `X Y Z R P F FA=` | The same as `G85` | 11:142 05:125 |
| `G80` | (axes) | Cycle off | 11:137 05:120 |

Details of `G83` [11:139–140 05:122–123]: `Q` wins over `I J`; `J0` or no `J` works like `G73` with peck `I`; `I` not smaller than `J` drills with full retracts and peck `J`; `I0` raises an alarm.

Only named in the tables, words unknown: `G79`, `G88`, `G272`, `G273`, `G274`, `G281`, `G282`, `G283`, `G284` (§6). It is likely that `G274` and `G284` take the words of `G74` and `G84` **(verify)**.

Forms in the public programs, all in `DRILLING.min`:

```
N110 G81 Z-4.887 R52. P0 F637 M54
N120 X37.
N210 G80
N240 G73 Z-4.887 R52. Q2. P0 M54
N370 G83 Z-4.887 R52. Q2. P0 M54
N480 G83 Z-4.887 R52. I2. J6. P0 M54
N710 G84 Z-2. R52. P0 F443 M54
N49740 G85 Z-2. R52. P0 F637 FA=636.62 M54
N50130 G76 Z-2. R52. Q.2 P0 F557 M54
```

### 8.3 The return level: `G71`, `M52`, `M53`, `M54`

| Word | Where the tool ends after the hole | Kind |
|---|---|---|
| `M54` | at the **`R` level** | modal, group 13; **active at power-on and after a reset** |
| `M53` | at the level that `G71 Z…` set before | modal, group 13 |
| `M52` | 0.1 mm below the upper travel limit of Z | this block only; wins over `M53` and `M54`; only with Z as the cycle axis, drilling downwards |

[11:123 05:106]

- **`G71 Z…`** only stores the level for `M53`. It must stand before `M53`. The value is always absolute, in the local coordinate system. It is stored for each axis and is lost at a reset [11:133 05:116]. It moves nothing. The 2011 table marks the code as "one block only", the 2005 table does not; the **stored level stays** either way.
- `2.5D_MILLING.min` writes `N6340 G71 Z93.` without any `M53` after it: harmless, and proof that posts write it alone.
- Against Fanuc: `M54` is the `G99` of that control, `M53` with `G71` is close to `G98`. A conversion may use this only with care: `G98` returns to the start height, `M53` to a programmed height.
- For `G87` the return with `M54` is the start point; the 2005 edition says that `M53` is used even if `M54` is written [05:106].

### 8.4 How long a cycle stays active

- The cycle and its words are modal. **Every following block with an axis position makes another hole** [11:124, 132 05:107, 115].
- It ends with `G80`, or with a block with `G00`, `G01`, `G02` or `G03`. `G60` does not end it. In a block like `G01 G73 X… …` the cycle code wins and is carried out [11:131–132 05:114–115].
- `G80` brings back the move code that was active before the cycle (`G00`–`G03`, `G60`). An axis word in the `G80` block is carried out after the cancel.
- **`G80` also stops the spindle:** the control produces an `M05` with it. It does not if a `G00` or `G01` block has ended the cycle before the `G80` [11:124, 137 05:120]. So `G80` straight after the last hole means a stopped spindle; a cutting move after it needs an `M03`. The cycles name the spindle direction as part of their own steps [11:120], and `DRILLING.min` goes from `N210 G80` to `N240 G73` without an `M03`, so a following cycle seems to start the spindle itself **(verify)**. A check for a missing spindle start should know both.
- `NCYL` in a block: the axes position, no hole is made. `NOEX`: no axis move [11:124].
- **Not allowed while a cycle is active:** change of the plane, `G41`/`G42`, 3D compensation, `M06`, area machining, `G30` [11:131 05:114].

### 8.5 Tapping: speed and feed

- `G74` and `G84` tie feed and spindle speed: both overrides are fixed at 100 % while the thread is cut, and a slide hold stops only after the cycle [11:133 05:116].
- **`F` in the fixture is speed times pitch:** `N660 S295 M3` and `N710 G84 … F443` with a tap of pitch 1.5 (295 × 1.5 = 442.5), under `G94`.
- The manual prints no formula. Under `G94`, `F` = speed × pitch is the fixture's evidence; under `G95`, `F` = pitch follows from the definition of the unit, but no text says so for tapping **(verify)**.
- For the feed and speed tools: treat `G74`, `G84`, `G274`, `G284`, `G272`, `G273`, `G282`, `G283` as tapping. Do not scale `F` alone. The codes `G33`, `G178`, `G179` are threads too.

### 8.6 What a cycle means for other gEdit functions

- `R`, `Q`, `P`, `I`, `J` in a cycle block are not an arc radius, not a repeat count, not a dwell of `G04`, and not an arc centre.
- `R` and `Z` are absolute in `G90`: a shift in Z must move **both**, and the level of `G71 Z` too.
- `Q` in `G73`, `G83`, `G76`, `G87` is always a distance and never shifts.

---

## 9. Other milling functions

### 9.1 Arcs and helix

| Form | Plane |
|---|---|
| `G17 G02 X… Y… R… F…` or `G17 G02 X… Y… I… J… F…` | XY |
| `G18 G02 Z… X… R… F…` or `… K… I… F…` | ZX |
| `G19 G02 Y… Z… R… F…` or `… J… K… F…` | YZ |

[11:53–55 05:48–50]

- `I J K` are **always distances from the start point**, also under `G90`. A missing one counts as 0.
- `R` positive: arc up to 180°. `R` negative: more than 180°.
- No end point with `I J K`: full circle. No end point with `R`: no movement.
- `R` and `I J K` not in the same block.
- With one of the two end-point axes missing, a parameter decides what happens.
- **There is no arc radius `L`** as on the lathe.
- Helix (option): add the third axis; less than a full turn per block [11:56 05:51].

### 9.2 Feed, dwell, exact stop

| Form | Meaning | Page |
|---|---|---|
| `G04 F…` or `G04 P…` | Dwell; the unit is 1, 0.1, 0.01 or 0.001 s by parameter (§5.5); at most 99999.999 s | 11:57 05:52 |
| `G09` | Exact stop for the block | 11:39 05:40 |
| `G61` / `G64` | Exact stop on / off | 11:39 05:40 |
| `F1`–`F8` (or to `F9`) | Option: a single digit without a point picks a feed set by a switch or a parameter. **`F1` is then not 1 mm/min**; `F1.` is. The override does not act on it; an alarm under `G95` | 11:37 05:39 |
| `F0` | 2011 only: takes the feed from a parameter (10 m/min as delivered), if a second parameter allows it; otherwise an alarm. Not with `G95` | 11:38 |

A rotary axis moves in degrees per minute: 1 mm/min counts as 1°/min [11:50 05:46].

### 9.3 Chamfer, rounding, angle

- `CHFC` (chamfer) and `CHFR` (rounding) at any angle: named in both mnemonic tables [11:279 05:251], **words not described (verify)**. No template.
- `AG=…` with one axis of the plane: a straight line by its angle and one end coordinate [11:266].
- `M292` / `M293` switch chamfering off and on (§7.4).

### 9.4 Hole patterns (coordinate calculation)

A pattern block calculates points; at each point the active cycle, or a `G00`, `G01`, `G60` move, or the `MODIN` program runs [11:145–158 05:128–140]. The 2005 edition calls the whole chapter an option. Not with `G02`/`G03`, `G41`/`G42` or 3D compensation. At most 65535 points. `X Y` is the reference point; left out: the present position.

| Form | Words | Page |
|---|---|---|
| `LAA X Y I K I K … J` | Points on a line: distance `I`, count `K` (left out = 1), up to 10 distances; `J` angle, first or last | 11:151 |
| `GRDX X Y I J K P`, `GRDY …` | Grid: spacing `I` in X and `J` in Y, `K` and `P` numbers of spacings; `GRDX` runs along X first, `GRDY` along Y first | 11:152 |
| `DGRDX X Y I J K P Q R`, `DGRDY …` | Two grids, the second shifted by `Q` and `R` (left out = half of `I` and `J`) | 11:153–154 |
| `SQRX X Y I J K P`, `SQRY …` | Points along a rectangle, words as the grid | 11:156 |
| `BHC X Y I J K` | Bolt circle: radius `I`, start angle `J`, number of holes `K` (negative = clockwise) | 11:157 |
| `ARC X Y I Q K … J` | Points on an arc: radius `I`, angle step `Q` with count `K`, up to 10 steps; `J` start angle | 11:158 |
| `OMIT R… R…` | Leaves out the points with these numbers, for the next pattern; at most 30 | 11:149 |
| `RSTRT R…` | Starts the next pattern at this point; meant for restarting by hand | 11:150 |

The reference point itself gets **no hole** in the line, grid and rectangle patterns: a grid of `K` by `P` spacings has (`K`+1) × (`P`+1) − 1 points, a rectangle 2 × (`K`+`P`) − 1 [11:151–156]. For `BHC` and `ARC` the point `X Y` is the centre. A hole count or a "positions" list must know this.

### 9.5 Area machining

General form [11:163 05:141–165]:

`FMILR X Y Z I J K P Q R D F FA= FB=`

| Word | Meaning | If left out |
|---|---|---|
| `X Y` | Corner used as the reference point | present position |
| `Z` | Finished surface | must be given |
| `I` `J` | Length in X and in Y, with sign | must be given |
| `K` | Allowance that stays | 0 |
| `P` | Width of cut in per cent of the cutter, 1–100 | 70 |
| `Q` | Depth of each pass | all in one pass |
| `R` | Rapid level | must be given |
| `D` | Cutter radius number; not 0 | must be given |
| `F` | Feed | must be given here or before |
| `FA=` | Second feed (pockets and rims) | 4 × `F` |
| `FB=` | Third feed (pockets only) | `F` / 4 |

[11:163–164]

| Code | Does | Page |
|---|---|---|
| `FMILR` | Faces a rectangle, roughing | 11:167–168 |
| `FMILF` | Faces a rectangle, finishing | 11:167–168 |
| `PMIL` | Pocket, back and forth | 11:171–174 |
| `PMILR` | Pocket, spiral | 11:175–177 |
| `RMILO` | Mills around the outside | 11:178–182 |
| `RMILI` | Mills around the inside | 11:178–182 |

The 2005 edition calls the chapter an option. `M52` works here too [11:159].

### 9.6 5-axis and tool-centre-point functions

**Not described in these manuals.** The 2011 table names them; words, limits and behaviour belong to the special-functions manual, which we do not have:

- `G169` tool length compensation at the cutting edge on, `G170` off, `G171` along the tool axis on [11:276]. In `5X_MILLING.min` the code stands **alone** in its block (`N110 G169` … `N46210 G170`); between them the blocks give `X Y Z A C`, and after `G170` the post writes `G56 H1` again. That is all the evidence we have **(verify)**.
- `G68` / `G69` tilted coordinate system: **`G68` is off, `G69` is on** [11:274], the opposite of Fanuc's `G68`/`G69`.
- `G45`–`G47` side and leading-edge compensation for 5 axes [11:273].
- `G172`, `G173`, `G256` 3D arcs [11:276].
- Tilted-plane work: codes unreadable (§6.3).

Rotary tables that are described [11:261–265]: `B` in steps of 5° or 1° with a direction code (`M15` clockwise, `M16` counter-clockwise), or in 0.001°. A multi-turn axis ignores `M15`/`M16`. While `G169` is active, a rotary axis move and the straight axes belong together: a command that shifts or mirrors single axes must refuse such a section.

---

## 10. What differs from the lathe profile

### 10.1 Same number, different meaning

| Code | Lathe (`okuma.json`) | Machining centre | Page |
|---|---|---|---|
| `T` | 4 or 6 digits, with offset numbers; runs at once | up to 4 digits, tool number only; `M06` changes | 11:68 |
| `G13` / `G14` | turret A / B | `G13` unknown; `G14` names an axis | 11:273 |
| `G17`–`G19` | plane of the compensation; `G18` at power-on | working plane; `G17` in practice | 11:51 |
| `G20` / `G21` | home position / tool-change position | check inch / metric | 11:61 |
| `G31` | thread pass | skip function | 11:273 |
| `G33` | thread pass along Z | thread cutting cycle | 11:273 |
| `G37` | feed with the driven tool, reverse | reduced air cutting off | 11:273 |
| `G40`–`G42` | nose radius | cutter radius with `D` | 11:73 |
| `G50` | speed limit or zero shift | scaling off | 11:66 |
| `G53`–`G59` | unknown | **tool length compensation with `H`** | 11:72 |
| `G64` | corner function off | exact stop off | 11:39 |
| `G71` | thread cycle | return level for cycles | 11:133 |
| `G72` | thread cycle on the face | reference point of a pattern | 11:274 |
| `G73` | grooving cycle | peck drilling | 11:133 |
| `G74` | face grooving or drilling | left-hand tapping | 11:135 |
| `G76` | rounding at a corner | fine boring | 11:136 |
| `G80` | end of a LAP shape | cycle off | 11:137 |
| `G81`–`G87` | LAP roughing and finishing | drilling, tapping, boring | 11:138–144 |
| `G88` | LAP threading | drilling in steps | 11:274 |
| `G92` | not assigned | set the work coordinate system | 11:60 |
| `G96` / `G97` | constant cutting speed / fixed speed | set the local system / calculate the coordinates again. Constant cutting speed is `G196` / `G197` | 11:274, 276 |
| `G101`–`G103` | contour with the C axis | user macros | 11:195 |
| `G107`, `G108`, `G110`–`G113`, `G119` | tapping, turret choice, arc threads, plane | user macros | 11:195 |
| `G133` | contour on the side | constant rim speed off | 11:275 |
| `G137` / `G138` | coordinate conversion / Y-axis mode | contour machining mode off / on | 11:275 |
| `G140`–`G143` | choice of the spindle | straight-line rapid, plunging, rotary move | 11:275 |
| `G164`–`G170` | user macros | turning cuts, table control, **`G169`/`G170` tool-tip compensation** | 11:276 |
| `G171`–`G176` | user macros (program map) | 5-axis compensation, 3D arcs, others | 11:276 |
| `G178` / `G179` | driven-tool tapping | thread cutting cycle | 11:276 |
| `G180`–`G189` | driven-tool cycles | angle head, tolerance control, length compensation | 11:276 |
| `M12` | driven tool stop | air blast | 11:281 |
| `M15` / `M16` | direction of the C axis | direction of the 4th axis | 11:281 |
| `M17` | gauging data | head swivel | 11:281 |
| `M20`–`M27` | tailstock, chuck, thread options | axis clamps | 11:281 |
| `M32`, `M33` | thread infeed | splash door | 11:281 |
| `M40`–`M43` | gears | ranges of gears; chosen from `S` | 11:282 |
| `M44`, `M48`, `M49` | gear 4, speed override | attachment changer. Override is `M134`/`M135` | 11:282 |
| `M57`–`M60` | waiting, chuck pressure | W clamp, air, **pallet change** | 11:282 |
| `M63` | do not wait for the spindle | no next tool | 11:282 |
| `M73`–`M75` | thread infeed | head swivel | 11:283 |
| `M83`–`M85`, `M87`–`M89` | chuck, LAP, turret, air | W positions, mist, dust | 11:283 |
| `M98` | tailstock force | oil mist | 11:284 |
| `M109` / `M110` | C-axis mode off / on | pallet 9 / 10 | 11:284 |
| `M136` | back to the cycle start | feed override ignored | 11:284 |
| `M140` / `M141` | live-tool tapping, C clamp | slide hold | 11:285 |
| `M146` / `M147` | C axis unclamp / clamp | air on the workpiece | 11:285 |
| `M160`, `M161`, `M163`, `M165` | overrides | pallets, long tools | 11:285 |
| `V1` | common variable | not a variable; `VC1` | 11:204 |
| `R` on an arc | not used; radius is `L` | radius | 11:53 |
| Skip `/` | one level | levels 1–9 | 11:19 |
| Decimal point | never matters | can decide (setting) | 11:27–31 |

More than half of the lathe's G entries and most of its M entries would be wrong. **The code file does not inherit from `okuma.json`.**

### 10.2 Lathe codes that do not exist here

`G24`, `G25`, `G32`, `G34`, `G35`, `G36`, `G65`, `G75`, `G77`, `G78`, `G132`, `G136`, `G161`–`G163`, `G190`, `G191`, `G298`, `G313`, `G314`; `M34`, `M55`, `M56`, `M61`, `M86`, `M99`, `M100`, `M162`, `M164` (compared with §6 and §7; `G313` and `G314` fall into the range of the builder macros). `M13` and `M14` have no meaning in the table.

### 10.3 The same, may be copied from `okuma.json`

- `G0`, `G1`, `G90`, `G91`, `G93`, `G94`, `G95`.
- `G2`, `G3`, but with `R` or `I J K` instead of `L`.
- `G4`, but `P` is allowed beside `F`.
- `G15`, `G16`: same idea; the range is 0–200 and `H0` means the machine system. Write the text again.
- `M0`, `M1`, `M2`, `M30`, `M3`, `M4`, `M5`, `M6`, `M8`, `M9` (add the codes it ends), `M19` (with `RS=`).
- `CALL`, `RTS`, `MODIN`, `MODOUT`, `GOTO`, `IF`, `END`, `PSELECT`, and the operators `EQ NE GT GE LT LE AND OR EOR NOT`.
- `READ`, `WRITE`, `DRAW`, `CLEAR`: same names; the milling manual only lists them. `CALRG` (larger arc) belongs to `L` arcs and is **not** copied: a negative `R` does it here.

---

## 11. Detection markers

Counts are lines in the public programs, comments left out. "Other lathe files" are all Okuma lathe fixtures: `tests/fixtures/nc/okuma/`, `tests/fixtures/channels/nc/okuma/`, `tests/fixtures/exit2/okuma-lathe.MIN`, `tests/fixtures/exit2/checks-okuma.MIN`, and the sample `okuma-lathe.nc`.

### 11.1 For the machining centre

| Marker | 2.5D | 5X | DRILL | TURN | Other lathe files | Manual | Weight |
|---|---|---|---|---|---|---|---|
| `G56 H…` (or `G54`–`G59` with `H`) and no `G43`/`G44` before | 4 | 2 | 5 | 0 | 0 | 11:72. The P200 lathe has no `G54`–`G59` (LG33-013-R4 p. 350); the P300 lathe lists `G54`, `G55` and `G56` as an optional tool length offset for X, Y and Z (LG33-019-R6 p. 433), no format found, so whether it takes `H` is open **(verify)** | **enough against the lathe**, with a small weight: `G54 H1` is rare on a Fanuc mill, not impossible. `H` may stand anywhere in the block (`G81 G56 X… Y… R… Z… F… H…` [11:150]) or take an expression (`H=VC1` [11:204]) |
| `G16 H0` with an axis word | 8 | 2 | 10 | 0 | 0 | 11:60 | **enough against the lathe** (`G16 H` is an option on a lathe and starts at 1 there; `H0` is the machine system here) |
| `G15 H…` | 1 | 1 | 1 | 0 | 0 | 11:60 | Okuma for sure; **against the lathe only strong**, because lathes have it as an option (lathe note §4.1) |
| Cycle `G73 G74 G76 G81`–`G87 G89` with `R` **and** `M52`, `M53` or `M54` in the block | 0 | 0 | 8 | 0 | 0 | 11:123 | **decisive alone**: Fanuc has no such M code, and `G81`–`G87` are LAP on the lathe |
| Area words `FMILR`, `FMILF`, `PMIL`, `PMILR`, `RMILO`, `RMILI` followed by a word, and `OMIT R` | 0 | 0 | 0 | 0 | 0 | 11:149, 159–182 | **decisive alone** by the manual; no public program has one. The lathe manual's table and format write `LOMIT` for `OMIT` |
| Hole-pattern words `BHC`, `GRDX`, `GRDY`, `DGRDX`, `DGRDY`, `SQRX`, `SQRY`, `LAA`, `ARC`, `RSTRT R` followed by a word | 0 | 0 | 0 | 0 | 0 | 11:150–158 | Okuma for sure, **nothing against the lathe**: the P300 lathe and multitasking manual has the same words in the same form (LG32-164-R30 ch. 41, p. 333–347). Same weight in both profiles. Leave out `COPY`: too common as a word |
| `G11 X… Y… P…` | 0 | 0 | 0 | 0 | 0 | 11:62 | strong; not alone (other controls use `G11` too) |
| `T` of 1–4 digits and `M06` in one block | 4 | 1 | 5 | 0 | 0 | 11:68 | **only together** with an Okuma marker: every Fanuc mill writes it, also `tests/fixtures/nc/fanuc/f08-tapping.MIN` |
| Cycle with `R`, without `M52`–`M54` | 0 | 0 | 0 | 0 | 0 | 11:121 | only together: Fanuc form |
| Sequence number of 5 digits | 0 | 39627 | 4023 | 0 | 0 | 11:14 | decisive **against the lathe**, says nothing against other controls |
| Arc with `R` | 202 | 0 | 0 | 0 | 0 | 11:53 | against the lathe only |
| `G41`/`G42` with `D` | 2 | 0 | 0 | 0 | 0 | 11:73 | against the lathe only |
| `G17` | 1 | 1 | 1 | **3** | 0 | 11:51 | **not a marker**: `TURN.min` has it for driven tools |
| `G169`, `G170` | 0 | 2 | 0 | 0 | 0 | 11:276 | weak: user macros on the lathe |
| `VC1` | 0 | 0 | 0 | 0 | 1 (a line with a planned mistake in `checks-okuma.MIN`) | 11:204 | weak; Okuma, points to the mill |
| `G71 Z…` with no other word | 1 | 0 | 0 | 0 | 0 | 11:133 | strong against the lathe, whose `G71` needs more words |

### 11.2 For the lathe (against this profile)

| Marker | TURN | Mills | Why |
|---|---|---|---|
| `T` with 6 digits | 6 | 0 | the mill takes at most 4 [11:68] |
| `G50 S…` with no other G code and no `M3`/`M4` | 1 | 0 | `G50` takes no words here [11:66]. In a block with other G codes or a spindle start it is "scaling off" (`G17 G40 G80 G50 S5000`); no rule says it has to stand alone, as there is for `G10`/`G11` [11:62] |
| `G96 S…` | 3 | 0 | `G96` sets the local coordinate system here [11:274]; its words are not described **(verify)** |
| `G85`–`G88 N…` (LAP call), not `NCYL`, `NOEX`, `NMSG` | 0 (in `o05-lap-tap`) | 0 | those are cycles here, and `NCYL` and `NOEX` are words of a cycle block [11:124] |
| Arc with `L` | 12 | 0 | no such word here [11:53] |
| `SB=` beside `M12`–`M14`, a G code or an axis word, not in a `CALL`, `MODIN` or macro block | 6 | 0 | speed of the driven tool. `SB=5` alone is a legal local variable here [11:208, 291] |
| `G181`–`G189` with positions | 6 | 0 | angle head and switches here [11:276] |
| `M109`, `M110` | 3 | 0 | pallets here [11:284] |
| `V1 =` | – | 0 (but the sample `okuma-mill.nc`) | `VC1` here |
| `X`/`Z` moves and never a `Y` | – | – | weak |

### 11.3 Advice for the rule

1. Move the two patterns that exist in the lathe profile (`G15`/`G16 H`, `G56 H`, weight 400 each) to the new profile, and let the lathe keep `G15 H` with a **low** weight: a lathe with the option writes it too.
2. `G56 H` and `G16 H0` + axis: a little more than the lathe profile gives the same line (420 against its 400 where the `H` follows the code, 4 against 1 where other words stand between). A weight of 20 for the long form was tried: one line `G54 H1` then took a short Fanuc program (35 against 23). Both are near the head of every public milling program (`N20`, `N60`), so a scan of the first blocks sees `G15 H1` and `G56 H1`.
3. Cycle + `M52`/`M53`/`M54`, and the area words: above the lathe. The pattern words: the same weight in both profiles.
4. The lathe profile's low-weight pattern for `G71`/`G72` with `X` or `Z` and no `G`/`P` also matches `G71 Z93.`; the new profile needs a counterweight for `G71 Z` alone.
5. The lathe profile's patterns `G18x` and `V1 =` stay with the lathe.
6. `okuma-mill.nc` has none of the strong markers. After its correction (§2.6) it should have `G15 H1` and `G56 H1`.
7. A file with only `T1 M6`, `G17`, `R` cycles and no Okuma marker **must stay Fanuc**, whatever its extension; `f08-tapping.MIN` guards that.

---

## 12. Templates worth shipping

Forms only; labels and texts are written with the code file. All are described in both editions unless noted.

| # | Form | Page |
|---|---|---|
| 1 | `G15 H1` | 11:60 05:55 |
| 2 | `G16 H0 Z…` | 11:60 05:55 |
| 3 | `T… M06` | 11:68 05:63 |
| 4 | `S… M03` | 11:68–69 05:63–64 |
| 5 | `G56 Z… H…` | 11:72 05:67 |
| 6 | `G53` | 11:72 05:67 |
| 7 | `G01 G41 X… Y… D… F…` | 11:73 05:68 |
| 8 | `G01 G40 X… Y…` | 11:73 05:68 |
| 9 | `G17 G02 X… Y… I… J… F…` | 11:53 05:48 |
| 10 | `G17 G03 X… Y… R… F…` | 11:53 05:48 |
| 11 | `G17 G02 X… Y… Z… I… J… F…` (helix, option) | 11:56 05:51 |
| 12 | `G04 F…` | 11:57 05:52 |
| 13 | `G30 P…` | 11:34 05:36 |
| 14 | `G11 X… Y… Z… P…` | 11:62 05:57 |
| 15 | `G10` | 11:62 05:57 |
| 16 | `G81 X… Y… Z… R… P… F… M54` | 11:138 05:121 |
| 17 | `G73 X… Y… Z… R… P… Q… F… M54` | 11:133 05:116 |
| 18 | `G83 X… Y… Z… R… Q… P… F… M54` | 11:139 05:122 |
| 19 | `G83 X… Y… Z… R… I… J… P… F… M54` | 11:139 05:122 |
| 20 | `G84 X… Y… Z… R… P… Q… F… M54` | 11:141 05:124 |
| 21 | `G74 X… Y… Z… R… P… Q… F… M54` | 11:135 05:118 |
| 22 | `G76 X… Y… Z… R… Q… P… F… M54` | 11:136 05:119 |
| 23 | `G85 X… Y… Z… R… P… F… FA=… M54` | 11:142 05:125 |
| 24 | `G71 Z…` (before a cycle with `M53`) | 11:133 05:116 |
| 25 | `BHC X… Y… I… J… K…` | 11:157 |
| 26 | `GRDX X… Y… I… J… K… P…` | 11:152 |
| 27 | `LAA X… Y… I… K… J…` | 11:151 |
| 28 | `FMILR X… Y… Z… I… J… K… P… Q… R… D… F…` | 11:163 |
| 29 | `CALL O… Q…` | 11:188 05:169 |
| 30 | `IF [VC1 EQ 1] N…` | 11:202 05:183 |

Not as templates until a source is found: `G169`, `G274`, `G284`, `CHFC`, `CHFR`, `G68`/`G69`.

---

## 13. Open questions

### 13.1 To verify

1. **`G169` / `G170` / `G171`**: words and limits, and whether `H` may stand in the block. Needs the special-functions manual or an owner.
2. **`G274` / `G284`**: are the words those of `G74` / `G84`? Is `F` the pitch or speed times pitch?
3. **Tapping under `G95`**: is `F` the pitch?
4. **`T0`**: does it really mean "no next tool", and what does `T0 M06` do?
5. **Continuation sign**: `&`, `$`, or both.
6. **Contradictions inside the manual** (table against chapter): `M138`/`M139`, `M140`/`M141`, `M238`/`M239`, `M326`/`M327`. Entries should name the function ("slide hold ignored or active") without saying which is which, until checked.
7. **Unreadable rows** `G442`–`G445`, `G450`, `G452`, `G453`, `G467`–`G469`, and groups marked `?` in §6.2: a look at the printed page 277 (2011) settles them.
8. **`G178`** is printed as active at power-on, which makes no sense for a cycle in group 1.
9. `M211`–`M220`: table only. `M236` and `M237`: printed with the same text.
10. Words of `G14`, `G31`, `G33`, `G72`, `G79`, `G88`, `G96`, `G147`, `CHFC`, `CHFR`.
11. **Power-on state** of the machines in question: plane, `G90`/`G91`, `G94`/`G95`, and the number setting (§5.5).
12. `F0` and the one-digit feeds: how many machines use them.
13. Whether `G81` and the other drilling cycles start the spindle themselves after the `M05` of a `G80`: the cycle table and `DRILLING.min` point to it, no sentence says it. Also the stretch that `FA=` is for in `G85`/`G89` (§8.2).
14. The rule "only one of `S`, `T`, `M` in a block" against real programs.

### 13.2 Where the editions differ

| Point | 2005 | 2011 |
|---|---|---|
| Standard number of `H` and `D` | 50 | 100 |
| Subprogram nesting | 8 | 16 |
| Two `T` words in a block | not mentioned | the last one counts |
| `G39`, `G97`, `F0`, tilted system `G68`/`G69` | not there | there |
| G table | 82 codes, the rest empty | 187 codes, and 80 more as the range `G501`–`G580` |
| M table | to `M199` | to `M385`; also new below: `M93`–`M95`, `M101`–`M112`, `M121`, `M127`, `M138`, `M139`, `M146`–`M149` |
| `G71` | no mark | marked "this block only" |
| `G10`/`G11`, hole patterns, area machining | options | not marked as options |
| `VC401`–`VC1000` | lost at power-off | a parameter decides what is kept [11:207] |
| `G87` with `M54` | returns as with `M53` [05:106] | returns to the start point |

The newer edition is the base; no code changed its meaning between the two.

### 13.3 Answers to the lathe note's open questions

**Question 12** (a profile of its own, and a manual for it): the two OSP-P200M manuals are that source. The profile needs its own code file; §10.1 lists the reasons. What stays open is the OSP-P300M.

**Question 13:**

- `G16 H0`: a move in **machine coordinates**, for one block [11:60 05:55].
- `G71 Z`: stores the **return level for `M53`**; no movement [11:133 05:116].
- `M54`: after each hole the tool returns to the **`R` level**; modal, and active at power-on [11:123 05:106].
- `P` in the drilling cycles: **dwell at the bottom**, with the unit of `G04` [11:126–127 05:109].
- `G169` / `G170`: **tool length compensation at the cutting edge on / off**; `G170` is active at power-on. Only the 2011 table says so [11:276]; nothing describes the words.
- Five-digit `N`: **accepted**, up to 5 characters [11:14, 16 05:15, 17].

### 13.4 What the manuals do not cover

- OSP-P300M and later.
- The special functions: 5-axis compensation, tilted planes, turning on a machining centre, high-speed control, tool-life words, synchronized tapping.
- Measuring cycles: a manual of its own exists (§3.3); not worked through here.
- Everything the machine builder defines: macros `G301`–`G399`, signals `M181`–`M188`, the positions of `G30`.
