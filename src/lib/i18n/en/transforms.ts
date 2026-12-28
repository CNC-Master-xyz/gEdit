// The transform runner (app/transforms.ts). Owner: WP4.1.
// One namespace per feature (plan AD-14); the namespace name is this file's name.
//
// Only what the *runner* says lives here. Every transform brings its own namespace for
// its title, its option labels and its summary (`ncNumbering`, `ncCleanup`), because the
// runner never knows which one it is running.

import type { Messages } from '../types';

export default {
  noDocument: 'Open a program before running this.',
  noProfile: 'The dialect profile "{profile}" is not available, so this cannot run.',
  failed: '{title} could not finish.',
  continue: 'Continue',
  inSelection: '{summary} (selection)',
  skipped_one: '1 line is listed below.',
  skipped_other: '{count} lines are listed below.',
  // R1, core/profiles/contradiction.ts: the program says it is another dialect's.
  contradiction:
    '{action} did not run: line {line} ({evidence}) is {likely} syntax, but the program is read as {profile}. Choose Change Dialect… or click the dialect in the status bar, pick {likely}, and run it again. If {profile} is right, check that line first.',
  // D7.6: the same where the program holds a `G290` or `G291` alone in a block: no dialect reads all of it, so there is none to pick.
  contradictionIso:
    '{action} did not run: line {line} ({evidence}) is {likely} syntax, but the program is read as {profile}. {code} in line {codeLine} switches a Siemens control between its own language and the ISO dialect, so this program holds both, and gEdit reads a program in one language only. Edit these blocks in the text.',
  // D7.6, core/profiles/isoSwitch.ts: a part of a Sinumerik program is written in the ISO dialect.
  // `…Above`: the part stands above the first `G290` of the program.
  isoComments:
    '{action} did not run: {code} in line {line} switches this program to the ISO dialect, and gEdit finds comments only as the Siemens language writes them.',
  isoCommentsAbove:
    '{action} did not run: the blocks above {code} in line {line} are written in the ISO dialect, and gEdit finds comments only as the Siemens language writes them.',
  isoCommentsStart:
    '{action} did not run: the machine starts in ISO mode and nothing switches this program to the Siemens language, so all of it is in the ISO dialect, and gEdit finds comments only as the Siemens language writes them.',
  isoSpaces:
    '{action} did not run: {code} in line {line} switches this program to the ISO dialect, and gEdit tells words apart only as the Siemens language writes them.',
  isoSpacesAbove:
    '{action} did not run: the blocks above {code} in line {line} are written in the ISO dialect, and gEdit tells words apart only as the Siemens language writes them.',
  isoSpacesStart:
    '{action} did not run: the machine starts in ISO mode and nothing switches this program to the Siemens language, so all of it is in the ISO dialect, and gEdit tells words apart only as the Siemens language writes them.',
  // A `;` inside round brackets, in a program with `G290` or `G291` but outside the ISO part gEdit found.
  isoBracket:
    '{action} did not run: line {line} has a “;” inside round brackets. This program changes between the Siemens language and the ISO dialect in line {codeLine}. In the ISO dialect the whole bracket is a comment, but gEdit reads the comment only from the “;” on. Take the “;” out of the brackets, or select other lines.',
  isoJumps:
    '{action} did not run: {code} in line {line} switches this program to the ISO dialect, and gEdit finds jumps to block numbers only as the Siemens language writes them.',
  isoJumpsAbove:
    '{action} did not run: the blocks above {code} in line {line} are written in the ISO dialect, and gEdit finds jumps to block numbers only as the Siemens language writes them.',
  isoJumpsStart:
    '{action} did not run: the machine starts in ISO mode and nothing switches this program to the Siemens language, so all of it is in the ISO dialect, and gEdit finds jumps to block numbers only as the Siemens language writes them.',
} as const satisfies Messages;
