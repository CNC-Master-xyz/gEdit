// The Heidenhain DIN/ISO profile (step D7.4 of docs/planning/more-dialects.md). Facts:
// docs/planning/syntax/syntax-heidenhain-iso.md.
//
// What is held here decides what a machinist sees first:
//
//   1. **Which file is one?** The first line, `%NAME G71 *`, decides alone; `.i` and the words of
//      the language help a piece of a program. No Fanuc, Siemens, Okuma or Klartext line does.
//   2. **What does T mean?** A tool change, but not in a block with G99, G51, G62 or M124.
//   3. **What is `%`?** The program at the start and the end, a call inside, a remainder in a formula.
//   4. **Where does a cycle definition end?** One line, lines with `~`, or plain `Q200=2` lines: the
//      manuals do not settle the file form, so all three are read.

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import profileSchema from '../../../../schemas/profile.schema.json';
import machinesSchema from '../../../../schemas/machines.schema.json';
import profileJson from '$lib/data/profiles/heidenhain-iso.json';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_SOURCES } from '$lib/data/profiles';
import { lookupWord } from '$lib/core/codes/lookup';
import { modalGroupsOf, resolveCodeDbs } from '$lib/core/codes/resolve';
import { noMachine } from '$lib/core/machines/effective';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { LineState } from '$lib/core/nc/types';
import { compileProfile } from '$lib/core/profiles/compile';
import { CERTAIN_WEIGHT, DECISIVE_WEIGHT, detectProfile, detectResult, detectScores, MAX_SNIFF_LINES } from '$lib/core/profiles/detect';
import { OutlineIndex } from '$lib/core/profiles/outline';
import { resolveProfiles } from '$lib/core/profiles/resolve';
import { validateProfile } from '$lib/core/profiles/validate';
import type { CompiledProfile } from '$lib/core/profiles/types';
import { removeComments } from '$lib/core/transforms/removeComments';
import { removeSpaces } from '$lib/core/transforms/removeSpaces';
import { renumber } from '$lib/core/transforms/renumber';
import { listFixtures, openFixture } from '../../../../tests/unit/helpers/fixtures';
import { testValidator } from '../../../../tests/unit/helpers/jsonSchema';

const ID = 'heidenhain-iso';
const FANUC = 'fanuc-gcode';
/** The weight of the first line: more than a full page of any other rule (`DECISIVE_WEIGHT` in detect.ts). */
const HEADER = 200_000;
const OWN = ['i01-plate.i', 'i02-inch.i', 'i03-older-cycles.i'].map((name) => `nc/heidenhain-iso/${name}`);

const codeProblems: string[] = [];
const DB = resolveCodeDbs(BUILTIN_CODE_DB_JSON, (dialect, p) => codeProblems.push(`${dialect} ${p.path}: ${p.message}`))[ID];
const RESOLVED = resolveProfiles(BUILTIN_PROFILE_SOURCES);
const PROFILES: CompiledProfile[] = RESOLVED.resolved.map((entry) => {
  const checked = validateProfile(entry.profile);
  if (!checked.ok) throw new Error(checked.errors.join('; '));
  return compileProfile(checked.profile);
});
const compiled = (id: string): CompiledProfile => {
  const found = PROFILES.find((cp) => cp.profile.id === id);
  if (!found) throw new Error(`no profile ${id}`);
  return found;
};
const own = compiled(ID);
const others = PROFILES.filter((cp) => cp !== own);

const read = (rel: string): string => {
  const opened = openFixture(rel);
  if (opened.refused !== null) throw new Error(`${rel} was refused: ${opened.refused}`);
  return opened.text;
};
const score = (cp: CompiledProfile, text: string, path: string | null = null): number => detectScores([cp], path, text)[0];
const scoresOf = (text: string, path: string | null = null): Record<string, number> =>
  Object.fromEntries(detectScores(PROFILES, path, text).map((value, i) => [PROFILES[i].profile.id, value]));
const pick = (text: string, path: string | null = null): string => detectProfile(PROFILES, path, text, FANUC);
/** The rules of this profile that are worth more than a plain numbered block, and match `line`. */
const strong = (line: string): number[] => own.re.detectContent.filter((rule) => rule.weight > 1 && rule.re.test(line.trim())).map((rule) => rule.weight);
/** A program without its first and its last block. */
const inside = (text: string): string => text.split('\n').slice(1).filter((line) => !/^N9{6}/.test(line)).join('\n');

/** `line kind text` (and the tool) of every outline row. */
const rows = (lines: string[]): string[] => {
  const index = new OutlineIndex(own);
  index.reset(lines);
  return index
    .items()
    .flatMap((item) => [item, ...(item.children ?? [])])
    .map((item) => `${item.line} ${item.kind}${item.tool === undefined ? '' : ` [${item.tool}]`} ${item.text}`);
};
const tools = (...lines: string[]): (string | undefined)[] => {
  const index = new OutlineIndex(own);
  index.reset(lines);
  return index.items().flatMap((item) => [item, ...(item.children ?? [])]).filter((item) => item.kind === 'tool').map((item) => item.tool);
};
const kinds = (line: string, prev?: LineState): string[] =>
  tokenizeLine(line, own, prev).tokens.filter((token) => token.kind !== 'whitespace').map((token) => `${token.kind}:${token.text}`);

const TEMPLATES = join(process.cwd(), 'tests/fixtures/templates');
/** The rendered text of every template fixture of the other dialects: more programs in their own words. */
const templateTexts = (): [string, string][] =>
  readdirSync(TEMPLATES, { withFileTypes: true })
    .filter((dir) => dir.isDirectory() && dir.name !== ID)
    .flatMap((dir) =>
      readdirSync(join(TEMPLATES, dir.name))
        .filter((name) => name.endsWith('.json'))
        .map((name): [string, string] => {
          const { expected } = JSON.parse(readFileSync(join(TEMPLATES, dir.name, name), 'utf8')) as { expected?: unknown };
          return [`${dir.name}/${name}`, Array.isArray(expected) ? expected.join('\n') : String(expected ?? '')];
        }),
    );
const foreignTexts = (): [string, string][] => [
  ...listFixtures('nc')
    .filter((rel) => !rel.startsWith('nc/heidenhain-iso/'))
    .flatMap((rel): [string, string][] => {
      const opened = openFixture(rel);
      return opened.refused === null ? [[rel, opened.text]] : [];
    }),
  ...templateTexts(),
];

describe('the profile file', () => {
  it('stands alone, validates and fits the schema', () => {
    expect(RESOLVED.problems).toEqual([]);
    expect(codeProblems).toEqual([]);
    expect(PROFILES).toHaveLength(11);
    const checked = validateProfile(profileJson, { modalGroups: modalGroupsOf(BUILTIN_CODE_DB_JSON, ID) });
    expect(checked.ok ? [] : checked.errors).toEqual([]);
    const ajv = testValidator();
    ajv.addSchema(machinesSchema);
    const schema = ajv.compile(profileSchema);
    expect(schema(profileJson) ? [] : schema.errors).toEqual([]);
    expect(own.profile.extends).toBeUndefined();
    expect([own.profile.name, own.profile.shortName, own.profile.codes, own.profile.machineType, own.profile.grammar]).toEqual(['Heidenhain DIN/ISO', 'TNC DIN/ISO', ID, 'mill', ID]);
  });

  it('has a grammar and a short label of its own', () => {
    expect(others.map((cp) => cp.profile.grammar)).not.toContain(own.profile.grammar);
    expect(others.map((cp) => cp.profile.shortName)).not.toContain(own.profile.shortName);
  });

  it('says that positions are not read, and that no blank may be taken out', () => {
    expect(own.profile.syntax.positionsUnread).toBe(true);
    expect(own.profile.syntax.removeSpaces).toBe('refuse');
    expect(removeSpaces.available?.(own)).toMatchObject({ key: 'ncCleanup.removeSpaces.refused' });
  });

  it('knows every long address the code file has', () => {
    const listed = new Set((own.profile.syntax.longAddresses ?? []).map((name) => name.toUpperCase()));
    const known = Object.keys(DB.addresses).filter((name) => /^[A-Z][A-Z0-9]+$/.test(name) && !/^Q[LRS]$/.test(name));
    const params = DB.codes.flatMap((entry) => (entry.params ?? []).map((param) => param.address)).filter((name) => /^[A-Z][A-Z0-9]+$/.test(name) && !/^Q[LRS]?\d*$/.test(name));
    expect(known.length).toBeGreaterThan(25);
    expect([...new Set([...known, ...params])].filter((name) => !listed.has(name))).toEqual([]);
    // Q parameters are variables, not long addresses.
    expect([...listed].filter((name) => /^Q/.test(name))).toEqual([]);
  });

  it('knows every word of the code file that is written with letters', () => {
    const words = new Set([...(own.profile.syntax.keywords ?? []), ...(own.profile.syntax.longAddresses ?? [])]);
    expect(DB.codes.map((entry) => entry.code).filter((code) => !/^[GMD]\d+$/.test(code) && !words.has(code))).toEqual([]);
  });
});

describe('which programs open with it', () => {
  it('scores its own fixtures by the first line, whatever the file is called', () => {
    for (const rel of OWN) {
      const text = read(rel);
      const scores = scoresOf(text);
      expect(scores[ID], rel).toBeGreaterThan(HEADER);
      for (const cp of others) expect(scores[cp.profile.id], `${rel} as ${cp.profile.id}`).toBeLessThan(100);
      for (const path of [null, '/work/p.i', '/work/p.nc', '/work/p.h', '/work/p.min', '/work/p.mpf']) expect(pick(text, path), `${rel} ${path}`).toBe(ID);
      expect(detectResult(PROFILES, null, text, FANUC)).toMatchObject({ certain: true, uncertain: false });
    }
  });

  it('holds the scores the report states', () => {
    const table = Object.fromEntries(OWN.map((rel) => [rel, scoresOf(read(rel))]));
    expect(table).toMatchSnapshot();
  });

  it('finds a piece of a program without its first line', () => {
    for (const rel of OWN) {
      const text = inside(read(rel));
      expect(strong(text.split('\n')[0])).toEqual([]);
      for (const path of [null, '/work/p.i']) {
        const found = detectResult(PROFILES, path, text, FANUC);
        expect(found, `${rel} ${path}`).toMatchObject({ id: ID, uncertain: false });
        expect(found.familyMargin, rel).toBeGreaterThan(20);
      }
    }
    // The last block alone decides too: it holds the program name and the unit.
    expect(pick('N10 G90 X+0 *\nN99999999 %PLATE G71 *')).toBe(ID);
  });

  it('takes the header in each form, and no other % line', () => {
    for (const line of ['%PLATE G71 *', '%PLATE G70*', '% PLATE-7 G71 *', '%7 G71', '%PLATE G71 G50 *', '%PLATE G71 * ;NOTE', 'N10 %PLATE G71 *']) expect(strong(line), line).toContain(HEADER);
    for (const line of ['%', '%PM', '%1', '%PLATE', '%_N_PLATE_MPF', '%_N_PLATE G71', '$PLATE.MIN%', '%PLATEG71*', '%PLATE G17', '%PLATE G710', '%(PLATE) G71', ';%PLATE G71 *', 'O1000 (%PLATE G71)']) {
      expect(strong(line), line).toEqual([]);
    }
  });

  it('counts the words of the language, and nothing inside a comment, a bracket or a string', () => {
    for (const [line, weight] of [
      ['N170 G98 L4 *', 20],
      ['G98 L "SLOT"', 20],
      ['N95 D00 Q8 P01 +12,5 *', 20],
      ['N97 D09 P01 +Q8 P02 +0 P03 4 *', 20],
      ['N160 G200 DRILLING Q200=2 Q201=-24 *', 20],
      ['T4 G17 S6200', 5],
      ['N60 X+10 *', 3],
      ['N60 *', 3],
    ] as const) {
      expect(Math.max(...strong(line)), line).toBe(weight);
    }
    for (const line of ['N10 G0 X0 ;G98 L4', '(G98 L4)', '(G200 Q200=2)', 'MSG("T4 G17 S900")', 'N10 G0 X0 (END *)', 'D11 P1.5', 'G43 H1 D9']) expect(strong(line), line).toEqual([]);
  });

  it('leaves every program of the other dialects to them: no rule of weight matches one line', () => {
    const texts = foreignTexts();
    expect(texts.length).toBeGreaterThan(200);
    const hits: string[] = [];
    for (const [name, text] of texts) {
      for (const line of text.split('\n')) for (const weight of strong(line)) hits.push(`${name}: ${weight} ${line}`);
      const before = detectProfile(others, null, text, FANUC);
      if (pick(text) !== before) hits.push(`${name}: opens as ${pick(text)}, was ${before}`);
      // `.i` alone turns no whole program that says what it is; a template is a few blocks.
      if (!name.startsWith('nc/')) continue;
      const named = detectResult(others, null, text, FANUC);
      if (named.certain && pick(text, '/work/p.i') !== before) hits.push(`${name}.i: opens as ${pick(text, '/work/p.i')}, was ${before}`);
    }
    expect(hits).toEqual([]);
  });

  it('is not turned by one G98 L2 in a Fanuc drilling pattern', () => {
    const fanuc = ['%', 'O1200 (PLATE)', 'N10 G17 G40 G49 G80 G90', 'N20 T1 M6', 'N30 G54 G0 X0. Y0. S2000 M3', 'N40 G43 H1 Z50.', 'N50 G98 G81 X1. Y1. Z-5. R2. F100.', 'N60 G98 L2 X5.', 'N70 G80', 'N80 M30', '%'].join('\n');
    expect(strong('N60 G98 L2 X5.')).toEqual([20]);
    expect(pick(fanuc)).toBe(FANUC);
    // Without the program number the piece says nothing certain; the block that looks like a label decides then.
    expect(pick(fanuc, '/work/p.i')).toBe(FANUC);
  });

  it('keeps its header against polar arcs that look like the Okuma work coordinate system', () => {
    const arcs = (n: number, words: string): string => ['%RING G71 *', 'N10 I+0 J+0 *', ...Array.from({ length: n }, (_, i) => `N${(i + 2) * 10} ${words} *`)].join('\n');
    // As the control writes them, with a sign, they are no Okuma line at all.
    expect(score(compiled('okuma-osp'), arcs(100, 'G15 H+30'))).toBeLessThan(300);
    expect(pick(arcs(300, 'G15 H+30'))).toBe(ID);
    // Without a sign they are certain Okuma syntax, 400 points each: the first line still decides.
    for (const count of [14, 50, 500]) {
      for (const words of ['G15 H30', 'G16 H30', 'G15 H30 Z100 H0']) expect(pick(arcs(count, words), '/work/ring.min'), `${count} ${words}`).toBe(ID);
    }
    // So does the last block alone, when it is among the lines that are read.
    const body = arcs(50, 'G15 H30').split('\n').slice(1);
    expect(pick([...body, 'N99999999 %RING G71 *'].join('\n'))).toBe(ID);
    // The known limit: a piece with neither block opens as Okuma from the first such arc on.
    expect(pick(arcs(1, 'G15 H30').split('\n').slice(1).join('\n'))).toMatch(/^okuma/);
    expect(pick(body.join('\n'))).toMatch(/^okuma/);
  });

  it('has a first line that a full page of any rule of another dialect cannot outweigh', () => {
    const strongest = Math.max(...others.flatMap((cp) => cp.re.detectContent.map((rule) => rule.weight)).filter((weight) => weight < DECISIVE_WEIGHT));
    expect(strongest * MAX_SNIFF_LINES).toBeLessThan(HEADER);
    // The headers of the others are vetoes here, so none of them has to be outweighed.
    for (const header of ['0 BEGIN PGM A MM', '%_N_A_MPF', '$A.MIN%']) expect(score(own, `%A G71 *\n${header}`), header).toBe(0);
  });

  it('steps back for a program that states another dialect, even as .i', () => {
    const vetoed = ['O1000\nN10 G90', '#101=5\nN10 G90', '0 BEGIN PGM A MM\n1 L X+0', '%_N_A_MPF\nN10 G90', '$A.MIN%\nN10 G90'];
    for (const text of vetoed) expect(score(own, text, '/work/p.i'), text).toBe(0);
    expect(own.re.detectVetoes).toHaveLength(vetoed.length);
    for (const rel of OWN) for (const line of read(rel).split('\n')) expect(own.re.detectVetoes.some((re) => re.test(line)), line).toBe(false);
  });

  it('loses a tie: plain numbered blocks open as before', () => {
    expect(own.profile.detect.priority).toBe(-1);
    expect(pick('N10 G90 G0 X0 Y0\nN20 G1 X5 F100')).toBe(FANUC);
    expect(own.profile.detect.content.filter((rule) => rule.weight >= CERTAIN_WEIGHT).length).toBe(5);
  });
});

describe('the words', () => {
  it.each(OWN)('tokenizes %s without an unknown code, word or character', (rel) => {
    const unknown: string[] = [];
    let state: LineState | undefined;
    read(rel).split('\n').forEach((line, i) => {
      const result = tokenizeLine(line, own, state);
      state = result.state;
      // The P words of a cycle and of a Q parameter function are parameters of that code.
      const params = new Set(result.tokens.flatMap((token) => (token.kind === 'word' ? (lookupWord(DB, token)?.entry?.params ?? []) : [])).map((param) => param.address));
      for (const token of result.tokens) {
        const looked = !params.has(token.address ?? '') && (token.kind === 'word' && (token.address ?? '') !== '') || token.kind === 'keyword';
        if (token.kind === 'unknown' || (looked && (lookupWord(DB, token)?.unknown ?? false))) unknown.push(`${i + 1}: ${token.text}`);
      }
    });
    expect(unknown).toEqual([]);
  });

  it('reads the token lines of tests/fixtures/tokens as written there', () => {
    const golden = JSON.parse(readFileSync(join(process.cwd(), 'tests/fixtures/tokens/heidenhain-iso.json'), 'utf8')) as { line: string; prev?: LineState; tokens: { kind: string; text: string; address?: string; valueText?: string; incremental?: boolean }[]; state?: LineState }[];
    expect(golden.length).toBeGreaterThanOrEqual(60);
    for (const entry of golden) {
      const { tokens, state } = tokenizeLine(entry.line, own, entry.prev);
      const got = tokens.filter((token) => token.kind !== 'whitespace').map(({ kind, text, address, valueText, incremental }) => ({ kind, text, ...(address === undefined ? {} : { address }), ...(valueText === undefined ? {} : { valueText }), ...(incremental ? { incremental } : {}) }));
      expect(got, entry.line).toEqual(entry.tokens);
      expect(state, entry.line).toEqual(entry.state ?? { continuation: false });
    }
  });

  it('takes SQ for the square only where no digit stands directly behind it', () => {
    // 640 302, 304: `Q15 = SQ 5`, with a blank. 640 271, 330: a Q parameter stands directly behind any address.
    expect(kinds('N10 Q3 = SQRT ( SQ Q1 + SQ 5 ) *').filter((token) => /^(word|keyword)/.test(token))).toEqual(['keyword:SQRT', 'keyword:SQ', 'keyword:SQ 5']);
    expect(kinds('N10 T4 G17 SQ5 *')).toContain('word:SQ5');
  });

  it('reads the lines the reader is held to in both languages', () => {
    // `reader-tokens.json` is what the crate's lexer is tested with too, on this profile.
    const { lines } = JSON.parse(readFileSync(join(process.cwd(), 'tests/fixtures/heidenhain-iso/reader-tokens.json'), 'utf8')) as { lines: { line: string; tokens: string[] }[] };
    const different = lines.filter(({ line, tokens }) => {
      const got = tokenizeLine(line, own).tokens.filter((token) => token.kind !== 'whitespace').map((token) => `${token.kind}:${token.text}${token.kind === 'word' ? `|${token.address ?? ''}|${token.valueText ?? ''}${token.incremental === true ? '|+I' : ''}` : ''}`);
      return JSON.stringify(got) !== JSON.stringify(tokens);
    });
    expect(lines.length).toBeGreaterThan(50);
    expect(different.map(({ line }) => line)).toEqual([]);
  });

  it('reads the comma and the point as the decimal mark, and small letters as capitals', () => {
    expect(kinds('n10 g01 x+10,5 y-.5 *')).toEqual(['blockNumber:n10', 'word:g01', 'word:x+10,5', 'word:y-.5', 'operator:*']);
  });

  it('takes ( ) as the brackets of a formula: Remove Comments leaves them', () => {
    const lines = ['N10 Q1 = (Q2 + 3) * 2 ;SUM', 'N20 * - ROUGHING', 'N30 G01 X+5 *'];
    const out = removeComments.run(lines, { cp: own, codes: DB, options: { deleteEmptyLines: false }, firstLine: 1, machine: noMachine(own.profile) }).lines;
    expect(out[0].trimEnd()).toBe('N10 Q1 = (Q2 + 3) * 2');
    expect(out[2]).toBe('N30 G01 X+5 *');
  });
});

describe('a cycle definition in the three forms a file may have', () => {
  const words = (lines: string[]): string[] => {
    let state: LineState | undefined;
    return lines.flatMap((line) => {
      const result = tokenizeLine(line, own, state);
      state = result.state;
      return result.tokens.filter((token) => ['variable', 'word', 'text'].includes(token.kind)).map((token) => token.text);
    });
  };
  const values = ['Q200', '2', 'Q201', '-24'];

  it('gives the same words for one line, for lines with ~ and for plain lines', () => {
    expect(words(['N10 G200 DRILLING Q200=2 Q201=-24 *'])).toEqual(['G200', 'DRILLING', ...values]);
    expect(words(['N10 G200 DRILLING ~', 'Q200=2 ;CLEARANCE ~', 'Q201=-24 ;DEPTH'])).toEqual(['G200', 'DRILLING', ...values]);
    expect(words(['N10 G200 DRILLING', 'Q200=2 ;CLEARANCE', 'Q201=-24 ;DEPTH'])).toEqual(['G200', 'DRILLING', ...values]);
  });

  it('knows a plain Q line as part of the block before it, and an assignment with a number as its own block', () => {
    const joined = own.re.continuationStart!;
    for (const line of ['Q200=2 ;CLEARANCE', '  Q201 = -24', 'QS5="A"']) expect(joined.test(line), line).toBe(true);
    for (const line of ['N20 Q1 = +5 *', 'N20 G79 *', 'X+10 Y+5 *', '%PLATE G71 *', ';Q200=2']) expect(joined.test(line), line).toBe(false);
    expect(tokenizeLine('N10 G200 DRILLING ~', own).state).toEqual({ continuation: true });
  });
});

describe('the program map', () => {
  it('lists the parts of the milling fixture', () => {
    expect(rows(read(OWN[0]).split('\n'))).toEqual([
      '1 program %PLATE_I01 G71',
      '2 comment WRITTEN FOR GEDIT - SYNTHETIC TEST PROGRAM, NOT FOR A MACHINE',
      '3 section STOCK AND TOOLS',
      '11 section OUTER CONTOUR IN THREE PASSES',
      '12 tool [1] T1 — OUTER CONTOUR IN THREE PASSES',
      '16 label G98 L1',
      '30 subprogram-call L1,2',
      '32 section RING POCKET, POLAR',
      '41 section THE SAME CENTRE WITH X AND Y',
      '47 label G98 L2',
      '49 section HOLES',
      '50 tool [2] T2 — HOLES',
      '74 section A SECOND PART WITH THE DATUM SHIFTED',
      '76 subprogram-call %SUB_I01',
      '78 subprogram-call L3,0',
      '79 end M2',
      '80 label G98 L3',
      '84 end N99999999',
    ]);
  });

  it('reads a blank behind the % of the first block, of the last one and of a call', () => {
    // No manual prints the blank. Detection takes such a first block, so the rest has to read it too.
    const lines = ['% PLATE G71 *', 'N10 % SUB *', 'N20 Q1 = Q2 % 7 *', 'N99999999 % PLATE G71 *'];
    expect(pick(lines.join('\n'))).toBe(ID);
    expect(rows(lines)).toEqual(['1 program % PLATE G71', '2 subprogram-call % SUB', '4 end N99999999']);
    const numbered = renumber.run(lines, { cp: own, codes: DB, options: { start: 1, step: 1 }, firstLine: 1, machine: noMachine(own.profile) }).lines;
    expect(numbered).toEqual(['% PLATE G71 *', 'N1 % SUB *', 'N2 Q1 = Q2 % 7 *', 'N99999999 % PLATE G71 *']);
  });

  it('tells a call from the program itself, a remainder and a table', () => {
    expect(rows(['N10 %SUB_7 *', 'N20%200*', 'N30 %:PGM: "TNC:\\SUB1.I" *', 'N40 %<>% *', '/N50 %SUB *'])).toHaveLength(5);
    expect(rows(['N10 Q1 = Q2 %7 *', 'N20 %:TAB: "ZERO.D" *', 'N30 %:PAT: "HOLES.PNT" *', 'N40 G99 T1 L+4,5 R+5 *', 'N50 G98 L0 *'])).toEqual([]);
    expect(rows(['N10 G98 L "SLOT" *', 'N20 L "SLOT",2 *', 'N30 G38 *', 'N40 M0 *', 'N50 M30 *'])).toEqual([
      '1 label G98 L "SLOT"', '2 subprogram-call L "SLOT",2', '3 stop G38', '4 stop M0', '5 end M30',
    ]);
  });

  it('takes no stop and no end from a string, a path or a name', () => {
    expect(rows(['N10 QS1 = "M0 T5 M30" *', 'N20 D26 TNC:\\D\\M1.TAB *', 'N30 G60 P01 M30.I *', 'N40 D16 P01 TNC:\\M0.A *'])).toEqual([]);
    expect(rows(['N10 QS1 = "A" M0 *', 'N20G00Z+250M01*', '/N30 M30 *'])).toEqual(['1 stop M0', '2 stop M01', '3 end M30']);
  });

  it('names a call by a parameter and a program chosen without quotes', () => {
    // 530c 264-265: a label in a Q or QS parameter; 530a 319: a blank in front of a folder of a path.
    expect(rows(['N10 LQ5,0 *', 'N20 L QS5,0 *', 'N30 %:PGM: SUB1.I *', 'N40 %..\\DIR \\SUB.H *'])).toEqual([
      '1 subprogram-call LQ5,0', '2 subprogram-call L QS5,0', '3 subprogram-call %:PGM: SUB1.I', '4 subprogram-call %..\\DIR \\SUB.H',
    ]);
  });

  it('finds the program name and the end by the first and the last block', () => {
    const start = own.re.programStart[0];
    expect(start.exec('%PLATE_7 G70 *')?.groups?.name).toBe('PLATE_7');
    expect(start.test('N10 %SUB G71 *')).toBe(false);
    for (const line of ['N99999999 %PLATE G71 *', 'N99999999 PLATE G71 *', 'N999999 %PLATE G71 *']) expect(own.re.programEnd.some((re) => re.test(line)), line).toBe(true);
    for (const line of ['N9999990 X+1 *', 'N99999998 M2 *', 'N99999 X+0 *']) expect(own.re.programEnd.some((re) => re.test(line)), line).toBe(false);
  });
});

describe('the tool list', () => {
  it('changes the tool at the T word: a number, a name or a Q parameter', () => {
    expect(tools('N10 T4 G17 S6200 *', 'N20 T5.1 G17 S900*', 'N30 T "MILL_10" G17 S400 *', 'N40T7G17*', 'N50 T0 *')).toEqual(['4', '5.1', '"MILL_10"', '7', '0']);
    expect(tools('N10 TQ5 G17 *', 'N20 T QS3 G17 *')).toHaveLength(2);
  });

  it('is not changed by the T of a definition, a preselection, a tolerance or a point filter', () => {
    expect(tools('N10 G99 T1 L+50 R+5 *', 'N20 G51 T7 *', 'N30 G62 T0,03 *', 'N40 X+5 M124 T0,01 *')).toEqual([]);
  });

  it('is not changed by a T inside a name, a path or a comment', () => {
    expect(tools('N10 G01 X+5 ;T4', '%PLATE_T7 G71 *', 'N20 %SUB-T5 *', 'N99999999 PLATE-T7 G71 *', 'N30 %:PGM: "TNC:\\T5.I" *', 'N40 D16 P01 TNC:\\T5.A *', 'N50 PLANE SPATIAL SPA+0 SPB+0 SPC+0 TURN *')).toEqual([]);
  });

  it('is changed by a call behind the skip mark, and by `TOOL CALL`', () => {
    expect(tools('/T5 G17 S500 *', 'N3/T6 G17 S500 *', 'N4 / T7 *', '/N5 T8 *')).toEqual(['5', '6', '7', '8']);
    // 640 497, 500: turning mode.
    expect(tools('N10 TOOL CALL "ROUGH" *', 'N20 TOOL CALL 7 *')).toEqual(['"ROUGH"', '7']);
  });

  it('is not changed by the names of files and PLC operands without quotes', () => {
    const blocks = JSON.parse(read('heidenhain-iso/name-forms.json')).forms as { block: string; name?: string }[];
    expect(tools(...blocks.filter((form) => form.name !== undefined).map((form, at) => `N${at + 1} ${form.block} *`))).toEqual([]);
  });

  it('loads no tool by G51: it only gets the next one ready, and every call writes its own T', () => {
    // 426 104; 640 130. `toolCall.next` is for a control whose next change needs no T of its own.
    expect(own.re.toolNext).toBeUndefined();
    expect(tools('N10 T4 G17 S900 *', 'N20 G51 T7 *', 'N30 G17 S1200 *')).toEqual(['4']);
  });
});

describe('renumbering', () => {
  const run = (lines: string[]): string[] =>
    renumber.run(lines, { cp: own, codes: DB, options: { start: 10, step: 10 }, firstLine: 1, machine: noMachine(own.profile) }).lines;

  it('keeps the first line and both forms of the last block', () => {
    for (const last of ['N99999999 %PLATE G71 *', 'N99999999 PLATE G71 *', 'N999999 %PLATE G71 *']) {
      expect(run(['%PLATE G71 *', 'N5 G90 *', 'N7 %SUB *', 'N9 M2 *', last])).toEqual(['%PLATE G71 *', 'N10 G90 *', 'N20 %SUB *', 'N30 M2 *', last]);
    }
  });

  it('gives the lines of a cycle definition no number, and leaves the label a jump names', () => {
    expect(run(['N1 G200 DRILLING', 'Q200=2 ;CLEARANCE', 'Q201=-24 ;DEPTH', 'N2 G200 DRILLING ~', 'Q200=2 ~', 'Q201=-24', 'N3 D09 P01 +Q1 P02 +0 P03 4 *', 'N4 L4,3 *'])).toEqual([
      'N10 G200 DRILLING', 'Q200=2 ;CLEARANCE', 'Q201=-24 ;DEPTH', 'N20 G200 DRILLING ~', 'Q200=2 ~', 'Q201=-24', 'N30 D09 P01 +Q1 P02 +0 P03 4 *', 'N40 L4,3 *',
    ]);
  });
});

describe('long lines', () => {
  it('are read in time proportional to their length', () => {
    const shapes = [(n: number) => 'N1' + ' '.repeat(n) + 'x', (n: number) => 'G98 L'.repeat(n / 5), (n: number) => 'T'.repeat(n), (n: number) => 'D9P0'.repeat(n / 4), (n: number) => 'G200 '.repeat(n / 5), (n: number) => `%${'A'.repeat(n)}`, (n: number) => `N1 G200 ${'AB '.repeat(n / 3)}`];
    const patterns = [...own.re.detectContent.map((rule) => rule.re), ...own.re.detectVetoes, own.re.toolTrigger, own.re.tool, ...own.re.outline.map((rule) => rule.re)];
    for (const make of shapes) {
      const line = make(20000);
      for (const re of patterns) {
        const started = performance.now();
        re.test(line);
        expect(performance.now() - started, `${re.source} on ${line.slice(0, 12)}`).toBeLessThan(400);
      }
    }
  });
});
