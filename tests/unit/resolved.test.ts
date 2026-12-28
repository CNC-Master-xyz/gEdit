// The generated view of the shipped data (plan M6 P6 item 12, §5.2 rule 3, gate G10).
// Owned by WP6.1.
//
// Three kinds of consumer read `tests/fixtures/resolved/**`, and none of them may compute
// it for itself:
//
//   - the **G10 review** reads what the app really uses, not what a file says. A profile
//     that `extends` another and a database that `extends` another are half-written by
//     design (AD-16, AD-17); reviewing the halves would miss exactly the mistakes that
//     only appear in the merge.
//   - the **Rust tests** of the crate (`src-tauri/crates/gedit-nc/tests`) read the resolved
//     profiles and the effective ones. Rust never merges a machine into a profile — if it
//     did, the two implementations would drift and the goldens would stop proving anything.
//   - a **golden that names a machine** (§7.4) runs against the one merge result recorded
//     here, so "this program reads like this on that machine" is pinned to a file a
//     reviewer can read.
//
// `UPDATE_RESOLVED=1 npx vitest run resolved` rewrites everything; a plain run compares, and
// a missing entry says which command to run. Integration regenerates after Wave A (I6),
// because a content WP may write a golden whose effective profile does not exist yet.

import { mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { BUILTIN_CODE_DB_JSON } from '$lib/data/codes';
import { BUILTIN_PROFILE_SOURCES } from '$lib/data/profiles';
import { resolveCodeDbFiles } from '$lib/core/codes/resolve';
import { resolveProfiles } from '$lib/core/profiles/resolve';
import { validateProfile } from '$lib/core/profiles/validate';
import { applyMachine, effectiveMachine, noMachine } from '$lib/core/machines/effective';
import { fnv1a32 } from '$lib/core/text/hash';
import { compileProfile } from '$lib/core/profiles/compile';
import { detectProfile, detectVariants } from '$lib/core/profiles/detect';
import { channelsOf } from '$lib/core/scripting/context';
import { channelBlock } from '$lib/core/machines/validate';
import { decodeFile } from '$lib/core/text';
import { FIXTURES_DIR } from './helpers/fixtures';
import type { Profile } from '$lib/core/profiles/types';
import type { EffectiveMachine, MachineConfig } from '$lib/core/machines/types';
import type { ChannelParams } from '$lib/core/channels/types';

// The channel entries (M12, WP12.6) are made by the channel SERVICE itself, with fakes for
// its collaborators, so the `channels` member a Python test reads is what the app builds
// from `resolveDocument` and never a second composition. These four modules reach for the
// editor and Tauri when imported for real.
vi.mock('$lib/monaco/editorService', () => ({ editor: {} }));
vi.mock('$lib/stores/machines', () => ({ machines: {} }));
vi.mock('$lib/stores/fileMemory', () => ({ fileMemory: {} }));
vi.mock('$lib/stores/documents', () => ({ docs: {} }));
const { createChannelService } = await import('$lib/stores/channels');

const ROOT = join(FIXTURES_DIR, 'resolved');
const UPDATE = process.env.UPDATE_RESOLVED === '1';
const HOW = 'run `UPDATE_RESOLVED=1 npx vitest run resolved`';

/** The folders that may hold a golden with a `machine` member (§7.4). */
const GOLDEN_ROOTS = ['modal', 'scripts', 'machines'];

/** Stable JSON: object keys sorted, two-space indent, one trailing newline. */
function canonical(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(canonical);
  if (typeof value === 'object' && value !== null) {
    const out: Record<string, unknown> = {};
    for (const key of Object.keys(value as Record<string, unknown>).sort()) {
      const entry = (value as Record<string, unknown>)[key];
      if (entry !== undefined) out[key] = canonical(entry);
    }
    return out;
  }
  return value;
}

function text(value: unknown): string {
  return `${JSON.stringify(canonical(value), null, 2)}\n`;
}

/**
 * A short, stable name for one machine block; the same string always gives the same file. `feedInchStep`
 * is a constant of the profile, whose folder the file is in, so it stays out of the name as it stays out
 * of `effectiveKey`: the goldens of the crate hold these names.
 */
function keyOf(machine: unknown): string {
  const named = JSON.stringify(canonical(machine), (key, value) => (key === 'feedInchStep' ? undefined : value));
  const bytes = new TextEncoder().encode(named);
  return `k-${fnv1a32(bytes).toString(16).padStart(8, '0')}`;
}

/** The files this run produced: published path (relative to `resolved/`) → contents. */
const produced = new Map<string, string>();

function emit(path: string, value: unknown): void {
  produced.set(path, text(value));
}

/** Every committed file under `resolved/`, so a stale one is noticed. */
function committed(): string[] {
  const out: string[] = [];
  const walk = (dir: string): void => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const full = join(dir, entry.name);
      if (entry.isDirectory()) walk(full);
      else if (entry.name.endsWith('.json')) out.push(relative(ROOT, full).split('\\').join('/'));
    }
  };
  try {
    walk(ROOT);
  } catch {
    return [];
  }
  return out.sort();
}

/** Every `*.json` under one fixture folder, sorted, as paths relative to `tests/fixtures`. */
function goldenFiles(): string[] {
  const out: string[] = [];
  for (const root of GOLDEN_ROOTS) {
    const base = join(FIXTURES_DIR, root);
    const walk = (dir: string): void => {
      for (const entry of readdirSync(dir, { withFileTypes: true })) {
        const full = join(dir, entry.name);
        if (entry.isDirectory()) walk(full);
        else if (entry.name.endsWith('.json')) out.push(relative(FIXTURES_DIR, full).split('\\').join('/'));
      }
    };
    try {
      if (statSync(base).isDirectory()) walk(base);
    } catch {
      // A folder a later milestone adds; nothing to do until it exists.
    }
  }
  return out.sort();
}

// ---------------------------------------------------------------------------
// What the app resolves
// ---------------------------------------------------------------------------

const { resolved, problems } = resolveProfiles(BUILTIN_PROFILE_SOURCES);
const resolvedCodes = resolveCodeDbFiles(BUILTIN_CODE_DB_JSON, (dialect, problem) => {
  throw new Error(`${dialect}: ${problem.path}: ${problem.message}`);
});

/** The validated profiles, by id, in registry order. */
const PROFILES = new Map<string, Profile>(
  resolved.map((entry) => {
    const checked = validateProfile(entry.profile);
    if (!checked.ok) throw new Error(`${String(entry.chain[0])}: ${checked.errors.join('; ')}`);
    return [checked.profile.id, checked.profile];
  }),
);

/**
 * One effective view as the fixtures record it: the profile with the machine applied, the
 * id of the database that goes with it, and the machine block that produced them.
 *
 * The **profile** is written out in full on purpose. It is what the Python side reads and
 * what G10 checks, and a diff of it is the one place a change of merge behaviour shows up.
 */
function effectiveOf(profile: Profile, machine: EffectiveMachine): Record<string, unknown> {
  const applied = applyMachine(profile, machine);
  return {
    profile: applied.profile,
    codes: applied.codes,
    machine: {
      id: machine.id,
      name: machine.name,
      choice: machine.choice,
      params: machine.params,
      source: machine.source,
    },
  };
}

/** A machine that sets exactly one parameter, for the per-preset and per-variant files. */
function machineWith(profile: Profile, params: MachineConfig['params']): EffectiveMachine {
  const config: MachineConfig = { id: 'review', name: 'review', profile: profile.id, params };
  return effectiveMachine(profile, config, 'document', {});
}

function buildAll(): Map<string, string> {
  produced.clear();

  for (const [id, profile] of PROFILES) emit(`profiles/${id}.json`, profile);
  for (const [dialect, file] of Object.entries(resolvedCodes)) emit(`codes/${dialect}.json`, file);

  // One file per declared preset and per declared variant choice, plus the defaults: the
  // G10 review (§8.7 item 5a) reads these to check that a preset really does what its
  // label says, and that a variant's overlay touches nothing it may not.
  for (const [id, profile] of PROFILES) {
    emit(`effective/${id}/defaults.json`, effectiveOf(profile, noMachine(profile)));
    const decl = profile.machineParams;
    for (const preset of decl?.numberInput?.presets ?? []) {
      emit(
        `effective/${id}/preset-${preset.id}.json`,
        effectiveOf(profile, machineWith(profile, { numberInput: preset.value })),
      );
    }
    for (const variant of decl?.variants ?? []) {
      for (const choice of variant.choices ?? []) {
        emit(
          `effective/${id}/variant-${variant.id}-${choice.value}.json`,
          effectiveOf(profile, machineWith(profile, { variants: { [variant.id]: choice.value } })),
        );
      }
    }
  }

  // One file per distinct context a golden runs with, and an index from the golden to it,
  // so a Python test looks its context up by the golden it runs and never computes an
  // effective key of its own.
  const index: Record<string, string> = {};
  for (const path of goldenFiles()) {
    const raw = JSON.parse(readFileSync(join(FIXTURES_DIR, path), 'utf8')) as Record<string, unknown>;
    if (typeof raw !== 'object' || raw === null) continue;
    const isModal = path.startsWith('modal/');
    const machineBlock = raw.machine;
    if (!isModal && (typeof machineBlock !== 'object' || machineBlock === null)) continue;

    const profileId = profileOfGolden(path, raw);
    const profile = PROFILES.get(profileId);
    if (!profile) throw new Error(`${path}: unknown profile "${profileId}"`);

    // The golden's `machine` member is a partial `MachineParams`; absent means "no
    // machine", and the variants are then the ones detected on that golden's input.
    const machine =
      typeof machineBlock === 'object' && machineBlock !== null
        ? machineWith(profile, machineBlock as MachineConfig['params'])
        : noMachine(profile);
    // The key names the whole effective machine, not only its parameters: a golden machine
    // whose parameters equal the profile defaults (an Okuma 1 mm preset written out) is a
    // different view from "no machine" and must not overwrite its file (M10 WP10.2 and
    // WP10.4 both ran into it). "No machine" keeps the key it always had.
    const key =
      machine.choice === 'none'
        ? keyOf(machine.params)
        : keyOf({ params: machine.params, choice: machine.choice, source: machine.source });
    const name = `effective/${profileId}/${key}.json`;
    if (produced.has(name) && produced.get(name) !== text(effectiveOf(profile, machine))) {
      throw new Error(`${path}: two different effective views share the file ${name}`);
    }
    emit(name, effectiveOf(profile, machine));
    index[path] = name;
  }
  emit('effective/index.json', index);
  emitExit2();
  emitChannels();
  return new Map(produced);
}

// ---------------------------------------------------------------------------
// The exit-criteria programs (`tests/fixtures/exit2/`): `effective/exit2.json`
// ---------------------------------------------------------------------------

/** The programs of `tests/fixtures/exit2/` that the bundled and the user scripts run on. */
const EXIT2_PROGRAMS = [
  'checks-lathe.nc',
  'checks-mill.nc',
  'checks-okuma.MIN',
  'checks-sinumerik.MPF',
  'decimal-lathe.nc',
  'fanuc-lathe-a.nc',
  'fanuc-lathe-b.nc',
  'okuma-lathe.MIN',
  'sinumerik-lathe.MPF',
];

/**
 * The effective view of every exit-criteria program under every machine its goldens name, as the
 * app gives it to a script: the profile the program is detected as, the machine of the golden's
 * `machine` member (`{ name, profile, params }`, chosen for the document) or no machine, in which
 * case the variants detected in the program apply. `effective/exit2.json` maps `<program>|none`
 * and `<program>|<machine name>` to the file, which is what the crate's `tests/exit2.rs` reads.
 * Rust merges nothing: the machines come from the goldens, not from a second table.
 */
function emitExit2(): void {
  const dir = join(FIXTURES_DIR, 'exit2');
  const goldens = join(dir, 'expected');
  const machines = new Map<string, { name: string; profile: string; params: MachineConfig['params'] }>();
  let names: string[] = [];
  try {
    names = readdirSync(goldens).filter((n) => n.endsWith('.json')).sort();
  } catch {
    return;
  }
  for (const file of names) {
    const raw = JSON.parse(readFileSync(join(goldens, file), 'utf8')) as Record<string, unknown>;
    const m = raw?.machine as { name?: unknown; profile?: unknown; params?: unknown } | null | undefined;
    if (typeof m !== 'object' || m === null || typeof m.name !== 'string' || typeof m.profile !== 'string') continue;
    if (typeof m.params !== 'object' || m.params === null) continue;
    const spec = { name: m.name, profile: m.profile, params: m.params as MachineConfig['params'] };
    const seen = machines.get(spec.name);
    if (seen !== undefined && text(seen) !== text(spec)) {
      throw new Error(`exit2/expected/${file}: the machine "${spec.name}" is written differently in another golden`);
    }
    machines.set(spec.name, spec);
  }

  const registry = [...PROFILES.values()].map((p) => compileProfile(applyMachine(p, noMachine(p)).profile));
  const index: Record<string, string> = {};
  const put = (profile: Profile, machine: EffectiveMachine, run: string): void => {
    const key = keyOf({ name: machine.name, params: machine.params, choice: machine.choice, source: machine.source });
    const name = `effective/exit2/${profile.id}/${key}.json`;
    if (produced.has(name) && produced.get(name) !== text(effectiveOf(profile, machine))) {
      throw new Error(`${run}: two different effective views share the file ${name}`);
    }
    emit(name, effectiveOf(profile, machine));
    index[run] = name;
  };
  for (const program of EXIT2_PROGRAMS) {
    const path = join(dir, program);
    const body = readFileSync(path, 'utf8').replace(/\r\n/g, '\n');
    const profileId = detectProfile(registry, path, body, 'fanuc-gcode');
    const profile = PROFILES.get(profileId);
    if (!profile) throw new Error(`exit2/${program}: unknown profile "${profileId}"`);
    const cp = registry.find((c) => c.profile.id === profileId) as (typeof registry)[number];
    const detected = detectVariants(cp, body);
    put(profile, effectiveMachine(profile, null, 'none', detected), `${program}|none`);
    for (const spec of machines.values()) {
      if (spec.profile !== profileId) continue;
      const config: MachineConfig = {
        id: spec.name.toLowerCase().replace(/[^a-z0-9]+/g, '-'),
        name: spec.name,
        profile: spec.profile,
        params: spec.params,
      };
      put(profile, effectiveMachine(profile, config, 'document', detected), `${program}|${spec.name}`);
    }
  }
  emit('effective/exit2.json', index);
}

// ---------------------------------------------------------------------------
// Channels (M12, WP12.6): `tests/fixtures/channels/resolve/<case>.json`
// ---------------------------------------------------------------------------

interface ChannelGolden {
  input: string;
  profile: string;
  machine?: { channels: ChannelParams };
  preset?: string;
  assigned?: string;
}

/**
 * One file per channel golden (`channels/<case>.json`: the effective profile and database
 * the golden is read with, and `channels`, the member of `ScriptContextV2`) and
 * `channels/index.json` from the golden's path under `tests/fixtures/` to that file, which is
 * what the recorded runs (`tests/fixtures/recorded`), `tests/gen/random_cases.py` and the
 * crate's backplot tests read. A document the machine
 * gives no channels to has no `channels` member (the same as in the app).
 */
function emitChannels(): void {
  const dir = join(FIXTURES_DIR, 'channels', 'resolve');
  let names: string[] = [];
  try {
    names = readdirSync(dir).filter((n) => n.endsWith('.json')).sort();
  } catch {
    return;
  }
  const index: Record<string, string> = {};
  for (const file of names) {
    const golden = JSON.parse(readFileSync(join(dir, file), 'utf8')) as ChannelGolden;
    const profile = PROFILES.get(golden.profile);
    if (!profile) throw new Error(`channels/resolve/${file}: unknown profile "${golden.profile}"`);
    const effective = effectiveOf(profile, noMachine(profile));
    const cp = compileProfile(applyMachine(profile, noMachine(profile)).profile);

    let params = golden.machine?.channels;
    if (params === undefined) {
      const [profileId, presetId] = (golden.preset ?? '').split('/');
      const preset = PROFILES.get(profileId)?.machineParams?.channels?.presets.find((p) => p.id === presetId);
      if (!preset) throw new Error(`channels/resolve/${file}: no preset "${golden.preset}"`);
      params = preset.value;
    }
    const config: MachineConfig = { id: 'm', name: 'Review', profile: profile.id, params: { channels: params } as MachineConfig['params'] };
    const waitLetters = profile.machineParams?.channels?.waitLetters;
    const block = channelBlock(config, 'machines', { waitLetters });
    if (block.state !== 'valid') throw new Error(`channels/resolve/${file}: the machine block is not valid`);

    const input = join(dir, golden.input);
    const decoded = decodeFile(new Uint8Array(readFileSync(input)));
    if (!decoded.ok) throw new Error(`${input} does not open`);
    const lines = decoded.text.split('\n');
    const base = input.split(/[\\/]/).pop() as string;
    const doc = { id: 'd1', title: base, path: `/jobs/${base}` };
    const memory = golden.assigned === undefined ? undefined : { channelId: golden.assigned };

    const service = createChannelService({
      docs: { get: () => doc, all: () => [doc], list: { subscribe: () => () => {} } } as never,
      editor: {
        hasModel: () => true,
        getLineCount: () => lines.length,
        getLines: (_id: string, a: number, b: number) => lines.slice(a - 1, b),
        onDidChangeContent: () => () => {},
      } as never,
      effective: () => ({ cp, key: 'review', machineId: 'm', machineName: 'Review', waitLetters }),
      machine: () => config,
      block: () => block,
      memory: { get: () => memory, remember: () => {} } as never,
      siblingInfo: () => Promise.resolve([]),
      schedule: () => () => {},
      now: () => 0,
      caseInsensitive: false,
      delayMs: 150,
    });
    const channels = channelsOf(service.forDoc('d1'));

    const name = `channels/${file}`;
    emit(name, { ...effective, channels });
    index[`channels/resolve/${file}`] = name;
  }
  emit('channels/index.json', index);
}

/**
 * The profile a golden runs with: its `profile` member, else the folder under `modal/`,
 * else the P1 default. `tests/fixtures/modal/<profileId>/<case>.json` is the §7.4 layout.
 */
function profileOfGolden(path: string, raw: Record<string, unknown>): string {
  if (typeof raw.profile === 'string' && raw.profile !== '') return raw.profile;
  const parts = path.split('/');
  if (parts[0] === 'modal' && parts.length > 2) return parts[1];
  return 'fanuc-gcode';
}

// ---------------------------------------------------------------------------
// The test
// ---------------------------------------------------------------------------

describe('the resolved fixtures', () => {
  const files = buildAll();

  it('resolves every built-in without a problem', () => {
    expect(problems).toEqual([]);
    expect([...PROFILES.keys()]).toEqual([
      'fanuc-gcode',
      'haas',
      'mazak',
      'brother',
      'fanuc-lathe',
      'mazak-t',
      'heidenhain-klartext',
      'heidenhain-iso',
      'okuma-osp',
      'okuma-osp-mill',
      'sinumerik',
      'sinumerik-mill',
      'fagor-8065',
    ]);
  });

  if (UPDATE) {
    it('rewrites tests/fixtures/resolved/**', () => {
      rmSync(ROOT, { recursive: true, force: true });
      for (const [path, contents] of files) {
        const full = join(ROOT, path);
        mkdirSync(dirname(full), { recursive: true });
        writeFileSync(full, contents, 'utf8');
      }
      expect(committed()).toEqual([...files.keys()].sort());
    });
    return;
  }

  it('has a committed file for everything the app resolves', () => {
    const missing = [...files.keys()].filter((path) => !committed().includes(path));
    expect(missing, `missing resolved fixtures; ${HOW}`).toEqual([]);
  });

  it('holds nothing the app does not resolve any more', () => {
    const stale = committed().filter((path) => !files.has(path));
    expect(stale, `stale resolved fixtures; ${HOW}`).toEqual([]);
  });

  it.each([...files.keys()].sort())('%s equals what the app resolves', (path) => {
    const full = join(ROOT, path);
    let onDisk: string;
    try {
      onDisk = readFileSync(full, 'utf8');
    } catch {
      throw new Error(`${path} is missing; ${HOW}`);
    }
    expect(onDisk, `${path} is out of date; ${HOW}`).toBe(files.get(path));
  });
});
