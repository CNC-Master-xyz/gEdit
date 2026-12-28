// Machine configurations: everything gEdit says about a machine (plan §7.15, AD-31).
// One namespace per feature (plan AD-14), so three work packages share this file:
// WP6.10 (the status item, the picker and the Settings ▸ Machines page), WP6.8 (what the
// service in `stores/machines.ts` says out loud, grouped at the bottom) and WP6.9 (the
// three refusals of `core/machines/numbers.ts`). I6 merged the WP6.8 and WP6.10 files and
// added the `numbers` block; `reloadFailed` and `openFileFailed` were written twice with
// the same text and are kept once.
//
// Machine names, profile names, preset labels, variant labels and code labels are **data**
// and stay untranslated (contrib README rule 3): a preset label such as "Increments of
// 0.001 mm (IS-B): X50 is 0.050 mm, X50. is 50 mm" is written in the profile JSON, reviewed
// by G10, and shown here as it stands.
//
// Two wordings are deliberate and should not be softened:
//   - "assumed" for everything that does not come from a machine the user chose. Without a
//     machine, how the control reads a written number is a documented default of the
//     dialect, not a fact about the machine on the shop floor (AD-31 "No machine, no
//     guess").
//   - every parameter in the tooltip names its source, so a value can be checked rather
//     than believed.

import type { Messages } from '../types';

export default {
  category: 'Machines',

  // Commands (§7.13: no default shortcuts)
  setMachine: 'Change Machine…',
  manage: 'Manage Machines…',
  openFile: 'Open Machines File',
  /** M13 (P13, §7.13; WP13.3): a picked machines file merged in, validated like a hand edit. */
  import: 'Import Machines…',
  /** M13: the whole machines file saved where you choose. */
  export: 'Export Machines…',

  /**
   * `machines.import` / `machines.export` (M13, WP13.3, §4). The file is the whole of
   * `machines.json`: export saves a copy anywhere, import adds the machines of a picked file
   * to the ones you have. One summary line says what happened.
   */
  transfer: {
    // Import
    title: 'Import machines',
    pickTitle: 'Choose a machines file to import',
    none: 'The file holds no machines.',
    done_one: '{count} machine imported.',
    done_other: '{count} machines imported.',
    renamed_one: '{count} was renamed because its name was already in use.',
    renamed_other: '{count} were renamed because their names were already in use.',
    inactive_one: '{count} cannot be used yet: its dialect is not loaded or does not accept it (see the list).',
    inactive_other: '{count} cannot be used yet: their dialect is not loaded or does not accept them (see the list).',
    skipped_one: '{count} was not valid and was left out.',
    skipped_other: '{count} were not valid and were left out.',
    foldersNotTaken: 'Machine folders belong to one computer and were not imported.',
    full: 'A machines file holds at most {max} machines.',
    unreadable: 'That file is not a machines file',
    notJson: 'That file is not valid JSON',
    tooBig: 'That file is larger than 1 MiB',

    // Export
    exported: 'Your machines were saved to {file}',
    exportFailed: 'The machines could not be exported',
  },

  // Status item
  item: 'Machine: {name}',
  itemNone: 'Machine: none',
  assumed: 'assumed',
  noParams: 'The {profile} dialect has no machine parameters, so there is nothing to choose.',

  // Tooltip (one line per effective parameter, each with where it came from)
  tooltip: {
    machine: 'Machine: {name}',
    none: 'No machine. The values below are what the dialect documents, and they are assumed.',
    hint: 'Click to choose a machine.',
  },

  // Parameter labels, shared by the tooltip and the form
  param: {
    numberInput: 'How the control reads numbers',
    numberInputHelp:
      'It decides what a written number means — above all whether a word without a decimal point is a count of input increments.',
    numberInputUnconfirmed:
      'A preset marked "unconfirmed" is the usual setting for this kind of control, not one checked against your machine. Compare it with your machine\'s parameters before you rely on it.',
    pointlessFeeds: 'Point-less feeds',
    pointlessFeedsHelp: 'How the control counts a feed written without a decimal point.',
    /** The rest of the explanation, folded away behind "More" (settings layout step 3). */
    pointlessFeedsMore:
      'Machine parameters can change the steps of the feed per minute, of the feed per revolution, or of both; each choice says the steps it means on this kind of control. It applies to the increment presets only: with "as written" every feed is read as written. Without a machine gEdit never assumes it.',
    units: 'Units at power-on',
    unitsHelp: 'What the control measures in until the program says otherwise.',
    diameter: 'Diameter programming at power-on',
    diameterWords_one: '{words} is a diameter at power-on',
    diameterWords_other: '{words} are diameters at power-on',
    diameterHelp: 'Turn this off for a control that is set to radius programming.',
    name: 'Name',
    nameHelp: 'What this machine is called in the status bar and the picker.',
    notes: 'Notes',
    notesHelp: 'Your own note about this machine; gEdit only stores it.',
    profile: 'Dialect',
    profileHelp: 'The dialect this machine runs. It cannot be changed afterwards.',
    modal: 'Power-on code, group {group}',
    modalHelp: 'What is in effect before the program sets it.',
    /** P4h (§6.10 rule 13; T123): only on a profile that offers it (the Siemens profiles). */
    extraAxes: 'Extra axes',
    extraAxesHelp:
      'Axis names of more than one letter that the machine builder set up, such as AA. A Siemens control writes them with an equals sign (AA=90); some machines also take AA90. gEdit then reads both as a move of that axis, and Translate, Rotate and Mirror leave that axis as written. On a standard Siemens control AA90 alone is the name of a program, so list a name only if your machine reads it as an axis. Separate the names with commas and write "rotary" after a name that turns in degrees, for example: AA, BB rotary. Leave it empty if the machine has none. The colour of such a word in the editor does not change.',
    /** P4h (§6.10 rule 14; T123). `{example}` is data from the profile (`G810-G829`). */
    builderCodes: 'Machine builder codes',
    builderCodesHelp:
      'Codes the machine builder added, as a list such as {example}. The hover and the block inspector name them as codes of the machine builder; the scripts treat them as codes gEdit does not know.',
  },

  /** P4h (§6.10 rules 13, 14; T123): the two fields' problems, and how hover and the inspector name such words. */
  extra: {
    notAxis: '"{item}" is not an extra axis: write 2 to 8 letters, and "rotary" after a name that turns in degrees, for example BB rotary',
    twice: '"{name}" is listed twice',
    tooMany: 'A machine names at most {max} extra axes',
    problem: '{message}',
    axisLinear: 'Extra axis of this machine',
    axisRotary: 'Extra rotary axis of this machine, in degrees',
    builderCode: "A code of the machine builder: its meaning is in the machine's documentation.",
  },

  // Group names we have a word for; anything else falls back to `param.modal`
  groups: {
    feedmode: 'Feed mode at power-on',
    spindlemode: 'Spindle-speed mode at power-on',
    plane: 'Plane at power-on',
    distance: 'Positioning at power-on',
    motion: 'Motion at power-on',
  },

  // Values
  value: {
    mm: 'Millimetres (mm)',
    inch: 'Inches',
    on: 'on',
    off: 'off',
    profileDefault: 'Dialect default',
    unconfirmed: 'unconfirmed',
    custom: 'Custom (edited in the file)',
    customDetail: 'These rules match no number input of the list; the table Numbers shows and edits them.',
  },

  // Where a value comes from (`ParamSource`)
  source: {
    machine: 'set by the machine',
    detected: 'detected in this program',
    profile: 'dialect default, assumed',
  },

  // The picker (`file.setMachine`)
  pick: {
    placeholder: 'Read this document as written for…',
    none: 'None (dialect defaults)',
    noneDetail: 'Everything the machine would decide is shown as assumed.',
    other: 'Other machines…',
    otherDetail: 'Machines of another dialect. Picking one also changes this document’s dialect.',
    otherPlaceholder: 'A machine of another dialect…',
    manage: 'Manage machines…',
    manageDetail: 'Add, edit and remove machine configurations.',
    current: '✓',
    default: 'Default for this dialect',
    otherEmpty: 'There is no machine of another dialect.',
  },

  // Status messages
  changed: '{name} now uses machine {machine}',
  changedNone: '{name} now uses no machine: the dialect defaults are assumed',
  changedProfile: '{name} now uses machine {machine} and the {profile} dialect',
  reloadFailed: 'The machines file could not be read again',
  openFileFailed: 'The machines file could not be opened',

  // ---------------------------------------------------------------------------
  // What `stores/machines.ts` says out loud (WP6.8). `reloadFailed` and `openFileFailed`
  // above are the same sentences and serve both.
  // ---------------------------------------------------------------------------

  // While it reads or writes `machines.json`.
  fileUnreadable: 'The machines file could not be read, so no machine configuration is in use',
  fileReadOnly:
    'machines.json was written by a newer version of gEdit. It is read as it is and never overwritten.',
  fileBlocked: 'The machines file could not be read, so it is not overwritten',
  saveFailed: 'The machine configurations could not be saved',

  // About a document's choice.
  removedNone: 'Machine "{name}" was removed',
  removed_one: 'Machine "{name}" was removed; one open document falls back to the defaults',
  removed_other: 'Machine "{name}" was removed; {count} open documents fall back to the defaults',
  gone: 'The machine of this document is no longer available; the defaults are assumed',
  incompatible: 'Machine "{name}" is not for this profile; the defaults are assumed',
  unusable: 'Machine "{name}" cannot be used as machines.json writes it; the defaults are assumed',
  // Owner answer 2026-10-08: every machine of the control can be chosen; a mill/lathe
  // difference is warned about, never refused.
  typeDiffers:
    'Machine "{name}" is for a {machineType}, this program is for a {documentType}. Its diameter and G-code system settings do not apply.',
  typeDiffersShort: 'Machine type differs: it is for a {machineType}. Its diameter and G-code system settings do not apply.',
  typeMill: 'mill',
  typeLathe: 'lathe',
  // AD-31: detection disagrees with the chosen machine. Nothing switches by itself.
  mismatchAction: 'Choose Machine…',
  mismatch:
    'This program looks like {label} "{detected}"; machine "{name}" is set to "{chosen}". Nothing was changed.',

  // ---------------------------------------------------------------------------
  // Why a number could not be written back (WP6.9, `WRITE_BACK_ERRORS`). The Rust crate
  // (`machine.rs`: `ERROR_ROUNDED` and its two siblings) carries the same three codes as plain
  // sentences, so a built-in command and the UI refuse for the same reason in the same words.
  // ---------------------------------------------------------------------------
  numbers: {
    rounded: 'The value does not fit the form this word is written in; it would have to be rounded.',
    noReading: 'This word has no value on this machine, so nothing can be written back into it.',
    notANumber: 'That is not a decimal number.',
  },

  // The Settings ▸ Machines page
  page: {
    empty:
      'No machines yet. Documents are read with the defaults their dialect documents, and anything that depends on the machine is shown as assumed.',
    // Worded for both cases the service blocks on: a file it could not read, and one from
    // a newer gEdit that it can read and must not write.
    blocked:
      'The machines file cannot be used as it is, so nothing here may be changed: a hand edit is never overwritten behind your back. Open the file and fix it, or replace it with an empty one.',
    blockedNewer:
      'The machines file was written by a newer version of gEdit. It is used as it is, but nothing here may be changed and it is never overwritten. Open the file to look at it, or update gEdit.',
    blockedAction: 'The machines file cannot be used as it is.',
    problem: '{path}: {message}',
    add: 'Add…',
    edit: 'Edit…',
    duplicate: 'Duplicate…',
    remove: 'Remove',
    default: 'Default for its dialect',
    defaultClear: 'Not the default any more',
    defaultMark: 'Default',
    openFile: 'Open machines file',
    /** M13 (WP13.3): add the machines of a file you picked / save all your machines as a file. */
    import: 'Import…',
    export: 'Export…',
    replaceFile: 'Replace with an empty file',
    save: 'Save machine',
    cancel: 'Cancel',
    next: 'Continue',
    addTitle: 'New machine',
    addProfileTitle: 'Which dialect does this machine run?',
    /** The links at the top of the machine form: its first part, and what the row of links is. */
    sectionGeneral: 'General',
    sectionsLabel: 'Parts of this form',
    editTitle: 'Machine {name}',
    duplicateTitle: 'Duplicate {name}',
    duplicateName: '{name} copy',
    removeTitle: 'Remove {name}?',
    removeMessage: 'The machine is deleted from the machines file. This cannot be undone.',
    removeInUse_one: 'Remove {name}? {count} open document uses it and will fall back to the dialect defaults.',
    removeInUse_other: 'Remove {name}? {count} open documents use it and will fall back to the dialect defaults.',
    replaceTitle: 'Replace the machines file?',
    // What Replace does (`config.rs::replace_json_object_versioned`): whatever file is there
    // is copied next to it first (`machines.json.bak`, or a dated name when that one is
    // taken), then an empty file takes its place. A file written by a newer gEdit is not
    // offered Replace at all.
    replaceMessage:
      'A new, empty file takes its place. The old file is kept as a backup in the same folder, as machines.json.bak (or with the date in its name if that one already exists).',
    nameTaken: 'Another machine is already called that.',
    added: 'Machine {name} added',
    updated: 'Machine {name} saved',
    duplicated: 'Machine {name} added',
    removed: 'Machine {name} removed',
    defaultSet: '{name} is now the default for the {profile} dialect',
    defaultCleared: 'The {profile} dialect has no default machine any more',
    replaced: 'The machines file was replaced with an empty one. The old file is kept as {name}.',
    replacedNoBackup: 'The machines file was replaced with an empty one.',
    saveFailed: 'The machines file could not be written',
    modalDropped:
      'The power-on codes {codes} do not exist in what you just chose, so those groups follow the dialect again.',
    noProfiles: 'No dialect declares machine parameters, so no machine can be added.',
  },

  // ---------------------------------------------------------------------------
  // The Channels step of the machine form (WP12.3, plan §7.15, §7.17, AD-32).
  //
  // The owner's rule (2026-10-07): "something that makes sense but does not overwhelm the
  // user. The average user will be a NC-Programmer and not a Software Engineer." So the
  // plain controls come first and say what they do in the words of the shop floor; the
  // regular expressions sit behind "Advanced". `{noun}` / `{nouns}` are the word this control
  // uses for one stream of blocks ("channel", "path", "turret"), read from the channel
  // names (`channelNoun`); `{address}` is the address letter (P). Codes, ids and presets'
  // labels are data and are never translated.
  // ---------------------------------------------------------------------------
  channels: {
    title: 'Channels',
    intro:
      'A channel is one stream of blocks the control runs on its own, for example the two turrets of a lathe. Tell gEdit how this machine lays them out and which codes make one wait for another, and it can show them apart and check the waits. gEdit never changes the program.',
    none: 'No channels: programs for this machine are read as one stream.',
    problemsTitle: 'To fix before saving',
    unreadable:
      'The channel settings stored for this machine are not in a form this page can show. They are listed below and kept in the file. Remove them to start again, or fix them in the machines file.',
    removeUnreadable: 'Remove the channel settings',
    regexHelpAt: 'Help with patterns: docs/user/regex.md in the gEdit folder, or {url}',
    assignOnly:
      'Nothing here tells gEdit which file is which channel. Open the files and assign each one to its channel by hand.',

    // Try the settings on a program
    tester: {
      title: 'Try these settings on a program',
      help: 'Paste a program, or take the one open now, to see how the settings above read it. Nothing is changed or saved.',
      take: 'Take the active document',
      noDocument: 'No document is open.',
      fileName: 'File name (to tell which channel a file is)',
      paste: 'Paste a program here',
      none: 'These settings find no channel in this program.',
      channel: 'Channel',
      sections: 'Sections',
      lines: 'Lines',
      noSection: 'no section found',
      self: 'This program is {channel} (found {how}).',
      byName: 'by its file name',
      byMarker: 'by the marker in the program',
      outside: 'Lines that belong to no channel: {lines}',
      line: 'Line',
      code: 'Code',
      rule: 'Rule',
      inChannel: 'In',
      waitsFor: 'Waits for',
      noMarks: 'No wait codes found.',
      dropped: '{count} more wait codes were found and not listed.',
      moreRows: '… {count} more',
      found: 'Found',
      time: 'Time',
      slow: 'Slower than {ms} ms; shorten the pattern.',
    },

    // Start from a preset
    preset: {
      title: 'Start from a preset',
      help: 'A starting point taken from the control’s documentation. It is copied into this machine only when you press the button, and you can change everything afterwards.',
      choose: 'Choose a preset…',
      use: 'Use this preset',
      replaceAsk: 'Replace the channel settings below with this preset?',
      replace: 'Replace',
      keep: 'Keep mine',
      verify: 'verify',
      verifyNote: 'Check this against your own machine before relying on it.',
      source: 'Source: {source}',
      applied: 'The preset was copied. Check it against your machine.',
    },

    // The layout
    layout: {
      label: 'How are the channels stored?',
      help: 'Either everything is in one program, one section per {noun}, or each {noun} has a program of its own.',
      none: 'No channels',
      singleFile: 'All in one program, one section for each {noun}',
      multiFile: 'One program for each {noun}',
    },
    stopsAndEnds: {
      label: 'Stops and ends count as waits',
      help: 'Tick this if a program stop or end (M0, M1, M2, M30) makes a {noun} wait for the others. Leave it off when unsure.',
    },

    // The list of channels
    list: {
      title: 'The channels',
      help: 'In the order they are shown.',
      id: 'Short name',
      name: 'Name',
      aliases: 'Also written as',
      aliasesHelp: 'Other spellings of this {noun} in programs, separated by commas, for example G13.',
      fileName: 'File name',
      fileNameHelp: 'The name of this {noun}’s program; {stem} is the part all programs share.',
      add: 'Add a {noun}',
      remove: 'Remove {name}',
      up: 'Move {name} up',
      down: 'Move {name} down',
      newName: '{Noun} {number}',
    },

    // Wait rules
    rules: {
      title: 'Wait codes',
      help: 'The codes that make one {noun} wait for another. gEdit compares them between the {nouns}.',
      none: 'No wait codes yet.',
      add: 'Add wait codes',
      remove: 'Remove this rule',
      up: 'Move this rule up',
      down: 'Move this rule down',
      newLabel: 'Wait codes {number}',
      patternRule:
        'This rule finds its codes with a pattern. It can be changed under Advanced.',
      usePlain: 'Use a list of codes instead',
    },
    rule: {
      label: 'Name of this rule',
      labelHelp: 'Shown in reports, for example “Path wait”.',
      codes: 'Wait codes',
      codesHelp: 'Codes and ranges, separated by commas or blanks: M100-M199, M300.',
      semantics: 'What is checked',
      semanticsHelp: 'Pick the one that fits how these codes work.',
      blocking: 'These codes make a {noun} wait',
      blockingHelp: 'Untick for a code that only sets a flag. It is still shown, but never checked.',
      partners: '{Noun}s named by',
      partnersHelp: 'Which {nouns} a wait waits for.',
      partnerChannels: 'Which {nouns}',
      absent: 'A wait without a {address} word means',
      absentHelp: 'What to assume when the line has no {address} word.',
      absentChannels: 'Which {nouns} then',
    },
    semantics: {
      rendezvous: 'Numbered waits: the same number must meet in the same order in the other {noun}',
      count: 'Waits without a number: every {noun} needs the same number of them',
      ordered: 'Order numbers: a number must not go down inside a {noun}, and may be missing on one side',
    },
    partners: {
      all: 'Every {noun}',
      fixed: 'These {nouns}',
      digits: 'The {address} word as {noun} numbers: {address}12 = {nouns} 1 and 2, 0 = {noun} 10',
      bitmask: 'The {address} word as a bit sum: {address}3 = {nouns} 1 and 2 (1 + 2)',
      line: 'Found by a pattern on the line (Advanced)',
    },
    absent: {
      none: 'No partner (reported as not matched)',
      all: 'Every {noun}',
      fixed: 'These {nouns}',
    },

    // The wait-code field's live preview
    codes: {
      matches: 'Matches {items}',
      all: '{count} codes in all',
      one: '1 code',
      many: '{count} codes',
      empty: 'Enter at least one code, for example M100-M199.',
    },

    // Advanced
    advanced: {
      title: 'Advanced',
      help: 'Patterns for the cases the plain settings cannot describe. Most machines never need this.',
      regexHelp: 'Help with patterns',
      sectionStart: 'A section starts at the line matching',
      sectionStartHelp: 'A pattern. Capture the {noun} as (?<channel>…); without it the first start is the first {noun}, and so on.',
      sectionStartFromNames: 'Use the names above',
      sectionEnd: 'A section ends at the line matching',
      sectionEndHelp: 'Optional. Without it a section runs to the next start.',
      sectionSeparator: 'Separator inside one start line',
      sectionSeparatorHelp: 'Optional. One character, for example /, when one line starts several {nouns}.',
      sectionLinesUnnumbered: 'Section lines take no block number',
      sectionLinesUnnumberedHelp:
        'Tick this when a number in front of the line that starts or ends a section hides it, as with $1. Renumber, the number on Enter and templates then write none on these lines.',
      fileName: 'File names match',
      fileNameHelp: 'A pattern for the name, with (?<stem>…) and (?<channel>…). Optional.',
      fileNameFor: 'The other files are named',
      fileNameForHelp: 'A template with {stem} and {channel}, for example {stem}_CH{channel}.nc. Optional.',
      marker: 'A line in the program names its {noun}',
      markerHelp: 'A pattern with (?<channel>…), looked for in the first 400 lines. Optional.',
      matchKind: 'These codes are found by',
      matchCodes: 'A list of codes',
      matchPrefix: 'A start and some digits',
      matchRegex: 'A pattern',
      prefix: 'Starts with',
      prefixHelp: 'For example M1.',
      idMin: 'At least this many digits',
      idMax: 'At most this many digits',
      pattern: 'Pattern',
      patternHelp: 'Capture the wait’s number as (?<mark>…); a rule that checks by count has none.',
      address: 'Address letter',
      addressHelp: 'The letter of the word that names the {nouns}, usually P.',
      linePattern: 'Pattern for the {nouns} on the line',
      linePatternHelp: 'Capture them as (?<channels>…).',
      lineSeparator: 'Separator',
      lineSeparatorHelp: 'Between {nouns} in the capture; a comma when empty.',
      lineDecode: 'The capture is read as',
      decodeSplit: 'A list of names',
      decodeDigits: '{Noun} numbers, 0 = {noun} 10',
      decodeBitmask: 'A bit sum',
    },
  },
  /**
   * The page "Motion and limits" of the machine form (P4.8, plan §6.4, AD-46). Every value is
   * optional and none has a default: the machine's documentation is the only source (Q4-10).
   */
  motion: {
    title: 'Motion and limits',
    note: 'Every value comes from your machine’s documentation. gEdit assumes none: a field left empty is “not set”, and whatever needs it says so.',
    units: 'Units',
    unitsHelp: 'Every length and rate on this page is read in this unit.',
    unitsNotSet: 'Not set',
    unitMm: 'Millimetres (mm)',
    unitInch: 'Inches',

    viewLabel: 'Part of the page',
    motionTitle: 'Motion',
    rapidTitle: 'Rapid rate',
    rapid: 'Rapid rate {axis} ({unit})',
    rapidKind: 'How a rapid move runs',
    rapidKindHelp: 'Left empty, a straight line is assumed and the time estimate says so.',
    kindNotSet: 'Not set',
    kindStraight: 'Straight line: all axes arrive together',
    kindPerAxis: 'Each axis at its own rate',
    maxFeed: 'Top cutting feed ({unit})',
    maxFeedHelp: 'A programmed feed above it is cut back to it in the time estimate.',
    toolChange: 'Tool change time (seconds)',
    peckRetract: 'Retract of a high-speed peck, G73 ({unit})',
    peckClearance: 'Clearance of a deep peck, G83 ({unit})',
    peckHelp: 'Only fills in the expansion and statistics forms; you can change it there for a run.',

    limitsTitle: 'Limits',
    spindleTitle: 'Top spindle speed',
    spindleMain: 'Main spindle (rpm)',
    spindleMainHelp: 'The spindle the plain S word drives.',
    spindleOthers: 'Other spindles (rpm)',
    spindleOthersHelp: 'Speed address, =, top speed: for example S2=4000, SB=3000.',
    ratingsTitle: 'Main spindle power and torque',
    spindlePower: 'Spindle power (kW)',
    spindlePowerHelp: 'Rated power of the main spindle, in kW on an inch machine too. The calculator flags a power above it.',
    spindleTorque: 'Spindle torque (Nm)',
    spindleTorqueHelp: 'Most torque of the main spindle, in Nm on an inch machine too. The calculator flags a torque above it.',
    efficiency: 'Efficiency (%)',
    efficiencyHelp: 'How much of the drive’s power reaches the tool, for example 80. With it the calculator shows the power at the spindle; without it a power is labelled “at the tool”.',
    travelTitle: 'Travel in machine coordinates',
    travelMin: 'Travel {axis}, lowest ({unit})',
    travelMax: 'Travel {axis}, highest ({unit})',
    travelMinDiameter: 'Travel {axis} (diameter), lowest ({unit})',
    travelMaxDiameter: 'Travel {axis} (diameter), highest ({unit})',
    travelDiameterHelp: 'On this lathe {axis} is a diameter: enter the travel as a diameter, the way {axis} is written in the program. The travel check compares the {axis} positions with it.',
    perMinute: 'per minute',
    chosenUnit: 'chosen unit',
    degrees: 'degrees',
    degreesPerMinute: 'degrees/min',

    problemsTitle: 'This block is kept as written but cannot be used',
    problemsHelp: 'The machine works without it and scripts get no value from it. Changing a field rewrites the block from the fields below; whatever the fields do not show is removed.',
    startAgain: 'Start this page again',

    err: {
      above0: 'Enter a number above 0 and at most {max}.',
      from0: 'Enter a number, 0 or more and at most {max}.',
      between: 'Enter a number between -{max} and {max}.',
      positive: 'Enter a number above 0.',
      minMax: 'The lowest position has to be below the highest.',
      bothEnds: 'Enter both ends of the travel, or neither.',
      units: 'Choose mm or inch first: the numbers on this page are read in it.',
      spindles: '“{part}” is not a spindle. Write the speed address, =, and the top speed, for example S2=4000.',
      otherSpeed: 'The top speed of {address} is a number of rpm above 0 and at most {max}.',
    },
  },
} as const satisfies Messages;
