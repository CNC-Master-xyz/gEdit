// A page tab covers the editors (the calculator). A command that works on the editor or on what it
// shows must put the page away, or nobody sees what it did. Here the real editor service (with no
// Monaco in it) and the real page store run the commands as the ribbon does.
//
// A new command that goes through `editor.focus()`, `triggerAction()`, `focusNextGroup()` or
// `openGroups()` is covered by itself; one that changes what is under the page another way calls
// `pages.hide()` and is listed below.

import { get } from 'svelte/store';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { focusEditorOnceAttached } from '$lib/app/compare';
import { commands, resetCommandsForTest, setContextProvider } from '$lib/app/registry/commands';
import { pageRegistry, resetPagesForTest } from '$lib/app/registry/pages';
import { editor } from '$lib/monaco/editorService';
import { docs } from '$lib/stores/documents';
import { layout } from '$lib/stores/layout';
import { pages } from '$lib/stores/pages';
import type { CommandContext, Contribution } from '$lib/app/types';

// The forms and questions of the commands: the whole-address find is answered, the rest cancelled.
vi.mock('$lib/app/modals', () => ({
  modals: {
    form: async () => ({ query: 'G1' }),
    prompt: async () => undefined,
    quickPick: async () => undefined,
    isOpen: { subscribe: (cb: (open: boolean) => void) => (cb(false), () => {}) },
  },
}));

const contributions: Contribution[] = [
  (await import('./editing')).default,
  (await import('./palette')).default,
  (await import('./search')).default,
  (await import('./splitView')).default,
  (await import('./bookmarks')).default,
  (await import('./cycleForms')).default,
  (await import('./inspector')).default,
  (await import('./compare')).default,
];

/** The commands that work inside an open comparison. */
const IN_COMPARISON = [
  'compare.close',
  'compare.nextDiff',
  'compare.prevDiff',
  'compare.toggleInline',
  'compare.toggleReview',
  'compare.toggleAligned',
  'compare.copyToModified',
  'compare.copyToOriginal',
  'compare.copyWordToModified',
  'compare.copyWordToOriginal',
];

/** The View tab's switches are settings, confirmed in the status bar: they leave the page. */
const SETTINGS = ['view.toggleWhitespace', 'view.toggleWordWrap', 'view.toggleMinimap', 'view.toggleStickyScroll'];

const EDITING = (contributions[0].commands ?? []).map((def) => def.id).filter((id) => !SETTINGS.includes(id));

const PUT_THE_PAGE_AWAY = [
  ...EDITING,
  'view.commandPalette',
  'search.wholeAddressInFind',
  'view.splitEditor',
  'view.splitEditorDown',
  'view.focusNextPane',
  'view.focusPreviousPane',
  'view.closeSplit',
  'bookmark.toggle',
  'bookmark.clear',
  'bookmark.rename',
  'bookmark.addAllMatches',
  'nc.editCycle',
  'inspector.editValue',
  ...IN_COMPARISON,
];

let docId = '';
let compareOpen = false;

function context(): CommandContext {
  return { activeDocId: docId, profileId: 'fanuc-gcode', hasSelection: false, editorFocused: false, compareOpen, modalOpen: false, scriptRunning: false };
}

beforeEach(() => {
  resetCommandsForTest();
  resetPagesForTest();
  pageRegistry.add({ id: 'calc', title: 'calculator.title', component: {} as never });
  for (const contribution of contributions) commands.register(contribution.commands ?? []);
  setContextProvider(context);
  compareOpen = false;
  if (docId === '') {
    docId = docs.add({ path: null, profileId: 'fanuc-gcode', encoding: 'utf-8', eol: 'lf', textDirty: false, metaDirty: false } as never);
  }
  editor.closeGroups();
  // What fails without Monaco is not what is tested: that the command ran at all is.
  vi.spyOn(console, 'error').mockImplementation(() => {});
});

/** Shows the page, runs the command, and answers whether the page is still on show. */
async function stays(id: string): Promise<boolean> {
  pages.show('calc');
  expect(pages.getActiveId()).toBe('calc');
  await commands.run(id);
  return pages.getActiveId() === 'calc';
}

describe('a command that works on the editor, run under a page tab', () => {
  it.each(PUT_THE_PAGE_AWAY)('%s puts the page away', async (id) => {
    // Two panes, for the commands that are on only with them.
    if (id === 'view.closeSplit' || id.startsWith('view.focus')) await commands.run('view.splitEditor');
    compareOpen = IN_COMPARISON.includes(id);
    expect(commands.isEnabled(id), 'the command can be run').toBe(true);
    expect(await stays(id)).toBe(false);
    expect(get(pages.open).map((page) => page.id), 'the tab stays').toEqual(['calc']);
  });

  it('is put in view by a command added later that uses the editor', async () => {
    commands.register({ id: 'test.later', title: 'calculator.title', run: () => editor.triggerAction('editor.action.sortLinesAscending') });
    expect(await stays('test.later')).toBe(false);
  });

  // A new command of the comparison has to be put into one of the two lists.
  it('knows of every command of the comparison whether it works inside it', () => {
    const others = (contributions.at(-1)?.commands ?? []).map((def) => def.id).filter((id) => !IN_COMPARISON.includes(id));
    // Opening one asks the layout for the overlay, which puts the page away (`pages.test.ts`);
    // the export writes a file and shows nothing.
    expect(others).toEqual(['compare.with', 'compare.withDocument', 'compare.withFile', 'compare.withSaved', 'compare.exportDiff', 'compare.files']);
  });

  it('covers a comparison asked for under it, also the one that is open already', () => {
    for (const again of [1, 2]) {
      pages.show('calc');
      layout.openOverlay('compare');
      expect(pages.getActiveId(), `asked ${again} times`).toBeNull();
    }
    layout.closeOverlay();
  });

  it('leaves the page where the program is not touched', async () => {
    for (const id of ['view.toggleBookmarks', 'view.toggleInspector', 'view.toggleWordWrap']) expect(await stays(id), id).toBe(true);
  });
});

// A compared document closed under the page: the editors are built again behind it.
describe('the focus after a comparison', () => {
  function editors() {
    let attached: () => void = () => {};
    let focused = false;
    const target = {
      onDidAttach: (cb: () => void) => ((attached = cb), () => {}),
      focus: vi.fn(() => void (focused = true)),
      hasFocus: () => focused,
    };
    return { target, attach: () => attached() };
  }

  it('goes to the editor once it is there, and not under a page', () => {
    vi.useFakeTimers();
    const shown = editors();
    focusEditorOnceAttached(shown.target, () => false);
    shown.attach();
    expect(shown.target.focus).toHaveBeenCalledTimes(1);

    const covered = editors();
    focusEditorOnceAttached(covered.target, () => true);
    covered.attach();
    expect(covered.target.focus).not.toHaveBeenCalled();
    vi.useRealTimers();
  });
});
