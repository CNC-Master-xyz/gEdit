// Mazak EIA/ISO, G-code series T, as a child of the Fanuc lathe (step D7.7 of
// docs/planning/more-dialects.md). Facts: docs/planning/syntax/mazak-integrex.md, from the Matrix
// EIA/ISO programming manual H740PB0031E. The page of every entry stands in `PAGES`.
//
// What is held here decides what a command does with such a program: a hole cycle that is a tap,
// a word that is a radius while X is a diameter, a code whose words are values and not positions,
// a frame that must refuse a shift.

import { describe, expect, it } from 'vitest';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import own from '$lib/data/codes/mazak-t.json';
import { axisWordsOf, frameOf, lookupCode, normalizeCode } from '$lib/core/codes/lookup';
import { resolveCodeDbs } from '$lib/core/codes/resolve';
import type { CodeEntry, CodeParam } from '$lib/core/codes/types';

/** PDF pages of H740PB0031E (English) that prove the entry. */
const PAGES: Record<string, string> = {
  'G0': '53',
  'G1': '57-58, 126-128, 360-365',
  'G2': '50, 59-63',
  'G3': '50, 59-63',
  'G1.1': '105-106',
  'G2.1': '64-71',
  'G3.1': '64-71',
  'G4': '129-130',
  'G5': '495-498',
  'G6.1': '78-88',
  'G6.2': '89-95',
  'G7': '77',
  'G7.1': '49-50, 96-98',
  'G10': '175-178, 428',
  'G10.1': '34',
  'G11': '177-178',
  'G12.1': '49-50, 73-76',
  'G13.1': '73-76',
  'G22': '49-50, 457-458',
  'G27': '435',
  'G28': '431-432',
  'G29': '431-432',
  'G30': '433-434',
  'G31': '453-456',
  'G31.1': '35, 456',
  'G31.2': '35, 456',
  'G31.3': '35, 456',
  'G32': '99-103',
  'G34': '104',
  'G234.1': '306',
  'G235': '307',
  'G236': '308',
  'G237.1': '309',
  'G41': '145-174',
  'G42': '145-174',
  'G41.2': '35',
  'G42.2': '35',
  'G43.4': '35',
  'G43.5': '35',
  'G50': '137, 419-422',
  'G50.2': '484-485',
  'G51.2': '484-485',
  'G52': '430',
  'G53': '429',
  'G52.5': '423-424',
  'G53.5': '425-426',
  'G54': '427',
  'G54.1': '35, 428',
  'G60': '56',
  'G61': '121',
  'G61.1': '126-128',
  'G62': '121-125',
  'G63': '126',
  'G64': '126',
  'G65': '366-368',
  'G66': '368-369',
  'G66.1': '369-370',
  'G67': '368-370',
  'G68.5': '49-50, 436-438',
  'G69.5': '436-439',
  'G122': '48',
  'G123': '48',
  'G122.1': '49-50',
  'G123.1': '49-50',
  'G109': '459, 467',
  'G110': '460-464',
  'G111': '460-463',
  'G112': '465-466',
  'G113': '486',
  'G114.3': '485-489',
  'G130': '491-494',
  'G136': '37',
  'G137': '37',
  'G70': '278',
  'G71': '267-270',
  'G72': '266, 271-272',
  'G73': '274-277',
  'G74': '279-281',
  'G75': '282-284',
  'G76': '284-292',
  'G90': '259-261',
  'G92': '259, 262-263',
  'G94': '259, 264-265',
  'G80': '302-303',
  'G83': '295-299',
  'G84': '295-299, 301-303',
  'G84.2': '295, 300-302, 304',
  'G85': '295, 300',
  'G87': '295-299',
  'G88': '295-299, 301-303',
  'G88.2': '295, 300-302, 304',
  'G89': '295, 300',
  'G96': '135-136, 459, 467',
  'G98': '111-112',
  'G99': '111-112',
  'M3': '299-304, 478-484',
  'M4': '301',
  'M5': '478-484',
  'M203': '297-304, 462, 478-487',
  'M204': '297-301',
  'M205': '299, 478-487',
  'M303': '478-481',
  'M305': '478-481',
  'M901': '461-462, 478-482',
  'M902': '461-462, 478-482',
  'M200': '304, 461-462, 478-482',
  'M202': '461-462, 478-482',
  'M300': '461-462, 478-482',
  'M302': '461-462, 478-482',
  'M206': '462',
  'M306': '462',
  'M307': '462',
  'M508': '462',
  'M509': '462',
  'M540': '462',
  'M541': '462',
  'M210': '296-298, 304',
  'M310': '461-462',
  'M312': '461-462',
  'M250': '487-488',
  'M251': '487-488',
  'M260': '484',
  'M261': '484',
  'M562': '470',
  'M563': '470',
  'M6': '139-142',
  'M96': '374-376',
  'M97': '374-376',
  'M98': '349-353',
  'M99': '350-354',
  'M998': '358-359',
  'M999': '358-359',
};

const problems: string[] = [];
const DBS = resolveCodeDbs(BUILTIN_CODE_DB_JSON, (dialect, p) => problems.push(`${dialect} ${p.path}: ${p.message}`));
const DB = DBS['mazak-t'];
const PARENT = DBS['fanuc-lathe'];
const OWN = own.codes as unknown as CodeEntry[];

const entry = (code: string): CodeEntry => {
  const found = lookupCode(DB, code);
  if (!found) throw new Error(`no ${code} in mazak-t`);
  return found;
};
const param = (code: string, address: string): CodeParam | undefined => entry(code).params?.find((p) => p.address === address);
const text = (code: string): string => entry(code).description ?? '';
const marked = (test: (e: CodeEntry) => boolean): string[] => DB.codes.filter(test).map((e) => e.code).sort();

/** Codes that stand in neither column of the G list of the manual, or belong to series M only. */
const REMOVED = [
    'G4.1', 'G5.1', 'G5.4', 'G8', 'G15', 'G16', 'G25', 'G26', 'G28.2', 'G30.1', 'G30.2', 'G33', 'G41.3', 'G41.4',
    'G41.5', 'G41.6', 'G42.4', 'G42.5', 'G42.6', 'G50.1', 'G50.3', 'G51', 'G51.1', 'G53.1', 'G53.2', 'G53.6', 'G54.4',
    'G68', 'G68.1', 'G68.2', 'G68.3', 'G68.4', 'G69', 'G69.1', 'G77', 'G78', 'G79', 'G83.5', 'G83.6', 'G87.5',
    'G87.6', 'M7', 'M19', 'M29', 'M198', 'THEN', 'ASIN', 'POW', 'ADP', 'AX', 'AXNUM',
    // 5h-06: codes the Fanuc files learned; the G code list of series T (MX 34-37) holds none of them.
    'G37', 'G2.2', 'G3.2', 'G2.3', 'G3.3', 'G2.4', 'G3.4', 'G40.1', 'G41.1', 'G42.1', 'G72.1', 'G72.2', 'G80.4', 'G80.5',
    'G81.4', 'G81.5', 'G36', 'G37.1', 'G37.2',
];

describe('the code file', () => {
  it('resolves against the Fanuc lathe without a problem', () => {
    expect(problems).toEqual([]);
    expect([own.dialect, own.extends]).toEqual(['mazak-t', 'fanuc-lathe']);
  });

  it('writes every code once in its normal form, "review pending", with the page that proves it', () => {
    const codes = OWN.map((e) => e.code);
    expect(new Set(codes).size).toBe(codes.length);
    expect(Object.keys(PAGES)).toEqual(codes);
    for (const e of OWN) {
      expect(normalizeCode(e.code), e.code).toBe(e.code);
      expect((e as { review?: string }).review, e.code).toBe('pending');
      expect(PAGES[e.code], e.code).toMatch(/^\d+(?:-\d+)?(?:, \d+(?:-\d+)?)*$/);
    }
    for (const t of own.templates) expect((t as { review?: string }).review, t.id).toBe('pending');
  });

  it('removes the codes this control does not have, and no text sends a reader to one of them', () => {
    expect(own.remove).toEqual(REMOVED);
    for (const code of REMOVED) {
      expect(lookupCode(PARENT, code), code).not.toBeNull();
      expect(lookupCode(DB, code), code).toBeNull();
      if (!/^[GM]\d/.test(code)) continue;
      const named = new RegExp(`(?<![A-Z\\d])${code.replace('.', '\\.')}(?![\\d.]*\\d)`);
      expect(DB.codes.filter((e) => named.test(e.description ?? '')).map((e) => e.code), code).toEqual([]);
    }
  });

  it('5h-06: takes no template over whose blocks this control reads differently', () => {
    // The manual sets G18 in milling mode in its example of G7.1 and gives an alarm for it in the
    // chapter of the planes (MX 73, 97), so there is no template for it here.
    const ids = (DB.templates ?? []).filter((t) => t.machineType === 'lathe').map((t) => t.id);
    expect(ids).not.toContain('cylindrical');
    const own_ = new Set(own.templates.map((t) => t.id));
    // Taken over: only what stands in the manual of this control with the same words.
    expect(ids.filter((id) => !own_.has(id))).toEqual(['program-start', 'subprogram', 'macro-call', 'program-end', 'rough-finish', 'face-rough-finish', 'pattern-finish']);
  });

  it('names no G code in a text that the dialect does not know', () => {
    // 5h-06: the alarm list (974) names G49 as the end of G43.4 and G43.5, the list of the codes has none; the text says both.
    const said = ['G43.4 G49', 'G43.5 G49'];
    const met = new Set<string>();
    for (const e of OWN) {
      const texts = [e.description ?? '', ...(e.params ?? []).map((p) => p.label)].join(' ');
      for (const [code] of texts.matchAll(/(?<![A-Z\d.])G\d+(?:\.\d+)?/g)) {
        if (said.includes(`${e.code} ${code}`)) {
          met.add(`${e.code} ${code}`);
          continue;
        }
        expect(lookupCode(DB, code), `${e.code} names ${code}`).not.toBeNull();
      }
    }
    expect([...met].sort()).toEqual(said);
  });
});

describe('threads and taps', () => {
  it('marks every form that cuts a thread or taps, and nothing else', () => {
    // G84/G88 front and side, .2 synchronous (MX 299-301); G63 the tapping mode (MX 130).
    expect(marked((e) => e.tapping === true)).toEqual(['G63', 'G84', 'G84.2', 'G88', 'G88.2']);
    // G32/G34/G1.1 single passes, G92 and G76 the cycles (MX 99-106, 270-271, 292).
    expect(marked((e) => e.pitchFeed === true)).toEqual(['G1.1', 'G32', 'G34', 'G63', 'G76', 'G84', 'G84.2', 'G88', 'G88.2', 'G92']);
    expect(marked((e) => e.pitchFeedAmbiguous !== undefined)).toEqual([]);
  });

  it('G88 taps from the side here; on the Fanuc lathe of this editor only the family of its number does', () => {
    expect(entry('G88').label).toMatch(/tapping/i);
    expect([entry('G83').tapping, entry('G85').tapping, entry('G87').tapping, entry('G89').tapping]).toEqual([undefined, undefined, undefined, undefined]);
  });

  it('the S of G1.1 is a speed of the C axis and belongs to its block', () => {
    expect(entry('G1.1').ownWords).toEqual(['S']);
  });
});

describe('words that are not what they look like', () => {
  it('codes whose words are values, never positions, feeds or speeds of the program', () => {
    expect(marked((e) => e.wordsAreData === true)).toEqual([
      'G10', 'G10.1', 'G109', 'G110', 'G112', 'G114.3', 'G130', 'G136', 'G137', 'G22', 'G5', 'G51.2', 'G65', 'G66', 'G66.1', 'M998', 'M999',
    ]);
  });

  it('S, F and T that are not for the tool in use (MX 358-370, 465, 491-494)', () => {
    expect(marked((e) => e.ratesFor === 'other-side')).toEqual(['G112']);
    expect(marked((e) => e.ratesFor === 'macro')).toEqual(['G130', 'G136', 'G137', 'G65', 'G66', 'G66.1']);
    expect(marked((e) => e.ratesFor === 'next-program')).toEqual(['M998', 'M999']);
    // Every macro call of the file has the mark.
    expect(marked((e) => e.call === true && e.wordsAreData === true && e.ratesFor === undefined)).toEqual([]);
  });

  it('axis words that are machine positions, or values of a mode', () => {
    for (const code of ['G27', 'G28', 'G29', 'G30', 'G53']) expect(axisWordsOf(entry(code)), code).toBe('machine');
    for (const code of ['G4', 'G7', 'G7.1', 'G12.1', 'G50', 'G52', 'G52.5', 'G53.5', 'G68.5', 'G110']) expect(axisWordsOf(entry(code)), code).toBe('data');
  });

  it('G22 forbids the inside, and its X is a radius (MX 49-50, 457-458)', () => {
    expect(text('G22')).toMatch(/always the inside/);
    expect(text('G22')).not.toMatch(/machine setting/);
    expect([param('G22', 'X')?.label, param('G22', 'I')?.label].every((label) => /radius/.test(label ?? ''))).toBe(true);
  });

  it('a P of a dwell counts turns under G99 (MX 129-130)', () => {
    expect(entry('G4').dwell).toMatchObject({ increments: 'P', turnsUnderFeedPerRev: true });
  });

  it('M98 repeats with L and P is the whole program number', () => {
    expect(param('M98', 'P')?.programNumber).toBe('plain');
    expect(param('M98', 'L')?.unit).toBe('count');
    expect(DB.codes.flatMap((e) => (e.params ?? []).filter((p) => p.programNumber === 'packed').map(() => e.code))).toEqual([]);
  });

  it('one number means different things here and in series M, so none is taken over (G73-G76, G83-G89, G90, G92, G94, G98, G99)', () => {
    for (const code of ['G70', 'G71', 'G72', 'G73', 'G74', 'G75', 'G76', 'G83', 'G85', 'G87', 'G88', 'G89', 'G90', 'G92', 'G94', 'G98', 'G99']) {
      const milling = DBS.mazak.codes.find((e) => e.code === code);
      if (milling) expect(entry(code).label, code).not.toBe(milling.label);
    }
    expect(entry('G98').sets?.feedUnit).toBe('per-minute');
    expect(entry('G99').sets?.feedUnit).toBe('per-rev');
  });
});

describe('what the commands refuse or leave', () => {
  it('codes below which gEdit does not know where a position is, and the codes that end them', () => {
    expect(marked((e) => frameOf(e) === 'open')).toEqual([
      'G1.1', 'G109', 'G110', 'G114.3', 'G12.1', 'G122', 'G122.1', 'G2.1', 'G3.1', 'G43.4', 'G43.5', 'G5', 'G51.2', 'G53.5', 'G6.1', 'G6.2', 'G68.5', 'G7', 'G7.1',
      'M562', 'M902',
    ]);
    for (const [open, close] of [['G12.1', 'G13.1'], ['G68.5', 'G69.5'], ['G122', 'G123'], ['G122.1', 'G123.1'], ['G110', 'G111'], ['G51.2', 'G50.2'], ['G114.3', 'G113'], ['G53.5', 'G52.5'], ['M902', 'M901'], ['M562', 'M563']]) {
      expect(frameOf(entry(close)), close).toBe('close');
      expect(entry(close).group, `${open} ${close}`).toBe(entry(open).group);
    }
  });

  it('codes that end the frame of another group too (MX 48, 50), and no other', () => {
    const own = marked((e) => e.frameEndsGroups !== undefined);
    expect(Object.fromEntries(own.map((code) => [code, entry(code).frameEndsGroups]))).toEqual({
      'G12.1': [entry('G122.1').group],
      'G13.1': [entry('G122').group],
      'G69.5': [entry('G122.1').group],
      'G7.1': [entry('G122.1').group],
    });
  });

  it('G31 without F runs at the feed written before, not at one from a parameter (MX 453)', () => {
    expect(entry('G31').description).toMatch(/feed per minute written before/);
    expect(entry('G31').description).toMatch(/alarm/);
    expect(entry('G31').description).not.toMatch(/parameter/);
  });

  it('a parameter decides which zero points hold before the first G52.5 (MX 424)', () => {
    expect(marked((e) => e.frameFromStart === true)).toEqual(['G52.5']);
    expect(entry('G52.5').description).toMatch(/F114 bit 6/);
  });

  it('G109 has no code that ends it: the other part of the file keeps the commands out', () => {
    const closers = DB.codes.filter((e) => e.group === entry('G109').group && frameOf(e) === 'close').map((e) => e.code);
    expect(closers).toEqual([]);
  });

  it('codes that shift the zero point', () => {
    expect(marked((e) => e.shift === true)).toEqual(['G10', 'G50', 'G52', 'G52.5', 'G53.5']);
  });

  it('no cycle has a description that Expand could write out', () => {
    expect(marked((e) => e.expand !== undefined)).toEqual([]);
  });

  it('a speed belongs to the spindle that was started, so each start has a group of its own', () => {
    expect([entry('M3').group, entry('M203').group, entry('M303').group]).toEqual(['spindle', 'toolSpindle', 'spindle2']);
  });
});

describe('5h-06: tool tip point control', () => {
  it('G43.4 reads rotary words, G43.5 a direction, and the end by G49 stands in the alarm list only', () => {
    expect(entry('G43.4').description).toMatch(/a tool direction by I, J and K is an alarm/);
    expect(entry('G43.5').description).toMatch(/the letter of a rotary axis is an alarm/);
    for (const code of ['G43.4', 'G43.5']) {
      expect(entry(code), code).toMatchObject({ group: 'tcpm', frame: 'open', conflicts: ['cycle'] });
      expect(entry(code).description, code).toMatch(/The alarm list names G49, alone in its block, as its end; the list of the turning codes has no G49/);
    }
  });
});
