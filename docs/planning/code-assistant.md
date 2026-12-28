# Code assistant

Help for reading and writing NC code: explanations of the codes on the current line, a code inspector with editable values, parametric templates, and better completion.

Tag format: `Priority · Size · Delivery`.

> **Status.** Design note from 2026-09-19. What shipped is described in the user guide ([Code help](../user/README.md#code-help), [Understanding a block](../user/inspector.md), [Writing with templates](../user/templates.md)); where this note and the guide differ, the guide is right. Status per section: the code dictionary, hover (with cycle parameters and modal context), completion and the inspector with value editing shipped in Phase 1 and in P3a; templates, template files, formulas, cycle forms (as **Edit Cycle**) and the template manager shipped in P3b. The `P2` and `P3` tags below are the tags of the original plan; the *Status* lines say what happened. Not built: the assistant master switch, the inspector's Templates part (templates are in the Insert tab, in completion and in the manager instead), template illustrations (backlog).
>
> **Note of 2026-12-06.** Kept as the design note of the code assistant, each part built, cut or left out, as its *Status* lines say. Templates are listed in the Insert panel (the left region) since 2026-12-06, not as buttons on the Insert tab. For a summary of how gEdit is built, see [architecture.md](architecture.md).

## Design

Two layers, both data-driven and per dialect:

1. **Code dictionary.** It describes address letters, G/M codes, keywords and the parameters of standard cycles. It drives hover help, the code inspector, completion and cycle forms. Because it works on parsed words, it explains any block, whether it came from a post-processor, a template or was typed by hand.
2. **Templates.** Reusable code snippets with parameters, inserted through a form or as a snippet with tab stops. They replaced the static code blocks of Phase 0, which are deleted.

We do not match templates back against existing code to edit it. That breaks as soon as the code deviates slightly from the template. Editing existing code works on parsed words and the dictionary instead.

Both live in one **code database** file per dialect ([format below](#code-database-format)). The user's own templates live in code files of the user's, next to their own G and M codes ([Where your templates are kept](../user/templates.md#where-your-templates-are-kept)).

## Hover help

### Hover explanations for codes
`P1 · M · Core` (codes and addresses) · `P2 · S · Core` (cycle parameters, modal context)

**Status:** shipped: codes and addresses in Phase 1; cycle parameters and modal context in P3a (P3.3). Hover can be switched off in `Settings ▸ Assistance`; a delay or a modifier key was not built. P4h: a G code the machine builder added (the machine's *Machine builder codes*, e.g. `G810-G829` on a Sinumerik machine) is named "a code of the machine builder" by hover and the inspector instead of unknown; an extra axis word of the machine is named as such; the second-block `P` of `G76` is read in least increments (see [Machines](../user/machines.md#the-numbers-table)).

Hovering over a word shows a short explanation from the dictionary. It uses a Monaco `HoverProvider` per dialect.

- **P1:** G/M codes, address letters and Klartext keywords, for example `G83`: "Peck drilling cycle, modal until G80" or `M8`: "Coolant on".
- **P2:** on a cycle word, a table of the cycle's parameters with the values found in the block. For Klartext, a Q parameter line in a cycle definition shows the meaning of that parameter.
- **P2:** modal context from the interpreter, for example `X10.` → "X target, absolute (G90), work offset G54".
- Variables (`#101`, `R5`, `Q12`) show their kind only. Values are unknown without simulation.
- A setting turns hover off, and it can be delayed or shown only while a modifier key is held.

## Code inspector

### Code inspector panel
`P2 · M · Core`

**Status:** shipped in P3a (P3.2b).

A panel that follows the cursor. It sits on the left beside the Program Map and is closed until it is opened (`Cmd/Ctrl+Alt+A`); see [Understanding a block](../user/inspector.md). It has two parts (the third part of the original design, templates, went elsewhere):

- **Current block:** each word of the block (or of a multi-line Klartext cycle definition) as a row with address, value and meaning. Unknown words are shown as unknown, not hidden.
- **Modal state at cursor:** motion mode, plane, absolute/incremental, units, work offset, active tool, spindle direction and speed, feed and feed mode, coolant, cutter compensation, active canned cycle. It comes from the modal interpreter ([nc-transformations.md](nc-transformations.md#nc-tokenizer-and-modal-interpreter)). This is useful for CAM output, where most state is set far above the current line.
- **Templates:** planned as a third part of the panel (filtered by group and a search box). Not built: the templates are on the Insert tab, in completion on an empty line and in the template manager ([Templates in completion](#templates-in-completion), [Template files and management](#template-files-and-management)).

A shortcut shows or hides the panel. There is no single switch for the whole assistant: hover, completion and the motion colors have their own switches in `Settings ▸ Assistance`.

### Edit values in the inspector
`P2 · M · Core`

**Status:** shipped in P3a (P3.2a): a value is written the way the machine reads it, or refused; it is never rounded.

Values in the current-block table can be edited in place. Changing a value rewrites only that word, as one undo step. It keeps the word order, the spacing, the number style (decimal point, decimals, sign) and any trailing comment. Values are checked against the dictionary (a negative feed or a non-integer tool number is flagged). This avoids typos in address letters when correcting feeds, speeds, depths or retract planes.

### Cycle forms
`P3 · M · Core`

**Status:** shipped in P3b (P3.8) as **Edit Cycle…** on the Insert tab ([Edit Cycle](../user/templates.md#edit-cycle)). A cycle written in two blocks (the lathe `G71` to `G76`) is refused, because a form could put a word in the wrong block.

For cycles described in the dictionary (G73, G81–G89 and the lathe equivalents; Klartext 200-series drilling cycles), "Edit cycle" opens a form with one field per parameter, pre-filled from the block. On confirm, the block is rewritten. Present words keep their order, new optional words are appended in the dictionary order, and words the dictionary does not know are kept. The same form inserts a new cycle when the cursor is not on one.

## Completion

### Dictionary-driven completion
`P1 · S · Core`

**Status:** shipped in Phase 1. An entry not yet checked against a manual is offered with a "Not verified yet" note.

Replaced the hardcoded cycle lists of the Phase 0 grammars:

- Suggestions come from the dictionary (`src/lib/core/codes/completionItems.ts`), with English labels and descriptions.
- Filtered by what is typed: `G8` offers G80–G89 with labels, and `M` offers M codes. Klartext offers keywords at the start of a block (`L`, `CC`, `C`, `TOOL CALL`, `CYCL DEF`).
- No suggestions inside comments.
- Cycles insert as snippets with tab stops for their required parameters.
- Settings: automatic suggestions on or off (Ctrl+Space always works), per profile.

### Templates in completion
`P2 · S · Core`

**Status:** shipped in P3b (P3.5): templates are offered on a line with nothing before the word; `Tab` accepts.

Templates appear in the completion list with their label. Picking one inserts it inline (snippet templates) or opens its parameter form.

## Templates

### Parametric templates
`P2 · M · Core`

**Status:** shipped in P3b (P3.4, P3.6).

A template is a named piece of code with parameters, scoped to a dialect and a group (for example "Program frame", "Tool change", "Drilling", "Moves"). Inserting one opens a form with a field per parameter. On confirm, the generated code is inserted at the cursor as one undo step. The project ships a default set per control: 111 templates when it shipped and 257 on 2026-12-28 (program start and end, tool start or change, drilling, boring, tapping, thread, turning, milling and pattern cycles, offsets and tilted planes, subprograms, a few moves), listed in [What ships](../user/templates.md#what-ships). Safe retract and rapid/linear/arc templates were not built (Klartext has *Straight move* and *Circle around a centre*). Every shipped template is marked "review pending" until the owner has checked it.

Parameter options:

- Type: number, integer, text, choice, formula (read-only, computed).
- Output formatting: prefix and suffix (usually the address letter), decimals (as entered / at least one / fixed), digit count with zero padding (`42` → `0042`), explicit plus sign.
- Validation: required or optional, minimum and maximum, negatives allowed, forced uppercase for text. Invalid input shows an error in the form. Values are never corrected silently.
- Text parameters are wrapped in the dialect's comment delimiters when the template marks them as comments.
- Default value, or a choice list with display labels and inserted values (coolant mode, spindle direction, plane).
- Remember the last value (stored in the state file).
- Optional parameters left empty drop their whole word (prefix included). A line that ends up with nothing but a block number is dropped.
- Field order in the form can differ from the order in the code.

### Placeholders
`P2 · S · Core`

**Status:** shipped in P3b as described.

Template bodies are plain NC text with placeholders:

| Placeholder | Meaning |
|---|---|
| `{{id}}` | Value of parameter `id`, formatted by its options. Can repeat. |
| `{{N}}` at line start | Block number derived from the surrounding numbering (previous number + increment). Empty if the document is not numbered. For Klartext the following blocks are renumbered after insertion. |
| `{{sys.date}}`, `{{sys.time}}`, `{{sys.file}}`, `{{sys.stem}}` | Date, time, file name, file name without extension |
| `\{{` | Literal `{{` |

A template without parameters can set `"snippet": true` and use Monaco snippet syntax (`${1:Z-5.}`, `${2|M8,M7|}`) for inline tab stops without a form. This keeps simple templates simple.

### Formula parameters
`P3 · M · Core`

**Status:** shipped in P3b (P3.8). The calculation is exact on decimal text, and there are no units.

A formula parameter computes its value from other parameters, for example feed from speed, teeth and chip load: `s * z * fz`. It supports `+ - * / %`, parentheses, `abs floor ceil round sign sqrt ln log sin cos tan asin acos atan`, and `pi`, with angles in degrees. It uses a small safe expression parser, never `eval`. Results use the same formatting options and appear in the form as read-only fields (can be hidden per template). A template with only a formula works as a small calculator that inserts its result.

### Template files and management
`P2 · S · Core` (file-based) · `P3 · M · Core` (manager UI)

**Status:** shipped in P3b (P3.8, P3.9); see [The template manager](../user/templates.md#the-template-manager).

- Built-in templates ship read-only inside the app, in the code database files (`src/lib/data/codes/*.json`). User templates live in the `templates` list of `<config>/codes/<id>.json`, where `<id>` is the code database id, and are merged on top (same template `id` replaces the built-in one whole).
- Editing the JSON file by hand works, and the file reloads when it is saved (*Reload Profiles* on the Tools tab reads the folder again). Sharing means copying the file.
- The manager dialog (shipped, P3.9) lists, groups, adds, duplicates, deletes and reorders the user's templates. It has a body editor with buttons that insert placeholders, a property form for the selected parameter, and a live preview of the generated code. It saves through the file's own document, with the backup and the reload.
- *New Template from Selection* (shipped, P3.8 and P3.9): the selection becomes the body, and the numeric values can become parameters (`Z-5.` → parameter `z` with prefix `Z`).
- Favorites (shipped): a star per template; the starred ones form a "Favorites" group. The stars are a preference kept in the state file, not a member of the template.

Drawings for templates and cycle parameters are proposed in the note [5i-11](#note-5i-11).

<a id="note-5i-11"></a>

### 5i-11 Illustrations for templates and cycle parameters

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** The [template form](../user/templates.md#inserting-a-template) and [Edit Cycle](../user/templates.md#edit-cycle) show a small line drawing beside the fields. The drawing shows the levels and sizes of the cycle. Each size carries the letter of the control. The size of the field you are typing in is highlighted.

```
N40 G99 G83 X20. Y15. Z-32. R2. Q5. F180
```

Here the drawing is a hole seen from the side. With the cursor in field `Q`, the peck step is highlighted and marked `Q`; `R` marks the level above the part, `Z` the hole bottom. In Klartext cycle 200 the same drawing carries `Q203`, `Q200`, `Q201`, `Q202`.

The drawings are SVG made by us, in the theme colours, light and dark. They hold no words and no numbers. They are not to scale and do not move.

**Which templates get a drawing.** 137 of the 257 templates written in the code data (counted on 2026-12-28). A template that a dialect takes over from its parent file is not counted a second time, and takes the drawing with it.

| Family | Templates | Drawing |
|---|---|---|
| Drilling in one stroke, centering | 14 | hole section |
| Peck and chip-break drilling | 17 | hole section, with pecks |
| Drilling on turning controls (face, side, driven tool) | 9 | hole section, lying |
| Tapping | 24 | hole section, tap |
| Boring and reaming | 22 | hole section, boring |
| Holes on a circle or arc | 8 | circle of holes |
| Holes on a line or grid | 9 | row and grid |
| Rectangular pocket | 2 | own |
| Circular pocket, circle and bore milling | 6 | own |
| Slot | 1 | own |
| Thread milling | 1 | own |
| Face milling | 3 | own |
| Turning: roughing and finishing | 5 | own |
| Turning: grooving and parting off | 7 | own |
| Turning: threading | 9 | own |
| Program start, end and modes | 29 | none |
| Tool change, tool data, compensation | 28 | none |
| Subprograms and jumps | 18 | none |
| Offsets, rotation, tilt, machine positions | 31 | none |
| Single moves and dwell | 8 | none |
| Special shapes (engraving, free contour, back boring, spot facing, chamfer, drilling along the tool) | 6 | none |

That is 11 drawings, the hole section in five variants. The variants serve 86 templates.

**What it refuses or leaves alone.** A wrong label can scrap a part, so no drawing is better than a guess.

- A field with no size in the drawing highlights nothing (feed, speed, a mode number, the shift direction of fine boring).
- Edit Cycle shows a drawing only when the [modal state](../user/inspector.md) says absolute positions, or when the cycle's words do not depend on it (Klartext cycles, Sinumerik calls). Otherwise: "No picture: the positions here are incremental, or gEdit does not know."
- A template of your own has no drawing. A built-in cycle whose parameters your code file changes loses its drawing.
- Heidenhain DIN/ISO and Fagor have no templates, so they get no drawing in this item, also not in Edit Cycle.
- A drawing never changes the program.

**What it builds on and what it changes.**

- Forms: `createCycleEditor` (`contrib/cycleForms.ts`) and `app/templateService.ts` open the same `components/forms/FormDialog.svelte`. `FormRenderer.svelte` must report which field has the focus.
- Data, new members: `figure` (the drawing's name) on a `CodeEntry` and on a `TemplateDef`; `anchor` (which size of the drawing this field is) on a `CodeParam` and a `TemplateParam`. The anchor sits on the parameter, so a two-block cycle (`CodeParam.block`) can give the same letter two meanings. Nothing is derived from the letter.
- Readers of the change: `core/codes/load.ts`, `core/codes/resolve.ts` (drops the drawing of a changed entry), `core/templates/load.ts`, `schemas/codes.schema.json`.
- For drilling cycles the anchors can start from `expandRole` (`r-plane`, `depth`, `peck`, `surface` …). Milling and turning cycles have no such roles; their anchors are written by hand. A test checks that anchor and role of a parameter agree.
- New folder `src/lib/components/figures/`: one Svelte component per drawing.

**Steps.**

1. The data members, the loaders and the schema, the drawing area in the form, and the hole section for drilling in one stroke. M.
2. Peck, tapping, boring and the lathe variants of the hole section. M.
3. Hole circle, row and grid. S.
4. Pockets, slot, thread and face milling. M.
5. Turning: roughing, grooving, threading. M.

Each step has tests: every anchor in the data exists in its drawing, and every anchored field highlights. The owner reads each drawing with its letters, control by control, before it is merged.

**What it waits for.** Lanes help (changes code entries and templates) and cycles (changes Edit Cycle). The drawings of step 1 can be made now; the anchors should be written after 5h is merged.

**Decisions for the owner.**

1. Start with the hole section only (steps 1 and 2), and decide about the rest after it? *Proposed: yes.* The other answer means all the drawings before anyone has used one.
2. All shipped templates are still marked "review pending". May a template get a drawing before its own review? *Proposed: yes, when you have checked the drawing and its letters; the pending note stays.* The other answer makes this item wait for the whole template review.

**Recommendation.** Build the smaller form first: steps 1 and 2, the hole section. It serves 86 of the 137 templates with one base drawing. Decide on the rest after using it.

## Code database format

One JSON file per dialect. Built-ins are in `src/lib/data/codes/`, and user additions are in `<config>/codes/`. It replaced the Phase 0 `src/lib/data/blocks/*.json`, which are deleted. The examples below show the shape; the shipped files also use `extends` (a file builds on another, for example `fanuc-lathe` on `fanuc`) and `remove`, and have members this note does not list (see [Your own profiles and code files](../user/profiles.md#code-files-your-own-g-and-m-codes) for the ones a user may write). A JSON Schema ships since P4h: `schemas/codes.schema.json`, a third beside the profile and machines schemas, and a code file that gEdit creates starts with a `$schema` line that points at it in the public repository (`https://raw.githubusercontent.com/CNC-Master-xyz/gEdit/main/schemas/codes.schema.json`). The loader's checks stay the gate; the schema is for an editor that reads it.

```json
{
  "$schema": "https://raw.githubusercontent.com/CNC-Master-xyz/gEdit/main/schemas/codes.schema.json",
  "dialect": "fanuc",
  "version": 1,
  "addresses": {
    "X": { "label": "X axis", "description": "Target position on the X axis." },
    "F": { "label": "Feed", "description": "Feed rate, unit depends on the feed mode (G94/G95)." },
    "S": { "label": "Spindle speed", "description": "Spindle speed, or surface speed under G96." }
  },
  "codes": [
    { "code": "G0", "aliases": ["G00"], "group": "motion", "modal": true,
      "label": "Rapid move", "description": "Moves at rapid rate to the target position." },
    { "code": "G81", "group": "cycle", "modal": true,
      "label": "Drilling cycle", "description": "Feed to depth, rapid out. Active until G80.",
      "params": [
        { "address": "X", "label": "Hole position X" },
        { "address": "Y", "label": "Hole position Y" },
        { "address": "Z", "label": "Hole bottom", "required": true },
        { "address": "R", "label": "Approach plane", "required": true },
        { "address": "F", "label": "Drilling feed", "required": true, "min": 0 }
      ] },
    { "code": "M8", "aliases": ["M08"], "group": "coolant", "label": "Coolant on" }
  ],
  "templates": [
    {
      "id": "drill-g81",
      "label": "Drilling (G81)",
      "group": "Drilling",
      "description": "One hole with a simple drilling cycle, then cancel.",
      "toolbar": true,
      "body": "{{N}}G81 {{x}} {{y}} {{z}} {{r}} {{f}}\n{{N}}G80",
      "params": [
        { "id": "x", "label": "X", "type": "number", "prefix": "X", "decimals": "min1" },
        { "id": "y", "label": "Y", "type": "number", "prefix": "Y", "decimals": "min1" },
        { "id": "z", "label": "Depth", "type": "number", "prefix": "Z", "decimals": "min1", "required": true, "max": 0 },
        { "id": "r", "label": "Approach plane", "type": "number", "prefix": "R", "decimals": "min1", "default": 2 },
        { "id": "f", "label": "Feed", "type": "number", "prefix": "F", "decimals": 0, "min": 1, "remember": true }
      ]
    }
  ]
}
```

Klartext uses the same structure. `code` holds keywords and cycle identifiers, and cycle parameters are Q addresses:

```json
{
  "dialect": "heidenhain",
  "version": 1,
  "codes": [
    { "code": "L", "group": "motion", "label": "Straight line", "description": "Linear move to the target point." },
    { "code": "CYCL DEF 200", "group": "cycle", "label": "Drilling",
      "params": [
        { "address": "Q200", "label": "Safety distance above surface" },
        { "address": "Q201", "label": "Depth (negative = into material)" },
        { "address": "Q206", "label": "Plunge feed" },
        { "address": "Q202", "label": "Depth per infeed" }
      ] }
  ],
  "templates": [
    { "id": "tool-call", "label": "Tool call", "group": "Tool change",
      "body": "{{N}}TOOL CALL {{t}} Z {{s}}",
      "params": [
        { "id": "t", "label": "Tool", "type": "integer", "min": 0, "required": true },
        { "id": "s", "label": "Speed", "type": "integer", "prefix": "S", "min": 0 }
      ] }
  ]
}
```

Schema notes:

- `dialect` is the code database id (`fanuc`, `heidenhain`). Profiles point to it with their `codes` field ([dialect-profiles.md](dialect-profiles.md#schema-overview)), so several profiles can share one database.
- `codes[].code` is matched case-insensitively against the tokenizer's words, and `aliases` covers zero-padded forms. Codes with a decimal part (`G54.1`) are listed explicitly.
- `group` is free text but drives completion sorting and the inspector's modal-state grouping (`motion`, `plane`, `distance`, `feedmode`, `offset`, `compensation`, `cycle`, `spindle`, `coolant`, `program`).
- `pitchFeed: true` marks tapping and threading codes, whose feed is tied to the pitch. Feed and speed scaling use it to skip those blocks.
- Four fields were added by bug-fix round 1. `ownWords` lists addresses that, written behind the code in its block, are words of the code and not of the path (Klartext `M128 F800`, `PLANE … F`, cycle 19's `F`): feed scaling, the tool list and both modal interpreters skip the whole word. `CodeParam.block` (1 or 2) says which block of a two-block cycle (`G71`–`G76`) a word belongs to, so the inspector and the hover read each line for what it is. `CodeParam.decimals` lets a word counted as a "count" be a real number (Euler angles, tool-direction components). `review: "pending"` marks an entry written or changed from the control manuals and not yet reviewed by the owner; the app does not show it, and the owner deletes it as the sign-off.
- `params` on a code describes the words that belong to it. The same parameter schema (`label`, `required`, `min`, `max`, `type`, `choices`) is used by template params and by script params ([scripting.md](scripting.md#parameters)), so one form engine serves all three.
- Migration from `blocks/*.json` (done in P3b, the old files are deleted): object key → `id`, `Text` → `label`, `Description` → `description`, `Button` → `toolbar`, `TextBlock` → `body`. The loader no longer reads the old format.

## Authoring rules for content

- Every label and description is written by contributors in their own words, short and factual. Do not copy text from control manuals or commercial software. Parameter names and code numbers are facts and are fine.
- The first release covers only the CAM-output subset per dialect ([syntax/](syntax/)). A missing entry is shown as unknown, never guessed.
- Machine-builder-specific cycles and conversational functions are not added to the built-in dictionaries.
