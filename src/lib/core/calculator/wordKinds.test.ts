// The table of word kinds against the code data it was written from: a row whose parameter means
// another thing in the data, or a cycle parameter that nobody sorted, fails here.

import { describe, expect, it } from 'vitest';
import { DBS } from '../../../../tests/unit/helpers/inspectView';
import { loadCodeDb } from '$lib/core/codes/load';
import { WORD_KIND_TABLES } from './wordKinds';

const DIALECTS = Object.keys(WORD_KIND_TABLES).map((dialect) => ({ dialect, db: loadCodeDb(DBS[dialect]), rows: WORD_KIND_TABLES[dialect] }));

/** What the label of a parameter of each kind never says. */
const STRANGE: Record<string, RegExp> = {
  length: /\bangle\b|\bfactor\b|\bdwell at|percent|how many|\bnumber of\b|\b0 (?:off|straight|roughing)\b/i,
  angle: /\bfactor\b|\bdwell\b|\bdepth\b|\bdiameter\b/i,
  time: /\bangle\b|\bdepth\b|\bdiameter\b/i,
  factor: /\bangle\b|\bdwell\b|\bdepth\b|\bcentre\b/i,
  number: /\bfactor\b|\bdwell\b|\bdepth\b|\bdistance\b|\bangle\b|\bradius\b|\bfeed\b/i,
};
/** The unit the data may give such a parameter. */
const UNITS: Record<string, readonly (string | undefined)[]> = { length: [undefined, 'length', 'increment'], angle: [undefined, 'angle'], time: [undefined, 'dwell'], number: [undefined, 'count'], factor: [undefined, 'count'] };

describe('the table of word kinds', () => {
  it('agrees with the labels and the units of the code data', () => {
    const wrong: string[] = [];
    let seen = 0;
    for (const { dialect, db, rows } of DIALECTS) {
      for (const row of rows) {
        const { kind, codes, words } = row;
        // A free row leaves a word to the code that has it for itself.
        // An argument has no unit whatever its label says.
        if (words === 'axes' || words === 'all' || kind === 'argument' || codes === undefined || row.free === true) continue;
        for (const entry of db.codes.filter((entry) => codes.includes(entry.code))) {
          for (const param of (entry.params ?? []).filter((param) => words.includes(param.address))) {
            seen++;
            if (STRANGE[kind].test(param.label) || !UNITS[kind].includes(param.unit)) wrong.push(`${dialect} ${entry.code} ${param.address} ${kind}: ${param.label} (${param.unit})`);
          }
        }
      }
    }
    expect(wrong).toEqual([]);
    expect(seen).toBeGreaterThan(400);
  });

  it('5h-06: Q256 of cycle 209 is a factor of the pitch, and a distance in the other cycles', () => {
    const kinds = (dialect: string, code: string) => WORD_KIND_TABLES[dialect].filter((row) => row.codes?.includes(code) && row.words.includes('Q256')).map((row) => row.kind);
    expect([kinds('heidenhain', 'CYCL DEF 209'), kinds('heidenhain-iso', 'G209')]).toEqual([['factor'], ['factor']]);
    for (const code of ['CYCL DEF 203', 'CYCL DEF 205', 'CYCL DEF 264', 'G203']) expect(kinds('heidenhain', code), code).toEqual(['length']);
  });

  it('has sorted every Q parameter of the Heidenhain cycles it knows', () => {
    const rows = WORD_KIND_TABLES.heidenhain.filter((row) => row.codes !== undefined && row.words !== 'axes' && row.words !== 'all' && row.words.some((word) => /^Q\d/.test(word)));
    const codes = rows[0].codes!;
    const listed = new Set(rows.flatMap((row) => row.words));
    const params = DIALECTS.filter(({ dialect }) => dialect.startsWith('heidenhain')).flatMap(({ db }) => db.codes.filter((entry) => codes.includes(entry.code)).flatMap((entry) => entry.params ?? []));
    const known = new Set(params.map((param) => param.address));
    expect([...listed].filter((word) => !known.has(word))).toEqual([]);
    // A factor, a choice, a count or a percentage: no card has a result for these.
    const left = new Set(params.filter((param) => param.unit === undefined && /^Q\d/.test(param.address) && !listed.has(param.address)).map((param) => param.address));
    expect([...left].sort((a, b) => Number(a.slice(1)) - Number(b.slice(1)))).toEqual(
      [2, 9, 15, 213, 214, 215, 343, 351, 366, 367, 370, 377, 395, 401, 403, 404, 437, 439, 514].map((n) => `Q${n}`),
    );
  });
});
