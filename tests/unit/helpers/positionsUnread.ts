// The code databases of the dialects whose positions gEdit does not read (`syntax.positionsUnread`,
// D7.4). Their files carry no mark for turning, mirroring, shifting or writing out a position (arc
// direction, compensation side, position roles, expansion schemas), because every command that needs
// one refuses the whole program first. A listing test may leave these files out only by this
// function, and says which ones it expects: when a profile drops the switch, its database is no
// longer here, the pinned list fails and the tests ask for the marks.

import { BUILTIN_PROFILE_JSON } from '$lib/data/profiles';

/** The databases that are read by profiles with the switch only. */
export function databasesWithoutPositions(): string[] {
  const read = new Map<string, boolean>();
  for (const raw of BUILTIN_PROFILE_JSON) {
    const { codes, syntax } = raw as { codes: string; syntax?: { positionsUnread?: boolean } };
    read.set(codes, (read.get(codes) ?? true) && syntax?.positionsUnread === true);
  }
  return [...read].filter(([, unread]) => unread).map(([codes]) => codes);
}
