//! The commands gEdit runs itself, and the headers that describe them.
//!
//! Every command of the Rust port (`gedit_nc::commands::NAMES`) is offered in the Scripts
//! menu like a script: a name, a description, a parameter form, an input and an output mode,
//! profiles. That description is the `# /// gedit` header the command's Python script used to
//! carry, and it is still that header, byte for byte: one `builtin/<name>.header` file per
//! command, embedded here with `include_str!` and read by the same
//! [`parse_header`](super::meta::parse_header) a user script's header goes through. So the
//! form a built-in command shows is written in the same grammar as any other, and nothing
//! about it is read from the disk at run time: gEdit ships no script files at all.
//!
//! The headers are LF on every checkout (`.gitattributes` pins `*.header` here), so the text
//! a command is described by does not depend on the machine that built the app.
//!
//! When the header of a command changes, the `.header` file changes with it; the test below
//! keeps the set of headers and the set of commands the same.

use super::meta::{parse_header, Header};

/// The root of a built-in command's script id: `bundled:tool_list.py`.
///
/// The name is the one the folder of bundled Python scripts had in earlier versions, kept on purpose: the webview keeps
/// the last run, the per-script settings and the favourites by id, and an id that changed
/// would lose all three for every user.
pub const ROOT: &str = "bundled";

/// Every built-in command and its header, by command name, in the order of the Scripts
/// listing: by file name (`<name>.py`), case-insensitively, which is the order the commands
/// had when they were script files in a folder.
pub const HEADERS: [(&str, &str); 11] = [
    (
        "address_arithmetic",
        include_str!("builtin/address_arithmetic.header"),
    ),
    (
        "expand_cycles",
        include_str!("builtin/expand_cycles.header"),
    ),
    ("extents", include_str!("builtin/extents.header")),
    ("mirror", include_str!("builtin/mirror.header")),
    (
        "program_checks",
        include_str!("builtin/program_checks.header"),
    ),
    ("rotate", include_str!("builtin/rotate.header")),
    ("scale_feed", include_str!("builtin/scale_feed.header")),
    ("scale_speed", include_str!("builtin/scale_speed.header")),
    (
        "time_estimate",
        include_str!("builtin/time_estimate.header"),
    ),
    ("tool_list", include_str!("builtin/tool_list.header")),
    ("translate", include_str!("builtin/translate.header")),
];

/// The built-in command called `name` (`tool_list`), as the `'static` name the runner
/// takes, or `None` when gEdit has no such command.
pub fn command(name: &str) -> Option<&'static str> {
    HEADERS
        .iter()
        .find(|(command, _)| *command == name)
        .map(|(command, _)| *command)
}

/// The header text of the built-in command `name`, or `None` when there is no such command.
pub fn header_text(name: &str) -> Option<&'static str> {
    HEADERS
        .iter()
        .find(|(command, _)| *command == name)
        .map(|(_, header)| *header)
}

/// The parsed header of the built-in command `name`. A name gEdit does not have gives the
/// header of an empty file: no meta and no error.
pub fn header(name: &str) -> Header {
    parse_header(header_text(name).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The port stands in for a script by its name, so a command without a header would be
    /// one the menu cannot offer, and a header without a command one that cannot run.
    #[test]
    fn every_command_has_an_embedded_header_and_every_header_a_command() {
        for name in gedit_nc::commands::NAMES {
            let header = header(name);
            assert_eq!(header.error, None, "{name}");
            let meta = header
                .meta
                .unwrap_or_else(|| panic!("{name} has no header"));
            assert!(!meta.name.trim().is_empty(), "{name} has no name");
            assert_eq!(command(name), Some(name));
        }
        for (name, _) in HEADERS {
            assert!(
                gedit_nc::commands::NAMES.contains(&name),
                "the header {name} has no command"
            );
        }
        assert_eq!(HEADERS.len(), gedit_nc::commands::NAMES.len());
        assert_eq!(command("gedit_nc"), None);
        assert_eq!(command("tool_list.py"), None);
        assert_eq!(header("nothing").meta, None);
    }

    /// The header is the block alone, as `parse_header` finds it, in LF.
    #[test]
    fn a_header_is_the_block_alone_in_lf() {
        for (name, text) in HEADERS {
            assert!(text.starts_with("# /// gedit\n"), "{name}");
            assert!(text.ends_with("\n# ///\n"), "{name}");
            assert!(!text.contains('\r'), "{name} has a CR");
        }
    }

    /// The listing shows the built-in commands in the order of the file names they had as
    /// scripts: by file name, case-insensitively.
    #[test]
    fn the_headers_are_in_the_listing_order() {
        let names: Vec<String> = HEADERS
            .iter()
            .map(|(name, _)| format!("{name}.py").to_lowercase())
            .collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
    }
}
