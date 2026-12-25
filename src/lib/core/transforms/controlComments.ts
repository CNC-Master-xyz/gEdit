// The comments the control reads (`profile.compare.keepComments`): an alarm or message text,
// an engraving text, a folder header. One rule for the two features that would otherwise take
// them for ordinary comments: Remove Comments leaves them, and Compare does not ignore them.
// Which lines these are is the profile's data.

import type { CompiledProfile } from '$lib/core/profiles/types';

/**
 * The profile's patterns, compiled with its flags. A line that matches one holds a comment the
 * control reads. A pattern that does not compile is left out: the validator refuses such a
 * profile, so only a hand-built one can carry it.
 */
export function keepCommentPatterns(cp: CompiledProfile): RegExp[] {
  const patterns: unknown = cp.profile.compare?.keepComments;
  if (!Array.isArray(patterns)) return [];
  const out: RegExp[] = [];
  for (const pattern of patterns) {
    if (typeof pattern !== 'string') continue;
    try {
      out.push(new RegExp(pattern, cp.flags));
    } catch {
      // See above.
    }
  }
  return out;
}
