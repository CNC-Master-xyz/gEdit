// Templates: the Insert panel, completion, the palette and the template form (Phase 3 plan §6.7,
// §6.11; Phase 2 plan AD-28). Owner: P3.4 in Wave A (the value messages the engine answers),
// then P3.5 in Wave B (the Insert panel, the form, completion); the category and the command title
// were pinned by the P3b prelude. The Insert tab no longer has template buttons: the templates
// are inserted from the Insert panel (`insertPanel.ts`).
// One namespace per feature (plan AD-14); the namespace name is this file's name.
//
// A template's label, group, description and help come from its database file: they are data,
// shown as text and never translated (AD-14), like a script's name.

import type { Messages } from '../types';

export default {
  category: 'Insert',
  /** `templates.insert`: a quick pick of the active document's templates, by group. */
  insert: 'Insert Template…',
  /** Shown on a built-in template that the owner has not reviewed yet (owner decision of 2026-10-09). */
  reviewPending: 'Review pending: check the inserted code against your machine before you run it.',
  /** The same, short, for a row's tooltip and a list entry (P3.5). */
  reviewPendingShort: 'Not yet reviewed',

  // P3.5: the Insert panel, the palette, completion and the template form.
  /** The first group of the Insert panel, when the database has starred templates. */
  favorites: 'Favorites',
  /** The OK button of a template form. */
  insertOk: 'Insert',
  /** The quick pick of `templates.insert`. */
  pickPlaceholder: 'Choose a template to insert',
  /** The active document has no template to offer. */
  none: 'This kind of program has no templates yet.',
  /** The status line when a template is run with no program open. */
  noDocument: 'Open a program first to insert a template.',
  /** The status line when the active file is no NC program (a profile, a code file, the settings). */
  notProgram: 'Templates are inserted into NC programs, not into this kind of file.',
  /** The status line when the active program does not offer the template ({id} is the command's template id). */
  notOffered: 'This program has no template "{id}".',
  /** The status line when a template could not be inserted; {reason} is the first refused value. */
  refused: '{label} was not inserted: {reason}',
  /** D7.6: the cursor is behind the code that switched the control to its ISO dialect (Sinumerik `G291`), or above the first `G290` (`isoPartAbove`). */
  isoPart: '{label} was not inserted: {code} in line {line} switches this program to the ISO dialect, and the templates write the Siemens language.',
  isoPartAbove: '{label} was not inserted: the blocks above {code} in line {line} are written in the ISO dialect, and the templates write the Siemens language.',
  isoPartStart: '{label} was not inserted: the machine starts in ISO mode and nothing switches this program to the Siemens language, so all of it is in the ISO dialect, and the templates write the Siemens language.',
  /** A completion item's detail line: the template's group. */
  completionDetail: 'Template: {group}',
  /** P3b fix NC (NC-09): the form's note on a machine that scales every number; {unit} is `1 µm`, `10 µm`. */
  unitScaled: 'This machine reads every number scaled (unit setting {unit}). The sample values are for the 1 mm setting: convert every position and feed before you insert.',
  /** P3b fix NC (NC-02): what a draft "from selection" leaves as written (`TemplateDraft.notes`). */
  fromSelection: {
    referencedKept: '{words} point at blocks outside the selection; they stay as written.',
    /** T160: the label words "from selection" leaves as written; {words} as written (`CALL LBL 5`, `LBL "CONTOUR"`). */
    labelsKept: '{words}: stays as written. Check the labels before you insert the template twice into one program.',
  },
  /** P3b fix NC (SK-02): the form's note when a number the template writes is one a reference of the program points at. */
  numberNamed: '{word} on line {line} points at {number}, and this template writes a block {number} as well.',

  /** P3.4: why a value is refused (`validateTemplateValues`, `renderTemplate`); never corrected. */
  value: {
    required: 'Enter a value.',
    notANumber: 'Enter a number.',
    notAnInteger: 'Enter a whole number.',
    belowMin: 'The smallest value is {min}.',
    aboveMax: 'The largest value is {max}.',
    tooManyDecimals: 'At most {decimals} decimals.',
    notUppercase: 'Write it in upper case.',
    notAChoice: 'Choose one of the values.',
    /** P3b fix NC (NC-01): a contour number or name the program already has; {number} as written (`N100`, `NLAP1`). */
    blockNumberUsed: '{number} is already on line {line}. P and Q need a block number of their own.',
    blockNameUsed: 'The name {number} is already on line {line}. Choose a name the program does not use.',
    blockNumberNamed: '{word} on line {line} already points at {number}. Choose a number nothing in the program points at.',
    blockNumberOwn: 'This template writes {number} itself. Choose another number.',
    blockNumberTwice: 'Another field already has {number}. Each block needs a number of its own.',
    /** T160: a Klartext label the program already defines or calls; {number} as written (`LBL 5`). */
    labelUsed: '{number} is already on line {line}. Choose a label number the program does not use.',
    labelCalled: '{word} on line {line} already calls this label. Choose a label number the program does not use.',
    commentDelimiter: 'The text cannot contain {delimiter}.',
    oneLine: 'Write it on one line.',
    control: 'Remove the invisible control character.',
    noComments: 'This dialect has no comments.',
    blockNumberMax: 'The next block number would be above {max}. Renumber the program first.',
    /** T155: a name longer than its parameter allows. */
    tooLong: 'At most {max} characters.',
    /** T155: the characters a name may hold (`charset`). */
    charsetNoSpaces: 'Write it without spaces.',
    charsetLettersDigits: 'Use only letters and digits.',
    charsetName: 'Start with a letter, then use only letters and digits.',
    charsetFileName: 'Use only letters, digits, _ and -.',
    charsetOkumaProgram: 'Use only digits, or start with a letter, then use only letters and digits.',
  },
} as const satisfies Messages;
