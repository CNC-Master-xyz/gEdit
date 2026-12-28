# Syntax note: Mazak EIA/ISO, milling

Proposed dialect id: `mazak-eia` (name open), a **child** of the shipped Fanuc mill profile `fanuc-gcode` (step D7.2 of [more-dialects.md](../more-dialects.md)). This is a **difference note**: it says only what a Mazak control in EIA/ISO mode reads differently from, or in addition to, the shipped Fanuc mill data (`src/lib/data/profiles/fanuc-gcode.json`, `src/lib/data/codes/fanuc.json`). What is not mentioned here is as in [syntax-fanuc.md](syntax-fanuc.md).

Marks: **(verify)** = the manual leaves it open, contradicts itself, or only absence from a list speaks for it. Page numbers are PDF pages.

---

## 1. Scope and sources

In scope: EIA/ISO programs for Mazak machining centres. Out of scope: MAZATROL (conversational) programs; they are named only where an EIA/ISO program calls one. Turning on multi-tasking machines: §11 only.

| Short | Manual | Control | Written for |
|---|---|---|---|
| **M2** | EIA/ISO programming manual H740PB6043G (German, 2017, 548 p.) | Mazatrol Matrix 2 | machining centres (p. 1) |
| **SG** | EIA/ISO programming manual H749PB0026E (English, 684 p.) | Mazatrol SmoothG | INTEGREX j series: multi-tasking |
| **MX** | EIA/ISO programming manual H740PB0031E (English, 530 p.) | Mazatrol Matrix | INTEGREX IV and e series: multi-tasking |
| **F640** | EIA/ISO programming manual H736PB0010G (German, 502 p.) | Mazatrol Fusion 640M Pro | machining centres, five-face and table-turning options |
| **SG-op** | Operating manual, automatic operation, H749S30060E (English, 638 p.) | Mazatrol SmoothG | INTEGREX |
| **SX-op** | Operating manual H747S40020E (English, 126 p.) | Mazatrol SmoothX / SmoothG | – |
| **FAN-1**, **FAN-2** | Fanuc 30i-B user manuals B-64484EN (common) and B-64484EN-2 (machining centre) | Fanuc 30i-B | only for the comparison in §5 and §9 |

**Which list is the machining-centre list.** The SmoothG manual is the newest one, but it is written for a turning/milling machine: its G list (SG 39-42) mixes milling with turning cycles and leaves out codes that its own chapters describe. The Matrix 2 manual is the one for machining centres. So the table in §5 follows **M2** (37-39), and every difference to SG is named. A SmoothG or SmoothX manual for a machining centre is not in the knowledge base **(verify)** with one when it is.

Many functions here are options. A G code the machine does not have stops with alarm 808 (M2 39-40).

### 1.1 What differs between the generations

| Subject | F640 (oldest) | MX | M2 | SG (newest) |
|---|---|---|---|---|
| Program names `< >` | no, numbers only | yes | yes | yes |
| Start block of `M98` | `H` | `Q`, `H` in series M | `H` | `Q`, `H` in series M |
| Hole patterns `G34.1`–`G37.1` | not in the list | yes | yes | yes |
| `G43.4`, `G43.5`, `G41.2` | not in the list | yes | yes, and `G41.4`, `G41.5` | in the chapters, not in the list |
| Inclined plane `G68.2`–`G68.4`, `G53.1` | no | no | yes | yes |
| `G54.2` | not in the list | yes | yes | yes |
| `G54.4` | no | no | yes | chapter not in the list **(verify)** |
| `G61.2` | no | no | yes | yes |
| `G61.1 R` | – | – | chord tolerance | corner tolerance, and `P0`–`P20` |
| `G15`/`G16` | not in the list | yes, as series M pair | not in the list | yes, polar interpolation only |
| `G82.2` | not in the list | not in the list | named, not described | yes |
| Peck tapping `Q`, `I` in `G84` | not shown (F640 248-249) | **(verify)** | not shown | yes |
| Smallest step | 0.001 or 0.0001 mm | **(verify)** | 0.0001 mm | 0.0001 mm |

One child profile covers them, because nearly everything is an addition. Only `G61.1 R` changes its meaning; the help text should name both.

---

## 2. Program structure

### 2.1 Names, numbers, blocks

| Element | Mazak | Against Fanuc mill |
|---|---|---|
| Program number | `O` + up to 8 digits (M2 31-32, SG 33-34). F640: 4 digits by a parameter, and `O` stands alone in the first block (F640 27-28) | same forms |
| Program name | `<NAME>`, up to 32 characters, as the target of a call (SG 351-354; `M98`, `M998`, `M999` in M2 269-277). A name need not be a number (M2 302). F640 has numbers only (F640 286-290) | same form; the file itself may carry no `O` line, because the program is stored under its work number or name **(verify)** |
| Block number | `N` + up to 5 digits (M2 31-32, SG 33-34) | Fanuc: up to 8 |
| `%` | End of record (SG 31); it also ends the program (M2 32-33, SG 34-35). What stands before the first end of block is skipped (SG 29) | same |
| Comment | `( … )` (M2 28, SG 30) | same |
| Block skip | `/` at the start of the block (M2 33, SG 35); F640 also `/1` to `/9` (F640 29) | the numbered form is not shown for M2 and SG **(verify)** |
| Program end | `M02`, `M30`, `M99`, `M998`, `M999`, `%` (M2 32-33, SG 34-35) | `M998` and `M999` are new |
| Address without a number | Read as 0 when parameter F36 bit 3 is 0 (`G28XY`), otherwise alarm 807 (SG 34, M2 49). A bare `G` is `G00` (SG 55) | Fanuc data has no such case |
| M codes per block | Up to 4, three digits each, the last four count (M2 131) | Fanuc: 1, or up to 3 by a setting |
| Repeated G of one group | The last one counts (M2 39-40, SG 42) | same |
| `G90` and `G91` in one block | Each applies to the words after it (M2 44, SG 46) | not in the Fanuc note |
| Corner words | `,C` chamfer, `,R` rounding (M2 330-332); `A` angle of a line (M2 277, 328, option) | same letters |
| `,K` | On a feed move under `G61.1`: corner accuracy 1 to 99 %, `,K0` ends it (M2 121, SG 146) | new |

### 2.2 Numbers without a decimal point

The smallest step is 0.0001 mm, 0.00001 in, 0.0001° (M2 25, SG 27); F640 has 0.001 or 0.0001 mm. A length without a point counts in that step: `X50` is 0.0050 mm, as on a Fanuc with IS-C. Two settings change it: F91 bit 0 makes the step ten times larger, F91 bit 5 reads numbers without a point as millimetres (M2 25, 46). Words that never take a point: `D H L M N O S T` (M2 46-48, SG 50); `T` has its own meaning for a point, §3.1.

`F200` is 200 mm/min; under `G95`, `F1` is 0.0001 mm per turn (M2 105). The shipped presets have 0.01 mm per turn, so the child needs its own number presets.

### 2.3 Subprograms

| Form | Meaning | Page |
|---|---|---|
| `M98 P_ H_ L_` | Calls program `P` (up to 8 digits). `H` = block number to start at, up to 5 digits. `L` = how often, 1 to 9999, once when left out, `L0` not at all | M2 269-273, F640 286-290 |
| `M98 <NAME> H_ L_` | The same by name | M2 269-273, SG 351-354 |
| `M98 H_ L_` | No program named: the calling program itself, from block `H` (from memory only) | M2 269-273; sample `M98 H001` M2 418 |
| `M99 P_ L_` | Back, or back to block `P`; in a main program a jump to the start | M2 269-277 |
| `M998 <NAME> Q_`, `M999 <NAME> Q_` | Goes on with another program (`S` + number in place of the name). `M998` runs on, `M999` ends the run; `Q0`/`Q1` = parts counting | M2 276-277 |
| `M98 P_ H I J K L` | Runs a contour turned round a centre, several times (option) | F640 296, SG 357 |
| `M96 P_ L_` or `M96 <NAME> L_` … `M97` | Macro interruption on / off | M2 287 |

Differences that matter for the data:

- **`P` is never packed.** All its digits are the program number; the repeat is `L` alone. The Fanuc entry has `programNumber: "packed"` and the profile `maxDigits: 4`; both read `M98 P12345678` wrongly.
- **`H` is the local address**, where the Fanuc profile has `Q`. SG and MX, for multi-tasking machines, write `Q`, and `H` with G-code series M (SG 351-354, MX 351-352). A child for milling should take `H` and may also accept `Q`.
- Subprograms nest 8 deep (M2 269-273), macros 4, both mixed 15 (M2 285).
- `M98` may not share a block with a cycle, a hole pattern or a macro call (M2 269-277).
- A MAZATROL program is called with the same `M98` (M2 274, SG 355-356): the call target may then be missing from the folder as an NC file.
- `G72.1` is **not** a copy call here (§5): the child has to drop the `G72.1`/`G72.2` entries from `numbering.calls`.

### 2.4 Macros

`G65 P_ L_` + arguments, `G66` (after every following move), `G66.1` (in every following block), `G67` (M2 278-284). The letter table for the arguments is the usual one (`A` #1 … `Z` #26; not usable: `G L N O P`) and so is the `I J K` repetition up to `#33` (M2 280-281). Under `G66.1` the words `G L N P` count as arguments too (M2 280, 284).

- Own G codes for macros: up to 10 out of `G00`–`G255`, set by parameters (M2 284). Own M codes: up to 10 out of `M00`–`M95` (M2 285). So an unknown G code in a Mazak program can be a shop macro.
- Local variables `#1`–`#33`, common `#100`–`#199` and `#500`–`#999`, empty `#0` (M2 290).
- `SETVN n[NAME1,NAME2]` gives names to `#500`–`#519`; they are then used as `[#NAME]` (M2 308-309). New.
- Functions: `SIN COS TAN ATAN ACOS SQRT ABS BIN BCD ROUND FIX FUP LN EXP`, also `ATN SQR RND`; `MOD AND OR XOR` (M2 311). `ASIN` and `POW` are not in the table **(verify)**.
- `IF[…]GOTO n`, `GOTO n`; `IF … THEN` is not shown **(verify)**. `WHILE[…]DOm` … `ENDm` with **m from 1 to 127** (M2 316-317, SG 411); on a Fanuc `m` is 1 to 3 ([syntax-fanuc.md](syntax-fanuc.md) §3.5).
- `POPEN PCLOS BPRNT DPRNT` as on a Fanuc (M2 319-321).

System variables whose numbers a script may meet (M2 293-308, 435): inputs `#1000`–`#1035`, outputs `#1100`–`#1135`; tool offsets from `#10001`, `#11001`, `#16001`, `#17001` (short forms from `#2001`); work offsets `#5201`–`#5336`, extended from `#7001` and `#70001`; alarm `#3000`, stop with text `#3006=1(TEXT)`; modal G codes `#4001`–`#4027`, tool `#4120`; positions `#5001`–`#5116`; dynamic offset from `#5500`.

---

## 3. Tool function and offsets

### 3.1 The `T` word

| Form | Meaning | Page |
|---|---|---|
| `T01 M06` | Change to tool 1 | samples M2 326, 347, 419 |
| `T01 T02 M06` | Change to tool 1; tool 2 is the **next** tool and is fetched ahead | SG 163, MX 139, F640 139 |
| `T01 T00 M06`, `T01T0M06` | Change to tool 1; no next tool | samples M2 143, 209; F640 273-282, 478-492; SG 317-329 |
| `T00T00M06` | Empties the spindle | sample SG 642-643 |
| `T01.02 T03.01 M06` | Digits behind the point are the tool's **ID code**, a letter written as a number | SG 163, MX 139, F640 139 |
| `M6T1T2`, `M6T10.01T11` | The same with `M6` in front; the control writes this form itself when it turns a MAZATROL program into EIA/ISO | SG-op 612-618 |
| `T00000012 T00000013 M6` | Eight-digit numbers, a setting | SX-op 68, SG-op 305-309 |

ID codes (SG 163): none = `00`; A to H = 01 to 08, J 09, K 11, L 12, M 13, N 14, P 15, Q 16, R 17, S 18, T 19, U 21, V 22, W 23, X 24, Y 25, Z 26. Heavy tools add 60 (A = 61). So `T10.01` is tool 10 with the letter A.

With eight-digit `T` words, F94 bit 4 decides whether the number is a **group number** (0: the control picks a tool of the group) or a **tool number** (1) (SG 164, M2 137).

Contradiction to keep in mind: the paragraphs on 4-digit and 8-digit `T` say one `T` per block, and 4 digits are explained there as two tool and two offset digits (M2 137, SG 164), while the samples of the same manuals write two `T` words everywhere. The samples are taken as the working form; the 2+2 reading belongs to turning tools **(verify)**.

### 3.2 How a tool list has to read `Txx Tyy M06`

1. In a block with `M06` (`M6`), the **first** `T` is the tool that goes into the spindle; the **second** is only the next one. This holds with `M06` behind or in front of the two words.
2. First `T` = 0: the spindle is emptied, no tool is used. Second `T` = 0: no tool prepared. Neither is a tool of the list.
3. The digits behind the point belong to the tool: `T1` and `T1.02` are two tools and need two lines. The inherited pattern `T(?<tool>\d+)` cuts them off; the child needs something like `T(?<tool>\d+(?:\.\d+)?)`.
4. "The last `T` of the block counts" is wrong here and would list every tool one change too early.
5. A `T` in a block without `M06` only prepares a tool, as on a Fanuc. Whether a bare `M06` then takes the tool prepared by the second `T` of the change before is not stated **(verify)**.
6. `T` behind `G41`/`G42` (§3.4) is an offset word, not a tool.

In the shipped profile, `toolCall.ignore` looks at the first `T` and so already fits `T00T00M06`; the crate check for two `T` words in a tool change accepts the block when the tool rule takes the first one.

### 3.3 Tool length

| Form | Meaning | Page |
|---|---|---|
| `G43 Z_ H_`, `G44 Z_ H_` | Length offset plus / minus. A setting (F92 bit 3) limits it to Z | M2 141-144 |
| `G43 Z_ H_ P0` / `P1` | `P0` milling, `P1` turning tool: multi-tasking machines only | SG 165-168 |
| `G49`, `H00`, `G28` | Offset off; `G28` by a setting keeps it | M2 143-144, 207-210 |
| `G43.1 X_ Y_ Z_ H_` | Length offset along the tilted tool axis; `G49` alone in its block ends it | M2 145-150 |
| `G43.4 X_ Y_ Z_ A_ B_ C_ H_` | Tool tip point control, tilt given as rotary positions; `I J K` alarm | M2 445-447 |
| `G43.5 X_ Y_ Z_ I_ J_ K_ H_` | Tool tip point control, tilt given as a vector; rotary words alarm | M2 445-447 |

The shipped `G43.5` has a word `Q` that M2 does not show. Tool tip point control ends with `G49`, `G43` or `G44`; F85 bit 2 chooses whether the coordinates turn with the table (M2 445-447), which is the profile setting `tcpTableCoordinates`.

### 3.4 Radius, and offsets from the tool data

`H` and `D` name an offset number of up to 3 digits (M2 139-142). By parameters, the control takes length and diameter from its **tool data** instead (M2 207-210):

| F93 bit 3 (length) / F94 bit 7 (offset page) | What the program writes |
|---|---|
| 0 / 0 | `G43 H_`, `G41 D_`: as on a Fanuc |
| 1 / 1 | only the `T` word: the length applies by itself at the first Z move after the change |
| 0 / 1 | `G43 H_` and `G41 T_` (the tool number in place of `D`) |
| 1 / 0 | both add up |

The table is condensed; F92 bit 7 (radius from the actual diameter) also takes part. Consequence for gEdit: **a Mazak program without `G43` is not an error** (sample M2 209), and a check "tool without length offset" or "`H` is not `T`" must stay quiet or be a setting.

- `G41`/`G42` `X Y D`, `G40` (M2 158-190). `G38` holds or changes the offset vector, `G39` puts an arc round a corner (M2 167).
- 3D radius compensation: `G41 X Y Z I J K D` with all of `I J K` (option, M2 191-197).
- Five-axis radius compensation: `G41.2/G42.2` tilting tool, `G41.4/G42.4` turning table, `G41.5/G42.5` both; `X Y Z A B C D`, off with `G40` (M2 496-497).
- `G45`–`G48` `X_ D_`: one move longer or shorter by once or twice an offset; ignored inside cycles (M2 152-157).
- `G40.1/G41.1/G42.1` "shaping": the C axis keeps the tool square to the contour (option, M2 211-213).

---

## 4. Coordinate systems

### 4.1 Work offsets

| Form | Notes | Page |
|---|---|---|
| `G54`–`G59` | as on a Fanuc | M2 343 |
| `G54.1 P1`–`P300` | `P` missing or 0 = `P1`. `G52` under it: alarm 949 | M2 349, SG 429 |
| `G54.2 P1`–`P8`, `P0` off | Dynamic offset: follows the part when the table turns (option). `M173`/`M174` switch a related function | M2 433-438, 399-400 |
| `G54.4 P1`–`P7`, `P0` off | Corrects a part that is clamped out of square; alone in the block | M2 504-514 |
| `G52 X Y Z α` | Local shift | M2 355-359 |
| `G53 X Y Z α` | Machine coordinates, one block | M2 335 |
| `G92 X Y Z α` | Coordinate setting | M2 336, 343 |
| `G92 S_ Q_` | Highest and lowest spindle speed (`R3` = milling spindle) | M2 135-136 |
| `G92.5 X_ Y_ R_` or `X_ Y_ I_ J_` | Turns the work coordinate system round a point given in machine coordinates; angle, or vector. `G92.5 R0` ends it | M2 363-376 |

### 4.2 Reference points

`G28`, `G29` (M2 338); `G30 P2/P3/P4`, 2nd point without `P` (M2 340); `G27 X Y Z P1`–`P4` checks the arrival (M2 342). `G30.1` is in the SG list only (39).

### 4.3 Plane, units, absolute/incremental

`G17`–`G19` (M2 67-68), `G20`/`G21` (M2 45), `G90`/`G91` (M2 44): same as Fanuc. The state at power-on is a parameter for each (F92 bits 0-1, F91 bit 4, F93 bit 2).

### 4.4 Rotation

- In the plane: `G68 X Y R`, off with `G69`.
- Round one axis in space: `G68 X Y Z I J K R`; **exactly one** of `I J K` is 1 and the other two are 0, and all three are written (M2 376-384). Rotations can be stacked.

### 4.5 Inclined plane

| Form | Meaning | M2 page |
|---|---|---|
| `G68.2 P0 X Y Z I J K` (`P0` may be left out) | Euler angles | 475 |
| `G68.2 P1 Q_ X Y Z I J K` | Roll, pitch, yaw; `Q` = order, e.g. 123 | 476 |
| `G68.2 P2 Q0 X Y Z R` + `Q1`, `Q2`, `Q3` with `X Y Z` | Three points, four blocks | 478 |
| `G68.2 P3 Q1 X Y Z I J K` + `P3 Q2 I J K` | Two vectors | 480 |
| `G68.2 P4 …` | Projection angles | 481 |
| `G68.3 X Y Z R` | From the present tool direction | 482 |
| `G68.4 P0`–`P4` | On top of the plane in force | 485 |
| `G53.1 P0`/`P1`/`P2` | Turns the tool to the plane, alone in the block; `P` picks one of two solutions | 474, 483-484 |
| `G69` | Off, alone in the block | 475 |

Same forms in SG 541-560. The shipped `G53.1` has no `P`.

### 4.6 Mirror, scaling, polar

- `G51.1 X Y Z` on, `G50.1` off; the number is the position of the mirror line (M2 268, SG 347). The M2 **list** (38) has the two texts the wrong way round; the chapter decides.
- `G51 X Y Z P`, `G50` off. One factor for the named axes; without a point `P` counts in millionths. No factor per axis (M2 254-256). On a Fanuc `I J K` can give one per axis.
- `G16`/`G15`: **not** the Fanuc function. SG allows polar input only inside polar interpolation (`G12.1`), alone in its block (SG 51-52). M2 has neither in its list. A Fanuc program that gives a bolt circle with `G16` does not run on these controls as written **(verify on a machining-centre control)**.

### 4.7 `G10`

| Form | Sets | M2 page |
|---|---|---|
| `G10 L2 P0`–`P6 X Y Z α` | Work offsets | 198-206 |
| `G10 L20 P1`–`P300 X Y Z α` | Additional work offsets | 198-206 |
| `G10 L10 P_ R_` | Tool length, geometry; `G10 P_ R_` without `L` also works | 198-206 |
| `G10 L11` / `L12` / `L13` `P_ R_` | Length wear / radius geometry / radius wear | 198-206 |
| `G10 L21 P_ X Y …` | Dynamic offset of `G54.2` | 435 |
| `G10 L50` … `N_ P_ R_` … `G11` | Parameters. The only `L` that opens an entry of several blocks (SmoothG, H749PB0026E, 225-231; Matrix, H740PB0031E, 177-182 and 246-252; Fusion 640M Pro, H736PB0010G, 203-209); no block number may stand between (SmoothG 227) | 198-206 |

`G90` replaces a value, `G91` adds to it. F640 also has `L14`–`L17` for its third offset type (F640 202).

---

## 5. G codes against the shipped Fanuc mill data

### 5.1 The machining-centre list (M2 37-39)

Columns: "On at start": yes = fixed, P = chosen by a parameter. "vs." compares with `fanuc.json`: `same`; `same, other words` (same function, the words differ, so the child replaces the entry); `new` (not in the shipped data); `different meaning`. Behind `new` it is noted when Fanuc's own G list (FAN-1 63-67, FAN-2 25-29) uses the number, because such a code is no marker for §9. The first page is that of the list, the others that of the chapter.

| Code | Group | Kind | On at start | Words | Meaning | Page | vs. shipped Fanuc mill |
|---|---|---|---|---|---|---|---|
| `G00` | 01 | modal | P | `X Y Z` + rotary | Rapid move. A bare `G` without a number is read as `G00` | M2 37, 49 | `same` |
| `G01` | 01 | modal | P | `X Y Z F`, `,C` `,R` corner, `,K` | Straight feed move | M2 37, 53, 330-332; `,K` 121 | `same, other words`: `,K` is new |
| `G02`, `G03` | 01 | modal |  | `X Y Z`, `I J K` or `R`, `P` pitches of a helix, `F`, `,K` | Arc cw / ccw; with a third axis a helix, `P` = whole turns. Negative `R` = over 180°; `R` wins over `I J` | M2 37, 54-58, 101-102 | `same, other words`: `P` pitches, `,K` |
| `G02.1`, `G03.1` | 01 | modal |  | `X Y I J` (third axis) `F P` | Spiral: start and end radius differ | M2 37, 59 | `new`: Fanuc uses the numbers for circular thread cutting |
| `G04` | 00 | one block |  | `X` or `P` | Dwell in seconds; under `G95` in spindle turns | M2 37, 127-130 | `same, other words`: turns under `G95`; §8 |
| `G05` | 00 | one block |  | `P2` on, `P0` off | High-speed machining mode for small blocks; alone in the block | M2 37, 414-418 | `different meaning`: Fanuc: `P10000` |
| `G06.1` | 01 | modal |  | `X Y Z F` | Fine spline through the programmed points | M2 37, 73-83 | `new` |
| `G06.2` | 01 | modal |  | `P K X Y Z R F` | NURBS curve; `P` 2 to 4, 4 when left out | M2 37, 85-90 | `same` |
| `G07` | 00 | one block |  | `α0` start, `α1` end | Virtual-axis interpolation: one axis of a helix is calculated but not moved | M2 37, 72 | `new`: Fanuc has it too |
| `G07.1` | 00 | one block |  | rotary word with the radius; `0` ends it | Cylindrical interpolation; alone in the block | M2 37, 92 | `same`: drop the alias `G107` |
| `G09` | 00 | one block |  | (with a feed move) | Exact stop for this block | M2 37, 111 | `same` |
| `G10` | 00 | one block |  | `L P` + `X Y Z α` or `R`; `L50` … `N P R` | Data setting, §4.7 | M2 37, 198-206, 435 | `same, other words`: `L21`, `L50`; no `L1` |
| `G10.1` | 00 | one block |  | not described | In the list only ("command address OFF") **(verify)** | M2 37 | `new` |
| `G11` | 00 | one block |  | none | Ends `G10 L50` | M2 37, 198-206 | `same` |
| `G17`, `G18`, `G19` | 02 | modal | P | axis words may name the pair | Plane | M2 37, 67-68 | `same` |
| `G20`, `G21` | 06 | modal | P | none | Inch / millimetre input | M2 37, 45 | `same` |
| `G22` | 04 | modal |  | `X Y Z I J K` | Check before the move against a forbidden box in machine coordinates | M2 37, 391-392 | `same` |
| `G23` | 04 | modal | yes | none | That check off | M2 37, 391-392 | `same` |
| `G27` | 00 | one block |  | `X Y Z`, `P1`–`P4` | Goes to a point and checks that it is the reference point | M2 37, 342 | `new`: Fanuc has it too |
| `G28` | 00 | one block |  | `X Y Z α` | Reference point through an intermediate point | M2 37, 338 | `same` |
| `G29` | 00 | one block |  | `X Y Z α` | Back from the reference point | M2 37, 338 | `same` |
| `G30` | 00 | one block |  | `P2` `P3` `P4` + axis words | 2nd, 3rd, 4th reference point; 2nd without `P` | M2 37, 340 | `same` |
| `G31` | 00 | one block |  | `X Y Z F` | Move until the skip signal | M2 37, 385 | `same, other words`: no `P`, no `Q` |
| `G31.1`, `G31.2`, `G31.3` | 00 | one block |  | `X Y Z α F` | Skip with the signals and speeds of step 1, 2, 3 (parameters) | M2 37, 389 | `new` |
| `G33` | 01 | modal |  | `Z` (`X Y`), `F` lead or `E` exact lead / threads per inch, `Q` start angle | Thread cutting pass; option | M2 37, 393-396 | `same, other words`: `E`, `Q` |
| `G34` | 01 | modal |  | `F` lead, `K` change per turn | Thread with a changing lead (words from F640 102, SG 114) | M2 37 | `same` |
| `G34.1` | 00 | one block |  | `X Y I J K` | Hole pattern on a full circle | M2 37, 224 | `new` |
| `G35` | 00 | one block |  | `X Y I J K` | Hole pattern on a line | M2 37, 225 | `new`: Fanuc: circular thread |
| `G36` | 00 | one block |  | `X Y I J P K` | Hole pattern on an arc | M2 37, 226 | `new`: Fanuc: circular thread |
| `G37.1` | 00 | one block |  | `X Y I P J K` | Hole pattern on a grid | M2 37, 227-228 | `new`: Fanuc lathe: automatic offset |
| `G37` | 00 | one block |  | `Z` (`X` `Y`) `R D F` | Automatic tool length measurement; needs `G43 H` before it | M2 37, 427-431 | `new`: Fanuc has it too |
| `G38` | 00 | one block |  | `X Y` or `I J D` | Keeps or changes the vector of the radius compensation | M2 37, 158, 167 | `new`: Fanuc has it too |
| `G39` | 00 | one block |  | none | Arc round an outside corner | M2 37, 158, 167 | `new`: Fanuc has it too |
| `G40` | 07 | modal | yes | `X Y Z` | Radius compensation off | M2 37, 158, 191-197 | `same` |
| `G41`, `G42` | 07 | modal |  | `X Y D`; `I J K` 3D; `T` in place of `D` by a setting | Radius compensation left / right; with `I J K` in three dimensions (option) | M2 37, 158-190, 191-197, 207-210 | `same, other words`: `T`, §3.4 |
| `G41.2`, `G42.2`, `G41.4`, `G42.4`, `G41.5`, `G42.5` | 07 | modal |  | `X Y Z A B C D` | Radius compensation in five-axis work: tilting tool / turning table / both | M2 37, 496-497 | `same` |
| `G43` | 08 | modal |  | `Z H` | Tool length offset plus | M2 37, 141-148, 207-210 | `same`: may be missing, §3.4 |
| `G44` | 08 | modal |  | `Z H` | Tool length offset minus; not together with tool data | M2 38, 141-148, 207-210 | `same` |
| `G43.4` | 08 | modal |  | `X Y Z A B C H` | Tool tip point control, rotary positions | M2 38, 445-447 | `same` |
| `G43.5` | 08 | modal |  | `X Y Z I J K H` | Tool tip point control, tool direction as a vector | M2 38, 445-447 | `same, other words`: no `Q` |
| `G45`, `G46`, `G47`, `G48` | 00 | one block |  | `X Y Z D` | Makes one move longer, shorter, twice longer, twice shorter by an offset | M2 38, 152-157 | `new`: Fanuc has them too |
| `G49` | 08 | modal | yes | `Z` | Length offset, tool tip point control off | M2 38, 143-144 | `same` |
| `G50` | 11 | modal | yes | none | Scaling off | M2 38, 254-256 | `same` |
| `G51` | 11 | modal |  | `X Y Z P` | Scaling, one factor for the axes named in the block | M2 38, 254-256 | `same, other words`: no `I J K` factors |
| `G50.1` | 19 | modal | yes | axis words name the axes | Mirror image off | M2 38, 268 | `same`: list text swapped, §4.6 |
| `G51.1` | 19 | modal |  | `X Y Z` mirror position | Mirror image on | M2 38, 268 | `same`: list text swapped, §4.6 |
| `G52` | 00 | one block |  | `X Y Z α` | Local coordinate system; not under `G54.1` | M2 38, 355-359 | `same` |
| `G53` | 00 | one block |  | `X Y Z α` | Move in machine coordinates | M2 38, 335 | `same` |
| `G53.1` | 00 | one block |  | `P0` `P1` `P2` | Turns the tool axis to the inclined plane | M2 38, 474, 483-484 | `same, other words`: `P` |
| `G54`, `G55`, `G56`, `G57`, `G58`, `G59` | 12 | modal | yes (`G54`) | none | Work offset 1 to 6 | M2 38, 343 | `same` |
| `G54.1` | 12 | modal |  | `P1`–`P300` | Additional work offsets; `P` missing or 0 = `P1` | M2 38, 349 | `same` |
| `G54.2` | 23 | modal |  | `P1`–`P8`, `P0` off | Dynamic offset: the work offset turns with the table (option) | M2 38, 433-438 | `new`: Fanuc has it too |
| `G54.4` | 27 | modal |  | `P1`–`P7`, `P0` off | Correction of a wrongly clamped part; alone in the block | M2 38, 504-514 | `same` |
| `G60` | 00 | one block |  | `X Y Z α` | Positioning always from the same side | M2 38, 52 | `new`: Fanuc has it too |
| `G61` | 13 | modal |  | none | Exact stop | M2 38, 114 | `same` |
| `G61.1` | 13 | modal | P | `R` tolerance; SG also `P` | Geometry compensation (high accuracy); option | M2 38, 120-124 | `new` |
| `G61.2` | 13 | modal |  | `R` tolerance | As `G61.1`, and `G01` blocks run as a fine spline; option | M2 38, 84, 122-124 | `new` |
| `G62` | 13 | modal |  | none | Feed reduced in inside corners | M2 38, 114 | `same` |
| `G63` | 13 | modal |  | none | Tapping mode | M2 38, 119 | `same` |
| `G64` | 13 | modal | P | none | Cutting mode | M2 38, 119 | `same` |
| `G65` | 00 | one block |  | `P` or `<name>`, `L`, arguments | Macro call | M2 38, 278-280 | `same` |
| `G66` | 14 | modal |  | `P L`, arguments | Macro after every following move | M2 38, 281-282 | `same` |
| `G66.1` | 14 | modal |  | `P L`, arguments | Macro in every following block; the words of the blocks are arguments | M2 38, 283-284 | `same` |
| `G67` | 14 | modal | yes | none | Modal macro call off | M2 38, 281-284 | `same` |
| `G68` | 16 | modal |  | `X Y R`; `X Y Z I J K R` | Rotation in the plane, or round one axis in space | M2 38, 376-384 | `same`: one of `I J K` is 1, the others 0 |
| `G69` | 16 | modal | yes | none | Rotation and inclined plane off | M2 38, 376-384, 475 | `same` |
| `G68.2` | 16 | modal |  | `P Q X Y Z I J K R` | Inclined plane, §4.5 | M2 38, 475-481 | `same` |
| `G68.3` | 16 | modal |  | `X Y Z R` | Inclined plane from the present tool direction | M2 38, 482 | `same` |
| `G68.4` | 16 | modal |  | as `G68.2` | Inclined plane added to the one in force | M2 38, 485 | `same` |
| `G71.1`, `G72.1` | 09 | modal |  | §7 | Circle for a chamfering cutter, cw / ccw | M2 38, 233-234 | `new`: Fanuc `G72.1`: copies a figure |
| `G73` | 09 | modal |  | §7 | Fast deep hole drilling | M2 38, 235 | `same, other words`: §7 |
| `G74` | 09 | modal |  | §7 | Left-hand tapping | M2 38, 236, 248 | `same, other words`: §7 |
| `G75` | 09 | modal |  | §7 | Boring 1 | M2 38, 237 | `new`: Fanuc: grinding |
| `G76` | 09 | modal |  | §7 | Boring 2 (fine boring with relief) | M2 39, 238 | `same, other words`: §7 |
| `G77` | 09 | modal |  | §7 | Spot facing from behind | M2 39, 239 | `new`: Fanuc: grinding |
| `G78`, `G79` | 09 | modal |  | §7 | Boring 3 and 4 | M2 39, 240-241 | `new`: Fanuc: grinding |
| `G80` | 09 | modal | yes | none | Cycle off; also ends `G81.1` | M2 39, 527 | `same` |
| `G81` | 09 | modal |  | §7 | Spot drilling / drilling | M2 39, 241 | `same, other words`: §7 |
| `G81.1` | 00 | until `G80` |  | `Z Q R F`, `L P` | Chopping: an axis swings to and fro on its own (option) | M2 39, 525-530 | `new`: Fanuc has it too |
| `G82` | 09 | modal |  | §7 | Drilling with dwell | M2 39, 242 | `same, other words`: §7 |
| `G83` | 09 | modal |  | §7 | Deep hole drilling | M2 39, 243 | `same, other words`: §7 |
| `G84` | 09 | modal |  | §7 | Tapping | M2 39, 244, 249 | `same, other words`: §7 |
| `G84.2`, `G84.3` | 09 | modal |  | §7 | Synchronous tapping right / left (option) | M2 39, 250-251 | `same, other words`: §7 |
| `G85` | 09 | modal |  | §7 | Reaming | M2 39, 245 | `same, other words`: §7 |
| `G86` | 09 | modal |  | §7 | Boring 5 | M2 39, 245 | `same, other words`: §7 |
| `G87` | 09 | modal |  | §7 | Boring from behind | M2 39, 246 | `same, other words`: §7 |
| `G88` | 09 | modal |  | §7 | Boring 6, stop at the bottom | M2 39, 247 | `same, other words`: §7 |
| `G89` | 09 | modal |  | §7 | Boring 7 | M2 39, 247 | `same, other words`: §7 |
| `G90`, `G91` | 03 | modal | P | none | Absolute / incremental | M2 39, 44 | `same` |
| `G92` | 00 | one block |  | `X Y Z α`; or `S Q R` | Coordinate setting; or highest (`S`) and lowest (`Q`) spindle speed | M2 39, 135-136, 336, 343 | `same, other words`: `Q`, `R` |
| `G92.5` | 00 | until `R0` |  | `X Y R` or `X Y I J` | Turns the work coordinate system | M2 39, 363-376 | `new` |
| `G93` | 05 | modal |  | `F` in every block | Inverse time feed (option) | M2 39, 125-126 | `same` |
| `G94`, `G95` | 05 | modal | P | `F` | Feed per minute / per turn | M2 39, 105 | `same` |
| `G98`, `G99` | 10 | modal | yes (`G98`) | none | Cycle returns to the start level / to R | M2 39, 253 | `same` |
| `G136` | - | macro |  | `Q` pattern + many | Measuring macro | M2 39; SG 477-481 | `new` |
| `G137` | - | macro |  | `A B C V …` | Correction macro | M2 39; SG 477-481 | `new` |

Count: 123 codes. 88 have the function of the shipped entry (27 of them with other words), 34 are new, 1 has a different meaning. Of the 34 new ones, 12 exist on a Fanuc with the same function, 11 exist there with another function, 11 are in no Fanuc list.

### 5.2 Codes outside that list

From the text of M2, or from the lists of the other manuals:

| Code | Group | Meaning | Page | vs. shipped Fanuc mill |
|---|---|---|---|---|
| `G01.1` | 01 | Thread cutting with the C axis | SG 39; F640 33 | `new` |
| `G02.2`, `G03.2` | 01 | Involute interpolation | SG 39 | `new`: Fanuc has them too |
| `G12.1`, `G13.1` | 26 | Polar coordinate interpolation on / off, each alone in the block | M2 68-71 (text only); SG 39; F640 33 | `same`: drop the aliases `G112`, `G113` |
| `G15`, `G16` | 18 | Polar input off / on: only inside polar interpolation (`G12.1`), otherwise an alarm; alone in the block | SG 41, 51-52 | `different meaning`: Fanuc: polar input in any plane |
| `G10.9` | - | Diameter or radius input of an axis: `G10.9 X1` / `X0` | SG 41, 52-53; F640 105 | `new`: Fanuc has it too; turning |
| `G17.1`, `G17.2`, `G17.3`, `G17.4`, `G17.5`, `G17.9` | - | Face of a five-face machine: top, 0°, 90°, 180°, 270°; off for one block | F640 460; M2 301 | `new`: Fanuc `G17.1`: plane conversion |
| `G45.1`, `G49.1` | - | Head offset of a five-face machine `H1`–`H16` / off | F640 461; M2 301 | `new`: Fanuc: `G49.1` is `G49` |
| `G30.1` | 00 | Floating reference point | SG 39 | `same`: not in the M2 list |
| `G32` | 01 | As `G33` | SG 39; F640 33 | `same`: not in the M2 list |
| `G36.5`, `G37.5` | - | Prepares / calculates a measurement | F640 33 | `new`: not in the newer lists |
| `G40.1`, `G41.1`, `G42.1` | 15 | Shaping: a C axis keeps the tool square to the contour; off / left / right | M2 211-213; SG 40; F640 33 | `new`: Fanuc has them too |
| `G43.1` | 08 | Length offset along the tool axis: `X Y Z H`, off with `G49` alone | M2 145-150 | `same`: in no list |
| `G50.2`, `G51.2` | 23 | Polygon turning off / on | SG 40; F640 33 | `new`: Fanuc has them too; turning |
| `G61.4` | - | Named once in a table | M2 301, 381 | `new`: **(verify)** |
| `G82.2` | 09 | Pecking by cutting load: `X Y R Z Q F D K P I H` (option) | SG 41, 275-276 | `new` |
| `G96`, `G97` | 17 | Constant surface speed on / off | SG 41; F640 34 | `same`: not in the M2 list |
| `G109`, `G111`, `G112`, `G127` | - | Several systems, cross machining, superposition | M2 489, 492, 511-512 | `new`: Fanuc: `G112` is `G12.1`; multi-tasking |
| `G110` | 20 | Swaps axis names, off with `G111` | F640 34 | `new`: multi-tasking |
| `G113`, `G114.3` | 23 | Hob milling off / on | SG 41, 501; F640 34 | `new`: Fanuc: `G113` is `G13.1` |
| `G130` | - | Tornado cycle: milled tap hole, §7.4 | SG 42; M2 409-410 | `new` |
| `G148`, `G149` | - | Orbit turning on / off (option) | SG 630-632 | `new`: turning tool |

Count: 40 codes: 31 new, 7 as shipped, 2 different.

The turning cycles `G70`–`G76`/`G270`–`G276`, `G283`–`G289`, `G290`, `G292`, `G294` are in §11.

### 5.3 The reverse: shipped Fanuc entries that no Mazak list has

Candidates for the child's `remove` list. The only evidence is that they are in none of the four lists and were not met in the chapters, so all of them are **(verify)**:

- G codes (15): `G04.1`, `G05.1`, `G05.4`, `G08`, `G25`, `G26`, `G28.2`, `G30.2`, `G41.3`, `G41.6`, `G42.6`, `G53.2`, `G53.6`, `G69.1`, `G92.1`.
- M codes (2): `M29` (synchronous tapping is chosen in the cycle, §7.2) and `M198`.
- Aliases: `G107`, `G112`, `G113`. `G112` and `G113` have other functions here (§5.2). They hang on the entries `G7.1`, `G12.1` and `G13.1`, so those three have to be replaced, not removed.

Depending on the generation, better kept with a remark: `G12.1`, `G13.1`, `G15`, `G16`, `G30.1`, `G32`, `G43.1`, `G96`, `G97` (not in the M2 list, but in its text or in another manual).

---

## 6. M codes

The programming manuals define few M codes. The rest belongs to the machine: the Matrix list of M codes sends the reader to the machine's own manual (H740HA0030E 489-490), and SG 5 says that even `S1000 M3` depends on the machine.

| Code | Meaning | Page | vs. shipped |
|---|---|---|---|
| `M00` `M01` `M02` `M30` | Stop, optional stop, end | M2 131-132 | same |
| `M03` `M04` `M05` `M06` `M08` `M09` `M19` | Spindle, tool change, coolant, spindle orientation | F640 35-36 | same |
| `M07` | Mist | F640 35 | same |
| `M96` `M97` | Macro interruption on / off | M2 287 | same, name form added |
| `M98` `M99` | Subprogram call, return | M2 269-277 | `M98` other words, §2.3 |
| `M998` `M999` | Go on with another program; the second ends the run | M2 276-277 | new |
| `M173` `M174` | Dynamic offset function on / off (option) | M2 399-400 | new |
| `M544` `M545` `M546` | Chopping: start, end, record | M2 525-530 | new |
| `M821`–`M830` | Machining quality: 821 fastest … 830 most accurate | M2 407-408 | new |
| `M90` `M91` `M92` `M93` | Mirror off, X, Y, 4th axis (F640) or B (SG) | F640 35-36, SG 349 | new |

F640 (35-36) alone prints a machining-centre list. Worth knowing from it: 10/11 tool clamp/unclamp, 35 tool breakage check, 36-40 gear, 48/49 override valid/not valid, 50 air blast, 51 coolant through the spindle, 64/65 pallet door, 68/69 pallet clamp/unclamp, 71-76 pallet 1 to 6, 107/108 B axis clamp/unclamp, 130 flood, 132 air through the spindle, and 200 to 3xx for turning spindles. The child should ship only the table above and leave the machine's codes to the user's own code file.

---

## 7. Fixed cycles

### 7.1 Common rules (M2 229-232, SG 251-255)

- Block: `G8n X Y R Z Q P D K I J(B) E H F L`. `Z` and `R` are absolute or incremental with `G90`/`G91`.
- **Repeats are `L`** (default 1; `L0` stores the cycle and drills nothing). `K` is a distance here. In the shipped Fanuc entries `K` is the repeat count: `G81 … K3` must not be read as "three holes". The SG pattern samples print `K0` where M2 and MX print `L0` (SG 278-279) **(verify)**.
- `J` is no distance. In `G74`/`G84` it says when the spindle turns round, in `G75`/`G76`/`G87` when `M03`/`M04` is given, in `G73`/`G82`/`G83` it is the feed in % for the last stretch, whose length is `I` (M2 230).
- F84 bit 1 decides whether this word is `J` or `B` (M2 229). On a horizontal machine set to `J`, a `B` in the cycle **turns the table**, and the manual warns of a collision (M2 248).
- `D` and `K` are distances whose sense depends on the cycle; `E` is a second feed (`G77`, `G79`, `G85`); `P` in `G71.1`/`G72.1` is the overlap, not a dwell (M2 230).
- The hole position and `L` hold for one block, the other words stay in force. A cycle block without a position only stores its data (M2 231-232).
- `G98` returns to the start level (state at power-on), `G99` to R (M2 253). `G77` and `G87` always return to the start level.
- `G80` or any code of group 01 ends a cycle.

### 7.2 The cycles

`[X Y]` is the hole position. **Taps** marks the cycles whose feed follows the thread pitch.

| Cycle | Words in order | What it does | Taps | M2 page | Against the shipped entry |
|---|---|---|---|---|---|
| `G71.1` `G72.1` | `[X Y] R Z Q [P D] F` | Goes round a circle of radius `Q` with a chamfering cutter, cw / ccw | | 233-234 | new |
| `G73` | `[X Y] R Z Q [P] F [D K I J(B)]` | Deep hole with short retract | | 235 | `K` no repeat; `D I J` new |
| `G74` | `[X Y] R Z [P] F [J(B) D H K]` | Left-hand tapping | yes | 236, 248 | `H`, `D`, `K` distance |
| `G75` | `[X Y] R Z [P Q] F [D J(B) K I]` | Boring 1 | | 237 | new |
| `G76` | `[X Y] R Z [P Q] F [D J(B)]` | Boring 2, moves off the wall before the retract | | 238 | no `K` |
| `G77` | `[X Y] R Z [P Q] F [E J(B) D]` | Spot facing from behind | | 239 | new |
| `G78` | `[X Y] R Z [P] F [D K Q]` | Boring 3 | | 240 | new |
| `G79` | `[X Y] R Z [P] F [D K Q E]` | Boring 4 | | 241 | new |
| `G81` | `[X Y] R Z F` | Spot drilling | | 241 | `L` for `K` |
| `G82` | `[X Y] R Z [P] F [D I J(B)]` | Drilling with dwell | | 242 | `D I J` new |
| `G83` | `[X Y] R Z Q F [D K I J(B)]` | Deep hole with full retract | | 243 | `K` no repeat |
| `G84` | `[X Y] R Z [P] F [J(B) D H K]` | Tapping | yes | 244, 249 | `H`; no `Q` on M2 |
| `G84.2` `G84.3` | `[X Y] R Z [P] F` | Synchronous tapping right / left (option) | yes | 250-251 | as shipped (`L` repeats) |
| `G85` | `[X Y] R Z [P] F [E D]` | Reaming, feed out | | 245 | `P E D` new |
| `G86` | `[X Y] R Z [P]` (`F`) | Boring 5, spindle stops, rapid out | | 245 | `P` new |
| `G87` | `[X Y] R Z [P Q] F [D J(B)]` | Boring from behind | | 246 | no `K` |
| `G88` | `[X Y] R Z [P]` (`F`) | Boring 6, spindle stop and program stop at the bottom | | 247 | `L` for `K` |
| `G89` | `[X Y] R Z [P]` (`F`) | Boring 7, dwell, feed out | | 247 | `L` for `K` |
| `G82.2` | `[X Y] R Z Q F [D K P I H]` | Pecks by cutting load (option) | | SG 275-276 | new, SG only |

That is 21 cycle codes besides `G80`; with `G34.1`, `G35`, `G36`, `G37.1` for the positions (§7.3) and the macro cycle `G130` (§7.4).

**Tapping forms.** There is no `M29`. `G74`/`G84` tap with a floating holder or synchronously, chosen by `H` (option):

- `H0` = floating holder. `H` 1 or more = synchronous, and the number is also the override of the retract in %. `H` left out = synchronous (M2 248-249, SG 271-274). Without the option, only `H0` works: a missing `H` stops with alarm 952 (M2 248-249).
- Synchronous: `F` is the **pitch**. Floating holder: `F` is an ordinary feed (M2 248-249, SG 255). So the same `F` word means two things, decided by `H`: a check of tapping feeds has to look at `H` first.
- SG adds `Q` (peck depth) with `I0` full retract or `I1` short retract, also for `G84.2`/`G84.3` (SG 271-274). M2 does not show it.

Samples: `G99G84Z-16.25R3.F350H0`, `G84Z-12.R5.F1.25H100` (F640 479).

### 7.3 Hole patterns

One block after a cycle that was stored with `L0`; the pattern drills at every point and forgets its words afterwards (M2 223-228).

| Code | Words in order | Points | M2 page |
|---|---|---|---|
| `G34.1` | `X Y` centre, `I` radius, `J` first angle, `K` count (its sign gives the direction) | full circle | 224 |
| `G35` | `X Y` start, `I` pitch, `J` angle, `K` count | line | 225 |
| `G36` | `X Y` centre, `I` radius, `J` first angle, `P` step angle, `K` count | arc | 226 |
| `G37.1` | `X Y` start, `I` X pitch, `P` X count, `J` Y pitch, `K` Y count | grid | 227-228 |

`K` missing or 0: alarm. A hole count or a "last position" taken from the program must count these points, or say that it cannot.

### 7.4 Others

- `G130 R Z D T V F H I J K Q E M` + position blocks, `G67`: "tornado" thread milled in one pass by a macro. Here `T` is the **tool diameter** and `D` the hole diameter (M2 409-410), so a `T` in a `G130` block is not a tool. Only on machines with a Y axis; three parameters have to be set.
- `G270`–`G273` and up to `G276` are **turning** cycles, the milling-side numbers of the lathe's `G70`–`G76` (SG 291-333, MX 34-37), not hole cycles: §11.
- Chopping `G81.1 Z Q R F [L P]`: `Z` upper end, `Q` distance to the lower end, `R` distance to the reference point, `F` chopping feed; `G80` ends it (option, M2 525-530).

---

## 8. Other functions

| Function | Words | Notes | Page |
|---|---|---|---|
| High-speed mode | `G05 P2` … `G05 P0` | Alone in the block; any other `P`: alarm 807. Fanuc writes `P10000` | M2 414-418, SG 510-513 |
| Smoothing | `G61.1` or `G61.2` first, then `G05 P2` | by a parameter | M2 402, SG 522 |
| Geometry compensation | `G61.1`; ends with another code of group 13 (`G64`) | Option. Can be the state at power-on on M2; SG starts in `G64` | M2 120, 515; SG 145 |
| its tolerance | `G61.1 R_`, `G61.2 R_`, `R0` off; alone in the block | **Two meanings:** M2 chord tolerance 0.0001-99.9999 mm; SG corner rounding 0-10 mm | M2 122-124, SG 147 |
| its data set | `G61.1 P0`–`P20` | SG only | SG 146-150 |
| Fine spline | `G06.1 X Y Z F`, until `G00`–`G03`; as a mode over `G01` blocks `G61.2` … `G64` | | M2 73-84 |
| NURBS | `G06.2 P K X Y Z R F` | `P` 2 to 4 | M2 85-90 |
| Cutting mode, exact stop, corner feed, tapping mode | `G64`, `G61`, `G09`, `G62`, `G63` | as on a Fanuc | M2 111-119 |
| Machining quality | `M821`–`M830` | written after the length offset in the sample | M2 407-408 |
| Cylindrical interpolation | `G07.1 A_` or `B_` with the radius; value 0 ends it | Alone in the block | M2 92 |
| Polar interpolation | `G12.1`, `G13.1` | Each alone in the block; C axis needed | M2 68-71, SG 39 |
| Virtual axis | `G07 α0` … `G07 α1` | | M2 72 |
| Helix with several turns | `G02`/`G03 X Y Z R` (or `I J`) `P F` | `P` whole turns | M2 101-102 |
| Spiral | `G02.1`/`G03.1 X Y I J F P` | | M2 59 |
| Inverse time feed | `G93`, `F` in every block | missing `F`: alarm 816 | M2 125-126, SG 151 |
| Skip | `G31 X Y Z F`; `G31.1`–`G31.3` for further signals | no `P`, no `Q` | M2 385-389 |
| Tool length measurement | `G43 H_`, then `G37 Z_ R_ D_ F_` | | M2 427-431 |
| Positioning from one side | `G60 X Y Z α` | | M2 52 |
| Threading | `G33 Z F Q` or `G33 Z E Q` | `F` lead, `E` exact lead or threads per inch, `Q` start angle 0-360 (option) | M2 393-396 |
| Threading, changing lead | `G34 X Z F K` | words only from the older and the turning manual | F640 102, SG 114 |
| Spindle limits | `G92 S_ Q_` | `S` highest, `Q` lowest | M2 135-136 |

**Dwell** `G04` (M2 127-130, SG 153-154): `G04 X5.` and `G04 P5000` are both 5 s; `X500` without a point is 0.5 s; `P` takes no decimal point (alarm). Under `G95` the value counts **spindle turns** instead of seconds; F92 bit 2 forces time. A cycle-time estimate has to look at `G94`/`G95` first.

---

## 9. Detection markers

Plan decision 1: the child is picked only on something that only this control writes. Its rules must therefore repeat the Fanuc rules, take a lower priority and add these markers ([more-dialects.md](../more-dialects.md)).

What a Fanuc does with such text, from its own manuals:

- A block may hold one `T` word (FAN-1 251). When an address is written twice, the last one counts or, by a parameter, the control stops with alarm 5074 (parameter manual B-63530EN 250). With `T01T02M06` a Fanuc would therefore load the **next** tool: nobody writes this for a Fanuc.
- A G code that is not in the list stops with alarm PS0010 (FAN-1 63).

The proof from our own data: the 88 fixture files under `tests/fixtures/nc/`, none of them for a Mazak, were searched with comments left out.

### 9.1 Decisive alone

**Corrected when the profile was written (2026-12-25).** Three rows of this table did not hold, and the profile does not use them:

- **Two `T` words and `M06` in one block** is not Mazak's alone. Fanuc mill-turn machines write it too (`T1205 T1310 M6`, see [dialects.md](../../user/dialects.md)), and one of the shipped Fanuc fixtures has it.
- **`G06.1`** is a Fanuc code as well: spline interpolation on the 15i and the 16i/18i-MB.
- **`G61.1` and `G61.2`** are doubtful: another control family that follows Fanuc's format is reported to have them, and its manual is not in the knowledge base.

The profile's markers are `G92.5` with `R`, `I`, `J` or `K`, `G34.1` with `I` and `K`, and `G71.1` with `Q`. A Mazak program without one of them opens as Fanuc, which is what plan decision 1 wants.

| Marker | Example | Why | Fixture lines |
|---|---|---|---|
| Two `T` words and `M06` in one block, `M06` behind or in front | `T01T00M06`, `T1T2M6`, `T10.01 T11 M6`, `M6T7T8` | see above; normal in the Mazak samples and in the control's own output | 0 (against 48 lines with one `T` and `M06`) |
| `G61.1` | `G61.1`, `G61.1 R0.01` | not in the Fanuc list, not in the shipped data ([syntax-fanuc.md](syntax-fanuc.md) §4.2 names it only to say that); in the knowledge base only Mazak manuals have it | 0 |
| `G61.2`, `G92.5`, `G34.1`, `G71.1`, `G06.1` | `G92.5 X0 Y0 R30.` | not in the Fanuc list. SG-op 613 itself names `G92.5` as Mazak's own | 0 each |

SG-op 613 also lists what has to be edited before a converted program runs on another make of machine; the `M6T_T_` form and `G61.1` are on that list.

Suggested patterns (not yet tried in the profile): `T\d+(?:\.\d+)?\s*T\d+(?:\.\d+)?\s*M0*6(?!\d)`, `M0*6\s*T\d+(?:\.\d+)?\s*T\d`, `G(?:61\.[12]|92\.5|34\.1|71\.1|0?6\.1)(?!\d)`, each with "no letter in front".

Limit: one other control family that follows Fanuc's format has no manual in the knowledge base. Whether it writes `G61.1`, `G34.1` or `G06.1` as well could not be checked **(verify)**. The two `T` words are the safest marker.

### 9.2 Only together with another marker

| Marker | Why not alone | Fixture lines |
|---|---|---|
| `T` with a decimal point | a typing mistake elsewhere; rare | 0 |
| `G05 P2` | Fanuc has `G05` with other `P` values; `P2` was not found there | 0 |
| `M98 … H_` | Brother writes `M98 P H L` too (S500X1 programming manual 255) | 0 |
| `M998`, `M999`, `M821`–`M830` | any builder may use such M numbers | 0 |
| `G84`/`G74` with `H` | not in the Fanuc words, but a leftover `H` is possible | 0 |
| `G12.1 P2`, `G43 P1` | SG-op 613 names both as forms to rewrite for other machines; turning machines only | 0 (`G12.1 P`) |
| A cycle with `L0` | older Fanuc formats repeat with `L` | 0 |
| `G72.1` with `Z R Q` and no `P` | a Fanuc `G72.1` needs `P` (copy a figure) | 0 |
| `,K` behind a move | not checked against every Fanuc option | 0 |
| `G31.1`–`G31.3`, `G82.2`, `G130`, `G137` | not in the Fanuc list, but typical numbers for shop macros | 0 |
| `G136` | the same, and **Okuma** uses it | 10 (all Okuma) |
| `DO4` or higher | Fanuc allows 1 to 3 | 0 |
| `(12-3-1)`: unit comments with two hyphens | written by the control in converted programs (SG-op 612-618), only there | 0 |
| `M98 <…-SUB>` | the same | 0 |

### 9.3 Useless

- `%`, `O` + number, `<NAME>`: the same on a Fanuc (2 fixture lines `M98 <NAME>`, both Fanuc lathe).
- `G54.2`: the Fanuc 30i-B has it for the same purpose (FAN-2 27), Brother too. 0 fixture lines, but no proof.
- `G45`–`G48`, `G60`, `G27`, `G37`, `G38`, `G39`, `G07`, `G10.9`, `G81.1`, `G41.1`: in the Fanuc list with the same function.
- `G02.1`, `G35`, `G36`, `G72.1` alone, `G75`, `G77`–`G79`: in the Fanuc list with another function. `G75` has 23 fixture lines (Sinumerik), `G77` 4 and `G78` 3 (lathes).
- Header comments: no manual shows a fixed header. Comments such as `(DRL D6.8)` behind a block number stand in the samples (SG 644-646), but every CAM system writes the like. The words "MAZAK" or "MAZATROL" in a comment occur 0 times in the fixtures; a post may write the machine name, so they can add a little weight.

A plain program without any of this cannot be told from a Fanuc program. Then the Fanuc profile stays the right answer, and the folder or machine setting decides.

---

## 10. Templates worth shipping

Words in the order of the manual. "R" replaces an inherited template (a child cannot remove one): the inherited text would be wrong here.

| # | Form | Purpose | Page |
|---|---|---|---|
| 1 R | `T_ T_ M06` | Tool change with next tool (replaces `tool-change`) | SG 163, M2 408 |
| 2 | `T00 T00 M06` | Empty the spindle | SG 642-643 |
| 3 | `G43 Z_ H_` | Length offset | M2 143-144 |
| 4 | `G43.4 X_ Y_ Z_ B_ C_ H_` | Tool tip point control, rotary positions | M2 445-447 |
| 5 | `G43.5 X_ Y_ Z_ I_ J_ K_ H_` | Tool tip point control, vector | M2 445-447 |
| 6 R | `G84 X_ Y_ R_ Z_ P_ F_ H_` | Tapping right (replaces `tapping`, which starts with `M29`) | M2 244, 249 |
| 7 R | `G74 X_ Y_ R_ Z_ P_ F_ H_` | Tapping left (replaces `tapping-left`) | M2 236, 248 |
| 8 | `G84.2 X_ Y_ R_ Z_ P_ F_` | Synchronous tapping | M2 250-251 |
| 9 | `G71.1 X_ Y_ R_ Z_ Q_ F_` | Chamfer round a hole | M2 233-234 |
| 10 | `G77 X_ Y_ R_ Z_ P_ Q_ F_` | Spot facing from behind | M2 239 |
| 11 | `G81 R_ Z_ F_ L0` + `G34.1 X_ Y_ I_ J_ K_` | Bolt circle | M2 224 |
| 12 | `G35 X_ Y_ I_ J_ K_` | Holes on a line | M2 225 |
| 13 | `G36 X_ Y_ I_ J_ P_ K_` | Holes on an arc | M2 226 |
| 14 | `G37.1 X_ Y_ I_ P_ J_ K_` | Holes on a grid | M2 227-228 |
| 15 R | `M98 P_ H_ L_` | Subprogram call (replaces `subprogram-call`, which packs the repeat into `P`) | M2 269-273 |
| 16 | `M98 <NAME> L_` | Subprogram call by name | M2 269-273 |
| 17 | `M98 H_ L_` | Part of the same program | M2 269-273 |
| 18 | `M998 <NAME> Q_` | Go on with another program | M2 276-277 |
| 19 | `G05 P2` … `G05 P0` | High-speed mode | M2 414-418 |
| 20 | `G61.1 R_` … `G64` | Geometry compensation with tolerance | M2 120-124 |
| 21 | `M821` … `M830` | Machining quality | M2 407-408 |
| 22 | `G54.2 P_` … `G54.2 P0` | Dynamic offset | M2 433-438 |
| 23 | `G92.5 X_ Y_ R_` … `G92.5 R0` | Turn the work coordinate system | M2 363-376 |
| 24 | `G68.2 P1 Q123 X_ Y_ Z_ I_ J_ K_`, `G53.1 P_` … `G69` | Inclined plane, roll/pitch/yaw | M2 474-484 |
| 25 | `G02 X_ Y_ Z_ R_ P_ F_` | Helix with several turns | M2 101-102 |
| 26 | `G43 H_`, `G37 Z_ R_ D_ F_` | Measure the tool length | M2 427-431 |
| 27 | `G92 S_ Q_` | Spindle speed limits | M2 135-136 |

`G61.1` and `M821`–`M830` depend on options; the template text should say so.

---

## 11. What turning on a multi-tasking machine would add

For plan question 5; nothing of this belongs into the milling child.

- **G-code series T and M** (MX 34-37): the same function has two numbers. In series M, which keeps the milling numbers, the turning codes move up by 200: `G270`–`G276` for the lathe cycles `G70`–`G76`, `G283`–`G289` for hole cycles, `G290`, `G292`, `G294` for the single cycles. The SmoothG list (SG 39-42) follows this numbering.
- Turning cycles with contour references `P`/`Q` (SG 291-333), threading `G32`/`G33`, `G01.1` threads with the C axis, `G96`/`G97` with `G92 S Q R`.
- `G43 P1` for turning tools (SG 165-168); diameter/radius input `G10.9 X1`/`X0` (SG 52-53).
- Orbit turning `G148`/`G149`, hob milling `G114.3`/`G113`, polygon turning `G51.2`/`G50.2` (SG 630-632, 501, 40).
- Several systems: `G109` system choice, `G110`/`G111` cross machining, `G112` M output to the other system (F640 34; M2 489-512), waiting codes `M950`–`M997` (MX 468).
- M codes 200 and up for the turning spindle, 300 and up for the second one (F640 35-36).
- F640's table-turning option on a machining centre: `M144`–`M146` (F640 475), and a fixed-point macro whose G number is set by a parameter (F640 477-478).

Whether a program is series T or M is not written in it, so this would be a profile of its own.

---

## 12. Open questions (verify list)

1. No machining-centre manual for SmoothG/SmoothX at hand: is the M2 list still complete there?
2. Is there a program number line in files that come from a control storing by name, or is the file name all?
3. Four-digit `T` read as tool + offset (M2 137) against two `T` words in the samples: which holds on a machining centre with a magazine?
4. Bare `M06` after `T1T2M06`: does it load tool 2?
5. `G15`/`G16` outside polar interpolation on a machining centre.
6. `/1`–`/9` on Matrix 2 and Smooth.
7. `ASIN`, `POW`, `IF … THEN` in macros.
8. `L0` or `K0` for "store the cycle only" on SmoothG.
9. `G10.1` and `G61.4`: named once, not described.
10. The 15 G codes, `M29` and `M198` of §5.3: is a Fanuc-style program that has them refused?
11. Does the control family without a manual here (§9.1) write `G61.1`, `G34.1`, `G06.1`?
12. Which settings of §2.2 (step, point-less numbers) and §3.4 (offsets from tool data) the owner's or a typical user's machine has. They change the default of the number preset and of any `G43` check.
13. A real, public Mazak program for the fixtures: there is none under `tests/fixtures/nc/` yet, so the markers are proven only against false hits, not for finding a Mazak file.
