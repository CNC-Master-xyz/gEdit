//! Threads that keep the speed and the feed they run at, the way a tap does.
//!
//! On a Mazak in G-code series T (its code file is the only one with `G110`) the axes follow the spindle
//! while a thread is cut, also under `G98`, and the speed has to be the same from the first pass to
//! the last (EIA/ISO programming manual H740PB0031E, PDF pages 100-101). So Scale Feed Rates,
//! Scale Spindle Speeds and Address Arithmetic leave both and list them. The other dialects scale
//! the speed of a thread block and warn; that is not changed here.

use crate::block::{BlockFlags, BlockLine};
use crate::code_entry::CodeEntries;
use crate::json::Json;
use crate::lex::{Kind, Token};
use crate::modal::py_str;
use crate::run;

/// The group of `G110` and `G111`, which only the code file of series T has. A code file that a user
/// bases on it has them too.
const SERIES_T: &str = "crossControl";

/// The threading codes of that file. None of them is a tapping code in any shipped dialect whose
/// taps are marked, so a mark with one of them is a thread's.
pub const THREADS: [&str; 5] = ["G1.1", "G32", "G34", "G76", "G92"];

/// Whether the threads of this code database keep the speed and the feed they run at.
pub fn kept_by(codes: &CodeEntries) -> bool {
    let series_t = |entry: &Json| entry.get("group").as_str() == Some(SERIES_T);
    codes.json().iter().any(series_t)
}

/// Why gEdit cannot tell which speed of the program a tap or a thread runs at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsettled {
    /// The program starts more than one spindle, and all share the word `S` (MX, PDF pages 462, 478).
    Spindles,
    /// An `S` stands beside an `M` code the code file does not know, so it may be the speed of
    /// another spindle: which codes start one is up to the machine.
    UnknownCode,
    /// The other turret has a part of its own in the same file, and both can work on one spindle
    /// (MX, PDF pages 481-482).
    Parts,
}

/// Why a speed stays that a tap or a thread may run at. It names no speed as the one that does.
/// `unknown` is the code of [`Unsettled::UnknownCode`], as written.
pub fn unsettled_text(
    word: &str,
    code: &str,
    line: i64,
    why: Unsettled,
    unknown: Option<&str>,
) -> String {
    let beside = format!(
        "gEdit does not know {}, which stands with an S. It may start another spindle, and all \
         spindles share the word S",
        unknown.unwrap_or("an M code")
    );
    let reason = match why {
        Unsettled::Spindles => {
            "the program starts more than one spindle, and they share the word S"
        }
        Unsettled::UnknownCode => beside.as_str(),
        Unsettled::Parts => {
            "the file has a part for each turret, and both can work on the same spindle"
        }
    };
    let kind = if names(code) { "threading" } else { "tapping" };
    format!(
        "{} may be the speed of the {} block on line {} ({}): {}. gEdit cannot tell which S it runs \
         at, so every speed it could be is left as written. Change them by hand where no tap and no \
         thread runs at them.",
        word, kind, line, code, reason
    )
}

/// The lead or the tapping feed a block writes itself, for a command that changes numbers.
pub fn own_lead_text(code: &str) -> String {
    if names(code) {
        format!("the lead of the thread ({code}), so it is left as written")
    } else {
        format!(
            "the feed of a tap ({code}), which follows from its speed and its pitch, so it is left as written"
        )
    }
}

/// Whether the text could hold one of the threading codes.
pub fn names(code: &str) -> bool {
    THREADS.contains(&code)
}

/// The threading code a block cuts with: one it writes, or one in force while an axis moves.
pub fn code_in(flags: &BlockFlags, codes: &CodeEntries, moves: bool) -> Option<String> {
    let written = flags.written.iter().map(|(entry, _)| *entry);
    let mut written = written.filter(|entry| codes.of(entry).pitch_feed);
    if let Some(entry) = written.next() {
        return Some(py_str(entry.get("code")));
    }
    if !moves || !flags.pitch_feed {
        return None;
    }
    let active = flags.active_cycle.as_ref().or(flags.pitch_mode.as_ref());
    active.filter(|code| names(code)).cloned()
}

/// Whether the block writes a lead of its own under `E`, so that the feed in force is not its lead.
pub fn block_writes_lead(entry: Option<&Json>, block: &[BlockLine]) -> bool {
    let is_e = |token: &Token| {
        let address = token.address.as_deref().unwrap_or("");
        token.kind == Kind::Word && address.eq_ignore_ascii_case("E")
    };
    let written = block.iter().any(|line| line.tokens.iter().any(is_e));
    written
        && run::entry_params(entry)
            .iter()
            .any(|param| param.get("address").as_str() == Some("E"))
}

/// The threading code whose lead an `E` word is, where threads keep their words.
pub fn lead_of(token: &Token, flags: &BlockFlags, codes: &CodeEntries) -> Option<String> {
    let lead = token.kind == Kind::Word
        && token.value.is_some()
        && token
            .address
            .as_deref()
            .is_some_and(|at| at.eq_ignore_ascii_case("E"));
    if !lead || !kept_by(codes) {
        return None;
    }
    code_in(flags, codes, true).filter(|code| names(code))
}

/// What a lead under `E` is: left and listed.
pub fn lead_text(word: &str, code: &str) -> String {
    format!(
        "{} is the lead of the thread, or its threads per inch ({}), not a feed rate, so it is not \
         scaled: scaling it would cut a different thread.",
        word, code
    )
}

/// Why the speed of a thread stays, for a word in the block (`here`) or in force above it. `is` says
/// how sure that is ([`crate::tap_words::Mark::is`]).
pub fn speed_text(word: &str, code: &str, line: i64, here: bool, is: &str) -> String {
    let place = if here {
        format!("{} is the speed of a threading block ({})", word, code)
    } else {
        format!(
            "{} {} the speed in force when the threading block on line {} ({}) runs",
            word, is, line, code
        )
    };
    format!(
        "{}. The feed of a thread follows from the speed and the lead, and every pass has to run at \
         the same speed, so the speed is left as written. Change it by hand, for all passes, if the \
         thread should be cut at another speed.",
        place
    )
}

/// Why the feed in force at a thread stays.
pub fn feed_text(word: &str, code: &str, line: i64, is: &str) -> String {
    format!(
        "{} {} the feed in force when the threading block on line {} ({}) runs, and that block writes \
         no lead of its own. It may be the lead of the thread, so it is left as written. The other \
         moves that run at this feed keep it too: write the thread a lead of its own to scale them.",
        word, is, line, code
    )
}
