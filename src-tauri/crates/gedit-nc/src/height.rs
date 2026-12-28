//! What a block does to the height of the tool: the words that move it along Z, however they are
//! written, and the blocks that take it to a height the program does not say.
//!
//! Rotate and Mirror ask here whether a selection goes down before it has written X or Y
//! ([`crate::run::PlaneRun`]). Every height is an upper bound: the tool may stand lower.

use std::collections::BTreeSet;

use crate::cycles;
use crate::decimal::Decimal;
use crate::geom;
use crate::json::Json;
use crate::lex::{self, Kind, NumericLiteral, Token};
use crate::machine;
use crate::modal;
use crate::path::{self, PathTracker, Step, FLOWS};
use crate::unread;

/// What a block does to the height of the tool.
#[derive(Clone, Debug, PartialEq)]
pub enum Lift {
    /// Nothing.
    Keeps,
    /// To this height.
    To(Decimal),
    /// By this distance.
    By(Decimal),
    /// To a reference point of the machine, above the part.
    Home,
    /// To a height that is not known.
    Open,
}

/// How a block moves the tool in the plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Across {
    /// Not at all.
    No,
    /// At rapid; `true` where a code above the block says so.
    Rapid(bool),
    /// At feed, or nobody can say.
    Feed,
    /// To a position of the machine.
    Away,
}

/// Whether a height above the block still says something below it: the same tool, the same table and
/// the same zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rig {
    /// Every word of the block is known to leave them as they are.
    Same,
    /// A tool, a length offset, a rotary axis, a zero point or the units: only a height the block
    /// itself writes counts.
    New,
    /// Anything else.
    Unknown,
}

/// What the rule about the height keeps of a block.
#[derive(Clone, Debug)]
pub struct Trace {
    /// [`Lift::Open`] with [`Rig::Unknown`].
    pub lift: Lift,
    pub rig: Rig,
    /// The block may not run, or may leave the height as it is.
    pub optional: bool,
    pub across: Across,
    /// The block writes a motion code: whether it is a rapid one.
    pub rapid: Option<bool>,
}

/// A word that moves the tool along Z.
pub struct ZWord {
    /// It writes a distance; `None` when that is not known.
    pub by: Option<bool>,
    /// The word itself says so (`IC(5)`, `IZ+5`), so it does on every way to the block.
    pub fixed: bool,
    /// The number as it is written, as a coordinate or a distance.
    pub number: Option<Decimal>,
    /// The sign of the number: it does not go down where it is a distance.
    pub rises: bool,
    /// The position, where the word writes one.
    pub to: Option<Decimal>,
}

/// The levels of the drilling cycle that runs.
#[derive(Debug, Default)]
pub struct Drill {
    /// The R point.
    pub r: Option<Decimal>,
    /// The tool has gone back to the R point, not to the level the cycle started at.
    low: bool,
    /// The block is read on its own, without the modes of the blocks above it.
    alone: bool,
    /// The control knows no other way back than these two.
    two_ways: Option<bool>,
}

impl Drill {
    /// For a block that is read without the modes of the blocks above it.
    pub fn alone() -> Drill {
        Drill {
            alone: true,
            ..Drill::default()
        }
    }
}

/// `POS[Z]=-5`, `POSA[Z]=IC(-5)`: Z as a positioning axis, at a feed of its own (840D sl NC
/// programming, SW 4.94, PDF p. 113).
fn is_positioning(token: &Token) -> bool {
    let is = |text: &Option<String>, names: &[&str]| {
        let text = text.as_deref().unwrap_or("").trim();
        names.iter().any(|name| text.eq_ignore_ascii_case(name))
    };
    token.kind == Kind::Word
        && is(&token.index, &["Z"])
        && is(&token.address, &["POS", "POSA", "POSP"])
}

/// The block moves Z as a positioning axis.
pub fn positions_z(step: &Step) -> bool {
    step.tokens.iter().any(is_positioning)
}

/// The block measures along Z (`G37 Z-5.`): it goes to the measuring device at rapid and touches
/// it (0i-F for mills, B-64604EN-2, PDF p. 154; Mazak SmoothG EIA, H749PB0026E, PDF p. 526).
pub fn measures(step: &Step, tracker: &PathTracker) -> bool {
    let stops = |entry: &Json| {
        modal::axis_words_of(entry) == Some("machine") && tracker.entries.of(entry).may_stop_short
    };
    step.kind == "machine" && step.entries.iter().any(|(entry, _, _)| stops(entry))
}

/// The number in the units of the positions; `None` where the machines of this control read it
/// differently and nobody chose one, and behind a change of the units.
fn length_of(literal: &NumericLiteral, step: &Step, tracker: &PathTracker) -> Option<Decimal> {
    let units = step.units.as_deref();
    let units = units.unwrap_or_else(|| tracker.interp.units().value.as_str());
    if tracker
        .report_units
        .as_deref()
        .is_some_and(|report| report != units)
    {
        return None;
    }
    let (machine, profile) = (&tracker.readings.machine, tracker.readings.profile);
    let (value, _) = machine::resolve_value(literal, Some("length"), machine, profile, units);
    path::dec(value.as_deref())
}

/// The words of the block that move the tool along Z in the coordinates of the program.
pub fn z_words(step: &Step, tracker: &PathTracker) -> Vec<ZWord> {
    let indexed = |token: &Token| token.index.is_some();
    let reads = step.reads.iter().any(|read| read.axis == "Z");
    if !reads && !step.tokens.iter().any(indexed) {
        return Vec::new();
    }
    let word = |token: &Token, by: Option<bool>, fixed: bool| {
        let (literal, function) = path::literal_of(token);
        let rises = literal
            .as_deref()
            .is_some_and(|literal| lex::decimal_of(literal) >= Decimal::zero());
        let number = literal.and_then(|literal| length_of(&literal, step, tracker));
        ZWord {
            by,
            fixed: fixed || function.is_some(),
            to: number.clone().filter(|_| by == Some(false)),
            number,
            rises,
        }
    };
    let mut out = Vec::new();
    if step.kind == "move" || (reads && measures(step, tracker)) {
        for read in step.reads.iter().filter(|read| read.axis == "Z") {
            let token = &step.tokens[read.token];
            let fixed = token.incremental || read.address != "Z";
            // The value of a distance is the position it leads to.
            match (&read.value, read.incremental) {
                (Some(value), Some(false)) => out.push(ZWord {
                    by: Some(false),
                    fixed: fixed || read.function.is_some(),
                    rises: *value >= Decimal::zero(),
                    number: Some(value.clone()),
                    to: Some(value.clone()),
                }),
                _ => out.push(word(token, read.incremental, fixed)),
            }
        }
    }
    for token in step.tokens.iter().filter(|token| is_positioning(token)) {
        let (_, function) = path::literal_of(token);
        let by = match (function, tracker.interp.distance()) {
            (Some(function), _) => Some(function == "incremental"),
            (None, "absolute") => Some(false),
            (None, "incremental") => Some(true),
            _ => None,
        };
        out.push(word(token, by, false));
    }
    out
}

/// What the block does to the height, and whether it may leave it as it is. `by` says whether a
/// word that does not say it itself writes a distance, where that is asked on every way.
pub fn lift_of(
    step: &Step,
    tracker: &PathTracker,
    drill: &mut Drill,
    by: impl Fn() -> Option<Option<bool>>,
) -> (Lift, bool) {
    // The R point above counts in the other units. And no manual says whether a control reads the
    // stored R as a distance once `G91` comes in while the cycle runs.
    let other = |entry: &Json| group_of(entry) == "units" || code_of(entry) == "G91";
    if step.entries.iter().any(|(entry, _, _)| other(entry)) {
        drill.r = None;
    }
    if let Some(cycle) = step.cycle.as_deref().filter(|cycle| !cycle.is_empty()) {
        return cycle_lift(step, tracker, cycle, drill, by());
    }
    if (drill.low || drill.r.is_some()) && tracker.interp.active_cycle().is_none() {
        (drill.r, drill.low) = (None, false);
    }
    let sure = |lift: Lift| (lift, false);
    let moves_z = step.reads.iter().any(|read| read.axis == "Z");
    if step.entries.is_empty() && !moves_z && !step.tokens.iter().any(|t| t.index.is_some()) {
        return sure(Lift::Keeps);
    }
    let away = takes_z_away(step, tracker);
    if step.kind == "machine" {
        let homes = |code: &str| ["G28", "G28.2", "G30", "G30.1", "G74"].contains(&code);
        let home = step.entries.iter().any(|(_, code, _)| homes(code));
        return sure(match away {
            Some(true) if home => Lift::Home,
            None if !moves_z => Lift::Keeps,
            _ => Lift::Open,
        });
    }
    let words = z_words(step, tracker);
    // Brother `G100 T2 X10. Z50.` goes to its height behind the change.
    let changes = away.is_some() && !words.iter().any(|word| word.to.is_some());
    if words.is_empty() || changes {
        let before = path::position(&step.before, "Z").is_some();
        let gone = before && path::position(&step.after, "Z").is_none();
        return sure(match away.filter(|_| !only_names_a_tool(step, tracker)) {
            Some(true) => Lift::Home,
            Some(false) => Lift::Open,
            None if moves_z || gone => Lift::Open,
            None => Lift::Keeps,
        });
    }
    let word = &words[words.len() - 1];
    let mode = match by() {
        Some(by) if !word.fixed => by,
        _ => word.by,
    };
    let to = word.to.as_ref().or(word.number.as_ref());
    sure(match (mode, to, &word.number) {
        (Some(false), Some(to), _) => Lift::To(to.clone()),
        (Some(true), _, Some(by)) if words.len() == 1 => Lift::By(by.clone()),
        _ => Lift::Open,
    })
}

/// `G81 Z-10. R2. K0` stores the values and drills nothing.
pub fn only_stores(step: &Step, tracker: &PathTracker) -> bool {
    let cycle = step.cycle.as_deref();
    let entry = cycle.and_then(|cycle| tracker.interp.entry(cycle));
    let count = entry
        .and_then(|entry| tracker.entries.of(entry).repeat)
        .and_then(|address| step.word(&address.to_uppercase()))
        .and_then(|token| token.value.as_ref());
    count.is_some_and(|count| lex::decimal_of(count).is_zero())
}
/// The drilling cycles with an R point that work at the X and Y of their block.
const DRILLING: [&str; 13] = [
    "G73", "G74", "G76", "G81", "G82", "G83", "G84", "G84.2", "G84.3", "G85", "G86", "G88", "G89",
];
/// The arcs the tracker follows.
const ARCS: [&str; 6] = ["G2", "G3", "C", "CR", "CT", "CIP"];
/// The straight moves, and the pole of Klartext.
const LINES: [&str; 8] = ["G0", "G1", "L", "CC", "LP", "CP", "RND", "CHF"];
/// Moves in the coordinates of the machine and returns to a reference point.
const MACHINE: [&str; 11] = [
    "G28", "G28.2", "G30", "G30.1", "G30.2", "G53", "G74", "G153", "SUPA", "M91", "M92",
];
/// Words between the parts of a jump, a loop or a calculation.
const BETWEEN: [&str; 24] = [
    "IF", "THEN", "WHILE", "DO", "END", "TO", "EQ", "NE", "GT", "LT", "GE", "LE", "AND", "OR",
    "XOR", "EOR", "NOT", "MOD", "DIV", "DEF", "INT", "REAL", "BOOL", "REP",
];

/// The functions of a calculation: they only give a value. The code data has those of the Fanuc kind;
/// the others are in 840D sl NC programming, SW 4.94, PDF p. 387 (`SIN(R1)`), OSP-P200M
/// MG33-018-R11, PDF p. 253 (`SIN[VC1]`), and TNC 640 Klartext 340590-05, PDF p. 341 (`SIN Q2`).
const FUNCTIONS: [&str; 34] = [
    "SIN", "COS", "TAN", "ASIN", "ACOS", "ATAN", "ATAN2", "ATN", "SQRT", "SQR", "SQ", "POT", "ABS",
    "SGN", "NEG", "INT", "FRAC", "TRUNC", "ROUND", "RND", "FIX", "FUP", "DROUND", "DFIX", "DFUP",
    "LN", "LOG", "EXP", "POW", "BIN", "BCD", "ADP", "MOD", "PI",
];

/// The ends of a program.
const ENDS: [&str; 5] = ["M2", "M17", "M30", "M99", "RET"];

/// The numbers in force at a block, where the text gives them: written again they change nothing.
#[derive(Clone, Debug, Default)]
pub struct Kept {
    /// `D1`: the edge of the tool.
    edge: Option<Decimal>,
    /// `G43` and its `H1`.
    length: Option<(String, Decimal)>,
    /// `G54`, `G54.1 P2`.
    zero: Option<String>,
}

impl Kept {
    /// Takes over what the block writes. `rig` is what [`rig_of`] says of it with these numbers.
    pub fn follow(&mut self, step: &Step, tracker: &PathTracker, rig: Rig) {
        // `G53`, `G28` and `G30` take the length off, and only an `H` or `G43` brings it back (0i-F
        // for mills, B-64604EN-2, PDF p. 146-147).
        if step.kind == "machine" {
            self.length = None;
        }
        if rig == Rig::Same && step.word("D").is_none() {
            return;
        }
        let mut entries = step.entries.iter().map(|(entry, _, _)| *entry);
        if rig == Rig::Unknown || entries.any(|entry| group_of(entry) == "units") {
            *self = Kept::default();
            return;
        }
        let runs = !geom::may_not_run(step);
        let written = numbers_in(step, tracker);
        take_over(&mut self.edge, written.edge, runs);
        take_over(&mut self.length, written.length, runs);
        take_over(&mut self.zero, written.zero, runs);
        let mut entries = step.entries.iter().map(|(entry, _, _)| *entry);
        let tool = step.word("T").is_some()
            || entries.any(|entry| group_of(entry) == "tool" || triggers(code_of(entry), tracker));
        if tool {
            self.edge = None;
        }
        if tool || step.kind == "machine" {
            self.length = None;
        }
    }

    /// The numbers of this kind that the block writes are in force already.
    fn has<T: PartialEq>(kept: &Option<T>, written: &Written<T>) -> bool {
        kept.is_some() && written.as_ref() == Some(kept)
    }
}

/// `None`: the block does not write it. `Some(None)`: it does, but the text does not say for sure
/// what is in force behind it.
type Written<T> = Option<Option<T>>;

fn take_over<T: PartialEq>(kept: &mut Option<T>, written: Written<T>, runs: bool) {
    if let Some(written) = written {
        if runs || written != *kept {
            *kept = written.filter(|_| runs);
        }
    }
}

/// The numbers a block writes.
struct Numbers {
    edge: Written<Decimal>,
    /// The `H` alone, where it belongs to the length.
    h: Written<Decimal>,
    length: Written<(String, Decimal)>,
    zero: Written<String>,
}

/// What the block writes of the numbers in [`Kept`]. Sure is only one code with one number: which
/// of two is in force behind the block is a matter of the control.
fn numbers_in(step: &Step, tracker: &PathTracker) -> Numbers {
    let of_group = |group: &str| {
        let entries = step.entries.iter().map(|(entry, _, _)| *entry);
        let entries = entries.filter(|entry| group_of(entry) == group);
        entries.collect::<Vec<&Json>>()
    };
    let words = |address: &str| {
        let is = |token: &&Token| {
            let written = token.address.as_deref();
            written.is_some_and(|written| written.eq_ignore_ascii_case(address))
        };
        step.tokens.iter().filter(is).count()
    };
    let has = |entry: &Json, address: &str| {
        let mut params = geom::params(entry).into_iter();
        params.any(|param| param.get("address").as_str() == Some(address))
    };
    let (zeros, lengths) = (of_group("offset"), of_group("lengthComp"));
    let one = zeros.len() + lengths.len() <= 1 && words("D") <= 1 && words("H") <= 1;
    let number = |address: &str| {
        let number = lex::decimal_of(step.word(address)?.value.as_ref()?);
        // `D0` and `H0` switch the offset off.
        (one && number > Decimal::zero()).then_some(number)
    };
    // The work offset of an Okuma: `G15 H1`.
    let of_zero = zeros.iter().any(|entry| has(entry, "H"));
    let h = (words("H") > 0 && !of_zero).then(|| number("H"));
    let length = || {
        let code = lengths.first()?;
        // `G43.4 H1 P2`: the code says more than a number.
        let plain = geom::params(code).into_iter().all(|param| {
            let address = param.get("address").as_str().unwrap_or("");
            ["X", "Y", "Z", "H"].contains(&address) || words(address) == 0
        });
        let number = number("H").filter(|_| plain)?;
        Some((code_of(code).to_string(), number))
    };
    let zero = || {
        let code = zeros.first().filter(|_| one)?;
        let mut params = geom::params(code).into_iter();
        let twice = params.any(|param| words(param.get("address").as_str().unwrap_or("")) > 1);
        geom::system_in(step, tracker)?.filter(|_| !twice)
    };
    Numbers {
        edge: (words("D") > 0).then(|| number("D")),
        length: (!lengths.is_empty() || h.is_some()).then(length),
        h,
        zero: (!zeros.is_empty()).then(zero),
    }
}

/// `G4 F1 Z-5.`: no manual says whether the tool moves in the block of a dwell.
pub fn may_only_wait(step: &Step) -> bool {
    writes(step, "G4") && step.reads.iter().any(|read| read.axis == "Z")
}

/// `G4 X1.`: each X and Y of the block is the time of a dwell.
pub fn only_waits(step: &Step) -> bool {
    let is_time = |entry: &Json, address: &str| {
        let mut params = geom::params(entry).into_iter();
        code_of(entry) == "G4"
            && modal::axis_words_of(entry) == Some("data")
            && params.any(|param| param.get("address").as_str() == Some(address))
    };
    let mut words = (0..step.tokens.len()).filter(|at| {
        let token = &step.tokens[*at];
        token.kind == Kind::Word && !step.code_ids.contains(at) && !is_silent(token)
    });
    // One time and no other word: `X40. G4 P500` can be a move.
    let (Some(time), None) = (words.next(), words.next()) else {
        return false;
    };
    let address = step.tokens[time].address.as_deref().unwrap_or("");
    let mut entries = step.entries.iter();
    !step.entries.is_empty() && entries.all(|(entry, _, _)| is_time(entry, address))
}

/// `R2=SIN(R1)`: the block is written like a call, but it only calculates.
pub fn only_calculates(step: &Step, tracker: &PathTracker) -> bool {
    !step.calls.is_empty()
        && step.calls.iter().all(|at| is_function(*at, step))
        && step.moves.is_empty()
        && rig_of(step, tracker, false, None) == Rig::Same
}

/// The block starts with a variable.
fn calculates(step: &Step) -> bool {
    let first = step.tokens.iter().find(|token| !is_silent(token));
    first.is_some_and(|token| token.kind == Kind::Variable)
}

/// The token is the name of a function, behind the start of a calculation.
fn is_function(at: usize, step: &Step) -> bool {
    let token = &step.tokens[at];
    let text = token.text.split('(').next().unwrap_or("").trim();
    let written = token.value.is_none() && FUNCTIONS.contains(&&*text.to_uppercase());
    written && step.tokens[..at].iter().any(|token| !is_silent(token))
}

/// What the block does to the tool, the table and the zero. A block counts as [`Rig::Same`] only
/// when each of its codes and words is known here; a new code is [`Rig::Unknown`]. `followed`: the
/// caller goes through the programs of the text the way they run, so a call and an end of a program
/// change nothing themselves. `kept`: the numbers in force in front of the block.
pub fn rig_of(step: &Step, tracker: &PathTracker, followed: bool, kept: Option<&Kept>) -> Rig {
    let mut tokens = step.tokens.iter().filter(|token| !is_silent(token));
    let Some(first) = tokens.next() else {
        return Rig::Same;
    };
    // `* - DRILL`: a heading of Klartext.
    if first.text == "*" && step.entries.is_empty() {
        return Rig::Same;
    }
    if hides_a_word(step, tracker) {
        return Rig::Unknown;
    }
    // Under `G66` and `MCALL L100` every move runs a program.
    let modal = || {
        let mut groups = tracker.interp.groups().iter();
        let calls = |code: &str| {
            let read = tracker.interp.code_entry(code);
            read.is_some_and(|read| read.modal_data())
        };
        tracker.interp.modal_program().is_some()
            || groups.any(|(group, value)| *group == "macro" && calls(&value.code))
    };
    if !step.unknown_codes.is_empty() || (!step.moves.is_empty() && modal()) {
        return Rig::Unknown;
    }
    if let Some(number) = function_number(step) {
        // Assignments, sums, roots and jumps. `FN 17` and more write data of the control.
        return if number <= 12 {
            Rig::Same
        } else {
            Rig::Unknown
        };
    }
    let cycle = step.cycle.as_deref().filter(|cycle| !cycle.is_empty());
    let cycle = match cycle {
        Some(cycle) if DRILLING.contains(&cycle) && tracker.interp.plane() == "XY" => {
            tracker.interp.entry(cycle)
        }
        Some(_) => return Rig::Unknown,
        None => None,
    };
    let codes = step.entries.iter().map(|(entry, _, _)| *entry);
    let rig = codes
        .map(|entry| rig_of_code(entry, step, tracker, followed, kept))
        .max()
        .unwrap_or(Rig::Same);
    let words = (0..step.tokens.len()).filter(|at| !step.code_ids.contains(at));
    let words = words.map(|at| match rig_of_token(at, step, cycle, followed) {
        Rig::New if stays(at, step, tracker, kept) => Rig::Same,
        rig => rig,
    });
    let rig = words.fold(rig, Rig::max);
    // `G28` alone: no manual says which axes go.
    if step.kind == "machine"
        && !step
            .tokens
            .iter()
            .any(|token| machine_axis(token).is_some())
    {
        return Rig::Unknown;
    }
    rig
}

/// A word of the block that gEdit does not read (`F=DIA1Z5.`, `F=DIA1T2`), or a height of which no
/// manual says that the control reads it: it stands behind a variable the block sets
/// (`#1=5 G1 Z-5.`).
fn hides_a_word(step: &Step, tracker: &PathTracker) -> bool {
    let names = tracker.names.as_deref();
    let runs_on = |token: &Token| !unread::swallowed(token, names).is_empty();
    let is_z = |at: &usize| {
        let mut reads = step.reads.iter();
        reads.any(|read| read.token == *at && read.axis == "Z") || is_positioning(&step.tokens[*at])
    };
    step.tokens.iter().any(runs_on) || unread::behind_assignment(&step.tokens).iter().any(is_z)
}

fn is_silent(token: &Token) -> bool {
    matches!(
        token.kind,
        Kind::Whitespace
            | Kind::Comment
            | Kind::BlockNumber
            | Kind::Skip
            | Kind::Continuation
            | Kind::Label
    )
}

/// The number of a Klartext function (`FN 0: Q1 = +5`).
fn function_number(step: &Step) -> Option<u32> {
    let mut entries = step.entries.iter();
    entries.find(|(entry, _, _)| entry.get("group").as_str() == Some("parameter"))?;
    let place = step
        .tokens
        .iter()
        .position(|token| token.kind == Kind::Keyword && token.address.as_deref() == Some("FN"))?;
    let number = step.tokens[place + 1..]
        .iter()
        .find(|token| token.kind == Kind::Word && token.address.is_none());
    Some(
        number
            .and_then(|token| token.text.trim().parse().ok())
            .unwrap_or(u32::MAX),
    )
}

fn writes(step: &Step, code: &str) -> bool {
    let mut entries = step.entries.iter();
    entries.any(|(entry, _, _)| code_of(entry) == code)
}

/// The code alone changes the tool.
fn triggers(code: &str, tracker: &PathTracker) -> bool {
    let trigger = tracker.cp.patterns.tool_trigger.as_ref();
    let code: Vec<char> = code.chars().collect();
    trigger.is_some_and(|trigger| trigger.is_match(&code))
}

/// The program goes on elsewhere and comes back, or it ends. `REPEAT` runs blocks that stand
/// elsewhere.
fn leaves(entry: &Json, tracker: &PathTracker) -> bool {
    tracker.entries.of(entry).calls()
        || entry.get("flow").as_str() == Some("repeat")
        || ENDS.contains(&code_of(entry))
}

/// Below the block another program may stand, or this one after another has run.
pub fn parts_programs(step: &Step, tracker: &PathTracker) -> bool {
    let mut entries = step.entries.iter();
    entries.any(|(entry, _, _)| leaves(entry, tracker))
        || step
            .tokens
            .iter()
            .any(|token| token.kind == Kind::ProgramMarker)
}

/// The word writes the number that is in force.
fn stays(at: usize, step: &Step, tracker: &PathTracker, kept: Option<&Kept>) -> bool {
    let (Some(kept), Some(address)) = (kept, step.tokens[at].address.as_deref()) else {
        return false;
    };
    let written = || numbers_in(step, tracker);
    match address {
        "D" => Kept::has(&kept.edge, &written().edge),
        "H" => {
            let number = kept.length.as_ref().map(|(_, number)| number.clone());
            let written = written();
            match written.h {
                Some(_) => Kept::has(&number, &written.h),
                None => Kept::has(&kept.zero, &written.zero),
            }
        }
        _ => false,
    }
}

fn rig_of_code(
    entry: &Json,
    step: &Step,
    tracker: &PathTracker,
    followed: bool,
    kept: Option<&Kept>,
) -> Rig {
    let read = tracker.entries.of(entry);
    let code = code_of(entry);
    let leaves = leaves(entry, tracker);
    if leaves || read.may_stop_short {
        return if leaves && followed {
            Rig::Same
        } else {
            Rig::Unknown
        };
    }
    let flow = entry.get("flow").as_str();
    if flow.is_some_and(|flow| FLOWS.contains(&flow)) {
        return Rig::Same;
    }
    let is_kept = |same: &dyn Fn(&Kept, &Numbers) -> bool| {
        kept.is_some_and(|kept| same(kept, &numbers_in(step, tracker)))
    };
    let is_feed = |param: &Json| param.get("address").as_str() == Some("F");
    let known = match entry.get("group").as_str().unwrap_or("") {
        "tool" if only_names_a_tool(step, tracker) => return Rig::New,
        "lengthComp" if is_kept(&|kept, written| Kept::has(&kept.length, &written.length)) => true,
        "offset" if is_kept(&|kept, written| Kept::has(&kept.zero, &written.zero)) => true,
        "units" | "lengthComp" | "offset" => return Rig::New,
        "macro" if FUNCTIONS.contains(&code) => true,
        // `Q1 = LN Q2` is the logarithm, no move.
        "motion" if code == "LN" && step.moves.is_empty() && calculates(step) => true,
        "motion" if ARCS.contains(&code) || LINES.contains(&code) => true,
        // Brother: the tool change is a move of its own.
        "motion" if triggers(code, tracker) => return Rig::New,
        // `M140 MB MAX` of Klartext goes along the tool, which can be tilted.
        _ if ["M140", "MB", "MAX"].contains(&code) && writes(step, "M140") => return Rig::New,
        "distance" | "feedmode" | "spindlemode" | "coolant" | "exactstop" | "pathmode"
        | "cyclereturn" => true,
        "spindle" => code != "M70",
        "compensation" => {
            read.sets.text("compSide").is_some() || read.sets.text("radiusComp") == Some("off")
        }
        "plane" => read.sets.text("plane") == Some("XY"),
        "cycle" => DRILLING.contains(&code) || code == "G80",
        _ => {
            (step.kind == "machine" && MACHINE.contains(&code))
                || BETWEEN.contains(&code)
                || ["G4", "G9", "M0", "M1", "STOP", "MSG"].contains(&code)
                // Klartext: a slower feed downwards. On an Okuma mill `M103` chooses a pallet.
                || code == "M103" && geom::params(entry).into_iter().any(is_feed)
        }
    };
    if known {
        Rig::Same
    } else {
        Rig::Unknown
    }
}

/// The same for a token that is no code. `cycle` is the drilling cycle that runs in the block.
fn rig_of_token(at: usize, step: &Step, cycle: Option<&Json>, followed: bool) -> Rig {
    let token = &step.tokens[at];
    if is_function(at, step) {
        return Rig::Same;
    }
    match token.kind {
        Kind::Variable => return rig_of_variable(&step.tokens[at..]),
        Kind::Expression | Kind::Operator | Kind::String => return Rig::Same,
        Kind::Word => {}
        Kind::ProgramMarker if followed => return Rig::Same,
        _ if is_silent(token) => return Rig::Same,
        _ => return Rig::Unknown,
    }
    let Some(address) = token.address.as_deref().map(str::to_uppercase) else {
        return Rig::Same;
    };
    let mut entries = step.entries.iter().map(|(entry, _, _)| *entry);
    let is_param = |entry: &Json| {
        let mut params = geom::params(entry).into_iter();
        params.any(|param| param.get("address").as_str() == Some(&*address))
    };
    let known = match &*address {
        // `,R2.` and `,C2.`: a corner.
        _ if token.text.starts_with(',') => true,
        _ if step.kind == "machine" && machine_axis(token).is_some() => {
            // A return in X or Y leaves Z where it is.
            return if ['X', 'Y', 'Z'].map(Some).contains(&machine_axis(token)) {
                Rig::Same
            } else {
                Rig::New
            };
        }
        "X" | "Y" | "Z" | "F" | "S" | "N" => token.index.is_none(),
        "RND" | "RNDM" | "CHF" | "CHR" | "FRC" | "FRCM" => true,
        // `POSA` lets the program go on before the tool is there.
        "POS" | "FA" => token
            .index
            .as_deref()
            .is_some_and(|axis| axis.trim() == "Z"),
        "A" | "B" | "C" | "T" | "H" => return Rig::New,
        "D" if entries.any(is_param) => true,
        "D" => return Rig::New,
        "RP" | "AP" | "PR" | "PA" if step.polar.is_some() => true,
        "I" | "J" | "K" | "R" | "CR" | "DR" | "TURN" | "I1" | "J1" | "K1"
            if step.arc.is_some() || entries.any(|entry| ARCS.contains(&code_of(entry))) =>
        {
            true
        }
        // The number of an Okuma variable: `V1=5`.
        name if name.starts_with('V') && is_number(&name[1..]) => true,
        _ => {
            cycle.is_some_and(is_param) || step.entries.iter().any(|(entry, _, _)| is_param(entry))
        }
    };
    if known {
        Rig::Same
    } else {
        Rig::Unknown
    }
}

/// A variable that is only read, or a value for one of the free variables of a program. Values for
/// the variables of the control can move a zero point or a tool offset.
fn rig_of_variable(tokens: &[Token]) -> Rig {
    let name = tokens[0].text.trim().to_uppercase();
    let rest = tokens[1..].iter().filter(|token| !is_silent(token));
    let mut rest = rest.skip_while(|token| token.kind == Kind::Expression);
    let assigns = |token: Option<&Token>| {
        token.is_some_and(|token| token.kind == Kind::Operator && token.text == "=")
    };
    if !assigns(rest.next()) || assigns(rest.next()) {
        return Rig::Same;
    }
    let free = match name.strip_prefix('#') {
        // From `#1000` on they belong to the control.
        Some(number) => number.parse::<u32>().is_ok_and(|number| number < 1000),
        None => {
            let names = ["QL", "QR", "QS", "Q", "R", "VC", "V"];
            let number = names.iter().find_map(|kind| name.strip_prefix(kind));
            name == "R" || number.is_some_and(is_number)
        }
    };
    if free {
        Rig::Same
    } else {
        Rig::Unknown
    }
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// What a drilling cycle does to the height. One of the Fanuc kind goes back to the level it
/// started at (`G98`) or to its R point (`G99`); where the program does not say which, to one of
/// the two. Behind another cycle the height is not known.
fn cycle_lift(
    step: &Step,
    tracker: &PathTracker,
    cycle: &str,
    drill: &mut Drill,
    by: Option<Option<bool>>,
) -> (Lift, bool) {
    let interp = &tracker.interp;
    let open = (Lift::Open, false);
    let Some(entry) = interp.entry(cycle) else {
        return open;
    };
    let read = tracker.entries.of(entry);
    let r_point = |param: &&Json| {
        param.get("address").as_str() == Some("R") && modal::position_of(param) == Some("tool-axis")
    };
    let drills =
        read.sets.text("cycle") == Some("start") && geom::params(entry).iter().any(r_point);
    if !drills || interp.plane() != "XY" || cycle == "G87" {
        drill.r = None;
        return open;
    }
    if let Some(token) = step.word("R") {
        let (literal, _) = path::literal_of(token);
        let absolute = by.map_or(interp.distance() == "absolute", |by| by == Some(false));
        let literal = literal.filter(|_| absolute);
        drill.r = literal.and_then(|literal| length_of(&literal, step, tracker));
    }
    if only_stores(step, tracker) {
        return (Lift::Keeps, false);
    }
    let mut groups = interp.groups().iter().filter(|(_, value)| !value.assumed);
    let mode = if drill.alone {
        let mut entries = step.entries.iter();
        entries.find_map(|(entry, _, _)| cycles::cycle_return_of(Some(entry)))
    } else {
        groups.find_map(|(_, value)| cycles::cycle_return_of(interp.entry(&value.code)))
    };
    let to_r = drill.r.clone().map_or(Lift::Open, Lift::To);
    let two_ways = || {
        let mut back = tracker
            .entries
            .iter()
            .filter_map(|read| read.sets.text("cycleReturn"));
        back.all(|back| matches!(back, "initial" | "r-plane"))
    };
    match mode {
        Some("initial") if !drill.low => (Lift::Keeps, false),
        Some("r-plane") => {
            drill.low = true;
            (to_r, false)
        }
        // Okuma goes back to a level of its own too (`M52`, `M53`).
        None if !drill.low && *drill.two_ways.get_or_insert_with(two_ways) => (to_r, true),
        _ => open,
    }
}

/// `TOOL DEF 5` or `TOOL CALL S3000`: the block names a tool or a speed and changes no tool.
fn only_names_a_tool(step: &Step, tracker: &PathTracker) -> bool {
    let tool = |entry: &Json| entry.get("group").as_str() == Some("tool");
    let trigger = tracker.cp.patterns.tool_trigger.as_ref();
    let text: Vec<char> = step.masked.chars().collect();
    step.entries.iter().any(|(entry, _, _)| tool(entry))
        && trigger.is_some_and(|trigger| trigger.search(&text).is_none())
}

/// Whether the block takes Z to a height the program does not write, and whether that is certain. It is for a tool change
/// that is a motion (Brother `M6`, `G100`), a machine position without an axis word gEdit
/// reads (`G30 P2`, Sinumerik `G74 Z1=0`), the Klartext retracts `M140` and `PLANE ... MB`
/// or `MOVE` (certain with `MB MAX` only), and `CYCLE800` with a retraction in its first value (1 to 5). What another `M6`
/// or a measurement (Haas `G37`) does with Z is up to the machine.
pub fn takes_z_away(step: &Step, tracker: &PathTracker) -> Option<bool> {
    let word = |names: &[&str]| {
        let mut tokens = step.tokens.iter().filter(|t| t.kind != Kind::Comment);
        tokens.any(|t| names.contains(&&*t.text.trim().to_uppercase()))
    };
    let found = step.entries.iter().filter_map(|(entry, _, _)| {
        let code = code_of(entry);
        if entry.get("group").as_str() == Some("tool") {
            return Some(false);
        }
        if modal::axis_words_of(entry) == Some("machine") {
            return machine_z(step, entry);
        }
        if code == "CYCLE800" {
            let text: String = step.tokens.iter().map(|t| &*t.text).collect();
            let first = text.split_once('(')?.1.split([',', ')']).next()?.trim();
            return match first.parse::<i64>() {
                // 5 is a distance along the tool.
                Ok(way) => (way != 0).then_some(way != 5),
                Err(_) => (!first.is_empty()).then_some(false),
            };
        }
        if code == "M140" || (code.starts_with("PLANE") && word(&["MB", "MOVE"])) {
            // `MB+50` is a distance from the height above.
            return Some(word(&["MAX"]));
        }
        triggers(code, tracker).then_some(true)
    });
    found.max()
}

/// The axis a word of a block in machine coordinates names (`Z0.`, `Z1=0`).
fn machine_axis(token: &Token) -> Option<char> {
    let mut chars = token.text.trim().chars().map(|c| c.to_ascii_uppercase());
    let first = chars.next().filter(|c| "XYZABCUVW".contains(*c))?;
    let next = chars.next().unwrap_or('=');
    (!next.is_alphabetic()).then_some(first)
}

/// Whether a block in machine coordinates that leaves Z as the program has it takes Z away: it
/// names a machine axis (`Z1=0`), or it is a return that names no axis at all. `G75 X1=0` does
/// not move Z, and neither does a lone `G53`.
fn machine_z(step: &Step, entry: &Json) -> Option<bool> {
    let words = step.tokens.iter().filter(|t| t.kind != Kind::Comment);
    let named: BTreeSet<char> = words.filter_map(machine_axis).collect();
    if !named.is_empty() {
        return named.contains(&'Z').then_some(true);
    }
    let mut params = geom::params(entry).into_iter();
    if params.any(|p| p.get("address").as_str() == Some("Z")) {
        return Some(true);
    }
    let measures = ["G35", "G36", "G37", "G136"];
    measures.contains(&code_of(entry)).then_some(false)
}

fn group_of(entry: &Json) -> &str {
    entry.get("group").as_str().unwrap_or("")
}

fn code_of(entry: &Json) -> &str {
    entry.get("code").as_str().unwrap_or("")
}
