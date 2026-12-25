// The Mazak machining centre in EIA/ISO mode (step D7.2 of docs/planning/more-dialects.md),
// written ahead of its profile: the file is read directly and resolved against `fanuc.json`,
// because it is not registered in `index.ts` yet. Facts: docs/planning/syntax/syntax-mazak.md.
//
// What is held here decides what a command or a hover does with a Mazak program: a K distance
// read as a repeat count, a program number read as "repeat and number", a pitch that Scale Feed
// may change, an M29 the control does not know.

import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import fanucJson from '$lib/data/codes/fanuc.json';
import mazakJson from '$lib/data/codes/mazak.json';
import fanucProfile from '$lib/data/profiles/fanuc-gcode.json';
import { axisWordsOf, frameOf, lookupCode, normalizeCode } from '$lib/core/codes/lookup';
import { resolveCodeDbFiles, resolveCodeDbs } from '$lib/core/codes/resolve';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import { compileProfile } from '$lib/core/profiles/compile';
import { validateProfile } from '$lib/core/profiles/validate';
import { renderTemplate } from '$lib/core/templates/engine';
import { loadTemplates } from '$lib/core/templates/load';
import type { CodeEntry, CodeParam } from '$lib/core/codes/types';
import type { TemplateDef } from '$lib/core/templates/types';

type RawEntry = { code: string; review?: string; expand?: unknown };
type RawTemplate = { id: string; review?: string; machineType?: string; body: string };

const problems: string[] = [];
const FILES = { fanuc: fanucJson, mazak: mazakJson } as unknown as Parameters<typeof resolveCodeDbFiles>[0];
const note = (dialect: string, p: { path: string; message: string }) => problems.push(`${dialect} ${p.path}: ${p.message}`);
resolveCodeDbFiles(FILES, note);
const DBS = resolveCodeDbs(FILES, note);
const OWN = mazakJson.codes as unknown as RawEntry[];
const OWN_TEMPLATES = mazakJson.templates as unknown as RawTemplate[];
const TEMPLATES: TemplateDef[] = DBS.mazak.templates ?? [];

const entry = (code: string): CodeEntry => {
  const found = lookupCode(DBS.mazak, code);
  if (!found) throw new Error(`no ${code} in mazak`);
  return found;
};
const param = (code: string, address: string): CodeParam | undefined => entry(code).params?.find((p) => p.address === address);
const addresses = (code: string): string[] => (entry(code).params ?? []).map((p) => p.address);

/** The cycles of the hole group (note §7.2), all written by this file. */
const CYCLES = [
  'G71.1', 'G72.1', 'G73', 'G74', 'G75', 'G76', 'G77', 'G78', 'G79', 'G81', 'G82', 'G82.2', 'G83',
  'G84', 'G84.2', 'G84.3', 'G85', 'G86', 'G87', 'G88', 'G89',
];
const TAPPING = ['G74', 'G84', 'G84.2', 'G84.3'];
const PATTERNS = ['G34.1', 'G35', 'G36', 'G37.1'];

describe('the Mazak code file', () => {
  it('resolves against the Fanuc mill and loads without a problem', () => {
    expect(problems).toEqual([]);
    expect(mazakJson.dialect).toBe('mazak');
    expect(mazakJson.extends).toBe('fanuc');
  });

  it('writes every code once, in its normal form, and marks everything "review pending"', () => {
    const codes = OWN.map((e) => e.code);
    expect(new Set(codes).size).toBe(codes.length);
    for (const e of OWN) {
      expect(normalizeCode(e.code), e.code).toBe(e.code);
      expect(e.review, e.code).toBe('pending');
    }
    for (const t of OWN_TEMPLATES) {
      expect(t.review, t.id).toBe('pending');
      expect(t.machineType, t.id).toBe('mill');
    }
  });

  it('removes nothing: a code that is only absent from the manuals is no proof (note §5.3)', () => {
    expect('remove' in mazakJson).toBe(false);
    for (const code of ['G5.1', 'G8', 'G53.6', 'G92.1', 'M29', 'M198']) expect(lookupCode(DBS.mazak, code), code).not.toBeNull();
  });

  it('knows the codes only this control writes', () => {
    for (const code of [
      'G2.1', 'G3.1', 'G6.1', 'G7', 'G27', 'G31.1', 'G34.1', 'G35', 'G36', 'G37', 'G37.1', 'G54.2', 'G60', 'G61.1', 'G61.2',
      'G71.1', 'G72.1', 'G77', 'G81.1', 'G92.5', 'G130', 'M173', 'M544', 'M821', 'M830', 'M998', 'M999',
    ]) {
      expect(entry(code).description?.length ?? 0, code).toBeGreaterThan(0);
    }
  });
});

describe('what differs from the Fanuc entry', () => {
  it('G5 is the mode of P2 and P0, not of P10000', () => {
    expect(param('G5', 'P')).toMatchObject({ min: 0, max: 2, required: true });
    expect(entry('G5').alone).toBe(true);
    expect(entry('G5').description).not.toMatch(/10000/);
  });

  it('G16 works only inside polar coordinate interpolation, and G112 and G113 are other functions', () => {
    expect(entry('G16').conflicts).toEqual(['!frame:polar']);
    expect(lookupCode(DBS.fanuc, 'G112')?.code).toBe('G12.1');
    expect(lookupCode(DBS.mazak, 'G112')).toBeNull();
    expect(lookupCode(DBS.mazak, 'G113')).toBeNull();
    expect([frameOf(entry('G12.1')), frameOf(entry('G13.1'))]).toEqual(['open', 'close']);
  });

  it('M98: every digit of P is the program number, L alone repeats, H is the start block', () => {
    expect(param('M98', 'P')?.programNumber).toBe('plain');
    expect(param('M98', 'P')?.max).toBe(99999999);
    expect(param('M98', 'P')?.required).toBeUndefined();
    expect(addresses('M98')).toEqual(['P', 'H', 'L']);
    // No entry reads a packed number, inherited ones included.
    const packed = DBS.mazak.codes.flatMap((e) => (e.params ?? []).filter((p) => p.programNumber === 'packed').map((p) => `${e.code} ${p.address}`));
    expect(packed).toEqual([]);
  });

  it('G72.1 is a cycle here, not the copy call of the Fanuc profile, and G72.2 does not exist', () => {
    expect(entry('G72.1').sets?.cycle).toBe('start');
    expect(lookupCode(DBS.mazak, 'G72.2')).toBeNull();
  });

  it('G61.1 says that R means two things, and picks neither', () => {
    expect(entry('G61.1').group).toBe(entry('G64').group);
    expect(entry('G61.1').description).toMatch(/Matrix 2/);
    expect(entry('G61.1').description).toMatch(/SmoothG/);
  });

  it('a length offset without H is no fault: the length can come from the tool data', () => {
    for (const code of ['G43', 'G43.1']) expect(param(code, 'H')?.required, code).toBeUndefined();
    expect(entry('G43').description).toMatch(/without G43 is correct/);
  });

  // On a Fanuc P counts the least time increments of the machine; here it is always milliseconds,
  // also on a machine with a step of 0.0001 mm. So P reads like X, and there is no `increments` form.
  it('the dwell of G4 is thousandths of a second, whatever the step of the machine', () => {
    expect(param('G4', 'P')?.label).toMatch(/thousandths of a second/);
    expect([param('G4', 'P')?.unit, param('G4', 'X')?.unit]).toEqual(['dwell', 'dwell']);
    expect(entry('G4').dwell).toBeUndefined();
  });

  it('G10 without L1: only L10 to L13 write a tool offset', () => {
    expect(param('G10', 'L')?.toolOffsetValues).toEqual(['10', '11', '12', '13']);
  });

  it('G92 without its F is no threading pass', () => {
    expect(entry('G92').pitchFeedAmbiguous).toBeUndefined();
    expect(addresses('G92')).toEqual(['S', 'Q', 'R']);
  });

  it('the T of a tool change is described as this tool, then the next one', () => {
    expect(DBS.mazak.addresses.T.description).toMatch(/first is the tool that goes into the spindle, the second the next one/);
    expect(DBS.mazak.addresses.K.description).toMatch(/not a number of repeats/);
  });
});

describe('the drilling cycles', () => {
  it('are all written by this file, so none keeps the K repeats or the expansion of the Fanuc entry', () => {
    const inForce = DBS.mazak.codes.filter((e) => e.group === 'cycle' && e.sets?.cycle === 'start').map((e) => e.code);
    expect([...inForce].sort()).toEqual([...CYCLES].sort());
    for (const code of CYCLES) expect(OWN.some((e) => e.code === code), code).toBe(true);
  });

  it('repeat with L; K is a distance wherever it stands', () => {
    for (const code of CYCLES) {
      expect(param(code, 'L'), code).toMatchObject({ unit: 'count', position: 'none', min: 0 });
      const k = param(code, 'K');
      if (k) expect(k, code).toMatchObject({ unit: 'length', position: 'none' });
      expect((entry(code).params ?? []).filter((p) => /^Repeat/.test(p.label)).map((p) => p.address), code).toEqual(['L']);
    }
    for (const code of ['G76', 'G81', 'G85', 'G86', 'G87', 'G88', 'G89']) expect(addresses(code), code).not.toContain('K');
  });

  // A cycle block without a position only stores its data here, and the format has no way to say
  // that: the expansion would drill a hole where the tool stands.
  it('carry no expansion, so the commands refuse them', () => {
    for (const code of CYCLES) expect(entry(code).expand, code).toBeUndefined();
  });

  it('give every word a role: R moves with the tool axis, the others do not move', () => {
    for (const code of CYCLES) {
      for (const p of entry(code).params ?? []) {
        expect(p.position, `${code} ${p.address}`).toBe(p.address === 'R' ? 'tool-axis' : ['X', 'Y', 'Z'].includes(p.address) ? undefined : 'none');
        if (p.address === 'R') expect(p.unit, code).toBeUndefined();
      }
    }
  });

  it('mark the tapping cycles and only them, so no command scales a pitch', () => {
    for (const code of CYCLES) {
      expect([entry(code).tapping === true, entry(code).pitchFeed === true], code).toEqual([TAPPING.includes(code), TAPPING.includes(code)]);
    }
    for (const code of ['G74', 'G84']) expect(param(code, 'H')?.label).toMatch(/^0 floating holder/);
  });

  // `other` on every word is what makes shifts and rotations refuse the block: half of a pattern
  // moved (the centre turned, the first angle kept) would drill in the wrong places.
  it('hole patterns: no word may be moved on its own, and none starts a cycle', () => {
    for (const code of [...PATTERNS, 'G2.1', 'G3.1']) {
      expect(new Set((entry(code).params ?? []).map((p) => p.position)), code).toEqual(new Set(['other']));
    }
    for (const code of PATTERNS) {
      expect(entry(code).sets?.cycle, code).toBeUndefined();
      expect(entry(code).modal, code).toBeUndefined();
    }
  });
});

describe('words that are not what they look like', () => {
  it('the words of the macros are data: T is a diameter in G130, S a tool in G136', () => {
    for (const code of ['G130', 'G136', 'G137']) {
      expect(entry(code).wordsAreData, code).toBe(true);
      expect(axisWordsOf(entry(code)), code).toBe('data');
    }
    expect(param('G130', 'T')?.label).toMatch(/Diameter/);
    expect(param('G136', 'S')?.label).toMatch(/not a speed/);
  });

  it('G92.5 and G7 open a frame, and the value that ends them closes it', () => {
    expect(entry('G92.5')).toMatchObject({ frame: 'open', frameZeroWords: ['R', 'I', 'J'] });
    expect(entry('G7')).toMatchObject({ frame: 'open', frameIdentity: '1' });
  });

  it('G37 and G27 go to positions outside the frame of the program', () => {
    for (const code of ['G27', 'G37', 'G17.9']) expect(axisWordsOf(entry(code)), code).toBe('machine');
  });
});

const checked = validateProfile(fanucProfile);
if (!checked.ok) throw new Error('the Fanuc profile does not validate');
/** The parent's profile stands in for the Mazak one, which does not exist yet. */
const cp = compileProfile(checked.profile);

interface Golden {
  $format: 1;
  codes: string;
  profile: string;
  template: string;
  values: Record<string, string>;
  env: { prevBlockNumber: number | null; numbered: boolean; sys: { date: string; time: string; file: string; stem: string } };
  expected: string;
}
const GOLDEN_DIR = fileURLToPath(new URL('../../../../tests/fixtures/templates/mazak/', import.meta.url));
const golden = (id: string): Golden => JSON.parse(readFileSync(join(GOLDEN_DIR, `${id}.json`), 'utf8')) as Golden;
const template = (id: string): TemplateDef => {
  const t = TEMPLATES.find((x) => x.id === id);
  if (!t) throw new Error(`no template ${id}`);
  return t;
};
const defaults = (t: TemplateDef): Record<string, string> =>
  Object.fromEntries((t.params ?? []).filter((p) => p.default !== undefined).map((p) => [p.id, String(p.default)]));

describe('the templates', () => {
  it('pass the loader as they are written', () => {
    const own: string[] = [];
    const loaded = loadTemplates(mazakJson.templates, (p) => own.push(`${p.path}: ${p.message}`));
    expect(own).toEqual([]);
    expect(loaded.length).toBe(OWN_TEMPLATES.length);
  });

  it('no template a Mazak program sees writes M29 or a packed M98', () => {
    for (const t of TEMPLATES) {
      expect(t.body, t.id).not.toMatch(/M29(?!\d)/);
      expect(t.body, t.id).not.toMatch(/P\{\{count\}\}/);
    }
  });

  it('replace the Fanuc forms of the tool change, the tapping cycles and the subprogram call', () => {
    for (const id of ['tool-change', 'tapping', 'tapping-left', 'subprogram-call']) {
      expect(OWN_TEMPLATES.some((t) => t.id === id), id).toBe(true);
    }
    expect(golden('tool-change').expected.split('\n')[0]).toBe('N110 T1 T2 M6 (D10 END MILL)');
    expect(golden('tapping').expected).toContain('F1. H100');
    expect(golden('subprogram-call').expected).toBe('N110 M98 P12345678 H200 L3');
  });

  it('a cycle template always asks for the hole position, or stores the cycle with L0 for a pattern', () => {
    for (const t of TEMPLATES) {
      const cycle = CYCLES.some((code) => new RegExp(`${code.replace('.', '\\.')}(?![\\d.])`).test(t.body)) || /\{\{(hand|dir)\}\} \{\{x\}\}/.test(t.body);
      if (!cycle || / L0\n/.test(t.body)) continue;
      for (const id of ['x', 'y']) expect(t.params?.find((p) => p.id === id)?.required, `${t.id} ${id}`).toBe(true);
    }
  });

  it('there is one golden for every template of the file, and none for anything else', () => {
    expect(readdirSync(GOLDEN_DIR).map((f) => f.replace(/\.json$/, '')).sort()).toEqual(OWN_TEMPLATES.map((t) => t.id).sort());
  });

  it.each(OWN_TEMPLATES.map((t) => t.id))('%s renders to its golden, with known codes and no unknown token', (id) => {
    const g = golden(id);
    expect([g.codes, g.template]).toEqual(['mazak', id]);
    const t = template(id);
    const r = renderTemplate(t, { ...defaults(t), ...g.values }, { cp, ...g.env });
    expect(r).toEqual(expect.objectContaining({ ok: true, text: g.expected }));
    for (const line of g.expected.split('\n')) {
      for (const token of tokenizeLine(line, cp).tokens) {
        expect(token.kind, `${id}: ${token.text}`).not.toBe('unknown');
        if (token.kind === 'word' && (token.address === 'G' || token.address === 'M')) {
          expect(lookupCode(DBS.mazak, token.text), `${id}: ${token.text}`).not.toBeNull();
        }
      }
    }
  });
});
