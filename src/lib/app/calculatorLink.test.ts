// The commands between the program and the calculator, through the service: Monaco's own text model behind a
// fake editor. The program lines were written for this test.

import { get, readable, writable } from 'svelte/store';
import { describe, expect, it } from 'vitest';
import { builtinCards, limitFlags, solveCard } from '$lib/core/calculator/cards';
import {
  DEFAULT_ROUNDING,
  LINK_REASONS,
  type CardDef,
  type CardSession,
  type DecimalText,
  type LinkOutcome,
  type ModalQuantity,
  type TapeRow,
  type TapeValueRow,
} from '$lib/core/calculator/types';
import { t } from '$lib/i18n';
import { createLineLinks } from '$lib/monaco/lineLinks';
import { calculatorRig, tapeRig, type RigOptions } from '../../../tests/unit/helpers/calculatorRig';
import { sent } from '../../../tests/unit/helpers/calculatorProgram';
import { preset } from '../../../tests/unit/helpers/inspectView';
import { createCardSession } from './calculatorCards';
import { createCalculatorContext } from './calculatorContext';
import { createCalculatorLink } from './calculatorLink';

function open(o: RigOptions) {
  const rig = calculatorRig(o);
  const tape = tapeRig();
  const session = writable({ card: null } as CardSession);
  const filled: Partial<Record<ModalQuantity, DecimalText>>[] = [];
  let shown = 0;
  const link = createCalculatorLink({
    ...rig.contextDeps(),
    editor: rig.editor,
    calculator: tape,
    cards: {
      session,
      fill: (values) => {
        filled.push(values);
        const fields = get(session).card?.fields ?? [];
        return { filled: fields.filter((f) => f.state !== undefined && values[f.state] !== undefined).map((f) => f.id), emptied: [], otherUnits: [] };
      },
    },
    context: createCalculatorContext(rig.contextDeps()),
    links: createLineLinks({ editor: rig.editor, docs: rig.docs }),
    showCalculator: () => void shown++,
    applyLines: rig.applyLines,
    status: rig.status,
    t,
  });
  const card = (...states: (ModalQuantity | undefined)[]): void => {
    const fields = states.map((state, i) => ({ id: `f${i}`, label: 'Field', ...(state ? { state } : {}) }));
    session.set({ card: { id: 'c', title: 'Card', group: 'cutting', fields } as CardDef } as CardSession);
  };
  return { rig, tape, link, filled, card, shown: () => shown };
}

/** The same program with the shipped cards behind Use State at Cursor, and `cardId` open. */
function withCards({ rig, tape }: ReturnType<typeof open>, cardId: string) {
  const context = createCalculatorContext(rig.contextDeps());
  const cards = createCardSession({
    cards: builtinCards(),
    solve: solveCard,
    flags: limitFlags,
    context: { subscribe: (run) => (run(context.now()), () => {}) },
    rounding: readable(DEFAULT_ROUNDING),
    add: () => [],
    current: tape.current,
    materials: { state: readable({ loaded: true, rows: [], problems: [], blocked: null }), last: readable(null), pick: () => {} },
  });
  cards.open(cardId);
  const link = createCalculatorLink({
    ...rig.contextDeps(),
    editor: rig.editor,
    calculator: tape,
    cards,
    context,
    links: createLineLinks({ editor: rig.editor, docs: rig.docs }),
    showCalculator: () => {},
    applyLines: rig.applyLines,
    status: rig.status,
    t,
  });
  return { cards, link };
}

const row = (value: string, o: Partial<TapeValueRow> = {}): TapeValueRow => ({ type: 'value', id: 1, name: 'r1', value, unit: null, source: { kind: 'typed', text: value }, ...o });
const reason = (o: LinkOutcome): string => (o.ok ? 'ok' : o.issue.reason);
const written = (r: TapeRow): string => (r.type === 'note' ? `${r.written}: ${r.issue.reason}` : `${r.source.kind === 'document' ? r.source.program?.written : ''} = ${r.value} ${r.unit}`);

const isB = { numberInput: preset('fanuc-gcode', 'is-b') };
const PROGRAM = 'G21 G90 G94\nG1 X50 Y#101 Z-1.5 F200\nM30';

describe('Send Selection to Calculator', () => {
  it('puts the values and the notes on the tape in the order of the program, and shows the calculator', () => {
    const { rig, tape, link, shown } = open({ text: PROGRAM, params: isB });
    rig.select(2, 'G1 X50 Y#101 Z-1.5 F200');
    expect(link.sendSelection()).toEqual({ ok: true });
    expect(tape.rows().map(written)).toEqual(['X50 = 0.05 mm', 'Y#101: variable', 'Z-1.5 = -1.5 mm', 'F200 = 200 mm/min']);
    expect(tape.rows()[0]).toMatchObject({ decimals: 2, source: { title: 'Test.nc', line: 2, program: { reading: 'increments', step: '0.001' } } });
    expect(shown()).toBe(1);
    expect(rig.statuses).toEqual([]);
  });

  it('puts plain arithmetic into the input line', () => {
    const { rig, tape, link } = open({ text: '(DEPTH 12.5+3.2 )' });
    rig.select(1, '12.5+3.2');
    expect(link.sendSelection()).toEqual({ ok: true });
    expect(tape.input).toBe('12.5+3.2');
    expect(tape.rows()).toEqual([]);
  });

  it('goes back to the line, also after an edit above it, until the document is closed', () => {
    const { rig, tape, link } = open({ text: PROGRAM, params: isB });
    rig.select(2, 'X50');
    link.sendSelection();
    const [sent] = tape.rows();
    rig.insertLine(1, '(NOTE)');
    expect(link.goTo(sent)).toBe(true);
    expect(rig.reveals).toEqual([{ docId: 'd1', line: 3 }]);
    expect([...get(link.lines).values()]).toEqual([3]);
    rig.close();
    expect(link.goTo(sent)).toBe(false);
    expect(get(link.lines).size).toBe(0);
    expect(link.goTo(row('5'))).toBe(false);
  });

  it('lets a link go when its row leaves the tape', () => {
    const { rig, tape, link } = open({ text: PROGRAM, params: isB });
    rig.select(2, 'X50');
    link.sendSelection();
    tape.clear();
    expect(get(link.lines).size).toBe(0);
  });
});

describe('writing', () => {
  it('replaces the value of a word in one undo step', () => {
    const { rig, link } = open({ text: PROGRAM, params: isB });
    rig.select(2, 'X50');
    expect(link.replace(row('12'))).toEqual({ ok: true });
    expect(rig.text()).toBe('G21 G90 G94\nG1 X12. Y#101 Z-1.5 F200\nM30');
    rig.model.undo();
    expect(rig.text()).toBe(PROGRAM);
  });

  it('inserts the current row of the tape at the cursor, with its address when asked', () => {
    const { rig, tape, link } = open({ text: 'G21 G94\nM3 ' });
    tape.current.set(row('3183.0989', { word: 'speed', decimals: 0 }));
    rig.moveTo(2, 4);
    expect(link.insert(undefined, { asWord: true })).toEqual({ ok: true });
    expect(rig.text()).toBe('G21 G94\nM3 S3183');
    rig.model.undo();
    expect(rig.text()).toBe('G21 G94\nM3 ');
  });

  it('calculates in one undo step', () => {
    const { rig, link } = open({ text: 'G1 X12.5+3.2 Y1.', params: isB });
    rig.select(1, '12.5+3.2');
    expect(link.calculateSelection()).toEqual({ ok: true });
    expect(rig.text()).toBe('G1 X15.7 Y1.');
    rig.model.undo();
    expect(rig.text()).toBe('G1 X12.5+3.2 Y1.');
  });

  it('changes nothing in a read-only document', () => {
    const { rig, link } = open({ text: 'G1 X12.5+3.2', readOnly: true });
    rig.select(1, '12.5+3.2');
    expect([link.insert(row('1')), link.replace(row('1')), link.calculateSelection()].map(reason)).toEqual(['readOnly', 'readOnly', 'readOnly']);
    expect(rig.text()).toBe('G1 X12.5+3.2');
    expect(rig.statuses[0]).toBe('Test.nc is read-only.');
  });
});

describe('a line that is too long to be read', () => {
  // Read as empty, it was written back as nothing but the result.
  const long = `N10 ${'G1 X12.5 Y3. F200 '.repeat(250)}(5+3 )`;
  const text = `G21 G90 G94\n${long}\nM30`;

  it.each<[string, (x: ReturnType<typeof open>) => LinkOutcome]>([
    ['Insert as Word', ({ rig, link }) => (rig.moveTo(2, 1), link.insert(row('3183', { word: 'speed', unit: 'rev/min' }), { asWord: true }))],
    ['Insert', ({ rig, link }) => (rig.moveTo(2, 1), link.insert(row('5')))],
    ['Replace', ({ rig, link }) => (rig.select(2, 'X12.5'), link.replace(row('5')))],
    ['Calculate Selection', ({ rig, link }) => (rig.select(2, '5+3'), link.calculateSelection())],
    ['Send Selection', ({ rig, link }) => (rig.select(2, 'X12.5'), link.sendSelection())],
    ['Send Selection of arithmetic', ({ rig, link }) => (rig.select(2, '5+3'), link.sendSelection())],
  ])('%s leaves it as it is and says why', (_, run) => {
    const x = open({ text, params: isB });
    expect(reason(run(x))).toBe('blockTooLong');
    expect(x.rig.text()).toBe(text);
    expect(x.tape.rows()).toEqual([]);
    expect(x.rig.statuses[0]).toContain('4000 characters');
  });

  it('is no reason to refuse the line beside it, unless a line can carry the block on', () => {
    const mill = open({ text: `${long}\nG1 X50.`, params: isB });
    mill.rig.select(2, 'X50.');
    expect(mill.link.replace(row('12'))).toEqual({ ok: true });
    const klartext = open({ profile: 'heidenhain-klartext', text: `L ${'X+1 '.repeat(1100)}\nL X+50` });
    klartext.rig.select(2, 'X+50');
    expect(reason(klartext.link.replace(row('12')))).toBe('blockTooLong');
  });
});

describe('Use State at Cursor', () => {
  const lathe = { profile: 'fanuc-lathe', params: { numberInput: preset('fanuc-lathe', 'calculator') } };

  it('fills the speed and the feed under a fixed speed', () => {
    const { rig, link, card, filled } = open({ text: 'G21 G94 G97 S3000 M3\nG1 X5. F200' });
    card('speed', 'feed-per-min');
    rig.moveTo(2);
    expect(link.useState()).toEqual({ ok: true });
    expect(filled).toEqual([{ speed: '3000', 'feed-per-min': '200' }]);
  });

  it('fills the cutting speed, and no speed in rev/min, under constant surface speed', () => {
    const { rig, link, card, filled } = open({ ...lathe, text: 'G21 G99 G96 S180 M3\nG1 X50. F0.25' });
    card('surface-speed', 'speed');
    rig.moveTo(2);
    expect(link.useState()).toEqual({ ok: true });
    expect(filled).toEqual([{ 'surface-speed': '180', 'feed-per-rev': '0.25' }]);
  });

  it('says why the speed in force is not taken, but only to a card that takes one', () => {
    const { link, card } = open({ text: 'G94 G97 S#101 M3' });
    card('speed');
    expect(reason(link.useState())).toBe('variable');
    card(undefined);
    expect(reason(link.useState())).toBe('nothingToFill');
  });
});

// Roadmap 5f-20: with the shipped cards, the program behind both and the text of the status bar.
describe('Use State at Cursor at a second block', () => {
  const at = (text: string, card: string) => {
    const x = open({ text });
    const real = withCards(x, card);
    /** The fields of the card after Use State at Cursor in `line`, and what the status bar says. */
    const use = (line: number) => {
      x.rig.moveTo(line);
      x.rig.statuses.length = 0;
      x.rig.warnings.length = 0;
      expect(real.link.useState()).toEqual({ ok: true });
      // What was left out of a filled card is a warning, not an error (5f-14).
      expect(x.rig.warnings).toEqual(x.rig.statuses);
      return { values: get(real.cards.session).values, said: x.rig.statuses.join('|') };
    };
    return { ...real, use };
  };

  it('never leaves the speed of one block beside the feed of another, and says what it did not take', () => {
    const { use } = at('G21 G94 G97 S3000 M3\nG1 X5. F500\nG1 X6. S#101 F800', 'power-milling');
    expect(use(2)).toMatchObject({ values: { n: '3000', vf: '500' }, said: '' });
    expect(use(3)).toMatchObject({
      values: { n: '', vf: '800' },
      said: 'S#101 is a variable or a calculation of the control. Its value is not known here. Emptied, because the value came from another block: Spindle speed.',
    });
    expect(use(2)).toMatchObject({ values: { n: '3000', vf: '500' }, said: '' });
  });

  it('empties the feed when the units switch keeps the new one out', () => {
    const { use, cards } = at('G21 G94 G97 S3000 M3\nG1 X5. F500\nG1 X6. S900 F800', 'power-milling');
    use(2);
    cards.setUnits('inch');
    expect(use(3)).toMatchObject({
      values: { n: '900', vf: '' },
      said: 'Not filled: Feed per minute. The card is in inch and the program in mm.',
    });
    cards.setUnits('mm');
    expect(get(cards.session).values).toMatchObject({ n: '900', vf: '' });
  });

  it('keeps what the user typed beside the value of the program', () => {
    const { use, cards } = at('G21 G94 G97 S3000 M3\nG1 X5. F500', 'feed-per-tooth');
    cards.setValue('fz', '0.1');
    cards.setValue('z', '4');
    expect(use(2)).toMatchObject({ values: { fz: '0.1', z: '4', n: '3000' }, said: '' });
  });

  it('says nothing of the other units when the program changes them and the new feed is on the card', () => {
    const { use } = at('G21 G94 G97 S3000 M3\nG1 X5. F500\nG20\nG1 X1. S900 F30.', 'power-milling');
    expect(use(2)).toMatchObject({ values: { n: '3000', vf: '500' }, said: '' });
    expect(use(4)).toMatchObject({ values: { n: '900', vf: '30' }, said: '' });
  });

  it('calculates the feed for the same feed per tooth at another speed', () => {
    const { use, cards } = at('G21 G94 G97 S3000 M3\nG1 X5. F1200\nG1 X6. S6000', 'feed-per-tooth');
    cards.setValue('z', '4');
    cards.setResult('fz');
    use(2);
    expect(get(cards.session).solution.values.fz.shown).toBe('0.1');
    cards.setResult('vf');
    expect(use(2)).toMatchObject({ values: { fz: '0.1', n: '3000' }, said: '' });
    expect(use(3)).toMatchObject({ values: { fz: '0.1', z: '4', n: '6000' }, said: '' });
    expect(get(cards.session).solution.values.vf.shown).toBe('2400');
  });

  it('does not speak of a feed on a card that takes a speed only', () => {
    expect(at('G21 G94 G97 S3000 M3\nG1 X5. F#102', 'dwell').use(2).said).toBe('');
  });
});

describe('every refusal', () => {
  const okuma = (id: string) => ({ profile: 'okuma-osp-mill', params: { numberInput: preset('okuma-osp-mill', id) } });
  type Try = [o: RigOptions, run: (x: ReturnType<typeof open>) => LinkOutcome];
  const send = (part: string): Try[1] => ({ rig, link }) => (rig.select(1, part), link.sendSelection());
  const replace = (part: string, value: string, o?: Partial<TapeValueRow>): Try[1] => ({ rig, link }) => (rig.select(1, part), link.replace(row(value, o)));
  /** A word of the program over another one. */
  const copy = (from: string, to: string): Try[1] => ({ rig, link }) => (rig.select(1, to), link.replace(row('', sent('fanuc-lathe/calculator', rig.text(), from).row as TapeValueRow)));
  const calculate = (part: string): Try[1] => ({ rig, link }) => (rig.select(1, part), link.calculateSelection());

  const TRIES: Record<(typeof LINK_REASONS)[number], Try> = {
    noDocument: [{ text: 'X1.' }, ({ rig, link }) => (rig.close(), link.sendSelection())],
    notProgram: [{ text: 'X1.', path: '/tmp/a.json' }, send('X1.')],
    readOnly: [{ text: 'X1.', readOnly: true }, replace('X1.', '2')],
    noSelection: [{ text: 'X1.' }, ({ link }) => link.sendSelection()],
    severalSelections: [{ text: 'X1.' }, ({ rig, link }) => ((rig.cursor = { ...rig.cursor, selections: 2 }), link.insert(row('1')))],
    severalLines: [{ text: 'X1.\nX2.' }, replace('X1.\nX2.', '3')],
    crossesChannels: [
      { text: 'X1.\nX2.' },
      ({ rig, link }) => {
        rig.select(1, 'X1.\nX2.');
        rig.selection = { ...rig.selection!, crossesJunction: true };
        return link.sendSelection();
      },
    ],
    tooLong: [{ text: 'X1.\nX2.' }, send('X1.\nX2.')],
    blockTooLong: [{ text: `X1. (${'-'.repeat(4000)})` }, replace('X1.', '2')],
    noNumber: [{ text: 'G1 M8' }, send('G1 M8')],
    variable: [{ text: 'G1 X#101' }, replace('X#101', '5')],
    needsMachine: [{ profile: 'okuma-osp-mill', text: 'G1 X50' }, replace('X50', '5')],
    unknownStep: [{ profile: 'fanuc-lathe', params: { numberInput: preset('fanuc-lathe', 'is-b') }, text: 'G1 A45000' }, replace('A45000', '30')],
    timeSteps: [{ text: 'G4 P1000' }, replace('P1000', '2')],
    inchFeed: [{ profile: 'heidenhain-klartext', text: 'L A+90 F100 INCH' }, replace('F100', '20')],
    mmOrInch: [{ profile: 'sinumerik-mill', text: 'G70 G94 F500' }, replace('F500', '20')],
    storedFeed: [{ ...okuma('okuma-1mm'), text: 'G94 G1 F5' }, replace('F5', '200')],
    notArithmetic: [{ text: 'G1 X1.' }, calculate('X1.')],
    cannotCalculate: [{ text: '(1/0 )' }, calculate('1/0')],
    stateNotReady: [{ text: 'X1.' }, ({ rig, link }) => (rig.select(1, 'X1.'), (rig.ready = false), link.sendSelection())],
    noResult: [{ text: 'X1.' }, ({ link }) => link.insert()],
    noWord: [{ text: 'M3 ' }, ({ link }) => link.insert(row('5'), { asWord: true })],
    wrongMode: [{ text: 'G94' }, ({ link }) => link.insert(row('0.2', { word: 'feed-per-rev' }), { asWord: true })],
    otherUnits: [{ text: 'G21 G1 X5.' }, replace('X5.', '1', { unit: 'in' })],
    otherKind: [{ text: 'G1 X5.' }, replace('X5.', '0.2', { unit: 'mm/rev' })],
    threadLead: [{ text: 'G95 G33 Z-5. F1.5' }, replace('F1.5', '0.2', { unit: 'mm/rev' })],
    isDiameter: [{ profile: 'fanuc-lathe', params: { numberInput: preset('fanuc-lathe', 'calculator') }, text: 'G1 X5. Z3.' }, copy('X5.', 'Z3.')],
    notDiameter: [{ profile: 'fanuc-lathe', params: { numberInput: preset('fanuc-lathe', 'calculator') }, text: 'G1 X5. Z3.' }, copy('Z3.', 'X5.')],
    needsAddress: [{ ...okuma('okuma-10um'), text: ' ' }, ({ link }) => link.insert(row('5'))],
    notExact: [{ text: 'T5 M6' }, replace('T5', '2.5')],
    wordThere: [{ text: 'G97 S5 M3' }, ({ link }) => link.insert(row('800', { word: 'speed' }), { asWord: true })],
    wrongBlock: [{ text: 'O1000' }, ({ link }) => link.insert(row('800', { word: 'speed' }), { asWord: true })],
    feedBlock: [{ profile: 'heidenhain-klartext', text: 'LBL 5' }, ({ link }) => link.insert(row('400', { word: 'feed-per-min' }), { asWord: true })],
    speedBlock: [{ profile: 'heidenhain-klartext', text: 'L X+5' }, ({ link }) => link.insert(row('800', { word: 'speed' }), { asWord: true })],
    inComment: [{ text: '(NOTE)' }, ({ link }) => link.insert(row('800', { word: 'speed' }), { asWord: true })],
    ownFeed: [{ profile: 'heidenhain-klartext', text: 'L X+5 M103' }, ({ rig, link }) => (rig.moveTo(1, 11), link.insert(row('400', { word: 'feed-per-min' }), { asWord: true }))],
    roundsToZero: [{ text: 'G1 X5.' }, replace('X5.', '0.0004')],
    noCard: [{ text: 'M3' }, ({ link }) => link.useState()],
    nothingToFill: [{ text: 'M3' }, ({ link, card }) => (card('speed'), link.useState())],
    cardUnits: [
      { text: 'G21 G94 G1 X5. F200' },
      (x) => {
        const real = withCards(x, 'power-milling');
        real.cards.setUnits('inch');
        return real.link.useState();
      },
    ],
    changed: [
      { text: 'X1.' },
      ({ rig }) => {
        rig.select(1, 'X1.');
        const stuck = { ...rig.contextDeps(), editor: rig.editor, calculator: tapeRig(), links: createLineLinks({ editor: rig.editor, docs: rig.docs }) };
        const rest = { cards: { session: writable({ card: null } as CardSession), fill: () => ({ filled: [], emptied: [], otherUnits: [] }) }, context: createCalculatorContext(rig.contextDeps()), showCalculator: () => {} };
        return createCalculatorLink({ ...stuck, ...rest, applyLines: () => ({ changedLines: 0 }), status: rig.status, t }).replace(row('2'));
      },
    ],
  };

  it.each(LINK_REASONS.map((r) => [r]))('%s: with its reason, a sentence in the status bar, and the text unchanged', (name) => {
    const [o, run] = TRIES[name];
    const x = open(o);
    expect(reason(run(x))).toBe(name);
    expect(x.rig.statuses).toHaveLength(1);
    expect(x.rig.statuses[0]).toMatch(/^[A-Z0-9].*\.$/);
    expect(x.rig.statuses[0]).not.toMatch(/calculator(Link|Core)\.|\{/);
    expect(x.rig.text()).toBe(o.text);
    expect(x.tape.rows()).toEqual([]);
  });
});
