// The program map on the Okuma machining centre, for two cases a review reported: a tool
// number that is a variable, and two `T` words in one tool-change block (the control executes
// the rightmost one, OSP-P200M programming manual, chapter 5).

import { describe, expect, it } from 'vitest';
import { compileProfile } from '$lib/core/profiles/compile';
import { OutlineIndex } from '$lib/core/profiles/outline';
import { validateProfile } from '$lib/core/profiles/validate';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';

const raw = BUILTIN_PROFILE_JSON.find((profile) => (profile as { id: string }).id === 'okuma-osp-mill');
const checked = validateProfile(raw);
if (!checked.ok) throw new Error(checked.errors.join('; '));
const mill = compileProfile(checked.profile);

/** `[line, text, tool]` of every tool row of the map. */
function toolRows(program: string[]): [number, string | undefined, string | undefined][] {
  const index = new OutlineIndex(mill);
  index.reset(program);
  return index
    .items()
    .flatMap((item) => [item, ...(item.children ?? [])])
    .filter((item) => item.kind === 'tool')
    .map((item) => [item.line, item.text, item.tool]);
}

describe('Okuma machining centre: the tool of the program map', () => {
  it.each([
    ['on the change line', ['T1 M6', 'T2', 'T=VC1 M6'], 'T=VC1', 3],
    ['without =', ['T1 M6', 'T2', 'T VC1 M6'], 'T VC1', 3],
    ['prepared before the change', ['T1 M6', 'T=VC1', 'M6'], 'T=VC1', 3],
    ['with five digits', ['T1 M6', 'T12345', 'M6'], 'T12345', 3],
  ])('a tool number that is a variable, %s, names no tool', (_what, program, written, line) => {
    expect(toolRows(program)).toEqual([
      [1, 'T1', '1'],
      [line, written, undefined],
    ]);
  });

  it.each([['T1 T2 M6'], ['M6 T1 T2'], ['T1 T2 M177']])('takes the rightmost T of %s', (block) => {
    expect(toolRows([block])).toEqual([[1, 'T2', '2']]);
  });
});
