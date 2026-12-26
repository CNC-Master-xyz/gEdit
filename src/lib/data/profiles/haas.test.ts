// The Haas milling profile (step D7.2 of docs/planning/more-dialects.md), written ahead of its
// registration: this test resolves it with a registry of its own. Facts:
// docs/planning/syntax/syntax-haas.md.
//
// What is held here decides what a machinist sees first:
//
//   1. **Haas or Fanuc?** Haas programs look like Fanuc programs. Only a block that a Fanuc
//      control does not write picks Haas; every other program scores the same on both and the
//      tie goes to Fanuc (`detect.priority` -1 against 1). The user then sets the dialect.
//   2. **When does the tool change?** At `M6`, and at `M16` too.
//   3. **What does P after M97 name?** A block of the same program, so renumbering follows it.
//      On a Fanuc the same number ends the macro interrupt.
//   4. **What is X50 without a point?** A setting of the machine (162, and 77 for F).

import { describe, expect, it } from 'vitest';
import profileSchema from '../../../../schemas/profile.schema.json';
import machinesSchema from '../../../../schemas/machines.schema.json';
import haasCodesJson from '$lib/data/codes/haas.json';
import haasJson from '$lib/data/profiles/haas.json';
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

const ID = 'haas';
const FANUC = 'fanuc-gcode';
/** The distance the detection gate asks for between the winner and the runner-up. */
const MIN_MARGIN = 3;
/** What a marker is worth: above every line of the parent (5 at most), below a certain rule (20). */
const MARKER = 8;

// The registry of this test: the shipped files plus this one, which `index.ts` does not list yet.
const SOURCES = [
  ...BUILTIN_PROFILE_SOURCES.filter((source) => (source.raw as { id: string }).id !== ID),
  { raw: haasJson, origin: 'builtin' as const },
];
const CODE_FILES: Record<string, unknown> = { ...BUILTIN_CODE_DB_JSON, haas: haasCodesJson };
const codeProblems: string[] = [];
const DB = resolveCodeDbs(CODE_FILES, (dialect, p) => codeProblems.push(`${dialect} ${p.path}: ${p.message}`)).haas;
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
const UNITS = [' ', 'A', '(A)', 'G154 ', 'M97 ', 'G13 I1 ', 'G70 J1 ', 'G47 P0 ', 'M16 ', 'T1 ', 'M98 '];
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
    expect(schema(haasJson) ? [] : schema.errors).toEqual([]);
    expect([own.profile.extends, own.profile.codes, own.profile.machineType, own.profile.grammar]).toEqual([FANUC, ID, 'mill', fanuc.profile.grammar]);
  });

  it('keeps each marker at a small weight and every other rule of the parent', () => {
    expect([own.profile.detect.priority, fanuc.profile.detect.priority]).toEqual([-1, 1]);
    expect(own.profile.detect.extensions).toEqual(fanuc.profile.detect.extensions);
    const content = own.profile.detect.content;
    const markers = content.filter((rule) => rule.weight === MARKER);
    expect(markers).toHaveLength(8);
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
    ['G154 P3'],
    ['N200 G90 G154 P99'],
    ['G187 P1 E0.12'],
    ['N70 G187 E0.05'],
    ['M97 P900 L2'],
    ['N10 M97 P1000'],
    ['G13 X42. Y36. Z-3.5 I5. K21. Q4.5 D1 F260.'],
    ['G12 I5. K21. Q4.5 D01 F260. L3'],
    ['G150 X0. Y10. Z-8. R0. J5. K0.2 P2100 Q4. D1 G41 F300.'],
    ['G47 P0 X10. Y64. Z-0.2 R1.5 I0. J4. F180. (COVER 17)'],
    ['G47 P1 X10. Y64. Z-0.2 R1.5 I0. J4. F180. (###)'],
    ['G70 X42. Y36. I30. J20. L6'],
    ['G71 I30. J20. K15. L6'],
    ['G72 I15. J0. L5'],
    ['G161 E16. F130.'],
    ['G162 E16. F130. P0.5'],
    ['G165 E9. F90.'],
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
    ['G13 I22. D1 F300.', 'other controls cut a full circle the same way'],
    ['G12.1', 'polar interpolation'],
    ['G187', 'the number of a macro'],
    ['G187 X10. Z-5.', 'a cycle of another control'],
    ['G154 X10.', 'no offset number'],
    ['G54.1 P3', 'the Fanuc form of more work offsets'],
    ['M97', 'ends the macro interrupt'],
    ['M96 P2000', 'macro interrupt on'],
    ['G103 P1', 'a macro number'],
    ['G112', 'another spelling of G12.1'],
    ['G113', 'another spelling of G13.1'],
    ['G107 C30.', 'another spelling of G7.1'],
    ['G110', 'a macro number'],
    ['G129', 'a macro number'],
    ['G101 X0.', 'a macro number'],
    ['G100 X0.', 'a macro number'],
    ['G150', 'ends normal-direction control'],
    ['G151', 'normal-direction control'],
    ['G47 G0 X10. D1', 'a tool offset'],
    ['G47 P0 X10. Y5. J4.', 'no text to cut'],
    ['G70 P10 Q50', 'a lathe cycle'],
    ['G71 P10 Q50 U0.4 W0.1 F0.3', 'a lathe cycle'],
    ['G72 W2. R0.5', 'a lathe cycle'],
    ['G72.1 P3 X0. Y0. L4 R90.', 'a figure copy'],
    ['G83 X5. Y5. Z-20. R2. I6. J1. K2. F150.', 'peck words some Fanuc macros share'],
    ['G81 X5. Y5. Z-9. R2. F150. L0', 'store only'],
    ['G161', 'a macro number'],
    ['G53 Z0.', 'a machine position'],
    ['M16', 'a builder code'],
    ['T1 M06 (D10 END MILL)', 'a tool comment'],
    ['(POST: HAAS VF-2)', 'a comment'],
    ['O01180 (SPACER)', 'a five-digit program number'],
    ['G136 X5. Y5. F200.', 'a builder code'],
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
        expect(pick(read('nc/haas/h01-gear-cover.nc'), path, fallback), String(path)).toBe(ID);
        expect(pick(read('nc/haas/h02-no-marker.nc'), path, fallback), String(path)).toBe(FANUC);
      }
      expect(score(own, read('nc/haas/h01-gear-cover.nc'), path) - score(fanuc, read('nc/haas/h01-gear-cover.nc'), path)).toBeGreaterThanOrEqual(MIN_MARGIN);
      expect(score(own, read('nc/haas/h02-no-marker.nc'), path)).toBe(score(fanuc, read('nc/haas/h02-no-marker.nc'), path));
    }
    for (const rel of ['nc/haas/h01-gear-cover.nc', 'nc/haas/h02-no-marker.nc']) expect(detectResult(PROFILES, `/work/${rel}`, read(rel), FANUC).uncertain, rel).toBe(false);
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

  it('takes nothing from a program of another control that shares a number', () => {
    // A thread cycle, a slot offset with W and an offset of a tilted table: other controls.
    for (const line of ['G187 X30. Z-20. K1.5 F2.', 'G154 W-10.', 'G154 A1=30 B1=20', 'G70 D8 T1 M6']) expect(markerOf(line), line).toBe(0);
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
  it.each(['nc/haas/h01-gear-cover.nc', 'nc/haas/h02-no-marker.nc'])('tokenizes %s without an unknown code or character', (rel) => {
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

  it('changes the tool at M6 and at M16, with the T of the block or the last one before it', () => {
    expect(toolRows(own, ['T1 M6', 'N20 T2', 'N30 M06', 'T3 M16', 'M16 T4', 'T5M6', '(T6 M6)', 'M60', 'M160', 'M39 T7'])).toEqual([
      [1, '1'],
      [3, '2'],
      [4, '3'],
      [5, '4'],
      [6, '5'],
    ]);
    expect(toolRows(own, read('nc/haas/h01-gear-cover.nc').split('\n')).map(([, tool]) => tool)).toEqual(['1', '2', '3', '4']);
    expect(toolRows(fanuc, ['T3 M16'])).toEqual([]);
  });

  it('allows one M code in a block', () => {
    expect(own.profile.syntax.maxMCodes).toBe(1);
  });

  it('lists the local call and the call of a pocket contour in the program map', () => {
    const called = (line: string): (string | undefined)[] => own.re.outline.filter((rule) => rule.kind === 'subprogram-call').map((rule) => rule.re.exec(line)?.groups?.text).filter((text) => text !== undefined);
    expect(called('N10 M97 P900 L2')).toEqual(['M97 P900 L2']);
    expect(called('N10 M98 P1234 L2')).toEqual(['M98 P1234 L2']);
    expect(called('G65 P9010 X1.')).toEqual(['G65 P9010']);
    expect(called('G150 X0. Y10. Z-8. P2100 Q4. D1')).toEqual(['G150']);
    expect(called('G97 P900')).toEqual([]);
  });
});

describe('block numbers', () => {
  it('follows the P of M97, with the part behind M30, and the P of M96', () => {
    expect(renumbered(['O1000', 'N1 M96 P7 Q8', 'N2 M97 P20 L2', 'N3 GOTO 7', 'N7 M30', 'N20 G1 X5. F100.', 'N25 M99'])).toEqual([
      'O1000',
      'N10 M96 P40 Q8',
      'N20 M97 P50 L2',
      'N30 GOTO 40',
      'N40 M30',
      'N50 G1 X5. F100.',
      'N60 M99',
    ]);
  });

  it('leaves the P of a call by program number, of a dwell and of a cycle as written', () => {
    const kept = ['M98 P20', 'G65 P20', 'G4 P20', 'G82 X1. Y1. Z-5. R2. P20 F100.', 'G70 I20. J0. L20', 'G154 P20', 'G187 P2'];
    const out = renumbered(['O1000', ...kept.map((line, i) => `N${i + 1} ${line}`), 'N20 M30']);
    expect(out.slice(1, -1).map((line) => line.replace(/^N\d+ /, ''))).toEqual(kept);
  });

  it('names the calls a Haas has: M98, M97 inside the program, G65 and G150', () => {
    const calls = own.profile.numbering.calls ?? [];
    expect(calls.map((rule) => [rule.address, rule.localAddress])).toEqual([['P', undefined], ['O', 'P'], ['P', undefined], ['P', undefined]]);
    const fires = (line: string): number[] => (own.re.calls ?? []).flatMap((rule, i) => (rule.trigger.test(line) ? [i] : []));
    expect(['M98 P1', 'M97 P1', 'G65 P1', 'G150 P1 Q1.', 'M96 P1', 'G150.1 P0', 'G97 S100'].map(fires)).toEqual([[0], [1], [2], [3], [], [], []]);
  });
});

describe('numbers without a point', () => {
  const decl = own.profile.machineParams?.numberInput;
  const preset = (id: string) => {
    const found = decl?.presets.find((p) => p.id === id);
    if (!found) throw new Error(`no preset ${id}`);
    return found.value;
  };
  it('offers setting 162 off and on, and setting 77 for the feed', () => {
    expect(decl?.presets.map((p) => p.id)).toEqual(['setting-162-off', 'setting-162-on']);
    expect(decl?.default).toBe('setting-162-off');
    expect(decl?.pointlessFeeds?.choices.map((choice) => choice.value)).toEqual(['setting-77-off', 'setting-77-on']);
    expect(own.profile.machineParams?.variants).toEqual([]);
  });
  it('reads lengths, feeds and dwell as the settings say', () => {
    expect(classReadingOf('length', preset('setting-162-off'), 'mm')).toEqual({ mode: 'increment', unit: '0.001' });
    expect(classReadingOf('length', preset('setting-162-off'), 'inch')).toEqual({ mode: 'increment', unit: '0.0001' });
    expect(classReadingOf('length', preset('setting-162-on'), 'mm')?.mode).toBe('calculator');
    for (const id of ['setting-162-off', 'setting-162-on']) {
      for (const units of ['mm', 'inch'] as const) expect(classReadingOf('feedPerMin', preset(id), units), id).toEqual({ mode: 'increment', unit: '0.0001' });
      expect(classReadingOf('dwell', preset(id), 'mm'), id).toEqual({ mode: 'increment', unit: '0.001' });
    }
  });
});

describe('compare', () => {
  it('keeps the comments that are data: a text to cut and a question to the operator', () => {
    const keeps = (line: string): boolean => (own.profile.compare?.keepComments ?? []).some((source) => new RegExp(source).test(line));
    for (const line of ['G47 P0 X1. Y1. J4. (PART 25)', 'M109 P501 (LAST PART?)', 'M95 (01:30)', 'O1000 (PLATE)', '#3000=1 (TOOL WORN)']) expect(keeps(line), line).toBe(true);
    for (const line of ['T1 M6 (D10 END MILL)', 'G0 X1. (CLEAR)', 'M9 (OFF)']) expect(keeps(line), line).toBe(false);
  });
});
