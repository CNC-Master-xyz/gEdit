# Syntax note: Hurco ISNC, milling (and why BNC is not its sister)

Proposed dialect id: `hurco-isnc` (name open), a **child** of the shipped Fanuc mill profile `fanuc-gcode` (step D7.3 of [more-dialects.md](../more-dialects.md)). This is a **difference note**: it says only what a Hurco control with its Industry Standard NC editor (**ISNC**) reads differently from, or in addition to, the shipped Fanuc mill data (`src/lib/data/profiles/fanuc-gcode.json`, `src/lib/data/codes/fanuc.json`). What is not mentioned here is as in [syntax-fanuc.md](syntax-fanuc.md).

It also records the decision the plan asks for: **Basic NC (BNC) does not become a second child of `fanuc-gcode`, and it is left out of D7.3** (§2). Everything from §3 on is about ISNC unless a line says BNC.

Marks: **(verify)** = the manual leaves it open, contradicts itself, or only absence from a list speaks for it. Page numbers are PDF pages. Nothing here was tried on a machine.

---

## 1. Scope and sources

In scope: text NC programs for Hurco machining centres. Out of scope: the conversational programs (`.HD3`, U4 21, 35-36).

| Short | Document | Language, date, pages | Covers |
|---|---|---|---|
| **W** | WinMax Mill NC Programming, r0116-310, rev. J | English, December 2011, 265 p. | BNC and ISNC. **The main source** |
| **WG** | WinMax Mill NC Programming, r0116-310 | German, 278 p.; the page numbers differ from W | the same manual; used where a format is unreadable in W |
| **W08** | WinMax NC-Programmierhandbuch, r0116-101 | German, 2008, 204 p. | BNC and ISNC, the older state |
| **U4** | Ultimax 4 Optionshandbuch NC-Programmierung, r0121-301, rev. A | German, 2004, 159 p. | one NC format only, and it is the BNC one (§1.2) |
| **PP** | Hurco's instruction for post-processor makers, WinMax Mill | English, 6 p. | what CAM output has to look like, BNC and ISNC |
| **BZ** | Drilling cycles, WinMax V8, BNC, 3 axes | German, 13 p. | BNC sample with remarks |
| **X5**, **RA**, **AB** | BNC samples with tilted planes: "X5 universal HNC" (5 p.), rotary-axis work with `G68.2` on VTXU/VMXU (7 p.), "VMX AB G68.2" (4 p.) | German | CAM output, BNC |
| **S1**, **S2** | Five-axis training part, ISNC: "…5Xsim-SW" (86 p.) and "…5Xsim-SR" (100 p.) | German | CAM output, ISNC |
| **TF**, **T29**, **BB** | ISNC samples: `G84` with floating holder (4 p.), `G84` with `M29` (2 p.), back boring `G87` (2 p.) | German | CAM output, ISNC |
| **T88**, **NW** | Notes: peck depth of `G88` in BNC (2 p.); tool change and editor choice on an Ultimax (2 p.) | German | BNC, Ultimax |
| **U3** | Sample for the older Ultimax 3 (8 p.) | German | BNC, older still |
| **RP** | Sample subprogram that probes a corner for `G54`, ISNC (1 p.) | German | probing |

PP and everything below it in the table are the owner's post-processor notes, not control manuals. They show what a CAM system writes; where they contradict a manual, the note says so.

**Missing.** The knowledge base has no Hurco manual that describes ISNC, macros or subprograms **on an Ultimax 4**. NW 1-2 shows ISNC as a choice in the Ultimax editor, so it exists there as an option; which codes and settings it has stays unknown. There is also no manual newer than December 2011 (WinMax rev. J), so a later WinMax or MAX 5 state is unknown.

### 1.1 The two NC formats of a WinMax control

The control has one NC editor setting, *Basic NC* or *Industry Standard NC* (PP 1; NW 1-2). The status bar of the editor shows B or I (W 24). A program is not converted from one format to the other by the control (W 19). BNC is the standard equipment, ISNC an option that also brings macros and the call of an NC program from a dialog program (PP 1). A program read with the wrong setting shows wrong or far too large arcs, or stops with an invalid code (PP 1-2). Hurco advises post-processor makers to write ISNC, above all for five axes (PP 1, 4).

### 1.2 Ultimax 4 against WinMax

| Subject | Ultimax 4 as documented (U4) | WinMax (W, W08) |
|---|---|---|
| NC formats described | one: `G70`/`G71`, `G74`/`G75`, positive incremental cycle depth (U4 54, 59-63, 77) = BNC | BNC and ISNC |
| Program start, end | `%` required, `E` as end mark; both added by the control (U4 12, 15) | `%` may be left out (W 19-20; W08 14 says every program begins with it), `E` may be left out (W 20) |
| Order of the words in a block | fixed: `N G`, then `X Y Z A B I J K R F S T H L D M`; another order is a syntax error on loading (U4 16-17, 104) | no such rule in W 21 |
| Comments | no comment characters; blocks with `/` serve for that (U4 42) | `( … )` (W 20) |
| Dwell | `G04/30`: the value stands behind a slash, in 0.01 s (U4 14, 53, 61) | `G04 P` or `G04 X` (W 67-68) |
| Decimals | inch 3 digits before and 4 behind the point, metric 4 and 3; more is a syntax error (U4 53, 116-117); whole numbers need a point (U4 104, the samples do not keep to it) | not stated |
| Tool change | `M06` needs a `T`; a `T` alone does nothing (U4 92, 97) | `T` alone fetches the next tool, or changes it, by a setting (W 176) |
| Not in U4 at all | `O` programs, `M98`/`M99`, macros, `G10`, `G15`/`G16`, `G20`/`G21`, `G28`, `G31`, `G52`, `G53`, `G65`, `G73`, `G76`, `G93`/`G94`, the repeats `K`/`L`, `M30` | all described |
| Offsets | `H` 0-99 (U4 53) | `H` 0-200, `D` 1-200 (W 98, 92) |
| Scaling | `G51` may be nested (U4 71) | may not (W 105) |

**Decision.** The profile is **WinMax ISNC after W**. No difference to the Ultimax 4 becomes a machine setting of this child, because the only Ultimax manual describes the other format. The differences between WinMax 2008 and 2011 are additions, not changes: `G07.2 G07.3 G08.1 G08.2 G41.2 G43.4 G68.2 G68.3 G94.1 G140`, `M31 M90 M91 M126`-`M129 M140 M142`-`M149 M152`-`M159 M200` are not in W08. (W 252-254 dates some of them: `G07.2`, `G07.3`, `G08.1`, `G08.2`, `G94.1` February 2010, `G140` August 2011, `M90`/`M91` October 2011.)

---

## 2. ISNC against BNC

### 2.1 Where both read the same text differently

| Text | ISNC | BNC | Page |
|---|---|---|---|
| `I J K` of `G02`/`G03` under `G90` | distance from the start point, always | **position of the centre** in program coordinates (incremental only under `G91`, or as unsigned distances under `G74`) | W 61, 126; PP 3-4 |
| `G02`/`G03` in `G18` | right-handed, as in the other planes | left-handed: the arc **turns the other way** | W 62; W08 50; U4 63 |
| Missing `I J K` in a `G02`/`G03` block | 0 | the last value stays in force, and the first arc must have them | W 61, 66 |
| `Z` in a cycle | height (`G90`), or negative distance from `R` (`G91`) | **always positive**, a depth measured downwards from the start height (`G98`) or from the `R` level (`G99`) | W 163-164; PP 3-4 |
| `R` in a cycle | height where the feed starts; required in every cycle | positive distance down from the start height, used with `G99` only | W 159, 163 |
| `R` left over from an arc | belongs to the arc | is taken over by the next cycle as its `R` level: Hurco warns of a collision | PP 3; BZ 1 |
| `G74` | tapping, left hand | arcs within one quadrant, `I J K` unsigned | W 125-126 |
| `G75` | not there | arcs over several quadrants (default) | W 126 |
| `G84` | right-hand tapping whatever `M03`/`M04` says | right or left by `M03`/`M04` | W 135, 162 |
| `G86` | bore, stop, rapid out | bore, orient the spindle, move aside, rapid out | W 127, 139, 162 |
| `G87` | back boring | chip breaking every 1.27 mm (0.05 in) | W 142-143 |
| `G88` | bore, dwell, retract by hand | rigid tapping | W 145-146, 162 |
| `G83` | `Q` = peck depth | up to three `Z` words: whole depth, first peck, further pecks; one `Z` = drill in one go | W 132-133 |
| `Q` in `G76` | modal | not modal | WG 137-138 |
| `G20`/`G21`, `G70`/`G71` | `G20`/`G21` are the units, `G70`/`G71` do not exist | `G70`/`G71` are the units, `G20`/`G21` do not exist | W 49-51, 84, 122 |
| `F30` in an inch program | 30 in/min; 3 in/min only when a setting says so | **3 in/min** (a tenth), `F30.` is 30 | W 37, 153-154, 164 |
| `G04 P30` | 0.030 s, or 0.0030 s by a setting | 0.30 s | W 36, 67 |
| `G68 … R45` | **0.045°** | 45° | W 118 |
| `G51 X Y Z I J K` | centre and factors, or `P` for all; without `X Y Z` the letters `I J K` are the centre | centre and factors; `I` alone scales all axes; no `P` | W 105 |
| `G41 D5` | radius register 5; without `D` an error, and a point after `D` is an error | may be left out (the diameter of the tool data counts); `D5` = register, `D5.` = the value itself | W 92; PP 3-4 |
| `T1 D10. L95. M06` | `L` not; `D` contradictory **(verify)** | tool with its diameter and length | W 92, 99, 168; W08 128 |
| `H` without `G43` | not described | takes the offset (W 98), but W 99 shows it without effect **(verify)** | W 98-99 |
| `G00 X Y Z` | all three axes together | `X Y` and `Z` one after the other | W 57 |
| `M98`, `G65`, `#100`, `IF` | with the NCPP option | not there: macros belong to ISNC | PP 1; W 194 |

### 2.2 The decision on BNC

BNC is **not** a child of `fanuc-gcode`, and it is **left out of D7.3**.

1. **It is no Fanuc-like format where it counts.** Arc centres, arc direction in `G18`, cycle depth and four cycle codes mean something else for the same text. A child that inherits the Fanuc rules would show, check and change exactly these wrongly.
2. **The profile cannot say it.** `addresses.arcCenterMode` is one fixed value, `incremental` or `absolute` (`src/lib/core/profiles/types.ts`). BNC changes with `G90`/`G91` and again with `G74`. Up to three `Z` words in one block and a cycle depth counted downwards have no place in the data either. That is work on the core, not a code file.
3. **The reason is not that nobody writes it.** BNC is the standard equipment, ISNC the option (PP 1), and the CAM samples X5, RA, AB, BZ and T88 are BNC. So this is a gap, and the user guide has to name it.
4. **It can be told from ISNC in most files** (§2.3), so leaving it out does not make the ISNC child unsafe as long as the BNC signs veto it.
5. **Later:** a profile of its own, without `extends`, once the core knows an arc-centre rule that follows `G90`/`G91` and `G74`. The table above is its starting point.

### 2.3 How a file shows which of the two it is

Nothing in the file is meant to name the format: the editor setting decides (PP 1). The signs:

| Sign | Tells | Page |
|---|---|---|
| Extension `.FNC` | ISNC | PP 1, 4; samples W 64, 79, 86, 109 |
| Extension `.HNC` | BNC | PP 1, 3; samples W 65. But W 249-250 prints a macro program with `G21` under a `.HNC` name **(verify)**. The extension is a user preference (W 25) |
| `G70` or `G71` with no `P` and `Q` | BNC | W 50, 122 |
| `G20` or `G21` | ISNC | W 49, 84 |
| `G75` | BNC. CAM headers have it: `G17 G75 G40 G71` | W 126; X5 1; AB 1; BZ 1 |
| `G74` without `Z` | BNC | W 125-126 |
| Two or three `Z` words in one block | BNC (but see `G84.2` in §8.2) | W 132 |
| `T` with `D` or `L` in the `M06` block | BNC | W 168; W08 128 |
| `G04/` + number | BNC on an Ultimax | U4 61 |
| `M29`, `M98`, `G65`, `#` + number, `O` + number in the program | ISNC | W 172, 194; PP 1 |

An ISNC header of the samples: `%`, `O0001`, `G17 G21 G40 G54 G80 G90` (S1 1, TF 1).

---

## 3. Program structure

### 3.1 Names, numbers, blocks

| Element | Hurco ISNC | Against Fanuc mill |
|---|---|---|
| `%` | may stand at the beginning and at the end; not used in a subprogram (W 19-20) | may be missing |
| `E` | alone on the last line, or behind `M02`: nothing legal follows. Optional (W 20-21); a serial link needs it (W 175) | **new**. A letter with no number, not an address |
| Program number | a main program needs none (samples W 64, 79, 88); a subprogram is `O` or `:` + 4 digits, and `N10 O7162` is allowed (W 216) | the `O` line may carry an `N` in front |
| Text behind the number | `:3100(TEXT)` (W 209-210) | same |
| Block number | `N`, optional; needed as the target of `GOTO` and `M99 P` (W 19-20) | same; the control's own renumbering does not follow `GOTO` (W 19-20) |
| Block skip | `/` leaves out **the rest of the block from where it stands** (W 20), switched by *Block Skip Enable* (W 35). No numbered form | same reading; `/1`-`/9` not described |
| Comment | `( … )` (W 20) | same |
| Comments that are **data** | `#3000=n(TEXT)`: the text of the message, up to 26 characters, `n` 0-200 (W 201). `G140(J:… R:…)`: job name and address of a robot (W 160) | the second is new |
| Several G codes in a block | allowed; of one group the last counts (W 47) | same |
| An unknown G code | stops with alarm 010 (W 47; W08 38) | Fanuc: PS0010 |
| M codes per block | several (W 172); `M00`, `M02` should stand alone (W 174-175) | no number given **(verify)** |
| Units | `G20`/`G21` alone in a block, before the coordinate system (W 84). They do not change the display, which follows the units chosen on opening the editor (W 22, 84) | same codes |
| Letters | `A B D F G H I J K L M N O P Q R S T X Y Z :` (W 20); also used elsewhere in W: `C`, `U V W`, `E` | same |
| Spaces | allowed inside words and expressions (W 207) | same |

State after switching on: `G00 G17 G40 G54 G64 G80 G90 G94`, `M05 M09`, `M200 P2` (W 22, 57, 79, 93, 115, 116, 129, 150, 154, 192).

### 3.2 Numbers without a decimal point

**A length without a point is the length as written: `X50` is 50 mm** (W 36; W08 30). This is the opposite of a Fanuc with IS-B, where it is 0.050 mm. So the child needs its own number preset, and it must be the default. Four kinds of words are scaled when the point is missing:

| Word | Without a point | Setting | Page |
|---|---|---|---|
| Dwell `P`, `X` of `G04`, `P` of the cycles | × 0.001 s, or × 0.0001 s | *Least Dwell Units* | W 36, 67, 164 |
| `R` of `G68` | × 0.001°: `R45000` is 45°. A sample writes `R45` and calls it a real number, against the rule **(verify)** | none | W 118-119 |
| `P` of `G51` | × 0.001 or × 0.0001. W 106 says 0.00001 for the second **(verify)** | *Least Scaling Factor* | W 36, 105-106 |
| `F` | as written; a tenth of it when the setting is on | *Assume Feedrate .1 Increment* | W 37, 164 |

- Angles of rotary axes and the angles of `G68.2` are not named among the scaled words: as written **(verify)**.
- Dwell: 0.001 to 9999.999 s (W 68).
- `F` under `G93`: up to 6 digits before and 3 behind the point, 1/min (W 154).
- Tool vectors: up to 6 decimals, no unit (W 186; PP 5).

**For the code file:** the dwell can be a class of the preset (`dwell`, 0.001 s; a second preset with 0.0001 s). `R` of `G68` and `P` of `G51` have no class: `R` must **not** be read as an angle "as written". Until there is a rule for it, the value of a pointless `G68 R` should be shown as unknown, and the template writes a point.

### 3.3 Settings that change what a program means

| Setting | Effect | Page | For the profile |
|---|---|---|---|
| NC editor: Basic NC or Industry Standard NC | everything in §2.1 | PP 1 | not a setting of this child |
| *M6 Initiates Tool Change* | Yes (default): `M06` changes, `T` alone fetches. No: every `T` changes the tool and `M06` is ignored | W 37, 176; W08 133 | **a machine setting (variant)** |
| *Assume Feedrate .1 Increment* | §3.2 | W 37, 164 | number setting (feed per minute) |
| *Least Dwell Units* | §3.2 | W 36 | number setting |
| *Least Scaling Factor* | §3.2 | W 36 | help text |
| Macro mode A or B (B default) | which letters fill which variables | W 195, 218 | help text |
| Reference point for `G28` | tool change position or travel limit | W 36 | help text |
| Disable scaling per axis | `G51` leaves out this axis | W 36, 105 | help text |
| Own G, M, S, B, T codes | §9.2 | W 37, 227-234 | help text |
| Rapid path straight or 45° | §6.1 | W 57 | help text |
| Direction of the rotary axes to ISO | needed for `G68.2` in the CAM form | PP 4-5; S1 2 | help text |

---

## 4. Tools and compensation

### 4.1 Tool change

- `T1 M06`: `T` and `M06` in one block, in every sample (W 98-99; TF 1; S1 1). The `T` in the `M06` block is the tool that is **loaded**. The parent's `toolFrom: same-line-or-last` fits, and so does the default of its variant "T on the M6 line".
- `T` alone fetches the next tool for a later `M06`, as long as the setting of §3.3 is on Yes (W 176). With No, the `T` is the change. The variant needs a trigger on `T` for that; not on the `T` of a `G65` or of an own M code (W 176).
- `T` has up to two digits (W 168; W08 128). The CAM samples write four: `T1203 M06`, `T2361 M06` (S1 1; AB 1; RA) **(verify)**. No check on the number of digits.
- The change retracts `Z` by itself, may drive `X Y` to the change position, and orients the spindle (W 176-177). A `Z` in the change block is **ignored**, and the first `Z` after it must be absolute (W 177).
- `G43`/`G44` stay in force over a tool change (W 177). So a missing `G43` after `M06` does not mean that no offset is on; the **old** `H` may still be.
- Speed and direction come from the tool data when the program has none, for tapping cycles (W 165) and for `M03` (W 176).

### 4.2 Tool length

- `G43 H_`, `G44 H_`; `H` 0-200; off with `G49` or `H00` (W 97-98).
- **`G43` is not required.** Without it the control uses the length from the tool setup (W 97-98), and this is what Hurco recommends (W 93; W08 72). Most CAM samples have no `G43` (S1, TF, T29). So the report "tool length offset missing" must be off for this child, or on only by the machine's setting.
- With `G43` in force, an `H` alone changes the register (W 98).
- With `G18` in the same block the offset is for `Y`, with `G19` for `X`; the plane itself does not change (W 98).
- `G43.4` is something else: §7.3. It has **no `H`**.

### 4.3 Tool radius

- `G41 D_`, `G42 D_`, `G40`. `D` = number of the radius register, 1-200, required; `D00` = no offset; with a point it is an error (W 92, 94-95; W08 73; PP 4). W 92 also speaks of an offset value for the same `D5` **(verify)**; PP 4 and S2 50-52 say register.
- Left to right may change without `G40` (W 93).
- `G40` works on a `G00` or `G01` move (W 93; W08 72). Only in `G17` (W 94-95).
- `G41.2`: §7.3. `G45`-`G48`: §6.2.

### 4.4 Setting offsets from the program

| Form | Meaning | Page | Fanuc mill |
|---|---|---|---|
| `G10 L2 P_ X_ Y_ Z_ A_ B_ C_` | Work offset. `P0` external, `P1`-`P6` = `G54`-`G59`; W 76 says up to 99 and "one of six" at once **(verify)**. Under `G91` added | W 76 | same |
| `G10 L20 P_ X_ Y_ Z_` | Extra work offset, `P1`-`P93` | W 116 | same, fewer |
| `G10 P_ R_` | Length offset, register 1-200; no `L` | W 77 | older Fanuc form |
| `G10 T_ H_ D_` | Register `T`: length value `H`, radius value `D` | W 77 | **new** |
| `G10 L3 T_ H_ D_`, then lines `T_ H_ D_`, `G11` | The same as a list. **The following lines are data: their `T` is no tool call, `H` and `D` are values** | W 78 | `L3` is tool life on a Fanuc |

In these forms `T` and `P` are counts, `H`, `D`, `R` are lengths. The parent's `blockNumber.dataEntry` rule (`G10` with `L3` … `G11`) covers the block numbers; the tool list must skip the `T` lines too.

---

## 5. Coordinate systems

| Code | Hurco ISNC | vs. shipped Fanuc mill | Page |
|---|---|---|---|
| `G54`-`G59` | Work offsets 1-6; `G54` is the part zero of the part setup | same | W 115-116 |
| `G54.1 P1`-`P93` | Extra work offsets | words differ (93) | W 116 |
| `G52 X Y Z A B C` | Local shift. Off with `G52 X0 Y0 Z0`, **and with any work-offset code or `G53`** | behaviour differs | W 110, 113 |
| `G53 X Y Z` | Machine coordinates, one block, only in `G90`, rapid; the samples also have `G01 G53 … F`. Cancels `G52`. Not while `M128` or `G68.2` is on | behaviour differs | W 113-114; W08 90; PP 6 |
| `G92 X Y Z` | New part zero at the current position; moves all systems. Scaling must be off; not under `G41`/`G42` | no `S` (there is no speed limit) | W 115, 152-153 |
| `G28 X_ Y_ Z_` | Home over an intermediate point, **only the named axes**; `G91 G28 Z0` is the usual form | same | W 84-85 |
| `G29 X_ Y_ Z_` | Back over that point | same | W 84-85 |
| `G17` `G18` `G19` | Planes; all right-handed in ISNC | same | W 62, 79 |
| `G90` `G91` | Absolute, incremental | same | W 150 |

### 5.1 Rotation, scaling, mirror: how each ends

| On | Words | Off | Page |
|---|---|---|---|
| `G68` | Centre by two axes of the plane (`X Y` in `G17`); missing = current position. `R` = angle, §3.2. No nesting, no plane change while on | `G69` (no words) | W 118 |
| `G51` | (1) `X Y Z` = centre with `I J K` = factor per axis, or `P` = factor for all. (2) no `X Y Z`: `I J K` = **centre** and `P` = factor. Own block; no nesting; missing centre = current point, missing factor = 1 | `G50`, always for all axes | W 105-106 |
| `G51.1` | `X`, `Y` or `Z` = position of the mirror line, absolute. A second `G51.1` with another axis adds to the first (sample W 109). Not while `G68` is on | **per axis**: `G50.1 X0` ends the mirror in `X` only; `G50.1` with no word ends all | W 107-109 |

- While one axis of the plane is mirrored, `G02`/`G03`, `G41`/`G42` and the sense of `G68` are swapped (W 107).
- The first move after `G51.1` and after `G50.1` must be absolute (W 107).
- Factors `I J K P` are numbers, not lengths, in form (1); `I J K` are **lengths** in form (2). The parent marks them as counts, which is wrong for form (2).
- `G15`/`G16`: polar coordinates. In `G17`, `X` = radius and `Y` = **angle in degrees** (W 78-79). `G16` appears in one block with `G01` or `G00` (W 79, 250).

---

## 6. G codes against the shipped Fanuc mill data

Source for the group and the type: W 47-56, WG 52-58. "M" = modal, "N" = one block. Units: see §3.2.

### 6.1 The list

| Code | Group, type | Meaning on the Hurco, words | vs. shipped Fanuc mill | Page |
|---|---|---|---|---|
| `G00` | 01 M | Rapid. W 57 says all three axes move together in ISNC; W 58 says a rising `Z` goes first and a sinking `Z` last **(verify)** | same | W 57-58 |
| `G01` | 01 M | Straight feed move, `X Y Z A B C F`. A rotary axis alone: `F` in degrees/min | words differ: no `,C` and `,R` | W 59 |
| `G02` `G03` | 01 M | Arc, helix. `X Y Z`, `R` **or** `I J K` (from the start point), `F`. See below | words differ: no `,C` `,R`; **`R` is modal** | W 60-66 |
| `G02.4` `G03.4` | 01 M | Arc in space over two blocks: the first block is a point on the arc, the second the end point. The direction is computed, so both codes mean the same. Not with `G41`/`G42` | new | W 66-67 |
| `G04` | 00 N | Dwell, `P` or `X`, both a **time**. The value stays in force for the cycles that follow | words differ | W 67-68, 164 |
| `G05.1` | 19 M | Kind of surface finish: `P1` precise, `P2` standard, `P3` fast; `Q` = chord tolerance (length) | **different meaning** (Fanuc: `Q` = mode) | W 68 |
| `G05.2` | 19 M | Data smoothing: `P0` off, `P1` on; `Q` = tolerance, up to 0.012 mm | new | W 68 |
| `G05.3` | 19 M | Surface quality `P1.0` (smooth) to `P100.0` (quick); option | new | W 68 |
| `G07.2` | 00 M | Wrap on a cylinder on (4 and 5 axes): §7.1 | new | W 69-70 |
| `G07.3` | 00 M | Wrap off | new | W 70 |
| `G08.1` | 00 M | Safe repositioning: from here the control collects the blocks and does **not move** | new | W 70-71 |
| `G08.2` | 00 M | Collecting off; **the machine moves**: §7.2 | new | W 73-74 |
| `G09` | 00 N | Exact stop in this block | same | W 75 |
| `G10` `G11` | 00 N | Write offsets, §4.4 | `G10` words differ, `G11` same | W 76-78, 116 |
| `G15` `G16` | 17 M | Polar coordinates off, on | same | W 78-79 |
| `G17` `G18` `G19` | 02 M | Plane | same | W 79-83 |
| `G20` `G21` | 06 M | Inch, metric (ISNC only) | same | W 84 |
| `G28` `G29` | 00 N | §5 | same | W 84-85 |
| `G31` | 00 N | Probe move, §9.3. `X Y Z F` | words differ: no `P`, `Q` | W 86-87 |
| `G40` `G41` `G42` | 07 M | Radius compensation | same | W 91-95 |
| `G41.2` | 07 M | Compensation in space, §7.3. `D`, `R` = **register numbers** | **different meaning** | W 187-189 |
| `G43` `G44` `G49` | 08 M | Length offset | same; `H` may be missing | W 97-99 |
| `G43.4` | 08 M | Straight interpolation with five axes; `Q0` by tool vector, `Q1` by angles, may be left out | words differ: `Q`, **no `H`**; does not switch the length offset on | W 100 |
| `G45` `G46` `G47` `G48` | 00 N | Lengthen, shorten the move by the offset; twice the offset. `X Y Z A B C D`; `D` = register, modal | new | W 101-102 |
| `G50` `G51` | 11 M | Scaling, §5.1 | words differ; `G50` has no speed limit | W 105-106 |
| `G50.1` `G51.1` | 18 M | Mirror, §5.1 | same | W 107-109 |
| `G52` | 00 N | §5 | behaviour differs | W 110 |
| `G53` | N | §5 | behaviour differs | W 113-114 |
| `G54`-`G59` | 14 M | §5 | same, but `G54` words differ: no `P` | W 115 |
| `G54.1` | 14 M | §5 | words differ | W 116 |
| `G61` `G64` | 15 M | Exact corners on, off. What `G64` still slows down for depends on the UltiPro II option | same | W 116-117 |
| `G65` | 12 N | Macro call, or a macro instruction with `H`: §9.1 | words differ | W 217-223 |
| `G66` `G67` | 12 M | Macro call after every move, off | `G66` words differ, `G67` same | W 225 |
| `G68` | 16 M | Rotation, §5.1 | words differ: `X Y R` only, no `I J K` | W 118 |
| `G68.2` | 16 M | Tilted plane, §7.4 | **different meaning** of the words | W 120-121; PP 5 |
| `G68.3` | 16 M | Tilted plane, turning about the axes already turned; `X Y Z A B C` | **different meaning** (Fanuc: plane from the tool direction, `R`) | W 120-121 |
| `G69` | 16 M | Ends `G68`, `G68.2`, `G68.3` | same | W 121 |
| `G73` `G74` `G76` `G81`-`G89` `G84.2` `G84.3` | 09 M | Cycles, §8 | words differ | W 123-149 |
| `G80` | 09 M | Cycle off | same | W 129 |
| `G90` `G91` | 03 M | | same | W 150 |
| `G92` | 00 N | §5 | words differ: no `S` | W 152-153 |
| `G93` | 05 M | Inverse time, `F` in **every** block | same | W 154-155 |
| `G94` | 05 M | Feed per minute | same | W 153-154 |
| `G94.1` | 05 M | Keeps the feed at the tool tip while a rotary axis turns; until `G93` or `G94`. Not with `M128` or a tilted plane | new | W 155-156 |
| `G98` `G99` | 10 M | Cycle returns to the start height, to `R` | same | W 157-159 |
| `G140` | – N | Robot: `G140(J:job R:address)`; needs a dongle | new | W 160 |
| `G165` | – N | Calls a built-in probing program for the part setup, `P1000`-`P6000` with `X Y Z A`; only with `G54` in force. Not in the G table | new | W 41-42; W08 36-37 |

**Arcs, in full** (W 60-66):

- `R` stays in force until another `R` or `I J K` comes. A `G02`/`G03` block with only an end point is therefore complete: it uses the last `R` (sample W 64). `R` counts before `I J K` in the same block. Negative `R`: more than 180°.
- `I J K` become 0 with every written `G02`/`G03`, and stay in force in the blocks after it until the next one. So `G03 X_ Y_ I_ J_` / `X_ Y_` takes the old `I J`.
- Full circle: end point = start point, or no end point.
- A block with only `Z` after an arc with a valid centre is a helix (W 62-63).
- No `A B C` in an arc (W 65). An end point that is not on the arc is moved onto it (W 66).
- The checks for arcs must know the modal `R` and the modal `I J`: otherwise "arc without centre" is reported on correct programs.

### 6.2 One-shot codes and the motion mode after them

- One block only: `G04 G09 G10 G11 G28 G29 G31 G45`-`G48 G52 G53 G65 G92` (type N, W 48-51), and `M140` (W 190). Afterwards the motion mode that was in force goes on. For `G31` the manual says only that it is valid in its own block (W 86); the sample then writes `G01` again (W 88), so the mode after it is not stated **(verify)**.
- `G07.2 G07.3 G08.1 G08.2` stand in group 00 but are marked modal (W 48).
- `G02.4`/`G03.4` need two blocks, then stay modal (W 66).
- After `G80` the motion mode from **before** the cycle is back: `G00`, `G01`, `G02` or `G03` (W 129; W08 100).
- `G00`-`G03` end a cycle. **In the same block as a cycle code they are ignored** and the cycle runs, whatever the order (W 165). W 165 can also be read as if every group 00 code ended the cycle **(verify)**.

### 6.3 Not on this control: the `remove` list

None of these stands in the table of W 48-51; an unlisted G code gives alarm 010 (W 47). 42 G codes:

`G4.1` `G5` `G5.4` `G6.2` `G7.1` `G8` `G12.1` `G13.1` `G22` `G23` `G25` `G26` `G28.2` `G30` `G30.1` `G30.2` `G32` `G33` `G34` `G41.3` `G41.4` `G41.5` `G41.6` `G42.2` `G42.4` `G42.5` `G42.6` `G43.1` `G43.5` `G53.1` `G53.2` `G53.6` `G54.4` `G62` `G63` `G66.1` `G68.4` `G69.1` `G92.1` `G95` `G96` `G97`

- `G12.1`, `G13.1`, `G7.1` bring the aliases `G112`, `G113`, `G107`; they go with them.
- `G43.5`: PP 6 calls it equal to `G43.4`; W does not know it **(verify)**.
- `G53.1`: the control turns the rotary axes with `G08.2` or by the tool vector instead (§7.2, §7.4).
- `G62`, `G63`: named once in a list of modal values (W 243), nowhere described **(verify)**.
- `G95`: no feed per turn at all. The number preset needs no `feedPerRev` class.
- `G96`, `G97`: `S` is always a speed (except with `M19`, §10).
- A shop can give any number from `G01` to `G255` to a program of its own (W 37), so an unknown code is a warning, not an error.

M codes to remove: `M96`, `M97`, `M198`. Macro words to remove: `THEN` `ATN` `SQR` `RND` `POW` `ADP` `AX` `AXNUM` `POPEN` `PCLOS` `DPRNT` `BPRNT` (not in the lists of W 204-206 and 211).

### 6.4 Totals

ISNC has 86 G codes (84 in the table, and `G140`, `G165`).

| | Count |
|---|---|
| In the parent (113 G codes) and kept | 71 |
| … same | 36 |
| … words or behaviour differ | 31, of which 14 cycles |
| … different meaning | 4: `G5.1` `G41.2` `G68.2` `G68.3` |
| Added | 15: `G2.4` `G3.4` `G5.2` `G5.3` `G7.2` `G7.3` `G8.1` `G8.2` `G45` `G46` `G47` `G48` `G94.1` `G140` `G165` |
| Removed | 42 |

The 31: `G1 G2 G3 G4 G10 G31 G43.4 G50 G51 G52 G53 G54 G54.1 G65 G66 G68 G92` and the 14 cycles of §8.

---

## 7. Wrap, repositioning, tool centre point, tilted plane

### 7.1 Wrap on a cylinder: `G07.2` … `G07.3`

| Form | Words | Page |
|---|---|---|
| Rotary axis | `G07.2 X_ Y_ Z_ C_ D_ P_ L_ Q_ H_`. `X Y Z` = place of the cylinder. `C` (or `A`, or `B`): names the axis of the cylinder, and its value is the **radius, a length, not an angle** | W 69 |
| Vector | `G07.2 X_ Y_ Z_ I_ J_ K_ U_ V_ W_ R_ D_ P_ L_ Q_`. `I J K` = direction of the zero angle, `U V W` = direction of the cylinder axis, `R` = radius | W 70 |

`D` = wrap inside (a switch), `P` = lead or lag (length), `L` = height of the retract plane, `Q` = height of the safety plane (incremental lengths), `H` = turn of the pattern in degrees. A negative radius wraps inside. `U V W` and `I J K` are pure numbers.

### 7.2 Safe repositioning: `G08.1`, `G08.2`

- `G08.2 X_ Y_ Z_ [I_ J_ K_ | A_ B_ C_] [L_] [D_]` alone: retract, turn, go to the target. `I J K` = tool vector (numbers), `A B C` = angles, `L` = retract distance (length; none = to the limits), `D0`/`D1` = straight interpolation off/on (W 73-74). **It is a motion block**; the samples write `G00 G08.2 X_ Y_ Z_ I0 J0 K1` (S1 1).
- `G08.1` … `G00 X_ Y_ Z_ I_ J_ K_` / `G08.2 [L_] [D_]`: what stands between is collected; the move happens at `G08.2` to the position before it (W 74).
- WG 79-84 describes an older form in which `X Y Z` is a point in the retract plane, `A B C` the direction of the retract, `I J K` a point in the safety plane, `U V W` the plunge direction and `R1` a switch. W is the newer text (W 252 records the change), so the profile follows W **(verify)**.
- `G31` is not possible between them (W 73).
- A cycle written after `G08.2` runs along the tool vector (W 74).

### 7.3 Tool centre point: `M128`, `M129`, `G43.4`, `G41.2`

- `M128` on, `M129` off. Positions are those of the **tool tip in the coordinate system of the workpiece, wherever the rotary axes stand** (W 185). In gEdit's terms: `M128` is the TCP switch, not `G43.4`, and the coordinates turn with the table (`syntax.tcpTableCoordinates`), as the second reading found against W 185-186.
- Input as `X Y Z B C` (modal) or `X Y Z I J K` = tool vector, not modal, 6 decimals (W 185-187). Under `M128` with `G01`, `I J K` are **not** an arc centre.
- `G43.4 [Q0|Q1]` only chooses how the axes interpolate between two points (W 100).
- `G41.2 D_ R_` needs `M128`: `D` = register of the tool radius, `R` = register of the corner radius. The moves are `G01 X_ Y_ Z_ I_ J_ K_ U_ V_ W_`: contact point, tool vector, surface normal. Off with `G40` (W 187-189). `U V W` are then numbers, not axes.
- `M126`/`M127`: shortest way of the rotary axes on/off (W 183-184). `M200 P0`/`P1`/`P2`: no preference, positive, negative side of the tilt axis (W 192).
- `M140 [L_]`: retract along the tool vector, one block; `L` = distance (length, may be negative), none = to the limits (W 190). **It moves the machine**, although it is an M code.
- `M141` is in no manual. The samples write it after `G08.2` (S1 1-4; X5 2; PP 5), and S1 1 says it ends the vector output **(verify)**.

### 7.4 Tilted plane: `G68.2`, `G68.3`, `G69`

| Form | Words | Page |
|---|---|---|
| Angles | `G68.2 X_ Y_ Z_ A_ B_ C_`: new zero point, then turns about `X`, `Y`, `Z` in the order `A`, `B`, `C`. `G68.2` turns about the fixed axes of the workpiece, `G68.3` about the axes already turned | W 120-121; WG 130-131 |
| Vectors | `G68.2 X_ Y_ Z_ I_ J_ K_ U_ V_ W_`: `I J K` = direction of the new `X` axis, `U V W` = direction of the new `Y` axis. **Only in PP and the samples, not in W** | PP 5; S1 1-2; X5 2; AB 1 |

- Hurco tells post-processor makers to write the vector form and not the angles (PP 5). X5, AB, S1 and S2 do; RA also shows the angle form.
- A shipped Fanuc `G68.2` reads `I J K` as Euler angles. Here they are a direction. So every angle check of the parent must be off.
- The block does not move the machine (W 120). Planes may be stacked; each counts from the last (W 121). `G69` ends them; whether it ends one or all is not said **(verify)**.
- Cycles only when the tool stands along `Z` of the plane (W 121).
- Usual order: `G00 M140`, `G69`, `G68.2 …`, `G00 G08.2 X_ Y_ Z_ I0 J0 K1`, `M141` (S1 1-4); with collecting: `G68.2 …`, `G08.1`, `G43.4`, the target with `I0 J0 K1`, `G40`, `G08.2`, `M141` (PP 5). Older output without `G08.2` turns the axes itself, before `G68.2` (AB 1).

---

## 8. Canned cycles

### 8.1 Rules for all cycles

- **`K` and `L` are both the repeat count and mean the same.** 1 to 6, 1 when missing. `0` = keep the data and drill nothing. They belong to **every** cycle, `G73`-`G89`, and to nothing else in a cycle (W 123, 129, 163; W08 124). A repeat goes on by the step from the last position to the first hole, so it makes sense with `G91`. The parent has `K` only; both have to be in the words, as counts.
- `R` is required in every cycle (W 163). `G90`: `R` and `Z` are heights. `G91`: `R` is a negative distance from the start height (W 159), `Z` a negative distance from `R` (W 163).
- `Z` and `R` may be positive heights: with the zero point at the bottom of the part `Z99.` is a normal depth (PP 4).
- All data are modal (W 165). `G80` clears `R`, `Z`, `K`, `Q` (W 129, 165). A change to another cycle needs no `G80` (W 165).
- The dwell time is modal beyond the cycle: a `P` in a cycle, or an earlier `G04`, stays in force until `P0.` (W 164).
- `F` counts for `Z` only (W 164). Except for tapping, a cycle does not start the spindle (W 165).
- Counts and times in a cycle block: `K`, `L` = counts, `P` = time. `Q`, `I`, `J` = lengths.

### 8.2 The cycles

Positions `X Y`, bottom `Z`, plane `R`, feed `F`, repeat `K` or `L` belong to all and are not repeated below.

| Code | Hurco ISNC | Further words | vs. shipped Fanuc mill | Page |
|---|---|---|---|---|
| `G73` | Drilling with short retracts, rapid out. The retract is a setting | `Q` peck depth | `L` new | W 123; WG 133 |
| `G74` | Tapping left | `P` dwell, `Q` peck depth, only together with `M29`; `Q0` = none | `L` new | W 125; WG 135-136 |
| `G76` | Boring, orient, step aside, rapid out | `Q` step (positive), or `I J` step with sign and direction; `P` dwell | `I J`, `L` new | W 127-128; WG 137-138 |
| `G81` | Drilling | – | `L` new | W 129; WG 139-140 |
| `G82` | Drilling with dwell | `P` | `L` new | W 131; WG 141 |
| `G83` | Deep drilling, full retract to `R` | `Q` peck depth | `L` new | W 132-133; WG 142-145 |
| `G84` | Tapping right. Rigid when `M29` came before | `P`, `Q` peck depth | `L` new | W 135-136; WG 146 |
| `G84.2` | Rigid tapping right | `Q` peck depth, `P`; format shown with `M29` in front | `L` = repeat here | W 145; WG 157-158 |
| `G84.3` | Rigid tapping left | as `G84.2` | as `G84.2` | W 145; WG 157-158 |
| `G85` | Boring, feed out | – | `L` new | W 138; WG 150 |
| `G86` | Boring, spindle stop, rapid out, spindle on again | – | `L` new | W 139-140; WG 152 |
| `G87` | Back boring: down beside the wall to `R`, feed **up** to `Z` | `Q` step, or `I J`; `P` | `I J`, `L` new. `R` lies below `Z`. Not with `G98`/`G99`: error (BB 1-2) | W 143; WG 155-156 |
| `G88` | Boring, dwell, retract by hand | `I J`, `P` | `I J`, `L` new | W 146; WG 158 |
| `G89` | Boring with dwell. Out in feed after the introduction, in rapid after the steps and the table **(verify)** | `P` | `L` new | W 148, 162; WG 160 |

14 cycles, the same codes as in the parent.

Tapping:

- `F` is speed × pitch, per minute (W 135); there is no feed per turn.
- `M29` stands in its own block before the cycle (T29 1; WG 157). It stays on until `G00`-`G03` or `G80` (W 135, 179). No `S` word is described with it.
- W 145 asks for `M29` with `G84.2`/`G84.3`; the table W 162 lists them as another way to rigid tapping, next to `M29` + `G84` **(verify)**.
- W08 112 gives the peck depth of `G84.2`/`G84.3` as a **second `Z`**, W and WG as `Q`. The profile follows W.
- `M03` before a tapping cycle: when only rapid moves lie between, the spindle does not start before the cycle (WG 146; TF 2). So a tool that taps has no running spindle on the way, and that is no error.

---

## 9. Other functions

### 9.1 Subprograms and jumps

All of this needs the NCPP option (W 194).

| Form | Meaning | Page | Fanuc mill |
|---|---|---|---|
| `M98 P_` | `P` is **packed**: the last four digits are the program, up to four in front the number of runs. `M98 P60050` = program 50 six times; `M98 P1` works, `M98 P650` does not mean program 50. **No `L`, no `Q`** | W 183, 219 | packed form same; `L` and the local `Q` not described |
| `M99` | Back | W 183, 216 | same |
| `M99 P_` | Jump to block `P` | W 211, 214 | same reference |
| `G65 P_ L_ …` | Macro call, `P` = program, `L` = runs up to 999. Then arguments | W 217, 219 | same, plus limits |
| `G66 P_ L_ …` … `G67` | The same after every following move | W 225 | same |
| `G65 H_ P_ Q_ R_` | **No call.** An instruction, chosen by `H`. `H01`-`H34`: compute, `P#n` = result, `Q`, `R` = operands. `H80`-`H86`: jump, **`P` = block number**, negative = search from the start of the program | W 221-223 | new; the numbering must treat `P` as a reference, the program list must not treat it as a call |
| `GOTO n`, `GOTO[…]` | Jump in the same program; searches forward, then from the top. Negative: from the top | W 212 | same; the negative form is new |
| `IF[…]GOTO n` | Conditional jump. No `THEN` | W 212 | same |
| `WHILE[…]DOn` … `ENDn`, `DOn` … `ENDn` | Loops, **`n` 1 to 255** | W 213-214 | Fanuc: 1 to 3 |

- Subprograms are `O` or `:` + 4 digits, end with `M99`, have no `%`, and may stand **in the same file** after the end of the main program (W 109, 112, 216, 220). 15 levels; a program must not call itself (W 216).
- So the end of the main program (`M02`, `M30`) is not the end of the file.
- `M98` shares the local variables with the caller, `G65` does not (W 219).
- Arguments: the usual letters, and also `E` = `#8`; `I J K` up to ten times, up to `#33` (W 218). Only numbers, no variables (W 217), but a sample passes variables (W 248) **(verify)**. `G L N O P` are not arguments.
- In a `G65` call `T`, `S`, `F`, `H`, `D`, `M` are arguments, no commands (W 217-218; RP: `S1` = number of the work offset).
- Keywords may be cut to two letters: `WH`, `GO` (W 204, 211).

**Letters that change their kind.** A check or a unit conversion must ask for the code first:

| Letter | Length | Not a length |
|---|---|---|
| `L` | `M140`, `G07.2`, `G08.2` (distance) | cycles, `G65`, `G66` (count); `G10` (kind of data) |
| `K` | `G02`/`G03` (centre), `G51` without `X Y Z` | cycles (count); `G51` with `X Y Z` (factor); tool vector (number) |
| `P` | `G07.2` (lead) | `G04`, cycles (time); `G51` (factor); `M98`, `G65`, `G66`, `G165` (program); `M99`, `G65 H80`-`H86` (block); `G10`, `G54.1`, `G05.1`-`G05.3`, `M200` (number) |
| `Q` | cycles, `G05.1`, `G05.2`, `G07.2` | `G43.4`, `M19` (choice); `G65 H` (operand) |
| `R` | arcs, cycles, `G07.2`, `G10 P` | `G68` (angle); `G41.2` (register); `G140` (address) |
| `D` | `G10 T` (value) | `G41`, `G42`, `G41.2`, `G45`-`G48` (register); `G07.2`, `G08.2` (switch) |
| `H` | `G10 T` (value) | `G43`, `G44` (register); `G07.2` (angle); `G65` (instruction) |
| `U V W` | – | surface normal, axis direction (numbers) |
| `X` | positions | `G04` (time); `G50.1` (names the axis); `G165 P6000` (direction) |
| `Y` | positions | `G16` in `G17` (angle) |
| `C`, `A`, `B` | radius in `G07.2` | elsewhere angles |
| `S` | – | speed; `M19` (angle) |

### 9.2 Variables and own codes

- `#1`-`#33` local, `#100`-`#199` and `#500`-`#999` common; tool offsets `#2001`-`#2200` and `#12001`-`#12200`; work offsets `#2500`-`#2906`; message `#3000`; `#3005`, `#3007`, `#3101`-`#3129`, `#3201`-`#3900`; modal values `#4001`-`#4320`; positions `#5001`-`#5083`, of them `#5041`-`#5043` the current position and `#5061`-`#5063` the probe position; `#8004`-`#8146` only in macro mode A (W 235-244, 86-87).
- Operators `+ - * / ^`, `EQ NE GT GE LT LE`, `AND OR XOR`. Functions `ABS ACOS ASIN ATAN BCD BIN COS EXP FIX FUP LN MOD ROUND SIN SQRT TAN`, and **new** `DEGREES HCOS HSIN INVERSE LOG RADIANS` (W 204-206). `ATAN` has one argument (W 204-206).
- Own codes: up to 10 G codes from `G01` to `G255` (not `G65`-`G67`; a negative entry makes it modal), up to 13 M codes from `M01` to `M255` (not `M02`, `M98`, `M99`; W08 32 also `M30`), and `S`, `B`, `T` (W 37, 227-234).

### 9.3 Probing

- `G31 X_ Y_ Z_ F_`: feeds to the target and stops when the probe touches; one block (W 86-87). `M41` = touch once, `M42` = twice, default (W 180-181). `M26` = listen to the part probe, `M27` = to the tool probe (W 179). No `P`. Not with `G41`, `G42`, `G45`-`G48` (W 87); not between `G08.1` and `G08.2` (W 73).
- The samples use `G31` also as a protected approach, over two axes (RP 1).
- `G165 P1000`-`P6000`: §6.1.
- Laser tool setter: `M38`-`M50` (W 172-173, 180-181).

---

## 10. M codes

The parent has 18. 15 of them exist here, 3 do not (`M96`, `M97`, `M198`).

| Code | Hurco | vs. shipped Fanuc mill | Page |
|---|---|---|---|
| `M00` `M01` | Stop, optional stop. Both stop the spindle, `M00` the coolant too | same | W 172, 174-175 |
| `M02` `M30` | End of the main program | same | W 175, 179 |
| `M03` `M04` | Spindle on; speed from the tool data when `S` is missing | same | W 176 |
| `M05` | Spindle off, **and coolant off** | differs | W 176 |
| `M06` | Tool change, §4.1 | same | W 176-177 |
| `M07` `M08` `M09` | Second coolant (mist; W08 134: through the spindle), flood, both off | same | W 172, 177 |
| `M19 [S_] [Q_]` | Orient the spindle, coolant off. **`S` = angle 0-359**, no speed; `Q0` from the orient position, `Q1` from `+X` | words differ | W 178 |
| `M29` | Rigid tapping on, no `S` | words differ | W 179 |
| `M98` `M99` | §9.1 | `M98` differs (no `L`), `M99` same | W 183 |

So 11 same, 4 differ. Added, 73:

| Code | Meaning | Page |
|---|---|---|
| `M10` | Both coolants on. On many Fanuc machines `M10` is a clamp | W 172, 177 |
| `M12`/`M13`, `M32`/`M33`, `M34`/`M35` | Clamp/unclamp `C`, `A`, `B` | W 172, 178, 180 |
| `M20` `M21` | Indexer one step, lubrication | W 172, 178 |
| `M25` | **`Z` to the home height: a move.** W 179 calls it BNC only, but ISNC samples have it (W 64, 102-103, 216) **(verify)** | W 172, 179 |
| `M26` `M27` | Part probe, tool probe | W 179 |
| `M31` | Set the counted turns of the rotary axis back | W 179; PP 6 |
| `M36` | Drives off, like an emergency stop | W 180 |
| `M38` `M39` `M40` | Read the laser signals | W 180-181 |
| `M41` `M42` | One touch, two touches | W 180-181 |
| `M43`-`M50` | Air, shutter, sender, receiver of the laser | W 173, 181 |
| `M52`-`M55` on, `M62`-`M65` off | Outputs 1-4 | W 181-182 |
| `M56` `M57` `M58` | Pallet change; `Z` moves to zero | W 182 |
| `M59` `M60` `M61` | Chip conveyor forward, back, stop | W 182 |
| `M68` `M69` | Washdown on, off | W 182 |
| `M76`/`M77`, `M78`/`M79`, `M80`/`M81` | Sense of `A`, `B`, `C` normal/reversed | W 173, 182 |
| `M90` `M91` | Lift `Z` on a power loss on, off | W 182 |
| `M126` `M127` `M128` `M129` `M140` `M200` | §7.3 | W 183-192 |
| `M142`-`M149` on, `M152`-`M159` off | Outputs 5-12 | W 191 |

Not in the tables: `M141` (§7.3), and `M28` in one sample, `G0 G91 M28 Z0` (W 158; W08 120), which looks like a misprint for `G28` **(verify)**. Neither gets an entry with a meaning.

---

## 11. Detection markers

Plan decision 1: the child is picked only on something that only this control writes. Two things make Hurco special. Its own codes stand in **BNC files as well** (X5, RA and AB are BNC and have `G68.2` with vectors, `M140`; X5 also `G08.1`/`G08.2`), so a marker proves *Hurco*, not *ISNC*. And a BNC file read with this child would be read wrongly (§2.1). Hence markers **and** vetoes: a profile with a matching `detect.vetoes` pattern scores nothing (`src/lib/core/profiles/detect.ts`).

Checked against the Fanuc data, the notes for [Haas](syntax-haas.md), [Mazak](syntax-mazak.md), [Okuma mill](syntax-okuma-mc.md), [Heidenhain](syntax-heidenhain.md) and [Sinumerik](syntax-sinumerik.md), by exact search over all manuals of the knowledge base, and over the 95 fixture files under `tests/fixtures/nc/` with comments left out.

### 11.1 Decisive alone (for Hurco)

| Marker | Example | Why | Fixture files |
|---|---|---|---|
| `G08.2` | `G08.2`, `G00 G08.2 X7. Y-27. Z10. I0 J0 K1` | only in Hurco documents; in the CAM output for five axes | 0 |
| `G68.2` or `G68.3` with `U`, `V` and `W`, and no `P` or `Q` | `G68.2 X0 Y0 Z0 I1. J0 K0 U0 V1. W0` | Fanuc and Mazak write two vectors as two blocks `P3 Q1`, `P3 Q2` (Fanuc 30i-B, B-64484EN 901; Mazak SmoothG, H749PB0026E 548). **The best marker**: Hurco asks for this form (PP 5) | 0 |
| `G07.2` with `X`, `Y`, `Z`, `C`, `R` or `I` | `G07.2 X0 Y0 Z0 C25.` | as a program code only in Hurco documents | 0 |
| `G05.3 P_` | `G05.3 P20.` | only in Hurco documents | 0 |
| `G94.1` | `G94.1 G1 A90 F1000` | only in Hurco documents | 0 |
| `G140(J:… R:…)` | | the bracket form; `G140` alone is an Okuma code | 0 (`G140` alone: 2, both Okuma) |

All of them are rare in plain three-axis programs. Such a program stays "Fanuc", and the machine, the folder or the user decides.

**Extension.** `fnc` belongs to the child's `extensions`: no shipped profile claims it, and Hurco uses it for ISNC (PP 1). Its weight must be such that it wins over the parent for a plain G-code file, and only the owner of the plan can say whether an extension may do that, because decision 1 speaks of markers **(verify)**. `hnc` must **not** be listed: it is BNC.

### 11.2 Vetoes: signs of BNC

| Pattern | Note |
|---|---|
| `G70` or `G71` in a block without `P`, `Q`, `U`, `X` and `Z` | also in Okuma, Haas and lathe files, where this child has no business either |
| `G75` | BNC default in the CAM headers |
| `G74` in a block without `Z` | |
| `T` with `D` or `L` and `M06` in one block | |
| `G04/` | Ultimax |
| Three `Z` words in one block | two may be the W08 form of `G84.2` |

A BNC file then opens as Fanuc, as it does today. That is wrong for arcs and cycles, so the user guide has to say that BNC is not covered.

### 11.3 Only together with another marker

| Marker | Why not alone |
|---|---|
| `G08.1` without `P` | **Fanuc 0i-F Plus has `G08.1 P1`-`P3`** for the choice of machining settings (B-64694EN-2 208) |
| `G05.2 P0`/`P1` | found only in Hurco documents, but close to Fanuc's `G05.x` family |
| `M140` alone in a block or with `L`; `M141`; `M200 P0`-`P2` | builder's numbers; Okuma has `M140`/`M141`, Heidenhain `M140` with other words |
| `M128`, `M129`, `M126`, `M127` | Heidenhain has the same numbers for the same purpose |
| `E` alone on a line, or `M02 E` | tape end mark; other old formats may have it |
| `G165 P1000`-`P6000` | `G165` is a usual number for a shop macro (Haas note) |
| `G41.2 D_ R_` with no axis word | Fanuc has `G41.2 D` |
| A cycle with `L` | Haas and older Fanuc formats repeat with `L`; 2 fixture files |
| `M25`, `M31` | builder's numbers; `M31` is a Haas conveyor |

### 11.4 Useless

- `G02.4`, `G03.4`: Fanuc has them for the same purpose (16i/18i-MB, B-63534EN 63; 30i-B, B-64484EN 2464-2465).
- `G05.1 P_`: Fanuc 15i writes `G05.1 P1` (B-63324GE-03 710, 713).
- `G45`-`G48`: Fanuc and Mazak have them; 1 fixture file (Haas).
- `%`, `O` + number, `G21`, `M29` with `G84`, `M98 P` packed, `G54.1 P`, `G68 X Y R`, `G51.1`: the same on a Fanuc.
- A positive `Z` in a cycle: BNC always, ISNC sometimes (PP 4), Fanuc sometimes.
- Header comments: no manual shows a fixed header.

---

## 12. Templates worth shipping

"R" replaces an inherited template (a child cannot remove one): the inherited text would be wrong here. The words are those of the manual; values are `…`.

| # | Form | Purpose | Page |
|---|---|---|---|
| 1 | `G17 G21 G40 G54 G80 G90` | Start line, no `G49 G94` needed (both are the state after switching on) | S1 1; W 22 |
| 2 R | `T_ M06`, `G00 G90 X_ Y_ S_ M03`, `Z_ M08` | Tool change **without** `G43` (replaces `tool-change`) | W 97-98; S1 1 |
| 3 | the same with `G43 H_` | for shops that work with `H` | W 97-98 |
| 4 R | `M29` / `G84 X_ Y_ Z_ R_ F_` / `G80` | Rigid tapping right (replaces `tapping`: no `S` behind `M29`) | W 135, 179; T29 1 |
| 5 R | `M29` / `G74 X_ Y_ Z_ R_ F_` / `G80` | Rigid tapping left (replaces `tapping-left`) | W 125, 179 |
| 6 | `G84 X_ Y_ Z_ R_ P_ F_` | Tapping with floating holder | W 135; TF 1 |
| 7 | `G87 X_ Y_ Z_ R_ Q_ P_ F_` | Back boring, no `G98`/`G99` | W 143; BB 1 |
| 8 R | `G68 X_ Y_ R…` with a decimal point … `G69` | Rotation (the inherited one leaves the point to the user, and `R45` would be 0.045°) | W 118 |
| 9 R | `G00 M140` / `G69` / `G68.2 X_ Y_ Z_ I_ J_ K_ U_ V_ W_` / `G00 G08.2 X_ Y_ Z_ I0 J0 K1` / … / `G00 M140` / `G69` | Tilted plane (replaces `tilted-plane`, whose `I J K` are angles and whose `G53.1` does not exist). `M141` is left out until its meaning is known | PP 5; S1 1-4 |
| 10 | `M128` / `G43.4 Q0` / `G01 X_ Y_ Z_ I_ J_ K_ F_` … `M129` | Five axes at once, tool vector. How `G43.4` ends is open, §13 no. 16 | W 100, 185-187 |
| 11 | `M140 L_` | Retract along the tool | W 190 |
| 12 | `G07.2 X_ Y_ Z_ C_` … `G07.3` | Wrap on a cylinder | W 69-70 |
| 13 | `G05.1 P_ Q_` | Surface finish | W 68 |
| 14 | `G51.1 X_` … `G50.1 X0` | Mirror, off per axis | W 107 |
| 15 | `G51 X_ Y_ Z_ P_` … `G50` | Scaling, factor with a point | W 105-106 |
| 16 | `G10 L20 P_ X_ Y_ Z_` | as inherited, `P` 1-93 | W 116 |
| 17 | `M41` / `G31 Z_ F_` | Probe move | W 86-87, 180 |
| 18 | `M31` | Set the rotary axis back, at the start and the end | PP 6; W 179 |
| 19 | `M02` / `E` | End of the file | W 20; S1 86 |

The other inherited templates fit: drilling `G81 G82 G83 G73`, boring `G85 G86 G89 G76`, `G10 L2`, `G52`, `M98 P` with the packed count, and the retract `G91 G28 Z0.`.

---

## 13. Open questions (verify list)

**Before the code file is written:**

1. `G68 R` without a point: 0.001° by the text, 45° by the sample (W 118-119). How should the profile show it? Proposed: value unknown, ask for a point (§3.2).
2. May the extension `.fnc` alone pick the child (§11.1)?
3. `G68.2` with vectors is described only in PP and the samples. Proposed: accept both forms, take the angles from W and the vectors from PP 5.
4. `G08.2`: the words of W, or the older ones of WG 79-84 (§7.2)? Proposed: W.
5. Peck depth of `G84.2`/`G84.3`: `Q` (W, WG) or a second `Z` (W08 112)? Proposed: `Q`.

None of them blocks the rest of the data.

**For a machine or a newer manual:**

6. `M141`: meaning and words.
7. `M25` in ISNC: allowed or not.
8. The motion mode after `G31`.
9. `G00` in ISNC: does `Z` move together with `X Y`? A check for collisions must assume the worse case.
10. `D` in ISNC: `G41 D` as a value (W 92)? And `D` in the tool-change block: W 168 names `L` and `D` as BNC only, and in the next paragraph `D` for both.
11. `G10 L2 P`: more than 6?
12. `G89`: feed or rapid on the way out.
13. Digits of `T`: two by the manual, four in the samples.
14. `M29` before `G84.2`/`G84.3`: needed or not.
15. Do group 00 codes end a cycle (W 165)?
16. `G69` with stacked planes: one or all? And how is `G43.4` switched off: it shares group 08 with `G49` (W 49), but a remark in X5 2 switches it off with `G40`, and W 100 is silent.
17. `G62`, `G63`, `G43.5` (§6.3).
18. `L` on `M98`, `L` or `Q` with `M98 P`: not described. The profile should not offer them, and not report them as wrong either.
19. ISNC on an Ultimax 4 (§1), and everything after December 2011.
20. A public ISNC program for the fixtures: there is none yet, so the markers are proven only against false hits.
