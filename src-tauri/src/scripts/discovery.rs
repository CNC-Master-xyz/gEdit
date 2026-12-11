//! Script discovery and the id grammar (plan AD-13, §7.6). Owner: **WP4.5**.
//!
//! What the Scripts menu lists, in listing order:
//!
//! | Root | Folder | Editable | Note |
//! |---|---|---|---|
//! | `bundled` | none | no | the commands gEdit runs itself ([`super::builtin`]); hidden when `scripts.showBundled` is false |
//! | `pkg-<name>` | `<config>/packages/<name>/scripts` | no | one per enabled package, by name; see below |
//! | `user` | `<config>/scripts` | yes | created at startup by `paths::ensure_dirs` |
//! | `extra<N>` | `scripts.folders[N]` | yes | `N` is the index in the settings list |
//!
//! **The built-in commands are not files.** gEdit ships no scripts: each command of the Rust
//! port is listed from the header embedded in the app, keeps the id it had as a Python script
//! (`bundled:tool_list.py`), and runs without an interpreter. There is no `bundled` folder,
//! so there is no [`RootDir`] for it, no [`FolderInfo`], nothing to copy and nothing to edit,
//! and a user's `tool_list.py` is simply a script of the user's own: it neither shadows the
//! built-in command nor is shadowed by it.
//!
//! The rules for the folders:
//!
//! - One level of subfolders becomes a group; deeper folders are not walked.
//! - `gedit_nc.py`, and any name starting with `_` or `.`, is skipped — in both files and
//!   folders, which is also what keeps `__pycache__` out of the menu. Those are helper
//!   modules a user keeps next to their scripts, not commands (`gedit_nc.py` is the name
//!   the library that used to ship with gEdit had, and a user who copied it keeps it).
//! - A script shadows one with the same file name in an **earlier** root, so the user
//!   folder wins over a package and an extra folder wins over both. The losing entry
//!   stays in the list with `shadowed: true`, so the UI can explain itself instead of
//!   silently dropping a script the user can see on disk.
//! - An id is `root:name.py` or `root:group/name.py`. Every segment must be a plain file
//!   name (no separators, no `.` or `..`, nothing starting with `.`, and — on Windows
//!   only, where they are not files — none of DOS's device names: `NUL.py` is the bit
//!   bucket there, while on macOS and Linux it is a file like any other), the file must
//!   end in `.py`, and `canonicalize(file)` must start with `canonicalize(root)` —
//!   which is what stops a symlink from pointing out of the folder. The path that
//!   leaves here is in the ordinary spelling (`paths::plain`), so that one file is one
//!   string wherever the webview got it from.
//! - A missing folder is not an error: the root is reported with `exists: false` and no
//!   scripts. An extra folder on a network share that is not mounted today has to give a
//!   working Scripts menu.
//!
//! **Packages** (Phase 4 plan §6.9 rules 8, 10, 12): the roots of the enabled packages come
//! before `user`, by package name, so the user's scripts beat a package's and a
//! later package beats an earlier one. A package root is not editable (`script_source_path`
//! refuses it, "Copy to user folder" works), a disabled package has no root, and nothing inside
//! a package is a link that is followed: a linked package or `scripts` folder gets no root, a
//! linked group folder or script is neither listed nor resolved. The headers read under a
//! package root count against the 32 MiB of all packages (`packages::MAX_TOTAL_BYTES`).
//!
//! The three path commands are the only ones that widen the fs scope, and only for a
//! file the user may edit. `script_source_path` and `script_copy_to_user` on a `bundled:`
//! id are errors: a built-in command has no file (plan §3).
//!
//! Everything that decides anything takes plain paths, not an `AppHandle`, so the rules
//! above are tested against scratch folders rather than a mock app.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::AppHandle;

use super::builtin;
use super::meta::{parse_header, Header, ScriptMeta};
use super::settings::ScriptSettings;
use crate::packages;
use crate::paths;
use crate::userfiles;

/// The name of the library module that used to ship with gEdit's scripts (`import
/// gedit_nc`). gEdit no longer ships it, but a user may still keep a copy next to their own
/// scripts, where it is a module and not a command: so a file of this name is never
/// listed, never addressed by an id and never created by "New script", and a configuration
/// archive may not hold a script or a group of that name (`configzip`).
pub const LIBRARY_FILE_NAME: &str = "gedit_nc.py";

/// How much of a script is read to find its header. A `# /// gedit` block that has not
/// closed within this is reported as unclosed rather than pulling a 200 MB file into
/// memory during a `scripts_list` that the ribbon is waiting on.
pub const MAX_HEADER_BYTES: u64 = 64 * 1024;

/// The commented starting point `script_new` writes. Kept next to this module so that a
/// change to the header grammar and a change to the template travel together.
const TEMPLATE: &str = include_str!("template.py");

/// The placeholder in [`TEMPLATE`] that takes the new script's name.
const TEMPLATE_NAME: &str = "{{name}}";

/// One script folder, for the settings UI and the "no scripts found" hint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderInfo {
    /// `pkg-<name>`, `user` or `extra<N>`. The built-in commands have no folder, so there is
    /// no `bundled` entry.
    pub root: String,
    pub path: String,
    pub exists: bool,
}

/// One discovered script (§7.6 `ScriptEntry`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptEntry {
    /// `bundled:x.py`, `user:grp/x.py`, `extra0:x.py`. The only thing the webview sends back.
    pub id: String,
    /// `bundled` (a built-in command), `pkg-<name>`, `user` or `extra<N>`.
    pub root: String,
    /// The one subfolder level, if the script sits in one.
    pub group: Option<String>,
    pub file_name: String,
    /// `None` when the file has no header; the script then runs in v1 (panel) mode.
    pub meta: Option<ScriptMeta>,
    /// A header that is present but unusable. English detail text (AD-14).
    pub header_error: Option<String>,
    /// A script with the same file name in a root that comes later and wins. Never set for
    /// a built-in command, which no file can shadow.
    pub shadowed: bool,
    /// False for a built-in command and a package script: the UI hides "Edit", and offers
    /// "Copy to user folder" for a package script only.
    pub editable: bool,
    /// gEdit runs this command itself, without an interpreter ([`built_in_of_id`]): the
    /// webview does not ask for Python before it runs one. True exactly for `bundled:`.
    pub built_in: bool,
}

/// The built-in command a `bundled:` id names: `None` when `id` is not of the `bundled`
/// root at all, `Some(Err)` when it is but names no command gEdit has.
///
/// Only `bundled:<command>.py` names one; there are no groups. A file of the same name in
/// the user folder is the user's own script and runs with Python, whatever it holds.
pub fn built_in_of_id(id: &str) -> Option<Result<&'static str, String>> {
    let rest = id.strip_prefix(builtin::ROOT)?.strip_prefix(':')?;
    Some(
        rest.strip_suffix(".py")
            .and_then(builtin::command)
            .ok_or_else(|| format!("Script not found: {id}")),
    )
}

/// One entry per built-in command, in the order of the crate's list
/// (`gedit_nc::commands::COMMANDS`, by file name), each described by its header.
///
/// The id is `bundled:<name>.py`, the id the command had as a Python script, **on purpose**:
/// the webview keeps the last run, the per-script settings and the favourites by id, and
/// they must survive the commands becoming built-in.
pub fn built_in_entries() -> Vec<ScriptEntry> {
    gedit_nc::commands::NAMES
        .iter()
        .map(|name| {
            let file_name = format!("{name}.py");
            let header = builtin::header(name);
            ScriptEntry {
                id: format!("{}:{file_name}", builtin::ROOT),
                root: builtin::ROOT.to_string(),
                group: None,
                file_name,
                meta: header.meta,
                // The headers are part of the app and a test parses every one of them.
                header_error: header.error,
                shadowed: false,
                editable: false,
                built_in: true,
            }
        })
        .collect()
}

/// What `scripts_list` answers (§7.6 `ScriptList`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptList {
    pub scripts: Vec<ScriptEntry>,
    pub folders: Vec<FolderInfo>,
}

/// One folder to look in. Built from the app handle and the settings by [`roots`]; the
/// walk and the id resolution take these, so neither needs an `AppHandle`. The built-in
/// commands have no folder and so no `RootDir` ([`built_in_entries`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootDir {
    /// `pkg-<name>`, `user` or `extra<N>`.
    pub name: String,
    pub dir: PathBuf,
    /// Whether the files in it may be opened for editing and granted to the fs scope.
    pub editable: bool,
}

/// A script id, resolved against the roots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub root: String,
    pub group: Option<String>,
    pub file_name: String,
    /// The canonical path, in the ordinary spelling: symlinks are already followed,
    /// it has been checked to be a regular file under the canonical root, and the
    /// `\\?\` a Windows `canonicalize` puts in front is gone (`paths::plain`, M8) —
    /// the same string `create_script` and `copy_into` build for the same file.
    pub path: PathBuf,
    pub editable: bool,
}

impl Resolved {
    /// The script's own folder, which is the cwd of a run.
    pub fn folder(&self) -> &Path {
        self.path.parent().unwrap_or(self.path.as_path())
    }
}

// ---------------------------------------------------------------------------
// Roots
// ---------------------------------------------------------------------------

/// The script folders for this app, in listing order. `Err` only when the platform
/// reports no config directory at all, which on the desktop means `$HOME` is unset.
pub fn roots(app: &AppHandle) -> Result<Vec<RootDir>, String> {
    roots_with(app, &ScriptSettings::load(app))
}

/// [`roots`] for a caller that has already read the settings, so one command reads
/// `settings.json` once.
pub fn roots_with(app: &AppHandle, settings: &ScriptSettings) -> Result<Vec<RootDir>, String> {
    let dirs = paths::app_dirs(app)?;
    let package_dirs = packages::script_roots(&dirs.packages_dir(), &settings.packages_disabled);
    Ok(roots_with_packages(
        &package_dirs,
        dirs.user_scripts_dir(),
        &settings.folders,
    ))
}

/// [`roots`] with the folders passed in, so the ordering and the `extra<N>` numbering
/// can be tested without an app.
pub fn roots_in(user: PathBuf, extra: &[PathBuf]) -> Vec<RootDir> {
    roots_with_packages(&[], user, extra)
}

/// [`roots_in`] with the script folders of the enabled packages (`packages::script_roots`:
/// package name and `scripts` folder, by name), which come before `user`.
pub fn roots_with_packages(
    package_dirs: &[(String, PathBuf)],
    user: PathBuf,
    extra: &[PathBuf],
) -> Vec<RootDir> {
    let mut roots = Vec::with_capacity(extra.len() + package_dirs.len() + 1);
    roots.extend(package_dirs.iter().map(|(name, dir)| RootDir {
        name: packages::root_name(name),
        dir: dir.clone(),
        editable: false,
    }));
    roots.push(RootDir {
        name: "user".to_string(),
        dir: user,
        editable: true,
    });
    // The index is part of the id, so it is the position in `scripts.folders` and not
    // the position among the folders that happen to exist today.
    roots.extend(extra.iter().enumerate().map(|(index, dir)| RootDir {
        name: format!("extra{index}"),
        dir: dir.clone(),
        editable: true,
    }));
    roots
}

// ---------------------------------------------------------------------------
// The walk
// ---------------------------------------------------------------------------

/// What `scripts_list` answers: the built-in commands first (unless `show_built_in` is
/// false, which is `scripts.showBundled`), then every script in every folder.
///
/// A hidden built-in command still runs by its id, so a keyboard shortcut kept from before
/// does not break. The built-in commands take no part in the shadowing: they are not
/// files, and a file of the same name in a folder is that folder's own script.
pub fn list(roots: &[RootDir], show_built_in: bool) -> ScriptList {
    let mut list = discover(roots);
    if show_built_in {
        list.scripts.splice(0..0, built_in_entries());
    }
    list
}

/// Every script in every folder, with its header already parsed. No built-in command.
pub fn discover(roots: &[RootDir]) -> ScriptList {
    discover_with_budget(roots, packages::MAX_TOTAL_BYTES)
}

/// [`discover`] with the packages' header budget passed in, so the cap can be tested.
fn discover_with_budget(roots: &[RootDir], package_budget: u64) -> ScriptList {
    let mut scripts = Vec::new();
    let mut folders = Vec::with_capacity(roots.len());
    // What the packages' headers may still read in all (`packages::MAX_TOTAL_BYTES`).
    let mut package_budget = package_budget;
    for root in roots {
        folders.push(FolderInfo {
            root: root.name.clone(),
            path: root.dir.to_string_lossy().into_owned(),
            exists: root.dir.is_dir(),
        });
        let budget = is_package_root(root).then_some(&mut package_budget);
        scripts.extend(scan_root(root, budget));
    }
    mark_shadowed(&mut scripts);
    ScriptList { scripts, folders }
}

/// How many scripts a package's `scripts` folder holds, by the rules of the walk and without
/// reading a header: for the Packages page (§6.9 rule 8). A link is not counted.
pub fn count_package_scripts(dir: &Path) -> usize {
    script_files(dir, false).len()
        + sub_folders(dir, false)
            .iter()
            .map(|(_, folder)| script_files(folder, false).len())
            .sum::<usize>()
}

/// Whether `root` is a package's script folder (`pkg-<name>`).
fn is_package_root(root: &RootDir) -> bool {
    packages::package_of_root(&root.name).is_some()
}

/// The `.py` files of one root: the folder itself, then one level of subfolders. Under a
/// package root nothing that is a link is listed (`links` false), and `budget` is what the
/// headers of all packages may still read.
fn scan_root(root: &RootDir, mut budget: Option<&mut u64>) -> Vec<ScriptEntry> {
    let links = !is_package_root(root);
    let mut scripts: Vec<ScriptEntry> = script_files(&root.dir, links)
        .into_iter()
        .map(|(name, path)| entry(root, None, name, &path, budget.as_deref_mut()))
        .collect();
    for (group, dir) in sub_folders(&root.dir, links) {
        scripts.extend(script_files(&dir, links).into_iter().map(|(name, path)| {
            entry(
                root,
                Some(group.clone()),
                name,
                &path,
                budget.as_deref_mut(),
            )
        }));
    }
    // Ungrouped scripts first (`None` sorts before `Some`), then group by group, and by
    // file name inside each. Case-insensitive, because that is the order the user reads.
    scripts.sort_by_cached_key(|script| {
        (
            script.group.as_deref().map(str::to_lowercase),
            script.file_name.to_lowercase(),
        )
    });
    scripts
}

/// The runnable `.py` files directly inside `dir`, as (file name, path), by name. With `links`
/// false (a package) a link is not a file here, whatever it points at.
fn script_files(dir: &Path, links: bool) -> Vec<(String, PathBuf)> {
    let mut files: Vec<(String, PathBuf)> = read_names(dir)
        .into_iter()
        .filter(|(name, path)| {
            name != LIBRARY_FILE_NAME
                && Path::new(name).extension().is_some_and(|ext| ext == "py")
                && if links {
                    path.is_file()
                } else {
                    fs::symlink_metadata(path)
                        .is_ok_and(|meta| !userfiles::is_link(&meta) && meta.is_file())
                }
        })
        .collect();
    files.sort();
    files
}

/// The group folders directly inside `dir`, as (group name, path). With `links` false (a
/// package) a link is not a folder here.
fn sub_folders(dir: &Path, links: bool) -> Vec<(String, PathBuf)> {
    let mut folders: Vec<(String, PathBuf)> = read_names(dir)
        .into_iter()
        .filter(|(_, path)| {
            if links {
                path.is_dir()
            } else {
                fs::symlink_metadata(path)
                    .is_ok_and(|meta| !userfiles::is_link(&meta) && meta.is_dir())
            }
        })
        .collect();
    folders.sort_by_cached_key(|(name, _)| name.to_lowercase());
    folders
}

/// The entries of `dir` whose names are usable as an id segment. A folder that cannot
/// be read gives an empty list: a permission problem on one extra folder must not fail
/// the whole listing.
fn read_names(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_string();
            // `_` is the "library, not a command" marker from the plan; `.` covers
            // hidden files and, with it, editor swap files and `.DS_Store`.
            if name.starts_with('_') || name.starts_with('.') || !is_safe_segment(&name) {
                return None;
            }
            Some((name, entry.path()))
        })
        .collect()
}

fn entry(
    root: &RootDir,
    group: Option<String>,
    file_name: String,
    path: &Path,
    budget: Option<&mut u64>,
) -> ScriptEntry {
    let header = match budget {
        None => header_of(path),
        // A package's header counts against the packages' 32 MiB; past it the script is listed
        // with the reason and its header is not read (§6.9 rule 9).
        Some(left) => {
            let cost = fs::metadata(path).map_or(0, |meta| meta.len().min(MAX_HEADER_BYTES));
            if cost > *left {
                Header {
                    meta: None,
                    error: Some(packages::PACKAGES_CAP_ERROR.to_string()),
                }
            } else {
                *left -= cost;
                header_of(path)
            }
        }
    };
    ScriptEntry {
        id: match &group {
            Some(group) => format!("{}:{group}/{file_name}", root.name),
            None => format!("{}:{file_name}", root.name),
        },
        root: root.name.clone(),
        group,
        file_name,
        meta: header.meta,
        header_error: header.error,
        shadowed: false,
        editable: root.editable,
        // A file is always run by an interpreter, whatever its name.
        built_in: false,
    }
}

/// The `# /// gedit` header of one script file.
///
/// Only the first [`MAX_HEADER_BYTES`] are read, and they are decoded lossily: a header
/// is ASCII TOML, so a file that is not valid UTF-8 further down must still be listed
/// rather than hide the whole menu. A file that cannot be read at all is reported as a
/// header error for the same reason — the run will say the same thing, and dropping the
/// script silently would look as if it had been deleted.
///
/// `script_run` reads the header again through this, rather than trusting the webview's
/// last `scripts_list`: the file on disk is what is about to run.
pub fn header_of(path: &Path) -> Header {
    let mut bytes = Vec::new();
    match fs::File::open(path).and_then(|file| file.take(MAX_HEADER_BYTES).read_to_end(&mut bytes))
    {
        Ok(_) => parse_header(&String::from_utf8_lossy(&bytes)),
        Err(err) => Header {
            meta: None,
            error: Some(format!("{err}")),
        },
    }
}

/// Marks every script that a **later root** overrides.
///
/// Shadowing is a rule between roots: the user folder wins over a package, an extra
/// folder over both. (The built-in commands are not in `scripts` here: no file shadows
/// them and they shadow no file.) Two scripts with the same file name *inside one root* — a
/// `scale_feed.py` beside a `turning/scale_feed.py` — shadow nothing: both ids resolve,
/// both run, and the menu has to show both. Keying the whole flattened list on the file
/// name alone marked the first of them shadowed although nothing shadowed it (G8 M4).
///
/// So the winner per file name is the first entry of the **last root** that holds it, and
/// every entry of that root with that name wins. The roots are visited in listing order,
/// which is why "last" is also "highest priority".
fn mark_shadowed(scripts: &mut [ScriptEntry]) {
    // file name -> the root that wins it.
    let mut winner: HashMap<&str, &str> = HashMap::with_capacity(scripts.len());
    for script in scripts.iter() {
        winner.insert(&script.file_name, &script.root);
    }
    let winner: HashMap<String, String> = winner
        .into_iter()
        .map(|(name, root)| (name.to_string(), root.to_string()))
        .collect();
    for script in scripts.iter_mut() {
        script.shadowed = winner.get(&script.file_name) != Some(&script.root);
    }
}

// ---------------------------------------------------------------------------
// Ids
// ---------------------------------------------------------------------------

/// Whether `segment` is a plain file or folder name that can appear in an id.
///
/// This is the first of the two checks that keep a script id from naming a file outside
/// its root; the second is the `canonicalize` comparison in [`resolve_id`], which is
/// what catches a symlink. Rejecting `.` and anything starting with it also keeps the
/// bare `..` and hidden files out.
///
/// It covers two of the three ways a name gets into the app — the walk in
/// [`read_names`] and an id in [`resolve_id`] — and both of those ask the same
/// question: is this a name *this* machine can open? So [`paths::is_device_name`]
/// is `cfg(windows)` here (M8). On Windows `NUL.py` is not a file but the bit bucket:
/// `create_new` on it succeeds, the template is swallowed, the editor opens an empty
/// tab, and every save of it goes nowhere; `CON.py` and `COM1.py` are the console and
/// the first serial port in the same way, so neither may be listed or addressed there.
///
/// On macOS and Linux those are ordinary names. An `aux.py` of auxiliary helpers, or
/// a `con/` group folder, opens and runs like any other file, and the user can see it
/// in Finder — dropping it from the walk would break this module's own rule that an
/// entry it cannot use stays visible with a reason rather than vanishing. The third
/// door, [`new_script_name`], refuses the names on **every** platform, because a
/// script folder gEdit fills on a Mac is one that may be synced to a Windows machine
/// and must not arrive holding a file nobody there can open.
///
/// The same split holds for the characters Windows does not allow in a name
/// ([`has_windows_reserved_char`]): `< > " | ? *` are ordinary on macOS and Linux and a
/// wildcard or an error on Windows, where a file called `a|b.py` cannot be opened, so an
/// id naming one must not resolve there. `:` and the slashes are refused everywhere,
/// since an id is built with them.
pub fn is_safe_segment(segment: &str) -> bool {
    !segment.is_empty()
        && !segment.starts_with('.')
        && !segment.ends_with('.')
        && !segment.ends_with(' ')
        && !segment.contains(['/', '\\', ':'])
        && !segment.chars().any(char::is_control)
        && !(cfg!(windows) && paths::is_device_name(segment))
        && !(cfg!(windows) && has_windows_reserved_char(segment))
}

/// Whether `name` holds one of `< > " | ? *`, which Windows does not allow in a file
/// name (Microsoft, "Naming Files, Paths, and Namespaces"). `:` and the slashes are
/// handled by [`is_safe_segment`] on every platform already.
pub fn has_windows_reserved_char(name: &str) -> bool {
    name.contains(['<', '>', '"', '|', '?', '*'])
}

/// `root:name.py` or `root:group/name.py`, checked against the roots.
///
/// The error text never repeats a path the caller did not already have: the webview
/// sends an id and gets an id back.
pub fn resolve_id(roots: &[RootDir], id: &str) -> Result<Resolved, String> {
    let invalid = || format!("Invalid script id: {id}");
    let (root_name, rest) = id.split_once(':').ok_or_else(invalid)?;
    // A built-in command is run by its name ([`built_in_of_id`]); it has no file to resolve.
    if root_name == builtin::ROOT {
        return Err(no_file(id));
    }
    let root = roots
        .iter()
        .find(|root| root.name == root_name)
        .ok_or_else(|| format!("Unknown script folder: {root_name}"))?;

    let mut segments = rest.split('/');
    let (group, file_name) = match (segments.next(), segments.next(), segments.next()) {
        (Some(name), None, None) => (None, name),
        (Some(group), Some(name), None) => (Some(group), name),
        _ => return Err(invalid()),
    };
    let named = |name: &str| {
        is_safe_segment(name) && !name.starts_with('_') && !name.starts_with(char::is_whitespace)
    };
    let is_script = named(file_name)
        && file_name != LIBRARY_FILE_NAME
        && Path::new(file_name)
            .extension()
            .is_some_and(|ext| ext == "py")
        && file_name.len() > ".py".len();
    if !is_script || group.is_some_and(|group| !named(group)) {
        return Err(invalid());
    }

    let mut candidate = root.dir.clone();
    if let Some(group) = group {
        candidate.push(group);
    }
    candidate.push(file_name);

    // Nothing inside a package is followed (§6.9 rule 8): the scripts folder, the group folder
    // and the file are each looked at as they are, and a link is "not found".
    if is_package_root(root) {
        let mut at = root.dir.clone();
        let mut parts = vec![None];
        parts.extend(group.map(Some));
        parts.push(Some(file_name));
        for part in parts {
            if let Some(part) = part {
                at.push(part);
            }
            if fs::symlink_metadata(&at).map_or(true, |meta| userfiles::is_link(&meta)) {
                return Err(format!("Script not found: {id}"));
            }
        }
    }

    // Both sides are canonicalized, so a symlink inside the root that points out of it
    // is refused, and so is a root reached through a link of its own.
    let root_dir = fs::canonicalize(&root.dir)
        .map_err(|_| format!("Script folder is not available: {root_name}"))?;
    let path = fs::canonicalize(&candidate).map_err(|_| format!("Script not found: {id}"))?;
    if !path.starts_with(&root_dir) || !path.is_file() {
        return Err(format!("Script not found: {id}"));
    }

    Ok(Resolved {
        root: root.name.clone(),
        group: group.map(str::to_string),
        file_name: file_name.to_string(),
        // The containment check above is done on what `canonicalize` returned, both
        // sides in the same spelling; what leaves this function is the ordinary one.
        // On Windows `canonicalize` answers with a `\\?\` path while `create_script`
        // and `copy_into` build an ordinary `C:\…`, and the webview would hold the
        // same file under two names — two tabs that each believe they own it, and the
        // second save discarding the first (M8, `paths::plain`).
        path: paths::plain(&path).into_owned(),
        editable: root.editable,
    })
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Every script in every root, with its header already parsed.
///
/// `async` so the `read_dir` walk and the header reads stay off the main thread.
#[tauri::command(async)]
pub fn scripts_list(app: AppHandle) -> Result<ScriptList, String> {
    let settings = ScriptSettings::load(&app);
    Ok(list(&roots_with(&app, &settings)?, settings.show_bundled))
}

/// Creates `<config>/scripts/<name>.py` from the commented template, grants that one
/// file to the fs scope and returns its path, so the webview can open it as a document.
#[tauri::command]
pub fn script_new(app: AppHandle, name: String) -> Result<String, String> {
    let path = create_script(&paths::app_dirs(&app)?.user_scripts_dir(), &name)?;
    Ok(grant(&app, &path))
}

/// Copies a script into the user folder (where it shadows the original), grants the copy
/// and returns its path. A `bundled:` id is refused: a built-in command has no file.
#[tauri::command]
pub fn script_copy_to_user(app: AppHandle, script_id: String) -> Result<String, String> {
    refuse_built_in(&script_id, "copy")?;
    let dir = paths::app_dirs(&app)?.user_scripts_dir();
    let source = resolve_id(&roots(&app)?, &script_id)?;
    let path = copy_into(&dir, &source, &script_id)?;
    Ok(grant(&app, &path))
}

/// The file behind an id, granted so it can be opened for editing.
/// A `bundled:` id is refused: a built-in command has no file (plan §3).
#[tauri::command]
pub fn script_source_path(app: AppHandle, script_id: String) -> Result<String, String> {
    refuse_built_in(&script_id, "edit")?;
    let script = resolve_id(&roots(&app)?, &script_id)?;
    Ok(grant(&app, editable_source(&script, &script_id)?))
}

// ---------------------------------------------------------------------------
// The command bodies, split from the commands so that the rules can be tested
// against a scratch folder instead of an app handle.
// ---------------------------------------------------------------------------

/// Why an id of the built-in root has no file behind it.
fn no_file(script_id: &str) -> String {
    format!("{script_id} is built into gEdit; there is no script file")
}

/// `Err` for an id of the built-in root, with what there is no file `to` do: `bundled:x.py
/// is built into gEdit; there is no script file to copy`. `Ok` for any other id, which
/// [`resolve_id`] then judges.
pub fn refuse_built_in(script_id: &str, to: &str) -> Result<(), String> {
    match script_id.split_once(':') {
        Some((root, _)) if root == builtin::ROOT => Err(format!("{} to {to}", no_file(script_id))),
        _ => Ok(()),
    }
}

/// The body of [`script_new`].
pub fn create_script(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let (file_name, title) = new_script_name(name)?;
    fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let path = dir.join(&file_name);
    // `create_new`, not `write`: overwriting the script the user is already editing is
    // not something a "New script" button should ever do.
    write_new_file(&path, template_for(&title).as_bytes())
        .map_err(|err| format!("{file_name}: {err}"))?;
    Ok(path)
}

/// The body of [`script_copy_to_user`].
pub fn copy_into(dir: &Path, source: &Resolved, script_id: &str) -> Result<PathBuf, String> {
    if source.root == "user" {
        return Err(format!("{script_id} is already in the user scripts folder"));
    }
    fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    // The group is dropped on purpose: the copy has to sit directly in the user folder
    // to shadow the original, which is matched by file name.
    let path = dir.join(&source.file_name);
    let bytes = fs::read(&source.path).map_err(|err| format!("{script_id}: {err}"))?;
    write_new_file(&path, &bytes).map_err(|err| format!("{}: {err}", source.file_name))?;
    // A package's file can be read-only (a package folder copied from a share or a
    // read-only medium), and a copy that kept that would defeat its whole point: that it
    // can be edited.
    make_writable(&path);
    Ok(path)
}

/// The body of [`script_source_path`]: the file, or why it must not be handed out. The
/// only folders that are not editable are the packages'.
pub fn editable_source<'a>(script: &'a Resolved, script_id: &str) -> Result<&'a Path, String> {
    if !script.editable {
        return Err(format!(
            "{script_id} is a package script and cannot be edited; copy it to the user folder first"
        ));
    }
    Ok(&script.path)
}

/// Grants one file to the fs scope and hands its path back as text.
fn grant(app: &AppHandle, path: &Path) -> String {
    crate::state::grant_file(app, path);
    path.to_string_lossy().into_owned()
}

/// The file name and the header `name` for a new script. The input is what the user
/// typed in the "New script" prompt, with or without the `.py`.
fn new_script_name(name: &str) -> Result<(String, String), String> {
    let title = name.trim();
    let stem = title.strip_suffix(".py").unwrap_or(title).trim_end();
    let file_name = format!("{stem}.py");
    // The new file has to be discoverable and addressable by the same rules as any
    // other script, so it is checked against the id grammar rather than a looser one —
    // plus the device names, which `is_safe_segment` only refuses on Windows (M8).
    // Here they are refused everywhere, and so are `< > " | ? *` (which Windows does not
    // allow in a file name): this is the one door gEdit *creates* a file through, and a
    // scripts folder filled on a Mac is one that gets synced to a Windows machine, where
    // `NUL.py` swallows the template and reads back empty and `a|b.py` cannot be opened.
    // `validateScriptName` in `contrib/scripts.ts` says the same thing in the prompt.
    if stem.is_empty()
        || stem.starts_with('_')
        || stem.ends_with('.')
        || !is_safe_segment(&file_name)
        || paths::is_device_name(&file_name)
        || has_windows_reserved_char(&file_name)
        || file_name == LIBRARY_FILE_NAME
    {
        return Err(format!("Invalid script name: {name}"));
    }
    Ok((file_name, stem.to_string()))
}

/// The template with the new script's name in its header.
fn template_for(title: &str) -> String {
    // TOML basic strings take `\` and `"` escapes; a name is one line of display text,
    // so those two are the whole of it.
    let escaped = title.replace('\\', "\\\\").replace('"', "\\\"");
    TEMPLATE.replace(TEMPLATE_NAME, &escaped)
}

/// Writes a file that must not exist yet. `create_new` refuses a name that is taken by
/// anything, a link included (a dangling one too), so nothing is overwritten and no link
/// is written through.
pub(crate) fn write_new_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?
        .write_all(bytes)
}

/// Clears the read-only bit, so a copy of a read-only package script can be edited.
fn make_writable(path: &Path) {
    let Ok(metadata) = fs::metadata(path) else {
        return;
    };
    let mut permissions = metadata.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // rw for the owner, r for everyone else — the same as a file the editor saves.
        permissions.set_mode(0o644);
    }
    #[cfg(not(unix))]
    {
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
    }
    let _ = fs::set_permissions(path, permissions);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A throwaway folder tree. Every name here is a relative path; one ending in `/`
    /// is a folder, anything else is a file with the given contents.
    fn scratch(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("gedit-scripts-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        for (path, contents) in files {
            let full = root.join(path);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            if path.ends_with('/') {
                fs::create_dir_all(&full).unwrap();
            } else {
                fs::write(&full, contents).unwrap();
            }
        }
        root
    }

    fn header(name: &str) -> String {
        format!("# /// gedit\n# name = \"{name}\"\n# ///\n")
    }

    fn root(name: &str, dir: &Path, editable: bool) -> RootDir {
        RootDir {
            name: name.to_string(),
            dir: dir.to_path_buf(),
            editable,
        }
    }

    /// What `resolve_id` answers with for `path`: canonical, in the ordinary
    /// spelling. On Windows `canonicalize` alone would be the `\\?\` one (M8).
    fn canonical(path: &Path) -> PathBuf {
        paths::plain(&fs::canonicalize(path).unwrap()).into_owned()
    }

    fn ids(list: &ScriptList) -> Vec<&str> {
        list.scripts.iter().map(|s| s.id.as_str()).collect()
    }

    fn set_read_only(path: &Path) {
        let mut permissions = fs::metadata(path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(path, permissions).unwrap();
    }

    fn is_writable(path: &Path) -> bool {
        !fs::metadata(path).unwrap().permissions().readonly()
    }

    #[test]
    fn lists_one_level_of_subfolders_as_groups_and_skips_library_files() {
        let dir = scratch(
            "groups",
            &[
                ("b.py", &header("B")),
                ("a.py", &header("A")),
                ("gedit_nc.py", "# library"),
                ("_private.py", "# helper"),
                (".hidden.py", "# hidden"),
                ("notes.txt", "not a script"),
                ("turning/lathe.py", &header("Lathe")),
                ("turning/_helper.py", "# helper"),
                ("__pycache__/a.cpython-312.pyc", "compiled"),
                ("milling/deep/too_deep.py", &header("Deep")),
                ("empty/", ""),
            ],
        );
        let list = discover(&[root("user", &dir, true)]);
        assert_eq!(
            ids(&list),
            ["user:a.py", "user:b.py", "user:turning/lathe.py"]
        );
        assert_eq!(list.scripts[2].group.as_deref(), Some("turning"));
        assert_eq!(list.scripts[0].meta.as_ref().unwrap().name, "A");
        assert!(list.scripts.iter().all(|s| s.editable && !s.shadowed));
        assert_eq!(list.folders.len(), 1);
        assert!(list.folders[0].exists);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_later_root_shadows_the_same_file_name_in_an_earlier_one() {
        let package = scratch(
            "shadow-package",
            &[
                ("scale_feed.py", &header("Package")),
                ("only.py", &header("Only")),
            ],
        );
        let user = scratch("shadow-user", &[("scale_feed.py", &header("Mine"))]);
        let extra = scratch("shadow-extra", &[("only.py", &header("Override"))]);
        let list = discover(&[
            root("pkg-shop", &package, false),
            root("user", &user, true),
            root("extra0", &extra, true),
        ]);
        let shadowed: Vec<(&str, bool)> = list
            .scripts
            .iter()
            .map(|s| (s.id.as_str(), s.shadowed))
            .collect();
        assert_eq!(
            shadowed,
            [
                ("pkg-shop:only.py", true),
                ("pkg-shop:scale_feed.py", true),
                ("user:scale_feed.py", false),
                ("extra0:only.py", false),
            ]
        );
        for dir in [package, user, extra] {
            let _ = fs::remove_dir_all(&dir);
        }
    }

    /// Two scripts of the same name in one root shadow nothing: both ids resolve and
    /// both run.
    ///
    /// G8 M4: `mark_shadowed` keyed the whole flattened list on the file name, so
    /// `user:scale_feed.py` came back `shadowed: true` because of
    /// `user:turning/scale_feed.py` further down the same root — and the M5 menu would
    /// have hidden or annotated a script that is perfectly live.
    #[test]
    fn two_scripts_of_the_same_name_in_one_root_do_not_shadow_each_other() {
        let user = scratch(
            "shadow-same-root",
            &[
                ("scale_feed.py", &header("Mine")),
                ("turning/scale_feed.py", &header("Turning")),
                ("a.py", &header("A")),
                ("sub/a.py", &header("Sub A")),
            ],
        );
        let list = discover(&[root("user", &user, true)]);
        let shadowed: Vec<(&str, bool)> = list
            .scripts
            .iter()
            .map(|s| (s.id.as_str(), s.shadowed))
            .collect();
        assert_eq!(
            shadowed,
            [
                ("user:a.py", false),
                ("user:scale_feed.py", false),
                ("user:sub/a.py", false),
                ("user:turning/scale_feed.py", false),
            ]
        );
        // And both really do resolve, which is what makes the flag wrong and not merely
        // pessimistic.
        for id in ["user:scale_feed.py", "user:turning/scale_feed.py"] {
            assert!(resolve_id(&[root("user", &user, true)], id).is_ok(), "{id}");
        }
        let _ = fs::remove_dir_all(&user);
    }

    /// The cross-root rule still holds when the winning root has the name twice.
    #[test]
    fn a_later_root_wins_with_every_entry_of_that_name_it_holds() {
        let package = scratch(
            "shadow-multi-package",
            &[("scale_feed.py", &header("Package"))],
        );
        let user = scratch(
            "shadow-multi-user",
            &[
                ("scale_feed.py", &header("Mine")),
                ("turning/scale_feed.py", &header("Turning")),
            ],
        );
        let list = discover(&[root("pkg-shop", &package, false), root("user", &user, true)]);
        let shadowed: Vec<(&str, bool)> = list
            .scripts
            .iter()
            .map(|s| (s.id.as_str(), s.shadowed))
            .collect();
        assert_eq!(
            shadowed,
            [
                ("pkg-shop:scale_feed.py", true),
                ("user:scale_feed.py", false),
                ("user:turning/scale_feed.py", false),
            ]
        );
        for dir in [package, user] {
            let _ = fs::remove_dir_all(&dir);
        }
    }

    /// An extra folder can be on a share that is not mounted. It has to give a working
    /// list.
    #[test]
    fn a_missing_folder_is_reported_not_an_error() {
        let user = scratch("missing-user", &[("a.py", &header("A"))]);
        let gone = user.join("not-there");
        let list = discover(&[root("user", &user, true), root("extra0", &gone, true)]);
        assert_eq!(ids(&list), ["user:a.py"]);
        assert_eq!(list.folders.len(), 2);
        assert!(list.folders[0].exists);
        assert!(!list.folders[1].exists);
        let _ = fs::remove_dir_all(&user);
    }

    #[test]
    fn a_file_with_a_broken_header_is_still_listed() {
        let dir = scratch(
            "broken",
            &[
                ("bad.py", "# /// gedit\n# name = \n# ///\n"),
                ("plain.py", "print(1)\n"),
            ],
        );
        let list = discover(&[root("user", &dir, true)]);
        assert_eq!(ids(&list), ["user:bad.py", "user:plain.py"]);
        assert!(list.scripts[0].header_error.is_some());
        assert!(list.scripts[0].meta.is_none());
        // No header at all is not an error; the script runs in panel mode.
        assert!(list.scripts[1].header_error.is_none());
        assert!(list.scripts[1].meta.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extra_folders_are_numbered_by_their_place_in_the_settings_list() {
        let roots = roots_in(
            PathBuf::from("/cfg/scripts"),
            &[PathBuf::from("/a"), PathBuf::from("/b")],
        );
        let names: Vec<&str> = roots.iter().map(|r| r.name.as_str()).collect();
        // No `bundled`: the built-in commands have no folder.
        assert_eq!(names, ["user", "extra0", "extra1"]);
        assert_eq!(
            roots.iter().map(|r| r.editable).collect::<Vec<_>>(),
            [true, true, true]
        );
        let roots = roots_in(PathBuf::from("/cfg/scripts"), &[]);
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0].name, "user");
    }

    #[test]
    fn resolves_a_plain_id_and_a_group_id() {
        let dir = scratch(
            "resolve",
            &[("a.py", "print(1)"), ("turning/b.py", "print(2)")],
        );
        let roots = [root("user", &dir, true)];
        let a = resolve_id(&roots, "user:a.py").unwrap();
        assert_eq!(a.file_name, "a.py");
        assert_eq!(a.group, None);
        assert!(a.editable);
        // `plain` on both sides, because `Resolved.path` is the ordinary spelling
        // and `canonicalize` is the `\\?\` one on Windows (M8).
        assert_eq!(a.folder(), canonical(&dir));
        let b = resolve_id(&roots, "user:turning/b.py").unwrap();
        assert_eq!(b.group.as_deref(), Some("turning"));
        assert_eq!(b.folder(), canonical(&dir.join("turning")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_traversal_absolute_paths_and_anything_that_is_not_a_script() {
        let dir = scratch(
            "refuse",
            &[
                ("a.py", "print(1)"),
                ("_lib.py", "print(1)"),
                ("gedit_nc.py", "print(1)"),
                ("notes.txt", "x"),
                ("sub/deep/c.py", "print(1)"),
                ("dir.py/", ""),
            ],
        );
        let outside = scratch("refuse-outside", &[("evil.py", "print('pwned')")]);
        let roots = [root("user", &dir, true)];
        for id in [
            "",
            "a.py",
            "user:",
            "user:a.PY",
            "user:.py",
            "user:notes.txt",
            "user:_lib.py",
            "user:gedit_nc.py",
            "user:../refuse-outside/evil.py",
            "user:..",
            "user:.",
            "user:./a.py",
            "user:sub/deep/c.py",
            "user:dir.py",
            "user:missing.py",
            "user:sub/missing.py",
            "bundled:a.py",
            "user:a.py:b.py",
            "user:/etc/passwd",
            "user:sub/../a.py",
            "user: a.py",
        ] {
            assert!(resolve_id(&roots, id).is_err(), "accepted {id:?}");
        }
        // An absolute path is refused whatever the platform's separator is.
        let absolute = format!("user:{}", outside.join("evil.py").display());
        assert!(resolve_id(&roots, &absolute).is_err());
        for dir in [dir, outside] {
            let _ = fs::remove_dir_all(&dir);
        }
    }

    /// The name check alone cannot see a link; this is what the `canonicalize`
    /// comparison is for.
    #[cfg(unix)]
    #[test]
    fn refuses_a_symlink_that_points_out_of_the_root() {
        let dir = scratch("symlink", &[("a.py", "print(1)")]);
        let outside = scratch("symlink-outside", &[("evil.py", "print('pwned')")]);
        std::os::unix::fs::symlink(outside.join("evil.py"), dir.join("escape.py")).unwrap();
        std::os::unix::fs::symlink(&outside, dir.join("elsewhere")).unwrap();
        let roots = [root("user", &dir, true)];
        assert!(resolve_id(&roots, "user:escape.py").is_err());
        assert!(resolve_id(&roots, "user:elsewhere/evil.py").is_err());
        // A link that stays inside the root is fine.
        std::os::unix::fs::symlink(dir.join("a.py"), dir.join("also_a.py")).unwrap();
        assert_eq!(
            resolve_id(&roots, "user:also_a.py").unwrap().path,
            canonical(&dir.join("a.py"))
        );
        for dir in [dir, outside] {
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_new_script_name_is_checked_like_an_id_segment() {
        assert_eq!(
            new_script_name(" Deburr ").unwrap(),
            ("Deburr.py".to_string(), "Deburr".to_string())
        );
        assert_eq!(
            new_script_name("deburr.py").unwrap(),
            ("deburr.py".to_string(), "deburr".to_string())
        );
        for name in [
            "",
            "  ",
            ".py",
            "../evil",
            "sub/deburr",
            "sub\\deburr",
            "a:b",
            "_lib",
            ".hidden",
            "gedit_nc",
            "trailing.",
        ] {
            assert!(new_script_name(name).is_err(), "accepted {name:?}");
        }
    }

    /// M8: on Windows these name devices, not files, with or without the `.py`.
    /// `New script ▸ NUL` wrote the template into the bit bucket, opened the empty
    /// tab it read back, and every save of it went the same way; `CON` and `COM1`
    /// are the console and the first serial port.
    ///
    /// The prompt refuses them on **every** platform, because the folder it writes
    /// into is one people sync to a Windows machine (G8 M8: the walk and the id
    /// grammar refuse them only where they really are devices, which is the test
    /// below — a Mac that has an `aux.py` must keep seeing it).
    #[test]
    fn a_device_name_is_never_accepted_as_a_new_script_name() {
        for stem in ["CON", "con", "NUL", "aux", "PRN", "com1", "LPT9"] {
            assert!(
                new_script_name(stem).is_err(),
                "accepted the device {stem:?}"
            );
            assert!(
                new_script_name(&format!("{stem}.py")).is_err(),
                "accepted the device {stem:?}.py"
            );
        }
        // Names that only start like one are still names.
        for stem in ["console", "com10", "nulled", "conveyor"] {
            assert!(new_script_name(stem).is_ok(), "refused {stem:?}");
        }
    }

    /// `< > " | ? *` cannot be in a Windows file name, so they are refused when a script
    /// is created, on every platform (a folder filled on a Mac gets synced to Windows),
    /// and refused as a segment of an id on Windows, where the file could not be opened.
    #[test]
    fn windows_reserved_characters_are_refused_in_new_names_and_in_ids_on_windows() {
        for bad in ['<', '>', '"', '|', '?', '*'] {
            let name = format!("a{bad}b");
            assert!(has_windows_reserved_char(&name), "{name}");
            assert!(new_script_name(&name).is_err(), "created {name:?}");
            assert!(
                new_script_name(&format!("{name}.py")).is_err(),
                "created {name:?}.py"
            );
            // On Windows the file could not be opened; elsewhere it is an ordinary name
            // that may already be in the folder, and must stay listed.
            assert_eq!(
                is_safe_segment(&format!("{name}.py")),
                !cfg!(windows),
                "{name}.py as a segment"
            );
            assert_eq!(is_safe_segment(&name), !cfg!(windows), "{name} as a folder");
        }
        assert!(!has_windows_reserved_char("plain name (2).py"));
        assert!(new_script_name("plain name (2)").is_ok());
    }

    /// Whether a device name may be *listed and addressed* is a question about the
    /// file system underneath, not about the name, so `is_safe_segment` answers it
    /// per platform (G8 M8).
    ///
    /// On Windows there is nothing to list: `NUL.py` is the bit bucket, so an id
    /// naming one must not resolve. On macOS and Linux the file is real, opens, and
    /// runs — and M8 shipped a walk that dropped it from the Scripts menu with no
    /// error and no marker, which is exactly what this module's shadowing rule exists
    /// to avoid. The two halves are asserted against the same table.
    #[test]
    fn a_device_name_is_a_segment_only_where_it_is_not_a_device() {
        let usable = !cfg!(windows);
        for stem in ["CON", "con", "NUL", "aux", "PRN", "com1", "LPT9"] {
            // Both segments of an id: a group folder, and the file name with its
            // extension.
            assert_eq!(is_safe_segment(stem), usable, "{stem} as a folder name");
            assert_eq!(
                is_safe_segment(&format!("{stem}.py")),
                usable,
                "{stem}.py as a file name"
            );
        }
        for stem in ["console", "com10", "nulled", "conveyor"] {
            assert!(is_safe_segment(&format!("{stem}.py")), "refused {stem}.py");
        }
    }

    /// The same names against a folder that really holds those files. Only Unix can
    /// hold them, which is why the case matters: M8 walked past `aux.py` and `con/`
    /// and the user lost two scripts they could see in Finder, with nothing said
    /// anywhere (G8 M8).
    #[cfg(unix)]
    #[test]
    fn on_unix_a_device_name_is_an_ordinary_script() {
        let dir = scratch(
            "devices",
            &[("NUL.py", "# nul"), ("con/", ""), ("con/a.py", "# a")],
        );
        let roots = roots_in(dir.clone(), &[]);
        for id in ["user:NUL.py", "user:con/a.py"] {
            let resolved = resolve_id(&roots, id).unwrap_or_else(|err| panic!("{id}: {err}"));
            assert!(resolved.path.is_file(), "{id} does not point at the file");
        }
        // And the walk offers both — the loose file first, then the group, which is
        // this root's ordinary listing order.
        let listed = discover(&roots);
        assert_eq!(ids(&listed), ["user:NUL.py", "user:con/a.py"]);
        // The prompt still refuses to *create* one, on this platform too.
        assert!(new_script_name("NUL").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_script_is_the_template_and_nothing_is_ever_overwritten() {
        let dir = scratch("new", &[("taken.py", "print('mine')\n")]);
        let path = create_script(&dir.join("scripts"), "Deburr").unwrap();
        assert_eq!(path, dir.join("scripts").join("Deburr.py"));
        let written = fs::read_to_string(&path).unwrap();
        assert_eq!(
            parse_header(&written).meta.expect("no header").name,
            "Deburr"
        );
        // The folder is created on the way, and a second call never clobbers the file.
        assert!(create_script(&dir.join("scripts"), "Deburr.py").is_err());
        assert!(create_script(&dir, "taken").is_err());
        assert_eq!(
            fs::read_to_string(dir.join("taken.py")).unwrap(),
            "print('mine')\n"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// The copy has to be editable even when the package's original is read-only, or
    /// "Copy to user folder" produces a file the user cannot change.
    #[test]
    fn copying_to_the_user_folder_makes_an_editable_copy_that_shadows_the_original() {
        let package = scratch(
            "copy-package",
            &[("turning/scale_feed.py", &header("Package"))],
        );
        let user = scratch("copy-user", &[]);
        let original = package.join("turning").join("scale_feed.py");
        set_read_only(&original);
        let roots = [root("pkg-shop", &package, false), root("user", &user, true)];

        let source = resolve_id(&roots, "pkg-shop:turning/scale_feed.py").unwrap();
        let path = copy_into(&user, &source, "pkg-shop:turning/scale_feed.py").unwrap();
        // The group is dropped, so the copy shadows the original by file name.
        assert_eq!(path, user.join("scale_feed.py"));
        assert_eq!(fs::read_to_string(&path).unwrap(), header("Package"));
        assert!(is_writable(&path), "the copy is read-only");
        let list = discover(&roots);
        assert_eq!(
            list.scripts
                .iter()
                .map(|s| (s.id.as_str(), s.shadowed))
                .collect::<Vec<_>>(),
            [
                ("pkg-shop:turning/scale_feed.py", true),
                ("user:scale_feed.py", false)
            ]
        );

        // A second copy would silently throw the user's edits away.
        assert!(copy_into(&user, &source, "pkg-shop:turning/scale_feed.py").is_err());
        // And a script that is already in the user folder has nowhere to go.
        let mine = resolve_id(&roots, "user:scale_feed.py").unwrap();
        assert!(copy_into(&user, &mine, "user:scale_feed.py").is_err());

        // Removing a read-only file fails on Windows.
        make_writable(&original);
        for dir in [package, user] {
            let _ = fs::remove_dir_all(&dir);
        }
    }

    /// M8 — the data-loss one. The two commands that hand the webview a script's
    /// path have to hand out the **same string** for the same file: `script_new`
    /// builds `<config>/scripts/x.py` while `script_source_path` answers with what
    /// `canonicalize` returned, which on Windows is `\\?\C:\…`. `pathKey` in
    /// `stores/documents.ts` compares those two as text, so the file opened once
    /// through New and once through Edit was two tabs that each believed they owned
    /// it — and the second save discarded the first.
    ///
    /// The scratch root is canonicalized (and put in the ordinary spelling) first, so
    /// that what is compared is only the spelling of the prefix and not the macOS
    /// `/var` → `/private/var` link.
    #[test]
    fn the_new_and_the_edit_path_of_one_script_are_one_string() {
        let dir = canonical(&scratch("one-spelling", &[]));
        let created = create_script(&dir, "Deburr").unwrap();
        let roots = roots_in(dir.clone(), &[]);
        let resolved = resolve_id(&roots, "user:Deburr.py").unwrap();
        let edited = editable_source(&resolved, "user:Deburr.py").unwrap();
        assert_eq!(
            edited.to_string_lossy(),
            created.to_string_lossy(),
            "two spellings of one file are two tabs"
        );

        // And so does a copy out of a package, which builds its path the same way
        // `script_new` does.
        let package = canonical(&scratch("one-spelling-package", &[("b.py", "# b")]));
        let roots = roots_with_packages(&[("shop".to_string(), package.clone())], dir.clone(), &[]);
        let source = resolve_id(&roots, "pkg-shop:b.py").unwrap();
        let copied = copy_into(&dir, &source, "pkg-shop:b.py").unwrap();
        let resolved = resolve_id(&roots, "user:b.py").unwrap();
        assert_eq!(
            editable_source(&resolved, "user:b.py")
                .unwrap()
                .to_string_lossy(),
            copied.to_string_lossy()
        );
        for dir in [dir, package] {
            let _ = fs::remove_dir_all(&dir);
        }
    }

    /// Plan §3: a package script is never granted to the webview, and a built-in command
    /// has no file that could be.
    #[test]
    fn only_an_editable_script_hands_its_path_out() {
        let package = scratch("grant-package", &[("a.py", &header("A"))]);
        let user = scratch("grant-user", &[("b.py", &header("B"))]);
        let roots = [root("pkg-shop", &package, false), root("user", &user, true)];
        let script = resolve_id(&roots, "pkg-shop:a.py").unwrap();
        let refused = editable_source(&script, "pkg-shop:a.py").unwrap_err();
        assert!(refused.contains("a package script"), "{refused}");
        let script = resolve_id(&roots, "user:b.py").unwrap();
        assert_eq!(
            editable_source(&script, "user:b.py").unwrap(),
            canonical(&user.join("b.py"))
        );
        for dir in [package, user] {
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn the_template_carries_the_name_and_parses_as_a_header() {
        let source = template_for("Deburr \"O\\D\"");
        let header = parse_header(&source);
        assert_eq!(header.error, None);
        let meta = header.meta.expect("the template has no header");
        assert_eq!(meta.name, "Deburr \"O\\D\"");
        assert_eq!(meta.warnings, Vec::<String>::new());
        assert!(!source.contains(TEMPLATE_NAME));
    }

    // ---- packages (P4.35, §6.9 rules 8, 10, 12) ---------------------------------------------

    fn package_roots(base: &Path, names: &[&str]) -> Vec<(String, PathBuf)> {
        names
            .iter()
            .map(|name| (name.to_string(), base.join(name).join("scripts")))
            .collect()
    }

    #[test]
    fn package_roots_come_before_user_by_name_and_are_not_editable() {
        let roots = roots_with_packages(
            &[
                (
                    "shop-a".to_string(),
                    PathBuf::from("/cfg/packages/shop-a/scripts"),
                ),
                (
                    "shop-b".to_string(),
                    PathBuf::from("/cfg/packages/shop-b/scripts"),
                ),
            ],
            PathBuf::from("/cfg/scripts"),
            &[PathBuf::from("/extra")],
        );
        let names: Vec<(&str, bool)> = roots
            .iter()
            .map(|r| (r.name.as_str(), r.editable))
            .collect();
        assert_eq!(
            names,
            [
                ("pkg-shop-a", false),
                ("pkg-shop-b", false),
                ("user", true),
                ("extra0", true)
            ]
        );
        // No packages: the roots are the ones there always were.
        assert_eq!(
            roots_with_packages(&[], PathBuf::from("/u"), &[]),
            roots_in(PathBuf::from("/u"), &[])
        );
    }

    #[test]
    fn user_scripts_beat_a_package_and_a_later_package_beats_an_earlier_one() {
        let base = scratch(
            "pkg-shadow",
            &[
                ("shop-a/scripts/facing.py", &header("A facing")),
                ("shop-a/scripts/only_a.py", &header("Only A")),
                ("shop-b/scripts/facing.py", &header("B facing")),
                ("user/facing.py", &header("Mine")),
                ("user/only_a.py", &header("Mine too")),
            ],
        );
        let mut roots = roots_with_packages(
            &package_roots(&base, &["shop-a", "shop-b"]),
            base.join("user"),
            &[],
        );
        let list = discover(&roots);
        let state: Vec<(&str, bool, bool)> = list
            .scripts
            .iter()
            .map(|s| (s.id.as_str(), s.shadowed, s.editable))
            .collect();
        assert_eq!(
            state,
            [
                ("pkg-shop-a:facing.py", true, false),
                ("pkg-shop-a:only_a.py", true, false),
                ("pkg-shop-b:facing.py", true, false),
                ("user:facing.py", false, true),
                ("user:only_a.py", false, true),
            ]
        );
        // Without the user's copy of `facing.py`, the later package wins.
        roots.retain(|r| r.name != "user");
        let list = discover(&roots);
        let facing: Vec<(&str, bool)> = list
            .scripts
            .iter()
            .filter(|s| s.file_name == "facing.py")
            .map(|s| (s.id.as_str(), s.shadowed))
            .collect();
        assert_eq!(
            facing,
            [
                ("pkg-shop-a:facing.py", true),
                ("pkg-shop-b:facing.py", false)
            ]
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_package_script_resolves_but_is_not_editable_and_the_copy_shadows_it() {
        let base = scratch(
            "pkg-copy",
            &[
                ("shop-a/scripts/finish/chamfer.py", &header("Chamfer")),
                ("user/", ""),
            ],
        );
        let roots = roots_with_packages(&package_roots(&base, &["shop-a"]), base.join("user"), &[]);
        let script = resolve_id(&roots, "pkg-shop-a:finish/chamfer.py").unwrap();
        assert!(!script.editable);
        let refusal = editable_source(&script, "pkg-shop-a:finish/chamfer.py").unwrap_err();
        assert!(
            refusal.contains("a package script") && refusal.contains("copy it to the user folder")
        );
        // "Copy to user folder" works; the copy sits in the user folder and wins.
        let copy = copy_into(&base.join("user"), &script, "pkg-shop-a:finish/chamfer.py").unwrap();
        assert_eq!(copy, base.join("user/chamfer.py"));
        assert!(is_writable(&copy));
        let list = discover(&roots);
        let shadowed: Vec<(&str, bool)> = list
            .scripts
            .iter()
            .map(|s| (s.id.as_str(), s.shadowed))
            .collect();
        assert_eq!(
            shadowed,
            [
                ("pkg-shop-a:finish/chamfer.py", true),
                ("user:chamfer.py", false)
            ]
        );
        let _ = fs::remove_dir_all(&base);
    }

    /// A disabled package has no root: its id is "Unknown script folder" and nothing is listed.
    #[test]
    fn a_disabled_package_has_no_root() {
        let base = scratch(
            "pkg-off",
            &[
                ("on/scripts/a.py", &header("A")),
                ("off/scripts/b.py", &header("B")),
                ("user/", ""),
            ],
        );
        let enabled = crate::packages::script_roots(&base, &["off".to_string()]);
        let roots = roots_with_packages(&enabled, base.join("user"), &[]);
        assert_eq!(ids(&discover(&roots)), ["pkg-on:a.py"]);
        assert_eq!(
            resolve_id(&roots, "pkg-off:b.py").unwrap_err(),
            "Unknown script folder: pkg-off"
        );
        // Switched on again: back.
        let roots = roots_with_packages(
            &crate::packages::script_roots(&base, &[]),
            base.join("user"),
            &[],
        );
        assert_eq!(ids(&discover(&roots)), ["pkg-off:b.py", "pkg-on:a.py"]);
        assert!(resolve_id(&roots, "pkg-off:b.py").is_ok());
        let _ = fs::remove_dir_all(&base);
    }

    /// §6.9 rule 8: nothing inside a package is followed. A linked script and a linked group
    /// folder are neither listed nor resolved; the same links in a user folder keep working.
    #[cfg(unix)]
    #[test]
    fn a_link_inside_a_package_is_neither_listed_nor_resolved() {
        let base = scratch(
            "pkg-links",
            &[
                ("shop/scripts/real.py", &header("Real")),
                ("outside/leak.py", &header("Leak")),
                ("outside/grp/deep.py", &header("Deep")),
            ],
        );
        let scripts = base.join("shop/scripts");
        std::os::unix::fs::symlink(base.join("outside/leak.py"), scripts.join("linked.py"))
            .unwrap();
        std::os::unix::fs::symlink(base.join("outside/grp"), scripts.join("linkedgrp")).unwrap();
        // A link that stays inside the package is not followed either.
        std::os::unix::fs::symlink(scripts.join("real.py"), scripts.join("alias.py")).unwrap();
        let roots = roots_with_packages(&package_roots(&base, &["shop"]), base.join("user"), &[]);
        assert_eq!(ids(&discover(&roots)), ["pkg-shop:real.py"]);
        for id in [
            "pkg-shop:linked.py",
            "pkg-shop:alias.py",
            "pkg-shop:linkedgrp/deep.py",
        ] {
            assert_eq!(
                resolve_id(&roots, id).unwrap_err(),
                format!("Script not found: {id}"),
                "{id}"
            );
        }
        assert!(resolve_id(&roots, "pkg-shop:real.py").is_ok());
        // The user's own folder keeps following links, as before.
        let user = scratch("pkg-links-user", &[]);
        std::os::unix::fs::symlink(base.join("outside/leak.py"), user.join("linked.py")).unwrap();
        assert_eq!(
            ids(&discover(&[root("user", &user, true)])),
            ["user:linked.py"]
        );
        for d in [base, user] {
            let _ = fs::remove_dir_all(&d);
        }
    }

    /// A `scripts` folder that is itself a link gets no root, and one swapped in after the roots
    /// were built is refused at the id.
    #[cfg(unix)]
    #[test]
    fn a_package_scripts_folder_that_is_a_link_gets_no_root_and_does_not_resolve() {
        let base = scratch(
            "pkg-rootlink",
            &[("outside/a.py", &header("A")), ("shop/", "")],
        );
        std::os::unix::fs::symlink(base.join("outside"), base.join("shop/scripts")).unwrap();
        assert!(crate::packages::script_roots(&base, &[]).is_empty());
        let roots = roots_with_packages(&package_roots(&base, &["shop"]), base.join("user"), &[]);
        assert_eq!(
            resolve_id(&roots, "pkg-shop:a.py").unwrap_err(),
            "Script not found: pkg-shop:a.py"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn the_headers_of_all_packages_together_are_read_under_the_cap() {
        let big = format!("{}# padding\n", header("Big"));
        let base = scratch(
            "pkg-cap",
            &[
                ("a/scripts/one.py", &big),
                ("a/scripts/two.py", &big),
                ("b/scripts/three.py", &big),
                ("user/mine.py", &big),
            ],
        );
        let roots = roots_with_packages(&package_roots(&base, &["a", "b"]), base.join("user"), &[]);
        let one = big.len() as u64;
        // Room for two headers: the third script of the packages is listed, unread, with the reason.
        let list = discover_with_budget(&roots, one * 2);
        let state: Vec<(&str, bool, Option<&str>)> = list
            .scripts
            .iter()
            .map(|s| (s.id.as_str(), s.meta.is_some(), s.header_error.as_deref()))
            .collect();
        assert_eq!(
            state,
            [
                ("pkg-a:one.py", true, None),
                ("pkg-a:two.py", true, None),
                (
                    "pkg-b:three.py",
                    false,
                    Some(crate::packages::PACKAGES_CAP_ERROR)
                ),
                // The user's own folder is not part of the packages' budget.
                ("user:mine.py", true, None),
            ]
        );
        let _ = fs::remove_dir_all(&base);
    }

    // -- commands gEdit runs itself -------------------------------------------

    /// The built-in commands come first, one per command, by file name, with the ids their
    /// Python scripts had; nothing about them comes from a folder.
    #[test]
    fn the_built_in_commands_are_listed_first_from_their_embedded_headers() {
        let user = scratch("builtin-list", &[("a.py", &header("A"))]);
        let roots = [root("user", &user, true)];
        let listed = list(&roots, true);
        let expected: Vec<String> = gedit_nc::commands::NAMES
            .iter()
            .map(|name| format!("bundled:{name}.py"))
            .chain(["user:a.py".to_string()])
            .collect();
        assert_eq!(ids(&listed), expected);
        for entry in &listed.scripts[..gedit_nc::commands::NAMES.len()] {
            assert_eq!(entry.root, "bundled");
            assert_eq!(entry.group, None);
            assert_eq!(entry.id, format!("bundled:{}", entry.file_name));
            assert!(
                entry.built_in && !entry.editable && !entry.shadowed,
                "{entry:?}"
            );
            assert_eq!(entry.header_error, None, "{}", entry.id);
            assert!(!entry.meta.as_ref().expect("no meta").name.is_empty());
        }
        let tool_list = &listed.scripts[gedit_nc::commands::NAMES
            .iter()
            .position(|name| *name == "tool_list")
            .unwrap()];
        assert_eq!(
            tool_list.meta,
            parse_header(builtin::header_text("tool_list").unwrap()).meta
        );
        // The built-in commands have no folder.
        assert_eq!(
            listed
                .folders
                .iter()
                .map(|f| f.root.as_str())
                .collect::<Vec<_>>(),
            ["user"]
        );
        let _ = fs::remove_dir_all(&user);
    }

    /// `scripts.showBundled` off: the built-in commands are not listed, the folders are,
    /// and a built-in command still resolves by its id for a run.
    #[test]
    fn hidden_built_in_commands_are_not_listed_but_still_run_by_id() {
        let user = scratch("builtin-hidden", &[("a.py", &header("A"))]);
        let roots = [root("user", &user, true)];
        let listed = list(&roots, false);
        assert_eq!(ids(&listed), ["user:a.py"]);
        assert_eq!(listed.folders.len(), 1);
        assert_eq!(
            built_in_of_id("bundled:tool_list.py"),
            Some(Ok("tool_list"))
        );
        let _ = fs::remove_dir_all(&user);
    }

    /// A file named like a built-in command is the folder's own script: it runs with
    /// Python, does not shadow the command and is not shadowed by it. Shadowing among the
    /// folders is untouched.
    #[test]
    fn a_file_named_like_a_built_in_command_is_its_folders_own_script() {
        let base = scratch(
            "builtin-names",
            &[
                ("shop/scripts/tool_list.py", &header("Package's")),
                ("user/tool_list.py", &header("Mine")),
                ("user/turning/scale_feed.py", &header("Grouped")),
                ("extra/extents.py", &header("Extra's")),
            ],
        );
        let roots = roots_with_packages(
            &package_roots(&base, &["shop"]),
            base.join("user"),
            &[base.join("extra")],
        );
        let listed = list(&roots, true);
        let state: Vec<(&str, bool, bool)> = listed
            .scripts
            .iter()
            .filter(|s| {
                !s.built_in || ["tool_list.py", "extents.py"].contains(&s.file_name.as_str())
            })
            .map(|s| (s.id.as_str(), s.shadowed, s.built_in))
            .collect();
        assert_eq!(
            state,
            [
                ("bundled:extents.py", false, true),
                ("bundled:tool_list.py", false, true),
                ("pkg-shop:tool_list.py", true, false),
                ("user:tool_list.py", false, false),
                ("user:turning/scale_feed.py", false, false),
                ("extra0:extents.py", false, false),
            ]
        );
        // The file resolves as a file; the built-in id names the command, not a file.
        assert!(resolve_id(&roots, "user:tool_list.py").is_ok());
        assert_eq!(built_in_of_id("user:tool_list.py"), None);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_built_in_id_names_a_command_and_never_a_file() {
        for name in gedit_nc::commands::NAMES {
            assert_eq!(
                built_in_of_id(&format!("bundled:{name}.py")),
                Some(Ok(name))
            );
        }
        for id in [
            "bundled:gedit_nc.py",
            "bundled:tool_list",
            "bundled:turning/tool_list.py",
            "bundled:nothing.py",
            "bundled:",
        ] {
            assert_eq!(
                built_in_of_id(id),
                Some(Err(format!("Script not found: {id}"))),
                "{id}"
            );
        }
        for id in ["user:tool_list.py", "bundledx:tool_list.py", "tool_list.py"] {
            assert_eq!(built_in_of_id(id), None, "{id}");
        }
        // There is no file behind one: resolving, editing and copying all say so.
        let dir = scratch("builtin-nofile", &[("tool_list.py", &header("Mine"))]);
        let roots = roots_in(dir.clone(), &[]);
        assert_eq!(
            resolve_id(&roots, "bundled:tool_list.py").unwrap_err(),
            "bundled:tool_list.py is built into gEdit; there is no script file"
        );
        assert_eq!(
            refuse_built_in("bundled:tool_list.py", "copy").unwrap_err(),
            "bundled:tool_list.py is built into gEdit; there is no script file to copy"
        );
        assert_eq!(
            refuse_built_in("bundled:tool_list.py", "edit").unwrap_err(),
            "bundled:tool_list.py is built into gEdit; there is no script file to edit"
        );
        assert_eq!(refuse_built_in("user:tool_list.py", "copy"), Ok(()));
        assert_eq!(refuse_built_in("pkg-shop:a.py", "edit"), Ok(()));
        let _ = fs::remove_dir_all(&dir);
    }
}
