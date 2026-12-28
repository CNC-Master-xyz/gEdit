// The Python script UI. Owner: **WP5.2**.
// One namespace per feature (plan AD-14); the namespace name is this file's name.
//
// The namespace covers the script registry UI — the Tools group, the `script.*` commands,
// the Output panel and the status item — plus every message the runner (`app/scripts.ts`,
// WP5.1) needs. The v1 block (pick a folder, list it, run one) went with
// `contrib/scriptsV1.ts` at I5 (plan D14).
//
// Three rules hold across the namespace:
//
//  1. A script's own name, description, parameter labels, `message` and findings are
//     **data and stay untranslated** (AD-14). They are interpolated into these messages,
//     never replaced by them.
//  2. `PythonStatus.message` and `ScriptEntry.headerError` are English detail from Rust.
//     They go into the `detail` of a status message or an error dialog, never into the
//     summary line.
//  3. `errExitCode` … `errReport` are the closed list `APPLY_ERROR_KEYS`
//     (`core/scripting/apply.ts`) — one message per reason `decideApply` may give, and
//     every one of them says that **nothing was applied**, because that is the part the
//     operator has to be sure of. The run-sequence keys below are the other closed list,
//     `SCRIPT_STATUS_KEYS`. Neither is reachable by the key scan (the runner returns a
//     `Msg`, not a literal `t()` call); `scripts.keys.test.ts` checks both instead.

import type { Messages } from '../types';

export default {
  // The palette category and the captions of the ribbon groups: Run and Manage on the Scripts tab,
  // "My Scripts" (the user's own) beside them, and "Built-in Commands" on the Tools tab (B1 A9).
  category: 'Scripts',
  groupScripts: 'Run',
  groupOwn: 'My Scripts',
  groupBundled: 'Built-in Commands',

  // -------------------------------------------------------------------------
  // The run, as the status bar and the panel title say it
  // -------------------------------------------------------------------------
  running: 'Running {script}…',
  finished: '{script} finished',
  runFailed: 'Could not run {script}',
  desktopOnly: 'Scripts are only available in the gEdit desktop app',

  outputTitle: 'Script Output',
  outputEmpty: 'Run a script to see its output here.',
  outputRunning: 'Running the script…',
  labelStdout: 'Raw stdout',
  labelStderr: 'stderr',
  labelJson: 'Structured result',
  statusRunning: 'Script: {script}',
  statusIdle: 'No script running',

  // -------------------------------------------------------------------------
  // commands (`contrib/scripts.ts`, plan §5 WP5.2, §7.11)
  // -------------------------------------------------------------------------
  groupManage: 'Manage',

  runPicker: 'Run Script',
  runPickerPlaceholder: 'Type to find a command or script…',
  runLast: 'Run Last Script',
  cancel: 'Stop',
  cancelTooltip: 'Stop {script}',
  newScript: 'New Script',
  copyToUser: 'Copy to My Scripts',
  openSource: 'Edit Script',
  rescan: 'Rescan',
  addFolder: 'Add Folder',
  addDemos: 'Add Demo Scripts',

  // -------------------------------------------------------------------------
  // the Tools group (`ScriptsMenu.svelte`)
  // -------------------------------------------------------------------------
  menuLabel: 'Scripts for this program',
  ungrouped: 'Scripts',
  scriptTooltip: '{script} — {description}',
  noneForProfile: 'No scripts for this dialect',
  noneAtAll: 'No scripts found. Use New Script or Add Folder.',
  /** The Scripts tab's own list while the user folders hold no script (the built-in ones are on the Tools tab). */
  noneOwn: 'No scripts of your own yet. Use New Script or Add Folder, or Add Demo Scripts for a few examples.',
  headerProblem: '{script}: the header could not be read, so it runs in output mode',

  // -------------------------------------------------------------------------
  // Python
  // -------------------------------------------------------------------------
  pythonMissing: 'Python 3.9 or newer was not found, so the scripts that need it are off',

  // -------------------------------------------------------------------------
  // New script, folders, rescan
  // -------------------------------------------------------------------------
  newTitle: 'Name for the new script',
  newPlaceholder: 'scale_feed',
  nameEmpty: 'Enter a name',
  nameInvalid: 'Use a plain file name: none of / \\ : < > " | ? * and no leading _ or .',
  nameReserved: 'gedit_nc.py is a name gEdit keeps for itself and cannot be used',
  nameDevice: 'CON, PRN, AUX, NUL, COM0-COM9 and LPT0-LPT9 name Windows devices, not files',
  created: 'Created {name}',
  newFailed: 'Could not create the script',
  copied: 'Copied {script} to your scripts folder',
  copyFailed: 'Could not copy {script}',
  copyNothing: 'There are no package scripts to copy',
  openFailed: 'Could not open {script}',
  // Edit Script and Copy to My Scripts on a command that is built into gEdit: there is no file.
  builtInNoFile:
    '{script} is built into gEdit and has no script file. To start a script of your own, use {command} and change one of the examples.',
  openPackageTitle: 'Package script',
  openPackageMessage:
    '{script} is a package script (package {package}) and cannot be edited in place. Copy it to your scripts folder and edit the copy?',
  copyButton: 'Copy and edit',
  addFolderTitle: 'Select a folder with Python scripts',
  // The folder *dialog* could not be opened, as opposed to `folderAddFailed` (the dialog
  // answered, but `scripts.folders` could not be written).
  folderFailed: 'Could not open the folder dialog',
  folderAdded: 'Added {folder} to the script folders',
  folderAlready: '{folder} is already a script folder',
  folderAddFailed: 'Could not add the script folder',
  // Demo scripts: asked after Add Folder, and the Add Demo Scripts command (the user's own folder).
  demosAskTitle: 'Place demo scripts in this folder?',
  demosAskMessage:
    'Six short example scripts for Fanuc and Heidenhain, in a subfolder named demos. They are yours to change or delete.',
  demosPlaced_one: 'Placed {count} demo file in {folder}',
  demosPlaced_other: 'Placed {count} demo files in {folder}',
  demosPlacedSkipped_one: 'Placed {count} demo file in {folder} ({skipped} skipped, already there)',
  demosPlacedSkipped_other: 'Placed {count} demo files in {folder} ({skipped} skipped, already there)',
  demosAllThere: 'The demo files are already in {folder}; nothing was changed',
  demosFailed: 'Could not place the demo scripts',
  rescanned_one: 'Found {count} script',
  rescanned_other: 'Found {count} scripts',
  rescanFailed: 'Could not read the script folders',
  pickPlaceholder: 'Select a script…',
  noScriptsToPick: 'There are no scripts to choose from',

  // -------------------------------------------------------------------------
  // the run sequence (`app/scripts.ts`, WP5.1)
  //
  // The key names here are `SCRIPT_STATUS_KEYS` in `app/scripts.ts`, and
  // `scripts.keys.test.ts` asserts that the two lists are the same set. The runner never
  // writes a literal `t('scripts.…')` — it returns a `Msg` — so the key scan cannot see
  // these, and that test is what stands in for it.
  // -------------------------------------------------------------------------
  noDocument: 'Open a program first',
  notFound: 'There is no script with the id {script}',
  notForProfile: '{script} is not offered for {profile}',
  noProfile: 'The dialect profile {profile} is not available',
  noLastScript: 'No script has been run yet',
  lastReplaced: 'More than one script now takes the place of {script}. Pick the one you want with F9',
  busy: 'A script is already running',
  needsSelection: '{script} needs a selection',
  noInputToReplace: '{script} has no input to replace; check its header',
  cancelling: 'Stopping the script…',
  cancelFailed: 'Could not stop the script',
  applied_one: '{script}: {count} line replaced',
  applied_other: '{script}: {count} lines replaced',
  appliedNone: '{script} changed nothing',
  openedNewTab: '{script}: the result is in a new tab',
  reported: '{script}: the result is in the Results panel',
  staleTitle: 'The program changed while the script ran',
  staleMessage:
    '{script} finished, but the program was edited while it ran, so nothing was applied. The result can still be opened in a new tab.',
  staleOpen: 'Open in new tab',
  headerChanged: '{script} was changed since the script list was loaded. Reloading the list and running it again.',
  staleDiscarded: '{script}: the result was discarded',

  // -------------------------------------------------------------------------
  // `decideApply` reasons (APPLY_ERROR_KEYS, `core/scripting/apply.ts`)
  // -------------------------------------------------------------------------
  errExitCode: 'The script exited with code {code}. Nothing was applied.',
  errKilled: 'The script was stopped by the system. Nothing was applied.',
  errTimeout: 'The script ran past its time limit and was stopped. Nothing was applied.',
  errCancelled: 'The script was stopped. Nothing was applied.',
  errEmptyOutput: 'The script produced no text, so nothing was replaced.',
  errTruncated: 'The output was too large and was cut off. Nothing was applied.',
  errEnvelope: 'The script did not return the expected result object. Nothing was applied.',
  errReport: 'The script did not return a usable report. Nothing was applied.',

  // -------------------------------------------------------------------------
  // the Output panel (`ScriptOutputPanel.svelte`, §7.9 `output-*`)
  // -------------------------------------------------------------------------
  outputHint: 'Run a script to see its stdout, stderr and structured result here.',
  outputCancel: 'Stop',
  outputRunningNamed: 'Running {script}…',
  outputExit: 'Exit code {code}',
  outputSignal: 'Stopped by a signal',
  outputDuration: '{seconds} s',
  outputInterpreter: 'Interpreter: {interpreter}',
  outputTimedOut: 'Timed out',
  outputCancelled: 'Stopped',
  outputTruncated: 'Output cut off',
  outputStderrTruncated: 'Error messages cut off',
  outputNoStdout: 'The script printed nothing on stdout.',
  outputCut_one: '… 1 more character, not shown here.',
  outputCut_other: '… {count} more characters, not shown here.',
  // D7.4, core/profiles/positionsUnread.ts; not in SCRIPT_STATUS_KEYS either.
  positionsUnread: '{script} did not run: gEdit does not yet read the positions of programs for {profile}',
  // D7.7, core/profiles/speedsUnread.ts.
  speedsUnread: '{script} did not run: gEdit does not yet read the spindle speeds of programs for {profile}',
  // D7.6, core/profiles/isoSwitch.ts: the same for a program with a part in the ISO dialect.
  // `…Above`: the part stands above the first `G290` of the program.
  isoSwitch: '{script} did not run: {code} in line {line} switches this program to the ISO dialect, and gEdit reads its positions in the Siemens language only',
  isoSwitchAbove: '{script} did not run: the blocks above {code} in line {line} are written in the ISO dialect, and gEdit reads their positions in the Siemens language only',
  isoSwitchStart: '{script} did not run: the machine starts in ISO mode and nothing switches this program to the Siemens language, so all of it is in the ISO dialect, and gEdit reads its positions in the Siemens language only',
  isoSwitchSpeeds: '{script} did not run: {code} in line {line} switches this program to the ISO dialect, and gEdit reads its speeds in the Siemens language only',
  isoSwitchSpeedsAbove: '{script} did not run: the blocks above {code} in line {line} are written in the ISO dialect, and gEdit reads their speeds in the Siemens language only',
  isoSwitchSpeedsStart: '{script} did not run: the machine starts in ISO mode and nothing switches this program to the Siemens language, so all of it is in the ISO dialect, and gEdit reads its speeds in the Siemens language only',
  // R1, core/profiles/contradiction.ts: a script whose result replaces text, on a program
  // that says it is another dialect's. Not in SCRIPT_STATUS_KEYS: the guard's own module
  // emits it, as `readOnly` does for the lock.
  contradiction:
    '{action} did not run: line {line} ({evidence}) is {likely} syntax, but the program is read as {profile}. Choose Change Dialect… or click the dialect in the status bar, pick {likely}, and run it again. If {profile} is right, check that line first.',
  // D7.6: the same where the program holds a `G290` or `G291` alone in a block: no dialect reads all of it, so there is none to pick.
  contradictionIso:
    '{action} did not run: line {line} ({evidence}) is {likely} syntax, but the program is read as {profile}. {code} in line {codeLine} switches a Siemens control between its own language and the ISO dialect, so this program holds both, and gEdit reads a program in one language only. Edit these blocks in the text.',
} as const satisfies Messages;
