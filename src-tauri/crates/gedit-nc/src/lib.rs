//! gEdit's NC readers and transforms in Rust.
//!
//! The port of the bundled Python scripts (`src-tauri/resources/scripts`), so that the
//! built-in commands work on a machine without Python. The Python stays in the repository as
//! the oracle the tests compare this crate against.
//!
//! Stage 1 of the port, everything a command reads a program with:
//!
//! * [`re`]: regular expressions with the semantics of Python's `re`, for profile patterns;
//! * [`json`]: JSON that keeps the order of keys and writes what Python's `json` writes;
//! * [`lex`]: the lexer (`_nc_lex.py`): profiles, tokens, comment masking and numbers;
//! * [`decimal`]: exact decimal numbers with the arithmetic of Python's `decimal`;
//! * [`machine`]: how the control reads numbers (`_nc_machine.py`);
//! * [`modal`]: the modal interpreter, the feed mode tracker and the rotary axes
//!   (`_nc_modal.py`);
//! * [`channels`]: the channels of a document (`_nc_channels.py`);
//! * [`script`]: the context, the input and the results of a command (`gedit_nc.py`).
//!
//! And the first commands (stage 2), which the app runs in-process instead of the script:
//!
//! * [`block`]: what the word commands share, a block read to its end (`_nc_block.py`);
//! * [`tool_list`], [`scale_feed`], [`scale_speed`], [`address_arithmetic`], [`program_checks`]:
//!   the commands;
//! * [`commands`]: the commands by name, for the app and for `gedit-nc run <command>`.

pub mod address_arithmetic;
pub mod block;
pub mod channels;
pub mod commands;
pub mod decimal;
pub mod json;
pub mod lex;
pub mod machine;
pub mod modal;
pub mod program_checks;
pub mod re;
pub mod scale_feed;
pub mod scale_speed;
pub mod script;
pub mod tool_list;
mod unicode_names;
