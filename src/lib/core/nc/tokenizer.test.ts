// The NC tokenizer (plan §7.4, WP3.2).
//
// The goldens in `tests/fixtures/tokens/<profileId>.json` are the contract the Rust crate
// (`lex.rs`) has to reproduce: one entry per line, the tokens without the whitespace ones,
// and each entry compared on the fields it lists. Everything below the goldens is about a
// rule that is easier to read as a sentence than as a fixture line.
//
// Every line in the goldens is synthetic: it was written for gEdit from the lexical rules
// in `docs/planning/syntax/syntax-fanuc.md` §3, `syntax-heidenhain.md` §3, and for the
// turning dialects `syntax-okuma.md` §3 and `syntax-sinumerik.md` §3; none of it was
// copied from a control manual or from a customer program.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import fanucJson from '$lib/data/profiles/fanuc-gcode.json';
import heidenhainJson from '$lib/data/profiles/heidenhain-klartext.json';
import okumaJson from '$lib/data/profiles/okuma-osp.json';
import sinumerikJson from '$lib/data/profiles/sinumerik.json';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { compileProfile } from '$lib/core/profiles/compile';
import type { CompiledProfile, Profile } from '$lib/core/profiles/types';
import { blockNumberOf, tokenizeLine } from './tokenizer';
import type { LineState, NcToken } from './types';
import { OutlineIndex } from '$lib/core/profiles/outline';
import { expectWithin, fastest } from '../../../../tests/unit/helpers/budget';

const fanuc = compileProfile(fanucJson as unknown as Profile);
const klartext = compileProfile(heidenhainJson as unknown as Profile);
const okuma = compileProfile(okumaJson as unknown as Profile);
const sinumerik = compileProfile(sinumerikJson as unknown as Profile);
// The lathe is a child profile (AD-16), so it is compiled from the **resolved** list:
// its own file says only what differs from the mill.
const lathe = compileProfile(
  (BUILTIN_PROFILE_JSON.find((raw) => (raw as Profile).id === 'fanuc-lathe') ?? {}) as Profile,
);
// D7.2: the Haas and Mazak milling children of the Fanuc mill profile.
const haas = compileProfile(
  (BUILTIN_PROFILE_JSON.find((raw) => (raw as Profile).id === 'haas') ?? {}) as Profile,
);
const mazak = compileProfile(
  (BUILTIN_PROFILE_JSON.find((raw) => (raw as Profile).id === 'mazak') ?? {}) as Profile,
);
// D7.4: the G-code language of the TNC controls.
const dinIso = compileProfile(
  (BUILTIN_PROFILE_JSON.find((raw) => (raw as Profile).id === 'heidenhain-iso') ?? {}) as Profile,
);
// D7.3: the Brother milling child.
const mazakT = compileProfile(
  (BUILTIN_PROFILE_JSON.find((raw) => (raw as Profile).id === 'mazak-t') ?? {}) as Profile,
);
const brother = compileProfile(
  (BUILTIN_PROFILE_JSON.find((raw) => (raw as Profile).id === 'brother') ?? {}) as Profile,
);
// D7.1: the Okuma machining-centre child has variables, skip levels and keywords of its own.
const okumaMill = compileProfile(
  (BUILTIN_PROFILE_JSON.find((raw) => (raw as Profile).id === 'okuma-osp-mill') ?? {}) as Profile,
);
// D7.7: the text language of the Fagor CNC 8065.
const fagor = compileProfile((BUILTIN_PROFILE_JSON.find((raw) => (raw as Profile).id === 'fagor-8065') ?? {}) as Profile);
// M9 (P9): the Sinumerik milling child inherits the whole `syntax` of the turning profile;
// its golden holds milling lines (`M6` changes, `CYCLE800`, `TRAORI`), read as P9 reads them.
const sinumerikMill = compileProfile(
  (BUILTIN_PROFILE_JSON.find((raw) => (raw as Profile).id === 'sinumerik-mill') ?? {}) as Profile,
);

interface GoldenEntry {
  line: string;
  prev?: LineState;
  tokens: Record<string, unknown>[];
  state?: LineState;
}

function golden(profileId: string): GoldenEntry[] {
  const path = fileURLToPath(new URL(`../../../../tests/fixtures/tokens/${profileId}.json`, import.meta.url));
  return JSON.parse(readFileSync(path, 'utf8')) as GoldenEntry[];
}

/** The tokens a golden entry describes: everything but whitespace. */
function code(tokens: NcToken[]): NcToken[] {
  return tokens.filter((token) => token.kind !== 'whitespace');
}

/** A short, readable dump of a line's tokens, used in failure messages. */
function dump(tokens: NcToken[]): string {
  return code(tokens)
    .map((token) => `${token.kind}:${token.text}${token.address === undefined ? '' : `[${token.address}]`}`)
    .join(' ');
}

describe.each([
  ['fanuc-gcode', fanuc],
  // M6: the lathe inherits the mill's whole `syntax`, so it tokenizes the same lines the
  // same way. WP6.2 replaces this golden with lathe lines (`T0101`, `U`/`W`, `G96 S`).
  ['fanuc-lathe', lathe],
  ['heidenhain-klartext', klartext],
  ['heidenhain-iso', dinIso],
  // M8: the two turning dialects. Their goldens are also what the Rust crate's `lex.rs` is held to
  // (WP8.6), and the two above them are the regression gate for the opt-in fields of
  // AD-24: every one of those is off on the Fanuc and Klartext profiles, so their lines
  // have to come back exactly as they did in M3.
  ['okuma-osp', okuma],
  ['okuma-osp-mill', okumaMill],
  ['haas', haas],
  ['mazak', mazak],
  ['brother', brother],
  ['mazak-t', mazakT],
  ['sinumerik', sinumerik],
  ['sinumerik-mill', sinumerikMill],
  ['fagor-8065', fagor],
])('%s goldens', (profileId, cp) => {
  const entries = golden(profileId);

  it('covers at least 60 lines', () => {
    expect(entries.length).toBeGreaterThanOrEqual(60);
  });

  it.each(entries.map((entry, i) => [`${i + 1}. ${JSON.stringify(entry.line)}`, entry] as const))('%s', (_name, entry) => {
    const { tokens, state } = tokenizeLine(entry.line, cp, entry.prev);
    const actual = code(tokens);
    expect(actual.length, dump(tokens)).toBe(entry.tokens.length);
    entry.tokens.forEach((want, i) => {
      const got = actual[i] as unknown as Record<string, unknown>;
      const projected: Record<string, unknown> = {};
      for (const key of Object.keys(want)) projected[key] = got[key];
      expect(projected, dump(tokens)).toEqual(want);
    });
    expect(state).toEqual(entry.state ?? { continuation: false });
  });

  // The comparison above reads only the fields an entry lists, which is what the Rust crate
  // (`lex.rs`) does too. This keeps our own file from going quiet about one of them.
  it('spells out every address, value, incremental flag and index', () => {
    for (const entry of entries) {
      const actual = code(tokenizeLine(entry.line, cp, entry.prev).tokens);
      actual.forEach((token, i) => {
        const listed = Object.keys(entry.tokens[i] ?? {});
        for (const key of ['address', 'valueText', 'incremental', 'index', 'mark'] as const) {
          if (token[key] !== undefined) expect(listed, `${entry.line}: token ${i + 1}`).toContain(key);
        }
      });
    }
  });

  it.each(entries.map((entry) => entry.line))('tokens cover %j without a gap', (line) => {
    const { tokens } = tokenizeLine(line, cp, { continuation: false });
    let at = 0;
    for (const token of tokens) {
      expect(token.start, dump(tokens)).toBe(at);
      expect(token.end).toBeGreaterThan(token.start);
      expect(token.text).toBe(line.slice(token.start, token.end));
      at = token.end;
    }
    expect(at).toBe(line.length);
  });
});

// The crate finds the end of the value on these tokens (`unread.rs`, `formula_end`; 5d-68).
describe('a word behind a variable that the same block sets (5d-68)', () => {
  const kinds = (line: string, cp: CompiledProfile): string[] =>
    tokenizeLine(line, cp).tokens.filter((t) => t.kind !== 'whitespace').map((t) => `${t.kind} ${t.text}`);

  it.each(['fanuc-gcode', 'fanuc-lathe', 'haas', 'mazak', 'mazak-t', 'brother'])('%s reads it as a word of its own', (id) => {
    const cp = compileProfile(BUILTIN_PROFILE_JSON.find((p) => (p as { id: string }).id === id) as unknown as Profile);
    expect(kinds('#1=5 G1 Z5.', cp)).toEqual(['variable #1', 'operator =', 'word 5', 'word G1', 'word Z5.']);
    expect(kinds('#1=[#2 + 5.] * 2 Z5.', cp).at(-1)).toBe('word Z5.');
  });

  it('and so do Okuma and Sinumerik', () => {
    expect(kinds('M8V1=5 Z5.', okuma)).toEqual(['word M8', 'variable V1', 'operator =', 'word 5', 'word Z5.']);
    expect(kinds('R1=5 G1 Z5', sinumerik)).toEqual(['variable R1', 'operator =', 'word 5', 'word G1', 'word Z5']);
  });
});

describe('a word behind an `=` word without a blank (5d-09, 5d-58)', () => {
  const texts = (line: string, cp: CompiledProfile): string[] => tokenizeLine(line, cp).tokens.map((t) => t.text);

  it('is no second word where all of it could be one name of the dialect', () => {
    for (const [line, cp] of [['X=DIA1Z5', okuma], ['X=DIA1Z=5F300', okuma], ['X=VC1Y=5F300', okuma], ['X=DIA1F0.2', okumaMill], ['X=LAENGEF300', sinumerik], ['X=$AC_TIMERF300', sinumerik]] as const) {
      expect(texts(line, cp), line).toEqual([line]);
      expect(tokenizeLine(line, cp).tokens[0].value ?? null, line).toBeNull();
    }
  });

  // 5d-67: a parameter is `R` with a number (840D sl, SW 4.94 p. 392), and no name of the program
  // begins like a variable of the control (SW 4.92 p. 406; Okuma mill p. 208, lathe p. 427).
  it.each([
    ['X=R1F300', sinumerik, ['X=R1', 'F300']],
    ['X=R1Y=R2', sinumerik, ['X=R1', 'Y=R2']],
    ['X=R1+R2Y5F300', sinumerik, ['X=R1+R2', 'Y5', 'F300']],
    ['X=(R1+5)F300', sinumerik, ['X=(R1+5)', 'F300']],
    ['X=2*R1S500', sinumerik, ['X=2*R1', 'S500']],
    ['X=10*SIN(30)F300', sinumerik, ['X=10*SIN(30)', 'F300']],
    ['X=$AA_IM[X]F300', sinumerikMill, ['X=$AA_IM[X]', 'F300']],
    // 5d-73: an address with an index.
    ['X=R1POS[Z]=40', sinumerik, ['X=R1', 'POS[Z]=40']],
    ['X=10POS[Z]=IC(5)F300', sinumerik, ['X=10', 'POS[Z]=IC(5)', 'F300']],
    ['POS[X]=100FA[X]=200', sinumerik, ['POS[X]=100', 'FA[X]=200']],
    ['X=V1Y=V2', okuma, ['X=V1', 'Y=V2']],
    ['X=VC1Y5', okumaMill, ['X=VC1', 'Y5']],
    ['X=VC1Y=5F300', okumaMill, ['X=VC1', 'Y=5', 'F300']],
  ] as const)('%s ends its value where the variable or the bracket ends', (line, cp, want) => {
    expect(texts(line, cp)).toEqual(want);
  });

  it('is no second word where the letters are an operator of the formula', () => {
    for (const [line, cp] of [['X=10DIV3', sinumerik], ['X=R1DIV3', sinumerik], ['X=2*(R1)MOD3', sinumerik], ['X=(10)MOD3', sinumerik], ['X=10B_AND3', sinumerik], ['X=10MOD3', okuma], ['X=10AND3', okumaMill], ['X1=10MOD3', fagor]] as const) {
      expect(texts(line, cp), line).toEqual([line]);
      expect(tokenizeLine(line, cp).tokens[0].value ?? null, line).toBeNull();
    }
    // A bracket ends its value, as before; it is no number.
    expect(tokenizeLine('X=[1]AND3', okuma).tokens[0].value ?? null).toBeNull();
  });

  // 5d-72: blanks may stand in a formula (840D sl, SW 4.94 p. 442, 444; Okuma MG33-018-R11 p. 209).
  it.each([
    ['X=10 * 3 Y5', sinumerik, ['X=10 * 3', 'Y5']],
    ['F=300 + 50', sinumerik, ['F=300 + 50']],
    ['X=10 DIV 3 Y=10 MOD R1', sinumerik, ['X=10 DIV 3', 'Y=10 MOD R1']],
    ['X=10 b_and 3 Z5', sinumerik, ['X=10 b_and 3', 'Z5']],
    ['X=10 -5 Z=10* 3', sinumerik, ['X=10 -5', 'Z=10* 3']],
    ['X = 10 / R1F300', sinumerik, ['X = 10 / R1', 'F300']],
    ['X=(10 + 5) * 2 Z5', sinumerik, ['X=(10 + 5) * 2', 'Z5']],
    ['X=R1*(5 + R2)F300', sinumerik, ['X=R1*(5 + R2)', 'F300']],
    ['X=SIN(30) * 10 Z5', sinumerik, ['X=SIN(30) * 10', 'Z5']],
    ["X=10 + 'B101' + LAENGE", sinumerik, ["X=10 + 'B101' + LAENGE"]],
    ['POS[Z]=40 + $AA_IM[X] Y5', sinumerik, ['POS[Z]=40 + $AA_IM[X]', 'Y5']],
    ['Z= - 10 X5', sinumerik, ['Z= - 10', 'X5']],
    ['X = 12.3 + VC1 Y5', okumaMill, ['X = 12.3 + VC1', 'Y5']],
    ['X=[V1 + 5] * 2 Z5', okuma, ['X=[V1 + 5] * 2', 'Z5']],
    ['X1=10 + P1 Y1=P1 ** 2', fagor, ['X1=10 + P1', 'Y1=P1 ** 2']],
    // An operator with nothing behind it that belongs to a formula: the value is no number.
    ['X=10 + Y5', sinumerik, ['X=10 +', 'Y5']],
    ['X=10 * ;A', sinumerik, ['X=10 *', ';A']],
  ] as const)('%s keeps its formula together', (line, cp, want) => {
    expect(texts(line, cp).filter((text) => text.trim() !== '')).toEqual(want);
    expect(tokenizeLine(line, cp).tokens[0].value ?? null).toBeNull();
  });

  it('ends a value where no operator with an operand follows', () => {
    for (const [line, cp, first] of [
      ['X=10 Y5', sinumerik, 'X=10'],
      ['X=10 G1 Z5', sinumerik, 'X=10'],
      ['X=10 M8', sinumerik, 'X=10'],
      ['X=10 ;* 3', sinumerik, 'X=10'],
      ['X=10 DIV', sinumerik, 'X=10'],
      ['X=10 MOD=5', sinumerik, 'X=10'],
      ['X=10 ORIWKS', sinumerik, 'X=10'],
      // A skip mark can stand in front of a word.
      ['X=10 /Z5', okuma, 'X=10'],
      ['X=10 /Z=5', okuma, 'X=10'],
      ['X=10 (A) Z5', okuma, 'X=10'],
    ] as const) {
      const [token] = tokenizeLine(line, cp).tokens;
      expect(token.text, line).toBe(first);
      expect(token.value?.raw, line).toBe('10');
    }
  });

  it('keeps a value with blanks in its bracket as it was', () => {
    expect(texts('X=[1 + 2]M8', okuma)[0]).toBe(texts('X=[1 + 2]', okuma)[0]);
  });
});

describe('packed words in front of an `=` word on Sinumerik (5d-66)', () => {
  // 840D sl, SW 4.92: a number behind one letter is its value (p. 51), and the name of a
  // variable begins with two letters or underscores (p. 406), so `X10Y20CR` is no name.
  const texts = (line: string): string[] => tokenizeLine(line, sinumerikMill).tokens.map((t) => t.text);

  it.each([
    ['G2X10Y20CR=15', ['G2', 'X10', 'Y20', 'CR=15']],
    ['N10G2X10Y20CR=15', ['N10', 'G2', 'X10', 'Y20', 'CR=15']],
    ['X10Y20CR=15', ['X10', 'Y20', 'CR=15']],
    ['G1X10Y20RND=2', ['G1', 'X10', 'Y20', 'RND=2']],
    ['G1X10Y20CHF=2F300', ['G1', 'X10', 'Y20', 'CHF=2', 'F300']],
    ['G1X10Y=R1', ['G1', 'X10', 'Y=R1']],
    ['G1X=10F300', ['G1', 'X=10', 'F300']],
    ['G0X10Y20SPOS=90', ['G0', 'X10', 'Y20', 'SPOS=90']],
    ['G0X10S2=500', ['G0', 'X10', 'S2=500']],
    ['G1X10FA[Z]=100', ['G1', 'X10', 'FA[Z]=100']],
  ])('%s', (line, want) => {
    expect(texts(line)).toEqual(want);
  });

  it.each(['AB12=5', 'R1=5', 'X1=100', 'MA1=3', 'XNOW10Y=5', '_A1B=2', 'LIMS[2]=1800', 'S2[1]=5', 'X1_POS=5', 'X10Y20_A=5', 'X1_POS[2]=5'])('%s stays one name', (line) => {
    const tokens = texts(line);
    expect(tokens[0]).toBe(line.startsWith('R') ? 'R1' : line);
  });
});

describe('packed words in front of a call on Sinumerik (5d-70)', () => {
  // 840D sl, 2019: a name that is called begins with two letters or underscores (p. 46 and 406).
  const texts = (line: string): string[] => tokenizeLine(line, sinumerikMill).tokens.map((t) => `${t.kind} ${t.text}`);
  const words = (...all: string[]): string[] => all.map((text) => `word ${text}`);

  it.each([
    ['G1X10F200S500CYCLE81(10,0,2,-5)', [...words('G1', 'X10', 'F200', 'S500'), 'call CYCLE81(10,0,2,-5)']],
    ['N10G1X10F200CYCLE81(10,0,2,-5)', ['blockNumber N10', ...words('G1', 'X10', 'F200'), 'call CYCLE81(10,0,2,-5)']],
    ['G1X10F200MY_CYCLE(5)', [...words('G1', 'X10', 'F200'), 'call MY_CYCLE(5)']],
    ['G1 X=R1F200CYCLE81(10)', ['word G1', 'whitespace  ', ...words('X=R1', 'F200'), 'call CYCLE81(10)']],
    ['F200HOLES1(1,2)', ['word F200', 'call HOLES1(1,2)']],
  ])('%s', (line, want) => {
    expect(texts(line)).toEqual(want);
  });

  it.each(['CYCLE81(10)', 'L100(5)', 'X1_POS(5)', '_A1B(5)', 'HOLES1(1,2)'])('%s stays one call', (line) => {
    expect(texts(line)).toEqual([`call ${line}`]);
  });
});

describe('block numbers', () => {
  it('reads the N-prefix form, with or without a space and with leading zeros', () => {
    expect(blockNumberOf('N10G0', fanuc)).toEqual({ value: 10, text: '10', start: 0, end: 3 });
    expect(blockNumberOf('  N 120 X10.', fanuc)).toEqual({ value: 120, text: '120', start: 2, end: 7 });
    expect(blockNumberOf('n0010 G0', fanuc)).toEqual({ value: 10, text: '0010', start: 0, end: 5 });
  });

  it('reads a skip mark before or after the number', () => {
    expect(blockNumberOf('/1N90X0.', fanuc)).toMatchObject({ value: 90, start: 2, end: 5 });
    expect(blockNumberOf('/N100', fanuc)).toMatchObject({ value: 100, start: 1 });
    expect(blockNumberOf('N120/G0', fanuc)).toMatchObject({ value: 120, start: 0, end: 4 });
  });

  // M8 integration: `/0` is the level `/` stands for on a Sinumerik control, and read as
  // `/` plus a value it left the block number behind it unread, so a renumber would have
  // put a second number in front of the block.
  it('takes level 0 as a skip level, so the number behind it is still the block number', () => {
    expect(blockNumberOf('/0 N10 G0 X10', sinumerik)).toMatchObject({ value: 10, start: 3, end: 6 });
    expect(code(tokenizeLine('/0 N10 G0 X10', sinumerik).tokens).map((token) => [token.kind, token.text])).toEqual([
      ['skip', '/0'],
      ['blockNumber', 'N10'],
      ['word', 'G0'],
      ['word', 'X10'],
    ]);
    expect(blockNumberOf('/9 N20 G0', sinumerik)).toMatchObject({ value: 20 });
  });

  it('reads the leading integer of a Klartext block', () => {
    expect(blockNumberOf('0 BEGIN PGM TEST MM', klartext)).toEqual({ value: 0, text: '0', start: 0, end: 1 });
    expect(blockNumberOf('12 /L X+10', klartext)).toEqual({ value: 12, text: '12', start: 0, end: 2 });
    expect(blockNumberOf('7', klartext)).toEqual({ value: 7, text: '7', start: 0, end: 1 });
  });

  it('finds none where there is none', () => {
    expect(blockNumberOf('G0 X10.', fanuc)).toBeNull();
    expect(blockNumberOf('(N10 IN A COMMENT)', fanuc)).toBeNull();
    expect(blockNumberOf('', fanuc)).toBeNull();
    expect(blockNumberOf('   Q200=2', klartext)).toBeNull();
    // A leading integer needs the block behind it, so a bare value is not a block number.
    expect(blockNumberOf('12L X+10', klartext)).toBeNull();
    expect(blockNumberOf('N10', klartext)).toBeNull();
  });

  it('gives a span that covers the prefix, so a renumber can replace it', () => {
    const line = 'N120/G0X0Y0';
    const found = blockNumberOf(line, fanuc);
    expect(line.slice(found?.start, found?.end)).toBe('N120');
  });
});

describe('the packed dialect', () => {
  const tokens = (line: string): NcToken[] => code(tokenizeLine(line, fanuc).tokens);

  it('splits words that were written without a space', () => {
    expect(tokens('N10T1M6').map((t) => t.text)).toEqual(['N10', 'T1', 'M6']);
    expect(tokens('T3G43H3M6').map((t) => t.address)).toEqual(['T', 'G', 'H', 'M']);
  });

  it('allows whitespace between an address and its value but does not require it', () => {
    const [, x] = tokens('G0X 50 Z3');
    expect(x).toMatchObject({ address: 'X', valueText: '50', text: 'X 50' });
  });

  it('leaves an address without a value alone instead of eating the next word', () => {
    expect(tokens('X Y10.').map((t) => [t.address, t.valueText])).toEqual([
      ['X', undefined],
      ['Y', '10.'],
    ]);
  });

  it('parses the value into its written parts', () => {
    expect(tokens('X-0.5')[0].value).toEqual({ raw: '-0.5', sign: '-', intPart: '0', fracPart: '5', hasPoint: true });
    expect(tokens('F.15')[0].value).toMatchObject({ intPart: '', fracPart: '15' });
    expect(tokens('G54.1')[0].value).toMatchObject({ intPart: '54', fracPart: '1' });
  });

  it('reports a variable or an expression as a value without a number', () => {
    expect(tokens('Z-#101')[0]).toMatchObject({ address: 'Z', valueText: '-#101', value: null });
    expect(tokens('X[#1/2]')[0]).toMatchObject({ address: 'X', valueText: '[#1/2]', value: null });
  });

  it('reads macro keywords before the single-letter addresses they start with', () => {
    expect(tokens('GOTO100').map((t) => t.kind)).toEqual(['keyword']);
    expect(tokens('GOTO100')[0]).toMatchObject({ address: 'GOTO', valueText: '100' });
    expect(tokens('DO1')[0]).toMatchObject({ kind: 'keyword', address: 'DO' });
    expect(tokens('IF[#1EQ1]')[0]).toMatchObject({ kind: 'keyword', address: 'IF' });
    // An address is still an address when no keyword matches.
    expect(tokens('D1')[0]).toMatchObject({ kind: 'word', address: 'D' });
    expect(tokens('G0')[0]).toMatchObject({ kind: 'word', address: 'G' });
  });

  it('matches keywords and addresses whatever their case, and reports them upper case', () => {
    expect(tokens('n10 goto100').map((t) => [t.kind, t.address])).toEqual([
      ['blockNumber', 'N'],
      ['keyword', 'GOTO'],
    ]);
    expect(tokens('x10.')[0]).toMatchObject({ address: 'X', text: 'x10.' });
  });

  it('takes the comma of a drawing-input word with the address', () => {
    expect(tokens('X10.,R1.,C2.').map((t) => t.address)).toEqual(['X', ',R', ',C']);
  });

  it('ends a comment at the first closing parenthesis and runs an unclosed one to the line end', () => {
    expect(tokens('G1 (PLUNGE (NESTED?) )').map((t) => [t.kind, t.text])).toEqual([
      ['word', 'G1'],
      ['comment', '(PLUNGE (NESTED?)'],
      ['unknown', ')'],
    ]);
    expect(tokens('X10. (UNCLOSED').at(-1)).toMatchObject({ kind: 'comment', text: '(UNCLOSED' });
  });

  it('never carries a comment into the next line', () => {
    const first = tokenizeLine('(UNCLOSED', fanuc);
    expect(first.state).toEqual({ continuation: false });
    expect(code(tokenizeLine('G0X0', fanuc, first.state).tokens)[0]).toMatchObject({ kind: 'word' });
  });

  it('reads the tape marker and the program number at the head of a line only', () => {
    expect(tokens('%')[0]).toMatchObject({ kind: 'programMarker', text: '%' });
    expect(tokens('O1001 (BRACKET)')[0]).toMatchObject({ kind: 'programMarker', address: 'O', valueText: '1001' });
    expect(tokens(':1200')[0]).toMatchObject({ kind: 'programMarker', address: ':', valueText: '1200' });
    expect(tokens('G0X0 O1001').map((t) => t.kind)).toEqual(['word', 'word', 'word']);
  });

  it('reads a sign as an operator between two operands and as part of a value otherwise', () => {
    expect(tokens('#1=#2-5').map((t) => [t.kind, t.text])).toEqual([
      ['variable', '#1'],
      ['operator', '='],
      ['variable', '#2'],
      ['operator', '-'],
      ['word', '5'],
    ]);
    expect(tokens('#1= -5').at(-1)).toMatchObject({ kind: 'word', valueText: '-5' });
  });

  it('reads the indirect variable form as a variable and an expression', () => {
    expect(tokens('#[#1+1]=5').map((t) => [t.kind, t.text])).toEqual([
      ['variable', '#'],
      ['expression', '[#1+1]'],
      ['operator', '='],
      ['word', '5'],
    ]);
  });
});

describe('the dialect with separated words', () => {
  const tokens = (line: string, prev?: LineState): NcToken[] => code(tokenizeLine(line, klartext, prev).tokens);

  it('takes the longest multi-word keyword and allows any whitespace between the parts', () => {
    expect(tokens('0 BEGIN PGM TEST MM')[1]).toMatchObject({ kind: 'keyword', address: 'BEGIN PGM' });
    expect(tokens('5 TOOL  CALL 1 Z')[1]).toMatchObject({ kind: 'keyword', address: 'TOOL CALL', text: 'TOOL  CALL' });
    expect(tokens('6 CYCL CALL PAT F500')[1]).toMatchObject({ address: 'CYCL CALL PAT' });
    expect(tokens('7 FUNCTION RESET TCPM')[1]).toMatchObject({ address: 'FUNCTION RESET TCPM' });
  });

  it('reads a one-letter keyword only when whitespace or the line end follows', () => {
    expect(tokens('8 L X+10')[1]).toMatchObject({ kind: 'keyword', address: 'L' });
    expect(tokens('9 C X+50 DR-')[1]).toMatchObject({ kind: 'keyword', address: 'C' });
    // `C+45` is the C axis and `L+10` a tool length in TOOL DEF, not path functions.
    expect(tokens('10 L A+90 C+45').at(-1)).toMatchObject({ kind: 'word', address: 'C', valueText: '+45' });
    expect(tokens('11 TOOL DEF 5 L+10 R+3')[3]).toMatchObject({ kind: 'word', address: 'L', valueText: '+10' });
    // `LBL` has to win over `L`.
    expect(tokens('12 LBL 1')[1]).toMatchObject({ kind: 'keyword', address: 'LBL' });
  });

  it('splits a word at the shortest address whose value fills the rest of the word', () => {
    expect(tokens('13 L X+Q5 Y-QL2 FQ50 DR-0.02').map((t) => [t.address, t.valueText]).slice(2)).toEqual([
      ['X', '+Q5'],
      ['Y', '-QL2'],
      ['F', 'Q50'],
      ['DR', '-0.02'],
    ]);
    expect(tokens('14 LN X+0 NX+0.0000001')[2]).toMatchObject({ address: 'X' });
    expect(tokens('14 LN X+0 NX+0.0000001')[3]).toMatchObject({ address: 'NX', valueText: '+0.0000001' });
  });

  it('reads a rotation direction without a value and a delta radius with one', () => {
    expect(tokens('15 C X+50 DR-').at(-1)).toMatchObject({ address: 'DR', valueText: '-', value: null });
    expect(tokens('16 TOOL CALL 1 Z DR-0.02').at(-1)).toMatchObject({ address: 'DR', value: { sign: '-' } });
    // The delta radius of the second cutting edge takes its digit into the address.
    expect(tokens('17 TOOL CALL 1 Z DR2+0.05').at(-1)).toMatchObject({ address: 'DR2', valueText: '+0.05' });
  });

  it('takes the incremental prefix off a coordinate word and leaves a name alone', () => {
    expect(tokens('17 L IX+10 IY-20').slice(2)).toEqual([
      expect.objectContaining({ address: 'X', incremental: true, text: 'IX+10' }),
      expect.objectContaining({ address: 'Y', incremental: true, text: 'IY-20' }),
    ]);
    expect(tokens('18 CP IPA+360')[2]).toMatchObject({ address: 'PA', incremental: true });
    // M12.5: a program name is one `text` token (`syntax.freeText`), whatever its letters.
    expect(tokens('0 BEGIN PGM INCHJOB INCH')[2]).toMatchObject({ kind: 'text', text: 'INCHJOB' });
    expect(tokens('0 BEGIN PGM INCHJOB INCH')[2].incremental).toBeUndefined();
    expect(tokens('5 L INCHJOB')[2]).toMatchObject({ address: 'INCHJOB' });
    expect(tokens('5 L INCHJOB')[2].incremental).toBeUndefined();
  });

  it('reads a tool name and a label name as strings', () => {
    expect(tokens('19 TOOL CALL "MILL_D10" Z S5000')[2]).toMatchObject({ kind: 'string', text: '"MILL_D10"' });
    expect(tokens('20 LBL "A"')[2]).toMatchObject({ kind: 'string', text: '"A"' });
  });

  it('reads Q parameters as variables and the rest of the assignment around them', () => {
    expect(tokens('   Q200=2', { continuation: true }).map((t) => [t.kind, t.text])).toEqual([
      ['variable', 'Q200'],
      ['operator', '='],
      ['word', '2'],
    ]);
    expect(tokens('21 FN 0: Q1 = +5').map((t) => t.kind)).toEqual([
      'blockNumber',
      'keyword',
      'word',
      'operator',
      'variable',
      'operator',
      'word',
    ]);
  });

  it('leaves the continuation marker outside the comment and hands it to the next line', () => {
    const first = tokenizeLine('22 CYCL DEF 200 DRILLING ~', klartext);
    expect(first.state).toEqual({ continuation: true });
    expect(code(first.tokens).at(-1)).toMatchObject({ kind: 'continuation', text: '~' });

    const second = tokenizeLine('   Q200=2 ;CLEARANCE ~', klartext, first.state);
    expect(code(second.tokens).map((t) => [t.kind, t.text])).toEqual([
      ['variable', 'Q200'],
      ['operator', '='],
      ['word', '2'],
      ['comment', ';CLEARANCE'],
      ['continuation', '~'],
    ]);
    expect(second.state).toEqual({ continuation: true });

    const third = tokenizeLine('   Q201=-15', klartext, second.state);
    expect(third.state).toEqual({ continuation: false });
  });

  it('gives a continuation line no block number', () => {
    const asBlock = tokenizeLine('23 L X+10', klartext, { continuation: false });
    expect(code(asBlock.tokens)[0].kind).toBe('blockNumber');
    const asTail = tokenizeLine('23 L X+10', klartext, { continuation: true });
    expect(code(asTail.tokens)[0].kind).not.toBe('blockNumber');
  });

  it('reads a structure block as a heading', () => {
    expect(tokens('24 * - ROUGHING')).toEqual([
      expect.objectContaining({ kind: 'blockNumber', text: '24' }),
      expect.objectContaining({ kind: 'comment', text: '* - ROUGHING' }),
    ]);
  });

  it('reads a block skip behind the block number', () => {
    expect(tokens('25 /L X+10').map((t) => t.kind)).toEqual(['blockNumber', 'skip', 'keyword', 'word']);
  });

  it('reads a word it cannot split as one unknown token, not as letter soup', () => {
    expect(tokens('5 L H01_3TOOLS')[2]).toMatchObject({ kind: 'unknown', text: 'H01_3TOOLS' });
    // M12.5: behind `CALL PGM`, `SEL PGM`/`SEL TABLE`/… (P4c NC-7) and `BEGIN PGM` the text is a `text` token (`syntax.freeText`).
    expect(tokens('26 SEL TABLE TNC:\\SUB1.TAB').at(-1)).toMatchObject({ kind: 'text', text: 'TNC:\\SUB1.TAB' });
    expect(tokens('26 CALL PGM TNC:\\SUB1.H').at(-1)).toMatchObject({ kind: 'text', text: 'TNC:\\SUB1.H' });
    expect(tokens('0 BEGIN PGM H01_3TOOLS MM')[2]).toMatchObject({ kind: 'text', text: 'H01_3TOOLS' });
  });
});

// ---------------------------------------------------------------------------
// P8, AD-24: the six opt-in `syntax` fields. Every test below names the rule, not the
// control: the tokenizer is driven by the profile, and the two dialects only happen to be
// the first that switch these fields on.
// ---------------------------------------------------------------------------

describe('a dialect that names its blocks (`sequenceNames`)', () => {
  const tokens = (line: string): NcToken[] => code(tokenizeLine(line, okuma).tokens);

  it('reads the prefix with a name behind it as a label and reports the name', () => {
    expect(tokens('NLAP1 G85')[0]).toMatchObject({ kind: 'label', text: 'NLAP1', address: 'LAP1' });
    expect(tokens('nlap1 g85')[0]).toMatchObject({ kind: 'label', address: 'LAP1' });
    expect(tokens('NT01 G00 X100')[0]).toMatchObject({ kind: 'label', address: 'T01' });
  });

  it('keeps the prefix with digits behind it a block number', () => {
    expect(tokens('N0010 G00 X400')[0]).toMatchObject({ kind: 'blockNumber', address: 'N', valueText: '0010' });
  });

  // The control insists on a separator behind the name, and so does this rule: without
  // one there is no way to tell a name from packed words. Four characters is what the
  // control accepts, so a longer run is not a name either.
  it('needs a separator behind the name, and takes at most four characters', () => {
    expect(tokens('NLAP1G85').every((token) => token.kind !== 'label')).toBe(true);
    expect(tokens('NTOOLING G00').every((token) => token.kind !== 'label')).toBe(true);
    expect(tokens('NLAP1')[0]).toMatchObject({ kind: 'label', address: 'LAP1' });
  });

  it('reads a name behind a jump as one label and a number behind one as a word', () => {
    expect(tokens('GOTO NLAP1').map((token) => token.kind)).toEqual(['keyword', 'label']);
    expect(tokens('GOTO N200').map((token) => [token.kind, token.address])).toEqual([
      ['keyword', 'GOTO'],
      ['word', 'N'],
    ]);
    // Letter by letter a name would turn into words a script acts on: `NFED1` would hand
    // `scale_feed` a feed of 1.
    expect(tokens('GOTO NFED1')).toHaveLength(2);
    expect(tokens('GOTO NFED1')[1]).toMatchObject({ kind: 'label', address: 'FED1' });
    // Away from the head a name needs whitespace in front of it, or the `NG` inside a
    // packed word would become one.
    expect(tokens('X10NLAP1 G85').every((token) => token.kind !== 'label')).toBe(true);
  });

  it('never offers a name as a block number, so a renumber leaves it alone', () => {
    expect(blockNumberOf('NLAP1 G85', okuma)).toBeNull();
    expect(blockNumberOf('/NLAP1 G85', okuma)).toBeNull();
    expect(blockNumberOf('N0010 G00', okuma)).toMatchObject({ value: 10, text: '0010' });
  });

  // The control takes the skip at the start of the block or directly behind the name,
  // and nowhere else.
  it('reads the block skip in front of a name and behind one', () => {
    expect(tokens('/NLAP1 G85').map((token) => token.kind)).toEqual(['skip', 'label', 'word']);
    expect(tokens('NLAP1 /G00 X400').map((token) => token.kind)).toEqual(['label', 'skip', 'word', 'word']);
  });
});

describe('a dialect that labels its blocks (`labels`)', () => {
  const tokens = (line: string): NcToken[] => code(tokenizeLine(line, sinumerik).tokens);

  it('reads a label definition at the head of a block and reports the bare name', () => {
    expect(tokens('LOOP_A:')[0]).toMatchObject({ kind: 'label', text: 'LOOP_A:', address: 'LOOP_A' });
    expect(tokens('LOOP_A: G1 X10').map((token) => token.kind)).toEqual(['label', 'word', 'word']);
  });

  // A label may start with the block-number prefix, which is why the label rule runs in
  // front of the block-number rule — and once more behind a block number.
  it('tells a label that starts with the prefix from a block number', () => {
    expect(tokens('NEXT_PART: G0 X5')[0]).toMatchObject({ kind: 'label', address: 'NEXT_PART' });
    expect(blockNumberOf('NEXT_PART: G0 X5', sinumerik)).toBeNull();
    expect(tokens('N10 LOOP_A: G1 X10').map((token) => token.kind)).toEqual(['blockNumber', 'label', 'word', 'word']);
    expect(tokens('/1 N20 NEXT_PART: G0 X5').map((token) => token.kind)).toEqual(['skip', 'blockNumber', 'label', 'word', 'word']);
    // The block number on a labelled block is still a block number a renumber rewrites.
    expect(blockNumberOf('N10 LOOP_A: G1 X10', sinumerik)).toMatchObject({ value: 10, start: 0, end: 3 });
  });

  it('leaves an assignment alone, because `:=` is not a label', () => {
    expect(tokens('R1=5')[0]).toMatchObject({ kind: 'variable', text: 'R1' });
    expect(tokens('X=10')[0]).toMatchObject({ kind: 'word', address: 'X', valueText: '10' });
  });
});

describe('an identifier in front of brackets (`calls`)', () => {
  const tokens = (line: string): NcToken[] => code(tokenizeLine(line, sinumerik).tokens);

  it('reads the call and its arguments as one token and does not look inside', () => {
    expect(tokens('CYCLE83(50,0,2,-25,,-5)')).toEqual([
      expect.objectContaining({ kind: 'call', address: 'CYCLE83', valueText: '50,0,2,-25,,-5' }),
    ]);
    expect(tokens('L10(1)')[0]).toMatchObject({ kind: 'call', address: 'L10', valueText: '1' });
    expect(tokens('MCALL CYCLE83(10,0,2,-12)').map((token) => token.kind)).toEqual(['keyword', 'call']);
  });

  it('keeps a comment marker that stands inside a string of the arguments', () => {
    expect(tokens('MSG("ROUGH;FINISH")')).toEqual([
      expect.objectContaining({ kind: 'call', address: 'MSG', valueText: '"ROUGH;FINISH"' }),
    ]);
    expect(tokens('MSG("A;B") ;NOTE').map((token) => token.kind)).toEqual(['call', 'comment']);
  });

  // An unclosed bracket may not swallow a comment: the mask blanks the comment either
  // way, and the two have to agree on every line (`mask.test.ts`).
  it('ends an unclosed argument list where a comment begins', () => {
    expect(tokens('MSG(A;B').map((token) => [token.kind, token.text])).toEqual([
      ['call', 'MSG(A'],
      ['comment', ';B'],
    ]);
  });

  it('leaves a keyword the profile declares a keyword', () => {
    expect(tokens('IF(R1==1)')[0]).toMatchObject({ kind: 'keyword', address: 'IF' });
    expect(tokens('SETMS(3)')[0]).toMatchObject({ kind: 'call', address: 'SETMS' });
  });

  it('reports the call with no value when it has no arguments', () => {
    expect(tokens('SETMS()')[0]).toMatchObject({ kind: 'call', address: 'SETMS' });
    expect(tokens('SETMS()')[0].valueText).toBeUndefined();
  });

  // G8 M8 review: the control reads a name and its argument list with blanks between them
  // as the same call, and the grammar and the detection rules did too. The tokenizers did
  // not: `CYCLE840 (…)` came out as a name and loose values, and the tapping cycle was one
  // no script saw — its feed was scaled without a word.
  it('reads a name with blanks in front of its bracket as the same call', () => {
    expect(tokens('N60 CYCLE840 (5,0,2,-15,,0.5,3,3,1,,1.5)')).toEqual([
      expect.objectContaining({ kind: 'blockNumber', text: 'N60' }),
      expect.objectContaining({
        kind: 'call',
        text: 'CYCLE840 (5,0,2,-15,,0.5,3,3,1,,1.5)',
        address: 'CYCLE840',
        valueText: '5,0,2,-15,,0.5,3,3,1,,1.5',
      }),
    ]);
    expect(tokens('N20 MSG ("A;B")').map((token) => token.kind)).toEqual(['blockNumber', 'call']);
    expect(tokens('MSG\t("A;B") ;NOTE').map((token) => token.kind)).toEqual(['call', 'comment']);
    // The value behind an `=` is read the same way.
    expect(tokens('X=AC (10)')[0]).toMatchObject({ kind: 'word', address: 'X', valueText: 'AC (10)' });
    // A declared keyword is still a keyword, bracket or not.
    expect(tokens('IF (R1==1)')[0]).toMatchObject({ kind: 'keyword', address: 'IF' });
  });

  // A letter with a number is an address word. It is a call only with its bracket touching
  // it (`L10(1)`), so `M30 (END)` in a program written for a control that reads `( … )` as
  // a comment stays the M30 it says, and is not a call of a program named `M30`.
  it('keeps a letter and a number the word it is when a blank stands before the bracket', () => {
    expect(tokens('N90 M30 (END)').map((token) => [token.kind, token.text])).toEqual([
      ['blockNumber', 'N90'],
      ['word', 'M30'],
      ['operator', '('],
      ['unknown', 'END'],
      ['operator', ')'],
    ]);
    expect(tokens('L10(1)')[0]).toMatchObject({ kind: 'call', address: 'L10', valueText: '1' });
    expect(tokens('L10 (1)')[0]).toMatchObject({ kind: 'word', address: 'L', valueText: '10' });
  });
});

describe('an address that takes `=` and an expression (`assignment`)', () => {
  const okumaTokens = (line: string): NcToken[] => code(tokenizeLine(line, okuma).tokens);
  const siemensTokens = (line: string): NcToken[] => code(tokenizeLine(line, sinumerik).tokens);

  it('keeps the token a word: the address in front of the `=`, the value behind it', () => {
    expect(okumaTokens('SB=1200 M13')[0]).toMatchObject({ kind: 'word', address: 'SB', valueText: '1200' });
    expect(siemensTokens('CR=15')[0]).toMatchObject({ kind: 'word', address: 'CR', valueText: '15' });
    expect(siemensTokens('LIMS=3000')[0]).toMatchObject({ kind: 'word', address: 'LIMS', valueText: '3000' });
  });

  it('reads the extension as part of the address, so a second spindle is not the first', () => {
    expect(siemensTokens('G26 S3=2500')[1]).toMatchObject({ address: 'S3', valueText: '2500' });
    expect(siemensTokens('S3000')[0]).toMatchObject({ address: 'S', valueText: '3000' });
    expect(okumaTokens('SB=1200')[0].address).toBe('SB');
    expect(okumaTokens('S1200')[0].address).toBe('S');
  });

  it('allows whitespace around the `=`', () => {
    expect(okumaTokens('SB = 1200')[0]).toMatchObject({ address: 'SB', valueText: '1200', text: 'SB = 1200' });
  });

  // G8 M8 review: a block pasted from a word processor can carry a no-break space in front
  // of the `=`. It is whitespace to the tokenizer, so `S3` is another spindle's address —
  // and the Rust crate has to read it the same way, or a built-in command scales it as the main
  // spindle's `S3` and writes `S2` (the golden line of `tokens/sinumerik.json`).
  it('reads a no-break space in front of the `=` as whitespace', () => {
    expect(siemensTokens('N20 S3\u00a0=2500 M3=3').slice(1)).toEqual([
      expect.objectContaining({ kind: 'word', address: 'S3', valueText: '2500' }),
      expect.objectContaining({ kind: 'word', address: 'M3', valueText: '3' }),
    ]);
    expect(okumaTokens('SB\u00a0=1200 M13')[0]).toMatchObject({ kind: 'word', address: 'SB', valueText: '1200' });
  });

  // The address is the whole identifier in front of the `=`, and the pattern only decides
  // which identifiers take one: it is asked where an identifier has an `=` behind it, and
  // nowhere inside a run of packed words (which is what keeps such a run linear, below).
  it('takes the whole identifier in front of the `=` as the address', () => {
    expect(siemensTokens('XNOW=62')[0]).toMatchObject({ kind: 'word', address: 'XNOW', valueText: '62' });
    expect(siemensTokens('G1 X1=5')[1]).toMatchObject({ kind: 'word', address: 'X1', valueText: '5' });
    // Okuma's pattern takes at most four characters, so a longer name takes no `=`.
    expect(okumaTokens('DIAMETER=5').map((token) => [token.kind, token.text])).toEqual([
      ['unknown', 'DIAMETER'],
      ['operator', '='],
      ['word', '5'],
    ]);
  });

  // This is the case that matters for everything that computes with NC numbers: a value
  // that is not a literal has to be null, or a transform would scale the text.
  it('gives a value only when the whole right-hand side is a number', () => {
    expect(okumaTokens('SB=1200')[0].value).toMatchObject({ raw: '1200', hasPoint: false });
    expect(okumaTokens('DA=1.5')[0].value).toMatchObject({ raw: '1.5', fracPart: '5' });
    expect(okumaTokens('X=V1+V2')[0]).toMatchObject({ address: 'X', valueText: 'V1+V2', value: null });
    expect(okumaTokens('F=V10')[0]).toMatchObject({ address: 'F', valueText: 'V10', value: null });
    expect(siemensTokens('F=R10*2')[0]).toMatchObject({ address: 'F', valueText: 'R10*2', value: null });
  });

  it('takes a string, a bracket expression and a call whole, whitespace included', () => {
    expect(siemensTokens('T="DRILL_D8" D1')[0]).toMatchObject({ address: 'T', valueText: '"DRILL_D8"', value: null });
    expect(siemensTokens('X=AC(10)')[0]).toMatchObject({ address: 'X', valueText: 'AC(10)' });
    expect(siemensTokens('X=AC(10, 5)')[0]).toMatchObject({ address: 'X', valueText: 'AC(10, 5)' });
    expect(okumaTokens('X=SIN[30]')[0]).toMatchObject({ address: 'X', valueText: 'SIN[30]' });
    expect(okumaTokens('X=[V1 + 2]')[0]).toMatchObject({ address: 'X', valueText: '[V1 + 2]' });
  });

  it('stops at the end of the word and never reads into a comment', () => {
    expect(okumaTokens('G00 X=V1 (MOVE) Z=V2').map((token) => token.kind)).toEqual(['word', 'word', 'comment', 'word']);
    expect(okumaTokens('X= (SET LATER)')[0]).toMatchObject({ address: 'X', text: 'X=' });
    expect(okumaTokens('X= (SET LATER)')[0].valueText).toBeUndefined();
    expect(okumaTokens('X=')[0]).toMatchObject({ kind: 'word', address: 'X', text: 'X=' });
  });

  // Both dialects propose the same order for themselves: the variable rule runs first, so
  // a parameter that is written stays a parameter instead of becoming an address the code
  // database has never heard of — the shape Fanuc `#1=#2-5` and Klartext `Q200=2` have.
  it('leaves a variable a variable', () => {
    expect(siemensTokens('R1=R2*2').map((token) => [token.kind, token.text])).toEqual([
      ['variable', 'R1'],
      ['operator', '='],
      ['variable', 'R2'],
      ['operator', '*'],
      ['word', '2'],
    ]);
    expect(okumaTokens('V5=V5+1')[0]).toMatchObject({ kind: 'variable', text: 'V5' });
  });

  // Without the `=` the letters are not an address: `CR15` is not a radius of 15. Nor is
  // it the C axis at `R15` — a value that is not a plain number needs the `=` (`C=R15`) —
  // so on a profile that declares `names` it is a name, one token (M8 integration).
  it('does not fire without an `=`, and not on `==`', () => {
    // Among other words `CR15` is no radius (that is `CR=15`) and stays a name. Alone in its
    // block it calls the subprogram of that name, as any lone name does (M9-3, 2026-10-08).
    expect(siemensTokens('G2 X10 CR15').at(-1)).toMatchObject({ kind: 'unknown', text: 'CR15' });
    expect(siemensTokens('CR15')).toEqual([expect.objectContaining({ kind: 'call', text: 'CR15', address: 'CR15' })]);
    expect(siemensTokens('IF R1==1 GOTOF N10')[2]).toMatchObject({ kind: 'operator', text: '=' });
  });
});

// M8 integration (§7.16): `syntax.names`, the seventh opt-in field.
describe('a name the program gives itself (`names`)', () => {
  const siemens = (line: string): NcToken[] => code(tokenizeLine(line, sinumerik).tokens);
  const osp = (line: string): NcToken[] => code(tokenizeLine(line, okuma).tokens);
  const shape = (tokens: NcToken[]): string[][] => tokens.map((token) => [token.kind, token.text]);

  // Letter by letter `XNOW` is an X word and `PASS2` an S word of 2: a hover explained
  // them as an axis and a speed, and "insert spaces" pulled them apart into `X N O W`.
  it('reads a name as one token, never as a run of one-letter words', () => {
    expect(shape(siemens('N70 IF XNOW<=XBOT GOTOF LAST_CUT'))).toEqual([
      ['blockNumber', 'N70'],
      ['keyword', 'IF'],
      ['unknown', 'XNOW'],
      ['operator', '<'],
      ['operator', '='],
      ['unknown', 'XBOT'],
      ['keyword', 'GOTOF'],
      // M12.5: the target of a jump is a `label` (`syntax.labelAfter`).
      ['label', 'LAST_CUT'],
    ]);
    // M12.5: the name a `DEF` block declares is a `variable` (`syntax.declareAfter`).
    expect(shape(siemens('DEF REAL XNOW'))).toEqual([
      ['keyword', 'DEF'],
      ['keyword', 'REAL'],
      ['variable', 'XNOW'],
    ]);
    expect(shape(siemens('IF PASS2>1'))).toEqual([
      ['keyword', 'IF'],
      ['unknown', 'PASS2'],
      ['operator', '>'],
      ['word', '1'],
    ]);
    expect(shape(osp('V1=DIA1*2'))).toEqual([
      ['variable', 'V1'],
      ['operator', '='],
      ['unknown', 'DIA1'],
      ['operator', '*'],
      ['word', '2'],
    ]);
    expect(shape(osp('V1=SIN[30]*2'))).toEqual([
      ['variable', 'V1'],
      ['operator', '='],
      ['unknown', 'SIN'],
      ['expression', '[30]'],
      ['operator', '*'],
      ['word', '2'],
    ]);
  });

  // `LOOP_N2` read as `LOOP` + `_` + `N2` handed a renumber a block number that is part of
  // a label, and `LOOP` became a keyword in the middle of a name.
  it('leaves no keyword and no block number inside a name', () => {
    expect(shape(siemens('GOTOB LOOP_N2'))).toEqual([
      ['keyword', 'GOTOB'],
      ['label', 'LOOP_N2'],
    ]);
    expect(siemens('LOOP')[0]).toMatchObject({ kind: 'keyword', address: 'LOOP' });
    expect(siemens('DIAM90')[0]).toMatchObject({ kind: 'keyword', address: 'DIAM90' });
    expect(siemens('IF(R1==1)')[0]).toMatchObject({ kind: 'keyword', address: 'IF' });
    expect(osp('IF[V1 EQ 5] GOTO N10').map((token) => token.kind)).toEqual(['keyword', 'expression', 'keyword', 'word']);
  });

  it('leaves one letter with a number a word, so packed code still splits', () => {
    expect(shape(siemens('N10G18G90G95 DIAMON'))).toEqual([
      ['blockNumber', 'N10'],
      ['word', 'G18'],
      ['word', 'G90'],
      ['word', 'G95'],
      ['keyword', 'DIAMON'],
    ]);
    expect(shape(siemens('T1D1 M3S1000'))).toEqual([
      ['word', 'T1'],
      ['word', 'D1'],
      ['word', 'M3'],
      ['word', 'S1000'],
    ]);
    expect(shape(osp('G00X50Z150'))).toEqual([
      ['word', 'G00'],
      ['word', 'X50'],
      ['word', 'Z150'],
    ]);
    expect(siemens('L20')[0]).toMatchObject({ kind: 'word', address: 'L', valueText: '20' });
    expect(siemens('R10')[0]).toMatchObject({ kind: 'variable', text: 'R10' });
  });

  it('gives every other rule its turn first', () => {
    expect(siemens('XNOW=62')[0]).toMatchObject({ kind: 'word', address: 'XNOW', valueText: '62' });
    expect(siemens('PROBE_DIA(1,,3)')[0]).toMatchObject({ kind: 'call', address: 'PROBE_DIA' });
    expect(siemens('LAST_CUT:')[0]).toMatchObject({ kind: 'label', address: 'LAST_CUT' });
    expect(siemens('$AA_IM[X]')[0]).toMatchObject({ kind: 'variable', text: '$AA_IM' });
    expect(osp('NLAP1 G85')[0]).toMatchObject({ kind: 'label', address: 'LAP1' });
    expect(osp('GOTO NLOOP')[1]).toMatchObject({ kind: 'label', address: 'LOOP' });
    expect(osp('VZOFZ=10.')[0]).toMatchObject({ kind: 'variable', text: 'VZOFZ' });
    expect(osp('O1234')[0]).toMatchObject({ kind: 'programMarker', text: 'O1234' });
  });

  it('reads a name as an operand, so a sign behind it subtracts', () => {
    expect(shape(siemens('IF XNOW-2>0 GOTOF LAST_CUT')).slice(1, 5)).toEqual([
      ['unknown', 'XNOW'],
      ['operator', '-'],
      ['word', '2'],
      ['operator', '>'],
    ]);
  });

  it('matches whatever the case', () => {
    expect(siemens('gotof last_cut')[1]).toMatchObject({ kind: 'label', text: 'last_cut', address: 'LAST_CUT' });
    expect(siemens('if xnow>1')[1]).toMatchObject({ kind: 'unknown', text: 'xnow' });
  });
});

describe('system variables and file headers', () => {
  it('reads a system variable before an ordinary one', () => {
    expect(code(tokenizeLine('VZOFZ=10.', okuma).tokens).map((token) => [token.kind, token.text])).toEqual([
      ['variable', 'VZOFZ'],
      ['operator', '='],
      ['word', '10.'],
    ]);
    expect(code(tokenizeLine('V5', okuma).tokens)[0]).toMatchObject({ kind: 'variable', text: 'V5' });
    expect(code(tokenizeLine('$AA_IM[X]', sinumerik).tokens).map((token) => [token.kind, token.text])).toEqual([
      ['variable', '$AA_IM'],
      ['expression', '[X]'],
    ]);
  });

  it('reads the file header as one program marker and not as a tape marker', () => {
    expect(code(tokenizeLine('$FLANGE.MIN%', okuma).tokens)).toEqual([
      expect.objectContaining({ kind: 'programMarker', text: '$FLANGE.MIN%' }),
    ]);
    expect(code(tokenizeLine('%_N_PART_MPF', sinumerik).tokens)).toEqual([
      expect.objectContaining({ kind: 'programMarker', text: '%_N_PART_MPF' }),
    ]);
    // A header carries no address and no value: the program's name is `program.start`'s
    // answer, and reading `$FLANGE` as an address would invent one.
    expect(code(tokenizeLine('$FLANGE.MIN%', okuma).tokens)[0].address).toBeUndefined();
  });

  it('reads a bare tape marker where there is no header', () => {
    expect(code(tokenizeLine('%', okuma).tokens)[0]).toMatchObject({ kind: 'programMarker', text: '%' });
    expect(code(tokenizeLine('%', sinumerik).tokens)[0]).toMatchObject({ kind: 'programMarker', text: '%' });
  });

  it('reads a header only at the head of a line', () => {
    const tokens = code(tokenizeLine('G00 X10 $A.MIN%', okuma).tokens);
    expect(tokens.every((token) => token.kind !== 'programMarker')).toBe(true);
  });
});

describe('a program name in place of a program number (`programNames`)', () => {
  const shape = (line: string, cp: CompiledProfile = fanuc): string[][] =>
    code(tokenizeLine(line, cp).tokens).map((token) => [token.kind, token.text]);
  /** The Fanuc profile as it was before the field: the regression gate of this block. */
  const without = compileProfile({
    ...(fanucJson as unknown as Profile),
    syntax: { ...(fanucJson as unknown as Profile).syntax, programNames: undefined },
  });

  // Letter by letter, the name was a row of address words: scale feed rewrote the `F12`
  // of `<SHAFT_F12>` into another program's name, and on the lathe the `T12` of a name
  // was a tool change.
  it('reads the name as one program marker, never as address words', () => {
    expect(shape('<SHAFT_F12>')).toEqual([['programMarker', '<SHAFT_F12>']]);
    expect(shape('<SHAFT_F12>', without).map(([kind]) => kind)).toContain('word');
    expect(shape('<PART_T12-A> (OD PIN)', lathe)).toEqual([
      ['programMarker', '<PART_T12-A>'],
      ['comment', '(OD PIN)'],
    ]);
  });

  it('carries no address and no value, like a file header', () => {
    const [token] = code(tokenizeLine('<SHAFT_F12>', fanuc).tokens);
    expect(token.address).toBeUndefined();
    expect(token.valueText).toBeUndefined();
    expect(token.value).toBeUndefined();
  });

  // 30i manual: the name follows the call word directly (`M98`, `G65`, `G66`, `G66.1`,
  // `M96`, `G72.1`, `G72.2`); packed words may leave the blank out.
  it('reads the name behind a call word, packed or not', () => {
    expect(shape('M98 <POCKET_F12> L2')).toEqual([
      ['word', 'M98'],
      ['programMarker', '<POCKET_F12>'],
      ['word', 'L2'],
    ]);
    expect(shape('N10T0101M98<SUB1>', lathe)).toEqual([
      ['blockNumber', 'N10'],
      ['word', 'T0101'],
      ['word', 'M98'],
      ['programMarker', '<SUB1>'],
    ]);
    expect(shape('G72.1<CONTOUR.2>L3X0Y0R90.').slice(0, 3)).toEqual([
      ['word', 'G72.1'],
      ['programMarker', '<CONTOUR.2>'],
      ['word', 'L3'],
    ]);
  });

  it('takes the characters the manual allows, in either case', () => {
    expect(shape('<part-2.nc>')).toEqual([['programMarker', '<part-2.nc>']]);
    expect(shape('<A+B_C-D.E>')).toEqual([['programMarker', '<A+B_C-D.E>']]);
    expect(shape('<1234>')).toEqual([['programMarker', '<1234>']]);
  });

  // The control allows 32 characters; a longer one it refuses. Reading the letters of the
  // longer one as words would still hand a script an `F` it could scale, so the token does
  // not stop at 32 — refusing the name is the program check's job, not the tokenizer's.
  it('reads a name longer than the control allows as one token as well', () => {
    const long = `<${'SHAFT_F12_'.repeat(4)}>`;
    expect(shape(long)).toEqual([['programMarker', long]]);
  });

  it('is no name with a blank or without its closing bracket, and never inside a comment', () => {
    expect(shape('<A B>').map(([kind]) => kind)).not.toContain('programMarker');
    expect(shape('<SHAFT F12').map(([kind]) => kind)).not.toContain('programMarker');
    expect(shape('<>')).toEqual([
      ['operator', '<'],
      ['operator', '>'],
    ]);
    expect(shape('G1 X10. (<SUB_T1>)')).toEqual([
      ['word', 'G1'],
      ['word', 'X10.'],
      ['comment', '(<SUB_T1>)'],
    ]);
  });

  // The field is opt-in like the M8 ones: a dialect that writes `<` as a comparison keeps it.
  it('is off unless the profile declares it', () => {
    expect(sinumerik.profile.syntax.programNames).toBeUndefined();
    expect(shape('IF R1<R2 GOTOF END_A', sinumerik).map(([kind]) => kind)).not.toContain('programMarker');
  });

  it('stays linear on a long line of names that never close', () => {
    const lengths = [4000, 8000, 16000, 32000];
    const ms: number[] = [];
    for (const length of lengths) {
      const line = '<SHAFT'.repeat(Math.floor(length / 6));
      // The first call compiles regexes and warms the caches: `fastest` leaves it out.
      ms.push(fastest(3, () => tokenizeLine(line, fanuc)));
      expect(tokenizeLine(line, fanuc).tokens.at(-1)?.end).toBe(line.length);
    }
    expectWithin(Math.max(...ms), 250, lengths.map((n, i) => `${n}: ${ms[i].toFixed(1)} ms`).join(', '));
  });
});

describe('the new fields are opt-in', () => {
  it.each([
    ['fanuc-gcode', fanuc],
    ['heidenhain-klartext', klartext],
  ['heidenhain-iso', dinIso],
  ])('%s declares none of them and its spec stays as it was', (_id, cp: CompiledProfile) => {
    expect(cp.profile.syntax.sequenceNames).toBeUndefined();
    expect(cp.profile.syntax.labels).toBeUndefined();
    expect(cp.profile.syntax.calls).toBeUndefined();
    expect(cp.profile.syntax.assignment).toBeUndefined();
    expect(cp.profile.syntax.systemVariables).toBeUndefined();
    expect(cp.profile.syntax.header).toBeUndefined();
    expect(cp.profile.syntax.names).toBeUndefined();
  });

  it('never produces a label or a call for a profile that declares neither', () => {
    const lines = ['N10 G0 X10.', 'NLAP1 G85', 'LOOP_A: G1 X10', 'CYCLE83(10,0)', 'SB=1200', '$FLANGE.MIN%'];
    for (const cp of [fanuc, klartext]) {
      for (const line of lines) {
        const kinds = code(tokenizeLine(line, cp).tokens).map((token) => token.kind);
        expect(kinds, `${line}`).not.toContain('label');
        expect(kinds, `${line}`).not.toContain('call');
      }
    }
  });
});

describe('tokenizeLine on lines that are not code', () => {
  it('returns nothing for an empty line and one token for whitespace', () => {
    expect(tokenizeLine('', fanuc).tokens).toEqual([]);
    expect(tokenizeLine('   ', fanuc).tokens).toEqual([{ kind: 'whitespace', start: 0, end: 3, text: '   ' }]);
  });

  it('never returns `invalid`, and marks what it cannot read as unknown', () => {
    const kinds = code(tokenizeLine('G0 $$$ X10.', fanuc).tokens).map((t) => t.kind);
    expect(kinds).toEqual(['word', 'unknown', 'word']);
    expect(code(tokenizeLine('G0 $$$ X10.', fanuc).tokens)[1].text).toBe('$$$');
  });

  it('defaults `prev` to a line that does not continue', () => {
    expect(tokenizeLine('0 BEGIN PGM TEST MM', klartext).tokens[0].kind).toBe('blockNumber');
  });
});

// G8 M8 review (WP8.6's open item): a `variables` or `systemVariables` pattern that can
// match the empty string pushed a token of no characters and left the scanner where it
// was, so the first line tokenized hung the editor. `validate.ts` refuses such a pattern
// now (from M12 a user profile can carry one); the tokenizer does not rely on that.
describe('a variable pattern that can match nothing', () => {
  const loose = compileProfile({
    ...sinumerikJson,
    syntax: { ...sinumerikJson.syntax, systemVariables: '\\$?[A-Z_]*', variables: 'R?\\d*' },
  } as unknown as Profile);

  it.each(['N10 G1 X10 F0.2', '$AA_IM[X]', 'R1=R2*2', 'G0 ;TEXT', '(', ''])('reads %j to its end', (line) => {
    const { tokens } = tokenizeLine(line, loose);
    let at = 0;
    for (const token of tokens) {
      expect(token.end, dump(tokens)).toBeGreaterThan(token.start);
      expect(token.start).toBe(at);
      at = token.end;
    }
    expect(at).toBe(line.length);
  });

  it('still reads what the pattern does match', () => {
    expect(code(tokenizeLine('$AA_IM[X]', loose).tokens)[0]).toMatchObject({ kind: 'variable', text: '$AA_IM' });
    // Where the pattern matches nothing the rules behind it have their turn, and a bare
    // number is a variable to it: the reason `validate.ts` refuses such a pattern.
    expect(code(tokenizeLine('(1)', loose).tokens).map((token) => token.kind)).toEqual(['operator', 'variable', 'operator']);
  });
});

// ---------------------------------------------------------------------------
// M9, WP9.3 (R4): the remaining tokenizer rules. The goldens above carry one line per case
// for the tokenizers (the Rust crate's `lex.rs` runs the same entries); what follows
// says in sentences what a golden cannot — the value, the edge of a rule, and that each rule
// is the profile's data and nothing else.
// ---------------------------------------------------------------------------

/** The profile of `cp` with `edit` applied to its `syntax`, compiled again. */
function without(cp: CompiledProfile, edit: (syntax: Record<string, unknown>) => void): CompiledProfile {
  const copy = structuredClone(cp.profile) as Profile;
  edit(copy.syntax as unknown as Record<string, unknown>);
  return compileProfile(copy);
}

const kindsOf = (line: string, cp: CompiledProfile): string[] => code(tokenizeLine(line, cp).tokens).map((token) => token.kind);
const textsOf = (line: string, cp: CompiledProfile): string[] => code(tokenizeLine(line, cp).tokens).map((token) => token.text);

describe('a main block number (`blockNumber.mainPrefix`)', () => {
  it('is a block number with the prefix as its address, and not the punched-tape program marker', () => {
    const [block, word] = code(tokenizeLine(':123 G1 X10', sinumerik).tokens);
    expect(block).toMatchObject({ kind: 'blockNumber', text: ':123', address: ':', valueText: '123' });
    expect(block.value?.raw).toBe('123');
    expect(word).toMatchObject({ kind: 'word', address: 'G' });
  });

  it('stands where a block number stands: behind a skip mark, and the line may hold nothing else', () => {
    expect(code(tokenizeLine('/1 :124 G1', sinumerik).tokens).map((token) => `${token.kind}:${token.text}`)).toEqual([
      'skip:/1',
      'blockNumber::124',
      'word:G1',
    ]);
    expect(kindsOf(':125', sinumerik)).toEqual(['blockNumber']);
    expect(kindsOf('  :126', sinumerik)).toEqual(['blockNumber']);
  });

  it('is found by blockNumberOf, with the prefix inside the span and the digits as the text', () => {
    expect(blockNumberOf(':123 G1', sinumerik)).toEqual({ value: 123, text: '123', start: 0, end: 4 });
    expect(blockNumberOf('/1 :124 G1', sinumerik)).toMatchObject({ value: 124, start: 3, end: 7 });
    expect(blockNumberOf('N10 G1', sinumerik)).toEqual({ value: 10, text: '10', start: 0, end: 3 });
  });

  it('is left to the tape marker where the profile names no prefix', () => {
    expect(code(tokenizeLine(':1234', fanuc).tokens)[0]).toMatchObject({ kind: 'programMarker', address: ':', valueText: '1234' });
    const bare = without(sinumerik, (syntax) => delete (syntax.blockNumber as Record<string, unknown>).mainPrefix);
    expect(code(tokenizeLine(':123 G1', bare).tokens)[0]).toMatchObject({ kind: 'programMarker', text: ':123' });
    expect(blockNumberOf(':123 G1', bare)).toBeNull();
  });

  it('reads whatever prefix the profile gives, and never one elsewhere in the block', () => {
    const plus = without(sinumerik, (syntax) => ((syntax.blockNumber as Record<string, unknown>).mainPrefix = '+'));
    expect(code(tokenizeLine('+7 G1', plus).tokens)[0]).toMatchObject({ kind: 'blockNumber', address: '+', valueText: '7' });
    // Away from the head of the block a `:` is the operator it always was.
    expect(kindsOf('G1 X10 :5', sinumerik)).not.toContain('blockNumber');
  });

  it('does not make a sequence name of the prefix, which only the block-number prefix can start', () => {
    expect(kindsOf(':LAP1 G1', okuma)).not.toContain('label');
    expect(kindsOf(':LAP1 G1', sinumerik)).not.toContain('blockNumber');
  });
});

describe('an indexed assignment (`assignmentIndex`)', () => {
  const siemens = (line: string): NcToken[] => code(tokenizeLine(line, sinumerik).tokens);

  it('is one word whose address stays the name, with the index beside it', () => {
    const [limit] = siemens('LIMS[2]=1800');
    expect(limit).toMatchObject({ kind: 'word', text: 'LIMS[2]=1800', address: 'LIMS', index: '2', valueText: '1800' });
    expect(limit.value?.raw).toBe('1800');
    expect(siemens('S[SPI]=300')[0]).toMatchObject({ address: 'S', index: 'SPI', valueText: '300' });
    expect(siemens('FA[X]=200')[0]).toMatchObject({ address: 'FA', index: 'X', valueText: '200' });
    expect(siemens('M[2]=3')[0]).toMatchObject({ address: 'M', index: '2', valueText: '3' });
  });

  it('takes the blanks around the index and the `=` out of the index and keeps them in the text', () => {
    const [word] = siemens('S[ SPI ] = 500 M3');
    expect(word).toMatchObject({ text: 'S[ SPI ] = 500', address: 'S', index: 'SPI', valueText: '500' });
    expect(siemens('S[ SPI ] = 500 M3')[1]).toMatchObject({ address: 'M', valueText: '3' });
  });

  it('leaves the value null when the right-hand side is no plain number, so nothing can scale it', () => {
    expect(siemens('T[1]="DRILL_8"')[0]).toMatchObject({ address: 'T', index: '1', valueText: '"DRILL_8"', value: null });
    expect(siemens('S[2]=R10*2')[0]).toMatchObject({ address: 'S', index: '2', valueText: 'R10*2', value: null });
    expect(siemens('S[2]=')[0]).toMatchObject({ address: 'S', index: '2', text: 'S[2]=' });
    expect(siemens('S[2]=')[0].valueText).toBeUndefined();
  });

  it('is no other word: a comparison, an empty index, a bracket that is not closed, or no `=` behind it', () => {
    expect(siemens('X[1]==5')[0]).toMatchObject({ address: 'X', valueText: '[1]' });
    expect(siemens('X[1]==5')[0].index).toBeUndefined();
    expect(siemens('S[]=3')[0].index).toBeUndefined();
    expect(siemens('S[2')[0].index).toBeUndefined();
    expect(siemens('DEF REAL ARR[10]').map((token) => token.kind)).toEqual(['keyword', 'keyword', 'variable', 'expression']);
  });

  it('asks the profile whether the name takes an `=`, and sets nothing without the field', () => {
    const narrow = without(sinumerik, (syntax) => (syntax.assignment = '(?:LIMS|S)(?=\\s*=(?!=))'));
    expect(code(tokenizeLine('LIMS[2]=1800', narrow).tokens)[0].index).toBe('2');
    expect(code(tokenizeLine('FA[X]=200', narrow).tokens)[0].index).toBeUndefined();
    const off = without(sinumerik, (syntax) => delete syntax.assignmentIndex);
    expect(code(tokenizeLine('LIMS[2]=1800', off).tokens).map((token) => token.kind)).toEqual([
      'unknown',
      'expression',
      'operator',
      'word',
    ]);
    // Okuma declares no index, so its lines read as they did.
    expect(code(tokenizeLine('SB=1200', okuma).tokens)[0].index).toBeUndefined();
  });

  it('is also read by the milling profile, which inherits the syntax', () => {
    expect(code(tokenizeLine('LIMS[2]=3000', sinumerikMill).tokens)[0]).toMatchObject({ address: 'LIMS', index: '2' });
  });
});

describe('an exponent inside a number (`exponentMarker`)', () => {
  const siemens = (line: string): NcToken[] => code(tokenizeLine(line, sinumerik).tokens);

  it('belongs to the value of its word, which then computes as nothing', () => {
    expect(siemens('G1 X1.5EX3 Y2EX-4')[1]).toMatchObject({ address: 'X', valueText: '1.5EX3', value: null });
    expect(siemens('G1 X1.5EX3 Y2EX-4')[2]).toMatchObject({ address: 'Y', valueText: '2EX-4', value: null });
    expect(siemens('X=1.5EX3')[0]).toMatchObject({ address: 'X', valueText: '1.5EX3', value: null });
    expect(siemens('R1=2.5EX2').map((token) => token.text)).toEqual(['R1', '=', '2.5EX2']);
    expect(siemens('X-1.5EX+3')[0]).toMatchObject({ valueText: '-1.5EX+3', value: null });
  });

  it('is read in lower case too, as the rest of the dialect is', () => {
    expect(siemens('X1.5ex3')[0]).toMatchObject({ valueText: '1.5ex3' });
  });

  it('needs a digit behind the marker: a lone `EX` is what it was', () => {
    expect(siemens('G1 X1EX Y1').map((token) => token.text)).toEqual(['G1', 'X1', 'EX', 'Y1']);
    expect(siemens('X1EX+ Y1').map((token) => token.text)).toEqual(['X1', 'EX', '+', 'Y1']);
  });

  it('reads the letters from the profile, and nothing without them', () => {
    const e = without(sinumerik, (syntax) => (syntax.exponentMarker = 'E'));
    expect(code(tokenizeLine('X1.5E3', e).tokens)[0]).toMatchObject({ valueText: '1.5E3', value: null });
    const off = without(sinumerik, (syntax) => delete syntax.exponentMarker);
    expect(code(tokenizeLine('X1.5EX3', off).tokens).map((token) => token.text)).toEqual(['X1.5', 'EX3']);
    expect(code(tokenizeLine('X1.5EX3', fanuc).tokens).map((token) => token.text)).toEqual(['X1.5', 'E', 'X3']);
  });

  it('is part of the milling profile as well', () => {
    expect(code(tokenizeLine('X1.5EX3', sinumerikMill).tokens)[0].valueText).toBe('1.5EX3');
  });
});

describe('several skip levels on one block', () => {
  const marks = (line: string, cp: CompiledProfile): string[] =>
    code(tokenizeLine(line, cp).tokens)
      .filter((token) => token.kind === 'skip')
      .map((token) => token.text);

  it('is one skip token per mark, wherever the profile takes a level', () => {
    expect(marks('/1 /3 N20 G1 X10.', fanuc)).toEqual(['/1', '/3']);
    expect(marks('/1/3 G1', fanuc)).toEqual(['/1', '/3']);
    expect(marks('/0 /9 N30 G0', sinumerik)).toEqual(['/0', '/9']);
    expect(marks('/2 /4 /6 G0', sinumerik)).toEqual(['/2', '/4', '/6']);
    expect(marks('/1 /3 N20 G1', lathe)).toEqual(['/1', '/3']);
  });

  it('reads the block number behind the marks as a block number', () => {
    expect(code(tokenizeLine('/1 /3 N20 G1', fanuc).tokens)[2]).toMatchObject({ kind: 'blockNumber', valueText: '20' });
    expect(code(tokenizeLine('/1 /3 N20 G1', sinumerik).tokens)[2]).toMatchObject({ kind: 'blockNumber', valueText: '20' });
    expect(blockNumberOf('/1 /3 N20 G1', fanuc)).toMatchObject({ value: 20, start: 6, end: 9 });
    expect(blockNumberOf('/1 /3 N20 G1', sinumerik)).toMatchObject({ value: 20, start: 6, end: 9 });
  });

  it('is only for a skip mark that takes a level', () => {
    // Okuma's `/` carries no level, so a second one is what it was: a division operator.
    expect(marks('/ /3 G1', okuma)).toEqual(['/']);
    expect(code(tokenizeLine('/ /3 G1', okuma).tokens)[1]).toMatchObject({ kind: 'operator', text: '/' });
    expect(marks('/ /3 G1', klartext)).toEqual(['/']);
  });

  it('leaves a single mark and a mark behind the block number as they were', () => {
    expect(marks('/1 N10 G1', fanuc)).toEqual(['/1']);
    expect(marks('N120/G0X0Y0', fanuc)).toEqual(['/']);
  });
});

describe('the macro function and print names are keywords of the Fanuc profile', () => {
  it('keeps `FIX[` from being an F, an I and an X word, and `POPEN` from being five', () => {
    expect(code(tokenizeLine('#1=FIX[#2]', fanuc).tokens).map((token) => `${token.kind}:${token.text}`)).toEqual([
      'variable:#1',
      'operator:=',
      'keyword:FIX',
      'expression:[#2]',
    ]);
    expect(code(tokenizeLine('POPEN', fanuc).tokens).map((token) => `${token.kind}:${token.text}`)).toEqual(['keyword:POPEN']);
    expect(code(tokenizeLine('DPRNT[X#1[53]]', fanuc).tokens).map((token) => `${token.kind}:${token.text}`)).toEqual([
      'keyword:DPRNT',
      'expression:[X#1[53]]',
    ]);
  });

  it('does the same on the lathe, which inherits them, and not without the data', () => {
    expect(kindsOf('#1=ROUND[#2]', lathe)).toEqual(['variable', 'operator', 'keyword', 'expression']);
    const old = without(fanuc, (syntax) => (syntax.keywords = ['GOTO', 'IF']));
    // M12.5: without the keyword the name is plain text (`syntax.plainTextRun`), one unknown token.
    expect(code(tokenizeLine('POPEN', old).tokens).map((token) => `${token.kind}:${token.text}`)).toEqual(['unknown:POPEN']);
  });

  it('ends a keyword at a letter, so an address word that starts like one stays a word', () => {
    expect(code(tokenizeLine('G1 X10. F100.', fanuc).tokens).map((token) => token.kind)).toEqual(['word', 'word', 'word']);
    expect(code(tokenizeLine('G0 ABSX10', fanuc).tokens)[1].kind).not.toBe('keyword');
  });
});

describe('the Klartext PLANE, TCPM and tilting words are keywords', () => {
  it('reads each as one keyword, `REFPNT TIP-TIP` and `F TCP` included', () => {
    const texts = (line: string): string[] =>
      code(tokenizeLine(line, klartext).tokens)
        .filter((token) => token.kind === 'keyword')
        .map((token) => token.address ?? '');
    expect(texts('81 FUNCTION TCPM F TCP AXIS SPAT PATHCTRL VECTOR REFPNT TIP-TIP')).toEqual([
      'FUNCTION TCPM',
      'F TCP',
      'AXIS SPAT',
      'PATHCTRL VECTOR',
      'REFPNT TIP-TIP',
    ]);
    expect(texts('85 PLANE EULER EULPR+0 EULNU+30 EULROT+0 TABLE ROT SEQ+ MB MAX F2000')).toEqual([
      'PLANE EULER',
      'TABLE ROT',
      'SEQ+',
      'MB',
      'MAX',
    ]);
  });

  it('leaves the angle words values, and the feed word a feed word', () => {
    const tokens = code(tokenizeLine('85 PLANE EULER EULPR+0 SEQ- F2000', klartext).tokens);
    expect(tokens[2]).toMatchObject({ kind: 'word', address: 'EULPR', valueText: '+0' });
    expect(tokens[4]).toMatchObject({ kind: 'word', address: 'F', valueText: '2000' });
    expect(code(tokenizeLine('9 L X+60 RL F800', klartext).tokens).at(-1)).toMatchObject({ kind: 'word', address: 'F' });
  });
});

describe('the short Sinumerik transfer header', () => {
  it('is one program marker, like the long one', () => {
    for (const cp of [sinumerik, sinumerikMill]) {
      expect(code(tokenizeLine('%MYPROG_MPF', cp).tokens)).toMatchObject([{ kind: 'programMarker', text: '%MYPROG_MPF' }]);
      expect(code(tokenizeLine('%_N_PART_SPF', cp).tokens)).toMatchObject([{ kind: 'programMarker', text: '%_N_PART_SPF' }]);
      expect(code(tokenizeLine('%MYPROG_MPF ; PART', cp).tokens).map((token) => token.kind)).toEqual(['programMarker', 'comment']);
    }
  });

  it('is not a header when the line says something else', () => {
    expect(code(tokenizeLine('%MYPROG', sinumerik).tokens)[0].text).toBe('%');
    expect(code(tokenizeLine('G1 %MYPROG_MPF', sinumerik).tokens).map((token) => token.kind)).not.toContain('programMarker');
  });
});

describe('the end of block `;` and a name that starts with digits', () => {
  it('reads the ISO end-of-block character as an operator where `;` is no comment', () => {
    for (const cp of [fanuc, lathe, okuma]) {
      expect(code(tokenizeLine('G0 G18 G21 G40;', cp).tokens).at(-1)).toMatchObject({ kind: 'operator', text: ';' });
      expect(code(tokenizeLine(';', cp).tokens)).toMatchObject([{ kind: 'operator' }]);
      expect(kindsOf('G1 X10.;(NOTE)', cp)).toEqual(['word', 'word', 'operator', 'comment']);
    }
  });

  it('is still the start of a comment in the dialects that use it for one', () => {
    expect(kindsOf('G1 X10 ;CUT', sinumerik)).toEqual(['word', 'word', 'comment']);
    expect(kindsOf('5 L X+1 ; NOTE', klartext)).toEqual(['blockNumber', 'keyword', 'word', 'comment']);
  });

  it('keeps a Klartext program name that starts with a number in one piece', () => {
    expect(code(tokenizeLine('0 BEGIN PGM 2.5D_MILLING MM', klartext).tokens).map((token) => `${token.kind}:${token.text}`)).toEqual([
      'blockNumber:0',
      'keyword:BEGIN PGM',
      // M12.5: a `text` token by `syntax.freeText`; without it the number rule keeps it whole.
      'text:2.5D_MILLING',
      'keyword:MM',
    ]);
    expect(textsOf('99 END PGM 5X_MILLING MM', klartext)).toEqual(['99', 'END PGM', '5X_MILLING', 'MM']);
    const bare = without(klartext, (syntax) => delete syntax.freeText);
    expect(kindsOf('0 BEGIN PGM 2.5D_MILLING MM', bare)).toEqual(['blockNumber', 'keyword', 'unknown', 'keyword']);
  });

  // M13 review NC-7: a name typed before its unit, and the program of a cycle 12 call, are text.
  it('reads a program name with nothing behind it yet, and the program of CYCL DEF 12.1, as text', () => {
    expect(textsOf('0 BEGIN PGM part1', klartext)).toEqual(['0', 'BEGIN PGM', 'part1']);
    expect(kindsOf('9 END PGM part1', klartext)).toEqual(['blockNumber', 'keyword', 'text']);
    expect(kindsOf('0 BEGIN PGM part1 MM', klartext)).toEqual(['blockNumber', 'keyword', 'text', 'keyword']);
    expect(kindsOf('0 BEGIN PGM part1 m', klartext)).not.toContain('text');
    expect(code(tokenizeLine('6 CYCL DEF 12.1 PGM part2', klartext).tokens).map((token) => `${token.kind}:${token.text}`)).toEqual([
      'blockNumber:6',
      'keyword:CYCL DEF',
      'word:12.1',
      'word:PGM',
      'text:part2',
    ]);
  });

  // 5b-07: `S500` in the name was a word, so a scale command changed the name.
  it('reads a name with blanks up to the end of the block, a comment or a quotation mark', () => {
    expect(textsOf('7 CYCL DEF 12.1 PGM PART S500', klartext).at(-1)).toBe('PART S500');
    expect(textsOf('7 SEL PATTERN PART S500 F900 ; S1', klartext)).toEqual(['7', 'SEL', 'PATTERN', 'PART S500 F900', '; S1']);
    expect(textsOf('7 CALL PGM TNC:\\A B\\PART S500.H', klartext).at(-1)).toBe('TNC:\\A B\\PART S500.H');
    expect(textsOf('7 SEL CORR-TABLE TCS PART S500', klartext).at(-1)).toBe('TCS PART S500');
    expect(textsOf('7 SEL CORR-TABLE TCS "PART S500"', klartext)).toContain('TCS');
    expect(kindsOf('7 SEL PATTERN "PART S500"', klartext)).not.toContain('text');
  });

  it('leaves a number that is followed by anything but a letter a number', () => {
    expect(code(tokenizeLine('2 BLK FORM 0.1 Z X+0', klartext).tokens)[2]).toMatchObject({ kind: 'word', valueText: '0.1' });
    expect(code(tokenizeLine('5 FN 0: Q1 = +5', klartext).tokens).map((token) => token.text)).toEqual(['5', 'FN', '0', ':', 'Q1', '=', '+5']);
    expect(code(tokenizeLine('20 CALL LBL 7 REP 3', klartext).tokens)[2]).toMatchObject({ kind: 'word', valueText: '7' });
  });
});

// The `subprogram-call` rules of `sinumerik.json` (and so of `sinumerik-mill`) leave the
// control's own commands out of the program map: a predefined procedure is a call of the
// control, not a subprogram. One golden: `tests/fixtures/tokens/sinumerik-call-rules.json`.
describe('a name alone in its block is a call (owner decision of 2026-10-08, M9-3)', () => {
  const shape = (line: string, cp: CompiledProfile): string[][] =>
    code(tokenizeLine(line, cp).tokens).map((token) => [token.kind, token.text, token.address ?? '']);

  it('reads a lone name as a call without arguments, behind a block number, a skip or a label', () => {
    for (const cp of [sinumerik, sinumerikMill]) {
      expect(shape('CYCLE800', cp)).toEqual([['call', 'CYCLE800', 'CYCLE800']]);
      expect(shape('/1 N10 HOME ; BACK', cp)).toEqual([
        ['skip', '/1', ''],
        ['blockNumber', 'N10', 'N'],
        ['call', 'HOME', 'HOME'],
        ['comment', '; BACK', ''],
      ]);
      expect(shape('START_A: mysub', cp).at(-1)).toEqual(['call', 'mysub', 'MYSUB']);
      expect(tokenizeLine('CYCLE800', cp).tokens[0].valueText).toBeUndefined();
    }
  });

  it('keeps a name among other words, and every keyword, what it was', () => {
    expect(kindsOf('N10 G2 X10 Y10 CR15', sinumerik).at(-1)).toBe('unknown');
    expect(kindsOf('MYSUB P3', sinumerik)).toEqual(['unknown', 'word']);
    expect(kindsOf('N20 TRAFOOF', sinumerik)).toEqual(['blockNumber', 'keyword']);
    expect(kindsOf('GOTOF LOOP_A', sinumerik)).toEqual(['keyword', 'label']);
    expect(kindsOf('LOOP_A:', sinumerik)).toEqual(['label']);
    expect(kindsOf('XNOW=62', sinumerik)).toEqual(['word']);
  });

  it('needs `calls`: Okuma, which has names but no calls, keeps a lone name unknown', () => {
    expect(kindsOf('DIA1', okuma)).toEqual(['unknown']);
    expect(kindsOf('N10 HOME', without(sinumerik, (syntax) => delete syntax.calls))).toEqual(['blockNumber', 'unknown']);
  });
});

describe('a mark that addresses the value behind it (`symbolAddresses`, M9-2)', () => {
  it('reads Klartext `#5` and `#Q5` as one word with the address `#`', () => {
    expect(code(tokenizeLine('13 CYCL DEF 7.1 #5', klartext).tokens).at(-1)).toMatchObject({ kind: 'word', address: '#', valueText: '5' });
    expect(code(tokenizeLine('13 CYCL DEF 7.1 #Q5', klartext).tokens).at(-1)).toMatchObject({ kind: 'word', address: '#', valueText: 'Q5' });
    expect(kindsOf('13 CYCL DEF 7.1 # 5', klartext).slice(-2)).toEqual(['unknown', 'word']);
  });

  it('is opt-in: without the field `#5` is what it was, and Fanuc `#101` stays a variable', () => {
    expect(kindsOf('13 CYCL DEF 7.1 #5', without(klartext, (syntax) => delete syntax.symbolAddresses)).slice(-2)).toEqual(['unknown', 'word']);
    expect(kindsOf('#101=5', fanuc)).toEqual(['variable', 'operator', 'word']);
    expect(fanuc.profile.syntax.symbolAddresses).toBeUndefined();
  });
});

describe('the Sinumerik call-rule exclusions', () => {
  interface CallCase {
    line: string;
    call: string | null;
  }
  const cases = JSON.parse(
    readFileSync(fileURLToPath(new URL('../../../../tests/fixtures/tokens/sinumerik-call-rules.json', import.meta.url)), 'utf8'),
  ) as CallCase[];

  it.each([
    ['sinumerik', sinumerik],
    ['sinumerik-mill', sinumerikMill],
  ])('lists as a call exactly what %s calls, and nothing the control itself does', (_id, cp: CompiledProfile) => {
    for (const entry of cases) {
      const index = new OutlineIndex(cp);
      index.reset([entry.line]);
      const call = index.items().find((item) => item.kind === 'subprogram-call');
      expect(call?.text ?? null, entry.line).toBe(entry.call);
    }
  });

  it('has cases on both sides, so a rule cannot swallow everything or nothing', () => {
    expect(cases.filter((entry) => entry.call !== null).length).toBeGreaterThanOrEqual(8);
    expect(cases.filter((entry) => entry.call === null).length).toBeGreaterThanOrEqual(15);
  });
});

describe('P4h: the extra axes of a machine (§6.10 rule 13; T123)', () => {
  interface ExtraAxisGolden {
    profiles: string[];
    extraAxisNames: string[];
    lines: { line: string; tokens: Record<string, unknown>[]; plain: Record<string, unknown>[] }[];
  }
  const golden = JSON.parse(
    readFileSync(fileURLToPath(new URL('../../../../tests/fixtures/tokens/sinumerik-extra-axes.json', import.meta.url)), 'utf8'),
  ) as ExtraAxisGolden;
  const raw = (id: string): Profile => (BUILTIN_PROFILE_JSON.find((entry) => (entry as Profile).id === id) ?? {}) as Profile;
  const withAxes = (id: string): CompiledProfile =>
    compileProfile({ ...raw(id), syntax: { ...raw(id).syntax, extraAxisNames: golden.extraAxisNames } } as Profile);
  const shaped = (line: string, cp: CompiledProfile): Record<string, unknown>[] =>
    code(tokenizeLine(line, cp).tokens).map((token) => {
      const out: Record<string, unknown> = { kind: token.kind, text: token.text };
      for (const key of ['address', 'valueText', 'incremental', 'index'] as const) if (token[key] !== undefined) out[key] = token[key];
      return out;
    });

  it.each(golden.profiles)('%s reads every line as the shared golden says, with and without the extra axes', (id) => {
    const extra = withAxes(id);
    const plain = compileProfile(raw(id));
    for (const entry of golden.lines) {
      expect(shaped(entry.line, extra), entry.line).toEqual(entry.tokens);
      expect(shaped(entry.line, plain), entry.line).toEqual(entry.plain);
    }
  });

  it('changes some lines and leaves the others exactly as they were', () => {
    const changed = golden.lines.filter((entry) => JSON.stringify(entry.tokens) !== JSON.stringify(entry.plain));
    expect(changed.length).toBeGreaterThanOrEqual(10);
    expect(golden.lines.length - changed.length).toBeGreaterThanOrEqual(10);
  });

  it('gives the word the name as listed and reads the value like any address', () => {
    const cp = withAxes('sinumerik');
    const [aa] = code(tokenizeLine('aa-12.5', cp).tokens);
    expect([aa.kind, aa.address, aa.valueText, aa.value?.raw]).toEqual(['word', 'AA', '-12.5', '-12.5']);
    // A case-sensitive profile compares the name as written.
    const strict = compileProfile({
      ...raw('sinumerik'),
      syntax: { ...raw('sinumerik').syntax, caseSensitive: true, extraAxisNames: ['AA'] },
    } as Profile);
    expect(code(tokenizeLine('AA5', strict).tokens).map((t) => t.address)).toEqual(['AA']);
    expect(code(tokenizeLine('aa5', strict).tokens)[0].address).not.toBe('AA');
  });
});

// ---------------------------------------------------------------------------
// M12.5 (§7.16 #179, WP-RP2): the seven `syntax` fields for names and free text. The
// goldens hold the lines of the plan (both tokenizers); the sentences below hold the edges
// of each rule, and that each one is the profile's data: without the field, the line reads
// as it did before. Every line is synthetic, written for gEdit.
// ---------------------------------------------------------------------------

const pairsOf = (line: string, cp: CompiledProfile): string[] =>
  code(tokenizeLine(line, cp).tokens).map((token) => `${token.kind}:${token.text}`);

describe('text the control keeps and shows (`freeText`, `text` tokens)', () => {
  it('reads the Klartext cycle name, program name and paths as one text token each', () => {
    expect(pairsOf('12 CYCL DEF 207 TAP.-RIGID NEW ~', klartext)).toEqual([
      'blockNumber:12',
      'keyword:CYCL DEF',
      'word:207',
      'text:TAP.-RIGID NEW',
      'continuation:~',
    ]);
    expect(pairsOf('0 BEGIN PGM 7-AXLE PART MM', klartext)).toEqual(['blockNumber:0', 'keyword:BEGIN PGM', 'text:7-AXLE PART', 'keyword:MM']);
    expect(pairsOf('3 CALL PGM TNC:\\PARTS\\SUB1.H', klartext).at(-1)).toBe('text:TNC:\\PARTS\\SUB1.H');
    expect(pairsOf('4 FN 16: F-PRINT TNC:\\A.A / SCREEN:', klartext).at(-1)).toBe('text:F-PRINT TNC:\\A.A / SCREEN:');
    expect(pairsOf('/5 CYCL DEF 200 DRILLING', klartext).at(-1)).toBe('text:DRILLING');
  });

  it('leaves the values of a sub-block, an empty cycle line and a cycle in the middle of a block alone', () => {
    expect(kindsOf('6 CYCL DEF 7.1 X+12.5', klartext)).toEqual(['blockNumber', 'keyword', 'word', 'word']);
    expect(kindsOf('7 CYCL DEF 19.1', klartext)).toEqual(['blockNumber', 'keyword', 'word']);
    expect(kindsOf('8 CYCL DEF 200 Q200=2', klartext)).toEqual(['blockNumber', 'keyword', 'word', 'variable', 'operator', 'word']);
    expect(kindsOf('9 L X+1 CYCL DEF 200 DRILLING', klartext)).not.toContain('text');
    expect(pairsOf('10 CYCL DEF 200 DRILLING Q200=2', klartext).slice(3, 5)).toEqual(['text:DRILLING', 'variable:Q200']);
  });

  it('takes nothing for a text group that is empty, and reads in front of the text only up to it', () => {
    const empty = without(klartext, (syntax) => (syntax.freeText = ['CYCL\\s+DEF\\s+\\d+\\s*(?<text>[A-Z]*)']));
    expect(kindsOf('5 CYCL DEF 200', empty)).toEqual(['blockNumber', 'keyword', 'word']);
    const inside = without(klartext, (syntax) => (syntax.freeText = ['L\\s+X(?<text>\\d+)']));
    expect(pairsOf('5 L X10', inside)).toEqual(['blockNumber:5', 'keyword:L', 'word:X', 'text:10']);
  });

  it('finds the text where its group is followed by more of the pattern, not only at its end', () => {
    const middle = without(klartext, (syntax) => {
      syntax.freeText = ['FOO\\s+(?<text>[A-Z]+)\\s+BAR'];
      delete syntax.blockStartWords; // `FOO` begins no block of the dialect
    });
    expect(pairsOf('5 FOO ABC BAR', middle)).toEqual(['blockNumber:5', 'word:FOO', 'text:ABC', 'word:BAR']);
  });

  it('is the profile data and nothing else', () => {
    const bare = without(klartext, (syntax) => delete syntax.freeText);
    expect(pairsOf('12 CYCL DEF 207 TAP.-RIGID NEW ~', bare)).toContain('unknown:TAP.-RIGID');
    expect(kindsOf('0 BEGIN PGM INCHJOB INCH', bare)).toEqual(['blockNumber', 'keyword', 'word', 'keyword']);
  });
});

describe('a word with its value behind a colon (`colonWords`)', () => {
  it('reads the listed names, with a number or a word as the value', () => {
    const [vconst, vc] = code(tokenizeLine('14 FUNCTION TURNDATA SPIN VCONST:ON VC:120 SMAX3000', klartext).tokens).slice(4, 6);
    expect(vconst).toMatchObject({ kind: 'word', text: 'VCONST:ON', address: 'VCONST', valueText: 'ON' });
    expect(vconst.value).toBeUndefined();
    expect(vc).toMatchObject({ kind: 'word', text: 'VC:120', address: 'VC', valueText: '120', value: { raw: '120' } });
    expect(code(tokenizeLine('13 CYCL DEF 32.2 HSC-MODE:1 TA0.5', klartext).tokens)[3]).toMatchObject({ address: 'HSC-MODE', valueText: '1' });
    expect(kindsOf('15 FUNCTION TURNDATA SPIN VCONST:OFF ;NOTE', klartext).at(-2)).toBe('word');
  });

  it('takes no name without a value, with more behind the value, or inside another word', () => {
    expect(pairsOf('5 VC: S100', klartext)[1]).not.toMatch(/^word:VC:/);
    expect(pairsOf('5 VC:12A', klartext)[1]).toBe('unknown:VC:12A');
    expect(pairsOf('5 XVC:12', klartext)[1]).toBe('unknown:XVC:12');
  });

  it('is the profile data and nothing else', () => {
    const bare = without(klartext, (syntax) => delete syntax.colonWords);
    expect(pairsOf('5 VC:120', bare)[1]).toBe('unknown:VC:120');
  });
});

describe('the words between the brackets of a pattern (`bracketNames`)', () => {
  // The same lines as `the_words_of_a_pattern_end_at_its_bracket` in lex.rs.
  it.each([
    ['4 PATTERN DEF POS1 (X+25 Y+33.5) POS2 (X+15 Y+3 Z+0)', 'PATTERN DEF|POS1|(|X+25|Y+33.5|)|POS2|(|X+15|Y+3|Z+0|)'],
    ['4 PATTERN DEF POS1(X+25 IY+33,5)POS2( X+15 Y+3 Z+Q5)', 'PATTERN DEF|POS1|(|X+25|IY+33,5|)|POS2|(|X+15|Y+3|Z+Q5|)'],
    ['4 PATTERN DEF PITCHCIRC1 (X+25 D80 NUM8 Z +0)', 'PATTERN DEF|PITCHCIRC1|(|X+25|D80|NUM8|Z|+|0|)'],
    ['4 PATTERN DEF POS1 (X+25 Y+3A) L Y+1)', 'PATTERN DEF|POS1|(|X+25|Y+3A)|L|Y+1)'],
    ['4 CALL PGM POS1(X+1).H', 'CALL PGM|POS1(X+1).H'],
    ['4 Q1 = (Q2 + X5) * SIN(Q3)', 'Q1|=|(|Q2|+|X5)|*|SIN(Q3)'],
    ['4 L X+1 (Y+2)', 'L|X+1|(|Y+2)'],
    ['4 L X+1 ABC1(Y+2)', 'L|X+1|ABC1(Y+2)'],
    ['4 POS1(X+10 Y+2 Z+0)', 'POS1(X+10|Y+2|Z+0)'],
  ])('%s', (line, texts) => {
    expect(textsOf(line, klartext).slice(1)).toEqual(texts.split('|'));
  });

  it('goes on over the lines of the block, and only there', () => {
    const first = tokenizeLine('4 PATTERN DEF POS1 (X+25 ~', klartext);
    const rest = (state?: LineState): string[] => code(tokenizeLine('  Y+33,5) POS2(X+1 ~', klartext, state).tokens).map((token) => token.text);
    expect(rest(first.state)).toEqual(['Y+33,5', ')', 'POS2', '(', 'X+1', '~']);
    expect(rest({ continuation: true })).toEqual(['Y+33,5)', 'POS2', '(', 'X+1', '~']);
    expect(tokenizeLine('  Y+33,5) ~', klartext, first.state).state).toEqual({ continuation: true });
    expect(tokenizeLine('4 PATTERN DEF POS1 (X+25', klartext).state).toEqual({ continuation: false });
  });

  it('is the profile data and nothing else', () => {
    const bare = without(klartext, (syntax) => delete syntax.bracketNames);
    expect(textsOf('4 PATTERN DEF POS1(X+25 Z+0)', bare).slice(2)).toEqual(['POS1(X+25', 'Z+0)']);
  });
});

describe('a program named behind a call (`callTargets`)', () => {
  it('reads the name as one program marker', () => {
    expect(pairsOf('N100 CALL OABCD', okuma)).toEqual(['blockNumber:N100', 'keyword:CALL', 'programMarker:OABCD']);
    const marker = code(tokenizeLine('MODIN O12 Q3', okuma).tokens)[1];
    expect(marker).toMatchObject({ kind: 'programMarker', text: 'O12' });
    expect([marker.address, marker.valueText]).toEqual([undefined, undefined]);
    expect(pairsOf('CALL OSUB (ROUGH)', okuma)).toEqual(['keyword:CALL', 'programMarker:OSUB', 'comment:(ROUGH)']);
  });

  it('takes no name that runs on, and nothing behind another keyword', () => {
    // B1: a subprogram name may run to 16 characters (the control's optional parameter);
    // one longer than that runs on and is no name.
    expect(pairsOf('CALL OSUBPROGRAM12345', okuma)).toEqual(['keyword:CALL', 'programMarker:OSUBPROGRAM12345']);
    expect(kindsOf('CALL O12345678901234567', okuma)).toEqual(['keyword', 'word']);
    expect(kindsOf('GOTO OABCD', okuma)).not.toContain('programMarker');
  });

  it('is the profile data and nothing else', () => {
    const bare = without(okuma, (syntax) => delete syntax.callTargets);
    expect(pairsOf('N100 CALL OABCD', bare).at(-1)).toBe('unknown:OABCD');
  });
});

describe('a jump target (`labelAfter`)', () => {
  it('reads the name behind a jump keyword as a label', () => {
    expect(code(tokenizeLine('N30 IF $P_SIM GOTOF SKIPSIM', sinumerik).tokens).at(-1)).toMatchObject({ kind: 'label', address: 'SKIPSIM' });
    expect(kindsOf('GOTOC LOOP_A ;LATER', sinumerik)).toEqual(['keyword', 'label', 'comment']);
    expect(kindsOf('GOTO END_1', sinumerikMill)).toEqual(['keyword', 'label']);
  });

  it('leaves a block number, a string, an expression and a call behind the jump what they are', () => {
    expect(code(tokenizeLine('N45 GOTOB N10', sinumerik).tokens).at(-1)).toMatchObject({ kind: 'word', address: 'N', valueText: '10' });
    expect(kindsOf('N40 GOTOF "STEP_"<<COUNTER', sinumerik)).toEqual(['blockNumber', 'keyword', 'string', 'operator', 'operator', 'unknown']);
    expect(kindsOf('GOTOF MARK(1)', sinumerik)).toEqual(['keyword', 'call']);
    expect(kindsOf('GOTOF 100', sinumerik)).toEqual(['keyword']);
    // Integration: an R parameter is a variable (a computed target), not a label.
    expect(kindsOf('GOTOF R10', sinumerik)).toEqual(['keyword', 'variable']);
    expect(kindsOf('GOTOF R10X', sinumerik)).toEqual(['keyword', 'label']);
    expect(kindsOf('GOTOF IF', sinumerik)).toEqual(['keyword', 'keyword']);
  });

  it('is the profile data and nothing else', () => {
    const bare = without(sinumerik, (syntax) => delete syntax.labelAfter);
    expect(kindsOf('GOTOF SKIPSIM', bare)).toEqual(['keyword', 'unknown']);
  });
});

describe('the names a declaration declares (`declareAfter`)', () => {
  it('reads each declared name as a variable, sizes and initial values apart', () => {
    expect(pairsOf('N12 DEF REAL WIDTH, DEPTH=2.5, AREA[3]', sinumerik)).toEqual([
      'blockNumber:N12',
      'keyword:DEF',
      'keyword:REAL',
      'variable:WIDTH',
      'operator:,',
      'variable:DEPTH',
      'operator:=',
      'word:2.5',
      'operator:,',
      'variable:AREA',
      'expression:[3]',
    ]);
    expect(kindsOf('N14 DEF STRING[16] STEPNAME="START"', sinumerik)).toEqual(['blockNumber', 'keyword', 'keyword', 'expression', 'variable', 'operator', 'string']);
    expect(kindsOf('DEF INT A,B', sinumerik)).toEqual(['keyword', 'keyword', 'variable', 'operator', 'variable']);
  });

  it('declares nothing behind the declaring keyword itself, in the middle of a block, or on a later line', () => {
    expect(pairsOf('DEF CHAN INT LIMIT', sinumerik)).toEqual(['keyword:DEF', 'unknown:CHAN', 'keyword:INT', 'variable:LIMIT']);
    expect(kindsOf('N10 IF R1>1 DEF INT AB', sinumerik).at(-1)).toBe('unknown');
    expect(kindsOf('N20 IF COUNTER>1', sinumerik)[2]).toBe('unknown');
  });

  it('is the profile data and nothing else', () => {
    const bare = without(sinumerik, (syntax) => delete syntax.declareAfter);
    expect(kindsOf('N10 DEF INT COUNTER', bare).at(-1)).toBe('unknown');
  });
});

describe('free text outside a comment (`plainTextRun`)', () => {
  it('reads a run of plain words as one unknown token up to the next word with a value or keyword', () => {
    expect(pairsOf('M797 SPINDLE ONE DONE', fanuc)).toEqual(['word:M797', 'unknown:SPINDLE ONE DONE']);
    expect(pairsOf('N20 M01 CHECK INSERT X10.', lathe).slice(2)).toEqual(['unknown:CHECK INSERT', 'word:X10.']);
    expect(pairsOf('N30 M00 PART LOADED GOTO 40', fanuc).slice(2)).toEqual(['unknown:PART LOADED', 'keyword:GOTO 40']);
    expect(pairsOf('M990 TRANSFER OK S 500', lathe).slice(1)).toEqual(['unknown:TRANSFER OK', 'word:S 500']);
    expect(pairsOf('m797spindle on', fanuc)).toEqual(['word:m797', 'unknown:spindle on']);
  });

  it('leaves code alone: words with values, two letters, keywords and the other dialects', () => {
    expect(kindsOf('G28 U0 W0', lathe)).toEqual(['word', 'word', 'word']);
    expect(kindsOf('G1 AB', fanuc)).toEqual(['word', 'word', 'word']);
    expect(kindsOf('#1=SQRT[#2]', fanuc)).toEqual(['variable', 'operator', 'keyword', 'expression']);
    expect(kindsOf('G65 P9010 A1. B2.', fanuc)).toEqual(['word', 'word', 'word', 'word']);
    expect(pairsOf('N10 G0 X10. (SPINDLE ONE)', fanuc).at(-1)).toBe('comment:(SPINDLE ONE)');
  });

  it('is the profile data and nothing else', () => {
    const bare = without(fanuc, (syntax) => delete syntax.plainTextRun);
    // Letter by letter, with the `LE` of `SPINDLE` and the `NE` of `ONE` read as comparisons.
    expect(textsOf('M797 SPINDLE ONE', bare)).toEqual(['M797', 'S', 'P', 'I', 'N', 'D', 'LE', 'O', 'NE']);
  });
});

describe('a dialect without a tape (`tapeMarker: false`)', () => {
  it('reads a lone `%` as no program marker on Klartext, and as one on the ISO dialects', () => {
    expect(kindsOf('%', klartext)).toEqual(['operator']);
    expect(kindsOf('7 Q1=+100 ;INPUT 50...150 %', klartext).at(-1)).toBe('comment');
    expect(kindsOf('%', fanuc)).toEqual(['programMarker']);
    expect(kindsOf('%', lathe)).toEqual(['programMarker']);
  });

  it('is the profile data and nothing else', () => {
    const bare = without(klartext, (syntax) => delete syntax.tapeMarker);
    expect(kindsOf('%', bare)).toEqual(['programMarker']);
  });
});

describe('the M12.5 keywords and system variables', () => {
  it('reads the Siemens single-block, display and approach commands as keywords, not calls', () => {
    for (const line of ['SBLOF', 'N20 SBLON', 'DISPLOF', 'N22 DISPLON']) expect(kindsOf(line, sinumerik).at(-1), line).toBe('keyword');
    expect(kindsOf('N50 G1 G41 CFC NORM X10 Y10', sinumerik)).toEqual(['blockNumber', 'word', 'word', 'keyword', 'keyword', 'word', 'word']);
    expect(code(tokenizeLine('N55 G1 G42 KONTC X0', sinumerikMill).tokens)[3]).toMatchObject({ kind: 'keyword', address: 'KONTC' });
    expect(kindsOf('NORMAL=1', sinumerik)).toEqual(['word']);
  });

  it('reads the Okuma drawing commands, NOEX and the tool-data variables', () => {
    expect(kindsOf('N5 DRAW', okuma)).toEqual(['blockNumber', 'keyword']);
    expect(kindsOf('N6 CLEAR', okuma)).toEqual(['blockNumber', 'keyword']);
    expect(pairsOf('NOEX VTLL[1]=50 VTLD[1]=8', okuma)).toEqual([
      'keyword:NOEX',
      'variable:VTLL',
      'expression:[1]',
      'operator:=',
      'word:50',
      'variable:VTLD',
      'expression:[1]',
      'operator:=',
      'word:8',
    ]);
  });

  it('reads a sequence name that is exactly a keyword as the keyword, and every other one as a name', () => {
    expect(kindsOf('NOEX V1=2', okuma)[0]).toBe('keyword');
    expect(code(tokenizeLine('NOEX1 G0', okuma).tokens)[0]).toMatchObject({ kind: 'label', address: 'OEX1' });
    expect(code(tokenizeLine('NLAP1 G85', okuma).tokens)[0]).toMatchObject({ kind: 'label', address: 'LAP1' });
    expect(code(tokenizeLine('GOTO NOEX', okuma).tokens).map((token) => token.kind)).toEqual(['keyword', 'keyword']);
  });
});
