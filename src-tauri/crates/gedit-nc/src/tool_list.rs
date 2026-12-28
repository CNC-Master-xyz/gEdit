//! The tool list of a program: one row per tool, in order of first use.
//!
//! The port of `tool_list.py`; see that file for the rules and for the reason behind each of
//! them. Everything that decides what a tool call *is* comes out of the profile.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use crate::block::{self, BlockFlags, BlockLine, BlockReader};
use crate::channels;
use crate::code_entry::CodeEntries;
use crate::control_names::{control_name, ControlName};
use crate::data_entry::DataEntry;
use crate::decimal::Decimal;
use crate::geom;
use crate::json::{Json, Obj};
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::machine;
use crate::modal::{self, py_str, FeedModeTracker};
use crate::re::{Match, Regex};
use crate::run::{self, Finding, Group, IsoLines};
use crate::script::{self, Outcome};
use crate::tap_words;
use crate::unread;
use crate::unseen::Unseen;
use crate::word_marks::{set_spindle_word, stored_feed, stored_feed_max, Angle};

/// Between the tool and its description in the summary counts.
const LOOK_ABOVE: i64 = 3;
const LOOK_BELOW: i64 = 2;

/// Klartext writes a feed per revolution and a feed per tooth with their own address.
const PER_TOOTH_ADDRESSES: [&str; 2] = ["FU", "FZ"];

/// The units a feed range may be in.
const RANGE_UNITS: [&str; 3] = ["per-minute", "per-rev", "per-tooth"];

/// A `FeedModeTracker.feed_mode` as the §7.1 feed unit.
fn unit_of_mode(mode: &str) -> Option<&'static str> {
    Some(match mode {
        "G93" => "inverse-time",
        "G94" => "per-minute",
        "G95" => "per-rev",
        "G931" => "travel-time",
        _ => return None,
    })
}

/// What a unit is called in a finding.
fn unit_text(unit: &str) -> Option<&'static str> {
    Some(match unit {
        "per-minute" => "per minute",
        "per-rev" => "per revolution",
        "per-tooth" => "per tooth",
        "inverse-time" => "inverse time",
        "travel-time" => "a travel time",
        "unknown" => "an unknown unit",
        _ => return None,
    })
}

/// What a range in that unit carries next to it.
fn unit_tag(unit: &str) -> Option<&'static str> {
    Some(match unit {
        "per-rev" => "/rev",
        "per-tooth" => "/tooth",
        "surface" => "surface",
        _ => return None,
    })
}

/// The tag of a range in the unit a reader assumes, written only where the range is not in
/// the program's own unit.
fn default_unit_tag(unit: &str) -> Option<&'static str> {
    Some(match unit {
        "per-minute" => "/min",
        "rpm" => "rpm",
        _ => return None,
    })
}

/// What a surface speed is measured in, by the program's units.
fn surface_unit(units: &str) -> Option<&'static str> {
    Some(match units {
        "mm" => "m/min",
        "inch" => "ft/min",
        _ => return None,
    })
}

fn upper(text: &str) -> String {
    text.to_uppercase()
}

fn strip(text: &str) -> &str {
    lex::py_strip(text)
}

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// `^0+(?=\d)` removed: the zeros in front of another digit.
fn drop_leading_zeros(text: &str) -> &str {
    let zeros = text.bytes().take_while(|b| *b == b'0').count();
    if text[zeros..].starts_with(|c: char| c.is_ascii_digit()) {
        &text[zeros..]
    } else {
        &text[zeros.saturating_sub(1)..]
    }
}

fn text_of(chars: &[char], span: (usize, usize)) -> String {
    chars[span.0..span.1].iter().collect()
}

/// The profile's tool-list rules, with the parameters applied.
pub struct Spec {
    /// The profile reads the tool words of its machines in more than one way, and no machine says
    /// which (Okuma `TL=012112`: offsets of two or of three digits).
    tool_split_assumed: bool,
    /// D3-4c `last-before`: the tool line loads the `T` written before it.
    tool_from_before: bool,
    /// Every line's `T` word is read (`same-line-or-last` and `last-before`).
    tool_from_last: bool,
    /// A turning profile changes tool with a bare `T` word and has no `M6`.
    lathe: bool,
    /// Klartext `{'FU': 'per-rev'}`: a word that says what unit its own value is in.
    feed_unit_words: HashMap<String, String>,
    /// The control's own code for a feed mode whose name here is another control's: Fagor `G93`
    /// for the travel time that is `G931` elsewhere.
    mode_codes: HashMap<String, String>,
    description: String,
    drop_leading_zeros: bool,
    collapse_offset_digits: bool,
    /// `toolCall.tool` carries an `(?<axis>...)` group (Klartext's tool axis).
    axis_aware: bool,
    /// `(start, end)` of every comment marker of the profile.
    comments: Vec<(String, Option<String>)>,
    feed_address: String,
    /// The highest number of a feed stored on the machine (Okuma `F1` to `F9`); 0: none.
    stored_feed_max: i64,
    /// The first letter of the tool address; none where the tool follows a keyword.
    tool_address: Option<char>,
    spindle_address: String,
    main_spindle: Option<String>,
    /// `syntax.keepUnreadBlocks`, as [`unread::axes_of`] reads it.
    unread_axes: Option<HashSet<String>>,
    /// `syntax.blockStartWords`, as [`unread::leaves_words`] reads it.
    leaves_words: bool,
    /// [`tap_words::sets_variables`].
    variables: bool,
    /// For [`unread::swallowed_words`].
    names: Option<unread::Names>,
    feed_speed: bool,
    /// Addresses whose value is an angle (`SF=`): never a speed of another spindle.
    angular: HashSet<String>,
    /// The addresses that move the machine.
    axes: HashSet<String>,
    /// The units the ranges are in unless a tool has no value in them.
    feed_unit: String,
    speed_unit: String,
    /// The program's units at the start: the document's machine.
    units: String,
}

impl Spec {
    pub fn new(cp: &CompiledProfile, params: &Json) -> Spec {
        let profile = &cp.profile;
        let tool_list = profile.get("toolList");
        let tool_call = profile.get("toolCall");
        let addresses = profile.get("addresses");

        let tool_from = tool_call.get("toolFrom").as_str();
        let tool_from_before = tool_from == Some("last-before");
        let tool_from_last = tool_from == Some("same-line-or-last") || tool_from_before;

        let mut feed_unit_words = HashMap::new();
        if let Some(words) = addresses.get("feedUnitWords").as_obj() {
            for (key, value) in words.iter() {
                if let Some(value) = value.as_str() {
                    feed_unit_words.insert(upper(key), value.to_string());
                }
            }
        }

        fn pick(value: &Json) -> Option<&str> {
            value
                .as_str()
                .filter(|mode| matches!(*mode, "auto" | "above" | "below" | "trailing"))
        }
        let description = pick(params.get("description"))
            .or_else(|| pick(tool_list.get("description")))
            .unwrap_or("auto")
            .to_string();

        let drop_leading_zeros = match params.get("dropLeadingZeros").as_str() {
            Some("yes") => true,
            Some("no") => false,
            _ => tool_list.get("dropLeadingZeros").is_true(),
        };

        let comments = profile
            .get("syntax")
            .get("comments")
            .items()
            .iter()
            .filter_map(|marker| {
                let start = marker
                    .get("start")
                    .as_str()
                    .filter(|start| !start.is_empty())?;
                Some((
                    start.to_string(),
                    marker.get("end").as_str().map(str::to_string),
                ))
            })
            .collect();

        let text_or = |value: &Json, default: &str| value.as_str().unwrap_or(default).to_string();
        let main_spindle = addresses
            .get("mainSpindle")
            .as_str()
            .map(strip)
            .filter(|main| !main.is_empty())
            .map(str::to_string);
        let angular = addresses
            .get("angular")
            .items()
            .iter()
            .filter_map(Json::as_str)
            .map(upper)
            .collect();
        let mut axes: HashSet<String> = addresses
            .get("axes")
            .items()
            .iter()
            .filter_map(Json::as_str)
            .map(upper)
            .collect();
        if let Some(twins) = addresses.get("incremental").as_obj() {
            axes.extend(twins.iter().map(|(twin, _)| upper(twin)));
        }

        Spec {
            tool_split_assumed: false,
            tool_from_before,
            tool_from_last,
            lathe: modal::machine_type_of(profile) == "lathe",
            feed_unit_words,
            mode_codes: HashMap::new(),
            description,
            drop_leading_zeros,
            collapse_offset_digits: tool_list.get("collapseOffsetDigits").is_true(),
            axis_aware: tool_call
                .get("tool")
                .as_str()
                .is_some_and(|pattern| pattern.contains("(?<axis>")),
            comments,
            feed_address: text_or(addresses.get("feed"), "F"),
            stored_feed_max: stored_feed_max(profile),
            tool_address: addresses
                .get("tool")
                .as_str()
                .and_then(|address| address.chars().next()),
            spindle_address: text_or(addresses.get("spindle"), "S"),
            main_spindle,
            // On a control with statements `Z=P1` is a word like any other, and the rule would take
            // the feed of `G1 Z=P1 F150` out of the list.
            unread_axes: unread::axes_of(&cp.profile)
                .filter(|_| cp.profile.get("syntax").get("statements").is_null()),
            leaves_words: unread::leaves_words(&cp.profile),
            variables: tap_words::sets_variables(&cp.profile),
            names: unread::Names::of(cp),
            feed_speed: !params.get("feedSpeed").is_false(),
            angular,
            axes,
            feed_unit: "per-minute".to_string(),
            speed_unit: "rpm".to_string(),
            units: "mm".to_string(),
        }
    }
}

/// What one line contributes. Mirrors the outline index's per-line classification.
#[derive(Clone, Debug)]
struct Mark {
    kind: Option<String>,
    is_tool: bool,
    /// The tool the change selects for the next one, as [`modal::next_tool`] reads it.
    next: Option<(String, String)>,
    tool: Option<String>,
    /// The tool word as written when its number cannot be read (`T#5`); `tool` is then `None`.
    unread: Option<String>,
    /// The tool that word names if it is a call, where no manual says whether it is one
    /// (`G180 T0202`).
    perhaps: Option<String>,
    /// The digits the tool word carries after the station: `T0101` -> `01`.
    offset: Option<String>,
    /// The `tool` match's `axis` group took part (Klartext's tool axis).
    axis: bool,
    description: Option<String>,
    /// `tool` is written the way `toolCall.ignore` says a tool is unloaded (`T0`).
    unload: bool,
    /// The line has the form of a tool change, and `toolCall.ignore` says it is none (`T0 M6`).
    ignored: bool,
    /// The tool word of a machining block of a cycle of the machine builder (`G183 Z-5. T0505`),
    /// as written and as the tool it would name: read as a word of the cycle.
    cycle_word: Option<(String, String)>,
    /// The words with letters behind the address that call the tool (Okuma `TL=050607`), as
    /// written: with more than one, the first number is taken.
    named: Vec<String>,
    /// The word that takes the tool away (Okuma `TD=0`).
    away: Option<String>,
}

type Value = (Decimal, String);
type Note = (String, String);

/// One tool of the list, filled as the walk passes its calls.
struct Row {
    label: String,
    number: Option<String>,
    line: i64,
    calls: i64,
    description: Option<String>,
    /// The offsets this station was called with, in order of first use.
    offsets: Vec<String>,
    /// Every feed of this tool, by the mode it was written in; every speed, by its unit.
    by_mode: Vec<(String, Vec<Value>)>,
    by_speed: Vec<(String, Vec<Value>)>,
    /// `'feed:<mode>'` / `'speed:<unit>'` -> the first line it was seen on.
    first_line: HashMap<String, i64>,
    feeds: Vec<Value>,
    feed_unit: Option<String>,
    speeds: Vec<Value>,
    speed_unit: Option<String>,
    /// reason -> (first line it happened on, how many blocks).
    skipped: BTreeMap<String, (i64, i64)>,
    /// (unit text, code) of every surface speed of this tool, in order of first use.
    surface: Vec<Note>,
    /// The speeds written for another spindle, by the word as the column names it.
    by_spindle: Vec<(String, Vec<Value>)>,
    /// The numbers of the stored feeds this tool cuts with: no feed rates.
    stored: Vec<Value>,
}

fn push_under(found: &mut Vec<(String, Vec<Value>)>, key: &str, value: Value) {
    match found.iter_mut().find(|(known, _)| known == key) {
        Some((_, values)) => values.push(value),
        None => found.push((key.to_string(), vec![value])),
    }
}

impl Row {
    fn new(label: &str, number: Option<String>, line: i64) -> Row {
        Row {
            label: label.to_string(),
            number,
            line,
            calls: 0,
            description: None,
            offsets: Vec::new(),
            by_mode: Vec::new(),
            by_speed: Vec::new(),
            first_line: HashMap::new(),
            feeds: Vec::new(),
            feed_unit: None,
            speeds: Vec::new(),
            speed_unit: None,
            skipped: BTreeMap::new(),
            surface: Vec::new(),
            by_spindle: Vec::new(),
            stored: Vec::new(),
        }
    }

    fn add_offset(&mut self, offset: Option<&str>) {
        if let Some(offset) = offset {
            if !self.offsets.iter().any(|known| known == offset) {
                self.offsets.push(offset.to_string());
            }
        }
    }

    /// Records one feed or speed under the mode or unit it was written in.
    fn add(&mut self, kind: &str, key: &str, value: Value, line: i64, note: Option<Note>) {
        if kind == "spindle" {
            push_under(&mut self.by_spindle, key, value);
            return;
        }
        if kind == "stored" {
            self.stored.push(value);
            return;
        }
        let found = if kind == "feed" {
            &mut self.by_mode
        } else {
            &mut self.by_speed
        };
        push_under(found, key, value);
        self.first_line
            .entry(format!("{}:{}", kind, key))
            .or_insert(line);
        if let Some(note) = note {
            if !self.surface.contains(&note) {
                self.surface.push(note);
            }
        }
    }

    /// Takes the values of `held` too.
    fn take_over(&mut self, held: &mut Row) {
        let speeds = std::mem::take(&mut held.by_speed);
        let feeds = std::mem::take(&mut held.by_mode);
        for (kind, found) in [("speed", speeds), ("feed", feeds)] {
            for (key, values) in found {
                for value in values {
                    self.add(kind, &key, value, held.line, None);
                }
            }
        }
        for note in std::mem::take(&mut held.surface) {
            if !self.surface.contains(&note) {
                self.surface.push(note);
            }
        }
        for (word, values) in std::mem::take(&mut held.by_spindle) {
            for value in values {
                self.add("spindle", &word, value, held.line, None);
            }
        }
        self.stored.append(&mut held.stored);
    }

    /// `m/min (G96)`: the unit and the code of this tool's surface speeds.
    fn surface_tag(&self) -> String {
        let mut units: Vec<&str> = Vec::new();
        let mut codes: Vec<&str> = Vec::new();
        for (unit, code) in &self.surface {
            if !units.contains(&unit.as_str()) {
                units.push(unit);
            }
            if !code.is_empty() && !codes.contains(&code.as_str()) {
                codes.push(code);
            }
        }
        let text = if units.is_empty() {
            "surface".to_string()
        } else {
            units.join(" and ")
        };
        if codes.is_empty() {
            text
        } else {
            format!("{} ({})", text, codes.join(", "))
        }
    }

    /// Records one block whose value was left out of a range, and why.
    fn skip(&mut self, reason: &str, line: i64) {
        match self.skipped.get_mut(reason) {
            Some(entry) => entry.1 += 1,
            None => {
                self.skipped.insert(reason.to_string(), (line, 1));
            }
        }
    }
}

enum Waiting {
    Add(&'static str, String, Value, i64, Option<Note>),
    Skip(String, i64),
}

/// A block of which gEdit cannot tell whether it cuts with the tool in use, while feeds and speeds
/// wait: a code it does not know, a jump, a word it cannot place.
struct Doubt {
    line: i64,
    word: String,
    /// How many of the waiting values stand in front of the block, when only those are in doubt:
    /// the tool has moved already, so what is written behind the block is for the next tool.
    /// `None`: every waiting value is, because the tool had not moved.
    only: Option<usize>,
}

/// The feeds and speeds written since the last block that moved an axis. They go to the
/// tool in use when an axis moves. When a tool change comes first they go to the new tool
/// (`S700 M3` in front of `T6 M6`), unless the tool in use has not moved since its own call:
/// then they were written for that tool (`T5 M6`, `S500 M3`, `T6 M6`).
#[derive(Default)]
struct Pending {
    calls: Vec<Waiting>,
    /// A tool was called and nothing has moved since.
    unmoved: bool,
    doubt: Option<Doubt>,
    /// The angles of an oriented spindle: line, code and word (`M19 S2=45`). They belong to no
    /// tool: an orientation often stands in front of the change that puts the tool away.
    turned: Vec<(i64, String, String)>,
}

impl Pending {
    fn add(&mut self, kind: &'static str, key: &str, value: Value, line: i64, note: Option<Note>) {
        self.calls
            .push(Waiting::Add(kind, key.to_string(), value, line, note));
    }

    fn skip(&mut self, reason: &str, line: i64) {
        self.calls.push(Waiting::Skip(reason.to_string(), line));
    }

    /// What waits at the end of a tool's time goes to that tool: at a move, at an unload and
    /// at the call of a program, which may cut with it.
    fn cut_with(&mut self, row: Option<&mut Row>) {
        self.hand_to(row);
        self.unmoved = false;
    }

    /// At a block that may have cut with the tool or not.
    fn may_have_cut(&mut self, row: Option<&mut Row>, line: i64, word: String) {
        let only = if self.unmoved {
            // What stands in front of it is for the tool in use, whether it cuts or not.
            self.cut_with(row);
            None
        } else {
            match &mut self.doubt {
                Some(doubt) => {
                    doubt.only = doubt.only.map(|_| self.calls.len());
                    return;
                }
                None if self.calls.is_empty() => return,
                None => Some(self.calls.len()),
            }
        };
        self.doubt = Some(Doubt { line, word, only });
    }

    /// Before a tool change: a tool that has not moved since its call keeps what was written
    /// behind that call. Answers the values that are for that tool or for the next one, with the
    /// block that is the reason.
    fn leave(&mut self, row: Option<&mut Row>) -> Option<(Doubt, Row)> {
        if self.unmoved {
            self.hand_to(row);
        }
        self.unmoved = true;
        let doubt = self.doubt.take()?;
        let sure = doubt.only.map_or(Vec::new(), |only| {
            self.calls.split_off(only.min(self.calls.len()))
        });
        let (waiting, mut others): (Vec<Waiting>, Vec<Waiting>) = std::mem::take(&mut self.calls)
            .into_iter()
            .partition(|call| matches!(call, Waiting::Add(..)));
        others.extend(sure);
        self.calls = others;
        let first = waiting.first().map(|call| match call {
            Waiting::Add(_, _, _, line, _) | Waiting::Skip(_, line) => *line,
        })?;
        let mut held = Row::new("", None, first);
        let others = std::mem::replace(&mut self.calls, waiting);
        self.hand_to(Some(&mut held));
        self.calls = others;
        Some((doubt, held))
    }

    /// Gives every waiting value to `row`; with no tool in use, they are dropped.
    fn hand_to(&mut self, row: Option<&mut Row>) {
        self.doubt = None;
        let calls = std::mem::take(&mut self.calls);
        if let Some(row) = row {
            for call in calls {
                match call {
                    Waiting::Add(kind, key, value, line, note) => {
                        row.add(kind, &key, value, line, note)
                    }
                    Waiting::Skip(reason, line) => row.skip(&reason, line),
                }
            }
        }
    }
}

/// True when the block writes a position: an axis word, or its incremental twin, with a value or
/// with a parameter that gives it one (Fagor `Z=P1`).
fn moves_an_axis(tokens: &[Token], spec: &Spec) -> bool {
    tokens.iter().enumerate().any(|(place, token)| {
        token.kind == Kind::Word
            && spec
                .axes
                .contains(&upper(token.address.as_deref().unwrap_or("")))
            && (token.value_text.is_some() || variable_word(tokens, place).is_some())
    })
}

/// Whether a block cuts with the tool in use.
enum Cuts {
    No,
    /// gEdit cannot tell; the word it does not know, or the jump.
    May(String),
    Yes,
}

/// A line that declares a program or a variable for later (Sinumerik `EXTERN L1`, `PROC PART1`).
fn declares(line: &BlockLine) -> bool {
    line.written.iter().any(|(entry, _)| {
        ["EXTERN", "PROC"].contains(&entry.get("code").as_str().unwrap_or_default())
    })
}

/// A name that stands alone (Sinumerik `DRILLING`, `HOME(1)`): a program, or a statement gEdit
/// does not know. `L100` is a program and nothing else.
fn is_a_bare_name(text: &str) -> bool {
    let named = geom::call_name(text).is_some_and(|name| name == strip(text));
    named
        && !strip(text)
            .chars()
            .nth(1)
            .is_some_and(|c| c.is_ascii_digit())
}

/// The block switches on a program that runs behind each of the next moves (Fanuc `G66`, Okuma
/// `MODIN`), and runs nothing itself (B-64694EN, p. 484: no macro is called in a `G66` block).
fn runs_later(line: &BlockLine, tracker: &FeedModeTracker) -> bool {
    let entries = tracker.entries();
    let mut calls = line
        .written
        .iter()
        .map(|(entry, _)| entries.of(entry))
        .filter(|read| {
            read.calls() || read.modal_data() || read.sets.text("callAfterMoves") == Some("on")
        })
        .peekable();
    calls.peek().is_some()
        && calls.all(|read| {
            read.sets.text("callAfterMoves") == Some("on")
                || (read.modal_data() && read.calls() && !read.arguments_behind)
        })
}

/// Whether a line moves the tool without an axis word, or runs what may cut with it: another
/// program, a section of this one, a cycle. The code data says what calls, repeats and moves, the
/// profile (`outline`) how a call of a program is written. Everything else only counts as a block
/// that cuts nothing when gEdit knows every word of it.
fn cuts(
    line: &BlockLine,
    changes_tool: bool,
    tracker: &FeedModeTracker,
    cp: &CompiledProfile,
    spec: &Spec,
) -> Cuts {
    if declares(line) || runs_later(line, tracker) {
        return Cuts::No;
    }
    let entries = tracker.entries();
    let group = |entry: &Json, name: &str| entry.get("group").as_str() == Some(name);
    let runs = |entry: &Json| {
        let read = entries.of(entry);
        read.calls()
            || entry.get("flow").as_str() == Some("repeat")
            || matches!(
                read.sets.text("cycle"),
                Some("start" | "call" | "call-modal")
            )
    };
    let by_name = |token: &Token| {
        let entry = || tracker.entry(token.address.as_deref().unwrap_or(""));
        token.kind == Kind::Call
            && entry().is_some_and(|entry| {
                runs(entry) || group(entry, "cycle") || group(entry, "subprogram")
            })
    };
    let written = || line.written.iter().map(|(entry, _)| *entry);
    // Okuma `G85 NLAP1`: a code of the bar turning that opens no shape and names one runs it.
    let runs_a_shape = || {
        written().any(|entry| group(entry, "lap") && entry.get("contour").is_null())
            && line
                .tokens
                .iter()
                .skip_while(|token| token.kind != Kind::Word)
                .any(|token| token.kind == Kind::Label)
    };
    if line.tokens.iter().any(by_name) || written().any(runs) || runs_a_shape() {
        return Cuts::Yes;
    }
    let chars: Vec<char> = line.text.chars().collect();
    let masked = lex::mask_chars(&chars, cp);
    let calls = |found: &str| {
        geom::call_name(found)
            .and_then(|name| tracker.entry(&name))
            .is_none_or(|entry| entries.of(entry).calls() || group(entry, "subprogram"))
    };
    // A name the database does not know: the control's own one, or a program of the user's.
    let mut found = geom::calls_in(&masked, &cp.patterns);
    let named = line.tokens.iter().filter(|t| t.kind == Kind::Call);
    found.extend(named.map(|token| token.address.clone().unwrap_or_default()));
    let known = |found: &str| control_name(found, cp);
    found.retain(|found| calls(found) && known(found) != ControlName::Setting);
    if found
        .iter()
        .any(|found| !is_a_bare_name(found) || known(found) == ControlName::Cycle)
    {
        return Cuts::Yes;
    }
    if let Some(name) = found.into_iter().next() {
        return Cuts::May(name);
    }
    // The words of a tool change are its own (Brother `M6 T5 L6`).
    if changes_tool {
        return Cuts::No;
    }
    match moves_or_unknown(line, tracker, cp, spec) {
        Cuts::No => names_a_block(&masked, cp).map_or(Cuts::No, Cuts::May),
        found => found,
    }
}

/// The statement of a line that goes on at another block, or repeats some (`numbering.references`:
/// Fagor `$GOTO N20`, `#RPT [N10,N20]`). The end of a subprogram (`M99`) goes back to its caller.
fn names_a_block(masked: &str, cp: &CompiledProfile) -> Option<String> {
    let chars: Vec<char> = masked.chars().collect();
    let rules = cp.profile.get("numbering").get("references").items();
    rules
        .iter()
        .zip(&cp.patterns.references)
        .filter(|(rule, _)| rule.get("program").as_str() != Some("caller"))
        .find_map(|(_, (trigger, _))| {
            let found = trigger.search(&chars)?;
            Some(strip(&text_of(&chars, (found.start(), found.end()))).to_string())
        })
}

/// [`cuts`] for a line that runs nothing: a code that moves with a word that is no setting
/// (Sinumerik `G1 AP=20 RP=30`, Klartext `LP PR+20`), or a word gEdit does not know.
fn moves_or_unknown(
    line: &BlockLine,
    tracker: &FeedModeTracker,
    cp: &CompiledProfile,
    spec: &Spec,
) -> Cuts {
    let entries = tracker.entries();
    let text = |token: &Token| strip(&token.text).to_string();
    let motion = |entry: &Json| entries.of(entry).sets.has("motion");
    // The words of the codes of the line, those of a motion code apart.
    let (mut moving, mut own): (HashSet<String>, HashSet<String>) = Default::default();
    for (entry, _) in &line.written {
        let words = if motion(entry) { &mut moving } else { &mut own };
        let params = entries.of(entry);
        words.extend(
            params
                .addressed_params()
                .filter_map(|param| param.get("address").as_str().map(upper)),
        );
    }
    let sets = |address: &str| {
        let head = address.trim_end_matches(|c: char| c.is_ascii_digit());
        [&spec.feed_address, &spec.spindle_address].contains(&&head.to_string())
            || spec.feed_unit_words.contains_key(address)
            || ["G", "M", "N", "O", "T", "D", "H"].contains(&head)
    };
    // A variable or a setting with a value (`LIMS=3000`, `FA[X]=100`, Okuma `V1=5`) moves nothing.
    // A positioning axis and a polar position do, and one letter (`W=50`), except on Okuma also
    // with a number (`V1=50`), can be an axis of the machine that the profile does not name.
    let numbered = !cp
        .profile
        .get("grammar")
        .as_str()
        .is_some_and(|grammar| grammar.starts_with("okuma"));
    let assigns = |token: &Token, address: &str| {
        let head = address.trim_end_matches(|c: char| c.is_ascii_digit());
        block::assignment_word(token)
            && !["POS", "POSA", "POSP", "AP", "RP", "AX"].contains(&address)
            && !(head.len() == 1 && head != "R" && (numbered || head == address))
    };
    // `POS[X]=100` moves the axis like an `X` word (Sinumerik programming manual, p. 113).
    let positions = |token: &Token, address: &str| {
        let axis = token.index.as_deref().map(|index| upper(strip(index)));
        ["POS", "POSA", "POSP"].contains(&address)
            && axis.is_some_and(|axis| spec.axes.contains(&axis))
    };
    let moves = line.written.iter().any(|(entry, _)| motion(entry));
    // The words of a statement (`#CS ON`, `TRANS`, `CYCL DEF`) are its own.
    let statement = line
        .written
        .iter()
        .any(|(_, kind)| matches!(kind, Kind::Keyword | Kind::Call))
        || line.tokens.iter().any(|token| {
            matches!(token.kind, Kind::Call | Kind::Keyword | Kind::Unknown)
                && control_name(token.address.as_deref().unwrap_or(&token.text), cp)
                    == ControlName::Setting
        });
    let mut unknown: Option<String> = None;
    let first = line.tokens.iter().find(|token| {
        !matches!(
            token.kind,
            Kind::Whitespace | Kind::BlockNumber | Kind::Label
        )
    });
    for (place, token) in line.tokens.iter().enumerate() {
        if line.owners.contains_key(&place) {
            continue;
        }
        let address = upper(token.address.as_deref().unwrap_or(""));
        let valued = token.value_text.is_some() || variable_word(&line.tokens, place).is_some();
        let strange = match token.kind {
            Kind::Word if address.is_empty() => false,
            Kind::Word if matches!(address.as_str(), "G" | "M") => {
                let value = token.value_text.as_deref().unwrap_or("");
                tracker.entry(&format!("{address}{value}")).is_none()
            }
            Kind::Word => {
                if positions(token, &address) {
                    return Cuts::Yes;
                }
                let set = own.contains(&address) || sets(&address);
                if moves && valued && !sets(&address) && (moving.contains(&address) || !set) {
                    return Cuts::Yes;
                }
                let known = set
                    || statement
                    || moves
                    || assigns(token, &address)
                    || tracker.entry(&address).is_some();
                valued && !known
            }
            // A statement or a name gEdit does not know (`POLY`, `ISOCALL PRG1`).
            Kind::Keyword | Kind::Unknown => {
                !statement
                    && first.is_some_and(|first| first.start == token.start)
                    && token.text.chars().any(char::is_alphabetic)
            }
            _ => false,
        };
        if strange && unknown.is_none() {
            unknown = Some(text(token));
        }
    }
    let jump = line
        .written
        .iter()
        .any(|(entry, _)| entry.get("flow").as_str() == Some("jump"));
    match unknown {
        _ if jump => Cuts::May("the jump".to_string()),
        Some(word) => Cuts::May(word),
        None => Cuts::No,
    }
}

/// A named group of `found`, or `None` when the pattern does not have one or it took no part.
fn group_of(regex: &Regex, found: &Match, subject: &[char], name: &str) -> Option<String> {
    let index = regex.group_index(name)?;
    found.group(index).map(|span| text_of(subject, span))
}

/// What an outline rule shows: its `text` group, else the whole match, else the line.
fn display_text(regex: &Regex, found: &Match, subject: &[char], line: &str) -> String {
    if let Some(named) = group_of(regex, found, subject, "text") {
        if !strip(&named).is_empty() {
            return strip(&named).to_string();
        }
    }
    let whole = text_of(subject, (found.start(), found.end()));
    let whole = strip(&whole);
    if whole.is_empty() {
        strip(line).to_string()
    } else {
        whole.to_string()
    }
}

/// The comment text of a line, read off the mask: a run of blanks in the mask that is not
/// blank in the line is a comment. The last one wins.
fn comment_text_of(line: &[char], masked: &[char]) -> Option<String> {
    if masked == line {
        return None;
    }
    let mut found = None;
    let length = line.len();
    let mut i = 0;
    while i < length {
        if masked[i] != ' ' {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < length && masked[j] == ' ' {
            j += 1;
        }
        let span = text_of(line, (i, j));
        let span = strip(&span);
        if !span.is_empty() {
            found = Some(span.to_string());
        }
        i = j;
    }
    found
}

/// Drops the comment delimiters a span still carries (`(D8 DRILL)`, `; D8 DRILL`).
fn strip_markers(text: &str, spec: &Spec) -> String {
    for (start, end) in &spec.comments {
        if !upper(text).starts_with(&upper(start)) {
            continue;
        }
        let mut inner: Vec<char> = text.chars().skip(start.chars().count()).collect();
        if let Some(end) = end.as_deref().filter(|end| !end.is_empty()) {
            let whole: String = inner.iter().collect();
            if upper(&whole).ends_with(&upper(end)) {
                let keep = inner.len().saturating_sub(end.chars().count());
                inner.truncate(keep);
            }
        }
        let inner: String = inner.into_iter().collect();
        return strip(&inner).to_string();
    }
    strip(text).to_string()
}

/// The offset digits a tool word carries after its station, or the `offset` group of the
/// pattern: the upper turret of a Mazak names it in a word of its own (`T001T002M6 D001`,
/// EIA/ISO programming manual H740PB0031E, p. 139 and 141).
fn offset_of(regex: &Regex, found: &Match, subject: &[char]) -> Option<String> {
    if let Some(offset) = group_of(regex, found, subject, "offset") {
        return Some(offset);
    }
    let index = regex.group_index("tool")?;
    let (_, end) = found.group(index)?;
    let mut stop = end;
    while stop < subject.len() && subject[stop].is_ascii_digit() {
        stop += 1;
    }
    if stop > end {
        Some(text_of(subject, (end, stop)))
    } else {
        None
    }
}

/// Classifies one line on its own; `None` when it says nothing about a tool.
fn classify(line: &str, cp: &CompiledProfile, spec: &Spec) -> Option<Mark> {
    if strip(line).is_empty() {
        return None;
    }
    let chars: Vec<char> = line.chars().collect();
    let masked: Vec<char> = lex::mask_chars(&chars, cp).chars().collect();

    let mut kind: Option<String> = None;
    let mut text = String::new();
    for (kind_json, regex) in &cp.patterns.outline {
        let rule_kind = kind_json.as_str();
        let raw = matches!(rule_kind, Some("comment") | Some("section"));
        let subject: &[char] = if raw { &chars } else { &masked };
        if let Some(found) = regex.search(subject) {
            kind = Some(rule_kind.map_or_else(|| py_str(kind_json), str::to_string));
            text = display_text(regex, &found, subject, line);
            break;
        }
    }

    // A tool number that is a variable: the tool rules read the line as they read a number.
    // Only a line that holds the tool address can hold such a word: the rest is not tokenized.
    let may_hold = spec
        .tool_address
        .is_some_and(|address| masked.iter().any(|c| c.eq_ignore_ascii_case(&address)));
    let tokens = may_hold.then(|| lex::tokenize_line(line, cp, None).0);
    let unread = modal::unread_tool(tokens.as_deref().unwrap_or_default(), &masked, cp);
    let subject: &[char] = unread.as_ref().map_or(&masked, |unread| &unread.probe);

    // A trigger line that also matches `toolCall.ignore` is not a tool change.
    let ignored = cp
        .patterns
        .tool_ignore
        .as_ref()
        .is_some_and(|ignore| ignore.search(subject).is_some());
    let triggered = cp
        .patterns
        .tool_trigger
        .as_ref()
        .is_some_and(|trigger| trigger.search(subject).is_some());
    let is_tool = triggered && (!ignored || spec.tool_from_before);
    let mut tool: Option<String> = None;
    let mut offset: Option<String> = None;
    let mut axis = false;
    if is_tool || spec.tool_from_last {
        if let Some(regex) = &cp.patterns.tool {
            if let Some(found) = regex.search(subject) {
                // A group that took no part in the match is one the pattern made optional:
                // no fallback to the whole match.
                tool = group_of(regex, &found, subject, "tool")
                    .filter(|group| !group.is_empty())
                    .map(|group| strip(&group).to_string());
                if tool.is_some() {
                    offset = offset_of(regex, &found, subject);
                }
                axis = group_of(regex, &found, subject, "axis").is_some_and(|g| !g.is_empty());
            }
        }
    }
    let unread = unread.filter(|_| is_tool || spec.tool_from_last);
    let perhaps = unread.as_ref().and_then(|unread| unread.station.clone());
    let unread = unread.map(|unread| unread.written);
    if unread.is_some() {
        tool = None;
        offset = None;
    }

    let mut description: Option<String> = None;
    if matches!(kind.as_deref(), Some("comment") | Some("section")) {
        description = Some(text);
    } else if let Some(span) = comment_text_of(&chars, &masked) {
        if !parameter_of_block_above(line, cp) {
            description = Some(strip_markers(&span, spec));
        }
    }
    if let Some(found) = &description {
        let filtered = cp.patterns.comment_filter.as_ref().is_some_and(|filter| {
            let chars: Vec<char> = found.chars().collect();
            filter.search(&chars).is_some()
        });
        if found.is_empty() || filtered {
            description = None;
        }
    }

    // A line in the form of a tool change that is none (`T0 M6`, `T0500` of a turret lathe).
    let ignored_change = triggered && ignored;
    let away = if may_hold && !is_tool {
        modal::puts_away(&masked, cp)
    } else {
        None
    };
    let named = match &tokens {
        Some(tokens) if tool.is_some() && is_tool => modal::named_tool_words(tokens, &masked, cp),
        _ => Vec::new(),
    };
    if kind.is_none()
        && away.is_none()
        && !is_tool
        && !ignored_change
        && tool.is_none()
        && unread.is_none()
        && description.is_none()
    {
        return None;
    }
    let unload = tool.is_some() && ignored;
    let cycle_word = cp
        .patterns
        .tool_unsettled
        .as_ref()
        .zip(cp.patterns.tool.as_ref())
        .filter(|(unsettled, _)| ignored_change && unsettled.is_match(&masked))
        .and_then(|(_, regex)| {
            let found = regex.search(&masked)?;
            let station = group_of(regex, &found, &masked, "tool")?;
            let at = found.group(regex.group_index("tool")?)?.0;
            let word = tokens
                .iter()
                .flatten()
                .find(|token| token.start <= at && at < token.end)?;
            let written = strip(&word.text).to_string();
            (!modal::names_no_tool(&station)).then_some((written, station))
        });
    let next = if is_tool {
        modal::next_tool(&masked, cp)
    } else {
        None
    };
    Some(Mark {
        next,
        kind,
        is_tool,
        tool,
        unread,
        perhaps,
        offset,
        axis,
        description,
        unload,
        ignored: ignored_change,
        cycle_word,
        named,
        away,
    })
}

/// Whether `line` writes a parameter of the block above it (`Q200=2 ;CLEARANCE`, no block
/// number): the control puts the name of the parameter behind it, and that describes no tool.
/// Only where a block goes on over lines by a mark (`syntax.continuation`).
fn parameter_of_block_above(line: &str, cp: &CompiledProfile) -> bool {
    cp.patterns.continuation.is_some()
        && lex::tokenize_line(line, cp, None)
            .0
            .iter()
            .find(|token| token.kind != Kind::Whitespace)
            .is_some_and(|token| token.kind == Kind::Variable)
}

/// True for a tool written as a name in quotation marks (`T="ROUGH_80"`, `T="007"`).
fn quoted(tool: &str) -> bool {
    tool.chars().count() >= 2 && tool.starts_with('"') && tool.ends_with('"')
}

/// The tool as it identifies a station: quotes gone, a lathe offset pair collapsed.
fn bare_tool<'t>(tool: &'t str, spec: &Spec) -> &'t str {
    if quoted(tool) {
        return &tool[1..tool.len() - 1];
    }
    if spec.collapse_offset_digits
        && all_digits(tool)
        && tool.len() >= 4
        && tool.len().is_multiple_of(2)
    {
        return &tool[..tool.len() / 2];
    }
    tool
}

fn tool_label(tool: &str, spec: &Spec) -> String {
    script::tool_label(tool, spec.drop_leading_zeros, spec.collapse_offset_digits)
}

/// The tool's number for comparing, or `None` for a name or a `QS` parameter. Always without
/// leading zeros.
fn tool_number_of(tool: &str, spec: &Spec) -> Option<String> {
    if quoted(tool) {
        return None;
    }
    let value = bare_tool(tool, spec);
    if all_digits(value) {
        Some(drop_leading_zeros(value).to_string())
    } else {
        None
    }
}

/// Whether `a` and `b` name the same station: the test a row is keyed by.
fn same_tool(a: &str, b: &str, spec: &Spec) -> bool {
    let a_number = tool_number_of(a, spec);
    let b_number = tool_number_of(b, spec);
    if a_number.is_some() || b_number.is_some() {
        return a_number == b_number;
    }
    bare_tool(a, spec) == bare_tool(b, spec)
}

/// A speed-only `TOOL CALL` on an axis-aware profile (§5.1).
fn is_speed_only(mark: &Mark, previous_tool: Option<&str>, spec: &Spec) -> bool {
    if !spec.axis_aware {
        return false;
    }
    match &mark.tool {
        // A variable may be another tool than the one before.
        None => mark.unread.is_none(),
        Some(tool) => {
            !mark.axis && previous_tool.is_some_and(|previous| same_tool(tool, previous, spec))
        }
    }
}

/// `^T0*(\d+)(?![\d.])[\s:\-\u2013\u2014]*`, without case: the number (without the zeros the
/// pattern leaves in front of it) and where the match ends, in characters.
fn tool_list_head(description: &[char]) -> Option<(String, usize)> {
    if !matches!(description.first(), Some('T') | Some('t')) {
        return None;
    }
    let mut end = 1;
    while end < description.len() && description[end].is_ascii_digit() {
        end += 1;
    }
    if end == 1 || description.get(end) == Some(&'.') {
        return None;
    }
    let digits: String = description[1..end].iter().collect();
    // `0*` is greedy and gives back one zero when nothing else is left for `\d+`.
    let number = drop_leading_zeros(&digits).to_string();
    while end < description.len()
        && (lex::py_isspace(description[end])
            || matches!(description[end], ':' | '-' | '\u{2013}' | '\u{2014}'))
    {
        end += 1;
    }
    Some((number, end))
}

/// `T5  D12 FLAT END MILL` → `('5', 'D12 FLAT END MILL')`, else `None`.
fn tool_list_entry(description: Option<&str>) -> Option<(String, String)> {
    let chars: Vec<char> = description?.chars().collect();
    let (number, end) = tool_list_head(&chars)?;
    let rest: String = chars[end..].iter().collect();
    let text = strip(&rest);
    if text.is_empty() {
        None
    } else {
        Some((number, text.to_string()))
    }
}

/// The part of a comment that describes tool `number`, or `None` for another tool.
fn own_description(description: &str, number: Option<&str>) -> Option<String> {
    let chars: Vec<char> = description.chars().collect();
    if tool_list_head(&chars).is_none() {
        return Some(description.to_string());
    }
    match tool_list_entry(Some(description)) {
        Some((listed, text)) if Some(listed.as_str()) == number => Some(text),
        _ => None,
    }
}

/// Walks `count` lines in `step` direction for a comment that describes this tool. It stops
/// at a program header and at another tool change.
fn scan_for(
    marks: &[Option<Mark>],
    line: i64,
    step: i64,
    count: i64,
    number: Option<&str>,
) -> Option<String> {
    for i in 1..=count {
        let n = line + step * i;
        if n < 1 || n > marks.len() as i64 {
            return None;
        }
        let mark = match &marks[(n - 1) as usize] {
            Some(mark) => mark,
            None => continue,
        };
        if mark.kind.as_deref() == Some("program") || mark.is_tool {
            return None;
        }
        if let Some(description) = &mark.description {
            if let Some(found) = own_description(description, number) {
                return Some(found);
            }
        }
    }
    None
}

/// The description of the tool call on `line` (1-based into `marks`).
fn describe_tool(
    marks: &[Option<Mark>],
    line: i64,
    number: Option<&str>,
    from_list: &HashMap<String, String>,
    spec: &Spec,
) -> Option<String> {
    let mode = spec.description.as_str();
    if matches!(mode, "trailing" | "auto") {
        let own = marks[(line - 1) as usize]
            .as_ref()
            .and_then(|mark| mark.description.as_deref());
        if let Some(found) = own.and_then(|own| own_description(own, number)) {
            return Some(found);
        }
    }
    if matches!(mode, "auto" | "above") {
        if let Some(found) = scan_for(marks, line, -1, LOOK_ABOVE, number) {
            return Some(found);
        }
    }
    if matches!(mode, "auto" | "below") {
        if let Some(found) = scan_for(marks, line, 1, LOOK_BELOW, number) {
            return Some(found);
        }
    }
    number.and_then(|number| from_list.get(number).cloned())
}

/// `[(Decimal, '400.'), …]` → `'400.'` or `'400.-1500.'`, as the file wrote them, with the
/// tag of a unit a reader does not assume.
fn range_text(values: &[Value], unit: Option<&str>, tag: Option<&str>) -> String {
    let first = match values.first() {
        Some(first) => first,
        None => return String::new(),
    };
    let (mut low, mut high) = (first, first);
    for value in &values[1..] {
        if value.0 < low.0 {
            low = value;
        }
        if value.0 > high.0 {
            high = value;
        }
    }
    let text = if low.1 == high.1 {
        low.1.clone()
    } else {
        format!("{}-{}", low.1, high.1)
    };
    match tag.or_else(|| unit_tag(unit.unwrap_or(""))) {
        Some(tag) if !tag.is_empty() => format!("{} {}", text, tag),
        _ => text,
    }
}

/// The token's value as a comparable decimal, or `None` when it is not a number.
fn numeric(token: &Token) -> Option<Decimal> {
    match (&token.value, &token.value_text) {
        (Some(value), Some(_)) => Some(lex::decimal_of(value)),
        _ => None,
    }
}

/// The code that put the surface speed in force, and the program's units (M9).
struct Surface {
    units: String,
    code: Option<String>,
}

impl Surface {
    fn new(units: &str) -> Surface {
        Surface {
            units: if surface_unit(units).is_some() {
                units.to_string()
            } else {
                "mm".to_string()
            },
            code: None,
        }
    }

    /// Takes what the codes a line just wrote say about the two.
    fn read(&mut self, entries: &CodeEntries, written: &[(&Json, Kind)]) {
        for (entry, _) in written {
            let sets = entries.of(entry).sets;
            if let Some(units) = sets.text("units") {
                if surface_unit(units).is_some() {
                    self.units = units.to_string();
                }
            }
            if sets.get("speedUnit").as_str() == Some("surface") {
                if let Some(code) = entry.get("code").as_str() {
                    self.code = Some(code.to_string());
                }
            }
        }
    }

    fn note(&self) -> Note {
        (
            surface_unit(&self.units).unwrap_or("m/min").to_string(),
            self.code.clone().unwrap_or_default(),
        )
    }
}

struct Built {
    rows: Vec<Row>,
    findings: Vec<Finding>,
    unnamed: i64,
    tool_words: i64,
}

/// Who the waiting values go to: a tool of the list, or a row that stands for a program or
/// for a tool change without a number.
#[derive(Clone, Copy)]
enum Owner {
    Tool(usize),
    Other(usize),
}

/// D7.7: which of `lines` stand in a comment over several lines, one that opened above the
/// selection included. Empty where the dialect has no such comment.
fn commented_lines(lines: &[&str], preceding: Option<&[&str]>, cp: &CompiledProfile) -> Vec<bool> {
    if !lex::has_block_comments(cp) {
        return Vec::new();
    }
    let above = preceding.unwrap_or(&[]);
    let mut inside = false;
    let mut found = Vec::with_capacity(lines.len());
    for (i, line) in above.iter().chain(lines).enumerate() {
        if i >= above.len() {
            found.push(inside);
        }
        let chars: Vec<char> = line.chars().collect();
        inside = lex::comment_step_of(&chars, cp).unwrap_or(inside);
    }
    found
}

/// Which of `lines` stand in a data entry (Fanuc `G10 L75` … `G11`), one that opened above the
/// selection included. Empty where the profile declares none.
fn data_lines(lines: &[&str], preceding: Option<&[&str]>, cp: &CompiledProfile) -> Vec<bool> {
    let Some(mut entry) = DataEntry::of(cp) else {
        return Vec::new();
    };
    let above = preceding.unwrap_or(&[]);
    let mut state: Option<LineState> = None;
    let mut found = Vec::with_capacity(lines.len());
    for (i, line) in above.iter().chain(lines).enumerate() {
        let (tokens, next) = lex::tokenize_line(line, cp, state);
        state = Some(next);
        let inside = entry.step(&tokens).inside();
        if i >= above.len() {
            found.push(inside);
        }
    }
    found
}

/// Walks the program once. Answers the rows in order of first use, the findings, how many
/// tool changes carried no tool number at all, and how many tool words were seen anywhere.
#[allow(clippy::too_many_arguments)]
fn build(
    lines: &[&str],
    cp: &CompiledProfile,
    spec: &mut Spec,
    codes: &Rc<CodeEntries>,
    base_line: i64,
    preceding: Option<&[&str]>,
    line_numbers: Option<&[i64]>,
    listed_in: Option<&[&str]>,
    unread: &[IsoLines],
) -> Built {
    // D7.7: nothing in a comment over several lines says anything about a tool.
    let commented = commented_lines(lines, preceding, cp);
    let closes = |line: &str| {
        let chars: Vec<char> = line.chars().collect();
        lex::comment_step_of(&chars, cp) == Some(false)
    };
    let in_comment = |i: usize| commented.get(i).copied().unwrap_or(false);
    // Of a data entry only the comment lines say something: a comment behind a value describes
    // that value, and no tool near it.
    let data = data_lines(lines, preceding, cp);
    let says = |i: usize, mark: &Mark| {
        !data.get(i).copied().unwrap_or(false)
            || matches!(mark.kind.as_deref(), Some("comment") | Some("section"))
    };
    let marks: Vec<Option<Mark>> = lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            if in_comment(i) && !closes(line) {
                return None;
            }
            let chars: Vec<char> = line.chars().collect();
            match lex::comment_step_of(&chars, cp) {
                None => classify(line, cp, spec),
                // The statement that opens or closes the comment is no comment of the program.
                Some(true) => None,
                Some(false) => classify(&lex::mask_chars(&chars, cp), cp, spec),
            }
            .filter(|mark| says(i, mark))
        })
        .collect();

    let mut rows: Vec<Row> = Vec::new();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    let mut findings: Vec<Finding> = Vec::new();
    let mut from_list: HashMap<String, String> = HashMap::new();
    for text in listed_in.unwrap_or(&[]) {
        if let Some(header) = classify(text, cp, spec) {
            if matches!(header.kind.as_deref(), Some("comment") | Some("section")) {
                if let Some((number, text)) = tool_list_entry(header.description.as_deref()) {
                    from_list.entry(number).or_insert(text);
                }
            }
        }
    }
    let mut last_tool: Option<String> = None;
    // That `T` word when its number cannot be read; `last_tool` is then `None`.
    let mut last_unread: Option<String> = None;
    // That `T` word unloads the spindle (`T0`).
    let mut last_unload = false;
    // The offset digits of that `T` word, for `last-before` (D3-4c).
    let mut last_offset: Option<String> = None;
    let mut current: Option<usize> = None;
    let mut unnamed = 0i64;
    let mut tool_words = 0i64;
    let mut first_tool_word = 0i64;

    let mut tracker = FeedModeTracker::with_entries(Rc::clone(codes)).with_master_of(cp);
    block::power_on_state(&mut tracker, cp);
    // What the ranges are in, before the program says anything: this control's own units.
    spec.feed_unit = unit_of(&tracker.feed_mode, spec).to_string();
    spec.speed_unit = if tracker.css { "surface" } else { "rpm" }.to_string();
    let mut surface = Surface::new(&spec.units);
    surface.read(codes, &tracker.written_entries());
    // While an `S` is a position of the spindle (`G297`), it is no speed of any tool.
    let mut angle: Angle = None;
    let mut state: Option<LineState> = None;
    // The program starts seen so far, and the rows that stand for the programs after the
    // first one and for the tool changes without a number.
    let mut programs = 0i64;
    let mut others: Vec<Row> = Vec::new();
    let mut called: Option<usize> = None;
    let mut called_rows: Vec<usize> = Vec::new();
    // The rows of what stands behind a word that takes the tool away (Okuma `TD=0`).
    let mut away_rows: Vec<usize> = Vec::new();
    // Okuma `TL=012112` was read with the digits the profile assumes: said once.
    let mut assumed_split = false;
    // 5d-54: the rows for what stands behind an ISO part, up to the next tool call.
    let mut iso_rows: Vec<usize> = Vec::new();
    if let Some(preceding) = preceding.filter(|preceding| !preceding.is_empty()) {
        // The codes above a selection are read for the same two answers.
        let mut above = FeedModeTracker::with_entries(Rc::clone(codes)).with_master_of(cp);
        above.watch_data_entry(cp);
        let mut above_state: Option<LineState> = None;
        for text in preceding {
            let commented = above_state.is_some_and(|state| state.comment);
            let (above_tokens, next) = lex::tokenize_line(text, cp, above_state);
            above_state = Some(next);
            above.update(&above_tokens, lex::continues_block(text, cp));
            let written = above.written_entries();
            surface.read(codes, &written);
            set_spindle_word(
                &mut angle,
                codes,
                written.iter().map(|(entry, _)| *entry),
                0,
            );
            if !commented && modal::program_start_of(text, cp).is_some() {
                programs += 1;
            }
        }
        state = modal::prime_tracker(&mut tracker, preceding, cp, lines.first().copied());
    }
    // Values written since the last move; they go to the tool that moves next.
    let mut pending = Pending::default();
    // T115: the tool changes that name no tool, each with the finding it opened and how that
    // finding starts.
    let mut unnamed_rows: Vec<(usize, usize, String)> = Vec::new();

    // The tool words that are read as words of a cycle, and name another tool than the one in use.
    let mut cycle_words: Vec<(i64, String)> = Vec::new();
    // The words of the macro calls (`G65 P9010 S600 F900 T5`), said once for the program.
    let mut macro_words = SaidOnce::default();

    fn row_of<'r>(
        rows: &'r mut [Row],
        others: &'r mut [Row],
        owner: Option<Owner>,
    ) -> Option<&'r mut Row> {
        match owner? {
            Owner::Tool(at) => rows.get_mut(at),
            Owner::Other(at) => others.get_mut(at),
        }
    }
    let owner_of = |current: Option<usize>, called: Option<usize>| {
        current.map(Owner::Tool).or(called.map(Owner::Other))
    };

    let number_of = |i: usize| match line_numbers {
        Some(numbers) => numbers[i],
        None => base_line + i as i64,
    };

    let mut reader = BlockReader::new(cp, state);
    let mut blocks = reader.blocks(lines, 0);
    while let Some(mut block) = blocks.next_block() {
        let mut flags = BlockFlags::new(&tracker);
        for block_line in block.iter_mut() {
            let i = block_line.index;
            let line = block_line.text;
            block::read_line(&mut tracker, block_line, true, false);
            flags.add(&tracker, block_line);
            surface.read(codes, &block_line.written);
            let number_line = number_of(i);
            set_spindle_word(
                &mut angle,
                codes,
                block_line.written.iter().map(|(entry, _)| *entry),
                number_line,
            );
            if let Some(start) = modal::program_start_of(line, cp).filter(|_| !in_comment(i)) {
                programs += 1;
                if programs > 1 {
                    // M13 (NC-4): a program after the first runs with the tool of whatever
                    // calls it, so what it cuts with before its own first tool call is
                    // charged to no tool.
                    pending.cut_with(None);
                    current = None;
                    last_tool = None;
                    last_unread = None;
                    last_unload = false;
                    last_offset = None;
                    others.push(Row::new(&start, None, number_line));
                    called = Some(others.len() - 1);
                    called_rows.push(others.len() - 1);
                }
            }

            // 5d-54: an ISO part starts here, or the selection starts in one. Its lines are blank
            // here, and it may have changed the tool, so none is in use behind it.
            if unread
                .iter()
                .any(|part| part.holds(number_line) && (i == 0 || part.first == number_line))
            {
                pending.leave(row_of(&mut rows, &mut others, owner_of(current, called)));
                current = None;
                last_tool = None;
                last_unread = None;
                last_unload = false;
                last_offset = None;
                others.push(Row::new("", None, number_line));
                called = Some(others.len() - 1);
                iso_rows.push(others.len() - 1);
                pending.hand_to(others.last_mut());
            }

            // A `T` in a data entry (Fanuc `G10 L75`) fills the tool table, and one in a macro
            // call (`G65 P9010 T5`) is a variable of the macro: neither calls a tool.
            if tracker.in_data_entry || tracker.interpreter().words_to_macro() {
                continue;
            }
            let mark = match &marks[i] {
                Some(mark) => mark,
                None => continue,
            };
            // The tool in the spindle before this line, for `is_speed_only`.
            let previous_tool = last_tool.clone();
            let previous_unread = last_unread.clone();
            let previous_unload = last_unload;
            let previous_offset = last_offset.clone();
            if let (Some(perhaps), Some(previous)) = (&mark.perhaps, &previous_tool) {
                if same_tool(perhaps, previous, spec) {
                    // The tool in use, whatever the word is: nothing to say.
                    continue;
                }
            }
            if let Some((written, station)) = &mark.cycle_word {
                if !previous_tool
                    .as_deref()
                    .is_some_and(|previous| same_tool(station, previous, spec))
                {
                    cycle_words.push((number_line, written.clone()));
                }
            }
            if mark.tool.is_some() || mark.unread.is_some() {
                last_tool = mark.tool.clone();
                last_unread = mark.unread.clone();
                last_unload = mark.unload;
                last_offset = mark.offset.clone();
                tool_words += 1;
                if first_tool_word == 0 {
                    first_tool_word = number_line;
                }
            }

            // A comment line of the header tool list. The first one per number wins.
            if matches!(mark.kind.as_deref(), Some("comment") | Some("section")) {
                if let Some((number, text)) = tool_list_entry(mark.description.as_deref()) {
                    from_list.entry(number).or_insert(text);
                }
            }

            // The tool this change loads when its line names none, before the one it selects
            // for the next change (`toolCall.next`: Brother `G100 T1 L2`).
            let loaded = (last_tool.clone(), last_unread.clone());
            let loaded_unload = last_unload;
            if let Some((station, written)) = &mark.next {
                let read = !station.is_empty();
                last_tool = read.then(|| station.clone());
                last_unread = (!read).then(|| written.clone());
                last_unload = modal::names_no_tool(station);
                last_offset = None;
            }

            // `T0` preselected, then `M6` alone: the tool change loads the pending `T0`, so
            // it unloads the spindle and is no tool change.
            let unloads = if spec.tool_from_before {
                previous_tool.is_some() && previous_unload
            } else {
                mark.tool.is_none() && mark.unread.is_none() && spec.tool_from_last && loaded_unload
            };
            if let Some(word) = &mark.away {
                // Okuma `TD=0 M423` gives the tool back: what follows, up to the next call, is
                // of no tool.
                if pending.unmoved {
                    let owner = owner_of(current, called);
                    pending.cut_with(row_of(&mut rows, &mut others, owner));
                }
                current = None;
                last_tool = None;
                last_unread = None;
                last_unload = false;
                last_offset = None;
                others.push(Row::new(word, None, number_line));
                called = Some(others.len() - 1);
                away_rows.push(others.len() - 1);
                continue;
            }
            if !mark.is_tool || unloads || is_speed_only(mark, previous_tool.as_deref(), spec) {
                if pending.unmoved && (unloads || mark.ignored) {
                    let owner = owner_of(current, called);
                    pending.cut_with(row_of(&mut rows, &mut others, owner));
                }
                continue;
            }
            if mark.named.len() > 1 {
                findings.push(Finding::new(
                    number_line,
                    "info",
                    two_calls_text(mark, spec),
                ));
            }
            if let (Some(tool), Some(offset), false) = (&mark.tool, &mark.offset, assumed_split) {
                if spec.tool_split_assumed && !mark.named.is_empty() {
                    assumed_split = true;
                    let text = split_text(mark, tool, offset, spec);
                    findings.push(Finding::new(number_line, "info", text));
                }
            }
            let before = owner_of(current, called);
            let held = pending.leave(row_of(&mut rows, &mut others, before));
            let (tool, unread) = if spec.tool_from_before {
                (previous_tool, previous_unread)
            } else if mark.tool.is_some() || mark.unread.is_some() {
                (mark.tool.clone(), mark.unread.clone())
            } else if spec.tool_from_last {
                loaded
            } else {
                (None, None)
            };
            let next = tool.as_deref().map(|tool| tool_label(tool, spec));
            match tool {
                None => {
                    let head = match &unread {
                        Some(word) => {
                            format!("Tool change with a tool number gEdit cannot read ({word})")
                        }
                        None => "Tool change without a tool number".to_string(),
                    };
                    findings.push(Finding::new(number_line, "warning", format!("{head}.")));
                    unnamed += 1;
                    current = None;
                    // T115: what this tool cuts with belongs to no tool of the list; it is
                    // kept here and named in the finding instead of being dropped.
                    others.push(Row::new("", None, number_line));
                    called = Some(others.len() - 1);
                    unnamed_rows.push((others.len() - 1, findings.len() - 1, head));
                    pending.hand_to(others.last_mut());
                }
                Some(tool) => {
                    let number = tool_number_of(&tool, spec);
                    let key = match &number {
                        Some(number) => number.clone(),
                        None => format!("name:{}", bare_tool(&tool, spec)),
                    };
                    let at = match by_key.get(&key) {
                        Some(at) => *at,
                        None => {
                            rows.push(Row::new(
                                &tool_label(&tool, spec),
                                number.clone(),
                                number_line,
                            ));
                            by_key.insert(key, rows.len() - 1);
                            rows.len() - 1
                        }
                    };
                    let row = &mut rows[at];
                    row.calls += 1;
                    row.add_offset(if spec.tool_from_before {
                        previous_offset.as_deref()
                    } else {
                        mark.offset.as_deref()
                    });
                    if row.description.is_none() {
                        row.description = describe_tool(
                            &marks,
                            i as i64 + 1,
                            number.as_deref(),
                            &from_list,
                            spec,
                        );
                    }
                    // What was written since the last move was written for this tool.
                    pending.hand_to(Some(row));
                    current = Some(at);
                    called = None;
                }
            }
            if let Some((doubt, mut held)) = held {
                let after = owner_of(current, called);
                match (before, after) {
                    (Some(Owner::Tool(one)), Some(Owner::Tool(other))) if one == other => {
                        // The same tool again: the values are its own, whatever the block did.
                        rows[one].take_over(&mut held);
                    }
                    _ => {
                        let label = match before {
                            Some(Owner::Tool(at)) => rows[at].label.clone(),
                            _ => String::new(),
                        };
                        findings.push(doubt_finding(&doubt, &held, &label, next, spec));
                    }
                }
            }
        }

        // `G112 T02 S500 M203`, `G65 P9010 S500`, `M998 S2000`: not for the tool in use.
        let elsewhere = tracker.data_code.as_deref().and_then(|code| {
            let for_what = modal::rates_for(tracker.entry(code)?)?;
            Some((code, for_what))
        });
        if let Some((code, for_what)) = elsewhere {
            for block_line in &block {
                let words = rate_and_tool_words(&block_line.tokens, spec);
                if for_what == "macro" {
                    macro_words.read(number_of(block_line.index), code, words);
                    continue;
                }
                if !words.is_empty() {
                    findings.push(Finding::new(
                        number_of(block_line.index),
                        "info",
                        elsewhere_text(&words, code, for_what),
                    ));
                }
            }
        } else if spec.feed_speed && !tracker.in_data_entry {
            let all = block::block_tokens(&block);
            let note = surface.note();
            for block_line in &block {
                let number_line = number_of(block_line.index);
                collect(
                    &mut pending,
                    block_line.index,
                    &block_line.tokens,
                    &flags,
                    &tracker,
                    spec,
                    number_line,
                    &note,
                    &all,
                    &angle,
                );
                // The axis words of `G66 P1 X5.` are values for the macro.
                let values = runs_later(block_line, &tracker)
                    && block_line
                        .written
                        .iter()
                        .any(|(entry, _)| tracker.entries().of(entry).words_are_data);
                if !values && moves_an_axis(&block_line.tokens, spec) {
                    pending.cut_with(row_of(&mut rows, &mut others, owner_of(current, called)));
                }
            }
        }
        if pending.unmoved || !pending.calls.is_empty() {
            for block_line in block.iter().filter(|_| !tracker.in_data_entry) {
                let owner = owner_of(current, called);
                let mark = marks[block_line.index].as_ref();
                let changes_tool = mark.is_some_and(|mark| mark.is_tool);
                match cuts(block_line, changes_tool, &tracker, cp, spec) {
                    Cuts::No => {}
                    // Without a tool in use there is one tool only to give the values to.
                    Cuts::May(_) if owner.is_none() => {}
                    Cuts::May(word) => pending.may_have_cut(
                        row_of(&mut rows, &mut others, owner),
                        number_of(block_line.index),
                        word,
                    ),
                    Cuts::Yes => pending.cut_with(row_of(&mut rows, &mut others, owner)),
                }
            }
        }
    }
    pending.hand_to(row_of(&mut rows, &mut others, owner_of(current, called)));
    for at in &called_rows {
        if let Some(finding) = called_finding(&others[*at], spec) {
            findings.push(finding);
        }
    }
    for at in &away_rows {
        findings.extend(away_finding(&others[*at], spec));
    }
    findings.extend(macro_words.macro_finding());
    for at in &iso_rows {
        let (written, count) = values_text(&others[*at], spec);
        if count > 0 {
            findings.push(Finding::new(
                others[*at].line,
                "info",
                format!(
                    "{written} {} beside or behind this ISO part, before the next tool call. The part \
                     may have changed the tool, so {} in no tool's range.",
                    if count == 1 { "stands" } else { "stand" },
                    if count == 1 { "it is" } else { "they are" },
                ),
            ));
        }
    }
    findings.extend(turned_findings(&pending.turned));
    if let Some((line, _)) = cycle_words.first() {
        let mut words: Vec<&str> = Vec::new();
        for (_, word) in &cycle_words {
            if !words.contains(&word.as_str()) {
                words.push(word);
            }
        }
        let one = words.len() == 1;
        findings.push(Finding::new(
            *line,
            "info",
            format!(
                "{} {} beside a cycle code of the machine in {}, so {}, not as a tool change.",
                words.join(", "),
                if one { "stands" } else { "stand" },
                blocks_text(cycle_words.len() as i64),
                if one {
                    "it is taken as a word of that cycle"
                } else {
                    "they are taken as words of that cycle"
                },
            ),
        ));
    }
    for (at, finding, head) in &unnamed_rows {
        let (written, count) = values_text(&others[*at], spec);
        if count > 0 {
            findings[*finding].message = format!(
                "{}: {} {} to the tool it loads, which the list cannot name, so {} in no \
                 tool's range.",
                head,
                written,
                if count == 1 { "belongs" } else { "belong" },
                if count == 1 { "it is" } else { "they are" },
            );
        }
    }

    // Nothing described the tool at its call, but the header tool list did.
    for row in rows.iter_mut() {
        if row.description.is_none() {
            if let Some(number) = &row.number {
                row.description = from_list.get(number).cloned();
            }
        }
        choose_ranges(row, spec);
        findings.extend(findings_of(row, spec));
    }

    // A program with tool words and no tool change at all, on a milling profile.
    // A change whose tool number is a variable is one: `unnamed` counts it, and says so.
    if rows.is_empty() && unnamed == 0 && tool_words > 0 && !spec.lathe {
        findings.push(Finding::new(
            first_tool_word,
            "warning",
            format!(
                "{} here, but no tool change: this profile marks a tool change \
                 with a code of its own (M6 on the shipped Fanuc mill profile), and {} \
                 was written without one. A turret lathe changes tool with a bare T word, \
                 so open this program with a lathe profile.",
                if tool_words == 1 {
                    "A tool word".to_string()
                } else {
                    format!("{} tool words", tool_words)
                },
                if tool_words == 1 {
                    "it"
                } else {
                    "each of them"
                },
            ),
        ));
    }

    findings.sort_by_key(|finding| finding.line);
    Built {
        rows,
        findings,
        unnamed,
        tool_words,
    }
}

/// `2 feeds (F200, F150) and 1 speed (S1200)`: the values a row collected, and how many.
fn values_text(row: &Row, spec: &Spec) -> (String, i64) {
    let mut parts: Vec<String> = Vec::new();
    let mut count = 0i64;
    let feeds: Vec<(String, &Vec<Value>)> = row
        .by_mode
        .iter()
        .map(|(key, values)| (key.clone(), values))
        .chain((!row.stored.is_empty()).then_some(("stored".to_string(), &row.stored)))
        .collect();
    let speeds: Vec<(String, &Vec<Value>)> = row
        .by_speed
        .iter()
        .map(|(key, values)| (key.clone(), values))
        .chain(
            row.by_spindle
                .iter()
                .map(|(key, values)| (format!("spindle:{}", key), values)),
        )
        .collect();
    for (kind, found) in [("feed", feeds), ("speed", speeds)] {
        let mut written: Vec<String> = Vec::new();
        let mut total = 0i64;
        for (key, values) in &found {
            let address: &str = if kind == "feed" {
                if PER_TOOTH_ADDRESSES.contains(&key.as_str()) {
                    key
                } else {
                    &spec.feed_address
                }
            } else if let Some(word) = key.strip_prefix("spindle:") {
                word
            } else {
                &spec.spindle_address
            };
            total += values.len() as i64;
            for (_, text) in values.iter() {
                let word = format!("{}{}", address, text);
                if !written.contains(&word) {
                    written.push(word);
                }
            }
        }
        if total > 0 {
            let mut shown = written
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            if written.len() > 3 {
                shown.push_str(&format!(" and {} more", written.len() - 3));
            }
            parts.push(format!(
                "{} {} ({})",
                total,
                if total == 1 {
                    kind.to_string()
                } else {
                    format!("{}s", kind)
                },
                shown
            ));
            count += total;
        }
    }
    (parts.join(" and "), count)
}

/// The feeds and speeds in front of a tool change that are for the tool `before` or for `next`,
/// because gEdit cannot tell whether a block between them cuts.
fn doubt_finding(
    doubt: &Doubt,
    held: &Row,
    before: &str,
    next: Option<String>,
    spec: &Spec,
) -> Finding {
    let (written, count) = values_text(held, spec);
    let before = match before {
        "" => "the tool before",
        label => label,
    };
    Finding::new(
        held.line,
        "info",
        format!(
            "{written} {} in front of the call of {}, and gEdit cannot tell whether {} in line {} \
             cuts with {before}, so the list gives {} to neither tool.",
            if count == 1 { "stands" } else { "stand" },
            next.as_deref().unwrap_or("the next tool"),
            doubt.word,
            doubt.line,
            if count == 1 { "it" } else { "them" },
        ),
    )
}

/// M13 (NC-4): the feeds and speeds a program after the first writes before its first tool
/// call, as one `info` finding at its start, or `None` when it writes none.
fn called_finding(program: &Row, spec: &Spec) -> Option<Finding> {
    let (written, count) = values_text(program, spec);
    if count == 0 {
        return None;
    }
    Some(Finding::new(
        program.line,
        "info",
        format!(
            "{}: {} before any tool call; {} with the tool of the program that calls \
             it, which the tool list cannot follow, so {} in no tool's range.",
            program.label,
            written,
            if count == 1 { "it runs" } else { "they run" },
            if count == 1 { "it is" } else { "they are" },
        ),
    ))
}

/// What stands between a word that takes the tool away (Okuma `TD=0`) and the next tool call.
fn away_finding(away: &Row, spec: &Spec) -> Option<Finding> {
    let (written, count) = values_text(away, spec);
    if count == 0 {
        return None;
    }
    Some(Finding::new(
        away.line,
        "info",
        format!(
            "{} puts the tool away: {} {} behind it, before the next tool call, so {} in no \
             tool's range.",
            away.label,
            written,
            if count == 1 { "stands" } else { "stand" },
            if count == 1 { "it is" } else { "they are" },
        ),
    ))
}

/// Two words of the tool changer in one block (Okuma `TL=050607 TDG=010012`).
fn two_calls_text(mark: &Mark, spec: &Spec) -> String {
    format!(
        "{} stand in one block, and each calls a tool. No manual says which one the control takes; \
         the list takes the first tool number, {}.",
        and_list(&mark.named),
        tool_label(mark.tool.as_deref().unwrap_or(""), spec),
    )
}

/// Okuma `TL=012112` without a machine: the digits do not show how they are split.
fn split_text(mark: &Mark, tool: &str, offset: &str, spec: &Spec) -> String {
    let digits = format!("{tool}{offset}");
    let read = mark.named.iter().find(|word| word.ends_with(&digits));
    format!(
        "{} is read as {} with offset {}: the list assumes that the last two digits are the \
         offset. On a machine with 200 or more offsets the last three are, and the same word can \
         name another tool: choose three-digit offsets in the tool word setting of the machine.",
        read.unwrap_or(&mark.named[0]),
        tool_label(tool, spec),
        offset,
    )
}

/// The §7.1 feed unit a `FeedModeTracker` mode name stands for, for this profile.
fn unit_of<'s>(mode: &str, spec: &'s Spec) -> &'s str {
    match spec.feed_unit_words.get(mode) {
        Some(unit) => unit,
        None => unit_of_mode(mode).unwrap_or("unknown"),
    }
}

/// Adds this line's feed and speed to `row`, or records why they were left out. `flags` is
/// what the whole block says about its words, `tokens` the line's own tokens and
/// `block_tokens` those of the whole block.
#[allow(clippy::too_many_arguments)]
fn collect(
    row: &mut Pending,
    line_index: usize,
    tokens: &[Token],
    flags: &BlockFlags,
    tracker: &FeedModeTracker,
    spec: &Spec,
    line: i64,
    note: &Note,
    block_tokens: &[Token],
    angle: &Angle,
) {
    // A dwell block holds a time, not a feed and not a speed.
    if flags.f_not_feed {
        return;
    }

    let mut pitch_reason: Option<String> = None;
    if flags.pitch_feed {
        pitch_reason = Some(lead_elsewhere(flags, tracker, spec).unwrap_or_else(|| "pitch".into()));
    } else if flags.pitch_feed_ambiguous
        && block::plain_owner_of(
            &spec.feed_address,
            &block::block_entries(block_tokens, tracker),
        )
        .is_none()
    {
        // T090: a code of the block that is no thread anywhere and declares the feed word as
        // its own settles it.
        pitch_reason = Some("ambiguous".to_string());
    }

    let limit_code = tracker.speed_limit_of(block_tokens);
    let speed_unit = if flags.css { "surface" } else { "rpm" };
    let speed_note = || (speed_unit == "surface").then(|| note.clone());
    let angles = tracker.angle_words(tokens);
    let unread_text = spec
        .unread_axes
        .as_ref()
        .is_some_and(|axes| unread::has_unread_text(tokens, axes));

    // 5d-31: the block begins with letters gEdit does not know.
    for address in [&spec.spindle_address, &spec.feed_address] {
        let left = unread::left_words(tokens, address, spec.leaves_words);
        for word in left.chain(unread::swallowed_words(
            tokens,
            address,
            spec.names.as_ref(),
        )) {
            row.skip(&format!("unread:{word}"), line);
        }
    }

    let behind = tap_words::behind_variable(spec.variables, tokens);
    for (place, token) in tokens.iter().enumerate() {
        let address = match token.address.as_deref() {
            Some(address) if token.kind == Kind::Word => address,
            _ => continue,
        };
        let turned = angles.iter().find(|(at, _)| *at == place);
        if turned.is_none() && flags.own_word_of(line_index, place).is_some() {
            // B1: a word a function of the block owns is that function's value.
            continue;
        }
        let rate = address == spec.spindle_address || address == spec.feed_address;
        if unread_text && rate && numeric(token).is_some() {
            // `OPEN FILE S500.H`: letters of a name, or a word of a block gEdit does not know.
            row.skip(&format!("unread:{}", strip(&token.text)), line);
            continue;
        }
        if let Some((_, code)) = turned {
            // `M19 S2=45`: the angle of a spindle, and no speed of any tool.
            let word = strip(&token.text).to_string();
            row.turned.push((line, code.clone(), word));
            continue;
        }
        let main =
            modal::names_main_spindle(token, &spec.spindle_address, spec.main_spindle.as_deref());
        let other = if main {
            None
        } else {
            other_spindle_word(token, spec)
        };
        let text = || token.value_text.clone().unwrap_or_default();
        let is_feed = address == spec.feed_address || PER_TOOTH_ADDRESSES.contains(&address);
        let named_otherwise = match is_feed {
            true => pitch_reason.is_some(),
            false => limit_code.is_some() || angle.is_some(),
        };
        let listed = is_feed || other.is_some() || main || address == spec.spindle_address;
        if listed && behind.contains(&place) && numeric(token).is_some() && !named_otherwise {
            // `#1=5 S2000`: whether the control reads the word is not known (5b-85).
            row.skip(&format!("behind:{}", strip(&token.text)), line);
            continue;
        }
        if let Some(other) = other {
            // T116: a driven tool's `SB=2000`, a spindle named by its number.
            let value = match numeric(token) {
                Some(value) => value,
                None => {
                    // `S2=R6`, `SB=V7`: named like the plain `S` of a parameter.
                    if let Some(word) =
                        variable_word(tokens, place).filter(|_| limit_code.is_none())
                    {
                        row.skip(&format!("variable:{word}"), line);
                    }
                    continue;
                }
            };
            if limit_code.is_some() {
                row.skip("limit", line);
            } else {
                row.add("spindle", &other, (value, text()), line, None);
            }
            continue;
        }
        if token.index.is_some() && !main {
            // `LIMS[2]=1800`: a clamp of another spindle is no tool's speed (F1).
            continue;
        }
        let value = match numeric(token) {
            Some(value) => value,
            None => {
                // `T4 G17 SQ5`, `S#100`, `F=R5`: the program gives the word a value only when it
                // runs.
                let word = variable_word(tokens, place);
                let speed = main || address == spec.spindle_address;
                match (word, &pitch_reason) {
                    (Some(word), _) if speed => {
                        if angle.is_none() && limit_code.is_none() {
                            row.skip(&format!("variable:{word}"), line);
                        }
                    }
                    (Some(_), Some(reason)) if is_feed => row.skip(reason, line),
                    (Some(word), None) if is_feed => {
                        row.skip(&format!("variable-feed:{word}"), line);
                    }
                    _ => {}
                }
                continue;
            }
        };
        if main || (!is_feed && address == spec.spindle_address) {
            // P10: `S1=900` where spindle 1 is the main spindle is read like a plain `S`.
            if let Some((code, _)) = angle {
                row.skip(&format!("angle:{code}"), line);
            } else if limit_code.is_some() {
                row.skip("limit", line);
            } else {
                row.add("speed", speed_unit, (value, text()), line, speed_note());
            }
        } else if is_feed {
            match &pitch_reason {
                Some(reason) => row.skip(reason, line),
                None if address == spec.feed_address
                    && stored_feed(&text(), spec.stored_feed_max).is_some() =>
                {
                    row.add("stored", "", (value, text()), line, None);
                    row.skip("stored", line);
                }
                None => {
                    let mode = block::feed_mode_of(token, &flags.feed_mode, &PER_TOOTH_ADDRESSES);
                    row.add("feed", mode, (value, text()), line, None);
                }
            }
        }
    }
}

/// The word at `place` with the parameter or calculation it takes its value from, as written
/// (`SQ5`, `S#5`, `S=P3`, `S Q5`), or `None` for an address with nothing behind it.
fn variable_word(tokens: &[Token], place: usize) -> Option<String> {
    let token = &tokens[place];
    let text = strip(&token.text);
    if token.address.as_deref().map(|a| a.chars().count()) != Some(text.chars().count()) {
        return Some(text.to_string());
    }
    let mut behind = tokens[place + 1..]
        .iter()
        .filter(|next| next.kind != Kind::Whitespace);
    let next = behind.next()?;
    if next.kind == Kind::Variable {
        return Some(format!("{text} {}", strip(&next.text)));
    }
    if strip(&next.text) != "=" {
        return None;
    }
    Some(format!("{text}={}", strip(&behind.next()?.text)))
}

/// The tool, feed and speed words of a line, as written.
fn rate_and_tool_words(tokens: &[Token], spec: &Spec) -> Vec<String> {
    let read = |token: &&Token| {
        let address = token.address.as_deref().unwrap_or("");
        let rate = [spec.feed_address.as_str(), spec.spindle_address.as_str()];
        token.kind == Kind::Word
            && token.value_text.is_some()
            && (address == "T" || (spec.feed_speed && rate.contains(&address)))
    };
    let words = tokens.iter().filter(read);
    words.map(|token| strip(&token.text).to_string()).collect()
}

/// Why they are in no row: `for_what` is the `ratesFor` of the code.
fn elsewhere_text(words: &[String], code: &str, for_what: &str) -> String {
    let one = words.len() == 1;
    let goes = if one { "goes" } else { "go" };
    let what = match for_what {
        "other-side" => format!("{goes} with {code} to the other turret or headstock"),
        _ => format!("of {code} is the number of the next program"),
    };
    let left = if one { "it is" } else { "they are" };
    format!(
        "{} {}, so {} in no tool's row.",
        and_list(words),
        what,
        left
    )
}

/// `S600`, `S600 and F900`, `T1, T2 and T3`.
fn and_list(words: &[String]) -> String {
    match words.split_last() {
        Some((last, more)) if !more.is_empty() => format!("{} and {}", more.join(", "), last),
        _ => words.join(""),
    }
}

/// The first words of a list as text, and how many more there are.
fn first_words(words: &[String]) -> String {
    const SHOWN: usize = 4;
    if words.len() <= SHOWN {
        return and_list(words);
    }
    let shown = words[..SHOWN].join(", ");
    format!("{shown} and {} more", words.len() - SHOWN)
}

/// Words that one finding names for the whole program: how many blocks, and where the first is.
/// A probing program has a macro call in every second line, so a finding for each is no help.
#[derive(Default)]
struct SaidOnce {
    line: i64,
    blocks: i64,
    codes: Vec<String>,
    /// The words of the first block.
    first: Vec<String>,
    /// Every word, once.
    words: Vec<String>,
    seen: HashSet<String>,
}

impl SaidOnce {
    fn read(&mut self, line: i64, code: &str, words: Vec<String>) {
        if words.is_empty() {
            return;
        }
        self.blocks += 1;
        if !self.codes.iter().any(|known| known == code) {
            self.codes.push(code.to_string());
        }
        for word in &words {
            if self.seen.insert(word.clone()) {
                self.words.push(word.clone());
            }
        }
        if self.blocks == 1 {
            self.line = line;
            self.first = words;
        }
    }

    /// The `S`, `F` and `T` of a macro call are values for the macro.
    fn macro_finding(&self) -> Option<Finding> {
        let one = self.first.len() == 1;
        let first = and_list(&self.first);
        let text =
            match self.blocks {
                0 => return None,
                1 => format!(
                    "{first} {} to the macro that {} calls, so {} in no tool's row.",
                    if one { "goes" } else { "go" },
                    self.codes.join(""),
                    if one { "it is" } else { "they are" },
                ),
                blocks => format!(
                "The {} of {}, first in line {} ({first}), go to the macros that {} {}, so they \
                 are in no tool's row.",
                if self.words.iter().any(|word| word.starts_with('T')) {
                    "speeds, feeds and tool words"
                } else {
                    "speeds and feeds"
                },
                blocks_text(blocks),
                self.line,
                and_list(&self.codes),
                if self.codes.len() == 1 { "calls" } else { "call" },
            ),
            };
        Some(Finding::new(self.line, "info", text))
    }
}

/// The angles of the oriented spindles, one finding for a code.
fn turned_findings(turned: &[(i64, String, String)]) -> Vec<Finding> {
    let mut out: Vec<(&str, SaidOnce)> = Vec::new();
    for (line, code, word) in turned {
        let at = out.iter().position(|(known, _)| known == code);
        let at = at.unwrap_or_else(|| {
            out.push((code, SaidOnce::default()));
            out.len() - 1
        });
        out[at].1.read(*line, code, vec![word.clone()]);
    }
    let finding = |(code, said): &(&str, SaidOnce)| {
        let text = if said.words.len() == 1 {
            format!(
                "{} beside {code} is taken as the angle the spindle turns to, not as a speed, so it \
                 is in no tool's range.",
                said.words[0],
            )
        } else {
            format!(
                "{} beside {code} are taken as angles the spindle turns to, not as speeds, so they \
                 are in no tool's range.",
                first_words(&said.words),
            )
        };
        Finding::new(said.line, "info", text)
    };
    out.iter().map(finding).collect()
}

/// T116: the word as the Speed column names it when `token` is another spindle's speed.
fn other_spindle_word(token: &Token, spec: &Spec) -> Option<String> {
    let address = match token.address.as_deref() {
        Some(address) if token.kind == Kind::Word && !address.is_empty() => address,
        _ => return None,
    };
    if !block::assignment_word(token) {
        return None;
    }
    let address = upper(address);
    let spindle = upper(&spec.spindle_address);
    if let Some(index) = &token.index {
        return (address == spindle).then(|| format!("{}[{}]=", spindle, strip(index)));
    }
    if !address.starts_with(&spindle) || spec.angular.contains(&address) {
        return None;
    }
    let rest = &address[spindle.len()..];
    let numbered = all_digits(rest) && rest.bytes().any(|b| b != b'0');
    let mut letters = rest.chars();
    let lettered = matches!((letters.next(), letters.next()), (Some(c), None) if c.is_alphabetic());
    if numbered || lettered {
        Some(format!("{}=", address))
    } else {
        None
    }
}

/// M13 (NC-13): `'lead:<code>:<addresses>'` when the thread code of this block takes its lead
/// from words other than the feed word, else `None`.
fn lead_elsewhere(flags: &BlockFlags, tracker: &FeedModeTracker, spec: &Spec) -> Option<String> {
    let entry: &Json = match flags
        .written
        .iter()
        .find(|(written, _)| tracker.entries().of(written).pitch_feed)
    {
        Some((written, _)) => written,
        None => {
            let code = flags
                .active_cycle
                .as_deref()
                .filter(|code| !code.is_empty())
                .or(flags.pitch_mode.as_deref())
                .filter(|code| !code.is_empty())?;
            tracker.entry(code)?
        }
    };
    entry.as_obj()?;
    let leads: Vec<&str> = entry
        .get("params")
        .items()
        .iter()
        .filter(|param| param.get("unit").as_str() == Some("feedPerRev"))
        .filter_map(|param| param.get("address").as_str())
        .collect();
    let feed = upper(&spec.feed_address);
    if leads.is_empty() || leads.iter().any(|address| upper(address) == feed) {
        return None;
    }
    let code = match entry.get("code") {
        Json::Null | Json::Bool(false) => String::new(),
        other => py_str(other),
    };
    Some(format!("lead:{}:{}", code, leads.join(",")))
}

/// Decides which unit each of this tool's two ranges is in, and skips the rest: the
/// machine's ordinary unit first, else the unit the tool does have.
fn choose_ranges(row: &mut Row, spec: &Spec) {
    for kind in ["feed", "speed"] {
        let (found, preferred) = if kind == "feed" {
            (row.by_mode.clone(), spec.feed_unit.as_str())
        } else {
            (row.by_speed.clone(), spec.speed_unit.as_str())
        };
        // Mode -> unit, in the order the tool used them; a unit no range may be in is never
        // chosen.
        let units: Vec<String> = found
            .iter()
            .map(|(key, _)| {
                if kind == "feed" {
                    unit_of(key, spec).to_string()
                } else {
                    key.clone()
                }
            })
            .collect();
        let usable: Vec<&String> = units
            .iter()
            .filter(|unit| kind == "speed" || RANGE_UNITS.contains(&unit.as_str()))
            .collect();
        let chosen: Option<String> = if usable.iter().any(|unit| unit.as_str() == preferred) {
            Some(preferred.to_string())
        } else {
            usable.first().map(|unit| unit.to_string())
        };
        let mut values: Vec<Value> = Vec::new();
        for ((key, list), unit) in found.iter().zip(&units) {
            if Some(unit) == chosen.as_ref() {
                values.extend(list.iter().cloned());
            } else {
                let reason = if kind == "feed" {
                    format!("mode:{}", key)
                } else if key == "surface" {
                    "css".to_string()
                } else {
                    "rpm".to_string()
                };
                let first = row.first_line[&format!("{}:{}", kind, key)];
                row.skipped.insert(reason, (first, list.len() as i64));
            }
        }
        if kind == "feed" {
            row.feeds = values;
            row.feed_unit = chosen;
        } else {
            row.speeds = values;
            row.speed_unit = chosen;
        }
    }
}

/// `1 block` / `4 blocks`, for the findings.
fn blocks_text(count: i64) -> String {
    if count == 1 {
        "1 block".to_string()
    } else {
        format!("{} blocks", count)
    }
}

/// `F5`, `F9`: the stored feeds of a tool as written, each once.
fn stored_words(row: &Row, address: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for (_, text) in &row.stored {
        let word = format!("{}{}", address, text);
        if !words.contains(&word) {
            words.push(word);
        }
    }
    words
}

/// The speeds or the feeds of a tool that a parameter or a calculation gives, in one finding.
fn variable_finding(row: &Row, what: &str, prefix: &str) -> Option<Finding> {
    let mut found: Vec<(i64, String)> = row
        .skipped
        .iter()
        .filter_map(|(reason, (line, _))| Some((*line, reason.strip_prefix(prefix)?.to_string())))
        .collect();
    found.sort();
    let line = found.first()?.0;
    let words: Vec<String> = found.into_iter().map(|(_, word)| word).collect();
    // `S=1000` holds a number, only not in a form this dialect's words are read in.
    let calculated = words.iter().any(|word| {
        let (_, value) = word.split_once('=').unwrap_or(("", word));
        value.chars().any(|c| c.is_alphabetic() || c == '#')
    });
    let one = words.len() == 1;
    let (label, listed) = (&row.label, first_words(&words));
    let why = match (one, calculated) {
        (true, true) => "is a parameter or a calculation, which gEdit does not work out",
        (true, false) => "is written in a form gEdit does not read",
        (false, true) => "are parameters or calculations, which gEdit does not work out",
        (false, false) => "are written in a form gEdit does not read",
    };
    let text = if one {
        format!("{label}: the {what} {listed} {why}, so it is not in the range.")
    } else {
        format!("{label}: the {what}s {listed} {why}, so they are not in the range.")
    };
    Some(Finding::new(line, "info", text))
}

/// One finding per tool and reason, anchored at the first block it happened on.
fn findings_of(row: &Row, spec: &Spec) -> Vec<Finding> {
    let mut out = Vec::new();
    for (what, prefix) in [("speed", "variable:"), ("feed", "variable-feed:")] {
        out.extend(variable_finding(row, what, prefix));
    }
    let unread = |reason: &str| reason.starts_with("variable");
    for (reason, (line, count)) in row.skipped.iter().filter(|(reason, _)| !unread(reason)) {
        let count = *count;
        let text = if reason == "pitch" {
            format!(
                "the F of {} is a thread pitch, not a feed rate",
                blocks_text(count)
            )
        } else if let Some(rest) = reason.strip_prefix("lead:") {
            // NC-13: the lead is another word, and the thread is not cut with this F.
            let (code, leads) = rest.split_once(':').unwrap_or((rest, ""));
            let words: Vec<&str> = leads.split(',').collect();
            format!(
                "the F of {} is not {} lead and is not cut with ({} takes its lead from {})",
                if count == 1 {
                    "1 thread block".to_string()
                } else {
                    format!("{} thread blocks", count)
                },
                if count == 1 { "its" } else { "their" },
                code,
                if words.len() == 1 {
                    words[0].to_string()
                } else {
                    format!(
                        "{} or {}",
                        words[..words.len() - 1].join(", "),
                        words[words.len() - 1]
                    )
                },
            )
        } else if reason == "ambiguous" {
            format!(
                "the F of {} may be a thread lead rather than a feed rate, because its \
                 code is a threading cycle on another kind of machine or in another \
                 G-code system",
                blocks_text(count)
            )
        } else if reason == "stored" {
            format!(
                "the F of {} is the number of a feed stored on the machine ({}), not a feed \
                 rate",
                blocks_text(count),
                stored_words(row, &spec.feed_address).join(", ")
            )
        } else if let Some(code) = reason.strip_prefix("angle:") {
            format!(
                "the S of {} is a spindle position ({} is in force), not a spindle speed",
                blocks_text(count),
                code
            )
        } else if let Some(word) = reason.strip_prefix("unread:") {
            format!("{word} stands in a block with text gEdit does not read")
        } else if let Some(word) = reason.strip_prefix("behind:") {
            format!(
                "{word} stands behind a variable that its block sets, and gEdit does not know \
                 whether the control reads both"
            )
        } else if reason == "css" {
            format!(
                "the S of {} is a surface speed in {}, not a spindle speed",
                blocks_text(count),
                row.surface_tag()
            )
        } else if reason == "rpm" {
            format!(
                "the S of {} is a spindle speed in rpm, not a surface speed",
                blocks_text(count)
            )
        } else if reason == "limit" {
            format!(
                "the S of {} is a speed limit, not a spindle speed",
                blocks_text(count)
            )
        } else {
            // The range's own unit, so that "not per minute" is never claimed of a turning
            // program whose range is per revolution.
            format!(
                "the feed of {} is in {}, not {}",
                blocks_text(count),
                reason.split_once(':').map_or("", |(_, mode)| {
                    spec.mode_codes.get(mode).map_or(mode, String::as_str)
                }),
                unit_text(row.feed_unit.as_deref().unwrap_or("per-minute")).unwrap_or("per minute"),
            )
        };
        out.push(Finding::new(
            *line,
            "info",
            format!("{}: {}, so it is not in the range.", row.label, text),
        ));
    }
    out
}

/// The one-line message above the table.
fn summary(rows: &[&Row], unnamed: i64, tool_words: i64, lathe: bool) -> String {
    if rows.is_empty() {
        if unnamed > 0 {
            return "No tool numbers found.".to_string();
        }
        if tool_words > 0 && !lathe {
            return format!(
                "No tool change found, but {}. This profile reads a tool change as a code \
                 of its own; a turning program that changes tool with a bare T word belongs \
                 to a lathe profile.",
                if tool_words == 1 {
                    "1 tool word was seen".to_string()
                } else {
                    format!("{} tool words were seen", tool_words)
                }
            );
        }
        return "No tool changes found.".to_string();
    }
    let without = rows
        .iter()
        .filter(|row| row.description.as_deref().unwrap_or("").is_empty())
        .count();
    let count = if rows.len() == 1 {
        "1 tool".to_string()
    } else {
        format!("{} tools", rows.len())
    };
    if without == 0 {
        count
    } else {
        format!("{}, {} without a description", count, without)
    }
}

fn column(key: &str, label: &str) -> Json {
    let mut obj = Obj::new();
    obj.insert("key", Json::from(key));
    obj.insert("label", Json::from(label));
    Json::Obj(obj)
}

/// Fagor: a stored text, a called part or a turned turret can change the tool where the list does
/// not see it ([`Unseen`]). One finding for the run, at the first such line.
fn unseen_finding(
    cp: &CompiledProfile,
    preceding: &[&str],
    lines: &[&str],
    base: i64,
) -> Option<Finding> {
    let unseen = Unseen::of(cp, preceding.iter().chain(lines).copied())?;
    let changes = unseen.places.iter().filter(|(_, (_, does))| does.tool);
    let mut places: Vec<(usize, &str)> = changes
        .filter_map(|(index, (text, _))| Some((index.checked_sub(preceding.len())?, text.as_str())))
        .collect();
    places.sort_unstable();
    let (first, text) = places.first()?;
    let more = match places.len() - 1 {
        0 => String::new(),
        1 => ", and so can 1 more line".to_string(),
        more => format!(", and so can {more} more lines"),
    };
    let message = format!(
        "{text} can change the tool{more}. The list reads each line where it stands and does not \
         follow stored texts, called parts and the turret: a tool can be missing here, and a feed \
         or a speed can stand with another tool."
    );
    Some(Finding::new(base + *first as i64, "warning", message))
}

/// The command's name in an error on stderr.
const SCRIPT: &str = "Tool list";

/// Runs the Tool list over `lines` (the input, split at `\n`) with the script context
/// `context`, and answers what `tool_list.py` writes.
pub fn run(context: &Json, lines: &[String]) -> Outcome {
    let mut setup = match run::prepare(SCRIPT, context, lines, |_, _, _| Ok(())) {
        Ok(setup) => setup,
        Err(outcome) => return outcome,
    };
    // 5d-54: the ISO parts of a Sinumerik program are not read as Siemens code: their lines are
    // blank for all that follows, and a row of the list names them.
    let mut unread = run::iso_lines(context, &setup.scope, lines);
    let kept: Vec<String>;
    let lines = if unread.is_empty() {
        lines
    } else {
        let keep = |(line, number): (&String, i64)| {
            let hidden = unread.iter().any(|part| part.holds(number));
            if hidden {
                String::new()
            } else {
                line.clone()
            }
        };
        let (first, above) = (setup.scope.first, setup.scope.preceding.len() as i64);
        kept = lines.iter().zip(first..).map(keep).collect();
        let preceding = setup.scope.preceding.iter().zip(first - above..);
        setup.scope.preceding = preceding.map(keep).collect();
        &kept
    };
    // The list names the lines of the input only.
    let input_last = setup.scope.first + lines.len() as i64 - 1;
    unread.retain(|part| part.first <= input_last && part.last >= setup.scope.first);
    for part in &mut unread {
        part.first = part.first.max(setup.scope.first);
        part.last = part.last.min(input_last);
    }
    let unread = unread;
    let cp = &setup.cp;
    let params = context.get("params");
    let codes = &setup.codes;
    let base_line = setup.scope.first;

    let mut spec = Spec::new(cp, params);
    let machine_params = machine::machine_params(context);
    spec.units = match machine_params.get("params").get("units").as_str() {
        Some(units) if surface_unit(units).is_some() => units.to_string(),
        _ => "mm".to_string(),
    };
    let variants = cp.profile.get("machineParams").get("variants");
    let has_variant = |id: &str| {
        let id = Some(id);
        variants.items().iter().any(|v| v.get("id").as_str() == id)
    };
    let sources = context.get("machine").get("source").get("variants");
    spec.tool_split_assumed =
        has_variant("toolWord") && sources.get("toolWord").as_str() != Some("machine");
    let written_as = |mode: &str| {
        let unit = unit_of_mode(mode)?;
        // `G94` of a Fanuc lathe in system A is a facing cycle: only a code that sets the mode
        // names it (0i-F Plus operator's manual B-64694EN, p. 124-125).
        let named = |name: &str| {
            codes.iter().any(|entry| {
                entry.json.get("code").as_str() == Some(name)
                    && entry.sets.text("feedUnit") == Some(unit)
            })
        };
        (!named(mode)).then_some(())?;
        codes
            .iter()
            .find(|entry| entry.sets.text("feedUnit") == Some(unit))?
            .json
            .get("code")
            .as_str()
            .map(str::to_string)
    };
    spec.mode_codes = ["G93", "G94", "G95", "G931"]
        .into_iter()
        .filter_map(|mode| Some((mode.to_string(), written_as(mode)?)))
        .collect();
    // The lines above a selection, when the context carries all of them.
    let preceding = &setup.scope.preceding;
    let line_refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let preceding_refs: Vec<&str> = preceding.iter().map(String::as_str).collect();

    // M12 (AD-32): a program whose channels are sections of one file is listed per channel.
    let groups = setup.channel_groups(lines);
    let mut grouped: Vec<(Option<&Group>, Vec<Row>)> = Vec::new();
    let mut findings: Vec<Finding> = Vec::new();
    let (mut unnamed, mut tool_words) = (0i64, 0i64);
    match &groups {
        None => {
            let built = build(
                &line_refs,
                cp,
                &mut spec,
                codes,
                base_line,
                Some(&preceding_refs),
                None,
                None,
                &unread,
            );
            findings = built.findings;
            unnamed = built.unnamed;
            tool_words = built.tool_words;
            grouped.push((None, built.rows));
        }
        Some(groups) => {
            let outside = channels::outside_lines(context, lines);
            for group in groups {
                let built = build(
                    &group.lines,
                    cp,
                    &mut spec,
                    codes,
                    base_line,
                    Some(&group.preceding),
                    Some(&group.numbers),
                    group.channel.is_some().then_some(outside.as_slice()),
                    &unread,
                );
                for mut finding in built.findings {
                    finding.message = format!("{}: {}", group.name, finding.message);
                    findings.push(finding);
                }
                unnamed += built.unnamed;
                tool_words += built.tool_words;
                grouped.push((Some(group), built.rows));
            }
            findings.sort_by_key(|finding| finding.line);
        }
    }
    if let Some(finding) = unseen_finding(cp, &preceding_refs, &line_refs, base_line) {
        findings.push(finding);
        findings.sort_by_key(|finding| finding.line);
    }
    let rows: Vec<&Row> = grouped.iter().flat_map(|(_, rows)| rows.iter()).collect();

    // The offsets are a turret's: the column appears only when a call carried one.
    let offsets = rows.iter().any(|row| !row.offsets.is_empty());

    let mut columns: Vec<Json> = Vec::new();
    if groups.is_some() {
        columns.push(column("channel", "Channel"));
    }
    columns.push(column("tool", "Tool"));
    if offsets {
        columns.push(column("offsets", "Offsets"));
    }
    columns.push(column("description", "Description"));
    columns.push(column("line", "First call"));
    columns.push(column("calls", "Calls"));
    if spec.feed_speed {
        columns.push(column("feed", "Feed"));
        columns.push(column("speed", "Speed"));
    }

    let mut table: Vec<Json> = Vec::new();
    for (group, group_rows) in &grouped {
        let mut parts = unread
            .iter()
            .filter(|part| group.is_none_or(|group| group.numbers.contains(&part.first)))
            .peekable();
        // The rows stand in the order of their lines, the lines that were not read among them.
        let mut unread_above = |table: &mut Vec<Json>, line: i64| {
            while let Some(part) = parts.next_if(|part| part.first <= line) {
                let mut entry = Obj::new();
                if let Some(group) = group {
                    entry.insert("channel", Json::from(group.name.as_str()));
                }
                entry.insert("tool", Json::from(""));
                let text = format!(
                    "Not read: {} in the ISO dialect ({})",
                    part.text(),
                    part.why
                );
                entry.insert("description", Json::from(text));
                entry.insert("line", Json::Int(part.first));
                entry.insert("reason", Json::from("iso-part"));
                table.push(Json::Obj(entry));
            }
        };
        for row in group_rows {
            unread_above(&mut table, row.line);
            let mut entry = Obj::new();
            if let Some(group) = group {
                entry.insert("channel", Json::from(group.name.as_str()));
            }
            entry.insert("tool", Json::from(row.label.as_str()));
            if offsets {
                entry.insert("offsets", Json::from(row.offsets.join(", ")));
            }
            entry.insert(
                "description",
                Json::from(row.description.as_deref().unwrap_or("")),
            );
            entry.insert("line", Json::Int(row.line));
            entry.insert("calls", Json::Int(row.calls));
            if spec.feed_speed {
                // NC-13: a range in another unit than the program's own says which.
                let feed_unit = row.feed_unit.as_deref();
                let feed_tag = if feed_unit != Some(spec.feed_unit.as_str()) {
                    default_unit_tag(feed_unit.unwrap_or(""))
                } else {
                    None
                };
                // A stored feed has no rate in the program: listed apart from the range.
                let mut parts = vec![range_text(&row.feeds, feed_unit, feed_tag)];
                if !row.stored.is_empty() {
                    let words = stored_words(row, &spec.feed_address);
                    parts.push(format!("stored {}", words.join(", ")));
                }
                parts.retain(|part| !part.is_empty());
                entry.insert("feed", Json::from(parts.join("; ")));
                let speed_unit = row.speed_unit.as_deref();
                let surface_tag;
                let speed_tag: Option<&str> = if speed_unit == Some("surface") {
                    surface_tag = row.surface_tag();
                    Some(surface_tag.as_str())
                } else if speed_unit != Some(spec.speed_unit.as_str()) {
                    default_unit_tag(speed_unit.unwrap_or(""))
                } else {
                    None
                };
                let speed = range_text(&row.speeds, speed_unit, speed_tag);
                // T116: the speeds of another spindle follow, each under its own word.
                let mut parts: Vec<String> = vec![speed];
                parts.extend(
                    row.by_spindle.iter().map(|(word, values)| {
                        format!("{}{}", word, range_text(values, None, None))
                    }),
                );
                parts.retain(|part| !part.is_empty());
                entry.insert("speed", Json::from(parts.join("; ")));
            }
            table.push(Json::Obj(entry));
        }
        unread_above(&mut table, i64::MAX);
    }

    let message = if groups.is_none() {
        let message = summary(&rows, unnamed, tool_words, spec.lathe);
        match run::own_channel(context) {
            Some(own) => format!(
                "{}. This document is {}; the other channels are separate runs.",
                message.trim_end_matches('.'),
                own
            ),
            None => message,
        }
    } else if !grouped.iter().any(|(_, rows)| !rows.is_empty()) {
        summary(&[], unnamed, tool_words, spec.lathe)
    } else {
        // `Channel 1: 3 tools; Channel 2: 2 tools, 1 without a description`
        let mut parts: Vec<String> = Vec::new();
        for (group, group_rows) in &grouped {
            let group = match group {
                Some(group) => group,
                None => continue,
            };
            if group.channel.is_none() && group_rows.is_empty() {
                continue;
            }
            let refs: Vec<&Row> = group_rows.iter().collect();
            parts.push(format!(
                "{}: {}",
                group.name,
                summary(&refs, 0, 0, false)
                    .trim_end_matches('.')
                    .replace("No tool changes found", "no tool changes")
            ));
        }
        parts.join("; ")
    };
    let message = match unread.as_slice() {
        [] => message,
        [part] => format!(
            "{}. Not read: {} in the ISO dialect.",
            message.trim_end_matches('.'),
            part.text()
        ),
        parts => format!(
            "{}. Not read: {} parts in the ISO dialect.",
            message.trim_end_matches('.'),
            parts.len()
        ),
    };

    let findings: Vec<Json> = findings.iter().map(Finding::to_json).collect();
    Outcome::ok(&script::report(
        SCRIPT,
        &columns,
        &table,
        Some(&message),
        Some(&findings),
    ))
}
