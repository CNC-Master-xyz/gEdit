// 5d-54: the ISO parts of an open program are found once for each version of its text, and a
// control without such a code has no line read.

import { describe, expect, it } from 'vitest';
import { loadCodeDb } from '$lib/core/codes/load';
import { resolveCodeDbFiles } from '$lib/core/codes/resolve';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { cpOf } from '../../../tests/unit/helpers/profiles';
import { isoPartOfLine, isoPartsOfModel, type IsoModel } from './isoParts';

const DBS = resolveCodeDbFiles(BUILTIN_CODE_DB_JSON);
const sinumerik = { cp: cpOf('sinumerik-mill'), db: loadCodeDb(DBS['sinumerik']) };

function model(lines: string[]) {
  const state = { version: 1, reads: 0, lines };
  const it: IsoModel = {
    getVersionId: () => state.version,
    getLinesContent: () => {
      state.reads++;
      return state.lines;
    },
  };
  return { state, it };
}

describe('the ISO parts of a model', () => {
  it('are found once for each version of the text', () => {
    const { state, it: m } = model(['G0 X1', 'G291', 'G81 Z-5. R2.', 'G290', 'G0 X2']);
    const lines = [1, 2, 3, 4, 5].filter((line) => isoPartOfLine(m, line, sinumerik.cp, sinumerik.db) !== null);
    // The two switches themselves are read and explained.
    expect(lines).toEqual([3]);
    expect(state.reads).toBe(1);
    state.version = 2;
    state.lines = ['G0 X1', 'G81 Z-5.'];
    expect(isoPartsOfModel(m, sinumerik.cp, sinumerik.db)).toEqual([]);
    isoPartsOfModel(m, sinumerik.cp, sinumerik.db);
    expect(state.reads).toBe(2);
  });

  it('read no line of a program of another control', () => {
    const { state, it: m } = model(['G291', 'G0 X1']);
    expect(isoPartsOfModel(m, cpOf('fanuc-gcode'), loadCodeDb(DBS['fanuc']))).toEqual([]);
    expect(state.reads).toBe(0);
  });
});
