// The hover provider's modal context (Phase 3 plan §6.5; P3a review CODE-7): the context is
// built only once the pointer is on a word the hover has something to say about, and never for
// a line the inspector would not read either. Driven with a fake model and a spy for the modal
// service, so "how often the index was asked" is counted instead of timed.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it, vi } from 'vitest';
import { loadCodeDb } from '$lib/core/codes/load';
import { resolveCodeDbFiles } from '$lib/core/codes/resolve';
import { hoverAt } from '$lib/core/codes/hoverText';
import { applyMachine, effectiveMachine } from '$lib/core/machines/effective';
import { ModalIndex } from '$lib/core/nc/modal';
import { compileProfile } from '$lib/core/profiles/compile';
import { validateProfile } from '$lib/core/profiles/validate';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { t } from '$lib/i18n';
import { MAX_INSPECT_LINE } from '$lib/app/inspectorService';
import { profileOf } from '../../../../tests/unit/helpers/profiles';
import { hoverInfoAtPosition, hoverTarget, type HoverView } from './hover';
import type { PaneSource } from '$lib/app/types';
import type * as MonacoApi from 'monaco-editor/esm/vs/editor/editor.api.js';

const DBS = resolveCodeDbFiles(BUILTIN_CODE_DB_JSON, (dialect, problem) => {
  throw new Error(`${dialect}: ${problem.path}: ${problem.message}`);
});

const base = profileOf('fanuc-gcode');
const machine = effectiveMachine(base, null, 'none', {});
const applied = applyMachine(base, machine);
const checked = validateProfile(applied.profile, { applied: true });
if (!checked.ok) throw new Error(checked.errors.join('; '));
const cp = compileProfile(checked.profile);
const db = loadCodeDb(DBS[applied.codes]);
const view: HoverView = { cp, db, docId: 'd1', profile: checked.profile, machine };

function fakeModel(lines: string[]): MonacoApi.editor.ITextModel {
  return {
    getLineCount: () => lines.length,
    getLineContent: (n: number) => lines[n - 1] ?? '',
  } as unknown as MonacoApi.editor.ITextModel;
}

/** A modal service spy that answers from a real, built index. */
function spy(lines: string[]) {
  const index = new ModalIndex(cp, db, { every: 3 });
  index.reset(lines.length, (n) => lines[n - 1] ?? '');
  while (!index.buildSome(1000)) {
    /* until built */
  }
  return { stateAfter: vi.fn((_id: string, n: number) => index.stateAfter(n)) };
}

const PROGRAM = ['O0001', 'G21 G90 G54', 'G0 X50 Y10', 'G1 X50. F200', 'M30'];

describe('the hover with the modal context', () => {
  it('adds the context for a word that has a hover, from the states before and after its block', () => {
    const states = spy(PROGRAM);
    const info = hoverInfoAtPosition(fakeModel(PROGRAM), { lineNumber: 4, column: 7 }, view, states);
    const plain = hoverAt(PROGRAM[3], 6, cp, db, t, undefined, {});
    expect(info).not.toBeNull();
    expect(states.stateAfter).toHaveBeenCalled();
    expect(info!.markdown.length).toBeGreaterThan(plain!.markdown.length);
    expect(info!.markdown.startsWith(plain!.markdown)).toBe(true);
  });

  it('CODE-7: asks the index nothing when the pointer rests on a space or a comment', () => {
    const lines = ['G0 X50 (a comment here)', 'G1  X1.'];
    const states = spy(lines);
    expect(hoverInfoAtPosition(fakeModel(lines), { lineNumber: 2, column: 4 }, view, states)).toBeNull();
    expect(hoverInfoAtPosition(fakeModel(lines), { lineNumber: 1, column: 12 }, view, states)).toBeNull();
    expect(states.stateAfter).not.toHaveBeenCalled();
  });

  it('CODE-7: a line longer than the inspector reads gets the Phase 2 hover and no context', () => {
    const long = 'G1 X1. Y2. F100 ' + 'X1.5 Y2.5 '.repeat(Math.ceil(MAX_INSPECT_LINE / 10) + 1);
    expect(long.length).toBeGreaterThan(MAX_INSPECT_LINE);
    const lines = ['G90 G54', long, 'G0 X0'];
    const states = spy(lines);
    const info = hoverInfoAtPosition(fakeModel(lines), { lineNumber: 2, column: 5 }, view, states);
    expect(info).toEqual(hoverAt(long, 4, cp, db, t, undefined, {}));
    expect(info).not.toBeNull();
    expect(states.stateAfter).not.toHaveBeenCalled();
  });

  it('CODE-7: a neighbour that long is read as empty, so the block stops at it', () => {
    const long = 'G1 ' + 'X1. '.repeat(MAX_INSPECT_LINE);
    const lines = ['G90 G54', long, 'G0 X0 Y1'];
    const states = spy(lines);
    const info = hoverInfoAtPosition(fakeModel(lines), { lineNumber: 3, column: 5 }, view, states);
    expect(info).not.toBeNull();
    expect(states.stateAfter).toHaveBeenCalled();
  });
});

// P4.22b (Phase 4 plan §5 P4e decision 11): a channel pane is a model of its own, mapped into its program.
describe('the hover of a channel pane', () => {
  // The program, and the pane of the channel that has its lines 4 and 5: `O0001` (the header) and the two lines.
  const PROGRAM_LINES = ['O0001', 'G21 G90 G54', 'G0 X50 Y10', 'G1 X50. F200', 'M30'];
  const PANE_LINES = ['O0001', 'G1 X50. F200', 'M30'];
  const DOC_LINE = [1, 4, 5];
  const pane = (model: object): PaneSource => ({
    docId: 'd1',
    channelId: '2',
    model: () => model as never,
    docLine: (n) => DOC_LINE[n - 1],
    paneLine: (n) => (DOC_LINE.includes(n) ? DOC_LINE.indexOf(n) + 1 : null),
  });

  it('reads the program’s line the pane line shows, with the program’s document and modal states', () => {
    const paneModel = fakeModel(PANE_LINES);
    const program = fakeModel(PROGRAM_LINES);
    const target = hoverTarget(paneModel, { lineNumber: 2, column: 7 }, (m) => (m === paneModel ? pane(m) : undefined), (id) => (id === 'd1' ? program : undefined));
    expect(target).toEqual({ model: program, position: { lineNumber: 4, column: 7 }, docId: 'd1' });

    // The modal states are asked in the program's own line numbers, around the program's block.
    const states = spy(PROGRAM_LINES);
    const info = hoverInfoAtPosition(target.model, target.position, { ...view, docId: target.docId }, states);
    const asked = states.stateAfter.mock.calls.map(([, line]) => line);
    expect(asked).toEqual([3, 4]);
    expect(info).toEqual(hoverInfoAtPosition(program, { lineNumber: 4, column: 7 }, view, spy(PROGRAM_LINES)));
    expect(info).not.toBeNull();
  });

  it('is richer than the pane model read on its own, which has no document behind it', () => {
    const paneModel = fakeModel(PANE_LINES);
    const alone = hoverInfoAtPosition(paneModel, { lineNumber: 2, column: 7 }, { cp, db, docId: null });
    const mapped = hoverInfoAtPosition(fakeModel(PROGRAM_LINES), { lineNumber: 4, column: 7 }, view, spy(PROGRAM_LINES));
    expect(alone).not.toBeNull();
    expect(mapped!.markdown.length).toBeGreaterThan(alone!.markdown.length);
  });

  it('reads any other model as it is, and a pane line the mapping cannot answer', () => {
    const plain = fakeModel(PROGRAM_LINES);
    expect(hoverTarget(plain, { lineNumber: 2, column: 3 }, () => undefined)).toEqual({ model: plain, position: { lineNumber: 2, column: 3 }, docId: null });
    const paneModel = fakeModel(PANE_LINES);
    const throwing: PaneSource = { ...pane(paneModel), docLine: () => { throw new RangeError('outside'); } };
    expect(hoverTarget(paneModel, { lineNumber: 9, column: 1 }, () => throwing, () => fakeModel(PROGRAM_LINES))).toEqual({ model: paneModel, position: { lineNumber: 9, column: 1 }, docId: null });
    // A program that is gone.
    expect(hoverTarget(paneModel, { lineNumber: 2, column: 1 }, () => pane(paneModel), () => undefined)).toEqual({ model: paneModel, position: { lineNumber: 2, column: 1 }, docId: null });
  });
});


// T139: the hover's parameter table ran its columns together ("… (G99 returns here)2.") and was
// cut short at the hover's height. The styles ship with the provider (`../hover.css`).
describe("the hover's parameter table styles (T139)", () => {
  const read = (path: string) => readFileSync(fileURLToPath(new URL(path, import.meta.url)), 'utf8');
  const css = read('../hover.css');
  const rules = [...css.replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({
    selectors: m[1].split(',').map((s) => s.trim()),
    body: m[2],
  }));
  const ruleFor = (selector: string) =>
    rules
      .filter((r) => r.selectors.includes(selector))
      .map((r) => r.body)
      .join('\n');

  it('is imported by the hover provider, so the hover carries its own styles', () => {
    expect(read('./hover.ts')).toContain("import '../hover.css';");
  });

  it('touches the hover markdown only, and colours it with the theme tokens', () => {
    expect(rules.length).toBeGreaterThan(0);
    for (const rule of rules) for (const selector of rule.selectors) expect(selector.startsWith('.monaco-hover .markdown-hover ')).toBe(true);
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(/i);
  });

  it('puts a gap between the columns and keeps the word and the written value on one line', () => {
    const cell = ruleFor('.monaco-hover .markdown-hover td');
    const padding = /padding:\s*(\S+)\s+(\S+)/.exec(cell);
    expect(padding, cell).not.toBeNull();
    expect(parseFloat(padding![2])).toBeGreaterThanOrEqual(8);
    expect(ruleFor('.monaco-hover .markdown-hover td:first-child')).toContain('white-space: nowrap');
    expect(ruleFor('.monaco-hover .markdown-hover td:last-child')).toContain('white-space: nowrap');
  });

  it('keeps the rows compact: no paragraph margins in a cell and a tight line height', () => {
    expect(ruleFor('.monaco-hover .markdown-hover td p')).toContain('margin: 0');
    const lineHeight = /line-height:\s*([\d.]+)/.exec(ruleFor('.monaco-hover .markdown-hover table'));
    expect(lineHeight).not.toBeNull();
    expect(parseFloat(lineHeight![1])).toBeLessThan(1.5); // Monaco's hover uses 1.5em
  });
});

// 5d-54: the ISO part of a Sinumerik program is not explained as Siemens code.
describe('the hover in the ISO part of a Sinumerik program', () => {
  const sinumerik: HoverView = { cp: compileProfile(profileOf('sinumerik-mill')), db: loadCodeDb(DBS['sinumerik']), docId: null };
  const LINES = ['G17 G54', 'G291', 'N10 G81 X1. (G81 ; HOLE) Z-5.', 'G290', 'CYCLE81(10,0,2,-5)', 'M30'];
  const at = (lines: string[], lineNumber: number, column: number) => {
    const model = { ...fakeModel(lines), getVersionId: () => 1, getLinesContent: () => lines } as MonacoApi.editor.ITextModel;
    return hoverInfoAtPosition(model, { lineNumber, column }, sinumerik);
  };

  it('says in one sentence that the line is not explained, and why', () => {
    expect(at(LINES, 3, 5)).toEqual({ markdown: 'This line is in the ISO part behind G291 in line 2\\. gEdit does not explain it\\.', start: 4, end: 7 });
    expect(at(LINES, 3, 27)?.markdown).toContain('ISO part');
    // The comment, the switches and the Siemens part are as they were.
    expect(at(LINES, 3, 15)).toBeNull();
    for (const [line, column] of [[2, 2], [4, 2], [5, 2]]) expect(at(LINES, line, column)?.markdown, `line ${line}`).not.toContain('gEdit does not explain');
  });

  it('names the G290 below a part at the start of the program', () => {
    expect(at(['G0 X1. (START)', 'G290', 'M30'], 1, 2)?.markdown).toContain('above G290 in line 2');
  });
});
