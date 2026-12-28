# Review: the code data filled in from the manuals

648 entries of the code databases have a row of their own here and carry `"review": "pending"`. The 617 entries of the Okuma machining-centre database carry it too and are listed [as a set](#okuma-machining-centre-added-with-d71), as are the 149 entries of the [Haas](#haas-milling-added-with-d72) file the 128 of the [Mazak](#mazak-eiaiso-milling-added-with-d72) file, the 276 of the [Brother](#brother-milling-added-with-d73) file, the 132 of the [Mazak series T](#mazak-eiaiso-g-code-series-t-added-with-d77) file and the 423 of the [Heidenhain DIN/ISO](#heidenhain-diniso-added-with-d74) file. Bug-fix round 1 filled most of them in from the manuals (the record is [bugfix-round-1.md](../archive/bugfix-round-1.md#manual-sources-of-the-data), section 6 lists the manuals and pages). The app does not show the mark; removing it is the sign-off.

How to work through it:

1. Hover the code in a program of the dialect (or read its entry in the code file named above each group) and read the label and the description against your control.
2. Where a row has an **Open question**, that is what the manuals left open; answer it from your machine. Tick the row when the entry is right; if it is wrong, write what is wrong beside it and do not tick.
3. The source column is what the round recorded. The record names the manual and the pages by topic, not per entry; where the page of one entry is not recorded, the row says so.
4. When a dialect is fully ticked, a later batch removes the marks.

The record in bugfix-round-1.md section 7 counts the entries differently (10 Okuma, 24 Sinumerik, 24 Klartext, "the Fanuc entries"); these are the counts in the data today, from the `review: pending` marks of the files (151 before the v1.2.0 NC fix round, 33 added there, 23 added by P4b, 79 added by the [control help round](#added-in-the-control-help-round), and 13 that no earlier count had a row for: the three system B turning passes that the system A file also carries, and ten Sinumerik drilling and tapping cycles; their rows are below; and 97 added or marked with the [fixes of the built-in reports](#changed-with-the-fixes-of-the-built-in-reports), 95 of them in one row; and 4 with the [older Klartext tapping cycles](#older-klartext-tapping-cycles)):

| Dialect | File | Entries |
|---|---|---|
| Fanuc mill | `fanuc.json` | 104 |
| Fanuc lathe (system A) | `fanuc-lathe.json` | 41 |
| Fanuc lathe, system B | `fanuc-lathe-b.json` | 15 |
| Heidenhain Klartext | `heidenhain.json` | 139 |
| Okuma | `okuma.json` | 141 (118 codes and 23 address words) |
| Sinumerik (turning and milling) | `sinumerik.json` | 208 |
| Okuma machining centre | `okuma-mill.json` | 617 |
| Haas milling | `haas.json` | 149 |
| Mazak EIA/ISO milling | `mazak.json` | 128 |
| Brother milling | `brother.json` | 276 |
| Heidenhain DIN/ISO | `heidenhain-iso.json` | 423 |
| Fagor CNC 8065/8070 milling | `fagor-8065.json` | 344 |
| Mazak EIA/ISO, series T | `mazak-t.json` | 132 |
| **Total** | | **2717** |

The 337 templates have their own page: [templates.md](templates.md).

## Added in the v1.2.0 NC fix round

33 entries are new to the review in the NC fix round of v1.2.0 (the fix round marked them `"review": "pending"` because it gave them lengths, tapers or a description). The 24 entries of this round that were already on the page are not repeated: their rows below carry a **Changed in v1.2.0** note. Three readings are open questions the round could not settle from the manuals: Klartext 240 `Q344`, the Sinumerik chamfer widths `_FS`, and the Okuma `G31`/`G33` taper `I` in force. A fourth is a question about the lathe single passes: does ending the cycle mode with `G00` or `G01` clear the pass's `X`, `Z` and `R`? gEdit keeps `R` and distrusts the end point, which is the cautious reading.

### Fanuc mill: added in v1.2.0 (1)

File `fanuc.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G10` | Data setting | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read that `L1` and `L10` to `L13` write a tool offset and `L2` and `L20` a work offset (the entry now says so), and the label and hover text. Translate, rotate and mirror let a tool-offset write pass and still refuse a work-offset write, a variable for `L`, and (on the lathe) a `G10` without `L`. |

### Fanuc lathe (system A): added in v1.2.0 (3)

File `fanuc-lathe.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G90` | Turning pass | Fanuc lathe system manual (B-63944GE-1/02) (section for this entry not recorded) | Read the taper `R` (a difference in radius, along X), that X, Z and R stay in force for the next pass blocks, and the label and hover text. **Open question:** whether a `G00` or `G01` clears X, Z and R of the pass (gEdit keeps R and distrusts the end point; the extents use this). |
| [ ] | `G92` | Threading pass as a cycle | Fanuc lathe system manual (B-63944GE-1/02) (section for this entry not recorded) | Read the taper `R` (along X), that X, Z and R stay in force, and the label and hover text. A taper thread is refused by the lathe Z mirror as a thread. **Open question:** the same as for `G90` (does `G00`/`G01` clear X, Z and R). |
| [ ] | `G94` | Facing pass | Fanuc lathe system manual (B-63944GE-1/02) (section for this entry not recorded) | Read the taper `R` (a difference along Z), that X, Z and R stay in force, and the label and hover text. **Open question:** the same as for `G90`. |

### Fanuc lathe, system B: added in v1.2.0 (3)

File `fanuc-lathe-b.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G77` | Turning pass | Fanuc lathe system manual (B-63944GE-1/02) (section for this entry not recorded) | As `G90` of system A: the taper `R` along X, X, Z and R in force, the label and hover text. **Open question:** does `G00`/`G01` clear X, Z and R. |
| [ ] | `G78` | Threading pass as a cycle | Fanuc lathe system manual (B-63944GE-1/02) (section for this entry not recorded) | As `G92` of system A. **Open question:** does `G00`/`G01` clear X, Z and R. |
| [ ] | `G79` | Facing pass | Fanuc lathe system manual (B-63944GE-1/02) (section for this entry not recorded) | As `G94` of system A: the taper `R` along Z. **Open question:** does `G00`/`G01` clear X, Z and R. |

### Heidenhain Klartext: added in v1.2.0 (14)

File `heidenhain.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `CR` | Arc by radius | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the radius `R` (marked as a length in the plane: refused under a multiply unless `R` is chosen), the sign rule, the label and hover text. |
| [ ] | `RND` | Corner rounding | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the radius `R` (a length in the plane), the label and hover text. |
| [ ] | `CHF` | Chamfer | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the number written behind `CHF` (the length of the chamfer, a length in the plane), the label and hover text. |
| [ ] | `APPR LT` | Approach on a tangential line | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the words `LEN`, `R` and `CCA` (lengths and an angle that keep their values under rotate and mirror), the label and hover text. **Changed 2026-12-28 (5h-06):** the feed of the way to the first point (892903-18 p.147-148). |
| [ ] | `APPR LN` | Approach on a perpendicular line | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the words `LEN`, `R` and `CCA` (lengths and an angle that keep their values under rotate and mirror), the label and hover text. **Changed 2026-12-28 (5h-06):** the feed of the way to the first point (892903-18 p.147-148). |
| [ ] | `APPR CT` | Approach on a tangential arc | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the words `LEN`, `R` and `CCA` (lengths and an angle that keep their values under rotate and mirror), the label and hover text. **Changed 2026-12-28 (5h-06):** the feed of the way to the first point (892903-18 p.147-148). |
| [ ] | `APPR LCT` | Approach on a line and a tangential arc | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the words `LEN`, `R` and `CCA` (lengths and an angle that keep their values under rotate and mirror), the label and hover text. |
| [ ] | `DEP LT` | Departure on a tangential line | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the words `LEN`, `R` and `CCA` (lengths and an angle that keep their values under rotate and mirror), the label and hover text. |
| [ ] | `DEP LN` | Departure on a perpendicular line | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the words `LEN`, `R` and `CCA` (lengths and an angle that keep their values under rotate and mirror), the label and hover text. |
| [ ] | `DEP CT` | Departure on a tangential arc | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the words `LEN`, `R` and `CCA` (lengths and an angle that keep their values under rotate and mirror), the label and hover text. |
| [ ] | `DEP LCT` | Departure on a line and a tangential arc | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the words `LEN`, `R` and `CCA` (lengths and an angle that keep their values under rotate and mirror), the label and hover text. |
| [ ] | `CYCL DEF 208` | Bore milling cycle | TNC 640 cycle programming manual (10/2017) (section for this cycle not recorded) | Read the parameter names and order, the diameter to mill `Q335` and the pre-drilled diameter `Q342` (lengths in the plane), the label and hover text. |
| [ ] | `CYCL DEF 240` | Centring cycle | TNC 640 cycle programming manual (10/2017) (section for this cycle not recorded) | **Open question:** that the centring diameter `Q344` counts as a size of the part whenever it is not 0 (gEdit refuses a multiply then; it matters only with `Q343` = 1, centring to a diameter). Read the parameter names, the label and hover text. |
| [ ] | `CYCL DEF 262` | Thread milling | TNC 640 cycle programming manual (10/2017) (section for this cycle not recorded) | Read the parameter names and order, the thread diameter `Q335` (a length in the plane), the label and hover text. |

### Okuma: added in v1.2.0 (5)

File `okuma.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G31` | Thread pass along Z | OSP-P200L/P20L programming manual (3rd ed., 2007) (section for this entry not recorded) | **Open question:** that the taper `I` stays in force for the next pass blocks, as the entry says (gEdit refuses a multiply of X while it is in force). Read the chamfer `L` and the label and hover text. **Changed 2026-12-28 (5h-03):** `F` must be above 0 (LG37-005-R4 p.235, alarm 2239); `L` may be 0 (p.236, alarm 2244) and is one lead when left out (LG33-019-R22 p.162). |
| [ ] | `G32` | Face thread pass | OSP-P200L/P20L programming manual (3rd ed., 2007) (section for this entry not recorded) | Read the taper `K` (along Z), the chamfer `L`, the label and hover text. **Changed 2026-12-28 (5h-03):** as `G31` (LG33-019-R22 p.164). |
| [ ] | `G33` | Thread pass along Z | OSP-P200L/P20L programming manual (3rd ed., 2007) (section for this entry not recorded) | **Open question:** that the taper `I` stays in force for the next pass blocks. Read the chamfer `L` and the label and hover text. **Changed 2026-12-28 (5h-03):** as `G31`. |
| [ ] | `G102` | Contour arc with the C axis, clockwise | OSP-P200L/P20L programming manual (3rd ed., 2007) (section for this entry not recorded) | Read the arc radius `L` (a length in the plane), that the arc is the one under 180 degrees, the label and hover text. **Changed 2026-12-28 (5h-03):** the radius `L` must be above 0, as in `G2`. |
| [ ] | `G103` | Contour arc with the C axis, counter-clockwise | OSP-P200L/P20L programming manual (3rd ed., 2007) (section for this entry not recorded) | As `G102`. **Changed 2026-12-28 (5h-03):** the radius `L` must be above 0, as in `G2`. |

### Sinumerik (turning and milling): added in v1.2.0 (7)

File `sinumerik.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `CHF` | Chamfer at the corner | Sinumerik 840D sl NC programming manual 06/2019 (page for this entry not recorded) | Read that `CHF=` is the length of the chamfer itself (a size in the plane), the label and hover text. |
| [ ] | `CHR` | Chamfer at the corner, by its leg | Sinumerik 840D sl NC programming manual 06/2019 (page for this entry not recorded) | Read that `CHR=` is the width along the move (a size in the plane), the label and hover text. |
| [ ] | `RND` | Rounding at the corner | Sinumerik 840D sl NC programming manual 06/2019 (page for this entry not recorded) | Read the radius (a size in the plane), the label and hover text. |
| [ ] | `RNDM` | Rounding at every corner | Sinumerik 840D sl NC programming manual 06/2019 (page for this entry not recorded) | Read that it rounds every following corner until `RNDM=0` (gEdit refuses a multiply for every moving block while it is not 0), the label and hover text. |
| [ ] | `CR` | Arc radius | Sinumerik 840D sl NC programming manual 06/2019 (page for this entry not recorded) | Read the sign rule (negative for the longer arc), that it is a size in the plane, the label and hover text. |
| [ ] | `FRC` | Feed of the chamfer or rounding | Sinumerik 840D sl NC programming manual 06/2019 (page for this entry not recorded) | Read that it is a feed and not a length (the transforms keep it), the label and hover text. |
| [ ] | `FRCM` | Feed of the chamfers and roundings | Sinumerik 840D sl NC programming manual 06/2019 (page for this entry not recorded) | Read that it holds until the next `FRCM=` and that 0 goes back to the path feed, the label and hover text. |

## Added in P4b (drilling cycles, time and limits)

The P4b milestone changed the data of 41 entries. **23 entries are new to the review** (they were not marked before; 15 got their cycle, dwell or return description, 1 got a feed for its own block, 7 turning cycles got their machine type) and **18 entries that were already on this page changed**; the rows of the 18 are in the last table of this section. The 23 new rows are counted in the totals above. The three readings that the manuals leave open are questions to answer from your machine: the restart direction after `G86`, parameter 3405 bit 1 and the German text of Klartext cycle 9 (all in [machine facts](machine-facts.md)).

Also in the data, with no review mark: the flag `call` on the codes that run another program or a section and come back (Klartext `CALL LBL`, `CALL PGM`; Sinumerik `CALL`, `PCALL`, `EXTCALL`; Okuma `CALL`, `MODIN`). Expand Drilling Cycles refuses such a block while a cycle is in force, and the time estimate leaves it out. `PCALL`, `EXTCALL` and `MODIN` were added with the flag on top of the codes first named for it.

Not in the data on purpose: Klartext `203` and `CYCLE83` with `VARI=0` have no expansion description (their moves are not plain ones); Klartext `201` with `Q208=0` is read as the plunging feed `Q206`.

### Fanuc mill: added in P4b (10)

File `fanuc.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G73` | Peck drilling cycle with chip break | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), drilling canned cycles (page not recorded) | Read the description of how the cycle moves (the plain-move description the expansion and the time estimate use: the rapid to the R point, the feed to the bottom, the way out), the parameter roles and the label and hover text against your control. **Open question:** the retract between pecks is a setting of the control (the form asks for it). |
| [ ] | `G81` | Drilling cycle | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), drilling canned cycles (page not recorded) | Read the description of how the cycle moves (the plain-move description the expansion and the time estimate use: the rapid to the R point, the feed to the bottom, the way out), the parameter roles and the label and hover text against your control. |
| [ ] | `G82` | Drilling cycle with dwell at the bottom | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), drilling canned cycles (page not recorded) | Read the description of how the cycle moves (the plain-move description the expansion and the time estimate use: the rapid to the R point, the feed to the bottom, the way out), the parameter roles and the label and hover text against your control. |
| [ ] | `G83` | Deep peck drilling cycle | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), drilling canned cycles (page not recorded) | Read the description of how the cycle moves (the plain-move description the expansion and the time estimate use: the rapid to the R point, the feed to the bottom, the way out), the parameter roles and the label and hover text against your control. **Open question:** the clearance above the last depth is a setting of the control (the form asks for it). |
| [ ] | `G85` | Boring cycle, feed out | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), drilling canned cycles (page not recorded) | Read the description of how the cycle moves (the plain-move description the expansion and the time estimate use: the rapid to the R point, the feed to the bottom, the way out), the parameter roles and the label and hover text against your control. |
| [ ] | `G86` | Boring cycle, spindle stop | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), drilling canned cycles (page not recorded) | Read the description of how the cycle moves (the plain-move description the expansion and the time estimate use: the rapid to the R point, the feed to the bottom, the way out), the parameter roles and the label and hover text against your control. **Open question:** after the spindle stop at the bottom, in which direction does your control restart the spindle? The expansion writes the direction in force before the cycle (see [machine facts](machine-facts.md)). |
| [ ] | `G89` | Boring cycle with dwell, feed out | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), drilling canned cycles (page not recorded) | Read the description of how the cycle moves (the plain-move description the expansion and the time estimate use: the rapid to the R point, the feed to the bottom, the way out), the parameter roles and the label and hover text against your control. |
| [ ] | `G98` | Cycle return to the initial level | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), drilling canned cycles (page not recorded) | Read what it sets in force (the return level of the cycle that follows) and the label and hover text. The expansion refuses a cycle when neither the program nor the machine says which of `G98` and `G99` is in force. |
| [ ] | `G99` | Cycle return to the retract plane | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), drilling canned cycles (page not recorded) | As `G98`: the cycle returns to the R point. |
| [ ] | `G4` | Dwell (Fanuc mill) | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), dwell (page not recorded) | Read that `X` is seconds and `P` is in the machine's least time increments (the dwell form the time estimate and the expansion use). **Open question:** parameter 3405 bit 1 makes a dwell revolutions under feed per revolution (see [machine facts](machine-facts.md)). |

### Heidenhain Klartext: added in P4b (4)

File `heidenhain.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `CYCL DEF 9` | Dwell time | TNC 640 Klartext programming manual (10/2017) (page not recorded) | Read that the two lines `9.0` and `9.1` stop the program for the seconds of `9.1`, where defined, and that nothing calls it. **Open question:** the German text of cycle 9 (see [machine facts](machine-facts.md)). |
| [ ] | `CYCL DEF 200` | Drilling | TNC 640 cycle programming manual (10/2017), drilling cycles (page not recorded) | Read the description of how the cycle moves (the plain-move description the expansion and the time estimate use: the rapid to the R point, the feed to the bottom, the way out), the parameter roles and the label and hover text against your control. |
| [ ] | `CYCL DEF 201` | Reaming | TNC 640 cycle programming manual (10/2017), drilling cycles (page not recorded) | Read the description of how the cycle moves (the plain-move description the expansion and the time estimate use: the rapid to the R point, the feed to the bottom, the way out), the parameter roles and the label and hover text against your control. **Changed in P4b:** a retract feed `Q208` of 0 now means the plunging feed `Q206` (the manual says so for `Q208`), and a `Q206` of 0 refuses the cycle. Klartext 203 is deliberately not described (its full retract runs at `Q208`). |
| [ ] | `CYCL CALL POS` | Cycle call at a position | TNC 640 cycle programming manual (10/2017), calling a cycle (page not recorded) | Read that the block moves to the position it names and runs the cycle that was defined last there. **Changed in P4b:** the `F` of this block is the feed of the move to that position **for this block only**; the next block runs at the feed that was in force before it (the flag `blockFeed`). Check on your control that an `F` written on a `CYCL CALL POS` does not stay in force for the blocks after it. |

### Sinumerik: added in P4b (9)

File `sinumerik.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G4` | Dwell (Sinumerik) | Sinumerik 840D sl NC programming manual 06/2019 (page not recorded) | Read that `F` is seconds and `S` is spindle revolutions (`S2=` another spindle), the block stands alone, and neither is a feed or a speed. |
| [ ] | `SPOS` | Spindle to an angle | Sinumerik 840D sl NC programming manual 06/2019 (page not recorded) | Read that the spindle stops at the angle and stays in position control until `M3`, `M4` or `M5`, and that `CYCLE86` makes its oriented stop with it. |
| [ ] | `CYCLE99` | Thread turning cycle | Sinumerik cycles programming manual 01/2008 (section for this cycle not recorded) | **New to the review:** the entry is marked as a turning cycle (`machineType: lathe`), so a milling machine's cycle list and the template filter leave it out. Tick if it is a turning cycle only. |
| [ ] | `CYCLE92` | Parting-off cycle | Sinumerik cycles programming manual 01/2008 (section for this cycle not recorded) | **New to the review:** the entry is marked as a turning cycle (`machineType: lathe`), so a milling machine's cycle list and the template filter leave it out. Tick if it is a turning cycle only. |
| [ ] | `CYCLE930` | Grooving cycle | Sinumerik cycles programming manual 01/2008 (section for this cycle not recorded) | **New to the review:** the entry is marked as a turning cycle (`machineType: lathe`), so a milling machine's cycle list and the template filter leave it out. Tick if it is a turning cycle only. |
| [ ] | `CYCLE940` | Undercut cycle | Sinumerik cycles programming manual 01/2008 (section for this cycle not recorded) | **New to the review:** the entry is marked as a turning cycle (`machineType: lathe`), so a milling machine's cycle list and the template filter leave it out. Tick if it is a turning cycle only. **Changed 2026-12-28 (5h-06):** the 22 arguments (840D sl NC programming, SW 4.94 (2020) p.1123-1126). The sides of `_LAGE` stand only in a small drawing: check them. |
| [ ] | `CYCLE951` | Stock removal cycle for a corner | Sinumerik cycles programming manual 01/2008 (section for this cycle not recorded) | **New to the review:** the entry is marked as a turning cycle (`machineType: lathe`), so a milling machine's cycle list and the template filter leave it out. Tick if it is a turning cycle only. **Changed 2026-12-28 (5h-06):** `_NR`, `_DMODE`, `_AMODE` added (19 arguments), texts of the points, `_LAGE` and `_VARI` (840D sl NC programming, SW 4.94 (2020) p.1126-1128; 840D sl/828D Arbeitsvorbereitung (2013) p.692-694). |
| [ ] | `CYCLE952` | Contour turning and grooving cycle | Sinumerik cycles programming manual 01/2008 (section for this cycle not recorded) | **New to the review:** the entry is marked as a turning cycle (`machineType: lathe`), so a milling machine's cycle list and the template filter leave it out. Tick if it is a turning cycle only. **Changed 2026-12-28 (5h-06):** the texts of `_VARI`, the depths, the blank and the modes, digit by digit (840D sl NC programming, SW 4.94 (2020) p.1129-1134). `_AMODE` ones 0: `_DX` and `_DZ`, for cuts parallel to the contour (p.1134). |
| [ ] | `CYCLE98` | Thread chain cycle | Sinumerik cycles programming manual 01/2008 (section for this cycle not recorded) | **New to the review:** the entry is marked as a turning cycle (`machineType: lathe`), so a milling machine's cycle list and the template filter leave it out. Tick if it is a turning cycle only. **Changed 2026-12-28 (5h-06):** the 31 arguments (840D sl NC programming, SW 4.94 (2020) p.1084-1088). A pitch unit of 0 is the measuring system in force (840D sl NC programming, SW 4.94 (2020) p.1087; 840D sl/828D Arbeitsvorbereitung (2013) p.704), not mm. |

### Changed in P4b, already on this page (18)

These rows are on the page already (under their dialect below). Read the change; tick again when it is right.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `CYCLE81` | (see its row under Sinumerik, Cycles) | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | **Changed in P4b:** Gained its expansion description (the roles of the parameters). Read the level and depth arguments (`RTP`, `RFP`, `SDIS`, `DP`, `DPR`: an absolute depth `DP`, or the depth from the reference plane `DPR`), the dwell and the defaults, an empty argument is refused (*value missing*). |
| [ ] | `CYCLE82` | (see its row under Sinumerik, Cycles) | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | **Changed in P4b:** Gained its expansion description (the roles of the parameters). Read the level and depth arguments (`RTP`, `RFP`, `SDIS`, `DP`, `DPR`: an absolute depth `DP`, or the depth from the reference plane `DPR`), the dwell and the defaults, an empty argument is refused (*value missing*). |
| [ ] | `CYCLE83` | (see its row under Sinumerik, Cycles) | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | **Changed in P4b:** Gained its expansion description (the roles of the parameters). Read the level and depth arguments (`RTP`, `RFP`, `SDIS`, `DP`, `DPR`: an absolute depth `DP`, or the depth from the reference plane `DPR`), the dwell and the defaults, an empty argument is refused (*value missing*). Only `VARI=1` is described; `VARI=0` (`_VRT=0` means 1 mm) is deliberately not, so it is refused. |
| [ ] | `CYCLE85` | (see its row under Sinumerik, Cycles) | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | **Changed in P4b:** Gained its expansion description (the roles of the parameters). Read the level and depth arguments (`RTP`, `RFP`, `SDIS`, `DP`, `DPR`: an absolute depth `DP`, or the depth from the reference plane `DPR`), the dwell and the defaults, an empty argument is refused (*value missing*). |
| [ ] | `CYCLE86` | (see its row under Sinumerik, Cycles) | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | **Changed in P4b:** Gained its expansion description (the roles of the parameters). Read the level and depth arguments (`RTP`, `RFP`, `SDIS`, `DP`, `DPR`: an absolute depth `DP`, or the depth from the reference plane `DPR`), the dwell and the defaults, an empty argument is refused (*value missing*). Read the oriented stop (`SPOS`) angle argument. |
| [ ] | `CYCLE89` | (see its row under Sinumerik, Cycles) | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | **Changed in P4b:** Gained its expansion description (the roles of the parameters). Read the level and depth arguments (`RTP`, `RFP`, `SDIS`, `DP`, `DPR`: an absolute depth `DP`, or the depth from the reference plane `DPR`), the dwell and the defaults, an empty argument is refused (*value missing*). |
| [ ] | `G71` | Fanuc lathe, system A, roughing cycles | Fanuc lathe system manual (B-63944GE-1/02), section 4.2, pp. 49-89 | **Changed in P4b:** `P` and `Q` are required in the second block (the block that runs the cycle), the first block `U R` does not need them. Hover on the first block says *Required P, Q* (a known side effect), and completion inserts the second-block form. |
| [ ] | `G72` | Fanuc lathe, system A, roughing cycles | Fanuc lathe system manual (B-63944GE-1/02), section 4.2, pp. 49-89 | **Changed in P4b:** `P` and `Q` are required in the second block (the block that runs the cycle), the first block `U R` does not need them. Hover on the first block says *Required P, Q* (a known side effect), and completion inserts the second-block form. |
| [ ] | `G73` | Fanuc lathe, system A, roughing cycles | Fanuc lathe system manual (B-63944GE-1/02), section 4.2, pp. 49-89 | **Changed in P4b:** `P` and `Q` are required in the second block (the block that runs the cycle), the first block `U R` does not need them. Hover on the first block says *Required P, Q* (a known side effect), and completion inserts the second-block form. |
| [ ] | `CYCLE61` | Face milling cycle | (see its row under Sinumerik, Cycles) | **Changed in P4b, taken back in v1.2.0** (owner, 2026-10-22): P4b marked it as a milling cycle (`machineType: mill`), which hid it from a turning program. It has no machine type again, so the cycle form offers it on the Sinumerik turning profile too (a lathe with driven tools runs it). Nothing to read beyond the old row. |
| [ ] | `POCKET3` | Rectangular pocket milling cycle | (see its row under Sinumerik, Cycles) | **Changed in P4b, taken back in v1.2.0** (owner, 2026-10-22): P4b marked it as a milling cycle (`machineType: mill`), which hid it from a turning program. It has no machine type again, so the cycle form offers it on the Sinumerik turning profile too (a lathe with driven tools runs it). Nothing to read beyond the old row. |
| [ ] | `POCKET4` | Circular pocket milling cycle | (see its row under Sinumerik, Cycles) | **Changed in P4b, taken back in v1.2.0** (owner, 2026-10-22): P4b marked it as a milling cycle (`machineType: mill`), which hid it from a turning program. It has no machine type again, so the cycle form offers it on the Sinumerik turning profile too (a lathe with driven tools runs it). Nothing to read beyond the old row. |
| [ ] | `SLOT1` | Slot milling cycle | (see its row under Sinumerik, Cycles) | **Changed in P4b, taken back in v1.2.0** (owner, 2026-10-22): P4b marked it as a milling cycle (`machineType: mill`), which hid it from a turning program. It has no machine type again, so the cycle form offers it on the Sinumerik turning profile too (a lathe with driven tools runs it). Nothing to read beyond the old row. |
| [ ] | `SLOT2` | Circular slot milling cycle | (see its row under Sinumerik, Cycles) | **Changed in P4b, taken back in v1.2.0** (owner, 2026-10-22): P4b marked it as a milling cycle (`machineType: mill`), which hid it from a turning program. It has no machine type again, so the cycle form offers it on the Sinumerik turning profile too (a lathe with driven tools runs it). Nothing to read beyond the old row. |
| [ ] | `CYCLE72` | Path milling cycle | (see its row under Sinumerik, Cycles) | **Changed in P4b, taken back in v1.2.0** (owner, 2026-10-22): P4b marked it as a milling cycle (`machineType: mill`), which hid it from a turning program. It has no machine type again, so the cycle form offers it on the Sinumerik turning profile too (a lathe with driven tools runs it). Nothing to read beyond the old row. |
| [ ] | `CYCLE93` | Grooving cycle | (see its row under Sinumerik, Cycles) | **Changed in P4b:** marked as a turning cycle (`machineType: lathe`). |
| [ ] | `CYCLE95` | Stock removal cycle | (see its row under Sinumerik, Cycles) | **Changed in P4b:** marked as a turning cycle (`machineType: lathe`). |
| [ ] | `CYCLE97` | Thread cutting cycle | (see its row under Sinumerik, Cycles) | **Changed in P4b:** marked as a turning cycle (`machineType: lathe`). |

### Changed in P4b fix batch 5, no review mark (2)

These two Sinumerik entries carry no `review` mark and are not in the counts above. They are here because the fix batch changed what they set in force: both are now rapid moves, so a block that carries one is not given a motion code back by a script (a block that moves on its own).

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [x] | `G74` | Reference point approach | Source not recorded on this page (set by the data, answered by the owner) | **Answered by the owner, 2026-10-22:** `G74` is a rapid move to the reference points of the axes written with it (the values say which axes). Nothing more to read. |
| [ ] | `G75` | Approach a fixed machine point | Source not recorded on this page (the manual fact is in the entry's description) | Read that the axes written with it move at rapid traverse, each on its own, to the fixed point `FP=` names, in machine coordinates, and that the values of the axis words are not positions. The manual states the rapid traverse. |

## Added in the control help round

79 entries have a new row here (2026-12-25): the 69 entries the round added to the code files, the four Okuma entries it corrected and marked for review for the first time (`G178`, `G179`, `G183`, `G190`), and six Fanuc system B cycle entries whose text changed and had no row (`G83` to `G89`). Four more entries that already had a row changed; they are in the last table of this section. The sources name the manual by document number and PDF page. All of it is review pending: nothing was tried on a control.

### Fanuc mill: added in the control help round (14)

File `fanuc.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G4.1` | Stop reading ahead | B-64694EN p.615-616 | The `P` values and the `I` word, which needs parameter 11279 bit 5. |
| [ ] | `G8` | Look-ahead contour control, older form | B-64694EN p.597-598 | That it holds one block ahead and is switched off with the same code; it must stand in a block of its own. **Changed 2026-12-28 (5h-04):** Check Program reports any other word beside it than its own `P` and `R`. |
| [ ] | `G11` | End of data entry | B-64694EN p.572-576 | Which `G10` forms open data entry on your control. |
| [ ] | `G22` | Protected area on | B-64694EN p.909-911 | The corner words as machine coordinates, and that the block stands alone. |
| [ ] | `G23` | Protected area off | B-64694EN p.910-911 | That it switches the protected area off. |
| [ ] | `G25` | Spindle speed check off | B-64694EN p.186-187, p.63 | That your mill has the spindle speed check. |
| [ ] | `G26` | Spindle speed check on | B-64694EN p.186-188, p.63 | The words and units, parameter 4900 bit 0, and which of `R` and `I` counts. |
| [ ] | `G28.2` | Return to the reference point, no in-position check | B-64694EN p.141-143, p.63 | That it behaves as `G28` without the in-position check. |
| [ ] | `G30.2` | Return to the 2nd, 3rd or 4th reference point, no in-position check | B-64694EN p.141-143, p.63 | As `G28.2`, for the second, third and fourth reference point. |
| [ ] | `G31` | Move until a signal comes | B-64694EN p.113-118 | That gEdit reads it as one feed move to the programmed position; `P90` allows one axis only. |
| [ ] | `G53.2` | Machine coordinates at feed | B-64694EN p.149-151; B-64484EN p.201-202, p.835-836 | That it takes `G0`/`G1` in machine coordinates for one block, and not under tool centre point control. |
| [ ] | `G54.4` | Workpiece set-up error compensation | B-64484EN p.374, p.380-383 | The `P` values, that it makes no move, and that it stands in a block of its own. **Changed 2026-12-28 (5h-04):** Check Program reports any other word beside it than its own `P` (B-64484EN p.380, B-64694EN p.1626: alarm PS0437; Mazak H740PB6043G p.512: alarm 1815). |
| [ ] | `M96` | Interrupt macro on | B-64694EN p.513-516 | Whether your builder uses other M numbers (parameters 6033, 6034). |
| [ ] | `M97` | Interrupt macro off | B-64694EN p.513-516 | As `M96`. |

### Fanuc lathe (system A): added in the control help round (6)

File `fanuc-lathe.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G50.2` | Polygon turning off | B-64694EN p.622-624 | That the polygon turning option is there and `G250` is its other spelling. |
| [ ] | `G51.2` | Polygon turning on | B-64694EN p.622-624 | The words `P`, `Q` and `R`; `R` only with two spindles. |
| [ ] | `G83.5` | High-speed peck drilling on the face | B-64694EN-1 p.95, p.97-99; B-64484EN-1 p.92-95, p.104 | That your control has it (not checked on controls older than 30i and 0i-F) and the retract. |
| [ ] | `G83.6` | Peck drilling with full retract on the face | B-64694EN-1 p.95, p.97-99; B-64484EN-1 p.92-95, p.104 | As `G83.5`, with a full retract after each peck. |
| [ ] | `G87.5` | High-speed peck drilling on the side | B-64694EN-1 p.95, p.97-99; B-64484EN-1 p.92-95, p.104 | As `G83.5`, for drilling on the side. |
| [ ] | `G87.6` | Peck drilling with full retract on the side | B-64694EN-1 p.95, p.97-99; B-64484EN-1 p.92-95, p.104 | As `G83.6`, for drilling on the side. |

### Fanuc lathe, system B: added in the control help round (10)

File `fanuc-lathe-b.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G83.5` | High-speed peck drilling on the face | B-64694EN-1 p.95, p.97-99; B-64484EN-1 p.92-95, p.104 | That your control has it (not checked on controls older than 30i and 0i-F) and the retract. |
| [ ] | `G83.6` | Peck drilling with full retract on the face | B-64694EN-1 p.95, p.97-99; B-64484EN-1 p.92-95, p.104 | As `G83.5`, with a full retract after each peck. |
| [ ] | `G87.5` | High-speed peck drilling on the side | B-64694EN-1 p.95, p.97-99; B-64484EN-1 p.92-95, p.104 | As `G83.5`, for drilling on the side. |
| [ ] | `G87.6` | Peck drilling with full retract on the side | B-64694EN-1 p.95, p.97-99; B-64484EN-1 p.92-95, p.104 | As `G83.6`, for drilling on the side. |
| [ ] | `G83` | Drilling cycle on the face | B-64694EN-1 p.97 | **Changed in the control help round:** the label of `R`: a distance from the start level under `G91`; under `G90` it depends on the control and parameter 5102 bit 6, so a shift of the cycle is refused. Check what your control does. |
| [ ] | `G84` | Tapping cycle on the face | B-64694EN-1 p.97 | **Changed in the control help round:** the label of `R`: a distance from the start level under `G91`; under `G90` it depends on the control and parameter 5102 bit 6, so a shift of the cycle is refused. Check what your control does. |
| [ ] | `G85` | Boring cycle on the face | B-64694EN-1 p.97 | **Changed in the control help round:** the label of `R`: a distance from the start level under `G91`; under `G90` it depends on the control and parameter 5102 bit 6, so a shift of the cycle is refused. Check what your control does. |
| [ ] | `G87` | Drilling cycle on the side | B-64694EN-1 p.97 | **Changed in the control help round:** the label of `R`: a distance from the start level under `G91`; under `G90` it depends on the control and parameter 5102 bit 6, so a shift of the cycle is refused. Check what your control does. |
| [ ] | `G88` | Tapping cycle on the side | B-64694EN-1 p.97 | **Changed in the control help round:** the label of `R`: a distance from the start level under `G91`; under `G90` it depends on the control and parameter 5102 bit 6, so a shift of the cycle is refused. Check what your control does. |
| [ ] | `G89` | Boring cycle on the side | B-64694EN-1 p.97 | **Changed in the control help round:** the label of `R`: a distance from the start level under `G91`; under `G90` it depends on the control and parameter 5102 bit 6, so a shift of the cycle is refused. Check what your control does. |

### Heidenhain Klartext: added in the control help round (11)

File `heidenhain.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `CYCL DEF 12` | Program call as a cycle | 892905-18 p.368 | The called program is not followed as a call by the scripts. |
| [ ] | `CYCL DEF 13` | Spindle orientation | 892905-18 p.369 | The angle and the label. |
| [ ] | `CYCL DEF 204` | Back boring cycle | 892905-18 p.102-105 | The `Q` parameters and their order, and the tool length measured to the lower edge of the bar. |
| [ ] | `CYCL DEF 241` | Single-lip deep-hole drilling cycle | 892905-18 p.117-120 | Which of `Q401`, `Q202`, `Q212`, `Q205` your control has. |
| [ ] | `CYCL DEF 263` | Thread milling with countersinking | 892905-18 p.152-155 | The parameters, and what `Q512=0` means (the manual does not say). |
| [ ] | `CYCL DEF 264` | Thread drilling and milling | 892905-18 p.156-159 | As cycle 263. |
| [ ] | `CYCL DEF 265` | Helical thread drilling and milling | 892905-18 p.160-163 | The parameters and their order. |
| [ ] | `CYCL DEF 267` | Outside thread milling | 892905-18 p.164-167 | As cycle 263, with `Q355`. |
| [ ] | `CYCL DEF 258` | Polygon stud | 892905-18 p.206-211 | The parameters; a negative `Q368` has a meaning of its own. |
| [ ] | `CYCL DEF 232` | Face milling, older cycle | 892905-18 p.399-403 | That `Q227` is above `Q386`, and that the start point is a position of its own. |
| [ ] | `CYCL DEF 225` | Engraving | 892905-18 p.393-398 | Which of `Q367` and `Q574` your control has. |

### Okuma: added in the control help round (22)

File `okuma.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G178` | Driven-tool synchronized tapping, forward | LG33-019-R22 p.233-238; LG33-013-R4 p.170-172 | **Changed in the control help round:** words `X Z C R I K F D J Q L` added and the description says how `F` is worked out. `D` as an angle is our reading. **Changed 2026-12-28 (5h-03):** `L` may be 0 or left out (p.238). **Changed 2026-12-28 (5h-02):** the words `LD` (one cut) and `LK` (back-off) are in the entry, written without an equals sign (p.237-238). `F` starts at 0.0001 now, as the smallest inch value (p.39). **Changed 2026-12-28 (5h-06):** the control turns the tool itself (`ownSpindle`, p.235-236). Check Program reads this mark on Okuma with item 5c-72. |
| [ ] | `G179` | Driven-tool synchronized tapping, reverse | LG33-019-R22 p.233-238; LG33-013-R4 p.170-172 | **Changed in the control help round:** as `G178`. **Changed 2026-12-28 (5h-03):** as `G178`. **Changed 2026-12-28 (5h-02):** as `G178`. **Changed 2026-12-28 (5h-06):** the control turns the tool itself (`ownSpindle`, p.237). Check Program reads this mark on Okuma with item 5c-72. |
| [ ] | `G183` | Driven-tool deep-hole drilling | LG33-019-R22 p.221-222, p.248-249 | **Changed in the control help round:** `L` is now the depth after which the drill comes right out, as a diameter value. Check it on the machine, also for a hole in the face. **Changed 2026-12-28 (5h-03):** `D` (alarm 2421), `L` (2420) and `F` (2419) must be above 0 (LG37-005-R4 p.293-294); `E` may be 0. `D` is not marked as required, although alarm 2421 comes without it: the blocks of the holes that follow have no `G183` and keep it (LG33-019-R22 p.282-285); **open question:** whether a second `G183` block may leave `D` out. `F` is not marked, see `G181`. **Changed 2026-12-28 (5h-06):** the control turns the tool itself (`ownSpindle`, p.222). Check Program reads this mark on Okuma with item 5c-72. |
| [ ] | `G190` | Driven-tool keyway cutting on the face or the side | LG33-019-R22 p.215-216, p.230-232 | **Changed in the control help round:** the label now says on the face or the side. **Changed 2026-12-28 (5h-06):** the control turns the tool itself (`ownSpindle`, p.232). Check Program reads this mark on Okuma with item 5c-72. |
| [ ] | `G298` | Driven-tool tapping, left-hand | LG33-019-R22 p.209-210, p.245-247 | Its words and flags as `G184`; only with `G94`; whether a setting makes it synchronized. **Changed 2026-12-28 (5h-03):** `F` starts at 0.0001, the smallest inch value (p.39). **Changed 2026-12-28 (5h-06):** the control turns the tool itself (`ownSpindle`, p.247). Check Program reads this mark on Okuma with item 5c-72. |
| [ ] | `M20` | Tailstock barrier off | LG33-019-R22 p.77, p.525 | That your machine has the tailstock barrier. |
| [ ] | `M21` | Tailstock barrier on | LG33-019-R22 p.77, p.525 | As `M20`. |
| [ ] | `M57` | Wait for the spindle again | LG33-019-R22 p.78, p.526; LG32-164-R30 p.541-543 | That it waits for the spindle again after `M63`. |
| [ ] | `M58` | Chuck pressure low | LG33-019-R22 p.526 | That your chuck has two pressures. |
| [ ] | `M59` | Chuck pressure high | LG33-019-R22 p.526 | As `M58`. |
| [ ] | `M63` | Do not wait for the spindle | LG33-019-R22 p.78, p.526; LG32-164-R30 p.541-543 | Whether it holds for one block only or until `M57` (a machine setting). |
| [ ] | `M86` | Turret always indexes clockwise | LG33-019-R22 p.79, p.527 | The turret direction. |
| [ ] | `M87` | Turret direction free again | LG33-019-R22 p.79, p.527 | As `M86`. |
| [ ] | `M136` | Return to the cycle start point | LG33-019-R22 p.79, p.212-214, p.528; LG32-164-R30 p.403 | That it returns to the cycle start point. |
| [ ] | `M140` | Tapping without waiting for the driven-tool speed | LG33-019-R22 p.79, p.214 | That tapping does not wait for the driven-tool speed. |
| [ ] | `M141` | Do not clamp the C axis in this cycle | LG33-019-R22 p.79, p.83, p.214 | That the C axis is not clamped in the cycle. |
| [ ] | `M160` | Feed override active again | LG33-019-R22 p.80, p.528 | The override behaviour. |
| [ ] | `M161` | Feed override ignored | LG33-019-R22 p.80, p.528 | As `M160`. |
| [ ] | `M162` | Driven-tool speed override active again | LG33-019-R22 p.80, p.528 | The driven-tool speed override. |
| [ ] | `M163` | Driven-tool speed override ignored | LG33-019-R22 p.80, p.528 | As `M162`. |
| [ ] | `M164` | Feed hold and single block active again | LG33-019-R22 p.80, p.528 | Feed hold and single block. |
| [ ] | `M165` | Feed hold and single block ignored | LG33-019-R22 p.80, p.528 | As `M164`. |

### Okuma: limits of the cycle words, 2026-12-28 (15)

File `okuma.json`. The hover text and Edit Cycle took 0 for words the control refuses at 0 (roadmap 5h-03). These now start at 0.0001, the smallest unit of the inch setting; a program in increments writes whole numbers, so every value the control takes passes. Where 0 has a meaning the label says it. The same change to `G31` to `G33`, `G85`, `G86`, `G178`, `G179` and `G183` is noted in their own rows.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G34` | Variable-lead thread, lead growing | LG33-019-R22 p.166-167; LG37-005-R4 p.235 | `F` must be above 0 (alarm 2239). `E` may be 0: the lead stays the same. |
| [ ] | `G35` | Variable-lead thread, lead shrinking | LG33-019-R22 p.166-167; LG37-005-R4 p.235 | As `G34`. |
| [ ] | `G71` | Multi-pass thread cycle along Z | LG33-019-R22 p.175-176; LG37-005-R4 p.285-287 | `D` (alarm 2393), `H` (2395) and `F` (2394) must be above 0. `U` may be 0: no finishing pass (2401). `L` may be 0; left out it is one lead. `X`, `Z` (2403), `D`, `H` and `F` are marked as required: the control gives an alarm without them. |
| [ ] | `G72` | Multi-pass thread cycle on the face | LG33-019-R22 p.179-180; LG37-005-R4 p.285-287 | As `G71`, with `W` for `U`, for the required words too. |
| [ ] | `G73` | Grooving cycle, infeed along X | LG33-019-R22 p.199-200, p.203; LG37-005-R4 p.285-287 | `D` (alarm 2393), `F` and `DA` (2394) and `L` (2399) must be above 0. `L` left out: the tool does not pull right out. `DA` left out: a machine setting. `E` may be 0. `X`, `Z` (2403) and `D` are marked as required. `F` is not: check whether the feed in force before the block counts. |
| [ ] | `G74` | Face grooving or peck drilling | LG33-019-R22 p.202-203; LG37-005-R4 p.285-287 | As `G73`, for the required words too. |
| [ ] | `G77` | Tapping cycle, right-hand | LG33-019-R22 p.205-208; LG37-005-R4 p.235 | `F` must be above 0 (alarm 2239, the general one for a feed of 0). |
| [ ] | `G78` | Tapping cycle, left-hand | LG33-019-R22 p.205-208; LG37-005-R4 p.235 | As `G77`. |
| [ ] | `G84` | New depth and feed within LAP roughing | LG33-019-R22 p.304; LG37-005-R4 p.279-280 | `DA`, `DB`, `FA` and `FB` must be above 0 (p.304); alarm 2377 names `DA` and `DB` only. This entry was marked before and had no row here: read its change points `XA`, `ZA`, `XB`, `ZB` too. |
| [ ] | `G87` | LAP finishing | LG33-019-R22 p.306, p.310; LG37-005-R4 p.280 | `U` and `W` may be 0 or left out: no allowance (alarm 2380 refuses only a negative one). |
| [ ] | `G88` | LAP continuous threading | LG33-019-R22 p.306, p.311; LG37-005-R4 p.279-280 | `D` (alarm 2376) and `H` (2378) must be above 0 and are marked as required: the control gives the same alarms without them. `U` and `W` may be 0: no allowance. |
| [ ] | `G181` | Driven-tool drilling | LG33-019-R22 p.219; LG37-005-R4 p.293 | `F` must be above 0 (alarm 2419). `E` may be 0. **Open question:** alarm 2419 names a missing `F` too, but no page says whether a feed in force from an earlier block counts, so `F` is not marked as required. **Changed 2026-12-28 (5h-06):** the control turns the tool itself (`ownSpindle`, p.219). Check Program reads this mark on Okuma with item 5c-72. |
| [ ] | `G182` | Driven-tool boring | LG33-019-R22 p.220; LG37-005-R4 p.293 | As `G181`. **Changed 2026-12-28 (5h-06):** the control turns the tool itself (`ownSpindle`, p.220). Check Program reads this mark on Okuma with item 5c-72. |
| [ ] | `G184` | Driven-tool tapping | LG33-019-R22 p.222-223; LG37-005-R4 p.293 | As `G181`. **Changed 2026-12-28 (5h-06):** the control turns the tool itself (`ownSpindle`, p.223). Check Program reads this mark on Okuma with item 5c-72. |
| [ ] | `G189` | Driven-tool reaming | LG33-019-R22 p.229; LG37-005-R4 p.293 | As `G181`. **Changed 2026-12-28 (5h-06):** the control turns the tool itself (`ownSpindle`, p.229). Check Program reads this mark on Okuma with item 5c-72. |

### Fanuc lathe: limits of the cycle words, 2026-12-28 (2)

Files `fanuc-lathe.json` and `fanuc-lathe-b.json`. The hover text and Edit Cycle took 0 for words the control refuses at 0 (roadmap 5h-16). These now start at 0.000001, the smallest inch lead (B-63604EN-01 p.78, p.81). The limit is compared with the value as the machine reads it, so `Q500` in steps of 0.001 mm is 0.5, and one step of an inch program (0.0001, on IS-C 0.00001) passes. `G32` of system A and `G33` of system B are marked for review with this change; the other codes have rows of their own on this page, and the row here says what changed.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G32` (system A), `G33` (system B) | Threading pass | B-63604EN-01 p.77-78 | The lead `F` must be above 0; the table of the leads begins at 0.0001 mm. |
| [ ] | `G71` to `G76` | Roughing, pecking, grooving and threading cycles | B-64694EN p.1607, p.1609; B-63604EN-01 p.751; B-63834GE-01 p.771; B-64610EN p.288-290 | Must be above 0: the depth `U` of `G71` and `W` of `G72`, the passes `R` of `G73` (at least 1), the pecks `Q` of `G74` and `P` of `G75`, the thread height `P` and first cut `Q` of `G76` (alarm 062, PS0062), and every feed (PS0011). May be 0: the step between the grooves when there is only one groove, and the smallest cut `Q` of `G76`. |
| [ ] | `G90`, `G92`, `G94` (system A); `G77`, `G78`, `G79` | Single passes | B-64694EN p.1607; B-63604EN-01 p.77-78 | The feed or lead must be above 0. |
| [ ] | `G83` to `G85`, `G87` to `G89`, `G83.5`, `G83.6`, `G87.5`, `G87.6` | Drilling, tapping and boring | B-64694EN p.1607; B-64694EN-1 p.96-100; B-64610EN p.281-282 | The feed must be above 0. `K0` only stores the cycle, or drills once where bit 4 of parameter 5105 is 1. A peck `Q` left out: one go. **Open question:** no page says what `Q0` does, so it is still taken. |

### Fanuc: contour control, 2026-12-28 (2)

File `fanuc.json`; the lathe files and Haas take these entries over. Mazak has its own `G5` and no `G5.1`, Brother has neither. Check Program now reports a word beside them that is not theirs (roadmap 5h-18).

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G5` | AI contour control, on and off | B-64694EN p.597-598; B-64484EN p.652-653; B-63534EN-02 p.491, p.494, p.497, p.536-537 | That it stands in a block of its own. Its words: `P10000` and `P0`, the level `R` from 1 to 10, `F` for the acceleration, `P10001` to `P10999` with `L` for a stored high-speed cycle. `G5` without `P`, and `P1` to `P0`, are the remote buffer. |
| [ ] | `G5.1` | Contour control and smoothing modes | B-64694EN p.597-598; B-64484EN p.121-122, p.651; B-64604EN-2 p.33; B-63534EN-02 p.536-537; B-63324GE-03 p.710 | That it stands in a block of its own. Its words: `Q`, the level `R` from 1 to 10 (with `Q3` that of the smoothing), `F` with `Q1`, the axes with 0, and `P1` with `Q0` on the Series 15i. |

### Fanuc and Mazak mills: limits of the cycle words, 2026-12-28 (10)

Files `fanuc.json` and `mazak.json`. As on the lathe above, the hover text and Edit Cycle took 0 for words the control refuses at 0 (roadmap 5h-19); these now start at 0.000001 of the value the machine reads. `G32`, `G33`, `G34`, `G74`, `G76`, `G84`, `G84.2`, `G84.3`, `G87` and `G88` are marked for review with this change; the other codes have rows of their own on this page.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G34` | Thread cutting with a variable lead | B-64694EN p.108; B-63604EN-01 p.77-78, p.81; Mazak H749PB0026E p.114, p.132 | The lead `F` must be above 0; the leads begin at 0.0001 mm. The Fanuc lathes, Haas and Mazak milling take the entry over. |
| [ ] | `G32`, `G33` (mill) | Threading pass | B-64604EN-2 p.32-33; B-64694EN p.1607; Mazak H749PB0026E p.132 | The lead `F` must be above 0; the table begins at 0.01 mm and 0.0001 inch. On Mazak `G33` has a row of its own, and `E` must be above 0 too. The Fanuc lathes and Haas take the entries over where they have none of their own. |
| [ ] | `G73`, `G74`, `G76`, `G81` to `G89`, `G84.2`, `G84.3` | Drilling, tapping and boring | B-64694EN p.1607, p.1608 | The feed must be above 0 (PS0011), and the peck `Q` of `G73` and `G83` (PS0045). A dwell, a repeat count and the peck of a tap may be 0. **Open question:** no page says what `Q0` does in `G76` and `G87`, so it is still taken. |
| [ ] | `G71.1`, `G72.1`, `G73`, `G83` (Mazak) | Chamfer milling and peck drilling | H740PB6043G p.233-235, p.243; H749PB0026E p.256-258, p.266 | `Q` must be above 0 (alarms 809 and 861). |
| [ ] | `G6.1`, `G71.1` to `G89` (Mazak) | Every feed `F` | H749PB0026E p.128, p.132, p.527; H740PB0031E p.111-112, p.323, p.327 | The feed must be above 0: below the smallest feed the control gives alarm 816. The second feed `E` of `G79` and `G85` may be 0 (the first feed then holds), and the measuring feed of `G37` too (0 is 1 mm per minute). On series T `G1.1` and `G6.1` changed with it. |

### Fanuc mill: added on 2026-12-28 (31), with the entries that changed

File `fanuc.json` (roadmap 5h-06). The new codes were unknown before, so every command refused or reported a block with one of them; each was run through the commands before and after, and none of them became quieter. Haas, Mazak and Brother keep their own meaning of a code or do not list it. Entries of the grinding, gear and curve functions name options that most machines do not have. The last rows are changes of entries that were there; the total of this file also counts the ten entries that got their mark with the limits of the cycle words above.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G27` | Check of the reference point | B-64694EN p.141-145 | That the words are a position in the program's coordinates, reached at rapid, and that scaling and mirror are off before it. Under an offset the control checks the place with the offset added (p.145): Check Program says so for `Z` under a length offset and for `X`, `Y` under radius compensation. A control that puts the length offset on another axis by the plane is not covered. |
| [ ] | `G37` | Measure the tool length | B-64694EN-2 p.120-122 | One axis, absolute; the offset number `H` stands in a block before; the tool may stop short, and the stored offset changes. |
| [ ] | `G45`, `G46`, `G47`, `G48` | One move longer or shorter by the offset | B-64694EN-2 p.123-127 | That the tool does not end at the written position, and that every axis of the block is changed. **Open question:** whether the control refuses them under `G41`/`G42`; no page says it, so gEdit does not either. |
| [ ] | `G60` | Positioning from one side | B-64694EN p.71-73 | Parameter 5431 bit 0: for one block, or in force until another move code. The text says to write `G0` or `G1` again behind it. |
| [ ] | `G2.1`, `G3.1` | Arc with a rotary axis | B-64484EN-2 p.32-36 | The option, and that `F` is the feed along the longer axis. |
| [ ] | `G2.2`, `G3.2` | Involute curve | B-64484EN p.160-162, p.166-167 | The option, and that `I`, `J`, `K` point to the centre of the base circle. |
| [ ] | `G2.3`, `G3.3` | Groove of constant helix angle on a cone | B-64484EN p.115-118 | `I` and `J` are angles, `F` the feed at the start and `Q` at the end; Scale Feed Rates leaves both. |
| [ ] | `G2.4`, `G3.4` | Arc in space through two points | B-64484EN p.157-160 | Two blocks make one arc, and the first holds a point on the way. |
| [ ] | `G40.1`, `G41.1`, `G42.1` | Tool square to the path | B-64694EN p.381-385 | Which side is which: left when the workpiece lies to the right of the tool. |
| [ ] | `G72.1`, `G72.2` | Copy a subprogram turned or shifted | B-64694EN p.281-285 | `X`, `Y` are a centre and `I`, `J` a shift, no moves; `P` has to be there. Under `G18` the centre is `Z`, `X` and the shift `K`, `I` (p.281), which is how a lathe writes it. |
| [ ] | `G75`, `G77`, `G78`, `G79` | Grinding cycles | B-64694EN-2 p.100-111 | On grinding machines with the option only. They stay in force until `G0` to `G3` or `G33`. |
| [ ] | `G80.4`, `G81.4` | Electronic gear box | B-64694EN p.637-641 | `T` is the number of teeth, no tool. |
| [ ] | `G80.5`, `G81.5` | Electronic gear box for two axes | B-64694EN p.653-657 | The words name the axes that are coupled; they are no positions. |
| [ ] | `G81.1` | Continuous stroke | B-64694EN p.671-675 | The axis goes on moving until `G80`; `F` belongs to the stroke. |
| [ ] | `G160`, `G161` | Infeed on a signal | B-64694EN-2 p.97-100 | On grinding machines with the option only. |
| [ ] | `G10` | Tool offset words `R` and `Q` | B-64694EN-2 p.197-199; B-64484EN-2 p.262-264 | That a value is added under `G91` and replaces under `G90`. |
| [ ] | `G51` | Scaling | B-64694EN p.372-379; B-64700EN p.325 | `P`, `I`, `J` and `K` are whole numbers without a decimal point, and parameter 5400 says whether 1000 or 100000 is full size. |
| [ ] | `G74`, `G84` | Peck depth `Q` and distance back `,D` | B-64694EN-2 p.81-88 | `Q` was missing on `G74`, `,D` on both. Parameter 5200 bit 5 says how far the tap goes back. |
| [ ] | `G81`, `G87` | Drilling; back boring | B-64694EN p.637-641; B-64694EN-2 p.62-63; B-63614EN p.183-184 | `G81` with `T` and `L` can switch a gear box on. In `G87`, `Z` lies above `R`: the text of both manuals says so, the example of B-64694EN-2 p.63 does not. |
| [ ] | `G12.1`, `G43.5` | Polar interpolation; tool centre point by vector | B-64484EN-2 p.24-28; B-64694EN-2 p.27-29; B-64484EN p.783-784 | That the 0i-F Plus milling control has no `G12.1`, and that a machine with a turning table takes the direction only behind the block with `G43.5`. |
| [ ] | `G7.1` | Cylindrical interpolation | B-64694EN p.89-94; B-64484EN p.104 | That it stands alone in its block, and that the word of the rotary axis with 0 ends it: behind it the commands work again. 0 of another rotary axis ends nothing. |
| [ ] | `G49` | Length offset and tool centre point control off | B-64484EN p.790-791, p.800-801, p.825, p.2342-2344 | That behind `G43.4` the tool moves by its length in the block with `G49`, and that `Z` beside it is the height of the spindle nose; on a swivelling head the height of the centre of the head, unless parameter 19665 bit 5 shifts that point. |
| [ ] | `G0`, `G1`, `G33` | They end the curves and grinding cycles of their group | B-64694EN-2 p.27-29; B-64484EN-2 p.24-28 | Nothing else changed in these entries. **Added 2026-12-28 (5h-24):** `G2`, `G3` and `G34` end them too (30i-B, B-64484EN p.64-66), on Mazak milling only `G34` is new (H749PB0026E p.39, H740PB0031E p.34). On the lathe also `G32`, `G90`, `G92`, `G94` in system A and `G33`, `G77`, `G78`, `G79` in system B (B-64484EN-1 p.25-28, p.32). The table in B-64484EN p.68 reads as if `G32` to `G36` were in group 00; p.146 of the same book and the lathe volume say 01. |

### Fanuc lathe: added on 2026-12-28 (6), with the entries that changed

Files `fanuc-lathe.json` and `fanuc-lathe-b.json` (roadmap 5h-06). `G36`, `G37`, `G37.1` and `G37.2` were unknown before, so Translate, Mirror and Address Arithmetic refused a block with one of them; they still do, with a reason. `G7.1` and `G12.1` replace the entry of the mill. The other rows are changes of entries that were there. The milling codes `G2.1`, `G3.1`, `G45` to `G48`, `G160` and `G161` are removed on the lathe: neither list of lathe codes holds them (B-64694EN-1 p.27-30, B-64484EN p.68-71). The figure copy `G72.1` and `G72.2` stays, with the entry of the mill: the list for both kinds of machine has it for systems A, B and C (B-64484EN p.71), and so have the tables of the words with `P` in the lathe manuals (B-64484EN-1 p.417, B-64694EN-1 p.368); only their own G code lists leave it out. `G27`, `G60` and `G81.1` are on the lists but stay unknown here, because with the entry of the mill Mirror for the counter spindle would leave their positions without a note.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G36` | Tool measuring in X, or circular thread cutting | B-64694EN p.109-112; B-64694EN-1 p.233-237 | Which of the two meanings your control has (parameter 3405 bit 3). gEdit leaves such a block alone in both. |
| [ ] | `G37`, `G37.1`, `G37.2` | Tool measuring in Z, in X, in Z | B-64694EN-1 p.233-237; B-64694EN p.111 | That the offset number stands in an earlier `T`, and that the new value works from the next `T` on. |
| [ ] | `G7.1` | Cylindrical interpolation | B-64694EN p.89-94; B-64484EN p.112-114 | That it stands alone in its block, and that `G7.1 C0` ends it: behind it the commands work again, inside they refuse. A block without the word of the axis counts as a start. |
| [ ] | `G12.1` | Polar interpolation on | B-64694EN p.81-88; B-64484EN p.91-98 | That C is 0 at the code, and whether X is a radius or a diameter between the codes (parameter 5450). |
| [ ] | `G83` to `G85`, `G87` to `G89`, `G83.5`, `G83.6`, `G87.5`, `G87.6` | Hole position `C`, clamp code `M`, distance back `,D`, peck `Q` of the two taps | B-64694EN-1 p.93-104, p.116-117; B-64484EN-1 p.92-95, p.110-111 | The clamp code of your machine, that one written code holds until `G80` (p.95), and that `,D` is there (0i-F Plus only). Address Arithmetic now changes the positions of a block with these words in system A; before, it left the block with a note. **Open question:** the text says the clamp code stays until `G80`, the examples write it in every hole. |
| [ ] | `G85`, `G89` | Way out at twice the feed | B-64694EN-1 p.102-103 | At the same feed on a machine set to the Series 15 format. |
| [ ] | `G32` (system A), `G33` (system B) | Start angle `Q` | B-64694EN-1 p.31-36; B-64484EN-1 p.30-35 | Counted in 0.001°, no decimal point, in every pass again. |
| [ ] | `H` (address, system A) | C axis, as a step | B-64694EN-1 p.26 | That `H` is a step of the C axis in degrees. |

### Okuma: added on 2026-12-28 (17)

File `okuma.json`: the words of the deep synchronized tapping (roadmap 5h-02), the commands that draw the blank for the graphic (5h-07) and the words beside a tool call (5d-11). A row with "(word)" is an address, not a code.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `LD` (word) | Depth of one cut in deep tapping | LG33-019-R22 p.237-238, p.19 | With `G178` or `G179`: 0 or left out takes `L` as the depth of one cut. That it is written `LD5`, without an equals sign. |
| [ ] | `LK` (word) | Back-off in deep tapping | LG33-019-R22 p.237-238, p.19 | How far the tap backs off after each cut of `LD`. |
| [ ] | `DEF WORK` | Start of the blank for the graphic | LG32-110-R5 p.103; LG32-113-R5 p.259; LG32-163-R10 p.433 | `[M]` and `[S]`: which spindle the blank is in. That a machine that works with TD gives an alarm, and that the command has no function on one that works with TL (only the table on p.433 says so). |
| [ ] | `DEF WORKF` | Start of the blank for the graphic, seen from the front | LG32-110-R5 p.105; LG32-113-R5 p.259 | **Open question:** a machine with two spindles is printed with `DEF WORKP` for the front in one place and for the side in another, so that word has no entry. |
| [ ] | `PAINT` | Drawn piece of the blank, by its corners | LG32-110-R5 p.92-106; LG32-164-R8 p.131-148 | The number of corners (0, 3 or 4) and their places. The short form `PF` has no help text: it can be a variable. |
| [ ] | `PAINTI` | Drawn piece of the blank, by corners from a reference point | LG32-110-R5 p.92-106; LG32-164-R8 p.131-148 | As `PAINT`, counted from a reference point. The short form `PI` has no help text. |
| [ ] | `PAINTS`, `PS` | Rectangle of the blank | LG32-110-R5 p.92-106; LG32-164-R8 p.131-148; LG37-005-R4 p.257 | The corner words and the fill pattern. **Open question:** the manual gives `CL` the same meaning as `LC`, which cannot be right, so `PS CL` has no help text. |
| [ ] | `PAINTP`, `PP` | Rectangle or triangle of the blank, with an angle code | LG32-164-R8 p.138-140 | The angle codes 0, 1 and 2. |
| [ ] | `PAINTT`, `PT` | Tapered or rounded piece of the blank | LG32-164-R8 p.140, p.146 | The shapes `SS`, `LS`, `SD` and `LF`. |
| [ ] | `DRAW` | Show the blank in the graphic | LG32-164-R8 p.142; LG32-163-R10 p.433 | The entry was there without a mark; the text is new. That it has no function on a machine that works with TL (the table on p.433). |
| [ ] | `END` | End of a schedule program, or of the blank for the graphic | LG32-164-R8 p.142; LG37-005-R4 p.257 | The entry was there without a mark; the second meaning is new. |
| [ ] | `BA` (word) | Angle of the B axis | LG32-163-R10 p.23, p.25-26, p.46, p.56-59, p.432 | Beside a tool call it counts from the cutting position of `TP=` or `BT=`. Alone in a block it counts from the basic cutting position, whatever the last `BT=` was (p.57-58), and only the H1 turret takes that form (p.56). The angles the axis reaches are those of the machine. gEdit does not follow the angle. |
| [ ] | `BT` (word) | Cutting position of the turret, beside TL, TG, TS or TSG | LG32-163-R10 p.28, p.46, p.48, p.50-51, p.431 | 0 and 1. **Open question:** the table on p.431 gives an alarm on a machine that works with TD, p.46 and p.48 use it there with `TS=` and `TSG=`. |
| [ ] | `TP` (word) | Cutting position of the turret, beside T | LG32-163-R10 p.28, p.51-53, p.432 | **Open question:** whether a machine that works with TD takes it: p.432 gives an alarm, p.56-57 name it for both. |
| [ ] | `OF` (word) | Another offset number for the tool in use | LG32-163-R10 p.53, p.432 | That it is not allowed in one block with `T`, `TL=` or `OG=`. |
| [ ] | `OS` (word) | Edge of a grooving tool | LG32-163-R10 p.30, p.34, p.36-37, p.432; LG33-019-R22 p.200, p.203 | 1 is the offset as set, 2 adds the width of the insert. |
| [ ] | `TDS` (word) | Posture for the offset of the tool in use | LG32-163-R10 p.28, p.45 | 0 to 20; 0 cancels the offset. |

### Okuma: added or marked with the gaps of the control help (33)

File `okuma.json` (roadmap 5h-06). The new codes were unknown before. Each was run through the commands before and after: the frame codes make them refuse the positions up to the end of the frame, where some of them changed the positions with one line about the unknown code. Left out, because an entry would make a command pass what it reports today, and no mark says what the code does: `G62` (it only checks which mirror system the program is written for), `G22`, `G28`, `G29`, `G69`, `G70` (taper turning: only the figures show where the taper sits), `G79` (gear hobbing: a macro that also switches the hobbing mode on and off, which no mark says; its pages do not say whether its feed is per minute or per revolution, LG32-164-R30 p.262-267), `G304`, `G305`, `G310`, `G322`, `G460`, `G461`, `G475`, `G476`, and `G467` to `G469` and `G275` to `G287`, which only the list of 2014 names, and the machine macros `G172` to `G176` and `G205` to `G214`, which the manual only names (LG33-019-R22 p.523): a macro can leave a mode on, as `G171` does.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G11`, `G10` | Local shift and rotation on, off | LG32-164-R30 p.311-316; LG33-019-R22 p.260, p.520 | The words are absolute from the work zero, whatever `G90` or `G91` says. |
| [ ] | `COPY`, `COPYE` | Repeat the blocks between the two | LG32-164-R30 p.311-316; LG33-019-R22 p.260 | The words of `COPYE` move every further copy. A left-out `A` of `COPY` keeps the angle of a `G11` before it (p.313). New keywords of the dialect. |
| [ ] | `G127`, `G126` | Slant machining on, off | LG32-163-R10 p.208-213; LG33-019-R22 p.522; LG37-005-R4 p.309-310 | `B` turns the coordinates and moves no axis. |
| [ ] | `G303`, `G302` | 3D coordinate conversion on, one step back | LG32-164-R30 p.418-424; LG33-019-R22 p.524 | `G302` takes off the last of up to three steps, so gEdit leaves every position alone from the first of the two to the end of the program. |
| [ ] | `G149`, `G148` | B-axis mode on, off | LG32-163-R10 p.376-377; LG32-164-R8 p.494 | `B` has to stand at 0 degrees before `G148`. The positions between the two are left alone. |
| [ ] | `G158`, `G159`, `G160` | The tool offset turned with the B axis: on, on without the turret centre, off | LG32-163-R10 p.377-381; LG33-019-R22 p.521 | `G160` is the state after power-on. **Check the text of `G159`:** the page is short and the figure was not read. |
| [ ] | `G255`, `G254` | Tool centre point control on, off | LG32-164-R8 p.489-494 | Both blocks name all axes under `G90`, on the workpiece that turns with the C axis; the block of `G254` is left alone and named. |
| [ ] | `G105` | Mirrored X, named only | LG33-019-R22 p.521 | The positions behind it are left alone to the end of the program: nothing says what else may stand in the block of its end code `G104`, so that one has no entry. |
| [ ] | `G107`, `G108` | Synchronized tapping with the turning spindle | LG32-164-R30 p.401-408 | **Open question:** does the code stay on for the next block? The manual does not say. It counts as staying on, as before, so a position alone behind it is left alone; `G77` and `G78` count for one block. The words are new and stay marked not verified with this question. |
| [ ] | `G185`, `G186`, `G187`, `G188` | Driven-tool threads | LG33-019-R22 p.209, p.216-218, p.224-228; LG37-005-R4 p.293-296 | The words are new; `SA=` is at most 20. **Open question:** whether `I`, along X, is a radius or a diameter value; no page says it. **Changed 2026-12-28 (5h-06):** the control turns the tool itself (`ownSpindle`, p.224, p.225, p.226, p.228). Check Program reads this mark on Okuma with item 5c-72. |
| [ ] | `G191` | Driven-tool keyway cut along Y | LG61-094-R2 p.34, p.42-43; LG32-163-R10 p.197, p.206-207 | The manuals list an `R` and do not explain it; the entry says so. |
| [ ] | `G296`, `G297` | Driven-tool fine boring, back boring | LG33-019-R22 p.210, p.239-245, p.262; LG32-164-R30 p.707 | Which way the tip moves off the wall: a machine setting. |
| [ ] | `G82` | LAP shape on the face | LG32-162-R2 p.44; LG33-019-R22 p.364-369 | From the outside to the centre, first point at the finished Z. |
| [ ] | `G136`, `G180` | Diameter programming; end of the driven-tool cycle | LG32-163-R10 p.123-124; LG33-019-R22 p.209 | `G136` ends the Y mode of `G171`; `G180` stands alone in its block. |
| [ ] | `M211`, `M212`, `M213`, `M214` | How the keyway cycle cuts | LG33-019-R22 p.232; LG33-013-R4 p.168 | Without them: one way, depth `D` each time. |
| [ ] | `X` (word) | X axis, a diameter | LG61-094-R2 p.34-43 | A radius in the Y mode and under `G137`. |

Changed entries that were on this page: `G171` (it can leave the Y mode on, so the positions behind it are left alone up to `G136`; LG32-163-R10 p.123-124), the words `X` and `R` of the driven-tool holes, `D` and `L` of `G183` on the side (LG33-019-R22 p.249, p.254-257, p.283-284), the way out of `G182` and `G189` (p.220, p.229), the words of `G190` (p.215-218, p.230-233; LG32-113-R5 p.284 for its `E`), the end point of `G86` (p.368), `G97` before `G31` to `G33` (p.168) `Q` of all driven-tool cycles (0 or none is 1, up to 9999: LG33-019-R22 p.248, LG37-005-R4 p.293) and `M136` with `G107`.

### Okuma: marked entries that had no row (31)

File `okuma.json`: these entries carried the mark, and this page did not list them. They came with the lathe with a tool changer ([the paper](../syntax/okuma-p300s-additions.md)), with v1.2.0 and with the fixes after it. A row with "(word)" is an address, not a code.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G17` | Compensation plane XY, for driven-tool milling on the face | LG33-019-R22 p.134; LG32-163-R10 p.222 | That it stays in force until another plane code (it works only while the C axis is connected). |
| [ ] | `G18` | Compensation plane ZX, the turning plane | LG33-019-R22 p.134; LG32-163-R10 p.222 | That it is in force at power-on and after a reset, and that `M109` selects it again. |
| [ ] | `G19` | Compensation plane YZ, for driven-tool milling on the side | LG33-019-R22 p.520; LG32-163-R10 p.222 | As `G17`. |
| [ ] | `G24` | Move to the tool-change home position, axes one by one | LG33-019-R22 p.520; 6226-E (LE61-621-R1) p.43, p.54, p.58 | That it moves at rapid with no straight line, and `HP=` 1 to 6. |
| [ ] | `G25` | Move to the joint position, axes one by one | LG33-019-R22 p.520 | As `G24`, without `HP=`. The page is a list; it does not say more than the name. |
| [ ] | `G171` | Turret to the tool change or return position | 6226-E (LE61-621-R1) p.46, p.55; LG32-163-R10 p.432; LG33-019-R22 p.522 | A macro of the machine builder: what `ATP=` and `AHP=` do on your machine. **Changed 2026-12-28 (5h-06):** the Y mode it leaves on. |
| [ ] | `G224` | End the macro after every move | LG32-164-R30 p.161; LG32-110-R5 p.118 | That it ends `G161` to `G170`, as `MODOUT` ends `MODIN`. |
| [ ] | `G314` | Turret D | Not recorded; the G code list (LG33-019-R22 p.520-524) has `G313` for turret C and no `G314` | **Open question:** only a machine with four turrets has it. Read the label if you have one. |
| [ ] | `M6` | Tool change | 6226-E (LE61-621-R1) p.43 | A lathe with a tool changer; a turret needs no `M6`. |
| [ ] | `M100` | Wait for the other turret | LG33-019-R22 p.407; LG33-013-R4 p.272 | The waits are matched by counting, and it may not stand under nose radius compensation. |
| [ ] | `M228` | Put the prepared tool back | 6226-E (LE61-621-R1) p.44; LG32-163-R10 p.432 | The tool of `MT=` goes back to its pot. |
| [ ] | `M321` | Tool change macro | 6226-E (LE61-621-R1) p.43, p.54; LG32-163-R10 p.30, p.432 | Which of `M321` and `M421` your machine uses. |
| [ ] | `M421` | Tool change macro | 6226-E (LE61-621-R1) p.43, p.54; LG32-163-R10 p.30, p.432 | As `M321`. |
| [ ] | `M323` | Tool change with posture | 6226-E (LE61-621-R1) p.44, p.45; LG32-163-R10 p.30, p.432 | Which of `M323` and `M423` your machine uses. |
| [ ] | `M423` | Tool change with posture | 6226-E (LE61-621-R1) p.44, p.45; LG32-163-R10 p.30, p.432 | As `M323`. |
| [ ] | `M652` | Clear the main magazine marks | 6226-E (LE61-621-R1) p.37, p.45; LG33-019-R22 p.540 | Only with a sub magazine. |
| [ ] | `TLID` | Statement of tool life management | 6226-E (LE61-621-R1) p.48, p.54; LG32-164-R30 p.58, p.66 | That it stands in the first block or in the block before `M02`. |
| [ ] | `MT` (word) | Next tool, or turret number | 6226-E (LE61-621-R1) p.42-44; LG32-163-R10 p.432 | That it only prepares: the last two digits are the turret. |
| [ ] | `MTM` (word) | Tool to the main magazine | 6226-E (LE61-621-R1) p.42-44; LG32-163-R10 p.432 | That it changes no tool. |
| [ ] | `MTS` (word) | Tool to the sub magazine | 6226-E (LE61-621-R1) p.42-44; LG32-163-R10 p.432 | That it changes no tool. |
| [ ] | `MG` (word) | Pot of the main magazine | 6226-E (LE61-621-R1) p.42-44; LG32-163-R10 p.432 | That it only turns the magazine. |
| [ ] | `MGS` (word) | Pot of the sub magazine | 6226-E (LE61-621-R1) p.42-44; LG32-163-R10 p.432 | As `MG`. |
| [ ] | `TC` (word) | Turret to the tool change position | 6226-E (LE61-621-R1) p.43; LG32-163-R10 p.28, p.53, p.432 | That it changes no tool. |
| [ ] | `TL` (word) | Tool call with offset, by tool number | 6226-E (LE61-621-R1) p.44-50; LG32-163-R10 p.28, p.30, p.46-51, p.431; LG33-019-R22 p.75-76 | How the digits are split on your machine. |
| [ ] | `TD` (word) | Tool change and call, by tool number | 6226-E (LE61-621-R1) p.44-50; LG32-163-R10 p.28, p.30, p.46-51, p.431; LG33-019-R22 p.75-76 | Posture and tool; that `TD=0` puts the tool away. |
| [ ] | `TDG` (word) | Tool change and call, by tool group | 6226-E (LE61-621-R1) p.44-50; LG32-163-R10 p.28, p.30, p.46-51, p.431; LG33-019-R22 p.75-76 | As `TD`, by tool group. |
| [ ] | `TG` (word) | Tool call with offset, by tool group | 6226-E (LE61-621-R1) p.44-50; LG32-163-R10 p.28, p.30, p.46-51, p.431; LG33-019-R22 p.75-76 | As `TL`, by tool group. |
| [ ] | `TS` (word) | Turret to a mounted tool, by tool number | 6226-E (LE61-621-R1) p.44-50; LG32-163-R10 p.28, p.30, p.46-51, p.431; LG33-019-R22 p.75-76 | That it changes no tool. |
| [ ] | `TSG` (word) | Turret to a mounted tool, by tool group | 6226-E (LE61-621-R1) p.44-50; LG32-163-R10 p.28, p.30, p.46-51, p.431; LG33-019-R22 p.75-76 | As `TS`, by tool group. |
| [ ] | `OG` (word) | Offset group | LG32-163-R10 p.50, p.51, p.432 | 1, 2 or 3, beside `TG=`. |
| [ ] | `HP` (word) | Number of a machine position | 6226-E (LE61-621-R1) p.43, p.54-58; LG32-163-R10 p.432 | Which positions your machine has. |

### Sinumerik: added in the control help round (16)

File `sinumerik.json`.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `HOLES1` | Row of holes | 840D sl NC programming, SW 4.94 (2020) p.1031; 840D cycles manual LY4401.10092 (2004) p.95-97 | The arguments, and that it starts the modal cycle at positions that are not written. |
| [ ] | `HOLES2` | Circle of holes | 840D sl NC programming, SW 4.94 (2020) p.1031-1033; 840D cycles manual LY4401.10092 (2004) p.99-101 | As `HOLES1`; a step angle of 0 spreads evenly. |
| [ ] | `CYCLE801` | Grid of holes | 840D sl NC programming, SW 4.94 (2020) p.1101-1102; 840D cycles manual LY4401.10092 (2004) p.102 | The argument order; the older form has 7 arguments. |
| [ ] | `LONGHOLE` | Elongated hole cycle | 840D sl NC programming, SW 4.94 (2020) p.1043-1048; 840D cycles manual LY4401.10092 (2004) p.117-121 | The argument order; the older form puts the slots on a circle. |
| [ ] | `CYCLE70` | Thread milling cycle | 840D sl NC programming, SW 4.94 (2020) p.1055-1056 | The argument order (current controls only). **Changed 2026-12-28 (5h-06):** `_PITA` 0 is only called compatibility (840D sl NC programming, SW 4.94 (2020) p.1056; 840D sl/828D Arbeitsvorbereitung (2013) p.682), so the text no longer says mm for it. For `CYCLE84`, `CYCLE840` and `CYCLE99` the page does say mm (840D sl NC programming, SW 4.94 (2020) p.1075, p.1117, p.1091): unchanged. |
| [ ] | `CYCLE71` | Face milling cycle (older cycle) | 840D cycles manual LY4401.10092 (2004) p.158-163 | The argument order; current controls use `CYCLE61`. |
| [ ] | `CYCLE76` | Rectangular spigot milling cycle | 840D sl NC programming, SW 4.94 (2020) p.1059-1062; 840D cycles manual LY4401.10092 (2004) p.174 | The argument order and the tool-axis `_ZFS`. |
| [ ] | `CYCLE77` | Circular spigot milling cycle | 840D sl NC programming, SW 4.94 (2020) p.1062-1064; 840D cycles manual LY4401.10092 (2004) p.180-183 | The argument order and the positions. |
| [ ] | `CYCLE78` | Drilling and thread milling cycle | 840D sl NC programming, SW 4.94 (2020) p.1064-1066 | The argument order; `_FFA` decides the feed unit. |
| [ ] | `CYCLE79` | Polygon milling cycle | 840D sl NC programming, SW 4.94 (2020) p.1066-1068 | The argument order. |
| [ ] | `CYCLE90` | Thread milling cycle (older cycle) | 840D cycles manual LY4401.10092 (2004) p.110-115 | The argument order; current controls use `CYCLE70`. |
| [ ] | `CYCLE60` | Engraving cycle | 840D sl NC programming, SW 4.94 (2020) p.1045-1048; 840D sl/828D Arbeitsvorbereitung (2013) p.683-685; milling operating manual (2013) p.381-386; 840D cycles manual LY4401.10092 (2004) p.270-279 | Added 2026-12-28 (5h-32). 21 arguments; the 2004 cycle has the first 17 in the same order and at most 91 characters. The digits of `_VARI`; that `_WID` is the height of capital letters and that a radius in `_PA` counts from the centre of the circle for text on an arc (2004 manual p.274-275; the newer ones do not say it). |
| [ ] | `CYCLE63` | Contour pocket and contour spigot milling cycle | 840D sl NC programming, SW 4.94 (2020) p.1050-1053; 840D sl/828D Arbeitsvorbereitung (2013) p.689-691; milling operating manual (2013) p.402-404, p.407-413 | Added 2026-12-28 (5h-32). 26 arguments: in the 2020 manual the syntax line is a picture, so the order is from its table and from the syntax line of 2013. The digits of `_VARI`, `_DMODE` and `_AMODE`; the input form and the automatic program name (ten- and hundred-thousands of `_DMODE`) are not in the 2013 manual. `_PRG` counts as positions of its own, because the points stand in the contour and in the program the control writes. |
| [ ] | `CYCLE64` | Contour pocket predrilling cycle | 840D sl NC programming, SW 4.94 (2020) p.1053-1054; 840D sl/828D Arbeitsvorbereitung (2013) p.688-689; milling operating manual (2013) p.404-407 | Added 2026-12-28 (5h-32). 17 arguments; the table numbers `_DMODE` and `_AMODE` 25 and 26, a slip, they are the last two of the call. Predrilling (tens 1 of `_DMODE`) or centring (2). `_Z1` when drilling: the operating manual calls it the depth of the pocket, no page says whether the hole stops at the finishing allowance `_UZ`. |
| [ ] | `CYCLE899` | Open slot milling cycle | 840D sl NC programming, SW 4.94 (2020) p.1118-1120; 840D sl/828D Arbeitsvorbereitung (2013) p.677-679; milling operating manual (2013) p.367-374 | Added 2026-12-28 (5h-32). 22 arguments, `_AMODE` stands before `_UMODE`, `_FS` and `_ZFS` last. The tens and hundreds of `_AMODE` are mixed up on 840D sl NC programming, SW 4.94 (2020) p.1120; the entry follows the German SW 4.92 (2019) p.1133 and 840D sl/828D Arbeitsvorbereitung (2013) p.679. |
| [ ] | `CYCLE94` | Undercut cycle, forms E and F (older cycle) | 840D cycles manual LY4401.10092 (2004) p.295-297 | The four arguments; current controls use `CYCLE940`; marked as a turning cycle. |
| [ ] | `CYCLE96` | Thread undercut cycle (older cycle) | 840D cycles manual LY4401.10092 (2004) p.312-314 | As `CYCLE94`. |
| [ ] | `OFFN` | Contour allowance | 840D sl NC programming, SW 4.94 (2020) p.251, p.699-700, p.714 | Scripts do not scale it under a multiply; translate and mirror refuse the block. |
| [ ] | `G450` | Outside corners on an arc | 840D sl NC programming, SW 4.94 (2020) p.267-270 | That it is modal and in force for outside corners. |
| [ ] | `G451` | Outside corners to the intersection | 840D sl NC programming, SW 4.94 (2020) p.267-270 | As `G450`. |

### Changed in the control help round, already on this page (4)

These rows are on the page already (under their section above). Read the change; tick again when it is right.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G52` | Local coordinate system | B-64694EN p.164-165 | **Changed in the control help round:** the description now says it sets a local coordinate system inside every work offset (`G54` to `G59`). |
| [ ] | `CYCL DEF 262` | Thread milling cycle | 892905-18 p.146-151 | **Changed in the control help round:** the label of `Q355` (threads per offset step) and of `Q512` (approach feed). |
| [ ] | `CYCLE92` | Parting-off cycle | 840D sl NC programming, SW 4.94 (2020) p.1080-1082 | **Changed in the control help round:** `_DMODE` and `_AMODE` added (17 arguments). |
| [ ] | `CYCLE930` | Grooving cycle | 840D sl NC programming, SW 4.94 (2020) p.1121-1123 | **Changed in the control help round:** `_NR`, `_FALX`, `_FALZ`, `_DMODE` and `_AMODE` added (26 arguments). **Changed 2026-12-28 (5h-06):** the texts of the depth, `_VARI` and `_DN` (840D sl NC programming, SW 4.94 (2020) p.1121-1123). |

## Changed with the fixes of the built-in reports

Entries the fixes of 2026-12-25 added or changed, each from a manual. All of it is review pending: nothing was tried on a control.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G54` (Fanuc) | Work offset 1 | B-64694EN p.160; B-64604EN p.140-141 | `P` added: that `G54 P3` selects the additional offset 3, as `G54.1 P3` does. The manuals give it for the machining centre only. |
| [ ] | `M19` (Sinumerik) | Spindle orientation | Siemens 810/840 Programming Guide 401 p.123; 840C Programming Guide (2001) p.82 | `S` behind `M19` is read as the angle, so Scale Spindle Speeds leaves it as written. The older controls say this; the 840D sl NC programming manual (SW 4.92 p.124) has no `S` there. Check what your control does with `M19 S90`. |
| [ ] | `G505`–`G599` (95 entries) | Settable work offset 5 to 99 | Sinumerik 840D sl NC programming manual SW 4.92 (2019) p.148-149 | Read that `G505` to `G599` are the fifth to the ninety-ninth settable offset, after `G54` to `G57`, and the labels. |

## Older Klartext tapping cycles

Three entries of 2026-12-26, added because Scale Spindle Speeds and Scale Feed Rates did not know them as taps. All of it is review pending: nothing was tried on a control. The source is the TNC 426/430 Klartext programming manual 340 135-17 (German, 2001).

A fourth entry of the same day is the pattern cycle 224, which runs a tap defined before it as 220 and 221 do. Its source is the TNC 640 cycles manual NC-SW 34059x-10 (German, 2019).

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `CYCL DEF 2` | Tapping with a floating holder (older cycle) | 340 135-17 p.253 | That the feed is the `F` of sub-block 2.4 and is the speed times the pitch, so both are left as written. |
| [ ] | `CYCL DEF 17` | Rigid tapping (older cycle) | 340 135-17 p.256 | That the control works out the feed from the speed and the pitch in 17.3. |
| [ ] | `CYCL DEF 18` | Thread cutting with a controlled spindle | 340 135-17 p.259 | That it runs at the speed in force and needs no feed. |
| [ ] | `CYCL DEF 224` | Point pattern as a data matrix code | NC-SW 34059x-10 p.259-261 | That it runs the cycle defined last at every point by itself, and the start point `Q225`, `Q226`. |

## Fanuc mill

File `fanuc.json`, 104 entries (2 [that had no row](#fanuc-mill-marked-entries-that-had-no-row-2), 1 in [the section above](#changed-with-the-fixes-of-the-built-in-reports), 24 below, 14 in [the control help section](#added-in-the-control-help-round), 1 in [the v1.2.0 section](#added-in-the-v120-nc-fix-round), 10 in [the P4b section](#added-in-p4b-drilling-cycles-time-and-limits), and the others in the sections of 2026-12-28 above).

### Fanuc mill: Motion, reference positions and coordinate system (9)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G2` | Circular move, clockwise | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the radius `R` is marked as a length in the plane. Rotate, mirror and translate keep it; address arithmetic leaves a block with `R` as written under a multiply or divide unless `R` is chosen. Read the description of `R`. |
| [ ] | `G3` | Circular move, counter-clockwise | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the radius `R` is marked as a length in the plane (as for `G2`). |
| [ ] | `G5.4` | HRV3 or HRV4 servo control, on or off | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), section 4.14 (NURBS), pp. 118-122 | Read the label and hover text against your control. |
| [ ] | `G6.2` | NURBS interpolation | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), section 4.14 (NURBS), pp. 118-122 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G29` | Return from the reference point | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), sections 6.1 and 6.2 (reference position returns), pp. 159-166 | **Open question:** Whether G29 returns from a machine position (what the entry says). Read parameter names, order and units, what it sets in force, which words are axes, the label and hover text against your control. |
| [ ] | `G30.1` | Return to the floating reference point | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), sections 6.1 and 6.2 (reference position returns), pp. 159-166 | Read parameter names, order and units, what it sets in force, which words are axes, the label and hover text against your control. |
| [ ] | `G52` | Local coordinate system | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read how it shifts or frames the coordinates, which words are axes, the label and hover text against your control. |
| [ ] | `G53.1` | Turn the tool axis to the tilted plane | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read the label and hover text against your control. |
| [ ] | `G92.1` | Work coordinate system preset | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read how it shifts or frames the coordinates, which words are axes, the label and hover text against your control. |

### Fanuc mill: Compensation (G40-G49 family) (12)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G41` | Cutter radius compensation, left | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G42` | Cutter radius compensation, right | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G41.2` | Five-axis cutter radius compensation, left | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G41.3` | Five-axis cutter compensation on the leading edge | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G41.4` | Five-axis cutter radius compensation, left, older code for a machine with a turning table | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G41.5` | Five-axis cutter radius compensation, left, older code for a machine with a turning head and a turning table | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G41.6` | Five-axis cutter radius compensation, left, tool direction by I, J, K | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G42.2` | Five-axis cutter radius compensation, right | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G42.4` | Five-axis cutter radius compensation, right, older code for a machine with a turning table | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G42.5` | Five-axis cutter radius compensation, right, older code for a machine with a turning head and a turning table | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G42.6` | Five-axis cutter radius compensation, right, tool direction by I, J, K | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G43.1` | Tool length offset along the tool axis | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | **Open question:** That G43.1 stays off the lathe (it is not in the lathe sets). Read parameter names, order and units, what it sets in force, the label and hover text against your control. |

### Fanuc mill: Control flow (3)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `GOTO` | Jump to a block | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `DO` | Loop body start | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read the jump or branch behaviour, the label and hover text against your control. Also marked `verify` in the data. |
| [ ] | `END` | Loop body end | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read the jump or branch behaviour, the label and hover text against your control. Also marked `verify` in the data. |

### Fanuc mill: marked entries that had no row (2)

These entries carried the mark since v1.2.0 and had no row.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G65` | Macro call | page for this entry not recorded | That the words of the block are values for the macro, no positions, feed or speed, and that `L` repeats the call. |
| [ ] | `G66` | Modal macro call | B-64694EN p.483-484 | As `G65`, and that the macro runs again after every block with a move until `G67`. |

## Fanuc lathe (system A)

File `fanuc-lathe.json`, 41 entries (1 in [the section of the cycle words](#fanuc-lathe-limits-of-the-cycle-words-2026-12-28-2), 6 in [the section of 2026-12-28](#fanuc-lathe-added-on-2026-12-28-6-with-the-entries-that-changed), 25 below, 3 in [the v1.2.0 section](#added-in-the-v120-nc-fix-round), 6 in [the control help section](#added-in-the-control-help-round)).

### Fanuc lathe (system A): Compensation (G40-G49 family) (2)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G41` | Nose radius compensation, tool left | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read what it sets in force, the label and hover text against your control. |
| [ ] | `G42` | Nose radius compensation, tool right | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read what it sets in force, the label and hover text against your control. |

### Fanuc lathe (system A): Motion, reference positions and coordinate system (3)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G50.3` | Work coordinate system preset | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read how it shifts or frames the coordinates, which words are axes, the label and hover text against your control. |
| [ ] | `G68.1` | Coordinate system rotation | Fanuc lathe system manual (B-63944GE-1/02), section 5.9, pp. 246-248 | Read parameter names, order and units, how it shifts or frames the coordinates, which words are axes, the label and hover text against your control. |
| [ ] | `G69.1` | Coordinate system rotation off | Fanuc lathe system manual (B-63944GE-1/02), section 5.9, pp. 246-248 | Read how it shifts or frames the coordinates, the label and hover text against your control. |

### Fanuc lathe (system A): Lathe cycles G70-G76 (7)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G70` | Finishing pass along the profile | Fanuc lathe system manual (B-63944GE-1/02), section 4.2 (multiple repetitive cycles), pp. 49-89 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G71` | Roughing cycle along Z | Fanuc lathe system manual (B-63944GE-1/02), section 4.2 (multiple repetitive cycles), pp. 49-89 | Read parameter names, order and units, what it sets in force, which words are axes, the label and hover text against your control. |
| [ ] | `G72` | Roughing cycle along X (facing) | Fanuc lathe system manual (B-63944GE-1/02), section 4.2 (multiple repetitive cycles), pp. 49-89 | Read parameter names, order and units, what it sets in force, which words are axes, the label and hover text against your control. |
| [ ] | `G73` | Pattern repeating cycle | Fanuc lathe system manual (B-63944GE-1/02), section 4.2 (multiple repetitive cycles), pp. 49-89 | Read parameter names, order and units, what it sets in force, which words are axes, the label and hover text against your control. |
| [ ] | `G74` | Face pecking cycle | Fanuc lathe system manual (B-63944GE-1/02), section 4.2 (multiple repetitive cycles), pp. 49-89 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G75` | Grooving cycle along X | Fanuc lathe system manual (B-63944GE-1/02), section 4.2 (multiple repetitive cycles), pp. 49-89 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G76` | Multi-pass threading cycle | Fanuc lathe system manual (B-63944GE-1/02), section 4.2 (multiple repetitive cycles), pp. 49-89 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |

### Fanuc lathe (system A): system B turning passes in the system A file (3)

These three are in the data of the system A file as well as in the system B file (their rows are under [Fanuc lathe, system B](#fanuc-lathe-system-b)). The earlier counts did not have a row for the system A copies.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G77` | Turning pass (G-code system B) | Fanuc lathe system manual (B-63944GE-1/02) (section for this entry not recorded) | Read that system A does not use this number, that it is read as the system B turning pass here too (the taper `R` along X, X, Z and R in force), and that the hover text tells the reader to set a machine with that G-code system. |
| [ ] | `G78` | Threading pass (G-code system B) | Fanuc lathe system manual (B-63944GE-1/02) (section for this entry not recorded) | As `G77`, for the threading pass (the `F` is the lead per revolution, the taper `R` along X). |
| [ ] | `G79` | Facing pass (G-code system B) | Fanuc lathe system manual (B-63944GE-1/02) (section for this entry not recorded) | As `G77`, for the facing pass (the taper `R` along Z). |

### Fanuc lathe (system A): marked entries that had no row (10)

The counts before 2026-12-28 were ten short: these entries carried the mark and had no row.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G68.2`, `G68.3`, `G68.4` | Tilted working plane | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for these entries not recorded) | That your lathe has the option, and the words of each form. |
| [ ] | `G53.6` | Tool square to the tilted plane, the tip stays | as `G68.2` | That your lathe has it. |
| [ ] | `G83`, `G84`, `G85`, `G87`, `G88`, `G89` | Drilling, tapping and boring on the face and on the side | B-64694EN-1 p.93-104; B-64484EN-1 p.92-95 | `R` as a distance from the start level, always a radius value; the words added on 2026-12-28 are in [the section above](#fanuc-lathe-added-on-2026-12-28-6-with-the-entries-that-changed). |

## Fanuc lathe, system B

File `fanuc-lathe-b.json`, 15 entries (1 in [the section of the cycle words](#fanuc-lathe-limits-of-the-cycle-words-2026-12-28-2), 1 below, 3 in [the v1.2.0 section](#added-in-the-v120-nc-fix-round), 10 in [the control help section](#added-in-the-control-help-round)).

### Fanuc lathe, system B: Motion, reference positions and coordinate system (1)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G92.1` | Work coordinate system preset | Fanuc 30i/31i/32i Model A user's manual (B-63944GE/02), code tables 3.1(a) and 3.2(a), pp. 40-46 (section for this entry not recorded) | Read how it shifts or frames the coordinates, which words are axes, the label and hover text against your control. |

## Heidenhain Klartext

File `heidenhain.json`, 139 entries (49 in [the 5h-06 section](#heidenhain-klartext-added-with-roadmap-5h-06-and-5h-33-49), 15 [that had no row](#heidenhain-klartext-marked-entries-that-had-no-row-15), 4 in [the section above](#older-klartext-tapping-cycles), 42 below, 11 in [the control help section](#added-in-the-control-help-round), 14 in [the v1.2.0 section](#added-in-the-v120-nc-fix-round), 4 in [the P4b section](#added-in-p4b-drilling-cycles-time-and-limits)).

### Heidenhain Klartext: Program, stock and radius compensation (5)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `BLK FORM` | Stock definition | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read which words are axes, the label and hover text against your control. |
| [ ] | `RL` | Radius compensation, left | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read what it sets in force, the label and hover text against your control. |
| [ ] | `RR` | Radius compensation, right | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read what it sets in force, the label and hover text against your control. |
| [ ] | `VC` | Cutting speed (turning) | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read what it sets in force, the label and hover text against your control. |
| [ ] | `PATTERN DEF` | Pattern definition | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read parameter names, order and units, the label and hover text against your control. |

### Heidenhain Klartext: FN functions and labels (6)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `LBL` | Label | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `FN 9` | Jump if equal to | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `FN 10` | Jump if not equal to | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `FN 11` | Jump if greater than | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `FN 12` | Jump if less than | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `FN 17` | Write system data | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read how it shifts or frames the coordinates, the label and hover text against your control. |

### Heidenhain Klartext: Cycles (CYCL DEF) (18)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `CYCL DEF 7` | Datum shift | TNC 640 cycle programming manual (10/2017) (section for this cycle not recorded) | Read which words are axes, the label and hover text against your control. |
| [ ] | `CYCL DEF 8` | Mirror image | TNC 640 cycle programming manual (10/2017) (section for this cycle not recorded) | Read how it shifts or frames the coordinates, which words are axes, the label and hover text against your control. |
| [ ] | `CYCL DEF 10` | Rotation | TNC 640 cycle programming manual (10/2017) (section for this cycle not recorded) | Read how it shifts or frames the coordinates, the label and hover text against your control. |
| [ ] | `CYCL DEF 11` | Scaling factor | TNC 640 cycle programming manual (10/2017) (section for this cycle not recorded) | Read how it shifts or frames the coordinates, the label and hover text against your control. |
| [ ] | `CYCL DEF 19` | Working plane (older tilt cycle) | TNC 640 cycle programming manual (10/2017), section 10.9, pp. 313-316 | Read parameter names, order and units, how it shifts or frames the coordinates, which words are axes, the label and hover text against your control. |
| [ ] | `CYCL DEF 26` | Scaling factor per axis | TNC 640 cycle programming manual (10/2017) (section for this cycle not recorded) | Read parameter names, order and units, how it shifts or frames the coordinates, which words are axes, the label and hover text against your control. |
| [ ] | `CYCL DEF 251` | Rectangular pocket | TNC 640 cycle programming manual (10/2017), sections 5.2-5.7, pp. 161-193 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the side lengths, diameters, corner radii and stock sizes of the cycle are marked as lengths in the plane (a multiply or divide of X or Y refuses the cycle and its calls). |
| [ ] | `CYCL DEF 252` | Circular pocket | TNC 640 cycle programming manual (10/2017), sections 5.2-5.7, pp. 161-193 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the side lengths, diameters, corner radii and stock sizes of the cycle are marked as lengths in the plane (a multiply or divide of X or Y refuses the cycle and its calls). |
| [ ] | `CYCL DEF 253` | Slot milling | TNC 640 cycle programming manual (10/2017), sections 5.2-5.7, pp. 161-193 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the side lengths, diameters, corner radii and stock sizes of the cycle are marked as lengths in the plane (a multiply or divide of X or Y refuses the cycle and its calls). |
| [ ] | `CYCL DEF 254` | Circular slot | TNC 640 cycle programming manual (10/2017), sections 5.2-5.7, pp. 161-193 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the side lengths, diameters, corner radii and stock sizes of the cycle are marked as lengths in the plane (a multiply or divide of X or Y refuses the cycle and its calls). **Changed 2026-12-28 (5h-06):** `Q366` 1 is a helix on an iTNC 530 (670388-12 p.159-163). |
| [ ] | `CYCL DEF 256` | Rectangular stud | TNC 640 cycle programming manual (10/2017), sections 5.2-5.7, pp. 161-193 | **Open question:** `Q338` against `Q386` in this cycle. Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the side lengths, diameters, corner radii and stock sizes of the cycle are marked as lengths in the plane (a multiply or divide of X or Y refuses the cycle and its calls). **Changed 2026-12-28 (5h-06):** `Q437` is no longer required; an iTNC 530 does not have it (670388-12 p.164-167). |
| [ ] | `CYCL DEF 257` | Circular stud | TNC 640 cycle programming manual (10/2017), sections 5.2-5.7, pp. 161-193 | **Open question:** `Q338` against `Q386` in this cycle. Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the side lengths, diameters, corner radii and stock sizes of the cycle are marked as lengths in the plane (a multiply or divide of X or Y refuses the cycle and its calls). **Changed 2026-12-28 (5h-06):** `Q376` is no longer required; an iTNC 530 does not have it (670388-12 p.168-171). |
| [ ] | `CYCL DEF 14` | Contour | TNC 640 cycle programming manual (10/2017), sections 7.1-7.9 (SL cycles), pp. 222-246 | Read the label and hover text against your control. **Changed 2026-12-28 (5h-06):** the text lists the cycles that read the contour. |
| [ ] | `CYCL DEF 21` | Pilot drilling (SL) | TNC 640 cycle programming manual (10/2017), sections 7.1-7.9 (SL cycles), pp. 222-246 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `CYCL DEF 22` | Clearing out (SL) | TNC 640 cycle programming manual (10/2017), sections 7.1-7.9 (SL cycles), pp. 222-246 | **Open question:** That `Q208` is optional. Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `CYCL DEF 23` | Floor finishing (SL) | TNC 640 cycle programming manual (10/2017), sections 7.1-7.9 (SL cycles), pp. 222-246 | **Open question:** That `Q208` is optional. Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `CYCL DEF 24` | Side finishing (SL) | TNC 640 cycle programming manual (10/2017), sections 7.1-7.9 (SL cycles), pp. 222-246 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed 2026-12-28 (5h-06):** `Q438` and `QS438`, the tool that cleared before (892905-18 p.288). |
| [ ] | `CYCL DEF 25` | Contour train | TNC 640 cycle programming manual (10/2017), sections 7.1-7.9 (SL cycles), pp. 222-246 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |

### Heidenhain Klartext: Tilted plane, transformations and special M functions (13)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `PLANE SPATIAL` | Tilt the working plane by spatial angles | TNC 640 Klartext programming manual (10/2017), pp. 611-613 | Read parameter names, order and units, how it shifts or frames the coordinates, the label and hover text against your control. |
| [ ] | `PLANE PROJECTED` | Tilt the working plane by projection angles | TNC 640 Klartext programming manual (10/2017), pp. 611-613 | Read parameter names, order and units, how it shifts or frames the coordinates, the label and hover text against your control. |
| [ ] | `PLANE EULER` | Tilt the working plane by Euler angles | TNC 640 Klartext programming manual (10/2017), pp. 611-613 | Read parameter names, order and units, how it shifts or frames the coordinates, the label and hover text against your control. |
| [ ] | `PLANE VECTOR` | Tilt the working plane by two vectors | TNC 640 Klartext programming manual (10/2017), pp. 611-613 | Read parameter names, order and units, how it shifts or frames the coordinates, the label and hover text against your control. |
| [ ] | `PLANE POINTS` | Tilt the working plane through three points | TNC 640 Klartext programming manual (10/2017), pp. 606-607 | Read parameter names, order and units, how it shifts or frames the coordinates, the label and hover text against your control. |
| [ ] | `PLANE RELATIV` | Tilt the working plane further by one angle | TNC 640 Klartext programming manual (10/2017), pp. 611-613 | Read parameter names, order and units, how it shifts or frames the coordinates, the label and hover text against your control. |
| [ ] | `PLANE AXIAL` | Tilt the working plane by axis angles | TNC 640 Klartext programming manual (10/2017), pp. 611-613 | Read parameter names, order and units, how it shifts or frames the coordinates, which words are axes, the label and hover text against your control. |
| [ ] | `PLANE RESET` | Reset the tilted working plane | TNC 640 Klartext programming manual (10/2017), pp. 611-613 | Read parameter names, order and units, how it shifts or frames the coordinates, the label and hover text against your control. |
| [ ] | `TRANS DATUM` | Datum shift | TNC 640 Klartext programming manual (10/2017) (page for this entry not recorded) | Read which words are axes, the label and hover text against your control. |
| [ ] | `M128` | Keep the tool tip on the path | TNC 640 Klartext programming manual (10/2017), pp. 625-626 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `M140` | Retract along the tool axis | TNC 640 Klartext programming manual (10/2017), p. 501 | Read parameter names, order and units, the label and hover text against your control. |
| [ ] | `MOVE` | Tilt with a compensating move | TNC 640 Klartext programming manual (10/2017) (TURNDATA SPIN, pp. 682-683, is the recorded turning source; this entry's page not recorded) | Read the label and hover text against your control. |
| [ ] | `TURN` | Tilt the rotary axes only | TNC 640 Klartext programming manual (10/2017) (TURNDATA SPIN, pp. 682-683, is the recorded turning source; this entry's page not recorded) | Read the label and hover text against your control. |

### Heidenhain Klartext: marked entries that had no row (15)

13 of these carried the mark since v1.2.0 and had no row; cycle 291 and `M103` came on 2026-12-28.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `APPR PLT`, `APPR PLN`, `APPR PCT`, `APPR PLCT`, `DEP PLCT` | Approach and depart with a polar point | page for this entry not recorded | The words of each form, and that the point is polar round the last `CC`. **Changed 2026-12-28 (5h-06):** the feed of the way to the first point of `PLT`, `PLN` and `PCT` (892903-18 p.147-148). |
| [ ] | `CYCL DEF 20` | Contour data (SL) | page for this entry not recorded | The names of `Q1` to `Q9`. |
| [ ] | `CYCL DEF 220`, `CYCL DEF 221` | Point patterns on a circle and on lines | page for this entry not recorded | That they run the cycle defined last at every point by themselves, and the words that replace those of that cycle. |
| [ ] | `CYCL DEF 233` | Face milling | page for this entry not recorded | The parameters; an iTNC 530 does not know the cycle. |
| [ ] | `CYCL DEF 291`, words added 2026-12-28 (5h-31) | Turning by interpolation, coupling | 892905-18 p.374-381 | The five words, that `Q216` and `Q217` are absolute, and that it runs at the call (p.376). Also `G291`. |
| [ ] | `M103` | Slower feed when plunging | TNC 128 Klartext 819494-15 (2018) p.158-159 | That the `F` behind it is a percentage of the feed, for downward moves only. |
| [ ] | `SEQ+`, `SEQ-`, `SYM+`, `SYM-` | Which of the two solutions of a tilted plane | v1.2.0 manual check, finding D6-8 ([phase-4-implementation.md](../phase-4-implementation.md)) | Which position of the rotary axes your machine takes. |

### Heidenhain Klartext: added with roadmap 5h-06 and 5h-33 (49)

45 entries are new (the last three, 30, 230 and 231, with 5h-33) and 4 (`CYCL DEF 209`, `CYCL DEF 32`, `CYCL CALL PAT`, `FUNCTION TCPM`) are marked for the first time. The new cycles were unknown before. Each was run through the commands before and after, over the whole program and over selections that begin at the cycle and behind it: no answer became quieter, but for one that is now worked out: Address Arithmetic adds to the two levels of cycle 271 where it left the unknown cycle and said so (its row). `892905-18` is the cycle manual of the TNC 640 (2019), `892903-18` its Klartext manual, `670388-12` the cycle manual of the iTNC 530 (2011).

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `CYCL DEF 27` | Cylinder surface | 892905-18 p.333-335 | The eight parameters, and `Q17` 0 degrees or 1 mm. No position is reviewed: Translate, Rotate and Mirror refuse the cycle. |
| [ ] | `CYCL DEF 28` | Slot on a cylinder surface | 892905-18 p.336-339 | As cycle 27, with `Q20` slot width and the optional `Q21`. |
| [ ] | `CYCL DEF 29` | Ridge on a cylinder surface | 892905-18 p.340-342 | As cycle 27, with `Q20` ridge width. |
| [ ] | `CYCL DEF 39` | Contour on a cylinder surface | 892905-18 p.343-345 | As cycle 27. |
| [ ] | `CYCL DEF 271` | OCM contour data | 892905-18 p.315-316 | That `Q203` and `Q260` are absolute. Address Arithmetic moves them with Z only when the selection has cycle 271 without cycles 272 to 274; with one of these it leaves them and says so. |
| [ ] | `CYCL DEF 272` | OCM roughing | 892905-18 p.317-320 | The parameters; the coarse tool `Q438` or `QS438`. |
| [ ] | `CYCL DEF 273` | OCM floor finishing | 892905-18 p.321-322 | As cycle 272. |
| [ ] | `CYCL DEF 274` | OCM side finishing | 892905-18 p.323-324 | As cycle 272. |
| [ ] | `CYCL DEF 275` | Contour slot, trochoidal | 892905-18 p.294-299 | The parameters and `Q366`; `Q369`, `Q439` only in newer software. |
| [ ] | `CYCL DEF 276` | Contour train 3-D | 892905-18 p.300-304 | The parameters, and that the contour also moves Z. |
| [ ] | `CYCL DEF 285` | Define a gear | 892905-18 p.406-408 | That `Q551` and `Q552` are absolute positions of their own; no command moves them. |
| [ ] | `CYCL DEF 286`, `CYCL DEF 287` | Gear hobbing; gear skiving | 892905-18 p.409-421 | Two entries with their words (5h-31): that they run at the call, that the rotary axes stay tilted after a helical gear (p.411, 417), that `Q260` is absolute, and that the cutting feeds always count per turn. Also `G286`, `G287`. |
| [ ] | `CYCL DEF 292` | Turning by interpolation, contour finishing | 892905-18 p.382-387, p.897 | The ten words (5h-31), and that it runs at the call, with the centre where the tool stands. The example on p.386 writes `Q491=0`, the range on p.387 begins at 0.9999. Also `G292`. |
| [ ] | `CYCL DEF 810` to `815`, `820` to `824`, `830` to `832`, `840` to `842`, `850` to `852`, `860` to `862`, `870` to `872`, `880`, `883` | The turning cycles that need a call | 892905-18 p.440-571, p.894-899 | 28 entries with the words of `G810` to `G883` (5h-33). That they run at the call; that the start and the end of the contour are absolute, with X as a diameter; that 830 to 832 follow the pitch `Q472`, so a scaled speed is said. The words of 810, 812, 815, 830 to 832, 840, 842, 860, 862, 880 and 883 were read again for Klartext; the others rest on the reading for DIN/ISO. |
| [ ] | `CYCL DEF 30` | Run 3-D data | 670388-12 p.261-262, p.53 | The sub-blocks 30.1 to 30.6, and that it runs at the call. X, Y and Z of 30.2 and 30.3 are the area, not a move; Time still counts them as moves (roadmap 5h-36). |
| [ ] | `CYCL DEF 230`, `CYCL DEF 231` | Multipass milling of a flat face; ruled surface | 670388-12 p.263-268, p.53 | Two entries with the words of `G230` and `G231`. That the start points and the corner points are absolute, and that the cycles position themselves from where the tool stands. |
| [ ] | `CYCL DEF 209` | Rigid tapping with chip breaking | 892905-18 p.141-144; 670388-12 p.116-118 | **Corrected:** `Q256` is a factor of the pitch, not a distance; 0 in `Q257`; the range of `Q403`. Also `G209` of Heidenhain DIN/ISO. |
| [ ] | `CYCL DEF 32` | Tolerance | 892905-18 p.370-373 | **Corrected:** `T` is in the unit of the program; it acts at once; what 0 means on a TNC 640. |
| [ ] | `CYCL CALL PAT` | Cycle call at a pattern | 892905-18 p.81-82 | The `F` of the block is the feed between the points. |
| [ ] | `FUNCTION TCPM` | Tool centre point control | 892903-18 p.449-451 | That an `F` with a value is the highest feed of the compensating moves: Scale Feed leaves it now, as it leaves the one of `M128`. |

## Okuma

File `okuma.json`, 141 entries (18 below, 5 in [the v1.2.0 section](#added-in-the-v120-nc-fix-round), 22 in [the control help section](#added-in-the-control-help-round), 15 in [the limits of the cycle words](#okuma-limits-of-the-cycle-words-2026-12-28-15), 17 [added on 2026-12-28](#okuma-added-on-2026-12-28-17), 31 [that had no row](#okuma-marked-entries-that-had-no-row-31), 33 [with the gaps of the control help](#okuma-added-or-marked-with-the-gaps-of-the-control-help-33)).

### Okuma: G codes (15)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G2` | Arc, clockwise | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the radius `L` is marked as a length in the plane. **Changed 2026-12-28 (5h-03):** `L` must be above 0 (LG33-019-R22 p.46). |
| [ ] | `G3` | Arc, counter-clockwise | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the radius `L` is marked as a length in the plane. **Changed 2026-12-28 (5h-03):** as `G2`. |
| [ ] | `G20` | Home position return | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | Read parameter names, order and units, what it sets in force, which words are axes, the label and hover text against your control. |
| [ ] | `G21` | Tool-change home position return | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | **Open question:** Whether G21 is at rapid or not (the entry claims no motion now). Read parameter names, order and units, which words are axes, the label and hover text against your control. |
| [ ] | `G41` | Nose radius compensation, tool left | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | Read what it sets in force, the label and hover text against your control. |
| [ ] | `G42` | Nose radius compensation, tool right | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | Read what it sets in force, the label and hover text against your control. |
| [ ] | `G75` | Chamfer at the end of a G01 move | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | Read parameter names, order and units, the label and hover text against your control. **Changed in v1.2.0:** the chamfer size `L` is marked as a length in the plane. |
| [ ] | `G76` | Corner round at the end of a G01 move | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | Read parameter names, order and units, the label and hover text against your control. **Changed in v1.2.0:** the round radius `L` is marked as a length in the plane. |
| [ ] | `G85` | LAP roughing | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | **Open question:** That only `M85` is allowed in the block. Read parameter names, order and units, the label and hover text against your control. **Changed 2026-12-28 (5h-03):** `D` and `F` must be above 0 (LG33-019-R22 p.304, p.307; LG37-005-R4 p.279, alarm 2376); `U` and `W` may be 0: no allowance (p.306; alarm 2380). `D` is marked as required: it has to stand in the block (p.307). `F` is not: left out, the feed in force before the block counts (p.307). |
| [ ] | `G86` | LAP copy roughing | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | **Open question:** That only `M85` is allowed in the block. Read parameter names, order and units, the label and hover text against your control. **Changed 2026-12-28 (5h-03):** as `G85`, for the required `D` and the `F` that may be left out too (LG33-019-R22 p.309). |
| [ ] | `G93` | Inverse-time feed | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | **Open question:** The form of `F` under G93. Read what it sets in force, the label and hover text against your control. |
| [ ] | `G119` | Compensation plane C-X-Z, for driven-tool milling on the side | OSP-P200L/P20L programming manual (3rd ed., 2007), section 6 (planes), pp. P-90 to P-95 | Read the label and hover text against your control. |
| [ ] | `G132` | Contour arc on the side with the C axis, clockwise | Okuma MACTURN and special-functions manuals (home position and turret codes; section not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the arc radius `L` is marked as a length in the plane. **Changed 2026-12-28 (5h-03):** the radius `L` must be above 0, as in `G2`. |
| [ ] | `G133` | Contour arc on the side with the C axis, counter-clockwise | Okuma MACTURN and special-functions manuals (home position and turret codes; section not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the arc radius `L` is marked as a length in the plane. **Changed 2026-12-28 (5h-03):** the radius `L` must be above 0, as in `G2`. |
| [ ] | `G313` | Turret C | Okuma MACTURN and special-functions manuals (home position and turret codes; section not recorded) | Read the label and hover text against your control. |

### Okuma: M codes (1)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `M85` | No return after LAP roughing | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | **Open question:** Its use with G85/G86 (the only M code allowed in those blocks). Read the label and hover text against your control. |

### Okuma: Control flow (2)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `GOTO` | Jump to a block | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `IF` | Conditional jump | OSP-P200L/P20L programming manual (3rd ed., 2007), code table and section 15-1, p. P-331; OSP-P300 programming manual (6th/22nd ed.) G-code lists | Read the jump or branch behaviour, the label and hover text against your control. |

## Sinumerik (turning and milling)

File `sinumerik.json`, 208 entries (16 [that had no row](#sinumerik-turning-and-milling-marked-entries-that-had-no-row-16), 96 in [the section above](#changed-with-the-fixes-of-the-built-in-reports), 64 below, 16 in [the control help section](#added-in-the-control-help-round), 7 in [the v1.2.0 section](#added-in-the-v120-nc-fix-round), 9 in [the P4b section](#added-in-p4b-drilling-cycles-time-and-limits)).

### Sinumerik (turning and milling): G codes (motion, path control, compensation) (11)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `G2` | Arc, clockwise | Sinumerik 840D sl NC programming manual 06/2019, section 4.3 (G groups), pp. 1230-1236 | Read what it sets in force, the label and hover text against your control. |
| [ ] | `G3` | Arc, counter-clockwise | Sinumerik 840D sl NC programming manual 06/2019, section 4.3 (G groups), pp. 1230-1236 | Read what it sets in force, the label and hover text against your control. |
| [ ] | `CIP` | Arc through a point | Sinumerik 840D sl NC programming manual 06/2019, section 4.3 (G groups), pp. 1230-1236 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `G601` | Exact stop criterion: fine | Sinumerik 840D sl NC programming manual 06/2019, section 2.11, pp. 296-300 | Read the label and hover text against your control. |
| [ ] | `G602` | Exact stop criterion: coarse | Sinumerik 840D sl NC programming manual 06/2019, section 2.11, pp. 296-300 | Read the label and hover text against your control. |
| [ ] | `G603` | Exact stop criterion: end of interpolation | Sinumerik 840D sl NC programming manual 06/2019, section 2.11, pp. 296-300 | Read the label and hover text against your control. |
| [ ] | `G643` | Continuous path, rounded by tolerance within the block | Sinumerik 840D sl NC programming manual 06/2019, section 2.11, pp. 296-300 | Read the label and hover text against your control. |
| [ ] | `G644` | Continuous path, rounded with the most dynamics | Sinumerik 840D sl NC programming manual 06/2019, section 2.11, pp. 296-300 | Read the label and hover text against your control. |
| [ ] | `G645` | Continuous path, rounded on tangential corners too | Sinumerik 840D sl NC programming manual 06/2019, section 2.11, pp. 296-300 | Read the label and hover text against your control. |
| [ ] | `G41` | Radius compensation, tool left | Sinumerik 840D sl NC programming manual 06/2019, section 4.3 (G groups), pp. 1230-1236 | Read what it sets in force, the label and hover text against your control. |
| [ ] | `G42` | Radius compensation, tool right | Sinumerik 840D sl NC programming manual 06/2019, section 4.3 (G groups), pp. 1230-1236 | Read what it sets in force, the label and hover text against your control. |

### Sinumerik (turning and milling): Cycles (21)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `CYCLE61` | Face milling cycle | Sinumerik cycles programming manual 01/2008 (section for this cycle not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the corner lengths `_LENG`, `_WID` are marked as lengths in the plane. |
| [ ] | `POCKET3` | Rectangular pocket milling cycle | Sinumerik cycles programming manual 01/2008, section 3.9 | **Open question:** Whether `_ZFS` is a tool-axis position. Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the pocket length and width, corner radius, the pocket made before and the chamfer width `_FS` are marked as lengths in the plane. **Open question:** that the chamfer width `_FS` counts as a size of the part (it is a size in the plane under a multiply). |
| [ ] | `POCKET4` | Circular pocket milling cycle | Sinumerik cycles programming manual 01/2008, section 3.10 | **Open question:** Whether `_ZFS` is a tool-axis position. Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the pocket radius, the pocket made before and the chamfer width `_FS` are marked as lengths in the plane. **Open question:** that `_FS` counts as a size of the part. |
| [ ] | `SLOT1` | Slot milling cycle | Sinumerik cycles programming manual 01/2008, section 3.5 | **Open question:** Whether `_ZFS` is a tool-axis position. Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the slot length and width, `RAD` and the chamfer width `_FS` are marked as lengths in the plane. **Open question:** that `_FS` counts as a size of the part. |
| [ ] | `SLOT2` | Circular slot milling cycle | Sinumerik cycles programming manual 01/2008 (section for this cycle not recorded) | **Open question:** Which feed current it uses between the slots now that `_FFCP` is reserved. Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the slot width, the circle radius and the chamfer width `_FS` are marked as lengths in the plane. **Open question:** that `_FS` counts as a size of the part. |
| [ ] | `CYCLE72` | Path milling cycle | Sinumerik cycles programming manual 01/2008 (section for this cycle not recorded) | **Open question:** where it retracts to when the hundreds digit of `_VARI` is 0: `_RTP` in milling operating manual (2013) p.401 and 840D cycles manual LY4401.10092 (2004) p.164, the reference point in 840D sl NC programming, SW 4.94 (2020) p.1057 and 840D sl/828D Arbeitsvorbereitung (2013) p.686. The label says that the manuals differ (**Changed 2026-12-28, 5h-06**). Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the chamfer width `_FS` is marked as a length in the plane. **Open question:** that `_FS` counts as a size of the part. |
| [ ] | `CYCLE93` | Grooving cycle | Sinumerik cycles programming manual 01/2008, section 4.3 | **Open question:** That `SPD` is not called a diameter. Read parameter names, order and units, what it sets in force, the label and hover text against your control. **Changed in v1.2.0:** the groove width, depth and the radii or chamfers at the groove edge and bottom are marked as lengths in the plane. |
| [ ] | `CYCLE95` | Stock removal cycle | Sinumerik cycles programming manual 01/2008 (section for this cycle not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `CYCLE97` | Thread cutting cycle | Sinumerik cycles programming manual 01/2008, section 4.7 | Read parameter names, order and units, what it sets in force, the label and hover text against your control. |
| [ ] | `CYCLE62` | Contour call | Sinumerik cycles programming manual 01/2008 (section for this cycle not recorded) | Read what it sets in force, the label and hover text against your control. **Changed 2026-12-28 (5h-06):** the four arguments (840D sl NC programming, SW 4.94 (2020) p.1050; milling operating manual (2013) p.397): `_KNAME` and the labels name points that stand elsewhere, so a call is refused as before, with another reason. `CYCLE95` can take its contour from it too (840D sl/828D Arbeitsvorbereitung (2013) p.707; 840D sl NC programming, SW 4.94 (2020) p.1084). |
| [ ] | `CYCLE800` | Swivel the working plane | Sinumerik cycles programming manual 01/2008 (section for this cycle not recorded) | Read parameter names, order and units, how it shifts or frames the coordinates, the label and hover text against your control. |
| [ ] | `CYCLE81` | Drilling or centring cycle | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. Read the level and depth arguments (`RTP`, `RFP`, `SDIS`, `DP`, `DPR`) and the expansion description added in P4b. |
| [ ] | `CYCLE82` | Drilling cycle with a dwell | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. Read the dwell `DTB` and the expansion description added in P4b. |
| [ ] | `CYCLE83` | Deep-hole drilling cycle | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. Only `VARI=1` has an expansion description added in P4b; `VARI=0` is refused on purpose. |
| [ ] | `CYCLE84` | Rigid tapping cycle | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. Read that the lead comes from `MPIT` or `PIT` and the tapping speed from `SST`, not from the feed in force, the pitch unit `_PITA`, and the label and hover text. |
| [ ] | `CYCLE840` | Tapping cycle with a compensating chuck | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. Read `ENC`: with 1 the lead is the feed in force (speed times pitch, never scaled), with 0, 11 or 20 it comes from `MPIT` or `PIT`. |
| [ ] | `CYCLE85` | Reaming cycle, feed in and feed out | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. Read the expansion description added in P4b. |
| [ ] | `CYCLE86` | Boring cycle with an oriented stop | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. Read the oriented stop (`SPOS`) angle and the expansion description added in P4b. |
| [ ] | `CYCLE87` | Boring cycle with a stop at depth | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. Read that it stops the spindle without orienting it and stops the program, and that the next NC start pulls the tool out to the retraction plane at rapid. |
| [ ] | `CYCLE88` | Boring cycle with a dwell and a stop at depth | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. As `CYCLE87`, with the dwell `DTB` at depth. |
| [ ] | `CYCLE89` | Boring cycle with a dwell, feed out | Sinumerik cycles programming manual 01/2008, drilling cycles (page not recorded) | Read parameter names, order and units, what it sets in force, the label and hover text against your control. Read the dwell `DTB` and the expansion description added in P4b. |

### Sinumerik (turning and milling): Tolerances, frames and surface machining (9)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `CTOL` | Contour tolerance | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the label and hover text against your control. |
| [ ] | `OTOL` | Orientation tolerance | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the label and hover text against your control. |
| [ ] | `ADIS` | Rounding distance | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the label and hover text against your control. **Changed in v1.2.0:** the entry describes its own value, a smoothing distance that rotate, mirror and translate keep. |
| [ ] | `ADISPOS` | Rounding distance for rapid moves | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the label and hover text against your control. **Changed in v1.2.0:** the entry describes its own value, a smoothing distance that rotate, mirror and translate keep. |
| [ ] | `TRANS` | Programmable offset | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read how it shifts or frames the coordinates, which words are axes, the label and hover text against your control. |
| [ ] | `ATRANS` | Additive programmable offset | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read how it shifts or frames the coordinates, which words are axes, the label and hover text against your control. |
| [ ] | `COMPSURF` | Compressor on, COMPSURF | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the label and hover text against your control. |
| [ ] | `CUT3DCC` | 3D radius compensation, circumference milling with a limit surface | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the label and hover text against your control. |
| [ ] | `CUT3DCCD` | 3D radius compensation, circumference milling with a limit surface and a differential tool | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the label and hover text against your control. |

### Sinumerik (turning and milling): Channel coordination (7)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `WAITM` | Wait for a mark in other channels | Sinumerik 840D sl NC programming manual 06/2019, section 3.1.8 (channel coordination), pp. 490-493 | Read the label and hover text against your control. |
| [ ] | `WAITMC` | Wait for a mark, braking only when needed | Sinumerik 840D sl NC programming manual 06/2019, section 3.1.8 (channel coordination), pp. 490-493 | Read the label and hover text against your control. |
| [ ] | `WAITE` | Wait for the end of other channels | Sinumerik 840D sl NC programming manual 06/2019, section 3.1.8 (channel coordination), pp. 490-493 | Read the label and hover text against your control. |
| [ ] | `SETM` | Set wait marks | Sinumerik 840D sl NC programming manual 06/2019, section 3.1.8 (channel coordination), pp. 490-493 | Read the label and hover text against your control. |
| [ ] | `CLEARM` | Clear wait marks | Sinumerik 840D sl NC programming manual 06/2019, section 3.1.8 (channel coordination), pp. 490-493 | Read the label and hover text against your control. |
| [ ] | `INIT` | Select a program for a channel | Sinumerik 840D sl NC programming manual 06/2019, section 3.1.8 (channel coordination), pp. 490-493 | Read the label and hover text against your control. |
| [ ] | `START` | Start the program of other channels | Sinumerik 840D sl NC programming manual 06/2019, section 3.1.8 (channel coordination), pp. 490-493 | Read the label and hover text against your control. |

### Sinumerik (turning and milling): Control flow and program jumps (16)

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `GOTOF` | Jump forward | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `GOTOB` | Jump backward | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `GOTO` | Jump | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `GOTOC` | Jump without an alarm | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `IF` | Conditional | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `ELSE` | Otherwise | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `ENDIF` | End of the conditional | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `WHILE` | Loop while the condition holds | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `ENDWHILE` | End of the while loop | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `FOR` | Counting loop | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `ENDFOR` | End of the counting loop | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `REPEAT` | Repeat loop, or a section between two labels | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `REPEATB` | Repeat one block | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `UNTIL` | Repeat until the condition holds | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `LOOP` | Endless loop | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |
| [ ] | `ENDLOOP` | End of the endless loop | Sinumerik 840D sl NC programming manual 06/2019 (section for this entry not recorded; the record lists 3.7.4, 3.13.5.3, 3.14.10 and 3.25.1) | Read the jump or branch behaviour, the label and hover text against your control. |

### Sinumerik (turning and milling): marked entries that had no row (16)

These entries carried the mark since v1.2.0 and had no row.

| Done | Code | Label | Source | What to check |
|---|---|---|---|---|
| [ ] | `DIAMCYCOF` | Diameter programming off while a cycle runs | 840D sl NC programming (2020), record 594 of [phase-4-implementation.md](../phase-4-implementation.md) | That X counts as a radius from that block on. |
| [ ] | `ROTS`, `AROTS`, `CROTS` | Rotation by solid angles | 840D sl NC programming (2020) p.308-311, record 595 of [phase-4-implementation.md](../phase-4-implementation.md) | That `ROTS` and `CROTS` replace the frame, `AROTS` adds to it, and a bare `ROT` or `TRANS` ends them. |
| [ ] | `TOFRAME`, `TOFRAMEX`, `TOFRAMEY`, `TOFRAMEZ`, `TOROT`, `TOROTX`, `TOROTY`, `TOROTZ`, `TOROTOF` | Frame or rotation along the tool, and off | 840D sl NC programming (2020) p.331-334, record 595 of [phase-4-implementation.md](../phase-4-implementation.md) | That `TOROTOF` ends both. |
| [ ] | `PAROT`, `PAROTOF` | Coordinate system aligned with the workpiece, and off | 840D sl NC programming (2020) p.331-334, record 595 of [phase-4-implementation.md](../phase-4-implementation.md) | That `PAROTOF` ends it. |

## Okuma machining centre: added with D7.1

File `okuma-mill.json`: 617 entries, every one `"review": "pending"` (counted in the file on
2026-12-28). One row per code would be longer than it is useful, so the rows below take a group
each. **No entry names its manual page:** the code file holds none, and this page does not add
them. The manual pages are in [the syntax note](../syntax/syntax-okuma-mc.md), by section, in the
sections the source column names, so checking one code means looking it up there. This is less
than [the plan asks](../more-dialects.md#done-means) and is an open point for the owner. Tick a
row when the whole group is read; write the codes that are wrong beside it.

| Done | Entries | Count | Source | What to check |
|---|---|---|---|---|
| [ ] | G codes | 181 | syntax note §6 | Label, description, group and words. Many special functions are named in the manual's tables only and have no words. **Changed 2026-12-28 (5d-01):** an `F`, an `S` or a `T` beside the user's macros `G101` to `G120` hands over a value (MG33-018-R11 p.195). **Added 2026-12-28 (5h-06):** `G445`, `G453`, `G467`, `G469` from the last rows of the table (MG33-018-R11 p.277). The rows are broken, so the numbers are matched by elimination and by the lists of the lathe (LG33-019-R22 p.524, LG33-019-R6 p.442); the words of `G445` come from LG32-164-R8 p.659, a lathe manual: **look at the printed page 266 once.** `G442`, `G443` (chatter control), `G450` (highest speed in turning) and the end codes `G444`, `G452`, `G468` are left out: with an entry nothing would name them, or the words beside them, any more. The texts of `G87`, `PMIL`, `PMILR`, `RMILO`, `RMILI`, `MODIN` and `MODOUT` say more (p.123, p.144, p.171-183, p.190). |
| [ ] | Macros of the machine builder: `G301` to `G335` and `G338` to `G349` (47), `G350` to `G399` (50) | 97 | MG33-018-R11 p.195, p.277; MG33-018-R1 p.176 | Added 2026-12-28 (5d-01). The first group runs a program after every move until `G300`, the second runs one once. What each does, and its words, is in your machine's documentation. `G336` and `G337` keep their entries as circle cycles. |
| [ ] | Macros set on the machine: `G501` to `G580` | 80 | MG33-018-R11 p.277 (one line of the G code table), p.195 | Added 2026-12-28 (5h-17). The table calls them macros that change between `MODIN` and `CALL` and says nothing more. gEdit takes them as running after every move, so no position behind one is changed. **Open question:** which kind your machine runs, where that is set, and which code ends one: gEdit knows none, so the positions stay left alone to the end of the program. |
| [ ] | M codes | 207 | syntax note §7 | Label and description. `M138` to `M141`, `M238`, `M239`, `M326`, `M327`: the manual's table and chapter say opposite things. |
| [ ] | Words: subprograms, jumps, hole patterns, area milling and others | 52 | syntax note §3.2, §6.5, §9 | Words in order, and what each one does. |
| [ ] | Entries marked not verified | 14 (of the above) | syntax note §6 | `G14`, `G31`, `G33`, `G72`, `G96`, `G147`, `G172`, `G173`, `G178`, `G179`, and the four of 5h-06 above. |
| [ ] | Marks that make the commands refuse or leave blocks | (of the above) | [dialect limits](../../user/dialects.md#what-the-commands-do-not-do-on-this-dialect) | That none refuses or moves a block your programs need. |

## Haas milling: added with D7.2

File `haas.json`: 149 entries (115 new, 34 replacing a Fanuc entry), every one
`"review": "pending"` (counted in the file). The rows take a group each, like the Okuma ones.
The manual pages are in [the syntax note](../syntax/syntax-haas.md), by section; the code file
names none. Every code below `G154` rests on the training booklet alone. Tick a row when the
whole group is read; write the codes that are wrong beside it.

| Done | Entries | Count | Source | What to check |
|---|---|---|---|---|
| [ ] | G codes | 80 | syntax note §5, §7 | Label, description, group and words. `G49` has its own text since 2026-12-28: `M30` drops the length offset too (96-0107 p.169). `G89`: the booklet contradicts itself on the way out. |
| [ ] | M codes | 69 | syntax note §6 | Label and description. |
| [ ] | Changed 2026-12-28 (5h-06): `G31`, `G35`, `G36`, `G37`, `G136`, `G143`, `M75`, `M78`, `M79` | (of the above) | 96-0107 (2006) p.161-192, p.206-211, settings 59 to 63, 116 and 117 | Which setting each code reads, and that `M78` and `M79` may stand in a later block. |
| [ ] | Address texts | 11 | syntax note §2 | The meaning of each letter; `E` is new. |
| [ ] | Removed Fanuc codes: `G7.1`, `G12.1`, `G13.1` | 3 | syntax note §4, §5.2 | That your control writes these functions as `G107`, `G112`, `G113`. |
| [ ] | Removed Fanuc codes, 2026-12-28 (roadmap 5h-06) | 26 | syntax note §4, §5.2 | That your control does not have them, or not with the Fanuc meaning: `G2.1` to `G2.4`, `G3.1` to `G3.4`, `G27`, `G40.1`, `G41.1`, `G42.1`, `G45`, `G46`, `G48`, `G72.1`, `G72.2`, `G75`, `G78`, `G79`, `G80.4`, `G80.5`, `G81.1`, `G81.4`, `G81.5`, `G160`. Neither readable source names them. |
| [ ] | Marks that make the commands refuse or leave blocks | (of the above) | [dialect limits](../../user/dialects.md#what-the-commands-do-on-haas) | That none refuses or moves a block your programs need. |

## Mazak EIA/ISO milling: added with D7.2

File `mazak.json`: 128 entries (67 new, 61 replacing a Fanuc entry), every one
`"review": "pending"` (counted in the file). The manual pages are in
[the syntax note](../syntax/syntax-mazak.md), by section; the code file names none. The manuals
differ between control generations; where they do, the description says so.

| Done | Entries | Count | Source | What to check |
|---|---|---|---|---|
| [ ] | G codes | 103 | syntax note §5, §7 | Label, description, group and words, and the generation it is said to hold for. |
| [ ] | M codes | 25 | syntax note §6 | Label and description. |
| [ ] | Address texts | 11 | syntax note §2, §3 | The meaning of each letter; `E` is new. |
| [ ] | Removed Fanuc codes (15) | 15 | syntax note §5.3 | That your control answers each with an alarm: `G4.1`, `G5.1`, `G5.4`, `G8`, `G25`, `G26`, `G28.2`, `G30.2`, `G41.3`, `G41.6`, `G42.6`, `G53.2`, `G53.6`, `G69.1`, `G92.1`. |
| [ ] | Added 2026-12-28 (5h-06): `G2.2`, `G3.2` | 2 (of the above) | SmoothG, H749PB0026E p.39, p.121-125 | On which machines the involute is there; that `I`, `J`, `K` point to the centre of the base circle and `R` is its radius. |
| [ ] | Changed 2026-12-28 (5h-06): `G74`, `G84`, `G75`, `G76` | (of the above) | Fusion 640M parameter F94 bit 6; parameter I14 bits 3 and 4 | What a missing `H` does on a Fusion 640M; the direction of `Q`. |
| [ ] | Removed Fanuc codes, 2026-12-28 (roadmap 5h-06) | 11 | syntax note §3 to §5 | `G2.3`, `G3.3`, `G2.4`, `G3.4`, `G72.2`, `G80.4`, `G80.5`, `G81.4`, `G81.5`, `G160`, `G161`. |
| [ ] | Marks that make the commands refuse or leave blocks | (of the above) | [dialect limits](../../user/dialects.md#what-the-commands-do-on-mazak) | That none refuses or moves a block your programs need. |

## Brother milling: added with D7.3

File `brother.json`: 276 entries (204 new, 72 replacing a Fanuc entry), every one
`"review": "pending"` (counted in the file). The manual pages are in
[the syntax note](../syntax/syntax-brother.md), by section; the code file names none. Written
from the CNC-C00 manuals of 2012 to 2014. Registered on the branch of step D7.3, not landed.

| Done | Entries | Count | Source | What to check |
|---|---|---|---|---|
| [ ] | G codes | 113 | syntax note §3, §4 | Label, description, group and words. |
| [ ] | M codes | 163 | syntax note §8 | Label and description. Which ones your machine has: the builder's and the optional ones differ. |
| [ ] | Address texts | 18 | syntax note §2 | The meaning of each letter; `E` is new. |
| [ ] | Removed Fanuc codes (52) | 52 | syntax note §3, §4 | That your control answers each with an alarm, among them `G20`, `G21`, `G43.4`, `G68.2`, `M29`. `M7` is removed because it does not switch coolant here, although the control accepts it. |
| [ ] | Removed Fanuc codes, 2026-12-28 (roadmap 5h-06) | 27 | syntax note §3, §4 | That your control does not have them: `G2.1` to `G2.4`, `G3.1` to `G3.4`, `G27`, `G40.1`, `G41.1`, `G42.1`, `G45` to `G48`, `G72.1`, `G72.2`, `G75`, `G79`, `G80.4`, `G80.5`, `G81.1`, `G81.4`, `G81.5`, `G160`, `G161`. |
| [ ] | Marks that make the commands refuse or leave blocks | (of the above) | [dialect limits](../../user/dialects.md#what-the-commands-do-on-brother) | That none refuses or moves a block your programs need. |
| [ ] | Entries marked not verified | 1 | syntax note §11 | `G376`: the letter of the start angle cannot be read; it is probably `L`. |
| [ ] | Changed 2026-12-28 (5h-06): `M497`, `G54.2` | (of the above) | tool washing: B09 p.236, B11 p.249, B08D p.240, C p.275 against the list C p.185 (short names of the syntax note) | `M497` is no longer marked: five papers say *off for the next tool change*, one list prints *on*. That X, Y and Z can move at `G54.2` at once, and that they stay at `P0` while the coordinates change (advanced operation 2015 p.601-605). |

## Mazak EIA/ISO, G-code series T: added with D7.7

File `mazak-t.json`: 132 entries (65 new, 67 replacing a Fanuc lathe entry), every one
`"review": "pending"` (counted in the file). They come from the Matrix EIA/ISO programming manual
H740PB0031E; the PDF page of each entry stands in the test `src/lib/data/codes/mazakT.test.ts`
(`PAGES`), and the paper says what the pages prove
([mazak-integrex.md](../syntax/mazak-integrex.md)).

| Done | Entries | Count | Source | What to check |
|---|---|---|---|---|
| [ ] | G codes | 95 | `PAGES` in the test | Label, description, group and words. **Changed 2026-12-28 (5h-16):** the feeds of the turning, drilling and tapping cycles and the leads `F` and `E` must be above 0 (H740PB0031E p.112, p.116; H740HA0030E p.475-476). **Open question:** the depths, pecks and thread heights of `G71` to `G76` still take 0, because no page says what the control does with it. |
| [ ] | M codes | 37 | `PAGES` in the test, mostly samples of the manual | Label and description against the M code list of your machine, which was not available. |
| [ ] | Address texts | 18 | paper §2, §3 | The meaning of each letter. |
| [ ] | Removed codes | 70 | the G list, pages 34 to 37 | That your control does not have them: 60 G codes (19 of them learned by the Fanuc files on 2026-12-28), `M7`, `M19`, `M29`, `M198` and six macro functions. |
| [ ] | Changed 2026-12-28 (5h-06): `G43.4`, `G43.5` | (of the above) | H740PB0031E p.35; the alarm list of the Matrix p.482-483, alarms 970 to 975 | The words that are an alarm. How the function is ended on your machine: the alarm list names `G49`, the list of the turning codes has none. |
| [ ] | Marks that make the commands refuse or leave blocks | (of the above) | [dialect limits](../../user/dialects.md#what-the-commands-do-on-mazak-series-t) | That none refuses or moves a block your programs need. |

## Heidenhain DIN/ISO: added with D7.4

File `heidenhain-iso.json`: 423 entries and 106 addresses, every entry `"review": "pending"`
(counted in the file), 10 of them also marked not verified. Seven templates
([their rows](templates.md#heidenhain-diniso)). The manual pages are
in [the syntax note](../syntax/syntax-heidenhain-iso.md), by section; the code file names none.
Written from the DIN/ISO manuals of the TNC 426/430 to TNC 640, not tried on a control or on a
real program.

| Done | Entries | Count | Source | What to check |
|---|---|---|---|---|
| [ ] | G codes | 217 | syntax note §4, §5 | Label, description, group and words. Every cycle has its words; `G801` and `G1001` have none in the manual. |
| [ ] | `G271` to `G276`, `G285` to `G287`, `G291`, `G292`, words added 2026-12-28 (5h-31) | 11 (of the above) | 892905-18 p.294-304, p.315-324, p.374-388, p.406-421 | The words, the same as in the Klartext cycles with these numbers. That `G271` and `G285` act at their definition (p.315, 406): the table on p.897 marks `G271` as called. **Added 2026-12-28 (5h-39):** that the contour of `G271` to `G274` comes from `CONTOUR DEF` or cycle 14, and an open boundary only from the first (p.313, 317). **Open question:** no page read shows `CONTOUR DEF` in a DIN/ISO program; the DIN/ISO manual has the menu of contour functions, but its entries are pictures (892909-18 p.336). |
| [ ] | Turning cycles `G810` to `G872`, `G880`, `G883`, changed 2026-12-28 (5h-06) | 28 (of the above) | TNC 640 cycles 892905-18 p.440-571, table p.898 | Every word with its text. That they wait for `G79` or `M99`. That `Q472` of `G830` to `G832` is the pitch, so Scale Feed leaves it. No word is marked as required. |
| [ ] | `G800`, `G801`, `G892`, `G1000` to `G1033`, `G239`, changed 2026-12-28 (5h-06) | 12 (of the above) | 892905-18 p.446-455, p.464-466, p.585-603, p.424-425, tables p.897-901 | The words, and that each runs where it is written, without a call. Not marked so: `G892`, of which only the table on p.898 says it. **Open question:** `G238`: p.423 says that it needs a call, p.897 that it does not. |
| [ ] | Probing, rotation: `G400` to `G405`, `G1410`, `G1411`, `G1420`, changed 2026-12-28 (5h-31) | 9 (of the above) | 892905-18 p.615-667 | The words, and what turns: the coordinate system or the table. That the 4xx cycles want `G53`, `G54`, `G28`, `G72` and `G73` off, and the 14xx only `G28` and `G72`; that the 4xx do not work in a tilted plane (p.645). `G403` with `Q312` at 4 to 6 changes the active line of the preset table (p.661-662). The example on p.643 is headed 1410 and belongs to 1411. **Added 2026-12-28 (5h-39):** that a target with `?` makes `Q1125` at 1 and 2 do nothing in the 14xx (p.624). |
| [ ] | Probing, datum: `G408` to `G419`, changed 2026-12-28 (5h-31) | 12 (of the above) | 892905-18 p.671-724; 340590-11 p.112-119 | `Q303` and `Q305`: which table takes the datum, and when it becomes active. **Open questions:** `Q305` = 0 with `Q303` = 0: the example on p.725 sets the datum at once and says that `Q303` has no function, and the manual of the TNC 620 says so for every value of `Q303` (1096886-12 p.332), but p.672 names 0 only together with `Q303` = 1, and p.676 says that nothing becomes active by itself with `Q303` = 0; the text warns that it is set. p.672 lets a rotation (`G73`) stay on, the page of each cycle forbids it, so the text does not name it; `Q322` = 0 "turns" the hole to the Y axis (p.684, 689), which reads like a copy from 405, so it is left out; `Q305` goes to 9999 here and to 99999 in the rotation cycles; the examples on p.694 and p.699 carry each other's names. |
| [ ] | Probing, measuring: `G420` to `G427`, `G430`, `G431`, changed 2026-12-28 (5h-31) | 10 (of the above) | 892905-18 p.725-783 | That none sets a datum, and that a tool in `Q330` is corrected inside the tolerance too (not by `G430`). **Open question:** p.730 wants every shift and rotation off, p.735 says that the results count in the shifted or rotated system. The page of `G425` says of `Q320` that it counts only for a datum in the probe axis, though the cycle sets none: left out. **Added 2026-12-28 (5h-39):** that limits of 0 switch the check off (p.733) and that corrections add up in the tool table (p.734), not for `G430` (p.769). |
| [ ] | Probe and tool: `G440`, `G441`, `G444`, `G460` to `G463`, `G480` to `G485`, changed 2026-12-28 (5h-31) | 13 (of the above) | 892905-18 p.784-805, p.872-894; `G440`: iTNC 530 cycles 606420-01 p.453-455; `G485`: 340590-11 p.312-317 | Where the probe or the tool stands before, and what is written into the tables. **Open questions:** `Q407` of `G462` ends at 9.9999 (p.795-797), of `G463` at 99.9999, where it is called a radius and described as a diameter: the text says radius, and `G462` has no upper limit; `Q199`: p.881 says that a program can read it only when breakage does not stop the control, 340590-11 p.299 that the control then does not evaluate it, so the text says only that the program has to stop by itself; `Q455` of `G460` has the range 1 to 30 and describes 0; its page has the same remark on `Q320` as `G425`. The table on p.900-901 names neither 440 nor 485. **Added 2026-12-28 (5h-39):** that `G444` wants all five transformations off, as every cycle from 400 to 499 (p.615), and stops only at `G28` and `G72` (p.786); that `Q455` of `G460` writes over the table in `DR2TABLE` (p.803). |
| [ ] | Kinematics: `G450` to `G453`, changed 2026-12-28 (5h-31) | 4 (of the above) | 892905-18 p.831-870 | That the rotary axes turn by themselves, and that the datum has to be set anew. `Q408` has the range from 0.0001 and describes 0; the table on p.900-901 gives p.830 for 452, it stands on p.852. **Added 2026-12-28 (5h-39):** that a wildcard that fits several places restores their average, and deletes them all after a question (p.835). |
| [ ] | Camera: `G600`, `G601`, changed 2026-12-28 (5h-31) | 2 (of the above) | 892905-18 p.817-826; 340590-11 p.330-334 | The words, and the results in `Q601`. The heading of 601 names no DIN/ISO code; the table on p.901 does. |
| [ ] | `G124`, `G209`, `G257`, changed 2026-12-28 (5h-06) | 3 (of the above) | 892905-18 p.141-144, p.202-205, p.288; 670388-12 p.116-118, p.168-171 | As the Klartext cycles 24, 209 and 257: the tool `Q438` that cleared before; `Q256` is a factor of the pitch and not a distance; `Q376` is not required. |
| [ ] | M codes | 67 | syntax note §4.9 | Label and description. |
| [ ] | `D` functions | 29 | syntax note §6.3 | Label, description and words. |
| [ ] | Klartext words and other entries | 110 | syntax note §4.6, §6 | Label, description and words. |
| [ ] | Address texts | 106 | syntax note §3.1 | The meaning of each letter; many mean something else than on Fanuc. |
| [ ] | Marks that make the commands read or leave a block | (of the above) | [what is read](../../user/dialects.md#heidenhain-diniso) | Tapping cycles (their speed is left), tool words that are no tool call, and cycle calls. |
| [ ] | Entries marked not verified | 10 | syntax note §11 | `D25`, the polar `APPR` and `DEP` forms, `FMAXT`, `FUNCTION PROG PATH`, `SEL CORR-TABLE` and `FUNCTION CORRDATA`. |

## Fagor CNC 8065/8070 milling: added with D7.7

File `fagor-8065.json`: 344 entries and 26 addresses, every entry `"review": "pending"`
(counted in the file), 3 of them also marked not verified. Eight templates
([their rows](templates.md#fagor-cnc-80658070-milling)). The manual and the page of
every entry are in [the syntax note, section 12](../syntax/syntax-fagor.md#12-where-each-code-entry-comes-from).
Written from the 8065 programming manual and, for the words of the cycles, the 8070 cycle manual;
not tried on a control or on a real program.

| Done | Entries | Count | What to check |
|---|---|---|---|
| [ ] | G codes | 146 | Label, description, group, and what is active at power-on. The words of `G81` to `G88` and `G160` to `G165` are those of the 8070: are they the same on an 8065? **Changed 2026-12-28 (5h-06):** `X` and `Y` of `G163` to `G165` go from the first point **to** the centre (cycles manual p.57-65), the text had it the other way round; `A` of `G165` is the angle of the line that halves the chord, not of the chord (p.63-65); `G160` to `G162` have no `F` (p.47-56); the points to leave out are written `10.013`; better texts for `G81` to `G88` (p.13-46). |
| [ ] | M codes | 17 | Label and description; `M8` and `M9` are named in the manual and not explained. |
| [ ] | `#` statements | 139 | Label and description. |
| [ ] | `$` words | 17 | Label and description. |
| [ ] | Functions and the call word | 25 | Label and description. |
| [ ] | Address texts | 26 | The meaning of each letter. |
| [ ] | Not verified | 3 | `G210`, `G211` and `G212`: which words do they take? `#PROBE` is described from the 8070 quick guide (p.27-31), its words since 2026-12-28 cycle by cycle |
