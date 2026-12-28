# Dialect profiles

A **profile** is everything gEdit knows about one kind of NC file: extensions and detection, comment and block-number syntax, how tool calls look, how to number blocks, colors, editing behavior, formatting on load and save, compare defaults and tool-list rules. Nearly every NC-aware feature reads the profile of the active document, so it is the central configuration object.

Tag format: `Priority · Size · Delivery`.

> **Status.** Design note from 2026-09-19. What shipped is described in the user guide ([Dialects](../user/dialects.md), [Machines](../user/machines.md), [Your own profiles and code files](../user/profiles.md)); where this note and the guide differ, the guide is right. Status per section: the profile model, detection, the outline, numbering, the generated grammars, `extends`, user profiles with a lean editor (the JSON in a tab, a Profiles page, a test on the open program) and the editing options (including `autoSpace` and `autoNumber`, P4c) shipped; the JSON Schemas of profiles, machines and code files, per-profile `colors`, per-profile `tabWidth` and `rulers`, and a form generated from the schema with a live preview shipped in P4h (§6.10 of the Phase 4 plan); load and save formatting, per-profile `completion`, `autoIndent` and `highlight` did not (backlog). The JSON examples below are the Phase 1 shape: the shipped files carry more members (see `src/lib/data/profiles/`).
>
> **Note of 2026-12-06.** Kept as the design note of profiles: `extends`, user profiles, machine configurations and the profile form are built (M6, M13, P4h). The built-in profiles are six JSON files in `src/lib/data/profiles`. For a summary of how gEdit is built, see [architecture.md](architecture.md).

## Where the knowledge was, and where it is

*Historical note.* Before Phase 1 the dialect knowledge was spread over hardcoded files (`src/lib/utils/dialects.ts`, `detectLanguage.ts`, `gcodeParser.ts`, `src/lib/languages/*.ts` and `src/lib/data/blocks/*.json`). Phase 1 moved all of it into JSON profiles and the code database, and those files are gone. Built-in profiles are JSON files shipped with the app (`src/lib/data/profiles/`), the TypeScript code is generic (detection scoring, an outline rule runner, grammar generators that read the profile), and adding a dialect means adding a profile and a code database, plus a grammar only if the syntax family is new. The migration steps at the end of this note are all done.

## Profile model

### Built-in and user profiles
`P1 · M · Core` (built-ins as JSON) · `P2 · M · Core` (user profiles with `extends`)

**Status:** `extends` for the built-in profiles shipped in M6, user profiles in M13. The choice of a profile by hand is kept per file (M7).

- Built-in profiles: `fanuc-gcode` (milling), `fanuc-lathe` (a child of it), `heidenhain-klartext`, `okuma-osp`, `sinumerik` (turning) and `sinumerik-mill` (the Phase 1 plan called the Siemens one `sinumerik-gcode`). Built-ins are read-only in the app bundle.
- User profiles live in `<config>/profiles/*.json`. A user profile names a parent with `extends` and contains only the fields it changes. Objects merge deeply, and arrays and scalar values replace. A typical use is one profile per machine, sharing a base dialect but with a different extension, folder or numbering step.
- Each profile registers its own Monaco language id (its `id`), so profiles with different comment syntax or keywords can be highlighted differently.
- An open document can switch profiles manually (existing selector in the ribbon; later also in the status bar). The choice is remembered per file path (P2).

Example user profile:

```json
{
  "id": "mill3",
  "name": "Mill 3 (Fanuc)",
  "extends": "fanuc-gcode",
  "files": { "defaultExtension": "nc", "openFolder": "D:/CAM/mill3/out" },
  "detect": { "folders": ["D:/CAM/mill3"] },
  "numbering": { "step": 5, "digits": 4 }
}
```

### Format choice

JSON, described by three JSON Schemas (draft 2020-12) in `schemas/`: `profile.schema.json` (one profile file), `machines.schema.json` (`machines.json`) and `codes.schema.json` (a code file); the plan named one. They are written by hand from the types and tested against the loader's checks on the built-in files, the fixtures and a set of broken patches (accepted by the code means accepted by the schema; refused by the code means refused by the schema or listed with its reason as a rule JSON Schema cannot say). The app never validates with them: the loader's checks (`src/lib/core/profiles/validate.ts`) decide, and the schemas serve the profile form and an editor that reads them. A new profile, code file or machines file starts with `"$schema": "https://raw.githubusercontent.com/CNC-Master-xyz/gEdit/main/schemas/<file>"` (the public repository; a file that exists is never changed to add it). Reasons for JSON: it needs no extra parser in TypeScript, and serde reads it in Rust. The downside is escaped backslashes in regexes (`"\\d+"`). The [pattern tester](#profile-editor) (*Test Profile on Document*) reduces that pain.

## Schema overview

| Section | Fields | Used by |
|---|---|---|
| (top level) | `id`, `name`, `version`, `extends`, `grammar` (`iso` \| `klartext`, later `sinumerik` \| `okuma`), `codes` (code database id) | Everything |
| `files` | `extensions[]`, `defaultExtension`, `openFolder`, `saveFolder`, `encoding` (`keep` \| `ascii` \| `latin1` \| `utf8`), `lineEnding` (`keep` \| `crlf` \| `lf` \| `cr`), `newFileLineEnding` | Open/save dialogs, [encoding](editor-core.md#encoding-and-line-endings) |
| `detect` | `extensions{ext: weight}`, `content[{pattern, weight}]`, `folders[]`, `priority` | [Detection](#detection) |
| `syntax` | `caseSensitive`, `comments[{start, end}]`, `sectionHeading`, `continuation`, `blockSkip{chars, position, levels}`, `blockNumber{prefix, altPrefixes, mode, mandatory}`, `decimalSeparator`, `decimalPointSignificant`, `wordSeparatorRequired`, `incrementalPrefix`, `variables`, `keywords[]`, `maxLineLength` | Tokenizer, grammar, all transforms |
| `addresses` | `tool`, `feed`, `rapid`, `spindle`, `axes[]`, `arcCenter[]`, `arcCenterMode` (`incremental` \| `absolute`) | Scaling, arithmetic, geometry, checks |
| `toolCall` | `trigger`, `tool`, `toolFrom` (`same-line` \| `same-line-or-last`) | Program map, navigation, tool list |
| `program` | `start[]`, `end[]` | Numbering restart, split/join, checks |
| `outline` | `[{kind, pattern}]` | [Program map](#outline-program-map) |
| `numbering` | See [Numbering](#numbering) | Renumber, go to block, auto-number |
| `numberFormat` | `decimals` (`keep` \| n), `trailingZeros`, `keepPoint`, `plusSign` | [Number formatting](nc-transformations.md#number-formatting) |
| `editing` | `forceUppercase`, `preventLineJoin`, `autoSpace`, `autoNumber`, `autoIndent`, `tabWidth`, `rulers[]`, `completion` | [Typing behavior](editor-core.md#typing-behavior-for-nc-code) |
| `onLoad` / `onSave` | See [Load and save formatting](#load-and-save-formatting) | File handling |
| `compare` | `ignoreBlockNumbers`, `ignoreWhitespace`, `ignoreComments`, `ignoreCase`, `ignoreNumberFormat` (`tolerance` was cut, see [file-compare.md](file-compare.md#ignore-options)) | [File compare](file-compare.md#ignore-options) |
| `toolList` | `description` (`above` \| `below` \| `trailing` \| `auto`), `commentFilter`, `extraFields[]`, `collapseOffsetDigits`, `dropLeadingZeros` | [Tool list](nc-transformations.md#tool-list) |
| `highlight` | `[{match, role \| color, extend}]` | [Colors](#tokenizer-and-colors) |
| `colors` | `{dark: {role: color}, light: {...}}` | [Colors](#tokenizer-and-colors) |
| `machineParams` (P4h additions) | `extraAxes {source, verify}` and `builderCodes {letters, example, source, verify}`: whether a machine of the profile may list extra axes (names of 2 to 8 letters) and machine builder codes; `sinumerik.json` offers both. The machine's own list is `extraAxes`/`builderCodes` in `machines.json`, read into `syntax.extraAxisNames` | [Machines](../user/machines.md#sinumerik-extra-axes-and-machine-builder-codes) |

All patterns are ECMAScript regular expressions, matched per line and case-insensitively unless `syntax.caseSensitive` is set. Code patterns see the line with comments masked by the tokenizer (strings stay, because tool names can be strings), so `(T1 M6)` in a comment never counts as a tool change. Only `outline` rules of kind `comment` and `section` see the raw line. Named groups (`tool`, `name`, `text`) supply the values shown in the UI. Lists are JSON arrays, never delimiter-separated strings.

CAM output is often packed (`N10T1M6`), and `\b` finds no boundary between a digit and the next address letter. Code patterns therefore use `(?<![A-Z])` before the address and `(?!\d)` after the number instead of `\b`.

## Example: Fanuc

```json
{
  "$schema": "https://raw.githubusercontent.com/CNC-Master-xyz/gEdit/main/schemas/profile.schema.json",
  "id": "fanuc-gcode",
  "name": "Fanuc (ISO)",
  "version": 1,
  "grammar": "iso",
  "codes": "fanuc",
  "files": {
    "extensions": ["nc", "tap", "cnc", "eia", "iso", "txt"],
    "defaultExtension": "nc",
    "encoding": "keep",
    "lineEnding": "keep",
    "newFileLineEnding": "crlf"
  },
  "detect": {
    "extensions": { "nc": 3, "tap": 3, "cnc": 2, "eia": 2, "iso": 2 },
    "content": [
      { "pattern": "^\\s*%\\s*$", "weight": 5 },
      { "pattern": "^\\s*[O:]\\d{1,8}(?!\\d)", "weight": 5 },
      { "pattern": "^\\s*N\\d+", "weight": 1 },
      { "pattern": "^\\s*(N\\d+\\s*)?[GM]\\d{1,3}(\\.\\d)?(?![\\d.])", "weight": 1 }
    ]
  },
  "syntax": {
    "comments": [{ "start": "(", "end": ")" }],
    "blockSkip": { "chars": "/", "position": "either", "levels": true },
    "blockNumber": { "mode": "prefix", "prefix": "N", "altPrefixes": [], "mandatory": false },
    "decimalSeparator": ".",
    "decimalPointSignificant": true,
    "wordSeparatorRequired": false,
    "variables": "#\\d+",
    "keywords": ["GOTO", "IF", "THEN", "WHILE", "DO", "END"]
  },
  "addresses": {
    "tool": "T", "feed": "F", "spindle": "S",
    "axes": ["X", "Y", "Z", "A", "B", "C"],
    "arcCenter": ["I", "J", "K"], "arcCenterMode": "incremental"
  },
  "toolCall": { "trigger": "(?<![A-Z])M0*6(?!\\d)", "tool": "(?<![A-Z])T(?<tool>\\d+)", "toolFrom": "same-line-or-last" },
  "program": {
    "start": ["^\\s*O(?<name>\\d+)"],
    "end": ["(?<![A-Z])M0*(30|2)(?!\\d)"]
  },
  "outline": [
    { "kind": "program", "pattern": "^\\s*O(?<name>\\d+)" },
    { "kind": "comment", "pattern": "^\\s*\\((?<text>[^)]*)\\)\\s*$" },
    { "kind": "stop", "pattern": "(?<![A-Z])M0*[01](?!\\d)" }
  ],
  "numbering": {
    "start": 10, "step": 10, "digits": 0, "max": 99999, "onOverflow": "wrap",
    "spacesAfter": 1,
    "skipStartingWith": ["%", "O", "("],
    "skipEmpty": true,
    "restartAtProgramStart": true,
    "references": [
      { "trigger": "(?<![A-Z])M99(?!\\d)", "addresses": ["P"] },
      { "trigger": "(?<![A-Z])GOTO", "addresses": ["GOTO"] }
    ]
  },
  "editing": { "forceUppercase": true, "preventLineJoin": true, "tabWidth": 4 },
  "onLoad": { "stripNul": true },
  "compare": {
    "ignoreBlockNumbers": true, "ignoreWhitespace": true, "ignoreComments": false,
    "ignoreCase": true, "ignoreNumberFormat": true
  },
  "toolList": { "description": "auto", "commentFilter": "^[-*=_\\s]*$", "dropLeadingZeros": true }
}
```

Notes on this example:

- `toolFrom: "same-line-or-last"`: many posts preselect the next tool with a bare `T` word right after a tool change, so a `T` word alone is not a tool change. The change is the `M6` line, and its tool is the `T` on the same line or the last `T` before it.
- `.min` is left out on purpose: it is the Okuma OSP main-program extension ([syntax-okuma.md](syntax/syntax-okuma.md#111-extension-conflict-min)) and belongs to the `okuma-osp` profile, which exists since M8. The shipped Fanuc profile also lists `ncc` and `ptp`, and its detection weights are the ones above.
- The Fanuc lathe child profile changes the rules that differ for turning ([syntax-fanuc.md](syntax/syntax-fanuc.md#41-profiles-the-same-code-means-different-things)): every `T` word is a tool change (with `collapseOffsetDigits` in the tool list), and `G70`–`G73` get a reference rule for their `P`/`Q` block numbers. The milling profile must not have that rule, because on mills `G73` is peck drilling and its `Q` is a peck depth.

## Example: Heidenhain Klartext

```json
{
  "$schema": "https://raw.githubusercontent.com/CNC-Master-xyz/gEdit/main/schemas/profile.schema.json",
  "id": "heidenhain-klartext",
  "name": "Heidenhain Klartext",
  "version": 1,
  "grammar": "klartext",
  "codes": "heidenhain",
  "files": { "extensions": ["h"], "defaultExtension": "h", "encoding": "keep", "lineEnding": "keep", "newFileLineEnding": "crlf" },
  "detect": {
    "extensions": { "h": 10 },
    "content": [
      { "pattern": "^\\s*(\\d+\\s+)?BEGIN\\s+PGM\\b", "weight": 5 },
      { "pattern": "^\\s*(\\d+\\s+)?TOOL\\s+CALL\\b", "weight": 5 },
      { "pattern": "^\\s*\\d+\\s+(L|CC|C|CR|LBL)\\b", "weight": 1 },
      { "pattern": "\\bFMAX\\b", "weight": 1 }
    ]
  },
  "syntax": {
    "comments": [{ "start": ";", "end": null }],
    "sectionHeading": "^\\s*\\d+\\s+\\*",
    "continuation": "~\\s*$",
    "blockSkip": { "chars": "/", "position": "after-number" },
    "blockNumber": { "mode": "leading-integer", "mandatory": true },
    "decimalSeparator": ".",
    "decimalPointSignificant": false,
    "wordSeparatorRequired": true,
    "incrementalPrefix": "I",
    "variables": "Q[LRS]?\\d+"
  },
  "addresses": { "feed": "F", "rapid": "FMAX", "spindle": "S", "axes": ["X", "Y", "Z", "A", "B", "C"] },
  "toolCall": { "trigger": "\\bTOOL\\s+CALL\\s+(\\d|\"|QS\\d)", "tool": "TOOL\\s+CALL\\s+(?<tool>\\d+(\\.\\d)?|\"[^\"]+\"|QS\\d+)", "toolFrom": "same-line" },
  "program": { "start": ["\\bBEGIN\\s+PGM\\s+(?<name>\\S+)"], "end": ["\\bEND\\s+PGM\\b"] },
  "outline": [
    { "kind": "section", "pattern": "^\\s*\\d+\\s+\\*\\s*-?\\s*(?<text>.*)$" },
    { "kind": "comment", "pattern": "^\\s*\\d+\\s*;\\s*(?<text>.*)$" },
    { "kind": "label", "pattern": "\\bLBL\\s+(?<name>\\S+)" },
    { "kind": "stop", "pattern": "\\b(STOP|M0?[01])\\b" }
  ],
  "numbering": { "mode": "consecutive", "start": 0, "step": 1 },
  "editing": { "forceUppercase": false, "preventLineJoin": true }
}
```

The tool-call trigger requires a tool number, name or `QS` parameter, because a `TOOL CALL` with only `S` or `F` changes the speed, not the tool. The block-skip position and the continuation rules are marked "verify" in [syntax-heidenhain.md](syntax/syntax-heidenhain.md). The profile makes them easy to correct without code changes.

## Sections in detail

### Detection
`P1 · S · Core`

**Status:** shipped in Phase 1, extended in M8, M9 and M12.5.

Replaced the `switch` of the old `detectLanguage.ts`:

1. If a profile lists a folder that contains the file, that profile wins.
2. Otherwise, each profile gets a score: its extension weight plus the weights of content patterns that match within the first 400 non-empty lines (the limit of Phase 0). A line counts only for its strongest matching pattern.
3. The highest score wins. Ties go to the higher `priority`, then to user profiles over built-ins, then to the current or default profile.
4. A manual choice by the user for a file path is remembered and overrides detection (shipped in M7). Detection since M9 and M12.5 does more than this list: see [Dialects](../user/dialects.md#which-dialect-a-file-gets).

### Outline (program map)
`P1 · S · Core`

**Status:** shipped in Phase 1.

Replaced the branches of the old `gcodeParser.ts` with a generic runner. Tool entries come from `toolCall`. `outline` adds more kinds (`program`, `section`, `comment`, `label`, `stop`, `subprogram-call`). For each line, the first matching rule wins. The display text comes from the named groups. The kinds have fixed icons in the program map. Comment lines inside a tool segment can be shown as children of the tool, which gives a two-level tree (tool → operation comments) for typical CAM output.

### Numbering
`P1 · S · Profile` (fields) · consumed by [renumber](nc-transformations.md#renumber-blocks)

**Status:** shipped in Phase 1, with reference-aware renumbering added in M6 (`references[]`).

`mode`: `free` (default: any start and step) or `consecutive` (Klartext: every logical block, from `start` in steps of 1, no gaps allowed). How a block number is recognized (`N` prefix or leading integer, and the `altPrefixes` a renumber rewrites to the prefix) comes from `syntax.blockNumber`. Built: `start`, `step`, `digits`, `max`, `onOverflow` (`wrap` \| `stop`), `spacesAfter`, `skipStartingWith[]`, `skipEmpty`, `onlyNumbered`, `restartAtProgramStart`, `references[]`. Not built (the advanced options of the roadmap's Phase 4, [plan P4d](phase-4-implementation.md#p4d-renumber-all-of-it)): `fitToMax`, `alignColumn`, `everyNth`, `skipContaining[]`, `skipFirst`, `skipLast`, `startTrigger` + `startAfterTrigger`, `promptBeforeRenumber`. The automatic number on Enter is built in P4c, but as the member `editing.autoNumber`, not a `numbering` member (see [Editing](#editing)).

### Editing
`P2 · S · Profile`

**Status:** `forceUppercase` and `preventLineJoin` (M13) and `autoSpace` and `autoNumber` (P4c) are read. The two P4c members are optional booleans; **absent means off, in every built-in profile too** (no built-in profile file carries them), and a non-boolean is reported by path. See [Typing options in a profile](../user/profiles.md#typing-options-in-a-profile). `tabWidth` (1 to 16) and `rulers` (at most 8 columns) shipped in P4h and win over the settings for a document of the profile (`rulers` per editor pane; the aligned compare view uses the settings' rulers); no built-in profile sets either. `autoIndent` and a `completion` mode are not built; the global editor settings apply.

`forceUppercase` (comments excluded), `preventLineJoin`, `autoSpace`, `autoNumber`, `autoIndent`, `tabWidth`, `rulers` (for example the control's maximum block length), `completion` (`auto` \| `manual` \| `off`). Values missing in a profile fall back to the global editor settings.

### Load and save formatting
`P2 · S · Core`

**Status:** not built, except `onLoad.stripNul` (Phase 1). What to build of the rest is proposed in the note [5i-03](#note-5i-03).

- `onLoad`: `stripNul` (default on, reported), `tabsToSpaces`, `insertSpaces`. Any change made on load marks the document modified and is listed in the status bar, so the user knows the file will differ when saved.
- `onSave`: `trimTrailingWhitespace`, `finalNewline` (`keep` \| `add` \| `remove`), plus `files.encoding` and `files.lineEnding`. Characters that the target encoding cannot represent block the save with a list of lines, instead of being replaced silently.

<a id="note-5i-03"></a>

### 5i-03 Load and save formatting per profile

*Proposed on 2026-12-28, not read by the owner yet.*

**What it does.** Two settings in a profile, set on the profile's form, under **When a file is saved**. Both are off in every built-in profile, so a user turns them on in a profile of their own ([profiles](../user/profiles.md)).

- **Remove blanks at the end of lines.**
- **Line end after the last line:** *as it is* (default) or *always add one*.

They act when the file is written, and the text on the screen changes with it, as one undo step. Disk and screen agree. `·` is a blank:

```
before Save      N10 G0 X0 Y0···
after Save       N10 G0 X0 Y0
```

The status bar says *Saved part.nc · removed blanks at the end of 214 lines*.

**What it refuses or leaves alone.**

- Opening a file changes nothing. The one exception stays what it is today: NUL characters.
- Save on a file with no changes writes nothing, so it is not formatted. **Save As** writes, so it is.
- A locked or read-only document saved under another name is written as it is. So are `.json` and `.py` files, among them gEdit's own configuration files.
- A cancelled or failed save leaves the text on the screen untouched.
- Nothing else on a line is changed. Encoding and line ending of an opened file are kept.

It needs no NC reader. A blank at the end of a line carries no meaning in the supported dialects; the Klartext `~` is found with blanks behind it too.

**What it builds on and what it changes.**

- `write` in `app/fileOps.ts`, the one path of Save, Save As, Save All, closing and quitting. The formatted text is encoded and written; only after a good write is the same change made in the editor (`applyLines`), and the document marked clean. If the text was edited while the file was being written, it is left alone and stays marked as changed.
- A pure function in `core/text` beside `codec.ts`.
- New profile member `onSave: { trimTrailingWhitespace, finalNewline: "keep" | "add" }`, in `schemas/profile.schema.json`, `core/profiles/types.ts` and `validate.ts`. The profile form is generated from the schema.
- No crate change.

Departures from the [design section](dialect-profiles.md#load-and-save-formatting):

- `onLoad.tabsToSpaces` and `insertSpaces` are dropped. A file that changes by being opened is against gEdit's rule that a program opened and saved is the same, byte for byte. **Insert Spaces** is a command already.
- `finalNewline: remove` is left out; we know of no use for it.
- Encoding and line ending per profile are already settled in the profile: `files.encoding` and `files.lineEnding` are always `keep`, and `files.newFileLineEnding` sets new files. A character the encoding cannot store already stops the save and asks. Nothing to build.

**Steps.**

1. The function, the profile member and its form entry, the save path, the user guide. Tests: every way of saving, a cancelled and a failed write, undo, an unchanged file, a tape leader, a file without the setting is the same byte for byte. M.

**What it waits for.** The app lane changes `app/fileOps.ts` and the settings dialog (5f); build after it has merged.

**Decisions for the owner.**

1. Is this needed at all? Proposed: yes, if a control or a transfer program of yours stumbles over blanks at line ends or a missing last line end. If you know no such case, the other answer is to close it, and nothing is lost but the item.
2. Should an edited profile be the only way to switch it on? Proposed: yes, as the item says (per profile). A general setting would be quicker to find, but would also touch programs of controls you did not think of.

**Recommendation.** Build the smaller form (save only, two options), or close it. It is convenience, and every rewrite at save time is a risk that must earn its place.

### Tokenizer and colors
`P1 · M · Core` (generated grammar, role colors) · `P2 · S · Core` (per-profile colors, extra rules)

**Status:** the generated grammars (`iso`, `klartext`, Sinumerik, Okuma) and the role colors shipped; per-profile `colors` shipped in P4h; `highlight` was not built (an owner decision of P4h). Coloring lines by motion shipped in P3a as a mark beside the line (see [Understanding a block](../user/inspector.md#motion-colours)).

- `grammar` selects a Monarch grammar generator. `iso` covers Fanuc-style word-address code. It is generated from `syntax` (comment delimiters, block-number prefix, skip mark, variables) and the code database keywords. `klartext` is hand-written but reads the same `syntax` fields. Sinumerik (strings, `;` comments, function-style cycle calls) and Okuma OSP (alphanumeric sequence names, `=` addresses, `V` variables) differ too much for `iso` and get their own grammars, following the rule order in [syntax-sinumerik.md](syntax/syntax-sinumerik.md#38-monarch-rule-order-proposal) and [syntax-okuma.md](syntax/syntax-okuma.md#38-monarch-rule-order-proposal).
- The colours follow the tokens (bug-fix round 1): the grammar rules for free text, `colon` words, call targets, `labelAfter` and `declareAfter` names, plain text runs and name-shaped keywords are written to give the same pieces as the tokenizer (Klartext cycle names, program names and paths are one piece of text, `VC:120` and `#5` one word, Fanuc free text and four-digit G/M codes are right, Okuma names and block numbers are whole, the Sinumerik jump target and `DEF` names are coloured). `differential.test.ts` compares grammar and tokens over the fixtures, a second test runs Monaco's own tokenizer, and the few differences that are reasoned are listed as waivers in the first test ([TODO.md](archive/todo-2026-12.md)).
- Tokens carry roles: `blockNumber`, `skip`, `gcode`, `mcode`, `axis`, `arcCenter`, `feed`, `spindle`, `tool`, `variable`, `keyword`, `comment`, `section`, `programMarker`, `number`, `string`, `operator`, `invalid`.
- Each token is emitted as `role.profileId` (for example `feed.fanuc-gcode`). The app generates one Monaco theme for light and one for dark: base rules per role, plus the user's role colours (Settings ▸ Appearance ▸ Code colours), then per-profile overrides from `colors` (built-in < user < profile; each colour at least 4.5:1 against its theme's editor background, or the profile is refused; the print uses the same colours). Monaco matches the more specific rule, so profiles can color differently even though a Monaco theme is global.
- `highlight` adds ordered extra rules before the defaults, for example `{ "match": "M0?[01]\\b", "role": "stop" }` or `{ "match": "G0?0\\b", "color": "#e5534b", "extend": "line" }`. `extend` colors the following digits, the following letters, or the whole line.
- Profile changes re-register the grammar (`setMonarchTokensProvider`) and regenerate the theme without a restart.
- Coloring whole lines by the active motion mode (rapid vs. feed vs. arc) needs modal state, which Monarch cannot track. It is done with decorations from the modal interpreter (P3).

## Profile editor
`P2 · M · Core`

**Status:** a lean editor shipped in M13 (the JSON in a tab, a Profiles page, *Test Profile on Document*, the pattern tester described below). The form generated from the schema and the live preview shipped in P4h as *Edit Profile in Form* (`profile.editInForm`; the form is shown inline on the Profiles page, because the Settings dialog is a modal and cannot open another over itself; the palette opens it as a dialog). Deviations from this note: `extends` and `id` are not editable in the form, the members that are long rule lists (variants, channels, numbering references and calls, compare cycle names) are shown as JSON with *Open as JSON*, and a profile built on another keeps its own `name` and `shortName`. Settings asks before it drops unsaved form changes. The sample programs are synthetic, one per grammar and machine type (`src/lib/data/samples`).

A page in the settings dialog ([settings-ui.md](settings-ui.md#settings-dialog)):

- List of profiles. Built-ins are marked read-only and can be duplicated into a user profile with `extends`. User profiles can be renamed, deleted (with confirmation) and reordered (the order is the detection tie-break).
- One form per section, generated from the JSON Schema with help text per field.
- Pattern tester: paste sample lines, and see which rules (detection, outline, tool call, program start/end, numbering skips) match and what they capture.
- Live preview: a small read-only editor with a sample program for the profile, re-highlighted as colors or rules change.
- Open the profile as JSON in a tab (advanced), and import or export a single profile file.

## Migration steps

*Done.* All six steps were carried out (1 to 4 in Phase 1, 5 in M13, 6 in M6 and M8); the list stays as the record of the order.

1. Write TypeScript types and the JSON Schema. Convert the hardcoded data of Phase 0 into `fanuc-gcode.json` and `heidenhain-klartext.json`. Load them at startup. Behavior stays identical, which is checked with sample-file tests for detection and the program map. (P1)
2. Replace `detectLanguage.ts` with profile scoring and `gcodeParser.ts` with the outline runner. (P1)
3. Generate the ISO grammar from the profile, and parameterize the Klartext grammar. (P1)
4. Move completions and blocks into the code database. (P1/P2)
5. User profiles with `extends`, then the profile editor. (P2)
6. Add the Fanuc lathe child profile, then Sinumerik and Okuma OSP profiles and grammars from the syntax notes. (P2)
