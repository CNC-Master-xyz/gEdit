//! The demo scripts: a few small Python scripts gEdit can put into one of the user's own
//! script folders, to show how a script of one's own is written.
//!
//! gEdit ships no scripts that run (the commands it offers are built in, see
//! [`super::builtin`]), so these are not installed by default and are not run from inside
//! the app: `script_demos_install` writes them, on the user's request, into the subfolder
//! [`DEMOS_DIR_NAME`] of the user folder or of an extra folder, where they are the user's
//! files like any other — listed as the group `demos`, editable, run with the user's Python.
//!
//! The rules, which are the care `create_script` and `copy_into` in [`super::discovery`]
//! take:
//!
//! - **Nothing is ever overwritten.** Every file is written with `create_new`; a name that
//!   is taken, by the user's own edited copy or by anything else, is skipped and reported.
//!   So installing again restores a deleted demo and leaves a changed one alone.
//! - **No link is followed out of the root.** A `demos` that is a link (a symlink, or on
//!   Windows any reparse point such as a junction) or that is not a folder is refused, and
//!   the folder that is written into must canonicalize to a place under the canonical root.
//!   `create_new` does not write through a link of a file's name either.
//! - The files are written as they are embedded, in LF. `.gitattributes` pins the folder
//!   they are embedded from to LF, and a CRLF that reaches the build anyway (a checkout
//!   made before that rule, a file saved by a Windows editor and not committed yet) is
//!   folded to LF on the way out, so what the user gets never depends on the build machine.
//!
//! The pure work is [`install_demos`], which takes a plain folder, so the rules are tested
//! against a scratch folder rather than an app handle.

use std::borrow::Cow;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::Serialize;
use tauri::AppHandle;

use super::discovery;
use crate::paths;
use crate::userfiles;

/// The subfolder of a script root the demos are written into. One level down, so the walk
/// lists them as the group `demos`.
pub const DEMOS_DIR_NAME: &str = "demos";

/// The demo files, by file name, as they are embedded.
pub const FILES: [(&str, &str); 7] = [
    (
        "fanuc_tool_count.py",
        include_str!("../../demo-scripts/fanuc_tool_count.py"),
    ),
    (
        "fanuc_feed_check.py",
        include_str!("../../demo-scripts/fanuc_feed_check.py"),
    ),
    (
        "fanuc_add_header_comment.py",
        include_str!("../../demo-scripts/fanuc_add_header_comment.py"),
    ),
    (
        "heidenhain_tool_count.py",
        include_str!("../../demo-scripts/heidenhain_tool_count.py"),
    ),
    (
        "heidenhain_feed_check.py",
        include_str!("../../demo-scripts/heidenhain_feed_check.py"),
    ),
    (
        "heidenhain_summary.py",
        include_str!("../../demo-scripts/heidenhain_summary.py"),
    ),
    ("README.md", include_str!("../../demo-scripts/README.md")),
];

/// What `script_demos_install` answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DemoInstall {
    /// The `demos` folder, in the ordinary spelling (`paths::plain`), as the other script
    /// commands hand paths out.
    pub folder: String,
    /// The file names that were written.
    pub written: Vec<String>,
    /// The file names that were already there and were left as they are.
    pub skipped: Vec<String>,
}

/// Writes the demo scripts into the `demos` subfolder of the script root `root` (`user` or
/// `extra<N>`), creating it when it is missing, and never overwriting a file.
///
/// Only an editable root takes them: a package's folder belongs to the package, and the
/// built-in commands (`bundled`) have no folder. Nothing is granted to the fs scope: the
/// answer is a folder to show, and a demo is opened for editing through
/// `script_source_path` like any other script of the user's.
#[tauri::command]
pub fn script_demos_install(app: AppHandle, root: String) -> Result<DemoInstall, String> {
    let roots = discovery::roots(&app)?;
    let target = roots
        .iter()
        .find(|candidate| candidate.name == root && candidate.editable)
        .ok_or_else(|| format!("Demo scripts cannot be installed into {root}"))?;
    // The user folder is gEdit's own and is created at startup; it is created here as well,
    // as `script_new` does, in case it was removed since. An extra folder is the user's and
    // has to be there: a share that is not mounted today must not get a local folder.
    if target.name == "user" {
        fs::create_dir_all(&target.dir).map_err(|err| format!("{root}: {err}"))?;
    }
    install_demos(&target.dir)
}

/// The body of [`script_demos_install`]: the demos into `<root>/demos`.
pub fn install_demos(root: &Path) -> Result<DemoInstall, String> {
    if !root.is_dir() {
        return Err(format!(
            "The script folder is not available: {}",
            root.display()
        ));
    }
    let demos = root.join(DEMOS_DIR_NAME);
    let refused = |why: &str| format!("{}: {why}", paths::plain(&demos).display());
    match fs::symlink_metadata(&demos) {
        Ok(meta) if userfiles::is_link(&meta) => {
            return Err(refused("is a link; gEdit does not write through it"))
        }
        Ok(meta) if !meta.is_dir() => return Err(refused("exists and is not a folder")),
        Ok(_) => {}
        // `create_dir`, not `create_dir_all`: the root is there, and a name taken between
        // the look above and this is an error rather than something to walk into.
        Err(err) if err.kind() == ErrorKind::NotFound => {
            fs::create_dir(&demos).map_err(|err| refused(&err.to_string()))?
        }
        Err(err) => return Err(refused(&err.to_string())),
    }
    // The look above is at `demos` itself; this is what keeps a root reached through a
    // link that was swapped since, or anything else that would put the folder elsewhere,
    // from being written into.
    let canonical_root = fs::canonicalize(root).map_err(|err| refused(&err.to_string()))?;
    let canonical_demos = fs::canonicalize(&demos).map_err(|err| refused(&err.to_string()))?;
    if !canonical_demos.starts_with(&canonical_root) {
        return Err(refused("leads out of the script folder"));
    }

    let mut written = Vec::new();
    let mut skipped = Vec::new();
    for (name, contents) in FILES {
        match discovery::write_new_file(&demos.join(name), lf(contents).as_bytes()) {
            Ok(()) => written.push(name.to_string()),
            Err(err) if err.kind() == ErrorKind::AlreadyExists => skipped.push(name.to_string()),
            Err(err) => return Err(format!("{name}: {err}")),
        }
    }
    Ok(DemoInstall {
        folder: paths::plain(&demos).to_string_lossy().into_owned(),
        written,
        skipped,
    })
}

/// `text` with every CRLF folded to LF (see the module comment).
fn lf(text: &str) -> Cow<'_, str> {
    if text.contains("\r\n") {
        Cow::Owned(text.replace("\r\n", "\n"))
    } else {
        Cow::Borrowed(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("gedit-demos-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn names() -> Vec<String> {
        FILES.iter().map(|(name, _)| name.to_string()).collect()
    }

    #[test]
    fn the_demos_are_written_once_and_never_overwritten() {
        let root = scratch("install");
        let first = install_demos(&root).unwrap();
        assert_eq!(first.written, names());
        assert!(first.skipped.is_empty());
        assert_eq!(
            first.folder,
            paths::plain(&root.join(DEMOS_DIR_NAME)).to_string_lossy()
        );
        for (name, contents) in FILES {
            let bytes = fs::read(root.join(DEMOS_DIR_NAME).join(name)).unwrap();
            assert_eq!(bytes, lf(contents).as_bytes(), "{name}");
            assert!(!bytes.contains(&b'\r'), "{name} was written with a CR");
        }

        // The user changed one and deleted another: the change stays, the deleted one is back.
        let demos = root.join(DEMOS_DIR_NAME);
        fs::write(demos.join("fanuc_tool_count.py"), "# mine\n").unwrap();
        fs::remove_file(demos.join("README.md")).unwrap();
        let second = install_demos(&root).unwrap();
        assert_eq!(second.written, ["README.md"]);
        assert_eq!(second.skipped.len(), FILES.len() - 1);
        assert!(second.skipped.contains(&"fanuc_tool_count.py".to_string()));
        assert_eq!(
            fs::read_to_string(demos.join("fanuc_tool_count.py")).unwrap(),
            "# mine\n"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_user_file_already_in_demos_is_kept() {
        let root = scratch("kept");
        let demos = root.join(DEMOS_DIR_NAME);
        fs::create_dir_all(&demos).unwrap();
        fs::write(demos.join("heidenhain_summary.py"), "print('mine')\n").unwrap();
        fs::write(demos.join("other.py"), "print('other')\n").unwrap();
        let install = install_demos(&root).unwrap();
        assert_eq!(install.skipped, ["heidenhain_summary.py"]);
        assert_eq!(install.written.len(), FILES.len() - 1);
        assert_eq!(
            fs::read_to_string(demos.join("heidenhain_summary.py")).unwrap(),
            "print('mine')\n"
        );
        assert_eq!(
            fs::read_to_string(demos.join("other.py")).unwrap(),
            "print('other')\n"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_demos_that_is_not_a_folder_or_a_missing_root_is_refused() {
        let root = scratch("not-a-folder");
        fs::write(root.join(DEMOS_DIR_NAME), "a file").unwrap();
        let err = install_demos(&root).unwrap_err();
        assert!(err.contains("not a folder"), "{err}");
        assert_eq!(
            fs::read_to_string(root.join(DEMOS_DIR_NAME)).unwrap(),
            "a file"
        );
        let err = install_demos(&root.join("missing")).unwrap_err();
        assert!(err.contains("not available"), "{err}");
        assert!(!root.join("missing").exists());
        let _ = fs::remove_dir_all(&root);
    }

    /// A `demos` that is a link is refused, wherever it points, and nothing is written
    /// at the other end.
    #[cfg(unix)]
    #[test]
    fn a_demos_that_is_a_link_is_refused() {
        let root = scratch("link");
        let outside = scratch("link-outside");
        std::os::unix::fs::symlink(&outside, root.join(DEMOS_DIR_NAME)).unwrap();
        let err = install_demos(&root).unwrap_err();
        assert!(err.contains("is a link"), "{err}");
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
        // A link of a demo's name inside `demos` is not written through either.
        fs::remove_file(root.join(DEMOS_DIR_NAME)).unwrap();
        fs::create_dir(root.join(DEMOS_DIR_NAME)).unwrap();
        std::os::unix::fs::symlink(
            outside.join("target.py"),
            root.join(DEMOS_DIR_NAME).join("README.md"),
        )
        .unwrap();
        let install = install_demos(&root).unwrap();
        assert_eq!(install.skipped, ["README.md"]);
        assert!(!outside.join("target.py").exists());
        for dir in [root, outside] {
            let _ = fs::remove_dir_all(&dir);
        }
    }

    /// The Windows half: a junction is a reparse point, and is refused like a symlink.
    /// `mklink /J` needs no privilege, unlike a symlink.
    #[cfg(windows)]
    #[test]
    fn a_demos_that_is_a_junction_is_refused() {
        let root = scratch("junction");
        let outside = scratch("junction-outside");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(root.join(DEMOS_DIR_NAME))
            .arg(&outside)
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
        let err = install_demos(&root).unwrap_err();
        assert!(err.contains("is a link"), "{err}");
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
        let _ = fs::remove_dir(root.join(DEMOS_DIR_NAME));
        for dir in [root, outside] {
            let _ = fs::remove_dir_all(&dir);
        }
    }

    /// The embedded files are LF, as they are written.
    #[test]
    fn line_ends_are_folded_to_lf() {
        assert_eq!(lf("a\r\nb\n"), "a\nb\n");
        assert_eq!(lf("a\nb\n"), "a\nb\n");
        assert!(matches!(lf("a\n"), Cow::Borrowed(_)));
        for (name, contents) in FILES {
            assert!(!contents.trim().is_empty(), "{name} is empty");
        }
    }
}
