// The commands between the program and the calculator as the app registers them.

import { describe, expect, it, vi } from 'vitest';
import type { CommandContext } from '$lib/app/types';
import { hasKey } from '$lib/i18n';

const link = vi.hoisted(() => ({
  sendSelection: vi.fn(),
  insert: vi.fn(),
  replace: vi.fn(),
  calculateSelection: vi.fn(),
  useState: vi.fn(),
}));
vi.mock('$lib/app/calculatorLink', () => ({ calculatorLink: link }));

import contribution from './calculatorLink';

const context = (activeDocId: string | null) => ({ activeDocId }) as CommandContext;

describe('the commands of the program link', () => {
  it.each([
    ['calculator.sendSelection', link.sendSelection],
    ['calculator.insertResult', link.insert],
    ['calculator.replaceSelection', link.replace],
    ['calculator.calculateSelection', link.calculateSelection],
    ['calculator.useState', link.useState],
  ])('%s is on while a document is open and runs its part of the service', (id, method) => {
    const command = contribution.commands.find((c) => c.id === id)!;
    expect(hasKey(command.title)).toBe(true);
    expect(command.enabled(context(null))).toBe(false);
    expect(command.enabled(context('d1'))).toBe(true);
    command.run();
    expect(method).toHaveBeenCalledTimes(1);
    // The command's own arguments never reach the service as a row.
    expect(method).toHaveBeenCalledWith();
  });

  it('puts only Send Selection into the right-click menu', () => {
    expect(contribution.commands.filter((c) => 'contextMenu' in c).map((c) => c.id)).toEqual(['calculator.sendSelection']);
  });
});
