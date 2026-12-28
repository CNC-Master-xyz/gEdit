import { get, readable } from 'svelte/store';
import { describe, expect, it, vi } from 'vitest';
import { ALU, fakeCards, POWER, SPEED, STEEL } from '$lib/components/calculator/cardFakes';
import { EMPTY_CONTEXT, DEFAULT_ROUNDING } from '$lib/core/calculator/types';
import { createCardSession, isSolvable } from './calculatorCards';

/** The speed card with a cutting speed and a diameter typed. */
function speed() {
  const cards = fakeCards();
  cards.service.open('spindle-speed');
  cards.service.setValue('vc', '150');
  cards.service.setValue('d', '40');
  const now = () => get(cards.service.session);
  return { ...cards, now };
}

describe('the open card', () => {
  it('has no card before one is opened, and ignores an unknown id', () => {
    const { service } = fakeCards();
    expect(get(service.session).card).toBeNull();
    service.open('nothing');
    service.setValue('vc', '1');
    expect(get(service.session).card).toBeNull();
  });

  it('opens with the result the card names and calculates it from what is typed', () => {
    const { now } = speed();
    expect(now().result).toBe('n');
    expect(now().values).toEqual({ vc: '150', d: '40' });
    expect(now().solution.values.n.shown).toBe('1194');
  });

  it('calculates nothing while an input is empty', () => {
    const { service, now } = speed();
    service.setValue('d', '');
    expect(now().solution.values).toEqual({});
  });

  it('keeps each card as it was, also after another one and without a subscriber', () => {
    const { service, now } = speed();
    service.open('power-turning');
    expect(now().card).toBe(POWER);
    expect(now().values.a).toBe('2');
    service.open('spindle-speed');
    expect(now().card).toBe(SPEED);
    expect(now().values).toEqual({ vc: '150', d: '40' });
  });

  it('ignores typing into the result field', () => {
    const { service, now } = speed();
    service.setValue('n', '5');
    expect(now().solution.values.n.shown).toBe('1194');
    expect(now().values.n).toBeUndefined();
  });

  it('follows the cursor only while someone looks', () => {
    let subscribers = 0;
    const context = readable(EMPTY_CONTEXT, () => {
      subscribers += 1;
      return () => (subscribers -= 1);
    });
    const service = createCardSession({
      cards: { cards: [SPEED], problems: [] },
      solve: () => ({ values: {}, errors: {}, hidden: [] }),
      flags: () => [],
      context,
      rounding: readable(DEFAULT_ROUNDING),
      add: () => [],
      current: readable(null),
      materials: { state: readable({ loaded: false, rows: [], problems: [], blocked: null }), last: readable(null), pick: vi.fn() },
    });
    service.open('spindle-speed');
    expect(subscribers).toBe(0);
    const stop = service.session.subscribe(() => {});
    expect(subscribers).toBe(1);
    stop();
    expect(subscribers).toBe(0);
  });
});

describe('the result mark', () => {
  it('moves, and the old result becomes an input that shows what the form showed and counts unrounded', () => {
    const { service, now } = speed();
    service.setResult('vc');
    expect(now().result).toBe('vc');
    expect(now().values).toEqual({ d: '40', n: '1194' });
    expect(now().solution.values.vc.shown).toBe('150');
    // Back and forth without typing changes nothing.
    service.setResult('n');
    service.setResult('d');
    expect(now().solution.values.d.shown).toBe('40');
  });

  it('counts with the number itself once one is typed or filled over the old result', () => {
    const { service, now } = speed();
    service.setResult('vc');
    service.setValue('n', '1194');
    expect(now().solution.values.vc.shown).toBe('150.042');
    service.setResult('n');
    service.setResult('vc');
    service.fill({ speed: '1194' });
    expect(now().solution.values.vc.shown).toBe('150.042');
  });

  it('gives a field its typed text back when it had no result while it carried the mark', () => {
    const { service, now } = speed();
    service.setValue('vc', '');
    service.setResult('d');
    expect(now().solution.values).toEqual({});
    service.setResult('n');
    expect(now().values).toEqual({ vc: '', d: '40' });
  });

  it('stays on the result for a material, an unknown field and a field without a formula', () => {
    const { service, now } = speed();
    service.setResult('x');
    expect(now().result).toBe('n');
    service.open('dwell');
    service.setResult('rev');
    expect(now().result).toBe('s');
    expect(isSolvable(POWER, POWER.fields[0], 'mm')).toBe(false);
  });
});

describe('units', () => {
  it('are those of the program until the switch is used', () => {
    const { service, program, now } = speed();
    expect(now().units).toBe('mm');
    program({ units: { value: 'inch', assumed: false } });
    expect(now().units).toBe('inch');
    service.setUnits('mm');
    expect(now()).toMatchObject({ units: 'mm', unitsChoice: 'mm' });
    program({ units: { value: 'inch', assumed: true } });
    expect(now().units).toBe('mm');
    service.setUnits('auto');
    expect(now().units).toBe('inch');
  });

  it('never read a number typed as millimetres as inches', () => {
    const { service, now } = speed();
    service.setUnits('inch');
    expect(now().values).toEqual({ vc: '', d: '' });
    expect(now().solution.values).toEqual({});
    service.setValue('d', '1.5');
    service.setUnits('mm');
    expect(now().values).toEqual({ vc: '150', d: '40' });
    service.setUnits('inch');
    expect(now().values.d).toBe('1.5');
  });

  it('keep a value whose unit is the same in both', () => {
    const { service, now } = speed();
    service.setResult('vc');
    service.setUnits('inch');
    expect(now().values).toEqual({ d: '', n: '1194' });
  });

  it('take the rounding of the calculator for a value without decimals of its own', () => {
    const { service, rounding, now } = speed();
    service.setResult('vc');
    rounding.set({ mm: 1, inch: 4 });
    expect(now().solution.values.vc.shown).toBe('150');
  });
});

describe('use state at cursor', () => {
  const state = { 'surface-speed': '180', speed: '2000', 'feed-per-rev': '0.2' };

  it('fills the fields that take a value and never the result', () => {
    const { service, now } = speed();
    expect(service.fill(state).filled).toEqual(['vc']);
    expect(now().values.vc).toBe('180');
    expect(now().solution.values.n.shown).toBe('1432');
    service.setResult('vc');
    expect(service.fill(state).filled).toEqual(['n']);
    expect(now().values.n).toBe('2000');
  });

  it('answers nothing without a card or a field for the values', () => {
    const { service } = fakeCards();
    expect(service.fill(state).filled).toEqual([]);
    service.open('dwell');
    expect(service.fill(state).filled).toEqual([]);
  });

  it('leaves out a value in the units of the program while the switch says otherwise', () => {
    const { service, program, now } = speed();
    program({ units: { value: 'mm', assumed: false } });
    service.setUnits('inch');
    expect(service.fill(state).filled).toEqual([]);
    expect(now().values.vc).toBe('');
    service.setResult('vc');
    // rev/min is the same in both.
    expect(service.fill(state).filled).toEqual(['n']);
  });
});

describe('use state at cursor, a second time', () => {
  it('empties what the first time filled and the second does not, and keeps what was typed', () => {
    const { service, now } = speed();
    service.fill({ 'surface-speed': '180' });
    // The diameter was typed; the cutting speed is of the first block.
    service.setResult('d');
    expect(service.fill({ speed: '2000' })).toEqual({ filled: ['n'], emptied: ['vc'], otherUnits: [] });
    expect(now().values).toEqual({ vc: '', n: '2000' });
    service.setValue('vc', '200');
    expect(service.fill({ speed: '900' })).toEqual({ filled: ['n'], emptied: [], otherUnits: [] });
    expect(now().values).toEqual({ vc: '200', n: '900' });
  });

  it('keeps a calculated value once the result mark was moved away from it', () => {
    const { service, now } = speed();
    service.fill({ 'surface-speed': '180' });
    service.setResult('vc');
    service.setResult('d');
    expect(now().values).toEqual({ vc: '180', n: '1432' });
    expect(service.fill({ 'surface-speed': '100' })).toEqual({ filled: ['vc'], emptied: [], otherUnits: [] });
    expect(now().values).toEqual({ vc: '100', n: '1432' });
  });

  it('empties the value kept for the other units too, and changes nothing when it fills nothing', () => {
    const { service, now } = speed();
    service.setResult('d');
    service.fill({ 'surface-speed': '180', speed: '2000' });
    expect(service.fill({})).toEqual({ filled: [], emptied: [], otherUnits: [] });
    expect(now().values).toEqual({ vc: '180', n: '2000' });
    service.setUnits('inch');
    // The form shows no cutting speed in ft/min, so none was emptied there.
    expect(service.fill({ speed: '900' })).toEqual({ filled: ['n'], emptied: [], otherUnits: [] });
    service.setUnits('mm');
    expect(now().values).toEqual({ vc: '', n: '900' });
  });
});

describe('limits and efficiency', () => {
  it('flag nothing without a machine or without the limit', () => {
    const { program, now } = speed();
    expect(now().flags).toEqual([]);
    program({ machine: { id: 'm', name: 'Lathe' }, limits: { 'spindle-power': '1' } });
    expect(now().flags).toEqual([]);
  });

  it('flag a value above the limit of the effective machine', () => {
    const { program, now } = speed();
    program({ machine: { id: 'm', name: 'Lathe' }, limits: { 'spindle-speed': '1000' } });
    expect(now().flags).toEqual([{ id: 'n', limit: 'spindle-speed', max: '1000' }]);
  });

  it('hand the efficiency of the machine to the formulas', () => {
    const { service, program } = fakeCards();
    service.open('power-turning');
    service.setValue('kc', '1800');
    service.setValue('vc', '100');
    expect(get(service.session).solution.hidden).toContain('ps');
    program({ limits: { efficiency: '0.8' } });
    expect(get(service.session).solution.values.ps.shown).toBe('7.5');
  });
});

describe('the material', () => {
  function power() {
    const cards = fakeCards();
    cards.service.open('power-turning');
    const now = () => get(cards.service.session);
    return { ...cards, now };
  }

  it('puts the cutting force into the field and is remembered', () => {
    const { service, picks, now } = power();
    service.setMaterial('kc', STEEL);
    expect(now().values.kc).toBe('1800');
    expect(now().materials).toEqual({ kc: 'steel' });
    expect(picks).toEqual(['steel']);
  });

  it('starts with the one picked last, and follows the table', () => {
    const { last, table, now } = power();
    expect(now().values.kc).toBe('');
    last.set(ALU);
    expect(now().values.kc).toBe('700');
    expect(now().materials).toEqual({ kc: 'alu' });
    table.update((s) => ({ ...s, rows: [{ ...ALU, kc: 750 }] }));
    expect(now().values.kc).toBe('750');
  });

  it('is no material any more once a number is typed over it', () => {
    const { service, last, now } = power();
    service.setMaterial('kc', STEEL);
    service.setValue('kc', '2000');
    expect(now().materials).toEqual({});
    last.set(ALU);
    expect(now().values.kc).toBe('2000');
    service.setValue('kc', '');
    expect(now().values.kc).toBe('');
  });

  it('keeps the number when the row is removed', () => {
    const { service, table, last, now } = power();
    service.setMaterial('kc', STEEL);
    last.set(null);
    table.update((s) => ({ ...s, rows: [ALU] }));
    expect(now().values.kc).toBe('1800');
    expect(now().materials).toEqual({});
  });
});

describe('keep', () => {
  it('puts the result on the tape, not rounded, with its word and decimals', () => {
    const { service, added, now } = speed();
    const row = service.keep('n');
    expect(row).toMatchObject({ type: 'value', name: 'r1' });
    expect(added).toEqual([
      {
        type: 'value',
        value: now().solution.values.n.exact,
        unit: 'rev/min',
        source: { kind: 'card', cardId: 'spindle-speed', title: 'Spindle speed', label: 'Spindle speed' },
        decimals: 0,
        word: 'speed',
      },
    ]);
    expect(added[0]).toHaveProperty('value', expect.stringMatching(/^1193\.\d{3,}$/));
  });

  it('puts an output on the tape, without decimals or a word the card does not name', () => {
    const { service, added } = fakeCards();
    service.open('power-turning');
    service.setValue('kc', '1800');
    service.setValue('vc', '100');
    expect(service.keep('p')).not.toBeNull();
    expect(added[0]).not.toHaveProperty('word');
    expect(added[0]).toMatchObject({ unit: 'kW', decimals: 1, value: '6' });
    // Hidden without an efficiency, and in mm.
    expect(service.keep('ps')).toBeNull();
    expect(service.keep('hp')).toBeNull();
  });

  it('answers null for an input and while there is no value', () => {
    const { service, added } = speed();
    expect(service.keep('vc')).toBeNull();
    service.setValue('d', '');
    expect(service.keep('n')).toBeNull();
    expect(added).toEqual([]);
  });
});
