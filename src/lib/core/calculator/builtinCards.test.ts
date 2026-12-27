// The numbers of the built-in cards (`src/lib/data/cards`). A round trip only proves that the
// directions of a card agree with each other, so every value a card can give is also held against
// a case worked out by hand, with the arithmetic beside it.

import { describe, expect, it } from 'vitest';
import { builtinCards, limitFlags, solveCard } from './cards';
import { roundDecimal } from './decimal';
import type { CalcUnits, CardDef, CardFormulas, CardSolution, DecimalText } from './types';

const cards = new Map(builtinCards().cards.map((card) => [card.id, card]));

function cardOf(id: string): CardDef {
  const card = cards.get(id);
  if (card === undefined) throw new Error(`no card ${id}`);
  return card;
}

const idsOf = (formulas: CardFormulas | undefined, units: CalcUnits): string[] =>
  Object.keys((formulas && ('any' in formulas ? formulas.any : formulas[units])) ?? {});

function solve(id: string, units: CalcUnits, values: Record<string, string>, o: { result?: string; efficiency?: string } = {}): CardSolution {
  const card = cardOf(id);
  return solveCard(card, { units, values, result: o.result ?? card.result ?? null, efficiency: o.efficiency ?? null, rounding: units === 'mm' ? 3 : 4 });
}

interface HandCase {
  card: string;
  units: CalcUnits;
  values: Record<string, string>;
  efficiency?: string;
  /** Each value of the card, to the decimals written here. */
  expected: Record<string, DecimalText>;
}

const HAND: HandCase[] = [
  // 150 · 1000 / (π · 10) = 150000 / 31.41593 = 4774.65
  { card: 'spindle-speed', units: 'mm', values: { vc: '150', d: '10' }, expected: { n: '4774.65' } },
  // 500 · 12 / (π · 0.5) = 6000 / 1.570796 = 3819.72
  { card: 'spindle-speed', units: 'inch', values: { vc: '500', d: '0.5' }, expected: { n: '3819.72' } },

  // 0.05 · 4 · 4775 = 0.2 · 4775 = 955
  { card: 'feed-per-tooth', units: 'mm', values: { fz: '0.05', z: '4', n: '4775' }, expected: { vf: '955' } },
  // 0.002 · 4 · 3820 = 0.008 · 3820 = 30.56
  { card: 'feed-per-tooth', units: 'inch', values: { fz: '0.002', z: '4', n: '3820' }, expected: { vf: '30.56' } },

  // 0.2 · 1500 = 300
  { card: 'feed-per-revolution', units: 'mm', values: { f: '0.2', n: '1500' }, expected: { vf: '300' } },
  // 0.008 · 1200 = 9.6
  { card: 'feed-per-revolution', units: 'inch', values: { f: '0.008', n: '1200' }, expected: { vf: '9.6' } },

  // M8 x 1.25 at 500: 500 · 1.25 = 625; one revolution is one pitch
  { card: 'tapping-feed', units: 'mm', values: { n: '500', p: '1.25' }, expected: { vf: '625', f: '1.25' } },
  // 1/2-13 at 500: 500 / 13 = 38.461538; 1 / 13 = 0.076923
  { card: 'tapping-feed', units: 'inch', values: { n: '500', p: '13' }, expected: { vf: '38.461538', f: '0.076923' } },

  // 25.4 / 20 = 1.27
  { card: 'pitch-threads-per-inch', units: 'mm', values: { tpi: '20' }, expected: { p: '1.27' } },
  // 1 / 20 = 0.05
  { card: 'pitch-threads-per-inch', units: 'inch', values: { tpi: '20' }, expected: { p: '0.05' } },

  // √(9 + 16) = 5; atan(3 / 4) = 36.8699°, and 90° - 36.8699° = 53.1301°
  { card: 'right-triangle-sides', units: 'mm', values: { a: '3', b: '4' }, expected: { c: '5', alpha: '36.8699', beta: '53.1301' } },
  { card: 'right-triangle-sides', units: 'inch', values: { a: '3', b: '4' }, expected: { c: '5', alpha: '36.8699', beta: '53.1301' } },

  // tan 30° = 0.577350, cos 30° = 0.866025: 10 · 0.577350 = 5.7735; 10 / 0.866025 = 11.5470; 90 - 30 = 60;
  // from a longest side of 20: 20 · sin 30° = 10; 20 · 0.866025 = 17.3205
  { card: 'right-triangle-angle', units: 'mm', values: { a: '30', adj: '10', hyp: '20' }, expected: { opp: '5.7735', c: '11.5470', b: '60', opp_c: '10', adj_c: '17.3205' } },
  { card: 'right-triangle-angle', units: 'inch', values: { a: '30', adj: '10', hyp: '20' }, expected: { opp: '5.7735', c: '11.5470', b: '60', opp_c: '10', adj_c: '17.3205' } },

  // From 50 to 40 over 50: 5 on the radius over 50, atan 0.1 = 5.7106°, twice that 11.4212°;
  // 10 on the diameter over 50 is 1 to 5
  { card: 'taper', units: 'mm', values: { d1: '50', d2: '40', l: '50' }, expected: { a: '5.7106', full: '11.4212', xd: '10', xr: '5', ratio: '5' } },
  { card: 'taper', units: 'inch', values: { d1: '50', d2: '40', l: '50' }, expected: { a: '5.7106', full: '11.4212', xd: '10', xr: '5', ratio: '5' } },

  // 2 in Z at 60°: tan 60° = 1.732051, so 3.4641 on the radius and 6.9282 on the diameter; slope 2 / cos 60° = 4;
  // a 50 bar starts at 50 - 6.9282 = 43.0718, a 50 bore at 50 + 6.9282 = 56.9282
  { card: 'chamfer', units: 'mm', values: { z: '2', a: '60', d: '50' }, expected: { x: '6.9282', xr: '3.4641', s: '4', outside: '43.0718', inside: '56.9282' } },
  { card: 'chamfer', units: 'inch', values: { z: '2', a: '60', d: '50' }, expected: { x: '6.9282', xr: '3.4641', s: '4', outside: '43.0718', inside: '56.9282' } },

  // 2 · 25.4 = 50.8
  { card: 'mm-inch', units: 'mm', values: { inch: '2' }, expected: { mm: '50.8' } },
  { card: 'mm-inch', units: 'inch', values: { inch: '2' }, expected: { mm: '50.8' } },
  // 500 · 0.3048 = 152.4
  { card: 'cutting-speed-units', units: 'mm', values: { ft: '500' }, expected: { m: '152.4' } },
  { card: 'cutting-speed-units', units: 'inch', values: { ft: '500' }, expected: { m: '152.4' } },
  // 10 + 30 / 60 + 36 / 3600 = 10 + 0.5 + 0.01
  { card: 'angle-to-decimal', units: 'mm', values: { d: '10', m: '30', s: '36' }, expected: { a: '10.51' } },
  { card: 'angle-to-decimal', units: 'inch', values: { d: '10', m: '30', s: '36' }, expected: { a: '10.51' } },
  { card: 'angle-to-dms', units: 'mm', values: { a: '10.51' }, expected: { d: '10', m: '30', s: '36' } },
  { card: 'angle-to-dms', units: 'inch', values: { a: '10.51' }, expected: { d: '10', m: '30', s: '36' } },
  // 800 rev/min is 13.3333 rev/s: 2 / 13.3333 = 0.15
  { card: 'dwell', units: 'mm', values: { r: '2', n: '800' }, expected: { t: '0.15' } },
  { card: 'dwell', units: 'inch', values: { r: '2', n: '800' }, expected: { t: '0.15' } },

  // 3 · 40 · 800 · 2000 = 192 000 000; / 60 000 000 = 3.2 kW; 3.2 · 9549 / 1000 = 30.5568 Nm; 3.2 / 0.8 = 4 kW
  { card: 'power-milling', units: 'mm', values: { ap: '3', ae: '40', vf: '800', kc: '2000', n: '1000' }, efficiency: '0.8', expected: { p: '3.2', m: '30.5568', p_spindle: '4' } },
  // 2 · 10 · 1200 · 700 = 16 800 000; / 60 000 000 = 0.28 kW; 0.28 · 9549 / 8000 = 0.334215 Nm; 0.28 / 0.7 = 0.4 kW
  { card: 'power-milling', units: 'mm', values: { ap: '2', ae: '10', vf: '1200', kc: '700', n: '8000' }, efficiency: '0.7', expected: { p: '0.28', m: '0.334215', p_spindle: '0.4' } },
  // 0.1 in = 2.54 mm, 2 in = 50.8 mm, 30 in/min = 762 mm/min: 2.54 · 50.8 · 762 · 2000 = 196 644 768; / 60 000 000 = 3.27741 kW;
  // 3.27741 / 0.8 = 4.09677 kW; 3.27741 / 0.7457 = 4.3951 hp, 4.09677 / 0.7457 = 5.4939 hp;
  // 3.27741 · 9549 / 1000 = 31.2960 Nm; 31.2960 / 1.355818 = 23.0828 lbf·ft
  {
    card: 'power-milling', units: 'inch', values: { ap: '0.1', ae: '2', vf: '30', kc: '2000', n: '1000' }, efficiency: '0.8',
    expected: { p: '3.27741', p_spindle: '4.09677', p_hp: '4.3951', p_spindle_hp: '5.4939', m: '31.2960', m_lbf: '23.083' },
  },

  // 3 · 0.3 · 200 · 2000 = 360 000; / 60 000 = 6 kW; 200 000 / (π · 80) = 795.77 rev/min; 6 / 0.8 = 7.5 kW.
  // The torque by the force instead: 3 · 0.3 · 2000 = 1800 N at 0.04 m = 72 Nm (9549 is a rounded 9549.3)
  { card: 'power-turning', units: 'mm', values: { ap: '3', f: '0.3', vc: '200', kc: '2000', d: '80' }, efficiency: '0.8', expected: { p: '6', n: '795.77', m: '72.00', p_spindle: '7.5' } },
  // 0.125 in = 3.175 mm, 0.012 in = 0.3048 mm, 650 ft/min = 198.12 m/min: 3.175 · 0.3048 · 198.12 · 2000 = 383 457.3; / 60 000 = 6.39095 kW;
  // 6.39095 / 0.8 = 7.98869 kW; 6.39095 / 0.7457 = 8.570 hp, 7.98869 / 0.7457 = 10.713 hp; 650 · 12 / (π · 3) = 827.61 rev/min;
  // by the force: 3.175 · 0.3048 · 2000 = 1935.48 N at 1.5 in = 0.0381 m = 73.74 Nm; / 1.355818 = 54.39 lbf·ft
  {
    card: 'power-turning', units: 'inch', values: { ap: '0.125', f: '0.012', vc: '650', kc: '2000', d: '3' }, efficiency: '0.8',
    expected: { p: '6.39095', p_spindle: '7.98869', p_hp: '8.570', p_spindle_hp: '10.713', n: '827.61', m: '73.74', m_lbf: '54.39' },
  },

  // vc = π · 10 · 2000 / 1000 = 62.832 m/min; 10 · 0.2 · 62.832 · 2000 / 240 000 = 1.0472 kW; / 0.8 = 1.3090 kW.
  // The torque by kc · f · D² / 8 = 2000 · 0.2 · 100 / 8000 = 5 Nm
  { card: 'power-drilling', units: 'mm', values: { d: '10', f: '0.2', n: '2000', kc: '2000' }, efficiency: '0.8', expected: { vc: '62.832', p: '1.0472', p_spindle: '1.3090', m: '5.00' } },
  // 0.5 in = 12.7 mm, 0.008 in = 0.2032 mm; vc = π · 0.5 · 1500 / 12 = 196.35 ft/min = 59.847 m/min;
  // 12.7 · 0.2032 · 59.847 · 2000 / 240 000 = 1.28704 kW; / 0.8 = 1.60880 kW; / 0.7457 = 1.7259 hp and 2.1574 hp;
  // by kc · f · D² / 8 = 2000 · 0.2032 · 161.29 / 8000 = 8.193 Nm; / 1.355818 = 6.043 lbf·ft
  {
    card: 'power-drilling', units: 'inch', values: { d: '0.5', f: '0.008', n: '1500', kc: '2000' }, efficiency: '0.8',
    expected: { vc: '196.35', p: '1.28704', p_spindle: '1.60880', p_hp: '1.7259', p_spindle_hp: '2.1574', m: '8.193', m_lbf: '6.043' },
  },
];

const decimalsOf = (text: string): number => text.split('.')[1]?.length ?? 0;

describe('against cases worked out by hand', () => {
  it.each(HAND)('$card in $units', ({ card, units, values, efficiency, expected }) => {
    const solution = solve(card, units, values, { efficiency });
    expect(solution.errors).toEqual({});
    const got = Object.fromEntries(Object.entries(expected).map(([id, text]) => [id, roundDecimal(solution.values[id].exact, decimalsOf(text))]));
    expect(got).toEqual(Object.fromEntries(Object.entries(expected).map(([id, text]) => [id, roundDecimal(text, decimalsOf(text))])));
  });

  it('covers the result and every output of every card in both units', () => {
    for (const units of ['mm', 'inch'] as const) {
      for (const card of cards.values()) {
        const given = new Set(HAND.filter((c) => c.card === card.id && c.units === units).flatMap((c) => Object.keys(c.expected)));
        const wanted = [...(card.result === undefined ? [] : [card.result]), ...idsOf(card.compute, units)];
        expect([card.id, units, wanted.filter((id) => !given.has(id))]).toEqual([card.id, units, []]);
      }
    }
  });
});

describe('every direction', () => {
  const directions = HAND.flatMap(({ card, units, values }) => idsOf(cardOf(card).solve, units).map((field) => ({ card, units, values, field })));

  it.each(directions)('$card in $units, solved for $field, comes back to the inputs', ({ card, units, values, field }) => {
    const result = cardOf(card).result as string;
    const all: Record<string, string> = { ...values, [result]: solve(card, units, values).values[result].exact };
    const solution = solve(card, units, { ...all, [field]: '' }, { result: field });
    expect(solution.errors).toEqual({});
    // Ten significant digits: the functions of the formulas are good for 15, the angles lose a few.
    expect(Number(solution.values[field].exact) / Number(all[field])).toBeCloseTo(1, 10);
  });

  it('has a formula for every field but the ones that are inputs only', () => {
    const inputsOnly = [...cards.values()].flatMap((card) => (['mm', 'inch'] as const).flatMap((units) =>
      card.fields.filter((field) => !idsOf(card.solve, units).includes(field.id)).map((field) => `${card.id}.${field.id}`)));
    expect([...new Set(inputsOnly)].sort()).toEqual([
      'angle-to-decimal.d', 'angle-to-decimal.m', 'angle-to-decimal.s', 'angle-to-dms.a',
      'chamfer.d', 'power-drilling.kc', 'power-milling.kc', 'power-milling.n', 'power-turning.d', 'power-turning.kc',
      'right-triangle-angle.hyp',
    ]);
  });
});

describe('degrees, minutes and seconds', () => {
  const decimal = (d: string, m: string, s: string) => solve('angle-to-decimal', 'mm', { d, m, s }).values.a.shown;
  const dms = (a: string) => ['d', 'm', 's'].map((id) => solve('angle-to-dms', 'mm', { a }).values[id].shown);

  it('takes the minus at any part for the whole angle', () => {
    // -(10 + 0.5 + 0.01), -(30 / 60), -(18 / 3600)
    expect([decimal('-10', '30', '36'), decimal('0', '-30', '0'), decimal('0', '0', '-18'), decimal('-10', '-30', '0')]).toEqual(['-10.51', '-0.5', '-0.005', '-10.5']);
  });

  it('writes the minus at the first part that is not zero', () => {
    expect([dms('-10.51'), dms('-0.5'), dms('-0.51'), dms('-0.005'), dms('0')]).toEqual([
      ['-10', '30', '36'], ['0', '-30', '0'], ['0', '-30', '36'], ['0', '0', '-18'], ['0', '0', '0'],
    ]);
  });

  it('never shows 60 seconds or 60 minutes', () => {
    // 10.9999999° is 10° 59' 59.99964", which rounds up to a whole degree
    expect(dms('10.9999999')).toEqual(['11', '0', '0']);
    expect(dms('0.0166666')).toEqual(['0', '1', '0']);
  });

  it('comes back to the angle', () => {
    for (const a of ['12.345', '-12.345', '-0.345', '359.9975', '0.005']) {
      const [d, m, s] = dms(a);
      expect(decimal(d, m, s)).toBe(a);
    }
  });
});

describe('power and torque', () => {
  const milling = { ap: '3', ae: '40', vf: '800', kc: '2000', n: '1000' };

  it('is shown to 0.01 kW and 0.01 Nm, as an estimate, at the tool', () => {
    for (const id of ['power-milling', 'power-turning', 'power-drilling']) {
      const card = cardOf(id);
      expect(card.estimate).toBe(true);
      expect(card.fields.find((field) => field.id === 'p')?.atTool).toBe(true);
      expect(card.fields.find((field) => field.id === 'kc')?.kind).toBe('material');
    }
    const { values } = solve('power-milling', 'mm', { ...milling, vf: '813' });
    // 3 · 40 · 813 · 2000 / 60 000 000 = 3.252; 3.252 · 9.549 = 31.05
    expect([values.p.shown, values.m.shown]).toEqual(['3.25', '31.05']);
  });

  it('shows a small tool with numbers other than 0', () => {
    const small = { ap: '2', ae: '1', vf: '300', kc: '2000', n: '20000' };
    // 2 · 1 · 300 · 2000 / 60 000 000 = 0.02 kW
    const { values } = solve('power-milling', 'mm', small, { efficiency: '0.8' });
    expect([values.p.shown, values.p_spindle.shown, values.m.shown]).toEqual(['0.02', '0.03', '0.01']);
    const drill = solve('power-drilling', 'mm', { d: '2', f: '0.03', n: '8000', kc: '2000' }).values;
    expect([drill.p.shown, drill.m.shown]).not.toContain('0');
  });

  it('gives every power and torque two decimals', () => {
    for (const card of builtinCards().cards) {
      for (const member of [...card.fields, ...(card.outputs ?? [])]) {
        if (['kW', 'hp', 'Nm', 'lbf·ft'].includes(member.unit as string)) expect([card.id, member.id, member.decimals]).toEqual([card.id, member.id, 2]);
      }
    }
  });

  it('shows hp and lbf·ft in inch only, and the power at the spindle with an efficiency only', () => {
    expect(solve('power-milling', 'mm', milling).hidden).toEqual(['p_spindle', 'p_hp', 'p_spindle_hp', 'm_lbf']);
    expect(solve('power-milling', 'mm', milling, { efficiency: '0.8' }).hidden).toEqual(['p_hp', 'p_spindle_hp', 'm_lbf']);
    expect(solve('power-milling', 'inch', milling).hidden).toEqual(['p_spindle', 'p_spindle_hp']);
    expect(solve('power-milling', 'inch', milling, { efficiency: '0.8' }).hidden).toEqual([]);
  });

  it('gives the power without a spindle speed, and no torque', () => {
    expect(Object.keys(solve('power-milling', 'mm', { ...milling, n: '' }).values)).toEqual(['p']);
    expect(Object.keys(solve('power-turning', 'mm', { ap: '3', f: '0.3', vc: '200', kc: '2000' }).values)).toEqual(['p']);
  });

  it('holds the power at the spindle against the machine, else the one at the tool; the torque as it is', () => {
    const flags = (efficiency: string | null, limits: Record<string, string>) => {
      const given = { units: 'mm', result: 'p', values: milling, efficiency, rounding: 3 } as const;
      const card = cardOf('power-milling');
      return limitFlags(card, given, solveCard(card, given), limits).map((flag) => flag.id);
    };
    // 3.2 kW at the tool, 4 kW at the spindle, 30.6 Nm, 1000 rev/min
    expect(flags('0.8', { 'spindle-power': '3.5' })).toEqual(['p_spindle']);
    expect(flags(null, { 'spindle-power': '3.5' })).toEqual([]);
    expect(flags(null, { 'spindle-power': '3' })).toEqual(['p']);
    expect(flags('0.8', { 'spindle-power': '4', 'spindle-torque': '30', 'spindle-speed': '999' })).toEqual(['n', 'm']);
    expect(flags('0.8', {})).toEqual([]);
  });
});
