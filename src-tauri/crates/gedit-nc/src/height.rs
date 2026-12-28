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
use crate::path::{self, PathTracker, Step};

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

/// What the rule about the height keeps of a block.
#[derive(Clone, Debug)]
pub struct Trace {
    pub lift: Lift,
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

/// The heights behind the block may be those of another tool or another length offset.
pub fn changes_tool(step: &Step, tracker: &PathTracker) -> bool {
    let trigger = tracker.cp.patterns.tool_trigger.as_ref();
    let mut entries = step.entries.iter().map(|(entry, _, _)| *entry);
    ["H", "D"].iter().any(|word| step.word(word).is_some())
        || entries.any(|entry| {
            let code: Vec<char> = code_of(entry).chars().collect();
            entry.get("group").as_str() == Some("tool")
                || trigger.is_some_and(|trigger| trigger.is_match(&code))
        })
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
    let trigger = tracker.cp.patterns.tool_trigger.as_ref();
    let found = step.entries.iter().filter_map(|(entry, _, _)| {
        let code = code_of(entry);
        let chars: Vec<char> = code.chars().collect();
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
        let change = trigger.is_some_and(|trigger| trigger.is_match(&chars));
        change.then_some(true)
    });
    found.max()
}

/// Whether a block in machine coordinates that leaves Z as the program has it takes Z away: it
/// names a machine axis (`Z1=0`), or it is a return that names no axis at all. `G75 X1=0` does
/// not move Z, and neither does a lone `G53`.
fn machine_z(step: &Step, entry: &Json) -> Option<bool> {
    let axis = |token: &Token| {
        let mut chars = token.text.trim().chars().map(|c| c.to_ascii_uppercase());
        let first = chars.next().filter(|c| "XYZABCUVW".contains(*c))?;
        let next = chars.next().unwrap_or('=');
        (!next.is_alphabetic()).then_some(first)
    };
    let words = step.tokens.iter().filter(|t| t.kind != Kind::Comment);
    let named: BTreeSet<char> = words.filter_map(axis).collect();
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

fn code_of(entry: &Json) -> &str {
    entry.get("code").as_str().unwrap_or("")
}
