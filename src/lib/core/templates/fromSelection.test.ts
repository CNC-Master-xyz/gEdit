// P3.8: "New Template from Selection", the engine half (Phase 3 plan §6.11; the rules in the
// `fromSelection.ts` header). Every draft passes `loadTemplates`, the gate a user file passes.

import { describe, expect, it } from 'vitest';
import { loadCodeDb } from '$lib/core/codes/load';
import { resolveCodeDbFiles } from '$lib/core/codes/resolve';
import type { CodeDb } from '$lib/core/codes/types';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { cpOf } from '../../../../tests/unit/helpers/profiles';
import { draftToTemplate, templateFromSelection } from './fromSelection';
import { loadTemplates } from './load';
import { renderTemplate, validateTemplateValues } from './engine';
import type { TemplateDef, TemplateDraft } from './types';

const DBS = resolveCodeDbFiles(BUILTIN_CODE_DB_JSON, (dialect, problem) => {
  throw new Error(`${dialect}: ${problem.path}: ${problem.message}`);
});
const db = (id: string): CodeDb => loadCodeDb(DBS[id]);

function draftOf(profile: string, codes: string, lines: string[]): TemplateDraft {
  return templateFromSelection(lines, cpOf(profile), db(codes));
}

/** `address=written→id` of every candidate, in order. */
function summary(d: TemplateDraft): string[] {
  return d.candidates.map((c) => `${c.address}=${c.written}→${c.param.id}`);
}

/** Loads one template through the file gate; the problems, or none. */
function problemsOf(t: TemplateDef): string[] {
  const problems: string[] = [];
  const loaded = loadTemplates([t], (p) => problems.push(`${p.path}: ${p.message}`));
  if (problems.length === 0) expect(loaded).toHaveLength(1);
  return problems;
}

/** The body with every placeholder written back from its parameter's default (what the engine renders for the defaults, `{{N}}` aside). */
function withDefaults(t: TemplateDef): string {
  const byId = new Map((t.params ?? []).map((p) => [p.id, p]));
  return t.body
    .replace(/(?<!\\)\{\{([a-z_][a-z0-9_]*)\}\}/g, (_m, id: string) => {
      const p = byId.get(id);
      if (!p) throw new Error(`no parameter ${id}`);
      return `${p.prefix ?? ''}${String(p.default)}`;
    });
}

function all(d: TemplateDraft): Set<string> {
  return new Set(d.candidates.map((c) => c.key));
}

const META = { id: 'my-drill', label: 'My drilling', group: 'Mine' };

describe('a numbered Fanuc selection', () => {
  const lines = ['N10 G0 X20. Y20.', 'N20 G98 G83 X20. Y60. Z-18. R3. Q4. F240. (DEEP {{1}})', 'X80. Y60.', 'N30 G0 Z-18. Z25. M9', 'T5 M6 S1200'];
  const d = draftOf('fanuc-gcode', 'fanuc', lines);

  it('turns block numbers into {{N}} (with their separator), keeps the rest byte for byte and escapes {{', () => {
    expect(d.body.split('\n')).toEqual([
      '{{N}}G0 X20. Y20.',
      '{{N}}G98 G83 X20. Y60. Z-18. R3. Q4. F240. (DEEP \\{{1}})',
      'X80. Y60.',
      '{{N}}G0 Z-18. Z25. M9',
      'T5 M6 S1200',
    ]);
  });

  it('offers the plain numbers, never a code or anything in a comment', () => {
    expect(summary(d)).toEqual([
      'X=20.→x',
      'Y=20.→y',
      'X=20.→x', // the same address and value: one parameter
      'Y=60.→y_2', // a second value of Y
      'Z=-18.→z',
      'R=3.→r',
      'Q=4.→q',
      'F=240.→f',
      'X=80.→x_2',
      'Y=60.→y_2',
      'Z=-18.→z',
      'Z=25.→z_2',
      'T=5→t',
      'S=1200→s',
    ]);
  });

  it('places each candidate on the draft body, and reads its style from how it is written', () => {
    const body = d.body.split('\n');
    for (const c of d.candidates) expect(body[c.line].slice(c.start, c.end)).toBe(`${c.param.prefix}${c.written}`);
    const z = d.candidates.find((c) => c.written === '-18.')!;
    expect(z.param).toEqual({ id: 'z', label: 'Hole bottom', type: 'number', required: true, prefix: 'Z', decimals: 'min1', default: '-18.' });
    const t = d.candidates.find((c) => c.address === 'T')!;
    expect(t.param).toMatchObject({ id: 't', type: 'integer', default: '5', prefix: 'T' });
    expect(t.param.decimals).toBeUndefined();
    expect(d.candidates.find((c) => c.address === 'X' && c.line === 0)!.param.label).toBe('X axis');
  });

  it('makes only the marked candidates parameters; the others stay literal', () => {
    const marked = new Set(d.candidates.filter((c) => ['Z', 'F'].includes(c.address)).map((c) => c.key));
    const t = draftToTemplate(d, marked, META);
    expect(t.body.split('\n')).toEqual([
      '{{N}}G0 X20. Y20.',
      '{{N}}G98 G83 X20. Y60. {{z}} R3. Q4. {{f}} (DEEP \\{{1}})',
      'X80. Y60.',
      '{{N}}G0 {{z}} {{z_2}} M9',
      'T5 M6 S1200',
    ]);
    expect(t.params?.map((p) => p.id)).toEqual(['z', 'f', 'z_2']);
    expect(problemsOf(t)).toEqual([]);
  });

  it('with every candidate marked, passes the loader and gives the selection back with the defaults', () => {
    const t = draftToTemplate(d, all(d), { ...META, machineType: 'mill' });
    expect(t).toMatchObject({ id: 'my-drill', label: 'My drilling', group: 'Mine', machineType: 'mill' });
    expect(t.review).toBeUndefined();
    expect(problemsOf(t)).toEqual([]);
    expect(withDefaults(t)).toBe(d.body);
    // Nothing marked: no parameters, still a template.
    const plain = draftToTemplate(d, new Set(), META);
    expect(plain.params).toBeUndefined();
    expect(plain.body).toBe(d.body);
    expect(problemsOf(plain)).toEqual([]);
  });
});

describe('Klartext', () => {
  const lines = [
    '18 CYCL DEF 200 DRILLING ~',
    '   Q200=2 ;CLEARANCE ~',
    '   Q206=FAUTO ;PLUNGE FEED ~',
    '   Q201=-15 ;DEPTH',
    '19 L X-30 Y+20 R0 FMAX M8',
    '20 L IX+5 Q12',
    '21 TOOL CALL 1 Z S3000 F800 DR-0.02',
    '22 Q1 = Q2 + 1',
  ];
  const d = draftOf('heidenhain-klartext', 'heidenhain', lines);

  it('numbers every block with {{N}} and leaves the ~ lines alone', () => {
    expect(d.body.split('\n')).toEqual([
      '{{N}}CYCL DEF 200 DRILLING ~',
      '   Q200=2 ;CLEARANCE ~',
      '   Q206=FAUTO ;PLUNGE FEED ~',
      '   Q201=-15 ;DEPTH',
      '{{N}}L X-30 Y+20 R0 FMAX M8',
      '{{N}}L IX+5 Q12',
      '{{N}}TOOL CALL 1 Z S3000 F800 DR-0.02',
      '{{N}}Q1 = Q2 + 1',
    ]);
  });

  it('offers a Q parameter set to a number with its = in the prefix, and never a code, a word value or a computed value', () => {
    expect(summary(d)).toEqual(['Q200=2→q200', 'Q201=-15→q201', 'X=-30→x', 'Y=+20→y', 'X=+5→x_2', 'S=3000→s', 'F=800→f', 'DR=-0.02→dr']);
    const q200 = d.candidates[0].param;
    expect(q200).toEqual({ id: 'q200', label: 'Safety clearance above the surface', type: 'number', required: true, prefix: 'Q200=', decimals: 'as-entered', default: '2' });
    // The point is not significant: `X-30` is a number as entered, `Y+20` keeps its plus sign, `IX` its I.
    expect(d.candidates[2].param).toMatchObject({ type: 'number', decimals: 'as-entered', default: '-30' });
    expect(d.candidates[3].param).toMatchObject({ plusSign: true, default: '+20' });
    expect(d.candidates[4].param).toMatchObject({ prefix: 'IX', plusSign: true, default: '+5' });
  });

  it('passes the loader and gives the selection back with the defaults', () => {
    const t = draftToTemplate(d, all(d), META);
    expect(problemsOf(t)).toEqual([]);
    expect(withDefaults(t)).toBe(d.body);
    expect(t.body.split('\n')[1]).toBe('   {{q200}} ;CLEARANCE ~');
  });
});

describe('Sinumerik and Okuma', () => {
  it('leaves calls, strings, expressions and main block numbers alone; a variable set to a number is offered', () => {
    const d = draftOf('sinumerik', 'sinumerik', ['N80 CYCLE83(5,0,2,-30,,-8,,2,0,0.5,1,0)', 'N170 S3=2400 M3=3', 'N40 T="DRILL_D10" D1', 'N10 X=IC(2) R5=3', ':100 G0 X10']);
    expect(d.body.split('\n')).toEqual(['{{N}}CYCLE83(5,0,2,-30,,-8,,2,0,0.5,1,0)', '{{N}}S3=2400 M3=3', '{{N}}T="DRILL_D10" D1', '{{N}}X=IC(2) R5=3', ':100 G0 X10']);
    expect(summary(d)).toEqual(['S3=2400→s3', 'D=1→d', 'R5=3→r5', 'X=10→x']);
    expect(d.candidates[0].param).toMatchObject({ prefix: 'S3=', type: 'number' });
    expect(d.candidates[1].param).toMatchObject({ type: 'integer' }); // a cutting edge number
    const t = draftToTemplate(d, all(d), META);
    expect(problemsOf(t)).toEqual([]);
    expect(withDefaults(t)).toBe(d.body);
  });

  it('reads a parameter by the code of its block (Okuma `G85 … D4` is a depth of cut, not a register)', () => {
    const d = draftOf('okuma-osp', 'okuma', ['N0100 G85 NAT01 D4 F0.3 U0.4 W0.2', '$ G84 XA=60 DA=2 FA=0.25', 'G181 X50 Z-12 C0 K3 F120 E0.5']);
    expect(d.body.split('\n')[0]).toBe('{{N}}G85 NAT01 D4 F0.3 U0.4 W0.2');
    const d4 = d.candidates.find((c) => c.address === 'D')!;
    expect(d4.param).toMatchObject({ type: 'number', decimals: 'as-entered', label: 'Depth of cut, as a diameter and incremental' });
    expect(summary(d)).toContain('XA=60→xa');
    const t = draftToTemplate(d, all(d), META);
    expect(problemsOf(t)).toEqual([]);
    expect(withDefaults(t)).toBe(d.body);
  });
});

describe('edges', () => {
  it('keeps a number written with a decimal comma literal (the engine writes a point)', () => {
    const d = draftOf('heidenhain-klartext', 'heidenhain', ['5 L X+10,5 Y+2']);
    expect(summary(d)).toEqual(['Y=+2→y']);
  });

  it('makes a third different value z_3, and keeps every id a valid, unreserved parameter id', () => {
    const d = draftOf('fanuc-gcode', 'fanuc', ['G0 Z1. Z2. Z3. Z2.', '#101=5 #102=6']);
    expect(summary(d)).toEqual(['Z=1.→z', 'Z=2.→z_2', 'Z=3.→z_3', 'Z=2.→z_2', '#101=5→_101', '#102=6→_102']);
    const t = draftToTemplate(d, all(d), META);
    expect(problemsOf(t)).toEqual([]);
  });

  it('leaves a label longer than the limit to the address, never shortened', () => {
    // The lathe G76 P label is long: the address stands in for it.
    const d = draftOf('fanuc-lathe', 'fanuc-lathe', ['G76 X18.16 Z-18. P920 Q250 F1.5']);
    const p = d.candidates.find((c) => c.address === 'P')!;
    expect(p.param.label).toBe('P');
    expect(problemsOf(draftToTemplate(d, all(d), META))).toEqual([]);
  });

  it('a draft the loader would refuse is refused there (an id typed wrong, a body over its limit)', () => {
    const d = draftOf('fanuc-gcode', 'fanuc', ['N10 G0 X1.']);
    expect(problemsOf(draftToTemplate(d, all(d), { ...META, id: 'My Drill' }))).toEqual(['[0].id: the id has to be lower-case letters, digits and -, at most 64 characters']);
    const big = draftOf('fanuc-gcode', 'fanuc', Array.from({ length: 201 }, (_, i) => `G0 X${i}.`));
    expect(problemsOf(draftToTemplate(big, new Set(), META))).toEqual(['[0].body: the body has more than 200 lines']);
  });

  it('an empty selection line and a line with only a block number stay', () => {
    const d = draftOf('fanuc-gcode', 'fanuc', ['', 'N10', '   N20 G0 X1.']);
    expect(d.body.split('\n')).toEqual(['', '{{N}}', '{{N}}G0 X1.']);
  });
});

// ---------------------------------------------------------------------------------------------
// P3b fix NC (plan §7 #253 ff.)
// ---------------------------------------------------------------------------------------------

describe('P3b fix NC: block numbers that the selection points at (NC-02)', () => {
  const SYS = { date: '', time: '', file: '', stem: '' };
  const defaultsOf = (t: TemplateDef): Record<string, string> => Object.fromEntries((t.params ?? []).map((p) => [p.id, String(p.default)]));
  const LATHE = ['N100 G71 U1.5 R0.5', 'N110 G71 P120 Q140 U0.4 W0.1 F0.25', 'N120 G0 X16.', 'N130 G1 Z-20.', 'N140 X34.', 'N150 G70 P120 Q140'];

  it('a P/Q pair and its contour blocks become one parameter each, outside the tick list', () => {
    const d = draftOf('fanuc-lathe', 'fanuc-lathe', LATHE);
    expect(d.body.split('\n')).toEqual([
      '{{N}}G71 U1.5 R0.5',
      '{{N}}G71 P{{p}} Q{{q}} U0.4 W0.1 F0.25',
      'N{{p}} G0 X16.',
      '{{N}}G1 Z-20.',
      'N{{q}} X34.',
      '{{N}}G70 P{{p}} Q{{q}}',
    ]);
    // Not a candidate: the user cannot untick half of a P/Q pair.
    expect(d.candidates.some((c) => c.address === 'P' || (c.address === 'Q' && c.line === 1))).toBe(false);
    const t = draftToTemplate(d, new Set(), META);
    expect(t.params?.map((p) => `${p.id}:${p.type}:${String(p.default)}`)).toEqual(['p:integer:120', 'q:integer:140']);
    expect(problemsOf(t)).toEqual([]);
    // Rendered after N500: P and Q name the contour blocks of the inserted text, nothing else.
    const r = renderTemplate(t, defaultsOf(t), { cp: cpOf('fanuc-lathe'), prevBlockNumber: 500, numbered: true, sys: SYS });
    if (!r.ok) throw new Error(JSON.stringify(r.errors));
    const out = r.text.split('\n');
    expect(out[1]).toBe('N520 G71 P120 Q140 U0.4 W0.1 F0.25');
    expect(out[2]).toBe('N120 G0 X16.');
    expect(out[4]).toBe('N140 X34.');
    expect(out[5]).toBe('N540 G70 P120 Q140');
  });

  it('a GOTO and its target agree (Fanuc, Sinumerik)', () => {
    const f = draftOf('fanuc-gcode', 'fanuc', ['N50 GOTO 70', 'N60 G0 X1.', 'N70 M30']);
    expect(f.body.split('\n')).toEqual(['{{N}}GOTO {{goto}}', '{{N}}G0 X1.', 'N{{goto}} M30']);
    const s2 = draftOf('sinumerik', 'sinumerik', ['N40 GOTOF N60', 'N50 X1', 'N60 M30']);
    expect(s2.body.split('\n')).toEqual(['{{N}}GOTOF N{{n}}', '{{N}}X1', 'N{{n}} M30']);
    expect(problemsOf(draftToTemplate(s2, new Set(), META))).toEqual([]);
  });

  it('an Okuma LAP contour name becomes one parameter in all three places', () => {
    const d = draftOf('okuma-osp', 'okuma', ['NLAP1 G81', 'G0 X16', 'G1 X34', 'G80', 'N20 G0 X80 Z5', 'N30 G85 NLAP1 D3 F0.3 U0.4 W0.2', 'N40 G87 NLAP1']);
    expect(d.body.split('\n')).toEqual(['{{name}} G81', 'G0 X16', 'G1 X34', 'G80', '{{N}}G0 X80 Z5', '{{N}}G85 {{name}} D3 F0.3 U0.4 W0.2', '{{N}}G87 {{name}}']);
    const t = draftToTemplate(d, new Set(), META);
    expect(t.params).toEqual([expect.objectContaining({ id: 'name', type: 'text', default: 'NLAP1', uppercase: true, required: true })]);
    expect(problemsOf(t)).toEqual([]);
  });

  it('T157: a block number behind a block-delete slash is numbered like any other (/{{N}}), the slash and its level kept; a referenced one is a parameter', () => {
    const d = draftOf('fanuc-gcode', 'fanuc', ['/N40 G98 G83 X1. Y1. Z-5. R2. Q3. F100.', 'N50 G80', '/2 N60 M9']);
    expect(d.body.split('\n')).toEqual(['/{{N}}G98 G83 X1. Y1. Z-5. R2. Q3. F100.', '{{N}}G80', '/2 {{N}}M9']);
    expect(d.notes).toBeUndefined();
    const t = draftToTemplate(d, all(d), META);
    expect(problemsOf(t)).toEqual([]);
    // Inserted behind N100 of a numbered program: the slash stays, the numbers continue.
    const values = Object.fromEntries((t.params ?? []).map((p) => [p.id, String(p.default)]));
    const r = renderTemplate(t, values, { cp: cpOf('fanuc-gcode'), prevBlockNumber: 100, numbered: true, sys: { date: '', time: '', file: '', stem: '' } });
    expect(r.ok && r.text.split('\n')).toEqual(['/N110 G98 G83 X1. Y1. Z-5. R2. Q3. F100.', 'N120 G80', '/2 N130 M9']);
    const ref = draftOf('fanuc-gcode', 'fanuc', ['N10 GOTO 40', '/N40 G0 X1.']);
    expect(ref.body.split('\n')).toEqual(['{{N}}GOTO {{goto}}', '/N{{goto}} G0 X1.']);
    expect(problemsOf(draftToTemplate(ref, new Set(), META))).toEqual([]);
  });

  it('a reference to a block outside the selection stays as written, is no candidate, and the draft says so', () => {
    const d = draftOf('fanuc-lathe', 'fanuc-lathe', ['N10 G70 P100 Q200']);
    expect(d.body).toBe('{{N}}G70 P100 Q200');
    expect(d.candidates).toEqual([]);
    expect(d.notes).toEqual([{ key: 'templates.fromSelection.referencedKept', params: { words: 'P100 Q200' } }]);
  });

  // v1.2.0 WX-NC-2: a word the profile keeps as written, or one naming a block of another program,
  // is never the selection's block-number parameter, even where the selection has that block.
  const kept = (words: string) => [{ key: 'templates.fromSelection.referencedKept', params: { words } }];

  it('WX-NC-2: M99 P in a subprogram names a block of the caller, not the N30 of the selection', () => {
    const d = draftOf('fanuc-gcode', 'fanuc', ['O2000', 'N30 G0 X0', 'N40 G1 X10. F100.', 'M99 P30']);
    expect(d.body.split('\n')).toEqual(['O2000', '{{N}}G0 X0', '{{N}}G1 X10. F100.', 'M99 P30']);
    expect(d.references).toBeUndefined();
    expect(d.candidates.some((c) => c.address === 'P')).toBe(false);
    expect(d.notes).toEqual(kept('P30'));
    // Where a G71 of the selection makes N120 a parameter, an M99 P120 beside it still stays as written.
    const both = draftOf('fanuc-lathe', 'fanuc-lathe', [...LATHE, 'M99 P120']);
    expect(both.body.split('\n').slice(-3)).toEqual(['N{{q}} X34.', '{{N}}G70 P{{p}} Q{{q}}', 'M99 P120']);
    expect(both.notes).toEqual(kept('P120'));
  });

  it('WX-NC-2: M98 P1000 Q10 names a block of the called program, not the N10 of the selection (lathe)', () => {
    const d = draftOf('fanuc-lathe', 'fanuc-lathe', ['N10 G0 X50. Z2.', 'N20 M98 P1000 Q10', 'N30 G0 X100.']);
    expect(d.body.split('\n')).toEqual(['{{N}}G0 X50. Z2.', '{{N}}M98 P1000 Q10', '{{N}}G0 X100.']);
    expect(d.references).toBeUndefined();
    expect(d.candidates.some((c) => c.address === 'Q')).toBe(false);
    expect(d.notes).toEqual(kept('Q10'));
  });

  it('WX-NC-2 (5h-08): a peck depth and a dwell of a mill G73 are no block numbers, and nothing says they are', () => {
    const d = draftOf('fanuc-gcode', 'fanuc', ['N5 G90 G54 G0 X0 Y0', 'N20 G98 G73 X10. Y10. Z-20. R2. Q10 P20 F100.', 'N30 G80']);
    expect(d.body.split('\n')).toEqual(['{{N}}G90 G54 G0 X0 Y0', '{{N}}G98 G73 X10. Y10. Z-20. R2. Q10 P20 F100.', '{{N}}G80']);
    expect(d.references).toBeUndefined();
    expect(d.notes).toBeUndefined();
    // Ordinary words of the cycle: the peck and the dwell can be ticked like the depth.
    expect(summary(d)).toEqual(expect.arrayContaining(['Q=10→q', 'P=20→p']));
    expect(d.candidates.find((c) => c.address === 'Q')?.param).toMatchObject({ label: 'Peck depth', type: 'integer' });
    // The template inserted behind N500 keeps the peck and the dwell as written.
    const t = draftToTemplate(d, new Set(), META);
    expect(problemsOf(t)).toEqual([]);
    const r = renderTemplate(t, {}, { cp: cpOf('fanuc-gcode'), prevBlockNumber: 500, numbered: true, sys: SYS });
    expect(r.ok && r.text.split('\n')[1]).toBe('N520 G98 G73 X10. Y10. Z-20. R2. Q10 P20 F100.');
  });

  // 5h-08: a turning program opened with the Fanuc milling profile, the one that has the rule. N10 and N20 become `{{N}}`, so a P10 and
  // Q20 kept without a word would point the inserted cycle at other blocks.
  const CONTOUR = ['N10 G0 X40.', 'N20 G1 Z-40. X60.'];
  it('5h-08: a lathe G73 P10 Q20 U0.5 W0.1 keeps the note, with its contour selected or not', () => {
    const d = draftOf('fanuc-gcode', 'fanuc', ['G73 U10. W2. R3', 'G73 P10 Q20 U0.5 W0.1 F0.25', ...CONTOUR]);
    expect(d.body.split('\n')).toEqual(['G73 U10. W2. R3', 'G73 P10 Q20 U0.5 W0.1 F0.25', '{{N}}G0 X40.', '{{N}}G1 Z-40. X60.']);
    expect(d.notes).toEqual(kept('P10 Q20'));
    expect(d.candidates.some((c) => c.address === 'P' || c.address === 'Q')).toBe(false);
    for (const one of ['U0.5', 'W0.1']) expect(draftOf('fanuc-gcode', 'fanuc', [`G73 P10 Q20 ${one} F0.25`]).notes, one).toEqual(kept('P10 Q20'));
  });

  it('5h-08: a G73 whose P and Q both name a selected block keeps the note, a real peck cycle too', () => {
    expect(draftOf('fanuc-gcode', 'fanuc', ['G73 P10 Q20 F0.25', ...CONTOUR]).notes).toEqual(kept('P10 Q20'));
    const peck = 'G98 G73 X10. Y10. Z-20. R2. Q10 P20 F100.';
    expect(draftOf('fanuc-gcode', 'fanuc', [...CONTOUR, peck]).notes).toEqual(kept('Q10 P20'));
    // One of the two is not enough: these are the peck and the dwell.
    expect(draftOf('fanuc-gcode', 'fanuc', [CONTOUR[0], peck]).notes).toBeUndefined();
  });

  // 5h-08: a `P` and `Q` beside a `G70` to `G76` get the note only where they name blocks. A mill
  // has no `G70` to `G72` of its own, so there the profile's rule stays (gEdit cannot tell).
  const BLOCK_CODES: [profile: string, codes: string, noted: string[]][] = [
    ['fanuc-gcode', 'fanuc', ['G70', 'G71', 'G72']],
    ['haas', 'haas', []],
    ['mazak', 'mazak', []],
    ['brother', 'brother', []],
    ['fanuc-lathe', 'fanuc-lathe', ['G70', 'G71', 'G72', 'G73']],
    ['fanuc-lathe', 'fanuc-lathe-b', ['G70', 'G71', 'G72', 'G73']],
    ['mazak-t', 'mazak-t', ['G70', 'G71', 'G72', 'G73']],
    ['okuma-osp', 'okuma', []],
    ['okuma-osp-mill', 'okuma-mill', []],
    ['sinumerik', 'sinumerik', []],
    ['sinumerik-mill', 'sinumerik-mill', []],
  ];
  for (const [profile, codes, noted] of BLOCK_CODES) {
    it(`5h-08: ${codes}: G70 to G76 with P and Q, the note for ${noted.join(' ') || 'none of them'}`, () => {
      const got = ['G70', 'G71', 'G72', 'G73', 'G74', 'G75', 'G76'].filter((code) => {
        const d = draftOf(profile, codes, [`${code} P100 Q200`]);
        if (d.notes === undefined) return false;
        expect(d.notes, code).toEqual(kept('P100 Q200'));
        return true;
      });
      expect(got).toEqual(noted);
    });
  }

  it('5h-08: a P that names a block stays one beside a mill G73 (M99 P)', () => {
    const d = draftOf('fanuc-gcode', 'fanuc', ['N10 G73 Z-20. R2. Q5. F100. M99 P10']);
    expect(d.notes).toEqual(kept('P10'));
    expect(d.candidates.some((c) => c.address === 'P')).toBe(false);
  });
});

describe('P3b fix NC: words in least increments (NC-10) and long numbers (CODE-01)', () => {
  it('a peck or a cut depth in least increments is a whole number, never a point', () => {
    const d = draftOf('fanuc-lathe', 'fanuc-lathe', ['N30 G76 P011060 Q100 R0.2', 'N40 G76 X60.64 Z25. P3680 Q1800 F6.']);
    for (const written of ['100', '1800', '3680']) expect(d.candidates.find((x) => x.written === written)?.param.type, written).toBe('integer');
    // The two Q words are read in least increments; the database says so, and the label too.
    for (const written of ['100', '1800']) expect(d.candidates.find((x) => x.written === written)?.param.label, written).toMatch(/least increments, no point/);
    const t = draftToTemplate(d, all(d), META);
    const q = d.candidates.find((x) => x.written === '100')!.param.id;
    const values = { ...Object.fromEntries((t.params ?? []).map((p) => [p.id, String(p.default)])), [q]: '0.1' };
    expect(validateTemplateValues(t, values)[q]?.key).toBe('templates.value.notAnInteger');
  });

  it('a 100,000-digit number with a decimal comma is read in linear time', () => {
    const line = `1 L X${'1'.repeat(100_000)},5`;
    const start = performance.now();
    const d = draftOf('heidenhain-klartext', 'heidenhain', [line]);
    expect(performance.now() - start).toBeLessThan(500);
    expect(d.candidates).toEqual([]);
  });
});

describe('B1 fix NC (NC-06): a count that is a real number', () => {
  const lines = ['5 CYCL DEF 247 DATUM SETTING ~', '  Q339=+4 ;DATUM NUMBER'];
  const q339 = (d: TemplateDraft) => d.candidates.find((c) => c.address === 'Q339')?.param;

  it('offers a count as a whole number, and one marked `decimals` as a number', () => {
    expect(q339(draftOf('heidenhain-klartext', 'heidenhain', lines))).toMatchObject({ type: 'integer' });
    const base = db('heidenhain');
    const real: CodeDb = {
      ...base,
      codes: base.codes.map((e) => ({ ...e, params: e.params?.map((p) => (p.address === 'Q339' ? { ...p, decimals: true } : p)) })),
    };
    expect(q339(templateFromSelection(lines, cpOf('heidenhain-klartext'), real))).toMatchObject({ type: 'number' });
  });
});

describe('v1.2.0 T160: Klartext labels in "from selection"', () => {
  it('a label the selection defines is one parameter, at LBL and at every CALL LBL; LBL 0 is no label', () => {
    const d = draftOf('heidenhain-klartext', 'heidenhain', ['5 CALL LBL 1 REP 2', '6 L Z+100 R0 FMAX', '7 LBL 1', '8 L X+10 R0 FMAX', '9 LBL 0']);
    expect(d.body.split('\n')).toEqual(['{{N}}CALL LBL {{lbl}} REP 2', '{{N}}L Z+100 R0 FMAX', '{{N}}LBL {{lbl}}', '{{N}}L X+10 R0 FMAX', '{{N}}LBL 0']);
    expect(d.references).toEqual([expect.objectContaining({ id: 'lbl', type: 'integer', required: true, min: 1, max: 65535, default: '1' })]);
    expect(d.notes).toBeUndefined();
    // The label number is no candidate, and the REP count stays text.
    expect(d.candidates.some((c) => c.written === '1' || c.written === '2')).toBe(false);
    const t = draftToTemplate(d, new Set(), META);
    expect(problemsOf(t)).toEqual([]);
    const r = renderTemplate(t, { lbl: '7' }, { cp: cpOf('heidenhain-klartext'), prevBlockNumber: 20, numbered: true, sys: { date: '', time: '', file: '', stem: '' } });
    expect(r.ok && r.text.split('\n')).toEqual(['21 CALL LBL 7 REP 2', '22 L Z+100 R0 FMAX', '23 LBL 7', '24 L X+10 R0 FMAX', '25 LBL 0']);
  });

  it('two labels are two parameters; a label behind a block-delete slash is one too', () => {
    const d = draftOf('heidenhain-klartext', 'heidenhain', ['1 LBL 3', '2 / LBL 4', '3 CALL LBL 4', '4 CALL LBL 3']);
    expect(d.body.split('\n')).toEqual(['{{N}}LBL {{lbl}}', '{{N}}/ LBL {{lbl_2}}', '{{N}}CALL LBL {{lbl_2}}', '{{N}}CALL LBL {{lbl}}']);
    expect(d.references?.map((p) => [p.id, p.default])).toEqual([
      ['lbl', '3'],
      ['lbl_2', '4'],
    ]);
  });

  it('leaves as written, and says so: a label name, a call to a label outside the selection, a label a contour list names', () => {
    const named = draftOf('heidenhain-klartext', 'heidenhain', ['1 LBL "CONTOUR"', '2 CALL LBL 5']);
    expect(named.body.split('\n')).toEqual(['{{N}}LBL "CONTOUR"', '{{N}}CALL LBL 5']);
    expect(named.references).toBeUndefined();
    expect(named.notes).toEqual([{ key: 'templates.fromSelection.labelsKept', params: { words: 'LBL "CONTOUR", CALL LBL 5' } }]);
    const contour = draftOf('heidenhain-klartext', 'heidenhain', ['1 CYCL DEF 14.0 CONTOUR', '2 CYCL DEF 14.1 CONTOUR LABEL 1', '3 LBL 1', '4 L X+0 Y+0 RL', '5 LBL 0']);
    expect(contour.body.split('\n')[2]).toBe('{{N}}LBL 1');
    expect(contour.references).toBeUndefined();
    expect(contour.notes).toEqual([{ key: 'templates.fromSelection.labelsKept', params: { words: 'LBL 1' } }]);
  });

  // v1.2.0 WX-NC-1: every number behind `14.1` names a label, however the contour list is spelled.
  const labelsKept = (words: string) => [{ key: 'templates.fromSelection.labelsKept', params: { words } }];
  const CONTOURS = ['4 LBL 1', '5 L X+0 Y+0 RL', '6 LBL 0', '7 LBL 2', '8 L X+5 Y+0 RL', '9 LBL 0', '10 LBL 3', '11 L X+9 RL', '12 LBL 0', '13 LBL 4', '14 L X+20', '15 LBL 0', '16 CALL LBL 4'];

  for (const [list, named] of [
    ['KONTURLABEL1', 'LBL 1'],
    ['KONTURLABEL1/2', 'LBL 1, LBL 2'],
    ['CONTOUR LABEL1 /2', 'LBL 1, LBL 2'],
    ['KONTURLABEL 1/2/3', 'LBL 1, LBL 2, LBL 3'],
  ]) {
    it(`WX-NC-1: a contour list written "${list}" keeps the labels it names`, () => {
      const d = draftOf('heidenhain-klartext', 'heidenhain', ['1 CYCL DEF 14.0 KONTUR', `2 CYCL DEF 14.1 ${list}`, '3 CYCL DEF 22 RAEUMEN', ...CONTOURS]);
      const body = d.body.split('\n');
      const numbers = named.split(', ').map((w) => w.slice(4));
      for (const n of numbers) expect(body).toContain(`{{N}}LBL ${n}`);
      // A label the list does not name (LBL 4 always) is still one parameter, with its CALL LBL.
      const free = ['1', '2', '3', '4'].filter((n) => !numbers.includes(n));
      expect(d.references?.map((p) => p.default)).toEqual(free);
      const last = d.references?.at(-1)?.id;
      expect(body.at(-1)).toBe(`{{N}}CALL LBL {{${last}}}`);
      expect(d.notes).toEqual(labelsKept(named));
    });
  }

  it('WX-NC-1: a label number in a comment behind the contour list is not named by it', () => {
    const d = draftOf('heidenhain-klartext', 'heidenhain', ['1 CYCL DEF 14.1 KONTURLABEL 3 ; LBL 1', '2 LBL 1', '3 L X+0', '4 LBL 0', '5 LBL 3', '6 L X+5', '7 LBL 0']);
    expect(d.body.split('\n')).toEqual(['{{N}}CYCL DEF 14.1 KONTURLABEL 3 ; LBL 1', '{{N}}LBL {{lbl}}', '{{N}}L X+0', '{{N}}LBL 0', '{{N}}LBL 3', '{{N}}L X+5', '{{N}}LBL 0']);
    expect(d.references?.map((p) => [p.id, p.default])).toEqual([['lbl', '1']]);
    expect(d.notes).toEqual(labelsKept('LBL 3'));
  });

  it('WX-NC-1: a contour list that cannot be read keeps every label of the selection', () => {
    for (const list of ['2 CYCL DEF 14.1', '2 CYCL DEF 14.1 KONTURLABEL Q+1']) {
      const d = draftOf('heidenhain-klartext', 'heidenhain', ['1 CYCL DEF 14.0 KONTUR', list, '3 LBL 7', '4 L X+0 RL', '5 LBL 0', '6 CALL LBL 7']);
      expect(d.body.split('\n').slice(2), list).toEqual(['{{N}}LBL 7', '{{N}}L X+0 RL', '{{N}}LBL 0', '{{N}}CALL LBL 7']);
      expect(d.references, list).toBeUndefined();
      expect(d.notes, list).toEqual(labelsKept('LBL 7, CALL LBL 7'));
    }
  });
});

// 5h-09: a partial contour of `CONTOUR DEF` may be a subprogram of the program (`P1 = LBL 1`; TNC 640
// cycles manual 892905-18), so that label is named like one of cycle 14.1 and stays as written.
describe('5h-09: the labels a CONTOUR DEF names', () => {
  const labelsKept = (words: string) => [{ key: 'templates.fromSelection.labelsKept', params: { words } }];
  const klartext = (lines: string[]) => draftOf('heidenhain-klartext', 'heidenhain', lines);
  const SUBS = ['7 LBL 1', '8 L X+0 RL', '9 LBL 0', '10 LBL 2', '11 L X+5', '12 LBL 0', '13 LBL 3', '14 L X+9', '15 LBL 0', '16 CALL LBL 3'];
  const SUBS_BODY = ['{{N}}LBL 1', '{{N}}L X+0 RL', '{{N}}LBL 0', '{{N}}LBL 2', '{{N}}L X+5', '{{N}}LBL 0', '{{N}}LBL {{lbl}}', '{{N}}L X+9', '{{N}}LBL 0', '{{N}}CALL LBL {{lbl}}'];

  for (const statement of [
    ['6 CONTOUR DEF P1 = LBL 1 I2 = LBL 2 DEPTH5'],
    ['6 CONTOUR DEF P1=LBL1 I2=LBL2 DEPTH5'],
    ['6 CONTOUR DEF P1=LBL 1 I2= LBL2'],
    ['6 CONTOUR DEF P1 =LBL1 DEPTH5 I2 = LBL2'],
    ['6 CONTOUR DEF ~', '  P1=LBL1 ~ ; OUTER', '  I2 = LBL2 DEPTH5'],
  ]) {
    it(`keeps the labels of "${statement.join(' ')}"`, () => {
      const d = klartext([...statement, ...SUBS]);
      expect(d.body.split('\n').slice(statement.length)).toEqual(SUBS_BODY);
      expect(d.references?.map((p) => p.default)).toEqual(['3']);
      expect(d.notes).toEqual(labelsKept('LBL 1, LBL 2'));
    });
  }

  it('keeps a label named on a line of the statement when its first line is not selected', () => {
    const d = klartext(['  I2=LBL1', ...SUBS]);
    expect(d.body.split('\n')[1]).toBe('{{N}}LBL 1');
    expect(d.notes).toEqual(labelsKept('LBL 1'));
  });

  it('says so when a contour list names a label outside the selection (CONTOUR DEF and cycle 14.1)', () => {
    for (const line of ['6 CONTOUR DEF P1 = LBL 7 I2 = LBL 8 DEPTH5', '6 CONTOUR DEF P1=LBL7 I2=LBL8', '6 CYCL DEF 14.1 CONTOUR LABEL 7 /8']) {
      const d = klartext([line]);
      expect(d.body, line).toBe(line.replace('6 ', '{{N}}'));
      expect(d.notes, line).toEqual(labelsKept('LBL 7, LBL 8'));
    }
  });

  it('keeps every label where a CONTOUR DEF cannot be read', () => {
    const cases: [string, string][] = [
      ['6 CONTOUR DEF P1 = LBL QS1', 'LBL QS1, LBL 1'],
      ['6 CONTOUR DEF P1=LBL QS1', 'LBL QS1, LBL 1'],
      ['6 CONTOUR DEF P1 = LBL Q5', 'CONTOUR DEF, LBL Q5, LBL 1'],
      ['6 CONTOUR DEF', 'CONTOUR DEF, LBL 1'],
    ];
    for (const [line, words] of cases) {
      const d = klartext([line, '7 LBL 1', '8 L X+0 RL', '9 LBL 0']);
      expect(d.body.split('\n')[1], line).toBe('{{N}}LBL 1');
      expect(d.references, line).toBeUndefined();
      expect(d.notes, line).toEqual(labelsKept(words));
    }
    // Carried on past the end of the selection: what follows may name any label.
    const cut = klartext(['7 LBL 1', '8 L X+0 RL', '9 LBL 0', '10 CONTOUR DEF P1 = "A.H" ~']);
    expect(cut.body.split('\n')[0]).toBe('{{N}}LBL 1');
    expect(cut.notes).toEqual(labelsKept('CONTOUR DEF, LBL 1'));
  });

  it('a program, a string parameter and a label name name no label number; nor do SEL and DECLARE CONTOUR', () => {
    for (const line of [
      '6 CONTOUR DEF P1 = "LBL1.H" I2 = QS2 DEPTH5 I3 "ISLE.H"',
      '6 CONTOUR DEF P1= "POCKET.H"',
      '6 SEL CONTOUR "LBL1"',
      '6 SEL CONTOUR QS5',
      '6 DECLARE CONTOUR QC1 = "LBL1" DEPTH15',
      '6 FN 16: F-PRINT "CONTOUR DEF"',
      '6 * - CONTOUR DEF OUTER POCKET', // a structure block is a heading, not a statement
    ]) {
      const d = klartext([line, '7 LBL 1', '8 L X+0 RL', '9 LBL 0']);
      expect(d.body.split('\n')[1], line).toBe('{{N}}LBL {{lbl}}');
      expect(d.notes, line).toBeUndefined();
    }
    const named = klartext(['6 CONTOUR DEF P1 = LBL "OUTER" I2 = LBL 2', '7 LBL 1', '9 LBL 0', '10 LBL 2', '11 LBL 0']);
    expect(named.body.split('\n')[1]).toBe('{{N}}LBL {{lbl}}');
    expect(named.body.split('\n')[3]).toBe('{{N}}LBL 2');
    expect(named.notes).toEqual(labelsKept('LBL "OUTER", LBL 2'));
  });
});

// TNC 640 Klartext manual 892903-18: the blank form that turns a contour names its subprogram, written
// `LBL1` in the example (p. 93); a jump takes a label number, a name or a string parameter (p. 279).
describe('5h-11 to 5h-13: labels inside a block, and the numbers that count parts', () => {
  const labelsKept = (words: string) => [{ key: 'templates.fromSelection.labelsKept', params: { words } }];
  const klartext = (lines: string[]) => draftOf('heidenhain-klartext', 'heidenhain', lines);
  const SUB = ['7 LBL 1', '8 L Z-5', '9 LBL 0'];

  it.each([
    ['6 BLK FORM ROTATION Z DIM_R LBL 1'],
    ['6 BLK FORM ROTATION Z DIM_R LBL1'],
    ['6 FN 9: IF +Q1 EQU +Q2 GOTO LBL 1'],
    ['6 BLK FORM ROTATION Z DIM_R ~\n  LBL 1'],
  ])('5h-12: keeps the label that "%s" names, and says so', (text) => {
    const lines = text.split('\n');
    const d = klartext([...lines, ...SUB, '10 LBL 2', '11 LBL 0']);
    expect(d.body.split('\n').slice(lines.length)).toEqual(['{{N}}LBL 1', '{{N}}L Z-5', '{{N}}LBL 0', '{{N}}LBL {{lbl}}', '{{N}}LBL 0']);
    expect(d.notes).toEqual(labelsKept('LBL 1'));
  });

  it('5h-12: says so when the label is outside the selection', () => {
    for (const line of ['6 BLK FORM ROTATION Z DIM_D LBL 7', '6 BLK FORM ROTATION Z DIM_D LBL7', '6 FN 10: IF +10 NE -Q5 GOTO LBL 7']) {
      const d = klartext([line, ...SUB]);
      expect(d.body.split('\n')[1], line).toBe('{{N}}LBL {{lbl}}');
      expect(d.notes, line).toEqual(labelsKept('LBL 7'));
    }
  });

  it('5h-12, 5h-13: a label in a parameter keeps every label of the selection', () => {
    for (const [line, word] of [
      ['6 BLK FORM ROTATION Z DIM_D LBL QS3', 'LBL QS3'],
      ['6 CALL LBL QS1', 'CALL LBL QS1'],
      ['6 CALL LBL QS1 REP3', 'CALL LBL QS1'],
      // Written small it is the same label, and it is said once.
      ['6 call lbl qs1', 'CALL LBL QS1'],
      ['6 SEL CONTOUR LBL QS1', 'LBL QS1'],
      ['6 FN 11: IF +Q1 GT +10 GOTO LBL QS5', 'LBL QS5'],
      ['6 BLK FORM ROTATION Z DIM_R LBLQS1', 'LBL QS1'],
      ['6 CALL LBLQS1', 'CALL LBL QS1'],
      ['6 FN 9: IF +Q1 EQU +Q2 GOTO LBLQ1', 'LBL Q1'],
    ]) {
      const d = klartext([line, ...SUB]);
      expect(d.body.split('\n')[1], line).toBe('{{N}}LBL 1');
      expect(d.references, line).toBeUndefined();
      expect(d.notes, line).toEqual(labelsKept(`${word}, LBL 1`));
    }
  });

  it('5h-13: a label name, a text and a comment keep none', () => {
    for (const line of ['6 CALL LBL "A" REP2', '6 FN 9: IF +Q1 EQU +Q2 GOTO LBL "A"', '6 QS1 = "LBL 1"', '6 QS1 = "LBL QS2"', '6 L X+5 ; CALL LBL QS1']) {
      expect(klartext([line, ...SUB]).body.split('\n')[1], line).toBe('{{N}}LBL {{lbl}}');
    }
  });

  it('5h-13: a program name or a path that reads like a label in a parameter keeps none', () => {
    for (const line of ['6 CALL PGM TNC:\\LBLQ1.H', '6 CALL PGM TNC:\\LBL\\LBLQ1\\A.H', '6 CALL PGM LBLQ1', '6 SEL CONTOUR LBLQ1.H']) {
      const d = klartext([line, ...SUB]);
      expect(d.body.split('\n')[1], line).toBe('{{N}}LBL {{lbl}}');
      expect(d.notes, line).toBeUndefined();
    }
  });

  it('5h-12: a label on the next line of the block may be any', () => {
    const d = klartext(['6 BLK FORM ROTATION Z DIM_R LBL ~', '  QS1', ...SUB]);
    expect(d.body.split('\n')[2]).toBe('{{N}}LBL 1');
    expect(d.notes).toEqual(labelsKept('LBL ~, LBL 1'));
  });

  it('5h-11: the number of a contour or a point is no candidate, the values behind it are', () => {
    const cases: [string[], string[]][] = [
      [['6 CONTOUR DEF P1 = LBL 1 I2 = "ISLE.H" DEPTH5 I3 "HOLE.H"'], ['DEPTH=5→depth']],
      [['6 CONTOUR DEF ~', '  P1 = "A.H" ~', '  I2 = QS2 DEPTH5'], ['DEPTH=5→depth']],
      [['  I2 = LBL 2 DEPTH5'], ['DEPTH=5→depth']],
      [['6 PATTERN DEF POS1 (X+25 Y+33.5 Z+0 ) POS2 (X+15 Y+3 Z+0 )'], ['X=+25→x', 'Y=+33.5→y', 'Z=+0→z', 'X=+15→x_2', 'Y=+3→y_2', 'Z=+0→z']],
      [['6 FN 17: SYSWRITE ID50 IDX3 = +1.5'], ['D=50→d', 'DX=3→dx']],
      [['6 CYCL DEF 200 DRILLING ~', '  Q200=2 ~', '  Q201=-15'], ['Q200=2→q200', 'Q201=-15→q201']],
    ];
    for (const [lines, expected] of cases) expect(summary(klartext(lines)), lines[0]).toEqual(expected);
  });
});
