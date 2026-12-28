# Address arithmetic goldens

The golden cases of the address arithmetic command (plan §6 M10 WP10.4; roadmap R3, R6 and
R8; the Rust command is `src-tauri/crates/gedit-nc/src/address_arithmetic.rs`). Written as a
contract by the M10 prelude (P10 item 3), before the script existed; WP10.4 owned this folder,
the Python script and its tests, and wrote the cases (listed at the end). Every program here is synthetic and carries the
`WRITTEN FOR GEDIT` marker (plan §9.1); none is copied from a machine, a CAM system or a
customer.

The script adds, subtracts, multiplies or divides the **literal** values of chosen
addresses — a program shift is its daily use: "the part sits 0.5 mm higher, move every Z".
It is `output = "replace"` with `envelope = true`, so each case checks the text it hands
back byte for byte **and** what it says about what it did not touch. **NC correctness first:
a block it cannot judge is left as written and listed, never shifted in part** (§6 M10
"NC correctness", R8).

## A case

```
tests/fixtures/scripts/address_arithmetic/<case>/
  input.nc        the program, stdin
  params.json     what the user filled in (the form below)
  case.json       optional: profile, machine, machineName, scope (a selection)
  preceding.nc    optional: the lines above a selection (input.precedingLines, §7.5); the
                  selection runs to the end of the document (the test sends
                  input.followingLines as [], Wave Y D5)
  expected.nc     the text handed back, byte for byte
  envelope.json   { "message": …, "findings": [ … ] } of the envelope
```

`case.json` is the format `scale_feed` and `tool_list` already use: `profile` (the profile
id; absent: the folder name's dialect prefix as in `scale_feed`), `machine` (a partial
`MachineParams`, §7.15, applied as the document's machine — the same `machine` member as a
modal golden, §7.4), `machineName` (the name the run reports, as in
`context_of` in the crate's `tests/scripts.rs`). A case with a `machine` runs against the
generated `tests/fixtures/resolved/effective/**` entry for exactly those parameters
(`UPDATE_RESOLVED=1 npx vitest run tests/unit/resolved.test.ts`); **Rust never merges a
machine**. A case without one is "no machine": the profile's defaults, and every word whose
reading depends on the machine is left alone (D57).

## The form (`[[params]]` of the script header)

The ids are pinned so the runtime scenario `m10-arith` (H10) and the user guide (WP10.5)
can name them; labels and help texts are WP10.4's.

| id | type | values | default |
|---|---|---|---|
| `operation` | choice | `add`, `subtract`, `multiply`, `divide` | `add` |
| `operand` | number | the value; for `add`/`subtract` in the program's units, for `multiply`/`divide` unit-free | required |
| `addresses` | address-list | the addresses to change; `G`, `M`, `N`, `O`, `T` are never offered | `["Z"]` |
| `arcCentres` | choice | `auto` (off for add and subtract, on for multiply and divide), `yes`, `no`: also change the arc centre words **of the chosen axes** — `I` with `X`, `J` with `Y`, `K` with `Z` | `auto` |
| `xOperand` | choice | `diameter`, `radius`: what the operand means for the profile's `addresses.diameter` words (AD-19 rule 11); ignored on a profile without them **and on a milling profile** (M10 review, NC-1: Sinumerik milling lists `X` for `DIAMON`; there the operand is a plain coordinate, a radius word moves by it and a word written as a diameter by twice it) | `diameter` |
| `decimals` | choice | as `scale_feed`: `keep`, `0`–`4` (the P1 number format); `keep` keeps the decimals a value was written with and adds the ones the exact result needs in the word's own form, at most four | `keep` |

A `count` or `increment` parameter of a code (`CodeParam.unit`, §8.2: dwell times, repeat
counts `K`/`L`, block and program numbers) is changed only when its address is in
`addresses` **and** the word is not an arc centre picked up by `arcCentres`.

The form offers `X Y Z U V W A B C I J K R`; a context that names `G`, `M`, `N`, `O` or `T`,
an empty list, an unknown operation, a value that is not a number, a division by zero or a
multiplication by zero is refused with a message on stderr and exit 1 (nothing applied).
Feeds and speeds are `scale_feed` and `scale_speed`'s. The centre word of a diameter axis
(`I` on a lathe) is a radius value, so an add or subtract moves it by the radius of the X
operand.

**Multiply and divide** (M10 review, CODE-8) scale a distance like a position: an
incremental word (`G91`, a twin, the Klartext `I` prefix, `IC()`) is scaled, and the distance
mode does not matter. What would stay unscaled while the positions around it are scaled is
refused (`not-scaled`): a coordinate shift or set (`CodeEntry.shift`) written with a chosen
axis, and — when the tool axis is chosen — a cycle that writes a reviewed `'none'` parameter
that may be a length (no `unit` of `dwell`, `count` or `angle`, no feed or speed class, not
0): a peck depth `Q`, Klartext `Q201`, Sinumerik `SDIS`. (P4a review, NC-16) A cycle with axis
values of its own (an axis address among its parameters without a role) and no `'tool-axis'`
parameter — the Fanuc lathe's `G71`–`G76` — is judged so for **every** linear axis (or twin) the
run scales, since its lengths lie along either axis (the step `P` of `G74` along X, its peck `Q`
along Z, the taper `R` of `G76`); the axis words of such a cycle whose axis words are data
(`U2.`, `W0.1` of `G71`) count as such lengths, and a block that scales an end point of it is
refused whenever the cycle declares such a length, written in that block or not (`G76 X40.
Z-20. F1.5` takes `Q` and `R` from the first block or the control's settings). The radius `R`
of an arc is scaled only when `R` is chosen (the form says so) and both axes of its plane are
scaled (below).

**Arcs need both axes of their plane** (v1.2.0 NC review, NCR-8). A multiply or divide that
scales one axis of the plane in force but not the other (every axis counts while the plane is
not known) refuses (`not-scaled`) a block that runs an arc — a code with `sets.path: 'arc'`
written in it, or in force while the block writes a position, unless the block runs a cycle
written as a word (NCR-1) — and a block that writes an arc centre word (`addresses.arcCenter`)
no code of it describes (the lathe chamfer `G1 Z-10. I2.`). One factor on both axes keeps an
arc an arc (a lathe's diameter `X` too).

**The radius of an arc** (NCR-5, owner decision 2026-10-18): a length of a code with
`sets.path: 'arc'` (Fanuc `G2`/`G3` `R`, Klartext `CR … R`, Okuma `L`) written with a chosen
address is scaled when both axes of its plane are scaled, left and listed (`data`, "the radius
of the arc of G2 in the XY plane, which this run does not scale") when neither is, and refuses
its block when one is. A shift leaves it and lists it (`data`, "a shift does not change a
radius"). A corner word of a chosen address (`RND R2`) is changed as asked.

**Corner words no code describes** (NCR-6, interim; owner decision 2026-10-18, the full
description follows with the rotate and mirror rules): a multiply or divide of an axis of the
plane refuses (`not-scaled`) a block that writes a comma word (`,R`, `,C`, `,A`), and a move
that is no arc and writes an `R`, or a `C` that is no axis of the profile or stands on a turning
profile (the lathe `G1 Z-10. R2.` and `G1 Z-10. C2.`; a setting of the control decides whether
`C` is a chamfer there), not 0, that no code of the block, the motion code or the single pass
in force describes and that is not chosen. A shift keeps them.

**Approach sizes** (NCR-7, owner decision 2026-10-18): a length of a move code written in its
block with no `lengthAlong`, `position` or `axis` (the Klartext `APPR`/`DEP` `LEN` and `R`) is
a process value. A multiply or divide of an axis of the plane scales the end point and keeps
it, with a `process-value` warning ("a size of APPR LN, kept; check the approach fits the
scaled contour"), also when its address is chosen; otherwise a chosen one is left as `data`.

**A cycle written as a word** (NCR-1): a block that runs one (`place` puts it into a modal or
one-shot word cycle, or the interpreter runs one in it) reads no length of the motion code in
force (`R` of a modal `G2` before `G81 … R2.`) and no taper of a single pass in force (the relief
`R1.` of a lathe `G74` under `G90`), and writes none of them. A block that writes such a cycle
and an arc code together is refused (`cycle-mode`).

**Lengths along an axis** (v1.2 NC fix round, T009 and T012; `CodeParam.lengthAlong`). A
parameter that is a length along one axis (an axis letter) or in the working plane (`'plane'`)
is not scaled; a multiply or divide of that axis (or of one of the plane's axes; every axis
while the plane is not known) refuses (`not-scaled`):

* a cycle that writes such a length, not written as 0 — the side lengths, diameters, corner
  radii and stock sizes of the Klartext cycles 251–257 (`Q218`, `Q219`, `Q220`, `Q222`, `Q223`,
  `Q375`, `Q424`, `Q425`), with every call of the definition. Scaling them would be right only
  for one factor on both axes of the plane and a size the user wants scaled, which gEdit does
  not decide. The same holds for the diameters of Klartext 208, 240 and 262, the sizes of the
  Sinumerik `CYCLE61`, `POCKET3`, `POCKET4`, `SLOT1`, `SLOT2`, `CYCLE72` and `CYCLE93` (refused
  for their positions in the plane anyway), and the thread-pass tapers of Okuma `G31`–`G33`;
* a block that writes such a length for a code that is neither a cycle nor a single pass, not
  written as 0: the radius `R` of a Fanuc arc (`G2`, `G3`, mill and both lathe systems; NCF-C,
  owner decision 2026-10-18), the radius `L` of an Okuma arc (`G2`, `G3`, `G102`, `G103`, `G132`, `G133`), the
  chamfer and the round of Okuma `G75`/`G76`, the Sinumerik corner words `CHF=`, `CHR=`, `RND=`
  and the arc radius `CR=`, the Klartext `CHF 2` (the keyword's own number), `RND R2` and the `R`
  of `CR`. Read in that block only. A corner word of a chosen address keeps the form's rule: it
  is changed as asked and never refused; an arc radius of a chosen address follows the arc rule
  (NCR-5, below); without `R` chosen, an arc written with a radius is left and listed;
* every block that moves while a length that stays in force (`CodeParam.lengthInForce`:
  Sinumerik `RNDM=2`, up to and including the block with `RNDM=0`) rounds its corner;
* every block that runs a single pass of the lathe (`G90`, `G92`, `G94`; system B `G77`, `G78`,
  `G79`: the motion code in force declares the length) while its taper `R` is in force and not
  0 — X for the turning and threading passes, Z for the facing pass. The control keeps `X`, `Z`
  and `R` of the passes until a block writes them again, so a taper written once is in force for
  the passes after it; the script keeps it until `R` is written again (the control also clears
  it on some one-shot codes; keeping it can only refuse more). The passes from the code until
  the motion leaves them are one series: one refused block leaves the whole series as written.
  A selection may start inside a series (every pass runs on its own).

A shift never changes such a length: the `R` of a pass is listed as `data` when `R` is chosen.

A word of a chosen address that is a reviewed `'none'` parameter of the cycle in its block and
may be a length (no `unit` of `dwell`, `count` or `angle`) is a value of the cycle, left and
listed as `data` (P4a review, NC-16: the relief `R` of `G74`/`G75`, the allowance and the taper
`R` of `G76`), for every operation; a count stays changeable when chosen (above).

## The envelope

`message`, one paragraph, in this order:

1. what was done: `Added 0.5 to Z in 12 words on 10 blocks.` (`Subtracted`, `Multiplied`,
   `Divided` likewise; `Changed nothing.` when nothing qualified);
2. what was left, counted by reason in the order of the table below:
   `Left 4 blocks and 3 words as written: 2 machine positions, 1 inside a frame, 1 cycle not
   reviewed, 3 incremental words.` — only the reasons that occurred;
3. the machine, always last: `Machine 'Lathe 2': numbers without a point are increments of
   0.001 mm; X is a diameter.` or `No machine chosen: words whose reading depends on the
   machine are left alone.` (the form's note, WP10.4 Deliver).

`findings`: one per refused **block** and one per skipped **word**, in line order (a word
finding after the block's own, if any), and the run notes below. At most 500 are listed; the
message then says how many further findings there were, before the machine sentence. Each is
`{ "line", "severity", "message", "reason" }`. `reason` is one id of the vocabulary below;
the app ignores members it does not know (`core/scripting/apply.ts`), so it costs nothing
on screen and lets a test and a runtime scenario count reasons without parsing sentences.
`message` starts with the block or word **as written**, then `: `, then the reason in our
own words; the exact wording is WP10.4's and its goldens pin it.

A refused block gets exactly **one** finding: the first reason of the table that applies,
and none of its words gets one.

**A block is judged only when it matters**: it writes a word of a chosen address (or an
incremental twin of one), it opens a coordinate frame, or it belongs to a cycle while the run
moves positions (a chosen address is an axis of `addresses.axes` or a twin). A `G28 X0 Y0`
under a Z shift has nothing to change and is not listed.

## The vocabulary

### Blocks left as written (`severity: "warning"`)

| `reason` | When | What it reads |
|---|---|---|
| `unknown-code` | the block writes a code the database lacks under the letter the database writes its moves with (`G` on the ISO dialects; rule 9 of AD-19 reads it as changing nothing; here it might hide a machine position or a frame). Every keyword of the shipped profiles is in its database; a `CYCL DEF` number the database lacks is `cycle-not-reviewed` | the interpreter's index |
| `machine-position` | a code with `axisWords: 'machine'` (`G53`, `G28`, `G30`, `M91`, `M92`, `G75`, `G74`, `G153`, `SUPA`) | `axis_words_of` |
| `frame` | the block opens a frame (`frame: 'open'`, or written with values where `frameWithoutValues` says so) or runs while one is in force | `frame_of`, modal `frame` (§7.4 rule 13) |
| `rotary-without-tcp` | while tool centre point control is off, the block writes a chosen linear word that a rotary axis turns (ISO 841: `A`/`B` turn `Z`, `B`/`C` turn `X`, `A`/`C` turn `Y`; on a lathe `C` does not turn `X`) while that axis stands turned, at an unknown angle (a variable, an incremental move, a machine position), or before the program first writes it — a rotary position stays in force after the block that wrote it (M10 review, NC-4). The message says "moves B together with Z" when the block writes the turning axis itself. Wave Y, D5: whether the program writes a not-yet-written axis later is read, on a selection, from the lines below it too (`input.followingLines`, FZ-5), so a selection refuses what the whole run refuses; without them such a block is left ("the lines below the selection were not available") | modal `tcp` (§7.4 rule 14), `gedit_nc.RotaryState`, `Run.walk_below` |
| `cycle-outside` | (WP10.4) the block runs a cycle that started or was defined **above the selection** and that this run would have moved there (a selection cannot change those lines), or the block itself starts above the selection, or (v1.2.0 Wave Y, WY-NC-1) the block holding the selection's last line goes on below it (a trailing `~`, a `$` line below), so the whole cycle is left | the primed walk; the lines below or a trailing continuation mark |
| `cycle-not-reviewed` | a block that runs or defines a cycle (an entry with `sets.cycle` `'start'` or `'define'`; a `'call'`/`'call-modal'` block, a positioning block under a modal call, or a block under a modal cycle, judged by the cycle in force) whose entry has no parameter with a `position` role, or that writes a parameter without a role, or an argument the entry does not describe; also a cycle that resolves to the generic stand-in (a `CYCL DEF` number the database lacks), **a call the database does not know with a number among its arguments** (`CYCLE60(…)`, `CYCLE64(…)`; found at the M10 integration on `CYCLE61` and `POCKET4`, where it was skipped in silence while every Z word around it moved — B1 described those two, whose points in the plane now refuse the call as `cycle-position`), and **a call while no reviewed cycle is defined** (`definedCycle` is `null`, which is what a definition the database lacks leaves, §7.4 rule 8: the call runs positions from a definition that was left as written) | `position_of`, `params`, modal `definedCycle` |
| `cycle-position` | the cycle's entry has a parameter with role `'other'` (`CYCL CALL POS`, `CYCL CALL PAT`, `CYCLE800`) | `position_of` |
| `cycle-mode` | a `'mode'` parameter written with a value other than empty or `0` (`_AMODE`, `_DMODE`, `_GMODE`, `_AXN`); (NCR-1) a block that writes a cycle written as a word and an arc code (`G2 G81 …`) | `position_of`, `sets.path` |
| `cycle-plane` | a `'tool-axis'` parameter is written (or in force) while the plane is not `XY`: the tool axis is then not certain | modal `plane` (rules of §7.4, rule 15 for Klartext) |
| `cycle-expression` | a `'tool-axis'` parameter written as a variable or an expression (`Q203=Q10`, `RFP=R1`) while the run moves the tool axis; also (WP10.4) an axis word of a chosen address in a cycle block written as one (`X30. Y30. Z#101` under `G83`); also (manual check D5-1) a coordinate of a chosen axis that belongs to a code that is no arc (`CodeParam.axis`: the change points `XA=`/`ZA=` of an Okuma LAP `G84`) written as one, or another word of its block that cannot be changed while it is | the token |
| `cycle-unresolved` | (WP10.4) a position of a cycle block that the run would move has no resolved value (a point-less `R2` with no machine chosen): the cycle cannot be moved in one piece | `resolve_value` |
| `cycle-empty` | (v1.2.0, NCR-9b) a shift (add or subtract) of the tool axis and a call (`CYCLE81(10,,2,-10)`) that leaves a `'tool-axis'` argument empty or out, which the control reads as 0, while its `twin` (`CodeParam.twin`: `DPR` for `DP`, `FDPR` for `FDEP`) is not written either; with the positions under its `MCALL`. A multiply or divide keeps 0 at 0 | `position_of`, `CodeParam.twin` |
| `cycle-level-outside` | (v1.2.0, D4) a shift (add or subtract) of the tool axis on a selection, and a cycle written as a word (`G81`) that starts in it while the tool axis still stands at the level of the lines above (they wrote it, and no block of the selection before the cycle has a tool-axis word the run moves): the cycle moves to its holes at that unmoved level and, in `G98`, returns to it. `G98` and `G99` are no data, so both refuse; the blocks of the cycle with it | `sets.cycle`, `Run.level_above`, `Run.level_inside` |
| `pole` | (M10 review, NC-2) the block sets the pole (`pole: 'set'`, Klartext `CC`) or moves around it (`pole: 'use'`: `C`, `LP`, `CP`, `CTP`) while the run changes an axis of the plane in force, and the pole cannot be moved: one of its words is a variable or has no resolved value, the plane is not known, or the run multiplies or divides (the polar radii would stay); the pole and every move around it until the next pole are refused together | `CodeEntry.pole`, modal `plane` |
| `arc-geometry` | (M10 review, NC-3) an arc whose centre or intermediate point is an absolute coordinate of a chosen axis — `I=AC(…)`, `J=AC(…)`, `K=AC(…)`, the `CIP` point `I1=`, `J1=`, `K1=` (`CodeParam.axis`) — and that coordinate cannot be computed (`I=AC(R1)`, `I1=R2`), or cannot be changed while the end point is | `CodeParam.axis`, the value functions |
| `not-scaled` | (M10 review, CODE-8) a multiply or divide: a coordinate shift or set (`CodeEntry.shift`) written with a chosen axis, or a cycle that writes a length parameter it does not scale, or (NC-16) a block that scales an end point of a cycle with such lengths, or (v1.2, T009/T012) a cycle or a single pass with a length along a scaled axis (above), or (v1.2.0, NCR-8, NCR-5, NCR-6) an arc scaled along one axis of its plane, and a corner word no code describes | `CodeEntry.shift`, `position_of`, `CodeParam.lengthAlong`, `sets.path` |

### Words left as written (`severity: "info"`; the rest of the block is changed)

| `reason` | When |
|---|---|
| `unreadable` | (M13 review, NC-5; **`severity: "warning"`**, the block still goes to the old position) the address of a chosen word stands alone, followed by a character no control reads: `Z–5.` with an en dash (U+2013) or a minus sign (U+2212) pasted for `-`. The finding names the character; the summary counts "words that cannot be read" |
| `word-unread` | (5d-67; a **warning**) a chosen word that the value in front of it runs into, where no rule of the dialect tells where the name ends (Okuma `X=DIA1Z5`, `X=DIA1F0.2`): the word is not read, and the finding names it as the scale commands do. Also (5d-68) a chosen word behind the assignment to a variable in the same line (`#1=5 G1 Z5.`, `V1=5 Z5.`, `R1=5 G1 Z5`); a cycle call there is refused (`cycle-behind-variable`). Also (5d-73) a word that moves a chosen axis alone (Sinumerik `POS[Z]=40`, `POSA`, `POSP`) |
| `data` | a code whose axis words are data (`axisWords: 'data'` or `wordsAreData`: `G92`, `G52`, `G10`, `CYCL DEF 7`, `TRANS`) — its words are values, not positions. The pole (`pole: 'set'`) is not: its words in the plane are positions. Also (P4a review, NC-16) a reviewed `'none'` parameter of the cycle in its block that may be a length: the `R` of the Fanuc lathe's `G74`–`G76`; and (v1.2, T009) the taper `R` of a single pass (`lengthAlong` on the motion code in force); and (manual check, review round) a word on an axis address that a code of its block or the motion code in force declares as no position (`position: 'none'`): the phase shift `C` of the Okuma `G31`-`G33` |
| `incremental` | the distance mode is incremental (`G91`), or the address is an incremental twin (`addresses.incremental`, R6's `U`/`W` choice), or a Klartext `I` prefix (`IZ`) |
| `expression` | a variable or an `=` expression (Okuma `X=V1+2`, Sinumerik `X=R1`); a value function around a plain number is read (M10 review): `Z=AC(3.25)` is an absolute position whatever the distance mode, `Z=IC(2)` an incremental distance (`incremental` on add and subtract, scaled on multiply and divide) |
| `machine-dependent` | the word has no resolved value (`resolve_value` is `None`), which includes every machine-dependent word while no machine is chosen: "the reading depends on the machine; choose a machine" |
| `count` | a `count`/`increment` parameter reached through `arcCentres` (`G83 … K3` under multiply) |
| `fk-point` | (B1 fix NC, NC-03; a **warning**) an absolute point of a Klartext FK contour on a chosen axis (`P1X` … `P3Y`, the centre `CCX`/`CCY`, `PDX`/`PDY`, `P1Z` … `P3Z`) under a scale, or in a block with a word nobody classified (Wave Y, T121: a shift moves them otherwise): "an absolute point of an FK contour; gEdit does not move it. Check the FK contour". Wave Y, D4: on a selection a shift moves them only when the whole FK contour lies in it (the FPOL in force at its first FK block, its first to its last FK block, every block a reference such as `RX 3` names; a contour still open at the selection's end runs on below it unless the lines below show a move that ends it); otherwise "a point of an FK contour that does not lie wholly in the selection …". The points of a contour move together or not at all: one block of the contour (or its FPOL) with a word nobody classified leaves them all, in a whole run too; and the axis words of an `FPOL` stay with the contours that read it: left ("the pole (FPOL) of an FK contour whose points are not moved …") when one of them is left or, on a selection, lies below it (or may: no lines below) |
| `process-value` | (v1.2.0, NCR-7; a **warning**) the length or radius of a Klartext approach or departure (`APPR`/`DEP` `LEN`, `R`) under a multiply or divide of an axis of the plane: "a size of APPR LN, kept; check the approach fits the scaled contour". The summary counts "approach or departure sizes" |

`incremental` also covers a distance mode that is **not known** (no code set it before the
block: a Fanuc or Sinumerik program that never writes `G90`): adding to an incremental word
adds the offset twice, so a word is moved only while the mode is known to be absolute.
This holds for **position words only** (manual check D4-3): a length or an angle (the axes,
their twins, the arc centres, `R`, the cycle positions, a coordinate `CodeParam.axis`
names), and a word without a number class whose address is a position address. A feed, a
dwell, a count or a number of increments means the same in either mode, so `F200` + 10 is
`F210` under `G90`, under `G91` and with no `G90` written.

A coordinate of an axis that belongs to a code that is no arc (`CodeParam.axis` on the
change points `XA=`, `XB=`, `ZA=`, `ZB=` of an Okuma LAP `G84`) is moved with its axis like
the `CIP` point, in the distance mode in force, also on a `$` line that writes no axis word
(manual check D5-1).
`machine-dependent` also covers a word with no number class on the profile (the Fanuc mill
`Q` of `G83`), and a no-machine result that two presets would write differently.

### Run notes

| `reason` | `severity` | When |
|---|---|---|
| `selection` | `warning` | a selection run without `precedingLines` (the state above it is unknown), or a block that starts above the selection and runs into it, or (WY-NC-1) one that is no cycle and goes on below the selection (counted in the summary as a block partly outside the selection) |
| `no-database` | `warning` | the context carries no code database: nothing is changed |
| `unknown-code-note` | `warning` | (M10 review, NC-5) a code the database lacks, under the move letter, in a block with nothing the run would change (`G16` alone, before the database knew it): one row per code, at its first line, with the number of blocks. It may change how the blocks after it are read |

### Notes (`severity: "info"`; the word **was** changed, or rounded back to itself)

| `reason` | When |
|---|---|
| `rounded` | `write_back` rounded the result to a whole number of increments or units, half away from zero (`Z1000` + `0.0005` under IS-B → `Z1001`). Also (manual check D4-5) a result that rounds **back** to the value as written: the word stays (`F200` + 0.01 under `G98` on a lathe), the note says so ("the change is smaller than this word's form can hold"), and the summary counts it as "rounded back to the value it is written with" instead of "Changed nothing" alone |

## Cycles are moved in one piece (WP10.4)

A cycle and the blocks that run it form one **group**, moved together or not at all:

- a modal cycle written as a word (`sets.cycle: 'start'`, `modal`): its block and every
  positioning block, or block writing one of its parameters, until the interpreter's
  `activeCycle` ends (`G80`, a motion code);
- a cycle written as a call: its block; behind a keyword of the database's `cycle` group
  that sets nothing (`MCALL`) also every positioning block until that keyword stands alone;
- a definition (`'define'`, or a `CYCL DEF` number the database lacks) and every block that
  runs it (`'call'`, `'call-modal'`, and the positioning blocks while `M89` is in force),
  until the next definition. A call with no definition before it is a group of its own;
- a one-shot cycle (`'start'`, not `modal`: a lathe `G71`) is a group of its own;
- a modal entry whose words are data (`G66`) and every positioning block until another
  modal code of its group (`G67`): its arguments may be positions nobody described, so it
  is always `cycle-not-reviewed`; the one-shot program call (`CodeEntry.call`: `G65`) is
  refused the same way when it hands a chosen address a number (M10 review, NC-6), while a
  data code (`G10`, `G52`, `G92`) keeps its `data` word finding;
- the pole (`CodeEntry.pole: 'set'`) and every move around it (`'use'`) until the next pole,
  while the run changes an axis of the plane in force (M10 review, NC-2).

When one member is refused, every member is, with the first refused member's reason and a
message naming its line ("part of the same cycle as line 12, which is left as written"). A
call whose definition was left as written would drill where nobody asked for, and so would
a definition whose call is left. The positions **before** a call (`L X+10 Y+10 Z+5 FMAX`)
are ordinary moves and are not members.

Inside a cycle block a value that the run would move but cannot — a variable
(`cycle-expression`) or one with no resolved value (`cycle-unresolved`) — refuses the block
rather than moving the rest of it. An incremental word does not: under `G91` the whole
cycle block is relative and nothing in it moves.

A tool-axis parameter written as an **address word** (the Fanuc `R`) follows the distance
mode like any word; one written as a **call argument** or a **Klartext Q parameter** is an
absolute position by definition (the Siemens cycle manual lists `RTP`, `RFP` and `DP` as
absolute) and is moved under `G91` too.

## What R8 decides (plan §6 M10 P10 item 1, §7.2, §7.16 #106)

A cycle parameter with `position: 'tool-axis'` is moved **with** the axis words when the
shifted address is the tool axis: `Z` while the plane is `XY` — and so, for a multiply or a divide of `Z`, it is scaled with
the `Z` words. Today that is the `R` of the
Fanuc mill drilling cycles (absolute under `G90`; a `G91` block is incremental and skipped),
Klartext `Q203` of cycles 200, 201, 202, 203, 205, 206, 207, 208, 209, 240 and 262, and Sinumerik `RTP`,
`RFP`, `DP` of `CYCLE81`–`CYCLE89` and `CYCLE840`, plus `FDEP` of `CYCLE83`. Everything a
shift on another address touches is an ordinary axis word. A shift of `X` or `Y` leaves a
`'tool-axis'` parameter alone (it is a `Z` coordinate).

Klartext writes the parameters of a definition on continuation lines as `Q203=+0` — a Q
parameter, `=` and a literal — which is the parameter's value, not an `=` expression;
`Q203=+Q10` is an expression (`cycle-expression`). A modal Fanuc cycle carries its `R` into
the positioning blocks that repeat it (`X20. Y20. R5.` under `G81`): the parameters of the
cycle in force apply to such a block.

The full list of roles is `tests/fixtures/codes/positions.json`; the reasons per entry are
the G10 table (plan §8.7).

## Cases the plan names (WP10.4 Tests; H10 `m10-arith`)

`Z1000` → `Z500` under IS-B, `Z999.5` under the calculator reading (both subtract 0.5), left and
reported (`machine-dependent`) with no machine, and `Z10.` → `Z9.5` in all three (subtract
0.5); `Z1000` + `0.0005` under IS-B → `Z1001` (`rounded`); an Okuma 10 µm machine:
`Z1000` − 0.5 → `Z950`, `Z10.` − 0.5 → `Z-40.`; a lathe `Z` − 0.5 with `W` words reported
(`incremental`); Okuma `X=V1+2` (`expression`); multiply by 2 on `G83 … K3` leaves `K3`
(`count`); a Sinumerik `DIAMOF` section: a +0.5 diameter operand moves the `DIAMON` words by
0.5 and the `DIAMOF` words by 0.25; R8: a Klartext `CYCL DEF 200` whose `Q203` moves with
the `Z` words, `CYCL CALL POS` refused (`cycle-position`), a Sinumerik `CYCLE83` with its
trailing arguments at 0 moved and one with `_AMODE=1` refused (`cycle-mode`), `CYCLE800`
and the blocks under it refused (`frame`), a `TRAORI` section judged and a simultaneous `A`
/`C` move without it refused (`rotary-without-tcp`), `G53`/`M91`/`SUPA` refused
(`machine-position`).

## The cases (WP10.4)

| Case | Profile, machine | What it pins |
|---|---|---|
| `fanuc-z-is-b`, `fanuc-z-calculator`, `fanuc-z-no-machine` | Fanuc mill; an IS-B machine, a calculator machine, none | the X11 c numbers: `Z1000` − 0.5 → `Z500`, `Z999.5`, left (`machine-dependent`); `Z10.` → `Z9.5` in all three |
| `fanuc-rounded-is-b` | IS-B | `Z1000` + 0.0005 → `Z1001` (`rounded`) |
| `okuma-10um` | Okuma, unit 10 µm | `Z1000` − 0.5 → `Z950`, `Z10.` − 0.5 → `Z-40.` |
| `okuma-expression` | Okuma, unit 1 mm | `X=V1+2`, `X=V2`, `Z=V3` left (`expression`); `X` as a diameter |
| `lathe-z-shift` | Fanuc lathe, none | `W` words (`incremental`), `G28 U0. W0.` (`machine-position`), the `W` allowance of `G71` (`data`; `G70`–`G76` carry roles since the P4a integration, Phase 4 plan §7 #305), the contour moved |
| `fanuc-multiply-g83` | Fanuc mill | multiply 2: `K3` of a `G81` left (`count`), `R` scaled with `Z`, a `G83` with its peck depth `Q1.` refused with its positions (`not-scaled`, M10 review), `I`/`J` of a `G2` not (only `Z` chosen), a `G91` `Z` scaled |
| `fanuc-arc-centres` | Fanuc mill | add to `X` and `Z`: the arc centres stay (incremental) |
| `fanuc-decimals` | Fanuc mill | divide 3 with three decimals, `Z-.5` keeps its style, each `rounded` |
| `fanuc-drilling` | Fanuc mill | `R` moved with `Z` in the start block and in a block under the cycle; a `G83` group refused for `Z#101` (`cycle-expression`, both blocks); a `G91` cycle block skipped; `G53`, `G28`; a `G68` frame; `G100` (`unknown-code`); `G65 P9001 Z5.` refused (`cycle-not-reviewed`, M10 review); `Z[#1+2.]` |
| `fanuc-selection-primed` | Fanuc mill, a selection with `preceding.nc` | the blocks of a `G81` started above the selection (`cycle-outside`); without the lines above, the run says so (`selection`, in the test) |
| `klartext-cycles` | Klartext | `Q203` of a definition called by `M99` moved; a definition called by `CYCL CALL POS` refused with it (`cycle-position`); `CYCL DEF 380` (a cycle the database lacks) and its call (`cycle-not-reviewed`); `Q203=+Q10` and its call (`cycle-expression`); `IZ` (`incremental`); `M91`; `BLK FORM` (`data`) |
| `klartext-pocket-cycles` | Klartext | (B1) `Q203` of cycle 251 moved with its `M99` call; cycle 254, whose pitch-circle centre `Q216`, `Q217` is a position of its own, refused with its `CYCL CALL` (`cycle-position`) |
| `klartext-modal-call` | Klartext | an `M89` modal call moved with its positions; `Q203=+0,5` keeps its comma; a `PLANE SPATIAL` frame until `PLANE RESET` |
| `sinumerik-cycle83` | Sinumerik milling | `CYCLE81`, `MCALL CYCLE83` with the trailing arguments at 0 moved; `_AMODE=1`, `_GMODE=1` (`cycle-mode`, with the `MCALL` positions); `RFP=R1` (`cycle-expression`); a call under `G91` moved |
| `sinumerik-cycle800` | Sinumerik milling | `CYCLE800()` closes; `CYCLE800(…)` and the blocks under it (`frame`) |
| `sinumerik-milling-cycles` | Sinumerik milling | (B1) `CYCLE61`, `POCKET3`, `SLOT1` refused for their points in the plane (`cycle-position`); `G601`, `G643` are known codes, so no `unknown-code-note`. (2026-10-12) `SLOT2` refused for its circle centre `_CPA`, `_CPO`, `CYCLE72` for its contour `_KNAME` (positions elsewhere); with no entry both were `cycle-not-reviewed` |
| `sinumerik-traori` | Sinumerik milling | an `A`/`C` move under `TRAORI` moved, the same move after `TRAFOOF` refused (`rotary-without-tcp`; "moves A", since C turns no Z); the first block, which ends at `A0 C0`, moved; `SUPA`; `Z=IC(10)` (`incremental`); `TRANS Z5` (`data`) |
| `sinumerik-diamof` | Sinumerik turning | +0.5 to `X` as a diameter: `DIAMON` words +0.5, `DIAMOF` words +0.25; `X=IC(2)` (`incremental`) |
| `sinumerik-mill-x-shift` | Sinumerik milling | (M10 review, NC-1) +1 to `X`: every `X` +1 (not 0.5), a `DIAMON` word +2, no "as a diameter" |
| `klartext-polar` | Klartext | (NC-2) +5 to `X`, `Y`, `Z`: the absolute pole `CC X+50 Y+50` moves with the `L` and `C` end points, `CC IX+10 IY+0` is left (`incremental`), a pole `CC X+Q1` is refused with the `LP` and `C` around it (`pole`) |
| `sinumerik-arc-geometry` | Sinumerik milling | (NC-3) +5 to `X`, `Y`, `Z`: `I=AC()`/`J=AC()` and the `CIP` point `I1=`/`J1=` moved with the end point, `I1=AC()` too, a `G91` `CIP` left whole, `Z=AC(3.25)` moved, `I=AC(R1)` and `I1=R2` refused (`arc-geometry`) |
| `fanuc-rotary-state` | Fanuc mill | (NC-4) +0.5 to `Z`: a `Z` before the first `B` and every `Z` while `B` stands at 90 or 85 refused, `Z` at `B0 C30` moved (C turns no Z), a block under `G43.4` moved, the retract after `G49` at `B30` refused |
| `fanuc-polar-g16` | Fanuc mill | (NC-5) +5 to `X`, `Y`: `G16` to `G15` is a frame; `G123` alone is listed once (`unknown-code-note`) |
| `fanuc-multiply-rule` | Fanuc mill | (CODE-8) multiply 2 on `X`, `Y`, `Z`: a `G91` block and a block before `G90` scaled, `G52` refused (`not-scaled`), the `G4` dwell `X` left (`data`) |
| `lathe-frames` | Fanuc lathe | (B1 fix NC, NC-02) − 0.5 on `Z`: the blocks under the turret mirror `G68` refused (`frame`), the block after `G69` moved, a `G68.1` rotation stays in force across a `G69` (its blocks refused, `frame`) until `G69.1` |
| `klartext-fk` | Klartext | (B1 fix NC, NC-03; Wave Y, T121) + 5 on `X`: `FPOL`, `FL`, `APPR`, `L` moved, and with every FK word classified the FK points `CCX`, `P1X`, `P2X` of `FC`, `FLT`, `FCT` too |
| `b4-lathe-cycle-values` | Fanuc lathe, none | (P4a review, NC-16) + 1 on `X` and `R`: the end points of `G74`, `G75`, `G76` and the `G71` contour moved; the relief `R` of `G74`/`G75`, the allowance and the taper `R` of `G76` and the words of `G71` left (`data`); the radius of a `G2` left too (`data`; v1.2.0 NCR-5: a shift never changes an arc radius) |
| `b4-lathe-cycle-multiply` | Fanuc lathe, none | (P4a review, NC-16) multiply 2 on `X`: both blocks of `G74`, `G75`, `G76` and `G71` refused (`not-scaled`), never scaled in part; the moves and the `G71` contour scaled, `G70` (block numbers only) not listed |

The machines of the IS-B and 1 mm cases are written so that they do not equal the profile's
default preset: the generator names an effective file by the machine's parameters alone,
so a machine golden equal to the defaults would share — and overwrite — the file of the
no-machine modal goldens.
