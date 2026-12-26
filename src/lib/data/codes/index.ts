// The built-in code databases (plan §7.4, AD-17, `docs/planning/code-assistant.md`).
// Owner: WP3.3, and WP6.2 for the Fanuc content.
//
// The JSON is imported statically, the same way the profiles are: the CSP has no `'self'`
// in `connect-src`, so a bundled file cannot be fetched at runtime (F6). One file per
// dialect, keyed by the id a profile names in its `codes` field.
//
// The JSON is deliberately typed `unknown`: a database becomes a `CodeDb` only after
// `loadCodeDb` has seen it, so a built-in goes through exactly the same gate as a user
// database from `<config>/codes/` will in P2.
//
// M6: a file may name a parent with `extends` (AD-17), so the whole map goes to
// `resolveCodeDbs` — a child cannot be merged without its parent in hand. The variant
// databases (`fanuc-lathe-b`) are listed here like any other: a machine chooses one
// through its profile's `machineParams.variants`, not by loading a file of its own.
//
// Wave Y (T156, P4h §6.10 rule 15): `sinumerik-mill` is `sinumerik` with the milling
// Program start in place of the turning one; the milling profile names it in `codes`.
//
// D7.1: `okuma-mill` stands on its own and does not extend `okuma`: on the machining centre the
// same numbers mean other things (G54 to G59 are tool lengths, G81 to G89 are drilling cycles).
//
// D7.4: `heidenhain-iso` stands on its own too. It has no templates and no marks for moving or
// resolving positions, because gEdit does not read the positions of that format yet.
//
// D7.7: `fagor-8065` stands on its own for the same reason: `Z` of a Fagor cycle is a height above the
// part, `G72` a scale factor and `S` often no speed.

import brother from './brother.json';
import fagor8065 from './fagor-8065.json';
import fanuc from './fanuc.json';
import fanucLathe from './fanuc-lathe.json';
import fanucLatheB from './fanuc-lathe-b.json';
import haas from './haas.json';
import heidenhain from './heidenhain.json';
import heidenhainIso from './heidenhain-iso.json';
import mazak from './mazak.json';
import mazakT from './mazak-t.json';
import okuma from './okuma.json';
import okumaMill from './okuma-mill.json';
import sinumerik from './sinumerik.json';
import sinumerikMill from './sinumerik-mill.json';

/** Dialect id → the database as it is stored on disk. Resolve and load before use. */
export const BUILTIN_CODE_DB_JSON: Readonly<Record<string, unknown>> = {
  fanuc,
  haas,
  mazak,
  brother,
  'fagor-8065': fagor8065,
  'fanuc-lathe': fanucLathe,
  'fanuc-lathe-b': fanucLatheB,
  'mazak-t': mazakT,
  heidenhain,
  'heidenhain-iso': heidenhainIso,
  okuma,
  'okuma-mill': okumaMill,
  sinumerik,
  'sinumerik-mill': sinumerikMill,
};
