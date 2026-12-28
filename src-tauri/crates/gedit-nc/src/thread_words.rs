//! Threads that keep the speed and the feed they run at, the way a tap does.
//!
//! A thread that writes no lead of its own can take the feed in force as its lead, on every
//! control, so Scale Feed Rates and Address Arithmetic leave that feed ([`is_thread`],
//! [`lead_source`]).
//!
//! On a Mazak in G-code series T (its code file is the only one with `G110`) the axes follow the spindle
//! while a thread is cut, also under `G98`, and the speed has to be the same from the first pass to
//! the last (EIA/ISO programming manual H740PB0031E, PDF pages 100-101). So Scale Feed Rates,
//! Scale Spindle Speeds and Address Arithmetic leave both and list them. The other dialects scale
//! the speed of a thread block and warn, and leave the feed only.

use crate::block::{BlockFlags, BlockLine};
use crate::code_entry::{params_of, CodeEntries};
use crate::json::Json;
use crate::lex::{Kind, Token};
use crate::modal::py_str;
use crate::run;
use crate::tap_words::Source;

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

/// Whether the code cuts a thread and is no tap, on this kind of machine or on another one. A cycle
/// that is defined and called (Heidenhain) names its pitch itself.
pub fn is_thread(entry: &Json, codes: &CodeEntries) -> bool {
    let read = codes.of(entry);
    read.pitch_feed
        && !read.tapping
        && !read.tapping_elsewhere
        && read.sets.text("cycle") != Some("define")
}

/// Whether a setting of the control makes the code a thread along an arc or something else (Fanuc
/// lathe `G36`: parameter 3405 bit 3, 16/18-TB operator's manual B-63524EN-01, p. 103).
pub fn may_cut_an_arc(entry: &Json, codes: &CodeEntries) -> bool {
    let read = codes.of(entry);
    read.pitch_feed_ambiguous && read.words_are_data
}

/// Whether the line writes such a code with an arc (`I`, `K` or `R`, which the measuring of a tool
/// does not have) and without its lead.
pub fn arc_without_lead(entry: &Json, codes: &CodeEntries, tokens: &[Token], feed: &str) -> bool {
    let writes = |address: &str| {
        tokens.iter().any(|token| {
            let written = token.address.as_deref().unwrap_or("");
            token.kind == Kind::Word && written.eq_ignore_ascii_case(address)
        })
    };
    may_cut_an_arc(entry, codes) && ["I", "K", "R"].into_iter().any(writes) && !writes(feed)
}

/// What the feed in force can be for a thread whose block writes no `F`; `None` where it is nothing.
///
/// * Fanuc `G32`: the example of continuous threading writes the lead in its first block only, and
///   the next `G32` runs with it (0i-F Plus turning, B-64694EN-1, p. 34).
/// * Brother `G33`: the lead under `F` is also the feed in force (M140X1 thread cutting function,
///   p. 1).
/// * Sinumerik `G33`, `G335`, `G336` take the lead from `I`, `J`, `K`; with `G34` and `G35` the `F`
///   is the change of it (840D sl NC programming, SW 4.94, p. 226-229). Which feed the change is
///   when the block writes none, the manual does not say.
/// * Okuma `G31` to `G35`: `F` is the lead, `E` its change (OSP-P300 programming LG33-019-R22,
///   p. 162-164); what a block without an `F` takes, the manual does not say.
pub fn lead_source(entry: &Json, feed: &str) -> Option<Source> {
    let under = |own: bool| {
        let address = move |param: &&Json| {
            let address = param.get("address").as_str().unwrap_or("");
            address.eq_ignore_ascii_case(feed) == own
        };
        params_of(entry).filter(address)
    };
    let takes_feed = under(true).next().is_some();
    let ijk = |param: &Json| {
        param.get("unit").as_str() == Some("feedPerRev")
            && ["I", "J", "K"]
                .map(Some)
                .contains(&param.get("address").as_str())
    };
    match (takes_feed, under(false).any(ijk)) {
        (true, true) => Some(Source::LeadChange),
        (false, true) => None,
        _ => Some(Source::Unsure),
    }
}

/// Why gEdit cannot tell which speed of the program a tap or a thread runs at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsettled {
    /// The program starts more than one spindle, and all share the word `S` (MX, PDF pages 462, 478).
    Spindles,
    /// An `S` stands with an `M` code the code file does not know, so it may be the speed of another
    /// spindle: which codes start one is up to the machine.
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
        "gEdit does not know {}. It may start another spindle, and all spindles share the word S",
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

/// A speed that a tap or a thread may run at, because an `M` code beside it may start another
/// spindle.
#[derive(Clone, Debug)]
pub struct UnknownStart {
    pub word: String,
    pub line: i64,
    /// The `M` code, as written.
    pub unknown: String,
    /// The code of the tap or the thread, and its line.
    pub tap: (String, i64),
}

/// How many speeds, codes and taps [`unknown_starts_text`] names.
const NAMED: usize = 12;

/// `a, b and c`, of a long list the first ones and how many more there are.
fn listed(items: &[String]) -> String {
    let (first, rest) = items.split_at(items.len().min(NAMED));
    let mut first = first.to_vec();
    if !rest.is_empty() {
        first.push(format!("{} more", rest.len()));
    }
    match first.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, first)) => format!("{} and {last}", first.join(", ")),
        None => String::new(),
    }
}

/// [`unsettled_text`] for many speeds beside `M` codes gEdit does not know.
pub fn unknown_starts_text(speeds: &[UnknownStart]) -> String {
    let mut codes: Vec<String> = Vec::new();
    let mut taps: Vec<String> = Vec::new();
    for speed in speeds {
        if !codes.contains(&speed.unknown) {
            codes.push(speed.unknown.clone());
        }
        let (code, line) = &speed.tap;
        let kind = if names(code) { "threading" } else { "tapping" };
        let tap = format!("the {kind} block on line {line} ({code})");
        if !taps.contains(&tap) {
            taps.push(tap);
        }
    }
    let words = speeds.iter();
    let words = words.map(|speed| format!("{} (line {})", speed.word, speed.line));
    let (each, these, them) = match codes.len() {
        1 => ("It", "this code", "it"),
        _ => ("Each of them", "these codes", "them"),
    };
    format!(
        "gEdit does not know {}. {each} may start another spindle, and all spindles share the word \
         S, so gEdit cannot tell which S is that of {}. Every speed it could be is left as written: \
         {}. Change them by hand where no tap and no thread runs at them. If you describe {these} in \
         a code file of your own, gEdit knows {them}.",
        listed(&codes),
        listed(&taps),
        listed(&words.collect::<Vec<_>>()),
    )
}

/// The speeds a run has changed belong to more than one spindle, and all are written with `S`.
/// `spindles` has the first speed of each: its spindles ([`crate::tap_words::Taps::spindles`]), the
/// word and its line.
pub fn several_spindles_text(spindles: &[(Vec<String>, String, i64)]) -> String {
    let named = spindles.iter().map(|(spindles, word, line)| {
        let (mut of, mut codes) = (Vec::new(), Vec::new());
        for spindle in spindles {
            match spindle.as_str() {
                "spindle" => of.push("the main spindle".to_string()),
                "toolSpindle" => of.push("the milling spindle".to_string()),
                "spindle2" => of.push("the second spindle".to_string()),
                code => codes.push(
                    code.trim_start_matches(crate::spindles::UNKNOWN)
                        .to_string(),
                ),
            }
        }
        if !codes.is_empty() {
            let these = match codes.len() {
                1 => "this code",
                _ => "these codes",
            };
            let codes = listed(&codes);
            of.push(format!(
                "{codes} may start another spindle, gEdit does not know {these}"
            ));
        }
        format!("{word} in line {line} ({})", of.join(", "))
    });
    let named: Vec<String> = named.collect();
    let (last, first) = named
        .split_last()
        .map_or(("", &[][..]), |(l, f)| (l.as_str(), f));
    let unknown = |name: &String| name.starts_with(crate::spindles::UNKNOWN);
    let belong = match spindles.iter().flat_map(|(names, _, _)| names).any(unknown) {
        true => "may belong to more than one spindle",
        false => "belong to more than one spindle",
    };
    format!(
        "The speeds this run scaled {belong}: {} and {last}. They share the word S, so this command \
         scales them together. To scale one spindle only, select its lines and run the command again.",
        first.join(", ")
    )
}

/// The lead or the tapping feed a block writes itself, for a command that changes numbers. `change`:
/// the word is the change of the lead (Sinumerik `G34 K2 F0.1`).
pub fn own_lead_text(code: &str, thread: bool, change: bool) -> String {
    if thread && change {
        format!("the change of the lead of the thread ({code}), so it is left as written")
    } else if thread {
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

/// The threading code a block cuts with: one it writes, or one in force while an axis moves. `threads`
/// says whether a code in force is one.
pub fn code_in(
    flags: &BlockFlags,
    codes: &CodeEntries,
    moves: bool,
    threads: &dyn Fn(&str) -> bool,
) -> Option<String> {
    let written = flags.written.iter().map(|(entry, _)| *entry);
    let mut written = written.filter(|entry| codes.of(entry).pitch_feed);
    if let Some(entry) = written.next() {
        return Some(py_str(entry.get("code")));
    }
    if !moves || !flags.pitch_feed {
        return None;
    }
    let active = flags.active_cycle.as_ref().or(flags.pitch_mode.as_ref());
    active.filter(|code| threads(code)).cloned()
}

/// Whether the block writes a lead of its own under `E`, so that the feed in force is not its lead.
/// The code data gives that `E` no unit, because it is a lead or a number of threads per inch
/// (Mazak); an `E` with a unit is something else (Okuma: the change of the lead).
pub fn block_writes_lead(entry: Option<&Json>, block: &[BlockLine]) -> bool {
    let is_e = |token: &Token| {
        let address = token.address.as_deref().unwrap_or("");
        token.kind == Kind::Word && address.eq_ignore_ascii_case("E")
    };
    let written = block.iter().any(|line| line.tokens.iter().any(is_e));
    written
        && run::entry_params(entry)
            .iter()
            .any(|param| param.get("address").as_str() == Some("E") && param.get("unit").is_null())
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
    code_in(flags, codes, true, &names).filter(|code| names(code))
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
pub fn feed_text(word: &str, code: &str, line: i64, is: &str, source: Source) -> String {
    if source == Source::LeadChange {
        return format!(
            "{} {} the feed in force when the threading block on line {} ({}) runs, and that block \
             writes no F of its own. The F of {} is the change of the thread's lead, and it may be \
             this one, so it is left as written. The other moves that run at this feed keep it too: \
             write the thread an F of its own to scale them.",
            word, is, line, code, code
        );
    }
    format!(
        "{} {} the feed in force when the threading block on line {} ({}) runs, and that block writes \
         no lead of its own. It may be the lead of the thread, so it is left as written. The other \
         moves that run at this feed keep it too: write the thread a lead of its own to scale them.",
        word, is, line, code
    )
}
