// M12 perf review PERF-2: a program whose channel resolution ran out of its time is said as
// such by every command that steps through it, never as "This program has no channels".

import { describe, expect, it, vi } from 'vitest';
import type { ChannelSet } from '$lib/core/channels/types';
import { t } from '$lib/i18n';

const shown: { text: string; error: boolean }[] = [];
const slow = {
  layout: 'none',
  self: null,
  members: [],
  missing: [],
  outside: [],
  marks: [],
  problems: [{ path: '', message: { key: 'channels.problems.tooSlow' } }],
  truncated: true,
} as unknown as ChannelSet;
const none = { ...slow, problems: [], truncated: false } as ChannelSet;
let current: ChannelSet = slow;
let params: unknown = { layout: 'single-file', list: [{ id: '1', name: 'A' }], syncMarks: [] };

vi.mock('$lib/stores/channels', () => ({
  channels: { fresh: () => current, forDoc: () => current, params: () => params, ruleLabel: () => '' },
  sameMarkId: (a: string, b: string) => a === b,
}));
vi.mock('$lib/app/dialogs', () => ({ dialogs: {} }));
vi.mock('$lib/app/fileOps', () => ({ files: {} }));
vi.mock('$lib/app/modals', () => ({ modals: {} }));
vi.mock('$lib/app/outlineService', () => ({ computeJumpLines: () => ({}), computeFlow: () => ({}) }));
vi.mock('$lib/app/status', () => ({ status: { show: (text: string, o?: { error?: boolean }) => shown.push({ text, error: o?.error === true }) } }));
vi.mock('$lib/monaco/editorService', () => ({ editor: { cursor: () => ({ line: 3 }), getLines: () => [], getLineCount: () => 0 } }));
vi.mock('$lib/stores/documents', () => ({ docs: { getActiveId: () => 'd1', get: () => ({ title: 'x.nc', path: null }) } }));
vi.mock('$lib/stores/machines', () => ({ machines: {} }));
vi.mock('$lib/stores/results', () => ({ results: {} }));

const { default: contribution } = await import('./channels');

async function run(command: string): Promise<{ text: string; error: boolean } | undefined> {
  shown.length = 0;
  const cmd = (contribution.commands ?? []).find((c) => c.id === command);
  await cmd?.run();
  return shown[shown.length - 1];
}

describe('a program too slow to read for channels (PERF-2)', () => {
  it('is said as too slow by Next/Previous Sync Point, Go to Partner and the split', async () => {
    current = slow;
    for (const command of ['channels.nextSyncPoint', 'channels.prevSyncPoint', 'channels.gotoPartner', 'channels.splitToDocuments']) {
      expect(await run(command), command).toEqual({ text: t('channels.problems.tooSlow'), error: true });
    }
  });

  it('a program without channels still says so', async () => {
    current = none;
    expect((await run('channels.nextSyncPoint'))?.text).toBe(t('channels.nav.noChannels'));
    expect((await run('channels.gotoPartner'))?.text).toBe(t('channels.nav.noChannels'));
  });

  it('D7.6: Go to Partner on a wait that names its channel by a word says that, not that nothing answers it', async () => {
    const waitm = { id: 'waitm', label: 'w', match: { kind: 'regex', pattern: 'x' }, partners: { kind: 'line', pattern: 'x' } };
    params = { layout: 'single-file', list: [{ id: '1', name: 'A' }, { id: '2', name: 'B' }], syncMarks: [waitm] };
    const at = (partners: string[]) => ({ ...none, layout: 'single-file', marks: [{ ruleId: 'waitm', mark: '1', line: 3, channel: '1', partners, blocking: true }] }) as unknown as ChannelSet;
    current = at(['WAIT_K1', 'WAIT_K2']);
    expect(await run('channels.gotoPartner')).toEqual({ text: t('channels.nav.partnerName', { names: 'WAIT_K1, WAIT_K2' }), error: true });
    current = at(['1', '4']);
    expect((await run('channels.gotoPartner'))?.text).toBe(t('channels.nav.partnerNone'));
  });

  it('D7.6: Go to Partner on a wait whose number is a variable says that', async () => {
    const rule = { id: 'sync', label: 's', match: { kind: 'regex', pattern: 'x' }, partners: { kind: 'all' }, markValues: { min: 0, max: 99 } };
    params = { layout: 'single-file', list: [{ id: '1', name: 'A' }, { id: '2', name: 'B' }], syncMarks: [rule] };
    const members = ['1', '2'].map((id) => ({ kind: 'section', channel: { id } }));
    const at = (mark: string) => ({ ...none, layout: 'single-file', members, marks: [{ ruleId: 'sync', mark, line: 3, channel: '1', partners: ['1', '2'], blocking: true }] }) as unknown as ChannelSet;
    current = at('R1');
    expect((await run('channels.gotoPartner'))?.text).toBe(t('channels.nav.partnerNumber'));
    current = at('1');
    expect((await run('channels.gotoPartner'))?.text).toBe(t('channels.nav.partnerNone'));
  });
});
