//! gEdit's NC readers and transforms in Rust.
//!
//! The port of the Python scripts the app used to bundle, so that the built-in commands work
//! on a machine without Python. The Python files became the oracle of the port, and the
//! oracle is retired (AD-60): the crate's own tests and the recorded fixtures
//! (`tests/fixtures/recorded`) hold the commands now.
//!
//! A comment in this crate that names a Python file (`_nc_lex.py`, `scale_feed.py`, …) or a
//! function of one means that file as it was under `tests/python/oracle` at commit `d769a11`,
//! the last commit that has the oracle. The rules and their reasons are stated there in full
//! where this crate only follows them.
//!
//! Stage 1 of the port, everything a command reads a program with:
//!
//! * [`re`]: regular expressions with the semantics of Python's `re`, for profile patterns;
//! * [`json`]: JSON that keeps the order of keys and writes what Python's `json` writes;
//! * [`code_entry`]: the code database, its data marks read once per run;
//! * [`lex`]: the lexer (`_nc_lex.py`): profiles, tokens, comment masking and numbers;
//! * [`data_entry`]: the lines whose words are data for the control (Fanuc `G10 L52` … `G11`);
//! * [`decimal`]: exact decimal numbers with the arithmetic of Python's `decimal`;
//! * [`machine`]: how the control reads numbers (`_nc_machine.py`);
//! * [`modal`]: the modal interpreter, the feed mode tracker and the rotary axes
//!   (`_nc_modal.py`);
//! * [`channels`]: the channels of a document (`_nc_channels.py`);
//! * [`script`]: the context, the input and the results of a command (`gedit_nc.py`).
//!
//! And the first commands (stage 2), which the app runs in-process instead of the script:
//!
//! * [`run`]: the run frame, the start and the end of every command's run, and the plane run of
//!   rotate and mirror (`_nc_run.py`);
//! * [`block`]: the words of a block, a block read to its end (`_nc_block.py`);
//! * [`path`]: the tool path of a program, line by line (`_nc_path.py`); [`walker`]: the path
//!   through subprogram calls, rotary tilt and drilling holes, for Extents and the Backplot;
//! * [`geom`]: what a word of a block means for a shift, a turn or a mirror, and how it is
//!   written back (`_nc_geom.py`); [`cycles`]: a drilling cycle as the moves it stands for
//!   (`_nc_cycles.py`);
//! * [`tool_list`], [`scale_feed`], [`scale_speed`], [`address_arithmetic`], [`program_checks`],
//!   [`translate`], [`rotate`], [`mirror`], [`extents`], [`expand_cycles`], [`time_estimate`]:
//!   the commands;
//! * [`commands`]: the commands by name, for the app and for `gedit-nc run <command>`.
//!
//! And what the app draws with, which no Python script has:
//!
//! * [`backplot`]: the tool path of a whole document as lines and arcs, with what could not
//!   be drawn and why (the app's `backplot_compute`).

pub mod address_arithmetic;
pub mod backplot;
pub mod block;
mod brother_blocks;
mod carried;
pub mod channels;
mod check_ways;
pub mod code_entry;
pub mod commands;
pub mod control_names;
pub mod corner;
pub mod cycles;
pub mod data_entry;
pub mod decimal;
mod defined_threads;
pub mod expand_cycles;
pub mod extents;
pub mod geom;
mod height;
mod in_force;
pub mod json;
pub mod lex;
pub mod machine;
mod mid_skip;
pub mod mirror;
pub mod modal;
mod named_spindles;
mod outside;
pub mod path;
pub mod program_checks;
pub mod re;
pub mod rotate;
pub mod run;
pub mod scale_feed;
pub mod scale_speed;
pub mod script;
mod sinumerik_words;
mod spindles;
mod tap_search;
mod tap_words;
mod thread_words;
pub mod time_estimate;
pub mod tool_list;
pub mod translate;
mod unicode_names;
mod unread;
mod unseen;
pub mod walker;
mod ways;
mod word_marks;
