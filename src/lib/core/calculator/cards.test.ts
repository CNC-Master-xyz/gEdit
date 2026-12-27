import { describe, expect, it } from 'vitest';
import { hasKey } from '$lib/i18n';
import { builtinCards, forUnits, limitFlags, loadCard, loadCards, solveCard } from './cards';
import { issueMsg } from './issues';
import type { CalcUnits, CardDef, CardInput } from './types';

/** A small card with one of everything, as a file holds it. Fresh for each test. */
function file(): Record<string, any> {
  return {
    $version: 1,
    id: 'demo',
    title: 'Demo',
    group: 'cutting',
    order: 1,
    note: 'A note.',
    estimate: true,
    fields: [
      { id: 'a', label: 'Length', unit: { mm: 'mm', inch: 'in' }, default: { mm: '10', inch: '0.5' }, min: 0, max: 100, help: 'Help.' },
      { id: 'z', label: 'Teeth', kind: 'integer', decimals: 2 },
      { id: 'kc', label: 'Force', kind: 'material' },
      { id: 'p', label: 'Power', unit: 'kW', decimals: { mm: 1, inch: 2 }, limit: 'spindle-power', atTool: true, state: 'speed', word: 'speed' },
    ],
    result: 'p',
    solve: { mm: { p: 'a * z', a: 'p / z', z: 'p / a' } },
    outputs: [
      { id: 'ps', label: 'At the spindle', unit: 'kW', limit: 'spindle-power' },
      { id: 'third', label: 'A third' },
    ],
    compute: { any: { ps: 'p / eff', third: 'p / 3' } },
  };
}

function card(change: (raw: Record<string, any>) => void = () => {}): CardDef {
  const raw = file();
  change(raw);
  const read = loadCard(raw, 'demo.json');
  if ('problems' in read) throw new Error(JSON.stringify(read.problems));
  return read.card;
}

function input(values: Record<string, string>, o: Partial<CardInput> = {}): CardInput {
  return { units: 'mm', result: 'p', values, efficiency: null, rounding: 3, ...o };
}

describe('loadCard', () => {
  it('takes a card with every member', () => {
    expect(loadCard(file(), 'demo.json')).toEqual({ card: file() });
  });

  /** Each rule: what is changed, and the path and the words of the one problem it makes. */
  const rules: [string, (raw: Record<string, any>) => unknown, string, RegExp][] = [
    ['an unknown member', (c) => (c.colour = 'red'), 'colour', /not a member/],
    ['an unknown member of a field', (c) => (c.fields[0].hint = 'x'), 'fields[0].hint', /not a member/],
    ['a member of a field on an output', (c) => (c.outputs[0].min = 1), 'outputs[0].min', /not a member/],
    ['an unknown unit system', (c) => (c.fields[0].unit.cm = 'cm'), 'fields[0].unit.cm', /not a member/],
    ['an unknown formula set', (c) => (c.solve.cm = {}), 'solve.cm', /not a member/],
    ['a newer format', (c) => (c.$version = 2), '$version', /has to be 1/],
    ['a bad card id', (c) => (c.id = 'Demo Card'), 'id', /small letters/],
    ['no title', (c) => delete c.title, 'title', /a text/],
    ['an unknown group', (c) => (c.group = 'welding'), 'group', /one of cutting/],
    ['an order that is no number', (c) => (c.order = 'first'), 'order', /a number/],
    ['a note that is no text', (c) => (c.note = 5), 'note', /a text/],
    ['an estimate that is false', (c) => (c.estimate = false), 'estimate', /only be true/],
    ['a bad field id', (c) => c.fields.push({ id: 'Big', label: 'x' }), 'fields[4].id', /small letter/],
    ['a repeated id', (c) => c.fields.push({ id: 'a', label: 'x' }), 'fields[4].id', /used twice/],
    ['an output with the id of a field', (c) => c.outputs.push({ id: 'a', label: 'x' }), 'outputs[2].id', /used twice/],
    ['a field named like a function', (c) => c.fields.push({ id: 'sin', label: 'x' }), 'fields[4].id', /word of the formulas/],
    ['a field named like a constant', (c) => c.fields.push({ id: 'pi', label: 'x' }), 'fields[4].id', /word of the formulas/],
    ['a field named eff', (c) => c.fields.push({ id: 'eff', label: 'x' }), 'fields[4].id', /word of the formulas/],
    ['a field without a label', (c) => delete c.fields[0].label, 'fields[0].label', /a text/],
    ['a unit for mm only', (c) => delete c.fields[0].unit.inch, 'fields[0].unit.inch', /one for mm and one for inch/],
    ['too many decimals', (c) => (c.fields[1].decimals = 7), 'fields[1].decimals', /0 to 6/],
    ['an unknown kind', (c) => (c.fields[0].kind = 'text'), 'fields[0].kind', /one of number/],
    ['an unknown state', (c) => (c.fields[0].state = 'tool'), 'fields[0].state', /one of speed/],
    ['an unknown word', (c) => (c.fields[0].word = 'tool'), 'fields[0].word', /one of speed/],
    ['an unknown limit', (c) => (c.outputs[0].limit = 'travel'), 'outputs[0].limit', /one of spindle-speed/],
    ['a limit in another unit', (c) => (c.outputs[0].unit = 'hp'), 'outputs[0].limit', /in kW/],
    ['atTool that is false', (c) => (c.fields[3].atTool = false), 'fields[3].atTool', /only be true/],
    ['min above max', (c) => (c.fields[0].min = 101), 'fields[0].min', /above max/],
    ['a bound that is no number', (c) => (c.fields[0].max = '100'), 'fields[0].max', /a number/],
    ['a default that is no number', (c) => (c.fields[1].default = 'four'), 'fields[1].default', /a number/],
    ['a default the field does not take', (c) => (c.fields[1].default = '2.5'), 'fields[1].default', /a number the field takes/],
    ['a default out of bounds for inch', (c) => (c.fields[0].default.inch = '101'), 'fields[0].default.inch', /a number the field takes/],
    ['a formula that does not parse', (c) => (c.solve.mm.p = 'a * * z'), 'solve.mm.p', /cannot be read/],
    ['a formula that is no text', (c) => (c.solve.mm.p = 5), 'solve.mm.p', /no text/],
    ['a formula with a name that is no field', (c) => (c.solve.mm.p = 'a * q'), 'solve.mm.p', /"q", which is no field/],
    ['a formula that reads its own field', (c) => (c.solve.mm.p = 'p * 2'), 'solve.mm.p', /itself/],
    ['the efficiency in a formula of a field', (c) => (c.solve.mm.p = 'a / eff'), 'solve.mm.p', /"eff", which is no field/],
    ['an output that reads an output', (c) => (c.compute.any.third = 'ps / 3'), 'compute.any.third', /"ps", which is no field/],
    ['a formula for no field', (c) => (c.solve.mm.q = 'a'), 'solve.mm.q', /no field that can be the result/],
    ['a formula for a material', (c) => (c.solve.mm.kc = 'a'), 'solve.mm.kc', /no field that can be the result/],
    ['a formula for no output', (c) => (c.compute.any.q = 'a'), 'compute.any.q', /no output/],
    ['any beside mm', (c) => (c.solve.any = { p: 'a' }), 'solve', /"any", or/],
    ['a result without a formula', (c) => (c.result = 'kc'), 'result', /no formula/],
    ['a result that is no field', (c) => (c.result = 'ps'), 'result', /no field/],
    ['solve without a result', (c) => delete c.result, 'result', /name its result/],
    ['an output without a formula', (c) => delete c.compute.any.third, 'compute.third', /no formula/],
    ['neither a result nor an output', (c) => ['result', 'solve', 'outputs', 'compute'].forEach((key) => delete c[key]), '', /a result or an output/],
  ];
  it.each(rules)('refuses %s', (_, change, path, message) => {
    const raw = file();
    change(raw);
    const read = loadCard(raw, 'demo.json');
    const problems = 'problems' in read ? read.problems : [];
    expect(problems.map((problem) => [problem.file, problem.path])).toContainEqual(['demo.json', path]);
    expect(problems.find((problem) => problem.path === path)?.message).toMatch(message);
  });

  it('never throws on something that is no card', () => {
    for (const raw of [null, undefined, 5, 'x', [], {}, { fields: null }, { fields: [null], solve: [], compute: 5, outputs: {} }, { fields: [] }]) {
      expect(loadCard(raw, 'x.json')).toHaveProperty('problems');
    }
    expect(loadCard(JSON.parse('{"__proto__": {}}'), 'x.json')).toHaveProperty('problems');
  });
});

describe('loadCards', () => {
  it('shows the good cards in order and lists the broken ones', () => {
    const named = (id: string, group: string, title: string, order?: number) => ({ ...file(), id, group, title, order });
    const files = {
      'a.json': named('last', 'units', 'A'),
      'b.json': named('second', 'cutting', 'B', 2),
      'c.json': named('no-order', 'cutting', 'A', undefined),
      'd.json': named('first', 'cutting', 'Z', 1),
      'e.json': named('first', 'cutting', 'Again'),
      'f.json': { ...file(), id: 'broken', solve: { mm: { p: '(' } } },
    };
    const set = loadCards(JSON.parse(JSON.stringify(files)));
    expect(set.cards.map((c) => c.id)).toEqual(['first', 'second', 'no-order', 'last']);
    expect(set.problems.map((problem) => [problem.file, problem.path])).toEqual([['e.json', 'id'], ['f.json', 'solve.mm.p']]);
  });
});

describe('solveCard', () => {
  it('calculates the result and the outputs, exact and as shown', () => {
    const solution = solveCard(card(), input({ a: '1,25', z: '3', p: 'ignored' }));
    expect(solution.values.p).toEqual({ exact: '3.75', shown: '3.8' });
    // The output reads the exact result: 3.75 / 3, not 3.8 / 3.
    expect(solution.values.third).toEqual({ exact: '1.25', shown: '1.25' });
    expect(solution.errors).toEqual({});
  });

  it('calculates nothing that reads an empty field, and the rest', () => {
    expect(solveCard(card(), input({ a: '2' }))).toEqual({ values: {}, errors: {}, hidden: ['ps'] });
    const other = card((c) => (c.compute.any.third = 'a / 3'));
    expect(Object.keys(solveCard(other, input({ a: '2' })).values)).toEqual(['third']);
  });

  it('says what is wrong with a typed value, and calculates nothing from it', () => {
    const errors = (values: Record<string, string>) => solveCard(card(), input(values));
    expect(errors({ a: 'x', z: '2' })).toEqual({ values: {}, errors: { a: { reason: 'notANumber', params: { param: 'Length' } } }, hidden: ['ps'] });
    expect(errors({ a: '1', z: '2.5' }).errors).toEqual({ z: { reason: 'wholeNumber' } });
    expect(errors({ a: '-1', z: '2' }).errors).toEqual({ a: { reason: 'min', params: { min: '0' } } });
    // A thousands separator in a cutting force.
    for (const kc of ['2,500', '2.500', '0', '-5']) {
      expect(errors({ a: '1', z: '2', kc }).errors).toEqual({ kc: { reason: 'cuttingForce', params: { min: '50' } } });
    }
    expect(errors({ a: '1', z: '2', kc: '2500' }).errors).toEqual({});
    expect(errors({ a: '100.001', z: '2' }).errors).toEqual({ a: { reason: 'max', params: { max: '100' } } });
    expect(errors({ a: '100', z: '2.0' }).values.p.exact).toBe('200');
    expect(errors({ a: '1'.repeat(41), z: '2' }).errors.a.reason).toBe('notANumber');
  });

  it('says why a formula has no value', () => {
    const solution = solveCard(card(), input({ p: '5', a: '0' }, { result: 'z' }));
    expect(solution.errors).toEqual({ z: { reason: 'divisionByZero', params: {} } });
    const huge = solveCard(card((c) => delete c.fields[0].max), input({ a: '999999', z: '999999' }));
    expect(huge.errors.p.reason).toBe('tooLarge');
    expect(huge.values).toEqual({});
    for (const issue of [...Object.values(solution.errors), ...Object.values(huge.errors)]) expect(hasKey(issueMsg(issue).key)).toBe(true);
  });

  it('has no formula for units the card does not know, and never converts', () => {
    const solution = solveCard(card((c) => (c.compute = { mm: { ps: 'p / eff', third: 'p / 3' } })), input({ a: '1', z: '2' }, { units: 'inch' }));
    expect(solution).toEqual({ values: {}, errors: { p: { reason: 'noFormula' } }, hidden: ['ps', 'third'] });
  });

  it('shows an output that reads the efficiency only when there is one', () => {
    expect(solveCard(card(), input({ a: '2', z: '2' })).hidden).toEqual(['ps']);
    const solution = solveCard(card(), input({ a: '2', z: '2' }, { efficiency: '0.8' }));
    expect(solution.hidden).toEqual([]);
    expect(solution.values.ps.exact).toBe('5');
  });

  it('rounds to the decimals of the field, else to those of the calculator', () => {
    const values = { a: '1.23456', z: '1' };
    expect(solveCard(card(), input(values)).values.p.shown).toBe('1.2');
    const both = card((c) => (c.solve = { any: c.solve.mm }));
    expect(solveCard(both, input(values, { units: 'inch' })).values.p.shown).toBe('1.23');
    expect(solveCard(both, input(values, { rounding: 2 })).values.third.shown).toBe('0.41');
  });

  it('reads own members only', () => {
    const odd = card((c) => (c.fields.push({ id: 'constructor', label: 'Odd' }), (c.solve.mm.p = 'constructor * 2')));
    expect(solveCard(odd, input({})).values).toEqual({});
    expect(solveCard(odd, input({ constructor: '2' } as never)).values.p.exact).toBe('4');
  });
});

describe('limitFlags', () => {
  const flags = (values: Record<string, string>, limits: Record<string, string>, o: Partial<CardInput> = {}, def = card()) => {
    const given = input(values, o);
    return limitFlags(def, given, solveCard(def, given), limits);
  };

  it('flags a result above the limit, by its exact value', () => {
    expect(flags({ a: '2.01', z: '2' }, { 'spindle-power': '4' })).toEqual([{ id: 'p', limit: 'spindle-power', max: '4' }]);
    expect(flags({ a: '2', z: '2' }, { 'spindle-power': '4' })).toEqual([]);
  });

  it('flags a typed value', () => {
    expect(flags({ a: '2', p: '10' }, { 'spindle-power': '4' }, { result: 'z' })).toMatchObject([{ id: 'p' }]);
  });

  it('flags nothing without the limit, without a value and for a value that is no number', () => {
    expect(flags({ a: '50', z: '50' }, {})).toEqual([]);
    expect(flags({ a: '50' }, { 'spindle-power': '4' })).toEqual([]);
    expect(flags({ a: '2', p: '10x' }, { 'spindle-power': '4' }, { result: 'z' })).toEqual([]);
  });

  it('flags the shown output in place of the field with the same limit', () => {
    const eff = { efficiency: '0.8' };
    expect(flags({ a: '2', z: '2' }, { 'spindle-power': '4.5' }, eff)).toEqual([{ id: 'ps', limit: 'spindle-power', max: '4.5' }]);
    expect(flags({ a: '3', z: '2' }, { 'spindle-power': '4' }, eff).map((flag) => flag.id)).toEqual(['ps']);
  });
});

describe('forUnits', () => {
  it('answers the text or number for the units', () => {
    expect([forUnits('kW', 'inch'), forUnits({ mm: 'mm', inch: 'in' }, 'inch'), forUnits<number>(undefined, 'mm')]).toEqual(['kW', 'in', undefined]);
  });
});

describe('the built-in cards', () => {
  it('are all read without a problem, in their files', () => {
    const files = import.meta.glob('../../data/cards/*.json');
    const set = builtinCards();
    expect(set.problems).toEqual([]);
    expect(set.cards.map((c) => c.id)).toEqual([
      'spindle-speed', 'feed-per-tooth', 'feed-per-revolution',
      'power-milling', 'power-turning', 'power-drilling',
      'tapping-feed', 'pitch-threads-per-inch',
      'right-triangle-sides', 'right-triangle-angle', 'taper', 'chamfer',
      'mm-inch', 'cutting-speed-units', 'angle-to-decimal', 'angle-to-dms', 'dwell',
    ]);
    expect(Object.keys(files).map((path) => path.slice(path.lastIndexOf('/') + 1, -5)).sort()).toEqual(set.cards.map((c) => c.id).sort());
    expect(builtinCards()).toBe(set);
  });

  it('calculate in mm and in inch', () => {
    for (const { id, solve, compute } of builtinCards().cards) {
      for (const set of [solve, compute]) expect(set === undefined || 'any' in set || ('mm' in set && 'inch' in set), id).toBe(true);
    }
  });
});
