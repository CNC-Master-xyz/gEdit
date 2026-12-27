// The link of a tape row to its line, on Monaco's own text model. The program lines were written for this test.

import { get } from 'svelte/store';
import { describe, expect, it } from 'vitest';
import { calculatorRig } from '../../../tests/unit/helpers/calculatorRig';
import { createLineLinks } from './lineLinks';

function open(text = 'G21 G90\nG1 X50. F200\nM30') {
  const rig = calculatorRig({ text });
  const replacing = new Set<(id: string) => (() => void) | void>();
  const editor = {
    ...rig.editor,
    onWillReplaceAll: (cb: (id: string) => (() => void) | void) => (replacing.add(cb), () => void replacing.delete(cb)),
  };
  /** A reload, as the editor service does one: the whole text in one edit (its own test has the calls). */
  const reload = (next: string): void => {
    const after = [...replacing].map((cb) => cb('d1'));
    const end = rig.model.getLineCount();
    const range = { startLineNumber: 1, startColumn: 1, endLineNumber: end, endColumn: rig.model.getLineMaxColumn(end) };
    rig.model.pushEditOperations(null, [{ range, text: next }], () => null);
    rig.edited();
    for (const done of after) done?.();
  };
  return { rig, reload, links: createLineLinks({ editor, docs: rig.docs }) };
}

describe('line links', () => {
  it('follows its line when lines are added above it', () => {
    const { rig, links } = open();
    const id = links.add('d1', 2)!;
    const seen: (number | undefined)[] = [];
    const stop = links.lines.subscribe((lines) => seen.push(lines.get(id)));
    rig.insertLine(1, '(NOTE)');
    rig.insertLine(4, 'M9');
    expect(seen).toEqual([2, 3]);
    expect(links.lineOf(id)).toBe(3);
    stop();
  });

  it('is gone with the document', () => {
    const { rig, links } = open();
    const id = links.add('d1', 2)!;
    const stop = links.lines.subscribe(() => {});
    rig.close();
    expect(get(links.lines).size).toBe(0);
    expect(links.lineOf(id)).toBeNull();
    stop();
  });

  it('has none for a line or a document that is not there', () => {
    const { links } = open();
    expect(links.add('d1', 9)).toBeNull();
    expect(links.add('d2', 1)).toBeNull();
  });

  it('keeps the links it is told to, and takes the others off the text', () => {
    const { rig, links } = open();
    const a = links.add('d1', 1)!;
    const b = links.add('d1', 2)!;
    links.keep(new Set([b]));
    expect([links.lineOf(a), links.lineOf(b)]).toEqual([null, 2]);
    expect((rig.model as unknown as { getAllDecorations(): unknown[] }).getAllDecorations()).toHaveLength(1);
  });

  it('listens to nothing while nobody reads the lines', () => {
    const { rig, links } = open();
    links.add('d1', 2);
    expect(rig.listeners.contents.size).toBe(0);
    const stop = links.lines.subscribe(() => {});
    expect(rig.listeners.contents.size).toBe(1);
    stop();
    expect(rig.listeners.contents.size).toBe(0);
  });
});

// A decoration keeps its line number through a replacement of the whole text.
describe('a line link across a reload', () => {
  const PROGRAM = 'G21 G90\nG1 X50. F200\nM30';

  it('stays where its line is as it was', () => {
    const { links, reload } = open();
    const id = links.add('d1', 2)!;
    reload('G21 G90\nG1 X50. F200\nM9\nM30');
    expect(links.lineOf(id)).toBe(2);
  });

  it.each([
    ['a line was added above it', `(NEW)\n${PROGRAM}`],
    ['the line was changed', 'G21 G90\nG1 X55. F200\nM30'],
    ['the program got shorter', 'M30'],
  ])('is gone when %s, also for the reader of the lines', (_what, next) => {
    const { rig, links, reload } = open();
    const id = links.add('d1', 2)!;
    const stop = links.lines.subscribe(() => {});
    reload(next);
    expect(links.lineOf(id)).toBeNull();
    expect(get(links.lines).has(id)).toBe(false);
    expect((rig.model as unknown as { getAllDecorations(): unknown[] }).getAllDecorations()).toHaveLength(0);
    stop();
  });

  it('is gone when another line that reads the same has taken its number', () => {
    const { links, reload } = open('G0 Z100\nG0 Z100\nG0 Z100\nM30');
    const id = links.add('d1', 2)!;
    reload('(NEW)\nG0 Z100\nG0 Z100\nG0 Z100\nM30');
    expect(links.lineOf(id)).toBeNull();
  });
});
