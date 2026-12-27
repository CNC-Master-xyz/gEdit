// D7.7: a dialect where `S` is not always a spindle speed, and gEdit does not tell the two apart
// yet (`syntax.speedsUnread`; Fagor writes angles, scale factors and spindle names with it).
//
// The command that changes speeds refuses such a program as a whole, as the ones that need the
// positions do (`positionsUnread.ts`). The crate decides it (`Command::speeds` in `commands.rs`,
// `speeds_refusal` in `run.rs`); the list is the one `isoSwitch.ts` keeps, and here the app says it
// before it opens the command's form.

import type { Msg } from '$lib/app/types';
import { needsSpeeds } from './isoSwitch';
import type { Profile } from './types';

/** Why the script `id`, shown as `script`, does not run under `profile`, or null when it may. */
export function speedsRefusal(profile: Profile, id: string, script: string): Msg | null {
  if (profile.syntax?.speedsUnread !== true || !needsSpeeds(id)) return null;
  return { key: 'scripts.speedsUnread', params: { script, profile: profile.name } };
}
