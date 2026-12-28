// Cycle forms (Phase 3 plan §6.11, AD-39, P3.8; `docs/planning/code-assistant.md` "Cycle forms").
// Built by P3.8.
//
// "Edit Cycle" (`nc.editCycle`, P3.5 wires it) opens a form with one field per parameter of the
// cycle at the cursor, pre-filled from its block, and rewrites the block on confirm; on a line
// with no cycle it offers the database's cycles and inserts a new block. Pure: the caller passes
// the document's lines, its effective view and the modal state after the block (AD-35).
//
// The rules (binding):
//
//  1. **Which cycles.** An entry with `params` whose `sets.cycle` is `start` (Fanuc, Okuma
//     `G73`–`G89`, `G181`…, Sinumerik `CYCLE81`… by position), or a **definition**: `sets.cycle:
//     'define'` (Klartext `CYCL DEF 2xx` over several lines), and (5d-38) any other entry whose
//     parameters are all Q parameters (the point patterns, which run at once, the contour data and
//     the datum from the preset table). Such a block is its own cycle, whatever runs in it. One
//     that needs a text (a required `QS` parameter) is edited, but not offered for a new block:
//     the form writes numbers. A cycle written in two blocks (`blocks: 2`, the lathe roughing,
//     grooving and threading cycles) is edited **one block at a time** (v1.2.0 T119): the form of
//     the block at the cursor, with the parameters the database declares for that block
//     (`CodeParam.block`; which block it is: `InspectedCycle.part`, from its words, else the
//     pairing of neighbours); `CycleForm.part` says which. It is refused with the reason where
//     the database does not say which parameter belongs to which block
//     (`cycleForm.refused.twoBlocks`) or the block's words do not say which block it is
//     (`refused.whichBlock`), and it is not offered for a new block (its template writes both
//     blocks). A `verify` entry is not offered. `cycleEntries(db, machineType)` lists them in database order. A block that
//     only runs or calls a cycle written on another line (a position under a modal `G83`, a
//     Klartext `CYCL CALL`, a position under `MCALL`) is refused with that line
//     (`cycleForm.refused.elsewhere`): the form edits the block that writes the cycle.
//  2. **Reading the block.** The block is `blockRange` of `inspect.ts`; each parameter's value is
//     the word as written (`4.` of `Q4.`, `2` of `Q200=2`, the third argument of `CYCLE83(…)`),
//     never converted; a parameter the block does not write is `''`. A word the database does not
//     know for the cycle is kept (`CycleForm.kept`), as are the block number, the other codes
//     (`G98`), the comment and the spacing. 5d-38: a definition is read as the interpreter and
//     the built-in commands read it: it ends at a comment or blank line that carries no `~`.
//     Where value lines follow such a line, the form would hold only some of the values, so it is
//     refused with that line (`cycleForm.refused.cut`); no manual says that a comment line may
//     stand there. The same where a `~` is missing and the value lines follow the block's end at
//     once (`refused.cutMark`): a value typed there would be written a second time. 5h-34: a text
//     in the place of a number (`QS1100="?50"` for `Q1100`) is shown there, read-only.
//  3. **The fields.** Id: the address; label: `<address> — <the parameter's label>`; type
//     `integer` for `unit: 'count'` (not with `decimals`, B1) and the tool, `D` and `H` words, `number` otherwise;
//     `required`, `min`, `max` from the parameter. A value written as a variable, an expression or
//     a word (`Z#101`, `Q206=FAUTO`, `CYCLE83(R1,…)`) is shown in a read-only text field and kept.
//     **A value is typed as it is written** (the field shows `50` of a point-less `X50`, and `60`
//     is written `X60`), so what the form shows and what it writes are the same text; it is
//     checked like the inspector's edit (`checkEdit`, `checkValue`, against its reading on the
//     machine): a point-less word under a machine that reads it in increments takes only a whole
//     number (a fraction would change how the machine reads the word), and a word whose reading
//     depends on a machine that is not chosen is refused, never guessed.
//  4. **Writing back** (`applyCycleForm`): confirming without a change gives the block back
//     byte for byte (the same lines: the caller makes no edit). A changed value rewrites only its
//     word by the rules of `rewriteWord` (§6.4: the word's own number form, typed decimals kept;
//     a point typed into a word that counts steps without one is kept too).
//     A value cleared on an optional word removes the word and one space next to it; clearing a
//     required one is refused. **Present words keep their order; a new optional word is appended
//     after the block's last parameter word, in the database's order**, written as typed (a point
//     added where the word reads as a length, an angle or a feed and the profile's decimal point
//     is significant, `min1`, and where the machine counts this feed in steps without one), with
//     the block's own separator (a space, or none in a packed block), before a trailing comment.
//     5c-04: a word the control reads only with `=` is written so (Okuma `FA=100`), and in a
//     packed block it gets the blanks that keep it and its neighbours apart.
//     The new block is read again and every changed or added word must read back as the value
//     typed, or the field is refused (`refused.noWord`).
//  5. **Klartext** (`define` over several lines): a `Qnnn=` line changes after the `=` only; a
//     new parameter is a new line `Qnnn=<value> ;<LABEL>` (the label in upper case, as the control
//     writes it) indented like the block's other Q lines and inserted in the database's order;
//     a cleared optional parameter removes its line; the `~` continuation marks stay right
//     (every line of the block but the last ends with one).
//     A profile without a continuation mark (D7.4, Heidenhain DIN/ISO): only values that are
//     written change; adding, clearing and inserting are refused (`refused.definitionForm`).
//  6. **Sinumerik by position**: the argument at the parameter's index is rewritten; a new value
//     beyond the written arguments extends the list with empty arguments; an argument cleared at
//     the end of the list is dropped with its comma; nothing else changes.
//  7. **Inserting** (`mode: 'insert'`): one new block after the cursor's block, the parameter
//     words in database order, a block number by `{{N}}`'s rule (`TemplateEnv`: the step after
//     `prevBlockNumber`, `numbering.start` with none above, nothing in an unnumbered document,
//     always for Klartext), Klartext with the renumber of the following blocks in the same edit
//     (the caller's, as for templates).
//  8. One undo step (`applyLines`); nothing outside the block changes. An error that belongs to
//     no one field (the block changed since the form was read) is keyed `CYCLE_FORM_WHOLE`.
//
// P3b fix NC (plan §7 #253 ff.):
//
//  9. **A modal cycle is inserted with its cancel** (review NC-05): a cycle that stays on
//     (`modal`, `sets.cycle: 'start'`: Fanuc `G73`–`G89`, Okuma `G181`…) gets a second block
//     with the database's cancel code (`G80`, Okuma `G180`, alone in its block as the Okuma
//     manual asks), numbered as the next `{{N}}`; further hole positions go between the two.
//     **Never inside a cycle that is on** (SK-01): where the state after the cursor's block has
//     such a cycle active, the insert is refused (`refused.insideCycle`): a new cycle there
//     would change what the next position of the old one does. A Sinumerik call and a Klartext
//     definition are not modal cycles and stay one block.
// 10. **Two blocks** only by the database's `blocks: 2` (review NC-11): the inspector's pairing
//     heuristic also paired Okuma one-block cycles written twice in a row. An edit of one block of
//     a two-block cycle must leave it that block (`refused.noWord` otherwise, T119).
// 11. **A variable stays** (review NC-16): a changed or cleared value of a read-only field is
//     `refused.variable` in every layout, not only where the words are rewritten.
// 12. **More decimals than the machine has** (review NC-13): with a machine whose number input
//     reads a point-less length in increments (Fanuc IS-B, IS-C), a length or angle typed with
//     more decimals than the increment is refused (`machines.numbers.rounded`: the control
//     would round it). Without a machine nothing is guessed.
// 13. **The reading of a point-less word** (review NC-08): `CycleForm.readings` says what a word
//     written without a point is on the machine (`Q4000` = 4 mm), so the user types the value as
//     it is written. v1.2.0 T146: also any other word whose reading differs from its literal, and
//     `cycleFormReadings` gives the readings of the values as typed, for the form's live hook.

import type { Msg } from '$lib/app/types';
import { blockRange, checkEdit, checkValue, inspectBlock, lowestTaken, type InspectInput, type InspectView, type InspectedWord } from '$lib/core/codes/inspect';
import { closesBlock } from '$lib/core/nc/blockEnd';
import { lookupCode } from '$lib/core/codes/lookup';
import type { CodeDb, CodeEntry, CodeParam } from '$lib/core/codes/types';
import { declaresBlocks, isDefinition, paramOfBlock, paramsOfBlock, type CycleBlock } from '$lib/core/codes/blocks';
import { blockEntries, isAxisWord, isFeedWord, paramOf, storedFeedNumber } from '$lib/core/codes/wordValue';
import type { FieldSpec } from '$lib/core/forms/types';
import { valueOf, WRITE_BACK_ERRORS } from '$lib/core/machines/numbers';
import type { RewriteHow } from '$lib/core/nc/rewriteWord';
import type { MachineParams, ResolvedClass } from '$lib/core/machines/types';
import { parseNumber } from '$lib/core/nc/numbers';
import { rewriteWord } from '$lib/core/nc/rewriteWord';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { LineState, ModalState, NcToken } from '$lib/core/nc/types';
import { positionsUnread } from '$lib/core/profiles/positionsUnread';
import type { Profile } from '$lib/core/profiles/types';
import { offeredToMachine } from './load';
import type { CycleForm, CycleFormAt, CycleFormEdit, TemplateEnv } from './types';

/** The reasons `cycleFormAt` refuses, and the errors of `applyCycleForm`, as message keys (`cycleForm` namespace). */
export const CYCLE_FORM_REFUSALS = {
  twoBlocks: { key: 'cycleForm.refused.twoBlocks' },
  /** v1.2.0 T119: a block of a two-block cycle whose words do not say which of the two it is. */
  whichBlock: { key: 'cycleForm.refused.whichBlock' },
  verify: { key: 'cycleForm.refused.verify' },
  noParams: { key: 'cycleForm.refused.noParams' },
  tooLong: { key: 'cycleForm.refused.tooLong' },
  /** P3.8: the block runs or calls a cycle written on another line (`params.line`). */
  elsewhere: { key: 'cycleForm.refused.elsewhere' },
  /** P3.8: the block is no longer the one the form was read from. */
  changed: { key: 'cycleForm.refused.changed' },
  /** P3.8: a required value is empty. */
  required: { key: 'cycleForm.refused.required' },
  /** P3.8: a value written as a variable or an expression was changed in the form. */
  variable: { key: 'cycleForm.refused.variable' },
  /** P3.8: the block read again does not carry the value typed. */
  noWord: { key: 'cycleForm.refused.noWord' },
  /** P3b fix NC (SK-01): a modal cycle is still on at the cursor (`params.code`, `line`, `cancel`). */
  insideCycle: { key: 'cycleForm.refused.insideCycle' },
  /** D7.4: the profile does not say how the file writes a cycle definition over several lines (`writesDefinitions`). */
  definitionForm: { key: 'cycleForm.refused.definitionForm' },
  /** D7.7: a move or a doubled word beside the cycle: which word is the cycle's is not known. */
  besideMove: { key: 'cycleForm.refused.besideMove' },
  /** 5d-38: a comment, heading or blank line (`params.line`) between the value lines of a definition (`params.code`). */
  cut: { key: 'cycleForm.refused.cut' },
  /** 5d-38: a line of a definition (`params.line`) without the continuation mark, with value lines behind it. */
  cutMark: { key: 'cycleForm.refused.cutMark' },
} as const satisfies Record<string, Msg>;

/** The key of an error that belongs to the whole form, not to one field (rule 8). */
export const CYCLE_FORM_WHOLE = '';

/** The largest block a form edits: lines, and characters of one line (the inspector reads no longer line). */
export const CYCLE_FORM_LIMITS = { lines: 100, lineLength: 4000 } as const;

// ---------------------------------------------------------------------------------------------
// Which cycles (rule 1)
// ---------------------------------------------------------------------------------------------

function upper(text: string | undefined | null): string {
  return typeof text === 'string' ? text.toUpperCase() : '';
}

function paramsOf(entry: CodeEntry): CodeParam[] {
  return Array.isArray(entry.params) ? entry.params.filter((p) => p && typeof p.address === 'string' && p.address !== '') : [];
}

/** The parameters a form edits: those of the block it is on for a two-block cycle (T119), else all of them. */
function formParams(form: Pick<CycleForm, 'entry' | 'part'>): CodeParam[] {
  return form.part === undefined ? paramsOf(form.entry) : paramsOfBlock(form.entry, form.part);
}

// The rule lives with the reading of the entries, which the inspector shares.
export { isDefinition };

function isCycle(entry: CodeEntry): boolean {
  return entry.sets?.cycle === 'start' || isDefinition(entry);
}

/** 5d-38: a cycle that needs a text (`QS500`, `QS501`) cannot be written new by a form that writes numbers. */
function needsText(entry: CodeEntry): boolean {
  return paramsOf(entry).some((param) => param.required === true && /^QS/i.test(param.address));
}

/**
 * The machine type a code entry is for, where the database says so (v1.2.0 T144). The code
 * database's reader carries the member (`CodeEntry.machineType`, P4b) and the Sinumerik turning and
 * milling cycles are marked; an unmarked entry (`undefined`) is for every machine type.
 */
function entryMachineType(entry: CodeEntry): 'mill' | 'lathe' | undefined {
  const type = (entry as CodeEntry & { machineType?: unknown }).machineType;
  return type === 'mill' || type === 'lathe' ? type : undefined;
}

/**
 * The cycles the form can edit and insert (rule 1), in database order. v1.2.0 T144: an entry
 * marked with a machine type is offered to a program of that machine type only (the rule of the
 * templates, `offeredToMachine`); an unmarked one to every program. Sinumerik's one database marks
 * only its turning cycles, so a milling program lacks those; its milling cycles stay on both.
 */
export function cycleEntries(db: CodeDb, machineType?: string): CodeEntry[] {
  return (Array.isArray(db?.codes) ? db.codes : []).filter(
    (entry) =>
      isCycle(entry) &&
      entry.verify !== true &&
      entry.blocks !== 2 &&
      paramsOf(entry).length > 0 &&
      !needsText(entry) &&
      offeredToMachine({ machineType: entryMachineType(entry) }, machineType),
  );
}

// ---------------------------------------------------------------------------------------------
// The block, its layout and its fields (rules 2, 3)
// ---------------------------------------------------------------------------------------------

/** How the block writes the cycle's parameters. */
type Layout = 'words' | 'klartext' | 'call';

function layoutOf(entry: CodeEntry, view: InspectView): Layout {
  if (isDefinition(entry)) return 'klartext';
  const probe = tokenizeLine(`${entry.code}(1)`, view.cp).tokens[0];
  return probe?.kind === 'call' && upper(probe.address) === upper(entry.code) ? 'call' : 'words';
}

/**
 * D7.4: whether gEdit writes parameters into a cycle definition of this dialect (`sets.cycle:
 * 'define'`, one parameter per line). It joins the lines with the profile's mark (Klartext `~`);
 * where the profile has none (Heidenhain DIN/ISO: no manual settles the file's form), a value is
 * changed where it stands, and nothing is added, taken out with its line, or inserted new.
 */
export function writesDefinitions(profile: Profile): boolean {
  return (profile.syntax?.continuationMark ?? '') !== '';
}

interface BlockText {
  first: number;
  last: number;
  lines: string[];
  tokens: NcToken[][];
}

function readBlock(input: InspectInput, first: number, last: number, view: InspectView): BlockText {
  const lines: string[] = [];
  const tokens: NcToken[][] = [];
  let state: LineState | undefined;
  for (let n = first; n <= last; n++) {
    const raw = n >= 1 && n <= input.lineCount ? input.getLine(n) : '';
    const text = typeof raw === 'string' ? raw : '';
    const r = tokenizeLine(text, view.cp, state);
    state = r.state;
    lines.push(text);
    tokens.push(r.tokens);
  }
  return { first, last, lines, tokens };
}

/** The input with lines `first`…`last` replaced by `lines`. */
function spliced(input: InspectInput, first: number, last: number, lines: readonly string[], line: number): InspectInput {
  const removed = last - first + 1;
  const count = input.lineCount - removed + lines.length;
  return {
    line,
    lineCount: count,
    getLine: (n) => {
      if (n < first) return input.getLine(n);
      if (n < first + lines.length) return lines[n - first];
      return input.getLine(n - lines.length + removed);
    },
  };
}

/** A call token of `entry` in the block, with where its arguments stand on its line. */
interface CallAt {
  line: number; // index into BlockText.lines
  token: NcToken;
  argStart: number;
  argEnd: number;
}

function callOf(block: BlockText, entry: CodeEntry, db: CodeDb): CallAt | null {
  for (let i = 0; i < block.tokens.length; i++) {
    for (const token of block.tokens[i]) {
      if (token.kind !== 'call' || lookupCode(db, token.address ?? '') !== entry) continue;
      const open = token.text.indexOf('(');
      if (open < 0 || !token.text.endsWith(')')) return null;
      const argStart = token.start + open + 1;
      const argEnd = token.end - 1;
      if (block.lines[i].slice(argStart, argEnd) !== (token.valueText ?? '')) return null;
      return { line: i, token, argStart, argEnd };
    }
  }
  return null;
}

/** The raw arguments of a call (with their spaces), split at the commas outside brackets and strings. */
function splitArguments(text: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let quote: string | null = null;
  let current = '';
  for (const ch of text) {
    if (quote !== null) {
      current += ch;
      if (ch === quote) quote = null;
      continue;
    }
    if (ch === '"' || ch === "'") quote = ch;
    else if (ch === '(' || ch === '[') depth++;
    else if (ch === ')' || ch === ']') depth = Math.max(0, depth - 1);
    else if (ch === ',' && depth === 0) {
      out.push(current);
      current = '';
      continue;
    }
    current += ch;
  }
  out.push(current);
  return out.length === 1 && out[0].trim() === '' ? [] : out;
}

/** A plain decimal number as written (a decimal comma read as the point), or null. */
function plainNumber(text: string): ReturnType<typeof parseNumber> {
  return parseNumber(text.trim().replace(',', '.'));
}

/** The parameter of `entry` written with `address`, in block `part` of a two-block cycle (T119). */
function paramIn(entry: CodeEntry, address: string, part: CycleBlock | undefined): CodeParam | null {
  return part === undefined ? paramOf(entry, address) : paramOfBlock(entry, address, part);
}

/** The words of the block that are parameters of `entry` (of block `part`), by address: the first one written. */
function paramRows(words: readonly InspectedWord[], entry: CodeEntry, part?: CycleBlock): Map<string, InspectedWord> {
  const out = new Map<string, InspectedWord>();
  for (const word of words) {
    if (word.kind === 'code' || word.kind === 'call' || word.token.kind === 'blockNumber' || word.token.kind === 'programMarker') continue;
    if (word.address === null || word.token.valueText === undefined) continue;
    const param = paramIn(entry, word.address, part);
    if (!param) continue;
    const key = upper(param.address);
    // The row is checked by this cycle's parameter: in a pattern block the inspector names the
    // one of the cycle that runs there.
    if (!out.has(key)) out.set(key, word.param === param ? word : { ...word, param });
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
// Value lines (5d-38)
// ---------------------------------------------------------------------------------------------

/** The index of the next token that is no blank, or -1. */
function nextContent(tokens: readonly NcToken[], from: number): number {
  for (let i = from + 1; i < tokens.length; i++) if (tokens[i].kind !== 'whitespace') return i;
  return -1;
}

/** `tokens[i]` is a variable that is set here (`Q200=…`). */
function assigns(tokens: readonly NcToken[], i: number): boolean {
  const op = tokens[i]?.kind === 'variable' ? nextContent(tokens, i) : -1;
  return op >= 0 && tokens[op].kind === 'operator' && tokens[op].text === '=';
}

/** A value that is no plain number (`Q216=Q10`, `QS501="A"`): as written, its line, and its tokens. */
interface WrittenValue {
  line: number;
  text: string;
  tokens: NcToken[];
}

/** The first value of each variable of the block, by variable name, as written behind its `=`. */
function writtenValues(block: BlockText, view: InspectView): Map<string, WrittenValue> {
  const out = new Map<string, WrittenValue>();
  block.tokens.forEach((tokens, line) => {
    tokens.forEach((variable, i) => {
      if (!assigns(tokens, i) || out.has(upper(variable.text))) return;
      const own = [variable];
      let start = -1;
      let end = -1;
      let operator = true;
      for (let k = nextContent(tokens, i) + 1; k < tokens.length; k++) {
        const token = tokens[k];
        if (token.kind === 'comment' || token.kind === 'continuation' || assigns(tokens, k) || closesBlock(tokens, k, view.profile)) break;
        if (token.kind === 'whitespace') {
          // Behind a blank the value goes on only at a calculation sign (`Q2 + 1`).
          const next = tokens[nextContent(tokens, k)];
          if (start >= 0 && !operator && next?.kind !== 'operator') break;
          continue;
        }
        if (start < 0) start = token.start;
        end = token.end;
        operator = token.kind === 'operator';
        own.push(token);
      }
      if (start >= 0) out.set(upper(variable.text), { line: block.first + line, text: block.lines[line].slice(start, end), tokens: own });
    });
  });
  return out;
}

/**
 * 5h-34: the text parameter a cycle takes in the place of a number (`QS1100="?50"` for `Q1100` of
 * `TCH PROBE 1410`), where the entry has no parameter of that name; else ''.
 */
function textTwin(param: CodeParam, params: readonly CodeParam[]): string {
  const number = /^Q(\d+)$/i.exec(param.address)?.[1];
  const name = `QS${number}`;
  return number === undefined || params.some((other) => upper(other.address) === name) ? '' : name;
}

/** Only blanks, a comment, the continuation mark and a block number, or a heading (`* - …`). */
function isFiller(tokens: readonly NcToken[]): boolean {
  // Klartext reads a heading only behind a block number; one written without it is still no value line.
  const first = tokens.find((t) => t.kind !== 'whitespace' && t.kind !== 'blockNumber');
  if (first?.text.startsWith('*')) return true;
  return tokens.every((t) => t.kind === 'whitespace' || t.kind === 'comment' || t.kind === 'continuation' || t.kind === 'blockNumber');
}

/** A line that starts with a value of a definition: `Q200=…`, without a block number. */
function isValueLine(tokens: readonly NcToken[]): boolean {
  const first = tokens.findIndex((t) => t.kind !== 'whitespace');
  return first >= 0 && assigns(tokens, first);
}

/**
 * Rule 2 (5d-38): the definition around `input.line` whose value lines go on below the end of its
 * block, with the line that ends it; null where the block holds all of them. Behind a comment,
 * heading or blank line a value of this cycle says so (`Q1=500` may be a program's own). Directly
 * behind the end (a `~` is missing) so does any line without a block number in a numbered program.
 */
function cutDefinition(input: InspectInput, view: InspectView): { reason: Msg; line: number; code: string } | null {
  const at = Math.min(Math.max(1, Math.trunc(input.line) || 1), input.lineCount);
  const tokensOf = (n: number): NcToken[] => tokenizeLine(input.getLine(n).slice(0, CYCLE_FORM_LIMITS.lineLength), view.cp).tokens;
  const belongs = (tokens: readonly NcToken[]): boolean => isFiller(tokens) || isValueLine(tokens);
  let head = at;
  while (head > 1 && at - head < CYCLE_FORM_LIMITS.lines && belongs(tokensOf(head))) head--;
  const headTokens = tokensOf(head);
  const entry = blockEntries(headTokens, view.db).find(isDefinition);
  if (!entry) return null;
  const { last } = blockRange({ ...input, line: head }, view.cp);
  const own = new Set(paramsOf(entry).map((param) => upper(param.address)));
  const numbered = headTokens.some((t) => t.kind === 'blockNumber');
  let gap: number | null = null;
  for (let n = head + 1; n <= input.lineCount && n - head <= CYCLE_FORM_LIMITS.lines; n++) {
    const tokens = tokensOf(n);
    if (isFiller(tokens)) gap ??= n;
    else if (!isValueLine(tokens)) return null;
    else if (n > last) {
      const mine = own.has(upper(tokens.find((t) => t.kind === 'variable')?.text));
      if (gap !== null) {
        if (mine) return { reason: CYCLE_FORM_REFUSALS.cut, line: gap, code: entry.code };
      } else if (mine || numbered) return { reason: CYCLE_FORM_REFUSALS.cutMark, line: last, code: entry.code };
    }
  }
  return null;
}

function isWholeNumberWord(param: CodeParam, profile: Profile): boolean {
  // B1 (NC-06): a count with `decimals` is a real number read as written.
  if (param.unit === 'count') return param.decimals !== true;
  // 5c-29: a `D` or `H` the code entry gives a unit is that amount, not an offset number (the
  // Okuma lathe `G71 … D0.4 H1.84`, the depth `D` of the Mazak cycles).
  if (param.unit !== undefined) return false;
  const address = upper(param.address);
  return address === upper(profile.addresses?.tool) || address === 'D' || address === 'H';
}

function fieldOf(param: CodeParam, value: string, readOnly: boolean, profile: Profile): FieldSpec {
  const field: FieldSpec = {
    id: param.address,
    type: readOnly ? 'text' : isWholeNumberWord(param, profile) ? 'integer' : 'number',
    label: `${param.address} — ${param.label}`,
    default: value,
  };
  if (readOnly) {
    field.readOnly = true;
    return field;
  }
  if (param.required === true) field.required = true;
  if (typeof param.min === 'number') field.min = param.min;
  if (typeof param.max === 'number') field.max = param.max;
  return field;
}

/** What the block says about its cycle: the form's values and fields, and the rows they come from. */
interface Reading {
  entry: CodeEntry;
  layout: Layout;
  block: BlockText;
  words: InspectedWord[];
  rows: Map<string, InspectedWord>;
  call: CallAt | null;
  args: string[];
  /** The parameters shown read-only because their value is no plain number, by address. */
  written: Map<string, WrittenValue>;
  form: CycleForm;
}

/**
 * D7.7 (`syntax.positionsUnread`): a word of the block that may not be the cycle's own, because a
 * move stands in the block, or a word of the cycle stands twice or in front of the cycle. The manuals
 * let a move and a cycle share a block and do not say which of two equal words the control takes.
 */
function hasForeignWords(tokens: readonly NcToken[], entry: CodeEntry, db: CodeDb): boolean {
  if (blockEntries(tokens, db).some((other) => other !== entry && other.group === 'motion')) return true;
  const own = new Set(paramsOf(entry).map((param) => upper(param.address)));
  const seen = new Set<string>();
  let behind = false;
  for (const token of tokens) {
    if (token.kind !== 'word' || token.address === undefined) continue;
    if (!behind && blockEntries([token], db)[0] === entry) {
      behind = true;
      continue;
    }
    const address = upper(token.address);
    if (!own.has(address)) continue;
    if (!behind || seen.has(address)) return true;
    seen.add(address);
  }
  return false;
}

/** The cycle written in the block at `input.line`, or a refusal, or null (rules 1–3). */
function readCycle(input: InspectInput, view: InspectView, after: ModalState | null): { ok: true; reading: Reading } | { ok: false; reason: Msg } | null {
  if (!input || input.lineCount < 1) return null;
  const cut = cutDefinition(input, view);
  if (cut) return { ok: false, reason: { ...cut.reason, params: { line: cut.line, code: cut.code } } };
  const { first, last } = blockRange(input, view.cp);
  if (last - first + 1 > CYCLE_FORM_LIMITS.lines) return { ok: false, reason: CYCLE_FORM_REFUSALS.tooLong };
  const block = readBlock(input, first, last, view);
  if (block.lines.some((l) => l.length > CYCLE_FORM_LIMITS.lineLength)) return { ok: false, reason: CYCLE_FORM_REFUSALS.tooLong };

  const inspection = inspectBlock({ ...input, line: first }, view, null, after);
  const cycle = inspection.cycle;
  const own = blockEntries(block.tokens.flat(), view.db).find(isCycle) ?? null;
  // 5d-38: a definition that is not `define` is what its block writes, whatever runs there (a
  // pattern runs the cycle defined before it, which the inspector names as the block's cycle).
  let entry: CodeEntry | null = own !== null && own.sets?.cycle !== 'define' && isDefinition(own) ? own : null;
  if (entry === null) {
    if (!cycle) {
      // A position under a modal cycle written above (Fanuc `X80.` after `G83 …`): the cycle runs
      // here, and its words are on that line.
      const active = after?.activeCycle;
      const runs = active ? lookupCode(view.db, active.code) : null;
      const moves = block.tokens.flat().some((t) => t.kind === 'word' && t.address !== undefined && t.value && isAxisWord(view.profile, t.address));
      if (own === null && active && runs && isCycle(runs) && (active.line < first || active.line > last) && moves) {
        return { ok: false, reason: { ...CYCLE_FORM_REFUSALS.elsewhere, params: { line: active.line } } };
      }
      return null;
    }
    entry = lookupCode(view.db, cycle.code);
    if (!entry) return null;
    if (own !== entry || cycle.role === 'calls') {
      return { ok: false, reason: { ...CYCLE_FORM_REFUSALS.elsewhere, params: { line: cycle.line } } };
    }
  }
  if (entry.verify === true) return { ok: false, reason: CYCLE_FORM_REFUSALS.verify };
  if (positionsUnread(view.profile) && hasForeignWords(block.tokens.flat(), entry, view.db)) return { ok: false, reason: CYCLE_FORM_REFUSALS.besideMove };
  // Rule 10: the database says which cycles are written in two blocks (the pairing heuristic
  // of the inspector paired an Okuma one-block cycle written twice in a row). T119: the form edits
  // the block it is on, with that block's parameters, where the database says which they are.
  let part: CycleBlock | undefined;
  if (entry.blocks === 2) {
    if (!declaresBlocks(entry)) return { ok: false, reason: CYCLE_FORM_REFUSALS.twoBlocks };
    if (cycle?.part === undefined) return { ok: false, reason: CYCLE_FORM_REFUSALS.whichBlock };
    part = cycle.part.index;
  }
  const params = part === undefined ? paramsOf(entry) : paramsOfBlock(entry, part);
  if (params.length === 0) return { ok: false, reason: CYCLE_FORM_REFUSALS.noParams };

  const layout = layoutOf(entry, view);
  const rows = paramRows(inspection.words, entry, part);
  const values: Record<string, string> = {};
  const fields: FieldSpec[] = [];
  const kept: string[] = [];
  let call: CallAt | null = null;
  let args: string[] = [];
  let readings: Record<string, Msg> | undefined;
  const written = new Map<string, WrittenValue>();
  const assigned = layout === 'klartext' ? writtenValues(block, view) : null;

  if (layout === 'call') {
    call = callOf(block, entry, view.db);
    if (!call) return { ok: false, reason: CYCLE_FORM_REFUSALS.noParams };
    args = splitArguments(call.token.valueText ?? '');
    params.forEach((param, i) => {
      const value = (args[i] ?? '').trim();
      values[param.address] = value;
      fields.push(fieldOf(param, value, value !== '' && plainNumber(value) === null, view.profile));
    });
    for (let i = params.length; i < args.length; i++) if (args[i].trim() !== '') kept.push(args[i].trim());
  } else {
    for (const param of params) {
      const row = rows.get(upper(param.address));
      const text = row === undefined ? assigned?.get(textTwin(param, params)) : undefined;
      const other = row === undefined ? (assigned?.get(upper(param.address)) ?? text) : undefined;
      if (other) written.set(upper(param.address), other);
      const value = row ? (row.token.valueText ?? '') : other === undefined ? '' : other === text ? `${textTwin(param, params)}=${text.text}` : other.text;
      values[param.address] = value;
      const readOnly = other !== undefined || (row !== undefined && (row.token.value === null || row.token.value === undefined || row.kind === 'variable'));
      fields.push(fieldOf(param, value, readOnly, view.profile));
      const reading = row && !readOnly ? readingOf(row) : null;
      if (reading !== null) (readings ??= {})[param.address] = reading;
    }
  }
  // Words the database does not know for this cycle (rule 2).
  const used = new Set(rows.values());
  const shown = new Set([...written.values()].flatMap((w) => w.tokens.map((t) => `${w.line}:${t.start}`)));
  for (const word of inspection.words) {
    if (used.has(word) || word.kind === 'code' || word.kind === 'call' || shown.has(`${word.line}:${word.token.start}`)) continue;
    if (word.token.kind === 'blockNumber' || word.token.kind === 'programMarker') continue;
    if (word.address !== null && paramIn(entry, word.address, part)) continue;
    kept.push(word.written);
  }

  const form: CycleForm = { entry, mode: 'edit', block: { first, last }, fields, values, kept };
  if (part !== undefined) form.part = part;
  if (readings !== undefined) form.readings = readings;
  return { ok: true, reading: { entry, layout, block, words: inspection.words, rows, call, args, written, form } };
}

/**
 * T146: how the machine reads each value of the block an edit would write (rule 13 for the values
 * as they are typed, so the form can say it beside each field while the user types), by field id.
 * Empty for a refused edit.
 */
export function cycleFormReadings(edit: CycleFormEdit, input: InspectInput, view: InspectView, after: ModalState | null): Record<string, Msg> {
  if (!edit.ok || edit.lines.length === 0) return {};
  const again = readCycle(spliced(input, edit.first, edit.last, edit.lines, edit.first), view, after);
  return again !== null && again.ok ? { ...(again.reading.form.readings ?? {}) } : {};
}

/** The form of the cycle at the cursor (rules 1–3); null when the cursor's block runs, defines or calls no cycle. */
export function cycleFormAt(input: InspectInput, view: InspectView, after: ModalState | null): CycleFormAt | null {
  const found = readCycle(input, view, after);
  if (found === null) return null;
  return found.ok ? { ok: true, form: found.reading.form } : { ok: false, reason: found.reason };
}

/** The empty form of `entry`, for a new block (rule 7). */
export function cycleFormFor(entry: CodeEntry, view: InspectView): CycleForm {
  const params = paramsOf(entry);
  return {
    entry,
    mode: 'insert',
    block: null,
    fields: params.map((param) => fieldOf(param, '', false, view.profile)),
    values: Object.fromEntries(params.map((param) => [param.address, ''])),
    kept: [],
  };
}

// ---------------------------------------------------------------------------------------------
// Checking one value (rule 3)
// ---------------------------------------------------------------------------------------------

/** A typed value as text: `undefined` (not given: unchanged), or the trimmed text (`''` cleared). */
function typedText(values: Record<string, unknown>, id: string): string | undefined {
  if (values === null || typeof values !== 'object' || !Object.prototype.hasOwnProperty.call(values, id)) return undefined;
  const raw = values[id];
  if (raw === undefined) return undefined;
  if (raw === null) return '';
  if (typeof raw === 'number') {
    if (!Number.isFinite(raw)) return String(raw);
    const text = String(raw);
    return /e/i.test(text) ? raw.toFixed(20).replace(/\.?0+$/, '') : text;
  }
  return typeof raw === 'string' ? raw.trim() : String(raw);
}

/** True when the machine reads `1` of this class as something other than 1 (point-less increments, a scale). */
function scaledWithoutPoint(cls: ResolvedClass, row: InspectedWord): boolean {
  if (cls === null || cls === 'count' || !row.how) return false;
  const one = parseNumber('1');
  if (!one) return false;
  const value = valueOf(one, cls, row.how.params, row.how.units);
  return value !== null && value !== '1';
}

/**
 * Rule 13: how the machine reads a word, where that is not the literal itself: a word written
 * without a point read in increments (`Q4000` = 4 mm on IS-B), and (T146) any other word whose
 * reading on the machine differs from what is written (a machine that scales every number).
 */
function readingOf(row: InspectedWord): Msg | null {
  const lit = row.token.value;
  const effective = row.value?.effective;
  if (!lit || typeof effective !== 'string' || row.value?.unit === null || row.value?.unit === undefined) return null;
  if (canonical(effective) === canonical(row.token.valueText ?? '')) return null;
  const params = { literal: row.token.valueText ?? '', value: `${canonical(effective)} ${String(row.value.unit)}` };
  return { key: lit.hasPoint ? 'cycleForm.reading' : 'cycleForm.withoutPoint', params };
}

/**
 * Rule 12: with a machine that reads a point-less length in increments, a typed value with more
 * decimals than the increment is refused; null where it fits or nothing is known.
 */
function tooFine(how: RewriteHow | undefined, typed: string, view: InspectView): Msg | null {
  if (!how || view.machine?.source?.numberInput !== 'machine') return null;
  const cls = how.cls;
  if (cls !== 'length' && cls !== 'angle') return null;
  const lit = plainNumber(typed);
  const one = parseNumber('1');
  const pointed = parseNumber('1.');
  if (!lit || !one || !pointed) return null;
  // Only where a point keeps the value as written and a point-less `1` is one increment.
  if (valueOf(pointed, cls, how.params, how.units) !== '1') return null;
  const increment = valueOf(one, cls, how.params, how.units);
  if (increment === null || increment === '1') return null;
  const decimals = (increment.split('.')[1] ?? '').replace(/0+$/, '').length;
  if ((lit.fracPart ?? '').replace(/0+$/, '').length <= decimals) return null;
  return { key: WRITE_BACK_ERRORS.rounded.key, params: { increment } };
}

/** Rule 9: the code that cancels `entry` when it is a cycle that stays on, or null. */
export function cancelOf(entry: CodeEntry, db: CodeDb): string | null {
  if (entry.modal !== true || entry.sets?.cycle !== 'start') return null;
  const cancel = (Array.isArray(db?.codes) ? db.codes : []).find((e) => e.sets?.cycle === 'cancel');
  return cancel ? cancel.code : null;
}

/** The effective value of a literal on the row's machine (the literal itself where it reads as written). */
function effectiveOf(literal: string, row: InspectedWord): string {
  const cls = row.how?.cls ?? null;
  const lit = plainNumber(literal);
  if (!lit || !row.how || cls === null || cls === 'count') return literal.replace(',', '.');
  return valueOf(lit, cls, row.how.params, row.how.units) ?? literal.replace(',', '.');
}

/**
 * `why`, with a lower bound that can be typed here. The inspector names the value on the machine, the
 * form takes the number as it is written (5h-21: `Q1`, which is 0.001 mm).
 */
function namingLowest(why: Msg | null, row: InspectedWord, takes: (typed: string) => boolean): Msg | null {
  const min = row.param?.min;
  if (why?.key !== 'inspector.why.min' || typeof min !== 'number' || min <= 0) return why;
  return { ...why, params: { min: lowestTaken(min, takes) } };
}

/** The inspector's checks on the reading of an added word; `null` when it may be written. */
function checkAdded(row: InspectedWord, param: CodeParam, view: InspectView): Msg | null {
  const check = (literal: string): Msg | null => checkValue(row, effectiveOf(literal, row), view) ?? tooFine(row.how, literal, view);
  return namingLowest(check(row.token.valueText ?? ''), row, (typed) => check(newValueText(typed, param, row, view)) === null);
}

/** The new text of a written word for `typed`, or why not, with a lower bound that can be typed. */
function rewriteRow(line: string, row: InspectedWord, typed: string, view: InspectView): { ok: true; text: string } | { ok: false; reason: Msg } {
  const result = rewriteLiteral(line, row, typed, view);
  if (result.ok) return result;
  return { ok: false, reason: namingLowest(result.reason, row, (t) => rewriteLiteral(line, row, t, view).ok) ?? result.reason };
}

/**
 * The new text of a written word for `typed`, or why not: the inspector's checks, then
 * `rewriteWord` with the word's own number form; `typed` is the literal (rule 3).
 */
function rewriteLiteral(line: string, row: InspectedWord, typed: string, view: InspectView): { ok: true; text: string } | { ok: false; reason: Msg } {
  if (row.token.value === null || row.token.value === undefined || row.kind === 'variable') return { ok: false, reason: CYCLE_FORM_REFUSALS.variable };
  if (!plainNumber(typed)) return { ok: false, reason: { key: 'inspector.why.notANumber' } };
  const edit = checkEdit(row);
  if (!edit.ok) return edit;
  if (!row.how) return { ok: false, reason: { key: 'inspector.why.waiting' } };
  const wanted = plainNumber(typed);
  if (!row.token.value.hasPoint && wanted && (wanted.fracPart ?? '').replace(/0+$/, '') !== '' && scaledWithoutPoint(row.how.cls, row)) {
    return { ok: false, reason: WRITE_BACK_ERRORS.rounded };
  }
  const fine = tooFine(row.how, typed, view);
  if (fine) return { ok: false, reason: fine };
  const result = rewriteWord(line, row.token, typed, { ...row.how, cls: null });
  if (!result.ok) return result;
  const head = row.token.text.length - (row.token.valueText ?? '').length;
  let valueText = result.text.slice(head);
  // The word's number form drops a bare typed point (`5.` into `Q4000`), which would make the value a count.
  if (wanted?.hasPoint && !valueText.includes('.')) {
    const { cls, params, units } = row.how;
    if (pointChanges(valueText, cls, params, units) || (row.param && countedFeed(valueText, row.param, row, view))) valueText += '.';
  }
  const why = checkValue(row, effectiveOf(valueText, row), view);
  if (why) return { ok: false, reason: why };
  return { ok: true, text: result.text.slice(0, head) + valueText };
}

/** The classes of a feed. */
const FEED_CLASSES: readonly ResolvedClass[] = ['feedPerMin', 'feedPerRev', 'feedPerTooth', 'inverseTime'];

/** Whether the point-less literal `typed` is worth another value than the same number with its point. */
function pointChanges(typed: string, cls: ResolvedClass, params: MachineParams, units: 'mm' | 'inch'): boolean {
  const lit = parseNumber(typed);
  const pointed = parseNumber(`${typed}.`);
  if (cls === null || cls === 'count' || !lit || !pointed || lit.hasPoint) return false;
  return valueOf(lit, cls, params, units) !== valueOf(pointed, cls, params, units);
}

/**
 * Whether a feed typed without a point is read in steps, and is the value typed once it has its
 * point. A feed under a letter of its own (Brother `E`) has no class, so no reading says per
 * minute or per revolution, nor that a machine is missing: it takes the point as soon as one of
 * the two is counted in steps, without a machine on any preset, if the point settles it on all.
 */
function countedFeed(typed: string, param: CodeParam, row: InspectedWord | undefined, view: InspectView): boolean {
  const how = row?.how;
  if (!how) return false;
  if (FEED_CLASSES.includes(how.cls)) return pointChanges(typed, how.cls, how.params, how.units);
  if (how.cls !== null || param.unit !== 'feed') return false;
  const presets = view.machine.source.numberInput === 'machine' ? [] : (view.profile.machineParams?.numberInput?.presets ?? []);
  const machines: MachineParams[] = presets.length > 0 ? presets.map((p) => ({ ...how.params, numberInput: p.value })) : [how.params];
  const pointed = parseNumber(`${typed}.`);
  const classes = ['feedPerMin', 'feedPerRev'] as const;
  if (!pointed) return false;
  const asTyped = canonical(typed);
  return (
    classes.some((cls) => machines.some((m) => pointChanges(typed, cls, m, how.units))) &&
    classes.every((cls) => machines.every((m) => canonical(valueOf(pointed, cls, m, how.units) ?? '') === asTyped))
  );
}

/**
 * A new word's value as written: as typed, with a point where the profile's point is significant
 * and the word is a length, an angle or a feed (rule 4), where the machine counts this feed in
 * steps without one although it reads the lengths as written (Haas settings 162 on and 77 off;
 * the profile's flag speaks for the lengths only), and where the number would otherwise pick a
 * feed stored on the machine (`addresses.storedFeedMax`).
 */
function newValueText(typed: string, param: CodeParam, row: InspectedWord | undefined, view: InspectView): string {
  const { profile } = view;
  const lit = plainNumber(typed);
  if (!lit || lit.hasPoint) return typed;
  const cls: ResolvedClass = row?.how?.cls ?? row?.value?.cls ?? null;
  // Read without the point it is a stored feed, which has no class.
  if (isFeedWord(profile, param.address) && (cls === null || FEED_CLASSES.includes(cls)) && storedFeedNumber(profile, typed) !== null) {
    return `${typed}.`;
  }
  if (countedFeed(typed, param, row, view)) return `${typed}.`;
  if (profile.syntax?.decimalPointSignificant !== true) return typed;
  const pointed: readonly ResolvedClass[] = ['length', 'angle', ...FEED_CLASSES];
  return pointed.includes(cls) ? `${typed}.` : typed;
}

// ---------------------------------------------------------------------------------------------
// Writing back (rules 4–8)
// ---------------------------------------------------------------------------------------------

interface Change {
  param: CodeParam;
  index: number;
  typed: string; // '' cleared
  current: string;
}

/** The changes the values make, and the errors of the values that cannot be taken. */
function changesOf(form: CycleForm, values: Record<string, unknown>, current: Record<string, string>, errors: Record<string, Msg>): Change[] {
  const out: Change[] = [];
  formParams(form).forEach((param, index) => {
    const typed = typedText(values, param.address);
    const now = current[param.address] ?? '';
    if (typed === undefined || typed === now) return;
    // Rule 11: a value written as a variable or an expression is kept, in every layout.
    if (form.fields.find((f) => f.id === param.address)?.readOnly === true) {
      errors[param.address] = CYCLE_FORM_REFUSALS.variable;
      return;
    }
    if (typed === '') {
      if (param.required === true) {
        errors[param.address] = CYCLE_FORM_REFUSALS.required;
        return;
      }
    } else if (!plainNumber(typed)) {
      const field = form.fields.find((f) => f.id === param.address);
      errors[param.address] = field?.readOnly ? CYCLE_FORM_REFUSALS.variable : { key: 'inspector.why.notANumber' };
      return;
    }
    out.push({ param, index, typed, current: now });
  });
  return out;
}

/** One replacement on a line of the block (columns of the original line). */
interface Patch {
  line: number;
  start: number;
  end: number;
  text: string;
}

function applyPatches(lines: readonly string[], patches: readonly Patch[]): string[] {
  const out = [...lines];
  const sorted = [...patches].sort((a, b) => a.line - b.line || b.start - a.start);
  for (const p of sorted) out[p.line] = out[p.line].slice(0, p.start) + p.text + out[p.line].slice(p.end);
  return out;
}

/**
 * 5c-04: a new word as the control reads it. Some addresses of more than one letter are read only
 * with `=`: the extended addresses of an Okuma take it (OSP-P200M programming manual
 * MG33-018-R11: `FA=` of `G85`/`G89` p. 142, `FA=` and `FB=` of `PMIL` p. 172, the equals sign
 * for an extended address p. 204), and `FA100` would be another word. The tokenizer says which:
 * the letter-address form where it reads as this address, else the form with `=`.
 */
function newWord(address: string, value: string, view: InspectView): string {
  const reads = (text: string): boolean => {
    const tokens = tokenizeLine(text, view.cp).tokens;
    return tokens.length === 1 && tokens[0].kind === 'word' && upper(tokens[0].address) === upper(address);
  };
  const equals = !reads(`${address}1`) && reads(`${address}=1`);
  return `${address}${equals ? '=' : ''}${value}`;
}

/**
 * 5c-04: whether two pieces of a block, put side by side, need a blank between them. An address
 * with `=` takes the letters and digits in front of it (`F9FA=300` is a word `F9FA`), and its
 * value takes what follows up to the next blank (`FA=300M54`).
 */
function needsBlank(left: string, right: string, view: InspectView): boolean {
  if (left === '' || /\s$/.test(left) || !/^[A-Za-z,]/.test(right)) return false;
  if (/^[A-Za-z][A-Za-z0-9_]*\s*=/.test(right)) return true;
  const last = tokenizeLine(left, view.cp).tokens.at(-1);
  return last?.kind === 'word' && left.slice(last.start, last.end).includes('=');
}

/** The span of a word with one space next to it (the one after, else the one before). */
function removalOf(line: string, token: NcToken): { start: number; end: number } {
  if (line[token.end] === ' ') return { start: token.start, end: token.end + 1 };
  if (token.start > 0 && line[token.start - 1] === ' ') return { start: token.start - 1, end: token.end };
  return { start: token.start, end: token.end };
}

/** The block separates its words with spaces (else it is packed). */
function spaced(tokens: readonly NcToken[]): boolean {
  const content = tokens.filter((t) => t.kind !== 'comment' && t.kind !== 'continuation');
  for (let i = 1; i < content.length - 1; i++) if (content[i].kind === 'whitespace') return true;
  return content.length === 0;
}

function editWords(r: Reading, changes: readonly Change[], view: InspectView, errors: Record<string, Msg>): string[] {
  const patches: Patch[] = [];
  const added: Change[] = [];
  for (const change of changes) {
    const row = r.rows.get(upper(change.param.address));
    if (!row) {
      if (change.typed !== '') added.push(change);
      continue;
    }
    const lineIndex = row.line - r.block.first;
    const line = r.block.lines[lineIndex];
    if (change.typed === '') {
      const span = removalOf(line, row.token);
      const gap = needsBlank(line.slice(0, span.start), line.slice(span.end), view) ? ' ' : '';
      patches.push({ line: lineIndex, ...span, text: gap });
      continue;
    }
    const result = rewriteRow(line, row, change.typed, view);
    if (!result.ok) errors[change.param.address] = result.reason;
    else patches.push({ line: lineIndex, start: row.token.start, end: row.token.end, text: result.text });
  }
  if (added.length > 0) {
    // After the block's last parameter word, else after the cycle's code (rule 4).
    let anchor: { line: number; end: number } | null = null;
    let code: { line: number; end: number } | null = null;
    const later = (a: { line: number; end: number }, b: { line: number; end: number } | null): boolean =>
      b === null || a.line > b.line || (a.line === b.line && a.end > b.end);
    for (const word of r.words) {
      const at = { line: word.line - r.block.first, end: word.token.end };
      if (word.kind === 'code') {
        const written = lookupCode(view.db, `${word.token.address ?? ''}${word.token.valueText ?? ''}`);
        if (written === r.entry && code === null) code = at;
        continue;
      }
      if (word.address !== null && paramIn(r.entry, word.address, r.form.part) !== null && later(at, anchor)) anchor = at;
    }
    anchor = anchor ?? code;
    if (anchor === null) {
      for (const c of added) errors[c.param.address] = CYCLE_FORM_REFUSALS.noWord;
    } else {
      const sep = spaced(r.block.tokens[anchor.line]) ? ' ' : '';
      const line = r.block.lines[anchor.line];
      const head = line.slice(0, anchor.end);
      let text = '';
      for (const c of added) {
        const word = newWord(c.param.address, c.typed, view);
        text += (sep || (needsBlank(head + text, word, view) ? ' ' : '')) + word;
      }
      if (needsBlank(head + text, line.slice(anchor.end), view)) text += ' ';
      patches.push({ line: anchor.line, start: anchor.end, end: anchor.end, text });
    }
  }
  return applyPatches(r.block.lines, patches);
}

/** The continuation marker of a line (Klartext `~`), with the space before it, or null. */
function continuationOf(line: string, view: InspectView): { start: number; end: number } | null {
  const tokens = tokenizeLine(line, view.cp).tokens;
  const mark = [...tokens].reverse().find((t) => t.kind !== 'whitespace');
  if (!mark || mark.kind !== 'continuation') return null;
  const start = mark.start > 0 && line[mark.start - 1] === ' ' ? mark.start - 1 : mark.start;
  return { start, end: line.length };
}

/** Every line but the last ends with the continuation marker, the last without (rule 5). Lines already right are untouched. */
function fixContinuations(lines: string[], view: InspectView): string[] {
  return lines.map((line, i) => {
    const mark = continuationOf(line, view);
    if (i < lines.length - 1) return mark ? line : `${line.replace(/\s+$/, '')} ~`;
    return mark ? line.slice(0, mark.start) : line;
  });
}

function editKlartext(r: Reading, changes: readonly Change[], view: InspectView, errors: Record<string, Msg>): string[] {
  const patches: Patch[] = [];
  const removeLines = new Set<number>();
  const added: Change[] = [];
  for (const change of changes) {
    const row = r.rows.get(upper(change.param.address));
    if (!row) {
      if (change.typed === '') continue;
      if (writesDefinitions(view.profile)) added.push(change);
      else errors[change.param.address] = CYCLE_FORM_REFUSALS.definitionForm;
      continue;
    }
    const lineIndex = row.line - r.block.first;
    const line = r.block.lines[lineIndex];
    if (change.typed === '') {
      // A line that holds nothing but this assignment, its comment and the marker goes whole.
      const others = r.block.tokens[lineIndex].filter(
        (t) => t.end <= row.token.start || t.start >= row.token.end,
      ).filter((t) => t.kind !== 'whitespace' && t.kind !== 'comment' && t.kind !== 'continuation');
      if (others.length === 0 && lineIndex > 0) {
        if (!writesDefinitions(view.profile)) errors[change.param.address] = CYCLE_FORM_REFUSALS.definitionForm;
        else removeLines.add(lineIndex);
      }
      else patches.push({ line: lineIndex, ...removalOf(line, row.token), text: '' });
      continue;
    }
    const result = rewriteRow(line, row, change.typed, view);
    if (!result.ok) errors[change.param.address] = result.reason;
    else patches.push({ line: lineIndex, start: row.token.start, end: row.token.end, text: result.text });
  }
  const patched = applyPatches(r.block.lines, patches);

  // New Q lines, each after the line of the parameter before it in the database's order.
  const params = formParams(r.form);
  const indent = (() => {
    for (const row of r.rows.values()) {
      const i = row.line - r.block.first;
      if (i > 0) return /^\s*/.exec(r.block.lines[i])?.[0] ?? '   ';
    }
    return '   ';
  })();
  const after = new Map<number, string[]>(); // original line index → new lines after it
  for (const change of added) {
    let at = 0;
    for (let k = change.index - 1; k >= 0; k--) {
      const row = r.rows.get(upper(params[k].address)) ?? r.written.get(upper(params[k].address));
      if (row && !removeLines.has(row.line - r.block.first)) {
        at = row.line - r.block.first;
        break;
      }
    }
    const list = after.get(at) ?? [];
    list.push(`${indent}${change.param.address}=${change.typed} ;${change.param.label.toUpperCase()}`);
    after.set(at, list);
  }
  const out: string[] = [];
  patched.forEach((line, i) => {
    if (!removeLines.has(i)) out.push(line);
    for (const extra of after.get(i) ?? []) out.push(extra);
  });
  // Lines that were already right stay as they were (a no-op keeps every byte).
  if (removeLines.size === 0 && added.length === 0) return out;
  return fixContinuations(out, view);
}

function editCall(r: Reading, changes: readonly Change[], view: InspectView, errors: Record<string, Msg>): string[] {
  const call = r.call as CallAt;
  const args = [...r.args];
  const original = args.length;
  const changed = new Set<number>();
  const space = args.slice(1).some((a) => a.startsWith(' ')) ? ' ' : '';
  for (const change of changes) {
    if (change.typed !== '') {
      const why = checkValue(argumentWord(change.param, change.typed), change.typed.replace(',', '.'), view);
      if (why) {
        errors[change.param.address] = why;
        continue;
      }
    }
    while (args.length <= change.index) args.push(args.length === 0 ? '' : space);
    const raw = args[change.index];
    const lead = /^\s*/.exec(raw)?.[0] ?? '';
    const trail = /\s*$/.exec(raw.slice(lead.length))?.[0] ?? '';
    args[change.index] = raw.trim() === '' ? `${raw.length > 0 && change.index > 0 ? space : ''}${change.typed}` : `${lead}${change.typed}${trail}`;
    changed.add(change.index);
  }
  // Empty arguments at the end that this edit made or added go, with their commas (rule 6).
  let length = args.length;
  while (length > 0 && args[length - 1].trim() === '' && (length - 1 >= original || changed.has(length - 1))) length--;
  const text = args.slice(0, length).join(',');
  const line = r.block.lines[call.line];
  const lines = [...r.block.lines];
  lines[call.line] = line.slice(0, call.argStart) + text + line.slice(call.argEnd);
  return lines;
}

/** A row for `checkValue` of a call's argument (rule 6): read as written, by its parameter's bounds. */
function argumentWord(param: CodeParam, typed: string): InspectedWord {
  const value = plainNumber(typed);
  const token: NcToken = { kind: 'word', start: 0, end: typed.length, text: typed, address: param.address, valueText: typed, value };
  return {
    line: 0,
    token,
    kind: 'cycleParam',
    written: typed,
    address: param.address,
    meaning: param.label,
    value: { cls: null, effective: typed, unit: null, source: null, readings: [] },
    notes: [],
    edit: { ok: true },
    param,
  };
}

/** Each changed or added value reads back from the new block as typed; and an added word passes the inspector's checks. */
function verify(r: Reading, changes: readonly Change[], next: InspectInput, view: InspectView, after: ModalState | null, errors: Record<string, Msg>): void {
  const again = readCycle(next, view, after);
  // T119: the block of a two-block cycle stays the block it was (clearing P and Q would make it the other one).
  if (!again || !again.ok || again.reading.entry !== r.entry || again.reading.form.part !== r.form.part) {
    for (const c of changes) if (!errors[c.param.address]) errors[c.param.address] = CYCLE_FORM_REFUSALS.noWord;
    return;
  }
  for (const c of changes) {
    if (errors[c.param.address]) continue;
    const now = again.reading.form.values[c.param.address] ?? '';
    if (c.typed === '') {
      if (now !== '') errors[c.param.address] = CYCLE_FORM_REFUSALS.noWord;
      continue;
    }
    const a = plainNumber(now);
    const b = plainNumber(c.typed);
    if (!a || !b || canonical(a.raw) !== canonical(b.raw)) {
      errors[c.param.address] = CYCLE_FORM_REFUSALS.noWord;
      continue;
    }
    if (c.current !== '' || r.layout === 'call') continue;
    // An added word: the inspector's checks on its reading (a machine-dependent reading is refused).
    const row = again.reading.rows.get(upper(c.param.address));
    if (!row) {
      errors[c.param.address] = CYCLE_FORM_REFUSALS.noWord;
      continue;
    }
    const edit = checkEdit(row);
    if (!edit.ok) {
      errors[c.param.address] = edit.reason;
      continue;
    }
    const why = checkAdded(row, c.param, view);
    if (why) errors[c.param.address] = why;
  }
}

/** `-012.500` → `-12.5`: the value without its spelling (a decimal comma read as the point). */
function canonical(text: string): string {
  const lit = plainNumber(text);
  if (!lit) return text;
  const int = lit.intPart.replace(/^0+/, '');
  const frac = (lit.fracPart ?? '').replace(/0+$/, '');
  if (int === '' && frac === '') return '0';
  return `${lit.sign === '-' ? '-' : ''}${int === '' ? '0' : int}${frac === '' ? '' : `.${frac}`}`;
}

/** The class each new word reads as, from a first composition of the block, so the point can be added (rule 4). */
function withPoints(r: Reading, changes: readonly Change[], view: InspectView, after: ModalState | null, input: InspectInput, compose: (cs: readonly Change[]) => string[]): Change[] {
  if (r.layout === 'call') return [...changes];
  const added = changes.filter((c) => c.current === '' && c.typed !== '');
  if (added.length === 0) return [...changes];
  const probe = compose(changes);
  const next = spliced(input, r.block.first, r.block.last, probe, r.block.first);
  const again = readCycle(next, view, after);
  if (!again || !again.ok) return [...changes];
  return changes.map((c) => {
    if (!added.includes(c)) return c;
    const row = again.reading.rows.get(upper(c.param.address));
    return { ...c, typed: newValueText(c.typed, c.param, row, view) };
  });
}

/** The block number of an inserted block by `{{N}}`'s rule (rule 7), with its separator, or `''`. */
function blockNumberText(env: TemplateEnv | undefined, profile: Profile, nth = 1): string {
  const p = env?.cp?.profile ?? profile;
  const numbering = p.numbering;
  const bn = p.syntax?.blockNumber;
  const consecutive = numbering?.mode === 'consecutive';
  if (!consecutive && env?.numbered !== true) return '';
  const step = consecutive ? 1 : numbering?.step ?? 10;
  const start = numbering?.start ?? (consecutive ? 0 : 10);
  const prev = env?.prevBlockNumber;
  const n = (typeof prev === 'number' && Number.isFinite(prev) ? prev + step : start) + (nth - 1) * step;
  const digits = String(n).padStart(numbering?.digits ?? 0, '0');
  if (bn?.mode === 'leading-integer') return `${digits} `;
  return `${bn?.prefix ?? 'N'}${digits}${' '.repeat(numbering?.spacesAfter ?? 1)}`;
}

function insertCycle(form: CycleForm, values: Record<string, unknown>, input: InspectInput, view: InspectView, after: ModalState | null, env?: TemplateEnv): CycleFormEdit {
  const errors: Record<string, Msg> = {};
  const entry = form.entry;
  // A new two-block cycle has two blocks to write: its template does that, not this form (rule 1).
  if (entry.blocks === 2) return { ok: false, errors: { [CYCLE_FORM_WHOLE]: CYCLE_FORM_REFUSALS.twoBlocks } };
  // Rule 9 (SK-01): not inside a cycle that is still on.
  const active = after?.activeCycle ?? null;
  const running = active ? lookupCode(view.db, active.code) : null;
  const cancel = running ? cancelOf(running, view.db) : null;
  if (active && running && cancel !== null) {
    return { ok: false, errors: { [CYCLE_FORM_WHOLE]: { ...CYCLE_FORM_REFUSALS.insideCycle, params: { code: active.code, line: active.line, cancel } } } };
  }
  const params = paramsOf(entry);
  const typed: { param: CodeParam; text: string }[] = [];
  for (const param of params) {
    const text = typedText(values, param.address) ?? '';
    if (text === '') {
      if (param.required === true) errors[param.address] = CYCLE_FORM_REFUSALS.required;
      continue;
    }
    if (!plainNumber(text)) {
      errors[param.address] = { key: 'inspector.why.notANumber' };
      continue;
    }
    typed.push({ param, text });
  }
  if (Object.keys(errors).length > 0) return { ok: false, errors };

  const layout = layoutOf(entry, view);
  if (layout === 'klartext' && !writesDefinitions(view.profile)) {
    return { ok: false, errors: { [CYCLE_FORM_WHOLE]: CYCLE_FORM_REFUSALS.definitionForm } };
  }
  const number = blockNumberText(env, view.profile);
  const compose = (items: readonly { param: CodeParam; text: string }[]): string[] => {
    if (layout === 'klartext') {
      const head = `${number}${entry.code} ${entry.label.toUpperCase()}`;
      const qs = items.map((t) => `   ${t.param.address}=${t.text} ;${t.param.label.toUpperCase()}`);
      return fixContinuations([head, ...qs], view);
    }
    if (layout === 'call') {
      const args: string[] = [];
      for (const t of items) {
        const i = params.indexOf(t.param);
        while (args.length < i) args.push('');
        args[i] = t.text;
      }
      return [`${number}${entry.code}(${args.join(',')})`];
    }
    return [`${number}${[entry.code, ...items.map((t) => newWord(t.param.address, t.text, view))].join(' ')}`];
  };

  // Where the new block goes: after the cursor's block (never inside a `~` block).
  const at = input.lineCount < 1 ? 0 : blockRange(input, view.cp).last;
  const place = (lines: readonly string[]): InspectInput => spliced(input, at + 1, at, lines, at + 1);

  // A point where the word reads as a length, an angle or a feed (rule 4), from a first reading.
  let items = typed;
  if (layout !== 'call') {
    const first = readCycle(place(compose(items)), view, after);
    if (first && first.ok) {
      items = items.map((t) => {
        const row = first.reading.rows.get(upper(t.param.address));
        return { ...t, text: newValueText(t.text, t.param, row, view) };
      });
    }
  }
  const lines = compose(items);
  const again = readCycle(place(lines), view, after);
  if (!again || !again.ok || again.reading.entry !== entry) {
    for (const t of items) errors[t.param.address] = CYCLE_FORM_REFUSALS.noWord;
    if (items.length === 0) errors[CYCLE_FORM_WHOLE] = CYCLE_FORM_REFUSALS.noWord;
    return { ok: false, errors };
  }
  for (const t of items) {
    const now = again.reading.form.values[t.param.address] ?? '';
    if (canonical(now) !== canonical(t.text)) {
      errors[t.param.address] = CYCLE_FORM_REFUSALS.noWord;
      continue;
    }
    if (layout === 'call') {
      const why = checkValue(argumentWord(t.param, t.text), t.text.replace(',', '.'), view);
      if (why) errors[t.param.address] = why;
      continue;
    }
    const row = again.reading.rows.get(upper(t.param.address));
    if (!row) {
      errors[t.param.address] = CYCLE_FORM_REFUSALS.noWord;
      continue;
    }
    const edit = checkEdit(row);
    if (!edit.ok) {
      errors[t.param.address] = edit.reason;
      continue;
    }
    const why = checkAdded(row, t.param, view);
    if (why) errors[t.param.address] = why;
  }
  if (Object.keys(errors).length > 0) return { ok: false, errors };
  // Rule 9: a cycle that stays on is cancelled in a block of its own after it.
  const ends = cancelOf(entry, view.db);
  if (ends !== null) return { ok: true, first: at + 1, last: at, lines: [...lines, `${blockNumberText(env, view.profile, 2)}${ends}`] };
  return { ok: true, first: at + 1, last: at, lines };
}

/** The edit for the confirmed `values` (rules 4–8); `env` numbers an inserted block. Never corrects a value. */
export function applyCycleForm(
  form: CycleForm,
  values: Record<string, unknown>,
  input: InspectInput,
  view: InspectView,
  after: ModalState | null,
  env?: TemplateEnv,
): CycleFormEdit {
  if (form.mode === 'insert' || form.block === null) return insertCycle(form, values, input, view, after, env);

  const whole = (reason: Msg): CycleFormEdit => ({ ok: false, errors: { [CYCLE_FORM_WHOLE]: reason } });
  if (form.block.first < 1 || form.block.last > input.lineCount) return whole(CYCLE_FORM_REFUSALS.changed);
  const found = readCycle({ ...input, line: form.block.first }, view, after);
  if (!found) return whole(CYCLE_FORM_REFUSALS.changed);
  if (!found.ok) return whole(found.reason);
  const r = found.reading;
  if (r.entry !== form.entry || r.form.part !== form.part || r.block.first !== form.block.first || r.block.last !== form.block.last) return whole(CYCLE_FORM_REFUSALS.changed);

  const errors: Record<string, Msg> = {};
  const changes = changesOf(r.form, values, r.form.values, errors);
  if (changes.length === 0 && Object.keys(errors).length === 0) {
    return { ok: true, first: r.block.first, last: r.block.last, lines: [...r.block.lines] };
  }
  const compose = (cs: readonly Change[]): string[] => {
    const scratch: Record<string, Msg> = {};
    if (r.layout === 'klartext') return editKlartext(r, cs, view, scratch);
    if (r.layout === 'call') return editCall(r, cs, view, scratch);
    return editWords(r, cs, view, scratch);
  };
  const final = withPoints(r, changes, view, after, input, compose);
  const lines = r.layout === 'klartext' ? editKlartext(r, final, view, errors) : r.layout === 'call' ? editCall(r, final, view, errors) : editWords(r, final, view, errors);
  // Every value without an error of its own is read back, so the form shows every problem at once.
  const next = spliced(input, r.block.first, r.block.last, lines, r.block.first);
  verify(r, final, next, view, after, errors);
  if (Object.keys(errors).length > 0) return { ok: false, errors };
  return { ok: true, first: r.block.first, last: r.block.last, lines };
}
