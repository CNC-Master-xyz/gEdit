// The materials table: `materials.manage` opens Settings on the Materials page
// (docs/planning/calculator.md, "The materials table"). One feature per file (plan AD-3); see
// ./README.md. Owner: Materials. Palette only, no key; the material picker of a card runs it too.
// A save of `materials.json` in the editor reads the table again.

import Boxes from 'lucide-svelte/icons/boxes';
import { asIcon } from '$lib/app/icons';
import { files } from '$lib/app/fileOps';
import { modals } from '$lib/app/modals';
import SettingsDialog, { MATERIALS_TAB, settingsModal } from '$lib/components/dialogs/SettingsDialog.svelte';
import { materials } from '$lib/stores/materials';
import type { Contribution, Disposable } from '$lib/app/types';

/** Settings, on the Materials page. */
async function openMaterialsPage(): Promise<void> {
  const { props, options } = settingsModal(MATERIALS_TAB);
  await modals.open(SettingsDialog, props, options);
}

export default {
  id: 'materials',
  commands: [
    {
      id: 'materials.manage',
      title: 'materials.edit',
      category: 'materials.category',
      icon: asIcon(Boxes),
      global: true,
      run: () => openMaterialsPage(),
    },
  ],
  activate(): Disposable {
    return files.onDidSave((id) => {
      if (materials.isMaterialsDocument(id)) void materials.reload();
    });
  },
} satisfies Contribution;
