// TS/Rust modal parity (exit criterion X15, held by the crate from candidate 2 of
// `docs/planning/deepening.md` on). This file reads only fixtures: the JavaScript tests need
// no Rust build.
//
// The crate (`src-tauri/crates/gedit-nc`, test `modal_states`) writes its modal states into
// `tests/fixtures/modal-states`:
//   - `goldens.json`: for the program of every modal golden (`tests/fixtures/modal/**`), the
//     state after every line in the goldens' notation, with the effective profile
//     `resolved/effective/index.json` names for it (each state after the first holds only the
//     keys that changed);
//   - `owner-public.json`: for every owner-public program, one digest per 100 lines of the
//     rendered states (`chunkDigest`).
// TypeScript walks the same programs with the same profiles and must give the same state on
// every line.
//
// The profile of an owner-public program is what detection picks, without a machine: that is
// TypeScript's work, so this file writes `owner-public-profiles.json` (the resolved effective
// file whose profile equals the one TypeScript makes) with `UPDATE_MODAL_STATES=1 npm run
// test:slow`, and otherwise checks that the file is current. The crate reads it. Regenerate in
// that order: this file first, then `UPDATE_MODAL_STATES=1 cargo test --test modal_states`.

import { createHash } from 'node:crypto';
import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { listFixtures, readFixture } from './helpers/fixtures';
import { detect, effectiveFor, openBytes } from './helpers/realPrograms';
import {
  FIXTURES,
  RESOLVED,
  type GoldenView,
  canonicalJson,
  claimDiffers,
  differingLines,
  effectiveOf,
  goldenLines,
  goldenNames,
  splitLines,
  walkTs,
} from './helpers/modalParity';
import type { CodeEntry } from '$lib/core/codes/types';
import type { Profile } from '$lib/core/profiles/types';

const FOLDER = join(FIXTURES, 'modal-states');
const UPDATE = process.env.UPDATE_MODAL_STATES !== undefined && process.env.UPDATE_MODAL_STATES !== '';

interface StoredGolden {
  effective: string;
  codes: string;
  lines: number;
  /** The first state whole, then per line only the keys that changed. */
  states: Partial<GoldenView>[];
}

interface StoredProgram {
  effective: string;
  codes: string;
  lines: number;
  digests: string[];
}

function readJson<T>(file: string): T {
  return JSON.parse(readFileSync(join(FOLDER, file), 'utf8')) as T;
}

/** The stored states of a golden, each one whole again. */
function states(stored: StoredGolden): GoldenView[] {
  const out: GoldenView[] = [];
  stored.states.forEach((delta, i) => {
    const state = i === 0 ? { ...delta } : { ...out[i - 1], ...delta };
    // The one key a state may lose again: `null` says that it is gone.
    if (state.dataEntry === null) delete state.dataEntry;
    out.push(state);
  });
  return out;
}

/** The first 16 hex digits of the MD5 of the states as canonical JSON, joined with `\n`. */
function chunkDigest(views: readonly GoldenView[]): string {
  return createHash('md5').update(views.map(canonicalJson).join('\n'), 'latin1').digest('hex').slice(0, 16);
}

interface Golden {
  input: string;
  states: { line: number; after: Record<string, unknown> }[];
}

describe('TS/Rust modal parity over every modal golden (X15)', () => {
  const file = readJson<{ $format: 1; goldens: Record<string, StoredGolden> }>('goldens.json');
  const names = goldenNames();

  it('has the crate\'s states of every golden, one per line', () => {
    expect(file.$format).toBe(1);
    expect(Object.keys(file.goldens).sort()).toEqual([...names].sort());
    for (const name of names) {
      expect(file.goldens[name].states, name).toHaveLength(goldenLines(name).length);
      expect(file.goldens[name].lines, name).toBe(file.goldens[name].states.length);
    }
  });

  describe.each(names)('%s', (name) => {
    it('the crate reaches every claim of the golden', () => {
      const crate = states(file.goldens[name]);
      const golden = JSON.parse(readFileSync(join(FIXTURES, name), 'utf8')) as Golden;
      for (const claim of golden.states) {
        expect(claimDiffers(crate[claim.line - 1], claim.after), `line ${claim.line}`).toEqual([]);
      }
    });

    it('TypeScript equals the crate on every line', () => {
      const stored = file.goldens[name];
      const { profile, codesRaw } = effectiveOf(stored);
      const ts = walkTs(profile, codesRaw, goldenLines(name));
      const crate = states(stored);
      expect(ts).toHaveLength(crate.length);
      ts.forEach((state, i) => expect(state, `${name} line ${i + 1}`).toEqual(crate[i]));
    });
  });
});

/** Every resolved effective file, as `effective/<…>.json` under `tests/fixtures/resolved`: the shallow ones first, then by name. */
function effectiveFiles(): string[] {
  const walk = (dir: string): string[] =>
    readdirSync(dir).flatMap((name) => {
      const path = join(dir, name);
      return statSync(path).isDirectory() ? walk(path) : [path];
    });
  return walk(join(RESOLVED, 'effective'))
    .filter((path) => path.endsWith('.json') && !path.endsWith('index.json'))
    .map((path) => path.slice(RESOLVED.length + 1).split('\\').join('/'))
    .sort((a, b) => a.split('/').length - b.split('/').length || (a < b ? -1 : a > b ? 1 : 0));
}

interface Run {
  name: string;
  profile: Profile;
  codes: CodeEntry[];
  lines: string[];
}

/** The owner-public programs, opened, detected and made effective as the app does (no machine). */
function ownerPublicRuns(): Run[] {
  return listFixtures('nc/owner-public').map((rel) => {
    const opened = openBytes(readFixture(rel));
    if (!opened.ok) throw new Error(`${rel} does not open: ${opened.reason}`);
    const eff = effectiveFor(detect(`/work/${rel}`, opened.text), opened.text, null);
    return { name: rel, profile: eff.profile, codes: eff.codes, lines: splitLines(opened.text) };
  });
}

/** `owner-public-profiles.json` as TypeScript makes it: per program the first resolved file with its profile. */
function profilesText(runs: readonly Run[]): string {
  const files = effectiveFiles().map((leaf) => {
    const entry = JSON.parse(readFileSync(join(RESOLVED, leaf), 'utf8')) as { profile?: unknown; codes?: string };
    return { leaf, profile: entry.profile === undefined ? '' : canonicalJson(entry.profile), codes: entry.codes ?? '' };
  });
  const lines = runs.map((run) => {
    const wanted = canonicalJson(run.profile);
    const found = files.find((file) => file.profile === wanted);
    if (found === undefined) throw new Error(`${run.name}: no resolved effective file holds its profile`);
    const db = JSON.parse(readFileSync(join(RESOLVED, 'codes', `${found.codes}.json`), 'utf8')) as { codes: unknown };
    if (canonicalJson(db.codes) !== canonicalJson(run.codes)) throw new Error(`${run.name}: the database differs from resolved/codes/${found.codes}.json`);
    return `${JSON.stringify(run.name)}:${JSON.stringify({ effective: found.leaf, codes: found.codes })}`;
  });
  return `{"$format":1,"programs":{\n${lines.join(',\n')}\n}}\n`;
}

describe('TS/Rust modal parity over every owner-public program (X15)', () => {
  const runs = ownerPublicRuns();

  it('runs the twenty programs with the profiles the crate read', () => {
    expect(runs).toHaveLength(20);
    const text = profilesText(runs);
    if (UPDATE) writeFileSync(join(FOLDER, 'owner-public-profiles.json'), text, 'utf8');
    expect(readFileSync(join(FOLDER, 'owner-public-profiles.json'), 'utf8'), 'run UPDATE_MODAL_STATES=1 npm run test:slow').toBe(text);
  });

  // The longest programs take a few seconds to walk on a loaded machine: each gets 60 s.
  it.each(runs.map((run) => [run.name, run] as const))('%s: TypeScript equals the crate on every line', (_name, run) => {
    const file = readJson<{ $format: 1; chunk: number; programs: Record<string, StoredProgram> }>('owner-public.json');
    const stored = file.programs[run.name];
    expect(stored, `${run.name} has no digests; run UPDATE_MODAL_STATES=1 cargo test --test modal_states`).toBeDefined();
    expect(stored.lines).toBe(run.lines.length);
    const views = walkTs(run.profile, { dialect: String(run.profile.codes ?? 'context'), version: 1, addresses: {}, codes: run.codes }, run.lines);
    const ts: string[] = [];
    for (let at = 0; at < views.length; at += file.chunk) ts.push(chunkDigest(views.slice(at, at + file.chunk)));
    const differ = differingLines(ts, stored.digests).map((chunk) => `${(chunk - 1) * file.chunk + 1}-${Math.min(chunk * file.chunk, views.length)}`);
    expect(differ, `${differ.length} chunks of ${file.chunk} lines differ, the first at lines ${differ[0]}`).toEqual([]);
  }, 60_000);
});
