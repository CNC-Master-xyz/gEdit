// The outline index behind the program map, the quick outline and folding
// (plan §7.4, AD-12). Owner: WP3.5.
//
// `OutlineIndex` caches the classification of each line and splices that cache on a
// content change, so a one-line edit in a 300k-line program costs one line of work plus a
// linear aggregation, not a full re-parse. There is no worker: the first build runs after
// the first render, in short slices (`OutlineService`, `app/outlineService.ts`): the lines are
// read in runs (`applyChange`), and the tree is made in runs too (`aggregateSome`, T136).
//
// Two passes, and the split between them is the whole design:
//
//   classify(line)   pure, per line, no neighbours. Runs the profile's `outline` rules
//                    and the tool-call rule over one line and keeps the result in
//                    `marks`. Because it looks at nothing else, an edit only ever
//                    reclassifies the lines that changed.
//   aggregate()      linear over `marks`. Everything that needs neighbours happens here:
//                    the last `T` before a tool change, the descriptive comment near a
//                    tool line, the tree, and `endLine`. It is cheap because it reads the
//                    cached marks, never the text.
//
// Rules (plan §5 WP3.5, dialect-profiles.md "Outline (program map)"):
//   - The first matching `outline` rule of the profile wins. `comment` and `section`
//     rules see the raw line; every other rule sees the line with comments masked, so
//     `(T1 M6)` in a comment is never a tool change. The mask also covers a program name
//     (`<SHAFT-T12>` masks as `<_____-___>`, `mask.ts`), so a program or call rule shows
//     the names in its match as the real line writes them.
//   - A tool change outranks the `outline` rules: it is the spine of the map.
//   - `toolCall.toolFrom: 'same-line-or-last'` takes the tool from the same line or from
//     the last `T` word before it; a bare `T` word is not a tool change. `'last-before'`
//     (D3-4c) takes it from the last `T` word before the line only: a `T` on the tool line
//     is the next tool.
//   - The result is a two-level tree: an item inside a tool segment becomes a child of
//     it. The plan names comments and sections; a `stop` or a `label` between two tool
//     calls is inside that segment just as much, and leaving those at the top level
//     printed them *after* the segment's children, out of line order.
//   - A tool label is `T<n>` plus the nearest descriptive comment (trailing on the line,
//     else up to 3 lines above, else up to 2 lines below), filtered by
//     `toolList.commentFilter`. "Nearest" is not enough on its own: the scan stops at a
//     program header, whose comment is the program's title, and at another tool change,
//     and it drops a comment that names a different tool. A header tool-list line
//     (`(T5  D12 FLAT END MILL)`, `syntax-fanuc` §5.3) labels a tool that has no comment
//     of its own, and gives up its `T<n>` because the row already carries it.
//   - `endLine` closes a segment, which is what the folding provider ranges over. A tool
//     segment ends before the next tool change or the next program start; a program ends
//     before the next program; a section ends before the next section, tool or program.
//   - Lines the map does not read (`unread`, 5d-54: the ISO part of a Sinumerik program) are one
//     row with the first of them. The part may have changed the tool, so it closes the segment
//     above it, and the tool in use below it is not known.

import { dataEntryEffectOf, dataEntryOf, type DataEntryEffect, type DataEntryRule } from '$lib/core/nc/dataEntry';
import { maskComments } from '$lib/core/nc/mask';
import { commentStepOf, hasBlockComments, tokenizeLine } from '$lib/core/nc/tokenizer';
import { namesNoTool, nextTool, type NextTool } from '$lib/core/nc/nextTool';
import { unreadTool } from '$lib/core/nc/unreadTool';
import type { MacroLine, MacroLines } from '$lib/core/codes/macroCalls';
import type { CompiledProfile, OutlineKind } from './types';

/** One row of the program map. Lines are 1-based, like Monaco's. */
export interface OutlineItem {
  kind: OutlineKind;
  line: number;
  /** Last line of the segment, for folding. */
  endLine?: number;
  /** Display text; already assembled, not an i18n key. */
  text: string;
  /** Tool number of a `tool` item, as written in the program. */
  tool?: string;
  /** `channel` rows of a program with channels: the channel's id, `''` for "Outside the channels". */
  channelId?: string;
  /**
   * A `sync` row that stands for all of its channel's waits (M12 performance fix F1): the map
   * lists a channel's waits one by one up to `SYNC_ROWS_MAX` and past it shows this one row,
   * on the first wait's line, with their number.
   */
  count?: number;
  children?: OutlineItem[];
}

/** Lines the map shows as one row and does not read (1-based). */
export interface UnreadLines {
  first: number;
  last: number;
  text: string;
}

/** Between the tool label and its descriptive comment (`T1 — CONTOUR ROUGH`). */
const LABEL_SEPARATOR = ' — ';

/** How far `toolList.description` looks for a comment that describes a tool call. */
const LOOK_ABOVE = 3;
const LOOK_BELOW = 2;

/** Above this many new lines, `applyChange` rebuilds the tail instead of spreading it. */
const MAX_SPREAD = 1024;

/** What one line contributes. `null` in `marks` means "this line says nothing". */
interface LineMark {
  /** The `outline` rule that matched, or null. Never `'tool'`: that comes from `isTool`. */
  kind: OutlineKind | null;
  /** Display text of `kind`. */
  text: string;
  /** The tool-call trigger fired on this line. */
  isTool: boolean;
  /** The tool written on this line, trigger or not (`T2` on its own preselects a tool). */
  tool: string | null;
  /** The tool word as written when its number cannot be read (`T#5`); `tool` is then null. */
  unread: string | null;
  /** The tool that word names if it is a call, where no manual says whether it is one (`G180 T0202`). */
  perhaps: string | null;
  /** The tool the change on this line selects for the next one (`toolCall.next`). */
  next: NextTool | null;
  /**
   * The `tool` match's `axis` group took part (Klartext's tool axis, `spec.axisAware`
   * only). False on every other profile, and false here too when `tool` is null.
   */
  axis: boolean;
  /**
   * `tool` is written the way `toolCall.ignore` says a tool is unloaded (`T0`). A tool
   * change that takes its tool from this preselection (`T0`, then `M6` on a line of its own)
   * unloads the spindle, exactly as `M6 T0` on one line does.
   */
  unload: boolean;
  /** Comment or heading text of this line, usable as a tool description. */
  description: string | null;
  /** What the line does to the macro calls (`G65`, `G66.1`, `G67`), code by code; a `T` among their words is a variable. */
  macro: readonly MacroLine[] | null;
}

/** The per-profile settings the two passes read, derived once. */
interface OutlineSpec {
  /** `toolCall.toolFrom` is `'same-line-or-last'` or `'last-before'`: every line's `T` word is read. */
  toolFromLast: boolean;
  /** `toolCall.toolFrom === 'last-before'` (D3-4c): the tool line loads the `T` written before it. */
  toolFromBefore: boolean;
  description: 'auto' | 'above' | 'below' | 'trailing';
  /** A description that matches is decoration (`------`), not a description. */
  commentFilter: RegExp | null;
  dropLeadingZeros: boolean;
  collapseOffsetDigits: boolean;
  comments: { start: string; end: string | null }[];
  /** True when any code rule needs the masked line (all of them but comment/section). */
  needsMask: boolean;
  /**
   * `toolCall.tool` carries an `(?<axis>…)` group (Klartext's tool axis).
   *
   * On such a profile, a `TOOL CALL` with no tool argument at all is always a speed
   * change (there is nothing to change tool *to*), and one whose tool number matches the
   * tool already in the spindle is a speed change too when it gives no axis — a control
   * only swaps in a sister tool when the axis is named (syntax-heidenhain §5.1). Every
   * other profile's `tool` pattern has no `axis` group, so this is always false there and
   * the rule below never runs.
   */
  axisAware: boolean;
}

const SPECS = new WeakMap<CompiledProfile, OutlineSpec>();

function buildSpec(cp: CompiledProfile): OutlineSpec {
  const toolList = cp.profile.toolList;
  const comments = (cp.profile.syntax?.comments ?? [])
    .filter((marker) => typeof marker?.start === 'string' && marker.start !== '')
    .map((marker) => ({ start: marker.start, end: typeof marker.end === 'string' && marker.end !== '' ? marker.end : null }));
  return {
    toolFromLast: cp.profile.toolCall?.toolFrom === 'same-line-or-last' || cp.profile.toolCall?.toolFrom === 'last-before',
    toolFromBefore: cp.profile.toolCall?.toolFrom === 'last-before',
    description: toolList?.description ?? 'auto',
    commentFilter: cp.re.commentFilter ?? null,
    dropLeadingZeros: toolList?.dropLeadingZeros === true,
    collapseOffsetDigits: toolList?.collapseOffsetDigits === true,
    comments,
    // A program name is masked too (`syntax.programNames`), comments or not.
    needsMask: comments.length > 0 || typeof cp.profile.syntax?.programNames === 'string',
    axisAware: cp.re.tool.source.includes('(?<axis>'),
  };
}

function specOf(cp: CompiledProfile): OutlineSpec {
  let spec = SPECS.get(cp);
  if (!spec) {
    spec = buildSpec(cp);
    SPECS.set(cp, spec);
  }
  return spec;
}

/** True when the line is empty or holds nothing but whitespace. */
function isBlank(line: string): boolean {
  for (let i = 0; i < line.length; i++) {
    const code = line.charCodeAt(i);
    if (code !== 0x20 && code !== 0x09 && code !== 0x0b && code !== 0x0c && code !== 0xa0) return false;
  }
  return true;
}

/**
 * The comment text of a line, read off the mask.
 *
 * `maskComments` blanks exactly the comment spans and keeps every offset, so a run of
 * blanks in the mask that is not blank in the line is a comment. The last one wins: a
 * trailing comment describes the code in front of it, which is what a tool call needs.
 */
function commentTextOf(line: string, masked: string): string | null {
  if (masked === line) return null;
  let found: string | null = null;
  let i = 0;
  while (i < line.length) {
    if (masked.charCodeAt(i) !== 0x20) {
      i++;
      continue;
    }
    let j = i;
    while (j < line.length && masked.charCodeAt(j) === 0x20) j++;
    const span = line.slice(i, j).trim();
    if (span !== '') found = span;
    i = j;
  }
  return found;
}

/** Drops the comment delimiters a span still carries (`(D8 DRILL)`, `; D8 DRILL`). */
function stripMarkers(text: string, spec: OutlineSpec): string {
  for (const marker of spec.comments) {
    if (!text.toUpperCase().startsWith(marker.start.toUpperCase())) continue;
    let inner = text.slice(marker.start.length);
    if (marker.end !== null && inner.toUpperCase().endsWith(marker.end.toUpperCase())) {
      inner = inner.slice(0, inner.length - marker.end.length);
    }
    return inner.trim();
  }
  return text.trim();
}

/**
 * What an outline rule shows: its `text` group, else the whole match, else the line.
 *
 * The match is preferred over the `name` group, because `O1001` and `LBL 1` read better
 * in the map than the bare `1001` and `1` the group carries.
 *
 * `end`, `label` and the other non-`comment`/`section` rules run over the *masked* line
 * (§7.4), so a comment sitting inside their match — `NEND (UNLOAD) M02` — comes back as a
 * run of blanks where `maskComments` erased it. `masked` is only passed when it differs
 * from `line`, and then the `text` group's span is read off the real line instead: the
 * group's value is always a contiguous slice of `match[0]` (a capture can be nothing
 * else), so its offset inside `match[0]` is also its offset inside `line`.
 */
function displayText(match: RegExpExecArray, line: string, masked?: string): string {
  const named = match.groups?.text;
  if (typeof named === 'string' && named.trim() !== '') {
    if (masked !== undefined && masked !== line) {
      const offset = match[0].indexOf(named);
      if (offset >= 0) {
        const start = match.index + offset;
        const unmasked = line.slice(start, start + named.length).trim();
        if (unmasked !== '') return unmasked;
      }
    }
    return named.trim();
  }
  const whole = match[0].trim();
  return whole !== '' ? whole : line.trim();
}

/** An outline rule with the `d` flag, built on first use, so a match has its offsets. */
const WITH_INDICES = new WeakMap<RegExp, RegExp>();

function withIndices(re: RegExp): RegExp {
  let found = WITH_INDICES.get(re);
  if (!found) {
    found = new RegExp(re.source, `${re.flags.replace(/[gyd]/g, '')}d`);
    WITH_INDICES.set(re, found);
  }
  return found;
}

/**
 * What a program or call rule shows, with the program names in it as they are written.
 *
 * The rule has to match the masked line, or a `T12` or an `M98 P1` inside a comment or a
 * program name would count; but on the masked line a name is `<_____>` (`mask.ts`), and
 * the map has to show `<SHAFT_T12>` and `M98 <SUB_1> L2`. So the text is the masked text
 * of the match with every character the mask did not blank taken from the real line: a
 * name comes back, and a comment the match ran over stays the blanks it always showed.
 * A line whose mask changed nothing reads the same either way and skips the second match.
 */
function displayTextAsWritten(re: RegExp, masked: string, line: string): string | null {
  if (masked === line) return null;
  const match = withIndices(re).exec(masked);
  if (match === null) return null;
  const unmasked = (span: [number, number] | undefined): string => {
    if (!span) return '';
    let out = '';
    for (let i = span[0]; i < span[1]; i++) out += masked.charCodeAt(i) === 0x20 ? ' ' : line[i];
    return out.trim();
  };
  const named = unmasked(match.indices?.groups?.text);
  if (named !== '') return named;
  const whole = unmasked(match.indices?.[0]);
  return whole !== '' ? whole : null;
}

/**
 * Whether `line` writes a parameter of the block above it (`Q200=2 ;CLEARANCE`, no block
 * number): the control puts the name of the parameter behind it, and that describes no tool.
 * Only where a block goes on over lines by a mark (`syntax.continuation`).
 */
function parameterOfBlockAbove(line: string, cp: CompiledProfile): boolean {
  if (!cp.re.continuation) return false;
  return tokenizeLine(line, cp).tokens.find((token) => token.kind !== 'whitespace')?.kind === 'variable';
}

/**
 * Classifies one line on its own. This is the only function that touches the text, and it
 * never looks at another line, which is what makes `applyChange` a splice.
 */
function classify(line: string, cp: CompiledProfile, spec: OutlineSpec, macros: MacroLines | null): LineMark | null {
  if (isBlank(line)) return null;

  const masked = spec.needsMask ? maskComments(line, cp) : line;
  const macro = macros?.read(masked) ?? null;
  const toMacro = macro !== null && macro.some((what) => what !== 'ends');

  let kind: OutlineKind | null = null;
  let text = '';
  for (const rule of cp.re.outline) {
    const raw = rule.kind === 'comment' || rule.kind === 'section';
    const match = rule.re.exec(raw ? line : masked);
    if (match === null) continue;
    kind = rule.kind;
    const asWritten = kind === 'program' || kind === 'subprogram-call' ? displayTextAsWritten(rule.re, masked, line) : null;
    text = asWritten ?? displayText(match, line, raw ? undefined : masked);
    break;
  }

  // A trigger line that also matches `toolCall.ignore` is not a tool change: a Fanuc lathe
  // writes `T0100` to cancel the offset of station 1, and `G00 X100. Z100. T0100` to
  // retract with it. Counting those would put a tool step on every retract (§7.1).
  //
  // The answer only matters on a line that triggers or names a tool, so it is asked there
  // and nowhere else. `toolCall.ignore` may be an expensive pattern (Fanuc's "the first T
  // of the line is T0" tests a lookahead at every character), and WebKit runs it several
  // times slower than V8: asked on all 300k lines of a 10 MB program it stretched the
  // first build of the map past two seconds, and the chunk that was still running made
  // the first tab switch away from that program miss its 100 ms (`m1-perf-open`).
  // A tool number that is a variable: the tool rules read the line as they read a number.
  const unreadFound = toMacro ? null : unreadTool(masked, cp, () => tokenizeLine(line, cp).tokens);
  const subject = unreadFound?.probe ?? masked;
  // The words of a macro call are variables of the macro (`G65 P9010 T5`: #20).
  const triggered = !toMacro && cp.re.toolTrigger.test(subject);
  const ignoredTrigger = triggered && (cp.re.toolIgnore?.test(subject) ?? false);
  // D3-4c `last-before`: the ignore rule only marks the line's `T` as an unload (`M6 T0`
  // loads the tool selected before it and preselects the unload).
  const isTool = triggered && (!ignoredTrigger || spec.toolFromBefore);
  let tool: string | null = null;
  let axis = false;
  if (isTool || (spec.toolFromLast && !toMacro)) {
    const match = cp.re.tool.exec(subject);
    if (match !== null) {
      const group = match.groups?.tool;
      // A group that took no part in the match is a group the pattern made optional
      // (Klartext's tool number, so an axis or an `S` alone can still be read): no
      // fallback to the whole match, which would turn "no tool" into a garbage one.
      tool = typeof group === 'string' && group !== '' ? group.trim() : null;
      const axisGroup = match.groups?.axis;
      axis = typeof axisGroup === 'string' && axisGroup !== '';
    }
  }

  const unread = unreadFound !== null && (isTool || spec.toolFromLast) ? unreadFound.written : null;
  if (unread !== null) tool = null;
  const perhaps = unread !== null ? (unreadFound?.station ?? null) : null;

  let description: string | null = null;
  if (kind === 'comment' || kind === 'section') description = text;
  else {
    const span = commentTextOf(line, masked);
    if (span !== null && !parameterOfBlockAbove(line, cp)) description = stripMarkers(span, spec);
  }
  if (description !== null && (description === '' || spec.commentFilter?.test(description) === true)) {
    description = null;
  }

  if (kind === null && !isTool && tool === null && unread === null && description === null && macro === null) return null;
  // A tool change with neither a tool number nor a comment still needs a label, so the
  // line itself is kept as the last fallback (`M6` on its own after no `T` at all).
  if (isTool && kind === null && text === '') text = line.trim();
  const next = isTool ? nextTool(masked, cp) : null;
  return { kind, text, isTool, tool, unread, perhaps, next, axis, unload: tool !== null && (triggered ? ignoredTrigger : (cp.re.toolIgnore?.test(masked) ?? false)), description, macro };
}

/**
 * A speed-only `TOOL CALL` on an axis-aware profile: no tool argument at all, or the same
 * tool as `previousTool` with no axis named (syntax-heidenhain §5.1). Always false off an
 * axis-aware profile, so no other dialect's `M6` or bare `T` is ever downgraded by it.
 */
function isSpeedOnlyCall(mark: LineMark, previousTool: string | null, spec: OutlineSpec): boolean {
  if (!spec.axisAware) return false;
  // A variable may be another tool than the one before.
  if (mark.tool === null) return mark.unread === null;
  return !mark.axis && previousTool !== null && sameTool(mark.tool, previousTool, spec);
}

/** True for a tool written as a name in quotation marks (`T="ROUGH_80"`, `T="007"`). */
function quoted(tool: string): boolean {
  return tool.length >= 2 && tool.startsWith('"') && tool.endsWith('"');
}

/**
 * The tool as it identifies a station: quotes gone, a lathe offset pair collapsed.
 *
 * A name in quotation marks is a name, whatever characters it holds: it is never collapsed
 * like an offset pair, because on a control with tool management `T="007"` names a tool and
 * `T7` a place in the magazine (G10 M8). `tool_list.py` reads tools the same way.
 */
function bareTool(tool: string, spec: OutlineSpec): string {
  if (quoted(tool)) return tool.slice(1, -1);
  let value = tool;
  if (spec.collapseOffsetDigits && /^\d+$/.test(value) && value.length >= 4 && value.length % 2 === 0) {
    value = value.slice(0, value.length / 2);
  }
  return value;
}

const LEADING_ZEROS = /^0+(?=\d)/;

/**
 * `T01` → `T1`, `T0101` → `T1` on a lathe profile, `"MILL_D10"` → `MILL_D10`.
 *
 * A name keeps every character it was written with, and one made of digits only keeps its
 * quotation marks too (`"007"`), so the map never shows it as the number it is not.
 */
function toolLabel(tool: string, spec: OutlineSpec): string {
  let value = bareTool(tool, spec);
  if (quoted(tool)) return /^\d+$/.test(value) || value === '' ? tool : value;
  if (!/^\d/.test(value)) return value;
  if (spec.dropLeadingZeros) value = value.replace(LEADING_ZEROS, '');
  return `T${value}`;
}

/**
 * The tool's number for comparing, or null for a name or a `QS` parameter.
 *
 * Always without leading zeros, whatever the profile does for display: `T01` and `T1` are
 * the same station, and the header tool list may write either. A name in quotation marks
 * has no number, digits or not.
 */
function toolNumberOf(tool: string, spec: OutlineSpec): string | null {
  if (quoted(tool)) return null;
  const value = bareTool(tool, spec);
  return /^\d+$/.test(value) ? value.replace(LEADING_ZEROS, '') : null;
}

/**
 * Whether `a` and `b` name the same station — the same test the tool list keys a row by,
 * so a Klartext `TOOL CALL` matches "the tool already in the spindle" exactly when it
 * would land in the same row: numerically for a number, literally for a name or `QS`.
 */
function sameTool(a: string, b: string, spec: OutlineSpec): boolean {
  const an = toolNumberOf(a, spec);
  const bn = toolNumberOf(b, spec);
  if (an !== null || bn !== null) return an === bn;
  return bareTool(a, spec) === bareTool(b, spec);
}

/**
 * A comment that names a tool in front: `T5  D12 FLAT END MILL`, the line a CAM post
 * prints in the header tool list (`syntax-fanuc` §5.3).
 */
const TOOL_LIST_ENTRY = /^T0*(\d+)(?![\d.])[\s:\-–—]*/i;

/** `T5  D12 FLAT END MILL` → `{ number: '5', text: 'D12 FLAT END MILL' }`, else null. */
function toolListEntry(description: string | null): { number: string; text: string } | null {
  if (description === null) return null;
  const match = TOOL_LIST_ENTRY.exec(description);
  if (match === null) return null;
  const text = description.slice(match[0].length).trim();
  return text === '' ? null : { number: match[1].replace(LEADING_ZEROS, ''), text };
}

/**
 * The part of a comment that describes tool `number`, or null when it describes another.
 *
 * Without this, the nearest comment wins whoever it belongs to, and a header tool list
 * two lines up labels `T5` with the line that describes `T6` — the most damaging thing a
 * program map can say. A comment that names *this* tool loses the number, because the row
 * already carries it (`T4 — D16 FACE MILL`, not `T4 — T4  D16 FACE MILL`).
 */
function ownDescription(description: string, number: string | null): string | null {
  if (!TOOL_LIST_ENTRY.test(description)) return description;
  const listed = toolListEntry(description);
  if (listed === null || listed.number !== number) return null;
  return listed.text;
}

/** What a line does to a comment over several lines (`open`, `close`) or to a data entry. */
type Step = 'close' | DataEntryEffect;

const opensStretch = (step: Step): boolean => step === 'open' || step === 'restart';

export class OutlineIndex {
  private readonly cp: CompiledProfile;
  private readonly spec: OutlineSpec;
  private readonly macros: MacroLines | null;
  /** One entry per line, `marks[i]` for line `i + 1`; null when the line says nothing. */
  private marks: (LineMark | null)[] = [];
  /**
   * A dialect with a stretch of lines that are no program (else null): a comment over several lines
   * (D7.7), or a data entry (Fanuc `G10 L52` … `G11`: a `T101` in it is a value, no tool). What each
   * line says on its own, and what it does to such a stretch. `marks` is `own` with the lines inside
   * one hidden (`hideInside`), so `classify` still never looks at another line.
   */
  private own: { marks: (LineMark | null)[]; steps: (Step | null)[] } | null = null;
  /** The data entry of the profile when `own` is about that, null when it is about comments. */
  private readonly data: DataEntryRule | null;
  /** The last aggregation, dropped by every change. */
  private tree: OutlineItem[] | null = null;
  private tools: number[] | null = null;
  /** An aggregation that `aggregateSome` has started and not finished (T136), or null. */
  private agg: Aggregation | null = null;

  /**
   * `macros`: the macro calls of the document's code database (`macroLinesOf`); null reads every `T` as a tool word.
   * `unread` answers the lines of the text the marks were read from that the map leaves unread, in order.
   */
  constructor(cp: CompiledProfile, macros: MacroLines | null = null, private readonly unread?: () => readonly UnreadLines[]) {
    this.cp = cp;
    this.macros = macros;
    this.spec = specOf(cp);
    this.data = hasBlockComments(cp) ? null : dataEntryOf(cp);
    if (hasBlockComments(cp) || this.data !== null) this.own = { marks: [], steps: [] };
  }

  /** What `line` does to a stretch that is no program. */
  private stepOf(line: string): Step | null {
    return this.data === null ? commentStepOf(line, this.cp) : dataEntryEffectOf(line, this.cp, this.data);
  }

  /** Rebuilds the whole index from `lines` (1-based when read back). */
  reset(lines: string[]): void {
    const marks: (LineMark | null)[] = new Array<LineMark | null>(lines.length);
    for (let i = 0; i < lines.length; i++) marks[i] = classify(lines[i], this.cp, this.spec, this.macros);
    this.marks = marks;
    if (this.own !== null) {
      this.marks = [];
      this.own = { marks, steps: lines.map((line) => this.stepOf(line)) };
      this.hideInside(0);
    }
    this.invalidate(0);
  }

  /**
   * Replaces lines `startLine`..`endLineOld` (1-based, inclusive) with `newLines`.
   *
   * The common case — one line replaced by one line — writes a single slot, so an edit in
   * a 300k-line program costs one `classify` call and nothing else.
   */
  applyChange(startLine: number, endLineOld: number, newLines: string[]): void {
    if (this.own !== null) {
      const { marks, steps } = this.own;
      const at = Math.max(1, Math.min(startLine, marks.length + 1)) - 1;
      const to = Math.max(at, Math.min(endLineOld, marks.length));
      const fresh = newLines.map((line) => classify(line, this.cp, this.spec, this.macros));
      const freshSteps = newLines.map((line) => this.stepOf(line));
      if (fresh.length <= MAX_SPREAD && freshSteps.every((step) => step === null) && steps.slice(at, to).every((step) => step === null)) {
        // No comment and no data entry begins or ends here: only these lines change, as in every other dialect.
        const shown = this.openAbove(at) ? fresh.map((mark) => this.insideMark(mark)) : fresh;
        marks.splice(at, to - at, ...fresh);
        steps.splice(at, to - at, ...freshSteps);
        this.marks.splice(at, to - at, ...shown);
        this.invalidate(at);
        return;
      }
      // The first build appends chunk after chunk: nothing stands behind the place, and nothing is copied.
      const marksBelow = marks.splice(at).slice(to - at);
      const stepsBelow = steps.splice(at).slice(to - at);
      for (const mark of fresh) marks.push(mark);
      for (const step of freshSteps) steps.push(step);
      for (const mark of marksBelow) marks.push(mark);
      for (const step of stepsBelow) steps.push(step);
      this.hideInside(at);
      this.invalidate(at);
      return;
    }
    const count = this.marks.length;
    const start = Math.max(1, Math.min(startLine, count + 1)) - 1;
    const end = Math.max(start, Math.min(endLineOld, count));
    const removed = end - start;

    if (removed === newLines.length) {
      for (let i = 0; i < newLines.length; i++) this.marks[start + i] = classify(newLines[i], this.cp, this.spec, this.macros);
      this.invalidate(start);
      return;
    }

    const fresh: (LineMark | null)[] = new Array<LineMark | null>(newLines.length);
    for (let i = 0; i < newLines.length; i++) fresh[i] = classify(newLines[i], this.cp, this.spec, this.macros);
    if (fresh.length <= MAX_SPREAD) {
      this.marks.splice(start, removed, ...fresh);
    } else {
      // `splice(..., ...fresh)` passes one argument per line, and a 20k-line chunk or a
      // pasted program would be an argument list the engine may refuse. Rebuilding the
      // tail is linear either way, and it is free while the build appends at the end.
      const tail = this.marks.slice(start + removed);
      this.marks.length = start;
      for (const mark of fresh) this.marks.push(mark);
      for (const mark of tail) this.marks.push(mark);
    }
    this.invalidate(start);
  }

  /** Whether the line at index `at` begins inside a comment over several lines or a data entry. */
  private openAbove(at: number): boolean {
    const steps = this.own?.steps ?? [];
    for (let i = at - 1; i >= 0; i--) {
      const step = steps[i];
      if (step !== null) return opensStretch(step);
    }
    return false;
  }

  /**
   * What the map keeps of a line inside: nothing of a comment; of a data entry its comment and section
   * lines. Its words are values, and a comment behind one of them describes that value, no tool below.
   */
  private insideMark(mark: LineMark | null): LineMark | null {
    if (this.data === null || mark === null) return null;
    return mark.kind === 'comment' || mark.kind === 'section' ? { ...mark, isTool: false, tool: null, unread: null, perhaps: null, next: null, unload: false } : null;
  }

  /** `marks` from `own`, the lines inside a comment or a data entry hidden; the marks above `from` stand. */
  private hideInside(from: number): void {
    if (this.own === null) return;
    const { marks, steps } = this.own;
    let open = this.openAbove(from);
    const shown = this.marks;
    shown.length = from;
    for (let i = from; i < marks.length; i++) {
      const step = steps[i];
      // The two statements of a comment say nothing themselves: `#COMMENT END` describes no tool below it.
      // The block that opens a data entry is a block of the program, and so is a program start that leaves one.
      const inside = this.data === null ? open || step !== null : open && step !== 'leave' && step !== 'restart';
      shown.push(inside ? this.insideMark(marks[i]) : marks[i]);
      if (step !== null) open = opensStretch(step);
    }
  }

  /** The two-level tree, in line order. */
  items(): OutlineItem[] {
    if (this.tree === null) this.aggregate();
    return this.tree ?? [];
  }

  /** The lines that change the tool, ascending; what F7 and Shift+F7 step through. */
  toolLines(): number[] {
    if (this.tools === null) this.aggregate();
    return this.tools ?? [];
  }

  /** The innermost item that covers `line`, or null. */
  itemAt(line: number): OutlineItem | null {
    let best: OutlineItem | null = null;
    let bestSpan = Number.POSITIVE_INFINITY;
    const consider = (item: OutlineItem): void => {
      const end = item.endLine ?? item.line;
      if (line < item.line || line > end) return;
      const span = end - item.line;
      if (span <= bestSpan) {
        best = item;
        bestSpan = span;
      }
    };
    for (const item of this.items()) {
      consider(item);
      if (item.children) for (const child of item.children) consider(child);
    }
    return best;
  }

  /**
   * Drops the finished aggregation, and the unfinished one too unless the change cannot have
   * reached it: `start` is the first changed mark (0-based). The walk has read the marks
   * before `agg.at`, and a tool call among them looked up to `LOOK_BELOW` marks further down
   * for its description, so a change from `agg.at + LOOK_BELOW` on is below everything the
   * walk has seen and it carries on (T136: typing during the last stage of the first build
   * does not send it back to the first line).
   */
  private invalidate(start: number): void {
    this.tree = null;
    this.tools = null;
    // A `G290` further down can say that lines the walk has read are not to be read.
    if (this.agg !== null && (this.unread !== undefined || start < this.agg.at + LOOK_BELOW)) this.agg = null;
  }

  /**
   * Walks `count` lines in `step` direction for a comment that describes this tool.
   *
   * It stops at a program header, whose comment is the program's title, and at another
   * tool change, which owns the comments around it. Without those two stops the scan
   * happily labels a tool with the program name or with the next tool's description.
   */
  private scanFor(line: number, step: 1 | -1, count: number, number: string | null): string | null {
    for (let i = 1; i <= count; i++) {
      const n = line + step * i;
      if (n < 1 || n > this.marks.length) return null;
      if (this.agg?.unread.some(({ first, last }) => first <= n && n <= last)) return null;
      const mark = this.marks[n - 1];
      if (mark === null) continue;
      if (mark.kind === 'program' || mark.isTool) return null;
      if (mark.description === null) continue;
      const found = ownDescription(mark.description, number);
      if (found !== null) return found;
    }
    return null;
  }

  /**
   * The description of the tool call on `line`, following `toolList.description`.
   *
   * `fromList` is the header tool list collected so far. `syntax-fanuc` §5.3 gives it to
   * tools that have no comment of their own, so it is the last source, not the first.
   */
  private describeTool(line: number, tool: string | null, fromList: Map<string, string>): string | null {
    const mode = this.spec.description;
    const number = tool === null ? null : toolNumberOf(tool, this.spec);

    if (mode === 'trailing' || mode === 'auto') {
      const own = this.marks[line - 1]?.description ?? null;
      const found = own === null ? null : ownDescription(own, number);
      if (found !== null) return found;
    }
    if (mode === 'auto' || mode === 'above') {
      const found = this.scanFor(line, -1, LOOK_ABOVE, number);
      if (found !== null) return found;
    }
    if (mode === 'auto' || mode === 'below') {
      const found = this.scanFor(line, 1, LOOK_BELOW, number);
      if (found !== null) return found;
    }
    return number === null ? null : fromList.get(number) ?? null;
  }

  /**
   * Walks the marks and builds the tree. Everything that needs more than one line happens
   * here, so `classify` can stay a pure per-line function. One walk: `aggregateSome` stops
   * after a few marks and carries on later (T136), and this is the same walk without the
   * stops, so a tree built in steps is the tree built at once.
   */
  private aggregate(): void {
    const walk = this.agg ?? newAggregation(this.unread?.());
    this.agg = walk;
    this.walk(walk, Number.POSITIVE_INFINITY, Number.POSITIVE_INFINITY);
  }

  /**
   * Advances the aggregation by at most `maxLines` lines or `maxMarks` marks that say
   * something, whichever comes first, and answers true when the tree is there. The first
   * build of a large program calls this in slices (`outlineService.ts`) instead of
   * aggregating its 300,000 lines in the slice that read the last one: with 30,000 rows that
   * was a stall of 100 to 200 ms on its own. A change that reaches what the walk has already
   * read starts it again (`invalidate`); one below it does not.
   */
  aggregateSome(maxLines: number, maxMarks: number): boolean {
    if (this.tree !== null) return true;
    const walk = this.agg ?? newAggregation(this.unread?.());
    this.agg = walk;
    this.walk(walk, maxLines, maxMarks);
    return this.tree !== null;
  }

  /** True while an aggregation has been started and not finished. */
  get aggregating(): boolean {
    return this.agg !== null;
  }

  /**
   * The aggregation's loop, from `walk.at`. It stops at the end of the marks (and then
   * closes the open segments and publishes the tree), after `maxLines` lines, or in front
   * of the mark that would be the `maxMarks + 1`-th that says something.
   */
  private walk(walk: Aggregation, maxLines: number, maxMarks: number): void {
    const marks = this.marks;
    const spec = this.spec;
    const items = walk.items;
    const tools = walk.tools;
    const fromList = walk.fromList;
    let segment = walk.segment;
    let program = walk.program;
    let section = walk.section;
    let lastTool = walk.lastTool;
    let lastUnread = walk.lastUnread;
    let lastUnload = walk.lastUnload;
    const calls = walk.calls;

    const closeSection = (before: number): void => {
      if (section !== null) section.endLine = before - 1;
      section = null;
    };
    const closeSegment = (before: number): void => {
      closeSection(before);
      if (segment !== null) segment.endLine = before - 1;
      segment = null;
    };

    const end = Math.min(marks.length, walk.at + maxLines);
    let said = 0;
    let i = walk.at;
    for (; i < end; i++) {
      const skip = walk.unread[walk.passed];
      if (skip !== undefined && skip.first === i + 1) {
        closeSegment(skip.first);
        items.push({ kind: 'section', line: skip.first, endLine: skip.last, text: skip.text });
        lastTool = lastUnread = null;
        lastUnload = false;
        walk.passed++;
        i = skip.last - 1;
        continue;
      }
      const mark = marks[i];
      if (mark === null) continue;
      if (said >= maxMarks) break;
      said++;
      const line = i + 1;

      // Between `G66.1` and `G67` every word is an argument too, so no line there names a tool.
      if (mark.kind === 'program') calls.length = 0;
      let argument = calls.includes('opens');
      for (const what of mark.macro ?? []) {
        if (what === 'ends') {
          calls.pop();
          argument = calls.includes('opens');
        } else if (what !== 'call') calls.push(what);
      }
      if (argument && mark.kind === null) continue;

      // The tool in the spindle before this line, for `isSpeedOnlyCall` — a Klartext
      // `TOOL CALL` that repeats it without an axis is a speed change, not a new call.
      const previousTool = lastTool;
      const previousUnread = lastUnread;
      const previousUnload = lastUnload;
      // `G180 T0202` with tool 2 in use: the same tool, whatever the word is.
      if (mark.perhaps !== null && previousTool !== null && sameTool(mark.perhaps, previousTool, spec)) continue;
      if (!argument && (mark.tool !== null || mark.unread !== null)) {
        lastTool = mark.tool;
        lastUnread = mark.unread;
        lastUnload = mark.unload;
      }

      // The tool this change loads when its line names none, before the one it selects for the
      // next change (`toolCall.next`: Brother `G100 T1 L2`).
      const loaded = lastTool;
      const loadedUnread = lastUnread;
      const loadedUnload = lastUnload;
      if (!argument && mark.next !== null) {
        const read = mark.next.station !== '';
        lastTool = read ? mark.next.station : null;
        lastUnread = read ? null : mark.next.written;
        lastUnload = namesNoTool(mark.next.station);
      }

      // A comment line of the header tool list (`(T5  D12 FLAT END MILL)`). The first
      // one per number wins, and it is registered before the tool change that uses it,
      // because a post prints the list above the program.
      if (mark.kind === 'comment' || mark.kind === 'section') {
        const listed = toolListEntry(mark.description);
        if (listed !== null && !fromList.has(listed.number)) fromList.set(listed.number, listed.text);
      }

      // `T0` preselected, then `M6` alone: the tool change loads the pending `T0`, so it
      // unloads the spindle and is no tool change, as `M6 T0` on one line is not.
      // D3-4c `last-before`: the change loads the `T` written before its line, whatever the
      // line writes itself (that one is the next tool).
      const named = mark.tool !== null || mark.unread !== null;
      const unloads = spec.toolFromBefore ? previousTool !== null && previousUnload : !named && spec.toolFromLast && loadedUnload;
      if (mark.isTool && !argument && !unloads && !isSpeedOnlyCall(mark, previousTool, spec)) {
        closeSegment(line);
        const tool = spec.toolFromBefore ? previousTool : named ? mark.tool : spec.toolFromLast ? loaded : null;
        // A tool whose number is a variable: the row shows the word, and names no tool.
        const unread = spec.toolFromBefore ? previousUnread : named ? mark.unread : spec.toolFromLast ? loadedUnread : null;
        const label = tool === null ? (unread ?? '') : toolLabel(tool, spec);
        const description = this.describeTool(line, tool, fromList);
        const text = [label, description].filter((part) => part !== null && part !== '').join(LABEL_SEPARATOR);
        const item: OutlineItem = { kind: 'tool', line, text: text !== '' ? text : mark.text };
        if (tool !== null) item.tool = tool;
        items.push(item);
        tools.push(line);
        segment = item;
        continue;
      }

      if (mark.kind === null) continue;

      if (mark.kind === 'program') {
        closeSegment(line);
        if (program !== null) program.endLine = line - 1;
        const item: OutlineItem = { kind: 'program', line, text: mark.text };
        items.push(item);
        program = item;
        continue;
      }

      const item: OutlineItem = { kind: mark.kind, line, text: mark.text };
      if (mark.kind === 'section') {
        closeSection(line);
        section = item;
      }
      // Everything inside an open tool segment is a child of it, not only comments and
      // sections: a `stop` or a `label` between two tool calls sits inside that segment
      // too, and leaving it at the top level would print it after the segment's children,
      // out of line order.
      if (segment !== null) (segment.children ??= []).push(item);
      else items.push(item);
    }

    walk.at = i;
    walk.segment = segment;
    walk.program = program;
    walk.section = section;
    walk.lastTool = lastTool;
    walk.lastUnread = lastUnread;
    walk.lastUnload = lastUnload;
    if (i < marks.length) return;

    const last = marks.length;
    closeSegment(last + 1);
    if (program !== null) program.endLine = last;

    this.tree = items;
    this.tools = tools;
    this.agg = null;
  }
}

/** Where an aggregation stands between two steps (`OutlineIndex.aggregateSome`). */
interface Aggregation {
  /** The first mark (0-based) it has not read. */
  at: number;
  items: OutlineItem[];
  tools: number[];
  /** The open tool segment, so a comment below it becomes its child. */
  segment: OutlineItem | null;
  /** The open program, so its `endLine` can be closed by the next one. */
  program: OutlineItem | null;
  /** The open section, closed by the next section, tool or program. */
  section: OutlineItem | null;
  /** The last `T` word seen, for `toolFrom: 'same-line-or-last'` and `'last-before'`. */
  lastTool: string | null;
  /** That `T` word when its number cannot be read; `lastTool` is then null. */
  lastUnread: string | null;
  /** That `T` word unloads the spindle (`T0`, `LineMark.unload`). */
  lastUnload: boolean;
  /** The modal macro calls in force (`G66`, `G66.1`), the last one written last. */
  calls: MacroLine[];
  /** Tool number → text of the header tool list, filled as the walk passes it. */
  fromList: Map<string, string>;
  /** The lines that are not read, and how many of these parts it has passed. */
  unread: readonly UnreadLines[];
  passed: number;
}

function newAggregation(unread: readonly UnreadLines[] = []): Aggregation {
  return { unread, passed: 0, at: 0, items: [], tools: [], segment: null, program: null, section: null, lastTool: null, lastUnread: null, lastUnload: false, calls: [], fromList: new Map() };
}

/**
 * The parts of a compiled profile the index is built from: the comment, program and tool
 * rules, the tool list settings and the syntax the line mask and the tokenizer read. Two
 * profiles with the same reading give the same index for the same text, whatever else
 * differs (a machine's power-on state, the code database, the name).
 */
const READINGS = new WeakMap<CompiledProfile, string>();

function readingOf(cp: CompiledProfile): string {
  let found = READINGS.get(cp);
  if (found === undefined) {
    const p = cp.profile;
    found = JSON.stringify([cp.flags, cp.keywords, p.syntax, p.toolCall, p.toolList, p.outline, p.addresses?.tool, p.modal?.language, p.program?.start]);
    READINGS.set(cp, found);
  }
  return found;
}

/**
 * True when an index built with `a` is the index `b` would build with the same macro calls (T136): a machine switch that
 * only changes what the modal state starts from, or a reload that made an equal profile,
 * leaves the program map as it is and needs no new first build.
 */
export function sameOutlineReading(a: CompiledProfile, b: CompiledProfile): boolean {
  return a === b || readingOf(a) === readingOf(b);
}
