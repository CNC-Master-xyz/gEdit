// The built-in template content (Phase 3 plan §5 P3.6, P2 §8.6, AD-28, AD-37, AD-39). Owner: P3.6.
//
// What the content promises, file by file and template by template:
//
//   - every database's `templates` load without a problem (the same gate as a user file);
//   - every built-in database has `program-start` (the Home tab's button) and `program-end`, and
//     every built-in profile sees both through `templatesForMachine`;
//   - every built-in template is marked `review: 'pending'` — **owner decision of 2026-10-09**:
//     the content ships unreviewed and says so; the owner's review deletes the mark template by
//     template, and this expectation with the last one;
//   - a database that profiles of both machine types read marks its templates with `machineType`
//     (`fanuc` is read by the lathe through `extends`; `sinumerik` by the turning profile and,
//     through `sinumerik-mill`, by the milling profile). The one exception, written out below:
//     Sinumerik's `program-end` serves both machine types. Since Wave Y (T156) each Siemens
//     profile has its own `program-start`: the turning one in `sinumerik`, the milling one in
//     `sinumerik-mill`, which replaces it by its id;
//   - `blocks: 2` stands exactly on the cycles the manuals write in two blocks with the same code
//     (the Fanuc lathe G71–G76), so the cycle form refuses them;
//   - one golden per template (`tests/fixtures/templates/<db>/<id>.json`): its text tokenizes with
//     its profile without an `unknown` token, its G and M codes and its cycle calls are in the
//     database, and with the database's program start and end around it it is detected as its
//     profile. The goldens were rendered by the P3.4 engine with the P3.8 formula evaluator; this
//     file renders them again and compares.

import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { resolveCodeDbs } from '$lib/core/codes/resolve';
import { lookupCode } from '$lib/core/codes/lookup';
import { compileProfile } from '$lib/core/profiles/compile';
import { detectResult, detectVariants } from '$lib/core/profiles/detect';
import { validateProfile } from '$lib/core/profiles/validate';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import { loadTemplates, PROGRAM_START_TEMPLATE_ID, templatesForMachine } from '$lib/core/templates/load';
import { renderTemplate, templateFields, validateTemplateValues } from '$lib/core/templates/engine';
import { initialValues } from '$lib/core/forms/values';
import type { CodeDb } from '$lib/core/codes/types';
import type { CompiledProfile } from '$lib/core/profiles/types';
import type { TemplateDef, TemplateProblem } from '$lib/core/templates/types';
import type { LineState } from '$lib/core/nc/types';

const GOLDEN_DIR = fileURLToPath(new URL('../../../../tests/fixtures/templates/', import.meta.url));

const PROFILES: CompiledProfile[] = BUILTIN_PROFILE_JSON.map((raw) => {
  const checked = validateProfile(raw);
  if (!checked.ok) throw new Error(`a built-in profile does not validate: ${checked.errors.join('; ')}`);
  return compileProfile(checked.profile);
});
const profile = (id: string): CompiledProfile => {
  const found = PROFILES.find((cp) => cp.profile.id === id);
  if (!found) throw new Error(`no profile ${id}`);
  return found;
};

const PROBLEMS: string[] = [];
const DBS: Record<string, CodeDb> = resolveCodeDbs(BUILTIN_CODE_DB_JSON, (dialect, p) => PROBLEMS.push(`${dialect} ${p.path}: ${p.message}`));
const FILES = BUILTIN_CODE_DB_JSON as Record<string, { templates?: unknown[]; codes: { code: string; blocks?: unknown }[] }>;

/** The templates a file writes itself (not the ones it inherits), as the loader reads them. */
function ownTemplates(db: string): TemplateDef[] {
  return loadTemplates(FILES[db].templates);
}

/** Which database a profile reads, by machine-type and G-code system. */
const PROFILE_DBS: { profile: string; db: string }[] = [
  { profile: 'fanuc-gcode', db: 'fanuc' },
  { profile: 'haas', db: 'haas' },
  { profile: 'mazak', db: 'mazak' },
  { profile: 'brother', db: 'brother' },
  { profile: 'fanuc-lathe', db: 'fanuc-lathe' },
  { profile: 'fanuc-lathe', db: 'fanuc-lathe-b' },
  { profile: 'mazak-t', db: 'mazak-t' },
  { profile: 'heidenhain-klartext', db: 'heidenhain' },
  { profile: 'okuma-osp', db: 'okuma' },
  { profile: 'okuma-osp-mill', db: 'okuma-mill' },
  { profile: 'sinumerik', db: 'sinumerik' },
  { profile: 'sinumerik-mill', db: 'sinumerik-mill' },
  { profile: 'fagor-8065', db: 'fagor-8065' },
  { profile: 'heidenhain-iso', db: 'heidenhain-iso' },
];

/**
 * 5h-06: databases with templates for cycles only, no Program start and end, with the reason. Their
 * cycle templates write the form a page prints and say what is not confirmed: Fagor the words of the
 * CNC 8070, Heidenhain DIN/ISO the one-line form of the TNC 426/430 (a newer control may write the
 * definition over several lines, and no page shows that file).
 */
const CYCLES_ONLY: Record<string, string> = {
  'fagor-8065': 'no page shows a whole program of the 8065 as a CAM system writes it',
  'heidenhain-iso': 'no page settles how a newer control writes the lines behind the program start',
};

/** Profiles that read a database's own templates through a child database (`extends`): the goldens of these templates may render with them. */
const THROUGH_CHILD: Record<string, string[]> = { sinumerik: ['sinumerik-mill'] };

/**
 * D7.2, D7.3. Templates of a Fanuc child whose lines a Fanuc control writes the same way. A program made of
 * them holds nothing only the child's control writes, so it rightly opens as Fanuc (the child is picked
 * on a marker alone). Every other template of these has a marker line and must open as its own dialect.
 */
const READ_AS_PARENT: Record<string, { parent: string; templates: string[] }> = {
  // Brother: only the tool changes (`G100`) and the three tapping forms (`G77`, `G78` without F) hold a marker line.
  brother: {
    parent: 'fanuc-gcode',
    templates: [
      'boring', 'boring-dwell', 'boring-spindle-stop', 'chip-break-drill', 'circle-mill', 'drill', 'drill-dwell',
      'drill-slow-ends', 'fine-boring', 'high-accuracy', 'hole-circle', 'hole-grid', 'hole-line', 'local-call',
      'peck-drill', 'peck-drill-decreasing', 'program-end', 'program-start', 'rotation', 'set-work-offset',
      'set-work-offset-extended', 'subprogram-call', 'tilted-plane', 'tool-end',
    ],
  },
  haas: {
    parent: 'fanuc-gcode',
    templates: [
      'ask-operator', 'back-boring', 'boring', 'boring-dwell', 'boring-spindle-stop', 'chip-break-drill',
      'chip-break-drill-retract', 'circle-mill', 'drill', 'drill-dwell', 'fine-boring', 'local-shift',
      'look-ahead-limit', 'mirror', 'peck-drill', 'peck-drill-decreasing', 'program-end', 'program-start',
      'scaling', 'set-work-offset', 'subprogram-call', 'tapping', 'tapping-angle', 'tapping-left', 'tool-change',
    ],
  },
  mazak: {
    parent: 'fanuc-gcode',
    templates: [
      'back-spot-face', 'boring', 'boring-dwell', 'boring-spindle-stop', 'chip-break-drill', 'drill', 'drill-dwell',
      'dynamic-offset', 'empty-spindle', 'fine-boring', 'geometry-compensation', 'helix-turns', 'high-speed-mode',
      'hole-arc', 'hole-chamfer', 'hole-grid', 'hole-line', 'length-offset', 'local-shift', 'machining-quality',
      'measure-tool-length', 'next-program', 'peck-drill', 'program-start', 'spindle-speed-limits',
      'subprogram-call', 'subprogram-call-name', 'subprogram-call-part', 'tapping', 'tapping-left',
      'tapping-synchronous', 'tilted-plane', 'tilted-plane-rpy', 'tool-change', 'tool-tip-rotary',
      'tool-tip-vector',
    ],
  },
  'mazak-t': {
    // Only the tool change of the upper turret (`T001T000M6`) holds a marker line; `G109` of the
    // two turrets stands in the G code list of series M as well.
    parent: 'fanuc-lathe',
    templates: [
      'face-boring', 'face-drill', 'face-grooving', 'face-passes', 'face-tapping', 'grooving', 'polar', 'side-boring',
      'side-drill', 'side-tapping', 'single-passes', 'subprogram-call', 'thread-pass', 'threading', 'threading-passes',
      'tool-end', 'tool-start-lower', 'two-turrets',
    ],
  },
};

/** The detection weight of a marker: a line only that control writes. */
const MARKER = 8;

/** The parent of a child database, whose templates the child keeps where it writes none of its own. */
const PARENT: Record<string, string> = { 'fanuc-lathe-b': 'fanuc-lathe', haas: 'fanuc', mazak: 'fanuc', 'mazak-t': 'fanuc-lathe', brother: 'fanuc', 'sinumerik-mill': 'sinumerik' };

/** Databases read by profiles of both machine types, and the templates there that serve both. */
const SHARED: Record<string, string[]> = {
  fanuc: [],
  'fanuc-lathe': [],
  'fanuc-lathe-b': [],
  'mazak-t': [],
  sinumerik: ['program-end'],
  'sinumerik-mill': [],
};

interface Golden {
  $format: 1;
  codes: string;
  profile: string;
  template: string;
  values: Record<string, string>;
  env: { prevBlockNumber: number | null; numbered: boolean; sys: { date: string; time: string; file: string; stem: string } };
  expected: string;
}

function golden(db: string, id: string): Golden {
  return JSON.parse(readFileSync(join(GOLDEN_DIR, db, `${id}.json`), 'utf8')) as Golden;
}

/** Every golden on disk, by database. */
const GOLDENS: { db: string; id: string }[] = readdirSync(GOLDEN_DIR, { withFileTypes: true })
  .filter((d) => d.isDirectory())
  .flatMap((d) => readdirSync(join(GOLDEN_DIR, d.name)).filter((f) => f.endsWith('.json')).map((f) => ({ db: d.name, id: f.slice(0, -5) })));

/** The template of a golden, from the resolved database (where it is rendered from). */
function templateOf(db: string, id: string): TemplateDef {
  const t = (DBS[db].templates ?? []).find((x) => x.id === id);
  if (!t) throw new Error(`no template ${id} in ${db}`);
  return t;
}

/** The values a golden renders with: the template's defaults, then the golden's own. */
function valuesOf(t: TemplateDef, g: Golden): Record<string, string> {
  const values: Record<string, string> = {};
  for (const p of t.params ?? []) if (p.default !== undefined) values[p.id] = String(p.default);
  return { ...values, ...g.values };
}

function tokens(text: string, cp: CompiledProfile) {
  let state: LineState | undefined;
  return text.split('\n').map((line, n) => {
    const r = tokenizeLine(line, cp, state);
    state = r.state;
    return { line: n + 1, text: line, tokens: r.tokens };
  });
}

describe('the built-in templates load', () => {
  it('every database resolves and loads without a problem', () => {
    expect(PROBLEMS).toEqual([]);
  });

  it('every database has templates; only Heidenhain DIN/ISO and Fagor have them for cycles alone', () => {
    expect(Object.keys(FILES).filter((db) => (DBS[db].templates ?? []).length === 0)).toEqual([]);
    const cyclesOnly = Object.keys(FILES).filter((db) => !(DBS[db].templates ?? []).some((t) => t.id === PROGRAM_START_TEMPLATE_ID || t.id === 'program-end'));
    expect(cyclesOnly).toEqual(Object.keys(CYCLES_ONLY));
    // Each of them says in its text what is not confirmed.
    for (const db of cyclesOnly) for (const t of ownTemplates(db)) expect(t.description, `${db}/${t.id}`).toMatch(/not confirmed/);
  });

  it.each(Object.keys(FILES))('%s: every template of the file passes the loader as it is', (db) => {
    const problems: TemplateProblem[] = [];
    const loaded = loadTemplates(FILES[db].templates, (p) => problems.push(p));
    expect(problems).toEqual([]);
    expect(loaded.length).toBe((FILES[db].templates ?? []).length);
    expect(loaded.length).toBeGreaterThan(0);
  });

  it.each(PROFILE_DBS.filter(({ db }) => !(db in CYCLES_ONLY)))('$profile reading $db sees program-start and program-end', ({ profile: id, db }) => {
    const seen = templatesForMachine(DBS[db].templates, profile(id).profile.machineType).map((t) => t.id);
    expect(seen).toContain(PROGRAM_START_TEMPLATE_ID);
    expect(seen).toContain('program-end');
    // Ids are unique in what a document sees.
    expect(new Set(seen).size).toBe(seen.length);
  });

  it('every built-in template is marked "review pending" (owner decision of 2026-10-09: the owner reviews later)', () => {
    for (const db of Object.keys(FILES)) {
      for (const t of ownTemplates(db)) expect(`${db}/${t.id}: ${t.review}`).toBe(`${db}/${t.id}: pending`);
    }
  });

  it.each(Object.keys(SHARED))('%s: read by both machine types, so every template names its machine type', (db) => {
    const unmarked = ownTemplates(db).filter((t) => t.machineType === undefined).map((t) => t.id);
    expect(unmarked).toEqual(SHARED[db]);
  });

  it('fanuc holds only mill templates, the lathe files only lathe templates', () => {
    expect(new Set(ownTemplates('fanuc').map((t) => t.machineType))).toEqual(new Set(['mill']));
    expect(new Set(ownTemplates('fanuc-lathe').map((t) => t.machineType))).toEqual(new Set(['lathe']));
    expect(new Set(ownTemplates('fanuc-lathe-b').map((t) => t.machineType))).toEqual(new Set(['lathe']));
  });

  it('system B overrides only the templates where it differs (AD-17)', () => {
    expect(ownTemplates('fanuc-lathe-b').map((t) => t.id)).toEqual([
      'program-start', 'tool-start', 'single-passes', 'face-passes', 'threading-passes', 'thread-pass', 'face-drill', 'face-tapping', 'side-drill',
      'side-tapping', 'face-boring', 'side-boring', 'polar', 'cylindrical',
    ]);
    const a = templatesForMachine(DBS['fanuc-lathe'].templates, 'lathe').map((t) => t.id);
    const b = templatesForMachine(DBS['fanuc-lathe-b'].templates, 'lathe').map((t) => t.id);
    expect(b).toEqual(a);
  });

  it('the Sinumerik milling profile gets a milling set beside the turning set', () => {
    const mill = templatesForMachine(DBS['sinumerik-mill'].templates, 'mill').map((t) => t.id);
    const lathe = templatesForMachine(DBS.sinumerik.templates, 'lathe').map((t) => t.id);
    expect(mill).toEqual([
      'program-start', 'tool-change', 'drill', 'drill-dwell', 'peck-drill', 'ream', 'bore', 'bore-dwell', 'tapping', 'tapping-chuck', 'hole-row', 'hole-circle',
      'hole-grid', 'rectangular-pocket', 'circular-pocket', 'face-milling', 'slot', 'circular-slots', 'long-hole', 'rectangular-spigot', 'circular-spigot',
      'polygon-spigot', 'path-milling', 'engraving', 'contour-predrill', 'contour-pocket', 'open-slot', 'thread-milling', 'swivel-plane', 'offset-rotation', 'program-end',
    ]);
    expect(lathe).toEqual(['program-start', 'tool-start', 'stock-removal', 'grooving', 'part-off', 'groove', 'shoulder', 'contour-turning', 'threading', 'thread-cutting', 'tool-end', 'program-end']);
  });

  it('T156: each Siemens profile reads its own code set, and the milling set replaces only the Program start', () => {
    expect(profile('sinumerik').profile.codes).toBe('sinumerik');
    expect(profile('sinumerik-mill').profile.codes).toBe('sinumerik-mill');
    expect(ownTemplates('sinumerik-mill').map((t) => `${t.id}:${t.machineType}`)).toEqual(['program-start:mill']);
    expect(FILES['sinumerik-mill'].codes).toEqual([]);
    // The codes are the turning set's, entry for entry.
    expect(DBS['sinumerik-mill'].codes).toEqual(DBS.sinumerik.codes);
    // A milling program that names the turning set gets no Program start rather than the turning one.
    expect(templatesForMachine(DBS.sinumerik.templates, 'mill').map((t) => t.id)).not.toContain('program-start');
  });
});

describe('two-block cycles (AD-39)', () => {
  const TWO_BLOCKS: Record<string, string[]> = {
    'fanuc-lathe': ['G71', 'G72', 'G73', 'G74', 'G75', 'G76'],
    'mazak-t': ['G71', 'G72', 'G73', 'G74', 'G75', 'G76'],
  };

  it.each(Object.keys(FILES))('%s: blocks: 2 stands exactly on the cycles written in two blocks', (db) => {
    const flagged = FILES[db].codes.filter((e) => e.blocks !== undefined).map((e) => `${e.code}=${String(e.blocks)}`);
    expect(flagged).toEqual((TWO_BLOCKS[db] ?? []).map((code) => `${code}=2`));
  });

  it('the system-B database inherits the flags', () => {
    for (const code of TWO_BLOCKS['fanuc-lathe']) expect(lookupCode(DBS['fanuc-lathe-b'], code)?.blocks).toBe(2);
    expect(lookupCode(DBS['fanuc-lathe-b'], 'G70')?.blocks).toBeUndefined();
    expect(lookupCode(DBS.fanuc, 'G76')?.blocks).toBeUndefined();
  });
});

describe('the goldens', () => {
  it('there is one golden for every template a file writes, and none for anything else', () => {
    const expected = Object.keys(FILES).flatMap((db) => ownTemplates(db).map((t) => `${db}/${t.id}`)).sort();
    expect(GOLDENS.map((g) => `${g.db}/${g.id}`).sort()).toEqual(expected);
  });

  it.each(GOLDENS)('$db/$id: the golden names its template, a profile that reads it and only real parameters', ({ db, id }) => {
    const g = golden(db, id);
    expect(g.$format).toBe(1);
    expect(g.codes).toBe(db);
    expect(g.template).toBe(id);
    const t = templateOf(db, id);
    const reads = [...PROFILE_DBS.filter((p) => p.db === db).map((p) => p.profile), ...(THROUGH_CHILD[db] ?? [])];
    expect(reads).toContain(g.profile);
    expect(t.machineType === undefined || t.machineType === profile(g.profile).profile.machineType).toBe(true);
    const ids = new Set((t.params ?? []).map((p) => p.id));
    for (const key of Object.keys(g.values)) expect(ids.has(key)).toBe(true);
    // Every required parameter has a value: a default or the golden's.
    const values = valuesOf(t, g);
    for (const p of t.params ?? []) if (p.required) expect(values[p.id], `${db}/${id}: ${p.id}`).toBeDefined();
  });

  it.each(GOLDENS)('$db/$id: renders to the golden', ({ db, id }) => {
    const g = golden(db, id);
    const t = templateOf(db, id);
    const env = { cp: profile(g.profile), ...g.env };
    const r = renderTemplate(t, valuesOf(t, g), env);
    expect(r).toEqual(expect.objectContaining({ ok: true, text: g.expected }));
  });

  it.each(GOLDENS)('$db/$id: tokenizes without an unknown token, and its codes are in the database', ({ db, id }) => {
    const g = golden(db, id);
    const cp = profile(g.profile);
    const codes = DBS[db];
    const unknown: string[] = [];
    const missing: string[] = [];
    for (const { line, tokens: list } of tokens(g.expected, cp)) {
      for (const t of list) {
        // 5h-06: PATTERN DEF as the control writes it (892905-18 p. 75-78). The tokenizer does not end a word
        // at the closing bracket before 5d-71; take this line out with it.
        if (db === 'heidenhain' && id.startsWith('pattern-') && t.text === 'Z+0)') continue;
        if (t.kind === 'unknown') unknown.push(`${line}: ${t.text}`);
        // D7.7: M950 to M997 are a range of the two-turret preset of Mazak series T, not entries.
        if (db === 'mazak-t' && /^M9(?:[5-8]\d|9[0-7])$/.test(t.text)) continue;
        if (t.kind === 'word' && (t.address === 'G' || t.address === 'M') && !t.text.includes('=') && lookupCode(codes, t.text) === null) {
          missing.push(`${line}: ${t.text}`);
        }
        if (t.kind === 'call') {
          const name = t.text.slice(0, t.text.indexOf('(') < 0 ? undefined : t.text.indexOf('('));
          if (lookupCode(codes, name) === null) missing.push(`${line}: ${name}`);
        }
        // The keyword's name, as the hover looks it up: `GOTO9010` is the keyword `GOTO` with its target.
        if (t.kind === 'keyword' && cp.profile.id !== 'heidenhain-klartext' && lookupCode(codes, t.address ?? t.text) === null) missing.push(`${line}: ${t.text}`);
      }
    }
    expect(unknown).toEqual([]);
    expect(missing).toEqual([]);
  });

  /** The template a program of each database changes its first tool with, for the context below. */
  const FIRST_TOOL: Record<string, string> = {
    fanuc: 'tool-change',
    'fanuc-lathe': 'tool-start',
    'fanuc-lathe-b': 'tool-start',
    brother: 'tool-change',
    haas: 'tool-change',
    heidenhain: 'tool-call',
    mazak: 'tool-change',
    'mazak-t': 'tool-start',
    okuma: 'tool-start',
    'okuma-mill': 'tool-change',
    sinumerik: 'tool-start',
    'sinumerik-mill': 'tool-change',
  };

  /** A program around a Fagor cycle: the name line, the tool with its offset, a local variable. */
  const FAGOR_PROGRAM = ['%PART', 'N10 #TIME [1]', 'N20 T1 D1 M6', 'N30 G0 G90 X0 Y0 Z50 S1000 M3'];

  it.each(Object.keys(READ_AS_PARENT))('%s: the templates read as the parent are exactly those without a marker line', (db) => {
    const markers = profile(db).re.detectContent.filter((rule) => rule.weight === MARKER);
    expect(markers.length).toBeGreaterThan(0);
    const unmarked = ownTemplates(db)
      .map((t) => t.id)
      .filter((id) => !golden(db, id).expected.split('\n').some((line) => markers.some((rule) => rule.re.test(line))));
    expect(unmarked.sort()).toEqual([...READ_AS_PARENT[db].templates].sort());
  });

  it.each(GOLDENS.filter(({ db }) => !(db in CYCLES_ONLY)))('$db/$id: in a program made of its database\'s templates, it is detected as its profile', ({ db, id }) => {
    const g = golden(db, id);
    // A child set takes what it does not write from its parent (system B its program end from A,
    // the Sinumerik milling set everything but its program start); a Sinumerik milling template
    // written in the turning set stands in a program made of the milling set.
    const set = g.profile === 'sinumerik-mill' ? 'sinumerik-mill' : db;
    const own = (d: string, template: string) => (FILES[d].templates ?? []).some((t) => (t as { id: string }).id === template);
    const from = (template: string) => golden(own(set, template) ? set : PARENT[set], template).expected;
    const start = from('program-start');
    let tool = from(FIRST_TOOL[set]);
    if (id === FIRST_TOOL[set]) tool = '';
    const body = id === 'program-start' || id === 'program-end' ? '' : g.expected;
    const program = (parts: string[]) => detectResult(PROFILES, null, parts.filter((part) => part !== '').join('\n'), 'none').id;
    const listed = READ_AS_PARENT[set]?.templates.includes(id) === true;
    // D7.3: where the tool change is a marker line itself (Brother's `G100`), it decides every program
    // made of the set, so a template of the list is read as the parent only where that change is too.
    const changeListed = READ_AS_PARENT[set]?.templates.includes(FIRST_TOOL[set]) === true;
    expect(program([start, tool, body, from('program-end')])).toBe(listed && changeListed ? READ_AS_PARENT[set].parent : g.profile);
  });

  it('5h-06: a cycle alone is recognised for Heidenhain DIN/ISO; the Fagor lines need a program around them', () => {
    const id = (lines: string[]) => detectResult(PROFILES, null, lines.join('\n'), 'none').id;
    for (const g of GOLDENS.filter((x) => x.db === 'heidenhain-iso')) expect(id([golden(g.db, g.id).expected]), g.id).toBe('heidenhain-iso');
    // `G98 X… Y…` and `G81 Z… I…` hold nothing only a Fagor writes; the tool block with its offset does.
    for (const g of GOLDENS.filter((x) => x.db === 'fagor-8065')) expect(id([...FAGOR_PROGRAM, golden(g.db, g.id).expected, 'N900 M30']), g.id).toBe('fagor-8065');
  });
});

describe('the tool start of the Fanuc lathe (X9t)', () => {
  it('system A clamps the speed with G50 S, system B with G92 S; the rest is the same', () => {
    const a = golden('fanuc-lathe', 'tool-start').expected.split('\n');
    const b = golden('fanuc-lathe-b', 'tool-start').expected.split('\n');
    expect(a[0]).toMatch(/^N\d+ G50 S\d+$/);
    expect(b[0]).toMatch(/^N\d+ G92 S\d+$/);
    expect(a.slice(1)).toEqual(b.slice(1));
    expect(a[1]).toMatch(/^N\d+ T\d{4} \(.+\)$/);
    expect(a[2]).toMatch(/^N\d+ G96 S\d+ M[34]$/);
    expect(a[3]).toMatch(/^N\d+ G0 X[\d.]+ Z-?[\d.]+ M8$/);
  });

  it('each system detects as its own G-code system', () => {
    const cp = profile('fanuc-lathe');
    const text = (db: string) => `${golden(db, 'program-start').expected}\n${golden(db, 'tool-start').expected}`;
    expect(detectVariants(cp, text('fanuc-lathe')).gcodeSystem?.value).toBe('A');
    expect(detectVariants(cp, text('fanuc-lathe-b')).gcodeSystem?.value).toBe('B');
  });
});

// ---------------------------------------------------------------------------------------------
// P3b fix NC (plan §7 #253 ff.): what the content writes, checked against the manuals' rules
// ---------------------------------------------------------------------------------------------

describe('P3b fix NC: the content', () => {
  const SYS = { date: '2026-10-09', time: '12:00', file: 'PART1.nc', stem: 'PART1' };
  const defaults = (t: TemplateDef): Record<string, string> => {
    const values: Record<string, string> = {};
    for (const p of t.params ?? []) if (p.default !== undefined) values[p.id] = String(p.default);
    return values;
  };
  const rendered = (t: TemplateDef, profileId: string, values: Record<string, string> = defaults(t)): string => {
    const r = renderTemplate(t, values, { cp: profile(profileId), prevBlockNumber: 100, numbered: true, sys: SYS });
    if (!r.ok) throw new Error(`${t.id}: ${JSON.stringify(r.errors)}`);
    return r.text;
  };
  const allLabels = (db: string): { where: string; label: string }[] => {
    const out: { where: string; label: string }[] = [];
    for (const e of DBS[db].codes) for (const p of e.params ?? []) out.push({ where: `${db} ${e.code} ${p.address}`, label: `${p.label ?? ''}` });
    for (const t of DBS[db].templates ?? []) {
      out.push({ where: `${db}/${t.id}`, label: t.description ?? '' });
      for (const p of t.params ?? []) out.push({ where: `${db}/${t.id} ${p.id}`, label: `${p.label} ${p.help ?? ''}` });
    }
    return out;
  };

  it('NC-03, T156: each Siemens profile has its own Program start, which needs no choice of machining', () => {
    const startOf = (id: string): TemplateDef => {
      const cp = profile(id);
      const t = templatesForMachine(DBS[cp.profile.codes].templates, cp.profile.machineType).find((x) => x.id === 'program-start');
      if (!t) throw new Error(`no program-start for ${id}`);
      return t;
    };
    for (const id of ['sinumerik', 'sinumerik-mill']) {
      const t = startOf(id);
      expect((t.params ?? []).map((p) => p.id), id).toEqual(['title', 'units', 'offset']);
      expect(validateTemplateValues(t, initialValues(templateFields(t)), profile(id)), id).toEqual({});
    }
    const lathe = rendered(startOf('sinumerik'), 'sinumerik');
    expect(lathe.split('\n')[1]).toBe('N110 G18 G90 G95 DIAMON G71');
    const mill = rendered(startOf('sinumerik-mill'), 'sinumerik-mill');
    expect(mill.split('\n')[1]).toBe('N110 G17 G90 G94 G40 G71');
    expect(mill).not.toMatch(/\bG18\b|\bG95\b|DIAMON/);
  });

  it('NC-04: every Sinumerik drilling template programs F before MCALL, and nothing between MCALL and its end calls the cycle at once', () => {
    // CYCLE85 is left out: both its feeds are its own arguments, so its template needs no F.
    const drilling = (DBS.sinumerik.templates ?? []).filter((t) => /CYCLE8[1236-9]\(/.test(t.body));
    expect(drilling.map((t) => t.id)).toEqual(['drill', 'drill-dwell', 'peck-drill', 'bore', 'bore-dwell', 'hole-row', 'hole-circle', 'hole-grid']);
    for (const t of drilling) {
      const lines = rendered(t, 'sinumerik-mill').split('\n');
      const open = lines.findIndex((l) => /\bMCALL\s+CYCLE8/.test(l));
      const close = lines.findIndex((l, i) => i > open && /\bMCALL\s*$/.test(l));
      expect(open, t.id).toBeGreaterThanOrEqual(0);
      expect(close, t.id).toBeGreaterThan(open);
      expect(lines.slice(0, open).some((l) => /(^|\s)F\d/.test(l)), `${t.id}: F before MCALL`).toBe(true);
      for (const line of lines.slice(open + 1, close)) {
        const words = line.replace(/^N\d+\s*/, '').trim().split(/\s+/);
        expect(words.every((w) => /^[SF]/.test(w)), `${t.id}: ${line}`).toBe(false);
        expect(words.every((w) => /^G0*[01]$/.test(w)), `${t.id}: ${line}`).toBe(false);
      }
    }
  });

  // 5h-06: the argument lists of the 840D sl manual SW 4.94 (2020), chapter 3.26.
  const SINUMERIK_NEW = [
    'groove', 'shoulder', 'contour-turning', 'bore-dwell', 'hole-grid', 'slot', 'circular-slots', 'long-hole', 'rectangular-spigot',
    'circular-spigot', 'polygon-spigot', 'path-milling', 'thread-milling',
  ];
  const onLathe = ['groove', 'shoulder', 'contour-turning'];
  const sinumerik = (id: string, values: Record<string, string> = {}): string => {
    const t = templateOf('sinumerik', id);
    return rendered(t, onLathe.includes(id) ? 'sinumerik' : 'sinumerik-mill', { ...defaults(t), ...values });
  };
  /** The arguments of the last call of `cycle` in `text`, by the name the code entry gives their place. */
  const argumentsOf = (text: string, cycle: string): Record<string, string> => {
    const args = text.split('\n').map((l) => new RegExp(`${cycle}\\((.*)\\)$`).exec(l)?.[1]).filter((a) => a !== undefined).at(-1)?.split(',') ?? [];
    const params = lookupCode(DBS.sinumerik, cycle)?.params ?? [];
    expect(args.length, cycle).toBeLessThanOrEqual(params.length);
    return Object.fromEntries(args.map((a, i) => [params[i].address, a]));
  };

  it('5h-06: every new Sinumerik cycle call has as many arguments as its form, or ends where an older control ends', () => {
    // CYCLE952 stops after _AMODE (the last three belong to channels), CYCLE801 after the seven
    // arguments the 2004 manual has too, CYCLE62 after the kind of name.
    const SHORTER: Record<string, number> = { CYCLE952: 31, CYCLE801: 7, CYCLE62: 2, CYCLE81: 4 };
    const calls: string[] = [];
    for (const id of SINUMERIK_NEW) {
      for (const m of sinumerik(id).matchAll(/\b([A-Z]+\d*)\((.*)\)$/gm)) {
        const params = lookupCode(DBS.sinumerik, m[1])?.params ?? [];
        expect(m[2].split(',').length, `${id}: ${m[1]}`).toBe(SHORTER[m[1]] ?? params.length);
        calls.push(m[1]);
      }
    }
    expect([...new Set(calls)].sort()).toEqual([
      'CYCLE62', 'CYCLE70', 'CYCLE72', 'CYCLE76', 'CYCLE77', 'CYCLE79', 'CYCLE801', 'CYCLE81', 'CYCLE89', 'CYCLE930',
      'CYCLE951', 'CYCLE952', 'LONGHOLE', 'SLOT1', 'SLOT2',
    ]);
  });

  it('5h-06: each value of the form lands in the place its cycle reads it from', () => {
    // A value nothing else in the call has, in every numeric field; the names on the right are
    // the manual's names of the arguments.
    const PLACES: Record<string, [string, Record<string, string>]> = {
      groove: ['CYCLE930', { spd: '_SPD', spl: '_SPL', widg: '_WIDG', diag: '_DIAG', idep1: '_IDEP1', fal: '_FAL', sdis: '_SDIS', ff1: '_FF1' }],
      shoulder: ['CYCLE951', { spd: '_SPD', spl: '_SPL', mid: '_MID', falx: '_FALX', falz: '_FALZ', sdis: '_SDIS', ff1: '_FF1' }],
      'contour-turning': ['CYCLE952', { f: '_F', fr: '_FR', ux: '_UX', uz: '_UZ', xd: '_XD', zd: '_ZD', sc: '_SC' }],
      'bore-dwell': ['CYCLE89', { rtp: 'RTP', rfp: 'RFP', sdis: 'SDIS', dp: 'DP', dtb: 'DTB' }],
      'hole-grid': ['CYCLE801', { spca: '_SPCA', spco: '_SPCO', sta: '_STA', dis1: '_DIS1', dis2: '_DIS2', num1: '_NUM1', num2: '_NUM2' }],
      slot: ['SLOT1', { rtp: 'RTP', rfp: 'RFP', sdis: 'SDIS', dp: '_DP', leng: 'LENG', wid: 'WID', cpa: '_CPA', cpo: '_CPO', sta1: 'STA1', ffd: 'FFD', ffp1: 'FFP1', mid: '_MID', fal: '_FAL', fald: '_FALD', sta2: '_STA2', dp1: '_DP1' }],
      'circular-slots': ['SLOT2', { rtp: 'RTP', rfp: 'RFP', sdis: 'SDIS', dp: '_DP', num: 'NUM', afsl: 'AFSL', wid: 'WID', cpa: '_CPA', cpo: '_CPO', rad: 'RAD', sta1: 'STA1', inda: 'INDA', ffd: 'FFD', ffp1: 'FFP1', mid: '_MID', fal: '_FAL' }],
      'long-hole': ['LONGHOLE', { rtp: 'RTP', rfp: '_RFP', sdis: 'SDIS', dp: '_DP', leng: 'LENG', cpa: '_CPA', cpo: '_CPO', sta1: 'STA1', ffd: 'FFD', ffp1: 'FFP1', mid: 'MID' }],
      'rectangular-spigot': ['CYCLE76', { rtp: '_RTP', rfp: '_RFP', sdis: '_SDIS', dp: '_DP', leng: '_LENG', wid: '_WID', crad: '_CRAD', pa: '_PA', po: '_PO', sta: '_STA', mid: '_MID', fal: '_FAL', fald: '_FALD', ffp1: '_FFP1', ffd: '_FFD', ap1: '_AP1', ap2: '_AP2' }],
      'circular-spigot': ['CYCLE77', { rtp: '_RTP', rfp: '_RFP', sdis: '_SDIS', dp: '_DP', cdiam: '_CDIAM', pa: '_PA', po: '_PO', mid: '_MID', fal: '_FAL', fald: '_FALD', ffp1: '_FFP1', ffd: '_FFD', ap1: '_AP1' }],
      'polygon-spigot': ['CYCLE79', { rtp: '_RTP', rfp: '_RFP', sdis: '_SDIS', dp: '_DP', num: '_NUM', swl: '_SWL', pa: '_PA', po: '_PO', sta: '_STA', rc: '_RC', ap1: '_AP1', mida: '_MIDA', mid: '_MID', fal: '_FAL', fald: '_FALD', ffp1: '_FFP1' }],
      'path-milling': ['CYCLE72', { rtp: '_RTP', rfp: '_RFP', sdis: '_SDIS', dp: '_DP', mid: '_MID', fal: '_FAL', fald: '_FALD', ffp1: '_FFP1', ffd: '_FFD', lp1: '_LP1', lp2: '_LP2' }],
      'thread-milling': ['CYCLE70', { rtp: '_RTP', rfp: '_RFP', sdis: '_SDIS', dp: '_DP', diath: '_DIATH', h1: '_H1', fal: '_FAL', pit: '_PIT', nt: '_NT', mid: '_MID', ffr: '_FFR', pa: '_PA', po: '_PO' }],
    };
    expect(Object.keys(PLACES)).toEqual(SINUMERIK_NEW);
    for (const [id, [cycle, places]] of Object.entries(PLACES)) {
      const args = argumentsOf(sinumerik(id, Object.fromEntries(Object.keys(places).map((field, i) => [field, String(31 + i)]))), cycle);
      Object.entries(places).forEach(([field, address], i) => expect(args[address], `${id} ${field}`).toBe(String(31 + i)));
    }
    // One depth of cut in three places, and the end of the shoulder written twice.
    const depth = argumentsOf(sinumerik('contour-turning', { d: '1.7' }), 'CYCLE952');
    expect([depth._D, depth._DX, depth._DZ]).toEqual(['1.7', '1.7', '1.7']);
    const end = argumentsOf(sinumerik('shoulder', { epd: '41', epl: '-31' }), 'CYCLE951');
    expect([end._EPD, end._EPL, end._ZPD, end._ZPL]).toEqual(['41', '-31', '41', '-31']);
  });

  it('5h-06: the digits the machine reads, choice by choice', () => {
    const at = (id: string, values: Record<string, string>, cycle: string, address: string) => argumentsOf(sinumerik(id, values), cycle)[address];
    // The groove: hundreds 5 towards minus Z, 1 towards plus Z; tens 1 rough, 2 finish, 3 both.
    expect(at('groove', {}, 'CYCLE930', '_VARI')).toBe('530');
    expect(at('groove', { side: '1', kind: '2' }, 'CYCLE930', '_VARI')).toBe('120');
    expect(at('groove', {}, 'CYCLE930', '_AMODE')).toBe('10');
    expect(['11', '12', '21', '22'].map((vari) => at('shoulder', { vari }, 'CYCLE951', '_VARI'))).toEqual(['11', '12', '21', '22']);
    expect(at('contour-turning', {}, 'CYCLE952', '_VARI')).toBe('2301311');
    expect(at('contour-turning', { relief: '1', kind: '2' }, 'CYCLE952', '_VARI')).toBe('1301321');
    expect(['_BL', '_DMODE', '_AMODE'].map((a) => at('contour-turning', {}, 'CYCLE952', a))).toEqual(['1', '10', '1100001']);
    // Without the thousands digit 1 of _DMODE the slots are read as on the older controls.
    for (const [id, cycle] of [['slot', 'SLOT1'], ['circular-slots', 'SLOT2'], ['long-hole', 'LONGHOLE']]) {
      expect([at(id, {}, cycle, '_DMODE'), at(id, {}, cycle, '_AMODE')], id).toEqual(['1000', '2']);
    }
    expect(at('circular-slots', {}, 'SLOT2', 'VARI')).toBe('1000');
    expect(at('circular-slots', { layout: '2', between: '1', kind: '3' }, 'SLOT2', 'VARI')).toBe('2013');
    // CYCLE72 takes the contour of the CYCLE62 in front, and lifts to the safety distance (hundreds 1).
    expect([at('path-milling', {}, 'CYCLE72', '_DMODE'), at('path-milling', {}, 'CYCLE72', '_VARI')]).toEqual(['1000', '101']);
    expect(at('path-milling', { kind: '102' }, 'CYCLE72', '_VARI')).toBe('102');
    // Formulas.
    expect(at('polygon-spigot', {}, 'CYCLE79', '_VARI')).toBe('1');
    expect(at('polygon-spigot', { size: '1', kind: '3' }, 'CYCLE79', '_VARI')).toBe('13');
    expect(at('thread-milling', {}, 'CYCLE70', '_VARI')).toBe('21');
    expect(at('thread-milling', { hand: '1', way: '1', kind: '2' }, 'CYCLE70', '_VARI')).toBe('112');
  });

  it('5h-06: the texts of the new Sinumerik forms say what the cycle needs around it', () => {
    const text = (id: string) => templateOf('sinumerik', id).description;
    const help = (id: string, field: string) => templateOf('sinumerik', id).params?.find((p) => p.id === field)?.help;
    // Under MCALL the pattern gives the place, so the call itself has to stand at 0, 0 (milling manual 2013, p. 299-300, 361).
    for (const id of ['slot', 'long-hole']) expect(text(id), id).toMatch(/For several slots leave the reference point at 0 and 0, write MCALL before the cycle, a position pattern after it, and MCALL alone at the end\./);
    // More arguments than an older cycle has: alarm 12340.
    for (const id of ['slot', 'long-hole', 'circular-slots']) expect(text(id), id).toMatch(/Older 840D controls stop with an alarm or read this call in another way/);
    expect(text('circular-slots')).toMatch(/Half the slot width must not be more than its diameter; when roughing, half the width less the allowance\./);
    expect(text('rectangular-spigot')).toMatch(/this start point turns with the angle/);
    expect(help('thread-milling', 'nt')).toMatch(/The tool length counts to the lowest tooth\./);
    expect(templateOf('sinumerik', 'shoulder').params?.find((p) => p.id === 'mid')?.label).toBe('Largest depth of cut, per side; when facing, along Z');
  });

  it('5h-06: the new Sinumerik forms refuse what the control refuses', () => {
    const refused = (id: string, field: string, value: string) => {
      const t = templateOf('sinumerik', id);
      return validateTemplateValues(t, { ...defaults(t), [field]: value })[field]?.key;
    };
    for (const id of SINUMERIK_NEW) {
      const t = templateOf('sinumerik', id);
      for (const p of t.params ?? []) {
        // Alarm 61003, no feed in the cycle; 61610, no infeed; and a safety distance of 0.
        if (/^(f|fr|fz|ff1|ffd|ffp1|ffr|mid|mida|d|dxy|dz|sdis|sc|wid|leng|widg|pit)$/.test(p.id)) expect(refused(id, p.id, '0'), `${id} ${p.id}`).toBe('templates.value.belowMin');
        // A name of a file: letters, digits, _ and -.
        if (['con', 'prg', 'island'].includes(p.id)) {
          expect(refused(id, p.id, 'MY PART'), `${id} ${p.id}`).toBe('templates.value.charsetFileName');
          expect(refused(id, p.id, 'A"B'), `${id} ${p.id}`).toBe('templates.value.charsetFileName');
        }
      }
    }
    expect(refused('polygon-spigot', 'num', '0')).toBe('templates.value.belowMin');
    expect(refused('hole-grid', 'num1', '0')).toBe('templates.value.belowMin');
  });

  // 5h-32: 840D sl NC programming SW 4.94 (2020) p. 1045-1048, 1050-1054, 1118-1120.
  const POCKETS = ['contour-predrill', 'contour-pocket'];

  it('5h-32: engraving, contour pocket, predrilling and open slot write every argument, each value in its place', () => {
    const PLACES: Record<string, [string, number, Record<string, string>]> = {
      engraving: ['CYCLE60', 21, { text: '_TEXT', rtp: '_RTP', rfp: '_RFP', sdis: '_SDIS', dp: '_DP', pa: '_PA', po: '_PO', sta: '_STA', wid: '_WID', df: '_DF', ffd: '_FFD', ffp1: '_FFP1' }],
      'contour-predrill': ['CYCLE64', 17, { prg: '_PRG', rp: '_RP', z0: '_Z0', sc: '_SC', z1: '_Z1', f: '_F', dxy: '_DXY', uxy: '_UXY', uz: '_UZ', tr: '_TR', dr: '_DR' }],
      'contour-pocket': ['CYCLE63', 26, { prg: '_PRG', rp: '_RP', z0: '_Z0', sc: '_SC', z1: '_Z1', f: '_F', fz: '_FZ', dxy: '_DXY', dz: '_DZ', uxy: '_UXY', uz: '_UZ', er: '_ER', ep: '_EP', ew: '_EW' }],
      'open-slot': ['CYCLE899', 22, { rtp: '_RTP', rfp: '_RFP', sdis: '_SDIS', dp: '_DP', leng: '_LENG', wid: '_WID', pa: '_PA', po: '_PO', sta: '_STA', mid: '_MID', mida: '_MIDA', fal: '_FAL', fald: '_FALD', ffp1: '_FFP1' }],
    };
    for (const [id, [cycle, count, places]] of Object.entries(PLACES)) {
      const args = argumentsOf(sinumerik(id, Object.fromEntries(Object.keys(places).map((field, i) => [field, String(31 + i)]))), cycle);
      expect(Object.keys(args), id).toHaveLength(count);
      expect(lookupCode(DBS.sinumerik, cycle)?.params, id).toHaveLength(count);
      Object.entries(places).forEach(([field, address], i) => expect(args[address].replaceAll('"', ''), `${id} ${field}`).toBe(String(31 + i)));
    }
  });

  it('5h-32: the digits the machine reads, choice by choice', () => {
    const at = (id: string, values: Record<string, string>, cycle: string, ...addresses: string[]) => {
      const args = argumentsOf(sinumerik(id, values), cycle);
      return addresses.map((a) => args[a]);
    };
    // Straight line; both feeds follow G94 or G95; the depth is the absolute one.
    expect(at('engraving', {}, 'CYCLE60', '_VARI', '_CODEP', '_GMODE', '_DMODE', '_AMODE', '_DPR', '_CP1', '_CP2')).toEqual(['0', '1252', '100', '10', '2', '', '', '']);
    expect(at('engraving', { size: '100000', ref: '21000' }, 'CYCLE60', '_VARI')).toEqual(['121000']);
    // Tens of _DMODE: 1 drills, 2 centres. Lifts to the retraction plane.
    expect(at('contour-predrill', {}, 'CYCLE64', '_VARI', '_DMODE', '_AMODE')).toEqual(['0', '10', '0']);
    expect(at('contour-predrill', { tech: '20', cdir: '1' }, 'CYCLE64', '_DMODE', '_CDIR')).toEqual(['20', '1']);
    // Hundreds 1 of _DMODE: a pocket, no spigot, no rest material.
    expect(at('contour-pocket', {}, 'CYCLE63', '_VARI', '_DMODE', '_AMODE', '_TR', '_XS', '_YS')).toEqual(['11', '100', '0', '""', '0', '0']);
    for (const vari of ['21', '1', '13', '3', '14', '4']) expect(at('contour-pocket', { vari }, 'CYCLE63', '_VARI')).toEqual([vari]);
    expect(at('open-slot', {}, 'CYCLE899', '_VARI', '_GMODE', '_DMODE', '_AMODE', '_UMODE')).toEqual(['1001', '100', '0', '0', '0']);
    expect(at('open-slot', { vari: '2001', ref: '2100', cdir: '4' }, 'CYCLE899', '_VARI', '_GMODE', '_CDIR')).toEqual(['2001', '2100', '4']);
  });

  it('5h-32: predrilling names the same contours as the pocket, and an empty island writes no line', () => {
    for (const id of POCKETS) {
      expect(sinumerik(id).split('\n').map((l) => l.replace(/^N\d+ /, '')).slice(0, -1), id).toEqual(['CYCLE62("CONTOUR_1",0)']);
      expect(sinumerik(id, { con: 'POCKET', island: 'BOSS' }).split('\n').map((l) => l.replace(/^N\d+ /, '')).slice(0, -1), id).toEqual(['CYCLE62("POCKET",0)', 'CYCLE62("BOSS",0)']);
    }
    // The values that place the holes are the same in both forms, so holes and pocket fit without a change.
    const [holes, pocket] = POCKETS.map((id) => defaults(templateOf('sinumerik', id)));
    for (const field of ['con', 'rp', 'z0', 'sc', 'z1', 'dxy', 'uxy', 'uz', 'cdir']) expect(holes[field], field).toBe(pocket[field]);
    // Two programs the control writes: neither may replace the other, or the contour.
    expect(new Set([holes.prg, pocket.prg, holes.con]).size).toBe(3);
  });

  it('5h-32: the texts say what the cycle needs around it, and the forms refuse what cannot run', () => {
    const t = (id: string) => templateOf('sinumerik', id);
    const help = (id: string, field: string) => t(id).params?.find((p) => p.id === field)?.help;
    const refused = (id: string, field: string, value: string) => validateTemplateValues(t(id), { ...defaults(t(id)), [field]: value })[field]?.key;
    // No page says where the tool stands in X and Y behind these cycles.
    for (const id of ['engraving', ...POCKETS]) expect(t(id).description, id).toMatch(/After it write both X and Y, absolute, in the next move\.$/);
    expect(t('open-slot').description).toMatch(/write MCALL before the cycle, a position pattern after it, and MCALL alone at the end\. For one slot write both X and Y, absolute, in the next move\.$/);
    for (const id of POCKETS) {
      expect(help(id, 'con'), id).toMatch(/The contour must be closed\./);
      expect(help(id, 'prg'), id).toMatch(/overwrites a program that has the name already, so never write the name of a program you need, nor that of the main program or the contour\./);
      for (const field of ['con', 'prg', 'island']) expect(refused(id, field, 'MY PART'), `${id} ${field}`).toBe('templates.value.charsetFileName');
    }
    expect(help('engraving', 'text')).toMatch(/No double quotes/);
    expect(refused('engraving', 'text', 'A'.repeat(101))).toBe('templates.value.tooLong');
    for (const [id, fields] of Object.entries({ engraving: ['sdis', 'wid', 'ffp1', 'ffd'], 'contour-predrill': ['sc', 'f', 'dxy'], 'contour-pocket': ['sc', 'dz', 'dxy', 'f', 'fz', 'er', 'ep', 'ew'], 'open-slot': ['sdis', 'leng', 'wid', 'mid', 'mida', 'ffp1'] })) {
      for (const field of fields) expect(refused(id, field, '0'), `${id} ${field}`).toBe('templates.value.belowMin');
    }
  });

  // 5h-06: the pages are in docs/planning/reviews/templates.md.
  const klartext = (id: string, values: Record<string, string> = {}): string[] => {
    const t = templateOf('heidenhain', id);
    return rendered(t, 'heidenhain-klartext', { ...defaults(t), ...values }).split('\n').map((l) => l.replace(/^\d+ /, ''));
  };
  const KLARTEXT_NEW = [
    'rigid-tap-chip-break', 'circular-slot', 'rectangular-stud', 'circular-stud', 'face-milling-232', 'contour-pocket', 'engraving', 'pattern-row',
    'pattern-grid', 'pattern-full-circle', 'pattern-points', 'contour', 'tool-tip-control', 'tool-tip-control-m128', 'contour-subprogram', 'dwell',
    'tolerance', 'tolerance-off',
  ];

  it('5h-06: each value of a Klartext cycle form lands in the word it is named after', () => {
    for (const id of ['rigid-tap-chip-break', 'circular-slot', 'rectangular-stud', 'circular-stud', 'face-milling-232', 'engraving']) {
      const t = templateOf('heidenhain', id);
      for (const p of (t.params ?? []).filter((x) => /^q\d+$/.test(x.id))) {
        const value = p.type === 'choice' ? p.choices?.at(-1)?.value ?? '' : `${(p.max ?? 1) <= 0 ? '-' : ''}${(p.max ?? 99) < 2 ? '0.7' : '1'}`;
        const line = klartext(id, { [p.id]: value }).find((l) => l.trim().startsWith(`${p.id.toUpperCase()}=`));
        expect(line?.replace('=+', '='), `${id} ${p.id}`).toContain(`${p.id.toUpperCase()}=${value.replace(/^\+/, '')} ;`);
        expect(p.label.startsWith(`${p.id.toUpperCase()} `), `${id} ${p.id}: ${p.label}`).toBe(true);
      }
    }
  });

  it('5h-06: the words an older control does not know go with their line, and the ~ before them', () => {
    for (const [id, field, before] of [['circular-slot', 'q439', 'Q385=350 ;FINISHING FEED'], ['rectangular-stud', 'q437', 'Q370=1 ;PATH OVERLAP'], ['circular-stud', 'q376', 'Q370=1 ;PATH OVERLAP']]) {
      const full = klartext(id);
      const older = klartext(id, { [field]: '' });
      expect(full.at(-2)?.trim(), id).toMatch(new RegExp(`^${field.toUpperCase()}=-?\\d+ ;[A-Z ]+$`));
      expect(full.at(-3), id).toBe(`    ${before} ~`);
      expect(older, id).toEqual([...full.slice(0, -3), `    ${before}`, full.at(-1)]);
    }
  });

  it('5h-06: the contour closes, its arc is a quarter circle inside the corner, and the tool leaves from where it came', () => {
    const lines = klartext('contour', { x1: '5', y1: '-3', x2: '105', y2: '60', rc: '12' });
    const at = (n: number) => /X([-+\d.]+) Y([-+\d.]+)/.exec(lines[n])?.slice(1).map(Number);
    expect(lines[3]).toBe('APPR LCT X+5 Y-3 R10 RL F500');
    expect([at(8), at(9), lines[9]]).toEqual([[105, 9], [93, -3], 'CR X+93 Y-3 R12 DR-']);
    expect([at(10), at(11)]).toEqual([at(3), at(0)]);
    expect(lines.filter((l) => / R[LR]\b/.test(l)), 'the compensation is written once, in APPR').toHaveLength(1);
    expect(lines.at(-1)).toBe('L Z+100 R0 FMAX');
  });

  it('5h-06: the contour pocket runs 14, 20, 22, 23 and 24 in this order and calls the last three', () => {
    const lines = klartext('contour-pocket');
    expect(lines.filter((l) => !l.startsWith('    '))).toEqual([
      'CYCL DEF 14.0 CONTOUR', 'CYCL DEF 14.1 CONTOUR LABEL11', 'CYCL DEF 20 CONTOUR DATA ~', 'CYCL DEF 22 ROUGH-OUT ~', 'CYCL CALL',
      'CYCL DEF 23 FLOOR FINISHING ~', 'CYCL CALL', 'CYCL DEF 24 SIDE FINISHING ~', 'CYCL CALL',
    ]);
    expect(klartext('contour-pocket', { island: '12' })[1]).toBe('CYCL DEF 14.1 CONTOUR LABEL11/12');
    // The finishing takes the whole allowance off: Q14 stays 0, and Q3 is not 0.
    expect(lines).toContain('    Q14=+0 ;ALLOWANCE LEFT');
    // The label of the pocket and the label of its contour are the same without a change.
    expect(klartext('contour-subprogram')[0]).toBe('LBL 11');
  });

  it('5h-06: a contour for the contour cycles starts in the middle of a side, closes there and never moves Z', () => {
    const lines = klartext('contour-subprogram', { y1: '10', y2: '45' });
    expect([lines[1], lines.at(-2), lines.at(-1)]).toEqual(['L X+10 Y+27.5 RR', 'L X+10 Y+27.5', 'LBL 0']);
    expect(klartext('contour-subprogram', { comp: 'RL' })[1]).toMatch(/ RL$/);
    expect(lines.join('\n')).not.toMatch(/\bZ|\bF|\bM\d/);
    expect(klartext('contour-subprogram', { rr: '' }).filter((l) => l !== '').join('\n')).not.toMatch(/RND/);
    expect(klartext('contour-subprogram', { rr: '' })).toHaveLength(8);
  });

  it('5h-06: a pattern goes to the safe height, names its points and calls the cycle defined last', () => {
    const PATTERN: Record<string, string> = {
      'pattern-row': 'PATTERN DEF ROW1 (X+20 Y+20 D+15 NUM5 ROT+0 Z+0)',
      'pattern-grid': 'PATTERN DEF PAT1 (X+20 Y+20 DX+15 DY+12 NUMX4 NUMY3 ROT+0 ROTX+0 ROTY+0 Z+0)',
      'pattern-full-circle': 'PATTERN DEF CIRC1 (X+60 Y+50 D70 START+0 NUM6 Z+0)',
      'pattern-points': 'PATTERN DEF POS1 (X+20 Y+20 Z+0) POS2 (X+50 Y+35 Z+0) POS3 (X+80 Y+20 Z+0)',
    };
    for (const [id, points] of Object.entries(PATTERN)) {
      expect(klartext(id), id).toEqual(['L Z+100 R0 FMAX', points, 'CYCL CALL PAT FMAX', 'L Z+100 R0 FMAX']);
      expect(templateOf('heidenhain', id).description, id).toMatch(/delete the line with M99 behind it/);
    }
  });

  it('5h-06: tool tip control is switched on and off at the safe height, with a comment for the moves', () => {
    expect(klartext('tool-tip-control', { axis: 'AXIS SPAT', path: 'PATHCTRL VECTOR' })).toEqual([
      'L Z+100 R0 FMAX', 'FUNCTION TCPM F TCP AXIS SPAT PATHCTRL VECTOR', ';5-AXIS MOVES, LIFT CLEAR, ROTARY AXES BACK TO 0', 'L Z+100 R0 FMAX', 'FUNCTION RESET TCPM',
    ]);
    expect(klartext('tool-tip-control-m128')).toEqual(['L Z+100 R0 FMAX', 'L M128', ';5-AXIS MOVES, LIFT CLEAR, ROTARY AXES BACK TO 0', 'L Z+100 R0 FMAX', 'L M129']);
    expect(klartext('tool-tip-control-m128', { f: '1000' })[1]).toBe('L M128 F1000');
    // Which cutters: M128 takes ball cutters only (892903-18 p. 444), TCPM on an iTNC 530 too (606420-01 p. 469).
    expect(templateOf('heidenhain', 'tool-tip-control-m128').description).toMatch(/Only for ball cutters, with the tool length to the centre of the ball/);
    expect(templateOf('heidenhain', 'tool-tip-control').description).toMatch(/iTNC 530 allows ball cutters only, with the tool length to the centre of the ball/);
    for (const id of ['tool-tip-control', 'tool-tip-control-m128']) expect(templateOf('heidenhain', id).description, id).toMatch(/Start and end with the rotary axes at 0/);
  });

  it('5h-06: the pitch of cycle 209 has its hand from a choice, and an angle of a pattern its plus sign', () => {
    const pitch = (values: Record<string, string>) => klartext('rigid-tap-chip-break', values).find((l) => l.includes('Q239='))?.trim();
    expect(pitch({ q239: '1.5' })).toBe('Q239=+1.5 ;PITCH ~');
    expect(pitch({ q239: '1.5', hand: '-' })).toBe('Q239=-1.5 ;PITCH ~');
    expect(klartext('pattern-row', { rot: '350' })[1]).toContain(' ROT+350 ');
    expect(klartext('pattern-full-circle', { a: '45' })[1]).toContain(' START+45 ');
    // With Q367 at 0 the slot does not follow the points of a pattern (892905-18 p. 192, 194); 254 goes with 221 only (p. 253).
    expect(templateOf('heidenhain', 'circular-slot').description).toMatch(/Not with cycle 220\. With cycle 221 or PATTERN DEF set Q367 to 1, 2 or 3/);
  });

  it('5h-06: the tolerance goes on with its values and off with 0, and a dwell is two lines', () => {
    expect(klartext('tolerance', { t: '0.02', mode: '1' })).toEqual(['CYCL DEF 32.0 TOLERANCE', 'CYCL DEF 32.1 T0.02', 'CYCL DEF 32.2 HSC-MODE:1 TA0.1']);
    expect(klartext('tolerance-off')).toEqual(['CYCL DEF 32.0 TOLERANCE', 'CYCL DEF 32.1 T0', 'CYCL DEF 32.2 HSC-MODE:0 TA0']);
    expect(klartext('dwell', { s: '1.5' })).toEqual(['CYCL DEF 9.0 DWELL TIME', 'CYCL DEF 9.1 DWELL 1.5']);
  });

  it('5h-06: the new Klartext forms refuse what the control refuses', () => {
    const refused = (id: string, field: string, value: string) => {
      const t = templateOf('heidenhain', id);
      return validateTemplateValues(t, { ...defaults(t), [field]: value })[field]?.key;
    };
    for (const id of KLARTEXT_NEW) {
      for (const p of templateOf('heidenhain', id).params ?? []) {
        // A positive depth turns the cycle around; an infeed of 0 never ends.
        if (['q201', 'q1'].includes(p.id)) expect(refused(id, p.id, '5'), `${id} ${p.id}`).toBe('templates.value.aboveMax');
        if (['q202', 'q10', 'q3', 'side', 'q513'].includes(p.id)) expect(refused(id, p.id, '0'), `${id} ${p.id}`).toBe('templates.value.belowMin');
        // The clearances and the feeds are never negative.
        if (/^(q200|q204|q206|q207|q11|q12|q385|q253|f|fz)$/.test(p.id)) expect(refused(id, p.id, '-1'), `${id} ${p.id}`).toBe('templates.value.belowMin');
      }
    }
    for (const [id, field, value, key] of [
      ['rigid-tap-chip-break', 'q256', '-1', 'belowMin'], ['rigid-tap-chip-break', 'q403', '0', 'belowMin'], ['rigid-tap-chip-break', 'q403', '11', 'aboveMax'],
      ['rigid-tap-chip-break', 'q239', '100', 'aboveMax'], ['rigid-tap-chip-break', 'q239', '0', 'belowMin'], ['circular-slot', 'q219', '0', 'belowMin'],
      ['pattern-row', 'rot', '-10', 'belowMin'], ['pattern-grid', 'rot', '-10', 'belowMin'], ['pattern-full-circle', 'a', '-10', 'belowMin'], ['circular-slot', 'q248', '361', 'aboveMax'], ['circular-slot', 'q377', '0', 'belowMin'],
      ['circular-stud', 'q376', '360', 'aboveMax'], ['contour-pocket', 'q2', '2', 'aboveMax'], ['contour-pocket', 'label', '0', 'belowMin'],
      ['contour-subprogram', 'label', '0', 'belowMin'], ['pattern-row', 'n', '0', 'belowMin'], ['tolerance', 't', '-0.1', 'belowMin'],
      ['tolerance', 't', '11', 'aboveMax'], ['dwell', 's', '3601', 'aboveMax'], ['contour', 'rr', '0', 'belowMin'],
    ]) expect(refused(id, field, value), `${id} ${field}=${value}`).toBe(`templates.value.${key}`);
  });

  it('NC-06: a Klartext depth (Q201) and the centring diameter (Q344) cannot be positive, in the templates and in the code database', () => {
    for (const id of ['drill', 'universal-drill', 'rigid-tap', 'rigid-tap-chip-break', 'centering']) {
      const t = templateOf('heidenhain', id);
      expect(validateTemplateValues(t, { ...defaults(t), q201: '15' }).q201?.key, id).toBe('templates.value.aboveMax');
      expect(validateTemplateValues(t, { ...defaults(t), q201: '-15' }).q201, id).toBeUndefined();
    }
    const c = templateOf('heidenhain', 'centering');
    expect(validateTemplateValues(c, { ...defaults(c), q344: '9' }).q344?.key).toBe('templates.value.aboveMax');
    for (const e of DBS.heidenhain.codes) {
      for (const p of e.params ?? []) {
        if (p.address === 'Q201' || (e.code === 'CYCL DEF 240' && p.address === 'Q344')) expect(`${e.code} ${p.address} max ${String(p.max)}`).toBe(`${e.code} ${p.address} max 0`);
      }
    }
  });

  it('NC-07: every Fanuc lathe multiple repetitive cycle starts from a G0 to its start point in X and Z', () => {
    for (const db of ['fanuc-lathe', 'fanuc-lathe-b']) {
      for (const t of templatesForMachine(DBS[db].templates, 'lathe')) {
        const lines = rendered(t, 'fanuc-lathe').split('\n');
        const first = lines.findIndex((l) => /\bG7[1-6]\b/.test(l));
        if (first < 0) continue;
        expect(lines[first - 1] ?? '', `${db}/${t.id}`).toMatch(/\bG0\b.*\bX-?[\d.]+.*\bZ-?[\d.]+/);
      }
    }
  });

  /** The value of a word in a rendered block. */
  const word = (line: string, address: string): number => Number(new RegExp(`(?:^|\\s)${address}(-?[\\d.]+)`).exec(line)?.[1] ?? NaN);

  it('control help R1, R11: in system B no template drills or taps with an R word under G90, and each writes the mode of its start point', () => {
    // Under G90 the manuals leave open whether R is a distance or an absolute position (0i-F Plus
    // lathe p.97, cautions 2 and 3): read as absolute, R-5. is a rapid move into the part.
    const seen: string[] = [];
    for (const t of templatesForMachine(DBS['fanuc-lathe-b'].templates, 'lathe')) {
      const lines = rendered(t, 'fanuc-lathe').split('\n');
      if (!lines.some((l) => /\bG8[3-9]\b/.test(l))) continue;
      seen.push(t.id);
      let mode = '';
      for (const line of lines) {
        mode = /\bG9[01]\b/.exec(line)?.[0] ?? mode;
        if (/\bG8[3-9]\b/.test(line)) expect(`${line}: ${mode}`, t.id).toBe(`${line}: G91`);
        else if (/\bG0\b/.test(line)) expect(`${line}: ${mode}`, t.id).toBe(`${line}: G90`);
      }
      // Back in absolute positions afterwards.
      expect(mode, t.id).toBe('G90');
    }
    expect(seen).toEqual(['face-drill', 'face-tapping', 'side-drill', 'side-tapping', 'face-boring', 'side-boring']);
  });

  it('control help R1, R2: the face cycles stop their rapid move in front of the face, at the same points in both systems', () => {
    for (const id of ['face-drill', 'face-tapping']) {
      const points = ['fanuc-lathe', 'fanuc-lathe-b'].map((db) => {
        const lines = rendered(templateOf(db, id), 'fanuc-lathe').split('\n');
        const start = word(lines.find((l) => /\bG0\b/.test(l)) ?? '', 'Z');
        const cycle = lines.find((l) => /\bG8[34]\b/.test(l)) ?? '';
        const r = start + word(cycle, 'R');
        return { r, bottom: db === 'fanuc-lathe-b' ? r + word(cycle, 'Z') : word(cycle, 'Z') };
      });
      expect(points[0].r, id).toBeGreaterThan(0);
      expect(points[0].bottom, id).toBeLessThan(0);
      expect(points[1], id).toEqual(points[0]);
    }
  });

  it('control help R2: the G76 sample is one consistent metric thread', () => {
    const lines = rendered(templateOf('fanuc-lathe', 'threading'), 'fanuc-lathe').split('\n');
    const start = lines.find((l) => /\bG0\b/.test(l)) ?? '';
    const [first, second] = lines.filter((l) => /\bG76\b/.test(l));
    const lead = word(second, 'F');
    const height = word(second, 'P') / 1000;
    // An external ISO thread: the height is 0.6134 times the pitch, here on a diameter of 30 mm.
    expect(height).toBeCloseTo(0.6134 * lead, 3);
    expect(word(second, 'X') + 2 * height).toBeCloseTo(30, 3);
    expect(word(start, 'X')).toBeGreaterThan(30);
    // The passes: smallest cut and allowance below the first cut, the first cut below the height.
    expect(first).toMatch(/\bP\d{6}\b/);
    expect(word(first, 'R')).toBeLessThan(word(second, 'Q') / 1000);
    expect(word(first, 'Q')).toBeLessThan(word(second, 'Q'));
    expect(word(second, 'Q') / 1000).toBeLessThan(height);
  });

  it('control help R7: every contour finished with G70 carries its own feed, and the form says why', () => {
    // G70 ignores the F of the G71 to G73 block (0i-F Plus lathe p.76).
    const ids = templatesForMachine(DBS['fanuc-lathe'].templates, 'lathe').filter((t) => /\bG70\b/.test(t.body)).map((t) => t.id);
    expect(ids).toEqual(['rough-finish', 'face-rough-finish', 'pattern-finish']);
    for (const id of ids) {
      const t = templateOf('fanuc-lathe', id);
      const lines = rendered(t, 'fanuc-lathe').split('\n');
      const g70 = lines.findIndex((l) => /\bG70\b/.test(l));
      expect(lines[g70 - 1], id).toMatch(/^N200 G1 .*\bF0\.12$/);
      expect(t.params?.find((p) => p.id === 'ff')?.help, id).toMatch(/does not take the F of the roughing cycle/);
      // Optional: without it the block is written without an F.
      expect(rendered(t, 'fanuc-lathe', { ...defaults(t), ff: '' }).split('\n')[g70 - 1], id).not.toMatch(/F/);
    }
  });

  it('control help R6: the repeat count of M98 stands in front of the four digits, and only when asked for', () => {
    for (const [db, profileId, count] of [['fanuc', 'fanuc-gcode', 'count'], ['fanuc-lathe', 'fanuc-lathe', 'rep']] as const) {
      const t = templateOf(db, 'subprogram-call');
      expect(rendered(t, profileId, { ...defaults(t), prog: '2010', [count]: '3' }), db).toBe('N110 M98 P32010');
      expect(rendered(t, profileId, { ...defaults(t), prog: '2010' }), db).toBe('N110 M98 P2010');
      expect(rendered(t, profileId, { ...defaults(t), prog: '10', [count]: '3' }), db).toBe('N110 M98 P30010');
      expect(t.description, db).toMatch(/8-digit program numbers/);
    }
  });

  it('control help R9: G10 stands in a block of its own, after a block with G90', () => {
    for (const id of ['set-work-offset', 'set-work-offset-extended']) {
      const lines = rendered(templateOf('fanuc', id), 'fanuc-gcode').split('\n');
      expect(lines, id).toHaveLength(2);
      expect(lines[0], id).toBe('N110 G90');
      expect(lines[1].match(/\bG\d+/g), id).toEqual(['G10']);
    }
  });

  it('control help R3, R20: the tilted plane switches the length offset off before G69, and fine boring cannot stay on the wall', () => {
    const lines = rendered(templateOf('fanuc', 'tilted-plane'), 'fanuc-gcode').split('\n');
    expect(lines[lines.length - 2]).toMatch(/LENGTH OFFSET ON,.*RETRACT, LENGTH OFFSET OFF\)$/);
    expect(lines[lines.length - 1]).toMatch(/ G69$/);
    const bore = templateOf('fanuc', 'fine-boring');
    expect(validateTemplateValues(bore, { ...defaults(bore), q: '0' }).q?.key).toBe('templates.value.belowMin');
    expect(validateTemplateValues(bore, { ...defaults(bore), q: '0.2' }).q).toBeUndefined();
  });

  it('5h-05: the Fanuc lathe cycles take no depth, thread height, lead or feed of 0', () => {
    // Alarms PS0011 (feed of 0) and PS0062 (depth of cut of G71, G72), and the older text of 062
    // for the pecks of G74, G75 and the height and first cut of G76.
    const fields: Record<string, string[]> = {
      'rough-finish': ['doc', 'f', 'ff'],
      'face-rough-finish': ['doc', 'f', 'ff'],
      'pattern-finish': ['f', 'ff'],
      threading: ['k', 'd1', 'lead'],
      'threading-passes': ['lead'],
      grooving: ['di', 'dk', 'f'],
      'face-grooving': ['di', 'dk', 'f'],
      'face-drill': ['f'],
      'side-drill': ['f'],
    };
    for (const db of ['fanuc-lathe', 'fanuc-lathe-b']) {
      for (const [id, ids] of Object.entries(fields)) {
        const t = templateOf(db, id);
        for (const field of ids) {
          expect(validateTemplateValues(t, { ...defaults(t), [field]: '0' })[field]?.key, `${db}/${id} ${field}`).toBe('templates.value.belowMin');
        }
      }
    }
    // The G71 of series T is the template of the Fanuc lathe.
    const mazak = templateOf('mazak-t', 'rough-finish');
    expect(validateTemplateValues(mazak, { ...defaults(mazak), doc: '0' }).doc?.key).toBe('templates.value.belowMin');
  });

  it('5h-16: the Mazak lathe templates take no lead or feed of 0', () => {
    // The ranges of F begin at 0.0001 mm per revolution, a lead too (H740PB0031E p. 112, 116).
    const fields: Record<string, string[]> = {
      'rough-finish': ['f', 'ff'], 'face-rough-finish': ['f', 'ff'], 'pattern-finish': ['f', 'ff'], threading: ['lead'], 'threading-passes': ['lead'],
      grooving: ['f'], 'face-grooving': ['f'], 'face-drill': ['f'], 'side-drill': ['f'], 'face-tapping': ['lead'], 'side-tapping': ['lead'],
    };
    for (const [id, ids] of Object.entries(fields)) {
      const t = templateOf('mazak-t', id);
      for (const field of ids) {
        expect(validateTemplateValues(t, { ...defaults(t), [field]: '0' })[field]?.key, `${id} ${field}`).toBe('templates.value.belowMin');
        expect(validateTemplateValues(t, { ...defaults(t), [field]: '0.0001' }), `${id} ${field}`).toEqual({});
      }
    }
  });

  it('5h-05: a small inch feed passes, and 0 stays allowed where the control takes it', () => {
    const rough = templateOf('fanuc-lathe', 'rough-finish');
    expect(validateTemplateValues(rough, { ...defaults(rough), doc: '0.002', e: '0', f: '0.0005', ff: '0.0002' })).toEqual({});
    // The retract, the smallest cut and the finishing allowance may be 0 (parameters 5133, 5139 to 5141).
    for (const [id, field] of [['face-rough-finish', 'e'], ['threading', 'dmin'], ['threading', 'd'], ['grooving', 'e'], ['face-grooving', 'e']]) {
      const t = templateOf('fanuc-lathe', id);
      expect(validateTemplateValues(t, { ...defaults(t), [field]: '0' }), `${id} ${field}`).toEqual({});
    }
  });

  it('5h-19: the Fanuc drilling templates take no peck, pitch or feed of 0, and a dwell of 0 stays', () => {
    // PS0045 and PS0011 (B-64694EN p. 1607, 1608).
    const fields: Record<string, string[]> = {
      drill: ['f'], 'drill-dwell': ['f'], 'peck-drill': ['q', 'f'], 'chip-break-drill': ['q', 'f'], tapping: ['pitch'], 'tapping-left': ['pitch'],
      boring: ['f'], 'fine-boring': ['f'], 'boring-spindle-stop': ['f'], 'boring-dwell': ['f'],
    };
    for (const [id, ids] of Object.entries(fields)) {
      const t = templateOf('fanuc', id);
      for (const field of ids) expect(validateTemplateValues(t, { ...defaults(t), [field]: '0' })[field]?.key, `${id} ${field}`).toBe('templates.value.belowMin');
      // A small value in inch passes.
      for (const field of ids) expect(validateTemplateValues(t, { ...defaults(t), [field]: '0.002' }), `${id} ${field}`).toEqual({});
    }
    for (const id of ['drill-dwell', 'fine-boring', 'boring-dwell']) {
      const t = templateOf('fanuc', id);
      expect(validateTemplateValues(t, { ...defaults(t), p: '0' }), id).toEqual({});
    }
  });

  it('5h-19: the Mazak drilling templates take no feed of 0', () => {
    // Alarm 816 (H749PB0026E p. 128). The measuring feed of G37 may be 0 (p. 527).
    const ids = ['drill', 'drill-dwell', 'peck-drill', 'chip-break-drill', 'boring', 'fine-boring', 'boring-spindle-stop', 'boring-dwell', 'hole-chamfer', 'back-spot-face', 'hole-circle', 'hole-line', 'hole-arc', 'hole-grid', 'helix-turns'];
    for (const id of ids) {
      const t = templateOf('mazak', id);
      expect(validateTemplateValues(t, { ...defaults(t), f: '0' }).f?.key, id).toBe('templates.value.belowMin');
      expect(validateTemplateValues(t, { ...defaults(t), f: '0.002' }).f, id).toBeUndefined();
    }
    const measure = templateOf('mazak', 'measure-tool-length');
    expect(validateTemplateValues(measure, { ...defaults(measure), f: '0' }).f).toBeUndefined();
  });

  it('5h-18: G5 and G5.1 say that an F beside them needs feed per minute', () => {
    // Alarm PS5111 (B-63534EN-02 p. 537).
    for (const code of ['G5', 'G5.1']) {
      expect(DBS.fanuc.codes.find((e) => e.code === code)?.description, code).toMatch(/under feed per minute \(G94; G98 on a lathe with G-code system A\)/);
    }
  });

  it('5h-06: the Fanuc hole circle shifts to the centre, gives radius and angle in the first hole and takes the shift back', () => {
    const t = templateOf('fanuc', 'hole-circle');
    const lines = rendered(t, 'fanuc-gcode', { ...defaults(t), a3: '', a4: '', a5: '', a6: '' }).split('\n');
    expect(lines).toEqual([
      'N110 G52 X50. Y40.', 'N120 G17 G90 G16', 'N130 G98 G81 X30. Y0. Z-18. R2. F150.', 'N140 Y60.', 'N150 G15 G80', 'N160 G52 X0. Y0.',
    ]);
    // Twelve angles, no radius of 0 (every hole in the centre).
    expect((t.params ?? []).filter((p) => /^a\d+$/.test(p.id))).toHaveLength(12);
    expect(validateTemplateValues(t, { ...defaults(t), rad: '0' }).rad?.key).toBe('templates.value.belowMin');
    expect(validateTemplateValues(t, { ...defaults(t), a1: '' }).a1?.key).toBe('templates.value.required');
  });

  it('5h-06: look-ahead stands alone in its blocks and writes a level only when asked', () => {
    const t = templateOf('fanuc', 'look-ahead');
    expect(rendered(t, 'fanuc-gcode').split('\n')).toEqual(['N110 G5.1 Q1', 'N120 (FINISHING PASSES, CUTTER COMPENSATION ON AND OFF INSIDE)', 'N130 G5.1 Q0']);
    expect(rendered(t, 'fanuc-gcode', { ...defaults(t), level: '10' }).split('\n')[0]).toBe('N110 G5.1 Q1 R10');
    expect(validateTemplateValues(t, { ...defaults(t), level: '0' }).level?.key).toBe('templates.value.belowMin');
    expect(validateTemplateValues(t, { ...defaults(t), level: '11' }).level?.key).toBe('templates.value.aboveMax');
  });

  it('5h-06: tool centre point control starts and ends with the rotary axes at 0, and the reference return follows G49', () => {
    const t = templateOf('fanuc', 'tool-tip-rotary');
    expect(rendered(t, 'fanuc-gcode', { ...defaults(t), rot: 'B0. C0.', h: '7' }).split('\n')).toEqual([
      'N110 G0 G90 G54 B0. C0.', 'N120 X0. Y0.', 'N130 G43.4 Z100. H07', 'N140 (5-AXIS MOVES, THEN RETRACT CLEAR OF THE PART)',
      'N150 G0 G90 Z100.', 'N160 B0. C0.', 'N170 G0 G90 G49 Z400.', 'N180 G91 G28 Z0.', 'N190 G90',
    ]);
    // G49 alone brings the spindle nose down to the height of the tip, at rapid (B-64484EN p.800, p.790-791).
    expect(t.body).not.toMatch(/G49(?! Z\{\{off\}\})/);
    expect(validateTemplateValues(t, { ...defaults(t), off: '' }).off?.key).toBe('templates.value.required');
    expect(Number(defaults(t).off)).toBeGreaterThan(Number(defaults(t).z) + 200);
    expect(validateTemplateValues(t, { ...defaults(t), h: '0' }).h?.key).toBe('templates.value.belowMin');
  });

  it('5h-06: tool tip control on Mazak goes to a safe height first, then G49 stands alone in its block', () => {
    // G49 moves by the length of the tool along its axis (H749PB0026E p.582, p.597; F114 bit 1); with an axis word beside it: alarm 974.
    for (const id of ['tool-tip-rotary', 'tool-tip-vector']) {
      const t = templateOf('mazak', id);
      expect(rendered(t, 'mazak', { ...defaults(t), off: '350' }).split('\n').slice(-2), id).toEqual(['N140 G0 G90 Z350.', 'N150 G49']);
      expect(validateTemplateValues(t, { ...defaults(t), off: '' }).off?.key, id).toBe('templates.value.required');
    }
  });

  it('5h-06: back boring always goes back to the start level and cannot go down on centre', () => {
    const t = templateOf('fanuc', 'back-boring');
    expect(rendered(t, 'fanuc-gcode')).toBe('N110 G90 G98 G87 X25. Y15. Z-22. R-34. Q3. F60.\nN120 G80');
    expect(rendered(t, 'fanuc-gcode', { ...defaults(t), x: '', y: '', p: '500' }).split('\n')[0]).toBe('N110 G90 G98 G87 Z-22. R-34. Q3. P500 F60.');
    for (const id of ['q', 'f']) expect(validateTemplateValues(t, { ...defaults(t), [id]: '0' })[id]?.key, id).toBe('templates.value.belowMin');
    // The bore ends above the R level: the sample values say it right.
    expect(Number(defaults(t).z)).toBeGreaterThan(Number(defaults(t).r));
  });

  it('5h-06: the tool offset is written in a block of its own after G90, and the mirror and the cylinder end what they start', () => {
    const offset = templateOf('fanuc', 'tool-offset');
    expect(rendered(offset, 'fanuc-gcode')).toBe('N110 G90\nN120 G10 L10 P1 R120.5');
    expect(rendered(offset, 'fanuc-gcode', { ...defaults(offset), kind: 'L13', p: '12', value: '-0.02' }).split('\n')[1]).toBe('N120 G10 L13 P12 R-0.02');
    expect(validateTemplateValues(offset, { ...defaults(offset), p: '0' }).p?.key).toBe('templates.value.belowMin');

    const mirror = templateOf('fanuc', 'mirror');
    expect(rendered(mirror, 'fanuc-gcode', { ...defaults(mirror), axis: 'Y', pos: '40' }).split('\n')).toEqual([
      'N110 G90', 'N120 G51.1 Y40.', 'N130 (CONTOUR TO MIRROR)', 'N140 G50.1 Y0.',
    ]);

    const cylinder = templateOf('fanuc', 'cylindrical');
    expect(rendered(cylinder, 'fanuc-gcode', { ...defaults(cylinder), rot: 'C', lin: 'Z', plane: 'G18', radius: '28.5' }).split('\n')).toEqual([
      'N110 G91 G1 G18 Z0. C0. F200.', 'N120 G90', 'N130 G7.1 C28.5', 'N140 (CONTOUR WITH G1, G2 AND G3, THEN CLEAR OF THE PART)', 'N150 G7.1 C0', 'N160 G17',
    ]);
    expect(validateTemplateValues(cylinder, { ...defaults(cylinder), radius: '0' }).radius?.key).toBe('templates.value.belowMin');
  });

  it('5h-06: a macro call writes only the values given, with a decimal point and I, J, K in order; the subprogram frame has no tape mark', () => {
    const call = templateOf('fanuc', 'macro-call');
    expect(rendered(call, 'fanuc-gcode')).toBe('N110 G65 P9010');
    expect(rendered(call, 'fanuc-gcode', { ...defaults(call), count: '2', a: '30', i: '1', j: '2', k: '3', z: '-5', f: '100' })).toBe('N110 G65 P9010 L2 A30. I1. J2. K3. Z-5. F100.');
    // No value travels in a letter the control does not hand over (G, L, N, O, P).
    expect((call.params ?? []).filter((p) => p.type === 'number').map((p) => p.prefix).join('')).toBe('ABCDHIJKXYZRF');

    const frame = templateOf('fanuc', 'subprogram');
    expect(rendered(frame, 'fanuc-gcode', { ...defaults(frame), prog: '45', title: 'POCKET' }).split('\n')).toEqual(['O0045 (POCKET)', 'N110 (MOVES OF THE SUBPROGRAM)', 'N120 M99']);
  });

  it('5h-06: the tapping templates take an optional peck depth, never 0', () => {
    for (const [id, code] of [['tapping', 'G84'], ['tapping-left', 'G74']]) {
      const t = templateOf('fanuc', id);
      const cycle = (q: string) => rendered(t, 'fanuc-gcode', { ...defaults(t), q }).split('\n')[1];
      expect(cycle('')).toMatch(new RegExp(` G98 ${code} X\\S+ Y\\S+ Z\\S+ R\\S+ F\\S+$`));
      expect(cycle('4')).toMatch(new RegExp(` G98 ${code} .* R\\S+ Q4\\. F\\S+$`));
      expect(validateTemplateValues(t, { ...defaults(t), q: '0' }).q?.key).toBe('templates.value.belowMin');
      expect(DBS.fanuc.codes.find((e) => e.code === code)?.params?.map((p) => p.address)).toEqual(expect.arrayContaining(['Q', ',D']));
    }
  });

  it('5h-06: a control that takes its set from Fanuc shows only the Fanuc templates it is known to understand', () => {
    const NEW = ['look-ahead', 'hole-circle', 'tool-tip-rotary', 'back-boring', 'tool-offset', 'mirror', 'cylindrical', 'subprogram', 'macro-call'];
    const inherited = (db: string) => {
      const own = new Set(ownTemplates(db).map((t) => t.id));
      return NEW.filter((id) => !own.has(id) && templatesForMachine(DBS[db].templates, 'mill').some((t) => t.id === id));
    };
    expect(inherited('haas')).toEqual(['subprogram']);
    expect(inherited('mazak')).toEqual(['tool-offset', 'mirror', 'cylindrical', 'subprogram', 'macro-call']);
    // Brother has a mirror of its own, under the id `tilted-plane` (see brother.test.ts).
    // The O line of the subprogram frame is a comment there (S500X1/S700X1 p.17), and the file name is the program number.
    expect(inherited('brother')).toEqual(['macro-call']);
    // Every code an inherited template writes is in the child's set.
    for (const db of ['haas', 'mazak', 'brother']) {
      const id = db;
      for (const template of inherited(db)) {
        const text = rendered(templateOf(db, template), id);
        for (const word of text.match(/\b[GM]\d+(?:\.\d+)?\b/g) ?? []) expect(lookupCode(DBS[db], word), `${db}/${template} ${word}`).not.toBeNull();
      }
    }
    // The lathes read the same file and see no milling template.
    for (const db of ['fanuc-lathe', 'fanuc-lathe-b', 'mazak-t']) {
      expect(templatesForMachine(DBS[db].templates, 'lathe').filter((t) => t.machineType !== 'lathe'), db).toEqual([]);
    }
  });

  it('5h-06: no set shows two templates of the same name', () => {
    for (const [db, { templates }] of Object.entries(DBS)) {
      for (const kind of ['mill', 'lathe'] as const) {
        const labels = templatesForMachine(templates, kind).map((t) => t.label);
        expect(labels.filter((label, i) => labels.indexOf(label) !== i), `${db} (${kind})`).toEqual([]);
      }
    }
  });

  it('control help R17: every rigid tapping template says that G80 clears the speed', () => {
    for (const db of ['fanuc', 'fanuc-lathe', 'fanuc-lathe-b']) {
      const tapping = ownTemplates(db).filter((t) => t.body.includes('M29'));
      expect(tapping.length, db).toBeGreaterThan(0);
      for (const t of tapping) expect(t.description, `${db}/${t.id}`).toMatch(/After G80 the speed is cleared/);
    }
  });

  it('5h-06: the single passes write one block per pass and nothing between them, in both systems', () => {
    // In this mode a block without a position runs the pass once more (B-64694EN-1 p.52).
    for (const [db, turn, face] of [['fanuc-lathe', 'G90', 'G94'], ['fanuc-lathe-b', 'G77', 'G79'], ['mazak-t', 'G90', 'G94']]) {
      const id = db === 'mazak-t' ? 'mazak-t' : 'fanuc-lathe';
      const g0 = db === 'fanuc-lathe-b' ? 'G90 G0' : 'G0';
      const long = templateOf(db, 'single-passes');
      expect(rendered(long, id).split('\n'), db).toEqual([`N110 ${g0} X62. Z2.`, `N120 ${turn} X56. Z-30. F0.25`, 'N130 X52.', 'N140 X48.', 'N150 G0 X62. Z2.']);
      const cross = templateOf(db, 'face-passes');
      expect(rendered(cross, id).split('\n'), db).toEqual([`N110 ${g0} X62. Z5.`, `N120 ${face} X-1.6 Z2. F0.2`, 'N130 Z1.', 'N140 Z0.', 'N150 G0 X62. Z5.']);
      // A gap in the list leaves no empty block; the taper is a word of the first pass only.
      const taper = rendered(long, id, { ...defaults(long), taper: '-1.5', x2: '', x3: '50', x8: '44' }).split('\n');
      expect(taper.slice(1), db).toEqual([`N120 ${turn} X56. Z-30. ${db === 'mazak-t' ? 'I' : 'R'}-1.5 F0.25`, 'N130 X50.', 'N140 X44.', 'N150 G0 X62. Z2.']);
      expect(rendered(cross, id, { ...defaults(cross), taper: '-1' }), db).toContain(`${db === 'mazak-t' ? 'K' : 'R'}-1. F0.2`);
      for (const t of [long, cross]) {
        expect(t.description, `${db}/${t.id}`).toMatch(/Write nothing between the passes/);
        expect(validateTemplateValues(t, { ...defaults(t), f: '0' }).f?.key, `${db}/${t.id}`).toBe('templates.value.belowMin');
      }
    }
  });

  it('5h-06: side tapping has the turning plane, no G96 and nothing between M29 and the cycle', () => {
    const a = templateOf('fanuc-lathe', 'side-tapping');
    expect(rendered(a, 'fanuc-lathe', { ...defaults(a), clamp: '31', q: '3000' }).split('\n')).toEqual([
      'N110 G97 G99 G18', 'N120 G0 X60. Z-15. C0. M8', 'N130 M29 S400', 'N140 G88 X30. R-5. Q3000 F1.5 M31', 'N150 G80',
    ]);
    const b = templateOf('fanuc-lathe-b', 'side-tapping');
    expect(rendered(b, 'fanuc-lathe').split('\n')).toEqual([
      'N110 G90 G97 G95 G18', 'N120 G0 X60. Z-15. C0. M8', 'N130 M29 S400', 'N140 G91 G98 G88 X-20. R-5. F1.5', 'N150 G80', 'N160 G90',
    ]);
    for (const t of [a, b]) for (const field of ['s', 'lead']) expect(validateTemplateValues(t, { ...defaults(t), [field]: '0' })[field]?.key, field).toBe('templates.value.belowMin');
    // Face tapping takes the same optional peck.
    const face = templateOf('fanuc-lathe', 'face-tapping');
    expect(rendered(face, 'fanuc-lathe', { ...defaults(face), q: '5000' })).toContain('G84 Z-20. R-5. Q5000 F1.5');
  });

  it('5h-06: the side cycles end at the same points in both systems (R a radius, X a diameter)', () => {
    for (const id of ['side-drill', 'side-tapping', 'side-boring']) {
      const [a, b] = ['fanuc-lathe', 'fanuc-lathe-b'].map((db) => {
        const lines = rendered(templateOf(db, id), 'fanuc-lathe').split('\n');
        const cycle = lines.find((l) => /\bG8[789]\b/.test(l)) ?? '';
        const r = word(lines.find((l) => /\bG0\b/.test(l)) ?? '', 'X') + 2 * word(cycle, 'R');
        return { r, bottom: db === 'fanuc-lathe-b' ? r + word(cycle, 'X') : word(cycle, 'X') };
      });
      expect(a.r, id).toBeGreaterThan(a.bottom);
      expect(b, id).toEqual(a);
    }
  });

  it('5h-06: boring feeds back out with no peck, and goes back to the feed mode of the turning tools', () => {
    const text = (db: string, id: string, extra: Record<string, string> = {}) => rendered(templateOf(db, id), db === 'mazak-t' ? db : 'fanuc-lathe', { ...defaults(templateOf(db, id)), ...extra }).split('\n');
    expect(text('fanuc-lathe', 'face-boring', { p: '200' })).toEqual(['N110 G97 S800 M3', 'N120 G0 X0. Z6. M8', 'N130 G85 Z-20. R-4. P200 F0.15', 'N140 G80']);
    expect(text('fanuc-lathe-b', 'face-boring')).toEqual(['N110 G90 G97 S800 M3', 'N120 G0 X0. Z6. M8', 'N130 G91 G98 G85 Z-22. R-4. F0.15', 'N140 G80', 'N150 G90']);
    expect(text('fanuc-lathe', 'side-boring', { clamp: '31' })).toEqual(['N110 G98 G0 X54. Z-15. C0. M8', 'N120 G89 X30. R-1. F120. M31', 'N130 G80', 'N140 G99']);
    expect(text('fanuc-lathe-b', 'side-boring')).toEqual(['N110 G90 G94 G0 X54. Z-15. C0. M8', 'N120 G91 G98 G89 X-22. R-1. F120.', 'N130 G80', 'N140 G90 G95']);
    expect(text('mazak-t', 'side-boring')).toEqual(['N110 M200', 'N120 G97 G98 S800 M203', 'N130 G0 X54. Z-15. C0. M8', 'N140 G89 X30. R4. F120. M210', 'N150 G80', 'N160 M205', 'N170 M202', 'N180 G99']);
    for (const db of ['fanuc-lathe', 'fanuc-lathe-b', 'mazak-t']) for (const id of ['face-boring', 'side-boring']) {
      const t = templateOf(db, id);
      expect(t.params?.some((p) => p.id === 'q'), `${db}/${id}`).toBe(false);
      expect(t.description, `${db}/${id}`).toMatch(/twice the feed/);
      expect(validateTemplateValues(t, { ...defaults(t), f: '0' }).f?.key, `${db}/${id}`).toBe('templates.value.belowMin');
    }
  });

  it('5h-06: the pecking of the lathe drills can name its retract; left alone the cycle stays as it was', () => {
    for (const db of ['fanuc-lathe', 'fanuc-lathe-b']) for (const [id, code] of [['face-drill', 'G83'], ['side-drill', 'G87']]) {
      const t = templateOf(db, id);
      const cycle = (value?: string) => /G8\d(?:\.\d)?/.exec(rendered(t, 'fanuc-lathe', value === undefined ? defaults(t) : { ...defaults(t), cycle: value }))?.[0];
      expect([cycle(), cycle(`${code}.5`), cycle(`${code}.6`)], `${db}/${id}`).toEqual([code, `${code}.5`, `${code}.6`]);
      for (const end of ['', '.5', '.6']) expect(lookupCode(DBS[db], code + end), code + end).not.toBeNull();
      expect(t.params?.find((p) => p.id === 'cycle')?.help, `${db}/${id}`).toMatch(/with none the hole is drilled in one go/);
    }
  });

  it('5h-06: milling with C switches the interpolation on and off in blocks of their own, without a radius compensation left on', () => {
    const lines = (db: string, id: string) => rendered(templateOf(db, id), db === 'mazak-t' ? db : 'fanuc-lathe').split('\n').map((l) => l.replace(/^N\d+ /, ''));
    expect(lines('fanuc-lathe', 'polar')).toEqual(['G98 G40 G0 X70. Z5. C0.', 'G1 Z-3. F200.', 'G12.1', '(CONTOUR IN X AND C)', 'G13.1', 'G0 Z5.', 'G99']);
    expect(lines('fanuc-lathe-b', 'polar')).toEqual(['G90 G94 G40 G0 X70. Z5. C0.', 'G1 Z-3. F200.', 'G12.1', '(CONTOUR IN X AND C)', 'G13.1', 'G0 Z5.', 'G95']);
    expect(lines('mazak-t', 'polar')).toEqual(['M200', 'G97 G98 S1200 M203', 'G40 G0 X70. Z5. C0.', 'G1 Z-3. F200.', 'G12.1', '(CONTOUR IN X AND C)', 'G13.1', 'G0 Z5.', 'M205', 'M202', 'G99']);
    // System A has no G91: the plane is picked with W0. and H0. (B-64694EN-1 p.26).
    expect(lines('fanuc-lathe', 'cylindrical')).toEqual(['G98 G40 G0 X54. Z-20. C0.', 'G1 G18 W0. H0. F200.', 'G7.1 C25.', '(FEED IN, CONTOUR IN Z AND C, FEED OUT)', 'G7.1 C0', 'G0 X54.', 'G18 G99']);
    expect(lines('fanuc-lathe-b', 'cylindrical')).toEqual(['G90 G94 G40 G0 X54. Z-20. C0.', 'G91 G1 G18 Z0. C0. F200.', 'G90', 'G7.1 C25.', '(FEED IN, CONTOUR IN Z AND C, FEED OUT)', 'G7.1 C0', 'G0 X54.', 'G18 G95']);
    for (const db of ['fanuc-lathe', 'fanuc-lathe-b']) {
      const cylinder = templateOf(db, 'cylindrical');
      expect(validateTemplateValues(cylinder, { ...defaults(cylinder), rad: '0' }).rad?.key, db).toBe('templates.value.belowMin');
      expect(templateOf(db, 'polar').description, db).toMatch(/X is normally a radius/);
    }
  });

  it('5h-06: one threading pass writes the start angle as a whole number of thousandths, up to one turn', () => {
    const t = templateOf('fanuc-lathe', 'thread-pass');
    expect(rendered(t, 'fanuc-lathe').split('\n')).toEqual(['N110 G97 S800 M3', 'N120 G0 X24. Z5.', 'N130 G0 X19.4', 'N140 G32 Z-25. F1.5', 'N150 G0 X24.', 'N160 G0 Z5.']);
    expect(rendered(t, 'fanuc-lathe', { ...defaults(t), q: '180000' })).toContain('G32 Z-25. F1.5 Q180000');
    expect(validateTemplateValues(t, { ...defaults(t), q: '360001' }).q?.key).toBe('templates.value.aboveMax');
    expect(validateTemplateValues(t, { ...defaults(t), q: '180.5' }).q).toBeDefined();
    const b = templateOf('fanuc-lathe-b', 'thread-pass');
    expect(rendered(b, 'fanuc-lathe').split('\n').filter((_, i) => i === 0 || i === 3)).toEqual(['N110 G90 G97 S800 M3', 'N140 G33 Z-25. F1.5']);
    // The Mazak manual knows no start angle for G32 (H740PB0031E p.99).
    expect(templateOf('mazak-t', 'thread-pass').params?.some((p) => p.id === 'q')).toBe(false);
  });

  it('5h-06: the texts of the templates say what stays in force and what a setting decides', () => {
    const says = (db: string, id: string) => templateOf(db, id).description ?? '';
    expect(says('fanuc', 'back-boring')).toMatch(/G90 stays in force/);
    // G52 X0. Y0. leaves a shift of Z or of a rotary axis as it is.
    expect(says('fanuc', 'hole-circle')).toMatch(/G52 shift in X and Y, not one in another axis/);
    // H740PB0031E p.259: a parameter decides whether a block without a move runs the pass again.
    for (const id of ['single-passes', 'face-passes']) expect(says('mazak-t', id), id).toMatch(/with one setting of the control every block/);
    // H740PB0031E p.298: parameter F162 bit 3 decides where the tool ends, so the field must not say it.
    const xs = templateOf('mazak-t', 'side-boring').params?.find((p) => p.id === 'xs');
    expect(xs?.help).toBe('Outside the part.');
    expect(says('mazak-t', 'side-boring')).toMatch(/F162 bit 3/);
    // B-64694EN-1 p.95: the clamp code stays in force until G80.
    for (const db of ['fanuc-lathe', 'fanuc-lathe-b']) for (const id of ['side-drill', 'side-tapping', 'side-boring']) {
      expect(templateOf(db, id).params?.find((p) => p.id === 'clamp')?.help, `${db} ${id}`).toMatch(/holds for every hole up to G80/);
    }
  });

  it('5h-06: the lathes take the macro call and the subprogram frame of the mill, word for word', () => {
    for (const id of ['macro-call', 'subprogram']) {
      const mill = templateOf('fanuc', id);
      const lathe = templateOf('fanuc-lathe', id);
      expect({ body: lathe.body, params: lathe.params }, id).toEqual({ body: mill.body, params: mill.params });
      expect(lathe.machineType, id).toBe('lathe');
      expect(lathe.description, id).not.toMatch(/G90|cutter compensation/);
    }
  });

  it('NC-09: every Okuma template says its sample values are for the 1 mm unit setting', () => {
    for (const t of ownTemplates('okuma')) expect(t.description ?? '', t.id).toContain('unit setting 1 mm');
    // D7.1: on the machining centre, every template that writes a length, a feed or a time.
    for (const t of ownTemplates('okuma-mill')) {
      const measures = (t.params ?? []).some((p) => p.type === 'number' && p.decimals === 'min1');
      if (measures) expect(t.description ?? '', t.id).toContain('unit setting 1 mm');
    }
  });

  /** The lines of an Okuma template with these values, without block numbers. */
  const okuma = (db: 'okuma' | 'okuma-mill', id: string, over: Record<string, string> = {}): string[] => {
    const def = templateOf(db, id);
    return rendered(def, db === 'okuma' ? 'okuma-osp' : 'okuma-osp-mill', { ...defaults(def), ...over }).split('\n').map((l) => l.replace(/^N\d+ /, ''));
  };
  const refused = (db: 'okuma' | 'okuma-mill', id: string, field: string, value: string): boolean => {
    const def = templateOf(db, id);
    return validateTemplateValues(def, { ...defaults(def), [field]: value })[field] !== undefined;
  };

  it('5h-06, Okuma lathe: a hole from the side is written with I, a hole in the face with K, never both', () => {
    // LG33-019-R22 p. 211-214, alarm 2417: exactly one of the two.
    const cycle = (id: string, over = {}) => okuma('okuma', id, over).find((l) => /^G(1[789]\d) /.test(l)) ?? '';
    for (const id of ['live-side-drill', 'live-side-peck-drill', 'live-side-tap', 'live-side-sync-tap', 'live-side-ream', 'live-side-keyway']) {
      expect(cycle(id), id).toMatch(/ I\d/);
      expect(cycle(id), id).not.toMatch(/ K/);
    }
    for (const id of ['live-ream', 'live-face-keyway', 'live-thread']) {
      expect(cycle(id), id).toMatch(/ K\d/);
      expect(cycle(id), id).not.toMatch(/ I/);
    }
    expect(cycle('live-side-drill')).toBe('G181 X40 Z-25 C0 I3 F120');
    expect(cycle('live-side-peck-drill', { l: '16', e: '0.5' })).toBe('G183 X10 Z-25 C0 I3 D8 L16 F120 E0.5');
    expect(cycle('live-side-ream', { kind: 'G182' })).toBe('G182 X44 Z-25 C0 I3 F60');
    expect(cycle('live-side-keyway', { u: '0.2', way: 'M212', depth: 'M214' })).toBe('G190 X50 Z-40 C0 I3 D1 U0.2 E40 F120 M212 M214');
    expect(cycle('live-face-keyway', { w: '0.2' })).toBe('G190 X30 Z-5 C0 K3 D1 W0.2 E40 F120 M211 M213');
    for (const id of ['live-side-drill', 'live-side-keyway']) expect(refused('okuma', id, 'i', '-1'), id).toBe(true);
  });

  it('5h-06, Okuma lathe: the feed of a tap from the side is the pitch times the speed, and the cycle turns the tool', () => {
    for (const id of ['live-side-tap', 'live-side-sync-tap']) {
      expect(okuma('okuma', id, { pitch: '1.75', sb: '320' }).filter((l) => /^G1[78]\d /.test(l))[0], id).toMatch(/ F560$/);
      expect(okuma('okuma', id).join(' '), id).not.toMatch(/M13/);
      expect(okuma('okuma', id), id).toContain('G94');
    }
  });

  it('5h-06, Okuma lathe: every driven-tool template ends the cycle alone and moves X and Z behind it', () => {
    // LG33-019-R22 p. 209, 211; the feed of G185 is a lead, so it is written under G95 (alarm 2424).
    for (const def of ownTemplates('okuma').filter((row) => row.id.startsWith('live-'))) {
      const at = okuma('okuma', def.id);
      const end = at.indexOf('G180');
      expect(end, def.id).toBeGreaterThan(0);
      expect(at[end + 1], def.id).toMatch(/^G0 X\S+ Z\S+$/);
      expect(at.slice(0, end), def.id).toContain(def.id === 'live-thread' ? 'G95' : 'G94');
    }
    expect(okuma('okuma', 'live-thread').filter((l) => / SA=/.test(l))).toEqual([
      'G185 X39.2 Z-25 C0 K3 F2 SA=10', 'X38.4 Z-25 C0 K3 SA=10', 'X37.8 Z-25 C0 K3 SA=10', 'X37.4 Z-25 C0 K3 SA=10',
    ]);
    // LG33-019-R22 p. 217: a left-out C counts as C0, so every pass writes the C of the first one.
    const turned = okuma('okuma', 'live-thread', { c: '45' }).filter((l) => / SA=/.test(l));
    expect(turned).toHaveLength(4);
    for (const pass of turned) expect(pass).toContain(' C45 K3 ');
    for (const id of ['live-side-drill', 'live-side-peck-drill', 'live-side-ream']) expect(templateOf('okuma', id).description, id).toMatch(/each with its C: without one the control takes C0/);
    expect(refused('okuma', 'live-thread', 'sa', '21')).toBe(true);
    expect(refused('okuma', 'live-thread', 'sa', '20')).toBe(false);
  });

  it('5h-06, Okuma lathe: a thread pass by pass writes G97 before it, one block per pass and the way back', () => {
    // LG33-019-R22 p. 161-172.
    expect(okuma('okuma', 'thread-passes', { runout: 'M23', x5: '', x4: '18.3' })).toEqual([
      'G97 S800 M3', 'G95', 'G0 X24 Z6 M23', 'G33 X19.4 Z-25 F1.5', 'X18.9', 'X18.5', 'X18.3', 'G0 X24 Z6',
    ]);
    expect(okuma('okuma', 'thread-passes', { kind: 'G31' })[3]).toBe('G31 X19.4 Z-25 F1.5');
    expect(okuma('okuma', 'face-thread-passes')).toEqual([
      'G97 S400 M3', 'G95', 'G0 X84 Z4 M22', 'G32 X40 Z-0.3 F2', 'Z-0.6', 'Z-0.9', 'Z-1.1', 'Z-1.2', 'G0 X84 Z4',
    ]);
  });

  it('5h-06, Okuma lathe: synchronized tapping has the speed before it and no M3', () => {
    expect(okuma('okuma', 'sync-tapping', { coolant: '' })).toEqual(['G97 S300', 'G95', 'G0 X0 Z10', 'G107 X0 Z-18 K5 F1.5 M136']);
    // LG32-164-R30 p. 402 gives no limit for D.
    expect(refused('okuma', 'sync-tapping', 'd', '400')).toBe(false);
    expect(refused('okuma', 'sync-tapping', 's', '10000')).toBe(true);
    expect(refused('okuma', 'sync-tapping', 's', '0')).toBe(true);
  });

  it('5h-06, Okuma lathe: LAP on the face runs from the outside to the centre, and the copy roughing is a choice', () => {
    // LG32-162-R2 p. 44; LG33-019-R22 p. 369: the start point lies further out than the contour.
    const face = okuma('okuma', 'lap-face');
    expect(face.slice(0, 4)).toEqual(['NLAP1 G82', 'G0 X64 Z0', 'G1 X0', 'G80']);
    expect(face[5]).toBe('G0 X68 Z8');
    expect(okuma('okuma', 'lap-rough-finish')[6]).toBe('G85 NLAP1 D3 F0.3 U0.4 W0.2');
    expect(okuma('okuma', 'lap-rough-finish', { kind: 'G86' })[6]).toBe('G86 NLAP1 D3 F0.3 U0.4 W0.2');
  });

  it('5h-06, Okuma machining centre: the new boring templates end with G80, and back boring returns to its start', () => {
    expect(okuma('okuma-mill', 'boring', { code: 'G89' })[0]).toBe(okuma('okuma-mill', 'boring')[0].replace('G85', 'G89'));
    expect(okuma('okuma-mill', 'boring-rapid-out', { p: '0.5' })).toEqual(['G86 X15. Y15. Z-20. R3. P0.5 F110. M54', 'G80']);
    // 11-144: no shift at all is an alarm; M54 goes back to the start point.
    expect(okuma('okuma-mill', 'back-boring')).toEqual(['G87 X15. Y15. Z-20. R-45. Q5. F60. M54', 'G80']);
    expect(refused('okuma-mill', 'back-boring', 'q', '0')).toBe(true);
    expect(templateOf('okuma-mill', 'back-boring').body).not.toMatch(/M52|M53/);
    // 11-123: M54 is modal.
    expect(templateOf('okuma-mill', 'back-boring').description).toMatch(/M54 stays on; write M53 again/);
  });

  it('5h-06, Okuma machining centre: pocket, rim, double grid and MODIN write their words as the control reads them', () => {
    expect(okuma('okuma-mill', 'pocket', { kind: 'PMILR', q: '', k: '', fb: '' })).toEqual(['PMILR X15. Y10. Z-12. I80. J40. P65 R4. D1 F600.']);
    // 11-178: Q is the stock at the sides, always written; there is no FB.
    expect(okuma('okuma-mill', 'rim')).toEqual(['RMILO X15. Y10. Z-10. I90. J60. K0.2 P65 Q3. R4. D1 F500.']);
    expect(refused('okuma-mill', 'rim', 'q', '')).toBe(true);
    for (const id of ['pocket', 'rim']) expect(refused('okuma-mill', id, 'd', '0'), id).toBe(true);
    expect(okuma('okuma-mill', 'double-grid')).toEqual(['DGRDX X50. Y40. I18. J14. K4 P3']);
    expect(okuma('okuma-mill', 'double-grid', { kind: 'DGRDY', q: '-6', r: '7' })).toEqual(['DGRDY X50. Y40. I18. J14. K4 P3 Q-6. R7.']);
    expect(okuma('okuma-mill', 'subprogram-after-moves', { q: '3' })).toEqual(['MODIN O2000 Q3', 'G0 X20. Y15.', 'G0 X80. Y15.', 'MODOUT']);
  });

  it('NC-12: no dwell is labelled in milliseconds without saying that holds on IS-B', () => {
    for (const db of ['fanuc', 'fanuc-lathe']) {
      for (const { where, label } of allLabels(db)) {
        if (/millisecond|\(ms\)/i.test(label)) expect(label, where).toMatch(/IS-B/);
      }
    }
  });

  it('NC-14: the CYCLE95 depth of cut says that radius or diameter has to be checked', () => {
    const mid = templateOf('sinumerik', 'stock-removal').params?.find((p) => p.id === 'mid');
    expect(mid?.label).toMatch(/radius or diameter/i);
  });

  it('NC-15: the Okuma tape header golden is a valid file name, and the name parameters say the control\'s rules', () => {
    expect(golden('okuma', 'program-start').expected.split('\n')[0]).toBe('$PART1.MIN%');
    const ps = templateOf('okuma', 'program-start').params ?? [];
    expect(ps.find((p) => p.id === 'file')?.help).toMatch(/starting with a letter, at most 16/);
    expect(ps.find((p) => p.id === 'prog')?.help).toMatch(/at most four/i);
    expect(templateOf('okuma', 'lap-rough-finish').params?.find((p) => p.id === 'name')?.help).toMatch(/at most four/i);
    expect(templateOf('heidenhain', 'program-start').params?.find((p) => p.id === 'name')?.help).toMatch(/no spaces/i);
  });

  it('T155: the Okuma names are checked as the control takes them (OSP-P300 programming manual)', () => {
    const start = templateOf('okuma', 'program-start');
    const lap = templateOf('okuma', 'lap-rough-finish');
    const keyOf = (t: TemplateDef, id: string, value: string) => validateTemplateValues(t, { ...defaults(t), [id]: value })[id]?.key;
    // The tape header file name: letters and digits, starting with a letter, at most 16.
    expect(keyOf(start, 'file', 'PART1')).toBeUndefined();
    expect(keyOf(start, 'file', 'ABCDEFGHIJKLMNOP')).toBeUndefined();
    expect(keyOf(start, 'file', 'ABCDEFGHIJKLMNOPQ')).toBe('templates.value.tooLong');
    expect(keyOf(start, 'file', '1PART')).toBe('templates.value.charsetName');
    expect(keyOf(start, 'file', 'MY-PART')).toBe('templates.value.charsetName');
    // The program name after O: at most four characters, digits only or a letter first; a name
    // that starts with a digit has no letter (LG33-019-R22 p.16, owner 2026-10-30).
    expect(keyOf(start, 'prog', '1001')).toBeUndefined();
    expect(keyOf(start, 'prog', 'AB12')).toBeUndefined();
    expect(keyOf(start, 'prog', '10001')).toBe('templates.value.tooLong');
    expect(keyOf(start, 'prog', 'A-1')).toBe('templates.value.charsetOkumaProgram');
    expect(keyOf(start, 'prog', '1A01')).toBe('templates.value.charsetOkumaProgram');
    // The LAP contour name: a sequence name, N and at most four letters or digits.
    expect(keyOf(lap, 'name', 'NLAP1')).toBeUndefined();
    expect(keyOf(lap, 'name', 'NLAP12')).toBe('templates.value.tooLong');
    expect(keyOf(lap, 'name', 'N LAP')).toBe('templates.value.charsetName');
  });

  it('T155, owner 2026-10-30: the Klartext program name takes only what the TNC 640 manual allows (letters, digits, _ and -; at most 24)', () => {
    for (const id of ['program-start', 'program-end']) {
      const t = templateOf('heidenhain', id);
      const keyOf = (value: string) => validateTemplateValues(t, { ...defaults(t), name: value }).name?.key;
      expect(keyOf('NEW'), id).toBeUndefined();
      expect(keyOf('PART_12-B'), id).toBeUndefined();
      expect(keyOf('A'.repeat(24)), id).toBeUndefined();
      expect(keyOf('A'.repeat(25)), id).toBe('templates.value.tooLong');
      expect(keyOf('MY PART'), id).toBe('templates.value.charsetFileName');
      expect(keyOf('PART.1'), id).toBe('templates.value.charsetFileName');
    }
  });

  it('NC-17: the R point, the lathe pecks and the tapping feed say what the control does', () => {
    for (const { where, label } of allLabels('fanuc')) expect(label, where).not.toMatch(/^Retract plane$/);
    for (const { where, label } of allLabels('fanuc-lathe')) expect(label, where).not.toMatch(/source controls/);
    expect(lookupCode(DBS.fanuc, 'G83')?.params?.find((p) => p.address === 'R')?.label).toBe('R point: where the feed starts (G99 returns here)');
    const tap = templateOf('fanuc', 'tapping');
    expect(tap.params?.find((p) => p.id === 'pitch')?.label).toBe('Thread pitch (program units)');
    expect(tap.params?.find((p) => p.id === 'f')?.label).toBe('Feed (pitch × speed, per minute)');
    expect(tap.description).toContain('G94 must be in force');
    // G94 is modal: written here it would switch a G95 program to feed per minute for good.
    expect(golden('fanuc', 'tapping').expected).not.toMatch(/G94/);
    expect(tap.body).not.toMatch(/G94/);
  });
});
