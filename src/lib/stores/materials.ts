// The materials table: `<config>/materials.json`, one specific cutting force per material
// (docs/planning/calculator.md, "The materials table"). Owner: Materials. The rules of a row and
// of the file are `core/calculator/materials.ts`; Rust reads and writes the file
// (`src-tauri/src/materials.rs`).
//
// The file is read when the picker or the page is first shown, not at startup. Two rules:
//
//  1. **Every change reads the file again first** and changes what it finds there, so a hand edit
//     made in between is never written over with an older copy, and broken rows stay.
//  2. **While the file cannot be used, nothing is written** (`blocked`). The page then offers to
//     open it, or to put it aside and start again with the starter list.
//
// While there is no file, the starter list is what is shown; the first change writes it.

import { derived, get as read, writable, type Readable } from 'svelte/store';
import {
  cleanRow,
  copyName,
  freeMaterialId,
  idsInFile,
  MAX_MATERIALS,
  draftErrors,
  draftOfRow,
  parseMaterialsFile,
  sameMaterial,
  starterFile,
  withRowAdded,
  withRowChanged,
  withRowRemoved,
  type ParsedMaterials,
} from '$lib/core/calculator/materials';
import type { MaterialRow, MaterialsService, MaterialsState } from '$lib/core/calculator/types';
import {
  materialsLoad,
  materialsOpenFile,
  materialsReplace,
  materialsSave,
  type MaterialsLoad,
} from '$lib/platform/commands';
import { docs } from '$lib/stores/documents';
import { uiState } from '$lib/stores/uiState';
import { t } from '$lib/i18n';
import { isTauriRuntime } from '$lib/utils/platform';
import type { DocId } from '$lib/app/types';

/** Under which name `state.json` keeps the material picked last. */
export const LAST_MATERIAL_KEY = 'calculator.material';

/** What the store adds to the contract, for the settings page and the contribution. */
export interface MaterialsStore extends MaterialsService {
  /** What the page shows besides the rows. */
  readonly info: Readable<{ newer: boolean; source: string | null }>;
  /** Opens `materials.json` as a document; a file that does not exist yet is written first. */
  openFile(): Promise<void>;
  /** Puts an unusable file aside as a backup, so the starter list is back; answers the backup's name. */
  startAgain(): Promise<string | null>;
  /** Whether the document is the materials file (a save of it reloads the table). */
  isMaterialsDocument(id: DocId): boolean;
}

export interface MaterialsStoreDeps {
  load(): Promise<MaterialsLoad>;
  save(file: Record<string, unknown>): Promise<void>;
  replace(): Promise<string | null>;
  /** Grants the file and answers its path. */
  grantFile(): Promise<string>;
  open(paths: string[]): Promise<unknown>;
  docByPath(path: string): DocId | undefined;
  last: { read(): string | null; write(id: string): void };
}

/** English detail for anything thrown across the IPC boundary. */
function detailOf(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

/** The table as one reading of the file gives it. */
interface Reading extends ParsedMaterials {
  /** The file as it was read, or the starter list while there is none. */
  file: Record<string, unknown>;
  blocked: string | null;
}

export function createMaterialsStore(deps: MaterialsStoreDeps): MaterialsStore {
  const state = writable<MaterialsState>({ loaded: false, rows: [], problems: [], blocked: null });
  const info = writable<{ newer: boolean; source: string | null }>({ newer: false, source: null });
  const lastId = writable<string | null>(null);
  let path: string | null = null;
  let first: Promise<void> | null = null;
  let queue: Promise<unknown> = Promise.resolve();

  /** One at a time: two quick changes must not read the same file and drop each other. */
  function serial<T>(job: () => Promise<T>): Promise<T> {
    const next = queue.then(job);
    queue = next.catch(() => undefined);
    return next;
  }

  function publish(reading: Reading): void {
    state.set({ loaded: true, rows: reading.rows, problems: reading.problems, blocked: reading.blocked });
    info.set({ newer: reading.newer, source: reading.source });
  }

  async function readFile(): Promise<Reading> {
    let loaded: MaterialsLoad;
    try {
      loaded = await deps.load();
    } catch (err) {
      return unusable(detailOf(err));
    }
    path = loaded.path === '' ? path : loaded.path;
    const file = loaded.missing ? starterFile() : loaded.materials;
    const parsed = parseMaterialsFile(file, t);
    // Rust reports a newer `$version` as an error **and** hands over the contents: the rows are
    // usable, only the file may not be written. Any other error means the file is unusable.
    if (parsed.error !== null) return unusable(parsed.error);
    if (loaded.error !== null && !parsed.newer) return unusable(loaded.error);
    return { ...parsed, file, blocked: parsed.newer ? (loaded.error ?? t('materials.newer')) : null };
  }

  function unusable(detail: string): Reading {
    return {
      rows: [],
      problems: [],
      positions: new Map(),
      error: detail,
      newer: false,
      source: null,
      file: {},
      blocked: detail,
    };
  }

  /** Reads, publishes and remembers the material picked last. Never rejects. */
  async function refresh(): Promise<void> {
    const reading = await readFile();
    lastId.set(deps.last.read());
    publish(reading);
  }

  /**
   * Reads the file again, lets `edit` make the next one of it, writes that, and publishes it.
   * `edit` answers null when there is nothing to write.
   */
  function change<T>(edit: (reading: Reading) => { next: Record<string, unknown> | null; answer: T }): Promise<T> {
    return serial(async () => {
      const reading = await readFile();
      if (reading.blocked !== null) {
        publish(reading);
        throw new Error(reading.blocked);
      }
      let outcome: { next: Record<string, unknown> | null; answer: T };
      try {
        outcome = edit(reading);
      } catch (err) {
        // The file is not what the caller saw: show what it is now.
        publish(reading);
        throw err;
      }
      if (outcome.next === null) {
        publish(reading);
        return outcome.answer;
      }
      await deps.save(outcome.next);
      const parsed = parseMaterialsFile(outcome.next, t);
      publish({ ...parsed, file: outcome.next, blocked: null });
      return outcome.answer;
    });
  }

  /** The row `id` and its place in the file. */
  function find(reading: Reading, id: string): { row: MaterialRow; index: number } {
    const row = reading.rows.find((entry) => entry.id === id);
    const index = reading.positions.get(id);
    if (row === undefined || index === undefined) throw new Error(t('materials.gone'));
    return { row, index };
  }

  /** A row that would be listed as broken on the next reading is not written. */
  function check(reading: Reading, row: MaterialRow): void {
    const others = reading.rows.filter((entry) => entry.id !== row.id);
    const error = Object.values(draftErrors(draftOfRow(row), others))[0];
    if (error !== undefined) throw new Error(t(error.key, error.params));
  }

  function append(reading: Reading, row: Omit<MaterialRow, 'id'>): { next: Record<string, unknown>; answer: string } {
    if (reading.rows.length >= MAX_MATERIALS) throw new Error(t('materials.problem.tooMany', { max: MAX_MATERIALS }));
    const added = cleanRow({ ...row, id: freeMaterialId(row.name, idsInFile(reading.file)) });
    check(reading, added);
    return { next: withRowAdded(reading.file, added), answer: added.id };
  }

  const last = derived([state, lastId], ([s, id]) => s.rows.find((row) => row.id === id) ?? null);

  function load(): Promise<void> {
    first ??= serial(refresh);
    return first;
  }

  return {
    state: { subscribe: state.subscribe },
    info: { subscribe: info.subscribe },
    last,
    load,
    reload() {
      const next = serial(refresh);
      first ??= next;
      return next;
    },
    get: (id) => read(state).rows.find((row) => row.id === id),
    add: (row) => change((reading) => append(reading, row)),
    update: (id, patch) =>
      change((reading) => {
        const { row, index } = find(reading, id);
        const next = cleanRow({ ...row, ...patch, id });
        // Nothing new: the file is left alone, and the *verify* mark with it.
        if (sameMaterial(row, next)) return { next: null, answer: undefined };
        delete next.verify;
        check(reading, next);
        return { next: withRowChanged(reading.file, index, next), answer: undefined };
      }),
    duplicate: (id) =>
      change((reading) => {
        const { row } = find(reading, id);
        const { id: _id, ...copy } = row;
        return append(reading, { ...copy, name: copyName(row.name, reading.rows) });
      }),
    remove: (id) =>
      change((reading) => ({ next: withRowRemoved(reading.file, find(reading, id).index), answer: undefined })),
    confirm: (id) =>
      change((reading) => {
        const { row, index } = find(reading, id);
        if (row.verify !== true) return { next: null, answer: undefined };
        const { verify: _verify, ...checked } = row;
        return { next: withRowChanged(reading.file, index, checked), answer: undefined };
      }),
    pick(id) {
      lastId.set(id);
      deps.last.write(id);
    },
    async openFile() {
      await serial(async () => {
        const loaded = await deps.load();
        // Opening must give a file to edit, and an empty one would replace the starter list.
        if (loaded.missing) await deps.save(starterFile());
      });
      path = await deps.grantFile();
      await deps.open([path]);
    },
    startAgain() {
      return serial(async () => {
        const backup = await deps.replace();
        await refresh();
        return backup;
      });
    },
    isMaterialsDocument(id) {
      return path !== null && deps.docByPath(path) === id;
    },
  };
}

// ---------------------------------------------------------------------------
// The application's own
// ---------------------------------------------------------------------------

/** A plain browser build has no file: the table lives as long as the page. */
function memoryFile(): Pick<MaterialsStoreDeps, 'load' | 'save' | 'replace'> {
  let file: Record<string, unknown> | null = null;
  return {
    load: async () => ({ materials: file ?? {}, error: null, missing: file === null, path: '' }),
    save: async (next) => {
      file = next;
    },
    replace: async () => {
      file = null;
      return null;
    },
  };
}

function fileCommands(): Pick<MaterialsStoreDeps, 'load' | 'save' | 'replace'> {
  const memory = memoryFile();
  return {
    load: () => (isTauriRuntime() ? materialsLoad() : memory.load()),
    save: (file) => (isTauriRuntime() ? materialsSave(file) : memory.save(file)),
    replace: () => (isTauriRuntime() ? materialsReplace() : memory.replace()),
  };
}

export const materials: MaterialsStore = createMaterialsStore({
  ...fileCommands(),
  grantFile: materialsOpenFile,
  // Imported lazily: `app/fileOps` pulls in the whole file pipeline, and only this one action needs it.
  open: async (paths) => (await import('$lib/app/fileOps')).files.open(paths),
  docByPath: (path) => docs.byPath(path)?.id,
  last: {
    read: () => {
      const id = uiState.getLastParams(LAST_MATERIAL_KEY)?.id;
      return typeof id === 'string' ? id : null;
    },
    write: (id) => uiState.setLastParams(LAST_MATERIAL_KEY, { id }),
  },
});
