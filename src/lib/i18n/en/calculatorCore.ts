// Why a line or a card has no result (`EVAL_REASONS` of core/calculator/types.ts, one message per
// reason; core/calculator/issues.ts builds the key). Owner: Core.

import type { Messages } from '../types';

export default {
  error: {
    empty: 'Type a calculation first.',
    syntax: 'This cannot be calculated: {detail}.',
    decimalComma: 'Write numbers with a decimal point, not a comma.',
    unknownName: 'There is no value named {name} on the tape.',
    notANumber: '{param} is not a number.',
    divisionByZero: 'This divides by zero.',
    outOfRange: '{fn} has no result for {value}.',
    tooLarge: 'The result is too large.',
    wholeNumber: 'Type a whole number.',
    min: 'The smallest value is {min}.',
    max: 'The largest value is {max}.',
    cuttingForce: 'The cutting force is at least {min} N/mm². Write it without a separator for the thousands: 2500, not 2,500 or 2.500.',
    noFormula: 'This card cannot calculate this value in these units.',
  },
} as const satisfies Messages;
