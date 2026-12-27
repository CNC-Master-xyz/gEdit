<!--
  The document tabs (plan §5 WP1.2, §7.9), and behind them the tabs of the open pages
  (docs/planning/calculator.md, "Build plan of step 1").

  Reads `docs` and `pages` directly, so adding a document anywhere in the app shows a tab. Closing
  a document goes through the command registry (`file.close`, WP1.6) so that the unsaved-changes
  guard runs exactly once, wherever the close came from. A page has nothing to save, so its tab
  is closed in the page store. While a page is on show its tab is the selected one; the active
  document stays what it was.

  Reordering uses pointer events on purpose: HTML5 drag and drop swallows the native
  file drop on Windows (plan AD-6).
-->
<script lang="ts">
  import { tick } from 'svelte';
  import { commands } from '$lib/app/registry/commands';
  import { docs } from '$lib/stores/documents';
  import { neighbourTab, pages, shownTabs, tabKey, type ShownTab } from '$lib/stores/pages';
  import { t } from '$lib/i18n';
  import { CALCULATOR_TEST_IDS as ids } from '$lib/core/calculator/types';
  import type { DocId } from '$lib/app/types';

  const list = docs.list;
  const activeId = docs.activeId;
  const openPages = pages.open;
  const pageId = pages.activeId;

  /** How far the pointer must travel before a press turns into a reorder. */
  const DRAG_THRESHOLD = 4;

  let bar = $state<HTMLElement | undefined>(undefined);
  let press: { id: DocId; x: number; dragging: boolean } | null = null;

  function close(id: DocId): void {
    void commands.run('file.close', id);
  }

  function tabElements(): HTMLElement[] {
    return bar ? [...bar.querySelectorAll<HTMLElement>('[data-testid="doc-tab"]')] : [];
  }

  /** The slot the pointer is over: the first tab whose midpoint lies right of `x`. */
  function indexAt(x: number): number {
    const tabs = tabElements();
    for (let i = 0; i < tabs.length; i++) {
      const rect = tabs[i].getBoundingClientRect();
      if (x < rect.left + rect.width / 2) return i;
    }
    return Math.max(tabs.length - 1, 0);
  }

  function onPointerDown(event: PointerEvent, id: DocId): void {
    // The close button keeps its own pointer and click: capturing here would retarget
    // the follow-up click to the tab.
    if (event.button !== 0 || (event.target as HTMLElement | null)?.closest('.close')) return;
    press = { id, x: event.clientX, dragging: false };
    capture(event.currentTarget as HTMLElement, event.pointerId, true);
  }

  /**
   * Pointer capture keeps the move and up events on the tab that started the drag.
   * A synthetic event (the runtime harness) has no live pointer, so both calls throw
   * `NotFoundError`; the reorder still works, because every tab shares this handler.
   */
  function capture(element: HTMLElement, pointerId: number, on: boolean): void {
    try {
      if (on) element.setPointerCapture(pointerId);
      else if (element.hasPointerCapture(pointerId)) element.releasePointerCapture(pointerId);
    } catch {
      // no live pointer: nothing to capture or release
    }
  }

  function onPointerMove(event: PointerEvent): void {
    const current = press;
    if (!current) return;
    if (!current.dragging && Math.abs(event.clientX - current.x) < DRAG_THRESHOLD) return;
    current.dragging = true;
    const from = docs.all().findIndex((doc) => doc.id === current.id);
    const to = indexAt(event.clientX);
    if (from >= 0 && to !== from) docs.move(current.id, to);
  }

  function endDrag(event: PointerEvent): void {
    if (!press) return;
    capture(event.currentTarget as HTMLElement, event.pointerId, false);
    press = null;
  }

  function onClick(event: MouseEvent, id: DocId): void {
    // A reorder ends with a click on the tab; it must not also re-activate blindly.
    if (event.defaultPrevented) return;
    docs.activate(id);
  }

  function onAuxClick(event: MouseEvent, id: DocId): void {
    if (event.button !== 1) return;
    event.preventDefault();
    close(id);
  }

  function onMouseDown(event: MouseEvent): void {
    if (event.button === 1) event.preventDefault(); // no middle-click autoscroll
  }

  function tabElement(tab: ShownTab): HTMLElement | null {
    const selector =
      tab.kind === 'page'
        ? `[data-testid="${ids.pageTab}"][data-page="${tab.id}"]`
        : `[data-testid="doc-tab"][data-doc-id="${tab.id}"]`;
    return bar?.querySelector<HTMLElement>(selector) ?? null;
  }

  function show(tab: ShownTab): void {
    if (tab.kind === 'page') pages.show(tab.id);
    else docs.activate(tab.id);
  }

  async function onKeyDown(event: KeyboardEvent, tab: ShownTab): Promise<void> {
    const action = tabKey(event);
    if (action === null) return;
    if (action === 'show') {
      event.preventDefault();
      show(tab);
      return;
    }
    const all = shownTabs(
      docs.all().map((doc) => doc.id),
      $openPages.map((page) => page.id),
    );
    const next = neighbourTab(all, tab, action === 'next' ? 1 : -1, false);
    if (!next) return;
    event.preventDefault();
    show(next);
    // The keyboard goes along, also past a page that has just taken it for itself.
    await tick();
    tabElement(next)?.focus();
  }

  function onPageAuxClick(event: MouseEvent, id: string): void {
    if (event.button !== 1) return;
    event.preventDefault();
    pages.close(id);
  }

  function externalTitle(external: string): string {
    return external === 'deleted' ? t('tabs.externalDeleted') : t('tabs.externalChanged');
  }

  // Keep the tab on show visible when it changes or the list scrolls it out of view.
  $effect(() => {
    const page = $pageId;
    const doc = $activeId;
    if (!bar) return;
    const id = page ?? doc;
    if (id === null) return;
    tabElement({ kind: page === null ? 'document' : 'page', id })?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
  });
</script>

<div class="tab-bar" data-testid="tab-bar" role="tablist" bind:this={bar}>
  {#each $list as doc (doc.id)}
    {@const active = $pageId === null && doc.id === $activeId}
    <div
      class="tab"
      class:active
      role="tab"
      tabindex={active ? 0 : -1}
      aria-selected={active}
      title={doc.path ?? doc.title}
      data-testid="doc-tab"
      data-doc-id={doc.id}
      data-path={doc.path ?? ''}
      data-dirty={doc.dirty ? '1' : '0'}
      data-active={active ? '1' : '0'}
      data-external={doc.external}
      data-readonly={doc.readOnly ? '1' : '0'}
      onclick={(event) => onClick(event, doc.id)}
      onauxclick={(event) => onAuxClick(event, doc.id)}
      onmousedown={onMouseDown}
      onkeydown={(event) => onKeyDown(event, { kind: 'document', id: doc.id })}
      onpointerdown={(event) => onPointerDown(event, doc.id)}
      onpointermove={onPointerMove}
      onpointerup={endDrag}
      onpointercancel={endDrag}
    >
      {#if doc.external !== 'none'}
        <span class="external" class:deleted={doc.external === 'deleted'} title={externalTitle(doc.external)}>
          {doc.external === 'deleted' ? '⚠' : '↻'}
        </span>
      {/if}
      {#if doc.readOnly}
        <span class="locked" title={t('readOnly.tabTitle')}>🔒</span>
      {/if}
      <span class="name">{doc.title}</span>
      <span class="dirty" class:shown={doc.dirty} title={t('tabs.unsaved')} aria-hidden="true">●</span>
      <button
        class="close"
        type="button"
        data-testid="doc-tab-close"
        data-doc-id={doc.id}
        aria-label={t('tabs.close')}
        title={t('tabs.close')}
        onclick={(event) => {
          event.stopPropagation();
          close(doc.id);
        }}
      >
        ✕
      </button>
    </div>
  {/each}
  {#each $openPages as page (page.id)}
    {@const active = page.id === $pageId}
    <div
      class="tab"
      class:active
      role="tab"
      tabindex={active ? 0 : -1}
      aria-selected={active}
      title={t(page.title)}
      data-testid={ids.pageTab}
      data-page={page.id}
      data-active={active ? '1' : '0'}
      onclick={() => pages.show(page.id)}
      onauxclick={(event) => onPageAuxClick(event, page.id)}
      onmousedown={onMouseDown}
      onkeydown={(event) => onKeyDown(event, { kind: 'page', id: page.id })}
    >
      {#if page.icon}
        {@const Icon = page.icon}
        <span class="icon" aria-hidden="true"><Icon /></span>
      {/if}
      <span class="name">{t(page.title)}</span>
      <button
        class="close"
        type="button"
        data-testid={ids.pageTabClose}
        data-page={page.id}
        aria-label={t('tabs.close')}
        title={t('tabs.close')}
        onclick={(event) => {
          event.stopPropagation();
          pages.close(page.id);
        }}
      >
        ✕
      </button>
    </div>
  {/each}
</div>

<style>
  .tab-bar {
    display: flex;
    align-items: stretch;
    flex: 0 0 auto;
    min-width: 0;
    overflow-x: auto;
    overflow-y: hidden;
    background-color: var(--bg-panel);
    border-bottom: 1px solid var(--border-color);
    scrollbar-width: thin;
  }
  .tab {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 0 0 auto;
    max-width: 220px;
    padding: 0 6px 0 10px;
    height: 30px;
    font-size: 12px;
    color: var(--text-muted);
    background-color: transparent;
    border-right: 1px solid var(--border-color);
    border-top: 2px solid transparent;
    cursor: pointer;
    user-select: none;
    touch-action: none;
  }
  .tab:hover {
    color: var(--text-main);
  }
  .tab.active {
    color: var(--text-active);
    background-color: var(--bg-app);
    border-top-color: var(--accent);
  }
  .tab:focus-visible {
    outline: 1px solid var(--accent-text);
    outline-offset: -2px;
  }
  .icon {
    display: flex;
    flex: 0 0 auto;
  }
  .icon :global(svg) {
    width: 13px;
    height: 13px;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dirty {
    flex: 0 0 auto;
    font-size: 14px;
    line-height: 1;
    color: var(--text-main);
    visibility: hidden;
  }
  .dirty.shown {
    visibility: visible;
  }
  .external {
    flex: 0 0 auto;
    font-size: 11px;
    color: var(--accent-text);
  }
  .external.deleted {
    color: var(--danger-text);
  }
  .locked {
    flex: 0 0 auto;
    font-size: 10px;
    line-height: 1;
  }
  .close {
    display: flex;
    align-items: center;
    justify-content: center;
    flex: 0 0 auto;
    width: 16px;
    height: 16px;
    padding: 0;
    font-size: 10px;
    line-height: 1;
    color: inherit;
    background: transparent;
    border: 0;
    border-radius: 3px;
    cursor: pointer;
    opacity: 0.6;
  }
  .close:hover {
    opacity: 1;
    background-color: var(--border-color);
  }
</style>
