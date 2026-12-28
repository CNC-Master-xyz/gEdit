//! The extents of a program: the smallest and the largest value of every axis, for the
//! whole program, per work offset and per tool inside it.
//!
//! The port of `extents.py`; see that file for the rules and for the reason behind each of
//! them. Where the tool is comes from the [`PathWalker`] (the path tracker of `_nc_path`, the
//! calls it follows, the rotary axes and the holes of drilling cycles): each line's [`Step`]
//! lists what the path reached and what it could not tell, and this module replays it into
//! the ranges after its own work for the line (offsets, shifts, the held rotary positions,
//! the tool words).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::code_entry::CodeEntries;
use crate::cycles::Hole;
use crate::data_entry;
use crate::decimal::{Context, Decimal};
use crate::json::{py_repr, Json, Obj};
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::machine::Reading;
use crate::modal::{self, CodeAt, Setting};
use crate::path::{self, Event, Extra, Step};
use crate::run;
use crate::script::{self, Outcome};
use crate::walker::{hole_event, Call, Offset, PathWalker};

const TITLE: &str = "Extents";

const COLUMNS: [(&str, &str); 7] = [
    ("where", "Where"),
    ("axis", "Axis"),
    ("min", "Min"),
    ("minLine", "At line"),
    ("max", "Max"),
    ("maxLine", "At line"),
    ("unresolved", "Not resolved"),
];

/// Decimals a range value is written with: millimetres, inches, degrees.
const DECIMALS_MM: i64 = 4;
const DECIMALS_INCH: i64 = 5;
const DECIMALS_ANGLE: i64 = 4;

fn d28(a: &Decimal, b: &Decimal, op: char) -> Decimal {
    match op {
        '*' => a.mul(b, Context::DEFAULT),
        _ => a
            .div(b, Context::DEFAULT)
            .unwrap_or_else(|| Decimal::from_int(0)),
    }
}

/// How a range value is written: rounded, no trailing zeros, no `-0`.
fn text_of(value: &Decimal, places: i64) -> String {
    let out = path::rounded(value, places);
    if out.is_zero() {
        return "0".to_string();
    }
    out.normalize(Context::DEFAULT).to_plain()
}

fn strip(text: &str) -> &str {
    lex::py_strip(text)
}

/// `" ".join(text.split())`.
fn squeeze(text: &str) -> String {
    text.split(lex::py_isspace)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

// ---------------------------------------------------------------------------
// The ranges
// ---------------------------------------------------------------------------

/// The smallest and the largest value of one axis in one scope, and what was not resolved.
#[derive(Default)]
struct Range {
    low: Option<Decimal>,
    low_line: i64,
    high: Option<Decimal>,
    high_line: i64,
    unresolved: i64,
    first_unresolved: i64,
}

impl Range {
    fn add(&mut self, value: &Decimal, line: i64) {
        // The first line that reached the value: a later line with the same value keeps it.
        let lower = match &self.low {
            None => true,
            Some(low) => value < low || (value == low && line < self.low_line),
        };
        if lower {
            self.low = Some(value.clone());
            self.low_line = line;
        }
        let higher = match &self.high {
            None => true,
            Some(high) => value > high || (value == high && line < self.high_line),
        };
        if higher {
            self.high = Some(value.clone());
            self.high_line = line;
        }
    }

    fn miss(&mut self, line: i64) {
        self.unresolved += 1;
        if self.first_unresolved == 0 || line < self.first_unresolved {
            self.first_unresolved = line;
        }
    }
}

/// One block of rows: the program, a work-offset group, a tool inside it.
struct Scope {
    kind: &'static str,
    place: String,
    ranges: BTreeMap<String, Range>,
}

impl Scope {
    fn new(kind: &'static str, place: String) -> Scope {
        Scope {
            kind,
            place,
            ranges: BTreeMap::new(),
        }
    }

    fn range(&mut self, axis: &str) -> &mut Range {
        self.ranges.entry(axis.to_string()).or_default()
    }

    fn empty(&self) -> bool {
        self.ranges.is_empty()
    }
}

/// A work-offset group and the tools that cut in it, in order of first use.
struct Group {
    code: Option<String>,
    scope: usize,
    label: String,
    /// Station -> the scope of the tool.
    tools: HashMap<String, usize>,
    order: Vec<String>,
    positions: bool,
    /// The work offset a shifted group is in (`G54`, or "No work offset").
    base: String,
}

fn before_line(label: &str) -> &str {
    label.split(" (line").next().unwrap_or(label)
}

// ---------------------------------------------------------------------------
// What the program could not tell us
// ---------------------------------------------------------------------------

/// Kind -> severity, in the order of the findings for one line.
const KINDS: [(&str, &str); 20] = [
    (data_entry::UNCLOSED, "warning"),
    ("machine-dependent", "warning"),
    ("expression", "warning"),
    ("distance-unknown", "warning"),
    ("diameter-unknown", "warning"),
    ("incremental-start", "warning"),
    ("called-program", "warning"),
    ("repeat", "warning"),
    ("frame", "warning"),
    ("unknown-code", "warning"),
    ("multi-pass", "warning"),
    ("cycle", "warning"),
    ("cycle-position", "warning"),
    ("arc", "warning"),
    ("polar", "warning"),
    ("rotary", "warning"),
    ("measured-position", "warning"),
    ("call", "warning"),
    ("data", "info"),
    ("selection", "info"),
];

fn kind_order(kind: &str) -> usize {
    KINDS
        .iter()
        .position(|(known, _)| *known == kind)
        .unwrap_or(KINDS.len())
}

fn severity_of(kind: &str) -> &'static str {
    KINDS
        .iter()
        .find(|(known, _)| *known == kind)
        .map_or("warning", |(_, severity)| severity)
}

/// The readings of a word the machine decides (`readings`, `angle`, `units` of the event).
struct ReadingsExtra {
    readings: Vec<Reading>,
    angle: bool,
    units: String,
}

/// The further members of a finding.
#[derive(Default)]
struct Extras {
    names: Option<String>,
    readings: Option<ReadingsExtra>,
}

struct Slot {
    kind: &'static str,
    line: i64,
    count: i64,
    detail: String,
    key: String,
    extras: Extras,
}

/// One finding per kind (and per code where the code is the news), counted.
#[derive(Default)]
struct Findings {
    slots: Vec<Slot>,
    found: HashMap<(&'static str, String), usize>,
}

impl Findings {
    fn add(&mut self, kind: &'static str, line: i64, detail: String, key: String, extras: Extras) {
        match self.found.get(&(kind, key.clone())) {
            None => {
                self.slots.push(Slot {
                    kind,
                    line,
                    count: 1,
                    detail,
                    key: key.clone(),
                    extras,
                });
                self.found.insert((kind, key), self.slots.len() - 1);
            }
            Some(at) => {
                let slot = &mut self.slots[*at];
                if line < slot.line {
                    // A held-back position is counted at the end of the walk.
                    slot.line = line;
                    slot.detail = detail;
                    if extras.names.is_some() {
                        slot.extras.names = extras.names;
                    }
                    if extras.readings.is_some() {
                        slot.extras.readings = extras.readings;
                    }
                }
                slot.count += 1;
            }
        }
    }

    fn out(&self) -> Vec<Json> {
        let mut rows: Vec<&Slot> = self.slots.iter().collect();
        rows.sort_by(|a, b| {
            (a.line, kind_order(a.kind), &a.key).cmp(&(b.line, kind_order(b.kind), &b.key))
        });
        rows.iter()
            .map(|slot| {
                let mut finding = Obj::new();
                finding.insert("line", Json::Int(slot.line));
                finding.insert("severity", Json::from(severity_of(slot.kind)));
                finding.insert("message", Json::from(message_of(slot)));
                finding.insert("reason", Json::from(slot.kind));
                Json::Obj(finding)
            })
            .collect()
    }
}

fn times(count: i64, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {}", one)
    } else {
        format!("{} {}", count, many)
    }
}

/// The sentence of one finding.
fn message_of(slot: &Slot) -> String {
    let (kind, count, detail) = (slot.kind, slot.count, slot.detail.as_str());
    match kind {
        data_entry::UNCLOSED => detail.to_string(),
        "machine-dependent" => {
            let readings = match &slot.extras.readings {
                Some(extra) => readings_text(&extra.readings, extra.angle, &extra.units),
                None => String::new(),
            };
            format!(
                "{}, first {}: the value depends on how the machine reads a number{}. Not \
                 resolved; choose a machine for this document to read them.",
                times(count, "word", "words"),
                detail,
                if readings.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", readings)
                }
            )
        }
        "expression" => format!(
            "{} written as a variable or an expression, first {}: not resolved.",
            times(count, "word", "words"),
            detail
        ),
        "distance-unknown" => format!(
            "{}, first {}, before the program says whether positions are absolute or \
             incremental: not resolved.",
            times(count, "word", "words"),
            detail
        ),
        "diameter-unknown" => format!(
            "{}, first {}, where it is not known whether X is a diameter or a radius \
             (an absolute-only diameter mode before the distance mode is known): not resolved.",
            times(count, "word", "words"),
            detail
        ),
        "call" => format!(
            "{}, first {}: the called program is not in this document, or gEdit does not follow \
             this call (a repeat, a jump into the program, a macro with arguments, a call inside \
             the called program), so where it leaves the tool is not known; the positions after \
             it are not resolved until a block writes them.",
            times(count, "subprogram call", "subprogram calls"),
            detail
        ),
        "measured-position" => format!(
            "{}, first {}, to a point counted from a measured position, not from the zero \
             point: not resolved, and the position after it is not known.",
            times(count, "move", "moves"),
            detail
        ),
        "incremental-start" => format!(
            "{}, first {}, move from a position the program does not state (the start, or \
             after a machine position, a cycle, a frame or a value that was not resolved): \
             not resolved.",
            times(count, "incremental word", "incremental words"),
            detail
        ),
        "called-program" => format!(
            "{}, first {}, in {} before it states the axis: a called program moves from \
             where the program that calls it left the tool, which the file does not say, so \
             they are not resolved.",
            times(count, "incremental word", "incremental words"),
            detail,
            slot.key
        ),
        "repeat" => format!(
            "{} with a repeat count, first {}: whether the control runs such a block more than \
             once is not known, so where the move ends is not resolved.",
            times(count, "straight move", "straight moves"),
            detail
        ),
        "frame" => format!(
            "{} inside the coordinate frame of {}: they are in that frame's coordinates, \
             not the program's, so they are not resolved.",
            times(count, "position", "positions"),
            detail
        ),
        "unknown-code" => format!(
            "{}: a code the code database does not know, in {}; the positions of those blocks \
             are not resolved, because the code may move them outside the program's frame.",
            detail,
            times(count, "block", "blocks")
        ),
        "multi-pass" => format!(
            "{}, {}: the control computes the passes of this cycle from its values; the \
             start point and the profile are in the ranges, the passes are not resolved.",
            detail,
            times(count, "block", "blocks")
        ),
        "cycle" if slot.key.starts_with(path::LEAVES_POSITION) => format!(
            "{}, run in {}: the tool leaves the position of this block in the working plane (a \
             radius, a row or a circle of holes, a text), which the extents do not compute; the \
             positions it reaches are not resolved.",
            detail,
            times(count, "block", "blocks")
        ),
        "cycle" => format!(
            "{}, run in {}: the positions this cycle works to are in its parameters, which \
             the extents do not compute; they are not resolved (its depth is not in the {} \
             range).",
            detail,
            times(count, "block", "blocks"),
            slot.extras
                .names
                .as_deref()
                .filter(|names| !names.is_empty())
                .unwrap_or("tool-axis")
        ),
        "cycle-position" if slot.key.starts_with(path::ENDS_ELSEWHERE) => format!(
            "{}, {}: the tool may end somewhere else than at the position written there, so where \
             it goes is not known and not resolved.",
            detail,
            times(count, "block", "blocks")
        ),
        "cycle-position" => format!(
            "{}, {}: its axis words are positions of the cycle it calls, not of the tool, so \
             they are not resolved.",
            detail,
            times(count, "block", "blocks")
        ),
        "arc" => format!(
            "{}, first {}, whose {}: the end points are in the ranges, the arc between them \
             is not resolved.",
            times(count, "arc", "arcs"),
            detail,
            if slot.key == path::TURNS_UNREAD {
                "number of turns (TURN) is a variable"
            } else if slot.key == path::COUNT_UNREAD {
                "number of turns or repeats gEdit cannot follow"
            } else {
                "centre or plane is not known"
            }
        ),
        "polar" => format!(
            "{}, first {}, that cannot be resolved from the pole (no pole, no radius or \
             angle to start from, or a value that was not resolved).",
            times(count, "polar move", "polar moves"),
            detail
        ),
        "rotary" => format!(
            "{}, first {}, written while {} stood turned (or at an angle that is not known) and \
             tool centre point control was off: they are positions of the machine's axes, not \
             of the workpiece, so they are not resolved.",
            times(count, "position", "positions"),
            detail,
            slot.extras
                .names
                .as_deref()
                .filter(|names| !names.is_empty())
                .unwrap_or("a rotary axis")
        ),
        "data" if slot.key.starts_with(path::MOVES_FIRST) => format!(
            "{}, {}: the move in the block runs before the zero points change, so its positions \
             count from the zero points above it; left out of the ranges.",
            detail,
            times(count, "block", "blocks")
        ),
        "data" => format!(
            "{}, {}: its axis words are values, not positions; left out of the ranges.",
            detail,
            times(count, "block", "blocks")
        ),
        "selection" => "The lines above the selection were not sent, so this run starts from the \
                        power-on state: a position or a mode set above it is not known here."
            .to_string(),
        _ => detail.to_string(),
    }
}

/// `IS-B: 1 mm; calculator: 1000 mm`, the readings of the presets, the default first.
fn readings_text(readings: &[Reading], angle: bool, units: &str) -> String {
    let unit = if angle {
        "\u{b0}".to_string()
    } else {
        format!(" {}", if units.is_empty() { "mm" } else { units })
    };
    let mut parts: Vec<String> = Vec::new();
    for reading in readings {
        let label = if reading.preset.is_empty() {
            &reading.label
        } else {
            &reading.preset
        };
        let shown = match &reading.value {
            Some(value) => {
                let number = Decimal::parse(value).unwrap_or_else(|| Decimal::from_int(0));
                format!("{}{}", text_of(&number, 6), unit)
            }
            None => "no value".to_string(),
        };
        parts.push(format!("{}: {}", label, shown));
    }
    parts.join("; ")
}

// ---------------------------------------------------------------------------
// The walk
// ---------------------------------------------------------------------------

/// The linear axes a block's turned rotary axes take out of the ranges: axis -> (turned,
/// unwritten).
type Tilt = BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)>;

/// A position held back until the walk shows whether an unwritten rotary axis is ever
/// written: (scopes, axis, value, line, the unwritten axes).
struct Held {
    scopes: Vec<usize>,
    axis: String,
    value: Decimal,
    line: i64,
    unwritten: BTreeSet<String>,
}

/// One machine position row.
struct MachineRow {
    json: Json,
}

struct Extents<'a> {
    walker: PathWalker<'a>,
    findings: Findings,
    /// Every scope there ever was; the program is the first.
    scopes: Vec<Scope>,
    groups: Vec<Group>,
    offset_codes: i64,
    machine_rows: Vec<MachineRow>,
    record: bool,
    diameter_set: bool,
    diameter_start: Option<Setting>,
    diameter_switches: Vec<(String, i64)>,
    tilt: Rc<Tilt>,
    tilts: HashMap<String, Rc<Tilt>>,
    held: Vec<Held>,
    tilt_missed: HashSet<(String, i64)>,
    /// The levels a block with a repeat count of 0 stored for the next hole, by address.
    stored_levels: Vec<(String, Decimal)>,
    linear_axes: Vec<String>,
    /// The tool word of each tool line, as written (`T010101`).
    tool_words: HashMap<i64, String>,
    drop_leading_zeros: bool,
    collapse_offset_digits: bool,
    /// Inside a called program the walk follows.
    following: bool,
}

/// What `Extents.tilt` is made of for a rotary axis state: `axis=state;` per axis.
fn state_key(state: &BTreeMap<String, modal::Rotary>) -> String {
    let mut key = String::new();
    for (axis, rotary) in state {
        key.push_str(axis);
        key.push('=');
        key.push_str(rotary.as_str());
        key.push(';');
    }
    key
}

impl<'a> Extents<'a> {
    fn new(
        context: &'a Json,
        cp: &'a CompiledProfile,
        entries: Rc<CodeEntries<'a>>,
    ) -> Extents<'a> {
        let walker = PathWalker::with_entries(context, cp, entries, true);
        let axes = &walker.tracker.axes;
        let linear_axes: Vec<String> = axes
            .order
            .iter()
            .filter(|axis| !axes.angular.contains(*axis))
            .cloned()
            .collect();
        let tool_list = walker.tracker.profile.get("toolList");
        Extents {
            findings: Findings::default(),
            scopes: vec![Scope::new("program", "Program".to_string())],
            groups: Vec::new(),
            offset_codes: 0,
            machine_rows: Vec::new(),
            record: false,
            diameter_set: false,
            diameter_start: None,
            diameter_switches: Vec::new(),
            tilt: Rc::new(BTreeMap::new()),
            tilts: HashMap::new(),
            held: Vec::new(),
            tilt_missed: HashSet::new(),
            stored_levels: Vec::new(),
            linear_axes,
            tool_words: HashMap::new(),
            drop_leading_zeros: tool_list.get("dropLeadingZeros").is_true(),
            collapse_offset_digits: tool_list.get("collapseOffsetDigits").is_true(),
            following: false,
            walker,
        }
    }

    // -- scopes ---------------------------------------------------------------

    fn new_scope(&mut self, kind: &'static str, place: String) -> usize {
        self.scopes.push(Scope::new(kind, place));
        self.scopes.len() - 1
    }

    fn new_group(&mut self, code: Option<String>, label: String) -> Group {
        let scope = self.new_scope("offset", label.clone());
        let base = before_line(&label).to_string();
        Group {
            code,
            scope,
            label,
            tools: HashMap::new(),
            order: Vec::new(),
            positions: false,
            base,
        }
    }

    /// The group in force (`Extents.group`), made when there is none: its place.
    fn group(&mut self) -> usize {
        if self.groups.is_empty() {
            let group = self.new_group(None, "No work offset".to_string());
            self.groups.push(group);
        }
        self.groups.len() - 1
    }

    /// A code of the `offset` group: a new group when it changes the offset.
    fn change_offset(&mut self, offset: &Offset) {
        let (code, line) = (offset.name.as_str(), offset.line);
        self.offset_codes += 1;
        if let Some(current) = self.groups.last() {
            let same = current.code.as_deref() == Some(code) && !offset.variable;
            if same && !(offset.values && current.positions) {
                return;
            }
            if !current.positions && self.scopes[current.scope].empty() {
                // Nothing was measured in the group it replaces: drop it.
                self.groups.pop();
            }
        }
        let group = self.new_group(Some(code.to_string()), format!("{} (line {})", code, line));
        self.groups.push(group);
    }

    /// NC-7: a code that shifts or sets the coordinate system: a group of its own, named
    /// after the work offset it is in (`G54 + G52 (line 8)`).
    fn shift_group(&mut self, code: &str, line: i64) {
        self.offset_codes += 1;
        let at = self.group();
        let current = &self.groups[at];
        let base = current.base.clone();
        let current_code = current.code.clone();
        if !current.positions && self.scopes[current.scope].empty() && current.code.is_some() {
            self.groups.pop();
        }
        let mut group =
            self.new_group(current_code, format!("{} + {} (line {})", base, code, line));
        group.base = base;
        self.groups.push(group);
    }

    fn tool_scope(&mut self) -> Option<usize> {
        let tool = self.walker.tracker.interp.tool()?.clone();
        let station = if tool.station.is_empty() {
            // A variable for a number: no two such changes are known to load the same tool.
            format!("{} (line {})", tool.written, tool.line)
        } else {
            tool.station.clone()
        };
        let at = self.group();
        if let Some(found) = self.groups[at].tools.get(&station) {
            return Some(*found);
        }
        let written = strip(if tool.written.is_empty() {
            &station
        } else {
            &tool.written
        })
        .to_string();
        let line = tool.line;
        // M13 review (NC-9): the tool as the tool list and the map name it, and the word as
        // written when that says more (`T1 (T010101, line 9)`).
        let named = if tool.station.is_empty() {
            &written
        } else {
            &tool.station
        };
        let mut label =
            script::tool_label(named, self.drop_leading_zeros, self.collapse_offset_digits);
        let word = self
            .tool_words
            .get(&line)
            .cloned()
            .unwrap_or_else(|| written.clone());
        if label.is_empty() {
            label = word.clone();
        }
        let place = if word == label {
            format!("{} (line {})", label, line)
        } else {
            format!("{} ({}, line {})", label, word, line)
        };
        let scope = self.new_scope("tool", place);
        let group = &mut self.groups[at];
        group.tools.insert(station.clone(), scope);
        group.order.push(station);
        Some(scope)
    }

    fn scopes_in_force(&mut self) -> Vec<usize> {
        let at = self.group();
        let mut out = vec![0, self.groups[at].scope];
        if let Some(tool) = self.tool_scope() {
            out.push(tool);
        }
        out
    }

    fn note(&mut self, axis: &str, value: &Decimal, line: i64) {
        if !self.record {
            return;
        }
        let tilt = Rc::clone(&self.tilt);
        if let Some((turned, unwritten)) = tilt.get(axis) {
            if !turned.is_empty() {
                if self.tilt_missed.insert((axis.to_string(), line)) {
                    let names = turned.iter().cloned().collect::<Vec<_>>().join(" and ");
                    let extras = Extras {
                        names: Some(names.clone()),
                        readings: None,
                    };
                    self.miss_axes(
                        &[axis.to_string()],
                        line,
                        "rotary",
                        format!("{} (line {})", axis, line),
                        names,
                        extras,
                    );
                }
                return;
            }
            if !unwritten.is_empty() {
                let at = self.group();
                self.groups[at].positions = true;
                let scopes = self.scopes_in_force();
                self.held.push(Held {
                    scopes,
                    axis: axis.to_string(),
                    value: value.clone(),
                    line,
                    unwritten: unwritten.clone(),
                });
                return;
            }
        }
        let at = self.group();
        self.groups[at].positions = true;
        for scope in self.scopes_in_force() {
            self.scopes[scope].range(axis).add(value, line);
        }
    }

    /// NC-10: a position written before a rotary axis that turns it was first written, to
    /// anything but zero, is not resolved after all; the others go into their ranges now.
    fn settle_held(&mut self) {
        let held = std::mem::take(&mut self.held);
        for item in held {
            let later = self
                .walker
                .rotary
                .known_later(item.unwritten.iter().map(String::as_str));
            if later.is_empty() {
                for scope in &item.scopes {
                    self.scopes[*scope]
                        .range(&item.axis)
                        .add(&item.value, item.line);
                }
                continue;
            }
            for scope in &item.scopes {
                self.scopes[*scope].range(&item.axis).miss(item.line);
            }
            let names = later.join(" and ");
            self.findings.add(
                "rotary",
                item.line,
                format!("{} (line {})", item.axis, item.line),
                names.clone(),
                Extras {
                    names: Some(names),
                    readings: None,
                },
            );
        }
    }

    /// NC-10: the rotary axes after this block, and the linear axes they take out of the
    /// ranges while tool centre point control is off and no frame is open.
    fn track_rotary(&mut self, step: &Step<'a>, line: i64) {
        let turn = self.walker.turn(step, line);
        if turn.resolved {
            self.tilt = Rc::new(BTreeMap::new());
            return;
        }
        let key = format!(
            "{}|{}",
            state_key(&turn.before),
            state_key(&self.walker.rotary.state)
        );
        let found = match self.tilts.get(&key) {
            Some(found) => Rc::clone(found),
            None => {
                let mut found: Tilt = BTreeMap::new();
                for axis in &self.linear_axes {
                    let (turned, unwritten) = self.walker.blocking(axis, &turn);
                    if !turned.is_empty() || !unwritten.is_empty() {
                        found.insert(axis.clone(), (turned, unwritten));
                    }
                }
                let found = Rc::new(found);
                self.tilts.insert(key, Rc::clone(&found));
                found
            }
        };
        self.tilt = found;
    }

    /// One thing that left a position of each of `axes` not resolved: one finding.
    fn miss_axes(
        &mut self,
        axes: &[String],
        line: i64,
        kind: &'static str,
        detail: String,
        key: String,
        extras: Extras,
    ) {
        if !self.record {
            return;
        }
        let axes: Vec<&String> = axes
            .iter()
            .filter(|axis| self.walker.tracker.axes.known.contains(*axis))
            .collect();
        if !axes.is_empty() {
            let at = self.group();
            self.groups[at].positions = true;
            for scope in self.scopes_in_force() {
                for axis in &axes {
                    self.scopes[scope].range(axis).miss(line);
                }
            }
        }
        self.findings.add(kind, line, detail, key, extras);
    }

    /// The tracker's events of one line, in its order: a point reached goes into the
    /// ranges, a position not known is counted with its finding.
    fn replay(&mut self, events: &[&Event]) {
        for event in events {
            match event {
                Event::Reach(reach) => self.note(&reach.axis, &reach.value, reach.line),
                Event::Unknown(unknown) => {
                    let mut extras = Extras::default();
                    if unknown.kind == "machine-dependent" {
                        extras.readings = Some(match &unknown.extra {
                            Some(Extra::Readings {
                                readings,
                                angle,
                                units,
                            }) => ReadingsExtra {
                                readings: readings.clone(),
                                angle: *angle,
                                units: units.clone(),
                            },
                            _ => ReadingsExtra {
                                readings: Vec::new(),
                                angle: false,
                                units: String::new(),
                            },
                        });
                    } else if let Some(Extra::Names(names)) = &unknown.extra {
                        extras.names = Some(names.clone());
                    }
                    self.miss_axes(
                        &unknown.axes,
                        unknown.line,
                        unknown.kind,
                        unknown.detail.clone(),
                        unknown.key.clone(),
                        extras,
                    );
                }
            }
        }
    }

    // -- one line -------------------------------------------------------------

    /// One line of the program; a hole pattern as its holes ([`PathWalker::pattern`]).
    fn line(
        &mut self,
        text: &str,
        number: i64,
        state: Option<LineState>,
        record: bool,
    ) -> LineState {
        let Some(pattern) = self.walker.pattern(text, state) else {
            return self.block_line(text, number, state, record);
        };
        let mut state = state.unwrap_or_default();
        for line in &pattern.lines {
            state = self.block_line(line, number, Some(state), record);
        }
        if !pattern.ordered {
            self.walker.lose_position(number);
        }
        state
    }

    fn block_line(
        &mut self,
        text: &str,
        number: i64,
        state: Option<LineState>,
        record: bool,
    ) -> LineState {
        if record && !self.diameter_set {
            // The mode the run starts in: before its first line, which may switch it.
            self.diameter_set = true;
            self.diameter_start = self.walker.tracker.interp.diameter().cloned();
        }
        let walked = self.walker.line(text, number, state, record);
        let step = &walked.step;
        if let Some((_, word)) = self.walker.tool_named(step, number) {
            self.tool_words.insert(number, word);
        }
        self.record = record;
        self.block(step, number, &walked.holes, &walked.offsets);
        if record && !self.following {
            self.after_call(step, number, text, state);
        } else if !record {
            // A call on a line above the selection is not followed, so the called program may
            // have moved the tool anywhere: every axis is not known, as after a call the run
            // does not follow.
            self.walker.call(step, number, false);
        }
        walked.state
    }

    // -- subprogram calls -----------------------------------------------------

    /// A block that calls a program: a call the walker follows is walked right here from
    /// where the caller stands, and the caller goes on from where it ends; any other call
    /// is a finding, with the block as `text` has it (Brother leaves the axis words of `M98`
    /// out of the step). `state` is the tokenizer's before the line.
    fn after_call(&mut self, step: &Step<'a>, number: i64, text: &str, state: Option<LineState>) {
        match self.walker.call(step, number, true) {
            Call::None => {}
            Call::Follow(body) => {
                self.following = true;
                let mut state: Option<LineState> = None;
                for (line, text) in body {
                    state = Some(self.line(&text, line, state, true));
                }
                self.following = false;
            }
            Call::Lost(call) => {
                let (tokens, _) = lex::tokenize_line(text, self.walker.tracker.cp, state);
                let joined: String = tokens
                    .iter()
                    .filter(|t| t.kind != Kind::Comment)
                    .map(|t| t.text.as_str())
                    .collect();
                let written = squeeze(&joined);
                let shown = if written.is_empty() { call } else { written };
                self.findings.add(
                    "call",
                    number,
                    format!("{} (line {})", shown, number),
                    String::new(),
                    Extras::default(),
                );
            }
        }
    }

    fn block(&mut self, step: &Step<'a>, line: i64, holes: &[Hole], offsets: &[Offset]) {
        let moves = &step.moves;
        for (entry, code, _) in &step.entries {
            let diameter = self.walker.tracker.entries.of(entry).sets.text("diameter");
            if matches!(diameter, Some("on" | "off" | "absolute-only")) && self.record {
                self.diameter_switches.push((code.clone(), line));
            }
        }

        // Work offsets come first: the block's own positions are in the new offset.
        for offset in offsets {
            self.change_offset(offset);
        }
        for (entry, code, _) in &step.entries {
            if entry.get("group").as_str() != Some("offset")
                && entry.get("shift").is_true()
                && self.record
                && (!moves.is_empty() || bare(&step.tokens, &step.entries))
            {
                self.shift_group(code, line);
            }
        }

        if moves.is_empty()
            && step.calls.is_empty()
            && step.entries.is_empty()
            && step.events.is_empty()
        {
            // A block that writes only the taper of the pass in force (`R-1.`) runs the pass
            // again, and its taper start is an event of its own.
            return;
        }
        if !self.walker.rotary.rotary.is_empty() {
            self.track_rotary(step, line);
        }
        // Positions under `G15 H0` are the machine's, like those of a code that says so
        // (`G16 H0`, `G53`): the tracker calls them a frame.
        let system = if matches!(step.kind, "machine" | "frame") {
            self.walker.tracker.interp.machine_system().cloned()
        } else {
            None
        };
        let measured = step
            .entries
            .iter()
            .find(|(entry, _, _)| self.walker.tracker.entries.of(entry).measured_point)
            .filter(|_| step.kind == "machine" && system.is_none());
        if let Some((_, code, _)) = measured {
            // No position of the machine: the words count from the measured point.
            let axes: Vec<String> = step.moves.iter().map(|(axis, _)| axis.clone()).collect();
            if !axes.is_empty() {
                self.miss_axes(
                    &axes,
                    line,
                    "measured-position",
                    format!("{} (line {})", code, line),
                    code.clone(),
                    Extras::default(),
                );
            }
        } else if step.kind == "machine" || system.is_some() {
            let entries: Vec<&'a Json> = step.entries.iter().map(|(e, _, _)| *e).collect();
            self.machine_block(step, &entries, system.as_ref(), line);
        }
        let shown = |event: &&Event| {
            !(system.is_some() && matches!(event, Event::Unknown(u) if u.kind == "frame"))
        };
        if !holes.is_empty() {
            let events: Vec<&Event> = step
                .events
                .iter()
                .filter(|e| !hole_event(e))
                .filter(shown)
                .collect();
            self.replay(&events);
            self.note_holes(step, holes);
            return;
        }
        let events: Vec<&Event> = step.events.iter().filter(shown).collect();
        self.replay(&events);
        self.note_cycle_levels(step, line);
    }

    /// The levels a cycle without a description of its moves writes beside its depth. The tool
    /// goes there too, and in a back boring cycle that is the deepest point (Fanuc 30i-B,
    /// B-64484EN-2, p. 79: `G87` goes to point R below the part and bores up to Z).
    fn note_cycle_levels(&mut self, step: &Step<'a>, line: i64) {
        let tracker = &mut self.walker.tracker;
        if tracker.interp.active_cycle().is_none() {
            self.stored_levels.clear();
        }
        if step.cycle.is_none()
            || step.kind != "move"
            || !step.unknown_codes.is_empty()
            || modal::machine_type_of(tracker.profile) == "lathe"
            || tracker.interp.distance() != "absolute"
            || tracker.interp.plane() != "XY"
        {
            return;
        }
        let entry = tracker
            .interp
            .active_cycle()
            .and_then(|code| tracker.interp.entry(code));
        let entry = match entry {
            Some(entry) if tracker.entries.of(entry).sets.text("cycle") == Some("start") => entry,
            _ => return,
        };
        let read = tracker.entries.of(entry);
        // A repeat count of 0 stores the cycle: its levels are reached by the next hole.
        let idle = read
            .repeat
            .and_then(|address| step.word(&address.to_uppercase()))
            .and_then(|word| word.value.as_ref())
            .is_some_and(|count| lex::decimal_of(count).is_zero());
        let units = step.units.clone().unwrap_or_default();
        let levels: Vec<String> = read
            .params()
            .filter(|p| modal::position_of(p) == Some("tool-axis"))
            .filter_map(|p| p.get("address").as_str().map(str::to_uppercase))
            .collect();
        let mut found = Vec::new();
        for token in &step.tokens {
            let address = token.address.as_deref().unwrap_or("").to_uppercase();
            if token.kind == Kind::Word && (levels.contains(&address) || (idle && address == "Z")) {
                let (value, _) = tracker.value(token, &units, &[entry], None, &step.tokens);
                self.stored_levels.retain(|(known, _)| *known != address);
                found.extend(value.map(|value| (address, value)));
            }
        }
        if idle {
            self.stored_levels.extend(found);
            return;
        }
        found.append(&mut self.stored_levels);
        for (_, value) in found {
            self.note("Z", &value, line);
        }
    }

    /// Every point the holes of a block reach: each hole's position at its start level, the
    /// end of every move and where it ends; in the block's units, as the expansion writes
    /// them, converted to the report's.
    fn note_holes(&mut self, step: &Step<'a>, holes: &[Hole]) {
        let in_units = |units: &str| units == "mm" || units == "inch";
        let mut units: String = step.units.clone().unwrap_or_default();
        if !in_units(&units) {
            units = self.walker.tracker.interp.units().value.clone();
        }
        if !in_units(&units) {
            units = "mm".to_string();
        }
        let report = match self.walker.tracker.report_units.as_deref() {
            Some(report) if in_units(report) => report.to_string(),
            _ => units.clone(),
        };
        for hole in holes {
            let mut points: Vec<(String, Decimal)> = hole
                .position
                .iter()
                .map(|(axis, value)| (axis.to_string(), value.clone()))
                .collect();
            points.push(("Z".to_string(), hole.start.clone()));
            for step_move in &hole.moves {
                points.extend(
                    step_move
                        .to
                        .iter()
                        .map(|(axis, value)| (axis.to_string(), value.clone())),
                );
            }
            points.extend(
                hole.end
                    .iter()
                    .map(|(axis, value)| (axis.to_string(), value.clone())),
            );
            for (axis, value) in points {
                if !self.walker.tracker.axes.known.contains(&axis) {
                    continue;
                }
                let value = if units != report {
                    if units == "inch" {
                        d28(&value, &path::inch(), '*')
                    } else {
                        d28(&value, &path::inch(), '/')
                    }
                } else {
                    value
                };
                self.note(&axis, &value, hole.line);
            }
        }
    }

    /// A machine position: rows of its own (the tracker has forgotten the axes it moved).
    fn machine_block(
        &mut self,
        step: &Step<'a>,
        entries: &[&'a Json],
        system: Option<&CodeAt>,
        line: i64,
    ) {
        let code = match system {
            // With the number that makes it the machine's (`G15 H0`, `G16 H0`).
            Some(at) => self.walker.tracker.interp.machine_system_name(at),
            None => step
                .entries
                .iter()
                .find(|(e, _, _)| modal::axis_words_of(e) == Some("machine"))
                .map(|(_, code, _)| code.clone())
                .unwrap_or_default(),
        };
        let place = format!("{} (line {})", code, line);
        let units = step.units.clone().unwrap_or_default();
        for (axis, at) in &step.moves {
            if !self.record {
                continue;
            }
            let token: &Token = &step.tokens[*at];
            let address: String = match token.value_text.as_deref() {
                Some(value) if !value.is_empty() => {
                    let keep = token.text.chars().count() - value.chars().count();
                    token.text.chars().take(keep).collect()
                }
                _ => token.text.clone(),
            };
            let (value, _) = self
                .walker
                .tracker
                .value(token, &units, entries, None, &step.tokens);
            let shown = strip(&address).trim_end_matches('=').to_string();
            let mut row = Obj::new();
            row.insert("where", Json::from(place.as_str()));
            row.insert("scope", Json::from("machine"));
            row.insert(
                "axis",
                Json::from(if shown.is_empty() {
                    axis.as_str()
                } else {
                    shown.as_str()
                }),
            );
            row.insert("axisId", Json::from(axis.as_str()));
            let text = value.as_ref().map(|value| self.fmt(axis, value));
            row.insert("min", Json::from(text.clone().unwrap_or_default()));
            row.insert(
                "minLine",
                if value.is_some() {
                    Json::Int(line)
                } else {
                    Json::from("")
                },
            );
            row.insert("max", Json::from(text.unwrap_or_default()));
            row.insert(
                "maxLine",
                if value.is_some() {
                    Json::Int(line)
                } else {
                    Json::from("")
                },
            );
            row.insert("unresolved", Json::Int(i64::from(value.is_none())));
            row.insert("line", Json::Int(line));
            self.machine_rows.push(MachineRow {
                json: Json::Obj(row),
            });
        }
    }

    // -- output ---------------------------------------------------------------

    fn fmt(&self, axis: &str, value: &Decimal) -> String {
        if self.walker.tracker.axes.angular.contains(axis) {
            return text_of(value, DECIMALS_ANGLE);
        }
        let places = match self.walker.tracker.report_units.as_deref() {
            Some("inch") => DECIMALS_INCH,
            _ => DECIMALS_MM,
        };
        text_of(value, places)
    }

    fn rows_of(&self, scope: usize, place: Option<&str>) -> Vec<Json> {
        let scope = &self.scopes[scope];
        let place = place.unwrap_or(&scope.place);
        let mut out = Vec::new();
        for axis in &self.walker.tracker.axes.order {
            let r = match scope.ranges.get(axis) {
                Some(r) => r,
                None => continue,
            };
            let mut row = Obj::new();
            row.insert("where", Json::from(place));
            row.insert("scope", Json::from(scope.kind));
            row.insert("axis", Json::from(self.walker.tracker.axes.label(axis)));
            row.insert("axisId", Json::from(axis.as_str()));
            match (&r.low, &r.high) {
                (Some(low), Some(high)) => {
                    row.insert("min", Json::from(self.fmt(axis, low)));
                    row.insert("minLine", Json::Int(r.low_line));
                    row.insert("max", Json::from(self.fmt(axis, high)));
                    row.insert("maxLine", Json::Int(r.high_line));
                }
                _ => {
                    row.insert("min", Json::from(""));
                    row.insert("minLine", Json::from(""));
                    row.insert("max", Json::from(""));
                    row.insert("maxLine", Json::from(""));
                }
            }
            row.insert("unresolved", Json::Int(r.unresolved));
            row.insert(
                "line",
                Json::Int(if r.low.is_some() {
                    r.high_line
                } else {
                    r.first_unresolved
                }),
            );
            out.push(Json::Obj(row));
        }
        out
    }

    fn rows(&mut self) -> Vec<Json> {
        self.settle_held();
        let mut out = self.rows_of(0, None);
        let with_offsets = self.offset_codes > 0;
        for group in &self.groups {
            if self.scopes[group.scope].empty() {
                continue;
            }
            if with_offsets {
                out.extend(self.rows_of(group.scope, None));
            }
            for station in &group.order {
                let scope = group.tools[station];
                if self.scopes[scope].empty() {
                    continue;
                }
                if with_offsets {
                    let place = format!(
                        "{}, {}",
                        before_line(&group.label),
                        self.scopes[scope].place
                    );
                    out.extend(self.rows_of(scope, Some(&place)));
                } else {
                    out.extend(self.rows_of(scope, None));
                }
            }
        }
        out.extend(self.machine_rows.iter().map(|row| row.json.clone()));
        out
    }

    fn message(&mut self) -> String {
        self.settle_held();
        let mut parts: Vec<String> = Vec::new();
        let machine = &self.walker.tracker.machine;
        match machine.get("name").as_str() {
            Some(_) if !machine.get("id").is_null() => {
                parts.push(format!("Machine {}.", py_repr(machine.get("name"))));
            }
            _ => parts.push(
                "No machine: readings assumed from the profile defaults, and a word whose \
                 reading depends on the machine is not resolved."
                    .to_string(),
            ),
        }
        if self.walker.tracker.axes.lathe_column {
            parts.push(self.diameter_text());
        }
        if self.walker.tracker.units_switched {
            parts.push(format!(
                "The program switches units; every length is given in {}.",
                self.walker.tracker.report_units.as_deref().unwrap_or("mm")
            ));
        }
        if self.scopes[0].empty() && self.machine_rows.is_empty() {
            parts.push("No positions found.".to_string());
        } else {
            let missed: i64 = self.scopes[0].ranges.values().map(|r| r.unresolved).sum();
            if missed != 0 {
                parts.push(format!(
                    "{} not resolved; the findings say why.",
                    times(missed, "position", "positions")
                ));
            }
        }
        parts.join(" ")
    }

    fn diameter_text(&self) -> String {
        let start = self.diameter_start.as_ref();
        let mode = start.map(|s| s.value.as_str());
        let source = match start {
            Some(start) if !start.assumed && start.line != 0 => format!("line {}", start.line),
            _ => match start.and_then(|s| s.from.as_deref()) {
                Some("machine") => "the machine".to_string(),
                Some("detected") => "detected in the program".to_string(),
                _ => "assumed from the profile".to_string(),
            },
        };
        let mut text = match mode {
            Some("on") => format!("X is a diameter: diameter programming is on ({}).", source),
            Some("off") => format!(
                "X is shown as a diameter: diameter programming is off at the start ({}), so \
                 a radius value counts double.",
                source
            ),
            Some("absolute-only") => format!(
                "X is shown as a diameter: X is a diameter while positions are absolute and a \
                 radius while they are incremental ({}); a radius value counts double.",
                source
            ),
            _ => {
                "X is shown as a diameter; the diameter mode is not known at the start.".to_string()
            }
        };
        if !self.diameter_switches.is_empty() {
            let shown: Vec<String> = self
                .diameter_switches
                .iter()
                .take(5)
                .map(|(code, line)| format!("{} (line {})", code, line))
                .collect();
            let more = self.diameter_switches.len() as i64 - 5;
            text.push_str(&format!(
                " The program switches it: {}{}; a radius value counts double.",
                shown.join(", "),
                if more > 0 {
                    format!(" and {} more", more)
                } else {
                    String::new()
                }
            ));
        }
        text
    }
}

/// A block that writes no value besides its codes (`TRANS` alone: a reset).
fn bare(tokens: &[Token], entries: &[(&Json, String, Kind)]) -> bool {
    let values = tokens
        .iter()
        .filter(|t| t.kind == Kind::Word && !t.value_text.as_deref().unwrap_or("").is_empty())
        .count();
    let codes = entries
        .iter()
        .filter(|(_, _, kind)| *kind == Kind::Word)
        .count();
    values <= codes
}

// ---------------------------------------------------------------------------
// The command
// ---------------------------------------------------------------------------

/// Runs the command over `lines` with the script context `context`.
pub fn run(context: &Json, lines: &[String]) -> Outcome {
    let setup = match run::prepare(TITLE, context, lines, |_, _, _| Ok(())) {
        Ok(setup) => setup,
        Err(outcome) => return outcome,
    };
    let scope = &setup.scope;
    let (first, above) = (scope.first, &scope.preceding);

    let mut walk = Extents::new(context, &setup.cp, Rc::clone(&setup.codes));
    let mut state: Option<LineState> = None;
    // The programs of the scope, for the calls the walk follows.
    let trailing = lines.len() > 1 && lines[lines.len() - 1].is_empty();
    let body: &[String] = if trailing {
        &lines[..lines.len() - 1]
    } else {
        lines
    };
    walk.walker.read_programs(body, first);
    for (index, line) in above.iter().enumerate() {
        let number = first - above.len() as i64 + index as i64;
        state = Some(walk.line(line, number, state, false));
    }
    if scope.unprimed() {
        walk.findings.add(
            "selection",
            first,
            String::new(),
            String::new(),
            Extras::default(),
        );
    }
    for open in &setup.unclosed_data().inside {
        walk.findings.add(
            data_entry::UNCLOSED,
            open.line,
            open.warning("counted"),
            open.line.to_string(),
            Extras::default(),
        );
    }
    // A trailing newline leaves one empty element that is not a line of the program.
    for (index, line) in body.iter().enumerate() {
        state = Some(walk.line(line, first + index as i64, state, true));
    }
    walk.settle_held();

    let columns: Vec<Json> = COLUMNS
        .iter()
        .map(|(key, label)| {
            let mut column = Obj::new();
            column.insert("key", Json::from(*key));
            column.insert("label", Json::from(*label));
            Json::Obj(column)
        })
        .collect();
    let rows = walk.rows();
    let message = walk.message();
    let findings = walk.findings.out();
    Outcome::ok(&script::report(
        TITLE,
        &columns,
        &rows,
        Some(&message),
        Some(&findings),
    ))
}
