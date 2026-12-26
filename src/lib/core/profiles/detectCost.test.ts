// What keeps a further dialect cheap, counted in pattern calls: that does not depend on the
// machine, so it says so before a wall-clock budget does.

import { describe, expect, it, vi } from 'vitest';
import { compileProfile } from './compile';
import { detectScores, detectVariants } from './detect';
import { validateProfile } from './validate';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import type { CompiledProfile } from './types';

const builtins = (): CompiledProfile[] =>
  BUILTIN_PROFILE_JSON.map((raw) => {
    const checked = validateProfile(raw);
    if (!checked.ok) throw new Error(checked.errors.join('; '));
    return compileProfile(checked.profile);
  });

/** Every detection pattern of `profiles` spied on; answers how many calls were made so far. */
function counted(profiles: CompiledProfile[]): () => number {
  const spies = profiles.flatMap((cp) =>
    [...cp.re.detectVetoes, ...cp.re.detectContent.map((rule) => rule.re)].map((re) => vi.spyOn(re, 'test')),
  );
  return () => spies.reduce((sum, spy) => sum + spy.mock.calls.length, 0);
}

/** A turning program and a milling one in one text, 400 lines, no line like another. */
const PROGRAM = Array.from({ length: 100 }, (_, i) =>
  [`N${i}1 G1 X${i}.5 Z-${i}. F0.2`, `N${i}2 X${i}. Y${i}.`, `N${i}3 T0101 M6`, `(PASS ${i})`].join('\n'),
).join('\n');

describe('the cost of one more profile', () => {
  it('is no pattern call where it writes the patterns another profile has', () => {
    const parent = builtins().find((cp) => cp.profile.id === 'fanuc-gcode')!;
    // A child compiled on its own: other `RegExp` objects with the same patterns.
    const child = builtins().find((cp) => cp.profile.id === 'fanuc-gcode')!;
    const calls = counted([parent, child]);
    const one = detectScores([parent], null, PROGRAM);
    const alone = calls();
    const two = detectScores([parent, child], null, PROGRAM);
    expect(calls() - alone).toBe(alone);
    expect(two).toEqual([one[0], one[0]]);
  });

  it('is no pattern call on a line without the characters the pattern needs', () => {
    const profiles = builtins();
    const calls = counted(profiles);
    detectScores(profiles, null, Array.from({ length: 400 }, (_, i) => `?? ${i}`).join('\n'));
    // Only the few patterns that require nothing are left, a handful per line.
    expect(calls()).toBeLessThanOrEqual(400 * 3);
  });

  it('stays a fraction of the patterns there are, on an ordinary program', () => {
    const profiles = builtins();
    const patterns = new Set(
      profiles.flatMap((cp) =>
        [...cp.re.detectVetoes, ...cp.re.detectContent.map((rule) => rule.re)].map((re) => re.source),
      ),
    ).size;
    const calls = counted(profiles);
    detectScores(profiles, null, PROGRAM);
    // Without the two measures it is more than every pattern on every line.
    expect(calls()).toBeLessThan(400 * patterns * 0.25);
  });

  it('is no call for a variant rule on a line without its characters', () => {
    const lathe = builtins().find((cp) => cp.profile.id === 'fanuc-lathe')!;
    expect(detectVariants(lathe, 'G92 S2000\n'.repeat(3))['gcodeSystem']).toEqual({ value: 'B', margin: 5 });
    const exec = vi.spyOn(RegExp.prototype, 'test');
    try {
      detectVariants(lathe, '??\n'.repeat(400));
      expect(exec.mock.calls.length).toBeLessThan(400);
    } finally {
      exec.mockRestore();
    }
  });
});

describe('a pattern that several profiles write', () => {
  it('as a veto rules out every one of them', () => {
    const profiles = builtins();
    const scores = detectScores(profiles, 'a.min', 'G15\nN1 G1 X1');
    for (const id of ['okuma-osp', 'okuma-osp-mill']) {
      expect(scores[profiles.findIndex((cp) => cp.profile.id === id)], id).toBe(0);
    }
  });

  it('is another pattern where the flags differ', () => {
    const raw = BUILTIN_PROFILE_JSON.find((profile) => (profile as { id: string }).id === 'fanuc-gcode') as { syntax: object };
    const checked = validateProfile({ ...raw, syntax: { ...raw.syntax, caseSensitive: true } });
    if (!checked.ok) throw new Error(checked.errors.join('; '));
    const parent = builtins().find((cp) => cp.profile.id === 'fanuc-gcode')!;
    expect(detectScores([parent, compileProfile(checked.profile)], null, 'n1 g1 x1')).toEqual([1, 0]);
  });
});

describe('a weight below 0', () => {
  it('counts as written, though the validator lets none through', () => {
    const fanuc = builtins().find((cp) => cp.profile.id === 'fanuc-gcode')!;
    const against = { ...fanuc, re: { ...fanuc.re, detectVetoes: [], detectContent: [{ re: /G1/i, weight: -5 }] } };
    expect(detectScores([against], null, 'G1\nM30')).toEqual([-5]);
  });
});

describe('a list of profiles that was changed after a detection', () => {
  it('is read again', () => {
    const [fanuc, ...rest] = builtins();
    const list = [rest.find((cp) => cp.profile.id === 'heidenhain-klartext')!];
    expect(detectScores(list, null, 'O1234')).toEqual([0]);
    list[0] = fanuc;
    expect(detectScores(list, null, 'O1234')).toEqual([5]);
    list.push(rest.find((cp) => cp.profile.id === 'fanuc-lathe')!);
    expect(detectScores(list, null, 'O1234')).toEqual([5, 5]);
  });
});
