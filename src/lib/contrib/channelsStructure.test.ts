// Split, Merge Channels Back and Save Channel Files on a DMG MORI structure program (D7.6): its
// channels are two files already (1000.MPF, 2000.MPF in the folder of the workpiece), so the first
// has nothing to split and says so, and the other two have no split to go back to. Nothing is
// written, renamed or opened.

import { describe, expect, it, vi } from 'vitest';
import type { DocMeta, Msg } from '$lib/app/types';
import { t } from '$lib/i18n';
import type { ChannelSet } from '$lib/core/channels/types';
import { resolveDocument } from '$lib/core/channels/marks';
import { compileProfile } from '$lib/core/profiles/compile';
import { profileOf } from '../../../tests/unit/helpers/profiles';

const shown: { text: string; error: boolean }[] = [];
const opened: unknown[] = [];
const cp = compileProfile(profileOf('sinumerik'));
const params = profileOf('sinumerik').machineParams!.channels!.presets.find((p) => p.id === 'sinumerik-dmg-structure')!.value;
const ONE = ['%_N_1000_MPF', 'NN8010: WAITM(10,WAIT_K1,WAIT_K2)', 'L1001', 'NN8101: WAITM(1,WAIT_K1,WAIT_K2)', 'NN9999: M30'];
const found = resolveDocument('1000.MPF', ONE, cp, params);
const set: ChannelSet = { layout: found.layout, self: found.self, members: [], missing: [], outside: [], marks: found.marks, problems: [], truncated: false };
const doc = { id: 'one', title: '1000.MPF', path: '/WKS.DIR/PIN.WPD/1000.MPF', profileId: 'sinumerik' } as DocMeta;

vi.mock('$lib/stores/channels', () => ({ channels: { fresh: () => set, forDoc: () => set, params: () => params, ruleLabel: () => '' }, sameMarkId: (a: string, b: string) => a === b }));
vi.mock('$lib/app/dialogs', () => ({ dialogs: { confirm: () => Promise.resolve(true) } }));
vi.mock('$lib/app/fileOps', () => ({ files: { newUntitled: (o: unknown) => opened.push(o) } }));
vi.mock('$lib/app/modals', () => ({ modals: {} }));
vi.mock('$lib/app/outlineService', () => ({ computeJumpLines: () => ({}), computeFlow: () => ({}) }));
vi.mock('$lib/app/status', () => ({ status: { show: (text: string, o?: { error?: boolean }) => shown.push({ text, error: o?.error === true }) } }));
vi.mock('$lib/monaco/editorService', () => ({ editor: { cursor: () => ({ line: 2 }), getLines: () => ONE, getLineCount: () => ONE.length } }));
vi.mock('$lib/stores/documents', () => ({ docs: { getActiveId: () => 'one', get: () => doc } }));
vi.mock('$lib/stores/machines', () => ({ machines: { effective: () => ({ machine: { id: 'm' } }) } }));
vi.mock('$lib/stores/results', () => ({ results: {} }));

const { default: contribution, mergeBack, saveChannelFiles, splitRecords } = await import('./channels');

describe('a DMG MORI structure program, one file per channel', () => {
  it('is channel 1 by its name, with its waits', () => {
    expect(set.layout).toBe('multi-file');
    expect(set.self?.id).toBe('1');
    expect(set.marks.map((m) => [m.mark, m.partners])).toEqual([
      ['10', ['1', '2']],
      ['1', ['1', '2']],
    ]);
  });

  it('Split says that the program is not one file with several channels, and opens nothing', async () => {
    await (contribution.commands ?? []).find((c) => c.id === 'channels.splitToDocuments')?.run();
    expect(shown).toEqual([{ text: t('channels.split.notSingleFile'), error: true }]);
    expect(opened).toEqual([]);
  });

  it('Merge Channels Back and Save Channel Files say that there is no split, and write nothing', async () => {
    splitRecords.clear();
    const said: Msg[] = [];
    const wrote: string[] = [];
    mergeBack(
      {
        docs: { get: () => doc, activate: () => {} },
        editor: { getLines: () => ONE, getLineCount: () => ONE.length },
        fresh: () => set,
        resolve: () => set,
        applyLines: (id) => {
          wrote.push(id);
          return { changedLines: 0 };
        },
        say: (msg) => void said.push(msg),
      },
      'one',
    );
    expect(said.map((m) => m.key)).toEqual(['channels.merge.noRecord']);
    const texts: string[] = [];
    await saveChannelFiles(
      { docs: { get: () => doc, update: () => {} }, save: (id) => (wrote.push(id), Promise.resolve(true)), params: () => params, show: (text) => void texts.push(text) },
      'one',
    );
    expect(texts).toEqual([t('channelScope.files.noRecord')]);
    expect(wrote).toEqual([]);
  });
});
