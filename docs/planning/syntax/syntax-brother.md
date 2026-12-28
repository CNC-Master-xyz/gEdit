# Brother CNC-A00, CNC-B00 and CNC-C00: syntax notes (differences from the Fanuc mill data)

Planned dialect id in gEdit: `brother`, a `mill` profile. It will be a **child** of the shipped Fanuc mill profile (`src/lib/data/profiles/fanuc-gcode.json`, code file `src/lib/data/codes/fanuc.json`), step D7.3 of [more-dialects.md](../more-dialects.md). This note lists what a Brother control reads differently from, or in addition to, that data, and which entries of the parent it does not have. Nothing of this is built yet.

Anything marked **(verify)** is open: the manuals are silent, unreadable or contradict each other. It is not filled in from general knowledge. Nothing here was tried on a machine.

---

## 1. Scope and sources

**In scope.** Milling programs in NC language (the manuals also say ISO or DIN/ISO) for the TC series with CNC-A00 and CNC-B00 and for the Speedio machines with CNC-C00.

**Not covered.** The conversational programs, wire erosion machines, and turning on the M140 beyond the short list in §5.3.

Pages are PDF pages.

| Short name | Source | Readable text |
|---|---|---|
| **C** | S500X1/S700X1 programming manual, NC language, CNC-C00, English 2012, 308 pages | all of it. **The main source of this note** |
| **CD** | S500X1/S700X1/M140X1 programming manual, German 2014, 304 pages | all |
| **CG** / **CM** / **CZ** | Three extracts for CNC-C00, English 2014: G codes (4 p.), M functions (4 p.), canned cycles (37 p.) | all |
| **C3** | S500X1/S700X1 programming manual, English 2013, 320 pages | in parts (281–287 used) |
| **CO** | S500X1/S700X1/M140X1 operation manual, data, German 2013 | 134–137, 277–282, 297–298 used |
| **CE** | CNC-C00 operation manual, German 2014, with a short NC example | 441–443 used |
| **CW** | S300X1 to S1000X1 maintenance manual, English 2015: alarm list | 521–526 used |
| **CV** | S300X1 to S1000X1 operation manual, advanced, English (file dated 2005, the machines are later) | 206, 428–429, 568–574 used |
| **CT** | M140X1 thread cutting function, English, no date, 14 pages | all |
| **BG** / **BGD** | CNC-B00 G-code list, English 2012 and German 2013, 4 pages each | all |
| **BS** / **BX** | CNC-B00 extracts: S, T and M functions, English 2012 (12 p.); macro chapter, English 2014 (22 p.) | all |
| **B07** / **B08** / **B09** / **B11** | CNC-B00 programming manuals, English: 2007 (236 p.), 2008 (242 p.), TC-S2D 2009 (242 p.), 2011 (254 p.) | **only the last quarter** |
| **B08D** | CNC-B00 programming manual, German 2008, 243 pages | only about 200–243 |
| **A** | CNC-A00 programming manual, NC language, English, no date, 266 pages | **only about 241–264** |
| **AD** | TC-22A/31A programming, chapter 4, German, no date, 172 pages | about 121–171 |
| **AP** / **AX** | TC-22A/31A user parameters / application examples, both German | 6–7 / 4, 7 used |
| **AI** | TC-31A safety, installation and setup manual, English 2006: factory values and a commented example program | 275, 399–402, 607–620 used |
| **AS** | TC-S2A installation manual, English 2004: alarm list | 610–611 used |
| **AT** | TC-22A technical data, German | 8–12 used |

Compared with: Fanuc 0i-F operator's manual B-64604EN (p. 58–62), [syntax-fanuc.md](syntax-fanuc.md), [syntax-haas.md](syntax-haas.md), [syntax-mazak.md](syntax-mazak.md), [syntax-okuma.md](syntax-okuma.md) and [syntax-okuma-mc.md](syntax-okuma-mc.md).

**What is missing, and what that leaves open.**

1. **CNC-A00 programming manual (A): pages 1 to 240 have no text in the knowledge base.** They hold the number format, the G-code list, compensation and `G100`. The A00 column of §1.1 is put together from other A00 papers. Whether A00 has a code that none of them shows is unknown.
2. **CNC-B00 programming manuals (B07 to B11, B08D): the first chapters have no text.** The complete G-code list is there as an extract (BG, BGD), the macro chapter too (BX). The **words** of the B00 G codes and cycles could not be read.
3. **No programming manual for the C00 machines from 2015 on** (S300X1, S1000X1, M140X2, R450X1, R650X1). Their operation and alarm manuals name functions that C does not describe: `G54.2`, G codes and M codes set up as macro calls (§5.3, §8.1).

### 1.1 The three generations compared

Only what a CAM program contains. "n. r." = the page could not be read.

| Topic | CNC-A00 | CNC-B00 | CNC-C00 |
|---|---|---|---|
| Number without a point | user parameter: `10` is 10 mm or 0.010 mm; factory value 10 mm (AP 6; AI 399) | n. r. | the same parameter, factory value whole units (C 17–18; CO 134) |
| `F` range | 1–999999 mm/min, per minute only (AD 145) | 1–999999 mm/min, per minute only (B08D 227) | 0.01–999999.99 mm/min, or 0.0001–999.9999 mm/rev (C 260) |
| `G95`, `G96`, `G97` | not seen in any A00 text | not in the list (BG 1–4) | yes (C 260, 264) |
| Turning tool: `G141` `G142` `G143` `G144`, `M141` `M142` `M303`–`M305` | not seen | not in the lists (BG 1–4; B11 241–243) | yes (C 112, 140–142, 272–275) |
| `G277` `G278` deep-hole tapping | not seen | not in the list | yes (C 167–169) |
| Tapping `G77` `G78`, cycles `G177`–`G189`, one-shot `G173` `G183` | yes, `G177`/`G178` not seen (AD 122–128; AI 607–618) | yes (BG 3) | yes |
| Pecks that get smaller: `W V` instead of `Q` | yes (AD 123, 126, 129–130) | n. r. | yes (C 169–175) |
| Circle `G12`/`G13` | not seen | yes. BG and BGD list only `G13`, the table of the accuracy mode lists both (B09 209) | yes (C 47–48) |
| Hole patterns `G36`–`G39` | yes (AI 612–618) | yes (BG 2) | yes (C 188–192) |
| Extra work offsets `G54.1 P1`–`P48` | yes (AT 8–12) | yes (BX 7) | yes (C 55) |
| `G100` / `M06`: the word `R` | **height for the tool change** on machines with a tool arm (A 244–257) | n. r. | **ignored** (C 181, 183) |
| `M06` with a spindle M code in the block | allowed on some machines, an alarm on others (A 244–257) | **not** allowed; with `G100` it is (B11 244; B09 232) | allowed when the parameter for several M codes is on (C 269) |
| M codes per block | one, plus the spindle code at the tool change (A 244–257) | n. r. | one, or up to three by user parameter (C 276) |
| High-accuracy mode on / off | `M234` / `M235` (A 258) | `M260`–`M262`, later up to `M265` / `M269` (B08 205; B09 207; B11 241–243) | `M260`–`M267` / `M269` and `M280`–`M287` / `M289` (C 272–275) |
| `G210` accuracy values | not seen | not in the list | yes (C 73) |
| Start a subprogram at a block: `M98 … H…` | **not described** (AD 158) | yes (B09 215; B08D 218) | yes (C 252, 255) |
| `M96` / `M97` interrupt macro | not seen | not in the list; plain signal outputs | yes, an option (C 220–222, 279) |
| Macro variables | `#1`–`#26`, `#100`–`#199`, `#500`–`#599` (AD 132) | n. r. | `#1`–`#33`, `#100`–`#199`, `#500`–`#999` (C 196–197) |
| Jump target `GOTO` | 1–9999 (AD 138) | n. r. | 1–99999 (C 207) |

**Conclusion.** They differ, so by the plan's rule C00 is the profile. C00 has everything that was found on B00 and A00, apart from A00's `M234`/`M235`. Most differences are "the older control has fewer codes": there an entry only needs a sentence "from CNC-C00 on". **Four differences change what the same text means or whether it runs, and are worth a machine setting:**

| Setting | Values | Default |
|---|---|---|
| Number without a point (§2.1) | whole units / smallest step / smallest step with the fine option | whole units |
| `R` in the `G100`/`M06` block | ignored (C00) / height of the tool change (A00) | ignored |
| More than one M code in a block | one / up to three (C00) | one |
| Control generation, for the check "code is not on this control": `G95` `G96` `G97` `G141`–`G144` `G277` `G278` `G210` `M96` `M97` `M280`–`M289` need C00, `M98 H` needs B00 or C00, `M234` `M235` are A00 | C00 / B00 / A00 | C00 |

---

## 2. Program structure and lexical syntax

| Topic | Brother | Compared with the parent |
|---|---|---|
| Program number | On the control a program is a file: `O` and four digits, `.NC` for NC language (CO 279). The programming manual allows the address `O` inside a program only in a comment (C 17). In a transfer file `O` and four digits in the first block name the program, and one input method splits a file with several programs at these numbers (CO 297–298). The A00 examples start with `O1000`, `O5000 (…)` (AX 4, 7). | `O` as a header, four digits. A file without `O` is normal here, not an error. |
| Several programs in one file | Split by program number, or by `M02`/`M30`/`M99`, by a communication parameter (CO 297–298; the row for the second method prints `M01` once and `M02` once) | Parent's rule by `O` is right; a second program without `O` is possible |
| `%` | Header and footer. With the parameter on, everything from `%` to the end of that block is skipped, and the next `%` ends the file (CO 277) | same |
| Program end | `M02` or `M30` for a main program, `M99` for a subprogram (C 16); without `M02`/`M30` alarm SM4009 (CW 522). `M02` and `M30` stand alone: another G or M code in the block is an alarm (C 278; B11 243; A 243) | a real error here |
| Text after `M30` | **Read by the control in two cases**: local subprograms stand there (C 256), and the list `M98P…` that must name every program called with a variable `P` (C 213, 253) | Never cut or ignore it |
| Length of a block | 128 characters (C 16–17; alarm SM4008, CW 522; A00 the same, AS 610) | new limit |
| `N` | 1 to 99999 at the start of the block, no `N0`, leading zeros are ignored, any order (C 19). It cannot be a variable (C 195–196). A00 names 4 digits for jump targets (AD 138, 160) | `numbering.max` 99999 stays |
| Block skip | `/` in front of the block or directly behind `N`; in any other place an alarm. No numbered levels (C 19) | levels off |
| Comment | `( … )`, opened and closed in the same block (C 19; alarm SM4031, CW 524; A00 the same, AS 611) | same |
| Several G codes of one group | the last one counts. Many pairs of different groups are an alarm (C 72, 74–79) | see §5.4 |
| Inch or metric | **No code.** A user parameter of the machine, factory value metric (AI 400; the macro variable `#4006` reads it, C 201). `G20`/`G21` are not on the control | see §5.2 |
| Running from a memory card | no `WHILE`; `GOTO` only forwards; no `M99` in the main program and no `M99 P` (CO 277) | a limit of one mode of operation, only a hint |

### 2.1 Numbers without a decimal point

Two user parameters decide, independently of each other (C 17–18):

| User parameter | 0 (whole units) | 1 (smallest step) | 1 with the option for finer steps |
|---|---|---|---|
| "Program unit" | `X1` is 1 mm, 1 inch, 1° | 0.001 mm, 0.0001 inch, 0.001° | 0.0001 mm, 0.00001 inch, 0.0001° |
| "Program feed rate unit" | `F1` is 1 mm/min or 1 mm/rev | 0.01 mm/min or 0.0001 mm/rev (inch: 0.001 / 0.00001) | 0.001 mm/min or 0.00001 mm/rev |

- **Factory value of both: 0**, on A00 (AI 399; AP 6) and C00 (CO 134, items 11 and 12). For B00 not found **(verify)**.
- Digits below the smallest step are cut off, not rounded (C 18).
- **Dwell time follows "Program unit" too**: `P1` in `G04` and in the cycles is **1 second** with 0 and 1 ms with 1 (C 48, 148). On a Fanuc `P` counts milliseconds. `G04 P500` is half a second there and more than eight minutes here. The check of the dwell time and any conversion must know this.
- Numbers inside macro expressions without a point count as whole numbers (C 206; AD 137).
- The parent's presets do not fit: the child needs its own three, one per column. In column 1 the feed is not the Fanuc value either (`F200` is 2 mm/min, not 200).

### 2.2 Settings that change what a program means

| User parameter | Effect | Page |
|---|---|---|
| Program unit, program feed rate unit | numbers without a point (§2.1) | C 17–18 |
| Machine unit system | inch or metric for the whole machine | AI 400 |
| Multiple M codes in one block | one or up to three. Factory value reads as 0, one **(verify, the row is garbled)** | C 276; CO 134 |
| Unregistered M code | unknown M code: alarm or not | C 280; AI 399 |
| Travel of X, Y or Z when the tool offset changes | 0: `G43 H…` alone moves Z. 1: the offset acts with the next Z move. Factory value 0 | C 109–110; CO 134 |
| Tool data control method | whether `H` and `D` take a number 0–99 or a tool type of up to 8 digits | C 112 |
| Automatic S / F command at tool change | the change sets `S` or `F` from the tool data, so a missing `S` or `F` is not always an error. Factory value 0 | C 187, 261, 265; CO 135 |
| Scaling unit | a factor of `G51` counts in 0.001 or 0.00001; factory value 0 | C 62–65; CO 136 |
| G73 / G83 / G77 relief | 0.5 / 0.5 / 1.0 mm from the factory | CO 134; AI 399 |
| Shift direction of `G76` and `G87` | 0 to 3 for +X, −X, +Y, −Y; factory value 0 | C 152; CO 134 |
| Tapping cycle return speed | normal or highest | C 151; CO 134 |
| Rotary axis with stroke | whether an absolute angle is taken as written or the short way round | C 70–71 |

---

## 3. Tools and compensation

### 3.1 The tool change

**`G100` and `M06` do the same thing** (C 269; B11 244). `G100` is Brother's own form, "non-stop ATC": it changes the tool, moves the other axes meanwhile and goes on to the working height, all in one block.

`G100 T… X… Y… Z… A… B… C… L… [G43 H…] [S… M03]` (C 181–186)

| Word | Meaning | Page |
|---|---|---|
| `T` | tool to load: 1–99 a tool, 101–149 a magazine pot, 901–930 a group of spare tools | C 181 |
| `X Y A B C` | positions reached **in rapid during the change** | C 181 |
| `Z` | position approached in rapid **after** the change | C 181 |
| `R` | ignored on C00. A00: height of the tool change (below) | C 181, 183 |
| `L` | number of the **next** tool: it is the active `T` after the block. A number, not a count and not a length | C 181 |
| `G43`/`G44`/`G143`/`G144` `H` | the new length offset, acts from the Z move on | C 182 |
| `G41`/`G42` `D` | cutter compensation may start in this block | C 182 |
| M codes | `M03` `M04` `M05` `M06` `M08` `M09` `M19` `M111` `M141` `M142` `M230` `M231` `M290`–`M294` `M303`–`M305` `M400`–`M409` `M432` `M435`–`M437` `M450` `M451` `M455` `M456` `M460`–`M469` `M480`–`M487` `M490`–`M495` `M497`–`M499` `M801`–`M899` `M900`–`M999` and the two-digit signals. Any other one is an alarm | C 185–186 |

- **Every word may be missing, `T` too**: then the `T` given last counts. Without any `T` before it, alarm SM4017 (C 182; CW 523; A00 the same, AS 611).
- The control takes Z to its zero point first, so the block needs no retract before it (C 181).
- The change cancels cutter, tool length and tool position offset and the active canned cycle (C 105–106, 109, 148, 182). It is one-shot: the motion mode is what it was before.
- An example in C 253 still writes `R` in a `G100` block, although C 181 says it is ignored. Old programs carry the word; keep it as written.

**How it looks in programs.** The C00 example (CE 442) writes `T1` in the block before, then `G100 G00 X… Y… M3 S…`, then `G43 H1 Z… T2`: the `T` **behind** the change is already the next tool. The A00 examples (AI 608–618) write `G100 X… Y… Z… T1 G43 H1 S… M3` and `T2` in the next block.

**What the child profile needs.**

- `G100` as a tool-change trigger beside `M06`. Without it a tool list of a Brother program is empty.
- The rule "T in the same block, else the last T before" fits. The parent's setting "T on the M6 line is the next tool" does not exist here and should go.
- `L` in the block is a preselection, like a `T` in a later block. "Tool list" must not count it as a change.
- A block with `G100` moves in X, Y and Z. A check "the tool moves before the length offset" must see `G43` in the same block.

**A00.** `M06`/`G100 T X Y Z R A B L`, the words by machine model: with a tool arm (TC-31A, 22A, 32A, 20A) `R` is the height for the change with the new length offset included; TC-S2A, R2A and S2B have no `R` (A 244–257; AD 154–155).

### 3.2 `T`, `H`, `D`

- A `T` alone turns the magazine (machines with a tool arm) or is only stored until the change (turret machines) (C 268; B08D 229; AD 148).
- `H` and `D`: 0–99, or 901–930 for a group (C 96, 108–109). With the other "tool data control method": a tool type number of up to 8 digits (C 112, 140–142).
- `G43 H…` works on Z in every plane (C 54, 108). Off with `G49`, `H0`, `M06`, `G100` (C 108–109).
- **`G49` or `H0` without a Z move can be an alarm** on C00 machines from 2015 on (SM4054, SM4055), when the offset change moves the axis (factory value) and the error check is on (CW 525). The check can be switched off, the manual says to do so for B00 behaviour. A template should not write a lone `G49` after an active offset; `G28`, `G30`, `G53` or the next `G100` first is safe (CW 525).
- `G41`/`G42` without `D` use the last `D`; a negative value swaps the side (C 96, 100). Wear is added from the tool list (C 82, 109).
- During `G41`/`G42` these are alarms, among others: `G28` `G30` `G31` `G60` (C 29, 60–62, 106). `G10`, `G52`, `G92`, `G210`, `#3000` and `#3006` interrupt the offset path (C 105).
- `G141`/`G142 D…` nose radius compensation of a turning tool, `G143`/`G144 H…` tool position offset in X, Y and Z: C00 with turning only (C 112, 140–142; "Turning function" alarm SM4050, CW 525).

---

## 4. Coordinate systems

| Code | Brother | Compared with the parent | Page |
|---|---|---|---|
| `G54`–`G59` | work offsets 1–6 | same | C 54–55 |
| `G54.1 P1`–`P48` | extra offsets; no `P` = `P1`. **`G54 P…` is the same code** | `G54` can carry a `P` | C 55 |
| `G54.2 P1`–`P8`, `P0` off | rotary fixture offset: the work zero follows the rotary axis. Option, C00 from 2015 on | new | CV 569–574; CW 525–526 |
| `G52` | shift per axis, all work offsets. Off with `G52` 0, `G92`, `M02`/`M30`, reset. Alarm under rotation, scaling or mirroring | same | C 57–58 |
| `G53` | one block, machine coordinates; ignored under `G91` | same | C 54 |
| `G92 X… Y… Z…` | the current position gets these values. `G92 S… Q…` limits the spindle speed, highest and lowest, for `G96` | `Q` is new | C 55–57, 264 |
| `G17` `G18` `G19` | plane. Canned cycles, measuring and hole patterns need `G17` (alarm SM4026) | same | C 54; CW 523 |
| `G22 X Y Z I J K`, `G23` | programmed travel limit | same | C 59 |
| `G28`, `G29`, `G30 P2`–`P6` | reference points; no `P` = 2nd. Not under scaling, mirroring, rotation | `P5`, `P6` are new | C 60–61 |

### 4.1 Mirror, scaling, rotation

| Function | On | Off | Page |
|---|---|---|---|
| Mirror | `G51.1 X… Y… Z…`: axis position of the mirror line; a second `G51.1` **adds** axes | `G50.1` **with an axis word cancels only that axis**; the value does not matter | C 65–68 |
| Scaling | `G51 X Y Z P…` or `I J K` per axis. A factor is a whole number, ±1 to ±999999, in 0.001 or 0.00001. No centre = the current position | `G50`, alone in its block. Also `M02`, `M30`, reset | C 62–65 |
| Rotation | `G68 X… Y… R…` in the active plane, `R` −360 to 360, mandatory. The centre is absolute; none = current position. With `G91` the angle is added | `G69` | C 68–69 |
| Rotation from a measurement | `G168 X… Y… Q…` with the measured angle of storage `Q` 1–4 | `G69` | C 69–70 |

- **Order:** mirror, then scaling, then rotation; cancel in the reverse order. Anything else is an alarm (C 65, 68, 69).
- `G50` and `G51` in a block with any other G code are an alarm (C 74–75). A start-up line `G17 G40 G49 G50 G80` is wrong here.
- Under mirroring no spiral (C 41–42) and no cycle when Z is mirrored (C 72).

### 4.2 Tilted plane and tool centre point

**There are none in the readable manuals.** `G68.2`, `G68.3`, `G53.1`, `G43.4` and `G43.5` are not in the lists (C 24–28; CG 1–4; BG 1–4) and a search of all Brother documents finds none. Five-axis work is positioning, with `G54.2` as the only help. For machines from 2015 on the programming manual is missing (§1).

### 4.3 `G10`

| Form | Writes | Page |
|---|---|---|
| `G10 L2 P0`–`P6 X… Y… Z… A… B… C…` | work offsets, `P0` external | C 50; CD 50 |
| `G10 L20 P1`–`P48 X… …` | extra work offsets | CD 52 |
| `G10 L10 P1`–`P99 R…` | tool length | C 50 |
| `G10 L11 P… R…` | length wear | C 51 |
| `G10 L… P… R…` | cutter compensation and cutter wear: the two forms exist, **their `L` numbers cannot be read** in C and CD **(verify; Fanuc has `L12` and `L13`)** | C 50–51; CD 50–51 |
| `G10 L90 P1`–`P99 X Y Z R T` | all offsets of one tool; `T` is the edge direction 0–9 | C 51; CD 51 |
| `G10 L… P1`–`P99 X Y Z R` | wear of one tool. C 52 prints `L20` with the words of the wear form, CD 52 leaves the line empty: a misprint, the number is unknown **(verify)** | C 52; CD 52 |
| `G10 L99 P1`–`P6 X Y Z Q1`–`Q4` | work offset from a measured value; `L98 P1`–`P48` for the extra offsets | C 52–53; B08D 203–204 |
| `G10 L97 P… Q R W V F S U J` | tool list of the control: `Q` counting method 1–4, `R` life, `W` warning, `V` first or end life, `F` feed per minute, `S` speed, `U` highest speed, `J` 0–3 washing and coolant through the tool | C 53 |

`G90` replaces the value, `G91` adds to it (C 50–52). There is no `G11`, so the profile switches off the data entry it would inherit from the Fanuc mill (`syntax.blockNumber.dataEntry` is `null`).

`P`, `L`, `Q` (`L97`, `L98`, `L99`), `T` and `J` are numbers here, `R` in `L97` is a life. None of them may be scaled, shifted or converted to inch. The example in CE 442 writes tool data with `L2 P1 R200`; that contradicts C 50 and is taken as a misprint.

---

## 5. G codes

"M" = modal, "1" = one block only. `*` = active at power-on. Pages of C unless another source is named. "Parent" = the shipped Fanuc mill entry: **same**, **differs**, **new**.

### 5.1 The list of CNC-C00

Sources of the list: C 24–28, CG 1–4, CD 24–27. Group numbers are printed only in CD, and there not for all.

| Code | Kind | Words | Function | Parent | Page |
|---|---|---|---|---|---|
| `G0` * | M | `X Y Z A B C` | Rapid | same | 28 |
| `G1` | M | `X Y Z A B C F`, `,C` `,R` | Line; up to 3 linear axes and one more | same | 30–33 |
| `G2` `G3` | M | `X Y Z I J K R F`, `,C` `,R`; spiral and cone: `Q L` | Arc, helix. A full circle needs `I J K`; `R` with `I J K` is an alarm. **`L` = number of turns, `Q` = change of radius per turn**; the third centre letter = height per turn | differs | 34, 37–45 |
| `G4` | 1 | `P` or `X` | Dwell. Unit of `P`: §2.1 | differs | 48 |
| `G9` | 1 | | Exact stop | same | 49 |
| `G10` | 1 | §4.3 | Write offsets | differs | 50–53 |
| `G12` `G13` | 1 | `I D F` | Full circle inside, clockwise / counter-clockwise: `I` radius, `D` offset number, mandatory. The centre is the current position | new | 47–48 |
| `G17` * `G18` `G19` | M | | Plane | same | 54 |
| `G22` * `G23` | M | `X Y Z I J K` | Travel limit on / off | same | 59 |
| `G28` | 1 | axes | To the reference point | same | 60 |
| `G29` | 1 | axes | Back from it | same | 60 |
| `G30` | 1 | axes, `P2`–`P6` | To reference point 2 to 6 | differs | 60–61 |
| `G31` | 1 | `X Y Z F`, `P90` | Skip move, no alarm without a signal. `P90` with one axis: continuous skip | differs | 61–62 |
| `G36` | 1 | `X Y I J K P` | Holes on a circle (§7.4) | new | 189 |
| `G37` | 1 | `X Y I J K` | Holes on a line at an angle | new | 189 |
| `G38` | 1 | `X Y I J K` | Holes on a line, steps in X and Y | new | 190 |
| `G39` | 1 | `X Y I J K P Q` | Hole grid | new | 191 |
| `G40` * | M | | Compensation off | same | 82 |
| `G41` `G42` | M | `D` | Cutter compensation left / right | same | 82–106 |
| `G43` `G44` | M | `H Z` | Tool length offset + / − | same | 108–110 |
| `G49` * | M | `Z` | Length and position offset off; see §3.2 for the alarm | differs | 109; CW 525 |
| `G50` * `G51` | M | `X Y Z P I J K` | Scaling off / on; alone in the block | same | 62–65 |
| `G50.1` * `G51.1` | M | `X Y Z` | Mirror off / on per axis | same | 65–68 |
| `G52` | 1 | axes | Local shift; the shift itself stays | same | 57–58 |
| `G53` | 1 | axes | Machine coordinates | same | 54 |
| `G54` * | M | `P1`–`P48` | Work offset 1; with `P` an extra offset | differs | 54–55 |
| `G55` `G56` `G57` `G58` `G59` | M | | Work offsets 2–6 | same | 54–55 |
| `G54.1` | M | `P1`–`P48` | Extra work offsets | same | 55 |
| `G60` | 1 | axes | Rapid from one direction; alarm in compensation | new | 29 |
| `G61` / `G64` * | M | | Exact stop mode / cutting mode | same | 49 |
| `G65` | 1 | `P L` + arguments | Macro call | same | 212 |
| `G66` / `G67` * | M | `P L` + arguments | Macro call after every move / off | same | 212–213 |
| `G68` / `G69` * | M | `X Y Z R` | Rotation in the plane / off. No 3D form | `G68` differs, `G69` same | 68–69 |
| `G73` | M | §7.2 | Drill, chip breaking | differs | 150 |
| `G74` | M | §7.3 | Tap left | differs | 151 |
| `G76` | M | §7.2 | Fine boring | differs | 152 |
| `G77` / `G78` | M | §7.3 | Synchronized tapping right / left | new | 153–156 |
| `G80` * | M | | Cycle off | same | 148 |
| `G81` `G82` `G83` | M | §7.2 | Drill, drill, deep hole | differs | 156–157 |
| `G84` | M | §7.3 | Tap right | differs | 158 |
| `G85` `G86` `G87` `G89` | M | §7.2 | Boring | differs | 159–162 |
| `G90` * `G91` | M | | Absolute / incremental | same | 28 |
| `G92` | 1 | axes; `S Q` | Set position; speed limits | differs | 55–57, 264 |
| `G94` * `G95` | M | | Feed per minute / per revolution. **Changing between them clears `F`**; `G95` with a standing spindle is an alarm | differs | 260 |
| `G96` | M | `S P` | Constant cutting speed. **`P` is mandatory: 1, 2, 3 = axis X, Y, Z.** Needs a `G92 S` before it (SM4052) | differs | 264; CW 525 |
| `G97` | M | `S` | Off, speed in rpm. Active at power-on by the sense of the text, no star printed **(verify)** | same | 264 |
| `G98` * `G99` | M | | Return to the start height / to R | same | 147 |
| `G100` | 1 | §3.1 | **Tool change** | new | 181–186 |
| `G102` `G103` | M | `X Z I K R F` | Arc in XZ, clockwise / counter-clockwise **seen from +Y**, in any plane setting. Alarm in compensation or rotation | new | 35–36 |
| `G202` `G203` | M | `Y Z J K R F` | Arc in YZ, the same way | new | 35–36 |
| `G120`–`G129` | 1 | §8.3 | Measuring with a probe | new | 229–248 |
| `G131` / `G132` | 1 | `X Y Z F` | Skip move: without a signal alarm / no alarm | new | 61–62 |
| `G133` / `G134` | 1 | `Z`, `I` or `J`, `S` | Z move locked to the spindle, clockwise / counter-clockwise: `I` pitch, `J` threads per unit | new | 72 |
| `G141` `G142` | M | `D` | Nose radius compensation, turning tool | new | 112 |
| `G143` `G144` | M | `H` | Tool position offset + / − in X, Y, Z. CD 26 prints one of them as `G142` | new | 140–142 |
| `G168` | M | `X Y Q` | Rotation by a measured angle | new | 69–70 |
| `G173` `G183` | 1 | §7.2 | As `G73`, `G83`, **without the retract at the end** | new | 177–180 |
| `G177` `G178` | M | §7.3 | Thread with a drill-and-tap tool | new | 162–163 |
| `G181` `G182` | M | §7.2 | Drill through two walls | new | 163–164 |
| `G185` `G189` | M | §7.2 | Bore through two walls | new | 165 |
| `G186` | M | §7.2 | Bore through two walls, spindle stop | new | 166 |
| `G210` | 1 | `L31 P1`–`P8 I J K W Q X R` | Values of the accuracy mode; `I J K Q` are percent | new | 73 |
| `G277` `G278` | M | §7.3 | Deep-hole tapping right / left | new | 167–169 |

### 5.2 Fanuc entries that are not on this control (the `remove` list)

**What the control does: an alarm, not silence.** An unknown G code stops with "Specified G code cannot be used" (SM4001, CW 521). A letter that the control does not know is alarm SM4004 (CW 522). For A00 and B00 the row could not be read **(verify)**.

| Not on the control | What a user writes instead |
|---|---|
| `G20` `G21` | nothing: a machine parameter (§2). **These two stand at the start of most Fanuc programs and stop a Brother** |
| `G15` `G16` | hole patterns `G36`–`G39`, or macro arithmetic |
| `G11` | nothing, `G10` is one block |
| `G5` `G5.1` `G5.4` `G8` `G6.2` | `M260`–`M267`, `M280`–`M287` (§6) |
| `G7.1` `G12.1` `G13.1` | nothing. Their aliases `G107` `G112` `G113` go with them |
| `G4.1` | `M159` stops reading ahead (C 272) |
| `G25` `G26` | — |
| `G28.2` `G30.1` `G30.2` | — |
| `G32` `G34` | — |
| `G41.2` `G41.3` `G41.4` `G41.5` `G41.6` `G42.2` `G42.4` `G42.5` `G42.6` | — |
| `G43.1` `G43.4` `G43.5` | — (§4.2) |
| `G53.1` `G53.2` `G53.6` `G68.2` `G68.3` `G68.4` `G69.1` `G54.4` | `G54.2` on machines that have it |
| `G62` `G63` | corner slow-down is a set of user parameters (CO 134); A00 has `M232`/`M233` (A 258) |
| `G66.1` | `G66` |
| `G84.2` `G84.3` | `G77`, `G78` |
| `G88` | — |
| `G92.1` | — |
| `G93` | — : **a five-axis program with inverse-time feed does not run** |

`G33` is not in the C00 list, but on the M140X1 with the lathe option (§5.3): keep the entry, with that note.

M codes to remove: `M7`, `M29`, `M198` (§6).

### 5.3 Codes outside that list

| Code | Words | Function | Where |
|---|---|---|---|
| `G54.2` | `P0`–`P8` | Rotary fixture offset (§4) | option, C00 machines from 2015 on; CV 569–574, CW 525–526 |
| `G33` | `X Y Z F Q` | Thread cutting: `F` lead, `Q` start angle | M140X1 with the lathe option; CT 1–2 |
| `G321` `G322` `G323` | | Infeed direction X, Y, Z for the thread cycles; modal | CT 13 |
| `G392` | `X Y Z R F Q` | Thread cycle, one pass; `R` taper | CT 3–5, 12 |
| `G376` | `X Y Z R P Q F D E I J K` and a start angle | Thread cycle, all passes: `P` thread height, `Q` first cut, `D` angle, `E` run-out as a multiple of the lead, `I` **number** of finishing passes, `J` smallest cut, `K` finishing allowance. The letter of the start angle reads as `L` **(verify)** | CT 6–9 |

Thread cycles need more room than this note gives; ship them as entries without templates, or leave them out of the first version.

### 5.4 One-shot codes and what is in force after them

- A one-shot code leaves the motion mode alone. After `G4`, `G28`, `G53`, `G60`, `G100`, a hole pattern or a skip move the last of `G0 G1 G2 G3 G102 G103 G202 G203` counts, also when the one-shot itself ran in rapid (C 24–28, 75).
- A one-shot and a motion code in one block: the one-shot runs, **the motion code is stored for the next block** (C 72, 75). So `G100 G00 X… Y…` (CE 442) leaves `G00` active and `G100 G01 …` leaves `G01`.
- A canned cycle and a motion code in one block: `G00 G81 …` drills and only stores `G00`; `G81 G00 …` moves in rapid and cancels the cycle: the last one wins (C 72, 74, 176).
- `G80` belongs to the cycles, not to the motion codes. After it the last motion code counts, as on Fanuc (C 201: two separate modal groups).
- `G173`, `G183`, `G133`, `G134`: one block; the next hole needs the code again (C 72, 177–180).

---

## 6. M codes

At most three digits. One M code per block, or up to three by a user parameter; an M code that needs a block of its own then still needs it (C 276; C3 287). The groups that belong together ("on" / "off") are in one row. Modal unless "1".

| Code | Function | Parent | Page |
|---|---|---|---|
| `M0` `M1` | Stop, optional stop. `M0` stops spindle and coolant. 1, alone | same | C 278 |
| `M2` `M30` | Program end. 1, alone, no G code either | same | C 278 |
| `M3` `M4` `M5` * | Spindle right, left, off | same | C 266 |
| `M6` | Tool change, the same as `G100` (§3.1). 1 | differs | C 269 |
| `M8` `M9` * | Coolant on, off | same | C 272 |
| `M19` | Spindle to an angle, `R` −360 to 360 | differs: `R` | C 266; B11 244; A 244 |
| `M96` `M97` * | Interrupt macro `P…` on, off; alone. Option, C00 only | same | C 220–222; CW 521 |
| `M98` | Subprogram (§8.2); alone | differs: `H` | C 252 |
| `M99` | End of a subprogram, `P` = block to return to; alone | same | C 251–254 |
| `M111` | Spindle to 180° from the `M19` position | new | C 266 |
| `M120` `M121` | Check the touch signal: alarm when off, when on. 1. Not in a cycle block | new | C 272, 176 |
| `M141` * `M142` | Work with the milling spindle, the turning spindle. `M142` ends a cycle | new | C 272, 148 |
| `M159` | Do not read ahead. 1, alone | new | C 272 |
| `M200` `M201` `M203` | Tool breakage check: with return move, without, `M203` alone. 1. The first two not in a cycle block | new | C 272, 176 |
| `M211`–`M214` / `M221`–`M224` * | Workpiece counters 1–4 on / off | new | C 272–273 |
| `M230` * `M231` | Count tool life on / off | new | C 273, 269 |
| `M238` `M239` | Start / end of a signal recording. 1, alone | new | C 273 |
| `M241`–`M249` `M250` `M251` `M252` * | Acceleration for tapping | new | C 273, 281 |
| `M260`–`M267` | **High-accuracy mode A, levels 1–8** | new | C 273, 286–290 |
| `M280`–`M287` | **High-accuracy mode B, levels 1–8** | new | C 273, 302–304 |
| `M269` * `M289` | High-accuracy mode off (either code, both modes) | new | C 273 |
| `M270` * `M271`–`M279` | Distance for the "in position" check | new | C 273 |
| `M290` * `M291`–`M293` | Speed of Z at the tool change | new | C 273 |
| `M294` `M295` | Check of the tool washing. 1 | new | C 273 |
| `M303` `M304` `M305` * | Turning spindle right, left, off | new | C 273 |
| `M320` `M321` | Check that the probe is on / off. 1 | new | C 273 |
| `M350`–`M353` `M355` | Heat compensation of X, Y, Z, all / off. 1, alone. CE 442 uses `M352` in a program | new | C 273; CE 441 |
| `M360`–`M369` | The same for ball screws and spindle. 1, alone | new | C 274 |
| `M400` `M401` * | Chip shower on, off | new | C 274 |
| `M402`–`M409` | Four more signals, on / off in pairs | new | C 274, 279 |
| `M410` `M411` | Turn the pallet: 2 outside, 1 outside. 1 | new | C 274 |
| `M418` `M419` * | Fixture shower on, off | new | C 274 |
| `M430` `M431` * | Pallet table axis free / clamped | new | C 274 |
| `M432` `M434` `M435` * `M436` `M437` `M438` `M439` | Speed of tool arm and magazine, shutters. `M434`, `M438`, `M439` alone | new | C 274 |
| `M440` `M441` * / `M442` `M443` * / `M444` `M445` * | B / A / C axis free, clamped | new | C 274 |
| `M448` `M449` | Tool arm shutter open, closed. 1, alone | new | C 274 |
| `M450` `M451` `M455` `M456` | Short signals: wait / do not wait for the answer. 1 | new | C 274 |
| `M460`–`M469` | Wait for five input signals, on / off in pairs. 1 | new | C 274 |
| `M479` | Blow-off cycle for liquid. 1, alone | new | C 274 |
| `M480`–`M487` | Four signals, on / off in pairs | new | C 275, 279 |
| `M490`–`M494` / `M495` * | **Coolant through the spindle on (five pressures or types) / off** | new | C 275 |
| `M496` `M497` `M498` `M499` | Back washing, tool washing off, spindle blow on / off. `M497` is "off", for the next tool change only: C 275, C3 286 and three papers of the machines say it; C 185 prints "on", a misprint (settled 2026-12-28, 5h-06). `M498` and `M499` alone, although C 185 allows them with `G100` | new | C 275, 185 |
| `M501`–`M599` | Bring the pot with tool 1–99 to the loading place. Alone | new | C 275 |
| `M800`–`M899` `M900`–`M999` | Signals for the machine builder's PLC. 1 | new | C 275 |
| other two-digit numbers | sent out as a number. `M7`, `M10`, `M11` and so on have **no fixed meaning** | – | C 279 |

- `M7`: not in the list, so mist or air is whatever the builder wired. Remove the parent's entry.
- `M29`: not in the C00 list. The control keeps the number for itself (C 279), B00 ignores it (B11 241; B08D 230). The tapping cycles need no `M29`; a template with it is wrong here.
- `M198`: not in the list; a missing M code is alarm or not by user parameter (C 280).
- The high-accuracy modes: not with `M96` active; no `G31`, `G120`–`G129`, `G131`, `G132` while they are on (C 286–290, 302–304). On B00 the start needs `G64`, `G67`, `G80` (B09 207).
- `M141` to `M142` and back, `M06`, `G100` change more than one mode at once (cycle off, compensation off).

**B00** (B11 241–250; BS 3–6; B08D 230–231): no `M96` `M97` `M141` `M142` `M159` `M238` `M239` `M280`–`M289` `M303`–`M305` `M360`–`M369` `M444` `M445` `M479` `M498` `M499`; accuracy mode up to level 3 or 6 by year.
**A00** (A 241–260; AD 149–171): accuracy mode `M234` on, `M235` off; corner slow-down `M232` on, `M233` off; heat compensation `M206` `M207` `M322` `M332` `M352`; also `M340`–`M342`, `M471`–`M475` in a list without explanation (AI 275).

---

## 7. Canned cycles

### 7.1 Common rules

- **`K` is the repeat count**, 0–9999, only in its own block, default 1. `K0` stores the data and drills nothing, X and Y still move (C 149). `L` is **not** a repeat count in a cycle: it is a feed (drilling) or a speed (tapping).
- The cycle repeats at every following block with one of `X Y Z R A B C` (C 147–148).
- `R` and `Z` under `G91`: `R` from the start height, `Z` from `R` (C 148).
- `P` is a dwell time, unit as in `G04` (§2.1). `Q` has no sign (C 150, 152).
- Ends with `G80`, any of `G0`–`G3`, `G100`, `M06`, `M141` to `M142` (C 148, 176). `G17` only.
- An M code in the cycle block acts once, at the first position (C 176).
- **`E`, `L`, `U`, `V`, `W` are cycle data here, not axes**, and `E` is an address the parent does not have. The parent lists `U V W` among the axis letters.
- `W V` instead of `Q`: pecks that get smaller. `W` is the first depth, `V` the smallest one; the steps in between come from a fixed table in the control (C 169–175; AD 129–130). `W` wins over `Q`; without `V` the limit is 0.001 mm; without `Q` and `W` the hole is drilled in one go, no alarm (C 175). C 169–171 describes `W V` for `G73`, `G83`, `G77`, `G78`, `G277`, `G278`, `G173`, `G183`.

### 7.2 Drilling and boring

| Cycle | Words | What is special | Page |
|---|---|---|---|
| `G73` | `X Y Z R P F K` + `Q` or `W V` | `Q` peck depth | C 150, 169 |
| `G83` | the same | full retract | C 157, 170 |
| `G81` `G82` | `X Y Z R P F K W V E L` | Slower at both ends: **`W` distance from R driven with feed `E`, `V` distance to the bottom driven with feed `L`**. `W V` are always incremental. The two cycles have the same words | C 156 |
| `G76` | `X Y Z R Q V P F S K` | `Q` shift, `V` spindle **angle** (0 when missing) | C 152 |
| `G85` `G89` | `X Y Z R P F E K` | `E` = feed on the way back | C 159 |
| `G86` | `X Y Z R P Q F S K W V E L` | `Q` = spindle **angle** at the bottom, not a depth; without `Q` the spindle just stops. `W V E L` as `G81` | C 160 |
| `G87` | `X Y Z R Q P V F S K` | Back boring: `Q` shift, `V` angle; no `G99` | C 161–162 |
| `G181` `G182` | `X Y Z R I J W V E L P F K` | Two walls: rapid from `I` to `J`. With `G90` positions, with `G91` `I` from R and `J` from `I`. `W V E L` as `G81` | C 163–164 |
| `G185` `G189` | `X Y Z R I J P F E K` | Two walls: `F` down, `E` back. CD 165 names `E` and `L` as feeds instead; AD 127 confirms `F` and `E` | C 165 |
| `G186` | `X Y Z R I J P W V Q F E L S K` | Two walls, spindle stop with angle `Q` | C 166 |
| `G173` `G183` | `X Y Z R F` + `Q` or `W V` | One-shot, the tool **stays at the bottom**. `K` is ignored in `G183` | C 177–180 |

Words that are **not lengths**: `P` (time), `K` (count), `S` (speed), `V` in `G76`/`G87` and `Q` in `G86`/`G186` (angles), `E` and `L` in drilling cycles (feeds). A feed-scaling command has to scale `E` and `L` together with `F` in `G81`, `G82`, `G86`, `G181`, `G182`, `G186`, and `E` in `G85`, `G89`, `G185`, `G189`. An inch conversion treats them as feeds.

### 7.3 Tapping

| Cycle | Words | Pitch | Page |
|---|---|---|---|
| `G84` / `G74` right / left | `X Y Z R P F S K` | `G94`: `F` divided by `S`. `G95`: `F` is the pitch | C 158, 151 |
| `G77` / `G78` right / left | `X Y Z R S K`, `I` **or** `J`, `Q` or `W V`, `L` | **`I` = pitch in length, `J` = threads per unit of length**; with both, `I` counts. No `F`. `L` = spindle speed on the way back | C 153–156, 171–172 |
| `G177` / `G178` right / left | `X Y Z R S Q E K`, `I` or `J`, `L` | Drill-tap tool: `Q` = distance from R where the thread starts, `E` = drilling feed before it | C 162–163 |
| `G277` / `G278` right / left | `X Y Z R S K`, `I` or `J`, `Q` or `W V`, `L` | as `G77`, for deep holes | C 167–169, 173 |

- All of them start the spindle themselves and lock it to Z; `M29` is not used.
- Scaling `F` alone is wrong in `G84`/`G74`; in `G77`, `G78`, `G177`, `G178`, `G277`, `G278` there is no `F` to scale and `I` must not be scaled as a feed. `J` counts threads: a scale or shift never changes it, and an inch conversion turns it the opposite way to `I`.
- `L` stays active for the following positions of the cycle (C 153–156).

### 7.4 Hole patterns

One-shot. They work like a macro of positions: first a cycle with `K0`, then the pattern block drills it. Alarm in arc mode (C 188–192; CW 523).

| Code | Words | Page |
|---|---|---|
| `G36` circle | `X Y` centre, `I` radius, `J` start angle, `K` **number** of holes (to 999), `P` **divisions** of the full circle, all four needed | C 188–189 |
| `G37` line | `X Y` first point, `I` spacing, `J` angle, `K` **number** of holes, first one included, 1 when missing | C 189 |
| `G38` line | `X Y` first point, `I` step in X, `J` step in Y, `K` number, 1 when missing | C 190 |
| `G39` grid | `X Y` first point, `I` step in X, `J` step in Y, `K` number along X, `P` number along Y, `Q` angle, all five needed | C 188, 191 |

`J` is an angle in `G36`/`G37` and a length in `G38`/`G39`. `K` here is a number of holes, not a repeat of the cycle.

---

## 8. Other functions

### 8.1 Macros

| Topic | Brother | Page |
|---|---|---|
| Variables | `#0` empty; `#1`–`#33` local, `#100`–`#199`, `#500`–`#999` | C 196–197 |
| Expressions | `#1=#2+3`, in brackets `[…]` behind an address: `X[#1+10]`. Brackets 5 deep | C 205–206 |
| Operators | `+ - * / AND OR XOR` | C 205 |
| Functions | `SIN COS TAN ATAN SQRT ABS BIN BCD ROUND FIX FUP`. **Not described:** `MOD ASIN ACOS LN EXP POW ADP` and the short forms `ATN SQR RND` | C 205; BX 12; AD 137 |
| Comparison | `EQ NE GT LT GE LE` in brackets | C 207 |
| `GOTO n` | block 1–99999 in the same program, also an expression. Searched to the end, then from the start | C 207 |
| `IF […] GOTO n` | yes. **`IF […] THEN` is not described**; one A00 paper prints `IF[…] #5 = 30` without `THEN` as an example (AD 135) **(verify)** | C 207 |
| `WHILE […] DO m … END m` | `m` 1–4 (Fanuc 1–3); without `WHILE` endless | C 208–210; AD 138 |
| `G65 P… L… arguments` | `L` repeats, to 9999. Argument letters: all but `G L N O P`; `E` is `#8`, `H` `#11`, `M` `#13`; `I J K` also in sets | C 212–214 |
| `G66 P… L… …` / `G67` | after every move | C 212–213 |
| Output | `POPEN`, `PCLOS`, `DPRNT[…]`, `BPRNT[…]` | C 216–219 |
| `P` as a variable in a call | every program that may be called has to stand in `M98P…` lines after `M30`, as long as the loaded programs stay below 2 MB | C 213, 253 |
| Own G and M codes | on C00 machines from 2015 on a G or M number can be set up to call a program (alarms SM4059–SM4065) | CW 526; CV 206, 428 |

The last row means what it means on Fanuc: a bare unknown number proves nothing, and "unknown code" may only be a hint.

### 8.2 Subprograms and jumps in the file

`M98 P… H… L…` (C 252, 255; B09 215–216; B08D 218)

| Word | Meaning |
|---|---|
| `P` | program number. Missing = the same program |
| `H` | **block number `N…` to start at**, in program `P`, or in the same file without `P` |
| `L` | repeat count, to 9999 |

- **A local subprogram is `M98 H100`**; it stands behind `M30` and ends with `M99` (C 256). `P` with the number of the running program is an alarm: leave it out. Neither `P` nor `H` is an alarm (C 255). The control looks for `H` from the start of the file and takes the first block with that number (C 255–256).
- No other G or M code in the block; axis words in it are ignored (C 252–253). Nesting 8 deep (C 215, 250). `H` and `L` do not work when the control runs from a memory card or in its mode for very large programs (C 253, 255).
- The packed count of Fanuc (`M98 P0052000`) is not described: write `L`.
- `M99 P…`: back to block `P` of the **caller**, only when the call had no repeat count (C 253; SM4018, CW 523). In the **main** program `M99 P…` jumps to block `P` of the main program, `M99` alone starts it again (C 251–254).
- `M96 P…` names a program, not a block (C 220).

For the profile: the parent's local address for `M98` is `Q`; here it is `H`. Renumbering must follow `H` in `M98` without `P`, `GOTO`, and `M99 P`, but not the `H` of `G43`. With `P` and `H` together `H` points into another program: do not touch it, and say so.

### 8.3 Skip moves and measuring

- `G31` (no alarm), `G131` (alarm without a signal), `G132` (no alarm): one-shot, feed `F`, the position is in `#5061`–`#5068` (C 61–62).
- `G120`–`G129` are measuring cycles, one-shot, not in arc mode and not with the turning spindle (C 229–248, 232, 235):

| Code | Measures | Words |
|---|---|---|
| `G121` / `G129` | corner outside / inside | `X Y I J K L D Z R Q`: `X Y` expected corner, `I K` offsets in X and `J L` offsets in Y of the touch points; `K` or `L` adds the angle |
| `G122` / `G123` | groove / web | `X Y D Z R Q`, `I` or `J` width |
| `G124` / `G125` | hole / boss, 3 points | `X Y I D Z R Q`, `I` diameter |
| `G126` / `G127` | hole / boss, 4 points | the same |
| `G128` | height in Z | `X Y Z Q` |
| `G120` | goes to a point relative to the measured one | `X Y Z Q` |

`D` is an offset number and leaves the active `D` alone, `Q` is the storage 1–4 for the result (default 1), `R` the return height. `Q`, `D` are numbers, not lengths.

### 8.4 Comments that the control reads

| Form | The text is | Page |
|---|---|---|
| `#3000=n(TEXT)` | the alarm text, 20 characters, alarm 9000 + n | BX 7; C 105 |
| `#6000=n(TEXT)` | the same. C 199 and CD 199 print this number, C 105 and BX 7 print `#3000`. **Keep both** | C 199; CD 199 |
| `#3006=(TEXT)` | a message; the program stops | C 199; BX 7 |

Remove Comments must leave these alone; the parent's rule covers `#3000` and `#3006`, `#6000` has to be added. No code of this control takes its text from parentheses in any other way (nothing like the engraving text of a Haas `G47`).

### 8.5 High-accuracy modes

`M260`–`M267` and `M280`–`M287` take the place of Fanuc's `G05.1 Q1`. Seven values of mode A can be changed in the program with `G210 L31 P1`–`P8`; they fall back at `M30` (C 73).

---

## 9. Detection markers

Decision 1 of [more-dialects.md](../more-dialects.md): a child of Fanuc is chosen by itself only on something that only its control writes. The rules of the child repeat the Fanuc rules, take a lower priority and add the markers.

**What was counted.** 132 files: the `nc` and `templates` folders under `tests/fixtures/` and `src/lib/data/samples/`, comments removed. None is a Brother program, so every hit is a false one. A G code that is not in Fanuc's list stops a Fanuc with alarm PS0010 (0i-F p. 58–59), but a builder can give any number to a macro, so only a number **with its own words** counts (§9.1 of [syntax-mazak.md](syntax-mazak.md) and [syntax-haas.md](syntax-haas.md)).

### 9.1 Decisive alone

| Marker | Hits | Why nobody else writes it |
|---|---|---|
| `G100` **with `T` and a number** in the block | 0 | Not in the Fanuc mill list (0i-F p. 60–62). Fanuc lathe: B axis, alone. Haas: mirror off, only `X` `Y` (`G100 X0`). Okuma: end of a user macro, alone. Mazak: not in the list |
| `G100` **with `G43` or `G143` and `H`** in the block | 0 | the same, for posts that write `T` in the block before |
| `G77` or `G78` **with `R`, `S`, and `I` or `J`** | 0 (bare: 7, Fanuc lathe and Okuma) | Fanuc mill `G77` is a grinding cycle with `I J K R F P L` and **no `S`** (0i-D B-64304EN-2 p. 99); lathe threading and turning have `F` and no `S`; Haas `G77` is back boring with `Q F`; Okuma tapping has `F`. `S` has to be in the pattern |
| `G177` or `G178` **with `R`, `Q`, `E`, and `I` or `J`** | 0 | Okuma: switch without words, or a tapping cycle without `R`+`E` |
| `G277` or `G278` **with `R`, `S`, and `I` or `J`** | 0 | Mazak's `G270`–`G276`, `G283`–`G289` leave this pair out; no other list has it |
| `G168` **with `Q1`–`Q4`** | 0 | Okuma `G168` is a switch without words |
| `G210 L31 P…` | 0 | in no other list |

`G100` with `T` is the one a CAM program will contain at every tool change. The two `G100` rows find the printed A00 examples. They miss one printed form of C00: `T1` in the block before, `G100 G00 X… Y… M3 S…`, `G43` in the block after (CE 442). See §9.2.

Suggested patterns, for one block without its comments. They find the words before and behind the code, were run on the same files (no hit) and on short made-up blocks of each marker:

- `^(?=.*(?<![A-Z#\[])T\d).*(?<![A-Z#\[])G100(?![\d.])`
- `^(?=.*(?<![A-Z#\[])G1?4[34](?![\d.]))(?=.*(?<![A-Z#\[])H\d).*(?<![A-Z#\[])G100(?![\d.])`
- `^(?=.*(?<![A-Z#\[])R)(?=.*(?<![A-Z#\[])S)(?=.*(?<![A-Z#\[])[IJ]).*(?<![A-Z#\[])G2?7[78](?![\d.])`
- `^(?=.*(?<![A-Z#\[])R)(?=.*(?<![A-Z#\[])Q)(?=.*(?<![A-Z#\[])E)(?=.*(?<![A-Z#\[])[IJ]).*(?<![A-Z#\[])G17[78](?![\d.])`
- `^(?=.*(?<![A-Z#\[])Q[1-4](?![\d.])).*(?<![A-Z#\[])G168(?![\d.])`
- `^(?=.*(?<![A-Z#\[])L31(?!\d)).*(?<![A-Z#\[])G210(?![\d.])`

Detection tests its rules line by line, upper and lower case alike (`src/lib/core/profiles/detect.ts`), so `^` works as written. It sees the line with its comments: the shipped patterns step over them inside the pattern (see the first rules in `mazak.json`), and these must be written the same way, with a limit on how far a look-ahead reads.

### 9.2 Only together

At least two different ones in a program.

| Marker | Hits | Doubt |
|---|---|---|
| `G100` with `S` and `M3`/`M4` | 0 | **not enough on its own:** on some lathes of another builder (Nakamura-Tome) `G100 S.. M3` is a spindle macro; an Okuma lathe block may carry `S` and `M3` with any code. The profile's marker asks for `G0`/`G1`, `X` and `Y` as well |
| `G173` / `G183` with `R` and `Q` or `W V` | 0 | Okuma lathe `G183` is a deep-hole cycle with `D L` |
| `G181` `G182` `G185` `G186` `G189` with `R`, `I`, `J` | 0 (any of `G181`–`G189` bare: 9, Okuma) | driven-tool cycles of the Okuma lathe |
| `G102` `G103` with `I K` or `X Z R`; `G202` `G203` with `J K` or `Y Z R` | `G102`/`G103`: 12, Okuma lathe / `G202`/`G203`: 0 | Okuma contour with the C axis; `G202`/`G203` are free, but a wrong pick by a shop macro is possible |
| `G36` `G37` `G38` `G39` with `I J K` | 0 | Fanuc and Okuma have `G37`–`G39` with other words; corner arc `G39 I J` is close |
| `G81`/`G82`/`G86` with `W E` or `V L` | 0 (with only one of the four letters: 3, Haas and Mazak, `L` as a count) | no other cycle with `E` known, but close to macro calls |
| `G76`/`G87` with `V` | 0 | the same |
| `G133` `G134` with `Z`, `I` or `J`, and `S` | 0 | Okuma has the numbers without these words |
| `G121`–`G129` with `Z`, `R`, `D` | 0 | Haas: work offsets 18–26, a block with `Z` and `R` of a cycle behind them is possible |
| `M98 H…` without `P` | 1, Mazak | Mazak has the same form ([syntax-mazak.md](syntax-mazak.md) §2.3) |
| `M260`–`M267`, `M280`–`M287` | 0 | builder's M numbers; Okuma has `M280`–`M288` |
| `G12`/`G13` with `I` and `D` | 2, Haas (bare: 7, Haas and Okuma) | Haas writes the same block |
| `G54.2` | 0 | Fanuc 30i-B and Mazak have it |

### 9.3 Useless

| Marker | Why |
|---|---|
| bare `G100`, `G77`, `G78`, `G102`, `G103`, `G181`–`G189` | Okuma, Fanuc lathe, Haas (hits above) |
| `G120`–`G129` alone | Haas work offsets, Okuma user macros `G111`–`G120` |
| `G131`, `G132`, `G141`–`G144` | other functions on Okuma and Haas |
| `M400`–`M499`, `M8xx`, `M9xx` | every builder has his own |
| `G321`–`G323`, `G376`, `G392` | Okuma lets a user name macros `G301`–`G399` |
| no `G20`/`G21`, no `O` number, `.NC` | absence and file names prove nothing |

A Brother program written in plain Fanuc style (`T1 M06`, `G84`, `G83 … Q`) has no marker. It opens as Fanuc, and the folder or the machine decides.

---

## 10. Templates worth shipping

Forms, words in order. Values in the data must be our own; every length and `F` with a decimal point, because of §2.1. "R" = replaces the parent's template of that id (a child cannot drop one).

| # | Template | Form | Page |
|---|---|---|---|
| 1 R | Program start | `G90 G17 G40 G80 G94` / `G54`. No `G20`/`G21`, no `G50`. CE 442 starts with `G40 G49 G64 G80 G90 G99 G54`; for the `G49` see §3.2 | C 24–28, 74; CE 442 |
| 2 R | Tool change | `G100 T… X… Y… Z… G43 H… S… M03` / `T…` (next tool) / `M08` | C 181–186; AI 608 |
| 3 | Tool change, next tool in the block | `G100 T… L… X… Y… Z… G43 H… S… M03` | C 181 |
| 4 R | Drill | `G99 G81 X… Y… Z… R… F…` / `G80` | C 156 |
| 5 | Drill, slow entry and exit | `G81 X… Y… Z… R… F… W… E… V… L…` | C 156 |
| 6 R | Drill with dwell | `G82 X… Y… Z… R… P… F…`, `P` in **seconds with a point** | C 156, 48 |
| 7 R | Deep hole | `G83 X… Y… Z… R… Q… F…` | C 157 |
| 8 | Deep hole, pecks getting smaller | `G83 X… Y… Z… R… W… V… F…` | C 170 |
| 9 R | Chip breaking | `G73 X… Y… Z… R… Q… F…` | C 150 |
| 10 R | Tap right, left | `G77` / `G78` `X… Y… Z… R… I… S…`, no `M29` | C 153–156 |
| 11 | Tap in steps | `G77 X… Y… Z… R… Q… I… S…` | C 153–156 |
| 12 R | Bore, feed out | `G85 X… Y… Z… R… F… E…` | C 159 |
| 13 R | Fine boring | `G76 X… Y… Z… R… Q… V… P… F… S…` | C 152 |
| 14 R | Bore, spindle stop | `G86 X… Y… Z… R… P… Q… F…` | C 160 |
| 15 R | Bore with dwell | `G89 X… Y… Z… R… P… F…` | C 159 |
| 16 | Holes on a circle | `G81 Z… R… F… K0` / `G36 X… Y… I… J… K… P…` / `G80` | C 189, 192 |
| 17 | Holes on a line | `G81 Z… R… F… K0` / `G37 X… Y… I… J… K…` / `G80` | C 189 |
| 18 | Hole grid | `G81 Z… R… F… K0` / `G39 X… Y… I… J… K… P… Q…` / `G80` | C 191 |
| 19 | Circle inside | `G13 I… D… F…` | C 47–48 |
| 20 R | Set a work offset | `G90 G10 L2 P1 X… Y… Z…` | C 50 |
| 21 R | Set an extra work offset | `G90 G10 L20 P1 X… Y… Z…` | CD 52 |
| 22 R | Rotation | `G68 X… Y… R…` / `G69` | C 68–69 |
| 23 | Mirror | `G51.1 X…` / `G50.1 X0.` | C 65–68 |
| 24 | High-accuracy mode | `M260` / `M269` | C 273 |
| 25 R | Subprogram | `M98 P… L…` | C 252 |
| 26 | Subprogram in this file | `M98 H… L…`, with `N…` … `M99` behind `M30` | C 255–256 |
| 27 R | End of a tool | `M09` / `G91 G28 Z0.` / `G90` | C 60 |
| 28 R | Program end | `M09` / `M05` / `G91 G28 Z0.` / `G90` / `M30` | C 60, 278 |

- **`tilted-plane` of the parent cannot be used** and a child cannot drop it: the loader needs a way to hide it, or the slot is reused for another template (for example number 23).
- `local-shift` of the parent (`G52`) can stay.
- Template 2 has `S… M03` only; a second M code (`M08`) in the block needs the parameter for several M codes.
- B00: `G100` with `M03` is right, `M06` with `M03` is an alarm (§1.1). One more reason to ship the `G100` form.

---

## 11. Open questions (verify list)

**First:** get the text of A 1–240, B11 1–239 and a CNC-C00 programming manual from 2015 or later into the knowledge base. It settles 1 to 5.

1. The words of the B00 cycles and of its `G100`; every A00 G code in §1.1 marked "not seen".
2. `G10`: the `L` numbers of cutter compensation, cutter wear and tool wear (§4.3). Until then the entry names `L2`, `L20`, `L10`, `L11`, `L90`, `L97`–`L99` only.
3. `G54.2`: how its values are set in the program (CV 573 points to a chapter of the missing manual).
4. Tilted planes or tool-centre control on the machines from 2015 on (§4.2).
5. What an unknown G code does on A00 and B00 (§5.2).
6. Factory values of the two unit parameters on B00 (§2.1).
7. `#3000` or `#6000` for the alarm text on C00 (§8.4).
8. `IF […]` with an assignment, with or without `THEN` (§8.1).
9. `G97`: active at power-on (§5.1). Start angle letter of `G376` (§5.3).
10. The factory value of "Multiple M codes in one block" (§2.2).
11. A real Brother program. None is in the fixtures: the markers of §9 are tested only against false hits, and the dialect ships marked "not tried on real output".

None of these blocks the code file. Number 2 limits one entry, number 1 the texts "also on B00 / A00".

---

## 12. Counts

| | Count |
|---|---|
| G codes on CNC-C00 (§5.1) | 108 |
| – same as the parent | 39 |
| – in the parent, but different | 24 |
| – new | 45 |
| G codes outside that list (§5.3): new, and `G33` of the parent | 6 + 1 |
| G codes of the parent to remove (§5.2) | 49 |
| M codes on CNC-C00 without the ranges `M501`–`M599`, `M800`–`M999` | 166 |
| – of them in the parent (`M6` `M19` `M98` differ) | 15 |
| M codes of the parent to remove | 3 |
| Canned cycles, modal / one-shot / hole patterns | 22 / 2 / 4 |
