// The calculator: its page, its panel, the input line and the tape (contrib/calculator.ts).
// Owner: Shell. The cards are in calculatorCards.ts, the program link in calculatorLink.ts, why a
// line or a card has no result in calculatorCore.ts, the materials in materials.ts.

import type { Messages } from '../types';

export default {
  /** The panel's tab in the right region, and the page's tab. */
  title: 'Calculator',
  /** The ribbon group of the Tools tab, and the palette category of every calculator command. */
  group: 'Calculator',
  category: 'Calculator',
  command: {
    /** `calculator.open` */
    open: 'Calculator',
    /** `view.toggleCalculator` */
    toggle: 'Calculator',
    /** `calculator.clearTape` */
    clearTape: 'Clear Tape',
  },
  input: {
    label: 'Calculation',
    placeholder: 'Type a calculation, then press Enter',
  },
  tape: {
    label: 'Tape',
    empty: 'Results appear here.',
    /** The tooltip of a value: a click makes it the one Insert and Replace write. */
    pick: 'Use this value for Insert and Replace',
    goTo: 'Go to this line in the program',
    /** Where a row came from. A typed line is shown as it was typed. */
    card: '{card}: {field}',
    line: '{title}, line {line}',
    /** How a value of the program was read; the parts are joined by commas. */
    asWritten: '{written}, as written',
    increments: '{written}, in increments, {value}',
    scaled: '{written}, every number times {step}, {value}',
    diameter: 'diameter',
    incremental: 'incremental',
  },
  action: {
    insert: 'Insert',
    replace: 'Replace',
    openPage: 'Open Calculator',
    clear: 'Clear Tape',
  },
  rounding: {
    label: 'Decimals of a result written into the program',
    title: 'Decimals',
    mm: 'mm',
    inch: 'inch',
  },
} as const satisfies Messages;
