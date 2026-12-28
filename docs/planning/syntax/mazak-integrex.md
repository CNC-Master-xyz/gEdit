# Decision paper: Mazak Integrex Mk IV, EIA/ISO turning

Can the shipped dialect *Mazak EIA/ISO milling* (`mazak`, step D7.2 of [more-dialects.md](../more-dialects.md)) be extended to EIA/ISO programs of a turning centre with milling, the Integrex Mk IV with Matrix control? This paper answers the open question 5 of the plan ("Mazak: milling only, or turning on an Integrex too?").

Marks: **(verify)** = the manual leaves it open, contradicts itself, or only absence from a list speaks for it. **Not stated** = none of the sources below says it. Page numbers are PDF pages. In examples, `/` separates blocks. All examples were written for this paper.

> **Built on 2026-12-26** as a first version: the dialect `mazak-t` ([D7.7](../more-dialects.md#d77-the-manuals-of-2026-12-26)). This paper is the state before the build; the name, the counts and the open points of the dialect are there and in [the roadmap](../roadmap.md#mazak-series-t).

## In short

- **The class book alone proves almost nothing.** It holds no EIA/ISO program. Its examples are conversational (Mazatrol) from the first to the last, and its M code list is one line that points to another manual.
- **The knowledge base has the right manual.** The EIA/ISO programming manual of the Matrix control was written for the Integrex IV. It says that this machine uses **G-code series T**, the turning list. Nearly every fact below comes from it.
- **Series T is a lathe language, close to Fanuc G-code system A.** `X` is a diameter, `U W V H` are the increments, `G98`/`G99` are the feeds, `G90`, `G92`, `G94` are turning passes. The shipped `mazak` data is **series M**, where the same numbers mean other things.
- **Verdict: a dialect of its own, a child of the Fanuc lathe profile, size M** (§7), chosen by hand or through the machine, with one strong marker. Not a machine type on `mazak`, and not a child of it. The first version reads the program and refuses in every place listed in §7.2.
- **Until then, keep such files off "Mazak milling".** That reading changes thread leads and tapping feeds without a word (§6).

---

## 1. Sources

| Short | Document | Written for | Use here |
|---|---|---|---|
| **CB** | Programming Classbook for Integrex Mk IV Matrix, C740PT0001E, 05/06, 510 p. | this machine | parameters, two safety pages |
| **MX** | EIA/ISO programming manual for MAZATROL MATRIX, H740PB0031E, 530 p. | INTEGREX IV (series T) and INTEGREX e-series (series M) | the main source |
| **JM** | INTEGREX j-series, parameter, alarm and M-code list, HA16HA0036E, 2019, 838 p. | a **later** machine | the only M code list found; comparison only |

### 1.1 What the class book holds

| Pages | Content | EIA/ISO programs |
|---|---|---|
| CB 1-16 | cover, contents | none |
| CB 17-167 | "Programming Examples": Mazatrol listings and part drawings | none. A `G01` or `M203` there is a field of a conversational unit (CB 93) |
| CB 168-508 | excerpt of the parameter and alarm lists, with gaps | none |
| CB 509 | M code list | one line: see the machine's operating manual |

The text layer was searched for `G` and `M` words, and pages 14 to 168 were also looked at as pictures. The parameter part does prove settings, and they are cited below as CB. The Matrix parameter and M-code manual in the knowledge base (H740HA0030E, p. 489) has the same one line instead of an M code list.

### 1.2 The T/M switch

- `F30` = 0: G codes for machining centres. `F30` = 1: G codes for turning machines. It is a fixed value of the machine (CB 234).
- Series T is for the INTEGREX-IV, series M for the INTEGREX-e (MX 21).
- The program does not name its series anywhere: not stated in any source.
- The two series also swap the spindle codes (CB 171, MX 5):

| Block | INTEGREX e-series | Other turning machines, with the Mk IV |
|---|---|---|
| `S1000 M3` | milling spindle | **turning spindle** |
| `S1000 M203` | turning spindle | **milling spindle** |

"Integrex" is therefore not a dialect. The later j-series follows the e-series here: in its list `M03` is the milling spindle and `M203` the turning spindle (JM 827, 829).

---

## 2. What the program looks like (series T)

### 2.1 Structure

| Element | Fact | Source |
|---|---|---|
| Words | `O` 8 digits, `N` 5, `S` 5, up to four `M` codes in a block | MX 29-31, 133 |
| More than four `M` codes | only the last four count | MX 133 |
| Program end | `M02`, `M30`, `M99`, `M998`, `M999`, `%` | MX 31, 358 |
| Local subprogram | `M98 Q…` starts at a block number (`H` in series M); `P` up to 8 digits is the program, `L` the count, `<NAME>` up to 32 characters | MX 351-352 |
| Mazatrol call | `M98 <NAME>` or `M98 P…` can call a conversational program; the tool and the position are others afterwards | MX 354-357 |
| Two systems in one file | §4 | MX 459, 467 |

`M98 P21010` is program 21010. The Fanuc lathe profile reads the same word as "O1010, twice" (`maxDigits: 4`).

### 2.2 Numbers

| Subject | Fact | Source |
|---|---|---|
| Step without a decimal point | 0.0001 mm, 0.00001 in, 0.0001° | MX 23 |
| Times ten | `F91` bit 0 = 1: 0.001 mm and 0.001° | MX 23-24, CB 249 |
| Whole millimetres | `F91` bit 5 = 1: 1 mm | CB 249 |
| Feed without a point | `G98`: 1 mm/min. `G99`: 0.0001 mm/rev | MX 112 |
| No point allowed | `D H L M N O S T` | MX 45-47 |

These are the three presets of `mazak` (`step-0-0001`, `step-0-001`, `whole-mm`). They can be taken over as they stand.

### 2.3 Diameter, radius, absolute, incremental

| Subject | Fact | Source |
|---|---|---|
| `X` | a **diameter**, the state at power-on (`G123.1`) | MX 49 |
| `G122.1` … `G123.1` | in between, `X` is a **radius**. Meant for milling | MX 49 |
| Always a radius, with or without `G122.1` | under `G68.5` and under `G122`; `G22` is on the same list | MX 49-50, 436 |
| Always a diameter | `G07.1` and `G12.1` are on this list, and they cancel `G122.1`. In the text layer the two lists run into each other, so this split is **(verify)** on the printed page | MX 49-50 |
| Arc words `I`, `K`, `R`; chamfers | radius values | MX 50, 360 |
| Absolute | `X Y Z C` | MX 41 |
| Incremental | `U` = X, `W` = Z, `V` = Y, `H` = C, also mixed with absolute words in one block | MX 41 |
| `A`, `B` | have no incremental word | MX 41 |
| `G90`/`G91` as distance mode | **do not exist** in series T | MX 36, 42 |

### 2.4 Feed and what is active at the start

| Subject | Fact | Source |
|---|---|---|
| `G98` / `G99` | feed per minute / per revolution | MX 111 |
| Which one at power-on and after `M02`, `M30` | parameter `F93` bit 1 | MX 112, CB 250 |
| `G96` or `G97` at the start | parameter `F93` bit 0. The text of CB 250 does not mention this bit | MX 136 |
| Plane | `G18` at power-on | MX 73, CB 249 |
| Plane by mode | turning mode: `G17`/`G19` give an alarm. Milling mode: `G18` gives an alarm | MX 73 |
| `C` in a feed move | degrees per minute; the control does not turn it into a surface speed | MX 113-114 |
| Dwell `G04 X/U/P` | under `G98` seconds, **under `G99` spindle turns** (`P` in thousandths). `F92` bit 2 = 1 makes it always seconds. CB 249 calls this bit a fixed value 0 and, in the same line, "always in time" **(verify)** | MX 129-130, CB 249 |

No source gives a factory value for `F93`. The Fanuc lathe profile assumes `G99`. Here the machine setting has to say it.

### 2.5 Spindles

| Subject | Fact | Source |
|---|---|---|
| Turning spindle 1 | `M3`, `M4`, stop `M5` | CB 171, MX 478-484 |
| Turning spindle 2 | `M303` (on), `M305` (stop) | MX 478-481 |
| Milling spindle | `M203`, `M204` (reverse), `M205` (stop) | MX 298-299, 478-484 |
| Choose the spindle side | `M901` spindle 1, `M902` spindle 2 | MX 461-462 |
| Turning or milling mode | spindle 1: `M202` turning, `M200` milling (C axis). Spindle 2: `M302`, `M300` | MX 461-462, 478-481 |
| `S` | one address for all three spindles, before or behind the `M` code (`M203 S3000`) | MX 462, 478 |
| `G96 S P R` | `P` = axis, `R1`/`R2` = turning spindle 1 or 2. No effect on the milling spindle | MX 135-136 |
| `G97` without `S` | keeps the last speed | MX 136 |
| `G50 S Q R` | highest and lowest speed; `R1`, `R2` turning spindles, **`R3` milling spindle** | MX 137 |
| `G96` with two turrets | follows the tool that is nearer to the axis | MX 467 |

### 2.6 Tool words

| Form | Meaning | Source |
|---|---|---|
| `T001 T002 M6 D003` | upper turret (tool changer): tool 1 into the spindle, tool 2 made ready, offset 3. `D` exists only in series T | MX 139 |
| `T5.01` | the two digits behind the point are the tool's letter code | MX 139 |
| `T0101` | lower turret, 2 + 2 digits: tool, offset | MX 139 |
| `T001001` | lower turret, 3 + 3 digits, by `F162` bit 4 | MX 140, CB 270 |
| `T` with 8 digits | tool number only | MX 140 |
| `D000`, `T001000` | offset off | MX 141 |

- The manual's samples write one, two, three and six digits in front of `M6` (MX 97, 480, 484), so the count of digits does not tell the turret. The `M6` does.
- `F111` bit 4 switches the letter code on or off (CB 257). `F94` bit 4 decides whether `T` is a tool number or a **group number** (CB 250, MX 140). With groups, the tool list would show groups.
- Under `G53.5` a tool change also moves the coordinate system (MX 425).

### 2.7 B axis, inclined plane, tool point

| Subject | Fact | Source |
|---|---|---|
| `B` | an absolute position in degrees, for example `G0 B90.` | MX 41, 53, 437 |
| `B` as an auxiliary code | possible as a machine option, 8 digits (then it is no position) | MX 134 |
| Range | 225° in all, 30° of it negative. From the conversational part of the class book; there the axis only positions and the tool is set up as horizontal (0°) | CB 145 |
| Zero point after a turn of `B` | **the program corrects it itself**: in the sample, `G50 X… Z…` with sine and cosine of the angle | MX 437 |
| `G68.5 X Y Z I J K R` … `G69.5` | moves the zero point and turns the axes about one axis. All lengths are radius values | MX 436 |
| Under `G68.5` | no tool change, no new coordinate system, no cross machining | MX 437-438 |
| `G43.4`, `G43.5` | in the list, no chapter found that describes them for this machine | MX 35 |
| `G68.2` | **not in the list** of either series (MX 34-37). One parameter names it (CB 244) **(verify)** | |
| `G68`/`G69`, `G50.1`/`G51.1`, `G50`/`G51` scaling | series M only | MX 35-36 |

### 2.8 C axis

| Subject | Fact | Source |
|---|---|---|
| Clamp | spindle 1: `M210`. Spindle 2: `M310` on, `M312` off | MX 296, 461-462 |
| Clamp in a drilling cycle | an `M` in the cycle block clamps, and **the same number + 1** is given out to unclamp. The manual's sample unclamps with `M312`, not `M311` **(verify)** | MX 298, 461 |
| `G12.1` … `G13.1` | polar interpolation; `C` is a **length**, not an angle; the plane is that of `G17`. Whether the numbers are diameters is worded unclearly **(verify)** | MX 73-76 |
| `G07.1 C50.` … `G07.1 C0` | cylinder; the `C` of the call is a **radius**, the `C` of the moves an angle. Arcs only with `R`; no rapid, no `G50`, no drilling cycle inside | MX 96-98 |
| `G122` … `G123` | polar input (radius and angle), only inside `G12.1` | MX 48 |
| `G01.1 Z F S` | thread with the C axis; `F` = lead, **`S` = speed of the C axis** | MX 105 |

---

## 3. Codes

### 3.1 The G list of series T (MX 34-37)

Of the 110 codes compared, 76 are in the shipped Fanuc lathe file under the same number, and 73 of them do the same work: `G00`-`G04`, `G06.2`, `G07.1`, `G09`-`G11`, `G12.1`/`G13.1`, `G17`-`G23`, `G28`-`G32`, `G34`, `G40`-`G42`, `G41.2`, `G42.2`, `G50`, `G50.2`/`G51.2`, `G52`-`G59`, `G54.1`, `G61`-`G67`, `G66.1`, `G70`-`G76`, `G80`, `G83`-`G85`, `G84.2`, `G87`-`G90`, `G92`-`G94`, `G96`-`G99`.

The other three are `G05`, `G112` and `G113`. What differs, in work or in words:

| Code | In series T | In the shipped Fanuc lathe data |
|---|---|---|
| **`G112`** | sends `M`, `S`, `T`, `B` to the other system: `G112 L2 M203 S1000` (MX 465) | alias of `G12.1`, polar interpolation on |
| **`G113`** | hob milling off (MX 486) | alias of `G13.1`, polar interpolation off |
| `G05` | high-speed machining (MX 34) | AI contour control |
| `G70`, `G71`, `G72` | may take `A`, the **number of another program** that holds the finished shape (MX 266-267) | no `A` |
| `G90`, `G92`, `G94` | taper written with `I`, `I` and `K` (MX 260-265). The overview says `R` (MX 259) **(verify)** | taper with `R` |
| `G92`, `G32` | lead with `F` or `E`; with `E`, `F91` bit 7 decides between lead and threads per inch (MX 99-102, 262, CB 249) | `F` |
| `G83`-`G89` | repeat with `L` (`K` in "standard mode"), `M` in the block = C clamp, `R` without sign (MX 296) | repeat with `K` |

Not known to the shipped Fanuc lathe file (34 of the 110): `G01.1`, `G02.1`, `G03.1`, `G06.1`, `G07`, `G10.1`, `G27`, `G31.1`-`G31.3`, `G234.1`, `G235`, `G236`, `G237.1`, `G43.4`, `G43.5`, `G52.5`, `G53.5`, `G60`, `G61.1`, `G68.5`, `G69.5`, **`G88.2`**, `G109`, `G110`, `G111`, `G114.3`, `G122`, `G123`, `G122.1`, `G123.1`, `G130`, `G136`, `G137`.

In the Fanuc lathe file but not in the series T list. A code outside the list stops with an alarm (MX 37): `G04.1`, `G05.1`, `G05.4`, `G08`, `G15`, `G16`, `G25`, `G26`, `G28.2`, `G30.1` (**verify**: it stands in two other lists, MX 259, 464), `G30.2`, `G33`, `G41.3`-`G41.6`, `G42.4`-`G42.6`, `G50.1`, `G50.3`, `G51`, `G51.1`, `G53.1`, `G53.2`, `G53.6`, `G54.4`, `G68` and `G69` (**verify**: MX 438 speaks of a `G68` turret mirror), `G68.1`-`G68.4`, `G69.1`, `G77`-`G79`, `G83.5`, `G83.6`, `G87.5`, `G87.6`, and the aliases `G107`, `G250`, `G251`.

### 3.2 Turning cycles

| Code | Words | Source |
|---|---|---|
| `G90` along Z, `G94` along X | `X/U Z/W F`, taper `I` / `K` | MX 260, 264 |
| `G92` thread | `X/U Z/W F` or `E`, taper `I` | MX 262 |
| `G71`, `G72` | block 1: `U` or `W` = depth, `R`. Block 2: `A P Q U W F S T` | MX 266-272 |
| `G73` | block 1: `U W R`. Block 2: `P Q U W F S T` | MX 266, 274 |
| `G70` | `A P Q` | MX 266, 278 |
| `G74`, `G75` | block 1: `R`. Block 2: `X Z P Q R F S T` | MX 266, 279-284 |
| `G76` | block 1: `P` (three times two digits) `Q R`. Block 2: `X Z R P Q F` | MX 266, 286 |

- An older form of `G71` in one block, with `I`, `K`, `D`, stands in one sample (MX 31). It is not described in the cycle chapter **(verify)**.
- Whether `G90` runs again in every block or only in a block that moves is parameter `F111` bit 6 (CB 257, MX 259).

### 3.3 Hole cycles: which are taps

| Work | Along Z (face) | Along X (side) |
|---|---|---|
| Drill, with `Q` in pecks | `G83` | `G87` |
| **Tap** | **`G84`** | **`G88`** |
| **Synchronous tap** | **`G84.2`** | **`G88.2`** |
| Bore, back at twice the feed | `G85` | `G89` |

Source: MX 295-302. Series M writes the same cycles as `G283`-`G289`.

- `R` is the distance from the start point, sign ignored, radial on the side. `Q` is a radius value (MX 296).
- **Where the tool goes back to is a parameter** (`F162` bit 3: start point or R point), not a code: `G98`/`G99` are feeds here (MX 298, CB 270).
- A tap that writes no spindle code uses the machine's own. `SU153` and `BA59`/`BA60` choose between `M3`/`M4` and `M203`/`M204` (CB 289, MX 296).
- `G84`: the feed must be pitch times speed (MX 301). `G84.2`, `G88.2`: under `G99` `F` is the pitch, otherwise feed per minute, and the pitch is `F` divided by `S` (MX 301-302). One sample writes a value that looks like a pitch under `G98` (MX 304) **(verify)**.
- Any code of the group of `G00`/`G01` ends the cycle, and `G01 G83 …` is run as `G01` (MX 303).
- Hole patterns `G234.1` (circle), `G235` (line), `G236` (arc), `G237.1` (grid) (MX 305-309). The milling numbers are `G34.1`-`G37.1`.

### 3.4 M codes

There is no list for this machine in any source. The codes below are those that MX uses or explains. The column JM says what the later j-series does with the same number.

| Codes | Mk IV, from MX | JM 827-832 |
|---|---|---|
| `M3` `M4` `M5` | turning spindle 1 | **milling spindle** |
| `M203` `M204` `M205` | milling spindle | **turning spindle 1** |
| `M303` `M305` | turning spindle 2 | the same |
| `M200` / `M202` | spindle 1: milling mode / turning mode | the same |
| `M300` / `M302` | spindle 2: milling mode / turning mode | the same |
| `M210`; `M310`, `M312` | clamp C1; clamp and unclamp C2 | the same; `M212` unclamps C1 |
| `M206`; `M306`, `M307` | open chuck 1; open and close chuck 2 | the same; `M207` closes chuck 1 |
| `M901` / `M902` | choose spindle 1 / 2 | not in the pages read |
| `M508` / `M509`, `M540` / `M541` | press on / off, part transfer on / off | not in the pages read |
| `M260` / `M261` | polygon turning on / off (MX 484) | not in the pages read |
| `M562` / `M563` | balanced cutting on / off (MX 470) | not in the pages read |
| `M950`-`M997` | waiting (MX 468). The class book's parameter page has 950 and a count of 46, so `M995` is the last **(verify)** | not in the pages read |
| `M998`, `M999` | go on with another program (MX 358) | not in the pages read |

`G130`, `G136`, `G137`, `M90`-`M93`, `M153` and `M154` are fixed macro calls. A builder can put a macro on other `G` and `M` numbers (CB 330).

---

## 4. The second system

One file holds both parts (MX 459, 467):

```
O40
G53.5            (for both)
G109 L1
T001T000M6 D001
G96 S180 M3
G0 X50. Z2.
M950
M30
G109 L2
T0202
G0 X40. Z2.
M950
M30
```

- `G109 L1` = upper turret (or headstock 1), `L2` = lower turret (or headstock 2). A part ends at the next `G109` or at `%`. What stands before the first `G109` is for both.
- `M30` stands once in **each** part. The second part is not dead code.
- `G109` must stand alone (MX 467), or may share the block (MX 459): the two chapters contradict each other.
- Waiting: `M950`-`M997`, or a **bare `P` word** (`P10`) alone in the block. A `P` lets the other side go on at the same **or a larger** number, and the numbers must rise (MX 468-469).
- `G110 Z2` … `G111`: **the axis word in between moves an axis of the other system**, for example the lower turret. `G110 B2` makes `Z` words move the second headstock (MX 460, 464). After `G110` and `G111` the program has to set the coordinate system again with `G50` (MX 463).
- `M562` … `M563`: the other turret copies every move in mirror image (MX 470).

gEdit already knows this layout. The Okuma lathe has channel sections in one file with ordered `P` codes, so `G109 L_` and both kinds of waiting fit the existing channel presets. That is a small piece of data.

---

## 5. Against the shipped `mazak` (milling) dialect

### 5.1 The same

Number presets (§2.2), four `M` codes in a block, the first `T` of `T001 T002 M6` as the tool, a tool number with a point, `M998`/`M999`, `<NAME>` calls with `L`, `G02.1`, `G03.1`, `G06.1`, `G07`, `G31.1`-`G31.3`, `G60`, `G61.1`, `G130`, `G136`, `G137`.

### 5.2 Entries of `mazak.json` that are wrong for a turning program

| Code | `mazak` says | Series T |
|---|---|---|
| `G50` | scaling off | coordinate setting, speed limit |
| `G73` | peck drilling | contour roughing |
| `G74` | left-hand tap | grooving along Z |
| `G75`, `G76` | boring | grooving along X; **threading cycle** |
| `G83`, `G85` | drill, ream along the tool axis, `R` a level | along Z of the lathe, `R` a distance |
| `G84`, `G84.2` | tap, with the milling words | tap on the face |
| `G87` | back boring | drilling on the side |
| `G88` | boring with a stop | **tap on the side** |
| `G89` | boring with a dwell | boring on the side |
| `G90` | absolute | turning pass |
| `G92` | coordinate setting, speed limit | **threading pass** |
| `G94` | feed per minute | facing pass |
| `G98`, `G99` | return level of the cycle | feed per minute, per revolution |

Also wrong as a whole: `X` as a radius, the modal start values, and `M98 H` (series T: `M98 Q`).

In `mazak.json`, but not in series T: `G15`, `G16`, `G33`, `G34.1`-`G37.1`, `G37`-`G39`, `G43`-`G49`, `G51`, `G50.1`, `G51.1`, `G54.2`, `G68`, `G69`, `G68.2`-`G68.4`, `G71.1`, `G72.1`, `G77`-`G79`, `G81`, `G82`, `G84.3`, `G86`, `G91`, `G92.5`, `G95`, and the codes that come from later controls.

### 5.3 Codes of a turning program that `mazak` does not know

26 of the 110: `G01.1`, `G10.1`, `G50.2`, `G51.2`, `G52.5`, `G53.5`, `G68.5`, `G69.5`, `G70`, `G71`, `G72`, `G88.2`, `G109`-`G113`, `G114.3`, `G122`, `G123`, `G122.1`, `G123.1`, `G234.1`, `G235`, `G236`, `G237.1`; and all `M` codes of §3.4 except `M3`-`M5`, `M998`, `M999`.

The list of open items ([the roadmap, 5b](../roadmap.md#5b-feeds-speeds-taps-and-the-tool-list)) asks which spindle `M203` turns on a Mazak (`S500 M3` / `S1000 M203` / `G84`). The answer is §1.2: on a series T machine the milling spindle, on an e-series or j-series machine the turning spindle. It depends on the machine and is not written in the program.

---

## 6. What the commands do today

Tried on 2026-12-26 with the crate of this tree (commit `7051fbd9`) on short pieces written for this purpose. The pieces were run once as *Fanuc lathe* and once as *Mazak milling*, with no machine chosen. The Backplot was not run. It reads positions through the same path reader as Extents, so what is said about it is a conclusion.

**Silent** = wrong, and the result says nothing about it.

| Command | Read as Fanuc lathe | Read as Mazak milling |
|---|---|---|
| **Translate** | The whole run is refused when a code it does not know (`G110`, `G122.1`, `G68.5`, `G109`) is in the text it changes. **Silent: a selection below such a code is moved.** Under `G122.1` an X shift of 2 as a diameter is 4 on the part; under `G110 Z2` the other turret is moved; under `G68.5` the turned plane. **Silent: `G71 A100 …`**, the start point is moved and the shape in program 100 is not. **Silent: `M562`**, the mirror image of the move | Refuses in general: no `G90`/`G91` in the program. **Silent: with `G90 X48. Z-20. F0.2`** the mode counts as absolute from there on, and `X` is moved as a radius: a shift of 2 gives 2 on the diameter where 4 was meant |
| **Rotate** | refuses every turning program | refused in the pieces tried (distance mode or start not known) |
| **Mirror** | In Z only. Refuses `B`, `V`, `H`, `L`, taper words, `G50 X Z`. **Silent: the same selection below `G110`, `G122.1`, `G68.5`, `G109`.** The milling part of the program is mirrored too, with the usual note about the tool nose | refuses |
| **Scale** (address arithmetic, multiply) | as the next row | as the next row |
| **Address arithmetic** | Changes the blocks behind `G122.1`, `G110` and `G68.5`. On the whole document it warns that it does not know the code. **Silent on a selection below it** | **Misleading: behind `G90 X48. …` it changes the moves, before it not.** Half of the program is shifted; it reports the rest as left, but as "incremental words" |
| **Scale feed** | Safe on `G76`, `G92`, `G84`, `G88`, `G84.2`. `G88.2`, `G01.1` are left with a warning | **Silent, a blocker: `G76 … F1.5` becomes `F0.8`** at 50 %, another thread. **`G88 … F500` becomes `F250`** while the tap keeps its speed |
| **Scale speed** | Leaves the speed of a `G84`, `G84.2` or `G88` tap. **Silent, a blocker: the speed of a `G88.2` tap is scaled**, and under `G98` the pitch changes with it (§3.3). Turning and milling spindle are scaled alike, because gEdit does not tell them apart; so are the `S` of `G112` (other system) and of `G01.1` (C axis) | **Silent: the speed of a `G88` tap is scaled.** The rest as on the left |
| **Tool list** | **Silent: `T001T002M6 D001` is no tool change.** The list says that there are none. `T5.01T6.02M6` is found, `T0404` is right, `T003003` is not found. With the setting *Tool changer* the tool of `T001…` is `T0` | Right for the upper turret. The lower turret (`T0404`, `T003003`) is missing, and `T014000T0M6` is tool 14000 |
| **Program checks** | **False alarm: everything behind the first `M30` "never runs"**, which is the whole second turret. Nothing is said about a spindle of the wrong kind | the same |
| **Expand cycles** | refuses every turning program | refuses these cycles |
| **Extents** | **Silent: under `G122.1` a radius is counted as a diameter**; the code is not even named. Behind `G110` and `G68.5` the positions are counted as the program's own; only the block with the code is reported. The two parts of `G109` are put into one range | **Silent: `X` is not called a diameter** |
| **Time** | **Silent: with `S500 M3` / `S3000 M203` a turning feed per revolution is timed with 3000** (2.5 s instead of 15 s). **Silent: `G4 X2.` under `G99` is 2 s** instead of 2 turns. The two turrets are added up, though they run at the same time | **Silent: `G99` is taken for a return level**, so `F0.2` is 0.2 mm/min: 40 mm of turning take 3 h 20 min |
| **Backplot** | as Extents: a wrong picture under `G122.1`, `G110`, `G68.5` and for the second turret | `X` drawn twice as far out |

Two things follow.

1. **Mazak milling is the more dangerous reading.** It changes a thread lead and a tapping feed. The Fanuc lathe reading protects them, except `G88.2`.
2. **Most of the Fanuc lathe faults are missing entries.** Proof: with a code the database knows as a frame (`G68.1`, `G12.1`) above the selection, Translate and Mirror refuse. An entry for `G122.1`, `G68.5` and `G110` with the mark `frame` closes that gap with data alone. An entry for `G88.2` with the marks `tapping` and `pitchFeed` closes the tap.

The gap of the unknown code above a selection was not a matter of this dialect: it stood in every program with a code gEdit does not know. It is closed for the position commands: Translate, Mirror, Rotate and Address Arithmetic change such a selection and warn at the first changed block, with the code and its line. The table above shows the state before.

---

## 7. Verdict

### 7.1 The choice

| Option | Result | Why |
|---|---|---|
| **Child of the Fanuc lathe profile** | **recommended, size M** | Diameter, `U W`, `G98`/`G99`, `G50 S`, two-block cycles with `P`/`Q`, `G83`-`G89` and the protected thread leads fit. What differs is data |
| Child of `mazak` | no | 17 codes, most of them central, contradict it (§5.2), and it is a mill for every command |
| Machine type or setting on `mazak` | no | the same, and a wrong setting would be silent. A setting can swap a code file, but `mazak` has the machine type mill |
| A third choice of *G-code system* on the Fanuc lathe | no | The tool words, `M203`, `G112`, `G113` and `M98 P` differ as well. The Fanuc lathe would carry Mazak's rules |
| Guide text only | the least that should be done | No code is touched: open such a file as Fanuc lathe, never as Mazak milling, and do not work on selections behind the codes of §7.2 |
| Nothing | no | §6: a thread lead can change without a word |

Working name: id `mazak-lathe`, "Mazak EIA/ISO turning (G-code series T)". The name must say **series T**, not only "Integrex": the e-series and the j-series are Integrex machines too and use the other list and the other spindle codes (§1.2). They stay out.

### 7.2 A first version

**Does:** colours, program map, code help, hover, renumber (with `M98 Q`, and `P` of eight digits), cleanups, compare, the tool list for both turrets, the state panel, two channels (`G109 L1`/`L2`, waiting `M950`-`M997` and bare `P`), templates, Scale feed with all leads protected, Scale speed with all four taps protected, Translate and Mirror in Z on plain turning blocks and on `G90`/`G92`/`G94`, `G71`-`G73` with their contour in the same program.

**Refuses, or leaves and says so:**

| Place | Reason |
|---|---|
| `G109` in the program, for every command that moves positions | which part, which zero point. Later: per part |
| from `G110` to `G111` | the words move the other system |
| from `M562` to `M563` | the mirror image is not in the text |
| from `G122.1` to `G123.1`, from `G68.5` to `G69.5`, `G12.1`, `G122`, `G07.1` | another reading of `X` and `C`, or a turned plane |
| `G71`, `G72`, `G70` with `A` | the shape is in another program |
| `G234.1`-`G237.1`, `G02.1`, `G03.1`, `G06.1`, `G01.1`, `G114.3`, `G51.2` | as `mazak` does with its patterns and spirals |
| `G50 X Z`, `G53.5 Z C`, `G52`, `G10` | they set the zero point (as today) |
| Moves with `B` not 0 and behind `M902` | see §8, points 4 and 5 |
| Expand cycles | the return level and the pecks are parameters |
| Time: a feed per revolution while two spindles turn, a dwell under `G99` | not estimated |
| Mirror of the milling part | the direction of `C` and `Y` on spindle 2 is not stated |

**Machine settings:** the number presets of `mazak`; feed at the start (`G98` or `G99`, no default that can be proved); lower turret with 2 + 2 or 3 + 3 digits; `U W V H` on.

### 7.3 Size

| Part | Amount | Kind |
|---|---|---|
| Code file | about 34 new `G`, about 35 new `M`, about 30 replaced, about 40 removed | data |
| Profile: tool words, `M98`, number presets, start values, detection, `G109` channel preset | 1 file | data |
| Templates | 10 to 15. Those of the Fanuc lathe are inherited and cannot be removed, so each has to be right here or be replaced | data |
| Fixtures, tokens, goldens, guide text | the usual list ([the checklist](../more-dialects.md#the-checklist)) | tests, text |
| `A` in `G70`-`G72` refused by Translate | small | **crate** |
| `M562`, `M902`, `G110`, `G122.1`, `G68.5` as frames | data: `mazak` already marks `M91`-`M93` this way. **To be checked first:** that the closing code of one frame does not close another that is still open | data, maybe **crate** |
| `G109` ends the "never runs" of `M30`, and the position commands refuse | small | **crate** |
| Which spindle an `S` belongs to: a mark on `M3`, `M203`, `M303` | medium. Can wait: until then Scale speed names all the spindles it scaled | **crate** |
| Dwell in turns under `G99` | small | **crate** |

That is an M, like Haas or Mazak milling: nearly all data, with three small crate changes. With the spindle mark and commands that work inside one turret's part it becomes an L.

**Order.** First the guide text, then the profile and the code file with the refusals, and the two crate changes for `A` and `G109` in the same step. No version may ship without `G88.2`, `G122.1`, `G68.5` and `G110` in the code file.

### 7.4 Which dialect a file gets

Measured with the shipped rules on five short pieces: four opened as *Fanuc lathe*, among them a drilling program on the C axis. A program with nothing but milling in `X` and `Y` opened as *Fanuc mill* (21 against 16 points). None opened as Mazak.

| Marker | Example | Strength |
|---|---|---|
| `G109 L1` or `L2` as a block | `G109 L1` | **no marker**: the lists of both series have it (MX 36), and earlier Mazak controls too ([syntax-mazak.md](syntax-mazak.md) §11). First called strong here; the second reading of the build showed a series M program that then opened as series T |
| `G53.5` or `G52.5` as a block | `G53.5` | strong: both are series T only (MX 36), and the Fanuc list has neither |
| Two `T` words, `M6` and `D` in one block | `T001T000M6 D001` | strong. `D` in this place is series T only (MX 139). Without the `D` it is not: Fanuc machines write two `T` words with `M6` |
| `G122.1` or `G123.1` as a block | `G122.1` | strong, rare |
| `G68.5` with `I`, `J`, `K`, `R` | | strong, rare |
| `G110 Z2` … `G111` | | together with another marker only: Haas has `G110` and `G111` as work offsets |
| `M901`, `M902`, `M200`, `M202`, `M203`, `M950` | | useless alone: builder's numbers; a Fanuc lathe may use the same for waiting |
| `G88.2`, `G234.1` | | `G88.2` weak, `G234.1` together with others |

None of them stands in any fixture under `tests/fixtures/nc/`, so they would move no existing file.

- **From Mazak milling** the file differs clearly: `G96`, `G50 S`, `U`/`W`, `G71` with `P`/`Q`.
- **From a Fanuc lathe** a plain turning program does **not** differ. Without a marker it must stay *Fanuc lathe*, and the user sets the dialect by hand or through the machine. That is also what a Haas or Mazak milling file does today.
- **From a series M file:** a code that only the series M column has (MX 34-37: `G10.9`, `G270`-`G294`, `G43`, `G81`, `G91`, `G95` and others) rules this dialect out. `G90` does not: a series T sample of a Mazak document writes `G90 G0`.

---

## 8. What stays unknown

| # | Question | Why it matters |
|---|---|---|
| 1 | The M code list of the Mk IV. Both manuals point to the machine's operating manual, which is not in the knowledge base | the help text of about 35 codes rests on samples |
| 2 | Feed and speed mode at power-on (`F93`) on a delivered machine | default of the machine setting |
| 3 | The two lists of codes with diameter and radius (MX 49-50); diameter or radius of `X` under `G12.1` | only for a later version: the first one refuses there |
| 4 | Signs on the second spindle: whether `Z` runs the other way behind `M902`, and what `C` and `Y` do. MX has one sample and no rule | Translate and Mirror behind `M902` |
| 5 | How `X` and `Z` follow a turned `B` without `G68.5`. The manual's sample corrects it with `G50` and macro variables | Translate behind `B` |
| 6 | `F` of `G84.2` and `G88.2` under `G98`: feed or pitch (MX 301-304) | Scale feed; the first version leaves it |
| 7 | Taper word `I`/`K` or `R` in `G90`, `G92`, `G94` (MX 259 against 260-265) | the code file has to accept both |
| 8 | The unit of a `Q` without a point in `G83`/`G87`. One sample has `Q5000` (MX 462), and the "standard mode" is named, not described (MX 296) | peck depth in help and Extents |
| 9 | `C` clamp code + 1 or + 2 (MX 298 against 461) | help text only |
| 10 | `G43.4`, `G43.5` on this machine; `G68.2` | the first version refuses |
| 11 | What a CAM system really writes for this machine: `G53.5` or `G54`, `G122.1` or a diameter, `D` or not | detection, and which refusals hurt. No real program is available |

Two notes on the class book itself. It says that `G76`/`G92` thread when `F30` is 0 and `G276`/`G292` when it is 1 (CB 234). That is the other way round than its own definition of `F30` on the same page, than CB 289 and than MX 36; this paper follows the definition. And it names the inclined plane and coordinate rotation only for the e-series (CB 172).

**What would close most of it:** two or three EIA/ISO programs from the owner's machine or its CAM system, and the operating manual of the machine with its M code list.
