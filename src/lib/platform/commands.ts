// Typed `invoke` wrappers for the custom Rust commands (plan §7.6). Written by the
// preludes; this is the only module in `src/` that talks to a custom command, so the
// IPC surface can be reviewed in one place.
//
// Every Rust struct uses `#[serde(rename_all = "camelCase")]`, so the result types below
// are the wire format. A command that takes a struct passes it as `{ req }`.
//
// M1: `files_stat` (implemented by WP1.4). M2: the config, state and recent-files
// commands (implemented by WP2.1). M4: the scripting commands (implemented by WP4.5).
// M5 removes the two v1 script commands, which never had a wrapper here.

import { Channel, invoke } from '@tauri-apps/api/core';
import type { FieldSpec } from '$lib/core/forms/types';
// Type-only, and the one import that points "up" from this module: the M7 snapshot
// metadata is made of the document types of §7.2 (`FileEncoding`, `Eol`, `NulInfo`,
// `DiskStamp`), whose home is `app/types.ts`. `import type` is erased at build time,
// so there is no import cycle in the bundle.
import type { DiskStamp, Eol, FileEncoding, NulInfo, RecoveryEntry } from '$lib/app/types';

/**
 * One entry of `files_stat`. A path the fs scope does not allow comes back with
 * `allowed: false` and everything else false or null, so callers never learn whether
 * a forbidden path exists.
 */
export interface FileStat {
  /** The path exactly as it was passed in. */
  path: string;
  allowed: boolean;
  exists: boolean;
  isDir: boolean;
  /** Modification time in milliseconds since the epoch; null when the platform has none. */
  mtimeMs: number | null;
  size: number | null;
  readonly: boolean;
  /**
   * The stat did not answer in time — a hung SMB or DNC share — or answered with an error
   * that does not say "not there" (a timeout, a host that is down), or the call asked for
   * more paths than Rust answers (`files::MAX_STAT_PATHS`). Everything else is empty,
   * `allowed` included, and **empty does not mean gone**: nothing about the path is
   * known. Rust always sends it; optional so that a hand-made stat need not.
   */
  unavailable?: boolean;
  /**
   * Which file this is: the path with symlinks, `..` and mapped drives resolved. Two
   * spellings of one file share it. Null for a folder, a missing path and a path that
   * could not be resolved (then only the written spelling is known). Optional so that a
   * hand-made stat need not carry it.
   */
  canonical?: string | null;
}

/**
 * Stats several paths in one round trip; answers only for paths the fs scope already
 * allows (AD-10). Used for the external-change poll, the no-op save check and the
 * folder filter of drag and drop. The result has one entry per input, in order.
 *
 * Rust waits at most `files::STAT_BUDGET` (1.5 s) for a call, so a path on a hung share
 * answers `unavailable` instead of holding the others. **When no path answered, this
 * rejects**, unless `partial` is set: a caller that stats one file reads a rejection as
 * "the stat did not answer" and asks before it writes, where an entry that looks like
 * "outside the scope" could let a save skip its changed-on-disk question. A caller that
 * reads `unavailable` per entry passes `{ partial: true }`.
 *
 * `canonical` asks Rust to resolve each path (`FileStat.canonical`). It is off by default:
 * resolving is a lookup per folder level, a network round trip each on a share, so only
 * the callers that need a file's identity (Open, Save As, restore) ask, and the 2 s poll
 * never does.
 */
export async function filesStat(
  paths: string[],
  o: { partial?: boolean; canonical?: boolean } = {},
): Promise<FileStat[]> {
  const stats = await invoke<FileStat[]>('files_stat', { paths, ...(o.canonical === true ? { canonical: true } : {}) });
  if (!o.partial && stats.length > 0 && stats.every((stat) => stat.unavailable === true)) {
    throw new Error(`files_stat: no answer in time for ${stats.length === 1 ? stats[0].path : `${stats.length} paths`}`);
  }
  return stats;
}

// ---------------------------------------------------------------------------
// M2: settings, UI state and the recent-files list (src-tauri/src/{paths,config,state}.rs)
//
// Rust owns these files under fixed names, so the webview never gets fs-scope access to
// the config or the data folder (AD-8). The paths below are for display and for
// `settingsOpenFile`, which grants that one file.
// ---------------------------------------------------------------------------

/** Where the app keeps its own files. Absolute paths; for display only. */
export interface ConfigPaths {
  configDir: string;
  dataDir: string;
  settingsFile: string;
  stateFile: string;
  userScriptsDir: string;
  /**
   * M6: `<config>/machines.json`. The webview needs it for the same reason it needs
   * `settingsFile` — to tell the machines document from any other one it has open, so a
   * save of that document reloads the machines (`contrib/settings.ts` does it for
   * settings). Nothing is granted by knowing the path.
   */
  machinesFile: string;
  /**
   * M13 (P13): `<config>/profiles` and `<config>/codes`, the folders of the user's own
   * profiles and code files (AD-29). The webview needs them to tell a document saved there
   * from any other one, so the save reloads the registries (`userConfig.kindOf`), and a
   * runtime scenario writes its user files there. Nothing is granted by knowing them.
   */
  profilesDir: string;
  codesDir: string;
}

/**
 * Everything the webview needs from disk at startup, in one round trip.
 *
 * `settings` and `ui` are always objects: a missing, unreadable or malformed file comes
 * back as `{}` plus the matching error, so startup falls back to the defaults and shows
 * a notice instead of failing. The error texts are English detail (AD-14).
 */
export interface ConfigLoad {
  /** The contents of `<config>/settings.json`, including `$version`. */
  settings: Record<string, unknown>;
  settingsError: string | null;
  /** The `ui` member of `<data>/state.json`. */
  ui: Record<string, unknown>;
  stateError: string | null;
  /**
   * M6: the contents of `<config>/machines.json`, read in the same round trip (AD-8 allows
   * exactly one). Always an object: `{}` when the file is missing or unusable.
   */
  machines: Record<string, unknown>;
  /** English detail for a machines file that could not be used; a write is refused while it is set. */
  machinesError: string | null;
  paths: ConfigPaths;
}

/** One entry of the recent-files list. `exists` is a fresh check at read time. */
export interface RecentEntry {
  path: string;
  exists: boolean;
}

/** Reads `settings.json` and `state.json` and reports the app's paths. */
export function configLoad(): Promise<ConfigLoad> {
  return invoke<ConfigLoad>('config_load');
}

/**
 * Replaces `settings.json` with `settings` (an object of at most 1 MiB, written
 * atomically). Rejects when the file on disk carries a newer `$version`.
 */
export function settingsSave(settings: Record<string, unknown>): Promise<void> {
  return invoke<void>('settings_save', { settings });
}

/** Merges `ui` into the `ui` member of `state.json`, leaving `recent` alone. */
export function uiStateSave(ui: Record<string, unknown>): Promise<void> {
  return invoke<void>('ui_state_save', { ui });
}

/**
 * Makes sure `settings.json` exists, grants that one file and returns its path, so the
 * settings dialog can open it as a document.
 */
export function settingsOpenFile(): Promise<string> {
  return invoke<string>('settings_open_file');
}

/**
 * M6, §7.10. Replaces `<config>/machines.json` with `machines` — the whole file each
 * time, a JSON object of at most 1 MiB, written atomically and stamped with
 * `MACHINES_VERSION`. An unusable previous file is kept as `machines.json.bak`, and a
 * file on disk with a newer `$version` is never overwritten.
 *
 * The whole object, not a patch: a machine is a record with an id, and a partial write
 * would be the one way a rename could lose the parameters that decide how the control
 * reads numbers.
 */
export function machinesSave(machines: Record<string, unknown>): Promise<void> {
  return invoke<void>('machines_save', { machines });
}

/**
 * B1 A4. "Replace with an empty file" on the Machines page. Rust keeps whatever file is
 * there as a backup beside it (`machines.json.bak`, or `machines.json.<date>.bak` when that
 * name is taken) and puts an empty one in its place; it answers the backup's file name, or
 * `null` when there was no file. A copy that cannot be made, a file from a newer gEdit and
 * a file that cannot be read are errors, and the old file stays where it was.
 */
export function machinesReplace(): Promise<string | null> {
  return invoke<string | null>('machines_replace');
}

/**
 * M6, §7.10. Makes sure `machines.json` exists (creating an empty one), grants that single
 * file to the fs scope and answers with its path, so "Open machines file" can open it as a
 * document. Only this one file is granted — never the folder.
 */
export function machinesOpenFile(): Promise<string> {
  return invoke<string>('machines_open_file');
}

/** The answer of `materials_load`. */
export interface MaterialsLoad {
  /** The contents of `<config>/materials.json`; `{}` when there is none or it cannot be used. */
  materials: Record<string, unknown>;
  /** English detail for a file that could not be used, or that a newer gEdit wrote. */
  error: string | null;
  /** There is no file yet: the starter list applies. */
  missing: boolean;
  /** The path of the file, to tell it from other documents; knowing it grants nothing. */
  path: string;
}

/**
 * The materials table (docs/planning/calculator.md). Read when the picker or the page is first
 * shown, not with `config_load`. Never rejects for a broken file: `error` says what is wrong.
 */
export function materialsLoad(): Promise<MaterialsLoad> {
  return invoke<MaterialsLoad>('materials_load');
}

/**
 * Replaces `<config>/materials.json` with `materials` — the whole file each time; Rust stamps
 * `MATERIALS_VERSION`. An unusable previous file is kept as `materials.json.bak`; a file of a
 * newer gEdit is never written.
 */
export function materialsSave(materials: Record<string, unknown>): Promise<void> {
  return invoke<void>('materials_save', { materials });
}

/** Removes the file after keeping a copy beside it, so the starter list applies again; answers the copy's name. */
export function materialsReplace(): Promise<string | null> {
  return invoke<string | null>('materials_replace');
}

/** Grants the materials file to the fs scope and answers its path, so it can be opened as a document. */
export function materialsOpenFile(): Promise<string> {
  return invoke<string>('materials_open_file');
}

/**
 * M6, AD-20. Tells the backend whether any document has unsaved changes.
 *
 * macOS asks the application whether it may terminate when the user picks Quit from the
 * Dock or logs out, and the answer has to be given on the spot — there is no time to ask
 * the webview. So the webview keeps this flag up to date (on every flip, not on every
 * keystroke) and the native side answers from it. Elsewhere the command only stores the
 * flag: Windows and Linux cannot veto a session end (F29, D28).
 */
export function quitGuardSetDirty(dirty: boolean): Promise<void> {
  return invoke<void>('quit_guard_set_dirty', { dirty });
}

/** The recent list, newest first. Never fails: a broken state file answers with `[]`. */
export function recentList(): Promise<RecentEntry[]> {
  return invoke<RecentEntry[]>('recent_list');
}

/**
 * Moves `path` to the front and truncates the list to `max` entries, answering with the
 * new list. Rejects unless the fs scope already allows `path` (AD-9) **and** `path` is an
 * absolute path to an existing regular file other than gEdit's own state file (T135), so
 * only a file the user picked, dropped or reopened can get in: a folder the user picked
 * makes everything under it pass the scope, which is not a reason to remember it.
 */
export function recentTouch(path: string, max: number): Promise<RecentEntry[]> {
  return invoke<RecentEntry[]>('recent_touch', { path, max });
}

/** Drops `path` from the list and answers with what is left. */
export function recentRemove(path: string): Promise<RecentEntry[]> {
  return invoke<RecentEntry[]>('recent_remove', { path });
}

/** Empties the list. */
export function recentClear(): Promise<RecentEntry[]> {
  return invoke<RecentEntry[]>('recent_clear');
}

// ---------------------------------------------------------------------------
// M7: backup, session and crash recovery (src-tauri/src/{backup,session,recovery}.rs)
//
// Three separate promises, and they fail separately on purpose:
//
//   - `filesBackup` is the copy made **before** a save overwrites a file. It is the
//     only one of the three whose failure is a question to the user, because the
//     alternative is to overwrite the previous version with nothing to fall back to.
//   - `sessionSave`/`sessionLoad` are which files were open. Losing them costs a
//     convenience.
//   - the `recovery*` pair is unsaved text. It has to survive a process that is
//     killed without warning, which is why the write is a raw body and why Rust,
//     not the webview, decides where it lands.
//
// No path from the webview is trusted anywhere here: `filesBackup` is refused unless
// the fs scope already allows the file, and a recovery snapshot is addressed by a
// session and a key (`^[a-z0-9-]{1,64}$`), never by a path. Nothing in a snapshot's
// metadata is granted when it is restored.
// ---------------------------------------------------------------------------

/**
 * Copies `path` aside according to `files.backup`, before the save that overwrites it.
 *
 * Answers with where the copy went, or `null` when there was nothing to copy — the
 * setting is `off`, or the file does not exist yet (Save As). **Rejects** when the
 * copy was wanted and could not be made; the caller asks the user whether to save
 * without one, and a Cancel writes nothing.
 *
 * Rust reads `files.backup` and `files.backupCount` from `settings.json` itself, so
 * neither is an argument here (AD-8) and a webview bug cannot skip a backup.
 */
export function filesBackup(path: string): Promise<string | null> {
  return invoke<string | null>('files_backup', { path });
}

/** `state.json` → `session`. `active` is an index into `paths`, not a document id. */
export interface SessionState {
  paths: string[];
  active: number | null;
}

/**
 * Replaces the stored session list. Rust keeps only paths the fs scope already allows,
 * or that the stored list already held (a file offline at start), and truncates to 50,
 * so this cannot be used to have a new path granted at the next start.
 */
export function sessionSave(paths: string[], active: number | null): Promise<void> {
  return invoke<void>('session_save', { paths, active });
}

/** The stored session. Never rejects: a broken state file answers with an empty one. */
export function sessionLoad(): Promise<SessionState> {
  return invoke<SessionState>('session_load');
}

/**
 * The metadata of one crash-recovery snapshot, as it goes over the wire in the
 * `x-gedit-recovery` header. It is everything needed to rebuild the document
 * **except** its text, which is the raw body.
 *
 * `key` identifies the snapshot within the session and becomes its file name, so it
 * has to match `^[a-z0-9-]{1,64}$`; the document id (`d7`) does.
 */
export interface RecoveryMeta {
  key: string;
  path: string | null;
  title: string;
  profileId: string;
  machineId?: string | null;
  encoding: FileEncoding;
  eol: Eol;
  nul: NulInfo;
  diskStamp: DiskStamp | null;
  savedAt: number;
}

/** The header the snapshot metadata travels in; must match `RECOVERY_HEADER` in Rust. */
export const RECOVERY_HEADER = 'x-gedit-recovery';

/**
 * The metadata as a header value: JSON with every non-ASCII character escaped.
 *
 * A header value may only hold visible ASCII, and a program path can perfectly well
 * be `/Aufträge/Welle.nc`. `JSON.stringify` would put that Umlaut in raw and the
 * whole snapshot would fail at the fetch, so the escaping is not cosmetic — it is the
 * difference between "the crash cost nothing" and "the crash cost everything the user
 * typed since the last save".
 *
 * A **lone surrogate** (a Windows file name may hold one) would be escaped the same way
 * but does not survive the other end: `serde_json` rejects `\ud800` as invalid JSON, so
 * the whole snapshot — the text the user typed — was refused. Every string in the
 * header is made well-formed first, the lone half becoming U+FFFD, so the snapshot
 * lands. The stored path is then not the real one; restore finds no file there and says
 * so, which is better than no snapshot at all.
 */
export function recoveryHeader(meta: RecoveryMeta): string {
  return JSON.stringify(meta, (_key, value: unknown) =>
    typeof value === 'string' ? wellFormed(value) : value,
  ).replace(/[^\x20-\x7e]/g, (c) => '\\u' + c.charCodeAt(0).toString(16).padStart(4, '0'));
}

/** `text` with every lone surrogate replaced by U+FFFD (what `String.toWellFormed` does). */
export function wellFormed(text: string): string {
  if (!/[\ud800-\udfff]/.test(text)) return text;
  let out = '';
  // Iterating by code point yields a surrogate pair as one two-unit string and a lone
  // surrogate as a one-unit string, which is exactly the distinction needed.
  for (const unit of text) {
    const code = unit.charCodeAt(0);
    out += unit.length === 1 && code >= 0xd800 && code <= 0xdfff ? '\ufffd' : unit;
  }
  return out;
}

/**
 * Writes one snapshot: `textLF` as the raw body, `meta` in the header.
 *
 * Raw rather than an argument because the text is a whole program — up to 64 MiB —
 * and the argument path would JSON-escape and re-parse every byte of it on a timer
 * (F30). Rust writes `<data>/recovery/<session>/<key>.{txt,json}` atomically.
 */
export function recoveryPut(meta: RecoveryMeta, textLF: string): Promise<void> {
  return invoke<void>('recovery_put', new TextEncoder().encode(textLF), {
    headers: { [RECOVERY_HEADER]: recoveryHeader(meta) },
  });
}

/** Forgets one snapshot of the current session: the document was saved or closed. */
export function recoveryDrop(key: string): Promise<void> {
  return invoke<void>('recovery_drop', { key });
}

/**
 * Empties the current session's folder. Called from `files.onWillQuit`, **after** the
 * user's quit decision — never on exit, because a Windows logoff also ends there and
 * a logoff is exactly what the snapshots are for (F29, AD-21).
 */
export function recoveryClearCurrent(): Promise<void> {
  return invoke<void>('recovery_clear_current');
}

/**
 * The snapshots of sessions that are no longer alive, newest first. The current
 * session is never in it, so a second running gEdit is never offered as a crash.
 */
export function recoveryList(): Promise<RecoveryEntry[]> {
  return invoke<RecoveryEntry[]>('recovery_list');
}

/** The text of one snapshot, as raw bytes (UTF-8). */
export async function recoveryRead(session: string, key: string): Promise<string> {
  const bytes = await invoke<ArrayBuffer>('recovery_read', { session, key });
  return new TextDecoder().decode(bytes);
}

/** Removes a whole leftover session ("Discard" in the restore dialog). */
export function recoveryDiscard(session: string): Promise<void> {
  return invoke<void>('recovery_discard', { session });
}

/**
 * Removes one snapshot of a leftover session, which is what a restore does for each
 * snapshot it has opened. The snapshots beside it stay. Rejects for the running session.
 */
export function recoveryDiscardEntry(session: string, key: string): Promise<void> {
  return invoke<void>('recovery_discard_entry', { session, key });
}

// ---------------------------------------------------------------------------
// M12: the sibling lookup (src-tauri/src/channels.rs; plan §7.10, §4, AD-32)
//
// `path` is the open document's own path, which the fs scope must already allow; each
// name is a plain file name resolved against that path's PARENT. The answer is metadata
// only — nothing is read, nothing is listed, nothing is granted (standing rule 14). A
// sibling is opened by the user, through the dialog (P1 F3) or a drop.
// ---------------------------------------------------------------------------

/** One sibling's answer. `error` (§7.16 #152): why this name was refused; then `exists` is false. */
export interface SiblingInfo {
  name: string;
  exists: boolean;
  bytes: number;
  /** ms since the epoch; null when unknown. */
  modified: number | null;
  error: string | null;
}

/**
 * Whether the files `names` exist next to `path`. Rejects when `path` is not in the fs
 * scope or when more than 32 names are asked; a single bad name is answered on its own.
 */
export function channelSiblings(path: string, names: string[]): Promise<SiblingInfo[]> {
  return invoke<SiblingInfo[]>('channel_siblings', { path, names });
}

// ---------------------------------------------------------------------------
// M13: the user's own profiles and code files (src-tauri/src/userfiles.rs; plan §7.10, §4, AD-29)
//
// Two fixed folders, `<config>/profiles` and `<config>/codes`, addressed by `kind` and a plain
// name (`^[a-z0-9][a-z0-9._-]{0,63}\.json$`), never by a path the webview makes up. Rust
// lists and reads them (≤ 64 files, ≤ 1 MiB each, no link followed); a file is granted to
// the fs scope only when the user creates it, opens it or imports it, so it can be opened
// as a document. Implemented by WP13.1.
// ---------------------------------------------------------------------------

/** Which of the two folders. */
export type UserFileKind = 'profiles' | 'codes';

/** One file of a folder: its text, or why it could not be read (`text` is then null). */
export interface UserFile {
  name: string;
  text: string | null;
  error: string | null;
}

/** Every `.json` file of the folder, by name; never more than 64. */
export function userFilesList(kind: UserFileKind): Promise<UserFile[]> {
  return invoke<UserFile[]>('user_files_list', { kind });
}

/**
 * Writes a new file (`text` must be one JSON object), atomically; refuses a name that is
 * taken. Answers the absolute path, already granted, so the caller can open it.
 */
export function userFileCreate(kind: UserFileKind, name: string, text: string): Promise<string> {
  return invoke<string>('user_file_create', { kind, name, text });
}

/** The absolute path of an existing file, granted, for Open and Export. */
export function userFilePath(kind: UserFileKind, name: string): Promise<string> {
  return invoke<string>('user_file_path', { kind, name });
}

/**
 * Copies `src` (a file the user picked in the open dialog) into the folder under its own
 * name; refuses a name that is taken and anything that is not one JSON object. Answers the
 * name it got.
 */
export function userFileImport(kind: UserFileKind, src: string): Promise<string> {
  return invoke<string>('user_file_import', { kind, src });
}

/** Removes one file of the folder (the Profiles page asks first). */
export function userFileDelete(kind: UserFileKind, name: string): Promise<void> {
  return invoke<void>('user_file_delete', { kind, name });
}

// ---------------------------------------------------------------------------
// M4: scripting (src-tauri/src/scripts/*)
//
// The webview sends a script **id** and never a path, never an interpreter and never a
// folder (plan §3, AD-13). Rust resolves the id against the three known roots, refuses
// `..`, separators and anything that canonicalizes out of its root, and reads the
// interpreter and the folder list from `settings.json` itself. That is what replaced the
// v1 `run_python_script(folder, name)` surface, removed at I5 (plan D14).
//
// Only `scriptNew`, `scriptCopyToUser`, `scriptSourcePath` and `scriptDemosInstall` write or
// widen the fs scope, and only for a file the user may edit; a `bundled:` id is refused (the
// built-in commands run in Rust and have no script file).
//
// What the id grammar buys is **which file** runs: no path traversal, no editing of a
// package script in place, one source of truth for the interpreter and a bounded deadline. It says
// nothing about what is *in* that file — `scriptNew` hands back a writable path in the
// user folder on purpose, and that path runs by id. A script is an ordinary program with
// the user's rights (`src-tauri/src/scripts/mod.rs` spells this out; G8 M4 corrected the
// stronger claim that used to stand here).
// ---------------------------------------------------------------------------

/** Where a script wants its stdin from. */
export type ScriptInputMode = 'selection-or-document' | 'selection' | 'document' | 'none';

/** What the app does with a script's stdout. */
export type ScriptOutputMode = 'panel' | 'replace' | 'new-document' | 'report';

/** Which documents the context carries. P1 only supports `active`. */
export type ScriptDocumentsMode = 'active' | 'all-open' | 'pick';

/**
 * A script's `# /// gedit` TOML header, as Rust parsed it.
 *
 * `name`, `description` and every parameter `label` are **data and stay untranslated**
 * (AD-14). `warnings` are unknown fields and downgraded values; they do not stop the
 * script from running, unlike `ScriptEntry.headerError`.
 */
export interface ScriptMeta {
  name: string;
  description: string;
  /** null means "offered for every profile". */
  profiles: string[] | null;
  input: ScriptInputMode;
  output: ScriptOutputMode;
  /** Seconds; null falls back to `scripts.timeoutSeconds`. */
  timeout: number | null;
  /** stdout is `{ text, message, findings }` rather than plain text. */
  envelope: boolean;
  documents: ScriptDocumentsMode;
  /**
   * Rendered by `modals.form()` exactly like a transform's options; a parameter may carry the
   * `prefill` of plan §6.4 rule 5 (`FieldSpec.prefill`, checked by `meta.rs`).
   */
  params: FieldSpec[];
  warnings: string[];
}

/** One discovered script. */
export interface ScriptEntry {
  /** `bundled:x.py`, `user:grp/x.py`, `extra0:x.py`. The only thing that goes back to Rust. */
  id: string;
  /** `bundled`, `user` or `extra<N>`. */
  root: string;
  /** The one subfolder level, when the script sits in one; it becomes a menu group. */
  group: string | null;
  fileName: string;
  /** null when the file has no header: the script runs in v1 (panel) mode. */
  meta: ScriptMeta | null;
  /** A header that is there but unusable. English detail text (AD-14). */
  headerError: string | null;
  /**
   * A script of a later root has the same file name and wins. Only among the user's own
   * roots and the packages: a built-in command (`bundled:`) is never shadowed.
   */
  shadowed: boolean;
  /** False for `bundled:` and package scripts; a package script can be copied to the user folder. */
  editable: boolean;
  /**
   * gEdit runs this command itself (the `bundled:` entries): it is not a script file, needs no
   * Python, so a run does not ask for one, and it can be neither copied nor opened as source.
   * Absent means false.
   */
  builtIn?: boolean;
}

/** One script folder, for the settings UI and the empty-state hint. */
export interface FolderInfo {
  root: string;
  path: string;
  exists: boolean;
}

export interface ScriptList {
  scripts: ScriptEntry[];
  folders: FolderInfo[];
}

/** What `scriptRun` is asked to do. */
export interface RunRequest {
  /** The webview's id for this run; `scriptCancel` uses it. */
  runId: string;
  scriptId: string;
  /** The text for stdin, LF-joined. */
  stdin: string;
  /**
   * `ScriptContextV2` (plan §7.5). `scriptRun` sends it as JSON text: a built-in command reads
   * that text unchanged, and Rust writes a user script's `GEDIT_CONTEXT` file from it.
   */
  context: unknown;
  /** Overrides the header's `timeout` and `scripts.timeoutSeconds`. */
  timeoutSecs: number | null;
  /**
   * The `input` and `output` modes the webview based this run on (its last scan). Rust
   * compares them with the header on disk and refuses with `HEADER_CHANGED_PREFIX` when
   * the script was edited since, so a run never uses the old modes with the new code.
   * Optional: left out, nothing is compared.
   */
  input?: ScriptInputMode;
  output?: ScriptOutputMode;
}

/**
 * What `scriptRun` rejects with, as its first characters, when the script's header was
 * edited after the last scan. The webview rescans and runs again (`app/scripts.ts`).
 */
export const HEADER_CHANGED_PREFIX = 'header-changed:';

/** Whether a `scriptRun` rejection is the "header was edited" refusal. */
export function isHeaderChanged(err: unknown): boolean {
  const text = typeof err === 'string' ? err : err instanceof Error ? err.message : '';
  return text.startsWith(HEADER_CHANGED_PREFIX);
}

/** The outcome of one run. A run that never started rejects instead. */
export interface RunResult {
  /** null when the process was killed by a signal. */
  exitCode: number | null;
  /** Exit code 0, and neither timed out nor cancelled. */
  success: boolean;
  stdout: string;
  stderr: string;
  timedOut: boolean;
  cancelled: boolean;
  /**
   * stdout hit the runner's 64 MiB cap, or was still being read when the runner stopped
   * waiting (something the script started holds the pipe); what is missing was dropped.
   */
  stdoutTruncated: boolean;
  /** The same for stderr and its 1 MiB cap. */
  stderrTruncated: boolean;
  durationMs: number;
  /** The interpreter that ran it, for the output panel's header line. */
  interpreter: string;
}

/** The Python probe. `message` is English detail shown under a translated summary. */
export interface PythonStatus {
  ok: boolean;
  interpreter: string | null;
  version: string | null;
  message: string | null;
}

/** Every script in every root, with its header already parsed. */
export function scriptsList(): Promise<ScriptList> {
  return invoke<ScriptList>('scripts_list');
}

/**
 * Runs a script and answers with everything the output panel needs. It rejects only when
 * nothing ran (no such id, no interpreter); a script that exited non-zero is a resolved
 * `RunResult` with `success: false`.
 */
export function scriptRun(req: RunRequest): Promise<RunResult> {
  return invoke<RunResult>('script_run', { req: { ...req, context: contextText(req.context) } });
}

/**
 * The context as JSON text. Tauri's IPC reads an object argument into a Rust map that sorts
 * its keys; a string comes through unchanged, so a built-in command and the Backplot read the
 * keys in this order (`ContextText` in `src-tauri/src/scripts/context.rs`). A user script
 * still gets its context file with sorted keys.
 */
function contextText(context: unknown): string {
  return JSON.stringify(context ?? null);
}

/** Asks a run to stop. False when it had already finished. */
export function scriptCancel(runId: string): Promise<boolean> {
  return invoke<boolean>('script_cancel', { runId });
}

/** Whether there is a usable Python (3.9 or newer), and which one. Never rejects. */
export function pythonCheck(): Promise<PythonStatus> {
  return invoke<PythonStatus>('python_check');
}

/**
 * Creates `<config>/scripts/<name>.py` from the commented template, grants that one file
 * and returns its path, so it can be opened as a document.
 */
export function scriptNew(name: string): Promise<string> {
  return invoke<string>('script_new', { name });
}

/**
 * Copies a package script into the user folder (where it shadows the original) and grants the
 * copy. A `bundled:` id is refused: a built-in command has no script file to copy.
 */
export function scriptCopyToUser(scriptId: string): Promise<string> {
  return invoke<string>('script_copy_to_user', { scriptId });
}

/** The granted path behind an id, for editing. A `bundled:` id is refused (no script file). */
export function scriptSourcePath(scriptId: string): Promise<string> {
  return invoke<string>('script_source_path', { scriptId });
}

/** What `scriptDemosInstall` did: file names, `folder` is the `demos` subfolder. */
export interface DemoInstall {
  folder: string;
  written: string[];
  /** Left alone because a file of that name already exists. */
  skipped: string[];
}

/**
 * Writes the demo scripts and a README into `<root folder>/demos` without overwriting a file.
 * `root` names an editable script root: `user` or `extra<N>` (N is the index in
 * `scripts.folders`). Rejects with an English message.
 */
export function scriptDemosInstall(root: string): Promise<DemoInstall> {
  return invoke<DemoInstall>('script_demos_install', { root });
}

// ---------------------------------------------------------------------------
// P4g: keys, packages and the configuration zip (Phase 4 plan §6.9)
//
// Written by the P4g prelude. `keybindings_*` (src-tauri/src/keybindings.rs, P4.34): the file
// `<config>/keybindings.json`, loaded and saved whole, never by path. `packages_list` and
// `package_files_list` (src-tauri/src/packages.rs, P4.35): the folders under `<config>/packages`.
// `config_export`, `config_import_preview` and `config_import_apply` (src-tauri/src/configzip.rs,
// P4.36): the paths are files the user picked in the save or open dialog, and the fs scope has
// to allow them; nothing is granted by any of them.
// ---------------------------------------------------------------------------

/** What `keybindings_load` answers. `keybindings` is `{}` for a missing or unusable file. */
export interface KeybindingsLoad {
  keybindings: Record<string, unknown>;
  /** English detail for a file that could not be used (AD-14). */
  error: string | null;
  /** Written by a newer gEdit: read, never overwritten. */
  readOnly: boolean;
}

/** Reads `<config>/keybindings.json` (the whole object, `$version` included). */
export function keybindingsLoad(): Promise<KeybindingsLoad> {
  return invoke<KeybindingsLoad>('keybindings_load');
}

/**
 * Replaces `<config>/keybindings.json` with `keybindings` (an object of at most 1 MiB whose
 * `bindings` member is an object of at most 1000 entries), atomically; rejects when the file on
 * disk is from a newer gEdit. An unusable previous file is kept as `keybindings.json.bak`.
 */
export function keybindingsSave(keybindings: Record<string, unknown>): Promise<void> {
  return invoke<void>('keybindings_save', { keybindings });
}

/** One script package folder, enabled or not. */
export interface PackageInfo {
  /** The folder name: the identity of the package and what `packages.disabled` lists. */
  name: string;
  /** The display name from `package.json`, or the folder name. */
  title: string;
  version: string;
  description: string;
  enabled: boolean;
  scripts: number;
  profiles: number;
  codes: number;
  /** Why the folder is not a usable package; nothing of it loads then. */
  error: string | null;
  /** Problems with `package.json` (the package still loads). */
  problems: string[];
}

/** Every package folder, by name. */
export interface PackageList {
  /** `<config>/packages`, to show where a package folder goes. */
  folder: string;
  packages: PackageInfo[];
  problems: string[];
}

/** One profile or code file of an enabled package; `text` is null when it could not be read. */
export interface PackageFile {
  package: string;
  name: string;
  text: string | null;
  error: string | null;
}

/** The package folders with their manifests and counts (Packages page). */
export function packagesList(): Promise<PackageList> {
  return invoke<PackageList>('packages_list');
}

/** The profile or code files of the enabled packages, read under the user-file limits. */
export function packageFilesList(kind: UserFileKind): Promise<PackageFile[]> {
  return invoke<PackageFile[]>('package_files_list', { kind });
}

/** Why an archive or one entry is refused; the ids of `configuration.refusal.<id>` messages. */
export type ConfigRefusalReason =
  | 'not-zip'
  | 'archive-too-big'
  | 'too-many-entries'
  | 'name-encoding'
  | 'name-too-long'
  | 'too-deep'
  | 'absolute'
  | 'backslash'
  | 'colon'
  | 'control'
  | 'parent-dir'
  | 'empty-segment'
  | 'bad-segment'
  | 'duplicate'
  | 'link'
  | 'special-file'
  | 'encrypted'
  | 'method'
  | 'too-big'
  | 'total-too-big'
  | 'ratio'
  | 'inconsistent'
  | 'corrupt'
  | 'no-manifest'
  | 'bad-manifest'
  | 'newer-format'
  | 'more';

export interface ConfigRefusal {
  /** The entry; empty for the archive as a whole. */
  path: string;
  reason: ConfigRefusalReason;
}

/** What an import does to a file. */
export type ConfigFileAction = 'new' | 'replace' | 'same';

/** One line inside a file: a settings key, a machine or a material, as text. */
export interface ConfigImportItem {
  label: string;
  from: string | null;
  to: string | null;
}

export interface ConfigImportFile {
  /** The entry name, which is also the path below the configuration folder. */
  path: string;
  action: ConfigFileAction;
  bytes: number;
  items: ConfigImportItem[];
  notes: string[];
}

/** `settings`, `keys`, `machines`, `materials`, `profiles`, `codes`, `scripts` or `package:<name>`. */
export interface ConfigImportGroup {
  id: string;
  /** Holds a script: the import needs the user's trust. */
  runnable: boolean;
  files: ConfigImportFile[];
}

/** The answer of `config_import_preview`. Nothing was written. */
export interface ConfigImportPreview {
  /** False when the archive is refused as a whole. */
  ok: boolean;
  fingerprint: string;
  manifest: { appVersion: string; created: string; platform: string };
  groups: ConfigImportGroup[];
  /** `"<path>: <reason>"`, at most 50. */
  ignored: string[];
  ignoredCount: number;
  refusals: ConfigRefusal[];
  needsTrust: boolean;
  /** Settings keys the zip holds and the import never takes (the interpreter and extra script folders). */
  keptSettings: string[];
}

export interface ConfigImportResult {
  written: number;
  unchanged: number;
  /** The backup zip's file name in the data folder, or null when nothing was replaced. */
  backup: string | null;
}

export interface ConfigExportResult {
  files: number;
  bytes: number;
  skipped: { path: string; reason: string }[];
}

/** Writes the configuration zip to `dest`, a path the user picked in the save dialog. */
export function configExport(dest: string): Promise<ConfigExportResult> {
  return invoke<ConfigExportResult>('config_export', { dest });
}

/** Step 1 of an import: what the zip at `src` would do. Writes nothing. */
export function configImportPreview(src: string): Promise<ConfigImportPreview> {
  return invoke<ConfigImportPreview>('config_import_preview', { src });
}

/**
 * Step 2: applies the ticked `groups` of the zip at `src` whose preview had `fingerprint`.
 * `acceptScripts` is the user's trust, required when a ticked group is runnable. Writes a backup
 * zip of everything it replaces first.
 */
export function configImportApply(
  src: string,
  fingerprint: string,
  groups: string[],
  acceptScripts: boolean,
): Promise<ConfigImportResult> {
  return invoke<ConfigImportResult>('config_import_apply', { src, fingerprint, groups, acceptScripts });
}

// ---------------------------------------------------------------------------
// P4f: folders and files from the system (src-tauri/src/{folders,open_requests}.rs; plan
// section 6.8, AD-53, AD-54). Written by the P4f prelude; the folder commands are built (P4.27), the
// open requests follow with P4.29. The limits below are the Rust constants (a test holds them equal
// to the plan). Every refusal is a fixed English sentence from a closed list in `folders.rs`: show it
// as it is, and never build a decision on its text.
// ---------------------------------------------------------------------------

/** The limits of `folder_search` and `folder_siblings` (`src-tauri/src/folders.rs`). */
export const FOLDER_LIMITS = {
  maxPathChars: 4096,
  maxDepth: 16,
  maxEntries: 200_000,
  maxDirEntries: 50_000,
  maxFilesRead: 20_000,
  maxFileBytes: 16 * 1024 * 1024,
  maxTotalBytes: 1024 * 1024 * 1024,
  maxSentBytes: 256 * 1024 * 1024,
  maxSeconds: 600,
  binaryProbeBytes: 8192,
  maxPatterns: 16,
  maxPatternChars: 128,
  maxContainsBytes: 256,
  maxListedNames: 20,
  maxSiblingNames: 5_000,
  minSiblingLiterals: 2,
} as const;

/** `contains` of a request: a text every matching line holds verbatim (ASCII, 1 to 256 bytes). */
export interface FolderContains {
  text: string;
  caseSensitive: boolean;
}

export interface FolderSearchRequest {
  /** `^[a-z0-9-]{1,64}$`. */
  id: string;
  /** An absolute folder the user picked or dropped. */
  root: string;
  recursive: boolean;
  namePatterns: string[];
  /** Milliseconds since the epoch; `after` inclusive, `before` exclusive. */
  modifiedAfter: number | null;
  modifiedBefore: number | null;
  contains: FolderContains | null;
}

/** A message of the stream that is JSON; a `file` message is followed by one raw message of `bytes` bytes. */
export type FolderEvent =
  | { kind: 'file'; index: number; path: string; rel: string; bytes: number; mtimeMs: number | null }
  | { kind: 'progress'; entriesSeen: number; filesRead: number };

export type FolderStop = 'cancelled' | 'entries' | 'files' | 'bytes' | 'time';

export interface FolderSkipped {
  binary: number;
  tooLarge: number;
  unreadable: number;
  links: number;
  /** Windows: cloud files whose content is not on this computer; not opened. */
  online: number;
  hidden: number;
  tooDeep: number;
  bigFolders: number;
}

export interface FolderSummary {
  entriesSeen: number;
  filesRead: number;
  filesSent: number;
  bytesRead: number;
  skipped: FolderSkipped;
  stoppedBy: FolderStop | null;
  tooLargeNames: string[];
}

/** What the webview gets of one file: the metadata and its bytes. */
export interface FolderFile {
  index: number;
  path: string;
  rel: string;
  bytes: number;
  mtimeMs: number | null;
  data: Uint8Array;
}

/**
 * Walks `req.root` and calls `onFile` for every file that passed the checks, in order. The
 * promise ends with the summary; `onProgress` is told every 250 ms. A `file` JSON message and the
 * raw message after it are paired here, so a caller never sees half a file. Rejects when the
 * request is refused (the root is not allowed, a limit of the request, a search is running). A search
 * that is cancelled answers at once with `stoppedBy: 'cancelled'`, even when the walk is stuck on a
 * share that does not answer; `folderSearchCancel` is how a caller stops one.
 */
export async function folderSearch(
  req: FolderSearchRequest,
  onFile: (file: FolderFile) => void,
  onProgress?: (entriesSeen: number, filesRead: number) => void,
): Promise<FolderSummary> {
  const channel = new Channel<ArrayBuffer | FolderEvent>();
  let waiting: Extract<FolderEvent, { kind: 'file' }> | null = null;
  let delivered = 0;
  channel.onmessage = (message) => {
    if (message instanceof ArrayBuffer) {
      if (waiting === null) return;
      const meta = waiting;
      waiting = null;
      delivered += 1;
      onFile({ index: meta.index, path: meta.path, rel: meta.rel, bytes: meta.bytes, mtimeMs: meta.mtimeMs, data: new Uint8Array(message) });
    } else if (message.kind === 'file') {
      waiting = message;
    } else {
      onProgress?.(message.entriesSeen, message.filesRead);
    }
  };
  const summary = await invoke<FolderSummary>('folder_search', { req, onEvent: channel });
  // The channel's messages and the command's answer travel separately, so the last files can arrive
  // after the summary. A caller must not see the summary first: wait (bounded) until every file the
  // summary counts has been handed over.
  const expected = summary.filesSent ?? 0;
  const until = Date.now() + FOLDER_DRAIN_MS;
  while (delivered < expected && Date.now() < until) await new Promise((resolve) => setTimeout(resolve, 5));
  return summary;
}

/** How long `folderSearch` waits for files still on their way after the summary arrived. */
const FOLDER_DRAIN_MS = 10_000;

/** Stops the search `id`; answers whether one with that id was running. */
export function folderSearchCancel(id: string): Promise<boolean> {
  return invoke<boolean>('folder_search_cancel', { id });
}

export interface FolderSiblings {
  names: string[];
  truncated: boolean;
  unavailable: boolean;
}

/**
 * The plain file names in the folder of the open document `path` that fit `pattern` (`*` and `?`,
 * at least two literal characters). Names only. Rejects when `path` is not in the fs scope.
 */
export function folderSiblings(path: string, pattern: string): Promise<FolderSiblings> {
  return invoke<FolderSiblings>('folder_siblings', { path, pattern });
}

/** Grants the one file `path` found below `root`, so it can be opened. Rejects for anything else. */
export function folderGrant(root: string, path: string): Promise<void> {
  return invoke<void>('folder_grant', { root, path });
}

/** What `open_requests_ready` answers: paths that waited, and how many were dropped on the way. */
export interface OpenRequestsReady {
  paths: string[];
  dropped: number;
  /** Arguments of the hand-overs that were not paths of existing files. */
  refused: number;
}

/** The event the backend emits for a file the system asks us to open: payload `{ paths: string[]; refused: number }`. */
export const OPEN_REQUESTS_EVENT = 'gedit-open-requests';

/** Call once, **after** the listener for `OPEN_REQUESTS_EVENT` is registered. */
export function openRequestsReady(): Promise<OpenRequestsReady> {
  return invoke<OpenRequestsReady>('open_requests_ready');
}

/**
 * The backplot of a whole document (`src-tauri/src/backplot.rs`, the geometry is
 * `gedit_nc::backplot`): `context` is the script context of the document (`buildContext`, the
 * whole document as the input), `text` the document's text, LF-joined. Answers the backplot's
 * JSON text, which `parseBackplot` (`core/backplot`) checks. Rejects with a refusal in plain
 * words (no profile, a profile that does not compile, no code database), which the panel shows.
 */
export function backplotCompute(context: unknown, text: string): Promise<string> {
  return invoke<string>('backplot_compute', { context: contextText(context), text });
}
