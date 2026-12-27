// The running app's import actions read the materials table again after an import wrote files:
// the card and the picker would otherwise keep the table of before the import.

import { describe, expect, it, vi } from 'vitest';

vi.mock('$lib/platform/commands', async (original) => ({
  ...(await original<typeof import('$lib/platform/commands')>()),
  configImportApply: async () => ({ written: 1, unchanged: 0, backup: null }),
}));

import { configurationActions } from './configuration';
import { materials } from '$lib/stores/materials';
import type { ConfigImportPreview } from '$lib/platform/commands';

describe('after an import', () => {
  it('reads the materials table again', async () => {
    const reload = vi.spyOn(materials, 'reload').mockResolvedValue();
    const preview = { fingerprint: 'f' } as ConfigImportPreview;
    await configurationActions.applyImport({ src: '/in/c.zip', preview }, ['materials'], false);
    expect(reload).toHaveBeenCalledTimes(1);
    reload.mockRestore();
  });
});
