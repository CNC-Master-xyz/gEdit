// The Mazak profile of G-code series T, turning (step D7.7 of docs/planning/more-dialects.md), a
// child of the Fanuc lathe. Facts: docs/planning/syntax/mazak-integrex.md, from the Matrix EIA/ISO
// programming manual H740PB0031E (PDF pages below).
//
// What is held here decides what a machinist sees first:
//
//   1. **Mazak or Fanuc?** Only a block that a Fanuc lathe and a Mazak in series M do not write
//      picks this dialect, and a code that only series M has rules it out (MX 34-37). Every other program scores the same on both and the tie goes to Fanuc.
//   2. **Which tool?** `T001T002M6` is tool 1 of the upper turret with tool 2 waiting, `T0101` is
//      tool 1 of the lower turret.
//   3. **Which part of the file runs?** What stands behind the first `M30` belongs to the other
//      turret, and `G109 L2` says so.
//   4. **What was inherited is right here.** Every list of the parent is named below with its page.

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import machinesSchema from '../../../../schemas/machines.schema.json';
import profileSchema from '../../../../schemas/profile.schema.json';
import own from '$lib/data/profiles/mazak-t.json';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_SOURCES } from '$lib/data/profiles';
import { lookupWord } from '$lib/core/codes/lookup';
import { modalGroupsOf, resolveCodeDbs } from '$lib/core/codes/resolve';
import { noMachine } from '$lib/core/machines/effective';
import { classReadingOf } from '$lib/core/machines/numbers';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { LineState } from '$lib/core/nc/types';
import { findSections } from '$lib/core/channels/resolve';
import { compileProfile } from '$lib/core/profiles/compile';
import { detectProfile, detectResult, detectScores } from '$lib/core/profiles/detect';
import { OutlineIndex } from '$lib/core/profiles/outline';
import { resolveProfiles } from '$lib/core/profiles/resolve';
import type { CompiledProfile } from '$lib/core/profiles/types';
import { validateProfile } from '$lib/core/profiles/validate';
import { renumber } from '$lib/core/transforms/renumber';
import { listFixtures, openFixture } from '../../../../tests/unit/helpers/fixtures';
import { testValidator } from '../../../../tests/unit/helpers/jsonSchema';

const ID = 'mazak-t';
const LATHE = 'fanuc-lathe';
const MILL = 'mazak';
/** The distance the detection gate asks for between the winner and the runner-up. */
const MIN_MARGIN = 3;
/** What a marker is worth: above every line of the parent (6 at most), below a certain rule (20). */
const MARKER = 8;

const RESOLVED = resolveProfiles(BUILTIN_PROFILE_SOURCES);
const PROFILES: CompiledProfile[] = RESOLVED.resolved.map((entry) => {
  const checked = validateProfile(entry.profile);
  if (!checked.ok) throw new Error(checked.errors.join('; '));
  return compileProfile(checked.profile);
});
const compiled = (id: string): CompiledProfile => {
  const found = PROFILES.find((cp) => cp.profile.id === id);
  if (!found) throw new Error(`no profile ${id}`);
  return found;
};
const mazakT = compiled(ID);
const lathe = compiled(LATHE);
const WITHOUT = PROFILES.filter((cp) => cp !== mazakT);
const DB = resolveCodeDbs(BUILTIN_CODE_DB_JSON, () => undefined)[ID];

const read = (rel: string): string => {
  const opened = openFixture(rel);
  if (opened.refused !== null) throw new Error(`${rel} was refused: ${opened.refused}`);
  return opened.text;
};
const score = (cp: CompiledProfile, text: string, path: string | null = null): number => detectScores([cp], path, text)[0];
const markerOf = (line: string): number => mazakT.re.detectContent.filter((rule) => rule.weight === MARKER && rule.re.test(line)).length;
/** A short program of a Fanuc lathe with `lines` in the middle. */
const program = (...lines: string[]): string =>
  ['%', 'O1200 (SHAFT)', 'N10 G21 G18 G40 G97 G99', 'N20 G28 U0. W0.', 'N30 T0101', 'N40 G50 S2400', 'N50 G96 S180 M3', 'N60 G0 X52. Z2.', ...lines, 'N90 G28 U0. W0.', 'N95 M30', '%'].join('\n');
const pick = (text: string, path: string | null = '/work/prog.nc', fallback = 'fanuc-gcode'): string => detectProfile(PROFILES, path, text, fallback);
const toolRows = (cp: CompiledProfile, lines: string[]): [number, string | undefined][] => {
  const index = new OutlineIndex(cp);
  index.reset(lines);
  return index
    .items()
    .flatMap((item) => [item, ...(item.children ?? [])])
    .filter((item) => item.kind === 'tool')
    .map((item) => [item.line, item.tool]);
};
const FIXTURES = ['t01-turned-shaft', 't02-two-turrets', 't03-milled-flange', 't04-no-marker'].map((name) => `nc/mazak-t/${name}.nc`);

describe('the profile file', () => {
  it('resolves over the Fanuc lathe, validates and fits the schema', () => {
    expect(RESOLVED.problems).toEqual([]);
    const raw = RESOLVED.resolved.find((entry) => (entry.profile as { id?: string }).id === ID)?.profile;
    const checked = validateProfile(raw, { modalGroups: modalGroupsOf(BUILTIN_CODE_DB_JSON, ID) });
    expect(checked.ok ? [] : checked.errors).toEqual([]);
    const ajv = testValidator();
    ajv.addSchema(machinesSchema);
    const schema = ajv.compile(profileSchema);
    expect(schema(own) ? [] : schema.errors).toEqual([]);
    expect([own.extends, own.codes, own.machineType]).toEqual([LATHE, ID, 'lathe']);
  });

  it('keeps each marker at a small weight and every other rule of the parent', () => {
    expect(mazakT.profile.detect.priority).toBe(-1);
    const { content } = mazakT.profile.detect;
    expect(content.filter((rule) => rule.weight === MARKER)).toHaveLength(4);
    expect(content.filter((rule) => rule.weight !== MARKER)).toEqual(lathe.profile.detect.content);
    expect(mazakT.profile.detect.vetoes).toHaveLength(1);
    expect(mazakT.profile.detect.extensions).toEqual(lathe.profile.detect.extensions);
  });

  // A list is inherited whole. These are all the parent's lists and settings that the child does not
  // write; each was read against the manual. A new one in the parent has to be read too.
  it('takes over only what is right for series T', () => {
    const inherited: string[] = [];
    const walk = (parent: Record<string, unknown>, child: Record<string, unknown> | undefined, path: string): void => {
      for (const [key, value] of Object.entries(parent)) {
        if (child === undefined || !(key in child)) inherited.push(path + key);
        else if (value !== null && typeof value === 'object' && !Array.isArray(value)) walk(value as Record<string, unknown>, child[key] as Record<string, unknown>, `${path}${key}.`);
      }
    };
    walk(lathe.profile as unknown as Record<string, unknown>, own as unknown as Record<string, unknown>, '');
    expect(inherited.sort()).toEqual(
      [
        'addresses.arcCenter', // I and K from the arc start, radius values: MX 49-50, 59-63
        'addresses.arcCenterMode',
        'addresses.diameter', // X and U: MX 49
        'addresses.feed',
        'addresses.sharedSpindleWord', // one S for all three spindles: MX 462, 478
        'addresses.spindle',
        'addresses.tool',
        'compare',
        'detect.extensions',
        'detect.yields', // the ISO switch of another maker; no code of a Mazak in series T
        'editing',
        'files.defaultExtension',
        'files.encoding',
        'files.extensions',
        'files.lineEnding',
        'files.newFileLineEnding',
        'grammar',
        'machineParams.units',
        'modal', // G18 G97 G99 at the start; the manual leaves G98 or G99 to parameter F93 (MX 112)
        'numbering.digits',
        'numbering.max', // N with five digits: MX 29, 31
        'numbering.onOverflow',
        'numbering.restartAtProgramStart',
        'numbering.skipEmpty',
        'numbering.skipStartingWith',
        'numbering.spacesAfter',
        'numbering.start',
        'numbering.step',
        'onLoad',
        'program.start', // O with eight digits: MX 29, 31
        'syntax.blockNumber.altPrefixes',
        'syntax.blockNumber.mandatory',
        'syntax.blockNumber.mode',
        'syntax.blockNumber.prefix',
        'syntax.blockSkip', // "/" in front of the block: MX 30
        'syntax.comments',
        'syntax.cycleRAbsoluteWith', // names choices of a machine setting this dialect does not have
        'syntax.decimalSeparator',
        'syntax.plainTextRun',
        'syntax.programNames', // <NAME>: MX 351-352
        'syntax.systemVariableNumbers',
        'syntax.tcpTableCoordinates',
        'syntax.variables',
        'syntax.wordSeparatorRequired',
        'toolList',
      ].sort(),
    );
    expect(mazakT.profile.machineParams?.variants?.map((v) => v.id)).toEqual(['toolWord', 'counterSpindleY']);
    expect(mazakT.profile.modal?.initial).toEqual({ feedmode: 'G99', plane: 'G18', spindlemode: 'G97' });
  });
});

describe('which programs open with it', () => {
  it.each([
    ['G53.5'], // MX 425-427
    ['G52.5'],
    ['G122.1'], // MX 49
    ['N10 G0 G123.1'],
    ['G68.5 X50. Y0. Z100. I0 J1 K0 R-90.'], // MX 436-444
    ['N5 G68.5 X[#1] Y0 Z0 I0. J1. K0. R30.'],
    ['T001T002M6 D001'], // MX 139, 143
    ['N40 T2 T3 M06 D2'],
  ])('%s', (line) => {
    expect(markerOf(line), 'a marker').toBeGreaterThanOrEqual(1);
    expect(score(mazakT, line) - score(lathe, line)).toBeGreaterThanOrEqual(MIN_MARGIN);
    expect(markerOf(`(${line.replace(/\([^)]*\)/g, '')})`)).toBe(0);
    for (const fallback of [LATHE, ID, MILL]) {
      expect(pick(program(line), '/work/prog.nc', fallback)).toBe(ID);
      expect(pick(program(), '/work/prog.nc', fallback)).toBe(LATHE);
    }
  });

  it.each([
    ['G109 L1', 'a turret of either series: MX 36'],
    ['N20 G109L2', 'the same'],
    ['G65 P9010 T1 T2 M6 D1', 'arguments of a macro'],
    ['G109', 'a macro number of a builder'],
    ['G109 L3', 'no such part'],
    ['G109 X10.', 'a macro number of a builder'],
    ['G1091 L1', 'another number'],
    ['G68.5', 'no words that prove it'],
    ['G68 X0. Z0. I0 J1 K0 R30.', 'the rotation of a Mazak in series M'],
    ['G53', 'the machine position both have'],
    ['G52 X0.', 'the shift both have'],
    ['G53.6', 'another number'],
    ['G122', 'also a mirror of another control'],
    ['G123', 'also a mirror of another control'],
    ['G112 M3 S500', 'on a Fanuc the polar mode'],
    ['G110', 'a macro number'],
    ['G88 X20. C0. Z-10. R3. F1.', 'the side tapping cycle a Fanuc lathe has too'],
    ['G88.2 X20. Z-10. F1.', 'close to it'],
    ['T1 M6', 'the tool change of many mill-turn machines'],
    ['T1 T2 M6', 'also the change of a Mazak in series M'],
    ['T0101', 'every lathe'],
    ['M950', 'a builder code'],
    ['P10', 'a parameter block'],
    ['G76 X27.5 Z-30. P1.2 Q0.3 F2.', 'the thread cycle of every lathe of this kind'],
    ['(G109 L1)', 'a comment'],
  ])('%s (%s) is no reason for it', (line) => {
    expect(markerOf(line)).toBe(0);
    expect(score(mazakT, line)).toBe(score(lathe, line));
    const text = program(line);
    for (const fallback of ['fanuc-gcode', LATHE]) expect(pick(text, '/work/prog.nc', fallback)).toBe(detectProfile(WITHOUT, '/work/prog.nc', text, fallback));
  });

  // The lists of both series stand side by side in MX 34-37. The first program is the one the second
  // reading of this dialect was done with: it opened as series T, and its left-hand tap was scaled.
  const SERIES_M: [string, string[]][] = [
    ['a drilling program of the upper turret', ['O20 (UPPER TURRET)', 'G109 L1', 'G90 G94 G17 G21 G40 G80', 'T01 T02 M6', 'S500 M3', 'G54 G0 X10. Y10.', 'G43 Z50. H1', 'G74 Z-15. R2. F500.', 'X30.', 'G80', 'G0 Z100.', 'M30']],
    ['the same without its length offset', ['O21', 'G109 L1', 'G90 G94 G17 G21 G40 G80', 'S500 M3', 'G0 X10. Y10.', 'Z50.', 'G74 Z-15. R2. F500.', 'X30.', 'G80', 'G0 Z100.', 'M30']],
    ['a turning program of both turrets', ['O22', 'G109 L1', 'G90 G18 G95', 'G10.9 X1', 'T001 T002 M6', 'G92 S2500', 'G96 S180 M3', 'G271 U2. R1.', 'G271 P10 Q20 U0.4 W0.1 F0.25', 'N10 G0 X20.', 'N20 G1 X60. F0.1', 'M30', 'G109 L2', 'G292 X58. Z-20. F1.5', 'M30']],
    ['a tool change with an offset word', ['O23', 'G90 G17 G21', 'T1 T2 M6 D1', 'S2000 M3', 'G43 Z50. H1', 'G81 X10. Y10. Z-5. R2. F500.', 'G80', 'M30']],
  ];
  it.each(SERIES_M)('a series M program is not taken over: %s', (_, lines) => {
    const text = lines.join('\n');
    for (const path of ['/work/a.nc', '/work/a.eia', null])
      for (const fallback of ['fanuc-gcode', LATHE, MILL]) expect(pick(text, path, fallback)).toBe(detectProfile(WITHOUT, path, text, fallback));
  });

  it.each(['G10.9 X1', 'G270 P10 Q20', 'G284.2 Z-15. R2. F0.75', 'N10 G288 Z10. X20. F1.', 'G292 X20. F1.5', 'G33 Z-20. F1.', 'G43 H1 Z50.', 'G91 G28 X0. Z0.', 'G95', 'G81 Z-5. R2. F100.', 'G54.2 P1', 'G51.1 X0.'])(
    '%s stands in the list of series M only and rules it out',
    (line) => {
      expect(score(mazakT, [line, 'G53.5', 'T001T002M6 D001'].join('\n'))).toBe(0);
      expect(score(mazakT, [`(${line})`, 'G53.5'].join('\n'))).toBeGreaterThan(0);
    },
  );

  it.each(['M98 <G43-CLEAN>', 'M98 <PART G91>', 'G65 <A G81> A1.', '(ROUGH) M98 <G43>', '(TAP WITH G84.3', 'G0 X20. (NOT G91', '(A (B) G91)', '(A) (G43)'])(
    'a code of series M in a name or a comment is no code: %s',
    (line) => {
      expect(score(mazakT, [line, 'G53.5'].join('\n'))).toBeGreaterThan(0);
    },
  );

  it.each(['M98 <CLEAN> G91', '(ROUGH) G43 H1', '(A) (B) M98 <C> G81 Z-5.', '/G91', 'N10G91G28X0.'])('behind a name or a comment it is one: %s', (line) => {
    expect(score(mazakT, [line, 'G53.5'].join('\n'))).toBe(0);
  });

  it('a mark in a name or an open comment decides nothing', () => {
    for (const line of ['M98 <G53.5-SETUP>', 'M98 <T1T2M6D1>', '(BEFORE G53.5', 'M98 <G122.1>']) expect(markerOf(line), line).toBe(0);
    for (const line of ['M98 <SETUP> G53.5', '(A) G53.5', '(A) T001T002M6 D001']) expect(markerOf(line), line).toBe(1);
  });

  it.each(['G90 G0', 'G43.4', 'G43.5', 'G50 S2000', 'G50.2', 'G34 Z-10. F1.', 'G85 Z-5. F0.1', 'G89 X20. F0.1', 'G71 U2. R1.', 'G92 X20. Z-5. F1.', 'G234.1', 'G68.5 X0 Z0', 'G5 P2', 'G28 U0 W0', 'G9', 'G114.3'])('%s stands in series T too and rules nothing out', (line) => {
    expect(score(mazakT, [line, 'G53.5'].join('\n'))).toBeGreaterThanOrEqual(MARKER);
  });

  it('picks its own programs, by content alone too, and leaves one without a marker to the Fanuc lathe', () => {
    for (const rel of FIXTURES) {
      const expected = rel.includes('no-marker') ? LATHE : ID;
      for (const path of ['/work/a.nc', '/work/a.eia', '/work/a', null]) expect(pick(read(rel), path), `${rel} ${path}`).toBe(expected);
      expect(detectResult(PROFILES, `/work/${rel}`, read(rel), 'fanuc-gcode').uncertain, rel).toBe(false);
    }
  });

  it('scores every other program of the repository as the Fanuc lathe does or not at all, and opens each as before', () => {
    const others = listFixtures('nc').filter((rel) => !rel.startsWith('nc/mazak-t/') && openFixture(rel).refused === null);
    expect(others.filter((rel) => /^nc\/(?:fanuc-lathe|mazak|haas|brother|okuma)\//.test(rel)).length).toBeGreaterThanOrEqual(8);
    for (const rel of others) {
      const text = read(rel);
      const path = `/work/${rel}`;
      expect(text.split('\n').filter((line) => markerOf(line) > 0), rel).toEqual([]);
      // A code of series M in it rules this dialect out.
      const own = score(mazakT, text, path);
      if (own !== 0) expect(own, rel).toBe(score(lathe, text, path));
      for (const fallback of ['fanuc-gcode', LATHE]) expect(pick(text, path, fallback), rel).toBe(detectProfile(WITHOUT, path, text, fallback));
    }
  });

  it('finds no marker in the templates of any other dialect', () => {
    const root = join(process.cwd(), 'tests/fixtures/templates');
    let seen = 0;
    for (const dir of readdirSync(root, { withFileTypes: true }).filter((d) => d.isDirectory() && d.name !== ID)) {
      for (const name of readdirSync(join(root, dir.name)).filter((n) => n.endsWith('.json'))) {
        const { expected } = JSON.parse(readFileSync(join(root, dir.name, name), 'utf8')) as { expected?: string | string[] };
        const text = Array.isArray(expected) ? expected.join('\n') : (expected ?? '');
        if (text !== '') seen += 1;
        expect(text.split('\n').filter((line) => markerOf(line) > 0), `${dir.name}/${name}`).toEqual([]);
      }
    }
    expect(seen).toBeGreaterThan(100);
  });

  it('reads a long line in time proportional to its length', () => {
    const cost = (re: RegExp, line: string): number => {
      let best = Infinity;
      for (let run = 0; run < 3; run++) {
        const started = performance.now();
        re.test(line);
        best = Math.min(best, performance.now() - started);
      }
      return best;
    };
    const rules = [
      ...mazakT.re.detectContent.map((rule) => rule.re),
      ...mazakT.re.outline.map((rule) => rule.re),
      ...mazakT.re.references.map((rule) => rule.trigger),
      ...(mazakT.re.calls ?? []).map((rule) => rule.trigger),
      mazakT.re.toolTrigger,
      mazakT.re.tool,
    ];
    for (const re of rules) {
      for (const unit of [' ', 'A', '(A)', '(', 'T1 ', 'T001', 'G109 ', 'G109 L1 ', 'G68.5 I1 ', 'G71 ', 'A1 ', 'G53.5 ', 'M98 Q1 ']) {
        const short = cost(re, unit.repeat(4000 / unit.length));
        // Sixteen times the text: linear is about 5 ms at the longest, quadratic a second.
        const long = cost(re, unit.repeat(64000 / unit.length));
        expect(long, `${re.source} on "${unit}"`).toBeLessThan(Math.max(250, 48 * short));
      }
    }
  });
});

describe('the words', () => {
  it.each(FIXTURES)('tokenizes %s without an unknown code or character', (rel) => {
    const unknown: string[] = [];
    let state: LineState | undefined;
    read(rel).split('\n').forEach((line, i) => {
      const result = tokenizeLine(line, mazakT, state);
      state = result.state;
      for (const token of result.tokens) {
        // M950 to M997 are waits of the machine setting, not entries of the code file.
        const code = token.kind === 'word' && (token.address === 'G' || token.address === 'M') && !/^M9[5-9]\d$/.test(token.text);
        if (token.kind === 'unknown' || (code && !lookupWord(DB, token))) unknown.push(`${i + 1}: ${token.text}`);
      }
    });
    expect(unknown).toEqual([]);
  });

  it('reads the tool of the upper turret from the first T in front of M6, and of the lower one from T with an offset (MX 139-143)', () => {
    expect(toolRows(mazakT, ['T001T002M6 D001', 'T0202', 'T12 M6 D3', 'T003T000M6', 'T001001', 'T0100', 'T000T003M6', 'T0000', 'T5.01 T6.01 M6', '(T0303)', 'M6'])).toEqual([
      [1, '001'],
      [2, '02'],
      [3, '12'],
      [4, '003'],
      [5, '001'],
      [6, '01'],
      [9, '5.01'],
    ]);
    // The Fanuc lathe reading of the same change block has no tool at all.
    expect(toolRows(lathe, ['T001T002M6 D001'])).toEqual([]);
  });

  it('takes no tool from a block for the other side: G112 L1 T02, G112 T0202 (MX 465)', () => {
    const lines = ['T0101', 'G112 L1 T02', 'G112 T0202', 'N5G112L2T0303M203', 'G112 T001T002M6', 'T0404'];
    for (const choice of ['byLength', 'offset3']) {
      const overlay = mazakT.profile.machineParams?.variants?.find((v) => v.id === 'toolWord')?.choices.find((c) => c.value === choice)?.overlay;
      expect(overlay?.toolCall?.ignore, choice).toBe(mazakT.profile.toolCall.ignore);
    }
    expect(toolRows(mazakT, lines).map(([line]) => line)).toEqual([1, 6]);
  });

  it('allows loop numbers up to 127 (MX 404-405)', () => {
    expect(mazakT.profile.syntax.maxLoopNumber).toBe(127);
    expect(lathe.profile.syntax.maxLoopNumber).toBeUndefined();
  });

  it('lists both kinds of part ends and the start of the other turret', () => {
    expect(mazakT.profile.program.partStart).toBeDefined();
    const start = new RegExp(mazakT.profile.program.partStart ?? '');
    // MX 459, note 1: a point or a minus sign behind L is ignored.
    expect(['G109 L1', 'N150 G109L2', 'G0109 L02', 'G109 L2.', 'G109 L-1', 'G109 L1.0'].map((line) => start.test(line))).toEqual([true, true, true, true, true, true]);
    expect(['G109', 'G109 L3', 'G1090 L1', 'G109 L1.5'].map((line) => start.test(line))).toEqual([false, false, false, false]);
  });
});

describe('the preset for two turrets in one file', () => {
  const preset = mazakT.profile.machineParams?.channels?.presets.find((p) => p.id === 'mazak-t-2turret');
  const sectionsOf = (one: string, two: string): [string, number, number][] => {
    if (!preset) throw new Error('no preset');
    const lines = ['O1', 'G98', one, 'T001T000M6', 'M30', two, 'T0101', 'M30'];
    return findSections(lines, mazakT, preset.value).sections.flatMap((s) => s.ranges.map((r): [string, number, number] => [s.channel.id, r.startLine, r.endLine]));
  };
  // MX 459, note 1. With `L2.` alone unread, the second part was given to the upper turret.
  it.each([['G109 L1', 'G109 L2'], ['G109 L1.', 'G109 L2.'], ['G109 L-1', 'G109 L-2'], ['G109 L1', 'G109 L2.'], ['G109 L1.', 'G109 L2'], ['G109L01', 'G109 L2.0']])(
    '%s and %s start the parts of the two turrets',
    (one, two) => {
      expect(sectionsOf(one, two)).toEqual([['1', 3, 5], ['2', 6, 8]]);
    },
  );
  it('G109 L1.5 and G109 L3 start none', () => {
    expect(sectionsOf('G109 L1.5', 'G109 L3')).toEqual([]);
  });
});

describe('block numbers', () => {
  const renumbered = (lines: string[]): string[] =>
    renumber.run(lines, { cp: mazakT, codes: DB, options: { start: 10, step: 10 }, firstLine: 1, machine: noMachine(mazakT.profile) }).lines;

  it('follows Q after M98 and P Q of the roughing cycles', () => {
    expect(renumbered(['O1000', 'N1 M98 Q500', 'N2 G71 U2. R1.', 'N3 G71 P4 Q5 U0.4 W0.1 F0.2', 'N4 G0 X20.', 'N5 G1 Z-10.', 'N6 M30', 'N500 G1 X5.', 'N501 M99'])).toEqual([
      'O1000',
      'N10 M98 Q70',
      'N20 G71 U2. R1.',
      'N30 G71 P40 Q50 U0.4 W0.1 F0.2',
      'N40 G0 X20.',
      'N50 G1 Z-10.',
      'N60 M30',
      'N70 G1 X5.',
      'N80 M99',
    ]);
  });

  it('leaves the numbers of a contour that stands in another program (A), and those of a called one', () => {
    const kept = ['G71 A2000 P20 Q30 U0.4 F0.2', 'M98 P1234 Q20', 'M98 P20', 'G4 P20', 'G76 P010060 R0.03'];
    const out = renumbered(['O1000', ...kept.map((line, i) => `N${i + 1} ${line}`), 'N20 G0 X1.', 'N30 M30']);
    expect(out.slice(1, 1 + kept.length).map((line) => line.replace(/^N\d+ /, ''))).toEqual(kept);
  });
});

describe('numbers without a point (MX 29, 113)', () => {
  const decl = mazakT.profile.machineParams?.numberInput;
  it.each([
    ['step-0-0001', '0.0001', '0.001'],
    ['step-0-001', '0.001', '0.001'],
    ['whole-mm', null, '0.001'],
  ] as const)('%s', (id, length, dwell) => {
    const preset = decl?.presets.find((p) => p.id === id);
    if (!preset) throw new Error(`no preset ${id}`);
    const step = (cls: 'length' | 'dwell'): string | null => {
      const reading = classReadingOf(cls, preset.value, 'mm');
      return reading?.mode === 'increment' ? reading.unit : null;
    };
    expect([step('length'), step('dwell')]).toEqual([length, dwell]);
  });
});
