// The Fanuc-like text format of the Hurco WinMax milling control (step D7.3 of
// docs/planning/more-dialects.md), written ahead of its profile: the file is read directly and
// resolved against `fanuc.json`, because it is not registered in `index.ts` yet.
// Facts: docs/planning/syntax/syntax-hurco.md.
//
// What is held here decides what a command does with a Hurco program: a cylinder radius read as
// an angle, a retract read as "nothing moved", a tool direction read as an arc centre or a
// register number read as a corner radius would each change the wrong thing without a word.
//
// Some marks here make the commands refuse what they cannot work out yet (repeats of a cycle, a
// position beside a code that moves by itself). They stand in for a rule of the crate; take one
// out only together with that rule.

import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import fanucJson from '$lib/data/codes/fanuc.json';
import hurcoJson from '$lib/data/codes/hurco-isnc.json';
import fanucProfile from '$lib/data/profiles/fanuc-gcode.json';
import { axisWordsOf, frameOf, lookupCode } from '$lib/core/codes/lookup';
import { resolveCodeDbFiles, resolveCodeDbs } from '$lib/core/codes/resolve';
import { compileProfile } from '$lib/core/profiles/compile';
import { validateProfile } from '$lib/core/profiles/validate';
import { loadTemplates } from '$lib/core/templates/load';
import { renderTemplate } from '$lib/core/templates/engine';
import type { CodeEntry, CodeParam } from '$lib/core/codes/types';
import type { TemplateDef } from '$lib/core/templates/types';
import schema from '../../../../schemas/codes.schema.json';
import { testValidator } from '../../../../tests/unit/helpers/jsonSchema';

type RawEntry = { code: string; review?: string };
type RawTemplate = { id: string; review?: string; machineType?: string };

const ID = 'hurco-isnc';
const problems: string[] = [];
const FILES = { fanuc: fanucJson, [ID]: hurcoJson } as unknown as Parameters<typeof resolveCodeDbFiles>[0];
resolveCodeDbFiles(FILES, (dialect, p) => problems.push(`${dialect} ${p.path}: ${p.message}`));
const DBS = resolveCodeDbs(FILES, (dialect, p) => problems.push(`${dialect} ${p.path}: ${p.message}`));
const DB = DBS[ID];
const OWN = hurcoJson.codes as unknown as RawEntry[];
const OWN_TEMPLATES = hurcoJson.templates as unknown as RawTemplate[];
const TEMPLATES: TemplateDef[] = DB.templates ?? [];

const entry = (code: string): CodeEntry => {
  const found = lookupCode(DB, code);
  if (!found) throw new Error(`no ${code} in ${ID}`);
  return found;
};
const param = (code: string, address: string): CodeParam | undefined => entry(code).params?.find((p) => p.address === address);
const words = (code: string): string => (entry(code).params ?? []).map((p) => p.address).join(' ');
const codesWith = (test: (e: CodeEntry) => unknown): string[] => DB.codes.filter(test).map((e) => e.code).sort();

const checked = validateProfile(fanucProfile);
if (!checked.ok) throw new Error('the Fanuc profile does not validate');
/** The parent's profile stands in for the Hurco one, which does not exist yet. */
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
const list = (s: string): string[] => s.trim().split(/\s+/);

// The lists of the syntax note, §6 and §10.
const CYCLES = list('G73 G74 G76 G81 G82 G83 G84 G84.2 G84.3 G85 G86 G87 G88 G89');
const TAPS = list('G74 G84 G84.2 G84.3');
const ISNC_G = [
  ...list('G0 G1 G2 G3 G2.4 G3.4 G4 G5.1 G5.2 G5.3 G7.2 G7.3 G8.1 G8.2 G9 G10 G11 G15 G16 G17 G18 G19 G20 G21 G28 G29 G31'),
  ...list('G40 G41 G42 G41.2 G43 G44 G49 G43.4 G45 G46 G47 G48 G50 G51 G50.1 G51.1 G52 G53 G54 G55 G56 G57 G58 G59 G54.1'),
  ...list('G61 G64 G65 G66 G67 G68 G68.2 G68.3 G69 G80 G90 G91 G92 G93 G94 G94.1 G98 G99 G140 G165'),
  ...CYCLES,
];
const range = (a: number, b: number): string[] => Array.from({ length: b - a + 1 }, (_, i) => `M${a + i}`);
const ISNC_M = [
  ...list('M0 M1 M2 M3 M4 M5 M6 M7 M8 M9 M10 M12 M13 M19 M20 M21 M25 M26 M27 M29 M30 M31 M32 M33 M34 M35 M36'),
  ...range(38, 50), ...range(52, 65), ...list('M68 M69'), ...range(76, 81), ...list('M90 M91 M98 M99 M126 M127 M128 M129 M140'),
  ...range(142, 149), ...range(152, 159), 'M200',
];

describe('the Hurco ISNC file', () => {
  it('extends fanuc, passes the schema and resolves without a problem', () => {
    expect([hurcoJson.dialect, hurcoJson.extends]).toEqual([ID, 'fanuc']);
    const valid = testValidator().compile(schema as never);
    expect(valid(hurcoJson), JSON.stringify(valid.errors)).toBe(true);
    expect(problems).toEqual([]);
    expect(loadTemplates(hurcoJson.templates)).toHaveLength(OWN_TEMPLATES.length);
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

  it('holds exactly the 86 G codes and 88 M codes of the note', () => {
    expect([ISNC_G.length, ISNC_M.length]).toEqual([86, 88]);
    expect(codesWith((e) => /^G\d/.test(e.code))).toEqual([...ISNC_G].sort());
    expect(codesWith((e) => /^M\d/.test(e.code))).toEqual([...ISNC_M].sort());
  });

  it('removes what is not on this control, aliases included: an unlisted G code stops it with alarm 010 (W 47)', () => {
    const gone = (of: RegExp) => hurcoJson.remove.filter((c) => of.test(c));
    expect(gone(/^G\d/)).toHaveLength(42);
    expect(gone(/^M\d/)).toEqual(['M96', 'M97', 'M198']);
    // Words of the macro language that stand in no list of W 204 to 206 and 211.
    expect(gone(/^[A-Z]{2}/)).toEqual(list('THEN ATN RND POW ADP AX AXNUM POPEN PCLOS DPRNT BPRNT'));
    // The control takes the first letters of a keyword (W 204, 211): SQR is SQRT, the others are no first letters of anything.
    expect(entry('SQR').description).toMatch(/SQRT/);
    for (const code of [...hurcoJson.remove, 'G107', 'G112', 'G113']) expect(lookupCode(DB, code), code).toBeNull();
  });

  it('gives no meaning to the two codes no manual explains', () => {
    for (const code of ['M141', 'M28']) expect(lookupCode(DB, code), code).toBeNull();
    expect(JSON.stringify(hurcoJson)).not.toMatch(/M141/);
  });

  it('shows no text about a lathe, a removed code or a Fanuc number setting', () => {
    const removed = hurcoJson.remove.filter((c) => /^[GM]\d/.test(c)).map((c) => c.replace('.', '\\.'));
    const bad = new RegExp(`\\b(${removed.join('|')})(?![\\d.]\\d|\\d)|IS-B|[Ll]athe|[Tt]urret|parameter No`);
    for (const e of DB.codes) expect(`${e.label} ${e.description} ${JSON.stringify(e.params ?? [])}`, e.code).not.toMatch(bad);
    for (const [letter, a] of Object.entries(DB.addresses ?? {})) expect(`${a.label} ${a.description}`, letter).not.toMatch(bad);
    for (const t of TEMPLATES) expect(JSON.stringify(t), t.id).not.toMatch(bad);
  });
});

describe('moves', () => {
  it('exactly one code is a plain straight feed move, so Expand Drilling Cycles writes G1', () => {
    // The question `straight_codes` of the crate's cycles.rs asks.
    const straight = codesWith(
      (e) =>
        e.group === 'motion' && e.sets?.motion === 'feed' && !e.sets.path && !e.pitchFeed && !e.pitchFeedAmbiguous && !axisWordsOf(e) && !e.pole &&
        !(e.params ?? []).some((p) => !p.address.startsWith(',')),
    );
    expect(straight).toEqual(['G1']);
  });

  it('G0 to G3 beside a cycle code do not end the cycle (W 165)', () => {
    expect(codesWith((e) => e.keepsCycle)).toEqual(['G0', 'G1', 'G2', 'G3']);
    for (const code of ['G0', 'G1', 'G2', 'G3']) expect(entry(code).keepsCycle, code).toBe('start-block');
  });

  it('no chamfer or rounding word at the end of a move (W 59, 60)', () => {
    for (const code of ['G1', 'G2', 'G3']) expect(entry(code).params?.some((p) => p.address.startsWith(',')) ?? false, code).toBe(false);
  });

  it('an arc has no count, and says that R stays in force and gEdit does not carry it over (W 60-66)', () => {
    for (const code of ['G2', 'G3']) {
      expect(words(code), code).toBe('R');
      expect(param(code, 'R'), code).toMatchObject({ lengthAlong: 'plane' });
      expect(entry(code).params?.some((p) => p.unit === 'count'), code).toBe(false);
      expect(entry(code).description, code).toMatch(/only an end point is correct.*does not carry the radius or the centre over/);
    }
    // Only an arc may carry a count of runs, and none here has one.
    expect(codesWith((e) => e.params?.some((p) => p.arcCount))).toEqual([]);
  });

  it('says what gEdit does with a centre or radius that stays in force, and that A, B and C do not belong in an arc (W 61, 64, 65)', () => {
    for (const code of ['G2', 'G3']) {
      expect(entry(code).description, code).toMatch(/an R from an earlier block: that R is not multiplied/);
      expect(entry(code).description, code).toMatch(/only some of I, J and K.*write all of them/);
      expect(entry(code).description, code).toMatch(/A, B and C may not stand in an arc block/);
    }
  });

  it('G29 goes to a position of the program, so it is moved with it; G28 goes to the machine (W 84-85)', () => {
    expect(entry('G29').axisWords).toBeUndefined();
    expect(entry('G29').sets).toEqual({ motion: 'rapid' });
    expect(entry('G29').description).toMatch(/do not change the work offset between the two/);
    expect(entry('G28')).toMatchObject({ axisWords: 'machine', sets: { motion: 'rapid' } });
    expect(entry('G28').description).toMatch(/Always name the axes/);
  });

  it('the arc in space is refused, and so is every move in it: both blocks hold a point on the arc (W 66)', () => {
    for (const code of ['G2.4', 'G3.4']) {
      expect(entry(code), code).toMatchObject({ group: 'motion', modal: true, frame: 'open', frameUnread: true });
      for (const a of ['X', 'Y', 'Z']) expect(param(code, a)?.position, `${code} ${a}`).toBe('other');
    }
    // The next move of the group ends it.
    for (const code of ['G0', 'G1', 'G2', 'G3']) expect(frameOf(entry(code)), code).toBe('close');
  });

  it('G4 reads P and X as a time, never as a count or a position (W 67)', () => {
    expect(entry('G4').axisWords).toBe('data');
    for (const a of ['P', 'X']) expect(param('G4', a), a).toMatchObject({ unit: 'dwell' });
    // Without `dwell`, the time estimate reads both words by their class, so P500 is half a second.
    expect(entry('G4').dwell).toBeUndefined();
  });

  it('a probe move leaves the position unknown and has its own words (W 86-88)', () => {
    expect(codesWith((e) => e.mayStopShort)).toEqual(['G31']);
    expect(words('G31')).toBe('X Y Z F');
    expect(entry('G31').modal).toBeUndefined();
    expect(param('G31', 'F')?.unit).toBe('feed');
    expect(entry('G31').description).toMatch(/G43 in a G18 or G19 block, with G45 to G48.*only at the radius compensation/);
  });

  it('G45 to G48 do not end where the block says, so no word may be changed (W 101)', () => {
    for (const code of ['G45', 'G46', 'G47', 'G48']) {
      expect(entry(code).modal, code).toBeUndefined();
      expect(words(code), code).toBe('X Y Z A B C D');
      for (const p of entry(code).params ?? []) expect(p.position, `${code} ${p.address}`).toBe('other');
      expect(param(code, 'D')?.unit, code).toBe('count');
    }
  });
});

describe('codes that move although they look like a switch', () => {
  const OWN_MOVES = ['M140', 'M25', 'M56', 'M57', 'M58'];

  it('M140, M25 and the pallet changes leave no position known (W 179, 182, 190)', () => {
    for (const code of OWN_MOVES) {
      expect(entry(code).wordsAreData, code).toBe(true);
      expect(entry(code).description, code).toMatch(/no position counts as known after it/);
    }
    for (const code of ['M140', 'M56', 'M57', 'M58']) expect(entry(code).description, code).toMatch(/without positions; the manual shows none/);
    expect(param('M140', 'L')).toMatchObject({ unit: 'length' });
    expect(param('M140', 'L')?.position).toBeUndefined();
  });

  it('a position in their block is refused, the code alone is not', () => {
    // `wordsAreData` leaves an axis word as it is, so a shift would move everything but that word.
    // The frame opens only when an axis word stands in the block; the value is one no program writes.
    for (const code of OWN_MOVES) {
      expect(entry(code), code).toMatchObject({ frame: 'open', frameUnread: true, frameZeroWords: ['X', 'Y', 'Z', 'A', 'B', 'C'], frameIdentity: '999999' });
      expect(entry(code).description, code).toMatch(/If an axis word stands in it, gEdit does not move/);
    }
    // As a call, M25 refused every whole program it stands in.
    expect(codesWith((e) => e.call)).toEqual(['G165', 'G65']);
  });

  it('G8.1 opens a frame and G8.2 is a motion block that only an upright tool ends (W 70-74)', () => {
    expect(entry('G8.1')).toMatchObject({ group: 'repositioning', frame: 'open', frameUnread: true });
    expect(entry('G8.2')).toMatchObject({ group: 'repositioning', frame: 'open', positionsRotary: true, frameZeroWords: ['I', 'J', 'A', 'B', 'C'] });
    expect(entry('G8.2').description).toMatch(/takes a G8\.2 without any words.*write I0 J0 K1/);
    for (const p of entry('G8.2').params ?? []) expect(p.position, p.address).toBe('other');
    for (const a of ['I', 'J', 'K']) expect(param('G8.2', a), a).toMatchObject({ unit: 'count', decimals: true });
    expect(param('G8.2', 'L')?.unit).toBe('length');
  });
});

describe('coordinates', () => {
  it('the mirror ends axis by axis (W 107)', () => {
    expect(entry('G51.1')).toMatchObject({ group: 'mirror', frame: 'open', frameByAxis: true, axisWords: 'data' });
    expect(entry('G50.1')).toMatchObject({ group: 'mirror', frame: 'close', axisWords: 'data' });
    expect(entry('G50.1').description).toMatch(/not named stays mirrored/);
    expect(entry('G51.1').description).toMatch(/G50 mode.*Check Program reports G68 only/);
    expect(codesWith((e) => e.group === 'mirror' && frameOf(e) === 'open' && !e.frameByAxis)).toEqual([]);
  });

  it('the wrap on a cylinder: C, A and B are radii, H an angle, the directions plain numbers (W 69-70)', () => {
    expect(entry('G7.2')).toMatchObject({ frame: 'open', axisWords: 'data' });
    expect(entry('G7.3')).toMatchObject({ group: entry('G7.2').group, frame: 'close' });
    for (const a of ['A', 'B', 'C', 'R', 'P', 'L', 'Q']) expect(param('G7.2', a)?.unit, a).toBe('length');
    for (const a of ['I', 'J', 'K', 'U', 'V', 'W']) expect(param('G7.2', a), a).toMatchObject({ unit: 'count', decimals: true });
    expect(param('G7.2', 'H')?.unit).toBe('angle');
    expect(param('G7.2', 'D')?.unit).toBe('count');
  });

  it('the angle of G68 is no angle "as written": R45 is 0.045 degrees by the text and 45 by a sample (W 118-119)', () => {
    expect(words('G68')).toBe('X Y Z R');
    // Without any unit the address R would read as a length.
    expect(param('G68', 'R')).toMatchObject({ unit: 'count', decimals: true });
    expect(entry('G68').description).toMatch(/decimal point/);
  });

  it('G51 writes factors as numbers, so no unit is put on them (W 105)', () => {
    for (const a of ['P', 'I', 'J', 'K']) expect(param('G51', a), a).toMatchObject({ unit: 'count', decimals: true });
    expect(entry('G51').description).toMatch(/two forms/);
    expect(entry('G50')).toMatchObject({ group: 'scaling', frame: 'close' });
    expect(codesWith((e) => e.sets?.speedLimit)).toEqual([]);
    expect(entry('G51').alone).toBe(true);
  });

  it('G68.2 takes angles and directions, never the Euler angles or the P and Q of the Fanuc entry (W 120, PP 5)', () => {
    expect(words('G68.2')).toBe('X Y Z A B C I J K U V W');
    expect(words('G68.3')).toBe('X Y Z A B C');
    for (const code of ['G68.2', 'G68.3']) {
      expect(entry(code), code).toMatchObject({ group: 'frame', frame: 'open', axisWords: 'data' });
      for (const a of ['A', 'B', 'C']) expect(param(code, a)?.unit, `${code} ${a}`).toBe('angle');
    }
    for (const a of ['I', 'J', 'K', 'U', 'V', 'W']) expect(param('G68.2', a), a).toMatchObject({ unit: 'count', decimals: true });
    expect(entry('G69')).toMatchObject({ group: 'frame', frame: 'close' });
  });

  it('no mode in force takes I, J and K away from an arc, M128 neither: its centre is multiplied with it (W 185)', () => {
    // A modal code outside the moves and cycles that declares I, J or K has them read in later blocks.
    expect(codesWith((e) => e.modal && e.group !== 'motion' && e.group !== 'cycle' && e.params?.some((p) => 'IJK'.includes(p.address)))).toEqual([]);
    expect(entry('M128').params).toBeUndefined();
    expect(entry('M128').description).toMatch(/choose X, Y and Z together, or the tool direction changes/);
  });

  it('a tool direction turns the rotary axes and they stay turned, so they count as not known (W 120, 185-186)', () => {
    expect(codesWith((e) => e.positionsRotary)).toEqual(['G68.2', 'G68.3', 'G8.2', 'M128']);
    for (const code of ['G68.2', 'G68.3', 'M128']) expect(entry(code).description, code).toMatch(/until the program has written the rotary axes it uses again, for example G0 B0 C0/);
  });

  it('G17, G18 and G19 beside G43 say that gEdit takes them for a change of the plane (W 98)', () => {
    for (const code of ['G17', 'G18', 'G19']) expect(entry(code).description, code).toMatch(/length offset.*leaves the plane as it is\. gEdit does not know that yet.*in two blocks/);
  });

  it('G52, G53, G54.1 and G92 follow this control', () => {
    expect(entry('G52')).toMatchObject({ shift: true, shiftZeroIsNone: true, axisWords: 'data' });
    expect(entry('G52').description).toMatch(/any work offset code.*G53/);
    expect(entry('G53')).toMatchObject({ axisWords: 'machine' });
    expect(entry('G53').modal).toBeUndefined();
    expect(entry('G53').conflicts).toEqual(['tcp', 'code:G68.2']);
    expect(entry('G53').description).toMatch(/G68\.3 nowhere here.*Check Program does not report it/);
    expect(entry('G68.2').description).toMatch(/only the form with the two directions/);
    expect(param('G54.1', 'P')).toMatchObject({ required: true, min: 1, max: 93, unit: 'count' });
    expect(entry('G54').params).toBeUndefined();
    expect(entry('G92')).toMatchObject({ shift: true, axisWords: 'data' });
    expect(entry('G92').pitchFeedAmbiguous).toBeUndefined();
  });

  it('G10 writes values: T is a register and no tool, H, D and R are lengths (W 76-78)', () => {
    expect(entry('G10')).toMatchObject({ wordsAreData: true, shift: true });
    expect(param('G10', 'L')?.toolOffsetValues).toEqual(['3']);
    for (const a of ['H', 'D', 'R']) expect(param('G10', a)?.unit, a).toBe('length');
    for (const a of ['T', 'P']) expect(param('G10', a)?.unit, a).toBe('count');
  });
});

describe('tool compensation and tool tip control', () => {
  it('M128 is the switch of the tool tip control; G43.4 has Q, no H, and switches nothing on (W 100, 185)', () => {
    expect(codesWith((e) => e.sets?.tcp === 'on')).toEqual(['M128']);
    expect(codesWith((e) => e.sets?.tcp === 'off')).toEqual(['M129']);
    expect(entry('M129').group).toBe(entry('M128').group);
    expect(words('G43.4')).toBe('Q');
    expect(param('G43.4', 'Q')).toMatchObject({ min: 0, max: 1, unit: 'count' });
    expect(entry('G43.4').sets).toBeUndefined();
    expect(entry('G43.4').description).toMatch(/near the centre line of the C axis/);
  });

  it('D and R of G41.2 are register numbers, no lengths (W 187-189)', () => {
    for (const a of ['D', 'R']) {
      expect(param('G41.2', a)?.unit, a).toBe('count');
      expect(param('G41.2', a)?.decimals, a).toBeUndefined();
    }
    expect(entry('G41.2').conflicts).toEqual(['!tcp']);
  });

  it('a length offset without H is right, a radius offset without D is not (W 92, 98)', () => {
    for (const code of ['G43', 'G44']) expect(param(code, 'H')?.required, code).toBeUndefined();
    for (const code of ['G41', 'G42']) expect(param(code, 'D'), code).toMatchObject({ required: true, unit: 'count', max: 200 });
  });

  it('cycles and G93 may stand under M128, so neither warns (W 185)', () => {
    for (const code of [...CYCLES, 'G93']) expect(entry(code).conflicts ?? [], code).not.toContain('tcp');
    expect(entry('G94.1').conflicts).toEqual(['tcp', 'code:G68.2', 'code:G68.3']);
  });
});

describe('the cycles', () => {
  it('a repeat is refused, in the cycle block and up to G80: the control steps on, gEdit does not (W 123, 163)', () => {
    for (const code of CYCLES) {
      expect(entry(code), code).toMatchObject({ group: 'cycle', modal: true });
      expect(entry(code).sets?.cycle, code).toBe('start');
      // K or L other than 1 opens the frame, and a cycle without them opens none.
      expect(entry(code), code).toMatchObject({ frame: 'open', frameUnread: true, frameZeroWords: ['K', 'L'], frameIdentity: '1' });
      for (const a of ['K', 'L']) {
        expect(param(code, a), `${code} ${a}`).toMatchObject({ unit: 'count', min: 0, max: 6 });
        // Without `position` a K or L in a line below the cycle code is refused too, also L0;
        // `mode` lets a 0 pass and `none` every value.
        expect(param(code, a)?.position, `${code} ${a}`).toBeUndefined();
      }
      // The crate counts the steps of one word only, in G91. L without a role is never written out.
      expect(param(code, 'K')?.expandRole, code).toBe('repeat');
      expect(param(code, 'L')?.expandRole, code).toBeUndefined();
      expect(entry(code).description, code).toMatch(/does not move, turn or mirror a block with K or L.*follows K in G91 only.*does not count L at all/);
    }
    expect(entry('G80')).toMatchObject({ group: 'cycle', frame: 'close' });
    expect(codesWith((e) => e.sets?.cycle === 'start')).toEqual([...CYCLES].sort());
  });

  it('every other word says what it is, so a shift can judge the block', () => {
    for (const code of CYCLES) {
      expect(param(code, 'R'), code).toMatchObject({ required: true, position: 'tool-axis' });
      for (const p of entry(code).params ?? []) if (!'XYZKL'.includes(p.address)) expect(p.position, `${code} ${p.address}`).toBeDefined();
      if (param(code, 'P')) expect(param(code, 'P')?.unit, code).toBe('dwell');
      if (param(code, 'Q')) expect(param(code, 'Q')?.unit, code).toBe('length');
      expect(param(code, 'F')?.unit, code).toBe('feed');
      for (const a of ['I', 'J']) if (param(code, a)) expect(param(code, a), `${code} ${a}`).toMatchObject({ unit: 'length', position: 'none', inPlane: 'side' });
    }
    expect(CYCLES.filter((c) => param(c, 'I'))).toEqual(['G76', 'G87', 'G88']);
    expect(CYCLES.filter((c) => param(c, 'Q'))).toEqual(list('G73 G74 G76 G83 G84 G84.2 G84.3 G87'));
  });

  it('only the cycles whose steps are certain are written out as single moves', () => {
    expect(codesWith((e) => e.expand)).toEqual(['G73', 'G81', 'G83']);
    for (const code of ['G73', 'G81', 'G83']) {
      const roles = (entry(code).params ?? []).filter((p) => p.address !== 'L').map((p) => p.expandRole);
      expect(roles, code).not.toContain(undefined);
    }
  });

  it('the tapping cycles start the spindle and carry the flags, and nothing else but M29 does (W 165)', () => {
    for (const code of TAPS) expect(entry(code), code).toMatchObject({ tapping: true, pitchFeed: true, sets: { cycle: 'start', spindle: 'on' } });
    expect(codesWith((e) => e.pitchFeed)).toEqual([...TAPS].sort());
    expect(codesWith((e) => e.tapping)).toEqual([...TAPS, 'M29'].sort());
    expect(codesWith((e) => e.pitchFeedAmbiguous)).toEqual([]);
    expect(entry('M29').params).toBeUndefined();
    for (const code of TAPS) expect(entry(code).description, code).toMatch(/Write F in the cycle block/);
  });

  it('names what the manual leaves open or forbids', () => {
    // `verify` hides an entry from the hover, so only the two codes whose manuals contradict each
    // other have it; the others say in their text what is open.
    expect(codesWith((e) => e.verify)).toEqual(['G89', 'M25']);
    expect(entry('G69').description).toMatch(/one G69 ends all planes.*or only the last/);
    expect(entry('G43.4').description).toMatch(/does not say how it is switched off/);
    expect(entry('G89').description).toMatch(/at the feed and in another at rapid/);
    expect(entry('G87').description).toMatch(/R lies below Z.*G98 and G99 may not stand with it/);
    for (const code of ['G98', 'G99']) expect(entry(code).description, code).toMatch(/Not with G87/);
  });
});

describe('calls and switches', () => {
  it('M98 packs the count into P; G65 and G66 count with L, at most 999 (W 183, 217)', () => {
    expect(words('M98')).toBe('P');
    expect(param('M98', 'P')?.programNumber).toBe('packed');
    for (const code of ['G65', 'G66']) {
      expect(param(code, 'P'), code).toMatchObject({ programNumber: 'plain', required: true });
      expect(param(code, 'L'), code).toMatchObject({ unit: 'count', min: 1, max: 999 });
      expect(entry(code).wordsAreData, code).toBe(true);
    }
    expect(entry('G65').description).toMatch(/H80 to H86 jump.*does not tell the two apart/);
    expect(param('M99', 'P')?.programNumber).toBeUndefined();
  });

  it('the calls after every move are marked as in the Fanuc entry, so positions behind G66 are not moved', () => {
    const parent = lookupCode(DBS.fanuc, 'G66')!;
    expect(entry('G66')).toMatchObject({ group: parent.group, modal: true, wordsAreData: true });
    expect(entry('G66').sets).toEqual(parent.sets);
    expect(entry('G67').group).toBe('macro');
  });

  it('G165 is a built-in program: its P names a step and no program of the shop (W 41)', () => {
    expect(entry('G165')).toMatchObject({ call: true, wordsAreData: true, shift: true });
    expect(param('G165', 'P')).toMatchObject({ unit: 'count', min: 1000, max: 6000 });
    expect(param('G165', 'P')?.programNumber).toBeUndefined();
  });

  it('S of M19 is an angle that Scale Spindle Speed leaves alone (W 178)', () => {
    expect(entry('M19')).toMatchObject({ ownWords: ['S'], sets: { spindle: 'off' } });
    expect(param('M19', 'S')).toMatchObject({ unit: 'angle', min: 0, max: 359 });
    expect(codesWith((e) => e.ownWords)).toEqual(['M19']);
    // Also in front of M19: a position from M19 on, a speed again from M3, M4 or M6 on.
    expect(entry('M19').sets?.spindleWord).toBe('angle');
    expect(codesWith((e) => e.sets?.spindleWord === 'speed')).toEqual(['M3', 'M4', 'M6']);
  });

  it('the short forms of the jump and of the loop end do what the long ones do (W 204, 211)', () => {
    for (const code of ['GO', 'GOT']) expect(entry(code).flow, code).toBe(entry('GOTO').flow);
    expect(entry('EN').flow).toBe(entry('END').flow);
    expect(entry('GOTO').description).toMatch(/does not follow a jump with a minus sign/);
  });

  it('M0 and M1 do not count as "spindle stopped", because cycle start turns it on again (W 174-175)', () => {
    for (const code of ['M0', 'M1']) expect(entry(code).sets, code).toBeUndefined();
    expect(entry('M5')).toMatchObject({ sets: { spindle: 'off' } });
  });

  it('a one-shot code with words of its own names them', () => {
    for (const code of list('G4 G10 G28 G29 G31 G45 G46 G47 G48 G65 G165 M19 M98 M99 M140 M200')) expect(entry(code).params?.length ?? 0, code).toBeGreaterThan(0);
  });
});

describe('the templates', () => {
  it('no template writes a code this control does not have, or M29 with an S behind it', () => {
    for (const t of TEMPLATES) {
      const text = render(t).replace(/\([^)]*\)/g, '');
      for (const [code] of text.matchAll(/\b[GM]\d+(?:\.\d+)?/g)) expect(lookupCode(DB, code), `${t.id} ${code}`).not.toBeNull();
      expect(text, t.id).not.toMatch(/M29\s*S/);
    }
  });

  it('writes the Hurco forms', () => {
    expect(render(template('tool-change'))).not.toMatch(/G43|H\d/);
    expect(render(template('tool-change-length-offset'))).toContain('G43 Z25. H1');
    expect(render(template('tapping')).split('\n')).toEqual(['N110 S1000', 'N120 M29', 'N130 G98 G84 X10. Y10. Z-15. R5. F1000.', 'N140 G80']);
    expect(render(template('tapping-floating'))).not.toContain('M29');
    expect(render(template('back-boring'))).not.toMatch(/G9[89]/);
    expect(render(template('subprogram-call'), { count: '6', prog: '50' })).toBe('N110 M98 P60050');
    expect(render(template('mirror'))).toMatch(/G51\.1 X0\.\n[^]*G50\.1 X0$/);
    expect(render(template('program-end')).split('\n').slice(-2)).toEqual(['N160 M2', 'E']);
  });

  it('writes a decimal point where a whole number would be read as thousandths (W 36, 67, 106, 118)', () => {
    expect(render(template('rotation'), { r: '45' })).toContain('R45.');
    expect(render(template('scaling'), { p: '2' })).toContain('P2.');
    for (const id of ['drill-dwell', 'fine-boring', 'boring-dwell', 'back-boring', 'tapping-floating']) expect(render(template(id), { p: '2' }), id).toMatch(/P2\./);
  });

  it('claims nothing the manual leaves open', () => {
    expect(template('five-axis').description).toMatch(/does not say how G43\.4 is switched off/);
    expect(template('boring-dwell').description).toMatch(/at the feed and in another at rapid/);
    expect(template('five-axis').description).toMatch(/near the centre line of the C axis/);
  });

  const DIR = fileURLToPath(new URL('../../../../tests/fixtures/templates/hurco-isnc/', import.meta.url));

  it('has one golden for every template the file writes', () => {
    expect(readdirSync(DIR).sort()).toEqual(OWN_TEMPLATES.map((t) => `${t.id}.json`).sort());
  });

  it.each(OWN_TEMPLATES.map((t) => t.id))('%s renders to its golden', (id) => {
    const g = JSON.parse(readFileSync(join(DIR, `${id}.json`), 'utf8')) as { codes: string; template: string; values: Record<string, string>; expected: string };
    expect([g.codes, g.template]).toEqual([ID, id]);
    expect(render(template(id), g.values)).toBe(g.expected);
  });
});
