// Compare: the diff overlay, its toolbar and the pickers. Owner: WP2.5; M11: WP11.3.
// One namespace per feature (plan AD-14); the namespace name is this file's name.

import type { Messages } from '../types';

export default {
  category: 'Compare',
  title: 'Compare',
  group: 'Compare',

  // Commands
  with: 'Compare With…',
  withDocument: 'Compare with Open Document…',
  withFile: 'Compare with File…',
  withSaved: 'Compare with Saved Version',
  close: 'Close Comparison',
  nextDiff: 'Next Difference',
  prevDiff: 'Previous Difference',
  toggleInline: 'Inline View',
  // M11 (§7.13): the commands P11 pinned.
  /** `compare.copyToModified`, `Mod+Alt+Right` while a comparison is open (original → current). */
  copyToModified: 'Copy Change to Current Document',
  /** `compare.copyToOriginal`, `Mod+Alt+Left` while a comparison is open (current → original). */
  copyToOriginal: 'Copy Change to Original',
  exportDiff: 'Export Differences…',
  /** `compare.files`: two picks, both opened as documents, then compared. */
  files: 'Compare Two Files…',
  /** `compare.toggleReview`: raw ↔ review mode. */
  toggleReview: 'Review Mode',
  /** P4.25: `compare.toggleAligned`, the aligned view on and off. */
  toggleAligned: 'Aligned View',
  /** P4.25: `compare.copyWordToModified` / `compare.copyWordToOriginal`, in the aligned view. */
  copyWordToModified: 'Copy Word to Current Document',
  copyWordToOriginal: 'Copy Word to Original',

  // Pickers
  pickSource: 'Compare the current document with…',
  pickDocument: 'Compare with which document?',
  pickFileTitle: 'Choose a file to compare with',
  sourceSaved: 'Saved version',
  sourceSavedDetail: 'The file on disk, as it was last saved',
  sourceDocument: 'Open document…',
  sourceDocumentDetail: 'Another tab',
  sourceFile: 'File…',
  sourceFileDetail: 'Any file on disk',

  // Titles of an open comparison
  titleSaved: '{name} ↔ saved version',
  titleDocument: '{name} ↔ {other}',
  titleFile: '{name} ↔ {file}',

  // Review mode (M11, AD-26)
  modeRaw: 'Raw',
  modeReview: 'Review',
  /** P4.25: the third view; both programs as written, level on their blocks. */
  modeAligned: 'Aligned',
  modeAlignedHint: 'Both programs as written, level on their blocks; the review options decide what counts as a difference',
  reviewBar: 'Review options',
  optionIgnoreBlockNumbers: 'Block numbers',
  optionIgnoreWhitespace: 'Whitespace',
  optionIgnoreComments: 'Comments',
  optionIgnoreCase: 'Case',
  optionIgnoreNumberFormat: 'Number format',
  /** §7.16 #148: the Klartext cycle names (`CYCL DEF 200 BOHREN`), offered only where a profile declares them. */
  optionIgnoreCycleNames: 'Cycle names',
  optionHint: 'Ignore differences in: {what}',
  profileDefaults: 'Profile defaults',
  profileDefaultsHint: 'Back to what the {profile} profile ignores',
  gotoLine: 'Go to line',
  gotoLineHint: 'Line of the file, as numbered before review; Shift+Enter for the original side',
  copyToModifiedShort: '→',
  copyToOriginalShort: '←',
  copyTitle: '{action}. Shift+click copies only the line at the cursor.',
  copyWordToModifiedShort: 'Word →',
  copyWordToOriginalShort: '← Word',
  copyWordTitle: '{action}: the marked words at the cursor.',
  alignedArrowToModified: 'Copy this change to the current document. Shift+click copies only this line.',
  alignedArrowToOriginal: 'Copy this change to the original. Shift+click copies only this line.',
  labelOriginal: 'the original',
  labelModified: 'the current document',
  machineNone: 'no machine',
  noteMachines: 'The two sides use different machines ({original} and {modified}); each is read with its own.',
  noteProfiles: 'The two sides are different dialects ({original} and {modified}); each is read with its own.',
  noteNoMachine: 'No machine for {side}: it is a file that is not open as a document.',
  noteBlockNumbers: 'Block numbers kept in {side}: line {line} jumps to a computed target.',
  notePointWithoutMachine: 'No machine is chosen for {side}: a decimal point counts, because the profile\'s number readings differ on it.',

  /** D7.6: a Sinumerik program with a part in the ISO dialect, while comments or block numbers are ignored. */
  noteIsoPart:
    'ISO part in {side} (below {code} in line {line}): gEdit cannot tell its comments and block numbers from code, so a difference there may not be shown. Turn off Comments and Block numbers to see them.',
  /** `noteIsoPart` for the part above the first `G290` of a program. */
  noteIsoPartAbove:
    'ISO part in {side} (above {code} in line {line}): gEdit cannot tell its comments and block numbers from code, so a difference there may not be shown. Turn off Comments and Block numbers to see them.',
  noteIsoPartStart:
    '{side} is in the ISO dialect from start to end (the machine starts in ISO mode and nothing switches back): gEdit cannot tell its comments and block numbers from code, so a difference there may not be shown. Turn off Comments and Block numbers to see them.',

  // Toolbar
  sideBySide: 'Side by side',
  inline: 'Inline',
  ignoreWhitespace: 'Ignore whitespace',
  original: 'Original (read-only)',
  modified: 'Current document',
  empty: 'There is nothing to compare.',

  // Failures
  noDocument: 'There is no document to compare.',
  noOtherDocument: 'Open a second document to compare with.',
  sameDocument: 'A document cannot be compared with itself.',
  untitled: 'An unsaved document has no saved version yet.',
  readFailed: 'Could not read {file}.',
  tooLarge: 'Files above {limit} cannot be compared.',
  copyReview: 'Changes can be copied in raw mode only.',
  copyNotDocument: 'The original is not an open document, so it cannot be changed.',
  copyLocked: 'The document to copy into is read-only.',
  copyBusy: 'The comparison is still updating. Try again in a moment.',
  copyNoChange: 'There is no change at the cursor to copy.',
  wordNeedsAligned: 'Words can be copied in the aligned view only.',
  wordNoWord: 'Put the cursor in a marked word to copy it.',
  wordNoPair: 'This line has no matching line on the other side to copy words into.',
  /** Review NC-1: the copy would leave an address twice on the line or drop one. */
  wordMoved: 'The words of this line moved, so copying this word would leave a letter twice or drop one. Copy the line instead (Shift+click the arrow).',
  /** Review NC-13: the copied words would run into the words next to them. */
  wordJoins: 'The copied word would run into the word next to it. Copy the line instead (Shift+click the arrow).',
  /** Review NC-6: a warning after the copy, never a refusal; `original`/`modified` list the modes in force there (`G91, inch`). */
  modesDiffer: 'Copied, but the two programs are in different modes at this place: {original} in the original, {modified} in the current document. Check what the copied text means here.',
  /** The owner, 2026-10-20: the copy changed the modes the target's lines below it run in; `before`/`after` list them (`G90, mm`). */
  modesChangeBelow: 'Copied, but the lines below the copy now run in other modes: {after} instead of {before}. Check the lines that follow.',
  /** Both at once, in one message: the modes differ in front of the copy, and the copy changed those of the lines below it. */
  modesDifferAndChange: 'Copied, but the two programs are in different modes at this place ({original} in the original, {modified} in the current document), and the lines below the copy now run in {after} instead of {before}. Check what the copied text means here and the lines that follow.',
  /** The owner, 2026-10-22: a mode one program knows at the place of a copy and the other does not; `mode` is one of the names below. In front of the copy: "G91 in the original, absolute/incremental mode not known in the current document". */
  modeNotKnown: '{mode} not known',
  /** The same for the lines below the copy: "now run in G91 instead of an unknown absolute/incremental mode". */
  modeWasUnknown: 'an unknown {mode}',
  modeKindDistance: 'absolute/incremental mode',
  modeKindUnits: 'inch/mm unit',
  modeKindPlane: 'plane',
  modeKindOffset: 'work offset',
  noSuchLine: 'There is no such line in this comparison.',
  noDifferences: 'There are no differences.',
  sideSaved: '{name} (saved version)',
  pickOriginalTitle: 'Choose the original file',
  pickModifiedTitle: 'Choose the file to compare it with',
  sameFile: 'Choose two different files.',
  diffFailed: 'The comparison could not be opened: {error}',
} as const satisfies Messages;
