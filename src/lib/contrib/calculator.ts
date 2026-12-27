// The calculator: a page in a tab of its own and a small panel in the right region
// (docs/planning/calculator.md). One feature per file (plan AD-3); see ./README.md. Owner: Shell.
//
// This file declares the two surfaces and the commands that show them; what goes between the
// program and the calculator is `calculatorLink.ts`. The engine and the tape are `app/calculator.ts`.

import CalculatorIcon from 'lucide-svelte/icons/calculator';
import Eraser from 'lucide-svelte/icons/eraser';
import { get } from 'svelte/store';
import { calculator } from '$lib/app/calculator';
import { asIcon } from '$lib/app/icons';
import { notifyContextChanged } from '$lib/app/registry/commands';
import { panels } from '$lib/app/registry/panels';
import CalculatorPage from '$lib/components/calculator/CalculatorPage.svelte';
import CalculatorPanel from '$lib/components/calculator/CalculatorPanel.svelte';
import { shownRightPanel } from '$lib/contrib/backplot';
import { CALCULATOR_PAGE_ID, CALCULATOR_PANEL_ID } from '$lib/core/calculator/types';
import { layout } from '$lib/stores/layout';
import { pages } from '$lib/stores/pages';
import type { Contribution, Disposable } from '$lib/app/types';

/** Shows the panel; hides the right region when it is the panel on show. */
export function toggleCalculator(): void {
  if (shownRightPanel(get(layout.state), get(panels.panels)) === CALCULATOR_PANEL_ID) layout.hide('right');
  else layout.show(CALCULATOR_PANEL_ID);
}

const hasRows = (): boolean => get(calculator.tape).length > 0;

export default {
  id: 'calculator',
  commands: [
    {
      id: 'calculator.open',
      title: 'calculator.command.open',
      category: 'calculator.category',
      icon: asIcon(CalculatorIcon),
      global: true,
      run: () => void pages.show(CALCULATOR_PAGE_ID),
    },
    {
      id: 'view.toggleCalculator',
      title: 'calculator.command.toggle',
      category: 'view.category',
      icon: asIcon(CalculatorIcon),
      global: true,
      run: () => toggleCalculator(),
    },
    {
      id: 'calculator.clearTape',
      title: 'calculator.command.clearTape',
      category: 'calculator.category',
      icon: asIcon(Eraser),
      global: true,
      enabled: hasRows,
      run: () => calculator.clear(),
    },
  ],
  panels: [
    {
      id: CALCULATOR_PANEL_ID,
      region: 'right',
      title: 'calculator.title',
      icon: asIcon(CalculatorIcon),
      component: CalculatorPanel,
      order: 20,
    },
  ],
  pages: [{ id: CALCULATOR_PAGE_ID, title: 'calculator.title', icon: asIcon(CalculatorIcon), component: CalculatorPage }],
  // Tools tab, group Calculator: 50 to 56, shared with `calculatorLink.ts` (51 to 55).
  ribbon: [
    { tab: 'tools', group: 'calculator.group', command: 'calculator.open', order: 50, size: 'large' },
    { tab: 'tools', group: 'calculator.group', command: 'calculator.clearTape', order: 56 },
    { tab: 'view', group: 'view.groupPanels', command: 'view.toggleCalculator', order: 17 },
  ],
  activate(): Disposable {
    // Clear Tape is enabled while the tape has rows, which the command context does not carry.
    let rows = hasRows();
    return calculator.tape.subscribe((tape) => {
      if (rows === tape.length > 0) return;
      rows = tape.length > 0;
      notifyContextChanged();
    });
  },
} satisfies Contribution;
