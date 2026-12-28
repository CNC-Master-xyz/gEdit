# Haas milling control: syntax notes (differences from the Fanuc mill data)

Planned dialect id in gEdit: `haas`, a `mill` profile. It will be a **child** of the shipped Fanuc mill profile (`src/lib/data/profiles/fanuc-gcode.json`, code file `src/lib/data/codes/fanuc.json`), step D7.2 of [more-dialects.md](../more-dialects.md). This note therefore lists only what a Haas mill reads differently from, or in addition to, that data. Everything it does not mention follows [syntax-fanuc.md](syntax-fanuc.md). Nothing of this is built yet.

Anything marked **(verify)** is something the two sources leave open, or say in two different ways. It is not filled in from general knowledge. Check it against a complete manual, a machine or real CAM output before it becomes data.

---

## 1. Scope and sources

**In scope.** Three- to five-axis Haas milling machines with the control generation of 2006.

**Not covered.** Newer Haas controls (codes, settings and defaults may have been added or changed since), and Haas lathes.

| Short name | Source |
|---|---|
| **M** | Haas VF series operating manual, 96-0107, German edition of 2006, 211 pages. Pages are PDF pages; the page number printed on the sheet is 7 lower. |
| **B** | Haas training booklet for machining centres, V1.3, German, no date, 58 pages. Pages are PDF pages; the printed number is 1 lower. |

The Fanuc side is taken from the Fanuc manuals 16i/18i-MB (B-63534EN), 0i-F (B-64604EN), 0i-F Plus (B-64694EN) and 21i-TB (B-63604EN), from [syntax-fanuc.md](syntax-fanuc.md) and from the shipped code file.

**A gap in the sources, which limits this whole note.** Only pages 161 to 192 and 206 to 211 of M could be read as text. Pages 1 to 160 return no text from the knowledge base, and they hold the one-by-one description of `G00` to `G153`, the macro chapter, cutter compensation, the canned cycles, engraving and probing (index, M p. 208–211). So:

- `G154` and higher, all M codes and the settings come from M.
- Every G code below `G154` comes from B, which has a table (p. 4–6) and worked cycles (p. 12–43), but is a training paper and has misprints.
- "Not in Haas" below means "in neither readable source". That is weaker than "the manual does not have it". The whole `remove` list of §5.2 is **(verify)** for this reason.

No program under `tests/fixtures/nc/` is a Haas program, so no real output backs this note either.

---

## 2. Program structure and lexical syntax

| Topic | Haas | Consequence for the child profile |
|---|---|---|
| Program number | `O` and up to five digits (M p. 170; examples `O0100` M p. 173, `O00234` M p. 175). Programs in the 9000 range are the protected macro programs (M p. 178, 184). | None. Five digits prove nothing (§9). |
| `%` | Ends the file. Setting 156 can save the offsets with a program, as a block under `O999999` before the last `%` (M p. 191). | That block is data, not a program: a program map should not present it as a subprogram **(verify on a file)**. |
| End of block | The control shows `;` at the end of every block; it is the key for end of block (M p. 172–173, 189). | None. Whether files contain it **(verify)**. |
| Comments | `( … )` as on Fanuc. **But three statements carry data in the parentheses**: the engraving text of `G47` (B p. 40–41), the time of `M95 (hh:mm)` (M p. 172) and the prompt of `M109` (M p. 174). | Removing comments or ignoring them in a comparison would change or hide the program here. The commands need a rule for these three before the profile ships. |
| Text inside `G47 (…)` | The allowed characters include `(`, `)`, `%`, `#` and `;` (B p. 40). | A `)` or `%` in the text breaks the usual comment and file-end rules. How the control finds the end of the text **(verify)**. |
| Block skip | `/`, with settings that govern it (M p. 178). B p. 50 writes a slash inside a block (`Z3./ M08`). | Skip levels `/1` to `/9`: not described **(verify)**. |
| M codes per block | One. It acts at the end of the block (M p. 168). B p. 7 has two columns, "at block start" and "at block end", which the readable text does not keep apart **(verify per code)**. | The Fanuc check "more than one M code in a block" is a real error here. |
| `M02`, `M30` | `M02` ends the program. `M30` also stops spindle and coolant, rewinds and **cancels the tool length offset** (M p. 168–169). Setting 56 decides whether `M30` also restores the default G codes (M p. 182). | — |
| `M97 P… L…` | **Local subprogram**: jumps to block `N…` of the same program, `L` is the repeat count, `M99` returns (M p. 173). | `P` is a reference to a block number, so renumbering must follow it. On Fanuc, `M97` ends a macro interrupt and has no `P`. |
| `M98 P… L…` | Calls program `O…`, `L` times (M p. 173). The packed count of Fanuc (`M98 P0052000`) is not described **(verify)**. | Always write the count with `L`. |
| `M99` | Ends a subprogram; in the main program it starts again from the top. `M99 P…` jumps to a block (M p. 173–174). | M p. 174 shows that a return to another block is written differently from Fanuc: the main program has `N50 M98 P2` and `N51 M99 P100`, and the subprogram ends with a plain `M99`. The Fanuc profile takes `P` as a block of the **caller**; here `M99 P` in the main program points into **its own** program. The text and the example do not agree on `M99 P` inside a subprogram **(verify)**. |
| `M96 P… Q…` | Jumps to block `P` of the same program when input `Q` (0 to 63) is off (M p. 172). | `P` is a block reference. The Fanuc profile reads `M96 P` as the call of an interrupt program, which would be wrong. |
| Macros | An option. `G65 P…` with arguments (B p. 5), `IF [ … ] GOTO`, `GOTO` (M p. 174–175), `M99 P#…` (M p. 174), `DPRNT[ … ]` (M p. 184). `G66` and `G67` are not listed. `WHILE`, the functions and the argument table are in the unread part **(verify)**. | Keep the parent's macro words. |
| Macro variables named in M | `#500`–`#599` for the answer to `M109` (p. 174); `#1100`–`#1155` relay outputs (p. 171); 1–999 and 2001–2800 can be written from outside (p. 190); `#7001`… and `#14001`… extra work offsets, 20 numbers per offset (p. 161). `#599` holds the engraving serial number (B p. 41). | The full map **(verify)**. |
| Corner chamfer and rounding | `,C` and `,R` on `G01` (B p. 58), from software 11.14 (B p. 3). | Same as Fanuc. |

### 2.1 Numbers without a decimal point

Two settings decide this, and they are independent:

| Setting | Off | On |
|---|---|---|
| 162 Default to float (M p. 191) | `X-2` is two smallest steps (0.002 mm or 0.0002 inch) | `X-2` is 2 whole units |
| 77 Scale integer F (M p. 184) | `F12` is 0.0012 units per minute | `F12` is 12 units per minute. B p. 48 recommends this. |

- Setting 162 covers `X Y Z A B C E F I K U W`, and `D` with exceptions (M p. 191). `J` is missing from the printed list **(verify)**.
- The factory values of both settings are not given **(verify)**.
- Setting 9 chooses inch or metric, and with it whether `G20` or `G21` is the default (M p. 177).
- `P` as a dwell time has its own rule: `P500` is 500 ms, `P1.` is 1 second (B p. 4, 20; M p. 175).

The child needs number presets for these settings. The Fanuc presets (IS-A, IS-B, IS-C, calculator) do not describe them, and a feed without a point deserves a warning here.

### 2.2 Settings that change what a program means

| Setting | Effect on the program | Page (M) |
|---|---|---|
| 9 | Inch or metric, default `G20`/`G21` | 177 |
| 15 | `H` and `T` must agree | 178 |
| 22 / 52 | Retract in `G73` / extra retract above R in `G73` and `G83` | 178, 182 |
| 27 | Shift direction of `G76` and `G77` | 179 |
| 28 | A cycle runs without X or Y | 179 |
| 29 | `G91` holds only for its own block | 179 |
| 33 | `G52` and `G92` as FANUC, HAAS or YASNAC (§4) | 179–180 |
| 34 / 79 | Diameter used for the feed of the 4th / 5th axis | 180, 185 |
| 35 | Overrun distance of `G60` | 180 |
| 40 / 43 / 58 | `D` as radius or diameter; type A or B; Fanuc or Yasnac entry | 181, 183 |
| 45–48, 80 | Mirroring X, Y, Z, A and B, without any code in the program | 181, 185 |
| 56 | `M30` restores the default G codes | 182 |
| 57 | Exact stop in the cycles | 182 |
| 71 / 72 / 73 | Default factor of `G51`, default angle of `G68`, incremental angle with `G91` | 184 |
| 77, 162 | Numbers without a decimal point | 184, 191 |
| 85, 191 | Default corner rounding and smoothness, which `G187` overrides | 186, 192 |
| 130 | Retract speed after tapping, which `J` overrides | 188 |

Setting 29 matters most to an editor: when it is on, reading `G91` as modal is wrong for the rest of the program.

---

## 3. Tools and compensation

| Topic | Haas | Page |
|---|---|---|
| Tool change | `T… M06` in one block changes to that tool; the change also stops spindle and coolant. All examples write `T` in front of `M06`. | M p. 168; B p. 39, 49–55 |
| `M16` | The same as `M06`. The child's tool-change trigger must know it. | M p. 168; B p. 7 |
| `M39 T…` | Turns the magazine only. `T` must be written before `M39`. It is not a tool change. | M p. 170; B p. 7 |
| Pre-selecting the next tool | Not described in the readable text **(verify)**. Keep the parent's rule (`T` in the block or the last one before it). | — |
| `H`, `D` | `H` picks the length offset, `D` the radius offset; each is geometry plus wear. The highest number is not stated; setting 90 shows up to 200 tools **(verify)**. | B p. 15, 17; M p. 186 |
| `G43 H… Z…`, `G44 H… Z…`, `G49` | As on Fanuc. `M30` cancels the offset too. | B p. 4; M p. 169 |
| `G40`, `G41 D…`, `G42 D…` | As on Fanuc. Start only on a straight move; the leaving move is straight and longer than the cutter radius. | B p. 4, 15–16 |
| `G141` | 3D cutter compensation, group 07. Words not given **(verify)**. | B p. 6 |
| `G143` | Tool length compensation for rotary axes, group 08, an option. B calls it a 4th-axis function; M describes settings 116 and 117 (pivot length and its offset) for five-axis machines. Words **(verify)**. | B p. 6; M p. 187–188 |

`G43.4`, `G43.5` and `G68.2` appear in neither source: tool-centre control and tilted planes are not part of this generation as far as the text can be read **(verify)**.

---

## 4. Coordinate systems

| Code | Haas | Compared with Fanuc | Page |
|---|---|---|---|
| `G54`–`G59` | Work offsets 1 to 6, group 12 | same | B p. 4 |
| `G110`–`G129` | Work offsets 7 to 26, group 12 | new; **`G112`/`G113` are polar interpolation on Fanuc** | B p. 5–6 |
| `G154 P1`–`P99` | 99 extra work offsets, group 12. `P1` to `P20` are the **same** offsets as `G110` to `G129`. | takes the place of `G54.1 P…` | M p. 161 |
| `G52` | Setting 33 decides. FANUC or HAAS: a shift added to every work offset; with FANUC it is cleared by reset, `M30` and power off, with HAAS it stays until it is set to 0. YASNAC: `G52` is one more work offset, like `G55`. | same on FANUC, different otherwise | M p. 179–180; B p. 4 |
| `G53` | Machine coordinates for one block, written `G0 G53 Z0` | same | B p. 4, 9, 49 |
| `G92` | Setting 33 again: a further shift on top of the active offset (FANUC, HAAS), or the current position becomes the zero point (YASNAC). No spindle speed limit with `S` is described **(verify)**. | words differ | M p. 180; B p. 5 |
| `G68 X… Y… R…`, `G69` | Rotation, an option. A missing angle takes setting 72; with `G91`, setting 73 can add the angle to the last one. M p. 184 once calls the angle word `P`, B p. 5 and setting 73 say `R` **(verify)**. | no 3D form | B p. 5; M p. 184 |
| `G51 X… Y… Z… P…`, `G50` | Scaling, an option. A missing centre is the work zero, a missing `P` takes setting 71. `G51 P1.` also ends it. No factor per axis with `I J K`. | words differ | B p. 4, 41–43 |
| `G101 X… [Y…]`, `G100 X0 [Y0]` | Mirroring on and off per axis; listed in group 00 but it stays active | takes the place of `G51.1`/`G50.1` | B p. 5 |
| `G15`, `G16` | In neither source **(verify)** | — | — |
| `G20`, `G21` | Group 06, the default follows setting 9 | same | B p. 4; M p. 177 |

**An alias clash to solve first.** The Fanuc code file gives `G12.1` the alias `G112`, `G13.1` the alias `G113` and `G7.1` the alias `G107`. A child that only adds `G112`, `G113` and `G107` collides with them, and the loader reports it. The child must remove `G7.1`, `G12.1` and `G13.1` and bring its own three entries.

---

## 5. G codes

### 5.1 All G codes of the two sources

110 codes. Group and modality follow B p. 4–6 unless M says more. "Default" is what is active after switching on. `#` means the source marks the code as an option.

The last column compares with the shipped Fanuc mill data: **same**; **same, words differ** (the child replaces the entry); **new**; **different meaning**.

| Code | Group | Modal | Default | Words | Meaning | Page | vs. shipped Fanuc mill |
|---|---|---|---|---|---|---|---|
| `G00` | 01 | yes | | `X Y Z` | Rapid move | B 4 | same |
| `G01` | 01 | yes | yes | `X Y Z F`, `,C` or `,R` | Straight cut | B 4, 58 | same |
| `G02` | 01 | yes | | `X Y Z`, `R` or `I J`, `F` | Arc clockwise. A full circle needs `I J`. `L` can repeat turns. | B 4, 12–13, 56 | same |
| `G03` | 01 | yes | | as `G02` | Arc counter-clockwise | B 4, 12–13, 56 | same |
| `G04` | 00 | no | | `P` | Dwell: ms without a point, seconds with one. No `X` form listed. | B 4; M 175 | same, words differ |
| `G09` | 00 | no | | | Exact stop, one block | B 4 | same |
| `G10` | 00 | no | | `L P G X Y …` | Write offsets from the program. The `L` values **(verify)**. | B 4 | same, words differ |
| `G12` | 00 | no | | `X Y Z I K Q D F L` | Circular pocket clockwise (§7.3) | B 4, 37–38 | new |
| `G13` | 00 | no | | as `G12` | Circular pocket counter-clockwise | B 4, 37–38 | new |
| `G17` | 02 | yes | yes | | XY plane | B 4 | same |
| `G18` | 02 | yes | | | XZ plane | B 4 | same |
| `G19` | 02 | yes | | | YZ plane | B 4 | same |
| `G20` | 06 | yes | setting 9 | | Inch input | B 4; M 177 | same |
| `G21` | 06 | yes | setting 9 | | Metric input | B 4; M 177 | same |
| `G28` | 00 | no | | `X Y Z` | To the reference point, through a point if values are given | B 4; M 172 | same |
| `G29` | 00 | no | | `X Y Z` | Move by way of the reference point | B 4 | same |
| `G31` # | 00 | no | | `X Y Z F` | Move until the probe signals | B 4 | same, words differ |
| `G35` # | 00 | no | | **(verify)** | Measure the tool diameter | B 4; M 171, 183 | new |
| `G36` # | 00 | no | | **(verify)** | Measure a work offset | B 4; M 183 | new |
| `G37` # | 00 | no | | **(verify)** | Measure the tool length | B 4; M 171 | new |
| `G40` | 07 | yes | yes | `X Y` | Cutter compensation off | B 4 | same |
| `G41` | 07 | yes | | `D X Y` | Cutter compensation left | B 4, 15 | same |
| `G42` | 07 | yes | | `D X Y` | Cutter compensation right | B 4, 15 | same |
| `G43` | 08 | yes | | `H Z` | Tool length offset, plus | B 4 | same |
| `G44` | 08 | yes | | `H Z` | Tool length offset, minus | B 4 | same |
| `G47` | 00 | no | | `P X Y Z R I J F E (text)` | Engrave text or a serial number (§7.4) | B 4, 40–41 | new |
| `G49` | 08 | yes | yes | | Tool length offset off | B 4 | same |
| `G50` # | 11 | yes | yes | | Scaling off | B 4 | same |
| `G51` # | 11 | yes | | `X Y Z P` | Scaling on, one factor | B 4, 41–43 | same, words differ |
| `G52` | 00 | stays active | | `X Y Z` | Shift, or an extra work offset (§4) | B 4; M 179–180 | different meaning (depends on setting 33) |
| `G53` | 00 | no | | `X Y Z` | Machine coordinates, one block | B 4, 9 | same |
| `G54` | 12 | yes | yes | | Work offset 1 | B 4 | same |
| `G55` | 12 | yes | | | Work offset 2 | B 4 | same |
| `G56` | 12 | yes | | | Work offset 3 | B 4 | same |
| `G57` | 12 | yes | | | Work offset 4 | B 4 | same |
| `G58` | 12 | yes | | | Work offset 5 | B 4 | same |
| `G59` | 12 | yes | | | Work offset 6 | B 4 | same |
| `G60` | 00 | no | | `X Y Z` | Position from one side only | B 4; M 180 | new |
| `G61` | 13 | yes | | | Exact stop, until `G64` | B 4 | same |
| `G64` | 13 | yes | yes | | Ends `G61` | B 4 | same |
| `G65` # | 00 | no | | `P`, arguments | Macro call | B 5 | same |
| `G68` # | 16 | yes | | `X Y R` | Rotation on | B 5; M 184 | same, words differ |
| `G69` # | 16 | yes | yes | | Rotation off | B 5 | same |
| `G70` | 00 | no | | `X Y I J L` | Holes on a full circle | B 5, 36 | new |
| `G71` | 00 | no | | `X Y I J K L` | Holes on part of a circle | B 5, 36 | new |
| `G72` | 00 | no | | `X Y I J L` | Holes along a line | B 5, 36 | new |
| `G73` | 09 | yes | | `X Y Z R Q K P F L` or `… I J K P F L` | Drill with chip breaking | B 5, 21–23 | same, words differ |
| `G74` | 09 | yes | | `X Y Z R J F L` | Tap, left-hand | B 5, 23–24 | same, words differ |
| `G76` | 09 | yes | | `X Y Z R P Q I J F L` | Fine boring with shift | B 5, 25 | same, words differ |
| `G77` | 09 | yes | | `X Y Z R P Q I J F L` | Back boring | B 5, 26 | new |
| `G80` | 09 | yes | yes | | Cycle off | B 5 | same |
| `G81` | 09 | yes | | `X Y Z R F L` | Drill | B 5, 27 | same, words differ |
| `G82` | 09 | yes | | `X Y Z R P F L` | Drill with dwell | B 5, 27–28 | same, words differ |
| `G83` | 09 | yes | | `X Y Z R Q P F L` or `… I J K P F L` | Deep-hole drilling | B 5, 29–30 | same, words differ |
| `G84` | 09 | yes | | `X Y Z R J F L` | Tap, right-hand | B 5, 30–31 | same, words differ |
| `G85` | 09 | yes | | `X Y Z R F L` | Bore, feed out | B 5, 32 | same, words differ |
| `G86` | 09 | yes | | `X Y Z R F L` | Bore, stop, rapid out | B 5, 33 | same, words differ |
| `G87` | 09 | yes | | `X Y Z R F L` | Bore, stop, **retract by hand** | B 5, 20, 34 | different meaning (Fanuc: back boring) |
| `G88` | 09 | yes | | `X Y Z R P F L` | Bore, dwell, stop, retract by hand | B 5, 34 | same, words differ |
| `G89` | 09 | yes | | `X Y Z R P F L` | Bore with dwell, feed out | B 5, 35 | same, words differ |
| `G90` | 03 | yes | yes | | Absolute | B 5 | same |
| `G91` | 03 | yes (setting 29) | | | Incremental | B 5; M 179 | same |
| `G92` | 00 | no | | `X Y Z` | Set or shift the coordinate system (§4) | B 5; M 180 | same, words differ |
| `G93` | 05 | yes | | **(verify)** | The table names no function; inverse time feed by its group **(verify)** | B 5 | same |
| `G94` | 05 | yes | yes | `F` | Feed per minute | B 5 | same |
| `G98` | 10 | yes | yes | | Cycle returns to the start height | B 5, 20 | same |
| `G99` | 10 | yes | | | Cycle returns to R | B 5, 20 | same |
| `G100` | 00 | stays active | | `X Y` | Mirroring off | B 5 | new |
| `G101` | 00 | stays active | | `X Y` | Mirroring on | B 5 | new |
| `G102` | 00 | no | | `X Y Z` | Send the work coordinates over the serial port | B 5 | new |
| `G103` | 00 | stays active | | `P0`–`P15` | Limit the number of blocks read ahead | B 5 | new |
| `G107` | 00 | stays active | | `A Y R` | Map a flat contour onto a cylinder | B 5 | same, words differ (an alias of `G7.1` today) |
| `G110` | 12 | yes | | | Work offset 7 | B 5; M 161 | new |
| `G111` | 12 | yes | | | Work offset 8 | B 5; M 161 | new |
| `G112` | 12 | yes | | | Work offset 9 | B 5; M 161 | different meaning (alias of `G12.1`) |
| `G113` | 12 | yes | | | Work offset 10 | B 5; M 161 | different meaning (alias of `G13.1`) |
| `G114` | 12 | yes | | | Work offset 11 | B 5; M 161 | new |
| `G115` | 12 | yes | | | Work offset 12 | B 5; M 161 | new |
| `G116` | 12 | yes | | | Work offset 13 | B 5; M 161 | new |
| `G117` | 12 | yes | | | Work offset 14 | B 5; M 161 | new |
| `G118` | 12 | yes | | | Work offset 15 | B 5; M 161 | new |
| `G119` | 12 | yes | | | Work offset 16 | B 5; M 161 | new |
| `G120` | 12 | yes | | | Work offset 17 | B 5; M 161 | new |
| `G121` | 12 | yes | | | Work offset 18 | B 5; M 161 | new |
| `G122` | 12 | yes | | | Work offset 19 | B 5; M 161 | new |
| `G123` | 12 | yes | | | Work offset 20 | B 5; M 161 | new |
| `G124` | 12 | yes | | | Work offset 21 | B 5; M 161 | new |
| `G125` | 12 | yes | | | Work offset 22 | B 6; M 161 | new |
| `G126` | 12 | yes | | | Work offset 23 | B 6; M 161 | new |
| `G127` | 12 | yes | | | Work offset 24 | B 6; M 161 | new |
| `G128` | 12 | yes | | | Work offset 25 | B 6; M 161 | new |
| `G129` | 12 | yes | | | Work offset 26 | B 6; M 161 | new |
| `G136` # | 00 | no **(verify)** | | **(verify)** | Find the centre of the workpiece with the probe | B 6; M 171, 183 | new |
| `G141` | 07 | yes | | **(verify)** | 3D cutter compensation | B 6 | new |
| `G143` # | 08 | yes | | **(verify)** | Tool length compensation with rotary axes | B 6; M 187–188 | new |
| `G150` | 00 | no | | `X Y Z R I J K P Q D F`, `G41` or `G42` | Pocket with a free contour (§7.3) | B 6, 39 | new |
| `G153` | 09 | yes | | **(verify)** | Five-axis cycle; B gives only the number | B 6 | new |
| `G154` | 12 | yes | | `P1`–`P99` | Extra work offsets | M 161 | new |
| `G155` | 09 | yes | | `E F L A B X Y Z S` | Five-axis: tap, left-hand, floating holder | M 162 | new |
| `G161` | 09 | yes | | `E F L A B X Y Z` | Five-axis: drill | M 162 | new |
| `G162` | 09 | yes | | `E F L P A B X Y Z` | Five-axis: drill with dwell | M 163 | new |
| `G163` | 09 | yes | | `E F I J K L P Q A B X Y Z` | Five-axis: deep-hole drilling | M 163–164 | new |
| `G164` | 09 | yes | | `E F L A B X Y Z S` | Five-axis: tap, right-hand, floating holder | M 164 | new |
| `G165` | 09 | yes | | `E F L A B X Y Z` | Five-axis: bore | M 165 | new |
| `G166` | 09 | yes | | `E F L A B X Y Z` | Five-axis: bore and stop | M 165 | new |
| `G169` | 09 | yes | | `E F L P A B X Y Z` | Five-axis: bore with dwell | M 166 | new |
| `G174` | 00 | no | | `F X Y Z S` | Rigid tap at any angle, left-hand | M 166 | new |
| `G184` | 00 | no | | `F X Y Z S` | Rigid tap at any angle, right-hand | M 166 | new |
| `G187` | 00 | stays active | | `P E` | Smoothness and corner rounding | M 166–167 | new |
| `G188` | 00 | no **(verify)** | | none given | Load the program from the pallet table | M 167 | new |

B p. 6 lists `G154` a second time under group 09, among the five-axis cycles. That is a misprint for `G155`: M p. 161–162 has `G154` in group 12 and `G155` in group 09. B p. 5 also prints `G85` and `G86` as the form of `G86` and `G87`.

**Totals:** 110 codes, of them 51 new, 4 with a different meaning (`G52`, `G87`, `G112`, `G113`) and 55 that the Fanuc data already has with the same meaning. 18 of those 55 need their own entry because the words differ: `G04 G10 G31 G51 G68 G73 G74 G76 G81 G82 G83 G84 G85 G86 G88 G89 G92 G107`.

### 5.2 Fanuc entries that are not in the Haas sources (the `remove` list)

57 codes of `fanuc.json` appear in neither source. All **(verify)**, see §1.

| Codes | Remark |
|---|---|
| `G7.1` `G12.1` `G13.1` | Must go in any case, because of the aliases (§4) |
| `G54.1` | `G154 P…` takes its place (M p. 161) |
| `G50.1` `G51.1` | `G100`/`G101` take their place (B p. 5) |
| `G4.1` `G5` `G5.1` `G5.4` `G6.2` `G8` | High-speed and smoothing modes; `G187` and `G103` are the Haas functions |
| `G43.1` `G43.4` `G43.5` `G53.1` `G53.2` `G53.6` `G54.4` `G68.2` `G68.3` `G68.4` `G69.1` `G41.2` `G41.3` `G41.4` `G41.5` `G41.6` `G42.2` `G42.4` `G42.5` `G42.6` | Five-axis functions of the newer Fanuc controls |
| `G84.2` `G84.3` `G92.1` `G28.2` `G30.1` `G30.2` | |
| `G32` `G33` `G34` | Thread cutting |
| `G22` `G23` `G25` `G26` `G62` `G63` | |
| `G11` `G15` `G16` `G30` `G66` `G66.1` `G67` `G95` `G96` `G97` | **The doubtful ones.** Setting 56 speaks of a default for feed per revolution (M p. 182), which hints at `G95`. Do not remove these ten before the unread pages were checked; until then an unknown code is worse than one entry too many. |

---

## 6. M codes

76 codes, from M p. 168–175 and B p. 7.

| Code | Words | Meaning | Page | vs. shipped Fanuc mill |
|---|---|---|---|---|
| `M00` | | Program stop | M 168 | same |
| `M01` | | Optional stop | M 168 | same |
| `M02` | | Program end | M 168 | same |
| `M03` | `S` | Spindle clockwise | M 168 | same |
| `M04` | `S` | Spindle counter-clockwise | M 168 | same |
| `M05` | | Spindle stop | M 168 | same |
| `M06` | `T` | Tool change | M 168 | same |
| `M08` | | Coolant on | M 168; B 7 | same |
| `M09` | | Coolant off | M 168; B 7 | same |
| `M10` / `M11` | | 4th-axis brake on / off | M 168; B 7 | new |
| `M12` / `M13` | | 5th-axis brake on / off | M 168; B 7 | new |
| `M16` | `T` | Tool change, the same as `M06` | M 168; B 7 | new |
| `M17` / `M18` | | Unclamp the pallet and open the door / clamp and close (service) | M 168 | new |
| `M19` | `P` whole degrees, `R` with decimals | Orient the spindle | M 169 | same, words differ |
| `M21`–`M28` | | Optional outputs that wait for a finish signal | M 169; B 7 | new |
| `M30` | | Program end and rewind; also cancels the length offset | M 169 | same |
| `M31` | | Chip conveyor forward | M 170; B 7 | new |
| `M32` | | Chip conveyor backward (only in B) | B 7 | new |
| `M33` | | Chip conveyor stop | M 170; B 7 | new |
| `M34` / `M35` | | Coolant nozzle one step down / up. M p. 170 describes the same pair by nozzle positions. | M 170; B 7 | new |
| `M36` | | Pallet: wait until the part is ready | M 170; B 7 | new |
| `M39` | `T` | Turn the tool magazine | M 170; B 7 | new |
| `M41` / `M42` | | Low / high gear | M 170; B 7 | new |
| `M50` | `P` | Pallet change | M 170; B 7 | new |
| `M51`–`M58` | | Optional outputs on | M 170; B 7 | new |
| `M59` | `P` 1100–1155 | Switch an output on | M 171 | new |
| `M61`–`M68` | | Optional outputs off | M 171; B 7 | new |
| `M69` | `P` | Switch an output off | M 171 | new |
| `M75` | | Take the reference point for `G35` or `G136` | M 171 | new |
| `M76` / `M77` | | Position display off / on | M 171; B 7 | new |
| `M78` / `M79` | | Alarm if the probe did / did not touch | M 171; B 7 | new |
| `M80` / `M81` | | Automatic door open / close | M 171 | new |
| `M82` / `M86` | | Unclamp / clamp the tool (service) | M 171–172; B 7 | new |
| `M83` / `M84` | `P` ms on `M83` | Air blast on / off | M 171 | new |
| `M88` / `M89` | | Coolant through the spindle on / off | M 172; B 7 | new |
| `M95` | `(hh:mm)` | Sleep for that time | M 172; B 7 | new |
| `M96` | `P Q` | Jump when an input is off (§2) | M 172 | different meaning (Fanuc: macro interrupt on) |
| `M97` | `P L` | Local subprogram call (§2) | M 173; B 7 | different meaning (Fanuc: macro interrupt off) |
| `M98` | `P L` | Subprogram call | M 173; B 7 | same |
| `M99` | `P` | Return, loop or jump (§2) | M 173–174; B 7 | same; read `P` as in §2 |
| `M101` | `I` | Minimum-quantity lubrication, together with the drilling cycles | M 174 | new |
| `M102` | `I J` | Minimum-quantity lubrication, repeated | M 174 | new |
| `M103` | | Ends `M101` and `M102` | M 174 | new |
| `M109` | `P5nn (text)` | Ask the operator, the answer goes into variable `#5nn` | M 174 | new |

**Totals:** 76 codes, of them 61 new, 2 with a different meaning (`M96`, `M97`) and 13 the same.

**Not in Haas** (the `remove` list, 3 codes): `M07`, `M29` and `M198`. Rigid tapping needs no `M29`: the cycle starts the spindle itself (B p. 24, 31). Every Fanuc template with `M29` must be replaced.

Codes `M21`–`M28`, `M51`–`M58` and `M61`–`M68` depend on what the owner of the machine connected. The help text must say so.

---

## 7. Canned cycles

### 7.1 Drilling, boring and tapping

Rules for all of them (B p. 20): the cycle runs after every block with X or Y until `G80`, `G00` or `G01`; it works along Z in the XY plane; `G98` returns to the start height and `G99` to R; with `G91`, Z and R are incremental; `P` is a dwell in ms, or in seconds with a decimal point. **`L` is the repeat count, where the Fanuc data has `K`.** `L0` stores the cycle without drilling, which the hole patterns need.

| Cycle | Words in order | Taps | Difference from the Fanuc data | Page |
|---|---|---|---|---|
| `G73` | `X Y Z R Q P F L` | | `P` is allowed | B 21 |
| `G73` | `X Y Z R Q K P F L` | | `K`: full retract to R after this depth | B 22 |
| `G73` | `X Y Z R I J K P F L` | | Pecks get smaller: first `I`, less `J` each time, never below `K` | B 23 |
| `G74` | `X Y Z R J F L` | left | `J`: how many times faster the tool comes out; replaces setting 130 | B 23–24 |
| `G76` | `X Y Z R P Q F L`, or `I J` instead of `Q` | | Setting 27 gives the direction of `Q`; `I J` give the shift in X and Y | B 25 |
| `G77` | `X Y Z R P Q F L`, or `I J` instead of `Q` | | Back boring, on Fanuc `G87` | B 26 |
| `G81` | `X Y Z R F L` | | `L` | B 27 |
| `G82` | `X Y Z R P F L` | | `L` | B 27–28 |
| `G83` | `X Y Z R Q P F L` | | `P` is allowed | B 29 |
| `G83` | `X Y Z R I J K P F L` | | Pecks get smaller; `Q` not in the same block | B 30 |
| `G84` | `X Y Z R J F L` | right | `J` as in `G74`; no `Q` and no `P` | B 30–31 |
| `G85` | `X Y Z R F L` | | `L` | B 32 |
| `G86` | `X Y Z R F L` | | `L` | B 33 |
| `G87` | `X Y Z R F L` | | **Not back boring**: spindle stop, then the operator moves the tool out | B 20, 34 |
| `G88` | `X Y Z R P F L` | | As `G87`, with dwell | B 34 |
| `G89` | `X Y Z R P F L` | | Feeds out (p. 35); the overview on p. 20 says rapid **(verify)** | B 20, 35 |

- For the taps the control starts the spindle; `F` is speed times pitch (B p. 24, 31).
- An `E` word for chip clearing in `G81` and the other cycles is in neither source **(verify)**.
- B p. 24 and 31 name setting 120 for the retract speed; B p. 48 and M p. 188 name 130, which is right.

### 7.2 Hole patterns

One block each, after a drilling cycle stored with `L0` (B p. 36). On the Fanuc lathe the same numbers are turning cycles.

| Cycle | Words in order | Meaning of the words |
|---|---|---|
| `G70` | `[X Y] I J L` | `I` radius, `J` start angle, `L` number of holes |
| `G71` | `[X Y] I J K L` | as `G70`, with `K` the angle between two holes |
| `G72` | `[X Y] I J L` | `I` distance between holes, `J` angle of the line, `L` number of holes |

The table on B p. 5 prints `K` instead of `L` for `G72`; the description and the example on p. 36 have `L`.

### 7.3 Pockets

| Cycle | Words in order | Meaning of the words | Page |
|---|---|---|---|
| `G12` / `G13` circle | `[X Y] Z I D F L` | `I` radius of the circle, `D` cutter offset | B 37 |
| `G12` / `G13` pocket | `[X Y] Z I K Q D F L` | `I` first radius (not more than the cutter radius), `K` pocket radius, `Q` step | B 38 |
| `G150` | `X Y Z R`, `I` or `J`, `K P Q D`, `G41` or `G42`, `F` | `P` program with the contour, `Q` depth step, `I` or `J` step across, `K` finishing allowance, `R` start height | B 39 |

- `G12` cuts clockwise (conventional), `G13` counter-clockwise (climb).
- With `G91` and `L`, the depth is repeated. The tool stays at the bottom after the cycle; the next block must lift it.
- `G150 P…` names **another program**, so it is a call in the sense of the program map. The contour has at most 19 elements, the start hole must be drilled before, and `G68` must be off.
- `G150` carries `G41` or `G42` and no `G40` follows in the example (B p. 39). A check "compensation still active at the end" must not report it.

### 7.4 Engraving

`G47 P X Y Z R I J F (text)` (B p. 40–41): `X Y` lower left corner of the first character, `Z` depth, `R` retract height, `I` angle, `J` height of the characters.

- `P0` engraves the text. `P1` engraves a serial number: `(###)` gives the number of digits and the control counts up; a number in the parentheses only sets the next one.
- The examples on B p. 41 write `P0` with `(####)`, against the text **(verify)**.
- The table on B p. 4 also lists `E`, with no explanation **(verify)**.

### 7.5 Five-axis cycles

M p. 162–166. The position `X Y Z A B` must be programmed before the cycle. `E` is the distance from there to the bottom of the hole, along the tool. `E` has no entry among the addresses of `fanuc.json`; the child must add it.

| Cycle | Words in order | Taps | Page |
|---|---|---|---|
| `G153` | **(verify)** | | B 6 |
| `G155` | `E F L A B X Y Z S` | left, floating holder | M 162 |
| `G161` | `E F L A B X Y Z` | | M 162 |
| `G162` | `E F L P A B X Y Z` | | M 163 |
| `G163` | `E F I J K L P Q A B X Y Z` | | M 163–164 |
| `G164` | `E F L A B X Y Z S` | right, floating holder | M 164 |
| `G165` | `E F L A B X Y Z` | | M 165 |
| `G166` | `E F L A B X Y Z` | | M 165 |
| `G169` | `E F L P A B X Y Z` | | M 166 |
| `G174` | `X Y Z F S` | left, rigid, one block | M 166 |
| `G184` | `X Y Z F S` | right, rigid, one block | M 166 |

- The word list of `G163` has `E`, its example on M p. 164 uses `Z` and `R` instead **(verify)**.
- The German headings of `G164` and `G165` both read "drilling". The remarks on floating taps and on the spindle direction show that `G164` is the tapping cycle.
- In `G174` and `G184`, `X Y Z` is the bottom of the hole. They also tap along X or Y with an angle head.

### 7.6 The cycles that tap

`G74`, `G84`, `G155`, `G164`, `G174`, `G184`. A check that ties the feed to the pitch, or a command that changes feeds or speeds, must know all six. **`G77` and `G87` change places** in the back-boring role.

---

## 8. Other functions

| Function | Form | Notes | Page |
|---|---|---|---|
| Smoothness | `G187 P1`–`P3`, `G187 E…`, or both | `P1` rough, `P2` medium, `P3` fine; `E` largest corner rounding. `G187` alone returns to the settings. Reset, `M30`, `M02` and the program end cancel it. | M 166–167 |
| Look-ahead limit | `G103 P0`–`P15` | `G103` or `G103 P0` lifts the limit | B 5 |
| Dwell | `G04 P…` | ms, or seconds with a decimal point. The Fanuc entry has no such rule. | B 4 |
| Exact stop | `G09` one block, `G61` until `G64` | as Fanuc | B 4 |
| Skip move | `G31 X… Y… Z… F…` | `M78`/`M79` add an alarm. No `P` or `Q`. | B 4; M 171 |
| Measuring | `G35`, `G36`, `G37`, `G136` | Words **(verify)**. `M75` sets the reference point; settings 59 to 63 hold the probe data. | B 4, 6; M 171, 183 |
| Writing offsets | `G10 L… P… G… X… Y…` | The `L` numbers **(verify)**: the parent's `L2` and `L20` must not be offered unchecked | B 4 |
| Feed modes | `G93`, `G94` | `G95` not listed (§5.2) | B 5 |
| Cylinder | `G107 A… Y… R…` | `R` radius. How it ends **(verify)** | B 5 |
| One-sided positioning | `G60` | Overrun distance from setting 35 | B 4; M 180 |
| Coordinate output | `G102 X… Y… Z…` | over the serial port | B 5 |
| Pallet program | `G188` | | M 167 |
| `G234` | — | In neither source: not part of this generation **(verify)** | — |

---

## 9. Detection markers

Decision 1 of [more-dialects.md](../more-dialects.md): a child of Fanuc is chosen by itself only on something that only its control writes. Without such a line the program stays "Fanuc".

**What was counted.** The 88 files under `tests/fixtures/nc/`, comments removed, lines matching. None is a Haas program, so every hit is a false one. The other public programs in the repository (`src/lib/data/samples/`, `tests/fixtures/templates/`, 122 files) add no hit for any marker of the first table.

**A limit on "only that control".** On a Fanuc control the machine builder or user can give any G number to a macro (parameters 6050 to 6059, 0i-F B-64604EN p. 361). So a bare number never proves anything. A number with its own set of words does, for practical purposes.

### 9.1 Decisive alone

| Marker | Hits | Why a Fanuc control does not write it |
|---|---|---|
| `G154` with `P1` to `P99` | 0 | Not in the machining-centre G lists of the 16i/18i-MB (p. 63–66) and the 0i-F (p. 60–62). Extra offsets are `G54.1 P…` there ([syntax-fanuc.md](syntax-fanuc.md) §4.2). |
| `M97` with `P` and a number | 0 | Fanuc `M97` switches the macro interrupt off and has no `P` (0i-F p. 387–388) |
| `G155`, `G161` to `G166`, `G169` **with `E`** | 0 | Not in the lists, apart from `G161` (in-feed grinding, with `R`). The shipped Fanuc mill data has no address `E`; it is known there only as a macro argument ([syntax-fanuc.md](syntax-fanuc.md) §7.1). |
| `G12` or `G13` **with `I`, `K`, `Q` and `D`** | 0 | Fanuc has only `G12.1` and `G13.1`; the pattern must exclude the decimal point |
| `G150` **with `P`, `Q` and `D`** | 0 | Fanuc `G150` ends the normal-direction control and has no such words (16i/18i-MB p. 64) |
| `G187` **with `P1` to `P3` or `E`** | 0 | Not in the lists |
| `G47` **with `P0` or `P1`, `X`, `Y`, `J` and text in parentheses** | 0 | Fanuc `G47` changes a move by twice an offset, with `D` (16i/18i-MB p. 64) |
| `G70`, `G71`, `G72` **with `I`, `J` and `L`, without `P`, `U` and `W`** | 0 | The turning cycles use `P Q U W R`; on the 0i-F, `G70`/`G71` can also be inch and metric (p. 60), without words |

`G154 P` and `M97 P` are the two that CAM output is likely to contain. The first is enough on its own for a program with extra offsets.

### 9.2 Only together

These raise the chance, but another control or an older function has the same form. Use them as light weights, at least two different ones in one program.

| Marker | Hits | Doubt |
|---|---|---|
| `G12`/`G13` with `I` and `D` only | 0 | **Brother has the same cycle with the same words** (S500X1/S700X1 programming manual, p. 47–48). Not Fanuc, but not proof of Haas. |
| `G110`, `G111` | 0 | Fanuc lathe B-axis (21i-TB p. 356), Mazak |
| `G114` to `G129` | 0 | Brother uses `G120` to `G129` for measuring (same manual, p. 26–27) |
| `G103 P…` | 0 (bare `G103`: 4, Okuma) | `G103` is also a B-axis code of the Fanuc lathe, there alone in its block |
| `G100`/`G101` with `X` or `Y` | bare: 13, Okuma | Okuma, Fanuc lathe B-axis; `G100` is a tool change on Brother |
| A drilling cycle with `L0` | 0 | A Fanuc post can write `L` too |
| `G73`/`G83` with `I`, `J` and `K` | 0 | No Fanuc form known, but too close to macro calls |
| `M96` with `P` and `Q` | 0 | Fanuc `M96 P` exists, only `Q` is foreign |
| `G141`, `G143`, `G136` | 0 / 0 / 9, Okuma | `G136` also on Mazak; `G141` selects the sub spindle on Okuma |

### 9.3 Useless

| Marker | Hits | Why |
|---|---|---|
| `G112`, `G113` | 2, Fanuc lathe | Polar interpolation on Fanuc |
| Bare `G70`, `G71`, `G72` | 11, Fanuc lathe and Okuma | Turning cycles |
| Bare `G12`, `G13` | 1, Okuma | `G13` selects a turret on an Okuma lathe ([syntax-okuma.md](syntax-okuma.md)); a circle cycle on Brother |
| Bare `G47`, `G150`, `G161`, `G169`, `G187` | 0 / 0 / 0 / 1 (Okuma, `G169`) / 0 | Other meanings on Fanuc or Okuma |
| `G77` | 4, Fanuc lathe and Okuma | Turning cycle; grinding on Fanuc mills |
| `G174`, `G184` | 2, Okuma | `G184` is a live-tool tapping cycle on Okuma; `G174` belongs to its macro codes |
| `G35`, `G36`, `G37`, `G60`, `G107` | 0 | Exist on Fanuc or Mazak |
| `M16`, `M88`, `M89` and the other M codes | `M16`: 4, Okuma | Every machine builder has its own |
| `O` with five digits, `T1 M06`, `G53 Z0` | not counted | Ordinary Fanuc style |

A Haas program that contains none of §9.1 cannot be told from Fanuc, and gEdit should not pretend it can. The plain help text in that case: the user picks the profile by hand, or gives the machine's folder to it.

---

## 10. Templates worth shipping

Values in the examples of the data must be our own. `…` stands for a field.

| # | Template | Form, words in order | Page |
|---|---|---|---|
| 1 | Tool change and approach | `T… M06` / `G90 G54 G00 X… Y… S… M03` / `G43 H… Z… M08` | B 39, 49 |
| 2 | Program end | `G00 G90 G53 Z0` / `G53 Y0` / `M30` | B 39, 49 |
| 3 | Extra work offset | `G154 P…` | M 161 |
| 4 | Drill | `G99 G81 X… Y… Z… R… F…` / `G80` | B 27 |
| 5 | Drill with dwell | `G82 X… Y… Z… R… P… F…` | B 27–28 |
| 6 | Deep hole | `G83 X… Y… Z… R… Q… F…` | B 29 |
| 7 | Deep hole, pecks getting smaller | `G83 X… Y… Z… R… I… J… K… F…` | B 30 |
| 8 | Chip breaking | `G73 X… Y… Z… R… Q… F…` | B 21 |
| 9 | Chip breaking with full retract | `G73 X… Y… Z… R… Q… K… F…` | B 22 |
| 10 | Tap, right-hand (no `M29`) | `G84 X… Y… Z… R… J… F…` | B 30–31 |
| 11 | Tap, left-hand (no `M29`) | `G74 X… Y… Z… R… J… F…` | B 23–24 |
| 12 | Fine boring | `G76 X… Y… Z… R… P… Q… F…` | B 25 |
| 13 | Back boring | `G77 X… Y… Z… R… Q… F…` | B 26 |
| 14 | Bore, feed out | `G85 X… Y… Z… R… F…` | B 32 |
| 15 | Holes on a circle | `G81 Z… R… F… L0` / `G70 X… Y… I… J… L…` / `G80` | B 36 |
| 16 | Holes on part of a circle | `G81 Z… R… F… L0` / `G71 X… Y… I… J… K… L…` / `G80` | B 36 |
| 17 | Holes on a line | `G81 Z… R… F… L0` / `G72 X… Y… I… J… L…` / `G80` | B 36 |
| 18 | Circle | `G13 X… Y… Z… I… D… F…` / `G00 Z…` | B 37 |
| 19 | Circular pocket | `G13 X… Y… Z… I… K… Q… D… F…` / `G00 Z…` | B 38 |
| 20 | Free pocket | `G150 X… Y… Z… R… J… K… P… Q… D… G41 F…` | B 39 |
| 21 | Engrave text | `G47 P0 X… Y… Z… R… I… J… F… (…)` | B 40 |
| 22 | Local subprogram | `M97 P… L…` | M 173 |
| 23 | Subprogram | `M98 P… L…` | M 173 |
| 24 | Smoothness | `G187 P… E…` | M 166–167 |
| 25 | Rotation | `G68 X… Y… R…` / `G69` | B 5 |
| 26 | Scaling | `G51 X… Y… P…` / `G50` | B 41–43 |
| 27 | Mirroring | `G101 X0` / `G100 X0` | B 5 |
| 28 | Five-axis drilling | `G161 E… F…` / `G80` | M 162 |
| 29 | Rigid tap at an angle | `G184 X… Y… Z… F… S…` | M 166 |
| 30 | Ask the operator | `M109 P5… (…)` | M 174 |

From the parent, these templates must be replaced or removed: tapping and tapping left (they write `M29`), all cycles with `K` as the repeat count, `set-work-offset-extended` (`G10 L20`), `set-work-offset` until the `L` numbers are checked, `tilted-plane`, and the subprogram call with the count packed into `P`.

---

## 11. Open questions (verify list)

**First, and it settles most of the rest:** get the text of pages 1 to 160 of the operating manual (M) into the knowledge base, then read the G-code chapter and redo §5.

1. The 57 codes of the `remove` list, above all `G11`, `G15`/`G16`, `G30`, `G66`/`G67`, `G95`, `G96`/`G97` (§5.2).
2. Words of `G35`, `G36`, `G37`, `G136`, `G141`, `G143` and `G153`; the end of `G107`; the function of `G93`.
3. The `L` numbers of `G10`. No manual in the knowledge base shows a data entry over several blocks (`G10 L50` or `G10 L52` … `G11`) on a Haas. The profile keeps the list it inherits from the Fanuc mill (`syntax.blockNumber.dataEntry`): where such lines stand, their `N` is left alone. This is not proven for a Haas (5c-06).
4. Factory values of settings 162 and 77, and whether `J` belongs to setting 162 (§2.1). They decide the default number preset.
5. `M99 P…` inside a subprogram, and `M98` with a packed count (§2).
6. The angle word of `G68`: `R` or `P` (§4). `S` as a speed limit in `G92`.
7. `G47`: `P0` or `P1` for serial numbers, the meaning of `E`, and how a `)` or `%` in the text is read (§2, §7.4).
8. `G89`: feed or rapid out. `G163`: `E` or `Z` and `R` (§7).
9. Pre-selecting the next tool; `T` after `M06`; the highest `H` and `D` number (§3).
10. Block skip levels, a slash inside a block, `;` in files (§2).
11. Which M codes act at the start of the block (§2).
12. Macro functions, `WHILE`, the argument table and the variable map (§2).
13. Real Haas programs: a few public ones are needed as fixtures, to test the markers of §9 on true cases and not only against false ones.
