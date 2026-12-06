// The backplot service: the toolpath of the active program, computed by Rust and checked here,
// for the Backplot panel (`components/panels/BackplotPanel.svelte`, `contrib/backplot.ts`).
//
// Behind `createBackplotService(deps)` plus the singleton wired to the real modules (AD-2), so a
// unit test drives it with a fake editor, a fake command and a fake timer.
//
//   - **Only while the panel is on show.** `setVisible(true)` (the contribution follows the
//     layout) attaches the listeners and brings the active document's plot up to date;
//     `setVisible(false)` detaches them. With the panel hidden nothing is listened to, so the
//     keystroke path pays nothing.
//   - **When.** On show, on a document switch and on a profile, machine or revision change,
//     at once (a revision change waits `DEBOUNCE_MS` so that a burst is one run). An edit of the
//     active document waits `DEBOUNCE_MS` after the last keystroke, for a document of up to
//     `AUTO_LINE_LIMIT` lines; a longer one becomes `stale` and only `refresh()` computes it
//     again (the old plot stays on show until then).
//   - **One run at a time.** Rust needs 30 to 65 µs a line (9 to 20 s for 300,000 lines), so
//     two runs never overlap: a request made while one is on its way only notes that a newer
//     one is wanted, and that one starts when the running one returns (whose result is
//     dropped when it is outdated by then). `computingSince` says since when the active
//     document waits, for the panel's elapsed seconds.
//   - **Never an outdated plot.** A result is kept only for the document and the version it
//     was asked for (`versionId`); one that arrives after an edit is dropped. A result for a
//     document that is no longer active is kept for that document (it is right for it) and not
//     shown.
//   - **Never a throw into the UI.** A refusal (the rejection's text), a context that cannot
//     be built and data that does not pass `parseBackplot` become `refused` with the text.
//   - A document that is not an NC program (`isNcDocumentPath`), or none at all, is an empty
//     state with a reason (`empty`).
//
// The view mode (2D or 3D) and the channel chosen per document live here too, for the session:
// the panel is destroyed when it is hidden and asks again when it comes back.
//
// So do the panel's controls: the toggles (rapid moves, programmed points, tool vectors), the
// caliper, and the one-shot requests Fit and a standard view. The panel's own buttons and the
// Backplot ribbon tab (`contrib/backplot.ts`) drive the same state through `setControls`,
// `requestView`, `setMode` and `toggleMode`, and the panel follows `controls`, `viewRequest` and
// `prefs`. The caliper is the one that is not kept: it goes off when the panel is hidden.

import { get, writable, type Readable } from 'svelte/store';
import { defaultViewMode, parseBackplot, type BackplotData, type StandardView, type ViewMode } from '$lib/core/backplot';
import { limitsBlock, motionBlock } from '$lib/core/machines/motion';
import { isNcDocumentPath } from '$lib/core/profiles/ncDocument';
import { buildContext } from '$lib/core/scripting/context';
import { editor as appEditor } from '$lib/monaco/editorService';
import { backplotCompute } from '$lib/platform/commands';
import { channels as appChannels } from '$lib/stores/channels';
import { docs as appDocs } from '$lib/stores/documents';
import { machines as appMachines } from '$lib/stores/machines';
import { profiles as appProfiles } from '$lib/stores/profiles';
import { t } from '$lib/i18n';
import type { ChannelSet } from '$lib/core/channels/types';
import type { EffectiveProfile, MachineLimits, MachineMotion } from '$lib/core/machines/types';
import type { Disposable, DocId, DocumentStore, EditorService } from '$lib/app/types';

/** Above this many lines an edit does not recompute on its own: the plot becomes `stale`. */
export const AUTO_LINE_LIMIT = 20_000;
/** The pause after the last edit (and after a revision bump) before the plot is computed again. */
export const DEBOUNCE_MS = 400;
/** Documents whose last plot is kept, so that switching back does not compute again. */
const MAX_CACHED = 4;

export type BackplotStatus = 'idle' | 'computing' | 'ready' | 'refused' | 'stale';
/** Why there is nothing to plot: no document open, or one that is not an NC program. */
export type BackplotEmpty = 'no-document' | 'not-nc' | null;

/** What the panel shows, for the active document. */
export interface BackplotState {
  docId: DocId | null;
  empty: BackplotEmpty;
  status: BackplotStatus;
  /** The last good plot of the document; kept while it is `computing` again or `stale`. */
  data: BackplotData | null;
  /** The refusal's text while `refused`. */
  error: string | null;
  /** The editor version `data` (or the refusal) belongs to. */
  version: number | null;
  /** While `computing`: when (`deps.now()`, ms) the active document began to wait; else null. */
  computingSince: number | null;
}

/** The panel's toggles and the caliper, for the session (the caliper only while the panel is on show). */
export interface BackplotControls {
  rapids: boolean;
  points: boolean;
  vectors: boolean;
  caliper: boolean;
}

/** A one-shot request to the panel's camera: Fit, or a standard view (3D only). `seq` tells a new request from an old one. */
export interface ViewRequest {
  seq: number;
  view: 'fit' | StandardView;
}

/** What `backplot_compute` takes. */
export interface BackplotRequest {
  context: unknown;
  text: string;
}

export interface BackplotDeps {
  docs: Pick<DocumentStore, 'getActiveId' | 'get' | 'active'>;
  editor: Pick<EditorService, 'versionId' | 'getLineCount' | 'onDidChangeContent' | 'onDidActivate'>;
  /** The context and the text for the document; throws (with a message for the user) when there is none. */
  request(docId: DocId): BackplotRequest;
  /** `backplotCompute`: the JSON text, or a rejection whose text is a refusal. */
  compute(context: unknown, text: string): Promise<string>;
  /** Stores that bump when the effective view of a document may have changed (`machines.revision`, `profiles.revision`). */
  revisions: Readable<number>[];
  /** Runs `fn` after `ms`; the disposer cancels it. */
  schedule(fn: () => void, ms: number): Disposable;
  /** The clock, in ms (`Date.now`). */
  now(): number;
  /** The channel the line belongs to (`channels.channelAt`); optional. */
  channelAt?(docId: DocId, line: number): { id: string; name: string } | null;
}

export interface BackplotService {
  readonly state: Readable<BackplotState>;
  /** The panel is on show (true) or not; the listeners live only while it is. */
  setVisible(visible: boolean): void;
  /** Computes the active document again, whatever its size or state. */
  refresh(): void;
  /** The toggles and the caliper the panel's buttons and the ribbon share. */
  readonly controls: Readable<BackplotControls>;
  setControls(patch: Partial<BackplotControls>): void;
  /** The latest Fit or standard view asked for; the panel runs each `seq` once. Null before the first. */
  readonly viewRequest: Readable<ViewRequest | null>;
  requestView(view: ViewRequest['view']): void;
  /** Bumps when a view mode or a channel was chosen, so the panel asks again. */
  readonly prefs: Readable<number>;
  /** The active document's view mode the other way round (2D to 3D and back); nothing without a plot. */
  toggleMode(): void;
  /** The view mode chosen for the document in this session, or null when none was. */
  modeOf(docId: DocId): ViewMode | null;
  setMode(docId: DocId, mode: ViewMode): void;
  /**
   * The channel to show (an index into `data.channels`, or null for all of them): the one
   * chosen in this session, else the channel of `cursorLine`, else the first; null when the
   * data has no channels.
   */
  channelOf(docId: DocId, data: BackplotData, cursorLine: number | null): number | null;
  setChannel(docId: DocId, channel: number | null): void;
  /** Detaches everything (the contribution's disposer). */
  dispose(): void;
}

interface Entry {
  status: BackplotStatus;
  data: BackplotData | null;
  error: string | null;
  version: number | null;
  /** Profile, machine and revisions the entry was computed with; another key computes again. */
  key: string;
  /** Since when the document waits for a plot, while `computing`. */
  since?: number | null;
}

interface Running {
  docId: DocId;
  version: number;
  key: string;
}

const IDLE: BackplotState = { docId: null, empty: 'no-document', status: 'idle', data: null, error: null, version: null, computingSince: null };

/** The index in `names` of the channel `ref` (by name, then by id; case ignored), or -1. */
export function channelIndexOf(names: readonly string[], ref: { id: string; name: string } | null): number {
  if (ref === null) return -1;
  const lower = names.map((name) => name.toLowerCase());
  const byName = lower.indexOf(ref.name.toLowerCase());
  return byName >= 0 ? byName : lower.indexOf(ref.id.toLowerCase());
}

/** The text of a rejection or a thrown value. */
function messageOf(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === 'string') return error;
  try {
    return JSON.stringify(error);
  } catch {
    return String(error);
  }
}

export function createBackplotService(deps: BackplotDeps): BackplotService {
  const state = writable<BackplotState>(IDLE);
  const entries = new Map<DocId, Entry>();
  const modes = new Map<DocId, ViewMode>();
  const chosenChannels = new Map<DocId, number | null>();
  const controls = writable<BackplotControls>({ rapids: true, points: false, vectors: false, caliper: false });
  const viewRequest = writable<ViewRequest | null>(null);
  const prefs = writable(0);
  let requestSeq = 0;

  let visible = false;
  let listeners: Disposable[] = [];
  let timer: Disposable | null = null;
  let running: Running | null = null;
  /** A request made while `running` was on its way: `force` when it was a refresh. */
  let queued: { force: boolean } | null = null;
  /** The active document's id, profile and machine as last seen, to tell a switch from a profile change. */
  let seen: { id: DocId; profileId: string; machineId: string | null | undefined; path: string | null } | null = null;

  function revisionKey(docId: DocId): string {
    const doc = deps.docs.get(docId);
    const revisions = deps.revisions.map((store) => get(store)).join(',');
    return `${doc?.profileId ?? ''}|${doc?.machineId === undefined ? '~' : String(doc.machineId)}|${doc?.path ?? ''}|${revisions}`;
  }

  function remember(docId: DocId, entry: Entry): void {
    entries.delete(docId);
    entries.set(docId, entry);
    while (entries.size > MAX_CACHED) {
      const oldest = entries.keys().next().value as DocId;
      entries.delete(oldest);
    }
  }

  /** Puts the active document's entry (or its empty state) in `state`. */
  function publish(): void {
    const docId = deps.docs.getActiveId();
    if (docId === null) {
      state.set(IDLE);
      return;
    }
    const doc = deps.docs.get(docId);
    if (doc === undefined) {
      state.set(IDLE);
      return;
    }
    if (!isNcDocumentPath(doc.path)) {
      state.set({ ...IDLE, docId, empty: 'not-nc' });
      return;
    }
    const entry = entries.get(docId);
    state.set(
      entry === undefined
        ? { docId, empty: null, status: 'idle', data: null, error: null, version: null, computingSince: null }
        : {
            docId,
            empty: null,
            status: entry.status,
            data: entry.data,
            error: entry.error,
            version: entry.version,
            computingSince: entry.status === 'computing' ? (entry.since ?? null) : null,
          },
    );
  }

  function cancelTimer(): void {
    timer?.();
    timer = null;
  }

  /**
   * Brings the active document's plot up to date. `force` computes even when the entry is
   * current; `edit` is an edit's debounced call, which leaves a long document `stale`.
   */
  function update(force: boolean, edit: boolean): void {
    const docId = deps.docs.getActiveId();
    const doc = docId === null ? undefined : deps.docs.get(docId);
    if (docId === null || doc === undefined || !isNcDocumentPath(doc.path)) {
      publish();
      return;
    }
    const version = deps.editor.versionId(docId);
    const key = revisionKey(docId);
    if (running !== null && running.docId === docId && running.version === version && running.key === key) {
      publish();
      return;
    }
    const entry = entries.get(docId);
    const current = entry !== undefined && entry.version === version && entry.key === key;
    if (!force && current && (entry.status === 'ready' || entry.status === 'refused')) {
      publish();
      return;
    }
    if (!force && edit && deps.editor.getLineCount(docId) > AUTO_LINE_LIMIT) {
      markStale(docId);
      return;
    }
    if (running !== null) {
      queued = { force: force || (queued?.force ?? false) };
      setStatus(docId, 'computing');
      return;
    }
    start(docId, version, key);
  }

  function setStatus(docId: DocId, status: BackplotStatus): void {
    const entry = entries.get(docId);
    // The wait is counted from the first request of a run of them, not from each one.
    const since = status !== 'computing' ? null : entry?.status === 'computing' ? (entry.since ?? deps.now()) : deps.now();
    remember(docId, entry === undefined ? { status, data: null, error: null, version: null, key: '', since } : { ...entry, status, since });
    if (docId === deps.docs.getActiveId()) publish();
  }

  function markStale(docId: DocId): void {
    const entry = entries.get(docId);
    if (entry === undefined || entry.status !== 'stale') setStatus(docId, 'stale');
  }

  function start(docId: DocId, version: number, key: string): void {
    let request: BackplotRequest;
    try {
      request = deps.request(docId);
    } catch (error) {
      remember(docId, { status: 'refused', data: null, error: messageOf(error), version, key });
      publish();
      return;
    }
    running = { docId, version, key };
    setStatus(docId, 'computing');
    let promise: Promise<string>;
    try {
      promise = deps.compute(request.context, request.text);
    } catch (error) {
      promise = Promise.reject(error);
    }
    promise.then(
      (text) => {
        let data: BackplotData;
        try {
          data = parseBackplot(text);
        } catch (error) {
          finish(docId, version, key, { status: 'refused', data: null, error: messageOf(error), version, key });
          return;
        }
        finish(docId, version, key, { status: 'ready', data, error: null, version, key });
      },
      (error: unknown) => finish(docId, version, key, { status: 'refused', data: null, error: messageOf(error), version, key }),
    );
  }

  function finish(docId: DocId, version: number, key: string, result: Entry): void {
    running = null;
    const doc = deps.docs.get(docId);
    if (doc === undefined) {
      entries.delete(docId);
    } else if (deps.editor.versionId(docId) === version && revisionKey(docId) === key) {
      // A refusal keeps nothing of an older plot: what is on show must be of this version.
      remember(docId, result);
    } else {
      // Outdated: an edit (or a profile change) came in while Rust was at work. The old plot
      // stays; what happens next is the queued request's, the pending edit's or a refresh's.
      const entry = entries.get(docId);
      if (entry !== undefined && entry.status === 'computing' && queued === null && timer === null) {
        if (visible && docId === deps.docs.getActiveId()) {
          // Nothing is pending and yet the text moved on without an edit being seen: a new
          // document's model was created while Rust read its empty start. Compute it again,
          // or the panel would stay at "No plot yet" for a program that is there.
          queued = { force: false };
        } else {
          remember(docId, { ...entry, status: entry.data === null && entry.error === null ? 'idle' : 'stale', since: null });
        }
      }
    }
    if (queued !== null) {
      const { force } = queued;
      queued = null;
      if (visible) {
        update(force, false);
        return;
      }
      const active = deps.docs.getActiveId();
      const entry = active === null ? undefined : entries.get(active);
      if (active !== null && entry !== undefined && entry.status === 'computing') {
        remember(active, { ...entry, status: entry.data === null && entry.error === null ? 'idle' : 'stale', since: null });
      }
    }
    publish();
  }

  function onContent(docId: DocId): void {
    if (docId !== deps.docs.getActiveId()) return;
    cancelTimer();
    if (deps.editor.getLineCount(docId) > AUTO_LINE_LIMIT) {
      markStale(docId);
      return;
    }
    timer = deps.schedule(() => {
      timer = null;
      update(false, true);
    }, DEBOUNCE_MS);
  }

  function onActive(): void {
    const docId = deps.docs.getActiveId();
    const doc = docId === null ? undefined : deps.docs.get(docId);
    const next = docId === null || doc === undefined ? null : { id: docId, profileId: doc.profileId, machineId: doc.machineId, path: doc.path };
    const previous = seen;
    seen = next;
    if (next === null) {
      cancelTimer();
      publish();
      return;
    }
    if (previous === null || previous.id !== next.id) {
      cancelTimer();
      update(false, false);
      return;
    }
    if (previous.profileId !== next.profileId || previous.machineId !== next.machineId || previous.path !== next.path) {
      cancelTimer();
      update(false, false);
    }
  }

  function onRevision(): void {
    cancelTimer();
    timer = deps.schedule(() => {
      timer = null;
      update(false, false);
    }, DEBOUNCE_MS);
  }

  function attach(): void {
    seen = null;
    // A store calls its subscriber at once; those first calls are not changes.
    let starting = true;
    listeners = [
      deps.editor.onDidChangeContent((docId) => onContent(docId)),
      deps.editor.onDidActivate(() => onActive()),
      deps.docs.active.subscribe(() => {
        if (!starting) onActive();
      }),
      ...deps.revisions.map((store) =>
        store.subscribe(() => {
          if (!starting) onRevision();
        }),
      ),
    ];
    starting = false;
  }

  function detach(): void {
    for (const stop of listeners) stop();
    listeners = [];
    cancelTimer();
  }

  return {
    state: { subscribe: state.subscribe },

    setVisible(next) {
      if (next === visible) return;
      visible = next;
      if (!next) {
        detach();
        controls.update((c) => (c.caliper ? { ...c, caliper: false } : c));
        return;
      }
      attach();
      onActive();
    },

    refresh() {
      cancelTimer();
      update(true, false);
    },

    controls: { subscribe: controls.subscribe },

    setControls(patch) {
      controls.update((c) => ({ ...c, ...patch }));
    },

    viewRequest: { subscribe: viewRequest.subscribe },

    requestView(view) {
      requestSeq += 1;
      viewRequest.set({ seq: requestSeq, view });
    },

    prefs: { subscribe: prefs.subscribe },

    toggleMode() {
      const { docId, data } = get(state);
      if (docId === null || data === null) return;
      const current = modes.get(docId) ?? defaultViewMode(data);
      modes.set(docId, current === '2d' ? '3d' : '2d');
      prefs.update((n) => n + 1);
    },

    modeOf(docId) {
      return modes.get(docId) ?? null;
    },

    setMode(docId, mode) {
      modes.set(docId, mode);
      prefs.update((n) => n + 1);
    },

    channelOf(docId, data, cursorLine) {
      if (data.channels.length === 0) return null;
      if (chosenChannels.has(docId)) {
        const chosen = chosenChannels.get(docId) ?? null;
        if (chosen === null || chosen < data.channels.length) return chosen;
      }
      if (cursorLine !== null && deps.channelAt !== undefined) {
        let ref: { id: string; name: string } | null = null;
        try {
          ref = deps.channelAt(docId, cursorLine);
        } catch {
          ref = null;
        }
        const index = channelIndexOf(data.channels, ref);
        if (index >= 0) return index;
      }
      return 0;
    },

    setChannel(docId, channel) {
      chosenChannels.set(docId, channel);
      prefs.update((n) => n + 1);
    },

    dispose() {
      visible = false;
      detach();
      controls.update((c) => (c.caliper ? { ...c, caliper: false } : c));
    },
  };
}

// --- The real wiring ----------------------------------------------------------------------

/** The valid motion and limits blocks of the document's machine (as `app/scripts.ts` reads them). */
function machineBlocksOf(effective: EffectiveProfile): { motion?: MachineMotion; limits?: MachineLimits } {
  const id = effective.machine.id;
  const record = id === null ? undefined : appMachines.get(id);
  if (record === undefined) return {};
  const sets = { axes: effective.profile.addresses?.axes ?? [], angular: effective.profile.addresses?.angular ?? [] };
  const motion = motionBlock(record, 'machine', sets);
  const limits = limitsBlock(record, 'machine', sets);
  return {
    ...(motion.state === 'valid' ? { motion: motion.motion } : {}),
    ...(limits.state === 'valid' ? { limits: limits.limits } : {}),
  };
}

/** The channel set of the document, or nothing when there is none or it cannot be had. */
function channelSetOf(docId: DocId): ChannelSet | undefined {
  try {
    const set = appChannels.fresh(docId);
    return set.layout !== 'none' ? set : undefined;
  } catch {
    return undefined;
  }
}

/** The script context of the whole document (no selection, no parameters) and its text. */
function requestFor(docId: DocId): BackplotRequest {
  const doc = appDocs.get(docId);
  if (doc === undefined) throw new Error(t('backplot.noDocument'));
  let effective: EffectiveProfile;
  try {
    effective = appMachines.effective(docId);
  } catch {
    throw new Error(t('backplot.noProfile', { profile: doc.profileId }));
  }
  const lineCount = appEditor.getLineCount(docId);
  const context = buildContext({
    doc,
    profile: effective.profile,
    codes: effective.codes.codes,
    machine: effective.machine,
    channels: channelSetOf(docId),
    ...machineBlocksOf(effective),
    input: { scope: 'document', startLine: 1, endLine: Math.max(1, lineCount) },
    cursor: { line: 1, column: 1 },
    params: {},
  });
  return { context, text: appEditor.getText(docId) };
}

function schedule(fn: () => void, ms: number): Disposable {
  const handle = setTimeout(fn, ms);
  return () => clearTimeout(handle);
}

/** The application-wide backplot; the panel and `contrib/backplot.ts` use it. */
export const backplot: BackplotService = createBackplotService({
  docs: appDocs,
  editor: appEditor,
  request: requestFor,
  compute: backplotCompute,
  revisions: [appMachines.revision, appProfiles.revision],
  schedule,
  now: () => Date.now(),
  channelAt: (docId, line) => appChannels.channelAt(docId, line),
});
