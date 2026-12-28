//! Translate: moves the path by a shift in X, Y and Z (`translate.py`).
//!
//! The rules of what moves are [`crate::geom`] (the roles, the arithmetic, the write-back, the
//! refusal reasons); the positions are [`crate::path`] (the tracker). The run walks the
//! program, asks both about every block, and writes only when nothing refused (Q4-1): a run
//! that meets one refused block hands the input back and lists every refused block.
//!
//! The settled defaults, the selection rules (NCR-3, D4, FZ-5, T019, T021, WY-NC-4) and the
//! reasons behind each check are stated in `translate.py`; this file follows it function by
//! function and names the Python function where the two could drift.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::code_entry::{self, CallReading, CallSigns, CodeEntries};
use crate::data_entry::DataEntry;
use crate::decimal::{Context, Decimal};
use crate::geom::{self, Op, Refusal, WordRole, Written, Wrote};
use crate::in_force::InForce;
use crate::json::{py_repr, Json, Obj};
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::machine;
use crate::modal::{self, RotaryState};
use crate::path::{self, OrdMap, PathTracker, Positions, Step};
use crate::run::{self, as_dict, count_text, decimal_value, entry_params, quote, thousands, trim};
use crate::script::{self, Outcome};

const D28: Context = Context::DEFAULT;

/// The axes of the form, in its order.
pub const AXES: [&str; 3] = ["X", "Y", "Z"];
/// The form ids of the axes.
pub const PARAM_IDS: [&str; 3] = ["dx", "dy", "dz"];
/// The labels of the form, for its errors.
pub const PARAM_LABELS: [&str; 3] = ["X shift", "Y shift", "Z shift"];

/// At most this many findings; the rest are counted in the message.
pub const MAX_FINDINGS: usize = 500;

/// v1.2.0 (D4): the code groups that change where the program's coordinates put the tool
/// without a move of their own (a work offset, a tool length compensation).
pub const OFFSET_GROUPS: [&str; 2] = ["offset", "lengthComp"];
/// The words that pick a tool's offsets when no code of the block takes them.
pub const OFFSET_WORDS: [&str; 2] = ["D", "H"];
/// The words that change the tool.
pub const TOOL_WORDS: [&str; 1] = ["T"];

/// What the message calls a count of refused blocks by their first reason (`REASON_TEXT`).
pub const REASON_TEXT: &[(&str, &str, &str)] = &[
    (
        "frame",
        "block in or opening a frame",
        "blocks in or opening a frame",
    ),
    (
        "coordinate-shift",
        "coordinate shift or setting",
        "coordinate shifts or settings",
    ),
    (
        "intermediate-point",
        "absolute intermediate point of a return",
        "absolute intermediate points of a return",
    ),
    (
        "measured-point",
        "move to a point counted from a measured position",
        "moves to a point counted from a measured position",
    ),
    (
        "call",
        "subprogram or macro call",
        "subprogram or macro calls",
    ),
    (
        "jump",
        "block a jump or a loop may reach with other settings",
        "blocks a jump or a loop may reach with other settings",
    ),
    (
        "expression",
        "block with a variable or calculation in a moved word",
        "blocks with a variable or calculation in a moved word",
    ),
    (
        "machine-dependent",
        "block with a word whose reading depends on the machine",
        "blocks with a word whose reading depends on the machine",
    ),
    (
        "distance-assumed",
        "block whose distance mode is not stated",
        "blocks whose distance mode is not stated",
    ),
    (
        "axis-unwritten",
        "move from a start the program has not written",
        "moves from a start the program has not written",
    ),
    (
        "unknown-code",
        "block with a code the database does not know",
        "blocks with a code the database does not know",
    ),
    (
        "word-unknown",
        "block with a word gEdit cannot place",
        "blocks with a word gEdit cannot place",
    ),
    (
        "rotary-turned",
        "move while a rotary axis stands turned",
        "moves while a rotary axis stands turned",
    ),
    (
        "selection-inside",
        "block at a selection edge inside a cycle or a block",
        "blocks at a selection edge inside a cycle or a block",
    ),
    (
        "cycle-not-reviewed",
        "cycle not reviewed",
        "cycles not reviewed",
    ),
    (
        "cycle-probe",
        "probe move while a drilling cycle is in force",
        "probe moves while a drilling cycle is in force",
    ),
    (
        "cycle-position",
        "cycle with positions of its own",
        "cycles with positions of their own",
    ),
    (
        "cycle-level-empty",
        "cycle with an empty level on the tool axis",
        "cycles with an empty level on the tool axis",
    ),
    (
        "cycle-plane",
        "cycle outside the XY plane",
        "cycles outside the XY plane",
    ),
    ("fk-contour", "free contour (FK)", "free contours (FK)"),
    (
        "arc-unsupported",
        "arc gEdit cannot compute",
        "arcs gEdit cannot compute",
    ),
    (
        "pole-unknown",
        "move around a pole that is not known",
        "moves around a pole that is not known",
    ),
    (
        "resolution",
        "block with a word that cannot hold the shift",
        "blocks with a word that cannot hold the shift",
    ),
    (
        "selection-start",
        "first move of the selection that would miss the moved path",
        "first moves of the selection that would miss the moved path",
    ),
    (
        "selection-below",
        "move that waits on a rotary axis the lines below may turn",
        "moves that wait on a rotary axis the lines below may turn",
    ),
    (
        "contour-split",
        "roughing or finishing cycle split from its contour",
        "roughing or finishing cycles split from their contour",
    ),
    (
        "return-level",
        "drilling cycle split from its return level",
        "drilling cycles split from their return level",
    ),
];

/// The refusals of the run itself, beside [`geom::REASONS`], in their order (`RUN_REASONS`).
pub const RUN_REASONS: [(&str, &str); 4] = [
    (
        "selection-below",
        "this move waits on a rotary axis the program has not written above it, and the lines below the selection were not available, so whether the program turns that axis later (which would make this move unsafe to shift) is not known. Run Translate on the whole program",
    ),
    (
        "selection-start",
        "the selection starts where the lines above it leave the tool, and that point is not moved with the selection. An arc, an incremental move, a turning or facing pass (which goes back to that point), a drilling cycle (which moves to its hole at that level and, with G98, returns to it), or a move without a shifted axis whose position above is not known, would miss the moved path, and so would a pass that takes its end point from a block above the selection. Start the selection at a block that moves to a position on every shifted axis, and give its first pass every value",
    ),
    (
        "contour-split",
        "a roughing or finishing cycle and the contour it names (G70 to G73 with P and Q, an Okuma LAP shape) only move together, and this selection holds the cycle without the whole contour, or part of the contour without every cycle that names it. Select the cycles and the whole contour together, or run Translate on the whole program",
    ),
    (
        "return-level",
        "a drilling cycle returns to the level that another block sets for it (Okuma M53 and G71), and here only one of the two would be moved: the block with the level and the cycles that use it have to lie in the selection together, with the level first. Select both, or run Translate on the whole program. In a whole program, write the level before the cycle",
    ),
];

/// The detail of a `contour-split` refusal whose selection did not get the lines below it.
pub const CONTOUR_BELOW: &str = "below";
pub const CONTOUR_BELOW_TEXT: &str = "a roughing or finishing cycle and the contour it names (G70 to G73 with P and Q, an Okuma LAP shape) only move together, and the lines below the selection were not available, so whether another cycle or the rest of the contour stands there is not known. Run Translate on the whole program";
/// The detail of a `selection-start` refusal of a roughing or finishing cycle.
pub const CONTOUR_START: &str =
    "a roughing or finishing cycle that starts where the lines above left the tool";
pub const CONTOUR_START_TEXT: &str = "the selection starts where the lines above it leave the tool, and that point is not moved with the selection. A roughing or finishing cycle starts from that point and goes back to it, so it would cut the moved contour from the unmoved point. Start the selection at the block that moves the tool to the start point of the cycle";
/// In front of the block that has taken Z away, in the detail of a `selection-start`.
const RETRACT: &str = "retract: ";

/// `OWN_INFO["word-added"]`: the count's words and the row's text.
pub const WORD_ADDED: (&str, &str) = (
    "word added to the first move of the selection",
    "words added to the first move of the selection",
);
pub const WORD_ADDED_TEXT: &str = "the move started at the unmoved {} of the lines above";

/// The information rows by the words their count uses (`INFO_TEXT`).
pub const INFO_TEXT: &[(&str, &str, &str)] = &[
    (
        "return",
        "return to the reference point",
        "returns to the reference point",
    ),
    (
        "machine-position",
        "position in machine coordinates",
        "positions in machine coordinates",
    ),
    (
        "measured-position",
        "point counted from a measured position",
        "points counted from a measured position",
    ),
    (
        "word-left",
        "word gEdit cannot place",
        "words gEdit cannot place",
    ),
    (
        "cycle-r-left",
        "drilling R point (Series 15 format)",
        "drilling R points (Series 15 format)",
    ),
    (
        "tcp-table",
        "block under tool centre point control",
        "blocks under tool centre point control",
    ),
    (
        "extra-axis",
        "word of an extra axis of the machine",
        "words of an extra axis of the machine",
    ),
];

/// At most this many words of one extra axis are named in its row; the rest are counted.
pub const EXTRA_AXIS_NAMED: usize = 5;
/// The run's sentence when a block it moved stands under tool centre point control.
fn tcp_sentence(profile: &Json) -> String {
    format!(
        "Tool centre point control: the shift assumes {}. Check your machine.",
        geom::tcp_table_system(geom::tcp_setting(profile))
    )
}

/// NC-3: the details of the refusals of a cycle called at a position.
pub const CALL_POSITION: &str = "call-position";
pub const CALLED_AT_POSITION: &str = "called-at-position";

fn extra_axis_text(name: &str, left: &str, pronoun: &str) -> String {
    format!(
        "{} is an extra axis of the machine, and Translate moves only X, Y and Z, so it left {} as written. If {} moves along X, Y or Z on this machine, change {} by hand",
        name, left, name, pronoun
    )
}

fn call_position_text(axis: &str, others: &str) -> String {
    format!(
        "the {} of a cycle call at a position adds to the surface coordinate of the cycle, so a {} shift would move the cycle twice; a shift in {} alone can be made",
        axis, axis, others
    )
}

fn called_at_position_text(code: &str, line: i64, axis: &str, others: &str) -> String {
    format!(
        "this cycle is called at a position ({}, line {}), whose {} adds to the surface coordinate of the cycle, so a {} shift would move the cycle twice; a shift in {} alone can be made",
        code, line, axis, axis, others
    )
}

/// The order of the findings of one line.
fn severity_order(severity: &str) -> u8 {
    match severity {
        "error" => 0,
        "warning" => 1,
        _ => 2,
    }
}

/// The place of each reason of [`geom::REASONS`] in its order, then the run's own
/// (`REASON_PLACE`).
fn reason_place(reason: &str) -> Option<usize> {
    if let Some(place) = geom::reason_order(reason) {
        return Some(place);
    }
    RUN_REASONS
        .iter()
        .position(|(known, _)| *known == reason)
        .map(|place| geom::REASONS.len() + place)
}

fn place_of(reason: &str) -> Result<usize, String> {
    reason_place(reason).ok_or_else(|| format!("KeyError: '{}'", reason))
}

/// The first place of the reasons `Run::moved` can add to a block (`MOVED_FROM`).
fn moved_from() -> usize {
    [
        "expression",
        "machine-dependent",
        "distance-assumed",
        "resolution",
    ]
    .iter()
    .filter_map(|reason| reason_place(reason))
    .min()
    .unwrap_or(0)
}

fn axis_index(axis: &str) -> usize {
    AXES.iter().position(|a| *a == axis).unwrap_or(AXES.len())
}

fn is_axis(axis: Option<&str>) -> bool {
    axis.is_some_and(|axis| AXES.contains(&axis))
}

/// `str(value or "")`.
fn text_or_empty(value: &Json) -> String {
    if value.truthy() {
        modal::py_str(value)
    } else {
        String::new()
    }
}

/// Python's `str.isspace` of the text from `at` of one character, `false` past the end.
fn space_at(chars: &[char], at: usize) -> bool {
    chars
        .get(at)
        .is_some_and(|c| lex::py_strip(&c.to_string()).is_empty())
}

// ---------------------------------------------------------------------------
// The form
// ---------------------------------------------------------------------------

/// The run's parameters, checked. A value that cannot be used is an error, not a guess.
pub struct Params {
    /// Axis -> shift, in the order X, Y, Z.
    pub shift: OrdMap<Decimal>,
}

impl Params {
    pub fn new(values: &Json, profile: &Json) -> Result<Params, String> {
        let addresses = as_dict(profile.get("addresses"));
        let listed = addresses.get("axes");
        let axes: BTreeSet<String> = match listed {
            Json::Arr(items) => items
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_uppercase)
                .collect(),
            Json::Str(text) => text.chars().map(|c| c.to_uppercase().collect()).collect(),
            Json::Obj(obj) => obj.iter().map(|(key, _)| key.to_uppercase()).collect(),
            _ => BTreeSet::new(),
        };
        let mut shift = OrdMap::new();
        for (i, axis) in AXES.iter().enumerate() {
            let raw = values.get(PARAM_IDS[i]);
            let number = if raw.is_null() || raw.as_str() == Some("") {
                Decimal::zero()
            } else {
                let found = decimal_value(raw).ok_or_else(|| {
                    format!("{}: {} is not a number.", PARAM_LABELS[i], py_repr(raw))
                })?;
                Decimal::parse(&trim(&found)).ok_or_else(|| {
                    format!("{}: {} is not a number.", PARAM_LABELS[i], py_repr(raw))
                })?
            };
            if !number.is_zero() && !axes.contains(*axis) {
                return Err(format!(
                    "{}: this control has no {} axis.",
                    PARAM_LABELS[i], axis
                ));
            }
            shift.insert(axis, number);
        }
        let decimals = values.get("decimals");
        let fine = decimals.is_null() || matches!(decimals.as_str(), Some("") | Some("keep"));
        if !fine {
            return Err(format!(
                "Decimal places: {} is not a choice of this form (As written).",
                py_repr(decimals)
            ));
        }
        Ok(Params { shift })
    }
}

// ---------------------------------------------------------------------------
// One run
// ---------------------------------------------------------------------------

type Edit = (usize, usize, String);

/// One line of the selection or the document, and what the run makes of it.
#[derive(Clone, Debug)]
struct Line {
    index: usize,
    number: i64,
    text: String,
    block: i64,
    /// (start, end, text) of every word that moves.
    edits: Vec<Edit>,
    /// The axes those words move.
    axes: BTreeSet<String>,
    refusals: Vec<Refusal>,
    notes: Vec<Refusal>,
    /// The words added to the selection's first move: (axis, the word as written).
    added: Vec<(String, String)>,
    /// The block wrote only Z, and with an added X or Y it goes sideways too.
    sideways: bool,
    /// The edits of the words of a cycle definition on the tool axis (T021).
    tool_edits: Vec<Edit>,
    /// The words of a linear extra axis: (the axis name as listed, the word as written).
    extra: Vec<(String, String)>,
}

impl Line {
    fn new(index: usize, number: i64, text: &str, block: i64) -> Line {
        Line {
            index,
            number,
            text: text.to_string(),
            block,
            edits: Vec::new(),
            axes: BTreeSet::new(),
            refusals: Vec::new(),
            notes: Vec::new(),
            added: Vec::new(),
            sideways: false,
            tool_edits: Vec::new(),
            extra: Vec::new(),
        }
    }
}

/// The linear extra axes of the machine: upper-case spelling -> the name as listed.
fn linear_extra_axes(profile: &Json) -> OrdMap<String> {
    let syntax = as_dict(profile.get("syntax"));
    let angular: BTreeSet<String> = as_dict(profile.get("addresses"))
        .get("angular")
        .items()
        .iter()
        .filter_map(Json::as_str)
        .map(str::to_uppercase)
        .collect();
    let mut out = OrdMap::new();
    if let Json::Arr(names) = syntax.get("extraAxisNames") {
        for name in names {
            if let Some(name) = name.as_str() {
                let upper = name.to_uppercase();
                if !name.is_empty() && !angular.contains(&upper) && !out.contains_key(&upper) {
                    out.insert(&upper, name.to_string());
                }
            }
        }
    }
    out
}

/// The texts of `"[^"]*"` in `text`, in order (`_STRING.finditer`).
fn strings_of(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '"' {
            match chars[i + 1..].iter().position(|c| *c == '"') {
                Some(offset) => {
                    let end = i + 1 + offset;
                    out.push(chars[i..=end].iter().collect());
                    i = end + 1;
                    continue;
                }
                None => break,
            }
        }
        i += 1;
    }
    out
}

/// Wave Y skeptic D3: whether a line names the contour between the labels `first` and `last`
/// in a string, as the pair or as either label alone (`names_labels`).
fn names_labels(text: &str, first: &str, last: &str) -> bool {
    for written in strings_of(text) {
        if geom::contour_labels(&written) == Some((first.to_string(), last.to_string())) {
            return true;
        }
        let chars: Vec<char> = written.chars().collect();
        let inner: String = chars[1..chars.len() - 1].iter().collect();
        let inner = lex::py_strip(&inner).to_uppercase();
        if inner == first || inner == last {
            return true;
        }
    }
    false
}

/// A key of [`ContourPairs`]: `["blocks", P, Q]` or `["label", NAME]`.
type PairKey = Vec<String>;
/// The lines a contour may stand on: (first line, last line, `None` when no line read ends it).
type Span = (i64, Option<i64>);

/// Round Y review (WY-NC-4): the roughing and finishing cycles of the lines read and the
/// contours they name (`ContourPairs`).
#[derive(Default)]
struct ContourPairs {
    /// key -> the lines of the cycles that name it.
    calls: Vec<(PairKey, Vec<i64>)>,
    /// key -> each (first line, last line) the contour may stand on.
    contours: Vec<(PairKey, Vec<Span>)>,
}

fn entry_of<'m, V: Default>(map: &'m mut Vec<(PairKey, V)>, key: &PairKey) -> &'m mut V {
    let at = match map.iter().position(|(known, _)| known == key) {
        Some(at) => at,
        None => {
            map.push((key.clone(), V::default()));
            map.len() - 1
        }
    };
    &mut map[at].1
}

fn lookup<'m, V>(map: &'m [(PairKey, V)], key: &PairKey) -> Option<&'m V> {
    map.iter().find(|(known, _)| known == key).map(|(_, v)| v)
}

/// The cycles and contours of `numbered` ((line, text) in line order) (`contour_pairs`).
fn contour_pairs(
    cp: &CompiledProfile,
    tracker: &PathTracker,
    numbered: &[(i64, &String)],
) -> ContourPairs {
    let data = geom::data_of(tracker);
    let ranges = &data.ranges;
    let groups = &data.contour_groups;
    let interp = &tracker.interp;
    let mut pairs = ContourPairs::default();
    let mut carried: Vec<(i64, String)> = Vec::new();
    let mut shapes: Vec<(String, Vec<i64>)> = Vec::new();
    let mut closes: Vec<i64> = Vec::new();
    let mut state: Option<LineState> = None;
    let mut entry = DataEntry::of(cp);
    for (line, text) in numbered {
        let (tokens, next) = lex::tokenize_line(text, cp, state);
        state = Some(next);
        // The `N` of a data entry (Fanuc `G10 L52` … `G11`) is a parameter number, no block a cycle
        // names.
        if entry
            .as_mut()
            .is_some_and(|entry| entry.step(&tokens).inside())
        {
            continue;
        }
        let mut kinds: BTreeSet<&str> = BTreeSet::new();
        for token in &tokens {
            if token.kind == Kind::BlockNumber {
                let written = token.value_text.as_deref().unwrap_or(&token.text);
                if let Some(number) = geom::number_of(Some(written)) {
                    carried.push((*line, number));
                }
            } else if !groups.is_empty()
                && token.kind == Kind::Word
                && token.address.as_deref().is_some_and(|a| !a.is_empty())
                && token.value_text.is_some()
                && token.index.is_none()
            {
                let code = format!(
                    "{}{}",
                    token.address.as_deref().unwrap_or(""),
                    token.value_text.as_deref().unwrap_or("")
                );
                if let Some(entry) = interp.entry(&code) {
                    if entry
                        .get("group")
                        .as_str()
                        .is_some_and(|group| groups.contains(group))
                    {
                        let kind = match entry.get("contour").as_str() {
                            Some("open") => "open",
                            Some("close") => "close",
                            _ => "call",
                        };
                        kinds.insert(kind);
                    }
                }
            }
        }
        if !ranges.is_empty() {
            if let Some((a, b)) = run::contour_named(&lex::mask_comments(text, cp), &tokens, ranges)
            {
                let key = vec!["blocks".to_string(), a, b];
                entry_of(&mut pairs.calls, &key).push(*line);
            }
        }
        if kinds.contains("close") {
            closes.push(*line);
        }
        let labels: Vec<String> = tokens
            .iter()
            .filter(|t| {
                t.kind == Kind::Label && t.address.as_deref().is_some_and(|a| !a.is_empty())
            })
            .map(|t| t.address.as_deref().unwrap_or("").to_uppercase())
            .collect();
        for label in labels {
            if kinds.contains("open") {
                match shapes.iter_mut().find(|(known, _)| *known == label) {
                    Some((_, lines)) => lines.push(*line),
                    None => shapes.push((label, vec![*line])),
                }
            } else if kinds.contains("call") {
                let key = vec!["label".to_string(), label];
                entry_of(&mut pairs.calls, &key).push(*line);
            }
        }
    }
    let blocks: Vec<PairKey> = pairs
        .calls
        .iter()
        .filter(|(key, _)| key[0] == "blocks")
        .map(|(key, _)| key.clone())
        .collect();
    for key in blocks {
        let mut found = Vec::new();
        for (start, number) in &carried {
            if *number == key[1] {
                let end = carried
                    .iter()
                    .find(|(other, n)| *n == key[2] && other >= start)
                    .map(|(other, _)| *other);
                found.push((*start, end));
            }
        }
        entry_of(&mut pairs.contours, &key).extend(found);
    }
    for (label, starts) in shapes {
        let key = vec!["label".to_string(), label];
        let spans = entry_of(&mut pairs.contours, &key);
        for start in starts {
            spans.push((start, closes.iter().find(|other| **other > start).copied()));
        }
    }
    pairs
}

/// What `Run::moved` answers: the word written, a refusal (line 0), or nothing to read.
#[derive(Clone, Debug)]
enum Moved {
    Nothing,
    Written(Written),
    Refused(Refusal),
}

type MovedKey = (
    String,
    &'static str,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<(String, Option<String>)>,
    Option<String>,
);

/// A block that has taken Z to a height the program does not write.
struct Retract {
    /// The block, for a message.
    from: String,
    /// The tool stands there, or at a height that a block of the selection has written since.
    sure: bool,
    /// Its skip mark: a block with the same one runs when it did.
    mark: Option<String>,
}

/// Walks the program once with the tracker and judges every line with [`geom`] (`Run`).
struct Run<'a> {
    context: &'a Json,
    cp: &'a CompiledProfile,
    params: &'a Params,
    tracker: PathTracker<'a>,
    machine: Json,
    /// How the form's X shift is meant (AD-43): `diameter`, `radius` or `None`.
    x_reading: Option<String>,
    op: Op,
    rotary: RotaryState,
    lines: Vec<Line>,
    /// The units of the first block that states them: the units of the shift.
    units: Option<String>,
    ops: Vec<(String, Op)>,
    /// Lines whose moved words wait on a rotary axis not written yet, with those axes.
    pending_rotary: Vec<(usize, BTreeSet<String>)>,
    /// The rotary axes known to stand turned somewhere.
    turned_at: BTreeMap<String, i64>,
    base_line: i64,
    diameter_words: BTreeSet<String>,
    is_selection: bool,
    moved_cache: HashMap<MovedKey, Moved>,
    /// The roles of the line just judged.
    roles: Vec<WordRole<'a>>,
    /// (line of the definition, the call's line, the call's code, the tool axis).
    called_at: Vec<(i64, i64, String, String)>,
    /// Every call of a definition, by the line of the definition: (the call's line, whether it
    /// is a call at a position that writes the tool axis).
    calls_of: Vec<(i64, Vec<(i64, bool)>)>,
    labels: HashMap<String, Vec<i64>>,
    labels_above: HashSet<String>,
    outside_lines: Vec<String>,
    below_lines: Option<Vec<String>>,
    /// The shifted axes on which the tool still stands where the lines above left it;
    /// `None` until the selection's first line.
    outside: Option<BTreeSet<String>>,
    pass_axes: BTreeSet<String>,
    /// The last absolute word above the selection on each axis; `None` after a call.
    last_word: BTreeMap<String, Option<Token>>,
    macro_seen: bool,
    extra_axes: OrdMap<String>,
    pairs: Option<ContourPairs>,
    contour_lines: HashSet<i64>,
    pair_calls: HashSet<i64>,
    /// What is in force on the ways that do not follow the text.
    in_force: InForce<'a>,
    /// The lines of the selection.
    selected: (i64, i64),
    /// The codes above the selection that the database does not know, and their lines.
    unknown_above: Vec<(String, i64)>,
    /// What the lines below do with the end of the selection; `None` while no line has told.
    behind: Option<geom::Behind>,
    /// The lines below that were sent, also where they are not relied on (`Setup::known_below`).
    sent_below: Vec<String>,
    /// The last block above the selection that writes X or Y.
    plane_above: Option<geom::PlaneAbove>,
    /// The axes on which the tool may stand somewhere else than in written order, because
    /// another way comes to this block and no block since has written them.
    elsewhere: BTreeSet<String>,
    /// The axes no block has surely written since the zero point or an offset changed.
    stale: BTreeSet<String>,
    /// Where that way comes from, for a message.
    elsewhere_from: String,
    /// The program was called with other modes than the lines above it say, and only the call made it
    /// readable: an axis it has not written stands where the caller left it, at an unmoved point.
    entered: bool,
    /// The blocks that got the word of an axis they did not have.
    added_at: BTreeSet<(i64, &'static str)>,
    /// The start of the selection counts again behind a block of it that has moved the tool: the
    /// block may be passed over, or another way comes in below it.
    reopened: bool,
    /// The block that has taken Z away, while no block that surely runs has written Z since.
    retracted: Option<Retract>,
    /// The mark of the `/` blocks that have moved the tool while it may still stand where the lines
    /// above the selection left it.
    moved_under: Option<String>,
    /// The positions behind the lines above the selection and in it, while the program has other
    /// ways.
    above: Vec<Rc<Positions>>,
    /// By axis: the last block a way in the selection comes back to, and where the axis stands
    /// there in written order. A block that writes the axis ends it.
    passes_open: BTreeMap<String, (i64, Option<Decimal>)>,
    /// The lines that got a word while its axis was open so.
    added_open: Vec<(usize, String, i64, Option<Decimal>)>,
    /// The first changed block that runs another way if its program starts again, and the warning.
    starts_again: Option<(i64, String)>,
}

impl<'a> Run<'a> {
    fn new(
        context: &'a Json,
        cp: &'a CompiledProfile,
        entries: Rc<CodeEntries<'a>>,
        params: &'a Params,
    ) -> Run<'a> {
        let mut tracker = PathTracker::with_entries(context, cp, entries, false, true);
        geom::ensure_data(&mut tracker);
        let profile = tracker.profile;
        let lathe = modal::machine_type_of(profile) == "lathe";
        let machine = machine::machine_params(context);
        let diameter = as_dict(machine.get("params")).get("diameter");
        let diameter_words: BTreeSet<String> = modal::diameter_axes(profile).into_iter().collect();
        let x_reading = if lathe && diameter_words.contains("X") {
            Some(if diameter.as_str() == Some("off") {
                "radius".to_string()
            } else {
                "diameter".to_string()
            })
        } else {
            None
        };
        let op = Op::Translate(geom::Translate {
            shift: params.shift.clone(),
            x_reading: x_reading.clone(),
        });
        Run {
            context,
            cp,
            params,
            rotary: RotaryState::new(profile),
            extra_axes: linear_extra_axes(profile),
            tracker,
            machine,
            x_reading,
            op,
            lines: Vec::new(),
            units: None,
            ops: Vec::new(),
            pending_rotary: Vec::new(),
            turned_at: BTreeMap::new(),
            base_line: 1,
            diameter_words,
            is_selection: false,
            moved_cache: HashMap::new(),
            roles: Vec::new(),
            called_at: Vec::new(),
            calls_of: Vec::new(),
            labels: HashMap::new(),
            labels_above: HashSet::new(),
            outside_lines: Vec::new(),
            below_lines: None,
            outside: Some(BTreeSet::new()),
            pass_axes: BTreeSet::new(),
            last_word: BTreeMap::new(),
            macro_seen: false,
            pairs: None,
            contour_lines: HashSet::new(),
            pair_calls: HashSet::new(),
            in_force: InForce::default(),
            selected: (1, i64::MAX),
            sent_below: Vec::new(),
            unknown_above: Vec::new(),
            behind: None,
            plane_above: None,
            elsewhere: BTreeSet::new(),
            stale: BTreeSet::new(),
            elsewhere_from: String::new(),
            above: Vec::new(),
            entered: false,
            added_at: BTreeSet::new(),
            moved_under: None,
            reopened: false,
            retracted: None,
            passes_open: BTreeMap::new(),
            added_open: Vec::new(),
            starts_again: None,
        }
    }

    fn shift_of(&self, axis: &str) -> Decimal {
        self.params
            .shift
            .get(axis)
            .cloned()
            .unwrap_or_else(Decimal::zero)
    }

    /// The words of a linear extra axis of the machine on the line (`note_extra_axes`).
    fn note_extra_axes(&mut self, li: usize, step: &Step<'a>) {
        if self.extra_axes.is_empty() {
            return;
        }
        for token in &step.tokens {
            let address = match token.address.as_deref() {
                Some(address) if token.kind == Kind::Word && !address.is_empty() => address,
                _ => continue,
            };
            if token.value_text.is_none() {
                continue;
            }
            if let Some(name) = self.extra_axes.get(&address.to_uppercase()) {
                let word = lex::py_strip(&token.text).to_string();
                self.lines[li].extra.push((name.clone(), word));
            }
        }
    }

    /// The key of the shift in the units of a block (`op_for`): `None` for the form's own,
    /// else the units it was converted to.
    fn op_key(&mut self, units: Option<&str>) -> Option<String> {
        let units = units?;
        let own = self.units.as_deref()?;
        if units == own {
            return None;
        }
        if !self.ops.iter().any(|(known, _)| known == units) {
            let factor = if own == "inch" && units == "mm" {
                path::inch()
            } else {
                Decimal::from_int(1)
                    .div(&path::inch(), D28)
                    .unwrap_or_else(Decimal::zero)
            };
            let base = match &self.op {
                Op::Translate(translate) => translate,
                _ => unreachable!("the run's operation is a translate"),
            };
            let mut shift = OrdMap::new();
            for (axis, value) in base.shift.iter() {
                shift.insert(axis, value.mul(&factor, D28));
            }
            let op = Op::Translate(geom::Translate {
                shift,
                x_reading: self.x_reading.clone(),
            });
            self.ops.push((units.to_string(), op));
        }
        Some(units.to_string())
    }

    fn op_at(&self, key: &Option<String>) -> &Op {
        match key {
            None => &self.op,
            Some(units) => self
                .ops
                .iter()
                .find(|(known, _)| known == units)
                .map(|(_, op)| op)
                .unwrap_or(&self.op),
        }
    }

    fn translate_at(&self, key: &Option<String>) -> &geom::Translate {
        match self.op_at(key) {
            Op::Translate(translate) => translate,
            _ => unreachable!("the run's operation is a translate"),
        }
    }

    // -- the walk ---------------------------------------------------------------

    fn walk(
        &mut self,
        preceding: &[String],
        lines: &[String],
        base_line: i64,
        following: Option<&[String]>,
    ) -> Result<(), String> {
        let cp = self.cp;
        let mut state: Option<LineState> = None;
        let mut continued = false;
        self.base_line = base_line;
        self.outside_lines = preceding.to_vec();
        self.below_lines = following.map(<[String]>::to_vec);
        let first_number = base_line - preceding.len() as i64;
        for (offset, text) in preceding.iter().enumerate() {
            let (next, step) = self
                .tracker
                .line(text, first_number + offset as i64, state, false);
            state = Some(next);
            for token in &step.tokens {
                if token.kind == Kind::Label {
                    self.labels_above
                        .insert(token.address.as_deref().unwrap_or("").to_uppercase());
                }
            }
            continued = step.tokens.iter().any(|t| t.kind == Kind::Continuation);
            self.note_rotary(&step, false, None);
            if self.is_selection {
                self.note_last_words(&step);
                geom::follow_plane(&mut self.plane_above, &step, &self.tracker);
                let code = geom::unknown_code(&step, &self.tracker);
                self.unknown_above
                    .extend(code.map(|code| (code, step.line)));
                self.note_way_to(&step);
                self.note_entered(text, step.line);
                let z = |read: &path::WordRead| read.axis == "Z" && read.incremental == Some(false);
                let writes = step.cycle.is_none() && step.reads.iter().any(z);
                self.follow_retract(&step, writes);
                self.settle_elsewhere(&step);
                self.settle_stale(&step);
                if !self.in_force.is_plain() {
                    self.above.push(step.after.clone());
                }
            }
        }
        if !preceding.is_empty() && self.is_selection {
            self.outside = None;
        }
        if self.is_selection {
            self.note_pairs(preceding, lines, base_line, following);
        }
        let mut block = 0i64;
        let first_text = lines.first().map(String::as_str).unwrap_or("");
        let edge = if !preceding.is_empty() && (continued || lex::continues_block(first_text, cp)) {
            Some(Refusal::new(
                base_line,
                "selection-inside",
                &quote(first_text),
                "the block starts above",
            ))
        } else {
            None
        };
        let mut last_line: Option<usize> = None;
        let mut last_continued = false;
        let mut selection_continued = false;
        for (index, text) in lines.iter().enumerate() {
            let number = base_line + index as i64;
            let head = lex::continues_block(text, cp);
            if index > 0 && !(last_continued || head) {
                block += 1;
            }
            self.lines.push(Line::new(index, number, text, block));
            let li = self.lines.len() - 1;
            if let (Some(edge), 0) = (&edge, index) {
                self.lines[li].refusals.push(edge.clone());
            }
            let (next, step) = self.tracker.line(text, number, state, true);
            state = Some(next);
            if step.units.is_some() && self.units.is_none() {
                self.units = step.units.clone();
            }
            self.judge(li, &step)?;
            self.call_position(li, &step);
            self.note_call(li, &step);
            for token in &step.tokens {
                if token.kind == Kind::Label {
                    self.labels
                        .entry(token.address.as_deref().unwrap_or("").to_uppercase())
                        .or_default()
                        .push(number);
                }
            }
            geom::note_tool(&mut self.plane_above, &step, &self.tracker);
            self.note_rotary(&step, true, Some(li));
            self.note_extra_axes(li, &step);
            self.selection_start(li, &step);
            if self.level_elsewhere(&step) {
                self.refuse_level(li);
            }
            if self.is_selection {
                if self.note_way_to(&step) {
                    // The tool also comes here from a block this run does not move.
                    self.reopened |= self.outside.as_ref().is_some_and(BTreeSet::is_empty);
                    self.outside = None;
                }
                self.note_entered(text, step.line);
                self.check_outside(li, &step)?;
                self.settle_elsewhere(&step);
                self.settle_stale(&step);
                if !self.in_force.is_plain() {
                    self.above.push(step.after.clone());
                    if !geom::may_not_run(&step) {
                        for read in &step.reads {
                            self.passes_open.remove(&read.axis);
                        }
                    }
                }
                if self.outside.as_ref().is_some_and(|o| !o.is_empty()) {
                    self.note_last_words(&step);
                }
            }
            let continues = step.tokens.iter().any(|t| t.kind == Kind::Continuation);
            if !lex::py_strip(text).is_empty() {
                last_line = Some(li);
                selection_continued = continues;
            }
            last_continued = continues;
        }
        self.settle_called_at();
        self.settle_contours();
        if self.is_selection {
            self.selection_end(last_line, selection_continued);
            self.split_pairs(following.is_some());
            self.walk_below(state, following, base_line + lines.len() as i64);
        }
        self.settle_rotary();
        self.settle_added();
        self.settle_ways();
        if self.is_selection {
            self.settle_above();
        }
        Ok(())
    }

    /// Whether a jump, a loop or a call that this selection does not hold sends the program to
    /// `line`: the tool may stand anywhere then.
    fn note_way_to(&mut self, step: &Step<'a>) -> bool {
        let line = step.line;
        let (first, last) = self.selected;
        let (from, to) = match line < first {
            true => (i64::MAX, i64::MAX),
            false => (first, last),
        };
        let Some(source) = self.in_force.arrives(line, from, to) else {
            if line >= first && self.in_force.arrives(line, i64::MAX, i64::MAX).is_some() {
                // The next pass of a loop in the selection: a word that is added counts on it too.
                for axis in AXES {
                    let here = path::position(&step.before, axis).cloned();
                    self.passes_open.insert(axis.to_string(), (line, here));
                }
            }
            return false;
        };
        let everything = AXES.iter().map(|axis| axis.to_string()).collect();
        let known = std::mem::replace(&mut self.elsewhere, everything);
        self.elsewhere_from = self.in_force.origin(source);
        if let Some(retract) = self.retracted.as_mut() {
            retract.sure = false; // The way goes past it.
        }
        // Only the axes this run shifts count, and only where the tool stands at another value.
        let axes: Vec<&str> = AXES
            .iter()
            .copied()
            .filter(|axis| !self.shift_of(axis).is_zero())
            .collect();
        let mut moved = !axes.iter().any(|axis| known.contains(*axis));
        let mut same: Vec<&str> = Vec::new();
        let written_before = |axis: &str| !known.contains(axis);
        for axis in &axes {
            let sources = self
                .in_force
                .stands(line, axis, self.selected, false, &self.added_at);
            let sources = sources.filter(|sources| !sources.start);
            let here = path::position(&step.before, axis);
            let left = |at: &i64| {
                let place = at - (first - self.outside_lines.len() as i64);
                let positions = usize::try_from(place)
                    .ok()
                    .and_then(|at| self.above.get(at));
                positions.and_then(|positions| path::position(positions, axis))
            };
            let from = sources
                .as_ref()
                .filter(|sources| sources.inside.is_empty() && !sources.by);
            let written = written_before(axis);
            if written
                && here.is_some()
                && from.is_some_and(|s| s.outside.iter().all(|at| left(at) == here))
            {
                same.push(axis);
            }
            moved &= sources.is_some_and(|sources| sources.outside.is_empty());
        }
        for axis in same {
            self.elsewhere.remove(axis);
        }
        if !axes.iter().any(|axis| self.elsewhere.contains(*axis)) {
            self.elsewhere.clear();
        }
        // Where every such way brings the tool from a block of the selection that writes the axis,
        // it stands at a shifted point, as in written order.
        !moved
    }

    /// Whether the program that starts at this line, or runs here, is one of those `entered` is for.
    fn note_entered(&mut self, text: &str, line: i64) {
        if self.entered && modal::program_start_of(text, self.tracker.cp).is_some() {
            self.entered = false;
        }
        let (first, last) = match line < self.selected.0 {
            true => (i64::MAX, i64::MAX),
            false => self.selected,
        };
        if self.in_force.misread.contains(&line)
            && self.in_force.arrives(line, first, last).is_some()
        {
            self.entered = true;
            self.outside = None;
        }
    }

    /// A word added to a block that a loop of the selection runs again: on every pass the axis has
    /// to stand where it stands on the first one.
    fn settle_added(&mut self) {
        for (li, axis, line, here) in std::mem::take(&mut self.added_open) {
            let nothing = (i64::MAX, i64::MAX);
            let sources = self
                .in_force
                .stands(line, &axis, nothing, false, &BTreeSet::new());
            let top = self.selected.0 - self.outside_lines.len() as i64;
            let left = |at: &i64| {
                let place = usize::try_from(at - top).ok();
                let positions = place.and_then(|at| self.above.get(at));
                positions.and_then(|positions| path::position(positions, &axis).cloned())
            };
            let same = sources.is_some_and(|sources| {
                !sources.start && sources.outside.iter().all(|at| left(at) == here)
            });
            if here.is_none() || !same {
                let detail = format!("a move without {axis}");
                let from = self.in_force.arrives(line, i64::MAX, i64::MAX);
                if let Some(from) = from {
                    self.elsewhere_from = self.in_force.origin(from);
                    self.elsewhere.insert(axis);
                }
                self.refuse_start(li, &detail);
            }
        }
    }

    /// `G55` / `/G0 X5.` behind `G54 G0 X5.`: passed over, the `/` block leaves the tool at the
    /// `X5.` of the old zero point, although the numbers are the same.
    fn settle_stale(&mut self, step: &Step<'a>) {
        let everything = || AXES.iter().map(|axis| axis.to_string());
        let (before, after) = position_events(step);
        if before {
            self.stale.extend(everything());
        }
        for read in &step.reads {
            if step.kind != "move" || read.incremental != Some(false) {
                continue;
            }
            if !geom::may_not_run(step) {
                self.stale.remove(&read.axis);
            } else if self.stale.contains(&read.axis) {
                self.elsewhere_from = geom::written_at(step);
                self.elsewhere.insert(read.axis.clone());
            }
        }
        if after {
            self.stale.extend(everything());
        }
    }

    /// The axes a block writes: the tool stands there on every way.
    fn settle_elsewhere(&mut self, step: &Step<'a>) {
        let above = step.line < self.selected.0 && !step.reads.is_empty();
        if let Some(from) = above
            .then(|| self.in_force.two_distances(step.line))
            .flatten()
        {
            let axes = step.reads.iter().map(|read| read.axis.clone());
            self.elsewhere.extend(axes);
            self.elsewhere_from = from;
            return;
        }
        if step.line < self.selected.0 {
            for axis in geom::skipped_axes(step) {
                self.elsewhere_from = geom::written_at(step);
                self.elsewhere.insert(axis);
            }
        }
        if self.elsewhere.is_empty() || geom::may_not_run(step) {
            return;
        }
        for read in &step.reads {
            if read.incremental == Some(false) {
                self.elsewhere.remove(&read.axis);
            }
        }
    }

    /// Refuses a block that would be moved, once for each reason.
    fn refuse(&mut self, li: usize, reason: &str, detail: &str) {
        let line = &mut self.lines[li];
        if !line.refusals.iter().any(|r| r.reason == reason) {
            let written = quote(&line.text);
            line.refusals
                .push(Refusal::new(line.number, reason, &written, detail));
        }
    }

    /// A block that also runs with something else in force: after a jump, on the next pass of a
    /// loop, in a called program. A rotary axis that stands turned on such a way refuses it, and
    /// in a selection so does another modal state (on a whole program the tracker says that).
    fn settle_ways(&mut self) {
        if self.in_force.is_plain() {
            return;
        }
        let changed: Vec<usize> = (0..self.lines.len())
            .filter(|li| !self.lines[*li].edits.is_empty())
            .collect();
        for li in &changed {
            let number = self.lines[*li].number;
            let tool_axis = self.lines[*li].axes.contains(self.tool_axis());
            for other in self.in_force.at(number) {
                let at = other.origin.clone();
                if other.again {
                    let turning = |axis: &String| self.rotary.turning(axis);
                    let axes: BTreeSet<String> =
                        self.lines[*li].axes.iter().flat_map(turning).collect();
                    let turned = !other.after.tcp
                        && self.in_force.turned_on(number, &other, &axes).is_some();
                    let differs =
                        self.is_selection && !self.in_force.same_modes(number, &other, tool_axis);
                    if (differs || turned) && self.starts_again.is_none() {
                        self.starts_again =
                            Some((number, self.in_force.again_note(number, &other)));
                    }
                    continue;
                }
                if self.is_selection && !self.in_force.same_modes(number, &other, tool_axis) {
                    self.refuse(*li, "jump", &format!("{}{}", geom::OTHER_WAY, at));
                }
                if other.after.tcp {
                    continue;
                }
                let turning = |axis: &String| self.rotary.turning(axis);
                let axes: BTreeSet<String> =
                    self.lines[*li].axes.iter().flat_map(turning).collect();
                if let Some(axis) = self.in_force.turned_on(number, &other, &axes) {
                    self.refuse(
                        *li,
                        "rotary-turned",
                        &format!("{}{}|{}", geom::OTHER_WAY, axis, at),
                    );
                }
            }
        }
        if self.in_force.gave_up {
            if let Some(li) = changed.first() {
                self.refuse(*li, "jump", geom::TOO_MANY_WAYS);
            }
        }
    }

    /// The first code outside the selection that gEdit does not know and that may be in force at a
    /// block that changes.
    fn unknown_code(&self) -> Option<(String, i64)> {
        if !self.is_selection {
            return None;
        }
        let changed = self.lines.iter().filter(|line| !line.edits.is_empty());
        let changed: Vec<i64> = changed.map(|line| line.number).collect();
        self.in_force
            .unknown_to(&self.unknown_above, self.selected, &changed)
    }

    /// A jump that does not say where it goes refuses a selection it can lead into, as it refuses
    /// the whole program.
    fn settle_above(&mut self) {
        let Some(li) = self.lines.iter().position(|line| !line.edits.is_empty()) else {
            return;
        };
        let (first, last) = self.selected;
        if let Some(lost) = self.in_force.lost_into(first, last) {
            let detail = format!("{}{} (line {})", geom::LOST_JUMP, lost.text, lost.line);
            self.refuse(li, "jump", &detail);
        }
    }

    /// Whether the block runs a drilling cycle that returns to a level set in another block
    /// (Okuma `M53` and `G71`) which this run does not move with it: the level is written above
    /// the selection, in machine coordinates, or not at all.
    fn level_elsewhere(&self, step: &Step<'a>) -> bool {
        self.uses_level(step)
            && self
                .tracker
                .interp
                .return_level()
                .is_none_or(|line| line < self.base_line || !self.level_moved(line))
    }

    /// Whether the block runs a drilling cycle that returns to the level a `returnLevel` code
    /// sets, while the shift moves the tool axis.
    fn uses_level(&self, step: &Step<'a>) -> bool {
        let interp = &self.tracker.interp;
        !self.shift_of("Z").is_zero()
            && step.cycle.as_deref().is_some_and(|cycle| !cycle.is_empty())
            && interp.returns_to_level().is_some()
            && !step.entries.iter().any(|(entry, _, _)| {
                self.tracker.entries.of(entry).sets.text("cycleReturn") == Some("limit")
            })
    }

    /// Whether the run changed the level written on `line`.
    fn level_moved(&self, line: i64) -> bool {
        self.index_of(line)
            .is_some_and(|at| !self.lines[at].tool_edits.is_empty())
    }

    fn refuse_level(&mut self, li: usize) {
        let line = &mut self.lines[li];
        let written = quote(&line.text);
        line.refusals
            .push(Refusal::new(line.number, "return-level", &written, ""));
    }

    /// The other edge: a level the selection moves while a cycle below the selection uses it.
    fn level_below(
        &mut self,
        mut state: Option<LineState>,
        following: Option<&[String]>,
        first: i64,
    ) -> bool {
        let Some(line) = self.tracker.interp.return_level() else {
            return false;
        };
        if line < self.base_line || !self.level_moved(line) {
            return false;
        }
        let used = match following {
            None => true,
            Some(following) => following.iter().enumerate().any(|(offset, text)| {
                let (next, step) = self.tracker.line(text, first + offset as i64, state, false);
                state = Some(next);
                self.note_behind(&step);
                self.note_rotary(&step, false, None);
                self.tracker.interp.return_level() == Some(line) && self.uses_level(&step)
            }),
        };
        if used {
            if let Some(li) = self.index_of(line) {
                self.refuse_level(li);
            }
        }
        // The lines below are read once: a run that refuses here refuses as a whole.
        following.is_some()
    }

    /// v1.2.0 (FZ-5): the lines below a selection, read for the rotary axes and for the
    /// return level of drilling cycles.
    fn walk_below(&mut self, state: Option<LineState>, following: Option<&[String]>, first: i64) {
        if self.level_below(state, following, first) {
            return;
        }
        if self.pending_rotary.is_empty() {
            let changed = self.lines.iter().any(|line| !line.edits.is_empty());
            let refused = self.lines.iter().any(|line| !line.refusals.is_empty());
            if changed && !refused {
                let below = std::mem::take(&mut self.sent_below);
                self.look_behind(state, &below, first);
            }
            return;
        }
        let following = match following {
            Some(following) => following,
            None => {
                for (li, axes) in std::mem::take(&mut self.pending_rotary) {
                    let line = &mut self.lines[li];
                    if !line
                        .refusals
                        .iter()
                        .any(|r| r.reason == "rotary-turned" || r.reason == "selection-below")
                    {
                        let detail = axes.iter().cloned().collect::<Vec<_>>().join(", ");
                        let written = quote(&line.text);
                        line.refusals.push(Refusal::new(
                            line.number,
                            "selection-below",
                            &written,
                            &detail,
                        ));
                    }
                }
                return;
            }
        };
        let mut state = state;
        for (offset, text) in following.iter().enumerate() {
            let (next, step) = self.tracker.line(text, first + offset as i64, state, false);
            state = Some(next);
            self.note_behind(&step);
            self.note_rotary(&step, false, None);
        }
    }

    /// Whether the first move behind the selection takes the point the run has changed.
    fn look_behind(&mut self, mut state: Option<LineState>, following: &[String], first: i64) {
        for (offset, text) in following.iter().enumerate() {
            if self.behind.is_some() {
                return;
            }
            let (next, step) = self.tracker.line(text, first + offset as i64, state, false);
            state = Some(next);
            self.note_behind(&step);
        }
    }

    fn note_behind(&mut self, step: &Step<'a>) {
        if self.behind.is_some() {
            return;
        }
        let Some((a, b)) = path::plane_axes(self.tracker.interp.plane()) else {
            return;
        };
        let pair = [a, b];
        let changed = |axis: &str| self.lines.iter().any(|line| line.axes.contains(axis));
        let moved: BTreeSet<&'static str> = AXES
            .into_iter()
            .filter(|axis| !step.unwritten.contains(*axis) && !self.shift_of(axis).is_zero())
            .filter(|axis| pair.contains(axis) && changed(axis))
            .collect();
        match geom::behind(step, &self.tracker, &pair, &moved) {
            geom::Behind::Open => {}
            told => self.behind = Some(told),
        }
    }

    /// The last absolute word on each axis above the selection (`note_last_words`).
    fn note_last_words(&mut self, step: &Step<'a>) {
        let (before, after) = position_events(step);
        if before {
            for axis in AXES {
                self.last_word.insert(axis.to_string(), None);
            }
        }
        if step.kind == "move" {
            for read in &step.reads {
                let token = &step.tokens[read.token];
                if read.incremental == Some(false)
                    && token.address.as_deref().unwrap_or("").to_uppercase() == read.axis
                    && path::literal_of(token).0.is_some()
                {
                    self.last_word
                        .insert(read.axis.clone(), Some(token.clone()));
                }
            }
        }
        if after || self.calls_program(step) {
            for axis in AXES {
                self.last_word.insert(axis.to_string(), None);
            }
        }
    }

    /// Whether `step` calls a program, which may move every axis.
    fn calls_program(&mut self, step: &Step<'a>) -> bool {
        (self.tracker.interp.modal_program().is_some() || self.may_call(step)) && {
            let block = geom::block_of(step, &self.tracker);
            geom::call_at(&block).is_some()
        }
    }

    /// A quick look whether `step` may call a program (`may_call`).
    fn may_call(&mut self, step: &Step<'a>) -> bool {
        let entries = Rc::clone(&self.tracker.entries);
        let signs = CallSigns {
            calls_found: !step.calls.is_empty(),
            written: step.entries.iter().map(|(entry, _, _)| entries.of(entry)),
            macro_seen: &mut self.macro_seen,
        };
        let text_calls = |tracker: &mut PathTracker| {
            let text: Vec<char> = step.masked.chars().collect();
            geom::data_of(tracker)
                .calls
                .iter()
                .any(|regex| regex.search(&text).is_some())
        };
        code_entry::may_call(
            CallReading::Translate,
            signs,
            &mut self.tracker,
            |_| false,
            text_calls,
        )
    }

    // -- one line -----------------------------------------------------------------

    fn judge(&mut self, li: usize, step: &Step<'a>) -> Result<(), String> {
        let key = self.op_key(step.units.as_deref());
        let op = self.op_at(&key).clone();
        let (roles, refusals, notes) = {
            let block = geom::block_of(step, &self.tracker);
            let roles = geom::roles_in(&block);
            let refusals = geom::refusals_in(step, &roles, &block, &op, self.context)?;
            let notes = geom::notes_in(step, &roles, &block, &op, self.context)?;
            (roles, refusals, notes)
        };
        let mut refusals = at_levels(refusals, step, &op);
        let mut decided = false;
        if !refusals.is_empty() {
            let mut least = usize::MAX;
            for refusal in &refusals {
                least = least.min(place_of(&refusal.reason)?);
            }
            decided = least < moved_from();
        }
        let mut edits: Vec<Edit> = Vec::new();
        let mut tool_edits: Vec<Edit> = Vec::new();
        let text = self.lines[li].text.clone();
        let number = self.lines[li].number;
        if !decided {
            for role in &roles {
                if !geom::affects(role, &op) {
                    continue;
                }
                match self.moved(role, &key, step.units.as_deref())? {
                    Moved::Nothing => {
                        if refusals.is_empty() {
                            refusals.push(Refusal::new(
                                number,
                                "machine-dependent",
                                &quote(&text),
                                lex::py_strip(&role.token.text),
                            ));
                        }
                    }
                    Moved::Refused(mut refusal) => {
                        refusal.line = number;
                        refusal.written = quote(&text);
                        refusals.push(refusal);
                    }
                    Moved::Written(written) => {
                        let token = &role.token;
                        if written.text != token.text {
                            let edit = (token.start, token.end, written.text);
                            if role.role == "tool-axis" {
                                tool_edits.push(edit.clone());
                            }
                            edits.push(edit);
                        }
                    }
                }
            }
        }
        let axes = roles.iter().filter(|role| geom::affects(role, &op));
        let line = &mut self.lines[li];
        line.axes = axes.filter_map(|role| role.axis.clone()).collect();
        line.edits = edits;
        line.tool_edits.extend(tool_edits);
        line.refusals.extend(refusals);
        line.notes = notes;
        self.roles = roles;
        Ok(())
    }

    /// The word of `role` moved by the shift (`moved`), kept per spelling and reading.
    fn moved(
        &mut self,
        role: &WordRole<'a>,
        key: &Option<String>,
        units: Option<&str>,
    ) -> Result<Moved, String> {
        let token = &role.token;
        let address = token.address.as_deref().unwrap_or("").to_uppercase();
        let reading = if self.diameter_words.contains(&address)
            || (role.role == "centre"
                && role
                    .axis
                    .as_ref()
                    .is_some_and(|a| self.diameter_words.contains(a)))
        {
            let interp = &self.tracker.interp;
            Some((
                interp.diameter_reading(Some(&address)).to_string(),
                interp.diameter().map(|setting| setting.value.clone()),
            ))
        } else {
            None
        };
        let cache_key: MovedKey = (
            token.text.clone(),
            role.role,
            role.axis.clone(),
            role.number_class.clone(),
            units.map(str::to_string),
            reading,
            key.clone(),
        );
        if let Some(found) = self.moved_cache.get(&cache_key) {
            return Ok(found.clone());
        }
        let tracker = &self.tracker;
        let data = geom::data_of(tracker);
        let (value, _) = geom::read_word_in(role, tracker, data, units, self.context);
        let result = match value {
            None => Moved::Nothing,
            Some(value) => {
                let axis = role.axis.clone().unwrap_or_default();
                let mut vector = OrdMap::new();
                vector.insert(&axis, value);
                let op = self.op_at(key);
                let (moved, exact) = geom::transform(role.role, &geom::Value::Vector(vector), op)?;
                let target = match moved {
                    geom::Value::Vector(map) => map
                        .get(&axis)
                        .cloned()
                        .ok_or_else(|| format!("KeyError: '{}'", axis))?,
                    geom::Value::Scalar(number) => number,
                };
                match geom::write_word_in(
                    role,
                    &target,
                    tracker,
                    data,
                    units.unwrap_or(""),
                    exact,
                    self.context,
                )? {
                    Wrote::Written(written) => Moved::Written(written),
                    Wrote::Refused(refusal) => Moved::Refused(refusal),
                }
            }
        };
        if self.moved_cache.len() > 20000 {
            self.moved_cache.clear();
        }
        self.moved_cache.insert(cache_key, result.clone());
        Ok(result)
    }

    // -- a cycle called at a position (NC-3, T021) ----------------------------------

    fn defined_line(&self) -> Option<(String, i64)> {
        self.tracker
            .interp
            .defined_cycle()
            .map(|cycle| (cycle.code.clone(), cycle.line))
    }

    /// v1.2.0 (T021): a block that runs the cycle defined last, by the line of the
    /// definition (`note_call`).
    fn note_call(&mut self, li: usize, step: &Step<'a>) {
        let running = match step.cycle.as_deref() {
            Some(running) if !running.is_empty() => running,
            _ => return,
        };
        let start = match self.defined_line() {
            Some((code, line)) if code == running => line,
            _ => return,
        };
        let written = step
            .word(self.tool_axis())
            .is_some_and(|token| !token.value_text.as_deref().unwrap_or("").is_empty());
        let prefix = format!("{}:", CALL_POSITION);
        let at_position = written
            && self.lines[li]
                .refusals
                .iter()
                .any(|r| r.reason == "cycle-position" && r.detail.starts_with(&prefix));
        let number = self.lines[li].number;
        match self.calls_of.iter_mut().find(|(known, _)| *known == start) {
            Some((_, calls)) => calls.push((number, at_position)),
            None => self.calls_of.push((start, vec![(number, at_position)])),
        }
    }

    /// A cycle call that writes its own position while the shift along the tool axis is not
    /// zero: the call and the definition it runs are refused (`call_position`).
    fn call_position(&mut self, li: usize, step: &Step<'a>) {
        for (entry, _, _) in &step.entries {
            let sets = self.tracker.entries.of(entry).sets;
            if !matches!(sets.text("cycle"), Some("call") | Some("call-modal")) {
                continue;
            }
            let named: Vec<String> = entry_params(Some(entry))
                .iter()
                .filter(|p| modal::position_of(p) == Some("other"))
                .map(|p| modal::py_str(p.get("address")).to_uppercase())
                .filter(|address| AXES.contains(&address.as_str()))
                .collect();
            if named.is_empty() || !named.iter().any(|axis| step.words.contains_key(axis)) {
                continue;
            }
            let axis = self.tool_axis();
            if !named.iter().any(|a| a == axis) || self.shift_of(axis).is_zero() {
                continue;
            }
            let code = modal::py_str(entry.get("code"));
            let line = &mut self.lines[li];
            let written = quote(&line.text);
            line.refusals.push(Refusal::new(
                line.number,
                "cycle-position",
                &written,
                &format!("{}:{}", CALL_POSITION, axis),
            ));
            let number = line.number;
            if let Some((_, start)) = self.defined_line() {
                self.called_at.push((start, number, code, axis.to_string()));
            }
            return;
        }
    }

    /// The tool axis of the working plane in force; Z when the plane is not known.
    fn tool_axis(&self) -> &'static str {
        path::plane_normal(self.tracker.interp.plane()).unwrap_or("Z")
    }

    fn calls_at(&self, start: i64) -> &[(i64, bool)] {
        self.calls_of
            .iter()
            .find(|(known, _)| *known == start)
            .map(|(_, calls)| calls.as_slice())
            .unwrap_or(&[])
    }

    /// v1.2.0 (T021): every call of the definition on line `start` is a call at a position
    /// that writes the tool axis.
    fn calls_at_positions(&self, start: i64) -> bool {
        let calls = self.calls_at(start);
        !calls.is_empty() && calls.iter().all(|(_, at)| *at)
    }

    fn index_of(&self, number: i64) -> Option<usize> {
        // The lines are numbered from the first one on, one by one.
        let first = self.lines.first()?.number;
        let at = number - first;
        if at < 0 || at as usize >= self.lines.len() {
            return None;
        }
        Some(at as usize)
    }

    /// The definition a cycle call at a position runs is refused with it, unless every call
    /// of it is one that writes the tool axis (`settle_called_at`).
    fn settle_called_at(&mut self) {
        let mut settled: BTreeSet<i64> = BTreeSet::new();
        let prefix = format!("{}:", CALL_POSITION);
        for (start, call_line, code, axis) in self.called_at.clone() {
            if settled.contains(&start) {
                continue;
            }
            let target = match self.index_of(start) {
                Some(target) => target,
                None => continue,
            };
            if self.calls_at_positions(start) {
                settled.insert(start);
                let block = self.lines[target].block;
                for member in &mut self.lines {
                    if member.number >= start
                        && member.block == block
                        && !member.tool_edits.is_empty()
                    {
                        let tool_edits = member.tool_edits.clone();
                        member.edits.retain(|e| !tool_edits.contains(e));
                    }
                }
                let calls: Vec<i64> = self.calls_at(start).iter().map(|(n, _)| *n).collect();
                for number in calls {
                    if let Some(call) = self.index_of(number) {
                        self.lines[call].refusals.retain(|r| {
                            !(r.reason == "cycle-position" && r.detail.starts_with(&prefix))
                        });
                    }
                }
                continue;
            }
            let line = &mut self.lines[target];
            if line
                .refusals
                .iter()
                .any(|r| r.reason == "cycle-position" && r.detail.starts_with(CALLED_AT_POSITION))
            {
                continue;
            }
            let written = quote(&line.text);
            line.refusals.push(Refusal::new(
                start,
                "cycle-position",
                &written,
                &format!("{}:{}:{}:{}", CALLED_AT_POSITION, code, call_line, axis),
            ));
        }
    }

    /// v1.2.0 (T019): a cycle whose only positions of its own are a contour between two labels
    /// moves with that contour when the run holds it (`settle_contours`).
    fn settle_contours(&mut self) {
        let prefix = geom::CONTOUR_LABELS;
        let mut lines = std::mem::take(&mut self.lines);
        for line in &mut lines {
            let mut kept = Vec::new();
            for refusal in std::mem::take(&mut line.refusals) {
                if refusal.reason == "cycle-position"
                    && refusal.detail.starts_with(prefix)
                    && self.labels_in_run(&refusal.detail[prefix.len()..])
                {
                    continue;
                }
                kept.push(refusal);
            }
            line.refusals = kept;
        }
        self.lines = lines;
    }

    /// Whether every contour of `detail` (`A:B;C:D`) lies between its two labels in the run
    /// and nothing outside a selection names it (`labels_in_run`).
    fn labels_in_run(&self, detail: &str) -> bool {
        if self.is_selection && self.below_lines.is_none() {
            return false;
        }
        let empty: Vec<i64> = Vec::new();
        for pair in detail.split(';') {
            let (first, last) = match pair.find(':') {
                Some(at) => (&pair[..at], &pair[at + 1..]),
                None => (pair, ""),
            };
            let a = self.labels.get(first).unwrap_or(&empty);
            let b = self.labels.get(last).unwrap_or(&empty);
            if a.len() != 1
                || b.len() != 1
                || self.labels_above.contains(first)
                || self.labels_above.contains(last)
                || a[0] >= b[0]
            {
                return false;
            }
            let below = self.below_lines.as_deref().unwrap_or(&[]);
            if self
                .outside_lines
                .iter()
                .chain(below.iter())
                .any(|text| names_labels(text, first, last))
            {
                return false;
            }
        }
        true
    }

    /// Round Y review (WY-NC-4): the roughing and finishing cycles and their contours in every
    /// line a selection run has (`note_pairs`).
    fn note_pairs(
        &mut self,
        preceding: &[String],
        lines: &[String],
        base_line: i64,
        following: Option<&[String]>,
    ) {
        let first = base_line - preceding.len() as i64;
        let numbered: Vec<(i64, &String)> = preceding
            .iter()
            .chain(lines.iter())
            .chain(following.unwrap_or(&[]).iter())
            .enumerate()
            .map(|(i, text)| (first + i as i64, text))
            .collect();
        let pairs = contour_pairs(self.cp, &self.tracker, &numbered);
        let last = first + numbered.len() as i64 - 1;
        for (_, spans) in &pairs.contours {
            for (start, end) in spans {
                let stop = end.unwrap_or(last);
                for number in *start..=stop {
                    self.contour_lines.insert(number);
                }
            }
        }
        for (_, found) in &pairs.calls {
            self.pair_calls.extend(found.iter().copied());
        }
        self.pairs = Some(pairs);
    }

    /// Round Y review (WY-NC-4): a roughing or finishing cycle and the contour it names move
    /// together or not at all (`split_pairs`).
    fn split_pairs(&mut self, below_known: bool) {
        let pairs = match &self.pairs {
            Some(pairs) => pairs,
            None => return,
        };
        if self.lines.is_empty() {
            return;
        }
        let first = self.lines[0].number;
        let last = self.lines[self.lines.len() - 1].number;
        let ends = pairs
            .contours
            .iter()
            .flat_map(|(_, spans)| spans.iter().filter_map(|(_, end)| *end));
        let far = ends.fold(last, i64::max) + self.below_lines.as_ref().map_or(0, Vec::len) as i64;
        let inside = |line: i64| first <= line && line <= last;
        let mut keys: BTreeSet<PairKey> = pairs.calls.iter().map(|(k, _)| k.clone()).collect();
        keys.extend(pairs.contours.iter().map(|(k, _)| k.clone()));
        let empty_calls: Vec<i64> = Vec::new();
        let empty_spans: Vec<(i64, Option<i64>)> = Vec::new();
        let mut refuse: Vec<(i64, &str)> = Vec::new();
        for key in &keys {
            let calls = lookup(&pairs.calls, key).unwrap_or(&empty_calls);
            let spans = lookup(&pairs.contours, key).unwrap_or(&empty_spans);
            let mut touched: Vec<i64> = calls.iter().copied().filter(|c| inside(*c)).collect();
            for (start, end) in spans {
                let stop = end.unwrap_or(far);
                if *start <= last && stop >= first {
                    touched.push((*start).max(first));
                }
            }
            if touched.is_empty() {
                continue;
            }
            let whole = below_known
                && spans.len() == 1
                && spans[0].1.is_some()
                && inside(spans[0].0)
                && spans[0].1.is_some_and(inside)
                && calls.iter().all(|c| inside(*c));
            if whole {
                continue;
            }
            let detail = if below_known { "" } else { CONTOUR_BELOW };
            let numbers: BTreeSet<i64> = touched.into_iter().collect();
            for number in numbers {
                refuse.push((number, detail));
            }
        }
        for (number, detail) in refuse {
            let at = match self.index_of(number) {
                Some(at) => at,
                None => continue,
            };
            let target = &mut self.lines[at];
            if !target.refusals.iter().any(|r| r.reason == "contour-split") {
                let written = quote(&target.text);
                target
                    .refusals
                    .push(Refusal::new(number, "contour-split", &written, detail));
            }
        }
    }

    // -- rotary axes not written yet ------------------------------------------------

    fn note_rotary(&mut self, step: &Step<'a>, record: bool, line: Option<usize>) {
        if self.rotary.rotary.is_empty() {
            return;
        }
        let after = &step.after;
        let rotary: Vec<String> = self.rotary.rotary.iter().cloned().collect();
        for axis in &rotary {
            if self.turned_at.contains_key(axis) {
                continue;
            }
            match path::position(after, axis) {
                Some(value) if !value.is_zero() => {
                    self.turned_at.insert(axis.clone(), step.line);
                }
                Some(_) => {}
                None => {
                    if turned_blind(step, axis) || self.turned_in_machine(step, axis) {
                        self.turned_at.insert(axis.clone(), step.line);
                    }
                }
            }
        }
        let li = match line {
            Some(li) if record => li,
            _ => return,
        };
        if self.lines[li].edits.is_empty() || self.tracker.interp.tcp().is_some() {
            return;
        }
        let before = &step.before;
        let key = self.op_key(step.units.as_deref());
        let op = self.op_at(&key);
        let mut waiting: BTreeSet<String> = BTreeSet::new();
        for role in &self.roles {
            if !geom::affects(role, op) {
                continue;
            }
            for axis in self.rotary.turning(role.axis.as_deref().unwrap_or("")) {
                if path::position(before, &axis).is_none() && path::position(after, &axis).is_none()
                {
                    waiting.insert(axis);
                }
            }
        }
        if !waiting.is_empty() {
            self.pending_rotary.push((li, waiting));
        }
    }

    /// Whether the block turns the rotary `axis` to an angle in machine coordinates (Okuma
    /// `G15 H0`), which is not one of the program's.
    fn turned_in_machine(&self, step: &Step<'a>, axis: &str) -> bool {
        self.tracker.interp.machine_system().is_some()
            && step.moves.iter().any(|(moved, place)| {
                moved == axis
                    && step.tokens[*place]
                        .value
                        .as_ref()
                        .is_none_or(|value| !lex::decimal_of(value).is_zero())
            })
    }

    /// A rotary axis not written yet when a block moved, and that the program writes to
    /// anything but zero at any point, refuses the block (`settle_rotary`).
    fn settle_rotary(&mut self) {
        for (li, axes) in &self.pending_rotary {
            let later: Vec<String> = axes
                .iter()
                .filter(|a| self.turned_at.contains_key(*a))
                .cloned()
                .collect();
            let line = &mut self.lines[*li];
            if !later.is_empty() && !line.refusals.iter().any(|r| r.reason == "rotary-turned") {
                let written = quote(&line.text);
                line.refusals.push(Refusal::new(
                    line.number,
                    "rotary-turned",
                    &written,
                    &later.join(", "),
                ));
            }
        }
    }

    // -- the selection --------------------------------------------------------------

    /// A block in the selection that runs a cycle started or defined above it.
    fn selection_start(&mut self, li: usize, step: &Step<'a>) {
        if self.base_line <= 1 && !self.is_selection {
            return;
        }
        let running = match step.cycle.as_deref() {
            Some(running) if !running.is_empty() => running,
            _ => return,
        };
        let interp = &self.tracker.interp;
        let mut start: Option<i64> = None;
        if let Some(active) = interp.active_cycle_at().filter(|c| c.code == running) {
            start = Some(active.line);
        } else if let Some(defined) = interp.defined_cycle().filter(|c| c.code == running) {
            start = Some(defined.line);
        }
        if let Some(start) = start.filter(|start| *start < self.base_line) {
            let line = &mut self.lines[li];
            if !line.refusals.iter().any(|r| r.reason == "selection-inside") {
                let written = quote(&line.text);
                line.refusals.push(Refusal::new(
                    line.number,
                    "selection-inside",
                    &written,
                    &format!("{} (line {})", running, start),
                ));
            }
        }
    }

    fn step_entries(step: &Step<'a>) -> Vec<&'a Json> {
        step.entries.iter().map(|(e, _, _)| *e).collect()
    }

    /// The block runs a single pass (`pass_runs`).
    fn pass_runs(&self, step: &Step<'a>) -> bool {
        if !self.tracker.whole_pass(&Self::step_entries(step)) {
            return false;
        }
        step.tokens
            .iter()
            .any(|t| !matches!(t.kind, Kind::Whitespace | Kind::Comment))
    }

    /// v1.2.0 (NCR-3): the start of a selection (`check_outside`).
    fn check_outside(&mut self, li: usize, step: &Step<'a>) -> Result<(), String> {
        let entered = self.entered;
        if self.outside.is_none() {
            let unwritten = &step.unwritten;
            let outside: BTreeSet<String> = AXES
                .iter()
                .filter(|axis| {
                    !self.shift_of(axis).is_zero()
                        && self.tracker.pos.contains_key(axis)
                        && (entered || !unwritten.contains(**axis))
                })
                .map(|axis| axis.to_string())
                .collect();
            self.outside = Some(outside);
        }
        let outside_now = |run: &Run| run.outside.as_ref().is_some_and(|o| !o.is_empty());
        if self.pass_runs(step) {
            let written: BTreeSet<String> = self
                .roles
                .iter()
                .filter(|r| {
                    matches!(r.role, "point" | "cycle-position") && is_axis(r.axis.as_deref())
                })
                .filter_map(|r| r.axis.clone())
                .collect();
            let lengths: BTreeSet<String> = self.pass_lengths_axes(step).into_iter().collect();
            let taken: Vec<String> = AXES
                .iter()
                .filter(|axis| !self.shift_of(axis).is_zero() && lengths.contains(**axis))
                .filter(|axis| !written.contains(**axis) && !self.pass_axes.contains(**axis))
                .map(|axis| axis.to_string())
                .collect();
            self.pass_axes.extend(written);
            if outside_now(self) {
                self.refuse_start(
                    li,
                    "a single pass, which goes back to where the lines above left the tool",
                );
            } else if !taken.is_empty() && step.line >= self.base_line && self.base_line > 1 {
                self.refuse_start(
                    li,
                    &format!(
                        "a single pass that takes its {} from above the selection",
                        taken.concat()
                    ),
                );
            }
            return Ok(());
        }
        self.note_retract(li, step);
        if !outside_now(self) {
            return Ok(());
        }
        if self.moved_under.is_some() && geom::skip_mark(step) == self.moved_under {
            // It runs only when the `/` block that has moved the tool to a shifted point did.
            self.elsewhere.extend(geom::skipped_axes(step));
            return Ok(());
        }
        if let Some(outside) = self.outside.as_mut() {
            outside.retain(|axis| entered || !step.unwritten.contains(axis));
        }
        if !outside_now(self) {
            return Ok(());
        }
        if self.pair_calls.contains(&step.line) {
            self.refuse_start(li, CONTOUR_START);
            return Ok(());
        }
        let roles = &self.roles;
        let polar = step.polar.is_some() || roles.iter().any(|r| r.role.starts_with("polar"));
        let arc = step.arc.is_some()
            || step
                .events
                .iter()
                .any(|e| matches!(e, path::Event::Unknown(u) if u.kind == "arc"));
        let linear: Vec<WordRole<'a>> = roles
            .iter()
            .filter(|r| {
                matches!(r.role, "point" | "point-inc" | "cycle-position")
                    && is_axis(r.axis.as_deref())
            })
            .cloned()
            .collect();
        let cycle = step.cycle.as_deref().is_some_and(|c| !c.is_empty());
        if matches!(
            step.kind,
            "machine" | "data" | "pole" | "frame" | "unknown-code"
        ) || !(!linear.is_empty() || arc || polar || cycle)
        {
            return Ok(());
        }
        let absolute: BTreeSet<String> = linear
            .iter()
            .filter(|r| r.role != "point-inc")
            .filter_map(|r| r.axis.clone())
            .collect();
        let increments: BTreeSet<String> = linear
            .iter()
            .filter(|r| r.role == "point-inc")
            .filter_map(|r| r.axis.clone())
            .collect();
        let outside = self.outside.clone().unwrap_or_default();
        if arc {
            self.refuse_start(li, "an arc");
        } else if polar {
            self.refuse_start(li, "a polar move");
        } else if cycle && self.level_outside() {
            self.refuse_start(
                li,
                "a cycle that starts at the level the lines above left the tool at",
            );
        } else if increments.intersection(&outside).next().is_some() {
            self.refuse_start(li, "an incremental move");
        } else {
            let missing: BTreeSet<String> = outside.difference(&absolute).cloned().collect();
            if self.reopened && self.retracted.is_some() && missing.contains("Z") {
                self.refuse_retract(li);
            } else if !missing.is_empty()
                && (cycle || !self.add_missing(li, step, &linear, &missing)?)
            {
                let names: String = missing.iter().cloned().collect();
                self.refuse_start(li, &format!("a move without {}", names));
            }
        }
        if geom::may_not_run(step) {
            // Passed over, the block leaves the tool at the start that the run does not move.
            self.moved_under = geom::skip_mark(step);
            self.reopened = true;
            for axis in geom::skipped_axes(step) {
                self.elsewhere_from = geom::written_at(step);
                self.elsewhere.insert(axis);
            }
            return Ok(());
        }
        self.outside = Some(BTreeSet::new());
        self.reopened &= self.retracted.is_some();
        Ok(())
    }

    /// Behind a tool change or a retract the tool stands at a height that neither the program nor
    /// this run writes. Where the start of the selection counts again, no Z is added there; a
    /// block that needs one, because the tool may also stand elsewhere, is refused, and so is a
    /// distance in Z, which counts from that height.
    fn note_retract(&mut self, li: usize, step: &Step<'a>) {
        let writes = |role: &str| {
            let mut roles = self.roles.iter();
            roles.any(|r| r.role == role && r.axis.as_deref() == Some("Z"))
        };
        let (point, distance) = (writes("point"), writes("point-inc"));
        self.follow_retract(step, point);
        let starts = self.outside.as_ref().is_some_and(|out| out.contains("Z"));
        self.reopened |= starts && self.retracted.is_some();
        let Some(retract) = self.retracted.as_ref().filter(|_| self.reopened) else {
            return;
        };
        if retract.sure {
            self.elsewhere.remove("Z");
            if let Some(outside) = self.outside.as_mut() {
                outside.remove("Z");
            }
        }
        if distance {
            self.refuse_retract(li);
        }
    }

    /// Keeps the block that has taken Z away until one writes Z on every way.
    fn follow_retract(&mut self, step: &Step<'a>, writes: bool) {
        let mark = geom::skip_mark(step);
        let runs = !geom::may_not_run(step);
        if let Some(certain) = self.retracts(step) {
            self.retracted = Some(Retract {
                from: geom::written_at(step),
                sure: certain && runs,
                mark: mark.clone(),
            });
        }
        if self.retracted.is_none() {
            return;
        }
        let above = step.line < self.selected.0;
        let z = |read: &path::WordRead| read.axis == "Z" && read.incremental == Some(true);
        let distance = step.kind == "move" && step.reads.iter().any(z);
        // A cycle and a called program move Z themselves: the tool is not up there any longer.
        let cycle = step.cycle.as_deref().is_some_and(|cycle| !cycle.is_empty());
        if cycle || (self.retracts(step).is_none() && self.calls_program(step)) {
            if runs {
                self.retracted = None;
                return;
            }
            self.open_retract();
        } else if self.starts_unknown_cycle(step) || (above && distance) {
            self.open_retract();
        }
        let Some(retract) = self.retracted.as_mut().filter(|_| writes) else {
            return;
        };
        if runs || (mark.is_some() && mark == retract.mark) {
            self.retracted = None;
            self.reopened &= !runs;
        } else if step.line < self.selected.0 {
            // Passed over it leaves the tool up there, and else at a height the run does not move.
            retract.sure = false;
        }
    }

    /// The tool may stand up there or not.
    fn open_retract(&mut self) {
        if let Some(retract) = self.retracted.as_mut() {
            retract.sure = false;
        }
    }

    /// `M99` calls the cycle in force, and the lines above do not define one.
    fn starts_unknown_cycle(&self, step: &Step<'a>) -> bool {
        step.entries.iter().any(|(entry, _, _)| {
            let sets = &self.tracker.entries.of(entry).sets;
            matches!(sets.text("cycle"), Some("start" | "call" | "call-modal"))
        })
    }

    fn refuse_retract(&mut self, li: usize) {
        if let Some(retract) = self.retracted.take() {
            self.refuse_start(li, &format!("{RETRACT}{}", retract.from));
        }
    }

    /// Whether the block takes Z to a height the program does not write, although the positions of
    /// the program go on with the one before, and whether that is certain. It is for a tool change
    /// that is a motion (Brother `M6`, `G100`), a machine position without an axis word gEdit
    /// reads (`G30 P2`, Sinumerik `G74 Z1=0`), the Klartext retracts `M140` and `PLANE ... MB`
    /// or `MOVE` (certain with `MB MAX` only), and `CYCLE800` with a retraction in its first value (1 to 5). What another `M6`
    /// or a measurement (Haas `G37`) does with Z is up to the machine.
    fn retracts(&self, step: &Step<'a>) -> Option<bool> {
        path::position(&step.after, "Z")?;
        let word = |names: &[&str]| {
            let mut tokens = step.tokens.iter().filter(|t| t.kind != Kind::Comment);
            tokens.any(|t| names.contains(&&*t.text.trim().to_uppercase()))
        };
        let trigger = self.tracker.cp.patterns.tool_trigger.as_ref();
        let found = step.entries.iter().filter_map(|(entry, _, _)| {
            let code = text_or_empty(entry.get("code"));
            let chars: Vec<char> = code.chars().collect();
            if entry.get("group").as_str() == Some("tool") {
                return Some(false);
            }
            if modal::axis_words_of(entry) == Some("machine") {
                return Self::machine_z(step, entry);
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
    fn machine_z(step: &Step<'a>, entry: &Json) -> Option<bool> {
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
        let mut params = entry_params(Some(entry)).into_iter();
        if params.any(|p| p.get("address").as_str() == Some("Z")) {
            return Some(true);
        }
        let measures = ["G35", "G36", "G37", "G136"];
        measures
            .contains(&text_or_empty(entry.get("code")).as_str())
            .then_some(false)
    }

    /// v1.2.0 (D4): whether a cycle run now starts at a level the lines above left the tool at.
    fn level_outside(&self) -> bool {
        let outside = self.outside.clone().unwrap_or_default();
        if self.tracker.interp.plane() == "XY" {
            return outside.contains("Z");
        }
        !outside.is_empty()
    }

    /// The owner's decision of 2026-10-19: the first move of a selection that does not write a
    /// shifted axis gets that axis added, shifted (`add_missing`). Returns whether every
    /// missing axis was added; when one cannot be, none is.
    fn add_missing(
        &mut self,
        li: usize,
        step: &Step<'a>,
        linear: &[WordRole<'a>],
        missing: &BTreeSet<String>,
    ) -> Result<bool, String> {
        if linear.is_empty()
            || linear.iter().any(|r| r.role == "point-inc")
            || self.tracker.interp.distance() != "absolute"
        {
            return Ok(false);
        }
        if self.contour_lines.contains(&self.lines[li].number)
            || missing.iter().any(|axis| self.elsewhere.contains(axis))
        {
            return Ok(false);
        }
        let (before_event, after_event) = position_events(step);
        if before_event || after_event {
            return Ok(false);
        }
        let units = match step.units.as_deref() {
            Some(units @ ("mm" | "inch")) => units.to_string(),
            _ => self.tracker.interp.units().value.clone(),
        };
        if units != "mm" && units != "inch" {
            return Ok(false);
        }
        let key = self.op_key(Some(&units));
        let before = &step.before;
        let unsure = &step.unsure;
        let report = self.tracker.report_units.clone();
        let mut anchor: Vec<WordRole<'a>> = linear.to_vec();
        anchor.sort_by_key(|r| r.token.start);
        let mut edits: Vec<Edit> = Vec::new();
        let mut added: Vec<(String, String)> = Vec::new();
        let text: Vec<char> = self.lines[li].text.chars().collect();
        let mut axes: Vec<&String> = missing.iter().collect();
        axes.sort_by_key(|axis| axis_index(axis));
        for axis in axes {
            let value = match path::position(before, axis) {
                Some(value) if !unsure.contains(axis) && !self.diameter_words.contains(axis) => {
                    value.clone()
                }
                _ => return Ok(false),
            };
            let mut value = self.tracker.axes.geo(axis, &value);
            if report.as_deref() == Some("mm") && units == "inch" {
                value = value.div(&path::inch(), D28).unwrap_or(value);
            } else if report.as_deref() == Some("inch") && units == "mm" {
                value = value.mul(&path::inch(), D28);
            }
            if let Some(None) = self.last_word.get(axis) {
                return Ok(false);
            }
            let like = match self.last_word.get(axis) {
                Some(Some(token)) => WordRole::of(
                    token.clone(),
                    None,
                    "point",
                    Some(axis),
                    anchor[0].number_class.as_deref(),
                ),
                _ => anchor[0].clone(),
            };
            let shift = self
                .translate_at(&key)
                .shift
                .get(axis)
                .cloned()
                .ok_or_else(|| format!("KeyError: '{}'", axis))?;
            let target = value.add(&shift, D28);
            let written = match geom::write_added_in(
                axis,
                &like,
                &target,
                &self.tracker,
                geom::data_of(&self.tracker),
                &units,
                true,
                self.context,
            )? {
                Wrote::Refused(_) => return Ok(false),
                Wrote::Written(written) => written,
            };
            let place = axis_index(axis);
            let after: Vec<&WordRole<'a>> = anchor
                .iter()
                .filter(|r| {
                    r.axis
                        .as_deref()
                        .is_some_and(|a| AXES.contains(&a) && axis_index(a) < place)
                })
                .collect();
            let near = match after.last() {
                Some(role) => &role.token,
                None => &anchor[0].token,
            };
            let gap = if near.start > 0 {
                if space_at(&text, near.start - 1) {
                    " "
                } else {
                    ""
                }
            } else if near.end >= text.len() || space_at(&text, near.end) {
                " "
            } else {
                ""
            };
            if !after.is_empty() {
                edits.push((near.end, near.end, format!("{}{}", gap, written.text)));
            } else {
                edits.push((near.start, near.start, format!("{}{}", written.text, gap)));
            }
            added.push((axis.clone(), written.text));
        }
        for (axis, _) in &added {
            if let Some((line, here)) = self.passes_open.get(axis) {
                let open = (li, axis.clone(), *line, here.clone());
                self.added_open.push(open);
            }
            let known = AXES.iter().find(|known| *known == axis);
            self.added_at
                .extend(known.map(|axis| (self.lines[li].number, *axis)));
        }
        let line = &mut self.lines[li];
        line.axes.extend(added.iter().map(|(axis, _)| axis.clone()));
        line.edits.extend(edits);
        line.sideways = linear.iter().all(|r| r.axis.as_deref() == Some("Z"));
        line.added.extend(added);
        Ok(true)
    }

    /// The axes a single pass writes its end point on (`pass_lengths_axes`).
    fn pass_lengths_axes(&self, step: &Step<'a>) -> Vec<String> {
        let motion = self.tracker.pass_motion(&Self::step_entries(step));
        entry_params(motion)
            .iter()
            .map(|p| text_or_empty(p.get("address")).to_uppercase())
            .filter(|a| AXES.contains(&a.as_str()))
            .collect()
    }

    fn refuse_start(&mut self, li: usize, detail: &str) {
        let other = format!("{}{}", geom::OTHER_WAY, self.elsewhere_from);
        let own = detail == CONTOUR_START || detail.starts_with(RETRACT);
        let detail = if self.elsewhere.is_empty() || own {
            detail
        } else {
            &other
        };
        let line = &mut self.lines[li];
        if !line.refusals.iter().any(|r| r.reason == "selection-start") {
            let written = quote(&line.text);
            line.refusals.push(Refusal::new(
                line.number,
                "selection-start",
                &written,
                detail,
            ));
        }
        self.outside = Some(BTreeSet::new());
    }

    /// The selection ends inside a block, while a modal cycle started in it is in force, while
    /// a cycle defined in it can still be called below it, or while the single passes are in
    /// force and the run changed it (`selection_end`).
    fn selection_end(&mut self, last: Option<usize>, continued: bool) {
        let last = match last {
            Some(last) => last,
            None => return,
        };
        if continued {
            let line = &mut self.lines[last];
            let written = quote(&line.text);
            line.refusals.push(Refusal::new(
                line.number,
                "selection-inside",
                &written,
                "the block goes on below",
            ));
        }
        let tracker = &self.tracker;
        if tracker.whole_pass(&[]) && self.lines.iter().any(|l| !l.edits.is_empty()) {
            let motion = tracker.pass_motion(&[]);
            let code = modal::py_str(as_dict(motion.unwrap_or(&Json::Null)).get("code"));
            let line = &mut self.lines[last];
            let written = quote(&line.text);
            line.refusals.push(Refusal::new(
                line.number,
                "selection-inside",
                &written,
                &format!("{} is still in force at the end", code),
            ));
        }
        let interp = &self.tracker.interp;
        if let Some(active) = interp.active_cycle_at().cloned() {
            if let Some(target) = self.index_of(active.line) {
                let line = &mut self.lines[target];
                let written = quote(&line.text);
                line.refusals.push(Refusal::new(
                    active.line,
                    "selection-inside",
                    &written,
                    &format!("{} is still in force at the end", active.code),
                ));
                return;
            }
        }
        if let Some(defined) = self.tracker.interp.defined_cycle().cloned() {
            if let Some(target) = self.index_of(defined.line) {
                let block = self.lines[target].block;
                let changed = self
                    .lines
                    .iter()
                    .any(|l| l.number >= defined.line && l.block == block && !l.edits.is_empty());
                if changed {
                    let line = &mut self.lines[target];
                    let written = quote(&line.text);
                    line.refusals.push(Refusal::new(
                        defined.line,
                        "selection-inside",
                        &written,
                        &format!("{} can be called below the selection", defined.code),
                    ));
                }
            }
        }
    }
}

/// v1.2.0 (D4): whether `step` changes where the program's coordinates put the tool without a
/// move the tracker follows: (before its words, after them) (`position_events`).
fn position_events(step: &Step) -> (bool, bool) {
    let mut before = false;
    let mut after = false;
    let mut taken: BTreeSet<String> = BTreeSet::new();
    for (entry, _, _) in &step.entries {
        let group = entry.get("group").as_str();
        if group.is_some_and(|g| OFFSET_GROUPS.contains(&g)) {
            before = true;
        } else if group == Some("tool") {
            after = true;
        }
        for p in entry_params(Some(entry)) {
            taken.insert(text_or_empty(p.get("address")).to_uppercase());
        }
    }
    let words = &step.words;
    if OFFSET_WORDS
        .iter()
        .any(|a| words.contains_key(a) && !taken.contains(*a))
    {
        before = true;
    }
    if TOOL_WORDS
        .iter()
        .any(|a| words.contains_key(a) && !taken.contains(*a))
    {
        after = true;
    }
    (before, after)
}

/// Whether a move turns the rotary `axis` by an increment from a position not known
/// (`turned_blind`).
fn turned_blind(step: &Step, axis: &str) -> bool {
    if step.kind != "move" {
        return false;
    }
    for read in &step.reads {
        if read.axis != axis || read.incremental == Some(false) {
            continue;
        }
        let number = step.tokens[read.token].value.as_ref().map(lex::decimal_of);
        match number {
            Some(number) if number.is_zero() => {}
            _ => return true,
        }
    }
    false
}

/// v1.2.0 (T011, NC-18): an increment along a shifted axis from a level the program wrote is
/// not refused for `axis-unwritten` (`at_levels`).
fn at_levels(refusals: Vec<Refusal>, step: &Step, op: &Op) -> Vec<Refusal> {
    let levels = &step.levels;
    if levels.is_empty() {
        return refusals;
    }
    let kept: Vec<Refusal> = refusals
        .iter()
        .filter(|r| !(r.reason == "axis-unwritten" && levels.contains(&r.detail)))
        .cloned()
        .collect();
    if kept.len() == refusals.len() {
        return refusals;
    }
    let shift = match op {
        Op::Translate(translate) => &translate.shift,
        _ => return kept,
    };
    let before = &step.before;
    let unwritten = &step.unwritten;
    for (axis, amount) in shift.iter() {
        if amount.is_zero() || !before.contains_key(axis) {
            continue;
        }
        if unwritten.contains(axis)
            || (path::position(before, axis).is_none() && !levels.contains(axis))
        {
            return refusals;
        }
    }
    kept
}

/// The refusal a block is listed with: the first of the reasons that applies.
fn first_refusal(refusals: &[Refusal]) -> Result<&Refusal, String> {
    let mut best: Option<(usize, i64, &Refusal)> = None;
    for refusal in refusals {
        let key = (place_of(&refusal.reason)?, refusal.line);
        if best.is_none_or(|(place, line, _)| key < (place, line)) {
            best = Some((key.0, key.1, refusal));
        }
    }
    best.map(|(_, _, r)| r)
        .ok_or_else(|| "IndexError: list index out of range".to_string())
}

// ---------------------------------------------------------------------------
// Findings and the message
// ---------------------------------------------------------------------------

/// The findings of a run, at most [`MAX_FINDINGS`].
type Findings = run::Findings<Json>;

/// The text of a refusal translate words itself (NC-3, NCR-3), or `None` (`own_text`).
fn own_text(refusal: &Refusal) -> Option<String> {
    if refusal.reason == "contour-split" && refusal.detail == CONTOUR_BELOW {
        return Some(CONTOUR_BELOW_TEXT.to_string());
    }
    if let Some(from) = refusal.detail.strip_prefix(RETRACT) {
        return Some(format!(
            "behind {from} the tool can stand at a height in Z that is not in the program, and this block can start from there. Write Z as a position in this block"
        ));
    }
    if refusal.reason == "selection-start" && refusal.detail == CONTOUR_START {
        return Some(CONTOUR_START_TEXT.to_string());
    }
    if let Some(text) = geom::way_text(refusal) {
        return Some(text);
    }
    if let Some((_, text)) = RUN_REASONS.iter().find(|(r, _)| *r == refusal.reason) {
        return Some(text.to_string());
    }
    if refusal.reason != "cycle-position" {
        return None;
    }
    let parts: Vec<&str> = refusal.detail.split(':').collect();
    let axis = parts[parts.len() - 1];
    let others = AXES
        .iter()
        .filter(|a| **a != axis)
        .copied()
        .collect::<Vec<_>>()
        .join(" and ");
    if parts[0] == CALL_POSITION && parts.len() == 2 {
        return Some(call_position_text(axis, &others));
    }
    if parts[0] == CALLED_AT_POSITION && parts.len() == 4 {
        // `int(parts[2])`: the call's line, written by `settle_called_at`.
        let line: i64 = parts[2].trim().parse().ok()?;
        return Some(called_at_position_text(parts[1], line, axis, &others));
    }
    None
}

fn finding(line: i64, severity: &str, message: String, reason: &str) -> Json {
    let mut out = Obj::new();
    out.insert("line", Json::Int(line));
    out.insert("severity", Json::from(severity));
    out.insert("message", Json::Str(message));
    out.insert("reason", Json::from(reason));
    Json::Obj(out)
}

fn severity_of(item: &Json) -> u8 {
    severity_order(item.get("severity").as_str().unwrap_or(""))
}

/// A machine block whose code takes an intermediate point (`is_return`).
fn is_return(run: &Run, note: &Refusal) -> bool {
    if note.detail.is_empty() {
        return false;
    }
    let entry = run.tracker.interp.entry(&note.detail);
    // A parameter that selects a coordinate system (`G15 H0`) is no intermediate point.
    entry.is_some_and(|entry| run.tracker.entries.of(entry).machine_value.is_none())
        && !entry_params(entry).is_empty()
}

/// What [`collect`] counts: the refused blocks by first reason, the information rows, and the
/// number of refused blocks.
struct Counts {
    refused: HashMap<String, i64>,
    info: HashMap<String, i64>,
    blocks_refused: i64,
}

/// The findings in line order; the counts of the refusals and of the information rows.
fn collect(run: &Run, findings: &mut Findings) -> Result<Counts, String> {
    let mut rows: Vec<(i64, u8, Json)> = Vec::new();
    let mut refused: HashMap<String, i64> = HashMap::new();
    let mut info: HashMap<String, i64> = HashMap::new();
    let mut extra_words: Vec<(String, Vec<(i64, String)>)> = Vec::new();
    let mut by_block: BTreeMap<i64, Vec<Refusal>> = BTreeMap::new();
    for line in &run.lines {
        by_block
            .entry(line.block)
            .or_default()
            .extend(line.refusals.iter().cloned());
    }
    let refused_blocks: BTreeSet<i64> = by_block
        .iter()
        .filter(|(_, found)| !found.is_empty())
        .map(|(block, _)| *block)
        .collect();
    for block in &refused_blocks {
        let first = first_refusal(&by_block[block])?;
        *refused.entry(first.reason.clone()).or_insert(0) += 1;
        let mut item = if geom::reason_text(&first.reason).is_some() {
            geom::finding_of(first)?
        } else {
            finding(first.line, "error", String::new(), &first.reason)
        };
        if let Some(own) = own_text(first) {
            if let Json::Obj(obj) = &mut item {
                obj.insert("message", Json::Str(format!("{}: {}.", first.written, own)));
            }
        }
        rows.push((first.line, severity_of(&item), item));
    }
    let any_refused = !refused_blocks.is_empty();
    for line in &run.lines {
        if !refused_blocks.contains(&line.block) {
            for note in &line.notes {
                let mut key = note.reason.clone();
                if key == "machine-position" && is_return(run, note) {
                    key = "return".to_string();
                }
                *info.entry(key).or_insert(0) += 1;
                let mut note = note.clone();
                if note.reason == "word-left" && !note.detail.is_empty() {
                    note.written = quote(&note.detail);
                }
                let item = geom::finding_of(&note)?;
                rows.push((line.number, severity_of(&item), item));
            }
        }
        if !any_refused {
            for (name, word) in &line.extra {
                *info.entry("extra-axis".to_string()).or_insert(0) += 1;
                match extra_words.iter_mut().find(|(known, _)| known == name) {
                    Some((_, words)) => words.push((line.number, word.clone())),
                    None => extra_words.push((name.clone(), vec![(line.number, word.clone())])),
                }
            }
        }
        if !line.added.is_empty() && !any_refused {
            *info.entry("word-added".to_string()).or_insert(0) += line.added.len() as i64;
            let axes = line
                .added
                .iter()
                .map(|(axis, _)| axis.as_str())
                .collect::<Vec<_>>()
                .join(" and ");
            let words = line
                .added
                .iter()
                .map(|(_, text)| text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let message = format!("{} added: {}.", words, WORD_ADDED_TEXT.replace("{}", &axes));
            rows.push((
                line.number,
                severity_order("info"),
                finding(line.number, "info", message, "word-added"),
            ));
            if line.sideways {
                let start = run.plane_above.as_ref().and_then(|above| above.start());
                let (from, advice) = match start {
                    Some(start) => (start, "Start the selection at that line"),
                    None => (
                        "the program",
                        "Write the added word in a move of its own in front of this block",
                    ),
                };
                let message = format!(
                    "{}: this block wrote only Z. With {} added the tool goes sideways and along Z at the same time, from the point where {} leaves it. {} to keep the move straight along Z.",
                    quote(&line.text), words, from, advice
                );
                rows.push((
                    line.number,
                    severity_order("warning"),
                    finding(line.number, "warning", message, "sideways"),
                ));
            }
        }
    }
    if let (Some(geom::Behind::Takes(line, message)), false) = (&run.behind, any_refused) {
        rows.push((
            *line,
            severity_order("warning"),
            finding(*line, "warning", message.clone(), "move-behind"),
        ));
    }
    let changed = run.lines.iter().find(|line| !line.edits.is_empty());
    if let Some((line, message)) = run.starts_again.as_ref().filter(|_| !any_refused) {
        rows.push((
            *line,
            severity_order("warning"),
            finding(*line, "warning", message.clone(), "program-again"),
        ));
    }
    if let Some(first) = changed.filter(|_| !any_refused) {
        if let Some((code, line)) = run.unknown_code() {
            let message = geom::unknown_code_note(&code, line);
            rows.push((
                first.number,
                severity_order("warning"),
                finding(first.number, "warning", message, "unknown-code-note"),
            ));
        }
    }
    for (name, words) in &extra_words {
        let (first_line, first_word) = &words[0];
        let named: Vec<&str> = words
            .iter()
            .take(EXTRA_AXIS_NAMED)
            .map(|(_, word)| word.as_str())
            .collect();
        let rest = words.len() - named.len();
        let left = if rest > 0 {
            format!(
                "{} and {} more {}",
                named.join(", "),
                thousands(rest as i64),
                if rest == 1 { "word" } else { "words" }
            )
        } else if named.len() == 1 {
            named[0].to_string()
        } else {
            format!(
                "{} and {}",
                named[..named.len() - 1].join(", "),
                named[named.len() - 1]
            )
        };
        let pronoun = if words.len() == 1 { "it" } else { "them" };
        let message = format!(
            "{}: {}.",
            quote(first_word),
            extra_axis_text(name, &left, pronoun)
        );
        rows.push((
            *first_line,
            severity_order("info"),
            finding(*first_line, "info", message, "extra-axis"),
        ));
    }
    rows.sort_by_key(|row| (row.0, row.1));
    for (_, _, item) in rows {
        findings.push(item);
    }
    Ok(Counts {
        refused,
        info,
        blocks_refused: refused_blocks.len() as i64,
    })
}

/// `X1.25 Y-2 Z0.5`; `X1 (diameter) Z-2` on a turning program; `X0 Y0 Z0` for no shift.
fn shift_text(run: &Run) -> String {
    let mut parts = Vec::new();
    for axis in AXES {
        let value = run.shift_of(axis);
        if value.is_zero() {
            continue;
        }
        let mut text = format!("{}{}", axis, trim(&value));
        if axis == "X" {
            if let Some(reading) = &run.x_reading {
                text.push_str(&format!(" ({})", reading));
            }
        }
        parts.push(text);
    }
    if parts.is_empty() {
        "X0 Y0 Z0".to_string()
    } else {
        parts.join(" ")
    }
}

fn machine_note_of(machine: &Json, x_reading: Option<&str>) -> String {
    let x_reading = x_reading.map(|reading| format!("X is a {}", reading));
    run::machine_note(machine, &run::REFUSE_WORDS, x_reading.as_deref())
}

fn info_words(key: &str) -> (&'static str, &'static str) {
    INFO_TEXT
        .iter()
        .find(|(known, _, _)| *known == key)
        .map(|(_, one, many)| (*one, *many))
        .unwrap_or(("", ""))
}

fn info_sentence(info: &HashMap<String, i64>) -> Option<String> {
    let get = |key: &str| info.get(key).copied().unwrap_or(0);
    let blocks = get("return") + get("machine-position") + get("measured-position");
    let words = get("word-left") + get("cycle-r-left") + get("extra-axis");
    if blocks == 0 && words == 0 {
        return None;
    }
    let mut what = Vec::new();
    if blocks != 0 {
        what.push(count_text(blocks, "block", None));
    }
    if words != 0 {
        what.push(count_text(words, "word", None));
    }
    let parts: Vec<String> = [
        "return",
        "machine-position",
        "measured-position",
        "word-left",
        "cycle-r-left",
        "extra-axis",
    ]
    .iter()
    .filter(|key| get(key) != 0)
    .map(|key| {
        let (one, many) = info_words(key);
        count_text(get(key), one, Some(many))
    })
    .collect();
    Some(format!(
        "Left {} as written: {}.",
        what.join(" and "),
        parts.join(", ")
    ))
}

fn summary(run: &Run, findings: &Findings, counts: &Counts) -> String {
    let mut sentences: Vec<String> = Vec::new();
    if counts.blocks_refused != 0 {
        let mut order: Vec<&str> = geom::REASONS.iter().map(|(id, _, _)| *id).collect();
        order.extend(RUN_REASONS.iter().map(|(id, _)| *id));
        let parts: Vec<String> = order
            .iter()
            .filter_map(|reason| {
                let count = counts.refused.get(*reason).copied().unwrap_or(0);
                if count == 0 {
                    return None;
                }
                let (one, many) = REASON_TEXT
                    .iter()
                    .find(|(known, _, _)| known == reason)
                    .map(|(_, one, many)| (*one, *many))
                    .unwrap_or((reason, reason));
                Some(count_text(count, one, Some(many)))
            })
            .collect();
        sentences.push(format!(
            "Nothing was changed: {} cannot be moved by {}: {}.",
            count_text(counts.blocks_refused, "block", None),
            shift_text(run),
            parts.join(", ")
        ));
    } else {
        let words: i64 = run.lines.iter().map(|l| l.edits.len() as i64).sum();
        let blocks: BTreeSet<i64> = run
            .lines
            .iter()
            .filter(|l| !l.edits.is_empty())
            .map(|l| l.block)
            .collect();
        if words != 0 {
            let added = counts.info.get("word-added").copied().unwrap_or(0);
            let extra = if added != 0 {
                format!(", {}", count_text(added, WORD_ADDED.0, Some(WORD_ADDED.1)))
            } else {
                String::new()
            };
            sentences.push(format!(
                "Moved by {}: {} on {}{}.",
                shift_text(run),
                count_text(words, "word", None),
                count_text(blocks.len() as i64, "block", None),
                extra
            ));
        } else {
            sentences.push(format!("Moved by {}: no word changed.", shift_text(run)));
        }
        if let Some(left) = info_sentence(&counts.info) {
            sentences.push(left);
        }
        if counts.info.get("tcp-table").copied().unwrap_or(0) != 0 {
            sentences.push(tcp_sentence(run.tracker.profile));
        }
    }
    if let Some(left_out) = findings.left_out("findings") {
        sentences.push(left_out);
    }
    sentences.push(machine_note_of(&run.machine, run.x_reading.as_deref()));
    sentences.join(" ")
}

fn apply_edits(lines: &[String], run: &Run) -> Vec<String> {
    let mut out = lines.to_vec();
    for line in &run.lines {
        if line.edits.is_empty() {
            continue;
        }
        out[line.index] = run::splice(&line.text, &line.edits);
    }
    out
}

// ---------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------

/// The command's name in an error on stderr.
pub const SCRIPT: &str = "Translate";

/// Runs the command over `lines` with the script context `context`.
pub fn run(context: &Json, lines: &[String]) -> Outcome {
    let setup = match run::prepare(SCRIPT, context, lines, |values, profile, _| {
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
    let scope = &setup.scope;
    let base_line = scope.first;
    let mut run = Run::new(context, &setup.cp, Rc::clone(&setup.codes), &setup.params);
    let note = machine_note_of(&run.machine, run.x_reading.as_deref());
    if setup.codes.is_empty() {
        let message = format!(
            "Nothing was changed: this run had no code database, so it cannot tell a machine position, a frame or a cycle from a move. {}",
            note
        );
        let finding = finding(
            base_line,
            "error",
            "This run had no code database for this control; nothing was moved.".to_string(),
            "no-database",
        );
        return Ok(script::envelope(
            &setup.text(),
            Some(&message),
            Some(&[finding]),
        ));
    }
    if scope.unprimed() {
        return Ok(run::unprimed_envelope(
            &setup.text(),
            base_line,
            SCRIPT,
            &note,
            "the distance mode, the units, a frame and a cycle",
            "moved",
        ));
    }
    if let Some(refused) = setup.unclosed_refusal(&note) {
        return Ok(refused);
    }
    run.is_selection = scope.selection;
    let following = run::following_lines(context);
    let program = run::whole_program(context, scope, setup.lines, following.as_deref());
    run.in_force = InForce::read(&setup.cp, &setup.codes, &program.lines, program.first);
    if scope.selection {
        run.in_force
            .read_keywords(context, &setup.cp, &setup.codes, &program.lines);
    }
    run.tracker.enters = std::mem::take(&mut run.in_force.enters);
    run.selected = (base_line, base_line + setup.lines.len() as i64 - 1);
    run.sent_below = following.unwrap_or_default();
    run.walk(
        &scope.preceding,
        setup.lines,
        base_line,
        setup.known_below().as_deref(),
    )?;
    let mut findings = Findings::new(MAX_FINDINGS);
    let counts = collect(&run, &mut findings)?;
    let out = if counts.blocks_refused != 0 {
        setup.lines.to_vec()
    } else {
        apply_edits(setup.lines, &run)
    };
    let payload = script::envelope(
        &out.join("\n"),
        Some(&summary(&run, &findings, &counts)),
        Some(&findings.items),
    );
    Ok(run::say_open_ahead(
        setup.unclosed_data(),
        setup.lines,
        payload,
    ))
}
