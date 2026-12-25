// The form engine's markup contract (plan §7.5, §7.9): one control per `FieldType`, the
// `form-field` wrapper with `data-field` and `data-error`, help text and the error text.
// Renaming one of these breaks the M2 runtime scenarios, so they are pinned here.
//
// Rendered with `svelte/server`, which needs no DOM: it covers the markup and the value
// each control starts at. Typing, the native pickers and the checkbox toggles need a real
// window and are covered by the M2 runtime scenarios.

import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import FormRenderer from './FormRenderer.svelte';
import type { FieldSpec } from '$lib/core/forms/types';
import type { Msg } from '$lib/app/types';

interface Props {
  fields: FieldSpec[];
  values: Record<string, unknown>;
  errors?: Record<string, Msg>;
  context?: { addresses?: string[] };
  idPrefix?: string;
  layout?: 'stacked' | 'rows';
  indent?: readonly string[];
  onChange: (id: string, value: unknown) => void;
}

function markup(over: Partial<Props> & Pick<Props, 'fields' | 'values'>): string {
  return render(FormRenderer, { props: { onChange: () => {}, ...over } }).body;
}

/** The one `form-field` block of a single-field form. */
function field(fields: FieldSpec[], values: Record<string, unknown>, over: Partial<Props> = {}): string {
  return markup({ fields, values, ...over });
}

describe('the wrapper', () => {
  const spec: FieldSpec = { id: 'feed', type: 'number', label: 'Feed rate', help: 'mm/min' };

  it('carries the test id, the field id and the label and help text', () => {
    const html = field([spec], { feed: 100 });
    expect(html).toContain('data-testid="form-field"');
    expect(html).toContain('data-field="feed"');
    expect(html).toContain('Feed rate');
    expect(html).toContain('mm/min');
    expect(html).not.toContain('data-error=');
  });

  it('carries the message key in data-error and shows the translated message', () => {
    const html = field([spec], { feed: 5 }, {
      errors: { feed: { key: 'forms.errors.min', params: { min: 10 } } },
    });
    expect(html).toContain('data-error="forms.errors.min"');
    expect(html).toContain('Enter 10 or more.');
    expect(html).toContain('aria-invalid="true"');
  });

  it('renders one block per field, in order', () => {
    const html = markup({
      fields: [
        { id: 'a', type: 'text', label: 'A' },
        { id: 'b', type: 'text', label: 'B' },
      ],
      values: { a: '', b: '' },
    });
    expect(html.match(/data-testid="form-field"/g)).toHaveLength(2);
    expect(html.indexOf('data-field="a"')).toBeLessThan(html.indexOf('data-field="b"'));
  });

  it('renders nothing for a form without fields', () => {
    expect(markup({ fields: [], values: {} })).not.toContain('data-testid="form-field"');
  });
});

describe('text', () => {
  it('is a text input holding the value', () => {
    const html = field([{ id: 'name', type: 'text', label: 'Name' }], { name: 'shaft' });
    expect(html).toContain('type="text"');
    expect(html).toContain('value="shaft"');
    expect(html).toContain('id="field-name"');
    expect(html).toContain('for="field-name"');
  });

  it('shows an empty control for a missing value', () => {
    const html = field([{ id: 'name', type: 'text', label: 'Name' }], {});
    expect(html).toContain('value=""');
  });

  it('marks a required field for assistive tech', () => {
    const html = field([{ id: 'name', type: 'text', label: 'Name', required: true }], {});
    expect(html).toContain('aria-required="true"');
  });
});

describe('number and integer', () => {
  it('are text inputs, so the browser cannot round or swallow what is typed', () => {
    const html = field([{ id: 'feed', type: 'number', label: 'Feed' }], { feed: 12.5 });
    expect(html).toContain('type="text"');
    expect(html).not.toContain('type="number"');
    expect(html).toContain('inputmode="decimal"');
    expect(html).toContain('value="12.5"');
  });

  it('use a numeric keypad hint for integers', () => {
    const html = field([{ id: 'size', type: 'integer', label: 'Size' }], { size: 4 });
    expect(html).toContain('inputmode="numeric"');
    expect(html).toContain('value="4"');
  });

  it('shows the raw text of a value that is not a number', () => {
    const html = field([{ id: 'feed', type: 'number', label: 'Feed' }], { feed: '1e' });
    expect(html).toContain('value="1e"');
  });

  it('shows an empty control while the field has no value', () => {
    expect(field([{ id: 'feed', type: 'number', label: 'Feed' }], { feed: undefined })).toContain(
      'value=""',
    );
  });
});

describe('bool', () => {
  it('is a checkbox inside its label', () => {
    const on = field([{ id: 'wrap', type: 'bool', label: 'Word wrap' }], { wrap: true });
    expect(on).toContain('type="checkbox"');
    expect(on).toContain('checked');
    expect(on).toContain('Word wrap');
    const off = field([{ id: 'wrap', type: 'bool', label: 'Word wrap' }], { wrap: false });
    expect(off).not.toContain('checked');
  });
});

describe('choice', () => {
  const spec: FieldSpec = {
    id: 'theme',
    type: 'choice',
    label: 'Theme',
    choices: [
      { label: 'Light', value: 'light' },
      { label: 'Dark', value: 'dark' },
    ],
  };

  it('is a select with one option per choice, the current one selected', () => {
    const html = field([spec], { theme: 'dark' });
    expect(html).toContain('<select');
    expect(html.match(/<option/g)).toHaveLength(2);
    expect(html).toContain('Light');
    expect(html).toMatch(/<option[^>]*value="1"[^>]*selected/);
    expect(html).not.toContain('Select…');
  });

  it('offers a placeholder while the value matches no choice', () => {
    const html = field([spec], { theme: 'solarized' });
    expect(html).toContain('Select…');
    expect(html).toMatch(/<option[^>]*value=""[^>]*disabled/);
  });

  it('says so while there is nothing to choose from', () => {
    const html = field([{ id: 'p', type: 'choice', label: 'Profile', choices: [] }], {});
    expect(html).toContain('Nothing to choose from');
  });
});

describe('file and folder', () => {
  it('pair the path with a Browse button', () => {
    const html = field([{ id: 'python', type: 'file', label: 'Python' }], {
      python: '/usr/bin/python3',
    });
    expect(html).toContain('value="/usr/bin/python3"');
    expect(html).toContain('Browse…');
    expect(html).toContain('aria-label="Browse for Python"');
  });

  it('do the same for a folder', () => {
    const html = field([{ id: 'dir', type: 'folder', label: 'Scripts folder' }], { dir: '/nc' });
    expect(html).toContain('value="/nc"');
    expect(html).toContain('aria-label="Browse for Scripts folder"');
  });
});

describe('address-list', () => {
  const spec: FieldSpec = {
    id: 'keep',
    type: 'address-list',
    label: 'Keep addresses',
    choices: [
      { label: 'X', value: 'X' },
      { label: 'Y', value: 'Y' },
    ],
  };

  it('is a checkbox per choice, the picked ones checked', () => {
    const html = field([spec], { keep: ['Y'] });
    expect(html).toContain('data-field="keep"');
    expect(html).toContain('Keep addresses');
    expect(html.match(/type="checkbox"/g)).toHaveLength(2);
    expect(html.match(/checked/g)).toHaveLength(1);
  });

  it('falls back to the addresses in the context when the field has no choices', () => {
    const html = field([{ id: 'keep', type: 'address-list', label: 'Keep' }], { keep: [] }, {
      context: { addresses: ['F', 'S', 'T'] },
    });
    expect(html.match(/type="checkbox"/g)).toHaveLength(3);
    expect(html).not.toContain('checked');
  });

  it('says so when there is nothing to tick', () => {
    const html = field([{ id: 'keep', type: 'address-list', label: 'Keep' }], { keep: [] });
    expect(html).toContain('Nothing to choose from');
  });
});

describe('a read-only field (Phase 3 plan §7 #226)', () => {
  it('shows its value in a control that cannot be typed into, and marks the wrapper', () => {
    const html = markup({ fields: [{ id: 'feed', type: 'text', label: 'Feed', readOnly: true }], values: { feed: '600' } });
    expect(html).toContain('data-readonly="true"');
    expect(html).toMatch(/<input[^>]*readonly/);
    expect(html).toContain('value="600"');
  });

  it('disables a choice and a checkbox that are read-only, and marks nothing on an ordinary field', () => {
    const html = markup({
      fields: [
        { id: 'c', type: 'choice', label: 'C', readOnly: true, choices: [{ label: 'One', value: 1 }] },
        { id: 'b', type: 'bool', label: 'B', readOnly: true },
        { id: 'n', type: 'text', label: 'N' },
      ],
      values: { c: 1, b: true, n: 'x' },
    });
    expect(html.match(/data-readonly="true"/g)).toHaveLength(2);
    expect(html).toMatch(/<select[^>]*disabled/);
    expect(html).toMatch(/type="checkbox"[^>]*disabled/);
    expect(html).not.toMatch(/data-field="n"[^>]*data-readonly/);
  });
});

describe('v1.2.0 T154: a unit beside the control', () => {
  it('draws the unit after a text or number control, display only', () => {
    const html = field([{ id: 'f', type: 'text', label: 'Feed', unit: 'mm/min' }], { f: '120' });
    expect(html).toMatch(/<input[^>]*id="field-f"[^>]*>\s*(<!--[^>]*-->\s*)*<span class="form-unit[^"]*"[^>]* data-testid="form-unit">mm\/min<\/span>/);
    const number = field([{ id: 'n', type: 'number', label: 'Depth', unit: 'mm' }], { n: 3 });
    expect(number).toContain('data-testid="form-unit">mm</span>');
  });

  it('names the unit in aria-describedby, before the help and the error (WX-CODE-10)', () => {
    const spec: FieldSpec = { id: 'f', type: 'number', label: 'Feed', unit: 'mm/min', help: 'Per minute' };
    const html = field([spec], { f: 120 }, { errors: { f: { key: 'forms.errors.min', params: { min: 1 } } } });
    expect(html).toContain('id="field-f-unit"');
    expect(html).toContain('aria-describedby="field-f-unit field-f-help field-f-error"');
    // a unit alone, and the id prefix of a form that shares a page
    const alone = field([{ id: 'f', type: 'text', label: 'Feed', unit: 'mm' }], { f: '1' }, { idPrefix: 'tpl-' });
    expect(alone).toContain('id="tpl-field-f-unit"');
    expect(alone).toContain('aria-describedby="tpl-field-f-unit"');
  });

  it('leaves aria-describedby out for a field with no unit, help or error', () => {
    expect(field([{ id: 'f', type: 'text', label: 'Feed' }], { f: '1' })).not.toContain('aria-describedby');
    // a checkbox draws no unit, so it does not point at one
    const check = field([{ id: 'b', type: 'bool', label: 'On', unit: 'x' }], { b: true });
    expect(check).not.toContain('field-b-unit');
  });

  it('draws nothing more for a field without a unit', () => {
    expect(field([{ id: 'f', type: 'text', label: 'Feed' }], { f: '120' })).not.toContain('form-unit');
  });
});

describe('idPrefix', () => {
  const spec: FieldSpec = { id: 'units', type: 'choice', label: 'Units', help: 'Pick one', choices: [{ label: 'mm', value: 'mm' }] };

  it('puts the prefix in front of the control, label, help and error ids', () => {
    const html = field([spec], { units: 'mm' }, { idPrefix: 'motion-', errors: { units: { key: 'forms.errors.min', params: { min: 1 } } } });
    expect(html).toContain('id="motion-field-units"');
    expect(html).toContain('for="motion-field-units"');
    expect(html).toContain('id="motion-field-units-help"');
    expect(html).toContain('id="motion-field-units-error"');
    expect(html).toContain('aria-describedby="motion-field-units-help motion-field-units-error"');
    expect(html).not.toContain('id="field-units"');
  });

  it('keeps the plain ids without a prefix', () => {
    const html = field([spec], { units: 'mm' });
    expect(html).toContain('id="field-units"');
    expect(html).toContain('id="field-units-help"');
  });
});

describe('the rows layout (a page of settings: one line per field)', () => {
  const fields: FieldSpec[] = [
    { id: 'size', type: 'integer', label: 'Size', help: 'In pixels.' },
    { id: 'wrap', type: 'bool', label: 'Wrap' },
    { id: 'python', type: 'file', label: 'Interpreter' },
  ];
  const values = { size: 14, wrap: true, python: '' };
  const classOf = (html: string, id: string): string =>
    new RegExp(`<div class="([^"]*)"[^>]*data-field="${id}"`).exec(html)?.[1] ?? '';

  it('marks every field as a row, and no field without the layout', () => {
    const rows = markup({ fields, values, layout: 'rows' });
    const stacked = markup({ fields, values });
    for (const f of fields) {
      expect(classOf(rows, f.id).split(' ')).toContain('row');
      expect(classOf(stacked, f.id).split(' ')).not.toContain('row');
    }
  });

  it('names the field type on the wrapper, which is what sizes the control', () => {
    const html = markup({ fields, values, layout: 'rows' });
    expect(html).toMatch(/data-field="size"[^>]*data-kind="integer"/);
    expect(html).toMatch(/data-field="python"[^>]*data-kind="file"/);
  });

  // The grid only places the elements: a screen reader and the Tab key meet the label, the
  // control and the help in the same order as in the stacked form.
  it('keeps the order of the label, the control and the help in the document', () => {
    const strip = (html: string): string => html.replace(/ class="[^"]*"/g, '').replace(/<!--.*?-->/g, '');
    expect(strip(markup({ fields, values, layout: 'rows' }))).toBe(strip(markup({ fields, values })));
  });
});

describe('a longer explanation, folded away (`more`)', () => {
  const spec: FieldSpec = { id: 'space', type: 'integer', label: 'Space', help: '0 means no limit.', more: 'The newest is kept.' };

  it('is a native disclosure whose first line is the help, with the word that opens it', () => {
    const html = field([spec], { space: 500 });
    expect(html).toContain('data-testid="form-more"');
    expect(html).toMatch(/<details[^>]*>\s*<summary[^>]*>[\s\S]*0 means no limit\.[\s\S]*More[\s\S]*<\/summary>[\s\S]*The newest is kept\.[\s\S]*<\/details>/);
    // Closed until asked for.
    expect(html).not.toMatch(/<details[^>]*\bopen\b/);
  });

  it('still describes the control by its help', () => {
    const html = field([spec], { space: 500 });
    expect(html).toContain('aria-describedby="field-space-help"');
    expect(html).toMatch(/id="field-space-help"[^>]*>0 means no limit\./);
    expect(html).toMatch(/id="field-space-more"[^>]*>The newest is kept\./);
  });

  it('is not drawn for a field without one', () => {
    const html = field([{ ...spec, more: undefined }], { space: 500 });
    expect(html).not.toContain('form-more');
    expect(html).toMatch(/<p class="form-help[^"]*" id="field-space-help">/);
  });
});

describe('an option of the field before it (`indent`)', () => {
  const fields: FieldSpec[] = [
    { id: 'copy', type: 'bool', label: 'Keep a copy' },
    { id: 'count', type: 'integer', label: 'Versions' },
  ];
  const classOf = (html: string, id: string): string[] =>
    (new RegExp(`<div class="([^"]*)"[^>]*data-field="${id}"`).exec(html)?.[1] ?? '').split(' ');

  it('is marked in the rows layout only, and only the fields named', () => {
    const rows = markup({ fields, values: {}, layout: 'rows', indent: ['count'] });
    expect(classOf(rows, 'count')).toContain('indent');
    expect(classOf(rows, 'copy')).not.toContain('indent');
    expect(classOf(markup({ fields, values: {}, indent: ['count'] }), 'count')).not.toContain('indent');
  });
});
