// The Fagor CNC 8065/8070 code database (step D7.7 of docs/planning/more-dialects.md). The manual and
// the page of every entry are in docs/planning/syntax/syntax-fagor.md, section 12. It is code help and
// classification: gEdit reads neither positions nor speeds of this language, so no entry carries a mark
// that tells a command how to move, expand or resolve a block.

import { describe, expect, it } from 'vitest';
import raw from './fagor-8065.json';
import profileJson from '$lib/data/profiles/fagor-8065.json';
import { axisWordsOf, frameOf, lookupCode } from '$lib/core/codes/lookup';
import { loadCodeDb, type CodeDbProblem } from '$lib/core/codes/load';
import type { CodeEntry } from '$lib/core/codes/types';
import { t } from '$lib/i18n';
import codesSchema from '../../../../schemas/codes.schema.json';
import { applyCycleForm, cycleFormAt } from '$lib/core/templates';
import { contextAt, openDoc } from '../../../../tests/unit/helpers/hoverDoc';
import { testValidator } from '../../../../tests/unit/helpers/jsonSchema';

const problems: CodeDbProblem[] = [];
const db = loadCodeDb(raw, (problem) => problems.push(problem));
const entry = (code: string): CodeEntry => {
  const found = lookupCode(db, code);
  if (!found) throw new Error(`no entry ${code}`);
  return found;
};
const codesWith = (predicate: (e: CodeEntry) => boolean): string[] => db.codes.filter(predicate).map((e) => e.code);
const range = (from: number, to: number, step = 1): string[] => Array.from({ length: (to - from) / step + 1 }, (_, i) => `G${from + i * step}`);

describe('the code file', () => {
  it('loads without a problem, fits the schema, stands alone and ships no template', () => {
    expect(problems).toEqual([]);
    const schema = testValidator().compile(codesSchema);
    expect(schema(raw) ? [] : schema.errors).toEqual([]);
    expect(raw).not.toHaveProperty('extends');
    expect(raw).not.toHaveProperty('templates');
  });

  it('names each code once, with a label, a help text and the mark that nobody at a machine has checked it', () => {
    expect(new Set(db.codes.map((e) => e.code)).size).toBe(raw.codes.length);
    for (const e of raw.codes) {
      expect(e.review, e.code).toBe('pending');
      expect(e.label.length, e.code).toBeGreaterThan(2);
      expect(e.description, e.code).toMatch(/^[A-Z#$].*[.\])]$/s);
      const key = `assistant.group.${e.group}`;
      expect(t(key), `${e.code} is in group "${e.group}"`).not.toBe(key);
    }
  });

  it('describes every word its profile reads as a statement, a flow word or a function', () => {
    for (const keyword of profileJson.syntax.keywords) expect(lookupCode(db, keyword), keyword).not.toBeNull();
  });

  it('says of the words of a cycle that they come from a manual of the CNC 8070', () => {
    const cycles = codesWith((e) => e.group === 'cycle' && e.code !== 'G80' && (e.params ?? []).length > 0);
    expect(cycles).toEqual([...range(81, 88), 'G160', 'G161', 'G162', 'G163', 'G164', 'G165', ...cycles.filter((code) => /^G2\d\d$/.test(code))]);
    for (const code of cycles) expect(entry(code).description, code).toContain('CNC 8070');
  });
});

describe('what a code decides', () => {
  it('G84 is a tap that works with the F and the S in force, G63 a thread by its own pitch', () => {
    expect(codesWith((e) => e.tapping === true)).toEqual(['G63', 'G84']);
    expect(codesWith((e) => e.pitchFeed === true)).toEqual(['G63', 'G84']);
    expect(entry('G84').description).toMatch(/active F and S/);
  });

  it('the words behind a builder subroutine, a call with values and a hole pattern are no positions', () => {
    for (const code of [...range(180, 189), ...range(380, 399), ...range(160, 165), '#PCALL', '#MCALL', 'G92', 'G130', 'G158', 'G174', 'G198', 'G199']) expect(axisWordsOf(entry(code)), code).toBe('data');
    for (const code of ['G0', 'G1', 'G2', 'G3', 'G100', 'G81']) expect(axisWordsOf(entry(code)), code).toBeNull();
  });

  it('knows what changes how a position is read', () => {
    expect(codesWith((e) => frameOf(e) === 'open')).toEqual(['G11', 'G12', 'G13', 'G14', 'G72', 'G73', '#CS ON', '#CS NEW', '#ACS ON', '#ACS NEW', '#SCALE', '#ANGAX ON']);
    expect(codesWith((e) => frameOf(e) === 'close')).toEqual(['G10', '#CS OFF', '#ACS OFF', '#ANGAX OFF']);
  });

  it('keeps the modal groups of the manual apart', () => {
    // Two codes of one group replace each other. These pairs do, and the groups do not meet.
    const pairs = [['G0', 'G1'], ['G17', 'G19'], ['G261', 'G262'], ['G264', 'G265'], ['G136', 'G137'], ['G138', 'G139'], ['G90', 'G91'], ['G70', 'G71'], ['G94', 'G95'], ['G96', 'G97'], ['G98', 'G99'], ['G151', 'G152'], ['M41', 'M44']];
    const groups = pairs.map(([a, b]) => {
      expect(entry(a).group, a).toBe(entry(b).group);
      return entry(a).group;
    });
    expect(new Set(groups).size).toBe(groups.length);
  });

  it('describes M8 and M9 as the manual does: named, not explained', () => {
    for (const code of ['M8', 'M9']) expect(entry(code).description, code).toContain('without saying what it switches');
  });

  it('carries no mark a position command acts on', () => {
    for (const e of raw.codes as unknown as Record<string, unknown>[]) {
      expect(e.expand, String(e.code)).toBeUndefined();
      expect((e.sets as Record<string, unknown> | undefined)?.arcDirection, String(e.code)).toBeUndefined();
      expect((e.sets as Record<string, unknown> | undefined)?.compSide, String(e.code)).toBeUndefined();
      for (const param of (e.params ?? []) as Record<string, unknown>[]) expect(param.position ?? param.lengthAlong, `${String(e.code)} ${String(param.address)}`).toBeUndefined();
    }
  });
});

describe('Edit Cycle', () => {
  const edit = (block: string, key: string, value: string) => {
    const lines = ['%PART', 'N20 T1 D1 M6', block];
    const doc = openDoc('fagor-8065', lines.join('\n'));
    const view = { profile: doc.profile, cp: doc.cp, db, machine: doc.machine };
    const input = { line: 3, lineCount: 3, getLine: (n: number) => lines[n - 1] ?? '' };
    const { after } = contextAt(doc, 3);
    const found = cycleFormAt(input, view, after);
    if (found?.ok !== true) throw new Error(`no form: ${block}`);
    return applyCycleForm(found.form, { ...found.form.values, [key]: value }, input, view, after);
  };

  it('changes a word of the cycle and leaves the words of the block and the comment', () => {
    expect(edit('N30 X10 G84 G99 Z2 I-8 K1 R0 NR3 F500 (M6)', 'I', '-12')).toMatchObject({ ok: true, lines: ['N30 X10 G84 G99 Z2 I-12 K1 R0 NR3 F500 (M6)'] });
    expect(edit('N30 G83 Z2 I-3 J4', 'J', '6')).toMatchObject({ ok: true, lines: ['N30 G83 Z2 I-3 J6'] });
  });

  it('leaves a calculated value alone', () => {
    expect(edit('N30 G81 Z2 I[P1*2]', 'I', '-12')).toMatchObject({ ok: false });
    expect(edit('N30 G81 Z2 I[P1*2]', 'Z', '3')).toMatchObject({ ok: true, lines: ['N30 G81 Z3 I[P1*2]'] });
  });
});
