// The markup of the card list, the card form and the unit switch: the test ids and attributes the
// runtime harness reads, the labels, and what each state looks like. Rendered with `svelte/server`
// over a card session with fakes; clicks and typing need a window, so what a button does is tested
// through the service and `cardView.ts`.

import { get } from 'svelte/store';
import { render } from 'svelte/server';
import { describe, expect, it, vi } from 'vitest';
import { hasKey } from '$lib/i18n';
import { CARD_GROUPS, CALCULATOR_TEST_IDS as ids, type LinkOutcome, type TapeValueRow } from '$lib/core/calculator/types';
import CardForm from './CardForm.svelte';
import CardList from './CardList.svelte';
import UnitsSwitch from './UnitsSwitch.svelte';
import { fakeCards, METRIC_ONLY, POWER, SPEED, STEEL } from './cardFakes';
import { groupCards, insertFromCard } from './cardView';

type Cards = ReturnType<typeof fakeCards>;

const form = (cards: Cards): string =>
  render(CardForm, { props: { service: cards.service, link: { insert: vi.fn(), useState: vi.fn() } } }).body;
const list = (cards: Cards, filter = ''): string => render(CardList, { props: { service: cards.service, filter } }).body;
const units = (cards: Cards): string => render(UnitsSwitch, { props: { service: cards.service } }).body;

/** The opening tags with this test id, and this `data-field` when given. */
function tags(html: string, testId: string, field?: string): string[] {
  return [...html.matchAll(/<[a-z]+\b[^>]*>/g)]
    .map((match) => match[0])
    .filter((tag) => tag.includes(`data-testid="${testId}"`) && (field === undefined || tag.includes(`data-field="${field}"`)));
}

function one(html: string, testId: string, field?: string): string {
  const found = tags(html, testId, field);
  expect(found, `${testId} ${field ?? ''}`).toHaveLength(1);
  return found[0];
}

const inputOf = (html: string, card: string, field: string): string =>
  html.match(new RegExp(`<input[^>]*id="calculator-card-${card}-${field}"[^>]*>`))?.[0] ?? '';

function speed(): Cards {
  const cards = fakeCards();
  cards.service.open('spindle-speed');
  cards.service.setValue('vc', '150');
  cards.service.setValue('d', '40');
  return cards;
}

function power(): Cards {
  const cards = fakeCards();
  cards.service.open('power-turning');
  cards.service.setMaterial('kc', STEEL);
  cards.service.setValue('vc', '100');
  return cards;
}

describe('the list', () => {
  const all = [METRIC_ONLY, POWER, SPEED];

  it('groups the cards in the order of the groups', () => {
    expect(groupCards(all, '').map((g) => [g.group, g.cards.map((c) => c.id)])).toEqual([
      ['cutting', ['spindle-speed']],
      ['power', ['power-turning']],
      ['units', ['dwell']],
    ]);
    for (const group of CARD_GROUPS) expect(hasKey(`calculatorCards.group.${group}`)).toBe(true);
  });

  it.each([
    ['SPEED', ['spindle-speed']],
    ['cutting', ['spindle-speed']],
    ['  turn  pow ', ['power-turning']],
    ['torque', ['power-turning']],
    ['units dwell', ['dwell']],
    ['mill', []],
  ])('narrows by title and group: %j', (filter, expected) => {
    expect(groupCards(all, filter).flatMap((g) => g.cards.map((c) => c.id))).toEqual(expected);
  });

  it('has a labelled filter and one button per card, the open one marked', () => {
    const html = list(speed());
    expect(one(html, ids.cardFilter)).toContain('aria-label="Filter cards"');
    expect(one(html, ids.cardList)).toContain('data-count="3"');
    const items = tags(html, ids.cardItem);
    expect(items).toHaveLength(3);
    expect(items[0]).toContain('data-card="spindle-speed"');
    expect(items[0]).toContain('data-active="1"');
    expect(items[0]).toContain('aria-current="true"');
    expect(items[1]).toContain('data-active="0"');
    expect(items.every((tag) => tag.startsWith('<button'))).toBe(true);
    expect(html).toContain('Cutting data');
  });

  it('shows the narrowed list and says when nothing matches', () => {
    expect(one(list(fakeCards(), 'dwell'), ids.cardList)).toContain('data-count="1"');
    expect(list(fakeCards(), 'zzz')).toContain('No card matches.');
    expect(list(fakeCards([]))).toContain('There is no card.');
  });
});

describe('the form', () => {
  it('asks for a card while none is open', () => {
    const html = form(fakeCards());
    expect(one(html, ids.cardForm)).toContain('data-card=""');
    expect(html).toContain('Choose a card.');
  });

  it('has a labelled field with its unit for each field, and the result read-only', () => {
    const html = form(speed());
    expect(one(html, ids.cardForm)).toContain('data-card="spindle-speed"');
    expect(one(html, ids.cardForm)).toContain('data-result="n"');
    expect(tags(html, ids.cardField)).toHaveLength(3);
    expect(html).toContain('for="calculator-card-spindle-speed-d"');
    expect(html).toContain('m/min');
    expect(html).toContain('From the cutting speed and the diameter.');
    expect(html).toContain('Of the tool or the part.');
    const n = inputOf(html, 'spindle-speed', 'n');
    expect(n).toContain('readonly');
    expect(n).toContain('value="1194"');
    expect(n).toContain('calculator-card-spindle-speed-n-calculated');
    expect(html).toContain('calculated');
    expect(inputOf(html, 'spindle-speed', 'd')).not.toContain('readonly');
    expect(inputOf(html, 'spindle-speed', 'd')).toContain('value="40"');
  });

  it('has a labelled mark beside each field with a formula, pressed on the result', () => {
    const html = form(speed());
    expect(tags(html, ids.cardResultMark)).toHaveLength(3);
    expect(one(html, ids.cardResultMark, 'n')).toContain('aria-pressed="true"');
    expect(one(html, ids.cardResultMark, 'd')).toContain('aria-pressed="false"');
    expect(one(html, ids.cardResultMark, 'd')).toContain('aria-label="Calculate Diameter"');

    const cards = fakeCards();
    cards.service.open('dwell');
    const dwell = form(cards);
    expect(tags(dwell, ids.cardResultMark)).toHaveLength(1);
    expect(one(dwell, ids.cardResultMark, 's')).toBeTruthy();
  });

  it('shows no result and offers nothing to keep while an input is empty', () => {
    const cards = speed();
    cards.service.setValue('d', '');
    const html = form(cards);
    expect(inputOf(html, 'spindle-speed', 'n')).toContain('value=""');
    expect(inputOf(html, 'spindle-speed', 'n')).toContain('placeholder="No result yet"');
    expect(one(html, ids.cardKeep, 'n')).toContain('disabled');
    expect(one(html, ids.cardInsert, 'n')).toContain('disabled');
    expect(tags(html, ids.cardError)).toEqual([]);
  });

  it('says an error in plain words at its field', () => {
    const cards = speed();
    cards.service.setValue('d', 'abc');
    const html = form(cards);
    expect(one(html, ids.cardError, 'd')).toContain('data-reason="notANumber"');
    expect(html).toContain('d is not a number.');
    expect(inputOf(html, 'spindle-speed', 'd')).toContain('aria-invalid="true"');
    expect(inputOf(html, 'spindle-speed', 'd')).toContain('calculator-card-spindle-speed-d-error');
  });

  it('flags a value above the limit of the machine, with the limit', () => {
    const cards = speed();
    expect(tags(form(cards), ids.cardFlag)).toEqual([]);
    cards.program({ limits: { 'spindle-speed': '1000' } });
    const html = form(cards);
    expect(one(html, ids.cardFlag, 'n')).toContain('data-limit="spindle-speed"');
    expect(html).toContain('Above the top spindle speed of the machine: 1000 rev/min.');
  });

  it('shows the outputs, "at the tool" without an efficiency, and that they are an estimate', () => {
    const cards = power();
    const html = form(cards);
    expect(tags(html, ids.cardOutput)).toHaveLength(1);
    expect(html).toContain('The results are an estimate.');
    expect(one(html, ids.cardAtTool, 'p')).toBeTruthy();
    expect(html).toContain('at the tool');
    expect(one(html, ids.cardKeep, 'p')).not.toContain('disabled');
    expect(tags(html, ids.cardResultMark)).toEqual([]);

    cards.program({ limits: { efficiency: '0.8', 'spindle-power': '5' } });
    const withMachine = form(cards);
    expect(tags(withMachine, ids.cardOutput)).toHaveLength(2);
    expect(tags(withMachine, ids.cardAtTool)).toEqual([]);
    expect(one(withMachine, ids.cardFlag, 'ps')).toContain('data-limit="spindle-power"');
    expect(withMachine).toContain('Above the spindle power of the machine: 5 kW. This is a rough check');
  });

  it('has the material list beside the number of a material, and no mark', () => {
    const html = form(power());
    expect(one(html, ids.materialPicker)).toContain('data-value="steel"');
    expect(one(html, ids.materialPicker)).toContain('id="calculator-card-power-turning-kc-picker"');
    expect(inputOf(html, 'power-turning', 'kc')).toContain('value="1800"');
    expect(inputOf(html, 'power-turning', 'kc')).toContain('aria-label="Material: specific cutting force"');
  });

  it('says when the card has no formula for the units', () => {
    const cards = fakeCards();
    cards.service.open('dwell');
    cards.service.setValue('rev', '5');
    expect(form(cards)).not.toContain('This card has no formula');
    cards.service.setUnits('inch');
    const html = form(cards);
    expect(html).toContain('This card has no formula for inch.');
    expect(one(html, ids.cardError, 's')).toContain('data-reason="noFormula"');
    expect(one(html, ids.cardResultMark, 's')).toContain('aria-pressed="true"');
  });

  it('offers Use State at Cursor on a card that takes a value of the program', () => {
    expect(one(form(speed()), ids.cardUseState)).toBeTruthy();
    expect(tags(form(power()), ids.cardUseState)).toEqual([]);
  });

  it('inserts a value with its address when it stands for a word', () => {
    expect(form(speed())).toContain('aria-label="Insert Spindle speed at the cursor, with its address"');
    expect(form(power())).toContain('aria-label="Insert Cutting power at the cursor"');

    const cards = speed();
    const insert = vi.fn((): LinkOutcome => ({ ok: true }));
    insertFromCard(cards.service, { insert }, 'n');
    expect(insert).toHaveBeenLastCalledWith(expect.objectContaining({ word: 'speed' }) as TapeValueRow, { asWord: true });
    const plain = power();
    insertFromCard(plain.service, { insert }, 'p');
    expect(insert).toHaveBeenLastCalledWith(expect.objectContaining({ unit: 'kW' }) as TapeValueRow, { asWord: false });
    expect(insertFromCard(plain.service, { insert }, 'ps')).toBeNull();
    expect(insert).toHaveBeenCalledTimes(2);
  });
});

describe('Insert and the tape', () => {
  const refused = { insert: (): LinkOutcome => ({ ok: false, issue: { reason: 'wrongBlock' } }) };

  it('puts a value on the tape once, however often it is refused', () => {
    const cards = speed();
    insertFromCard(cards.service, refused, 'n');
    insertFromCard(cards.service, refused, 'n');
    expect(cards.added).toHaveLength(1);
    cards.service.setValue('d', '20');
    insertFromCard(cards.service, refused, 'n');
    expect(cards.added).toHaveLength(2);
  });

  it('inserts the row To Tape has just put there', () => {
    const cards = speed();
    const row = cards.service.keep('n');
    const insert = vi.fn((): LinkOutcome => ({ ok: true }));
    insertFromCard(cards.service, { insert }, 'n');
    expect(cards.added).toHaveLength(1);
    expect(insert).toHaveBeenCalledWith(row, { asWord: true });
  });

  it('adds a row where another one is the current row', () => {
    const cards = speed();
    cards.service.keep('n');
    cards.current.set({ type: 'value', id: 9, name: 'r9', value: get(cards.current)!.value, unit: null, source: { kind: 'typed', text: '1+1' } });
    insertFromCard(cards.service, refused, 'n');
    expect(cards.added).toHaveLength(2);
  });

  it('To Tape always adds a row', () => {
    const cards = speed();
    cards.service.keep('n');
    cards.service.keep('n');
    expect(cards.added).toHaveLength(2);
  });
});

describe('the unit switch', () => {
  it('follows the program, with mm and a reason without one', () => {
    const html = units(fakeCards());
    const tag = one(html, ids.units);
    expect(tag).toContain('data-units="mm"');
    expect(tag).toContain('data-choice="auto"');
    expect(tag).toContain('data-assumed="0"');
    expect(tag).toContain('aria-label="Units"');
    expect(html.match(/type="radio"/g)).toHaveLength(3);
    expect(html).toContain('No program open, so mm.');
  });

  it('marks an assumed unit as the inspector does', () => {
    const cards = fakeCards();
    cards.program({ units: { value: 'inch', assumed: true, from: 'machine' } });
    const html = units(cards);
    expect(one(html, ids.units)).toContain('data-units="inch"');
    expect(one(html, ids.units)).toContain('data-assumed="1"');
    expect(html).toContain('Assumed: machine');
    expect(html).toContain('As the program (inch)');
  });

  it('says when the switch is set against the program', () => {
    const cards = fakeCards();
    cards.program({ units: { value: 'mm', assumed: true, from: 'profile' } });
    cards.service.setUnits('inch');
    const html = units(cards);
    const tag = one(html, ids.units);
    expect(tag).toContain('data-units="inch"');
    expect(tag).toContain('data-choice="inch"');
    expect(tag).toContain('data-assumed="0"');
    expect(html).toContain('The program at the cursor is in mm.');
  });

  it('says when the units of the program are not known', () => {
    const cards = fakeCards();
    cards.program({});
    expect(units(cards)).toContain('The units of the program are not known, so mm.');
  });
});
