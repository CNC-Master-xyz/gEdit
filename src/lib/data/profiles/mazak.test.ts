// The Mazak EIA/ISO milling profile (step D7.2 of docs/planning/more-dialects.md), written ahead
// of its registration: this test resolves it with a registry of its own. Facts:
// docs/planning/syntax/syntax-mazak.md.
//
// What is held here decides what a machinist sees first:
//
//   1. **Mazak or Fanuc?** Only a block that a Fanuc control does not write picks Mazak; every
//      other program scores the same on both and the tie goes to Fanuc (`detect.priority` -1
//      against 1). The user then sets the dialect.
//   2. **Which T is loaded?** Of `T1 T2 M6` the first: the second is the tool to prepare.
//   3. **What does H after M98 name?** A block number to start at, of this program or, with a
//      program named, of the called one.
//   4. **What is X50 without a point?** A parameter; the smallest step is 0.0001 mm.

import { describe, expect, it } from 'vitest';
import profileSchema from '../../../../schemas/profile.schema.json';
import machinesSchema from '../../../../schemas/machines.schema.json';
import mazakCodesJson from '$lib/data/codes/mazak.json';
import mazakJson from '$lib/data/profiles/mazak.json';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_SOURCES } from '$lib/data/profiles';
import { lookupWord } from '$lib/core/codes/lookup';
import { modalGroupsOf, resolveCodeDbs } from '$lib/core/codes/resolve';
import { noMachine } from '$lib/core/machines/effective';
import { classReadingOf } from '$lib/core/machines/numbers';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import type { LineState } from '$lib/core/nc/types';
import { compileProfile } from '$lib/core/profiles/compile';
import { detectProfile, detectResult, detectScores } from '$lib/core/profiles/detect';
import { OutlineIndex } from '$lib/core/profiles/outline';
import { resolveProfiles } from '$lib/core/profiles/resolve';
import { validateProfile } from '$lib/core/profiles/validate';
import type { CompiledProfile } from '$lib/core/profiles/types';
import { renumber } from '$lib/core/transforms/renumber';
import { listFixtures, openFixture } from '../../../../tests/unit/helpers/fixtures';
import { testValidator } from '../../../../tests/unit/helpers/jsonSchema';

const ID = 'mazak';
const FANUC = 'fanuc-gcode';
/** The distance the detection gate asks for between the winner and the runner-up. */
const MIN_MARGIN = 3;
/** What a marker is worth: above every line of the parent (5 at most), below a certain rule (20). */
const MARKER = 8;

// The registry of this test: the shipped files plus this one, which `index.ts` does not list yet.
const SOURCES = [
  ...BUILTIN_PROFILE_SOURCES.filter((source) => (source.raw as { id: string }).id !== ID),
  { raw: mazakJson, origin: 'builtin' as const },
];
const CODE_FILES: Record<string, unknown> = { ...BUILTIN_CODE_DB_JSON, mazak: mazakCodesJson };
const codeProblems: string[] = [];
const DB = resolveCodeDbs(CODE_FILES, (dialect, p) => codeProblems.push(`${dialect} ${p.path}: ${p.message}`)).mazak;
const RESOLVED = resolveProfiles(SOURCES);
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
const UNITS = [' ', 'A', '(A)', 'T1 ', 'T1', 'M6 ', 'G34.1 I1 ', 'G92.5 ', 'M98 ', 'H1 ', 'P1 ', '<A'];
const own = compiled(ID);
const fanuc = compiled(FANUC);
const WITHOUT = PROFILES.filter((cp) => cp !== own);

const read = (rel: string): string => {
  const opened = openFixture(rel);
  if (opened.refused !== null) throw new Error(`${rel} was refused: ${opened.refused}`);
  return opened.text;
};
const score = (cp: CompiledProfile, text: string, path: string | null = null): number => detectScores([cp], path, text)[0];
const markerOf = (line: string): number => own.re.detectContent.filter((rule) => rule.weight === MARKER && rule.re.test(line)).length;
/** A short Fanuc program with `lines` in the middle. */
const program = (...lines: string[]): string =>
  ['%', 'O1200 (PLATE)', 'N10 G21 G17 G40 G49 G80 G90 G94', 'N20 T1 M6', 'N30 G54 G0 X0. Y0. S2000 M3', 'N40 G43 H1 Z50.', ...lines, 'N90 G0 Z50. M9', 'N95 M30', '%'].join('\n');
const pick = (text: string, path: string | null = '/work/prog.nc', fallback = FANUC): string => detectProfile(PROFILES, path, text, fallback);
const toolRows = (cp: CompiledProfile, lines: string[]): [number, string | undefined][] => {
  const index = new OutlineIndex(cp);
  index.reset(lines);
  return index
    .items()
    .flatMap((item) => [item, ...(item.children ?? [])])
    .filter((item) => item.kind === 'tool')
    .map((item) => [item.line, item.tool]);
};
const renumbered = (lines: string[]): string[] =>
  renumber.run(lines, { cp: own, codes: DB, options: { start: 10, step: 10 }, firstLine: 1, machine: noMachine(own.profile) }).lines;

describe('the profile file', () => {
  it('resolves over the Fanuc profile, validates and fits the schema', () => {
    expect(RESOLVED.problems).toEqual([]);
    expect(codeProblems).toEqual([]);
    const raw = RESOLVED.resolved.find((entry) => (entry.profile as { id?: string }).id === ID)?.profile;
    const checked = validateProfile(raw, { modalGroups: modalGroupsOf(CODE_FILES, ID) });
    expect(checked.ok ? [] : checked.errors).toEqual([]);
    const ajv = testValidator();
    ajv.addSchema(machinesSchema);
    const schema = ajv.compile(profileSchema);
    expect(schema(mazakJson) ? [] : schema.errors).toEqual([]);
    expect([own.profile.extends, own.profile.codes, own.profile.machineType, own.profile.grammar]).toEqual([FANUC, ID, 'mill', fanuc.profile.grammar]);
  });

  it('keeps each marker at a small weight and every other rule of the parent', () => {
    expect([own.profile.detect.priority, fanuc.profile.detect.priority]).toEqual([-1, 1]);
    expect(own.profile.detect.extensions).toEqual(fanuc.profile.detect.extensions);
    const content = own.profile.detect.content;
    const markers = content.filter((rule) => rule.weight === MARKER);
    expect(markers).toHaveLength(3);
    expect(content.filter((rule) => rule.weight !== MARKER)).toEqual(fanuc.profile.detect.content);
    // G291 alone in a block, the ISO mode of a Siemens control (D7.6, isoModeDetect.test.ts), is heavier
    // and tells nothing between these profiles: every one of them has the same rule.
    const others = fanuc.profile.detect.content.filter((rule) => !rule.pattern.includes('G291'));
    expect(others).toHaveLength(fanuc.profile.detect.content.length - 1);
    expect(Math.max(...others.map((rule) => rule.weight))).toBeLessThanOrEqual(MARKER - MIN_MARGIN);
  });
});

describe('which programs open with it', () => {
  it.each([
    ['G92.5 X-310. Y-205. R15.'],
    ['G92.5 X0. Y0. I1. J1.'],
    ['G92.5 R0'],
    ['G34.1 X45. Y32. I24. J30. K6'],
    // The sign of K gives the direction of the holes: a clockwise pattern says it just as much.
    ['G34.1 X50. Y50. I40. J0. K-6'],
    ['G71.1 X45. Y32. Z-1.5 R3. Q9. P1. F240.'],
  ])('%s', (line) => {
    expect(markerOf(line), 'one marker').toBe(1);
    expect(score(own, line)).toBe(MARKER);
    expect(score(own, line) - score(fanuc, line)).toBeGreaterThanOrEqual(MIN_MARGIN);
    // The same block in a comment says nothing about the control.
    const words = line.replace(/\([^)]*\)/g, '');
    expect(markerOf(`(${words})`)).toBe(0);
    expect(markerOf(`N10 (${words}) X1.`)).toBe(0);
    // One such block decides a program that is Fanuc otherwise, whatever was open before.
    for (const fallback of [FANUC, ID]) {
      expect(pick(program(line), '/work/prog.nc', fallback)).toBe(ID);
      expect(pick(program(), '/work/prog.nc', fallback)).toBe(FANUC);
    }
  });

  it.each([
    ['T1 T2 M6', 'the tool to load and the next one: Fanuc mill-turn machines call tools so too'],
    ['N20 T1205 T1310 M6', 'the same with four digits'],
    ['T10.01 T11 M6', 'the same with a suffix'],
    ['M6 T1 T2', 'the same, M6 first'],
    ['T1 M6', 'one tool word'],
    ['T1 M6 T2', 'the next tool behind the change'],
    ['T2', 'the next tool alone'],
    ['T1.01 M6', 'one tool word with a suffix'],
    ['M6 T1', 'one tool word'],
    ['G6.1 P4 X1. Y1. Z1.', 'a spline on a Fanuc too'],
    ['G61.1', 'another control has it too'],
    ['G61.1 P1 ,K50', 'another control has it too'],
    ['G61.2 X1. Y1.', 'another control has it too'],
    ['G54.2 P1', 'the dynamic offset of a Fanuc'],
    ['G54.4 P1', 'the set-up correction of a Fanuc'],
    ['G54.1 P12', 'more work offsets'],
    ['M998', 'a builder code'],
    ['M999', 'a builder code'],
    ['G130', 'a macro number'],
    ['G122', 'a macro number'],
    ['G126', 'a macro number'],
    ['G136 X5.', 'a macro number'],
    ['G137', 'a macro number'],
    ['G31.1 X50. F100.', 'a skip of a Fanuc'],
    ['G31.3 X50. F100.', 'a skip of a Fanuc'],
    ['G5 P2', 'a high-speed mode'],
    ['M98 H900', 'a call inside the program'],
    ['M98 P100 H20 L2', 'a call'],
    ['G84 X1. Y1. Z-9. R2. F500. H1', 'a cycle word'],
    ['G81 X5. Y5. Z-9. R2. F150. L0', 'store only'],
    ['G34 X10. F1.', 'a thread'],
    ['G72.1 P3 X0. Y0. L4 R90.', 'a figure copy'],
    ['G92 X0. Y0.', 'a coordinate setting'],
    ['G92.1 X0. Y0.', 'a preset of the coordinates'],
    ['G71 P10 Q50', 'a lathe cycle'],
    ['(12-3-1)', 'a comment'],
    ['(CONTROL: MAZAK EIA/ISO)', 'a comment'],
    ['O4210(CLAMP PLATE)', 'a program number with its name'],
  ])('%s (%s) is no reason for it', (line) => {
    expect(markerOf(line)).toBe(0);
    expect(score(own, line)).toBe(score(fanuc, line));
    const text = program(line);
    expect(score(own, text)).toBe(score(fanuc, text));
    // With this profile in the list the file opens as it did without it: as Fanuc, a lathe cycle as a lathe.
    for (const fallback of [FANUC, ID]) {
      expect(pick(text, '/work/prog.nc', fallback)).toBe(detectProfile(WITHOUT, '/work/prog.nc', text, FANUC));
      expect(pick(text, '/work/prog.nc', fallback)).toBe(/^G7[01] P/.test(line) ? 'fanuc-lathe' : FANUC);
    }
  });

  it('picks its own programs, by content alone too, and leaves one without a marker to Fanuc', () => {
    for (const path of ['/work/a.nc', '/work/a.eia', '/work/a', null]) {
      for (const fallback of [FANUC, ID]) {
        expect(pick(read('nc/mazak/m01-bearing-block.eia'), path, fallback), String(path)).toBe(ID);
        expect(pick(read('nc/mazak/m02-no-marker.eia'), path, fallback), String(path)).toBe(FANUC);
      }
      expect(score(own, read('nc/mazak/m01-bearing-block.eia'), path) - score(fanuc, read('nc/mazak/m01-bearing-block.eia'), path)).toBeGreaterThanOrEqual(MIN_MARGIN);
      expect(score(own, read('nc/mazak/m02-no-marker.eia'), path)).toBe(score(fanuc, read('nc/mazak/m02-no-marker.eia'), path));
    }
    for (const rel of ['nc/mazak/m01-bearing-block.eia', 'nc/mazak/m02-no-marker.eia']) expect(detectResult(PROFILES, `/work/${rel}`, read(rel), FANUC).uncertain, rel).toBe(false);
  });

  it('scores every other program of the repository exactly as the Fanuc profile does', () => {
    const others = listFixtures('nc').filter((rel) => !/^nc\/(?:haas|mazak)\//.test(rel) && openFixture(rel).refused === null);
    expect(others.filter((rel) => rel.startsWith('nc/owner-public/fanuc-gcode/'))).toHaveLength(3);
    for (const rel of others) {
      const text = read(rel);
      const path = `/work/${rel}`;
      expect(score(own, text, path), rel).toBe(score(fanuc, text, path));
      expect(pick(text, path, FANUC), rel).toBe(detectProfile(WITHOUT, path, text, FANUC));
    }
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
    const rules = [...own.re.detectContent.map((rule) => rule.re), ...own.re.outline.map((rule) => rule.re), ...own.re.references.map((rule) => rule.trigger), own.re.toolTrigger, own.re.tool];
    for (const re of rules) {
      for (const unit of UNITS) {
        const short = cost(re, unit.repeat(4000 / unit.length));
        // Sixteen times the text: linear is about 5 ms at the longest, quadratic a second.
        const long = cost(re, unit.repeat(64000 / unit.length));
        expect(long, `${re.source} on "${unit}"`).toBeLessThan(Math.max(250, 48 * short));
      }
    }
  });
});

describe('the words', () => {
  it.each(['nc/mazak/m01-bearing-block.eia', 'nc/mazak/m02-no-marker.eia'])('tokenizes %s without an unknown code or character', (rel) => {
    const unknown: string[] = [];
    let state: LineState | undefined;
    read(rel).split('\n').forEach((line, i) => {
      const result = tokenizeLine(line, own, state);
      state = result.state;
      for (const token of result.tokens) {
        const code = token.kind === 'word' && (token.address === 'G' || token.address === 'M');
        if (token.kind === 'unknown' || (code && !lookupWord(DB, token))) unknown.push(`${i + 1}: ${token.text}`);
      }
    });
    expect(unknown).toEqual([]);
  });

  it('loads the first T of the block, with its suffix, and names no tool for T0', () => {
    expect(
      toolRows(own, ['T1 T2 M6', 'N20 T10.01 T11 M6', 'M06T3T4', 'T5 M6', 'N50 T6', 'N60 M6', 'T7 T0 M6', '(T8 T9 M6)', 'T0 T0 M6', 'T00T00M06']),
    ).toEqual([
      [1, '1'],
      [2, '10.01'],
      [3, '3'],
      [4, '5'],
      [6, '6'],
      [7, '7'],
    ]);
    expect(toolRows(own, read('nc/mazak/m01-bearing-block.eia').split('\n')).map(([, tool]) => tool)).toEqual(['1', '2', '3']);
  });

  it('allows four M codes in a block', () => {
    expect(own.profile.syntax.maxMCodes).toBe(4);
  });

  it('ends a program at M998 and M999 too, and lists the call from a block number', () => {
    const kinds = (line: string): string[] => own.re.outline.filter((rule) => rule.re.test(line)).map((rule) => rule.kind);
    for (const line of ['M2', 'M30', 'M99', 'M998 <POCKET> Q1', 'M999 Q1']) expect(kinds(line), line).toEqual(['end']);
    for (const line of ['M9', 'M90', 'M997', 'M9980']) expect(kinds(line), line).toEqual([]);
    const text = (line: string): string | undefined => own.re.outline.find((rule) => rule.kind === 'subprogram-call')?.re.exec(line)?.groups?.text;
    expect(['M98 P100 H20 L2', 'M98 H900', 'M98 <POCKET> L2', 'G65 <PROBE> A1.', 'G66.1 P9010'].map(text)).toEqual(['M98 P100 H20 L2', 'M98 H900', 'M98 <POCKET> L2', 'G65 <PROBE>', 'G66.1 P9010']);
  });
});

describe('block numbers', () => {
  it('follows H of a call inside the program', () => {
    expect(renumbered(['O1000', 'N1 M98 H20 L2', 'N2 GOTO 7', 'N7 M30', 'N20 G1 X5. F100.', 'N25 M99'])).toEqual([
      'O1000',
      'N10 M98 H40 L2',
      'N20 GOTO 30',
      'N30 M30',
      'N40 G1 X5. F100.',
      'N50 M99',
    ]);
  });

  it('leaves H as written where it names a block of another program', () => {
    expect(renumbered(['O1000', 'N1 M98 P2000 H7', 'N7 M30'])).toContain('N10 M98 P2000 H7');
    expect(renumbered(['O1000', 'N1 M98 <POCKET> H7', 'N7 M30'])).toContain('N10 M98 <POCKET> H7');
  });

  it('leaves the P and Q of a cycle, a tool offset H and a hole count as written', () => {
    const kept = ['G43 H7 Z5.', 'G4 P7', 'G82 X1. Y1. Z-5. R2. P7 F100.', 'G73 X1. Y1. Z-9. R2. Q7 F100.', 'G34.1 X1. Y1. I7. J0. K7', 'G54.1 P7'];
    const out = renumbered(['O1000', ...kept.map((line, i) => `N${i + 1} ${line}`), 'N7 M30']);
    expect(out.slice(1, -1).map((line) => line.replace(/^N\d+ /, ''))).toEqual(kept);
  });
});

describe('numbers without a point', () => {
  const decl = own.profile.machineParams?.numberInput;
  const preset = (id: string) => {
    const found = decl?.presets.find((p) => p.id === id);
    if (!found) throw new Error(`no preset ${id}`);
    return found.value;
  };
  it('offers the settings of parameter F91', () => {
    expect(decl?.presets.map((p) => p.id)).toEqual(['step-0-0001', 'step-0-001', 'whole-mm']);
    expect(decl?.default).toBe('step-0-0001');
    expect(own.profile.machineParams?.variants).toEqual([]);
  });
  it('reads lengths, feeds and dwell as the parameters say', () => {
    expect(classReadingOf('length', preset('step-0-0001'), 'mm')).toEqual({ mode: 'increment', unit: '0.0001' });
    expect(classReadingOf('length', preset('step-0-0001'), 'inch')).toEqual({ mode: 'increment', unit: '0.00001' });
    expect(classReadingOf('length', preset('step-0-001'), 'mm')).toEqual({ mode: 'increment', unit: '0.001' });
    expect(classReadingOf('length', preset('whole-mm'), 'mm')?.mode).toBe('calculator');
    for (const id of ['step-0-0001', 'step-0-001']) {
      expect(classReadingOf('feedPerMin', preset(id), 'mm'), id).toEqual({ mode: 'increment', unit: '1' });
      expect(classReadingOf('feedPerMin', preset(id), 'inch'), id).toEqual({ mode: 'increment', unit: '0.01' });
      expect(classReadingOf('feedPerRev', preset(id), 'mm'), id).toEqual({ mode: 'increment', unit: '0.0001' });
    }
    for (const p of decl?.presets ?? []) expect(classReadingOf('dwell', p.value, 'mm'), p.id).toEqual({ mode: 'increment', unit: '0.001' });
  });
});
