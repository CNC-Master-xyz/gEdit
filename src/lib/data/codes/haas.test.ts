// The Haas milling control (step D7.2 of docs/planning/more-dialects.md), written ahead of its
// profile: the file is read directly and resolved against `fanuc.json`, because it is not
// registered in `index.ts` yet. Facts: docs/planning/syntax/syntax-haas.md.
//
// What is held here decides what a command does with a Haas program: a work offset read as polar
// interpolation, a local call read as "interrupt off", a cycle's K read as a repeat count or a
// tapping cycle without its flag would each change the wrong thing without a word.

import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import fanucJson from '$lib/data/codes/fanuc.json';
import haasJson from '$lib/data/codes/haas.json';
import fanucProfile from '$lib/data/profiles/fanuc-gcode.json';
import { axisWordsOf, frameOf, lookupCode } from '$lib/core/codes/lookup';
import { resolveCodeDbFiles, resolveCodeDbs } from '$lib/core/codes/resolve';
import { compileProfile } from '$lib/core/profiles/compile';
import { validateProfile } from '$lib/core/profiles/validate';
import { loadTemplates } from '$lib/core/templates/load';
import { renderTemplate } from '$lib/core/templates/engine';
import type { CodeEntry, CodeParam } from '$lib/core/codes/types';
import type { TemplateDef } from '$lib/core/templates/types';

type RawEntry = { code: string; review?: string; expand?: unknown };
type RawTemplate = { id: string; review?: string; machineType?: string };

const problems: string[] = [];
const FILES = { fanuc: fanucJson, haas: haasJson } as unknown as Parameters<typeof resolveCodeDbFiles>[0];
resolveCodeDbFiles(FILES, (dialect, p) => problems.push(`${dialect} ${p.path}: ${p.message}`));
const DBS = resolveCodeDbs(FILES, (dialect, p) => problems.push(`${dialect} ${p.path}: ${p.message}`));
const OWN = haasJson.codes as unknown as RawEntry[];
const OWN_TEMPLATES = haasJson.templates as unknown as RawTemplate[];
const TEMPLATES: TemplateDef[] = DBS.haas.templates ?? [];

const entry = (code: string): CodeEntry => {
  const found = lookupCode(DBS.haas, code);
  if (!found) throw new Error(`no ${code} in haas`);
  return found;
};
const param = (code: string, address: string): CodeParam | undefined => entry(code).params?.find((p) => p.address === address);

const checked = validateProfile(fanucProfile);
if (!checked.ok) throw new Error('the Fanuc profile does not validate');
/** The parent's profile stands in for the Haas one, which does not exist yet. */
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

/** The drilling, tapping and boring cycles that stay in force until G80 and repeat with L. */
const DRILLING = ['G73', 'G74', 'G76', 'G77', 'G81', 'G82', 'G83', 'G84', 'G85', 'G86', 'G87', 'G88', 'G89'];
const FIVE_AXIS = ['G155', 'G161', 'G162', 'G163', 'G164', 'G165', 'G166', 'G169'];
const TAPS = ['G155', 'G164', 'G174', 'G184', 'G74', 'G84'];
/** The cycles gEdit may write out as single moves; every other one is refused. */
const EXPANDED = ['G73', 'G81', 'G85'];

describe('the Haas file', () => {
  it('extends fanuc and resolves without a problem', () => {
    expect(haasJson.dialect).toBe('haas');
    expect(haasJson.extends).toBe('fanuc');
    expect(problems).toEqual([]);
    expect(loadTemplates(haasJson.templates)).toHaveLength(OWN_TEMPLATES.length);
  });

  it('marks every entry and template for review, and every template for mills', () => {
    for (const e of OWN) expect(`${e.code}: ${e.review}`).toBe(`${e.code}: pending`);
    for (const t of OWN_TEMPLATES) expect(`${t.id}: ${t.review} ${t.machineType}`).toBe(`${t.id}: pending mill`);
  });

  it('writes no code twice and keeps every entry it writes', () => {
    const codes = OWN.map((e) => e.code);
    expect(new Set(codes).size).toBe(codes.length);
    for (const code of codes) expect(entry(code).code).toBe(code);
  });

  it('removes the three Fanuc codes whose aliases are other codes here, and the codes of 5h-06 that no readable source names', () => {
    expect(haasJson.remove).toEqual([
      'G7.1', 'G12.1', 'G13.1',
      'G27', 'G45', 'G46', 'G48', 'G2.1', 'G3.1', 'G2.2', 'G3.2', 'G2.3', 'G3.3', 'G2.4', 'G3.4', 'G40.1', 'G41.1', 'G42.1', 'G72.1', 'G72.2', 'G75',
      'G78', 'G79', 'G80.4', 'G80.5', 'G81.1', 'G81.4', 'G81.5', 'G160',
    ]);
    for (const code of haasJson.remove) expect(lookupCode(DBS.haas, code), code).toBeNull();
    // Absence from the readable pages is no proof, so these stay known.
    for (const code of ['M7', 'M29', 'M198', 'G54.1', 'G95']) expect(lookupCode(DBS.haas, code), code).not.toBeNull();
  });

  it('G49 has its own text: nothing of the Fanuc spindle nose, and M30 ends the offset too (96-0107 p. 169)', () => {
    expect(entry('G49')).toMatchObject({ group: 'lengthComp', sets: { tcp: 'off', lengthComp: 'off' } });
    expect(entry('G49').description).toMatch(/M30/);
    expect(entry('G49').description).not.toMatch(/spindle nose|swivel/);
  });

  it('knows the address E', () => {
    expect(DBS.haas.addresses?.E?.description).toMatch(/hole bottom.*corner rounding/);
    expect(DBS.fanuc.addresses?.E).toBeUndefined();
    expect(DBS.haas.addresses?.K?.description).toMatch(/not a repeat count/);
  });
});

describe('work offsets and coordinates', () => {
  it('G110 to G129 and G154 are work offsets', () => {
    for (let n = 110; n <= 129; n++) {
      expect(entry(`G${n}`), `G${n}`).toMatchObject({ group: 'offset', modal: true, label: `Work offset ${n - 103}` });
    }
    expect(entry('G154')).toMatchObject({ group: 'offset', modal: true });
    expect(param('G154', 'P')).toMatchObject({ required: true, min: 1, max: 99 });
  });

  it('G112 and G113 are not polar interpolation, G107 is the cylinder', () => {
    expect(lookupCode(DBS.fanuc, 'G112')?.group).toBe('polar');
    for (const code of ['G112', 'G113']) {
      expect(entry(code).group).toBe('offset');
      expect(frameOf(entry(code)), code).toBeFalsy();
      expect(axisWordsOf(entry(code)), code).toBeFalsy();
    }
    expect(entry('G107')).toMatchObject({ code: 'G107', group: 'cylindrical', frame: 'open', axisWords: 'data' });
  });

  it('G52 names both readings of setting 33 and claims neither: zeros are not read as "no shift"', () => {
    expect(entry('G52').description).toMatch(/setting 33/);
    expect(entry('G52').description).toMatch(/YASNAC/);
    expect(entry('G52')).toMatchObject({ shift: true, axisWords: 'data' });
    expect(entry('G52').shiftZeroIsNone).toBeUndefined();
  });

  it('mirroring, scaling and rotation are frames; length compensation has its group', () => {
    expect(['G101', 'G51', 'G68'].map((c) => frameOf(entry(c)))).toEqual(['open', 'open', 'open']);
    expect(['G50', 'G69'].map((c) => frameOf(entry(c)))).toEqual(['close', 'close']);
    expect(entry('G143')).toMatchObject({ group: 'lengthComp', sets: { lengthComp: 'on' } });
    expect(entry('G141')).toMatchObject({ group: 'compensation', sets: { radiusComp: 'on' } });
  });

  it('G100 ends the mirror only for the axes it names (runs on "G101 X0 Y0 … G100 X0 / G1 X20. Y30. / G100 Y0 / G1 X40. Y50.": translate refuses the block between the two G100, not the one behind)', () => {
    expect(entry('G101')).toMatchObject({ group: 'mirror', frame: 'open', frameByAxis: true, axisWords: 'data' });
    expect(entry('G100')).toMatchObject({ group: 'mirror', frame: 'close', axisWords: 'data' });
    expect(entry('G100').description).toMatch(/not named stays mirrored/);
    for (const code of ['G100', 'G101']) expect(entry(code).description, code).not.toMatch(/to the end/);
  });

  it('a probe move leaves the position unknown (run: rotate of the block behind "G31 X50. Y20. F100." is refused, M p. 171)', () => {
    expect(DBS.haas.codes.filter((e) => e.mayStopShort).map((e) => e.code).sort()).toEqual(['G31', 'G36', 'G37']);
  });

  it('G90 and G91 name setting 29 and keep what the commands read', () => {
    for (const code of ['G90', 'G91']) {
      const { sets, group, modal } = lookupCode(DBS.fanuc, code)!;
      expect(entry(code), code).toMatchObject({ sets, group, modal });
      expect(entry(code).description, code).toMatch(/setting 29/);
      expect(entry(code).description, code).not.toMatch(/lathe|system A/);
    }
  });

  it('G50 only ends the scaling: no speed clamp of a lathe', () => {
    expect(entry('G50')).toMatchObject({ group: 'scaling', frame: 'close', axisWords: 'data' });
    expect(entry('G50').sets?.speedLimit).toBeUndefined();
    expect(entry('G50').description).not.toMatch(/lathe|clamp/);
  });

  it('G11 and G52 say no more than the sources: no L numbers, absolute values only', () => {
    expect(entry('G11').description).not.toMatch(/\bL\d/);
    expect(entry('G52').description).toMatch(/absolute only/);
  });

  it('G10 promises no table number, as the L numbers are not known', () => {
    expect(entry('G10')).toMatchObject({ shift: true, wordsAreData: true });
    expect(param('G10', 'L')?.toolOffsetValues).toBeUndefined();
    for (const t of TEMPLATES) expect(t.body, t.id).not.toMatch(/G10\b/);
  });
});

describe('moves', () => {
  it('exactly one code is a plain straight feed move, so Expand Drilling Cycles writes G1: a program with G31 and no G1 gets "G1 Z-10.", never "G31 Z-10."', () => {
    // The question `straight_codes` of the crate's cycles.rs asks.
    const straight = DBS.haas.codes.filter(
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
    expect(entry('G31').params?.map((p) => p.address)).toEqual(['X', 'Y', 'Z', 'F']);
  });

  it('G2 and G3 know L as a number of runs, which a rotation keeps and the commands count', () => {
    for (const code of ['G2', 'G3']) {
      const { params, sets, group, modal } = lookupCode(DBS.fanuc, code)!;
      expect(entry(code), code).toMatchObject({ sets, group, modal });
      // The Q of the Fanuc spiral stands in no Haas source at hand.
      expect(entry(code).params?.filter((p) => p.address !== 'L'), code).toEqual(params?.filter((p) => p.address !== 'L' && p.address !== 'Q'));
      // Not a length and not the arc radius (`declared_radius` in path.rs): L6 would read as 0.006 mm.
      expect(param(code, 'L'), code).toMatchObject({ min: 1, unit: 'count', position: 'none', arcCount: 'repeat' });
      expect(param(code, 'L')?.lengthAlong, code).toBeUndefined();
      expect(entry(code).description, code).toMatch(/counts every run of a full circle.*marks the arc as not resolved/);
    }
  });

  it('G60, G103 and G153 give no reason the sources do not give', () => {
    expect(entry('G60').description).toMatch(/plus direction.*[Ss]etting 35/);
    expect(entry('G60').description).not.toMatch(/play/);
    expect(entry('G103').description).not.toMatch(/macro|variable/);
    expect(entry('G153').description).toMatch(/only the number of this cycle and its group/);
  });
});

describe('jumps and calls', () => {
  it('M97 calls a part of the same program: P is a block number, not a program', () => {
    expect(entry('M97')).toMatchObject({ group: 'program', call: true, requires: ['P'] });
    expect(entry('M97').modal).toBeUndefined();
    expect(param('M97', 'P')).toMatchObject({ required: true });
    expect(param('M97', 'P')?.programNumber).toBeUndefined();
    expect(param('M97', 'L')).toMatchObject({ label: 'Repeat count', unit: 'count' });
  });

  it('M96 jumps inside the program and calls no interrupt program', () => {
    expect(entry('M96')).toMatchObject({ flow: 'jump', requires: ['P', 'Q'] });
    expect(entry('M96').modal).toBeUndefined();
    expect(param('M96', 'P')?.programNumber).toBeUndefined();
    expect(param('M96', 'Q')).toMatchObject({ min: 0, max: 63 });
  });

  it('M98 and G150 name a program, without a count packed into P', () => {
    expect(param('M98', 'P')?.programNumber).toBe('plain');
    expect(param('G150', 'P')?.programNumber).toBe('plain');
  });

  it('G150 cannot be moved alone, as its contour stands in program P: adding 5 to X and Y leaves "G150 X0. Y10. … P401" as written', () => {
    expect(param('G150', 'P')?.position).toBe('other');
  });

  it('M0, M6 and M30 say what stops, without the turret lathe, and keep what the commands read', () => {
    for (const code of ['M0', 'M6', 'M30']) {
      expect(OWN.map((e) => e.code), code).toContain(code);
      expect(entry(code).group, code).toBe(lookupCode(DBS.fanuc, code)?.group);
      expect(entry(code).description, code).toMatch(/spindle.*coolant through the spindle/);
      expect(entry(code).description, code).not.toMatch(/[Tt]urret|[Ll]athe/);
    }
    expect(entry('M30').description).toMatch(/tool length offsets/);
    // "M0 / G1 X5." without a new M3 is reported as a cut with the spindle stopped.
    expect(entry('M0').sets?.spindle).toBe('off');
  });

  it('M16 is a tool change like M6', () => {
    expect(entry('M16').group).toBe(entry('M6').group);
    expect(entry('M39').group).toBeUndefined();
  });
});

describe('the cycles', () => {
  it('repeat with L; K is never a count', () => {
    for (const code of [...DRILLING, ...FIVE_AXIS]) {
      expect(entry(code), code).toMatchObject({ group: 'cycle', modal: true, sets: { cycle: 'start' } });
      // The role says where the tool is after "G91 X10. Y5. L5" (run: rotate of the next block
      // goes on from the fifth hole), whether or not the cycle has an expansion.
      expect(param(code, 'L'), code).toMatchObject({ unit: 'count', min: 0, position: 'none', expandRole: 'repeat' });
    }
    // Here L is no repeat of the hole position: the depth steps of a pocket, the number of holes.
    for (const code of ['G12', 'G13', 'G70', 'G71', 'G72']) expect(param(code, 'L')?.expandRole, code).toBeUndefined();
    for (const e of DBS.haas.codes.filter((x) => x.sets?.cycle === 'start')) {
      const k = e.params?.find((p) => p.address === 'K');
      expect(k?.unit, e.code).not.toBe('count');
      expect(k?.expandRole, e.code).toBeUndefined();
    }
  });

  it('only the cycles the format says exactly are expanded', () => {
    expect(DBS.haas.codes.filter((e) => e.expand).map((e) => e.code).sort()).toEqual(EXPANDED);
    // A word without a role makes the block refused: the pecks that get smaller, the full retract, the dwell.
    for (const code of ['G73', 'G83']) {
      for (const address of ['I', 'J', 'K', 'P']) {
        expect(param(code, address), `${code} ${address}`).toBeDefined();
        expect(param(code, address)?.expandRole, `${code} ${address}`).toBeUndefined();
      }
    }
  });

  it('G83 is refused, not expanded, because setting 52 changes where the drill comes back to', () => {
    expect(entry('G83').expand).toBeUndefined();
    for (const code of ['G73', 'G83', 'G163']) expect(entry(code).description, code).toMatch(/[Ss]etting 52/);
  });

  it('a cycle block without X and Y needs setting 28', () => {
    for (const code of ['G73', 'G81', 'G82', 'G83', 'G85']) expect(entry(code).description, code).toMatch(/setting 28/);
  });

  it('the tapping cycles start the spindle: "S900 / G84 …" and "G74 …" without M3 give no finding in Check Program', () => {
    for (const code of TAPS) expect(entry(code).sets, code).toEqual({ cycle: 'start', spindle: 'on' });
    expect(DBS.haas.codes.filter((e) => e.sets?.cycle === 'start' && e.sets.spindle).map((e) => e.code).sort()).toEqual([...TAPS].sort());
  });

  it('G89 is not confirmed: the booklet says feed out and rapid out', () => {
    expect(entry('G89').verify).toBe(true);
    expect(entry('G89').description).toMatch(/at the feed and in another at rapid/);
  });

  it('the five-axis cycles say where E is measured and G163 asks for the decimal point', () => {
    for (const code of FIVE_AXIS) {
      expect(entry(code).description, code).toMatch(/from the start position to the hole bottom/);
      expect(entry(code).description, code).not.toMatch(/whichever/);
    }
    expect(param('G163', 'P')?.label).toMatch(/seconds.*decimal point/);
  });

  it('a dwell is read in milliseconds without a point and in seconds with one, never as a count', () => {
    expect(entry('G4')).toMatchObject({ dwell: { seconds: 'P' } });
    expect(param('G4', 'X')).toBeUndefined();
    for (const code of ['G4', 'G73', 'G76', 'G77', 'G82', 'G83', 'G88', 'G89', 'G162', 'G163', 'G169']) {
      expect(param(code, 'P')?.unit, code).toBe('dwell');
    }
  });

  it('every tapping cycle carries the flags, and nothing else that this file writes does', () => {
    const own = new Set(OWN.map((e) => e.code));
    const mine = DBS.haas.codes.filter((e) => own.has(e.code));
    expect(mine.filter((e) => e.tapping).map((e) => e.code).sort()).toEqual(TAPS);
    expect(mine.filter((e) => e.pitchFeed).map((e) => e.code).sort()).toEqual(TAPS);
  });

  it('G77 bores from below, G87 is retracted by hand', () => {
    expect(entry('G77').label).toMatch(/Back boring/);
    expect(entry('G87').label).toMatch(/manual retract/);
    expect(param('G87', 'Q')).toBeUndefined();
  });

  it('hole patterns, pockets, engraving and tapping at an angle hold for their block only', () => {
    for (const code of ['G12', 'G13', 'G47', 'G70', 'G71', 'G72', 'G150', 'G174', 'G184']) {
      expect(entry(code), code).toMatchObject({ group: 'cycle', sets: { cycle: 'start' } });
      expect(entry(code).modal, code).toBeUndefined();
      expect(entry(code).expand, code).toBeUndefined();
    }
  });

  it('every cycle word that is no axis says what it is, so a shift can judge the block', () => {
    const axes = new Set(['X', 'Y', 'Z', 'A', 'B']);
    for (const { code } of OWN) {
      const e = entry(code);
      if (e.sets?.cycle !== 'start') continue;
      for (const p of e.params ?? []) if (!axes.has(p.address)) expect(p.position, `${code} ${p.address}`).toBeDefined();
    }
  });
});

describe('codes whose words are not known', () => {
  it('have no words, no expansion and no template', () => {
    for (const code of ['G35', 'G36', 'G37', 'G136', 'G141', 'G143', 'G153']) {
      expect(entry(code).params, code).toBeUndefined();
      expect(entry(code).expand, code).toBeUndefined();
      expect(TEMPLATES.filter((t) => new RegExp(`\\b${code}\\b`).test(t.body)).map((t) => t.id), code).toEqual([]);
    }
  });
});

describe('the templates', () => {
  it('no template a Haas program sees writes M29, M7, a removed Fanuc code or K as a repeat count', () => {
    for (const t of TEMPLATES) {
      const text = render(t);
      expect(text, t.id).not.toMatch(/\bM0?29\b|\bM0?7\b|\bG(7|12|13|50|51|53|54|68)\.\d/);
      expect(JSON.stringify(t), t.id).not.toMatch(/M29|IS-B|G54\.1/);
    }
  });

  it('writes the Haas forms', () => {
    expect(render(template('tapping')).split('\n')).toEqual(['N110 S900', 'N120 G98 G84 X10. Y10. Z-16. R5. F900.', 'N130 G80']);
    expect(render(template('tapping'), { j: '2' })).toContain('R5. J2 F900.');
    expect(render(template('set-work-offset-extended'))).toBe('N110 G154 P21');
    expect(render(template('local-call'), { l: '3' })).toBe('N110 M97 P5000 L3');
    expect(render(template('subprogram-call'), { l: '3' })).toBe('N110 M98 P2010 L3');
    expect(render(template('smoothness'), { p: '', e: '' })).toBe('N110 G187');
    expect(render(template('engrave-text'))).toMatch(/^N110 G47 P0 .*\(PART 25\)$/);
    // With G99 the back boring bar would travel below the workpiece to the next hole.
    expect(template('back-boring').body).toContain('G98 G77');
  });

  it('every field that may stay empty to drill in place names setting 28', () => {
    const inPlace = TEMPLATES.flatMap((t) => (t.params ?? []).filter((p) => /empty to \w+ where the tool stands/.test(p.help ?? '')).map((p) => ({ id: t.id, help: p.help })));
    expect(inPlace.length).toBeGreaterThan(10);
    for (const { id, help } of inPlace) expect(help, id).toMatch(/setting 28/);
    for (const id of ['drill', 'peck-drill', 'chip-break-drill', 'boring']) expect(OWN_TEMPLATES.map((t) => t.id)).toContain(id);
    for (const id of ['hole-circle', 'hole-arc', 'hole-row']) expect(template(id).description, id).toMatch(/setting 28/);
  });

  it('claims nothing the sources do not say', () => {
    const text = (id: string) => `${template(id).label} ${template(id).description} ${template(id).body}`;
    expect(text('tilted-plane')).not.toMatch(/Fanuc|tilted/);
    expect(template('tilted-plane').label).toMatch(/[Ff]ive-axis drilling along the tool/);
    expect(text('look-ahead-limit')).not.toMatch(/macro|variable/i);
    expect(text('engrave-text')).not.toMatch(/pointed/);
    for (const id of ['tapping', 'tapping-left']) {
      // Setting 130, which J stands in for, goes up to 4.
      expect(template(id).params?.find((p) => p.id === 'j'), id).toMatchObject({ min: 1, max: 4 });
    }
    for (const id of ['circle-mill', 'circular-pocket']) expect(template(id).description, id).toMatch(/just above the surface before/);
  });

  it('a hole pattern stores the cycle with L0, drills, and ends with G80', () => {
    for (const [id, code] of [['hole-circle', 'G70'], ['hole-arc', 'G71'], ['hole-row', 'G72']]) {
      const lines = render(template(id)).split('\n');
      expect(lines[0], id).toMatch(/ G81 Z\S+ R\S+ F\S+ L0$/);
      expect(lines[1], id).toContain(` ${code} X`);
      expect(lines[2], id).toBe('N130 G80');
    }
  });

  it('a pocket cycle is followed by the lift, because the tool stays at the bottom', () => {
    for (const id of ['circle-mill', 'circular-pocket', 'free-pocket']) {
      expect(render(template(id)).split('\n')[1], id).toBe('N120 G0 Z5.');
    }
  });

  const DIR = fileURLToPath(new URL('../../../../tests/fixtures/templates/haas/', import.meta.url));

  it('has one golden for every template the file writes', () => {
    expect(readdirSync(DIR).sort()).toEqual(OWN_TEMPLATES.map((t) => `${t.id}.json`).sort());
  });

  it.each(OWN_TEMPLATES.map((t) => t.id))('%s renders to its golden', (id) => {
    const g = JSON.parse(readFileSync(join(DIR, `${id}.json`), 'utf8')) as { codes: string; template: string; values: Record<string, string>; expected: string };
    expect([g.codes, g.template]).toEqual(['haas', id]);
    expect(render(template(id), g.values)).toBe(g.expected);
  });
});

describe('5h-06: the settings behind the probing codes', () => {
  it('names the setting each code takes its values from', () => {
    for (const code of ['G31', 'G36', 'G136', 'M75']) expect(entry(code).description, code).toMatch(/settings 59 to 62/);
    expect(entry('G35').description).toMatch(/setting 63/);
    expect(entry('G143').description).toMatch(/setting 116.*setting 117/);
  });

  it('M78 and M79 name the probing moves they watch', () => {
    for (const code of ['M78', 'M79']) expect(entry(code).description, code).toMatch(/\(G31, G36 or G37\)/);
  });
});
