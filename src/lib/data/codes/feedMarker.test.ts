// T210 (owner rule of 2026-10-27: "a value is treated as a feed only when the data marks it").
// The code database marks every parameter that is a feed rate with `unit: 'feed'` (or a fixed
// feed unit such as Okuma `G101`'s feed per minute), and Scale feed rates no longer reads the
// English label. This pins the decisions: every parameter whose label speaks of a feed is either
// marked or listed below with the reason it is none, so a new entry cannot slip in unmarked.
// The manual sources of the non-obvious calls are in the batch report (plan §7).

import { describe, expect, it } from 'vitest';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { lookupCode } from '$lib/core/codes/lookup';
import { resolveCodeDbs } from '$lib/core/codes/resolve';
import type { CodeEntry, CodeParam } from '$lib/core/codes/types';

const RAW = BUILTIN_CODE_DB_JSON as Record<string, { codes?: CodeEntry[] }>;
const LOADED = resolveCodeDbs(BUILTIN_CODE_DB_JSON);

/** The units that make a parameter a feed rate (`scale_feed.PARAM_FEED_UNITS`). */
const FEED_UNITS = ['feed', 'feedPerMin'];

/** Parameters whose label speaks of a feed and that are no feed rate, with the reason. */
const NOT_A_FEED: Record<string, string> = {
  // The R point of the Fanuc drilling cycles is a position: where the feed starts.
  ...Object.fromEntries(
    ['G73', 'G74', 'G76', 'G81', 'G82', 'G83', 'G84', 'G84.2', 'G84.3', 'G85', 'G86', 'G88', 'G89'].map((code) => [
      `fanuc ${code} R`,
      'a position',
    ]),
  ),
  // A factor of the feed for the first peck: it follows the feed it multiplies.
  'sinumerik CYCLE83 FRF': 'a factor',
  // Digit-coded modes whose label mentions a feed: counts.
  'sinumerik CYCLE82 _AMODE': 'a count',
  'sinumerik CYCLE82 _VARI': 'a count',
  'sinumerik POCKET3 _DMODE': 'a count',
  'sinumerik POCKET4 _DMODE': 'a count',
  'sinumerik CYCLE72 _DMODE': 'a count',
  // D7.2, the Haas and Mazak cycles: again the R point (on G77 the plane below the part) is where
  // the feed starts, a position.
  ...Object.fromEntries(
    ['G73', 'G74', 'G76', 'G77', 'G81', 'G82', 'G83', 'G84', 'G85', 'G86', 'G87', 'G88', 'G89'].map((code) => [
      `haas ${code} R`,
      'a position',
    ]),
  ),
  ...Object.fromEntries(
    ['G71.1', 'G72.1', 'G73', 'G74', 'G75', 'G76', 'G78', 'G79', 'G81', 'G82', 'G82.2', 'G83', 'G84', 'G84.2', 'G84.3', 'G85', 'G86', 'G88', 'G89'].map(
      (code) => [`mazak ${code} R`, 'a position'],
    ),
  ),
  // Mazak: the distance from the R point (or before the measuring position) where a feed starts,
  // and the length of a last stretch: lengths.
  'mazak G37 R': 'a distance',
  ...Object.fromEntries(['G71.1', 'G72.1', 'G82'].map((code) => [`mazak ${code} D`, 'a distance'])),
  ...Object.fromEntries(['G73', 'G74', 'G82.2', 'G83', 'G84'].map((code) => [`mazak ${code} K`, 'a distance'])),
  ...Object.fromEntries(['G73', 'G82', 'G83'].map((code) => [`mazak ${code} I`, 'a distance'])),
  // Mazak: the changed feed of that last stretch, as a percentage of F.
  ...Object.fromEntries(['G73', 'G82', 'G83'].map((code) => [`mazak ${code} J`, 'a percentage, it follows the feed'])),
  // Every word of a G130 block is a value handed to its macro (wordsAreData): Scale Feed leaves
  // the block and says so.
  'mazak G130 F': 'a value of the macro',
  'mazak-t G130 F': 'a value of the macro',
  // D7.7: the tap forms of series T: pitch times speed or the pitch (`pitchFeed`), never scaled.
  ...Object.fromEntries(['G84', 'G84.2', 'G88', 'G88.2'].map((code) => [`mazak-t ${code} F`, 'the feed of a tap'])),
  // 5d-28: the same taps on series M.
  ...Object.fromEntries(['G284', 'G284.2', 'G288', 'G288.2'].map((code) => [`mazak ${code} F`, 'the feed of a tap'])),
  // D7.3, Brother: the R point is where the feed starts (on G87 the level below the workpiece), J
  // where it starts again in the second wall: positions.
  ...Object.fromEntries(
    ['G73', 'G74', 'G76', 'G77', 'G78', 'G81', 'G82', 'G83', 'G84', 'G85', 'G86', 'G87', 'G89', 'G173', 'G177', 'G178', 'G181', 'G182', 'G183', 'G185', 'G186', 'G189', 'G277', 'G278'].map(
      (code) => [`brother ${code} R`, 'a position'],
    ),
  ),
  ...Object.fromEntries(['G181', 'G182', 'G185', 'G186', 'G189'].map((code) => [`brother ${code} J`, 'a position'])),
  // Brother: W and V are how far a hole (or a wall) is drilled with the feeds E and L: distances.
  ...Object.fromEntries(['G81', 'G82', 'G86', 'G181', 'G182', 'G186'].flatMap((code) => [[`brother ${code} W`, 'a distance'], [`brother ${code} V`, 'a distance']])),
  // Brother G210: a number that picks a time constant of the high-accuracy mode.
  'brother G210 X': 'a choice of time constant, not a feed value',
  // D7.7: Z is the plane where the feed starts, J multiplies the feed that is in force.
  ...Object.fromEntries(['G81', 'G82', 'G83', 'G84', 'G85', 'G86', 'G87', 'G88'].map((code) => [`fagor-8065 ${code} Z`, 'a position'])),
  'fagor-8065 G84 J': 'a factor, it follows the feed',
  // 5h-06: how far in front of the last peck the feed starts, and the way out of the hole.
  'fagor-8065 G82 C': 'a distance',
  'fagor-8065 G86 R': 'a choice',
  // D7.4: after M103 the F is the share of the last feed used when plunging (TNC 640 DIN/ISO p. 231).
  'heidenhain-iso M103 F': 'a percentage, it follows the feed',
  // 5h-06: the grooving cycles: the share of the feed when the full width plunges.
  ...Object.fromEntries(['G860', 'G861', 'G862', 'G870', 'G871', 'G872'].map((code) => [`heidenhain-iso ${code} Q511`, 'a percentage, it follows the feed'])),
  'heidenhain M103 F': 'a percentage, it follows the feed',
};

const FEED_LABEL = /\bfeed/i;

function* params(): Generator<[string, CodeEntry, CodeParam]> {
  for (const [dialect, db] of Object.entries(RAW)) {
    for (const entry of db.codes ?? []) {
      for (const param of entry.params ?? []) yield [dialect, entry, param];
    }
  }
}

describe('the feed marker (T210)', () => {
  it('marks every parameter whose label speaks of a feed, or says why it is none', () => {
    const unmarked: string[] = [];
    const stale: string[] = [];
    for (const [dialect, entry, param] of params()) {
      if (!FEED_LABEL.test(param.label ?? '')) continue;
      const key = `${dialect} ${entry.code} ${param.address}`;
      const marked = FEED_UNITS.includes(param.unit ?? '');
      if (!marked && !(key in NOT_A_FEED)) unmarked.push(key);
      if (marked && key in NOT_A_FEED) stale.push(key);
    }
    expect(unmarked).toEqual([]);
    expect(stale).toEqual([]);
  });

  it('marks no parameter whose label does not speak of a feed (no lead, no inverse time)', () => {
    for (const [dialect, entry, param] of params()) {
      if (param.unit !== 'feed') continue;
      expect(FEED_LABEL.test(param.label ?? ''), `${dialect} ${entry.code} ${param.address}`).toBe(true);
    }
  });

  it('counts the marks per database', () => {
    const counts: Record<string, number> = {};
    for (const [dialect, , param] of params()) if (param.unit === 'feed') counts[dialect] = (counts[dialect] ?? 0) + 1;
    expect(counts).toEqual({
      // 5h-18: with the F of G5 and G5.1: the feed stays in force after the block (B-63534EN-02 p. 537).
      // 5h-06: with the feed at the end point (Q of G2.3 and G3.3) and the feed of the cuts in depth (R of G75, G77 and G79).
      fanuc: 22,
      // D7.7: the feeds of the hole patterns, of G145 and the like. 5h-06: G160 to G162 have no F.
      'fagor-8065': 7,
      'fanuc-lathe': 17,
      'fanuc-lathe-b': 10,
      // 5h-06: the feeds of 27, 28, 29, 39, 272 to 276 and the F of FUNCTION TCPM.
      // 5h-31, 5h-33: those of the gear cycles 286 and 287, of 292 and of the turning cycles.
      heidenhain: 182,
      // Owner 2026-10-30: G181, G182, G183 and G189 moved to feedPerMin (LG33-019-R22 p.210).
      // Control help round: the F of G178, G179 and G298, the driven-tool tapping cycles.
      // D7.2: the Haas and Mazak cycle feeds, in their own files.
      haas: 28,
      // 5d-28: 11 of the turning cycles of series M.
      mazak: 32,
      // D7.7: the turning and drilling cycles and the skip moves of series T.
      'mazak-t': 12,
      // D7.3: the Brother cycle, move and measuring feeds, with the second feeds E and L of the cycles.
      brother: 45,
      // D7.4: the cycle feeds, the feeds of G24, G25 and G26, and the approach feeds. G60 names
      // its feeds in the text only: the manuals number its words in two ways.
      // 5h-06: with the feeds of the turning, dressing and grinding cycles. 5h-31: of G272 to G276, G286, G287 and G292.
      'heidenhain-iso': 231,
      // 5h-06: the F of G107 and G108.
      okuma: 14,
      // D7.1: the machining centre's own file (cycles, area machining, coordinate pattern calls).
      'okuma-mill': 27,
      // 5h-06: with the feed of CYCLE940.
      sinumerik: 46,
    });
  });

  it('keeps the marker through the loader, and leaves the leads and the non-feeds alone', () => {
    const unit = (dialect: string, code: string, address: string, block?: number) =>
      lookupCode(LOADED[dialect], code)?.params?.find((p) => p.address === address && (block === undefined || p.block === block))?.unit;
    expect(unit('heidenhain', 'CYCL DEF 200', 'Q206')).toBe('feed');
    expect(unit('sinumerik-mill', 'CYCLE85', 'FFR')).toBe('feed');
    expect(unit('sinumerik-mill', 'CYCLE83', 'FRF')).toBeUndefined();
    expect(unit('fanuc-lathe', 'G71', 'F', 2)).toBe('feed');
    expect(unit('fanuc-lathe', 'G32', 'F')).toBe('feedPerRev');
    expect(unit('fanuc', 'G81', 'F')).toBe('feed');
    expect(unit('fanuc', 'G81', 'R')).toBeUndefined();
    expect(unit('okuma', 'G101', 'F')).toBe('feedPerMin');
    for (const code of ['G181', 'G182', 'G183', 'G189', 'G190', 'G191', 'G296', 'G297']) expect(unit('okuma', code, 'F'), code).toBe('feedPerMin');
    expect(unit('okuma', 'G190', 'E')).toBe('feedPerMin');
    expect(unit('okuma', 'G184', 'F')).toBe('feed');
    expect(unit('okuma', 'G84', 'FA')).toBe('feed');
  });
});
