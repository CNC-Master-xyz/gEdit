// The Fagor CNC 8065/8070 milling profile (step D7.7 of docs/planning/more-dialects.md). Facts:
// docs/planning/syntax/syntax-fagor.md. Held here: what opens a program with it, what does not, that no
// other shipped program changes its dialect, and that the keys the language needed are set nowhere else.

import { describe, expect, it, vi } from 'vitest';
import { BUILTIN_PROFILE_JSON, BUILTIN_PROFILE_SOURCES } from './index';
import profileJson from './fagor-8065.json';
import heidenhainIsoJson from './heidenhain-iso.json';
import { SAMPLE_TEMPLATES } from '$lib/data/samples';
import { compileProfile } from '$lib/core/profiles/compile';
import { detectResult, detectScores, detectVariants, MAX_SNIFF_LINES } from '$lib/core/profiles/detect';
import { OutlineIndex } from '$lib/core/profiles/outline';
import { requiredChars } from '$lib/core/profiles/required';
import { resolveProfiles } from '$lib/core/profiles/resolve';
import { validateProfile } from '$lib/core/profiles/validate';
import type { CompiledProfile, Profile } from '$lib/core/profiles/types';
import machinesSchema from '../../../../schemas/machines.schema.json';
import profileSchema from '../../../../schemas/profile.schema.json';
import { listFixtures, openFixture } from '../../../../tests/unit/helpers/fixtures';
import { testValidator } from '../../../../tests/unit/helpers/jsonSchema';

const ID = 'fagor-8065';
const FANUC = 'fanuc-gcode';
const PROFILES: CompiledProfile[] = resolveProfiles(BUILTIN_PROFILE_SOURCES).resolved.map(({ profile }) => {
  const checked = validateProfile(profile);
  if (!checked.ok) throw new Error(checked.errors.join('; '));
  return compileProfile(checked.profile);
});
const own = PROFILES.find((cp) => cp.profile.id === ID)!;
const OTHERS = PROFILES.filter((cp) => cp !== own);
const score = (cp: CompiledProfile, path: string | null, text: string): number => detectScores([cp], path, text)[0];
const pick = (text: string, path: string | null = null, list = PROFILES): string => detectResult(list, path, text, FANUC).id;

describe('the cost of its marks', () => {
  it('each is asked only of a line that holds its characters', () => {
    for (const { re } of own.re.detectContent) expect(requiredChars(re), re.source).not.toEqual([]);
  });

  it('a variant rule sees no code in a comment over several lines, wherever the comment starts', () => {
    const variants = [{ id: 'form', label: 'Form', default: 'a', choices: [{ value: 'a', label: 'A' }, { value: 'b', label: 'B', detect: [{ pattern: 'G92', weight: 3 }] }] }];
    const cp = compileProfile({ ...own.profile, machineParams: { variants } } as unknown as Profile);
    const formOf = (...lines: string[]): string => detectVariants(cp, lines.join('\n'))['form'].value;
    // The first and the last line of the comment hold no `9` and no `2`.
    expect(formOf('#COMMENT BEGIN', 'G92 X0', '#COMMENT END', 'G1 X5')).toBe('a');
    expect(formOf('#COMMENT BEGIN', 'G1 X5', '#COMMENT END', 'G92 X0')).toBe('b');
  });
});

describe('the profile file', () => {
  it('stands alone, validates and fits the schema', () => {
    const { resolved, problems } = resolveProfiles(BUILTIN_PROFILE_SOURCES);
    expect(problems).toEqual([]);
    expect(resolved.filter((entry) => entry.profile.id === ID)).toHaveLength(1);
    const ajv = testValidator();
    ajv.addSchema(machinesSchema);
    const schema = ajv.compile(profileSchema);
    expect(schema(profileJson) ? [] : schema.errors).toEqual([]);
    expect([own.profile.name, own.profile.shortName, own.profile.codes, own.profile.machineType, own.profile.grammar, own.profile.extends]).toEqual([
      'Fagor CNC 8065/8070, milling', 'Fagor', ID, 'mill', 'fagor', undefined,
    ]);
  });

  it('is the only one that sets the keys the language needed', () => {
    const KEYS = ['blockComment', 'statements', 'codeSuffix', 'speedsUnread', 'macros', 'keepNameCase', 'stringEscape'] as const;
    for (const raw of BUILTIN_PROFILE_JSON as Profile[]) {
      const syntax = (raw.syntax ?? {}) as Partial<Profile['syntax']>;
      const set = [
        ...KEYS.filter((key) => syntax[key] !== undefined),
        ...(syntax.blockNumber?.targetMark !== undefined ? ['targetMark'] : []),
        ...(raw.numbering?.refuse !== undefined ? ['refuse'] : []),
        ...((raw.numbering?.references ?? []).some((rule) => rule.inBrackets !== undefined) ? ['inBrackets'] : []),
      ];
      expect(set, raw.id).toEqual(raw.id === ID ? [...KEYS, 'targetMark', 'refuse', 'inBrackets'] : []);
    }
  });

  it('says that neither positions nor speeds are read', () => {
    expect([own.profile.syntax.positionsUnread, own.profile.syntax.speedsUnread]).toEqual([true, true]);
  });
});

/** Lines that only this language writes (syntax note §8). */
const MARKS = [
  'N10 $IF P1==5 $GOTO N50', '$FOR P1=1,8,1', 'N10 $ENDSWITCH', '#MSG ["DONE"]', 'N20 #RPT [N10,N15]', '#CS ON [1]', 'N5 #RTCP ON', '#RET',
  'N100 #MCALL SLOT A1', '%L SLOT', 'V.P.LEN=5', 'N10 P1=V.A.ORGT[1].X', 'G159=2', 'N10 G263=20', 'N30 M3.S1', 'M19.S', 'M41.S2',
];
/** Lines of other languages that hold a part of such a word, and lines every ISO language writes. */
const NOT_MARKS = [
  '#101=5', '#1=#2+1', 'IF [#1 EQ 5] GOTO 10', '#MSG=5', '$P_UIFR[1]=CTRANS(X,10)', 'IF $AA_IW[X]>5 GOTOF END', '$1=2', '$PART.MIN%', '%_N_PART_MPF',
  '%PLATE G71 *', '%1234', '%', 'M3 S500', 'M3=3', 'S1=500', 'G54', 'X10 Y20', '(#MSG)', '; $IF', 'MSG("$IF #MSG")', 'V1=5', 'MCALL CYCLE81(1,2)', '#<_name>=5', '#3000=1(STOP)', 'SETAL(61000)',
  'N10 G43 H1 Z50.', 'WHILE [#1 LT 5] DO1', 'CALL LBL 1', 'TOOL CALL 5 Z S500',
];

const plain = openFixture('nc/fagor-8065/f01-plate.nc');
const PLAIN = plain.refused === null ? plain.text : '';

describe('what opens a program with it', () => {
  const strong = (line: string): number => own.re.detectContent.filter((rule) => rule.re.test(line)).length;

  it('takes each mark, and nothing else', () => {
    for (const line of MARKS) expect(strong(line), line).toBeGreaterThan(0);
    for (const line of NOT_MARKS) expect(strong(line), line).toBe(0);
  });

  it('opens a short program with one mark, under any extension', () => {
    for (const line of MARKS) {
      const text = `%PART1\nN1 G90 G71 G17\nN2 T1 D1 M6\nN3 G0 X0 Y0\n${line}\nN90 M30\n`;
      for (const path of [null, '/work/a.nc', '/work/a.txt', '/work/a.xyz']) expect(pick(text, path), `${line} ${path}`).toBe(ID);
    }
  });

  it('claims no plain program: it opens where it opens without the profile', () => {
    for (const text of ['%PART1\nN10 G90 G71 G17 G54\nN20 T1 D1 M6\nN30 S2000 M3\nN40 G0 X0 Y0\nN50 G1 Z-5 F300\nN60 M30\n', PLAIN]) {
      expect(text.length).toBeGreaterThan(50);
      expect(score(own, null, text)).toBe(0);
      for (const path of [null, '/work/a.nc', '/work/a.pit']) expect(pick(text, path)).toBe(pick(text, path, OTHERS));
    }
    expect(own.profile.detect.extensions).toEqual({});
  });

  it('never outweighs the first line of a DIN/ISO program, however many marks follow', () => {
    const header = Math.max(...heidenhainIsoJson.detect.content.map((rule) => rule.weight));
    const best = Math.max(...own.re.detectContent.map((rule) => rule.weight));
    expect(best * MAX_SNIFF_LINES).toBeLessThan(header);
  });

  it('gives a program back that a header of another control starts', () => {
    for (const first of ['O1234', '%_N_PART_MPF', '$PART.MIN%', '0 BEGIN PGM PART MM', '#101=5']) expect(score(own, null, `${first}\nN10 $IF P1==5 $GOTO N50\n`), first).toBeLessThanOrEqual(0);
  });
});

describe('no other program changes its dialect', () => {
  it('every shipped fixture opens as it does without the profile', () => {
    let seen = 0;
    for (const rel of listFixtures('nc').filter((name) => !name.startsWith('nc/fagor-8065/'))) {
      const opened = openFixture(rel);
      if (opened.refused !== null) continue;
      for (const path of [`/work/${rel}`, null]) {
        expect(detectResult(PROFILES, path, opened.text, FANUC), rel).toEqual(detectResult(OTHERS, path, opened.text, FANUC));
      }
      expect(Math.max(0, score(own, null, opened.text)), rel).toBe(0);
      seen++;
    }
    expect(seen).toBeGreaterThan(90);
  });

  it('every sample of the profile form too', () => {
    const others = Object.entries(SAMPLE_TEMPLATES).filter(([name]) => !name.startsWith('fagor-'));
    expect(others.length).toBeGreaterThanOrEqual(10);
    for (const [name, text] of others) expect(detectResult(PROFILES, null, text, FANUC), name).toEqual(detectResult(OTHERS, null, text, FANUC));
  });
});

describe('the program map', () => {
  const map = (lines: string[]): string[] => {
    const index = new OutlineIndex(own);
    index.reset(lines);
    return index.items().flatMap((item) => [item, ...(item.children ?? [])]).map((item) => `${item.line} ${item.kind} ${item.text}`);
  };

  it('names tools, subroutines, calls and labels, and reads no code in names, texts and comments', () => {
    expect(
      map([
        '%L T5_M6', 'G1 X1', '#RET', '%MAIN', 'T1 D1', 'M6', 'LL T5_M6', '#PCALL C:\\T5\\M6.NC A1', '#MSG ["T9 M6 M30"]', '#COMMENT BEGIN', 'T8 M6', 'M30', '#COMMENT END',
        'G180 T7 M6', 'G160 X10 I5 T4 M30', '[M30A] X1', 'M30',
      ]),
    ).toEqual(['1 program %L T5_M6', '3 end #RET', '4 program %MAIN', '6 tool T1', '7 subprogram-call LL T5_M6', '8 subprogram-call #PCALL C:\\T5\\M6.NC', '9 comment T9 M6 M30', '16 label [M30A]', '17 end M30']);
  });

  it('takes no word of a cycle or a call for an end, a stop or a tool', () => {
    expect(map(['%A', 'T1 M6', 'N5 G87 Z2 I-20 J50 K30 M2 Q5', 'G87 Z2 I-20 J50 K30 M0', 'T2', '#PROBE 3 X10 B5 F100 T1 D1', '#PCALL SLOT T[P1]', 'M6', 'M1', 'T3 M6 #PCALL SLOT T4 M30', 'M30 G180 A1']))
      .toEqual(['1 program %A', '2 tool T1', '7 subprogram-call #PCALL SLOT', '8 tool T2', '9 stop M1', '10 tool T3', '11 end M30']);
  });

  it('gives the same map when a comment over several lines is opened and closed by an edit', () => {
    const lines = ['%A', 'T1 M6', 'X1', 'T2 M6', 'X2', 'T3 M6'];
    const index = new OutlineIndex(own);
    index.reset(lines);
    const fresh = (now: string[]) => {
      const other = new OutlineIndex(own);
      other.reset(now);
      return other.items();
    };
    for (const [from, to, by] of [[3, 3, ['#COMMENT BEGIN']], [5, 5, ['#COMMENT END', 'X9']], [3, 3, ['X1']], [1, 2, []], [2, 1, ['#COMMENT BEGIN']], [4, 3, ['T7 M6']], [2, 2, []], [2, 2, ['T8 M6', 'X3']], [4, 5, ['X4']]] as [number, number, string[]][]) {
      lines.splice(from - 1, to - from + 1, ...by);
      index.applyChange(from, to, by);
      expect(index.items(), lines.join(' | ')).toEqual(fresh(lines));
    }
  });

  it('reads one line, and copies none below it, when a line without such a comment is typed', () => {
    const index = new OutlineIndex(own);
    const lines = Array.from({ length: 60_000 }, (_, i) => `N${i} G1 X${i % 90}`);
    index.reset(lines);
    const held = (index as unknown as { marks: unknown[] }).marks;
    const pushed = vi.spyOn(held, 'push');
    index.applyChange(2, 2, ['T1 M6']);
    index.applyChange(3, 2, ['G1 X5']);
    expect(pushed).not.toHaveBeenCalled();
    expect(index.toolLines()).toEqual([2]);
    pushed.mockRestore();
  });
});
