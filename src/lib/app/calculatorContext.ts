// What the calculator knows of the program at the cursor: the units, the machine with its limits,
// the speed, the feed and the tool in force (docs/planning/calculator.md, "Build plan of step 1").
// Owner: Program link.
//
// The state is the one **after the block at the cursor**, as in the inspector. A speed or a feed in
// force is read where it was written, in the state of that block, so `F200` is what the machine
// makes of it. It is taken only while it still means the same: after a change of the feed unit, of
// rev/min and cutting speed or of mm and inch the old number says nothing, and neither does the
// lead of a thread or the feed of a tap. What is not taken is in `state.issues` with its reason.
//
// Nothing is read while nobody subscribes; with a subscriber at most once per frame.

import { readable } from 'svelte/store';
import type { Readable } from 'svelte/store';
import { createDocumentContext } from '$lib/app/documentContext';
import { modal as appModal } from '$lib/app/modalService';
import { lookupCode } from '$lib/core/codes/lookup';
import { isFeedWord } from '$lib/core/codes/wordValue';
import { canonicalDecimal } from '$lib/core/machines/numbers';
import { isNcDocumentPath } from '$lib/core/profiles/ncDocument';
import { editor as appEditor } from '$lib/monaco/editorService';
import { docs as appDocs } from '$lib/stores/documents';
import { machines as appMachines } from '$lib/stores/machines';
import { profiles as appProfiles } from '$lib/stores/profiles';
import { CUT_BLOCK, isMainSpindleWord, MAX_READ_LINE, readBlock, readProgramWord, type ProgramSource } from '$lib/core/calculator/selection';
import {
  EMPTY_CONTEXT,
  type CalcIssue,
  type CalculatorContext,
  type CalculatorContextService,
  type MachineLimitValues,
  type ModalQuantity,
  type StateValue,
} from '$lib/core/calculator/types';
import type { EffectiveProfile, MachineLimits } from '$lib/core/machines/types';
import type { ModalState, WordSeen } from '$lib/core/nc/types';
import type { Disposable, DocId, DocumentStore, EditorService, ModalService } from '$lib/app/types';

export interface ProgramSourceDeps {
  editor: Pick<EditorService, 'getLineCount' | 'getLines'>;
  /** `machines.effective` (AD-31). */
  effective(id: DocId): EffectiveProfile;
  modal: Pick<ModalService, 'stateAfter'>;
}

/** The document as `core/calculator` reads it; null while its profile is not there (a reload, AD-29). */
export function programSource(deps: ProgramSourceDeps, docId: DocId): (ProgramSource & { effective: EffectiveProfile }) | null {
  let effective: EffectiveProfile;
  try {
    effective = deps.effective(docId);
  } catch {
    return null;
  }
  const lineAt = (n: number): string => deps.editor.getLines(docId, n, n)[0] ?? '';
  return {
    effective,
    text: {
      lineCount: deps.editor.getLineCount(docId),
      getLine: (n) => {
        const text = lineAt(n);
        return text.length > MAX_READ_LINE ? '' : text;
      },
    },
    tooLong: (n) => lineAt(n).length > MAX_READ_LINE,
    view: { profile: effective.profile, cp: effective.cp, db: effective.codes, machine: effective.machine },
    stateAfter: (line) => deps.modal.stateAfter(docId, line),
  };
}

export interface CalculatorContextDeps extends ProgramSourceDeps {
  docs: Pick<DocumentStore, 'getActiveId' | 'get'>;
  editor: Pick<EditorService, 'getLineCount' | 'getLines' | 'cursor' | 'onDidChangeCursor' | 'onDidChangeContent' | 'onDidActivate'>;
  modal: Pick<ModalService, 'stateAfter' | 'changed' | 'revisionOf'>;
  /** The valid limits of the document's machine (`DocumentContext.blocksOf`). */
  limits(effective: EffectiveProfile): MachineLimits | undefined;
  /** Stores that bump when the context may have changed without the cursor: the machines, the profiles, the document. */
  revisions: Readable<unknown>[];
  /** Runs `fn` on the next animation frame; the disposer cancels it. */
  frame(fn: () => void): Disposable;
}

// ---------------------------------------------------------------------------
// The limits
// ---------------------------------------------------------------------------

/** A number of the machine's file as decimal text; absent unless it is above 0. */
function limitText(value: number | undefined): string | undefined {
  if (typeof value !== 'number' || !Number.isFinite(value) || value <= 0) return undefined;
  return canonicalDecimal(String(value)) ?? undefined;
}

/** Percent as a fraction, on the digits: `87.5` is `0.875`. */
function fraction(percent: string | undefined): string | undefined {
  if (percent === undefined) return undefined;
  const [whole, rest = ''] = percent.split('.');
  const digits = whole.padStart(3, '0');
  return canonicalDecimal(`${digits.slice(0, -2)}.${digits.slice(-2)}${rest}`) ?? undefined;
}

export function limitValues(limits: MachineLimits | undefined): MachineLimitValues {
  const out: MachineLimitValues = {};
  const speed = limitText(limits?.spindle?.main);
  const power = limitText(limits?.spindlePower);
  const torque = limitText(limits?.spindleTorque);
  const efficiency = fraction(limitText(limits?.efficiency));
  if (speed !== undefined) out['spindle-speed'] = speed;
  if (power !== undefined) out['spindle-power'] = power;
  if (torque !== undefined) out['spindle-torque'] = torque;
  if (efficiency !== undefined) out.efficiency = efficiency;
  return out;
}

// ---------------------------------------------------------------------------
// The state
// ---------------------------------------------------------------------------

type Taken = { quantity: ModalQuantity; value: StateValue } | { issue: CalcIssue } | 'notReady' | null;

const FEEDS: Partial<Record<string, ModalQuantity>> = {
  feedPerMin: 'feed-per-min',
  feedPerRev: 'feed-per-rev',
  feedPerTooth: 'feed-per-tooth',
};

/** The word `seen` as a value, read where it stands; `after` is the state at the cursor. */
function takeWord(source: ProgramSource, seen: WordSeen | null, after: ModalState, kind: 'speed' | 'feed'): Taken {
  if (seen === null) return null;
  const { view } = source;
  const block = readBlock(source, seen.line);
  if (block.after === null) return 'notReady';
  if (block.cut) return { issue: CUT_BLOCK };
  const isKind = (address: string | null): boolean =>
    kind === 'feed' ? isFeedWord(view.profile, (address ?? '').toUpperCase()) : address !== null;
  const row = block.words.findLast(
    (word) =>
      word.line === seen.line &&
      isKind(word.address) &&
      (kind === 'feed' || isMainSpindleWord(word.token, view)) &&
      (word.token.valueText ?? '') === seen.valueText,
  );
  const address = (kind === 'feed' ? view.profile.addresses?.feed : view.profile.addresses?.spindle) ?? '';
  const written = row?.written ?? `${address}${seen.valueText}`;
  if (seen.variable) return { issue: { reason: 'variable', params: { word: written } } };
  if (row === undefined) return null;
  const outcome = readProgramWord(row, block, block.after, view);
  if (outcome.kind === 'note') return { issue: outcome.issue };
  if (outcome.kind === 'nothing') return null;

  const otherMode: Taken = { issue: { reason: 'wrongMode', params: { word: written } } };
  const { value, cls } = outcome;
  const state: StateValue = { value: value.value, written, line: seen.line };
  if (block.after.units.value !== after.units.value) return otherMode;
  if (kind === 'speed') {
    if (block.after.speedUnit !== after.speedUnit) return otherMode;
    if (value.unit === 'rpm') return { quantity: 'speed', value: state };
    return value.unit === 'm/min' || value.unit === 'ft/min' ? { quantity: 'surface-speed', value: state } : otherMode;
  }
  if (block.after.feedUnit !== after.feedUnit) return otherMode;
  // The lead of a thread and the feed of a tap are no cutting feeds.
  if (block.after.block.pitchFeed || block.after.activeCycle?.pitchFeed === true || block.after.pitchFeedAmbiguous !== null) return otherMode;
  // Fagor `G84` under `G95`: the active feed is the pitch (8070 canned cycles, Ref. 0809), and the
  // code data does not say so of the cycle, because under `G94` it is a feed.
  const tap = block.after.block.cycle ?? block.after.activeCycle?.code;
  if (cls === 'feedPerRev' && tap !== undefined && lookupCode(view.db, tap)?.tapping === true) return otherMode;
  const quantity = cls === null ? undefined : FEEDS[cls];
  return quantity === undefined ? otherMode : { quantity, value: state };
}

function stateAt(source: ProgramSource, after: ModalState): CalculatorContext['state'] {
  const out: CalculatorContext['state'] = { ready: true, tool: after.tool?.station ?? null, values: {}, issues: [] };
  // While the spindle word is a position (a spindle that is turned to an angle), no speed is in force.
  const speed = after.spindleAngle ? null : takeWord(source, after.speed, after, 'speed');
  for (const [of, taken] of [['speed', speed], ['feed', takeWord(source, after.feed, after, 'feed')]] as const) {
    if (taken === null) continue;
    if (taken === 'notReady') return { ready: false, tool: null, values: {}, issues: [] };
    if ('issue' in taken) out.issues.push({ ...taken.issue, of });
    else out.values[taken.quantity] = taken.value;
  }
  return out;
}

// ---------------------------------------------------------------------------
// The service
// ---------------------------------------------------------------------------

export function createCalculatorContext(deps: CalculatorContextDeps): CalculatorContextService {
  function now(): CalculatorContext {
    const docId = deps.docs.getActiveId();
    const doc = docId === null ? undefined : deps.docs.get(docId);
    if (docId === null || doc === undefined) return EMPTY_CONTEXT;
    const base: CalculatorContext = { ...EMPTY_CONTEXT, docId, title: doc.title, readOnly: doc.readOnly };
    if (!isNcDocumentPath(doc.path)) return base;
    const source = programSource(deps, docId);
    if (source === null) return { ...base, isProgram: true };

    const { machine } = source.view;
    const lineCount = Math.max(1, source.text.lineCount);
    const line = Math.min(Math.max(1, deps.editor.cursor()?.line ?? 1), lineCount);
    const { after } = readBlock(source, line);
    let units: CalculatorContext['units'] = null;
    if (after !== null) {
      const { value, assumed, from } = after.units;
      units =
        value === 'unknown'
          ? { value: machine.params.units, assumed: true, from: machine.source.units }
          : { value, assumed, ...(from === undefined ? {} : { from }) };
    }
    return {
      ...base,
      isProgram: true,
      units,
      machine: machine.id === null ? null : { id: machine.id, name: machine.name ?? machine.id },
      limits: limitValues(deps.limits(source.effective)),
      state: after === null ? EMPTY_CONTEXT.state : stateAt(source, after),
    };
  }

  const context = readable<CalculatorContext>(EMPTY_CONTEXT, (set) => {
    const revisionNow = (): number => {
      const docId = deps.docs.getActiveId();
      return docId === null ? -1 : deps.modal.revisionOf(docId);
    };
    let pending: Disposable | null = null;
    let revision = revisionNow();
    let shown = now();
    set(shown);

    const refresh = (): void => {
      pending = null;
      // Before the reading, so an index that moves during it asks again.
      revision = revisionNow();
      const next = now();
      if (JSON.stringify(next) === JSON.stringify(shown)) return;
      shown = next;
      set(next);
    };
    const schedule = (): void => {
      pending ??= deps.frame(refresh);
    };
    let started = false;
    const onRevision = (): void => {
      if (started) schedule();
    };
    const stops: Disposable[] = [
      deps.editor.onDidChangeCursor(schedule),
      deps.editor.onDidChangeContent(schedule),
      deps.editor.onDidActivate(schedule),
      // `changed` bumps for every slice of every document; the revision says whether an answer can differ.
      deps.modal.changed.subscribe(() => {
        if (started && revisionNow() !== revision) schedule();
      }),
      ...deps.revisions.map((store) => store.subscribe(onRevision)),
    ];
    started = true;
    return () => {
      for (const stop of stops) stop();
      pending?.();
      pending = null;
    };
  });

  return { context, now };
}

/** The next animation frame; a 16 ms timer where there is no frame clock (node, a hidden webview). */
function frame(fn: () => void): Disposable {
  if (typeof requestAnimationFrame === 'function') {
    const handle = requestAnimationFrame(() => fn());
    return () => cancelAnimationFrame(handle);
  }
  const handle = setTimeout(fn, 16);
  return () => clearTimeout(handle);
}

const documentContext = createDocumentContext({ machines: appMachines });

export const calculatorContext: CalculatorContextService = createCalculatorContext({
  docs: appDocs,
  editor: appEditor,
  effective: (id) => appMachines.effective(id),
  modal: appModal,
  limits: (effective) => documentContext.blocksOf(effective).limits,
  revisions: [appMachines.revision, appProfiles.revision, appDocs.active],
  frame,
});
