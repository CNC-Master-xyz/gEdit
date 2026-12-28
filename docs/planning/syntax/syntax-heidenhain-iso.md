# Heidenhain DIN/ISO: syntax notes

The note for step D7.4 of the [plan for more dialects](../more-dialects.md#d74-heidenhain-diniso): the G-code language of the Heidenhain TNC milling controls, file extension `.I`. The dialog language of the same controls is Klartext; its note is [syntax-heidenhain.md](syntax-heidenhain.md), and "Klartext note §x" below means that file. This note answers that file's open question 17: `.I` gets a dialect of its own, and §2.1 gives its header.

**In one paragraph.** A DIN/ISO program is a Klartext program in another spelling. It has the same functions, cycles, Q parameters, labels and tool table, and newer controls put whole pieces of Klartext text inside it. It is not Fanuc code: about fifty of its G numbers mean something else on a Fanuc control (§4.8). The recommendation is a **syntax family of its own in the editor**, read by the **existing lexer** with a few new profile options, and **no command that changes or computes positions in the first version** (§9, §10).

**How to read the sources.** `[640 92]` means PDF page 92 of the manual with the short name `640` in §1. Several pages of one manual are separated by commas. Every example line in this note is our own.

**(verify)** marks what the manuals leave open, contradict, or print unreadably in the text we have. Do not turn such a point into an entry, a check, a template or a rewriting rule without a second source.

**Carries over** at the head of a section says what the Klartext note already covers and what is new here.

---

## 1. Scope and sources

All manuals in the knowledge base that describe this format are German. There is no English one, and **no TNC7 manual at all**.

| Short name | Manual | How good the text is |
|---|---|---|
| `426` | TNC 410/426/430, DIN/ISO programming, 280 472 (1999, 389 pages, cycles included) | Prose and tables are clean. Many sample blocks were stored as lists of character codes; they can be decoded |
| `530a` | iTNC 530, DIN/ISO programming, NC software 340490-04 (2007, 711 pages, cycles included) | Good. The **best source for cycles**, because it shows them in DIN/ISO form |
| `530b` | iTNC 530, DIN/ISO programming, 340490-05 (2008, 614 pages) | Good; used to confirm |
| `530c` | iTNC 530, DIN/ISO programming, 606420-02 (2011, 654 pages) | Good, without the cycles |
| `620a` | TNC 620, DIN/ISO programming, 734980-02 (2013, 555 pages) | Good; used to confirm |
| `620b` | TNC 620, DIN/ISO programming, 817600-03 (2015, 650 pages) | Partly unreadable; only the overview tables were used |
| `640` | TNC 640, DIN/ISO programming, 34059x-10 (2019, 599 pages) | Good. The newest and the main source, without the cycles |
| `640z` | TNC 640, cycles, 34059x-10 (2019, 904 pages) | Good, but the examples are Klartext. The headings give the DIN/ISO number of each cycle |
| `640m` | TNC 640, measuring cycles, 340590-11 (2021) | As `640z` |
| `151` | TNC 151/155, B and Q (1999 scan, 371 pages) | Poor. Used only for the oldest form |
| `530e` | iTNC 530, NC error messages (2003) | Good. Shows what the control refuses |
| `530t` | iTNC 530, technical manual (2014) | Good. One page on how DIN/ISO files are read in |
| `640t` | TNC 640, technical manual | Used for one machine setting |

Two more editions were opened and add nothing: iTNC 530 606420-01 (2010) and TNC 620 340560-04 (2013).

**Covered:** the milling language of the TNC 426/430, iTNC 530, TNC 620 and TNC 640.

**Not covered:**

- **TNC7.** No manual. Nothing here is a claim about it.
- **TNC 640 turning and grinding** (`G80x`–`G89x`, `G1000`–`G1033`): the numbers are listed `[640 587–592, 576–578]`, no parameter was read.
- **Machine builder's codes**: `G300`–`G399` are the builder's cycles, `G500`–`G599` the builder's probing cycles `[530a 300]`.
- **No real program.** No program of this format is in the repository, and none is known (§10.5).

---

## 2. Program structure

**Carries over:** the first and last block fixed by the control, the inch and mm word in them, comments with `;`, structure blocks, block skip. **New:** the spelling of the frame, the letter `N`, the block end `*`, and what a line break means.

### 2.1 First and last block

```text
%PLATE-7 G71 *
N10 G30 G17 X+0 Y+0 Z-25 *
N20 G31 G90 X+120 Y+80 Z+0 *
N30 T4 G17 S6200 *
N40 G00 G40 G90 Z+80 M3 *
N50 X-15 Y+40 *
N60 G01 Z-6 F1800 *
N70 G41 X+0 F450 *
N80 G00 G40 Z+80 M2 *
N99999999 %PLATE-7 G71 *
```

| Item | Rule | Klartext counterpart |
|---|---|---|
| First block | `%`, the program name, the unit. No `N` `[426 75, 77; 530c 97, 99; 640 92–93]` | `0 BEGIN PGM NAME MM` |
| Unit | `G71` mm, `G70` inch, chosen when the program is created `[426 75, 388; 640 53, 92–93]` | `MM`, `INCH` |
| Last block, iTNC 530 and TNC 640 | `N99999999` (eight nines), then the frame again: `N99999999 %NAME G71 *` `[530c 57, 99; 530a 357–362; 640 54, 92–93, 165–173]` | `n END PGM NAME MM` |
| Last block, TNC 426 | six nines: `N999999 %NAME G71 *` `[426 75, 77, 125–133]`. The 2007 iTNC manual still names it once `[530a 459]` | |
| Changing them | The control writes both blocks and does not let the user edit them `[530c 99; 640 53, 96; 530e 298–299]` | same |
| Missing last block | A called program without its `N99999999` block stops the calling program with an error `[640 253]` | (verify there) |
| Oldest form | A program **number** instead of a name (`%7 G71 *`); `G50` in this block protects the program `[151 262, 264]` | |

Two points are printed inconsistently:

- Some samples print the last block **without the `%`** (`N99999999 NAME G71 *`) `[530b 55; 530c 53; 620a 46; 640 55–56]`, others in the same manuals with it `[640 54, 92–93]`. A reader has to accept both; a writer keeps what is there.
- One sample writes the unit once more in the blank definition (`G30 G71 …`) `[530c 53; 640 55–56]`. The file structure chapter does not ask for it.

Program end: `M2` or `M30` ends the main program; subprograms stand between that block and the `N99999999` block `[426 258; 640 247]`. A called program ends without `M2`/`M30`, or jumps over it `[640 252]` (§6.2).

**The name.** Printed names have letters, digits and hyphens. The control's rules for file names are in `[640 107]`; the TNC 410 allows at most 8 characters `[426 72]`. Whether the name in the block must equal the file name is not said (verify).

**The extension.** `.I` for DIN/ISO beside `.H` for Klartext `[426 72; 640 106]`. A DIN/ISO program that is called must be named **with** its `.I` `[530a 479; 640 252]`. The program of the manual-data mode is `$MDI.I` `[530c 590]`. Largest file: 2 GB `[640 106]`.

### 2.2 Block numbers

| Rule | Source |
|---|---|
| The control numbers blocks itself, with a step from a machine setting (0 to 250, default 10 on the TNC 640) | `[426 75; 530c 97; 640 92; 640t 2610]` |
| A block **without a number** is an error, and so is a number used twice | `[530e 297, 135–136]` |
| The numbers do not decide the order; the order in the file does | `[151 261]` |
| The control can renumber the whole program | `[426 80]` |
| **Nothing jumps to a block number.** All jumps and calls go to labels (§6) | `[426 258–262; 640 246–257]` |

The error for a missing number is from 2003. Whether a TNC 640 rejects such a file, or numbers it while reading, is not said (verify).

Compared with Klartext: the number carries the letter `N`, the step is free, and gaps are normal. **What it means for gEdit:** renumbering is harmless for the program flow, as on Klartext, but the last block must keep its nines.

### 2.3 The block end `*` and the line break

| Rule | Source |
|---|---|
| `*` is the address for "end of block" | `[426 388; 530c 652; 620b 644; 640 592–593]` |
| In a file, each block stands on its own line (CR LF, or LF) | `[530t 1942]` |
| **The `*` is not required when a file is read in** | `[530t 1942]`; the TNC 151 dropped it from software 03 on `[151 258]` |
| Blanks between words may be left out | `[530t 1942]` |

So `*` is a decoration that nearly every block carries, and the line break ends the block. Samples print it with and without a blank before it (`M3 *`, `M3*`) `[530c 100; 640 54, 157]`.

**`*` has two other meanings**, so a reader must take only the **last** `*` of the line as the block end:

- multiplication in a formula block: `N90 Q8 = Q2 * SIN 30` `[426 278–279; 640 302–304]`;
- the start of a structure block, as in Klartext (§2.5).

**Blocks printed without `*`:** formula blocks, `DECLARE STRING` and the long cycle definitions `[530a 302, 357; 640 66, 278, 302–307, 330]`. A check "this block has no `*`" would therefore report correct programs.

**A block over several lines.** From the iTNC 530 on, the manuals print a cycle definition as one block over many lines: `N…`, the G number and its name on the first line, one `Q` assignment per line below, no `*`, and the next `N` after it (§5.2). No manual says how such a block looks **in a file**. In Klartext files the lines are joined with `~` (Klartext note §6.1), and the only hint that DIN/ISO files do the same is a rule for comments: the last character of a comment must not be a `~` `[640 192]`. **This is the largest open point of the format (verify).** A reader has to accept three forms: all `Q` words in one line, lines joined by `~`, and lines without any mark.

### 2.4 Characters, case, lengths

| Item | Rule |
|---|---|
| Case | The keys that write a block need capitals `[530c 100; 640 97, 156]`. Some printed samples contain small letters by mistake `[640 173, 330]`. That a file with small letters is read is not said (verify) |
| Word order | On the TNC 151 free, the control sorts the words `[151 256–258]`. On the iTNC 530 a wrong order is an error `[530e 296–297]`. The order itself is not listed anywhere we found |
| Words per block | No axis twice; at most five axes `[530e 296–297]`, or six on the TNC 640 `[640 143]`. Two G codes of the same group are an error, except `G90`/`G91` `[151 257; 530e 135]` |
| M functions per block | two on the iTNC 530 `[530e 296–297]`, **four on the TNC 640** `[640 224]` |
| Block length | "Block too long" is an error, no figure is given `[530e 119]` |
| Tool name | at most 32 characters, in quotes `[640 126]` |
| Structure text | at most 252 characters `[640 195–196]` |
| String parameter | at most 255 characters `[640 305–307]` |
| Text the control cannot read | It becomes an `ERROR` block `[640 194; 530e 177]` |
| Encoding | not covered, as in Klartext |

### 2.5 Comments, structure blocks, skipped blocks

| Item | Form | Source |
|---|---|---|
| Comment | from `;` to the line end, behind a block or as a block of its own | `[426 84; 640 192–193]` |
| Block switched off as a comment | `;` at the start of the block | `[640 193]` |
| Text before the program | is not stored when a file is read in | `[530t 1942]` |
| Old comment sign | the TNC 151 also skips text after `*` | `[151 258]` |
| Structure block | a heading for the program structure, as in Klartext. The DIN/ISO manual does not print one; in Klartext it is `* - TEXT` (Klartext note §3.1). Expect `N120 * - ROUGHING` (verify) | `[640 195–197]` |
| Skipped block | `/`, set and removed by the editor. Before or behind the number is not said (verify); real Klartext files have both | `[640 195]` |

There are **no round-bracket comments**: `( )` are brackets of a formula `[640 302–304]`. For a Fanuc user this is a trap in both directions, and a reason why a DIN/ISO file must not be opened as Fanuc: gEdit would treat `(Q3 + 1)` as a comment.

---

## 3. Words and numbers

**Carries over:** units, comma and point, Q parameters as values, the tool table, tool names in quotes. **New:** one-letter addresses that change their meaning with the G code, and incremental by `G91` instead of the letter `I`.

### 3.1 Address letters

From the address tables `[426 388; 530c 651–652; 620b 643–644; 640 592–593]`, which agree with each other:

| Address | Meanings | On a Fanuc mill |
|---|---|---|
| `%` | program start; program call | tape start |
| `#` | datum number behind `G53` | macro variable |
| `A B C`, `U V W` | rotary axes; parallel axes | same (often) |
| `D` | Q-parameter function (`D00`–`D38`) | cutter radius offset |
| `DL`, `DR`, `DR2` | oversize of the tool, in the `T` block `[640 126–130]` | none |
| `E` | tolerance with `M112`, `M124` | none |
| `F` | feed; **seconds** with `G04`; **scale factor** with `G72`; **percent** with `M103` | feed; none of the others |
| `H` | **polar angle**; angle of `G73`; limit angle with `M112` | tool length offset |
| `I J K` | circle centre or pole, **absolute** (§4.3) | centre from the start point, incremental |
| `L` | label number (`G98 L`); label call (`L`); **tool length** with `G99` | repeats |
| `N` | block number | same |
| `P` | parameter of an old cycle or of a `D` function | dwell, subprogram number |
| `Q` | Q parameter | peck depth |
| `R` | arc radius; **polar radius**; rounding, chamfer, approach radius; tool radius with `G99` | arc radius, R plane |
| `S` | speed; **spindle angle** with `G36` | speed |
| `T` | tool call; tool definition with `G99`; next tool with `G51`; **tolerance** with `G62` | tool number |
| `*` | block end | none |

The tolerance `T` of `G62` is not in those tables; it is in the cycle description `[426 256; 530a 480–483]`.

**What it means for gEdit:** a letter alone says nothing. Every reader needs "this word belongs to that code". The code files have the member `ownWords` for it, which is used for the `F` of Klartext `M128`, `M140` and `PLANE`.

### 3.2 Numbers

| Rule | Source |
|---|---|
| A number without a decimal mark is whole millimetres or degrees: `X20` and `X+20` are 20 mm. There is no increment system | samples throughout, for example `[426 119–124; 640 157–173]` |
| **Decimal comma and decimal point both occur.** Comma: `[426 127, 132, 387; 530a 359–361, 460, 469, 478; 640 229, 231]`. Point: `[530a 302; 640 237]` | |
| A sign is usual, but unsigned positions appear in the samples | `[640 157–173]` |
| Value range of a Q parameter | ±99 999.9999 on the TNC 426 `[426 269]`, ±999 999 999 with up to 16 characters on the TNC 640 `[640 269]` |
| A Q parameter instead of a number | packed `X+Q1` or with a blank `X +Q10`, and behind any address: `FQ11`, `H+Q24` `[640 271, 330–332]` |
| A position with an **undefined** Q parameter | is ignored `[640 269]` |

**The comma has a second job.** In `L4,2` it separates the label from the number of repeats (§6.1). The profile option that reads the comma as a decimal mark (`decimalSeparatorAlt`) makes this "4.2", so a label call needs a rule of its own.

### 3.3 Absolute and incremental

`G90` absolute, `G91` incremental. They are modal, and they act **from where they stand in the block**: several may stand in one block, each valid for the axis words behind it `[151 257; 426 119; 640 90, 157–158, 230]`.

```text
N120 G01 G90 X+45 G91 Y-8 F600 *
```

moves to X 45 and by 8 mm in minus Y. After this block `G91` is in force. gEdit today gives a block one mode for all its words, whatever the dialect (§9.2, row 5). **This is the point where a transformation would be silently wrong.**

**The Klartext letter `I` also occurs.** The TNC 640 manual writes `IX`, `IPA` in free-contour blocks (§4.6) `[640 181]`, and once `IB-15` in a plain `G01` block `[640 410]`. The same letter is the X coordinate of the circle centre. Read `I` directly followed by an axis letter as "incremental" and `I` followed by a number as the centre; do not write either (verify).

### 3.4 Units and feed

| Item | Rule | Source |
|---|---|---|
| Lengths | the unit of the first block | `[426 75; 640 92]` |
| Feed | mm/min | `[426 94; 640 124]` |
| Feed in an inch program | one tenth of an inch per minute `[640 124]`. The TNC 426/430 too: its page on F names inch/min in general `[426 94]`, but the Klartext manual of the same control says that an inch program needs the feed ten times larger (340 135-17, p. 468) | settled 2026-12-28 |
| Rapid | `G00` or `G10`. There is no `FMAX` in a G-code move | `[426 94; 640 124]` |
| `M136` | feed per revolution, **in micrometres on the TNC 426** `[426 387]`, in millimetres on the iTNC 530 `[530c 339]` and the TNC 640 `[640 232, 574]` | §7 |
| `FU`, `FZ`, `FT`, `FMAXT` in the program | iTNC 530 yes, TNC 640 no, by the comparison table `[640 570]`; the text about `M136` in the same manual still mentions `FU` `[640 232]` | (verify) |
| `FAUTO`, `FMAX`, `FU`, `FZ` | can be values of a feed parameter of a cycle | `[530a 302–357]` |

**Is `G00` modal?** Yes, in effect. After a `G00` block, blocks with coordinates only are positioned in rapid (`N50` in the example of §2.1), and the last programmed feed is in force again with the next `G01` `[426 94; 530a 192; 530b 154; 530c 166; 640 55, 149, 165–167]`. One sentence in `[640 124]` says `G00` counts for its own block only; it is worded like the Klartext rule for `FMAX`, and the samples of the same manual contradict it (verify before a command relies on it).

**`F` words that are no path feed** (each needs `ownWords` or the like):

| Block | `F` is | Source |
|---|---|---|
| `M103 F25` | percent, for plunging | `[640 231]` |
| `M128 F900` | feed of the compensating moves | `[640 409–410]` |
| `M140 MB40 F700` | feed of the retract, for that block | `[640 238–239]` |
| `G04 F0,8` | seconds | `[530a 478]` |
| `G72 F0,995` | scale factor | `[530a 469]` |
| `G79:G01 X… Y… Z… F…`, `G79 "PAT" F…` | feed to the cycle's position | `[530a 303–304, 361]` |
| `G24 R2 F…`, `G25 R2 F…` | feed of that block only | `[426 119, 124; 640 158–159]` |
| `PLANE … F…`, `G80 … F…` | feed of the tilting move | `[640 404–405; 426 247–248]` |

**Axis words that are no positions:** `M118 X1 Y1 B5` (handwheel limits) `[640 237]`, `M94 C`, `M138 C` (which axes) `[640 408, 412]`, and the words of `G28`, `G30`, `G31`, `G54`, `G80`.

---

## 4. G codes and M functions

**Carries over:** every function here has a Klartext counterpart, given in the last column; its behaviour (approach rules, rounding, compensation) is the Klartext note §4. **New:** the numbers, and that the interpolation is modal by its G code. In Klartext each block names its path function.

*One block* marks a code that counts only for its block: `G04 G07 G24 G25 G26 G27 G39 G51 G79 G98 G99` `[426 388; 530c 650–651]`. The TNC 640 table marks only `G04` `[640 587–592]`; the behaviour described in the text is the same. **≠** marks a meaning other than the Fanuc milling meaning of the same number.

### 4.1 Straight moves and corners

| Code | Meaning | | Source | Klartext |
|---|---|---|---|---|
| `G00` | rapid | | `[426 388; 640 587]` | `L … FMAX` |
| `G01` | straight line at feed | | same | `L` |
| `G07` | one axis only, parallel to it; one block | ≠ | `[426 388; 640 587]` | axis key |
| `G24 R` | chamfer of length `R`, between two straight blocks in the plane | ≠ | `[640 158; 530e 84]` | `CHF` |
| `G25 R` | corner rounding | ≠ | `[640 159]` | `RND` |
| `G26 R`, `G27 R` | tangential approach, departure | ≠ | `[640 147]` | `APPR CT`, `DEP CT` (nearest) |

`G24` and `G25` are blocks of their own, behind the corner point; they are no words in the move as Fanuc's `,C` and `,R`.

### 4.2 Arcs

| Code | Meaning | | Source | Klartext |
|---|---|---|---|---|
| `G02`, `G03` | clockwise, counter-clockwise, round the centre `I J K` or with radius `R` | | `[640 160–162]` | `C … DR-`, `C … DR+`, `CR` |
| `G05` | arc **without a direction**: the last programmed direction counts | ≠ | `[640 161–162]` | `C` without `DR` |
| `G06` | arc that continues the previous element tangentially | ≠ | `[640 164]` | `CT` |
| `G29` | the last position becomes the pole or centre | ≠ | `[426 388; 640 160, 169]` | `CC` alone |

- `R` positive is an arc up to 180°, negative a larger one; a full circle with `R` needs two blocks `[640 161–162]`.
- With a centre, a full circle writes the end point equal to the start; one coordinate is enough, as in `N80 G02 X+0 *` `[640 167]`.
- Start and end may differ in their distance from the centre by 0.016 mm (a machine setting) `[640 161]`.

### 4.3 Circle centre and pole

`I`, `J`, `K` are the **absolute** X, Y, Z coordinates of the centre. They usually stand in a block of their own, **before** the arc, and stay in force until they are changed. Behind `G91` they are measured from the last tool position `[426 120–121; 640 160]`.

```text
N130 I+60 J+40 *
N140 G01 G41 X+85 Y+40 F500 *
N150 G02 X+60 Y+15 *
```

In `N150` neither a centre nor a radius is written, and the block is complete. On a Fanuc control the centre is written in the arc block, from the arc's start.

The letters also choose the plane: `I J` XY, `K I` ZX, `J K` YZ `[640 160]`. A sample moves in polar coordinates about `I K` while `G17` is active `[640 330–332]`, so the plane of a polar move follows the pole, not `G17` (verify).

### 4.4 Polar moves

| Code | Meaning | | Klartext |
|---|---|---|---|
| `G10`, `G11` | straight line, polar, rapid or feed | ≠ | `LP` |
| `G12`, `G13` | arc about the pole, clockwise or counter-clockwise | ≠ | `CP DR-`, `CP DR+` |
| `G15` | arc about the pole, last direction | ≠ | `CP` without `DR` |
| `G16` | arc, tangential, polar | ≠ | `CTP` |

`[426 128–131; 640 168–173]`

- `R` is the polar radius, `H` the polar angle. For an arc the pole is the centre, so only `H` is written.
- The angle is measured from +X in the XY plane, +Y in YZ, +Z in ZX `[640 160]`.
- `H` alone is a whole move: with `G11` in force, `N210 H+120 *` goes to 120° on the same radius `[640 169, 173]`.
- After `G26`/`G27` a block such as `N220 G40 R+55 H+180 F900 *` is polar because `G11` is still in force `[640 173]`. The same words under `G01` would be something else.
- Angle limit of an arc: ±5400° on the TNC 426 `[426 129–131]`, ±99 999.9999° on the TNC 640 `[640 170–172]`.
- Helix: only polar, with `G91`, a total angle and the height: `N230 G13 G91 H+1440 Z-6 *` `[640 171–172]`.
- Cartesian and polar words mixed wrongly are an error `[530e 294]`.

### 4.5 Plane, compensation, tool

| Code | Meaning | | Source | Klartext |
|---|---|---|---|---|
| `G17`, `G18`, `G19` | plane XY, ZX, YZ, **and the tool axis** Z, Y, X | (≠) | `[426 114, 388; 640 143]` | axis word of `TOOL CALL` |
| `G20` | tool axis is the fourth axis; TNC 426 and iTNC 530 only | ≠ | `[426 388; 530c 650–651]` | |
| `G40` | no compensation | | `[640 144]` | `R0` |
| `G41`, `G42` | left, right of the path; switched on in a straight block, not in an arc | | `[640 144–147]` | `RL`, `RR` |
| `G43`, `G44` | lengthen, shorten a `G07` move by the tool radius. **Nothing to do with tool length** | ≠ | `[426 107, 388; 530c 650; 640 587]` | `R+`, `R-` |
| `G99 T L R` | define a tool in the program; refused while the tool table is active; one block | ≠ | `[426 96; 640 128, 587; 530e 65]` | `TOOL DEF` |
| `T … G17 S…` | **tool call; it changes the tool by itself** | ≠ | `[426 104–105; 640 126–130, 165]` | `TOOL CALL` |
| `G51 T` | next tool, for the magazine; one block | ≠ | `[426 388; 530c 651]` | `TOOL DEF n` |

**The tool block:**

```text
N30 T4 G17 S6200 F900 DR+0,1 *
```

- No `M6` is needed and no length offset is called: length and radius come from the tool table with the call.
- `T` takes a number, an index (`T4.1`), a name in quotes, or a string parameter. Numbers go to 254 on the TNC 426 and to 32 767 on newer controls. `T0` is the null tool with length 0 and radius 0 `[426 104–105; 640 126–130]`.
- The block **without** `T` changes only the speed: `N95 G17 S4100 *`. But if its axis is another one (`G18` after `G17`), the control runs the tool change `[640 128–130]`.
- The speed can also be given as a cutting speed (`VC`) `[640 128–130]`; how it is written in DIN/ISO is not shown (verify).
- `M6` depends on the machine `[640 225]`. The samples use it to stop for a change by hand **before** the `T` block `[426 137, 267; 530a 361]`.
- `G99` appears mostly in older samples `[530a 357]`. Newer programs take the tool from the table `[640 126–128]`.

Some samples print the Klartext words `RL`, `R0` in G-code blocks `[530c 53; 640 55, 244]`. They look like leftovers of the Klartext manual (verify).

### 4.6 Klartext text inside a DIN/ISO program

Functions that have no G number stand in an `N` block with their Klartext words. A reader of this format needs these Klartext keywords:

| Function | Shape (our example) | Source |
|---|---|---|
| Tilt the plane | `N300 PLANE SPATIAL SPA+0 SPB+30 SPC+0 MOVE DIST60 F800 *`; also `PROJECTED`, `EULER`, `VECTOR`, `POINTS`, `RELATIV`, `AXIAL`, `RESET` | `[530c 411 and following; 640 375–405]` |
| Tool centre point control | `N310 FUNCTION TCPM F TCP AXIS SPAT PATHCTRL AXIS *`, `FUNCTION RESET TCPM` | `[640 415–420]` |
| Approach and departure | `N80 APPR CT X+10 Y+20 CCA90 R8 G41 F400 *`, `DEP …`; the compensation is a **G code** here | `[640 148–153]` |
| Free contour (FK) | `N90 FPOL X+0 Y+0 *`, `FL`, `FLT`, `FC`, `FCT` with `IX`, `PR`, `IPA`, `DR+`, `CCX`, `CLSD+` | `[640 178–183]` |
| Blank other than a box | `BLK FORM CYLINDER …`, `BLK FORM ROTATION …` | `[640 94–95]` |
| Text and formulas | `DECLARE STRING QS1 = "…"`, `N95 Q8 = Q2 + 3` | `[640 302–307]` |
| Contour formula | `DECLARE CONTOUR QC1 = "NAME"`, `QC10 = QC1 \| QC2` | `[530a 434–439]` |
| Others | `FUNCTION FEED`, `DWELL`, `COUNT`, `PROG PATH`; `SEL CORR-TABLE`, `FUNCTION CORRDATA` | `[640 351, 422, 572]` |

In these pieces the **addresses have several letters** (`SPB`, `DIST`, `LEN`, `CCA`, `PR`, `MB`), while blanks between G-code words may be missing. This mix is what neither of gEdit's two reading modes covers (§9.2, row 3).

`LN` blocks (straight line with surface normals, from CAM) are described only in the Klartext manuals. The DIN/ISO manual names them as an example of text that the keys cannot enter and that has to be typed as free text `[640 194, 423]`. So they may occur; no sample shows one (verify).

### 4.7 Blank, datum, unit and the rest

| Code | Meaning | | Source | Klartext |
|---|---|---|---|---|
| `G30`, `G31` | smallest and largest corner of the blank for the graphics | ≠ | `[426 75, 388; 640 93]` | `BLK FORM 0.1`, `0.2` |
| `G38` | stop; an M function may stand with it | ≠ | `[426 388; 640 224]` | `STOP` |
| `G50` | program protection, TNC 151 only | ≠ | `[151 262]` | |
| `G53`, `G54`, `G28`, `G72`, `G73`, `G80`, `G247` | coordinate changes, §5.6 | ≠ | | |
| `G70`, `G71` | inch, mm; first block | ≠ | `[426 388]` | `INCH`, `MM` |
| `G90`, `G91` | absolute, incremental (§3.3) | (≠) | | `X`, `IX` |

There is **no `G92`, no work offset `G55`–`G59`, no `G94`/`G95`/`G96`/`G97`, no `G20`/`G21` for the unit and no `G53` for machine coordinates** in any of the G tables `[426 388; 530c 650–652; 640 587–592]`. Machine coordinates are `M91`.

### 4.8 The codes that mean something else than on Fanuc

This is the list that drives the code file's help texts and the risk of opening a `.I` file as Fanuc.

| Fanuc reads | DIN/ISO means |
|---|---|
| `G05` high-speed mode, `G06.2` spline, `G07` cylindrical | arc without direction, tangential arc, one-axis move |
| `G10` data setting, `G11` end of it | polar rapid, polar line |
| `G12`, `G13` (circle pocket on some machines) | polar arcs |
| `G15`, `G16` polar mode off and on | polar arcs |
| `G20`, `G21` inch and mm | `G20` tool axis; `G21` none |
| `G28`, `G30` reference point | **mirror**, blank corner |
| `G29`, `G31` | pole, blank corner |
| `G43 H`, `G44 H` tool length | one-axis radius correction |
| `G50`, `G51` scaling | protection, tool preselection |
| `G53`–`G59` machine coordinates and work offsets | datum shift from a table (`G53`), **datum shift** (`G54`), probing (`G55`), old contour cycles (`G56`–`G59`) |
| `G60`, `G62` | point table, tolerance |
| `G73`, `G74`, `G76` drilling cycles | **rotation**, slot, pocket |
| `G80` cycle off | **tilt the working plane** |
| `G83`–`G86` drilling, called by every position block | drilling cycles that are only **defined**; a call is needed |
| `G98`, `G99` return level | label, tool definition |
| `M89`, `M97`, `M98`, `M99` | modal cycle call, small contour steps, **open contour corners**, **cycle call** |
| `M06` changes the tool | the `T` block does; `M06` depends on the machine |

Codes that mean the same: `G00 G01 G02 G03 G17 G18 G19 G40 G41 G42 G90 G91`, the dwell `G04` (with `F` in seconds), and `M00 M01 M02 M03 M04 M05 M08 M09 M30`.

The most dangerous ones, read as Fanuc: `G28 X` (mirror, taken for a reference return), `G54 X+10` (shift, taken for "offset 1 and a move"), `G80 A+30` (tilt, taken for "cycle off"), and `M98`/`M99` (taken for subprogram call and return).

### 4.9 M functions

**Carries over:** the numbers and their effect are those of Klartext, because the two languages share one M table `[426 387; 530c 649–650; 640 224–243, 573–574]`. The Klartext code file's M entries can be copied; what differs is the wording of the help ("in an `L` block").

Functions that change what a position means, or where the tool ends:

| Code | Effect | Counts | Source |
|---|---|---|---|
| `M91` | positions from the machine datum; the tool length is not applied. Behind `G91`: from the last `M91` position | block | `[640 226–227]` |
| `M92` | positions from a point the builder set; tool length not applied | block | `[640 226–227]` |
| `M130` | positions refer to the untilted system, while the plane is tilted | block, straight blocks without compensation | `[640 228]` |
| `M128` … `M129` | the tool tip stays on its path while rotary axes turn; `F` limits the compensating move | until `M129` or the program end | `[640 409–410]` |
| `M140 MB…` | retract along the tool axis, by a distance or `MB MAX`; rapid without `F` | block | `[640 238–239]` |
| `M94` | reduces the display of a rotary axis below 360° | block | `[640 407–408]` |
| `M126` … `M127` | rotary axes take the short way | modal | `[640 406–407]` |
| `M97`, `M98` | special corner treatment under compensation | block | `[640 229–230]` |
| `M120 LA…` | look ahead for the compensated contour | modal | `[640 234–235]` |
| `M118 X… Y…` | handwheel movement on top, with limits | block | `[640 236–237]` |
| `M138` | which axes take part in tilting | modal | `[640 412]` |
| `M114` … `M115` | older correction of the machine geometry; not on the TNC 640 | modal | `[426 387; 640 574]` |

`M128` must be off before a tool call and before `M91`/`M92` `[640 409, 414]`.

Cycle calls by M: `M99` once, `M89` modal; `M89` depends on the machine `[640 573; 530a 303–304]`. Spindle orientation: `M19`/`M20` after `G36`, dependent on the machine `[530a 480]`.

Not in the Klartext code file today, so they need entries of their own: `M97 M101 M102 M103 M107`–`M111 M118 M120 M130 M134 M135 M138 M141 M143`–`M145 M148 M149 M197`, and for older controls `M90 M104`–`M106 M112`–`M115 M124 M142 M150 M200`–`M204`.

---

## 5. Cycles

**Carries over:** what a cycle does, its `Q` numbers, their meaning, sign and order, and the state "defined, waiting for a call" (Klartext note §6). A shared Q number means the same in every cycle `[530a 300]`. **New:** the spelling of the definition, the calls, and the older one-block `P` cycles.

### 5.1 Two generations of cycles

| | Old cycles | Q cycles |
|---|---|---|
| Numbers | `G36 G37 G39 G53`–`G62 G72`–`G78 G80 G83`–`G86` | `G2xx`, `G4xx`, `G12x`, `G13x` |
| Parameters | `P01`, `P02`, … by place, or plain axis words | `Q` assignments |
| Lines | one block, ends in `*` | one line or several (§5.2) |
| Number in Klartext | another one (§5.5) | **the same** from 200 on |

An old cycle: number and value are two texts, with a blank between them, and the value may have no sign.

```text
N160 G83 P01 +2 P02 -24 P03 +6 P04 0,5 P05 120 *
```

`P01` clearance, `P02` depth, `P03` infeed, `P04` dwell, `P05` feed `[426 158]`. In `G84` `P03` is the dwell and `P04` the feed `[530a 361]`; in `G86` `P02` is the pitch `[530a 359]`. **The meaning of `P03` depends on the cycle**, so each needs its own page.

### 5.2 Definition of a Q cycle

Three printed or possible forms:

```text
N160 G200 Q200=2 Q201=-24 Q206=120 Q202=6 Q210=0 Q203=+0 Q204=50 Q211=0,2 *
```

One block with `*`: the form of the TNC 426 manual `[426 164–166]`.

```text
N160 G200 DRILLING
Q200=2 ;CLEARANCE
Q201=-24 ;DEPTH
Q206=120 ;PLUNGE FEED
N170 G79 *
```

Number and dialog name, one assignment per line, no `*`: the form of all newer manuals `[530a 302, 313, 340, 357; 530c 57; 640 66]`. The name behind the number and the `;` texts come from the control's dialog language.

The third form is the second with ` ~` at the end of each line but the last. No DIN/ISO source shows it; Klartext files are written that way.

The value may be a number, a Q parameter (`Q210=Q1`), or a feed word such as `FAUTO` `[530a 302]`.

### 5.3 Calls

| Form | Effect | Source | Klartext |
|---|---|---|---|
| `G79` | calls the last defined cycle at the current position; a block of its own, an M function may follow | `[530a 303]` | `CYCL CALL` |
| `M99` in a positioning block | calls it once, after the move | `[530a 303–304]` | same |
| `M89` … `M99` | calls it after every positioning block, until `M99`, `G79` or a new definition | `[530a 304]` | same |
| `G79 PAT`, `G79 "PAT" F… M3` | calls it at every point of the selected point table | `[530a 303, 361]` | `CYCL CALL PAT` |
| `G79:G01 X… Y… Z…` | moves to a position in all three axes, then calls | `[530a 303–304]` | `CYCL CALL POS` |

A point table is selected with `%:PAT: "TABLE"` `[530a 361]`. After a definition and a call by `M99`, the next blocks are often positions only, each with `M99`.

Not called, active from their definition: `G04 G37 G120 G220 G221 G62` and all coordinate changes `[530a 303]`. That list still prints two numbers of the Klartext scheme (`G14`, `G20`) for `G37` and `G120`.

### 5.4 Contour cycles

| Code | Klartext | Job |
|---|---|---|
| `G37 P01 1 P02 2 …` | 14 | the labels of the partial contours, at most 12 `[530a 402]` |
| `G120` | 20 | depth, allowances, clearances `[530a 401]` |
| `G121`, `G122`, `G123`, `G124` | 21–24 | pre-drill, rough, finish the floor, finish the side |
| `G125`, `G270` | 25, 270 | contour train, its data |
| `G127`, `G128`, `G129`, `G139` | 27, 28, 29, 39 | cylinder surface |
| `G56`–`G59` | 6, 15, 16 | the first contour cycles, TNC 426 and iTNC 530 only `[426 388; 640 574]` |

The contours stand in subprograms behind `M2`/`M30`. Which side the compensation is on decides between pocket and island: inside, clockwise `G42`; outside, clockwise `G41` `[426 387; 530c 652]`. So **mirroring or turning round such a subprogram changes the part**, as in Klartext.

`%:CNT: "NAME"` selects a program with a contour formula `[530a 434–439]`.

### 5.5 From the Klartext number to the DIN/ISO number

From 200 on the number is the same: `CYCL DEF 200` is `G200`. The headings of the cycle manuals say so for each cycle ("cycle 200, DIN/ISO: G200") `[640z 87 and the following headings; 640m 177]`. Below 200 the number changes:

| Klartext | DIN/ISO | | Klartext | DIN/ISO |
|---|---|---|---|---|
| 0 | `G55` `[640m 177–178]` | | 14 | `G37` |
| 1 | `G83` | | 17 | `G85` |
| 2 | `G84` | | 18 | `G86` |
| 3 | `G74` | | 19 | `G80` |
| 4 | `G75` clockwise, `G76` counter-clockwise | | 20–25 | `G120`–`G125` |
| 5 | `G77` clockwise, `G78` counter-clockwise | | **26** | **none** |
| 6 | `G57` | | 27, 28, 29 | `G127`, `G128`, `G129` |
| 7 | `G54`, with a table `G53` | | 30 | `G60` |
| 8 | `G28` | | 32 | `G62` |
| 9 | `G04` | | 39 | `G139` |
| 10 | `G73` | | 15 | `G56` |
| 11 | `G72` | | 16 | `G58` clockwise, `G59` counter-clockwise |
| 12 | `G39` | | 200 and up | the same number |
| 13 | `G36` | | | |

The pairs 7 to 14 and 18 to 39 are headings or table rows of the cycle manuals. The pairs **1 to 6, 15, 16 and 17** were formed by matching the names in two lists `[426 388]` and `[640 574–576]`, not read as a pair (verify). Cycle 26, scaling per axis, has a heading without a DIN/ISO number `[640z 237]`.

### 5.6 Coordinate changes

| Code | Form | Ends with | Source |
|---|---|---|---|
| `G54` datum shift | `N200 G54 G90 X+30 Y-7,5 *`; `G91` is counted from the shift in force; rotary axes allowed; with `REF` in the block it counts from the machine datum | `G54 X+0 Y+0 Z+0` | `[426 240; 530a 459–460]` |
| `G53` shift from a table | iTNC 530 `G53 P01 5 *`, TNC 426 `G53 #5 *`; the table values are always absolute; `%:TAB: "NAME"` selects the table | a table row with zeros, or `G54` with zeros | `[426 241–243, 388; 530a 461–462]` |
| `G247` preset | `G247 Q339=4`; **cancels a datum shift** | | `[530a 465]` |
| `G28` mirror | names the axes: `G28 X *` | `G28 *` alone | `[426 244, 387; 530a 466–467]` |
| `G73` rotation | `G73 G90 H+30 *`, or `G91` on top. **It switches the radius compensation off** | `G73 G90 H+0` | `[426 245, 387; 530a 468]` |
| `G72` scale | `G72 F0,995 *`; in the plane or in all three axes, by a machine setting | `G72 F1` | `[426 246, 387; 530a 469]` |
| `G80` tilt | `G80 A+0 B+30 C+0 *`, on some machines with `F` and a clearance for the rotary axes; spatial or axis angles by a machine setting | `G80` with zeros, then `G80 *` alone | `[426 247–250; 530a 470]` |

After a rotation or a tilt, the axes have to be moved before it shows in each of them `[426 245, 248]`. They act from their definition, without a call, until they are reset or another program is chosen; a machine setting decides whether `M2`/`M30` ends them `[426 239; 530a 459]`. They stay in force **after** a called program ends `[640 253]`.

`G28` mirrors the direction of milling and of the compensation. The TNC 426 manual says the change of direction does not apply to machining cycles `[426 244]`. The iTNC 530 manual repeats that sentence and says on the same page that the milling cycles from 200 on do change, except `G208` `[530a 466]` (verify).

These are the codes where the file is easiest to misread. In the code file they are "data" and "open a frame", exactly as `CYCL DEF 7`, `8`, `10`, `11` and `19` are today.

### 5.7 Other cycles and probing

- `G04 F0,8` dwell, up to 3600 s `[530a 478]`; `G36 S45` spindle angle `[530a 480]`; `G39 P01 7` makes a program a cycle, called with `G79`/`M99` `[530a 479–480]`; `G62 T0,03` tolerance, newer controls with a filter mode and a rotary tolerance `[426 256; 530a 481–483]`.
- `G220`, `G221` hole patterns: they call the active cycle themselves `[530a 303, 396]`.
- `G230`–`G233`, `G60` face and data milling. `G60` and `G230`/`G231` are not on the TNC 640 `[640 575–576]`.
- Probing has the Klartext numbers: `G400`–`G405`, `G408`–`G419`, `G420`–`G427`, `G430`, `G431`, `G440`…, `G450`…, `G460`…, `G480`…; plus `G55` for cycle 0 `[530c 651–652; 640 590–592]`. `G440` (axis shift) is listed for the iTNC 530 only, `G441` (fast probing) for both. The block form of `G55` is printed for the TNC 426 only: the number of the result parameter behind `P01`, the axis and the direction behind `P02`, then the position to probe `[426 325–326]`.

### 5.8 What can be derived from the Klartext code file, and what cannot

`src/lib/data/codes/heidenhain.json` stores a cycle as one entry: `code` (`CYCL DEF 200`), `sets.cycle`, `params` with `address` (`Q200`), `label`, `required`, `min`/`max`, `position`, `expandRole`, and for two cycles an `expand` block. It has 47 entries `CYCL DEF n`: 30 from 200 on, 17 below.

**Mechanically, by a rule:**

| Part | Rule |
|---|---|
| 30 cycles from 200 on | `CYCL DEF n` becomes `Gn`. `params`, limits, roles and descriptions stay, after the wording check below |
| 7 contour cycles, the numbers 14 and 20–25 | the number by the table in §5.5; 20–25 keep their `Q` parameters |
| 9 others (7–13, 19, 32) | the number by the table. **Flags** stay (`axisWords: "data"`, `frame: "open"`, …) |
| M functions | unchanged |
| Path functions, compensation, `CC`, `TOOL CALL` | meaning and flags by the tables in §4; the entry is a new one |

**Not mechanically:**

- **Cycle 26** has no G code; its entry is dropped.
- **The words of the short cycles.** Klartext writes sub-blocks (`7.1 X+10`, `10.1 ROT+30`, `11.1 SCL 0.98`); DIN/ISO writes `X`, `H`, `F`, `T`, `S`, `P01`. `frameZeroWords: ["ROT"]` has to become `["H"]`, and so on: five cycles, by hand, with their page.
- **Cycles 7 and 14** split or change shape: `G53`/`G54`, and `G37` with `P` words instead of label numbers.
- **The old `P` cycles** `G74`–`G78`, `G83`–`G86`, `G56`–`G59` are not in the Klartext file at all.
- **Which control has which cycle.** The Klartext file holds the TNC 640 set. An old DIN/ISO program may use `G210`–`G215`, `G230`, `G231`.
- **Optional parameters** added later (`Q395`, `Q208`, …) are not in the TNC 426 cycles. The entry allows them as optional; a check must not demand them.
- **Descriptions** that name Klartext syntax ("sub-blocks", "`L` block", "`CYCL CALL`"): text search and rewriting by hand.
- **Templates.** 16 of the 29 Klartext templates contain a `CYCL DEF`. The Q lines carry over; the frame does not (`~`, `R0 FMAX M99`, block numbers), and **which file form to write is open** (§5.2).

The derivation should be a script that is run once and a test that compares the two files for ever after: same parameters for every shared cycle. Two hand-kept lists would drift apart.

---

## 6. Labels, calls, Q parameters

**Carries over:** label ranges, the rules for `LBL 0`, nesting, Q parameter ranges (Klartext note §7). **New:** all spellings.

### 6.1 Labels

| Form | Meaning | Source | Klartext |
|---|---|---|---|
| `G98 L4` | sets label 4 | `[426 258; 640 246]` | `LBL 4` |
| `G98 L "SLOT"` | sets a named label (TNC 640, iTNC 530) | `[640 246–248]` | `LBL "SLOT"` |
| `G98 L0` | end of a subprogram | `[640 246–247]` | `LBL 0` |
| `L4,0` | calls the subprogram once | `[426 258–260; 640 248]` | `CALL LBL 4` |
| `L4,3` | repeats the program part three **more** times | `[640 249]` | `CALL LBL 4 REP 3` |
| `L "SLOT",0` | calls by name | `[640 248, 257]` | `CALL LBL "SLOT"` |

`L0` cannot be called `[640 248]`. Labels: up to 254 on the TNC 426 `[426 258]`, 1000 on the iTNC 530 and 65 535 on the TNC 640 `[640 246, 570]`; up to 65 534 repeats `[640 249]`. Nesting depth of subprograms on the TNC 640: 19 `[640 256]` or 20 `[640 570]`, the same manual says both.

One sample writes `L10,6` in the same form with a blank definition of a rotated pattern `[530a 476]`; in no sample does the second number miss.

### 6.2 Programs

| Form | Meaning | Source |
|---|---|---|
| `%NAME` | calls a program (Klartext `CALL PGM`) | `[426 260–262; 640 251–253]` |
| `%:PGM: "PATH"`, then `%<>%` | selects a program, then calls the selected one | `[640 252–254]` |
| `%:TAB:`, `%:PAT:`, `%:CNT:` | selects a datum table, a point table, a contour program | `[530a 361, 434, 462; 640 251–255]` |
| `G: :` | a program as a machining cycle | `[640 251–252]` |
| `G39 P01 …`, then `G79` | the same for older controls | `[530a 479–480]` |

So **a `%` inside the program is a call**, not a second program start. The called program must not contain `M2`/`M30`, or it must jump over them with a `D09` that is always true `[640 252]`.

### 6.3 Q parameters and `D` functions

Ranges on the TNC 640: `Q0`–`Q1999`, `QL0`–`QL499` local, `QR0`–`QR499` kept, `QS` strings `[640 266–270]`. As Klartext.

`Dnn` is Klartext `FN nn`:

| Codes | Job | Shape |
|---|---|---|
| `D00` | assign | `N95 D00 Q8 P01 +12,5 *` |
| `D01`–`D05` | add, subtract, multiply, divide, square root | `N96 D01 Q9 P01 +Q8 P02 +3 *` |
| `D06`–`D08`, `D13` | sine, cosine, root of a sum of squares, angle | |
| `D09`–`D12` | jump if equal, not equal, greater, less | `N97 D09 P01 +Q8 P02 +0 P03 4 *` jumps to **label 4** |
| `D14`, `D16`, `D18`, `D19`, `D20`, `D29`, `D37`, `D38` | error, print to a file, read system data, PLC and others | |
| `D23`, `D24` | circle from three or four points | |
| `D26`–`D28` | tables | |
| `D15`, `D25` | iTNC 530 only | |

`[426 269–279, 387; 640 270–305, 570]`

- `P03` of a jump is a label number, a name in quotes or a string parameter `[640 279]`.
- Text forms exist on the TNC 640: `IS UNDEFINED`, `IS DEFINED`, `SET UNDEFINED` `[640 274, 279]`.
- Formulas stand in a block without a code: `N98 Q12 = Q5 + 3 * COS Q7`. The words are `SQ SQRT SIN COS TAN ASIN ACOS ATAN LN LOG EXP NEG INT ABS FRAC SGN PI`, `^` for a power and **`%` for the remainder of a division** `[426 278–279; 640 302–304]`. So `%` has three meanings: program frame, call, remainder.

### 6.4 Klartext features without a DIN/ISO form

| Feature | What the manuals say |
|---|---|
| Cycle 26 | no G number `[640z 237]` |
| `LN` blocks | only as free text (§4.6) |
| Spline `SPL` | iTNC 530, Klartext `[640 569]` |
| `PATTERN DEF`, `GLOBAL DEF`, `TRANS DATUM` | described for Klartext and by softkey only `[640z 69–70]`. That they are, or are not, allowed in a DIN/ISO block is not said (verify) |

The rest of Klartext has either a G code or stands as Klartext text in the block.

---

## 7. Differences between the generations

Only what changes how a program **reads**.

| Topic | TNC 426/430 | iTNC 530 | TNC 620/640 |
|---|---|---|---|
| Last block | `N999999` | `N99999999` | `N99999999` |
| Cycle definition as printed | one block, `*` | several lines | several lines |
| `M136 F…` | **micrometres** per revolution `[426 387]` | millimetres per revolution `[530c 339]` | millimetres per revolution `[640 574]` |
| Datum from a table | `G53 #5` | `G53 P01 5` | (verify) |
| Old cycles `G56`–`G59`, `G74`–`G78`, `G83`–`G85` | yes | yes | **no** `[640 574–576]` |
| `G210`–`G215`, `G230`, `G231`, `G60` | yes (`G210`…) | yes | no `[640 575]` |
| `G251`–`G258`, `G24x`, `G26x` | no | most | yes |
| `G20` as tool axis | yes | yes | not in the list `[640 587–592]` |
| Named labels, tool names in quotes | numbers only `[426 258]` | yes | yes `[640 248]` |
| Free contour inside DIN/ISO | not found | not found | yes `[640 178–183]` |
| `PLANE`, `FUNCTION TCPM` | no | yes | yes |
| M functions per block | two (verify) | two `[530e 296–297]` | four `[640 224]` |
| `FU`, `FZ` | no | yes | no `[640 570]` |
| `M90`, `M104`–`M106`, `M112`–`M115`, `M124`, `M142`, `M150`, `M200`–`M204` | most | yes | no `[640 573–574]` |

`M136` is the one row where the same text means a feed a thousand times larger. gEdit cannot know the generation from the program (the nines of the last block are a hint, no proof), so a command that computes with a feed under `M136` has to say so or stop.

---

## 8. Detection

### 8.1 What decides

**The header line alone**, like `BEGIN PGM` does for Klartext. No fixture and no sample in the repository contains `% NAME G70` or `G71` in one line, and no other shipped dialect writes it:

| Dialect | Its `%` lines | Collision |
|---|---|---|
| Fanuc, Haas, Mazak | `%` alone, or `%` and a short text; rule `^\s*%\s*$`, weight 5 | none; the unit word is missing |
| Sinumerik | `%_N_NAME_MPF`; weight 5000 | excluded by the pattern |
| Okuma | `$NAME.MIN%`, `%` alone | none |
| Fixtures without a certain dialect | `%PM`, `%1` | none; no unit word |
| MillPlus IT, planned as D7.5 | not known; its note is not written yet | to check there |

**Header pattern**, weight 5000, also usable for the last block:

```text
^\s*(?:N\d+\s*)?%\s*(?!_N_)[^\s;*(%]+\s+G7[01](?!\d)(?:\s*G50)?\s*\*?\s*(?:;.*)?$
```

It was tried against every file in `tests/fixtures/nc` and the samples: no line matches. It needs a blank between the name and `G71`, because `%PLATEG71*` cannot be divided with certainty.

**The extension** `.i` is mapped to no profile today. Give it 20, as Okuma has for `.min`. An extension alone cannot win against 400 scanned lines that all start with `N`, so the profile has to score those common lines like the Fanuc profiles do.

### 8.2 Supporting rules

For a piece of a program without its header. The front part keeps a rule out of a `;` comment, a string and a Fanuc bracket comment:

| What | Pattern | Weight |
|---|---|---|
| Label with its number | `^[^;("]*(?<![A-Z])G98\s*L\s*(?:\d\|")` | 20 |
| Q function | `^[^;("]*(?<![A-Z])D\d{1,2}\s*Q[LR]?\d+\s*P0?1(?!\d)` | 20 |
| Q jump | `^[^;("*]*(?<![A-Z])D(?:09\|1[0-2])\s*P0?1(?!\d)` | 20 |
| Cycle with Q words | `^[^;("]*(?<![A-Z])G2\d\d(?!\d)[^;(]*?Q\d{3}\s*=` | 20 |
| Tool call with its axis | `^[^;("]*(?<![A-Z])T\d+(?:\.\d)?\s*G1[789](?!\d)\s*S\d` | 5 |
| Numbered block with a star at the end | `^\s*N\d+[^;("]*[^\s;("*]\s*\*\s*$` | 3 |
| Numbered block, G or M code | as `fanuc-gcode` | 1 |

All six new rules were tried line by line on every file in `tests/fixtures/nc` and on the samples: none of them matches. The Q jump rule needs the `*` in its front part, because without it the heading of a drill `D11 P1.5` in a Klartext file matches. The tests of the profile have to repeat this on every fixture, as the plan asks.

**False friends.** `G98 L2` can be Fanuc ("return to the start level", two repeats), if a program writes `L` directly behind `G98`. That order is unusual; a test with a Fanuc drilling pattern should hold that one such line does not turn a Fanuc file. In the other direction, Okuma scores `G15 H…` and `G16 H…` with 400 a line, and a DIN/ISO polar arc written without a sign (`G15 H30`) matches. Thirteen such lines among the first 400 would beat a header of 5000. The control writes a sign, so it is unlikely; a test should hold it.

### 8.3 The warning "this program is written for another control"

`src/lib/core/profiles/contradiction.ts` refuses transforms on a program that is opened in the wrong syntax family. For this format it needs a header line, and a `spares` entry for the Okuma `G15 H`/`G16 H` marker. It compares **families**, so it can warn only if this dialect has a family of its own. That matters: today a `.I` file is opened as Fanuc, and Fanuc's comment and code rules damage it (§2.5, §4.8).

---

## 9. The decision: a family of its own, or the ISO family

### 9.1 How the families are built today

A "syntax family" is the value `grammar` of a profile: `iso`, `klartext`, `okuma`, `sinumerik`. Reading the sources gives a clear split:

| Part | Switches on `grammar`? |
|---|---|
| Colouring: `src/lib/core/grammar/index.ts` picks `iso.ts`, `klartext.ts`, `okuma.ts` or `sinumerik.ts` | **yes** |
| Profile type, validator, schema (`types.ts`, `validate.ts`, `schemas/profile.schema.json`): the list of the four names | **yes** |
| The wrong-dialect warning (`contradiction.ts`), the "uncertain" margin in `detect.ts` | **yes**, compares families |
| Print (`src/lib/app/print.ts`) | a few places, for `okuma` and `klartext` |
| Sample programs of the profile form (`src/lib/data/samples`) | one file per family and machine type |
| Tokenizer (`src/lib/core/nc/tokenizer.ts`) and lexer (`lex.rs`) | **no**: options only |
| All of the crate `gedit-nc`: `block.rs`, `modal.rs`, `walker.rs`, `path.rs`, the commands | **no**: options and code entries only |

So the plan's question is smaller than it looked. **No second lexer is needed in either case.** The family decides colouring, warnings and the sample; the lexer work is the same for both options.

### 9.2 What the format needs, place by place

"Data" means an option or entry flag that exists. "Code" means a change in the program, in TypeScript and Rust alike where both read it.

| # | Need | Tokenizer and lexer | Blocks, state, path | Answer |
|---|---|---|---|---|
| 1 | Block end `*` | an operator token already; glued to a word (`M3*`) it is separated, because this format is read as packed words | nothing reads it; templates must write it | data |
| 2 | Header and last line | `syntax.header` reads the first one only at the start of a line; the last one stands behind `N`. `syntax.programNames` takes a name anywhere and covers both, and the calls. `tapeMarker: false` | `%NAME` in a block must count as a **call**; today a name token is nothing to the commands | reading: data. Call: **code** |
| 3 | Klartext words between packed words: `SPB+30`, `DIST60`, `MB40`, `DR+0,1` | the packed mode takes one letter as the address, so `MB40` becomes `M` and **a B axis at 40**, and `DR-0,1` becomes `D` and a radius. The spaced mode (Klartext) reads these, but fails on `S4000*` | | **code**: a list of long addresses. The scan exists for a machine's extra axis names (`extraAxisNames`) and can be generalized |
| 4 | Several-line cycle definitions | `continuation: "~\\s*$"` for the `~` form; `continuationStart` (made for Okuma's `$` lines) for lines that begin with `Q… =` and have no `N`; `freeText` for the dialog name | the block reader joins both forms today. Scale Feed finds a cycle by its head line, which works for `G200`, to be proven by goldens | data |
| 5 | `G90`/`G91` in the middle of a block | reads | the state keeps **one** mode per block, the last one written: `G90 X+45 G91 Y-8` is read as two increments | **code**, or refuse |
| 6 | Centre `I J K` in a block of its own, modal | reads | `arcCenterMode: "absolute"` exists, but the centre has to stand in the arc block. A modal centre exists only for the Klartext code `CC` (`pole: "set"`) | **code** |
| 7 | Polar blocks `R`, `H` | reads | the names `PR` and `PA` are fixed in `path.rs`. That `R` is a polar radius depends on the G code in force | **code** |
| 8 | `G05`, `G06`, `G15`, `G16`, `G24`–`G27` | reads | "last direction", tangential, corner and approach blocks are partly known from Klartext under other names | **code** |
| 9 | Tool call `T4 G17 S…` | reads | `toolCall` patterns: trigger is the `T` word, not in a block with `G99`, `G51` or `G62`. `G17` sets the plane by its entry | data |
| 10 | `D09 P01 +Q8 P02 +0 P03 4` | word `D09`; a value behind a blank stands alone and has lost its letter | an entry `D9` can carry `flow`; pairing `P03` with its value and the label is missing | highlighting: data. Jump and values: **code** |
| 11 | `L4,3` | with a decimal comma it reads as the number 4.3 | no code entry can say "every `L` word is a call" | **code** |
| 12 | Formula blocks | variables, operators; the function words as `keywords` | assignments are not computed on any Q dialect | data |
| 13 | `F`, `T`, `S`, `H` that belong to another code | | `ownWords` covers `M103`, `M128`, `M140`, `G04`, `G72`, `G36`, `G62` | data |
| 14 | Old cycles with `P01 +2` | as 10 | the value is not tied to `P01` | help: data. Any computing: **code** |
| 15 | The last block keeps its number when renumbering | | `skipContaining: ["%"]` keeps it, but also skips program calls and remainders in formulas | small **code** |

Colouring needs, whichever family: strings in quotes, the comma in numbers, `~`, program names, long addresses, the `D` functions as codes, `L` as a call.

### 9.3 Option A: a fifth family, `heidenhain-iso`

| Change | Files |
|---|---|
| The name in the lists | `types.ts`, `validate.ts`, `schemas/profile.schema.json`, `samples/index.ts` |
| The colouring | new `src/lib/core/grammar/heidenhainIso.ts` (about 250 lines, like `okuma.ts` with 300 or `klartext.ts` with 202), one `case` in `index.ts` |
| Warning and detection of the wrong dialect | `contradiction.ts`: header, one `spares` |
| Print | `print.ts`: check, probably one line |
| Sample programs | two files (the sample test asks for a mill and a lathe per family) |
| Tests | `testCorpus.ts`, a grammar test of its own, the snapshots; the schema and sample tests |

About ten files of code, two of them new, plus the tests.

**Risk for the nine shipped dialects: close to none.** Their grammar files are not touched, and a new `case` changes no existing answer.

**Risk for the new one:** what `iso.ts` learns later does not arrive here by itself. The parts that matter are shared already (`shared.ts`), and `differential.test.ts` compares every grammar with the tokenizer.

### 9.4 Option B: the ISO family with new options

| Change | Files |
|---|---|
| Colouring | `iso.ts`, `shared.ts`: strings, second decimal mark, `D` codes, long addresses, each behind an option |
| New options | `types.ts`, `validate.ts`, `schemas/profile.schema.json` |
| Wrong-dialect warning | `contradiction.ts` and `detect.ts` would have to compare **profiles** instead of families, or this dialect stays without a warning |
| Tests | snapshots of the four profiles that use `iso`, the grammar tests |

About seven files, none of them new.

**Risk for the shipped dialects: real.** `iso.ts` colours four profiles (Fanuc mill and lathe, Haas, Mazak). Rule order matters there: `H`, `D`, `L`, `I` have other roles in this format, `( )` is a comment in one and a bracket in the other, and a string rule would touch Fanuc lines with a stray quote.

**Risk for the user:** a DIN/ISO file opened as Fanuc, or a Fanuc file opened as DIN/ISO, gives no warning and its comments and blocks can be changed. This is the case that most needs the warning, because it is what happens to `.I` files today.

### 9.5 Recommendation

**Option A.** A family of its own in the editor, and the existing lexer with options in the crate.

1. The format is not ISO with extras. Its codes, its centres, its jumps and its comments are Heidenhain's; only the letters look like Fanuc.
2. The wrong-dialect warning works by family, and this is the pair of dialects that is most often confused.
3. It touches no rule of a shipped dialect.
4. The price is one grammar file and one sample pair more than option B.

The profile stands alone: **no `extends`**, neither from Fanuc nor from Klartext. The step's findings say why: lists are inherited whole and silently, and nearly every list differs. The code file stands alone too, with its shared cycles held to the Klartext file by a test (§5.8).

**Needed in both languages of the reader, whichever option:** one new option, the list of long addresses (row 3). Without it, `MB40` is an axis word. It has to be in the first version, because even the program check and a search for `B` would read it wrongly.

---

## 10. The first version

### 10.1 What each command can do

| Command | First version | Why |
|---|---|---|
| Highlighting, code help, inspector | **yes**, new grammar and data | |
| Program map | **yes**, data | `%` header, `;` headings, `G98 L`, `L…,…`, `%NAME`, tool calls, `M0`/`M1`/`G38`, end |
| Tool list | **yes**, data | row 9; goldens for `G99`, `G51`, `G62`, a speed change without `T` |
| Compare, comments, case, empty lines, print, search | **yes**, data | |
| Renumber | **yes**, with the small code of row 15 | labels carry the jumps, so numbers are free |
| Remove block numbers | refuses, data (`mandatory: true`) | the control reports a missing number |
| Remove spaces | refuses, data (`removeSpaces: "refuse"`) | Klartext words and dialog names need their blanks |
| Block skip | later | the place of `/` is open (§2.5) |
| Check Program | **a part.** Existing checks that data can switch on: words and M codes per block, refused in this state (tool call or `M91` under `M128`), cycle call without a definition, open `M89`, spindle at a tool change, spindle speed limit, tool word, brackets, lower case, stops. The program frame check needs the header and the nines | Off: tape marker, offsets, `DO`/`END`, sequence names, travel (it needs positions). A missing or repeated block number and the label rules (call of a missing label, label set twice, `L0`) would be new code; the labels need row 11 |
| Scale spindle speeds | **yes** after goldens: `S` in the `T` block, not in `G36` | whole words only |
| Scale feed rates | **second step** | `F` of rows 13 and 14, cycle feeds `Q206`, `P05`, `M136` by generation; what is not scaled has to be listed. Until then refuse |
| Translate, rotate, mirror | **refuse** | rows 5, 6, 7, 8: a wrong result would look right |
| Address arithmetic | **refuse** | a letter has too many meanings (§3.1), and `P01 +2` has lost its letter |
| Extents, backplot, run time | **refuse** | the same rows, plus calls (rows 2, 11) |
| Expand cycles | **refuse** | output needs `G00`/`G01` rules that are not proven, and calls |
| Templates and cycle forms | none, or only blocks without a cycle | the file form of a cycle definition is open (§5.2) |

**How to refuse.** Per-block refusals are not enough: the commands do not know that they misread a block with two distance codes or a polar `R`. The profile should say as a whole that its positions are not read, with one new option (for example `syntax.positionsUnread: true`) that the seven commands of the refusing rows above, the backplot and (until its step) Scale Feed ask before they start. One plain sentence: "gEdit does not read the positions of Heidenhain DIN/ISO programs yet." It is a few lines in the run frame, one option in type, validator and schema, and one test per command. It is also the switch that a later version removes command by command.

### 10.2 The cut

**In:** the profile, the grammar, the long-address option, the refusal option, a code file with the G codes of §4, the cycles of §5.5 (the old `P` cycles with help text only), all M functions of §4.9, the keywords of §4.6, detection, the wrong-dialect warning, map, tool list, renumber, the part of Check Program, a sample, 60 token lines, hand-written fixtures for the three cycle forms and both last blocks.

**Out:** everything that changes or computes positions; templates with cycles; turning and grinding cycles beyond a name; conversion between Klartext and DIN/ISO (tempting, never asked for, and not provable without a control).

**Second step**, only after a real program was seen: scale feed, label checks, then the path (rows 5 to 8) with extents and backplot, and only then translate, rotate and mirror.

### 10.3 Open questions for the owner

1. **Does anyone still use this format?** Is there a program, a post processor or a control where one file can be written? One file answers most of the points marked (verify).
2. **How does a cycle definition look in a file** (§5.2): one line, lines with `~`, or plain lines? Any TNC, or its free programming station, can show it: write a program with `G200`, save it, open it in a text editor.
3. **Which controls?** One profile for all, or help texts that name "TNC 640" and "older controls"? Proposed: one profile, with the generation named in the help where §7 has a row.
4. **Inch feed**: settled 2026-12-28, tenths on every control. Open: the feed of a cycle (`Q206`) and F under `M136` in an inch program.
5. **Is reading enough** for a first release, with every position command refusing?
6. **The name** in the dialect list: "Heidenhain DIN/ISO", short "DIN/ISO"? The short name has to be clear to somebody who thinks of Fanuc as "ISO".
7. **An English manual** and one for the TNC7 would be worth adding to the knowledge base; the format's English terms (label, pole, datum shift) are taken from the Klartext note.

### 10.4 Risks

- **Silently wrong transformations** are excluded only by the refusal in §10.1. If the option is forgotten on one command, `G90`/`G91` in one block is misread without a message. A test has to go through the list of commands, so that a new command fails until it decides.
- **`I` before an axis letter** (§3.3) and the comma in `L4,3` (§3.2) are two places where a correct-looking token is wrong.
- **Detection.** The header is safe. Without it, a `.I` file is close to Fanuc; the warning then rests on the weak rules of §8.2.
- **MillPlus IT** (D7.5) also calls its cycles with `G79`. Its note has to test its markers against this profile.
- **The manuals print slips**: missing `*`, missing `N`, Klartext words in G-code blocks `[640 55, 244, 274]`. A check that is as strict as the prose would report the manual's own samples. Start with few rules.
- **Two code files with the same cycles** drift apart without the test of §5.8.

### 10.5 What the documentation may say

No real program was read. Unlike Klartext, Okuma and Sinumerik, this dialect would ship from manuals alone. So:

- **Allowed:** "written from the programming manuals of the TNC 426/430, iTNC 530, TNC 620 and TNC 640; not tried on a real program or a control."
- **Allowed:** a list of what works and what refuses.
- **Not allowed:** "supports Heidenhain DIN/ISO" without that sentence, a claim about the TNC7, or a claim that files from a control are read whole. The cycle form of §5.2 is the reason.
- Every entry stays "review pending" until somebody reads it on a control.

---

## 11. Where the manuals disagree or are silent

| Topic | One side | Other side |
|---|---|---|
| Last block | six nines `[426 75; 530a 459]` | eight nines `[530a 357; 640 92]` |
| `%` in the last block | with `[640 54, 92]` | without `[640 55–56; 530c 53]` |
| Inch feed | tenths of an inch per minute (340 135-17, p. 468; `[426 94]` names inch/min in general) | the same `[530a 192, 647; 640 124, 360]` |
| `M136` | micrometres `[426 387]` | millimetres `[530c 339; 640 574]` |
| `G00` | counts for its block `[640 124]` | stays in force `[640 149, 165–167; 530c 166]` |
| `G53` | number behind `#` `[426 241, 388]` | number behind `P01` `[530a 461]` |
| M functions per block | two `[530e 296–297]` | four `[640 224]` |
| Axes per block | five `[530e 296–297]` | six `[640 143]` |
| `FU` on the TNC 640 | not available `[640 570]` | mentioned `[640 232]` |
| Nesting depth, TNC 640 | 19 `[640 256]` | 20 `[640 570]` |
| Mirror changes the milling direction of a cycle | no `[426 244]` | both answers on one page: no, and yes for the cycles from 200 on except `G208` `[530a 466]` |

**No answer in any manual we have:** the file form of a cycle definition and of `~`; the place of `/`; the order of the words; the longest block; whether small letters are read; the encoding; whether the name in the header must equal the file name; whether `% NAME` may have a blank; whether a call `L1` needs its count; whether `SQ10` without a blank is the square; whether a number may end in a comma (`S1500,`); whether capital and small letters differ in names; the block form of `G: :` `[640 251–252]`; whether `PATTERN DEF`, `GLOBAL DEF` and `TRANS DATUM` may stand in a DIN/ISO program; anything about the TNC7.
