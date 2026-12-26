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
  // D7.6, core/profiles/isoSwitch.ts: a part of a Sinumerik program is written in the ISO dialect.
  isoComments:
    '{action} did not run: {code} in line {line} switches this program to the ISO dialect, and gEdit finds comments only as the Siemens language writes them.',
  isoJumps:
    '{action} did not run: {code} in line {line} switches this program to the ISO dialect, and gEdit finds jumps to block numbers only as the Siemens language writes them.',
} as const satisfies Messages;
