// 5d-54: the parts of an open Sinumerik program in the ISO dialect (`core/profiles/isoSwitch.ts`), for
// what runs on every pause of the mouse and every keystroke: the hover, the completion and the
// program map. The parts of a model are found once for each version of its text, whoever asks. A
// profile whose control has no such code costs one look at its code database and reads no line.

import type { CodeDb } from '$lib/core/codes/types';
import { isoPartAtLine, isoParts, switches, type IsoPart } from '$lib/core/profiles/isoSwitch';
import type { CompiledProfile } from '$lib/core/profiles/types';

/** What this file needs of a Monaco model. */
export interface IsoModel {
  getVersionId(): number;
  getLinesContent(): string[];
}

interface Found {
  version: number;
  cp: CompiledProfile;
  codes: CodeDb;
  parts: readonly IsoPart[];
}

const NONE: readonly IsoPart[] = [];
const found = new WeakMap<IsoModel, Found>();

/** The ISO parts of a model, in order. */
export function isoPartsOfModel(model: IsoModel, cp: CompiledProfile, codes: CodeDb): readonly IsoPart[] {
  if (!switches(codes)) return NONE;
  const version = model.getVersionId();
  const last = found.get(model);
  if (last !== undefined && last.version === version && last.cp === cp && last.codes === codes) return last.parts;
  const { parts } = isoParts(model.getLinesContent(), cp, codes);
  found.set(model, { version, cp, codes, parts });
  return parts;
}

/** The ISO part that line `line` of a model is written in, or null. */
export function isoPartOfLine(model: IsoModel, line: number, cp: CompiledProfile, codes: CodeDb): IsoPart | null {
  return isoPartAtLine(isoPartsOfModel(model, cp, codes), line);
}
