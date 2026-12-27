// The built-in dialect profiles (plan AD-11, AD-16). Built by WP3.1, and WP6.2
// for the content of the files themselves.
//
// The JSON is imported statically, so the profiles are part of the bundle and the app
// starts with them in hand (no fetch, no fs permission). It is deliberately typed
// `unknown`: a profile becomes a `Profile` only after `validateProfile` has seen it, so
// that a built-in and a user profile go through exactly the same gate (WP3.1).
//
// The order is the registry order, which is also the detection tie-break and the order of
// the save-dialog filters. A child is listed next to its parent for readability only —
// `resolveProfiles` resolves parents before children whatever the order (AD-16).
//
// M6: `BUILTIN_PROFILE_JSON` holds the **resolved** built-ins, so every test that iterates
// it sees the lathe profile the way the app uses it, with `fanuc-gcode` merged in.
// `BUILTIN_PROFILE_SOURCES` is the same list unresolved, which is what the registry takes
// (it resolves user profiles alongside them from M12).

import { resolveProfiles } from '$lib/core/profiles/resolve';
import type { ProfileSource } from '$lib/core/profiles/types';
import brother from './brother.json';
import fagor8065 from './fagor-8065.json';
import fanucGcode from './fanuc-gcode.json';
import fanucLathe from './fanuc-lathe.json';
import haas from './haas.json';
import heidenhainIso from './heidenhain-iso.json';
import heidenhainKlartext from './heidenhain-klartext.json';
import mazak from './mazak.json';
import mazakT from './mazak-t.json';
import okumaOsp from './okuma-osp.json';
import okumaOspMill from './okuma-osp-mill.json';
import sinumerik from './sinumerik.json';
import sinumerikMill from './sinumerik-mill.json';

/** The shipped profiles as they are written, parents unmerged. Resolve before use. */
export const BUILTIN_PROFILE_SOURCES: readonly ProfileSource[] = [
  { raw: fanucGcode, origin: 'builtin' },
  // D7.2: two milling children of the Fanuc mill profile, each picked only on a marker that its
  // control writes and Fanuc does not.
  { raw: haas, origin: 'builtin' },
  { raw: mazak, origin: 'builtin' },
  // D7.3: the Brother milling child of the Fanuc mill profile, picked on a marker of its own too.
  { raw: brother, origin: 'builtin' },
  { raw: fanucLathe, origin: 'builtin' },
  // D7.7: the turning child of the Fanuc lathe profile for a Mazak control set to G-code series T.
  // The milling profile above is series M, where the same numbers mean other things.
  { raw: mazakT, origin: 'builtin' },
  { raw: heidenhainKlartext, origin: 'builtin' },
  // D7.4: the G-code language of the same controls. It stands alone: neither Fanuc's profile nor
  // the Klartext one is its parent.
  { raw: heidenhainIso, origin: 'builtin' },
  { raw: okumaOsp, origin: 'builtin' },
  // D7.1: the machining-centre child of the lathe profile, with a code database of its own
  // (`okuma-mill`): the same numbers mean other things on the two controls.
  { raw: okumaOspMill, origin: 'builtin' },
  { raw: sinumerik, origin: 'builtin' },
  // M9 (P9 skeleton, WP9.1 fills it in): the milling child of the turning profile. Its code
  // database is the shared `sinumerik` one (plan §6 M9 P9 item 2).
  { raw: sinumerikMill, origin: 'builtin' },
  // D7.7: the Fagor text language, milling. It stands alone, picked only on a word that no other
  // dialect writes (`$GOTO`, `#MSG`, `V.A.…`, `M3.S1`).
  { raw: fagor8065, origin: 'builtin' },
];

/**
 * The shipped profiles, resolved, in registry order. Validate before use.
 *
 * A built-in that cannot be resolved is a build error, not a user's problem: it fails
 * `compile.test.ts`, which is why nothing is reported here.
 */
export const BUILTIN_PROFILE_JSON: readonly unknown[] = resolveProfiles(BUILTIN_PROFILE_SOURCES).resolved.map(
  (entry) => entry.profile,
);

/**
 * The profile that a new document and an undetectable file fall back to when the
 * `files.defaultProfile` setting is missing or names a profile that does not exist.
 */
export const FALLBACK_PROFILE_ID = 'fanuc-gcode';
