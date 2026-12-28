// An open program for the tests of the calculator's program link: Monaco's own text model (headless), the real
// modal index behind a fake service, a fake editor around both, and a tape that keeps what it is given.

import { get, writable } from 'svelte/store';
import type { CalculatorContextDeps } from '$lib/app/calculatorContext';
import type { ContentChange, CursorInfo, DocMeta, SelectionRange } from '$lib/app/types';
import { DEFAULT_ROUNDING, type TapeEntry, type TapeRow, type TapeValueRow } from '$lib/core/calculator/types';
import type { EffectiveProfile, MachineLimits, MachineParams } from '$lib/core/machines/types';
import { ModalIndex } from '$lib/core/nc/modal';
import { applyLinesTo } from '$lib/monaco/applyLines';
import { realModel } from '$lib/monaco/realModel';
import { viewOf } from './inspectView';

export interface RigOptions {
  text: string;
  profile?: string;
  /** Parameters of a machine; absent: no machine. */
  params?: Partial<MachineParams>;
  limits?: MachineLimits;
  path?: string | null;
  readOnly?: boolean;
}

export function calculatorRig(o: RigOptions) {
  const view = viewOf(o.profile ?? 'fanuc-gcode', o.params === undefined ? null : { name: 'Mill 1', params: o.params });
  const effective: EffectiveProfile = { profile: view.profile, cp: view.cp, codes: view.db, machine: view.machine };
  const model = realModel(o.text);
  const doc = { id: 'd1', title: 'Test.nc', path: o.path ?? null, readOnly: o.readOnly ?? false } as DocMeta;
  const open = writable<DocMeta[]>([doc]);
  const cursors = new Set<(c: CursorInfo) => void>();
  const contents = new Set<(id: string, c: ContentChange) => void>();
  const changed = writable(0);
  let revision = 1;
  let version = model.getAlternativeVersionId();
  let index: ModalIndex | null = null;

  /** The index is built again for every text: the rig is about the calculator, not about the index. */
  const states = (): ModalIndex => {
    if (index !== null) return index;
    index = new ModalIndex(view.cp, view.db, { every: 3 });
    index.reset(model.getLineCount(), (n) => model.getLineContent(n));
    while (!index.buildSome(1000)) {
      /* until built */
    }
    return index;
  };
  const listen =
    <T>(set: Set<T>) =>
    (cb: T) => {
      set.add(cb);
      return () => void set.delete(cb);
    };

  const rig = {
    model,
    doc,
    view,
    /** False: the state is still being worked out. */
    ready: true,
    cursor: { line: 1, column: 1, selectedChars: 0, selections: 1 } as CursorInfo,
    selection: null as SelectionRange | null,
    statuses: [] as string[],
    /** The messages said as warnings. */
    warnings: [] as string[],
    reveals: [] as { docId: string; line: number }[],
    frames: [] as (() => void)[],
    listeners: { cursors, contents },
    text: () => model.getValue(),
    /** Tells the listeners of an edit that was made on the model. */
    edited(): void {
      if (model.getAlternativeVersionId() === version) return;
      version = model.getAlternativeVersionId();
      index = null;
      revision++;
      for (const cb of [...contents]) cb('d1', { startLine: 1, endLineOld: 1, endLineNew: 1, flush: false, versionId: version });
      changed.update((n) => n + 1);
    },
    insertLine(before: number, text: string): void {
      const range = { startLineNumber: before, startColumn: 1, endLineNumber: before, endColumn: 1 };
      model.pushEditOperations(null, [{ range, text: `${text}\n` }], () => null);
      rig.edited();
    },
    moveTo(line: number, column = 1): void {
      rig.cursor = { ...rig.cursor, line, column };
      for (const cb of [...cursors]) cb(rig.cursor);
    },
    /** Selects `part` on `line`; `lines` more lines whole when it holds line breaks. */
    select(line: number, part: string): void {
      const lines = part.split('\n');
      const at = model.getLineContent(line).indexOf(lines[0]);
      if (at < 0) throw new Error(`"${part}" is not in line ${line}`);
      const endLine = line + lines.length - 1;
      const endColumn = (lines.length === 1 ? at : 0) + lines[lines.length - 1].length + 1;
      rig.selection = { docId: 'd1', startLine: line, startColumn: at + 1, endLine, endColumn, text: part, selections: 1 };
      rig.cursor = { line: endLine, column: endColumn, selectedChars: part.length, selections: 1 };
    },
    flush(): void {
      for (const fn of rig.frames.splice(0)) fn();
    },
    close(): void {
      open.set([]);
    },
    docs: {
      getActiveId: () => (get(open).length > 0 ? 'd1' : null),
      get: (id: string) => get(open).find((d) => d.id === id),
      list: { subscribe: open.subscribe },
    },
    editor: {
      getLineCount: () => model.getLineCount(),
      getLines: (_id: string, start: number, end: number) =>
        Array.from({ length: end - start + 1 }, (_, i) => model.getLineContent(start + i)),
      cursor: () => rig.cursor,
      selectionRange: () => rig.selection,
      reveal: (docId: string, line: number) => void rig.reveals.push({ docId, line }),
      model: (id: string) => (id === 'd1' && get(open).length > 0 ? (model as never) : undefined),
      onDidChangeCursor: listen(cursors),
      onDidChangeContent: listen(contents),
      onDidActivate: () => () => {},
      onDidCreateModel: () => () => {},
    },
    effective: () => effective,
    modal: {
      stateAfter: (_id: string, line: number) => (rig.ready ? states().stateAfter(line) : null),
      changed: { subscribe: changed.subscribe },
      revisionOf: () => revision,
    },
    applyLines(_id: string, start: number, end: number, lines: string[]) {
      const result = applyLinesTo(model as never, start, end, lines);
      rig.edited();
      return result;
    },
    status: {
      show: (text: string, o?: { warning?: boolean }) => {
        rig.statuses.push(text);
        if (o?.warning === true) rig.warnings.push(text);
      },
    },
    contextDeps(): CalculatorContextDeps {
      return {
        docs: rig.docs,
        editor: rig.editor,
        effective: rig.effective,
        modal: rig.modal,
        limits: () => o.limits,
        revisions: [open],
        frame: (fn) => {
          rig.frames.push(fn);
          return () => void rig.frames.splice(0);
        },
      };
    },
  };
  return rig;
}

/** The tape and the input line, as the program link uses them. */
export function tapeRig() {
  const tape = writable<readonly TapeRow[]>([]);
  const current = writable<TapeValueRow | null>(null);
  let id = 0;
  return {
    input: '',
    rows: () => get(tape),
    clear: () => tape.set([]),
    tape: { subscribe: tape.subscribe },
    current,
    rounding: writable(DEFAULT_ROUNDING),
    setInput(text: string): void {
      this.input = text;
    },
    add(entries: readonly TapeEntry[]): TapeRow[] {
      const rows = entries.map((entry) => ({ ...entry, id: ++id, ...(entry.type === 'value' ? { name: `v${id}` } : {}) }) as TapeRow);
      tape.update((old) => [...old, ...rows]);
      return rows;
    },
  };
}
