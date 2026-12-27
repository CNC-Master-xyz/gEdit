// What the card list and the card form draw, worked out from the session and the program at the
// cursor, and what their buttons do (docs/planning/calculator.md, "Build plan of step 1"). Owner:
// Card form. No DOM, so it is tested in node.

import { formulasFor, isSolvable } from '$lib/app/calculatorCards';
import { forUnits } from '$lib/core/calculator/cards';
import {
  CARD_GROUPS,
  type CalcIssue,
  type CalcUnits,
  type CalculatorContext,
  type CalculatorLinkService,
  type CardDef,
  type CardField,
  type CardGroup,
  type CardLimit,
  type CardOutput,
  type CardSession,
  type CardSessionService,
  type LimitFlag,
  type LinkOutcome,
} from '$lib/core/calculator/types';
import { t } from '$lib/i18n';

// ---------------------------------------------------------------------------------------------
// The list
// ---------------------------------------------------------------------------------------------

export interface CardGroupView {
  group: CardGroup;
  title: string;
  cards: CardDef[];
}

export function groupTitle(group: CardGroup): string {
  switch (group) {
    case 'cutting':
      return t('calculatorCards.group.cutting');
    case 'power':
      return t('calculatorCards.group.power');
    case 'threads':
      return t('calculatorCards.group.threads');
    case 'geometry':
      return t('calculatorCards.group.geometry');
    case 'turning':
      return t('calculatorCards.group.turning');
    case 'units':
      return t('calculatorCards.group.units');
  }
}

/** The cards in their groups, narrowed to those whose title or group holds every typed word. */
export function groupCards(cards: readonly CardDef[], filter: string): CardGroupView[] {
  const words = filter.toLowerCase().split(/\s+/).filter(Boolean);
  return CARD_GROUPS.flatMap((group) => {
    const title = groupTitle(group);
    const found = cards.filter((card) => {
      const text = `${card.title} ${title}`.toLowerCase();
      return card.group === group && words.every((word) => text.includes(word));
    });
    return found.length === 0 ? [] : [{ group, title, cards: found }];
  });
}

// ---------------------------------------------------------------------------------------------
// The form
// ---------------------------------------------------------------------------------------------

/** What a field and an output have in common on the form. */
export interface ValueView {
  id: string;
  label: string;
  /** Empty for a value without a unit. */
  unit: string;
  /** The result or output as shown; for an input, what is typed. Empty when there is nothing. */
  text: string;
  /** True when there is a value to keep or insert. */
  hasValue: boolean;
  error: CalcIssue | undefined;
  flag: LimitFlag | undefined;
  atTool: boolean;
}

export interface FieldView extends ValueView {
  field: CardField;
  isResult: boolean;
  /** Carries the mark button. */
  solvable: boolean;
}

export interface OutputView extends ValueView {
  output: CardOutput;
}

export interface CardView {
  card: CardDef;
  fields: FieldView[];
  outputs: OutputView[];
  /** The card calculates nothing in the units in use. */
  noFormula: boolean;
  /** The card takes something from the state at the cursor. */
  takesState: boolean;
}

export function buildCardView(session: CardSession, context: CalculatorContext): CardView | null {
  const { card, units, result, solution, flags } = session;
  if (!card) return null;
  const noEfficiency = context.limits.efficiency === undefined;

  const common = (member: CardField | CardOutput): Omit<ValueView, 'text' | 'hasValue'> => ({
    id: member.id,
    label: member.label,
    unit: forUnits(member.unit, units) ?? '',
    error: solution.errors[member.id],
    flag: flags.find((flag) => flag.id === member.id),
    atTool: member.atTool === true && noEfficiency,
  });

  return {
    card,
    fields: card.fields.map((field) => {
      const isResult = field.id === result;
      const solved = isResult ? solution.values[field.id] : undefined;
      return {
        ...common(field),
        field,
        isResult,
        // The result keeps its mark also where these units have no formula for it.
        solvable: isResult || isSolvable(card, field, units),
        text: isResult ? (solved?.shown ?? '') : (session.values[field.id] ?? ''),
        hasValue: solved !== undefined,
      };
    }),
    outputs: (card.outputs ?? [])
      .filter((output) => !solution.hidden.includes(output.id))
      .map((output) => {
        const solved = solution.values[output.id];
        return { ...common(output), output, text: solved?.shown ?? '', hasValue: solved !== undefined };
      }),
    noFormula:
      (card.solve !== undefined || card.compute !== undefined) &&
      formulasFor(card.solve, units) === undefined &&
      formulasFor(card.compute, units) === undefined,
    takesState: card.fields.some((field) => field.state !== undefined),
  };
}

export function unitsName(units: CalcUnits): string {
  return units === 'mm' ? t('calculatorCards.units.mm') : t('calculatorCards.units.inch');
}

export function flagText(limit: CardLimit, max: string, unit: string): string {
  const params = { max, unit };
  switch (limit) {
    case 'spindle-speed':
      return t('calculatorCards.flag.speed', params);
    case 'spindle-power':
      return t('calculatorCards.flag.power', params);
    case 'spindle-torque':
      return t('calculatorCards.flag.torque', params);
  }
}

/** The mark of an assumed unit under the switch, as the inspector words it; null when nothing is assumed. */
export function assumedText(session: CardSession, context: CalculatorContext): string | null {
  if (session.unitsChoice !== 'auto' || !context.units?.assumed) return null;
  switch (context.units.from) {
    case 'machine':
      return t('calculatorCards.units.assumedMachine');
    case 'detected':
      return t('calculatorCards.units.assumedDetected');
    case 'profile':
      return t('calculatorCards.units.assumedProfile');
    default:
      return t('calculatorCards.units.assumed');
  }
}

/** What else the switch has to say: why mm, or that the program is in the other units. */
export function unitsNote(session: CardSession, context: CalculatorContext): string | null {
  const program = context.units?.value;
  if (session.unitsChoice !== 'auto') {
    return program === undefined || program === session.units
      ? null
      : t('calculatorCards.units.programIs', { units: unitsName(program) });
  }
  if (program !== undefined) return null;
  return context.docId !== null && context.isProgram ? t('calculatorCards.units.unknown') : t('calculatorCards.units.noProgram');
}

// ---------------------------------------------------------------------------------------------
// The buttons
// ---------------------------------------------------------------------------------------------

/**
 * A card's Insert: the value goes on the tape and from there into the program, with its address
 * when it stands for a word. A value that is the current row already is not added again: a refused
 * Insert is pressed a second time, and its text may ask for the name of the row. Null when there is
 * no value.
 */
export function insertFromCard(
  service: Pick<CardSessionService, 'keep'>,
  link: Pick<CalculatorLinkService, 'insert'>,
  id: string,
): LinkOutcome | null {
  const row = service.keep(id, true);
  return row ? link.insert(row, { asWord: row.word !== undefined }) : null;
}
