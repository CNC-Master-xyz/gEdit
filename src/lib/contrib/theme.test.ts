// The theme contribution: `view.setTheme` (the three-way choice) and `view.toggleDarkMode` (the
// quick switch of the View tab and the status bar). Both write `appearance.theme`; the
// subscription in `activate()` is the one place that applies it. The controller itself is
// `app/theme.test.ts`.

import { get } from 'svelte/store';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { hasKey } from '$lib/i18n';
import type { Contribution } from '$lib/app/types';

const state = vi.hoisted(() => ({
  values: undefined as unknown as { set(v: unknown): void; subscribe: unknown },
  effective: undefined as unknown as { set(v: 'light' | 'dark'): void },
  saved: [] as unknown[],
  shown: [] as string[],
  applied: [] as string[],
  stopEditor: undefined as unknown as () => void,
}));

vi.mock('$lib/stores/settings', async () => {
  const { writable: w } = await import('svelte/store');
  const values = w<Record<string, unknown>>({ 'appearance.theme': 'system' });
  state.values = values as never;
  return {
    settings: {
      values: { subscribe: values.subscribe },
      get: (key: string) => get(values)[key],
      save: async (patch: Record<string, unknown>) => {
        state.saved.push(patch);
        values.update((v) => ({ ...v, ...patch }));
      },
    },
  };
});
vi.mock('$lib/app/theme', async () => {
  const { writable: w } = await import('svelte/store');
  const effective = w<'light' | 'dark'>('dark');
  state.effective = effective;
  return {
    effectiveTheme: { subscribe: effective.subscribe },
    applyTheme: (mode: string) => state.applied.push(mode),
    themeMode: () => state.applied.at(-1) ?? 'system',
  };
});
vi.mock('$lib/app/status', () => ({ status: { show: (text: string) => state.shown.push(text) } }));
vi.mock('$lib/app/modals', () => ({ modals: { quickPick: async () => undefined } }));
vi.mock('$lib/monaco/editorOptions', () => ({
  installEditorSettings: () => {
    state.stopEditor = vi.fn();
    return state.stopEditor;
  },
}));
vi.mock('$lib/components/status/ThemeStatus.svelte', () => ({ default: { fake: 'ThemeStatus' } }));

const { default: contribution, toggleDarkMode } = await import('./theme');
const declared: Contribution = contribution;

beforeEach(() => {
  state.saved.length = 0;
  state.shown.length = 0;
  state.applied.length = 0;
  state.values.set({ 'appearance.theme': 'system' });
  state.effective.set('dark');
});

describe('the theme contribution', () => {
  it('declares the choice and the Dark Mode switch, both in the View tab group "Appearance", with no key', () => {
    expect(declared.id).toBe('theme');
    expect(declared.commands?.map((c) => [c.id, c.title, c.keys ?? null])).toEqual([
      ['view.setTheme', 'theme.setTheme', null],
      ['view.toggleDarkMode', 'theme.toggleDark', null],
    ]);
    for (const command of declared.commands ?? []) {
      expect(command.category).toBe('theme.category');
      expect(command.global).toBe(true);
    }
    expect(declared.ribbon).toEqual([
      { tab: 'view', group: 'theme.group', command: 'view.setTheme', order: 90 },
      { tab: 'view', group: 'theme.group', command: 'view.toggleDarkMode', order: 91 },
    ]);
  });

  it('puts the switch at the right end of the status bar', () => {
    expect(declared.statusItems).toEqual([{ id: 'theme', side: 'right', order: 90, component: { fake: 'ThemeStatus' } }]);
  });

  it('has a message for every title, category and group', () => {
    const keys = [
      ...(declared.commands ?? []).flatMap((c) => [c.title, c.category ?? '']),
      ...(declared.ribbon ?? []).map((r) => r.group),
      'theme.switchToLight',
      'theme.switchToDark',
    ];
    expect(keys.filter((key) => !hasKey(key))).toEqual([]);
  });
});

describe('view.toggleDarkMode', () => {
  const run = (): Promise<void> =>
    Promise.resolve(declared.commands?.find((c) => c.id === 'view.toggleDarkMode')?.run({} as never)) as Promise<void>;

  it('switches a dark window to the light theme, and says so', async () => {
    state.values.set({ 'appearance.theme': 'dark' });
    await run();
    expect(state.saved).toEqual([{ 'appearance.theme': 'light' }]);
    expect(state.shown).toEqual(['Theme: Light']);
  });

  it('switches a light window to the dark theme', async () => {
    state.values.set({ 'appearance.theme': 'light' });
    state.effective.set('light');
    await run();
    expect(state.saved).toEqual([{ 'appearance.theme': 'dark' }]);
    expect(state.shown).toEqual(['Theme: Dark']);
  });

  it('goes by the theme in force when the setting is "System"', async () => {
    // A dark desktop: the first click gives the light theme.
    await toggleDarkMode();
    expect(state.saved).toEqual([{ 'appearance.theme': 'light' }]);
    // A light desktop: the first click gives the dark theme.
    state.values.set({ 'appearance.theme': 'system' });
    state.effective.set('light');
    await toggleDarkMode();
    expect(state.saved[1]).toEqual({ 'appearance.theme': 'dark' });
  });
});

describe('view.setTheme', () => {
  const setTheme = (arg?: unknown): Promise<void> =>
    Promise.resolve(declared.commands?.find((c) => c.id === 'view.setTheme')?.run({} as never, arg)) as Promise<void>;

  it('saves a mode it is handed, and nothing when it is the mode already chosen', async () => {
    await setTheme('system');
    expect(state.saved).toEqual([]);
    await setTheme('dark');
    expect(state.saved).toEqual([{ 'appearance.theme': 'dark' }]);
    expect(state.shown).toEqual(['Theme: Dark']);
  });

  it('asks when it is handed no mode, and saves nothing when the pick is dismissed', async () => {
    await setTheme();
    await setTheme('sepia');
    expect(state.saved).toEqual([]);
  });
});

describe('activate', () => {
  it('applies the setting from the store, once per change, and stops with its disposer', () => {
    const dispose = contribution.activate();
    expect(state.applied).toEqual(['system']);
    state.values.set({ 'appearance.theme': 'dark' });
    state.values.set({ 'appearance.theme': 'dark', 'editor.fontSize': 14 });
    expect(state.applied).toEqual(['system', 'dark']);
    dispose();
    expect(state.stopEditor).toHaveBeenCalledTimes(1);
    state.values.set({ 'appearance.theme': 'light' });
    expect(state.applied).toEqual(['system', 'dark']);
  });
});
