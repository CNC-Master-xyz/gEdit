// The Fagor CNC 8065/8070 code database (step D7.7 of docs/planning/more-dialects.md). The manual and
// the page of every entry are in docs/planning/syntax/syntax-fagor.md, section 12. It is code help and
// classification: gEdit reads neither positions nor speeds of this language, so no entry carries a mark
// that tells a command how to move, expand or resolve a block.

import { describe, expect, it } from 'vitest';
import raw from './fagor-8065.json';
import profileJson from '$lib/data/profiles/fagor-8065.json';
import { hoverAt } from '$lib/core/codes/hoverText';
import { inspectBlock } from '$lib/core/codes/inspect';
import { axisWordsOf, frameOf, lookupCode } from '$lib/core/codes/lookup';
import { loadCodeDb, type CodeDbProblem } from '$lib/core/codes/load';
import type { CodeEntry, CodeParam } from '$lib/core/codes/types';
import { t } from '$lib/i18n';
import codesSchema from '../../../../schemas/codes.schema.json';
import { applyCycleForm, cycleFormAt } from '$lib/core/templates';
import { checkValue } from '$lib/core/codes/inspect';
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
  it('loads without a problem, fits the schema and stands alone', () => {
    expect(problems).toEqual([]);
    const schema = testValidator().compile(codesSchema);
    expect(schema(raw) ? [] : schema.errors).toEqual([]);
    expect(raw).not.toHaveProperty('extends');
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
  it('G84 and G63 are taps whose F is a feed: the pitch comes from the F and the S in force', () => {
    expect(codesWith((e) => e.tapping === true)).toEqual(['G63', 'G84']);
    expect(codesWith((e) => e.pitchFeed === true)).toEqual([]);
    expect(entry('G84').description).toMatch(/active F and S/);
    expect(entry('G63').description).toMatch(/feed divided by the active speed/);
  });

  it('the words behind a builder subroutine, a call with values and a hole pattern are no positions', () => {
    for (const code of [...range(180, 189), ...range(380, 399), ...range(160, 165), '#PCALL', '#MCALL', 'G92', 'G130', 'G158', 'G174', 'G198', 'G199']) expect(axisWordsOf(entry(code)), code).toBe('data');
    for (const code of ['G0', 'G1', 'G2', 'G3', 'G100', 'G81']) expect(axisWordsOf(entry(code)), code).toBeNull();
  });

  it('owns the words that are no feed, no speed, no tool and no M function', () => {
    for (const code of ['M19', 'G72', 'G74', 'G112', 'G130', 'G132', 'G174']) expect(entry(code).ownWords, code).toEqual(['S']);
    // `G92` does not name an S (page 80), and the S of `G192` is the limit (page 118).
    for (const code of ['G92', 'G192']) expect(entry(code).ownWords, code).toBeUndefined();
    // Only these take a word in front of them: M19 orients the spindles of its block (page 126), and
    // the F of the block is the feed of the corner (173, 175).
    expect(codesWith((e) => e.ownWordsBefore === true).sort()).toEqual(['G36', 'G39', 'M19']);
    expect(entry('G87').ownWords).toContain('M');
    for (const code of ['G160', 'G161', 'G162', 'G163', 'G164', '#PROBE', '#PCALL', 'G180']) expect(entry(code).ownWords, code).toContain('T');
    // A call takes the words behind it only.
    expect(entry('#PCALL').ownWordsBefore).toBeUndefined();
  });

  it('says at which block the feed changes (page 94)', () => {
    expect(entry('G108').description).toMatch(/at the start of the next block\. The block that holds G108 ends at its own feed/);
    expect(entry('G109').description).toMatch(/at the end of this one/);
  });

  it('lets the I of G36 to G39 be left out', () => {
    for (const code of range(36, 39)) {
      expect(entry(code).params, code).toHaveLength(1);
      expect(entry(code).params?.[0].required, code).toBeUndefined();
    }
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

/** The document `lines`, and its inspector view and form at line `line`. */
const at = (lines: string[], line: number) => {
  const doc = openDoc('fagor-8065', lines.join('\n'));
  const view = { profile: doc.profile, cp: doc.cp, db, machine: doc.machine };
  const input = { line, lineCount: lines.length, getLine: (n: number) => lines[n - 1] ?? '' };
  const { after } = contextAt(doc, line);
  return { doc, words: inspectBlock(input, view, null, after).words, form: cycleFormAt(input, view, after) };
};

describe('a word of a cycle or a call that looks like a code', () => {
  const kinds = (block: string) => at(['%PART', 'T1 D1 M6', block], 3).words.map((w) => `${w.written} ${w.kind} ${w.meaning ?? '-'}`);

  it('is no M function and no tool in the inspector', () => {
    expect(kinds('G87 Z2 I-20 J50 K30 M2 Q5')).toEqual([
      'G87 code Rectangular pocket',
      'Z2 cycleParam Reference height, where the feed starts; left out, the present height',
      'I-20 cycleParam Depth',
      'J50 cycleParam Half length of the pocket; the sign is the cutting direction: plus clockwise, minus counter-clockwise',
      'K30 cycleParam Half width of the pocket',
      'M2 cycleParam Kind of corner: 0 square, 1 rounded, 2 chamfered',
      'Q5 cycleParam Radius of the rounding or size of the chamfer',
    ]);
    expect(kinds('#PCALL SLOT M30').at(-1)).not.toMatch(/ code | unknown /);
    expect(kinds('M30 G180 A1')[0]).toBe('M30 code End of program');
  });

  it('is no M function when the pointer rests on it', () => {
    const doc = openDoc('fagor-8065', '%PART');
    const line = 'G87 Z2 I-20 J50 K30 M2 Q5';
    const hover = hoverAt(line, line.indexOf('M2'), doc.cp, db, t);
    expect(hover?.markdown).toBe('**M** \u2014 Kind of corner: 0 square, 1 rounded, 2 chamfered');
    expect(hoverAt('M2', 0, doc.cp, db, t)?.markdown).toContain('End of program');
  });

  it('is a word of the move when it stands in front of the cycle', () => {
    expect(kinds('G2 X160 Y0 I50 J0 G81 Z2 I-20')).toEqual([
      'G2 code Arc, clockwise', 'X160 address X axis', 'Y0 address Y axis',
      'I50 address Centre in the first axis, from the start point under G262, from part zero under G261',
      'J0 address Centre in the second axis',
      'G81 code Drilling', 'Z2 cycleParam Reference height, where the feed starts; left out, the present height', 'I-20 cycleParam Depth',
    ]);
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

  it('refuses a block that also holds a move, or a word of the cycle twice or in front of it', () => {
    for (const block of [
      'N12 G0 X15 Y15 Z25 G81 Z2 I-20',
      'N12 G98 G2 X160 Y0 I50 J0 G81 Z2 I-20',
      'G2 X160 Y0 I50 J0 G83 Z2 I-2 J5',
      'N10 G99 G1 X60 Y0 F1000 S2000 M4 G81 Z2 I-20',
      'G81 Z2 I-20 Z3',
      'X5 Z25 G81 Z2 I-20',
      'I-20 G81 Z2',
      'N12 G81 Z2 I-20 G1 X5',
    ]) {
      expect(at(['%PART', 'T1 D1 M6', block], 3).form, block).toEqual({ ok: false, reason: { key: 'cycleForm.refused.besideMove' } });
    }
    // The move in front of the cycle is a form of the control (cycles manual, page 15).
    expect(t('cycleForm.refused.besideMove')).toMatch(/A move in front of a cycle is valid on the control/);
    expect(t('cycleForm.refused.besideMove')).toMatch(/gEdit does not edit/);
  });

  it('shows and writes the kind of corner of the pocket', () => {
    const block = 'G87 Z2 I-20 J50 K30 M1 Q5 B5';
    const { form } = at(['%PART', 'T1 D1 M6', block], 3);
    expect(form?.ok === true && form.form.values.M).toBe('1');
    expect(edit(block, 'M', '2')).toMatchObject({ ok: true, lines: ['G87 Z2 I-20 J50 K30 M2 Q5 B5'] });
    expect(edit('G87 Z2 I-20 J50 K30', 'M', '2')).toMatchObject({ ok: true, lines: ['G87 Z2 I-20 J50 K30 M2'] });
  });

  it('leaves a calculated value alone', () => {
    expect(edit('N30 G81 Z2 I[P1*2]', 'I', '-12')).toMatchObject({ ok: false });
    expect(edit('N30 G81 Z2 I[P1*2]', 'Z', '3')).toMatchObject({ ok: true, lines: ['N30 G81 Z3 I[P1*2]'] });
  });
});

// 5h-06. CY = the cycles manual of the CNC 8070 (Ref. 0809), Q = its quick reference (Ref. 0706).
describe('5h-06: the hole patterns', () => {
  const words = (code: string): CodeParam[] => entry(code).params ?? [];
  const label = (code: string, address: string) => words(code).find((p) => p.address === address)?.label ?? '';

  it('X and Y of G163 to G165 go from the first point to the centre, not the other way round (CY p.57-65)', () => {
    for (const code of ['G163', 'G164', 'G165']) {
      expect(entry(code).description, code).toMatch(/from this( first)? point to the centre, not the other way round/);
      for (const axis of ['X', 'Y']) expect(label(code, axis), `${code} ${axis}`).toMatch(new RegExp(`^From the first point to the centre, ${axis} \\(signed`));
    }
  });

  it('K alone runs counter-clockwise only when the tool goes straight or at rapid (CY p.57, 60)', () => {
    for (const code of ['G163', 'G164']) expect(label(code, 'K'), code).toBe('Number of points, the first one counted; with C0 or C1 they run counter-clockwise');
  });

  it('A of G165 is the line that halves the chord, and A or I is written (CY p.63-65)', () => {
    expect(label('G165', 'A')).toMatch(/^Angle of the line that halves the chord at a right angle/);
    expect(label('G165', 'I')).toMatch(/^Length of the chord; .*instead of A$/);
    expect(entry('G165').description).toMatch(/one more point/);
  });

  it('G160 to G162 have no feed: only the patterns on a circle take C and F (CY p.47-56)', () => {
    for (const code of ['G160', 'G161', 'G162']) expect(words(code).map((p) => p.address).filter((a) => a === 'F' || a === 'C'), code).toEqual([]);
    for (const code of ['G163', 'G164', 'G165']) expect(words(code).find((p) => p.address === 'F'), code).toMatchObject({ unit: 'feed', label: expect.stringMatching(/counts only with C1, C2 or C3$/) });
  });

  it('the points to leave out keep their three digits behind the point', () => {
    for (const code of ['G160', 'G161', 'G162', 'G163', 'G164']) {
      const skipped = words(code).filter((p) => 'PQRSTUV'.includes(p.address));
      expect(skipped.map((p) => p.address).join(''), code).toBe('PQRSTUV');
      for (const p of skipped) expect(p, `${code} ${p.address}`).toMatchObject({ unit: 'count', decimals: true, label: expect.stringContaining('10.013') });
    }
    const lines = ['%PART', 'T1 D1 M6', 'G81 Z2 I-20', 'G163 X30 Y0 K12 Q10.013'];
    const doc = openDoc('fagor-8065', lines.join('\n'));
    const view = { profile: doc.profile, cp: doc.cp, db, machine: doc.machine };
    const { after } = contextAt(doc, 4);
    const word = inspectBlock({ line: 4, lineCount: 4, getLine: (n: number) => lines[n - 1] ?? '' }, view, null, after).words.find((w) => w.written === 'Q10.013');
    expect(word && checkValue(word, '10.012', view)).toBeNull();
  });
});

describe('5h-06: the cycles and the probe', () => {
  it('#PROBE says that the number chooses the cycle and what the words mean in each (Q p.27-31)', () => {
    const text = entry('#PROBE').description ?? '';
    expect(text).toMatch(/^The number behind it chooses the cycle/);
    for (const part of ['1 measures the tool', '2 calibrates', '3 measures a surface', '8 a hole', '9 a round boss', 'On a lathe 1 to 4 are other cycles']) expect(text).toContain(part);
    // Q p.27 (1), p.30-31 (10, 11): a position to start from, not the point that is measured.
    expect(text).toContain('in 1 the position of the table probe, in 10 and 11 the position of the probe at the call');
    // The words mean something else in every cycle, so none is listed for all of them.
    expect(entry('#PROBE').params).toBeUndefined();
  });

  it('H and V of the pockets are feeds, the sign of J is the cutting direction (CY p.36-46)', () => {
    for (const code of ['G87', 'G88']) {
      const word = (address: string) => entry(code).params?.find((p) => p.address === address);
      for (const address of ['H', 'V']) expect(word(address), `${code} ${address}`).toMatchObject({ unit: 'feed' });
      expect(word('J')?.label, code).toMatch(/plus clockwise, minus counter-clockwise/);
    }
  });

  it('the templates write the position first, the cycle in a block of its own, and G80 at the end (CY p.15, 16)', () => {
    const own = raw.templates as { id: string; body: string; description: string }[];
    expect(own.map((template) => template.id)).toEqual(['drill', 'drill-decreasing', 'peck-drill', 'tapping', 'ream', 'bore', 'rectangular-pocket', 'circular-pocket']);
    for (const template of own) {
      const lines = template.body.split('\n');
      expect(lines, template.id).toHaveLength(3);
      expect(lines[0], template.id).toMatch(/^\{\{N\}\}\{\{ret\}\} \{\{x\}\} \{\{y\}\} F/);
      expect(lines[1], template.id).toMatch(/^\{\{N\}\}G8[1-8] Z\{\{z\}\} I\{\{i\}\}/);
      expect(lines[2], template.id).toBe('{{N}}G80');
      expect(template.description, template.id).toContain('for the CNC 8065 they are not confirmed');
      // CY p.15-16: a cycle still active runs again at the position block.
      expect(template.description, template.id).toContain('no other cycle active');
    }
  });

  it('the pocket templates leave out the word for square corners and write the way to the surface (CY p.36-40)', () => {
    const own = raw.templates as { id: string; params: { id: string; default?: string; help?: string; choices?: { value: string }[] }[] }[];
    const of = (id: string, name: string) => own.find((t) => t.id === id)?.params.find((p) => p.id === name);
    expect(of('rectangular-pocket', 'm')).toMatchObject({ default: '', choices: [{ value: '' }, { value: 'M1' }, { value: 'M2' }] });
    for (const id of ['rectangular-pocket', 'circular-pocket']) {
      expect(of(id, 'z')?.default, id).toBe('2');
      expect(of(id, 'd')?.default, id).toBe('2');
      expect(of(id, 'c')?.help, id).toMatch(/More than the tool diameter is an error/);
    }
  });
});
