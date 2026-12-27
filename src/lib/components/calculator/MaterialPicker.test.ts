// The material picker: its closed state rendered with `svelte/server` (no DOM), and the steps of
// the keys through the list. The filter is tested with the table's rules (materials.test.ts).

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { render } from 'svelte/server';
import { describe, expect, it, vi } from 'vitest';
import MaterialPicker, { pickerNote, stepOption } from './MaterialPicker.svelte';
import { materials } from '$lib/stores/materials';
import { t } from '$lib/i18n';

// A server render runs no `onMount`; here it runs at once, as it does when the picker appears.
vi.mock('svelte', async (original) => ({ ...(await original<typeof import('svelte')>()), onMount: (run: () => unknown) => void run() }));

const html = (props: { value: string | null; disabled?: boolean; id?: string }): string =>
  render(MaterialPicker, { props: { onPick: () => {}, ...props } }).body;

describe('the closed picker', () => {
  it('shows the material with its value and carries the id in data-value', async () => {
    await materials.load();
    const body = html({ value: 'alloy-steel', id: 'card-material' });
    expect(body).toContain('data-testid="material-picker"');
    expect(body).toContain('data-value="alloy-steel"');
    expect(body).toContain('id="card-material"');
    expect(body).toContain('Alloy steel');
    expect(body).toContain('3200 N/mm²');
    expect(body).toContain('aria-expanded="false"');
    expect(body).not.toContain('data-testid="material-option"');
  });

  it('says so when nothing is picked or the row is gone, and can still be opened', () => {
    for (const value of [null, 'no-such-row']) {
      const body = html({ value });
      expect(body).toContain(t('materials.picker.none'));
      expect(body).not.toMatch(/<button[^>]*\sdisabled/);
    }
    expect(html({ value: null, disabled: true })).toMatch(/<button[^>]*\sdisabled/);
  });

  it('is not picked by being drawn', () => {
    const load = vi.spyOn(materials, 'load');
    let picks = 0;
    // The server render draws only when its result is read.
    const body = render(MaterialPicker, { props: { value: 'alloy-steel', onPick: () => (picks += 1) } }).body;
    expect(body).toContain('data-value="alloy-steel"');
    expect(load, 'what runs on mount has run').toHaveBeenCalled();
    expect(picks).toBe(0);
    load.mockRestore();
  });

  // An effect does not run without a DOM, so where a pick can come from is read from the source:
  // `onPick` is called by `choose` alone, and `choose` by Enter and by a click.
  it('hands a row on for Enter and a click only', () => {
    const source = readFileSync(fileURLToPath(new URL('./MaterialPicker.svelte', import.meta.url)), 'utf8');
    expect(source.match(/\bonPick\(/g)).toHaveLength(1);
    expect(/function choose\([^)]*\): void \{[^}]*\bonPick\(/.test(source)).toBe(true);
    expect([...source.matchAll(/^.*(?<!function )\bchoose\b.*$/gm)].map((m) => m[0].trim())).toEqual([
      'if (row) choose(row);',
      'onclick={() => choose(row)}',
    ]);
  });
});

describe('Up and Down in the list', () => {
  it('go round, start at an end and have nowhere to go in an empty list', () => {
    expect(stepOption(0, 1, 3)).toBe(1);
    expect(stepOption(2, 1, 3)).toBe(0);
    expect(stepOption(0, -1, 3)).toBe(2);
    expect(stepOption(-1, 1, 3)).toBe(0);
    expect(stepOption(-1, -1, 3)).toBe(2);
    expect(stepOption(0, 1, 0)).toBe(-1);
  });
});

describe('the line under the list', () => {
  const table = (rows: number, blocked: string | null = null, loaded = true) => ({ rows: Array(rows).fill({}), blocked, loaded });

  // A materials file of a newer gEdit: its rows are listed, and it is not written to.
  it('does not say the table could not be read over rows that can be picked', () => {
    expect(pickerNote(table(3, 'newer'), 3)).toBeNull();
    expect(pickerNote(table(3, 'newer'), 0)).toBe('noMatch');
  });

  it('says why there is no row', () => {
    expect(pickerNote(table(0, 'unreadable'), 0)).toBe('unreadable');
    expect(pickerNote(table(0, 'unreadable', false), 0)).toBe('unreadable');
    expect(pickerNote(table(0), 0)).toBe('empty');
    expect(pickerNote(table(0, null, false), 0)).toBeNull();
    expect(pickerNote(table(3), 0)).toBe('noMatch');
    expect(pickerNote(table(3), 2)).toBeNull();
  });
});
