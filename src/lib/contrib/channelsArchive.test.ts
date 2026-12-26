// Split, Merge Channels Back and Save Channel Files on a Sinumerik archive whose main programs
// have the short names (`%_N_1_MPF`, `%_N_2_MPF`), with the shipped preset (D7.6). The names are
// in the builder's own programming books; before D7.6 the preset found no channel in such a file.

import { describe, expect, it, vi } from 'vitest';
import type { DocMeta, Msg } from '$lib/app/types';
import { setOfLines } from '$lib/core/channels/scope';
import { splitRecord } from '$lib/core/channels/merge';
import { compileProfile } from '$lib/core/profiles/compile';
import { profileOf } from '../../../tests/unit/helpers/profiles';

vi.mock('$lib/stores/channels', () => ({ channels: {} }));
vi.mock('$lib/app/dialogs', () => ({ dialogs: {} }));
vi.mock('$lib/app/fileOps', () => ({ files: {} }));
vi.mock('$lib/app/modals', () => ({ modals: {} }));
vi.mock('$lib/app/outlineService', () => ({ computeJumpLines: () => ({}), computeFlow: () => ({}) }));
vi.mock('$lib/app/status', () => ({ status: { show: () => {} } }));
vi.mock('$lib/monaco/editorService', () => ({ editor: {} }));
vi.mock('$lib/stores/documents', () => ({ docs: { getActiveId: () => 'prog', get: () => undefined, activate: () => {} } }));
vi.mock('$lib/stores/machines', () => ({ machines: {} }));
vi.mock('$lib/stores/results', () => ({ results: {} }));

const { mergeBack, saveChannelFiles, splitRecords, splitTexts } = await import('./channels');

const cp = compileProfile(profileOf('sinumerik'));
const params = profileOf('sinumerik').machineParams!.channels!.presets.find((p) => p.id === 'sinumerik-2channel-archive')!.value;
const read = (lines: readonly string[]) => setOfLines(lines, cp, params, undefined, 'prog');

const ONE = ['%_N_1_MPF', ';$PATH=/_N_WKS_DIR/_N_PIN_WPD', 'T1 D1', 'WAITM(1,1,2)', 'G0 X40 Z2', 'M30', '%_N_1_7_MPF'];
const BAR = [';$PATH=/_N_WKS_DIR/_N_PIN_WPD', 'G0 Z100', 'M30'];
const TWO = ['%_N_2_MPF', ';$PATH=/_N_WKS_DIR/_N_PIN_WPD', 'T2 D1', 'WAITM(1,1,2)', 'G0 X20 Z2', 'M30'];
const PROGRAM = [...ONE, ...BAR, ...TWO];

function world() {
  const texts = new Map<string, string[]>([['prog', [...PROGRAM]]]);
  const meta = new Map<string, Partial<DocMeta>>([['prog', { id: 'prog', title: 'PIN.MPF', path: '/jobs/PIN.MPF' }]]);
  const split = splitTexts(PROGRAM, read(PROGRAM));
  split.forEach((part, i) => {
    texts.set(`c${i + 1}`, part.text.split('\n'));
    meta.set(`c${i + 1}`, { id: `c${i + 1}`, title: `PIN_${i + 1}.MPF`, path: null });
  });
  splitRecords.clear();
  splitRecords.remember(
    splitRecord({ sourceId: 'prog', lines: PROGRAM, set: read(PROGRAM), made: split.map((part, i) => ({ channelId: part.channel.id, docId: `c${i + 1}` })) }),
  );
  return { texts, meta, split };
}

describe('a Sinumerik archive with the short program names', () => {
  it('Split makes one document per channel; the section between them belongs to none', () => {
    const { split } = world();
    expect(split.map((part) => [part.channel.id, part.text.split('\n')])).toEqual([
      ['1', ONE],
      ['2', TWO],
    ]);
  });

  it('Merge Channels Back puts an edit of each document into its own section and leaves the rest', () => {
    const w = world();
    w.texts.set('c1', ONE.map((l) => (l === 'G0 X40 Z2' ? 'G0 X42 Z2' : l)));
    w.texts.set('c2', TWO.map((l) => (l === 'G0 X20 Z2' ? 'G0 X22 Z2' : l)));
    const said: Msg[] = [];
    mergeBack(
      {
        docs: { get: (id) => w.meta.get(id) as DocMeta | undefined, activate: () => {} },
        editor: { getLines: (id, from, to) => w.texts.get(id)!.slice(from - 1, to), getLineCount: (id) => w.texts.get(id)!.length },
        fresh: (id) => read(w.texts.get(id)!),
        resolve: (_id, lines) => read(lines),
        applyLines: (id, _from, _to, lines) => {
          w.texts.set(id, [...lines]);
          return { changedLines: 2 };
        },
        say: (msg) => void said.push(msg),
      },
      'c1',
    );
    expect(said).toEqual([{ key: 'channels.merge.done', params: { count: 2 } }]);
    expect(w.texts.get('prog')).toEqual(PROGRAM.map((l) => (l === 'G0 X40 Z2' ? 'G0 X42 Z2' : l === 'G0 X20 Z2' ? 'G0 X22 Z2' : l)));
  });

  it('Save Channel Files proposes one name for each channel beside the program', async () => {
    const w = world();
    const asked: (string | null | undefined)[] = [];
    await saveChannelFiles(
      {
        docs: { get: (id) => w.meta.get(id) as DocMeta | undefined, update: (id, patch) => void w.meta.set(id, { ...w.meta.get(id), ...patch }) },
        save: (id) => {
          asked.push(w.meta.get(id)?.proposedPath);
          return Promise.resolve(true);
        },
        params: () => params,
        show: () => {},
      },
      'prog',
    );
    expect(asked).toEqual(['/jobs/PIN_1.MPF', '/jobs/PIN_2.MPF']);
  });
});
