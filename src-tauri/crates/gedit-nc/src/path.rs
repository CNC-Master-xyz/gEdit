//! The path tracker: where the tool is before and after every block (`_nc_path.py`).
//!
//! A [`PathTracker`] walks a program line by line, one [`PathTracker::line`] call per line
//! (the lines above a selection first, with `record` false), and answers a [`Step`] for
//! each: the codes the line writes, how each axis word was read, the positions before and
//! after, the arc or polar move of the block, and every point reached or left not known
//! ([`Event`]). The rules and their reasons are stated in `_nc_path.py`; this file follows
//! it function by function and names the Python function where the two could drift.
//!
//! What differs in shape, not in meaning:
//!
//! * A Python token is an object and is found again by identity. Here a token is its place
//!   in [`Step::tokens`]: [`Step::moves`], [`Step::words`], [`Step::calls`],
//!   [`WordRead::token`] and [`Step::code_ids`] hold places.
//! * A database entry is a `&Json` into the context's `codes`; two entries are the same
//!   entry when they are the same address ([`std::ptr::eq`]).
//! * The modal state is read through the interpreter's accessors
//!   ([`PathTracker::interp`]), not through a copied `state` dictionary.
//! * A dictionary whose order matters is an [`OrdMap`]; a `frozenset` of axes is a sorted
//!   set behind an `Rc`, so a step shares it with the tracker.
//! * `PathTracker.value` reads the tokens of the step in hand to tell the block of a
//!   two-block cycle; [`PathTracker::value`] takes them as an argument.
//! * `_nc_geom` and `_nc_cycles` hang their own state on the tracker object. Here they keep
//!   it in [`PathTracker::ext`] ([`PathTracker::take_ext`], [`PathTracker::put_ext`]) or
//!   beside the tracker.

use std::any::Any;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::code_entry::{ArcCountKind, CodeEntries};
use crate::decimal::{Context, Decimal, Rounding};
use crate::json::{float_repr, Json};
use crate::lex::{self, CompiledProfile, Kind, LineState, NumericLiteral, Token};
use crate::machine::{self, Reading};
use crate::mid_skip;
use crate::modal::{self, ModalInterpreter};
use crate::re::Regex;
use crate::unread;

// ---------------------------------------------------------------------------
// The geometry vocabulary
// ---------------------------------------------------------------------------

/// The arc centre words by the axis they offset.
pub const CENTRE_AXIS: [(&str, &str); 3] = [("I", "X"), ("J", "Y"), ("K", "Z")];
/// The words that give an arc by its radius.
pub const RADIUS_WORDS: [&str; 2] = ["R", "CR"];
/// Klartext's polar words: the radius and the angle about the pole.
pub const POLAR_RADIUS: &str = "PR";
pub const POLAR_ANGLE: &str = "PA";
/// Arcs the tracker cannot compute: tangential ones and one through a point.
pub const UNRESOLVED_ARCS: [&str; 3] = ["CT", "CTP", "CIP"];
/// Sinumerik's number of extra full turns of a helix.
pub const TURNS_WORD: &str = "TURN";
/// The key of an arc that is not computed because its number of turns is a variable.
pub const TURNS_UNREAD: &str = "turns";
/// The `key` of an unknown `arc` whose number of turns or repeats ([`CodeEntry::arc_count`],
/// or a word the arc code does not describe) gEdit cannot follow.
pub const COUNT_UNREAD: &str = "count";
/// The beginning of the `key` of an unknown `cycle` whose tool leaves the position of its block
/// in the working plane: a circular pocket, a row or a circle of holes, a text.
pub const LEAVES_POSITION: &str = "reach:";
/// The beginning of the `key` of an unknown `data` whose words are the target of a move before the
/// change ([`modal::moves_first`]).
pub const MOVES_FIRST: &str = "first:";
/// The beginning of the `key` of an unknown `cycle-position` of a block that may end somewhere
/// else than at the position it writes (`mayStopShort`: Fanuc `G37`, `G45`).
pub const ENDS_ELSEWHERE: &str = "ends:";

/// In front of the key of an `unknown-code` event: the database describes the code, and gEdit does
/// not read what it does to the positions (`effectUnread`).
pub const EFFECT_UNREAD: &str = "unread:";

/// The probing cycles that go back to the position they write (TNC 640, cycles, 892905-18, p.
/// 736-737; `G55` is cycle 0 in DIN/ISO).
pub const GOES_BACK: [&str; 3] = ["TCH PROBE 0", "TCH PROBE 1", "G55"];
/// The words that count the turns of an arc or its repeats on the controls of the Fanuc
/// family, where the arc code does not describe them (Fanuc spiral and conical
/// interpolation: `L` revolutions, `Q` change of the radius per revolution).
const COUNT_WORDS: [&str; 3] = ["L", "P", "Q"];
/// Sinumerik's opening angle of an arc.
pub const ANGLE_WORD: &str = "AR";
/// Sinumerik's value functions.
pub const VALUE_FUNCTIONS: [(&str, &str); 2] = [("AC", "absolute"), ("IC", "incremental")];
/// A plane -> its first and second axis.
pub const PLANE_AXES: [(&str, (&str, &str)); 3] =
    [("XY", ("X", "Y")), ("ZX", ("Z", "X")), ("YZ", ("Y", "Z"))];
/// A plane -> the axis normal to it.
pub const PLANE_NORMAL: [(&str, &str); 3] = [("XY", "Z"), ("ZX", "Y"), ("YZ", "X")];
/// The highest repeat count of a cycle block walked as holes.
pub const MAX_REPEAT: i64 = 9999;
/// Decimals a computed coordinate is carried with.
pub const COMPUTED: i64 = 6;
/// Why a position is not known: the `kind` of an [`Unknown`].
pub const UNKNOWN_KINDS: [&str; 15] = [
    "machine-dependent",
    "expression",
    "distance-unknown",
    "diameter-unknown",
    "incremental-start",
    "called-program",
    "frame",
    "unknown-code",
    "multi-pass",
    "cycle",
    "cycle-position",
    "arc",
    "polar",
    "data",
    "repeat",
];
/// What [`Step::flow`] reports.
pub const FLOW_EVENTS: [&str; 3] = ["modal", "reentry", "target"];
/// The values of `CodeEntry.flow`.
pub const FLOWS: [&str; 8] = [
    "jump",
    "label",
    "branch",
    "else",
    "branch-end",
    "loop",
    "loop-end",
    "repeat",
];
/// What [`Step::kind`] may be.
pub const STEP_KINDS: [&str; 8] = [
    "none",
    "move",
    "machine",
    "multi-pass",
    "data",
    "pole",
    "frame",
    "unknown-code",
];
/// The plane codes of a turning database under which its moves are in the turning plane.
pub const TURNING_PLANE_CODES: [&str; 1] = ["G18"];
/// The parameter units of a value that is no coordinate.
pub const NOT_A_COORDINATE: [&str; 4] = ["dwell", "count", "increment", "angle"];

/// The axis an arc centre word offsets (`CENTRE_AXIS.get`).
pub fn centre_axis(word: &str) -> Option<&'static str> {
    CENTRE_AXIS
        .iter()
        .find(|(name, _)| *name == word)
        .map(|(_, axis)| *axis)
}

/// The basic axis an axis runs along beside it (U, V and W), or `None`.
pub fn parallel_axis(axis: &str) -> Option<&'static str> {
    match axis {
        "U" => Some("X"),
        "V" => Some("Y"),
        "W" => Some("Z"),
        _ => None,
    }
}

/// The two axes of a plane (`PLANE_AXES.get`).
pub fn plane_axes(plane: &str) -> Option<(&'static str, &'static str)> {
    PLANE_AXES
        .iter()
        .find(|(name, _)| *name == plane)
        .map(|(_, pair)| *pair)
}

/// The axis normal to a plane (`PLANE_NORMAL.get`).
pub fn plane_normal(plane: &str) -> Option<&'static str> {
    PLANE_NORMAL
        .iter()
        .find(|(name, _)| *name == plane)
        .map(|(_, axis)| *axis)
}

fn value_function(name: &str) -> Option<&'static str> {
    VALUE_FUNCTIONS
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, mode)| *mode)
}

/// How far an arc's radius may fall short of half its chord (`CHORD_SLACK`).
pub fn chord_slack() -> Decimal {
    Decimal::parse("0.002").expect("a number")
}

/// One inch in millimetres, exactly (`INCH`).
pub fn inch() -> Decimal {
    Decimal::parse("25.4").expect("a number")
}

// ---------------------------------------------------------------------------
// Decimal arithmetic in Python's contexts
// ---------------------------------------------------------------------------

const D28: Context = Context::DEFAULT;

fn c34() -> Context {
    Context::new(34, Rounding::HalfEven)
}

fn int(value: i64) -> Decimal {
    Decimal::from_int(value)
}

fn add(a: &Decimal, b: &Decimal) -> Decimal {
    a.add(b, D28)
}

fn sub(a: &Decimal, b: &Decimal) -> Decimal {
    a.sub(b, D28)
}

fn mul(a: &Decimal, b: &Decimal) -> Decimal {
    a.mul(b, D28)
}

fn div(a: &Decimal, b: &Decimal) -> Decimal {
    a.div(b, D28).unwrap_or_else(Decimal::zero)
}

/// `-value` in a context: a zero loses its sign, the result is rounded.
fn neg_in(value: &Decimal, ctx: Context) -> Decimal {
    let turned = if value.is_zero() {
        value.abs()
    } else {
        value.neg()
    };
    turned.mul(&int(1), ctx)
}

// ---------------------------------------------------------------------------
// A dictionary that keeps the order its keys were first written in
// ---------------------------------------------------------------------------

/// A small dictionary by text key, in insertion order (a Python `dict`).
#[derive(Clone, Debug, PartialEq)]
pub struct OrdMap<V> {
    entries: Vec<(String, V)>,
}

impl<V> Default for OrdMap<V> {
    fn default() -> OrdMap<V> {
        OrdMap {
            entries: Vec::new(),
        }
    }
}

impl<V> OrdMap<V> {
    pub fn new() -> OrdMap<V> {
        OrdMap::default()
    }

    pub fn get(&self, key: &str) -> Option<&V> {
        self.entries
            .iter()
            .find(|(known, _)| known == key)
            .map(|(_, value)| value)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.entries.iter().any(|(known, _)| known == key)
    }

    /// `map[key] = value`: a known key keeps its place.
    pub fn insert(&mut self, key: &str, value: V) {
        match self.entries.iter_mut().find(|(known, _)| known == key) {
            Some(slot) => slot.1 = value,
            None => self.entries.push((key.to_string(), value)),
        }
    }

    /// `map.pop(key, None)`.
    pub fn remove(&mut self, key: &str) -> Option<V> {
        let at = self.entries.iter().position(|(known, _)| known == key)?;
        Some(self.entries.remove(at).1)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.entries
            .iter()
            .map(|(key, value)| (key.as_str(), value))
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(key, _)| key.as_str())
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.entries.iter_mut().map(|(_, value)| value)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Axis -> column value, or `None` while the axis is not known.
pub type Positions = OrdMap<Option<Decimal>>;
/// A set of axes (and `pole`), shared between the tracker and its steps.
pub type AxisSet = Rc<BTreeSet<String>>;

/// `positions.get(axis)`: the value, `None` for an axis not known or not there.
pub fn position<'p>(positions: &'p Positions, axis: &str) -> Option<&'p Decimal> {
    positions.get(axis).and_then(Option::as_ref)
}

fn same_pole(a: &OrdMap<Decimal>, b: &OrdMap<Decimal>) -> bool {
    a.len() == b.len() && a.iter().all(|(axis, value)| b.get(axis) == Some(value))
}

// ---------------------------------------------------------------------------
// Data types
// ---------------------------------------------------------------------------

/// Further members of an [`Unknown`] (the finding the extents write from it).
#[derive(Clone, Debug, PartialEq)]
pub enum Extra {
    /// A word whose reading depends on the machine: what each preset makes of it.
    Readings {
        readings: Vec<Reading>,
        angle: bool,
        units: String,
    },
    /// The axes of a cycle's miss as the finding names them (`X (diameter) and Z`).
    Names(String),
}

/// One thing that left the position of each of `axes` not known (one finding).
#[derive(Clone, Debug, PartialEq)]
pub struct Unknown {
    /// One of [`UNKNOWN_KINDS`].
    pub kind: &'static str,
    pub axes: Vec<String>,
    pub line: i64,
    pub detail: String,
    pub key: String,
    pub extra: Option<Extra>,
}

/// A point the path reaches on one axis (a column value).
#[derive(Clone, Debug, PartialEq)]
pub struct Reach {
    pub axis: String,
    pub value: Decimal,
    pub line: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Unknown(Unknown),
    Reach(Reach),
}

/// How the tracker read one axis word of a block.
#[derive(Clone, Debug, PartialEq)]
pub struct WordRead {
    /// The axis it moves (a twin's axis: `U` -> `X`).
    pub axis: String,
    /// The place of the word in [`Step::tokens`].
    pub token: usize,
    /// Upper case, as written.
    pub address: String,
    /// `None` when the distance mode is not known.
    pub incremental: Option<bool>,
    /// `absolute` / `incremental` from `AC()` / `IC()`.
    pub function: Option<&'static str>,
    /// Effective, in `report_units`, as a column value.
    pub value: Option<Decimal>,
    /// `diameter` / `radius` for a diameter word.
    pub reading: Option<&'static str>,
    /// The [`UNKNOWN_KINDS`] id when `value` is `None`.
    pub unknown: Option<&'static str>,
}

/// One thing the flow of the program does at a line ([`FLOW_EVENTS`]).
#[derive(Clone, Debug, PartialEq)]
pub struct FlowEvent {
    pub kind: &'static str,
    /// The other line: the jump, the label, the loop start; 0 when there is none.
    pub line: i64,
    pub axes: Vec<String>,
    pub detail: String,
    /// What else differs there ([`Ways`]).
    pub ways: Ways,
}

/// The modes a drilling cycle is written out from, as [`Ways::modes`] names them.
pub const WAY_MODES: [&str; 6] = [
    "distance mode",
    "unit",
    "plane",
    "drilling cycle",
    "return level",
    "radius compensation",
];
type WayModes = [String; WAY_MODES.len()];

/// What is in force after a line, for a jump back to the line below it.
#[derive(Clone, Debug, PartialEq)]
struct WayLine {
    modes: WayModes,
    motion: Option<String>,
    feed: Option<String>,
}

/// The place of the drilling cycle in [`WAY_MODES`].
pub const CYCLE_MODE: usize = 3;
/// The place of the return level in [`WAY_MODES`].
pub const RETURN_MODE: usize = 4;

/// What the drilling cycles say after a line ([`PathTracker::set_drill`]).
#[derive(Clone, Debug, Default)]
struct Drill {
    level: Option<Decimal>,
    data: String,
    /// Where the tool stood before a block that can be skipped.
    skipped: Option<Stand>,
    /// The skip mark of the lines the cycle in force was started by, with none on before them:
    /// where they are skipped, a line with the same mark ends nothing.
    optional: Option<String>,
}

/// What a block writes that holds with the skip switch off only: all of it (`/X10. F50.`), or
/// what stands behind a `/` in its middle (`X10. /F50.`).
pub struct Optional {
    /// Codes, or anything else that is not listed below: the whole block counts.
    codes: bool,
    axes: BTreeSet<String>,
    /// Words that are no position: a feed can be one of them.
    words: bool,
}

/// Where the tool stands at one point of the walk and what is in force, while the ways to a
/// block are followed.
#[derive(Clone, Debug)]
struct Stand {
    /// The level on the tool axis.
    level: Option<Decimal>,
    modes: WayModes,
    motion: Option<String>,
    feed: Option<String>,
    running: Option<Running>,
}

/// How a drilling cycle that is on ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Running {
    /// By its cancel code, a motion code or another cycle (Fanuc `G81`).
    Motion,
    /// By the word that calls it only (`MCALL`, `M89`).
    Call,
}

/// What two ways to a block (a jump, a loop, a block that can be skipped) do not share, for a
/// command that writes moves from the level the tool stands at ([`PathTracker::follow_ways`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ways {
    /// Another motion code is in force on another way than the line above.
    pub motion: bool,
    /// Another feed is.
    pub feed: bool,
    /// The motion code is not the same on every way, and no line that always runs has written
    /// one since the ways met.
    pub motion_varies: bool,
    /// The same of the feed.
    pub feed_varies: bool,
    /// The tool does not stand at the same level on every way.
    pub level: bool,
    /// The modes that differ, as places in [`WAY_MODES`].
    pub modes: BTreeSet<usize>,
    /// A drilling cycle is on on another way, and none on the line above. Only a line that
    /// always runs ends it: `/G80` leaves it on where it is skipped.
    pub running: Option<Running>,
}

impl Ways {
    pub fn add(&mut self, other: &Ways) {
        self.motion |= other.motion;
        self.feed |= other.feed;
        self.motion_varies |= other.motion_varies;
        self.feed_varies |= other.feed_varies;
        self.level |= other.level;
        self.modes.extend(&other.modes);
        self.running = self.running.or(other.running);
    }
}

/// The axes outside the plane that move with an arc: axis -> (start, end).
pub type Helix = Vec<(String, (Option<Decimal>, Option<Decimal>))>;
/// A value text and the readings of a word with none (`resolve_value`).
type Read = (Option<String>, Vec<Reading>);

/// An arc of one block, in coordinates of its plane.
#[derive(Clone, Debug, PartialEq)]
pub struct Arc {
    pub line: i64,
    pub plane: (String, String),
    /// `cw` or `ccw`.
    pub direction: String,
    /// `centre`, `radius`, `pole` or `polar`.
    pub form: &'static str,
    pub centre: (Decimal, Decimal),
    pub start: (Decimal, Decimal),
    pub end: (Decimal, Decimal),
    pub full: bool,
    /// How many whole turns a full circle makes, where a word of the block counts them
    /// (Haas `L`, Mazak `P`).
    pub turns: Option<i64>,
    /// Degrees, signed (ccw positive), when the block gives it.
    pub sweep: Option<f64>,
    /// The axes outside the plane that move with the arc: axis -> (start, end).
    pub helix: Helix,
}

/// What the count word of an arc block says ([`PathTracker::arc_count`]).
enum ArcCount {
    /// No count word, or a count of 1.
    Once,
    /// The arc makes this many turns on its way to the end point.
    Turns(i64),
    /// The block runs this often; whether every axis is written as an increment, or stays.
    Repeats(i64, bool),
    /// The count is not read, or the word is one the arc code does not describe.
    Unread,
}

/// A polar move about the pole, in coordinates of its plane.
#[derive(Clone, Debug, PartialEq)]
pub struct Polar {
    pub line: i64,
    pub plane: (String, String),
    pub pole: (Decimal, Decimal),
    pub radius: Decimal,
    pub angle: Decimal,
    pub arc: bool,
}

/// What one line did to the path.
#[derive(Clone, Debug)]
pub struct Step<'a> {
    pub line: i64,
    /// One of [`STEP_KINDS`].
    pub kind: &'static str,
    pub tokens: Vec<Token>,
    pub masked: String,
    /// (database entry, canonical code, token kind) of every code the line writes.
    pub entries: Vec<(&'a Json, String, Kind)>,
    /// The places in `tokens` of the tokens that are one of `entries`.
    pub code_ids: Vec<usize>,
    /// The block defines points for a later call (Klartext `PATTERN DEF` and its lines): its axis
    /// words move nothing.
    pub points: bool,
    /// Codes under the database's motion letter that the database lacks.
    pub unknown_codes: Vec<String>,
    /// The call tokens of the line, by place.
    pub calls: Vec<usize>,
    /// The words that move an axis, in written order: (axis, place of the token).
    pub moves: Vec<(String, usize)>,
    /// Every word of the line by its upper-case address (the last one wins).
    pub words: OrdMap<usize>,
    pub reads: Vec<WordRead>,
    pub before: Rc<Positions>,
    pub after: Rc<Positions>,
    /// The pole after the line, by axis, coordinates.
    pub pole: Rc<OrdMap<Decimal>>,
    pub arc: Option<Arc>,
    pub polar: Option<Polar>,
    /// The cycle the line runs, canonical code.
    pub cycle: Option<String>,
    /// `mm`, `inch` or `None`.
    pub units: Option<String>,
    pub events: Vec<Event>,
    pub pole_line: i64,
    pub unsure: AxisSet,
    pub unwritten: AxisSet,
    pub levels: AxisSet,
    pub flow: Vec<FlowEvent>,
    /// Empty unless [`PathTracker::follow_ways`] is on.
    pub ways: Ways,
    /// The block jumps, loops or branches: the program can go on elsewhere than below it.
    pub parts: bool,
}

impl<'a> Step<'a> {
    pub fn new(line: i64) -> Step<'a> {
        let none: AxisSet = Rc::new(BTreeSet::new());
        Step {
            line,
            kind: "none",
            tokens: Vec::new(),
            masked: String::new(),
            entries: Vec::new(),
            code_ids: Vec::new(),
            points: false,
            unknown_codes: Vec::new(),
            calls: Vec::new(),
            moves: Vec::new(),
            words: OrdMap::new(),
            reads: Vec::new(),
            before: Rc::new(OrdMap::new()),
            after: Rc::new(OrdMap::new()),
            pole: Rc::new(OrdMap::new()),
            arc: None,
            polar: None,
            cycle: None,
            units: None,
            events: Vec::new(),
            pole_line: 0,
            unsure: none.clone(),
            unwritten: none.clone(),
            levels: none,
            flow: Vec::new(),
            ways: Ways::default(),
            parts: false,
        }
    }

    /// The token of a word of the line (`step.words.get(address)`).
    pub fn word(&self, address: &str) -> Option<&Token> {
        self.words.get(address).map(|place| &self.tokens[*place])
    }
}

// ---------------------------------------------------------------------------
// Number helpers
// ---------------------------------------------------------------------------

/// `TURN=R1`: the number of turns is a variable or a calculation, so the arc's path and
/// length are not known.
fn turns_unread(turns: Option<&Token>) -> bool {
    turns.is_some_and(|turns| turns.value.is_none() && turns.value_text.is_some())
}

/// The whole number from 1 on a word counts by, or `None`.
fn count_of(token: &Token) -> Option<i64> {
    let number = lex::decimal_of(token.value.as_ref()?);
    let count = Some(number).filter(|number| number.is_integral())?;
    count
        .to_i64()
        .filter(|count| (1..=MAX_REPEAT).contains(count))
}

/// The number a word is written with, and `absolute` / `incremental` when a value function
/// says so; `(None, None)` for an expression.
pub fn literal_of(token: &Token) -> (Option<Cow<'_, NumericLiteral>>, Option<&'static str>) {
    if let Some(value) = &token.value {
        return (Some(Cow::Borrowed(value)), None);
    }
    let text = lex::py_strip(token.value_text.as_deref().unwrap_or(""));
    let open_at = match text.find('(') {
        Some(at) if at > 0 => at,
        _ => return (None, None),
    };
    if !text.ends_with(')') {
        return (None, None);
    }
    let mode = match value_function(&lex::py_strip(&text[..open_at]).to_uppercase()) {
        Some(mode) => mode,
        None => return (None, None),
    };
    match lex::parse_number(lex::py_strip(&text[open_at + 1..text.len() - 1])) {
        Some(literal) => (Some(Cow::Owned(literal)), Some(mode)),
        None => (None, None),
    }
}

/// A decimal string as a [`Decimal`], or `None`.
pub fn dec(text: Option<&str>) -> Option<Decimal> {
    Decimal::parse(text?)
}

/// The canonical text of a value: no trailing zeros, no exponent, zero is `0`.
fn value_text(value: &Decimal) -> String {
    if value.is_zero() {
        return "0".to_string();
    }
    value.normalize(D28).to_plain()
}

/// What a written number is worth on one machine: `resolve_value`, asked once for the kind
/// of word instead of once for each number (`Readings`).
pub struct Readings<'a> {
    pub machine: Json,
    pub profile: &'a Json,
    factors: HashMap<(bool, String, String), Option<Decimal>>,
    slow: HashMap<(String, bool, String, String), Read>,
}

impl<'a> Readings<'a> {
    /// How many numbers the slow path remembers.
    pub const LIMIT: usize = 4096;

    pub fn new(machine: Json, profile: &'a Json) -> Readings<'a> {
        Readings {
            machine,
            profile,
            factors: HashMap::new(),
            slow: HashMap::new(),
        }
    }

    fn factor(&self, has_point: bool, cls: &str, units: &str) -> Option<Decimal> {
        let probe = lex::parse_number(if has_point { "1." } else { "1" })?;
        let (text, readings) =
            machine::resolve_value(&probe, Some(cls), &self.machine, self.profile, units);
        if !readings.is_empty() {
            return None;
        }
        let factor = dec(text.as_deref())?;
        if factor > Decimal::zero() {
            Some(factor)
        } else {
            None
        }
    }

    /// `(value text, readings)` as `resolve_value(literal, cls, machine, profile, units)`
    /// gives them.
    pub fn get(
        &mut self,
        literal: &NumericLiteral,
        cls: Option<&str>,
        units: &str,
    ) -> (Option<String>, Vec<Reading>) {
        let cls = match cls {
            Some(cls) if cls != "count" => cls,
            _ => return (None, Vec::new()),
        };
        let has_point = literal.has_point;
        let key = (has_point, cls.to_string(), units.to_string());
        let factor = match self.factors.get(&key) {
            Some(found) => found.clone(),
            None => {
                let found = self.factor(has_point, cls, units);
                self.factors.insert(key, found.clone());
                found
            }
        };
        if let Some(factor) = factor {
            let mut value = lex::decimal_of(literal);
            if factor != int(1) {
                value = value.mul(&factor, Context::new(80, Rounding::HalfEven));
            }
            return (Some(value_text(&value)), Vec::new());
        }
        let slow_key = (
            literal.raw.clone(),
            has_point,
            cls.to_string(),
            units.to_string(),
        );
        if let Some(found) = self.slow.get(&slow_key) {
            return found.clone();
        }
        if self.slow.len() > Readings::LIMIT {
            self.slow.clear();
        }
        let found = machine::resolve_value(literal, Some(cls), &self.machine, self.profile, units);
        self.slow.insert(slow_key, found.clone());
        found
    }
}

/// The square root, with digits to spare (34). A negative value, where Python raises, is 0.
pub fn sqrt(value: &Decimal) -> Decimal {
    value.sqrt(c34()).unwrap_or_else(Decimal::zero)
}

/// `value` rounded half away from zero to `places` decimals.
pub fn rounded(value: &Decimal, places: i64) -> Decimal {
    value
        .quantize(
            -places,
            Rounding::HalfUp,
            Context::new(60, Rounding::HalfEven),
        )
        .unwrap_or_else(|| value.clone())
}

/// The length of a vector, to [`COMPUTED`] decimals.
pub fn distance(da: &Decimal, db: &Decimal) -> Decimal {
    rounded(&sqrt(&add(&mul(da, da), &mul(db, db))), COMPUTED)
}

/// The angle of a vector in degrees, `0 <= a < 360`.
pub fn angle_of(dy: &Decimal, dx: &Decimal) -> f64 {
    let a = dy.to_f64().atan2(dx.to_f64()) * (180.0 / std::f64::consts::PI);
    if a < 0.0 {
        a + 360.0
    } else {
        a
    }
}

/// `(r cos a, r sin a)`, exact on the quarter turns and to 1e-6 elsewhere.
pub fn polar_point(radius: &Decimal, degrees: &Decimal) -> (Decimal, Decimal) {
    let quarter = div(degrees, &int(90));
    if quarter.is_integral() {
        let zero = Decimal::zero();
        return match quarter.int_mod(4) {
            0 => (radius.clone(), zero),
            1 => (zero, radius.clone()),
            2 => (neg_in(radius, D28), zero),
            _ => (zero, neg_in(radius, D28)),
        };
    }
    let a = degrees.to_f64() * (std::f64::consts::PI / 180.0);
    let part = |value: f64| {
        let factor = Decimal::parse(&float_repr(value)).unwrap_or_else(Decimal::zero);
        rounded(&mul(radius, &factor), COMPUTED)
    };
    (part(a.cos()), part(a.sin()))
}

/// Python's `a % b` for floats: the sign of the divisor.
fn py_mod(a: f64, b: f64) -> f64 {
    let rest = a % b;
    if rest != 0.0 {
        if (b < 0.0) != (rest < 0.0) {
            rest + b
        } else {
            rest
        }
    } else {
        0.0f64.copysign(b)
    }
}

/// Whether the angle `k` lies strictly inside the sweep from `t0`.
pub fn within(t0: f64, sweep: f64, k: f64) -> bool {
    if sweep >= 0.0 {
        let d = py_mod(k - t0, 360.0);
        return 1e-9 < d && d < sweep - 1e-9;
    }
    let d = py_mod(t0 - k, 360.0);
    1e-9 < d && d < -sweep - 1e-9
}

/// How an absolute arc centre along `axis` is read: `diameter`, `radius` or `None` when not
/// known. `mode` is the modal state's diameter mode.
pub fn centre_reading(
    interp: &ModalInterpreter,
    axis: &str,
    mode: Option<&str>,
) -> Option<&'static str> {
    if mode == Some("absolute-only") {
        return Some("diameter");
    }
    match interp.diameter_reading(Some(axis)) {
        "diameter" => Some("diameter"),
        "radius" => Some("radius"),
        _ => None,
    }
}

/// The centre of an arc given by its radius: a negative radius is the arc over 180 degrees.
pub fn centre_from_radius(
    sa: &Decimal,
    sb: &Decimal,
    ea: &Decimal,
    eb: &Decimal,
    r: &Decimal,
    direction: &str,
) -> Option<(Decimal, Decimal)> {
    let ctx = c34();
    let zero = Decimal::zero();
    let two = int(2);
    let da = ea.sub(sa, ctx);
    let db = eb.sub(sb, ctx);
    let d2 = da.mul(&da, ctx).add(&db.mul(&db, ctx), ctx);
    if d2.is_zero() {
        return None;
    }
    let rr = r.abs().mul(&int(1), ctx);
    let mut h2 = rr.mul(&rr, ctx).sub(&d2.div(&int(4), ctx)?, ctx);
    if h2 < zero {
        let half = sqrt(&d2).div(&two, ctx)?;
        if half.sub(&rr, ctx) > chord_slack() {
            return None;
        }
        h2 = Decimal::zero();
    }
    let h = if h2 > zero {
        sqrt(&h2)
    } else {
        Decimal::zero()
    };
    let d = sqrt(&d2);
    let ma = sa.add(&da.div(&two, ctx)?, ctx);
    let mb = sb.add(&db.div(&two, ctx)?, ctx);
    // The unit normal to the left of the chord.
    let na = neg_in(&db, ctx).div(&d, ctx)?;
    let nb = da.div(&d, ctx)?;
    let left = (direction == "ccw") == (*r > zero);
    let sign = int(if left { 1 } else { -1 });
    let side = sign.mul(&h, ctx);
    Some((
        rounded(&ma.add(&side.mul(&na, ctx), ctx), COMPUTED),
        rounded(&mb.add(&side.mul(&nb, ctx), ctx), COMPUTED),
    ))
}

// ---------------------------------------------------------------------------
// Arc geometry
// ---------------------------------------------------------------------------

/// The quadrant points the arc passes, as `(axis, coordinate)`, in the order 0, 90, 180,
/// 270 degrees of the plane's first axis.
pub fn arc_extremes(arc: &Arc) -> Vec<(String, Decimal)> {
    let (a, b) = (&arc.plane.0, &arc.plane.1);
    let (ca, cb) = (&arc.centre.0, &arc.centre.1);
    let (sa, sb) = (&arc.start.0, &arc.start.1);
    let r = distance(&sub(sa, ca), &sub(sb, cb));
    if r.is_zero() {
        return Vec::new();
    }
    let t0 = angle_of(&sub(sb, cb), &sub(sa, ca));
    let sweep = match arc.sweep {
        Some(sweep) => sweep,
        None if arc.full => {
            if arc.direction == "ccw" {
                360.0
            } else {
                -360.0
            }
        }
        None => {
            let t1 = angle_of(&sub(&arc.end.1, cb), &sub(&arc.end.0, ca));
            if arc.direction == "ccw" {
                py_mod(t1 - t0, 360.0)
            } else {
                -py_mod(t0 - t1, 360.0)
            }
        }
    };
    let points = [
        (0.0, a, add(ca, &r)),
        (90.0, b, add(cb, &r)),
        (180.0, a, sub(ca, &r)),
        (270.0, b, sub(cb, &r)),
    ];
    points
        .into_iter()
        .filter(|(k, _, _)| sweep.abs() >= 360.0 || within(t0, sweep, *k))
        .map(|(_, axis, value)| (axis.clone(), value))
        .collect()
}

/// The distance from the centre to the start and to the end, to [`COMPUTED`] decimals.
pub fn arc_radii(arc: &Arc) -> (Decimal, Decimal) {
    let (ca, cb) = (&arc.centre.0, &arc.centre.1);
    (
        distance(&sub(&arc.start.0, ca), &sub(&arc.start.1, cb)),
        distance(&sub(&arc.end.0, ca), &sub(&arc.end.1, cb)),
    )
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

/// `str(value or "")`.
fn text_or_empty(value: &Json) -> String {
    if value.truthy() {
        modal::py_str(value)
    } else {
        String::new()
    }
}

fn upper(text: &str) -> String {
    text.to_uppercase()
}

fn upper_opt(text: &Option<String>) -> String {
    text.as_deref().map(upper).unwrap_or_default()
}

fn is_dict(value: &Json) -> bool {
    value.as_obj().is_some()
}

/// A profile list of addresses, upper-cased; anything else is an empty list.
pub fn upper_list(value: &Json) -> Vec<String> {
    value
        .items()
        .iter()
        .filter_map(|item| item.as_str().map(upper))
        .collect()
}

/// Whether the plane code in force is the turning plane's, or no plane code is in force.
pub fn turning_plane_in_force(interp: &ModalInterpreter) -> bool {
    match interp.group_code("plane") {
        Some(code) => TURNING_PLANE_CODES.contains(&upper(lex::py_strip(code)).as_str()),
        None => true,
    }
}

/// The addresses `entries` declare as a value that is no coordinate (`CodeParam.unit`).
pub fn values_of(entries: &[&Json]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for entry in entries {
        for param in entry.get("params").items() {
            let unit = param.get("unit").as_str();
            if let (true, Some(unit), Some(address)) =
                (is_dict(param), unit, param.get("address").as_str())
            {
                if NOT_A_COORDINATE.contains(&unit) {
                    out.insert(upper(address));
                }
            }
        }
    }
    out
}

/// The address an arc code declares as its radius (upper case), or `None`.
pub fn declared_radius(entry: Option<&Json>) -> Option<String> {
    for param in entry?.get("params").items() {
        let address = match param.get("address").as_str() {
            Some(address) if is_dict(param) => address,
            _ => continue,
        };
        if param.get("unit").as_str() == Some("length")
            && param.get("lengthAlong").as_str() == Some("plane")
            && !param.get("axis").truthy()
        {
            return Some(upper(address));
        }
    }
    None
}

fn head_of_text(text: &str) -> String {
    upper(
        &text
            .chars()
            .take_while(|c| c.is_alphabetic())
            .collect::<String>(),
    )
}

/// The letters a code starts with (`G` of `G84.2`, `CYCL` of `CYCL DEF`), upper case.
pub fn head_of(code: &Json) -> String {
    head_of_text(&text_or_empty(code))
}

fn is_word_code_text(text: &str) -> bool {
    let letters: usize = text
        .chars()
        .take_while(|c| c.is_alphabetic())
        .map(char::len_utf8)
        .sum();
    let rest = text[letters..].replacen('.', "", 1);
    letters > 0 && text.len() > letters && !rest.is_empty() && rest.chars().all(is_digit)
}

/// `G1`, `M30`, `G84.2`: a letter and a number, the way an ISO dialect writes a code.
pub fn is_word_code(code: &Json) -> bool {
    is_word_code_text(&text_or_empty(code))
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_digit)
}

/// The database's spelling of a code (`G2` for a written `G02`).
pub fn canonical(entry: &Json, written: &str) -> String {
    match entry.get("code").as_str() {
        Some(code) if !code.is_empty() => code.to_string(),
        _ => written.to_string(),
    }
}

/// A radius word of 0 is no radius (Klartext `R0` is a radius-compensation word).
pub fn zero(token: &Token) -> bool {
    token
        .value
        .as_ref()
        .is_some_and(|value| lex::decimal_of(value).is_zero())
}

// ---------------------------------------------------------------------------
// The profile's axes
// ---------------------------------------------------------------------------

/// The profile's axes, incremental twins, rotary axes, diameter words and arc centre words.
#[derive(Clone, Debug)]
pub struct PathAxes {
    /// Incremental address -> the axis it moves, in profile order.
    pub twins: Vec<(String, String)>,
    /// The axes a row can be about, in the profile's order, twins resolved.
    pub order: Vec<String>,
    pub known: BTreeSet<String>,
    pub angular: BTreeSet<String>,
    pub diameter_words: BTreeSet<String>,
    /// A turning profile whose `X` is a diameter word.
    pub lathe_column: bool,
    pub centre_words: BTreeSet<String>,
    pub centre_incremental: bool,
    /// The arc direction written as a word (`DR+` -> `ccw`), and its addresses (`DR`).
    pub direction_words: Vec<(String, String)>,
    pub direction_addresses: Vec<String>,
}

impl PathAxes {
    pub fn new(profile: &Json) -> PathAxes {
        let addresses = profile.get("addresses");
        let twins = modal::incremental_axes(profile);
        let listed = upper_list(addresses.get("axes"));
        let mut order: Vec<String> = listed
            .into_iter()
            .filter(|axis| !twins.iter().any(|(twin, _)| twin == axis))
            .collect();
        for (_, axis) in &twins {
            if !order.contains(axis) {
                order.push(axis.clone());
            }
        }
        let known: BTreeSet<String> = order.iter().cloned().collect();
        let diameter_words: BTreeSet<String> = modal::diameter_axes(profile).into_iter().collect();
        let lathe_column =
            modal::machine_type_of(profile) == "lathe" && diameter_words.contains("X");
        let centre_words = upper_list(addresses.get("arcCenter"))
            .into_iter()
            .filter(|word| centre_axis(word).is_some())
            .collect();
        let direction_words = modal::arc_direction_words_of(profile);
        let direction_addresses: BTreeSet<String> = direction_words
            .iter()
            .map(|(word, _)| {
                let mut chars = word.chars();
                chars.next_back();
                chars.as_str().to_string()
            })
            .collect();
        PathAxes {
            twins,
            order,
            known,
            angular: upper_list(addresses.get("angular")).into_iter().collect(),
            diameter_words,
            lathe_column,
            centre_words,
            centre_incremental: addresses.get("arcCenterMode").as_str() != Some("absolute"),
            direction_words,
            direction_addresses: direction_addresses.into_iter().collect(),
        }
    }

    pub fn is_twin(&self, address: &str) -> bool {
        self.twins.iter().any(|(twin, _)| twin == address)
    }

    /// The axis a word moves, or `None` for a word that is no axis.
    pub fn axis_of(&self, address: &str) -> Option<&str> {
        if let Some((_, axis)) = self.twins.iter().find(|(twin, _)| twin == address) {
            return Some(axis);
        }
        self.known.get(address).map(String::as_str)
    }

    /// `X (diameter)` for a diameter column, else the axis.
    pub fn label(&self, axis: &str) -> String {
        if axis == "X" && self.lathe_column {
            "X (diameter)".to_string()
        } else {
            axis.to_string()
        }
    }

    /// A column value as a coordinate: a diameter column holds twice the radius.
    pub fn geo(&self, axis: &str, value: &Decimal) -> Decimal {
        if axis == "X" && self.lathe_column {
            div(value, &int(2))
        } else {
            value.clone()
        }
    }

    /// A coordinate as a column value.
    pub fn col(&self, axis: &str, value: &Decimal) -> Decimal {
        if axis == "X" && self.lathe_column {
            mul(value, &int(2))
        } else {
            value.clone()
        }
    }

    fn direction_of(&self, word: &str) -> Option<&str> {
        self.direction_words
            .iter()
            .find(|(known, _)| known == word)
            .map(|(_, direction)| direction.as_str())
    }
}

// ---------------------------------------------------------------------------
// The codes one line writes
// ---------------------------------------------------------------------------

struct Written<'a> {
    entries: Vec<(&'a Json, String, Kind)>,
    ids: Vec<usize>,
    words: Vec<String>,
    calls: Vec<usize>,
}

/// The arguments of a call as written (`_split_args`).
pub fn split_args(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i64;
    let mut quoted = false;
    let mut start = 0usize;
    for (i, ch) in text.char_indices() {
        if ch == '"' {
            quoted = !quoted;
        } else if quoted {
            continue;
        } else if ch == '(' || ch == '[' {
            depth += 1;
        } else if ch == ')' || ch == ']' {
            depth -= 1;
        } else if ch == ',' && depth == 0 {
            out.push(lex::py_strip(&text[start..i]).to_string());
            start = i + 1;
        }
    }
    out.push(lex::py_strip(&text[start..]).to_string());
    out
}

/// The parameters on the tool axis of a cycle written as a call that are left empty or left
/// out, upper case (`empty_levels`).
pub fn empty_levels(token: &Token, entry: &Json) -> Vec<String> {
    let params: Vec<&Json> = entry
        .get("params")
        .items()
        .iter()
        .filter(|p| is_dict(p))
        .collect();
    if !params
        .iter()
        .any(|p| modal::position_of(p) == Some("tool-axis"))
    {
        return Vec::new();
    }
    let text = token.value_text.as_deref().unwrap_or("");
    let args = if token.text.contains('(') {
        split_args(text)
    } else {
        Vec::new()
    };
    let mut written: HashMap<String, bool> = HashMap::new();
    for (i, param) in params.iter().enumerate() {
        let address = upper(&text_or_empty(param.get("address")));
        if !address.is_empty() {
            written.insert(
                address,
                i < args.len() && !lex::py_strip(&args[i]).is_empty(),
            );
        }
    }
    let mut out = Vec::new();
    for param in &params {
        if modal::position_of(param) != Some("tool-axis") {
            continue;
        }
        let address = upper(&text_or_empty(param.get("address")));
        let own = written.get(&address).copied().unwrap_or(false);
        let twin = param
            .get("twin")
            .as_str()
            .is_some_and(|twin| written.get(&upper(twin)).copied().unwrap_or(false));
        if own || twin {
            continue;
        }
        out.push(address);
    }
    out
}

/// The block of a shift code writes a tool offset, no coordinate system (`writes_tool_offset`).
/// `codes`: the places of the tokens of the block that are a code.
pub fn writes_tool_offset(entry: &Json, tokens: &[Token], codes: &[usize]) -> bool {
    for param in entry.get("params").items() {
        if !is_dict(param) {
            continue;
        }
        let (values, address) = match (param.get("toolOffsetValues"), param.get("address")) {
            (Json::Arr(values), Json::Str(address)) => (values, address),
            _ => continue,
        };
        let wanted: Vec<Decimal> = values
            .iter()
            .filter_map(Json::as_str)
            .filter(|text| all_digits(text))
            .filter_map(Decimal::parse)
            .collect();
        let wanted_address = upper(address);
        let written: Vec<&Token> = tokens
            .iter()
            .enumerate()
            .filter(|(place, token)| {
                token.kind == Kind::Word
                    && !codes.contains(place)
                    && upper_opt(&token.address) == wanted_address
                    && !token.value_text.as_deref().unwrap_or("").is_empty()
            })
            .map(|(_, token)| token)
            .collect();
        if written.len() != 1 {
            return false;
        }
        return match &written[0].value {
            Some(value) => {
                let number = lex::decimal_of(value);
                wanted.contains(&number)
            }
            None => false,
        };
    }
    false
}

/// The parameters of `names` a line assigns a plain number (Klartext `Q203=+0`).
fn assigned_numbers(tokens: &[Token], names: &BTreeSet<String>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let count = tokens.len();
    for (i, token) in tokens.iter().enumerate() {
        let name = upper(lex::py_strip(&token.text));
        if token.kind != Kind::Variable || !names.contains(&name) {
            continue;
        }
        let mut j = i + 1;
        while j < count && tokens[j].kind == Kind::Whitespace {
            j += 1;
        }
        if j >= count || tokens[j].kind != Kind::Operator || lex::py_strip(&tokens[j].text) != "=" {
            continue;
        }
        let mut values: Vec<&Token> = Vec::new();
        for t in &tokens[j + 1..] {
            if t.kind == Kind::Comment || t.kind == Kind::Continuation {
                break;
            }
            if t.kind != Kind::Whitespace {
                values.push(t);
            }
        }
        if values.len() == 1
            && values[0].kind == Kind::Word
            && values[0].address.is_none()
            && values[0].value.is_some()
        {
            out.insert(name);
        }
    }
    out
}

fn written_zero(text: &str) -> bool {
    Decimal::parse(text).is_some_and(|value| value.is_zero())
}

/// The digits of a whole number without its leading zeros (`"%d" % int(digits)`).
fn plain_digits(digits: &str) -> &str {
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() {
        "0"
    } else {
        trimmed
    }
}

/// `N100` for a block number or a jump target written as digits (`0100` too).
fn number_name(text: Option<&str>) -> Option<String> {
    let digits = lex::py_strip(text.unwrap_or(""));
    if all_digits(digits) {
        Some(format!("N{}", plain_digits(digits)))
    } else {
        None
    }
}

/// A label that is a block number (`N` and digits).
fn is_number_name(name: &str) -> bool {
    name.strip_prefix('N').is_some_and(all_digits)
}

fn label_name(text: &str) -> String {
    upper(lex::py_strip(lex::py_strip(text).trim_end_matches(':')))
}

// ---------------------------------------------------------------------------
// The flow of the program
// ---------------------------------------------------------------------------

/// Where the tool is and what is in force at one point of the walk.
#[derive(Clone, Debug)]
struct Snap {
    line: i64,
    pos: Positions,
    pole: OrdMap<Decimal>,
    fp: Json,
    unsure: BTreeSet<String>,
    unwritten: BTreeSet<String>,
    levels: AxisSet,
    at: Option<Stand>,
    ways: Ways,
}

/// What the straight walk does not see (`_Flow`): the axes not known because a jump, a loop
/// or a skippable block reaches a line from elsewhere, the axes not written yet, and the
/// flow events. Its methods are the tracker's (`flow_before`, `flow_after`).
pub struct Flow<'a> {
    /// The keyword heads of the flow codes (`GOTO`, `FN`, `LBL`, `WHILE`).
    pub heads: BTreeSet<String>,
    pub label_heads: BTreeSet<String>,
    pub jumps: bool,
    pub rotary_codes: bool,
    pub rotary: Vec<String>,
    /// The words that name a block of the program by its number without `N` or a jump word
    /// (`numbering.references`): Fanuc `M98 Q500`, `M99 P500`, Haas `M96 P500`, `M97 P500`.
    locals: Vec<LocalJump<'a>>,
    /// The number of the program the walk is in, as far as a line has written it.
    program: Option<String>,
    pending: HashMap<String, Vec<Rc<Snap>>>,
    /// The last block with a jump, a loop, a branch or a call of a part of this program.
    pub left: i64,
    labels: HashMap<String, Rc<Snap>>,
    stack: Vec<(&'static str, Rc<Snap>)>,
    numbers: Vec<String>,
    number_lines: Vec<i64>,
    /// By line: what stands at a block of [`PathTracker::joins`] when the text first comes to it.
    joined: HashMap<i64, Rc<Snap>>,
    fps: Vec<(i64, Json)>,
    pub unsure: AxisSet,
    pub unwritten: AxisSet,
    /// A label or a loop has been seen.
    pub recording: bool,
    events: Vec<FlowEvent>,
    skip: Option<Snap>,
    carry: Vec<(&'a Json, String, Kind)>,
    ways: Ways,
    /// The modes and the line they have been in force since.
    mode_lines: Vec<(i64, WayLine)>,
}

/// A rule of [`Flow::locals`].
struct LocalJump<'a> {
    trigger: &'a Regex,
    /// The word that holds the number of the block.
    address: String,
    /// The block is one of the program a `P` of the line names (`program: "called"`).
    called: bool,
}

/// The digits of a program name (`O1000`, `:1000`) or number, without leading zeros.
fn program_number(name: &str) -> Option<String> {
    let digits = name.trim_start_matches(|c: char| !c.is_ascii_digit());
    all_digits(digits).then(|| plain_digits(digits).to_string())
}

/// The rules of the profile for words that name a block by its number alone. A block named
/// with `N` or behind a jump word (`GOTO 500`) is one the flow codes read.
fn local_jumps<'a>(cp: &'a CompiledProfile, profile: &Json) -> Vec<LocalJump<'a>> {
    let raw = profile.get("numbering").get("references").items();
    let rules = cp.patterns.references.iter().zip(raw);
    rules
        .filter_map(|((trigger, addresses), raw)| match addresses.as_slice() {
            [address] if address.chars().count() == 1 && upper(address) != "N" => Some(LocalJump {
                trigger,
                address: upper(address),
                called: raw.get("program").as_str() == Some("called"),
            }),
            _ => None,
        })
        .collect()
}

fn significant(tokens: &[Token]) -> Vec<&Token> {
    tokens
        .iter()
        .filter(|t| {
            !matches!(
                t.kind,
                Kind::Whitespace | Kind::Comment | Kind::Continuation
            )
        })
        .collect()
}

impl<'a> Flow<'a> {
    fn new(codes: &'a [Json], axes: &PathAxes, locals: Vec<LocalJump<'a>>) -> Flow<'a> {
        let mut heads = BTreeSet::new();
        let mut label_heads = BTreeSet::new();
        let mut jumps = false;
        let mut rotary_codes = false;
        for entry in codes {
            if !is_dict(entry) {
                continue;
            }
            let flow = entry.get("flow").as_str();
            let code = upper(lex::py_strip(&text_or_empty(entry.get("code"))));
            let head = code.split(' ').next().unwrap_or("").to_string();
            if let Some(flow) = flow.filter(|flow| FLOWS.contains(flow)) {
                if !head.is_empty() {
                    if flow == "label" {
                        label_heads.insert(head.clone());
                    }
                    if flow == "jump" || flow == "repeat" {
                        jumps = true;
                    }
                    heads.insert(head);
                }
            }
            if entry.get("positionsRotary").is_true() {
                rotary_codes = true;
            }
        }
        let mut flow = Flow {
            heads,
            label_heads,
            jumps,
            rotary_codes,
            rotary: axes
                .order
                .iter()
                .filter(|axis| axes.angular.contains(*axis))
                .cloned()
                .collect(),
            locals,
            program: None,
            pending: HashMap::new(),
            left: i64::MIN,
            labels: HashMap::new(),
            stack: Vec::new(),
            numbers: Vec::new(),
            number_lines: Vec::new(),
            joined: HashMap::new(),
            fps: Vec::new(),
            unsure: Rc::new(BTreeSet::new()),
            unwritten: Rc::new(BTreeSet::new()),
            recording: false,
            events: Vec::new(),
            skip: None,
            carry: Vec::new(),
            ways: Ways::default(),
            mode_lines: Vec::new(),
        };
        flow.reset(axes);
        flow
    }

    /// A program starts: no jump reaches across it.
    fn reset(&mut self, axes: &PathAxes) {
        self.pending.clear();
        self.labels.clear();
        self.stack.clear();
        self.numbers.clear();
        self.number_lines.clear();
        self.joined.clear();
        self.fps.clear();
        self.unsure = Rc::new(BTreeSet::new());
        self.unwritten = Rc::new(axes.order.iter().cloned().collect());
        self.recording = false;
        self.events.clear();
        self.skip = None;
        self.carry.clear();
        self.ways = Ways::default();
        self.mode_lines.clear();
    }

    /// The fingerprint in force before `line` (from the log of changes).
    fn fp_before(&self, line: i64) -> Option<&Json> {
        let mut found = None;
        for (at, fp) in &self.fps {
            if *at >= line {
                break;
            }
            found = Some(fp);
        }
        found
    }

    /// The last line before this one that has the block number `name` (`N100`).
    fn number_line(&self, name: &str) -> Option<i64> {
        let digits = name.get(1..).filter(|digits| all_digits(digits))?;
        let wanted = plain_digits(digits);
        self.numbers
            .iter()
            .rposition(|known| known == wanted)
            .map(|at| self.number_lines[at])
    }

    fn note_number(&mut self, name: &str, line: i64) {
        self.numbers.push(plain_digits(&name[1..]).to_string());
        self.number_lines.push(line);
    }

    /// The labels a line defines (`_Flow.defined`).
    fn defined(&self, tokens: &[Token]) -> Vec<String> {
        let mut out = Vec::new();
        let sig = significant(tokens);
        for (i, token) in sig.iter().enumerate() {
            match token.kind {
                Kind::Skip => continue,
                Kind::BlockNumber => {
                    if let Some(name) = number_name(token.value_text.as_deref()) {
                        out.push(name);
                    }
                    continue;
                }
                Kind::Label => {
                    let name = label_name(&token.text);
                    if !name.is_empty() {
                        out.push(name);
                    }
                    continue;
                }
                Kind::Keyword if self.label_heads.contains(&upper_opt(&token.address)) => {
                    if let Some(next) = sig.get(i + 1) {
                        let text = lex::py_strip(&next.text);
                        if !text.is_empty() && text != "0" {
                            out.push(format!("{} {}", upper_opt(&token.address), upper(text)));
                        }
                    }
                }
                _ => {}
            }
            break;
        }
        out
    }

    /// The labels a jump block names, behind its first flow code (`_Flow.targets`).
    fn targets(&self, tokens: &[Token]) -> Vec<String> {
        let mut out = Vec::new();
        let sig = significant(tokens);
        let mut started = false;
        let mut i = 0;
        while i < sig.len() {
            let token = sig[i];
            let address = upper_opt(&token.address);
            if !started {
                if token.kind == Kind::Keyword
                    && self.heads.contains(&address)
                    && !self.label_heads.contains(&address)
                {
                    started = true;
                    if let Some(name) = number_name(token.value_text.as_deref()) {
                        out.push(name);
                    }
                }
                i += 1;
                continue;
            }
            if token.kind == Kind::Label {
                let name = label_name(&token.text);
                if !name.is_empty() {
                    out.push(name);
                }
            } else if token.kind == Kind::BlockNumber {
                if let Some(name) = number_name(token.value_text.as_deref()) {
                    out.push(name);
                }
            } else if token.kind == Kind::Keyword && self.label_heads.contains(&address) {
                if let Some(next) = sig.get(i + 1) {
                    out.push(format!("{} {}", address, upper(lex::py_strip(&next.text))));
                    i += 1;
                }
            } else if token.kind == Kind::Keyword && self.heads.contains(&address) {
                if let Some(name) = number_name(token.value_text.as_deref()) {
                    out.push(name);
                }
            }
            i += 1;
        }
        out
    }

    /// The blocks of this program a line names by their number alone ([`Flow::locals`]).
    fn local_targets(&self, tokens: &[Token], masked: &str) -> Vec<String> {
        if self.locals.is_empty() {
            return Vec::new();
        }
        let text: Vec<char> = masked.chars().collect();
        let number = |address: &str| {
            let token = tokens.iter().find(|t| {
                t.kind == Kind::Word && t.index.is_none() && upper_opt(&t.address) == address
            })?;
            let text = lex::py_strip(token.value_text.as_deref()?);
            all_digits(text).then(|| plain_digits(text).to_string())
        };
        let mut out: Vec<String> = Vec::new();
        for rule in &self.locals {
            if rule.trigger.search(&text).is_none() {
                continue;
            }
            if rule.called {
                // A block of another program, unless the line may name this one.
                if let (Some(here), Some(called)) = (&self.program, number("P")) {
                    if *here != called {
                        continue;
                    }
                }
            }
            if let Some(name) = number(&rule.address).and_then(|n| number_name(Some(&n))) {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }

    /// The label a section repeat names (`REPEAT MARK1 P=2`), or `None` (a loop start).
    fn repeat_target(&self, tokens: &[Token]) -> Option<String> {
        let sig = significant(tokens);
        for (i, token) in sig.iter().enumerate() {
            if token.kind == Kind::Keyword && self.heads.contains(&upper_opt(&token.address)) {
                let next = sig.get(i + 1)?;
                let named = matches!(next.kind, Kind::Label | Kind::Unknown)
                    || (next.kind == Kind::Word
                        && !next.address.as_deref().unwrap_or("").is_empty()
                        && next.value_text.as_deref().unwrap_or("").is_empty());
                return if named {
                    Some(label_name(&next.text))
                } else {
                    None
                };
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// The tracker
// ---------------------------------------------------------------------------

/// A length the single passes share: the value (a coordinate in `report_units`), the word
/// with its line, why it is not known, and the readings of a machine-dependent word.
#[derive(Clone, Debug, PartialEq)]
pub struct PassLength {
    pub value: Option<Decimal>,
    pub word: String,
    pub why: Option<&'static str>,
    pub readings: Option<Vec<Reading>>,
}

type ClassKey = (String, Vec<usize>, String, bool, Option<i64>);

/// Walks a program line by line and knows where the tool is (`PathTracker`).
pub struct PathTracker<'a> {
    reach_on: bool,
    flow_on: bool,
    /// The context the tracker was made for.
    pub context: &'a Json,
    pub profile: &'a Json,
    pub cp: &'a CompiledProfile,
    /// The code database as written, and read into code entries.
    pub codes: &'a [Json],
    pub entries: Rc<CodeEntries<'a>>,
    /// [`CodeEntries::repeat_word`], upper case.
    repeat_word: Option<String>,
    /// A turning profile whose database has no code that sets a working plane.
    pub turning_plane: bool,
    /// `syntax.blockStartWords`, as [`unread::leaves_words`] reads it.
    leaves_words: bool,
    /// For [`unread::swallowed`].
    pub names: Option<Rc<unread::Names>>,
    pub interp: ModalInterpreter<'a>,
    /// `machine_params(context)`.
    pub machine: Json,
    pub axes: PathAxes,
    classes: HashMap<ClassKey, Option<String>>,
    /// Shared with `_nc_geom`: a number is read once whoever asks first.
    pub readings: Readings<'a>,
    pub code_heads: BTreeSet<String>,
    pub all_heads: BTreeSet<String>,
    /// The position of every axis, in column values, or `None` while it is not known.
    pub pos: Positions,
    /// The rotary axes the program last turned by a value that is not known (`B#1`): such an
    /// axis refuses like one that stands turned.
    pub unread_turns: BTreeSet<String>,
    /// The pole (Klartext `CC`), by axis.
    pub pole: Rc<OrdMap<Decimal>>,
    /// The last polar radius and angle about the pole.
    pub last_polar: Option<(Decimal, Decimal)>,
    pub report_units: Option<String>,
    pub units_switched: bool,
    /// By line: a block the text above does not lead to, with the modes the program brings there
    /// ([`crate::in_force::InForce::enters`]).
    pub enters: HashMap<i64, ModalInterpreter<'a>>,
    /// The lines a jump, a loop or a call goes to ([`crate::in_force::InForce::joins`]), where the
    /// command asks for the positions a jump back to a block number brings.
    pub joins: HashSet<i64>,
    /// The program after the first one the walk is in (`O2 (line 14)`).
    pub called: Option<String>,
    /// The axes that program has not stated yet.
    pub unstated: BTreeSet<String>,
    last: Option<Rc<Positions>>,
    /// The line that set the pole (0: none yet).
    pub pole_line: i64,
    /// The first recorded line; `None` until one is walked.
    pub first_recorded: Option<i64>,
    /// The axes not known that stand at a level the program wrote.
    pub levels: AxisSet,
    /// The values the single passes share, by the address of the length parameter.
    pub pass_lengths: OrdMap<PassLength>,
    /// The end point of the passes per axis, as a column value.
    pub pass_end: OrdMap<Decimal>,
    /// An arc-centre word a single pass does not describe, by the axis it offsets.
    pub pass_foreign: OrdMap<String>,
    /// Why the values the single passes share are not known, or `None`.
    pub pass_unknown: Option<String>,
    /// Whether the tool-axis levels of a cycle with parameters were written as numbers.
    pub cycle_levels: BTreeMap<String, bool>,
    open_define: Option<(String, BTreeSet<String>, BTreeSet<String>)>,
    /// The next line goes on with a definition of points (Klartext `PATTERN DEF` with `~`).
    in_points: bool,
    /// What the straight walk does not see.
    pub flow: Flow<'a>,
    /// The level a cycle left the tool at (where `pos` has none) and its data, kept by
    /// [`crate::cycles::holes_of`]; `None` while [`Step::ways`] is not asked for.
    drill: Option<Drill>,
    /// State other modules keep for the length of one walk, by a name of their own.
    pub ext: HashMap<&'static str, Box<dyn Any>>,
}

fn entry_id(entry: &Json) -> usize {
    entry as *const Json as usize
}

/// The places in [`WAY_MODES`] where two states differ.
fn differing(a: &WayModes, b: &WayModes) -> BTreeSet<usize> {
    (0..a.len()).filter(|i| a[*i] != b[*i]).collect()
}

impl<'a> PathTracker<'a> {
    /// `reach` false: no [`Reach`] events. `flow` false: no [`Flow`] bookkeeping (`unsure`,
    /// `unwritten`, `flow` of a step stay empty).
    pub fn new(
        context: &'a Json,
        cp: &'a CompiledProfile,
        reach: bool,
        flow: bool,
    ) -> PathTracker<'a> {
        let entries = Rc::new(CodeEntries::read(context.get("codes").items()));
        PathTracker::with_entries(context, cp, entries, reach, flow)
    }

    /// [`PathTracker::new`] with the context's code database already read (the run frame's).
    pub fn with_entries(
        context: &'a Json,
        cp: &'a CompiledProfile,
        entries: Rc<CodeEntries<'a>>,
        reach: bool,
        flow: bool,
    ) -> PathTracker<'a> {
        let profile = context.get("profile");
        let codes = entries.json();
        let lathe = modal::machine_type_of(profile) == "lathe";
        let turning_plane = lathe
            && !entries.iter().any(|e| {
                is_dict(e.json)
                    && e.sets
                        .text("plane")
                        .is_some_and(|plane| plane_axes(plane).is_some())
            });
        let machine = machine::machine_params(context);
        let axes = PathAxes::new(profile);
        let code_heads = codes
            .iter()
            .filter(|e| {
                is_dict(e)
                    && e.get("group").as_str() == Some("motion")
                    && is_word_code(e.get("code"))
            })
            .map(|e| head_of(e.get("code")))
            .collect();
        let mut all_heads: BTreeSet<String> = codes
            .iter()
            .filter(|e| is_dict(e))
            .map(|e| head_of(e.get("code")))
            .collect();
        for entry in codes.iter().filter(|e| is_dict(e)) {
            for alias in entry.get("aliases").items() {
                all_heads.insert(head_of(alias));
            }
        }
        let mut pos = OrdMap::new();
        for axis in &axes.order {
            pos.insert(axis, None);
        }
        let flow_state = Flow::new(codes, &axes, local_jumps(cp, profile));
        PathTracker {
            reach_on: reach,
            flow_on: flow,
            context,
            profile,
            cp,
            codes,
            turning_plane,
            leaves_words: unread::leaves_words(profile),
            names: unread::Names::of(cp).map(Rc::new),
            repeat_word: entries.repeat_word().map(upper),
            interp: ModalInterpreter::with_entries(Some(cp), Rc::clone(&entries)),
            entries,
            readings: Readings::new(machine.clone(), profile),
            machine,
            axes,
            classes: HashMap::new(),
            code_heads,
            all_heads,
            pos,
            unread_turns: BTreeSet::new(),
            enters: HashMap::new(),
            joins: HashSet::new(),
            pole: Rc::new(OrdMap::new()),
            last_polar: None,
            report_units: None,
            units_switched: false,
            called: None,
            unstated: BTreeSet::new(),
            last: None,
            pole_line: 0,
            first_recorded: None,
            levels: Rc::new(BTreeSet::new()),
            pass_lengths: OrdMap::new(),
            pass_end: OrdMap::new(),
            pass_foreign: OrdMap::new(),
            pass_unknown: None,
            cycle_levels: BTreeMap::new(),
            open_define: None,
            in_points: false,
            flow: flow_state,
            drill: None,
            ext: HashMap::new(),
        }
    }

    /// Answers [`Step::ways`] from here on. [`crate::cycles::holes_of`] has to be asked for
    /// every line.
    pub fn follow_ways(&mut self) {
        self.drill = Some(Drill::default());
    }

    pub fn follows_ways(&self) -> bool {
        self.drill.is_some()
    }

    /// After a line: the tool axis level and the cycle data in force, as the drilling cycles
    /// know them. `fresh`: all of the data comes from this line. `certain`: the cycle of the
    /// line ran from a level it knew.
    pub fn set_drill(&mut self, level: Option<&Decimal>, data: String, fresh: bool, certain: bool) {
        let Some(held) = &mut self.drill else {
            return;
        };
        held.level = level.cloned();
        held.data = data;
        let skipped = held.skipped.take();
        if certain {
            self.flow.ways.level = false;
        }
        if fresh {
            self.flow.ways.modes.remove(&CYCLE_MODE);
        }
        if let (Some(here), Some(there)) = (self.here(), skipped) {
            self.flow.ways.level |= here.level != there.level;
            self.flow
                .ways
                .modes
                .extend(differing(&here.modes, &there.modes));
            let ways = &mut self.flow.ways;
            ways.motion_varies |= here.motion != there.motion;
            ways.feed_varies |= here.feed != there.feed;
            // Two lines with the same feed that both can be skipped: `/F150.`, `/F150.`.
            ways.motion |= ways.motion_varies;
            ways.feed |= ways.feed_varies;
        }
    }

    /// Another way comes to the line that is walked next: `axes` and `ways` say what does not
    /// hold on it (a jump back from further down, seen in an earlier walk).
    pub fn enter(&mut self, axes: &BTreeSet<String>, ways: &Ways) {
        let mut unsure = (*self.flow.unsure).clone();
        unsure.extend(axes.iter().cloned());
        self.flow.unsure = Rc::new(unsure);
        self.meet();
        self.flow.ways.add(ways);
    }

    /// Another way comes to this place: which cycle is on on it is not known by the skip marks.
    fn meet(&mut self) {
        if let Some(held) = &mut self.drill {
            held.optional = None;
        }
    }

    /// Whether `text` may send the program to another of its blocks.
    pub fn may_jump(&self, text: &str) -> bool {
        let upper_text = upper(text);
        if self.flow.heads.iter().any(|head| upper_text.contains(head)) {
            return true;
        }
        let chars: Vec<char> = text.chars().collect();
        let locals = &self.flow.locals;
        locals.iter().any(|r| r.trigger.search(&chars).is_some())
    }

    fn here(&self) -> Option<Stand> {
        let held = self.drill.as_ref()?;
        let level = match position(&self.pos, "Z") {
            Some(level) => Some(level.clone()),
            None if self.levels.contains("Z") => held.level.clone(),
            None => None,
        };
        let interp = &self.interp;
        Some(Stand {
            level,
            modes: self.way_modes(),
            motion: interp.group_code("motion").map(str::to_string),
            feed: interp.feed().map(|feed| feed.value_text.clone()),
            running: self.running(),
        })
    }

    /// The drilling cycle that runs at the next position.
    pub fn running(&self) -> Option<Running> {
        let interp = &self.interp;
        interp.active_cycle()?;
        Some(if interp.cycle_is_called() {
            Running::Call
        } else {
            Running::Motion
        })
    }

    /// The part of the block that can be skipped, whole or from a `/` in its middle on; `None`
    /// where there is none, or none that a position, a mode, a feed or a cycle depends on
    /// (`G0 Z50. /M88`). Only where the ways to a block are followed: the other readers take a
    /// `/` in the middle for a word like any other.
    pub fn optional(&self, step: &Step<'a>) -> Option<Optional> {
        let mut out = Optional {
            codes: step.tokens.iter().any(|token| token.kind == Kind::Skip),
            axes: BTreeSet::new(),
            words: false,
        };
        if out.codes {
            return Some(out);
        }
        self.drill.as_ref()?;
        let from = mid_skip::place(self.profile, &step.tokens)?;
        let codes = mid_skip::codes_behind(self.profile, &step.tokens);
        out.codes = step.entries.iter().any(|(entry, code, _)| {
            let read = self.entries.of(entry);
            let sets = |member: &str| read.sets.has(member);
            // `M5`, `M88`: nothing a position, a mode or a cycle depends on.
            let plain = code.starts_with('M')
                && (!read.sets.truthy() || sets("spindle") || sets("coolant"))
                && !sets("cycle")
                && !read.calls()
                && entry.get("flow").is_null();
            codes.contains(code) && !plain
        });
        let moved = |at: &usize| step.moves.iter().find(|(_, place)| place == at);
        for (at, token) in step.tokens.iter().enumerate().skip(from) {
            let address = token.address.as_deref().unwrap_or("").to_uppercase();
            match token.kind {
                Kind::Whitespace | Kind::Comment => {}
                Kind::Word if moved(&at).is_some() => {
                    out.axes.extend(moved(&at).map(|(axis, _)| axis.clone()));
                }
                Kind::Word if ["M", "S", "T"].contains(&address.as_str()) => {}
                Kind::Word => out.words = true,
                _ => out.codes = true,
            }
        }
        (out.codes || out.words || !out.axes.is_empty()).then_some(out)
    }

    /// The codes of the block that hold with the skip switch off only; `None`: all of them.
    pub fn codes_behind(&self, step: &Step<'a>) -> Option<BTreeSet<String>> {
        let skipped = step.tokens.iter().any(|token| token.kind == Kind::Skip);
        (!skipped).then(|| mid_skip::codes_behind(self.profile, &step.tokens))
    }

    /// A line that always runs and ends the cycle that is on on another way.
    pub fn ends_running(&self, step: &Step<'a>, running: Running) -> bool {
        let behind = self.codes_behind(step);
        step.entries.iter().any(|(entry, code, _)| {
            let read = self.entries.of(entry);
            if behind.as_ref().is_none_or(|codes| codes.contains(code)) {
                return false;
            }
            match (running, read.sets.text("cycle")) {
                (Running::Motion, Some("start" | "cancel")) => true,
                (Running::Motion, None) => {
                    read.modal
                        && entry.get("group").as_str() == Some("motion")
                        && self.interp.active_cycle().is_none()
                }
                (Running::Call, Some("define" | "call" | "call-modal" | "call-modal-next")) => true,
                _ => false,
            }
        })
    }

    /// The block writes a code that starts, defines, calls or ends a cycle.
    fn writes_cycle(&self, step: &Step<'a>) -> bool {
        let entries = &self.entries;
        step.entries
            .iter()
            .any(|(entry, _, _)| !entries.of(entry).sets.get("cycle").is_null())
    }

    fn way_line(&self) -> WayLine {
        let interp = &self.interp;
        WayLine {
            modes: self.way_modes(),
            motion: interp.group_code("motion").map(str::to_string),
            feed: interp.feed().map(|feed| feed.value_text.clone()),
        }
    }

    fn way_modes(&self) -> WayModes {
        let interp = &self.interp;
        let of_group = |key: &str| {
            interp
                .groups()
                .iter()
                .filter_map(|(_, value)| interp.code_entry(&value.code))
                .find_map(|read| read.sets.text(key))
                .unwrap_or("")
                .to_string()
        };
        [
            interp.distance().to_string(),
            interp.units().value.clone(),
            interp.plane().to_string(),
            self.drill.as_ref().map_or(String::new(), |held| {
                match interp.active_cycle_at().or(interp.defined_cycle()) {
                    Some(cycle) => format!("{} {} {}", cycle.code, cycle.line, held.data),
                    None => held.data.clone(),
                }
            }),
            of_group("cycleReturn"),
            of_group("radiusComp"),
        ]
    }

    /// Joins the way of `a` to the one the walk is on.
    fn join_ways(&mut self, a: &Snap) -> Ways {
        let mut out = a.ways.clone();
        if let (Some(here), Some(there)) = (self.here(), &a.at) {
            out.motion_varies |= here.motion != there.motion;
            out.feed_varies |= here.feed != there.feed;
            out.motion |= out.motion_varies;
            out.feed |= out.feed_varies;
            out.level |= here.level.is_none() || here.level != there.level;
            out.modes.extend(differing(&here.modes, &there.modes));
            if here.running.is_none() {
                out.running = out.running.or(there.running);
            }
        }
        self.meet();
        self.flow.ways.add(&out);
        out
    }

    /// Takes the state another module keeps on the tracker under `name` out of it.
    pub fn take_ext<T: Any>(&mut self, name: &'static str) -> Option<Box<T>> {
        match self.ext.remove(name)?.downcast::<T>() {
            Ok(found) => Some(found),
            Err(other) => {
                self.ext.insert(name, other);
                None
            }
        }
    }

    /// Puts it back.
    pub fn put_ext<T: Any>(&mut self, name: &'static str, value: Box<T>) {
        self.ext.insert(name, value);
    }

    // -- one line -------------------------------------------------------------

    /// Tokenizes `text` (line `number`, 1-based) with the tokenizer state of the line before,
    /// feeds the interpreter, moves the path, and answers the new tokenizer state and the
    /// [`Step`]. `record` is false for priming lines.
    pub fn line(
        &mut self,
        text: &str,
        number: i64,
        state: Option<LineState>,
        record: bool,
    ) -> (LineState, Step<'a>) {
        let cp = self.cp;
        let mut step = Step::new(number);
        if record && self.first_recorded.is_none() {
            self.first_recorded = Some(number);
        }
        let (tokens, state) = lex::tokenize_line(text, cp, state);
        let masked = lex::mask_comments(text, cp);
        if let Some(modes) = self.enters.get(&number) {
            self.interp.restore_modes(modes);
        }
        if let Some(start) = modal::program_start_of(text, cp) {
            self.flow.program = program_number(&start);
            if self.interp.program_start(number) {
                // A program after the first runs with the tool and from the position its
                // caller left: no axis is known until it states it.
                let why = format!("{} (line {})", start, number);
                self.forget_all(&why);
                self.called = Some(why);
                self.unstated = self.axes.order.iter().cloned().collect();
                self.flow.reset(&self.axes);
            }
        }
        // A line of a data entry (Fanuc `G10 L52` … `G11`) moves nothing and names no block: its
        // `N` is a parameter number, its `X` a value the control stores.
        let data = self.interp.is_data_line(&tokens);
        if self.flow_on && !data {
            self.flow_before(&tokens, number);
        }
        self.interp.update(&tokens, number, &masked, None);
        // A line that writes nothing shares the positions of the line before.
        let before = match &self.last {
            Some(last) => last.clone(),
            None => Rc::new(self.pos.clone()),
        };
        step.before = before.clone();
        step.levels = self.levels.clone();
        let wrote = !data && self.block(&mut step, &tokens, number, record);
        let homed = self.homed(&step);
        if !homed.is_empty() {
            let mut levels = (*self.levels).clone();
            for axis in &homed {
                self.pos.insert(axis, None);
                levels.remove(axis);
            }
            self.levels = Rc::new(levels);
        }
        step.after = if wrote {
            Rc::new(self.pos.clone())
        } else {
            before
        };
        step.pole = self.pole.clone();
        step.pole_line = self.pole_line;
        self.last = Some(step.after.clone());
        // No command reads a word of a data line.
        if !data {
            step.tokens = tokens;
            step.masked = masked;
        }
        if self.flow_on {
            self.flow_after(&mut step, number);
        }
        (state, step)
    }

    // -- events ---------------------------------------------------------------

    fn miss<S: AsRef<str>>(
        &self,
        step: &mut Step<'a>,
        axes: &[S],
        kind: &'static str,
        detail: &str,
        key: &str,
        extra: Option<Extra>,
    ) {
        step.events.push(Event::Unknown(Unknown {
            kind,
            axes: axes
                .iter()
                .map(|axis| axis.as_ref())
                .filter(|axis| self.axes.known.contains(*axis))
                .map(str::to_string)
                .collect(),
            line: step.line,
            detail: detail.to_string(),
            key: key.to_string(),
            extra,
        }));
    }

    fn reach(&self, step: &mut Step<'a>, axis: &str, value: Decimal) {
        if self.reach_on {
            step.events.push(Event::Reach(Reach {
                axis: axis.to_string(),
                value,
                line: step.line,
            }));
        }
    }

    // -- the codes a line writes ----------------------------------------------

    fn written(&self, tokens: &[Token]) -> Written<'a> {
        let mut out = Written {
            entries: Vec::new(),
            ids: Vec::new(),
            words: Vec::new(),
            calls: Vec::new(),
        };
        let interp = &self.interp;
        if let Some(entry) = interp.arguments_of(tokens) {
            // The control reads the block as if the call of the macro stood in front of it.
            let first = tokens.iter().position(|token| token.kind == Kind::Word);
            out.entries.push((entry, canonical(entry, ""), Kind::Word));
            out.ids.push(first.unwrap_or(0));
        }
        for (i, token) in tokens.iter().enumerate() {
            match token.kind {
                Kind::Word => {
                    // `X=DIA1G91`: a code gEdit does not read is one it does not know (5d-67).
                    for word in unread::swallowed(token, self.names.as_deref()) {
                        let address = upper(word.address);
                        if self.code_heads.contains(&address) && address != "M" {
                            out.words.push(word.text.to_string());
                        }
                    }
                    let address = upper_opt(&token.address);
                    if address.is_empty() || modal::is_assignment(token) {
                        continue;
                    }
                    if !self.all_heads.contains(&address) {
                        continue;
                    }
                    let code = format!("{}{}", address, token.value_text.as_deref().unwrap_or(""));
                    if let Some(entry) = interp.entry(&code) {
                        out.entries
                            .push((entry, canonical(entry, &code), token.kind));
                        out.ids.push(i);
                        out.words.extend(interp.unread_code(tokens, i));
                        // Okuma `G151` stands for `M110`, `G138` and `G149` (5h-30).
                        for (name, _) in interp.others_of(&code, tokens) {
                            if let Some(entry) = interp.entry(&name) {
                                out.entries
                                    .push((entry, canonical(entry, &name), token.kind));
                                out.ids.push(i);
                            }
                        }
                    } else if self.code_heads.contains(&address)
                        // A tool change that counts as a move (Brother `M6`) makes no `M` code one.
                        && address != "M"
                        && !token.value_text.as_deref().unwrap_or("").is_empty()
                    {
                        // A number the database does not have, or a variable (`G#10`).
                        out.words.push(token.text.clone());
                    }
                }
                Kind::Call => {
                    let address = token.address.as_deref().unwrap_or("");
                    out.calls.push(i);
                    if let Some(entry) = interp.entry(address) {
                        out.entries
                            .push((entry, canonical(entry, address), token.kind));
                        out.ids.push(i);
                        out.words.extend(interp.unread_code(tokens, i));
                    }
                }
                Kind::Keyword => {
                    let name = match token.address.as_deref() {
                        Some(address) if !address.is_empty() => address,
                        _ => token.text.as_str(),
                    };
                    let mut number = token.value_text.as_deref();
                    if number.is_none() {
                        if let Some(next) =
                            tokens[i + 1..].iter().find(|t| t.kind != Kind::Whitespace)
                        {
                            if next.address.is_none() && next.value_text.is_some() {
                                number = next.value_text.as_deref();
                            }
                        }
                    }
                    let mut entry = None;
                    if let Some(number) = number {
                        entry = interp.entry(&format!("{} {}", name, number));
                        if entry.is_none() {
                            if let Some((whole, _)) = number.split_once('.') {
                                if all_digits(whole) {
                                    entry = interp.entry(&format!("{} {}", name, whole));
                                }
                            }
                        }
                    }
                    if entry.is_none() {
                        entry = interp.entry(name);
                    }
                    if let Some(entry) = entry {
                        out.entries
                            .push((entry, canonical(entry, name), token.kind));
                        out.ids.push(i);
                    }
                    out.words.extend(interp.unread_code(tokens, i));
                }
                _ => {}
            }
        }
        out
    }

    // -- one block --------------------------------------------------------------

    /// Moves the path by one block; false when the block writes nothing that can.
    fn block(&mut self, step: &mut Step<'a>, tokens: &[Token], line: i64, record: bool) -> bool {
        let moved = self.block_moves(step, tokens, line, record);
        let away = |c: &String| self.interp.probes(c) && !GOES_BACK.contains(&c.as_str());
        if step.unknown_codes.iter().any(away) {
            // A probing cycle moves the tool, and gEdit does not read where it leaves it.
            self.forget_path();
        }
        if step.kind != "data" {
            for read in &step.reads {
                if !self.axes.angular.contains(&read.axis) {
                    continue;
                }
                let number = literal_of(&tokens[read.token]).0;
                let zero = number.is_some_and(|number| lex::decimal_of(&number).is_zero());
                if step.kind == "machine" {
                    // `G53 G0 B30.`: an angle of the machine, not one of the program's. Its 0 is
                    // taken for the program's too, as Address Arithmetic does.
                    if zero {
                        self.unread_turns.remove(&read.axis);
                    } else {
                        self.unread_turns.insert(read.axis.clone());
                    }
                    continue;
                }
                if read.value.is_some() || (zero && read.incremental != Some(true)) {
                    self.unread_turns.remove(&read.axis);
                } else if !zero {
                    self.unread_turns.insert(read.axis.clone());
                }
            }
        }
        moved
    }

    fn block_moves(
        &mut self,
        step: &mut Step<'a>,
        tokens: &[Token],
        line: i64,
        record: bool,
    ) -> bool {
        let written = self.written(tokens);
        step.entries = written.entries.clone();
        step.code_ids = written.ids.clone();
        step.unknown_codes = written.words.clone();
        step.calls = written.calls.clone();
        let entries: Vec<&'a Json> = written.entries.iter().map(|(e, _, _)| *e).collect();

        // The words that move an axis, in written order.
        let mut moves: Vec<(String, usize)> = Vec::new();
        let mut words: OrdMap<usize> = OrdMap::new();
        let held_values = self.pass_values(&entries);
        for (place, token) in tokens.iter().enumerate() {
            let address = match token.address.as_deref() {
                Some(address) if token.kind == Kind::Word && !address.is_empty() => upper(address),
                _ => continue,
            };
            if token.index.is_some() {
                continue;
            }
            words.insert(&address, place);
            if let Some(axis) = self.axes.axis_of(&address) {
                if !token.value_text.as_deref().unwrap_or("").is_empty()
                    && !held_values.contains(&address)
                {
                    moves.push((axis.to_string(), place));
                }
            }
            // `X=DIA1Z5`: Z moves too, to a place gEdit cannot read (5d-67).
            for word in unread::swallowed(token, self.names.as_deref()) {
                if let Some(axis) = self.axes.axis_of(&upper(word.address)) {
                    moves.push((axis.to_string(), place));
                }
            }
        }
        step.moves = moves.clone();
        step.words = words.clone();
        self.read_levels(&written, tokens);
        let goes_on = std::mem::take(&mut self.in_points) && written.entries.is_empty();
        let defines = |(entry, _, kind): &(&'a Json, String, Kind)| {
            *kind == Kind::Keyword && self.defines_points(entry)
        };
        step.points = goes_on || written.entries.iter().any(defines) || self.writes_points(tokens);
        if step.points {
            // `PATTERN DEF CIRC1 (X+200 Y+200 D80 ...)` moves nothing: a later call runs the
            // cycle at the points (TNC 640 cycles, 892905-18, p. 75).
            self.in_points = tokens.iter().any(|t| t.kind == Kind::Continuation);
            let units = self.interp.units().value.clone();
            step.kind = "data";
            step.units = Some(units).filter(|units| units == "mm" || units == "inch");
            // Nothing in `step.reads`: whoever looks there takes it for a place of the tool.
            return true;
        }
        if self.leaves_words && self.unread_block(step, tokens) {
            return true;
        }

        if moves.is_empty()
            && written.calls.is_empty()
            && entries.is_empty()
            && !self.pass_written(&words, tokens)
        {
            return false;
        }
        let held = self.levels.clone();
        if !held.is_empty() && !moves.is_empty() {
            // A word written for an axis puts it somewhere else.
            let kept: BTreeSet<String> = held
                .iter()
                .filter(|axis| !moves.iter().any(|(moved, _)| moved == *axis))
                .cloned()
                .collect();
            self.levels = Rc::new(kept);
        }
        let units = self.interp.units().value.clone();
        let has_units = units == "mm" || units == "inch";
        step.units = if has_units { Some(units.clone()) } else { None };
        self.clear_passes(&entries, &moves);
        let call = written
            .entries
            .iter()
            .find(|(e, _, _)| self.entries.of(e).calls());
        if let Some((_, code, _)) = call {
            // A subprogram may write the taper the passes share.
            self.pass_unknown = Some(format!("{} (line {})", code, line));
        }
        if has_units && self.report_units.is_none() && record {
            self.report_units = Some(units.clone());
        } else if has_units && record && self.report_units.as_deref() != Some(units.as_str()) {
            self.units_switched = true;
        }

        let flags: Vec<(Option<&str>, &'a Json, &str)> = written
            .entries
            .iter()
            .map(|(e, code, _)| (modal::axis_words_of(e), *e, code.as_str()))
            .collect();
        let machine = flags.iter().find(|(f, _, _)| *f == Some("machine"));
        let multipass = flags.iter().find(|(f, e, _)| {
            *f == Some("data") && self.entries.of(e).sets.text("cycle") == Some("start")
        });
        let data: Vec<(&'a Json, &str)> = flags
            .iter()
            .filter(|(f, _, _)| *f == Some("data"))
            .map(|(_, e, c)| (*e, *c))
            .collect();
        let mut plane = self.interp.plane().to_string();
        if plane_axes(&plane).is_none()
            && self.turning_plane
            && turning_plane_in_force(&self.interp)
        {
            // A turning database whose plane codes only choose the compensation plane
            // works in the turning plane ZX, while G18 (or no plane code) is in force.
            plane = "ZX".to_string();
        }
        let distance = self.interp.distance().to_string();

        if machine.is_some() && self.interp.other_system().is_none() {
            step.kind = "machine";
            step.reads = self.plain_reads(tokens, &moves, &units, &entries, &distance);
            for (axis, _) in &moves {
                self.pos.insert(axis, None);
            }
            self.last_polar = None;
            return true;
        }
        if let Some((_, _, code)) = multipass {
            step.kind = "multi-pass";
            step.reads = self.plain_reads(tokens, &moves, &units, &entries, &distance);
            let axes = self.plane_axes(&plane);
            self.miss(step, &axes, "multi-pass", code, code, None);
            if modal::machine_type_of(self.profile) != "lathe" {
                // A hole pattern or an area on a milling machine ends at its last hole or
                // pass, which the block does not write. A turning cycle goes back to its start.
                self.forget_path();
            }
            return true;
        }
        if !data.is_empty() {
            let pole = data
                .iter()
                .any(|(e, _)| e.get("pole").as_str() == Some("set"));
            step.reads = self.plain_reads(tokens, &moves, &units, &entries, &distance);
            if pole {
                step.kind = "pole";
                self.set_pole(step, tokens, &moves, &units, &entries, &plane);
                return true;
            }
            step.kind = "data";
            if data.iter().any(|(e, _)| self.entries.of(e).return_level) {
                // The level the drilling cycles return to: no axis moves here.
                return true;
            }
            let stops = |(entry, _): &&(&Json, &str)| self.entries.of(entry).may_stop_short;
            let stops = data.iter().find(stops).filter(|_| !moves.is_empty());
            if let Some((_, code)) = stops {
                // Tool measuring of a lathe (`G37 Z-50.`): the tool moves, but not to a place the
                // program gives.
                let axes: Vec<&String> = moves.iter().map(|(axis, _)| axis).collect();
                let key = format!("{ENDS_ELSEWHERE}{code}");
                self.miss(step, &axes, "cycle-position", code, &key, None);
            } else if !moves.is_empty() {
                let none: [&str; 0] = [];
                let first = data.iter().find(|(entry, _)| modal::moves_first(entry));
                let key = first.map(|(_, code)| format!("{MOVES_FIRST}{code}"));
                let (_, code) = first.unwrap_or(&data[0]);
                self.miss(
                    step,
                    &none,
                    "data",
                    code,
                    key.as_deref().unwrap_or(code),
                    None,
                );
                if first.is_some() {
                    // `G52.5 G0 B30.` turns the head; what it stands at is not computed.
                    for (axis, place) in &moves {
                        let number = literal_of(&tokens[*place]).0;
                        let zero = number.is_some_and(|text| lex::decimal_of(&text).is_zero());
                        if self.axes.angular.contains(axis) && !zero {
                            self.unread_turns.insert(axis.to_string());
                        }
                    }
                }
            }
            // A shift, a coordinate set or a macro call: where the tool stands in the new
            // coordinates is not something the tracker computes.
            let data_entries: Vec<&Json> = data.iter().map(|(e, _)| *e).collect();
            let values = values_of(&data_entries);
            for (axis, place) in &moves {
                if !values.contains(&upper_opt(&tokens[*place].address)) {
                    self.pos.insert(axis, None);
                }
            }
            let forget = data.iter().find(|(e, _)| {
                self.entries.of(e).words_are_data && !writes_tool_offset(e, tokens, &written.ids)
            });
            if let Some((_, code)) = forget {
                self.forget_all(&format!("{} (line {})", code, line));
            }
            return true;
        }

        let writes_path = !moves.is_empty()
            || [POLAR_ANGLE, POLAR_RADIUS]
                .iter()
                .any(|word| words.contains_key(word))
            || self
                .axes
                .centre_words
                .iter()
                .any(|word| words.contains_key(word));
        let system = self
            .interp
            .machine_system()
            .or(self.interp.other_system())
            .cloned();
        if let (Some(system), true) = (system, writes_path) {
            // The words are positions of the machine (Okuma `G15 H0`) or of another work
            // coordinate system (`G16 H5`), not of the one the program is in.
            step.kind = "frame";
            let detail = format!("{} (line {})", system.code, system.line);
            for (axis, place) in &moves {
                self.miss(step, &[axis], "frame", &detail, &system.code, None);
                let read = self.unknown_read(axis, *place, tokens, &distance, "frame");
                step.reads.push(read);
                self.pos.insert(axis, None);
            }
            if self.interp.active_cycle().is_some() {
                self.forget_path();
            }
            self.last_polar = None;
            return true;
        }
        if let (Some(frame), false) = (self.interp.frame(), moves.is_empty()) {
            step.kind = "frame";
            let detail = format!("{} (line {})", frame.code, frame.line);
            for (axis, place) in &moves {
                self.miss(step, &[axis], "frame", &detail, &frame.code, None);
                let read = self.unknown_read(axis, *place, tokens, &distance, "frame");
                step.reads.push(read);
                self.pos.insert(axis, None);
            }
            self.last_polar = None;
            return true;
        }
        if !written.words.is_empty() && !moves.is_empty() {
            step.kind = "unknown-code";
            let axes: Vec<&String> = moves.iter().map(|(axis, _)| axis).collect();
            let word = &written.words[0];
            let key = match self.interp.is_unread(word) {
                true => format!("{EFFECT_UNREAD}{word}"),
                false => word.clone(),
            };
            self.miss(step, &axes, "unknown-code", word, &key, None);
            for (axis, place) in &moves {
                let read = self.unknown_read(axis, *place, tokens, &distance, "unknown-code");
                step.reads.push(read);
                self.pos.insert(axis, None);
            }
            if GOES_BACK.contains(&word.as_str()) && self.interp.is_unread(word) {
                for read in self.plain_reads(tokens, &moves, &units, &entries, &distance) {
                    let value = read.value.filter(|_| read.incremental != Some(true));
                    self.pos.insert(&read.axis, value);
                }
            }
            return true;
        }

        // Axis words that are the parameters of a cycle the block calls (`CYCL CALL POS`).
        if let Some((addresses, code)) = self.cycle_positions(&entries) {
            let is_hit = |place: &usize| addresses.contains(&upper_opt(&tokens[*place].address));
            let hit: Vec<(String, usize)> = moves
                .iter()
                .filter(|(_, place)| is_hit(place))
                .cloned()
                .collect();
            if !hit.is_empty() {
                let axes: Vec<&String> = hit.iter().map(|(axis, _)| axis).collect();
                let elsewhere = entries.iter().any(|e| self.entries.of(e).may_stop_short);
                let key = match elsewhere {
                    true => format!("{ENDS_ELSEWHERE}{code}"),
                    false => code.clone(),
                };
                self.miss(step, &axes, "cycle-position", &code, &key, None);
            }
            for (axis, place) in &hit {
                let read = self.unknown_read(axis, *place, tokens, &distance, "cycle-position");
                step.reads.push(read);
                self.pos.insert(axis, None);
            }
            moves.retain(|(_, place)| !is_hit(place));
        }

        let start = self.pos.clone();
        let mut targets =
            self.resolve_moves(step, tokens, &moves, line, &units, &entries, &distance);
        let polar = [POLAR_ANGLE, POLAR_RADIUS]
            .iter()
            .any(|word| words.contains_key(word));
        if polar {
            self.polar_move(
                step,
                tokens,
                &words,
                &written,
                &start,
                &mut targets,
                line,
                &units,
                &entries,
                &plane,
            );
        } else {
            self.last_polar = None;
        }
        let arc = self.arc(
            step,
            tokens,
            &words,
            &written,
            &start,
            &mut targets,
            line,
            &units,
            &entries,
            &plane,
            &moves,
        );
        if !moves.is_empty() && self.word_cycle(!moves.is_empty()) {
            self.cycle_words(step, tokens, &words, &mut targets, &start, line, &plane);
        } else if !arc && !polar {
            self.straight_repeat(step, tokens, &words, &written, &mut targets);
        }
        for (axis, value) in targets.iter() {
            if let Some(value) = value {
                self.reach(step, axis, value.clone());
            }
            self.pos.insert(axis, value.clone());
        }
        if !held.is_empty() && !moves.is_empty() {
            // An increment from a level the program wrote ends on one too.
            let kept: Vec<&String> = step
                .reads
                .iter()
                .filter(|r| r.unknown == Some("incremental-start") && held.contains(&r.axis))
                .map(|r| &r.axis)
                .collect();
            if !kept.is_empty() {
                let mut levels = (*self.levels).clone();
                levels.extend(kept.into_iter().cloned());
                self.levels = Rc::new(levels);
            }
        }
        if !moves.is_empty() || polar || arc {
            step.kind = "move";
        }
        if self.whole_pass(&entries) {
            if !targets.is_empty() || self.pass_written(&words, tokens) {
                // The taper start of the pass.
                self.single_pass(step, tokens, &words, &targets, &entries, &units, line);
            }
            // A block of a single-pass cycle cuts to the point it writes and goes back to
            // where it started.
            for axis in targets.keys() {
                self.pos.insert(axis, start.get(axis).cloned().flatten());
            }
        }
        self.beside_position(step, tokens, &written, line, &plane);
        self.after_cycle(step, &written, !moves.is_empty(), &moves, line, &plane);
        if entries.iter().any(|e| self.entries.of(e).may_stop_short) {
            // The tool may stand anywhere between the start and the position the block writes.
            let mut levels = (*self.levels).clone();
            for (axis, _) in &moves {
                self.pos.insert(axis, None);
                levels.remove(axis);
            }
            self.levels = Rc::new(levels);
            self.last_polar = None;
        }
        true
    }

    // -- the single passes ------------------------------------------------------

    fn read_levels(&mut self, written: &Written<'a>, tokens: &[Token]) {
        if let Some(open) = &mut self.open_define {
            let seen = assigned_numbers(tokens, &open.1);
            open.2.extend(seen);
        }
        for place in &written.calls {
            let token = &tokens[*place];
            if let Some(entry) = self.interp.entry(token.address.as_deref().unwrap_or("")) {
                if is_dict(entry) && !self.entries.of(entry).sets.get("cycle").is_null() {
                    self.cycle_levels.insert(
                        modal::py_str(entry.get("code")),
                        empty_levels(token, entry).is_empty(),
                    );
                }
            }
        }
        for (entry, _, kind) in &written.entries {
            if *kind != Kind::Keyword || self.entries.of(entry).sets.text("cycle") != Some("define")
            {
                continue;
            }
            let wanted: BTreeSet<String> = entry
                .get("params")
                .items()
                .iter()
                .filter(|p| is_dict(p) && modal::position_of(p) == Some("tool-axis"))
                .filter_map(|p| p.get("address").as_str().map(upper))
                .collect();
            let seen = assigned_numbers(tokens, &wanted);
            self.open_define = Some((modal::py_str(entry.get("code")), wanted, seen));
        }
        if self.open_define.is_some() && !tokens.iter().any(|t| t.kind == Kind::Continuation) {
            if let Some((code, wanted, seen)) = self.open_define.take() {
                self.cycle_levels.insert(code, wanted.is_subset(&seen));
            }
        }
    }

    /// The motion code the block runs: one it writes, else the one in force.
    pub fn pass_motion(&self, entries: &[&'a Json]) -> Option<&'a Json> {
        let written = entries.iter().rev().find(|e| {
            let sets = self.entries.of(e).sets;
            e.get("group").as_str() == Some("motion")
                && (sets.get("motion").truthy() || sets.get("path").truthy())
        });
        if let Some(entry) = written {
            return Some(entry);
        }
        let code = self.interp.group_code("motion")?;
        self.interp.entry(code).filter(|entry| is_dict(entry))
    }

    fn is_pass(&self, motion: Option<&Json>) -> bool {
        motion.is_some_and(|motion| {
            is_dict(motion) && self.entries.of(motion).sets.text("path") == Some("cycle")
        })
    }

    /// The addresses the single pass a block runs declares as no position.
    pub fn pass_values(&self, entries: &[&'a Json]) -> BTreeSet<String> {
        let motion = self.pass_motion(entries);
        if !self.is_pass(motion) {
            return BTreeSet::new();
        }
        motion
            .map(|motion| motion.get("params").items())
            .unwrap_or(&[])
            .iter()
            .filter(|p| is_dict(p) && modal::position_of(p) == Some("none"))
            .filter_map(|p| p.get("address").as_str().map(upper))
            .collect()
    }

    /// The length parameters of a single pass and the axis each lies along.
    pub fn pass_lengths_of(&self, motion: Option<&Json>) -> OrdMap<String> {
        let mut out = OrdMap::new();
        if !self.is_pass(motion) {
            return out;
        }
        for param in motion.map(|m| m.get("params").items()).unwrap_or(&[]) {
            if !is_dict(param) {
                continue;
            }
            if let (Some(address), Some(along)) = (
                param.get("address").as_str(),
                param.get("lengthAlong").as_str(),
            ) {
                let address = upper(address);
                if !address.is_empty()
                    && self.axes.known.contains(along)
                    && !out.contains_key(&address)
                {
                    out.insert(&address, along.to_string());
                }
            }
        }
        out
    }

    /// A block that writes a length of the single pass in force (`R-1.` alone). `words` is
    /// address -> place in `tokens`.
    pub fn pass_written(&self, words: &OrdMap<usize>, tokens: &[Token]) -> bool {
        if words.is_empty() {
            return false;
        }
        let motion = self.pass_motion(&[]);
        let lengths = self.pass_lengths_of(motion);
        let any = lengths.keys().any(|address| {
            words.get(address).is_some_and(|place| {
                !tokens[*place]
                    .value_text
                    .as_deref()
                    .unwrap_or("")
                    .is_empty()
            })
        });
        any || !self.pass_foreign_words(motion, words, tokens).is_empty()
    }

    /// The arc-centre words a block of a single pass writes that the pass's code does not
    /// describe, by the axis each offsets: (axis, place of the token).
    pub fn pass_foreign_words(
        &self,
        motion: Option<&Json>,
        words: &OrdMap<usize>,
        tokens: &[Token],
    ) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = Vec::new();
        if !self.is_pass(motion) {
            return out;
        }
        let described: BTreeSet<String> = motion
            .map(|m| m.get("params").items())
            .unwrap_or(&[])
            .iter()
            .filter(|p| is_dict(p))
            .filter_map(|p| p.get("address").as_str().map(upper))
            .collect();
        for word in &self.axes.centre_words {
            let place = match words.get(word) {
                Some(place) => *place,
                None => continue,
            };
            let axis = match centre_axis(word) {
                Some(axis) if self.axes.known.contains(axis) => axis,
                _ => continue,
            };
            if described.contains(word) {
                continue;
            }
            let token = &tokens[place];
            if token.value_text.as_deref().unwrap_or("").is_empty() || modal::is_assignment(token) {
                continue;
            }
            match out.iter_mut().find(|(known, _)| known == axis) {
                Some(slot) => slot.1 = place,
                None => out.push((axis.to_string(), place)),
            }
        }
        out
    }

    fn clear_passes(&mut self, entries: &[&'a Json], moves: &[(String, usize)]) {
        if self.pass_lengths.is_empty()
            && self.pass_end.is_empty()
            && self.pass_unknown.is_none()
            && self.pass_foreign.is_empty()
        {
            return;
        }
        for (axis, _) in moves {
            self.pass_end.remove(axis);
        }
        for entry in entries {
            let dwell = entry
                .get("params")
                .items()
                .iter()
                .any(|p| is_dict(p) && p.get("unit").as_str() == Some("dwell"));
            if (entry.get("group").as_str() == Some("nonmodal") && !dwell)
                || !self.entries.of(entry).sets.get("plane").is_null()
            {
                self.pass_lengths.clear();
                self.pass_end.clear();
                self.pass_unknown = None;
                self.pass_foreign.clear();
                return;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn single_pass(
        &mut self,
        step: &mut Step<'a>,
        tokens: &[Token],
        words: &OrdMap<usize>,
        targets: &Positions,
        entries: &[&'a Json],
        units: &str,
        line: i64,
    ) {
        let motion = self.pass_motion(entries);
        let mut lengths = self.pass_lengths_of(motion);
        let code = motion
            .map(|motion| text_or_empty(motion.get("code")))
            .unwrap_or_default();
        let written = |address: &str| -> Option<&Token> {
            let token = &tokens[*words.get(address)?];
            if token.value_text.as_deref().unwrap_or("").is_empty() || modal::is_assignment(token) {
                None
            } else {
                Some(token)
            }
        };
        let addresses: Vec<String> = lengths.keys().map(str::to_string).collect();
        for address in &addresses {
            let token = match written(address) {
                Some(token) => token,
                None => continue,
            };
            let word = format!("{} (line {})", token.text, line);
            if literal_of(token).0.is_none() {
                self.pass_lengths.insert(
                    address,
                    PassLength {
                        value: None,
                        word,
                        why: Some("expression"),
                        readings: None,
                    },
                );
                continue;
            }
            let (value, readings) = self.value(token, units, entries, Some("length"), tokens);
            let why = if value.is_some() {
                None
            } else {
                Some("machine-dependent")
            };
            self.pass_lengths.insert(
                address,
                PassLength {
                    value,
                    word,
                    why,
                    readings: Some(readings),
                },
            );
        }
        for (axis, value) in targets.iter() {
            match value {
                None => {
                    self.pass_end.remove(axis);
                }
                Some(value) => self.pass_end.insert(axis, value.clone()),
            }
        }
        for (axis, place) in self.pass_foreign_words(motion, words, tokens) {
            self.pass_foreign
                .insert(&axis, format!("{} (line {})", tokens[place].text, line));
        }
        let mut foreign: Vec<(String, String)> = self
            .pass_foreign
            .iter()
            .map(|(axis, word)| (axis.to_string(), word.to_string()))
            .collect();
        foreign.sort();
        for (axis, word) in &foreign {
            // A taper in a tape format gEdit does not read.
            let detail = format!(
                "the taper start of {} (line {}): {} is no word of {} in the format gEdit reads (a taper in the Series 15 format?)",
                code, line, word, code
            );
            let names = Extra::Names(self.axes.label(axis));
            self.miss(step, &[axis], "cycle", &detail, &code, Some(names));
        }
        // A whole pass whose taper is another word than `R` starts where gEdit does not work
        // out: such a word written as other than 0 leaves the start not resolved.
        let other: Vec<String> = addresses.iter().filter(|a| *a != "R").cloned().collect();
        if !other.is_empty() {
            let angles: Vec<String> = motion
                .map(|motion| motion.get("params").items())
                .unwrap_or(&[])
                .iter()
                .filter(|p| {
                    is_dict(p)
                        && p.get("unit").as_str() == Some("angle")
                        && modal::position_of(p) != Some("none")
                })
                .filter_map(|p| p.get("address").as_str().map(upper))
                .collect();
            let mut moved: BTreeMap<String, String> = BTreeMap::new();
            for address in other.iter().chain(angles.iter()) {
                let token = match written(address) {
                    Some(token) => token,
                    None => continue,
                };
                if let (Some(literal), _) = literal_of(token) {
                    if lex::decimal_of(&literal).is_zero() {
                        continue;
                    }
                }
                let along: Vec<String> = match lengths.get(address) {
                    Some(along) => vec![along.clone()],
                    None => {
                        let all: BTreeSet<String> =
                            lengths.iter().map(|(_, along)| along.clone()).collect();
                        all.into_iter().collect()
                    }
                };
                for along in along {
                    moved.entry(along).or_insert_with(|| token.text.clone());
                }
            }
            for (along, word) in &moved {
                let detail = format!("the start of {} (line {}), moved by {}", code, line, word);
                let names = Extra::Names(self.axes.label(along));
                self.miss(step, &[along], "cycle", &detail, &code, Some(names));
            }
            let mut only_r = OrdMap::new();
            if let Some(along) = lengths.get("R") {
                only_r.insert("R", along.clone());
            }
            lengths = only_r;
        }
        for (address, along) in lengths.iter() {
            let found = match self.pass_lengths.get(address) {
                Some(found) => found.clone(),
                None => {
                    if self.pass_unknown.is_some() {
                        // The taper the passes share is not known: nor is where the cut starts.
                        let detail = format!("the taper start of {} (line {})", code, line);
                        let names = Extra::Names(self.axes.label(along));
                        self.miss(step, &[along], "cycle", &detail, &code, Some(names));
                    }
                    continue;
                }
            };
            if found.why == Some("machine-dependent") {
                let extra = Extra::Readings {
                    readings: found.readings.clone().unwrap_or_default(),
                    angle: false,
                    units: units.to_string(),
                };
                self.miss(
                    step,
                    &[along],
                    "machine-dependent",
                    &found.word,
                    "",
                    Some(extra),
                );
                continue;
            }
            if let Some(why) = found.why {
                self.miss(step, &[along], why, &found.word, "", None);
                continue;
            }
            let value = match &found.value {
                Some(value) if !value.is_zero() => value,
                _ => continue,
            };
            match self.pass_end.get(along) {
                None => {
                    if !targets.contains_key(along) {
                        // The end along the taper's axis was written by a move outside the passes.
                        let detail = format!("the taper start of {} (line {})", code, line);
                        let names = Extra::Names(self.axes.label(along));
                        self.miss(step, &[along], "cycle", &detail, &code, Some(names));
                    }
                }
                Some(end) => {
                    let point = add(end, &self.axes.col(along, value));
                    self.reach(step, along, point);
                }
            }
        }
    }

    /// The length the passes share for `address` (the taper `R`): as [`PathTracker::pass_lengths`]
    /// holds it, a length not known with why `unknown` after [`PathTracker::forget_all`] or a
    /// subprogram call, or `None` when no pass value is in force.
    pub fn pass_taper(&self, address: &str) -> Option<PassLength> {
        if let Some(found) = self.pass_lengths.get(&upper(address)) {
            return Some(found.clone());
        }
        self.pass_unknown.as_ref().map(|why| PassLength {
            value: None,
            word: why.clone(),
            why: Some("unknown"),
            readings: None,
        })
    }

    /// The block runs a code whose every block is a whole pass that returns to its start.
    pub fn whole_pass(&self, entries: &[&'a Json]) -> bool {
        self.is_pass(self.pass_motion(entries))
    }

    // -- the kinds of block ---------------------------------------------------

    /// The axes of a plane the profile knows (`X`, `Y`, `Z` when the plane is not known).
    pub fn plane_axes(&self, plane: &str) -> Vec<String> {
        let all: Vec<&str> = match plane_axes(plane) {
            Some((a, b)) => vec![a, b],
            None => vec!["X", "Y", "Z"],
        };
        all.into_iter()
            .filter(|axis| self.axes.known.contains(*axis))
            .map(str::to_string)
            .collect()
    }

    /// These axes become not known: the block above moved them to a place its words do not say.
    pub fn forget_axes(&mut self, axes: &[&str]) {
        for axis in axes {
            if self.pos.contains_key(axis) {
                self.pos.insert(axis, None);
                self.last = None;
                self.last_polar = None;
            }
        }
    }

    /// These axes stand where they stood at `before`: the words of the block above are no move.
    pub fn put_back(&mut self, axes: &[&str], before: &Positions) {
        for axis in axes {
            if self.pos.contains_key(axis) {
                self.pos.insert(axis, position(before, axis).cloned());
                self.last = None;
                self.last_polar = None;
            }
        }
    }

    /// Every axis and the last polar point become not known, and so do the values the single
    /// passes share (`why`: the block that made them so).
    pub fn forget_all(&mut self, why: &str) {
        self.last = None;
        self.levels = Rc::new(BTreeSet::new());
        self.pass_lengths.clear();
        self.pass_end.clear();
        self.pass_unknown = Some(if why.is_empty() {
            "a block above".to_string()
        } else {
            why.to_string()
        });
        for value in self.pos.values_mut() {
            *value = None;
        }
        self.last_polar = None;
    }

    /// A tool change takes the axes to where the machine puts them: every axis becomes not
    /// known. A change code that is a motion of its own (Brother `G100 T1 X10. Y5. Z50.`)
    /// goes to the positions of its block afterwards, so those stay known.
    pub fn forget_at_tool_change(&mut self, step: &Step<'a>) {
        let trigger = self.cp.patterns.tool_trigger.as_ref();
        let moves_on = step.entries.iter().any(|(entry, _, _)| {
            !self.entries.of(entry).sets.get("motion").is_null()
                && entry.get("code").as_str().is_some_and(|code| {
                    let code: Vec<char> = code.chars().collect();
                    trigger.is_some_and(|trigger| trigger.is_match(&code))
                })
        });
        let mut kept: Vec<(String, Decimal)> = Vec::new();
        if moves_on && step.kind == "move" {
            for read in &step.reads {
                if let (Some(false), Some(value)) =
                    (read.incremental, position(&step.after, &read.axis))
                {
                    kept.push((read.axis.clone(), value.clone()));
                }
            }
        }
        self.forget_all(&format!("tool change (line {})", step.line));
        for (axis, value) in kept {
            self.pos.insert(&axis, Some(value));
        }
    }

    /// The axes a code of the block takes to their zero point without a word for them
    /// (`sets.home`: Brother `M410` turns the pallets and takes Z up first). Where that is in
    /// the program's coordinates is not known.
    fn homed(&self, step: &Step<'a>) -> Vec<String> {
        step.entries
            .iter()
            .flat_map(|(entry, _, _)| self.entries.of(entry).sets.get("home").items())
            .filter_map(|axis| axis.as_str().map(upper))
            .filter(|axis| self.axes.known.contains(axis))
            .collect()
    }

    /// The three linear axes and the last polar point become not known; the rotary axes stay
    /// where the program put them.
    fn forget_path(&mut self) {
        let mut levels = (*self.levels).clone();
        for axis in ["X", "Y", "Z"] {
            if self.pos.contains_key(axis) {
                self.pos.insert(axis, None);
            }
            levels.remove(axis);
        }
        self.levels = Rc::new(levels);
        self.last_polar = None;
    }

    fn set_pole(
        &mut self,
        step: &mut Step<'a>,
        tokens: &[Token],
        moves: &[(String, usize)],
        units: &str,
        entries: &[&'a Json],
        plane: &str,
    ) {
        let pair = match plane_axes(plane) {
            Some(pair) => pair,
            None => {
                self.pole = Rc::new(OrdMap::new());
                return;
            }
        };
        let mut pole: Positions = OrdMap::new();
        for axis in [pair.0, pair.1] {
            pole.insert(axis, self.geo_pos(axis));
        }
        for (axis, place) in moves {
            let token = &tokens[*place];
            let (value, _) = self.value(token, units, entries, None, tokens);
            let value = match value {
                Some(value) => value,
                None => {
                    pole.insert(axis, None);
                    continue;
                }
            };
            if token.incremental {
                let base = position(&pole, axis).cloned();
                pole.insert(axis, base.map(|base| add(&base, &value)));
            } else {
                pole.insert(axis, Some(value));
            }
        }
        let mut known = OrdMap::new();
        for (axis, value) in pole.iter() {
            if let Some(value) = value {
                known.insert(axis, value.clone());
            }
        }
        self.pole = Rc::new(known);
        self.pole_line = step.line;
        self.last_polar = None;
    }

    /// The code only defines points for a later call: every parameter holds positions of another
    /// block, and none is written as an axis word of its own.
    fn defines_points(&self, entry: &Json) -> bool {
        let mut params = crate::code_entry::addressed_params_of(entry).peekable();
        !self.entries.of(entry).sets.is_some()
            && params.peek().is_some()
            && params.all(|param| {
                let address = param.get("address").as_str().unwrap_or("");
                modal::position_of(param) == Some("other") && self.axes.axis_of(address).is_none()
            })
    }

    /// A line of a Klartext pattern definition over several lines: `POS2 (X+10 Y+20 Z+0)`,
    /// `POS2(X+10`.
    fn writes_points(&self, tokens: &[Token]) -> bool {
        if self.interp.code_entry("PATTERN DEF").is_none() {
            return false;
        }
        let shapes = ["POS", "ROW", "PAT", "FRAME", "CIRC", "PITCHCIRC"];
        let words = tokens.iter().filter(|t| !lex::LEAD_KINDS.contains(&t.kind));
        let head: String = words.take(2).map(|t| t.text.to_uppercase()).collect();
        let shape = head.split_once('(').map_or("", |(name, _)| name);
        shapes.contains(&shape.trim_end_matches(|c: char| c.is_ascii_digit()))
    }

    /// The axis words that are a called cycle's own positions (`position: 'other'`).
    pub fn cycle_positions(&self, entries: &[&'a Json]) -> Option<(BTreeSet<String>, String)> {
        for entry in entries {
            let hits: BTreeSet<String> = entry
                .get("params")
                .items()
                .iter()
                .filter(|p| is_dict(p) && modal::position_of(p) == Some("other"))
                .filter_map(|p| p.get("address").as_str().map(upper))
                .filter(|address| self.axes.axis_of(address).is_some())
                .collect();
            if !hits.is_empty() {
                return Some((hits, modal::py_str(entry.get("code"))));
            }
        }
        None
    }

    // -- values ---------------------------------------------------------------

    /// The effective value of a word in `report_units` (degrees for an angle) and, when it
    /// has none, the readings the profile's presets give it. `tokens` are the tokens of the
    /// line the word stands on (the block of a two-block cycle is read from them); `units`
    /// what the modal state says (`mm`, `inch` or unknown).
    pub fn value(
        &mut self,
        token: &Token,
        units: &str,
        entries: &[&'a Json],
        number_class: Option<&str>,
        tokens: &[Token],
    ) -> (Option<Decimal>, Vec<Reading>) {
        let literal = match literal_of(token).0 {
            Some(literal) => literal,
            None => return (None, Vec::new()),
        };
        let cls: Option<String> = match number_class {
            Some(cls) => Some(cls.to_string()),
            None => {
                let cycle_block = modal::block_cycle_of(entries, tokens);
                let address = token.address.as_deref().unwrap_or("");
                let key: ClassKey = (
                    address.to_string(),
                    entries.iter().map(|e| entry_id(e)).collect(),
                    self.interp.feed_unit().to_string(),
                    self.interp.pitch_feed(),
                    cycle_block,
                );
                match self.classes.get(&key) {
                    Some(found) => found.clone(),
                    None => {
                        let found = machine::number_class_of(
                            address,
                            self.profile,
                            self.interp.feed_unit(),
                            entries,
                            self.interp.pitch_feed(),
                            &[],
                            cycle_block,
                        );
                        self.classes.insert(key, found.clone());
                        found
                    }
                }
            }
        };
        let asked = if units.is_empty() { "mm" } else { units };
        let (text, readings) = self.readings.get(&literal, cls.as_deref(), asked);
        let mut value = match dec(text.as_deref()) {
            Some(value) => value,
            None => return (None, readings),
        };
        if matches!(cls.as_deref(), Some("length") | Some("increment"))
            && (units == "mm" || units == "inch")
        {
            let report = self.report_units.as_deref().unwrap_or(units);
            if units == "inch" && report == "mm" {
                value = mul(&value, &inch());
            } else if units == "mm" && report == "inch" {
                value = div(&value, &inch());
            }
        }
        (Some(value), Vec::new())
    }

    fn incremental_of(
        &self,
        address: &str,
        token: &Token,
        function: Option<&str>,
        distance: &str,
    ) -> Option<bool> {
        if self.axes.is_twin(address) || token.incremental || function == Some("incremental") {
            return Some(true);
        }
        if function == Some("absolute") {
            return Some(false);
        }
        match distance {
            "incremental" => Some(true),
            "absolute" => Some(false),
            _ => None,
        }
    }

    /// A block that begins with letters gEdit does not know (`syntax.blockStartWords`, 5d-31):
    /// its words are not read, so where an axis named in it stands is not known behind it. True
    /// when it names one.
    fn unread_block(&mut self, step: &mut Step<'a>, tokens: &[Token]) -> bool {
        let Some(head) = unread::unread_head(tokens) else {
            return false;
        };
        let head = lex::py_strip(&head.text).to_string();
        let mut named: Vec<String> = Vec::new();
        for address in tokens.iter().filter_map(unread::left_address) {
            let address = upper(address);
            let axis = self.axes.axis_of(&address).or_else(|| {
                // `IX+5`: the letter of an incremental word stays in front of its axis.
                let prefix = self
                    .profile
                    .get("syntax")
                    .get("incrementalPrefix")
                    .as_str()?;
                self.axes.axis_of(address.strip_prefix(prefix)?)
            });
            named.extend(axis.map(str::to_string));
        }
        step.unknown_codes = vec![head.clone()];
        if named.is_empty() {
            return false;
        }
        step.kind = "unknown-code";
        self.miss(step, &named, "unknown-code", &head, &head, None);
        for axis in &named {
            self.pos.insert(axis, None);
        }
        self.last_polar = None;
        true
    }

    fn unknown_read(
        &self,
        axis: &str,
        place: usize,
        tokens: &[Token],
        distance: &str,
        kind: &'static str,
    ) -> WordRead {
        let token = &tokens[place];
        let address = upper_opt(&token.address);
        let function = literal_of(token).1;
        WordRead {
            axis: axis.to_string(),
            token: place,
            incremental: self.incremental_of(&address, token, function, distance),
            address,
            function,
            value: None,
            reading: None,
            unknown: Some(kind),
        }
    }

    fn plain_reads(
        &mut self,
        tokens: &[Token],
        moves: &[(String, usize)],
        units: &str,
        entries: &[&'a Json],
        distance: &str,
    ) -> Vec<WordRead> {
        let mut out = Vec::new();
        for (axis, place) in moves {
            let token = &tokens[*place];
            let address = upper_opt(&token.address);
            let (literal, function) = literal_of(token);
            let incremental = self.incremental_of(&address, token, function, distance);
            let (value, unknown) = if literal.is_none() {
                (None, Some("expression"))
            } else {
                let (value, _) = self.value(token, units, entries, None, tokens);
                let unknown = if value.is_some() {
                    None
                } else {
                    Some("machine-dependent")
                };
                (value, unknown)
            };
            out.push(WordRead {
                axis: axis.clone(),
                token: *place,
                address,
                incremental,
                function,
                value,
                reading: None,
                unknown,
            });
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_moves(
        &mut self,
        step: &mut Step<'a>,
        tokens: &[Token],
        moves: &[(String, usize)],
        line: i64,
        units: &str,
        entries: &[&'a Json],
        distance: &str,
    ) -> Positions {
        let mut targets: Positions = OrdMap::new();
        for (axis, place) in moves {
            let token = &tokens[*place];
            let address = upper_opt(&token.address);
            let word = format!("{} (line {})", token.text, line);
            let (literal, function) = literal_of(token);
            let incremental = self.incremental_of(&address, token, function, distance);
            let mut read = WordRead {
                axis: axis.clone(),
                token: *place,
                address: address.clone(),
                incremental,
                function,
                value: None,
                reading: None,
                unknown: None,
            };
            if literal.is_none() {
                self.miss(step, &[axis], "expression", &word, "", None);
                targets.insert(axis, None);
                read.unknown = Some("expression");
                step.reads.push(read);
                continue;
            }
            let (value, readings) = self.value(token, units, entries, None, tokens);
            let mut value = match value {
                Some(value) => value,
                None => {
                    let extra = Extra::Readings {
                        readings,
                        angle: self.axes.angular.contains(axis),
                        units: units.to_string(),
                    };
                    self.miss(step, &[axis], "machine-dependent", &word, "", Some(extra));
                    targets.insert(axis, None);
                    read.unknown = Some("machine-dependent");
                    step.reads.push(read);
                    continue;
                }
            };
            let mut reading: Option<&'static str> = None;
            if self.axes.diameter_words.contains(&address) {
                let mut found = self.interp.diameter_reading(Some(&address));
                let mode = self.interp.diameter().map(|setting| setting.value.as_str());
                if mode == Some("absolute-only") {
                    if let Some(function) = function {
                        // DIAM90: the word's own function decides.
                        found = if function == "absolute" {
                            "diameter"
                        } else {
                            "radius"
                        };
                    }
                }
                if found != "diameter" && found != "radius" {
                    self.miss(step, &[axis], "diameter-unknown", &word, "", None);
                    targets.insert(axis, None);
                    read.unknown = Some("diameter-unknown");
                    step.reads.push(read);
                    continue;
                }
                reading = Some(found);
                if self.axes.lathe_column && found == "radius" {
                    value = mul(&value, &int(2));
                } else if !self.axes.lathe_column && found == "diameter" {
                    value = div(&value, &int(2));
                }
            }
            read.reading = reading;
            let incremental = match incremental {
                Some(incremental) => incremental,
                None => {
                    self.miss(step, &[axis], "distance-unknown", &word, "", None);
                    targets.insert(axis, None);
                    read.unknown = Some("distance-unknown");
                    step.reads.push(read);
                    continue;
                }
            };
            if incremental {
                let base = if targets.contains_key(axis) {
                    position(&targets, axis)
                } else {
                    position(&self.pos, axis)
                };
                match base {
                    None => {
                        let why = if self.unstated.contains(axis) && self.called.is_some() {
                            let key = self.called.clone().unwrap_or_default();
                            self.miss(step, &[axis], "called-program", &word, &key, None);
                            "called-program"
                        } else {
                            self.miss(step, &[axis], "incremental-start", &word, "", None);
                            "incremental-start"
                        };
                        targets.insert(axis, None);
                        read.incremental = Some(true);
                        read.unknown = Some(why);
                        step.reads.push(read);
                        continue;
                    }
                    Some(base) => value = add(base, &value),
                }
            }
            // An axis a called program states is known from here on.
            self.unstated.remove(axis);
            targets.insert(axis, Some(value.clone()));
            read.value = Some(value);
            step.reads.push(read);
        }
        targets
    }

    /// Where `axis` is now, as a coordinate (`None` while not known).
    pub fn geo_pos(&self, axis: &str) -> Option<Decimal> {
        position(&self.pos, axis).map(|value| self.axes.geo(axis, value))
    }

    fn geo(&self, table: &Positions, axis: &str) -> Option<Decimal> {
        position(table, axis).map(|value| self.axes.geo(axis, value))
    }

    // -- the arc direction ------------------------------------------------------

    /// The direction word of the block (Klartext `DR`) and the direction it gives.
    fn direction_word(
        &self,
        words: &OrdMap<usize>,
        tokens: &[Token],
    ) -> (Option<usize>, Option<String>) {
        for address in &self.axes.direction_addresses {
            if let Some(place) = words.get(address) {
                let word = format!(
                    "{}{}",
                    address,
                    tokens[*place].value_text.as_deref().unwrap_or("")
                );
                return (
                    Some(*place),
                    self.axes.direction_of(&word).map(str::to_string),
                );
            }
        }
        (None, None)
    }

    fn motion_direction(&self, motion: Option<&str>) -> Option<String> {
        let entry = self.interp.entry(motion?)?;
        modal::arc_direction_of(entry).map(str::to_string)
    }

    fn helix(pair: (&str, &str), start: &Positions, targets: &Positions) -> Helix {
        targets
            .iter()
            .filter(|(axis, _)| *axis != pair.0 && *axis != pair.1)
            .map(|(axis, value)| {
                (
                    axis.to_string(),
                    (position(start, axis).cloned(), value.clone()),
                )
            })
            .collect()
    }

    fn note_arc(&self, step: &mut Step<'a>, arc: &Arc) {
        if !self.reach_on {
            return;
        }
        for (axis, value) in arc_extremes(arc) {
            if self.axes.known.contains(&axis) {
                let column = self.axes.col(&axis, &value);
                self.reach(step, &axis, column);
            }
        }
    }

    /// The arc of a block is not resolved. `lost`: the axes outside its plane whose end point
    /// is not known either.
    fn arc_miss(
        &self,
        step: &mut Step<'a>,
        pair: Option<(&str, &str)>,
        word: &str,
        key: &str,
        lost: &[String],
    ) {
        let (a, b) = pair.unwrap_or(("X", "Y"));
        let mut axes = vec![a, b];
        axes.extend(
            lost.iter()
                .map(String::as_str)
                .filter(|x| *x != a && *x != b),
        );
        self.miss(step, &axes, "arc", word, key, None);
    }

    // -- arcs -----------------------------------------------------------------

    /// The arc of a block in the active plane, its extremes, or why it is not resolved;
    /// whether the block is an arc at all.
    #[allow(clippy::too_many_arguments)]
    fn arc(
        &mut self,
        step: &mut Step<'a>,
        tokens: &[Token],
        words: &OrdMap<usize>,
        written: &Written<'a>,
        start: &Positions,
        targets: &mut Positions,
        line: i64,
        units: &str,
        entries: &[&'a Json],
        plane: &str,
        moves: &[(String, usize)],
    ) -> bool {
        if self.word_cycle(!moves.is_empty()) {
            return false;
        }
        let word_of = |address: &str| words.get(address).map(|place| &tokens[*place]);
        let codes: Vec<&str> = written.entries.iter().map(|(_, c, _)| c.as_str()).collect();
        let tangent = codes.iter().find(|c| UNRESOLVED_ARCS.contains(c)).copied();
        let (drw, written_direction) = self.direction_word(words, tokens);
        let motion: Option<String> = self.interp.group_code("motion").map(str::to_string);
        let mut direction: Option<String> = None;
        if written_direction.is_some() && tangent.is_none() {
            direction = written_direction;
        } else if tangent.is_none() {
            direction = self.motion_direction(motion.as_deref());
        }
        if tangent.is_none() && direction.is_none() {
            return false;
        }
        if words.contains_key(POLAR_ANGLE) && direction.is_some() {
            return false; // a polar arc: `polar_move` has done it
        }
        let pair = plane_axes(plane);
        let centre_words: Vec<String> = self
            .axes
            .centre_words
            .iter()
            .filter(|w| words.contains_key(w))
            .cloned()
            .collect();
        let in_plane =
            pair.is_some_and(|(a, b)| moves.iter().any(|(axis, _)| axis == a || axis == b));
        let radius_word = RADIUS_WORDS
            .iter()
            .filter_map(|w| word_of(w))
            .find(|token| !zero(token));
        // The radius the arc code in force declares (the Okuma `L`).
        let declared = if tangent.is_none() && radius_word.is_none() {
            motion
                .as_deref()
                .and_then(|motion| declared_radius(self.interp.entry(motion)))
        } else {
            None
        };
        let declared_word = declared
            .as_deref()
            .and_then(word_of)
            .filter(|token| !token.value_text.as_deref().unwrap_or("").is_empty());
        if direction.is_some()
            && drw.is_none()
            && centre_words.is_empty()
            && radius_word.is_none()
            && declared_word.is_none()
            && !in_plane
        {
            return false; // a modal G2 block that moves no axis of the plane: no arc
        }
        let mut lost: Vec<String> = Vec::new();
        let count = self.arc_count(
            &step.reads,
            &mut lost,
            tokens,
            words,
            written,
            start,
            targets,
            motion.as_deref(),
        );
        let name = tangent
            .or(codes.first().copied().filter(|code| !code.is_empty()))
            .or(motion.as_deref().filter(|code| !code.is_empty()))
            .unwrap_or("arc");
        let word = format!("{} (line {})", name, line);
        let (a, b) = match (pair, tangent) {
            (Some(pair), None) => pair,
            _ => {
                self.arc_miss(step, pair, &word, "", &lost);
                return true;
            }
        };
        // Brother: the third centre letter is the height of one turn and makes a cone or a
        // spiral of the arc, as the count word of the code does (CNC-C00 NC programming, 2012,
        // p. 41-45), so the block is left open like one with that word. Only an arc with a
        // count nobody can follow has this form.
        let spiral = motion
            .as_deref()
            .and_then(|motion| self.interp.entry(motion))
            .and_then(|entry| self.entries.of(entry).arc_count)
            .is_some_and(|(_, kind)| kind == ArcCountKind::Unknown)
            && centre_words.iter().any(|w| {
                let axis = centre_axis(w);
                axis != Some(a) && axis != Some(b) && word_of(w).is_some_and(|k| !zero(k))
            });
        let count = if spiral { ArcCount::Unread } else { count };
        let direction = direction.unwrap_or_default();
        if words.contains_key(ANGLE_WORD) && !targets.contains_key(a) && !targets.contains_key(b) {
            // An arc by its centre (or radius) and its opening angle, with no end point.
            self.arc_miss(step, pair, &word, "", &lost);
            for axis in [a, b] {
                if self.pos.contains_key(axis) {
                    targets.insert(axis, None);
                }
            }
            return true;
        }
        let sa = self.geo(start, a);
        let sb = self.geo(start, b);
        let ea = if targets.contains_key(a) {
            self.geo(targets, a)
        } else {
            sa.clone()
        };
        let eb = if targets.contains_key(b) {
            self.geo(targets, b)
        } else {
            sb.clone()
        };
        let (sa, sb, ea, eb) = match (sa, sb, ea, eb) {
            (Some(sa), Some(sb), Some(ea), Some(eb)) => (sa, sb, ea, eb),
            _ => {
                self.arc_miss(step, pair, &word, "", &lost);
                return true;
            }
        };
        let centre: (Decimal, Decimal);
        let mut full = false;
        let form: &'static str;
        if let Some(declared_word) = declared_word {
            // An arc by the radius its code declares (Okuma `G2 X… Z… L…`).
            form = "radius";
            let others = written
                .entries
                .iter()
                .any(|(e, _, _)| e.get("group").as_str() == Some("nonmodal"))
                || tokens
                    .iter()
                    .any(|t| t.kind == Kind::Unknown && !lex::py_strip(&t.text).is_empty());
            let (r, _) = self.value(declared_word, units, entries, Some("length"), tokens);
            let r = match r {
                Some(r)
                    if r > Decimal::zero()
                        && centre_words.is_empty()
                        && !others
                        && targets.contains_key(a)
                        && targets.contains_key(b) =>
                {
                    r
                }
                _ => {
                    self.arc_miss(step, pair, &word, "", &lost);
                    return true;
                }
            };
            centre = match centre_from_radius(&sa, &sb, &ea, &eb, &r, &direction) {
                Some(centre) => centre,
                None => {
                    self.arc_miss(step, pair, &word, "", &lost);
                    return true;
                }
            };
        } else if let Some(radius_word) = radius_word {
            form = "radius";
            let (r, _) = self.value(radius_word, units, entries, Some("length"), tokens);
            let found = r.and_then(|r| centre_from_radius(&sa, &sb, &ea, &eb, &r, &direction));
            centre = match found {
                Some(centre) => centre,
                None => {
                    self.arc_miss(step, pair, &word, "", &lost);
                    return true;
                }
            };
        } else if drw.is_some() {
            form = "pole";
            centre = match (self.pole.get(a), self.pole.get(b)) {
                (Some(ca), Some(cb)) => (ca.clone(), cb.clone()),
                _ => {
                    self.arc_miss(step, pair, &word, "", &lost);
                    return true;
                }
            };
            full = sa == ea && sb == eb;
        } else {
            // Each centre word on its own: incremental from the start point by the profile's
            // `arcCenterMode`, unless a value function says otherwise.
            form = "centre";
            let mut found: OrdMap<Decimal> = OrdMap::new();
            for w in &centre_words {
                let axis = match centre_axis(w) {
                    Some(axis) if axis == a || axis == b => axis,
                    _ => continue,
                };
                let token = match word_of(w) {
                    Some(token) => token,
                    None => continue,
                };
                let (value, _) = self.value(token, units, entries, Some("length"), tokens);
                let mut value = match value {
                    Some(value) => value,
                    None => {
                        self.arc_miss(step, pair, &word, "", &lost);
                        return true;
                    }
                };
                let function = literal_of(token).1;
                let incremental = function == Some("incremental")
                    || (function.is_none() && self.axes.centre_incremental);
                if !incremental && self.axes.diameter_words.contains(axis) {
                    // An absolute centre in the diameter axis is a diameter under DIAMON and
                    // DIAM90 (an incremental one is always a radius).
                    let mode = self.interp.diameter().map(|setting| setting.value.as_str());
                    match centre_reading(&self.interp, axis, mode) {
                        None => {
                            self.arc_miss(step, pair, &word, "", &lost);
                            return true;
                        }
                        Some("diameter") => value = div(&value, &int(2)),
                        Some(_) => {}
                    }
                }
                let from = if axis == a { &sa } else { &sb };
                found.insert(
                    axis,
                    if incremental {
                        add(from, &value)
                    } else {
                        value
                    },
                );
            }
            if found.is_empty() {
                self.arc_miss(step, pair, &word, "", &lost);
                return true;
            }
            for axis in [a, b] {
                if !found.contains_key(axis) {
                    if !self.axes.centre_incremental {
                        self.arc_miss(step, pair, &word, "", &lost);
                        return true;
                    }
                    found.insert(axis, if axis == a { sa.clone() } else { sb.clone() });
                }
            }
            centre = match (found.get(a), found.get(b)) {
                (Some(ca), Some(cb)) => (ca.clone(), cb.clone()),
                _ => {
                    self.arc_miss(step, pair, &word, "", &lost);
                    return true;
                }
            };
            full = sa == ea && sb == eb;
        }
        if turns_unread(word_of(TURNS_WORD)) {
            self.arc_miss(step, pair, &word, TURNS_UNREAD, &lost);
            return true;
        }
        if let Some(turns) = word_of(TURNS_WORD) {
            if let Some(value) = &turns.value {
                if dec(Some(&value.raw)).is_some_and(|turns| !turns.is_zero()) {
                    full = true;
                }
            }
        }
        let helix = PathTracker::helix((a, b), start, targets);
        let turns = match count {
            ArcCount::Once => None,
            ArcCount::Turns(turns) if sa == ea && sb == eb && form == "centre" => Some(turns),
            // Every run after the first starts where an axis written as a position already is.
            ArcCount::Repeats(turns, true) if sa == ea && sb == eb && form == "centre" => {
                Some(turns)
            }
            _ => {
                self.arc_miss(step, pair, &word, COUNT_UNREAD, &lost);
                return true;
            }
        };
        let arc = Arc {
            line,
            plane: (a.to_string(), b.to_string()),
            direction,
            form,
            centre,
            start: (sa, sb),
            end: (ea, eb),
            full,
            turns,
            sweep: None,
            helix,
        };
        self.note_arc(step, &arc);
        step.arc = Some(arc);
        true
    }

    /// How often the arc of a block runs or how many turns it makes, by the count word of its
    /// code ([`crate::code_entry::CodeEntry::arc_count`]). A block that runs again goes on from
    /// where it ended: an axis written as an increment ends that many increments further.
    #[allow(clippy::too_many_arguments)]
    fn arc_count(
        &self,
        reads: &[WordRead],
        lost: &mut Vec<String>,
        tokens: &[Token],
        words: &OrdMap<usize>,
        written: &Written<'a>,
        start: &Positions,
        targets: &mut Positions,
        motion: Option<&str>,
    ) -> ArcCount {
        let entry = match motion.and_then(|motion| self.interp.entry(motion)) {
            Some(entry) => self.entries.of(entry),
            None => return ArcCount::Once,
        };
        let described = |entry: &Json, word: &str| {
            crate::code_entry::addressed_params_of(entry)
                .any(|param| param.get("address").as_str().map(upper).as_deref() == Some(word))
        };
        let (address, kind) = match entry.arc_count {
            Some((address, kind)) => (upper(address), kind),
            None => {
                let foreign = |word: &str| {
                    let mut others = written.entries.iter().filter(|(e, _, _)| *e != entry.json);
                    others.any(|(e, _, _)| described(e, word) || self.entries.of(e).calls())
                };
                let strange = entry.sets.text("path") == Some("arc")
                    && COUNT_WORDS.iter().any(|word| {
                        words.contains_key(word) && !described(entry.json, word) && !foreign(word)
                    });
                return if strange {
                    ArcCount::Unread
                } else {
                    ArcCount::Once
                };
            }
        };
        let token = match words.get(&address) {
            Some(place) => &tokens[*place],
            None => return ArcCount::Once,
        };
        let count = count_of(token);
        if kind == ArcCountKind::Turns {
            return match count {
                Some(1) => ArcCount::Once,
                Some(count) => ArcCount::Turns(count),
                None => ArcCount::Unread,
            };
        }
        if count == Some(1) {
            return ArcCount::Once;
        }
        let count = count.filter(|_| kind == ArcCountKind::Repeat);
        let mut increments = true;
        let axes: Vec<String> = targets.keys().map(str::to_string).collect();
        for axis in axes {
            let read = reads.iter().rev().find(|read| read.axis == axis);
            let incremental = read.is_some_and(|read| read.incremental == Some(true));
            let (from, to) = (position(start, &axis), position(targets, &axis));
            if !incremental {
                increments &= from.is_some() && from == to;
                continue;
            }
            let end = match (from, to, count) {
                (Some(from), Some(to), Some(count)) => {
                    Some(add(from, &mul(&sub(to, from), &int(count))))
                }
                _ => None,
            };
            if end.is_none() && to.is_some() {
                lost.push(axis.clone());
            }
            targets.insert(&axis, end);
        }
        match count {
            Some(count) => ArcCount::Repeats(count, increments),
            None => ArcCount::Unread,
        }
    }

    /// The word that runs an arc block again ([`CodeEntries::repeat_word`], Haas `L`) in a block
    /// with a straight move (`G91 G1 X10. L3`). The Haas pages at hand give `L` to arcs, cycles
    /// and calls (training book V1.3, p. 20-38 and 56; manual 96-0107, p. 173) and none to `G0`
    /// and `G1` (p. 11), so where an increment ends is open. A position is reached all the same.
    fn straight_repeat(
        &self,
        step: &mut Step<'a>,
        tokens: &[Token],
        words: &OrdMap<usize>,
        written: &Written<'a>,
        targets: &mut Positions,
    ) {
        let word = match &self.repeat_word {
            Some(word) => word.as_str(),
            None => return,
        };
        let token = match words.get(word) {
            Some(place) => &tokens[*place],
            None => return,
        };
        // The word of another code of the block: a call, a pocket, a data line.
        let owned = written.entries.iter().any(|(e, _, _)| {
            let entry = self.entries.of(e);
            let described = crate::code_entry::addressed_params_of(e)
                .any(|param| param.get("address").as_str().map(upper).as_deref() == Some(word));
            entry.calls() || (described && entry.arc_count.is_none())
        });
        let count = count_of(token);
        if owned || count == Some(1) {
            return;
        }
        let mut axes: Vec<String> = Vec::new();
        for read in &mut step.reads {
            let placed = read.incremental == Some(false) && count.is_some();
            if placed || read.unknown.is_some() {
                continue;
            }
            read.value = None;
            read.unknown = Some("repeat");
            targets.insert(&read.axis, None);
            axes.push(read.axis.clone());
        }
        if !axes.is_empty() {
            let detail = format!("{} (line {})", lex::py_strip(&token.text), step.line);
            self.miss(step, &axes, "repeat", &detail, "", None);
        }
    }

    /// A cycle written as a word (`sets.cycle: 'start'`: the ISO drilling cycles) runs in the
    /// block, written there or in force. `moves`: whether the block moves an axis.
    pub fn word_cycle(&self, moves: bool) -> bool {
        let mut running = self.interp.block_flags().cycle.filter(|c| !c.is_empty());
        if running.is_none() && moves {
            running = self.interp.active_cycle().map(str::to_string);
        }
        let running = match running {
            Some(running) => running,
            None => return false,
        };
        // An address letter and a number (`G81`), not a named call (`CYCLE81`).
        if !is_word_code_text(&running) || head_of_text(&running).chars().count() != 1 {
            return false;
        }
        self.interp
            .entry(&running)
            .is_some_and(|entry| self.entries.of(entry).sets.text("cycle") == Some("start"))
    }

    /// The words of a block that runs a cycle written as a word, as the control reads them
    /// (`cycle_words`).
    #[allow(clippy::too_many_arguments)]
    fn cycle_words(
        &mut self,
        step: &mut Step<'a>,
        tokens: &[Token],
        words: &OrdMap<usize>,
        targets: &mut Positions,
        start: &Positions,
        line: i64,
        plane: &str,
    ) {
        let running = match self
            .interp
            .block_flags()
            .cycle
            .filter(|c| !c.is_empty())
            .or_else(|| self.interp.active_cycle().map(str::to_string))
        {
            Some(running) => running,
            None => return,
        };
        let entry = self.interp.entry(&running);
        let normal = plane_normal(plane);
        let label = format!("{} (line {})", running, line);
        let repeat = entry
            .and_then(|entry| self.entries.of(entry).repeat)
            .map(upper);
        let token = repeat
            .as_deref()
            .and_then(|address| words.get(address))
            .map(|place| &tokens[*place]);
        let mut count: Option<i64> = Some(1);
        if let Some(token) = token {
            count = token
                .value
                .as_ref()
                .map(lex::decimal_of)
                .filter(|number| {
                    !(number.is_negative() && !number.is_zero()) && number.is_integral()
                })
                .and_then(|number| number.to_i64())
                .filter(|count| *count <= MAX_REPEAT);
        }
        let pair: Vec<&str> = match plane_axes(plane) {
            Some((a, b)) => vec![a, b],
            None => Vec::new(),
        };
        if count == Some(0) {
            // Drills nothing. Whether the tool goes to the position the block writes, the manuals
            // do not say.
            let mut blind: Vec<String> = Vec::new();
            for axis in pair {
                if position(targets, axis).is_some() {
                    targets.insert(axis, None);
                    blind.push(axis.to_string());
                }
            }
            if let Some(normal) = normal {
                // The holes of the blocks that follow go to this depth, and they cannot be placed
                // as long as the position is not known.
                if position(targets, normal).is_some() && !blind.is_empty() {
                    blind.push(normal.to_string());
                }
                targets.remove(normal);
            }
            if let Some((last, others)) = blind.split_last() {
                let others: Vec<String> = others.iter().map(|a| self.axes.label(a)).collect();
                let names = format!("{} and {}", others.join(", "), self.axes.label(last));
                let names = if others.is_empty() {
                    self.axes.label(last)
                } else {
                    names
                };
                let names = Extra::Names(names);
                self.miss(step, &blind, "cycle", &label, &running, Some(names));
            }
            return;
        }
        let read_of = |axis: &str| step.reads.iter().rev().find(|r| r.axis == axis);
        if let Some(normal) = normal {
            let incremental = read_of(normal).is_some_and(|r| r.incremental == Some(true));
            if incremental && position(targets, normal).is_some() {
                targets.insert(normal, None);
                let names = Extra::Names(self.axes.label(normal));
                self.miss(step, &[normal], "cycle", &label, &running, Some(names));
            }
        }
        if count == Some(1) {
            return;
        }
        let mut blind: Vec<String> = Vec::new();
        for axis in pair {
            let incremental = step
                .reads
                .iter()
                .rev()
                .find(|r| r.axis == axis)
                .is_some_and(|r| r.incremental == Some(true));
            let (value, base) = match (position(targets, axis), position(start, axis)) {
                (Some(value), Some(base)) if incremental => (value.clone(), base.clone()),
                _ => continue,
            };
            let count = match count {
                Some(count) => count,
                None => {
                    targets.insert(axis, None);
                    blind.push(axis.to_string());
                    continue;
                }
            };
            let step_by = sub(&value, &base);
            for i in 1..count {
                self.reach(step, axis, add(&base, &mul(&step_by, &int(i))));
            }
            targets.insert(axis, Some(add(&base, &mul(&step_by, &int(count)))));
        }
        if !blind.is_empty() {
            let names: Vec<String> = blind.iter().map(|a| self.axes.label(a)).collect();
            let names = Extra::Names(names.join(" and "));
            self.miss(step, &blind, "cycle", &label, &running, Some(names));
        }
    }

    // -- polar moves ----------------------------------------------------------

    /// A move about the pole: its end point, and for `CP` the arc and its extremes.
    #[allow(clippy::too_many_arguments)]
    fn polar_move(
        &mut self,
        step: &mut Step<'a>,
        tokens: &[Token],
        words: &OrdMap<usize>,
        written: &Written<'a>,
        start: &Positions,
        targets: &mut Positions,
        line: i64,
        units: &str,
        entries: &[&'a Json],
        plane: &str,
    ) {
        let pair = plane_axes(plane);
        let first = written.entries.first().map(|(_, code, _)| code.as_str());
        let word = format!("{} (line {})", first.unwrap_or(POLAR_ANGLE), line);
        let a_word = words.get(POLAR_ANGLE).map(|place| &tokens[*place]);
        let r_word = words.get(POLAR_RADIUS).map(|place| &tokens[*place]);
        let (_, direction) = self.direction_word(words, tokens);

        macro_rules! fail {
            () => {{
                let (fa, fb) = pair.unwrap_or(("X", "Y"));
                self.miss(step, &[fa, fb], "polar", &word, "", None);
                for axis in [fa, fb] {
                    if self.axes.known.contains(axis) {
                        targets.insert(axis, None);
                    }
                }
                self.last_polar = None;
                return;
            }};
        }

        let (a, b) = match pair {
            Some(pair) => pair,
            None => fail!(),
        };
        let (ca, cb) = match (self.pole.get(a), self.pole.get(b)) {
            (Some(ca), Some(cb)) => (ca.clone(), cb.clone()),
            _ => fail!(),
        };
        let sa = self.geo(start, a);
        let sb = self.geo(start, b);
        let mut angle: Option<Decimal> = None;
        let mut radius: Option<Decimal> = None;
        if let Some(a_word) = a_word {
            angle = self.value(a_word, units, entries, Some("angle"), tokens).0;
            if angle.is_none() {
                fail!();
            }
        }
        if let Some(r_word) = r_word {
            radius = self.value(r_word, units, entries, Some("length"), tokens).0;
            if radius.is_none() {
                fail!();
            }
        }
        let (ea, eb);
        let mut the_arc: Option<Arc> = None;
        if let Some(direction) = direction {
            // `CP`: around the pole from where the tool is, the radius its distance to it.
            let (sa, sb, angle) = match (sa, sb, angle) {
                (Some(sa), Some(sb), Some(angle)) => (sa, sb, angle),
                _ => fail!(),
            };
            let r = distance(&sub(&sa, &ca), &sub(&sb, &cb));
            let t0 = Decimal::parse(&float_repr(angle_of(&sub(&sb, &cb), &sub(&sa, &ca))))
                .unwrap_or_else(Decimal::zero);
            let (sweep, end_angle) = if a_word.is_some_and(|token| token.incremental) {
                (Some(angle.to_f64()), add(&t0, &angle))
            } else {
                (None, angle)
            };
            let (dx, dy) = polar_point(&r, &end_angle);
            ea = add(&ca, &dx);
            eb = add(&cb, &dy);
            let arc = Arc {
                line,
                plane: (a.to_string(), b.to_string()),
                direction,
                form: "polar",
                centre: (ca.clone(), cb.clone()),
                start: (sa, sb),
                end: (ea.clone(), eb.clone()),
                full: false,
                turns: None,
                sweep,
                helix: Vec::new(),
            };
            self.note_arc(step, &arc);
            the_arc = Some(arc);
            self.last_polar = Some((r.clone(), end_angle.clone()));
            step.polar = Some(Polar {
                line,
                plane: (a.to_string(), b.to_string()),
                pole: (ca, cb),
                radius: r,
                angle: end_angle,
                arc: true,
            });
        } else {
            let last = self.last_polar.clone();
            let radius = if radius.is_none() || r_word.is_some_and(|token| token.incremental) {
                match &last {
                    None => fail!(),
                    Some(last) => add(&last.0, &radius.unwrap_or_else(Decimal::zero)),
                }
            } else {
                radius.unwrap_or_else(Decimal::zero)
            };
            let angle = if angle.is_none() || a_word.is_some_and(|token| token.incremental) {
                match &last {
                    None => fail!(),
                    Some(last) => add(&last.1, &angle.unwrap_or_else(Decimal::zero)),
                }
            } else {
                angle.unwrap_or_else(Decimal::zero)
            };
            let (dx, dy) = polar_point(&radius, &angle);
            ea = add(&ca, &dx);
            eb = add(&cb, &dy);
            self.last_polar = Some((radius.clone(), angle.clone()));
            step.polar = Some(Polar {
                line,
                plane: (a.to_string(), b.to_string()),
                pole: (ca, cb),
                radius,
                angle,
                arc: false,
            });
        }
        targets.insert(a, Some(self.axes.col(a, &ea)));
        targets.insert(b, Some(self.axes.col(b, &eb)));
        if let Some(mut arc) = the_arc {
            arc.helix = PathTracker::helix((a, b), start, targets);
            step.arc = Some(arc);
        }
    }

    // -- cycles ---------------------------------------------------------------

    /// A cycle whose tool leaves the position of its block in the working plane: one written as a
    /// word with a length along the plane (`lengthAlong`: the radius of a circular pocket, Haas
    /// `G12`; the circle or the row of a hole pattern, `G70`, `G72`), or a hole pattern with
    /// positions of its own (Mazak `G34.1`) while a cycle is in force. A pattern leaves the tool
    /// at its last hole, and drills to the depth of the cycle before it. So does a call that runs
    /// the cycle at points defined elsewhere (Klartext `CYCL CALL PAT`). Where no code says which
    /// plane is in force, none of X, Y and Z is known.
    fn beside_position(
        &mut self,
        step: &mut Step<'a>,
        tokens: &[Token],
        written: &Written<'a>,
        line: i64,
        plane: &str,
    ) {
        let word = |address: &str| {
            tokens.iter().any(|t| {
                t.kind == Kind::Word
                    && upper_opt(&t.address) == address
                    && !t.value_text.as_deref().unwrap_or("").is_empty()
            })
        };
        let known = plane_axes(plane);
        let (a, b) = known.unwrap_or(("X", "Y"));
        let in_cycle = self.interp.active_cycle().is_some_and(|c| !c.is_empty());
        let mut found: Option<(&str, bool)> = None;
        for (entry, code, kind) in &written.entries {
            if *kind == Kind::Keyword && found.is_none() && self.calls_points(entry, &word) {
                found = Some((code, false));
            }
            if *kind != Kind::Word || found.is_some() {
                continue;
            }
            let starts = self.entries.of(entry).sets.text("cycle") == Some("start");
            let params: Vec<(String, &'a Json)> = crate::code_entry::addressed_params_of(entry)
                .filter_map(|param| Some((upper(param.get("address").as_str()?), param)))
                .collect();
            let own = |(_, param): &(String, &Json)| modal::position_of(param) == Some("other");
            if starts
                && params.iter().any(|(address, param)| {
                    param.get("lengthAlong").as_str() == Some("plane") && word(address)
                })
            {
                found = Some((code, false));
            } else if !starts
                && in_cycle
                && [a, b]
                    .iter()
                    .all(|axis| params.iter().any(|p| p.0 == *axis && own(p)))
                && params.iter().any(|p| own(p) && word(&p.0))
            {
                found = Some((code, true));
            }
        }
        let Some((code, pattern)) = found else {
            return;
        };
        // The positions a pattern with its own ones writes are reported already.
        let mut axes: Vec<&str> = [a, b]
            .into_iter()
            .filter(|axis| !(pattern && word(axis) && known.is_some()))
            .collect();
        if known.is_none() {
            axes.push("Z");
        }
        if let Some(normal) = plane_normal(plane).filter(|normal| !word(normal)) {
            axes.push(normal);
        }
        let key = format!("{}{}", LEAVES_POSITION, code);
        let detail = format!("{} (line {})", code, line);
        self.miss(step, &axes, "cycle", &detail, &key, None);
        let lost: &[&str] = if known.is_some() {
            &[a, b]
        } else {
            &["X", "Y", "Z"]
        };
        for axis in lost {
            if self.pos.contains_key(axis) {
                self.pos.insert(axis, None);
            }
        }
    }

    /// The block runs the cycle at the points of a pattern (`CYCL CALL PAT`): positions of the
    /// call that the block itself does not write.
    fn calls_points(&self, entry: &Json, written: &dyn Fn(&str) -> bool) -> bool {
        let own = |param: &Json| {
            let address = param.get("address").as_str().unwrap_or("");
            let other = modal::position_of(param) == Some("other");
            (other && self.axes.axis_of(address).is_some()).then(|| written(address))
        };
        let own: Vec<bool> = crate::code_entry::addressed_params_of(entry)
            .filter_map(own)
            .collect();
        self.entries.of(entry).sets.text("cycle") == Some("call")
            && !own.is_empty()
            && own.iter().all(|written| !written)
    }

    /// What a block that runs a cycle leaves behind, and what of it is not resolved.
    fn after_cycle(
        &mut self,
        step: &mut Step<'a>,
        written: &Written<'a>,
        has_moves: bool,
        moves: &[(String, usize)],
        line: i64,
        plane: &str,
    ) {
        let block_cycle = self.interp.block_flags().cycle.filter(|c| !c.is_empty());
        let active = self
            .interp
            .active_cycle()
            .filter(|c| !c.is_empty())
            .map(str::to_string);
        let running: Option<String> = match (&block_cycle, &active) {
            (Some(cycle), _) => Some(cycle.clone()),
            (None, Some(active)) if has_moves => Some(active.clone()),
            _ => None,
        };
        step.cycle = running.clone();
        let running = match running {
            Some(running) => running,
            None => {
                let no_defined = self.interp.defined_cycle().is_none();
                for (entry, code, _) in &written.entries {
                    let cycle = self.entries.of(entry).sets.text("cycle");
                    if matches!(cycle, Some("call") | Some("call-modal")) && no_defined {
                        let detail = format!(
                            "{} (line {}), with no cycle the database describes defined",
                            code, line
                        );
                        self.cycle_miss(step, &detail, code, plane);
                    }
                }
                if let (Some(call), true, true) = (
                    self.interp.modal_call().map(str::to_string),
                    no_defined,
                    has_moves,
                ) {
                    let detail = format!(
                        "{} (line {}), with no cycle the database describes defined",
                        call, line
                    );
                    self.cycle_miss(step, &detail, &call, plane);
                }
                return;
            }
        };
        let entry = self.interp.entry(&running);
        let cycle = if self.interp.is_undescribed(&running) {
            Some("define")
        } else {
            entry.and_then(|entry| self.entries.of(entry).sets.text("cycle"))
        };
        if !matches!(cycle, Some("start") | Some("define")) {
            return; // a thread move (`G32`) is a move, not a cycle
        }
        let normal = plane_normal(plane);
        let mut forget: BTreeSet<String> = BTreeSet::new();
        if plane == "XY" {
            if self.pos.contains_key("Z") {
                forget.insert("Z".to_string());
            }
        } else {
            forget.extend(moves.iter().map(|(axis, _)| axis.clone()));
            forget.extend(self.plane_axes(plane));
            if let Some(normal) = normal {
                forget.insert(normal.to_string());
            }
        }
        if cycle == Some("start") {
            // A drilling axis beside Z (`W`) goes back up with the tool.
            forget.extend(
                moves
                    .iter()
                    .map(|(axis, _)| axis)
                    .filter(|axis| parallel_axis(axis).is_some())
                    .cloned(),
            );
        }
        for axis in &forget {
            if self.pos.contains_key(axis) {
                self.pos.insert(axis, None);
            }
        }
        // Where the cycle's positions are its parameters (a defined cycle, a call with
        // arguments), the depth it works to is in none of the block's axis words.
        let modal_cycle = self.interp.active_cycle_at().cloned();
        let made_modal = block_cycle.as_deref() == Some(running.as_str())
            && modal_cycle.as_ref().map(|c| c.code.as_str()) == Some(running.as_str())
            && !written.entries.iter().any(|(_, c, _)| *c == running);
        let as_call = written
            .entries
            .iter()
            .any(|(_, c, kind)| *kind == Kind::Call && *c == running);
        let with_params = cycle == Some("define") || (entry.is_some() && (as_call || made_modal));
        if plane == "XY" && !forget.is_empty() {
            // The cycle leaves Z at its start level or at its retract plane: both are levels
            // the program wrote when the level it started from was known.
            let code = entry
                .map(|entry| modal::py_str(entry.get("code")))
                .unwrap_or_else(|| "None".to_string());
            let levels_written = !with_params || self.cycle_levels.get(&code) == Some(&true);
            let known_before = position(&step.before, "Z").is_some() || step.levels.contains("Z");
            let mut levels = (*self.levels).clone();
            if levels_written && known_before {
                levels.extend(forget.iter().cloned());
            } else {
                levels.retain(|axis| !forget.contains(axis));
            }
            self.levels = Rc::new(levels);
        } else if !self.levels.is_empty() {
            let levels: BTreeSet<String> = self
                .levels
                .iter()
                .filter(|axis| !forget.contains(*axis))
                .cloned()
                .collect();
            self.levels = Rc::new(levels);
        }
        self.last_polar = None;
        if with_params {
            let at = if cycle == Some("define") {
                self.interp.defined_cycle().map(|defined| defined.line)
            } else if made_modal {
                modal_cycle.as_ref().map(|modal| modal.line)
            } else {
                Some(line)
            };
            let at = at.filter(|at| *at != 0).unwrap_or(line);
            let detail = format!("{} (line {})", running, at);
            self.cycle_miss(step, &detail, &running, plane);
        }
    }

    fn cycle_miss(&self, step: &mut Step<'a>, detail: &str, key: &str, plane: &str) {
        let axes: Vec<String> = if plane == "XY" {
            vec!["Z".to_string()]
        } else {
            self.plane_axes(plane)
        };
        let axes: Vec<String> = axes
            .into_iter()
            .filter(|axis| self.axes.known.contains(axis))
            .collect();
        let labels: Vec<String> = axes.iter().map(|axis| self.axes.label(axis)).collect();
        let label = if labels.is_empty() {
            "tool-axis".to_string()
        } else {
            labels.join(" and ")
        };
        self.miss(step, &axes, "cycle", detail, key, Some(Extra::Names(label)));
    }

    // -- the flow of the program ------------------------------------------------

    fn snap(
        &self,
        line: i64,
        fp: &Json,
        unsure: &BTreeSet<String>,
        unwritten: &BTreeSet<String>,
    ) -> Snap {
        Snap {
            line,
            pos: self.pos.clone(),
            pole: (*self.pole).clone(),
            fp: fp.clone(),
            unsure: unsure.clone(),
            unwritten: unwritten.clone(),
            levels: self.levels.clone(),
            at: self.here(),
            ways: self.flow.ways.clone(),
        }
    }

    /// The axes (and `pole`) not known where two ways meet.
    fn differ(&self, a: &Snap, unsure: &BTreeSet<String>) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = a.unsure.union(unsure).cloned().collect();
        for axis in &self.axes.order {
            if position(&a.pos, axis) != position(&self.pos, axis) {
                out.insert(axis.clone());
            }
        }
        if !same_pole(&a.pole, &self.pole) {
            out.insert("pole".to_string());
        }
        out
    }

    /// Where two ways meet, an axis stands at a level the program wrote only when it does on
    /// both (or is known on the other).
    fn merge_levels(&mut self, a: &Snap) {
        if !self.levels.is_empty() {
            let kept: BTreeSet<String> = self
                .levels
                .iter()
                .filter(|x| position(&a.pos, x).is_some() || a.levels.contains(*x))
                .cloned()
                .collect();
            self.levels = Rc::new(kept);
        }
    }

    /// Before the interpreter reads the line: the labels it defines, and a skip mark.
    fn flow_before(&mut self, tokens: &[Token], line: i64) {
        self.flow.events.clear();
        self.flow.skip = None;
        let names = self.flow.defined(tokens);
        let skip = tokens.iter().any(|token| token.kind == Kind::Skip)
            || self.drill.is_some() && mid_skip::place(self.profile, tokens).is_some();
        let any_named = names.iter().any(|name| !is_number_name(name));
        if !(any_named || skip || (!self.flow.pending.is_empty() && !names.is_empty())) {
            if self.flow.jumps {
                for name in &names {
                    self.flow.note_number(name, line);
                }
                if !names.is_empty() && self.joins.contains(&line) {
                    let fp = self.interp.fingerprint();
                    let snap = self.snap(line, &fp, &self.flow.unsure, &self.flow.unwritten);
                    self.flow.joined.insert(line, Rc::new(snap));
                }
            }
            return;
        }
        let fp = self.interp.fingerprint();
        let mut unsure = (*self.flow.unsure).clone();
        let mut unwritten = (*self.flow.unwritten).clone();
        for name in &names {
            for jump in self.flow.pending.remove(name).unwrap_or_default() {
                let diff = self.differ(&jump, &unsure);
                unsure.extend(diff);
                self.merge_levels(&jump);
                self.join_ways(&jump);
                unwritten.extend(jump.unwritten.iter().cloned());
                if jump.fp != fp {
                    self.flow.events.push(FlowEvent {
                        kind: "modal",
                        line: jump.line,
                        axes: Vec::new(),
                        detail: name.clone(),
                        ways: Ways::default(),
                    });
                }
            }
            if !is_number_name(name) {
                let snap = self.snap(line, &fp, &unsure, &unwritten);
                self.flow.labels.insert(name.clone(), Rc::new(snap));
                self.flow.recording = true;
            } else if self.flow.jumps {
                self.flow.note_number(name, line);
                if self.joins.contains(&line) {
                    let snap = self.snap(line, &fp, &unsure, &unwritten);
                    self.flow.joined.insert(line, Rc::new(snap));
                }
            }
        }
        if skip {
            self.flow.skip = Some(self.snap(line, &fp, &unsure, &unwritten));
        }
        if unsure != *self.flow.unsure {
            self.flow.unsure = Rc::new(unsure);
        }
        if unwritten != *self.flow.unwritten {
            self.flow.unwritten = Rc::new(unwritten);
        }
    }

    /// A code of the block turns the rotary axes (`_Flow.turns_rotary`).
    fn turns_rotary(&self, step: &Step<'a>, block: &[(&'a Json, String, Kind)]) -> bool {
        for (entry, code, _) in &step.entries {
            if !entry.get("positionsRotary").is_true() {
                continue;
            }
            let over = if block.is_empty() {
                &step.entries[..]
            } else {
                block
            };
            if self.untilted(entry, over) {
                continue;
            }
            let params = entry.get("params").items();
            // A code that turns the rotary axes only in a block that writes one of these
            // parameters.
            let turning: Vec<String> = params
                .iter()
                .filter(|p| is_dict(p) && p.get("turnsRotary").is_true())
                .filter_map(|p| p.get("address").as_str().map(upper))
                .collect();
            if !turning.is_empty() {
                let written = |address: &String| {
                    step.tokens.iter().any(|t| {
                        t.kind == Kind::Word
                            && !t.address.as_deref().unwrap_or("").is_empty()
                            && !t.value_text.as_deref().unwrap_or("").is_empty()
                            && upper_opt(&t.address) == *address
                    })
                };
                if turning.iter().any(written) {
                    return true;
                }
                continue;
            }
            let keep: Vec<usize> = params
                .iter()
                .enumerate()
                .filter(|(_, p)| is_dict(p) && p.get("keepsRotary").is_true())
                .map(|(i, _)| i)
                .collect();
            if keep.is_empty() {
                return true;
            }
            let token = step.tokens.iter().find(|t| {
                let address = t.address.as_deref().unwrap_or("");
                t.kind == Kind::Call
                    && match self.interp.entry(address) {
                        Some(found) => canonical(found, address) == *code,
                        None => address == code,
                    }
            });
            let token = match token {
                Some(token) => token,
                None => continue, // written without its arguments: a reset
            };
            let args = split_args(token.value_text.as_deref().unwrap_or(""));
            if args.iter().all(String::is_empty) {
                continue; // `CYCLE800()`
            }
            if keep
                .iter()
                .any(|i| args.get(*i).is_some_and(|arg| written_zero(arg)))
            {
                continue;
            }
            return true;
        }
        false
    }

    /// `block` writes a frame code of `entry`'s group and no frame of that group is open
    /// after it (`_Flow.untilted`).
    fn untilted(&self, entry: &Json, block: &[(&'a Json, String, Kind)]) -> bool {
        let group = match entry.get("group").as_str() {
            Some(group) if !group.is_empty() => group,
            _ => return false,
        };
        if !block
            .iter()
            .any(|(e, _, _)| e.get("group").as_str() == Some(group) && modal::frame_of(e).is_some())
        {
            return false;
        }
        for frame in self.interp.open_frames() {
            match self.interp.entry(&frame.code) {
                None => return false,
                Some(opened) if opened.get("group").as_str() == Some(group) => return false,
                Some(_) => {}
            }
        }
        true
    }

    /// After the block: what it wrote, and the flow codes it carries.
    fn flow_after(&mut self, step: &mut Step<'a>, line: i64) {
        step.unsure = self.flow.unsure.clone();
        step.unwritten = self.flow.unwritten.clone();
        if self.drill.is_some() {
            self.ways_after(step, line);
        }
        let mut events = std::mem::take(&mut self.flow.events);
        let before_unsure = self.flow.unsure.clone();
        let mut unsure = (*self.flow.unsure).clone();
        let mut unwritten = (*self.flow.unwritten).clone();
        if step.kind == "move" || step.kind == "frame" {
            for read in &step.reads {
                // Written: any word but an increment from a start nobody knows.
                if !(read.incremental == Some(true) && read.value.is_none()) {
                    unwritten.remove(&read.axis);
                }
                if read.incremental == Some(false) && read.value.is_some() {
                    unsure.remove(&read.axis);
                    if self.flow.rotary.contains(&read.axis) {
                        // The program writes its rotary axes back: one it has never written
                        // is taken for one this machine does not have.
                        for axis in &self.flow.rotary {
                            if unwritten.contains(axis) {
                                unsure.remove(axis);
                            }
                        }
                    }
                }
            }
        }
        if step.kind == "machine"
            || (step.kind == "frame"
                && (self.interp.machine_system().is_some() || self.interp.other_system().is_some()))
        {
            for (axis, _) in &step.moves {
                unwritten.insert(axis.clone());
            }
        }
        unwritten.extend(self.homed(step));
        if let Some(polar) = &step.polar {
            // A move about the pole: known when the pole is, and when it does not build on
            // the polar point before it while that one was not.
            let builds = [POLAR_ANGLE, POLAR_RADIUS]
                .iter()
                .any(|word| step.word(word).is_none_or(|token| token.incremental));
            let plane = [&polar.plane.0, &polar.plane.1];
            let keep = unsure.contains("pole")
                || (builds && plane.iter().any(|axis| before_unsure.contains(*axis)));
            for axis in plane {
                if keep {
                    unsure.insert(axis.clone());
                } else {
                    unsure.remove(axis);
                    unwritten.remove(axis);
                }
            }
        }
        if step.kind == "pole" {
            let absolute: BTreeSet<&String> = step
                .reads
                .iter()
                .filter(|r| r.incremental == Some(false) && r.value.is_some())
                .map(|r| &r.axis)
                .collect();
            if absolute.len() >= 2 {
                unsure.remove("pole");
            } else if self.axes.order.iter().any(|axis| unsure.contains(axis)) {
                unsure.insert("pole".to_string());
            } else {
                unsure.remove("pole");
            }
        }
        let block: Vec<(&'a Json, String, Kind)> = if self.flow.carry.is_empty() {
            step.entries.clone()
        } else {
            let mut block = self.flow.carry.clone();
            block.extend(step.entries.iter().cloned());
            block
        };
        if self.flow.rotary_codes && !self.flow.rotary.is_empty() && self.turns_rotary(step, &block)
        {
            unsure.extend(self.flow.rotary.iter().cloned());
        }
        // The entries of a block written over several lines (Klartext `~`), for its next line.
        self.flow.carry = if step.tokens.iter().any(|t| t.kind == Kind::Continuation) {
            block
        } else {
            Vec::new()
        };
        let part = self.optional(step);
        if let (Some(mut skipped), Some(part)) = (self.flow.skip.take(), part) {
            let mut diff = self.differ(&skipped, &BTreeSet::new());
            if !part.codes {
                // The words before the `/` always run.
                diff.retain(|axis| part.axes.contains(axis));
                skipped.unwritten.retain(|axis| part.axes.contains(axis));
                if let (Some(there), Some(here)) = (&mut skipped.at, self.here()) {
                    *there = Stand {
                        level: if part.axes.contains("Z") {
                            there.level.take()
                        } else {
                            here.level
                        },
                        feed: if part.words {
                            there.feed.take()
                        } else {
                            here.feed
                        },
                        ..here
                    };
                }
            }
            unsure.extend(diff);
            if part.codes || !part.axes.is_empty() {
                self.merge_levels(&skipped);
            }
            unwritten.extend(skipped.unwritten.iter().cloned());
            self.skipped_cycle(step, skipped.at.as_ref().and_then(|at| at.running));
            if self.drill.is_some() {
                // Cycle data that can be skipped is refused where it stands, but not above a
                // selection, nor a `G80` with no cycle on: `/G80 G0 Z20.` leaves another level.
                let above = self.first_recorded.is_none();
                let on = skipped.at.as_ref().is_some_and(|at| at.running.is_some());
                let behind = self.codes_behind(step);
                let data = step.entries.iter().any(|(entry, code, _)| {
                    let cycle = self.entries.of(entry).sets.get("cycle");
                    behind.as_ref().is_none_or(|codes| codes.contains(code))
                        && !cycle.is_null()
                        && (on || cycle.as_str() != Some("cancel"))
                });
                let stood = skipped.at.clone().filter(|_| above || !data);
                if let Some(held) = &mut self.drill {
                    held.skipped = stood;
                }
            }
            if skipped.fp != self.interp.fingerprint() {
                events.push(FlowEvent {
                    kind: "modal",
                    line,
                    axes: Vec::new(),
                    detail: "/".to_string(),
                    ways: Ways::default(),
                });
            }
        }
        let flows: Vec<&'a str> = step
            .entries
            .iter()
            .filter_map(|(e, _, _)| e.get("flow").as_str())
            .filter(|flow| FLOWS.contains(flow))
            .collect();
        let locals = self.flow.local_targets(&step.tokens, &step.masked);
        step.parts = flows.iter().any(|flow| *flow != "label") || !locals.is_empty();
        if !flows.is_empty() || !locals.is_empty() {
            self.flow.recording = true;
            let calls = step
                .entries
                .iter()
                .any(|(e, _, _)| self.entries.of(e).calls());
            self.flow_codes(
                &step.tokens,
                line,
                &flows,
                &locals,
                calls,
                &mut events,
                &mut unsure,
                &mut unwritten,
            );
        }
        if self.flow.jumps && !step.entries.is_empty() {
            let fp = self.interp.fingerprint();
            if self.flow.fps.last().is_none_or(|(_, last)| *last != fp) {
                self.flow.fps.push((line, fp));
            }
        }
        if unsure != *self.flow.unsure {
            self.flow.unsure = Rc::new(unsure);
        }
        if unwritten != *self.flow.unwritten {
            self.flow.unwritten = Rc::new(unwritten);
        }
        step.flow = events;
    }

    /// The cycle in force after a line that can be skipped; `there` is the one before it.
    fn skipped_cycle(&mut self, step: &Step<'a>, there: Option<Running>) {
        // `G80 /X5.`: the cycle ends on both ways.
        let there = there.filter(|on| !self.ends_running(step, *on));
        let here = self.running();
        let writes = self.writes_cycle(step);
        let Some(held) = &mut self.drill else {
            return;
        };
        let mark: String = step
            .tokens
            .iter()
            .filter(|token| token.kind == Kind::Skip)
            .map(|token| token.text.trim())
            .collect();
        let same = held.optional.as_ref() == Some(&mark);
        match (there, here) {
            // `/MCALL CYCLE81(...)`, `/X10`, `/MCALL`: none is on behind them, skipped or not.
            (Some(_), None) if same => held.optional = None,
            (Some(_), None) => {
                held.optional = None;
                self.flow.ways.running = self.flow.ways.running.or(there);
            }
            (None, Some(_)) => {
                let alone = self.flow.ways.running.is_none() && !mark.is_empty();
                held.optional = alone.then_some(mark);
            }
            (Some(_), Some(_)) if !same && writes => held.optional = None,
            _ => {}
        }
    }

    /// What of the ways to the block holds after it, and what the block itself starts from
    /// ([`Step::ways`]).
    fn ways_after(&mut self, step: &mut Step<'a>, line: i64) {
        // What a block writes that can be skipped does not hold on the way past it: the tool
        // stands at two levels behind `/G0 Z20.`, `/G0 Z20.` as well.
        let part = self.optional(step);
        let codes = part.as_ref().is_some_and(|part| part.codes);
        let words = part.as_ref().is_some_and(|part| part.words);
        let open = part.map(|part| {
            let ways = &self.flow.ways;
            let modes = if codes {
                ways.modes.clone()
            } else {
                BTreeSet::new()
            };
            (ways.level && (codes || part.axes.contains("Z")), modes)
        });
        if !codes {
            let moves = step.entries.iter().any(|(entry, _, _)| {
                entry.get("group").as_str() == Some("motion")
                    && self.entries.of(entry).sets.get("motion").truthy()
            });
            let fed = self.interp.feed().is_some_and(|feed| feed.line == line);
            self.flow.ways.motion_varies &= !moves;
            self.flow.ways.feed_varies &= !fed || words;
            if self.writes_cycle(step) || self.running().is_none() {
                self.meet();
            }
        }
        step.ways = self.flow.ways.clone();
        self.flow.ways.motion = false;
        self.flow.ways.feed = false;
        if let Some(running) = self.flow.ways.running {
            if self.ends_running(step, running) {
                self.flow.ways.running = None;
            }
        }
        if (step.kind == "move" || step.kind == "frame")
            && step.cycle.is_none()
            && step
                .reads
                .iter()
                .any(|r| r.axis == "Z" && r.incremental == Some(false) && r.value.is_some())
        {
            self.flow.ways.level = false;
        }
        if !step.entries.is_empty() && !self.flow.ways.modes.is_empty() {
            let keys = [
                "distance",
                "units",
                "plane",
                "",
                "cycleReturn",
                "radiusComp",
            ];
            for (entry, _, _) in &step.entries {
                let sets = self.entries.of(entry).sets;
                self.flow
                    .ways
                    .modes
                    .retain(|mode| keys[*mode].is_empty() || sets.get(keys[*mode]).is_null());
            }
            let interp = &self.interp;
            let defines = step.entries.iter().any(|(entry, _, _)| {
                let sets = self.entries.of(entry).sets;
                matches!(
                    sets.text("cycle"),
                    Some("define" | "call" | "call-modal" | "call-modal-next")
                )
            });
            if defines || (interp.active_cycle().is_none() && interp.defined_cycle().is_none()) {
                self.flow.ways.modes.remove(&CYCLE_MODE);
            }
        }
        let fed = self.interp.feed().is_some_and(|feed| feed.line == line);
        if (!step.entries.is_empty() || fed) && (self.flow.jumps || !self.flow.locals.is_empty()) {
            let now = self.way_line();
            let log = &mut self.flow.mode_lines;
            if log.last().is_none_or(|(_, last)| *last != now) {
                log.push((line, now));
            }
        }
        // The block's own codes count for the block.
        let kept = &self.flow.ways.modes;
        step.ways.modes.retain(|mode| kept.contains(mode));
        if let Some((level, modes)) = open {
            self.flow.ways.level |= level;
            self.flow.ways.modes.extend(modes);
        }
    }

    /// The ways to the block `at` further up, reached again from here by its number.
    fn ways_back(&self, at: i64) -> Ways {
        if self.drill.is_none() {
            return Ways::default();
        }
        let here = self.way_line();
        let log = &self.flow.mode_lines;
        let there = log.iter().rev().find(|(line, _)| *line < at);
        let there = there.map(|(_, there)| there);
        let varies = &self.flow.ways;
        Ways {
            motion: true,
            feed: true,
            motion_varies: varies.motion_varies
                || there.is_none_or(|there| here.motion != there.motion),
            feed_varies: varies.feed_varies || there.is_none_or(|there| here.feed != there.feed),
            level: true,
            modes: match there {
                Some(there) => differing(&here.modes, &there.modes),
                None => (0..WAY_MODES.len()).collect(),
            },
            running: self.running(),
        }
    }

    /// The blocks from `start` run again from here (`back` of `_Flow.flow_codes`).
    #[allow(clippy::too_many_arguments)]
    fn flow_back(
        &mut self,
        to: &Snap,
        name: &str,
        start: i64,
        fp: &Json,
        events: &mut Vec<FlowEvent>,
        unsure: &mut BTreeSet<String>,
    ) {
        let diff = self.differ(to, unsure);
        let ways = self.join_ways(to);
        events.push(FlowEvent {
            kind: "reentry",
            line: start,
            axes: diff.iter().cloned().collect(),
            detail: name.to_string(),
            ways,
        });
        if to.fp != *fp {
            events.push(FlowEvent {
                kind: "modal",
                line: to.line,
                axes: Vec::new(),
                detail: name.to_string(),
                ways: Ways::default(),
            });
        }
        unsure.extend(diff);
        self.merge_levels(to);
    }

    #[allow(clippy::too_many_arguments)]
    fn flow_codes(
        &mut self,
        tokens: &[Token],
        line: i64,
        flows: &[&str],
        locals: &[String],
        calls: bool,
        events: &mut Vec<FlowEvent>,
        unsure: &mut BTreeSet<String>,
        unwritten: &mut BTreeSet<String>,
    ) {
        self.flow.left = line;
        let fp = self.interp.fingerprint();
        let written: String = significant(tokens)
            .iter()
            .map(|t| lex::py_strip(&t.text))
            .collect::<Vec<&str>>()
            .join(" ")
            .chars()
            .take(40)
            .collect();
        let target = |detail: &str| FlowEvent {
            kind: "target",
            line: 0,
            axes: Vec::new(),
            detail: detail.to_string(),
            ways: Ways::default(),
        };
        if flows.contains(&"jump") || !locals.is_empty() {
            let mut targets = self.flow.targets(tokens);
            targets.extend(locals.iter().cloned());
            if targets.is_empty() {
                events.push(target(&written));
                return;
            }
            let mut here = self.snap(line, &fp, unsure, unwritten);
            if calls {
                // A call runs the blocks from there as often as it says, and each run but the
                // first starts where the last one ended. A rotary axis the program has not
                // written is taken for one this machine does not have.
                let absent = |axis: &String| {
                    self.flow.rotary.contains(axis) && here.unwritten.contains(axis)
                };
                let known: Vec<String> = self
                    .axes
                    .order
                    .iter()
                    .filter(|a| !absent(a))
                    .cloned()
                    .collect();
                here.unsure.extend(known);
                here.unsure.insert("pole".to_string());
                here.ways.level = true;
            }
            let here = Rc::new(here);
            for name in &targets {
                self.flow
                    .pending
                    .entry(name.clone())
                    .or_default()
                    .push(here.clone());
                if let Some(label) = self.flow.labels.get(name).cloned() {
                    self.flow_back(&label, name, label.line, &fp, events, unsure);
                } else if is_number_name(name) {
                    if let Some(at) = self.flow.number_line(name) {
                        let mut everything: BTreeSet<String> =
                            self.axes.order.iter().cloned().collect();
                        everything.insert("pole".to_string());
                        if let Some(there) = self.flow.joined.get(&at).filter(|_| !calls) {
                            // The program comes back to where it started from on these axes.
                            everything = self.differ(there, unsure);
                        }
                        let ways = self.ways_back(at);
                        events.push(FlowEvent {
                            kind: "reentry",
                            line: at,
                            axes: everything.iter().cloned().collect(),
                            detail: name.clone(),
                            ways,
                        });
                        if self.flow.fp_before(at) != Some(&fp) {
                            events.push(FlowEvent {
                                kind: "modal",
                                line: at,
                                axes: Vec::new(),
                                detail: name.clone(),
                                ways: Ways::default(),
                            });
                        }
                        unsure.extend(everything);
                        self.levels = Rc::new(BTreeSet::new());
                    }
                }
            }
            return;
        }
        for flow in flows {
            match *flow {
                "branch" => {
                    let now = Rc::new(self.snap(line, &fp, unsure, unwritten));
                    self.flow.stack.push(("branch", now));
                }
                "else" => {
                    if self.flow.stack.last().map(|(kind, _)| *kind) != Some("branch") {
                        events.push(target(&written));
                        continue;
                    }
                    let (_, opened) = self.flow.stack.pop().expect("a branch is open");
                    let end = Rc::new(self.snap(line, &fp, unsure, unwritten));
                    let diff = self.differ(&opened, unsure);
                    unsure.extend(diff);
                    unwritten.extend(opened.unwritten.iter().cloned());
                    self.merge_levels(&opened);
                    self.join_ways(&opened);
                    if opened.fp != fp {
                        events.push(FlowEvent {
                            kind: "modal",
                            line: opened.line,
                            axes: Vec::new(),
                            detail: written.clone(),
                            ways: Ways::default(),
                        });
                    }
                    self.flow.stack.push(("else", end));
                }
                "branch-end" => {
                    if !matches!(
                        self.flow.stack.last().map(|(kind, _)| *kind),
                        Some("branch") | Some("else")
                    ) {
                        events.push(target(&written));
                        continue;
                    }
                    let (_, opened) = self.flow.stack.pop().expect("a branch is open");
                    let diff = self.differ(&opened, unsure);
                    unsure.extend(diff);
                    unwritten.extend(opened.unwritten.iter().cloned());
                    self.merge_levels(&opened);
                    self.join_ways(&opened);
                    if opened.fp != fp {
                        events.push(FlowEvent {
                            kind: "modal",
                            line: opened.line,
                            axes: Vec::new(),
                            detail: written.clone(),
                            ways: Ways::default(),
                        });
                    }
                }
                "loop" => {
                    let now = Rc::new(self.snap(line, &fp, unsure, unwritten));
                    self.flow.stack.push(("loop", now));
                }
                "repeat" => {
                    let name = match self.flow.repeat_target(tokens) {
                        Some(name) => name,
                        None => {
                            let now = Rc::new(self.snap(line, &fp, unsure, unwritten));
                            self.flow.stack.push(("loop", now));
                            continue;
                        }
                    };
                    match self.flow.labels.get(&name).cloned() {
                        None => events.push(target(&name)),
                        Some(label) => {
                            self.flow_back(&label, &name, label.line, &fp, events, unsure)
                        }
                    }
                }
                "loop-end" => {
                    if self.flow.stack.last().map(|(kind, _)| *kind) != Some("loop") {
                        events.push(target(&written));
                        continue;
                    }
                    let (_, opened) = self.flow.stack.pop().expect("a loop is open");
                    self.flow_back(&opened, &written, opened.line + 1, &fp, events, unsure);
                    unwritten.extend(opened.unwritten.iter().cloned());
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(text: &str) -> Decimal {
        Decimal::parse(text).unwrap()
    }

    #[test]
    fn the_number_helpers_answer_what_python_answers() {
        assert_eq!(
            sqrt(&d("2")).to_python_string(),
            "1.414213562373095048801688724209698"
        );
        assert_eq!(sqrt(&d("0.25")).to_python_string(), "0.5");
        assert_eq!(sqrt(&d("100")).to_python_string(), "10");
        assert_eq!(rounded(&d("2.5000005"), 6).to_python_string(), "2.500001");
        assert_eq!(distance(&d("3"), &d("4")).to_python_string(), "5.000000");
        assert_eq!(angle_of(&d("-1"), &d("0")), 270.0);
        let (x, y) = polar_point(&d("10"), &d("180"));
        assert_eq!(
            (x.to_python_string(), y.to_python_string()),
            ("-10".to_string(), "0".to_string())
        );
        let (x, y) = polar_point(&d("10"), &d("30"));
        assert_eq!(
            (x.to_python_string(), y.to_python_string()),
            ("8.660254".to_string(), "5.000000".to_string())
        );
        assert!(within(350.0, 30.0, 0.0));
        assert!(!within(10.0, 30.0, 0.0));
    }

    #[test]
    fn an_arc_by_its_radius_has_its_centre_on_the_side_the_sign_says() {
        let centre =
            centre_from_radius(&d("0"), &d("0"), &d("10"), &d("0"), &d("5"), "cw").unwrap();
        assert_eq!(centre.0.to_python_string(), "5.000000");
        assert_eq!(centre.1.to_python_string(), "0.000000");
        assert!(centre_from_radius(&d("0"), &d("0"), &d("10"), &d("0"), &d("4"), "cw").is_none());
        assert!(centre_from_radius(&d("0"), &d("0"), &d("0"), &d("0"), &d("4"), "cw").is_none());
    }

    #[test]
    fn code_words_and_arguments() {
        assert!(is_word_code_text("G84.2"));
        assert!(!is_word_code_text("CYCL DEF"));
        assert!(!is_word_code_text("G"));
        assert_eq!(head_of_text("cycl def"), "CYCL");
        assert_eq!(
            split_args("1, (2,3) ,\"a,b\","),
            ["1", "(2,3)", "\"a,b\"", ""]
        );
        assert_eq!(number_name(Some(" 0100 ")).as_deref(), Some("N100"));
        assert_eq!(number_name(Some("000")).as_deref(), Some("N0"));
        assert!(is_number_name("N5") && !is_number_name("N") && !is_number_name("LBL 1"));
    }
}
