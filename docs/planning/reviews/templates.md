# Review: the built-in templates

142 templates, in eight sets. Each one ships marked "review pending" and says so in the Insert tab, in completion and in the form. This page is your list for reading them.

How to work through it:

1. Open a program of the dialect, go to the Insert tab (or type the start of the label on an empty line and press `Tab`) and insert the template.
2. Read the text it wrote against what your control accepts. Every number in a template is a sample, so check the order of words and the codes, not the values.
3. When it is right, tick the box here. When it is wrong, write what is wrong next to the row (or tell the next session); do not tick it.
4. The sign-off in the program is removing the `"review": "pending"` line of the template in its code file. You do not have to do that by hand: when a set is fully ticked, a later batch removes the marks of those entries.

The plan names the decisions to confirm in [P3b known gap 2](../phase-3-implementation.md#p3b-write-with-templates). Where a row says "the plan names it", that decision is what to look at first.

The rows added in the control help round (2026-12-25) name the manual by its document number and PDF page in the source column, and say in the check column what to look at on the control. Everything in them is review pending: nothing was tried on a control. Rows of older templates that the round changed carry a note "Changed in the control help round".

| Set | Templates |
|---|---|
| Fanuc mill | 20 |
| Fanuc lathe (system A) | 15 |
| Fanuc lathe, system B | 6 |
| Heidenhain Klartext | 29 |
| Okuma | 16 |
| Sinumerik (turning and milling) | 24 |
| Sinumerik milling program start | 1 |
| Okuma machining centre | 31 |
| **Total** | **142** |

## Fanuc mill

Set `fanuc.json`, 20 templates.

| Done | Template | What it inserts | Source named in the plan | What to check |
|---|---|---|---|---|
| [ ] | `program-start`: Program start | Tape mark, program number and a safe-start line: | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The safe-start line and the header against what your control accepts; the sample values are samples. |
| [ ] | `tool-change`: Tool change | Changes to the tool with M6, starts the spindle at the start position and comes down to the approach height with the tool length offset (G43 H). | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The tool-call order, offsets and spindle start against your control; every speed and position is a sample. |
| [ ] | `drill`: Drilling (G81) | Feeds to the hole bottom and pulls out at rapid. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. |
| [ ] | `drill-dwell`: Drilling with dwell (G82) | Like G81, with a dwell at the hole bottom for a clean flat bottom or a counterbore. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. |
| [ ] | `peck-drill`: Peck drilling (G83) | Drills in pecks and pulls out to the R level after each one, so the chips leave the hole. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. |
| [ ] | `chip-break-drill`: Chip-breaking drilling (G73) | Drills in pecks and backs off a short way between them to break the chip. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. |
| [ ] | `tapping`: Rigid tapping (G84) | Switches rigid tapping on with M29 and the speed, then taps. | the plan names it: `M29` is a machine setting and the feed is the formula pitch x speed under `G94` | Whether `M29` is the rigid tapping code on your machine, and whether pitch x speed under `G94` is the feed it wants. **Changed in the control help round:** the description says `S` is cleared after `G80`. |
| [ ] | `boring`: Boring (G85) | Feeds to the hole bottom and feeds back out, which leaves a cleaner wall than a rapid retract. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. |
| [ ] | `tool-end`: Tool end | Coolant and spindle off, Z to the reference point (G91 G28 Z0.), back to absolute positions, and an optional stop before the next tool. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The retract and the cancel codes against your control; sample positions. |
| [ ] | `program-end`: Program end | Coolant and spindle off, Z and then X and Y to the reference point, end of program and the closing tape mark. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The closing codes (spindle, coolant, `M30`/`M2`/`M02`, the closing mark) in the order your post writes them. |
| [ ] | `tapping-left`: Rigid tapping, left-hand (G74) | M29 with the speed, then a left-hand tap with `G74`; `F` is pitch times speed; `G80`. | B-64694EN-2 p.76-81; B-64484EN-2 p.106-109 | The M code for rigid tapping (parameter 5210) and that `G94` is in force. |
| [ ] | `fine-boring`: Fine boring (G76) | `G76` with the shift `Q` and dwell `P`, then `G80`. | B-64694EN-2 p.46-47; B-64484EN-2 p.63 | Which way the tip moves off the wall (parameter 5148) and how it stands at the oriented stop. |
| [ ] | `boring-spindle-stop`: Boring with spindle stop (G86) | `G86` to depth, spindle stopped, out at rapid, then `G80`. | B-64694EN-2 p.60-61; B-63944GE-2 p.94-95 | With close holes: that the spindle is back at speed before the next one. |
| [ ] | `boring-dwell`: Boring with dwell (G89) | `G89` with a dwell at the bottom and a feed out, then `G80`. | B-64694EN-2 p.66-67; B-63944GE-2 p.101 | The unit of `P` (1 ms on IS-B). |
| [ ] | `set-work-offset`: Set a work offset (G10 L2) | `G90`, then `G10 L2 P` with `X`, `Y`, `Z` for a work offset. | B-64694EN p.155-156, p.574; B-64484EN p.207 | That the values land in the chosen offset and replace what was there. |
| [ ] | `set-work-offset-extended`: Set an extended work offset (G10 L20) | `G90`, then `G10 L20 P` with `X`, `Y`, `Z` for an additional work offset. | B-64694EN p.160-161 | How many additional offsets the control has (48 or 300). |
| [ ] | `local-shift`: Local zero point (G52) | `G52` with the shift, a comment line for the moves, `G52` with zeros. | B-64694EN p.164-165 | That cutter compensation is off at both `G52` lines and that the zeros cancel the shift. |
| [ ] | `rotation`: Rotate a contour (G68, G69) | `G90 G17`, `G68` with centre and angle, a comment line for the contour, `G69`. | B-64604EN-2 p.238-239; B-64694EN-2 p.199-204 | Parameter 5400#0: whether `R` is always absolute or follows `G90`/`G91`. |
| [ ] | `tilted-plane`: Tilted working plane (G68.2, G53.1) | `G68.2` with the angles, `G53.1`, a comment line for the machining, `G69`. | B-64694EN p.299-308, p.331-337, p.361-363 | That the option is there, which rotary axes turn and which way, and that the length offset is off again before `G69`. |
| [ ] | `subprogram-call`: Subprogram call (M98) | `M98 P` with the program number; a repeat count is written in front of it. | B-64694EN p.275-277; B-64694EN-2 p.206; B-64484EN p.329-331; B-64484EN-2 p.298 | That the control reads the count in front of the four digits, and that it is not set to 8-digit program numbers. |

## Fanuc lathe (system A)

Set `fanuc-lathe.json`, 15 templates.

| Done | Template | What it inserts | Source named in the plan | What to check |
|---|---|---|---|---|
| [ ] | `program-start`: Program start | Tape mark, program number, a safe-start line (units, no nose radius compensation, feed per revolution with G99) and both axes to the reference point. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The safe-start line and the header against what your control accepts; the sample values are samples. |
| [ ] | `tool-start`: Tool start | The speed limit (G50 S), the turret station with its offset and a comment, constant cutting speed with the spindle direction, the approach and... | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The tool-call order, offsets and spindle start against your control; every speed and position is a sample. |
| [ ] | `rough-finish`: Roughing and finishing (G71, G70) | Moves to the cycle start point, roughs along Z in two blocks, the contour between the two numbered blocks, and the finishing pass over the same... | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. **Changed in the control help round:** a finishing feed on the last contour block. |
| [ ] | `threading`: Threading (G76) | Multi-pass threading in two blocks: | the plan names it: the `G76` finish allowance `R` is written with a point | The two `G76` blocks, the packing of `P`, and `R` written with a point; whether your control reads it so. **Changed in the control help round:** new sample values (an M30x2 thread), no longer the manual example. |
| [ ] | `grooving`: Grooving (G75) | Plunges into the diameter in pecks and steps along Z for a wide groove. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. |
| [ ] | `face-drill`: Drilling on the face (G83) | Drills on centre along Z in pecks of Q and cancels the cycle with G80. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. **Changed in the control help round:** new sample values with clearance: start at Z6, R point at Z2, bottom at Z-32. |
| [ ] | `tool-end`: Tool end | Back to the tool change position at rapid with the offset cancelled (station and 00), coolant off and an optional stop. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The retract and the cancel codes against your control; sample positions. |
| [ ] | `program-end`: Program end | Spindle off, end of program and the closing tape mark. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The closing codes (spindle, coolant, `M30`/`M2`/`M02`, the closing mark) in the order your post writes them. |
| [ ] | `face-rough-finish`: Face roughing and finishing (G72, G70) | Two `G72` blocks, the contour between the two numbered blocks (finishing feed on the last one), then `G70`. | B-64694EN-1 p.69-72, p.76-77, p.90-91; B-64484EN-1 p.70-71 | That the first contour block moves in Z only, the signs of `U` and `W`, and the finishing feed. |
| [ ] | `pattern-finish`: Pattern repeating and finishing (G73, G70) | Two `G73` blocks, the contour between the two numbered blocks (finishing feed on the last one), then `G70`. | B-64694EN-1 p.73-77; B-64484EN-1 p.72-75 | The relief `U` as a signed radius, and that there is room to back off from the start point. |
| [ ] | `threading-passes`: Threading pass by pass (G92) | `G92` with end, lead and first diameter, one block per further diameter, `G0`. | B-64694EN-1 p.31, p.34-36, p.40-43, p.50-52; B-64484EN-1 p.38-41 | That the following passes may write `X` only, and the sign of a taper `R`. |
| [ ] | `face-grooving`: Face grooving or drilling (G74) | The `G74` retract block and the block with end position, peck, step and feed. | B-64694EN-1 p.80-81 | `P` and `Q` without a point, `P` as a radius; with `X` and `P` empty it pecks in Z only. |
| [ ] | `face-tapping`: Rigid tapping on the face (G84) | `G97 G99` with the speed, `M29`, `G84` to depth, `G80`. | B-64694EN-1 p.101, p.115-119; B-64484EN-1 p.110-115; B-64303EN-1 p.897-898 | The M code of rigid tapping, and that `G18` is in force. |
| [ ] | `side-drill`: Drilling on the side (G87) | `G98`, `G87` along X with the driven tool, `G80`, `G99`. | B-64694EN-1 p.93-100; B-64484EN-1 p.92-95; B-64310EN-01 p.219 | The C axis and driven-tool M codes before it, the clamp code, and whether `Q` counts as a radius. |
| [ ] | `subprogram-call`: Subprogram call (M98) | `M98 P` with the program number. | B-64694EN p.274-277; B-64694EN-1 p.243 | The repeat count in front of the four digits, and no 8-digit program numbers. |

## Fanuc lathe, system B

Set `fanuc-lathe-b.json`, 6 templates.

| Done | Template | What it inserts | Source named in the plan | What to check |
|---|---|---|---|---|
| [ ] | `program-start`: Program start | G-code system B: | the plan names it: the system B program start avoids `U`/`W` | That the safe-start line is accepted (units, `G40`, `G95`, `G91 G28 X0. Z0.`, `G90`) and that the machine takes no `U`/`W` there. |
| [ ] | `tool-start`: Tool start | G-code system B: | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The tool-call order, offsets and spindle start against your control; every speed and position is a sample. |
| [ ] | `threading-passes`: Threading pass by pass (G78) | As system A, with `G78` for `G92`. | B-64694EN-1 p.26-30, p.40-43 | That `G78` is the pass-by-pass threading code on your control. |
| [ ] | `face-drill`: Drilling on the face (G83) | `G90`, then the cycle block under `G91 G98` with `G83`, `G80`, `G90`. | B-64694EN-1 p.97 | That `R` and `Z` under `G91` are distances from the start level, so the tool never goes at rapid into the part. |
| [ ] | `face-tapping`: Rigid tapping on the face (G84) | `G95` for `G99`, `M29`, then `G84` under `G91 G98`, `G80`, `G90`. | B-64694EN-1 p.95, p.97, p.115-119; B-64303EN-1 p.897-898 | The cycle block under `G91`, and the M code of rigid tapping. |
| [ ] | `side-drill`: Drilling on the side (G87) | `G94`, `G87` under `G91 G98` (`X` from the R point, as a diameter), `G80`, `G90 G95`. | B-64694EN-1 p.95, p.97-100 | The `X` distance as a diameter from the R point, and the C axis and driven-tool codes. |

## Heidenhain Klartext

Set `heidenhain.json`, 29 templates.

| Done | Template | What it inserts | Source named in the plan | What to check |
|---|---|---|---|---|
| [ ] | `program-start`: Program start | BEGIN PGM with the name and the unit, and the stock as a box (BLK FORM) for the control's graphics. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The safe-start line and the header against what your control accepts; the sample values are samples. |
| [ ] | `tool-call`: Tool call | Calls the tool along Z with its speed, then moves up to a safe height at rapid without radius compensation and starts the spindle. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The tool-call order, offsets and spindle start against your control; every speed and position is a sample. |
| [ ] | `drill`: Drilling (cycle 200) | Defines drilling cycle 200 and calls it at the first hole with M99. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. **Changed in the control help round:** new help text of `Q204`. |
| [ ] | `universal-drill`: Universal drilling (cycle 203) | Defines cycle 203: | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. **Changed in the control help round:** new help text of `Q204`. |
| [ ] | `rigid-tap`: Rigid tapping (cycle 207) | Defines rigid tapping cycle 207 and calls it at the first hole with M99. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. **Changed in the control help round:** new help text of `Q204`. |
| [ ] | `centering`: Centering (cycle 240) | Defines centering cycle 240, to a diameter or to a depth, and calls it at the first hole with M99. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. **Changed in the control help round:** new help text of `Q204`. |
| [ ] | `line`: Straight move (L) | A straight move to the coordinates you fill in; an empty one is left out. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. |
| [ ] | `circle`: Circle around a centre (CC, C) | Sets the circle centre (CC) and moves on the arc to the end point (C); the radius is the distance from the centre to the start point. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. |
| [ ] | `stop`: Program stop | Stops the program; the operator continues with NC start. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. |
| [ ] | `program-end`: Program end | Moves up at rapid with coolant off, ends the program with M30 and closes it with END PGM, whose name and unit have to match BEGIN PGM. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The closing codes (spindle, coolant, `M30`/`M2`/`M02`, the closing mark) in the order your post writes them. |
| [ ] | `ream`: Reaming (cycle 201) | Cycle 201 with its parameters and a call with `M99`. | 892905-18 p.90-91 | The retract feed `Q208`. |
| [ ] | `bore`: Boring (cycle 202) | Cycle 202 with `Q214=0` and `Q336`, called with `M99`. | 892905-18 p.92-95 | The cutting edge against the angle `Q336` and the direction `Q214`; with 0 the tool comes out along the wall. |
| [ ] | `deep-drill`: Universal deep-hole drilling (cycle 205) | Cycle 205 with all its parameters, called with `M99`. | 892905-18 p.106-113 | A pilot hole `Q379` with the feed `Q253`; on an older control delete `Q208` and `Q395`. |
| [ ] | `tap-floating`: Tapping with a floating holder (cycle 206) | Cycle 206, called with `M99`. | 892905-18 p.133-135 | That feed is speed times pitch and that the spindle turns before the call. |
| [ ] | `bore-mill`: Bore milling (cycle 208) | Cycle 208, called at the hole centre with `M99`. | 892905-18 p.114-116; 670 388-12 p.99, p.101; 1096886-12 p.90, p.92 | The infeed per turn against the tool; with `Q342=0` what an older control does with a large hole. |
| [ ] | `thread-mill`: Thread milling (cycle 262) | Cycle 262, called at the hole centre with `M99`. | 892905-18 p.146-151 | `Q355` for your cutter (a single-row one needs 1) and the approach feed `Q512`. |
| [ ] | `rectangular-pocket`: Rectangular pocket (cycle 251) | Cycle 251, called with `M99`. | 892905-18 p.173-178 | The tool table `ANGLE` for the helix, and `Q439` on an older control. |
| [ ] | `circular-pocket`: Circular pocket (cycle 252) | Cycle 252, called at the pocket centre with `M99`. | 892905-18 p.179-185 | The same as the rectangular pocket. |
| [ ] | `slot`: Slot (cycle 253) | Cycle 253, called with `M99`. | 892905-18 p.186-190 | Plunging and `ANGLE`, and where the tool stands after the cycle. |
| [ ] | `face-milling`: Face milling (cycle 233) | Cycle 233, called with `M99`. | 892905-18 p.212-220; 1096886-12 p.172-174 | The start position beside the face for your `Q367`, `Q386` below `Q227`, and whether your control has the cycle. |
| [ ] | `pattern-circle`: Point pattern on a circle (cycle 220) | Cycle 220 alone, without a call line. | 892905-18 p.252-255 | Define the machining cycle first and delete its `M99` line. |
| [ ] | `pattern-lines`: Point pattern on lines (cycle 221) | Cycle 221 alone, without a call line. | 892905-18 p.256-258 | The same as for cycle 220. |
| [ ] | `datum-shift`: Datum shift (TRANS DATUM AXIS) | `TRANS DATUM AXIS` with all three axes. | 892903-18 p.379-382 | The status display after the block. |
| [ ] | `datum-reset`: Cancel the datum shift (TRANS DATUM RESET) | `TRANS DATUM RESET`. | 892903-18 p.379-382 | That it cancels a shift made by cycle 7 as well. |
| [ ] | `tilt-plane`: Tilt the working plane (PLANE SPATIAL) | `PLANE SPATIAL` with three angles and `TURN MB MAX FMAX`, `TURN FMAX` or `STAY`. | 892903-18 p.409-415, p.428-437, p.487 | How the axes move with `TURN MB MAX`, and which of two axis positions is taken. |
| [ ] | `tilt-reset`: Cancel the tilt (PLANE RESET) | `PLANE RESET` with the positioning choice. | 892903-18 p.410, p.413 | How the axes move with `TURN MB MAX`. |
| [ ] | `subprogram`: Subprogram (LBL, LBL 0) | `LBL`, a comment line, `LBL 0`. | 892903-18 p.246-250 | That it stands behind `M30` or `M2`. |
| [ ] | `subprogram-call`: Call a subprogram (CALL LBL) | `CALL LBL` with the number. | 892903-18 p.246-250 | The label number range (1 to 999 on an iTNC 530). |
| [ ] | `repeat`: Repeat a program section (LBL, CALL LBL REP) | `LBL`, a comment line, `CALL LBL … REP`. | 892903-18 p.246-250 | That the section runs once more than `REP` says, and that the infeed is incremental. |

## Okuma

Set `okuma.json`, 16 templates.

| Done | Template | What it inserts | Source named in the plan | What to check |
|---|---|---|---|---|
| [ ] | `program-start`: Program start | The optional tape header, the program name, a description and the spindle speed limit (G50 S). | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The safe-start line and the header against what your control accepts; the sample values are samples. |
| [ ] | `tool-start`: Tool start | Moves to the index position, indexes the turret (nose radius offset, tool, offset), starts constant cutting speed and approaches with coolant. | the plan names it: the Okuma tool word is the six-digit form | The six-digit tool word and the order: index position, nose radius offset, tool, offset; the constant cutting speed lines. |
| [ ] | `face-drill`: Face drilling (G74) | Drills along Z in pecks of D with G74 (X0 is a centre hole) and returns to the start position. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. **Changed in the control help round:** `D` and `F` must be above 0. |
| [ ] | `threading`: Threading (G71) | The whole thread from one block: | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. **Changed in the control help round:** `D`, `H` and `F` must be above 0; the empty pattern choice now says the control takes `M73`. No `G95` is written (open, see TODO). |
| [ ] | `lap-rough-finish`: LAP roughing and finishing (G85, G87) | The finished contour between G81 and G80 (fill in the blocks between the two contour points), the roughing call G85 and the finishing call G87. | the plan names it: the contour is written before the call, and LAP is an option of the control | The contour between `G81` and `G80`, then the `G85`/`G87` calls; whether your machine has LAP at all. **Changed in the control help round:** the first contour block has `X` and `Z`; `D` and `F` must be above 0. |
| [ ] | `live-drill`: Driven-tool drilling (G181) | C-axis on (M110), driven tool on (SB= with M13), feed per minute, the drilling cycle at the first hole (add more C positions after it), cancel with... | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. **Changed in the control help round:** it starts with `M5`, `M110`, `M146`; `C` must be between -359.999 and 359.999; `F` above 0. |
| [ ] | `tool-end`: Tool end | Back to the index position with coolant off and an optional stop. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The retract and the cancel codes against your control; sample positions. |
| [ ] | `program-end`: Program end | Spindle off, end of program and, if wanted, the % that ends a program on tape. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The closing codes (spindle, coolant, `M30`/`M2`/`M02`, the closing mark) in the order your post writes them. |
| [ ] | `tapping`: Tapping with the turning spindle (G77, G78) | `G97` speed, `G95`, start point, `G77` or `G78` (turning-spindle tapping). | LG33-019-R22 p.205-208; LG33-013-R4 p.145-146; LG32-164-R30 p.401-407 | That the cycle starts and stops the spindle itself, and whether a setting makes it synchronized. |
| [ ] | `face-threading`: Threading on the face (G72) | `G97` speed, `G95`, start point, one `G72` block. | LG33-019-R22 p.179-182; LG37-005-R4 p.285-289 | The side of the infeed (`M32`) on a face and the sign of the allowance `W`. |
| [ ] | `grooving`: Grooving (G73) | `G97` speed, `G95`, start point, one `G73` block. | LG33-019-R22 p.199-201, p.204; LG33-013-R4 p.141-144; LG37-005-R4 p.285-290 | Whether `D` is a radius or a diameter value (the manuals do not say). |
| [ ] | `live-peck-drill`: Driven-tool deep-hole drilling (G183) | `M5`, `M110`, `M146`, driven tool, `G183` at the first hole, `G180`, retract, `M12`, `G95`, `M109`. | LG33-019-R22 p.209-222, p.248-249; LG37-005-R4 p.122, p.292-296 | The size of the pull-back (a machine setting) and the C-axis codes. |
| [ ] | `live-tap`: Driven-tool tapping (G184) | The same frame with `G184`. | LG33-019-R22 p.222-223, p.234, p.246 | Whether your setting has `G184` on floating or synchronized tapping. |
| [ ] | `live-sync-tap`: Driven-tool synchronized tapping (G178, G179) | The same frame with `G178` or `G179`. | LG33-019-R22 p.233-238; LG33-013-R4 p.170-172 | That the synchronized tapping option is there. |
| [ ] | `subprogram-call`: Subprogram call (CALL) | `CALL O…`, once or `Q` times. | LG33-019-R22 p.15-17, p.451-453; LG32-164-R8 p.473-474; LG37-005-R4 p.249, p.342-343 | That the macro option is there; `O0123` and `O123` are different names. |
| [ ] | `subprogram`: Subprogram frame (O, RTS) | The name line `O…`, a comment and `RTS`. | LG33-019-R22 p.15-17, p.451-453 | The same macro option. |

## Sinumerik (turning and milling)

Set `sinumerik.json`, 24 templates.

| Done | Template | What it inserts | Source named in the plan | What to check |
|---|---|---|---|---|
| [ ] | `program-start`: Program start | A description, the safe-start line for turning or milling, the units and the work offset. | the plan names it: the Sinumerik program start is shared by turning and milling | Both safe-start lines (turning and milling) and the work offset against what your control accepts. |
| [ ] | `tool-start`: Tool start | Selects the tool by name with its cutting edge, starts constant cutting speed with the speed limit LIMS= and approaches with coolant. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The tool-call order, offsets and spindle start against your control; every speed and position is a sample. |
| [ ] | `stock-removal`: Stock removal (CYCLE95) | Roughs and finishes along a contour that a subprogram or a labelled section describes, with the three feeds as arguments. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. |
| [ ] | `threading`: Thread turning (CYCLE99) | Cuts a straight thread in several passes. | the plan names it: the 29 arguments of `CYCLE99` and the fixed literals (`_NSP 0`, `_NUMTH 1`, `_MID 0`, `_GDEP 0`, `_PIT1 0`, `_FDEP 0`, `_GST 1`, `_GUD 0`, `_IFLANK 0`, `_DMODE 0`, `_AMODE 0`) | Insert it on a cycle screen of your control and compare every argument and the fixed literals with the screen; the order of the 29 arguments. **Changed in the control help round:** the spindle default is `M3` (a right-hand thread towards the chuck); it was `M4`. |
| [ ] | `tool-end`: Tool end | Back to the tool change position with coolant off and an optional stop. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The retract and the cancel codes against your control; sample positions. |
| [ ] | `tool-change`: Tool change | Loads the tool with M6, activates its cutting edge D, starts the spindle and approaches the start position. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The tool-call order, offsets and spindle start against your control; every speed and position is a sample. |
| [ ] | `drill`: Drilling (CYCLE81) | Sets the drilling feed, makes CYCLE81 modal with MCALL, drills the first hole and ends the modal call. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. **Changed in the control help round:** the safety distance must be above 0. |
| [ ] | `drill-dwell`: Drilling with dwell (CYCLE82) | Like CYCLE81 with a dwell at the bottom, for a counterbore or a flat bottom. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. **Changed in the control help round:** the safety distance must be above 0. |
| [ ] | `peck-drill`: Deep-hole drilling (CYCLE83) | Pecks to the final depth, breaking the chip or pulling out after each peck. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. **Changed in the control help round:** the safety distance must be above 0. |
| [ ] | `tapping`: Rigid tapping (CYCLE84) | Taps with the spindle under position control; the pitch and the speeds are arguments of the cycle, not the feed in force. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The cycle's parameter order, defaults and required words on your control; every sample value is a sample. **Changed in the control help round:** the safety distance must be above 0. |
| [ ] | `program-end`: Program end | Coolant and spindle off and the end of the program. | the plan names it: the Sinumerik program end is shared by turning and milling | The closing lines for both turning and milling. |
| [ ] | `grooving`: Grooving (CYCLE93) | `G95 F`, then `CYCLE93` (outside, along Z). | 840D cycles manual LY4401.10092 (2004) p.286-294 | Whether the depth is a radius or a diameter value, and the two tool edges in two D numbers in a row. |
| [ ] | `part-off`: Parting off (CYCLE92) | `G95`, then `CYCLE92` with 17 arguments. | 840D sl NC programming, SW 4.94 (2020) p.1080-1082; 840D sl/828D turning operating manual (2013) p.344-345 | Which blade edge stands at the start position, and that your control has `CYCLE92`. |
| [ ] | `thread-cutting`: Thread turning, older controls (CYCLE97) | `G97` speed with `M3`, then `CYCLE97`. | 840D cycles manual LY4401.10092 (2004) p.316-322; 840D sl NC programming, SW 4.94 (2020) p.223 | Right- or left-hand with `M3`/`M4` for your tool; a spindle encoder. |
| [ ] | `ream`: Reaming (CYCLE85) | `MCALL CYCLE85`, the position, `MCALL`. | 840D sl NC programming, SW 4.94 (2020) p.1078-1079; 840D cycles manual LY4401.10092 (2004) p.78-79 | The two feeds in the call, and that no `F` is needed. |
| [ ] | `bore`: Boring with an oriented stop (CYCLE86) | `F`, `MCALL CYCLE86`, the position, `MCALL`. | 840D sl NC programming, SW 4.94 (2020) p.1079-1080; 840D cycles manual LY4401.10092 (2004) p.81-83 | The lift-off direction against the stop angle, and that the spindle does `SPOS`. |
| [ ] | `tapping-chuck`: Tapping with a compensating chuck (CYCLE840) | Speed, `MCALL CYCLE840`, the position, `MCALL`. | 840D sl NC programming, SW 4.94 (2020) p.1115-1118; 840D cycles manual LY4401.10092 (2004) p.70-75 | The encoder choice, and the retract direction opposite to the start direction. |
| [ ] | `hole-row`: Row of holes (HOLES1) | `F`, `MCALL CYCLE81`, `HOLES1`, `MCALL`. | 840D sl NC programming, SW 4.94 (2020) p.1031; 840D cycles manual LY4401.10092 (2004) p.91, 94-97 | That each position gets a hole, once. |
| [ ] | `hole-circle`: Bolt circle (HOLES2) | `F`, `MCALL CYCLE81`, `HOLES2`, `MCALL`. | 840D sl NC programming, SW 4.94 (2020) p.1031-1033; 840D cycles manual LY4401.10092 (2004) p.99-101 | A step angle of 0 spreads the holes evenly. |
| [ ] | `rectangular-pocket`: Rectangular pocket (POCKET3) | `POCKET3` with 29 arguments. | 840D sl NC programming, SW 4.94 (2020) p.1033-1036; 840D cycles manual LY4401.10092 (2004) p.144-152; milling operating manual (2013) p.341-345 | The helix radius against the cutter radius, and that the position is the centre. |
| [ ] | `circular-pocket`: Circular pocket (POCKET4) | `POCKET4` with 19 arguments. | 840D sl NC programming, SW 4.94 (2020) p.1036-1038; 840D cycles manual LY4401.10092 (2004) p.153-157; milling operating manual (2013) p.345-347 | Argument 5 is the radius here; a control-written call can hold the diameter. |
| [ ] | `face-milling`: Face milling (CYCLE61) | `CYCLE61` without limiting walls. | 840D sl NC programming, SW 4.94 (2020) p.1048-1050; milling operating manual (2013) p.338-340 | That the cutter may run out over every side, and the step width. |
| [ ] | `swivel-plane`: Swivel the working plane (CYCLE800) | Three `CYCLE800` calls: tilt, back to zero, `CYCLE800()`. | 840D sl NC programming, SW 4.94 (2020) p.1098-1101; 840D cycles manual LY4401.10092 (2004) p.212-221; BS.000508 p.31-32 | The swivel data record name, retract, mode and direction of your machine; move clear before the second call. |
| [ ] | `offset-rotation`: Offset and rotation (TRANS, AROT) | `TRANS`, `AROT RPL=`, `TRANS`. | 840D sl NC programming, SW 4.94 (2020) p.310-321, 335 | That `TRANS` alone clears every programmed offset and rotation. |

## Sinumerik milling program start

Set `sinumerik-mill.json`, 1 template. The milling profile's own program start replaces the turning one of `sinumerik.json`; it had no row before the control help round.

| Done | Template | What it inserts | Source named in the plan | What to check |
|---|---|---|---|---|
| [ ] | `program-start`: Program start | A description, the milling safe-start line (`G17 G90 G94 G40`), the units and the work offset. | none named for this one; the plan asks for the whole set to be read (P3b known gap 2) | The safe-start line and the work offset against what your control accepts. |

## Okuma machining centre

Set `okuma-mill.json`, 31 templates, added with step D7.1. They were written from the OSP-P200M
programming manual MG33-018-R11 (German, 2011; [the syntax note](../syntax/syntax-okuma-mc.md)
explains the page numbers) and not tried on a control. All are review pending.

| Done | Template | What it inserts | Source | What to check |
|---|---|---|---|---|
| [ ] | `program-start`: Program start | The optional file header, the program name, a description, the usual modes and the work coordinate system. | OSP-P200M manual 2011, PDF p. 11:12-13, 11:60 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `tool-change`: Tool change | Changes the tool with M6, prepares the next one, starts the spindle at the start position and comes down to the approach height with the tool length offset (G56 H). | OSP-P200M manual 2011, PDF p. 11:68-69, 11:72 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `work-coordinate-system`: Work coordinate system (G15) | Selects a work coordinate system for all blocks that follow. | OSP-P200M manual 2011, PDF p. 11:60 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `machine-retract`: Retract in machine coordinates (G16 H0) | Moves Z at rapid to a height in the machine's own coordinates, for this block only; the next block is back in the work coordinate system. | OSP-P200M manual 2011, PDF p. 11:60 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `home-position`: Move to a fixed machine position (G30) | Moves the axes to a position stored in the machine. | OSP-P200M manual 2011, PDF p. 11:34 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `local-shift`: Local shift and rotation (G11, G10) | Moves the zero point and turns the plane, and switches both off again. | OSP-P200M manual 2011, PDF p. 11:62-63 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `length-compensation`: Tool length compensation (G56) | Moves to a height in Z with the tool length offset. | OSP-P200M manual 2011, PDF p. 11:72 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `length-compensation-off`: Tool length compensation off (G53) | Ends the tool length compensation. | OSP-P200M manual 2011, PDF p. 11:72 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `cutter-compensation`: Cutter radius compensation (G41, G42, G40) | Switches the compensation on along the approach and off along the departure. | OSP-P200M manual 2011, PDF p. 11:73-97 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `arc-centre`: Arc with centre (G2, G3) | An arc by its end point and its centre. | OSP-P200M manual 2011, PDF p. 11:53-55 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `arc-radius`: Arc with radius (G2, G3) | An arc by its end point and its radius. | OSP-P200M manual 2011, PDF p. 11:53-55 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `helix`: Helix (G2, G3) | An arc with a move in Z, less than one full turn in each block. | OSP-P200M manual 2011, PDF p. 11:56 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `dwell`: Dwell (G4) | Waits before the next block. | OSP-P200M manual 2011, PDF p. 11:57 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `drill`: Drilling (G81) | Feeds to the hole bottom and pulls out at rapid. | OSP-P200M manual 2011, PDF p. 11:138 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `chip-break-drill`: Peck drilling with chip break (G73) | Drills in pecks and pulls back only a short way after each one. | OSP-P200M manual 2011, PDF p. 11:133-134 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `peck-drill`: Deep-hole drilling (G83) | Drills in pecks and goes back to the R level after each one, so the chips clear. | OSP-P200M manual 2011, PDF p. 11:139-140 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `peck-drill-two-step`: Deep-hole drilling, short and full retracts (G83 I J) | Pulls back a short way after every depth I and goes to the R level after every depth J. | OSP-P200M manual 2011, PDF p. 11:139-140 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `tapping`: Tapping (G84) | Starts the spindle and taps a right-hand thread. | OSP-P200M manual 2011, PDF p. 11:141, 11:133 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `tapping-left`: Tapping, left-hand (G74) | Starts the spindle and taps a left-hand thread. | OSP-P200M manual 2011, PDF p. 11:135 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `fine-boring`: Fine boring (G76) | Bores to depth, turns the spindle to a fixed angle and moves the tool off the wall before it pulls out. | OSP-P200M manual 2011, PDF p. 11:136-137 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `boring`: Boring, feed out (G85) | Feeds to the bottom and back out to the R level. | OSP-P200M manual 2011, PDF p. 11:142 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `return-level`: Return level for M53 (G71) | Stores the height a drilling cycle with M53 goes back to between the holes. | OSP-P200M manual 2011, PDF p. 11:123, 11:133 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `bolt-circle`: Bolt circle (BHC) | Evenly spaced holes on a circle. | OSP-P200M manual 2011, PDF p. 11:157 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `hole-grid`: Hole grid (GRDX) | Holes on a grid, row after row along X. | OSP-P200M manual 2011, PDF p. 11:152 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `hole-line`: Hole line (LAA) | Holes on a line at an angle. | OSP-P200M manual 2011, PDF p. 11:151 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `face-rectangle`: Face a rectangle (FMILR, FMILF) | Faces a rectangle; the control works out the paths from the radius offset D. | OSP-P200M manual 2011, PDF p. 11:163-168 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `tool-end`: Tool end | Coolant off, retract in machine coordinates, spindle off and an optional stop. | OSP-P200M manual 2011, PDF p. 11:60, 11:69 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `program-end`: Program end | Coolant off, retract in machine coordinates, spindle off and end of program. | OSP-P200M manual 2011, PDF p. 11:60, 11:69 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `subprogram-call`: Subprogram call (CALL) | Runs a subprogram, once or Q times, and goes on after this block. | OSP-P200M manual 2011, PDF p. 11:188 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `subprogram`: Subprogram frame (O, RTS) | The first and the last line of a subprogram: its name, and RTS, which goes back to the block after the CALL. | OSP-P200M manual 2011, PDF p. 11:184-187 | The order of the words and the codes against your control; every number is a sample. |
| [ ] | `conditional-jump`: Conditional jump (IF) | Jumps to a block when a variable has a certain value. | OSP-P200M manual 2011, PDF p. 11:201-203 | The order of the words and the codes against your control; every number is a sample. |
