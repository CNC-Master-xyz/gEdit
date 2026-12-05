//! The built-in commands this crate runs itself, by the file name of the Python script each
//! of them replaces (`tool_list` for `tool_list.py`).

use crate::json::Json;
use crate::script::Outcome;
use crate::{
    address_arithmetic, expand_cycles, extents, mirror, program_checks, rotate, scale_feed,
    scale_speed, time_estimate, tool_list, translate,
};

/// The commands that run in Rust, by script name without its extension.
pub const NAMES: [&str; 11] = [
    "address_arithmetic",
    "expand_cycles",
    "extents",
    "mirror",
    "program_checks",
    "rotate",
    "scale_feed",
    "scale_speed",
    "time_estimate",
    "tool_list",
    "translate",
];

/// Runs the command `name` over `lines` (the input, split at `\n`) with the script context
/// `context`. `None` for a command this crate does not have.
pub fn run(name: &str, context: &Json, lines: &[String]) -> Option<Outcome> {
    match name {
        "address_arithmetic" => Some(address_arithmetic::run(context, lines)),
        "expand_cycles" => Some(expand_cycles::run(context, lines)),
        "extents" => Some(extents::run(context, lines)),
        "mirror" => Some(mirror::run(context, lines)),
        "program_checks" => Some(program_checks::run(context, lines)),
        "rotate" => Some(rotate::run(context, lines)),
        "scale_feed" => Some(scale_feed::run(context, lines)),
        "scale_speed" => Some(scale_speed::run(context, lines)),
        "time_estimate" => Some(time_estimate::run(context, lines)),
        "tool_list" => Some(tool_list::run(context, lines)),
        "translate" => Some(translate::run(context, lines)),
        _ => None,
    }
}
