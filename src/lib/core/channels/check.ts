// The wait-code check, pure (plan §7.17 "The check's algorithm, binding", WP12.2, AD-32).
//
// It compares SEQUENCES, not sets: an id that repeats in both channels is normal (a real
// Siemens two-channel program waits on the same mark three times per channel), so the id set
// of a channel says nothing on its own. Per sync rule and per channel pair:
//
//   step 0  one pass over every mark: a blocking mark outside every section (`''` key) is
//           `outside-channels`; a partner the machine does not declare is `unknown-channel`.
//           Non-blocking marks (`blocking: false`, D60) are never checked. D7.6: a partner that is
//           a WORD the machine does not list (`WAITM(2,WAIT_K1,WAIT_K2)`) is not one of these but
//           `partner-name-not-known`, once per channel, rule and set of names; an id that a mark of
//           either channel may give the other one through such a word is not judged for the pair.
//           The same for a mark whose NUMBER is a variable (`SYNC(R1)`, a rule with `markValues`): two
//           written alike pair; one without a partner is `mark-number-not-known`, once per channel
//           and rule, and the waits of the other channel that it may meet are not judged. Where the
//           other channel has no wait left that it may meet (and no `SETM`), it is `missing`. A `SETM`
//           with a variable (`SETM(_M)`) may answer any wait of the other channel that has no partner.
//   count   (an id-less rule; the Okuma `M100`, `STOPS_AND_ENDS_RULE`) the two channels
//           carry the same number of marks naming each other, else ONE `count-mismatch`.
//   ordered (the Okuma `P` codes) per channel, an id smaller than the previous one is
//           `not-increasing`; the channels are never compared, so a number on one side only
//           is legal (the manual's own P10/P20/P40 against P10/P30/P40).
//   rendezvous (default; Fanuc wait M-codes, Siemens `WAITM`) the k-th mark of an id in A
//           pairs with the k-th of that id in B. An id B lacks entirely gives `missing` on
//           every mark of A that has it; an id both carry in different numbers gives ONE
//           `count-mismatch` (on the first unpaired mark). The order of the paired marks is
//           judged by one longest-increasing-subsequence pass (the LCS of the two id
//           sequences under the ordinal pairing, O(n log n)); at most one `out-of-order` per
//           pair, with the count of the rest. An inversion whose two marks are separated by
//           a line of `o.jumpLines` (a jump target or a backward jump, in either channel)
//           is `order-not-checked` instead — once per pair, with the count of the rest.
//   last    `unmatched`: a blocking rendezvous mark whose partners name no declared channel
//           but its own (an empty set included: R5 `whenAbsent: none`), unless that mark
//           already produced a finding (one defect, one finding).
//
// The M12 review fixes (§7.16 #167):
//   NC-01   a `samePartners` rule (the Fanuc wait M-code) compares the WHOLE partner set of
//           two paired marks, each with its own channel, and whether each was written with
//           the partner word: a difference is `partners-differ` (alarm 0160 cases 3 to 5),
//           once per mark of the earlier declared channel.
//   NC-02   a non-blocking mark of an `answers` rule (the Siemens `SETM`) answers a wait for
//           its id in another channel: that id gives no `missing` and no count finding from
//           the waiting side, and its order is not judged. The answering mark itself is
//           never reported.
//   NC-04   a count difference of an id (or of a `count` rule) with a mark that has a jump
//           line before AND after it in its channel (it sits in a loop or a `GOTO` loop) is
//           the info `count-not-checked`, not `count-mismatch`. `missing` stays.
//   NC-12   the partner tokens a mark names that the machine does not declare are ONE
//           `unknown-channel` per mark, listing them all.
//
// v1.2.0 (T044, the P4e NC-3 follow-up, owner yes 2026-10-17): a rule whose partners are a
// `P` word (`partners.kind: 'word'`, the rule the machine page builds) asks for the same
// partners by default (`asksSamePartners`), as the built-in Fanuc presets do: a `P`-less
// wait meeting one with `P`, or two `P` words naming different channels, is `partners-differ`.
// The rule says `samePartners: false` to turn it off. The channel view's key (`waitKey`) must
// read the same answer, so the view and the check never disagree.
//
// The manual check (2026-10-25, decisions D2-2, D2-4, D2-5):
//   D2-2    a `samePartners` rule compares the partner sets AS WRITTEN: the own channel is no
//           longer added before comparing, and a mark whose partner word names other channels
//           but not its own is `own-channel-not-named` (it is not compared again with its pair).
//   D2-4    a rule's `withCodes` (the Okuma spindle commands): one standing at a mark of the rule
//           that a partner channel lacks is `missing` (one in a block without a mark is not
//           judged: the manual's own example writes it in the block after the `P` code). An
//           `ordered` rule's `sharesWaitsWith` (`M100` beside the `P` codes): walking both
//           channels' waits, a mark of one meeting a mark of the other is the warning
//           `meets-other-rule`, once per pair; not judged when either channel has a jump line or
//           when the two carry a different number of the `count` marks.
//   D2-5    the warnings `shares-block` (a `samePartners` wait whose block holds other words)
//           and `mark-out-of-range` (a plain-number mark outside the rule's `markValues`).
//
// P4.32 (plan section 6.8.7, rules F1 to F5): with `o.flow` for a channel, the check compares the
// marks in the order the channel EXECUTES them (`executedSequence`, flow.ts): a mark a followed
// forward jump skips does not run, a mark in a counted loop runs once per pass, and the channel's
// `opaque` lines take the place of its jump lines (a pair spanned by one stays "not judged", a mark
// with one before and after it is not counted). The findings still name the written lines; a mark
// that runs several times gives a finding of a kind once. Without `o.flow` for a channel nothing
// changes. The `ordered` rule leaves the step from one pass of a loop into the next not judged
// (`order-not-checked`, the loop's end is a backward jump), and the meeting walk (D2-4 a) is not
// judged in a channel with a loop.
//
// 5c-11: with `o.ends`, a channel whose program starts again (`M99`) while one it waits for has ended
// (`M02`, `M30`) is the warning `repeats-alone`, once per pair: from the second pass on nothing
// answers its waits. Every channel repeating, or every one ending, changes no pair and is silent.
//
// 5c-12: two waits that meet and stand on lines with a different block skip (`/` on one side only, or
// `/2` against `/3`) are the warning `skipped-on-one-side`, once per meeting (one row for three
// channels too). A skipped block is ignored whole (Fanuc 30i-B operator's manual, p. 327; OSP-P300
// lathe LG33-019-R22, p. 26; 840D sl basic functions, p. 1863), so the wait in it does not exist for
// that channel. The pairs are the ones judged as ever; none is made for a number the two carry a
// different number of times, for a mark in a loop or on an opaque line, for one a `SETM` answers,
// and for the stops and ends.
//
// 5d-49: a wait of a rule with `answeredBy` (the Fagor `#WAIT`) meets no wait. Per wait and per channel
// it names: a mark of the answering rule with its id there, or `missing`. Nothing else is judged (a mark
// stands until it is cleared, one may answer several waits): no count, no order, no partner lists, no
// `repeats-alone`, no block skip. The marks of a rule that is named so answer no other rule's waits: the
// Fagor `#MEET` has marks of its own. A number that is a variable on either side is
// `mark-number-not-known`, as above.
//
// Two ids are the same when their text is the same or, when both are digits after the same
// letters, when the values are (`M0101` = `M101`, `0101` = `101`). Findings quote the ids as
// written. A pair is only compared when both channels are keys of `perChannel`: a channel the
// caller could not read (its file is not open) is left out, never reported as missing.

import { answerGroupOf, asksSamePartners, markNumberNotKnown, markPrefixOf, NUMBER_LITERAL, partnerNameNotKnown, shortLabel } from './marks';
import { executedSequence, type FlowSequence } from './flow';
import type { ProgramEnd } from './programEnd';
import { budgetClock } from './resolve';
import {
  CHANNEL_CAPS,
  STOPS_AND_ENDS_RULE,
  type ChannelBudget,
  type ChannelFlow,
  type ChannelParams,
  type SyncFinding,
  type SyncFindingKind,
  type SyncHit,
  type SyncRule,
  type SyncSemantics,
} from './types';

export { asksSamePartners };

export interface CheckSyncOptions extends ChannelBudget {
  /** Per channel, the lines the written order may not be carried across: a label that is a
   *  jump TARGET and the line of a BACKWARD jump (WP12.5 computes them). A label merely
   *  written on a line is not one, and a jump line equal to a mark's own line separates
   *  nothing (the bounds are exclusive). */
  jumpLines?: Readonly<Record<string, number[]>>;
  /**
   * Phase 4 (P4.32): per channel, the jumps and counted loops the check follows instead of giving
   * up (plan section 6.8.7, rules F1 to F5; `computeFlow`). A channel with an entry is read in its
   * executed order, and its `jumpLines` are not read (the flow's `opaque` lines replace them). A
   * channel without one is read by `jumpLines`, as before.
   */
  flow?: Readonly<Record<string, ChannelFlow>>;
  /**
   * 5c-11: per channel, how its program ends (`programEnd`). Where one starts again with `M99` and a
   * channel it waits for ends with `M02` or `M30`, the check says so (`repeats-alone`).
   */
  ends?: Readonly<Record<string, ProgramEnd | null>>;
  /** Per channel, the `Located.document` its findings carry (F58); absent = no `document`. */
  documents?: Readonly<Record<string, string>>;
}

export interface CheckSyncResult {
  /** Sorted by channel (declared order, `''` first), then line. */
  findings: SyncFinding[];
  /** The deadline (`o.deadline`, the caller's `CHANNEL_CAPS.checkMs`) passed: the findings are
   *  those found so far, and the report must say it was truncated. */
  truncated: boolean;
}

/** One mark as the check sees it. */
const NO_ITEMS: readonly number[] = [];

interface Item {
  hit: SyncHit;
  channel: string;
  /** Where the mark runs (P4.32): its line, or its position in the executed sequence (flow.ts). */
  pos: number;
  /** Comparison key of the id. */
  key: string;
  /** Declared partners other than the own channel, one bit per declared index (≤ 32 channels). */
  names: number;
  flagged: boolean;
  /** It names a token the machine does not declare (`unknown-channel` was reported). */
  unknown: boolean;
  /** D7.6: it names a word whose channel is not known (`partner-name-not-known`). */
  unread: boolean;
  /** D2-2: its partners name its own channel (or it was written without the partner word). */
  self: boolean;
  /** D2-2: `own-channel-not-named` was reported for it; it takes no part in the pairing. */
  ownMiss?: boolean;
}

interface RuleInfo {
  /** The rule itself; null for `STOPS_AND_ENDS_RULE`. */
  rule: SyncRule | null;
  id: string;
  label: string;
  semantics: SyncSemantics;
  answers: boolean;
  /** 5d-49: `SyncRule.answeredBy`. */
  answeredBy: string | null;
  /** 5d-49: the waits its marks answer ([`answerGroupOf`]). */
  group: string;
  samePartners: boolean;
  /** M13 review NC-10: a `prefix` rule's prefix (`M1`), `''` otherwise. Its marks are keyed by
   *  the digits; the messages show `prefix + mark` (`M130`, [`markText`]). */
  prefix: string;
  /** D2-5: `SyncRule.markValues` when it is well formed. */
  markValues: { min: number; max: number } | null;
  /** D2-4 (c): the rule has `withCodes`. */
  withCodes: boolean;
  /** D2-4 (a): `SyncRule.sharesWaitsWith`. */
  sharesWaitsWith: string | null;
  /** D2-4 (a): how an id-less mark of this rule is named in a sentence: a `codes` rule's list
   *  (`M100`), else its label. */
  shown: string;
}

const KIND_ORDER: readonly SyncFindingKind[] = [
  'outside-channels',
  'unknown-channel',
  'partner-name-not-known',
  'mark-number-not-known',
  'missing',
  'count-mismatch',
  'count-not-checked',
  'partners-differ',
  'out-of-order',
  'order-not-checked',
  'not-increasing',
  'unmatched',
  'own-channel-not-named',
  'meets-other-rule',
  'shares-block',
  'mark-out-of-range',
  'repeats-alone',
  'skipped-on-one-side',
];

/** `M0101` → `M\u0000101`, `P-010` → `P-\u000010` (the Okuma negative `P`, D2-1); anything
 *  that is not letters (and a minus) + digits stays as written. */
export function markKey(mark: string): string {
  const m = /^([A-Za-z]*-?)(\d+)$/.exec(mark);
  if (!m) return mark;
  const digits = m[2].replace(/^0+(?=\d)/, '');
  return `${m[1]}\u0000${digits}`;
}

/** The numeric value of an id for `ordered`, with its letters; null when it has none. */
function orderValue(mark: string): { letters: string; value: number } | null {
  const m = /^([A-Za-z]*)(\d+)$/.exec(mark);
  if (!m) return null;
  return { letters: m[1].toUpperCase(), value: Number(m[2]) };
}

/** Any of the sorted `lines` strictly between `a` and `b`. */
function between(lines: readonly number[] | undefined, a: number, b: number): boolean {
  if (!lines || lines.length === 0) return false;
  const lo = Math.min(a, b);
  const hi = Math.max(a, b);
  let left = 0;
  let right = lines.length;
  while (left < right) {
    const mid = (left + right) >> 1;
    if (lines[mid] <= lo) left = mid + 1;
    else right = mid;
  }
  return left < lines.length && lines[left] < hi;
}

/** Indexes of one longest strictly increasing subsequence of `values` (deterministic). */
function lisIndexes(values: readonly number[]): Set<number> {
  const tails: number[] = []; // indexes into values
  const prev = new Int32Array(values.length).fill(-1);
  for (let i = 0; i < values.length; i++) {
    let lo = 0;
    let hi = tails.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (values[tails[mid]] < values[i]) lo = mid + 1;
      else hi = mid;
    }
    if (lo > 0) prev[i] = tails[lo - 1];
    tails[lo] = i;
  }
  const kept = new Set<number>();
  for (let i = tails.length > 0 ? tails[tails.length - 1] : -1; i >= 0; i = prev[i]) kept.add(i);
  return kept;
}

class Deadline extends Error {}

/** `checkSyncMarks` with the truncation flag (§7.17 budget). */
export function checkSyncMarksReport(
  // The key '' holds the hits no section owned (`outside-channels`).
  perChannel: Readonly<Record<string, SyncHit[]>>,
  p: ChannelParams,
  o: CheckSyncOptions = {},
): CheckSyncResult {
  // §7.17 caps a machine at 32 channels; the partner sets are 32-bit masks over them.
  const list = (Array.isArray(p.list) ? p.list : []).slice(0, CHANNEL_CAPS.channels);
  const rank = new Map<string, number>();
  const nameOf = new Map<string, string>();
  list.forEach((c, i) => {
    if (!rank.has(c.id)) rank.set(c.id, i);
    nameOf.set(c.id, c.name);
  });
  const display = (id: string): string => nameOf.get(id) ?? id;
  const bit = (id: string): number => 1 << rank.get(id)!;

  const rules = new Map<string, RuleInfo>();
  const written = Array.isArray(p.syncMarks) ? p.syncMarks : [];
  for (const r of written) {
    if (r && typeof r.id === 'string' && !rules.has(r.id)) {
      rules.set(r.id, {
        rule: r,
        id: r.id,
        label: typeof r.label === 'string' ? r.label : r.id,
        semantics: r.semantics ?? 'rendezvous',
        answers: r.answers === true,
        answeredBy: typeof r.answeredBy === 'string' ? r.answeredBy : null,
        group: answerGroupOf(r, written),
        samePartners: asksSamePartners(r),
        prefix: markPrefixOf(r),
        markValues:
          r.markValues && Number.isFinite(r.markValues.min) && Number.isFinite(r.markValues.max) ? { min: r.markValues.min, max: r.markValues.max } : null,
        withCodes: typeof r.withCodes === 'string' && r.withCodes.trim() !== '',
        sharesWaitsWith: typeof r.sharesWaitsWith === 'string' ? r.sharesWaitsWith : null,
        shown: r.match?.kind === 'codes' && typeof r.match.codes === 'string' ? r.match.codes.trim() : typeof r.label === 'string' ? r.label : r.id,
      });
    }
  }
  rules.set(STOPS_AND_ENDS_RULE, {
    rule: null,
    id: STOPS_AND_ENDS_RULE,
    label: STOPS_AND_ENDS_RULE,
    semantics: 'count',
    answers: false,
    answeredBy: null,
    group: '',
    samePartners: false,
    prefix: '',
    markValues: null,
    withCodes: false,
    sharesWaitsWith: null,
    shown: STOPS_AND_ENDS_RULE,
  });

  const jumps = new Map<string, number[]>();
  for (const [ch, lines] of Object.entries(o.jumpLines ?? {})) {
    jumps.set(
      ch,
      [...new Set(lines.filter((n) => Number.isFinite(n)))].sort((a, b) => a - b),
    );
  }
  // P4.32: the channels read in their executed order; their opaque positions replace the jump lines.
  const sequences = new Map<string, FlowSequence>();
  for (const [ch, flow] of Object.entries(o.flow ?? {})) {
    if (ch === '' || flow === undefined || flow === null || !Object.prototype.hasOwnProperty.call(perChannel, ch)) continue;
    const seq = executedSequence(perChannel[ch] ?? [], flow);
    sequences.set(ch, seq);
    jumps.set(ch, seq.opaque);
  }
  /** Per channel with a flow: each executed mark's positions. */
  const runsOf = new Map<string, Map<SyncHit, number[]>>();
  /** `channel` + tab + line of the marks that run more than once: their findings are given once. */
  const repeated = new Set<string>();
  for (const [ch, seq] of sequences) {
    const runs = new Map<SyncHit, number[]>();
    for (const step of seq.steps) {
      const list = runs.get(step.hit);
      if (list) {
        list.push(step.pos);
        repeated.add(`${ch}\t${step.hit.line}`);
      } else runs.set(step.hit, [step.pos]);
    }
    runsOf.set(ch, runs);
  }
  /** The `ordered` rule's breaks: the jump lines, and the step into each repeated pass of a loop. */
  const orderBreaks = (ch: string): number[] | undefined => {
    const repeats = sequences.get(ch)?.repeats ?? [];
    return repeats.length === 0 ? jumps.get(ch) : [...(jumps.get(ch) ?? []), ...repeats].sort((a, b) => a - b);
  };

  const findings: SyncFinding[] = [];
  const late = budgetClock(o);
  let ticks = 0;
  const tick = (): void => {
    if ((++ticks & 255) === 0 && late()) throw new Deadline();
  };

  const given = new Set<string>();
  const add = (f: Omit<SyncFinding, 'document'>): void => {
    if (repeated.has(`${f.channel}\t${f.line}`)) {
      const key = [f.kind, f.ruleId, f.channel, f.line, f.other ?? '', f.otherLine ?? '', f.mark].join('\u0001');
      if (given.has(key)) return;
      given.add(key);
    }
    const document = o.documents?.[f.channel];
    findings.push(document === undefined ? f : { ...f, document });
  };

  // The channels compared: the declared ones the caller passed, in declared order.
  const present = list
    .map((c) => c.id)
    .filter((id, i, all) => all.indexOf(id) === i && Object.prototype.hasOwnProperty.call(perChannel, id));
  /** The key of `answered` and `answering`: a channel, and the waits its marks answer (5d-49: `RuleInfo.group`). */
  const answers = (channel: string, group: string): string => `${channel}\t${group}`;
  /** NC-02: per channel, the ids its answering (`answers`, non-blocking) marks set. */
  const answered = new Map<string, Set<string>>();
  /** The same marks as written, per channel: one with a variable (`SETM(_M)`) may answer any id. */
  const answering = new Map<string, SyncHit[]>();
  /** D7.6: per channel and rule, the marks without a partner whose number is not known; `sets`: they are
   *  answering marks (`SETM`), not waits. */
  const variables = new Map<string, { rule: RuleInfo; channel: string; sets: boolean; hits: Set<SyncHit> }>();
  const notKnown = (rule: RuleInfo, channel: string, sets: boolean, hits: Iterable<SyncHit>): void => {
    const at = `${channel}\t${rule.id}\t${sets}`;
    const entry = variables.get(at) ?? { rule, channel, sets, hits: new Set() };
    for (const hit of hits) entry.hits.add(hit);
    if (entry.hits.size > 0) variables.set(at, entry);
  };
  /** 5c-12: per rule, the pairs of marks that meet and do not carry the same block skip. */
  const meetings = new Map<string, [Item, Item][]>();
  /** NC-01: marks already reported as `partners-differ`. */
  const differs = new Set<Item>();

  let truncated = false;
  try {
    // Step 0, and the items per rule and channel.
    const byRule = new Map<string, Map<string, Item[]>>();
    for (const hit of perChannel[''] ?? []) {
      tick();
      // A stop or end outside every section (a shared subprogram's `M99`) waits for no channel.
      if (hit.blocking === false || !rules.has(hit.ruleId) || hit.ruleId === STOPS_AND_ENDS_RULE) continue;
      add({
        kind: 'outside-channels',
        mark: hit.mark,
        ruleId: hit.ruleId,
        channel: '',
        line: hit.line,
        message: {
          key: 'channels.findings.outside',
          params: { mark: markText(hit, rules), line: hit.line },
        },
      });
    }
    for (const channel of present) {
      /** D7.6: per rule and set of names, the first mark that has it and how many there are. */
      const unread = new Map<string, { hit: SyncHit; names: string[]; count: number }>();
      const runs = runsOf.get(channel);
      for (const hit of perChannel[channel] ?? []) {
        tick();
        const rule = rules.get(hit.ruleId);
        if (!rule) continue;
        // P4.32: a mark a followed jump skips does not run (its own findings of step 0 stay).
        const positions = runs === undefined ? [hit.line] : (runs.get(hit) ?? []);
        if (hit.blocking === false) {
          if (positions.length === 0) continue;
          if (rule.answers && rule.semantics === 'rendezvous') {
            const at = answers(channel, rule.group);
            let keys = answered.get(at);
            if (!keys) answered.set(at, (keys = new Set()));
            keys.add(markKey(hit.mark));
            (answering.get(at) ?? answering.set(at, []).get(at)!).push(hit);
          }
          continue;
        }
        let names = 0;
        const unknown: string[] = [];
        const words: string[] = [];
        for (const partner of Array.isArray(hit.partners) ? hit.partners : []) {
          if (rank.has(partner)) {
            if (partner !== channel) names |= bit(partner);
          } else {
            const list = partnerNameNotKnown(rule.rule ?? undefined, partner) ? words : unknown;
            if (!list.includes(partner)) list.push(partner);
          }
        }
        const item: Item = {
          hit,
          channel,
          pos: hit.line,
          key: rule.semantics === 'count' ? '' : markKey(hit.mark),
          names,
          flagged: false,
          unknown: unknown.length > 0,
          unread: words.length > 0,
          self: hit.absent === true || (Array.isArray(hit.partners) && hit.partners.includes(channel)),
        };
        stepZero(rule, item);
        if (words.length > 0) {
          item.flagged = true;
          const key = [rule.id, ...words.map((w) => w.toUpperCase()).sort()].join('\u0001');
          const seen = unread.get(key);
          if (seen) seen.count++;
          else unread.set(key, { hit, names: words, count: 1 });
        }
        if (unknown.length > 0) {
          item.flagged = true;
          add({
            kind: 'unknown-channel',
            mark: hit.mark,
            ruleId: rule.id,
            channel,
            line: hit.line,
            message:
              unknown.length === 1
                ? {
                    key: 'channels.findings.unknownChannel',
                    params: { mark: markText(hit, rules), token: unknown[0], channel: display(channel) },
                  }
                : {
                    key: 'channels.findings.unknownChannels',
                    params: { mark: markText(hit, rules), tokens: unknown.join(', '), channel: display(channel) },
                  },
          });
        }
        let perCh = byRule.get(rule.id);
        if (!perCh) byRule.set(rule.id, (perCh = new Map()));
        let items = perCh.get(channel);
        if (!items) perCh.set(channel, (items = []));
        // One item per run; the copies share the hit and the flags of step 0.
        for (const pos of positions) items.push(pos === item.pos ? item : { ...item, pos });
      }
      for (const { hit, names, count } of unread.values()) {
        add({
          kind: 'partner-name-not-known',
          mark: hit.mark,
          ruleId: hit.ruleId,
          channel,
          line: hit.line,
          message: {
            key: count > 1 ? 'channels.findings.partnerNameMore' : 'channels.findings.partnerName',
            params: { mark: markText(hit, rules), channel: display(channel), names: names.join(', '), ...(count > 1 ? { rest: count - 1 } : {}) },
          },
        });
      }
    }
    for (const items of [...byRule.values()].flatMap((m) => [...m.values()])) items.sort((a, b) => a.pos - b.pos);

    // D2-4 (c): a `withCodes` code at a mark a partner lacks.
    for (const [ruleId, perCh] of byRule) {
      const rule = rules.get(ruleId)!;
      if (rule.withCodes && rule.semantics === 'ordered') checkWithCodes(rule, perCh);
    }
    // D2-4 (a): an `ordered` rule's marks against the `count` rule it shares its wait points with.
    for (const [ruleId, perCh] of byRule) {
      const rule = rules.get(ruleId)!;
      const other = rule.sharesWaitsWith === null ? undefined : rules.get(rule.sharesWaitsWith);
      if (rule.semantics !== 'ordered' || other === undefined || other.semantics !== 'count') continue;
      const counted = byRule.get(other.id);
      for (let i = 0; i < present.length; i++) {
        for (let j = i + 1; j < present.length; j++) checkMeeting(other, present[i], present[j], perCh, counted);
      }
    }

    for (const [ruleId, perCh] of [...byRule.entries()].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) {
      const rule = rules.get(ruleId)!;
      if (rule.semantics === 'ordered') {
        for (const channel of present) checkOrdered(rule, channel, perCh.get(channel) ?? []);
        for (let i = 0; i < present.length; i++) {
          for (let j = i + 1; j < present.length; j++) meetInOrder(rule, present[i], present[j], perCh);
        }
        continue;
      }
      if (rule.answeredBy !== null) checkAnswered(rule, rule.answeredBy, perCh);
      // 5d-49: such waits meet no wait, so their channels are not paired.
      for (let i = 0; rule.answeredBy === null && i < present.length; i++) {
        for (let j = i + 1; j < present.length; j++) {
          const a = present[i];
          const b = present[j];
          const bitA = bit(a);
          const bitB = bit(b);
          const la = (perCh.get(a) ?? []).filter((it) => (it.names & bitB) !== 0);
          const lb = (perCh.get(b) ?? []).filter((it) => (it.names & bitA) !== 0);
          if (la.length === 0 && lb.length === 0) continue;
          tick();
          if (rule.semantics === 'count') checkCount(rule, a, b, la, lb);
          else checkRendezvous(rule, a, b, la, lb, notSure(perCh.get(a), bitB), notSure(perCh.get(b), bitA));
        }
      }
      for (const { rule: of, channel, sets, hits } of variables.values()) {
        if (of !== rule) continue;
        const sorted = [...hits].sort((x, y) => x.line - y.line);
        const hit = sorted[0];
        const key = `channels.findings.${rule.answeredBy === null ? (sets ? 'setNumber' : 'markNumber') : sets ? 'answerNumber' : 'waitNumber'}`;
        add({
          kind: 'mark-number-not-known',
          mark: hit.mark,
          ruleId: hit.ruleId,
          channel,
          line: hit.line,
          message: {
            key: sorted.length > 1 ? `${key}More` : key,
            params: {
              mark: markText(hit, rules),
              channel: display(channel),
              ...(rule.answeredBy === null ? {} : { answer: answerName(rule.answeredBy) }),
              ...(sorted.length > 1 ? { rest: sorted.length - 1 } : {}),
            },
          },
        });
      }
      if (rule.semantics === 'rendezvous') {
        for (const channel of present) {
          for (const it of perCh.get(channel) ?? []) {
            tick();
            if (it.flagged || it.names !== 0) continue;
            add({
              kind: 'unmatched',
              mark: it.hit.mark,
              ruleId,
              channel,
              line: it.hit.line,
              message: {
                key: 'channels.findings.unmatched',
                params: { mark: markText(it.hit, rules), channel: display(channel) },
              },
            });
          }
        }
      }
    }
    for (const [ruleId, pairs] of meetings) checkSkips(rules.get(ruleId)!, pairs);
    checkEnds(byRule);
  } catch (e) {
    if (!(e instanceof Deadline)) throw e;
    truncated = true;
  }

  const chRank = (id: string | undefined): number => (id === undefined ? -2 : id === '' ? -1 : (rank.get(id) ?? list.length));
  findings.sort(
    (x, y) =>
      chRank(x.channel) - chRank(y.channel) ||
      (x.channel < y.channel ? -1 : x.channel > y.channel ? 1 : 0) ||
      x.line - y.line ||
      KIND_ORDER.indexOf(x.kind) - KIND_ORDER.indexOf(y.kind) ||
      (x.ruleId < y.ruleId ? -1 : x.ruleId > y.ruleId ? 1 : 0) ||
      chRank(x.other) - chRank(y.other) ||
      (x.otherLine ?? 0) - (y.otherLine ?? 0) ||
      (x.mark < y.mark ? -1 : x.mark > y.mark ? 1 : 0) ||
      String(x.message.params?.token ?? x.message.params?.tokens ?? '').localeCompare(String(y.message.params?.token ?? y.message.params?.tokens ?? '')),
  );
  return { findings, truncated };

  // --- the per-semantics steps (closures over `add`, `display`, `jumps`, `tick`) ---------

  /** 5c-12: `xs[k]` and `ys[k]` meet. Nothing is noted where the two lists differ in length. */
  function meet(rule: RuleInfo, xs: readonly Item[], ys: readonly Item[]): void {
    if (xs.length !== ys.length || rule.id === STOPS_AND_ENDS_RULE) return;
    const unsure = (it: Item): boolean => looped(it) || jumps.get(it.channel)?.includes(it.pos) === true;
    for (let k = 0; k < xs.length; k++) {
      const [x, y] = [xs[k], ys[k]];
      if ((x.hit.skip === undefined && y.hit.skip === undefined) || differs.has(x) || unsure(x) || unsure(y)) continue;
      (meetings.get(rule.id) ?? meetings.set(rule.id, []).get(rule.id)!).push([x, y]);
    }
  }

  /** 5c-12: the marks of an `ordered` rule that carry the same number on both sides start together. */
  function meetInOrder(rule: RuleInfo, a: string, b: string, perCh: Map<string, Item[]>): void {
    const byKey = (from: string, to: string): Map<string, Item[]> => {
      const out = new Map<string, Item[]>();
      for (const it of perCh.get(from) ?? []) if ((it.names & bit(to)) !== 0) (out.get(it.key) ?? out.set(it.key, []).get(it.key)!).push(it);
      return out;
    };
    const other = byKey(b, a);
    for (const [key, items] of byKey(a, b)) meet(rule, items, other.get(key) ?? []);
  }

  /** 5c-12: one row per meeting: the marks that meet, over all channels, and which of them have a `/`. */
  function checkSkips(rule: RuleInfo, pairs: readonly [Item, Item][]): void {
    const groups = new Map<Item, Set<Item>>();
    for (const [x, y] of pairs) {
      tick();
      const joined = new Set([...(groups.get(x) ?? [x]), ...(groups.get(y) ?? [y])]);
      for (const it of joined) groups.set(it, joined);
    }
    const levels = (it: Item): string => (it.hit.skip ?? []).map((level) => (level === '/' ? '/' : `/${level}`)).join(' ');
    const seen = new Set<string>();
    for (const group of new Set(groups.values())) {
      const items = [...group].sort((x, y) => rank.get(x.channel)! - rank.get(y.channel)! || x.pos - y.pos);
      const first = items.find((it) => it.hit.skip !== undefined)!;
      const without = items.filter((it) => it.hit.skip === undefined);
      const others = without.length > 0 ? without : items.filter((it) => levels(it) !== levels(first));
      if (others.length === 0) continue;
      const at = [first, ...others].map((it) => `${it.channel}:${it.hit.line}`).join(' ');
      if (seen.has(at)) continue; // the next pass of a counted loop
      seen.add(at);
      const two = without.length === 0;
      const kind = two ? 'Levels' : rule.semantics === 'ordered' ? 'Order' : rule.semantics === 'count' ? 'Count' : rule.samePartners ? 'Alarm' : 'Wait';
      add({
        kind: 'skipped-on-one-side',
        mark: first.hit.mark,
        ruleId: rule.id,
        channel: first.channel,
        other: others[0].channel,
        line: first.hit.line,
        otherLine: others[0].hit.line,
        severity: 'warning',
        message: {
          key: `channels.findings.skipped${kind}`,
          params: {
            mark: first.hit.mark !== '' ? markText(first.hit, rules) : rule.shown,
            channel: display(first.channel),
            line: first.hit.line,
            others: others.map((it) => display(it.channel)).join(', '),
            otherLines: others.map((it) => it.hit.line).join(', '),
            ...(two ? { level: levels(first), otherLevel: [...new Set(others.map(levels))].join(', ') } : {}),
          },
        },
      });
    }
  }

  /**
   * 5c-11: a channel that starts again with `M99` (Fanuc 30i-B operator's manual, p. 331) against one
   * that ends. Only for two channels that wait for each other: without a wait nothing hangs. The
   * `ordered` numbers and the stops and ends say nothing here, nor does a wait that another rule
   * answers (5d-49: its mark may still stand).
   */
  function checkEnds(byRule: ReadonlyMap<string, Map<string, Item[]>>): void {
    const firstWait = (channel: string, other: string): Item | undefined => {
      const waits = [...byRule].flatMap(([id, perCh]) =>
        id === STOPS_AND_ENDS_RULE || rules.get(id)!.semantics === 'ordered' || rules.get(id)!.answeredBy !== null ? [] : (perCh.get(channel) ?? []).filter((it) => (it.names & bit(other)) !== 0),
      );
      return waits.reduce<Item | undefined>((a, b) => (a === undefined || b.pos < a.pos ? b : a), undefined);
    };
    for (const channel of present) {
      const again = o.ends?.[channel];
      if (!again || again.how === 'ends') continue;
      for (const other of present) {
        const end = o.ends?.[other];
        if (!end || end.how !== 'ends') continue;
        const wait = firstWait(channel, other);
        if (wait === undefined || firstWait(other, channel) === undefined) continue;
        add({
          kind: 'repeats-alone',
          mark: wait.hit.mark,
          ruleId: wait.hit.ruleId,
          channel,
          other,
          line: again.line,
          otherLine: end.line,
          severity: 'warning',
          message: {
            key: again.how === 'again' ? 'channels.findings.repeatsAlone' : 'channels.findings.repeatsAloneSkip',
            params: { channel: display(channel), code: again.code, line: again.line, other: display(other), otherCode: end.code, otherLine: end.line, mark: markText(wait.hit, rules) },
          },
        });
      }
    }
  }

  /** D7.6: the ids of the marks of `items` that name a word whose channel is not known and do not
   *  name the channel of `other` otherwise: they may or may not wait for it. */
  function notSure(items: readonly Item[] | undefined, other: number): Set<string> {
    const into = new Set<string>();
    for (const it of items ?? []) if (it.unread && (it.names & other) === 0) into.add(it.key);
    return into;
  }

  /** 5d-49: how a sentence names the rule `id` that answers a wait (`#SIGNAL`). */
  function answerName(id: string): string {
    return shortLabel(rules.get(id)?.rule ?? { id, label: '' });
  }

  /** 5d-49: every wait of `rule` against the marks of the rule that answers it, in each channel it names. */
  function checkAnswered(rule: RuleInfo, by: string, perCh: Map<string, Item[]>): void {
    const variable = (hit: SyncHit): boolean => markNumberNotKnown(rule.rule ?? undefined, hit.mark);
    const variablesOf = new Map(present.map((channel) => [channel, (answering.get(answers(channel, by)) ?? []).filter(variable)]));
    for (const channel of present) {
      for (const it of perCh.get(channel) ?? []) {
        for (const other of present) {
          if (other === channel || (it.names & bit(other)) === 0) continue;
          tick();
          const at = answers(other, by);
          if (answered.get(at)?.has(it.key) === true) continue;
          it.flagged = true;
          // D7.6: a variable may be any number the other side has.
          if (variable(it.hit) && answering.has(at)) {
            notKnown(rule, channel, false, [it.hit]);
            continue;
          }
          const sets = variablesOf.get(other)!;
          if (sets.length > 0) {
            notKnown(rule, other, true, sets);
            continue;
          }
          add({
            kind: 'missing',
            mark: it.hit.mark,
            ruleId: rule.id,
            channel,
            other,
            line: it.hit.line,
            message: {
              key: 'channels.findings.missingAnswer',
              params: { mark: markText(it.hit, rules), channel: display(channel), other: display(other), answer: answerName(by) },
            },
          });
        }
      }
    }
  }

  /** NC-01: two paired marks of a `samePartners` rule must name the same channels, each with
   *  its own, and be written alike (both with the partner word or both without). */
  function comparePartners(rule: RuleInfo, a: string, b: string, x: Item, y: Item): void {
    // D2-2: a mark that does not name its own channel was reported on its own (one defect, one finding).
    if (x.unknown || y.unknown || !x.self || !y.self || differs.has(x)) return;
    const setX = x.names | bit(a);
    const setY = y.names | bit(b);
    const absentX = x.hit.absent === true;
    const absentY = y.hit.absent === true;
    if (setX === setY && absentX === absentY) return;
    differs.add(x);
    x.flagged = true;
    y.flagged = true;
    const names = (set: number): string =>
      list
        .filter((c, i) => rank.get(c.id) === i && (set & (1 << i)) !== 0)
        .map((c) => c.name)
        .join(', ');
    add({
      kind: 'partners-differ',
      mark: x.hit.mark,
      ruleId: rule.id,
      channel: a,
      other: b,
      line: x.hit.line,
      otherLine: y.hit.line,
      message:
        absentX !== absentY
          ? {
              key: 'channels.findings.partnersDifferAbsent',
              params: {
                mark: markText(x.hit, rules),
                channel: display(a),
                other: display(b),
                line: x.hit.line,
                otherLine: y.hit.line,
                without: display(absentX ? a : b),
              },
            }
          : {
              key: 'channels.findings.partnersDiffer',
              params: {
                mark: markText(x.hit, rules),
                channel: display(a),
                other: display(b),
                otherLine: y.hit.line,
                names: names(setX),
                otherNames: names(setY),
              },
            },
    });
  }

  /** The display names of the declared channels of a partner list, in declared order. */
  function namesOf(partners: readonly string[]): string {
    return list
      .filter((c, i) => rank.get(c.id) === i && partners.includes(c.id))
      .map((c) => c.name)
      .join(', ');
  }

  /** D2-2 and D2-5: the findings a blocking mark gives on its own. */
  function stepZero(rule: RuleInfo, it: Item): void {
    const hit = it.hit;
    if (rule.samePartners && !it.self && !it.unknown && it.names !== 0) {
      it.flagged = true;
      it.ownMiss = true;
      add({
        kind: 'own-channel-not-named',
        mark: hit.mark,
        ruleId: rule.id,
        channel: it.channel,
        line: hit.line,
        message: {
          key: 'channels.findings.ownChannelNotNamed',
          params: { mark: markText(hit, rules), channel: display(it.channel), names: namesOf(hit.partners) },
        },
      });
    }
    if (rule.samePartners && hit.shared === true) {
      add({
        kind: 'shares-block',
        mark: hit.mark,
        ruleId: rule.id,
        channel: it.channel,
        line: hit.line,
        severity: 'warning',
        message: { key: 'channels.findings.sharesBlock', params: { mark: markText(hit, rules), channel: display(it.channel) } },
      });
    }
    const range = rule.markValues;
    // CODE-9: a number literal is judged whatever its sign or fraction (`-1`, `1.5` are no mark of 0 to 99);
    // `1.` is the whole number 1, as the control reads it. A variable (`R1`) is not judged.
    if (range !== null && NUMBER_LITERAL.test(hit.mark)) {
      const value = Number(hit.mark);
      if (value < range.min || value > range.max || !Number.isInteger(value)) {
        add({
          kind: 'mark-out-of-range',
          mark: hit.mark,
          ruleId: rule.id,
          channel: it.channel,
          line: hit.line,
          severity: 'warning',
          message: {
            key: 'channels.findings.markOutOfRange',
            params: { mark: markText(hit, rules), channel: display(it.channel), min: range.min, max: range.max },
          },
        });
      }
    }
  }

  /** D2-4 (c): a mark carrying a `withCodes` code whose id a partner channel does not have. */
  function checkWithCodes(rule: RuleInfo, perCh: Map<string, Item[]>): void {
    const keysOf = new Map<string, Set<string>>();
    for (const channel of present) keysOf.set(channel, new Set((perCh.get(channel) ?? []).map((it) => it.key)));
    for (const channel of present) {
      for (const it of perCh.get(channel) ?? []) {
        tick();
        const code = it.hit.withCode;
        if (code === undefined || it.unknown) continue;
        for (const other of present) {
          if (other === channel || (it.names & bit(other)) === 0 || keysOf.get(other)!.has(it.key)) continue;
          it.flagged = true;
          add({
            kind: 'missing',
            mark: it.hit.mark,
            ruleId: rule.id,
            channel,
            other,
            line: it.hit.line,
            message: {
              key: 'channels.findings.missingWithCode',
              params: { code, mark: markText(it.hit, rules), channel: display(channel), other: display(other), line: it.hit.line },
            },
          });
        }
      }
    }
  }

  /**
   * D2-4 (a): the waits of channels `a` and `b` walked in order, both stopping at their next wait:
   * two `count` marks pass together; two `ordered` marks let the smaller number pass (both when
   * equal); a mark of one rule against a mark of the other is the warning, and the walk ends
   * there (what follows is out of step). Not judged when either channel has a jump line.
   */
  function checkMeeting(other: RuleInfo, a: string, b: string, perCh: Map<string, Item[]>, counted: Map<string, Item[]> | undefined): void {
    if ((jumps.get(a)?.length ?? 0) > 0 || (jumps.get(b)?.length ?? 0) > 0) return;
    if ((sequences.get(a)?.repeats.length ?? 0) > 0 || (sequences.get(b)?.repeats.length ?? 0) > 0) return;
    const events = (ch: string, otherCh: string): Item[] =>
      [...(perCh.get(ch) ?? []), ...(counted?.get(ch) ?? [])]
        .filter((it) => (it.names & bit(otherCh)) !== 0 && (it.hit.ruleId === other.id || orderValue(it.hit.mark) !== null))
        .sort((x, y) => x.pos - y.pos);
    const ea = events(a, b);
    const eb = events(b, a);
    // A count difference is `count-mismatch` already; the walk would be out of step after it.
    if (ea.filter((it) => it.hit.ruleId === other.id).length !== eb.filter((it) => it.hit.ruleId === other.id).length) return;
    let i = 0;
    let j = 0;
    while (i < ea.length && j < eb.length) {
      tick();
      const x = ea[i];
      const y = eb[j];
      const xCount = x.hit.ruleId === other.id;
      const yCount = y.hit.ruleId === other.id;
      if (xCount && yCount) {
        i++;
        j++;
        continue;
      }
      if (!xCount && !yCount) {
        const vx = orderValue(x.hit.mark)!.value;
        const vy = orderValue(y.hit.mark)!.value;
        if (vx <= vy) i++;
        if (vy <= vx) j++;
        continue;
      }
      const [m, p, chM, chP] = xCount ? [x, y, a, b] : [y, x, b, a];
      add({
        kind: 'meets-other-rule',
        mark: m.hit.mark,
        ruleId: other.id,
        channel: chM,
        other: chP,
        line: m.hit.line,
        otherLine: p.hit.line,
        severity: 'warning',
        message: {
          key: 'channels.findings.meetsOtherRule',
          params: {
            mark: m.hit.mark !== '' ? markText(m.hit, rules) : other.shown,
            channel: display(chM),
            line: m.hit.line,
            otherMark: markText(p.hit, rules),
            other: display(chP),
            otherLine: p.hit.line,
          },
        },
      });
      return;
    }
  }

  /** NC-04: a mark with a jump line before and after it in its channel (in a loop); a label on the
   *  mark's own line (`N10 M901` ... `GOTO10`) counts as before. */
  function looped(it: Item): boolean {
    const lines = jumps.get(it.channel);
    return lines !== undefined && lines.length > 1 && lines[0] !== lines[lines.length - 1] && lines[0] <= it.pos && lines[lines.length - 1] >= it.pos;
  }

  function checkCount(rule: RuleInfo, a: string, b: string, la: Item[], lb: Item[]): void {
    meet(rule, la, lb);
    if (la.length === lb.length) return;
    const [more, fewer, chMore, chFewer] = la.length > lb.length ? [la, lb, a, b] : [lb, la, b, a];
    const first = more[fewer.length];
    first.flagged = true;
    if (la.some(looped) || lb.some(looped)) {
      add({
        kind: 'count-not-checked',
        mark: '',
        ruleId: rule.id,
        channel: chMore,
        other: chFewer,
        counts: { channel: more.length, other: fewer.length },
        line: first.hit.line,
        ...(fewer.length > 0 ? { otherLine: fewer[fewer.length - 1].hit.line } : {}),
        message: {
          key: rule.id === STOPS_AND_ENDS_RULE ? 'channels.findings.countNotCheckedStops' : 'channels.findings.countNotCheckedRule',
          params: {
            rule: rule.label,
            channel: display(chMore),
            other: display(chFewer),
            count: more.length,
            otherCount: fewer.length,
          },
        },
      });
      return;
    }
    add({
      kind: 'count-mismatch',
      mark: '',
      ruleId: rule.id,
      channel: chMore,
      other: chFewer,
      counts: { channel: more.length, other: fewer.length },
      line: first.hit.line,
      ...(fewer.length > 0 ? { otherLine: fewer[fewer.length - 1].hit.line } : {}),
      message: {
        key: rule.id === STOPS_AND_ENDS_RULE ? 'channels.findings.countMismatchStops' : 'channels.findings.countMismatchRule',
        params: {
          rule: rule.label,
          channel: display(chMore),
          other: display(chFewer),
          count: more.length,
          otherCount: fewer.length,
        },
      },
    });
  }

  function checkOrdered(rule: RuleInfo, channel: string, items: Item[]): void {
    const lines = orderBreaks(channel);
    let previous: Item | null = null;
    for (const it of items) {
      tick();
      const v = orderValue(it.hit.mark);
      if (v === null) continue;
      if (previous !== null) {
        const pv = orderValue(previous.hit.mark)!;
        if (pv.letters === v.letters && v.value < pv.value) {
          const excused = between(lines, previous.pos, it.pos);
          add({
            kind: excused ? 'order-not-checked' : 'not-increasing',
            mark: it.hit.mark,
            ruleId: rule.id,
            channel,
            line: it.hit.line,
            message: {
              key: excused ? 'channels.findings.orderNotCheckedOrdered' : 'channels.findings.notIncreasing',
              params: {
                mark: markText(it.hit, rules),
                previous: markText(previous.hit, rules),
                previousLine: previous.hit.line,
                channel: display(channel),
              },
            },
          });
        }
      }
      previous = it;
    }
  }

  /** `unsureA`, `unsureB`: the ids of the waits of that channel that may name the other one ([`notSure`]). */
  function checkRendezvous(rule: RuleInfo, a: string, b: string, la: Item[], lb: Item[], unsureA: ReadonlySet<string>, unsureB: ReadonlySet<string>): void {
    // Ordinal pairing: one pass over each list into id → positions. A mark reported as
    // `own-channel-not-named` (D2-2) is left out of the pairing, as the channel view leaves it out;
    // it only absorbs a count difference of its id that is left (already reported).
    const posA = new Map<string, number[]>();
    const posB = new Map<string, number[]>();
    let missA: Map<string, number[]> | undefined;
    let missB: Map<string, number[]> | undefined;
    la.forEach((it, i) => {
      if (it.ownMiss === true) ((missA ??= new Map()).get(it.key) ?? missA.set(it.key, []).get(it.key)!).push(i);
      else (posA.get(it.key) ?? posA.set(it.key, []).get(it.key)!).push(i);
    });
    lb.forEach((it, i) => {
      if (it.ownMiss === true) ((missB ??= new Map()).get(it.key) ?? missB.set(it.key, []).get(it.key)!).push(i);
      else (posB.get(it.key) ?? posB.set(it.key, []).get(it.key)!).push(i);
    });
    const partnerOfA = new Int32Array(la.length).fill(-1);
    const answeredA = answered.get(answers(a, ''));
    const answeredB = answered.get(answers(b, ''));

    const keys = [...new Set([...posA.keys(), ...posB.keys()])];
    // D7.6: the marks of either side that are variables and have no partner written alike.
    const variable = (it: { hit: SyncHit }): boolean => markNumberNotKnown(rule.rule ?? undefined, it.hit.mark);
    const open = (own: Map<string, number[]>, other: Map<string, number[]>, items: Item[]): Item[] =>
      [...own].flatMap(([key, at]) => (variable(items[at[0]]) ? at.slice(other.get(key)?.length ?? 0).map((i) => items[i]) : []));
    /** Whether a channel holds something that a variable of the other one may meet: a wait without a
     *  partner written alike, one that may name the other channel, or an answering mark. */
    const holds = (own: Map<string, number[]>, other: Map<string, number[]>, more: ReadonlySet<string>, channel: string, wrong?: Map<string, number[]>): boolean =>
      more.size > 0 || wrong !== undefined || answering.has(answers(channel, '')) || [...own].some(([key, at]) => at.length > (other.get(key)?.length ?? 0));
    const openA = holds(posB, posA, unsureB, b, missB) ? open(posA, posB, la) : [];
    const openB = holds(posA, posB, unsureA, a, missA) ? open(posB, posA, lb) : [];
    for (const [channel, items] of [[a, openA], [b, openB]] as const) {
      for (const it of items) it.flagged = true;
      notKnown(rule, channel, false, items.map((it) => it.hit));
    }
    const setsOf = (channel: string): SyncHit[] => (answering.get(answers(channel, '')) ?? []).filter((hit) => variable({ hit }));
    for (const key of keys) {
      const pa = posA.get(key) ?? [];
      const pb = posB.get(key) ?? [];
      // NC-02: a `SETM` of this id in either channel answers the waits: neither the count nor
      // the order of this id says anything, and nothing is missing.
      if (answeredA?.has(key) === true || answeredB?.has(key) === true) continue;
      // D7.6: a wait of this id may name the other channel by a word gEdit does not know.
      if (unsureA.has(key) || unsureB.has(key)) continue;
      const n = Math.min(pa.length, pb.length);
      for (let k = 0; k < n; k++) partnerOfA[pa[k]] = pb[k];
      if (rule.samePartners) for (let k = 0; k < n; k++) comparePartners(rule, a, b, la[pa[k]], lb[pb[k]]);
      meet(rule, pa.map((i) => la[i]), pb.map((i) => lb[i]));
      // The marks already reported on their own stand in for the missing ones of the shorter side.
      const wrongFewer = (pa.length < pb.length ? missA?.get(key) : missB?.get(key)) ?? NO_ITEMS;
      const absorbed = Math.min(Math.abs(pa.length - pb.length), wrongFewer.length);
      if (Math.max(pa.length, pb.length) === Math.min(pa.length, pb.length) + absorbed) continue;
      const [more, fewerPaired, lMore, lFewer, chMore, chFewer] = pa.length > pb.length ? [pa, pb, la, lb, a, b] : [pb, pa, lb, la, b, a];
      // D7.6: a variable that may meet a wait of the other channel, or a number that a variable of
      // the other channel may be.
      const [openMore, openFewer] = chMore === a ? [openA, openB] : [openB, openA];
      if (openFewer.length > 0 || (openMore.length > 0 && variable(lMore[more[0]]))) continue;
      const sets = setsOf(chFewer);
      if (sets.length > 0) {
        for (const idx of more) lMore[idx].flagged = true;
        notKnown(rule, chFewer, true, sets);
        continue;
      }
      const fewer = absorbed === 0 ? fewerPaired : [...fewerPaired, ...wrongFewer.slice(0, absorbed)];
      if (fewer.length > 0 && (pa.some((idx) => looped(la[idx])) || pb.some((idx) => looped(lb[idx])))) {
        // NC-04: a mark of this id sits in a loop, so the written counts say nothing.
        const first = lMore[more[fewer.length]];
        for (let k = fewer.length; k < more.length; k++) lMore[more[k]].flagged = true;
        add({
          kind: 'count-not-checked',
          mark: first.hit.mark,
          ruleId: rule.id,
          channel: chMore,
          other: chFewer,
          counts: { channel: more.length, other: fewer.length },
          line: first.hit.line,
          otherLine: lFewer[fewer[fewer.length - 1]].hit.line,
          message: {
            key: 'channels.findings.countNotChecked',
            params: {
              mark: markText(first.hit, rules),
              channel: display(chMore),
              other: display(chFewer),
              count: more.length,
              otherCount: fewer.length,
            },
          },
        });
        continue;
      }
      if (fewer.length === 0) {
        for (const idx of more) {
          const it = lMore[idx];
          it.flagged = true;
          add({
            kind: 'missing',
            mark: it.hit.mark,
            ruleId: rule.id,
            channel: chMore,
            other: chFewer,
            line: it.hit.line,
            message: {
              key: 'channels.findings.missing',
              params: {
                mark: markText(it.hit, rules),
                channel: display(chMore),
                other: display(chFewer),
              },
            },
          });
        }
      } else {
        const first = lMore[more[fewer.length]];
        for (let k = fewer.length; k < more.length; k++) lMore[more[k]].flagged = true;
        add({
          kind: 'count-mismatch',
          mark: first.hit.mark,
          ruleId: rule.id,
          channel: chMore,
          other: chFewer,
          counts: { channel: more.length, other: fewer.length },
          line: first.hit.line,
          otherLine: lFewer[fewer[fewer.length - 1]].hit.line,
          message: {
            key: 'channels.findings.countMismatch',
            params: {
              mark: markText(first.hit, rules),
              channel: display(chMore),
              other: display(chFewer),
              count: more.length,
              otherCount: fewer.length,
            },
          },
        });
      }
    }

    // Order: the paired marks of A in A's order, valued by their partner's position in B.
    const paired: number[] = [];
    for (let i = 0; i < la.length; i++) if (partnerOfA[i] >= 0) paired.push(i);
    const kept = lisIndexes(paired.map((i) => partnerOfA[i]));
    if (kept.size === paired.length) return;
    // For each paired position, the nearest kept neighbours before and after (in A order).
    const prevKept = new Int32Array(paired.length).fill(-1);
    const nextKept = new Int32Array(paired.length).fill(-1);
    for (let i = 0, last = -1; i < paired.length; i++) {
      prevKept[i] = last;
      if (kept.has(i)) last = i;
    }
    for (let i = paired.length - 1, last = -1; i >= 0; i--) {
      nextKept[i] = last;
      if (kept.has(i)) last = i;
    }
    const jA = jumps.get(a);
    const jB = jumps.get(b);
    const separated = (x: number, y: number): boolean => {
      const ax = la[paired[x]].pos;
      const ay = la[paired[y]].pos;
      const bx = lb[partnerOfA[paired[x]]].pos;
      const by = lb[partnerOfA[paired[y]]].pos;
      return between(jA, ax, ay) || between(jB, bx, by);
    };
    let real: { at: number; crossed: number } | null = null;
    let realCount = 0;
    let excused: { at: number; crossed: number } | null = null;
    let excusedCount = 0;
    for (let i = 0; i < paired.length; i++) {
      if (kept.has(i)) continue;
      tick();
      const bi = partnerOfA[paired[i]];
      const crossing: number[] = [];
      if (prevKept[i] >= 0 && partnerOfA[paired[prevKept[i]]] > bi) crossing.push(prevKept[i]);
      if (nextKept[i] >= 0 && partnerOfA[paired[nextKept[i]]] < bi) crossing.push(nextKept[i]);
      const open = crossing.find((c) => !separated(i, c));
      if (open !== undefined) {
        realCount++;
        real ??= { at: i, crossed: open };
      } else if (crossing.length > 0) {
        excusedCount++;
        excused ??= { at: i, crossed: crossing[0] };
      }
    }
    const report = (found: { at: number; crossed: number }, count: number, kind: 'out-of-order' | 'order-not-checked'): void => {
      const m = la[paired[found.at]];
      const c = la[paired[found.crossed]];
      const mb = lb[partnerOfA[paired[found.at]]];
      const cb = lb[partnerOfA[paired[found.crossed]]];
      add({
        kind,
        mark: m.hit.mark,
        ruleId: rule.id,
        channel: a,
        other: b,
        line: m.hit.line,
        otherLine: mb.hit.line,
        message: {
          // M12 fix F5: the "n more" sentence only when there are more.
          key:
            kind === 'out-of-order'
              ? count > 1
                ? 'channels.findings.outOfOrderMore'
                : 'channels.findings.outOfOrder'
              : count > 1
                ? 'channels.findings.orderNotCheckedMore'
                : 'channels.findings.orderNotChecked',
          params: {
            mark: markText(m.hit, rules),
            crossed: markText(c.hit, rules),
            channel: display(a),
            other: display(b),
            line: m.hit.line,
            crossedLine: c.hit.line,
            otherLine: mb.hit.line,
            otherCrossedLine: cb.hit.line,
            ...(count > 1 ? { rest: count - 1 } : {}),
          },
        },
      });
    };
    if (real) report(real, realCount, 'out-of-order');
    if (excused) report(excused, excusedCount, 'order-not-checked');
  }
}

/**
 * The mark as a message names it: its id, with a `prefix` rule's prefix in front (`M130`, not
 * `30`; M13 review NC-10), or the rule label for an id-less mark. `SyncFinding.mark` keeps the
 * id itself, which is what pairs.
 */
function markText(hit: SyncHit, rules: Map<string, RuleInfo>): string {
  const rule = rules.get(hit.ruleId);
  return hit.mark !== '' ? (rule?.prefix ?? '') + hit.mark : (rule?.label ?? hit.ruleId);
}

/**
 * The wait-code check (plan §7.17, WP12.2): pure, deterministic, sorted by channel (declared
 * order, `''` first) then line. The contract signature; `checkSyncMarksReport` also says
 * whether the deadline truncated the report.
 */
export function checkSyncMarks(
  // The key '' holds the hits no section owned (`outside-channels`).
  perChannel: Readonly<Record<string, SyncHit[]>>,
  p: ChannelParams,
  o: CheckSyncOptions = {},
): SyncFinding[] {
  return checkSyncMarksReport(perChannel, p, o).findings;
}
