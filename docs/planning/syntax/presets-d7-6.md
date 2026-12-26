# Presets and small profiles (step D7.6): what they can rest on

The note for step D7.6 of the [plan for more dialects](../more-dialects.md#d76-presets-and-small-profiles). It is a decision paper, not a syntax reference: each item ends in **do it like this**, **do less** or **do not do it**, with the data that would be written. It was written before anything was built.

**(verify)** marks what the manuals leave open. Nothing here was tried on a machine, and no real program of any of these controls is available. All example lines are invented.

**How the code statements were checked.** "Tried" means that the TypeScript core of this branch (tokenizer, detection, channels, Renumber) was run on invented lines. "Read" means the source was read only. The Rust crate was not built, so everything about the commands in it is *read* and has to be run by the second reader. No test suite was run.

**Built on 2026-12-26** ([D7.6](../more-dialects.md#d76-presets-and-small-profiles)), and different from this paper in these places:

- **Archive names (§2.3):** the pattern given there would no longer find `%_N_10_0_MPF`, which the shipped preset finds. The one built takes the short form for one digit only and keeps every long form.
- **WFL (§2.2):** the pattern leaves out `EXTERN SYNC(INT)`, the declaration of the cycle.
- **DMG MORI (§2.4):** the shipped preset is corrected too: a channel named by a word is not known, and no longer an unknown channel. The programming manual allows a channel name or a variable in that place.
- **Mixed programs (§3.5):** a `G291` refuses the run only when a block stands behind it before the next `G290`; a `G291` above a selection counts.

- **Mixed programs, after the second reading:** blocks above the first `G290` of a program are an ISO part too, but only when one of them shows a mark that the Siemens language does not write (next point); a `G290` behind a block skip ends one only when its `G291` has the same skip level; a new program in the file ends one, and an ISO part with only a program end in it stops nothing. Detection asks where the codes stand instead of weighing them (`detect.yields`). The exact rules are in the [guide](../../user/dialects.md#sinumerik-in-iso-mode).
- **The marks of an ISO part above a `G290`:** a comment in round brackets, `O` with a number, `#`, a `G` number with decimals, `G4` with `X`, `U` or `P`, `M98` and `M99` with `P`, and the G numbers of the ISO tables (M12 153–155; L12 141–143) that are in no G group of the Siemens language (fundamentals 840D sl / 828D 2013, 494–517), each with a word it needs. Added after the third reading: `R` with a number and no `=` behind it, and `,C` or `,R` with a number. An R parameter always has `=`, a bracket, a comma or an operator behind its name (fundamentals 38–39, 483; job planning 2013, 19–21); in ISO mode `R` is an address with a value (M12 10, 24, 106) and the corner has a comma in front (M12 25–26). This covers `G74` with `R` and the cycles `G72` to `G89` with `R`, which left the data. One exception: MD10654 can name the corner radius `R` (default `RND`; M12 158); gEdit then refuses. The G numbers are data (`isoMarks` of the `G291` entry). They need the word because a builder can define a free G number as a macro; the 840D sl manual shows `G81` (BS.000504, p. 214). Left out for that reason: a number alone (`G80`, `G49`, `G20`, `G21`, `G98`, `G99`). Left out because both languages have them: `G70`, `G71`, `G74` (without `R`), `G75`, `G5`, `G33`, `G34`, `G53`, `G60` to `G64`. `G61` is ISO only, but stands alone. The example on p. 690 of that manual starts with its `G290` and has nothing above it; its ISO part is the one behind the `G291`. A program that starts in ISO mode and shows no mark cannot be told from a Siemens program and is read as one.
- **WFL, diameter (§2.2):** `TLCH4` switches `X1` too (chapter 13 p. 2, chapter 14 p. 2). The preset and the guide name both cycles.
- **Citizen (§1.6, question 1):** the owner decided on 2026-12-26 that there is no preset, only the text in the guide.

## The decisions

| Item | Decision | What would be written |
|---|---|---|
| 1a. Citizen Cincom | **Do less**: one channel preset for two groups, and only together with two small corrections (Renumber, Check Program) and a warning in the guide | [§1.6](#16-citizen-do-less) |
| 1b. Traub TX8i | **Do not do it** on the Fanuc lathe profile. It is a dialect of its own | A paragraph in the guide |
| 2a. WFL Millturn | **Do less**: no machine preset; one channel preset for the wait `SYNC(n)` | [§2.2](#22-wfl-millturn-do-less) |
| 2b. Index | **Do not do it**: what the manuals say is already shipped as `sinumerik-2channel-archive`. Two corrections to that preset | [§2.3](#23-index-do-not-do-it) |
| 2c. DMG MORI | **Do less**: no machine preset; one channel preset for the two-channel structure programs. The shipped presets give false reports on them | [§2.4](#24-dmg-mori-do-less) |
| 3. Sinumerik ISO dialect | **Do less** than a mode: a pair of detection rules (`G291` and `G290`) and the guide. The code entries and the warning exist already | [§3](#3-the-sinumerik-iso-dialect) |
| 4. Fagor 8070 | **Do not do it** until the programming manual is there (it arrived on 2026-12-26: [§4](#4-fagor-8070-milling)) | A paragraph in the guide; the list of what the manual has to settle ([§4](#4-fagor-8070-milling)) |

The plan expected no surprises. There are five:

1. The Citizen and Traub controls are less like a Fanuc lathe than the plan says. On Citizen the *structure* fits and some *codes* do not. On Traub the codes do not fit.
2. **Renumber writes a number in front of `$1`** (tried). After that gEdit no longer finds the groups. This happens today, with or without a preset.
3. **Check Program reports the second Citizen group as an error** (read): the first group ends with `%`, and gEdit takes everything behind a closing `%` as never read by the control. This too happens today.
4. **A DMG MORI structure program gives a false "unknown channel" report at every wait** with each of the shipped Sinumerik presets (tried with the plain one; the others have the same list).
5. **The guide promises too much for ISO programs in `.MPF` files.** Short ones open as Sinumerik (tried).

---

## 1. Citizen Cincom and Traub TX8i

### 1.1 Sources

Pages are PDF pages.

| Short | Source | Readable text |
|---|---|---|
| **3F7** | Citizen 3F7 instruction manual (A320, type VII), English, 868 pages | all of it. **The main source for Citizen** |
| **CS** | Citizen M432 type VIII, programming course, German 2012, 44 pages | all |
| CP | Citizen M432 programming manual, German, 524 pages | **only the pages on tool holders (from about 481)**. The programming chapters have no text in the knowledge base |
| CB | Citizen M432 operating manual, German, 515 pages | only from about 483 |
| **T18** | Traub TNL18P, programming TX8i-p, German 2011, 468 pages | all |
| **T65** | Traub TNX65, basics of programming, German, 54 pages | poor scan, in parts |

So the manual the plan names for Citizen, CP, cannot be used. What follows rests on the older 3F7 and the short course.

### 1.2 How the channels stand in one file

**Citizen.**

| Fact | Page |
|---|---|
| The parts are called axis control groups. The M432 has three, `$1` `$2` `$3`; the 3F7 has two | CS 19; 3F7 386, 388 |
| The program number stands first and once, then the groups | 3F7 624–625, 645–647 |
| Every group ends with `M02` and `%` | 3F7 388, 619–620, 625, 646 |
| A program goes to a card or out through the serial port as a text file, named by its number (`345.PRG` for `O345`), or all programs in one `ALL.PRG` | 3F7 209–212, 219 |
| Outside the control the text also has a `$0` part with machining data, with lines such as `#016=…` | 3F7 379, 518 |
| A transfer program on the PC can take the character behind `$` for the program number | 3F7 207 |

**What no page shows is a transferred file in full.** The samples print the groups side by side, in columns, or one group at a time with `$1` on a line of its own above the blocks (3F7 526–528). That `$1` stands alone on its line in the file, and that `$0` stands before `$1`, are conclusions, not statements **(verify)**.

**Traub.** The parts are called subsystems. `$1` and `$2` name them (T18 299–300), up to four on the TNX65 (T65 6–8). The control shows them as windows of the editor (T18 84–87); one program number covers all of them (T18 80–81). The pages on transfer (T18 381–387) never show the text of a file, so nothing says how, or whether, the subsystems follow each other in one file **(verify)**.

### 1.3 How the waits are written

**Citizen.** `!`, the number of the other group, `L` and an id from 0 to 799 or 900 to 999 (3F7 450). The id is the same in both groups: `!2 L5` in `$1` meets `!1 L5` in `$2` (CS 19). Counting up is advised, an id may be used again (CS 19). A wrong id leaves the group waiting (3F7 450). The forms `!L…`, `!1L…` and `!2L…` all exist (3F7 519–520, 609).

**But `!` is not the only wait.** The machining patterns `G600`, `G610`, `G620`, `G630`, `G650` and `G660` have to stand in all groups and wait for each other (3F7 388; CS 19–20). So do `G999` and `N999`, the last wait of the program (3F7 627, 646). In a subprogram called from outside the memory, `M1001` stands for `!1L1` (3F7 519–520). A check that counts `!` only knows a part of the waits.

**Traub.** `!` and the number of the other subsystem in a block of its own, with an optional block number: `N30 !2` (T18 301–303). There is **no id**: the marks meet in their order. Naming two partners in one block (`!2!3`) follows from an alarm text (T18 393). The manual disagrees with itself about a bare `!`: it is shown as a valid form (T18 301, 305), and alarms K135 and K182 reject a mark without a number (T18 392, 394) **(verify)**. `M992`, `M901` and `M939` also have to do with the subsystems (T18 43).

### 1.4 What the Fanuc lathe profile reads wrongly

"Wrongly" means gEdit takes the word for something else, not merely that it has no description.

**Citizen.**

| Written | On the machine | What gEdit makes of it |
|---|---|---|
| `T0300` | selects tool 3 and moves it to its place (3F7 403, 645–646) | an offset cancel: the tool is **missing** from the tool list |
| `T03` | uses offset 3 (3F7 403) | tool 3 |
| `S1=2500` `S2=2000` | speed of the main and the back spindle (3F7 449; the M432 course has `S3=` to `S5=` too) | speed 1 and speed 2, then `=` and a number (tried on the tokenizer). Scale Speed would scale the 1 and the 2 (read) |
| `M06` `M07` | main spindle collet closed, open (3F7 435–437) | tool change, coolant |
| `M08` `M09` | material checks (3F7 435–437). Coolant is `M52` `M53` | coolant on, off |
| `M10` `M11` | knock-out of the finished part (3F7 435–437) | no entry: not described, not wrong |
| `V` with a position | incremental `Y`, as `U` for `X` (3F7 385) | not a move, unless the machine is set to "U, W, V and H are incremental" (read) |
| `G43` `G44`, `G113`, `G114.1`, `G813`, `G814` | back spindle feed and synchronisation (CS 20) | `G43` and `G44`: tool length. The others: no entry |
| `X1` without a point | 0.001 mm (3F7 429–430) | the same, with the `is-b` number setting |

The rest is close to Fanuc: comments in round brackets (3F7 450–452), block skip `/1` to `/9` (3F7 526–527), most G codes as in system A (3F7 427–428), `G99` at power-on (3F7 434).

**Traub.** The differences are in the everyday codes, so no preset can mend them:

| Written | On the machine | Page (T18) |
|---|---|---|
| `G70` | a roughing cycle | 47 |
| `G82`, `G84` | tapping, deep-hole drilling | 48 |
| `G22` | a subprogram call | 47, 214–217 |
| `G59` | an additive shift | 48 |
| `G90` `G91` | only for `C` and `Y` | 48 |
| `G92` | a speed limit | 48 |
| `G94` `G95` | feed per minute, per revolution | 48, 95 |
| `G98` `G99` | feed correction | 48 |
| `G24` to `G27`, `G65`, `G66` | tool-change points, barrier points | 47 |
| `G97 V25 X10` | a speed from a cutting speed and a diameter: `X10` is **no move** | 91–93, 308 |
| `L1=20`, `Z-L4`, `XL2`, `F[L5*0.9]` | variables are `L`, not `#` | 218–224 |
| `G140 X=X1`, `G156 Z2=Z1` | couplings of axes | 304–306 |
| `M06` | calls a replacement tool | 38 |

A move of the program by Address Arithmetic would shift `X10` of a `G97` block (read). That alone rules out "Fanuc lathe plus a preset".

### 1.5 What the code does today

**Tokens (tried).** `$1` is an unknown sign and the number 1. `!2 L1` is an operator, the number 2 and `L1`. The Rust lexer is a mirror of the same rules (read). The highlighting has no error class: `$` stays uncoloured, `!` is coloured as an operator (read). So the plan's condition holds: `$1` and `!` lines are not flagged.

**Detection (tried).** A Citizen sample opens as Fanuc lathe under `.PRG`, `.NC` and `.txt`, 39 points against 37 for the next. The `$` lines do not pull it to Okuma.

**Channel settings (tried).** The existing fields express the Citizen structure: `sectionStart` for `$1`, `sectionEnd` for `$0`, a `regex` match with the id as `mark`, `partners` read from the line, and `whenAbsent` for the form without a group. Sections, partners, a missing mark and an unknown `$3` come out right. `samePartners` must stay **off**: a Citizen mark names only the other group, and with the option on every correct wait is reported (tried).

**Traub** could be expressed only as waits by count, and the bare `!` stays open.

**What the commands do with the sections.**

| Command | Behaviour |
|---|---|
| Tool List, the time estimate, Backplot | walk each channel on its own (read) |
| Check Program | does **not** walk each channel on its own; it uses the channel settings only for the wait lines. **A `%` between the groups gives a false error**: the first line of the second group is reported as standing after the closing `%`, "the control never reads it", once per run on the whole document (read) |
| Renumber | starts again only at a program start, so `$2` goes on counting. **It numbers the line `$1` too**: `N30 $1` (tried). With `$` in "skip lines that start with" it leaves the line alone, and the sections stay (tried) |
| Remove Block Numbers | repairs such a file: `N30 $1` becomes `$1` again (read) |

### 1.6 Citizen: do less

One preset on `fanuc-lathe`, for two groups. Not the three groups of the M432: its manual cannot be read, and the guide can say how to add `$3` to the list. It ships only **together with** two corrections. Without the first, a user who renumbers gets a program with no groups. Without the second, Check Program reports every correct program.

```json
{
  "id": "citizen-2group",
  "label": "Citizen Cincom, two groups in one program: a line $1 or $2 starts a group, $0 ends them (its lines belong to no group); waits !2 L1 / !1 L1 with an id (0 to 799, 900 to 999). Only the ! waits are read: the machining patterns G600 to G660, G999 and N999 wait too and are not counted, so 'all waits match' speaks of the ! marks only. The codes are read as Fanuc, and some mean something else on this control (T0300, M06 to M09, S1=): see the user guide. The three groups of an M432 need a third entry in the list",
  "source": "Citizen 3F7 instruction manual (A320): 12.8 queuing code (p. 449-450), $1/$2 and M02 with % at the end of each group (p. 388, 619-625, 645-647), $0 in an output file (p. 379, 518); M432 programming course 2012 (p. 19). That $1 stands alone on its line is a conclusion from the samples (p. 526-528); no page shows a whole file",
  "verify": true,
  "value": {
    "layout": "single-file",
    "list": [{ "id": "1", "name": "$1" }, { "id": "2", "name": "$2" }],
    "sectionStart": "^\\s*\\$(?<channel>[1-9])(?!\\d)",
    "sectionEnd": "^\\s*\\$0(?!\\d)",
    "syncMarks": [
      {
        "id": "queue",
        "label": "! with the other group and L with an id: both groups need the same id",
        "markValues": { "min": 0, "max": 999 },
        "match": { "kind": "regex", "pattern": "!\\s*[1-9]?\\s*L\\s*(?<mark>\\d{1,3})(?!\\d)" },
        "partners": { "kind": "line", "pattern": "!\\s*(?<channels>[1-9])\\s*L", "whenAbsent": { "kind": "all" } }
      }
    ],
    "stopsAndEndsWait": false
  }
}
```

It validates without a problem and its patterns are in the allowed subset (tried). The ids 800 to 899, which the control does not have, are not reported.

**Correction 1.** In `fanuc-lathe.json`, under `numbering`, so that Renumber leaves `$1` alone:

```json
"skipStartingWith": ["%", "O", "(", "$"]
```

This stands for every lathe with the Fanuc profile. No Fanuc lathe line starts with `$`, so nothing else changes.

**Correction 2.** In `program_checks.rs`: when the machine has channels in one file, a line that starts a section opens the tape again, so the closing `%` of one group does not end the whole file. The check itself stays for everything behind the last section's `%` that is no section start. This is a code change, small, and it touches only machines with such a layout.

**Tests.**

1. `channelPresets.test.ts`: the id in `GOLDEN`; the test "every Fanuc preset compares the whole partner set" must leave this preset out, with the reason (a mark names the other group only).
2. The same file, new: an invented program with header, `$0`, `$1`, `$2`. Sections; the two partners; a mark removed is *missing*; `!L1` names all; a commented mark is none; `$3` is an unknown channel; a correct program gives no finding.
3. `renumber.test.ts`: `$1` and `$2` keep their lines. It fails without the new default. The existing assertions on the default `% O (` that use the lathe profile change.
4. A Check Program test: two groups, each with `M02` and `%`, give no frame error with the preset; a move behind the last `%` still does. It fails without correction 2.
5. A tokens line for `$1` and `!2 L1` in `tests/fixtures/tokens/fanuc-lathe.json`, so that the crate and the core stay alike.

**Files.** `fanuc-lathe.json`, `program_checks.rs`, three test files, the tokens fixture, the resolved-profile goldens, the recorded cases that hold the lathe profile, `docs/user/channels.md`, `docs/user/dialects.md`, `CHANGELOG.md`. Size S to M.

**Risk for the eleven dialects.** The preset: none, it is offered and never applied by itself. The Renumber default: Fanuc lathe only. The Check Program change: machines with channels in one file, so also the Okuma two-turret and the Sinumerik archive layout; their recorded cases must not change.

**A second reader runs:** Tool List, Statistics and Time, and Check Program on an invented two-group program, with and without the preset; Scale Speed on `S1=2500` (does it change the 1?); Split into Channel Documents and Merge back (the header, `$0` and the `%` lines must survive).

### 1.7 Traub: do not do it

Three reasons, each enough alone: no page shows how the subsystems stand in a file; the manual contradicts itself on the bare `!`; and the profile below the preset would misread everyday codes (§1.4). A preset would invite users to run commands that change numbers on such a program. If Traub is wanted, it is a lathe profile of its own with its own code file, from T18, size M to L, and it needs one real program to settle the file form.

### 1.8 What the guide may say

In "Other controls":

> **Citizen Cincom.** gEdit has no Citizen dialect. The program opens as a Fanuc lathe program. A channel preset shows the groups `$1` and `$2` and pairs the `!` waits. Some codes mean something else than on Fanuc: `T0300` selects tool 3 (the tool list leaves it out), `M06` to `M09` move the collet and check the material, and `S1=` is the speed of the main spindle. Do not trust the tool list and the code help on these.
>
> **Traub (TX8i).** Do not let gEdit transform or compute such a program. It looks like Fanuc, but many common codes (`G59`, `G70`, `G84`, `G92`, `G94`, `G95`) mean something else, and `L` is a variable.

---

## 2. WFL, Index and DMG MORI on Sinumerik

### 2.1 The settings there are

From `machineParams` in `sinumerik.json` and `sinumerik-mill.json` (the second inherits what it does not name), and the machine form in `docs/user/machines.md`.

| Setting | Meaning | Default, turning / milling |
|---|---|---|
| Number input | how a number without a point is read. One choice: as written | as written |
| Units | millimetres or inches at power-on | mm |
| Diameter | is `X` a diameter when the program starts | on / off |
| Power-on modes | feed, plane, distance | `G95` `G18` `G90` / `G94` `G17` `G90` |
| Tool change | `T` changes the tool, or `M6` loads it | `T` / `M6` |
| Counter spindle | does `Y` change its sign with the `Z` mirror | yes |
| Channels | layout, file names, waits | off. Four presets: files tied by hand, one archive file, `_C1` file names, tagged sections |
| Extra axes | axis names of more than one letter (`AA=90`) | none |
| Builder codes | G codes the builder added (`G810-G829`) | none |

Motion limits and speed limits belong to one machine. A builder's preset must never carry them.

### 2.2 WFL Millturn: do less

**Manuals.** 115 documents, almost all German: the programming manual for the 840D in chapters (2003 to 2004), the cycles chapters, the operating manual, technical notes. "K01" means chapter 1.

| Setting | What the manual says | Fits a preset? |
|---|---|---|
| Diameter | `DIAMON` is chosen by itself for turning and `DIAMOF` for milling (K01 4–5). The tool change cycle `TLCH1` does it: `X1` is a diameter after a turning tool, a radius after any other (K10 5–7) | **No.** It changes with the tool, inside the builder's cycle. Either value of the setting is wrong for half of the program |
| Tool change | a cycle with the name of the tool, `TLCH1("DRILL30",-90)`, with `TLPREP1` before it (K10 3–7); `TLCH2` for the lower turret (K11 1–2) | **No.** The setting knows `T` and `M6` only |
| Numbers | whole numbers need no point (K01 5) | already the default |
| Channels | the wait is the builder's cycle `SYNC(n)`, `n` from 0 to 99; channel 1 waits until channel 2 calls it with the same number (K15 11). The sample has one program per channel, named `100` and `200` (K21 27–28, 44–45). Names are free (K01 6), so there is no file-name rule | **Yes: the wait** |
| Channels, one slide | `MCSTART2` and `MCTAILST2` start work in channel 2 from channel 1; the control writes that program itself (K20 3–6) | No |
| Extra axes | `X1` `Z1` `Y1` `B1` `C1`, on slide 2 `X2` `Z2` (K21 27–28, 44–45): a letter and a number | not needed |

The diameter line is also a **warning about today**. In the sample for the double-spindle machine `DIAMOF` is written before each retract, and nothing is written before the next turning tool: `TLCH1` switches to diameters by itself (K21 28–30, for example N175, N195, N225). gEdit does not see that switch. After the first `DIAMOF` it reads every turned diameter as a radius (read; no run on such a program). The guide should say it.

The user guide already teaches the wait with an invented name (`SYNC_C(3)`, in "A builder's own cycle"). WFL's cycle is the real case and is documented, so a preset is honest:

```json
{
  "id": "sinumerik-wfl-sync",
  "label": "WFL Millturn, two channels, one program per channel (tie the files together by hand): the cycle SYNC(n) waits for the same number (0 to 99) in the other channel. Only the waits: gEdit does not read the tool change TLCH1 and does not know that it switches X1 between diameter and radius",
  "source": "WFL Millturn programming manual, Sinumerik 840D: chapter 15 section 7, SYNC (07/2004, p. 11); chapter 21, sample for a machine with two spindles (07/2003, p. 25-28, 44-45)",
  "verify": true,
  "value": {
    "layout": "multi-file",
    "list": [{ "id": "1", "name": "Channel 1" }, { "id": "2", "name": "Channel 2" }],
    "syncMarks": [
      {
        "id": "sync",
        "label": "SYNC(n): both channels need the same number",
        "markValues": { "min": 0, "max": 99 },
        "match": { "kind": "regex", "pattern": "\\bSYNC\\s*\\(\\s*(?<mark>\\w+)\\s*\\)" },
        "partners": { "kind": "all" }
      }
    ],
    "stopsAndEndsWait": false
  }
}
```

Tried: it validates; `sync(1)` and `SYNC(2)` are both read; a correct pair gives no finding, a missing one is reported.

### 2.3 Index: do not do it

**Manuals.** Manual programming for the C200-4D (2005, 224 pages, "I05"), the R200 (2019, 158 pages, "I19") and the G200.2 part 2 (2019, "IG"); the book on the counter spindle (DIE036DE, "IC"); an English 840D manual (2001) and several smaller ones.

| Setting | What the manual says | Result |
|---|---|---|
| Channels, layout | the main program of channel 1 is `%_N_1_0_MPF`, of channel 2 `%_N_2_0_MPF`; the builder asks for this numbering (I05 9–10; I19 10–12) | **shipped**: `sinumerik-2channel-archive` reads exactly this |
| Channels, waits | `WAITM(mark, channels)`, the same line in every channel (I19 16; I05 14; IG 5–6) | **shipped** |
| Tool change | `T1 D1` changes the turret (I19 17–18); milling spindles use a cycle | the default |
| Diameter | the table says a radius with `DIAMOF`, "see the machine builder" (I05 54; I19 50). It does not say what an Index machine starts with. The first block, `L100`, sets the starting state (I19 13) | nothing to write |
| Counter spindle | the cycle `L130` mirrors `Z` **and** `Y`, on some tool carriers neither (IC 92) | agrees with the default |

So a preset with the name Index would only repeat a shipped one. Two corrections to `sinumerik-2channel-archive` come out of it, for every user of that preset:

1. **The label is wrong for these machines.** It calls `%_N_1_7_MPF` "tool data and the like". In the Index numbering this is the bar program of channel 1 (I05 9; I19 10–11). Better: "the archive's other sections (such as `%_N_1_7_MPF`) belong to no channel".
2. **The short names are allowed too**: `%_N_1_MPF` for `%_N_1_0_MPF` (I05 9; for channel 2 also I19 10–11). The preset finds no section in such a file (tried). This pair reads both forms (tried), and leaves names such as `%_N_1000_MPF` alone:

```json
"sectionStart": "^%_N_(?<channel>\\d)(?:_0)?_MPF\\b",
"sectionEnd": "^%_N_(?!\\d(?:_0)?_MPF\\b)"
```

The marks the builder leaves free differ by book: 1 to 90 (I05 14) and 1 to 89 (I19 16). The preset's range, 0 to 99, is the control's and stays.

The guide may add one sentence to the row of that preset: "Index numbers its programs this way."

### 2.4 DMG MORI: do less

**Manuals.** Training books for the GMX and CTX TC with 840D (2010, 204 pages, "D10") and for CTX and NTX with Operate (2018, 213 pages, "D18"); structure programming, parts 1 and 2 (2016, "S1", "S2", poor scans); the DMU, DMC and DMF training book (2016, 152 pages, "DM"); CTX and GMX technology programming (2015) and an M code list, both builder's M codes and cycles.

| Setting | What the manual says | Result |
|---|---|---|
| Diameter, lathes | `DIAMON` is the builder's basic setting (D10 12; D18 65–66) | the default |
| Tool change, lathes | `T1` or `T="NAME"`, then the cycle `TC(…)` (D10 22, 52, 89–90) | the default (`T`) is close: gEdit counts the tool at `T` |
| Tool change, mills | `T="NAME" M6 D1` in one block (DM 52, 72–73) | the default (`M6`) |
| Counter spindle | the second work offset mirrors `Z` (D18 51–56); nothing about `Y` | nothing to write |
| Channels, names | the main programs are `1000.MPF` for channel 1 and `2000.MPF` for channel 2 (D10 119–120, 201–202; S1 109–111). With other equipment the numbers can differ (D10 119) | **a file-name rule** |
| Channels, waits | `WAITM(2,WAIT_K1,WAIT_K2)`: the channels are named by words (D10 120–124, 131–148; D18 104–105; S2 84–90) | **the shipped presets do not know the words** |

The last line is a fault a user can meet today: with the shipped preset `sinumerik-2channel` every such wait is reported as naming an unknown channel (tried). The user guide mentions `WAIT_K1` as an example for "Also written as", so the field exists; no preset fills it. That `WAIT_K1` means channel 1 follows from the samples, no page defines it **(verify)**.

A **machine** preset has nothing to say that the defaults do not say. A **channel** preset has:

```json
{
  "id": "sinumerik-dmg-structure",
  "label": "DMG MORI structure programs, two channels: 1000.MPF is channel 1, 2000.MPF is channel 2, both in the folder of the workpiece; WAITM names the channels as WAIT_K1 and WAIT_K2; waits as in 'Two channels, one program per channel'. Waits inside the subprograms (L1039, L2039 and the like) are not compared",
  "source": "DMG MORI training book GMX / CTX TC, Sinumerik 840D (2010): program names p. 119-120 and 201-202, WAITM with WAIT_K1 and WAIT_K2 p. 120-148; CTX/NTX training book, Sinumerik Operate (2018) p. 101-105",
  "verify": true,
  "value": {
    "layout": "multi-file",
    "list": [
      { "id": "1", "name": "Channel 1", "aliases": ["WAIT_K1"] },
      { "id": "2", "name": "Channel 2", "aliases": ["WAIT_K2"] }
    ],
    "fileName": "^(?<channel>[12])(?<stem>000)\\.MPF$",
    "syncMarks": [
      {
        "id": "waitm",
        "label": "WAITM / WAITMC: wait for a mark number (0 to 99) in the channels listed",
        "markValues": { "min": 0, "max": 99 },
        "match": { "kind": "regex", "pattern": "\\bWAITMC?\\s*\\(\\s*(?<mark>[^,)\\s]+)" },
        "partners": { "kind": "line", "pattern": "\\bWAITMC?\\s*\\(\\s*[^,)\\s]+\\s*,(?<channels>[^)]*)\\)", "decode": "split", "separator": "," }
      },
      {
        "id": "setm",
        "label": "SETM: sets a mark without waiting; it answers a WAITM of that mark in another channel",
        "blocking": false,
        "answers": true,
        "match": { "kind": "regex", "pattern": "\\bSETM\\s*\\((?<mark>[^)]*)\\)" },
        "markSeparator": ",",
        "partners": { "kind": "all" }
      },
      {
        "id": "clearm",
        "label": "CLEARM: clears a mark without waiting; it answers nothing",
        "blocking": false,
        "match": { "kind": "regex", "pattern": "\\bCLEARM\\s*\\((?<mark>[^)]*)\\)" },
        "markSeparator": ",",
        "partners": { "kind": "all" }
      }
    ],
    "stopsAndEndsWait": false
  }
}
```

The three rules are those of `sinumerik-2channel`, unchanged. The group `stem` is needed by the validator; here it is the fixed `000`, so the two files of one folder belong together. Tried: it validates; both files find their channel; a correct pair gives no finding, a missing wait is reported; `2101.SPF` is no channel file.

### 2.5 Tests, files, risk

- `channelPresets.test.ts`: the two ids in `SIEMENS` (both Sinumerik profiles list them, by inheritance); the test that expects three rules per Sinumerik preset (`[false, false, false]`) needs its own line for the WFL preset, which has one. New cases: `SYNC` upper and lower case, a mark over 99, `SYNC` in a comment; `WAIT_K1` resolves with the new preset and does not with the old one; `%_N_1_MPF` next to `%_N_1_0_MPF`.
- Files: `sinumerik.json`, the test file, the resolved-profile goldens and recorded cases of both Sinumerik profiles, the preset table in `docs/user/channels.md`, `CHANGELOG.md`. Size S for all of §2 together.
- Risk for the eleven dialects: none for the two new presets. The two corrections change a shipped preset: a machine that already copied it keeps its old patterns.
- A second reader runs: Split, Merge and Save Channel Files with the DMG names (the rule must give `1000.MPF` and `2000.MPF` back, and the split's own naming may not like a fixed stem); the Tool List and Backplot on an invented WFL program with `TLCH1` and no `DIAMOF`; the machine page with six Sinumerik presets.
- The docs may name WFL, Index and DMG MORI only for channels: "gEdit has no machine preset for these builders; their cycles and M codes are not described."

---

## 3. The Sinumerik ISO dialect

### 3.1 Sources

| Short | Source |
|---|---|
| **M12** / **M09** | Programming manual ISO milling, 840D sl and 828D, German 2012 / with 802D sl, 2009 |
| **L12** | Programming manual ISO turning, 840D sl and 828D, German 2012 |
| **N19** | Programming manual NC programming, 840D sl, SW 4.92, German 2019 |

### 3.2 What such a file looks like

| Fact | Page |
|---|---|
| Machine data can make the ISO mode the control's default. It then starts up in it | M12 7; M09 7; L12 7; N19 1025 |
| So a program in ISO mode **needs no `G291` at all**, and nothing in the text says it is one | follows |
| `G291` switches to ISO, `G290` back. Each stands alone in its block | M12 8; L12 8; N19 1025 |
| Tool, tool offsets and work offsets stay as they are across the switch | M12 8; L12 8 |
| In ISO mode no Siemens G codes; never both languages in one block | M12 7; L12 7 |
| ISO milling and ISO turning are chosen by machine data, not by a code | M12 7; L12 155 |
| The mode belongs to a channel: one channel can run ISO and another Siemens | N19 1025–1026 |
| A program may switch back and forth: Siemens settings, `G291`, then ISO moves | N19 1026 |
| A macro without `PROC` in its first line runs in ISO mode; with `PROC` it switches to Siemens by itself. One without `PROC` can switch with `G290` to read its arguments and back with `G291` | M12 136–137; L12 120, 124–125 |
| `ISOCALL` runs an ISO program from a Siemens program; at its end the mode goes back | N19 544 |
| Header lines `_N_…_MPF` and `_SPF` come with ISO programs too | M12 137; L12 125 |

One contradiction inside a manual: the page on macros called by a G code gives `G290` as the ISO mode (M12 138), against M12 8 and every other page. It is a misprint; `G291` is the ISO mode.

**What differs from Fanuc in ISO mode:**

| Point | In ISO mode | The Fanuc profiles |
|---|---|---|
| Comments | round brackets, also nested, **and** everything behind `;` (M12 10; L12 11) | brackets only. **Text behind `;` is read as code** (tried on the tokenizer: `;` is an operator) |
| Block skip | also in the middle of a block; `/` is level 0, `/1` another level (M12 11; L12 12) | `/` is `/1` |
| Numbers without a point | machine data: as written (default) or in increments (L12 156–157; tables M12 9–10) | the default is increments. The setting exists: a machine with **As written** numbers |
| G-code system, turning | A, B or C by machine data, **default B** (L12 9, 155) | default A. A machine can choose B; there is no C |
| Digits of the offset in `T` | machine data, default 2 (L12 157) | the same |

### 3.3 What gEdit has already

- `G290` and `G291` **are** code entries in `sinumerik.json`, with `sets.language`, and the milling profile inherits them. The plan's third point is done.
- Check Program **warns** at the first `G291`: from here the control reads its ISO dialect, and the checks read the program as written for this profile (row *Control language*; described in the user guide).
- No other command knows the switch (read: `sets.language` is used in `program_checks.rs` only). Behind `G291` the position commands go on reading ISO blocks as Siemens.
- The guide says to read ISO programs with a Fanuc profile.

### 3.4 Which profile a file opens with

Tried with invented programs. Points are Fanuc mill / Fanuc lathe / Sinumerik / Sinumerik milling.

| Program | Points | Opens as |
|---|---|---|
| ISO milling, one tool, `.MPF` | 12 / 8 / 14 / 17 | **Sinumerik milling** |
| ISO milling, four tools, `.MPF` | 42 / 26 / 26 / 35 | Fanuc mill |
| The same in `.txt`, or with `O0010` | 42 / 26 / 18 / 27, 47 / 31 / 26 / 35 | Fanuc mill |
| ISO turning, short, `.MPF` | 6 / 11 / 17 / 14 | **Sinumerik** |
| The same with `G291` in front | 7 / 12 / 18 / 15 | **Sinumerik** |
| Any with a `%_N_…_MPF` header | over 5,000 for Sinumerik | Sinumerik |
| Mixed, as in N19 1026 with a swivel cycle | 11 / 11 / 20 / 23 | Sinumerik milling |

The extension `.MPF` alone gives Sinumerik 8 points, so **short** ISO programs open wrongly. The guide's sentence "its content usually takes it there by itself, even as an `.MPF` file" is true for longer programs only.

### 3.5 The decision: do less than a mode

**One file cannot be read under two dialects.** The document has one profile, and comments, numbers and codes all hang on it. So:

| File | Opens as | Honest behaviour |
|---|---|---|
| ISO from start to end | a Fanuc profile | right, with a machine set for the points of §3.2 |
| ISO, with `G291` at the start | a Fanuc profile, by the new rule | the same |
| Mixed | Sinumerik | the Siemens part is right, the ISO part is not. Check Program says so at `G291` |

**Detection: do it like this.** A rule for `G291` alone would send mixed programs to Fanuc, where nothing warns. So the rules come as a **pair of equal weight**. A program with `G291` only gains for Fanuc; one with both codes gains for both, and the rest of the text decides as before.

In `fanuc-gcode.json`, `haas.json`, `mazak.json`, `brother.json` and `fanuc-lathe.json`, `detect.content`:

```json
{ "pattern": "^\\s*(?:N\\d+\\s*)?G291\\s*(?:[;(].*)?$", "weight": 12 }
```

In `sinumerik.json` and `sinumerik-mill.json`:

```json
{ "pattern": "^\\s*(?:N\\d+\\s*)?G290\\s*(?:[;(].*)?$", "weight": 12 }
```

The weight is the 8 points of the extension and a margin. A profile's own list replaces its parent's, so the first rule has to be written into each of the five; the children repeat all rules of the Fanuc mill today, and a tie between them stays a tie. The codes have to stand alone in their block, as the manuals demand. That also keeps the `G290` turning cycle of the Mazak lists ([syntax-mazak.md](syntax-mazak.md)) and the `G291` of Heidenhain DIN/ISO out, which carry words.

**Safe? Yes.**

- No line in the 344 files under `tests/fixtures/nc/` and `tests/fixtures/templates/` (308,692 lines, line breaks inside JSON strings counted) has `G290` or `G291`, alone or with other words.
- The 100 program files among them open with the same profile before and after the change.
- In the other fixture folders `G291` stands in two Check Program inputs, where the test names the profile.
- With the rules, the short turning program with `G291` opens as Fanuc lathe (18 / 23 / 18 / 15); the mixed one stays Sinumerik milling (33 / 33 / 42 / 45); every program with a Siemens header stays Sinumerik.

**What the rules cannot do:** the short ISO program **without** `G291` still opens as Sinumerik. Nothing in its text proves the mode. The user changes the dialect by hand, and gEdit remembers it for that file.

**Code entries: no change.** They do **not** go into the Fanuc files, for two reasons. Haas, Mazak and Brother inherit those files, and `G290` is a turning cycle in the Mazak lists. And Check Program would then warn at `G291` on a Fanuc profile, exactly where the reading is right; it would have to warn at `G290` instead, which is a code change. Without entries the two codes have no help on a Fanuc profile. That is a gap, not a wrong statement.

**Refuse the position commands behind the switch?** Not for a *part* of a program: a mirrored or shifted program whose second half stays as written is worse than one left alone. If gEdit refuses, it refuses the **whole run**: on a Sinumerik profile, when the range holds a `G291` outside a comment, the commands of `POSITION_COMMANDS` answer "This program switches to the ISO dialect at line n; gEdit reads positions in Siemens language only." That is a small change in the crate (`run.rs`, next to the refusal for dialects whose positions are not read), with one test per command, size S. It is **recommended, but not part of a preset step**; the owner decides (question 6). Until then the warning and the guide carry it.

### 3.6 Tests, files, risk

- `detect` tests: the rows of §3.4 with and without the rules; a Mazak `G290 X40. Z-20.` moves nothing; `G291` with a comment behind it counts, inside a comment it does not. New expected files only if a fixture with the code is added under `tests/fixtures/nc/`.
- Files: seven profiles, detection tests, the resolved-profile goldens (also of the children), recorded cases, two pages of the guide, `CHANGELOG.md`. Size S.
- Risk for the eleven dialects: none by content of the fixtures; every profile file that changes changes its golden.
- A second reader runs: detection with the final merged lists (parent and child); Check Program on the mixed program (one warning, at the first `G291`); Mirror and Address Arithmetic on the mixed program under Sinumerik, to see what happens to the ISO part today.

### 3.7 What the guide may say

Replace the sentence in "Milling on Sinumerik", and add to "Other controls":

> **Sinumerik in ISO mode.** A Siemens control can be set to read Fanuc-style code. Such a program is Fanuc code: open it with the Fanuc mill or the Fanuc lathe dialect. gEdit can only recognise it by its content. A short program in an `.MPF` file, or one with a `%_N_…` header, opens as Sinumerik; set the dialect by hand.
>
> Give it a machine: numbers **As written** (the usual setting of these controls, not the Fanuc default), and for turning **G-code system B**, unless your machine is set otherwise. gEdit has no system C. A comment behind `;` is not known on the Fanuc dialects and is read as code; use brackets, or take these comments out before you run a command.
>
> A program that switches between the two languages with `G290` and `G291` is never read right as a whole. Open it as Sinumerik: the Siemens part is right, and Check Program tells you where the ISO part starts. Do not mirror, rotate, shift or scale such a program with gEdit.

---

## 4. Fagor 8070 milling

> **Overtaken on 2026-12-26.** The programming manual of the CNC 8065 arrived. It settles the points
> of §4.3 and the language now has a note of its own, [syntax-fagor.md](syntax-fagor.md), and a first
> version of a dialect ([D7.7](../more-dialects.md#d77-the-manuals-of-2026-12-26)). This section stays as
> the record of what was known before; its verdict "do not do it" and the guide text in it are no
> longer valid.

### 4.1 Sources

| Short | Source |
|---|---|
| **Q** | Quick guide, English (software 03.1x, 0706), 44 pages |
| **C** | Milling canned cycles, English (0809), 166 pages |
| **E** | Error solutions, English (0804), 162 pages |
| **X** | Milling examples, English, 102 pages |
| – | A manual for the servo drives. Nothing on programs |

There is **no programming manual**. Q, C and E send the reader to it for the rules of the language.

### 4.2 What can be stated with a page

- **The G codes**, with modal, default and history columns: Q 13–15 (`G56` is missing in the text, probably lost in reading). **The M codes** of the control: Q 15. `M8` appears only in examples (C 21). `F`, `S`, `T`, `D`: Q 16.
- **The cycles** `G81` to `G88`, `G80`, `G98`, `G99` with their words: C 11–38; Q 17–19. `Z` is the reference plane, **`I` is the depth**, `K` a dwell in seconds. `G83` takes `I` as the peck and `J` as the number of pecks (C 26). Cycles are modal and run again on each move; `NR3` repeats, `NR0` moves without the cycle (C 13). A move may stand before the cycle in the same block: `G99 G1 X60 Y0 G81 Z2 I-20` (C 15). Multiple machining `G160` to `G165`: Q 34–36.
- **The names** of the `#` statements (Q 37–40) and the `$` flow words (Q 40–41); operators and functions (Q 41).
- **Pieces of the syntax, from the alarm texts:** `/` only at the start of a line (E 51); `%` only as the first character of a main or local program name (E 25, 30, 65), with nothing behind the name (E 143); a jump goes to a label in brackets or to `N` and a number (E 21–22, 42); variables begin with `V.` (E 63, 147); subprograms are called with `L`, `LL`, `#CALL`, `#PCALL`, `#MCALL` and `G180` to `G189` (E 60).
- **From the examples:** labels with and without words behind them (`N1:`, `N1:G91 Z-5`), `#RPT[N1,N2,3]`, `T4D1`, parameters `P100`, `XP120` (X 59–62, 77–97).

Two places where E contradicts itself: a subprogram name may have 63 (E 30) or 14 characters (E 140); a block takes 14 M codes from version 2.00 (E 47–48) or 7 (E 144, while editing).

### 4.3 What cannot be stated

| Open | Why it matters |
|---|---|
| **The comment inside a line.** Only the block `#COMMENT BEGIN` … `#COMMENT END` is documented (Q 40; E 35). The text of alarm 8203 (E 139, found later) asks for `(` and `)` around a comment; no page gives the rule | Everything gEdit does begins with leaving comments out. With the wrong sign it reads text as code, or removes code as text |
| What a number without a point means | Examples write `X60` and `Z-5` as plain millimetres; no page gives the rule |
| How statements are written: brackets, separators, several in a line | the tokens, Renumber (a jump and `#RPT` name blocks), Remove Spaces |
| The variables behind `V.` | no help, no check |
| The subprogram heading, the end codes in full, the file extensions | program frames, detection |
| The words of every G code outside the cycles | the help would be one line per code |

### 4.4 Which family it would be

**Not the Fanuc one.** The first hundred G codes look alike and are not (all Q 13–15):

| Code | Fagor 8070 | Fanuc mill |
|---|---|---|
| `G05` `G07` `G50` `G60` `G61` | how corners are taken | other meanings (`G50` scaling off) |
| `G06` `G08` `G09` | arc centre as a position, tangent arc, arc through three points | other meanings (`G09` exact stop) |
| `G10` to `G14` | mirror images | `G10` data input |
| `G20` | choice of the plane | inches |
| `G30` | polar origin | second reference point |
| `G36` to `G39` | rounding, tangential entry and exit, chamfer | other meanings |
| `G53` | takes the work offset away | machine coordinates |
| `G72` | scaling | – |
| `G73` | **rotation** | **deep-hole drilling** |
| `G74` | reference point search | left-hand tapping |
| `G92` | coordinate preset | the same in part |
| `G81` … | `Z` is the plane, `I` the depth | `R` is the plane, `Z` the depth |

As a child of the Fanuc mill nearly every entry would have to be replaced, and the cycle reading as well. It would be a family of its own.

Today such a program opens as Fanuc mill (`.nc`) or as Sinumerik milling (`.txt`) (tried on an invented program). `G73 Q90` then reads as drilling, and `Z` of a cycle as its depth.

### 4.5 The decision: do not do it yet

The model would be Heidenhain DIN/ISO: `syntax.positionsUnread` makes every position command refuse, `keepUnreadBlocks` leaves blocks alone that hold unread text, the code list gives the help. That cut would be right **if gEdit could read the text**. On that dialect the language itself is known from the manual; only the positions are left out. Here the first thing, the comment, is not known. The commands that would still run (Remove Comments, Renumber, Insert and Remove Spaces, Scale Feed, Check Program) are the ones that need the comment, the jumps and the statements.

"Highlighted without help" is not harmless either: colours tell the user that gEdit understands a line. And a dialect in the list, with detection that would send files to it, promises more than a code list.

**Recommendation:** wait for the programming manual. Then a first version on the Heidenhain DIN/ISO pattern, size M: a family of its own, profile, code file from Q and C, about the checklist of the plan's "what adding a dialect touches". The manual has to settle, in this order: the comment sign; the number without a point; the form of `#` and `$` statements; jumps, labels and `#RPT`; the program and subprogram headings; the file extensions; the end codes. One real program should confirm them.

**Exact data now:** none. **Risk for the eleven dialects:** none. **A second reader runs:** nothing; he reads Q 13–15 and E 51 against §4.2.

If the owner wants something before that, the smallest honest piece is a **code file of the user's own kind** and not a dialect; but a user would have to lay it over the Fanuc mill, with the wrong cycle reading below it. That is not recommended.

### 4.6 What the guide may say

In "Other controls", in the manner of the Hurco BNC paragraph:

> **Fagor 8070.** gEdit has no Fagor dialect. The program opens as Fanuc or Sinumerik because many words look alike, but the meanings differ: `G73` is a rotation and no drilling cycle, `G20` chooses the plane, and in `G81` to `G86` `Z` is the reference plane and `I` the depth. You can edit such a program. Do not let gEdit transform, scale or compute it, and do not trust the code help.

---

## 5. Order and size

| Piece | Size | Depends on |
|---|---|---|
| The guide paragraphs for Citizen, Traub, Sinumerik ISO and Fagor | S | nothing. Worth doing first: they are true today |
| `$` in the Renumber default of the Fanuc lathe; the section start behind a closing `%` in Check Program | S | nothing |
| The DMG MORI and WFL channel presets, the two corrections to the archive preset | S | nothing |
| The pair of detection rules `G291` / `G290` | S | nothing |
| The Citizen preset | S | both corrections of the line above |
| Whole-run refusal at `G291` | S | the owner's yes |
| Traub, Fagor | M to L each | a real program; the Fagor programming manual |

## 6. Questions for the owner

1. **Citizen:** ship the preset although the tool list is wrong for `T0300`, or only show the settings as an example in the channel guide? This paper says ship, with the label as written.
2. **Citizen and Traub:** can anyone get one program file as it leaves the machine or the post? It settles how `$1` stands in the file. Two or three lines with invented numbers are enough.
3. **WFL:** the diameter switch inside `TLCH1` makes gEdit read `X1` wrongly in every program that relies on it (diameters as radii, or the other way round). Is a warning wanted, or is WFL rare enough for a line in the guide?
4. **Builders' names in preset labels:** the Fanuc lathe has them already (Nakamura-Tome, Star). Fine for Citizen, WFL and DMG MORI too?
5. **DMG MORI:** the names `1000.MPF` and `2000.MPF` come from training books. Are they what posts write?
6. **Mixed Sinumerik programs:** refuse the position commands for the whole run when the program holds a `G291`?
7. **Fagor:** can the programming manual of the 8070 be found? If nobody asks for this control, take it off the plan. Answered on 2026-12-26: the 8065 manual arrived.
