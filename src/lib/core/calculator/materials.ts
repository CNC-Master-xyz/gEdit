// The rules of the materials table, `<config>/materials.json` (docs/planning/calculator.md, "The
// materials table"). Pure: the file is read and written by Rust (`src-tauri/src/materials.rs`),
// and `stores/materials.ts` holds it for the page and the picker. Owner: Materials.
//
// Two rules run through it:
//
//  1. **A broken row costs the row, not the table.** It is listed with its problem, is not offered
//     anywhere, and stays in the file exactly as it is.
//  2. **A change edits the file as it was read,** so members a later version adds, broken rows and
//     the order of the rows survive every write.
//
// The file: `{ "$version": 1, "source": "…", "materials": [ { "id", "name", "group"?, "kc",
// "note"?, "verify"? } ] }`. The limits below are the same in `materials.rs`, which an import of a
// configuration uses to tell a usable row from a broken one (a test holds them together).

import type { Msg } from '$lib/app/types';
import { parseDecimal } from './decimal';
import {
  MATERIALS_VERSION,
  MATERIAL_GROUPS,
  type MaterialGroup,
  type MaterialProblem,
  type MaterialRow,
} from './types';

export const MAX_MATERIAL_ID = 64;
/** In characters, not UTF-16 units. */
export const MAX_MATERIAL_NAME = 64;
export const MAX_MATERIAL_NOTE = 500;
/**
 * N/mm². Far beyond any metal on both sides: a value outside is a typing mistake. The lower limit
 * catches a thousands separator: `2,500` and `2.500` are 2.5.
 */
export const MIN_KC = 50;
export const MAX_KC = 100_000;
/** More rows than this are listed as broken and kept, so the file stays below its size limit. */
export const MAX_MATERIALS = 1000;

const ID_PATTERN = /^[a-z0-9][a-z0-9-]{0,63}$/;

// ---------------------------------------------------------------------------
// The starter list
// ---------------------------------------------------------------------------

type StarterRow = Required<Pick<MaterialRow, 'id' | 'name' | 'group' | 'kc' | 'note'>> & { verify: true };

const starter = (id: string, name: string, group: MaterialGroup, kc: number, note: string): StarterRow => ({
  id,
  name,
  group,
  kc,
  note,
  verify: true,
});

/**
 * The rows the user starts with, while there is no materials file. Every one is marked *verify*.
 * `source` says where all the values come from; it is written into the file with the rows and shown
 * on the page. The values are for roughing, do not include tool wear, and are to be verified.
 */
export const STARTER_LIST: { readonly source: string; readonly rows: readonly Readonly<StarterRow>[] } = {
  source:
    'Typical values for a chip thickness of 0.2 mm, calculated from the base value and the exponent ' +
    'given per material in Tabellenbuch Zerspantechnik, Verlag Europa-Lehrmittel, 1st edition 2015. ' +
    'For roughing, without tool wear. Verify them before you rely on them.',
  rows: [
    starter('unalloyed-steel', 'Unalloyed steel', 'P', 2500, 'Depends on the carbon content and the strength.'),
    starter('alloy-steel', 'Alloy steel', 'P', 3200, 'Depends on the alloy and the heat treatment.'),
    starter('stainless-steel-austenitic', 'Stainless steel, austenitic', 'M', 3100, 'Depends on the grade. It work-hardens.'),
    starter('grey-cast-iron', 'Grey cast iron', 'K', 1800, 'Depends on the hardness.'),
    starter('aluminium-wrought-alloy', 'Aluminium, wrought alloy', 'N', 800, 'Depends on the alloy and the temper.'),
    starter('aluminium-cast-alloy', 'Aluminium, cast alloy', 'N', 700, 'Depends on the silicon content.'),
    starter('free-cutting-brass', 'Free-cutting brass', 'N', 1000, 'Depends on the lead content: brass with little lead needs more force.'),
    starter('titanium-alloy', 'Titanium alloy', 'S', 1900, 'Depends on the alloy and its condition.'),
    starter('nickel-alloy', 'Nickel alloy', 'S', 4000, 'Differs widely with the alloy and its heat treatment.'),
    starter('hardened-steel', 'Hardened steel', 'H', 4100, 'Depends on the hardness.'),
  ],
};

/** The file a first change writes: the starter list, as rows of the user's own. */
export function starterFile(): Record<string, unknown> {
  return {
    $version: MATERIALS_VERSION,
    source: STARTER_LIST.source,
    materials: STARTER_LIST.rows.map((row) => ({ ...row })),
  };
}

// ---------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------

export interface ParsedMaterials {
  /** The usable rows, by name. */
  rows: MaterialRow[];
  problems: MaterialProblem[];
  /** By id of a usable row: its place in the file's list. */
  positions: ReadonlyMap<string, number>;
  /** The file as a whole cannot be used (English); then there are no rows. */
  error: string | null;
  /** Written by a newer gEdit: the rows are used, the file is never written. */
  newer: boolean;
  /** The file's `source` line, or null. */
  source: string | null;
}

/** What is wrong with a row: the member and a message. */
interface Fault {
  member: string;
  msg: Msg;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

const nameKey = (name: string): string => name.trim().toLowerCase();

const length = (text: string): number => [...text].length;

function isGroup(value: unknown): value is MaterialGroup {
  return (MATERIAL_GROUPS as readonly unknown[]).includes(value);
}

function faultOf(row: Record<string, unknown>): Fault | null {
  const fault = (member: string, key: string, params?: Msg['params']): Fault => ({
    member,
    msg: params === undefined ? { key } : { key, params },
  });
  if (typeof row.id !== 'string' || !ID_PATTERN.test(row.id)) return fault('id', 'materials.problem.id');
  if (typeof row.name !== 'string' || row.name.trim() === '') return fault('name', 'materials.problem.nameEmpty');
  if (length(row.name.trim()) > MAX_MATERIAL_NAME) {
    return fault('name', 'materials.problem.nameLong', { max: MAX_MATERIAL_NAME });
  }
  if (row.group !== undefined && !isGroup(row.group)) return fault('group', 'materials.problem.group');
  if (typeof row.kc !== 'number' || !Number.isFinite(row.kc) || row.kc < MIN_KC || row.kc > MAX_KC) {
    return fault('kc', 'materials.problem.kc', { min: MIN_KC, max: MAX_KC });
  }
  if (row.note !== undefined && (typeof row.note !== 'string' || length(row.note) > MAX_MATERIAL_NOTE)) {
    return fault('note', 'materials.problem.note', { max: MAX_MATERIAL_NOTE });
  }
  if (row.verify !== undefined && typeof row.verify !== 'boolean') return fault('verify', 'materials.problem.verify');
  return null;
}

/** A sound row of the file as the app holds it: without members it does not know. */
function rowOf(raw: Record<string, unknown>): MaterialRow {
  const row: MaterialRow = { id: raw.id as string, name: (raw.name as string).trim(), kc: raw.kc as number };
  if (isGroup(raw.group)) row.group = raw.group;
  const note = typeof raw.note === 'string' ? raw.note.trim() : '';
  if (note !== '') row.note = note;
  if (raw.verify === true) row.verify = true;
  return row;
}

export function sortMaterials(rows: readonly MaterialRow[]): MaterialRow[] {
  return [...rows].sort(
    (a, b) => a.name.localeCompare(b.name, 'en', { sensitivity: 'base', numeric: true }) || a.id.localeCompare(b.id),
  );
}

/** Tolerant reading. `translate` words the problems; never throws. */
export function parseMaterialsFile(raw: unknown, translate: (key: string, params?: Msg['params']) => string): ParsedMaterials {
  const positions = new Map<string, number>();
  const parsed: ParsedMaterials = { rows: [], problems: [], positions, error: null, newer: false, source: null };
  if (!isRecord(raw)) return { ...parsed, error: translate('materials.problem.file') };
  parsed.newer = typeof raw.$version === 'number' && raw.$version > MATERIALS_VERSION;
  if (typeof raw.source === 'string' && raw.source !== '') parsed.source = raw.source;
  const list = raw.materials ?? [];
  if (!Array.isArray(list)) return { ...parsed, error: translate('materials.problem.list') };

  const names = new Set<string>();
  list.forEach((entry, index) => {
    const id = isRecord(entry) && typeof entry.id === 'string' ? entry.id : null;
    const problem = (member: string, msg: Msg): void => {
      parsed.problems.push({
        id,
        path: member === '' ? `materials[${index}]` : `materials[${index}].${member}`,
        message: translate(msg.key, msg.params),
      });
    };
    if (!isRecord(entry)) return problem('', { key: 'materials.problem.row' });
    const fault = faultOf(entry);
    if (fault !== null) return problem(fault.member, fault.msg);
    const row = rowOf(entry);
    if (positions.has(row.id)) return problem('id', { key: 'materials.problem.idTwice' });
    if (names.has(nameKey(row.name))) return problem('name', { key: 'materials.problem.nameTwice', params: { name: row.name } });
    if (parsed.rows.length >= MAX_MATERIALS) return problem('', { key: 'materials.problem.tooMany', params: { max: MAX_MATERIALS } });
    positions.set(row.id, index);
    names.add(nameKey(row.name));
    parsed.rows.push(row);
  });
  parsed.rows = sortMaterials(parsed.rows);
  return parsed;
}

// ---------------------------------------------------------------------------
// Changing (on the file as it was read)
// ---------------------------------------------------------------------------

const rawList = (file: Record<string, unknown>): unknown[] => (Array.isArray(file.materials) ? [...file.materials] : []);

/** The members of a row as the file holds them, in the order of the format. */
function membersOf(row: MaterialRow): Record<string, unknown> {
  return {
    id: row.id,
    name: row.name,
    ...(row.group === undefined ? {} : { group: row.group }),
    kc: row.kc,
    ...(row.note === undefined ? {} : { note: row.note }),
    ...(row.verify === true ? { verify: true } : {}),
  };
}

export function withRowAdded(file: Record<string, unknown>, row: MaterialRow): Record<string, unknown> {
  return { ...file, materials: [...rawList(file), membersOf(row)] };
}

/** The row at `index` with the members of `row`; members gEdit does not know stay. */
export function withRowChanged(file: Record<string, unknown>, index: number, row: MaterialRow): Record<string, unknown> {
  const list = rawList(file);
  const old = isRecord(list[index]) ? (list[index] as Record<string, unknown>) : {};
  const { group: _group, note: _note, verify: _verify, ...rest } = old;
  list[index] = { ...rest, ...membersOf(row) };
  return { ...file, materials: list };
}

export function withRowRemoved(file: Record<string, unknown>, index: number): Record<string, unknown> {
  return { ...file, materials: rawList(file).filter((_entry, i) => i !== index) };
}

/** Every id the file's rows carry, broken ones included. */
export function idsInFile(file: Record<string, unknown>): Set<string> {
  return new Set(rawList(file).flatMap((entry) => (isRecord(entry) && typeof entry.id === 'string' ? [entry.id] : [])));
}

/** `Alu 6061` → `alu-6061`, then `alu-6061-2`, …: the first one no row has. */
export function freeMaterialId(name: string, taken: ReadonlySet<string>): string {
  const slug =
    name
      .toLowerCase()
      .normalize('NFKD')
      .replace(/[\u0300-\u036f]/g, '')
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '')
      .slice(0, MAX_MATERIAL_ID)
      .replace(/-+$/, '') || 'material';
  if (!taken.has(slug)) return slug;
  for (let n = 2; ; n += 1) {
    const suffix = `-${n}`;
    const candidate = `${slug.slice(0, MAX_MATERIAL_ID - suffix.length)}${suffix}`;
    if (!taken.has(candidate)) return candidate;
  }
}

/** The name of a copy: `Alloy steel (2)`, `(3)`, …, within the name's length. */
export function copyName(name: string, rows: readonly MaterialRow[]): string {
  const taken = new Set(rows.map((row) => nameKey(row.name)));
  for (let n = 2; ; n += 1) {
    const suffix = ` (${n})`;
    const candidate = `${[...name].slice(0, MAX_MATERIAL_NAME - suffix.length).join('').trimEnd()}${suffix}`;
    if (!taken.has(nameKey(candidate))) return candidate;
  }
}

/** A row as it is written: texts trimmed, an empty group or note left out. */
export function cleanRow(row: MaterialRow): MaterialRow {
  const clean: MaterialRow = { id: row.id, name: row.name.trim(), kc: row.kc };
  if (row.group !== undefined) clean.group = row.group;
  const note = row.note?.trim();
  if (note !== undefined && note !== '') clean.note = note;
  if (row.verify === true) clean.verify = true;
  return clean;
}

/** Whether two rows say the same: name, group, value and note (not the *verify* mark). */
export function sameMaterial(a: MaterialRow, b: MaterialRow): boolean {
  return a.name === b.name && a.group === b.group && a.kc === b.kc && (a.note ?? '') === (b.note ?? '');
}

// ---------------------------------------------------------------------------
// The form of the page
// ---------------------------------------------------------------------------

/** A row while it is typed: every member as text. */
export interface MaterialDraft {
  name: string;
  group: MaterialGroup | '';
  kc: string;
  note: string;
}

export type MaterialDraftField = keyof MaterialDraft;

export const EMPTY_DRAFT: Readonly<MaterialDraft> = { name: '', group: '', kc: '', note: '' };

export function draftOfRow(row: MaterialRow): MaterialDraft {
  return { name: row.name, group: row.group ?? '', kc: String(row.kc), note: row.note ?? '' };
}

/** What was typed as a cutting force (a decimal comma is taken), or null. */
export function parseKc(typed: string): number | null {
  const text = parseDecimal(typed);
  if (text === null) return null;
  const value = Number(text);
  return value >= MIN_KC && value <= MAX_KC ? value : null;
}

/**
 * What stops a row from being saved, by field. `others` are the rows it must differ from in name:
 * every usable row but the one that is edited.
 */
export function draftErrors(draft: MaterialDraft, others: readonly MaterialRow[]): Partial<Record<MaterialDraftField, Msg>> {
  const errors: Partial<Record<MaterialDraftField, Msg>> = {};
  const name = draft.name.trim();
  if (name === '') errors.name = { key: 'materials.problem.nameEmpty' };
  else if (length(name) > MAX_MATERIAL_NAME) errors.name = { key: 'materials.problem.nameLong', params: { max: MAX_MATERIAL_NAME } };
  else if (others.some((row) => nameKey(row.name) === nameKey(name))) {
    errors.name = { key: 'materials.problem.nameTwice', params: { name } };
  }
  if (parseKc(draft.kc) === null) errors.kc = { key: 'materials.problem.kc', params: { min: MIN_KC, max: MAX_KC } };
  if (length(draft.note.trim()) > MAX_MATERIAL_NOTE) errors.note = { key: 'materials.problem.note', params: { max: MAX_MATERIAL_NOTE } };
  return errors;
}

/** The row a draft without errors describes. */
export function rowFromDraft(draft: MaterialDraft): Omit<MaterialRow, 'id'> {
  const note = draft.note.trim();
  return {
    name: draft.name.trim(),
    kc: parseKc(draft.kc) ?? 0,
    ...(draft.group === '' ? {} : { group: draft.group }),
    ...(note === '' ? {} : { note }),
  };
}

// ---------------------------------------------------------------------------
// Filtering (the picker)
// ---------------------------------------------------------------------------

const folded = (text: string): string =>
  text
    .toLowerCase()
    .normalize('NFKD')
    .replace(/[\u0300-\u036f]/g, '');

/**
 * The rows that match what was typed: every word has to be part of the name, or be the group
 * letter. A single letter has to be the group letter or start a word of the name, so that `K`
 * lists the cast irons and not every name with a k in it. Capitals and accents do not matter.
 */
export function filterMaterials(rows: readonly MaterialRow[], query: string): MaterialRow[] {
  const words = folded(query).split(/\s+/).filter((word) => word !== '');
  return rows.filter((row) => {
    const name = folded(row.name);
    const group = row.group === undefined ? '' : row.group.toLowerCase();
    const parts = name.split(/[^\p{L}\p{N}]+/u);
    return words.every(
      (word) => word === group || (word.length === 1 ? parts.some((part) => part.startsWith(word)) : name.includes(word)),
    );
  });
}
