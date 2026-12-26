// D7.4: a dialect whose positions gEdit does not read yet (`syntax.positionsUnread`).
//
// The commands that compute or change positions refuse such a program as a whole. The crate is
// the one that decides it (`Command::positions` in `commands.rs`, `positions_refusal` in
// `run.rs`), for every way into a command; the list here lets the app say it before it opens
// the command's form. `tests/fixtures/heidenhain-iso/position-commands.json` holds the two
// lists to each other. The backplot asks the crate and shows its answer.
//
// The views that explain a word by the state above it (hover, inspector) say nothing about
// where an axis word goes: see `axisParts` in `hoverText.ts`, `readWord` rule 4 in
// `wordValue.ts` and the state rows in `inspect.ts`.

import type { Msg } from '$lib/app/types';
import type { Profile } from './types';

/** The built-in commands that need the positions, by the crate's name (`bundled:<name>.py`). */
export const POSITION_COMMANDS: readonly string[] = [
  'address_arithmetic',
  'expand_cycles',
  'extents',
  'mirror',
  'rotate',
  'scale_feed',
  'time_estimate',
  'translate',
];

/** Whether the script `id` is a built-in command that needs the positions. */
export function needsPositions(id: string): boolean {
  const name = /^bundled:(\w+)\.py$/.exec(id)?.[1];
  return name !== undefined && POSITION_COMMANDS.includes(name);
}

export function positionsUnread(profile: Profile): boolean {
  return profile.syntax?.positionsUnread === true;
}

/** Why the script `id`, shown as `script`, does not run under `profile`, or null when it may. */
export function positionsRefusal(profile: Profile, id: string, script: string): Msg | null {
  if (!positionsUnread(profile) || !needsPositions(id)) return null;
  return { key: 'scripts.positionsUnread', params: { script, profile: profile.name } };
}
