// The calculator's contribution: the page and the panel it registers, the commands that show them,
// and when they are enabled. The program link's commands are `calculatorLink.ts`.

import { get, writable } from 'svelte/store';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { commands, resetCommandsForTest } from '$lib/app/registry/commands';
import { pageRegistry, resetPagesForTest } from '$lib/app/registry/pages';
import { panels, resetPanelsForTest } from '$lib/app/registry/panels';
import { hasKey } from '$lib/i18n';
import { defaultLayout, layout } from '$lib/stores/layout';
import { pages } from '$lib/stores/pages';
import type { TapeRow } from '$lib/core/calculator/types';
import type { Contribution } from '$lib/app/types';

const fake = vi.hoisted(() => ({
  tape: null as unknown as import('svelte/store').Writable<readonly unknown[]>,
  cleared: 0,
}));

vi.mock('$lib/components/calculator/CalculatorPage.svelte', () => ({ default: { fake: 'CalculatorPage' } }));
vi.mock('$lib/components/calculator/CalculatorPanel.svelte', () => ({ default: { fake: 'CalculatorPanel' } }));
vi.mock('$lib/components/panels/BackplotPanel.svelte', () => ({ default: { fake: 'BackplotPanel' } }));
vi.mock('$lib/app/calculator', async () => {
  const { writable: w } = await import('svelte/store');
  fake.tape = w<readonly unknown[]>([]);
  return { calculator: { tape: { subscribe: fake.tape.subscribe }, clear: () => (fake.cleared += 1) } };
});

const { default: contribution, toggleCalculator } = await import('./calculator');
const { toggleBackplot, default: backplot } = await import('./backplot');
const declared: Contribution = contribution;

const row = { type: 'value' } as unknown as TapeRow;

beforeEach(() => {
  resetCommandsForTest();
  commands.register(declared.commands ?? []);
  for (const def of declared.panels ?? []) panels.add(def);
  for (const def of declared.pages ?? []) pageRegistry.add(def);
  fake.tape.set([]);
  fake.cleared = 0;
});

afterEach(() => {
  pages.close('calculator');
  resetPagesForTest();
  resetPanelsForTest();
  resetCommandsForTest();
  layout.restore(defaultLayout());
});

describe('the calculator contribution', () => {
  it('registers one page and one panel of the right region, with a message for every title', () => {
    expect((declared.pages ?? []).map((p) => [p.id, p.title])).toEqual([['calculator', 'calculator.title']]);
    expect((declared.panels ?? []).map((p) => [p.id, p.region, p.title, p.order])).toEqual([
      ['calculator', 'right', 'calculator.title', 20],
    ]);
    const keys = (declared.commands ?? []).flatMap((c) => [c.title, c.category ?? '']);
    expect(keys.filter((key) => !hasKey(key))).toEqual([]);
    expect((declared.commands ?? []).map((c) => c.keys)).toEqual([undefined, undefined, undefined]);
  });

  it('Open shows the page, and a second run shows the one that is open', async () => {
    expect(commands.isEnabled('calculator.open')).toBe(true);
    expect(await commands.run('calculator.open')).toBe(true);
    pages.hide();
    expect(await commands.run('calculator.open')).toBe(true);
    expect(get(pages.open).map((p) => p.id)).toEqual(['calculator']);
    expect(pages.getActiveId()).toBe('calculator');
  });

  it('Clear Tape is enabled while the tape has rows, and clears it', async () => {
    expect(commands.isEnabled('calculator.clearTape')).toBe(false);
    fake.tape.set([row]);
    expect(commands.isEnabled('calculator.clearTape')).toBe(true);
    await commands.run('calculator.clearTape');
    expect(fake.cleared).toBe(1);
  });

  it('tells the ribbon when the tape gets rows and when it is empty again, until disposed', () => {
    const seen = writable(0);
    let count = 0;
    const stop = commands.changed.subscribe((n) => seen.set(n));
    const stopCount = seen.subscribe(() => count++);
    const dispose = declared.activate?.() as () => void;
    const base = count;
    fake.tape.set([row]);
    fake.tape.set([row, row]);
    fake.tape.set([]);
    expect(count - base).toBe(2);
    dispose();
    fake.tape.set([row]);
    expect(count - base).toBe(2);
    stop();
    stopCount();
  });
});

describe('view.toggleCalculator', () => {
  it('shows the panel, and hides the region on the second run', () => {
    toggleCalculator();
    expect(get(layout.state).right).toMatchObject({ visible: true, active: 'calculator' });
    toggleCalculator();
    expect(get(layout.state).right.visible).toBe(false);
  });

  it('hides it at once when it is the panel on show without ever having been picked', () => {
    layout.restore({ right: { visible: true, width: 480, active: null } });
    toggleCalculator();
    expect(get(layout.state).right.visible).toBe(false);
  });

  // The two right panels: each toggle turns its own panel on or the region off, never the other one on.
  it('hides the region, as the Backplot toggle does, with both panels registered', () => {
    for (const def of backplot.panels) panels.add(def);
    toggleCalculator();
    toggleCalculator();
    expect(get(layout.state).right.visible).toBe(false);
    toggleBackplot();
    expect(get(layout.state).right).toMatchObject({ visible: true, active: 'backplot' });
    toggleBackplot();
    expect(get(layout.state).right.visible).toBe(false);
    toggleBackplot();
    toggleCalculator();
    expect(get(layout.state).right).toMatchObject({ visible: true, active: 'calculator' });
  });
});
