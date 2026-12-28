// The Brother milling control, CNC-C00 (step D7.3 of docs/planning/more-dialects.md), written ahead
// of its profile: the file is read directly and resolved against `fanuc.json`, because it is not
// registered in `index.ts` yet. Facts: docs/planning/syntax/syntax-brother.md.
//
// What is held here decides what a command does with a Brother program: G20 left in a template
// stops the machine, an L read as a repeat count moves the next hole, a spindle angle read as a
// depth is scaled, a tool change that is not seen keeps an old length offset.

import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import brotherJson from '$lib/data/codes/brother.json';
import fanucJson from '$lib/data/codes/fanuc.json';
import fanucProfile from '$lib/data/profiles/fanuc-gcode.json';
import { axisWordsOf, frameOf, lookupCode } from '$lib/core/codes/lookup';
import { resolveCodeDbFiles, resolveCodeDbs } from '$lib/core/codes/resolve';
import { compileProfile } from '$lib/core/profiles/compile';
import { validateProfile } from '$lib/core/profiles/validate';
import { loadTemplates } from '$lib/core/templates/load';
import { renderTemplate } from '$lib/core/templates/engine';
import type { CodeEntry, CodeParam } from '$lib/core/codes/types';
import type { TemplateDef } from '$lib/core/templates/types';
import codesSchema from '../../../../schemas/codes.schema.json';
import { testValidator } from '../../../../tests/unit/helpers/jsonSchema';

type RawEntry = { code: string; review?: string };
type RawTemplate = { id: string; review?: string; machineType?: string };

const problems: string[] = [];
const FILES = { fanuc: fanucJson, brother: brotherJson } as unknown as Parameters<typeof resolveCodeDbFiles>[0];
resolveCodeDbFiles(FILES, (dialect, p) => problems.push(`${dialect} ${p.path}: ${p.message}`));
const DBS = resolveCodeDbs(FILES, (dialect, p) => problems.push(`${dialect} ${p.path}: ${p.message}`));
const DB = DBS.brother;
const OWN = brotherJson.codes as unknown as RawEntry[];
const OWN_TEMPLATES = brotherJson.templates as unknown as RawTemplate[];
const TEMPLATES: TemplateDef[] = DB.templates ?? [];

const entry = (code: string): CodeEntry => {
  const found = lookupCode(DB, code);
  if (!found) throw new Error(`no ${code} in brother`);
  return found;
};
const param = (code: string, address: string): CodeParam | undefined => entry(code).params?.find((p) => p.address === address);
const words = (code: string): string[] => (entry(code).params ?? []).map((p) => p.address);
const range = (letter: string, from: number, to: number): string[] => Array.from({ length: to - from + 1 }, (_, i) => `${letter}${from + i}`);

const checked = validateProfile(fanucProfile);
if (!checked.ok) throw new Error('the Fanuc profile does not validate');
/** The parent's profile stands in for the Brother one, which does not exist yet. */
const cp = compileProfile(checked.profile);
const SYS = { date: '2026-10-09', time: '12:00', file: 'PART1.nc', stem: 'PART1' };
const render = (t: TemplateDef, values: Record<string, string> = {}): string => {
  const all: Record<string, string> = {};
  for (const p of t.params ?? []) if (p.default !== undefined) all[p.id] = String(p.default);
  const r = renderTemplate(t, { ...all, ...values }, { cp, prevBlockNumber: t.id === 'program-start' ? null : 100, numbered: true, sys: SYS });
  if (!r.ok) throw new Error(`${t.id}: ${JSON.stringify(r.errors)}`);
  return r.text;
};
const template = (id: string): TemplateDef => {
  const t = TEMPLATES.find((x) => x.id === id);
  if (!t) throw new Error(`no template ${id}`);
  return t;
};

/** §5.1 of the note: the G codes of CNC-C00. */
const G_CODES = [
  ...'G0 G1 G2 G3 G4 G9 G10 G12 G13 G17 G18 G19 G22 G23 G28 G29 G30 G31 G36 G37 G38 G39 G40 G41 G42 G43 G44 G49 G50 G51 G50.1 G51.1'.split(' '),
  ...'G52 G53 G54 G55 G56 G57 G58 G59 G54.1 G60 G61 G64 G65 G66 G67 G68 G69 G73 G74 G76 G77 G78 G80 G81 G82 G83 G84 G85 G86 G87 G89'.split(' '),
  ...'G90 G91 G92 G94 G95 G96 G97 G98 G99 G100 G102 G103 G202 G203 G131 G132 G133 G134 G141 G142 G143 G144 G168 G173 G183 G177 G178'.split(' '),
  ...'G181 G182 G185 G189 G186 G210 G277 G278'.split(' '),
  ...range('G', 120, 129),
];
/** §5.3: options outside that list. */
const OPTION_CODES = ['G33', 'G54.2', 'G321', 'G322', 'G323', 'G376', 'G392'];
/** §6: the M codes, without the ranges M501–M599 and M800–M999, which the address M describes. */
const M_CODES = [
  ...'M0 M1 M2 M3 M4 M5 M6 M8 M9 M19 M30 M96 M97 M98 M99 M111 M120 M121 M141 M142 M159 M200 M201 M203 M230 M231 M238 M239'.split(' '),
  ...range('M', 211, 214),
  ...range('M', 221, 224),
  ...range('M', 241, 252),
  ...range('M', 260, 267),
  ...range('M', 269, 287),
  ...range('M', 289, 295),
  ...'M303 M304 M305 M320 M321 M350 M351 M352 M353 M355'.split(' '),
  ...range('M', 360, 369),
  ...range('M', 400, 411),
  ...'M418 M419 M430 M431 M432'.split(' '),
  ...range('M', 434, 445),
  ...'M448 M449 M450 M451 M455 M456'.split(' '),
  ...range('M', 460, 469),
  ...range('M', 479, 487),
  ...range('M', 490, 499),
];
/** §5.2 and §6: the Fanuc entries this control does not have, by the reason. */
const REMOVED: Record<string, string[]> = {
  'an alarm: the units are a machine parameter': ['G20', 'G21'],
  'polar coordinates: hole patterns or macros instead': ['G15', 'G16'],
  'G10 is one block': ['G11'],
  'the high-accuracy modes are M codes': ['G5', 'G5.1', 'G5.4', 'G8', 'G6.2'],
  'no cylinder and no polar interpolation, their aliases G107, G112, G113 with them': ['G7.1', 'G12.1', 'G13.1'],
  'M159 instead': ['G4.1'],
  'not in the list': ['G25', 'G26', 'G28.2', 'G30.1', 'G30.2', 'G32', 'G34', 'G88', 'G92.1'],
  'no compensation in space': ['G41.2', 'G41.3', 'G41.4', 'G41.5', 'G41.6', 'G42.2', 'G42.4', 'G42.5', 'G42.6'],
  'no tool centre point control': ['G43.1', 'G43.4', 'G43.5'],
  'no tilted plane': ['G53.1', 'G53.2', 'G53.6', 'G68.2', 'G68.3', 'G68.4', 'G69.1', 'G54.4'],
  'corner slow-down is a user parameter': ['G62', 'G63'],
  'G66 only': ['G66.1'],
  'G77 and G78 instead': ['G84.2', 'G84.3'],
  'no inverse-time feed': ['G93'],
  // 5h-06: codes the Fanuc mill got later; none is in the lists of §5 and §6.
  'no involute, conical or space curves, no arc with a rotary axis': ['G2.1', 'G3.1', 'G2.2', 'G3.2', 'G2.3', 'G3.3', 'G2.4', 'G3.4'],
  'no reference check, no moves with the offset': ['G27', 'G45', 'G46', 'G47', 'G48'],
  'no tool held square to the path': ['G40.1', 'G41.1', 'G42.1'],
  'no figure copy': ['G72.1', 'G72.2'],
  'no grinding cycles, stroke or infeed': ['G75', 'G79', 'G81.1', 'G160', 'G161'],
  'no electronic gear box by G code': ['G80.4', 'G80.5', 'G81.4', 'G81.5'],
  'no fixed meaning (M7), not needed (M29), not in the list (M198)': ['M7', 'M29', 'M198'],
};

const TAPS = ['G74', 'G77', 'G78', 'G84', 'G177', 'G178', 'G277', 'G278'];
const DRILLING = ['G73', 'G76', 'G81', 'G82', 'G83', 'G85', 'G86', 'G87', 'G89', 'G181', 'G182', 'G185', 'G186', 'G189'];
const PATTERNS = ['G36', 'G37', 'G38', 'G39'];
const MEASURING = range('G', 121, 129);
const THREADS = ['G376', 'G392'];

describe('the Brother file', () => {
  it('extends fanuc, fits the schema and resolves without a report', () => {
    expect([brotherJson.dialect, brotherJson.extends]).toEqual(['brother', 'fanuc']);
    const valid = testValidator().compile(codesSchema as never);
    expect(valid(brotherJson), JSON.stringify(valid.errors?.slice(0, 3))).toBe(true);
    expect(problems).toEqual([]);
    expect(loadTemplates(brotherJson.templates)).toHaveLength(OWN_TEMPLATES.length);
  });

  it('marks every entry and template for review, and every template for mills', () => {
    for (const e of OWN) expect(`${e.code}: ${e.review}`).toBe(`${e.code}: pending`);
    for (const t of OWN_TEMPLATES) expect(`${t.id}: ${t.review} ${t.machineType}`).toBe(`${t.id}: pending mill`);
  });

  it('writes no code twice', () => {
    expect(new Set(OWN.map((e) => e.code)).size).toBe(OWN.length);
  });

  it('knows every code of the CNC-C00 lists', () => {
    // The counts of §12 of the note.
    expect([new Set(G_CODES).size, new Set(M_CODES).size]).toEqual([108, 166]);
    for (const code of [...G_CODES, ...OPTION_CODES, ...M_CODES]) expect(lookupCode(DB, code)?.code, code).toBe(code);
  });

  it('writes nothing that is in none of the lists, but the two codes the thread cycles need', () => {
    const known = new Set([...G_CODES, ...OPTION_CODES, ...M_CODES, 'M322', 'M323']);
    expect(OWN.map((e) => e.code).filter((c) => !known.has(c))).toEqual([]);
  });

  it('removes the Fanuc codes this control does not have, each for a reason', () => {
    const all = Object.values(REMOVED).flat();
    expect([...brotherJson.remove].sort()).toEqual([...all].sort());
    for (const code of [...all, 'G107', 'G112', 'G113']) expect(lookupCode(DB, code), code).toBeNull();
  });

  it('leaves no G or M code of the parent without a decision', () => {
    const listed = new Set([...G_CODES, ...OPTION_CODES, ...M_CODES, ...brotherJson.remove]);
    expect(fanucJson.codes.map((c) => c.code).filter((c) => /^[GM]\d/.test(c) && !listed.has(c) && lookupCode(DB, c))).toEqual([]);
  });

  it('knows E and says that U, V and W are no axes, and that K repeats and L does not', () => {
    expect(DB.addresses?.E?.description).toMatch(/feed on the way back/);
    for (const a of ['U', 'V', 'W']) expect(DB.addresses?.[a]?.description, a).toMatch(/not an extra axis/);
    expect(DB.addresses?.L?.description).toMatch(/never the repeat count of a cycle/);
    expect(DB.addresses?.M?.description).toMatch(/M501 to M599.*M800 to M899.*M900 to M999/);
  });

  it('names no Fanuc-only fact in a text it takes over: no lathe G-code system, no removed code', () => {
    const removed = new RegExp(`\\b(${brotherJson.remove.map((c) => c.replace('.', '\\.')).join('|')})\\b(?!\\.\\d)`);
    for (const e of DB.codes.filter((x) => /^[GM]\d/.test(x.code))) {
      const text = `${e.label} ${e.description} ${(e.params ?? []).map((p) => p.label).join(' ')}`;
      expect(text, e.code).not.toMatch(removed);
      expect(text, e.code).not.toMatch(/system [ABC]\b|IS-B|turret/i);
    }
  });
});

describe('moves', () => {
  it('exactly one code is a plain straight feed move, so Expand Drilling Cycles writes G1', () => {
    // The question `straight_codes` of the crate's cycles.rs asks.
    const straight = DB.codes.filter(
      (e) =>
        e.group === 'motion' &&
        e.sets?.motion === 'feed' &&
        !e.sets.path &&
        !e.pitchFeed &&
        !e.pitchFeedAmbiguous &&
        !axisWordsOf(e) &&
        !e.pole &&
        !(e.params ?? []).some((p) => !p.address.startsWith(',')),
    );
    expect(straight.map((e) => e.code)).toEqual(['G1']);
  });

  it('a spiral: Q is a length in the plane, so a scaled arc keeps no old Q; L is a plain count, so the arc is not read as one turn', () => {
    for (const code of ['G2', 'G3']) {
      const { sets, group, modal } = lookupCode(DBS.fanuc, code)!;
      expect(entry(code), code).toMatchObject({ sets, group, modal });
      expect(words(code), code).toEqual(['R', 'L', 'Q', ',C', ',R']);
      expect(param(code, 'Q'), code).toMatchObject({ unit: 'length', lengthAlong: 'plane', position: 'none' });
      expect(param(code, 'L'), code).toMatchObject({ unit: 'count', position: 'none' });
      // With `arcCount` a spiral written with L would be computed as a plain arc with full turns.
      for (const a of ['L', 'Q']) expect(param(code, a)?.arcCount, `${code} ${a}`).toBeUndefined();
      expect(entry(code).description, code).toMatch(/L6 for 5\.25 turns.*L, Q or a third centre letter as not resolved/);
    }
  });

  it('G60, G100 and M6 are rapid moves of the motion group for their block only, so their way is not timed at the last feed', () => {
    for (const code of ['G60', 'G100', 'M6']) {
      expect(entry(code), code).toMatchObject({ group: 'motion', sets: { motion: 'rapid' } });
      expect(entry(code).modal, code).toBeUndefined();
    }
  });

  it('the arcs in XZ and YZ are refused until G0 to G3, whatever plane is set', () => {
    for (const code of ['G102', 'G103', 'G202', 'G203']) {
      expect(entry(code), code).toMatchObject({ group: 'motion', modal: true, sets: { motion: 'feed' } });
      expect(frameOf(entry(code)), code).toBe('open');
      expect(entry(code).sets?.path, code).toBeUndefined();
      for (const a of words(code)) if (a !== 'F') expect(param(code, a)?.position, `${code} ${a}`).toBe('other');
    }
    for (const code of ['G0', 'G1', 'G2', 'G3', 'G33']) expect(frameOf(entry(code)), code).toBe('close');
  });

  it('a mirror finds one partner for G41 and G42, because G141 and G142 write no side', () => {
    const sided = DB.codes.filter((e) => e.sets?.compSide).map((e) => e.code);
    expect(sided).toEqual(['G41', 'G42']);
    for (const code of ['G141', 'G142']) expect(entry(code), code).toMatchObject({ group: 'compensation', modal: true, sets: { radiusComp: 'on' } });
  });

  it('a move that a signal can end leaves the position unknown', () => {
    expect(DB.codes.filter((e) => e.mayStopShort).map((e) => e.code).sort()).toEqual(['G31', 'G131', 'G132', ...MEASURING].sort());
    for (const code of ['G31', 'G131', 'G132']) {
      expect(entry(code).modal, code).toBeUndefined();
      expect(words(code), code).toEqual(expect.arrayContaining(['X', 'Y', 'Z', 'F']));
    }
  });

  it('a dwell is a time in P or X, in seconds with a point, and never a count', () => {
    for (const a of ['P', 'X']) expect(param('G4', a)?.unit, a).toBe('dwell');
    // Both letters are timed. P first: Expand Drilling Cycles writes the dwell of G82 with it.
    expect(entry('G4').dwell).toEqual({ seconds: ['P', 'X'] });
    expect(entry('G4').description).not.toMatch(/Time Estimate/);
    for (const code of [...DRILLING, 'G74', 'G84']) {
      expect(param(code, 'P'), code).toMatchObject({ unit: 'dwell', position: 'none' });
      expect(param(code, 'P')?.expandRole, code).toBe(code === 'G82' ? 'dwell' : undefined);
    }
    expect(entry('G82').expand).toMatchObject({ steps: expect.arrayContaining([{ step: 'dwell', at: 'bottom' }]) });
  });

  it('reference points go up to 6, without the axes U, V and W', () => {
    expect(param('G30', 'P')).toMatchObject({ min: 2, max: 6 });
    for (const code of ['G28', 'G29', 'G30']) {
      expect(words(code).filter((a) => a !== 'P'), code).toEqual(['X', 'Y', 'Z', 'A', 'B', 'C']);
      expect(axisWordsOf(entry(code)), code).toBe('machine');
    }
  });
});

describe('the tool change', () => {
  it('G100 and M6 are the same: cycle, compensation and length offset end, the motion code stays', () => {
    for (const code of ['G100', 'M6']) {
      expect(entry(code), code).toMatchObject({ sets: { motion: 'rapid', cycle: 'cancel', lengthComp: 'off', radiusComp: 'off' } });
      expect(entry(code).modal, code).toBeUndefined();
    }
    expect(entry('M6').params).toEqual(entry('G100').params);
  });

  it('L names the next tool: a number, neither a count of repeats nor a length', () => {
    expect(param('G100', 'L')).toMatchObject({ unit: 'count', position: 'none' });
    expect(param('G100', 'L')?.expandRole).toBeUndefined();
    expect(param('G100', 'L')?.label).toMatch(/not a repeat count/);
  });

  it('X, Y and Z are positions; an R, a height on older controls, makes the block refused', () => {
    for (const a of ['X', 'Y', 'Z']) expect(param('G100', a)?.position, a).toBeUndefined();
    expect(param('G100', 'R')?.position).toBe('other');
    expect(axisWordsOf(entry('G100'))).toBeFalsy();
  });
});

describe('coordinates', () => {
  it('mirror, scaling and rotation are frames; the mirror opens and closes per axis', () => {
    expect(['G51', 'G51.1', 'G68', 'G168'].map((c) => frameOf(entry(c)))).toEqual(['open', 'open', 'open', 'open']);
    expect(['G50', 'G50.1', 'G69'].map((c) => frameOf(entry(c)))).toEqual(['close', 'close', 'close']);
    expect(entry('G51.1')).toMatchObject({ group: 'mirror', frameByAxis: true, axisWords: 'data' });
    expect(entry('G50.1').description).toMatch(/not named stays mirrored/);
  });

  it('G50 is no speed clamp and stands alone, as G51 does; a factor is a whole number', () => {
    expect(entry('G50').sets?.speedLimit).toBeUndefined();
    for (const code of ['G50', 'G51']) expect(entry(code).alone, code).toBe(true);
    for (const a of ['P', 'I', 'J', 'K']) {
      expect(param('G51', a), a).toMatchObject({ unit: 'count' });
      expect(param('G51', a)?.decimals, a).toBeUndefined();
    }
  });

  it('the angle of G68 has to be written, G168 takes a storage number', () => {
    expect(param('G68', 'R')).toMatchObject({ required: true, unit: 'angle', min: -360, max: 360 });
    expect(param('G168', 'Q')).toMatchObject({ unit: 'count', min: 1, max: 4 });
  });

  it('48 extra offsets, and G54.1 without P is the first', () => {
    for (const code of ['G54', 'G54.1']) {
      expect(param(code, 'P'), code).toMatchObject({ min: 1, max: 48 });
      expect(param(code, 'P')?.required, code).toBeUndefined();
    }
    expect(entry('G54.2')).toMatchObject({ requires: ['P'], modal: true });
    expect(param('G54.2', 'P')).toMatchObject({ min: 0, max: 8 });
    expect(entry('G54.2').description).toMatch(/go clear of the part first/);
    // CNC-C00 advanced operation 2015 p.604-605: at P0 the axes stay, whatever the parameter says.
    expect(entry('G54.2').description).toMatch(/At P0 the axes stay and the coordinates change/);
  });

  it('G10 names the tool tables it knows and writes data only; G210 and G22 are data too', () => {
    expect(entry('G10')).toMatchObject({ wordsAreData: true, shift: true });
    expect(param('G10', 'L')?.toolOffsetValues).toEqual(['10', '11', '90']);
    expect(entry('G10').description).toMatch(/L numbers for cutter compensation are not known/);
    for (const code of ['G22', 'G210']) expect(entry(code).wordsAreData, code).toBe(true);
  });

  it('G92 limits the speed with S and Q, and G96 needs its axis', () => {
    expect(entry('G92')).toMatchObject({ sets: { speedLimit: true }, shift: true, axisWords: 'data' });
    expect(param('G92', 'Q')).toMatchObject({ unit: 'count' });
    expect(entry('G96').requires).toEqual(['P']);
    expect(param('G96', 'P')).toMatchObject({ min: 1, max: 3, unit: 'count' });
  });
});

describe('calls', () => {
  it('M98 calls by P, by H or by both, repeats with L and packs no count into P', () => {
    expect(entry('M98')).toMatchObject({ call: true, alone: true, requires: ['P', 'H'] });
    expect(param('M98', 'P')?.programNumber).toBe('plain');
    expect(param('M98', 'P')?.required).toBeUndefined();
    expect(param('M98', 'H')?.programNumber).toBeUndefined();
    expect(param('M98', 'L')).toMatchObject({ unit: 'count', max: 9999 });
  });

  it('G66 calls after every move until G67', () => {
    expect(entry('G66')).toMatchObject({ modal: true, requires: ['P'], sets: { callAfterMoves: 'on' } });
    expect(entry('G67').sets?.callAfterMoves).toBe('off');
    expect(entry('G65')).toMatchObject({ call: true, wordsAreData: true });
  });

  it('M96 names a program; M2, M30, M96 to M99 stand alone; codes that only refuse other M codes do not', () => {
    expect(param('M96', 'P')?.programNumber).toBe('plain');
    for (const code of ['M2', 'M30', 'M96', 'M97', 'M98', 'M99']) expect(entry(code).alone, code).toBe(true);
    for (const code of ['M0', 'M1', 'M159', 'M203', 'M352', 'M498']) expect(entry(code).alone, code).toBeUndefined();
  });
});

describe('the cycles', () => {
  it('repeat with K; L is never a count of repeats', () => {
    for (const code of [...DRILLING, ...TAPS]) {
      expect(entry(code), code).toMatchObject({ group: 'cycle', modal: true, sets: { cycle: 'start' } });
      expect(param(code, 'K'), code).toMatchObject({ unit: 'count', min: 0, position: 'none', expandRole: 'repeat' });
      expect(param(code, 'L')?.expandRole, code).toBeUndefined();
    }
    const repeats = DB.codes.flatMap((e) => (e.params ?? []).filter((p) => p.expandRole === 'repeat').map((p) => `${e.code} ${p.address}`));
    expect(repeats.sort()).toEqual([...DRILLING, ...TAPS].map((c) => `${c} K`).sort());
  });

  it('L is a feed in a drilling cycle and a spindle speed in a tapping cycle', () => {
    for (const code of ['G81', 'G82', 'G86', 'G181', 'G182', 'G186']) expect(param(code, 'L')?.unit, code).toBe('feed');
    for (const code of ['G77', 'G78', 'G177', 'G178', 'G277', 'G278']) {
      expect(param(code, 'L'), code).toMatchObject({ unit: 'count' });
      expect(param(code, 'L')?.label, code).toMatch(/Spindle speed on the way back/);
    }
  });

  it('E is a feed in every cycle that reads one, so Scale Feed names the E and the L it has left', () => {
    const withE = ['G81', 'G82', 'G85', 'G86', 'G89', 'G181', 'G182', 'G185', 'G186', 'G189', 'G177', 'G178'];
    expect(DB.codes.filter((e) => e.group === 'cycle' && e.params?.some((p) => p.address === 'E' && p.unit === 'feed')).map((e) => e.code).sort()).toEqual([...withE].sort());
    for (const code of withE) {
      expect(param(code, 'E'), code).toMatchObject({ unit: 'feed', min: 0, position: 'none' });
      const left = param(code, 'L')?.unit === 'feed' ? /names the E and the L it has left: change them yourself/ : /names the E it has left: change that one yourself/;
      expect(entry(code).description, code).toMatch(left);
    }
  });

  it('I and J of the cycles for two walls are levels in Z, and the depth is a plain position', () => {
    // C p. 163, 164. The mark that kept Multiply X and Y out of the whole cycle is gone: the
    // command takes I and J with Z (tests/brother.rs of the crate).
    for (const code of DRILLING) {
      expect(param(code, 'Z')?.lengthAlong, code).toBeUndefined();
      expect(param(code, 'Z')?.unit, code).toBeUndefined();
      expect(entry(code).description, code).not.toMatch(/Address Arithmetic/);
    }
  });

  it('spindle angles are angles, W and V are distances, I and J of the cycles for two walls are positions', () => {
    for (const [code, a] of [['G76', 'V'], ['G87', 'V'], ['G86', 'Q'], ['G186', 'Q']]) expect(param(code, a), `${code} ${a}`).toMatchObject({ unit: 'angle', position: 'none' });
    for (const code of ['G73', 'G81', 'G82', 'G83', 'G86', 'G181', 'G182', 'G186', 'G173', 'G183', 'G77', 'G78', 'G277', 'G278']) {
      for (const a of ['W', 'V']) expect(param(code, a), `${code} ${a}`).toMatchObject({ unit: 'length', position: 'none' });
    }
    for (const code of ['G181', 'G182', 'G185', 'G186', 'G189']) for (const a of ['I', 'J']) expect(param(code, a)?.position, `${code} ${a}`).toBe('tool-axis');
  });

  it('only the plain forms are expanded: a word without a role refuses the block', () => {
    expect(DB.codes.filter((e) => e.expand).map((e) => e.code).sort()).toEqual(['G73', 'G81', 'G82', 'G83']);
    const plain = ['X', 'Y', 'Z', 'R', 'F', 'K'];
    for (const code of ['G73', 'G81', 'G82', 'G83']) {
      const roles = (entry(code).params ?? []).filter((p) => p.expandRole).map((p) => p.address);
      expect(roles.sort(), code).toEqual((code === 'G73' || code === 'G83' ? [...plain, 'Q'] : code === 'G82' ? [...plain, 'P'] : plain).sort());
    }
    // The way back runs at E where E is written, and an expansion knows only F.
    for (const code of ['G85', 'G89']) expect(entry(code).expand, code).toBeUndefined();
    // Without Q and W the hole is drilled in one go: no field may ask for Q.
    for (const code of ['G73', 'G83']) expect(param(code, 'Q')?.required, code).toBeUndefined();
  });

  it('every tapping cycle carries the flags and starts the spindle, and the pitch is no feed', () => {
    const all = [...TAPS, 'G133', 'G134'].sort();
    expect(DB.codes.filter((e) => e.tapping).map((e) => e.code).sort()).toEqual(all);
    expect(DB.codes.filter((e) => e.pitchFeed).map((e) => e.code).sort()).toEqual([...all, 'G33', ...THREADS].sort());
    for (const code of all) expect(entry(code).sets, code).toEqual({ cycle: 'start', spindle: 'on' });
    for (const code of all.filter((c) => c !== 'G74' && c !== 'G84')) {
      expect(param(code, 'I'), code).toMatchObject({ unit: 'length', position: 'none' });
      expect(param(code, 'J'), code).toMatchObject({ unit: 'count', decimals: true, position: 'none' });
      expect(param(code, 'F'), code).toBeUndefined();
      expect(entry(code).description, code).not.toMatch(/M29/);
    }
  });

  it('every other cycle without a spindle of its own says to start it, the ones that control it set it', () => {
    for (const code of ['G76', 'G86', 'G87', 'G186']) expect(entry(code).sets?.spindle, code).toBe('on');
    for (const code of ['G73', 'G81', 'G82', 'G83', 'G85', 'G89', 'G181', 'G182', 'G185', 'G189', 'G173', 'G183']) {
      expect(entry(code).sets?.spindle, code).toBeUndefined();
      expect(entry(code).description, code).toMatch(/Start the spindle before/);
    }
  });

  it('G173, G183, circles, patterns and G133/G134 hold for their block only', () => {
    for (const code of ['G12', 'G13', ...PATTERNS, 'G133', 'G134', 'G173', 'G183']) {
      expect(entry(code), code).toMatchObject({ group: 'cycle', sets: { cycle: 'start' } });
      expect(entry(code).modal, code).toBeUndefined();
      expect(entry(code).expand, code).toBeUndefined();
    }
    for (const code of ['G173', 'G183']) expect(entry(code).description, code).toMatch(/stays at the bottom/);
  });

  it('a hole pattern counts holes in K, and turning it is refused by its angle or its steps', () => {
    for (const code of PATTERNS) {
      expect(param(code, 'K'), code).toMatchObject({ unit: 'count', max: 999, position: 'none' });
      // The tool leaves the position of the block: `beside_position` of the crate's path.rs.
      expect(param(code, 'I')?.lengthAlong, code).toBe('plane');
      expect((entry(code).params ?? []).some((p) => p.inPlane), code).toBe(true);
    }
    for (const code of ['G36', 'G37']) expect(param(code, 'J'), code).toMatchObject({ unit: 'angle', inPlane: 'angle' });
    for (const code of ['G38', 'G39']) expect(param(code, 'J'), code).toMatchObject({ unit: 'length', inPlane: 'side' });
    expect(param('G36', 'P')).toMatchObject({ unit: 'count', decimals: true });
    expect(param('G39', 'P')).toMatchObject({ unit: 'count' });
    for (const code of ['G12', 'G13']) expect(param(code, 'D'), code).toMatchObject({ unit: 'count', required: true });
  });

  it('every cycle word that is no axis says what it is, so a shift can judge the block', () => {
    const axes = new Set(['X', 'Y', 'Z', 'A', 'B', 'C']);
    for (const { code } of OWN) {
      const e = entry(code);
      if (e.sets?.cycle !== 'start') continue;
      for (const p of e.params ?? []) if (!axes.has(p.address)) expect(p.position, `${code} ${p.address}`).toBeDefined();
    }
  });

  it('G80 and the motion codes end a cycle, and so does the turning spindle', () => {
    expect(entry('G80').sets?.cycle).toBe('cancel');
    expect(entry('M142').sets?.cycle).toBe('cancel');
  });
});

describe('measuring and threads', () => {
  it('a corner, a groove and a web are refused by Translate, Rotate and Mirror: distances with a sign, a width letter that would have to change', () => {
    for (const code of ['G121', 'G122', 'G123', 'G129']) {
      // `position: 'other'` is read only on a cycle: with `nonmodal` half of the block was moved.
      expect(entry(code), code).toMatchObject({ group: 'cycle', sets: { cycle: 'start' } });
      for (const a of words(code)) expect(param(code, a), `${code} ${a}`).toMatchObject(a === 'D' || a === 'Q' ? { unit: 'count', position: 'none' } : { position: 'other' });
      expect(entry(code).description, code).toMatch(/Translate, Rotate and Mirror refuse a program with this block/);
    }
  });

  it('a hole and a boss are moved and turned whole: R is a height in Z, the diameter a length in the plane', () => {
    for (const code of ['G124', 'G125', 'G126', 'G127']) {
      expect(entry(code), code).toMatchObject({ group: 'cycle', sets: { cycle: 'start' } });
      for (const a of ['X', 'Y', 'Z']) expect(param(code, a)?.position, `${code} ${a}`).toBeUndefined();
      expect(param(code, 'R')?.position, code).toBe('tool-axis');
      expect(param(code, 'I'), code).toMatchObject({ unit: 'length', position: 'none', lengthAlong: 'plane' });
      for (const a of ['D', 'Q']) expect(param(code, a), `${code} ${a}`).toMatchObject({ unit: 'count', position: 'none' });
    }
    expect(words('G128')).toEqual(['X', 'Y', 'Z', 'Q']);
    for (const code of ['G124', 'G125', 'G126', 'G127', 'G128']) expect(entry(code).description, code).toMatch(/take it along/);
  });

  it('a measuring block holds for its block and changes no compensation', () => {
    for (const code of MEASURING) {
      expect(entry(code).modal, code).toBeUndefined();
      expect(entry(code).sets?.radiusComp, code).toBeUndefined();
    }
    // Distances from the measured point, after which the position is not known.
    // C p. 246: counted from the measured position, never from the zero point of the machine.
    expect(axisWordsOf(entry('G120'))).toBe('machine');
    expect(DB.codes.filter((e) => e.measuredPoint === true).map((e) => e.code)).toEqual(['G120']);
  });

  it('the thread cycles are refused as a whole and name the option', () => {
    for (const code of THREADS) {
      expect(entry(code), code).toMatchObject({ axisWords: 'data', sets: { cycle: 'start' } });
      for (const a of ['X', 'Y', 'Z', 'R']) expect(param(code, a)?.position, `${code} ${a}`).toBe('other');
      expect(entry(code).description, code).toMatch(/lathe option/);
    }
    expect(param('G376', 'I')).toMatchObject({ unit: 'count' });
    // The letter of the start angle cannot be read in the manual.
    expect(entry('G376').verify).toBe(true);
    // 5h-06: M497 stands in a second manual with the same meaning.
    expect(entry('M497').verify).toBeUndefined();
    expect(entry('M497').label).toBe('No tool washing at the next tool change');
    expect(TEMPLATES.filter((t) => /G(33|376|392)\b/.test(t.body))).toEqual([]);
  });
});

describe('what the control refuses', () => {
  const has = (code: string): string[] => entry(code).conflicts ?? [];

  it('under scaling (note 9 of the scaling page)', () => {
    const codes = 'G12 G13 G22 G23 G28 G29 G30 G52 G53 G54 G55 G56 G57 G58 G59 G54.1 G60 G92 G100 M6 G102 G120'.split(' ');
    for (const code of [...codes, ...MEASURING]) expect(has(code), code).toContain('frame:scaling');
  });

  it('under mirroring (note 3 of the mirror page)', () => {
    const codes = 'G12 G13 G22 G23 G28 G29 G30 G31 G36 G52 G53 G54 G55 G56 G57 G58 G59 G54.1 G60 G92 G100 M6 G102 G120 G131 G132'.split(' ');
    for (const code of [...codes, ...MEASURING]) expect(has(code), code).toContain('frame:mirror');
  });

  it('under rotation, G17 to G19 too; "G17 G68" in one block is the regular form, and Check Program knows it', () => {
    for (const code of ['G28', 'G52', 'G92', 'G120', 'G131', 'G132', ...MEASURING]) expect(has(code), code).toContain('frame:frame');
    for (const code of ['G17', 'G18', 'G19']) expect(has(code), code).toEqual(['frame:frame']);
  });

  it('single words: a corner under scaling, a spiral also under a mirror, G10 on the work offset in use (5d-20)', () => {
    const words = (code: string) => (entry(code).wordConflicts ?? []).map((row) => [row.words.join(' '), row.values?.join(' ') ?? '', row.conflicts.join(' ')]);
    const corner = [',C ,R', '', 'frame:scaling'];
    expect(words('G1')).toEqual([corner]);
    for (const code of ['G2', 'G3']) expect(words(code), code).toEqual([corner, ['L Q', '', 'frame:scaling frame:mirror']]);
    expect(words('G10')).toEqual([
      ['L', '2 99', 'frame:scaling frame:mirror'],
      ['L', '20 98', 'frame:scaling frame:mirror'],
    ]);
    expect(entry('G10').wordConflicts?.map((row) => row.offsetInUse)).toEqual([{ word: 'P', codes: ['G54', 'G55', 'G56', 'G57', 'G58', 'G59'] }, { word: 'P' }]);
  });

  it('in the high-accuracy modes; M96 only in mode B, and no mode while M96 is on', () => {
    const [a, b] = [range('M', 260, 267), range('M', 280, 287)];
    for (const code of ['G31', 'G120', 'G131', 'G132', ...MEASURING]) expect(has(code), code).toEqual(expect.arrayContaining([...a, ...b].map((m) => `code:${m}`)));
    expect(has('M96')).toEqual(b.map((m) => `code:${m}`));
    for (const code of [...a, ...b]) expect(has(code), code).toEqual(['code:M96']);
  });

  it('the turning spindle without M142', () => {
    for (const code of ['M303', 'M304', 'M305']) {
      expect(has(code), code).toEqual(['!code:M142']);
      expect(entry(code).description, code).toMatch(/M142 has to be in force/);
    }
  });
});

describe('M codes that change more than a switch', () => {
  it('M19, M111 and M142 stop the spindle, and stay in force', () => {
    for (const code of ['M19', 'M111', 'M142']) {
      expect(entry(code).modal, code).toBe(true);
      expect(entry(code).sets?.spindle, code).toBe('off');
    }
  });

  it('the word of M19 is an angle', () => {
    expect(param('M19', 'R')).toMatchObject({ unit: 'angle', min: -360, max: 360 });
  });

  it('M410, M411 and M200 leave Z at a height the program does not say, so Expand Drilling Cycles does not go back to the old one', () => {
    // C p. 280. No page of this control says where Z stands behind M200.
    expect(DB.codes.filter((e) => e.sets?.home).map((e) => e.code)).toEqual(['M200', 'M410', 'M411']);
    for (const code of ['M410', 'M411']) {
      expect(entry(code).sets, code).toEqual({ home: ['Z'] });
      expect(entry(code).modal, code).toBeUndefined();
      expect(entry(code).params, code).toBeUndefined();
      expect(entry(code).call, code).toBeUndefined();
      expect(entry(code).description, code).toMatch(/without a new Z, Expand Drilling Cycles changes nothing/);
    }
    expect(entry('M200').sets).toEqual({ home: ['Z'] });
    // The text claims no height: it says that nobody knows.
    expect(entry('M200').description).toMatch(/does not say where Z stands afterwards.*write Z again.*without a new Z, Expand Drilling Cycles changes nothing/);
    expect(entry('M201').sets).toBeUndefined();
  });

  it('M203 runs a subprogram like M98, so no position is known behind it', () => {
    // Operation manual of the S500X1 and S700X1 (2005), p. 628.
    expect(entry('M203')).toMatchObject({ call: true, params: [{ address: 'P', programNumber: 'plain' }] });
    expect(entry('M203').description).toMatch(/subprogram P.*position after it is not known/);
  });

  it('says which two-digit M codes are only signals', () => {
    expect(DB.addresses?.M?.description).toMatch(/M7 among them.*switch nothing by themselves/);
  });
});

describe('the templates', () => {
  it('no template a Brother program sees writes a code this control does not have', () => {
    for (const t of TEMPLATES) {
      for (const line of render(t).split('\n')) {
        for (const [, code] of line.replace(/\([^)]*\)/g, '').matchAll(/([GM]\d+(?:\.\d)?)(?![\d.])/g)) {
          expect(lookupCode(DB, code), `${t.id}: ${code}`).not.toBeNull();
        }
      }
      expect(JSON.stringify(t), t.id).not.toMatch(/M29|IS-B|G68\.2|G53\.1/);
    }
  });

  // The control has no tilted working plane, and a child database could not drop a template of its
  // parent when this set was written (`removeTemplates` came with 5h-06): the id `tilted-plane`
  // carries a mirror here, and the parent's own `mirror` is removed. The Insert panel and the quick pick show
  // the label and the group (the palette's command title: contrib/templates.test.ts).
  it('the template with the parent id `tilted-plane` is titled and grouped as a mirror', () => {
    const t = template('tilted-plane');
    const parent = loadTemplates(fanucJson.templates).find((x) => x.id === 'tilted-plane')!;
    expect(parent.label).toMatch(/tilted/i);
    expect(t.label).toBe('Mirror a contour (G51.1, G50.1)');
    expect(t.group).toBe('Coordinates');
    expect(JSON.stringify(t).replace('"tilted-plane"', '""')).not.toMatch(/tilt/i);
    // One template of that id in what a Brother program sees, and it is this one.
    expect(TEMPLATES.filter((x) => x.id === 'tilted-plane').map((x) => x.label)).toEqual([t.label]);
    expect(render(t)).toMatch(/G51\.1[\s\S]*G50\.1/);
  });

  it('no lone G49 and no G50 in a start-up line, and one M code per block', () => {
    for (const t of TEMPLATES) {
      const text = render(t);
      expect(text, t.id).not.toMatch(/\bG49\b|\bG50\b(?!\.)/);
      for (const line of text.split('\n')) expect(line.replace(/\([^)]*\)/g, '').match(/M\d/g)?.length ?? 0, `${t.id}: ${line}`).toBeLessThan(2);
    }
  });

  it('writes every length, feed and dwell with a decimal point', () => {
    for (const t of TEMPLATES) {
      for (const line of render(t).split('\n')) {
        const plain = line.replace(/\([^)]*\)/g, '').replace(/^N\d+/, '');
        for (const [word, letter] of plain.matchAll(/([XYZRFQVWEIJ])-?\d[\d.]*/g)) expect(word, `${t.id}: ${letter}`).toContain('.');
        if (/G8[269]|G76/.test(plain)) for (const [word] of plain.matchAll(/P[\d.]+/g)) expect(word, t.id).toContain('.');
      }
    }
  });

  it('does not promise a turning magazine: only a machine with a tool arm turns it at T', () => {
    expect(template('tool-change').description).toMatch(/tool arm.*turret only keeps the number/);
  });

  it('writes the Brother forms', () => {
    const lines = (id: string, values = {}) => render(template(id), values).split('\n');
    expect(lines('tool-change', { next: '2' })).toEqual(['N110 (D10 END MILL)', 'N120 G100 T1 X0. Y0. Z25. G43 H1 S3000 M3', 'N130 T2', 'N140 M8']);
    expect(lines('tool-change-next')[1]).toBe('N120 G100 T1 L2 X0. Y0. Z25. G43 H1 S3000 M3');
    expect(lines('tapping')).toEqual(['N110 G98 G77 X10. Y10. Z-16. R5. I1. S900', 'N120 G80']);
    expect(lines('tapping-steps', { cyc: 'G78' })[0]).toContain('G78 X10. Y10. Z-28. R5. Q6.5 I1. S600');
    expect(lines('local-call', { l: '3' })).toEqual(['N110 M98 H5000 L3']);
    expect(lines('subprogram-call', { l: '3' })).toEqual(['N110 M98 P2010 L3']);
    expect(lines('boring-spindle-stop', { q: '45' })[0]).toContain('P0.5 Q45. F90. S1000');
    expect(lines('program-end').at(-1)).toBe('N150 M30');
  });

  it("the parent's tilted plane is not offered: its id carries the mirror", () => {
    expect(render(template('tilted-plane'), { axis: 'Y', at: '12.5' }).split('\n')).toEqual(['N110 G51.1 Y12.5', 'N120 (CONTOUR TO MIRROR)', 'N130 G50.1 Y0.']);
    expect(`${template('tilted-plane').label} ${template('tilted-plane').description}`).not.toMatch(/tilt/i);
  });

  it('a hole pattern stores the cycle with K0, drills, and ends with G80', () => {
    for (const [id, code] of [['hole-circle', 'G36'], ['hole-line', 'G37'], ['hole-grid', 'G39']]) {
      const lines = render(template(id)).split('\n');
      expect(lines[0], id).toMatch(/ G81 Z\S+ R\S+ F\S+ K0$/);
      expect(lines[1], id).toContain(` ${code} X`);
      expect(lines[2], id).toBe('N130 G80');
    }
  });

  const DIR = fileURLToPath(new URL('../../../../tests/fixtures/templates/brother/', import.meta.url));

  it('has one golden for every template the file writes', () => {
    expect(readdirSync(DIR).sort()).toEqual(OWN_TEMPLATES.map((t) => `${t.id}.json`).sort());
  });

  it.each(OWN_TEMPLATES.map((t) => t.id))('%s renders to its golden', (id) => {
    const g = JSON.parse(readFileSync(join(DIR, `${id}.json`), 'utf8')) as { codes: string; template: string; values: Record<string, string>; expected: string };
    expect([g.codes, g.template]).toEqual(['brother', id]);
    expect(render(template(id), g.values)).toBe(g.expected);
  });
});
