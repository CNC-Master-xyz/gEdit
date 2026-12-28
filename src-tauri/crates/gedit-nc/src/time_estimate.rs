//! The port of `time_estimate.py` (Statistics and Time, plan §5 P4b, P4.9; AD-47).
//!
//! Walks the program once with the path tracker ([`crate::path`]) and adds up, per tool (per
//! channel where the program has channels, as the tool list does) and in total: the feed
//! length, the rapid length, the tool changes, and the feed, rapid, dwell, tool-change and total
//! times. Whether a move is a rapid or a feed move, what a dwell is, which feed unit is in force
//! and where a program calls a subprogram comes from the code database and the modal
//! interpreter; a drilling cycle with a schema is timed through [`cycles::holes_of`], the very
//! moves the expansion would write. The output is a new document: the table, or the CSV, with
//! the message and the findings in the envelope.
//!
//! Every number is computed the way the script computes it: `Decimal` in Python's default
//! context where the script uses `Decimal`, `f64` in the same order of operations where it uses
//! floats (constant surface speed, arcs), and `Decimal(repr(x))` where a float becomes a
//! decimal. `math.hypot` is CPython's own algorithm (`py_hypot`), not the C library's.

#![allow(clippy::too_many_arguments)]

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::rc::Rc;

use crate::brother_blocks;
use crate::code_entry::{self, CodeEntries, Sets};
use crate::cycles::{self, CycleRefusal, Hole, HoleMove, PeckValues};
use crate::data_entry;
use crate::decimal::{Context, Decimal, Rounding};
use crate::geom;
use crate::json::{float_repr, py_repr, Json, Obj};
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::machine;
use crate::modal::{self, py_str};
use crate::path::{self, position, Arc, Event, OrdMap, PathTracker, Positions, Step, WordRead};
use crate::re::{Flags, Regex};
use crate::run::{self, as_dict, Findings, Group, OUTSIDE_NAME};
use crate::script::{self, Outcome};
use crate::spindles::Spindles;
use crate::word_marks::{stored_feed, stored_feed_max};

/// The script's name in an error on stderr.
const SCRIPT: &str = "Statistics and Time";

const D28: Context = Context::DEFAULT;

static NULL: Json = Json::Null;

/// The form's labels, for its errors.
fn param_label(key: &str) -> &'static str {
    match key {
        "peckRetract" => "High-speed peck retract (G73)",
        "peckClearance" => "Deep peck clearance (G83)",
        "motionUnits" => "Units of the rates",
        "rapidKind" => "Rapid moves",
        "maxFeed" => "Top cutting feed",
        "toolChange" => "Tool-change time",
        _ => "Output",
    }
}

/// The rapid rate fields, by the axis they are for (plan §6.4 rule 6).
const RAPID_FIELDS: [(&str, &str); 6] = [
    ("X", "rapidX"),
    ("Y", "rapidY"),
    ("Z", "rapidZ"),
    ("A", "rapidA"),
    ("B", "rapidB"),
    ("C", "rapidC"),
];

/// What is not estimated: id, one, several, in the order the message counts them. The why of
/// each is [`kind_why`].
const KINDS: [(&str, &str, &str); 14] = [
    ("multi-pass", "multi-pass cycle", "multi-pass cycles"),
    ("thread", "thread", "threads"),
    ("contour", "free contour block", "free contour blocks"),
    (
        "pattern",
        "cycle called on a pattern",
        "cycles called on a pattern",
    ),
    ("lap", "LAP block", "LAP blocks"),
    ("per-tooth", "feed per tooth", "feeds per tooth"),
    (
        "call",
        "subprogram call, jump or loop",
        "subprogram calls, jumps or loops",
    ),
    (
        "rotary-rate",
        "move of a rotary axis",
        "moves of a rotary axis",
    ),
    ("cycle", "cycle", "cycles"),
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
        "position-unknown",
        "move whose start or end is not known",
        "moves whose start or end is not known",
    ),
    (
        "feed-unknown",
        "move whose feed cannot be read",
        "moves whose feed cannot be read",
    ),
    (
        "dwell-unknown",
        "dwell whose time cannot be read",
        "dwells whose time cannot be read",
    ),
];

/// Why a kind of block is not estimated (the third member of `KINDS` in the script).
fn kind_why(kind: &str) -> &'static str {
    match kind {
        "multi-pass" => "the control works out the passes of this cycle from its data",
        "thread" => "a thread move or pass is not timed",
        "contour" => "a free contour (FK): its points depend on the elements around it",
        "pattern" => "the cycle runs at points kept in a pattern or a point table",
        "lap" => "the control works out the passes of a LAP cycle from its contour",
        "per-tooth" => {
            "a feed per tooth needs the tooth count of the tool, which the program does not give"
        }
        "call" => {
            "a subprogram call, a jump or a loop: gEdit counts each block once and does not follow it"
        }
        "rotary-rate" => "the rate of the rotary axis is not known",
        "cycle" => "the cycle is not timed",
        "peck-retract-missing" | "peck-clearance-missing" => {
            cycles::reason_text(kind).unwrap_or("")
        }
        "position-unknown" => "where the move starts or ends is not known",
        "feed-unknown" => "the feed of this move cannot be read",
        _ => "the time of this dwell cannot be read",
    }
}

fn kind_order(kind: &str) -> usize {
    KINDS
        .iter()
        .position(|(id, _, _)| *id == kind)
        .unwrap_or(999)
}

/// The plain line of plan §6.4 rule 6.
const LOWER_BOUND: &str = "The estimate is a lower bound: it counts 100 % feed and rapid override, no acceleration, no time to read a block and no look-ahead.";

/// At most this many findings; the rest are counted in the message.
const MAX_FINDINGS: usize = 1000;
/// At most this many line numbers per kind in a table cell.
const MAX_LINES_SHOWN: usize = 20;

/// A row before the program's first tool.
const NO_TOOL: &str = "No tool";
const TOTAL: &str = "Total";

/// The milling profiles whose `S` is in 1/min until the program writes the code for constant
/// cutting speed. Okuma machining centre: `G95` gives the feed for one turn of the spindle and the
/// feed per minute is that times the speed in 1/min; `G96` and `G97` are coordinate-system codes
/// there (OSP-P200M programming manual MG33-018-R11, p. 16, 35, 36 and 274), and only `G196`
/// switches to a cutting speed (p. 276).
const RPM_UNTIL_WRITTEN: [&str; 1] = ["okuma-osp-mill"];

/// The tool axis of the drilling plane (`_nc_path.PLANE_NORMAL["XY"]`).
const TOOL_AXIS: &str = "Z";

// ---------------------------------------------------------------------------
// Decimal arithmetic in Python's default context
// ---------------------------------------------------------------------------

fn int(value: i64) -> Decimal {
    Decimal::from_int(value)
}

fn zero() -> Decimal {
    Decimal::zero()
}

fn sixty() -> Decimal {
    int(60)
}

fn inch() -> Decimal {
    path::inch()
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

/// `a / b`; every divisor of the script is checked above zero before it divides.
fn div(a: &Decimal, b: &Decimal) -> Decimal {
    a.div(b, D28).unwrap_or_else(Decimal::zero)
}

/// `abs(value)` in the default context.
fn abs28(value: &Decimal) -> Decimal {
    value.abs().mul(&int(1), D28)
}

/// `-value` in the default context, for a value that is not zero.
fn neg28(value: &Decimal) -> Decimal {
    value.neg().mul(&int(1), D28)
}

/// `sum((d * d for d in values), Decimal(0))`.
fn sum_of_squares<'d>(values: impl Iterator<Item = &'d Decimal>) -> Decimal {
    values.fold(zero(), |total, d| add(&total, &mul(d, d)))
}

/// `_number`: a written number (a word's value text) as its exact value, or `None`.
fn number_text(text: &str) -> Option<Decimal> {
    lex::parse_number(lex::py_strip(text)).map(|literal| lex::decimal_of(&literal))
}

/// `int(value)` of a whole number, written out (`%d`).
fn int_text(value: &Decimal) -> String {
    value
        .normalize(Context::new(1000, Rounding::HalfEven))
        .to_plain()
}

fn sets_of<'a: 'e, 'e>(entries: &CodeEntries<'a>, entry: &'e Json) -> Sets<'e> {
    entries.of(entry).sets
}

// ---------------------------------------------------------------------------
// Floats as CPython computes them
// ---------------------------------------------------------------------------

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

/// Python's `min(a, b)`: `a` unless `b` is smaller.
fn py_min(a: f64, b: f64) -> f64 {
    if b < a {
        b
    } else {
        a
    }
}

/// Python's `max(a, b)`: `a` unless `b` is larger.
fn py_max(a: f64, b: f64) -> f64 {
    if b > a {
        b
    } else {
        a
    }
}

/// `2 ** exp` for an exponent a double can hold (subnormals included).
fn power_of_two(exp: i64) -> f64 {
    if exp >= -1022 {
        f64::from_bits(((exp + 1023) as u64) << 52)
    } else {
        f64::from_bits(1u64 << (exp + 1074))
    }
}

/// The exponent `frexp` answers for a finite positive double: `x = m * 2**e`, `0.5 <= m < 1`.
fn frexp_exp(x: f64) -> i64 {
    let biased = ((x.to_bits() >> 52) & 0x7ff) as i64;
    if biased == 0 {
        // Subnormal: scale it into the normal range first.
        return frexp_exp(x * power_of_two(54)) - 54;
    }
    biased - 1022
}

/// `(x * y, the rounding error of it)`, exact (Dekker; CPython's `dl_mul`).
fn dl_mul(x: f64, y: f64) -> (f64, f64) {
    let z = x * y;
    (z, x.mul_add(y, -z))
}

/// `(a + b, the rounding error of it)` for `|a| >= |b|` (CPython's `dl_fast_sum`).
fn dl_fast_sum(a: f64, b: f64) -> (f64, f64) {
    let x = a + b;
    (x, (a - x) + b)
}

/// CPython's `math.hypot(x, y)` (`vector_norm`), which is not the C library's `hypot`.
fn py_hypot(x: f64, y: f64) -> f64 {
    let coordinates = [x.abs(), y.abs()];
    let found_nan = coordinates.iter().any(|c| c.is_nan());
    let mut max = 0.0f64;
    for c in coordinates {
        if c > max {
            max = c;
        }
    }
    vector_norm(coordinates, max, found_nan)
}

fn vector_norm(vec: [f64; 2], max: f64, found_nan: bool) -> f64 {
    if max.is_infinite() {
        return max;
    }
    if found_nan {
        return f64::NAN;
    }
    if max == 0.0 {
        return max;
    }
    let max_e = frexp_exp(max);
    if max_e < -1023 {
        let min = f64::MIN_POSITIVE;
        return min * vector_norm([vec[0] / min, vec[1] / min], max / min, found_nan);
    }
    let scale = power_of_two(-max_e);
    let (mut csum, mut frac1, mut frac2) = (1.0f64, 0.0f64, 0.0f64);
    for x in vec {
        let x = x * scale;
        let (hi, lo) = dl_mul(x, x);
        let (sum, rest) = dl_fast_sum(csum, hi);
        csum = sum;
        frac1 += lo;
        frac2 += rest;
    }
    let mut h = (csum - 1.0 + (frac1 + frac2)).sqrt();
    let (hi, lo) = dl_mul(-h, h);
    let (sum, rest) = dl_fast_sum(csum, hi);
    csum = sum;
    frac1 += lo;
    frac2 += rest;
    let x = csum - 1.0 + (frac1 + frac2);
    h += x / (2.0 * h);
    h / scale
}

/// `math.degrees(x)`.
fn degrees(x: f64) -> f64 {
    x * (180.0 / PI)
}

/// `math.radians(x)`.
fn radians(x: f64) -> f64 {
    x * (PI / 180.0)
}

// ---------------------------------------------------------------------------
// The form
// ---------------------------------------------------------------------------

/// The run's form, checked (plan §6.4 rule 6).
struct Params {
    pecks: PeckValues,
    units: Option<String>,
    /// Axis -> rate, in the order of [`RAPID_FIELDS`].
    rapid: OrdMap<Decimal>,
    rapid_kind: Option<String>,
    max_feed: Option<Decimal>,
    tool_change: Option<Decimal>,
    format: String,
}

fn empty_value(raw: &Json) -> bool {
    raw.is_null() || raw.as_str() == Some("")
}

fn form_number(
    values: &Json,
    key: &str,
    label: &str,
    positive: bool,
) -> Result<Option<Decimal>, String> {
    let raw = values.get(key);
    if empty_value(raw) {
        return Ok(None);
    }
    let found = match run::decimal_value(raw) {
        Some(found) => found,
        None => return Err(format!("{}: {} is not a number.", label, py_repr(raw))),
    };
    if positive && found <= zero() {
        return Err(format!(
            "{}: a value above 0 is needed, not {}.",
            label,
            run::trim(&found)
        ));
    }
    if found < zero() {
        return Err(format!(
            "{}: a value of 0 or more is needed, not {}.",
            label,
            run::trim(&found)
        ));
    }
    Ok(Some(found))
}

fn form_choice(
    values: &Json,
    key: &str,
    allowed: &[&str],
    default: Option<&str>,
) -> Result<Option<String>, String> {
    let raw = values.get(key);
    if empty_value(raw) {
        return Ok(default.map(str::to_string));
    }
    match raw.as_str() {
        Some(text) if allowed.contains(&text) => Ok(Some(text.to_string())),
        _ => Err(format!(
            "{}: {} is not one of {}.",
            param_label(key),
            py_repr(raw),
            allowed.join(", ")
        )),
    }
}

impl Params {
    fn new(values: &Json) -> Result<Params, String> {
        let pecks = PeckValues {
            retract: form_number(values, "peckRetract", param_label("peckRetract"), false)?,
            clearance: form_number(values, "peckClearance", param_label("peckClearance"), false)?,
        };
        let units = form_choice(values, "motionUnits", &["mm", "inch"], None)?;
        let mut rapid = OrdMap::new();
        for (axis, key) in RAPID_FIELDS {
            if let Some(found) = form_number(values, key, &format!("Rapid rate {}", axis), true)? {
                rapid.insert(axis, found);
            }
        }
        let rapid_kind = form_choice(values, "rapidKind", &["straight", "per-axis"], None)?;
        let max_feed = form_number(values, "maxFeed", param_label("maxFeed"), true)?;
        let tool_change = form_number(values, "toolChange", param_label("toolChange"), false)?;
        let format = form_choice(values, "format", &["table", "csv"], Some("table"))?
            .unwrap_or_else(|| "table".to_string());
        Ok(Params {
            pecks,
            units,
            rapid,
            rapid_kind,
            max_feed,
            tool_change,
            format,
        })
    }
}

// ---------------------------------------------------------------------------
// What a row adds up
// ---------------------------------------------------------------------------

/// The sums of one row (a tool, a channel's total), or of one block before it is added.
#[derive(Clone, Debug)]
struct Totals {
    feed_len: Decimal,
    rapid_len: Decimal,
    feed_s: Decimal,
    rapid_s: Decimal,
    dwell_s: Decimal,
    changes: i64,
    /// A rapid whose rate is not in the form: the rapid time is "not set".
    rapid_unset: bool,
    /// A tool change without the tool-change time.
    change_unset: bool,
    /// Not estimated: kind -> the lines, in order.
    skipped: Vec<(&'static str, Vec<i64>)>,
    clamped: i64,
}

impl Totals {
    fn new() -> Totals {
        Totals {
            feed_len: zero(),
            rapid_len: zero(),
            feed_s: zero(),
            rapid_s: zero(),
            dwell_s: zero(),
            changes: 0,
            rapid_unset: false,
            change_unset: false,
            skipped: Vec::new(),
            clamped: 0,
        }
    }

    fn skipped_lines(&mut self, kind: &'static str) -> &mut Vec<i64> {
        let at = match self.skipped.iter().position(|(known, _)| *known == kind) {
            Some(at) => at,
            None => {
                self.skipped.push((kind, Vec::new()));
                self.skipped.len() - 1
            }
        };
        &mut self.skipped[at].1
    }

    fn skipped_of(&self, kind: &str) -> Option<&Vec<i64>> {
        self.skipped
            .iter()
            .find(|(known, _)| *known == kind)
            .map(|(_, lines)| lines)
    }

    fn add(&mut self, other: &Totals) {
        self.feed_len = add(&self.feed_len, &other.feed_len);
        self.rapid_len = add(&self.rapid_len, &other.rapid_len);
        self.feed_s = add(&self.feed_s, &other.feed_s);
        self.rapid_s = add(&self.rapid_s, &other.rapid_s);
        self.dwell_s = add(&self.dwell_s, &other.dwell_s);
        self.changes += other.changes;
        self.rapid_unset = self.rapid_unset || other.rapid_unset;
        self.change_unset = self.change_unset || other.change_unset;
        for (kind, lines) in &other.skipped {
            self.skipped_lines(kind).extend(lines.iter().copied());
        }
        self.clamped += other.clamped;
    }

    fn skipped_count(&self) -> usize {
        self.skipped.iter().map(|(_, lines)| lines.len()).sum()
    }
}

/// A block that is not estimated: its kind (`KINDS`) and what it concerns.
#[derive(Clone, Debug)]
struct Skip {
    kind: &'static str,
    detail: String,
}

/// Why a block's work stops: a [`Skip`], or what is a traceback in Python.
#[derive(Debug)]
enum Halt {
    Skip(Skip),
    Fail(String),
}

type R<T> = Result<T, Halt>;

fn skip<T>(kind: &'static str, detail: impl Into<String>) -> R<T> {
    Err(Halt::Skip(Skip {
        kind,
        detail: detail.into(),
    }))
}

/// `Decimal(repr(value))`.
fn dec_f(value: f64) -> R<Decimal> {
    Decimal::parse(&float_repr(value))
        .ok_or_else(|| Halt::Fail(format!("a time of {} cannot be counted", float_repr(value))))
}

/// How a feed move is timed.
#[derive(Clone, Debug)]
enum Feed {
    /// Per minute, in the report units.
    Rate(Decimal),
    /// The feed per revolution, under constant surface speed.
    Css(Decimal),
    /// F of 1 / F minutes.
    Inverse(Decimal),
    /// A travel time of so many seconds.
    Seconds(Decimal),
}

/// One finding of the run.
#[derive(Clone, Debug)]
struct Finding {
    line: i64,
    severity: &'static str,
    message: String,
    reason: &'static str,
}

impl Finding {
    fn json(&self) -> Json {
        let mut obj = Obj::new();
        obj.insert("line", Json::Int(self.line));
        obj.insert("severity", Json::from(self.severity));
        obj.insert("message", Json::from(self.message.as_str()));
        obj.insert("reason", Json::from(self.reason));
        Json::Obj(obj)
    }
}

/// `seconds_text`: seconds to 0.1 s, as the CSV writes them (`75.3`).
fn seconds_text(value: &Decimal) -> Result<String, String> {
    value
        .quantize(-1, Rounding::HalfUp, D28)
        .map(|q| q.to_python_string())
        .ok_or_else(|| "a time is too large to be written".to_string())
}

/// `clock_text`: seconds as the table shows them: `1:15.3`, `1:02:03.4` past an hour.
fn clock_text(value: &Decimal) -> Result<String, String> {
    let tenths = mul(value, &int(10))
        .quantize(0, Rounding::HalfUp, D28)
        .and_then(|q| q.to_i64())
        .ok_or_else(|| "a time is too large to be written".to_string())?;
    let (whole, tenth) = (tenths.div_euclid(10), tenths.rem_euclid(10));
    let (minutes, seconds) = (whole.div_euclid(60), whole.rem_euclid(60));
    let (hours, minutes) = (minutes.div_euclid(60), minutes.rem_euclid(60));
    if hours != 0 {
        return Ok(format!("{}:{:02}:{:02}.{}", hours, minutes, seconds, tenth));
    }
    Ok(format!("{}:{:02}.{}", minutes, seconds, tenth))
}

/// `length_text`: a length to 0.01 mm (0.001 in).
fn length_text(value: &Decimal, inch: bool) -> Result<String, String> {
    value
        .quantize(if inch { -3 } else { -2 }, Rounding::HalfUp, D28)
        .map(|q| q.to_python_string())
        .ok_or_else(|| "a length is too large to be written".to_string())
}

/// `lines_text`: `12, 14-16, 20`, at most [`MAX_LINES_SHOWN`] numbers.
fn lines_text(lines: &[i64]) -> String {
    let unique: BTreeSet<i64> = lines.iter().copied().collect();
    let mut runs: Vec<(i64, i64)> = Vec::new();
    for number in unique {
        match runs.last_mut() {
            Some(last) if number == last.1 + 1 => last.1 = number,
            _ => runs.push((number, number)),
        }
    }
    let mut parts: Vec<String> = Vec::new();
    let mut shown = 0usize;
    for (first, last) in runs {
        if shown >= MAX_LINES_SHOWN {
            parts.push("…".to_string());
            break;
        }
        if first == last {
            parts.push(first.to_string());
            shown += 1;
        } else {
            parts.push(format!("{}-{}", first, last));
            shown += 2;
        }
    }
    parts.join(", ")
}

// ---------------------------------------------------------------------------
// The walk
// ---------------------------------------------------------------------------

/// One walk over the lines of one channel (or of the whole input) with the path tracker.
struct Walk<'a, 'p> {
    context: &'a Json,
    cp: &'a CompiledProfile,
    params: &'p Params,
    channel: Option<String>,
    tracker: PathTracker<'a>,
    profile: &'a Json,
    feed_address: String,
    /// The highest number of a feed stored on the machine (Okuma `F1` to `F9`); 0: none.
    stored_feed_max: i64,
    rapid_word: Option<String>,
    lathe: bool,
    /// The axis whose distance from the turning centre sets the speed under constant surface
    /// speed.
    radial: Option<&'static str>,
    drop_zeros: bool,
    collapse: bool,
    /// The groups of the Okuma LAP: a code of a group that holds a `contour` code.
    contour_groups: BTreeSet<String>,
    in_contour: bool,
    limits: Option<&'a Json>,
    /// The rows by tool label, in order of first use.
    rows: Vec<(String, Totals)>,
    current: String,
    /// Where the tool stands where the tracker no longer follows it: after a drilling cycle.
    held: OrdMap<Decimal>,
    called: Option<String>,
    /// The contour of a roughing cycle: (ns, nf) while ns is still ahead.
    contour_ahead: Option<(Decimal, Decimal)>,
    contour_end: Option<Decimal>,
    /// The axes whose position is not known after such a contour, until a block writes them.
    lost: BTreeSet<String>,
    findings: Vec<Finding>,
    /// No machine is chosen.
    no_machine: bool,
    /// The first feed read in units that are assumed.
    assumed_feed: Option<run::AssumedFeed>,
    /// The first line each missing form value was needed on.
    missing: OrdMap<i64>,
    rapid_read_straight: Option<i64>,
    dwell_increment: Option<(Option<Decimal>, String)>,
    report_units: String,
    /// The program is for the control of [`brother_blocks`].
    brother: bool,
    /// `S` is in 1/min until the program says otherwise ([`RPM_UNTIL_WRITTEN`]).
    rpm_until_written: bool,
    /// There, why the number of the last `S` is no speed in 1/min; it holds until an `S` that is.
    no_speed: Option<&'static str>,
    /// Which spindle the speed belongs to; `None` where the database knows one spindle only.
    spindles: Option<Spindles>,
}

fn entries_of<'a>(step: &Step<'a>) -> Vec<&'a Json> {
    step.entries.iter().map(|(entry, _, _)| *entry).collect()
}

/// `getattr(step, "cycle", None)` as a truth value.
fn runs_cycle(step: &Step) -> bool {
    step.cycle.as_deref().is_some_and(|code| !code.is_empty())
}

impl<'a, 'p> Walk<'a, 'p> {
    fn new(
        context: &'a Json,
        cp: &'a CompiledProfile,
        entries: Rc<CodeEntries<'a>>,
        params: &'p Params,
        channel: Option<String>,
    ) -> Walk<'a, 'p> {
        let tracker = PathTracker::with_entries(context, cp, entries, false, false);
        let profile = tracker.profile;
        let addresses = as_dict(profile.get("addresses"));
        let feed = addresses.get("feed");
        let feed_address = if feed.truthy() {
            py_str(feed)
        } else {
            "F".to_string()
        }
        .to_uppercase();
        let rapid_word = match addresses.get("rapid").as_str() {
            Some(rapid) if !rapid.is_empty() => Some(lex::normalize_code(rapid)),
            _ => None,
        };
        let lathe = modal::machine_type_of(profile) == "lathe";
        let radial = if lathe && tracker.axes.known.contains("X") {
            Some("X")
        } else {
            None
        };
        let tool_list = as_dict(profile.get("toolList"));
        let contour_groups = tracker
            .codes
            .iter()
            .filter(|e| e.as_obj().is_some() && !e.get("contour").is_null())
            .filter_map(|e| e.get("group").as_str().map(str::to_string))
            .collect();
        Walk {
            context,
            cp,
            params,
            channel,
            profile,
            feed_address,
            stored_feed_max: stored_feed_max(profile),
            rapid_word,
            lathe,
            radial,
            drop_zeros: tool_list.get("dropLeadingZeros").is_true(),
            collapse: tool_list.get("collapseOffsetDigits").is_true(),
            contour_groups,
            in_contour: false,
            limits: cycles::machine_limits(context),
            rows: Vec::new(),
            current: NO_TOOL.to_string(),
            held: OrdMap::new(),
            called: None,
            contour_ahead: None,
            contour_end: None,
            lost: BTreeSet::new(),
            findings: Vec::new(),
            no_machine: machine::machine_params(context).get("id").is_null(),
            assumed_feed: None,
            missing: OrdMap::new(),
            rapid_read_straight: None,
            dwell_increment: None,
            report_units: "mm".to_string(),
            brother: brother_blocks::applies(profile),
            rpm_until_written: profile
                .get("id")
                .as_str()
                .is_some_and(|id| RPM_UNTIL_WRITTEN.contains(&id)),
            no_speed: None,
            spindles: Spindles::of(tracker.codes),
            tracker,
        }
    }

    fn set_missing(&mut self, key: &str, line: i64) {
        if !self.missing.contains_key(key) {
            self.missing.insert(key, line);
        }
    }

    // -- lines ------------------------------------------------------------------

    /// The line without the words the control does not move by ([`brother_blocks`]).
    fn as_run<'t>(&self, text: &'t str, state: Option<LineState>) -> Cow<'t, str> {
        if self.brother {
            brother_blocks::without_call_axes(text, self.cp, state)
        } else {
            Cow::Borrowed(text)
        }
    }

    fn walk(
        &mut self,
        preceding: &[impl AsRef<str>],
        lines: &[impl AsRef<str>],
        numbers: &[i64],
    ) -> Result<(), String> {
        let mut state: Option<LineState> = None;
        let first = numbers.first().copied().unwrap_or(1) - preceding.len() as i64;
        for (offset, text) in preceding.iter().enumerate() {
            let text = text.as_ref();
            let run = self.as_run(text, state);
            let (next, step) = self.tracker.line(&run, first + offset as i64, state, false);
            state = Some(next);
            let pecks = self.pecks_for(&step);
            let (holes, refusals) =
                cycles::holes_of(&step, &mut self.tracker, &pecks, self.context);
            self.read_spindles(&step);
            self.observe(&step, step.line, false);
            let ran = runs_cycle(&step) || !refusals.is_empty();
            self.update_held(&step, &holes, ran, !refusals.is_empty());
        }
        for (text, &number) in lines.iter().zip(numbers) {
            let text = text.as_ref();
            let run = self.as_run(text, state);
            let (next, step) = self.tracker.line(&run, number, state, true);
            state = Some(next);
            let pecks = self.pecks_for(&step);
            let (holes, refusals) =
                cycles::holes_of(&step, &mut self.tracker, &pecks, self.context);
            if let Some(units) = self.tracker.report_units.as_deref() {
                if !units.is_empty() {
                    self.report_units = units.to_string();
                }
            }
            self.read_spindles(&step);
            if self.in_roughing_contour(text) {
                continue;
            }
            self.observe(&step, number, true);
            let mut block = Totals::new();
            match self.block(&step, text, &holes, &refusals, &mut block) {
                Ok(()) => self.row().add(&block),
                Err(Halt::Skip(found)) => self.skip(text, &found, number, None),
                Err(Halt::Fail(message)) => return Err(message),
            }
            // Where the holes leave the tool is known even where their time is not.
            let ran = runs_cycle(&step) || !refusals.is_empty();
            self.update_held(&step, &holes, ran, !refusals.is_empty());
            if !self.lost.is_empty() {
                for read in &step.reads {
                    if read.incremental == Some(false) && read.value.is_some() {
                        self.lost.remove(&read.axis);
                    }
                }
            }
        }
        Ok(())
    }

    /// Whether the line is a block of the contour of a roughing cycle: not counted where it
    /// stands. After block nf every axis is not known until a block writes it.
    fn in_roughing_contour(&mut self, text: &str) -> bool {
        if self.contour_ahead.is_none() && self.contour_end.is_none() {
            return false;
        }
        let number =
            lex::block_number_of(text, self.cp).and_then(|found| Decimal::parse(&found.text));
        if self.contour_end.is_none() {
            let (ns, nf) = self.contour_ahead.clone().expect("a contour ahead");
            if number.as_ref() != Some(&ns) {
                return false;
            }
            self.contour_end = Some(nf);
            self.contour_ahead = None;
        }
        if number.is_some() && number == self.contour_end {
            self.contour_end = None;
            self.lost = self.tracker.axes.order.iter().cloned().collect();
            self.held = OrdMap::new();
        }
        true
    }

    fn row(&mut self) -> &mut Totals {
        let at = match self
            .rows
            .iter()
            .position(|(label, _)| *label == self.current)
        {
            Some(at) => at,
            None => {
                self.rows.push((self.current.clone(), Totals::new()));
                self.rows.len() - 1
            }
        };
        &mut self.rows[at].1
    }

    fn read_spindles(&mut self, step: &Step<'a>) {
        if self.rpm_until_written {
            let interp = &self.tracker.interp;
            if interp.spindle_position().is_some() {
                self.no_speed = Some("the S in force is a position of the spindle (G297)");
            } else if interp.speed_unit() == "surface" {
                self.no_speed = Some("the S in force is a cutting speed (G196)");
            } else if interp.speed().is_some_and(|speed| speed.line == step.line) {
                self.no_speed = None;
            }
        }
        if let Some(spindles) = &mut self.spindles {
            let speed = self.tracker.interp.speed();
            let written = speed.is_some_and(|speed| speed.line == step.line);
            spindles.read(&self.tracker.entries, &entries_of(step), written);
        }
    }

    /// The tool change of the line, and the Okuma LAP contour it opens or closes.
    fn observe(&mut self, step: &Step<'a>, number: i64, count: bool) {
        let tool = self.tracker.interp.tool().cloned();
        if let Some(tool) = tool {
            if tool.line == number && self.tracker.interp.block_flags().tool_change {
                self.current = if tool.station.is_empty() {
                    // A variable for a number: a row of its own, apart from any other.
                    format!("{} (line {})", tool.written, tool.line)
                } else {
                    script::tool_label(&tool.station, self.drop_zeros, self.collapse)
                };
                if count {
                    let unset = self.params.tool_change.is_none();
                    let row = self.row();
                    row.changes += 1;
                    if unset {
                        row.change_unset = true;
                        self.set_missing("toolChange", number);
                    }
                }
            }
        }
        for (entry, _, _) in &step.entries {
            match entry.get("contour").as_str() {
                Some("open") => self.in_contour = true,
                Some("close") => self.in_contour = false,
                _ => {}
            }
        }
    }

    /// Lists the block as not estimated: in its row, or in `out`, the block's own sums.
    fn skip(&mut self, text: &str, found: &Skip, number: i64, out: Option<&mut Totals>) {
        match out {
            Some(out) => out.skipped_lines(found.kind).push(number),
            None => self.row().skipped_lines(found.kind).push(number),
        }
        let detail = if found.detail.is_empty() {
            String::new()
        } else {
            format!(" ({})", found.detail)
        };
        self.findings.push(Finding {
            line: number,
            severity: "warning",
            message: format!(
                "{}: not estimated: {}{}.",
                run::quote(text),
                kind_why(found.kind),
                detail
            ),
            reason: found.kind,
        });
    }

    // -- where the tool stands --------------------------------------------------

    fn start_of(&self, step: &Step) -> Positions {
        let mut pos: Positions = (*step.before).clone();
        for (axis, value) in self.held.iter() {
            if position(&pos, axis).is_none() {
                pos.insert(axis, Some(value.clone()));
            }
        }
        for axis in &self.lost {
            pos.insert(axis, None);
        }
        pos
    }

    /// Where the tool stands after the line on the axes the tracker leaves "not known" because
    /// a drilling cycle moved it.
    fn update_held(&mut self, step: &Step<'a>, holes: &[Hole], ran: bool, refused: bool) {
        let after = &step.after;
        let called = self.tracker.called.clone();
        if called != self.called {
            self.called = called;
            self.held = OrdMap::new();
            return;
        }
        let mut held: OrdMap<Decimal> = OrdMap::new();
        if let Some(last) = holes.last() {
            let units = self.block_units(step);
            for (axis, value) in last.end.iter() {
                if position(after, axis).is_none() {
                    held.insert(axis, self.to_report(value, &units));
                }
            }
            self.held = held;
            return;
        }
        if ran && !refused {
            // Fix batch 7: no hole, no move; the tracker forgets the tool axis after a cycle
            // block.
            let before = &step.before;
            let mut axes: BTreeSet<String> = before.keys().map(str::to_string).collect();
            axes.extend(self.held.keys().map(str::to_string));
            for axis in &axes {
                if position(after, axis).is_none() {
                    let value = position(before, axis).or_else(|| self.held.get(axis));
                    if let Some(value) = value {
                        held.insert(axis, value.clone());
                    }
                }
            }
            self.held = held;
            return;
        }
        if ran {
            self.held = OrdMap::new();
            return;
        }
        if self.held.is_empty() {
            return;
        }
        if step.kind == "machine"
            || step
                .entries
                .iter()
                .any(|(entry, _, _)| self.tracker.entries.of(entry).words_are_data)
        {
            self.held = OrdMap::new();
            return;
        }
        let old: Vec<(String, Decimal)> = self
            .held
            .iter()
            .map(|(axis, value)| (axis.to_string(), value.clone()))
            .collect();
        for (axis, value) in old {
            if position(after, &axis).is_some() {
                continue;
            }
            let mut total = Some(value);
            for read in &step.reads {
                if read.axis == axis {
                    let increment = self.increment_of(read, step);
                    total = match (total, increment) {
                        (Some(total), Some(increment)) => Some(add(&total, &increment)),
                        _ => None,
                    };
                }
            }
            if let Some(total) = total {
                held.insert(&axis, total);
            }
        }
        self.held = held;
    }

    fn increment_of(&mut self, read: &WordRead, step: &Step<'a>) -> Option<Decimal> {
        if read.incremental != Some(true) || self.tracker.axes.lathe_column && read.axis == "X" {
            return None;
        }
        let entries = entries_of(step);
        let units = step.units.as_deref().unwrap_or("");
        let token = &step.tokens[read.token];
        self.tracker
            .value(token, units, &entries, None, &step.tokens)
            .0
    }

    /// Where the block leaves the tool, the held axes included.
    fn end_of(&mut self, step: &Step<'a>, start: &Positions) -> Positions {
        let mut end: Positions = (*step.after).clone();
        let open: Vec<String> = end
            .iter()
            .filter(|(axis, value)| value.is_none() && self.held.contains_key(axis))
            .map(|(axis, _)| axis.to_string())
            .collect();
        for axis in open {
            let mut total = position(start, &axis).cloned();
            for read in &step.reads {
                if read.axis == axis {
                    let increment = self.increment_of(read, step);
                    total = match (total, increment) {
                        (Some(total), Some(increment)) => Some(add(&total, &increment)),
                        _ => None,
                    };
                }
            }
            end.insert(&axis, total);
        }
        end
    }

    // -- units ------------------------------------------------------------------

    fn block_units(&self, step: &Step) -> String {
        if let Some(units @ ("mm" | "inch")) = step.units.as_deref() {
            return units.to_string();
        }
        match self.tracker.interp.units().value.as_str() {
            units @ ("mm" | "inch") => units.to_string(),
            _ => self.report_units.clone(),
        }
    }

    /// The units the feed of the block is in: those of its positions, or the basic system of the
    /// control where a code switched the positions alone (Sinumerik `G70`, `G71`).
    fn feed_units(&self, step: &Step) -> String {
        match self
            .tracker
            .interp
            .feed_units()
            .map(|own| own.value.as_str())
        {
            None => self.block_units(step),
            Some(units @ ("mm" | "inch")) => units.to_string(),
            Some(_) => self.report_units.clone(),
        }
    }

    fn to_report(&self, value: &Decimal, units: &str) -> Decimal {
        if units == self.report_units {
            return value.clone();
        }
        if units == "inch" {
            mul(value, &inch())
        } else {
            div(value, &inch())
        }
    }

    /// The form's peck values in the units of the block.
    fn pecks_for(&self, step: &Step) -> PeckValues {
        let pecks = &self.params.pecks;
        let units = match self.params.units.as_deref() {
            Some(units) if pecks.retract.is_some() || pecks.clearance.is_some() => units,
            _ => return pecks.clone(),
        };
        let mut block = step.units.as_deref().unwrap_or("");
        if block != "mm" && block != "inch" {
            block = self.tracker.interp.units().value.as_str();
        }
        if (block != "mm" && block != "inch") || block == units {
            return pecks.clone();
        }
        let factor = if units == "inch" {
            inch()
        } else {
            div(&int(1), &inch())
        };
        let convert = |value: &Option<Decimal>| value.as_ref().map(|value| mul(value, &factor));
        PeckValues {
            retract: convert(&pecks.retract),
            clearance: convert(&pecks.clearance),
        }
    }

    /// A length or rate of the form, in the report units.
    fn form_rate(&self, value: &Decimal) -> Decimal {
        match self.params.units.as_deref() {
            None => value.clone(),
            Some(units) if units == self.report_units => value.clone(),
            Some("inch") => mul(value, &inch()),
            Some(_) => div(value, &inch()),
        }
    }

    // -- one block --------------------------------------------------------------

    /// Adds what the block of `step` does to `out`; a [`Skip`] for a block that is not
    /// estimated.
    fn block(
        &mut self,
        step: &Step<'a>,
        text: &str,
        holes: &[Hole],
        refusals: &[CycleRefusal],
        out: &mut Totals,
    ) -> R<()> {
        let entries = entries_of(step);
        let kind = step.kind;
        // The Okuma LAP: the shape between its open and close codes does not move.
        if self.in_contour
            && !entries
                .iter()
                .any(|e| e.get("contour").as_str() == Some("open"))
        {
            return Ok(());
        }
        let in_groups = |e: &Json| {
            e.get("group")
                .as_str()
                .is_some_and(|group| self.contour_groups.contains(group))
        };
        if entries
            .iter()
            .any(|e| in_groups(e) && e.get("contour").is_null())
        {
            let code = entries
                .iter()
                .find(|e| in_groups(e))
                .map(|e| py_str(e.get("code")))
                .unwrap_or_default();
            return skip("lap", code);
        }
        if kind == "multi-pass" {
            let code = match step.cycle.as_deref().filter(|code| !code.is_empty()) {
                Some(code) => code.to_string(),
                None => entries
                    .iter()
                    .find(|e| {
                        sets_of(&self.tracker.entries, e).get("cycle").as_str() == Some("start")
                    })
                    .map(|e| py_str(e.get("code")))
                    .unwrap_or_default(),
            };
            if let Some((ns, nf)) = self.roughing_contour(step, &entries) {
                let detail = format!(
                    "{}; its contour, blocks {} to {}, runs inside the cycle and with G70, and is not counted where it stands",
                    code,
                    int_text(&ns),
                    int_text(&nf)
                );
                self.contour_ahead = Some((ns, nf));
                return skip("multi-pass", detail);
            }
            return skip("multi-pass", code);
        }
        // The detector the expansion uses too: a cycle entry is no call (fix batch 2).
        if let Some(call) = cycles::call_of(step, &self.tracker.interp) {
            return skip("call", call);
        }
        let fk = step.tokens.iter().find(|t| {
            t.kind == Kind::Word
                && geom::FK_WORDS
                    .contains(&t.address.as_deref().unwrap_or("").to_uppercase().as_str())
                && t.value_text.as_deref().unwrap_or("").is_empty()
        });
        if let Some(fk) = fk {
            return skip("contour", lex::py_strip(&fk.text));
        }
        if runs_cycle(step) || !holes.is_empty() || !refusals.is_empty() {
            return self.cycle(step, text, holes, refusals, out, &entries);
        }
        if let Some(dwell) = entries.iter().find(|e| is_dwell(&self.tracker.entries, e)) {
            let seconds = self.dwell_block(step, dwell)?;
            out.dwell_s = add(&out.dwell_s, &seconds);
            return Ok(());
        }
        if kind == "machine" {
            let away = entries
                .iter()
                .find(|e| modal::axis_words_of(e) == Some("machine"));
            let code = away.map(|e| py_str(e.get("code"))).unwrap_or_default();
            let named = if code.is_empty() {
                String::new()
            } else {
                format!(" ({})", code)
            };
            let place = if away.is_some_and(|e| code_entry::measured_point_of(e)) {
                "a point counted from a measured position"
            } else {
                "a machine position"
            };
            return skip("position-unknown", format!("a move to {}{}", place, named));
        }
        if kind == "frame" || kind == "unknown-code" {
            return skip(
                "position-unknown",
                "a move in a frame or under a code gEdit does not know",
            );
        }
        if kind != "move" {
            // `G37 Z-50.`, `G45 X300. D5`: the block moves, to a place gEdit does not compute.
            let elsewhere = entries
                .iter()
                .find(|e| self.tracker.entries.of(e).may_stop_short);
            if let (Some(entry), false) = (elsewhere, step.moves.is_empty()) {
                return skip(
                    "position-unknown",
                    format!(
                        "{} may end somewhere else than at the position written there",
                        py_str(entry.get("code"))
                    ),
                );
            }
            return Ok(());
        }
        self.move_block(step, &entries, out)
    }

    /// `(ns, nf)` of a multi-pass cycle block that names its contour by block numbers.
    fn roughing_contour(&self, step: &Step, entries: &[&Json]) -> Option<(Decimal, Decimal)> {
        for entry in entries {
            if sets_of(&self.tracker.entries, entry).get("cycle").as_str() != Some("start")
                || modal::axis_words_of(entry) != Some("data")
            {
                continue;
            }
            let counts: Vec<(&Json, i64)> = run::entry_params(Some(entry))
                .into_iter()
                .filter(|p| p.get("unit").as_str() == Some("count"))
                .filter_map(|p| match p.get("block") {
                    Json::Int(block) => Some((p, *block)),
                    Json::Bool(flag) => Some((p, *flag as i64)),
                    _ => None,
                })
                .collect();
            let blocks: BTreeSet<i64> = counts.iter().map(|(_, block)| *block).collect();
            for block in blocks {
                let pair: Vec<String> = counts
                    .iter()
                    .filter(|(_, b)| *b == block)
                    .map(|(p, _)| py_str(p.get("address")).to_uppercase())
                    .take(2)
                    .collect();
                if pair.len() == 2 && pair.iter().all(|a| step.words.contains_key(a)) {
                    let values: Vec<Option<Decimal>> = pair
                        .iter()
                        .map(|a| {
                            step.word(a)
                                .and_then(|t| t.value.as_ref())
                                .map(lex::decimal_of)
                        })
                        .collect();
                    if values
                        .iter()
                        .all(|v| v.as_ref().is_some_and(|v| v.is_integral() && *v > zero()))
                    {
                        let mut values = values.into_iter().flatten();
                        let ns = values.next().expect("two values");
                        let nf = values.next().expect("two values");
                        return Some((ns, nf));
                    }
                }
            }
        }
        None
    }

    // -- cycles -------------------------------------------------------------------

    fn cycle(
        &mut self,
        step: &Step<'a>,
        text: &str,
        holes: &[Hole],
        refusals: &[CycleRefusal],
        out: &mut Totals,
        entries: &[&'a Json],
    ) -> R<()> {
        let running = step.cycle.clone().unwrap_or_default();
        let entry = if running.is_empty() {
            None
        } else {
            self.tracker.interp.entry(&running)
        };
        if let Some(entry) = entry {
            if entry.get("group").as_str() == Some("motion")
                && (self.tracker.entries.of(entry).pitch_feed
                    || self.tracker.entries.of(entry).tapping)
            {
                // A thread move or pass (`G32`, `G33`, `G92`): the interpreter runs it as a
                // cycle.
                return skip("thread", running);
            }
            if !self.tracker.entries.of(entry).modal
                && self.tracker.entries.of(entry).pitch_feed
                && !self.tracker.entries.of(entry).tapping_truthy
            {
                return skip("multi-pass", running);
            }
        }
        if self.lathe {
            let why = if cycles::expand_of(entry).is_some() {
                "drilling cycles are timed on milling programs only"
            } else {
                cycles::reason_text("no-schema").unwrap_or("")
            };
            let name = if running.is_empty() {
                "cycle"
            } else {
                &running
            };
            let open = match self.parameter_decides(step, entry) {
                Some(count) => format!(
                    "; with {} a parameter of the control (K0D, on older controls K0E) decides whether this block drills a hole or only stores the values",
                    count
                ),
                None => String::new(),
            };
            return skip("cycle", format!("{}: {}{}", name, why, open));
        }
        if !refusals.is_empty() {
            let first = refusals
                .iter()
                .min_by_key(|r| cycles::reason_place(&r.reason).unwrap_or(999))
                .expect("a refusal");
            if first.reason == "peck-retract-missing" {
                return skip("peck-retract-missing", running);
            }
            if first.reason == "peck-clearance-missing" {
                return skip("peck-clearance-missing", running);
            }
            if first.reason == "call-form" && self.pattern_call(step) {
                let detail = if first.detail.is_empty() {
                    running
                } else {
                    first.detail.clone()
                };
                return skip("pattern", detail);
            }
            let mut detail = cycles::reason_text(&first.reason)
                .map(str::to_string)
                .unwrap_or_else(|| first.reason.clone());
            if !first.detail.is_empty() {
                detail.push_str(&format!(" ({})", first.detail));
            }
            // A block that runs no cycle of its own is refused for the cycle in force: named
            // by that cycle, not by the block again (fix batch 2).
            let interp = &self.tracker.interp;
            let name = if !running.is_empty() {
                running
            } else if let Some(code) = interp.active_cycle().filter(|c| !c.is_empty()) {
                code.to_string()
            } else if let Some(code) = interp
                .defined_cycle()
                .map(|c| c.code.as_str())
                .filter(|c| !c.is_empty())
            {
                code.to_string()
            } else {
                first.written.clone()
            };
            return skip("cycle", format!("{}: {}", name, detail));
        }
        if holes.is_empty() {
            return Ok(());
        }
        let keep_block = cycles::last_read(&self.tracker).is_some_and(|read| read.keep_block);
        let units = self.block_units(step);
        let start = self.start_of(step);
        let mut cur = if keep_block {
            // The block's own move runs first (a positioning block under `M99`, `M89`, `MCALL`).
            if step.kind == "move" {
                self.move_block(step, entries, out)?;
            }
            self.end_of(step, &start)
        } else {
            start
        };
        let mut untimed: Option<Skip> = None;
        for hole in holes {
            cur.insert(TOOL_AXIS, Some(self.to_report(&hole.start, &units)));
            for mv in &hole.moves {
                if mv.kind == "dwell" {
                    // A dwell whose time cannot be read leaves out that dwell only: the moves
                    // of the cycle are counted (fix batch 2, NC-K).
                    match self.hole_dwell(step, mv) {
                        Ok(seconds) => out.dwell_s = add(&out.dwell_s, &seconds),
                        Err(Halt::Skip(found)) => {
                            if untimed.is_none() {
                                untimed = Some(found);
                            }
                        }
                        Err(fail) => return Err(fail),
                    }
                    continue;
                }
                cur = self.hole_move(step, mv, cur, &units, out)?;
            }
        }
        if let Some(untimed) = untimed {
            let detail = if untimed.detail.is_empty() {
                "the moves of the cycle are counted".to_string()
            } else {
                format!("{}; the moves of the cycle are counted", untimed.detail)
            };
            let found = Skip {
                kind: untimed.kind,
                detail,
            };
            self.skip(text, &found, step.line, Some(out));
        }
        Ok(())
    }

    /// The repeat count of 0 of a cycle block (`G83 Z-15. R-3. F0.1 K0`) where only a parameter of
    /// the control says whether it drills one hole: Fanuc turning, No. 5105 bit 4 K0D (0i-D
    /// parameters B-64310EN-01, p. 218, 219) and, with the opposite sense, No. 5102 bit 5 K0E
    /// (16/18-B parameters B-63530EN-03, p. 350, 351). Both stand for turning only.
    fn parameter_decides<'s>(&self, step: &'s Step, entry: Option<&'a Json>) -> Option<&'s str> {
        if self.profile.get("id").as_str() != Some("fanuc-lathe") {
            return None;
        }
        let address = self.tracker.entries.of(entry?).repeat?;
        let count = step.word(&address.to_uppercase())?;
        let zero = lex::decimal_of(count.value.as_ref()?).is_zero();
        zero.then(|| lex::py_strip(&count.text))
    }

    /// A call that runs the cycle at points kept elsewhere (`CYCL CALL PAT`).
    fn pattern_call(&self, step: &Step) -> bool {
        let written: BTreeSet<String> = step
            .tokens
            .iter()
            .filter(|t| {
                t.kind == Kind::Word
                    && t.address.as_deref().is_some_and(|a| !a.is_empty())
                    && !t.value_text.as_deref().unwrap_or("").is_empty()
            })
            .map(|t| t.address.as_deref().unwrap_or("").to_uppercase())
            .collect();
        for (entry, _, _) in &step.entries {
            let cycle = sets_of(&self.tracker.entries, entry).get("cycle").as_str();
            if cycle != Some("call") && cycle != Some("call-modal") {
                continue;
            }
            let named: Vec<String> = run::entry_params(Some(entry))
                .into_iter()
                .filter(|p| modal::position_of(p) == Some("other"))
                .map(|p| py_str(p.get("address")).to_uppercase())
                .filter(|address| self.tracker.axes.axis_of(address).is_some())
                .collect();
            if !named.is_empty() && !named.iter().any(|address| written.contains(address)) {
                return true;
            }
        }
        false
    }

    fn hole_move(
        &mut self,
        step: &Step<'a>,
        mv: &HoleMove,
        cur: Positions,
        units: &str,
        out: &mut Totals,
    ) -> R<Positions> {
        if mv.kind != "rapid" && mv.kind != "feed" {
            // A spindle stop, its restart, an oriented stop: no time of their own here.
            return Ok(cur);
        }
        let mut end = cur.clone();
        for (axis, value) in mv.to.iter() {
            end.insert(axis, Some(self.to_report(value, units)));
        }
        let moved: Vec<String> = mv
            .to
            .keys()
            .filter(|axis| position(&cur, axis) != position(&end, axis))
            .map(str::to_string)
            .collect();
        if mv.to.keys().any(|axis| position(&cur, axis).is_none()) {
            return skip("position-unknown", "where the cycle starts");
        }
        let axes = &self.tracker.axes;
        let mut linear: OrdMap<Decimal> = OrdMap::new();
        let mut rotary: OrdMap<Decimal> = OrdMap::new();
        for axis in &moved {
            let (to, from) = (
                position(&end, axis).expect("a known end"),
                position(&cur, axis).expect("a known start"),
            );
            if axes.angular.contains(axis) {
                rotary.insert(axis, sub(to, from));
            } else {
                linear.insert(axis, sub(&axes.geo(axis, to), &axes.geo(axis, from)));
            }
        }
        let length = if linear.is_empty() {
            zero()
        } else {
            path::sqrt(&sum_of_squares(linear.iter().map(|(_, d)| d)))
        };
        if mv.kind == "rapid" {
            self.rapid(step, &linear, &rotary, &length, out)?;
        } else {
            if !rotary.is_empty() {
                return skip("rotary-rate", "the feed of a turning axis");
            }
            let feed = self.feed_of(step, mv.feed.as_deref())?;
            out.feed_len = add(&out.feed_len, &length);
            let seconds = self.feed_seconds(step, &feed, &length, &cur, &end, None, out)?;
            out.feed_s = add(&out.feed_s, &seconds);
        }
        Ok(end)
    }

    fn hole_dwell(&mut self, step: &Step<'a>, mv: &HoleMove) -> R<Decimal> {
        if let Some(seconds) = &mv.seconds {
            return Ok(seconds.clone());
        }
        let written = mv.dwell.clone().unwrap_or_default();
        let (mut address, mut value) = match written.find('=') {
            Some(at) => (written[..at].to_string(), written[at + 1..].to_string()),
            None => (written.clone(), String::new()),
        };
        if value.is_empty() {
            match dwell_split(&written) {
                Some((a, v)) => {
                    address = a;
                    value = v;
                }
                None => {
                    address = String::new();
                    value = written.clone();
                }
            }
        }
        let number = match number_text(&value) {
            Some(number) => number,
            None => return skip("dwell-unknown", written),
        };
        let read_entry = cycles::last_read(&self.tracker).map(|read| read.entry_of(&self.tracker));
        let wanted = lex::py_strip(&address).to_uppercase();
        let mut unit: &Json = &NULL;
        for param in run::entry_params(read_entry) {
            if py_str(param.get("address")).to_uppercase() == wanted {
                unit = param.get("unit");
            }
        }
        if unit.as_str() == Some("count") {
            return self.increments_seconds(&number, &written);
        }
        if number < zero() {
            return self.revolutions_seconds(step, &neg28(&number), &written);
        }
        skip("dwell-unknown", written)
    }

    // -- dwells -------------------------------------------------------------------

    /// The time of a dwell block, from the dwell code's `dwell` form (plan §6.3 rule 6).
    fn dwell_block(&mut self, step: &Step<'a>, entry: &Json) -> R<Decimal> {
        let form = cycles::dwell_form_of(Some(entry));
        let form_get = |key: &str| form.map_or(&NULL, |form| form.get(key));
        let units = self.block_units(step);
        let code = py_str(entry.get("code"));
        if form_get("turnsUnderFeedPerRev").is_true()
            && self.tracker.interp.feed_unit() != "per-minute"
        {
            // Mazak: `G4 X2.` is two turns of the spindle under feed per turn (`G99` in series T,
            // `G95` in series M) and two seconds under feed per minute, unless parameter F92 bit 2
            // says always time. Neither the parameter nor which spindle counts is in the program.
            let mode = self.tracker.interp.group_code("feedmode");
            return skip(
                "dwell-unknown",
                format!(
                    "{}, spindle turns under {}",
                    code,
                    mode.filter(|mode| !mode.is_empty())
                        .unwrap_or("feed per turn")
                ),
            );
        }
        if let Json::Arr(templates) = form_get("lines") {
            if !templates.is_empty() {
                let masked: Vec<char> = step.masked.chars().collect();
                for template in templates {
                    let template = match template.as_str() {
                        Some(template) if template.contains("{s}") => template,
                        _ => continue,
                    };
                    let pattern = template
                        .split(lex::py_isspace)
                        .filter(|part| !part.is_empty())
                        .map(template_part)
                        .collect::<Vec<_>>()
                        .join(r"\s+");
                    let flags = Flags {
                        ignore_case: true,
                        ecma: true,
                    };
                    let regex = Regex::new(&pattern, flags).map_err(|e| {
                        Halt::Fail(format!(
                            "the dwell line {:?} cannot be read: {}",
                            template, e
                        ))
                    })?;
                    if let Some(found) = regex.search(&masked) {
                        let group: String = match found.group(1) {
                            Some((start, end)) => masked[start..end].iter().collect(),
                            None => return Err(Halt::Fail("a dwell line without its time".into())),
                        };
                        return match number_text(&group) {
                            Some(value) if value >= zero() => Ok(value),
                            _ => skip("dwell-unknown", code),
                        };
                    }
                }
                // The first line of the dwell cycle (`CYCL DEF 9.0 DWELL TIME`).
                return Ok(zero());
            }
        }
        let addresses =
            |key: &str| form.map_or_else(Vec::new, |form| cycles::dwell_addresses(form, key));
        let seconds = addresses("seconds");
        if seconds.iter().filter(|at| step.word(at).is_some()).count() > 1 {
            // Two times in one block: nobody says which one counts.
            return skip("dwell-unknown", code);
        }
        for seconds in seconds {
            if let Some(token) = step.word(&seconds) {
                return self.dwell_seconds(token, &units, &code);
            }
        }
        for increments in addresses("increments") {
            if let Some(token) = step.word(&increments) {
                let value = match &token.value {
                    Some(literal) => lex::decimal_of(literal),
                    None => return skip("dwell-unknown", run::quote(&token.text)),
                };
                return self.increments_seconds(&value, lex::py_strip(&token.text));
            }
        }
        for revolutions in addresses("revolutions") {
            if let Some(token) = step.word(&revolutions) {
                let value = match &token.value {
                    Some(literal) => lex::decimal_of(literal),
                    None => return skip("dwell-unknown", lex::py_strip(&token.text)),
                };
                return self.revolutions_seconds(step, &value, lex::py_strip(&token.text));
            }
        }
        if form.is_none() {
            // A dwell code with no form (Okuma `G4 F`, the Fanuc lathe `G4 X`): its parameter
            // in seconds (`unit: 'dwell'`).
            for param in run::entry_params(Some(entry)) {
                let address = py_str(param.get("address")).to_uppercase();
                if param.get("unit").as_str() == Some("dwell") {
                    if let Some(token) = step.word(&address) {
                        return self.dwell_seconds(token, &units, &code);
                    }
                }
            }
        }
        skip(
            "dwell-unknown",
            format!("{} without a time gEdit can read", code),
        )
    }

    fn dwell_seconds(&mut self, token: &Token, units: &str, _code: &str) -> R<Decimal> {
        let written = lex::py_strip(&token.text).to_string();
        let literal = match path::literal_of(token).0 {
            Some(literal) => literal,
            None => return skip("dwell-unknown", format!("{}, a variable", written)),
        };
        let (text, readings) = self.tracker.readings.get(&literal, Some("dwell"), units);
        match path::dec(text.as_deref()) {
            Some(value) => Ok(value),
            None => {
                if readings.is_empty() {
                    skip("dwell-unknown", written)
                } else {
                    skip(
                        "dwell-unknown",
                        format!(
                            "{}: the reading depends on the machine and no machine is chosen",
                            written
                        ),
                    )
                }
            }
        }
    }

    /// A count of the machine's least time increments (Fanuc `P`) in seconds.
    fn increments_seconds(&mut self, count: &Decimal, written: &str) -> R<Decimal> {
        if self.dwell_increment.is_none() {
            self.dwell_increment = Some(self.least_time_increment());
        }
        let (unit, why) = self.dwell_increment.clone().expect("the increment");
        match unit {
            Some(unit) => Ok(mul(count, &unit)),
            None => skip("dwell-unknown", format!("{}: {}", written, why)),
        }
    }

    /// The machine's least time increment (plan §7.15).
    fn least_time_increment(&self) -> (Option<Decimal>, String) {
        let machine = &self.tracker.machine;
        let params = as_dict(machine.get("params"));
        let candidates: Vec<&Json> = if as_dict(machine.get("source")).get("numberInput").as_str()
            == Some("machine")
        {
            vec![params.get("numberInput")]
        } else {
            let declared = as_dict(as_dict(self.profile.get("machineParams")).get("numberInput"));
            let presets: Vec<&Json> = declared
                .get("presets")
                .items()
                .iter()
                .map(|p| as_dict(p).get("value"))
                .collect();
            if presets.is_empty() {
                vec![params.get("numberInput")]
            } else {
                presets
            }
        };
        let mut found: Vec<Option<Decimal>> = Vec::new();
        for number_input in candidates {
            let ni = as_dict(number_input);
            let dwell = as_dict(as_dict(ni.get("classes")).get("dwell"));
            let mut text = dwell.get("increment");
            if !text.truthy() {
                text = ni.get("incrementSec");
            }
            if !text.truthy() {
                text = ni.get("incrementMm");
            }
            found.push(text.as_str().and_then(number_text));
        }
        if found.is_empty() || found.iter().any(Option::is_none) {
            return (
                None,
                "the machine's least time increment is not set".to_string(),
            );
        }
        if found.iter().any(|v| v != &found[0]) {
            return (
                None,
                "the least time increment depends on the machine, and no machine is chosen"
                    .to_string(),
            );
        }
        (found[0].clone(), String::new())
    }

    fn revolutions_seconds(
        &mut self,
        step: &Step<'a>,
        revolutions: &Decimal,
        written: &str,
    ) -> R<Decimal> {
        match self.rpm_here(step)? {
            Some(speed) if speed > zero() => Ok(mul(&div(revolutions, &speed), &sixty())),
            _ => skip(
                "dwell-unknown",
                format!("{}: the spindle speed is not known", written),
            ),
        }
    }

    // -- feeds and speeds -----------------------------------------------------------

    fn speed_value(&self) -> Option<Decimal> {
        match self.tracker.interp.speed() {
            Some(speed) if !speed.variable => number_text(&speed.value_text),
            _ => None,
        }
    }

    /// The top spindle speed under constant surface speed: the clamp in force, else the
    /// machine's limit (`limits.spindle.main`).
    fn speed_clamp(&self) -> Option<Decimal> {
        if let Some(clamp) = self.tracker.interp.speed_limit() {
            if !clamp.variable {
                if let Some(value) = number_text(&clamp.value_text) {
                    if value > zero() {
                        return Some(value);
                    }
                }
            }
        }
        let limits = self.limits.unwrap_or(&NULL);
        let main = as_dict(as_dict(limits).get("spindle")).get("main");
        match main {
            Json::Int(value) if *value > 0 => run::decimal_value(main),
            Json::Float(value) if *value > 0.0 => run::decimal_value(main),
            _ => None,
        }
    }

    /// `(K, top speed)`: under constant surface speed the speed is `K / r` rpm at the distance
    /// `r` from the turning centre (report units), held at the top speed.
    fn css_constant(&self, step: &Step) -> R<(f64, Option<f64>)> {
        let surface = match self.speed_value() {
            Some(surface) if surface > zero() => surface,
            _ => return skip("feed-unknown", "no surface speed"),
        };
        let units = self.block_units(step);
        // Vc m/min with mm, ft/min with inch: n = 1000 Vc / (pi D) or 12 Vc / (pi D), D = 2 r.
        let per = if units == "mm" { 1000.0 } else { 12.0 };
        let mut k = surface.to_f64() * per / (2.0 * PI);
        if units != self.report_units {
            k *= if self.report_units == "mm" {
                25.4
            } else {
                1.0 / 25.4
            };
        }
        let clamp = self.speed_clamp();
        Ok((k, clamp.map(|clamp| clamp.to_f64())))
    }

    /// The unit of the speed in force: `rpm`, `surface` or `unknown`.
    fn speed_unit(&self) -> &str {
        match self.tracker.interp.speed_unit() {
            "unknown" if self.rpm_until_written => "rpm",
            unit => unit,
        }
    }

    fn rpm_here(&self, step: &Step) -> R<Option<Decimal>> {
        let unit = self.speed_unit();
        if self.no_speed.is_some() {
            return Ok(None);
        }
        if unit == "rpm" {
            return Ok(self.speed_value());
        }
        let radial = match self.radial {
            Some(radial) if unit == "surface" => radial,
            _ => return Ok(None),
        };
        let pos = self.start_of(step);
        let r = match position(&pos, radial) {
            Some(value) => abs28(&self.tracker.axes.geo(radial, value)),
            None => return Ok(None),
        };
        let (k, top) = match self.css_constant(step) {
            Ok(found) => found,
            Err(Halt::Skip(_)) => return Ok(None),
            Err(fail) => return Err(fail),
        };
        if r.is_zero() {
            return match top {
                Some(top) => Ok(Some(dec_f(top)?)),
                None => Ok(None),
            };
        }
        let n = k / r.to_f64();
        let value = match top {
            Some(top) => py_min(n, top),
            None => n,
        };
        Ok(Some(dec_f(value)?))
    }

    /// How a feed move of the block is timed, or a [`Skip`].
    fn feed_of(&mut self, step: &Step, written: Option<&str>) -> R<Feed> {
        let unit = self.tracker.interp.feed_unit().to_string();
        let units = self.feed_units(step);
        // `number` is the value as written, behind the address.
        let (literal, shown, number) = match written {
            Some(written) => {
                let mut text = lex::py_strip(written).to_string();
                if text.to_uppercase().starts_with(&self.feed_address) {
                    text = text
                        .chars()
                        .skip(self.feed_address.chars().count())
                        .collect();
                }
                let number = lex::py_strip(&text).to_string();
                (
                    lex::parse_number(&number),
                    lex::py_strip(written).to_string(),
                    number,
                )
            }
            None => {
                let feed = match self.tracker.interp.feed() {
                    Some(feed) => feed.clone(),
                    None => return skip("feed-unknown", "no feed is in force"),
                };
                if feed.variable {
                    return skip("feed-unknown", "the feed is a variable");
                }
                let number = lex::py_strip(&feed.value_text).to_string();
                (
                    lex::parse_number(&number),
                    format!("{}{}", self.feed_address, feed.value_text),
                    number,
                )
            }
        };
        let literal = match literal {
            Some(literal) => literal,
            None => return skip("feed-unknown", format!("{} is not a number", shown)),
        };
        // A stored feed: its rate is on the machine, not in the program.
        if stored_feed(&number, self.stored_feed_max).is_some() {
            return skip(
                "feed-unknown",
                format!("{}, a feed that is stored on the machine", shown),
            );
        }
        match unit.as_str() {
            "per-tooth" => return skip("per-tooth", shown),
            "travel-time" => {
                // T085: Sinumerik `G931` takes F seconds, the number as written.
                let value = lex::decimal_of(&literal);
                if value <= zero() {
                    return skip(
                        "feed-unknown",
                        format!("{}, a travel time of 0 or less", shown),
                    );
                }
                return Ok(Feed::Seconds(value));
            }
            "inverse-time" => {
                let value = lex::decimal_of(&literal);
                if value <= zero() {
                    return skip(
                        "feed-unknown",
                        format!("{}, an inverse time of 0 or less", shown),
                    );
                }
                return Ok(Feed::Inverse(value));
            }
            "per-minute" | "per-rev" => {}
            _ => {
                return skip(
                    "feed-unknown",
                    format!(
                        "{}: the feed unit (per minute or per revolution) is not set by the program or the machine",
                        shown
                    ),
                )
            }
        }
        let cls = if unit == "per-minute" {
            "feedPerMin"
        } else {
            "feedPerRev"
        };
        let (text, readings) = self.tracker.readings.get(&literal, Some(cls), &units);
        let value = match path::dec(text.as_deref()) {
            Some(value) => value,
            None => {
                return if readings.is_empty() {
                    skip("feed-unknown", shown)
                } else {
                    skip(
                        "feed-unknown",
                        format!(
                            "{}: the reading depends on the machine and no machine is chosen",
                            shown
                        ),
                    )
                }
            }
        };
        if value <= zero() {
            return skip("feed-unknown", format!("{}, a feed of 0", shown));
        }
        if self.no_machine && self.assumed_feed.is_none() {
            if let Some((code, code_line)) = self.tracker.interp.positions_only() {
                self.assumed_feed = Some(run::AssumedFeed {
                    code: code.to_string(),
                    code_line,
                    feed: shown.clone(),
                    units: units.clone(),
                    per_rev: unit == "per-rev",
                });
            }
        }
        let value = self.to_report(&value, &units);
        if unit == "per-minute" {
            return Ok(Feed::Rate(value));
        }
        if self.spindles.as_ref().is_some_and(Spindles::unsure) {
            // Mazak series T: a second spindle has been started.
            return skip(
                "feed-unknown",
                format!("{} per revolution, and it is not sure that the S in force belongs to the spindle that turns", shown),
            );
        }
        if let Some(why) = self.no_speed {
            return skip("feed-unknown", format!("{} per revolution: {}", shown, why));
        }
        match self.speed_unit() {
            "rpm" => match self.speed_value() {
                Some(speed) if speed > zero() => Ok(Feed::Rate(mul(&value, &speed))),
                _ => skip(
                    "feed-unknown",
                    format!("{} per revolution with no spindle speed in force", shown),
                ),
            },
            "surface" => {
                if self.radial.is_none() {
                    return skip(
                        "feed-unknown",
                        format!(
                            "{} per revolution under constant surface speed on a milling program",
                            shown
                        ),
                    );
                }
                Ok(Feed::Css(value))
            }
            _ => skip(
                "feed-unknown",
                format!(
                    "{} per revolution: the spindle speed unit (rpm or surface speed) is not set",
                    shown
                ),
            ),
        }
    }

    fn feed_seconds(
        &mut self,
        step: &Step,
        feed: &Feed,
        length: &Decimal,
        start: &Positions,
        end: &Positions,
        arc: Option<&Arc>,
        out: &mut Totals,
    ) -> R<Decimal> {
        let top = match (&self.params.max_feed, &self.params.units) {
            (Some(max_feed), Some(_)) => Some(self.form_rate(max_feed)),
            _ => None,
        };
        if self.params.max_feed.is_some() && self.params.units.is_none() {
            self.set_missing("units", step.line);
        }
        if length.is_zero() && matches!(feed, Feed::Rate(_) | Feed::Css(_)) {
            return Ok(zero());
        }
        let per_rev = match feed {
            Feed::Rate(rate) => {
                let mut rate = rate.clone();
                if let Some(top) = &top {
                    if rate > *top {
                        rate = top.clone();
                        self.clamp(step, out);
                    }
                }
                return Ok(mul(&div(length, &rate), &sixty()));
            }
            Feed::Seconds(seconds) => {
                return Ok(self.timed_seconds(step, seconds.clone(), length, &top, out))
            }
            Feed::Inverse(f) => {
                return Ok(self.timed_seconds(step, div(&sixty(), f), length, &top, out))
            }
            Feed::Css(per_rev) => per_rev,
        };
        // Constant surface speed: the speed follows the distance from the turning centre.
        let (k, clamp) = self.css_constant(step)?;
        let f = per_rev.to_f64();
        let top_f = top.as_ref().map(Decimal::to_f64);
        let caps: Vec<f64> = [clamp.map(|clamp| f * clamp), top_f]
            .into_iter()
            .flatten()
            .collect();
        let cap = caps.iter().copied().reduce(py_min);
        let pieces = self.radial_pieces(start, end, arc, length)?;
        let mut minutes = 0.0f64;
        let mut clamped = false;
        for (piece, r0, r1) in pieces {
            let (t, held) = css_minutes(piece, r0, r1, f, k, cap)?;
            minutes += t;
            // `held and top is not None and cap == float(top) and (clamp is None or f * clamp
            // > float(top))`.
            clamped = clamped
                || match top_f {
                    Some(top) => {
                        held && cap == Some(top) && clamp.is_none_or(|clamp| f * clamp > top)
                    }
                    None => false,
                };
        }
        if clamped {
            self.clamp(step, out);
        }
        dec_f(minutes * 60.0)
    }

    /// A travel-time or inverse-time block: its seconds, or the length at the top feed where
    /// the block would move faster than that.
    fn timed_seconds(
        &mut self,
        step: &Step,
        mut seconds: Decimal,
        length: &Decimal,
        top: &Option<Decimal>,
        out: &mut Totals,
    ) -> Decimal {
        if let Some(top) = top {
            if seconds > zero() && mul(&div(length, &seconds), &sixty()) > *top {
                seconds = mul(&div(length, top), &sixty());
                self.clamp(step, out);
            }
        }
        seconds
    }

    /// The move as pieces along which the distance from the turning centre changes linearly:
    /// `(length, r at its start, r at its end)`.
    fn radial_pieces(
        &self,
        start: &Positions,
        end: &Positions,
        arc: Option<&Arc>,
        length: &Decimal,
    ) -> R<Vec<(f64, f64, f64)>> {
        let radial = self.radial.expect("a radial axis");
        let mut out = Vec::new();
        if let Some(arc) = arc {
            if arc.plane.0 == radial || arc.plane.1 == radial {
                let index = if arc.plane.0 == radial { 0 } else { 1 };
                let (ca, cb) = (arc.centre.0.to_f64(), arc.centre.1.to_f64());
                let (sa, sb) = (arc.start.0.to_f64(), arc.start.1.to_f64());
                let radius = py_hypot(sa - ca, sb - cb);
                let sweep = sweep_of(arc);
                let t0 = (sb - cb).atan2(sa - ca);
                let steps = py_max(8.0, (degrees(sweep).abs() / 2.0).ceil()) as i64;
                let total = length.to_f64();
                for i in 0..steps {
                    let a0 = t0 + sweep * (i as f64) / (steps as f64);
                    let a1 = t0 + sweep * ((i + 1) as f64) / (steps as f64);
                    let p0 = [ca + radius * a0.cos(), cb + radius * a0.sin()];
                    let p1 = [ca + radius * a1.cos(), cb + radius * a1.sin()];
                    out.extend(split_zero(total / steps as f64, p0[index], p1[index]));
                }
                return Ok(out);
            }
        }
        let (r0, r1) = match (position(start, radial), position(end, radial)) {
            (Some(r0), Some(r1)) => (r0, r1),
            _ => return skip("position-unknown", "the diameter along the move"),
        };
        let axes = &self.tracker.axes;
        Ok(split_zero(
            length.to_f64(),
            axes.geo(radial, r0).to_f64(),
            axes.geo(radial, r1).to_f64(),
        ))
    }

    fn clamp(&mut self, step: &Step, out: &mut Totals) {
        out.clamped += 1;
        let written: String = step.tokens.iter().map(|t| t.text.as_str()).collect();
        self.findings.push(Finding {
            line: step.line,
            severity: "info",
            message: format!(
                "{}: timed at the top feed of the form; the programmed feed is faster.",
                run::quote(&written)
            ),
            reason: "clamped",
        });
    }

    // -- rapids -------------------------------------------------------------------

    fn rapid(
        &mut self,
        step: &Step,
        linear: &OrdMap<Decimal>,
        rotary: &OrdMap<Decimal>,
        length: &Decimal,
        out: &mut Totals,
    ) -> R<()> {
        let moving_linear: Vec<&str> = linear
            .iter()
            .filter(|(_, d)| !d.is_zero())
            .map(|(axis, _)| axis)
            .collect();
        let moving_rotary: Vec<&str> = rotary
            .iter()
            .filter(|(_, d)| !d.is_zero())
            .map(|(axis, _)| axis)
            .collect();
        let rates = &self.params.rapid;
        let unitless = self.params.units.is_none() && !rates.is_empty();
        let no_rate: Vec<&str> = moving_rotary
            .iter()
            .copied()
            .filter(|axis| !rates.contains_key(axis))
            .collect();
        if !no_rate.is_empty() {
            return skip(
                "rotary-rate",
                format!(
                    "the rapid rate of {} is not in the form",
                    no_rate.join(", ")
                ),
            );
        }
        out.rapid_len = add(&out.rapid_len, length);
        if unitless && (!moving_linear.is_empty() || !moving_rotary.is_empty()) {
            // A rate without its unit is not used: mm and inch per minute differ by 25.4.
            out.rapid_unset = true;
            self.set_missing("units", step.line);
            return Ok(());
        }
        let missing: Vec<&str> = moving_linear
            .iter()
            .copied()
            .filter(|axis| !rates.contains_key(axis))
            .collect();
        if !missing.is_empty() {
            out.rapid_unset = true;
            for axis in missing {
                self.set_missing(&format!("rapid {}", axis), step.line);
            }
            return Ok(());
        }
        if moving_linear.is_empty() && moving_rotary.is_empty() {
            return Ok(());
        }
        if self.params.rapid_kind.is_none() && self.rapid_read_straight.is_none() {
            self.rapid_read_straight = Some(step.line);
        }
        let rate_of = |axis: &str| rates.get(axis).expect("a rate").clone();
        let mut times: Vec<Decimal> = Vec::new();
        if self.params.rapid_kind.as_deref() == Some("per-axis") {
            for axis in &moving_linear {
                let distance = abs28(linear.get(axis).expect("a distance"));
                times.push(mul(
                    &div(&distance, &self.form_rate(&rate_of(axis))),
                    &sixty(),
                ));
            }
        } else if !moving_linear.is_empty() {
            let mut slowest: Option<Decimal> = None;
            for axis in &moving_linear {
                let rate = self.form_rate(&rate_of(axis));
                if slowest.as_ref().is_none_or(|known| rate < *known) {
                    slowest = Some(rate);
                }
            }
            let slowest = slowest.expect("a rate");
            times.push(mul(&div(length, &slowest), &sixty()));
        }
        for axis in &moving_rotary {
            let distance = abs28(rotary.get(axis).expect("a distance"));
            times.push(mul(&div(&distance, &rate_of(axis)), &sixty()));
        }
        let mut longest: Option<Decimal> = None;
        for time in times {
            if longest.as_ref().is_none_or(|known| time > *known) {
                longest = Some(time);
            }
        }
        if let Some(longest) = longest {
            out.rapid_s = add(&out.rapid_s, &longest);
        }
        Ok(())
    }

    // -- a move -------------------------------------------------------------------

    fn move_block(&mut self, step: &Step<'a>, entries: &[&'a Json], out: &mut Totals) -> R<()> {
        let interp = &self.tracker.interp;
        let motion: Option<&'a Json> = entries
            .iter()
            .find(|e| e.get("group").as_str() == Some("motion"))
            .copied()
            .or_else(|| {
                interp
                    .group_code("motion")
                    .and_then(|code| interp.entry(code))
            });
        if let Some(motion) = motion {
            if self.tracker.entries.of(motion).pitch_feed || self.tracker.entries.of(motion).tapping
            {
                return skip("thread", py_str(motion.get("code")));
            }
            if sets_of(&self.tracker.entries, motion).get("path").as_str() == Some("cycle") {
                return skip(
                    "cycle",
                    format!(
                        "{}: {}",
                        py_str(motion.get("code")),
                        cycles::reason_text("no-schema").unwrap_or("")
                    ),
                );
            }
        }
        let mut rapid = self.rapid_word.as_ref().is_some_and(|word| {
            entries
                .iter()
                .any(|e| lex::normalize_code(&py_str(e.get("code"))) == *word)
        });
        let sets = motion.map_or_else(Sets::default, |motion| {
            sets_of(&self.tracker.entries, motion)
        });
        if !rapid {
            match sets.get("motion").as_str() {
                Some("rapid") => rapid = true,
                Some("feed") => {}
                _ => {
                    return skip(
                        "feed-unknown",
                        "the motion mode (a rapid or a feed move) is not known",
                    )
                }
            }
        }
        let unknowns: Vec<&path::Unknown> = step
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Unknown(unknown) => Some(unknown),
                _ => None,
            })
            .collect();
        let start = self.start_of(step);
        let end = self.end_of(step, &start);
        let arc = step.arc.as_ref();
        let mut moved: BTreeSet<String> = step.reads.iter().map(|r| r.axis.clone()).collect();
        if let Some(arc) = arc {
            moved.insert(arc.plane.0.clone());
            moved.insert(arc.plane.1.clone());
        }
        let axes = &self.tracker.axes;
        let moved: Vec<String> = moved
            .into_iter()
            .filter(|axis| axes.known.contains(axis))
            .collect();
        for axis in &moved {
            if position(&end, axis).is_none() {
                return skip(
                    "position-unknown",
                    unknown_text(&unknowns, axis, &format!("where {} ends", axis)),
                );
            }
        }
        for axis in &moved {
            if position(&start, axis).is_none() {
                return skip(
                    "position-unknown",
                    format!(
                        "the start of {}: the program's first move of the axis, or the first after a move to a machine position, a roughing cycle's contour or a block gEdit cannot place",
                        axis
                    ),
                );
            }
        }
        if unknowns.iter().any(|u| u.kind == "arc") {
            return skip("position-unknown", "an arc gEdit cannot compute");
        }
        let mut linear: OrdMap<Decimal> = OrdMap::new();
        let mut rotary: OrdMap<Decimal> = OrdMap::new();
        for axis in &moved {
            let to = position(&end, axis).expect("a known end");
            let from = position(&start, axis).expect("a known start");
            let delta = sub(&axes.geo(axis, to), &axes.geo(axis, from));
            if axes.angular.contains(axis) {
                rotary.insert(axis, delta);
            } else {
                linear.insert(axis, delta);
            }
        }
        let length = match arc {
            Some(arc) => {
                let mut length = self.arc_length(arc, step)?;
                let mut plane: BTreeSet<&str> = [arc.plane.0.as_str(), arc.plane.1.as_str()]
                    .into_iter()
                    .collect();
                plane.extend(arc.helix.iter().map(|(axis, _)| axis.as_str()));
                let others: Vec<&Decimal> = linear
                    .iter()
                    .filter(|(axis, d)| !plane.contains(axis) && !d.is_zero())
                    .map(|(_, d)| d)
                    .collect();
                if !others.is_empty() {
                    let extra = sum_of_squares(others.into_iter());
                    length = path::sqrt(&add(&mul(&length, &length), &extra));
                }
                length
            }
            None => {
                if linear.is_empty() {
                    zero()
                } else {
                    path::sqrt(&sum_of_squares(linear.iter().map(|(_, d)| d)))
                }
            }
        };
        if rapid {
            return self.rapid(step, &linear, &rotary, &length, out);
        }
        if rotary.iter().any(|(_, d)| !d.is_zero()) {
            return skip("rotary-rate", "the feed of a turning axis");
        }
        let feed = self.feed_of(step, None)?;
        out.feed_len = add(&out.feed_len, &length);
        let seconds = self.feed_seconds(step, &feed, &length, &start, &end, arc, out)?;
        out.feed_s = add(&out.feed_s, &seconds);
        Ok(())
    }

    /// The length of an arc (a helix included), in the report units.
    fn arc_length(&self, arc: &Arc, step: &Step) -> R<Decimal> {
        let (ca, cb) = (arc.centre.0.to_f64(), arc.centre.1.to_f64());
        let (sa, sb) = (arc.start.0.to_f64(), arc.start.1.to_f64());
        let (ea, eb) = (arc.end.0.to_f64(), arc.end.1.to_f64());
        let r0 = py_hypot(sa - ca, sb - cb);
        let r1 = py_hypot(ea - ca, eb - cb);
        let mut sweep = sweep_of(arc).abs();
        if let Some(literal) = step.word(path::TURNS_WORD).and_then(|t| t.value.as_ref()) {
            let extra = lex::decimal_of(literal);
            if extra > zero() {
                // The turns come on top of the arc to the end point (Sinumerik), which is a
                // full circle where it ends at its start (840D sl NC programming 2020, p. 106,
                // 189, 205 and 206).
                let part = Arc {
                    full: arc.start == arc.end,
                    ..arc.clone()
                };
                sweep = sweep_of(&part).abs() + 2.0 * PI * extra.to_f64();
            }
        }
        if let Some(turns) = arc.turns {
            sweep = 2.0 * PI * turns as f64;
        }
        let plane = (r0 + r1) / 2.0 * sweep;
        let mut rise = 0.0f64;
        let axes = &self.tracker.axes;
        for (axis, (begin, finish)) in &arc.helix {
            let (begin, finish) = match (begin, finish) {
                (Some(begin), Some(finish)) => (begin, finish),
                _ => return skip("position-unknown", format!("the position of {}", axis)),
            };
            let d = sub(&axes.geo(axis, finish), &axes.geo(axis, begin)).to_f64();
            rise += d * d;
        }
        dec_f((plane * plane + rise).sqrt())
    }
}

/// `re.match(r"^\s*([A-Za-z_]+)\s*(.*)$", written)`: the address and the value of a dwell
/// word written without `=`.
fn dwell_split(text: &str) -> Option<(String, String)> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut at = 0;
    while at < n && lex::py_isspace(chars[at]) {
        at += 1;
    }
    let first = at;
    while at < n && (chars[at].is_ascii_alphabetic() || chars[at] == '_') {
        at += 1;
    }
    if at == first {
        return None;
    }
    let address: String = chars[first..at].iter().collect();
    while at < n && lex::py_isspace(chars[at]) {
        at += 1;
    }
    let rest = &chars[at..];
    let value: String = match rest.iter().position(|c| *c == '\n') {
        None => rest.iter().collect(),
        Some(stop) if stop + 1 == rest.len() => rest[..stop].iter().collect(),
        Some(_) => return None,
    };
    Some((address, value))
}

/// One part of a dwell line template as a pattern: the text literally, `{s}` the number.
fn template_part(part: &str) -> String {
    let mut escaped = String::new();
    for c in part.chars() {
        if c.is_ascii() && !c.is_ascii_alphanumeric() && c != '_' {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped.replace(r"\{s\}", r"([-+]?\d+(?:[.,]\d*)?|[.,]\d+)")
}

// ---------------------------------------------------------------------------
// Geometry
// ---------------------------------------------------------------------------

/// The arc's signed sweep in radians (counter-clockwise positive).
fn sweep_of(arc: &Arc) -> f64 {
    if let Some(sweep) = arc.sweep {
        return radians(sweep);
    }
    let (ca, cb) = (arc.centre.0.to_f64(), arc.centre.1.to_f64());
    let (sa, sb) = (arc.start.0.to_f64(), arc.start.1.to_f64());
    let (ea, eb) = (arc.end.0.to_f64(), arc.end.1.to_f64());
    let t0 = (sb - cb).atan2(sa - ca);
    let t1 = (eb - cb).atan2(ea - ca);
    let full_turn = 2.0 * PI;
    if arc.direction == "ccw" {
        let mut sweep = py_mod(t1 - t0, full_turn);
        if arc.full || sweep == 0.0 {
            sweep = if arc.full { full_turn } else { sweep };
        }
        return sweep;
    }
    let mut sweep = py_mod(t0 - t1, full_turn);
    if arc.full {
        sweep = full_turn;
    }
    -sweep
}

/// A piece whose distance from the centre runs from `r0` to `r1`, split where it crosses the
/// centre: `(length, |r| at the start, |r| at the end)`.
fn split_zero(length: f64, r0: f64, r1: f64) -> Vec<(f64, f64, f64)> {
    if (r0 < 0.0 && 0.0 < r1) || (r1 < 0.0 && 0.0 < r0) {
        let share = r0.abs() / (r0.abs() + r1.abs());
        return vec![
            (length * share, r0.abs(), 0.0),
            (length * (1.0 - share), 0.0, r1.abs()),
        ];
    }
    vec![(length, r0.abs(), r1.abs())]
}

/// The minutes of a piece under constant surface speed, and whether the cap holds on it.
///
/// At the turning centre the speed is what the surface speed gives there, without end, held by
/// the cap alone. So a piece that stays at diameter 0 with no cap has no time gEdit can give
/// (`G96 S100` / `G0 X0` / `G1 Z-5 F0.2`): the block is not estimated, and says why.
fn css_minutes(
    length: f64,
    r0: f64,
    r1: f64,
    feed: f64,
    k: f64,
    cap: Option<f64>,
) -> R<(f64, bool)> {
    if length <= 0.0 {
        return Ok((0.0, false));
    }
    let threshold = match cap {
        Some(cap) => feed * k / cap,
        None => 0.0,
    };
    let (lo, hi) = (py_min(r0, r1), py_max(r0, r1));
    let no_cap = "a feed per revolution at diameter 0 under constant surface speed, and no top \
                  spindle speed is set in the program or on the machine";
    if hi <= threshold {
        let Some(cap) = cap else {
            return skip("feed-unknown", no_cap);
        };
        return Ok((length / cap, true));
    }
    if lo >= threshold {
        return Ok((length * (r0 + r1) / 2.0 / (feed * k), false));
    }
    // Split where the cap starts to hold.
    let Some(cap) = cap else {
        return skip("feed-unknown", no_cap);
    };
    let share = (hi - threshold) / (hi - lo);
    let upper = length * share;
    let lower = length - upper;
    Ok((
        upper * (hi + threshold) / 2.0 / (feed * k) + lower / cap,
        true,
    ))
}

// ---------------------------------------------------------------------------
// The output
// ---------------------------------------------------------------------------

struct Row {
    channel: Option<String>,
    label: String,
    totals: Totals,
    total: bool,
}

/// `(feed, rapid, dwell, tool change, total)` seconds; `None` is "not set".
type Cells = (
    Decimal,
    Option<Decimal>,
    Decimal,
    Option<Decimal>,
    Option<Decimal>,
);

fn time_cells(t: &Totals, params: &Params) -> Cells {
    let rapid = if t.rapid_unset {
        None
    } else {
        Some(t.rapid_s.clone())
    };
    let change = if t.changes != 0 && params.tool_change.is_none() {
        None
    } else {
        let per = params
            .tool_change
            .clone()
            .filter(|value| !value.is_zero())
            .unwrap_or_else(zero);
        Some(mul(&per, &int(t.changes)))
    };
    let total = match (&rapid, &change) {
        (Some(rapid), Some(change)) => Some(add(&add(&add(&t.feed_s, rapid), &t.dwell_s), change)),
        _ => None,
    };
    (t.feed_s.clone(), rapid, t.dwell_s.clone(), change, total)
}

fn skipped_text(t: &Totals) -> String {
    let mut kinds: Vec<&(&'static str, Vec<i64>)> = t.skipped.iter().collect();
    kinds.sort_by_key(|(kind, _)| kind_order(kind));
    kinds
        .iter()
        .map(|(kind, lines)| format!("{} {}", kind, lines_text(lines)))
        .collect::<Vec<_>>()
        .join("; ")
}

/// One CSV field as `csv.writer` writes it (`QUOTE_MINIMAL`, `lineterminator="\n"`).
fn csv_field(text: &str) -> String {
    if text.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

fn render(rows: &[Row], params: &Params, channels: bool, inch: bool) -> Result<String, String> {
    let unit = if inch { "in" } else { "mm" };
    let mut header: Vec<String> = Vec::new();
    if channels {
        header.push("Channel".to_string());
    }
    header.extend([
        "Tool".to_string(),
        format!("Feed length ({})", unit),
        format!("Rapid length ({})", unit),
        "Tool changes".to_string(),
        "Feed time".to_string(),
        "Rapid time".to_string(),
        "Dwell time".to_string(),
        "Tool-change time".to_string(),
        "Total time".to_string(),
        "Not estimated".to_string(),
        "Not estimated, by kind and line".to_string(),
    ]);
    let csv_mode = params.format == "csv";
    if csv_mode {
        header = header
            .into_iter()
            .map(|h| if h.ends_with("time") { h + " (s)" } else { h })
            .collect();
    }
    let show = |value: &Decimal| {
        if csv_mode {
            seconds_text(value)
        } else {
            clock_text(value)
        }
    };
    let shown = |value: &Option<Decimal>| match value {
        Some(value) => show(value),
        None => Ok("not set".to_string()),
    };
    let mut body: Vec<Vec<String>> = Vec::new();
    for row in rows {
        let (feed, rapid, dwell, change, total) = time_cells(&row.totals, params);
        let mut cells: Vec<String> = Vec::new();
        if channels {
            cells.push(row.channel.clone().unwrap_or_default());
        }
        cells.extend([
            row.label.clone(),
            length_text(&row.totals.feed_len, inch)?,
            length_text(&row.totals.rapid_len, inch)?,
            row.totals.changes.to_string(),
            show(&feed)?,
            shown(&rapid)?,
            show(&dwell)?,
            shown(&change)?,
            shown(&total)?,
            row.totals.skipped_count().to_string(),
            skipped_text(&row.totals),
        ]);
        body.push(cells);
    }
    if csv_mode {
        let mut out = String::new();
        for cells in std::iter::once(&header).chain(body.iter()) {
            let fields: Vec<String> = cells.iter().map(|cell| csv_field(cell)).collect();
            out.push_str(&fields.join(","));
            out.push('\n');
        }
        return Ok(out);
    }
    // The table: text left, numbers right, two blanks between the columns.
    let first_number = if channels { 2 } else { 1 };
    let numeric = |i: usize| i >= first_number && i + 1 < header.len();
    let width = |text: &str| text.chars().count();
    let widths: Vec<usize> = (0..header.len())
        .map(|i| {
            body.iter()
                .map(|cells| width(&cells[i]))
                .fold(width(&header[i]), usize::max)
        })
        .collect();
    let line_of = |cells: &[String]| -> String {
        let parts: Vec<String> = cells
            .iter()
            .enumerate()
            .map(|(i, cell)| {
                let pad = " ".repeat(widths[i].saturating_sub(width(cell)));
                if numeric(i) {
                    format!("{}{}", pad, cell)
                } else {
                    format!("{}{}", cell, pad)
                }
            })
            .collect();
        parts
            .join("  ")
            .trim_end_matches(lex::py_isspace)
            .to_string()
    };
    let mut out: Vec<String> = vec![
        line_of(&header),
        widths
            .iter()
            .map(|w| "-".repeat(*w))
            .collect::<Vec<_>>()
            .join("  "),
    ];
    for cells in &body {
        out.push(line_of(cells));
    }
    out.push(String::new());
    out.push(LOWER_BOUND.to_string());
    Ok(out.join("\n") + "\n")
}

fn missing_text(missing: &OrdMap<i64>) -> Vec<String> {
    const ORDER: &str = "XYZABCUVW";
    let mut axes: Vec<&str> = missing
        .keys()
        .filter_map(|key| key.strip_prefix("rapid "))
        .collect();
    axes.sort_by_key(|axis| ORDER.find(axis).unwrap_or(99));
    let mut parts = Vec::new();
    if !axes.is_empty() {
        parts.push(format!("the rapid rate of {}", and_list(&axes)));
    }
    if missing.contains_key("toolChange") {
        parts.push("the tool-change time".to_string());
    }
    if missing.contains_key("units") {
        parts
            .push("the units of the rates (mm or inch), without which no rate is used".to_string());
    }
    parts
}

fn and_list<S: AsRef<str>>(items: &[S]) -> String {
    match items {
        [] => String::new(),
        [one] => one.as_ref().to_string(),
        [head @ .., last] => format!(
            "{} and {}",
            head.iter()
                .map(|s| s.as_ref())
                .collect::<Vec<_>>()
                .join(", "),
            last.as_ref()
        ),
    }
}

fn message_of(
    rows: &[Row],
    walks: &[Walk],
    params: &Params,
    channels: bool,
    note: &str,
    findings: &Findings<Finding>,
) -> Result<String, String> {
    let mut sentences: Vec<String> = Vec::new();
    let totals: Vec<&Row> = rows.iter().filter(|r| r.total).collect();
    let tools = rows
        .iter()
        .filter(|r| !r.total && r.label != NO_TOOL)
        .count();
    if channels {
        let mut parts = Vec::new();
        let mut longest: Option<(Decimal, String)> = None;
        let mut unset = false;
        for row in &totals {
            let total = time_cells(&row.totals, params).4;
            let shown = match &total {
                Some(total) => clock_text(total)?,
                None => "not set".to_string(),
            };
            parts.push(format!(
                "{} {}",
                row.channel.clone().unwrap_or_else(|| "None".to_string()),
                shown
            ));
            match total {
                None => unset = true,
                Some(total) => {
                    if longest.as_ref().is_none_or(|(known, _)| total > *known) {
                        longest = Some((total, row.channel.clone().unwrap_or_default()));
                    }
                }
            }
        }
        sentences.push(format!("Estimated time per channel: {}.", parts.join("; ")));
        if let Some((total, name)) = longest {
            if !unset {
                sentences.push(format!(
                    "The channels run at the same time, so the program takes at least {} ({}).",
                    clock_text(&total)?,
                    name
                ));
            }
        }
    } else if let Some(first) = totals.first() {
        let (feed, rapid, dwell, change, total) = time_cells(&first.totals, params);
        let or_unset = |value: &Option<Decimal>| -> Result<String, String> {
            match value {
                Some(value) => clock_text(value),
                None => Ok("not set".to_string()),
            }
        };
        let pieces = [
            format!("feed {}", clock_text(&feed)?),
            format!("rapid {}", or_unset(&rapid)?),
            format!("dwell {}", clock_text(&dwell)?),
            format!("tool changes {}", or_unset(&change)?),
        ];
        let what = if tools != 0 {
            format!(" for {}", run::count_text(tools as i64, "tool", None))
        } else {
            String::new()
        };
        match total {
            Some(total) => sentences.push(format!(
                "Estimated time {}{}: {}.",
                clock_text(&total)?,
                what,
                pieces.join(", ")
            )),
            None => sentences.push(format!(
                "No total time{} ({}): a machine value is not set in the form.",
                what,
                pieces.join(", ")
            )),
        }
    }
    let mut whole = Totals::new();
    for row in &totals {
        whole.add(&row.totals);
    }
    let skipped = whole.skipped_count();
    if skipped != 0 {
        let mut counts = Vec::new();
        for (kind, one, several) in KINDS {
            let n = whole.skipped_of(kind).map_or(0, Vec::len);
            if n != 0 {
                counts.push(run::count_text(n as i64, one, Some(several)));
            }
        }
        sentences.push(format!(
            "{} not estimated: {}.",
            run::count_text(skipped as i64, "block is", Some("blocks are")),
            counts.join(", ")
        ));
    }
    let mut missing: OrdMap<i64> = OrdMap::new();
    for walk in walks {
        for (key, line) in walk.missing.iter() {
            if !missing.contains_key(key) {
                missing.insert(key, *line);
            }
        }
    }
    if !missing.is_empty() {
        sentences.push(format!(
            "Not set in the form: {}.",
            and_list(&missing_text(&missing))
        ));
    }
    if walks.iter().any(|w| w.rapid_read_straight.is_some()) {
        sentences.push(
            "The kind of rapid move is not set: rapids are timed as straight moves at the rate of the slowest axis."
                .to_string(),
        );
    }
    if whole.clamped != 0 {
        sentences.push(format!(
            "{} timed at the top feed.",
            run::count_text(whole.clamped, "move is", Some("moves are"))
        ));
    }
    if let Some(left_out) = findings.left_out("findings") {
        sentences.push(left_out);
    }
    sentences.push(LOWER_BOUND.to_string());
    sentences.push(note.to_string());
    Ok(sentences.join(" "))
}

fn missing_findings(walks: &[Walk]) -> Vec<Finding> {
    let mut seen: OrdMap<i64> = OrdMap::new();
    for walk in walks {
        for (key, line) in walk.missing.iter() {
            if seen.get(key).is_none_or(|known| *line < *known) {
                seen.insert(key, *line);
            }
        }
    }
    seen.iter()
        .map(|(key, line)| {
            let message = match key {
                "toolChange" => "The tool-change time is not set in the form, so the tool-change time and the total are not set.".to_string(),
                "units" => "The units of the rates (mm or inch) are not set in the form, so neither the rapid rates nor the top feed are used.".to_string(),
                _ => format!(
                    "The rapid rate of {} is not set in the form, so the rapid time and the total are not set.",
                    key.split_once(' ').map_or("", |(_, axis)| axis)
                ),
            };
            Finding {
                line: *line,
                severity: "warning",
                message,
                reason: "value-not-set",
            }
        })
        .collect()
}

/// Why the tracker left a position not known (`_nc_path.UNKNOWN_KINDS`), in plain words.
fn unknown_text(unknowns: &[&path::Unknown], axis: &str, fallback: &str) -> String {
    for unknown in unknowns {
        if !unknown.axes.iter().any(|a| a == axis) {
            continue;
        }
        let text = match unknown.kind {
            "machine-dependent" => format!(
                "the reading of {} depends on the machine, and no machine is chosen",
                axis
            ),
            "expression" => format!("{} is a variable or a calculation", axis),
            "distance-unknown" => {
                format!("whether {} is absolute or incremental is not known", axis)
            }
            "diameter-unknown" => {
                format!("whether {} is a diameter or a radius is not known", axis)
            }
            "incremental-start" => format!(
                "{} moves by an increment from a position that is not known",
                axis
            ),
            "called-program" => format!(
                "{} in a program after the first, before it writes the axis",
                axis
            ),
            "repeat" => format!(
                "the block writes {} beside a straight move, and whether it then runs more than \
                 once is not known",
                unknown.detail.split(" (line").next().unwrap_or("")
            ),
            "frame" => format!("a frame is in force for {}", axis),
            "unknown-code" => format!("a code gEdit does not know moves {}", axis),
            "multi-pass" | "cycle" => format!("a cycle left {} where the control puts it", axis),
            "cycle-position" => format!("{} is a position of the cycle it calls", axis),
            "arc" => format!("an arc gEdit cannot compute ({})", axis),
            "polar" => format!(
                "a polar move whose pole, radius or angle is not known ({})",
                axis
            ),
            _ => continue,
        };
        return text;
    }
    fallback.to_string()
}

/// A dwell code: one with a `dwell` form, one whose feed word is a time (`fNotFeed`), or one
/// that is no cycle and takes a time in seconds (`unit: 'dwell'`).
fn is_dwell(entries: &CodeEntries, entry: &Json) -> bool {
    if cycles::dwell_form_of(Some(entry)).is_some() || entries.of(entry).f_not_feed {
        return true;
    }
    !sets_of(entries, entry).get("cycle").truthy()
        && run::entry_params(Some(entry))
            .iter()
            .any(|p| p.get("unit").as_str() == Some("dwell"))
}

/// The machine sentence: a value whose reading is not known is not estimated.
const MACHINE_WORDS: run::MachineWords = run::MachineWords {
    none: "No machine chosen: a value whose reading depends on the machine is not estimated.",
    unset: "it does not say how it reads numbers, so a value whose reading depends on that is not estimated",
    fallback: Some("numbers are read as written"),
};

fn counts(t: &Totals) -> bool {
    !t.feed_len.is_zero()
        || !t.rapid_len.is_zero()
        || !t.dwell_s.is_zero()
        || t.changes != 0
        || !t.skipped.is_empty()
        || t.rapid_unset
}

fn channel_name(walk: &Walk, groups: &[Group]) -> String {
    groups
        .iter()
        .find(|group| group.channel == walk.channel)
        .map_or_else(|| OUTSIDE_NAME.to_string(), |group| group.name.clone())
}

// ---------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------

/// Runs the command over `lines` with the script context `context`.
pub fn run(context: &Json, lines: &[String]) -> Outcome {
    let setup = match run::prepare(SCRIPT, context, lines, |values, _, _| Params::new(values)) {
        Ok(setup) => setup,
        Err(outcome) => return outcome,
    };
    if setup.codes.is_empty() {
        return Outcome::refused(&format!(
            "{} needs the code database of this control, which tells a rapid from a feed move. Run it from gEdit, which puts the database into the script context.",
            SCRIPT
        ));
    }
    match estimate(&setup) {
        Ok(payload) => Outcome::ok(&payload),
        Err(message) => Outcome::refused(&format!("{}: {}", SCRIPT, message)),
    }
}

fn estimate(setup: &run::Setup<'_, Params>) -> Result<Json, String> {
    let (context, cp, params) = (setup.context, &setup.cp, &setup.params);
    let scope = &setup.scope;
    let note = run::machine_note(&machine::machine_params(context), &MACHINE_WORDS, None);
    // A trailing newline leaves one empty element that is not a line of the program.
    let mut lines: &[String] = setup.lines;
    if lines.len() > 1 && lines.last().is_some_and(|last| last.is_empty()) {
        lines = &lines[..lines.len() - 1];
    }
    let numbers: Vec<i64> = (0..lines.len()).map(|i| scope.first + i as i64).collect();
    let mut findings: Vec<Finding> = Vec::new();
    if scope.unprimed() {
        findings.push(Finding {
            line: scope.first,
            severity: "warning",
            message: "The lines above the selection were not available, so the position, the feed and the speed in force there are not known; the moves that need them are not estimated.".to_string(),
            reason: "selection-unprimed",
        });
    }
    findings.extend(setup.unclosed_data().inside.iter().map(|open| Finding {
        line: open.line,
        severity: "warning",
        message: open.warning("counted"),
        reason: data_entry::UNCLOSED,
    }));
    let groups = setup.channel_groups(lines);
    let mut walks: Vec<Walk> = Vec::new();
    let mut rows: Vec<Row> = Vec::new();
    match &groups {
        None => {
            let mut walk = Walk::new(context, cp, Rc::clone(&setup.codes), params, None);
            walk.walk(&scope.preceding, lines, &numbers)?;
            let mut total = Totals::new();
            for (label, totals) in &walk.rows {
                if label == NO_TOOL && !counts(totals) {
                    continue;
                }
                rows.push(Row {
                    channel: None,
                    label: label.clone(),
                    totals: totals.clone(),
                    total: false,
                });
                total.add(totals);
            }
            rows.push(Row {
                channel: None,
                label: TOTAL.to_string(),
                totals: total,
                total: true,
            });
            walks.push(walk);
        }
        Some(groups) => {
            for group in groups {
                let mut walk = Walk::new(
                    context,
                    cp,
                    Rc::clone(&setup.codes),
                    params,
                    group.channel.clone(),
                );
                walk.walk(&group.preceding, &group.lines, &group.numbers)?;
                let mut total = Totals::new();
                let mut kept: Vec<Row> = Vec::new();
                for (label, totals) in &walk.rows {
                    if label == NO_TOOL && !counts(totals) {
                        continue;
                    }
                    kept.push(Row {
                        channel: Some(group.name.clone()),
                        label: label.clone(),
                        totals: totals.clone(),
                        total: false,
                    });
                    total.add(totals);
                }
                walks.push(walk);
                if group.channel.is_none() && kept.is_empty() {
                    continue;
                }
                rows.extend(kept);
                rows.push(Row {
                    channel: Some(group.name.clone()),
                    label: TOTAL.to_string(),
                    totals: total,
                    total: true,
                });
            }
        }
    }
    for walk in &walks {
        let prefix = match &groups {
            Some(groups) => format!("{}: ", channel_name(walk, groups)),
            None => String::new(),
        };
        for finding in &walk.findings {
            let mut finding = finding.clone();
            finding.message = format!("{}{}", prefix, finding.message);
            findings.push(finding);
        }
    }
    findings.extend(missing_findings(&walks));
    if let Some(assumed) = walks.iter().find_map(|walk| walk.assumed_feed.as_ref()) {
        findings.push(Finding {
            // The code can stand above the selection.
            line: assumed.code_line.max(scope.first),
            severity: "info",
            message: assumed.text("the times of the feed moves are different"),
            reason: "feed-units-assumed",
        });
    }
    findings.sort_by_key(|f| (f.line, if f.severity == "warning" { 0 } else { 1 }));
    let findings = Findings::cut(findings, MAX_FINDINGS);
    let inch = walks.iter().any(|w| w.report_units == "inch")
        && walks.iter().all(|w| w.report_units == "inch");
    let body = render(&rows, params, groups.is_some(), inch)?;
    let message = message_of(&rows, &walks, params, groups.is_some(), &note, &findings)?;
    let listed: Vec<Json> = findings.items.iter().map(Finding::json).collect();
    Ok(script::envelope(&body, Some(&message), Some(&listed)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_lengths_are_written_as_the_script_writes_them() {
        let d = |text: &str| Decimal::parse(text).unwrap();
        assert_eq!(clock_text(&d("75.25")).unwrap(), "1:15.3");
        assert_eq!(clock_text(&d("3723.4")).unwrap(), "1:02:03.4");
        assert_eq!(clock_text(&d("-5")).unwrap(), "-1:59:55.0");
        assert_eq!(seconds_text(&d("75.25")).unwrap(), "75.3");
        assert_eq!(seconds_text(&d("-0.04")).unwrap(), "-0.0");
        assert_eq!(length_text(&d("12.345"), false).unwrap(), "12.35");
        assert_eq!(length_text(&d("0"), true).unwrap(), "0.000");
        assert_eq!(lines_text(&[5, 6, 7, 9, 9, 12]), "5-7, 9, 12");
        assert_eq!(run::thousands(1234567), "1,234,567");
        assert_eq!(csv_field("a, b"), "\"a, b\"");
        assert_eq!(csv_field("q\"q"), "\"q\"\"q\"");
    }

    #[test]
    fn hypot_is_cpythons() {
        assert_eq!(py_hypot(3.0, 4.0), 5.0);
        assert_eq!(py_hypot(0.0, -2.5), 2.5);
        assert_eq!(py_hypot(0.0, 0.0), 0.0);
    }

    #[test]
    fn a_dwell_word_splits_as_the_pattern_does() {
        assert_eq!(
            dwell_split(" P 500"),
            Some(("P".to_string(), "500".to_string()))
        );
        assert_eq!(dwell_split("5"), None);
    }
}
