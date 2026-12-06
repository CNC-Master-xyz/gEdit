// The Insert panel of the left region (contrib/insertPanel.ts): the Insert tab's templates and
// Edit Cycle as a list.
// One namespace per feature (plan AD-14); the namespace name is this file's name.
//
// A template's label, group and description come from its database file: data, shown as text and
// never translated (AD-14). The Favorites heading, the Cycles heading and the Edit Cycle row use
// the Insert tab's own messages (`templates.favorites`, `cycleForm.group`, `cycleForm.edit`).

import type { Messages } from '../types';

export default {
  /** The panel's tab in the left region. */
  title: 'Insert',
  /** `view.toggleInsertPanel`: the View tab's button and the palette entry. */
  toggle: 'Insert Panel',
  /** Shown while no program is open. */
  noDocument: 'Open a program to see what you can insert.',
  /** The tooltip of the Edit Cycle row. */
  editCycleHint: 'Edit the cycle at the cursor, or insert a new cycle',
} as const satisfies Messages;
