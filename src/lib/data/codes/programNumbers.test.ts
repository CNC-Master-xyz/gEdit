// Which parameters name a program (plan §7.6, §7.16 #136; the "O-number references in
// search" leftover of TODO). Written by the M11 prelude (P11); WP11.1's search reads the
// flag, so a search for `O2000` finds `M98 P2000`, `M98 P52000` (five times O2000) and
// `G65 P2000` too. Held in both directions: every flagged parameter of every resolved
// database is listed here, and nothing else carries the flag.
//
// Only the Fanuc family numbers its programs: Okuma calls a program by its `O` name after
// `CALL` (compared as text), Sinumerik and Klartext call programs by name. The `O` of `MODIN` on the
// Okuma machining centre is marked all the same: the transforms know a modal call by this mark, and
// without it they moved the positions between MODIN and MODOUT (D7.1, second reading B9).

import { describe, expect, it } from 'vitest';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { loadCodeDb, type CodeDbProblem } from '$lib/core/codes/load';
import { resolveCodeDbs } from '$lib/core/codes/resolve';

const LOADED = resolveCodeDbs(BUILTIN_CODE_DB_JSON);

const FANUC = [
  ['G65', 'P', 'plain'],
  ['G66', 'P', 'plain'],
  ['G66.1', 'P', 'plain'],
  // 5h-06: the subprogram a figure copy runs.
  ['G72.1', 'P', 'plain'],
  ['G72.2', 'P', 'plain'],
  // The program an interrupt macro runs (M96).
  ['M96', 'P', 'plain'],
  ['M98', 'P', 'packed'],
  // M11 review NC-12: the external call names a program as well (syntax-fanuc.md §7.1).
  ['M198', 'P', 'plain'],
];

/** D7.2. Haas: `M98 P` is the program number alone (the count is in `L`), and `G150 P` is the contour program. */
const HAAS = [
  ['G65', 'P', 'plain'],
  ['G66', 'P', 'plain'],
  ['G66.1', 'P', 'plain'],
  ['M98', 'P', 'plain'],
  ['M198', 'P', 'plain'],
  ['G150', 'P', 'plain'],
];

/** D7.2. Mazak: `M998` and `M999` end a program and name the next one in `S`. */
const MAZAK = [
  ['G65', 'P', 'plain'],
  ['G66', 'P', 'plain'],
  ['G66.1', 'P', 'plain'],
  ['M96', 'P', 'plain'],
  ['M98', 'P', 'plain'],
  ['M198', 'P', 'plain'],
  ['M998', 'S', 'plain'],
  ['M999', 'S', 'plain'],
];

/** D7.3. Brother: calls of a macro, an interrupt macro and a subprogram; no `M198` or `G66.1`. */
const BROTHER = [
  ['G65', 'P', 'plain'],
  ['G66', 'P', 'plain'],
  ['M96', 'P', 'plain'],
  ['M98', 'P', 'plain'],
];

const FANUC_LATHE = FANUC.filter(([code]) => code !== 'G72.1' && code !== 'G72.2');

const EXPECTED: Record<string, string[][]> = {
  fanuc: FANUC,
  // 5h-06: the figure copy is in the lists of the milling controls only.
  'fanuc-lathe': FANUC_LATHE,
  'fanuc-lathe-b': FANUC_LATHE,
  haas: HAAS,
  brother: BROTHER,
  heidenhain: [],
  // D7.4: a program is called by its name (`%SUB`), which is no parameter of a code.
  'heidenhain-iso': [],
  // D7.7: a subroutine is called by its name (`LL NAME`, `#CALL NAME`), which is no parameter either.
  'fagor-8065': [],
  mazak: MAZAK,
  // D7.7: series T has no M198 in its manual.
  'mazak-t': MAZAK.filter(([code]) => code !== 'M198'),
  okuma: [],
  'okuma-mill': [['MODIN', 'O', 'plain']],
  sinumerik: [],
  'sinumerik-mill': [],
};

describe('the parameters that name a program (CodeParam.programNumber)', () => {
  it('lists every database', () => {
    expect(Object.keys(LOADED).sort()).toEqual(Object.keys(EXPECTED).sort());
  });

  it.each(Object.entries(EXPECTED))('%s', (dialect, rows) => {
    const found = LOADED[dialect].codes.flatMap((entry) =>
      (entry.params ?? [])
        .filter((param) => param.programNumber !== undefined)
        .map((param) => [entry.code, param.address, param.programNumber as string]),
    );
    expect(found).toEqual(rows);
  });

  it('is read by the loader, and an unknown value is dropped and reported', () => {
    const problems: CodeDbProblem[] = [];
    const db = loadCodeDb(
      {
        dialect: 'x',
        version: 1,
        codes: [
          { code: 'M98', label: 'Call', params: [{ address: 'P', label: 'Program', programNumber: 'packed' }] },
          { code: 'G65', label: 'Macro', params: [{ address: 'P', label: 'Program', programNumber: 'name' }] },
        ],
      },
      (p) => problems.push(p),
    );
    expect(db.codes[0].params?.[0].programNumber).toBe('packed');
    expect(db.codes[1].params?.[0].programNumber).toBeUndefined();
    expect(problems.map((p) => p.path)).toEqual(['codes[1].params[0].programNumber']);
  });
});
