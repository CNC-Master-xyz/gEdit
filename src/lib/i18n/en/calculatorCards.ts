// The calculation cards on the calculator page: the list, the form, the units (components/calculator/
// CardList, CardForm, UnitsSwitch). Owner: Card form. The titles of the cards and the labels of their
// fields are data of the card files, not messages.

import type { Messages } from '../types';

export default {
  list: {
    label: 'Cards',
    filter: 'Filter cards',
    empty: 'There is no card.',
    noMatch: 'No card matches.',
  },
  group: {
    cutting: 'Cutting data',
    power: 'Power and torque',
    threads: 'Threads',
    geometry: 'Geometry',
    turning: 'Turning',
    units: 'Units',
  },
  form: {
    none: 'Choose a card.',
    /** The mark beside a field. */
    calculate: 'Calculate {label}',
    calculated: 'calculated',
    noResult: 'No result yet',
    noFormula: 'This card has no formula for {units}.',
    estimate: 'The results are an estimate.',
    results: 'Results',
    atTool: 'at the tool',
    useState: 'Use State at Cursor',
    keep: 'To Tape',
    keepLabel: 'Put {label} on the tape',
    insert: 'Insert',
    insertLabel: 'Insert {label} at the cursor',
    insertWord: 'Insert Word',
    insertWordLabel: 'Insert {label} at the cursor, with its address',
    /** The number beside the material list. */
    materialValue: '{label}: specific cutting force',
  },
  flag: {
    speed: 'Above the top spindle speed of the machine: {max} {unit}.',
    power: 'Above the spindle power of the machine: {max} {unit}. This is a rough check: at low speed a spindle has less.',
    torque: 'Above the spindle torque of the machine: {max} {unit}. This is a rough check: at low speed a spindle has less.',
  },
  units: {
    label: 'Units',
    program: 'As the program ({units})',
    mm: 'mm',
    inch: 'inch',
    assumed: 'Assumed',
    assumedMachine: 'Assumed: machine',
    assumedDetected: 'Assumed: detected from the program',
    assumedProfile: 'Assumed: profile default',
    noProgram: 'No program open, so mm.',
    unknown: 'The units of the program are not known, so mm.',
    programIs: 'The program at the cursor is in {units}.',
  },
} as const satisfies Messages;
