// The tool a tool change selects for the change after it, where the control writes it in the
// change block itself (`toolCall.next`: Brother `G100 T1 L2` loads T1 and makes T2 the next).
// The program map and the modal state read it here; the built-in commands have the same rule in
// the Rust crate (`modal.rs`, `next_tool` and `names_no_tool`).

import type { CompiledProfile } from '$lib/core/profiles/types';

export interface NextTool {
  /** The tool as it identifies a station; empty for a variable (`L#5`): that tool is not known. */
  station: string;
  /** The word as written, which is what the user is shown for a tool that is not known. */
  written: string;
}

/** The next tool of a tool change line (its masked text), or null. Only asked for a tool change. */
export function nextTool(masked: string, cp: CompiledProfile): NextTool | null {
  const found = cp.re.toolNext?.exec(masked) ?? null;
  const station = found?.groups?.tool?.trim() ?? '';
  if (found === null || station === '') return null;
  const read = /^\d+$/.test(station) || station.startsWith('"');
  return { station: read ? station : '', written: found[0].trim() };
}

/** A station of zeros only (`L0`): the change after it unloads the spindle. */
export function namesNoTool(station: string): boolean {
  return /^0+$/.test(station);
}
