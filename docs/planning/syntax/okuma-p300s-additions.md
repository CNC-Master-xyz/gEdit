# Okuma OSP-P300S: what two small manuals add to the lathe dialect

> **Status, 2026-12-26: built.** Parts A, B and C of section 4 are done; [section 6](#6-what-was-built) says how, with the pages behind it. Where section 6 and an earlier section differ, section 6 is right. Sections 1 to 5 stay as they were written before the work.

A decision paper for `okuma-osp`. All example lines are invented, and nothing was tried on a machine. **(verify)** marks what the sources leave open.

**Verdict in short:** the tool magazine manual shows a real gap. On a lathe with a tool changer the tool list found no tool, and in a program that also has plain `T` words it gave the feeds to the wrong tool. A small profile change closes it. The DNC manual adds only guide text.

## Sources

| Short | Document | Covers |
| --- | --- | --- |
| **TM** | 6226-E (LE61-621-R1), Feb. 2013, 61 PDF pages | OSP-P300S, MacTurn 250/350 with the 80/120-tool magazine |
| **DNC** | 5885-E (LE32-153-R1), Nov. 2011, 38 PDF pages | OSP-P300S/P300L, DNC-T3 and DNC-DT |
| **PG** | LG33-019-R22, 2020, German | OSP-P300 programming manual, for comparison only |
| **OP** | LG32-163-R10, 2017, German | OSP-P300 MacTurn/Multus operation manual, for comparison only |

Page numbers are PDF pages. The example programs and flowcharts of TM (p. 45–50, 55–58) are pictures; they were read from the pages, not from the text extract.

**Both new manuals are for lathe and multitasking controls (P300S, P300L). Neither gives a programming language for the OSP-P300 machining centre.** That dialect still has no P300 source.

## 1. What the manuals define

"Missing" means: no entry in `src/lib/data/codes/okuma.json`. No code or word of the shipped file has the wrong meaning; the two points that do not fit are in section 2.

### Tool change words (TM)

The control has two modes, chosen by a parameter: **TL mode** (the older one; tool numbers 1–96, or 1–200 with 200 tool management groups) and **TD mode** (tool numbers 1–9999) (TM p. 5).

| Word | Meaning | TM page | Shipped code file |
| --- | --- | --- | --- |
| `MT=` tool + `01` | Prepares the next tool. The last two digits are the turret number; the digits before them are the tool: `MT=0501` and `MT=000501` are both tool 5 | 43, 45–47, 56 | Missing. The profile knows `MT=` only as a sign that a file is Okuma |
| `TC=1` | Turns the turret to the tool change position | 43 | Missing |
| `M06` | Puts the prepared tool into the turret | 43 | Known, agrees |
| `M321` / `M421` | Tool change macro: moves to the change position and changes. A parameter decides which of the two numbers the machine uses | 43, 54 | Missing |
| `TD=` posture (2 digits) + tool (4 digits), with `M323` / `M423` | Changes the tool **and** turns it to the posture (a stored tool angle). Both words stand in one block, with nothing else | 44, 45 | Missing |
| `TDG=` posture + group, with `M423` | The same with a tool **group** number (tool life management) | 48 | Missing |
| `TL=` six digits | Turns the turret to the cutting position with the tool's offset (`TL=050505`). The digits are not explained in TM | 46, 47 | Missing; coloured as an address |
| `TG=` group with `OG=1` | The same with a group number. `OG` is not explained in TM; OP p. 432 calls it the offset group, 1–3 | 49, 50 | Missing |
| `MT=01 TG=` group | Prepares the next tool from a group | 48–50 | Missing |
| `M228` | Returns the prepared tool to the magazine | 44 | Missing |
| `MTM=` tool | Moves a tool from the sub magazine to the main one and marks it as a main magazine tool | 42, 44 | Missing |
| `MTM=0 TDG=` group, `MTM=0 TD=` group | The same for a group (TD mode, TL mode) | 48–50 | Missing |
| `MTS=` tool | Moves a tool from the main magazine to the sub magazine | 44 | Missing |
| `MGS=` pot, `MG=` pot | Turns the sub / main magazine to a pot | 44 | Missing |
| `M652` | Clears the main magazine mark of all tools | 37, 45 | Missing |
| `G171 ATP=1` | Turns the turret and moves to the tool change position. The macro accepts 1–12 | 46, 55 | Missing. The program map lists `G171` as a macro call |
| `G171 AHP=4` | Moves to the return position. The macro accepts 1–5 | 46, 55 | Missing, as above |
| `G21 HP=` | Moves to the tool change home position; the number is not stated in the examples | 45–50 | Known |
| `G24 HP=` | Moves to home position 1–6; seen in the macros only | 55, 56, 58 | Known, but without `HP` |
| `TLID` | A statement of tool life management; sets the variable `VGINB`. Its full meaning is not stated | 48, 54 | Missing; the tokenizer reads it as an unknown word |
| `VGINB` | 1 when a group has moved on to its next tool, else 0 | 54 | Not in the code file; coloured as a system variable |
| `VTMMG` | 1 when the tool in the turret is marked as a main magazine tool | 54 | As above |
| `VWKCC[1]` | Work counter | 45 | As above |

Two of the words `M06`, `M228`, `MT`, `MG`, `MTM`, `MTS`, `MGS` at the same time give alarm 2719 (TM p. 59).

`M277`, `M322` and several more variables appear only inside the flowcharts of the maker's macros (TM p. 55–58). What `M277` and `M322` do is not stated.

### Schedule programs and files (DNC)

| Fact | DNC page | gEdit |
| --- | --- | --- |
| A schedule program is an `.SDF` file: one `PSELECT` line per main program, then `END` | 20 | Both known, agree |
| `PSELECT` may name a device and a folder: `PSELECT TC:\JOBS\PART1.MIN`, `PSELECT MD1:PART2.MIN` | 20 | Not described. Schedule programs are listed as not supported |
| Devices: `TC:`, `TCA:` to `TCH:`, `HD0:` for DNC-DT; `MD1:` is the memory | 18, 20 | Not described |
| File name: at most 16 capital letters and digits, starting with a letter. Extension: at most 3, starting with a letter. Other names cannot be read | 19 | Only in the note on the machining centre (`syntax-okuma-mc.md`), same rule |
| Device, path and name together: at most 120 characters. Folders are separated by `\` | 19, 22 | Not described |
| At most 158 characters in a block | 22 | Agrees |
| A subprogram name with more than 5 characters is an error (the `O` and four) | 22 | Agrees; longer names are an option |
| Remote buffer operation refuses a program that has no `%` head block or no line feed at the end of its data, and one with `IF`, `GOTO`, LAP, `MODIN`/`MODOUT` or `COPY` | 21 | Not described |

`.MIN` and `.SDF` are the only extensions these pages show. Character code and line-end setting: not stated, except that a block must end with LF (p. 21).

## 2. What does not fit

1. **`syntax-okuma.md` §5.3, point 5** says that with a tool changer the last `T` before `M06` is the tool, as on a Fanuc mill. TM contradicts this: `MT=` selects the tool.
2. **`G21` in the code file** allows `HP` 1 to 5. TM has a home position 6, the change position for the sub magazine (p. 43, 54). It is shown with `G24` (p. 58), and for `G21` no upper limit is stated **(verify)**.

**TM also contradicts itself.** With tool life management in TL mode, p. 49 and 50 write `MTM=0 TD=03`, where 03 is a group. Everywhere else `TD=` carries a posture and a tool number. This may be a misprint for `TG=` **(verify)**. For gEdit it meant, when this section was written: `TD=` counts as a tool call only with the change code in the same block. (Not built so: `TD=` alone counts too, and what keeps `MTM=0 TD=03` out is the `MTM=`; see [section 6](#tool-calls).)

## 3. What the tool list does today

Tried with an existing build of the crate and this branch's tool-call rules, on invented lines:

| Program | Answer today |
| --- | --- |
| `MT=0501`, `M321`, `TL=050505`, cut | "No tool changes found." |
| `MT=0501`, `M06`, `TL=050505`, cut | "No tool changes found." |
| `TD=010005 M423`, cut | "No tool changes found." |
| `T0101`, cut with F0.2, then `TD=010005 M423`, cut with F0.05 | **One tool, T1, with feed 0.05–0.2.** Tool 5 is not in the list and there is no warning |

So none of these programs shows a wrong tool number. But the first three answers are untrue, and in the last one **the feed of tool 5 is silently given to tool 1**. PG and OP allow plain `T` words on these machines (OP p. 432, with limits in TD mode); how common the mix is, is not known. Check Program reported nothing about the tool words in any of these programs. [machines.md](../../user/machines.md) already names `TL=`, `TG=` and `TD=` as a known limit; `MT=` and `TDG=` are not named.

The next-tool words (`MT=`) are not mistaken for a tool call today, and must not be after a change.

## 4. What to do

### A. Profile: read `TL=` and `TD=` as tool calls — do it

- **`TL=` with six digits is the tool call in TL mode.** `MT=` and `M321`/`M06` before it only bring the tool. `TL=` picks the offset, as `T` does on a turret.
- **`TD=` is the tool call in TD mode**, only with `M323`/`M423` in the block, or `M321`/`M421`, which OP p. 30 also allows. (Built without this condition, see [section 6](#tool-calls).) The last four digits are the tool. `TD=0` puts the tool away (PG p. 76) and is no tool.
- **`TDG=` and `TG=… OG=`** call a group. The program does not say which tool. The list should show its existing warning "Tool change without a tool number", not a group number that looks like a tool.
- **The split of `TL=` depends on the machine.** PG p. 75: nose radius, tool, offset with two digits each; with 200 groups three digits tool and three digits offset. `TL=040404` is tool 4 in the first form and tool 40 in the second. The existing *Tool word* setting can carry both; that three-digit `T` offsets and three-digit `TL=` always go together is likely, not stated **(verify)**.

**Size: small.** Only the `toolCall` patterns in `okuma-osp.json` and in the two *Tool word* choices change. No Rust change was needed in the trial: with changed patterns (two-digit form, `M323`/`M423` only) the programs above gave T5 and T7 with their own feeds, the mixed program gave T1 and T5, and `TDG=` gave the warning. Regression tests are needed for each form, for `TD=0`, for `MTM=0 TD=03` (no tool) and for `MT=` (no tool). The program map and `F7` use the same patterns and need a look.

The trial patterns were a sketch and are not in this paper.

**One trap:** the manual writes `TD=010005M423` without a space (p. 45). The tokenizer reads that as one word, so `M423` is not seen as a code there. The tool patterns work on the text and are not affected. Colouring and help for that `M423` are; leave this unless it proves easy to fix.

### B. Code file: 20 new entries and 3 changed ones, each with `review: "pending"` — do it

- **Codes (7):** `M228`, `M321`, `M323`, `M421`, `M423`, `M652`, and `G171` with the parameters `ATP` and `AHP`. The text of `G171` must say that it is a macro whose meaning depends on the machine.
- **Words (12):** `MT`, `MTM`, `MTS`, `MG`, `MGS`, `TC`, `TL`, `TD`, `TDG`, `TG`, `OG`, `HP`. By the source of the help text (read, not tried), all of them except `TL` and `TD` are called a variable of the program today, which is wrong; `HP` in a `G20` or `G21` block was not looked at. Add the missing ones to `extendedAddresses` as well.
- **Statement (1):** `TLID`, also as a keyword of the profile.
- **Existing entries to extend (3):** `G24` gets the parameter `HP`; `G21` allows `HP` 6 after a check; `M6` says that `MT=` prepares the tool.
- **Variables:** leave out `VGINB`, `VTMMG` and `VWKCC`. The code file describes no system variables today.

Do not add `M277` and `M322`: their meaning is not stated.

### C. Guide text — do it with A

- `machines.md` and `dialects.md`: how the tool list reads `TL=` and `TD=`, that a group has no tool number, and that `MT=` only prepares.
- `dialects.md`, Okuma lathe: the file name rule (16 characters, capitals, starts with a letter), and what remote buffer operation refuses.
- `syntax-okuma.md` §5.3, point 5: correct it as in section 2.

### D. Leave

- **Schedule programs** stay unsupported. The DNC manual shows one short example, and `PSELECT` and `END` are already in the code file.
- **Dialect detection:** nothing to change; `MT=` and `HP=` already count for Okuma.
- **Machining centre:** nothing. These manuals do not cover it.

## 5. Open questions

1. Does anyone who uses gEdit run a MacTurn or Multus? Without such a machine, A is still right, but not urgent.
2. Is `MTM=0 TD=03` on p. 49 a misprint?
3. Is `G21 HP=6` allowed?
4. OP lists more words of the same family (`TS=`, `TSG=`, `TDS=`, `OS=`, `BT=`, `BA=`, `TP=`, `OF=`, p. 28 and 432). They were not studied here. If B is built, read OP first and add them in the same step.

## 6. What was built

OP was read again for this, chapters 1-4 and 11 and the examples. It settles most of the open points.

### Tool calls

| Word | Read as | Page |
| --- | --- | --- |
| `TL=` | A call. Two digits each for nose radius, tool and offset; tool and offset with three digits each on a machine with 200 or 999 offset sets, there also with a cutting edge number in front | OP p. 50, 431; PG p. 75 |
| `TD=` | A call of the tool in the last four digits. In front of it stand a posture (0 to 20) and, on some machines, a cutting edge (0 to 12); both may be left out. `M421`/`M321` in the block changes the tool, `M423`/`M323` also turns it to the cutting position | TM p. 44, 45; OP p. 28, 30, 431 |
| `TD=` alone in its block | A call too. **The sources disagree:** OP p. 31 says the control stops with alarm 2575, but the examples on OP p. 229 to 231 turn the turret with such a block. OP p. 124 says of `M423` that the `TD=` command must have been executed before it or stand in the same block, which only makes sense if `TD=` alone is allowed. Nothing else in the sources gives `TD=` alone another meaning, and leaving it out would give the feeds to the tool before **(verify)** | OP p. 31, 124, 229–231 |
| `TS=` | A call; turns the turret to a tool that is in it. Same digits as `TD=` | OP p. 28, 46, 47 |
| `TDG=`, `TG=`, `TSG=` | A call of a group; the tool is not in the program | TM p. 48–50; OP p. 28, 48, 50, 51, 431 |
| `TG=` or `TDG=` with `MT=1` | Prepares only | OP p. 127, 432; TM p. 48–50 |
| `TD=0` | Puts the tool away; no call | PG p. 76; OP p. 31 |
| `MT=`, `MTM=`, `MTS=`, `MG=`, `MGS=`, `TC=`, `TDS=`, `OF=`; `M06`, `M321`, `M421` alone | No call | TM p. 43, 44; OP p. 28, 45, 432 |

**Open point 1, `MTM=0 TD=03` (TM p. 49, 50):** not counted as a call. `TD=`, `TDG=` and `TG=` in one block with `MTM=`, `MTS=` or an `MT=` of one or two digits (the turret alone) call nothing. The guide says so.

**Open point 2, the split of `TL=`:** OP p. 50 ties it to the number of offset sets, the same machine fact that decides the plain `T` word. So the existing *Tool word* choice carries both. **The default is two digits each**, for two reasons: it is the form OP names first, and it is the default of the plain `T` word already. The six digits look the same in both forms, so on a machine with 200 or more offsets the choice has to be made, or the tool number shown is wrong. The guide says so in both places.

A `TL=` of a length neither form has (one, two, five or eight digits with two-digit offsets) and a variable give a call without a tool number, never a guess.

**A blank beside the `=`** changes nothing for `TL=`, `TD=` and `TS=`: TM p. 44 and PG p. 76 print it. **A value with a decimal point** (`TD=12.5`) is no call: no page shows such a tool number. On the P300 `TL`, `TD`, `TS`, `TG`, `TDG` and `TSG` are names the control keeps for itself (PG p. 428); the list of the OSP-P200 (LG33-013-R4 p. 286) does not hold them, so a program for that control may use `TD` as its own variable.

**A plain `T` and one of these words in one block** (`T0202 TL=050607`) is a call of an unknown tool, in every reader. No page says which tool counts. The alarm list of the OSP-P200 (LG37-005-R4 p. 297, 323) names two causes for its alarm 2431: a tool changer command on a turret without one, and `T`, `TC` and `TL` given at the same time; a `TD=` or `TDG=` block may hold no other command (OP p. 30, 34).

**Two unreadable words in one block** (`TDG=010012 TSG=010013`) are one unknown tool, in the time estimate too.

The machining centre profile states its own tool rule and has no *Tool word* choice, so nothing of this reaches it.

**One change outside the profile:** a call without a number in a word such as `TDG=` is now an unknown tool in every reader (`unreadTool.ts`, `modal.rs`), as `T=V5` was. Without it the tool list warned, but the time estimate booked the time to the tool before.

### Code file

22 new entries, each `review: "pending"`: the 20 of section 4 B, and `TS` and `TSG`, because they are read as tool calls now. The entry of an address can carry the mark for this.

| Entry | Page |
| --- | --- |
| `M228` | TM p. 44; OP p. 432 |
| `M321`, `M421` | TM p. 43, 54; OP p. 30, 432 |
| `M323`, `M423` | TM p. 44, 45; OP p. 30, 432 |
| `M652` | TM p. 37, 45; PG p. 540 |
| `G171` with `ATP`, `AHP` | TM p. 46, 55; OP p. 432 |
| `TLID` | TM p. 48, 54, without its meaning. The meaning is in LG32-164-R30 (OSP-P300 special functions, German, 2020) p. 58 and 66: it stands in the first block or in the block before `M02`; each time it runs, the control counts the parts and the cutting time and marks a tool whose life is over; without it no replacement tool is chosen |
| `MT`, `MTM`, `MTS`, `MG`, `MGS` | TM p. 42–44; OP p. 432 |
| `TC` | TM p. 43; OP p. 28, 53, 432 |
| `TL`, `TD`, `TDG`, `TG`, `TS`, `TSG` | The table above |
| `OG` | OP p. 50, 51, 432 |
| `HP` | TM p. 43, 54–58; OP p. 432 |

`G171` is marked as a call: it moves the turret, so gEdit must not go on from the position before it.

Three entries changed: `G24` has `HP` from 1 to 6 (TM p. 43, 54, 58); `M6` says that `MT=` prepares the tool (TM p. 43); `G21` says what `HP=1` and `HP=4` are on these lathes (OP p. 121–124). **`G21 HP=6` was not added**: no page shows it.

The profile also lists `BT`, `BA`, `OF`, `OS`, `TDS`, `TP`, `ATP` and `AHP` as words of the control, so the hover no longer calls them a variable of the program. `ATP` and `AHP` are words of `G171` and have no entry of their own. The other six have one since 2026-12-28 (5d-11):

| Entry | Page (OP = LG32-163-R10) |
| --- | --- |
| `BT` | OP p. 28, 46, 48, 50, 51, 431. Beside `TS=` and `TSG=` in TD mode by p. 46 and 48; the table on p. 431 gives an alarm for `TL=` there |
| `TP` | OP p. 28, 51-53, 432. **Contradiction:** p. 432 gives an alarm in TD mode, p. 56-57 names it for both modes |
| `BA` | OP p. 25, 26, 46, 56-59, 432. It turns the B axis. No command follows the angle |
| `OF` | OP p. 53, 432 |
| `OS` | OP p. 30, 34, 36, 37, 432; PG p. 200, 203 |
| `TDS` | OP p. 28, 45 |

### Not done

Templates (no form was worth one), schedule programs, the system variables, `M277` and `M322`. The packed form `TD=010005M423` calls its tool, but the `M423` in it has no colour and no help of its own.
