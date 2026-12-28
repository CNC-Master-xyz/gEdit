// The Heidenhain DIN/ISO code database (step D7.4 of docs/planning/more-dialects.md), written ahead
// of its profile: the file is read directly, because it is not registered in `index.ts` yet.
// Facts: docs/planning/syntax/syntax-heidenhain-iso.md, whose document keys the page notes use
// (426 = TNC 426/430, 530a = iTNC 530, 640 = TNC 640 programming, 640z = TNC 640 cycles).
//
// The file extends nothing. On this control most G numbers mean something else than on a Fanuc
// control, and a child of the Klartext file could not renumber its cycles and would bring all its
// blocks and templates along. The cycles both formats share are held to the Klartext file here.
//
// It is code help and classification only: gEdit does not read positions of this format yet, so no
// entry carries a mark that tells a position command how to move, expand or resolve a block.

import { describe, expect, it } from 'vitest';
import raw from '$lib/data/codes/heidenhain-iso.json';
import klartextJson from '$lib/data/codes/heidenhain.json';
import profileJson from '$lib/data/profiles/heidenhain-iso.json';
import { axisWordsOf, frameOf, lookupCode } from '$lib/core/codes/lookup';
import { compileProfile } from '$lib/core/profiles/compile';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { Profile } from '$lib/core/profiles/types';
import { loadCodeDb, type CodeDbProblem } from '$lib/core/codes/load';
import type { CodeEntry, CodeParam } from '$lib/core/codes/types';
import { t } from '$lib/i18n';
import codesSchema from '../../../../schemas/codes.schema.json';
import { testValidator } from '../../../../tests/unit/helpers/jsonSchema';

const problems: CodeDbProblem[] = [];
const db = loadCodeDb(raw, (p) => problems.push(p));
const cp = compileProfile(profileJson as unknown as Profile);
const klartext = loadCodeDb(klartextJson, () => {});
const entry = (code: string): CodeEntry => {
  const found = lookupCode(db, code);
  if (!found) throw new Error(`no entry ${code}`);
  return found;
};
const source = (code: string): CodeEntry => {
  const found = lookupCode(klartext, code);
  if (!found) throw new Error(`no Klartext entry ${code}`);
  return found;
};
const param = (code: string, address: string): CodeParam | undefined => entry(code).params?.find((p) => p.address === address);
const codesWith = (predicate: (e: CodeEntry) => boolean): string[] => db.codes.filter(predicate).map((e) => e.code);
const sorted = (codes: string[]): string[] => [...codes].sort();
const RAW = raw.codes as unknown as Record<string, unknown>[];

/**
 * Same number in both formats (640z: every heading prints "Zyklus n, DIN/ISO: Gn"). 230 and 231 are
 * the older face milling of the iTNC 530 (670388-12 p. 263-268).
 */
const SAME = [200, 201, 202, 203, 204, 205, 206, 207, 208, 209, 220, 221, 224, 225, 230, 231, 232, 233, 240, 241, 247, 251, 252, 253, 254, 256, 257, 258, 262, 263, 264, 265, 267,
  // 5h-31: the contour, gear and interpolation turning cycles (640z 298-324, 376-388, 406-420).
  271, 272, 273, 274, 275, 276, 285, 286, 287, 291, 292,
  // 5h-33: the turning cycles, which the Klartext file has from here (640z 440-571).
  810, 811, 812, 813, 814, 815, 820, 821, 822, 823, 824, 830, 831, 832, 840, 841, 842, 850, 851, 852, 860, 861, 862, 870, 871, 872, 880, 883];
/** The turning cycles: one software version is not all of them, so this file calls no word required. */
const isTurning = (code: string): boolean => /^G8[1-8]\d$/.test(code);
/** SL cycles with a new number: 20 is G120 (640z 273, 276, 277, 283, 284, 289; 426 217-222). */
const MOVED: Record<number, string> = { 20: 'G120', 21: 'G121', 22: 'G122', 23: 'G123', 24: 'G124', 25: 'G125' };
const DERIVED: [string, string][] = [...SAME.map((n): [string, string] => [`G${n}`, `CYCL DEF ${n}`]), ...Object.entries(MOVED).map(([n, g]): [string, string] => [g, `CYCL DEF ${n}`])];

/** The cycles whose words were written by hand from a manual page. */
const BY_HAND = [
  'G55', 'G56', 'G57', 'G58', 'G59', 'G60', 'G74', 'G75', 'G76', 'G77', 'G78', 'G83', 'G84', 'G85', 'G86', 'G39', 'G37', 'G62',
  'G127', 'G128', 'G129', 'G139', 'G210', 'G211', 'G212', 'G213', 'G214', 'G215', 'G270',
  // 5h-06: setting up the turning (640z p.446-466), dressing and grinding (640z p.585-603), G238 and G239 (640z p.422-425).
  'G238', 'G239', 'G800', 'G892',
  'G1000', 'G1002', 'G1010', 'G1015', 'G1030', 'G1032', 'G1033',
  // 5h-31: probing (640z p.631-892) and the camera (640z p.817-824).
  'G400', 'G401', 'G402', 'G403', 'G404', 'G405', 'G408', 'G409', 'G410', 'G411', 'G412', 'G413', 'G414', 'G415', 'G416', 'G417', 'G418',
  'G419', 'G420', 'G421', 'G422', 'G423', 'G424', 'G425', 'G426', 'G427', 'G430', 'G431', 'G440', 'G441', 'G444', 'G450', 'G451', 'G452',
  'G453', 'G460', 'G461', 'G462', 'G463', 'G480', 'G481', 'G482', 'G483', 'G484', 'G485', 'G600', 'G601', 'G1410', 'G1411', 'G1420',
];

/** Words an older generation does not have, so the hover must not call them required. */
const NOT_REQUIRED: Record<string, string[]> = {
  G200: ['Q211'], G202: ['Q336'], G203: ['Q256'], G205: ['Q379'], G208: ['Q342', 'Q351'],
  G233: ['Q367'],
  G262: ['Q512'], G263: ['Q512'], G264: ['Q512'], G267: ['Q512'],
};

/**
 * The words the profile reads as one keyword, beside the path, PLANE, TCPM and stock words: the
 * page that shows each in a block of this format, or, for a word not verified, the page that names it.
 * 620a = TNC 620 (734980-02), 640z 58 = the feed words of the cycles.
 */
const KEYWORDS: Record<string, string> = {
  FMAX: '530a 319', FAUTO: '530b 396, 530c 428, 620a 353, 640 395; 640z 58', FMAXT: '640 570; 620a 522',
  'FUNCTION FEED': '640 367-368', 'FUNCTION DWELL': '640 369', 'FUNCTION COUNT': '640 354',
  'FUNCTION S-PULSE': '640 365-366', 'FUNCTION LIFTOFF': '640 371-372', TCS: '640 371-372',
  'FUNCTION PROG PATH': '640 420, 422', 'SEL CORR-TABLE': '640 351', 'FUNCTION CORRDATA': '640 351',
  'DECLARE CONTOUR': '530a 434, 439',
  'IS UNDEFINED': '640 279', 'IS DEFINED': '640 279', 'SET UNDEFINED': '640 274',
  'CLSD+': '640 183', 'CLSD-': '640 183', FSELECT: '640 186', REF: '426 240; 530a 460',
  // 640 255 shows no whole block, but the spelling %:PGM:, which only this format has.
  PAT: '426 184; 530a 307', PGM: '640 255', TAB: '426 243', CNT: '530a 434, 440',
  // The parts of FUNCTION FEED, FUNCTION S-PULSE and BLK FORM ROTATION, whole: `F-TIME5` is no feed.
  'D-TIME': '640 367', 'F-TIME': '640 367', 'P-TIME': '640 365', DIM_R: '640 95', DIM_D: '640 94', WPL: '640 351',
  // The name of a function behind its number: `D26: TABOPEN`.
  SYSREAD: '620a 259', TABOPEN: '620a 332', TABWRITE: '620a 333', TABREAD: '620a 334',
  // The functions for texts.
  SUBSTR: '530a 555; 640 309-310', TOCHAR: '530a 553-554; 640 309-310', TONUMB: '530a 558; 640 312-313', INSTR: '530a 559; 640 312-313',
  STRLEN: '530a 560-561; 640 314-315', STRCOMP: '530a 560-561; 640 314-315', SYSSTR: '530a 556-557', CFGREAD: '620a 286; 640 317',
  // One formula line for each function.
  SQ: '426 278; 640 302', SQRT: '426 278; 640 302', SIN: '426 278; 640 302', COS: '426 278; 640 302', TAN: '426 278; 640 302', ASIN: '426 278; 640 302', ACOS: '426 278; 640 302',
  ATAN: '426 278; 640 303', LN: '426 278; 640 303', LOG: '426 278; 640 303', EXP: '426 278; 640 303', NEG: '426 278; 640 303', INT: '426 278; 640 303',
  ABS: '426 278; 640 303', FRAC: '426 278; 640 303', SGN: '426 279; 530a 548; 640 303', PI: '426 278; 640 303',
};
const FORMULA = ['SQ', 'SQRT', 'SIN', 'COS', 'TAN', 'ASIN', 'ACOS', 'ATAN', 'LN', 'LOG', 'EXP', 'NEG', 'INT', 'ABS', 'FRAC', 'SGN', 'PI'];

/** Note §4.8: the codes a Fanuc programmer reads wrongly. */
const DIFFERENT = [
  'G5', 'G6', 'G7', 'G10', 'G11', 'G12', 'G13', 'G15', 'G16', 'G20', 'G28', 'G29', 'G30', 'G31', 'G43', 'G44', 'G50', 'G51', 'G53', 'G54', 'G55',
  'G56', 'G57', 'G58', 'G59', 'G60', 'G62', 'G73', 'G74', 'G76', 'G80', 'G83', 'G84', 'G85', 'G86', 'G98', 'G99', 'M6', 'M89', 'M97', 'M98', 'M99',
];

/** Marks that tell a position command how to act on a block: none of them may be in this file. */
const ENTRY_MARKS = [
  'expand', 'dwell', 'pole', 'shift', 'shiftZeroIsNone', 'frameZeroWords', 'frameIdentity', 'frameEmptyCloses', 'frameWithoutValues', 'frameByAxis', 'positionsRotary',
  'usedBy', 'blank', 'flow', 'call', 'orient', 'returnLevel', 'keepsCycle', 'wordsAreData', 'contour',
];
const PARAM_MARKS = [
  'position', 'expandRole', 'lengthAlong', 'inPlane', 'turnsRotary', 'axis', 'twin', 'keepsRotary', 'frameZero', 'frameCloses', 'machineValue', 'toolOffsetValues', 'programNumber', 'signOf', 'arcCount', 'lengthInForce',
];
const SET_MARKS = ['arcDirection', 'compSide', 'cycleReturn', 'planeFromAxisWord'];

describe('the file', () => {
  it('loads without a problem, fits the schema and stands alone', () => {
    expect(problems).toEqual([]);
    expect(db.dialect).toBe('heidenhain-iso');
    expect('extends' in raw).toBe(false);
    const validate = testValidator().compile(codesSchema);
    validate(raw);
    expect(validate.errors ?? []).toEqual([]);
  });

  it('writes the drilling and tapping cycles in the one-line form a manual prints, and says that it is that one (5h-06)', () => {
    // 426 p.164-180: `N70 G200 Q200=2 Q201=-15 … *`; the call in the position block: 426 p.159, 182.
    const own = raw.templates as { id: string; body: string; description: string }[];
    expect(own.map((template) => /G2\d\d/.exec(template.body)?.[0])).toEqual(['G200', 'G201', 'G203', 'G205', 'G206', 'G207', 'G208']);
    for (const template of own) {
      const lines = template.body.split('\n');
      expect(lines, template.id).toHaveLength(2);
      expect(lines[0], template.id).toMatch(/^\{\{N\}\}G2\d\d Q200=.* \*$/);
      expect(lines[1], template.id).toMatch(/^\{\{N\}\}G00 G40 G90 .*M99 \*$/);
      expect(template.description, template.id).toMatch(/TNC 426 and TNC 430/);
      expect(template.description, template.id).toMatch(/not confirmed/);
      expect(template.description, template.id).toMatch(/Before it: the tool call, the spindle on/);
    }
    // 426 p.162, 171, 173, 176, 179: a TNC 426/430 has these four with software 280 474 only.
    const withSoftware = own.filter((template) => /software 280 474 only/.test(template.description)).map((template) => template.id);
    expect(withSoftware).toEqual(['deep-drill', 'tap-floating', 'rigid-tap', 'bore-mill']);
    // 426 p.176, 180.
    expect(own.find((t) => t.id === 'tap-floating')?.description).toContain('M4 for a left-hand one');
    expect(own.find((t) => t.id === 'rigid-tap')?.description).toContain('The spindle stands at the end');
  });

  it('Q208 at 0 is rapid on an old TNC 426 for G203 and the plunging feed for G201 (5h-06)', () => {
    // 426 p.165, 168; 340490-04 p.320-321.
    const own = raw.templates as { id: string; params: { id: string; help?: string }[] }[];
    const help = (id: string) => own.find((t) => t.id === id)?.params.find((p) => p.id === 'q208')?.help;
    expect(help('universal-drill')).toMatch(/^0: at rapid on a TNC 426/);
    expect(help('ream')).toBe('0: the plunging feed Q206.');
  });

  it('names each code once, with a label and a help text, and waits for the review of the owner', () => {
    expect(new Set(db.codes.map((e) => e.code)).size).toBe(db.codes.length);
    for (const e of db.codes) {
      expect(e.label.length, e.code).toBeGreaterThan(0);
      expect((e.description ?? '').length, e.code).toBeGreaterThan(0);
      expect(e.review, e.code).toBe('pending');
    }
  });

  it('marks what no manual page settles as not verified', () => {
    // D25 stands in one comparison table (640 570);
    // 640 150 names the polar approach forms and shows no block of them in this format. The last
    // four are named in a DIN/ISO manual and shown in no block of this format (pages in KEYWORDS).
    expect(codesWith((e) => e.verify === true)).toEqual([
      'D25', 'APPR PLT', 'APPR PLN', 'APPR PCT', 'APPR PLCT', 'DEP PLCT',
      'FMAXT', 'FUNCTION PROG PATH', 'SEL CORR-TABLE', 'FUNCTION CORRDATA',
    ]);
  });

  it('gives every group a name the hover can show', () => {
    for (const e of db.codes) {
      expect(e.group, e.code).toBeDefined();
      expect(t(`assistant.group.${e.group}`), `${e.code} ${e.group}`).not.toBe(`assistant.group.${e.group}`);
    }
  });

  it('writes its help in the words of this format, and claims nothing for a control without a manual', () => {
    const texts = [
      ...db.codes.flatMap((e) => [[e.code, e.label], [e.code, e.description ?? ''], ...(e.params ?? []).map((p) => [`${e.code} ${p.address}`, p.label])]),
      ...Object.entries(db.addresses).flatMap(([k, a]) => [[k, a.label], [k, a.description ?? '']]),
    ];
    for (const [where, text] of texts) {
      expect(text, where).not.toMatch(/CYCL (DEF|CALL)|TOOL CALL|sub-block|\bLBL\b|\bCC\b|\bcycles? \d|\bR[LR0]\b(?! )|TNC ?7\b/);
    }
  });

  it('has no entry for a word that is an address here, so G98 L is not read as a second code', () => {
    for (const code of ['L', 'T', '%', 'G21', 'G92', 'G94', 'G95', 'G96', 'G97', 'D17', 'G226']) expect(lookupCode(db, code), code).toBeNull();
    for (const address of ['L', 'T', '%', '#', 'I', 'J', 'K', 'H', 'P', 'Q', 'QS', 'DL', 'DR', 'LA', 'SPA', 'P1X']) expect(db.addresses[address], address).toBeDefined();
  });
});

describe('cycles taken over from the Klartext file', () => {
  it.each(DERIVED)('%s has the words of %s', (code, from) => {
    const own = entry(code);
    const src = source(from);
    expect(own.group).toBe(src.group);
    expect(own.sets?.cycle).toBe(src.sets?.cycle);
    expect([own.tapping, own.pitchFeed]).toEqual([src.tapping, src.pitchFeed]);
    const words = (e: CodeEntry) => (e.params ?? []).map((p) => [p.address, p.unit, p.min, p.max]);
    expect(words(own)).toEqual(words(src));
    expect(words(own).length).toBeGreaterThan(0);
    const freed = (src.params ?? []).filter((p) => p.required && !param(code, p.address)?.required).map((p) => p.address);
    if (isTurning(code)) expect((own.params ?? []).filter((p) => p.required)).toEqual([]);
    else expect(sorted(freed)).toEqual(NOT_REQUIRED[code] ?? []);
    const added = (own.params ?? []).filter((p) => p.required && !src.params?.find((s) => s.address === p.address)?.required);
    expect(added).toEqual([]);
  });

  it('takes every Klartext cycle from 200 up, and the ones written by hand are these', () => {
    const numbers = klartext.codes.flatMap((e) => /^CYCL DEF (\d+)$/.exec(e.code)?.[1] ?? []).map(Number);
    const described = numbers.filter((n) => n >= 200 && (n === 247 || (source(`CYCL DEF ${n}`).params?.length ?? 0) > 0));
    expect(described.sort((a, b) => a - b)).toEqual(SAME);
    const derived = new Set(DERIVED.map(([g]) => g));
    const others = codesWith((e) => e.group === 'cycle' && /^G\d/.test(e.code) && !derived.has(e.code) && (e.params?.length ?? 0) > 0);
    expect(sorted(others)).toEqual(sorted(BY_HAND));
  });

  it('says of the contour, gear and interpolation cycles what the Klartext file says (5h-31)', () => {
    for (const n of [271, 272, 273, 274, 275, 276, 285, 286, 287, 291, 292]) {
      expect(entry(`G${n}`).label, `G${n}`).toBe(source(`CYCL DEF ${n}`).label);
      expect(entry(`G${n}`).description, `G${n}`).not.toMatch(/no help for its words/);
    }
    // 640z 298-313: the contour of this format comes from G37 or %:CNT:.
    expect(entry('G292').description).toContain('G37 or %:CNT:');
    // 5h-39, 640z 313, 317: the OCM cycles name CONTOUR DEF and cycle 14, which is G37 here.
    for (const n of [271, 272, 273, 274]) expect(entry(`G${n}`).description, `G${n}`).toMatch(/CONTOUR DEF or G37/);
    // 640z 377, 386: what the first word chooses.
    expect(param('G291', 'Q560')?.label).toMatch(/0 off, 1 on/);
    expect(param('G292', 'Q560')?.label).toMatch(/0 mills .*1 turns/);
    expect(['min', 'max'].map((key) => param('G292', 'Q546')?.[key as 'min' | 'max'])).toEqual([3, 4]);
  });

  it('G271 and G285 act at their definition, as their own pages say (640z 315, 406)', () => {
    // The table on p.897 marks G271, and G270 too, as called; the page of each cycle says otherwise.
    for (const code of ['G270', 'G271', 'G285']) {
      expect(entry(code).actsAtDefinition, code).toBe(true);
      expect(entry(code).description, code).toMatch(/acts from its definition on and is never called/);
    }
    for (const n of [271, 285]) expect(source(`CYCL DEF ${n}`).actsAtDefinition, `${n}`).toBe(true);
  });

  it('has no entry that stands for the axis scaling of cycle 26, which this format does not have', () => {
    // 640z 237: the heading of cycle 26 names no DIN/ISO code, as the ones around it do.
    expect(codesWith((e) => e.group === 'scaling')).toEqual(['G72']);
  });
});

describe('what the marks may say', () => {
  it('carries no mark a position command acts on', () => {
    for (const e of RAW) {
      for (const mark of ENTRY_MARKS) expect(e, `${e.code}`).not.toHaveProperty(mark);
      for (const mark of SET_MARKS) expect((e.sets ?? {}) as object, `${e.code} sets`).not.toHaveProperty(mark);
      for (const p of (e.params ?? []) as object[]) for (const mark of PARAM_MARKS) expect(p, `${e.code} params`).not.toHaveProperty(mark);
    }
  });

  it('ends a frame with PLANE RESET only; the codes that open one end it by a value', () => {
    expect(codesWith((e) => frameOf(e) === 'close')).toEqual(['PLANE RESET']);
    expect(codesWith((e) => frameOf(e) === 'open' && !e.code.startsWith('PLANE'))).toEqual(['G28', 'G72', 'G73', 'G80']);
  });

  it('knows which words are no feed, no speed and no tool call', () => {
    // 426 254: G04 F is a time. 426 246: G72 F a factor. 640 231: M103 F a percentage. 426 255: G36 S an angle.
    expect(entry('G04').fNotFeed).toBe(true);
    expect(param('G4', 'F')?.unit).toBe('dwell');
    for (const code of ['G72', 'M103', 'M128', 'M140', 'G80']) expect(entry(code).ownWords, code).toEqual(['F']);
    expect(entry('G36').ownWords).toEqual(['S']);
    // 426 96, 104, 256: the T of G99, G51 and G62 changes no tool.
    for (const code of ['G99', 'G51', 'G62']) expect(entry(code).ownWords, code).toContain('T');
    // 640 158, 159: the feed of a chamfer or a rounding counts for its block only.
    // 530a 304: so does the feed of G79:G01.
    expect(codesWith((e) => e.blockFeed === true)).toEqual(['G24', 'G25', 'G79']);
  });

  it('keeps speed and feed of a tap together', () => {
    // 426 175 (G84), 178 (G85), 176 (G206), 179 (G207); 640z 141 (G209).
    expect(codesWith((e) => e.tapping === true)).toEqual(['G84', 'G85', 'G206', 'G207', 'G209']);
    // 426 181: G86 cuts a thread, it does not tap. 640z 556-567: Q472 of the turned threads is the pitch.
    expect(codesWith((e) => e.pitchFeed === true)).toEqual(['G84', 'G85', 'G86', 'G206', 'G207', 'G209', 'G830', 'G831', 'G832']);
  });

  it('tells the cycles that wait for a call from the calls and from those that act at once', () => {
    // 530a 300-304; 640z 254, 257, 260: G220, G221 and G224 run the last cycle themselves.
    expect(codesWith((e) => e.sets?.cycle === 'call')).toEqual(['G79', 'G220', 'G221', 'G224', 'M99']);
    expect(codesWith((e) => e.sets?.cycle === 'call-modal')).toEqual(['M89']);
    for (const code of ['G4', 'G28', 'G36', 'G37', 'G53', 'G54', 'G55', 'G62', 'G72', 'G73', 'G80', 'G120', 'G247', 'G270', 'G271', 'G285', 'G400', 'G431', 'G480']) expect(entry(code).sets?.cycle, code).toBeUndefined();
    for (const code of ['G39', 'G56', 'G60', 'G74', 'G77', 'G83', 'G84', 'G85', 'G86', 'G121', 'G125', 'G127', 'G200', 'G230', 'G272']) expect(entry(code).sets?.cycle, code).toBe('define');
  });
});

describe('codes that mean something else than on a Fanuc control', () => {
  it.each(DIFFERENT)('%s has an entry', (code) => {
    expect(entry(code).label.length).toBeGreaterThan(0);
  });

  it('G53 to G59 are no work offsets', () => {
    // 426 240-243 (G53, G54), 640m 177 (G55), 426 209-212 (G56 to G59).
    expect(codesWith((e) => e.group === 'offset')).toEqual(['G53', 'G54', 'G247']);
    expect(axisWordsOf(entry('G53'))).toBeNull();
    expect(axisWordsOf(entry('G54'))).toBe('data');
    for (const code of ['G55', 'G56', 'G57', 'G58', 'G59']) expect(entry(code).group, code).toBe('cycle');
    // 426 139: machine coordinates are M91 and M92.
    expect(codesWith((e) => axisWordsOf(e) === 'machine')).toEqual(['M91', 'M92']);
  });

  it('G28 mirrors, G72 scales, G73 turns and G80 tilts', () => {
    // 426 244, 246, 245, 247-251. G73 cancels the radius compensation (426 245, 530a 468).
    expect(['G28', 'G72', 'G73', 'G80'].map((c) => entry(c).group)).toEqual(['mirror', 'scaling', 'rotation', 'tilt']);
    expect([entry('G73').sets, entry('G80').sets]).toEqual([{ radiusComp: 'off' }, undefined]);
  });

  it('G43 and G44 are radius compensation, and there is no length offset code', () => {
    // 426 107.
    for (const code of ['G41', 'G42', 'G43', 'G44']) expect(entry(code).sets, code).toEqual({ radiusComp: 'on' });
    expect(entry('G40').sets).toEqual({ radiusComp: 'off' });
    expect(codesWith((e) => e.sets?.lengthComp !== undefined)).toEqual([]);
  });

  it('G70 and G71 are the units, G98 a label and G99 a tool definition', () => {
    // 426 388; 426 258; 426 96.
    expect(codesWith((e) => e.sets?.units !== undefined)).toEqual(['G70', 'G71']);
    expect([entry('G70').sets?.units, entry('G71').sets?.units]).toEqual(['inch', 'mm']);
    expect([entry('G98').group, entry('G99').group]).toEqual(['subprogram', 'tool']);
    expect([entry('G98').modal, entry('G99').modal]).toEqual([undefined, undefined]);
  });

  it('M98 and M99 are no subprogram codes', () => {
    // 426 146 (M98), 159 (M99).
    expect(entry('M98').group).toBe('program');
    expect(entry('M99').group).toBe('cycle');
  });
});

describe('the keywords of the profile', () => {
  const keywords: string[] = profileJson.syntax.keywords;

  it('describes each of them', () => {
    expect(keywords.filter((keyword) => lookupCode(db, keyword) === null)).toEqual([]);
  });

  it('has no BLK FORM alone: the box is written with G30 and G31', () => {
    // 640 93, 96. Only BLK FORM CYLINDER (640 94) and BLK FORM ROTATION (640 95) stand in a block.
    expect(keywords.filter((keyword) => keyword.startsWith('BLK FORM'))).toEqual(['BLK FORM CYLINDER', 'BLK FORM ROTATION']);
    expect(lookupCode(db, 'BLK FORM')).toBeNull();
  });

  it('says of FAUTO which manuals name it, and that none prints a block with it', () => {
    expect(entry('FAUTO').verify).toBeUndefined();
    expect(entry('FAUTO').description).toContain('The manuals of the iTNC 530, TNC 620 and TNC 640 name the word for this format; none of them prints an example block.');
  });

  it('reads the direction of FUNCTION LIFTOFF as data, not as a target', () => {
    // 640 371: the X, Y and Z of the block are the parts of a vector.
    expect(axisWordsOf(entry('FUNCTION LIFTOFF'))).toBe('data');
  });

  it('says how many M codes a block may have on the two generations', () => {
    // 640 224: four. 530e 296-297: two. The profile, and so Check Program, counts to four; the
    // machine setting "M functions in one block" makes it two.
    expect(profileJson.syntax.maxMCodes).toBe(4);
    expect(db.addresses.M.description).toMatch(/TNC 640 takes up to four .* the iTNC 530 only two/);
  });

  it('knows a manual page for each of the words added for it', () => {
    expect(codesWith((e) => e.code in KEYWORDS).sort()).toEqual(Object.keys(KEYWORDS).sort());
    for (const keyword of Object.keys(KEYWORDS)) expect(keywords, keyword).toContain(keyword);
  });

  it('says of a formula function that it stands in a formula only', () => {
    for (const code of FORMULA) {
      expect(entry(code).group, code).toBe('parameter');
      expect(entry(code).description, code).toContain(`Used only in a formula, such as Q1 = ${code}`);
    }
  });

  it('takes none of them for a move, a cycle or a code that stays in force', () => {
    // A cycle group would count as a defined cycle: `G79 PAT` calls one, it defines none.
    for (const code of Object.keys(KEYWORDS)) {
      expect([entry(code).sets, entry(code).modal], code).toEqual([undefined, undefined]);
      expect(entry(code).group, code).not.toBe('cycle');
    }
    // 640 367: F-TIME is a time, no feed. It is a word of its own, so the block has no F.
    const words = tokenizeLine('N10 FUNCTION FEED DWELL D-TIME0.5 F-TIME5 *', cp).tokens.filter((t) => t.kind === 'keyword').map((t) => t.address);
    expect(words).toEqual(['FUNCTION FEED DWELL', 'D-TIME', 'F-TIME']);
  });
});

describe('groups and modality', () => {
  it('moves: what stays in force and what counts for its block', () => {
    // 640 587, where a star marks the blockwise codes; 426 388.
    for (const code of ['G0', 'G1', 'G2', 'G3', 'G5', 'G6', 'G10', 'G11', 'G12', 'G13', 'G15', 'G16']) {
      expect([entry(code).group, entry(code).modal], code).toEqual(['motion', true]);
    }
    for (const code of ['G4', 'G7', 'G24', 'G25', 'G26', 'G27', 'G29', 'G39', 'G51', 'G79', 'G98', 'G99']) expect(entry(code).modal, code).toBeUndefined();
    // 426 94, 131: G00 and G10 are the rapid moves.
    expect(codesWith((e) => e.sets?.motion === 'rapid')).toEqual(['G0', 'G10']);
  });

  it('the tool axis stands for the working plane', () => {
    // 640 587-592.
    expect(['G17', 'G18', 'G19'].map((c) => entry(c).sets?.plane)).toEqual(['XY', 'ZX', 'YZ']);
    // 426 388: the fourth axis as the tool axis; no page says which plane is left.
    expect([entry('G20').group, entry('G20').sets]).toEqual(['plane', undefined]);
  });

  it('dimensions, spindle, feed mode and tool centre point', () => {
    expect([entry('G90').sets?.distance, entry('G91').sets?.distance]).toEqual(['absolute', 'incremental']);
    expect(codesWith((e) => e.sets?.spindle === 'on')).toEqual(['M3', 'M4', 'M13', 'M14']);
    expect(codesWith((e) => e.sets?.spindle === 'off')).toEqual(['M5']);
    // 640 232; 426 147.
    expect([entry('M136').sets?.feedUnit, entry('M137').sets?.feedUnit]).toEqual(['per-rev', 'per-minute']);
    // 640 406-409, 415-420.
    expect(codesWith((e) => e.sets?.tcp !== undefined)).toEqual(['M128', 'M129', 'FUNCTION TCPM', 'FUNCTION RESET TCPM']);
    // 426 139: M91 and M92 count for their block.
    expect([entry('M91').modal, entry('M92').modal]).toEqual([undefined, undefined]);
  });
});

describe('5h-06: turning, dressing and grinding cycles', () => {
  const TURNING = [
    'G810', 'G811', 'G812', 'G813', 'G814', 'G815', 'G820', 'G821', 'G822', 'G823', 'G824', 'G830', 'G831', 'G832', 'G840', 'G841',
    'G842', 'G850', 'G851', 'G852', 'G860', 'G861', 'G862', 'G870', 'G871', 'G872', 'G880', 'G883',
  ];

  it('the turning cycles wait for a call, as the table of all cycles says (640z p.898)', () => {
    for (const code of TURNING) {
      expect(entry(code).sets, code).toEqual({ cycle: 'define' });
      expect(entry(code).actsAtDefinition, code).toBeUndefined();
      expect(entry(code).description, code).toMatch(/runs at the next G79, M99 or M89/);
    }
  });

  it('these run where they are defined (640z p.897-901)', () => {
    for (const code of [
      'G239', 'G600', 'G601', 'G800', 'G801', 'G1000', 'G1001', 'G1002', 'G1010', 'G1015', 'G1030', 'G1032', 'G1033',
    ]) {
      expect(entry(code).actsAtDefinition, code).toBe(true);
      expect(entry(code).sets, code).toBeUndefined();
    }
    // Of 892 only the table p.898 says it; the chapter p.464 and the list p.64 do not. So it is not marked, and the text says so.
    expect(entry('G892').actsAtDefinition).toBeUndefined();
    expect(entry('G892').sets).toBeUndefined();
    expect(entry('G892').description).toContain('its own chapter says nothing about it');
    // p.423 calls 238 CALL-active, p.897 DEF-active: the text says so and the mark stays as it was.
    expect(entry('G238')).toMatchObject({ sets: { cycle: 'define' }, description: expect.stringContaining('Two pages of the manual disagree') });
  });

  it('the pitch of a turned thread is no feed, the feeds of the other cycles are', () => {
    for (const code of ['G830', 'G831', 'G832']) {
      expect(param(code, 'Q472'), code).toBeDefined();
      expect(param(code, 'Q472')?.unit, code).not.toBe('feed');
      expect((entry(code).params ?? []).filter((p) => p.unit === 'feed'), code).toEqual([]);
    }
    for (const code of ['G810', 'G842', 'G862', 'G880']) for (const address of ['Q478', 'Q505']) expect(param(code, address)?.unit, `${code} ${address}`).toBe('feed');
  });

  it('calls no word required: one software version is not all of them', () => {
    for (const code of [...TURNING, 'G800', 'G892', 'G1000', 'G1010']) expect((entry(code).params ?? []).filter((p) => p.required), code).toEqual([]);
  });

  it('names what has to stand before a turning cycle', () => {
    // iTNC 530 DIN/ISO p.435: %:CNT chooses the program with the contour; SEL CONTOUR is the Klartext word.
    for (const code of ['G810', 'G815', 'G820', 'G830', 'G840', 'G850', 'G860', 'G870', 'G883']) expect(entry(code).description, code).toContain('comes from G37 or %:CNT:');
    expect(db.codes.filter((e) => /SEL CONTOUR/.test(e.description ?? '')).map((e) => e.code)).toEqual([]);
    // 640z p.446, 451, 459, 564, 570.
    expect(entry('G800').description).toMatch(/with 0, M144, M128 or FUNCTION TCPM has to be on before it/);
    expect(entry('G880').description).toContain('FUNCTION MODE MILL');
    expect(entry('G883').description).toContain('FUNCTION TCPM with REFPNT TIP-CENTER');
    expect(entry('G830').description).toMatch(/runs on behind the contour by Q466/);
  });

  it('a plus in Q1011 turns the dresser the opposite way to the wheel (640z p.593)', () => {
    for (const code of ['G1010', 'G1015']) expect(param(code, 'Q1011')?.label, code).toMatch(/plus turns the opposite way to the wheel, minus the same way/);
  });

  it('says what a zero or a minus one stands for in the grinding cycles', () => {
    expect(param('G1002', 'Q1005')).toMatchObject({ min: 0, max: 1 });
    expect(param('G1030', 'Q1006')).toBeDefined();
    for (const code of ['G1010', 'G1015', 'G1032', 'G1033']) expect(param(code, 'Q330'), code).toMatchObject({ min: -1, decimals: true });
  });
});
describe('5h-06: cycle 209 in DIN/ISO', () => {
  it('takes the way back of a chip break as a factor of the pitch, not as a distance (892905-18 p. 141-144)', () => {
    for (const e of [entry('G209'), source('CYCL DEF 209')]) expect(e.params?.find((p) => p.address === 'Q256')?.label).toMatch(/factor of the pitch and not a distance/);
  });
});

describe('5h-31: the probing cycles', () => {
  const PROBING = db.codes.filter((e) => /^G(4\d\d|14\d\d|60[01])$/.test(e.code) && (e.params?.length ?? 0) > 0);
  const label = (code: string, address: string): string => param(code, address)?.label ?? '';

  it('run where they are written, and call no word required (640z p.615, 900-901)', () => {
    for (const e of PROBING) {
      expect(e.actsAtDefinition, e.code).toBe(true);
      expect(e.sets, e.code).toBeUndefined();
      expect(e.description, e.code).toContain('It runs where it is written and is never called.');
      expect((e.params ?? []).filter((p) => p.required), e.code).toEqual([]);
    }
  });

  it('rotation: say what turns, and where the angle goes (640z p.631-667)', () => {
    for (const code of ['G401', 'G402']) expect(label(code, 'Q402'), code).toMatch(/0 it is set as the basic rotation, 1 the rotary table turns/);
    expect(label('G403', 'Q312')).toMatch(/4 A, 5 B, 6 C/);
    // p.667: a line above 0 is written and does not become active.
    expect(param('G404', 'Q305')).toMatchObject({ min: -1, max: 99999 });
    expect(label('G404', 'Q305')).toMatch(/1 and up into that line without making it active/);
    // p.634, 638, 643: the plane has a third point and so one choice more for the datum, and no offset of the table.
    expect([param('G1410', 'Q1120')?.max, param('G1411', 'Q1120')?.max, param('G1420', 'Q1120')?.max]).toEqual([3, 3, 4]);
    expect([param('G1410', 'Q1121')?.max, param('G1411', 'Q1121')?.max, param('G1420', 'Q1121')?.max]).toEqual([2, 2, 1]);
    // p.645: the 4xx cycles do not work in a tilted plane, the 14xx do. p.661-662: when 403 leaves Q305 alone.
    for (const code of ['G400', 'G401', 'G402', 'G403', 'G404', 'G405']) expect(entry(code).description, code).toContain('does not work in a tilted plane');
    expect(entry('G403').description).toContain('With Q312 at 4 to 6 the offset goes into the active line of the preset table, whatever Q305 says');
    // p.615: these three may run with a datum shift and a rotation in force, the 4xx cycles may not.
    expect(entry('G1410').description).toContain('G28 and G72 have to be off');
    // 5h-39: p. 615 names all five for the cycles 400 to 499; p. 786 says which of them G444 stops at.
    expect(entry('G444').description).toMatch(/G53, G54, G28, G72 and G73 have to be off, .*only G28 and G72 stop the program/);
    expect(entry('G400').description).toContain('G53, G54, G28, G72 and G73 have to be off');
  });

  it('datum: say which table takes it, and when it becomes active (640z p.672-724)', () => {
    const DATUM = PROBING.filter((e) => /^G4(0[89]|1\d)$/.test(e.code));
    expect(DATUM.map((e) => e.code)).toEqual(['G408', 'G409', 'G410', 'G411', 'G412', 'G413', 'G414', 'G415', 'G416', 'G417', 'G418', 'G419']);
    for (const e of DATUM) {
      expect(label(e.code, 'Q303'), e.code).toMatch(/0 datum table, 1 preset table, in machine coordinates/);
      expect(param(e.code, 'Q305'), e.code).toMatchObject({ min: 0, max: 9999 });
      expect(label(e.code, 'Q305'), e.code).toMatch(/copies the active preset into line 0 and makes that one active/);
      expect(e.description, e.code).toContain('needs G247');
      // p.725: 0 sets the datum with Q303 at 0 too; TNC 620 (1096886-12 p.332): with any value of Q303.
      expect(label(e.code, 'Q305'), e.code).toContain('0 sets the datum at once, whatever Q303 says');
      expect(e.description, e.code).toContain('With Q305 at 0 the datum is active at once, with Q303 at 1 also when it goes into the active line of the preset table.');
      // p.672 lets a rotation (G73) stay on, the page of each cycle does not: the text leaves the question open.
      expect(e.description, e.code).not.toContain('G73');
    }
    // p.719, 723: the slot and the ridge have no -1, and only the slot has the way between its two points.
    expect([param('G408', 'Q303')?.min, param('G409', 'Q303')?.min, param('G410', 'Q303')?.min]).toEqual([0, 0, -1]);
    expect([param('G408', 'Q301')?.max, param('G409', 'Q301')]).toEqual([1, undefined]);
    // p.707, 714: one axis only, so no second new value.
    for (const code of ['G417', 'G419']) expect([param(code, 'Q333') !== undefined, param(code, 'Q331'), param(code, 'Q381')], code).toEqual([true, undefined, undefined]);
  });

  it('measuring: set no datum, and say what is done to the tool in Q330 (640z p.730-783)', () => {
    const MEASURE = PROBING.filter((e) => /^G4(2\d|3[01])$/.test(e.code));
    expect(MEASURE.map((e) => e.code)).toEqual(['G420', 'G421', 'G422', 'G423', 'G424', 'G425', 'G426', 'G427', 'G430', 'G431']);
    for (const e of MEASURE) {
      expect(e.description, e.code).toContain('It sets no datum.');
      expect([param(e.code, 'Q303'), param(e.code, 'Q305')], e.code).toEqual([undefined, undefined]);
    }
    // p.739, 781: the angle and the plane know no tool; p.775: the hole circle corrects none.
    const withTool = MEASURE.filter((e) => param(e.code, 'Q330'));
    expect(withTool.map((e) => e.code)).toEqual(['G421', 'G422', 'G423', 'G424', 'G425', 'G426', 'G427', 'G430']);
    for (const e of withTool) {
      expect(param(e.code, 'Q330'), e.code).toMatchObject({ min: 0, max: 32767.9, decimals: true });
      expect(e.description, e.code).toMatch(e.code === 'G430' ? /corrects no tool/ : /corrected|corrects its radius/);
    }
    // p.765: along the probe axis it is the length that is corrected.
    expect(entry('G427').description).toContain('its radius with Q272 at 1 or 2 and its length with Q272 at 3');
    // p.745, 750, 773: only these three measure a turning tool too.
    expect(MEASURE.filter((e) => param(e.code, 'Q498')).map((e) => e.code)).toEqual(['G421', 'G422', 'G427']);
    // p.762, 766: the slot starts in plus, the ridge in minus.
    expect(entry('G425').description).toContain('first point is always probed in the plus direction');
    expect(entry('G426').description).toContain('first point is always probed in the minus direction');
  });

  it('calibration: say where the probe has to stand, and what is written into the tables (640z p.784-805, 872-894)', () => {
    // p.789-790: it moves nothing and holds until the end of the program.
    expect(entry('G441').description).toMatch(/no axis moves\. The settings hold until M2, M30 or the end of the program/);
    expect(param('G441', 'Q396')).toMatchObject({ unit: 'feed', min: 0 });
    // p.791-805: the calibration starts from where the probe stands.
    expect(entry('G460').description).toContain('over the middle of the sphere');
    expect(entry('G461').description).toContain('machine table is Z0');
    expect(entry('G462').description).toContain('in the middle of the ring at the height to measure at');
    expect(entry('G463').description).toContain('over the middle of the pin');
    // p.795-797 prints 9.9999 for the ring and p.798-800 99.9999 for the pin: no upper limit for the ring until that is settled.
    expect([param('G462', 'Q407')?.max, param('G463', 'Q407')?.max]).toEqual([undefined, 99.9999]);
    // p.800-805 describes 0, though its range begins at 1.
    expect(param('G460', 'Q455')).toMatchObject({ min: 0, max: 30 });
    // p.804-805: a basic rotation, not the angle of the first point as in 462 and 463.
    expect([label('G460', 'Q380'), label('G462', 'Q380')]).toEqual([label('G451', 'Q380'), label('G463', 'Q380')]);
    expect(label('G460', 'Q380')).toContain('Basic rotation');
    // p.785-787: the normal of a face has a sign, and the tolerance is a text.
    for (const q of ['Q581', 'Q582', 'Q583']) expect(param('G444', q), q).toMatchObject({ min: -10, max: 10, decimals: true });
    expect(label('G444', 'QS400')).toContain('as text');
    // 5h-39: p. 624 (a target with ?), p. 733-734 (limits of 0, corrections add up), p. 803, p. 835.
    for (const code of ['G1410', 'G1411', 'G1420']) expect(label(code, 'Q1125'), code).toMatch(/with a \? target 1 and 2 do nothing/);
    for (const code of ['G421', 'G422', 'G423', 'G424', 'G425', 'G426', 'G427', 'G430']) {
      expect(entry(code).description, code).toContain('Limits of 0 switch the tolerance check off.');
      // p. 769: 430 checks for breakage only.
      expect((entry(code).description ?? '').includes('adds its deviation to the value in the tool table'), code).toBe(code !== 'G430');
    }
    expect(label('G460', 'Q455')).toContain('writes over the table');
    expect(label('G450', 'QS409')).toContain('the average');
  });

  it('tool measuring: say which value is written, and which one locks the tool (640z p.880-891, 340590-11 p.313-317)', () => {
    for (const [code, delta] of [['G481', 'DL'], ['G482', 'DR'], ['G483', 'DL and DR']]) {
      expect(label(code, 'Q340'), code).toContain(`set ${delta} to 0, 1 write the deviation as ${delta} and lock the tool`);
      expect(param(code, 'Q340'), code).toMatchObject({ min: 0, max: 2 });
      expect(entry(code).description, code).toContain('Q199 tells the state: 0 good, 1 worn, 2 broken');
      expect(param(code, 'Q341'), code).toMatchObject({ min: 0, max: 1 });
    }
    // p.881, 885, 889 (340590-11 p.299, 316): where Q199 is read, breakage does not stop the program.
    for (const code of ['G481', 'G482', 'G483', 'G485']) expect(entry(code).description, code).toMatch(/where it does not, the program has to read Q199 and stop by itself/);
    // 340590-11 p.317: a turning tool has two lengths, and the third choice locks the tool too.
    expect(label('G485', 'Q340')).toMatch(/2 change no length but lock such a tool/);
    // Only the iTNC 530 describes 440 (606420-01 p.453-455), only the measuring manual 485.
    expect(entry('G440').description).toContain('Described for the iTNC 530');
    expect(entry('G485').description).toContain('from software 34059x-11 on');
  });

  it('kinematics: say what changes the machine, and that the datum has to be set anew (640z p.834-870)', () => {
    for (const code of ['G450', 'G451', 'G452']) expect(entry(code).description, code).toMatch(/set (it|the datum) anew/i);
    // p.845, 867: with Q431 at 0 or 2 the datum lies in the sphere before the cycle.
    for (const code of ['G451', 'G453']) expect(entry(code).description, code).toMatch(/centre of the sphere before it, unless Q431 at 1 or 3/);
    for (const code of ['G451', 'G452', 'G453']) {
      expect(entry(code).description, code).toContain('The rotary axes turn by themselves.');
      expect(entry(code).description, code).toContain('G53, G54, G28, G72, G73 and M128 have to be off');
      expect(param(code, 'Q253'), code).toMatchObject({ unit: 'feed', min: 0.0001 });
      expect(param(code, 'Q408'), code).toMatchObject({ min: 0 });
    }
    // p.837-870: only 451 and 453 have a mode and a choice for the datum; 453 can only check, compensate or clear.
    expect([param('G451', 'Q406')?.max, param('G452', 'Q406'), param('G453', 'Q406')?.min, param('G453', 'Q406')?.max]).toEqual([3, undefined, -1, 1]);
    expect([param('G451', 'Q431')?.max, param('G452', 'Q431'), param('G453', 'Q431')?.max]).toEqual([3, undefined, 3]);
    // p.837-862: each rotary axis has a start, an end, an angle of rest and a number of positions, 0 leaves it out.
    for (const code of ['G451', 'G452']) for (const q of ['Q414', 'Q418', 'Q422']) expect(param(code, q), `${code} ${q}`).toMatchObject({ min: 0, max: 12 });
    // p.862-870: 453 takes the positions from the machine builder.
    expect(param('G453', 'Q411')).toBeUndefined();
  });

  it('camera: only G600 moves the spindle, and only G601 leaves the cover open (640z p.817-826)', () => {
    expect(entry('G600').description).toContain('The spindle moves by itself');
    expect(param('G600', 'Q616')).toMatchObject({ unit: 'feed', min: 0.001 });
    expect([param('G600', 'Q613'), param('G601', 'Q613')?.max, param('G601', 'Q616')]).toEqual([undefined, 1, undefined]);
    for (const code of ['G600', 'G601']) {
      expect(label(code, 'QS600'), code).toContain('as text');
      expect(param(code, 'Q617'), code).toMatchObject({ min: 0, max: 200 });
    }
  });
});
