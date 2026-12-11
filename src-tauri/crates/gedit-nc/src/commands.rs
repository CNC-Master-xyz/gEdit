//! The built-in commands, in one list: the name, the form and the run of each.
//!
//! This list is the only list of the built-in commands. The app offers each command in the
//! Scripts listing with the id `bundled:<name>.py` and the form of its header. `gedit-nc run
//! <command>` runs one from a shell. The tests run them by name.
//!
//! The form of a command is a `# /// gedit` header block in the file `<name>.header`, next
//! to the command's module. The crate does not read the header. The app reads it with the
//! same header reader as the header of a user script, so one grammar describes every form.
//! The headers are LF on every checkout (`.gitattributes` pins `*.header` here).

use crate::json::Json;
use crate::script::Outcome;
use crate::{
    address_arithmetic, expand_cycles, extents, mirror, program_checks, rotate, scale_feed,
    scale_speed, time_estimate, tool_list, translate,
};

/// One built-in command.
pub struct Command {
    /// The name, the file name of the Python script the command replaced without its
    /// extension (`tool_list` for `tool_list.py`). The app's id of the command is built from
    /// it, so it never changes.
    pub name: &'static str,
    /// The form of the command: the `# /// gedit` header block, LF, as the app reads it.
    pub header: &'static str,
    run: fn(&Json, &[String]) -> Outcome,
}

/// Every built-in command, in the order of the Scripts listing: by file name (`<name>.py`),
/// case-insensitively, which is the order the commands had as script files in a folder.
pub const COMMANDS: [Command; 11] = [
    Command {
        name: "address_arithmetic",
        header: include_str!("address_arithmetic.header"),
        run: address_arithmetic::run,
    },
    Command {
        name: "expand_cycles",
        header: include_str!("expand_cycles.header"),
        run: expand_cycles::run,
    },
    Command {
        name: "extents",
        header: include_str!("extents.header"),
        run: extents::run,
    },
    Command {
        name: "mirror",
        header: include_str!("mirror.header"),
        run: mirror::run,
    },
    Command {
        name: "program_checks",
        header: include_str!("program_checks.header"),
        run: program_checks::run,
    },
    Command {
        name: "rotate",
        header: include_str!("rotate.header"),
        run: rotate::run,
    },
    Command {
        name: "scale_feed",
        header: include_str!("scale_feed.header"),
        run: scale_feed::run,
    },
    Command {
        name: "scale_speed",
        header: include_str!("scale_speed.header"),
        run: scale_speed::run,
    },
    Command {
        name: "time_estimate",
        header: include_str!("time_estimate.header"),
        run: time_estimate::run,
    },
    Command {
        name: "tool_list",
        header: include_str!("tool_list.header"),
        run: tool_list::run,
    },
    Command {
        name: "translate",
        header: include_str!("translate.header"),
        run: translate::run,
    },
];

/// The names of [`COMMANDS`], in the same order.
pub const NAMES: [&str; COMMANDS.len()] = {
    let mut names = [""; COMMANDS.len()];
    let mut at = 0;
    while at < COMMANDS.len() {
        names[at] = COMMANDS[at].name;
        at += 1;
    }
    names
};

/// The built-in command called `name` (`tool_list`), or `None` when there is no such command.
pub fn command(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| command.name == name)
}

/// Runs the command `name` over `lines` (the input, split at `\n`) with the script context
/// `context`. `None` for a command this crate does not have.
pub fn run(name: &str, context: &Json, lines: &[String]) -> Option<Outcome> {
    command(name).map(|command| (command.run)(context, lines))
}
