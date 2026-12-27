// The rules of the materials table (core/calculator/materials.ts): tolerant reading, changes that
// keep what the file holds, the starter list, what may be typed and the filter of the picker.

import { describe, expect, it } from 'vitest';
import {
  copyName,
  draftErrors,
  draftOfRow,
  EMPTY_DRAFT,
  filterMaterials,
  freeMaterialId,
  idsInFile,
  MAX_KC,
  MAX_MATERIAL_ID,
  MAX_MATERIAL_NAME,
  MAX_MATERIALS,
  parseKc,
  parseMaterialsFile,
  rowFromDraft,
  STARTER_LIST,
  starterFile,
  withRowAdded,
  withRowChanged,
  withRowRemoved,
} from './materials';
import { MATERIALS_VERSION, type MaterialRow } from './types';

const t = (key: string, params?: Record<string, string | number>): string =>
  params === undefined ? key : `${key} ${JSON.stringify(params)}`;

const parse = (raw: unknown) => parseMaterialsFile(raw, t);

const file = (...materials: unknown[]): Record<string, unknown> => ({ $version: 1, materials });

describe('the starter list', () => {
  it('has exactly the rows and values that were decided, every one marked verify', () => {
    expect(STARTER_LIST.rows.map((row) => [row.name, row.group, row.kc])).toEqual([
      ['Unalloyed steel', 'P', 2500],
      ['Alloy steel', 'P', 3200],
      ['Stainless steel, austenitic', 'M', 3100],
      ['Grey cast iron', 'K', 1800],
      ['Aluminium, wrought alloy', 'N', 800],
      ['Aluminium, cast alloy', 'N', 700],
      ['Free-cutting brass', 'N', 1000],
      ['Titanium alloy', 'S', 1900],
      ['Nickel alloy', 'S', 4000],
      ['Hardened steel', 'H', 4100],
    ]);
    expect(STARTER_LIST.rows.every((row) => row.verify === true && row.note !== '')).toBe(true);
  });

  it('names its source once, and says what the values are good for', () => {
    expect(STARTER_LIST.source).toContain('Tabellenbuch Zerspantechnik');
    expect(STARTER_LIST.source).toContain('Europa-Lehrmittel');
    expect(STARTER_LIST.source).toContain('1st edition 2015');
    expect(STARTER_LIST.source).toContain('chip thickness of 0.2 mm');
    expect(STARTER_LIST.source).toContain('roughing');
    expect(STARTER_LIST.source).toContain('tool wear');
    expect(STARTER_LIST.source).toContain('Verify');
  });

  it('reads back without a problem, as a file of its own', () => {
    const parsed = parse(starterFile());
    expect(parsed.problems).toEqual([]);
    expect(parsed.error).toBeNull();
    expect(parsed.newer).toBe(false);
    expect(parsed.source).toBe(STARTER_LIST.source);
    expect(parsed.rows).toHaveLength(STARTER_LIST.rows.length);
    expect(starterFile().$version).toBe(MATERIALS_VERSION);
  });

  it('is a copy each time: a change does not reach the list', () => {
    const first = starterFile().materials as { kc: number }[];
    first[0]!.kc = 1;
    expect((starterFile().materials as { kc: number }[])[0]!.kc).toBe(2500);
  });
});

describe('reading a file', () => {
  it('lists a broken row with its problem and keeps the others in use', () => {
    const parsed = parse(
      file(
        { id: 'b', name: 'Steel', kc: 2500 },
        { id: 'broken', name: 'No value' },
        7,
        { id: 'b', name: 'Same id', kc: 100 },
        { id: 'c', name: 'STEEL', kc: 100 },
        { id: 'd', name: 'Alu', group: 'X', kc: 100 },
        { id: 'e', name: 'Brass', kc: -5 },
        { id: 'f', name: 'Iron', kc: 100, verify: 'yes' },
        { id: 'g', name: 'Copper', kc: 100, note: 5 },
        { id: 'a', name: 'Alloy', kc: 3000 },
      ),
    );
    expect(parsed.rows.map((row) => row.name)).toEqual(['Alloy', 'Steel']);
    expect(parsed.error).toBeNull();
    expect(parsed.problems.map((problem) => [problem.id, problem.path])).toEqual([
      ['broken', 'materials[1].kc'],
      [null, 'materials[2]'],
      ['b', 'materials[3].id'],
      ['c', 'materials[4].name'],
      ['d', 'materials[5].group'],
      ['e', 'materials[6].kc'],
      ['f', 'materials[7].verify'],
      ['g', 'materials[8].note'],
    ]);
    expect(parsed.positions.get('a')).toBe(9);
  });

  it('gives a row only the members of the contract, trimmed', () => {
    const parsed = parse(file({ id: 'a', name: '  Steel  ', kc: 2500, note: '  ', verify: false, later: 1 }));
    expect(parsed.rows).toEqual([{ id: 'a', name: 'Steel', kc: 2500 }]);
  });

  it('bounds the value, the name, the id and the number of rows', () => {
    const bad = parse(
      file(
        { id: 'a', name: 'x'.repeat(MAX_MATERIAL_NAME + 1), kc: 100 },
        { id: 'b', name: 'big', kc: MAX_KC + 1 },
        { id: 'c', name: 'small', kc: 0.5 },
        { id: 'd', name: 'infinite', kc: Number.POSITIVE_INFINITY },
        { id: 'a'.repeat(MAX_MATERIAL_ID + 1), name: 'long id', kc: 100 },
        { id: 'A', name: 'capital id', kc: 100 },
      ),
    );
    expect(bad.rows).toEqual([]);
    expect(bad.problems).toHaveLength(6);
    const many = parse(
      file(...Array.from({ length: MAX_MATERIALS + 2 }, (_entry, i) => ({ id: `m${i}`, name: `M ${i}`, kc: 100 }))),
    );
    expect(many.rows).toHaveLength(MAX_MATERIALS);
    expect(many.problems).toHaveLength(2);
  });

  it('counts a name by characters, not by UTF-16 units', () => {
    const name = '𝛼'.repeat(MAX_MATERIAL_NAME);
    expect(parse(file({ id: 'a', name, kc: 100 })).rows).toHaveLength(1);
  });

  it('says what is wrong with a file as a whole, and reads a newer one', () => {
    expect(parse(5).error).toBe('materials.problem.file');
    expect(parse({ materials: {} }).error).toBe('materials.problem.list');
    expect(parse({}).error).toBeNull();
    expect(parse({}).rows).toEqual([]);
    const newer = parse({ $version: MATERIALS_VERSION + 1, materials: [{ id: 'a', name: 'A', kc: 500 }] });
    expect(newer.newer).toBe(true);
    expect(newer.rows).toHaveLength(1);
  });
});

describe('changing the file', () => {
  const before = {
    $version: 1,
    later: true,
    materials: [
      { id: 'a', name: 'A', group: 'P', kc: 100, note: 'n', verify: true, extra: 1 },
      { id: 'broken' },
    ],
  };

  it('keeps unknown members and broken rows, and drops what the new row leaves out', () => {
    const changed = withRowChanged(before, 0, { id: 'a', name: 'A2', kc: 200 });
    expect(changed).toEqual({
      $version: 1,
      later: true,
      materials: [{ id: 'a', name: 'A2', kc: 200, extra: 1 }, { id: 'broken' }],
    });
  });

  it('adds at the end and removes by place, without touching the input', () => {
    const added = withRowAdded(before, { id: 'b', name: 'B', kc: 500 });
    expect((added.materials as unknown[]).at(-1)).toEqual({ id: 'b', name: 'B', kc: 500 });
    expect((withRowRemoved(before, 0).materials as unknown[])).toEqual([{ id: 'broken' }]);
    expect(before.materials).toHaveLength(2);
    expect([...idsInFile(before)]).toEqual(['a', 'broken']);
  });

  it('makes ids from names and never one that a row has', () => {
    expect(freeMaterialId('Alu 6061-T6', new Set())).toBe('alu-6061-t6');
    expect(freeMaterialId('Grès', new Set(['gres']))).toBe('gres-2');
    expect(freeMaterialId('§§', new Set())).toBe('material');
    const long = freeMaterialId('x'.repeat(80), new Set(['x'.repeat(MAX_MATERIAL_ID)]));
    expect(long).toHaveLength(MAX_MATERIAL_ID);
    expect(long.endsWith('-2')).toBe(true);
  });

  it('names a copy so that it is a name of its own and not too long', () => {
    const rows: MaterialRow[] = [
      { id: 'a', name: 'Steel', kc: 100 },
      { id: 'b', name: 'steel (2)', kc: 100 },
    ];
    expect(copyName('Steel', rows)).toBe('Steel (3)');
    expect([...copyName('x'.repeat(MAX_MATERIAL_NAME), rows)]).toHaveLength(MAX_MATERIAL_NAME);
  });
});

describe('the form', () => {
  it('takes a decimal comma and refuses what is no cutting force', () => {
    expect(parseKc('1700')).toBe(1700);
    expect(parseKc(' 1700,5 ')).toBe(1700.5);
    for (const typed of ['', 'abc', '0', '-5', '1e3', '100001', '1.700.0', '2,500', '2.500', '10,000', '49.9']) expect(parseKc(typed), typed).toBeNull();
  });

  it('asks for a name no other row has, a value and a short note', () => {
    expect(Object.keys(draftErrors(EMPTY_DRAFT, []))).toEqual(['name', 'kc']);
    const others: MaterialRow[] = [{ id: 'a', name: 'Steel', kc: 100 }];
    expect(draftErrors({ name: ' STEEL ', group: '', kc: '500', note: '' }, others).name?.key).toBe(
      'materials.problem.nameTwice',
    );
    expect(draftErrors({ name: 'New', group: 'P', kc: '500', note: 'x'.repeat(501) }, others).note?.key).toBe(
      'materials.problem.note',
    );
  });

  it('turns a row into text and back', () => {
    const row: MaterialRow = { id: 'a', name: 'A', group: 'K', kc: 1800.5, note: 'n' };
    expect(rowFromDraft(draftOfRow(row))).toEqual({ name: 'A', group: 'K', kc: 1800.5, note: 'n' });
    expect(rowFromDraft({ name: ' A ', group: '', kc: '2500,5', note: ' ' })).toEqual({ name: 'A', kc: 2500.5 });
  });
});

describe('the filter of the picker', () => {
  const rows = parse(starterFile()).rows;
  const names = (query: string): string[] => filterMaterials(rows, query).map((row) => row.name);

  it('finds by parts of the name and by the group letter', () => {
    expect(names('')).toHaveLength(rows.length);
    expect(names('steel')).toEqual(['Alloy steel', 'Hardened steel', 'Stainless steel, austenitic', 'Unalloyed steel']);
    expect(names('ALU cast')).toEqual(['Aluminium, cast alloy']);
    expect(names('h')).toContain('Hardened steel');
    // A single letter is a group or the start of a word: not the k inside "Nickel".
    expect(names('k')).toEqual(['Grey cast iron']);
    expect(names('alloy s')).toEqual(['Alloy steel', 'Nickel alloy', 'Titanium alloy', 'Unalloyed steel']);
    expect(names('zinc')).toEqual([]);
  });
});
