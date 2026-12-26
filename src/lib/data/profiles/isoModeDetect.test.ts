// The ISO mode of a Siemens control (D7.6): `G291` alone in its block switches to Fanuc-style code,
// `G290` alone switches back (programming manual NC programming 2019, p. 1025). A program with
// `G291` only is Fanuc code from there on; one with both codes is written for the Sinumerik. The two
// rules have the same weight, so a program with both is decided by the rest of its text, as before.

import { describe, expect, it } from 'vitest';
import { detectProfile, detectScores } from '$lib/core/profiles/detect';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { builtinProfiles } from '../../../../tests/unit/helpers/margins';

const PROFILES = builtinProfiles();
const IDS = PROFILES.map((cp) => cp.profile.id);
const ISO = ['fanuc-gcode', 'haas', 'mazak', 'brother', 'fanuc-lathe'];
const SIEMENS = ['sinumerik', 'sinumerik-mill'];

const scores = (name: string, lines: string[]): Record<string, number> => {
  const list = detectScores(PROFILES, `/work/${name}`, lines.join('\n'));
  return Object.fromEntries(IDS.map((id, i) => [id, list[i]]));
};
const opens = (name: string, lines: string[]): string => detectProfile(PROFILES, `/work/${name}`, lines.join('\n'), 'fanuc-gcode');

const ISO_TURN = ['N10 G50 S3000', 'N20 G96 S200 M03', 'N30 G00 X50. Z2.', 'N40 G01 Z-20. F0.2', 'N50 X52.', 'N60 G00 X100. Z100.', 'N70 M30'];
const ISO_MILL = ['N10 T1 M6', 'N20 G54 G90 G00 X10. Y10. S5000 M03', 'N30 G43 Z50. H1', 'N40 G01 Z-5. F500', 'N50 M30'];
const MIXED = ['N10 G290', 'N20 T="MILL10"', 'N30 M6', 'N40 CYCLE800()', 'N50 G17 G54 S5000 M3', 'N60 G291', 'N70 G43 Z50. H1', 'N80 G01 X10. Y5. F500', 'N90 G290', 'N100 G0 SUPA Z0 D0', 'N110 M30'];

describe('a program in the ISO mode of a Siemens control (G291, G290)', () => {
  it('has the rule in every profile that needs it: a list of its own replaces the list of the parent', () => {
    const holds = (id: string, code: string): boolean => {
      const raw = BUILTIN_PROFILE_JSON.find((p) => (p as { id: string }).id === id) as { detect?: { content?: { pattern: string; weight: number }[] } };
      return (raw.detect?.content ?? []).some((r) => r.pattern === `^\\s*(?:N\\d+\\s*)?${code}\\s*(?:[;(].*)?$` && r.weight === 12);
    };
    for (const id of ISO) expect([id, holds(id, 'G291'), holds(id, 'G290')]).toEqual([id, true, false]);
    for (const id of SIEMENS) expect([id, holds(id, 'G291'), holds(id, 'G290')]).toEqual([id, false, true]);
  });

  it('opens a short .MPF program with G291 as Fanuc: turning as the lathe, milling as the mill', () => {
    expect(opens('A.MPF', ['N5 G291', ...ISO_TURN])).toBe('fanuc-lathe');
    expect(opens('A.MPF', ['N5 G291 ; ISO MODE', ...ISO_TURN])).toBe('fanuc-lathe');
    expect(opens('A.MPF', ['N5 G291', ...ISO_MILL])).toBe('fanuc-gcode');
  });

  it('cannot know the mode of a short .MPF program without G291: it opens as Sinumerik', () => {
    expect(opens('A.MPF', ISO_TURN)).toBe('sinumerik');
  });

  it('keeps a program that switches both ways, and one with a Siemens header, Sinumerik', () => {
    expect(opens('A.MPF', MIXED)).toBe('sinumerik-mill');
    expect(opens('A.txt', MIXED)).toBe('sinumerik-mill');
    expect(opens('A.MPF', ['%_N_A_MPF', 'N5 G291', ...ISO_TURN])).toBe('sinumerik');
  });

  it('gives every Fanuc profile the same points for G291, and both Sinumerik profiles the same for G290', () => {
    const gain = (line: string): Record<string, number> => {
      const plain = scores('A.nc', ['G01 X1.', 'X2.']);
      const with_ = scores('A.nc', ['G01 X1.', line, 'X2.']);
      return Object.fromEntries(IDS.map((id) => [id, with_[id] - plain[id]]).filter(([, n]) => (n as number) > 2));
    };
    const iso = Object.fromEntries(ISO.map((id) => [id, 12]));
    expect(gain('G291')).toEqual(iso);
    expect(gain('G291 (ISO)')).toEqual(iso);
    expect(gain('G290')).toEqual({ sinumerik: 12, 'sinumerik-mill': 12 });
  });

  it('counts the code only alone in its block and outside a comment', () => {
    // G290 X.. Z.. is a turning cycle in the Mazak code lists; the G291 of Heidenhain DIN/ISO carries words too.
    for (const line of ['G290 X40. Z-20. F0.2', 'G291 Q200=2', '(G291)', '; G291', 'G2910', 'X10 G291']) {
      const plain = scores('A.nc', ['G01 X1.']);
      const with_ = scores('A.nc', ['G01 X1.', line]);
      for (const id of [...ISO, ...SIEMENS]) expect(with_[id] - plain[id], `${line} ${id}`).toBeLessThan(5);
    }
  });
});
