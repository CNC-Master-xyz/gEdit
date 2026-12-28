// P3.8: cycle forms (Phase 3 plan §6.11, AD-39). The goldens of `tests/fixtures/cycleforms/`
// (one per dialect: edit, no-op, clear, refusals, insert) run through the real modal index, and
// the rules the goldens do not reach are pinned here.

import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import type { Msg } from '$lib/app/types';
import { hasKey } from '$lib/i18n';
import { blockRange, type InspectInput, type InspectView } from '$lib/core/codes/inspect';
import { loadCodeDb } from '$lib/core/codes/load';
import { lookupCode } from '$lib/core/codes/lookup';
import { resolveCodeDbFiles } from '$lib/core/codes/resolve';
import type { CodeDb } from '$lib/core/codes/types';
import { applyMachine, effectiveMachine } from '$lib/core/machines/effective';
import { withPointlessFeeds } from '$lib/core/machines/fields';
import type { MachineConfig, MachineParams } from '$lib/core/machines/types';
import { ModalIndex } from '$lib/core/nc/modal';
import type { ModalState } from '$lib/core/nc/types';
import { compileProfile } from '$lib/core/profiles/compile';
import { validateProfile } from '$lib/core/profiles/validate';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';
import { profileOf } from '../../../../tests/unit/helpers/profiles';
import { paramsOfBlock } from '$lib/core/codes/blocks';
import { applyCycleForm, CYCLE_FORM_REFUSALS, CYCLE_FORM_WHOLE, cycleEntries, cycleFormAt, cycleFormFor, cycleFormReadings, isDefinition } from './cycleForm';
import type { CycleForm, TemplateEnv } from './types';

const ROOT = join(__dirname, '../../../../tests/fixtures/cycleforms');
const DBS = resolveCodeDbFiles(BUILTIN_CODE_DB_JSON, (dialect, problem) => {
  throw new Error(`${dialect}: ${problem.path}: ${problem.message}`);
});

/** The document's effective view; `machine.numberInput` may name one of the profile's presets. */
function viewOf(profileId: string, machine: Record<string, unknown> | null = null, db?: (db: CodeDb) => CodeDb): InspectView {
  const base = profileOf(profileId);
  let params: Partial<MachineParams> | null = null;
  if (machine) {
    params = { ...machine } as Partial<MachineParams>;
    if (typeof machine.numberInput === 'string') {
      const preset = base.machineParams?.numberInput?.presets.find((p) => p.id === machine.numberInput);
      if (!preset) throw new Error(`${profileId}: no preset ${String(machine.numberInput)}`);
      params.numberInput = preset.value;
    }
  }
  const config: MachineConfig | null = params ? { id: 'm', name: 'Machine', profile: profileId, params } : null;
  const eff = effectiveMachine(base, config, config ? 'document' : 'none', {});
  const applied = applyMachine(base, eff);
  const checked = validateProfile(applied.profile, { applied: true });
  if (!checked.ok) throw new Error(checked.errors.join('; '));
  const loaded = loadCodeDb(DBS[applied.codes]);
  return { profile: checked.profile, cp: compileProfile(checked.profile), db: db ? db(loaded) : loaded, machine: eff };
}

interface Doc {
  input: InspectInput;
  after: ModalState | null;
  lines: string[];
}

/** The document, the cursor and the state after the cursor's block, from the real modal index. */
function docOf(view: InspectView, lines: string[], line: number): Doc {
  const index = new ModalIndex(view.cp, view.db);
  index.reset(lines.length, (n) => lines[n - 1] ?? '');
  while (!index.buildSome(1_000)) {
    // until the whole text is read
  }
  const input: InspectInput = { line, lineCount: lines.length, getLine: (n) => lines[n - 1] ?? '' };
  const { last } = blockRange(input, view.cp);
  return { input, after: index.stateAfter(last), lines };
}

function linesOf(text: string): string[] {
  return text.replace(/\r\n?/g, '\n').split('\n');
}

function envOf(view: InspectView, env: { prevBlockNumber: number | null; numbered: boolean }): TemplateEnv {
  return { cp: view.cp, prevBlockNumber: env.prevBlockNumber, numbered: env.numbered, sys: { date: '', time: '', file: '', stem: '' } };
}

function keyed(errors: Record<string, Msg>): Record<string, string> {
  return Object.fromEntries(Object.entries(errors).map(([k, v]) => [k, v.key]));
}

// ---------------------------------------------------------------------------------------------
// The goldens
// ---------------------------------------------------------------------------------------------

interface Golden {
  $format: 1;
  about: string;
  input: string | string[];
  line: number;
  machine?: Record<string, unknown>;
  insert?: { code: string; env: { prevBlockNumber: number | null; numbered: boolean } };
  form?: { values: Record<string, string>; kept: string[] };
  values: Record<string, string>;
  expected:
    | { first: number; last: number; lines: string[] }
    | { refused: string; params?: Record<string, unknown> }
    | { errors: Record<string, string> };
}

function goldens(): { name: string; profile: string; file: string; golden: Golden }[] {
  const out: { name: string; profile: string; file: string; golden: Golden }[] = [];
  for (const profile of readdirSync(ROOT, { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name).sort()) {
    for (const name of readdirSync(join(ROOT, profile)).filter((f) => f.endsWith('.json')).sort()) {
      const file = join(ROOT, profile, name);
      out.push({ name: `${profile}/${name}`, profile, file, golden: JSON.parse(readFileSync(file, 'utf8')) as Golden });
    }
  }
  return out;
}

describe('the cycle-form goldens (tests/fixtures/cycleforms)', () => {
  const all = goldens();

  it('has a golden for each dialect, an insert for each, and the cases the plan names', () => {
    const names = all.map((g) => g.name);
    for (const profile of ['fanuc-gcode', 'fanuc-lathe', 'heidenhain-klartext', 'sinumerik', 'okuma-osp']) {
      expect(names.some((n) => n.startsWith(`${profile}/`)), profile).toBe(true);
    }
    for (const profile of ['fanuc-gcode', 'heidenhain-klartext', 'sinumerik', 'okuma-osp']) {
      expect(all.some((g) => g.profile === profile && g.golden.insert), `${profile} insert`).toBe(true);
    }
    expect(names).toEqual(
      expect.arrayContaining([
        'fanuc-gcode/f01-g83-edit.json',
        'fanuc-gcode/f01-g83-noop.json',
        'fanuc-gcode/f02-packed-g81.json',
        'fanuc-gcode/pointless-no-machine.json',
        'fanuc-lathe/l01-g71-first-edit.json',
        'fanuc-lathe/l01-g76-second-edit.json',
        'heidenhain-klartext/h01-cycl-def-200-edit.json',
        'heidenhain-klartext/q202-added.json',
        'sinumerik/s02-cycle83-edit.json',
        'okuma-osp/o03-g181-edit.json',
      ]),
    );
  });

  it.each(all.map((g) => [g.name, g] as const))('%s', (_name, { profile, file, golden }) => {
    expect(golden.$format).toBe(1);
    const view = viewOf(profile, golden.machine ?? null);
    const lines = Array.isArray(golden.input) ? golden.input : linesOf(readFileSync(join(dirname(file), golden.input), 'utf8'));
    const doc = docOf(view, lines, golden.line);
    const expected = golden.expected;

    let form: CycleForm;
    if (golden.insert) {
      const entry = lookupCode(view.db, golden.insert.code);
      expect(entry, golden.insert.code).not.toBeNull();
      form = cycleFormFor(entry!, view);
      expect(form.mode).toBe('insert');
      expect(Object.values(form.values).every((v) => v === '')).toBe(true);
    } else {
      const at = cycleFormAt(doc.input, view, doc.after);
      expect(at, 'a cycle at the cursor').not.toBeNull();
      if ('refused' in expected) {
        expect(at).toEqual({ ok: false, reason: expected.params ? { key: expected.refused, params: expected.params } : { key: expected.refused } });
        expect(hasKey(expected.refused)).toBe(true);
        return;
      }
      if (!at!.ok) throw new Error(`refused: ${at!.reason.key}`);
      form = at!.form;
      expect(form.mode).toBe('edit');
      if (golden.form) {
        expect(form.values).toEqual(golden.form.values);
        expect(form.kept).toEqual(golden.form.kept);
      }
      // The fields: one per parameter in database order, keyed by the address (of its block, T119).
      expect(form.fields.map((f) => f.id)).toEqual(paramsOfBlock(form.entry, form.part ?? null).map((p) => p.address));
    }

    const env = golden.insert ? envOf(view, golden.insert.env) : undefined;
    const edit = applyCycleForm(form, golden.values, doc.input, view, doc.after, env);
    if ('errors' in expected) {
      expect(edit.ok).toBe(false);
      if (!edit.ok) {
        expect(keyed(edit.errors)).toEqual(expected.errors);
        for (const key of Object.values(expected.errors)) expect(hasKey(key), key).toBe(true);
      }
      return;
    }
    if ('refused' in expected) throw new Error('a refusal needs a cursor, not an insert');
    expect(edit).toEqual({ ok: true, first: expected.first, last: expected.last, lines: expected.lines });

    // Only the block changes; a no-op gives every byte back.
    if (!golden.insert) {
      const block = doc.lines.slice(expected.first - 1, expected.last);
      const changed = Object.entries(golden.values).some(([k, v]) => (form.values[k] ?? '') !== v.trim());
      if (!changed) expect(edit.ok && edit.lines).toEqual(block);
    }
  });
});

// ---------------------------------------------------------------------------------------------
// The rules the goldens do not reach
// ---------------------------------------------------------------------------------------------

const F01 = linesOf(readFileSync(join(ROOT, '../nc/fanuc/f01-mill-3tools.nc'), 'utf8'));

describe('which cycles (rule 1)', () => {
  it('lists the cycles with parameters in database order, without verify, two-block or parameter-less entries', () => {
    const view = viewOf('okuma-osp');
    const codes = cycleEntries(view.db).map((e) => e.code);
    expect(codes).toContain('G181');
    expect(codes).not.toContain('G107'); // verify
    expect(codes).toContain('G190'); // 5h-06: its words are read now
    expect(cycleEntries(viewOf('okuma-osp-mill').db).map((e) => e.code)).not.toContain('G272'); // no parameters
    const order = view.db.codes.map((e) => e.code);
    expect(codes).toEqual([...codes].sort((a, b) => order.indexOf(a) - order.indexOf(b)));
    expect(cycleEntries(viewOf('heidenhain-klartext').db).map((e) => e.code)).toContain('CYCL DEF 200');
    expect(cycleEntries(viewOf('sinumerik').db).map((e) => e.code)).toContain('CYCLE83');
    // Merge seam (v12/wave): P4b marks Sinumerik's turning cycles `lathe`, so the two machine types differ
    // (before the marks nothing was filtered). The milling cycles stay unmarked (owner 2026-10-22, WX-NC-4):
    // a lathe with driven tools runs POCKET3, SLOT2, …, so the turning profile lists them too.
    const sinumerik = viewOf('sinumerik').db;
    const all = cycleEntries(sinumerik).map((e) => e.code);
    const mill = cycleEntries(sinumerik, 'mill').map((e) => e.code);
    const lathe = cycleEntries(sinumerik, 'lathe').map((e) => e.code);
    const milling = ['CYCLE61', 'POCKET3', 'POCKET4', 'SLOT1', 'SLOT2', 'CYCLE72'];
    expect(mill).toEqual(expect.arrayContaining(['CYCLE83', ...milling]));
    expect(mill).not.toContain('CYCLE95');
    expect(lathe).toEqual(expect.arrayContaining(['CYCLE95', 'CYCLE83', ...milling]));
    expect(cycleEntries(viewOf('sinumerik').db, viewOf('sinumerik').profile.machineType).map((e) => e.code)).toContain('POCKET3');
    // Without a machine type only the unmarked cycles are listed (the rule of the templates); the profiles
    // `sinumerik` (lathe) and `sinumerik-mill` (mill) both carry one.
    expect(all).not.toContain('CYCLE95');
    expect(all).toEqual(expect.arrayContaining(['CYCLE83', ...milling]));
    expect(mill).toEqual(expect.arrayContaining(all));
    expect(lathe).toEqual(expect.arrayContaining(all));
    expect(viewOf('sinumerik').profile.machineType).toBe('lathe');
    expect(viewOf('sinumerik-mill').profile.machineType).toBe('mill');
  });

  it('T144: offers a cycle marked with a machine type to a program of that type only; an unmarked one to all', () => {
    const base = viewOf('sinumerik');
    const marked: CodeDb = {
      ...base.db,
      codes: base.db.codes.map((e) => (e.code === 'CYCLE95' ? { ...e, machineType: 'lathe' } : e.code === 'POCKET3' ? { ...e, machineType: 'mill' } : e)) as CodeDb['codes'],
    };
    const lathe = cycleEntries(marked, 'lathe').map((e) => e.code);
    const mill = cycleEntries(marked, 'mill').map((e) => e.code);
    expect(lathe).toContain('CYCLE95');
    expect(lathe).not.toContain('POCKET3');
    expect(mill).toContain('POCKET3');
    expect(mill).not.toContain('CYCLE95');
    for (const list of [lathe, mill]) expect(list).toContain('CYCLE83');
    // A profile without a machine type sees the unmarked ones only.
    expect(cycleEntries(marked).map((e) => e.code)).not.toContain('CYCLE95');
  });

  it('leaves out a two-block cycle once the database marks it (blocks: 2, P3.6)', () => {
    const flagged = viewOf('fanuc-lathe', null, (db) => ({ ...db, codes: db.codes.map((e) => (['G71', 'G76'].includes(e.code) ? { ...e, blocks: 2 as const } : e)) }));
    const codes = cycleEntries(flagged.db).map((e) => e.code);
    expect(codes).not.toContain('G71');
    expect(codes).not.toContain('G76');
    expect(codes).toContain('G70');
  });

  it('T119: a lone G71 block is the block its words say (P and Q: the second); refused where the database says no parameter\'s block', () => {
    const lines = ['%', 'O2000', 'N10 G50 S2000', 'N20 G71 P100 Q200 U0.4 W0.1 F0.25', 'N30 G0 X100. Z100.'];
    const flagged = viewOf('fanuc-lathe');
    expect(flagged.db.codes.find((e) => e.code === 'G71')?.blocks).toBe(2);
    const b = docOf(flagged, lines, 4);
    const at = cycleFormAt(b.input, flagged, b.after);
    expect(at).toMatchObject({ ok: true, form: { part: 2 } });
    expect(at?.ok && at.form.fields.map((f) => f.id)).toEqual(['P', 'Q', 'U', 'W', 'F', 'S', 'T']);
    // A user database written before B1: two blocks, but no parameter says which block it belongs to.
    const undeclared = viewOf('fanuc-lathe', null, (db) => ({ ...db, codes: db.codes.map((e) => (e.code === 'G71' ? { ...e, params: e.params?.map(({ block: _b, ...p }) => p) } : e)) }));
    const c = docOf(undeclared, lines, 4);
    expect(cycleFormAt(c.input, undeclared, c.after)).toEqual({ ok: false, reason: CYCLE_FORM_REFUSALS.twoBlocks });
  });

  it('T119: each block of a two-block cycle has its own form and its own labels; a block that does not say which it is is refused', () => {
    const lathe = viewOf('fanuc-lathe');
    const lines = ['%', 'O2000', 'N10 G71 U1.5 R0.5', 'N20 G71 P30 Q40 U0.4 W0.1 F0.25', 'N30 G0 X16.', 'N40 G1 X34.'];
    const first = docOf(lathe, lines, 3);
    const one = cycleFormAt(first.input, lathe, first.after);
    if (!one?.ok) throw new Error('refused');
    expect(one.form.part).toBe(1);
    expect(one.form.fields.find((f) => f.id === 'U')?.label).toMatch(/^U — Depth of cut/);
    const second = docOf(lathe, lines, 4);
    const two = cycleFormAt(second.input, lathe, second.after);
    if (!two?.ok) throw new Error('refused');
    expect(two.form.fields.find((f) => f.id === 'U')?.label).toMatch(/^U — Finishing allowance/);
    // The first block's U is changed in the first block only.
    expect(applyCycleForm(one.form, { U: '2.5' }, first.input, lathe, first.after)).toEqual({ ok: true, first: 3, last: 3, lines: ['N10 G71 U2.5 R0.5'] });
    const bare = docOf(lathe, ['%', 'O2000', 'N10 G0 X50.', 'N20 G71', 'N30 G0 X100.'], 4);
    expect(cycleFormAt(bare.input, lathe, bare.after)).toEqual({ ok: false, reason: CYCLE_FORM_REFUSALS.whichBlock });
    expect(hasKey(CYCLE_FORM_REFUSALS.whichBlock.key)).toBe(true);
  });

  it('T119: an edit that would turn one block into the other is refused; a new two-block cycle is not inserted by the form', () => {
    const lathe = viewOf('fanuc-lathe');
    const lines = ['%', 'O2000', 'N20 G71 P100 Q200 U0.4', 'N30 G0 X100.'];
    const doc = docOf(lathe, lines, 3);
    const at = cycleFormAt(doc.input, lathe, doc.after);
    if (!at?.ok) throw new Error('refused');
    expect(at.form.part).toBe(2);
    // Merge seam (v12/wave): P4b marked P and Q of G71/G72/G73 required, so emptying them is refused as
    // missing first. The T119 guard itself (a block that would read as the other) is kept for data that does
    // not require them: the same view with the `required` marks taken off.
    const required = applyCycleForm(at.form, { P: '', Q: '' }, doc.input, lathe, doc.after);
    expect(required.ok === false && keyed(required.errors)).toEqual({ P: 'cycleForm.refused.required', Q: 'cycleForm.refused.required' });
    const loose = {
      ...lathe,
      db: {
        ...lathe.db,
        codes: lathe.db.codes.map((e) => (e.code === 'G71' ? { ...e, params: e.params?.map((p) => ({ ...p, required: undefined })) } : e)) as CodeDb['codes'],
      },
    };
    const looseAt = cycleFormAt(doc.input, loose, doc.after);
    if (!looseAt?.ok) throw new Error('refused');
    // Without P and Q only U is left, which both blocks have: it would read as the first block.
    const edit = applyCycleForm(looseAt.form, { P: '', Q: '' }, doc.input, loose, doc.after);
    expect(edit.ok === false && keyed(edit.errors)).toEqual({ P: 'cycleForm.refused.noWord', Q: 'cycleForm.refused.noWord' });
    const g71 = lookupCode(lathe.db, 'G71')!;
    expect(applyCycleForm(cycleFormFor(g71, lathe), { U: '1.' }, doc.input, lathe, doc.after, envOf(lathe, { prevBlockNumber: 20, numbered: true }))).toEqual({
      ok: false,
      errors: { [CYCLE_FORM_WHOLE]: CYCLE_FORM_REFUSALS.twoBlocks },
    });
  });

  it('refuses a verify entry and one without parameters, and has nothing for a block without a cycle', () => {
    const view = viewOf('okuma-osp', { numberInput: 'okuma-1mm' });
    const verify = docOf(view, ['G107 C10'], 1);
    expect(cycleFormAt(verify.input, view, verify.after)).toEqual({ ok: false, reason: CYCLE_FORM_REFUSALS.verify });
    const mill = viewOf('okuma-osp-mill', { numberInput: 'okuma-1mm' });
    const none = docOf(mill, ['G272 X10'], 1);
    expect(cycleFormAt(none.input, mill, none.after)).toEqual({ ok: false, reason: CYCLE_FORM_REFUSALS.noParams });
    const plain = docOf(view, ['G00 X50 Z5'], 1);
    expect(cycleFormAt(plain.input, view, plain.after)).toBeNull();
    const fanuc = viewOf('fanuc-gcode');
    const after = docOf(fanuc, F01, 45); // after G80
    expect(cycleFormAt(after.input, fanuc, after.after)).toBeNull();
    const empty: InspectInput = { line: 1, lineCount: 0, getLine: () => '' };
    expect(cycleFormAt(empty, fanuc, null)).toBeNull();
  });

  it('refuses a block too long to edit in a form', () => {
    const view = viewOf('fanuc-gcode');
    const long = docOf(view, [`G81 X1. Y1. Z-1. R1. F100. (${'X'.repeat(5000)})`], 1);
    expect(cycleFormAt(long.input, view, long.after)).toEqual({ ok: false, reason: CYCLE_FORM_REFUSALS.tooLong });
  });

  it('every refusal and error it answers has an English text', () => {
    for (const msg of Object.values(CYCLE_FORM_REFUSALS)) expect(hasKey(msg.key), msg.key).toBe(true);
  });
});

describe('the fields (rule 3)', () => {
  it('labels each field with its address and the database label, typed by its parameter', () => {
    const view = viewOf('fanuc-gcode');
    const doc = docOf(view, F01, 39);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error('no form');
    const q = at.form.fields.find((f) => f.id === 'Q');
    expect(q).toMatchObject({ id: 'Q', type: 'number', label: 'Q — Peck depth', required: true, min: 0.000001, default: '4.' });
    expect(at.form.fields.find((f) => f.id === 'K')).toMatchObject({ type: 'integer', default: '' });
  });

  it('types a count that is a real number (`decimals`) as a number, not a whole one (B1 fix NC, NC-06)', () => {
    const real = (db: CodeDb): CodeDb => ({
      ...db,
      codes: db.codes.map((e) => ({ ...e, params: e.params?.map((p) => (p.address === 'K' && p.unit === 'count' ? { ...p, decimals: true } : p)) })),
    });
    const view = viewOf('fanuc-gcode', null, real);
    const doc = docOf(view, F01, 39);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error('no form');
    expect(at.form.fields.find((f) => f.id === 'K')).toMatchObject({ type: 'number' });
  });

  it('shows a value written as a variable, an expression or a word read-only, and keeps it', () => {
    const view = viewOf('fanuc-gcode');
    const lines = ['%', 'O1000', 'N20 G98 G83 X1. Y1. Z#101 R2. Q4. F100. H5'];
    const doc = docOf(view, lines, 3);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error('no form');
    expect(at.form.fields.find((f) => f.id === 'Z')).toMatchObject({ type: 'text', readOnly: true, default: '#101' });
    expect(at.form.kept).toEqual(['H5']);
    const changed = applyCycleForm(at.form, { Z: '-5.' }, doc.input, view, doc.after);
    expect(changed).toEqual({ ok: false, errors: { Z: CYCLE_FORM_REFUSALS.variable } });
    const other = applyCycleForm(at.form, { Q: '3.' }, doc.input, view, doc.after);
    expect(other).toEqual({ ok: true, first: 3, last: 3, lines: ['N20 G98 G83 X1. Y1. Z#101 R2. Q3. F100. H5'] });

    const k = viewOf('heidenhain-klartext');
    const kl = ['0 BEGIN PGM X MM', '1 CYCL DEF 200 DRILLING ~', '   Q200=2 ;C ~', '   Q201=-15 ;D ~', '   Q206=FAUTO ;F ~', '   Q202=5 ;P ~', '   Q210=0 ;T ~', '   Q203=+0 ;S ~', '   Q204=50 ;C2 ~', '   Q211=0 ;B', '2 END PGM X MM'];
    const kd = docOf(k, kl, 2);
    const ka = cycleFormAt(kd.input, k, kd.after);
    if (!ka?.ok) throw new Error('no form');
    expect(ka.form.fields.find((f) => f.id === 'Q206')).toMatchObject({ readOnly: true, default: 'FAUTO' });
  });

  it('shows the text that stands in the place of a target, and does not write a second one beside it (5h-34)', () => {
    for (const [profile, head, mark, more] of [
      ['heidenhain-klartext', '1 TCH PROBE 1410 PROBING ON EDGE ~', ' ~', '2 END PGM X MM'],
      ['heidenhain-iso', 'N10 G1410 PROBING ON EDGE', '', 'N20 M30 *'],
    ]) {
      const view = viewOf(profile);
      const lines = [profile === 'heidenhain-iso' ? '%X G71 *' : '0 BEGIN PGM X MM', head, `Q1100=+0${mark}`, `QS1101="?30"${mark}`, `Q1102=-5${mark}`, 'Q372=+1', more];
      const doc = docOf(view, lines, 3);
      const at = cycleFormAt(doc.input, view, doc.after);
      if (!at?.ok) throw new Error(`${profile}: no form`);
      expect(at.form.values, profile).toMatchObject({ Q1100: '+0', Q1101: 'QS1101="?30"', Q1102: '-5' });
      expect(at.form.fields.find((f) => f.id === 'Q1101'), profile).toMatchObject({ type: 'text', readOnly: true });
      expect(at.form.kept.join(' '), profile).not.toContain('1101');
      const out = applyCycleForm(at.form, { ...at.form.values, Q1100: '1' }, doc.input, view, doc.after);
      expect(out.ok && out.lines[1], profile).toMatch(/^Q1100=\+?1/);
      expect(out.ok && out.lines.join('\n'), profile).toContain(`QS1101="?30"${mark}`);
    }
  });

  it('refuses a cut probing cycle with its line, and has no form for an old one (5h-34)', () => {
    const k = viewOf('heidenhain-klartext');
    const at = (lines: string[], line: number): ReturnType<typeof cycleFormAt> => {
      const doc = docOf(k, lines, line);
      return cycleFormAt(doc.input, k, doc.after);
    };
    for (const [name, code, first, second] of [
      ['410 DATUM INSIDE RECTAN.', 'TCH PROBE 410', 'Q321=+50', 'Q322=+50'],
      ['1410 PROBING ON EDGE', 'TCH PROBE 1410', 'QS1100="?50"', 'Q1101=+0'],
    ]) {
      const comment = ['0 BEGIN PGM X MM', `1 TCH PROBE ${name} ~`, `${first} ~`, '; second axis', second, '2 END PGM X MM'];
      const mark = ['0 BEGIN PGM X MM', `1 TCH PROBE ${name} ~`, first, second, '2 END PGM X MM'];
      for (const line of [2, 3, 5]) expect(at(comment, line), code).toEqual({ ok: false, reason: { key: 'cycleForm.refused.cut', params: { line: 4, code } } });
      for (const line of [2, 3, 4]) expect(at(mark, line), code).toEqual({ ok: false, reason: { key: 'cycleForm.refused.cutMark', params: { line: 3, code } } });
    }
    const old = ['0 BEGIN PGM X MM', '1 TCH PROBE 0.0 REF. PLANE Q5 X-', '2 TCH PROBE 0.1 X+5 Y+0 Z-5', '3 L Z+100 R0 FMAX', '4 END PGM X MM'];
    for (const line of [2, 3]) expect(at(old, line)).toBeNull();
  });

  it('opens a probing cycle and writes its words (5h-34)', () => {
    const k = viewOf('heidenhain-klartext');
    const offered = cycleEntries(k.db).map((e) => e.code);
    expect(offered).toEqual(expect.arrayContaining(['TCH PROBE 410', 'TCH PROBE 1410', 'CYCL DEF 20']));
    // Words of their own in numbered sub-blocks: no form writes them.
    for (const code of ['TCH PROBE 0', 'TCH PROBE 31', 'CYCL DEF 32']) expect(offered, code).not.toContain(code);
    const kl = ['0 BEGIN PGM X MM', '1 TCH PROBE 417 DATUM IN TS AXIS ~', '   Q263=+25 ;X ~', '   Q264=+30 ;Y ~', '   Q294=+25 ;Z ~', '   Q320=0 ;SET-UP ~', '   Q260=+50 ;HEIGHT ~', '   Q305=0 ;NUMBER ~', '   Q333=+0 ;DATUM ~', '   Q303=+1 ;TRANSFER', '2 END PGM X MM'];
    const doc = docOf(k, kl, 2);
    const at = cycleFormAt(doc.input, k, doc.after);
    if (!at?.ok) throw new Error('no form');
    expect(at.form.fields.map((f) => f.id)).toEqual(['Q263', 'Q264', 'Q294', 'Q320', 'Q260', 'Q305', 'Q333', 'Q303']);
    const changed = applyCycleForm(at.form, { Q264: '31' }, doc.input, k, doc.after);
    expect(changed.ok && changed.lines.join('\n')).toContain('1 TCH PROBE 417 DATUM IN TS AXIS ~');
    expect(changed.ok && changed.lines.join('\n')).toMatch(/Q264=\+?31 ;Y ~/);

    // DIN/ISO: a written value is changed where it stands.
    const g = viewOf('heidenhain-iso');
    const gd = docOf(g, ['%T G71 *', 'N10 G417 Q263=+25 Q264=+30 Q294=+25 Q320=0 Q260=+50 Q305=0 Q333=+0 Q303=+1 *', 'N99999999 %T G71 *'], 2);
    const ga = cycleFormAt(gd.input, g, gd.after);
    if (!ga?.ok) throw new Error('no form');
    const other = applyCycleForm(ga.form, { Q264: '31' }, gd.input, g, gd.after);
    expect(other.ok && other.lines.join('\n')).toMatch(/^N10 G417 Q263=\+25 Q264=\+?31 Q294=\+25 /);
  });

  it('refuses what is no number, a value under the minimum and a fraction in a count', () => {
    const view = viewOf('fanuc-gcode');
    const doc = docOf(view, F01, 39);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error('no form');
    const r = applyCycleForm(at.form, { Q: 'abc', F: '-5', K: '1.5' }, doc.input, view, doc.after);
    expect(r.ok === false && keyed(r.errors)).toEqual({ Q: 'inspector.why.notANumber', F: 'inspector.why.min', K: 'inspector.why.wholeNumber' });
  });

  it('a value typed as a number is taken as its text; a value not given is unchanged', () => {
    const view = viewOf('fanuc-gcode');
    const doc = docOf(view, F01, 39);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error('no form');
    expect(applyCycleForm(at.form, { R: 2.5, K: 3 }, doc.input, view, doc.after)).toEqual({
      ok: true,
      first: 39,
      last: 39,
      lines: ['G98 G83 X20. Y60. Z-18. R2.5 Q4. F240. K3'],
    });
    expect(applyCycleForm(at.form, { R: undefined }, doc.input, view, doc.after)).toMatchObject({ ok: true, lines: [F01[38]] });
  });
});

describe('writing back (rules 4–8)', () => {
  it('refuses when the block changed since the form was read', () => {
    const view = viewOf('fanuc-gcode');
    const doc = docOf(view, F01, 39);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error('no form');
    const moved = docOf(view, ['(NEW LINE)', ...F01], 39);
    expect(applyCycleForm(at.form, { Q: '5' }, moved.input, view, moved.after)).toEqual({ ok: false, errors: { [CYCLE_FORM_WHOLE]: CYCLE_FORM_REFUSALS.changed } });
    const gone = docOf(view, F01.slice(0, 20), 10);
    expect(applyCycleForm(at.form, { Q: '5' }, gone.input, view, gone.after)).toEqual({ ok: false, errors: { [CYCLE_FORM_WHOLE]: CYCLE_FORM_REFUSALS.changed } });
  });

  it('removes a cleared optional word with one space, the one after it, else the one before', () => {
    const view = viewOf('fanuc-gcode');
    const lines = ['%', 'O1000', 'N20 G98 G81 X1. Y1. Z-5. R2. F100. K2'];
    const doc = docOf(view, lines, 3);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error('no form');
    expect(applyCycleForm(at.form, { X: '', K: '' }, doc.input, view, doc.after)).toEqual({
      ok: true,
      first: 3,
      last: 3,
      lines: ['N20 G98 G81 Y1. Z-5. R2. F100.'],
    });
  });

  it('adds a point to a new length only where the profile point is significant', () => {
    // Fanuc mill (significant): `X5` → `X5.`; Sinumerik and Okuma: as typed.
    const view = viewOf('fanuc-gcode');
    const doc = docOf(view, ['%', 'O1000', 'N20 G98 G81 Z-5. R2. F100.'], 3);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error('no form');
    expect(applyCycleForm(at.form, { X: '5', Y: '-2.5' }, doc.input, view, doc.after)).toMatchObject({ ok: true, lines: ['N20 G98 G81 Z-5. R2. F100. X5. Y-2.5'] });
  });

  describe('a feed counted in steps where the lengths are whole units', () => {
    /** A machine with the profile's preset `lengths` and its point-less-feeds choice `feeds`, as the machine form stores it. */
    function machineOf(profileId: string, lengths: string, feeds: string): Record<string, unknown> {
      const input = profileOf(profileId).machineParams?.numberInput;
      const preset = input?.presets.find((p) => p.id === lengths);
      const choice = input?.pointlessFeeds?.choices.find((c) => c.value === feeds);
      if (!preset || !choice) throw new Error(`${profileId}: ${lengths} / ${feeds}`);
      return { numberInput: withPointlessFeeds(preset.value, choice) };
    }

    function edited(view: InspectView, block: string, values: Record<string, string>, mode = 'G94') {
      const doc = docOf(view, ['%', 'O1000', `N10 ${mode} G0 X0. Y0.`, block], 4);
      const at = cycleFormAt(doc.input, view, doc.after);
      if (!at?.ok) throw new Error('no form');
      const edit = applyCycleForm(at.form, values, doc.input, view, doc.after);
      return { edit, lines: edit.ok ? edit.lines : edit.errors, readings: cycleFormReadings(edit, doc.input, view, doc.after) };
    }

    it('writes a new feed with its point: Haas settings 162 on and 77 off, Brother user parameters', () => {
      // Haas mill operator's manual, settings 77 and 162; Brother CNC-C00 NC programming manual,
      // "Program feed rate unit": without its point F200 is 0.02 mm/min (Haas) or 2 mm/min (Brother).
      for (const [profile, lengths, feeds] of [
        ['haas', 'setting-162-on', 'setting-77-off'],
        ['brother', 'whole-units', 'smallest-step'],
        ['brother', 'whole-units', 'fine-step'],
      ]) {
        const view = viewOf(profile, machineOf(profile, lengths, feeds));
        const { lines, readings } = edited(view, 'N20 G98 G81 X1. Y1. Z-5. R2.', { F: '200' });
        expect(lines, `${profile} ${feeds}`).toEqual(['N20 G98 G81 X1. Y1. Z-5. R2. F200.']);
        expect(readings, `${profile} ${feeds}`).toEqual({});
        // The new cycle too; a length keeps the form it was typed in, as before.
        const at = docOf(view, ['O1000', 'N10 G94 G0 X0. Y0.'], 2);
        const entry = lookupCode(view.db, 'G81');
        if (!entry) throw new Error('G81');
        const env = envOf(view, { prevBlockNumber: 10, numbered: true });
        const inserted = applyCycleForm(cycleFormFor(entry, view), { Z: '-5', R: '2', F: '200' }, at.input, view, at.after, env);
        expect(inserted.ok && inserted.lines[0], `${profile} ${feeds}`).toMatch(/ Z-5 R2 F200\.$/);
      }
    });

    it('does so for a feed under a letter of its own, which has no reading in the form', () => {
      // CNC-C00 NC programming manual, p. 156: E of G81 and G82 is the feed for the first part W.
      const block = 'N20 G98 G81 X1. Y1. Z-5. R2. W2. F300.';
      for (const [lengths, feeds] of [['whole-units', 'smallest-step'], ['smallest-step', 'as-number-input']]) {
        expect(edited(viewOf('brother', machineOf('brother', lengths, feeds)), block, { E: '80' }).lines, `${lengths} ${feeds}`).toEqual([`${block} E80.`]);
      }
      expect(edited(viewOf('brother', machineOf('brother', 'whole-units', 'as-number-input')), block, { E: '80' }).lines).toEqual([`${block} E80`]);
      // Without a machine the point settles it: E80. is 80 on every preset.
      expect(edited(viewOf('brother'), block, { E: '80' }).lines).toEqual([`${block} E80.`]);
    });

    it('without a machine still asks for one where the feed has a reading', () => {
      expect(edited(viewOf('brother'), 'N20 G98 G81 X1. Y1. Z-5. R2.', { F: '200' }).lines).toMatchObject({ F: { key: 'inspector.why.needsMachine' } });
      expect(edited(viewOf('brother'), 'N20 G98 G81 X1. Y1. Z-5. R2.', { F: '200.' }).lines).toEqual(['N20 G98 G81 X1. Y1. Z-5. R2. F200.']);
    });

    it('keeps a point typed into a word that counts steps without one', () => {
      // The number form of the word dropped a bare point: 5. became Q5, 0.005 mm, while 5.0 was kept.
      const fanuc = viewOf('fanuc-gcode', { numberInput: 'is-b' });
      const { lines, readings } = edited(fanuc, 'N20 G98 G83 X1. Y1. Z-5000 R2. Q4000 F100', { Z: '-7.', Q: '5.', F: '150.' });
      expect(lines).toEqual(['N20 G98 G83 X1. Y1. Z-7. R2. Q5. F150']);
      expect(readings).toEqual({});
      const haas = viewOf('haas', machineOf('haas', 'setting-162-on', 'setting-77-off'));
      expect(edited(haas, 'N20 G98 G81 X1. Y1. Z-5 R2 F1500000', { Z: '-7.', F: '200.' }).lines).toEqual(['N20 G98 G81 X1. Y1. Z-7 R2 F200.']);
      const brother = viewOf('brother', machineOf('brother', 'whole-units', 'smallest-step'));
      expect(edited(brother, 'N20 G98 G81 X1. Y1. Z-5. R2. W2. F300. E8000', { E: '90.' }).lines).toEqual(['N20 G98 G81 X1. Y1. Z-5. R2. W2. F300. E90.']);
    });

    it('leaves the feed as typed where the point changes nothing', () => {
      for (const [profile, lengths, feeds] of [
        ['haas', 'setting-162-on', 'setting-77-on'],
        ['brother', 'whole-units', 'as-number-input'],
        ['fanuc-gcode', 'calculator', 'standard'],
      ]) {
        const view = viewOf(profile, machineOf(profile, lengths, feeds));
        expect(edited(view, 'N20 G98 G81 X1. Y1. Z-5. R2.', { F: '200' }).lines, profile).toEqual(['N20 G98 G81 X1. Y1. Z-5. R2. F200']);
      }
      // Okuma in units of 1 micrometre multiplies a number with a point too.
      const view = viewOf('okuma-osp-mill', { numberInput: 'okuma-1um' });
      expect(edited(view, 'N20 G81 X1. Y1. Z-5. R2.', { F: '200' }).lines).toEqual(['N20 G81 X1. Y1. Z-5. R2. F200']);
    });

    it('rewrites a feed that is there in its own form, and says how the machine reads it', () => {
      const view = viewOf('haas', machineOf('haas', 'setting-162-on', 'setting-77-off'));
      expect(edited(view, 'N20 G98 G81 X1. Y1. Z-5. R2. F150.', { F: '200' }).lines).toEqual(['N20 G98 G81 X1. Y1. Z-5. R2. F200.']);
      const steps = edited(view, 'N20 G98 G81 X1. Y1. Z-5. R2. F1500000', { F: '2000000' });
      expect(steps.lines).toEqual(['N20 G98 G81 X1. Y1. Z-5. R2. F2000000']);
      expect(steps.readings.F).toEqual({ key: 'cycleForm.withoutPoint', params: { literal: '2000000', value: '200 mm/min' } });
    });
  });

  it('every message an edit answers has an English text', () => {
    const view = viewOf('fanuc-gcode');
    const doc = docOf(view, F01, 39);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error('no form');
    const r = applyCycleForm(at.form, { Q: 'x', F: '', K: '0.5', Z: '-1' }, doc.input, view, doc.after);
    expect(r.ok).toBe(false);
    if (!r.ok) for (const msg of Object.values(r.errors)) expect(hasKey(msg.key), msg.key).toBe(true);
  });

  it('is pure: the same call twice gives the same edit and leaves the form as it was', () => {
    const view = viewOf('sinumerik');
    const lines = linesOf(readFileSync(join(ROOT, '../nc/sinumerik/s02-drill.MPF'), 'utf8'));
    const doc = docOf(view, lines, 12);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error('no form');
    const before = JSON.stringify(at.form);
    const a = applyCycleForm(at.form, { DP: '-40' }, doc.input, view, doc.after);
    const b = applyCycleForm(at.form, { DP: '-40' }, doc.input, view, doc.after);
    expect(a).toEqual(b);
    expect(JSON.stringify(at.form)).toBe(before);
  });
});

// ---------------------------------------------------------------------------------------------
// P3b fix NC (plan §7 #253 ff.)
// ---------------------------------------------------------------------------------------------

describe('P3b fix NC', () => {
  /** The form at `line` of `lines`, or a thrown error. */
  function formAt(view: InspectView, lines: string[], line: number): { form: CycleForm; doc: Doc } {
    const doc = docOf(view, lines, line);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error(`no form: ${JSON.stringify(at)}`);
    return { form: at.form, doc };
  }

  it('NC-06: Edit Cycle refuses a positive Klartext depth', () => {
    const view = viewOf('heidenhain-klartext');
    const lines = ['0 BEGIN PGM X MM', '1 CYCL DEF 200 DRILLING ~', '   Q200=2 ;C ~', '   Q201=-15 ;D ~', '   Q206=150 ;F ~', '   Q202=5 ;P ~', '   Q210=0 ;T ~', '   Q203=+0 ;S ~', '   Q204=50 ;C2 ~', '   Q211=0 ;B', '2 END PGM X MM'];
    const { form, doc } = formAt(view, lines, 2);
    const r = applyCycleForm(form, { Q201: '15' }, doc.input, view, doc.after);
    expect(r.ok === false && keyed(r.errors)).toEqual({ Q201: 'inspector.why.max' });
    expect(applyCycleForm(form, { Q201: '-20' }, doc.input, view, doc.after)).toMatchObject({ ok: true });
  });

  /** Inserts `code` with `values` at `line` of `lines`; the edit and the program after it. */
  function inserted(profile: string, lines: string[], line: number, code: string, values: Record<string, string>, env: { prevBlockNumber: number | null; numbered: boolean }, machine: Record<string, unknown> | null = null) {
    const view = viewOf(profile, machine);
    const doc = docOf(view, lines, line);
    const entry = lookupCode(view.db, code);
    if (!entry) throw new Error(code);
    const edit = applyCycleForm(cycleFormFor(entry, view), values, doc.input, view, doc.after, envOf(view, env));
    const after = edit.ok ? [...lines.slice(0, edit.first - 1), ...edit.lines, ...lines.slice(edit.first - 1)] : lines;
    return { edit, after, view, doc };
  }

  it('NC-05: an inserted modal cycle is cancelled in a block of its own, so the next bare position is no hole', () => {
    const lines = ['O1000', 'N10 G90 G54 G0 X0. Y0.', 'N20 X5. Y6.', 'N30 X50. Y50.'];
    const { edit, after, view } = inserted('fanuc-gcode', lines, 3, 'G83', { Z: '-7.5', R: '2', Q: '3.', F: '120' }, { prevBlockNumber: 20, numbered: true });
    expect(edit).toEqual({ ok: true, first: 4, last: 3, lines: ['N30 G83 Z-7.5 R2. Q3. F120.', 'N40 G80'] });
    const next = docOf(view, after, after.indexOf('N30 X50. Y50.') + 1);
    expect(next.after?.activeCycle ?? null).toBeNull();
    // Okuma: G180, alone in its block.
    const okuma = inserted('okuma-osp', ['$O03.MIN%', 'G00 X50 Z5 C0'], 2, 'G181', { X: '50', Z: '-12', C: '0', K: '3', F: '120' }, { prevBlockNumber: null, numbered: false }, { numberInput: 'okuma-1mm' });
    expect(okuma.edit).toMatchObject({ ok: true, lines: ['G181 X50 Z-12 C0 K3 F120', 'G180'] });
    // A Sinumerik call and a Klartext definition are not modal cycles: one block, as before.
    const sin = inserted('sinumerik', ['N10 G0 X0 Z5'], 1, 'CYCLE83', { RTP: '5', RFP: '0', SDIS: '2', DP: '-30' }, { prevBlockNumber: 10, numbered: true });
    expect(sin.edit).toMatchObject({ ok: true, lines: ['N20 CYCLE83(5,0,2,-30)'] });
  });

  it('SK-01: no cycle is inserted where another one is still on', () => {
    const lines = ['O1000', 'N10 G90 G0 X0. Y0.', 'N20 G98 G83 X1. Y1. Z-5. R2. Q3. F100.', 'N30 M8', 'N40 X50. Y50.', 'N50 G80'];
    const { edit } = inserted('fanuc-gcode', lines, 4, 'G84', { Z: '-10', R: '2', F: '100' }, { prevBlockNumber: 30, numbered: true });
    expect(edit).toEqual({ ok: false, errors: { [CYCLE_FORM_WHOLE]: { key: 'cycleForm.refused.insideCycle', params: { code: 'G83', line: 3, cancel: 'G80' } } } });
    expect(hasKey('cycleForm.refused.insideCycle')).toBe(true);
    // After the G80 the same insert is taken.
    expect(inserted('fanuc-gcode', lines, 6, 'G84', { Z: '-10', R: '2', F: '100' }, { prevBlockNumber: 50, numbered: true }).edit.ok).toBe(true);
  });

  it('NC-11: an Okuma one-block cycle written in two adjacent blocks opens a form on each; a Fanuc lathe pair opens the form of one block', () => {
    const view = viewOf('okuma-osp', { numberInput: 'okuma-1mm' });
    const lines = ['$O1.MIN%', 'N10 G0 X0 Z5', 'N20 G74 X0 Z-5 D2', 'N30 G74 X0 Z-12 D3 F0.12', 'N40 G0 Z5'];
    for (const line of [3, 4]) {
      const doc = docOf(view, lines, line);
      expect(cycleFormAt(doc.input, view, doc.after), `line ${line}`).toMatchObject({ ok: true });
    }
    // The Fanuc lathe pairs are two-block cycles by the database: the form of the block at the cursor (T119).
    const lathe = viewOf('fanuc-lathe');
    const pair = docOf(lathe, ['%', 'O2000', 'N10 G71 U1.5 R0.5', 'N20 G71 P30 Q40 U0.4 W0.1 F0.25', 'N30 G0 X16.', 'N40 G1 X34.'], 3);
    expect(cycleFormAt(pair.input, lathe, pair.after)).toMatchObject({ ok: true, form: { part: 1 } });
  });

  it('5h-02: the deep-hole words LD and LK of the Okuma synchronized tapping are read, changed, added and inserted', () => {
    const view = viewOf('okuma-osp', { numberInput: 'okuma-1mm' });
    const { form, doc } = formAt(view, ['N10 G0 X60 Z5', 'N20 G178 X50 Z-20 K3 F1200 L10 LD5 LK1', 'N30 G180'], 2);
    expect(form.values).toMatchObject({ L: '10', LD: '5', LK: '1' });
    expect(form.kept).toEqual([]);
    expect(applyCycleForm(form, { LD: '4' }, doc.input, view, doc.after)).toMatchObject({ ok: true, lines: ['N20 G178 X50 Z-20 K3 F1200 L10 LD4 LK1'] });
    expect(applyCycleForm(form, { LK: '' }, doc.input, view, doc.after)).toMatchObject({ ok: true, lines: ['N20 G178 X50 Z-20 K3 F1200 L10 LD5'] });
    const short = formAt(view, ['N10 G0 X60 Z5', 'N20 G179 X50 Z-20 K3 F1200', 'N30 G180'], 2);
    expect(applyCycleForm(short.form, { LD: '5', LK: '1' }, short.doc.input, view, short.doc.after)).toMatchObject({
      ok: true,
      lines: ['N20 G179 X50 Z-20 K3 F1200 LD5 LK1'],
    });
  });

  it('5h-03: an Okuma groove without F can be edited, and its peck D cannot be cleared', () => {
    const view = viewOf('okuma-osp', { numberInput: 'okuma-1mm' });
    const { form, doc } = formAt(view, ['G95 G1 X60 Z5 F0.1', 'G73 X40 Z-20 K3 D2'], 2);
    const required = form.fields.filter((f) => f.required).map((f) => f.id);
    // The feed in force from the block above is a legal form, so the empty F asks for nothing.
    expect(required).toEqual(['X', 'Z', 'D']);
    expect(applyCycleForm(form, { K: '4' }, doc.input, view, doc.after)).toMatchObject({ ok: true, lines: ['G73 X40 Z-20 K4 D2'] });
    const cleared = applyCycleForm(form, { D: '' }, doc.input, view, doc.after);
    expect(cleared).toMatchObject({ ok: false });
    if (!cleared.ok) expect(keyed(cleared.errors)).toEqual({ D: 'cycleForm.refused.required' });
  });

  it('5h-03: a second Okuma G183 without its own peck D can still be edited', () => {
    const view = viewOf('okuma-osp', { numberInput: 'okuma-1mm' });
    const { form, doc } = formAt(view, ['G94 G0 X60 Z5', 'G183 X30 Z-24 C0 K3 D6 F120', 'G183 X30 Z-24 C90 K3'], 3);
    expect(form.fields.filter((f) => f.required)).toEqual([]);
    expect(applyCycleForm(form, { K: '4' }, doc.input, view, doc.after)).toMatchObject({ ok: true, lines: ['G183 X30 Z-24 C90 K4'] });
  });

  it('NC-16: a value written as a variable is refused when it is changed, in every layout', () => {
    const view = viewOf('sinumerik');
    const { form, doc } = formAt(view, ['N10 G0 X0 Z5', 'N30 CYCLE81(R1,0,2,-35)'], 2);
    expect(applyCycleForm(form, { RTP: '50' }, doc.input, view, doc.after)).toEqual({ ok: false, errors: { RTP: CYCLE_FORM_REFUSALS.variable } });
    expect(applyCycleForm(form, { RTP: '' }, doc.input, view, doc.after)).toEqual({ ok: false, errors: { RTP: CYCLE_FORM_REFUSALS.variable } });
    expect(applyCycleForm(form, { DP: '-40' }, doc.input, view, doc.after)).toMatchObject({ ok: true, lines: ['N30 CYCLE81(R1,0,2,-40)'] });
  });

  it('NC-13: with a machine, a value with more decimals than the increment is refused (the control would round it)', () => {
    const view = viewOf('fanuc-gcode', { numberInput: 'is-b' });
    const { form, doc } = formAt(view, F01, 39);
    const r = applyCycleForm(form, { R: '0.0005' }, doc.input, view, doc.after);
    expect(r.ok === false && keyed(r.errors)).toEqual({ R: 'machines.numbers.rounded' });
    expect(applyCycleForm(form, { R: '2.125' }, doc.input, view, doc.after)).toMatchObject({ ok: true });
    // A new word too.
    const k = applyCycleForm(form, { K: '' , Z: '-18.0001' }, doc.input, view, doc.after);
    expect(k.ok === false && keyed(k.errors)).toEqual({ Z: 'machines.numbers.rounded' });
    const ins = inserted('fanuc-gcode', ['O1000', 'N10 G0 X0. Y0.'], 2, 'G81', { Z: '-5.0005', R: '2', F: '100' }, { prevBlockNumber: 10, numbered: true }, { numberInput: 'is-b' });
    expect(ins.edit.ok === false && keyed(ins.edit.errors)).toEqual({ Z: 'machines.numbers.rounded' });
    // Without a machine nothing is guessed: as before.
    const none = viewOf('fanuc-gcode');
    const plain = formAt(none, F01, 39);
    expect(applyCycleForm(plain.form, { R: '0.0005' }, plain.doc.input, none, plain.doc.after)).toMatchObject({ ok: true });
  });

  it('T146: the readings follow the values as typed, for the live hook of the form', () => {
    const view = viewOf('fanuc-gcode', { numberInput: 'is-b' });
    const { form, doc } = formAt(view, ['%', 'O1000', 'N20 G98 G83 X1. Y1. Z-5. R2. Q4000 F100.'], 3);
    const now = (Q: string) => cycleFormReadings(applyCycleForm(form, { Q }, doc.input, view, doc.after), doc.input, view, doc.after).Q;
    expect(now('5000')).toEqual({ key: 'cycleForm.withoutPoint', params: { literal: '5000', value: '5 mm' } });
    expect(now('2500')).toEqual({ key: 'cycleForm.withoutPoint', params: { literal: '2500', value: '2.5 mm' } });
    // A refused edit reads nothing.
    expect(cycleFormReadings(applyCycleForm(form, { Q: 'x' }, doc.input, view, doc.after), doc.input, view, doc.after)).toEqual({});
    // An inserted block: the word gets its point where it is a length, and reads as written.
    const ins = inserted('fanuc-gcode', ['O1000', 'N10 G0 X0. Y0.'], 2, 'G83', { Z: '-5', R: '2', Q: '3', F: '100' }, { prevBlockNumber: 10, numbered: true }, { numberInput: 'is-b' });
    expect(cycleFormReadings(ins.edit, ins.doc.input, ins.view, ins.doc.after)).toEqual({});
  });

  it('NC-08: a word written without a point says what it reads as on the machine', () => {
    const view = viewOf('fanuc-gcode', { numberInput: 'is-b' });
    const { form } = formAt(view, ['%', 'O1000', 'N20 G98 G83 X1. Y1. Z-5. R2. Q4000 F100.'], 3);
    expect(form.readings?.Q).toEqual({ key: 'cycleForm.withoutPoint', params: { literal: '4000', value: '4 mm' } });
    expect(hasKey('cycleForm.withoutPoint')).toBe(true);
    const pointed = formAt(view, ['%', 'O1000', 'N20 G98 G83 X1. Y1. Z-5. R2. Q4. F100.'], 3);
    expect(pointed.form.readings?.Q).toBeUndefined();
  });
});

// 5c-04: a word whose address has two letters is written with `=` where the control reads it only
// so (Okuma `FA=`, `FB=`, `DA=`). Written like a letter address, `FA100` is no FA word, and the
// form refused the value.
describe('a new word whose address is written with = (5c-04)', () => {
  // A machine is chosen where an added length or dwell would else be refused for want of one.
  const mill = viewOf('okuma-osp-mill', { numberInput: 'okuma-1mm' });
  const lathe = viewOf('okuma-osp', { numberInput: 'okuma-1mm' });

  function edit(view: InspectView, line: string, values: Record<string, string>): unknown {
    const doc = docOf(view, ['G90 G0 X0 Y0 Z50.', line], 2);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error(`${line}: no form`);
    const out = applyCycleForm(at.form, { ...at.form.values, ...values }, doc.input, view, doc.after);
    return out.ok ? out.lines : keyed(out.errors);
  }

  function insert(view: InspectView, code: string, values: Record<string, string>): unknown {
    const doc = docOf(view, ['G90 G0 X0 Y0 Z50.'], 1);
    const out = applyCycleForm(cycleFormFor(lookupCode(view.db, code)!, view), values, doc.input, view, doc.after);
    return out.ok ? out.lines : keyed(out.errors);
  }

  it('adds FA to a G85 and a G89 block of the Okuma machining centre', () => {
    for (const code of ['G85', 'G89']) {
      expect(edit(mill, `N10 ${code} X10. Y10. Z-20. R2. F110. M54`, { FA: '300.' })).toEqual([`N10 ${code} X10. Y10. Z-20. R2. F110. FA=300. M54`]);
    }
    expect(edit(mill, 'G85 X10. Y10. Z-20. R2. F110.', { FA: '100' })).toEqual(['G85 X10. Y10. Z-20. R2. F110. FA=100']);
  });

  it('inserts a new G85 block with FA', () => {
    expect(insert(mill, 'G85', { X: '10.', Y: '10.', Z: '-20.', R: '2.', F: '110.', FA: '300.' })).toEqual(['G85 X10. Y10. Z-20. R2. F110. FA=300.', 'G80']);
  });

  it('writes FA and FB of the pocket and round milling cycles, and DA of the lathe grooving cycles', () => {
    for (const code of ['PMIL', 'PMILR']) {
      expect(edit(mill, `${code} X0 Y0 Z-5. I50. J30. Q2. R2. D1 F200.`, { FA: '800.', FB: '50.' }), code).toEqual([`${code} X0 Y0 Z-5. I50. J30. Q2. R2. D1 F200. FA=800. FB=50.`]);
    }
    for (const code of ['RMILO', 'RMILI']) {
      expect(edit(mill, `${code} X0 Y0 Z-5. I50. Q2. R2. D1 F200.`, { FA: '800.' }), code).toEqual([`${code} X0 Y0 Z-5. I50. Q2. R2. D1 F200. FA=800.`]);
    }
    for (const code of ['G73', 'G74']) {
      expect(edit(lathe, `${code} X40. Z-30. I5. K4. D3. F0.1`, { DA: '0.5' }), code).toEqual([`${code} X40. Z-30. I5. K4. D3. F0.1 DA=0.5`]);
      expect(insert(lathe, code, { X: '40.', Z: '-30.', D: '3.', DA: '0.5' }), code).toEqual([`${code} X40. Z-30. D3. DA=0.5`]);
    }
  });

  it('keeps the words apart in a block written without spaces', () => {
    // `F9FA=300` would be one word `F9FA`, and `FA=300M54` one FA word with the value `300M54`.
    expect(edit(mill, 'G85X10.Y10.Z-20.R2.F9M54', { FA: '300' })).toEqual(['G85X10.Y10.Z-20.R2.F9 FA=300 M54']);
    expect(edit(mill, 'G85X10.Y10.Z-20.R2.F110', { FA: '300' })).toEqual(['G85X10.Y10.Z-20.R2.F110 FA=300']);
    // A word behind a word written with `=`: `FA=300P1` would be one word, too.
    expect(edit(mill, 'G85X10.Y10.Z-20.R2.F110 FA=300', { P: '1.' })).toEqual(['G85X10.Y10.Z-20.R2.F110 FA=300 P1.']);
  });

  it('does not join two words where a cleared word stood between them', () => {
    expect(edit(mill, 'G85X10.Y10.Z-20.R2.F9 P1.FA=300', { P: '' })).toEqual(['G85X10.Y10.Z-20.R2.F9 FA=300']);
    expect(edit(mill, 'G85X10.Y10.Z-20.R2.F9 FA=300 P1M54', { P: '' })).toEqual(['G85X10.Y10.Z-20.R2.F9 FA=300 M54']);
  });

  it('every multi-letter parameter of a shipped cycle written as words can be inserted and reads back', () => {
    const tried: string[] = [];
    for (const profile of BUILTIN_PROFILE_JSON.map((p) => (p as { id: string }).id)) {
      const preset = profileOf(profile).machineParams?.numberInput?.presets[0]?.id;
      const view = viewOf(profile, preset ? { numberInput: preset } : null);
      for (const entry of cycleEntries(view.db, view.profile.machineType)) {
        // A definition is written as `Qnnn=` lines and Sinumerik as a call by position: neither composes a word.
        if (isDefinition(entry) || entry.blocks === 2 || entry.code.startsWith('CYCLE')) continue;
        for (const param of entry.params ?? []) {
          if (param.address.length < 2) continue;
          const form = cycleFormFor(entry, view);
          if (!form.fields.some((f) => f.id === param.address)) continue;
          const values: Record<string, string> = {};
          for (const p of entry.params ?? []) if (p.required === true) values[p.address] = '1.';
          values[param.address] = '1.';
          const doc = docOf(view, [''], 1);
          const out = applyCycleForm(form, values, doc.input, view, doc.after);
          expect(out.ok ? '' : keyed(out.errors), `${profile} ${entry.code} ${param.address}`).toBe('');
          tried.push(`${profile} ${entry.code} ${param.address}`);
        }
      }
    }
    expect(tried).toEqual(expect.arrayContaining(['okuma-osp-mill G85 FA', 'okuma-osp-mill PMIL FB', 'okuma-osp G73 DA']));
  });
});

describe('a D or H that is a length, not an offset number (5c-29)', () => {
  function edit(view: InspectView, line: string, values: Record<string, string>): unknown {
    const doc = docOf(view, ['G90 G0 X0 Y0 Z50.', line], 2);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error(`${line}: no form`);
    const out = applyCycleForm(at.form, { ...at.form.values, ...values }, doc.input, view, doc.after);
    return out.ok ? out.lines : keyed(out.errors);
  }

  it('takes decimals on the Okuma lathe and in the Mazak cycles', () => {
    const okuma = viewOf('okuma-osp', { numberInput: 'okuma-1mm' });
    const thread = 'G71 X37.4 Z-30 B60 D0.4 U0.1 H1.84 F1.5';
    expect(edit(okuma, thread, {})).toEqual([thread]);
    expect(edit(okuma, thread, { D: '0.5', H: '1.92' })).toEqual(['G71 X37.4 Z-30 B60 D0.5 U0.1 H1.92 F1.5']);
    expect(edit(okuma, 'G74 X40 Z-30 D3.5 F0.1', { F: '0.2' })).toEqual(['G74 X40 Z-30 D3.5 F0.2']);
    const mazak = viewOf('mazak');
    expect(edit(mazak, 'G83 X10. Y10. Z-20. R2. Q5. D0.5 F100.', { D: '0.8' })).toEqual(['G83 X10. Y10. Z-20. R2. Q5. D0.8 F100.']);
  });

  it('still wants a whole number where D is the number of an offset', () => {
    const mill = viewOf('okuma-osp-mill', { numberInput: 'okuma-1mm' });
    expect(edit(mill, 'PMIL X0 Y0 Z-5. I50. J30. Q2. R2. D1 F200.', { D: '1.5' })).toHaveProperty('D');
  });
});

// 5d-38: cycles whose values are Q parameters but that are not `define` cycles (patterns, contour
// data, the datum from the preset table) had no form, and a comment line between two value lines
// left the form with the values above it only.
describe('5d-38: a cycle whose values are Q parameters, defined or not', () => {
  const iso = viewOf('heidenhain-iso');
  const klartext = viewOf('heidenhain-klartext');

  function formOf(view: InspectView, lines: string[], line: number): { form: CycleForm; doc: Doc } {
    const doc = docOf(view, lines, line);
    const at = cycleFormAt(doc.input, view, doc.after);
    if (!at?.ok) throw new Error(`line ${line}: no form (${JSON.stringify(at)})`);
    return { form: at.form, doc };
  }

  function write(view: InspectView, lines: string[], line: number, values: Record<string, string>): string[] | Record<string, string> {
    const { form, doc } = formOf(view, lines, line);
    const edit = applyCycleForm(form, { ...form.values, ...values }, doc.input, view, doc.after);
    return edit.ok ? [...lines.slice(0, edit.first - 1), ...edit.lines, ...lines.slice(edit.last)] : keyed(edit.errors);
  }

  const PATTERN = [
    '%PATTERN G71 *',
    'N10 G30 G17 X+0 Y+0 Z-40 *',
    'N20 T1 G17 S2000 *',
    'N30 G200 DRILLING',
    'Q200=2 ;CLEARANCE',
    'Q201=-12 ;DEPTH',
    'Q206=150 ;PLUNGE FEED',
    'Q202=4 ;INFEED',
    'Q210=0 ;DWELL',
    'Q203=+0 ;SURFACE',
    'Q204=50 ;SECOND CLEARANCE',
    'N40 G220 POLAR PATTERN',
    'Q216=+50 ;CENTRE 1ST AXIS',
    'Q217=+50 ;CENTRE 2ND AXIS',
    'Q244=60 ;PITCH DIAMETER',
    'Q245=+0 ;START ANGLE',
    'Q246=+360 ;END ANGLE',
    'Q247=+0 ;STEP',
    'Q241=8 ;NUMBER',
    'Q200=2 ;CLEARANCE',
    'Q203=+0 ;SURFACE',
    'Q204=50 ;SECOND CLEARANCE',
    'Q301=1 ;MOVE',
    'N50 G00 Z+100 M30 *',
    'N99999999 %PATTERN G71 *',
  ];

  it('opens a pattern in the middle of a program and changes one value where it stands', () => {
    // From the block's first line and from a value line.
    for (const line of [12, 19]) {
      const { form } = formOf(iso, PATTERN, line);
      expect(form.entry.code, `line ${line}`).toBe('G220');
      expect(form.block).toEqual({ first: 12, last: 23 });
      expect(form.values).toMatchObject({ Q216: '+50', Q241: '8', Q200: '2', Q301: '1', Q365: '' });
      expect(form.kept).toEqual([]);
    }
    const expected = [...PATTERN];
    expected[18] = 'Q241=6 ;NUMBER';
    expect(write(iso, PATTERN, 12, { Q241: '6' })).toEqual(expected);
    // Nothing is added in a dialect that does not say how a definition goes on, as for G200.
    expect(write(iso, PATTERN, 12, { Q365: '1' })).toEqual({ Q365: 'cycleForm.refused.definitionForm' });
    // The bounds and the whole numbers of the cycle's own parameters hold.
    expect(write(iso, PATTERN, 12, { Q241: '0' })).toEqual({ Q241: 'inspector.why.min' });
    expect(write(iso, PATTERN, 12, { Q241: '2.5' })).toEqual({ Q241: 'inspector.why.wholeNumber' });
  });

  it('keeps the * of a block written on one line', () => {
    const lines = ['%P G71 *', 'N10 G221 LINEAR PATTERN Q225=+15 Q226=+15 Q237=10 Q238=8 Q242=6 Q243=4 Q224=0 Q200=2 Q203=+0 Q204=50 Q301=1 *', 'N20 M30 *'];
    expect(formOf(iso, lines, 2).form.entry.code).toBe('G221');
    expect(write(iso, lines, 2, { Q243: '5' })).toEqual([lines[0], lines[1].replace('Q243=4', 'Q243=5'), lines[2]]);
  });

  it.each([
    ['G120', 'N10 G120 CONTOUR DATA Q1=-20 Q2=1 Q3=+0,2 Q4=+0,1 Q5=+0 Q6=2 Q7=+50 Q8=0,1 Q9=+1 *', 'Q1', '-20', '-25'],
    ['G270', 'N10 G270 CONTOUR TRAIN DATA Q390=1 Q391=1 Q392=5 Q393=90 Q394=2 *', 'Q392', '5', '6'],
    ['G247', 'N10 G247 SET DATUM Q339=4 *', 'Q339', '4', '12'],
  ])('%s opens a form, which changes one value', (code, block, address, was, now) => {
    const lines = ['%P G71 *', block, 'N20 M30 *'];
    const { form } = formOf(iso, lines, 2);
    expect(form.entry.code).toBe(code);
    expect(form.values[address]).toBe(was);
    expect(write(iso, lines, 2, { [address]: now })).toEqual([lines[0], block.replace(`${address}=${was}`, `${address}=${now}`), lines[2]]);
  });

  it('shows a text of G224 as written and keeps it', () => {
    const lines = ['%P G71 *', 'N10 G224 DATA MATRIX', 'Q225=+10', 'Q226=+10', 'QS501="PART 7"', 'Q458=1', 'Q459=1', 'Q224=0', 'Q200=2', 'Q203=+0', 'Q204=50', 'N20 M30 *'];
    const { form } = formOf(iso, lines, 2);
    expect(form.values.QS501).toBe('"PART 7"');
    expect(form.fields.find((f) => f.id === 'QS501')).toMatchObject({ type: 'text', readOnly: true });
    expect(form.kept).toEqual([]);
    const expected = [...lines];
    expected[5] = 'Q458=2';
    expect(write(iso, lines, 2, { Q458: '2' })).toEqual(expected);
  });

  it.each([
    ['CYCL DEF 20', 'Q1=-20', 'Q1', '-20'],
    ['CYCL DEF 220', 'Q216=+50', 'Q216', '+50'],
    ['CYCL DEF 221', 'Q225=+15', 'Q225', '+15'],
    ['CYCL DEF 224', 'Q225=+15', 'Q225', '+15'],
    ['CYCL DEF 247', 'Q339=+4', 'Q339', '+4'],
  ])('Klartext %s opens a form too, after a defined cycle', (code, q, address, was) => {
    const lines = ['0 BEGIN PGM P MM', '1 CYCL DEF 200 DRILLING ~', '   Q200=2 ~', '   Q201=-15', `2 ${code} NAME ~`, `   ${q} ;FIRST`, '3 L Z+100 R0 FMAX', '4 END PGM P MM'];
    const { form } = formOf(klartext, lines, 6);
    expect(form.entry.code).toBe(code);
    expect(form.values[address]).toBe(was);
    expect(form.block).toEqual({ first: 5, last: 6 });
  });

  it('Klartext: adds, clears and inserts a pattern as it does a defined cycle', () => {
    const lines = ['0 BEGIN PGM P MM', '1 CYCL DEF 220 POLAR PATTERN ~', '   Q216=+50 ;CENTRE ~', '   Q301=1 ;MOVE', '2 END PGM P MM'];
    expect(write(klartext, lines, 2, { Q365: '1' })).toEqual([lines[0], lines[1], lines[2], '   Q301=1 ;MOVE ~', expect.stringMatching(/^ {3}Q365=1 ;HOW THE TOOL MOVES/), lines[4]]);
    const offered = cycleEntries(klartext.db).map((e) => e.code);
    expect(offered).toEqual(expect.arrayContaining(['CYCL DEF 200', 'CYCL DEF 20', 'CYCL DEF 220', 'CYCL DEF 221', 'CYCL DEF 247']));
    // The form writes numbers: a cycle that needs a text cannot be written new, defined or not.
    expect(offered).not.toContain('CYCL DEF 224');
    expect(offered).not.toContain('CYCL DEF 225');
    // One that is written already keeps its form, with the text read-only.
    const engraving = ['0 BEGIN PGM P MM', '1 CYCL DEF 225 ENGRAVING ~', '   QS500="A1" ;TEXT ~', '   Q513=10 ;HEIGHT', '2 END PGM P MM'];
    expect(formOf(klartext, engraving, 2).form.values).toMatchObject({ QS500: '"A1"', Q513: '10' });
    expect(write(klartext, engraving, 2, { Q513: '12' })).toEqual([engraving[0], engraving[1], engraving[2], '   Q513=12 ;HEIGHT', engraving[4]]);
  });

  it('offers as cycles only entries that are cycles', () => {
    // The D (FN) functions and the old P words are no Q parameters.
    const offered = cycleEntries(iso.db);
    expect(offered.every((e) => e.group === 'cycle' || e.code === 'G247')).toBe(true);
    expect(offered.map((e) => e.code)).toEqual(expect.arrayContaining(['G120', 'G220', 'G221', 'G247', 'G270']));
  });

  it.each([
    ['DIN/ISO', iso, ['%P G71 *', 'N10 G220 PATTERN', 'Q216=Q10 ;CENTRE', 'Q241=8', 'N20 M30 *'], 'G220', 'Q216', 'Q10'],
    ['DIN/ISO, one line', iso, ['%P G71 *', 'N10 G200 DRILLING Q200=2 Q206=Q6 Q202=8 *', 'N20 M30 *'], 'G200', 'Q206', 'Q6'],
    ['Klartext', klartext, ['0 BEGIN PGM P MM', '1 CYCL DEF 200 DRILLING ~', '   Q206=+Q6 ;FEED ~', '   Q202=5', '2 END PGM P MM'], 'CYCL DEF 200', 'Q206', '+Q6'],
  ])('%s: a value given by a Q parameter is shown as written and kept', (_name, view, lines, code, address, written) => {
    const { form } = formOf(view, lines, 2);
    expect(form.entry.code).toBe(code);
    expect(form.values[address]).toBe(written);
    expect(form.fields.find((f) => f.id === address)).toMatchObject({ type: 'text', readOnly: true });
    expect(form.kept).toEqual([]);
    expect(write(view, lines, 2, { [address]: '5' })).toEqual({ [address]: 'cycleForm.refused.variable' });
    expect(write(view, lines, 2, {})).toEqual(lines);
  });

  describe('a comment or blank line between the value lines', () => {
    const ISO = ['%P G71 *', 'N10 G200 DRILLING', 'Q200=2', '; depth below', 'Q201=-12', 'Q206=150', 'N20 M30 *'];
    const KLARTEXT = ['0 BEGIN PGM P MM', '1 CYCL DEF 200 DRILLING ~', '   Q200=2 ~', '; depth below', '   Q201=-12 ~', '   Q206=150', '2 END PGM P MM'];

    it.each([
      ['DIN/ISO', iso, ISO, 'G200'],
      ['DIN/ISO with a blank line', iso, ISO.map((l, i) => (i === 3 ? '' : l)), 'G200'],
      ['Klartext', klartext, KLARTEXT, 'CYCL DEF 200'],
    ])('%s: refuses with the line, from above it, on it and below it, and offers no new cycle', (_name, view, lines, code) => {
      for (const line of [2, 3, 4, 5, 6]) {
        const doc = docOf(view, lines, line);
        expect(cycleFormAt(doc.input, view, doc.after), `line ${line}`).toEqual({ ok: false, reason: { key: 'cycleForm.refused.cut', params: { line: 4, code } } });
      }
      expect(hasKey('cycleForm.refused.cut')).toBe(true);
    });

    it('takes a comment behind the last value for no cut', () => {
      const lines = ['%P G71 *', 'N10 G200 DRILLING', 'Q200=2', 'Q201=-12', '; next tool', 'N20 T2 G17 *'];
      expect(formOf(iso, lines, 3).form.values.Q201).toBe('-12');
      const doc = docOf(iso, lines, 5);
      expect(cycleFormAt(doc.input, iso, doc.after)).toBeNull();
    });

    it('takes an assignment of the program behind a comment for no value of the cycle', () => {
      const lines = ['%P G71 *', 'N10 G200 DRILLING', 'Q200=2', 'Q201=-12', '; own values', 'Q1=500', 'N20 M30 *'];
      expect(formOf(iso, lines, 3).form.values.Q201).toBe('-12');
    });

    it('a comment line that carries the ~ belongs to the block: the form has all values and leaves it', () => {
      const lines = ['0 BEGIN PGM P MM', '1 CYCL DEF 220 PATTERN ~', '   Q216=+50 ~', '; centre above ~', '   Q241=8', '2 END PGM P MM'];
      expect(formOf(klartext, lines, 5).form.values).toMatchObject({ Q216: '+50', Q241: '8' });
      expect(write(klartext, lines, 2, { Q241: '6' })).toEqual([lines[0], lines[1], lines[2], lines[3], '   Q241=6', lines[5]]);
    });
  });

  describe('a ~ that is missing between the value lines', () => {
    const GOOD = ['0 BEGIN PGM P MM', '1 CYCL DEF 200 DRILLING ~', '   Q200=2 ~', '   Q201=-15 ~', '   Q206=150', '2 END PGM P MM'];
    const PATTERN_DEF = ['0 BEGIN PGM P MM', '1 CYCL DEF 220 PATTERN ~', '   Q216=+50 ~', '   Q217=+50', '   Q241=8', '2 END PGM P MM'];
    const at = (lines: string[], line: number): ReturnType<typeof cycleFormAt> => {
      const doc = docOf(klartext, lines, line);
      return cycleFormAt(doc.input, klartext, doc.after);
    };
    const refusedAt = (key: string, line: number, code: string): object => ({ ok: false, reason: { key, params: { line, code } } });

    it.each([
      ['on a value line', GOOD.map((l, i) => (i === 2 ? '   Q200=2' : l)), 3, 'CYCL DEF 200', [2, 3, 4, 5]],
      ['on the head line', GOOD.map((l, i) => (i === 1 ? '1 CYCL DEF 200 DRILLING' : l)), 2, 'CYCL DEF 200', [2, 3, 4, 5]],
      ['of a pattern', PATTERN_DEF, 4, 'CYCL DEF 220', [2, 3, 4, 5]],
    ])('%s: refuses and names the line', (_name, lines, without, code, cursors) => {
      for (const line of cursors) expect(at(lines, line), `line ${line}`).toEqual(refusedAt('cycleForm.refused.cutMark', without, code));
      expect(hasKey('cycleForm.refused.cutMark')).toBe(true);
    });

    it('refuses a value line with an address the cycle does not have, directly behind the end in a numbered program', () => {
      const lines = GOOD.map((l, i) => (i === 3 ? '   Q201=-15' : i === 4 ? '   Q9999=1' : l));
      expect(at(lines, 3)).toEqual(refusedAt('cycleForm.refused.cutMark', 4, 'CYCL DEF 200'));
    });

    it('refuses a heading between the value lines, with the number it is written with or without one', () => {
      for (const heading of ['3 * - HEAD', '* - HEAD']) {
        const lines = [...GOOD.slice(0, 3), heading, ...GOOD.slice(3)];
        for (const line of [2, 3, 4, 5, 6]) expect(at(lines, line), `${heading}, line ${line}`).toEqual(refusedAt('cycleForm.refused.cut', 4, 'CYCL DEF 200'));
      }
    });

    it.each(['2 FN 0: Q1 = +5', '2 Q1 = 5', '2 Q201 = -3', '2 L Z+100 R0 FMAX', '2 CYCL CALL'])('opens a block that simply ends before %s', (next) => {
      const lines = [...GOOD.slice(0, 5), next, '3 END PGM P MM'];
      expect(formOf(klartext, lines, 3).form.values).toMatchObject({ Q200: '2', Q201: '-15', Q206: '150' });
    });
  });

  it('opens the turning coordinates of G800, which act where they are defined, and changes one value', () => {
    const lines = ['%P G71 *', 'N10 G800 ADAPT TURNING SYSTEM', 'Q497=+0', 'Q498=+0', 'Q530=+0', 'N20 M30 *'];
    const { form } = formOf(iso, lines, 3);
    expect(form.entry.code).toBe('G800');
    expect(form.values).toMatchObject({ Q497: '+0', Q498: '+0', Q530: '+0' });
    expect(write(iso, lines, 2, { Q498: '1' })).toEqual([lines[0], lines[1], lines[2], 'Q498=+1', lines[4], lines[5]]);
  });

  it('opens no older cycle from a call behind a cycle gEdit has no data for', () => {
    const lines = ['0 BEGIN PGM P MM', '1 CYCL DEF 200 DRILLING ~', '   Q200=2 ~', '   Q201=-15', '2 CYCL DEF 998 OWN CYCLE ~', '   Q200=2', '3 CYCL CALL', '4 END PGM P MM'];
    const doc = docOf(klartext, lines, 7);
    const at = cycleFormAt(doc.input, klartext, doc.after);
    expect(at?.ok ?? false).toBe(false);
  });
});
