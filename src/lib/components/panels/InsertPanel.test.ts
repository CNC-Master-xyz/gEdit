// The Insert panel of the left region: one group per template group of the active program, named
// by the group, every template a row with its `insert.template:<id>` command, a favourites group
// first, and nothing else: no Cycles group, no Edit Cycle (that is on the Insert tab). Rendered
// with `svelte/server` and a fake service; a click runs the command, which
// `contrib/templates.test.ts` covers.

import { readable } from 'svelte/store';
import { render } from 'svelte/server';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { commands, resetCommandsForTest } from '$lib/app/registry/commands';
import { loadTemplates, templateCommandId, type TemplateDef } from '$lib/core/templates';
import { docs } from '$lib/stores/documents';

const fake = vi.hoisted(() => ({ list: [] as unknown[], stars: [] as string[], dialect: 'demo' as string | null }));

vi.mock('$lib/app/templateService', async (original) => {
  const actual = await original<typeof import('$lib/app/templateService')>();
  return {
    ...actual,
    templates: {
      list: () => fake.list,
      dialectOf: () => fake.dialect,
      favorites: () => fake.stars,
      changed: readable(0),
    },
  };
});

const { default: InsertPanel, insertGroups } = await import('./InsertPanel.svelte');

const defs = (raw: unknown[]): TemplateDef[] => loadTemplates(raw);

const RAW = [
  { id: 'program-start', label: 'Program start', group: 'Program', toolbar: true, review: 'pending', description: 'Tape mark and safe start.', body: 'x' },
  { id: 'stop', label: 'Program stop', group: 'Program', body: 'x' },
  { id: 'program-end', label: 'Program end', group: 'Program', toolbar: true, body: 'x' },
  { id: 'rapid', label: 'Rapid move', group: 'Moves', body: 'x' },
  { id: 'drill', label: 'Drilling (G81)', group: 'Drilling', description: 'A hole.', body: 'x' },
];

function register(ids: string[]): void {
  commands.register(ids.map((id) => ({ id, title: id, run: () => {} })));
}

function markup(): string {
  return render(InsertPanel).body;
}

const groupsIn = (html: string): string[] =>
  [...html.matchAll(/data-testid="insert-panel-group" data-group="([^"]*)"/g)].map((m) => m[1]);
const commandsIn = (html: string): string[] =>
  [...html.matchAll(/data-testid="insert-panel-item" data-command="([^"]*)"/g)].map((m) => m[1]);

let docId: string | null = null;

function openDoc(): void {
  docId = docs.add({
    path: null,
    untitledIndex: 1,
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
}

beforeEach(() => {
  resetCommandsForTest();
  fake.list = defs(RAW);
  fake.stars = [];
  fake.dialect = 'demo';
  openDoc();
  register([...RAW.map((x) => templateCommandId(x.id)), 'nc.editCycle']);

});
afterEach(() => {
  if (docId !== null) docs.remove(docId);
  docId = null;
  resetCommandsForTest();
});

describe('insertGroups', () => {
  it('keeps the groups in order of first appearance, each with all its templates, the toolbar ones first', () => {
    const groups = insertGroups(defs(RAW), []);
    expect(groups.map((g) => [g.key, g.items.map((x) => x.id)])).toEqual([
      ['Program', ['program-start', 'program-end', 'stop']],
      ['Moves', ['rapid']],
      ['Drilling', ['drill']],
    ]);
    expect(groups.every((g) => !g.favorites)).toBe(true);
  });

  it('puts the starred templates first in a group of their own, in the order they were starred, and nowhere else', () => {
    const groups = insertGroups(defs(RAW), ['drill', 'gone', 'stop']);
    expect(groups.map((g) => [g.favorites, g.key, g.items.map((x) => x.id)])).toEqual([
      [true, '', ['drill', 'stop']],
      [false, 'Program', ['program-start', 'program-end']],
      [false, 'Moves', ['rapid']],
    ]);
  });

  it('answers no group for no template', () => {
    expect(insertGroups([], ['drill'])).toEqual([]);
  });
});

describe('InsertPanel', () => {
  it('draws one group per template group, named by the group, and nothing after them', () => {
    const html = markup();
    expect(html).toContain('data-testid="insert-panel"');
    expect(groupsIn(html)).toEqual(['Program', 'Moves', 'Drilling']);
    expect(html).toContain('>Program</summary>');
    expect(html).toContain('>Moves</summary>');
  });

  it('draws every template as a row with its template command, its label and its review mark', () => {
    const html = markup();
    expect(commandsIn(html)).toEqual([
      'insert.template:program-start',
      'insert.template:program-end',
      'insert.template:stop',
      'insert.template:rapid',
      'insert.template:drill',
    ]);
    expect(html).toMatch(/data-command="insert.template:program-start" data-review="pending"/);
    expect(html).not.toMatch(/data-command="insert.template:program-end" data-review/);
    expect(html).toContain('>Program stop</span>');
    // The tooltip says what the template is and that it is not reviewed yet; without a description it is the label.
    expect(html).toContain('title="Tape mark and safe start. · Not yet reviewed"');
    expect(html).toContain('title="A hole."');
    expect(html).toContain('title="Rapid move"');
  });

  it('has no Cycles group and no Edit Cycle row, though the command is registered: it lives on the Insert tab', () => {
    const html = markup();
    expect(html).not.toContain('nc.editCycle');
    expect(html).not.toContain('Edit Cycle');
    expect(html).not.toContain('>Cycles</summary>');
    expect(groupsIn(html)).not.toContain('cycles');
  });

  it('shows a Favorites group first, and does not repeat a starred template', () => {
    fake.stars = ['drill', 'program-end'];
    const html = markup();
    expect(groupsIn(html)).toEqual(['favorites', 'Program', 'Moves']);
    expect(html).toContain('>Favorites</summary>');
    expect(html.match(/data-command="insert.template:drill"/g)).toHaveLength(1);
    expect(html.match(/data-command="insert.template:program-end"/g)).toHaveLength(1);
  });

  it('disables the row of a command that is not registered', () => {
    resetCommandsForTest();
    const html = markup();
    expect(html).toMatch(/data-command="insert.template:program-start"[^>]*disabled/);
    expect(groupsIn(html)).toEqual(['Program', 'Moves', 'Drilling']);
  });

  it('says so when the program has no templates, and shows no group', () => {
    fake.list = [];
    const html = markup();
    expect(html).toContain('This kind of program has no templates yet.');
    expect(groupsIn(html)).toEqual([]);
    expect(commandsIn(html)).toEqual([]);
  });

  it('says why it is empty while no program is open', () => {
    if (docId !== null) docs.remove(docId);
    docId = null;
    const html = markup();
    expect(html).toContain('data-testid="insert-panel"');
    expect(html).toContain('Open a program to see what you can insert.');
    expect(html).not.toContain('data-testid="insert-panel-group"');
    expect(html).not.toContain('data-testid="insert-panel-item"');
  });
});
