// NC-aware search and replace: find-all into Results, replace by value, the whole-address
// find (contrib/search.ts, core/search/*). Owner: WP11.1 (plan §6 M11); `category`, `group`
// and the three command titles were pinned by the M11 prelude (P11, §7.13).
// One namespace per feature (plan AD-14); the namespace name is this file's name.

import type { Messages } from '../types';

export default {
  category: 'Search',
  /** Caption of the Edit-tab ribbon group (`{ tab: 'edit', group: 'search.group' }`). */
  group: 'Search',
  /** `search.findAll`, `Mod+Shift+F` (§7.13): the search form, hits into Results. */
  findAll: 'Find All…',
  /** `search.replace`: the `nc.replace` transform (replace, or into a new tab). */
  replace: 'Replace All…',
  /** `search.wholeAddressInFind`: the editor's find widget with the whole-address regex. */
  wholeAddressInFind: 'Find Whole Address…',

  // The form (field ids are pinned in §7.12: query, replacement, wholeAddress, caseSensitive, regex, inComments, scope, output).
  query: 'Find',
  /** The D51 statement: a value condition never converts by the machine's decimal mode. */
  queryHelp:
    'Text, or with "Whole address" a word such as G1, T1, S>12000 or SB=500. A word condition compares the value as written: X>50 finds X60 and X60. alike, whatever the machine\'s decimal mode.',
  wholeAddress: 'Whole address',
  wholeAddressHelp: 'G1 finds G1, G01 and G1. and not G10, G100 or a G1 in a comment.',
  caseSensitive: 'Match case',
  regex: 'Regular expression',
  regexHelp:
    'The editor\'s flavour; with "Whole address" the text is a word, not a pattern. A match that is empty (such as $ or ^ alone) is skipped.',
  /** Applies to text searches only (§7.6): a word never matches inside a comment or a string. */
  inComments: 'Also in comments (text searches only)',
  /** Help of the greyed-out field while "Whole address" is ticked (T226). */
  inCommentsWord: 'Not used with "Whole address": a word is never found inside a comment.',
  scope: 'Look in',
  scopeActive: 'The active document',
  scopeOpen: 'All open documents',
  replacement: 'Replace with',
  replacementHelp: 'A whole word is replaced whole. A word typed without a value (S, X, SB) replaces only the address and keeps the value. With a regular expression, $1 is the first group. Calls that name a program are never renamed.',
  output: 'Put the result',
  outputReplace: 'In place of the text',
  outputNewDocument: 'In a new tab',

  // Find All
  /** Title of the Results report; `query` is what was typed. */
  title_one: '1 hit for {query}',
  title_other: '{count} hits for {query}',
  titleNone: 'No hits for {query}',
  columnLine: 'Line',
  columnText: 'Text',
  columnDocument: 'Document',
  /** Status line after find-all. */
  found_one: '1 hit.',
  found_other: '{count} hits.',
  foundNone: 'No hits.',
  noOpenDocuments: 'There is no open document to search.',

  // Replace
  replaceSummary_one: 'Replaced 1 hit.',
  replaceSummary_other: 'Replaced {count} hits.',
  replaceNone: 'Nothing to replace.',

  // Errors (a `Msg` of `parseQuery`)
  errorEmpty: 'Type what to find.',
  errorWord: '"{query}" is not a word. Use an address with an optional value or condition: G1, T01, S>12000, SB=500.',
  errorValue: '"{query}" needs a number to compare with.',
  errorRegex: 'The regular expression is not valid: {message}',
  /** T227: the expression ran past its time budget in the background reader and was stopped; nothing was found or changed. */
  errorRegexSlow: 'The regular expression took longer than {seconds} seconds and was stopped. Nothing was found or changed. Make it simpler: avoid a repeat inside a repeat, such as (a+)+.',

  /** 5f-09: the engine answered "no match" because it gave up, so Replace All changes nothing. */
  errorRegexGaveUp: 'The regular expression needs too many steps on line {line}, and the search gave up there. Nothing was changed. Make it simpler: avoid a repeat inside a repeat, such as (a+)+.',
  /** 5f-09: Find All where the engine gave up: the list is not complete. */
  titleAtLeast_one: 'At least 1 hit for {query}',
  titleAtLeast_other: 'At least {count} hits for {query}',
  titleIncomplete: '{query}: not searched completely',
  gaveUp: 'The search gave up on line {line}: the regular expression needs too many steps there, so hits can be missing.',
  gaveUpIn: 'The search gave up on line {line} of {document}: the regular expression needs too many steps there, so hits can be missing.',
  foundIncomplete: 'Find All is not complete: the search gave up on a line.',

  // Find Whole Address
  wholeAddressTitle: 'Find Whole Address',
  wholeAddressNeedsValue: '"{query}" is a condition. The editor\'s find takes an address, or an address with a number: G, G1, T1, S12000.',
} as const satisfies Messages;
