// Between the program and the calculator (contrib/calculatorLink.ts, app/calculatorLink.ts): the
// commands, and why nothing was read or written (`LINK_REASONS` of core/calculator/types.ts, one
// message per reason; core/calculator/issues.ts builds the key). Owner: Program link.

import type { Messages } from '../types';

export default {
  command: {
    /** `calculator.sendSelection`: also the entry of the editor's right-click menu. */
    sendSelection: 'Send Selection to Calculator',
    /** `calculator.insertResult` */
    insertResult: 'Insert Result',
    /** `calculator.replaceSelection` */
    replaceSelection: 'Replace with Result',
    /** `calculator.calculateSelection` */
    calculateSelection: 'Calculate Selection',
    /** `calculator.useState` */
    useState: 'Use State at Cursor',
  },
  /** Use State at Cursor filled the card and emptied fields that an earlier use had filled. */
  stateEmptied: 'Emptied, because the value came from another block: {fields}.',
  refusal: {
    noDocument: 'No program is open.',
    notProgram: 'This document is not an NC program.',
    readOnly: '{name} is read-only.',
    noSelection: 'Select something in the program first.',
    severalSelections: 'Use one selection only.',
    severalLines: 'Select within one line.',
    crossesChannels: 'The selection goes across lines of another channel.',
    tooLong: 'Too much is selected. Only {max} block can be sent at a time.',
    blockTooLong: 'The block here is too long for gEdit to read it whole: a line has more than {max} characters, or the block goes over more than {lines} lines. Nothing was taken or written.',
    noNumber: 'The selection has no value the calculator can take.',
    variable: '{word} is a variable or a calculation of the control. Its value is not known here.',
    needsMachine: 'How the control reads {word} depends on the machine. Choose a machine for this program, or check its number settings.',
    unknownStep: 'This machine counts numbers in steps, and gEdit does not know which step it uses for {word}. The value of the word is not known here.',
    timeSteps: '{word} is a time counted in the smallest step of the control, which differs from machine to machine. gEdit does not convert it.',
    inchFeed: 'In an inch program it is not certain what {word} counts here. This control counts the F of a path in tenths of an inch per minute, but the manuals do not say it for the feed of a cycle, and the F of a rotary axis is in degrees per minute. The calculator takes no such feed and writes none.',
    mmOrInch: 'It is not clear whether {word} is in mm or in inch here, because the program has changed the units.',
    storedFeed: '{word} picks a feed that is stored on the machine. Its value is not known here.',
    notArithmetic: 'The selection is not plain arithmetic that stands by itself. gEdit does not calculate addresses, variables or functions of the control.',
    cannotCalculate: 'The selection has no result: {detail}',
    stateNotReady: 'The state at the cursor is still being worked out. Try again in a moment.',
    noResult: 'There is no result to write.',
    noWord: 'This program type has no word for this value.',
    wrongMode: '{word} is not in this unit at this place in the program, or the program does not say which unit it is in.',
    otherUnits: 'The result is in {unit}, and the program is in {units} here. Convert it first.',
    otherKind: '{word} takes another kind of value than one in {unit}, or gEdit does not know what it takes. To write the number anyway, type its name from the tape into the input line, press Enter and write that result.',
    threadLead: '{word} is the lead of a thread here, not a feed. To write a lead, type it into the input line, press Enter and write that result.',
    isDiameter: 'The value is a diameter, and {word} is not a diameter here.',
    notDiameter: '{word} is a diameter here, and the value from the program is not one.',
    needsAddress: 'A number cannot stand here without its address, or it would run into its neighbour. Write the result as a word, or select a word to replace.',
    notExact: '{value} does not fit here: the word cannot hold this value on this machine.',
    wordThere: 'This block already has {word}. Select it and use Replace.',
    wrongBlock: 'This block takes no {word}. Put the cursor into the block it belongs to.',
    feedBlock: 'This block takes no {word}. On this control the feed stands in the tool call or in a block that moves. Put the cursor there.',
    speedBlock: 'This block takes no {word}. On this control the speed stands in the tool call. Put the cursor there.',
    inComment: 'The cursor is in a comment, or in a line that holds only a comment. Put it into a block.',
    ownFeed: '{word} behind {code} belongs to {code} and is not the feed of the cut. Put the cursor in front of {code}, or into a block that moves.',
    roundsToZero: 'The result is not 0, but rounded to the decimals it is written with it would be 0. Nothing was written.',
    noCard: 'Open a card in the calculator first.',
    nothingToFill: 'The open card has no field for the speed or the feed at the cursor.',
    cardUnits: 'Not filled: {fields}. The card is in {card} and the program in {program}.',
    changed: 'The program changed in the meantime. Try again.',
  },
} as const satisfies Messages;
