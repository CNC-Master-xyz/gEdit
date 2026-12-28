// Use State at Cursor fills a card, and the cards are on the calculator page only: a fill asked for
// from the ribbon or the palette shows the page. The program line was written for this test.

import { get, writable } from 'svelte/store';
import { describe, expect, it, vi } from 'vitest';
import { calculatorRig, tapeRig } from '../../../tests/unit/helpers/calculatorRig';
import { createCalculatorContext } from './calculatorContext';
import { createCalculatorLink, showCalculator } from './calculatorLink';
import { pageRegistry } from '$lib/app/registry/pages';
import { CALCULATOR_PAGE_ID, type CardDef, type CardSession } from '$lib/core/calculator/types';
import { t } from '$lib/i18n';
import { createLineLinks } from '$lib/monaco/lineLinks';
import { pages } from '$lib/stores/pages';

function open(filled: string[]) {
  const rig = calculatorRig({ text: 'G21 G94 G97 S3000 M3' });
  const card = { id: 'c', title: 'Card', group: 'cutting', fields: [{ id: 'n', label: 'Speed', state: 'speed' }] } as CardDef;
  const show = vi.fn();
  const link = createCalculatorLink({
    ...rig.contextDeps(),
    editor: rig.editor,
    calculator: tapeRig(),
    cards: { session: writable({ card } as CardSession), fill: () => ({ filled, emptied: [], otherUnits: [] }) },
    context: createCalculatorContext(rig.contextDeps()),
    links: createLineLinks({ editor: rig.editor, docs: rig.docs }),
    showCalculator: show,
    applyLines: rig.applyLines,
    status: rig.status,
    t,
  });
  return { link, show };
}

describe('Use State at Cursor with the page closed', () => {
  it('shows the page after a fill', () => {
    const { link, show } = open(['n']);
    expect(link.useState()).toEqual({ ok: true });
    expect(show.mock.calls).toEqual([[{ page: true }]]);
  });

  it('shows nothing when nothing was filled', () => {
    const { link, show } = open([]);
    expect(link.useState().ok).toBe(false);
    expect(show).not.toHaveBeenCalled();
  });

  it('opens the calculator page for it', () => {
    pageRegistry.add({ id: CALCULATOR_PAGE_ID, title: 'calculator.title', component: {} as never });
    showCalculator({ page: true });
    expect(pages.getActiveId()).toBe(CALCULATOR_PAGE_ID);
    expect(get(pages.open).map((page) => page.id)).toEqual([CALCULATOR_PAGE_ID]);
  });
});
