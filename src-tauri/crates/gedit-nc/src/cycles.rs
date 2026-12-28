//! The drilling cycles as plain moves, and the machine's motion data and limits
//! (`_nc_cycles.py`; Phase 4 plan §6.3, §6.4; AD-45 to AD-47).
//!
//! Who reads it: `expand_cycles` writes the moves of [`holes_of`] in the dialect's own forms;
//! `time_estimate` times the same moves; `extents` reads the levels of the holes from
//! [`holes_of`]; `program_checks` and `time_estimate` read [`machine_limits`]. The rules and
//! their reasons are stated in `_nc_cycles.py`; this file follows it function by function.
//!
//! How it is used: a caller walks the program with [`PathTracker`] and asks [`holes_of`] after
//! **every** line it walks (the lines above a selection too), right after
//! [`PathTracker::line`]. The lines that run no cycle answer `([], [])`, but they are read all
//! the same: a Klartext definition, a Sinumerik `MCALL CYCLE81(…)` line and a Fanuc cycle block
//! leave the values the later blocks run with. What the expansion keeps between lines lives on
//! the tracker ([`PathTracker::ext`] under the name `_nc_cycles`), so a tracker is one walk.
//!
//! What differs in shape, not in meaning:
//!
//! * A token of the block is its place in [`Step::tokens`] ([`CycleRead::removed`],
//!   [`CycleRead::own`], [`CycleRead::plane_words`]). A token that may come from another line
//!   or be made up (the words a value was read from, [`CycleRead::words`],
//!   [`CycleRead::level_token`]) is a copy of the token.
//! * A database entry kept from line to line is its place in [`PathTracker::codes`]
//!   ([`CycleRead::entry`]); the schema is a copy ([`CycleRead::schema`]).

use std::collections::{BTreeSet, HashMap};

use crate::code_entry::{self, CodeEntries, CodeEntry, Sets};
use crate::decimal::{Context, Decimal, Rounding};
use crate::json::Json;
use crate::lex::{self, Kind, Token};
use crate::modal::{self, GroupValue, ModalInterpreter};
use crate::path::{self, OrdMap, PathTracker, Positions, Step, CYCLE_MODE, RETURN_MODE};

// ---------------------------------------------------------------------------
// The vocabulary (the same lists as src/lib/core/codes/expand.ts)
// ---------------------------------------------------------------------------

/// `CodeParam.expandRole`, in the order of plan §6.3.
pub const EXPAND_ROLES: [&str; 28] = [
    "position",
    "r-plane",
    "surface",
    "clearance",
    "depth",
    "depth-relative",
    "return",
    "return-relative",
    "peck",
    "first-peck",
    "first-peck-relative",
    "peck-decrement",
    "peck-minimum",
    "chip-breaks",
    "chip-retract",
    "advance",
    "dwell",
    "dwell-top",
    "feed",
    "feed-out",
    "repeat",
    "variant",
    "spindle-direction",
    "orient-angle",
    "lift-off-first",
    "lift-off-second",
    "lift-off-axis",
    "default",
];
/// What `ExpandSchema.feedOutZero` may say a `feed-out` of 0 means.
pub const FEED_OUT_ZERO: [&str; 1] = ["feed"];
/// `CodeSets.cycleReturn`.
pub const CYCLE_RETURNS: [&str; 2] = ["initial", "r-plane"];
/// What [`HoleMove::kind`] can be.
pub const MOVE_KINDS: [&str; 6] = [
    "rapid",
    "feed",
    "dwell",
    "spindle-stop",
    "spindle-restore",
    "orient",
];

/// Why a cycle block is not expanded: id -> the plain text after "`<as written>`: ", in the
/// order of `REASONS` (callers sort by this order).
pub const REASONS: [(&str, &str); 26] = [
    ("no-schema", "gEdit has no description of how this cycle moves, so it cannot be written out as plain moves"),
    ("tapping", "a tapping or thread cycle keeps the spindle and the feed in step, which plain moves cannot do"),
    ("lathe", "drilling cycles are written out on milling programs only"),
    ("param-unknown", "this cycle block writes a value gEdit does not know the meaning of"),
    ("param-not-default", "this value changes how the cycle moves in a way gEdit does not write out; only its default can be expanded"),
    ("variant-unknown", "this cycle runs in a way gEdit does not write out for this value"),
    ("value-missing", "a value the cycle needs is not written and has no default"),
    ("expression", "a value of the cycle is a variable or a calculation"),
    ("machine-dependent", "a value of the cycle is read differently on different machines and no machine is chosen"),
    ("radius-comp", "radius compensation is on, and a drilling cycle runs without it"),
    ("plane", "the cycle runs outside the XY plane"),
    ("frame", "the cycle runs in a tilted or turned frame"),
    ("start-unknown", "the level the tool stands at when the cycle starts is not known"),
    ("distance-assumed", "the distance mode is only assumed from the profile, not set by the program or the machine"),
    ("return-assumed", "the return level (initial level or R point) is only assumed from the profile, not set by the program or the machine"),
    ("depth-direction", "the bottom of the hole is not below the level where the feed starts"),
    ("initial-level", "the cycle starts at or below the bottom of the hole and returns to that level, so the tool would move to the next hole at that depth"),
    ("peck-retract-missing", "this cycle needs the high-speed peck retract of the machine; enter it in the form"),
    ("peck-clearance-missing", "this cycle needs the deep peck clearance of the machine; enter it in the form"),
    ("call-form", "this way of calling the cycle is not written out yet"),
    ("block-skip", "the block can be skipped (/), and the plain moves written for the cycle would not be skipped the same way"),
    ("selection-inside", "the selection cuts this cycle: its values, or blocks that run it, are outside the selection"),
    ("restore-outside", "the block that has to get back the motion code or the feed in force before the cycle is below the selection"),
    ("renumber-outside", "the program numbers every block, and the blocks below the selection would have to be renumbered"),
    ("no-code", "the database has no single code for a move this cycle needs (a rapid, a feed move, a dwell, a spindle stop or an oriented stop)"),
    ("resolution", "a level or a peck the expansion computes does not fit the form of the word it is written in"),
];

/// The information rows of a run: id -> the plain text after "`<as written>`: ".
pub const INFO: [(&str, &str); 2] = [
    (
        "definition-kept",
        "the cycle definitions are left as written; without a call they do nothing",
    ),
    (
        "data-kept",
        "the block stores the cycle's values and drills nothing, so it is left as written",
    ),
];

/// `REASONS[id]`, or `None` for an id that is no reason.
pub fn reason_text(id: &str) -> Option<&'static str> {
    REASONS
        .iter()
        .find(|(key, _)| *key == id)
        .map(|(_, text)| *text)
}

/// The place of a reason in the order of [`REASONS`].
pub fn reason_place(id: &str) -> Option<usize> {
    REASONS.iter().position(|(key, _)| *key == id)
}

/// `INFO[id]`.
pub fn info_text(id: &str) -> Option<&'static str> {
    INFO.iter()
        .find(|(key, _)| *key == id)
        .map(|(_, text)| *text)
}

/// At most this many pecks in one hole.
pub const MAX_PECKS: usize = 10000;
/// At most this many repeats of one cycle block (Fanuc `K`).
pub const MAX_REPEAT: i64 = 9999;
/// The `CodeEntry.flow` values that send the program elsewhere.
pub const FLOW_CALLS: [&str; 5] = ["jump", "branch", "else", "loop", "repeat"];
/// The roles whose value is a length (read on the machine as a length, in the block's units).
pub const LENGTH_ROLES: [&str; 17] = [
    "r-plane",
    "surface",
    "clearance",
    "depth",
    "depth-relative",
    "return",
    "return-relative",
    "peck",
    "first-peck",
    "first-peck-relative",
    "peck-decrement",
    "peck-minimum",
    "chip-retract",
    "advance",
    "lift-off-first",
    "lift-off-second",
    "lift-off-axis",
];
/// The roles a Fanuc cycle block keeps only for its own block.
const ONE_BLOCK_ROLES: [&str; 3] = ["repeat", "feed", "feed-out"];
/// The roles whose value is a whole number.
const COUNT_ROLES: [&str; 3] = ["repeat", "chip-breaks", "spindle-direction"];
/// The levels a role gives directly as an absolute coordinate on the tool axis.
pub const LEVEL_WORD_ROLES: [&str; 5] = ["r-plane", "surface", "depth", "return", "first-peck"];

/// The profiles whose control reads the peck depth `Q` of `G73` and `G83` without its sign.
///
/// Brother says so for both cycles (S500X1/S700X1 canned cycles, p. 7 and 14). Fanuc says that a
/// negative `Q` of `G83` is ignored, not that its sign is, and nothing for `G73` (0i-F Plus
/// B-64694EN-2, p. 42 and 51); Haas has no page. There a negative `Q` stays refused.
const PECK_SIGN_IGNORED: [&str; 1] = ["brother"];

/// The word that writes the machine's peck value into the program, and the profiles whose
/// control has it.
///
/// Fanuc 0i-F Plus B-64694EN-2: in `G73` it is the retract after each peck in place of parameter
/// 5114 (p. 40, 42), in `G83` the distance above the last bottom in place of 5115 (p. 40, 51).
/// It belongs in a block that drills and stays for the cycle (p. 40). The older Fanuc controls,
/// Haas and Brother have the machine setting only.
const PECK_VALUE: &str = ",D";
const PECK_VALUE_PROFILES: [&str; 1] = ["fanuc-gcode"];

/// The cycle whose re-entry distance of 0 the control works out itself, the deepest hole all
/// readings of the manuals agree on, and what they give there, in mm.
///
/// `CYCLE83` with `VARI=1` and `_DIS1=0`: 0.6 mm up to a drilling depth of 30 mm, deeper a part
/// of the depth (Index 840D cycles 2004, p. 62). That book takes the depth reached so far, the
/// ISO dialect books of the 840D sl the depth of the hole (turning 2012, p. 104), so above 30 mm
/// the distance is not known. The books of the 840D sl say only that the cycle works it out.
/// The millions digit of `_AMODE` can say that a 0 is a real 0 (840D sl NC programming, 2020,
/// p. 1074); any `_AMODE` but 0 is refused before.
const OWN_ADVANCE_CYCLE: &str = "CYCLE83";
const OWN_ADVANCE_DEPTH: &str = "30";
const OWN_ADVANCE: &str = "0.6";

/// The working plane the expansion knows, and its axes.
const PLANE: &str = "XY";
const PLANE_AXES: [&str; 2] = ["X", "Y"];
const TOOL_AXIS: &str = "Z";
/// The name the expansion's memory has on the tracker.
const MEMORY: &str = "_nc_cycles";

// ---------------------------------------------------------------------------
// The data types
// ---------------------------------------------------------------------------

/// The two machine-dependent peck values of the run's form, in the program's units, or `None`
/// where the form left them empty (Q4-9).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PeckValues {
    pub retract: Option<Decimal>,
    pub clearance: Option<Decimal>,
}

/// One move or action of one hole (see `HoleMove` in `_nc_cycles.py`).
#[derive(Clone, Debug, PartialEq)]
pub struct HoleMove {
    /// One of [`MOVE_KINDS`].
    pub kind: &'static str,
    /// The absolute coordinates the move ends at, in the block's units, for the axes it moves.
    pub to: OrdMap<Decimal>,
    /// The feed of a `feed` move as the program wrote it, or `None` for the feed in force.
    pub feed: Option<String>,
    /// `feed` or `feed-out`.
    pub feed_role: Option<&'static str>,
    /// A dwell's time.
    pub seconds: Option<Decimal>,
    /// A dwell's source word as written.
    pub dwell: Option<String>,
    /// The index of the schema step it came from (-1: the move to the hole).
    pub step: i64,
}

impl HoleMove {
    fn new(kind: &'static str, to: OrdMap<Decimal>) -> HoleMove {
        HoleMove {
            kind,
            to,
            feed: None,
            feed_role: None,
            seconds: None,
            dwell: None,
            step: -1,
        }
    }

    fn at(mut self, step: usize) -> HoleMove {
        self.step = step as i64;
        self
    }
}

/// One hole one block drills.
#[derive(Clone, Debug, PartialEq)]
pub struct Hole {
    pub line: i64,
    pub code: String,
    pub kind: String,
    /// The plane axes.
    pub position: OrdMap<Decimal>,
    /// The level the tool stood at.
    pub start: Decimal,
    pub levels: OrdMap<Decimal>,
    pub moves: Vec<HoleMove>,
    /// Where the tool stands after the hole.
    pub end: OrdMap<Decimal>,
}

/// Why one block's cycle is not expanded: one id of [`REASONS`].
#[derive(Clone, Debug, PartialEq)]
pub struct CycleRefusal {
    pub line: i64,
    pub reason: String,
    pub written: String,
    pub detail: String,
}

/// A refusal found while the levels, the pecks or the moves of a hole are worked out.
#[derive(Clone, Debug, PartialEq)]
pub struct CycleError {
    pub reason: &'static str,
    pub detail: String,
}

impl CycleError {
    pub fn new(reason: &'static str, detail: impl Into<String>) -> CycleError {
        CycleError {
            reason,
            detail: detail.into(),
        }
    }
}

impl std::fmt::Display for CycleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.detail.is_empty() {
            write!(f, "{}", self.reason)
        } else {
            write!(f, "{}: {}", self.reason, self.detail)
        }
    }
}

/// What the last block [`holes_of`] expanded was read from ([`last_read`]); see `CycleRead`
/// in `_nc_cycles.py` for each field.
#[derive(Clone, Debug, PartialEq)]
pub struct CycleRead {
    pub line: i64,
    pub code: String,
    /// The place of the cycle's entry in [`PathTracker::codes`] ([`CycleRead::entry_of`]).
    pub entry: usize,
    pub schema: Json,
    /// `word`, `call` or `define`.
    pub form: &'static str,
    /// Role -> the token its value was read from (a copy; a made-up word for an argument of a
    /// call or a Klartext `Q` parameter).
    pub words: OrdMap<Token>,
    pub units: String,
    pub incremental: bool,
    pub distance: Option<String>,
    pub call: Option<String>,
    /// The places in [`Step::tokens`] of the tokens that leave the program.
    pub removed: BTreeSet<usize>,
    /// The places of the significant tokens that stay on the first written block.
    pub own: Vec<usize>,
    pub keep_block: bool,
    /// The places of the position words the plane move copies.
    pub plane_words: Vec<usize>,
    pub approach: Option<String>,
    pub feed: Option<String>,
    pub spindle: Option<String>,
    pub level_token: Option<Token>,
    pub first_line: i64,
    /// The cycle returns to its initial level, and that level is not above the hole bottom.
    pub returns_low: bool,
}

impl CycleRead {
    /// The cycle's database entry.
    pub fn entry_of<'a>(&self, tracker: &PathTracker<'a>) -> &'a Json {
        &tracker.codes[self.entry]
    }
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

const D28: Context = Context::DEFAULT;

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
    a.div(b, D28).expect("a division by a number that is not 0")
}

fn zero() -> Decimal {
    Decimal::zero()
}

fn inch() -> Decimal {
    Decimal::parse("25.4").expect("a number")
}

fn is(value: &Json, text: &str) -> bool {
    value.as_str() == Some(text)
}

fn one_of(value: &Json, texts: &[&str]) -> bool {
    value.as_str().is_some_and(|value| texts.contains(&value))
}

/// The `sets` of `entry`, one of the interpreter's database, or of no entry.
fn sets_in<'a: 'e, 'e>(interp: &ModalInterpreter<'a>, entry: Option<&'e Json>) -> Sets<'e> {
    entry.map_or_else(Sets::default, |entry| interp.entries.of(entry).sets)
}

/// `_params`: the parameters that are dicts with a string address.
fn params_of(entry: &Json) -> Vec<&Json> {
    code_entry::addressed_params_of(entry).collect()
}

fn address_of(param: &Json) -> &str {
    param.get("address").as_str().unwrap_or("")
}

/// `_upper`: upper case of a string, `""` for anything else.
fn upper_json(value: &Json) -> String {
    value.as_str().map(str::to_uppercase).unwrap_or_default()
}

fn upper_opt(value: Option<&str>) -> String {
    value.map(str::to_uppercase).unwrap_or_default()
}

fn code_text(entry: &Json) -> String {
    modal::py_str(entry.get("code"))
}

fn py_split(text: &str) -> Vec<&str> {
    text.split(lex::py_isspace)
        .filter(|part| !part.is_empty())
        .collect()
}

/// `_text`: the text of a token, its blanks packed.
fn text_of(token: &Token) -> String {
    py_split(&token.text).join(" ")
}

fn joined(tokens: &[Token]) -> String {
    tokens.iter().map(|t| t.text.as_str()).collect()
}

/// `_quote_text`.
fn quote_text(text: &str) -> String {
    let text = py_split(text).join(" ");
    if text.chars().count() <= 80 {
        return text;
    }
    let cut: String = text.chars().take(79).collect();
    format!("{}\u{2026}", cut.trim_end_matches(lex::py_isspace))
}

/// `_convert`: a length from `source` units into `target` units (25.4 exactly).
fn convert(value: Option<&Decimal>, source: Option<&str>, target: &str) -> Option<Decimal> {
    let value = value?;
    match source {
        Some(source) if (source == "mm" || source == "inch") && source != target => {
            Some(if source == "inch" {
                mul(value, &inch())
            } else {
                div(value, &inch())
            })
        }
        _ => Some(value.clone()),
    }
}

/// `_decimal`.
fn decimal_of(token: &Token) -> Option<Decimal> {
    token.value.as_ref().map(lex::decimal_of)
}

/// `_whole`: the whole number a value is, as `Decimal(int(value))`, or `None`.
fn whole(value: Option<&Decimal>) -> Option<Decimal> {
    let value = value?;
    if !value.is_integral() {
        return None;
    }
    if value.is_zero() {
        return Some(zero());
    }
    value.quantize(
        0,
        Rounding::HalfEven,
        Context::new(4000, Rounding::HalfEven),
    )
}

/// `int(digits)` of a run of ASCII digits.
fn digits_value(digits: &str) -> Decimal {
    Decimal::parse(digits).unwrap_or_else(zero)
}

fn digits_of(code: Option<&str>) -> String {
    code.unwrap_or("")
        .chars()
        .filter(char::is_ascii_digit)
        .collect()
}

/// `_synthetic`: a word made up for a value the tokenizer does not give as one.
fn synthetic(address: &str, value_text: &str, text: Option<String>) -> Token {
    let stripped = lex::py_strip(value_text).to_string();
    let literal = if stripped.is_empty() {
        None
    } else {
        lex::parse_number(&stripped)
    };
    Token {
        kind: Kind::Word,
        start: 0,
        end: 0,
        text: text.unwrap_or_else(|| stripped.clone()),
        address: Some(address.to_string()),
        value_text: Some(stripped),
        value: literal,
        incremental: false,
        index: None,
        mark: None,
    }
}

fn entry_id(entry: &Json) -> usize {
    entry as *const Json as usize
}

/// The place of an entry in the tracker's code list.
fn place_of(codes: &[Json], entry: &Json) -> usize {
    let size = std::mem::size_of::<Json>();
    let at = (entry_id(entry) - codes.as_ptr() as usize) / size;
    debug_assert!(at < codes.len() && std::ptr::eq(&codes[at], entry));
    at
}

fn group_state<'i>(interp: &'i ModalInterpreter, groups: &[String]) -> Vec<&'i GroupValue> {
    let table = interp.groups();
    groups
        .iter()
        .filter_map(|group| {
            table
                .iter()
                .find(|(name, _)| name == group)
                .map(|(_, value)| value)
        })
        .collect()
}

/// `_assumed`: a modal value only assumed from the profile.
fn assumed(value: &GroupValue) -> bool {
    value.assumed && value.from.as_deref() != Some("machine")
}

fn position<'p>(table: &'p Positions, axis: &str) -> Option<&'p Decimal> {
    path::position(table, axis)
}

// ---------------------------------------------------------------------------
// The readers: twins of what the TypeScript loader keeps
// ---------------------------------------------------------------------------

/// The schema of a loaded entry (`CodeEntry.expand`: one schema, or `{by, cases}`), or `None`.
pub fn expand_of(entry: Option<&Json>) -> Option<&Json> {
    code_entry::expand_of(entry?)
}

/// `CodeParam.expandRole` of a loaded parameter, or `None` (not understood).
pub fn expand_role_of(param: Option<&Json>) -> Option<&'static str> {
    let role = param?.get("expandRole").as_str()?;
    EXPAND_ROLES.iter().find(|known| **known == role).copied()
}

/// The schema to run: `expand` itself, or for `{by, cases}` the case of `variant` (the variant
/// parameter's value as written); `None` when there is none.
pub fn schema_for<'j>(expand: Option<&'j Json>, variant: Option<&str>) -> Option<&'j Json> {
    let expand = expand?;
    let obj = expand.as_obj()?;
    if !obj.contains_key("cases") {
        return Some(expand);
    }
    let case = expand.get("cases").get(variant?);
    case.as_obj().map(|_| case)
}

/// `CodeSets.cycleReturn` of a loaded entry: `initial`, `r-plane` or `None`.
pub fn cycle_return_of(entry: Option<&Json>) -> Option<&'static str> {
    let value = entry
        .map_or_else(Sets::default, Sets::of)
        .text("cycleReturn")?;
    CYCLE_RETURNS.iter().find(|known| **known == value).copied()
}

/// `CodeEntry.dwell` of a loaded entry, or `None`.
pub fn dwell_form_of(entry: Option<&Json>) -> Option<&Json> {
    let value = entry?.get("dwell");
    match value.as_obj() {
        Some(obj) if !obj.is_empty() => Some(value),
        _ => None,
    }
}

/// The addresses (upper case) a member of `CodeEntry.dwell` names: one, or a list where the
/// control reads the time under more than one letter (Brother `G4` P and X). The first is the
/// one a dwell is written with.
pub fn dwell_addresses(form: &Json, member: &str) -> Vec<String> {
    let value = form.get(member);
    let one = std::slice::from_ref(value);
    let list = if value.as_str().is_some() {
        one
    } else {
        value.items()
    };
    list.iter()
        .filter_map(|text| text.as_str())
        .filter(|text| !text.is_empty())
        .map(str::to_uppercase)
        .collect()
}

/// Address (upper case) -> role of every parameter of the entry that has one.
pub fn roles_of(entry: Option<&Json>) -> OrdMap<&'static str> {
    let mut out = OrdMap::new();
    let entry = match entry {
        Some(entry) => entry,
        None => return out,
    };
    for param in entry.get("params").items() {
        let role = expand_role_of(Some(param));
        let address = param.get("address").as_str();
        if let (Some(role), Some(address)) = (role, address) {
            out.insert(&address.to_uppercase(), role);
        }
    }
    out
}

/// Whether a schema takes a value from the form's `peckRetract` and `peckClearance` (for a
/// `{by, cases}` schema: any of its cases).
pub fn needs_peck_values(schema: Option<&Json>) -> (bool, bool) {
    let schema = match schema {
        Some(schema) if schema.as_obj().is_some() => schema,
        _ => return (false, false),
    };
    let schemas: Vec<&Json> = if schema.as_obj().is_some_and(|obj| obj.contains_key("cases")) {
        match schema.get("cases").as_obj() {
            Some(cases) => cases.iter().map(|(_, case)| case).collect(),
            None => Vec::new(),
        }
    } else {
        vec![schema]
    };
    let (mut retract, mut clearance) = (false, false);
    for one in schemas {
        for step in one.get("steps").items() {
            for member in ["retract", "reentry"] {
                let form = step.get(member).get("form");
                retract = retract || is(form, "peckRetract");
                clearance = clearance || is(form, "peckClearance");
            }
        }
    }
    (retract, clearance)
}

/// The subprogram call, jump or loop the block of `step` writes (from data), or `None`. A cycle
/// entry is no call here.
pub fn call_of(step: &Step, interp: &ModalInterpreter) -> Option<String> {
    for (entry, _, _) in &step.entries {
        let read = interp.entries.of(entry);
        if entry.as_obj().is_none() || read.sets.get("cycle").truthy() {
            continue;
        }
        if read.calls_addressed() {
            return Some(code_text(entry));
        }
        if one_of(entry.get("flow"), &FLOW_CALLS) {
            return Some(code_text(entry));
        }
    }
    for &at in &step.calls {
        let token = &step.tokens[at];
        if interp
            .entry(token.address.as_deref().unwrap_or(""))
            .is_none()
        {
            let name = match token.address.as_deref() {
                Some(address) if !address.is_empty() => address,
                _ => token.text.as_str(),
            };
            return Some(lex::py_strip(name).to_string());
        }
    }
    None
}

/// The machine's motion block (`context.machine.motion`), or `None`.
pub fn machine_motion(ctx: &Json) -> Option<&Json> {
    let value = ctx.get("machine").get("motion");
    match value.as_obj() {
        Some(obj) if !obj.is_empty() => Some(value),
        _ => None,
    }
}

/// The members of a limits block that only the app's calculator reads.
const CALCULATOR_LIMITS: [&str; 3] = ["spindlePower", "spindleTorque", "efficiency"];

/// The machine's limits block (`context.machine.limits`), or `None`.
///
/// A block that holds only what the calculator reads (with or without `units`) says nothing
/// about a top speed or a travel: it counts as none, so no command reports one as not set.
pub fn machine_limits(ctx: &Json) -> Option<&Json> {
    let value = ctx.get("machine").get("limits");
    match value.as_obj() {
        Some(obj) if !obj.is_empty() => {
            let for_calculator = |key: &str| CALCULATOR_LIMITS.contains(&key);
            let calculator_only = obj.iter().any(|(key, _)| for_calculator(key))
                && obj
                    .iter()
                    .all(|(key, _)| key == "units" || for_calculator(key));
            (!calculator_only).then_some(value)
        }
        _ => None,
    }
}

/// The arguments of a call as written, an empty one keeping its place; a comma inside a string
/// or brackets does not split.
pub fn split_arguments(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth: i64 = 0;
    let mut quoted = false;
    let mut start = 0;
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

/// The values `ExpandSchema.defaults` gives one `default` parameter.
pub fn default_values(wanted: &Json) -> Vec<String> {
    match wanted {
        Json::Str(text) => vec![lex::py_strip(text).to_string()],
        Json::Arr(items) => items
            .iter()
            .filter_map(Json::as_str)
            .map(|v| lex::py_strip(v).to_string())
            .filter(|v| !v.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// A `default` parameter written as `text` is at an understood value.
pub fn at_default(text: Option<&str>, wanted: &Json) -> bool {
    let text = lex::py_strip(text.unwrap_or(""));
    if text.is_empty() {
        return true;
    }
    let a = lex::decimal_of_text(text);
    for value in default_values(wanted) {
        if text == value {
            return true;
        }
        let b = lex::decimal_of_text(&value);
        if let (Some(a), Some(b)) = (&a, &b) {
            if a == b {
                return true;
            }
        }
    }
    false
}

// ---------------------------------------------------------------------------
// The memory of one walk
// ---------------------------------------------------------------------------

/// What depends on the database only, worked out once per walk (`_database`).
#[derive(Default)]
struct Database {
    distance: Vec<String>,
    returns: Vec<String>,
    /// The places in the code list of the straight rapid and feed codes.
    rapid: Vec<usize>,
    feed: Vec<usize>,
    roles: HashMap<usize, OrdMap<&'static str>>,
}

/// A word of the drilling data in force: the token, its line, and whether it was written as a
/// distance (`G91`).
type Kept = (Token, i64, bool);

/// A Klartext definition or a `MCALL` cycle: (code, line, {address: token}).
type Data = (String, i64, OrdMap<Token>);

/// What the expansion keeps from line to line of one walk (`_Memory`).
#[derive(Default)]
struct Memory {
    step_key: Option<(usize, i64, usize, String)>,
    result: (Vec<Hole>, Vec<CycleRefusal>),
    words: OrdMap<Kept>,
    /// The cycle code the [`PECK_VALUE`] in `words` was written for; empty where it counts for
    /// no cycle any more, or was written in a way the manual does not describe.
    peck_value_of: String,
    initial: Option<Decimal>,
    initial_token: Option<Token>,
    defining: Option<Data>,
    defined: Option<Data>,
    mcall: Option<(Data, BTreeSet<String>)>,
    z: Option<Decimal>,
    z_token: Option<Token>,
    shift: OrdMap<Decimal>,
    /// The last repeat count of 0 with a position, and its line: where the tool stands after
    /// it is not known.
    nowhere: Option<(String, i64)>,
    comp_on: Option<bool>,
    straight: Vec<String>,
    last: Option<CycleRead>,
    database: Option<Database>,
}

fn database_of(entries: &CodeEntries) -> Database {
    let dicts: Vec<(usize, CodeEntry)> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.json.as_obj().is_some())
        .map(|(at, e)| (at, *e))
        .collect();
    let distance: BTreeSet<String> = dicts
        .iter()
        .filter(|(_, e)| one_of(e.sets.get("distance"), &["absolute", "incremental"]))
        .map(|(_, e)| modal::py_str(e.json.get("group")))
        .collect();
    let returns: BTreeSet<String> = dicts
        .iter()
        .filter(|(_, e)| cycle_return_of(Some(e.json)).is_some())
        .map(|(_, e)| modal::py_str(e.json.get("group")))
        .collect();
    Database {
        distance: distance.into_iter().collect(),
        returns: returns.into_iter().collect(),
        rapid: straight_codes(&dicts, "rapid"),
        feed: straight_codes(&dicts, "feed"),
        roles: HashMap::new(),
    }
}

fn database<'m>(memory: &'m mut Memory, entries: &CodeEntries) -> &'m mut Database {
    memory.database.get_or_insert_with(|| database_of(entries))
}

/// `_roles`: [`roles_of`], once per entry and walk.
fn roles(memory: &mut Memory, entries: &CodeEntries, entry: &Json) -> OrdMap<&'static str> {
    database(memory, entries)
        .roles
        .entry(entry_id(entry))
        .or_insert_with(|| roles_of(Some(entry)))
        .clone()
}

/// `_straight_codes`: the entries that make a plain straight move of the kind `motion`.
fn straight_codes(codes: &[(usize, CodeEntry)], motion: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for (at, read) in codes {
        let entry = read.json;
        if !is(entry.get("group"), "motion") {
            continue;
        }
        let sets = read.sets;
        if !is(sets.get("motion"), motion) || sets.get("path").truthy() {
            continue;
        }
        if read.threads_truthy {
            continue;
        }
        if read.axis_words_truthy
            || entry.get("pole").truthy()
            || params_of(entry)
                .iter()
                .any(|p| !address_of(p).starts_with(','))
        {
            continue;
        }
        out.push((*at, read.modal));
    }
    // A move for one block (Fanuc `G31`, a skip) stands beside the code that stays in force: a
    // cycle's moves are never written with it. A dialect whose moves are all written in every
    // block (Klartext `L`) has no code that stays in force.
    if out.iter().any(|(_, modal)| *modal) {
        out.retain(|(_, modal)| *modal);
    }
    out.into_iter().map(|(at, _)| at).collect()
}

fn memory_of<'t>(tracker: &'t PathTracker) -> Option<&'t Memory> {
    tracker.ext.get(MEMORY)?.downcast_ref::<Memory>()
}

/// The words the last block [`holes_of`] expanded (without refusal) was read from, or `None`.
/// Read right after [`holes_of`] answered holes for that block.
pub fn last_read<'t>(tracker: &'t PathTracker) -> Option<&'t CycleRead> {
    memory_of(tracker)?.last.as_ref()
}

/// The lines the drilling data in force was written on: one for each word (`Z`, `R`, `Q`, `P`,
/// `,D`) the control holds, also those the cycle that runs now does not use.
pub fn held_lines<'t>(tracker: &'t PathTracker) -> impl Iterator<Item = i64> + 't {
    let memory = memory_of(tracker).into_iter();
    memory.flat_map(|memory| memory.words.iter().map(|(_, kept)| kept.1))
}

/// The one database entry a plain `motion` move (`rapid`, `feed`) is written with, or `None`
/// (`no-code`). Where the database offers more than one, the one the program itself writes
/// decides.
pub fn straight_code<'a>(tracker: &PathTracker<'a>, motion: &str) -> Option<&'a Json> {
    let codes = tracker.codes;
    let memory = memory_of(tracker);
    let fresh;
    let database = match memory.and_then(|m| m.database.as_ref()) {
        Some(database) => database,
        None => {
            fresh = database_of(&tracker.entries);
            &fresh
        }
    };
    let found: &[usize] = match motion {
        "rapid" => &database.rapid,
        "feed" => &database.feed,
        _ => &[],
    };
    if found.len() == 1 {
        return Some(&codes[found[0]]);
    }
    if found.len() > 1 {
        let written: &[String] = memory.map_or(&[], |m| m.straight.as_slice());
        let used: Vec<usize> = found
            .iter()
            .copied()
            .filter(|at| written.contains(&code_text(&codes[*at])))
            .collect();
        if used.len() == 1 {
            return Some(&codes[used[0]]);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Levels and pecks (plan §6.3, "Levels" and "Pecks")
// ---------------------------------------------------------------------------

/// The absolute levels of one hole (plan §6.3, "Levels"); see `levels_of` in `_nc_cycles.py`.
pub fn levels_of(
    schema: &Json,
    values: &OrdMap<Decimal>,
    start: &Decimal,
    incremental: bool,
    return_mode: Option<&str>,
) -> Result<OrdMap<Decimal>, CycleError> {
    levels_in(
        schema,
        values,
        start,
        LevelModes {
            r_plane: incremental,
            depth: incremental,
        },
        return_mode,
    )
}

/// Whether the R point and the depth of a cycle are distances (`G91`): each as it was when
/// the word was written. A cycle written under `G90` keeps its levels where `G91` moves on
/// from hole to hole (Fanuc 30i-B B-64484EN-2 p. 85, N023 and N024).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct LevelModes {
    r_plane: bool,
    depth: bool,
}

/// [`levels_of`], with a distance mode for each of the two levels.
fn levels_in(
    schema: &Json,
    values: &OrdMap<Decimal>,
    start: &Decimal,
    modes: LevelModes,
    return_mode: Option<&str>,
) -> Result<OrdMap<Decimal>, CycleError> {
    let z = zero();
    let mut out = OrdMap::new();
    out.insert("start", start.clone());
    let surface = values.get("surface");
    if values.get("clearance").is_some_and(|c| *c < z) {
        return Err(CycleError::new(
            "value-missing",
            "a set-up clearance below 0",
        ));
    }
    if values.get("return-relative").is_some_and(|r| *r < z) {
        return Err(CycleError::new(
            "value-missing",
            "a return distance below 0",
        ));
    }
    if let Some(r_plane) = values.get("r-plane") {
        let level = if modes.r_plane {
            add(start, r_plane)
        } else {
            r_plane.clone()
        };
        out.insert("r-plane", level);
    }
    if let (Some(surface), Some(clearance)) = (surface, values.get("clearance")) {
        out.insert("clearance", add(surface, clearance));
    }
    let relative = values.get("depth-relative");
    let depth = values.get("depth");
    match relative {
        Some(relative) if *relative != z || depth.is_none() => {
            if *relative == z {
                return Err(CycleError::new(
                    "value-missing",
                    "a depth of 0 and no other depth",
                ));
            }
            let surface = match surface {
                Some(surface) => surface,
                None => {
                    return Err(CycleError::new(
                        "value-missing",
                        "the surface the relative depth is measured from",
                    ))
                }
            };
            let mode = schema.get("relativeDepth");
            if is(mode, "signed") {
                if *relative > z {
                    return Err(CycleError::new(
                        "depth-direction",
                        "a relative depth above 0",
                    ));
                }
                out.insert("depth", add(surface, relative));
            } else if is(mode, "into-material") {
                if *relative < z {
                    return Err(CycleError::new(
                        "depth-direction",
                        "a relative depth below 0",
                    ));
                }
                out.insert("depth", sub(surface, relative));
            } else {
                return Err(CycleError::new(
                    "value-missing",
                    "how the relative depth is read",
                ));
            }
        }
        _ => {
            if let Some(depth) = depth {
                if modes.depth {
                    let r_plane = match out.get("r-plane") {
                        Some(r_plane) => r_plane.clone(),
                        None => {
                            return Err(CycleError::new(
                                "value-missing",
                                "the R point an incremental depth is measured from",
                            ))
                        }
                    };
                    out.insert("depth", add(&r_plane, depth));
                } else {
                    out.insert("depth", depth.clone());
                }
            }
        }
    }
    if is(schema.get("returnBy"), "code") {
        match return_mode {
            Some("initial") => out.insert("return", start.clone()),
            Some("r-plane") => {
                if let Some(r_plane) = out.get("r-plane").cloned() {
                    out.insert("return", r_plane);
                }
            }
            _ => return Err(CycleError::new("return-assumed", "")),
        }
    } else if let Some(back) = values.get("return") {
        if let Some(surface) = surface {
            if back <= surface {
                return Err(CycleError::new(
                    "value-missing",
                    "a return level that is not above the surface",
                ));
            }
        }
        out.insert("return", back.clone());
    } else if let (Some(back), Some(surface)) = (values.get("return-relative"), surface) {
        out.insert("return", add(surface, back));
    }
    Ok(out)
}

/// The bottom of every peck from `feed_start` down to `depth` (plan §6.3, "Pecks"); the last
/// one is `depth`. See `peck_bottoms` in `_nc_cycles.py`.
pub fn peck_bottoms(
    feed_start: &Decimal,
    depth: &Decimal,
    values: &OrdMap<Decimal>,
    _schema_step: &Json,
) -> Result<Vec<Decimal>, CycleError> {
    let z = zero();
    let first = values.get("first-peck");
    let peck = values.get("peck");
    // `values.get("peck-decrement") or _ZERO`: a decrement of 0 is the plain 0.
    let decrement = match values.get("peck-decrement") {
        Some(value) if !value.is_zero() => value.clone(),
        _ => zero(),
    };
    let minimum = values.get("peck-minimum");
    let origin = values.get("surface").unwrap_or(feed_start);
    if origin > feed_start {
        return Err(CycleError::new(
            "value-missing",
            "a surface above the level the feed starts at",
        ));
    }
    let mut length = if let Some(first) = first {
        sub(origin, first)
    } else if let Some(peck) = peck {
        peck.clone()
    } else {
        return Err(CycleError::new("value-missing", "the peck depth"));
    };
    if length <= z {
        return Err(CycleError::new("value-missing", "a peck of 0 or less"));
    }
    if decrement < z {
        return Err(CycleError::new("value-missing", "a peck decrement below 0"));
    }
    let floor = match minimum {
        Some(minimum) if *minimum > z => Some(minimum.clone()),
        _ if decrement > z => Some(decrement.clone()),
        _ => None,
    };
    let mut bottoms = Vec::new();
    let mut level = origin.clone();
    loop {
        level = sub(&level, &length);
        if level <= *depth {
            bottoms.push(depth.clone());
            return Ok(bottoms);
        }
        bottoms.push(level.clone());
        if bottoms.len() >= MAX_PECKS {
            return Err(CycleError::new(
                "value-missing",
                format!("more than {} pecks", MAX_PECKS),
            ));
        }
        let mut following = sub(&length, &decrement);
        if let Some(floor) = &floor {
            if following < *floor {
                following = floor.clone();
            }
        }
        if following <= z {
            return Err(CycleError::new("value-missing", "a peck of 0 or less"));
        }
        length = following;
    }
}

// ---------------------------------------------------------------------------
// One block
// ---------------------------------------------------------------------------

/// The holes the block of `step` drills (`tracker` is the [`PathTracker`] that made the step,
/// asked before its next line): one per hole the block runs, with every move in order; or the
/// refusals of the block. A block that runs no cycle answers `([], [])`.
///
/// Ask it for every line of the walk, the lines above a selection included. Asking twice for
/// the same step gives the same answer.
pub fn holes_of<'a>(
    step: &Step<'a>,
    tracker: &mut PathTracker<'a>,
    pecks: &PeckValues,
    context: &Json,
) -> (Vec<Hole>, Vec<CycleRefusal>) {
    let mut memory: Box<Memory> = tracker.take_ext::<Memory>(MEMORY).unwrap_or_default();
    let result = holes_with(&mut memory, step, tracker, pecks, context);
    tracker.put_ext(MEMORY, memory);
    result
}

fn holes_with<'a>(
    memory: &mut Memory,
    step: &Step<'a>,
    tracker: &mut PathTracker<'a>,
    pecks: &PeckValues,
    _context: &Json,
) -> (Vec<Hole>, Vec<CycleRefusal>) {
    let key = (
        step as *const Step as usize,
        step.line,
        step.tokens.len(),
        step.masked.clone(),
    );
    if memory.step_key.as_ref() == Some(&key) {
        return memory.result.clone();
    }
    memory.last = None;
    observe(memory, step, tracker);
    let mut result: (Vec<Hole>, Vec<CycleRefusal>) = (Vec::new(), Vec::new());
    let mut end: Option<Decimal> = None;
    let mut ran = step.cycle.as_deref().is_some_and(|c| !c.is_empty());
    if ran {
        let (found, at) = Block::new(memory, step, tracker, pecks).run();
        result = found;
        end = at;
    } else {
        let hidden = hidden_cycle(step, tracker).or_else(|| data_alone(step, tracker));
        if let Some(hidden) = hidden {
            // The tracker stops at a block it cannot place, so it does not report the cycle the
            // block runs: refused, never written as it stands.
            ran = true;
            let written = quote_text(&joined(&step.tokens));
            let reason = if step.kind == "frame" {
                "frame"
            } else {
                "param-unknown"
            };
            result = (
                Vec::new(),
                vec![CycleRefusal {
                    line: step.line,
                    reason: reason.to_string(),
                    written,
                    detail: hidden,
                }],
            );
        }
    }
    let mut found = called_under_cycle(step, tracker, ran);
    if found.is_none() && result.1.is_empty() {
        found = runs_under_mcall(memory, step, tracker, ran);
    }
    if let Some(found) = found {
        let written = quote_text(&joined(&step.tokens));
        result = (
            Vec::new(),
            vec![CycleRefusal {
                line: step.line,
                reason: "call-form".to_string(),
                written,
                detail: found,
            }],
        );
    }
    after(memory, step, tracker, ran, &result, end);
    memory.step_key = Some(key);
    memory.result = result.clone();
    result
}

/// `_hidden_cycle`: the cycle a block runs that the tracker did not report.
fn hidden_cycle(step: &Step, tracker: &PathTracker) -> Option<String> {
    if !["frame", "unknown-code", "machine", "data"].contains(&step.kind) {
        return None;
    }
    let interp = &tracker.interp;
    let mut running = interp.block_flags().cycle;
    if running.as_deref().is_none_or(str::is_empty) && !step.moves.is_empty() {
        running = interp.active_cycle().map(str::to_string);
    }
    let running = running.filter(|r| !r.is_empty())?;
    let entry = interp.entry(&running);
    if !one_of(sets_in(interp, entry).get("cycle"), &["start", "define"])
        && !interp.is_undescribed(&running)
    {
        return None;
    }
    if step.kind == "frame" {
        let system = interp.machine_system().cloned();
        return Some(match system.or_else(|| interp.frame()) {
            Some(frame) => format!("{} (line {})", frame.code, frame.line),
            None => "None (line None)".to_string(),
        });
    }
    let first = step
        .unknown_codes
        .first()
        .cloned()
        .unwrap_or_else(|| step.kind.to_string());
    Some(format!("{} with {}", running, first))
}

/// A move that a signal can end (`mayStopShort`: Fanuc `G31`) written while a cycle is in force.
/// The manuals name the codes that cancel a cycle, and this is none of them; what the block does
/// under one they do not say.
pub fn probe_under_cycle(step: &Step, interp: &ModalInterpreter) -> Option<String> {
    let active = interp.active_cycle().and_then(|code| interp.entry(code))?;
    if !is(interp.entries.of(active).sets.get("cycle"), "start") {
        return None;
    }
    step.entries
        .iter()
        .find(|(entry, _, _)| interp.entries.of(entry).may_stop_short)
        .map(|(entry, _, _)| code_text(entry))
}

/// `_called_under_cycle`: a call, a jump, a loop or a pattern cycle while a cycle runs.
fn called_under_cycle(step: &Step, tracker: &PathTracker, ran: bool) -> Option<String> {
    let interp = &tracker.interp;
    let running = match interp.active_cycle().filter(|c| !c.is_empty()) {
        Some(running) => running.to_string(),
        None if ran => step.cycle.clone().filter(|c| !c.is_empty())?,
        None => return None,
    };
    let called = match probe_under_cycle(step, interp) {
        Some(probe) => probe,
        None => call_of(step, interp)?,
    };
    Some(format!("{} while {} is in force", called, running))
}

/// `_runs_under_mcall`: a block under `MCALL` that runs the cycle on the control although it
/// writes no position.
fn runs_under_mcall(
    memory: &Memory,
    step: &Step,
    tracker: &PathTracker,
    ran: bool,
) -> Option<String> {
    let mcall = memory.mcall.as_ref()?;
    if ran || !step.moves.is_empty() {
        return None;
    }
    let interp = &tracker.interp;
    if interp.active_cycle() != Some(mcall.0 .0.as_str()) {
        return None;
    }
    if step
        .entries
        .iter()
        .any(|(e, _, _)| interp.entries.of(e).sets.get("cycle").truthy())
    {
        return None;
    }
    let straight = step.entries.iter().find(|(e, _, _)| {
        let sets = interp.entries.of(e).sets;
        is(e.get("group"), "motion")
            && one_of(sets.get("motion"), &["rapid", "feed"])
            && !sets.get("path").truthy()
    });
    if let Some((e, _, _)) = straight {
        return Some(format!(
            "{} under MCALL: the control runs the cycle after this block too",
            code_text(e)
        ));
    }
    let motion = match interp.group_code("motion") {
        Some(code) => sets_in(interp, interp.entry(code)),
        None => Sets::default(),
    };
    if !one_of(motion.get("motion"), &["rapid", "feed"]) || motion.get("path").truthy() {
        return None;
    }
    let addresses = tracker.profile.get("addresses");
    let feed = upper_json(addresses.get("feed"));
    let spindle = upper_json(addresses.get("spindle"));
    let wanted = [
        if feed.is_empty() {
            "F".to_string()
        } else {
            feed
        },
        if spindle.is_empty() {
            "S".to_string()
        } else {
            spindle
        },
    ];
    for token in &step.tokens {
        if token.kind == Kind::Word
            && wanted.contains(&upper_opt(token.address.as_deref()))
            && !token.value_text.as_deref().unwrap_or("").is_empty()
        {
            return Some(format!(
                "{} under MCALL: the control runs the cycle after this block too",
                text_of(token)
            ));
        }
    }
    None
}

/// `_data_alone`: a block without a position that writes drilling data of the word cycle in
/// force.
fn data_alone(step: &Step, tracker: &PathTracker) -> Option<String> {
    if !step.moves.is_empty() || step.kind != "none" {
        return None;
    }
    let interp = &tracker.interp;
    let running = interp.active_cycle()?;
    let mut chars = running.chars();
    let first_alpha = chars.next().is_some_and(char::is_alphabetic);
    let second_digit = chars.next().is_some_and(|c| c.is_ascii_digit());
    if running.is_empty() || !first_alpha || !second_digit {
        return None;
    }
    let entry = interp.entry(running);
    if !is(sets_in(interp, entry).get("cycle"), "start") {
        return None;
    }
    let pecks = entry.is_some_and(|entry| roles_of(Some(entry)).values_contains("peck"));
    let feed = upper_json(tracker.profile.get("addresses").get("feed"));
    let feed = if feed.is_empty() {
        "F".to_string()
    } else {
        feed
    };
    let mut params: BTreeSet<String> = entry
        .map(params_of)
        .unwrap_or_default()
        .iter()
        .map(|p| address_of(p).to_uppercase())
        .filter(|address| *address != feed)
        .collect();
    if pecks && one_of(tracker.profile.get("id"), &PECK_VALUE_PROFILES) {
        params.insert(PECK_VALUE.to_string());
    }
    for token in &step.tokens {
        let value_text = token.value_text.as_deref().unwrap_or("");
        let address = upper_opt(token.address.as_deref());
        if token.kind == Kind::Word && params.contains(&address) && !value_text.is_empty() {
            let code = format!("{}{}", address, value_text);
            if interp.entry(&code).is_none() {
                return Some(format!(
                    "{} without a position under {}",
                    text_of(token),
                    running
                ));
            }
        }
    }
    None
}

/// `_q_assignments`: the Klartext parameters `Q200=2` of one line, as made-up words.
fn q_assignments(tokens: &[Token]) -> OrdMap<Token> {
    let mut out = OrdMap::new();
    let count = tokens.len();
    let mut i = 0;
    while i < count {
        let token = &tokens[i];
        if token.kind != Kind::Variable {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < count && tokens[j].kind == Kind::Whitespace {
            j += 1;
        }
        if j >= count || tokens[j].kind != Kind::Operator || lex::py_strip(&tokens[j].text) != "=" {
            i += 1;
            continue;
        }
        let k = j + 1;
        let mut end = k;
        while end < count && !matches!(tokens[end].kind, Kind::Comment | Kind::Continuation) {
            end += 1;
        }
        let value = lex::py_strip(&joined(&tokens[k..end])).to_string();
        let name = lex::py_strip(&token.text).to_uppercase();
        let text = format!("{}={}", lex::py_strip(&token.text), value);
        out.insert(&name, synthetic(&name, &value, Some(text)));
        i = end;
    }
    out
}

/// `_call_arguments`: the arguments of a cycle written as a call, by the address of the
/// parameter at their place.
fn call_arguments(token: &Token, entry: &Json) -> (OrdMap<Token>, BTreeSet<String>) {
    let params = params_of(entry);
    let mut out = OrdMap::new();
    for (at, arg) in split_arguments(token.value_text.as_deref().unwrap_or(""))
        .iter()
        .enumerate()
    {
        let position = at + 1;
        if arg.is_empty() {
            continue;
        }
        let address = if position <= params.len() {
            address_of(params[position - 1]).to_uppercase()
        } else {
            format!("#{}", position)
        };
        let text = format!("{}={}", address, arg);
        out.insert(&address, synthetic(&address, arg, Some(text)));
    }
    let written = out.keys().map(str::to_string).collect();
    (out, written)
}

/// `_observe`: what a line leaves for the lines after it, read before its own cycle is judged.
fn observe(memory: &mut Memory, step: &Step, tracker: &PathTracker) {
    let tokens = &step.tokens;
    let continues = tokens.iter().any(|t| t.kind == Kind::Continuation);
    let entries = &tracker.interp.entries;
    for (entry, _, kind) in &step.entries {
        if *kind == Kind::Keyword && is(entries.of(entry).sets.get("cycle"), "define") {
            memory.defining = Some((code_text(entry), step.line, OrdMap::new()));
        }
    }
    if let Some(defining) = memory.defining.as_mut() {
        for (name, token) in q_assignments(tokens).iter() {
            defining.2.insert(name, token.clone());
        }
        if !continues {
            memory.defined = memory.defining.take();
        }
    }
    if step
        .entries
        .iter()
        .any(|(e, _, _)| is(entries.of(e).sets.get("cycle"), "call-modal-next"))
    {
        memory.mcall = None;
        for token in tokens {
            if token.kind != Kind::Call {
                continue;
            }
            let entry = tracker.interp.entry(token.address.as_deref().unwrap_or(""));
            if let Some(entry) = entry {
                if is(entries.of(entry).sets.get("cycle"), "start") {
                    let (args, written) = call_arguments(token, entry);
                    memory.mcall = Some(((code_text(entry), step.line, args), written));
                }
            }
        }
    }
    for (entry, _, _) in &step.entries {
        let sets = entries.of(entry).sets;
        let comp = sets.get("radiusComp");
        if one_of(comp, &["on", "off"]) {
            memory.comp_on = Some(is(comp, "on"));
        }
        if is(entry.get("group"), "motion")
            && one_of(sets.get("motion"), &["rapid", "feed"])
            && !sets.get("path").truthy()
        {
            let code = code_text(entry);
            if !memory.straight.contains(&code) {
                memory.straight.push(code);
            }
        }
    }
}

/// `_after`: where the tool stands after the line, where the tracker no longer follows it.
fn after(
    memory: &mut Memory,
    step: &Step,
    tracker: &mut PathTracker,
    ran: bool,
    result: &(Vec<Hole>, Vec<CycleRefusal>),
    end: Option<Decimal>,
) {
    let after = step.after.clone();
    if ran {
        after_cycle(memory, step, tracker, &after, &result.0, &result.1, end);
    } else {
        for read in &step.reads {
            if PLANE_AXES.contains(&read.axis.as_str()) && read.incremental != Some(true) {
                memory.shift.remove(&read.axis);
            }
        }
        for axis in PLANE_AXES {
            if position(&after, axis).is_none() {
                memory.shift.remove(axis);
            }
        }
        after_line(memory, step, tracker, position(&after, TOOL_AXIS).cloned());
    }
    if tracker.interp.active_cycle().is_none() {
        // The cycle is cancelled (`G80`, a motion code): its drilling data with it.
        memory.words.clear();
        memory.nowhere = None;
        memory.initial = None;
        memory.initial_token = None;
    }
    if tracker.follows_ways() {
        let words = memory.words.iter();
        let data: Vec<String> = words
            .map(|(address, (token, line, _))| format!("{} {} {}", address, text_of(token), line))
            .collect();
        let fresh =
            !memory.words.is_empty() && memory.words.iter().all(|(_, kept)| kept.1 == step.line);
        let certain = ran && result.1.is_empty() && !result.0.is_empty();
        tracker.set_drill(memory.z.as_ref(), data.join(" "), fresh, certain);
    }
}

fn after_cycle(
    memory: &mut Memory,
    step: &Step,
    tracker: &PathTracker,
    after: &Positions,
    holes: &[Hole],
    refusals: &[CycleRefusal],
    end: Option<Decimal>,
) {
    if !refusals.is_empty() {
        memory.z = None;
        memory.z_token = None;
        memory.shift.clear();
        return;
    }
    if end.is_some() {
        memory.z = end;
        memory.z_token = None;
    }
    let last = match holes.last() {
        Some(hole) => &hole.end,
        None => return,
    };
    let report = match tracker.report_units.as_deref() {
        Some(units) if units == "mm" || units == "inch" => units,
        _ => "mm",
    };
    let units = match step.units.as_deref() {
        Some(units) if !units.is_empty() => units,
        _ => report,
    };
    for axis in PLANE_AXES {
        let where_ = position(after, axis);
        let real = convert(last.get(axis), Some(units), report);
        match (where_, real) {
            (Some(where_), Some(real)) if real != *where_ => {
                memory.shift.insert(axis, sub(&real, where_));
            }
            _ => {
                memory.shift.remove(axis);
            }
        }
    }
}

fn after_line(memory: &mut Memory, step: &Step, tracker: &mut PathTracker, value: Option<Decimal>) {
    if let Some(value) = value {
        let mut token: Option<Token> = None;
        for read in &step.reads {
            if read.axis == TOOL_AXIS
                && read.incremental == Some(false)
                && read.value.as_ref() == Some(&value)
            {
                token = Some(step.tokens[read.token].clone());
            }
        }
        if token.is_none() && memory.z.as_ref() == Some(&value) {
            token = memory.z_token.clone();
        }
        memory.z = Some(value);
        memory.z_token = token;
        return;
    }
    if tracker.levels.contains(TOOL_AXIS) && memory.z.is_some() {
        let reads: Vec<_> = step.reads.iter().filter(|r| r.axis == TOOL_AXIS).collect();
        if !reads.is_empty() {
            // T011: an increment from a level the program wrote stays on a written level.
            let mut total = memory.z.clone();
            let units = match step.units.as_deref() {
                Some(units) if !units.is_empty() => units.to_string(),
                _ => "mm".to_string(),
            };
            for read in reads {
                let text = match &step.tokens[read.token].value {
                    Some(literal) => tracker.readings.get(literal, Some("length"), &units).0,
                    None => None,
                };
                let (text, sum) = match (read.incremental, text, &total) {
                    (Some(true), Some(text), Some(sum)) => (text, sum.clone()),
                    _ => {
                        total = None;
                        break;
                    }
                };
                let target = match tracker.report_units.as_deref() {
                    Some(report) if !report.is_empty() => report.to_string(),
                    _ => units.clone(),
                };
                let length = Decimal::parse(&text).expect("a reading is a number");
                let converted =
                    convert(Some(&length), Some(&units), &target).expect("a converted number");
                total = Some(add(&sum, &converted));
            }
            memory.z = total;
            memory.z_token = None;
        }
        return;
    }
    memory.z = None;
    memory.z_token = None;
}

/// One hole's position and the move of the block to it.
type Target = (OrdMap<Decimal>, Option<OrdMap<Decimal>>);

/// `_Block`: one block that runs a cycle, judged and worked out into holes.
struct Block<'t, 'a> {
    memory: &'t mut Memory,
    step: &'t Step<'a>,
    tracker: &'t mut PathTracker<'a>,
    pecks: &'t PeckValues,
    found: Vec<(&'static str, String)>,
    written: String,
    units: String,
    report: String,
    entry: Option<&'a Json>,
    start_z: Option<Decimal>,
    codes: HashMap<usize, &'a Json>,
    words: OrdMap<Token>,
    schema: Option<&'a Json>,
    call_shift: Option<Decimal>,
    call_point: OrdMap<usize>,
    /// How the levels of a cycle written as words are read.
    modes: LevelModes,
    /// Why a re-entry distance the control works out itself is not known.
    advance_unknown: Option<String>,
}

impl<'t, 'a> Block<'t, 'a> {
    fn new(
        memory: &'t mut Memory,
        step: &'t Step<'a>,
        tracker: &'t mut PathTracker<'a>,
        pecks: &'t PeckValues,
    ) -> Block<'t, 'a> {
        let written = quote_text(&joined(&step.tokens));
        let mut units = step.units.clone().unwrap_or_default();
        if units != "mm" && units != "inch" {
            units = tracker.interp.units().value.clone();
        }
        let units = if units == "mm" || units == "inch" {
            units
        } else {
            "mm".to_string()
        };
        let report = match tracker.report_units.as_deref() {
            Some(report) if report == "mm" || report == "inch" => report.to_string(),
            _ => units.clone(),
        };
        Block {
            memory,
            step,
            tracker,
            pecks,
            found: Vec::new(),
            written,
            units,
            report,
            entry: None,
            start_z: None,
            codes: HashMap::new(),
            words: OrdMap::new(),
            schema: None,
            call_shift: None,
            call_point: OrdMap::new(),
            modes: LevelModes::default(),
            advance_unknown: None,
        }
    }

    fn refuse(&mut self, reason: &'static str, detail: impl Into<String>) {
        let detail = detail.into();
        if !self.found.iter().any(|(r, d)| *r == reason && *d == detail) {
            self.found.push((reason, detail));
        }
    }

    fn refusals(&self) -> Vec<CycleRefusal> {
        self.found
            .iter()
            .map(|(reason, detail)| CycleRefusal {
                line: self.step.line,
                reason: reason.to_string(),
                written: self.written.clone(),
                detail: detail.clone(),
            })
            .collect()
    }

    /// Where the tool stands before the block on an axis of the plane; `None` where a jump, a
    /// loop or a block that can be skipped leaves it elsewhere. A block that writes increments
    /// moves by them wherever it starts.
    fn before(&self, axis: &str, incremental: bool) -> Option<&'t Decimal> {
        if self.tracker.follows_ways() && !incremental && self.step.unsure.contains(axis) {
            return None;
        }
        position(&self.step.before, axis)
    }

    /// The axis of the plane whose position is not known, and the count of 0 that left it so.
    fn nowhere(&self, axis: &str) -> String {
        match &self.memory.nowhere {
            Some((repeat, line)) if !self.step.unsure.contains(axis) => {
                format!("{}, not known after {} on line {}", axis, repeat, line)
            }
            _ => axis.to_string(),
        }
    }

    /// A tracker position (report units) in the block's units.
    fn col(&self, value: Option<&Decimal>) -> Option<Decimal> {
        convert(value, Some(&self.report), &self.units)
    }

    /// A tracker position in the plane, where the tool really stands, in the block's units.
    fn plane(&self, value: Option<&Decimal>, axis: &str) -> Option<Decimal> {
        let value = value?;
        let shift = self.memory.shift.get(axis).cloned().unwrap_or_else(zero);
        self.col(Some(&add(value, &shift)))
    }

    fn token(&self, at: usize) -> &'t Token {
        &self.step.tokens[at]
    }

    fn interp(&self) -> &ModalInterpreter<'a> {
        &self.tracker.interp
    }

    fn profile(&self) -> &'a Json {
        self.tracker.profile
    }

    /// The profile of the program is one of `ids`.
    fn profile_is(&self, ids: &[&str]) -> bool {
        one_of(self.profile().get("id"), ids)
    }

    fn roles(&mut self, entry: &Json) -> OrdMap<&'static str> {
        roles(self.memory, &self.tracker.entries, entry)
    }

    // -- the run ----------------------------------------------------------------

    fn run(mut self) -> ((Vec<Hole>, Vec<CycleRefusal>), Option<Decimal>) {
        let holes = match self.work() {
            Ok(holes) => holes,
            Err(err) => {
                self.refuse(err.reason, err.detail);
                Vec::new()
            }
        };
        if !self.found.is_empty() {
            return ((Vec::new(), self.refusals()), None);
        }
        let end = match holes.last() {
            Some(hole) => hole.end.get(TOOL_AXIS).cloned(),
            None => self.start_z.clone(),
        };
        let end = convert(end.as_ref(), Some(&self.units), &self.report);
        ((holes, Vec::new()), end)
    }

    fn work(&mut self) -> Result<Vec<Hole>, CycleError> {
        let step = self.step;
        let running = step.cycle.clone().unwrap_or_default();
        let entry = self.interp().entry(&running);
        self.entry = entry;
        self.start_z = None;
        let entry = match entry {
            Some(entry) => entry,
            None => {
                self.refuse("no-schema", running);
                return Ok(Vec::new());
            }
        };
        if self.memory.peck_value_of != running {
            // "Modal during the cycle" does not say whether another cycle code takes it over.
            self.memory.peck_value_of.clear();
        }
        if self.interp().entries.of(entry).threads_truthy || self.interp().block_flags().pitch_feed
        {
            self.refuse("tapping", running);
            return Ok(Vec::new());
        }
        let expand = match expand_of(Some(entry)) {
            Some(expand) => expand,
            None => {
                self.refuse("no-schema", running);
                return Ok(Vec::new());
            }
        };
        self.codes = code_tokens(step, self.interp());
        let kind = self.interp().entries.of(entry).sets.get("cycle");
        let call_token = (0..step.tokens.len()).find(|at| {
            step.tokens[*at].kind == Kind::Call
                && self.codes.get(at).is_some_and(|e| std::ptr::eq(*e, entry))
        });
        let calls: Vec<(usize, &'a Json)> = (0..step.tokens.len())
            .filter_map(|at| {
                let e = *self.codes.get(&at)?;
                if one_of(
                    self.interp().entries.of(e).sets.get("cycle"),
                    &["call", "call-modal"],
                ) {
                    Some((at, e))
                } else {
                    None
                }
            })
            .collect();
        let mut removed: BTreeSet<usize> = BTreeSet::new();
        let mut own: Vec<usize> = Vec::new();
        let mut keep_block = false;
        let mut plane_words: Vec<usize> = Vec::new();
        let mut approach: Option<String> = None;
        let mut call_code: Option<String> = None;
        let written: OrdMap<Token>;
        let lines: OrdMap<i64>;
        let form: &'static str;
        if is(kind, "define") {
            form = "define";
            let defined = self
                .memory
                .defined
                .clone()
                .filter(|defined| defined.0 == code_text(entry));
            let defined = match defined {
                Some(defined) => defined,
                None => {
                    self.refuse("value-missing", format!("the definition of {}", running));
                    return Ok(Vec::new());
                }
            };
            written = defined.2.clone();
            let mut at_lines = OrdMap::new();
            for address in written.keys() {
                at_lines.insert(address, defined.1);
            }
            lines = at_lines;
            let call = calls.first().copied();
            call_code = match call {
                Some((_, e)) => Some(code_text(e)),
                None => self
                    .interp()
                    .modal_call()
                    .filter(|c| !c.is_empty())
                    .map(str::to_string),
            };
            if let Some((_, call_entry)) = call {
                if !positions_elsewhere(call_entry).is_empty() {
                    // Wave Y (T094): a call that runs the cycle at points of its own that are
                    // not axis words.
                    self.refuse("call-form", code_text(call_entry));
                    return Ok(Vec::new());
                }
            }
            match call {
                Some(call) if !cycle_positions(call.1).is_empty() => {
                    let named = cycle_positions(call.1);
                    let any_named = step.tokens.iter().any(|t| {
                        t.kind == Kind::Word && named.contains(&upper_opt(t.address.as_deref()))
                    });
                    if !any_named {
                        // `CYCL CALL PAT`: its points are in a pattern or a table elsewhere.
                        self.refuse("call-form", code_text(call.1));
                        return Ok(Vec::new());
                    }
                    approach = self.call_position(call, &mut removed, &mut own);
                    if approach.is_none() {
                        return Ok(Vec::new());
                    }
                }
                Some(call) if step.tokens[call.0].kind == Kind::Keyword => {
                    // `CYCL CALL`: at the position the tool stands at; the call word leaves.
                    removed.insert(call.0);
                    for at in 0..step.tokens.len() {
                        if self
                            .codes
                            .get(&at)
                            .is_some_and(|e| std::ptr::eq(*e, call.1))
                        {
                            removed.insert(at);
                        }
                    }
                    own = self.others(&removed);
                }
                _ => {
                    // `M99`/`M89` on a positioning block, or a positioning block under `M89`:
                    // the block stays, without its call word, and the hole follows it.
                    keep_block = true;
                    if let Some(call) = call {
                        removed.insert(call.0);
                    }
                }
            }
        } else if let Some(call_at) = call_token {
            form = "call";
            written = call_arguments(&step.tokens[call_at], entry).0;
            let mut at_lines = OrdMap::new();
            for address in written.keys() {
                at_lines.insert(address, step.line);
            }
            lines = at_lines;
            removed.insert(call_at);
            own = self.others(&removed);
            if !step.moves.is_empty() {
                // A block with its own move and the call: the block stays without its call and
                // the holes follow it (fix batch 1, NC-4).
                keep_block = true;
            }
        } else if let Some(((code, line, args), _)) = self
            .memory
            .mcall
            .as_ref()
            .filter(|m| m.0 .0 == code_text(entry))
            .cloned()
        {
            form = "call";
            written = args;
            let mut at_lines = OrdMap::new();
            for address in written.keys() {
                at_lines.insert(address, line);
            }
            lines = at_lines;
            let _ = code;
            call_code = Some("MCALL".to_string());
            keep_block = true;
        } else {
            form = "word";
            let (w, l) = self.word_data(entry, &mut removed, &mut own, &mut plane_words);
            written = w;
            lines = l;
            if !self.found.is_empty() {
                return Ok(Vec::new());
            }
        }
        let roles = self.roles(entry);
        // The variant picks the schema.
        let mut variant: Option<String> = None;
        if expand.as_obj().is_some_and(|obj| obj.contains_key("cases")) {
            let by = upper_json(expand.get("by"));
            if let Some(token) = written.get(&by) {
                let value = lex::py_strip(token.value_text.as_deref().unwrap_or(""));
                if !value.is_empty() {
                    variant = Some(value.to_string());
                }
            }
        }
        let schema = match schema_for(Some(expand), variant.as_deref()) {
            Some(schema) => schema,
            None => {
                self.refuse(
                    "variant-unknown",
                    format!(
                        "{}={}",
                        upper_json(expand.get("by")),
                        variant.as_deref().unwrap_or("")
                    ),
                );
                return Ok(Vec::new());
            }
        };
        let defaults = schema.get("defaults");
        let mut words: OrdMap<Token> = OrdMap::new();
        for (address, token) in written.iter() {
            let role = match roles.get(address) {
                Some(role) => *role,
                None if address == PECK_VALUE => "advance",
                None => {
                    let text = text_of(token);
                    self.refuse(
                        "param-unknown",
                        if text.is_empty() {
                            address.to_string()
                        } else {
                            text
                        },
                    );
                    continue;
                }
            };
            if role == "default" {
                let wanted = defaults.get(address);
                if !at_default(token.value_text.as_deref(), wanted) {
                    self.refuse("param-not-default", text_of(token));
                }
                continue;
            }
            if role == "variant" || role == "position" {
                continue;
            }
            words.insert(role, token.clone());
        }
        if !self.found.is_empty() {
            return Ok(Vec::new());
        }
        self.words = words;
        self.schema = Some(schema);
        let (mut retract, mut clearance) = needs_peck_values(Some(schema));
        if self.writes_peck_value() {
            // The program writes the value itself (`,D`): the form's is not asked for.
            (retract, clearance) = (false, false);
        }
        if retract && self.pecks.retract.is_none() {
            self.refuse("peck-retract-missing", "");
        }
        if clearance && self.pecks.clearance.is_none() {
            self.refuse("peck-clearance-missing", "");
        }
        self.check_state();
        let mut values = self.read_values();
        if !self.found.is_empty() {
            return Ok(Vec::new());
        }
        let incremental = form == "word" && self.interp().distance() == "incremental";
        let (positions, start_z) = self.positions(
            form,
            keep_block,
            &plane_words,
            incremental,
            &values,
            approach.is_some(),
        );
        self.start_z = start_z.clone();
        if !self.found.is_empty() {
            return Ok(Vec::new());
        }
        let start_z = start_z.expect("a start level");
        // The start level: Fanuc's initial level (kept for the holes after the first, set again
        // by a block that starts the cycle again), else where the tool stands.
        let start_level = if is(schema.get("returnBy"), "code") {
            let starts = self
                .codes
                .values()
                .any(|e| is(self.interp().entries.of(e).sets.get("cycle"), "start"));
            if starts && self.memory.initial.is_some() {
                let initial = self.col(self.memory.initial.as_ref());
                if initial.as_ref() != Some(&start_z) {
                    self.refuse(
                        "start-unknown",
                        "the initial level, with a cycle code written while a cycle is in force below it",
                    );
                    return Ok(Vec::new());
                }
            }
            if starts || self.memory.initial.is_none() {
                if starts {
                    let level = convert(Some(&start_z), Some(&self.units), &self.report);
                    if self.memory.initial != level || self.memory.initial_token.is_none() {
                        self.memory.initial_token = self.memory.z_token.clone();
                    }
                    self.memory.initial = level;
                } else {
                    self.refuse("start-unknown", "the initial level");
                    return Ok(Vec::new());
                }
            }
            self.col(self.memory.initial.as_ref())
                .expect("an initial level")
        } else {
            start_z.clone()
        };
        if let Some(shift) = self.call_shift.clone() {
            let surface = values.get("surface").cloned().expect("a surface");
            values.insert("surface", add(&surface, &shift));
        }
        if let Some(mode) = self.step.ways.modes.iter().copied().find(|mode| {
            let data = &self.memory.words;
            match *mode {
                CYCLE_MODE => data.is_empty() || data.iter().any(|(_, kept)| kept.1 != step.line),
                RETURN_MODE => is(schema.get("returnBy"), "code"),
                _ => true,
            }
        }) {
            self.refuse(
                "start-unknown",
                format!(
                    "the {} is not the same on every way to this block",
                    path::WAY_MODES[mode]
                ),
            );
        }
        let return_mode = self.return_mode(schema);
        if !self.found.is_empty() {
            return Ok(Vec::new());
        }
        let levels = levels_in(schema, &values, &start_level, self.modes, return_mode)?;
        self.check_levels(schema, &levels, &values);
        if !self.found.is_empty() {
            return Ok(Vec::new());
        }
        self.own_advance(&levels, &mut values);
        let mut holes = Vec::new();
        let mut z = Some(start_z);
        let mut here: OrdMap<Option<Decimal>> = OrdMap::new();
        for axis in PLANE_AXES {
            // A cycle written as words or called at a point moves to its hole; any other runs
            // where the block's own move left the tool.
            let value = if form == "word" || approach.is_some() {
                self.plane(self.before(axis, incremental), axis)
            } else {
                positions.first().and_then(|p| p.0.get(axis).cloned())
            };
            here.insert(axis, value);
        }
        for (place, approach_to) in &positions {
            let mut builder = HoleBuilder::new(
                self,
                step.line,
                &running,
                schema,
                &levels,
                &values,
                place,
                approach_to.as_ref(),
                approach.as_deref(),
                &here,
                z.clone(),
            );
            holes.push(builder.build()?);
            z = builder.cur.get(TOOL_AXIS).cloned().flatten();
            let mut next = OrdMap::new();
            for axis in PLANE_AXES {
                next.insert(axis, builder.cur.get(axis).cloned().flatten());
            }
            here = next;
        }
        let returns_by_code = is(schema.get("returnBy"), "code");
        let first_line = lines.iter().map(|(_, n)| *n).fold(step.line, i64::min);
        let read = CycleRead {
            line: step.line,
            code: running.clone(),
            entry: place_of(self.tracker.codes, entry),
            schema: schema.clone(),
            form,
            words: self.words.clone(),
            units: self.units.clone(),
            incremental,
            distance: Some(self.interp().distance().to_string()),
            call: call_code,
            removed,
            own,
            keep_block,
            plane_words,
            approach,
            feed: self
                .interp()
                .feed()
                .filter(|f| !f.value_text.is_empty() && !f.variable)
                .map(|f| f.value_text.clone()),
            spindle: self.spindle_code(),
            level_token: if returns_by_code {
                self.memory.initial_token.clone()
            } else {
                self.memory.z_token.clone()
            },
            first_line,
            returns_low: return_mode == Some("initial")
                && levels
                    .get("depth")
                    .is_some_and(|depth| start_level <= *depth),
        };
        self.memory.last = Some(read);
        Ok(holes)
    }

    // -- what the block writes ---------------------------------------------------

    /// The significant tokens of the block that stay (not the block number, not removed).
    fn others(&self, removed: &BTreeSet<usize>) -> Vec<usize> {
        (0..self.step.tokens.len())
            .filter(|at| {
                !removed.contains(at)
                    && !matches!(
                        self.step.tokens[*at].kind,
                        Kind::Whitespace | Kind::BlockNumber | Kind::Continuation
                    )
            })
            .collect()
    }

    /// A cycle written as words (Fanuc): the block's parameter words over the drilling data in
    /// force (it stays until the cycle is cancelled, the repeat count excepted).
    fn word_data(
        &mut self,
        entry: &Json,
        removed: &mut BTreeSet<usize>,
        own: &mut Vec<usize>,
        plane_words: &mut Vec<usize>,
    ) -> (OrdMap<Token>, OrdMap<i64>) {
        let params: BTreeSet<String> = params_of(entry)
            .iter()
            .map(|p| address_of(p).to_uppercase())
            .collect();
        let addresses = self.profile().get("addresses");
        let mut allowed: BTreeSet<String> = ["G", "M", "S", "T", "F"]
            .iter()
            .map(|a| a.to_string())
            .collect();
        for key in ["tool", "feed", "spindle"] {
            allowed.insert(upper_json(addresses.get(key)));
        }
        allowed.remove("");
        let roles = self.roles(entry);
        // The words of a code the block is refused for below (`G43 H2`) are no second refusal.
        let mut covered: BTreeSet<String> = BTreeSet::new();
        for at in 0..self.step.tokens.len() {
            if let Some(e) = self.codes.get(&at) {
                let sets = self.interp().entries.of(e).sets;
                if !is(sets.get("cycle"), "start")
                    && (is(e.get("group"), "motion") || sets.get("lengthComp").truthy())
                {
                    for p in params_of(e) {
                        covered.insert(address_of(p).to_uppercase());
                    }
                }
            }
        }
        let mut block: OrdMap<usize> = OrdMap::new();
        for at in 0..self.step.tokens.len() {
            let token = self.token(at);
            if let Some(entry_of) = self.codes.get(&at).copied() {
                let sets = self.interp().entries.of(entry_of).sets;
                if is(sets.get("cycle"), "start") {
                    removed.insert(at);
                } else if is(entry_of.get("group"), "motion") {
                    // A motion code and a drilling cycle in one block: the control cancels the
                    // cycle, whatever the order of the two.
                    self.refuse(
                        "param-unknown",
                        format!("{}, a motion code in the cycle block", text_of(token)),
                    );
                } else if sets.get("lengthComp").truthy() {
                    // Fix batch 1 (NC-16): a tool length offset taken in the cycle block.
                    self.refuse(
                        "param-unknown",
                        format!(
                            "{}, a tool length offset code in the cycle block",
                            text_of(token)
                        ),
                    );
                } else {
                    own.push(at);
                }
                continue;
            }
            if matches!(
                token.kind,
                Kind::Whitespace | Kind::BlockNumber | Kind::Continuation
            ) {
                continue;
            }
            let address = match token.address.as_deref() {
                Some(address) if token.kind == Kind::Word && !address.is_empty() => {
                    address.to_uppercase()
                }
                _ => {
                    own.push(at);
                    continue;
                }
            };
            if params.contains(&address) {
                removed.insert(at);
                block.insert(&address, at);
                if roles.get(&address) == Some(&"position") {
                    plane_words.push(at);
                }
                continue;
            }
            if !allowed.contains(&address) {
                if covered.contains(&address) {
                    continue;
                }
                if address == PECK_VALUE && roles.values_contains("peck") {
                    if self.profile_is(&PECK_VALUE_PROFILES) {
                        removed.insert(at);
                        block.insert(&address, at);
                    } else {
                        self.refuse(
                            "param-unknown",
                            format!(
                                "{}, the peck clearance written in the cycle block, which gEdit does not read yet",
                                text_of(token)
                            ),
                        );
                    }
                } else {
                    self.refuse("param-unknown", text_of(token));
                }
                continue;
            }
            own.push(at);
        }
        if let Some(at) = block.get(PECK_VALUE).copied() {
            self.check_peck_value(at, &block, &roles);
        }
        let distances = self.interp().distance() == "incremental";
        let mut data: OrdMap<Kept> = self.memory.words.clone();
        for (address, at) in block.iter() {
            data.insert(
                address,
                (self.token(*at).clone(), self.step.line, distances),
            );
        }
        let mut kept = OrdMap::new();
        for (address, value) in data.iter() {
            let role = roles.get(address).copied();
            if !role.is_some_and(|r| ONE_BLOCK_ROLES.contains(&r)) && role != Some("position") {
                kept.insert(address, value.clone());
            }
        }
        self.memory.words = kept;
        // Data another cycle code left is no value of this cycle.
        let mut words = OrdMap::new();
        let mut lines = OrdMap::new();
        let mut levels: [Option<Kept>; 2] = [None, None];
        for (address, kept) in data.iter() {
            if params.contains(address)
                && (roles.get(address) != Some(&"position") || block.contains_key(address))
            {
                words.insert(address, kept.0.clone());
                lines.insert(address, kept.1);
                match roles.get(address).copied() {
                    Some("r-plane") => levels[0] = Some(kept.clone()),
                    Some("depth") => levels[1] = Some(kept.clone()),
                    _ => {}
                }
            }
        }
        if let Some((token, line, _)) = data.get(PECK_VALUE) {
            if roles.values_contains("peck") {
                if self.found.is_empty() && self.memory.peck_value_of.is_empty() {
                    self.refuse(
                        "param-unknown",
                        format!(
                            "{} (line {}), written for another cycle code; the manual does not say whether it still counts",
                            text_of(token),
                            line
                        ),
                    );
                }
                words.insert(PECK_VALUE, token.clone());
                lines.insert(PECK_VALUE, *line);
            }
        }
        let [r_plane, depth] = levels;
        self.modes = LevelModes {
            r_plane: r_plane.as_ref().is_some_and(|kept| kept.2),
            depth: depth.as_ref().is_some_and(|kept| kept.2),
        };
        if let (Some(r_plane), Some(depth)) = (r_plane, depth) {
            if depth.2 && !r_plane.2 && r_plane.1 > depth.1 {
                // A depth measured from an R point the program has put elsewhere since, in the
                // other distance mode. No manual says from which of the two it counts.
                self.refuse(
                    "param-unknown",
                    format!(
                        "{} (line {}), a distance from the R point before {}",
                        text_of(&depth.0),
                        depth.1,
                        text_of(&r_plane.0)
                    ),
                );
            }
        }
        (words, lines)
    }

    /// The cycle has its peck value from the program, not from the form.
    fn writes_peck_value(&self) -> bool {
        self.words
            .get("advance")
            .is_some_and(|token| upper_opt(token.address.as_deref()) == PECK_VALUE)
    }

    /// A [`PECK_VALUE`] in the cycle block, the token at `at`: above 0, and in a block that
    /// drills. What any other one does no manual says.
    fn check_peck_value(&mut self, at: usize, block: &OrdMap<usize>, roles: &OrdMap<&'static str>) {
        let token = self.token(at);
        let word = |wanted: &[&str]| {
            block
                .iter()
                .find(|(address, _)| roles.get(address).is_some_and(|r| wanted.contains(r)))
                .map(|(_, at)| self.token(*at))
        };
        let none = word(&["repeat"])
            .and_then(decimal_of)
            .is_some_and(|count| count.is_zero());
        let why = if none || word(&["position", "r-plane", "depth"]).is_none() {
            Some("in a block that drills no hole")
        } else if decimal_of(token).is_some_and(|value| value <= zero()) {
            Some("a peck clearance of 0 or less")
        } else {
            None
        };
        self.memory.peck_value_of = match why {
            Some(_) => String::new(),
            None => self.step.cycle.clone().unwrap_or_default(),
        };
        if let Some(why) = why {
            self.refuse("param-unknown", format!("{}, {}", text_of(token), why));
        }
    }

    /// `CYCL CALL POS X… Y… Z…`: returns the approach (`rapid`, the feed word, `""`).
    fn call_position(
        &mut self,
        call: (usize, &'a Json),
        removed: &mut BTreeSet<usize>,
        own: &mut Vec<usize>,
    ) -> Option<String> {
        let (token_at, entry) = call;
        let named = cycle_positions(entry);
        let addresses = self.profile().get("addresses");
        let rapid = upper_json(addresses.get("rapid"));
        let feed_address = upper_json(addresses.get("feed"));
        let feed_address = if feed_address.is_empty() {
            "F".to_string()
        } else {
            feed_address
        };
        removed.insert(token_at);
        for at in 0..self.step.tokens.len() {
            if self.codes.get(&at).is_some_and(|e| std::ptr::eq(*e, entry)) {
                removed.insert(at);
            }
        }
        let mut point: OrdMap<usize> = OrdMap::new();
        let mut approach = String::new();
        for at in 0..self.step.tokens.len() {
            let other = self.token(at);
            if other.kind == Kind::Keyword
                && !rapid.is_empty()
                && py_split(&other.text).concat().to_uppercase() == rapid
            {
                approach = "rapid".to_string();
                removed.insert(at);
                continue;
            }
            let address = match other.address.as_deref() {
                Some(address) if other.kind == Kind::Word && !address.is_empty() => address,
                _ => continue,
            };
            if removed.contains(&at) {
                continue;
            }
            let address = address.to_uppercase();
            if named.contains(&address) {
                if other.incremental {
                    self.refuse(
                        "call-form",
                        format!("{}, an incremental position", text_of(other)),
                    );
                }
                point.insert(&address, at);
                removed.insert(at);
            } else if address == feed_address && approach != "rapid" {
                approach = text_of(other);
                removed.insert(at);
            }
        }
        own.extend(self.others(removed));
        let missing: String = [PLANE_AXES[0], PLANE_AXES[1], TOOL_AXIS]
            .iter()
            .filter(|a| !point.contains_key(a))
            .copied()
            .collect();
        if !missing.is_empty() {
            self.refuse(
                "call-form",
                format!("{} without {}", code_text(entry), missing),
            );
            return None;
        }
        self.call_point = point;
        Some(approach)
    }

    // -- the values --------------------------------------------------------------

    /// The values of the roles, read on the machine (a length) or as written (a count).
    fn read_values(&mut self) -> OrdMap<Decimal> {
        let schema = self.schema.expect("a schema");
        let mut values: OrdMap<Decimal> = OrdMap::new();
        let mut zero_out: Option<String> = None;
        let words: Vec<(String, Token)> = self
            .words
            .iter()
            .map(|(role, token)| (role.to_string(), token.clone()))
            .collect();
        for (role, token) in &words {
            let literal = match &token.value {
                Some(literal) => literal,
                None => {
                    self.refuse("expression", text_of(token));
                    continue;
                }
            };
            let role = role.as_str();
            if LENGTH_ROLES.contains(&role) {
                let units = self.units.clone();
                let (text, _) = self.tracker.readings.get(literal, Some("length"), &units);
                match text {
                    Some(text) => {
                        let mut value = Decimal::parse(&text).expect("a reading is a number");
                        if role == "peck" && value < zero() && self.profile_is(&PECK_SIGN_IGNORED) {
                            value = sub(&zero(), &value);
                        }
                        values.insert(role, value)
                    }
                    None => self.refuse("machine-dependent", text_of(token)),
                }
            } else if COUNT_ROLES.contains(&role) {
                let number = match whole(Some(&lex::decimal_of(literal))) {
                    Some(number) if number >= zero() => number,
                    _ => {
                        self.refuse(
                            "value-missing",
                            format!("{}, not a whole number of 0 or more", text_of(token)),
                        );
                        continue;
                    }
                };
                if role == "repeat" && number > Decimal::from_int(MAX_REPEAT) {
                    // Fix batch 1 (CODE-1): a count nobody meant, never millions of holes.
                    self.refuse(
                        "value-missing",
                        format!("{}, more than {} repeats", text_of(token), MAX_REPEAT),
                    );
                    continue;
                }
                values.insert(role, number);
            } else if role == "feed" || role == "feed-out" {
                let number = lex::decimal_of(literal);
                if role == "feed-out"
                    && number.is_zero()
                    && one_of(schema.get("feedOutZero"), &FEED_OUT_ZERO)
                {
                    // 0 means another feed where the manual says so (Klartext 201 Q208=0).
                    zero_out = Some(modal::py_str(schema.get("feedOutZero")));
                    continue;
                }
                if number <= zero() {
                    // Any other feed of 0 or less moves nothing: refused, never guessed.
                    self.refuse(
                        "value-missing",
                        format!("{}, a feed of 0 or less", text_of(token)),
                    );
                    continue;
                }
                values.insert(role, number);
            } else {
                values.insert(role, lex::decimal_of(literal));
            }
        }
        if let Some(zero_out) = zero_out {
            // The moves at the feed-out run at the named feed: its word as written, or, where
            // the block leaves it out, the feed in force.
            if let Some(token) = self.words.get(&zero_out).cloned() {
                self.words.insert("feed-out", token);
                if let Some(value) = values.get(&zero_out).cloned() {
                    values.insert("feed-out", value);
                }
            } else {
                self.words.remove("feed-out");
            }
        }
        if let Some(relative) = values.get("first-peck-relative").cloned() {
            if !relative.is_zero() || !values.contains_key("first-peck") {
                let surface = values.get("surface").cloned();
                let mode = schema.get("relativeDepth");
                match surface {
                    Some(surface) if one_of(mode, &["signed", "into-material"]) => {
                        if is(mode, "signed") {
                            values.insert("first-peck", add(&surface, &relative));
                        } else {
                            if relative < zero() {
                                self.refuse("depth-direction", "a relative first peck below 0");
                            }
                            values.insert("first-peck", sub(&surface, &relative));
                        }
                    }
                    _ => self.refuse(
                        "value-missing",
                        "the surface the first peck is measured from",
                    ),
                }
            }
        }
        values
    }

    /// The re-entry distance of 0 the control works out itself ([`OWN_ADVANCE_CYCLE`]): the value
    /// in its place, or why it is not known.
    fn own_advance(&mut self, levels: &OrdMap<Decimal>, values: &mut OrdMap<Decimal>) {
        let own = self.entry.map(code_text).as_deref() == Some(OWN_ADVANCE_CYCLE);
        if !own || !values.get("advance").is_some_and(Decimal::is_zero) {
            return;
        }
        let (Some(top), Some(depth)) = (levels.get("clearance"), levels.get("depth")) else {
            return;
        };
        let deepest = Decimal::parse(OWN_ADVANCE_DEPTH).expect("a number");
        let why = if self.units != "mm" {
            "the manuals give it in mm only".to_string()
        } else if sub(top, depth) > deepest {
            format!(
                "for a hole deeper than {} mm the manuals do not agree on it",
                OWN_ADVANCE_DEPTH
            )
        } else {
            let value = Decimal::parse(OWN_ADVANCE).expect("a number");
            values.insert("advance", value);
            self.words
                .insert("advance", synthetic("_DIS1", OWN_ADVANCE, None));
            return;
        };
        self.advance_unknown = Some(format!(
            "with _DIS1=0 the control works out itself how far above the last bottom the feed \
             starts again, and {}; write the distance into _DIS1",
            why
        ));
    }

    /// The modal state the cycle runs in (plan §6.3 rule 9).
    fn check_state(&mut self) {
        let interp = &self.tracker.interp;
        let mut comp = self.memory.comp_on == Some(true);
        for (_, value) in interp.groups() {
            if is(
                sets_in(interp, interp.entry(&value.code)).get("radiusComp"),
                "on",
            ) {
                comp = true;
            }
        }
        let plane = interp.plane().to_string();
        let frame = interp.machine_system().cloned().or_else(|| interp.frame());
        if comp {
            self.refuse("radius-comp", "");
        }
        if plane != PLANE {
            self.refuse("plane", plane);
        }
        if let Some(frame) = frame {
            self.refuse("frame", format!("{} (line {})", frame.code, frame.line));
        }
        let groups = database(self.memory, &self.tracker.entries)
            .distance
            .clone();
        if !groups.is_empty() {
            let interp = &self.tracker.interp;
            let distance = interp.distance();
            if (distance != "absolute" && distance != "incremental")
                || group_state(interp, &groups).iter().any(|v| assumed(v))
            {
                self.refuse("distance-assumed", "");
            }
        }
    }

    /// `CodeSets.cycleReturn` of the code in force (`returnBy: 'code'`).
    fn return_mode(&mut self, schema: &Json) -> Option<&'static str> {
        if !is(schema.get("returnBy"), "code") {
            return None;
        }
        let groups = database(self.memory, &self.tracker.entries).returns.clone();
        let interp = &self.tracker.interp;
        for value in group_state(interp, &groups) {
            if assumed(value) {
                continue;
            }
            if let Some(mode) = cycle_return_of(interp.entry(&value.code)) {
                return Some(mode);
            }
        }
        self.refuse("return-assumed", "");
        None
    }

    /// Every level a step goes to, and the values the steps take, are there.
    fn check_levels(&mut self, schema: &Json, levels: &OrdMap<Decimal>, values: &OrdMap<Decimal>) {
        let has = |level: &Json| level.as_str().is_some_and(|l| levels.contains_key(l));
        for step in schema.get("steps").items() {
            let kind = step.get("step");
            if one_of(kind, &["rapid", "feed"]) {
                let level = step.get("to");
                if !has(level) {
                    self.refuse("value-missing", level_words(level));
                }
            } else if is(kind, "pecks") {
                if !levels.contains_key("depth") {
                    self.refuse("value-missing", level_words(&Json::from("depth")));
                }
                if one_of(step.get("mode"), &["full-retract", "universal"])
                    && !has(step.get("back"))
                {
                    self.refuse("value-missing", level_words(step.get("back")));
                }
                if is(step.get("mode"), "universal") && !values.contains_key("chip-breaks") {
                    self.refuse("value-missing", "the number of chip breaks");
                }
            } else if is(kind, "orient") && !self.words.contains_key("orient-angle") {
                self.refuse("value-missing", "the angle of the oriented stop");
            } else if is(kind, "spindle-restore") && self.spindle_code().is_none() {
                self.refuse("value-missing", "the spindle direction in force");
            }
        }
        // Fix batch 1 (NC-3): no rapid of the cycle ends below the surface.
        if let Some(surface) = values.get("surface") {
            for step in schema.get("steps").items() {
                let level = if is(step.get("step"), "rapid") {
                    step.get("to")
                } else if is(step.get("step"), "pecks") {
                    step.get("back")
                } else {
                    &Json::Null
                };
                if let Some(name) = level.as_str() {
                    if levels.get(name).is_some_and(|l| l < surface) {
                        self.refuse(
                            "value-missing",
                            format!("{} below the surface", level_words(level)),
                        );
                    }
                }
            }
        }
        let restores = schema
            .get("steps")
            .items()
            .iter()
            .any(|step| is(step.get("step"), "spindle-restore"));
        let direction = self.words.get("spindle-direction").cloned();
        let entry = self.entry.expect("an entry");
        let roles = self.roles(entry);
        let directed = roles.values_contains("spindle-direction");
        if restores && directed && direction.is_none() {
            // Fix batch 1 (NC-9): SINUMERIK CYCLE86 without SDIR alarms on the control.
            let address = roles
                .iter()
                .find(|(_, r)| **r == "spindle-direction")
                .map(|(a, _)| a.to_string())
                .unwrap_or_default();
            self.refuse(
                "value-missing",
                if address.is_empty() {
                    "the spindle direction".to_string()
                } else {
                    format!("the spindle direction {}", address)
                },
            );
        }
        if restores && !directed {
            // Fix batch 1 (Q2): a cycle that stops the spindle and starts it again without a
            // direction of its own is written out under the clockwise spindle code only. The
            // control starts it clockwise again, whatever way it turned before: Okuma OSP-P200M
            // MG33-018-R11, p. 143, Brother S500X1/S700X1 canned cycles, p. 17, and by the
            // standard setting Fanuc (parameter 5112 of B-63530EN, p. 354).
            let code = self.spindle_code();
            let digits = digits_of(code.as_deref());
            if let Some(code) = &code {
                let number = (!digits.is_empty()).then(|| digits_value(&digits));
                if number == Some(Decimal::from_int(4)) {
                    self.refuse(
                        "variant-unknown",
                        format!(
                            "{} starts the spindle clockwise again; the program runs it \
                             counter-clockwise with {}",
                            code_text(entry),
                            code
                        ),
                    );
                } else if number != Some(Decimal::from_int(3)) {
                    self.refuse("variant-unknown", format!("{} in force", code));
                }
            }
        }
        if let Some(direction) = direction {
            let code = self.spindle_code();
            let number = whole(decimal_of(&direction).as_ref());
            let digits = digits_of(code.as_deref());
            let differs = match (&code, &number) {
                (Some(_), Some(number)) => digits.is_empty() || digits_value(&digits) != *number,
                _ => true,
            };
            if differs {
                self.refuse("param-not-default", text_of(&direction));
            }
        }
    }

    fn spindle_code(&self) -> Option<String> {
        let interp = self.interp();
        let entry = interp.entry(interp.group_code("spindle")?)?;
        if is(interp.entries.of(entry).sets.get("spindle"), "on") {
            Some(code_text(entry))
        } else {
            None
        }
    }

    // -- where the holes are -------------------------------------------------------

    /// Where the tool stands on the tool axis when the block starts (block units).
    fn tool_level(&self) -> Option<Decimal> {
        if self.step.ways.level {
            return None;
        }
        let mut value = position(&self.step.before, TOOL_AXIS).cloned();
        if value.is_none() && self.step.levels.contains(TOOL_AXIS) {
            value = self.memory.z.clone();
        }
        self.col(value.as_ref())
    }

    /// `[(the hole's position, where the block's own move to it goes)]` and the tool-axis
    /// level the first hole starts from.
    fn positions(
        &mut self,
        form: &str,
        keep_block: bool,
        plane_words: &[usize],
        incremental: bool,
        values: &OrdMap<Decimal>,
        called_at: bool,
    ) -> (Vec<Target>, Option<Decimal>) {
        let step = self.step;
        let read_of = |axis: &str| step.reads.iter().rev().find(|r| r.axis == axis);
        let mut z = self.tool_level();
        if called_at {
            let mut point: OrdMap<Decimal> = OrdMap::new();
            let call_point: Vec<(String, usize)> = self
                .call_point
                .iter()
                .map(|(axis, at)| (axis.to_string(), *at))
                .collect();
            for (axis, at) in call_point {
                let token = self.token(at);
                let literal = match &token.value {
                    Some(literal) => literal,
                    None => {
                        self.refuse("expression", text_of(token));
                        continue;
                    }
                };
                let units = self.units.clone();
                match self.tracker.readings.get(literal, Some("length"), &units).0 {
                    Some(text) => {
                        point.insert(&axis, Decimal::parse(&text).expect("a reading is a number"))
                    }
                    None => self.refuse("machine-dependent", text_of(token)),
                }
            }
            if !self.found.is_empty() {
                return (Vec::new(), z);
            }
            let here = match &z {
                Some(here) => here.clone(),
                None => {
                    self.refuse("start-unknown", TOOL_AXIS);
                    return (Vec::new(), z);
                }
            };
            let surface = match values.get("surface") {
                Some(surface) => surface.clone(),
                None => {
                    self.refuse("call-form", "a cycle without a surface");
                    return (Vec::new(), z);
                }
            };
            let shift = point.get(TOOL_AXIS).cloned().expect("a tool-axis point");
            if !(here > surface && here > add(&surface, &shift)) {
                self.refuse(
                    "call-form",
                    "the tool stands below the surface; the control goes to a safe height first",
                );
                return (Vec::new(), z);
            }
            self.call_shift = Some(shift);
            let mut target = OrdMap::new();
            for axis in PLANE_AXES {
                target.insert(axis, point.get(axis).cloned().expect("a plane point"));
            }
            return (vec![(target.clone(), Some(target))], z);
        }
        if form == "word" {
            // The block's own position words: absolute targets, or increments from where the
            // tool stands (a repeat count repeats the increment).
            let mut count: i64 = 1;
            if self.words.contains_key("repeat") {
                count = values
                    .get("repeat")
                    .map_or(1, |v| v.to_i64().unwrap_or(i64::MAX));
            }
            if count == 0 && !plane_words.is_empty() {
                // Fix batch 1 (Q1): a repeat count of 0 with a position. Not guessed.
                let repeat = text_of(self.words.get("repeat").expect("a repeat word"));
                self.memory.nowhere = Some((repeat.clone(), step.line));
                self.refuse(
                    "call-form",
                    format!("{} with a position in the same block", repeat),
                );
                return (Vec::new(), z);
            }
            let mut first: OrdMap<Decimal> = OrdMap::new();
            let mut step_by: OrdMap<Decimal> = OrdMap::new();
            for axis in PLANE_AXES {
                let read = read_of(axis);
                let base = self.plane(self.before(axis, incremental), axis);
                match read {
                    Some(read) if plane_words.contains(&read.token) => {
                        let value = match &read.value {
                            Some(value) => value,
                            None => {
                                self.refuse(
                                    unknown_reason(read.unknown),
                                    text_of(self.token(read.token)),
                                );
                                continue;
                            }
                        };
                        let stepped = incremental || read.incremental == Some(true);
                        let target = if stepped {
                            self.plane(Some(value), axis)
                        } else {
                            self.col(Some(value))
                        }
                        .expect("a target");
                        first.insert(axis, target.clone());
                        if stepped {
                            match &base {
                                Some(base) => step_by.insert(axis, sub(&target, base)),
                                None => {
                                    self.refuse("start-unknown", self.nowhere(axis));
                                    continue;
                                }
                            }
                        }
                    }
                    _ => match base {
                        Some(base) => first.insert(axis, base),
                        None => self.refuse("start-unknown", self.nowhere(axis)),
                    },
                }
            }
            if z.is_none() {
                self.refuse("start-unknown", TOOL_AXIS);
            }
            if !self.found.is_empty() {
                return (Vec::new(), z);
            }
            let mut out = Vec::new();
            for i in 0..count.max(0) {
                let mut place = OrdMap::new();
                for axis in PLANE_AXES {
                    let by = step_by.get(axis).cloned().unwrap_or_else(zero);
                    let value = add(
                        first.get(axis).expect("a first position"),
                        &mul(&by, &Decimal::from_int(i)),
                    );
                    place.insert(axis, value);
                }
                out.push((place, None));
            }
            return (out, z);
        }
        // A positioning block that runs the cycle after its own move, or a call that runs it
        // where the tool stands.
        let mut place = OrdMap::new();
        for axis in PLANE_AXES {
            match self.plane(position(&step.after, axis), axis) {
                Some(value) => place.insert(axis, value),
                None => self.refuse("start-unknown", axis),
            }
        }
        if let (true, Some(read)) = (keep_block, read_of(TOOL_AXIS)) {
            match &read.value {
                Some(value) => z = self.col(Some(value)),
                None => self.refuse(
                    unknown_reason(read.unknown),
                    text_of(self.token(read.token)),
                ),
            }
        }
        if z.is_none() {
            self.refuse("start-unknown", TOOL_AXIS);
        }
        if !self.found.is_empty() {
            return (Vec::new(), z);
        }
        (vec![(place, None)], z)
    }
}

/// `_code_tokens`: the place of every code token of the step -> its database entry.
fn code_tokens<'a>(step: &Step<'a>, interp: &ModalInterpreter<'a>) -> HashMap<usize, &'a Json> {
    let mut out = HashMap::new();
    let tokens = &step.tokens;
    for (i, token) in tokens.iter().enumerate() {
        let mut entry: Option<&'a Json> = None;
        match token.kind {
            Kind::Word => {
                let address = upper_opt(token.address.as_deref());
                if address.is_empty() || modal::is_assignment(token) {
                    continue;
                }
                entry = interp.entry(&format!(
                    "{}{}",
                    address,
                    token.value_text.as_deref().unwrap_or("")
                ));
            }
            Kind::Call => {
                entry = interp.entry(token.address.as_deref().unwrap_or(""));
            }
            Kind::Keyword => {
                let name = match token.address.as_deref() {
                    Some(address) if !address.is_empty() => address,
                    _ => token.text.as_str(),
                };
                let mut number = token.value_text.clone();
                let mut taken: Option<usize> = None;
                if number.is_none() {
                    let next = (i + 1..tokens.len()).find(|j| tokens[*j].kind != Kind::Whitespace);
                    if let Some(j) = next {
                        let nxt = &tokens[j];
                        if nxt.kind == Kind::Word
                            && nxt.address.is_none()
                            && nxt.value_text.is_some()
                        {
                            number = nxt.value_text.clone();
                            taken = Some(j);
                        }
                    }
                }
                if let Some(number) = &number {
                    entry = interp.entry(&format!("{} {}", name, number));
                    if entry.is_none() {
                        if let Some((whole, _)) = number.split_once('.') {
                            if !whole.is_empty() && whole.chars().all(|c| c.is_ascii_digit()) {
                                entry = interp.entry(&format!("{} {}", name, whole));
                            }
                        }
                    }
                    if let (Some(found), Some(taken)) = (entry, taken) {
                        out.insert(taken, found);
                    }
                }
                if entry.is_none() {
                    entry = interp.entry(name);
                }
            }
            _ => {}
        }
        if let Some(entry) = entry {
            out.insert(i, entry);
        }
    }
    out
}

/// `_cycle_positions`: the axis-named positions of a call (`CYCL CALL POS X Y Z`).
fn cycle_positions(entry: &Json) -> Vec<String> {
    params_of(entry)
        .iter()
        .filter(|p| modal::position_of(p) == Some("other"))
        .map(|p| address_of(p).to_uppercase())
        .filter(|a| a == PLANE_AXES[0] || a == PLANE_AXES[1] || a == TOOL_AXIS)
        .collect()
}

/// `_positions_elsewhere`: the positions of a call that are not axis words.
fn positions_elsewhere(entry: &Json) -> Vec<String> {
    params_of(entry)
        .iter()
        .filter(|p| modal::position_of(p) == Some("other"))
        .map(|p| address_of(p).to_uppercase())
        .filter(|a| a != PLANE_AXES[0] && a != PLANE_AXES[1] && a != TOOL_AXIS)
        .collect()
}

/// `_unknown_reason`: the refusal of a position word the tracker could not read.
fn unknown_reason(kind: Option<&str>) -> &'static str {
    match kind {
        Some("expression") => "expression",
        Some("machine-dependent") | Some("diameter-unknown") => "machine-dependent",
        Some("distance-unknown") => "distance-assumed",
        Some("frame") => "frame",
        _ => "start-unknown",
    }
}

fn level_words(level: &Json) -> String {
    match level.as_str().unwrap_or("") {
        "r-plane" => "the R point",
        "clearance" => "the surface and the set-up clearance",
        "depth" => "the depth",
        "return" => "the return level",
        "start" => "the start level",
        _ => "a level of the cycle",
    }
    .to_string()
}

trait ValuesContain {
    fn values_contains(&self, role: &str) -> bool;
}

impl ValuesContain for OrdMap<&'static str> {
    fn values_contains(&self, role: &str) -> bool {
        self.iter().any(|(_, r)| *r == role)
    }
}

/// `_HoleBuilder`: the moves of one hole, from where the tool stands, step by step.
struct HoleBuilder<'b, 't, 'a> {
    block: &'b Block<'t, 'a>,
    line: i64,
    code: String,
    schema: &'b Json,
    levels: &'b OrdMap<Decimal>,
    values: &'b OrdMap<Decimal>,
    position: OrdMap<Decimal>,
    approach_to: Option<OrdMap<Decimal>>,
    approach: Option<String>,
    cur: OrdMap<Option<Decimal>>,
    moves: Vec<HoleMove>,
    from: Vec<Option<Decimal>>,
    lifted: Vec<OrdMap<Decimal>>,
}

impl<'b, 't, 'a> HoleBuilder<'b, 't, 'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        block: &'b Block<'t, 'a>,
        line: i64,
        code: &str,
        schema: &'b Json,
        levels: &'b OrdMap<Decimal>,
        values: &'b OrdMap<Decimal>,
        position: &OrdMap<Decimal>,
        approach_to: Option<&OrdMap<Decimal>>,
        approach: Option<&str>,
        here: &OrdMap<Option<Decimal>>,
        z: Option<Decimal>,
    ) -> HoleBuilder<'b, 't, 'a> {
        let mut cur = here.clone();
        cur.insert(TOOL_AXIS, z);
        HoleBuilder {
            block,
            line,
            code: code.to_string(),
            schema,
            levels,
            values,
            position: position.clone(),
            approach_to: approach_to.cloned(),
            approach: approach.map(str::to_string),
            cur,
            moves: Vec::new(),
            from: Vec::new(),
            lifted: Vec::new(),
        }
    }

    fn z(&self) -> Option<Decimal> {
        self.cur.get(TOOL_AXIS).cloned().flatten()
    }

    fn level(&self, name: &Json) -> Decimal {
        self.levels
            .get(&modal::py_str(name))
            .cloned()
            .expect("a level the schema needs")
    }

    fn build(&mut self) -> Result<Hole, CycleError> {
        let start = self.z();
        if let Some(to) = self.approach_to.clone() {
            if self.approach.as_deref() == Some("rapid") {
                self.add(HoleMove::new("rapid", to), true);
            } else {
                let mut moved = HoleMove::new("feed", to);
                moved.feed = self.approach.clone().filter(|a| !a.is_empty());
                self.add(moved, true);
            }
        } else {
            let mut changed = OrdMap::new();
            for (axis, value) in self.position.iter() {
                if self.cur.get(axis).cloned().flatten().as_ref() != Some(value) {
                    changed.insert(axis, value.clone());
                }
            }
            if !changed.is_empty() {
                self.add(HoleMove::new("rapid", changed), true);
            }
        }
        for (index, item) in self.schema.get("steps").items().iter().enumerate() {
            self.step(index, item)?;
        }
        let mut end = OrdMap::new();
        for (axis, value) in self.cur.iter() {
            if let Some(value) = value {
                end.insert(axis, value.clone());
            }
        }
        Ok(Hole {
            line: self.line,
            code: self.code.clone(),
            kind: modal::py_str(self.schema.get("kind")),
            position: self.position.clone(),
            start: start.expect("a start level"),
            levels: self.levels.clone(),
            moves: self.moves.clone(),
            end,
        })
    }

    fn only_tool_axis(to: &OrdMap<Decimal>) -> bool {
        to.len() == 1 && to.contains_key(TOOL_AXIS)
    }

    fn add(&mut self, moved: HoleMove, plane: bool) {
        if plane {
            for (axis, value) in moved.to.iter() {
                self.cur.insert(axis, Some(value.clone()));
            }
            self.moves.push(moved);
            self.from.push(None);
            return;
        }
        if (moved.kind == "rapid" || moved.kind == "feed") && Self::only_tool_axis(&moved.to) {
            let here = self.z();
            let there = moved.to.get(TOOL_AXIS).cloned().expect("a tool-axis level");
            if here.as_ref() == Some(&there) {
                return;
            }
            let origin = self.from.last().cloned().flatten();
            if let (Some(last), Some(origin), Some(here)) = (self.moves.last(), &origin, &here) {
                if moved.kind == "rapid"
                    && last.kind == "rapid"
                    && Self::only_tool_axis(&last.to)
                    && mul(&sub(here, origin), &sub(&there, here)) > zero()
                {
                    // Two rapids along the tool axis the same way are one move.
                    let mut to = OrdMap::new();
                    to.insert(TOOL_AXIS, there.clone());
                    let at = self.moves.len() - 1;
                    self.moves[at].to = to;
                    self.cur.insert(TOOL_AXIS, Some(there));
                    return;
                }
            }
            self.moves.push(moved);
            self.from.push(here);
            self.cur.insert(TOOL_AXIS, Some(there));
            return;
        }
        for (axis, value) in moved.to.iter() {
            self.cur.insert(axis, Some(value.clone()));
        }
        self.moves.push(moved);
        self.from.push(None);
    }

    fn tool_move(kind: &'static str, level: Decimal) -> HoleMove {
        let mut to = OrdMap::new();
        to.insert(TOOL_AXIS, level);
        HoleMove::new(kind, to)
    }

    fn feed_text(&self, role: &str) -> Option<String> {
        let token = self.block.words.get(role)?;
        let address = upper_json(self.block.profile().get("addresses").get("feed"));
        let address = if address.is_empty() {
            "F".to_string()
        } else {
            address
        };
        if upper_opt(token.address.as_deref()) == address {
            return Some(text_of(token));
        }
        Some(format!(
            "{}{}",
            address,
            lex::py_strip(token.value_text.as_deref().unwrap_or(""))
        ))
    }

    /// A step value: a role's value or one of the form's peck values (Q4-9).
    fn value_of(&self, item: &Json, what: &str) -> Result<Decimal, CycleError> {
        if item.as_obj().is_some_and(|obj| obj.contains_key("form")) {
            if self.block.writes_peck_value() {
                if let Some(written) = self.values.get("advance") {
                    return Ok(written.clone());
                }
            }
            let retract = is(item.get("form"), "peckRetract");
            let found = if retract {
                &self.block.pecks.retract
            } else {
                &self.block.pecks.clearance
            };
            return match found {
                Some(found) => Ok(found.clone()),
                None => Err(CycleError::new(
                    if retract {
                        "peck-retract-missing"
                    } else {
                        "peck-clearance-missing"
                    },
                    "",
                )),
            };
        }
        if let Some(role) = item.get("role").as_str() {
            if let Some(value) = self.values.get(role) {
                return Ok(value.clone());
            }
        }
        Err(CycleError::new("value-missing", what))
    }

    fn step(&mut self, index: usize, item: &Json) -> Result<(), CycleError> {
        let kind = item.get("step").as_str().unwrap_or("");
        let z = self.z();
        match kind {
            "rapid" => {
                let level = self.level(item.get("to"));
                if is(item.get("to"), "return") && z.as_ref().is_some_and(|z| level <= *z) {
                    let by_code = is(self.schema.get("returnBy"), "code");
                    let above_hole = self.levels.get("depth").is_some_and(|depth| level > *depth);
                    if by_code && above_hole && z.as_ref() != Some(&level) {
                        // `G85` feeds out to the R point and then returns to the initial level,
                        // which lies below it. No page shows that way: Fanuc 0i-F Plus
                        // B-64694EN-2, p. 40 and 59, has the initial level above.
                        return Err(CycleError::new(
                            "variant-unknown",
                            "the R point is above the initial level the cycle returns to",
                        ));
                    }
                    if self.values.get("return").is_some() && z.as_ref() != Some(&level) {
                        // `CYCLE85`, `CYCLE86` and `CYCLE89` with a retraction plane RTP between
                        // the reference plane and the safety distance above it. The pages name
                        // the way out to the safety distance, then the retraction plane; they
                        // take RTP to lie above, and say nothing of one below (Index, Zyklen
                        // Sinumerik 840D LY4401, DE 2004, p. 52 f., 78 f., 82, 89; Bedienhandbuch
                        // Fräsen 840D sl/828D, DE 2013, p. 303, 308).
                        return Err(CycleError::new(
                            "variant-unknown",
                            "the retraction plane is below the safety distance the cycle comes out to",
                        ));
                    }
                    return Ok(());
                }
                self.add(Self::tool_move("rapid", level).at(index), false);
            }
            "feed" => {
                let level = self.level(item.get("to"));
                if is(item.get("to"), "depth") {
                    self.check_direction()?;
                }
                let role = if is(item.get("feed"), "feed-out") {
                    "feed-out"
                } else {
                    "feed"
                };
                let mut moved = Self::tool_move("feed", level).at(index);
                moved.feed = self.feed_text(role);
                moved.feed_role = Some(role);
                self.add(moved, false);
            }
            "pecks" => self.pecks(index, item)?,
            "dwell" => {
                let role = if is(item.get("at"), "top") {
                    "dwell-top"
                } else {
                    "dwell"
                };
                self.dwell(index, role);
            }
            "spindle-stop" | "spindle-restore" | "orient" => {
                let kind = match kind {
                    "spindle-stop" => "spindle-stop",
                    "spindle-restore" => "spindle-restore",
                    _ => "orient",
                };
                self.add(HoleMove::new(kind, OrdMap::new()).at(index), false);
            }
            "lift-off" => self.lift_off(index, item.get("back").truthy()),
            _ => return Err(CycleError::new("no-schema", "a step gEdit does not know")),
        }
        Ok(())
    }

    fn check_direction(&self) -> Result<(), CycleError> {
        match (self.z(), self.levels.get("depth")) {
            (Some(z), Some(depth)) if *depth < z => Ok(()),
            _ => Err(CycleError::new("depth-direction", "")),
        }
    }

    fn dwell(&mut self, index: usize, role: &str) {
        let token = match self.block.words.get(role) {
            Some(token) => token,
            None => return,
        };
        let number = match decimal_of(token) {
            Some(number) if !number.is_zero() => number,
            _ => return,
        };
        let mut unit: &Json = &Json::Null;
        let address = upper_opt(token.address.as_deref());
        for param in params_of(self.block.entry.expect("an entry")) {
            if address_of(param).to_uppercase() == address {
                unit = param.get("unit");
            }
        }
        let seconds = if !is(unit, "count") && number > zero() {
            Some(number)
        } else {
            None
        };
        let mut moved = HoleMove::new("dwell", OrdMap::new()).at(index);
        moved.seconds = seconds;
        moved.dwell = Some(text_of(token));
        self.add(moved, false);
    }

    fn pecks(&mut self, index: usize, item: &Json) -> Result<(), CycleError> {
        self.check_direction()?;
        let start = self.z().expect("a level");
        let depth = self.levels.get("depth").cloned().expect("a depth");
        let bottoms = peck_bottoms(&start, &depth, self.values, item)?;
        let mode = item.get("mode");
        let breaks = self
            .values
            .get("chip-breaks")
            .map_or(0, |v| v.to_i64().unwrap_or(i64::MAX));
        let mut count: i64 = 0;
        let retract_at = item.get("retractAt");
        for (k, bottom) in bottoms.iter().enumerate() {
            if k > 0 {
                let previous = &bottoms[k - 1];
                let mut chip_break = is(mode, "chip-break");
                if is(mode, "universal") {
                    if count < breaks {
                        chip_break = true;
                        count += 1;
                    } else {
                        chip_break = false;
                        count = 0;
                    }
                }
                if chip_break {
                    let retract =
                        self.value_of(item.get("retract"), "the retract of a chip break")?;
                    if retract < zero() {
                        return Err(CycleError::new(
                            "value-missing",
                            "a chip-break retract below 0",
                        ));
                    }
                    if retract > zero() {
                        let level = add(previous, &retract);
                        if self.block.writes_peck_value() && level > start {
                            return Err(CycleError::new(
                                "value-missing",
                                "a chip-break retract that reaches above the R point",
                            ));
                        }
                        if is(retract_at, "feed-out") {
                            let mut moved = Self::tool_move("feed", level).at(index);
                            moved.feed = self.feed_text("feed-out");
                            moved.feed_role = Some("feed-out");
                            self.add(moved, false);
                        } else {
                            self.add(Self::tool_move("rapid", level).at(index), false);
                        }
                    }
                } else {
                    let back = self.level(item.get("back"));
                    self.add(Self::tool_move("rapid", back.clone()).at(index), false);
                    self.dwell(index, "dwell-top");
                    let reentry = self.value_of(
                        item.get("reentry"),
                        "the distance above the last bottom the tool comes back down to",
                    )?;
                    if reentry <= zero() {
                        return Err(CycleError::new(
                            "value-missing",
                            self.block.advance_unknown.clone().unwrap_or_else(|| {
                                "a re-entry distance that is not above the last bottom".to_string()
                            }),
                        ));
                    }
                    let level = add(previous, &reentry);
                    if level >= back {
                        return Err(CycleError::new(
                            "value-missing",
                            "a re-entry distance that reaches the retract level",
                        ));
                    }
                    self.add(Self::tool_move("rapid", level).at(index), false);
                }
            }
            let mut moved = Self::tool_move("feed", bottom.clone()).at(index);
            moved.feed = self.feed_text("feed");
            moved.feed_role = Some("feed");
            self.add(moved, false);
        }
        Ok(())
    }

    fn lift_off(&mut self, index: usize, back: bool) {
        let mut target = OrdMap::new();
        if back {
            let moved = match self.lifted.pop() {
                Some(moved) => moved,
                None => return,
            };
            // Back in the plane only (fix batch 1, NC-5).
            for (axis, value) in moved.iter() {
                if !PLANE_AXES.contains(&axis) || value.is_zero() {
                    continue;
                }
                if let Some(here) = self.cur.get(axis).cloned().flatten() {
                    target.insert(axis, sub(&here, value));
                }
            }
        } else {
            let mut moved = OrdMap::new();
            for (role, axis) in [
                ("lift-off-first", PLANE_AXES[0]),
                ("lift-off-second", PLANE_AXES[1]),
                ("lift-off-axis", TOOL_AXIS),
            ] {
                if self.block.words.contains_key(role) {
                    moved.insert(axis, self.values.get(role).cloned().unwrap_or_else(zero));
                }
            }
            for (axis, value) in moved.iter() {
                if value.is_zero() {
                    continue;
                }
                if let Some(here) = self.cur.get(axis).cloned().flatten() {
                    target.insert(axis, add(&here, value));
                }
            }
            self.lifted.push(moved);
        }
        if !target.is_empty() {
            self.add(HoleMove::new("rapid", target).at(index), false);
        }
    }
}

// ---------------------------------------------------------------------------
// For the dump commands (`cycles-dump` in `main.rs`, read by `tests/recorded_inner.rs`)
// ---------------------------------------------------------------------------

fn token_view(token: &Token) -> Json {
    Json::Arr(vec![
        Json::from(token.kind.as_str()),
        Json::from(token.text.as_str()),
        token.address.as_deref().map_or(Json::Null, Json::from),
        token.value_text.as_deref().map_or(Json::Null, Json::from),
        token
            .value
            .as_ref()
            .map_or(Json::Null, |v| Json::from(v.raw.as_str())),
        Json::Bool(token.incremental),
    ])
}

fn opt_token_view(token: Option<&Token>) -> Json {
    token.map_or(Json::Null, token_view)
}

fn opt_dec_view(value: Option<&Decimal>) -> Json {
    value.map_or(Json::Null, |v| Json::from(v.to_python_string()))
}

fn data_view(data: Option<&Data>) -> Json {
    match data {
        Some((code, line, words)) => Json::Arr(vec![
            Json::from(code.as_str()),
            Json::Int(*line),
            Json::Arr(
                words
                    .iter()
                    .map(|(a, t)| Json::Arr(vec![Json::from(a), token_view(t)]))
                    .collect(),
            ),
        ]),
        None => Json::Null,
    }
}

/// The memory a walk keeps, for the line-by-line comparison with Python (not an API).
#[doc(hidden)]
pub fn memory_view(tracker: &PathTracker) -> Json {
    let memory = match memory_of(tracker) {
        Some(memory) => memory,
        None => return Json::Null,
    };
    let mut obj = crate::json::Obj::new();
    obj.insert("z", opt_dec_view(memory.z.as_ref()));
    obj.insert("zToken", opt_token_view(memory.z_token.as_ref()));
    obj.insert(
        "shift",
        Json::Arr(
            memory
                .shift
                .iter()
                .map(|(a, v)| Json::Arr(vec![Json::from(a), Json::from(v.to_python_string())]))
                .collect(),
        ),
    );
    obj.insert("initial", opt_dec_view(memory.initial.as_ref()));
    obj.insert(
        "initialToken",
        opt_token_view(memory.initial_token.as_ref()),
    );
    obj.insert("comp", memory.comp_on.map_or(Json::Null, Json::Bool));
    obj.insert(
        "straight",
        Json::Arr(
            memory
                .straight
                .iter()
                .map(|s| Json::from(s.as_str()))
                .collect(),
        ),
    );
    obj.insert(
        "words",
        Json::Arr(
            memory
                .words
                .iter()
                .map(|(a, (t, line, _))| {
                    Json::Arr(vec![Json::from(a), token_view(t), Json::Int(*line)])
                })
                .collect(),
        ),
    );
    obj.insert(
        "mcall",
        match &memory.mcall {
            Some((data, written)) => Json::Arr(vec![
                data_view(Some(data)),
                Json::Arr(written.iter().map(|w| Json::from(w.as_str())).collect()),
            ]),
            None => Json::Null,
        },
    );
    obj.insert("defined", data_view(memory.defined.as_ref()));
    obj.insert("defining", data_view(memory.defining.as_ref()));
    Json::Obj(obj)
}

/// A token as the comparison writes it (not an API).
#[doc(hidden)]
pub fn token_json(token: &Token) -> Json {
    token_view(token)
}
