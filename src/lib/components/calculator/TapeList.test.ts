// The tape with fakes of the calculator and the program link: a row's name, value and source, how a
// program's value was read, the link to its line, a word that was not taken, and the panel's cut.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { render } from 'svelte/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ProgramValue, TapeRow, TapeSource, TapeValueRow } from '$lib/core/calculator/types';

const fake = vi.hoisted(() => ({
  tape: null as unknown as import('svelte/store').Writable<readonly unknown[]>,
  current: null as unknown as import('svelte/store').Writable<unknown>,
  lines: null as unknown as import('svelte/store').Writable<ReadonlyMap<string, number>>,
}));

vi.mock('$lib/app/calculator', async () => {
  const { writable } = await import('svelte/store');
  fake.tape = writable<readonly unknown[]>([]);
  fake.current = writable(null);
  return { calculator: { tape: fake.tape, current: fake.current, select: () => {} } };
});
vi.mock('$lib/app/calculatorLink', async () => {
  const { writable } = await import('svelte/store');
  fake.lines = writable(new Map());
  return { calculatorLink: { lines: fake.lines, goTo: () => true } };
});

const { default: TapeList, shownValue, readingText, sourceOf, lastRows, showNewest } = await import('./TapeList.svelte');

const typed = (id: number, value: string, over: Partial<TapeValueRow> = {}): TapeValueRow => ({
  type: 'value',
  id,
  name: `r${id}`,
  value,
  unit: null,
  source: { kind: 'typed', text: `${value}*1` },
  ...over,
});

const program: ProgramValue = {
  address: 'X',
  written: 'X50',
  value: '0.05',
  unit: 'mm',
  reading: 'increments',
  step: '0.001',
  diameter: false,
  incremental: false,
  line: 7,
  start: 0,
  end: 3,
};
const fromProgram: TapeSource = { kind: 'document', docId: 'd1', title: 'SHAFT.NC', line: 7, linkId: 'l1', program };

/** The `<li …>` tags of the tape, in order. */
const rowTags = (html: string): string[] => html.match(/<li[^>]*data-testid="calculator-tape-row"[^>]*>/g) ?? [];

beforeEach(() => {
  fake.tape.set([]);
  fake.current.set(null);
  fake.lines.set(new Map());
});

describe('the tape', () => {
  it('says so while it is empty', () => {
    const html = render(TapeList).body;
    expect(html).toContain('data-testid="calculator-tape" data-count="0"');
    expect(html).toContain('aria-label="Tape"');
    expect(html).toContain('Results appear here.');
    expect(rowTags(html)).toEqual([]);
  });

  it('shows name, value, unit and the typed line, and marks the current row', () => {
    const rows = [typed(1, '2.5'), typed(2, '7', { unit: 'mm' })];
    fake.tape.set(rows);
    fake.current.set(rows[1]);
    const html = render(TapeList).body;
    expect(html).toContain('data-count="2"');
    expect(rowTags(html)[0]).toContain('data-id="1" data-type="value" data-name="r1" data-value="2.5" data-current="0"');
    expect(rowTags(html)[1]).toContain('data-id="2" data-type="value" data-name="r2" data-value="7" data-current="1"');
    // A button per value: reachable by keyboard, and pressed for the current one.
    expect([...html.matchAll(/<button[^>]*class="pick[^>]*aria-pressed="(\w+)"/g)].map((m) => m[1])).toEqual(['false', 'true']);
    expect(html).toContain('2.5*1');
    expect(html).toContain('>mm</span>');
    expect(html).not.toContain('calculator-tape-link');
  });

  it('links a row from a document to the line the word stands on now, and keeps the value when the link is gone', () => {
    fake.tape.set([typed(3, '0.05', { name: 'x', unit: 'mm', source: fromProgram })]);
    fake.lines.set(new Map([['l1', 9]]));
    let html = render(TapeList).body;
    expect(html).toMatch(/<button[^>]*data-testid="calculator-tape-link" data-line="9"[^>]*>(<!--[^>]*-->)*SHAFT\.NC, line 9/);
    expect(html).toContain('X50, in increments, 0.05 mm');
    fake.lines.set(new Map());
    html = render(TapeList).body;
    expect(html).not.toContain('calculator-tape-link');
    expect(html).toContain('SHAFT.NC, line 7');
    expect(html).toContain('data-value="0.05"');
  });

  it('says why a word was not taken, with no name and no value', () => {
    const note: TapeRow = {
      type: 'note',
      id: 4,
      written: 'X#101',
      issue: { reason: 'variable', params: { word: 'X#101' } },
      source: { kind: 'document', docId: 'd1', title: 'SHAFT.NC', line: 2, linkId: null },
    };
    fake.tape.set([note]);
    const html = render(TapeList).body;
    expect(rowTags(html)[0]).toContain('data-type="note"');
    expect(rowTags(html)[0]).toContain('data-reason="variable"');
    expect(rowTags(html)[0]).not.toContain('data-name');
    expect(html).toContain('X#101 is a variable or a calculation of the control.');
    expect(html).toContain('SHAFT.NC, line 2');
  });

  it('shows the last rows only where it has a limit', () => {
    fake.tape.set([1, 2, 3, 4, 5].map((n) => typed(n, String(n))));
    const html = render(TapeList, { props: { limit: 2 } }).body;
    expect(html).toContain('data-count="2"');
    expect(rowTags(html).map((tag) => /data-id="(\d+)"/.exec(tag)?.[1])).toEqual(['4', '5']);
    expect(lastRows([typed(1, '1')], 6)).toHaveLength(1);
    expect(render(TapeList).body).toContain('data-count="5"');
  });
});

describe('the texts of a row', () => {
  it('show a card result with its own decimals, and every other value as calculated', () => {
    const card: TapeSource = { kind: 'card', cardId: 'spindle-speed', title: 'Spindle speed', label: 'Speed' };
    expect(shownValue(typed(1, '2387.32414637843', { source: card, decimals: 0 }))).toBe('2387');
    expect(shownValue(typed(1, '2387.32414637843', { source: card }))).toBe('2387.32414637843');
    expect(shownValue(typed(1, '0.333333333333333'))).toBe('0.333333333333333');
    expect(shownValue(typed(1, '1.25', { source: fromProgram, decimals: 1 }))).toBe('1.25');
    expect(sourceOf(card, new Map())).toEqual({ text: 'Spindle speed: Speed', line: null });
    // A card and its result with one name.
    expect(sourceOf({ ...card, label: 'Spindle speed' }, new Map())).toEqual({ text: 'Spindle speed', line: null });
  });

  it('say how a program’s value was read', () => {
    expect(readingText(program)).toBe('X50, in increments, 0.05 mm');
    expect(readingText({ ...program, written: 'X12.5', value: '12.5', reading: 'as-written', step: null })).toBe('X12.5, as written');
    expect(readingText({ ...program, reading: 'scaled', step: '0.001' })).toBe('X50, every number times 0.001, 0.05 mm');
    expect(readingText({ ...program, written: 'U-2.', reading: 'as-written', step: null, diameter: true, incremental: true })).toBe(
      'U-2., as written, diameter, incremental',
    );
    expect(readingText({ ...program, unit: null })).toBe('X50, in increments, 0.05');
  });
});

// A long tape may not scroll what is around it: on the page that takes the input line out of view.
describe('a long tape', () => {
  function list() {
    const last = { scrollIntoView: vi.fn() };
    return { last, box: { scrollTop: 0, scrollHeight: 900, lastElementChild: last } };
  }

  it('scrolls its own box to the newest row, and nothing around it', () => {
    const { last, box } = list();
    showNewest(box, true);
    expect(box.scrollTop).toBe(900);
    expect(last.scrollIntoView).not.toHaveBeenCalled();
  });

  it('brings the newest row into view where it has no box of its own', () => {
    const { last, box } = list();
    showNewest(box, false);
    expect(box.scrollTop).toBe(0);
    expect(last.scrollIntoView).toHaveBeenCalledWith({ block: 'nearest' });
  });

  it('has a box of limited height that scrolls where it is asked for one', () => {
    fake.tape.set([typed(1, '1')]);
    expect(render(TapeList, { props: { scrollBox: true } }).body).toMatch(/<ul [^>]*class="[^"]*\bscroll\b/);
    expect(render(TapeList).body).not.toMatch(/<ul [^>]*class="[^"]*\bscroll\b/);
    const source = readFileSync(fileURLToPath(new URL('./TapeList.svelte', import.meta.url)), 'utf8');
    const rule = /ul\.scroll \{([^}]*)\}/.exec(source)?.[1] ?? '';
    expect(rule).toContain('max-height:');
    expect(rule).toContain('overflow-y: auto');
  });
});
