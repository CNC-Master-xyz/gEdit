// The panel and the page with fakes of the calculator and the program link: which parts each has,
// when Insert, Replace and Clear can be pressed, and the shortcuts of the page's text fields.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { render } from 'svelte/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DispatchEvent, DispatcherDeps } from '$lib/app/keys/dispatcher';
import type { CommandDef } from '$lib/app/types';

const fake = vi.hoisted(() => ({
  tape: null as unknown as import('svelte/store').Writable<readonly unknown[]>,
  current: null as unknown as import('svelte/store').Writable<unknown>,
  error: null as unknown as import('svelte/store').Writable<unknown>,
  page: null as unknown as import('svelte/store').Writable<string | null>,
}));

vi.mock('$lib/app/calculator', async () => {
  const { readable, writable } = await import('svelte/store');
  fake.error = writable<unknown>(null);
  fake.tape = writable<readonly unknown[]>([]);
  fake.current = writable(null);
  return {
    calculator: {
      tape: fake.tape,
      current: fake.current,
      input: writable(''),
      error: fake.error,
      rounding: readable({ mm: 3, inch: 4 }),
    },
  };
});
vi.mock('$lib/app/calculatorLink', async () => {
  const { readable } = await import('svelte/store');
  return { calculatorLink: { lines: readable(new Map()) } };
});
vi.mock('$lib/stores/pages', async () => {
  const { writable } = await import('svelte/store');
  fake.page = writable<string | null>(null);
  return { pages: { activeId: fake.page } };
});
// The card form's parts are tested with the card form.
vi.mock('./CardList.svelte', () => ({ default: () => {} }));
vi.mock('./CardForm.svelte', () => ({ default: () => {} }));
vi.mock('./UnitsSwitch.svelte', () => ({ default: () => {} }));

const { default: CalculatorPanel } = await import('./CalculatorPanel.svelte');
const { default: CalculatorPage, pageShortcut, columnOrder } = await import('./CalculatorPage.svelte');

const row = { type: 'value', id: 1, name: 'r1', value: '2', unit: null, source: { kind: 'typed', text: '1+1' } };

beforeEach(() => {
  fake.tape.set([]);
  fake.current.set(null);
  fake.error.set(null);
  fake.page?.set(null);
});

/** The opening tag of the button or select with this test id. */
const control = (html: string, testid: string): string => new RegExp(`<(button|select)[^>]*data-testid="${testid}"[^>]*>`).exec(html)?.[0] ?? '';

describe('the calculator panel', () => {
  it('has the input line, the tape, Insert, Replace and Open Calculator, and no cards', () => {
    const html = render(CalculatorPanel).body;
    for (const id of ['calculator-panel', 'calculator-input', 'calculator-tape']) expect(html, id).toContain(`data-testid="${id}"`);
    expect(control(html, 'calculator-open-page')).not.toContain('disabled');
    expect(html).toContain('Open Calculator');
    expect(html).not.toContain('calculator-card');
    expect(html).not.toContain('calculator-clear');
    expect(html).not.toContain('calculator-rounding');
  });

  it('offers Insert and Replace only with a result to write', () => {
    for (const id of ['calculator-insert', 'calculator-replace']) expect(control(render(CalculatorPanel).body, id), id).toContain('disabled');
    fake.tape.set([row]);
    fake.current.set(row);
    for (const id of ['calculator-insert', 'calculator-replace']) {
      expect(control(render(CalculatorPanel).body, id), id).not.toBe('');
      expect(control(render(CalculatorPanel).body, id), id).not.toContain('disabled');
    }
  });

  it('shows the last six rows', () => {
    fake.tape.set(Array.from({ length: 9 }, (_, i) => ({ ...row, id: i + 1, name: `r${i + 1}` })));
    expect(render(CalculatorPanel).body).toContain('data-count="6"');
    expect(render(CalculatorPage).body).toContain('data-count="9"');
  });
});

// Both show the same line and tape: a screen reader is to hear an error or a new row once.
describe('the panel beside the page', () => {
  const said = (html: string): [boolean, string | undefined] => [html.includes('role="alert"'), /<ul [^>]*aria-live="(\w+)"/.exec(html)?.[1]];

  it('announces nothing while the page is on show, and everything otherwise', () => {
    fake.error.set({ reason: 'divisionByZero' });
    expect(said(render(CalculatorPanel).body)).toEqual([true, 'polite']);
    fake.page?.set('calculator');
    expect(said(render(CalculatorPanel).body)).toEqual([false, 'off']);
    expect(said(render(CalculatorPage).body)).toEqual([true, 'polite']);
  });
});

describe('the calculator page', () => {
  it('has the input line, the whole tape with Clear, Insert, Replace and the decimals of each unit', () => {
    const html = render(CalculatorPage).body;
    for (const id of ['calculator-page', 'calculator-input', 'calculator-tape']) expect(html, id).toContain(`data-testid="${id}"`);
    expect(html).toContain('aria-label="Calculator"');
    expect(control(html, 'calculator-clear')).toContain('disabled');
    expect([...html.matchAll(/data-testid="calculator-rounding" data-units="(\w+)"/g)].map((m) => m[1])).toEqual(['mm', 'inch']);
    fake.tape.set([row]);
    expect(control(render(CalculatorPage).body, 'calculator-clear')).not.toContain('disabled');
  });

  // The input line stays in view however long the tape is.
  it('gives the tape a scroll box of its own, which the panel does not need', () => {
    fake.tape.set([row]);
    expect(render(CalculatorPage).body).toMatch(/<ul [^>]*class="[^"]*\bscroll\b/);
    expect(render(CalculatorPanel).body).not.toMatch(/<ul [^>]*class="[^"]*\bscroll\b/);
  });
});

// Tab goes through the page as the document has it, so the columns stand there as they are seen.
describe('the columns of the page', () => {
  const drawn = (width?: number): string[] =>
    [...render(CalculatorPage, { props: width === undefined ? {} : { width } }).body.matchAll(/class="column (cards|form|tape)\b/g)].map((m) => m[1]);

  it('are the cards, the form, then the tape side by side, and the tape first in one column', () => {
    expect(drawn()).toEqual(['cards', 'form', 'tape']);
    expect(drawn(1000)).toEqual(['cards', 'form', 'tape']);
    expect(drawn(721)).toEqual(['cards', 'form', 'tape']);
    expect(drawn(720)).toEqual(['tape', 'cards', 'form']);
    expect(columnOrder(0)).toEqual(['cards', 'form', 'tape']);
  });

  it('are not put into another order by the style alone', () => {
    const source = readFileSync(fileURLToPath(new URL('./CalculatorPage.svelte', import.meta.url)), 'utf8');
    expect(source).not.toMatch(/^\s*order:/m);
  });
});

describe('a shortcut pressed in a text field of the page', () => {
  const def = (id: string, keys: string): CommandDef => ({ id, title: 't', keys, global: true, run: () => {} });
  const run = vi.fn();
  const deps: DispatcherDeps = {
    list: () => [def('file.close', 'Mod+W'), def('view.commandPalette', 'F1'), def('view.nextTab', 'Ctrl+Tab'), def('test.selectAll', 'Mod+A'), def('test.letter', 'k')],
    run,
    isEnabled: () => true,
    isModalOpen: () => false,
    isMac: false,
  };
  const press = (key: string, over: Partial<DispatchEvent> = {}, target: unknown = { tagName: 'INPUT' }) => {
    const event = {
      key,
      code: key.length === 1 ? `Key${key.toUpperCase()}` : key,
      ctrlKey: false,
      metaKey: false,
      altKey: false,
      shiftKey: false,
      defaultPrevented: false,
      isComposing: false,
      target,
      preventDefault: vi.fn(),
      stopPropagation: vi.fn(),
      ...over,
    };
    return { id: pageShortcut(event, deps), event };
  };

  beforeEach(() => run.mockClear());

  it('runs the command, as the window does outside a field', () => {
    const { id, event } = press('w', { ctrlKey: true });
    expect(id).toBe('file.close');
    expect(event.preventDefault).toHaveBeenCalled();
    expect(press('F1').id).toBe('view.commandPalette');
    expect(press('Tab', { ctrlKey: true }).id).toBe('view.nextTab');
    expect(run.mock.calls.map((call) => call[0])).toEqual(['file.close', 'view.commandPalette', 'view.nextTab']);
  });

  it('leaves typing and the editing keys to the field, and other targets to the window', () => {
    expect(press('k').id).toBeNull();
    expect(press('Enter').id).toBeNull();
    expect(press('a', { ctrlKey: true }).id).toBeNull();
    expect(press('w', { ctrlKey: true }, { tagName: 'BUTTON' }).id).toBeNull();
    expect(run).not.toHaveBeenCalled();
  });
});
