# TODO

The open items of gEdit, and only those. Last updated 2026-12-26, with the command changes of step D7.3 (Brother) and the faults they closed.

- The release of v1.2.0 followed [the finish plan](docs/planning/v1.2-finish.md): part A was the session, part B the owner's test of the release build. Part C is what stays marked after the tag, part D what comes after.
- The list as it stood on 2026-10-28, with its history of finished items, is [archived](docs/planning/archive/todo-2026-10.md). Nothing in it is open work unless it is repeated here or in part D of the finish plan.
- What is built, and why: [architecture](docs/planning/architecture.md). The plans: [the planning index](docs/planning/README.md).

An item marked "(state unknown since 2026-10-28)" was open in the archived list and nobody has checked it since. It stays open until someone does.

## Faults in the built-in commands (found 2026-12-25, each confirmed by a run)

Found while the new dialects of [step D7](docs/planning/more-dialects.md) were reviewed, then checked on the shipped dialects by running the commands on small programs. "Silent" means no refusal, no row and no note. All are in v1.2.0 unless marked. The source files are in `src-tauri/crates/gedit-nc/src/`. Each fix needs a test that fails without it. They are fixed before any new dialect lands.

Blockers (a command changes a program wrongly, silently):

- [x] **Expand Drilling Cycles after a subprogram call.** `G0 X10. Y10.` / `G0 Z2.` / `M98 P100` / `G98 G81 X10. Y10. Z-10. R2. F100.`: the expansion drops the X/Y position and the approach to R, and takes the Z from before the call as the initial level. Also Sinumerik (`L100`, `EXTCALL`, `CALL`, a call by name) and Klartext (`CALL LBL`, `CALL PGM`). `G65` is refused correctly. Cause: the path tracker does not forget positions at a call (`path.rs` about l. 1901; only `walker.rs` `call` forgets). Fix: in the walks of `expand_cycles.rs`, Rotate and Mirror, including the lines above a selection, forget all positions where `geom::line_has_call` answers.
- [x] **Rotate or Mirror on a selection below a call** uses the companion axis from before the call (`G0 X10. Y20. Z50.` / `M98 P100` / `G1 X30. F100.`, last block selected, Rotate 90 writes `X-20. Y30.`). Same cause.
- [x] **A mirror cancelled for one axis is read as cancelled for all.** Fanuc mill and lathe: `G51.1 X0. Y0.` / `G1 X10. Y10.` / `G50.1 X0.` / `G1 X20. Y20.`: Address Arithmetic on the whole program, and Translate, Rotate and Mirror on a selection of the last block, change it as unmirrored; Extents counts it as normal. Cause: `modal.rs` `apply_frame` (about l. 1642) closes the group without looking at the axis words. Fix: keep the axes a mirror opened and close only when all are named or none is written.
- [x] **The repeat count of a cycle without an expansion is not read.** Fanuc mill `G74 G76 G84 G87 G88` (`K`), `G84.2 G84.3` (`L`); Fanuc lathe `G83 G84 G85 G87 G88 G89 G83.5 G83.6 G87.5 G87.6`. `G91 G99 G84 X10. Y10. Z-12. R-48. F100. K5`, then `G90 G1 X100.`: Rotate 90 writes `X-10. Y100.` where `X-50. Y100.` is right; Extents shows one repeat. With `K0` and a position, Extents reports a depth nobody cuts. Cause: `path.rs` `cycle_words` (about l. 3264) finds the repeat word only through `expandRole: "repeat"`, which the loader drops without `expand`. Fix: a role for the repeat word that does not depend on `expand`; with 0 and a position, X/Y unknown.
- [x] **`G31` (probing): the target is taken as reached. On `dev` only, not in v1.2.0** (opened when the entry was added to the Fanuc data). Rotate writes the unreached target as a position; Expand uses it as the initial level; inside an active cycle `G31` ends the cycle for gEdit, so a later `Z… R…` block has Z changed and R left. Fix: a mark "end point not known" on the entry; a non-modal motion code must not clear a cycle (`modal.rs` about l. 1497). **Close before the next release.**
- [x] **A tool change is treated as no move.** After `T2 M6`, Expand drops the X/Y of a cycle that drills the hole of the tool before, and Rotate takes its companion axis across `M6`. Right only where the change leaves X/Y alone. Decided: only Expand forgets the positions at a tool change; Rotate and Mirror read the other axis from before it, as the program itself does.
- [x] **Expand with `G98` and an initial level at or below the hole bottom** writes no retract; the next hole is approached at depth. Rare program.
- [x] **Sinumerik `MCALL` and Okuma `MODIN`:** positions below a modal call are changed by Address Arithmetic (and by Translate on a selection under `MCALL`), where the same case under Fanuc `G66` is refused.
- [x] **Okuma `G161` to `G170`:** on a lathe each runs a macro after every move, like `MODIN`, but positions below it were changed. On a machining centre `G169` and `G170` switch the tool-tip compensation; those programs now open with their own profile, so the lathe data marks these codes with `sets.callAfterMoves: "on"`.

Wrong reports (no program is changed):

- [x] **A tool number given as a variable** (`T#5 M6`, Sinumerik `T=R5 M6`) is booked to the `T` before it in the tool list, Extents, Statistics and Time and the program map. Fanuc lathe `T#5`, Okuma `T=V5` and Klartext `TOOL CALL Q5` are not seen as a change at all. Cause: `tool_list.rs` about l. 1023, `modal.rs` about l. 2018, `src/lib/core/profiles/outline.ts` about l. 694 fall back to the last tool. Fix: the existing "tool change without a tool number" path.
- [x] **Address Arithmetic says nothing about a call** (`M98`, `G65`, `MODIN`): the words it changes are right, the called program is not touched and no row says so.
- [x] **Extents merges work offsets that differ only in their number** (`G54.1 P1`/`P2`, Okuma `G15 H1`/`H2`, Klartext cycle 247) into one row. Cause: `extents.rs` `change_offset` (about l. 577) compares the code only.
- [x] **Sinumerik `TURN=R1`** (turns as a variable) is read as no extra turn by Extents, the time estimate and the backplot.
- [x] **`M19 S90`** (spindle orientation, an angle) was scaled by Scale Spindle Speed. It now honours the words an entry owns (`ownWords`), and the Sinumerik `M19` declares `S` (older Siemens manuals). Fanuc, Okuma and Klartext are left as they were: none of their manuals writes the angle as `M19 S…`, so an `S` there is still scaled.
- [x] **Sinumerik `G505`–`G599`** are not in the database; Extents counts their positions under `G54`.
- [x] **Address Arithmetic after a one-shot cycle inside a modal one** (constructed: an Okuma lathe `G74` inside `G181`) changes a block of the outer cycle without a row (`address_arithmetic.rs` about l. 2329).

Fixed with [step D7.2](docs/planning/more-dialects.md#d72-haas-milling-and-mazak-eiaiso) (in the shipped dialects):

- [x] **A selection starting at a block reached by `M98 Q…`, `M98 P… Q…` or `M99 P`** was changed from the position of the line above. The position is now unknown there.
- [x] **Address Arithmetic calculated counts beside an axis** (`K3` of a cycle, `P` and `L` of `M98`). They are now left and listed.
- [x] **"Spindle is stopped" at a local subprogram behind the program end** (Fanuc `M98 Q`, Klartext `CALL LBL`), a false report.
- [x] **Statistics and Time left out the part arc of a Sinumerik helix with `TURN=`.**
- [x] **A Fanuc spiral or cone** (`G2`/`G3` with `L` or `Q`) was read as a plain arc. It is now "cannot compute".
- [x] **A Fanuc drilling cycle stored with `K0`** lost its depth in Extents without a row. It is now "not resolved".
- [x] **Remove Comments removed comments the control reads** (`#3000`, `#3006`, `MSG`, `G215`, `*RO*`, `*HD*`).
- [ ] **Sinumerik full circle with `TURN=`** (start = end): `G3 X10 Y0 I-10 J0 TURN=2`: Time counts 2 turns, the Backplot draws 3.
- [ ] **A stored Fanuc cycle without a position** (`G81 Z-15. R1. F100. K0`) on a machine with parameter K0D = 1: the hole at the present position is not reported.

Found with [step D7.3](docs/planning/more-dialects.md#d73-brother-and-hurco-nc) in the shipped dialects, now fixed except the last (a `/` separates blocks):

- [x] **A stored cycle continued under `G91`** (Fanuc and its children): `G0 X0. Y0. Z50.` / `G99 G81 X10. Y5. Z-10. R2. F300.` / `G91 X10. K3` / `G90 G80`: Expand Drilling Cycles reads the stored `R2.` and `Z-10.` as distances from the present height and writes holes from Z52 to Z42 instead of R2 to Z-10; Extents says the same. Keep the stored `R` and `Z` in the distance mode they were written in, or refuse a change of mode inside a cycle.
- [x] **The return level at a jump target** in Expand Drilling Cycles (write out cycles): `G0 Z100.` / `GOTO100` / `G0 Z5.` / `N100 G98 G81 X10. Y5. Z-10. R2. F300.` / `X20.` / `G80`: the holes return to Z5, the control returns to Z100. The same in a subprogram behind `M30`. Treat Z as unknown at a block that a jump, a call or a return reaches.
- [x] **`G53` under `G91`:** `G91 G53 X10.` / `G90 G0 X5. Y5.`, Mirror X leaves `G53 X10.` with a note that calls it a machine position; it has to be `X-10.` (Rotate the same). Read the block as an incremental move, or refuse.
- [x] **Scale Feed Rates with whole-unit positions, feeds in steps and a fixed number of decimals** (Haas, setting 162 on and 77 off): `F1000001` at 95.5 % with 1 decimal becomes `F955001.0`. The decision whether a value may gain a point has to follow the reading of the feed, not of the positions.
- [ ] **`G91` with `G53`, `G153` or `SUPA` on Sinumerik** (`G91 G53 X10.`): Rotate and Mirror leave the block as before. No manual statement was found on what the control does with a distance there.
- [ ] **Scale Spindle Speed with a fixed number of decimals** can write `S956.0` (one decimal chosen): left unchanged.
- [x] **Scale Spindle Speeds and Scale Feed Rates on a selection with the tap below it:** the lines below were not read, so `S500 M3` alone became `S250` above a `G84`, and a feed that a `CYCLE840` below takes as its lead was scaled. The whole program is read now; the selection only limits the lines that change.
- [x] **The speed or the feed a tap runs at, on the whole program:** a tap that writes no `F`, a tap reached by a jump or in a subprogram above the speed, and a speed of another spindle in between. The word was scaled without a word; it is left as written and listed now (Scale Spindle Speeds, Scale Feed Rates, Address Arithmetic on `F`).
- [x] **Tap speeds and feeds, the second reading:** the active cycle and the master spindle are followed along the ways of the program, not in the order of the lines; `TAPSUB P3`, modal calls of an own subprogram, `REPEATB`, `CALL BLOCK`, `RET("…")`, two returns, computed jumps and calls and the older Klartext cycles 2, 17 and 18 are read. The third reading: the passes of a counted call (`M98 P100 L3`), `PROC NAME(…)`, the Klartext pattern cycles 220, 221 and 224, and a modal call that a subprogram switches on.
- [ ] **Fanuc `M19 S90` between the speed and the tap** (`S500 M3` / `M19 S90` / `G84 …`): `S90` counts as the tap's speed and is left, `S500` is scaled. No manual page was found that says what the `S` beside `M19` means on a Fanuc control. Sinumerik is right.
- [ ] **Check Program on Klartext cycle 18 without `M3`:** the control switches the spindle on itself for this cycle (340 135-17, p. 259), and "no spindle start between them" is reported at its call. The cycle became known as a tap with the second reading.
- [ ] **A tap in a program of another file** (`M98 P100`, `CALL PGM`, `TAPSUB` that is not in the file): if it writes no speed or feed of its own, it runs at the caller's, which is scaled. Only a cycle that is defined in the other file and called here gets a warning. The guide says to check it. The same for interrupt programs (`M96 P…`).
- [ ] **A modal tap that is still on when a subprogram comes back to a program of another file** (`G84 …`, `S400`, `M99` without `G80`, and the positions follow in the main program): `S400` is scaled without a word. A cycle that is only defined there (`CYCL DEF 207`, `G207`), `MCALL CYCLE84(…)` and a modal call (`MCALL TAPSUB`, `G66`, `MODIN`) are left. Leaving the `S` too costs about 5 % more values left without a tap in random programs. Found 2026-12-26 by a run.
- [ ] **A thread that writes no `F`** (Fanuc lathe, `G99 G1 X0. Z5. F1.5` / `G32 Z-10.`): Scale Feed Rates at 50 % scales the `F` without saying that a thread is cut with it, so the thread gets a wrong pitch. The same class as the taps, not a tap, so not fixed with them. Found 2026-12-26 by a run.
- [ ] **What a tap takes when it writes no `F`, not settled by a manual page we have:** Haas and Mazak `G74`, `G84`, `G84.2`, `G84.3`, Brother `G74`, `G84`, Okuma mill `G272` to `G284`, Okuma lathe `G77`, `G78`, `G178`, `G179`, `G184`, `G298`, Fanuc `G63`, `G84.2`, `G84.3`. The feed in force is left as written and the finding says that gEdit does not know. `page_settles` in `tap_words.rs` is the list to extend.
- [ ] **A second spindle with an `M` code of the machine builder** (Fanuc lathe and Mazak, `S500 M3` / `S1000 M203` / `G84`): the tap counts as running at the last `S`, `S1000`, and `S500` is scaled. gEdit does not know which spindle `M203` turns, and driven tools are started this way as a rule, so leaving both would keep the speed of the turning cut before it. With `P2` in the block both are left.
- [ ] **The note "This run saw only the selection, from line N, but the … lines above it were read"** is out of date: the lines below are read too. Many frozen answers hold its text, so it is a change of its own.
- [ ] **The other commands on a selection in a very long program:** more than 50,000 lines above or below the selection are not sent. The commands that need positions refuse or leave the blocks then, and say so. The two scale commands and Address Arithmetic get every line (`WHOLE_PROGRAM_COMMANDS` in `core/scripting/context.ts`); the others could too.
- [x] **Tool list: a tool with no move under it hands its speed to the next tool** (`T5 S500`, then `T6 S700` with a move): it was so in every dialect. What stands behind a tool call stays with that tool until an axis moves, a program is called or the tool is put away.
- [ ] **Tool list: a call is not seen as "something moved"** (found 2026-12-27 by the second reading; the rule of the line above). In `T5 M6` / `S500 M3` / `L100 P3` / `S600 M3` / `T6 M6` / `G1 X1` on Sinumerik the program `L100` may cut with T5, and `S600` is then written for T6, but the list gives T5 500 to 600 and T6 no speed. The same with `REPEAT`, `REPEATB`, `ISOCALL`, `G1 AP= RP=` and `POS[Z]=` (Sinumerik); `L SUB.nc`, `LL`, `#CALL`, `#MCALL`, `#EXEC`, `#RPT` and `G1 Z=P1` (Fagor); `L1,0`, `G79`, `M99` and `%SUB` (DIN/ISO); `CYCL CALL`, `M99`, `LP` and `CP` (Klartext); `G85` and `G87` with `NLAP` (Okuma); `G70 P… Q…` (Fanuc lathe); a `G200` or `M200` of the machine builder. It needs a tool that writes no axis word in the main program, and the next speed in front of the next tool call. `runs_a_program` in `tool_list.rs` is the list to extend.
- [ ] **`G66.1` on the Fanuc dialects and Mazak: the blocks behind it are arguments** (0i-F Plus operator's manual B-64694EN, p. 486; Mazak H740PB6043G, p. 284). In `G66.1 P9010` / `X20. S700 F800` / `G67` the tool list still shows S700 and F800, they count as in force, and Scale Spindle Speeds and Scale Feed Rates change them, without a word.
- [ ] **Klartext: a program or pattern name behind `CYCL DEF 12.1 PGM` and `SEL PATTERN`** is read as words (`CYCL DEF 12.1 PGM PART S500`, `SEL PATTERN PART S500`): the tool list shows 500 as a speed, and Scale Spindle Speeds at 50 % writes `S250` into the name. The names behind `FUNCTION FILE` are right.
- [ ] **Statistics and Time is slow with very many tools that cannot be read:** each has a row of its own, and every block walks all rows. 300,000 lines with 15,000 `G180 T…` take 10 s, as before; 300,000 such calls took 940 s. `row()` in `time_estimate.rs`.
- [ ] **(verify) Okuma lathe, a `T` beside `G75` or `G76`** (`G01 X40 G75 L2 T0101`) is read as a tool change. The manual shows the two codes as a chamfer and a rounding in a `G01` block and names no `T` there (OSP-P300 LG33-019-R22, p. 56-60), so this is our reading.
- [ ] **`null` in a profile and the file `schemas/profile.schema.json`:** gEdit takes `null` for every member a profile inherits; the schema allows it for `ignore`, `unsettled` and `next` of `toolCall` only, so another editor may underline it elsewhere.
- [x] **Edit Cycle, feed fields** (Haas, setting 162 on and 77 off): a typed `200` was written `F200`, which the control reads as 0.02 mm/min. A new feed now gets its point where the machine counts feeds in steps, and a point typed into a value written without one is kept (Fanuc IS-B in increments: `5.` over `Q4000` became `Q5`).
- [x] **Tool list: the angle of a numbered spindle beside `M19` is listed as a speed** (Sinumerik `M19 S2=45`, Fagor `M19.NEG S1=50`): the list leaves it out and says so, on both controls (Sinumerik 840C programming guide 2001, p. 81-82; CNC 8065 programming manual, p. 124 and 126). The speed in force was wrong too on Sinumerik (`M19 S1=45`), and with it Statistics and Time.
- [x] **Scale Spindle Speeds scaled the angle of a numbered spindle beside `M19`** (Sinumerik `M19 S1=45` became `S1=23` at 50 %): the word is left as written and named, as the plain `S` is. A spindle the block starts (`M2=3`) keeps its speed and is scaled. (Fagor has no Scale Spindle Speeds yet; the same rule holds there when it comes.)
- [ ] **Sinumerik: the angle beside `M19` written as an assignment, or beside a numbered `M19`, is still a speed.** `T1 D1` / `S1000 M3` / `G1 X1 F.1` / `M19 S=45` / `X2` / `M30`: the Tool List shows 45 to 1000, and Scale Spindle Speeds at 50 % writes `S=23` without a word. `S45 M1=19` does the same. The forms `M19 S45`, `S45 M19`, `M19 S1=45` and `S2=45 M19` are read as an angle. In v1.2.0 too.
- [ ] **(verify) `S2=` beside `M19` on a Sinumerik 840D sl:** its manual takes the angle of `M19` from the settings (NC Programming 2020, p. 118-119), so an `S2=900` there could be a speed. The Tool List names each such word it leaves out, and Scale Spindle Speeds each it leaves as written. The same holds for a plain `S` in front of or behind `M19`.
- [ ] **Edit Cycle on the Okuma machining centre:** an `FA` value added to a `G85` block was refused ("could not be written into the block"). A refusal, not a wrong value; not checked whether it is older than the decimal-point fix.

Checked and found right: `G65` and `G66` (refused), a motion code after a cycle code in one block, Sinumerik `TURN=3`, Klartext cycle 8 and Sinumerik `MIRROR` cancelled per axis.

- [x] **A selection below a code gEdit does not know**: all four commands warn at the first changed block and name the code and its line, when the program can come from the code to that block.
- [ ] **What the position commands still do not see on another way to a block** (a jump, a loop, a call; all found by runs, the lines above the block are judged): a `B` axis a Fanuc lathe profile does not have (`G0 B30.` at the end of a loop, Mirror is silent); a shift of the zero point (`G52 X5. Y5.` at the end of a loop, Mirror and Rotate do not warn); a Sinumerik lathe `MCALL CYCLE81(...)` at the end of a loop (Translate and Address Arithmetic change `X`; Mirror refuses).
- [ ] **Address Arithmetic on a whole program with a Klartext keyword gEdit does not know** (`FUNCTION PARAXMODE X Y W`): no warning. On a selection all four commands give one, on every way that leads there. The warning names `FUNCTION` only.
- [ ] **A selection of a part of a loop is refused with an untrue reason.** `G0 Z5.` / `WHILE[#1LT3]DO1` / `[G0 X20. Y5.` / `G1 Z-5. F100.` / `Y30.` / `G0 Z5.]` / `END1`: Translate in Z refuses (`selection-start`) because the next pass comes from `END1`, although it comes from the `Z5.` that moves with it. The same for Translate in X (`[G1 Y10.` / `X20.` / `Y0.` / `X0.]`) and Mirror (`position-unknown`). Before pull request #17 they were changed, and rightly. Selecting `WHILE` to `END1` works; the message should say that. It is most of the 1.3 % of random runs that were right before pull request #17 and are refused now.
- [ ] **Mirror and Rotate, a block reached under `G90` and under `G91`** are refused, although the same words are right for both where the shift of the centre is zero.
- [ ] **`G91 G28 B0.` after `G0 B30.`**: Translate still takes the table for turned, after `G0 B#1` it does not.
- [ ] **Cost of extreme programs on a selection:** 3,000 loops in 300,000 lines took 16 s before the other ways were read and 38 s after (second reading, 2026-12-27), 5,000 jumps among 20 codes in 15,000 lines 1.1 s and 18 s. With the limit of the walk set lower the same two shapes take 5.8 s and 6.4 s, and 0.3 s and 2.5 s, on a quiet machine. A real program does not reach this: 200 operations in 103,000 lines take 5.5 s and 6.7 s for six runs. A second reading of the whole branch (seconds a run, before and now): 59,500 lines of plain operations 0.5 and 2.4; 3,000 calls of a subprogram with 1,000 lines 0.3 and 5; 300,000 plain lines the same as before.
- [ ] **Address Arithmetic, a Sinumerik `MCALL` that `/` can skip** (`/N40 MCALL CYCLE81(...)` / `N50 X10 Y10`): the block behind it is left and listed, because the other way has no cycle there, where it was changed before. Both ways would take the same change. The program was made for a test.
- [ ] **A subprogram nothing in the file calls, above another one** (`O2` … `N10 M98 P3 L3` / `G91 G0 Z50.` / `M99` / `O3` / `G0 X3. Y7.` / `G0 X0. Y20.` / `[N20 G90 G0 Z5.]`): the second pass of `O3` comes from `G91`, but no way that begins at `O1` leads there, so Translate changes the block without a word. The warning for a program that nothing calls (`program-again`) is not given for it either, nor for one that ends in Sinumerik `RET` or Okuma `RTS`.
- [ ] **A block with both words that runs under `G90` and under `G91`**: `X0. Y0.` is a point on one way and no move on the other; the position commands judge the modes, not the values.
- [x] **Mirror and Rotate, a distance behind a position the text does not give** (`M98 P2`, or `G0 X#1 Y3.`, above `G91 G1 X5. Y7.`, that block selected): it was changed without a word, although the tool may stand beside the mirror line or the centre. It is still changed, with one warning at the first such block (`start-unwritten`); where the position is known, such a start is refused.
- [ ] **Translate, a subprogram whose first selected move leaves out a shifted axis** (`G90 G0 X0. Y0. Z50.` / `M98 P2` / `M30` / `O2` / `G0 X0. Y0.` / `G0 Z50.` / `M99`, the two moves selected, a shift in Z): it is changed without a word, although the first move runs at the height of the caller, which does not move. It is refused only where the lines above `O2` end with other modes than the call has. As before; found 2026-12-27.
- [ ] **A jump or a loop inside the selection that passes over its first moving block** (`IF[#1EQ1]GOTO9` / `G90 G0 X0. Y7.` / `N9 G91 G0 X5.`, all selected; a `WHILE` whose body does not run once): the block behind it starts at the unmoved point of the lines above, and Translate, Mirror and Rotate do not say so. As before; found 2026-12-27 by random programs. Refusing every loop that might not run once would refuse plain programs.
- [ ] **Translate and Address Arithmetic refuse a subprogram below another one that ends with a turned axis** (`O2` … `G0 B30.` / `M99` / `O3` …, blocks of `O3` selected), although `O3` is called with `B` at 0. As before.
- [ ] **A code inside a macro called by `G66`** (`G66 P9010`, and `O9010` in the same file holds `G91` or `G68`): the position commands do not see it at the blocks the macro runs behind.
- [ ] **`IF[...]THEN G69`** is believed: the position commands take the frame for ended, as before, although the block may not run it.
- [ ] **Rotate on a whole program, a move behind `IF[...]THEN`** (`IF[#1EQ1]THEN G0 X5. Y7.` / `G1 X5.`): the block is taken as one that always runs, so the block behind it is turned from Y7 only. In a selection it is judged as one that may not run. As before; found 2026-12-27 by random programs.
- [ ] **Translate in Z, a contour that goes on behind the selection:** `[G1 Z-5. F100.` / `X50.]` / `Y40.`: the lines behind stay at the shifted depth until a block writes Z. The warning `move-behind` covers the plane only (X and Y on a mill, Z and X on a lathe): with Z it would come on nearly every selection that ends with a retract. A warning only where the first move behind runs at feed could work.
- [ ] **Mirror, a selection whose first move does not write the mirrored axis, and the lines above do not say where the tool stands in it** (`G0 X#1 Y5.` / `[G0 Y20.` / `X3.]`, the same behind `M98 P100` and behind `G68` ... `G69`): the selection is changed to `G0 Y20.` / `X-3.` without a word, but the first move runs at the unmirrored X. Rotate refuses it (`position-unknown`), and behind a new zero point Mirror does too. Behind `G28 X0. Y0.` the tool stands at home, and the change is right. Every mill dialect; as in v1.2.0; found 2026-12-27.
- [ ] **Position commands, a selection behind a return of all axes** (`G28` or `G30 P2` without axis words, Haas and Mazak): Translate in Z adds no Z there, but in X and Y the word above still counts: `G28` / `[G90 G1 Y5.` shifted in X becomes `X6. Y5.`, although X stands at the reference point. Mirror and Rotate do the same. Whether the words without an axis move all axes needs a manual page per control. As in v1.2.0; found 2026-12-27 by random programs.
- [ ] **Translate, a selection behind a return that may be skipped** (`/G91 G28 Z0.` / `[G90 G0 X20.` / `G0 Z5.]`, in Z; `/G28 U0 W0` on a lathe): the first move stays without Z, which is right only where the `/` block runs. Left out, the tool goes on at the unshifted Z until `Z6.`. `/T2 M6` on a Brother is refused there. As in v1.2.0; found 2026-12-27 by random programs.
- [ ] **The warning `move-behind` does not see every move that takes its start from the end of the selection:** a plunge or a drilling cycle there (`[.. X10.]` / `G1 Z-5. F100.`), a Klartext arc behind its `CC` and a polar move behind `G111`, the first move behind `WHILE`, `IF .. GOTO`, `G52`, `G10 L2` or `G92`, and on a lathe Mirror in Z (`[G1 Z-20.]` / `X40.`). The change itself is right.
- [ ] **Rotate and Mirror, a selection inside a loop that changes the zero point below it** (`WHILE` / `[G1 Y9.]` / `G55` / `END1`): the second pass starts from an X of the other zero point, and nothing says so. In the whole program, and with the end of the loop in the selection, both commands refuse.
- [ ] **Rotate and Mirror, a way down that counts as a way up:** behind a tool change or another retract that gEdit does not follow (`G1 Z-20.` / `G30 P2` / `[G1 Z-5. F100.` / `X50.`), a move to a Z above the last one of the program is taken for a way up and is not named.
- [ ] **Rotate and Mirror, a feed move along Z that is refused without need:** a move up when the height in front of it is not known (behind a drilling cycle, a call or `G55`: `[G1 Z30. F5000.` / `G0 X60. Y9.`), and a move down in the air behind a tool change (`[T2 M6` / `G43 H2 Z50.` / `G1 Z10. F5000.` / `G0 X60. Y9.`). The same for a rapid move in front of a feed move in X or Y: behind a drilling cycle (`G80` / `[G0 Z50.` / `G1 X5. F100.`), or when a retract stands between the two.
- [ ] **Rotate and Mirror, moves down that are not seen as such:** `POS[Z]=-5` on a Sinumerik, `G37 Z-5.` on Haas, Mazak and Okuma.
- [ ] **Mirror, Klartext, a jump back over a new datum** (`LBL 5` / `L Y+9 F100` / `CYCL DEF 247 .. Q339=+2` / `FN 12: IF +Q1 LT +3 GOTO LBL 5`): nothing says that the second pass starts from an X of the other datum. Rotate refuses.
- [ ] **Sinumerik, `/` and `/1` are two skip levels** (`/` is `/0`, the first one; 840D sl NC programming 2019, p. 53), but gEdit takes them as one switch, as other controls do: `/1 ROT RPL=30` / `/ ROT` / `[G0 X20 Y3]` is changed by all four position commands, although the frame can still be on. Older than pull request #17. The other way round `/0 ROT RPL=30` / `/ ROT` is refused, although it is one level.
- [ ] **Position commands, a frame closed under crossed skip marks:** `/G68 X0. Y0. R30.` / `/2 G91` / `/2 G90` / `/G69` refuses everything below, in all four position commands, although all is closed on every way; it was changed before pull request #17. Safe, but a refusal without need.
- [ ] **Klartext, a label in front of the selection:** `L X+0 Y+0 Z+50` / `LBL 1` / `[L IX+20]` / `CALL LBL 1 REP 5`: Rotate refuses, and Mirror says that `LBL 1` leaves the position open, which is not so. Before pull request #17 both were changed, and the same loop on Fanuc is right.
- [ ] **Fanuc lathe, `G10 P1 X0.1 Z0.05` is a tool wear offset** (`P0` alone shifts the coordinate system; 0i-F operator's manual for lathes, B-64604EN-1, p. 165), but Mirror warns below it that the coordinate system is shifted. The text it writes is right.
- [ ] **The two scale commands below a code gEdit does not know:** a selection below it is scaled without a word, where the whole program gets the note at the block of the code.
- [ ] **A jump back from more than 50,000 lines below a selection** is not seen by Translate, Mirror and Rotate, because these lines are not sent and nothing says so. They could get every line (`WHOLE_PROGRAM_COMMANDS`).
- [ ] **A Sinumerik jump to a main block** (`GOTOB :20`) is not followed by the ways of the program; the position commands say that the target is not known and refuse a selection it could reach.
- [ ] **A `B` axis on a Fanuc lathe:** the profile has no `B`, so Translate moves the blocks below `G0 B30.` and only lists the word as left; Mirror refuses. A mill refuses both.
- [ ] **Translate, a selection in the other unit:** in a `G21` program with `G20` above the selected lines the shift counts in inches there, where a run over the whole program converts it from millimetres. The message does not name the unit.
- [ ] **What a program called from another file leaves on** (a frame, a mode, a turned axis): the position commands take it as unchanged behind the call.
- [ ] **Address Arithmetic changes the lead of a thread** (Fanuc lathe, found 2026-12-26 by a run): `F` times 0.5 turns `G99 G32 Z-10. F1.5` into `F0.75` without a word; `G34`, `G92` and a tap under `G63` the same. Mazak series T leaves them and says so.
- [x] **Translate below a `B` with a variable**: a rotary axis whose value is not a plain number is at an angle nobody knows, in every dialect, until it goes to a number again.
- [x] **Translate below a tilt at the end of a loop**: the next pass is judged with the axis turned, and the message names the line the program comes back from. Mirror and Rotate do so on a selection too.
- [x] **Address Arithmetic behind a jump over the end of a frame**: the block is left and listed with the line of the jump.
- [ ] **Mazak series T, a turret number in a variable** (`G109 L#1` / `G109 L#2`, found 2026-12-26 by a run): gEdit does not see the parts, so Scale Spindle Speeds changes a speed in the second part that can drive the tap of the first. The manual shows only a plain number behind `L` (H740PB0031E, p. 459).
- [ ] **Mazak, which spindle `M203` turns:** on a series T machine it is the milling spindle, on the Integrex e- and j-series the turning spindle ([the paper](docs/planning/syntax/mazak-integrex.md)). The program does not say which; this belongs to the entry on a second spindle above.

## Waiting on the owner or a control expert, after the tag

These stay marked in the app ("verify" on a machine fact, "review pending" on a template or a code entry) until someone with the control or the machine reads them. They have no date. See [part C of the finish plan](docs/planning/v1.2-finish.md#c-kept-marked-after-the-tag-no-longer-holds-the-tag).

- [ ] **The review pages** in [`docs/planning/reviews/`](docs/planning/reviews/README.md), the open boxes in each:
  - [templates](docs/planning/reviews/templates.md): 111
  - [code data](docs/planning/reviews/code-data.md): 325
  - [machine facts](docs/planning/reviews/machine-facts.md): 57
  - [manual checks](docs/planning/reviews/manual-checks.md): 103
  - [exit goldens](docs/planning/reviews/exit-goldens.md): 132
  - [the owner's public goldens](docs/planning/reviews/owner-public-goldens.md): 23
  - [the P4a flags](docs/planning/reviews/p4a-flags.md): 19
- [ ] **Machine facts per control**, as presets marked "verify", on the [machine facts page](docs/planning/reviews/machine-facts.md):
  - multi-channel (D64): Fanuc `M900`-`M999`, Okuma `G13`/`G14`, Sinumerik `WAITM`/`WAITMC`;
  - Fanuc lathes: G-code system A or B, number input and the two point-less feed parameters, the power-up modal state;
  - Okuma: the 1 mm unit system on each machine, the number of tool offsets;
  - Sinumerik: tool management, a turret `T` or `M6`, a spindle encoder (`CYCLE840` ENC);
  - Heidenhain: the control generation and NC software number, the form of cycle 19;
  - the facts of the fix round marked "verify" (the Fanuc `T12` short word, the lathe turret, the Fanuc `G86` restart direction, parameter 3405 bit 1, Klartext NC software 07/08, the German dwell text, the Sinumerik `G74` rapid).
- [ ] **Your private programs** are in the main checkout's `tests/real/` with a gitignored `manifest.json`. Add a machine to each manifest entry so the transforms and checks can be run over them (counts only).
- [ ] **More programs safe to publish** go to `tests/fixtures/nc/owner-public/<profileId>/`, after `node tests/gen/check-anonymized.mjs`.
- [ ] **The decisions of bug-fix round 1 you may veto**: the defaults are in [the record, section 2](docs/planning/archive/bugfix-round-1.md#2-owner-decisions-and-the-defaults-taken).
- [ ] **The Linux package name** (optional): the `.deb` is called `g-edit` (from the product name) and installs `/usr/bin/gedit-nc`. A change needs a decision on the product name, not on the code.
- [ ] **The manual checks that run a program on a machine** or in its simulation (P4a, P4b, P4d, P4e) in [the plan's section 10](docs/planning/phase-4-implementation.md#10-manual-checks-for-the-owner).

## Checks nobody has made on real systems (state unknown since 2026-10-28)

Open in the archived list; the release test in part B covers some of them only in part.

- [ ] Windows facts: whether `COM0` and `LPT0` are devices (`echo hi>COM0.txt`), whether the Store `python` alias returns 9009 and gives "Python was not found", one tab and one window per double-click.
- [ ] macOS: Dock then Quit and logout with an unsaved tab; Force Quit and restart (the backup history); a read-only file from a share; a Finder drop of files and folders.
- [ ] The ribbon scrollbar on a Mac with overlay scrollbars: the group names stay fully visible when the ribbon scrolls.
- [ ] Your machines in gEdit: set up each lathe and check one program with the machine and with "none" (F7, tool list, scale feed with a limit, renumber with `G71 P/Q`).
- [ ] Double-click and open requests with gEdit open and closed on Windows and Linux; a mapped or `subst` drive as a machine folder; the Linux file association.
- [ ] Edit Cycle on a drilling cycle in a real window: the form's preview and the one undo step.
- [ ] CI time limits (T002): set the job limits of `harness.yml` and `ci.yml` from the first hosted timings plus 30 %.
- [ ] A `cargo test` step for `harness.rs` in CI (its three scratch-path tests run only through `rustc --test`).

## Loose ends of 2026-12-05 and 2026-12-06

Left by the move of the built-in commands to Rust, the demo scripts, Backplot and the Insert panel.

- [ ] **Time the built-in commands on 300,000 lines.** Nobody has measured them since the port.
- [ ] **The demo scripts on Python 3.9**: they have not run there until CI does (every leg of the python job runs the demo-script tests, one of them on 3.9).
- [ ] **Retake the screenshots** in `docs/` on the release build (Insert panel, Backplot tab, the Dark Mode switch).
- [ ] **Split the user guide** into more pages; `docs/user/README.md` and `editing.md` have grown long.
- [ ] **A pressed state for the ribbon's toggle buttons** (Insert Panel, Dark Mode, the Backplot options).
- [ ] **Import preview, more than 50 refusals:** the row that stands for "and more" is shown as a refusal of "The whole file"; the message `configuration.preview.moreRefusals` exists and is not used.
- [ ] **Backplot** draws lines only. Arcs, a stock block and a simulation are not planned; see [the roadmap](docs/planning/roadmap.md#not-planned).

## Left by the control help round (2026-12-25)

- [ ] **Fanuc data lines (`G10 L52` … `G11`), what is left** (Renumber, Remove Block Numbers, the commands that change text and Compare are fixed): Go to Block and Block Range take a parameter number for a block number. The Program Map and the tool segments take a `T101` on a tool management line for a tool call, and the modal state behind the hover and the inspector keeps its `F`, `S` and `T` after the `G11` (both shown by a run on the lathe). Extents and Statistics count such lines as positions gEdit cannot read (shown by a run); Backplot uses the same reader (read in the code, not run). Translate, run on a selection that starts inside the data, would shift an `X`, `Y` or `Z` there (no Fanuc format has one). The rule to use is `src/lib/core/nc/dataEntry.ts`, in the crate `data_entry.rs`.
- [ ] **Okuma feed per revolution without `G95`:** the shipped `face-drill` (`G74`), `threading` (`G71`) and `lap-rough-finish` write none of their own.
- [ ] **Okuma `G178`/`G179`:** the words `LD` and `LK` are not in the entry, because the reader does not take `LD5` as the address `LD`.
- [ ] **Okuma cycle entries of before:** their hover parameters still allow 0 for `D`, `F`, `H` and `L`.
- [ ] **Fanuc `G8` and `G54.4`** cannot carry the "alone" flag yet: the check would report the code's own `P` word.
- [ ] **Fanuc lathe `rough-finish`:** the depth of cut still accepts 0.
- [ ] **Gaps per control:** [the control help coverage page](docs/planning/control-help-coverage.md).
- [ ] **Manuals that have arrived:** programming manuals for Citizen, Traub and WFL are in the knowledge base now; see the last section of [the coverage page](docs/planning/control-help-coverage.md#controls-in-the-knowledge-base-that-gedit-has-no-profile-for). (The OSP-P200M manual is used: the Okuma machining-centre dialect, roadmap R9, is done.)

## Left by the settings dialog and the Fanuc data line fixes (2026-12-25 and 26)

The settings dialog (steps 1 to 3 of [the design note](docs/planning/settings-ui.md)):

- [ ] **Look at the dialog in the app window.** All three steps were checked in a browser pane at 1440 × 900 and 820 × 560, not in the app, which draws with another web engine (fonts, select boxes and the sticky head of the machine form may differ).
- [ ] **Run the runtime scenario `m2-settings`** on GitHub (`gh workflow run harness.yml -f scenarios="m2-settings"`): it was changed for the new page order and the four group headings and has not run since. The last Harness run is of 2026-12-11.
- [ ] **Long pages that are left:** Appearance is 1.9 screens and the machine form's part "Motion and limits" 2.9 screens at 1440 × 900.
- [ ] **The list of machines or profiles beside the form** was left out on purpose (the form keeps the whole width). Say so if you want it after all.

The Fanuc data lines (`G10 L52` … `G11`); what still reads such a line as an ordinary block is the first item of the section above:

- [ ] **`L30` in the list of values** comes from the manual of a punch press control only; no manual of a milling or turning control that was read has it. With it in the list a `G10 L30` leaves the lines behind it alone, which is the safe side.
- [ ] **Haas, Mazak and Brother take the declaration from the Fanuc profile.** Whether these controls have the same data entry (`L52`, `L50`, `L75` to `L77`) was not looked up in their manuals.
- [ ] **A data entry without its `G11`** ends at a program marker in the crate (`data_entry.rs`) and also at a line the profile starts a program with in the app (`dataEntry.ts`). The same on Fanuc, where `O1234` is a marker (read in the code, no test compares the two).
- [ ] **Enter and templates look at most 5,000 lines up** for the opening `G10`; in a longer data entry a new line could still get a block number.
- [ ] **Compare shows a parameter number written with leading zeros as a difference** (`N01420` against `N1420`, and `R010` against `R10`), although the control reads them alike. It shows one difference too many and hides none.
- [ ] **CI has not run on the Compare fix** (`cb98506`): a push to `dev` starts none. The run on `2958349`, which holds the settings steps and the first data line fix, passed; the slow Compare tests ran neither here nor there on the fix.

## Found by the NC review of the calculator (2026-12-26), outside the calculator

Faults of gEdit that the review of the [calculator](docs/planning/calculator.md) met in code the calculator only reads. Each was confirmed by a probe. They are in v1.2.0. None is fixed: each changes code data or the modal state, so each needs its own change with the readers listed ([CODING_STANDARDS.md](CODING_STANDARDS.md)).

- [ ] **Heidenhain, the feed of an inch program is read ten times too large.** In `BEGIN PGM … INCH`, `F100` is shown as 100 inch/min; the control runs 10, because it counts `F` in tenths of an inch per minute there (TNC 640 Klartext 340590-05, p. 170; TNC 640 DIN/ISO, 2019, p. 124; iTNC 530 Klartext 606420-01, p. 162; TNC 620 734980-02, p. 152; TNC 426/430, p. 468). The code data and the syntax notes of Klartext say tenths; the number reading (`readingFor` in `src/lib/core/machines/numbers.ts`) and the unit of the word class (`src/lib/core/codes/wordValue.ts`) say inch/min. The note of the DIN/ISO dialect that the manuals disagree found no manual that does. Not checked: the Rust side (time estimate, program checks). The calculator refuses such a feed in both directions.
- [ ] **Sinumerik, `G70`/`G71` are taken as the unit of `F`.** `G70 G94` with `F500` reads as 500 inch/min. The control reads `F` in its basic system; only `G700`/`G710` switch the feed (840D sl/828D Grundlagen, 2013, p. 166 and 167, and the syntax note of Sinumerik). The cause is the entry of `G70` in the Sinumerik code data.
- [ ] **The modal state takes an `F` or `S` that is no feed or speed.** Klartext `L X+5 F800 M103 F20`: the feed becomes 20, but the `F` behind `M103` is a percentage (TNC 640 Klartext 340590-05, p. 375). `M19 S90` on Fanuc and similar controls: speed 90, which is a spindle position. (The arguments of a macro call, Fanuc `G65 P9010 S5 F3.` and Mazak `G136 S5`, are left out since the tool list fixes.) The inspector, Use State at Cursor of the calculator and every command that reads the state are affected.
- [ ] **Fagor 8065, an `F` that is no cutting feed becomes the feed in force.** Under `G95` the `F` in a hole position behind `G84` is a pitch, and the `F` of `G160` belongs to that cycle; both count as the feed in force, and Use State at Cursor fills them into a card as a feed per revolution. Reported by the third fix round of the calculator (2026-12-27) from its Fagor probe; not probed a second time. The calculator itself refuses a card feed in those blocks.
- [ ] **Unit labels of words that are no length.** Sinumerik `ROT Z45` and `AROT X30` are labelled mm, `SCALE X2` as 2 mm, Fanuc `G16` with `Y45.` as mm, in the inspector and on the calculator's tape. The numbers are right.

## Okuma machining centre, still open

Dialect `okuma-osp-mill` ([D7.1](docs/planning/more-dialects.md#d71-okuma-osp-machining-centre)); nothing was tried on a machine.

- [ ] **`G301`–`G349` have no code entries** (builder macros): `G15 H1` / `G0 X0 Y0` / `G301` / `X10`, Address Arithmetic X +5 changes the `X10`, with only the unknown-code row.
- [x] **`G15 H=VC1`** was read as a work coordinate system: `VC1=0` / `G15 H=VC1` / `G0 Z300`, a shift in Z moved a machine position. The system is now unknown until the next `G15` with a plain number, and the positions are left.
- [ ] **A program without `G15`** is read as work coordinates, although the control restores the last choice: `G0 X0 Y0 Z300` on a machine left in `H0`.
- [ ] **A length offset in machine coordinates:** `G15 H0` / `G56 H1 Z100`; the travel check compares the `Z` as written. The manual does not say how the offset acts there.
- [ ] **Cycles under `G18` or `G19` are refused:** `G18` / `G81 X10 Z10 Y-10 R2 F100`.
- [ ] **A `G71` with `X` or `Y` is refused:** `G71 X50` / `X5 Y5`.
- [x] **The summary of Translate, Rotate and Mirror** counted a block under `G15 H0` among the returns to the reference point: `G15 H0` / `G0 X100`. It now says "1 position in machine coordinates".
- [ ] **Statistics and Time does not time feed per revolution:** `S1000 M3` / `G95 G1 X10 F0.1`; the unit of the spindle speed is not set.
- [x] **Address Arithmetic on `F`** knew no stored feed: `G1 X10 F100`, F ×0.05 wrote `F5`. It now writes `F5.` and leaves a stored `F5` with a row. The inspector and the cycle form write a one-digit result with a point too.
- [ ] **`T1 M6 T2`** gets no report, although the control takes `T2` and ignores `T1`.
- [x] **Extents, hover and inspector:** Extents lists `G15 H0` / `G16 H0` positions as machine positions (`G16 H0 X0`); hover and inspector show a stored feed without a rate (`G1 X10 F5`); the inspector keeps the speed and shows `S90` after `G297` as a spindle position.
- [ ] **Extents under an unknown system:** `G15 H=VC1` / `G0 X10`; the row says "coordinate frame of G15".
- [ ] **Three places track the spindle position themselves** (Scale Spindle Speed twice, Tool list, through `word_marks::set_spindle_word`) beside the modal interpreter. One reading would be enough.

## Okuma OSP-P300S, still open

Tool words of a lathe with a tool changer, in `okuma-osp` ([the paper](docs/planning/syntax/okuma-p300s-additions.md#6-what-was-built)); written from the manuals, nothing was tried on a machine or with a real program.

- [ ] **`TL=` on a machine with 200 or more offsets:** without a machine `TL=012112` is read as tool 21, not tool 12. The program does not show which is meant. Should the tool list say once that it assumed two-digit offsets?
- [ ] **`TD=` alone in its block:** counted as a call, after three examples of the operation manual; another page of it says the control stops with an alarm.
- [ ] **`MTM=0 TD=03`:** not counted as a call. Is it a misprint for `TG=` in the manual?
- [x] **A tool word in one block with a cycle code** (`G180 TL=050607`, `G180 T0202`) was no call in any reader, and the feeds behind it went to the tool before. The list, the program map and the inspector now say that they cannot read the tool there, unless it is the tool in use (Okuma, Fanuc lathe, Mazak series T; `toolCall.unsettled` in the profile). The `T` of a machining block (`G183 Z-5. T0505`) stays a word of the cycle, and the list says so; that of Okuma `G73` and `G74` stays the offset.
- [ ] **Two words of the tool changer in one block** (`TL=050607 TDG=010012`): the first number counts, without a warning. No page shows such a block.
- [ ] **`G21 HP=6`:** is it allowed? The code file stops at 5.
- [ ] **`TD=010005M423` without a space:** the tool is read, the `M423` has no colour and no help.
- [ ] **`TD=0`:** feeds behind it, before the next call, stay with the tool before, as after a plain `T0000`.
- [ ] **Words without a help text:** `BT=`, `BA=`, `OF=`, `OS=`, `TDS=`, `TP=`.
- [ ] **Review of the 22 new and 3 changed entries** by someone who runs such a machine.

## Haas and Mazak, still open

Dialects `haas` and `mazak` ([D7.2](docs/planning/more-dialects.md#d72-haas-milling-and-mazak-eiaiso)); nothing was tried on a machine, and no program written by a CAM system for these controls was available. A `/` separates blocks.

- [x] **Arcs with a turn count** (Haas `L`, Mazak `P`): a full circle written with `I`, `J`, `K` is counted in positions, Extents, Time and Expand; any other arc with a count is "not resolved" or refused.
- [x] **A `G31` entry without words before a drilling cycle:** the cut is written with `G1`.
- [x] **A selection at a block reached by its number** (`M96`, `M97`, `M98 Q`, `M98 H`, `M99 P`): the position there is not known until written; Rotate, Mirror and the others refuse.
- [x] **False reports on a part behind `M30`:** Check Program runs a local subprogram with the spindle of its call.
- [x] **`M101 I1.`** (Haas): the times of `M101` and `M102` are left by Rotate and Mirror.
- [x] **The alone check knows a code's own words:** `G68.2 X10. …` alone in its block passes.
- [x] **Address Arithmetic on counts and numbers:** left as written and listed beside an axis or an arc centre; a count chosen on its own is still calculated (owner may change this). Mazak hole patterns are left whole.
- [x] **The note under `G43.4`** names the dialect's setting: F85 bit 2 = 0 on Mazak, none on Haas.
- [x] **Remove Comments** keeps the text of `G47`, `M95 (hh:mm)` and `M109 (…)`.
- [x] **Pockets and hole patterns in Extents:** X, Y and depth are "not resolved" (`G12`, `G13`, `G70`–`G72`, `G47`, `G150`; Mazak `G34.1`–`G37.1`), and the Backplot says it left the block out. gEdit does not compute the positions.
- [ ] **`G91` is read as modal** (Haas): `G0 X0. Y0. Z50.` / `G91 X10.` / `X20.`; with setting 29 on it holds for one block. Needs a variant of the machine settings and a "for one block" distance mode in both modal readers.
- [ ] **`L` on a straight move is not read** (Haas): `G91 G1 X10. L3` / `M30` counts one move.
- [ ] **Second feed `E`** (Mazak): `G98 G77 X5. Y5. R-22. Z-20. Q40. F100. E500. J1`, feeds 50 %: `E` left as written, with a note. `E` left out or 0 means 0.5 mm per turn, so scaling it needs its own data mark and the owner's decision.
- [ ] **Partial and `R` arcs with a count** (Mazak `P`, Haas `L`): "not resolved"; how the runs go is not readable in the manual text.
- [ ] **Spiral follow-up is refused only through the frame mark** (Mazak, optional): `X30. Y0. I-20. J0. P1` under `G2.1`; a pattern or cycle behind it with no `G0` or `G1` is left out too.
- [ ] **Mazak spirals are coloured as a straight feed move:** `G2.1 X30. Y0. I-20. J0. P1`.
- [ ] **A rotary position after a local call is unknown** (all Fanuc-family mills): `M98 H500` / `N500 G1 X10.` with a rotary axis; Rotate and Mirror refuse behind it until `A`, `B` or `C` is written.

## Brother, still open

Dialect `brother` ([D7.3](docs/planning/more-dialects.md#d73-brother-and-hurco-nc)); nothing was tried on a machine, and no program written by a CAM system for this control was available. A `/` separates blocks.

- [x] **Registration:** profile and code file, test lists, goldens, the dialect picker.
- [ ] **Before it lands:** the full gate on a pull request and your review of the code entries and templates.
- [x] **A feed in `L`** is named by Scale Feed, and `E` of the cycles is described as a feed again.
- [x] **Scale Feed with whole-unit positions and fixed decimals** adds no point to a feed counted in steps.
- [x] **A cycle straight after `G100`** is written out from the positions the change block writes.
- [x] **The next tool `L`** of `G100` is read by the tool list, the program map and the outline.
- [x] **`M410`, `M411`** take `Z` to its zero point.
- [x] **Two-wall cycles:** `I` and `J` are left and listed when `X` or `Y` is multiplied, and follow `Z`.
- [x] **`M19 R90.`** stays an angle when an axis is chosen with it.
- [x] **`G4 X`** is timed by Statistics and Time.
- [x] **`M98 P…` behind `M30`** is no error; the `K0` message names the `K0`; `G22` is no macro call.
- [x] **Extents:** `G87 … R-30.` counts `R`.
- [ ] **`M200`:** `G0 Z20.` / `M200` / a drilling cycle: Expand returns to Z20. No CNC-C00 page says where Z stands. A refusal mark is possible.
- [ ] **A cone by the third centre letter:** `G2 X20. Y0. Z-6. I5. J0. K2.` is three turns; Extents and Time count a half turn.
- [ ] **Extents:** `G81 … K0` / `G36 …` gives no depth and lists no later holes; `M98 P100 X99.` counts `X99.`, which the control ignores.
- [ ] **Check Program:** `M142` / `M303 S500` / `G100 T2` / `G1 X40.` warns about a spindle start; alarms not reported for `G10 L2`/`L20`/`L98`/`L99`, corner `C` and `R`, spiral and cone under scaling, mirroring or rotation, and `G17`–`G19` under `G68`.
- [ ] **Refused more than needed:** a negative `Q` in `G73`/`G83` (`G83 … Q-4.`); the reason given for `G120` is wrong.
- [ ] **Not expressible today:** one or three `M` codes in a block as a machine setting; the meaning of `R` in `G100`; the control generation; hiding the parent's template `tilted-plane` (its id now carries the mirror).

## Mazak series T, still open

On `dev` since 2026-12-26 (pull requests #12 and #13). Dialect `mazak-t` ([D7.7](docs/planning/more-dialects.md#d77-the-manuals-of-2026-12-26)), the Integrex IV with the Matrix control; nothing was tried on a machine or on a real program. Facts and pages: [the paper](docs/planning/syntax/mazak-integrex.md). A `/` separates blocks.

- [ ] **The M code list of the machine is missing.** The manual points to the machine's operating manual. gEdit has the 37 codes that the manual's samples use; the clamp codes of `C` disagree between two pages (code + 1 or + 2), so the unclamp codes of spindle 1 are not in.
- [ ] **Which spindle an `S` belongs to:** `S400 M3` / `S2000 M203` at 50 % scales both and does not say which is which. With a tap or a thread in the program every speed it could run at stays, also where the `M` code in the tapping block names the spindle (`G84 … M203`), and one thread in a two-turret file keeps every speed of the other part. A mark on `M3`, `M203` and `M303` would settle most of it; the time estimate has a first reading (`src/spindles.rs`).
- [ ] **(verify) A one-line `G71`** (`G71 P210 Q220 I0.2 K0.2 D0.5 F0.3`, manual p. 31): no page says what `I`, `K` and `D` do, so Mirror refuses the block.
- [ ] **(verify) `G123` and `G122.1`:** one page says that `G123` brings back the `X` reading before `G122` (p. 48), another that it ends `G122.1` (p. 50). gEdit keeps refusing until `G123.1`.
- [x] **A shift above a selection** (`G50 X Z`, `G52`, `G10`): Mirror and Rotate name it in a warning.
- [ ] **(verify) Start values:** the feed mode at power-on is parameter `F93`; gEdit assumes `G99`.
- [ ] **(verify) Second spindle:** how `Z`, `C` and `Y` run behind `M902`, and how `Y` runs for the Z mirror (*Counter spindle: not known* until the machine says so).
- [ ] **(verify) A turned `B`** without `G68.5`: where `X` and `Z` go is not stated; the commands refuse.
- [ ] **(verify) `F` of `G84.2`, `G88.2` under `G98`**, and what a tap takes that writes no `F`: left as written.
- [ ] **(verify) `Q` without a point in `G83`, `G87`:** one sample has `Q5000`.
- [ ] **(verify) `G43.4`, `G43.5`:** in the list, not described. No setting for the table coordinates is named, and `G93` together with them is reported as on a Fanuc.
- [x] **Tool list, the offset number of the upper turret** (`T001T002M6 D001`) was not in the column *Offsets*; it is there now, as written (`001`).
- [ ] **`G31` behind a thread** is coloured as a thread until the next motion code.
- [ ] **A program written wholly under `G53.5`** (one sample of the manual starts so): the commands refuse all of it. Moving it would need to know that no tool change and no second zero point stands inside.
- [ ] **Commands inside one turret's part:** everything below a `G109` is refused. A reading per part needs the zero point of each.
- [ ] **Positions of the hole patterns** `G234.1`, `G235`, `G236`, `G237.1`: named, not worked out.
- [x] **The `S` and `F` of a macro call on the Fanuc dialects:** the tool list booked the `S600` of `G65 P9010 S600` to the tool in use, and the time estimate went on with it. `G65`, `G66` and `G66.1` now carry the mark `ratesFor` in the Fanuc, Brother and Mazak code files (Haas and the Fanuc lathe take it from Fanuc), as do `G136`, `M998` and `M999` of Mazak: the list names the words below the table.
- [ ] **The `T` of a macro call:** in `G65 P9010 T5` the `T` is the variable #20 of the macro, but the tool list and the program map take it for a tool: a call on the Fanuc lathe, the prepared tool of a later `M6` on the mills (Fanuc, Haas, Brother, Mazak; found by a run). Mazak series T reads it right.
- [x] **A code gEdit does not know above a selection** gives a warning in Translate, Mirror, Rotate and Address Arithmetic.
- [x] **Tool list, "the feed of 1 block is in G94"** was said for a block under `G98` (every Fanuc lathe in system A, and Mazak series T). The line names the code that sets the feed there: `G98` in system A, `G94` in system B.
- [ ] **Series M, found on the way:** the dwell of the shipped `mazak` under `G95` is timed as seconds, where the manual lets a parameter make it spindle turns; `G95` and the turning codes of the e-series are not read.

## Heidenhain DIN/ISO, still open

Dialect `heidenhain-iso` ([D7.4](docs/planning/more-dialects.md#d74-heidenhain-diniso)), a first version with positions not read; nothing was tried on a control, and no real program of the format was available. A `/` separates blocks.

- [ ] **Before it lands:** the full gate on a pull request and your review of the code entries. The second reading is done and its findings are fixed or listed here.
- [ ] **Labels are not checked:** `L4,0` with no `G98 L4`, `G98 L4` set twice, a call of `L0`.
- [ ] **Jumps by `D09` to `D12`** are not followed or checked: `D09 P01 +Q1 P02 +0 P03 9` with no `G98 L9`.
- [ ] **Not settled by any manual; one look at a control or its programming station answers them:** the place of `/` (before or behind the number); whether capital and small letters differ in the names of files, tables and labels; whether `S1500,` or `S450.` is read; whether `L1` without a count is a call; whether `% NAME G71` may have the blank; whether `SQ10` without a blank is the square; whether `%:PGM:` takes a name without quotes.
- [ ] **Names without quotes** are kept as one text. In a kind of block gEdit does not know, a name between words that all read as words (`ABC S500`) is still taken for a speed.
- [x] **A program without its last block** is reported, also when it has an `M2` or `M30`.
- [ ] **Klartext: a program without `END PGM`** is not reported when it has an `M30`.
- [ ] **Words that are split:** `FUNCTION COUNT INC` (read as `I`, `N`, `C`), `RESET`, `ANGLE`, `REPEAT`, `TARGET`; the hover calls the distance `D5` of a free contour a square root.
- [ ] **Turning mode:** `FUNCTION MODE TURN`, `FUNCTION MODE MILL` and `FUNCTION TURNDATA` are not read; a cutting speed (`VC:100`), `SMAX` and the speeds in cycles (`Q427`) are neither scaled nor listed.
- [ ] **Inspector:** `G01` stays shown after `G79:G01 X+3`, the radius compensation after `G73`, and the feed of an inch program as inch/min (most manuals say tenths, the one of the TNC 426 does not; Klartext too).
- [ ] **A tool call while `M128` is on** is not reported by Check Program.
- [x] **Tool List:** the `S500` in the name of a file (`FUNCTION FILE COPY`, `MOVE`, `DELETE`) was counted as a speed, in Klartext too. Every reader takes what stands behind these words as text now. In DIN/ISO the list also leaves out the `S` and `F` of a block with text gEdit does not read (`OPEN FILE S500.H`) and names them.
- [ ] **The `S500` of a block gEdit does not know** is still the speed in force for the inspector and the time estimate (DIN/ISO `OPEN FILE S500.H`), and in Klartext (`OPEN FILE S500`) for the tool list too.
- [x] **Tool List, a speed by a parameter** (`T4 G17 SQ5`, `S#5`, `S=R5`) left the column empty without a word, on every dialect. It is named under the table as a parameter or a calculation.
- [ ] **Tool List, a feed by a parameter** (`FQ5`, `F#5`, `F=R5`) is still left out of the range without a word, on every dialect.
- [ ] **Edit Cycle** has no form for `G220`, `G221`, `G224`, `G120`, `G270`, `G247`, `G418`, `G800`; a comment line between two value lines hides the values below it (Klartext too).
- [ ] **Search by word:** `L4` does not find the call `L4,3`; `%NAME` and `P02 -10` cannot be searched as words.
- [ ] **Detection:** a line `%MPF100 G71` in a Sinumerik piece opens it as DIN/ISO; a short Fanuc piece without `O…` gets no warning under this dialect.
- [ ] **Decimals:** half of `S3000,5` is written `S1500,` (Klartext too).
- [ ] **Polar moves** (`G10` to `G16`) get no motion colour.
- [ ] **File associations:** `.i` (and `.h`) are not among the installer's file types.
- [ ] **`M` codes on an older control:** four are allowed; an iTNC 530 (and probably a TNC 426/430) takes two: `N10 M3 M8 M91 *` is not reported.
- [ ] **A cycle call after only probing or contour data** is not reported by Check Program.
- [ ] **Colouring** cannot tell `D10` of a free contour from the function, `*` as block end from multiplication; a long address in the middle of a letter run and the `#` in `G53 #5` are not coloured.
- [ ] **Templates:** none, until the file form of a cycle definition is known; Edit Cycle then also adds and removes parameters.
- [ ] **One real `.I` file** (your machine, post processor or a programming station).
- [ ] **How is a `G200` definition saved** in a file: one line, lines with `~`, or plain lines?
- [ ] **D7 line:** which of the rest of D7 are wanted, and whether a first release with every position command refusing is worth shipping.

## Fagor, still open

Dialect `fagor-8065` ([D7.7](docs/planning/more-dialects.md#d77-the-manuals-of-2026-12-26); [the syntax note](docs/planning/syntax/syntax-fagor.md)), milling, a first version with positions, feeds and speeds not read. Nothing was tried on a control, and no real program was available. A `/` separates blocks.

- [ ] **Before it lands** (the second reading by runs is done, 2026-12-26, and its findings are fixed): the full gate on a pull request and your review of the 344 code entries ([the list](docs/planning/reviews/code-data.md#fagor-cnc-80658070-milling-added-with-d77)).
- [ ] **Decided in the working session, for you to confirm:** the name "Fagor CNC 8065/8070, milling"; milling before turning; no file extension; Scale Spindle Speeds refuses. The 8060 is not named, because no manual proves it.
- [ ] **One real program** (your machine, a post-processor or a programming station), and the file extension it has.
- [ ] **The cycle manual of the 8065**, milling and turning. The words of `G81` to `G88`, `G160` to `G165` and `#PROBE` are from 8070 manuals; `G210` to `G212` have none.
- [ ] **A plain program cannot be told from Fanuc or Sinumerik.** Is a question wanted when a program has the cycle form with `Z` and `I` and no `R` (`G81 Z2 I-10`)?
- [ ] **Not settled by any manual; a look at a control answers them:** whether small letters are read and whether names differ by case; the order of execution inside one block; nested brackets in a comment and a comment behind a `#` statement; how conversational cycles are stored; whether a repeat target without a colon is taken (the 8065 manual says no, the 8070 examples show it); the longest name.
- [ ] **Second step:** Scale Spindle Speeds (an `S` behind `G72`, with `M19`, in `G160`, behind `G180` or `#PCALL` is no speed), then a lathe profile of its own (`G66`, `G68`, `G69`, `G81` to `G89` and `G160` to `G163` mean other things there).
- [ ] **`#ABORT` with its target above the main program:** Renumber refuses, because no manual says how the numbers of the two parts are told apart. To follow it, the two parts have to be numbered as one.
- [ ] **Later:** the waits between channels in separate files (`#MEET`, `#WAIT`, `#SIGNAL`); positions, only with real programs.
- [ ] **Stored texts** (`#DEF "NAME"="…"`), called programs and `#ROTATEMZ`: a tool change or an end in one is not seen by the Tool List and Check Program. A missing `%L` part is not reported.
- [ ] **Inspector:** a scale stays shown after `#SCALE [1]`; `S1=1500` does not change the speed shown; `G1 X=P1` has no motion colour. The spindle check is silent after `M3.S1`.
- [ ] **The refusal sentence** reads "… of Fagor CNC 8065/8070, milling programs yet", because it takes the name of the dialect as it is.

## Presets (D7.6), still open

On `dev` since 2026-12-26 (pull request #8; [D7.6](docs/planning/more-dialects.md#d76-presets-and-small-profiles)); nothing was tried on a machine, and no real program of these builders was available.

- [ ] **Citizen, Renumber:** on a machine set up by hand with the patterns of the guide, Renumber numbers the group lines (`N10 $1`, `N70 $2`), and then no group is found. The guide says it. A fix needs a way for a machine to say that its section lines take no number. (No Citizen preset: decided 2026-12-26.)
- [ ] **A real Citizen file and a real Traub file**, as they leave the machine or the post. A few lines with invented numbers are enough.
- [x] **The programming manual of the Fagor 8070.** The 8065 programming manual arrived on 2026-12-26; a first version of the dialect is on the branch `d7/fagor` (*Fagor, still open*).
- [ ] **DMG MORI:** the file names `1000.MPF` and `2000.MPF` come from training books. Are they what posts write?
- [ ] **WFL:** is a warning wanted for the diameter switch inside `TLCH1` and `TLCH4`, or is the paragraph in the guide enough?
- [ ] **Mixed Sinumerik programs, what only shows the program:** the tool list, the program map, hover and completion read the ISO part as Siemens code. The guide says what is wrong ([dialects.md](docs/user/dialects.md#sinumerik-in-iso-mode)).
- [ ] **A Sinumerik program that starts in ISO mode without a `G291`** and shows no mark of it above its first `G290` is read as Siemens code there: nothing in the text tells it from a Siemens program with a `G290`. A setting of the machine ("starts in ISO mode") would. The guide names the marks and says what is not recognised.
- [ ] **Compare and an ISO part:** with comments or block numbers ignored, two different programs can look equal (`(A ; B) Y5.` and `(A ; B) Y7.`). Review mode says so in a note; it does not read the comments of the ISO part.
- [ ] **On a Sinumerik with ISO mode:** in which language does the second program of a file start (gEdit takes the Siemens language), and does the control read `X1 0` as one number?

## Hurco, dropped

- The `hurco-isnc` code file is written (branch `d7/hurco-isnc`) and cannot be registered without six core changes; BNC, the standard format, is not covered. Dropped on 2026-12-26 with everything else that was waiting; the branch is kept ([D7.3](docs/planning/more-dialects.md#d73-brother-and-hurco-nc)).

## After v1.2.0

One milestone at a time, each when the owner says so: [part D of the finish plan](docs/planning/v1.2-finish.md#d-after-v120).

- D1 NC correctness, D2 speed, D3 code leftovers, then the rest of part D.
- D7 more dialects: [the plan](docs/planning/more-dialects.md) is started on the owner's word (2026-12-25). D7.1 (Okuma machining centre) is on `dev` (pull request #4, 2026-12-26); your review of its 436 code entries and 31 templates is open ([D7.1](docs/planning/more-dialects.md#d71-okuma-osp-machining-centre)). D7.2 (Haas and Mazak milling) is on `dev` (pull request #5, 2026-12-26); your review of its 274 code entries and 73 templates is open ([D7.2](docs/planning/more-dialects.md#d72-haas-milling-and-mazak-eiaiso)), and its open points are under *Haas and Mazak, still open*. D7.3: Brother is on `dev` (pull request #6, 2026-12-26; *Brother, still open*); Hurco is dropped (*Hurco, dropped*). D7.4: Heidenhain DIN/ISO, a first version, is on `dev` (pull request #7, 2026-12-26; *Heidenhain DIN/ISO, still open*). D7.5 (Philips MillPlus IT) and Hurco are dropped (2026-12-26). D7.7: the three papers from the five manuals of 2026-12-26 are written (Fagor 8065/8070, Mazak series T for the Integrex, Okuma OSP-P300S additions); the Fagor dialect, a first version, is on `dev` (pull request #16, 2026-12-27; *Fagor, still open*), the Okuma additions are on `dev`, and so is Mazak series T (pull requests #12 and #13, 2026-12-26; *Mazak series T, still open*) ([D7.7](docs/planning/more-dialects.md#d77-the-manuals-of-2026-12-26)). D7.6: channel presets and the Sinumerik ISO dialect are on `dev` (pull request #8, 2026-12-26; *Presets (D7.6), still open*).
- Not planned: [the roadmap](docs/planning/roadmap.md#not-planned). Native menus on Windows and Linux are in it.

## Wave Y — later (left over from Wave X)

The tracker, harness and code leftovers named in the archived list are in [part D](docs/planning/v1.2-finish.md#d-after-v120) (D1 to D3). The ones with no home there:

- [ ] Runtime scenarios skip the risky paths: the quit dialog's Save All is never clicked, no dropped symlink, no dropped folder (state unknown since 2026-10-28).
- [ ] Harness gaps: window-geometry restore is untested, `expectExit` only queues, `h.disk` cannot remove or list (state unknown since 2026-10-28).
- [ ] Timing-sensitive tests: the wall-clock tests over 100,000 lines and the typing budgets run as the `test:slow` project; the first runner check of their budgets has not been made (state unknown since 2026-10-28).
- [ ] Guard leftovers: the regex guard does not cover the sibling reads of `check()`, `resolveLines`, the pattern tester and the touch path of the channel store (state unknown since 2026-10-28).
