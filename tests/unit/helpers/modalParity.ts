// The plumbing of the TS/Rust modal parity (Phase 3 plan §6.9, exit criterion X15): the
// TypeScript side of the check that `tests/unit/modalStates.slow.test.ts` runs against the
// crate's modal states in `tests/fixtures/modal-states`, and of the modal goldens
// (`src/lib/core/nc/modal.golden.test.ts`).
//
// TypeScript walks the program of every `tests/fixtures/modal/**` golden with the effective
// profile `tests/fixtures/resolved/effective/index.json` names for it, and gives the state
// after **every** line in the goldens' notation (`tests/fixtures/modal/README.md`): `G95`,
// `=G95`, `=G95@machine`, the tool's station, a feed as its `WordSeen` (`walkTs`,
// `goldenView`). For long programs a digest of each line's rendered state stands for it
// (`digestOf`, the twin of the crate's `render` in `tests/modal_states.rs`).

import { createHash } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { loadCodeDb } from '$lib/core/codes/load';
import { ModalInterpreter } from '$lib/core/nc/modal';
import { maskComments } from '$lib/core/nc/mask';
import { tokenizeLine } from '$lib/core/nc/tokenizer';
import { compileProfile } from '$lib/core/profiles/compile';
import type { ModalState, ModalValue, LineState } from '$lib/core/nc/types';
import type { Profile } from '$lib/core/profiles/types';

export const ROOT = fileURLToPath(new URL('../../../', import.meta.url));
export const FIXTURES = join(ROOT, 'tests', 'fixtures');
export const RESOLVED = join(FIXTURES, 'resolved');

/** The state after one line, as a golden writes it. */
export type GoldenView = Record<string, unknown>;

/** Every modal golden, as `modal/<profileId>/<case>.json`, sorted (one folder deep). */
export function goldenNames(): string[] {
  const dir = join(FIXTURES, 'modal');
  return readdirSync(dir, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .flatMap((entry) =>
      readdirSync(join(dir, entry.name))
        .filter((file) => file.endsWith('.json'))
        .map((file) => `modal/${entry.name}/${file}`),
    )
    .sort();
}

/** The program of a golden, split into lines (`\r\n` and `\r` read as `\n`). */
export function goldenLines(name: string): string[] {
  const golden = JSON.parse(readFileSync(join(FIXTURES, name), 'utf8')) as { input: string };
  const program = join(FIXTURES, name, '..', golden.input);
  return readFileSync(program, 'utf8').replace(/\r\n/g, '\n').replace(/\r/g, '\n').split('\n');
}

/** One value in the goldens' notation: `G95`, `=G95`, `=G95@machine`. */
function marked(value: string | null | undefined, record: { assumed: boolean; from?: string } | null): string | null {
  if (value === null || value === undefined || record === null) return null;
  if (!record.assumed) return value;
  const from = record.from;
  return from !== undefined && from !== '' && from !== 'profile' ? `=${value}@${from}` : `=${value}`;
}

/** The whole state in the goldens' notation (the twin of `render` in the crate's `tests/modal_states.rs`). */
export function goldenView(state: ModalState): GoldenView {
  const groups: Record<string, string | null> = {};
  for (const [name, value] of Object.entries(state.groups) as [string, ModalValue][]) groups[name] = marked(value.code, value);
  return {
    groups,
    feedUnit: state.feedUnit,
    speedUnit: state.speedUnit,
    distance: state.distance,
    plane: state.plane,
    units: marked(state.units.value, state.units),
    diameter: state.diameter !== null ? marked(state.diameter.mode, state.diameter) : null,
    tool: state.tool !== null ? state.tool.station : null,
    activeCycle: state.activeCycle?.code ?? null,
    definedCycle: state.definedCycle?.code ?? null,
    modalCall: state.modalCall?.code ?? null,
    frame: state.frame?.code ?? null,
    tcp: state.tcp?.code ?? null,
    pitchFeedAmbiguous: state.pitchFeedAmbiguous,
    block: { ...state.block },
    feed: state.feed === null ? null : { ...state.feed },
    speed: state.speed === null ? null : { ...state.speed },
    speedLimit: state.speedLimit === null ? null : { ...state.speedLimit },
    // Only on a line of a data entry (Fanuc `G10 L52` … `G11`).
    ...(state.dataEntry !== undefined ? { dataEntry: state.dataEntry } : {}),
    // Only on a database with a code that makes the spindle word a position (Okuma `G297`).
    // Only where a code switched the units of the positions alone (Sinumerik `G70`).
    ...(state.feedUnits !== undefined ? { feedUnits: marked(state.feedUnits.value, state.feedUnits) } : {}),
    ...(state.spindleAngle !== undefined ? { spindleAngle: state.spindleAngle && { ...state.spindleAngle } } : {}),
  };
}

/**
 * Whether one rendered state holds a golden's claim (`states[].after`): only the listed keys,
 * `groups` and `block` member by member, a feed/speed/clamp as its value text or as an object
 * of fields. The differences, empty when it holds.
 */
export function claimDiffers(view: GoldenView, after: Record<string, unknown>): string[] {
  const out: string[] = [];
  const same = (a: unknown, b: unknown): boolean => JSON.stringify(a) === JSON.stringify(b);
  for (const [key, want] of Object.entries(after)) {
    if (key === 'groups' || key === 'block') {
      const got = (view[key] ?? {}) as Record<string, unknown>;
      for (const [member, value] of Object.entries(want as Record<string, unknown>)) {
        const have = got[member] === undefined ? null : got[member];
        if (!same(have, value)) out.push(`${key}.${member}: ${JSON.stringify(have)} ≠ ${JSON.stringify(value)}`);
      }
    } else if (key === 'feed' || key === 'speed' || key === 'speedLimit') {
      const got = view[key] as Record<string, unknown> | null;
      if (want === null) {
        if (got !== null) out.push(`${key}: ${JSON.stringify(got)} ≠ null`);
      } else if (got === null) {
        out.push(`${key}: null ≠ ${JSON.stringify(want)}`);
      } else if (typeof want === 'string') {
        if (got.valueText !== want) out.push(`${key}: ${JSON.stringify(got.valueText)} ≠ ${JSON.stringify(want)}`);
      } else {
        for (const [member, value] of Object.entries(want as Record<string, unknown>)) {
          if (!same(got[member], value)) out.push(`${key}.${member}: ${JSON.stringify(got[member])} ≠ ${JSON.stringify(value)}`);
        }
      }
    } else if (!same(view[key] ?? null, want)) {
      out.push(`${key}: ${JSON.stringify(view[key])} ≠ ${JSON.stringify(want)}`);
    }
  }
  return out;
}

/** The effective profile (a file under `tests/fixtures/resolved`) and the resolved database (`codes/<codes>.json`) a golden runs with. */
export function effectiveOf(dumped: { effective: string; codes: string }): { profile: Profile; codesRaw: unknown } {
  const entry = JSON.parse(readFileSync(join(RESOLVED, dumped.effective), 'utf8')) as { profile: Profile };
  const codesRaw = JSON.parse(readFileSync(join(RESOLVED, 'codes', `${dumped.codes}.json`), 'utf8')) as unknown;
  return { profile: entry.profile, codesRaw };
}

/** The TypeScript interpreter over the same lines: the rendered state after each line. */
export function walkTs(profile: Profile, codesRaw: unknown, lines: readonly string[]): GoldenView[] {
  const cp = compileProfile(profile);
  const db = loadCodeDb(codesRaw);
  const interp = new ModalInterpreter(cp, db);
  interp.reset();
  let state: LineState | undefined;
  const out: GoldenView[] = [];
  lines.forEach((line, i) => {
    const result = tokenizeLine(line, cp, state);
    const inComment = state?.comment === true;
    state = result.state;
    interp.update(result.tokens, i + 1, maskComments(line, cp, inComment));
    out.push(goldenView(interp.state()));
  });
  // The file keeps what a line changes, so a member of some states is in every one.
  if (out.some((view) => 'feedUnits' in view)) for (const view of out) view.feedUnits ??= null;
  return out;
}

/** A program's text split into lines (`\r\n` and `\r` read as `\n`). */
export function splitLines(text: string): string[] {
  return text.replace(/\r\n/g, '\n').replace(/\r/g, '\n').split('\n');
}

/**
 * A rendered state as canonical JSON, the twin of the crate's (`tests/modal_states.rs`): keys
 * sorted by code unit, no blanks, every character from U+007F on escaped as `\uXXXX`.
 */
export function canonicalJson(value: unknown): string {
  const text = (v: unknown): string => {
    if (v === null || typeof v !== 'object') return JSON.stringify(v);
    if (Array.isArray(v)) return `[${v.map(text).join(',')}]`;
    const obj = v as Record<string, unknown>;
    const keys = Object.keys(obj)
      .filter((key) => obj[key] !== undefined)
      .sort();
    return `{${keys.map((key) => `${JSON.stringify(key)}:${text(obj[key])}`).join(',')}}`;
  };
  return text(value).replace(/[\u007f-\uffff]/g, (ch) => `\\u${ch.charCodeAt(0).toString(16).padStart(4, '0')}`);
}

/** The first 16 hex digits of the MD5 of `canonicalJson(view)`. */
export function digestOf(view: GoldenView): string {
  return createHash('md5').update(canonicalJson(view), 'latin1').digest('hex').slice(0, 16);
}

/** Per line, where TypeScript and the crate differ: 1-based lines, in order. */
export function differingLines(ts: readonly string[], crate: readonly string[]): number[] {
  const out: number[] = [];
  const count = Math.max(ts.length, crate.length);
  for (let i = 0; i < count; i++) if (ts[i] !== crate[i]) out.push(i + 1);
  return out;
}
