// The Mazak machining centre in EIA/ISO mode (step D7.2 of docs/planning/more-dialects.md),
// written ahead of its profile: the file is read directly and resolved against `fanuc.json`,
// because it is not registered in `index.ts` yet. Facts: docs/planning/syntax/syntax-mazak.md.
//
// What is held here decides what a command or a hover does with a Mazak program: a K distance
// read as a repeat count, a program number read as "repeat and number", a pitch that Scale Feed
// may change, an M29 the control does not know.

import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import fanucJson from '$lib/data/codes/fanuc.json';
import fanucLatheJson from '$lib/data/codes/fanuc-lathe.json';
import mazakJson from '$lib/data/codes/mazak.json';
import mazakTJson from '$lib/data/codes/mazak-t.json';
import fanucProfile from '$lib/data/profiles/fanuc-gcode.json';
import { axisWordsOf, frameOf, lookupCode, normalizeCode } from '$lib/core/codes/lookup';
import { resolveCodeDbFiles, resolveCodeDbs } from '$lib/core/codes/resolve';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import { compileProfile } from '$lib/core/profiles/compile';
import { validateProfile } from '$lib/core/profiles/validate';
import { renderTemplate } from '$lib/core/templates/engine';
import { loadTemplates } from '$lib/core/templates/load';
import type { CodeEntry, CodeParam } from '$lib/core/codes/types';
import type { TemplateDef } from '$lib/core/templates/types';

type RawEntry = { code: string; review?: string; expand?: unknown };
type RawTemplate = { id: string; review?: string; machineType?: string; body: string };

const problems: string[] = [];
const FILES = { fanuc: fanucJson, mazak: mazakJson, 'fanuc-lathe': fanucLatheJson, 'mazak-t': mazakTJson } as unknown as Parameters<typeof resolveCodeDbFiles>[0];
const note = (dialect: string, p: { path: string; message: string }) => problems.push(`${dialect} ${p.path}: ${p.message}`);
resolveCodeDbFiles(FILES, note);
const DBS = resolveCodeDbs(FILES, note);
const OWN = mazakJson.codes as unknown as RawEntry[];
const OWN_TEMPLATES = mazakJson.templates as unknown as RawTemplate[];
const TEMPLATES: TemplateDef[] = DBS.mazak.templates ?? [];

const entry = (code: string): CodeEntry => {
  const found = lookupCode(DBS.mazak, code);
  if (!found) throw new Error(`no ${code} in mazak`);
  return found;
};
const param = (code: string, address: string): CodeParam | undefined => entry(code).params?.find((p) => p.address === address);
const addresses = (code: string): string[] => (entry(code).params ?? []).map((p) => p.address);

/** The cycles of the hole group (note §7.2), all written by this file. */
const CYCLES = [
  'G71.1', 'G72.1', 'G73', 'G74', 'G75', 'G76', 'G77', 'G78', 'G79', 'G81', 'G82', 'G82.2', 'G83',
  'G84', 'G84.2', 'G84.3', 'G85', 'G86', 'G87', 'G88', 'G89',
];
const TAPPING = ['G74', 'G84', 'G84.2', 'G84.3'];
/** The turning cycles of G code series M: the number of series T plus 200 (Matrix p. 34-37). */
const TURNING = [
  'G270', 'G271', 'G272', 'G273', 'G274', 'G275', 'G276', 'G283', 'G284', 'G284.2', 'G285', 'G287',
  'G288', 'G288.2', 'G289', 'G290', 'G292', 'G294',
];
const PATTERNS = ['G34.1', 'G35', 'G36', 'G37.1'];

describe('the Mazak code file', () => {
  it('resolves against the Fanuc mill and loads without a problem', () => {
    expect(problems).toEqual([]);
    expect(mazakJson.dialect).toBe('mazak');
    expect(mazakJson.extends).toBe('fanuc');
  });

  it('writes every code once, in its normal form, and marks everything "review pending"', () => {
    const codes = OWN.map((e) => e.code);
    expect(new Set(codes).size).toBe(codes.length);
    for (const e of OWN) {
      expect(normalizeCode(e.code), e.code).toBe(e.code);
      expect(e.review, e.code).toBe('pending');
    }
    for (const t of OWN_TEMPLATES) {
      expect(t.review, t.id).toBe('pending');
      expect(t.machineType, t.id).toBe('mill');
    }
  });

  // Two manuals say that a G code outside their list stops with an alarm (Matrix 2 p. 40,
  // SmoothG p. 42); there is no such sentence about M codes, so M29 and M198 stay.
  it('removes the 15 Fanuc G codes that neither G list holds, the 11 of 5h-06 without a page, and nothing else', () => {
    const gone = ['G4.1', 'G5.1', 'G5.4', 'G8', 'G25', 'G26', 'G28.2', 'G30.2', 'G41.3', 'G41.6', 'G42.6', 'G53.2', 'G53.6', 'G69.1', 'G92.1'];
    // In neither list. G2.2 and G3.2 have pages of their own (SmoothG), so the file writes them.
    const without = ['G2.3', 'G3.3', 'G2.4', 'G3.4', 'G72.2', 'G80.4', 'G80.5', 'G81.4', 'G81.5', 'G160', 'G161'];
    expect((mazakJson as { remove?: string[] }).remove).toEqual([...gone, ...without]);
    for (const code of without) expect([lookupCode(DBS.fanuc, code) === null, lookupCode(DBS.mazak, code)], code).toEqual([false, null]);
    for (const code of gone) {
      expect(lookupCode(DBS.fanuc, code), code).not.toBeNull();
      expect(lookupCode(DBS.mazak, code), code).toBeNull();
      const named = new RegExp(`${code.replace('.', '\\.')}(?![\\d.])`);
      expect(DBS.mazak.codes.filter((e) => named.test(e.description ?? '')).map((e) => e.code), code).toEqual([]);
    }
    for (const code of ['M29', 'M198']) expect(lookupCode(DBS.mazak, code), code).not.toBeNull();
  });

  it('knows the codes only this control writes', () => {
    for (const code of [
      'G2.1', 'G3.1', 'G2.2', 'G3.2', 'G6.1', 'G7', 'G27', 'G31.1', 'G34.1', 'G35', 'G36', 'G37', 'G37.1', 'G54.2', 'G60', 'G61.1', 'G61.2',
      'G71.1', 'G72.1', 'G77', 'G81.1', 'G92.5', 'G130', 'M173', 'M544', 'M821', 'M830', 'M998', 'M999',
    ]) {
      expect(entry(code).description?.length ?? 0, code).toBeGreaterThan(0);
    }
  });
});

describe('what differs from the Fanuc entry', () => {
  it('G5 is the mode of P2 and P0, not of P10000', () => {
    expect(param('G5', 'P')).toMatchObject({ min: 0, max: 2, required: true });
    expect(entry('G5').alone).toBe(true);
    expect(entry('G5').description).not.toMatch(/10000/);
  });

  it('G16 works only inside polar coordinate interpolation, and G112 and G113 are other functions', () => {
    expect(entry('G16').conflicts).toEqual(['!frame:polar']);
    expect(lookupCode(DBS.fanuc, 'G112')?.code).toBe('G12.1');
    expect(lookupCode(DBS.mazak, 'G112')).toBeNull();
    expect(lookupCode(DBS.mazak, 'G113')).toBeNull();
    expect([frameOf(entry('G12.1')), frameOf(entry('G13.1'))]).toEqual(['open', 'close']);
  });

  it('M98: every digit of P is the program number, L alone repeats, H is the start block', () => {
    expect(param('M98', 'P')?.programNumber).toBe('plain');
    expect(param('M98', 'P')?.max).toBe(99999999);
    expect(param('M98', 'P')?.required).toBeUndefined();
    expect(addresses('M98')).toEqual(['P', 'H', 'L', 'I', 'J', 'K']);
    // No entry reads a packed number, inherited ones included.
    const packed = DBS.mazak.codes.flatMap((e) => (e.params ?? []).filter((p) => p.programNumber === 'packed').map((p) => `${e.code} ${p.address}`));
    expect(packed).toEqual([]);
  });

  it('G72.1 is a cycle here, not the copy call of the Fanuc profile, and G72.2 does not exist', () => {
    expect(entry('G72.1').sets?.cycle).toBe('start');
    expect(lookupCode(DBS.mazak, 'G72.2')).toBeNull();
  });

  it('G61.1 says that R means two things, and picks neither', () => {
    expect(entry('G61.1').group).toBe(entry('G64').group);
    expect(entry('G61.1').description).toMatch(/Matrix 2/);
    expect(entry('G61.1').description).toMatch(/SmoothG/);
  });

  it('a length offset without H is no fault: the length can come from the tool data', () => {
    for (const code of ['G43', 'G43.1']) expect(param(code, 'H')?.required, code).toBeUndefined();
    expect(entry('G43').description).toMatch(/without G43 is correct/);
  });

  // On a Fanuc P counts the least time increments of the machine; here it is always milliseconds,
  // also on a machine with a step of 0.0001 mm. So P reads like X, and there is no `increments` form.
  it('the dwell of G4 is thousandths of a second, whatever the step of the machine', () => {
    expect(param('G4', 'P')?.label).toMatch(/thousandths of a second/);
    expect([param('G4', 'P')?.unit, param('G4', 'X')?.unit]).toEqual(['dwell', 'dwell']);
    // Under G95 both count turns of the spindle (Matrix, H740PB0031E, p. 129-131).
    expect(entry('G4').dwell).toEqual({ seconds: ['X'], increments: 'P', turnsUnderFeedPerRev: true });
  });

  it('G10 without L1: only L10 to L13 write a tool offset', () => {
    expect(param('G10', 'L')?.toolOffsetValues).toEqual(['10', '11', '12', '13']);
  });

  it('G92 without its F is no threading pass', () => {
    expect(entry('G92').pitchFeedAmbiguous).toBeUndefined();
    expect(addresses('G92')).toEqual(['S', 'Q', 'R']);
  });

  it('the T of a tool change is described as this tool, then the next one', () => {
    expect(DBS.mazak.addresses.T.description).toMatch(/first is the tool that goes into the spindle, the second the next one/);
    expect(DBS.mazak.addresses.K.description).toMatch(/not a number of repeats/);
  });
});

describe('the drilling cycles', () => {
  it('are all written by this file, so none keeps the K repeats or the expansion of the Fanuc entry', () => {
    const inForce = DBS.mazak.codes.filter((e) => e.group === 'cycle' && e.sets?.cycle === 'start').map((e) => e.code);
    expect([...inForce].sort()).toEqual([...CYCLES, ...TURNING].sort());
    for (const code of CYCLES) expect(OWN.some((e) => e.code === code), code).toBe(true);
  });

  it('repeat with L; K is a distance wherever it stands', () => {
    for (const code of CYCLES) {
      expect(param(code, 'L'), code).toMatchObject({ unit: 'count', min: 0 });
      const k = param(code, 'K');
      if (k) expect(k, code).toMatchObject({ unit: 'length', position: 'none' });
      expect((entry(code).params ?? []).filter((p) => /^Repeat/.test(p.label)).map((p) => p.address), code).toEqual(['L']);
    }
    for (const code of ['G76', 'G81', 'G85', 'G86', 'G87', 'G88', 'G89']) expect(addresses(code), code).not.toContain('K');
  });

  // A cycle block without a position only stores its data here, and the format has no way to say
  // that: an expansion would drill a hole where the tool stands. So no cycle has one, and Expand
  // says that it has no description of the cycle. The repeat count needs no expansion.
  it('count their repeats L, tapping cycles too, and are never written out (runs: rotate after "G91 X10. Y5. L5" goes on from the fifth hole; expand_cycles refuses with no-schema)', () => {
    for (const code of CYCLES) {
      expect(param(code, 'L'), code).toMatchObject({ expandRole: 'repeat', position: 'none' });
      expect((entry(code).params ?? []).filter((p) => p.expandRole !== undefined).map((p) => p.address), code).toEqual(['L']);
      expect(entry(code).expand, code).toBeUndefined();
      expect(entry(code).description, code).not.toMatch(/does not move, turn or mirror|does not count them/);
    }
  });

  it('give every word a role: R moves with the tool axis, the others do not move', () => {
    for (const code of CYCLES) {
      for (const p of entry(code).params ?? []) {
        expect(p.position, `${code} ${p.address}`).toBe(p.address === 'R' ? 'tool-axis' : ['X', 'Y', 'Z'].includes(p.address) ? undefined : 'none');
        if (p.address === 'R') expect(p.unit, code).toBeUndefined();
      }
    }
  });

  it('mark the tapping cycles and only them, so no command scales a pitch', () => {
    for (const code of CYCLES) {
      expect([entry(code).tapping === true, entry(code).pitchFeed === true], code).toEqual([TAPPING.includes(code), TAPPING.includes(code)]);
    }
    for (const code of ['G74', 'G84']) expect(param(code, 'H')?.label).toMatch(/^0 floating holder/);
  });

  // `other` on every word is what makes shifts and rotations refuse the block: half of a pattern
  // moved (the centre turned, the first angle kept) would drill in the wrong places.
  it('hole patterns: no word may be moved on its own, and none starts a cycle', () => {
    for (const code of [...PATTERNS, 'G2.1', 'G3.1']) {
      expect(new Set((entry(code).params ?? []).map((p) => p.position)), code).toEqual(new Set(['other']));
    }
    for (const code of PATTERNS) {
      expect(entry(code).sets?.cycle, code).toBeUndefined();
      expect(entry(code).modal, code).toBeUndefined();
    }
  });
});

describe('the turning codes of G code series M', () => {
  it('are the cycles of series T with 200 added, and G286 is none', () => {
    const own = OWN.map((e) => e.code).filter((code) => /^G2[789]\d/.test(code));
    expect(own).toEqual(TURNING);
    for (const code of TURNING) {
      const turned = lookupCode(DBS['mazak-t'], code.replace('G2', 'G'));
      expect(turned, code).toBeDefined();
      expect(entry(code).pitchFeed, code).toBe(turned?.pitchFeed);
      expect(entry(code).tapping, code).toBe(turned?.tapping);
      expect(entry(code).description, code).toContain(`${code.replace('G2', 'G')} on a control with G code series T`);
    }
  });

  // Diameter or radius is not known on this profile (G10.9), so no command may change a word of them.
  it('have no word a command may move, so a block with one is refused', () => {
    for (const code of TURNING) {
      expect(entry(code).sets, code).toEqual({ cycle: 'start' });
      // `other` or no role at all: the block is refused as a whole, and the reports do not count its positions.
      for (const p of entry(code).params ?? []) {
        const place = ['X', 'Z', 'C', 'R'].includes(p.address) || /^Taper/.test(p.label);
        expect(p.position, `${code} ${p.address}`).toBe(/^G27/.test(code) ? undefined : place ? 'other' : 'none');
      }
      expect(entry(code).expand, code).toBeUndefined();
      // Series M has no U and W for distances: G90 and G91 say that (Matrix p. 35, 37).
      if (!/^G27[123]/.test(code)) expect(addresses(code), code).not.toContain('U');
    }
  });

  it('G96 names the axis with P and the spindle with R', () => {
    expect(param('G96', 'P')).toMatchObject({ min: 1, max: 2, unit: 'count', position: 'none' });
    expect(param('G96', 'R')).toMatchObject({ min: 1, max: 2, unit: 'count', position: 'none' });
    expect(entry('G96').conflicts).toEqual(['tcp']);
  });
});

describe('words that are not what they look like', () => {
  it('the words of the macros are data: T is a diameter in G130, S a tool in G136', () => {
    for (const code of ['G130', 'G136', 'G137']) {
      expect(entry(code).wordsAreData, code).toBe(true);
      expect(axisWordsOf(entry(code)), code).toBe('data');
    }
    expect(param('G130', 'T')?.label).toMatch(/Diameter/);
    expect(param('G136', 'S')?.label).toMatch(/not a speed/);
  });

  it('G92.5 and G7 open a frame, and the value that ends them closes it', () => {
    expect(entry('G92.5')).toMatchObject({ frame: 'open', frameZeroWords: ['R', 'I', 'J', 'K'] });
    expect(entry('G7')).toMatchObject({ frame: 'open', frameIdentity: '1' });
  });

  it('G37 and G27 go to positions outside the frame of the program', () => {
    for (const code of ['G27', 'G37', 'G17.9']) expect(axisWordsOf(entry(code)), code).toBe('machine');
  });
});

const own = (code: string): CodeEntry => {
  const e = (mazakJson.codes as unknown as CodeEntry[]).find((x) => x.code === code);
  if (!e) throw new Error(`mazak.json does not write ${code}`);
  return e;
};
const text = (code: string): string => own(code).description ?? '';

// The second reading of the file against the manuals. The title names the command where the
// proof was a run of it: before the fix it changed the program wrongly or reported a false fault.
describe('what the second reading found', () => {
  it('G130 is a call: its R, Z and E would stay behind when the program is moved (run: translate Z10)', () => {
    expect(entry('G130')).toMatchObject({ call: true, wordsAreData: true, modal: true });
  });

  it('M998 and M999: S is a program number and is not scaled (run: scale_speed 50 %)', () => {
    for (const code of ['M998', 'M999']) expect(entry(code).wordsAreData, code).toBe(true);
    expect(text('M998')).toMatch(/With Q1 it acts like M999/);
  });

  it('G92.5 turns by J and K or K and I too (run: translate under G19 G92.5 Y0. Z0. J0. K1.)', () => {
    expect(addresses('G92.5')).toEqual(['X', 'Y', 'Z', 'R', 'I', 'J', 'K']);
    expect(text('G92.5')).toMatch(/R counts when both are written/);
  });

  it('a spiral holds until the next code of its group, also above a selection (run: rotate and mirror of the block behind G2.1)', () => {
    for (const code of ['G2.1', 'G3.1']) expect(entry(code), code).toMatchObject({ frame: 'open', group: 'motion', modal: true });
    for (const code of ['G0', 'G1', 'G2', 'G3', 'G6.1', 'G33']) expect(entry(code), code).toMatchObject({ frame: 'close', group: 'motion' });
  });

  it('G5 P2 opens a frame that P0 closes, because positions are increments there (run: translate X10)', () => {
    expect(entry('G5')).toMatchObject({ frame: 'open', frameZeroWords: ['P'], group: 'highSpeedMode' });
    // Not modal: its words are data, and that would make data of every F and S up to P0.
    expect(entry('G5').modal).toBeUndefined();
    expect(text('G5')).toMatch(/increments, also under G90/);
    expect(text('G5')).toMatch(/INTEGREX e/);
  });

  it('the second feed E is not declared, so Scale Feed says that it leaves it (run: scale_feed, G85 ... E500.)', () => {
    for (const code of ['G77', 'G79', 'G85']) {
      expect(addresses(code), code).not.toContain('E');
      expect(text(code), code).toMatch(/always per minute/);
      expect(text(code), code).toMatch(/Scale Feed does not change E/);
    }
  });

  it('a code that stands alone may have its own words (run: program_checks, G5 P2, G53.1 P0, G68.2 X...)', () => {
    // The check leaves out the words an entry names itself, and every word of a block that is data.
    for (const code of ['G5', 'G53.1', 'G68.2', 'G68.4']) expect(entry(code), code).toMatchObject({ alone: true, wordsAreData: true });
    // 5h-04: H740PB6043G p. 512, alarm 1815 with anything beside it.
    expect(entry('G54.4').alone).toBe(true);
    expect(addresses('G54.4')).toEqual(['P']);
  });

  it('a tilted plane may be set under a length offset, and G68.4 needs one in force (run: program_checks)', () => {
    for (const code of ['G68.2', 'G68.4']) expect(entry(code).conflicts, code).not.toContain('lengthComp');
    expect(entry('G68.4').conflicts).toContain('!frame:frame');
    expect(text('G68.4')).toMatch(/without one the control stops with an alarm/);
    expect(text('G68.4')).not.toMatch(/depends on the machine/);
  });

  it('tool tip control and inverse time go together, feed per turn does not (run: program_checks, G93 with G43.4)', () => {
    for (const code of ['G43.4', 'G43.5']) {
      expect(entry(code).conflicts, code).toContain('code:G95');
      expect(entry(code).conflicts, code).not.toContain('feedNotPerMinute');
      expect(param(code, 'H')?.required, code).toBeUndefined();
      expect(text(code), code).toMatch(/already on for the move of this block/);
    }
    expect(entry('G93').conflicts ?? []).not.toContain('tcp');
    expect(param('G43.4', 'P')).toMatchObject({ min: 0, max: 2 });
    expect(param('G43.5', 'P')).toBeUndefined();
    expect(text('G43.5')).toMatch(/coordinates of the table/);
  });

  it(',C and ,R go between two straight moves, not on an arc', () => {
    for (const code of ['G2', 'G3']) expect(addresses(code).filter((a) => a.startsWith(',')), code).toEqual([]);
    expect(addresses('G1')).toEqual([',C', ',R']);
    expect(text('G1')).toMatch(/both have to be straight moves/);
  });

  it('G43 and G44 act without a move too, and H0 is no full end with lengths from the tool data', () => {
    for (const code of ['G43', 'G44']) expect(text(code), code).toMatch(/also one without a move/);
    expect(text('G43')).toMatch(/H0 drops only the offset H/);
  });

  it('G49 warns of the move by the tool length, and so does the program start that writes it', () => {
    expect(text('G49')).toMatch(/can collide/);
    expect(template('program-start').body).toMatch(/G49/);
    expect(template('program-start').description).toMatch(/G49 moves the tool by its length/);
  });

  it('M91 to M93 say what each manual says about them', () => {
    for (const code of ['M91', 'M92', 'M93']) {
      expect(text(code), code).toMatch(/shows M91 in an example/);
      expect(text(code), code).toMatch(/only for the automatic tool path of MAZATROL/);
      expect(text(code), code).not.toMatch(/fourth axis/);
    }
  });

  it('G61.1 and G61.2 have the same words, and R stands alone and is kept by G64', () => {
    for (const code of ['G61.1', 'G61.2']) {
      expect(addresses(code), code).toEqual(['R', 'P']);
      expect(text(code), code).toMatch(/block with R alone/);
      expect(text(code), code).toMatch(/G64 does not clear it/);
      expect(text(code), code).toMatch(/F157 bit 1/);
    }
    for (const code of ['G61', 'G62', 'G63', 'G64']) expect(text(code), code).toMatch(/G61\.1, G61\.2/);
  });

  it('G10 without L writes a tool offset or the work offset, and G11 ends only L50', () => {
    expect(text('G10')).toMatch(/Without L, a block with P and R writes a tool offset, and a block with axis words writes the work offset in force/);
    expect(text('G11')).toMatch(/G10 L50/);
    expect(text('G11')).not.toMatch(/L3|L52|L7/);
  });

  it('the measuring feed belongs to the block (run: scale_feed, G37 and G31)', () => {
    for (const code of ['G37', 'G31', 'G31.1', 'G31.2', 'G31.3']) expect(entry(code).ownWords, code).toEqual(['F']);
  });

  it('a move that a signal ends leaves the position unknown (run: rotate of the block behind G31 and G31.1 is refused, M2 p. 385, 389, 427-430)', () => {
    expect(DBS.mazak.codes.filter((e) => e.mayStopShort).map((e) => e.code).sort()).toEqual(['G31', 'G31.1', 'G31.2', 'G31.3', 'G37']);
  });

  it('G50.1 ends the mirror only for the axes it names (run: translate behind "G51.1 X0. Y0. ... G50.1 X0." is refused, M2 p. 268)', () => {
    expect(entry('G51.1')).toMatchObject({ group: 'mirror', frame: 'open', frameByAxis: true, axisWords: 'data' });
    expect(entry('G50.1')).toMatchObject({ group: 'mirror', frame: 'close', axisWords: 'data' });
  });

  it('positions between G130 and G67 run a macro and are not moved, also when the selection starts below G130 (run: translate and rotate of "X20. Y10. / X30.")', () => {
    expect(entry('G130')).toMatchObject({ call: true, wordsAreData: true, modal: true, sets: { callAfterMoves: 'on' } });
    expect(entry('G67').sets).toEqual({ callAfterMoves: 'off' });
    // G66 and G66.1 are known to the commands by their own marks.
    for (const code of ['G66', 'G66.1']) expect(entry(code), code).toMatchObject({ group: 'macro', modal: true, wordsAreData: true });
  });

  it('M98 can turn the figure with I, J and K, and L0 still runs a MAZATROL program', () => {
    for (const a of ['I', 'J', 'K']) expect(param('M98', a)?.position, a).toBe('other');
    expect(param('M98', 'L')?.label).toMatch(/MAZATROL program still runs once/);
    expect(DBS.mazak.addresses.L.description).toMatch(/MAZATROL program still runs once/);
  });

  it('counts and angles of the hole patterns are no lengths (run: program_checks, K6 read as 0.006 mm)', () => {
    const units = (code: string, addrs: string[]) => addrs.map((a) => param(code, a)?.unit);
    expect(units('G34.1', ['J', 'K'])).toEqual(['angle', 'count']);
    expect(units('G35', ['J', 'K'])).toEqual(['angle', 'count']);
    expect(units('G36', ['J', 'P', 'K'])).toEqual(['angle', 'angle', 'count']);
    expect(units('G37.1', ['P', 'K'])).toEqual(['count', 'count']);
    for (const code of ['G2.1', 'G3.1']) expect(param(code, 'P')?.unit, code).toBe('count');
  });

  it('G52 shifts only the work offset in force and not G54.1 (run: program_checks)', () => {
    expect(entry('G52')).toMatchObject({ shift: true, axisWords: 'data', conflicts: ['code:G54.1'] });
    expect(text('G52')).toMatch(/belongs to that work offset only/);
    expect(template('local-shift').description).toMatch(/the other work offsets are not touched/);
  });

  it('G53, G54.4 and G22 say what holds on this control', () => {
    expect(text('G53')).toMatch(/under G91 the axes move by these values/);
    expect(text('G53')).not.toMatch(/needs absolute/);
    expect(text('G54.4')).toMatch(/#5801 to #5878/);
    expect(text('G54.4')).not.toMatch(/L23/);
    expect(text('G22')).toMatch(/always the inside/);
    expect(text('G22')).toMatch(/two equal values switch the check of that axis off/);
    expect(param('G22', 'X')?.label).not.toMatch(/plus side/);
  });

  it('nothing unsourced: no place for M821, no block of its own for G65', () => {
    for (let n = 821; n <= 830; n++) expect(text(`M${n}`)).not.toMatch(/after the length offset/i);
    expect(template('machining-quality').description).not.toMatch(/after the tool length offset/i);
    expect(entry('G65').alone).toBeUndefined();
    expect(entry('G65')).toMatchObject({ call: true, wordsAreData: true });
    expect(text('G65')).toMatch(/No cycle, hole pattern or subprogram call/);
  });

  it('the cycles name the traps of their pages', () => {
    expect(text('G83')).toMatch(/do not agree with themselves on the dwell P/);
    expect(text('G77')).toMatch(/0\.5 mm per spindle turn whatever F is/);
    for (const code of ['G77', 'G87']) expect(text(code), code).toMatch(/Under G91 the sign of Z gives the direction/);
    for (const code of CYCLES) expect(/a B word turns the table or the head/.test(text(code)), code).toBe(addresses(code).includes('J'));
  });

  it('G92 wants R3 on both controls, M6 may have one T, G51 may leave P out, G68 and G69 are no mirror image', () => {
    expect(text('G92')).toMatch(/on SmoothG a block without R limits the turning spindle/);
    expect(text('M6')).toMatch(/may be left out/);
    expect(text('M6')).not.toMatch(/Two T words stand/);
    expect(text('G51')).toMatch(/a parameter gives it when P is left out/);
    for (const code of ['G68', 'G69']) expect(text(code), code).not.toMatch(/lathe|turret/);
  });
});

describe('what the second reading found in the templates', () => {
  const field = (id: string, name: string) => template(id).params?.find((p) => p.id === name);

  it('high-speed-mode asks for increments first', () => {
    expect(template('high-speed-mode').description).toMatch(/^Put the moves in place of the comment as INCREMENTS/);
    expect(golden('high-speed-mode').expected).toContain('(SHORT MOVES AS INCREMENTS)');
  });

  it('tool-change takes no tool number that allows only one T', () => {
    expect([field('tool-change', 't')?.max, field('tool-change', 'next')?.max]).toEqual([999.99, 999.99]);
  });

  it('spindle-speed-limits always writes R3', () => {
    expect(field('spindle-speed-limits', 'r')).toBeUndefined();
    expect(golden('spindle-speed-limits').expected).toBe('N110 G92 S8000 Q100 R3');
  });

  it('helix-turns gives the centre by I and J, so whole turns are possible', () => {
    expect(template('helix-turns').body).toMatch(/ I\{\{i\}\} J\{\{j\}\} P/);
    expect(template('helix-turns').body).not.toMatch(/ R\{/);
    // Values of our own, not those of the example in the manual.
    expect(golden('helix-turns').expected).toBe('N110 G3 X35. Y20. Z-12. I-15. J0. P3 F800.');
  });

  it('a peck of 0 and a circle without holes cannot be written', () => {
    for (const id of ['peck-drill', 'chip-break-drill']) expect(field(id, 'q')?.min, id).toBe(0.001);
    expect(field('hole-circle', 'k')?.min).toBe(1);
    expect(golden('hole-circle').expected).toContain('J0. K-6');
  });

  it('next-program: only Q1 stops at the part counter', () => {
    expect(template('next-program').description).toMatch(/With Q1 the run ends here/);
  });

  it('geometry-compensation says what an empty R means', () => {
    expect(field('geometry-compensation', 'r')?.help).toMatch(/Matrix 2 takes the last R of this program again/);
    expect(template('geometry-compensation').description).toMatch(/F157 bit 1/);
  });

  it('tool tip templates: H may be left out, no G95, and G43.5 needs the table coordinates', () => {
    for (const id of ['tool-tip-rotary', 'tool-tip-vector']) {
      expect(field(id, 'h')?.required, id).toBeUndefined();
      expect(template(id).description, id).toMatch(/Not under feed per turn \(G95\)/);
    }
    expect(template('tool-tip-vector').description).toMatch(/F85 bit 2/);
  });

  it('tilted-plane names no alarm for three angles of 0', () => {
    expect(JSON.stringify(template('tilted-plane'))).not.toMatch(/alarm/);
  });

  it('tapping sets no upper limit for the retract speed that no page gives', () => {
    for (const id of ['tapping', 'tapping-left']) {
      expect(field(id, 'h')?.min, id).toBe(1);
      expect(field(id, 'h')?.max, id).toBeUndefined();
    }
  });

  it('back-spot-face warns of the pass without E', () => {
    expect(template('back-spot-face').description).toMatch(/0\.5 mm per spindle turn whatever F is/);
  });

  it('measure-tool-length has no positions or distances of its own, and names the order of the distances', () => {
    for (const name of ['z0', 'z', 'r', 'd', 'f']) expect(field('measure-tool-length', name)?.default, name).toBeUndefined();
    for (const name of ['z0', 'z']) expect(field('measure-tool-length', name)?.required, name).toBe(true);
    expect(template('measure-tool-length').description).toMatch(/longer than the distance R, and R longer than the deviation D/);
  });

  it('a dwell says what it counts: time or spindle turns, in tapping always time', () => {
    for (const id of ['drill-dwell', 'fine-boring', 'boring-dwell', 'back-spot-face']) {
      expect(field(id, 'p')?.label, id).toMatch(/thousandths of a second, or spindle turns/);
    }
    for (const id of ['tapping', 'tapping-left', 'tapping-synchronous']) {
      expect(field(id, 'p')?.label, id).toMatch(/\(thousandths of a second\)/);
    }
    for (const code of ['G84.2', 'G84.3']) expect(param(code, 'P')?.label, code).toMatch(/thousandths of a second/);
  });
});

const checked = validateProfile(fanucProfile);
if (!checked.ok) throw new Error('the Fanuc profile does not validate');
/** The parent's profile stands in for the Mazak one, which does not exist yet. */
const cp = compileProfile(checked.profile);

interface Golden {
  $format: 1;
  codes: string;
  profile: string;
  template: string;
  values: Record<string, string>;
  env: { prevBlockNumber: number | null; numbered: boolean; sys: { date: string; time: string; file: string; stem: string } };
  expected: string;
}
const GOLDEN_DIR = fileURLToPath(new URL('../../../../tests/fixtures/templates/mazak/', import.meta.url));
const golden = (id: string): Golden => JSON.parse(readFileSync(join(GOLDEN_DIR, `${id}.json`), 'utf8')) as Golden;
const template = (id: string): TemplateDef => {
  const t = TEMPLATES.find((x) => x.id === id);
  if (!t) throw new Error(`no template ${id}`);
  return t;
};
const defaults = (t: TemplateDef): Record<string, string> =>
  Object.fromEntries((t.params ?? []).filter((p) => p.default !== undefined).map((p) => [p.id, String(p.default)]));

describe('the templates', () => {
  it('pass the loader as they are written', () => {
    const own: string[] = [];
    const loaded = loadTemplates(mazakJson.templates, (p) => own.push(`${p.path}: ${p.message}`));
    expect(own).toEqual([]);
    expect(loaded.length).toBe(OWN_TEMPLATES.length);
  });

  it('no template a Mazak program sees writes M29 or a packed M98', () => {
    for (const t of TEMPLATES) {
      expect(t.body, t.id).not.toMatch(/M29(?!\d)/);
      expect(t.body, t.id).not.toMatch(/P\{\{count\}\}/);
    }
  });

  it('replace the Fanuc forms of the tool change, the tapping cycles and the subprogram call', () => {
    for (const id of ['tool-change', 'tapping', 'tapping-left', 'subprogram-call']) {
      expect(OWN_TEMPLATES.some((t) => t.id === id), id).toBe(true);
    }
    expect(golden('tool-change').expected.split('\n')[0]).toBe('N110 T1 T2 M6 (D10 END MILL)');
    expect(golden('tapping').expected).toContain('F1. H100');
    expect(golden('subprogram-call').expected).toBe('N110 M98 P12345678 H200 L3');
  });

  it('a cycle template always asks for the hole position, or stores the cycle with L0 for a pattern', () => {
    for (const t of TEMPLATES) {
      const cycle = CYCLES.some((code) => new RegExp(`${code.replace('.', '\\.')}(?![\\d.])`).test(t.body)) || /\{\{(hand|dir)\}\} \{\{x\}\}/.test(t.body);
      if (!cycle || / L0\n/.test(t.body)) continue;
      for (const id of ['x', 'y']) expect(t.params?.find((p) => p.id === id)?.required, `${t.id} ${id}`).toBe(true);
    }
  });

  it('there is one golden for every template of the file, and none for anything else', () => {
    expect(readdirSync(GOLDEN_DIR).map((f) => f.replace(/\.json$/, '')).sort()).toEqual(OWN_TEMPLATES.map((t) => t.id).sort());
  });

  it.each(OWN_TEMPLATES.map((t) => t.id))('%s renders to its golden, with known codes and no unknown token', (id) => {
    const g = golden(id);
    expect([g.codes, g.template]).toEqual(['mazak', id]);
    const t = template(id);
    const r = renderTemplate(t, { ...defaults(t), ...g.values }, { cp, ...g.env });
    expect(r).toEqual(expect.objectContaining({ ok: true, text: g.expected }));
    for (const line of g.expected.split('\n')) {
      for (const token of tokenizeLine(line, cp).tokens) {
        expect(token.kind, `${id}: ${token.text}`).not.toBe('unknown');
        if (token.kind === 'word' && (token.address === 'G' || token.address === 'M')) {
          expect(lookupCode(DBS.mazak, token.text), `${id}: ${token.text}`).not.toBeNull();
        }
      }
    }
  });
});

describe('5h-06: the involute, and codes left unknown on purpose', () => {
  it('G2.2 and G3.2 need the base circle and hold every command back until a motion code', () => {
    // SmoothG programming manual, involute interpolation; not on Matrix, Matrix 2 and Fusion 640M.
    for (const code of ['G2.2', 'G3.2']) {
      expect(entry(code), code).toMatchObject({ group: 'motion', modal: true, frame: 'open', conflicts: ['tcp', 'surfaceSpeed', 'code:G95', 'code:G68'] });
      expect(param(code, 'R'), code).toMatchObject({ required: true, unit: 'length', position: 'none' });
      expect(entry(code).description, code).toMatch(/SmoothG, by option; not on Matrix, Matrix 2 and Fusion 640M/);
      expect(entry(code).sets, code).toEqual({ motion: 'feed' });
      // SmoothG p.121-125, alarm 1906.
      expect(entry(code).description, code).toMatch(/Every block of the curve needs R and the two centre letters/);
    }
    for (const code of ['G0', 'G1', 'G2', 'G3']) expect(frameOf(entry(code)), code).toBe('close');
  });

  it('G10.1 and G10.9 stay unknown: they may change how the positions behind them count, and only an unknown code is refused', () => {
    // G10.1 is one line of the list (command address off); G10.9 X1 or X0 is diameter or radius input (SmoothG p.41, 52-53).
    for (const code of ['G10.1', 'G10.9', 'G61.4']) expect(lookupCode(DBS.mazak, code), code).toBeNull();
  });

  it('G74 and G84 say what a missing H does on a Fusion 640M', () => {
    for (const code of ['G74', 'G84']) expect(entry(code).description, code).toMatch(/Fusion 640M parameter F94 bit 6 decides what a missing H means/);
  });
});
