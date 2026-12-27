// The page tab beside the document tabs: its test ids, and which tab is the selected one. Rendered
// with `svelte/server` (no DOM); the clicks and keys are the store's and the commands' (pages.test.ts).

import { render } from 'svelte/server';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { pageRegistry, resetPagesForTest } from '$lib/app/registry/pages';
import { docs } from '$lib/stores/documents';
import { pages } from '$lib/stores/pages';
import type { DocId } from '$lib/app/types';
import TabBar from './TabBar.svelte';

let id: DocId;

beforeEach(() => {
  pageRegistry.add({ id: 'calculator', title: 'calculator.title', component: {} as never });
  id = docs.add({
    path: '/jobs/a.nc',
    untitledIndex: 0,
    profileId: 'fanuc-gcode',
    encoding: { encoding: 'utf-8', hasBom: false },
    eol: 'lf',
    eolMixedOnLoad: false,
    nul: { leader: 0, trailer: 0, stripped: 0 },
    textDirty: false,
    metaDirty: false,
    disk: null,
    external: 'none',
    readOnly: false,
    readOnlyReason: null,
  });
});

afterEach(() => {
  pages.close('calculator');
  resetPagesForTest();
  docs.remove(id);
});

/** The opening tag that carries `data-testid="<testid>"`. */
const tag = (html: string, testid: string): string => new RegExp(`<[a-z]+[^>]*data-testid="${testid}"[^>]*>`).exec(html)?.[0] ?? '';

describe('the tab bar', () => {
  it('has no page tab while no page is open', () => {
    const html = render(TabBar).body;
    expect(html).not.toContain('data-testid="page-tab"');
    expect(tag(html, 'doc-tab')).toContain('data-active="1"');
  });

  it('draws the open page behind the documents, as the one selected tab while it is on show', () => {
    pages.show('calculator');
    const html = render(TabBar).body;
    expect(html.indexOf('data-testid="doc-tab"')).toBeLessThan(html.indexOf('data-testid="page-tab"'));
    const page = tag(html, 'page-tab');
    for (const part of ['role="tab"', 'data-page="calculator"', 'data-active="1"', 'aria-selected="true"', 'tabindex="0"']) {
      expect(page, part).toContain(part);
    }
    expect(html).toContain('>Calculator</span>');
    const close = tag(html, 'page-tab-close');
    expect(close).toContain('aria-label="Close"');
    expect(close).toContain('<button');
    const doc = tag(html, 'doc-tab');
    for (const part of ['data-active="0"', 'aria-selected="false"', 'tabindex="-1"']) expect(doc, part).toContain(part);
    // The document under the page is still the active one.
    expect(docs.getActiveId()).toBe(id);
  });

  it('keeps the tab of a page that is behind the documents', () => {
    pages.show('calculator');
    pages.hide();
    const html = render(TabBar).body;
    expect(tag(html, 'page-tab')).toContain('data-active="0"');
    expect(tag(html, 'page-tab')).toContain('tabindex="-1"');
    expect(tag(html, 'doc-tab')).toContain('data-active="1"');
  });
});
