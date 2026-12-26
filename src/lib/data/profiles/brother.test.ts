// The Brother milling profile (step D7.3 of docs/planning/more-dialects.md), written ahead of its
// registration: this test resolves it with a registry of its own. Facts:
// docs/planning/syntax/syntax-brother.md.
//
// What is held here decides what a machinist sees first:
//
//   1. **Brother or Fanuc?** Only a block that a Fanuc control does not write picks Brother, and
//      `G100` alone is not one: a Haas switches its mirror off with it, an Okuma ends a macro.
//      Every other program scores the same on both and the tie goes to Fanuc.
//   2. **When does the tool change?** At `G100` as at `M6`, with the T of the block or the last one.
//   3. **What does H after M98 name?** A block of the same program, unless a P names another one.
//   4. **What is X50 without a point?** 50 mm at the factory setting, and `G4 P500` is 500 seconds.

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import profileSchema from '../../../../schemas/profile.schema.json';
import machinesSchema from '../../../../schemas/machines.schema.json';
import brotherJson from '$lib/data/profiles/brother.json';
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

const ID = 'brother';
const FANUC = 'fanuc-gcode';
/** The distance the detection gate asks for between the winner and the runner-up. */
const MIN_MARGIN = 3;
/** What a marker is worth: above every line of the parent (5 at most), below a certain rule (20). */
const MARKER = 8;

const codeProblems: string[] = [];
const DB = resolveCodeDbs(BUILTIN_CODE_DB_JSON, (dialect, p) => codeProblems.push(`${dialect} ${p.path}: ${p.message}`)).brother;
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
const UNITS = [' ', 'A', '(A)', '(', 'G100 ', 'G100 T1 ', 'G100 X1 ', 'G77 R1 ', 'G177 R1 Q1 ', 'G168 X1 ', 'G210 L31 ', 'M98 ', 'M98 H1 ', 'H1 '];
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
  ['%', 'O1200 (PLATE)', 'N10 G17 G40 G49 G80 G90 G94', 'N20 T1 M6', 'N30 G54 G0 X0. Y0. S2000 M3', 'N40 G43 H1 Z50.', ...lines, 'N90 G0 Z50. M9', 'N95 M30', '%'].join('\n');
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

const TEMPLATES = join(process.cwd(), 'tests/fixtures/templates');
/** The rendered text of every template fixture of the other dialects: more programs in their own words. */
const templateTexts = (): [string, string][] =>
  readdirSync(TEMPLATES, { withFileTypes: true })
    .filter((dir) => dir.isDirectory() && dir.name !== ID)
    .flatMap((dir) =>
      readdirSync(join(TEMPLATES, dir.name))
        .filter((name) => name.endsWith('.json'))
        .map((name): [string, string] => {
          const { expected } = JSON.parse(readFileSync(join(TEMPLATES, dir.name, name), 'utf8')) as { expected?: unknown };
          return [`${dir.name}/${name}`, Array.isArray(expected) ? expected.join('\n') : String(expected ?? '')];
        }),
    );

describe('the profile file', () => {
  it('resolves over the Fanuc profile, validates and fits the schema', () => {
    expect(RESOLVED.problems).toEqual([]);
    expect(codeProblems).toEqual([]);
    const raw = RESOLVED.resolved.find((entry) => (entry.profile as { id?: string }).id === ID)?.profile;
    const checked = validateProfile(raw, { modalGroups: modalGroupsOf(BUILTIN_CODE_DB_JSON, ID) });
    expect(checked.ok ? [] : checked.errors).toEqual([]);
    const ajv = testValidator();
    ajv.addSchema(machinesSchema);
    const schema = ajv.compile(profileSchema);
    expect(schema(brotherJson) ? [] : schema.errors).toEqual([]);
    expect([own.profile.extends, own.profile.codes, own.profile.machineType, own.profile.grammar]).toEqual([FANUC, ID, 'mill', fanuc.profile.grammar]);
  });

  it('says that calls behind the end only list programs, which the parent does not', () => {
    // C p. 253, note 2: every program a variable can call stands behind M30 as a call.
    expect(own.profile.program).toEqual({ ...fanuc.profile.program, callsAfterEnd: true });
    expect(fanuc.profile.program.callsAfterEnd).toBeUndefined();
  });

  it('keeps each marker at a small weight and every other rule of the parent', () => {
    expect([own.profile.detect.priority, fanuc.profile.detect.priority]).toEqual([-1, 1]);
    expect(own.profile.detect.extensions).toEqual(fanuc.profile.detect.extensions);
    const content = own.profile.detect.content;
    const markers = content.filter((rule) => rule.weight === MARKER);
    expect(markers).toHaveLength(7);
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
    ['G100 T1 L2 X-8. Y-8. Z30. G43 H1 S6400 M3'],
    ['N30 G100 T12'],
    ['T3 G100'],
    ['G100 X10. Y5. T103'],
    ['G100 T901 G43 H901 Z50.'],
    ['G100 X12. Y10. Z30. G43 H4'],
    ['N10 G43 H4 Z30. G100'],
    ['G100 G144 H7 Z30.'],
    ['N1 G100 G00 X12. Y10. M3 S4200'],
    ['G100 G0 X-3.5 Y0 S900 M04'],
    ['S4200 M3 G100 G0 X12. Y10.'],
    ['G98 G77 X12. Y10. Z-13. R5. I1. S900'],
    ['G77 Z-13. R5. J20 S900'],
    ['G78 X1. Y1. Z-9. R4. I0.8 S700 L1400'],
    ['G277 X1. Y1. Z-30. R4. Q6. I1.25 S600'],
    ['S600 R4. Z-30. J18. Q6. G278'],
    ['G177 X1. Y1. Z-20. R3. Q5. I1. S800 E300. F900.'],
    ['G178 Z-20. R3. Q5. J18. S800 E300. F900.'],
    ['G168 X40. Y20. Q1'],
    ['G210 L31 P3 I80 J90'],
  ])('%s', (line) => {
    // A full change block carries two markers; only the strongest rule of a line counts.
    expect(markerOf(line), 'a marker').toBeGreaterThanOrEqual(1);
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
    ['G100 X0.', 'a mirror switched off'],
    ['G100 X0 Y0', 'a mirror switched off'],
    ['G100', 'the end of a macro, or the B axis of a lathe'],
    ['G100 S900 M3', 'a spindle macro of a lathe builder'],
    ['G100 A50. S900 M3', 'a spindle macro of a lathe builder'],
    ['G100 X12. Y10.', 'the start of a contour in a dialog cycle'],
    ['G100 X12. Y10. S900 M3', 'the same words without a move code: not sure enough'],
    ['G100 T0101', 'a lathe turret position'],
    ['G100 T#501', 'a macro with a variable'],
    ['G1000 T1', 'no such number'],
    ['G100.1 T1', 'another number'],
    ['G77 X40. Z-20. F1.5', 'a lathe thread'],
    ['G77 X40. Z-20. R-1. F0.2 S900', 'a lathe taper'],
    ['G77 X12. Y10. Z-13. R5. Q2. F200.', 'back boring of another control'],
    ['G77 I10. J5. K3. R2. F100. P1 L4', 'a grinding cycle'],
    ['G78 P10 Q50', 'a thread cycle of a lathe'],
    ['G84 X12. Y10. Z-13. R5. F625.', 'the tapping cycle both have'],
    ['G177', 'a switch of another control'],
    ['G168', 'a switch of another control'],
    ['G168 Q1', 'no words that prove it'],
    ['G210', 'a macro number'],
    ['G210 P3 X1.', 'a macro number'],
    ['G183 X1. Y1. Z-9. R2. Q3. F100.', 'a cycle of other controls'],
    ['G173 X1. Y1. Z-9. R2. Q3. F100.', 'a macro number'],
    ['G102 X10. Z-5. R5. F100.', 'a contour of another control'],
    ['G202 Y10. Z-5. R5.', 'a macro number'],
    ['G13 I10. D1 F500.', 'a full circle other controls cut the same way'],
    ['G39 X1. Y1. I10. J5. P3 Q4 K0', 'a corner arc has the number too'],
    ['G81 X1. Y1. Z-9. R2. F100. W1. E50.', 'close to a macro call'],
    ['M98 H5000', 'another control calls its own blocks the same way'],
    ['M260', 'a builder code'],
    ['G54.2 P1', 'a dynamic offset of other controls'],
    ['M6 T1', 'the tool change both have'],
    ['T1 T2 M6', 'a second tool in the block'],
    ['(POST: BROTHER S500X1)', 'a comment'],
    ['(G100 T1)', 'a comment'],
  ])('%s (%s) is no reason for it', (line) => {
    expect(markerOf(line)).toBe(0);
    expect(score(own, line)).toBe(score(fanuc, line));
    // With this profile in the list the file opens as it did without it.
    const text = program(line);
    expect(score(own, text)).toBe(score(fanuc, text));
    for (const fallback of [FANUC, ID]) expect(pick(text, '/work/prog.nc', fallback)).toBe(detectProfile(WITHOUT, '/work/prog.nc', text, FANUC));
  });

  it('is not picked by the form that spreads the change over two blocks without a sure word', () => {
    // `T1`, then `G100 X.. Y..`, then `G43 H1`: no rule sees two blocks, and none of the three is enough.
    const lines = ['T1', 'G100 X12. Y10.', 'G43 H1 Z30. S900 M3'];
    for (const line of lines) expect(markerOf(line), line).toBe(0);
    expect(pick(program(...lines))).toBe(FANUC);
  });

  it('picks its own programs, by content alone too, and leaves one without a marker to Fanuc', () => {
    for (const path of ['/work/a.nc', '/work/a.eia', '/work/a', null]) {
      for (const fallback of [FANUC, ID]) {
        expect(pick(read('nc/brother/b01-hinge-plate.nc'), path, fallback), String(path)).toBe(ID);
        expect(pick(read('nc/brother/b02-no-marker.nc'), path, fallback), String(path)).toBe(FANUC);
      }
      expect(score(own, read('nc/brother/b01-hinge-plate.nc'), path) - score(fanuc, read('nc/brother/b01-hinge-plate.nc'), path)).toBeGreaterThanOrEqual(MIN_MARGIN);
      expect(score(own, read('nc/brother/b02-no-marker.nc'), path)).toBe(score(fanuc, read('nc/brother/b02-no-marker.nc'), path));
    }
    for (const rel of ['nc/brother/b01-hinge-plate.nc', 'nc/brother/b02-no-marker.nc']) expect(detectResult(PROFILES, `/work/${rel}`, read(rel), FANUC).uncertain, rel).toBe(false);
  });

  it('scores every other program of the repository exactly as the Fanuc profile does', () => {
    // The programs of the other children of Fanuc carry markers of their own; none may hit one of these.
    const others = listFixtures('nc').filter((rel) => !rel.startsWith('nc/brother/') && openFixture(rel).refused === null);
    expect(others.filter((rel) => rel.startsWith('nc/owner-public/fanuc-gcode/'))).toHaveLength(3);
    expect(others.filter((rel) => /^nc\/(?:haas|mazak|okuma-osp-mill)\//.test(rel)).length).toBeGreaterThanOrEqual(5);
    for (const rel of others) {
      const text = read(rel);
      const path = `/work/${rel}`;
      expect(score(own, text, path), rel).toBe(score(fanuc, text, path));
      expect(text.split('\n').filter((line) => markerOf(line) > 0), rel).toEqual([]);
      expect(pick(text, path, FANUC), rel).toBe(detectProfile(WITHOUT, path, text, FANUC));
    }
  });

  it('finds no marker in the templates of any other dialect', () => {
    const texts = templateTexts();
    expect(new Set(texts.map(([name]) => name.split('/')[0])).size).toBeGreaterThanOrEqual(9);
    expect(texts.filter(([, text]) => text !== '').length).toBeGreaterThan(100);
    for (const [name, text] of texts) expect(text.split('\n').filter((line) => markerOf(line) > 0), name).toEqual([]);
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
  it.each(['nc/brother/b01-hinge-plate.nc', 'nc/brother/b02-no-marker.nc'])('tokenizes %s without an unknown code or character', (rel) => {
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

  it('changes the tool at G100 and at M6, with the T of the block or the last one before it', () => {
    expect(toolRows(own, ['G100 T2', 'T4 M6', 'T1', 'G100 G0 X1. Y1. M3 S900', 'G43 H1 Z30. T5', 'N20 M06', 'G100T7', '(G100 T6)', 'M60', 'G1000 T8', 'G100.1 T9', 'G10 T9', 'X1. T0 M6'])).toEqual([
      [1, '2'],
      [2, '4'],
      [4, '1'],
      [6, '5'],
      [7, '7'],
    ]);
    // The L of the block is the next tool, not this one (C p. 181): a change without T loads it.
    expect(toolRows(own, ['G100 T2 L3 X1. Y1.'])).toEqual([[1, '2']]);
    expect(toolRows(own, ['T1', 'G100 L2', 'G1 X1. F100.', 'G100 X0. Y0.', 'M6 T4 L#5', 'M6'])).toEqual([
      [2, '1'],
      [4, '2'],
      [5, '4'],
      [6, undefined],
    ]);
    // `L0` empties the spindle, and the L of a call or a cycle selects nothing.
    expect(toolRows(own, ['G100 T1 L0', 'G100', 'T3', 'M98 P1 L5', 'G81 X1. Z-1. R2. F1. L80.', 'G100'])).toEqual([
      [1, '1'],
      [6, '3'],
    ]);
    expect(toolRows(fanuc, ['G100 T2'])).toEqual([]);
    expect(toolRows(own, read('nc/brother/b01-hinge-plate.nc').split('\n')).map(([, tool]) => tool)).toEqual(['1', '2', '3', '4']);
    expect(toolRows(own, read('nc/brother/b02-no-marker.nc').split('\n')).map(([, tool]) => tool)).toEqual(['1', '2', '3']);
  });

  it('cannot tell the mirror end of another control from a change without T', () => {
    // On a Brother `G100 X0.` changes to the T given last, so it is a change here. A Haas program
    // opens as Haas or Fanuc, and neither reads G100 as one.
    expect(toolRows(own, ['T3', 'G100 X0.'])).toEqual([[2, '3']]);
    for (const id of [FANUC, 'haas']) expect(toolRows(compiled(id), ['T3', 'G100 X0.']), id).toEqual([]);
  });

  it('keeps the limits of the control and drops what it does not have', () => {
    const { syntax, addresses, machineParams, toolCall } = own.profile;
    expect([syntax.maxLineLength, syntax.maxMCodes, syntax.maxWordDigits]).toEqual([128, 3, fanuc.profile.syntax.maxWordDigits]);
    expect([syntax.blockSkip?.levels, fanuc.profile.syntax.blockSkip?.levels]).toEqual([false, true]);
    expect([syntax.tcpTableCoordinates, syntax.tcpTableSetting]).toEqual([false, '']);
    expect(addresses?.axes).toEqual(['X', 'Y', 'Z', 'A', 'B', 'C']);
    expect(addresses?.angular).toEqual(['A', 'B', 'C']);
    expect(machineParams?.variants).toEqual([]);
    expect([toolCall?.ignore, toolCall?.tool, toolCall?.toolFrom]).toEqual([fanuc.profile.toolCall?.ignore, fanuc.profile.toolCall?.tool, 'same-line-or-last']);
    expect(own.profile.files.extensions).toEqual(fanuc.profile.files.extensions);
  });

  it('reads E, U, V and W as plain words of a cycle', () => {
    const { tokens } = tokenizeLine('G81 X1. Y2. Z-9. R2. F400. W1. E100. V0.5 L80.', own);
    expect(tokens.flatMap((token) => (token.kind === 'word' ? [token.address] : []))).toEqual(['G', 'X', 'Y', 'Z', 'R', 'F', 'W', 'E', 'V', 'L']);
    expect(tokens.filter((token) => token.kind === 'unknown')).toEqual([]);
  });

  it('lists the calls of a Brother in the program map, their words in any order', () => {
    const called = (line: string): (string | undefined)[] => own.re.outline.filter((rule) => rule.kind === 'subprogram-call').map((rule) => rule.re.exec(line)?.groups?.text).filter((text) => text !== undefined);
    expect(called('N10 M98 H5000 L2')).toEqual(['M98 H5000 L2']);
    expect(called('N10 M98 L2 H5000 P1234')).toEqual(['M98 L2 H5000 P1234']);
    expect(called('M98P1234')).toEqual(['M98P1234']);
    expect(called('G65 P9010 L2 X1.')).toEqual(['G65 P9010 L2']);
    expect(called('G66 P9010')).toEqual(['G66 P9010']);
    expect(called('G66.1 P9010')).toEqual([]);
    expect(called('G98 H5000')).toEqual([]);
  });
});

describe('block numbers', () => {
  it('follows H after M98 to the part behind M30, wherever the word stands, and GOTO', () => {
    expect(renumbered(['O1000', 'N1 M98 H500', 'N2 M98 L3 H500', 'N3 GOTO 7', 'N7 M30', 'N500 G1 X5. F100.', 'N501 M99'])).toEqual([
      'O1000',
      'N10 M98 H50',
      'N20 M98 L3 H50',
      'N30 GOTO 40',
      'N40 M30',
      'N50 G1 X5. F100.',
      'N60 M99',
    ]);
  });

  it('leaves as written the H of another program, of a tool length and every P that names no block', () => {
    const kept = ['M98 P1234 H20', 'M98 H20 P1234', 'M98 P20', 'G65 P20', 'M96 P20', 'G4 P20', 'G43 H20', 'G100 T2 G43 H20', 'G54 P20', 'G10 L2 P20', 'G70 P20 Q20'];
    const out = renumbered(['O1000', ...kept.map((line, i) => `N${i + 1} ${line}`), 'N20 M30']);
    expect(out.slice(1, -1).map((line) => line.replace(/^N\d+ /, ''))).toEqual(kept);
  });

  it('keeps the numbers of the shipped fixture together', () => {
    const lines = read('nc/brother/b01-hinge-plate.nc').split('\n');
    const out = renumbered(lines);
    const target = out[lines.findIndex((line) => line.startsWith('N5000 '))].split(' ')[0].slice(1);
    expect(target).not.toBe('5000');
    expect(out.filter((line) => line.includes('M98 '))).toEqual(expect.arrayContaining([expect.stringMatching(new RegExp(` M98 H${target}$`))]));
    expect(out.filter((line) => line.includes('M98 ')).every((line) => line.endsWith(` M98 H${target}`))).toBe(true);
  });

  it('names the calls a Brother has: M98 with P and H, G65, G66 and M96', () => {
    const calls = own.profile.numbering.calls ?? [];
    expect(calls.map((rule) => [rule.address, rule.localAddress, rule.interrupt])).toEqual([['P', 'H', undefined], ['P', undefined, undefined], ['P', undefined, true]]);
    const fires = (line: string): number[] => (own.re.calls ?? []).flatMap((rule, i) => (rule.trigger.test(line) ? [i] : []));
    expect(['M98 P1', 'M98 H1', 'G65 P1', 'G66 P1', 'M96 P1', 'G66.1 P1', 'M198 P1', 'G72.1 P1', 'G98'].map(fires)).toEqual([[0], [0], [1], [1], [2], [], [], [], []]);
    expect(own.profile.numbering.max).toBe(99999);
  });
});

describe('numbers without a point', () => {
  const decl = own.profile.machineParams?.numberInput;
  const preset = (id: string) => {
    const found = decl?.presets.find((p) => p.id === id);
    if (!found) throw new Error(`no preset ${id}`);
    return found.value;
  };
  it('offers whole units, the smallest step and the finer one, and the feed on its own', () => {
    expect(decl?.presets.map((p) => p.id)).toEqual(['whole-units', 'smallest-step', 'fine-step']);
    expect(decl?.default).toBe('whole-units');
    expect(own.profile.syntax.decimalPointSignificant).toBe(false);
    expect(decl?.pointlessFeeds?.choices.map((choice) => choice.value)).toEqual(['as-number-input', 'whole-units', 'smallest-step', 'fine-step']);
    // The second parameter counts in every preset: a choice acts on a feed that is counted in steps.
    for (const { id, value } of decl?.presets ?? []) for (const feed of ['feedPerMin', 'feedPerRev'] as const) expect(value.classes?.[feed]?.mode, `${id} ${feed}`).toBe('increment');
  });
  it.each([
    // preset, length mm, inch, angle, dwell, feed/min mm, inch, feed/rev mm, inch
    ['whole-units', null, null, null, null, '1', '1', '1', '1'],
    ['smallest-step', '0.001', '0.0001', '0.001', '0.001', '0.01', '0.001', '0.0001', '0.00001'],
    ['fine-step', '0.0001', '0.00001', '0.0001', '0.001', '0.001', '0.0001', '0.00001', '0.000001'],
  ] as const)('%s', (id, mm, inch, deg, dwell, minMm, minInch, revMm, revInch) => {
    const step = (cls: 'length' | 'angle' | 'dwell' | 'feedPerMin' | 'feedPerRev', units: 'mm' | 'inch'): string | null => {
      const reading = classReadingOf(cls, preset(id), units);
      return reading?.mode === 'increment' ? reading.unit : null;
    };
    expect([step('length', 'mm'), step('length', 'inch'), step('angle', 'mm'), step('dwell', 'mm')]).toEqual([mm, inch, deg, dwell]);
    expect([step('feedPerMin', 'mm'), step('feedPerMin', 'inch'), step('feedPerRev', 'mm'), step('feedPerRev', 'inch')]).toEqual([minMm, minInch, revMm, revInch]);
  });
  it('gives each feed choice the steps of the preset with the same name', () => {
    for (const choice of decl?.pointlessFeeds?.choices.slice(1) ?? []) {
      const same = preset(choice.value).classes;
      for (const feed of ['feedPerMin', 'feedPerRev'] as const) expect({ mode: 'increment', ...choice.classes?.[feed] }, `${choice.value} ${feed}`).toEqual(same?.[feed]);
    }
  });
});

describe('compare', () => {
  it('keeps the comments the control reads', () => {
    const keeps = (line: string): boolean => (own.profile.compare?.keepComments ?? []).some((source) => new RegExp(source).test(line));
    for (const line of ['#3000=5 (TOOL WORN)', '#6000=6(CLAMP OPEN)', '#3006=(TURN PART)', 'O1000 (PLATE)']) expect(keeps(line), line).toBe(true);
    for (const line of ['G100 T1 (D10 END MILL)', 'G0 X1. (CLEAR)', '#600=1 (COUNT)', 'M9 (OFF)']) expect(keeps(line), line).toBe(false);
  });
});
