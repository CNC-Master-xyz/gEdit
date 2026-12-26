// `requiredChars` may only ever leave a line out that its pattern cannot match: a requirement
// too many would change what a file is detected as. So it is held to that on the shipped
// patterns over every committed program, and on random patterns, which stand for a user's own.

import { readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { compileProfile } from './compile';
import { MAX_SNIFF_LINES } from './detect';
import { LineChars, needsOf, requiredChars } from './required';
import { validateProfile } from './validate';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { listFixtures, openFixture } from '../../../../tests/unit/helpers/fixtures';
import type { MachineParamsDecl, VariantDecl } from './types';

/** The clauses as text, `['G', '4', '34']`: of each, one of its characters. */
const read = (source: string, flags = 'i'): string[] =>
  requiredChars(new RegExp(source, flags)).map((clause) => String.fromCharCode(...clause));

/** Whether `line` would be given to `re`. */
function asked(re: RegExp, line: string): boolean {
  const chars = new LineChars();
  chars.read(line);
  return chars.meets(needsOf(requiredChars(re)));
}

describe('requiredChars', () => {
  it('reads the characters every match needs', () => {
    expect(read('(?<![A-Z])G0*4[34](?:\\.4)?(?![\\d.])(?=[^(]*H\\d)')).toEqual(['G', '4', 'H', '34']);
    expect(read('^\\s*%\\s*$')).toEqual(['%']);
    expect(read('\\bfmax\\b')).toEqual(['F', 'M', 'A', 'X']);
    // Of an alternation: what every branch needs, and one character of one of each.
    expect(read('(?:CALL|MODIN)')).toEqual(['CM']);
    expect(read('(?:G1|G2)X{2,3}')).toEqual(['G', 'X', '12']);
  });

  it('requires nothing of what may be absent, stands for many, or is not read', () => {
    for (const source of [
      'a?b*c{0,2}',
      '(?:ab)?',
      '(?!G)(?<!G)',
      '[^G].\\d\\s\\w',
      '[A-Z]',
      '[\\w.]',
      'G|\\d',
      '\\x47',
      '\\u0047',
      '(G)\\1',
      '(?<n>G)\\k<n>',
      '_ ',
    ]) {
      expect(read(source), source).toEqual([]);
    }
    expect(read('G', 'u')).toEqual([]);
  });

  it('takes a brace that is no quantifier, and a lone bracket, for the character it is', () => {
    expect(read('#{x')).toEqual(['#', '{', 'X']);
    expect(read('Q]')).toEqual(['Q', ']']);
  });

  it('asks the line without regard to case, and nothing of characters beyond ASCII', () => {
    expect(asked(/g54/i, 'N1 G54')).toBe(true);
    expect(asked(/G54/i, 'n1 g54')).toBe(true);
    expect(asked(/G54/, 'N1 G55')).toBe(false);
    expect(asked(/Ø{|}/i, 'Ø{')).toBe(true);
    expect(asked(/ſ/i, 'S')).toBe(true);
  });
});

// ---------------------------------------------------------------------------
// Soundness
// ---------------------------------------------------------------------------

/** Every pattern detection runs: vetoes, content rules and variant rules of the built-ins. */
function shippedPatterns(): RegExp[] {
  const out = new Map<string, RegExp>();
  for (const raw of BUILTIN_PROFILE_JSON) {
    const checked = validateProfile(raw);
    if (!checked.ok) throw new Error(checked.errors.join('; '));
    const cp = compileProfile(checked.profile);
    const variants = (cp.profile.machineParams as MachineParamsDecl | undefined)?.variants ?? [];
    const own = (variants as VariantDecl[]).flatMap((v) =>
      v.choices.flatMap((c) => (c.detect ?? []).map((rule) => new RegExp(rule.pattern, cp.flags))),
    );
    for (const re of [...cp.re.detectVetoes, ...cp.re.detectContent.map((rule) => rule.re), ...own]) {
      out.set(`${re.flags}/${re.source}`, re);
    }
  }
  return [...out.values()];
}

/**
 * The trimmed lines of the committed programs and the samples, one of each shape: of the lines
 * that differ only in the values of their coordinates, feeds and the like, the first.
 */
function programLines(): string[] {
  const samples = fileURLToPath(new URL('../../data/samples/', import.meta.url));
  const texts = [
    ...[...listFixtures('nc'), ...listFixtures('channels')].map((rel) => {
      const opened = openFixture(rel);
      return opened.refused === null ? opened.text : '';
    }),
    ...readdirSync(samples)
      .filter((name) => name.endsWith('.nc'))
      .map((name) => readFileSync(`${samples}${name}`, 'utf8')),
  ];
  const shapes = new Map<string, string>();
  // The head of each file, which is what detection reads; a long program adds no new kind of line.
  for (const line of texts.flatMap((text) => text.split(/\r\n?|\n/).slice(0, MAX_SNIFF_LINES))) {
    const trimmed = line.trim();
    const shape = trimmed.replace(/(?<![A-Z])([XYZABCUVWIJKRF])=?[-+]?[\d.]+/gi, '$1').replace(/^N\d+/i, 'N');
    if (!shapes.has(shape)) shapes.set(shape, trimmed);
  }
  return [...shapes.values()];
}

/** A small seeded generator, so a failure repeats. */
function random(seed: number): (n: number) => number {
  let state = seed;
  return (n) => {
    state = (state * 48271) % 2147483647;
    return state % n;
  };
}

describe('the requirement of a pattern', () => {
  it('leaves out no line a shipped pattern matches', () => {
    const lines = programLines();
    const patterns = shippedPatterns();
    expect(lines.length).toBeGreaterThan(2000);
    expect(patterns.length).toBeGreaterThan(100);
    // Most shipped patterns do require something, or the whole thing would be for nothing.
    expect(patterns.filter((re) => requiredChars(re).length > 0).length).toBeGreaterThan(patterns.length * 0.9);

    const chars = new LineChars();
    const needs = patterns.map((re) => needsOf(requiredChars(re)));
    const wrong: string[] = [];
    for (const line of lines) {
      chars.read(line);
      for (let i = 0; i < patterns.length; i++) {
        if (!chars.meets(needs[i]) && patterns[i].test(line)) wrong.push(`${patterns[i].source} on ${line}`);
      }
    }
    expect(wrong).toEqual([]);
  });

  it('leaves out no string a random pattern matches', () => {
    const pick = random(20261226);
    const atoms = ['G', 'g', '0', '1', '%', '\\.', '-', ' ', '_', '.', '\\d', '\\s', '[G0]', '[^G]', '[0-2]', '[\\]%]', '^', '$', '\\b', ']', '{'];
    const quantifiers = ['', '', '', '?', '*', '+', '*?', '{0,2}', '{1,}', '{2}'];
    const groups = ['(', '(?:', '(?=', '(?!', '(?<=', '(?<!'];
    const pattern = (depth: number): string => {
      let out = '';
      for (let i = pick(4); i >= 0; i--) {
        const atom =
          depth < 3 && pick(5) === 0
            ? `${groups[pick(groups.length)]}${pattern(depth + 1)}${pick(2) === 0 ? `|${pattern(depth + 1)}` : ''})`
            : atoms[pick(atoms.length)];
        out += atom + quantifiers[pick(quantifiers.length)];
      }
      return out;
    };
    const alphabet = 'Gg012%.-] _{xX\t';
    let matched = 0;
    let held = 0;
    for (let i = 0; i < 20_000; i++) {
      const source = pick(4) === 0 ? `${pattern(0)}|${pattern(0)}` : pattern(0);
      let re: RegExp;
      try {
        re = new RegExp(source, pick(2) === 0 ? 'i' : '');
      } catch {
        continue; // a quantified anchor or lookbehind
      }
      if (requiredChars(re).length > 0) held++;
      for (let j = 0; j < 20; j++) {
        let line = '';
        for (let k = pick(10); k > 0; k--) line += alphabet[pick(alphabet.length)];
        if (!re.test(line)) continue;
        matched++;
        if (!asked(re, line)) expect.fail(`${re} matches ${JSON.stringify(line)}, which it is not given`);
      }
    }
    // Both sides of the claim were really exercised.
    expect(matched).toBeGreaterThan(20_000);
    expect(held).toBeGreaterThan(3000);
  });
});
