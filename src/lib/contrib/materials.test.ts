// The contribution of the materials table: the command opens Settings on the Materials page, and
// a save of `materials.json` in the editor reads the table again.

import { describe, expect, it, vi } from 'vitest';

const fake = vi.hoisted(() => ({
  opened: [] as unknown[],
  saved: null as ((id: string, path: string) => void) | null,
  reloads: 0,
}));

vi.mock('$lib/app/modals', () => ({
  modals: {
    open: async (component: unknown, props: unknown) => {
      fake.opened.push({ component, props });
    },
  },
}));

vi.mock('$lib/app/fileOps', () => ({
  files: {
    onDidSave: (cb: (id: string, path: string) => void) => {
      fake.saved = cb;
      return () => (fake.saved = null);
    },
  },
}));

vi.mock('$lib/stores/materials', () => ({
  materials: {
    isMaterialsDocument: (id: string) => id === 'doc-materials',
    reload: async () => {
      fake.reloads += 1;
    },
  },
}));

vi.mock('$lib/components/dialogs/SettingsDialog.svelte', () => ({
  default: 'SettingsDialog',
  MATERIALS_TAB: 'materials',
  settingsModal: (initialTab: string) => ({ props: { initialTab }, options: {} }),
}));

import contribution from './materials';

describe('the materials contribution', () => {
  it('has one command, always enabled, that opens Settings on the Materials page', async () => {
    const [command] = contribution.commands;
    expect(command).toMatchObject({ id: 'materials.manage', title: 'materials.edit', global: true });
    expect(command).not.toHaveProperty('enabled');
    expect(command).not.toHaveProperty('keys');
    await command!.run();
    expect(fake.opened).toEqual([{ component: 'SettingsDialog', props: { initialTab: 'materials' } }]);
  });

  it('reads the table again after a save of the materials file, and of no other', () => {
    const stop = contribution.activate();
    fake.saved!('doc-other', '/x/settings.json');
    expect(fake.reloads).toBe(0);
    fake.saved!('doc-materials', '/x/materials.json');
    expect(fake.reloads).toBe(1);
    (stop as () => void)();
    expect(fake.saved).toBeNull();
  });
});
