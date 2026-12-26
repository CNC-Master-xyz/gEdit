# Calculator

A calculator for machinists that knows the program: it reads values from the program and the state at the cursor, and writes its results back as NC words. It is a full page in a tab of its own and a small panel beside the editor.

> **Status.** Proposed by the owner on 2026-12-26. Designed in this note, not scheduled, not started: no code exists. The owner's decisions of that day are below; what the builder has to settle is in [Open points](#open-points).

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

One card with three modes. The formulas are the standard ones, with one number per material:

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

- **The source of the starter values.** The specific cutting force of each starter row needs a public source that can be named in the file. No value ships without one.
- **What a calculated field does when the user types in it.** Proposed: the field becomes an input, and the card asks which field is the result by a mark beside each field; the card's file names the default result.
- **Rounding on insert.** Proposed: the tape shows the value rounded as it will be written (three decimals in mm, four in inch, none for a speed), and a setting of the calculator changes it.
- **Where the panel sits.** Right region is the default taken here; it means the right region gets tabs when the Backplot is open too.
- **Whether the page can be in a split view** beside a document. Proposed: yes, as any tab, since calculating beside the program on a wide screen is what the page is for.
- **The names of a user's own card files and their folder** in the configuration folder, and whether a package can carry cards.
