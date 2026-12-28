# Calculator

A calculator for machinists that knows the program: it reads values from the program and the state at the cursor, and writes its results back as NC words. It is a full page in a tab of its own and a small panel beside the editor.

> **Status.** Proposed by the owner on 2026-12-26. **Step 1 is built and on `dev`** since 2026-12-27 (pull request #19), not released. Steps 2 and 3 are open. The user guide ([Calculator](../user/calculator.md)) describes what step 1 does; where this note and the guide differ, the guide is right. [Built in step 1](#built-in-step-1-decisions-and-differences-from-this-note) lists the differences. The [build plan](#build-plan-of-step-1) is kept as it was given to the builders.

## Why a calculator of gEdit's own

Launching the calculator of the operating system is in [Not planned](roadmap.md#not-planned), and stays there. A calculator beside the program is worth building only for what an ordinary one cannot do:

- **It reads the state at the cursor:** the tool, the speed and the feed in force, constant surface speed or a fixed speed, mm or inch, diameter programming, and the top spindle speed of the machine.
- **It reads a number the way the machine does.** `X50` is 50 mm on one machine and 0.050 mm on another ([the number without a decimal point](../user/machines.md#why-it-matters-the-number-without-a-decimal-point)). gEdit has that setting; an ordinary calculator does not.
- **It writes a result as an NC word,** in the way the profile writes numbers, as one undo step.

The second direction matters as much as the first for CAM output: not "which speed do I need", but "what does this posted program cut with".

## The owner's specification

- A calculator as a whole page, in the place of an NC program, in a tab of its own.
- A simplified calculator in the side bar, to calculate while looking at the program.
- An entry in the editor's right-click menu that sends the selection to the calculator.

## Decisions

Decided by the owner on 2026-12-26:

- **The side panel is a panel of its own, with reduced functionality.** The interface must not be clogged.
- **Standard tables come later.** Thread series and ISO fits are formulas only at first; "middle of tolerance" is the first table worth adding.
- **Users' own cards:** the file format is designed from the start, the editor for it ships later.
- **One tape for the whole app,** kept for the session, with a button that clears it.
- **Power and torque are part of it,** as simple as possible. The material specifications are a table in the settings. In the calculator, the user picks a material from a dropdown with a filter.
- **One number per material:** the specific cutting force. The more exact method with a second number and the chip thickness is not used.
- **A short starter list of materials ships,** generic material groups, each marked *verify* the way the machine presets are.
- **Spindle power, torque and efficiency are optional settings of a machine,** one number each. A result above the limit is flagged. Without an efficiency, the result is labelled "at the tool".

Defaults taken in this note, open to the owner's review:

- The panel holds the input line, a short tape, insert and replace, and a button that opens the page. The cards are on the page only.
- The panel sits in the right region, so that it can be seen together with the inspector on the left.
- No key is bound by default; every command is in the palette and the ribbon.
- Unit text is not part of the input line. Conversions are cards.

## The two surfaces

One engine and one tape serve both. A result calculated in the panel is on the page too.

**The page.** All cards in groups, a card filter, the input line and the whole tape. It opens with **Calculator** (Tools tab) and is one tab among the document tabs. There is one calculator page; opening it again shows the open one.

**The panel.** The input line, the last rows of the tape, **Insert** and **Replace**, and **Open Calculator**. It is shown with View ▸ Panels ▸ Calculator.

The page follows the document that was active last: its profile, its machine and the state at its cursor. Where no document is open, the page calculates and has nothing to read from or write to.

## The input line and the tape

- **The language is that of the formula parameters** of the templates (`src/lib/core/templates/formula.ts`, [Formulas](../user/templates.md#formulas)): `+ - * / %`, parentheses, `abs floor ceil round sign sqrt ln log sin cos tan asin acos atan`, `pi`, angles in degrees. It is exact on decimal text: `0.1 + 0.2` is `0.3`. It never uses `eval`.
- **Names.** Every row of the tape has a name that the next line can use: `r1`, `r2` and so on for results, and the address in lower case for a value sent from the program (`x`, `z`, `f`, `s`). The last value sent under a name is the one the name stands for.
- **A row of the tape** has the name, the value, where it came from (typed, a card, or a line of a document) and, for a value from a document, how it was read ("`X50`, in increments, 0.05 mm").
- **A row from a document is a link.** A click goes to that line. The link follows the line as a bookmark does. When the document is closed the value stays and the link is gone.
- **Enter** calculates. An error is shown under the line in plain words (division by zero, a name that is not on the tape) and nothing is added to the tape.

## From the program to the calculator

**Send Selection to Calculator** is in the editor's right-click menu, the palette and the ribbon.

| Selection | What arrives |
|---|---|
| One word with a number (`X12.5`) | One value, named by its address |
| Several words, or one block | One value per word with a number |
| An arc block | The radius, the angle and the length of the arc (step 2) |
| Two blocks | The distance and the angle between the two end points (step 2) |
| Plain arithmetic (`12.5+3.2`) | The text goes to the input line |

Rules:

- **A number is read as the machine reads it,** by the number reading of that address on the effective machine. The tape says how.
- **A diameter stays a diameter.** A lathe `X` under diameter programming arrives as written and is labelled as a diameter.
- **A value that is a variable or a calculation of the control** (`#101`, `R1`, `Q5`, `X=R1+2`) is not taken. gEdit does not know its value, and the row says so.
- **A position comes from the path tracker,** not from the words written: the end point of a block is where the tool is after it. Where the tracker does not know the position, nothing is calculated and its reason is shown.

**Use State at Cursor** fills the open card from the state: the speed, the feed and the tool. Under constant surface speed the speed word is a cutting speed and fills that field; the spindle speed is then not known from the program without a diameter.

A distance measured with the [caliper of the Backplot](../user/backplot.md#the-caliper) can be sent to the tape the same way (step 2).

## From the calculator to the program

- **Insert** writes the result at the cursor; **Replace** writes it over the selection. Both are one undo step, and both are refused on a document that is read-only.
- **As a number or as a word.** A result of a card field that stands for a word (the spindle speed, the feed) can be written with its address, which is the profile's address for it.
- **Replacing the value of a word keeps the word.** With `X12.5` selected, the address stays and only the number changes.
- **The number is written as the machine reads it.** Where a number without a decimal point counts increments on the effective machine, a value for such an address is written with a point, so that the value in the program is the value on the tape.
- **Calculate Selection** replaces plain arithmetic selected in the program by its result, without opening the calculator. The selection must be arithmetic in the language above and nothing else. Anything with an address, a variable or a function of the control is refused with the reason: gEdit does not calculate what the control would calculate.
- **Scale with This Factor** (step 2) opens [Scale feed rates](../user/scripts.md#scale-feed-rates) or [Scale spindle speeds](../user/scripts.md#scale-spindle-speeds) with a factor from the tape filled in.

## The cards

A card is a small form: a few fields and the formulas between them. Every card solves in any direction: fill all fields but one, and the empty one is calculated.

| Group | Cards | Step |
|---|---|---|
| Cutting data | Spindle speed from cutting speed and diameter; feed from feed per tooth and number of teeth; feed per revolution and per minute | 1 |
| Cutting data | Chip thinning at a small radial depth; effective diameter of a ball-nose cutter; time for a length | 2 |
| Threads | Tapping feed from speed and pitch; pitch and threads per inch | 1 |
| Threads | Tap drill diameter; thread depth; infeed passes | 2 |
| Geometry | Right triangle; taper and chamfer, aware of diameter programming | 1 |
| Geometry | Drill point length; countersink depth; bolt circle; arc centre from radius and back; intersection of two lines; polar and Cartesian | 2 |
| Turning | Spindle speed at a diameter under constant surface speed, with the speed limit; theoretical roughness from nose radius and feed; nose-radius offsets on a taper | 2 |
| Units | mm and inch; m/min and feet/min; decimal degrees and degrees, minutes, seconds; dwell in seconds and in revolutions | 1 |
| Power | [Power and torque](#power-and-torque) for milling, turning and drilling | 1 |

**The check of a block** (step 2). Select a block, give the tool diameter and the number of teeth, and the card shows the cutting speed and the feed per tooth the block implies. As a table per tool it extends the [tool list](../user/scripts.md#tool-list): one row per tool with its speed and feed range and what they amount to, so that a tool that is out of line stands out. The tool diameter and the number of teeth are typed by the user; a posted program does not hold them.

**Limits are flagged.** A spindle speed above the top speed of the effective machine is marked, with the limit beside it. Without a machine, or without that limit, nothing is flagged and nothing is assumed.

**Units.** A card follows the unit of the document at the cursor (mm or inch, with the mark for an assumed unit as the inspector shows it), with a switch. A card says which formulas are for mm and which for inch. Nothing is converted that the card does not write down.

## Cards as data files

A card is a data file, like a template. The built-in cards are files of this kind, and a user's own cards go in the configuration folder.

A sketch of the format, not the contract:

```json
{
  "id": "spindle-speed",
  "title": "Spindle speed",
  "group": "cutting",
  "fields": [
    { "id": "vc", "label": "Cutting speed", "unit": { "mm": "m/min", "inch": "ft/min" } },
    { "id": "d", "label": "Diameter", "unit": { "mm": "mm", "inch": "in" } },
    { "id": "n", "label": "Spindle speed", "unit": "rev/min", "decimals": 0, "state": "speed", "word": "speed" }
  ],
  "solve": {
    "mm": { "n": "vc * 1000 / (pi * d)", "vc": "pi * d * n / 1000", "d": "vc * 1000 / (pi * n)" },
    "inch": { "n": "vc * 12 / (pi * d)", "vc": "pi * d * n / 12", "d": "vc * 12 / (pi * n)" }
  }
}
```

- **One formula per field that can be the result,** written by the card's author. gEdit does not turn a formula round by itself, and it solves nothing by trial. A field without a formula is an input only.
- **`state`** names what **Use State at Cursor** fills in; **`word`** names the word the result is written as.
- **The formulas are formula parameters.** There is one formula language in gEdit, with the same limits and the same errors.
- **A card file is validated when it is read,** as a template file is. A card with a formula that does not parse is listed with its problem and not shown.

## Power and torque

Three cards, one each for milling, turning and drilling. The formulas are the standard ones, with one number per material:

```
Milling    P = ap × ae × vf × kc / 60 000 000
Turning    P = ap × f × vc × kc / 60 000
Drilling   P = D × f × vc × kc / 240 000
Torque     M = P × 9549 / n
```

`P` is the power in kW, `M` the torque in Nm, `ap` the depth and `ae` the width of cut in mm, `D` the drill diameter in mm, `vf` the feed in mm/min, `f` the feed in mm/rev, `vc` the cutting speed in m/min, `kc` the specific cutting force in N/mm², `n` the spindle speed in rev/min.

- **From the program:** the speed and the feed, with **Use State at Cursor**.
- **From the user:** the depth and the width of cut and the tool diameter. A posted program does not hold them.
- **The material** is picked from a dropdown that filters as the user types, by name or by group. It shows the value beside the name and remembers the last choice. **Edit Materials…** opens the settings page.
- **The result is an estimate** and is labelled so, rounded to 0.1 kW and 1 Nm.
- **Inch programs:** the table stays metric. The inputs are in inch, and the result is also shown in hp and lbf·ft.
- **Efficiency.** With the machine's efficiency set, the card shows the power at the spindle (`P` divided by the efficiency). Without it, the result is labelled "at the tool".
- **Flags.** Power above the machine's spindle power, or torque above its spindle torque, is flagged with the limit beside it. A spindle has less power at low speed than its rated power, which one number cannot show: the flag is a rough check, and the card says so.

### The materials table

A page **Materials** in the settings, in the group with Machines and Profiles.

| Column | Content |
|---|---|
| Name | Free text, for example `1.4301` or `AlMgSi1` |
| Group | Optional: the ISO letter P, M, K, N, S or H. The filter uses it |
| Specific cutting force | In N/mm². The one number the calculation needs |
| Note | Free text |

- Rows are added, copied, changed and removed on the page.
- The table is a file of its own in the configuration folder (as `machines.json` is), and is part of the export and import of the configuration.
- **The starter list** is a short list of generic material groups (unalloyed steel, alloy steel, stainless steel, grey cast iron, aluminium wrought and cast alloy, brass, titanium alloy, nickel alloy, hardened steel). Every row is marked *verify* until the user changes or confirms it. The values are not in this note: see [Open points](#open-points).

### The machine settings

Three optional numbers on the machine's page [Motion and limits](../user/machines.md#motion-and-limits): the spindle power in kW, the spindle torque in Nm and the efficiency in percent. A machine without them is as valid as before, and the card flags nothing for it.

## What it does not do

- **No recommended cutting speeds or feeds** per material or tool maker. The materials table holds one number for power, nothing else.
- **No whole cycles or hole patterns written as blocks.** That is the work of the templates.
- **No calculating of what the control calculates:** variables, parameters and expressions of the control stay as written.
- **No graphs, no symbolic algebra, no unit text in the input line.**
- **No number is made up.** Where a limit, a unit or a position is not known, the calculator says which one is missing.

## How it fits what exists

- **The page is a new kind of tab.** An editor group shows a document or a channel pane today (`GroupContent` in `src/lib/app/types.ts`). A page that is no document is new, and is the largest structural piece of this work: it has no file, no profile, no undo history, nothing to save, and it must be left out of everything that acts on "the active document".
- **The panel** is a `PanelDef` of a new contribution, as the Backplot is. The right region holds one panel today.
- **The right-click entry** is an action of the editor component, as the aligned view of the compare adds one.
- **The formula language** exists (`formula.ts`). The names of the tape are a second source of values beside the parameters of a template.
- **The state at the cursor** exists (`ModalState`: `tool`, `speed`, `feed`, `speedUnit`, `feedUnit`, `units`, `diameter`, `speedLimit`), and so does the number reading per address (`src/lib/core/machines/numbers.ts`).
- **The top spindle speed** exists (`MachineLimits.spindle`). Power, torque and efficiency are new members beside it.
- **Positions** for the distance between two blocks come from the path tracker of the crate `gedit-nc`, as for [Extents](../user/scripts.md#extents) and the Backplot.
- **The materials page** is a page of the settings dialog that acts on its own, as Machines and Profiles do.

## Steps

The sizes are first guesses.

| Step | Content | Size |
|---|---|---|
| 1a | The engine and the tape; the panel; the page as a new kind of tab | L |
| 1b | Send Selection (words and plain arithmetic), Insert, Replace, Calculate Selection, Use State at Cursor | M |
| 1c | The card format, the cards of step 1, the limit flag | M |
| 1d | The materials page with the starter list, the three machine settings, the power and torque card | M |
| 2 | The check of a block and the table per tool; the geometry cards; arcs and two blocks from the selection; the caliper link; Scale with This Factor | L |
| 3 | The editor for a user's own cards; the first standard tables (ISO fits with the middle of tolerance, thread series) | M |

## Tests

- Every card formula in every direction: solve for each field and come back to the inputs.
- Send Selection under each number reading (as written, in increments, an Okuma unit system), with a diameter word, and with a variable.
- Insert and Replace per dialect, with a machine that counts increments, and Klartext's sign.
- Calculate Selection: what is refused, with the reason.
- The power card against hand-calculated cases for the three modes, with and without efficiency and limits.
- The materials file: tolerant loading, a broken row, export and import.

## Open points

- **The source of the starter values.** Settled: every starter row is *verify*, and the file names the source (`STARTER_LIST` in `src/lib/core/calculator/materials.ts`): typical values for a chip thickness of 0.2 mm, calculated from the base value and the exponent given per material in a reference book for machining. **Decided on 2026-12-28 (the owner):** the source is not named. The name goes out of the file, its tests and the user guide with item 5f-19 of [the roadmap](roadmap.md#5f-app-settings-and-code-leftovers); the rows stay *verify*.
- **Whether the page can be in a split view** beside a document. Settled for step 1: it cannot. It covers the editor area, and the panel is for calculating beside the program.
- **The names of a user's own card files and their folder** in the configuration folder, and whether a package can carry cards. Open, step 3.

## Built in step 1: decisions and differences from this note

- **The page** covers the whole editor area and cannot be in a split view. The panel is for that. A command that works on the program puts the page away.
- **Power and torque** are three cards in one group (`power`), not one card with three modes. Their results have two decimals, not 0.1 kW and 1 Nm.
- **Only the built-in cards are loaded.** The file format is final; users' own card files come with the card editor in step 3.
- **Insert and Replace write a bare number.** Only **Insert Word** on a card writes the address.
- **Use State at Cursor** fills the speed and the feed only, not the tool.
- **A result of the input line carries no unit,** so nothing checks what it is written into beyond the rules of the number itself.
- **Limits are flagged on cards only.**
- **Not kept over a restart:** the tape, the units switch and the decimals. The material choice is kept.
- **A selection is one block.** An arc sends its words; a selection over two blocks is refused. Radius, angle, length and distance stay in step 2.
- **The drilling card takes the spindle speed** and gives the cutting speed. **The turning card takes the cutting speed and a diameter** and gives the spindle speed.
- **Taper and chamfer** show the change in X both as a diameter and as a radius, instead of following the diameter programming of the document.
- **The starter materials** and their source are as under [Open points](#open-points).
- **The NC review added refusals** so that a value in the program is never something else than the value on the tape: a result must fit the kind, unit system and diameter of the word; a word whose step, time or unit is not known is refused; Insert Word looks at the whole block; Calculate Selection takes only a sum that stands by itself; a block too long to read and a cutting force below 50 N/mm² are refused. The rules are in the user guide ([A result has to fit the word](../user/calculator.md#a-result-has-to-fit-the-word)); what is still wrong at its source is under [Known limits](../user/calculator.md#known-limits) and in [the roadmap, 5b](roadmap.md#5b-feeds-speeds-taps-and-the-tool-list).
- **A second reading and a second fix round** followed: they widened what gets written (card results into more words, `S` and `F` into more blocks, the feed after `G700` and `G710`) and added refusals where a value would have meant something else (the feeds of `M128`, `M140` and `M103`, the pitch of a tap, DIN/ISO blocks without a feed). The user guide ([Calculator](../user/calculator.md)) gives the rules, and the points still open are under its [Known limits](../user/calculator.md#known-limits).
- **A third reading and a third fix round** (2026-12-27) closed what the merge of the second round had left: an Okuma sum that goes on behind a `$` line with only a comment, the factor behind `M103`, a Klartext keyword in front of a replaced number, offset numbers and counts (whole numbers only), `F` beside `FB=` or `FZ=`, DIN/ISO blocks that take no `F` or `S`, and a word in front of a bracket comment. The round also tried the calculator on Fagor 8065 for the first time, with a refusal wherever a rule made for another control family would have applied ([On Fagor](../user/calculator.md#on-fagor)). Nothing was tried on a control.

## Build plan of step 1

For the agents that build step 1. Six packages, each in its own work tree cut from the prelude's commit. A package edits **only the files in its row**. If a frozen file lacks something, work around it in your own files and report it.

### Settled for step 1

1. **The page is a page tab:** a tab beside the document tabs. While it is on show, its component covers the editor area. The editors stay mounted under it, and `docs.activeId` does not change. It is not in a split view.
2. **An open page is not restored** at the next start.
3. **The page goes behind the document** when a document is asked for (`docs.activations`: a tab, a new file, `editor.reveal`, `editor.selectLines`, also of the document that is active already), and when the text of the active document changes. So Insert from the page shows the program with the change in it. Closing a document does not put the page away.
4. **Power and torque are three cards** in the group `power`.
5. **The result field:** the card file names the default; a mark beside each field that has a formula makes it the result. The result is read-only. Nothing is calculated while an input that its formula reads is empty.
6. **Rounding:** the input line's result is shown unrounded (15 significant digits). It is written with the decimals of its row, else with the calculator's rounding: 3 in mm, 4 in inch, which the user can change (0 to 6).
7. **The right region has tabs** when more than one panel is there. `PanelHost.svelte` does this already.
8. **Built-in cards only.** The file format is final and checked in code. A user's own files are step 3.
9. **One tape for the app, in memory,** at most 500 rows.
10. **Card titles and field labels are data** (English, in the card file), not i18n keys.
11. **A command of the right-click menu has one label** for the menu and the palette: the title without its category.
12. **No package writes** `CHANGELOG.md`, `docs/user/calculator.md` or a runtime scenario. The integration does.

### The contracts

All types are in `src/lib/core/calculator/types.ts`; read it first, the comments are part of the contract.

**Frozen** (nobody edits them): `src/lib/core/calculator/{types,issues,decimal}.ts`, `src/lib/core/templates/formula.ts`, `src/lib/app/{types,contributions,context}.ts`, `src/lib/app/registry/pages.ts`, `src/lib/app/keys/monacoBridge.ts`, `src/lib/stores/documents.ts`, `src/lib/monaco/editorService.ts`, `src/lib/contrib/README.md`, this note, and their tests.

| Module | What it gives | Built by |
|---|---|---|
| `core/templates/formula.ts` | `evaluateFormula(parsed, read, { decimals? })`: one formula against a source of names. `read` answers undefined for an unknown name, `''` or null for an empty one | done |
| `core/calculator/decimal.ts` | `parseDecimal(typed)` (a decimal comma is taken), `roundDecimal(value, decimals)`, `compareDecimal(a, b)`. Values are decimal text, never JS numbers | done |
| `core/calculator/issues.ts` | `issueMsg(issue): Msg` | done |
| `stores/pages.ts` | `pages`: `open`, `activeId`, `getActiveId()`, `show(id)`, `hide()`, `close(id)` | done; owner Shell |
| `core/calculator/line.ts` | `evaluateLine(text, names)`, `isPlainArithmetic(text)` | done; owner Core |
| `core/calculator/cards.ts` | `loadCard`, `loadCards`, `builtinCards`, `solveCard`, `limitFlags`, `forUnits` | Core |
| `app/calculator.ts` | `calculator`: `tape`, `input`, `setInput`, `error`, `enter()`, `add(entries)`, `current`, `select(id)`, `clear()`, `rounding`, `setRounding` | Core |
| `app/calculatorCards.ts` | `calculatorCards`: `session`, `cards`, `open`, `setValue`, `setMaterial`, `setResult`, `setUnits`, `fill(values)`, `keep(id)` | Card form |
| `app/calculatorContext.ts` | `calculatorContext`: `context`, `now()` | Program link |
| `app/calculatorLink.ts` | `calculatorLink`: `sendSelection`, `insert(row?, { asWord })`, `replace(row?, { asWord })`, `calculateSelection`, `useState`, `lines`, `goTo(row)` | Program link |
| `stores/materials.ts` | `materials`: `state`, `load`, `reload`, `get`, `add`, `update`, `duplicate`, `remove`, `confirm`, `last`, `pick` | Materials |
| `editor.selectionRange()` | The primary selection in document lines, with columns, text and the number of selections | done |

**Refusals.** Every refusal is a `CalcIssue` with a reason name; tests compare the reason, the user reads `issueMsg`.

- No value (`calculatorCore.error.*`): `empty`, `syntax`, `decimalComma`, `unknownName`, `notANumber`, `divisionByZero`, `outOfRange`, `tooLarge`, `wholeNumber`, `min`, `max`, `noFormula`.
- Not read or not written (`calculatorLink.refusal.*`): `noDocument`, `notProgram`, `readOnly`, `noSelection`, `severalSelections`, `severalLines`, `crossesChannels`, `tooLong`, `noNumber`, `variable`, `needsMachine`, `storedFeed`, `notArithmetic`, `cannotCalculate`, `stateNotReady`, `noResult`, `noWord`, `wrongMode`, `needsAddress`, `notExact`, `noCard`, `nothingToFill`, `changed`.

**Names on the tape.** Results are `r1`, `r2`, …; a removed or dropped name is not used again until Clear Tape. A value from the program takes its address in lower case without the characters a name cannot have (`,R` is `r`). An address that would read as a result name, a function or `pi` gets a `_` at the end (`R1` is `r1_`). The last value under a name is the one it stands for. The input line is read in lower case.

**Reading a selection.** A selection inside one word (also only its digits) is that word. A tool, a count and other words without a unit are values as written. `G`, `M`, `N` and `O` words and comments give nothing and no note. A variable or an expression gives a note row with `variable`. If nothing gives a value and nothing a note, the refusal is `noNumber`. Plain arithmetic goes to the input line. After Send Selection the panel is shown if neither the panel nor the page is, and the focus stays in the editor.

**Writing a result.**

| Target | What is written |
|---|---|
| Insert, a plain number | The number at the cursor. With a decimal point where the machine counts increments for a number without one. Refused with `needsAddress` where every number is scaled (an Okuma unit system) |
| Insert, as a word | The profile's address and the number, for a row with `word`. Refused with `wrongMode` when the state in force reads the word another way (rev/min under constant surface speed, a feed per revolution under feed per minute) |
| Replace, one word selected | The address stays, the number changes, written as the machine reads that address |
| Replace, anything else | As Insert, over the selection |
| Calculate Selection | The result over the selected arithmetic, with the calculator's rounding. Allowed inside a word's value when the selection is only the arithmetic |

Every write is one undo step and is refused on a read-only document. A value from the program is written with the decimals it has.

**Cards.**

- `solve` has one formula per field that can be the result, `compute` one per output. Both read the fields only; an output reads the result **unrounded**. `eff` is the efficiency as a fraction: an output that reads it is hidden without one.
- `{ "any": … }` or `{ "mm": …, "inch": … }`. A set that is missing for the units in use gives `noFormula` for the result and hides an output (hp and lbf·ft are outputs with `inch` only).
- `limit` is compared with the unrounded value. While an output with a limit is shown, a field with the same limit is not flagged.
- A `material` field holds the cutting force in N/mm² in both unit systems; the inch formulas convert.
- A `material` field can also be typed in. `atTool` labels a power "at the tool" while the machine has no efficiency. The torque is not divided by the efficiency.
- The validator refuses: an unknown member; a bad or repeated id; an id that is a function, a constant or `eff`; a formula that does not parse, reads an unknown name or reads its own field; a `result` without a formula; an output without one; a formula for something that is not there; a card with neither `result` nor an output; `min` above `max`; a default that is no number.

**Cards of step 1** (`src/lib/data/cards/<id>.json`):

| Group | Ids |
|---|---|
| `cutting` | `spindle-speed`, `feed-per-tooth`, `feed-per-revolution` |
| `threads` | `tapping-feed`, `pitch-threads-per-inch` |
| `geometry` | `right-triangle-sides`, `right-triangle-angle`, `taper`, `chamfer` |
| `units` | `mm-inch`, `cutting-speed-units`, `angle-to-decimal`, `angle-to-dms`, `dwell` |
| `power` | `power-milling`, `power-turning`, `power-drilling` |

**Commands** (ids, titles and places are registered; no keys):

| Command | Where | File |
|---|---|---|
| `calculator.open` | Tools, Calculator, 50 | `contrib/calculator.ts` |
| `calculator.sendSelection` | 51, and the right-click menu | `contrib/calculatorLink.ts` |
| `calculator.insertResult`, `calculator.replaceSelection`, `calculator.calculateSelection`, `calculator.useState` | 52 to 55 | `contrib/calculatorLink.ts` |
| `calculator.clearTape` | 56 | `contrib/calculator.ts` |
| `view.toggleCalculator` | View, Panels, 17 | `contrib/calculator.ts` |
| `materials.manage` | palette | `contrib/materials.ts` |

### Who owns which file

Paths are under `src/lib/` unless they start with another folder. A test file belongs to the owner of the file it tests.

| Package | Files |
|---|---|
| **Core** | `core/calculator/line.ts`, `core/calculator/tape.ts` (new), `core/calculator/cards.ts`, `data/cards/*.json` (new), `app/calculator.ts`, `i18n/en/calculatorCore.ts` |
| **Shell** | `components/editor/TabBar.svelte`, `components/editor/EditorHost.svelte`, `components/shell/AppShell.svelte`, `components/shell/PanelHost.svelte`, `stores/pages.ts`, `contrib/calculator.ts`, `contrib/files.ts`, `contrib/tabs.ts`, `contrib/palette.ts`, `contrib/backplot.ts`, `components/calculator/{CalculatorPage,CalculatorPanel,InputLine,TapeList}.svelte`, `i18n/en/{calculator,editor,shell,tabs}.ts` |
| **Card form** | `app/calculatorCards.ts`, `components/calculator/{CardList,CardForm,UnitsSwitch}.svelte` and new helpers named `card*.ts` beside them, `i18n/en/calculatorCards.ts` |
| **Program link** | `core/calculator/selection.ts` (new), `core/calculator/write.ts` (new), `app/calculatorLink.ts`, `app/calculatorContext.ts`, `monaco/lineLinks.ts` (new), `contrib/calculatorLink.ts`, `i18n/en/calculatorLink.ts` |
| **Materials** | `core/calculator/materials.ts` (new), `stores/materials.ts`, `contrib/materials.ts`, `components/calculator/MaterialPicker.svelte`, `components/dialogs/MaterialsPage.svelte` (new), `components/dialogs/SettingsDialog.svelte`, `i18n/en/{materials,settings,configuration}.ts`, `platform/commands.ts`, `contrib/configuration.ts`, `core/config/configZip.ts`, `src-tauri/src/{materials,lib,paths,configzip}.rs` (`materials.rs` new), `docs/user/configuration.md` |
| **Machine** | `core/machines/{types,motion}.ts`, `components/dialogs/MachineMotionForm.svelte`, `i18n/en/machines.ts`, `schemas/machines.schema.json`, `src-tauri/src/machines.rs`, `src-tauri/crates/gedit-nc/src/{cycles,program_checks}.rs`, `docs/user/machines.md` |

### What the tests must cover

- **Core:** every formula of every card in every direction and both unit systems, back to the inputs; the three power cards against hand-calculated cases with and without an efficiency; every rule of the validator; the limit flags; the names of the tape, the limit of 500 rows and Clear; every reason of the input line. A test that every built-in card loads without a problem.
- **Shell:** the page tab opens once, closes with Mod+W and by its button, and is part of next, previous and Switch Tab; the editors are not unmounted; Mod+W with a page on show never closes the document under it; with a second right panel, toggling the Backplot or the calculator hides the region.
- **Card form:** the session with fakes: the mark moves and the old result becomes an input; the units follow the document until the switch is used; `fill` never writes into the result field; flags and "at the tool" with and without limits; the filter. The components with `render` of `svelte/server`.
- **Program link:** each number reading (as written, increments, scaled), a diameter word, a variable, a partly selected word, a channel pane; Insert and Replace per dialect, with a machine that counts increments; one undo step; read-only; every `LINK_REASONS` entry is reached by a test; the links follow an edit above them and end with the document.
- **Materials:** a missing file, a broken row that stays in the file, a file from a newer gEdit, a file that is no JSON; the first change writes the starter list; *verify* goes with a change or Confirm; export and import with a merge; every starter row names its source.
- **Machine:** the three members valid, out of range and of the wrong type, in TypeScript, the schema and Rust alike; the form keeps them on a save of something else; a `limits` block with only these members changes nothing in Program checks.

### Test ids

In `CALCULATOR_TEST_IDS`; use the constant, not the text. The attributes:

| Part | Ids (attributes) |
|---|---|
| Page tab | `page-tab` (`data-page`, `data-active`), `page-tab-close`, `page-host` (`data-page`) |
| Surfaces | `calculator-panel`, `calculator-page`, `calculator-open-page`, `calculator-rounding` (`data-units`) |
| Input line, tape | `calculator-input`, `calculator-input-error` (`data-reason`), `calculator-tape` (`data-count`), `calculator-tape-row` (`data-id`, `data-type`, `data-name`, `data-value`, `data-reason`, `data-current`), `calculator-tape-link` (`data-line`), `calculator-insert`, `calculator-replace`, `calculator-clear` |
| Cards | `calculator-card-filter`, `calculator-card-list` (`data-count`), `calculator-card-item` (`data-card`, `data-active`), `calculator-card-form` (`data-card`, `data-result`), and with `data-field`: `calculator-card-field`, `calculator-card-result-mark`, `calculator-card-output`, `calculator-card-error` (`data-reason`), `calculator-card-flag` (`data-limit`), `calculator-card-at-tool`, `calculator-card-keep`, `calculator-card-insert`; `calculator-card-use-state`, `calculator-units` (`data-units`, `data-choice`, `data-assumed`) |
| Materials | `material-picker` (`data-value`), `material-filter`, `material-option` (`data-material`), `material-edit`, `materials-page`, `material-row` (`data-material`, `data-verify`) |

### Pitfalls

**Core**

- `checkFormula` and `evaluateFormulas` know template parameters. Use `parseFormula` and `evaluateFormula`; `parsed.refs` has the names a formula reads.
- Only the result is held against the limit of 1e9, not the steps on the way: `ap * ae * vf * kc / 60000000` needs no reordering.
- A division is carried to 24 decimals. Values go back into a formula through `read` as text of at most 40 characters.
- `pi` has the digits of the formula language; compare in tests after rounding.

**Shell**

- Hide the editors with `visibility: hidden` and `inert`, never `display: none` or an `{#if}`: with no size Monaco lays itself out to nothing, and `EditorHost` detaches the groups when it is unmounted.
- `.center` of `AppShell.svelte` also holds the banners and the compare overlay. The page covers all of it. Opening the compare overlay has to put the page away.
- A hidden element takes no focus: after `pages.hide()`, focus the editor after the DOM update (`tick`).
- `docs.activate` of the active document does not fire `docs.activeId`. Use `docs.activations`, which `stores/pages.ts` already does.
- `file.close` is enabled with a document only. With a page on show and no document open, Mod+W has to work too, and `enabled` has to follow `pages.activeId` (`notifyContextChanged`).
- F1 opens Monaco's palette inside the editor. With the page on show, put it away first.
- `toggleBackplot` shows *another* right panel instead of hiding when there is one, and a test says so. With two panels in the region that swaps them for ever: change both. `PanelHost` shows the first panel when the active id is not known; `shownRightPanel` in `contrib/backplot.ts` answers the same.
- The calculator panel is registered from the prelude on, `calculator.open` is disabled until the tab exists.

**Card form**

- Take values from `calculatorContext` and `materials` through the factory's deps, with fakes in the tests; the default instance wires the real ones.
- The stub of `calculatorContext` always answers `EMPTY_CONTEXT`, that of `materials` an empty table, and `builtinCards()` is empty: write your own small cards for the tests.
- `units` in the context can be assumed; the switch shows that as the inspector does.

**Program link**

- `inspectBlock` (`core/codes/inspect.ts`) reads the words of a block already, with the reading, the diameter, the increment and the stored feed. Start from it and from `rewriteWord`, not from the tokenizer. It needs the state before and after the block; `app/inspectorService.ts` shows how to get both.
- `rewriteWord` refuses a number that does not fit the step (`notExact`). Round to the row's decimals first.
- The modal state is worked out in the background after an edit. `stateNotReady` is an answer, not an error.
- The right-click entry is always in the menu; a disabled command only answers in the status bar. Keep `calculator.sendSelection` enabled with a program open and let the service refuse with its reason.
- A selection in a channel pane can have other channels' lines in between: `crossesJunction`. In the compare overlay there is no selection to read.
- `selectionRange().text` has LF line ends, columns count UTF-16 units.
- `MachineLimits` holds JS numbers; the context holds decimal text. `documentContext.ts` (`blocksOf`) answers only a valid limits block.
- `editor.insertText` writes at every cursor. Refuse several selections first.

**Materials**

- Follow `src-tauri/src/machines.rs`: read, change and save on the Rust side with `read_json_object_versioned` and `save_json_object_versioned`, so that unknown members and broken rows survive. Do not add the file to `config_load`: the page and the picker load it when they are first shown.
- `configzip.rs` has the kind of a member in several places (`Member`, `classify`, `group`, `group_rank`, `write_rank`, the merge, the export list); `FIXED_GROUPS` and `i18n/en/configuration.ts` follow it, and tests hold them together.
- `SettingsDialog.test.ts` pins the order of the page tabs and their groups. A tab with an open draft asks before it is left (`mayChangeTab`).
- No starter value without a public source that the row's note can name. A row without one is left out, and you say so.

**Machine**

- `program_checks.rs` (`read_limits`) turns the speed and travel checks on as soon as `limits` is not empty. A block with only the three new members would then report that no top speed and no travel is set. Count such a block as empty there and in `machine_limits` of `cycles.rs` (used by the time estimate and `main.rs` too), with a test; every other block behaves as today.
- `validateLimits` refuses unknown members (`LIMITS_MEMBERS`) and the schema has `additionalProperties: false`; both change together (`schema.test.ts`).
- `MACHINES_VERSION` stays 1. An older gEdit does not know the members and shows the limits block as one it cannot use. Say so in `docs/user/machines.md`.
- The values are metric also on an inch machine: `limits.units` is for the travel.
