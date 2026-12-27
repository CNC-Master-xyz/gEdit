// The input line with a fake of the calculator service: what it shows, what Enter does, and an
// error in plain words. Rendered with `svelte/server` (no DOM).

import { render } from 'svelte/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CalcIssue } from '$lib/core/calculator/types';

const fake = vi.hoisted(() => ({
  input: null as unknown as import('svelte/store').Writable<string>,
  error: null as unknown as import('svelte/store').Writable<import('$lib/core/calculator/types').CalcIssue | null>,
}));

vi.mock('$lib/app/calculator', async () => {
  const { writable } = await import('svelte/store');
  fake.input = writable('');
  fake.error = writable(null);
  return { calculator: { input: fake.input, error: fake.error, setInput: () => {}, enter: () => null } };
});

const { default: InputLine, enterOnKey } = await import('./InputLine.svelte');

beforeEach(() => {
  fake.input.set('');
  fake.error.set(null);
});

describe('the input line', () => {
  it('shows the calculator’s text in a labelled field, with no error', () => {
    fake.input.set('12.5 + 3');
    const html = render(InputLine).body;
    expect(html).toContain('data-testid="calculator-input"');
    expect(html).toContain('aria-label="Calculation"');
    expect(html).toContain('value="12.5 + 3"');
    expect(html).not.toContain('calculator-input-error');
    expect(html).not.toContain('aria-invalid');
  });

  it('says under the line why it has no result, and ties the message to the field', () => {
    const issue: CalcIssue = { reason: 'unknownName', params: { name: 'r9' } };
    fake.input.set('r9 * 2');
    fake.error.set(issue);
    const html = render(InputLine).body;
    expect(html).toContain('data-testid="calculator-input-error" data-reason="unknownName" role="alert"');
    expect(html).toContain('There is no value named r9 on the tape.');
    expect(html).toContain('aria-invalid="true"');
    const described = /aria-describedby="([^"]+)"/.exec(html)?.[1];
    expect(described).toBeTruthy();
    expect(html).toContain(`id="${described}"`);
    expect(html.indexOf('data-testid="calculator-input"')).toBeLessThan(html.indexOf('calculator-input-error'));
  });

  it('calculates on Enter, and on no other key and not while an input method composes', () => {
    const service = { enter: vi.fn() };
    const prevent = vi.fn();
    const press = (key: string, isComposing = false) => enterOnKey({ key, isComposing, preventDefault: prevent }, service);
    press('a');
    press('Escape');
    press('Enter', true);
    expect(service.enter).not.toHaveBeenCalled();
    press('Enter');
    expect(service.enter).toHaveBeenCalledTimes(1);
    expect(prevent).toHaveBeenCalledTimes(1);
  });
});
