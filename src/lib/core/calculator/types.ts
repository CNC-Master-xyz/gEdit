// The contracts of the calculator, step 1 (docs/planning/calculator.md, "Build plan of step 1").
//
// Types, and the few constants more than one package needs. No Monaco, no Tauri, no store is
// created here, so every layer may import it.

import type { Readable } from 'svelte/store';
import type { ValueUnit } from '$lib/core/codes/inspect';
import type { ParamSource } from '$lib/core/machines/types';
import type { DocId } from '$lib/app/types';

// ---------------------------------------------------------------------------------------------
// Ids
// ---------------------------------------------------------------------------------------------

/** The panel of the right region (`layout.show`). */
export const CALCULATOR_PANEL_ID = 'calculator';
/** The page (`pages.show`). */
export const CALCULATOR_PAGE_ID = 'calculator';

/** The `data-testid`s. The components and the runtime harness read them here; the attributes are in the build plan. */
export const CALCULATOR_TEST_IDS = {
  // Shell
  pageTab: 'page-tab',
  pageTabClose: 'page-tab-close',
  pageHost: 'page-host',
  panel: 'calculator-panel',
  page: 'calculator-page',
  input: 'calculator-input',
  inputError: 'calculator-input-error',
  tape: 'calculator-tape',
  tapeRow: 'calculator-tape-row',
  tapeLink: 'calculator-tape-link',
  insert: 'calculator-insert',
  replace: 'calculator-replace',
  clear: 'calculator-clear',
  openPage: 'calculator-open-page',
  rounding: 'calculator-rounding',
  // Card form
  cardFilter: 'calculator-card-filter',
  cardList: 'calculator-card-list',
  cardItem: 'calculator-card-item',
  cardForm: 'calculator-card-form',
  cardField: 'calculator-card-field',
  cardResultMark: 'calculator-card-result-mark',
  cardOutput: 'calculator-card-output',
  cardError: 'calculator-card-error',
  cardFlag: 'calculator-card-flag',
  cardAtTool: 'calculator-card-at-tool',
  cardKeep: 'calculator-card-keep',
  cardInsert: 'calculator-card-insert',
  cardUseState: 'calculator-card-use-state',
  units: 'calculator-units',
  // Materials
  materialPicker: 'material-picker',
  materialFilter: 'material-filter',
  materialOption: 'material-option',
  materialEdit: 'material-edit',
  materialsPage: 'materials-page',
  materialRow: 'material-row',
} as const;

// ---------------------------------------------------------------------------------------------
// Numbers and problems
// ---------------------------------------------------------------------------------------------

/** Plain decimal text: `-2.5`, `10`, `0.3`. No `+`, no exponent, a point, no trailing zeros. Never a JS number. */
export type DecimalText = string;

export type CalcUnits = 'mm' | 'inch';

/** Why a line or a card has no value. */
export const EVAL_REASONS = [
  'empty', // nothing typed
  'syntax', // { detail }
  'decimalComma', // a number written with a comma
  'unknownName', // { name }
  'notANumber', // { param }
  'divisionByZero',
  'outOfRange', // { fn, value }
  'tooLarge',
  'wholeNumber', // a fraction where a card field takes whole numbers
  'min', // { min }
  'max', // { max }
  'cuttingForce', // { min }: a specific cutting force no material has, as `2,500` read as 2.5
  'noFormula', // the card has no formula for these units
] as const;
export type EvalReason = (typeof EVAL_REASONS)[number];

/** Why nothing was read from the program or written to it. */
export const LINK_REASONS = [
  'noDocument',
  'notProgram',
  'readOnly', // { name }
  'noSelection',
  'severalSelections', // more than one cursor
  'severalLines', // Replace and Calculate Selection work in one line
  'crossesChannels', // a selection in a channel pane that spans another channel
  'tooLong', // { max }: more lines than one selection may hold
  'blockTooLong', // { max, lines }: a line or a block that is not read whole
  'noNumber', // nothing in the selection has a number
  'variable', // { word }: a variable or a calculation of the control
  'needsMachine', // { word }: how the number is read depends on the machine, and none is chosen
  'unknownStep', // { word }: the machine counts steps, and nobody has said in which step this word counts
  'timeSteps', // { word }: a dwell as a count of the smallest time of the control
  'inchFeed', // { word }: a feed per minute in an inch program, on a control that may count tenths of an inch
  'mmOrInch', // { word }: a feed that may be in mm or in inch at this place
  'storedFeed', // { word }: the number picks a feed stored on the machine
  'notArithmetic', // Calculate Selection: something in it is not plain arithmetic
  'cannotCalculate', // { detail }: arithmetic with no result (a division by zero)
  'stateNotReady', // the state at the cursor is still being worked out
  'noResult', // nothing on the tape to write
  'noWord', // the profile has no such word (no spindle word, no feed word)
  'wrongMode', // { word }: a speed in rev/min while a cutting speed is in force, a feed per rev under feed per minute
  'otherUnits', // { unit, units }: a result in inch in an mm program, or the reverse
  'otherKind', // { word, unit }: the word takes another kind of value, or nothing says which kind it takes
  'threadLead', // { word }: a feed over the lead of a thread
  'isDiameter', // { word }: a diameter of the program into a word that is none
  'notDiameter', // { word }: a length of the program that is no diameter into a diameter word
  'needsAddress', // on this machine a number means nothing without its address
  'notExact', // { value }: the word cannot hold the value on this machine
  'wordThere', // { word }: the block has the word already
  'wrongBlock', // { word }: the block takes no such word
  'feedBlock', // { word }: the same on Heidenhain, where a feed stands in a tool call or in a block that moves
  'speedBlock', // { word }: the same on Heidenhain, where the speed stands in a tool call
  'inComment', // Insert as Word: the cursor is in a comment, or the line has nothing else
  'ownFeed', // { word, code }: behind this M function the feed word belongs to the function
  'roundsToZero', // the result is not 0, and its decimals would write 0
  'noCard', // no card is open
  'nothingToFill', // the open card takes nothing the state has
  'cardUnits', // { fields, card, program }: a value in the units of the program, and the card is in the others
  'changed', // the program changed in between
] as const;
export type LinkReason = (typeof LINK_REASONS)[number];

/** A problem by reason; `core/calculator/issues.ts` has the message of each. Tests compare the reason. */
export interface CalcIssue {
  reason: EvalReason | LinkReason;
  params?: Record<string, string>;
}

// ---------------------------------------------------------------------------------------------
// Values from the program
// ---------------------------------------------------------------------------------------------

/**
 * What a card field stands for in the program: what Use State at Cursor fills in, and the word a
 * result is written as. `speed` is the spindle word in rev/min, `surface-speed` the same word as a
 * cutting speed; the feeds are the feed word in the unit named.
 */
export const MODAL_QUANTITIES = ['speed', 'surface-speed', 'feed-per-min', 'feed-per-rev', 'feed-per-tooth'] as const;
export type ModalQuantity = (typeof MODAL_QUANTITIES)[number];

/** One word of a program as a value. */
export interface ProgramValue {
  /** The address as the inspector names it: `X`, `F`, `S2`, `,R`, `Q200`. */
  address: string;
  /** As written: `X50`. */
  written: string;
  /** What the machine reads. For a word with no number class (a tool, a count) the number as written. */
  value: DecimalText;
  unit: ValueUnit | null;
  /** `as-written`; `increments`: a number without a point counts steps; `scaled`: every number times the step. */
  reading: 'as-written' | 'increments' | 'scaled';
  /** The step of `increments` and `scaled`, in `unit`; null for `as-written`. */
  step: DecimalText | null;
  /** The value is a diameter (diameter programming); it is kept as a diameter. */
  diameter: boolean;
  incremental: boolean;
  /** The lead of a thread, written with the feed word. */
  lead?: true;
  /** 1-based document line, and the word's place in it (UTF-16 offsets, end exclusive). */
  line: number;
  start: number;
  end: number;
}

/** A word of the selection that is not taken, and why (`variable`, `needsMachine`, `unknownStep`, `timeSteps`, `inchFeed`, `mmOrInch`, `storedFeed`). */
export interface SkippedWord {
  written: string;
  line: number;
  issue: CalcIssue;
}

/** What a selection holds. */
export type SelectionReading =
  | { kind: 'values'; values: ProgramValue[]; skipped: SkippedWord[] }
  /** Plain arithmetic: goes to the input line as it is. */
  | { kind: 'arithmetic'; text: string }
  | { kind: 'refused'; issue: CalcIssue };

// ---------------------------------------------------------------------------------------------
// The tape
// ---------------------------------------------------------------------------------------------

export type TapeSource =
  | { kind: 'typed'; text: string }
  /** `title` and `label` are the card's and the field's own text. */
  | { kind: 'card'; cardId: string; title: string; label: string }
  /**
   * `line` is where the word stood when it was sent; `linkId` finds where it stands now
   * (`CalculatorLinkService.lines`). `program` is absent on a note.
   */
  | { kind: 'document'; docId: DocId; title: string; line: number; linkId: string | null; program?: ProgramValue };

/** A value on the tape. */
export interface TapeValueRow {
  type: 'value';
  /** Never used twice in a run of the app, also not after Clear. */
  id: number;
  /** `r1`, `r2`, … for a result; `tapeNameOf(address)` for a value from the program. */
  name: string;
  /** As calculated, not rounded. */
  value: DecimalText;
  /** Display text, or null. */
  unit: string | null;
  source: TapeSource;
  /** The decimals it is written with; absent: the calculator's rounding for the units. */
  decimals?: number;
  /** Set for a card result that stands for a word: it can be written with its address. */
  word?: ModalQuantity;
}

/** A word that was sent and not taken: the row says why. It has no name and no value. */
export interface TapeNoteRow {
  type: 'note';
  id: number;
  written: string;
  issue: CalcIssue;
  source: TapeSource;
}

export type TapeRow = TapeValueRow | TapeNoteRow;

/** A row to add: the tape gives it its id and its name (from `source.program.address`, else the next `r…`). */
export type TapeEntry = Omit<TapeValueRow, 'id' | 'name'> | Omit<TapeNoteRow, 'id'>;

/** The oldest rows go when the tape is longer. */
export const TAPE_LIMIT = 500;
/** The rows the panel shows. */
export const PANEL_TAPE_ROWS = 6;
/** The decimals a value without decimals of its own is written with. */
export const DEFAULT_ROUNDING: Readonly<Record<CalcUnits, number>> = { mm: 3, inch: 4 };

/** `src/lib/app/calculator.ts` → `export const calculator` (Core). The input line and the tape: one for the whole app. */
export interface CalculatorService {
  /** Oldest first. */
  readonly tape: Readable<readonly TapeRow[]>;
  /** The text of the input line, shared by the panel and the page. */
  readonly input: Readable<string>;
  setInput(text: string): void;
  /** Why the last Enter gave no result; cleared by `setInput` and by a result. */
  readonly error: Readable<CalcIssue | null>;
  /** Calculates the input line. A result goes on the tape and empties the line; an error adds nothing and keeps it. */
  enter(): TapeValueRow | null;
  /** Adds rows in order and answers them with their ids and names. */
  add(entries: readonly TapeEntry[]): TapeRow[];
  /** The row Insert and Replace write: the one the user picked, else the last value row; null on an empty tape. */
  readonly current: Readable<TapeValueRow | null>;
  /** Picks a value row; null goes back to the last one. A new value row takes the pick away. */
  select(id: number | null): void;
  /** Empties the tape and starts the names at `r1` again. The input line stays. */
  clear(): void;
  readonly rounding: Readable<Readonly<Record<CalcUnits, number>>>;
  /** A whole number from 0 to 6; anything else is ignored. */
  setRounding(units: CalcUnits, decimals: number): void;
}

// ---------------------------------------------------------------------------------------------
// Cards
// ---------------------------------------------------------------------------------------------

export const CARD_FORMAT_VERSION = 1;
export const CARD_GROUPS = ['cutting', 'power', 'threads', 'geometry', 'turning', 'units'] as const;
export type CardGroup = (typeof CARD_GROUPS)[number];

/** One text for both unit systems, or one for each. */
export type PerUnits<T> = T | { mm: T; inch: T };

/** The limit of the machine a value is held against (`MachineLimitValues`). */
export const CARD_LIMITS = ['spindle-speed', 'spindle-power', 'spindle-torque'] as const;
export type CardLimit = (typeof CARD_LIMITS)[number];

/**
 * The name an output formula may read besides the fields: the machine's efficiency as a fraction
 * (0.85 for 85 %). An output that reads it is shown only when the machine has one.
 */
export const EFFICIENCY_NAME = 'eff';

/** A field of a card: an input, or the result while it carries the mark. */
export interface CardField {
  /** `^[a-z][a-z0-9_]{0,31}$`, no function, no constant and not `eff`: the name the formulas read. */
  id: string;
  label: string;
  /**
   * `number` (the default), `integer`, or `material`: the material picker, whose value is the
   * specific cutting force in N/mm² (always metric). A `material` field is never the result.
   */
  kind?: 'number' | 'integer' | 'material';
  unit?: PerUnits<string>;
  /** The decimals a result is shown and written with. Absent: the calculator's rounding. */
  decimals?: PerUnits<number>;
  /** What the field holds when the card is opened. */
  default?: PerUnits<DecimalText>;
  /** Inclusive bounds of what may be typed. */
  min?: number;
  max?: number;
  help?: string;
  state?: ModalQuantity;
  word?: ModalQuantity;
  limit?: CardLimit;
  /** A power at the tool: labelled so while the machine has no efficiency. */
  atTool?: true;
}

/** A value that is always calculated and never typed: the torque beside the power, the angle of a triangle. */
export interface CardOutput {
  id: string;
  label: string;
  unit?: PerUnits<string>;
  decimals?: PerUnits<number>;
  word?: ModalQuantity;
  limit?: CardLimit;
  atTool?: true;
}

/** Formulas by the id of the field or output they give. */
export type FormulaSet = Record<string, string>;

/**
 * The formulas for mm and for inch, or `any` when they are the same. A card with one of `mm` and
 * `inch` only is shown in the other units with `noFormula`, never converted.
 */
export type CardFormulas = { any: FormulaSet } | { mm?: FormulaSet; inch?: FormulaSet };

/** A card file: one card per file. */
export interface CardDef {
  $version?: number;
  /** `^[a-z0-9][a-z0-9-]{0,63}$` */
  id: string;
  title: string;
  group: CardGroup;
  /** The place in the group; then by title. */
  order?: number;
  /** A sentence under the title. */
  note?: string;
  /** The results are labelled as an estimate. */
  estimate?: true;
  fields: CardField[];
  /** The field that is the result when the card is opened. Absent for a card that only has outputs. */
  result?: string;
  /** One formula per field that can be the result. It reads the other fields. */
  solve?: CardFormulas;
  outputs?: CardOutput[];
  /** One formula per output. It reads the fields (the result **unrounded**) and `eff`, never another output. */
  compute?: CardFormulas;
}

/** What is wrong with a card file: a JSON path and English text, as for a template or a machine. */
export interface CardProblem {
  file: string;
  path: string;
  message: string;
}

export interface CardSet {
  /** By group (`CARD_GROUPS`), then `order`, then title. */
  cards: CardDef[];
  problems: CardProblem[];
}

export interface CardInput {
  units: CalcUnits;
  /** The field with the mark; null for a card without `solve`. */
  result: string | null;
  /** By field id, as typed (a decimal comma is read as the point). The result field's own text is ignored. */
  values: Readonly<Record<string, string>>;
  /** The machine's efficiency as a fraction, or null. */
  efficiency: DecimalText | null;
  /** The decimals of a value whose field names none (`CalculatorService.rounding`). */
  rounding: number;
}

export interface SolvedValue {
  /** Not rounded. This goes on the tape. */
  exact: DecimalText;
  /** Rounded to the field's decimals, or to `CardInput.rounding`, for the form. */
  shown: DecimalText;
}

export interface CardSolution {
  /** The result field and every output that has a value, by id. Nothing is calculated while an input it reads is empty. */
  values: Record<string, SolvedValue>;
  /** By field or output id: what was typed is no number, or the formula has no value. */
  errors: Record<string, CalcIssue>;
  /** The outputs to leave out for these units or for want of an efficiency. */
  hidden: string[];
}

/** A value above the machine's limit. */
export interface LimitFlag {
  /** The field or output. */
  id: string;
  limit: CardLimit;
  /** The limit in the unit of the value. */
  max: DecimalText;
}

/** What the card on the page holds. */
export interface CardSession {
  card: CardDef | null;
  /** The units in use: those of the switch, else of the document, else mm. */
  units: CalcUnits;
  /** `auto`: the units of the document. */
  unitsChoice: 'auto' | CalcUnits;
  result: string | null;
  /** By field id, as typed; a material field holds its cutting force. */
  values: Readonly<Record<string, string>>;
  /** By material field id: the row picked. */
  materials: Readonly<Record<string, string>>;
  solution: CardSolution;
  flags: readonly LimitFlag[];
}

/** `src/lib/app/calculatorCards.ts` → `export const calculatorCards` (Card form). The open card, kept while the page is closed. */
export interface CardSessionService {
  readonly session: Readable<CardSession>;
  /** The built-in cards; the ones that could not be read are in `problems`. */
  readonly cards: CardSet;
  open(cardId: string): void;
  setValue(fieldId: string, text: string): void;
  setMaterial(fieldId: string, row: MaterialRow): void;
  /** Moves the mark. The old result keeps its value and becomes an input. */
  setResult(fieldId: string): void;
  setUnits(choice: 'auto' | CalcUnits): void;
  /**
   * Use State at Cursor: puts the values into the fields that take them, never into the result
   * field. A field that an earlier call filled and this one does not is emptied, so that the card
   * never holds values of two blocks. What the user typed stays, and so does a calculated value once
   * the user has moved the result mark away from it. Without a field to fill nothing changes.
   */
  fill(values: Partial<Record<ModalQuantity, DecimalText>>): StateFill;
  /**
   * Puts the result field or an output on the tape; null when it has no value. With `once`, a
   * current row that is this value already is answered and none is added.
   */
  keep(id: string, once?: boolean): TapeValueRow | null;
}

/** What Use State at Cursor did to the card: field ids. */
export interface StateFill {
  filled: string[];
  /** Filled at another block before, and emptied now; only fields that showed a value in the units of the card. */
  emptied: string[];
  /** The state has a value for them, but the units switch is set against the program and their unit differs. */
  otherUnits: string[];
}

// ---------------------------------------------------------------------------------------------
// The program at the cursor
// ---------------------------------------------------------------------------------------------

/** The limits of the effective machine the cards ask for. A member that is not set is absent: nothing is flagged for it. */
export interface MachineLimitValues {
  /** rev/min, of the main spindle. */
  'spindle-speed'?: DecimalText;
  /** kW. */
  'spindle-power'?: DecimalText;
  /** Nm. */
  'spindle-torque'?: DecimalText;
  /** A fraction: 0.85 for 85 %. */
  efficiency?: DecimalText;
}

/** One value of the state at the cursor. */
export interface StateValue {
  value: DecimalText;
  /** The word as written, and its line. */
  written: string;
  line: number;
}

export interface CalculatorContext {
  /** The active document, or null. */
  docId: DocId | null;
  title: string | null;
  /** False for a profile, a script or the settings file. */
  isProgram: boolean;
  readOnly: boolean;
  /** The units in force at the cursor; null when they are not known or no program is open. */
  units: { value: CalcUnits; assumed: boolean; from?: ParamSource } | null;
  machine: { id: string; name: string } | null;
  limits: MachineLimitValues;
  /** The state after the block at the cursor. `ready` false: still being worked out. */
  state: {
    ready: boolean;
    tool: string | null;
    values: Partial<Record<ModalQuantity, StateValue>>;
    /** The speed or feed in force that cannot be taken, and why. */
    issues: StateIssue[];
  };
}

/** `issues` of the state. */
export interface StateIssue extends CalcIssue {
  of: 'speed' | 'feed';
}

/** The context while no program is open. */
export const EMPTY_CONTEXT: CalculatorContext = {
  docId: null,
  title: null,
  isProgram: false,
  readOnly: false,
  units: null,
  machine: null,
  limits: {},
  state: { ready: false, tool: null, values: {}, issues: [] },
};

/** `src/lib/app/calculatorContext.ts` → `export const calculatorContext` (Program link). */
export interface CalculatorContextService {
  /** Follows the cursor of the active document while someone subscribes; costs nothing otherwise. */
  readonly context: Readable<CalculatorContext>;
  /** Read now. */
  now(): CalculatorContext;
}

export type LinkOutcome = { ok: true } | { ok: false; issue: CalcIssue };

/** `src/lib/app/calculatorLink.ts` → `export const calculatorLink` (Program link). Every method that refuses also says why in the status bar. */
export interface CalculatorLinkService {
  sendSelection(): LinkOutcome;
  /** Writes `row` (default: the calculator's current row) at the cursor. `asWord`: with its address; default false. */
  insert(row?: TapeValueRow, o?: { asWord?: boolean }): LinkOutcome;
  /** Writes it over the selection; a selected word keeps its address. */
  replace(row?: TapeValueRow, o?: { asWord?: boolean }): LinkOutcome;
  calculateSelection(): LinkOutcome;
  useState(): LinkOutcome;
  /** By `linkId`: the line the word stands on now. A link that is gone (the document was closed) is not in the map. */
  readonly lines: Readable<ReadonlyMap<string, number>>;
  /** Goes to the line of a row; false when the link is gone. */
  goTo(row: TapeRow): boolean;
}

// ---------------------------------------------------------------------------------------------
// Materials
// ---------------------------------------------------------------------------------------------

/** Must match `MATERIALS_VERSION` in `src-tauri/src/materials.rs`. */
export const MATERIALS_VERSION = 1;
export const MATERIAL_GROUPS = ['P', 'M', 'K', 'N', 'S', 'H'] as const;
export type MaterialGroup = (typeof MATERIAL_GROUPS)[number];

export interface MaterialRow {
  /** `^[a-z0-9][a-z0-9-]{0,63}$`, stable: the picker remembers it. */
  id: string;
  /** 1–64 characters, unique ignoring case. */
  name: string;
  /** The ISO group letter. */
  group?: MaterialGroup;
  /** The specific cutting force in N/mm², above 0. */
  kc: number;
  /** At most 500 characters. */
  note?: string;
  /** A starter row nobody has checked yet: shown as *verify*. A change or Confirm takes it away. */
  verify?: true;
}

/** `path` is a JSON path in `materials.json`; `id` null when the row has none that can be read. */
export interface MaterialProblem {
  id: string | null;
  path: string;
  message: string;
}

export interface MaterialsState {
  loaded: boolean;
  /** The usable rows, by name. The starter list while there is no file. */
  rows: readonly MaterialRow[];
  /** A broken row costs the row: it stays in the file and is listed here. */
  problems: readonly MaterialProblem[];
  /** Set while the file cannot be written: it could not be read, or is from a newer gEdit. English detail. */
  blocked: string | null;
}

/** `src/lib/stores/materials.ts` → `export const materials` (Materials). */
export interface MaterialsService {
  readonly state: Readable<MaterialsState>;
  /** Reads the file on the first call only; the picker and the page call it on mount. Never throws. */
  load(): Promise<void>;
  /** Reads it again (after an import, or a save of the file as a document). */
  reload(): Promise<void>;
  get(id: string): MaterialRow | undefined;
  /** The writes reject while `blocked`; the first one writes the starter list to the file with the change. */
  add(row: Omit<MaterialRow, 'id'>): Promise<string>;
  update(id: string, patch: Partial<Omit<MaterialRow, 'id'>>): Promise<void>;
  duplicate(id: string): Promise<string>;
  remove(id: string): Promise<void>;
  /** Takes the *verify* mark away. */
  confirm(id: string): Promise<void>;
  /** The material picked last, kept over a restart; null when it is gone. */
  readonly last: Readable<MaterialRow | null>;
  pick(id: string): void;
}
