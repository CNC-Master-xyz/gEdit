// The link of a tape row to its line (docs/planning/calculator.md): the line a word was sent from
// is found again after edits above it, as a bookmark is. Owner: Program link.
//
// As for the bookmarks, **Monaco's decorations are the storage**: a link is an invisible
// decoration on its line, and `lines` reads the ranges back out of the models. A document whose
// model is gone or was replaced has no links any more; the tape keeps the value and loses the way
// back. Nothing listens while nobody reads `lines`, so typing costs nothing then.
//
// A reload replaces the whole text, and a decoration keeps its line NUMBER through that, whatever
// is on that line afterwards. So each link is checked around a `replaceAll`: it stays when its line
// reads the same and is still the same one of the lines that read like that, and is dropped
// otherwise. A link that is gone is better than one that goes to another line.

import { readable, type Readable } from 'svelte/store';
import type * as MonacoApi from 'monaco-editor/esm/vs/editor/editor.api.js';
import type { Disposable, DocId, DocumentStore, EditorService } from '$lib/app/types';

export interface LineLinkDeps {
  editor: Pick<EditorService, 'model' | 'onDidChangeContent' | 'onDidCreateModel'> & Partial<Pick<EditorService, 'onWillReplaceAll'>>;
  docs: Pick<DocumentStore, 'get' | 'list'>;
}

export interface LineLinks {
  /** A link to `line` (1-based) of the document, or null when it has no model or no such line. */
  add(docId: DocId, line: number): string | null;
  /** Where the link stands now, or null when it is gone. */
  lineOf(linkId: string): number | null;
  /** By link id. Follows edits while someone subscribes. */
  readonly lines: Readable<ReadonlyMap<string, number>>;
  /** Drops every link that is not in `ids`. */
  keep(ids: ReadonlySet<string>): void;
}

/** `TrackedRangeStickiness.NeverGrowsWhenTypingAtEdges`; the enum itself would load Monaco. */
const NEVER_GROWS = 1 as MonacoApi.editor.TrackedRangeStickiness;

const OPTIONS: MonacoApi.editor.IModelDecorationOptions = { isWholeLine: true, stickiness: NEVER_GROWS };

interface Link {
  docId: DocId;
  model: MonacoApi.editor.ITextModel;
  decoration: string;
}

function same(a: ReadonlyMap<string, number>, b: ReadonlyMap<string, number>): boolean {
  return a.size === b.size && [...a].every(([id, line]) => b.get(id) === line);
}

/** What line `line` reads, and how many lines above it read the same. */
function markOf(model: MonacoApi.editor.ITextModel, line: number): { text: string; before: number } {
  const text = model.getLineContent(line);
  let before = 0;
  for (let n = 1; n < line; n++) if (model.getLineContent(n) === text) before += 1;
  return { text, before };
}

export function createLineLinks(deps: LineLinkDeps): LineLinks {
  const links = new Map<string, Link>();
  /** Set while someone reads `lines`. */
  let publish: (() => void) | null = null;
  let last = 0;

  function drop(id: string, link: Link): void {
    links.delete(id);
    if (deps.editor.model(link.docId) === link.model) link.model.deltaDecorations([link.decoration], []);
  }

  /** Notes what the links of a document stand on, and drops those a replacement of its text changed. */
  function checkAcross(docId: DocId): (() => void) | void {
    const marks = [...links].flatMap(([id, link]) => {
      const line = link.docId === docId ? lineOf(id) : null;
      return line === null ? [] : [{ id, link, ...markOf(link.model, line) }];
    });
    if (marks.length === 0) return;
    return () => {
      for (const { id, link, text, before } of marks) {
        const line = lineOf(id);
        const now = line === null ? null : markOf(link.model, line);
        if (now === null || now.text !== text || now.before !== before) drop(id, link);
      }
      publish?.();
    };
  }

  /** Set with the first link; the links live as long as the app, and so does this. */
  let watching = false;

  function lineOf(linkId: string): number | null {
    const link = links.get(linkId);
    if (link === undefined) return null;
    if (deps.docs.get(link.docId) === undefined || deps.editor.model(link.docId) !== link.model) {
      links.delete(linkId);
      return null;
    }
    return link.model.getDecorationRange(link.decoration)?.startLineNumber ?? null;
  }

  function read(): Map<string, number> {
    const out = new Map<string, number>();
    for (const id of [...links.keys()]) {
      const line = lineOf(id);
      if (line !== null) out.set(id, line);
    }
    return out;
  }

  const lines = readable<ReadonlyMap<string, number>>(new Map(), (set) => {
    let shown: ReadonlyMap<string, number> = read();
    set(shown);
    publish = () => {
      const next = read();
      if (same(shown, next)) return;
      shown = next;
      set(next);
    };
    const refresh = (): void => publish?.();
    const stops: Disposable[] = [
      deps.editor.onDidChangeContent((docId) => {
        if ([...links.values()].some((link) => link.docId === docId)) refresh();
      }),
      deps.editor.onDidCreateModel(refresh),
      deps.docs.list.subscribe(refresh),
    ];
    return () => {
      publish = null;
      for (const stop of stops) stop();
    };
  });

  return {
    add(docId, line) {
      const model = deps.editor.model(docId);
      if (model === undefined || deps.docs.get(docId) === undefined || line < 1 || line > model.getLineCount()) return null;
      const range = { startLineNumber: line, startColumn: 1, endLineNumber: line, endColumn: 1 };
      const [decoration] = model.deltaDecorations([], [{ range, options: OPTIONS }]);
      if (decoration === undefined) return null;
      if (!watching) {
        watching = true;
        deps.editor.onWillReplaceAll?.(checkAcross);
      }
      const id = `link${(last += 1)}`;
      links.set(id, { docId, model, decoration });
      publish?.();
      return id;
    },
    lineOf,
    lines,
    keep(ids) {
      for (const [id, link] of [...links]) if (!ids.has(id)) drop(id, link);
      publish?.();
    },
  };
}
