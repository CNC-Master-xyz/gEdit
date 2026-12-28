// The entries the Fanuc milling set got with roadmap item 5h-06, and who else reads them.
//
// What each command does with them is held by `fanuc_children.rs` in the crate; the templates of
// the item are in `templates.test.ts`. Pages: B-64694EN and B-64694EN-2 (0i-F Plus), B-64484EN
// and B-64484EN-2 (30i-B).

import { describe, expect, it } from 'vitest';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { resolveCodeDbs } from '$lib/core/codes/resolve';
import { lookupCode } from '$lib/core/codes/lookup';
import type { CodeEntry } from '$lib/core/codes/types';

const DBS = resolveCodeDbs(BUILTIN_CODE_DB_JSON);
const FILES = BUILTIN_CODE_DB_JSON as Record<string, { codes: { code: string }[]; remove?: string[] }>;

const entry = (code: string, db = 'fanuc'): CodeEntry => {
  const found = lookupCode(DBS[db], code);
  if (!found) throw new Error(`no ${code} in ${db}`);
  return found;
};
const param = (code: string, address: string) => entry(code).params?.find((p) => p.address === address);

const NEW = [
  'G2.1', 'G3.1', 'G2.2', 'G3.2', 'G2.3', 'G3.3', 'G2.4', 'G3.4', 'G27', 'G37', 'G40.1', 'G41.1', 'G42.1', 'G45', 'G46', 'G47', 'G48',
  'G60', 'G72.1', 'G72.2', 'G75', 'G77', 'G78', 'G79', 'G80.4', 'G80.5', 'G81.1', 'G81.4', 'G81.5', 'G160', 'G161',
];

describe('5h-06: the new codes of the Fanuc mill', () => {
  it('stand in the set, marked for review, with a label and a text', () => {
    for (const code of NEW) {
      const e = entry(code);
      expect(e.review, code).toBe('pending');
      expect(e.description?.length ?? 0, code).toBeGreaterThan(40);
    }
  });

  it('a word that is not the place the tool ends at is never declared as a position', () => {
    // G45 to G48 change the move by the offset, G37 stops at the sensor, G27 and G60 are left to the
    // transforms as cycles are: they refuse on a word at `other` (B-64694EN-2 p. 120-127).
    for (const code of ['G27', 'G37', 'G45', 'G46', 'G47', 'G48', 'G60']) {
      const e = entry(code);
      expect(e.mayStopShort, code).toBe(true);
      expect((e.params ?? []).filter((p) => 'XYZUVWABC'.includes(p.address)), code).toHaveLength(9);
    }
    // Translate, Rotate and Mirror refuse the block only when every word of the code is `other`, the
    // offset number D of G45 to G48 among them: one word with another role, and X30. would be moved.
    for (const code of ['G27', 'G37', 'G45', 'G46', 'G47', 'G48', 'G60', 'G81.1']) {
      expect((entry(code).params ?? []).filter((p) => p.position !== 'other').map((p) => p.address), code).toEqual([]);
    }
  });

  it('a curve or a grinding cycle of group 01 is closed by G0, G1 and G33', () => {
    for (const code of ['G2.1', 'G2.2', 'G2.3', 'G2.4', 'G75', 'G77', 'G78', 'G79']) {
      expect([entry(code).group, entry(code).frame, entry(code).frameUnread], code).toEqual(['motion', 'open', true]);
    }
    for (const code of ['G0', 'G1', 'G33']) expect([entry(code).group, entry(code).frame], code).toEqual(['motion', 'close']);
  });
});

describe('5h-06: the words that were missing or wrong', () => {
  it('the gear box reads Q as a module or, with inch input, a diametral pitch: no length (B-64694EN p. 638)', () => {
    expect(param('G81.4', 'Q')).toMatchObject({ min: 0.01, max: 254 });
    expect(param('G81.4', 'Q')?.unit).toBeUndefined();
    expect(param('G81.4', 'P')?.unit).toBe('angle');
  });

  it('G51 takes whole numbers: no factor says it has a decimal point (B-64694EN p. 372-379)', () => {
    // P counts steps of a size that a parameter sets, so it is no plain number for the calculator.
    expect(param('G51', 'P')?.unit).toBeUndefined();
    for (const address of ['P', 'I', 'J', 'K']) {
      if (address !== 'P') expect(param('G51', address)?.unit, address).toBe('count');
      expect(param('G51', address)?.decimals, address).toBeUndefined();
    }
    expect(param('G51', 'P')?.min).toBe(1);
    expect(entry('G51').description).toMatch(/without a decimal point.*1000 or 100000/);
  });

  it('both rigid tapping cycles have the peck Q and the way back ,D (B-64694EN-2 p. 81-88)', () => {
    for (const code of ['G74', 'G84']) {
      for (const address of ['Q', ',D']) expect(param(code, address), `${code} ${address}`).toMatchObject({ min: 0, unit: 'length', position: 'none' });
    }
  });

  it('G10 has the value R and the tool nose number Q, and says what G91 does (B-64694EN-2 p. 197-199)', () => {
    expect(param('G10', 'R')).toBeDefined();
    expect(param('G10', 'Q')).toMatchObject({ min: 0, max: 9 });
    expect(entry('G10').description).toMatch(/under G91 it is added/);
  });
});

describe('5h-06: a control that takes its set from Fanuc', () => {
  it('leaves out only codes and templates its parent has, so a typing error in a list shows here', () => {
    const files = BUILTIN_CODE_DB_JSON as Record<string, { extends?: string; remove?: string[]; removeTemplates?: string[] }>;
    let seen = 0;
    for (const [db, file] of Object.entries(files)) {
      if (file.extends === undefined) continue;
      const parent = DBS[file.extends];
      for (const code of file.remove ?? []) expect(lookupCode(parent, code), `${db} removes ${code}`).not.toBeNull();
      for (const id of file.removeTemplates ?? []) expect(parent.templates?.some((t) => t.id === id), `${db} removes ${id}`).toBe(true);
      seen += (file.remove ?? []).length + (file.removeTemplates ?? []).length;
    }
    expect(seen).toBeGreaterThan(200);
  });

  // B-64484EN p. 71 lists both for systems A, B and C, as do the tables of P in the lathe manuals
  // (B-64484EN-1 p. 417, B-64694EN-1 p. 368). The centre lies in the plane in force (B-64694EN p. 281).
  // B-64484EN p. 790-791, p. 801: Z beside G49 is the control point, on a swivelling head the centre of the head.
  it('G49 and its template say how high the spindle has to be on a swivelling head', () => {
    const template = DBS.fanuc.templates?.find((t) => t.id === 'tool-tip-rotary');
    const texts = [lookupCode(DBS.fanuc, 'G49')?.description, template?.description, template?.params?.find((p) => p.id === 'off')?.help];
    for (const text of texts) expect(text).toMatch(/swivel/);
    const vector = DBS.mazak.templates?.find((t) => t.id === 'tool-tip-vector');
    expect(vector?.description).toMatch(/by its length along the tool axis/);
  });

  it('the lathes have the figure copy, with a centre in the plane in force; Mazak series T has none', () => {
    for (const code of ['G72.1', 'G72.2']) {
      for (const db of ['fanuc', 'fanuc-lathe', 'fanuc-lathe-b']) {
        expect(lookupCode(DBS[db], code)?.description, `${db} ${code}`).toMatch(/under G17.*under G18/);
      }
      expect(lookupCode(DBS['mazak-t'], code), code).toBeNull();
    }
  });

  it('the lathes take over no text that names G33 as their thread code: system A has G32', () => {
    for (const code of ['G2.2', 'G3.2', 'G2.3', 'G3.3', 'G2.4', 'G3.4']) {
      expect(entry(code, 'fanuc-lathe').description, code).toMatch(/G0 to G3 and the thread cutting code end it/);
      expect(entry(code, 'fanuc-lathe').description, code).not.toMatch(/G33/);
    }
  });

  it('the clamp code of the lathe cycles holds until G80 (B-64694EN-1 p. 95)', () => {
    for (const db of ['fanuc-lathe', 'fanuc-lathe-b']) for (const code of ['G83', 'G84', 'G85', 'G87', 'G88', 'G89', 'G83.5', 'G87.6']) {
      expect(entry(code, db).params?.find((p) => p.address === 'M')?.label, `${db} ${code}`).toMatch(/holds for every hole up to G80/);
    }
  });

  it.each(['haas', 'mazak', 'brother', 'mazak-t'])('%s: has each new code with its own text, or not at all', (db) => {
    const own = new Set(FILES[db].codes.map((e) => e.code));
    for (const code of NEW) {
      const found = lookupCode(DBS[db], code);
      expect(found === null || own.has(code) || (db === 'mazak-t' && FILES['fanuc-lathe'].codes.some((e) => e.code === code)), `${db} ${code}`).toBe(true);
    }
  });

  it('keeps its own meaning where the number is another function', () => {
    // Haas G47 engraves, Brother G37 drills a line of holes, Mazak G37 has words of its own.
    expect(entry('G47', 'haas').label).toMatch(/engrav/i);
    expect(entry('G37', 'brother').label).not.toBe(entry('G37').label);
    expect(entry('G77', 'haas').label).toMatch(/back boring/i);
  });
});

describe('5h-26: the words a control refuses beside a code', () => {
  it('stand only where a manual of the control itself names the alarm', () => {
    // Fanuc PS0082 (B-64695EN p. 650, B-64604EN-1 p. 244), Mazak alarm 924 (H740PB0031E p. 508).
    // Haas has no page, and the G37 of Brother drills a line of holes.
    const lathe = ['G37 T', 'G37.1 T', 'G37.2 T'];
    const found: Record<string, string[]> = {};
    for (const [name, db] of Object.entries(DBS)) {
      const own = db.codes.filter((e) => e.refusedWords).map((e) => `${e.code} ${e.refusedWords?.join(' ')}`);
      if (own.length > 0) found[name] = own.sort();
    }
    expect(found).toEqual({ fanuc: ['G37 H'], mazak: ['G37 H'], 'fanuc-lathe': lathe, 'fanuc-lathe-b': lathe });
  });
});
