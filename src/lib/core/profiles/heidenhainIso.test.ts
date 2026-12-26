// D7.4: the program map and the comparison of a Heidenhain DIN/ISO program, on the profile of
// `tests/fixtures/heidenhain-iso/reader-profile.json`. The forms are those of
// docs/planning/syntax/syntax-heidenhain-iso.md section 6 (labels 640 p. 246-249, programs 640
// p. 251-255) and section 4.5 (tools 640 p. 126-130). Every program is synthetic.

import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { COMPARE_FALLBACK, normalizeLines } from '$lib/core/compare';
import { compileProfile } from './compile';
import { OutlineIndex } from './outline';
import type { Profile } from './types';

const { profile } = JSON.parse(readFileSync(new URL('../../../../tests/fixtures/heidenhain-iso/reader-profile.json', import.meta.url), 'utf8')) as {
  profile: Profile;
};
const cp = compileProfile(profile);

/** `line kind text` of every row of the map, in line order. */
function map(lines: string[]): string[] {
  const index = new OutlineIndex(cp);
  index.reset(lines);
  return index
    .items()
    .flatMap((item) => [item, ...(item.children ?? [])])
    .map((item) => `${item.line} ${item.kind} ${item.text}`);
}

describe('Heidenhain DIN/ISO: the program map', () => {
  it('shows the program, its tools, calls, labels, stops and ends', () => {
    expect(
      map([
        '%PART-1 G71 *',
        '; ROUGHING',
        'N10 G30 G17 X+0 Y+0 Z-20 *',
        'N20 G99 T4 L+50 R+5 *',
        'N30 T4 G17 S3000 * ; D10 MILL',
        'N40 G51 T7 *',
        'N50 L4,3 *',
        'N60 G98 L "SLOT" *',
        'N70 L "SLOT",3 *',
        'N80 %PLATE *',
        'N90 %:PGM: "TNC:\\SUB.I" *',
        'N100 %<>% *',
        'N110 Q5 = Q2 % 2 *',
        'N120 G62 T0,05 *',
        'N130 G01 X+5 M124 T0.01 *',
        'N140 T7 G17 S2000 DR-0,1 *',
        'N150 M1 *',
        'N160 G38 *',
        'N170 G00 Z+100 M30 *',
        'N180 G98 L4 *',
        'N190 G98 L0 *',
        'N99999999 %PART-1 G71 *',
      ]),
    ).toEqual([
      '1 program %PART-1 G71',
      '2 comment ROUGHING',
      '5 tool T4 — D10 MILL',
      '7 subprogram-call L4,3',
      '8 label G98 L "SLOT"',
      '9 subprogram-call L "SLOT",3',
      '10 subprogram-call %PLATE',
      '11 subprogram-call %:PGM: "TNC:\\SUB.I"',
      '12 subprogram-call %<>%',
      '16 tool T7',
      '17 stop M1',
      '18 stop G38',
      '19 end M30',
      '20 label G98 L4',
      '22 end N99999999',
    ]);
  });

  it('reads the same blocks without blanks and behind a skip mark', () => {
    expect(map(['%P G71*', 'N10L4,0*', '/N20 L4,0 *', 'N30 / L4,0 *', 'N40G98L4*', 'N50%SUB*', 'N60T4G17S3000*', 'N70X+5M1*', 'N80G38*', 'N90Z+5M30*'])).toEqual([
      '1 program %P G71',
      '2 subprogram-call L4,0',
      '3 subprogram-call L4,0',
      '4 subprogram-call L4,0',
      '5 label G98L4',
      '6 subprogram-call %SUB',
      '7 tool T4',
      '8 stop M1',
      '9 stop G38',
      '10 end M30',
    ]);
  });

  it.each([
    ['a length of a tool', 'N10 G99 T4 L+50,5 R+5 *'],
    ['a length behind a label', 'N10 G01 X+4,3 *'],
    ['the end of a subprogram', 'N10 G98 L0 *'],
    ['a comment', 'N10 G00 X+1 * ; L4,3 %SUB T5 M30'],
    ['the remainder of a division', 'N10 Q5 = Q2 %3 *'],
  ])('shows nothing for %s', (_what, line) => {
    expect(map(['%P G71 *', line]).slice(1)).toEqual([]);
  });

  it('takes no name of a cycle parameter for the description of a tool', () => {
    expect(map(['N10 T4 G17 S3000 *', 'N20 G200 DRILLING', 'Q200=2 ;CLEARANCE', 'Q201=-20 ;DEPTH'])).toEqual(['1 tool T4']);
    expect(map(['N10 T4 G17 S3000 *', 'N20 G200 DRILLING ~', 'Q200=2 ;CLEARANCE ~', 'Q201=-20 ;DEPTH'])).toEqual(['1 tool T4']);
  });
});

describe('Heidenhain DIN/ISO: Compare', () => {
  const norm = (line: string): string => normalizeLines([line], cp, { ...COMPARE_FALLBACK, ignoreNumberFormat: true }).text;

  // `L4,3` calls label 4 and repeats it three times, `L4,30` thirty times: no number 4.3.
  it('never writes the repeats of a call as decimals', () => {
    expect(norm('N10 L4,3 *')).not.toBe(norm('N10 L4,30 *'));
    expect(norm('N10 L4,0 *')).not.toBe(norm('N10 L4 *'));
    expect(norm('N10 X+4,3 *')).toBe(norm('N10 X4,30 *'));
  });

  it('keeps the calls of two programs apart', () => {
    expect(norm('N10 %PLATE-1 *')).not.toBe(norm('N10 %PLATE-2 *'));
  });
});
