// The channel presets of the built-in profiles (plan §8.9, the G10 table; AD-32; the owner's
// decisions of 2026-10-07, §10.1). Written by the M12 prelude (P12). A preset is a starting
// point a user picks on the machine page, never applied without a machine; every one is a
// documented default with its source and `verify: true` until the owner confirms it (D64).
// A change here is a change of §8.9 first.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { checkSyncMarks } from '$lib/core/channels/check';
import { alignPanes } from '$lib/core/channels/panes';
import { findMarks, resolveDocument } from '$lib/core/channels/marks';
import { findSections } from '$lib/core/channels/resolve';
import { fileChannel, siblingNames, siblingsFromListing } from '$lib/core/channels/siblings';
import { parseWaitCodes } from '$lib/core/channels/codes';
import type { ChannelParams } from '$lib/core/channels/types';
import { channelBlock, validateChannels } from '$lib/core/machines/validate';
import { patternSubsetProblem } from '$lib/core/profiles/validate';
import { compileProfile } from '$lib/core/profiles/compile';
import { t } from '$lib/i18n';
import { cpOf, profileOf } from '../../../../tests/unit/helpers/profiles';
import { BUILTIN_PROFILE_JSON } from './index';

/** §8.9: profile → its preset ids, in order; every other profile declares none. */
const SIEMENS = ['sinumerik-2channel', 'sinumerik-2channel-archive', 'sinumerik-2channel-c', 'sinumerik-tagged', 'sinumerik-dmg-structure', 'sinumerik-wfl-sync'];
const GOLDEN: Record<string, string[]> = {
  // D7.7: the two parts of one file (`G109 L1`, `G109 L2`).
  'mazak-t': ['mazak-t-2turret'],
  'fanuc-lathe': [
    'fanuc-2path',
    'fanuc-2path-digits',
    'fanuc-3path-digits',
    'fanuc-3path-bitmask',
    // M12.5 (decision 3, §8.9): builders' variants seen in practice and the two-head guide.
    'fanuc-2path-nop',
    'fanuc-3path-digits-nop12',
    'fanuc-2head-m100',
    // Manual check D2-7 (2026-10-25): builders' presets from their own manuals.
    'fanuc-nakamura-2unit',
    'fanuc-nakamura-3unit-digits',
    'fanuc-star-2head',
  ],
  'okuma-osp': ['okuma-2turret'],
  sinumerik: SIEMENS,
  'sinumerik-mill': SIEMENS, // inherited through `extends`
  // 5d-49: what the rules find and how they are judged is in `core/channels/answeredBy.test.ts`.
  'fagor-8065': ['fagor-8065-2channel'],
};

const ids = BUILTIN_PROFILE_JSON.map((p) => (p as { id: string }).id);

function preset(profile: string, id: string): ChannelParams {
  const found = profileOf(profile).machineParams?.channels?.presets.find((p) => p.id === id);
  if (!found) throw new Error(`${profile}: no preset ${id}`);
  return found.value;
}

/** Every pattern string of a block, with where it stands. */
function patterns(p: ChannelParams): [string, string][] {
  const out: [string, string][] = [];
  for (const key of ['sectionStart', 'sectionEnd', 'fileName', 'marker'] as const) {
    const v = p[key];
    if (typeof v === 'string') out.push([key, v]);
  }
  p.syncMarks.forEach((r, i) => {
    if (r.match.kind === 'regex') out.push([`syncMarks[${i}].match.pattern`, r.match.pattern]);
    if (r.partners.kind === 'line') out.push([`syncMarks[${i}].partners.pattern`, r.partners.pattern]);
  });
  return out;
}

describe('channel presets (§8.9)', () => {
  it('are declared by exactly the profiles of the table', () => {
    const declared = Object.fromEntries(
      ids.map((id) => [id, profileOf(id).machineParams?.channels?.presets.map((p) => p.id) ?? []]).filter(([, list]) => list.length > 0),
    );
    expect(declared).toEqual(GOLDEN);
  });

  it('leave the two-turret preset out of the Okuma machining centre, which inherits the lathe (D7.1)', () => {
    expect(profileOf('okuma-osp-mill').extends).toBe('okuma-osp');
    expect(profileOf('okuma-osp-mill').machineParams?.channels).toEqual({ waitLetters: [], presets: [] });
  });

  it('are all documented defaults: a source, verify, and no layout none', () => {
    for (const [profile, list] of Object.entries(GOLDEN)) {
      for (const p of profileOf(profile).machineParams?.channels?.presets ?? []) {
        expect(p.verify, `${profile}/${p.id}`).toBe(true);
        expect(p.source, `${profile}/${p.id}`).toMatch(/\S/);
        expect(p.value.layout, `${profile}/${p.id}`).not.toBe('none');
        expect(list).toContain(p.id);
      }
    }
  });

  it('have patterns that compile, stay in the AD-11 subset and are at most 1,000 characters', () => {
    for (const [profile, list] of Object.entries(GOLDEN)) {
      for (const id of list) {
        for (const [where, source] of patterns(preset(profile, id))) {
          expect(() => new RegExp(source, 'i'), `${profile}/${id} ${where}`).not.toThrow();
          expect(patternSubsetProblem(source), `${profile}/${id} ${where}`).toBeNull();
          expect(source.length).toBeLessThanOrEqual(1000);
        }
      }
    }
  });

  it('have wait-code lists the control’s letters accept', () => {
    for (const [profile, list] of Object.entries(GOLDEN)) {
      const letters = profileOf(profile).machineParams?.channels?.waitLetters;
      for (const id of list) {
        for (const rule of preset(profile, id).syncMarks) {
          if (rule.match.kind !== 'codes') continue;
          expect(parseWaitCodes(rule.match.codes, { letters }).errors, `${profile}/${id}/${rule.id}`).toEqual([]);
        }
      }
    }
  });

  it('every preset validates clean (WP12.3), as a block and as a stored machine', () => {
    for (const [profile, list] of Object.entries(GOLDEN)) {
      const letters = profileOf(profile).machineParams?.channels?.waitLetters;
      for (const id of list) {
        const value = preset(profile, id);
        expect(validateChannels(value, 'value', null, { waitLetters: letters }), `${profile}/${id}`).toEqual([]);
        const machine = { id: 'm', name: 'M', profile, params: { channels: value } };
        expect(channelBlock(machine, 'machines[0]', { waitLetters: letters }).state, `${profile}/${id}`).toBe('valid');
      }
    }
  });

  it('Fanuc: a three-path set by the extension, digit P words, and a P-less wait with no partner', () => {
    const p = preset('fanuc-lathe', 'fanuc-3path-digits');
    expect(siblingNames('PART.NC2', p)?.map((s) => s.name)).toEqual(['PART.NC1', 'PART.NC3']);
    const marks = findMarks(['N10 M901 P123', 'N20M902P12', 'M903', 'M130 P12', '(M904 P12)'], cpOf('fanuc-lathe'), p, {
      channelOf: () => '2',
    }).marks;
    expect(marks.map((m) => [m.mark, m.partners])).toEqual([
      ['M901', ['1', '2', '3']],
      ['M902', ['1', '2']],
      ['M903', []],
    ]);
    const two = preset('fanuc-lathe', 'fanuc-2path');
    expect(findMarks(['M901', 'M902 P3'], cpOf('fanuc-lathe'), two, { channelOf: () => '1' }).marks.map((m) => m.partners)).toEqual([
      ['1', '2'],
      ['1', '2'],
    ]);
  });

  it('M12 review fix NC-01: every Fanuc preset compares the whole partner set (alarm 0160); Siemens does not', () => {
    for (const id of GOLDEN['fanuc-lathe']) {
      expect(preset('fanuc-lathe', id).syncMarks.map((r) => r.samePartners), id).toEqual([true]);
    }
    for (const id of SIEMENS) {
      expect(preset('sinumerik', id).syncMarks.map((r) => r.samePartners ?? false), id).toEqual(id === 'sinumerik-wfl-sync' ? [false] : [false, false, false]);
    }
  });

  it('M12 review fix NC-02: SETM answers, CLEARM does not, both non-blocking', () => {
    const p = preset('sinumerik', 'sinumerik-2channel');
    expect(p.syncMarks.map((r) => [r.id, r.blocking ?? true, r.answers ?? false])).toEqual([
      ['waitm', true, false],
      ['setm', false, true],
      ['clearm', false, false],
    ]);
  });

  it('M12 review fix NC-11: the Siemens label says where SETM and CLEARM are reached', () => {
    expect(profileOf('sinumerik').machineParams?.channels?.presets.find((x) => x.id === 'sinumerik-2channel')?.label).toMatch(
      /Next\/Previous Sync Point and not listed in the map/,
    );
  });

  it('M12 review fix NC-13: a two-path preset with digit P words and P-less waits for paths 1 and 2', () => {
    const p = preset('fanuc-lathe', 'fanuc-2path-digits');
    const marks = findMarks(['M901 P12', 'M902', 'M903 P3'], cpOf('fanuc-lathe'), p, { channelOf: () => '1' }).marks;
    expect(marks.map((m) => [m.mark, m.partners, m.absent ?? false])).toEqual([
      ['M901', ['1', '2'], false],
      ['M902', ['1', '2'], true],
      ['M903', ['3'], false],
    ]);
  });

  it('Okuma: alternating G13/G14 sections, ordered P codes and an M100 count', () => {
    const p = preset('okuma-osp', 'okuma-2turret');
    const cp = cpOf('okuma-osp');
    const lines = ['$A.MIN%', 'G13', 'G0 X500 P10', 'M100', 'G14', 'G0 X100 P10', 'M100', 'G13', 'P20', 'G14', 'P30', 'M02'];
    const sections = findSections(lines, cp, p);
    expect(sections.sections.map((s) => [s.channel.id, s.ranges.map((r) => [r.startLine, r.endLine])])).toEqual([
      ['a', [[2, 4], [8, 9]]],
      ['b', [[5, 7], [10, 12]]],
    ]);
    const marks = findMarks(lines, cp, p, { channelOf: () => 'a' }).marks;
    expect(marks.map((m) => [m.ruleId, m.mark, m.line])).toEqual([
      ['p-code', 'P10', 3],
      ['m100', '', 4],
      ['p-code', 'P10', 6],
      ['m100', '', 7],
      ['p-code', 'P20', 9],
      ['p-code', 'P30', 11],
    ]);
  });

  it('Okuma: G013 and G014 start the sections the way G13 and G14 do (the control reads leading zeros)', () => {
    const p = preset('okuma-osp', 'okuma-2turret');
    const cp = compileProfile(profileOf('okuma-osp'));
    const plain = findSections(['G13', 'M100', 'G14', 'M100'], cp, p);
    const zeros = findSections(['G013', 'M100', 'G014', 'M100'], cp, p);
    expect(zeros.sections.map((s) => [s.channel.id, s.ranges])).toEqual(plain.sections.map((s) => [s.channel.id, s.ranges]));
    expect(zeros.problems).toEqual([]);
    // G130 and G13.1 are other codes, not turret selections.
    expect(findSections(['G130', 'G13.1'], cp, p).sections).toEqual([]);
  });

  it('Sinumerik: WAITM with numbered partners; SETM shown, not blocking; WAITE not a mark', () => {
    const p = preset('sinumerik', 'sinumerik-2channel');
    const marks = findMarks(['N10 WAITM(1,1,2)', 'SETM(5)', 'WAITE(2)', 'WAITMC(7, 2)'], compileProfile(profileOf('sinumerik')), p, {
      channelOf: () => '1',
    }).marks;
    expect(marks.map((m) => [m.ruleId, m.mark, m.partners, m.blocking])).toEqual([
      ['waitm', '1', ['1', '2'], true],
      ['setm', '5', ['1', '2'], false],
      ['waitm', '7', ['2'], true],
    ]);
  });

  // --- M12.5 (decision 3; §8.9 corrected and extended; §7.16 #183) -------------------------

  it('M12.5: every M900-M999 preset says it is one builder’s range and where the machine’s range is set', () => {
    const fanuc = profileOf('fanuc-lathe').machineParams?.channels?.presets ?? [];
    const ranged = fanuc.filter((p) => p.value.syncMarks.some((r) => r.match.kind === 'codes' && /M900-M999/.test(r.match.codes)));
    expect(ranged.map((p) => p.id)).toEqual(['fanuc-2path', 'fanuc-2path-digits', 'fanuc-3path-digits', 'fanuc-3path-bitmask', 'fanuc-2path-nop']);
    for (const p of ranged) expect(p.label, p.id).toMatch(/M900-M999[^(]*\(one builder's range; your machine's range is parameters 8110\/8111\)/);
    // The builder variant M190-M199 says the same of its range.
    expect(fanuc.find((p) => p.id === 'fanuc-3path-digits-nop12')?.label).toMatch(/M190-M199 \(one builder's range/);
  });

  it('M12.5: fanuc-2path-nop — no file-name rule, waits without P are paths 1 and 2, a P names path numbers', () => {
    const p = preset('fanuc-lathe', 'fanuc-2path-nop');
    expect(p.layout).toBe('multi-file');
    expect(p.fileName).toBeUndefined();
    expect(siblingNames('O1000', p, '1')).toBeNull();
    const marks = findMarks(['M999', 'N80 M990', 'M993 P12', 'M30'], cpOf('fanuc-lathe'), p, { channelOf: () => '1' }).marks;
    expect(marks.map((m) => [m.mark, m.partners, m.absent ?? false])).toEqual([
      ['M999', ['1', '2'], true],
      ['M990', ['1', '2'], true],
      ['M993', ['1', '2'], false],
    ]);
  });

  it('M12.5: fanuc-3path-digits-nop12 — a P-less wait pairs paths 1 and 2 where the shipped three-path preset finds no partner', () => {
    const p = preset('fanuc-lathe', 'fanuc-3path-digits-nop12');
    const cp = cpOf('fanuc-lathe');
    expect(p.list.map((c) => c.id)).toEqual(['1', '2', '3']);
    const lines = ['M198', 'M191 P123', 'M192 P13', 'M199', 'M920'];
    expect(findMarks(lines, cp, p, { channelOf: () => '1' }).marks.map((m) => [m.mark, m.partners])).toEqual([
      ['M198', ['1', '2']],
      ['M191', ['1', '2', '3']],
      ['M192', ['1', '3']],
      ['M199', ['1', '2']],
    ]);
    // The reason for the variant: the shipped three-path rule with the same codes reads M198 with no partner (unmatched).
    const shipped = preset('fanuc-lathe', 'fanuc-3path-digits');
    const asShipped = { ...shipped, syncMarks: shipped.syncMarks.map((r) => ({ ...r, match: { kind: 'codes' as const, codes: 'M190-M199' } })) };
    expect(findMarks(['M198'], cp, asShipped, { channelOf: () => '1' }).marks.map((m) => m.partners)).toEqual([[]]);
    // The file names: `<stem>_<n>.<ext>`; the label warns that a version file is caught the same way.
    expect(siblingNames('PART_2.ISO', p)?.map((s) => s.name)).toEqual(['PART_1.ISO', 'PART_3.ISO']);
    expect(siblingNames('SHAFT_2.NC', p)?.map((s) => s.channel.id)).toEqual(['1', '3']);
    expect(siblingNames('PART.ISO', p)).toBeNull();
    expect(profileOf('fanuc-lathe').machineParams?.channels?.presets.find((x) => x.id === 'fanuc-3path-digits-nop12')?.label).toMatch(/version file/);
  });

  it('P4.30b: the label of fanuc-3path-digits-nop12 says path 1 may be written without an extension, which is what its firstFileName reads', () => {
    const p = preset('fanuc-lathe', 'fanuc-3path-digits-nop12');
    expect(profileOf('fanuc-lathe').machineParams?.channels?.presets.find((x) => x.id === 'fanuc-3path-digits-nop12')?.label).toContain(
      'path 1 may also be written without an extension (PART)',
    );
    expect(new RegExp(p.firstFileName ?? '$^').test('PART')).toBe(true);
    expect(new RegExp(p.firstFileName ?? '$^').test('PART.ISO')).toBe(false);
  });

  it('P4f fix NC-7: the four .P-n presets read an extensionless file as path 1 (the control default with MDP = 1), .P-2 as path 2, and .P-1 still as path 1', () => {
    const fanuc = profileOf('fanuc-lathe').machineParams?.channels?.presets ?? [];
    for (const id of ['fanuc-2path', 'fanuc-2path-digits', 'fanuc-3path-digits', 'fanuc-3path-bitmask']) {
      const p = preset('fanuc-lathe', id);
      expect(p.firstFileName, id).toBe('^(?<stem>[^.]+)$');
      expect(fileChannel('O0001', p), id).toMatchObject({ channel: { id: '1' }, stem: 'O0001', by: 'first' });
      expect(fileChannel('O0001.P-2', p), id).toMatchObject({ channel: { id: '2' }, stem: 'O0001', by: 'pattern' });
      expect(fileChannel('O0001.P-1', p), id).toMatchObject({ channel: { id: '1' }, stem: 'O0001', by: 'pattern' });
      // A name with an extension the path pattern does not read is still no path file.
      expect(fileChannel('O0001.TXT', p), id).toBeNull();
      const entry = fanuc.find((x) => x.id === id);
      expect(entry?.verify, id).toBe(true);
      expect(entry?.label, id).toContain('path 1 may also be written without an extension (O0001, with O0001.P-2 for path 2)');
      expect(entry?.label, id).toContain('every file without an extension in the machine');
      expect(entry?.source, id).toMatch(/parameter 138 bit 0 \(MDP\)/);
    }
  });

  it('M12.5: fanuc-2head-m100 —M100 to M197 are waits for both heads, M198 is not one, and the label says why', () => {
    const p = preset('fanuc-lathe', 'fanuc-2head-m100');
    expect(p.fileName).toBeUndefined();
    const marks = findMarks(['M100', 'N20 M150', 'M197', 'M198 P1234', 'M199', 'M99'], cpOf('fanuc-lathe'), p, { channelOf: () => '2' }).marks;
    expect(marks.map((m) => [m.mark, m.partners])).toEqual([
      ['M100', ['1', '2']],
      ['M150', ['1', '2']],
      ['M197', ['1', '2']],
    ]);
    expect(profileOf('fanuc-lathe').machineParams?.channels?.presets.find((x) => x.id === 'fanuc-2head-m100')?.label).toMatch(
      /M198 calls a program on an external device and is no wait/,
    );
  });

  it('M12.5: the three Siemens layouts carry exactly the rules of sinumerik-2channel', () => {
    const base = preset('sinumerik', 'sinumerik-2channel');
    for (const id of ['sinumerik-2channel-archive', 'sinumerik-2channel-c', 'sinumerik-tagged']) {
      const p = preset('sinumerik', id);
      expect(p.syncMarks, id).toEqual(base.syncMarks);
      expect(p.list, id).toEqual(base.list);
      expect(p.stopsAndEndsWait, id).toBe(false);
    }
  });

  it('M12.5: sinumerik-2channel-archive — the %_N_<n>_0_MPF sections are the channels, the other archive sections none', () => {
    const p = preset('sinumerik', 'sinumerik-2channel-archive');
    const lines = ['%_N_1_0_MPF', 'WAITM(1,1,2)', 'M30', '%_N_1_7_MPF', '$TC_DP3[1,1]=150', '%_N_2_0_MPF', 'WAITM(1,1,2)', 'M30', '%_N_2_7_MPF', '$TC_DP3[1,1]=90'];
    const found = findSections(lines, compileProfile(profileOf('sinumerik')), p);
    expect(found.sections.map((s) => [s.channel.id, s.ranges.map((r) => [r.startLine, r.endLine])])).toEqual([
      ['1', [[1, 4]]],
      ['2', [[6, 9]]],
    ]);
    expect(found.problems).toEqual([]);
    // A longer name is no section start.
    expect(findSections(['%_N_1_0_MPFX', 'M30'], compileProfile(profileOf('sinumerik')), p).sections).toEqual([]);
  });

  describe('D7.6: sinumerik-dmg-structure', () => {
    const p = preset('sinumerik', 'sinumerik-dmg-structure');
    const cp = compileProfile(profileOf('sinumerik'));
    const marksOf = (lines: string[], channel: string, params = p) => findMarks(lines, cp, params, { channelOf: () => channel }).marks;
    const check = (one: string[], two: string[], params = p) => checkSyncMarks({ '1': marksOf(one, '1', params), '2': marksOf(two, '2', params) }, params);
    const ONE = ['NN8010: WAITM(10,WAIT_K1,WAIT_K2)', 'L1001', 'NN8101: WAITM(1, WAIT_K1, WAIT_K2)', 'L1101 ;OP10', 'NN9999: M30'];
    const TWO = ['NN8010: WAITM(10,WAIT_K1,WAIT_K2)', 'L2001', 'NN8101: waitm(1,wait_k1,wait_k2)', 'L2101 ;OP20', 'NN9999: M30'];

    it('carries the rules of sinumerik-2channel; only the names are its own', () => {
      const base = preset('sinumerik', 'sinumerik-2channel');
      expect(p.syncMarks).toEqual(base.syncMarks);
      expect(p.stopsAndEndsWait).toBe(false);
      expect(p.list).toEqual(base.list.map((c) => ({ ...c, aliases: [`WAIT_K${c.id}`] })));
    });

    it('reads 1000.MPF and 2000.MPF as the two channels of one folder and names each from the other; no other program', () => {
      expect(fileChannel('1000.MPF', p)).toMatchObject({ channel: { id: '1' }, stem: '000' });
      expect(fileChannel('2000.mpf', p)).toMatchObject({ channel: { id: '2' }, stem: '000' });
      expect(siblingNames('1000.MPF', p)?.map((s) => s.name)).toEqual(['2000.MPF']);
      expect(siblingNames('2000.MPF', p)?.map((s) => s.name)).toEqual(['1000.MPF']);
      expect(siblingsFromListing('1000.MPF', ['1000.MPF', '2000.MPF', '3000.MPF', 'L2001.SPF', '2101.SPF', '2000.SPF', '12000.MPF'], p)?.found.map((f) => f.name)).toEqual(['2000.MPF']);
      for (const name of ['2101.SPF', 'L1000.SPF', '1000.SPF', '3000.MPF', '1001.MPF', '11000.MPF']) expect(fileChannel(name, p), name).toBeNull();
    });

    it('pairs the waits; one that is missing is reported', () => {
      expect(marksOf(ONE, '1').map((m) => [m.mark, m.partners])).toEqual([
        ['10', ['1', '2']],
        ['1', ['1', '2']],
      ]);
      expect(check(ONE, TWO)).toEqual([]);
      expect(check(ONE, TWO.filter((l) => !l.includes('waitm'))).map((f) => [f.kind, f.channel, f.line, f.mark, f.other])).toEqual([['missing', '1', 3, '1', '2']]);
    });

    it('is what the plain preset cannot do: there the names are not known, and it says so', () => {
      const plain = preset('sinumerik', 'sinumerik-2channel');
      expect(check(ONE, TWO, plain).map((f) => [f.kind, f.channel])).toEqual([
        ['partner-name-not-known', '1'],
        ['partner-name-not-known', '2'],
      ]);
    });

    it('says in its label what it rests on and what it leaves out', () => {
      const label = profileOf('sinumerik').machineParams?.channels?.presets.find((x) => x.id === 'sinumerik-dmg-structure')?.label;
      expect(label).toMatch(/training books, not tried on a machine/);
      expect(label).toMatch(/inside the subprograms .* are not compared/);
    });
  });

  describe('D7.6: sinumerik-wfl-sync', () => {
    const p = preset('sinumerik', 'sinumerik-wfl-sync');
    const cp = compileProfile(profileOf('sinumerik'));
    const marksOf = (lines: string[], channel: string) => findMarks(lines, cp, p, { channelOf: () => channel }).marks;
    const check = (one: string[], two: string[]) =>
      checkSyncMarks({ '1': marksOf(one, '1'), '2': marksOf(two, '2') }, p).map((f) => [f.kind, f.channel, f.line, f.mark, f.other]);
    const ONE = ['N10 SYNC(1)', 'N20 TLCH1("T1",0,1)', 'N30 G1 X60 F0.2', 'N40 SYNC( 2 ) ; PART TAKEN OVER', 'N50 sync(99)', 'N60 M30'];
    const TWO = ['N10 sync(1)', 'N20 SYNC(2)', 'N30 SYNC(99)', 'N40 M30'];

    it('reads the cycle in small and capital letters, each wait for the other channel; no other word, no comment', () => {
      expect(marksOf(ONE, '1').map((m) => [m.line, m.mark, m.partners, m.blocking])).toEqual([
        [1, '1', ['1', '2'], true],
        [4, '2', ['1', '2'], true],
        [5, '99', ['1', '2'], true],
      ]);
      expect(marksOf(['; SYNC(3)', 'MSG("SYNC(3)")', 'RESYNC(3)', 'SYNC_C(3)', 'SYNCFCT(1,3,$AA_IW[X])', 'ID=1 WHENEVER $AA_IW[X]>5 DO $R1=1'], '1')).toEqual([]);
    });

    it('a correct pair gives no finding; a wait that is missing or in another order does', () => {
      expect(check(ONE, TWO)).toEqual([]);
      expect(check(ONE, ['N10 sync(1)', 'N30 SYNC(99)', 'N40 M30'])).toEqual([['missing', '1', 4, '2', '2']]);
      expect(check(['SYNC(1)', 'M30'], ['SYNC(1)', 'SYNC(4)', 'M30'])).toEqual([['missing', '2', 2, '4', '1']]);
      expect(check(['SYNC(1)', 'SYNC(2)'], ['SYNC(2)', 'SYNC(1)']).map((f) => f[0])).toEqual(['out-of-order']);
    });

    it('a number above 99 is reported: the cycle takes 0 to 99', () => {
      expect(check(['SYNC(0)', 'SYNC(100)'], ['SYNC(0)', 'SYNC(100)']).map((f) => [f[0], f[3]])).toEqual([
        ['mark-out-of-range', '100'],
        ['mark-out-of-range', '100'],
      ]);
    });

    it('the declaration of the cycle in one program only is no wait', () => {
      expect(check(['EXTERN SYNC(INT)', 'SYNC(1)'], ['SYNC(1)'])).toEqual([]);
      expect(check(['EXTERN SYNC( INT )', 'PROC SYNC(INT NR)', 'SYNC(1)'], ['SYNC(1)'])).toEqual([]);
      // N-B2. The forms of a parameter: NC programming, 840D sl (2019) p. 536. Before, the declaration was a wait
      // with a variable, and the missing SYNC(2) was not reported.
      for (const line of ['EXTERN SYNC(VAR INT)', 'EXTERN  SYNC( var int )', 'EXTERN SYNC(REAL)', 'PROC SYNC(VAR INT NR)', 'EXTERN SYNC(STRING[8])']) {
        expect(check([line, 'SYNC(1)'], ['SYNC(1)', 'SYNC(2)']), line).toEqual([['missing', '2', 2, '2', '1']]);
      }
      expect(marksOf(['SYNC(INTNR)', 'SYNC(VARIANT)'], '1').map((m) => m.mark)).toEqual(['INTNR', 'VARIANT']);
    });

    // B1: the parameter is a whole number from 0 to 99 (chapter 15 p. 11); a variable may be any of them.
    it('a wait with a variable is not compared, and says so once; neither is a wait it may meet', () => {
      expect(check(['N10 SYNC(R1)'], ['N10 SYNC(1)'])).toEqual([['mark-number-not-known', '1', 1, 'R1', undefined]]);
      expect(check(['SYNC(1)', 'SYNC(R1+1)', 'SYNC( R[2] )', 'SYNC(3)'], ['SYNC(1)', 'SYNC(2)', 'SYNC(3)'])).toEqual([['mark-number-not-known', '1', 2, 'R1+1', undefined]]);
      expect(check(['SYNC(1)', 'SYNC(5)'], ['SYNC(R1)', 'SYNC(5)'])).toEqual([['mark-number-not-known', '2', 1, 'R1', undefined]]);
      // Written alike they pair, and the waits beside them are judged.
      expect(check(['SYNC(R1)', 'SYNC(7)'], ['SYNC(R1)'])).toEqual([['missing', '1', 2, '7', '2']]);
      const [finding] = checkSyncMarks({ '1': marksOf(['SYNC(R1)', 'SYNC(R2)'], '1'), '2': marksOf(['SYNC(1)'], '2') }, p);
      expect(t(finding.message.key, finding.message.params)).toMatch(/^The wait R1 in Channel 1 has a variable for its number.* 1 more like it\.$/);
    });

    it('the channel view marks neither of them red', () => {
      const pane = (id: string, lines: string[]) => ({ channel: { id, name: `Channel ${id}`, index: Number(id) - 1 }, lineCount: lines.length, marks: marksOf(lines, id) });
      const one = pane('1', ['SYNC(1)', 'SYNC(R1)']);
      const two = pane('2', ['SYNC(1)', 'SYNC(2)']);
      const a = alignPanes([one, two], p.syncMarks);
      expect(a.states).toEqual([['matched', 'none'], ['matched', 'none']]);
      expect(a.reasons.map((r) => r[1])).toEqual([{ kind: 'number' }, { kind: 'number' }]);
    });

    it('has no file-name rule and says what it leaves out', () => {
      expect(p.fileName).toBeUndefined();
      const label = profileOf('sinumerik').machineParams?.channels?.presets.find((x) => x.id === 'sinumerik-wfl-sync')?.label;
      expect(label).toMatch(/not tried on a machine/);
      expect(label).toMatch(/does not read the tool changes TLCH1 and TLCH4 and does not know that they switch X1 between diameter and radius/);
    });
  });

  it('D7.6: the patterns the guide gives for Citizen programs (dialects.md) find the groups and pair the ! waits', () => {
    const guide = readFileSync(fileURLToPath(new URL('../../../../docs/user/dialects.md', import.meta.url)), 'utf8');
    const field = (label: string): string => new RegExp(`^\\| ${label} \\| `, 'm').exec(guide)![0];
    const pattern = (label: string): string => guide.slice(guide.indexOf(field(label)) + field(label).length).split('`')[1];
    // The form can say "Every path"; the pattern for the group behind the `!` goes into the machines file.
    const named = guide.split('`').find((code) => code.includes('(?<channels>'))!;
    const settings = (partners: ChannelParams['syncMarks'][number]['partners']): ChannelParams => ({
      layout: 'single-file',
      list: [{ id: '1', name: '$1' }, { id: '2', name: '$2' }],
      sectionStart: pattern('Advanced: a section starts at the line matching'),
      sectionEnd: pattern('Advanced: a section ends at the line matching'),
      syncMarks: [
        {
          id: 'queue',
          label: 'waits',
          match: { kind: 'regex', pattern: pattern('Advanced: these codes are found by a pattern') },
          partners,
        },
      ],
    });
    const cp = cpOf('fanuc-lathe');
    const check = (p: ChannelParams, two: string[]) => {
      expect(validateChannels(p, 'channels', null)).toEqual([]);
      const lines = ['O0345', '$0', '#016=1', '$1', 'M03 S1=2500', '!2 L1', 'G01 Z5. F0.05', '!2 L2', 'M02', '%', '$2', ...two, 'M02', '%'];
      const found = resolveDocument('345.PRG', lines, cp, p);
      expect(found.sections.map((s) => [s.channel.id, s.ranges[0].startLine])).toEqual([['1', 4], ['2', 11]]);
      const marks = found.marks;
      return checkSyncMarks({ '1': marks.filter((m) => m.channel === '1'), '2': marks.filter((m) => m.channel === '2') }, p).map((f) => [f.kind, f.line, f.mark]);
    };
    for (const p of [settings({ kind: 'all' }), settings({ kind: 'line', pattern: named, whenAbsent: { kind: 'all' } })]) {
      expect(check(p, ['!1 L1', 'T2100', '!1L2 (WAIT)'])).toEqual([]);
      expect(check(p, ['!1 L1', 'T2100', '(!1 L2)'])).toEqual([['missing', 8, '2']]);
    }
  });

  it('D7.6: sinumerik-2channel-archive — the short names %_N_1_MPF and %_N_2_MPF start the channels too; a longer number is no channel', () => {
    const p = preset('sinumerik', 'sinumerik-2channel-archive');
    const cp = compileProfile(profileOf('sinumerik'));
    const shape = (lines: string[]) => findSections(lines, cp, p).sections.map((s) => [s.channel.id, s.ranges.map((r) => [r.startLine, r.endLine])]);
    const short = ['%_N_1_MPF', 'WAITM(1,1,2)', 'M30', '%_N_1_7_MPF', 'G0 X50', 'M30', '%_N_2_MPF', 'WAITM(1,1,2)', 'M30', '%_N_L10_SPF', 'M17'];
    expect(shape(short)).toEqual([
      ['1', [[1, 4]]],
      ['2', [[7, 10]]],
    ]);
    expect(findSections(short, cp, p).problems).toEqual([]);
    // Both forms in one file, and a main program with a number of its own between them: it ends channel 1 and starts none.
    expect(shape(['%_N_1_MPF', 'M30', '%_N_1000_MPF', 'M30', '%_N_10_MPF', 'M30', '%_N_2_0_MPF', 'M30'])).toEqual([
      ['1', [[1, 3]]],
      ['2', [[7, 8]]],
    ]);
    // A channel the machine does not have is said in both forms, as before for the long one.
    for (const name of ['%_N_3_0_MPF', '%_N_3_MPF', '%_N_10_0_MPF']) {
      const found = findSections(['%_N_1_MPF', 'M30', name, 'M30', '%_N_2_MPF', 'M30'], cp, p);
      expect(found.problems.map((x) => [x.path, x.message.key]), name).toEqual([['line:3', 'channels.problems.unknownChannel']]);
    }
    // No section start: a subprogram with one of the numbers, a longer name.
    expect(shape(['%_N_1_SPF', 'M17', '%_N_1_0_MPFX', 'M30', '%_N_1_MPFX', 'M30'])).toEqual([]);
  });

  it('D7.6: the archive label does not say what the other sections hold, only that they belong to no channel', () => {
    const label = profileOf('sinumerik').machineParams?.channels?.presets.find((x) => x.id === 'sinumerik-2channel-archive')?.label;
    expect(label).toContain("the archive's other sections (such as %_N_1_7_MPF) belong to no channel");
    expect(label).toContain('or %_N_1_MPF');
    expect(label).not.toMatch(/tool data/i);
  });

  it('M12.5: sinumerik-2channel-c — <stem>_C<n>.MPF ties a file to its channel and names its sibling', () => {
    const p = preset('sinumerik', 'sinumerik-2channel-c');
    expect(siblingNames('PART_C1.MPF', p)?.map((s) => [s.channel.id, s.name])).toEqual([['2', 'PART_C2.MPF']]);
    expect(siblingNames('PART_1.MPF', p)).toBeNull();
  });

  it('M12.5: sinumerik-tagged — <PROG_BEGIN_C<n>> starts a channel, <PROG_END_ ends it, other tags are no channel', () => {
    const p = preset('sinumerik', 'sinumerik-tagged');
    const lines = ['<PROG_BEGIN_C1>', 'WAITM(1,1,2)', 'M30', '<PROG_END_C1>', '<PROG_BEGIN_REZ>', 'R1=1', '<PROG_END_REZ>', '<PROG_BEGIN_C2>', 'WAITM(1,1,2)', '<PROG_END_C2>'];
    const found = findSections(lines, compileProfile(profileOf('sinumerik')), p);
    expect(found.sections.map((s) => [s.channel.id, s.ranges.map((r) => [r.startLine, r.endLine])])).toEqual([
      ['1', [[1, 4]]],
      ['2', [[8, 10]]],
    ]);
  });
});
