# Fagor CNC 8065 / 8070: syntax notes

The note for the Fagor part of step D7.7 of the [plan for more dialects](../more-dialects.md#d77-the-manuals-of-2026-12-26): the text language of the Fagor CNC 8065, with what is known about the CNC 8070. It replaces the old finding "no profile, there is no programming manual".

**In one paragraph.** A Fagor program looks like ISO code with a second language woven into it: `#` statements, `$` flow control, `V.` variables, `P` parameters written straight behind an address (`XP1`), axis words with `=` (`X2=40`) and both `( )` and `;` as comments. The new manual describes this language completely, with one exception: **the words of the canned cycles are in another manual**, which we have only for the 8070 milling cycles. The recommendation is a **syntax family of its own in the editor**, read by the **existing lexer** with a few new rules, a **milling profile first**, and **no command that changes or computes positions in the first version** (§9, §10).

**How to read the sources.** `[8065 32]` means PDF page 32 of the manual with the short name `8065` in §1. Where the printed page differs, §1 gives the shift. Every example line in this note is our own.

**(verify)** marks what the manuals contradict or only imply. Do not turn such a point into an entry, a check, a template or a rewriting rule without a second source. **Not stated** means that no manual we have says it.

**Built (2026-12-26):** the first version, milling, as `fagor-8065` (cut 1 of §10.2 with Renumber). What it does and what it refuses is in the [user guide](../../user/dialects.md#fagor-cnc-8065-and-8070); where each code entry comes from is in §12. Nothing was tried on a control or on a real program.

---

## 1. Scope and sources

| Short name | Manual | Pages | What it gives |
|---|---|---|---|
| `8065` | CNC 8065, Programming manual, Ref. 1309 | 738, PDF page = printed page | The language. The main source |
| `EX` | CNC 8070, Examples manual (M model), Ref. 0402 | 102, PDF page = printed page + 6 in the chapters | Real spelling of older 8070 programs |
| `Q` | CNC 8070, Quick reference, Ref. 0706, software 03.1x | 44, PDF page = printed page + 2 | G and M lists, words of the mill **and** lathe cycles |
| `CY` | CNC 8070, Canned cycles (milling model), Ref. 0809, up to software V4.00 | 166, PDF page = printed page + 10 | The mill cycles in full |
| `ER` | CNC 8070, Error solution manual, Ref. 0804 | 162, PDF pages given | What the control refuses |

### 1.1 Which controls

| Control | Evidence | Verdict |
|---|---|---|
| **8065 M** (mill) and **8065 T** (lathe) | The manual names both, with 1 to 4 channels, 3 to 28 axes, 1 to 4 spindles `[8065 9–11]`, software V04.21 to V04.27 `[8065 15–16]` | Valid |
| **Mill-turn machines** (M-T, T-M) | An option of the two larger models `[8065 10–11]` | The language is valid; which cycle set a file means is open (§6.4) |
| **8070** | No programming manual. `Q`, `CY`, `ER` and `EX` show the same G and M numbers, the same `#`, `$` and `V.` forms and the same block rules (§7). The 8065 manual itself prints 8070 folder names in its call examples `[8065 219–225, 229, 233]` | Same language, older state. A smaller set of functions (§7) |
| **8060** | The number does not occur in the 8065 manual, and there is no 8060 document in the knowledge base | **Nothing is proved.** gEdit must not name it |
| **8055 language** | The editor of the 8065 can be switched to the 8055 language, which this manual says is another product with other rules and does not describe `[8065 27, 228]` | **Not covered.** A file from an 8065 may be written in it (§8.4) |

### 1.2 What is not covered

- **The words of the canned cycles on the 8065.** The G list names the cycles `[8065 38–39]` and refers to another manual for everything without a chapter number `[8065 36]`. §6 therefore stands on 8070 sources.
- **Bore and thread milling `G210`, `G211`, `G212`:** named `[8065 38]`, no words in any source.
- **Machine builder's codes:** `G180`–`G189`, `G380`–`G399`, and any M or T function with a subroutine (§5.4).
- **No real program.** None is in the repository, and none is known.

---

## 2. Program text

### 2.1 Files, headers and ends

```text
%L DRILL4
G81 Z2 I-12
NR0 X0 Y0
G91 X25 NR3
G90 G80
M29
%PLATE7
G71 G90 G54
T4 D1
M6
S2400 M3 F320
G0 X10 Y10 Z30
LL DRILL4
G0 Z100
M30
```

| Item | Rule |
|---|---|
| Order in a file | Local subroutines first, then the body of the program `[8065 28–30]` |
| Program header | `%` and a name. Needed only when the file holds local subroutines, otherwise optional `[8065 29]`. The 8070 examples start without it `[EX 59, 61, 87]` |
| Header and file name | Independent of each other `[8065 29]` |
| Local subroutine | `%L`, a blank, the name. Always needed `[8065 217]` |
| Global subroutine | A file of its own. Its header is optional and looks like a program header; the **call uses the file name** `[8065 217]` |
| Names | Up to 14 capital or small letters and digits, no blanks `[8065 29, 217]`. **Contradiction:** the manual prints headers with a point and with an underscore itself `[8065 224, 349]`, and the 8070 error list only forbids blanks and a few signs `[ER 143]`. Read any run without a blank; behind the name only a comment may stand `[ER 143]` |
| End of the program | `M02` or `M30`, equal. May be missing: the control warns, and spindle and start conditions stay as they are `[8065 29]`. The 8070 list has an error for it `[ER 46]` |
| End of a subroutine | `M17`, `M29` or `#RET`; one of them is needed `[8065 217]`. Also `#RETDSBLK` `[8065 224]` |
| After `M30` | Blocks may follow and be used by `#RPT` `[8065 346–347]` |
| File extension | **Not stated as a rule.** Seen: `.nc` in calls `[8065 219–225, 233]`, `.fst` for a subroutine kept in memory `[8065 216]`, `.mod` for a program that may be changed while interrupted `[8065 15]` |
| Path length | 120 characters `[ER 29–30, 50]` |

**For gEdit:** a file can hold several named parts and the main program is the **last** one. A subroutine that is called must stand above its caller `[8065 30, 215]`. The Program Map, "go to start" and the end checks must not take the first `%` as the main program.

### 2.2 Blocks

| Item | Rule |
|---|---|
| Two kinds | A block is either ISO or high-level; the two are not mixed `[8065 31]`. Printed exceptions: `G201 #AXIS [X]` `[8065 160]`, and `#MCS X30 Y30`, where the statement carries axis words `[8065 76]`. Parameters are assigned in front of a macro in one example `[8065 344]` |
| Order of the words | Free, except skip sign and jump target, which come first `[8065 32]`. **Four functions break this** (§2.6) |
| One per block | One `#` statement, one `$` statement `[8065 34]`. `$GOTO` may follow `$IF` on the line `[8065 359]` |
| Several assignments | Allowed on one line, separated by a blank: `P1=4 P2=P1*2` (shown `[8065 46, 49; EX 93–101]`) |
| Skip | `/` at the start, read when the block is prepared `[8065 32, 34]`. No numbered levels are described |
| Empty lines | Allowed `[8065 31]` |
| Line continuation | **Not stated.** Nothing in the manual shows a block on two lines |
| Block length | **Not stated** for a program line. Partial limits: 128 characters inside `#EXBLK` `[ER 41]`, 140 in a macro `[8065 344]`, 5000 to 5100 in a condition `[ER 28]` |
| Upper and lower case | Names may hold both `[8065 29, 32, 217]`. Whether two names that differ only in case are the same, and whether `g1 x10` is accepted: **not stated** |
| Blanks | Allowed between letter, sign and number `[8065 32]`; not needed: `G90G42` `[EX 90]` |
| End of a block, tape mark | None. A single `%` line does not exist |

### 2.3 Block numbers and labels

This is the point where Fagor differs most from every shipped dialect.

| Form | Meaning |
|---|---|
| `N40` | A number without effect. May stand **anywhere** in the block, also behind other words `[8065 32]` |
| `N40:` | A **jump target**. At the start of the block, best alone, but content may follow `[8065 32, 346]` |
| `[HOLES]` | A named target, up to 14 letters and digits, at the start `[8065 32]`; the 8070 list says 15 `[ER 42]` |
| `N40: [HOLES]` | Both in one block are allowed `[8065 32]` |

- The range is 0 to 4294967295 `[8065 32]`; one 8070 entry gives 2147483646 `[ER 21]`.
- Numbers need no order `[8065 32]`.
- **The same number may exist with and without the colon.** The manual prints a repeat block numbered `N10` directly above the target `N10:` `[8065 346]`. The number alone does not say which block is meant.
- An 8070 example uses a repeat target **without** the colon `[EX 59]`, against the rule. A tool must accept it when reading and must not rely on the colon.
- The 8070 list allows 128 labels of each kind in a program and refuses a label that exists twice `[ER 42]`. Whether the 8065 has the same limit: not stated.

### 2.4 Comments

| Form | Rule `[8065 44]` |
|---|---|
| `( text )` | Anywhere in the block, several per block |
| `; text` | To the end of the line, or a line of its own |
| `#COMMENT BEGIN` … `#COMMENT END` | Everything between the two blocks, over any number of lines |

Nested brackets: not stated. An unpaired `#COMMENT` is an error `[ER 35]`.

The third form matters: the text between the two blocks can look like code (`P1 : width of the slot`). No shipped dialect has a comment over several lines, and the reader keeps no such state today (§9.1, §9.3).

### 2.5 Numbers and expressions

- Millimetres with 5 digits before and 4 after the point, inches with 4 and 5 `[8065 32]`. A sign is optional `[8065 32]`.
- A number without a point is a whole value; nothing in the manual speaks of input increments.
- `$4A` is a hexadecimal constant `[8065 45]`. The `$` is therefore not always a flow word.
- Every number may be a parameter, a variable or an expression `[8065 32]`: `XP12`, `Z-P3`, `X[P1*2]`, `GP0`, `SP10`, `MP4` `[8065 46; EX 93–101]`. **Even the number of a G or M function can be a parameter.** Such a block has no known meaning for a tool.
- **`G160` to `G165` take ranges as decimals:** `Q10.013` means the points 10 to 13 `[CY 48]`. Such a number must never be rounded, scaled or reformatted.

### 2.6 Order inside a block

The manual gives no complete order of execution. What it says:

| What | When |
|---|---|
| Zero offset, mirror, acceleration and jerk values | Before the move of the same block `[8065 82, 99, 101, 178–181]` |
| `H` functions | At the start of the block `[8065 112]` |
| `M` functions | Before or after the move, by the builder's M table; an M that is not in the table comes before `[8065 110]` |
| `M` with a subroutine | At the end of the block `[ER 47]` |
| `#MCALL` and `MG180` | After every move `[8065 221, 226]` |

**Where the order of the words changes the meaning:**

1. `G72 S2` scales by 2. `S2 G72` sets a speed of 2 and switches scaling off `[8065 184]`.
2. Words **behind** `G180` to `G189` and `G380` to `G399` are parameters: `G1 X50 F400 G180 A2` moves, `G180 G1 X50 F400` does not `[8065 226–227]`.
3. In a cycle block the words **before** the cycle number are move, feed and speed; the words behind it belong to the cycle `[CY 14–15]`. Nothing may follow the cycle words `[ER 47]`.
4. `#PCALL` and `#MCALL` take the letters behind the name as parameters: `#PCALL A.NC X12` moves nothing `[8065 220–221]`.

---

## 3. Words

### 3.1 Axes

- A letter of `X Y Z U V W A B C`, alone or with a digit 1 to 9. **With a digit the `=` is required:** `X2=81.5` `[8065 35]`.
- Up to 28 axes `[8065 9]`.
- `?1 = 20` addresses the first axis of the channel, whatever its name `[8065 35]`. The 8070 error list writes these as `@1` `[ER 34, 140]`.
- An axis may stand once per block `[ER 26]`.
- `#RENAME AX [X,X1]` gives an axis another name `[8065 322–329]`.
- `R1=` is an arc radius, not an axis `[8065 139]`.

### 3.2 Other addresses

| Word | Meaning |
|---|---|
| `F` | Feed: seconds under `G93`, per minute under `G94`, per turn under `G95` `[8065 91–93]`. In a `G36` or `G39` block it is the feed of the corner only `[8065 173, 175]` |
| `S`, `S1=` … `S9=` | Speed of a spindle, several per block `[8065 33, 104]`. Other meanings: §3.5 |
| `T` | Tool, 0 to 4294967295 (another page says …294) `[8065 33, 105]`. On the mill the change needs `M06`; on the lathe `T` changes the tool `[8065 105–106]`. `POS24` and `MZ1` may stand beside it: place and magazine `[8065 106]` |
| `D` | Offset of the tool. After a change `D1` is taken without being written; `D0` switches it off `[8065 108–109]`. A `D` written while the next tool is only being prepared acts on the tool in the spindle `[8065 109]` |
| `M` | 0 to 65535 `[8065 33]`, up to 7 per block `[8065 110]`; for the 8070 one entry says 14 from V2.00, another 7 `[ER 47–48, 144]` |
| `H` | 0 to 65535, up to 7 per block, a signal to the machine `[8065 33, 112]`. **Not a tool length offset** |
| `NR` | Repeats a block with a move. `NR0` moves without running the modal cycle or subroutine `[8065 33, 227]` |
| `I J K` | Arc centre, tied to the first, second and third axis of the channel `[8065 138]`; under `G20` to the plane `[8065 138]`; pitch in `G33` `[8065 152]`; rotation centre in `G73`; polar origin in `G30` |
| `R`, `Q` | Radius and angle in polar form `[8065 65]`; `R` is the arc radius with Cartesian end points `[8065 139]`; `Q` the start angle in `G33` `[8065 153]` and the angle in `G73` |

A block holds each of `T`, `D`, `F` once, `S` once per spindle `[ER 24–25]`.

### 3.3 G functions, with groups and start state

No G function has a decimal number, and none is written with a point. Two are written with `=`: `G159=7` `[8065 81]` and `G263=30` `[8065 139]`.

"Start" is the state after power-on, `M30` and reset. *Parameter* means the machine builder chose it.

| Group | Functions | Start |
|---|---|---|
| Motion, modal | `G00` `G01` `G02` `G03`, `G33` constant pitch thread, `G63` rigid tap | *Parameter:* `G00` or `G01` `[8065 132, 158]` |
| Arc, block only | `G06` absolute centre, `G08` tangent to the last move, `G09` through three points, `G31` polar origin moves to the centre | – |
| Arc, modal | `G261`/`G262` centre absolute or from the start point; `G263=` (or `R1=`) radius for the following arcs; `G264`/`G265` centre correction off or on | `G262`, `G265` `[8065 145–146]` |
| Corner, modal | `G05` rounded, `G07` square, `G50` half | *Parameter* `[8065 165–166]` |
| Corner, block only | `G60`, `G61` | – |
| Corner elements, block only | `G36` radius, `G39` chamfer, `G37` tangential entry, `G38` tangential exit, value in `I` `[8065 172–177]` | – |
| Mirror | `G11` X, `G12` Y, `G13` Z, `G14` named axes, `G10` off. They **add up** `[8065 178–181]` | `G10`; after `M30` by *parameter* `[8065 15, 179]` |
| Plane | `G17` XY, `G18` ZX, `G19` YZ, `G20` any | *Parameter* on the mill; always `G18` on some lathes `[8065 68–70]` |
| Polar origin | `G30` | Part zero `[8065 88–89]` |
| Radius compensation | `G40` `G41` `G42` | `G40` `[8065 193]` |
| Compensation behaviour | `G136`/`G137` corner by arc or lines; `G138`/`G139` direct or indirect start | *Parameter*; `G139` `[8065 197, 199]` |
| Origins, kept after power-off | `G54`–`G59`, `G159=1`…`99`, `G92` preset; `G53` cancels | The last one `[8065 81–87]` |
| Origins, added | `G158` additional offset (alone: off), `G157` leaves axes out | Off `[8065 84–86]` |
| Units | `G70` inch, `G71` mm | *Parameter* `[8065 59]` |
| Dimensions | `G90` absolute, `G91` incremental | *Parameter* `[8065 60]` |
| Diameter | `G151` diameter, `G152` radius | `G151` when a machine parameter of the axis says so `[8065 63]` |
| Scale, rotation | `G72` with `S`, `G73` with `Q I J` | Off `[8065 182–184]` |
| Feed | `G93` seconds, `G94` per minute, `G95` per turn | *Parameter:* `G94` or `G95` `[8065 93]` |
| Feed behaviour | `G108` `G109` `G193` blending; `G196`/`G197` feed at the contact point or the tool centre; `G266` override 100 % in the block | `G108`, `G197` `[8065 94–98]` |
| Speed | `G96` cutting speed, `G97` turns; `G192` limit | `G97` at power-on. After `M30` the last one stays `[8065 119]`. `G192` stays after `M30`, off at power-on `[8065 118]` |
| Percentages | `G130` `G131` acceleration, `G132` `G133` jerk, `G134` `G135` feed forward | 100 % `[8065 99–103]` |
| Machine | `G04` dwell, `G74` reference, `G112` parameter set, `G170` `G171` Hirth axis, `G174` machine coordinate, `G198` `G199` travel limits, `G200` `G201` `G202` manual moves, `G45` `G145` tangential axis | see §3.4 |
| Probing | `G100` `G101` `G102` `G103` `G104` | `G102` not stated as start |
| Mill cycles | `G80`–`G88`, `G98` `G99`, `G160`–`G165`, `G210`–`G212` | `G80`, `G98` `[CY 14]` |
| Lathe cycles | `G66` `G68` `G69` `G81`–`G89` `G160`–`G163` | None is modal `[8065 39]` |

The list is `[8065 36–39]`. Pairs of one group may not stand in one block; the 8070 list names them one by one and includes `G90` with `G91`, `G70` with `G71` and the cycle numbers `[ER 22–23]`.

**No per-word incremental form is described.** There is no `XI`, `IX` or `IC( )`; only `G90` and `G91`.

**One slip in the manual:** one sentence says `G59` with a number selects an offset; the examples beside it use `G159=` `[8065 81]`. `G59` alone is the sixth offset.

### 3.4 Axis words that are not positions

A reader that takes every `X` for a target is wrong here:

| Block | What the axis word is |
|---|---|
| `G92 X0` | The new value of the present position `[8065 80]` |
| `G158 X10`, `G157 X` | An offset; an axis name `[8065 84–86]` |
| `G14 X-1` | Mirror on, `1` off `[8065 178–181]` |
| `G20 X1 Z2 Y3` | The role of the axis in the plane `[8065 71]` |
| `G74 X1 Y2` | The order of the reference moves `[8065 57]` |
| `G112 X2` | A parameter set `[8065 190]` |
| `G130`, `G132`, `G134`, `G135` | A percentage `[8065 99–103]` |
| `G170`, `G171`, `G45`, `G145` | An axis name `[8065 189, 253–259]` |
| `G174 X100` | A machine coordinate `[8065 78]` |
| `G198`, `G199` | A travel limit `[8065 188]` |

The trap in the other direction: in `G131 80 X50` the bare number is the percentage and `X50` **is a move** `[8065 99, 101]`.

### 3.5 What `S` and `M` belong to

| Form | Meaning |
|---|---|
| `S1200`, `S1=500 S2=900` | Speeds of the spindles `S`, `S1`, `S2` |
| `S` under `G96` | Metres or feet per minute, master spindle only `[8065 119]` |
| `S` with `G192` | The speed limit `[8065 118]` |
| `S` in a block with `M19` | **An angle.** `S` in a later block without `M19` is a speed again, even while `M19` is active `[8065 124]` |
| `S.POS=60`, `S1.POS=60` | The speed of the orientation `[8065 129]` |
| `S` behind `G72` | A scale factor `[8065 184]` |
| `S` with `G112`, `G130`, `G132`, `G174` | Data for the spindle as an axis `[8065 78, 99, 101, 190]` |
| `S` in `G160`–`G165` (mill) | A point to leave out `[CY 48]` |
| `S` in `G66`, `G68`, `G69` (lathe) | The **label number** where the contour starts `[Q 20]` |
| `S-200` | Only with `G63`: tap in the other direction `[8065 157; ER 141]` |

**M functions of the control** `[8065 40]`: `M00` `M01` `M02` `M03` `M04` `M05` `M06` `M17` `M19` `M29` `M30` `M41`–`M44`. No coolant function is listed; `M8` appears only in examples. Everything else belongs to the machine.

**Which spindle:** the name behind a point decides: `M3.S`, `M4.S2`, `M5.S1`, `M19.S4`, `M41.S` `[8065 120–126]`. Without it `[8065 130]`:

- `M3`, `M4`: every spindle whose `S` stands in the block and has no other M; without such an `S` the master spindle.
- `M19`: the spindles whose `S` stands in the block; alone the master spindle at 0 degrees `[8065 124]`. One 8070 entry demands the angle `[ER 19]`.
- `M5`: the master spindle.
- `M41`–`M44`: one page says the master spindle `[8065 130]`, another all spindles of the block `[8065 122]`. **(verify)**

`#MASTER S2` changes the master spindle `[8065 116]`.

### 3.6 Taps and threads outside cycles

- **`G63`** is modal. The pitch is **feed divided by speed**, with the values that are active; the sign of `S` gives the direction; an `S` in the block stays active afterwards `[8065 157–158]`. The way out is a second block with the opposite sign. `M3`, `M4`, `M5`, `M19` end it.
- One 8070 entry forbids `G63` under `G95` `[ER 37]`; the 8065 manual does not mention it.
- **`G33`** takes the pitch in `I`, `J`, `K` and the start angle in `Q1=` `[8065 152–153]`. Its speed is `S`, its pitch does not come from `F`.

---

## 4. The high-level language

### 4.1 Parameters, variables, expressions

- `P0`–`P99` local, `P100`–`P9999` global, `P10000`–`P19999` shared by all channels; the borders are machine parameters `[8065 46; ER 46–47]`. `P[P1]` is an indirect parameter `[8065 46]`.
- In a call, the letters `A` to `Z` stand for `P0` to `P25` `[8065 220, 226]`.
- User variables: `V.P.name` for the program, `V.S.name` for longer `[8065 45]`. `#DELETE` removes them.
- System variables start with `V.` and one of `A C E G MPA MPG MPK MPM MPMAN MTB P PLC S SP TM` `[8065 370–374]`. With a channel: `V.[2].G.…` `[8065 373]`. The axis or spindle follows behind the last point: `V.A.ORGT[1].X` `[8065 81, 371]`.
- **A variable can change how the program is read:** `V.A.ORGT[1].X=20` writes the zero offset table `[8065 81]`, `V.G.FIX=1` switches to another fixture `[8065 79]`, `V.C.Z=5` changes a word of the active cycle `[CY 18; 8065 687–690]`.
- Operators `+ - * / MOD **`, assignment `= += -= *= /=`, comparison `== != < <= > >=`, bits `& | ^ INV[ ]` `[8065 47]`. In a condition `*` is "and", `+` is "or" `[8065 47]`.
- Functions `SIN COS TAN ASIN ACOS ATAN ARG ABS SQR SQRT LOG LN EXP DEXP INT FRACT ROUND FUP EXIST`, brackets are square `[8065 48–49]`. A blank before the bracket occurs: `COS [P1]` `[EX 93]`.
- Text stands in `" "`; inside it `\"`, `%%` and `%D` are special `[8065 312–316]`.

### 4.2 Flow control

`$GOTO`, `$IF` `$ELSEIF` `$ELSE` `$ENDIF`, `$SWITCH` `$CASE` `$BREAK` `$DEFAULT` `$ENDSWITCH`, `$FOR` `$CONTINUE` `$ENDFOR`, `$WHILE` `$ENDWHILE`, `$DO` `$ENDDO` `[8065 359–365]`.

```text
$FOR P1=1,8,1
G73 Q45
LL SLOT
$ENDFOR
$IF P5>2 $GOTO N90
$GOTO [HOLES]
N90:
```

- `$GOTO` takes `N90`, `N90:`, `N` with an expression, or `[NAME]`; forward or backward, inside the same program or subroutine, not into another `$` block `[8065 359]`.
- `$IF … $GOTO …` has **no** `$ENDIF` `[8065 360]`. A pair check that wants one is wrong.
- `$FOR` has start, end, step, separated by commas `[8065 363]`.

### 4.3 Macros

`#DEF "HOME"="G0 Z100"` stores a text; `"HOME"` in a later block means that text `[8065 344]`. A macro may hold a part of a block (`"START" F450`) or another macro. The table holds 50 macros and is **kept for the next programs** until power-off or `#INIT MACROTAB` `[8065 344–345]`.

So a block may contain moves, speeds and codes that are nowhere in the file. Text in quotes behind a `#MSG`, `#EXEC`, `#PATH`, `#ERROR` or `#WARNING` is a text; text in quotes **outside** a statement is code.

### 4.4 The `#` statements

| Purpose | Statements |
|---|---|
| Calls (§5) | `#CALL` `#PCALL` `#MCALL` `#MDOFF` `#PATH` `#RET` `#RETDSBLK` `#REPOS` `#ABORT` `#EXEC` `#EXBLK` `#RPT` |
| Channels (§5.6) | `#MEET` `#WAIT` `#SIGNAL` `#CLEAR` `#WAIT FOR` `#FLUSH` |
| Coordinates (§4.5) | `#MCS` `#MCS ON/OFF` `#CS` `#ACS` `#KIN ID` `#RTCP` `#TLC` `#TOOL ORI` `#TOOL AX` `#SCALE` `#ANGAX` `#CAX` `#FACE` `#CYL` `#VIRTAX` |
| Axes and spindles | `#SET AX` `#CALL AX` `#FREE AX` `#RENAME AX` `#SET SP` `#CALL SP` `#FREE SP` `#RENAME SP` `#MASTER` `#PARK` `#UNPARK` `#LINK` `#UNLINK` `#SERVO` `#SYNC` `#TSYNC` `#UNSYNC` `#AXIS` |
| Moves without G code | `#MOVE ABS/ADD/INF` `#FOLLOW` `#CAM` `#POLY` `#SPLINE ON/OFF` `#ASPLINE` `#TANGCTRL` `#PROBE` |
| Tools | `#ROTATEMZ1` … `[8065 107]`: turns the turret and **may change the active tool** |
| Texts and stops | `#MSG` `#ERROR` `#WARNING` `#WARNINGSTOP` `#COMMENT` `#TIME` `#DSTOP` `#ESTOP` `#DFHOLD` `#EFHOLD` `#DSBLK` `#ESBLK` |
| Behaviour | `#HSC` `#CD` `#SLOPE` `#ROUNDPAR` `#SET OFFSET` `#CONTJOG` `#INCJOG` `#MPG` `#TANGFEED` `#DGWZ` `#PWMOUT` `#SWTOUT` `#TCAM` `#DEF` `#INIT MACROTAB` `#DELETE` |

The list is `[8065 41–43]`. **It is not complete for real files:** the conversational cycles are stored as `#POCKET2D BEGIN` and following lines `[EX 42]`, and `#LATHECY`, `#MILLCY` exist on mill-turn machines `[CY 11–12]`; both are in no list. A reader needs a rule for *any* `#NAME`, not only the list.

### 4.5 What changes how a later block is read

| Function | Effect on later blocks | Ends with |
|---|---|---|
| `G90` `G91` | Targets or distances. The text says "from the next block", the example shows it **in the same block** `[8065 60]` **(verify)** | the other one |
| `G70` `G71` | Inch or mm; the running feed is converted `[8065 59]` | the other one |
| `G151` `G152` | Diameter or radius, only for axes the builder allowed `[8065 63]`; `J` of an arc is a diameter too in one example `[8065 89]`. Travel limits stay radius `[8065 188]` | the other one |
| `G93` `G94` `G95`, `G96` `G97` | The unit of `F` and `S` | each other |
| `G30` | Polar moves count from here. Both `I` and `J` or none `[8065 88; ER 146]` | plane change |
| `G17`–`G20`, `#TOOL AX [Z+]` | Which axes make the plane, and which is the tool axis `[8065 67–73]`. A plane change also ends the rotation, the polar origin, the modal subroutine and the cycle | the next one |
| `G263=`, `R1=` | The radius for this and the following arcs. It may stand **before** the arc, in a block with `G01`; and after `G02 R1=50` a plain `X100` is another arc `[8065 139–140]` | an arc with a centre, a polar move |
| `G73` | Rotation. **A second `G73 Q30` adds 30 degrees** `[8065 182]` | `G73` alone, plane change, `M30` |
| `G11`–`G14` | Mirror; the mirror acts before the rotation, also on the centre of the rotation `[8065 182]` | `G10` |
| `G72`, `#SCALE [2]` | All axes of the channel `[8065 184]` | factor 0 or 1, `G72` alone |
| `G92`, `G54`…, `G159=`, `G158`, `V.G.FIX` | Origin | §3.3. Some stay after power-off |
| `#MCS` in a block, `#MCS ON` | Machine coordinates: no offset, mirror, rotation, scale or kinematics, own units `[8065 76–77]` | `#MCS OFF` |
| `#CS ON` `#ACS ON` | Inclined plane, up to 5 stored, may be combined, **kept after `M30` and reset**; after power-on by *parameter* `[8065 266–268]` | `#CS OFF` |
| `#RTCP ON`, `#TLC ON`, `#KIN ID` | Tool tip control; `#RTCP` is **kept after power-off** `[8065 265, 287]` | `#RTCP OFF` |
| `#FACE`, `#CYL` | `C` is programmed in mm; the control changes to radius and `G94` `[8065 242, 244]` | `#FACE OFF`, `#CYL OFF` |
| `#ANGAX ON` | An inclined axis is programmed as a straight one, kept after `M30` `[8065 247–250]` | `#ANGAX OFF` |
| `#RENAME AX`, `#CALL AX`, `#FREE AX`, `#SET AX` | Names and order of the axes; some also end mirror, rotation, scale and polar origin `[8065 322–329]` | – |
| `#MCALL`, `MG180` | Every later move also runs a subroutine `[8065 221, 226]` | `#MDOFF`, `G80` and others (§5.3) |

Several of these are active **before the program starts**, because they were left on by the program before (`#CS`, `#RTCP`, `#ANGAX`, `G92`, `G54`, `G96`). A program alone does not show them.

---

## 5. Subroutines, jumps, repeats, channels

### 5.1 Calls

| Form | Calls | Parameters |
|---|---|---|
| `LL SLOT` | A local subroutine `[8065 219]` | **(verify)**: the overview says no `[8065 218]`, the text of the command says yes `[8065 219]` |
| `L SLOT.NC`, with or without a path | A global subroutine `[8065 219]` | as above |
| `#CALL SLOT.NC` | Local or global; without a path the local one wins `[8065 219]` | as above |
| `#PCALL SLOT.NC A4.5 P11=2` | As `#CALL` `[8065 220]` | Yes |
| `#MCALL SLOT.NC A4.5` | As `#PCALL`, again after every move `[8065 221]` | Yes |
| `G183 P1=3 P2=8`, `G183 B3 C8` | The builder's subroutine `[8065 226]` | Yes |
| `MG183 …` | The same, modal `[8065 226]` | Yes |
| `#EXEC ["SLOT.NC"]` | The program as a subroutine; with a channel number: started there `[8065 233]` | No |

- Names and paths are written **without quotes** and may hold a drive letter, `\`, digits and a point. In `#EXEC` and `#PATH` they are quoted.
- Search order without a path: the folder of `#PATH`, the folder of the program, the folder of a machine parameter `[8065 218]`.
- 20 levels of calls, 7 levels of local parameters `[8065 215]`. The 8070 list allows 100 local subroutines in a program `[ER 29]`.

### 5.2 Repeats

`#RPT [N10,N20,3]` or `#RPT [[A],[B],3]` runs the part between two labels again; without a number once `[8065 346]`. The labels must differ, the last one stands alone, and both lie in the same program or subroutine, also after `M30`. When the program itself passes the part, it runs as well.

### 5.3 Modal subroutines

They end with `#MDOFF`, `G80`, a new plane, `G100`, another call, a canned cycle, a changed axis configuration, `M30` or reset `[8065 221, 227]`.

### 5.4 Functions with a subroutine behind them

The builder can put a subroutine behind `T`, `M6` and any other `M`, `G74`, `M3`–`M5`, `M19`, `M41`–`M44` `[8065 57, 105–106, 110, 130]`. A program check that says "M6 only changes the tool" cannot be sure of it.

### 5.5 Leaving a program

`#ABORT` with a label, a program name or `OFF` says where the control goes on when the operator cancels `[8065 236–237]`. It holds references to block numbers.

### 5.6 Channels

- **One program per channel.** They are separate files, or one program starts the others with `#EXEC ["CH2.NC",2]` `[8065 233]`. The manual prints them as separate programs with their own header side by side `[8065 349–350]`. A form with several channels in one file: not stated.
- `#EXBLK [G1 X30 F200, 2]` runs **one block** in another channel `[8065 235]`. Its words belong to the other channel.
- `#MEET [7,1,2]`: sets mark 7 of the own channel and waits until the named channels have it; then the mark is deleted. The own number may be written or left out `[8065 349]`.
- `#WAIT [7,3]`: waits for mark 7 of channel 3 and sets nothing. `#SIGNAL [7]` sets it and does not wait. `#CLEAR [7]` deletes it, `#CLEAR` all `[8065 349–350]`.
- 100 marks per channel, numbered 1 to 100. The marks of `#MEET` and those of `#WAIT` are different sets `[8065 348–350]`.

- `#WAIT`, `#MEET`, `#SIGNAL` and `#CLEAR` stand alone in their block, only a block label may be added; `#SIGNAL` and `#CLEAR` take a list of marks; the channel number is 1 to 4; a wait that names only its own channel does not wait `[ER 56–57]` (errors 1481 to 1487).

This fits the way gEdit handles channels in separate files (as for Siemens): `#MEET` is a meeting of all, `#SIGNAL` answers a `#WAIT`.

**Built (5d-49, 2026-12-28):** the preset `fagor-8065-2channel`. The rule for `#WAIT` says `answeredBy: "signal"`, so two `#WAIT` that name each other do not meet and a `#SIGNAL` answers no `#MEET`. A mark that a `#CLEAR` takes back is not followed.

---

## 6. Canned cycles

**The base is weaker here:** mill cycles from the 8070 manual `CY` and the word lists in `Q` `[Q 17–19]`, lathe cycles only from the word lists in `Q`. The 8065 manual confirms the names of the cycles and, by its cycle variables, some letters (`Z`, `I`, `K` of `G81`; `A X I K` of `G160`) `[8065 687–690]`.

### 6.1 The mill model

`Z` is the **reference height above the part**, not the depth. The depth is `I`. This is the opposite of what a Fanuc reader expects.

```text
G99 G0 X20 Y20 F180 S1400 M3 G81 Z2 I-14
X40
Y40 NR2
G80
```

| Cycle | Words | Source |
|---|---|---|
| `G81` drilling | `Z I K` | `[CY 20–21]` |
| `G82` drilling, changing peck | `Z I D B H C J K R L` | `[CY 22–24]` |
| `G83` deep hole, constant peck | `Z I J B K`: **`I` is the size of one peck, `J` the number of pecks** | `[CY 26–28]` |
| `G84` tap | `Z I K R J` | `[CY 29–30]` |
| `G85` reaming, `G86` boring | `Z I K`; `Z I K R` | `[CY 32, 34]` |
| `G87` rectangular pocket | `Z I D A J K M Q B C L H V` | `[CY 36–37]` |
| `G88` round pocket | `Z I D J B C L H V` | `[CY 41]` |
| `G160` line, `G161` rectangle, `G162` grid, `G163` circle, `G164` arc, `G165` chord | `A B X Y I J K C D F`, by cycle, and `P Q R S T U V` for points to leave out | `[CY 47–66; Q 34–36]` |

**Rules of the mill cycles**

- `G81`–`G88` are modal. The cycle runs at the point of its own block and **again after every block with a move**; `NR` repeats it, `NR0` moves without it `[CY 13]`.
- The motion function stays: after `G2` in front of the cycle the way to the next hole is an arc `[CY 15]`.
- `G98` goes back to the start height (the start state), `G99` to the reference height; both may change between the holes `[CY 14]`.
- Under `G90` `Z` and `I` count from part zero; under `G91` `Z` counts from the start height and `I` from the reference height `[CY 20]`.
- The word `Z` means the tool axis, whatever its name; with a numbered axis `G81 X2=2 I-8` `[CY 16–18]`.
- Cancelled by `G80`, another cycle, `M02`/`M30`, reset, `G74`, a new plane or tool axis `[CY 13–14]`.
- `G160`–`G165` are not modal and need an active cycle `[CY 47]`.
- **Words that lie to a reader:** in `G87` `M` is the kind of corner, in `G87` and `G88` `H` is the finishing feed and `V` the plunge feed `[CY 36–41]`; in `G163`–`G165` `F` is a feed (`G160`–`G162` have none), in `G160`–`G164` `S` and `T` are points.

### 6.2 The lathe model

The same numbers mean something else:

| Cycle | Meaning | Words `[Q 20–26]` |
|---|---|---|
| `G66` | Pattern repeat | `X Z I C A L M H S E P` |
| `G68`, `G69` | Roughing along X, along Z | `X Z C D L M K F H S E P` |
| `G81`, `G82` | Turning, facing, straight | `X Z Q R C D L M F H` |
| `G83` | Drilling, "tapping" in its name `[8065 39]` | **Words missing in the text we have** |
| `G84`, `G85` | Turning, facing **with arcs** | as `G81` with `I K` |
| `G86`, `G87` | Threading, along and on the face | `X Z Q R K I B E D L C J A W`; the pitch is `C` |
| `G88`, `G89` | Grooving | `X Z Q R C D K` |
| `G160`, `G161` | Drilling or tapping with the live tool, face and side | `X Z I B Q A J D K H C S R N` |
| `G162`, `G163` | Slots, side and face | `X Z L I Q A J D F S N` |

- None is modal `[8065 39]`.
- **`S` and `E` in `G66`, `G68`, `G69` are the block numbers of the first and last contour block, `P` a subroutine** `[Q 20]`. Renumbering without them destroys the program; scaling speeds would change the reference.
- The dwell `K` in the grooving and drilling cycles is in **hundredths of a second** `[Q 24–25]`, in the mill cycles in seconds `[Q 17]`.
- `F` and `H` in the cycles are feeds, `C` a depth of cut. `M` is an allowance, no function `[Q 20–23]`. The feed for `G160`, `G161`, `G88`, `G89` has no word in the cycle and comes from before.
- The quick reference demands that G, F, S, M and H stand **before** the cycle here too `[Q 20]`.

### 6.3 Taps

| Tap | How it is known | Where the speed comes from | Where the pitch comes from |
|---|---|---|---|
| `G63`, both models | The code | `S` of the block or the active one, with sign | Active `F` divided by `S` `[8065 157]` |
| `G84`, **mill only** | The code; `R0` with clutch, `R1` rigid `[CY 29]` | **No word of its own**: the `S` in force | **No word of its own**: the `F` in force. The rule that connects them is **not stated**; the cycle runs at 100 % of both, in and out `[CY 30]` |
| `G160`, `G161`, **lathe only** | `B0` in the block means tapping, `B` above 0 drilling; `R` is then the kind of tap `[Q 25]` | `S` of the cycle: speed and direction of the live tool | No word for it; not stated |
| `G83`, lathe | Its name says "drilling / tapping" `[8065 39]` | Not stated | Not stated |

Consequences for gEdit:

1. For `G84` and `G63` the `S` and `F` may stand **many blocks earlier**. The new rule that keeps the values a tap runs at, along jumps and calls, is exactly what is needed.
2. `J` in `G84` multiplies the feed on the way out `[CY 29–30]`; it is no pitch.
3. A code table for the mill must never be used for a lathe file: `G84` with a turning contour is no tap, and `G160 … B0` is one.
4. With `G95` and `G84` the pitch rule is not stated. Leave both values.
5. The taps the machine builder put behind `G180` or an `M` function cannot be known.

### 6.4 Mill-turn machines

On an 8070 with both sets, `#LATHECY ON` makes the shared numbers mean the lathe cycles on a mill model, `#MILLCY ON` the mill cycles on a lathe model `[CY 11–12]`. The 8065 list does not contain them `[8065 41–43]`, but offers mill-turn machines `[8065 10–11]`. A file with one of these words must not be read with a fixed table.

---

## 7. Where the 8070 sources differ

| Point | 8065 | 8070 |
|---|---|---|
| G list | `[8065 36–39]` | Same meanings. Not in the older list: `G31`, `G103`, `G104`, `G174`, `G210`–`G212`, `G380`–`G399` `[Q 13–15]` |
| Statements | `[8065 41–43]` | Not in the older list: `#ABORT`, `#REPOS`, `#RETDSBLK`, `#MOVE`, `#FOLLOW`, `#CAM`, `#TCAM`, `#ANGAX`, `#VIRTAX`, `#DELETE`, `#WARNINGSTOP`, `#PWMOUT`, `#SWTOUT`; `#MPGRESOL` for `#MPG` `[Q 37–40]` |
| `G11`–`G13` | X, Y, Z `[8065 178]` | First, second, third axis of the channel `[Q 13]` |
| Any axis | `?1` `[8065 35]` | `@1` `[ER 34, 140]` |
| M per block | 7 `[8065 110]` | 14 from V2.00, or 7 `[ER 47–48, 144]` |
| `H` | 0 to 65535 `[8065 33]` | 1 to 65534 `[ER 24]` |
| `M19` | Without an angle: 0 degrees `[8065 124]` | An entry demands the position `[ER 19]` |
| Name length | 14 `[8065 29]` | 14 when editing, 63 when running `[ER 29–30, 140]` |
| `G63` | No limit on the feed unit | Not under `G95` `[ER 37]` |

None of these needs two profiles. All of them forbid a **check** that says "this code does not exist on your control".

---

## 8. Detection

### 8.1 What decides

One of these lines is enough. No other shipped dialect writes them.

| Mark | Pattern (after an optional `/`, `N10`, `N10:`, `[NAME]`) |
|---|---|
| Flow word | `$GOTO`, `$IF`, `$ELSEIF`, `$ELSE`, `$ENDIF`, `$SWITCH`, `$CASE`, `$BREAK`, `$DEFAULT`, `$ENDSWITCH`, `$FOR`, `$ENDFOR`, `$WHILE`, `$ENDWHILE`, `$DO`, `$ENDDO`, `$CONTINUE`, as whole words |
| Statement | `#` directly followed by a name of §4.4, as a whole word |
| Local subroutine | `^%L +NAME` |
| Variable | `V.` + one of the prefixes of §4.1 + `.`, not behind a letter, digit or `$` |
| Origin or radius | `G159=n`, `G263=n` |
| Spindle behind an M | `M3.S`, `M4.S2`, `M19.S1`, `M41.S` |

### 8.2 What supports

| Mark | Why it does not decide alone |
|---|---|
| `N90:` | A Sinumerik label may look the same |
| `LL NAME` | Rare outside, but only with nothing glued in front of it |
| `XP120`, `Z-P3`, `P1=40` | Other controls with `P` parameters exist. The repository has one such file (`uncertain/u02-bracket-params.nc`), which must stay uncertain |
| `[NAME]` at the start of a line | The same file |
| `G81`–`G86` with `Z` and `I`, without `R` | The letters occur in cycles of other ISO dialects too |
| `G73 Q90`, alone | `G73` is a peck cycle on Fanuc, but that has `Z` and `R` |
| `G30 I10 J20` | `G30` with axis words exists elsewhere |
| `T4 D1` then `M6` | At least six Sinumerik files of our fixtures have `T` and `D` in one block too. **No mark at all** |

### 8.3 What it shares

| Other dialect | Shared forms |
|---|---|
| **Fanuc** | `( )`, `%NAME`, `/`, `G0`–`G3`, `G17`–`G19`, `G40`–`G42`, `G53`–`G59`, `G80`–`G89`, `G98`, `G99`, `M3`, `M6`, `M30`. `#` with a **digit** is Fanuc, with a **letter** Fagor |
| **Sinumerik** | `;`, `X1=`, `S1=`, `G70`/`G71`, `T D M6`, `N90:`, `M17`. `$` is a system variable there (`$P_…`, `$AA_…`), never one of the flow words |
| **Okuma** | `( )`, `;`-less blocks, `$` at the start of a line as continuation, `X=` words |
| **Heidenhain DIN/ISO** | `%NAME`, `G70`/`G71`, `G73`, `G90`. Its first line carries the unit and it ends blocks with `*` |

### 8.4 What was tried

- Three small programs of our own, with the shipped rules: a `.nc` file is taken for **Fanuc milling**, any other extension for **Sinumerik milling**, by a margin of about one point. The "written for another control" warning stays silent. So today a Fagor file gets a wrong dialect without a word.
- The decisive marks were searched in all 110 fixture and sample programs: **no hit**. `XP1` and `P1=` hit only the uncertain file named above.
- **A plain CAM program without any of these marks cannot be told from Fanuc or Sinumerik.** The dialect must be chosen by hand, by a folder rule or by the extension. No extension of its own is known.
- 8055 programs: no rule can be written, because we have no description. If one is opened with the Fagor dialect, it will be read wrongly. The user documentation must say that the 8055 language is not covered.
- Mill or lathe: `G66`, `G68`, `G69`, `G89`, `G151`, `G96` with an `S`, `#LATHECY` speak for a lathe, `G98`, `G99`, `G160`–`G165` with `P`…`V`, `M6` for a mill. No single one is certain.

---

## 9. The decision: which syntax family

### 9.1 What the format needs, place by place

A trial profile was built from the existing options only and run over 23 lines of our own.

| Need | Existing reader | Result of the trial |
|---|---|---|
| `( )` and `;` together | Option exists | Works |
| `XP120`, `Z-P121`, `GP0`, `X[P1*2]` | Option exists | Works: address with a parameter as value |
| `X2=100`, `S1=500`, `G159=2`, `R1=20` | Option exists | Works: address `X2`, not `X` |
| `V.A.ORGT[1].X`, `V.[2].TM.x` | Option exists | Works as one variable |
| `$IF`, `$GOTO`, `#RPT`, `#MCS ON` | Keyword list | Works for listed words. **An unlisted `#` word breaks into letters** and can produce a false axis or feed word |
| `NR3`, `POS24` | Long addresses | Works |
| `%L NAME`, `%NAME`, `LL NAME`, `L path` | Options exist | Works |
| `$GOTO N90` for Renumber | Option exists | Works |
| **`M3.S1`** | – | **Wrong:** read as `M3.` and a speed word `S1` |
| **`[NAME]` as a label** | – | Read as an expression |
| **`#COMMENT` block** | – | **Wrong:** its lines are read and changed as code |
| **`#RPT [N1,N2,3]`, `#ABORT N…`, `G68 S E`** | – | **Wrong:** the references are not seen |
| **`N90:`** | – | Number and a loose sign; the number with and without colon is one thing |
| **`"NAME"` as code** | – | Read as harmless text |

**The proof that it matters:** Renumber was run with the trial profile on a program with `N1:`, `N2:`, `#RPT [N1,N2,3]` and `$GOTO N1`. It changed both targets and the `$GOTO`, left the `#RPT` as it was, **gave no warning**, separated the colon from the number and numbered the lines inside the comment block. Without the new rules this command destroys programs.

### 9.2 Family

| Family | Fits | Does not fit |
|---|---|---|
| **iso** (Fanuc, Mazak, …) | `( )`, G and M words, cycles by G number | `;`, `$`, `#` with a name, `P` as a parameter, `X2=`; `#1` variables; `R`-plane cycles. The whole colouring and the warning rules of the family contradict a Fagor file |
| **sinumerik** | `;`, `X1=`, `S1=`, `N90:`, labels | `( )` is no comment there; `R` parameters, cycles as calls, `$` variables |
| **okuma** | `( )`, words with `=` | everything else |
| **heidenhain-iso** | – | The block end `*`, `Q` parameters, Klartext text |

**Recommendation: a family of its own, `fagor`,** with its own code data and without `extends`. Reasons: the family decides colouring, the "wrong control" warning and the uncertain margin of the detection, and all three would be wrong with any existing family. The reader itself does not know families, so the cost of a new one is small. By its options the nearest is Sinumerik.

### 9.3 What the core has to learn

Size: **S** a few places and their tests, **M** a new rule in the reader of both languages, **L** a work package of its own. These are estimates.

| # | Change | Size | Needed for |
|---|---|---|---|
| 1 | The family name in types, checks, schema, print, samples | S | first version |
| 2 | Colouring file for `fagor` | M | first version |
| 3 | A comment over several lines, `#COMMENT BEGIN` … `END`: line state in the reader of both languages, colouring, remove comments, every command. A selection that starts inside the block must be noticed | M | first version |
| 4 | Any `#NAME` and `$NAME` as one word, also unknown ones; its argument is unread text, never letters | S–M | first version |
| 5 | Spindle behind a point: `M3.S1`, `M19.S`, `S.POS=` | S | first version |
| 6 | `N90:` and `[NAME]` as targets; a number with a colon and one without are different things | M | first version |
| 7 | References inside brackets and words: `#RPT`, `#ABORT`, `$GOTO N90:`, the `S` and `E` of the lathe cycles. An expression as target (`$GOTO N[P1]`) refuses | M | Renumber; else both numbering commands refuse |
| 8 | `S` with another meaning (§3.5), by position in the block for `G72` and `G180` | S–M | Scale Speeds |
| 9 | A switch "speeds are not read" beside the shipped one for positions | S | first version, if 8 is left out |
| 10 | Text in quotes outside a statement is code: keep the block, and refuse commands on files with `#DEF` where the content matters | S | first version |
| 11 | Code data for the mill: G, M, statements, cycle words, taps | L | first version |
| 12 | Detection rules, contradiction rules, yields of the other profiles | S–M | first version |
| 13 | Fixtures of our own, broken twin programs, golden files, help pages, user documentation | L | first version |
| 14 | Code data and profile for the lathe | L | second step |
| 15 | Channels in separate files with `#MEET`, `#WAIT`, `#SIGNAL` | M | done 2026-12-28 (5d-49) |
| 16 | Positions: §4.5 complete, polar words, modal radius, cycle planes `Z`/`I`, words before and behind the cycle, modal subroutines, call parameters | L, several packages | later, only with real programs |

As a yardstick: Heidenhain DIN/ISO in its first version was 167 changed files and about 28 000 lines, most of it code data, fixtures and tests. The Fagor mill profile is **about the same size, with more work in the reader** (3, 4, 6, 7) and less in the cycle data.

---

## 10. The first version

### 10.1 What each command can do

"Trap" is what would go wrong **without a message** if the command ran with the reading of today.

| Command | Trap | First version |
|---|---|---|
| **Translate** | `Z` of a cycle moves but `I` too only under `G90`; `G92`, `G14`, `G20`, `G74`, `G130` words; arcs with `G06`/`G261`; `G73` centre; words behind `G180`; `#MCS` blocks | **Refuse** |
| **Rotate** | As above, and `G73` adds up; polar `Q`; `G11`–`G13` | **Refuse** |
| **Mirror** | As above; `G41`/`G42`, `G2`/`G3`, the sign of `Q`; a cycle after an arc | **Refuse** |
| **Scale** | As above; `I` of `G83` is a peck, `J` a count; `Q10.013` is a range; `G36 I`; `S` behind `G72` | **Refuse** |
| **Address arithmetic** | `X` must not hit `X2=`, `XP1`, words in `#EXBLK`, or call parameters; `I` has seven meanings | **Refuse** |
| **Scale feed** | `F` is seconds under `G93`; the feed of `G63` gives the pitch together with `S`, and both may stand far above (`G84`: not stated); `H` and `V` are feeds in pockets; `F` behind `G180` is a parameter | **Refuse** |
| **Scale speed** | `S` behind `G72`, with `M19`, `G112`, `G130`, `G174`, in `G160`–`G165` is no speed; `M3.S1` gives a false `S1`; taps; `S` in macros | **Refuse** until 5, 8 and 10 of §9.3 are done; then possible, with every such block kept and listed |
| **Tool list** | `T` selects, `M6` changes; `D` before `M6` belongs to the old tool; `#ROTATEMZ` may change the tool; `T` in `G160`–`G165` is a point; `T` in a macro or call is not seen | **Yes**, for `T`, `D`, `M6`, with a note about `#ROTATEMZ`, `GP0`, macros and calls |
| **Program checks** | Order of `%` parts; `$IF … $GOTO` has no end; missing `M30` is allowed; duplicate `N10` and `N10:`; unknown codes of the builder | **Part:** pairs of `$` words, `#COMMENT` pairs, brackets, missing targets, `S` before `M3`, `G40` at the end. No check of positions, no "unknown code" as an error |
| **Expand cycles** | Every plane rule of §6.1 | **Refuse** |
| **Extents** | Every row of §4.5 | **Refuse** |
| **Time estimate** | The same, `$FOR` loops, calls into other files, machine defaults for `G90`, `G94` | **Refuse** |
| **Backplot** | The same. A picture that is only partly right is worse than none | **Refuse** |
| **Renumber, remove block numbers** | Shown in §9.1 | **Yes with 6 and 7** of §9.3. Without them **refuse**. Never number inside a comment block, never turn `N10` into `N10:` |
| **Remove comments** | The lines between `#COMMENT BEGIN` and `END`; a `;` or `(` inside `" "` | **Yes with 3** |
| **Insert spaces** | Names and paths behind `L`, `LL`, `#CALL`, `%`; `NR3`, `POS24`, `P120`, `M3.S1` | **Yes**, blocks with unread text stay as they are. **Remove spaces refuses:** `LL SLOT` and `#CS ON` need the blank |
| **Convert case** | Names, paths and labels may differ only by case; texts | **Yes**, names, labels, texts and `#DEF` untouched. To lower case: only with a warning, because it is not stated that the control reads small code letters |

Commands that only show things work as in every dialect: colouring, code help on hover, Program Map (parts, targets, tools), Compare, print, templates later.

**Everywhere:** a selection inside a `#COMMENT` block, a file with `#LATHECY` or `#MILLCY`, and a block with a parameter as G or M number are unread.

### 10.2 The cut

1. **First version, milling:** changes 1–6, 9–13, and 7 when Renumber is wanted. Profile name "Fagor CNC 8065/8070, milling". Colouring, code help, detection, map, Compare, Tool List, part of Check Program, Remove Comments, Insert Spaces, Convert Case, Renumber. Everything with positions, feeds or speeds refuses and says why.
2. **Second step:** Scale Speeds (8), then the lathe profile (14). The lathe is a **profile of its own**: `G81`–`G89` and `G160`–`G163` have other meanings, and its cycle words need a better source than the quick reference.
3. **Later:** channels (15). Positions (16) only with real programs from a machine.

### 10.3 Open questions for the owner

1. Is there a real Fagor program, or a machine or a post-processor that makes one? Without it every rule stands on manuals only.
2. Mill or lathe first? The sources favour the mill clearly.
3. May the name in the program say "8065/8070"? §1.1 supports it for the language; the 8070 has fewer functions. The 8060 must not be named.
4. Which file extension do the users have? `.nc` is only seen in examples and stays with Fanuc unless a mark of §8.1 is found.
5. Can a manual of the 8065 cycles, mill and lathe, be found?

### 10.4 Risks

| Risk | Answer |
|---|---|
| A plain CAM file is taken for Fanuc, and Fanuc commands change it | Cannot be solved by detection. The `Z`/`I` cycle form should at least trigger the "another control?" question |
| Machine defaults decide `G70`/`G71`, `G90`/`G91`, `G94`/`G95`, `G00`/`G01` | No command may assume them; say "not in the program" |
| Transformations left on by the program before | Same; another reason to refuse positions |
| 8055 text opened as Fagor | Say it in the documentation; no rule possible |
| Cycle words from 8070 manuals used for the 8065 | Help text names the source; no check "word not allowed" |
| The unread text rule hides a block that a user expects to change | Every kept block is listed |

### 10.5 What the documentation may say

"Fagor CNC 8065 and 8070, milling: colouring, code help, tool list, block numbers and clean-up. gEdit does not change or compute positions, feeds or speeds in these programs. The 8055 language is not covered." Nothing about the 8060, and nothing about a tested machine.

---

## 11. Where the manuals disagree or are silent

**Contradictions**

| Point | Sources |
|---|---|
| Do `L`, `LL`, `#CALL` take parameters? | No `[8065 218]`; the texts of the commands say they may set local parameters, without showing it `[8065 219]` |
| `G90`/`G91` from this block or the next? | Text: next. Example: this one `[8065 60]` |
| Cutting speed function | `G196`/`G197` on one page `[8065 104]`, `G96`/`G97` in the list and in the chapter `[8065 37, 119]`. `G196` is the feed at the contact point |
| `M41`–`M44` without a name | Master spindle `[8065 130]`, all spindles of the block `[8065 122]` |
| Names: letters and digits only? | Yes `[8065 29]`; examples with `.` and `_` `[8065 224, 349]` |
| A repeat target without a colon | Not allowed `[8065 346]`, printed on the 8070 `[EX 59]` |
| Label length, largest `N`, largest `T` | 14 or 15 `[8065 32; ER 42]`; …295 or 2147483646 `[8065 32; ER 21]`; …295 or …294 `[8065 33, 105]` |

**Not stated in any manual we have**

1. The words of every canned cycle on the **8065**; the words of `G83` on the lathe and of `G210`–`G212` anywhere.
2. How `G84` connects feed, speed and pitch, and what `G95` does there. The pitch of a lathe tap `G160`/`G161` with `B0`.
3. Whether small code letters are accepted, and whether names differ by case.
4. The longest block, and whether a block can go on in the next line.
5. The normal extension of a main program.
6. A complete order of execution inside one block.
7. Nested brackets in comments; comments inside a `#` statement.
8. How the conversational cycles are stored (`#POCKET2D BEGIN` and its lines) and which other `#` words exist in stored programs.
9. Whether `#LATHECY` and `#MILLCY` exist on the 8065.
10. Several channels in one file.
11. Anything about the 8060, and the 8055 language.

---

## 12. Where each code entry comes from

The code file `src/lib/data/codes/fagor-8065.json` names no page; this table does. It lists every entry with the manual and the PDF page it was written from, in the short names of §1 (`ER` and `EX` gave no entry). The words of the cycles are from `CY`, a manual of the 8070; their help text says so. Every entry is `"review": "pending"`; `G210`, `G211` and `G212` are also marked not verified, because no manual we have gives their words. The words of `#PROBE` are from the quick guide of the 8070 `[Q 27–31]`.

### G codes (146)

| Entries | Source |
|---|---|
| `G0`, `G1` | `[8065 132]` |
| `G2`, `G3` | `[8065 137–141, 151]` |
| `G6`, `G261`, `G262` | `[8065 145]` |
| `G8` | `[8065 148]` |
| `G9` | `[8065 150]` |
| `G33` | `[8065 152–153]` |
| `G63` | `[8065 157–158]` |
| `G263` | `[8065 139–140]` |
| `G264`, `G265` | `[8065 146]` |
| `G31` | `[8065 144]` |
| `G30` | `[8065 88–89]` |
| `G5`, `G61` | `[8065 167]` |
| `G7`, `G60` | `[8065 165]` |
| `G50` | `[8065 166]` |
| `G36` | `[8065 172–173]` |
| `G39` | `[8065 174–175]` |
| `G37` | `[8065 176]` |
| `G38` | `[8065 177]` |
| `G10`, `G11`, `G12`, `G13`, `G14` | `[8065 178–181]` |
| `G72` | `[8065 184]` |
| `G73` | `[8065 182–183]` |
| `G17`, `G18`, `G19` | `[8065 68]` |
| `G20` | `[8065 70–72]` |
| `G70`, `G71` | `[8065 59]` |
| `G90`, `G91` | `[8065 60]` |
| `G151`, `G152` | `[8065 63]` |
| `G40` | `[8065 193, 209]` |
| `G41`, `G42` | `[8065 193, 200]` |
| `G136`, `G137` | `[8065 197]` |
| `G138`, `G139` | `[8065 199]` |
| `G53` | `[8065 87]` |
| `G54`, `G55`, `G56`, `G57`, `G58`, `G59`, `G159` | `[8065 81–83]` |
| `G92` | `[8065 80, 82]` |
| `G157` | `[8065 86]` |
| `G158` | `[8065 84–85]` |
| `G174` | `[8065 78]` |
| `G4` | `[8065 187]` |
| `G93` | `[8065 91]` |
| `G94`, `G95` | `[8065 91, 93]` |
| `G96`, `G97` | `[8065 119]` |
| `G192` | `[8065 118]` |
| `G108`, `G109` | `[8065 94–95]` |
| `G193` | `[8065 94–95]` |
| `G196`, `G197` | `[8065 96]` |
| `G266` | `[8065 98]` |
| `G130`, `G131` | `[8065 99]` |
| `G132`, `G133` | `[8065 101]` |
| `G134` | `[8065 102]` |
| `G135` | `[8065 103]` |
| `G74` | `[8065 57]` |
| `G112` | `[8065 190]` |
| `G170`, `G171` | `[8065 189]` |
| `G198`, `G199` | `[8065 188]` |
| `G200` | `[8065 161]` |
| `G201`, `G202` | `[8065 160]` |
| `G45` | `[8065 255–257]` |
| `G145` | `[8065 258–259]` |
| `G180`, `G181`, `G182`, `G183`, `G184`, `G185`, `G186`, `G187`, `G188`, `G189`, `G380`, `G381`, `G382`, `G383`, `G384`, `G385`, `G386`, `G387`, `G388`, `G389`, `G390`, `G391`, `G392`, `G393`, `G394`, `G395`, `G396`, `G397`, `G398`, `G399` | `[8065 226–227]` |
| `G100`, `G103`, `G104`, `G101`, `G102` | `[8065 38; Q 3]` |
| `G80` | `[8065 38; CY 13]` |
| `G81` | `[CY 20–21]` |
| `G82` | `[CY 22–24]` |
| `G83` | `[CY 26–28]` |
| `G84` | `[CY 29–30]` |
| `G85` | `[CY 32]` |
| `G86` | `[CY 34]` |
| `G87` | `[CY 36–37]` |
| `G88` | `[CY 41]` |
| `G98`, `G99` | `[8065 38; CY 14]` |
| `G160` | `[CY 47–50]` |
| `G161` | `[CY 51–53]` |
| `G162` | `[CY 54–56]` |
| `G163` | `[CY 57–59]` |
| `G164` | `[CY 60–62]` |
| `G165` | `[CY 63–66]` |
| `G210`, `G211`, `G212` | `[8065 38]` |

### M codes (17)

| Entries | Source |
|---|---|
| `M0`, `M1` | `[8065 111]` |
| `M2`, `M30` | `[8065 29]` |
| `M17`, `M29` | `[8065 217]` |
| `M3`, `M4`, `M5` | `[8065 120, 130]` |
| `M19` | `[8065 123–129]` |
| `M6` | `[8065 105–106, 111]` |
| `M8`, `M9` | `[8065 28, 534]` |
| `M41`, `M42`, `M43`, `M44` | `[8065 122]` |

### Functions of formulas and the call word (25)

| Entries | Source |
|---|---|
| `L`, `LL` | `[8065 219]` |
| `SIN`, `COS`, `TAN`, `ASIN`, `ACOS`, `ATAN`, `ARG`, `ABS`, `SQR`, `SQRT`, `LOG`, `LN`, `EXP`, `DEXP`, `INT`, `FRACT`, `ROUND`, `FUP`, `EXIST`, `TRUE`, `FALSE` | `[8065 48]` |
| `MOD`, `INV` | `[8065 47]` |

### `#` statements (139)

| Entries | Source |
|---|---|
| `#CALL` | `[8065 219]` |
| `#PCALL` | `[8065 220]` |
| `#MCALL` | `[8065 221]` |
| `#MDOFF` | `[8065 223, 227]` |
| `#PATH` | `[8065 225]` |
| `#RET` | `[8065 217]` |
| `#RETDSBLK` | `[8065 224]` |
| `#REPOS` | `[8065 231]` |
| `#ABORT`, `#ABORT OFF` | `[8065 236–237]` |
| `#EXEC` | `[8065 233–234]` |
| `#EXBLK` | `[8065 235]` |
| `#RPT` | `[8065 346–347]` |
| `#COMMENT BEGIN`, `#COMMENT END` | `[8065 44]` |
| `#MSG` | `[8065 316]` |
| `#ERROR` | `[8065 312–313]` |
| `#WARNING` | `[8065 314–315]` |
| `#WARNINGSTOP` | `[8065 314]` |
| `#DGWZ` | `[8065 317]` |
| `#ESBLK`, `#DSBLK`, `#DSTOP`, `#ESTOP`, `#DFHOLD`, `#EFHOLD` | `[8065 318]` |
| `#TIME` | `[8065 187]` |
| `#FLUSH`, `#WAIT FOR` | `[8065 358]` |
| `#DEF` | `[8065 344]` |
| `#INIT MACROTAB` | `[8065 344–345]` |
| `#DELETE` | `[8065 45]` |
| `#MEET` | `[8065 348–349]` |
| `#WAIT`, `#SIGNAL`, `#CLEAR` | `[8065 348–350]` |
| `#MCS`, `#MCS ON`, `#MCS OFF` | `[8065 76–77]` |
| `#CS`, `#ACS` | `[8065 266–281]` |
| `#CS ON`, `#CS DEF`, `#ACS ON`, `#ACS DEF` | `[8065 267–281]` |
| `#CS OFF`, `#ACS OFF` | `[8065 267, 281]` |
| `#CS NEW`, `#ACS NEW` | `[8065 267]` |
| `#TOOL ORI` | `[8065 282–283]` |
| `#TOOL AX` | `[8065 73]` |
| `#KIN ID` | `[8065 265]` |
| `#RTCP`, `#RTCP ON`, `#RTCP OFF` | `[8065 284–287]` |
| `#TLC`, `#TLC ON`, `#TLC OFF` | `[8065 288]` |
| `#SCALE` | `[8065 184–185]` |
| `#ANGAX ON`, `#ANGAX OFF` | `[8065 249]` |
| `#ANGAX SUSP` | `[8065 250]` |
| `#CAX`, `#CAX OFF` | `[8065 240–241]` |
| `#FACE`, `#FACE OFF` | `[8065 242–243]` |
| `#CYL`, `#CYL OFF` | `[8065 244–245]` |
| `#VIRTAX ON` | `[8065 308]` |
| `#VIRTAX OFF` | `[8065 309]` |
| `#SET AX` | `[8065 322–323]` |
| `#CALL AX` | `[8065 323–324]` |
| `#FREE AX` | `[8065 324–325]` |
| `#RENAME AX` | `[8065 325–326]` |
| `#RENAME AX OFF` | `[8065 326]` |
| `#SET SP`, `#FREE SP` | `[8065 327–328]` |
| `#CALL SP` | `[8065 328]` |
| `#RENAME SP` | `[8065 328–329]` |
| `#RENAME SP OFF` | `[8065 329]` |
| `#MASTER` | `[8065 116]` |
| `#PARK`, `#UNPARK` | `[8065 320–321]` |
| `#LINK`, `#UNLINK` | `[8065 319]` |
| `#SERVO ON` | `[8065 334]` |
| `#SERVO OFF` | `[8065 334–335]` |
| `#SYNC`, `#TSYNC` | `[8065 330–331]` |
| `#UNSYNC` | `[8065 332]` |
| `#AXIS` | `[8065 160–161]` |
| `#SYNC POS` | `[8065 164]` |
| `#CONTJOG`, `#INCJOG` | `[8065 162]` |
| `#MPG`, `#SET OFFSET` | `[8065 163]` |
| `#MOVE` | `[8065 351–352]` |
| `#MOVE ABS`, `#MOVE ADD`, `#MOVE INF` | `[8065 352]` |
| `#FOLLOW ON`, `#TFOLLOW ON`, `#FOLLOW OFF` | `[8065 353]` |
| `#CAM ON`, `#TCAM ON` | `[8065 356]` |
| `#CAM OFF` | `[8065 356–357]` |
| `#CAM SELECT`, `#CAM DESELECT` | `[8065 355]` |
| `#POLY` | `[8065 341]` |
| `#SPLINE ON`, `#SPLINE OFF` | `[8065 338]` |
| `#ASPLINE MODE` | `[8065 338–339]` |
| `#ASPLINE STARTTANG`, `#ASPLINE ENDTANG` | `[8065 339]` |
| `#TANGCTRL ON` | `[8065 255–256]` |
| `#TANGCTRL OFF` | `[8065 257]` |
| `#TANGCTRL SUSP` | `[8065 258]` |
| `#TANGCTRL RESUME` | `[8065 259]` |
| `#SELECT PROBE` | `[8065 43]` |
| `#PROBE` | `[8065 43; Q 27–31]` |
| `#ROTATEMZ1`, `#ROTATEMZ2`, `#ROTATEMZ3`, `#ROTATEMZ4` | `[8065 107]` |
| `#HSC ON` | `[8065 292–295]` |
| `#HSC OFF` | `[8065 296]` |
| `#CD ON` | `[8065 336]` |
| `#CD OFF` | `[8065 337]` |
| `#ROUNDPAR` | `[8065 168–171]` |
| `#SLOPE` | `[8065 343]` |
| `#TANGFEED RMIN` | `[8065 96]` |
| `#PWMOUT ON` | `[8065 302]` |
| `#PWMOUT OFF` | `[8065 304]` |
| `#SWTOUT ON` | `[8065 298]` |
| `#SWTOUT OFF` | `[8065 298–299]` |
| `#LATHECY ON`, `#LATHECY OFF`, `#MILLCY ON`, `#MILLCY OFF` | `[CY 11–12]` |

### `$` words (17)

| Entries | Source |
|---|---|
| `$GOTO` | `[8065 359]` |
| `$IF` | `[8065 360–361]` |
| `$ELSEIF` | `[8065 361]` |
| `$ELSE`, `$ENDIF` | `[8065 360]` |
| `$SWITCH`, `$CASE`, `$DEFAULT`, `$ENDSWITCH` | `[8065 362]` |
| `$BREAK` | `[8065 362–365]` |
| `$FOR`, `$ENDFOR` | `[8065 363]` |
| `$CONTINUE` | `[8065 363–365]` |
| `$WHILE`, `$ENDWHILE` | `[8065 364]` |
| `$DO`, `$ENDDO` | `[8065 365]` |
