// The Dark Mode switch of the status bar: `status-item` with `data-item="theme"` and
// `data-theme`, a switch that says which theme is in force and what a click does. Rendered with
// `svelte/server`, so there is no DOM; the click runs `view.toggleDarkMode`, which
// `contrib/theme.test.ts` covers.

import { render } from 'svelte/server';
import { describe, expect, it, vi } from 'vitest';

const fake = vi.hoisted(() => ({ effective: undefined as unknown as { set(v: 'light' | 'dark'): void } }));

vi.mock('$lib/app/theme', async () => {
  const { writable } = await import('svelte/store');
  const effective = writable<'light' | 'dark'>('dark');
  fake.effective = effective;
  return { effectiveTheme: { subscribe: effective.subscribe } };
});
vi.mock('$lib/app/registry/commands', () => ({ commands: { run: async () => true } }));

const { default: ThemeStatus } = await import('./ThemeStatus.svelte');

describe('ThemeStatus', () => {
  it('is a status item that is on in the dark theme and offers the light one', () => {
    fake.effective.set('dark');
    const html = render(ThemeStatus).body;
    expect(html).toContain('data-testid="status-item"');
    expect(html).toContain('data-item="theme"');
    expect(html).toContain('data-theme="dark"');
    expect(html).toContain('role="switch"');
    expect(html).toContain('aria-checked="true"');
    expect(html).toContain('aria-label="Dark Mode"');
    expect(html).toContain('title="Switch to the light theme"');
  });

  it('is off in the light theme and offers the dark one', () => {
    fake.effective.set('light');
    const html = render(ThemeStatus).body;
    expect(html).toContain('data-theme="light"');
    expect(html).toContain('aria-checked="false"');
    expect(html).toContain('title="Switch to the dark theme"');
  });
});
