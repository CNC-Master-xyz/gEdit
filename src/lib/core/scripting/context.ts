// `buildContext` (plan §7.5). The signature is
// binding, the body is not.
//
// Pure: it maps what the app already knows onto the JSON the script reads back from the
// `GEDIT_CONTEXT` file (a built-in command through `load_context` in the Rust crate's `script.rs`,
// a script of the user's own as plain JSON). No Monaco, no store, no Tauri, so the shape of the context
// can be pinned by a unit test without an editor (plan §5 WP5.1 "Tests": "Also
// `buildContext`").
//
// Two things it must get right, because a script cannot detect either:
//
//  1. **`input` is the resolved scope.** `selection-or-document` never reaches the script;
//     the caller has already decided, extended the selection to whole lines, and put the
//     1-based inclusive range in `input.startLine`/`endLine`. A `'none'` scope carries
//     `0..0` and empty stdin.
//  2. **The document block describes the *file*, not stdin.** `encoding`, `hasBom` and
//     `lineEnding` say what the bytes on disk look like; stdin and stdout are always UTF-8
//     with LF, and the app puts the document's own line ending back on save (AD-7). A
//     script that "helpfully" writes CRLF would double them.
//
// `modified` is `DocMeta.dirty` (text or metadata), not `textDirty`: a script that refuses
// to run on an unsaved program wants to know about an encoding change too.
//
// ---------------------------------------------------------------------------
// Carry-over (2) from M4: priming the modal state at `startLine`
// ---------------------------------------------------------------------------
//
// `input.precedingLines` is the durable fix for G8's M4 finding 6. A selection run cannot
// see a `G95` or a `G84` set above the selection, so `scale_feed` / `scale_speed` mark the
// run as a fragment and warn instead of scaling a number they cannot justify. The lines
// above the selection let the script's `FeedModeTracker` catch up first.
//
// The two rules the prelude recorded live here, in one place, because they are what makes
// the field safe to add:
//
//  - **Only for a selection that does not start at line 1.** A whole-document run already
//    sees everything, and a selection that starts at the top *is* the program from the
//    top. `primingLines` is the gate, and `buildContext` applies it a second time, so a
//    caller that fills the field by hand cannot widen it.
//  - **Omit rather than truncate.** A half-primed tracker answers a wrong feed mode with
//    no sign that it is wrong; an absent field keeps the loud M4 warning, which is a
//    worse answer but an honest one. So a program with more preceding text than the caps
//    below simply does not get the field, and behaves exactly as it did in M4.
//
// The caps bound what the script side (a built-in command, or a script of the user's own) has to
// chew through before the first line it may edit: every preceding line is tokenised. 50k lines
// was roughly a second of that in Python (the original implementation; a user's own script
// still runs in it) on a normal machine, which is a tolerable share of the 60 s default
// deadline; past it the warning is the better trade. They are TS-side caps and may be raised once a
// measurement says so — see the WP5.1 hand-off.

import type { ChannelSet } from '$lib/core/channels/types';
import type { BuildContextInput, ScriptChannels, ScriptContextInput, ScriptContextV2 } from '$lib/core/scripting/types';

/** At most this many lines above the selection are sent to prime the modal state. */
export const MAX_PRECEDING_LINES = 50_000;

/** And at most this many characters of them, so a few very long lines cannot slip past. */
export const MAX_PRECEDING_CHARS = 4 * 1024 * 1024;

/**
 * The built-in commands that read the whole program and use a selection only as the lines they may
 * change, by the crate's name: a tap anywhere below a selection runs at a speed or a feed in it.
 * They get all the lines around a selection, without the caps above. A run over the whole
 * document sends as much, and these commands read it in the same time.
 */
export const WHOLE_PROGRAM_COMMANDS: readonly string[] = ['scale_speed', 'scale_feed', 'address_arithmetic'];

/** Whether the script `id` gets the lines around a selection without the caps. */
export const readsWholeProgram = (id: string): boolean => WHOLE_PROGRAM_COMMANDS.some((name) => id === `bundled:${name}.py`);

/** `value` as a whole number that is at least `min`; anything unusable becomes `min`. */
function whole(value: number, min: number): number {
  return Number.isFinite(value) ? Math.max(Math.trunc(value), min) : min;
}

/**
 * The lines to send as `input.precedingLines`, or `undefined` for "keep the M4 behaviour".
 *
 * `above` is the document's lines `1..startLine - 1`, which the caller has read anyway for
 * a whole-document run. Nothing is truncated: the caps decide between all of it and none
 * of it.
 */
export function primingLines(
  input: { scope: ScriptContextInput['scope']; startLine: number },
  above: readonly string[],
  uncapped = false,
): string[] | undefined {
  if (input.scope !== 'selection' || input.startLine <= 1) return undefined;
  if (uncapped && above.length > 0) return [...above];
  if (above.length === 0 || above.length > MAX_PRECEDING_LINES) return undefined;

  let chars = 0;
  for (const line of above) {
    chars += line.length + 1;
    if (chars > MAX_PRECEDING_CHARS) return undefined;
  }
  return [...above];
}

/**
 * v1.2.0 (FZ-5): the lines to send as `input.followingLines`, or `undefined`: only for a
 * selection, all of them or none of them under the same caps as the lines above. An empty list
 * is kept: the selection ends at the end of the document.
 */
export function followingLines(
  input: { scope: ScriptContextInput['scope'] },
  below: readonly string[],
  uncapped = false,
): string[] | undefined {
  if (input.scope !== 'selection') return undefined;
  if (uncapped) return [...below];
  if (below.length > MAX_PRECEDING_LINES) return undefined;
  let chars = 0;
  for (const line of below) {
    chars += line.length + 1;
    if (chars > MAX_PRECEDING_CHARS) return undefined;
  }
  return [...below];
}

/** The input range, normalised: whole numbers, `start <= end`, and `none` pinned to 0..0. */
function inputOf(input: ScriptContextInput, uncapped = false): ScriptContextInput {
  if (input.scope === 'none') return { scope: 'none', startLine: 0, endLine: 0 };

  const startLine = whole(input.startLine, 1);
  const endLine = Math.max(whole(input.endLine, 1), startLine);
  const out: ScriptContextInput = { scope: input.scope, startLine, endLine };

  const preceding = primingLines({ scope: input.scope, startLine }, input.precedingLines ?? [], uncapped);
  if (preceding !== undefined) out.precedingLines = preceding;
  if (input.followingLines !== undefined) {
    const following = followingLines({ scope: input.scope }, input.followingLines, uncapped);
    if (following !== undefined) out.followingLines = following;
  }
  return out;
}

/**
 * The `channels` member of the context (§7.17, AD-32), or `undefined` for a document without
 * channels (`layout: 'none'`, or no set at all): the member is then **absent**, so every M5–M11
 * script and every user script sees the context it always saw.
 *
 * It maps the service's `ChannelSet` — which `resolveDocument` built, the one composition —
 * and resolves nothing itself. Declared order is kept (`ChannelRef.index`); a declared
 * channel that was not found is listed too (`ranges: []` / `open: false`), never dropped.
 * The script gets this document's marks only, and no other document's text (F60).
 */
export function channelsOf(set: ChannelSet | undefined): ScriptChannels | undefined {
  if (set === undefined || set.layout === 'none') return undefined;
  const found = new Map<string, ScriptChannels['list'][number]>();
  const order: { index: number; id: string }[] = [];
  const single = set.layout === 'single-file';
  for (const m of set.members) {
    order.push({ index: m.channel.index, id: m.channel.id });
    if (m.kind === 'section') {
      found.set(m.channel.id, { id: m.channel.id, name: m.channel.name, ranges: m.ranges.map((r) => ({ startLine: r.startLine, endLine: r.endLine })) });
    } else {
      const entry: ScriptChannels['list'][number] = { id: m.channel.id, name: m.channel.name, file: m.name, open: m.docId !== null };
      if (m.path !== null) entry.path = m.path;
      found.set(m.channel.id, entry);
    }
  }
  for (const ref of set.missing) {
    if (found.has(ref.id)) continue;
    order.push({ index: ref.index, id: ref.id });
    found.set(ref.id, single ? { id: ref.id, name: ref.name, ranges: [] } : { id: ref.id, name: ref.name, open: false });
  }
  order.sort((a, b) => a.index - b.index);
  const out: ScriptChannels = {
    layout: set.layout,
    self: set.self?.id ?? null,
    list: order.map((o) => found.get(o.id)!),
    marks: set.marks.map((h) => ({ id: h.mark, line: h.line, channel: h.channel, partners: [...h.partners], blocking: h.blocking })),
  };
  if (single) out.outside = set.outside.map((r) => ({ startLine: r.startLine, endLine: r.endLine }));
  return out;
}

/**
 * The `GEDIT_CONTEXT` payload for one run (plan §7.5).
 *
 * Everything it cannot derive from `doc` is passed in: the resolved profile, the code
 * database slice (`codes.forScripts(profileId)`), the input range, the caret and the
 * validated parameter values.
 *
 * `params` and `codes` are copied, so the object that goes to `JSON.stringify` cannot be
 * changed underneath the run by whatever else holds those arrays.
 */
export function buildContext(i: BuildContextInput): ScriptContextV2 {
  const channels = channelsOf(i.channels);
  const context: ScriptContextV2 = {
    contract: 2,
    document: {
      path: i.doc.path,
      name: i.doc.title,
      profile: i.doc.profileId,
      encoding: i.doc.encoding.encoding,
      hasBom: i.doc.encoding.hasBom,
      lineEnding: i.doc.eol,
      modified: i.doc.dirty,
    },
    input: inputOf(i.input, i.uncapped),
    cursor: { line: whole(i.cursor.line, 1), column: whole(i.cursor.column, 1) },
    params: { ...i.params },
    profile: i.profile,
    codes: [...i.codes],
    // M6, AD-31: what the document's machine decides, and where each value came from.
    // `id`/`name` are null for "none", and the script then reads every `source` as
    // `profile` — which is what `machine_params` in the Rust crate's `machine.rs` answers for an older context.
    machine: {
      id: i.machine.id,
      name: i.machine.name,
      choice: i.machine.choice,
      params: i.machine.params,
      source: i.machine.source,
    },
  };
  // M12: additive, `contract` stays 2 (F50); absent for a document without channels.
  if (channels !== undefined) context.channels = channels;
  // P4b (P4.8, plan §6.4 rule 4): the machine's motion data and limits, additive. The caller
  // passes only a **valid** block (`motionBlock`/`limitsBlock`), so a machine without one, or
  // with a broken one, gives the script no member and `machine_motion(ctx)` answers `None`.
  // Copied, like `params` and `codes`: the script's file cannot change what the app holds.
  if (i.motion !== undefined) context.machine.motion = structuredClone(i.motion);
  if (i.limits !== undefined) context.machine.limits = structuredClone(i.limits);
  return context;
}
