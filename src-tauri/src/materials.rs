//! `<config>/materials.json`: the materials table of the calculator, one specific cutting force
//! per material (`docs/planning/calculator.md`, "The materials table").
//!
//! Like `machines.json` it has a fixed name, a version of its own, and is read and written here
//! only, under the shared rules of [`crate::config`]: a JSON object of at most 1 MiB, written
//! atomically, an unusable previous file kept as `materials.json.bak`, and a file with a newer
//! `$version` read but never written. It is **not** part of `config_load`: the table is not
//! needed before the window is usable, so the webview asks for it when it first shows it.
//!
//! The rows are validated in the webview (`src/lib/core/calculator/materials.ts`), which changes
//! the file as it was read and sends the whole object back, so broken rows and members of a later
//! version survive. [`usable_row`] is the same rule, needed here for one thing: an import of a
//! configuration must not replace a row that works with one that does not.
//!
//! The path goes to the webview only to be compared with the path of a document.
//! [`materials_open_file`] grants that **one** file to the fs scope so the editor can open it, the
//! same deal `machines_open_file` makes.

use std::path::PathBuf;

use serde_json::Value;
use tauri::AppHandle;

use crate::config::{
    as_object, keep_backup, read_json_object_versioned, save_json_object_versioned, JsonFile,
};
use crate::paths::{self, AppDirs};

/// The highest `$version` this build writes. Must match `MATERIALS_VERSION` in
/// `src/lib/core/calculator/types.ts`.
pub const MATERIALS_VERSION: u32 = 1;

/// The limits of a usable row; the same as in `src/lib/core/calculator/materials.ts`.
pub const MAX_ID: usize = 64;
pub const MAX_NAME: usize = 64;
pub const MAX_NOTE: usize = 500;
pub const MIN_KC: f64 = 50.0;
pub const MAX_KC: f64 = 100_000.0;

/// The answer of [`materials_load`].
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialsLoad {
    /// The contents of the file; `{}` when there is none or it cannot be used.
    pub materials: Value,
    /// English detail for a file that could not be used, or that a newer gEdit wrote.
    pub error: Option<String>,
    /// There is no file yet.
    pub missing: bool,
    pub path: String,
}

/// The `id` and the name of a row the table can use, or `None` for a broken one.
pub fn usable_row(row: &Value) -> Option<(&str, &str)> {
    let id = row.get("id")?.as_str()?;
    let mut chars = id.chars();
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    if !chars.next().is_some_and(plain) || !chars.all(|c| plain(c) || c == '-') || id.len() > MAX_ID
    {
        return None;
    }
    let name = row.get("name")?.as_str()?.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return None;
    }
    if let Some(group) = row.get("group") {
        if !matches!(group.as_str(), Some("P" | "M" | "K" | "N" | "S" | "H")) {
            return None;
        }
    }
    let kc = row.get("kc")?.as_f64()?;
    if !(MIN_KC..=MAX_KC).contains(&kc) {
        return None;
    }
    if let Some(note) = row.get("note") {
        if note.as_str()?.chars().count() > MAX_NOTE {
            return None;
        }
    }
    if row.get("verify").is_some_and(|verify| !verify.is_boolean()) {
        return None;
    }
    Some((id, name))
}

fn read(dirs: &AppDirs) -> JsonFile {
    read_json_object_versioned(
        &dirs.materials_file(),
        paths::MATERIALS_FILE_NAME,
        MATERIALS_VERSION,
    )
}

/// The body of [`materials_load`], against a given pair of folders.
pub fn load(dirs: &AppDirs) -> MaterialsLoad {
    let path = dirs.materials_file();
    let file = read(dirs);
    MaterialsLoad {
        missing: file.error.is_none() && !path.exists(),
        materials: Value::Object(file.value),
        error: file.error,
        path: path.to_string_lossy().into_owned(),
    }
}

/// The body of [`materials_save`].
pub fn save(dirs: &AppDirs, materials: Value) -> Result<(), String> {
    let object = as_object(materials, paths::MATERIALS_FILE_NAME)?;
    let current = read(dirs);
    save_json_object_versioned(
        &dirs.materials_file(),
        paths::MATERIALS_FILE_NAME,
        object,
        &current,
        MATERIALS_VERSION,
    )
}

/// The body of [`materials_replace`]: whatever is there is kept beside it and the file goes, so
/// the starter list applies again. Answers the backup's file name, or `None` when there was no
/// file. A file of a newer gEdit, and one that cannot be read, stay where they are.
pub fn replace(dirs: &AppDirs) -> Result<Option<String>, String> {
    let path = dirs.materials_file();
    let name = paths::MATERIALS_FILE_NAME;
    let current = read(dirs);
    if current.read_only || current.unreadable {
        return Err(current
            .error
            .unwrap_or_else(|| format!("{name}: not replaced")));
    }
    if !path.exists() {
        return Ok(None);
    }
    let kept = keep_backup(&path).map_err(|err| {
        format!("{name}: a copy of the old file could not be kept ({err}), so it is not replaced")
    })?;
    std::fs::remove_file(&path).map_err(|err| format!("{name}: {err}"))?;
    Ok(kept.file_name().map(|n| n.to_string_lossy().into_owned()))
}

/// The path of the file, which has to exist: the webview writes the starter list first, so that
/// opening never gives an empty table. The grant is the caller's business.
pub fn existing_file(dirs: &AppDirs) -> Result<PathBuf, String> {
    let path = dirs.materials_file();
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!(
            "{}: there is no such file",
            paths::MATERIALS_FILE_NAME
        ))
    }
}

/// The materials table as it is on disk. A broken file is answered, not refused.
#[tauri::command]
pub fn materials_load(app: AppHandle) -> Result<MaterialsLoad, String> {
    Ok(load(&paths::app_dirs(&app)?))
}

/// Replaces `materials.json` with `materials`, which must be a JSON object.
#[tauri::command]
pub fn materials_save(app: AppHandle, materials: Value) -> Result<(), String> {
    save(&paths::app_dirs(&app)?, materials)
}

/// "Start again with the starter list" on the Materials page.
#[tauri::command]
pub fn materials_replace(app: AppHandle) -> Result<Option<String>, String> {
    replace(&paths::app_dirs(&app)?)
}

/// Grants the materials file to the fs scope and returns its path, so it can be opened as a
/// document. Only this one file is granted, never the folder.
#[tauri::command]
pub fn materials_open_file(app: AppHandle) -> Result<String, String> {
    let path = existing_file(&paths::app_dirs(&app)?)?;
    crate::state::grant_file(&app, &path);
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{bak_path, MAX_FILE_BYTES};
    use crate::source_scan;
    use std::fs;

    fn scratch(name: &str) -> (PathBuf, AppDirs) {
        let root =
            std::env::temp_dir().join(format!("gedit-materials-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dirs = AppDirs {
            config: root.join("config"),
            data: root.join("data"),
        };
        dirs.ensure();
        (root, dirs)
    }

    fn on_disk(dirs: &AppDirs) -> Value {
        serde_json::from_slice(&fs::read(dirs.materials_file()).unwrap()).unwrap()
    }

    fn table() -> Value {
        serde_json::json!({
            "materials": [
                { "id": "a", "name": "1.4301", "group": "M", "kc": 3100, "later": [1] },
                { "id": "b", "name": "broken", "kc": "much" }
            ],
            "alsoLater": true
        })
    }

    /// The webview and Rust have to agree on the file format version and on what a usable row is.
    #[test]
    fn the_version_and_the_limits_match_the_typescript_constants() {
        let types = source_scan::lf(include_str!("../../src/lib/core/calculator/types.ts"));
        assert!(types.contains(&format!(
            "export const MATERIALS_VERSION = {MATERIALS_VERSION};"
        )));
        let rules = source_scan::lf(include_str!("../../src/lib/core/calculator/materials.ts"));
        for line in [
            format!("export const MAX_MATERIAL_ID = {MAX_ID};"),
            format!("export const MAX_MATERIAL_NAME = {MAX_NAME};"),
            format!("export const MAX_MATERIAL_NOTE = {MAX_NOTE};"),
            format!("export const MIN_KC = {MIN_KC};"),
            "export const MAX_KC = 100_000;".to_string(),
        ] {
            assert!(rules.contains(&line), "materials.ts lacks: {line}");
        }
    }

    #[test]
    fn a_usable_row_has_an_id_a_name_and_a_cutting_force_in_range() {
        let good = serde_json::json!({ "id": "a-1", "name": " Steel ", "group": "P", "kc": 2500.5,
            "note": "n", "verify": true });
        assert_eq!(usable_row(&good), Some(("a-1", "Steel")));
        for (member, bad) in [
            ("id", serde_json::json!("-a")),
            ("id", serde_json::json!("A")),
            ("name", serde_json::json!("  ")),
            ("name", serde_json::json!("x".repeat(MAX_NAME + 1))),
            ("group", serde_json::json!("Q")),
            ("kc", serde_json::json!("2500")),
            ("kc", serde_json::json!(0)),
            ("kc", serde_json::json!(2.5)),
            ("kc", serde_json::json!(100_001)),
            ("note", serde_json::json!(5)),
            ("verify", serde_json::json!("yes")),
        ] {
            let mut row = good.clone();
            row[member] = bad.clone();
            assert_eq!(usable_row(&row), None, "{member}: {bad}");
        }
        assert_eq!(usable_row(&serde_json::json!(3)), None);
    }

    #[test]
    fn no_file_is_missing_and_no_error_and_reading_creates_nothing() {
        let (root, dirs) = scratch("missing");
        let loaded = load(&dirs);
        assert!(loaded.missing);
        assert_eq!(loaded.error, None);
        assert_eq!(loaded.materials, serde_json::json!({}));
        assert!(!dirs.materials_file().exists());
        let _ = fs::remove_dir_all(&root);
    }

    /// Broken rows and members this build does not know are the webview's to keep, and Rust
    /// writes exactly what it is sent, with the version stamped.
    #[test]
    fn a_saved_file_comes_back_as_it_was_sent() {
        let (root, dirs) = scratch("round-trip");
        save(&dirs, table()).unwrap();
        let loaded = load(&dirs);
        assert!(!loaded.missing);
        assert_eq!(loaded.error, None);
        assert_eq!(loaded.materials["$version"], Value::from(MATERIALS_VERSION));
        assert_eq!(loaded.materials["materials"], table()["materials"]);
        assert_eq!(loaded.materials["alsoLater"], Value::from(true));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_broken_file_is_answered_with_an_error_and_kept_when_it_is_replaced() {
        let (root, dirs) = scratch("broken");
        let path = dirs.materials_file();
        fs::write(&path, "{ \"materials\": [ broken").unwrap();
        let loaded = load(&dirs);
        assert!(!loaded.missing);
        assert!(loaded.error.unwrap().contains("invalid JSON"));
        assert_eq!(loaded.materials, serde_json::json!({}));

        assert_eq!(
            replace(&dirs).unwrap().as_deref(),
            Some("materials.json.bak")
        );
        assert!(fs::read_to_string(bak_path(&path))
            .unwrap()
            .contains("broken"));
        assert!(load(&dirs).missing);
        assert_eq!(replace(&dirs).unwrap(), None);
        let _ = fs::remove_dir_all(&root);
    }

    /// A save over a file that is no JSON keeps it beside the new one.
    #[test]
    fn a_save_over_an_unusable_file_keeps_it_as_bak() {
        let (root, dirs) = scratch("bak");
        let path = dirs.materials_file();
        fs::write(&path, "not json").unwrap();
        save(&dirs, table()).unwrap();
        assert_eq!(fs::read_to_string(bak_path(&path)).unwrap(), "not json");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_from_a_newer_gedit_is_read_and_never_written_or_replaced() {
        let (root, dirs) = scratch("newer");
        let path = dirs.materials_file();
        let newer = format!(
            "{{\"$version\": {}, \"materials\": [], \"extra\": 1}}",
            MATERIALS_VERSION + 1
        );
        fs::write(&path, &newer).unwrap();

        let loaded = load(&dirs);
        assert_eq!(loaded.materials["extra"], Value::from(1));
        assert!(loaded.error.unwrap().contains("newer gEdit"));
        assert!(save(&dirs, table()).unwrap_err().contains("newer gEdit"));
        assert!(replace(&dirs).unwrap_err().contains("newer gEdit"));
        assert_eq!(fs::read_to_string(&path).unwrap(), newer);
        assert!(!bak_path(&path).exists());
        let _ = fs::remove_dir_all(&root);
    }

    /// Contents nobody has seen are not thrown away: a folder stands in for them.
    #[test]
    fn a_file_that_cannot_be_read_is_not_written_or_removed() {
        let (root, dirs) = scratch("unreadable");
        let path = dirs.materials_file();
        fs::create_dir(&path).unwrap();
        assert!(save(&dirs, table())
            .unwrap_err()
            .contains("not a regular file"));
        assert!(replace(&dirs).is_err());
        assert!(existing_file(&dirs).is_err());
        assert!(path.is_dir());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_payload_that_is_no_object_or_too_big_is_refused_and_the_old_file_stays() {
        let (root, dirs) = scratch("refused");
        save(&dirs, table()).unwrap();
        let before = on_disk(&dirs);
        assert!(save(&dirs, serde_json::json!([1]))
            .unwrap_err()
            .contains("expected a JSON object"));
        let huge = serde_json::json!({ "notes": "y".repeat(MAX_FILE_BYTES) });
        assert!(save(&dirs, huge).unwrap_err().contains("exceed"));
        assert_eq!(on_disk(&dirs), before);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn only_a_file_that_is_there_is_opened() {
        let (root, dirs) = scratch("open");
        assert!(existing_file(&dirs).is_err());
        assert!(!dirs.materials_file().exists());
        save(&dirs, table()).unwrap();
        assert_eq!(existing_file(&dirs).unwrap(), dirs.materials_file());
        let _ = fs::remove_dir_all(&root);
    }

    /// Standing rule (G8): no path crosses the IPC boundary into this module.
    #[test]
    fn no_command_here_takes_a_path_from_the_webview() {
        let source = source_scan::lf(include_str!("materials.rs"));
        for command in [
            "pub fn materials_load(app: AppHandle)",
            "pub fn materials_save(app: AppHandle, materials: Value)",
            "pub fn materials_replace(app: AppHandle)",
            "pub fn materials_open_file(app: AppHandle)",
        ] {
            assert!(source.contains(command), "missing or changed: {command}");
        }
        // One grant, for one file. The needle is built at compile time so this line is not a hit.
        assert_eq!(source.matches(concat!("grant", "_file")).count(), 1);
    }
}
