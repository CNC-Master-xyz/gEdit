// Moving between the tabs: the open documents and the open pages (plan §7.11: Ctrl+Tab,
// Ctrl+Shift+Tab, Mod+Alt+O).
// One feature per file (plan AD-3); see ./README.md.
//
// The tab bar itself is `components/editor/TabBar.svelte`, which the shell renders as
// part of the layout (AD-6); this file only contributes the commands.

import { tick } from 'svelte';
import { get } from 'svelte/store';
import { modals } from '$lib/app/modals';
import { notifyContextChanged } from '$lib/app/registry/commands';
import { editor } from '$lib/monaco/editorService';
import { docs } from '$lib/stores/documents';
import { neighbourTab, pages, shownTabs, type ShownTab } from '$lib/stores/pages';
import { t } from '$lib/i18n';
import type { Contribution, Disposable, QuickPickItem } from '$lib/app/types';

function allTabs(): ShownTab[] {
  return shownTabs(
    docs.all().map((doc) => doc.id),
    get(pages.open).map((page) => page.id),
  );
}

/** The tab on show: the page, else the active document. */
function shownTab(): ShownTab {
  const page = pages.getActiveId();
  return page === null ? { kind: 'document', id: docs.getActiveId() ?? '' } : { kind: 'page', id: page };
}

/** More than one tab is open, so there is somewhere to go. */
function manyTabs(): boolean {
  return allTabs().length > 1;
}

/** Shows a tab. A document gets the keyboard; a page takes it itself. */
async function showTab(tab: ShownTab): Promise<void> {
  if (tab.kind === 'page') {
    pages.show(tab.id);
    return;
  }
  const fromPage = pages.getActiveId() !== null;
  docs.activate(tab.id);
  // An editor under a page takes no focus before the DOM has followed.
  if (fromPage) await tick();
  editor.focus();
}

/** Shows the tab `delta` places along, wrapping at both ends. */
async function step(delta: number): Promise<void> {
  if (!manyTabs()) return;
  const next = neighbourTab(allTabs(), shownTab(), delta, true);
  if (next) await showTab(next);
}

async function switchTab(): Promise<void> {
  const tabs = allTabs();
  if (tabs.length === 0) return;
  const items: QuickPickItem<ShownTab>[] = tabs.map((tab) => {
    if (tab.kind === 'page') {
      const page = get(pages.open).find((open) => open.id === tab.id);
      return { label: page === undefined ? tab.id : t(page.title), value: tab };
    }
    const doc = docs.get(tab.id);
    return { label: doc?.title ?? tab.id, description: doc?.path ?? undefined, value: tab };
  });
  const shown = shownTab();
  const initialIndex = Math.max(
    0,
    tabs.findIndex((tab) => tab.kind === shown.kind && tab.id === shown.id),
  );
  const picked = await modals.quickPick(items, {
    placeholder: t('tabs.switchPlaceholder'),
    initialIndex,
  });
  if (picked === undefined) return;
  await showTab(picked);
}

export default {
  id: 'tabs',
  commands: [
    {
      id: 'view.nextTab',
      title: 'tabs.nextTab',
      category: 'tabs.category',
      keys: 'Ctrl+Tab',
      global: true,
      enabled: manyTabs,
      run: () => step(1),
    },
    {
      id: 'view.prevTab',
      title: 'tabs.prevTab',
      category: 'tabs.category',
      keys: 'Ctrl+Shift+Tab',
      global: true,
      enabled: manyTabs,
      run: () => step(-1),
    },
    {
      id: 'view.switchTab',
      title: 'tabs.switchTab',
      category: 'tabs.category',
      keys: 'Mod+Alt+O',
      global: true,
      enabled: manyTabs,
      run: () => switchTab(),
    },
  ],
  activate(): Disposable {
    // The commands' enablement counts the pages, which the command context does not carry.
    return pages.open.subscribe(() => notifyContextChanged());
  },
} satisfies Contribution;
