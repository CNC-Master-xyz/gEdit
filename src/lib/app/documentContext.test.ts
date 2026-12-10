// The crate context of a document (`createDocumentContext`): what a script run and the
// Backplot both hand to Rust. The two callers' own tests (`scripts.test.ts`, `backplot.test.ts`)
// say what they ask for; this file says what the context then holds, member for member.

import { describe, expect, it } from 'vitest';
import { createDocumentContext, type DocumentContextDeps, type DocumentContextRequest } from './documentContext';
import { noMachine } from '$lib/core/machines/effective';
import { buildContext } from '$lib/core/scripting/context';
import { profiles } from '$lib/stores/profiles';
import type { DocMeta } from '$lib/app/types';
import type { ChannelSet } from '$lib/core/channels/types';
import type { EffectiveProfile, MachineConfig } from '$lib/core/machines/types';

const CODES = [{ code: 'G84', label: 'Tapping cycle', group: 'cycle', pitchFeed: true }];

const MILL_1 = (params: Record<string, unknown>): MachineConfig =>
  ({ id: 'mill-1', name: 'Mill 1', profile: 'fanuc-gcode', params }) as MachineConfig;
const MOTION = { units: 'mm', rapid: { X: 30_000 }, rapidKind: 'per-axis', maxFeed: 9000, peckRetract: 0.5 };

function doc(over: Partial<DocMeta> = {}): DocMeta {
  return {
    id: 'd1',
    path: '/jobs/part42.nc',
    untitledIndex: null,
    title: 'part42.nc',
    profileId: 'fanuc-gcode',
    encoding: { encoding: 'utf-8', hasBom: false },
    eol: 'crlf',
    eolMixedOnLoad: false,
    nul: { leader: 0, trailer: 0, stripped: 0 },
    textDirty: true,
    metaDirty: false,
    dirty: true,
    disk: null,
    external: 'none',
    readOnly: false,
    readOnlyReason: null,
    ...over,
  };
}

/** The effective view of a document on a profile, with `machine` chosen for it or none. */
function effectiveOf(machine: MachineConfig | null, profileId = 'fanuc-gcode'): EffectiveProfile {
  const profile = profiles.profile(profileId);
  return {
    profile,
    cp: profiles.compiled(profileId),
    codes: { dialect: 'fanuc', version: 1, addresses: {}, codes: CODES },
    machine: machine === null ? noMachine(profile) : { ...noMachine(profile), id: machine.id, name: machine.name, choice: 'document' as const },
  };
}

const noChannelSet = (): ChannelSet => ({ layout: 'none', self: null, members: [], missing: [], outside: [], marks: [], problems: [], truncated: false });

const singleFile = (): ChannelSet => ({
  ...noChannelSet(),
  layout: 'single-file',
  self: null,
  members: [
    { kind: 'section', channel: { id: '1', name: 'Channel 1', index: 0 }, docId: 'd1', ranges: [{ startLine: 2, endLine: 3 }] },
    { kind: 'section', channel: { id: '2', name: 'Channel 2', index: 1 }, docId: 'd1', ranges: [{ startLine: 4, endLine: 5 }] },
  ],
  missing: [{ id: '3', name: 'Channel 3', index: 2 }],
  outside: [{ startLine: 1, endLine: 1 }],
  marks: [{ ruleId: 'r', mark: 'M901', line: 3, channel: '1', partners: ['2'], blocking: true }],
});

const multiFile = (): ChannelSet => ({
  ...noChannelSet(),
  layout: 'multi-file',
  self: { id: '1', name: 'Channel 1', index: 0 },
  members: [
    { kind: 'file', channel: { id: '1', name: 'Channel 1', index: 0 }, name: 'a_CH1.nc', path: '/jobs/a_CH1.nc', exists: true, docId: 'd1', by: 'fileName' },
    { kind: 'file', channel: { id: '2', name: 'Channel 2', index: 1 }, name: 'a_CH2.nc', path: null, exists: false, docId: null, by: 'marker' },
  ],
  missing: [{ id: '3', name: 'Channel 3', index: 2 }],
  marks: [],
});

/** A context for the whole document, the machine being `machine` (the record the lookup finds). */
function contextOf(
  machine: MachineConfig | null,
  over: Partial<DocumentContextRequest> = {},
  deps: Partial<DocumentContextDeps> = {},
) {
  const { build } = createDocumentContext({ machines: { get: (id) => (machine !== null && machine.id === id ? machine : undefined) }, ...deps });
  return build({
    doc: doc(),
    effective: effectiveOf(machine),
    input: { scope: 'document', startLine: 1, endLine: 6 },
    cursor: { line: 1, column: 1 },
    params: {},
    ...over,
  });
}

describe('the document, the profile and the codes', () => {
  it('describes the file, the effective profile and its database, and passes scope, caret and parameters on', () => {
    const context = contextOf(null, {
      input: { scope: 'selection', startLine: 3, endLine: 4, precedingLines: ['%', 'O1'], followingLines: ['N30 M30'] },
      cursor: { line: 4, column: 12 },
      params: { percent: 80 },
    });
    expect(context.contract).toBe(2);
    expect(context.document).toEqual({
      path: '/jobs/part42.nc',
      name: 'part42.nc',
      profile: 'fanuc-gcode',
      encoding: 'utf-8',
      hasBom: false,
      lineEnding: 'crlf',
      modified: true,
    });
    expect(context.input).toEqual({ scope: 'selection', startLine: 3, endLine: 4, precedingLines: ['%', 'O1'], followingLines: ['N30 M30'] });
    expect(context.cursor).toEqual({ line: 4, column: 12 });
    expect(context.params).toEqual({ percent: 80 });
    expect(context.profile.id).toBe('fanuc-gcode');
    expect(context.codes).toEqual(CODES);
    expect(context.machine).toMatchObject({ id: null, name: null });
  });

  it('is what buildContext makes of the same parts, member for member and in the same key order', () => {
    const machine = MILL_1({ motion: MOTION, limits: { spindle: { main: 6000 } } });
    const effective = effectiveOf(machine);
    const request: DocumentContextRequest = {
      doc: doc(),
      effective,
      input: { scope: 'selection', startLine: 2, endLine: 3 },
      cursor: { line: 2, column: 3 },
      params: { a: 1 },
    };
    const { build } = createDocumentContext({ machines: { get: () => machine }, channels: { fresh: () => singleFile() } });
    const context = build(request);
    const expected = buildContext({
      doc: request.doc,
      profile: effective.profile,
      codes: effective.codes.codes,
      machine: effective.machine,
      channels: singleFile(),
      motion: MOTION as never,
      limits: { spindle: { main: 6000 } },
      input: request.input,
      cursor: request.cursor,
      params: request.params,
    });
    expect(context).toEqual(expected);
    expect(JSON.stringify(context)).toBe(JSON.stringify(expected));
    expect(Object.keys(context)).toEqual(['contract', 'document', 'input', 'cursor', 'params', 'profile', 'codes', 'machine', 'channels']);
    expect(Object.keys(context.machine)).toEqual(['id', 'name', 'choice', 'params', 'source', 'motion', 'limits']);
  });
});

describe('the machine motion and limits (P4.8, plan §6.4 rule 4)', () => {
  it('gives a document without a machine neither member', () => {
    const machine = contextOf(null).machine;
    expect('motion' in machine).toBe(false);
    expect('limits' in machine).toBe(false);
  });

  it('gives a machine the lookup does not know neither member', () => {
    const effective = effectiveOf(MILL_1({ motion: MOTION }));
    const machine = contextOf(null, { effective }).machine;
    expect(machine.id).toBe('mill-1');
    expect('motion' in machine).toBe(false);
    expect('limits' in machine).toBe(false);
  });

  it('gives a machine without blocks neither member', () => {
    const machine = contextOf(MILL_1({})).machine;
    expect(machine.id).toBe('mill-1');
    expect('motion' in machine).toBe(false);
    expect('limits' in machine).toBe(false);
  });

  it('carries a valid block of the chosen machine, copied from the record', () => {
    const machine = contextOf(MILL_1({ motion: MOTION, limits: { spindle: { main: 6000 } } })).machine;
    expect(machine.motion).toEqual(MOTION);
    expect(machine.limits).toEqual({ spindle: { main: 6000 } });
    expect(machine.motion).not.toBe(MOTION);
  });

  it('a broken block gives no member, and the other block is unaffected', () => {
    const machine = contextOf(MILL_1({ motion: { maxFeed: -1, units: 'mm' }, limits: { spindle: { main: 6000 } } })).machine;
    expect('motion' in machine).toBe(false);
    expect(machine.limits).toEqual({ spindle: { main: 6000 } });
  });

  it('judges an axis against the dialect of the document: a rate for an axis it lacks breaks the block', () => {
    expect('motion' in contextOf(MILL_1({ motion: { units: 'mm', rapid: { Q: 1000 } } })).machine).toBe(false);
  });

  it('takes the blocks the caller passes instead of reading the machine again', () => {
    const machine = MILL_1({ motion: MOTION });
    const { build } = createDocumentContext({ machines: { get: () => machine } });
    const context = build({
      doc: doc(),
      effective: effectiveOf(machine),
      input: { scope: 'document', startLine: 1, endLine: 1 },
      cursor: { line: 1, column: 1 },
      params: {},
      blocks: { limits: { spindle: { main: 1000 } } },
    });
    expect('motion' in context.machine).toBe(false);
    expect(context.machine.limits).toEqual({ spindle: { main: 1000 } });
  });

  it('answers the blocks for the prefill: the valid ones, or none', () => {
    const machine = MILL_1({ motion: MOTION, limits: { spindle: { main: -1 } } });
    const { blocksOf } = createDocumentContext({ machines: { get: () => machine } });
    expect(blocksOf(effectiveOf(machine))).toEqual({ motion: MOTION });
    expect(blocksOf(effectiveOf(null))).toEqual({});
  });
});

describe('the channels (M12)', () => {
  const machine = MILL_1({});

  it('has no channels member for a document without channels, so no script changes', () => {
    expect('channels' in contextOf(machine, {}, { channels: { fresh: () => noChannelSet() } })).toBe(false);
  });

  it('has none without a channel service, or when the service cannot answer', () => {
    expect('channels' in contextOf(machine)).toBe(false);
    const throwing = {
      fresh: () => {
        throw new Error('no set');
      },
    };
    expect('channels' in contextOf(machine, {}, { channels: throwing })).toBe(false);
  });

  it('asks the service for the document of the request', () => {
    const asked: string[] = [];
    contextOf(machine, { doc: doc({ id: 'd7' }) }, { channels: { fresh: (id) => (asked.push(id), noChannelSet()) } });
    expect(asked).toEqual(['d7']);
  });

  it('hands the service channel set over as the channels member of a single file', () => {
    const context = contextOf(machine, {}, { channels: { fresh: () => singleFile() } });
    expect(context.channels).toEqual({
      layout: 'single-file',
      self: null,
      list: [
        { id: '1', name: 'Channel 1', ranges: [{ startLine: 2, endLine: 3 }] },
        { id: '2', name: 'Channel 2', ranges: [{ startLine: 4, endLine: 5 }] },
        { id: '3', name: 'Channel 3', ranges: [] },
      ],
      outside: [{ startLine: 1, endLine: 1 }],
      marks: [{ id: 'M901', line: 3, channel: '1', partners: ['2'], blocking: true }],
    });
  });

  it('hands over a multi-file set with the channel files, found or missing', () => {
    const context = contextOf(machine, {}, { channels: { fresh: () => multiFile() } });
    expect(context.channels).toEqual({
      layout: 'multi-file',
      self: '1',
      list: [
        { id: '1', name: 'Channel 1', file: 'a_CH1.nc', open: true, path: '/jobs/a_CH1.nc' },
        { id: '2', name: 'Channel 2', file: 'a_CH2.nc', open: false },
        { id: '3', name: 'Channel 3', open: false },
      ],
      marks: [],
    });
  });
});
