// Data entry blocks (Fanuc `G10 L52` … `G11`): which lines carry data in the block-number
// address, and what a missing end code does. The transforms that act on the answer have their
// golden cases (`tests/fixtures/transforms/**/data-entry*`).

import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { compileProfile } from '$lib/core/profiles/compile';
import type { CompiledProfile } from '$lib/core/profiles/types';
import { cpOf } from '../../../../tests/unit/helpers/profiles';
import { dataEntryAfter, dataEntryOf, dataEntryStep, dataEntryStepOf } from './dataEntry';
import { tokenizeLine } from './tokenizer';

const FANUC = cpOf('fanuc-gcode');
const LATHE = cpOf('fanuc-lathe');

/** The lines that stand inside a data entry (1-based), from a walk over all of `lines`. */
function insideOf(lines: readonly string[], cp = FANUC): number[] {
  const rule = dataEntryOf(cp);
  if (rule === null) return [];
  let on = false;
  const found: number[] = [];
  lines.forEach((line, i) => {
    const step = dataEntryStep(on, line, tokenizeLine(line, cp).tokens, cp, rule);
    // The text-only form and the look upwards give the same answers.
    expect(dataEntryStepOf(on, line, cp, rule), line).toEqual(step);
    on = step.after;
    expect(dataEntryAfter((n) => lines[n - 1] ?? '', i + 1, cp), `behind line ${i + 1}`).toBe(on);
    if (step.inside) found.push(i + 1);
  });
  return found;
}

/** One case of the list both twins of the rule are held to (the crate reads it in `data_entry.rs`). */
interface SharedCase {
  name: string;
  profiles: string[];
  /** Replaces the profile's `program.start`. */
  programStart?: string[];
  lines: ['out' | 'data' | 'end', string][];
}

function patched(id: string, start: string[] | undefined): CompiledProfile {
  const cp = cpOf(id);
  if (start === undefined) return cp;
  return compileProfile({ ...cp.profile, program: { ...cp.profile.program, start } });
}

describe('the cases both twins share', () => {
  const shared = JSON.parse(readFileSync(resolve(process.cwd(), 'tests/fixtures/data-entry/cases.json'), 'utf8')) as { cases: SharedCase[] };

  it.each(shared.cases.flatMap((c) => c.profiles.map((id) => ({ ...c, id }))))('$name ($id)', ({ id, programStart, lines }) => {
    const text = lines.map((row) => row[1]);
    const cp = patched(id, programStart);
    const rule = dataEntryOf(cp);
    let on = false;
    const places = text.map((line) => {
      // A profile without a data entry has every line outside.
      if (rule === null) return 'out';
      const step = dataEntryStep(on, line, tokenizeLine(line, cp).tokens, cp, rule);
      on = step.after;
      return !step.inside ? 'out' : step.after ? 'data' : 'end';
    });
    expect(places).toEqual(lines.map((row) => row[0]));
    // The text-only form and the look upwards agree with the walk.
    insideOf(text, cp);
  });
});

describe('data entry blocks', () => {
  it('begin behind the G10 and include the G11', () => {
    expect(insideOf(['N10 G10 L52', 'N3404 R1', 'N1420 P1 R20000', 'N40 G11', 'N50 G0 X0'])).toEqual([2, 3, 4]);
    expect(insideOf(['G10 L50', 'N11420 R1', 'G11', 'N1 M30'], LATHE)).toEqual([2, 3]);
  });

  it('open with every value the profile lists, however the numbers are written', () => {
    for (const value of [3, 25, 30, 50, 51, 52, 53, 75, 76, 77]) expect(insideOf([`G10 L${value} P1`, 'N1 R1'])).toEqual([2]);
    for (const line of ['G10L52', 'G010 L052', 'G10 L52.', '/G10 L52', 'N5 G10 L52 (PARAMETERS)']) expect(insideOf([line, 'N1 R1']), line).toEqual([2]);
  });

  it('do not open with a one-shot G10, another code, a variable or a comment', () => {
    for (const line of ['G10 L2 P1 X0', 'G10 L10 P1 R5.', 'G10 P1 X0', 'G10', 'L52', 'G10.6 L52', 'G100 L52', 'G10 L520', 'G10 L#1', 'G10 L[50+2]', '(G10 L52)', 'G10 (L52)']) {
      expect(insideOf([line, 'N1 G0 X0']), line).toEqual([]);
    }
  });

  it('do not end with a G11 in a comment', () => {
    expect(insideOf(['G10 L52', 'N1 R1 (G11)', 'N2 R1', 'G11', 'N3 G0'])).toEqual([2, 3, 4]);
  });

  it('end at the next program when the G11 is missing, else run to the end', () => {
    expect(insideOf(['G10 L52', 'N1 R1', 'O2000', 'N10 G0 X0'])).toEqual([2]);
    expect(insideOf(['G10 L52', 'N1 R1', '%', 'N10 G0 X0'])).toEqual([2]);
    expect(insideOf(['G10 L52', 'N1 R1', 'G0 X0', 'M30'])).toEqual([2, 3, 4]);
  });

  it('start again behind a second G10, which is data itself while the first is open', () => {
    expect(insideOf(['G10 L52', 'N1 R1', 'G11', 'G10 L50', 'N2 R1', 'G11'])).toEqual([2, 3, 5, 6]);
    expect(insideOf(['G10 L52', 'G10 L50', 'N2 R1', 'G11', 'N3 G0'])).toEqual([2, 3, 4]);
  });

  it('exist only where the profile declares them', () => {
    expect(dataEntryOf(LATHE)).not.toBeNull();
    for (const id of ['brother', 'okuma-osp', 'sinumerik', 'sinumerik-mill', 'heidenhain-klartext']) {
      expect(dataEntryOf(cpOf(id)), id).toBeNull();
      expect(dataEntryAfter(() => 'G10 L52', 1, cpOf(id)), id).toBe(false);
    }
  });

  it('are found however far up they begin, and a known line above spares the way', () => {
    const LAST = 20_000;
    let read = 0;
    const lines = new Map<number, string>([[1, 'G10 L52']]);
    const text = (n: number): string => {
      read++;
      return lines.get(n) ?? `N${n} R1`;
    };
    expect(dataEntryAfter(text, LAST, FANUC)).toBe(true);
    // Known as open behind line 19,000: nothing above that line is read.
    read = 0;
    const asked: number[] = [];
    const known = (line: number) => (asked.push(line), { line: 19_000, open: true });
    expect(dataEntryAfter(text, LAST, FANUC, known)).toBe(true);
    expect(asked).toEqual([LAST]);
    expect(read).toBeLessThanOrEqual(2 * 1000);
    // The lines below the known one still count: an end, a program start, another entry.
    for (const [line, want] of [['G11', false], ['O2', false], ['G10 L50', true], ['G0 X1.', true]] as const) {
      lines.set(19_500, line);
      expect(dataEntryAfter(text, LAST, FANUC, known), line).toBe(want);
      expect(dataEntryAfter(text, LAST, FANUC), line).toBe(want);
    }
    lines.set(19_500, 'G10 L50');
    expect(dataEntryAfter(text, LAST, FANUC, () => ({ line: 19_000, open: false }))).toBe(true);
    lines.delete(19_500);
    expect(dataEntryAfter(text, LAST, FANUC, () => ({ line: 19_000, open: false }))).toBe(false);
    // Nobody knows: the whole way.
    expect(dataEntryAfter(text, LAST, FANUC, () => null)).toBe(true);
  });
});
