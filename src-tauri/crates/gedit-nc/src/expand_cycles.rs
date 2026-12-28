//! Expand Drilling Cycles (`expand_cycles.py`): replaces the drilling, peck drilling and boring
//! cycles of a milling program with the plain moves they make and hands the program back as an
//! envelope. One walk with the path tracker; [`crate::cycles::holes_of`] says how every cycle
//! block moves, this module writes the moves in the dialect's own forms.

#![allow(clippy::too_many_arguments)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use crate::code_entry::CodeEntries;
use crate::cycles::{self, CycleRead, CycleRefusal, Hole, HoleMove, PeckValues};
use crate::decimal::{Context, Decimal};
use crate::geom::{self, Wrote};
use crate::json::{py_repr, Json, Obj};
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::machine;
use crate::modal::{self, py_str};
use crate::path::{PathTracker, Running, Step, Ways};
use crate::run::{
    self, count_text, decimal_value, entry_params, machine_note, prepare, quote, splice, trim,
    unprimed_envelope, Findings,
};
use crate::script::{self, Outcome};

/// The script's name in an error on stderr and in the messages.
pub const SCRIPT: &str = "Expand Drilling Cycles";

/// The form's labels, for its errors.
const LABEL_RETRACT: &str = "High-speed peck retract (G73)";
const LABEL_CLEARANCE: &str = "Deep peck clearance (G83)";
const LABEL_UNITS: &str = "Units of the peck values";

/// The reasons of the run itself, beside [`cycles::REASONS`].
pub const RUN_REASONS: [&str; 2] = ["no-database", "selection-unprimed"];

/// At most this many findings; the rest are counted in the message.
pub const MAX_FINDINGS: usize = 1000;

/// How the message counts the refused blocks by their first reason (singular, plural).
const REASON_TEXT: [(&str, &str, &str); 26] = [
    (
        "no-schema",
        "cycle gEdit has no description of",
        "cycles gEdit has no description of",
    ),
    (
        "tapping",
        "tapping or thread cycle",
        "tapping or thread cycles",
    ),
    ("lathe", "turning program", "turning programs"),
    (
        "param-unknown",
        "cycle with a value gEdit does not know",
        "cycles with a value gEdit does not know",
    ),
    (
        "param-not-default",
        "cycle with a value other than its default",
        "cycles with a value other than its default",
    ),
    (
        "variant-unknown",
        "cycle run in a way gEdit does not write out",
        "cycles run in a way gEdit does not write out",
    ),
    (
        "value-missing",
        "cycle missing a value",
        "cycles missing a value",
    ),
    (
        "expression",
        "cycle with a variable or a calculation",
        "cycles with a variable or a calculation",
    ),
    (
        "machine-dependent",
        "cycle with a value whose reading depends on the machine",
        "cycles with a value whose reading depends on the machine",
    ),
    (
        "radius-comp",
        "cycle under radius compensation",
        "cycles under radius compensation",
    ),
    (
        "plane",
        "cycle outside the XY plane",
        "cycles outside the XY plane",
    ),
    (
        "frame",
        "cycle in a tilted or turned frame",
        "cycles in a tilted or turned frame",
    ),
    (
        "start-unknown",
        "cycle whose start position is not known",
        "cycles whose start position is not known",
    ),
    (
        "distance-assumed",
        "cycle whose distance mode is not stated",
        "cycles whose distance mode is not stated",
    ),
    (
        "return-assumed",
        "cycle whose return level is not stated",
        "cycles whose return level is not stated",
    ),
    (
        "depth-direction",
        "cycle whose bottom is not below its start",
        "cycles whose bottom is not below their start",
    ),
    (
        "initial-level",
        "cycle that starts at or below the bottom of its hole",
        "cycles that start at or below the bottom of their hole",
    ),
    (
        "peck-retract-missing",
        "cycle without the high-speed peck retract",
        "cycles without the high-speed peck retract",
    ),
    (
        "peck-clearance-missing",
        "cycle without the deep peck clearance",
        "cycles without the deep peck clearance",
    ),
    (
        "call-form",
        "cycle call that is not written out",
        "cycle calls that are not written out",
    ),
    (
        "block-skip",
        "block with a block skip (/)",
        "blocks with a block skip (/)",
    ),
    (
        "selection-inside",
        "cycle cut by the selection",
        "cycles cut by the selection",
    ),
    (
        "restore-outside",
        "cycle whose mode would have to be restored below the selection",
        "cycles whose mode would have to be restored below the selection",
    ),
    (
        "renumber-outside",
        "block the renumbering would reach below the selection",
        "blocks the renumbering would reach below the selection",
    ),
    (
        "no-code",
        "cycle with a move the database has no single code for",
        "cycles with a move the database has no single code for",
    ),
    (
        "resolution",
        "cycle with a value that does not fit its word",
        "cycles with a value that does not fit its word",
    ),
];

/// The reasons whose finding says what it concerns (the detail in brackets).
const DETAILED: [&str; 14] = [
    "param-unknown",
    "param-not-default",
    "variant-unknown",
    "value-missing",
    "expression",
    "machine-dependent",
    "plane",
    "frame",
    "start-unknown",
    "call-form",
    "block-skip",
    "no-code",
    "resolution",
    "selection-inside",
];

/// The profiles whose manual says what a block skip `/` does to a block that writes only a
/// position ([`Writer::hole_can_be_skipped`]): everything from the mark on is ignored, by the
/// state of the switch when the control reads the block. Fanuc 16/18-MB B-63534EN-02, p. 201 and
/// 202; Brother S500X1/S700X1 programming, p. 19; Sinumerik 840D sl NC programming, 2019, p. 52
/// and 53, and for `MCALL` job planning, 2013, p. 190 and 191. No page of Haas says it.
const SKIP_PROFILES: [&str; 3] = ["fanuc-gcode", "brother", "sinumerik-mill"];

/// The place of a reason in the order of [`cycles::REASONS`], then the run's own.
fn reason_place(reason: &str) -> Option<usize> {
    if let Some(place) = cycles::reason_place(reason) {
        return Some(place);
    }
    RUN_REASONS
        .iter()
        .position(|known| *known == reason)
        .map(|place| cycles::REASONS.len() + place)
}

/// Every reason in order (`REASON_PLACE`).
fn reasons_in_order() -> Vec<&'static str> {
    cycles::REASONS
        .iter()
        .map(|(id, _)| *id)
        .chain(RUN_REASONS.iter().copied())
        .collect()
}

// ---------------------------------------------------------------------------
// The form
// ---------------------------------------------------------------------------

/// The run's form, checked: the two peck values of the machine (Q4-9), each empty or a number
/// of 0 or more, and their units.
pub struct Params {
    pub pecks: PeckValues,
    pub units: Option<String>,
}

impl Params {
    pub fn new(values: &Json, _profile: &Json) -> Result<Params, String> {
        let mut found: Vec<Option<Decimal>> = Vec::new();
        for (key, label) in [
            ("peckRetract", LABEL_RETRACT),
            ("peckClearance", LABEL_CLEARANCE),
        ] {
            let raw = values.get(key);
            if raw.is_null() || raw.as_str() == Some("") {
                found.push(None);
                continue;
            }
            let number = match decimal_value(raw) {
                Some(number) => number,
                None => return Err(format!("{}: {} is not a number.", label, py_repr(raw))),
            };
            if number < Decimal::zero() {
                return Err(format!(
                    "{}: a value of 0 or more is needed, not {}.",
                    label,
                    trim(&number)
                ));
            }
            found.push(Some(number));
        }
        let clearance = found.pop().flatten();
        let retract = found.pop().flatten();
        let raw = values.get("motionUnits");
        let units = if raw.is_null() || raw.as_str() == Some("") {
            None
        } else if matches!(raw.as_str(), Some("mm") | Some("inch")) {
            raw.as_str().map(str::to_string)
        } else {
            return Err(format!(
                "{}: {} is not mm or inch.",
                LABEL_UNITS,
                py_repr(raw)
            ));
        };
        Ok(Params {
            pecks: PeckValues { retract, clearance },
            units,
        })
    }
}

// ---------------------------------------------------------------------------
// One line of the run
// ---------------------------------------------------------------------------

/// One line of the selection or the document and what the run makes of it.
struct Line<'a> {
    number: i64,
    text: String,
    step: Rc<Step<'a>>,
    /// What the line becomes: `None` as written, else the lines written in its place.
    out: Option<Vec<String>>,
    refusals: Vec<CycleRefusal>,
    expanded: bool,
    end_pgm: bool,
}

/// A cycle block written as words with a repeat count of 0 and no position: it drills no hole.
fn stores_only(read: &CycleRead, holes: &[Hole]) -> bool {
    read.form == "word" && holes.is_empty() && read.words.contains_key("repeat")
}

/// The hole stands elsewhere on `axis` when the program comes to the block of `step` another way:
/// past a block that can be skipped, or by a jump. A position the block writes itself holds on
/// every way.
fn place_varies(step: &Step, axis: &str) -> bool {
    let written = step
        .reads
        .iter()
        .any(|read| read.axis == axis && read.incremental == Some(false) && read.value.is_some());
    step.unsure.contains(axis) && !written
}

fn significant(token: &Token) -> bool {
    !matches!(
        token.kind,
        Kind::Whitespace | Kind::BlockNumber | Kind::Continuation | Kind::Comment
    )
}

static NULL: Json = Json::Null;

fn py_rstrip(text: &str) -> &str {
    text.trim_end_matches(lex::py_isspace)
}

/// `" ".join(text.split())`.
fn fold_blanks(text: &str) -> String {
    text.split(lex::py_isspace)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `a != b` for two optional numbers (`None` equals only `None`).
fn opt_ne(a: &Option<Decimal>, b: &Option<Decimal>) -> bool {
    match (a, b) {
        (None, None) => false,
        (Some(a), Some(b)) => a != b,
        _ => true,
    }
}

/// The decimals of a value as one key: equal numbers, equal keys (`Decimal` hashes by value).
fn value_key(value: &Decimal) -> String {
    if value.is_zero() {
        return "0".to_string();
    }
    let mut text = value.to_plain();
    if text.contains('.') {
        let kept = text.trim_end_matches('0').trim_end_matches('.').len();
        text.truncate(kept);
    }
    text
}

/// What the written program has in force while the moves of one block are written.
struct OutState {
    motion: Option<String>,
    feed: Option<Decimal>,
}

/// A cycle the control runs in the written program.
#[derive(Clone)]
struct CycleOn {
    code: String,
    /// The line it was started on.
    line: i64,
    /// `MCALL` or `M89` repeats it: a motion code does not end it.
    called: bool,
}

/// What a jump back leaves unknown at its target.
type Entered = (BTreeSet<String>, Ways);

struct Writer<'a> {
    context: &'a Json,
    cp: &'a CompiledProfile,
    pecks: PeckValues,
    pecks_units: Option<String>,
    tracker: PathTracker<'a>,
    feed_address: String,
    rapid_word: Option<String>,
    lines: Vec<Line<'a>>,
    base_line: i64,
    is_selection: bool,
    /// The motion code (canonical) and the feed (a number) in force in the written program.
    out_motion: Option<String>,
    out_motion_known: bool,
    out_feed: Option<Decimal>,
    out_feed_known: bool,
    /// How the program writes its motion and spindle codes (the last one written, as written).
    style_motion: Option<String>,
    style_spindle: Option<String>,
    /// A mode a cycle left that the next block has to get back: the line of the cycle (its
    /// place in `lines`).
    pending_motion: Option<usize>,
    pending_feed: Option<usize>,
    /// The last block that another motion code, and another feed, can be in force at when the
    /// program comes there by another way.
    meeting: (Option<i64>, Option<i64>),
    /// The motion code, and the feed, are not the same on every way to this place (`/F150.`
    /// above).
    varies: (bool, bool),
    /// The first `G` code the code database does not have since a cycle was started, and its
    /// line: it may end that cycle or start another one.
    unread: Option<(String, i64)>,
    /// The last line with a `/` that is not at its start ([`split_at`]).
    split: Option<i64>,
    /// `MCALL CYCLE...` lines by number: the places of the tokens that leave when a block
    /// expands it.
    mcall_lines: BTreeMap<i64, Vec<usize>>,
    mcall_used: BTreeSet<i64>,
    cycles: i64,
    holes: i64,
    blocks: i64,
    definitions: Vec<i64>,
    /// The cycle blocks with a repeat count of 0 and no position, left as written, with the
    /// repeat count as written.
    kept_data: Vec<(usize, String)>,
    cycle_kept: Option<usize>,
    /// The lines the kept cycle was read from: the earliest line with one of its values or its
    /// code, and the line of the feed in force.
    kept_from: (i64, Option<i64>),
    /// The cycle the control runs at this place of the written program: one from above the
    /// selection, one a block left as written stores (`K0`), or one of an `MCALL` line that
    /// stays. A hole written out ends it, but not one that is called.
    cycle_on: Option<CycleOn>,
    /// The `MCALL` cycle in force in the input before the line, whether its line stays or not.
    before_mcall: Option<CycleOn>,
    /// The line that started the cycle in force, while the tool stands where a hole of it was
    /// written out and nothing but a stop or a coolant code came since.
    over_hole: Option<i64>,
    numbering_step: Json,
    renumbers: bool,
    before_motion: Option<String>,
    before_feed: Option<String>,
    before_cycle: Option<String>,
    words: HashMap<(String, String, String), Wrote>,
    dwells: Vec<&'a Json>,
    orients: Vec<&'a Json>,
    stops: BTreeMap<String, Vec<&'a Json>>,
    /// The blocks another block further down goes back to, and what does not hold there on
    /// that way.
    entered: BTreeMap<i64, Entered>,
    /// The same, as this walk sees them.
    seen: BTreeMap<i64, Entered>,
    /// An error Python would have raised as an exception.
    error: Option<String>,
}

impl<'a> Writer<'a> {
    fn new(
        context: &'a Json,
        cp: &'a CompiledProfile,
        entries: Rc<CodeEntries<'a>>,
        params: &Params,
    ) -> Writer<'a> {
        let mut tracker = PathTracker::with_entries(context, cp, entries, false, true);
        tracker.follow_ways();
        let profile = tracker.profile;
        let addresses = profile.get("addresses");
        let feed = addresses.get("feed");
        let feed_address = if feed.truthy() {
            py_str(feed)
        } else {
            "F".to_string()
        }
        .to_uppercase();
        let rapid_word = addresses.get("rapid").as_str().map(str::to_string);
        let numbering = profile.get("numbering");
        let renumbers = numbering.get("mode").as_str() == Some("consecutive");
        let codes: Vec<&'a Json> = tracker
            .codes
            .iter()
            .filter(|entry| entry.as_obj().is_some())
            .collect();
        let dwells = codes
            .iter()
            .copied()
            .filter(|entry| cycles::dwell_form_of(Some(entry)).is_some())
            .collect();
        let orients = codes
            .iter()
            .copied()
            .filter(|entry| entry.get("orient").is_true())
            .collect();
        let mut stops: BTreeMap<String, Vec<&'a Json>> = BTreeMap::new();
        for entry in &codes {
            if tracker.entries.of(entry).sets.text("spindle") == Some("off") {
                stops
                    .entry(py_str(entry.get("group")))
                    .or_default()
                    .push(entry);
            }
        }
        Writer {
            context,
            cp,
            pecks: params.pecks.clone(),
            pecks_units: params.units.clone(),
            tracker,
            feed_address,
            rapid_word,
            lines: Vec::new(),
            base_line: 1,
            is_selection: false,
            out_motion: None,
            out_motion_known: true,
            out_feed: None,
            out_feed_known: true,
            style_motion: None,
            style_spindle: None,
            pending_motion: None,
            pending_feed: None,
            meeting: (None, None),
            varies: (false, false),
            unread: None,
            split: None,
            mcall_lines: BTreeMap::new(),
            mcall_used: BTreeSet::new(),
            cycles: 0,
            holes: 0,
            blocks: 0,
            definitions: Vec::new(),
            kept_data: Vec::new(),
            cycle_kept: None,
            kept_from: (0, None),
            cycle_on: None,
            before_mcall: None,
            over_hole: None,
            numbering_step: numbering.get("step").clone(),
            renumbers,
            before_motion: None,
            before_feed: None,
            before_cycle: None,
            words: HashMap::new(),
            dwells,
            orients,
            stops,
            entered: BTreeMap::new(),
            seen: BTreeMap::new(),
            error: None,
        }
    }

    // -- the walk ---------------------------------------------------------------------

    fn walk(
        &mut self,
        preceding: &[String],
        lines: &[String],
        following: &[String],
        base_line: i64,
    ) {
        let mut state: Option<LineState> = None;
        self.base_line = base_line;
        let first = base_line - preceding.len() as i64;
        for (offset, text) in preceding.iter().enumerate() {
            self.enter(first + offset as i64);
            let (next, step) = self.tracker.line(text, first + offset as i64, state, false);
            state = Some(next);
            self.note_ways(&step);
            let pecks = self.pecks_for(&step);
            cycles::holes_of(&step, &mut self.tracker, &pecks, self.context);
            self.follow(&step);
            self.leave(&step);
        }
        self.cycle_on = self.cycle_in_force();
        for (index, text) in lines.iter().enumerate() {
            let number = base_line + index as i64;
            // What the input has in force when the line starts (a block skipped by `/` leaves it).
            self.before_motion = self.in_motion();
            self.before_feed = self.in_feed();
            self.before_cycle = self.tracker.interp.active_cycle().map(str::to_string);
            self.before_mcall = self
                .cycle_in_force()
                .filter(|_| self.tracker.interp.modal_call().is_none())
                .filter(|cycle| cycle.called);
            self.enter(number);
            let (next, step) = self.tracker.line(text, number, state, true);
            state = Some(next);
            self.note_ways(&step);
            let step = Rc::new(step);
            let masked: Vec<char> = step.masked.chars().collect();
            let end_pgm = self
                .cp
                .patterns
                .program_end
                .iter()
                .any(|regex| regex.search(&masked).is_some());
            self.lines.push(Line {
                number,
                text: text.clone(),
                step: step.clone(),
                out: None,
                refusals: Vec::new(),
                expanded: false,
                end_pgm,
            });
            let li = self.lines.len() - 1;
            let pecks = self.pecks_for(&step);
            let (holes, refusals) =
                cycles::holes_of(&step, &mut self.tracker, &pecks, self.context);
            if !refusals.is_empty() {
                self.lines[li].refusals.extend(refusals);
                self.follow(&step);
            } else if step.ways.running.is_some() && self.starts_cycle(&step) {
                // `/G80` above, or a jump over the `G80`: where it does not run, the cycle above
                // is still on, and the moves written here would drill with its values.
                self.refuse_at(
                    li,
                    "start-unknown",
                    "the drilling cycle is not the same on every way to this block",
                );
                self.follow(&step);
            } else if step.cycle.as_deref().is_some_and(|cycle| !cycle.is_empty()) {
                let read = cycles::last_read(&self.tracker).cloned();
                match read {
                    None => self.refuse_at(li, "no-schema", ""),
                    Some(_) if self.unread.is_some() => {
                        if let Some((code, line)) = self.unread.take() {
                            let detail = format!(
                                "{} on line {} is not in the code database, and it may end this cycle or start another one",
                                code, line
                            );
                            self.refuse_at(li, "call-form", &detail);
                        }
                        self.follow(&step);
                    }
                    Some(_) if split_at(&step).is_some() || self.split.is_some() => {
                        self.refuse_split(li, &step);
                        self.follow(&step);
                    }
                    Some(read) => {
                        if skips(&step) && !self.hole_can_be_skipped(&step, &read, &holes) {
                            // The moves written for the cycle would not carry the `/`.
                            self.refuse_at(li, "block-skip", "");
                            self.follow(&step);
                        } else if read.returns_low && !holes.is_empty() {
                            // The return is no move up: written out, it was no line at all.
                            self.refuse_at(li, "initial-level", "");
                            self.follow(&step);
                        } else if stores_only(&read, &holes) {
                            self.keep_data(li, &step, &read);
                        } else {
                            self.selection_start(li, &read);
                            self.expand(li, &step, &read, &holes);
                        }
                    }
                }
            } else {
                if skips(&step) && self.skipped_cycle_data(&step) {
                    // A skipped definition, `MCALL`, cycle data, return mode or cancel changes
                    // the cycle the written moves were worked out from.
                    self.refuse_at(li, "block-skip", "");
                }
                let stands = |code: &str| ["M0", "M1", "M7", "M8", "M9"].contains(&code);
                if !step.moves.is_empty() || !step.entries.iter().all(|(_, code, _)| stands(code)) {
                    self.over_hole = None;
                }
                self.keep(li, &step);
            }
            if self.tracker.interp.active_cycle().is_none() {
                // The input ends the cycle here (`G80`, a motion code), and the control with it.
                self.cycle_kept = None;
                self.cycle_on = None;
            }
            if end_pgm {
                // Nothing after the end of a program needs what a cycle left.
                self.pending_motion = None;
                self.pending_feed = None;
            }
            self.leave(&step);
        }
        if self.is_selection {
            self.selection_end();
        }
        // Below a selection only the jumps back into it matter.
        let below = following
            .iter()
            .rposition(|text| self.tracker.may_jump(text))
            .map_or(0, |last| last + 1);
        for (offset, text) in following[..below].iter().enumerate() {
            let number = base_line + (lines.len() + offset) as i64;
            self.enter(number);
            let (next, step) = self.tracker.line(text, number, state, false);
            state = Some(next);
            self.note_ways(&step);
            let pecks = self.pecks_for(&step);
            cycles::holes_of(&step, &mut self.tracker, &pecks, self.context);
            self.leave(&step);
        }
    }

    /// The block runs a cycle, or `MCALL` in it makes one run at the positions below.
    fn starts_cycle(&self, step: &Step<'a>) -> bool {
        let runs = step.cycle.as_deref().is_some_and(|cycle| !cycle.is_empty());
        runs || step.tokens.iter().any(|token| token.kind == Kind::Call)
            && step.entries.iter().any(|(entry, _, _)| {
                self.tracker.entries.of(entry).sets.text("cycle") == Some("call-modal-next")
            })
    }

    /// The cycle in force in the program as it was read.
    fn cycle_in_force(&self) -> Option<CycleOn> {
        let interp = &self.tracker.interp;
        interp.active_cycle_at().map(|cycle| CycleOn {
            code: cycle.code.clone(),
            line: cycle.line,
            called: interp.cycle_is_called(),
        })
    }

    /// A block further down goes back to the line `number`, which is read next.
    fn enter(&mut self, number: i64) {
        if let Some((axes, ways)) = self.entered.get(&number) {
            self.tracker.enter(axes, ways);
        }
    }

    /// Another way than the line above comes to the block of `step`: the motion code and the
    /// feed above it may not be in force there. And the jumps back the block makes.
    fn note_ways(&mut self, step: &Step<'a>) {
        if step.ways.motion {
            self.out_motion = None;
            self.out_motion_known = false;
            self.meeting.0 = Some(step.line);
        }
        if step.ways.feed {
            self.out_feed = None;
            self.out_feed_known = false;
            self.meeting.1 = Some(step.line);
        }
        self.varies = (step.ways.motion_varies, step.ways.feed_varies);
        if self.tracker.ends_running(step, Running::Motion) {
            self.unread = None;
        }
        if let (Some(code), Some(Running::Motion), None) = (
            step.unknown_codes.first(),
            self.tracker.running(),
            &self.unread,
        ) {
            self.unread = Some((code.clone(), step.line));
        }
        if split_at(step).is_some_and(|at| !only_stops(&step.tokens[at..])) {
            self.split = Some(step.line);
        }
        for event in step.flow.iter().filter(|event| event.kind == "reentry") {
            let (axes, ways) = self.seen.entry(event.line).or_default();
            axes.extend(event.axes.iter().cloned());
            ways.add(&event.ways);
        }
    }

    fn forget_modes(&mut self) {
        self.out_motion = None;
        self.out_motion_known = false;
        self.out_feed = None;
        self.out_feed_known = false;
    }

    /// What the block of `step` makes unsure for the blocks below it: the positions after a
    /// tool change, and everything after a call. A program it calls can
    /// leave the tool anywhere, and leave another motion code and feed in force: the next
    /// written moves carry theirs.
    fn leave(&mut self, step: &Step<'a>) {
        if geom::forget_after_call(step, &mut self.tracker) {
            self.over_hole = None;
            self.forget_modes();
        }
        if self.tracker.interp.block_flags().tool_change {
            // The change moves the axes to where the machine puts them. Without this the first
            // hole of the next tool lost its X and Y when they were those of the last hole.
            self.tracker.forget_at_tool_change(step);
        }
    }

    /// A refusal of the line `li` as written.
    fn refuse_at(&mut self, li: usize, reason: &str, detail: &str) {
        let line = &mut self.lines[li];
        line.refusals.push(CycleRefusal {
            line: line.number,
            reason: reason.to_string(),
            written: quote(&line.text),
            detail: detail.to_string(),
        });
    }

    /// The form's peck values in the units of the block.
    fn pecks_for(&self, step: &Step<'a>) -> PeckValues {
        let pecks = &self.pecks;
        let units = match &self.pecks_units {
            Some(units) if pecks.retract.is_some() || pecks.clearance.is_some() => units,
            _ => return pecks.clone(),
        };
        let mut block = step.units.clone();
        if !matches!(block.as_deref(), Some("mm") | Some("inch")) {
            block = Some(self.tracker.interp.units().value.clone());
        }
        let block = match block {
            Some(block) if (block == "mm" || block == "inch") && block != *units => block,
            _ => return pecks.clone(),
        };
        PeckValues {
            retract: convert(pecks.retract.as_ref(), Some(units), &block),
            clearance: convert(pecks.clearance.as_ref(), Some(units), &block),
        }
    }

    /// A block with a skip mark `/` that writes only the position of one more hole can be written
    /// out: with the switch on or off, and with the switch turned at any line between them, the
    /// tool ends at the return level under the same modes.
    ///
    /// The lines get the mark, the last one, the move up to the return level, does not: turned on
    /// in the hole, the switch would take the way out away, and the next hole would be reached
    /// sideways through the part. With the hole skipped that line moves nothing, because the tool
    /// stands there already. So all of this has to hold:
    /// * a hole of the same cycle was written out before, and the tool stands over it, at the
    ///   return level, with the rapid code and the cycle's feed in force;
    /// * the block writes X or Y as positions and nothing else;
    /// * levels are written as positions: under `G91` the last line would move up once more;
    /// * the hole is one feed move down, a dwell at most, and a rapid up. A peck cycle goes down
    ///   at rapid between its pecks: with the switch turned on and off again in the hole, that
    ///   rapid went into a hole that is not drilled. `G85` and `G89` come up at the feed, and
    ///   `G86` has to start the spindle again.
    fn hole_can_be_skipped(&self, step: &Step<'a>, read: &CycleRead, holes: &[Hole]) -> bool {
        let id = self.tracker.profile.get("id");
        if !id.as_str().is_some_and(|id| SKIP_PROFILES.contains(&id)) || skip_mark(step).is_none() {
            return false;
        }
        let started = self
            .tracker
            .interp
            .active_cycle_at()
            .map(|cycle| cycle.line);
        if started.is_none() || self.over_hole != started || self.cycle_kept.is_some() {
            return false;
        }
        let axis = |name: &str| ["X", "Y"].contains(&name);
        let words = step.tokens.iter().all(|token| match token.kind {
            Kind::Whitespace | Kind::BlockNumber | Kind::Skip | Kind::Comment => true,
            Kind::Word => axis(&token.address.as_deref().unwrap_or("").to_uppercase()),
            _ => false,
        });
        let positions = !step.reads.is_empty()
            && step.reads.iter().all(|read| {
                axis(&read.axis) && read.value.is_some() && read.incremental != Some(true)
            });
        if !words
            || !positions
            || step.unsure.contains("Z")
            || read.distance.as_deref() != Some("absolute")
        {
            return false;
        }
        let rapid =
            cycles::straight_code(&self.tracker, "rapid").map(|entry| py_str(entry.get("code")));
        let feed = read.feed.as_deref().and_then(lex::decimal_of_text);
        if rapid.is_none() || self.out_motion != rapid || feed.is_none() || self.out_feed != feed {
            return false;
        }
        let [hole] = holes else {
            return false;
        };
        let back = hole.levels.get("return");
        if back != Some(&hole.start) || back != hole.end.get("Z") {
            return false;
        }
        let mut moves = hole.moves.iter().peekable();
        // To the hole, and down to the level the feed starts at.
        moves.next_if(|m| m.kind == "rapid" && !m.to.contains_key("Z"));
        moves.next_if(|m| m.kind == "rapid" && m.to.len() == 1 && m.to.contains_key("Z"));
        let down = moves.next().is_some_and(|m| {
            m.kind == "feed" && m.to.len() == 1 && m.to.get("Z") == hole.levels.get("depth")
        });
        while moves.next_if(|m| m.kind == "dwell").is_some() {}
        let up = moves
            .next()
            .is_some_and(|m| m.kind == "rapid" && m.to.len() == 1 && m.to.get("Z") == back);
        down && up && moves.next().is_none()
    }

    /// A line that, skipped, changes a cycle the run writes out.
    fn skipped_cycle_data(&self, step: &Step<'a>) -> bool {
        let still = self.tracker.interp.active_cycle().is_some();
        if self.before_cycle.is_some() && !still {
            // A motion code ends the cycle, and the next position drills when it is skipped.
            return true;
        }
        let in_force = self.before_cycle.is_some() || still;
        for (entry, _, _) in &step.entries {
            let sets = self.tracker.entries.of(entry).sets;
            let cycle = sets.get("cycle");
            if matches!(
                cycle.as_str(),
                Some("define") | Some("start") | Some("call") | Some("call-modal")
            ) {
                return true;
            }
            if cycle.as_str() == Some("call-modal-next")
                && (step.tokens.iter().any(|t| t.kind == Kind::Call) || in_force)
            {
                return true;
            }
            if (cycle.as_str() == Some("cancel") || sets.get("cycleReturn").truthy()) && in_force {
                return true;
            }
        }
        false
    }

    // -- what the input says at each line ---------------------------------------------

    fn in_motion(&self) -> Option<String> {
        let interp = &self.tracker.interp;
        let code = interp.group_code("motion")?;
        let entry = interp.entry(code)?;
        Some(py_str(entry.get("code")))
    }

    fn in_feed(&self) -> Option<String> {
        let feed = self.tracker.interp.feed()?;
        if feed.value_text.is_empty() || feed.variable {
            None
        } else {
            Some(feed.value_text.clone())
        }
    }

    /// The styles and the modes in force after a line written as it stands.
    fn follow(&mut self, step: &Step<'a>) {
        let mut wrote_motion = false;
        for token in &step.tokens {
            if token.kind != Kind::Word || token.address.as_deref().is_none_or(str::is_empty) {
                continue;
            }
            let code = format!(
                "{}{}",
                token.address.as_deref().unwrap_or(""),
                token.value_text.as_deref().unwrap_or("")
            );
            let entry = match self.tracker.interp.entry(&code) {
                Some(entry) => entry,
                None => continue,
            };
            if entry.get("group").as_str() == Some("motion") && self.tracker.entries.of(entry).modal
            {
                self.style_motion = Some(lex::py_strip(&token.text).to_string());
                wrote_motion = true;
            } else if entry.get("group").as_str() == Some("spindle") {
                self.style_spindle = Some(lex::py_strip(&token.text).to_string());
            }
        }
        if wrote_motion || (self.out_motion.is_none() && self.out_motion_known) {
            self.out_motion = self.in_motion();
            self.out_motion_known = true;
        }
        let fed_here = self
            .tracker
            .interp
            .feed()
            .is_some_and(|feed| feed.line == step.line);
        if fed_here {
            let value = self.in_feed();
            self.out_feed = value.as_deref().and_then(lex::decimal_of_text);
            self.out_feed_known = value.is_some();
        } else if self.out_feed.is_none() && self.out_feed_known {
            let value = self.in_feed();
            self.out_feed = value.as_deref().and_then(lex::decimal_of_text);
        }
    }

    /// The block moves at rapid: the rapid code in force, or the dialect's rapid word.
    fn is_rapid(&self, step: &Step<'a>) -> bool {
        if let Some(rapid_word) = &self.rapid_word {
            for token in &step.tokens {
                if token.kind == Kind::Keyword
                    && fold_blanks(&token.text).replace(' ', "").to_uppercase()
                        == rapid_word.to_uppercase()
                {
                    return true;
                }
            }
        }
        let interp = &self.tracker.interp;
        let entry = self.in_motion().and_then(|code| interp.entry(&code));
        entry.is_some_and(|entry| {
            self.tracker.entries.of(entry).sets.text("motion") == Some("rapid")
        })
    }

    fn writes_motion(&self, step: &Step<'a>) -> bool {
        step.entries.iter().any(|(entry, _, _)| {
            entry.get("group").as_str() == Some("motion")
                && self.tracker.entries.of(entry).sets.get("motion").truthy()
        })
    }

    /// A code of the block outside the motion group moves it (`sets.motion` on a one-shot code:
    /// FANUC `G28`, `G53`, Sinumerik `G74`, `G75`).
    fn own_motion(&self, step: &Step<'a>) -> bool {
        step.entries.iter().any(|(entry, _, _)| {
            entry.get("group").as_str() != Some("motion")
                && matches!(
                    self.tracker.entries.of(entry).sets.text("motion"),
                    Some("rapid") | Some("feed")
                )
        })
    }

    fn writes_feed(&self, step: &Step<'a>) -> bool {
        match step.word(&self.feed_address) {
            Some(token) => {
                !token.value_text.as_deref().unwrap_or("").is_empty()
                    && !self.tracker.interp.block_f_not_feed()
            }
            None => false,
        }
    }

    // -- a line that stays --------------------------------------------------------------

    /// A line written as it stands, with what a cycle above it left to write back.
    fn keep(&mut self, li: usize, step: &Step<'a>) {
        let entries = std::rc::Rc::clone(&self.tracker.entries);
        let modal_next =
            |entry: &Json| entries.of(entry).sets.text("cycle") == Some("call-modal-next");
        if step.entries.iter().any(|(entry, _, _)| modal_next(entry)) {
            let mut gone: Vec<usize> = Vec::new();
            for (at, token) in step.tokens.iter().enumerate() {
                if token.kind == Kind::Call {
                    gone.push(at);
                } else if token.kind == Kind::Keyword {
                    let name = match token.address.as_deref() {
                        Some(address) if !address.is_empty() => address,
                        _ => token.text.as_str(),
                    };
                    let entry = self.tracker.interp.entry(name);
                    if entry.is_some_and(modal_next) {
                        gone.push(at);
                    }
                }
            }
            if gone.iter().any(|at| step.tokens[*at].kind == Kind::Call) {
                let above = self.mcall_lines.keys().next_back().copied();
                if let (Some(code), Some(above)) = (&self.before_cycle, above) {
                    if !self.mcall_used.contains(&above) {
                        // No hole was written out under the `MCALL` above, so it stays in the
                        // program, and the control has it on when this one leaves.
                        self.cycle_on = Some(CycleOn {
                            code: code.clone(),
                            line: above,
                            called: true,
                        });
                    }
                }
                self.mcall_lines.insert(self.lines[li].number, gone);
            }
        }
        if step
            .entries
            .iter()
            .any(|(entry, _, _)| entries.of(entry).sets.text("cycle") == Some("define"))
        {
            self.definitions.push(self.lines[li].number);
        }
        let inserts = self.restore(li, step, &BTreeSet::new());
        if !inserts.is_empty() {
            let text = insert(&self.lines[li].text, &inserts);
            self.lines[li].out = Some(vec![text]);
        }
        self.follow(step);
    }

    /// What a cycle left in force that this block has to get back: the motion code in force
    /// before the cycle on the next block that moves without one, the feed on the next feed
    /// move without an `F`. Returns `(offset, text)` insertions.
    fn restore(
        &mut self,
        li: usize,
        step: &Step<'a>,
        removed: &BTreeSet<usize>,
    ) -> Vec<(usize, String)> {
        let mut out: Vec<(usize, String)> = Vec::new();
        if self.pending_motion.is_none() && self.pending_feed.is_none() {
            return out;
        }
        if split_at(step).is_some() {
            self.refuse_split(li, step);
            self.pending_motion = None;
            self.pending_feed = None;
            return out;
        }
        if step.parts {
            self.restore_apart(li, step);
        }
        if !matches!(step.kind, "move" | "frame" | "machine" | "unknown-code") {
            return out;
        }
        let pending: Vec<usize> = [self.pending_motion, self.pending_feed]
            .into_iter()
            .flatten()
            .collect();
        if step.kind == "unknown-code" {
            let code = step
                .unknown_codes
                .first()
                .cloned()
                .unwrap_or_else(|| "a code".to_string());
            let mut seen: Vec<usize> = Vec::new();
            for cycle in pending {
                if seen.contains(&cycle) {
                    continue;
                }
                seen.push(cycle);
                let detail = format!(
                    "{} on line {}, where the mode in force before the cycle is written back",
                    code, self.lines[li].number
                );
                self.refuse_at(cycle, "param-unknown", &detail);
            }
            self.pending_motion = None;
            self.pending_feed = None;
            return out;
        }
        if self.own_motion(step) && !self.writes_motion(step) {
            // A block with a motion of its own is no place for the motion code or the feed in
            // force before the cycle: they go on to the next block that moves.
            return out;
        }
        if skips(step) {
            let before_feed = self.before_feed.as_deref().and_then(lex::decimal_of_text);
            let motion = self.pending_motion.is_some() && self.out_motion != self.before_motion;
            let feed = self.pending_feed.is_some()
                && !self.is_rapid(step)
                && opt_ne(&before_feed, &self.out_feed);
            if motion || feed {
                let first = pending
                    .iter()
                    .copied()
                    .min_by_key(|at| self.lines[*at].number)
                    .unwrap_or(li);
                let detail = format!(
                    "the {} in force before the cycle on line {} is written back here",
                    if motion { "motion code" } else { "feed" },
                    self.lines[first].number
                );
                self.refuse_at(li, "block-skip", &detail);
                self.pending_motion = None;
                self.pending_feed = None;
                return out;
            }
        }
        let sep = separator(step);
        if let Some(cycle) = self.pending_motion {
            let wanted = self.in_motion();
            let met = self
                .meeting
                .0
                .filter(|line| *line > self.lines[cycle].number);
            if self.writes_motion(step) {
            } else if let Some(line) = met {
                self.refuse_restore(cycle, "motion code", "jump target", line);
            } else if self.varies.0 {
                self.refuse_varies(cycle, "motion code");
            } else {
                match wanted {
                    None => self.refuse_at(
                        cycle,
                        "value-missing",
                        "the motion code in force before the cycle",
                    ),
                    Some(wanted) => {
                        if Some(&wanted) != self.out_motion.as_ref() {
                            out.push((
                                head_offset(step),
                                format!("{}{}", styled(self.style_motion.as_deref(), &wanted), sep),
                            ));
                            self.out_motion = Some(wanted);
                        }
                    }
                }
            }
            self.pending_motion = None;
        }
        if let Some(cycle) = self.pending_feed {
            if !self.is_rapid(step) {
                let wanted = self.in_feed();
                let met = self
                    .meeting
                    .1
                    .filter(|line| *line > self.lines[cycle].number);
                if self.writes_feed(step) {
                } else if let Some(line) = met {
                    self.refuse_restore(cycle, "feed", "jump target", line);
                } else if self.varies.1 {
                    self.refuse_varies(cycle, "feed");
                } else {
                    let value = wanted.as_deref().and_then(lex::decimal_of_text);
                    match value {
                        None => {
                            // The refusal is the cycle's, written on this line's list.
                            let number = self.lines[cycle].number;
                            let written = quote(&self.lines[cycle].text);
                            self.lines[li].refusals.push(CycleRefusal {
                                line: number,
                                reason: "value-missing".to_string(),
                                written,
                                detail: "the feed in force before the cycle".to_string(),
                            });
                        }
                        Some(value) => {
                            if self.out_feed.as_ref() != Some(&value) {
                                let offset = feed_offset(step, removed);
                                let wanted = wanted.unwrap_or_default();
                                let text = if offset > 0 {
                                    format!("{}{}{}", sep, self.feed_address, wanted)
                                } else {
                                    format!("{}{}{}", self.feed_address, wanted, sep)
                                };
                                out.push((offset, text));
                                self.out_feed = Some(value);
                            }
                        }
                    }
                }
                self.pending_feed = None;
            }
        }
        out
    }

    /// The motion code or the feed in force before a cycle is still to be written back where
    /// the block of `step` can send the program elsewhere: there nothing writes it.
    fn restore_apart(&mut self, li: usize, step: &Step<'a>) {
        let line = self.lines[li].number;
        if !self.writes_motion(step) && self.in_motion() != self.out_motion {
            if let Some(cycle) = self.pending_motion.take() {
                self.refuse_restore(cycle, "motion code", "jump", line);
            }
        }
        let wanted = self.in_feed().as_deref().and_then(lex::decimal_of_text);
        if !self.writes_feed(step) && opt_ne(&wanted, &self.out_feed) {
            if let Some(cycle) = self.pending_feed.take() {
                self.refuse_restore(cycle, "feed", "jump", line);
            }
        }
    }

    fn refuse_restore(&mut self, cycle: usize, what: &str, place: &str, line: i64) {
        let detail = format!(
            "the {} in force before the cycle, not written again before the {} on line {}",
            what, place, line
        );
        self.refuse_at(cycle, "param-unknown", &detail);
    }

    /// A `/` in the middle of a block. Fanuc: the control leaves out what stands behind it, up to
    /// the end of the block (Operator's Manual 0i-F Plus B-64694EN, p. 773). So the words before
    /// it always run, and gEdit reads the block as one that can be skipped whole or not at all.
    /// The other controls do not describe it.
    fn refuse_split(&mut self, li: usize, step: &Step<'a>) {
        if split_at(step).is_some() {
            self.refuse_at(li, "block-skip", "the / is not at the start of the block");
        } else if let Some(line) = self.split {
            let detail = format!(
                "the / on line {} is not at the start of the block, so what is in force here is not the same with the switch on and off",
                line
            );
            self.refuse_at(li, "start-unknown", &detail);
        }
        // Said once: nothing is changed with one refusal.
        self.split = None;
    }

    fn refuse_varies(&mut self, cycle: usize, what: &str) {
        let detail = format!(
            "the {} in force before the cycle is not the same on every way to this block",
            what
        );
        self.refuse_at(cycle, "start-unknown", &detail);
    }

    // -- a block that runs a cycle ---------------------------------------------------------

    /// A cycle block with a repeat count of 0 and no position (Fanuc `G81 Z... R... F... K0`):
    /// the control stores the cycle's values and drills nothing. The block stays as written.
    fn keep_data(&mut self, li: usize, step: &Step<'a>, read: &CycleRead) {
        let repeat = read
            .words
            .get("repeat")
            .map(|token| lex::py_strip(&token.text).to_string())
            .unwrap_or_default();
        let starts = step.entries.iter().any(|(entry, _, _)| {
            self.tracker.entries.of(entry).sets.text("cycle") == Some("start")
        });
        if !starts && self.cycle_on.is_none() {
            // `Z-20. K0` behind a hole written out: its `G0` ended the cycle, and the line would
            // be a rapid move down to Z-20.
            let detail = format!(
                "{} without a cycle code, below a hole that is written out: the line would move the tool",
                repeat
            );
            self.refuse_at(li, "call-form", &detail);
            self.follow(step);
            return;
        }
        self.cycle_on = self.cycle_in_force();
        self.kept_data.push((li, repeat));
        self.cycle_kept = Some(li);
        let interp = &self.tracker.interp;
        let start = interp.active_cycle_at().map(|cycle| cycle.line);
        self.kept_from = (
            start.map_or(read.first_line, |line| line.min(read.first_line)),
            interp.feed().map(|feed| feed.line),
        );
        self.follow(step);
    }

    /// A cycle whose values or start are above the selection (`selection-inside`).
    fn selection_start(&mut self, li: usize, read: &CycleRead) {
        if !self.is_selection || self.base_line <= 1 {
            return;
        }
        let interp = &self.tracker.interp;
        let mut starts = vec![read.first_line];
        for found in [interp.active_cycle_at(), interp.defined_cycle()]
            .into_iter()
            .flatten()
        {
            if found.code == read.code {
                starts.push(found.line);
            }
        }
        let least = starts.into_iter().min().unwrap_or(read.first_line);
        if least < self.base_line {
            self.refuse_at(
                li,
                "selection-inside",
                &format!("{} (line {})", read.code, least),
            );
        }
    }

    /// The lines written in place of a block that runs a cycle.
    fn expand(&mut self, li: usize, step: &Step<'a>, read: &CycleRead, holes: &[Hole]) {
        let sep = separator(step);
        let rapid = cycles::straight_code(&self.tracker, "rapid");
        let feed = cycles::straight_code(&self.tracker, "feed");
        let feed = match feed {
            Some(feed) => feed,
            None => {
                self.refuse_at(li, "no-code", "a straight feed move");
                return;
            }
        };
        if rapid.is_none() && (self.rapid_word.is_none() || self.tracker.entries.of(feed).modal) {
            self.refuse_at(li, "no-code", "a rapid move");
            return;
        }
        let modal = self.tracker.entries.of(feed).modal;
        if read.call.as_deref() == Some("MCALL") {
            if let Some(active) = self.tracker.interp.active_cycle_at() {
                self.mcall_used.insert(active.line);
            }
        }
        let mut written: Vec<String> = Vec::new();
        let bn = step.tokens.iter().find(|t| t.kind == Kind::BlockNumber);
        let comments: Vec<&Token> = step
            .tokens
            .iter()
            .filter(|t| t.kind == Kind::Comment)
            .collect();
        let own_text: Vec<String> = read
            .own
            .iter()
            .map(|at| &step.tokens[*at])
            .filter(|t| !matches!(t.kind, Kind::Comment | Kind::Skip))
            .map(|t| lex::py_strip(&t.text).to_string())
            .collect();
        // Under `MCALL` the control runs its cycle after every block that moves, the blocks of a
        // called program included, until `MCALL` stands alone (Siemens, NC-Programmierung 840D
        // sl, software 4.92, DE 2019, p. 539 f.). Each move written for another cycle would run
        // it. Where the `MCALL` line itself is written out too, what the control does inside the
        // other cycle is not described.
        let still = match &self.cycle_on {
            Some(on) if read.keep_block || on.called => Some(on),
            _ if !read.keep_block => self.before_mcall.as_ref(),
            _ => None,
        };
        if let Some(on) = still {
            // The position stays as written, or each written move is a position: the control
            // would run its own cycle there too.
            let detail = format!("{} from line {} is still on here", on.code, on.line);
            self.refuse_at(li, "call-form", &detail);
            self.follow(step);
            return;
        }
        if read.keep_block {
            let inserts = self.restore(li, step, &read.removed);
            let mut edits = removal_edits(&step.tokens, &read.removed);
            edits.extend(
                inserts
                    .into_iter()
                    .map(|(offset, new)| (offset, offset, new)),
            );
            let text = &self.lines[li].text;
            written.push(if edits.is_empty() {
                text.clone()
            } else {
                py_rstrip(&splice(text, &edits)).to_string()
            });
            self.follow(step);
        }
        let mut state = OutState {
            motion: self.out_motion.clone(),
            feed: self.out_feed.clone(),
        };
        if self.cycle_on.is_some() {
            // A cycle from above the selection, or a block left as written (`K0`), is in force on
            // the control. The first move written here carries its motion code, which ends such a
            // cycle there as `G80` does, and its feed, so it never runs the cycle or a cleared
            // value. One that `MCALL` or `M89` calls is refused above: no motion code ends it.
            state = OutState {
                motion: None,
                feed: None,
            };
        }
        let mut lines_of_holes: Vec<Vec<String>> = Vec::new();
        let mut cur: BTreeMap<String, Option<Decimal>> = BTreeMap::new();
        for axis in ["X", "Y"] {
            // Where another way to the block comes from elsewhere, an absolute word is written
            // even when it says where the line above left the tool.
            let elsewhere = !read.incremental && step.unsure.contains(axis);
            let before = crate::path::position(&step.before, axis)
                .filter(|_| !elsewhere)
                .cloned();
            cur.insert(
                axis.to_string(),
                convert(
                    before.as_ref(),
                    self.tracker.report_units.as_deref(),
                    &read.units,
                ),
            );
        }
        for hole in holes {
            cur.insert("Z".to_string(), Some(hole.start.clone()));
            if read.keep_block || (read.approach.is_none() && read.form != "word") {
                cur.insert("X".to_string(), hole.position.get("X").cloned());
                cur.insert("Y".to_string(), hole.position.get("Y").cloned());
            }
            for hole_move in &hole.moves {
                let texts = self.move_lines(
                    li, hole_move, read, step, &mut cur, &mut state, rapid, feed, modal,
                );
                match texts {
                    None => return,
                    Some(texts) => lines_of_holes.extend(texts),
                }
            }
            for (axis, value) in hole.end.iter() {
                cur.insert(axis.to_string(), Some(value.clone()));
            }
        }
        if !self.lines[li].refusals.is_empty() {
            return;
        }
        self.out_motion_known = self.out_motion_known || state.motion.is_some();
        self.out_motion = state.motion;
        self.out_feed = state.feed;
        // See `hole_can_be_skipped`: every line but the last has the mark of the block.
        let mark = skip_mark(step).unwrap_or_default();
        let marked = |at: usize, text: String, count: usize| {
            if at + 1 < count {
                format!("{}{}", mark, text)
            } else {
                text
            }
        };
        // The first written block: the block number, the block's own words and the first move.
        if !read.keep_block {
            let head: Vec<String> = bn
                .map(|t| vec![lex::py_strip(&t.text).to_string()])
                .unwrap_or_default();
            if !lines_of_holes.is_empty() {
                let first = std::mem::take(&mut lines_of_holes[0]);
                let words = if modal || first.is_empty() {
                    [head, own_text, first].concat()
                } else {
                    [head, first, own_text].concat()
                };
                lines_of_holes[0] = words;
            } else if !own_text.is_empty() || !comments.is_empty() {
                lines_of_holes = vec![[head, own_text].concat()];
            }
            if !lines_of_holes.is_empty() && !comments.is_empty() {
                lines_of_holes[0]
                    .extend(comments.iter().map(|c| lex::py_strip(&c.text).to_string()));
            }
            let count = lines_of_holes.len();
            for (at, words) in lines_of_holes.iter().enumerate() {
                written.push(marked(at, join_words(words, &sep), count));
            }
        } else {
            let count = lines_of_holes.len();
            for (at, words) in lines_of_holes.iter().enumerate() {
                written.push(marked(at, join_words(words, &sep), count));
            }
        }
        let line = &mut self.lines[li];
        line.out = Some(written);
        line.expanded = true;
        if !lines_of_holes.is_empty() {
            self.cycle_kept = None;
            self.cycle_on = None;
        }
        if !holes.is_empty() {
            let active = self.tracker.interp.active_cycle_at();
            self.over_hole = active.map(|cycle| cycle.line);
        }
        self.cycles += 1;
        self.holes += holes.len() as i64;
        self.blocks += lines_of_holes.len() as i64;
        let leaves = read.schema.get("leaves");
        if leaves.get("motion").as_str() == Some("before") && modal {
            self.pending_motion = Some(li);
        }
        if leaves.get("feed").as_str() == Some("before") {
            self.pending_feed = Some(li);
        }
    }

    // -- one move --------------------------------------------------------------------

    /// The words of the lines one move is written as, or `None` after a refusal.
    fn move_lines(
        &mut self,
        li: usize,
        hole_move: &HoleMove,
        read: &CycleRead,
        step: &Step<'a>,
        cur: &mut BTreeMap<String, Option<Decimal>>,
        state: &mut OutState,
        rapid: Option<&'a Json>,
        feed: &'a Json,
        modal: bool,
    ) -> Option<Vec<Vec<String>>> {
        match hole_move.kind {
            "rapid" | "feed" => {
                let mut words: Vec<String> = Vec::new();
                let is_rapid = hole_move.kind == "rapid";
                let entry = match rapid {
                    Some(rapid) if is_rapid => rapid,
                    _ => feed,
                };
                let code = py_str(entry.get("code"));
                if !modal || state.motion.as_deref() != Some(code.as_str()) {
                    words.push(styled(self.style_motion.as_deref(), &code));
                    if modal {
                        state.motion = Some(code);
                    }
                }
                let plane: Vec<&str> = ["X", "Y"]
                    .into_iter()
                    .filter(|axis| hole_move.to.contains_key(axis))
                    .collect();
                match self.plane_copy(hole_move, read, &plane, step) {
                    Some(copied) => words.extend(copied),
                    None => {
                        let absolute = read.distance.as_deref() != Some("incremental");
                        if let Some(axis) = plane
                            .iter()
                            .find(|axis| absolute && place_varies(step, axis))
                        {
                            // The lift-off of `CYCLE86` (RPA, RPO) is a distance from the hole:
                            // written as a position it would move the tool to the hole of the
                            // other way, or back to it, at the bottom.
                            let detail = format!(
                                "{} is not the same on every way to this block, and the lift-off is written from it",
                                axis
                            );
                            self.refuse_at(li, "start-unknown", &detail);
                            return None;
                        }
                        for axis in &plane {
                            let target = hole_move.to.get(axis)?;
                            let here = cur.get(*axis).and_then(|v| v.as_ref());
                            let text = self.number(li, axis, target, here, read)?;
                            words.push(text);
                        }
                    }
                }
                if let Some(target) = hole_move.to.get("Z") {
                    let here = cur.get("Z").and_then(|v| v.as_ref());
                    let text = self.number(li, "Z", target, here, read)?;
                    words.push(text);
                }
                if is_rapid && rapid.is_none() {
                    if let Some(rapid_word) = &self.rapid_word {
                        words.push(rapid_word.clone());
                    }
                }
                if !is_rapid {
                    if let Some(wanted) = &hole_move.feed {
                        let tail = if wanted.to_uppercase().starts_with(&self.feed_address) {
                            wanted
                                .chars()
                                .skip(self.feed_address.chars().count())
                                .collect::<String>()
                        } else {
                            wanted.clone()
                        };
                        if let Some(value) = lex::decimal_of_text(&tail) {
                            if state.feed.as_ref() != Some(&value) {
                                words.push(wanted.clone());
                                state.feed = Some(value);
                            }
                        }
                    } else if self.varies.1 && read.feed.is_some() {
                        let detail = "the feed is not the same on every way to this block";
                        self.refuse_at(li, "start-unknown", detail);
                        return None;
                    } else if let Some(read_feed) = &read.feed {
                        if let Some(value) = lex::decimal_of_text(read_feed) {
                            if state.feed.as_ref() != Some(&value) {
                                words.push(format!("{}{}", self.feed_address, read_feed));
                                state.feed = Some(value);
                            }
                        }
                    } else if state.feed.is_some() && opt_ne(&state.feed, &out_feed_before(read)) {
                        self.refuse_at(li, "value-missing", "the feed in force");
                        return None;
                    }
                }
                for (axis, value) in hole_move.to.iter() {
                    cur.insert(axis.to_string(), Some(value.clone()));
                }
                Some(vec![words])
            }
            "dwell" => self.dwell_lines(li, hole_move, read),
            "spindle-stop" => {
                let group = match read.spindle.as_deref() {
                    Some(spindle) if !spindle.is_empty() => py_str(
                        self.tracker
                            .interp
                            .entry(spindle)
                            .map_or(&NULL, |e| e.get("group")),
                    ),
                    _ => "spindle".to_string(),
                };
                let found = self.stops.get(&group).cloned().unwrap_or_default();
                if found.len() != 1 {
                    self.refuse_at(li, "no-code", "a spindle stop");
                    return None;
                }
                Some(vec![vec![styled(
                    self.style_spindle.as_deref(),
                    &py_str(found[0].get("code")),
                )]])
            }
            "spindle-restore" => match &read.spindle {
                None => {
                    self.refuse_at(li, "value-missing", "the spindle direction in force");
                    None
                }
                Some(spindle) => Some(vec![vec![styled(self.style_spindle.as_deref(), spindle)]]),
            },
            "orient" => {
                let angle = read.words.get("orient-angle");
                let (found, angle) = match (self.orients.len(), angle) {
                    (1, Some(angle)) => (self.orients[0], angle),
                    _ => {
                        self.refuse_at(li, "no-code", "an oriented spindle stop");
                        return None;
                    }
                };
                let code = py_str(found.get("code"));
                let value = lex::py_strip(angle.value_text.as_deref().unwrap_or("")).to_string();
                let text = if code.chars().count() > 1 && code.chars().all(char::is_alphabetic) {
                    format!("{}={}", code, value)
                } else {
                    format!("{}{}", code, value)
                };
                Some(vec![vec![text]])
            }
            other => {
                self.refuse_at(li, "no-code", other);
                None
            }
        }
    }

    /// The move to the hole copies the block's own position words (Fanuc) or the call's point
    /// (Klartext `CYCL CALL POS`), as written; `None` for any other move in the plane.
    fn plane_copy(
        &self,
        hole_move: &HoleMove,
        read: &CycleRead,
        plane: &[&str],
        step: &Step<'a>,
    ) -> Option<Vec<String>> {
        if plane.is_empty() || hole_move.to.contains_key("Z") || hole_move.step != -1 {
            return None;
        }
        let wanted = |token: &Token| {
            let address = token.address.as_deref().unwrap_or("").to_uppercase();
            plane.contains(&address.as_str())
        };
        let found: Vec<&Token> = if read.approach.is_some() {
            step.tokens
                .iter()
                .enumerate()
                .filter(|(at, t)| read.removed.contains(at) && t.kind == Kind::Word && wanted(t))
                .map(|(_, t)| t)
                .collect()
        } else {
            read.plane_words
                .iter()
                .map(|at| &step.tokens[*at])
                .filter(|t| wanted(t))
                .collect()
        };
        if found.len() == plane.len() {
            Some(
                found
                    .iter()
                    .map(|t| lex::py_strip(&t.text).to_string())
                    .collect(),
            )
        } else {
            None
        }
    }

    /// `axis` and `target` (absolute, block units) as a word in the distance mode in force, in
    /// the form of the word it comes from.
    fn number(
        &mut self,
        li: usize,
        axis: &str,
        target: &Decimal,
        here: Option<&Decimal>,
        read: &CycleRead,
    ) -> Option<String> {
        let incremental = read.distance.as_deref() == Some("incremental");
        let value = if incremental {
            match here {
                None => {
                    self.refuse_at(li, "start-unknown", axis);
                    return None;
                }
                Some(here) => target.sub(here, Context::DEFAULT),
            }
        } else {
            target.clone()
        };
        let form = match self.form_of(axis, &value, incremental, read) {
            Some(form) => form,
            None => {
                self.refuse_at(li, "no-code", &format!("a word for {}", axis));
                return None;
            }
        };
        let key = (form.text.clone(), value_key(&value), read.units.clone());
        let written = match self.words.get(&key) {
            Some(found) => found.clone(),
            None => {
                let role = geom::WordRole::of(form, None, "point", Some(axis), Some("length"));
                let wrote = match geom::write_word(
                    &role,
                    &value,
                    &mut self.tracker,
                    &read.units,
                    true,
                    self.context,
                ) {
                    Ok(wrote) => wrote,
                    Err(error) => {
                        self.error.get_or_insert(error);
                        return None;
                    }
                };
                if self.words.len() > 20000 {
                    self.words = HashMap::new();
                }
                self.words.insert(key, wrote.clone());
                wrote
            }
        };
        match written {
            Wrote::Refused(refusal) => {
                let reason = if cycles::reason_text(&refusal.reason).is_some() {
                    refusal.reason.as_str()
                } else {
                    "machine-dependent"
                };
                self.refuse_at(li, reason, &format!("{}{}", axis, trim(&value)));
                None
            }
            Wrote::Written(written) => Some(written.text),
        }
    }

    /// The word whose form a written value takes: the word it is copied from when it is that
    /// word's value, else the cycle's main word with the decimals of its longest length word
    /// (at least the minimum decimals when the words carry a point).
    fn form_of(
        &mut self,
        axis: &str,
        value: &Decimal,
        incremental: bool,
        read: &CycleRead,
    ) -> Option<Token> {
        let units = read.units.as_str();
        let mut candidates: Vec<Option<&Token>> = Vec::new();
        if axis == "Z" {
            if incremental {
                candidates = ["r-plane", "depth"]
                    .iter()
                    .map(|role| read.words.get(role))
                    .collect();
            } else {
                candidates = cycles::LEVEL_WORD_ROLES
                    .iter()
                    .map(|role| read.words.get(role))
                    .collect();
                candidates.push(read.level_token.as_ref());
            }
        } else {
            let role = if axis == "X" {
                "lift-off-first"
            } else {
                "lift-off-second"
            };
            if incremental {
                candidates = vec![read.words.get(role)];
            }
        }
        for token in candidates.into_iter().flatten() {
            let literal = match &token.value {
                Some(literal) => literal,
                None => continue,
            };
            let (text, _) = self.tracker.readings.get(literal, Some("length"), units);
            if let Some(text) = text {
                if Decimal::parse(&text).is_some_and(|read_value| read_value == *value) {
                    return Some(form(token, axis, None));
                }
            }
        }
        let lengths: Vec<&Token> = read
            .words
            .iter()
            .filter(|(role, token)| cycles::LENGTH_ROLES.contains(role) && token.value.is_some())
            .map(|(_, token)| token)
            .collect();
        if lengths.is_empty() {
            return None;
        }
        let order: Vec<&str> = if axis == "Z" {
            vec![
                "depth",
                "r-plane",
                "surface",
                "return",
                "first-peck",
                "depth-relative",
                "clearance",
            ]
        } else {
            vec![
                if axis == "X" {
                    "lift-off-first"
                } else {
                    "lift-off-second"
                },
                "depth",
                "surface",
            ]
        };
        let mut main: Option<&Token> = None;
        for role in order {
            if let Some(token) = read.words.get(role) {
                if token.value.is_some() {
                    main = Some(token);
                    break;
                }
            }
        }
        let main = main.unwrap_or(lengths[0]);
        let literals = || lengths.iter().filter_map(|t| t.value.as_ref());
        let mut decimals = literals()
            .map(|v| v.frac_part.as_deref().unwrap_or("").chars().count())
            .max()
            .unwrap_or(0);
        if literals().any(|v| v.has_point) {
            decimals = decimals.max(geom::min_decimals(units).unwrap_or(3) as usize);
        }
        Some(form(main, axis, Some(decimals)))
    }

    /// A dwell with the database's dwell code: the cycle's word copied where the code takes the
    /// same address and number class, else the time in seconds, revolutions or lines.
    fn dwell_lines(
        &mut self,
        li: usize,
        hole_move: &HoleMove,
        read: &CycleRead,
    ) -> Option<Vec<Vec<String>>> {
        if self.dwells.len() != 1 {
            self.refuse_at(li, "no-code", "a dwell");
            return None;
        }
        let entry = self.dwells[0];
        let form = cycles::dwell_form_of(Some(entry)).unwrap_or(&NULL);
        let mut token: Option<&Token> = None;
        for role in ["dwell", "dwell-top"] {
            if let Some(candidate) = read.words.get(role) {
                if hole_move.dwell.as_deref() == Some(fold_blanks(&candidate.text).as_str()) {
                    token = Some(candidate);
                    break;
                }
            }
        }
        let token = match token {
            Some(token) => token,
            None => {
                self.refuse_at(li, "no-code", "a dwell");
                return None;
            }
        };
        let address = token.address.as_deref().unwrap_or("").to_uppercase();
        let cycle_entry = read.entry_of(&self.tracker);
        let unit_of = |entry: &Json| -> Json {
            entry_params(Some(entry))
                .into_iter()
                .find(|p| py_str(p.get("address")).to_uppercase() == address)
                .map_or(Json::Null, |p| p.get("unit").clone())
        };
        let unit = unit_of(cycle_entry);
        let code = if !form.get("lines").truthy() {
            styled(self.style_motion.as_deref(), &py_str(entry.get("code")))
        } else {
            py_str(entry.get("code"))
        };
        for key in ["increments", "seconds", "revolutions"] {
            if cycles::dwell_addresses(form, key).contains(&address) {
                let taken = unit_of(entry);
                if taken == unit {
                    return Some(vec![vec![code, lex::py_strip(&token.text).to_string()]]);
                }
            }
        }
        let value = lex::py_strip(token.value_text.as_deref().unwrap_or("")).to_string();
        let number = match lex::decimal_of_text(&value) {
            Some(number) => number,
            None => {
                self.refuse_at(li, "expression", lex::py_strip(&token.text));
                return None;
            }
        };
        let zero = Decimal::zero();
        if number > zero {
            if let Some(seconds) = cycles::dwell_addresses(form, "seconds").first() {
                return Some(vec![vec![code, format!("{}{}", seconds, value)]]);
            }
            if form.get("lines").truthy() {
                return Some(
                    form.get("lines")
                        .items()
                        .iter()
                        .map(|text| vec![py_str(text).replace("{s}", &value)])
                        .collect(),
                );
            }
        } else if number < zero {
            if let Some(turns) = cycles::dwell_addresses(form, "revolutions").first() {
                let value = value.trim_start_matches('-');
                return Some(vec![vec![code, format!("{}{}", turns, value)]]);
            }
        }
        self.refuse_at(
            li,
            "no-code",
            &format!("a dwell of {}", lex::py_strip(&token.text)),
        );
        None
    }

    // -- the selection ------------------------------------------------------------------

    /// The cycle in force is one a block left as written stores (`K0`), and the control still
    /// has it with every value: no line written out stands behind the line that started it, or
    /// behind a line with a value the control holds. A value another cycle code left counts too
    /// (`P` of `G82` under a stored `G85`), because a `G82` below may use it again. The blocks below the selection then run the same cycle as before. (Fanuc 0i-F Plus
    /// B-64694EN-2, p. 39-41: `K0` stores the data and drills no hole, and the data stays until
    /// `G80` or a code of group 01.)
    fn stored_cycle_stays(&self) -> bool {
        let (from, feed) = self.kept_from;
        let from = cycles::held_lines(&self.tracker).fold(from, i64::min);
        self.cycle_kept.is_some()
            && !self
                .lines
                .iter()
                .any(|line| line.expanded && (line.number >= from || Some(line.number) == feed))
    }

    /// A modal cycle still in force at the selection's end (its blocks below would not be
    /// written out), a mode to restore below it, a renumbering past it.
    fn selection_end(&mut self) {
        if self.lines.is_empty() {
            return;
        }
        let mut last = self.lines.len() - 1;
        for at in (0..self.lines.len()).rev() {
            if !lex::py_strip(&self.lines[at].text).is_empty() {
                last = at;
                break;
            }
        }
        let active = self
            .tracker
            .interp
            .active_cycle_at()
            .map(|cycle| (cycle.code.clone(), cycle.line));
        if let Some((code, start)) = active {
            let start_place = self.lines.iter().position(|line| line.number == start);
            if !code.is_empty()
                && !(start_place.is_some() && self.stored_cycle_stays())
                && (self.lines.iter().any(|line| line.expanded) || start_place.is_some())
            {
                let target = start_place.unwrap_or(last);
                let detail = format!("{} is still in force at the end", code);
                self.refuse_at(target, "selection-inside", &detail);
            }
        }
        let wanted_feed = self.in_feed();
        let mut needed: Vec<usize> = Vec::new();
        if let Some(pending) = self.pending_motion {
            if self.in_motion() != self.out_motion {
                needed.push(pending);
            }
        }
        if let Some(pending) = self.pending_feed {
            let wanted = wanted_feed.as_deref().and_then(lex::decimal_of_text);
            if wanted_feed.is_none() || opt_ne(&wanted, &self.out_feed) {
                needed.push(pending);
            }
        }
        for pending in needed {
            if !self.lines[pending]
                .refusals
                .iter()
                .any(|r| r.reason == "restore-outside")
            {
                self.refuse_at(pending, "restore-outside", "");
            }
        }
        if self.renumbers {
            if let Some(first) = self.lines.iter().position(|line| line.expanded) {
                let number = self.lines[first].number;
                if !self
                    .lines
                    .iter()
                    .any(|line| line.end_pgm && line.number >= number)
                {
                    self.refuse_at(first, "renumber-outside", "");
                }
            }
        }
    }

    // -- the result -------------------------------------------------------------------

    /// The program written: the expanded lines, the `MCALL CYCLE...` lines that left, and
    /// Klartext renumbered from the first written block to `END PGM`.
    fn text_out(&self) -> Result<Vec<String>, String> {
        let mut records: Vec<(String, &'static str, Option<usize>)> = Vec::new();
        for (at, line) in self.lines.iter().enumerate() {
            if let (Some(gone), true) = (
                self.mcall_lines.get(&line.number),
                self.mcall_used.contains(&line.number),
            ) {
                let ids: BTreeSet<usize> = gone.iter().copied().collect();
                let rest = line
                    .step
                    .tokens
                    .iter()
                    .enumerate()
                    .any(|(i, t)| !ids.contains(&i) && significant(t));
                if !rest {
                    continue;
                }
                records.push((
                    remove(&line.text, &line.step.tokens, &ids),
                    "orig",
                    Some(at),
                ));
                continue;
            }
            match &line.out {
                None => records.push((line.text.clone(), "orig", Some(at))),
                Some(out) => {
                    for (index, text) in out.iter().enumerate() {
                        if line.expanded {
                            records.push((
                                text.clone(),
                                if index == 0 { "first" } else { "new" },
                                Some(at),
                            ));
                        } else {
                            records.push((text.clone(), "orig", Some(at)));
                        }
                    }
                }
            }
        }
        if !self.renumbers {
            return Ok(records.into_iter().map(|(text, _, _)| text).collect());
        }
        self.renumbered(records)
    }

    fn renumbered(
        &self,
        records: Vec<(String, &'static str, Option<usize>)>,
    ) -> Result<Vec<String>, String> {
        let step = match &self.numbering_step {
            Json::Int(step) if *step > 0 => *step as u128,
            _ => 1,
        };
        let number_of = |text: &str| -> Result<Option<(u128, usize, usize)>, String> {
            match lex::block_number_of(text, self.cp) {
                None => Ok(None),
                Some(found) => found
                    .text
                    .parse::<u128>()
                    .map(|value| Some((value, found.start, found.end)))
                    .map_err(|_| format!("the block number {} is too long", found.text)),
            }
        };
        let mut out: Vec<String> = Vec::new();
        let mut counter: Option<u128> = None;
        for (text, kind, line) in records {
            let found = if lex::py_strip(&text).is_empty() {
                None
            } else {
                number_of(&text)?
            };
            if counter.is_none() && kind == "first" {
                if let Some(at) = line {
                    let own = number_of(&self.lines[at].text)?;
                    counter = match own {
                        Some(own) => Some(own.0),
                        None => found.map(|f| f.0),
                    };
                }
            }
            let current = match counter {
                None => {
                    out.push(text);
                    continue;
                }
                Some(current) => current,
            };
            if let Some((_, start, end)) = found {
                let chars: Vec<char> = text.chars().collect();
                let head: String = chars[..start.min(chars.len())].iter().collect();
                let tail: String = chars[end.min(chars.len())..].iter().collect();
                out.push(format!("{}{}{}", head, current, tail));
                counter = Some(current + step);
            } else if kind == "new" || kind == "first" {
                out.push(format!("{} {}", current, text));
                counter = Some(current + step);
            } else {
                out.push(text);
            }
            if let Some(at) = line {
                if self.lines[at].end_pgm && kind == "orig" {
                    counter = None;
                }
            }
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------------------
// Text helpers
// ---------------------------------------------------------------------------

/// `_nc_run_convert`: `value` in `source` units as `target` units.
fn convert(value: Option<&Decimal>, source: Option<&str>, target: &str) -> Option<Decimal> {
    let value = value?;
    match source {
        Some(source) if (source == "mm" || source == "inch") && source != target => {
            Some(if source == "inch" {
                value.mul(&run::inch(), Context::DEFAULT)
            } else {
                value
                    .div(&run::inch(), Context::DEFAULT)
                    .expect("a division by 25.4")
            })
        }
        _ => Some(value.clone()),
    }
}

/// The feed of the read, as a number (`out_feed_before`).
fn out_feed_before(read: &CycleRead) -> Option<Decimal> {
    read.feed.as_deref().and_then(lex::decimal_of_text)
}

/// `code` in the written style of the program's codes (`G01` or `G1`).
fn styled(style: Option<&str>, code: &str) -> String {
    match style {
        Some(style) if !style.is_empty() => geom::partner_text(style, code),
        _ => code.to_string(),
    }
}

/// A word `address` written in the form of `token`'s number; with `decimals`, a number of at
/// least that many decimals (a point-less word stays point-less).
fn form(token: &Token, address: &str, decimals: Option<usize>) -> Token {
    let mut literal = token.value.clone();
    let mut raw = lex::py_strip(token.value_text.as_deref().unwrap_or("")).to_string();
    if let (Some(decimals), Some(found)) = (decimals, &token.value) {
        let fraction = found.frac_part.as_deref().unwrap_or("");
        if found.has_point && fraction.chars().count() < decimals {
            let padded: String = fraction
                .chars()
                .chain(std::iter::repeat('0'))
                .take(decimals)
                .collect();
            let whole = if found.int_part.is_empty() {
                "0"
            } else {
                found.int_part.as_str()
            };
            raw = format!("{}{}.{}", found.sign, whole, padded);
            literal = lex::parse_number(&raw);
        }
    }
    Token {
        kind: Kind::Word,
        start: 0,
        end: 0,
        text: format!("{}{}", address, raw),
        address: Some(address.to_string()),
        value_text: Some(raw),
        value: literal,
        incremental: false,
        index: None,
        mark: None,
    }
}

/// The block carries a block skip (`/`).
fn skips(step: &Step) -> bool {
    step.tokens.iter().any(|t| t.kind == Kind::Skip)
}

/// The place of a `/` behind other words of the block. A division (`#1=#2/3.`) is none.
fn split_at(step: &Step) -> Option<usize> {
    let slash = |token: &Token| {
        matches!(token.kind, Kind::Operator | Kind::Unknown) && token.text.starts_with('/')
    };
    let at = step.tokens.iter().position(slash)?;
    let (before, behind) = step.tokens.split_at(at);
    let assigns = before
        .iter()
        .any(|token| token.kind == Kind::Operator && token.text == "=");
    let words = |kind: Kind| !matches!(kind, Kind::Whitespace | Kind::Comment);
    (!assigns && behind[1..].iter().any(|token| words(token.kind))).then_some(at)
}

/// Behind a `/` stand only stops and coolant codes, which no written move depends on.
fn only_stops(tokens: &[Token]) -> bool {
    tokens.iter().skip(1).all(|token| match token.kind {
        Kind::Whitespace | Kind::Comment => true,
        Kind::Word => {
            token.address.as_deref().unwrap_or("").to_uppercase() == "M"
                && token.value_text.as_deref().is_some_and(|value| {
                    ["", "1", "7", "8", "9"].contains(&value.trim_start_matches('0'))
                })
        }
        _ => false,
    })
}

/// The skip mark at the head of the block, as written (`/`, `/2`, `/1/3`, with the blanks around
/// it); `None` without one, or where another one stands behind it.
fn skip_mark(step: &Step) -> Option<String> {
    let head = |token: &&Token| matches!(token.kind, Kind::Skip | Kind::Whitespace);
    let count = step.tokens.iter().take_while(head).count();
    let (head, rest) = step.tokens.split_at(count);
    let marked = head.iter().any(|token| token.kind == Kind::Skip)
        && rest.iter().all(|token| token.kind != Kind::Skip);
    marked.then(|| head.iter().map(|token| token.text.as_str()).collect())
}

/// How the block separates its words: a blank, or nothing in a packed program.
fn separator(step: &Step) -> String {
    let tokens: Vec<&Token> = step
        .tokens
        .iter()
        .filter(|t| t.kind != Kind::Continuation)
        .collect();
    for pair in tokens.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a.kind != Kind::Whitespace && b.kind != Kind::Whitespace {
            if matches!(a.kind, Kind::BlockNumber | Kind::Skip)
                || a.kind == Kind::Comment
                || b.kind == Kind::Comment
            {
                continue;
            }
            return String::new();
        }
        if a.kind == Kind::Whitespace || b.kind == Kind::Whitespace {
            return " ".to_string();
        }
    }
    " ".to_string()
}

fn join_words(words: &[String], sep: &str) -> String {
    words
        .iter()
        .filter(|w| !w.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(sep)
}

/// Where a code written at the head of a block goes: after the block number.
fn head_offset(step: &Step) -> usize {
    for token in &step.tokens {
        if matches!(
            token.kind,
            Kind::Whitespace | Kind::BlockNumber | Kind::Skip | Kind::Label
        ) {
            continue;
        }
        return token.start;
    }
    step.tokens.iter().map(|t| t.text.chars().count()).sum()
}

/// Where a feed word written into a block goes: before its first `M` word, else after its last
/// word (the tokens in `removed` leave the block and count for neither).
fn feed_offset(step: &Step, removed: &BTreeSet<usize>) -> usize {
    let mut last = 0;
    for (at, token) in step.tokens.iter().enumerate() {
        if removed.contains(&at) {
            continue;
        }
        if token.kind == Kind::Word && token.address.as_deref().unwrap_or("").to_uppercase() == "M"
        {
            return token.start;
        }
        if significant(token) {
            last = token.end;
        }
    }
    last
}

fn insert(text: &str, inserts: &[(usize, String)]) -> String {
    let edits: Vec<(usize, usize, String)> = inserts
        .iter()
        .map(|(offset, new)| (*offset, *offset, new.clone()))
        .collect();
    splice(text, &edits)
}

/// The edits that take the tokens in `removed` out of a line, each with the blank before it
/// (one blank between two removed tokens is taken once).
fn removal_edits(tokens: &[Token], removed: &BTreeSet<usize>) -> Vec<(usize, usize, String)> {
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if !removed.contains(&i) {
            continue;
        }
        let mut start = token.start;
        if i > 0 && tokens[i - 1].kind == Kind::Whitespace {
            start = tokens[i - 1].start;
        }
        match edits.last_mut() {
            Some(last) if start < last.1 => {
                last.1 = token.end;
                last.2 = String::new();
            }
            _ => edits.push((start, token.end, String::new())),
        }
    }
    edits
}

/// `text` without the tokens in `removed`, each with the blank before it.
fn remove(text: &str, tokens: &[Token], removed: &BTreeSet<usize>) -> String {
    let edits = removal_edits(tokens, removed);
    if edits.is_empty() {
        text.to_string()
    } else {
        py_rstrip(&splice(text, &edits)).to_string()
    }
}

// ---------------------------------------------------------------------------
// Findings and the message
// ---------------------------------------------------------------------------

fn finding_of(refusal: &CycleRefusal) -> Result<Json, String> {
    let text = cycles::reason_text(&refusal.reason)
        .ok_or_else(|| format!("no text for the reason {}", refusal.reason))?;
    let detail = if !refusal.detail.is_empty() && DETAILED.contains(&refusal.reason.as_str()) {
        format!(" ({})", refusal.detail)
    } else {
        String::new()
    };
    let mut out = Obj::new();
    out.insert("line", Json::Int(refusal.line));
    out.insert("severity", Json::from("error"));
    out.insert(
        "message",
        Json::Str(format!("{}: {}{}.", refusal.written, text, detail)),
    );
    out.insert("reason", Json::Str(refusal.reason.clone()));
    Ok(Json::Obj(out))
}

/// One error per refused block, its first reason in the order of [`cycles::REASONS`].
struct Collected {
    findings: Findings<Json>,
    counts: BTreeMap<String, i64>,
    refused: i64,
}

fn collect(writer: &Writer) -> Result<Collected, String> {
    let mut by_line: BTreeMap<i64, Vec<&CycleRefusal>> = BTreeMap::new();
    for line in &writer.lines {
        for refusal in &line.refusals {
            by_line.entry(refusal.line).or_default().push(refusal);
        }
    }
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut findings: Vec<Json> = Vec::new();
    for refusals in by_line.values() {
        let mut first = refusals[0];
        for refusal in refusals {
            if reason_place(&refusal.reason).unwrap_or(999)
                < reason_place(&first.reason).unwrap_or(999)
            {
                first = refusal;
            }
        }
        *counts.entry(first.reason.clone()).or_insert(0) += 1;
        findings.push(finding_of(first)?);
    }
    Ok(Collected {
        findings: Findings::cut(findings, MAX_FINDINGS),
        counts,
        refused: by_line.len() as i64,
    })
}

fn message(writer: &Writer, collected: &Collected, note: &str) -> String {
    let mut sentences: Vec<String> = Vec::new();
    if collected.refused > 0 {
        let parts: Vec<String> = reasons_in_order()
            .into_iter()
            .filter_map(|reason| {
                let count = *collected.counts.get(reason)?;
                if count == 0 {
                    return None;
                }
                let (_, one, many) = REASON_TEXT.iter().find(|(id, _, _)| *id == reason)?;
                Some(count_text(count, one, Some(many)))
            })
            .collect();
        sentences.push(format!(
            "Nothing was changed: {} cannot be written out as plain moves: {}.",
            count_text(collected.refused, "block", None),
            parts.join(", ")
        ));
    } else if writer.cycles > 0 {
        sentences.push(format!(
            "Expanded {} ({}) into {}.",
            count_text(writer.cycles, "cycle", None),
            count_text(writer.holes, "hole", None),
            count_text(writer.blocks, "block", None)
        ));
        if !writer.definitions.is_empty() {
            sentences.push(
                "The cycle definitions are left as written; without a call they do nothing."
                    .to_string(),
            );
        }
    } else {
        sentences.push("No drilling cycle to expand: nothing was changed.".to_string());
    }
    if let Some(left_out) = collected.findings.left_out("findings") {
        sentences.push(left_out);
    }
    sentences.push(note.to_string());
    sentences.join(" ")
}

// ---------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------

fn refused_run(text: &str, first: i64, reason: &str, message_text: &str, finding: &str) -> Json {
    let mut item = Obj::new();
    item.insert("line", Json::Int(first));
    item.insert("severity", Json::from("error"));
    item.insert("message", Json::from(finding));
    item.insert("reason", Json::from(reason));
    script::envelope(text, Some(message_text), Some(&[Json::Obj(item)]))
}

/// Runs the command over `lines` with the script context `context`.
pub fn run(context: &Json, lines: &[String]) -> Outcome {
    let setup = match prepare(SCRIPT, context, lines, |values, profile, _| {
        Params::new(values, profile)
    }) {
        Ok(setup) => setup,
        Err(outcome) => return outcome,
    };
    match main(&setup) {
        Ok(payload) => Outcome::ok(&payload),
        Err(message) => Outcome::refused(&message),
    }
}

fn main(setup: &run::Setup<'_, Params>) -> Result<Json, String> {
    let context = setup.context;
    let text = &setup.text();
    let scope = &setup.scope;
    let note = machine_note(&machine::machine_params(context), &run::REFUSE_WORDS, None);
    if setup.codes.is_empty() {
        return Ok(refused_run(
            text,
            scope.first,
            "no-database",
            &format!(
                "Nothing was changed: this run had no code database, so it cannot tell how a cycle moves. {}",
                note
            ),
            "This run had no code database for this control; nothing was written out.",
        ));
    }
    if modal::machine_type_of(setup.profile) == "lathe" {
        return Ok(refused_run(
            text,
            scope.first,
            "lathe",
            &format!(
                "Nothing was changed: drilling cycles are written out on milling programs only. {}",
                note
            ),
            &format!(
                "This is a turning program: {}.",
                cycles::reason_text("lathe").unwrap_or("")
            ),
        ));
    }
    if scope.unprimed() {
        return Ok(unprimed_envelope(
            text,
            scope.first,
            SCRIPT,
            &note,
            "the distance mode, the units, the cycle return mode and a cycle",
            "written out",
        ));
    }
    if let Some(refused) = setup.unclosed_refusal(&note) {
        return Ok(refused);
    }
    // Read for the jumps back into the selection only; a line of the data is none.
    let following = run::following_lines(context).unwrap_or_default();
    let mut entered = BTreeMap::new();
    let mut writer = loop {
        let mut writer = Writer::new(context, &setup.cp, Rc::clone(&setup.codes), &setup.params);
        writer.is_selection = scope.selection;
        writer.entered = entered;
        writer.walk(&scope.preceding, setup.lines, &following, scope.first);
        // A block further down that goes back changes what is known at its target: walk again
        // with that. Each walk only adds to it.
        let mut all = writer.entered.clone();
        for (line, (axes, ways)) in &writer.seen {
            let (known, known_ways) = all.entry(*line).or_default();
            known.extend(axes.iter().cloned());
            known_ways.add(ways);
        }
        if writer.error.is_some() || all == writer.entered {
            break writer;
        }
        entered = all;
    };
    if let Some(error) = writer.error.take() {
        return Err(error);
    }
    let mut collected = collect(&writer)?;
    if collected.refused > 0 {
        return Ok(script::envelope(
            text,
            Some(&message(&writer, &collected, &note)),
            Some(&collected.findings.items),
        ));
    }
    let out = writer.text_out()?;
    if writer.cycles > 0 && !writer.definitions.is_empty() {
        let info = cycles::info_text("definition-kept").unwrap_or("");
        let mut chars = info.chars();
        let head: String = chars
            .next()
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_default();
        let mut item = Obj::new();
        item.insert("line", Json::Int(writer.definitions[0]));
        item.insert("severity", Json::from("info"));
        item.insert("message", Json::Str(format!("{}{}.", head, chars.as_str())));
        item.insert("reason", Json::from("definition-kept"));
        collected.findings.items.push(Json::Obj(item));
    }
    for (li, repeat) in &writer.kept_data {
        let line = &writer.lines[*li];
        let mut item = Obj::new();
        item.insert("line", Json::Int(line.number));
        item.insert("severity", Json::from("info"));
        item.insert(
            "message",
            Json::Str(format!(
                "{}: {}{}.",
                quote(&line.text),
                cycles::info_text("data-kept").unwrap_or(""),
                if repeat.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", repeat)
                }
            )),
        );
        item.insert("reason", Json::from("data-kept"));
        collected.findings.items.push(Json::Obj(item));
    }
    let payload = script::envelope(
        &out.join("\n"),
        Some(&message(&writer, &collected, &note)),
        Some(&collected.findings.items),
    );
    Ok(run::say_open_ahead(
        setup.unclosed_data(),
        setup.lines,
        payload,
    ))
}
