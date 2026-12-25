// The settings table has to stay in step with the `Settings` type: every key is a row,
// every row's `field.id` is its key, and every default is the one in `DEFAULTS`. Nothing
// enforces that at compile time once a key is added, so it is checked here.

import { describe, expect, it } from 'vitest';
import { DEFAULTS, SETTINGS_VERSION, SETTING_FIELDS, groupKey, isShown, type Settings } from './schema';
import { mergeSettings } from './merge';
import { LOCALES, offersLanguageChoice } from '$lib/i18n/locale';
import { validateFields } from '$lib/core/forms/validate';
import type { FieldSpec } from '$lib/core/forms/types';

const keys = Object.keys(DEFAULTS) as (keyof Settings)[];

describe('settings schema', () => {
  it('writes version 1', () => {
    expect(SETTINGS_VERSION).toBe(1);
  });

  it('has one row per key, and no row without a key', () => {
    expect(SETTING_FIELDS.map((f) => f.key).sort()).toEqual([...keys].sort());
  });

  it("uses the key as the field id and DEFAULTS as the field's default", () => {
    for (const row of SETTING_FIELDS) {
      expect(row.field.id).toBe(row.key);
      expect(row.field.default).toEqual(DEFAULTS[row.key]);
    }
  });

  it('names its label and help keys in the settings namespace', () => {
    for (const row of SETTING_FIELDS) {
      expect(row.labelKey).toBe(`settings.${row.key}.label`);
      expect(row.helpKey).toBe(`settings.${row.key}.help`);
      for (const c of row.field.choices ?? []) {
        expect(c.label.startsWith(`settings.${row.key}.choices.`)).toBe(true);
      }
    }
  });

  it('gives every choice field its options, except the lists known only at run time: the profiles and the languages that ship', () => {
    const empty = SETTING_FIELDS.filter(
      (f) => f.field.type === 'choice' && (f.field.choices ?? []).length === 0,
    );
    expect(empty.map((f) => f.key)).toEqual(['files.defaultProfile', 'ui.language']);
  });

  it('has the user role colours as a palette, empty by default', () => {
    expect(DEFAULTS['appearance.roleColors']).toEqual({});
    expect(Object.isFrozen(DEFAULTS['appearance.roleColors'])).toBe(true);
    expect(SETTING_FIELDS.find((f) => f.key === 'appearance.roleColors')?.category).toBe('appearance');
  });

  it('freezes the defaults, arrays included', () => {
    expect(Object.isFrozen(DEFAULTS)).toBe(true);
    expect(Object.isFrozen(DEFAULTS['editor.rulers'])).toBe(true);
    expect(Object.isFrozen(DEFAULTS['scripts.folders'])).toBe(true);
  });

  // G8 M2: `appearance.editorFontFamily` was `{ type: 'text' }` with no `required`, so
  // `validateFields` let an empty value through, Save stayed enabled, and the store then
  // dropped the value one layer down and restored the default. `required` is now the one
  // place that rule lives — `core/settings/merge.ts` reads the same flag.
  it('marks the strings that may not be empty as required', () => {
    const required = SETTING_FIELDS.filter((f) => f.field.required === true).map((f) => f.key);
    expect(required).toEqual(['appearance.editorFontFamily', 'files.defaultProfile']);
  });

  it('blocks the form and the file on the same empty value', () => {
    for (const key of ['appearance.editorFontFamily', 'files.defaultProfile'] as const) {
      const row = SETTING_FIELDS.find((f) => f.key === key);
      const spec = { ...row?.field, label: key } as FieldSpec;

      expect(validateFields([spec], { [key]: '' })).toEqual({
        [key]: { key: 'forms.errors.required' },
      });
      // …and a hand-edited file is refused the same way, with the default kept.
      const merged = mergeSettings({ [key]: '' });
      expect(merged.values[key]).toBe(DEFAULTS[key]);
      expect(merged.warnings).toHaveLength(1);
    }
  });

  it('leaves scripts.python optional, because empty means "find one"', () => {
    const row = SETTING_FIELDS.find((f) => f.key === 'scripts.python');
    expect(row?.field.required).toBeUndefined();
    expect(mergeSettings({ 'scripts.python': '' }).warnings).toEqual([]);
  });

  // T214: Enter-accepts-a-suggestion is a switch in the dialog, Assistance page, off by default.
  it('offers assist.acceptOnEnter as a switch on the Assistance page, off', () => {
    const row = SETTING_FIELDS.find((f) => f.key === 'assist.acceptOnEnter');
    expect(row?.field.type).toBe('bool');
    expect(row?.category).toBe('assistance');
    expect(row?.dialog).toBe(true);
    expect(DEFAULTS['assist.acceptOnEnter']).toBe(false);
    // a hand-edited file with a word instead of a switch gets the default back
    expect(mergeSettings({ 'assist.acceptOnEnter': 'yes' }).values['assist.acceptOnEnter']).toBe(false);
    expect(mergeSettings({ 'assist.acceptOnEnter': true }).values['assist.acceptOnEnter']).toBe(true);
  });

  it('keeps every key out of the dialog only on purpose', () => {
    // `editor.rulers` is edited in the file; the role colours have their own editor
    // (`RoleColorRows.svelte`) that the Appearance page draws under the theme choice. P4g: the language joins the Appearance page when a second language ships (P4.37), and the
    // switched-off packages are edited on the Packages page (plan §6.9 rules 12 and 37).
    expect(SETTING_FIELDS.filter((f) => !f.dialog).map((f) => f.key)).toEqual(['appearance.roleColors', 'editor.rulers', ...(offersLanguageChoice() ? [] : ['ui.language']), 'packages.disabled']);
  });

  it('shows the language row exactly when a second language ships (§6.9 rule 41)', () => {
    const row = SETTING_FIELDS.find((f) => f.key === 'ui.language');
    expect(row?.category).toBe('appearance');
    expect(row?.dialog).toBe(offersLanguageChoice());
    expect(row?.dialog).toBe(LOCALES.length > 1);
  });
});

describe('groups and options of another setting (the settings dialog, layout step 2)', () => {
  const shown = SETTING_FIELDS.filter((m) => m.dialog);
  const pages = [...new Set(shown.map((m) => m.category))];

  it('groups every row of a page or none', () => {
    for (const category of pages) {
      const rows = shown.filter((m) => m.category === category);
      const grouped = rows.filter((m) => m.group !== undefined).length;
      expect([0, rows.length], category).toContain(grouped);
    }
  });

  it('keeps the rows of a group together in the table', () => {
    for (const category of pages) {
      const runs = shown.filter((m) => m.category === category).map((m) => m.group).filter((g, i, all) => g !== all[i - 1]);
      expect(new Set(runs).size, category).toBe(runs.length);
    }
  });

  it('builds the heading key from the page and the group', () => {
    expect(groupKey('files', 'copies')).toBe('settings.groups.files.copies');
  });

  it('makes a row an option only of an earlier row of its own page and group, with values that row can take', () => {
    const options = shown.filter((m) => m.showWhen !== undefined);
    expect(options.map((m) => m.key)).toEqual([
      'assist.acceptOnEnter',
      'files.backupCount',
      'files.backupTotalMb',
      'files.backupOrphanDays',
    ]);
    for (const option of options) {
      const when = option.showWhen!;
      const parent = shown.find((m) => m.key === when.key);
      expect(parent, option.key).toBeDefined();
      expect(parent!.category).toBe(option.category);
      expect(parent!.group).toBe(option.group);
      expect(shown.indexOf(parent!)).toBeLessThan(shown.indexOf(option));
      // An option of an option would need two things switched on to be found.
      expect(parent!.showWhen).toBeUndefined();
      const choices = (parent!.field.choices ?? []).map((c) => c.value);
      for (const value of when.values) expect(choices, option.key).toContain(value);
      // Shown by default, so a new user sees it.
      expect(isShown(option, DEFAULTS as unknown as Record<string, unknown>)).toBe(true);
    }
  });

  it('shows a row without a condition always, and one with a condition only for its values', () => {
    expect(isShown({}, {})).toBe(true);
    const when = { showWhen: { key: 'files.backup' as const, values: ['history'] } };
    expect(isShown(when, { 'files.backup': 'history' })).toBe(true);
    expect(isShown(when, { 'files.backup': 'off' })).toBe(false);
    expect(isShown(when, {})).toBe(false);
  });

  it('names a key for a longer explanation on every row', () => {
    for (const m of SETTING_FIELDS) expect(m.moreKey).toBe(`settings.${m.key}.more`);
  });
});
