// The Insert panel of the left region (contrib/insertPanel.ts): the templates to insert, as a list.
// Edit Cycle and the template manager are on the Insert ribbon tab, not here.
// One namespace per feature (plan AD-14); the namespace name is this file's name.
//
// A template's label, group and description come from its database file: data, shown as text and
// never translated (AD-14). The Favorites heading is `templates.favorites`.

import type { Messages } from '../types';

export default {
  /** The panel's tab in the left region. */
  title: 'Insert',
  /** `view.toggleInsertPanel`: the button of the Insert tab and of the View tab, and the palette entry. */
  toggle: 'Insert Panel',
  /** The Insert tab's group of the Insert Panel button (the templates are inserted from the panel). */
  group: 'Templates',
  /** Shown while no program is open. */
  noDocument: 'Open a program to see what you can insert.',
} as const satisfies Messages;
