// Between the program and the calculator: the selection to the tape, a result back into the
// program, the state at the cursor into the open card (docs/planning/calculator.md, "Build plan of
// step 1"). Owner: Program link.
//
// What a word is worth and how a number is written is decided in `core/calculator/selection.ts` and
// `write.ts`; this file finds the document and the selection, applies one changed line as one undo
// step (`applyLines`), and says in the status bar why something was refused. Nothing is changed or
// put on the tape before every check has passed.

import { get } from 'svelte/store';
import { calculator as appCalculator } from '$lib/app/calculator';
import { calculatorCards as appCards } from '$lib/app/calculatorCards';
import { calculatorContext as appContext, programSource, type ProgramSourceDeps } from '$lib/app/calculatorContext';
import { modal as appModal } from '$lib/app/modalService';
import { status as appStatus } from '$lib/app/status';
import { issueMsg } from '$lib/core/calculator/issues';
import { readSelection, toTextSelection, type ProgramSource, type TextSelection } from '$lib/core/calculator/selection';
import {
  CALCULATOR_PAGE_ID,
  CALCULATOR_PANEL_ID,
  type CalcIssue,
  type CalcUnits,
  type CalculatorContextService,
  type CalculatorLinkService,
  type CalculatorService,
  type CardSessionService,
  type DecimalText,
  type LinkOutcome,
  type ModalQuantity,
  type TapeEntry,
  type TapeRow,
  type TapeValueRow,
} from '$lib/core/calculator/types';
import { planCalculate, planInsert, planReplace, type LineWrite } from '$lib/core/calculator/write';
import { isNcDocumentPath } from '$lib/core/profiles/ncDocument';
import { t as translate } from '$lib/i18n';
import { applyLines as applyLinesToModel } from '$lib/monaco/applyLines';
import { editor as appEditor } from '$lib/monaco/editorService';
import { createLineLinks, type LineLinks } from '$lib/monaco/lineLinks';
import { docs as appDocs } from '$lib/stores/documents';
import { layout as appLayout } from '$lib/stores/layout';
import { machines as appMachines } from '$lib/stores/machines';
import { pages as appPages } from '$lib/stores/pages';
import type { DocId, DocMeta, DocumentStore, EditorService, SelectionRange, StatusService, Translate } from '$lib/app/types';

export interface CalculatorLinkDeps extends ProgramSourceDeps {
  docs: Pick<DocumentStore, 'getActiveId' | 'get'>;
  editor: Pick<EditorService, 'getLineCount' | 'getLines' | 'cursor' | 'selectionRange' | 'reveal'>;
  calculator: Pick<CalculatorService, 'add' | 'setInput' | 'current' | 'rounding' | 'tape'>;
  cards: Pick<CardSessionService, 'session' | 'fill'>;
  context: Pick<CalculatorContextService, 'now'>;
  links: LineLinks;
  /** Shows the calculator when neither its panel nor its page is on show; with `page`, the page, which has the cards. */
  showCalculator(o?: { page: true }): void;
  /** `monaco/applyLines.ts`: replaces lines as one undo step. */
  applyLines(id: DocId, startLine: number, endLine: number, newLines: string[]): { changedLines: number; locked?: true };
  status: Pick<StatusService, 'show'>;
  t: Translate;
}

type Program = { ok: true; docId: DocId; doc: DocMeta; source: ProgramSource } | { ok: false; issue: CalcIssue };

const OK: LinkOutcome = { ok: true };

export function createCalculatorLink(deps: CalculatorLinkDeps): CalculatorLinkService {
  const text = (issue: CalcIssue): string => {
    const msg = issueMsg(issue);
    return deps.t(msg.key, msg.params);
  };

  /** Says why in the status bar, and answers it. */
  function refuse(issue: CalcIssue): LinkOutcome {
    deps.status.show(text(issue), { error: true });
    return { ok: false, issue };
  }

  /** The active document, when it is an NC program. */
  function program(): Program {
    const docId = deps.docs.getActiveId();
    const doc = docId === null ? undefined : deps.docs.get(docId);
    if (docId === null || doc === undefined) return { ok: false, issue: { reason: 'noDocument' } };
    if (!isNcDocumentPath(doc.path)) return { ok: false, issue: { reason: 'notProgram' } };
    const source = programSource(deps, docId);
    return source === null ? { ok: false, issue: { reason: 'stateNotReady' } } : { ok: true, docId, doc, source };
  }

  function selectionIn(docId: DocId): { ok: true; selection: TextSelection } | { ok: false; issue: CalcIssue } {
    const range: SelectionRange | null = deps.editor.selectionRange();
    if (range === null || range.docId !== docId) return { ok: false, issue: { reason: 'noSelection' } };
    return toTextSelection(range);
  }

  // -- from the program ------------------------------------------------------------------

  /** Links whose row has left the tape go with it. */
  let pruning = false;
  function pruneLinks(): void {
    if (pruning) return;
    pruning = true;
    deps.calculator.tape.subscribe((rows) => {
      deps.links.keep(new Set(rows.flatMap((row) => (row.source.kind === 'document' && row.source.linkId !== null ? [row.source.linkId] : []))));
    });
  }

  function sendSelection(): LinkOutcome {
    const at = program();
    if (!at.ok) return refuse(at.issue);
    const { docId, doc, source } = at;
    const picked = selectionIn(docId);
    if (!picked.ok) return refuse(picked.issue);
    const reading = readSelection(source, picked.selection);
    if (reading.kind === 'refused') return refuse(reading.issue);
    if (reading.kind === 'arithmetic') {
      deps.calculator.setInput(reading.text);
      deps.showCalculator();
      return OK;
    }

    pruneLinks();
    const linkIds = new Map<number, string | null>();
    const sourceAt = (line: number) => {
      if (!linkIds.has(line)) linkIds.set(line, deps.links.add(docId, line));
      return { kind: 'document' as const, docId, title: doc.title, line, linkId: linkIds.get(line) ?? null };
    };
    const rows: { line: number; start: number; entry: () => TapeEntry }[] = [
      ...reading.values.map((program) => ({
        line: program.line,
        start: program.start,
        entry: (): TapeEntry => ({
          type: 'value',
          value: program.value,
          unit: program.unit,
          source: { ...sourceAt(program.line), program },
          decimals: program.value.split('.')[1]?.length ?? 0,
        }),
      })),
      ...reading.skipped.map(({ written, line, start, issue }) => ({
        line,
        start,
        entry: (): TapeEntry => ({ type: 'note', written, issue, source: sourceAt(line) }),
      })),
    ];
    rows.sort((a, b) => a.line - b.line || a.start - b.start);
    deps.calculator.add(rows.map((row) => row.entry()));
    deps.showCalculator();
    return OK;
  }

  function useState(): LinkOutcome {
    const at = program();
    if (!at.ok) return refuse(at.issue);
    const { card, units, result } = get(deps.cards.session);
    if (card === null) return refuse({ reason: 'noCard' });
    const { state } = deps.context.now();
    if (!state.ready) return refuse({ reason: 'stateNotReady' });
    const values: Partial<Record<ModalQuantity, DecimalText>> = {};
    for (const [quantity, value] of Object.entries(state.values)) values[quantity as ModalQuantity] = value.value;
    const labels = (ids: readonly string[]): string => card.fields.flatMap((f) => (ids.includes(f.id) ? [f.label] : [])).join(', ');
    const { filled, emptied, otherUnits } = deps.cards.fill(values);
    // A card is told why the speed or the feed in force cannot be taken when it has a field for one.
    // The result field takes none: on a card that was filled, that is no news.
    const takers = card.fields.filter((f) => f.state !== undefined && (filled.length === 0 || f.id !== result));
    const why: CalcIssue[] = state.issues.filter(({ of }) => takers.some((f) => (f.state?.startsWith('feed') ? 'feed' : 'speed') === of));
    if (otherUnits.length > 0) {
      const name = (u: CalcUnits): string => deps.t(`calculatorCards.units.${u}`);
      why.push({ reason: 'cardUnits', params: { fields: labels(otherUnits), card: name(units), program: name(units === 'mm' ? 'inch' : 'mm') } });
    }
    if (filled.length === 0) return refuse(why[0] ?? { reason: 'nothingToFill' });
    // The card is on the page: a fill from the ribbon or the palette has to be seen.
    deps.showCalculator({ page: true });
    const left = why.map(text);
    if (emptied.length > 0) left.push(deps.t('calculatorLink.stateEmptied', { fields: labels(emptied) }));
    if (left.length > 0) deps.status.show(left.join(' '), { warning: true });
    return OK;
  }

  // -- into the program ------------------------------------------------------------------

  /** Checks the document, plans the new line and writes it as one undo step. */
  function write(plan: (at: Extract<Program, { ok: true }>) => LineWrite): LinkOutcome {
    const at = program();
    if (!at.ok) return refuse(at.issue);
    const { docId, doc } = at;
    if (doc.readOnly) return refuse({ reason: 'readOnly', params: { name: doc.title } });
    const planned = plan(at);
    if (!planned.ok) return refuse(planned.issue);
    const now = deps.editor.getLines(docId, planned.line, planned.line)[0] ?? '';
    if (now === planned.text) return OK;
    // The whole line is replaced, so it has to be the line the new one was made from.
    if (now !== at.source.text.getLine(planned.line)) return refuse({ reason: 'changed' });
    const written = deps.applyLines(docId, planned.line, planned.line, [planned.text]);
    if (written.locked === true) return refuse({ reason: 'readOnly', params: { name: doc.title } });
    return written.changedLines === 0 ? refuse({ reason: 'changed' }) : OK;
  }

  const rowOf = (row: TapeValueRow | undefined): TapeValueRow | null => row ?? get(deps.calculator.current);

  function insert(given?: TapeValueRow, o?: { asWord?: boolean }): LinkOutcome {
    return write(({ source }) => {
      const row = rowOf(given);
      if (row === null) return { ok: false, issue: { reason: 'noResult' } };
      const cursor = deps.editor.cursor();
      if (cursor === null) return { ok: false, issue: { reason: 'noDocument' } };
      if (cursor.selections > 1) return { ok: false, issue: { reason: 'severalSelections' } };
      const result = { row, rounding: get(deps.calculator.rounding) };
      return planInsert(source, { line: cursor.line, offset: cursor.column - 1 }, result, o?.asWord === true);
    });
  }

  function replace(given?: TapeValueRow, o?: { asWord?: boolean }): LinkOutcome {
    return write(({ source, docId }) => {
      const row = rowOf(given);
      if (row === null) return { ok: false, issue: { reason: 'noResult' } };
      const picked = selectionIn(docId);
      if (!picked.ok) return picked;
      return planReplace(source, picked.selection, { row, rounding: get(deps.calculator.rounding) }, o?.asWord === true);
    });
  }

  function calculateSelection(): LinkOutcome {
    return write(({ source, docId }) => {
      const picked = selectionIn(docId);
      return picked.ok ? planCalculate(source, picked.selection, get(deps.calculator.rounding), text) : picked;
    });
  }

  return {
    sendSelection,
    insert,
    replace,
    calculateSelection,
    useState,
    lines: deps.links.lines,
    goTo(row: TapeRow) {
      if (row.source.kind !== 'document' || row.source.linkId === null) return false;
      const line = deps.links.lineOf(row.source.linkId);
      if (line === null) return false;
      deps.editor.reveal(row.source.docId, line);
      return true;
    },
  };
}

/** The panel, unless the calculator is in view already, or the page. The focus stays where it is. */
export function showCalculator(o?: { page: true }): void {
  if (o?.page) return void appPages.show(CALCULATOR_PAGE_ID);
  if (appPages.getActiveId() === CALCULATOR_PAGE_ID) return;
  const { right } = get(appLayout.state);
  if (!right.visible || right.active !== CALCULATOR_PANEL_ID) appLayout.show(CALCULATOR_PANEL_ID);
}

export const calculatorLink: CalculatorLinkService = createCalculatorLink({
  docs: appDocs,
  editor: appEditor,
  effective: (id) => appMachines.effective(id),
  modal: appModal,
  calculator: appCalculator,
  cards: appCards,
  context: appContext,
  links: createLineLinks({ editor: appEditor, docs: appDocs }),
  showCalculator,
  applyLines: applyLinesToModel,
  status: appStatus,
  t: translate,
});
