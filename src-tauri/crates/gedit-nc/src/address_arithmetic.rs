//! Address arithmetic: adds a value to, subtracts it from, multiplies or divides the written
//! values of chosen addresses, and hands the program back with a summary and one finding per
//! block or word it left as written.
//!
//! The port of `address_arithmetic.py`; see that file for the rules and for the reason behind
//! each of them. The rule the command lives by: a block it cannot judge is left as written
//! and listed, never shifted in part. A token of the Python script is here the place of the
//! token in its block (`TokId`: the line of the block, the token of the line), an entry of
//! the code database a reference into the context, a block or a cycle group its place in the
//! run's lists.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::block;
use crate::code_entry::{params_of, CodeEntries, Sets};
use crate::data_entry::DataEntry;
use crate::decimal::{Context, Decimal, Rounding};
use crate::geom;
use crate::in_force::{InForce, Other};
use crate::json::{py_repr, Json, Obj};
use crate::lex::{self, CompiledProfile, Kind, LineState, NumericLiteral, Token};
use crate::machine;
use crate::modal::{self, py_str, ModalInterpreter, Rotary, RotaryState};
use crate::outside::{self, Named};
use crate::re::Regex;
use crate::run::{self, count_text, decimals_param, thousands, Decimals, IsoBelow};
use crate::script::{self, Outcome};
use crate::tap_words::{self, Feeds, How, Source, Taps};
use crate::thread_words;
use crate::unread;
use crate::word_marks::{stored_feed, stored_feed_max};

/// The tool axis a drilling cycle drills along while the plane in force is `XY` (R8).
const TOOL_AXIS: &str = "Z";

/// The parameter units of a cycle value that is no length (`CodeParam.unit`).
const NOT_A_LENGTH: [&str; 3] = ["dwell", "count", "angle"];

/// At most this many findings; the rest are counted in the message.
const MAX_FINDINGS: usize = 500;

/// "As written" keeps the decimals a value was written with and adds at most this many.
const MAX_KEEP_DECIMALS: i64 = 4;

/// How long a block or a word may be in a finding before it is cut.
const QUOTE_LENGTH: usize = 60;

/// The order of the refusal reasons: a block gets the first one.
const BLOCK_REASONS: [&str; 18] = [
    "unknown-code",
    "machine-position",
    "frame",
    "rotary-without-tcp",
    "other-way",
    "cycle-outside",
    "cycle-not-reviewed",
    "cycle-position",
    "cycle-mode",
    "cycle-plane",
    "cycle-expression",
    "cycle-unresolved",
    "cycle-behind-variable",
    "cycle-empty",
    "cycle-level-outside",
    "pole",
    "arc-geometry",
    "not-scaled",
];
const WORD_REASONS: [&str; 12] = [
    "unreadable",
    "word-unread",
    "data",
    "tap-feed",
    "thread-lead",
    "incremental",
    "expression",
    "machine-dependent",
    "count",
    "angle",
    "fk-point",
    "process-value",
];

/// The words besides the FK words an FK block may write.
const FK_OTHER: [&str; 5] = ["F", "M", "RL", "RR", "R0"];
const FK_ELEMENTS: [&str; 5] = ["FL", "FLT", "FC", "FCT", "FSELECT"];
const FK_POLE: &str = "FPOL";
const FK_REFERENCES: [&str; 10] = [
    "RX", "RY", "RPR", "RPA", "RAN", "PAR", "RCCX", "RCCY", "RCCPR", "RCCPA",
];
/// Every other word an FK block writes, none of which a shift changes.
const FK_KEPT: [&str; 34] = [
    "FL", "FLT", "FC", "FCT", "FPOL", "FSELECT", "CLSD", "DR", "R", "LEN", "D", "DP", "CCA", "AN",
    "PR", "PA", "IPR", "IPA", "CCPR", "CCPA", "ICCPR", "ICCPA", "ICCX", "ICCY", "RX", "RY", "RPR",
    "RPA", "RAN", "PAR", "RCCX", "RCCY", "RCCPR", "RCCPA",
];

/// The distances and diameters of a Klartext point pattern (`ROW1 (X+20 Y+20 D+15 ...)`, the `DX` and
/// `DY` of a grid and a frame, the `D` of a circle: TNC 640 cycles, 892905-18, p. 76-79).
const PATTERN_SIZES: [&str; 3] = ["D", "DX", "DY"];

type Refusal = Option<(&'static str, String)>;
type Run2<T> = Result<T, String>;
/// A token of a block: the line of the block, the token of that line.
type TokId = (usize, usize);

/// The axis each arc centre word belongs to (ISO: I is along X, J along Y, K along Z).
fn arc_axis(address: &str) -> Option<&'static str> {
    match address {
        "I" => Some("X"),
        "J" => Some("Y"),
        "K" => Some("Z"),
        _ => None,
    }
}

/// A plane -> its two axes.
fn plane_axes(plane: &str) -> Option<[&'static str; 2]> {
    match plane {
        "XY" => Some(["X", "Y"]),
        "ZX" => Some(["Z", "X"]),
        "YZ" => Some(["Y", "Z"]),
        _ => None,
    }
}

/// The absolute points of a Klartext FK contour, by the axis they are a coordinate of.
fn fk_point_axis(address: &str) -> Option<&'static str> {
    match address {
        "P1X" | "P2X" | "P3X" | "CCX" | "PDX" => Some("X"),
        "P1Y" | "P2Y" | "P3Y" | "CCY" | "PDY" => Some("Y"),
        "P1Z" | "P2Z" | "P3Z" => Some("Z"),
        _ => None,
    }
}

/// The words under `address` that a piece the tokenizer could not cut begins with: the `Y+33.5)` of
/// `(X+25 Y+33.5)`, the `X+25` of `ROW1(X+25`, with an `I` in front where they are distances.
fn begins_with(piece: &str, address: &str) -> bool {
    piece.split(['(', ')']).any(|part| {
        let part = upper(strip(part));
        let value = |part: &str| {
            let value = part.strip_prefix(address)?.chars().next()?;
            (value.is_ascii_digit() || "+-.,Q".contains(value)).then_some(())
        };
        value(&part).is_some() || part.strip_prefix('I').and_then(value).is_some()
    })
}

/// Whether the token is a word under `address` whose value the tokenizer did not read.
fn unread_as(token: &Token, address: &str) -> bool {
    match token.kind {
        Kind::Unknown => begins_with(&token.text, address),
        Kind::Word => addr(token) == address && vt(token).is_empty(),
        _ => false,
    }
}

/// What the summary calls a count of each reason (singular, plural).
fn reason_text(reason: &str) -> (&'static str, Option<&'static str>) {
    match reason {
        "unknown-code" => ("under a code the database does not know", None),
        "machine-position" => ("machine position", Some("machine positions")),
        "frame" => ("inside a frame", None),
        "rotary-without-tcp" => (
            "rotary move without tool centre point control",
            Some("rotary moves without tool centre point control"),
        ),
        "other-way" => (
            "block with something else in force on another way through the program",
            Some("blocks with something else in force on another way through the program"),
        ),
        "cycle-outside" => (
            "cycle partly outside the selection",
            Some("cycles partly outside the selection"),
        ),
        "cycle-not-reviewed" => ("cycle not reviewed", Some("cycles not reviewed")),
        "cycle-position" => (
            "cycle call with positions of its own",
            Some("cycle calls with positions of their own"),
        ),
        "cycle-mode" => ("cycle in another mode", Some("cycles in another mode")),
        "cycle-plane" => (
            "cycle outside the XY plane",
            Some("cycles outside the XY plane"),
        ),
        "cycle-expression" => (
            "cycle with a variable position",
            Some("cycles with a variable position"),
        ),
        "cycle-unresolved" => (
            "cycle whose position depends on the machine",
            Some("cycles whose position depends on the machine"),
        ),
        "cycle-behind-variable" => (
            "cycle behind a variable that the block sets",
            Some("cycles behind a variable that the block sets"),
        ),
        "cycle-empty" => (
            "cycle with an empty position on the tool axis",
            Some("cycles with an empty position on the tool axis"),
        ),
        "cycle-level-outside" => (
            "cycle that starts at the level of the lines above the selection",
            Some("cycles that start at the level of the lines above the selection"),
        ),
        "pole" => (
            "block around a pole that cannot be moved",
            Some("blocks around a pole that cannot be moved"),
        ),
        "arc-geometry" => (
            "arc whose centre or intermediate point cannot be moved",
            Some("arcs whose centre or intermediate point cannot be moved"),
        ),
        "not-scaled" => (
            "block a multiply or divide does not scale",
            Some("blocks a multiply or divide does not scale"),
        ),
        "selection" => (
            "block partly outside the selection",
            Some("blocks partly outside the selection"),
        ),
        "unreadable" => (
            "word that cannot be read",
            Some("words that cannot be read"),
        ),
        "stored-feed" => ("stored feed number", Some("stored feed numbers")),
        "word-unread" => ("word gEdit cannot place", Some("words gEdit cannot place")),
        "data" => ("data word", Some("data words")),
        "thread-lead" => ("lead of a thread", Some("leads of threads")),
        "tap-feed" => ("feed a tap runs at", Some("feeds a tap runs at")),
        "incremental" => ("incremental word", Some("incremental words")),
        "expression" => ("variable or expression", Some("variables or expressions")),
        "machine-dependent" => (
            "word whose reading depends on the machine",
            Some("words whose reading depends on the machine"),
        ),
        "count" => ("count", Some("counts")),
        "angle" => ("angle", Some("angles")),
        "fk-point" => ("FK contour point", Some("FK contour points")),
        "process-value" => (
            "approach or departure size",
            Some("approach or departure sizes"),
        ),
        _ => ("", None),
    }
}

/// What a cascaded finding says about the block that refused its cycle.
fn short_text(reason: &str) -> &'static str {
    match reason {
        "unknown-code" => "a code the database does not know",
        "machine-position" => "a machine position",
        "frame" => "inside a frame",
        "rotary-without-tcp" => "a rotary move without tool centre point control",
        "other-way" => "something else in force on another way through the program",
        "cycle-outside" => "partly outside the selection",
        "cycle-not-reviewed" => "not reviewed",
        "cycle-position" => "positions of its own",
        "cycle-mode" => "another mode",
        "cycle-plane" => "outside the XY plane",
        "cycle-expression" => "a variable position",
        "cycle-unresolved" => "a position whose reading depends on the machine",
        "cycle-behind-variable" => "behind a variable that the block sets",
        "stored-feed" => "a stored feed number",
        "cycle-empty" => "an empty position on the tool axis",
        "cycle-level-outside" => "it starts at the level of the lines above the selection",
        "pole" => "a pole that cannot be moved",
        "arc-geometry" => "an arc that cannot be moved in one piece",
        "not-scaled" => "not scaled",
        _ => "",
    }
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn upper(text: &str) -> String {
    text.to_uppercase()
}

fn strip(text: &str) -> &str {
    lex::py_strip(text)
}

fn rstrip(text: &str) -> &str {
    text.trim_end_matches(lex::py_isspace)
}

fn lstrip(text: &str) -> &str {
    text.trim_start_matches(lex::py_isspace)
}

fn char_len(text: &str) -> usize {
    text.chars().count()
}

/// `a or b`.
fn either<'j>(a: &'j Json, b: &'j Json) -> &'j Json {
    if a.truthy() {
        a
    } else {
        b
    }
}

/// The address of a token, upper case (`(token.address or "").upper()`).
fn addr(token: &Token) -> String {
    upper(token.address.as_deref().unwrap_or(""))
}

/// `token.value_text or ""`.
fn vt(token: &Token) -> &str {
    token.value_text.as_deref().unwrap_or("")
}

fn has(set: &BTreeSet<String>, word: &str) -> bool {
    set.contains(word)
}

fn set_of(words: &[&str]) -> BTreeSet<String> {
    words.iter().map(|word| word.to_string()).collect()
}

fn sorted(set: &BTreeSet<String>) -> Vec<String> {
    set.iter().cloned().collect()
}

/// A decimal as short text, never in exponent form: `Decimal('0.50')` is `'0.5'`.
fn trim(value: &Decimal) -> String {
    if value.is_zero() {
        return "0".to_string();
    }
    value.normalize(Context::DEFAULT).to_plain()
}

/// The decimals `value` needs to be written exactly (in `ctx`, which rounds a longer one).
fn frac_digits(value: &Decimal, ctx: Context) -> i64 {
    let exponent = value.normalize(ctx).exponent();
    if exponent < 0 {
        -exponent
    } else {
        0
    }
}

/// `value == value.to_integral_value()`.
fn is_whole(value: &Decimal) -> bool {
    if value.is_zero() {
        return true;
    }
    let exact = Context::new(value.digit_count().max(1), Rounding::HalfEven);
    value.normalize(exact).exponent() >= 0
}

/// `Z` / `X and Z` / `X, Y and Z`.
fn and_list<S: AsRef<str>>(words: &[S]) -> String {
    match words.len() {
        0 => String::new(),
        1 => words[0].as_ref().to_string(),
        count => {
            let head: Vec<&str> = words[..count - 1].iter().map(AsRef::as_ref).collect();
            format!("{} and {}", head.join(", "), words[count - 1].as_ref())
        }
    }
}

/// A block or a word as written, cut to a length a finding can carry.
fn quote(text: &str) -> String {
    let text = strip(text);
    if char_len(text) > QUOTE_LENGTH {
        let head: String = text.chars().take(QUOTE_LENGTH - 1).collect();
        return format!("{}\u{2026}", rstrip(&head));
    }
    text.to_string()
}

/// Where a word's value stands in the line, or `None` when it cannot be told.
fn value_span(token: &Token) -> Option<(usize, usize)> {
    let value = vt(token);
    if value.is_empty() || !token.text.ends_with(value) {
        return None;
    }
    Some((token.end - char_len(value), token.end))
}

type FunctionValue = (
    Option<&'static str>,
    Option<NumericLiteral>,
    Option<(usize, usize)>,
);

/// A word written with a value function (`Z=AC(3.25)`, `X=IC(2)`): its mode, the number
/// inside and where that number stands, or nothing.
fn function_value(token: &Token) -> FunctionValue {
    let value = vt(token);
    if value.is_empty() || !token.text.ends_with(value) || !rstrip(value).ends_with(')') {
        return (None, None, None);
    }
    let chars: Vec<char> = value.chars().collect();
    let open_at = match chars.iter().position(|c| *c == '(') {
        Some(at) if at > 0 => at,
        _ => return (None, None, None),
    };
    let head: String = chars[..open_at].iter().collect();
    let mode = match upper(strip(&head)).as_str() {
        "AC" => "absolute",
        "IC" => "incremental",
        _ => return (None, None, None),
    };
    let close_at = char_len(rstrip(value)) - 1;
    let inner: String = if close_at > open_at {
        chars[open_at + 1..close_at].iter().collect()
    } else {
        String::new()
    };
    let stripped = strip(&inner);
    let literal = if stripped.is_empty() {
        None
    } else {
        lex::parse_number(stripped)
    };
    let literal = match literal {
        Some(literal) => literal,
        None => return (Some(mode), None, None),
    };
    let base = token.end - chars.len();
    let start = base + open_at + 1 + (char_len(&inner) - char_len(lstrip(&inner)));
    (
        Some(mode),
        Some(literal),
        Some((start, start + char_len(stripped))),
    )
}

/// The arguments of a call as written, with their spans inside `text` (in characters). An
/// empty argument keeps its place; a comma inside a string, a bracket or a nested call does
/// not split.
fn split_arguments(text: &str) -> Vec<(String, usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut depth = 0i64;
    let mut quoted = false;
    let mut start = 0usize;
    let mut push = |start: usize, end: usize| {
        let raw: String = chars[start..end].iter().collect();
        let lead = char_len(&raw) - char_len(lstrip(&raw));
        let stripped = strip(&raw);
        out.push((
            stripped.to_string(),
            start + lead,
            start + lead + char_len(stripped),
        ));
    };
    for (i, c) in chars.iter().enumerate() {
        if quoted {
            quoted = *c != '"';
        } else if *c == '"' {
            quoted = true;
        } else if *c == '(' || *c == '[' {
            depth += 1;
        } else if *c == ')' || *c == ']' {
            depth -= 1;
        } else if *c == ',' && depth == 0 {
            push(start, i);
            start = i + 1;
        }
    }
    push(start, chars.len());
    out
}

// ---------------------------------------------------------------------------
// The form
// ---------------------------------------------------------------------------

/// The run's parameters, checked. A value that cannot be used is an error, not a guess.
struct Params {
    operation: String,
    additive: bool,
    operand: Decimal,
    operand_text: String,
    chosen: Vec<String>,
    arc_centres: bool,
    x_operand: String,
    decimals: Decimals,
    fmt: Json,
}

fn verb_phrase(operation: &str) -> &'static str {
    match operation {
        "add" => "add",
        "subtract" => "subtract",
        "multiply" => "multiply by",
        _ => "divide by",
    }
}

impl Params {
    fn new(values: &Json, profile: &Json) -> Result<Params, String> {
        let given = values.get("operation");
        let operation = if given.is_null() || given.as_str() == Some("") {
            "add"
        } else {
            match given.as_str() {
                Some(text) if matches!(text, "add" | "subtract" | "multiply" | "divide") => text,
                _ => {
                    return Err(format!(
                        "Operation: {} is not add, subtract, multiply or divide.",
                        py_repr(given)
                    ))
                }
            }
        };
        let additive = matches!(operation, "add" | "subtract");

        let raw = values.get("operand");
        if raw.is_null() || raw.as_str() == Some("") {
            return Err(format!(
                "Value: enter the value to {}.",
                verb_phrase(operation)
            ));
        }
        let text = match run::decimal_string(raw) {
            Some(text) => text,
            None => return Err(format!("Value: {} is not a number.", py_repr(raw))),
        };
        let parsed = Decimal::parse(&text)
            .ok_or_else(|| "[<class 'decimal.ConversionSyntax'>]".to_string())?;
        let operand = Decimal::parse(&trim(&parsed)).unwrap_or_else(Decimal::zero);
        let operand_text = trim(&operand);
        if operation == "divide" && operand.is_zero() {
            return Err("Value: a division by zero is not a number.".to_string());
        }
        if operation == "multiply" && operand.is_zero() {
            return Err("Value: multiplying by zero would set every value to zero.".to_string());
        }

        let addresses = values.get("addresses");
        let default = [Json::from("Z")];
        let addresses: &[Json] = match addresses {
            Json::Null => &default,
            Json::Arr(items) if items.iter().all(|a| a.as_str().is_some()) => items,
            _ => return Err("Addresses: expected a list of address letters.".to_string()),
        };
        let mut chosen: Vec<String> = Vec::new();
        for address in addresses {
            let word = upper(strip(address.as_str().unwrap_or("")));
            if word.is_empty() || !word.chars().all(char::is_alphabetic) {
                return Err(format!(
                    "Addresses: {} is not an address.",
                    py_repr(address)
                ));
            }
            if matches!(word.as_str(), "G" | "M" | "N" | "O" | "T") {
                return Err(format!(
                    "Addresses: {} is never changed by this script.",
                    word
                ));
            }
            if !chosen.contains(&word) {
                chosen.push(word);
            }
        }
        if chosen.is_empty() {
            return Err("Addresses: choose at least one address.".to_string());
        }

        let arc = match values.get("arcCentres").as_str() {
            Some(arc) if matches!(arc, "auto" | "yes" | "no") => arc,
            _ => "auto",
        };
        let arc_centres = if arc == "auto" {
            !additive
        } else {
            arc == "yes"
        };
        let x_operand = match values.get("xOperand").as_str() {
            Some(x) if matches!(x, "diameter" | "radius") => x,
            _ => "diameter",
        };
        let decimals = decimals_param(values.get("decimals"), Decimals::Keep)?;

        Ok(Params {
            operation: operation.to_string(),
            additive,
            operand,
            operand_text,
            chosen,
            arc_centres,
            x_operand: x_operand.to_string(),
            decimals,
            fmt: lex::number_format_of(profile),
        })
    }

    /// The operation on one value; `factor` converts the operand (diameter or radius).
    fn apply(&self, value: &Decimal, factor: &Decimal) -> Decimal {
        let ctx = Context::new(80, Rounding::HalfUp);
        match self.operation.as_str() {
            "add" => value.add(&self.operand.mul(factor, ctx), ctx),
            "subtract" => value.sub(&self.operand.mul(factor, ctx), ctx),
            "multiply" => value.mul(&self.operand, ctx),
            _ => {
                let quotient = value.div(&self.operand, ctx).unwrap_or_else(Decimal::zero);
                quotient
                    .quantize(-24, Rounding::HalfUp, ctx)
                    .unwrap_or(quotient)
            }
        }
    }
}

// ---------------------------------------------------------------------------
// What the run knows about the profile and the machine
// ---------------------------------------------------------------------------

type Resolved = (Option<String>, Vec<machine::Reading>);

/// The profile, the database and the machine, read once for the whole run.
struct Setup<'a> {
    profile: &'a Json,
    params: Params,
    axes: BTreeSet<String>,
    linear: BTreeSet<String>,
    arc_addresses: BTreeSet<String>,
    /// Arc centres written as absolute coordinates by the profile (`arcCenterMode`).
    centre_absolute: bool,
    diameter_words: BTreeSet<String>,
    lathe: bool,
    twins: Vec<(String, String)>,
    /// `syntax.blockStartWords`, as [`unread::leaves_words`] reads it.
    leaves_words: bool,
    /// For [`unread::swallowed`].
    names: Option<unread::Names>,
    /// Words of a cycle block that are not arguments of the cycle.
    not_arguments: BTreeSet<String>,
    chosen: BTreeSet<String>,
    /// The arc centres of the chosen axes, added by the `arcCentres` option.
    via_arcs: BTreeSet<String>,
    targets: BTreeSet<String>,
    /// Incremental twins of a chosen axis, and chosen twins.
    twin_targets: BTreeSet<String>,
    words: BTreeSet<String>,
    touches_positions: bool,
    moves_tool_axis: bool,
    /// The linear axes a multiply or divide scales; none for a shift.
    scaled_axes: BTreeSet<String>,
    letters: BTreeSet<String>,
    machine: Json,
    /// `addresses.storedFeedMax`: a feed written as a whole number from 1 to this, without a
    /// point, picks a feed stored on the machine (Okuma `F1` to `F9`); 0 where there is no
    /// such thing.
    stored_feed_max: i64,
    power_on_units: String,
    /// The presets a no-machine result has to agree with.
    presets: Vec<Json>,
    resolved: RefCell<HashMap<(String, bool, String, String), Resolved>>,
}

impl<'a> Setup<'a> {
    /// The run asks for the counts of `address` (`K` of `G83`): it is chosen, and no other
    /// chosen address is a position. Beside an axis or an arc centre, `K` stands for a size.
    fn asks_for_numbers(&self, address: &str) -> bool {
        let position =
            |a: &String| has(&self.axes, a) || has(&self.arc_addresses, a) || self.is_twin(a);
        has(&self.chosen, address) && !self.chosen.iter().any(|a| a != address && position(a))
    }

    fn new(
        context: &'a Json,
        profile: &'a Json,
        codes: &'a [Json],
        params: Params,
        names: Option<unread::Names>,
    ) -> Setup<'a> {
        let addresses = profile.get("addresses");
        let upper_list = |key: &str| -> BTreeSet<String> {
            addresses
                .get(key)
                .items()
                .iter()
                .filter_map(|a| a.as_str())
                .filter(|a| !a.is_empty())
                .map(upper)
                .collect()
        };
        let axes = upper_list("axes");
        let angular = upper_list("angular");
        let linear: BTreeSet<String> = axes.difference(&angular).cloned().collect();
        let arc_addresses = upper_list("arcCenter");
        let diameter_words: BTreeSet<String> = modal::diameter_axes(profile).into_iter().collect();
        let twins = modal::incremental_axes(profile);
        let mut not_arguments = set_of(&["N", "O"]);
        for key in ["tool", "spindle"] {
            if let Some(word) = addresses.get(key).as_str().filter(|a| !a.is_empty()) {
                not_arguments.insert(upper(word));
            }
        }

        let chosen: BTreeSet<String> = params.chosen.iter().cloned().collect();
        let via_arcs: BTreeSet<String> = if params.arc_centres {
            arc_addresses
                .iter()
                .filter(|c| arc_axis(c).is_some_and(|axis| has(&chosen, axis)))
                .filter(|c| !has(&chosen, c))
                .cloned()
                .collect()
        } else {
            BTreeSet::new()
        };
        let targets: BTreeSet<String> = chosen.union(&via_arcs).cloned().collect();
        let twin_targets: BTreeSet<String> = twins
            .iter()
            .filter(|(twin, axis)| has(&chosen, axis) || has(&chosen, twin))
            .map(|(twin, _)| twin.clone())
            .collect();
        let words: BTreeSet<String> = targets.union(&twin_targets).cloned().collect();
        let touches_positions = chosen
            .iter()
            .any(|a| has(&axes, a) || twins.iter().any(|(twin, _)| twin == a));
        let scaled_axes: BTreeSet<String> = if params.additive {
            BTreeSet::new()
        } else {
            linear
                .iter()
                .filter(|a| {
                    has(&chosen, a)
                        || twins
                            .iter()
                            .any(|(twin, axis)| axis == *a && has(&chosen, twin))
                })
                .cloned()
                .collect()
        };

        let machine = machine::machine_params(context);
        let units = machine.get("params").get("units").as_str();
        let power_on_units = match units {
            Some(units) if units == "mm" || units == "inch" => units,
            _ => "mm",
        }
        .to_string();
        let chosen_numbers = machine.get("source").get("numberInput").as_str() == Some("machine");
        let presets = match profile
            .get("machineParams")
            .get("numberInput")
            .get("presets")
        {
            Json::Arr(presets) if !chosen_numbers => presets
                .iter()
                .filter(|p| p.as_obj().is_some() && p.get("value").as_obj().is_some())
                .map(|p| {
                    let mut preset = Obj::new();
                    preset.insert("numberInput", p.get("value").clone());
                    Json::Obj(preset)
                })
                .collect(),
            _ => Vec::new(),
        };
        Setup {
            profile,
            centre_absolute: addresses.get("arcCenterMode").as_str() == Some("absolute"),
            lathe: modal::machine_type_of(profile) == "lathe",
            moves_tool_axis: has(&chosen, TOOL_AXIS),
            letters: motion_letters(codes),
            params,
            axes,
            linear,
            arc_addresses,
            diameter_words,
            twins,
            not_arguments,
            chosen,
            via_arcs,
            targets,
            twin_targets,
            words,
            touches_positions,
            scaled_axes,
            machine,
            stored_feed_max: stored_feed_max(profile),
            leaves_words: unread::leaves_words(profile),
            names,
            power_on_units,
            presets,
            resolved: RefCell::new(HashMap::new()),
        }
    }

    fn resolve(&self, literal: &NumericLiteral, class: &str, units: &str) -> Resolved {
        let key = (
            literal.raw.clone(),
            literal.has_point,
            class.to_string(),
            units.to_string(),
        );
        if let Some(found) = self.resolved.borrow().get(&key) {
            return found.clone();
        }
        let found =
            machine::resolve_value(literal, Some(class), &self.machine, self.profile, units);
        self.resolved.borrow_mut().insert(key, found.clone());
        found
    }

    /// The axis an incremental twin moves (`U` -> `X`).
    fn twin_of(&self, address: &str) -> Option<&str> {
        self.twins
            .iter()
            .find(|(twin, _)| twin == address)
            .map(|(_, axis)| axis.as_str())
    }

    fn is_twin(&self, address: &str) -> bool {
        self.twin_of(address).is_some()
    }
}

/// Why a position is left under `G91`.
const INCREMENTAL_HERE: &str =
    "the distance mode is incremental here, so a shift does not apply to it";

/// The letters the database writes its moves with: `G` on the ISO dialects, none on Klartext.
fn motion_letters(codes: &[Json]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for entry in codes {
        let code = match entry.get("code").as_str() {
            Some(code) if entry.get("group").as_str() == Some("motion") => code,
            _ => continue,
        };
        let mut chars = code.chars();
        if let (Some(first), Some(second)) = (chars.next(), chars.next()) {
            // A tool change that counts as a move (Brother `M6`) makes no `M` code one.
            let machine = first.eq_ignore_ascii_case(&'M');
            if first.is_alphabetic() && second.is_ascii_digit() && !machine {
                out.insert(upper(&first.to_string()));
            }
        }
    }
    out
}

fn sets_of<'a: 'e, 'e>(entries: &CodeEntries<'a>, entry: &'e Json) -> Sets<'e> {
    entries.of(entry).sets
}

fn param_named<'j>(entry: &'j Json, address: &str) -> Option<&'j Json> {
    let wanted = upper(address);
    params_of(entry).find(|param| {
        param
            .get("address")
            .as_str()
            .is_some_and(|written| upper(written) == wanted)
    })
}

/// `modal::position_of` of a parameter that may be missing.
fn position(param: Option<&Json>) -> Option<&str> {
    param.and_then(modal::position_of)
}

/// The axis a parameter of one of `codes` is a coordinate of (`CodeParam.axis`), or `None`.
fn param_axis(codes: &[&Json], address: &str) -> Option<String> {
    for entry in codes {
        if let Some(axis) = param_named(entry, address)
            .and_then(|param| param.get("axis").as_str())
            .filter(|axis| !axis.is_empty())
        {
            return Some(upper(axis));
        }
    }
    None
}

/// The code of a parameter of `codes` that is a coordinate of an axis and belongs to no arc;
/// `None` for an arc's point or any other word.
fn point_owner(entries: &CodeEntries, codes: &[&Json], address: &str) -> Option<String> {
    for entry in codes {
        let axis = param_named(entry, address)
            .and_then(|param| param.get("axis").as_str())
            .filter(|axis| !axis.is_empty());
        if axis.is_some() {
            return if sets_of(entries, entry).text("path") == Some("arc") {
                None
            } else {
                Some(code_of(Some(entry), "the cycle"))
            };
        }
    }
    None
}

/// Whether anybody reviewed the entry's parameters for R8: at least one carries a role.
fn reviewed(entry: &Json) -> bool {
    params_of(entry).any(|param| modal::position_of(param).is_some())
}

/// A reviewed cycle parameter that is no position and may be a length (NC-16).
fn is_cycle_value(param: Option<&Json>) -> bool {
    match param {
        Some(param) if param.as_obj().is_some() => {
            modal::position_of(param) == Some("none")
                && !param
                    .get("unit")
                    .as_str()
                    .is_some_and(|unit| NOT_A_LENGTH.contains(&unit))
        }
        _ => false,
    }
}

/// The axis a length parameter lies along, `plane` for one in the working plane, or `None`.
fn length_along(param: Option<&Json>) -> Option<String> {
    let value = param?.get("lengthAlong").as_str()?;
    if value == "plane" {
        return Some(value.to_string());
    }
    let mut chars = value.chars();
    match (chars.next(), chars.next()) {
        (Some(letter), None) if letter.is_alphabetic() => Some(upper(value)),
        _ => None,
    }
}

/// A value written as a plain number that is zero; a variable or an expression is not.
fn is_zero(literal: Option<&NumericLiteral>) -> bool {
    literal.is_some_and(|literal| lex::decimal_of(literal).is_zero())
}

/// A count of a two-block cycle that packs several values into one number (the `G76` `P` of
/// the first block): a value of the cycle, left and listed.
fn is_packed_count(entry: &Json, param: Option<&Json>) -> bool {
    let param = match param {
        Some(param) if param.as_obj().is_some() => param,
        _ => return false,
    };
    if param.get("unit").as_str() != Some("count") || !modal::declares_blocks(entry) {
        return false;
    }
    let address = if param.get("address").truthy() {
        upper(&py_str(param.get("address")))
    } else {
        String::new()
    };
    upper(&code_of(Some(entry), "the cycle")) == "G76"
        && address == "P"
        && matches!(param.get("block"), Json::Int(1))
}

fn code_of(entry: Option<&Json>, fallback: &str) -> String {
    match entry.and_then(|entry| entry.get("code").as_str()) {
        Some(code) if !code.is_empty() => code.to_string(),
        _ => fallback.to_string(),
    }
}

fn name_of(entry: &Json) -> String {
    code_of(Some(entry), "the cycle")
}

/// T093: a DEF-active cycle whose parameters the run judges (Klartext cycle 20).
fn is_def_active(entries: &CodeEntries, entry: &Json) -> bool {
    entry.get("group").as_str() == Some("cycle")
        && !sets_of(entries, entry).get("cycle").truthy()
        && params_of(entry).next().is_some()
}

/// T093: the cycles that read a DEF-active cycle's values (`CodeEntry.usedBy`, upper case).
fn used_by(entry: &Json) -> Vec<String> {
    entry
        .get("usedBy")
        .items()
        .iter()
        .filter_map(|code| code.as_str())
        .filter(|code| !code.is_empty())
        .map(upper)
        .collect()
}

/// T009: the length parameters of a code and the axis each lies along, in declared order.
fn pass_lengths(entry: Option<&Json>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let entry = match entry {
        Some(entry) => entry,
        None => return out,
    };
    for param in params_of(entry) {
        let along = match length_along(Some(param)) {
            Some(along) => along,
            None => continue,
        };
        if let Some(address) = param.get("address").as_str().filter(|a| !a.is_empty()) {
            let address = upper(address);
            if !out.iter().any(|(known, _)| *known == address) {
                out.push((address, along));
            }
        }
    }
    out
}

fn along_of<'l>(lengths: &'l [(String, String)], address: &str) -> Option<&'l str> {
    lengths
        .iter()
        .find(|(known, _)| known == address)
        .map(|(_, along)| along.as_str())
}

fn same(a: &Json, b: &Json) -> bool {
    std::ptr::eq(a, b)
}

// ---------------------------------------------------------------------------
// One block
// ---------------------------------------------------------------------------

/// One line of the program: its text, its tokens, its number in the document.
struct Line {
    index: usize,
    number: i64,
    chars: Vec<char>,
    tokens: Vec<Token>,
    inside: bool,
    /// The line stands in a data entry (Fanuc `G10 L52` … `G11`): its words are data.
    data: bool,
    /// The words that belong to a code of the block (`ownWords`, Klartext `M103 F20`), by their
    /// place, with the code.
    owners: HashMap<usize, String>,
}

impl Line {
    fn text(&self) -> String {
        self.chars.iter().collect()
    }

    fn slice(&self, start: usize, end: usize) -> String {
        let end = end.min(self.chars.len());
        let start = start.min(end);
        self.chars[start..end].iter().collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ArgKind {
    Word,
    Q,
    Call,
}

/// A value a cycle block writes: a word, a Klartext Q parameter or a call argument.
#[derive(Clone)]
struct Arg {
    name: String,
    text: String,
    literal: Option<NumericLiteral>,
    /// The line of the block the value stands in.
    line: usize,
    span: Option<(usize, usize)>,
    token: Option<TokId>,
    kind: ArgKind,
    /// The place of a call argument (1-based).
    position: usize,
}

/// A modal length in force (`RNDM=2`): its address, the value as written, its line, the axis
/// it lies along and its code.
#[derive(Clone)]
struct ModalLength {
    address: String,
    written: String,
    line: i64,
    along: String,
}

/// What one block says: its codes, its values, and what this run makes of them.
struct Block<'a> {
    lines: Vec<Line>,
    inside: bool,
    /// (entry, token kind, token) of every code the block writes, in written order.
    entries: Vec<(&'a Json, Kind, TokId)>,
    /// The first code under a move letter the database does not know.
    unknown: Option<String>,
    /// A cycle definition whose number the database does not know (`CYCL DEF 251`).
    generic_cycle: Option<String>,
    /// Value words that are not codes.
    words: Vec<TokId>,
    /// Klartext `Q203=+0` parameters.
    q_args: Vec<Arg>,
    /// (entry or none, call token) of every call.
    calls: Vec<(Option<&'a Json>, TokId)>,
    modal_keyword: bool,
    call_entries: Vec<&'a Json>,
    opens_frame: bool,
    refusal: Refusal,
    /// (line of the block, start, end, text).
    edits: Vec<(usize, usize, usize, String)>,
    word_findings: Vec<(i64, &'static str, String)>,
    notes: Vec<(i64, String)>,
    rounded_back: i64,
    changed: i64,
    cycle_changed: i64,
    arc_changed: i64,
    group: Option<usize>,
    tilt_words: Vec<String>,
    tilt_turned: BTreeSet<String>,
    tilt_pending: BTreeSet<String>,
    tilt_moves: bool,
    tilt_tool: (BTreeSet<String>, BTreeSet<String>),
    pole_set: bool,
    keyword_values: Vec<(&'a Json, TokId)>,
    modal_before: Vec<ModalLength>,
    word_cycle: bool,
    /// Words the run leaves as written for a reason of their own: (reason, message).
    kept: HashMap<TokId, (&'static str, String)>,
}

impl<'a> Block<'a> {
    fn new(lines: Vec<Line>) -> Block<'a> {
        let inside = lines[0].inside;
        Block {
            lines,
            inside,
            entries: Vec::new(),
            unknown: None,
            generic_cycle: None,
            words: Vec::new(),
            q_args: Vec::new(),
            calls: Vec::new(),
            modal_keyword: false,
            call_entries: Vec::new(),
            opens_frame: false,
            refusal: None,
            edits: Vec::new(),
            word_findings: Vec::new(),
            notes: Vec::new(),
            rounded_back: 0,
            changed: 0,
            cycle_changed: 0,
            arc_changed: 0,
            group: None,
            tilt_words: Vec::new(),
            tilt_turned: BTreeSet::new(),
            tilt_pending: BTreeSet::new(),
            tilt_moves: false,
            tilt_tool: (BTreeSet::new(), BTreeSet::new()),
            pole_set: false,
            keyword_values: Vec::new(),
            modal_before: Vec::new(),
            word_cycle: false,
            kept: HashMap::new(),
        }
    }

    fn number(&self) -> i64 {
        self.lines[0].number
    }

    fn tok(&self, id: TokId) -> &Token {
        &self.lines[id.0].tokens[id.1]
    }

    fn as_written(&self) -> String {
        quote(&self.lines[0].text())
    }

    fn codes(&self) -> Vec<&'a Json> {
        self.entries.iter().map(|(entry, _, _)| *entry).collect()
    }

    /// The value words of the block, with their places.
    fn word_tokens(&self) -> impl Iterator<Item = (TokId, &Token)> {
        self.words.iter().map(move |id| (*id, self.tok(*id)))
    }

    /// The words and the calls behind the assignment to a variable (`V1=5 Z5.`, 5d-68).
    fn behind_assignment(&self) -> HashSet<TokId> {
        let lines = self.lines.iter().enumerate();
        lines
            .flat_map(|(li, line)| {
                let places = unread::behind_assignment(&line.tokens);
                places.into_iter().map(move |at| (li, at))
            })
            .collect()
    }

    /// Which block of a two-block cycle this block is.
    fn cycle_block(&self) -> Option<i64> {
        let codes = self.codes();
        let tokens: Cow<[Token]> = if self.lines.len() == 1 {
            Cow::Borrowed(&self.lines[0].tokens)
        } else {
            Cow::Owned(
                self.lines
                    .iter()
                    .flat_map(|line| line.tokens.iter().cloned())
                    .collect(),
            )
        };
        modal::block_cycle_of(&codes, &tokens)
    }

    /// Forgets every change: the block is left as written.
    fn clear(&mut self) {
        self.edits.clear();
        self.word_findings.clear();
        self.notes.clear();
        self.rounded_back = 0;
        self.changed = 0;
        self.cycle_changed = 0;
        self.arc_changed = 0;
    }

    /// The addresses of the block's value words, upper case.
    fn addresses(&self) -> HashSet<String> {
        self.word_tokens().map(|(_, token)| addr(token)).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GroupKind {
    Modal,
    Single,
    Call,
    Define,
    Undefined,
    Macro,
    Active,
    Pole,
    Pass,
    /// The level the drilling cycles return to (Okuma `G71`), with the cycles that use it.
    Level,
}

/// A cycle and the blocks that run it: moved together or not at all.
struct Group<'a> {
    kind: GroupKind,
    entry: Option<&'a Json>,
    line: i64,
    /// The places of its blocks in the run's list.
    members: Vec<usize>,
    linked: Vec<usize>,
}

/// A keyword and the number behind it as one code, when the database knows it.
fn joined_code<'a>(
    entry_of: &dyn Fn(&str) -> Option<&'a Json>,
    name: &str,
    number: Option<&str>,
) -> Option<String> {
    let number = number?;
    let joined = format!("{} {}", name, number);
    if entry_of(&joined).is_some() {
        return Some(joined);
    }
    if let Some((whole, part)) = number.split_once('.') {
        let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
        if digits(whole) && digits(part) {
            let joined = format!("{} {}", name, whole);
            if entry_of(&joined).is_some() {
                return Some(joined);
            }
        }
    }
    None
}

/// Whether the arguments of a call written as `text` (behind its `name`) hold a digit.
fn has_number(text: &str, name: &str) -> bool {
    text.chars()
        .skip(char_len(name))
        .any(|c| c.is_ascii_digit())
}

/// Fills in what the block writes, from its tokens and the database.
fn read_block<'a>(
    block: &mut Block<'a>,
    entries: &CodeEntries<'a>,
    entry_of: &dyn Fn(&str) -> Option<&'a Json>,
    letters: &BTreeSet<String>,
) {
    for li in 0..block.lines.len() {
        let count = block.lines[li].tokens.len();
        let mut consumed: Option<usize> = None;
        let mut i = 0;
        while i < count {
            let token = &block.lines[li].tokens[i];
            match token.kind {
                Kind::Word => {
                    let address = addr(token);
                    if !address.is_empty() && consumed != Some(i) {
                        let value = vt(token);
                        let assignment = modal::is_assignment(token);
                        let entry = if !value.is_empty() && !assignment {
                            entry_of(&format!("{}{}", address, value))
                        } else {
                            None
                        };
                        if let Some(entry) = entry {
                            block.entries.push((entry, Kind::Word, (li, i)));
                        } else if !value.is_empty() && has(letters, &address) && !assignment {
                            if block.unknown.is_none() {
                                block.unknown = Some(strip(&token.text).to_string());
                            }
                        } else {
                            block.words.push((li, i));
                        }
                    }
                }
                Kind::Call => {
                    let entry = entry_of(token.address.as_deref().unwrap_or(""));
                    block.calls.push((entry, (li, i)));
                    if let Some(entry) = entry {
                        block.entries.push((entry, Kind::Call, (li, i)));
                    }
                }
                Kind::Keyword => {
                    let name = match token.address.as_deref() {
                        Some(address) if !address.is_empty() => address.to_string(),
                        _ => token.text.clone(),
                    };
                    let mut number = token.value_text.clone();
                    let mut behind: Option<usize> = None;
                    if number.is_none() {
                        let rest = block.lines[li].tokens.iter().enumerate().skip(i + 1);
                        for (j, next) in rest {
                            if next.kind == Kind::Whitespace {
                                continue;
                            }
                            if next.kind == Kind::Word
                                && next.address.is_none()
                                && next.value_text.is_some()
                            {
                                number = next.value_text.clone();
                                behind = Some(j);
                            }
                            break;
                        }
                    }
                    let joined = joined_code(entry_of, &name, number.as_deref());
                    let entry = match &joined {
                        Some(joined) => entry_of(joined),
                        None => entry_of(&name),
                    };
                    if let Some(entry) = entry {
                        block.entries.push((entry, Kind::Keyword, (li, i)));
                        if joined.is_none()
                            && number.is_some()
                            && param_named(entry, &name).is_some()
                        {
                            // The keyword's own number (`CHF 2`), behind it or in its token.
                            block
                                .keyword_values
                                .push((entry, (li, behind.unwrap_or(i))));
                        }
                        if entry.get("group").as_str() == Some("cycle") {
                            if joined.is_none() && behind.is_some() {
                                block.generic_cycle =
                                    Some(format!("{} {}", name, number.as_deref().unwrap_or("")));
                            }
                            if sets_of(entries, entry).text("cycle") == Some("call-modal-next") {
                                block.modal_keyword = true;
                            }
                        }
                    }
                    if behind.is_some() {
                        consumed = behind;
                    }
                }
                Kind::Variable => {
                    // Klartext writes a cycle parameter as `Q203=+0`.
                    let tokens = &block.lines[li].tokens;
                    let mut j = i + 1;
                    while j < count && tokens[j].kind == Kind::Whitespace {
                        j += 1;
                    }
                    if j < count
                        && tokens[j].kind == Kind::Operator
                        && strip(&tokens[j].text) == "="
                    {
                        let mut k = j + 1;
                        while k < count && tokens[k].kind == Kind::Whitespace {
                            k += 1;
                        }
                        let end = unread::formula_end(tokens, k);
                        let values: Vec<usize> = (k..end)
                            .filter(|at| tokens[*at].kind != Kind::Whitespace)
                            .collect();
                        if let (Some(first_at), Some(last_at)) = (values.first(), values.last()) {
                            let first = &tokens[*first_at];
                            let last = &tokens[*last_at];
                            let mut literal = None;
                            let mut span = None;
                            if values.len() == 1
                                && first.kind == Kind::Word
                                && first.address.is_none()
                                && first.value.is_some()
                            {
                                literal = first.value.clone();
                                span = Some((first.start, first.end));
                            }
                            let text = block.lines[li].slice(first.start, last.end);
                            let arg = Arg {
                                name: upper(strip(&token.text)),
                                text,
                                literal,
                                line: li,
                                span,
                                token: Some((li, *first_at)),
                                kind: ArgKind::Q,
                                position: 0,
                            };
                            block.q_args.push(arg);
                        }
                        i = end;
                        continue;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
}

/// The blocks of `lines` as `read_block` reads them, without the modal state (the FK
/// contours of a selection, read before its blocks are judged).
fn blocks_of<'a>(
    lines: &[String],
    first_number: i64,
    mut state: Option<LineState>,
    cp: &CompiledProfile,
    entries: &CodeEntries<'a>,
    entry_of: &dyn Fn(&str) -> Option<&'a Json>,
    letters: &BTreeSet<String>,
) -> Vec<Block<'a>> {
    let mut out: Vec<Block<'a>> = Vec::new();
    let mut pending: Vec<Line> = Vec::new();
    for (index, text) in lines.iter().enumerate() {
        let head = lex::continues_block(text, cp);
        let continued = state.is_some_and(|state| state.continuation) || head;
        if !pending.is_empty() && !continued {
            out.push(Block::new(std::mem::take(&mut pending)));
        }
        let chars: Vec<char> = text.chars().collect();
        let (tokens, next) = lex::tokenize_chars(&chars, cp, state);
        state = Some(next);
        pending.push(Line {
            index,
            number: first_number + index as i64,
            chars,
            tokens,
            inside: true,
            data: false,
            owners: HashMap::new(),
        });
    }
    if !pending.is_empty() {
        out.push(Block::new(pending));
    }
    for block in &mut out {
        read_block(block, entries, entry_of, letters);
    }
    out
}

/// A block number as written (`12`, `+12`), or `None`.
fn number_of(text: Option<&str>) -> Option<i128> {
    let text = strip(text.unwrap_or(""));
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let bytes = digits.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut cleaned = String::new();
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'_' {
            let between = i > 0
                && bytes[i - 1].is_ascii_digit()
                && bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
            if !between {
                return None;
            }
        } else if b.is_ascii_digit() {
            cleaned.push(*b as char);
        } else {
            return None;
        }
    }
    let value: i128 = cleaned.parse().ok()?;
    Some(if negative { -value } else { value })
}

/// The number a block is written with (Klartext `12 FL …`), or `None`.
fn klartext_number(block: &Block) -> Option<i128> {
    block.lines[0]
        .tokens
        .iter()
        .find(|token| token.kind == Kind::BlockNumber)
        .and_then(|token| number_of(token.value_text.as_deref()))
}

/// The block numbers the relative references of an FK block name (`RX 3`, `RCCX12`); `None`
/// for a reference whose number cannot be read.
fn fk_references(block: &Block) -> Vec<Option<i128>> {
    let mut out = Vec::new();
    for line in &block.lines {
        let tokens: Vec<&Token> = line
            .tokens
            .iter()
            .filter(|t| t.kind != Kind::Whitespace)
            .collect();
        for (i, token) in tokens.iter().enumerate() {
            if token.kind != Kind::Word || !FK_REFERENCES.contains(&addr(token).as_str()) {
                continue;
            }
            if !vt(token).is_empty() {
                out.push(number_of(token.value_text.as_deref()));
                continue;
            }
            match tokens.get(i + 1) {
                Some(next)
                    if next.kind == Kind::Word
                        && next.address.is_none()
                        && !vt(next).is_empty() =>
                {
                    out.push(number_of(next.value_text.as_deref()))
                }
                _ => out.push(None),
            }
        }
    }
    out
}

/// `\bF(?:L|LT|C|CT|SELECT|POL)\b`, case ignored: a quick look whether a line may hold an FK
/// block or an FPOL at all.
fn fk_text(line: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    const TAILS: [&str; 6] = ["L", "LT", "C", "CT", "SELECT", "POL"];
    for at in 0..chars.len() {
        if !chars[at].eq_ignore_ascii_case(&'F') || (at > 0 && word(chars[at - 1])) {
            continue;
        }
        for tail in TAILS {
            let end = at + 1 + tail.len();
            if end > chars.len() {
                continue;
            }
            let matches = tail
                .chars()
                .zip(&chars[at + 1..end])
                .all(|(wanted, found)| found.eq_ignore_ascii_case(&wanted));
            if matches && (end == chars.len() || !word(chars[end])) {
                return true;
            }
        }
    }
    false
}

// ---------------------------------------------------------------------------
// The run
// ---------------------------------------------------------------------------

/// One finding: (line, severity, message, reason).
type Row = (i64, &'static str, String, &'static str);

/// The findings of a run, at most [`MAX_FINDINGS`].
type Findings = run::Findings<Row>;

fn findings_json(findings: &Findings) -> Vec<Json> {
    findings
        .items
        .iter()
        .map(|(line, severity, message, reason)| {
            let mut finding = Obj::new();
            finding.insert("line", Json::Int(*line));
            finding.insert("severity", Json::from(*severity));
            finding.insert("message", Json::from(message.as_str()));
            finding.insert("reason", Json::from(*reason));
            Json::Obj(finding)
        })
        .collect()
}

/// A value the run would change, or why it leaves it.
enum Out {
    Edit {
        line: usize,
        start: usize,
        end: usize,
        text: String,
        rounded: bool,
        written: String,
        is_cycle: bool,
    },
    Skip {
        line: usize,
        reason: &'static str,
        message: String,
        written: String,
    },
    Same,
    /// A result that rounded back to the word as written (D4-5).
    SameNoted {
        line: usize,
        written: String,
    },
}

impl Out {
    fn skip(line: usize, reason: &'static str, message: String, written: &str) -> Out {
        Out::Skip {
            line,
            reason,
            message,
            written: written.to_string(),
        }
    }

    fn is_edit(&self) -> bool {
        matches!(self, Out::Edit { .. })
    }

    /// `(reason, message, written)` of a skip.
    fn skipped(&self) -> Option<(&'static str, &str, &str)> {
        match self {
            Out::Skip {
                reason,
                message,
                written,
                ..
            } => Some((reason, message, written)),
            _ => None,
        }
    }

    /// A skip that keeps a cycle or an arc from moving in one piece.
    fn blocks_piece(&self) -> bool {
        self.skipped().is_some_and(|(reason, _, _)| {
            matches!(
                reason,
                "expression" | "machine-dependent" | "unreadable" | "word-unread"
            )
        })
    }
}

/// `message.split(": ", 1)[-1]`.
fn after_colon(message: &str) -> &str {
    match message.split_once(": ") {
        Some((_, rest)) => rest,
        None => message,
    }
}

/// One FK contour of the run's lines.
struct Section {
    members: Vec<i64>,
    outside: bool,
    refs: Vec<Option<i128>>,
    classified: bool,
    moves: Option<&'static str>,
}

struct FkPole {
    number: i64,
    classified: bool,
    sections: Vec<usize>,
    outside: bool,
}

type FkContours = (HashMap<i64, Option<&'static str>>, HashMap<i64, bool>);

/// A geometry role of a word: `(mode, axis)`.
type Geometry = (&'static str, String);

/// Walks the program once, judges every block, then settles the cycles.
struct Run<'a> {
    setup: Setup<'a>,
    cp: &'a CompiledProfile,
    interp: ModalInterpreter<'a>,
    blocks: Vec<Block<'a>>,
    groups: Vec<Group<'a>>,
    iso_group: Option<usize>,
    defined: Option<usize>,
    /// T093: the DEF-active cycle in force for each cycle that reads it, by code.
    served: HashMap<String, usize>,
    modal_call: bool,
    mcall: Option<usize>,
    macro_group: Option<usize>,
    macro_modal_group: Option<String>,
    /// The cycle group of the program that runs after every move (`MODIN`, `MCALL L100`).
    program_group: Option<usize>,
    pole: Option<usize>,
    /// The group of the return level in force (`returnLevel`: Okuma `G71`).
    level_group: Option<usize>,
    rotary: RotaryState,
    /// Codes the database lacks, met in blocks the run had nothing to change in: (code,
    /// first line, blocks).
    unknown_seen: Vec<(String, i64, i64)>,
    /// The first lines of the blocks with a code the database lacks.
    unknown_lines: HashSet<i64>,
    /// The blocks inside the run that call a program or a program part.
    calls_seen: Vec<(i64, String)>,
    call_rules: Vec<Regex>,
    pass_entry: Option<&'a Json>,
    /// address -> (literal, as written, line).
    pass_values: HashMap<String, (Option<NumericLiteral>, String, i64)>,
    pass_group: Option<usize>,
    motion_entry: Option<&'a Json>,
    modal_lengths: Vec<ModalLength>,
    level_above: bool,
    level_inside: bool,
    /// The point pattern of the run in force that writes a surface of its own: its line.
    surface: Option<i64>,
    /// The cycle groups of the run whose surface such a pattern adds to, with its line (5a-68).
    on_surface: Vec<(usize, i64)>,
    is_selection: bool,
    following: Option<Vec<String>>,
    /// The feeds that a tap runs at although they stand outside its block, by their place.
    tap_feeds: Taps,
    /// The part in the ISO dialect below the selection, where the reading ends.
    iso_below: Option<IsoBelow>,
    fk_open_above: bool,
    fpol_above: bool,
    numbers_above: HashSet<i128>,
    end_state: Option<LineState>,
    selection_lines: Vec<String>,
    selection_first: i64,
    selection_state: Option<LineState>,
    fk: RefCell<Option<FkContours>>,
    /// The data entry mode at the line read last, `None` where the profile has none.
    data_entry: Option<DataEntry>,
    /// What is in force on the ways that do not follow the text.
    in_force: InForce<'a>,
    /// The first changed block that runs another way if its program starts again, and the warning.
    starts_again: Option<(i64, String)>,
    /// The first code above the selection that the database does not know, and its line.
    unknown_above: Vec<(String, i64)>,
    /// The first and the last line of the selection.
    selected: (i64, i64),
}

impl<'a> Run<'a> {
    fn new(setup: Setup<'a>, cp: &'a CompiledProfile, entries: Rc<CodeEntries<'a>>) -> Run<'a> {
        let rotary = RotaryState::new(setup.profile);
        Run {
            setup,
            cp,
            interp: ModalInterpreter::with_entries(Some(cp), entries),
            blocks: Vec::new(),
            groups: Vec::new(),
            iso_group: None,
            defined: None,
            served: HashMap::new(),
            modal_call: false,
            mcall: None,
            macro_group: None,
            macro_modal_group: None,
            program_group: None,
            pole: None,
            level_group: None,
            rotary,
            unknown_seen: Vec::new(),
            unknown_lines: HashSet::new(),
            calls_seen: Vec::new(),
            call_rules: geom::call_rules(&cp.patterns),
            pass_entry: None,
            pass_values: HashMap::new(),
            pass_group: None,
            motion_entry: None,
            modal_lengths: Vec::new(),
            level_above: false,
            level_inside: false,
            surface: None,
            on_surface: Vec::new(),
            is_selection: false,
            following: None,
            tap_feeds: Taps::default(),
            iso_below: None,
            fk_open_above: false,
            fpol_above: false,
            numbers_above: HashSet::new(),
            end_state: None,
            selection_lines: Vec::new(),
            selection_first: 1,
            selection_state: None,
            fk: RefCell::new(None),
            data_entry: DataEntry::of(cp),
            in_force: InForce::default(),
            starts_again: None,
            unknown_above: Vec::new(),
            selected: (1, i64::MAX),
        }
    }

    /// Whether the next line, with these tokens, stands in a data entry.
    fn is_data(&mut self, tokens: &[Token]) -> bool {
        match &mut self.data_entry {
            Some(entry) => entry.step(tokens).inside(),
            None => false,
        }
    }

    /// A line of a data entry: no move, no mode and no value of a cycle, whatever its letters
    /// are. The chosen words in it are left as written and said so.
    fn finish_data(&mut self, mut block: Block<'a>) {
        if !block.inside {
            return;
        }
        let code = match &self.data_entry {
            Some(entry) => entry.code().to_string(),
            None => return,
        };
        let found: Vec<(i64, &'static str, String)> = block
            .word_tokens()
            .filter(|(_, token)| has(&self.setup.words, &addr(token)) && !vt(token).is_empty())
            .map(|(id, token)| {
                (
                    block.lines[id.0].number,
                    "data",
                    format!(
                        "{}: data the {} above it enters, not a position of this program",
                        quote(&token.text),
                        code
                    ),
                )
            })
            .collect();
        if !found.is_empty() {
            block.word_findings = found;
            self.blocks.push(block);
        }
    }

    /// The database entry of a written code.
    fn entry(&self, code: &str) -> Option<&'a Json> {
        self.interp.entry(code)
    }

    fn read(&self, block: &mut Block<'a>) {
        let interp = &self.interp;
        read_block(
            block,
            &interp.entries,
            &|code| interp.entry(code),
            &self.setup.letters,
        );
        if self.setup.leaves_words {
            // 5d-31: letters gEdit does not know, in front of words it does not read for them.
            let head = block
                .lines
                .first()
                .and_then(|line| unread::unread_head(&line.tokens));
            if let Some(head) = head.map(|head| strip(&head.text).to_string()) {
                block.unknown = Some(head);
            }
        }
    }

    fn plane(&self) -> &str {
        self.interp.plane()
    }

    // -- the walk ---------------------------------------------------------------

    /// Reads every line; `inside_from` is the index of the first line of the selection.
    fn walk(&mut self, lines: &[String], first_number: i64, inside_from: usize) -> Run2<()> {
        let cp = self.cp;
        let mut state: Option<LineState> = None;
        let mut pending: Vec<Line> = Vec::new();
        self.selection_lines = lines[inside_from.min(lines.len())..].to_vec();
        self.selection_first = first_number + inside_from as i64;
        for (index, text) in lines.iter().enumerate() {
            if index == inside_from {
                self.selection_state = state;
            }
            let head = lex::continues_block(text, cp);
            let continued = state.is_some_and(|state| state.continuation) || head;
            if !pending.is_empty() && !continued {
                self.finish(std::mem::take(&mut pending))?;
            }
            let chars: Vec<char> = text.chars().collect();
            let (tokens, next) = lex::tokenize_chars(&chars, cp, state);
            state = Some(next);
            let number = first_number + index as i64;
            if let Some(modes) = self.in_force.enters.get(&number) {
                self.interp.restore_modes(modes);
            }
            self.interp.update(&tokens, number, "", Some(head));
            let data = self.is_data(&tokens);
            let owner = |place| Some((place, self.interp.owner_of(place)?.to_string()));
            let owners = (0..tokens.len()).filter_map(owner).collect();
            pending.push(Line {
                index,
                number,
                chars,
                tokens,
                inside: index >= inside_from,
                data,
                owners,
            });
        }
        if !pending.is_empty() {
            self.finish(pending)?;
        }
        self.note_surface();
        self.end_state = state;
        Ok(())
    }

    /// The other edge of the start rule: a selection that ends inside a block that goes on
    /// below it holds only part of that block, which is left as written and said so.
    fn refuse_end(&mut self, last_number: i64) {
        let mut goes_on = self.end_state.is_some_and(|state| state.continuation);
        if !goes_on {
            if let Some(first) = self.following.as_ref().and_then(|lines| lines.first()) {
                goes_on = lex::continues_block(first, self.cp);
            }
        }
        if !goes_on {
            return;
        }
        for block in self.blocks.iter_mut().rev() {
            if block.lines[block.lines.len() - 1].number != last_number {
                continue;
            }
            if block.inside && block.refusal.is_none() {
                block.refusal = Some((
                    if block.group.is_some() {
                        "cycle-outside"
                    } else {
                        "selection"
                    },
                    format!(
                        "the block goes on below the selection (line {}), so it is left as written",
                        last_number + 1
                    ),
                ));
                block.clear();
            }
            return;
        }
    }

    /// The lines below a selection, read for the rotary axes and for the return level of
    /// drilling cycles.
    fn walk_below(&mut self, first_number: i64) {
        let level = self.level_changed();
        let following = match &self.following {
            Some(following) if level.is_some() || !self.rotary.rotary.is_empty() => {
                following.clone()
            }
            Some(_) => return,
            None => {
                if let Some(block) = level {
                    self.refuse_level(block, None);
                }
                return;
            }
        };
        let mut waiting: BTreeSet<String> = BTreeSet::new();
        for block in &self.blocks {
            if block.inside
                && block.refusal.is_none()
                && !block.edits.is_empty()
                && !block.tilt_pending.is_empty()
            {
                waiting.extend(block.tilt_pending.iter().cloned());
            }
        }
        waiting.retain(|axis| !self.rotary.first_written.contains_key(axis));
        if waiting.is_empty() && level.is_none() {
            return;
        }
        let mut level = level;
        let cp = self.cp;
        let mut state = self.end_state;
        let mut pending: Vec<Line> = Vec::new();
        for (index, text) in following.iter().enumerate() {
            let head = lex::continues_block(text, cp);
            let continued = state.is_some_and(|state| state.continuation) || head;
            if !pending.is_empty() && !continued {
                self.note_below(std::mem::take(&mut pending), &mut level);
                if level.is_none()
                    && waiting
                        .iter()
                        .all(|axis| self.rotary.first_written.contains_key(axis))
                {
                    return;
                }
            }
            let chars: Vec<char> = text.chars().collect();
            let (tokens, next) = lex::tokenize_chars(&chars, cp, state);
            state = Some(next);
            let number = first_number + index as i64;
            if let Some(modes) = self.in_force.enters.get(&number) {
                self.interp.restore_modes(modes);
            }
            self.interp.update(&tokens, number, "", Some(head));
            let data = self.is_data(&tokens);
            pending.push(Line {
                index,
                number,
                chars,
                tokens,
                inside: false,
                data,
                owners: HashMap::new(),
            });
        }
        if !pending.is_empty() {
            self.note_below(pending, &mut level);
        }
    }

    /// One block below the selection: its rotary words, and whether it is the first cycle
    /// that returns to the `level` the run changed.
    fn note_below(&mut self, lines: Vec<Line>, level: &mut Option<usize>) {
        if lines[0].data {
            return;
        }
        let mut block = Block::new(lines);
        self.read(&mut block);
        self.note_rotary(&block);
        if let Some(at) = *level {
            if self.writes_level(&block) {
                *level = None;
            } else if self.returns_below(&block) {
                self.refuse_level(at, Some(block.number()));
                *level = None;
            }
        }
    }

    /// The block with the return level in force at the end of the selection, when the run
    /// changes that level (Okuma `G71`).
    fn level_changed(&self) -> Option<usize> {
        let group = self.level_group?;
        self.blocks.iter().rposition(|block| {
            block.inside
                && block.group == Some(group)
                && block.refusal.is_none()
                && !block.edits.is_empty()
        })
    }

    /// Whether a block below the selection runs a drilling cycle that returns to that level.
    fn returns_below(&self, block: &Block<'a>) -> bool {
        let running = self.interp.block_flags().cycle.clone();
        let running = match running.filter(|code| !code.is_empty()) {
            Some(code) => Some(code),
            None if self.positions(block) => self.interp.active_cycle().map(str::to_string),
            None => None,
        };
        running
            .and_then(|code| self.interp.entry(&code))
            .is_some_and(|entry| self.returns_to_level(block, entry))
    }

    /// The level stays as written: a cycle below the selection returns to it.
    fn refuse_level(&mut self, at: usize, below: Option<i64>) {
        let block = &mut self.blocks[at];
        block.refusal = Some((
            "cycle-outside",
            match below {
                Some(line) => format!(
                    "the drilling cycle in line {} below the selection returns to this level, and this run does not change that cycle",
                    line
                ),
                None => "the lines below the selection were not available, and a drilling cycle there may return to this level. Run Address arithmetic on the whole program".to_string(),
            },
        ));
        block.clear();
    }

    /// One whole block has been read: judge it in the state it leaves behind.
    fn finish(&mut self, lines: Vec<Line>) -> Run2<()> {
        let mut block = Block::new(lines);
        self.read(&mut block);
        if block.lines[0].data {
            self.finish_data(block);
            return Ok(());
        }
        self.track_rotary(&mut block);
        self.track_pass();
        self.track_modal(&mut block);
        let group = self.place(&mut block);
        self.link_level(&block, group);
        self.track_surface(&block);
        block.word_cycle = self.word_cycle_runs(&block, group);
        self.record_pass(&block);
        let frame = self.interp.frame();
        block.opens_frame = frame
            .as_ref()
            .is_some_and(|frame| block.lines.iter().any(|line| line.number == frame.line));
        if block.inside && self.calls_program(&block) {
            self.calls_seen.push((block.number(), block.as_written()));
        }
        if block.unknown.is_some() {
            self.unknown_lines.insert(block.number());
        }
        if !block.inside {
            if let Some(unknown) = &block.unknown {
                self.unknown_above.push((unknown.clone(), block.number()));
            }
            self.note_level_above(&block);
            self.note_fk_above(&block);
        }
        if !self.relevant(&block, group) {
            if let Some(unknown) = &block.unknown {
                if block.inside {
                    match self
                        .unknown_seen
                        .iter_mut()
                        .find(|(code, _, _)| code == unknown)
                    {
                        Some(seen) => seen.2 += 1,
                        None => self.unknown_seen.push((unknown.clone(), block.number(), 1)),
                    }
                }
            }
            return Ok(());
        }
        self.judge(&mut block, group)?;
        if let Some(group) = group {
            self.groups[group].members.push(self.blocks.len());
            block.group = Some(group);
        } else if block.inside && block.refusal.is_none() && !self.level_inside {
            self.level_inside = self.moves_level(&block);
        }
        self.blocks.push(block);
        Ok(())
    }

    /// Whether the block only defines points for a later call (Klartext `PATTERN DEF`): a keyword
    /// whose parameters all hold positions of that call, none of them an axis word.
    fn defines_points(&self, block: &Block<'a>) -> bool {
        block.entries.iter().any(|(entry, kind, _)| {
            let sets = sets_of(&self.interp.entries, entry);
            let mut params = params_of(entry).peekable();
            *kind == Kind::Keyword
                && sets.get("cycle").is_null()
                && sets.get("motion").is_null()
                && params.peek().is_some()
                && params.all(|param| {
                    let address = upper(param.get("address").as_str().unwrap_or(""));
                    modal::position_of(param) == Some("other") && !has(&self.setup.axes, &address)
                })
        })
    }

    /// The pieces of a point pattern that the tokenizer could not cut and that begin with a word
    /// this run changes, or with a size it would have to scale; and such a letter with no number.
    fn unread_points(&self, block: &Block<'a>) -> Vec<TokId> {
        let mut out = Vec::new();
        if !self.defines_points(block) {
            return out;
        }
        let sizes = PATTERN_SIZES.iter().copied();
        let sizes = sizes.filter(|_| !self.plane_scaled().is_empty());
        let words = self.setup.words.iter().map(String::as_str);
        let wanted: Vec<&str> = words.chain(sizes).collect();
        for (li, line) in block.lines.iter().enumerate() {
            for (at, token) in line.tokens.iter().enumerate() {
                if wanted.iter().any(|address| unread_as(token, address)) {
                    out.push((li, at));
                }
            }
        }
        out
    }

    /// The distances and the diameter of a point pattern are not scaled with its points (5a-69).
    fn pattern_refusal(&self, block: &Block<'a>) -> Refusal {
        let hit = self.plane_scaled();
        if hit.is_empty() || !self.defines_points(block) {
            return None;
        }
        let (_, size) = block.word_tokens().find(|(_, token)| {
            PATTERN_SIZES.contains(&addr(token).as_str())
                && !vt(token).is_empty()
                && !is_zero(token.value.as_ref())
        })?;
        Some((
            "not-scaled",
            format!(
                "{} is a distance or a diameter of the pattern, which is not scaled with {}, so the pattern cannot be scaled in one piece",
                quote(&size.text),
                and_list(&sorted(&hit))
            ),
        ))
    }

    /// Follows the cycle and the point pattern of the run that a later call uses together. The
    /// control adds the surface `Z` of the pattern to the one of the cycle (TNC 640 cycles,
    /// 892905-18, p. 75), so a shift of both would move the holes twice (5a-68).
    fn track_surface(&mut self, block: &Block<'a>) {
        if !block.inside || !self.setup.params.additive || !self.setup.moves_tool_axis {
            return;
        }
        // The call may stand where the block leads to.
        let leads = |entry: &Json| !entry.get("flow").is_null();
        if self.calls_program(block) || block.codes().into_iter().any(leads) {
            self.note_surface();
        }
        if self.defines_points(block) {
            let mut tokens = block.lines.iter().flat_map(|line| &line.tokens);
            let writes = tokens.any(|token| {
                token.kind == Kind::Word && addr(token) == TOOL_AXIS || unread_as(token, TOOL_AXIS)
            });
            self.surface = writes.then(|| block.number());
        }
    }

    /// The cycle in force of the run and the pattern in force of the run belong together. So does
    /// data for cycles that the run does not hold (Klartext cycle 271 without 272): the points of a
    /// pattern shift the zero point of such a cycle (892905-18, p. 82).
    fn note_surface(&mut self) {
        let Some(line) = self.surface else {
            return;
        };
        let unused = |at: &&usize| self.groups[**at].linked.is_empty();
        let data = self.served.values().filter(unused);
        let from = self.selected.0;
        let mut groups: Vec<usize> = data.chain(&self.defined).copied().collect();
        groups.retain(|at| self.groups[*at].line >= from);
        groups.sort_unstable();
        for group in groups {
            if !self.on_surface.iter().any(|(known, _)| *known == group) {
                self.on_surface.push((group, line));
            }
        }
    }

    /// The surface moves with the pattern, so the cycle stays as written, as it does in a run that
    /// holds the call on the pattern.
    fn settle_surface(&mut self) {
        for (group, pattern) in std::mem::take(&mut self.on_surface) {
            let mut members = self.groups[group].members.clone();
            for linked in self.groups[group].linked.clone() {
                members.extend(&self.groups[linked].members);
            }
            for member in members {
                let block = &mut self.blocks[member];
                if !block.inside || block.refusal.is_some() || block.cycle_changed == 0 {
                    continue;
                }
                block.refusal = Some((
                    "cycle-position",
                    format!(
                        "the pattern in line {pattern} writes a surface {TOOL_AXIS} of its own, and the control adds it to the surface of this cycle: a shift of both would move the holes twice, so the cycle is left as written"
                    ),
                ));
                block.clear();
            }
        }
    }

    /// Whether the block runs another program or a program part.
    fn calls_program(&self, block: &Block<'a>) -> bool {
        let interp = &self.interp;
        // The heading of a program is written like a call (`PROC GROOVE(REAL X)`).
        if modal::program_start_of(&block.lines[0].text(), self.cp).is_some() {
            return false;
        }
        block
            .entries
            .iter()
            .any(|(entry, _, _)| interp.entries.of(entry).calls_addressed())
            || block.calls.iter().any(|(entry, _)| entry.is_none())
            || block.lines.iter().any(|line| {
                geom::text_calls(
                    &lex::mask_comments(&line.text(), self.cp),
                    &self.call_rules,
                    interp,
                )
            })
    }

    /// Whether the lines above the selection leave the tool axis at a level they wrote.
    fn note_level_above(&mut self, block: &Block<'a>) {
        if !block
            .word_tokens()
            .any(|(_, t)| addr(t) == TOOL_AXIS && !vt(t).is_empty())
            || self.writes_level(block)
        {
            return;
        }
        self.level_above = self.interp.machine_system().is_none()
            && !block
                .codes()
                .iter()
                .any(|entry| modal::axis_words_of(entry) == Some("machine"));
    }

    /// Whether this block of the selection moves the tool axis to a level the run changed.
    fn moves_level(&self, block: &Block<'a>) -> bool {
        for (id, token) in block.word_tokens() {
            if addr(token) != TOOL_AXIS {
                continue;
            }
            if block.edits.iter().any(|(line, start, _, _)| {
                *line == id.0 && token.start <= *start && *start < token.end
            }) {
                return true;
            }
        }
        false
    }

    /// A cycle written as a word that starts in a selection while the tool axis still stands
    /// at the level the lines above left it.
    fn start_level(&self, block: &Block<'a>, group: &Group<'a>) -> Refusal {
        if group.kind != GroupKind::Modal || group.line != block.number() || !block.inside {
            return None;
        }
        if !self.setup.params.additive || !self.setup.moves_tool_axis || self.plane() != "XY" {
            return None;
        }
        if self.level_inside || !self.level_above {
            return None;
        }
        Some((
            "cycle-level-outside",
            format!(
                "starts at the {} level the lines above the selection left the tool at, which this run does not change: the cycle moves to its holes at that level and, with G98, returns to it after every hole. Start the selection at the block that moves {} to the level",
                TOOL_AXIS, TOOL_AXIS
            ),
        ))
    }

    /// The linear axis a chosen word is a position or a distance of, or `None`.
    fn linear_of(&self, address: &str, codes: &[&Json]) -> Option<String> {
        let setup = &self.setup;
        if has(&setup.linear, address) {
            return Some(address.to_string());
        }
        if let Some(twin) = setup.twin_of(address) {
            return has(&setup.linear, twin).then(|| twin.to_string());
        }
        if let Some(paired) = arc_axis(address) {
            if has(&setup.arc_addresses, address) {
                return Some(paired.to_string());
            }
        }
        param_axis(codes, address).filter(|axis| has(&setup.linear, axis))
    }

    /// NC-4: where the rotary axes stand after this block, and which of its chosen linear
    /// words they turn while tool centre point control is off.
    fn track_rotary(&mut self, block: &mut Block<'a>) {
        if self.rotary.rotary.is_empty() {
            return;
        }
        let codes = block.codes();
        let (before, writes) = self.note_rotary(block);
        if self.interp.tcp().is_some() {
            return;
        }
        let rotary = &self.rotary;
        let setup = &self.setup;
        let after = &rotary.state;
        if has(&setup.linear, TOOL_AXIS) {
            block.tilt_tool = rotary.blocking(TOOL_AXIS, &[&before, after]);
        }
        let mut turned: BTreeSet<String> = BTreeSet::new();
        let mut pending: BTreeSet<String> = BTreeSet::new();
        let mut moved: Vec<String> = Vec::new();
        let mut tilt_moves = false;
        for (_, token) in block.word_tokens() {
            let address = addr(token);
            if vt(token).is_empty() || !has(&setup.words, &address) {
                continue;
            }
            let linear = match self.linear_of(&address, &codes) {
                Some(linear) => linear,
                None => continue,
            };
            let (hit, unwritten) = rotary.blocking(&linear, &[&before, after]);
            if !hit.is_empty() || !unwritten.is_empty() {
                if !moved.contains(&address) {
                    moved.push(address);
                }
                if hit.iter().any(|axis| writes.contains(axis)) {
                    tilt_moves = true;
                }
                turned.extend(hit);
                pending.extend(unwritten);
            }
        }
        if tilt_moves {
            block.tilt_moves = true;
        }
        block.tilt_words = moved;
        block.tilt_turned = turned;
        block.tilt_pending = pending;
    }

    /// NC-4: the rotary words of a block, into the rotary state: where the axes stood before
    /// it, and the axes it writes.
    fn note_rotary(&mut self, block: &Block<'a>) -> (BTreeMap<String, Rotary>, BTreeSet<String>) {
        let codes = block.codes();
        let distance = self.interp.distance().to_string();
        let mut words: Vec<(String, Option<Decimal>, Option<bool>)> = Vec::new();
        let mut writes: BTreeSet<String> = BTreeSet::new();
        for (_, token) in block.word_tokens() {
            let address = addr(token);
            let axis = match self.rotary.axis_of(&address) {
                Some(axis) if !vt(token).is_empty() => axis.to_string(),
                _ => continue,
            };
            let mut literal = token.value.clone();
            let mut mode = None;
            if literal.is_none() {
                let (found_mode, found, _) = function_value(token);
                mode = found_mode;
                literal = found;
            }
            let incremental = if self.rotary.twins.contains_key(&address)
                || token.incremental
                || mode == Some("incremental")
            {
                Some(true)
            } else if mode == Some("absolute") || distance == "absolute" {
                Some(false)
            } else if distance == "incremental" {
                Some(true)
            } else {
                None
            };
            words.push((address, literal.as_ref().map(lex::decimal_of), incremental));
            writes.insert(axis);
        }
        let before = self.rotary.state.clone();
        let flags: Vec<Option<&str>> = codes
            .iter()
            .map(|entry| modal::axis_words_of(entry))
            .collect();
        // The words of a data block move no axis; a machine position does, to a place the
        // program's frame does not state.
        if !words.is_empty() && !flags.contains(&Some("data")) {
            let given: Vec<(&str, Option<&Decimal>, Option<bool>)> = words
                .iter()
                .map(|(address, value, incremental)| {
                    (address.as_str(), value.as_ref(), *incremental)
                })
                .collect();
            let machine =
                flags.contains(&Some("machine")) || self.interp.machine_system().is_some();
            self.rotary.update(&given, block.number(), machine);
        }
        (before, writes)
    }

    /// T009: the single pass in force after this block.
    fn track_pass(&mut self) {
        let code = self
            .interp
            .groups()
            .iter()
            .find(|(group, _)| group == "motion")
            .map(|(_, value)| value.code.clone());
        let entry = code.as_deref().and_then(|code| self.entry(code));
        self.motion_entry = entry;
        let lengths = pass_lengths(entry);
        if lengths.is_empty()
            || entry.is_some_and(|entry| {
                sets_of(&self.interp.entries, entry).text("path") == Some("arc")
            })
        {
            self.pass_entry = None;
            self.pass_group = None;
            return;
        }
        self.pass_entry = entry;
    }

    /// T009: the lengths of the single pass in force that this block writes.
    fn record_pass(&mut self, block: &Block<'a>) {
        if self.pass_entry.is_none() || block.word_cycle {
            return;
        }
        let lengths = pass_lengths(self.pass_entry);
        for (id, token) in block.word_tokens() {
            let address = addr(token);
            if along_of(&lengths, &address).is_some()
                && !vt(token).is_empty()
                && !modal::is_assignment(token)
            {
                self.pass_values.insert(
                    address,
                    (
                        token.value.clone(),
                        quote(&token.text),
                        block.lines[id.0].number,
                    ),
                );
            }
        }
    }

    /// The modal lengths in force when this block starts, and after it (Sinumerik `RNDM=`).
    fn track_modal(&mut self, block: &mut Block<'a>) {
        block.modal_before = self.modal_lengths.clone();
        for (id, token) in block.word_tokens() {
            let address = addr(token);
            if !modal::is_assignment(token) || vt(token).is_empty() {
                continue;
            }
            let entry = self.interp.entry(&address);
            let param = match entry.and_then(|entry| param_named(entry, &address)) {
                Some(param) if param.get("lengthInForce").is_true() => param,
                _ => continue,
            };
            let along = match length_along(Some(param)) {
                Some(along) => along,
                None => continue,
            };
            if is_zero(token.value.as_ref()) {
                self.modal_lengths
                    .retain(|length| length.address != address);
            } else {
                let length = ModalLength {
                    address: address.clone(),
                    written: quote(&token.text),
                    line: block.lines[id.0].number,
                    along,
                };
                match self
                    .modal_lengths
                    .iter_mut()
                    .find(|known| known.address == address)
                {
                    Some(known) => *known = length,
                    None => self.modal_lengths.push(length),
                }
            }
        }
    }

    /// The axes a length lies along; for `plane` the two axes of the plane in force, or every
    /// axis of a plane while the plane is not known.
    fn along_axes(&self, along: &str) -> BTreeSet<String> {
        if along != "plane" {
            return set_of(&[along]);
        }
        match plane_axes(self.plane()) {
            Some(pair) => set_of(&pair),
            None => set_of(&["X", "Y", "Z"]),
        }
    }

    // -- cycles -----------------------------------------------------------------

    fn new_group(&mut self, kind: GroupKind, entry: Option<&'a Json>, line: i64) -> usize {
        self.groups.push(Group {
            kind,
            entry,
            line,
            members: Vec::new(),
            linked: Vec::new(),
        });
        self.groups.len() - 1
    }

    fn link(&mut self, a: usize, b: usize) {
        if a != b && !self.groups[a].linked.contains(&b) {
            self.groups[a].linked.push(b);
            self.groups[b].linked.push(a);
        }
    }

    /// Whether the block writes the level the drilling cycles return to (Okuma `G71`).
    fn writes_level(&self, block: &Block<'a>) -> bool {
        block
            .entries
            .iter()
            .any(|(entry, _, _)| self.interp.entries.of(entry).return_level)
    }

    /// Whether the block runs a drilling cycle of `group` that returns to that level (Okuma
    /// `M53`), while the run changes the tool axis.
    fn uses_level(&self, block: &Block<'a>, group: &Group<'a>) -> bool {
        self.setup.moves_tool_axis
            && matches!(group.kind, GroupKind::Modal | GroupKind::Single)
            && group
                .entry
                .is_some_and(|entry| self.returns_to_level(block, entry))
    }

    /// Whether the cycle `entry` that `block` runs returns to the level of a `returnLevel` code.
    fn returns_to_level(&self, block: &Block<'a>, entry: &Json) -> bool {
        params_of(entry).any(|p| modal::position_of(p) == Some("tool-axis"))
            && self.interp.returns_to_level().is_some()
            && !block.entries.iter().any(|(entry, _, _)| {
                sets_of(&self.interp.entries, entry).text("cycleReturn") == Some("limit")
            })
    }

    /// A cycle and the return level it uses are changed together or not at all.
    fn link_level(&mut self, block: &Block<'a>, group: Option<usize>) {
        if let (Some(group), Some(level)) = (group, self.level_group) {
            if self.uses_level(block, &self.groups[group]) {
                self.link(group, level);
            }
        }
    }

    /// The cycle group this block belongs to, or `None`. Driven by the database's
    /// `sets.cycle` values and flags and by no dialect name.
    fn place(&mut self, block: &mut Block<'a>) -> Option<usize> {
        let number = block.number();
        let entries: Vec<(&'a Json, Kind)> =
            block.entries.iter().map(|(e, k, _)| (*e, *k)).collect();
        let positions = self.positions(block);

        // The pole and the arcs and polar moves around it, until the next pole.
        if entries
            .iter()
            .any(|(entry, _)| entry.get("pole").as_str() == Some("set"))
        {
            block.pole_set = true;
            self.pole = if self.pole_touched() {
                Some(self.new_group(GroupKind::Pole, None, number))
            } else {
                None
            };
            return self.pole;
        }
        if self.pole.is_some()
            && entries
                .iter()
                .any(|(entry, _)| entry.get("pole").as_str() == Some("use"))
        {
            return self.pole;
        }

        // The level the drilling cycles return to, when the run changes the tool axis.
        if self.setup.moves_tool_axis && self.writes_level(block) {
            self.level_group = Some(self.new_group(GroupKind::Level, None, number));
            return self.level_group;
        }

        // A modal macro call (`G66`), until another modal code of its group (`G67`). The calls nest,
        // and each `G67` ends the last one (Fanuc 0i-F Plus, B-64694EN, p. 483-484 and 487), so the
        // group goes on until the interpreter has no call left.
        let ended = self.interp.macro_call().is_none();
        for (entry, _) in &entries {
            let group = match entry.get("group").as_str() {
                Some(group) if self.interp.entries.of(entry).modal => group,
                _ => continue,
            };
            let calls = sets_of(&self.interp.entries, entry).text("callAfterMoves");
            if calls.is_some() {
                if calls == Some("off") && ended && self.macro_modal_group.as_deref() == Some(group)
                {
                    // The Mazak `G67`, which ends a `G66` as well.
                    self.macro_group = None;
                    self.macro_modal_group = None;
                }
                continue; // below: these calls nest
            }
            if self.interp.entries.of(entry).words_are_data {
                let made = self.new_group(GroupKind::Macro, Some(entry), number);
                self.macro_group = Some(made);
                self.macro_modal_group = Some(group.to_string());
                return self.macro_group;
            }
            if self.macro_group.is_some()
                && ended
                && self.macro_modal_group.as_deref() == Some(group)
            {
                self.macro_group = None;
                self.macro_modal_group = None;
            }
        }
        if self.macro_group.is_some() && positions {
            return self.macro_group;
        }

        // A program the control runs after every move, until it is ended (Okuma `MODIN`,
        // Sinumerik `MCALL` with a program behind it).
        if self.interp.modal_program().is_none() || (block.modal_keyword && !block.calls.is_empty())
        {
            self.program_group = None;
        } else {
            let opens = entries
                .iter()
                .find(|(entry, _)| {
                    let sets = sets_of(&self.interp.entries, entry);
                    sets.text("callAfterMoves") == Some("on")
                        || sets.text("cycle") == Some("call-modal-next")
                })
                .map(|(entry, _)| *entry);
            if opens.is_some() {
                self.mcall = None;
                self.program_group = Some(self.new_group(GroupKind::Macro, opens, number));
                return self.program_group;
            }
            if positions && self.program_group.is_some() {
                return self.program_group;
            }
        }

        // T093: a DEF-active cycle whose values other cycles read (Klartext cycle 20).
        if let Some((entry, _)) = entries
            .iter()
            .rev()
            .find(|(e, _)| is_def_active(&self.interp.entries, e))
            .copied()
        {
            let group = self.new_group(GroupKind::Active, Some(entry), number);
            let users = used_by(entry);
            for code in &users {
                self.served.insert(code.clone(), group);
            }
            if let Some(defined) = self.defined {
                if users.contains(&upper(&code_of(self.groups[defined].entry, ""))) {
                    self.link(group, defined);
                }
            }
            return Some(group);
        }

        let cycles: Vec<(&'a Json, Kind)> = entries
            .iter()
            .filter(|(e, _)| {
                matches!(
                    sets_of(&self.interp.entries, e).text("cycle"),
                    Some("start" | "define" | "call" | "call-modal")
                )
            })
            .copied()
            .collect();

        // A definition, known or not, replaces the one before it. One that works where it is
        // defined (`CYCL DEF 400`) leaves it, and so its call and `M89`.
        let defines: Vec<&'a Json> = cycles
            .iter()
            .filter(|(e, _)| sets_of(&self.interp.entries, e).text("cycle") == Some("define"))
            .map(|(e, _)| *e)
            .collect();
        let replaces = !defines.is_empty() || self.interp.block_definition().is_some();
        if replaces || block.generic_cycle.is_some() {
            let defined = self.new_group(GroupKind::Define, defines.last().copied(), number);
            if !replaces {
                return Some(defined);
            }
            self.defined = Some(defined);
            self.modal_call = self.interp.modal_call().is_some();
            let code = upper(&code_of(self.groups[defined].entry, ""));
            if let Some(served) = self.served.get(&code).copied() {
                self.link(defined, served);
            }
            return self.defined;
        }
        let calls: Vec<&'a Json> = cycles
            .iter()
            .filter(|(e, _)| {
                matches!(
                    sets_of(&self.interp.entries, e).text("cycle"),
                    Some("call" | "call-modal")
                )
            })
            .map(|(e, _)| *e)
            .collect();
        if !calls.is_empty() {
            self.modal_call = calls
                .iter()
                .any(|e| sets_of(&self.interp.entries, e).text("cycle") == Some("call-modal"));
            block.call_entries = calls;
            if self.defined.is_none() {
                return Some(self.new_group(GroupKind::Undefined, None, number));
            }
            return self.defined;
        }
        if self.modal_call && positions && self.defined.is_some() {
            return self.defined;
        }

        // A cycle written as a call (`CYCLE81(…)`), repeated behind `MCALL`.
        let starts: Vec<(&'a Json, Kind)> = cycles
            .iter()
            .filter(|(e, _)| sets_of(&self.interp.entries, e).text("cycle") == Some("start"))
            .copied()
            .collect();
        let call_starts: Vec<&'a Json> = starts
            .iter()
            .filter(|(_, k)| *k == Kind::Call)
            .map(|(e, _)| *e)
            .collect();
        // A call the database does not know, with a number among its arguments: refused and
        // listed, never skipped in silence.
        let unknown_call = block.calls.iter().any(|(entry, id)| {
            let token = block.tok(*id);
            entry.is_none() && has_number(&token.text, token.address.as_deref().unwrap_or(""))
        });
        if !call_starts.is_empty()
            || unknown_call
            || (block.modal_keyword && !block.calls.is_empty())
        {
            let group = self.new_group(GroupKind::Call, call_starts.last().copied(), number);
            if block.modal_keyword {
                self.mcall = Some(group);
            }
            return Some(group);
        }
        if block.modal_keyword && block.calls.is_empty() {
            self.mcall = None;
        }
        if self.mcall.is_some() && positions {
            return self.mcall;
        }

        // A cycle written as a word: in force until the interpreter says it is over.
        let active: Option<String> = if self.interp.modal_call().is_none() {
            self.interp.active_cycle().map(str::to_string)
        } else {
            None
        };
        let word_starts: Vec<&'a Json> = starts
            .iter()
            .filter(|(_, k)| matches!(k, Kind::Word | Kind::Keyword))
            .map(|(e, _)| *e)
            .collect();
        if let Some(last_start) = word_starts.last().copied() {
            let modal_start = word_starts
                .iter()
                .rev()
                .find(|e| self.interp.entries.of(e).modal)
                .copied();
            if let (Some(modal_start), Some(active)) = (modal_start, active.as_deref()) {
                let group = match self.iso_group {
                    Some(group) => group,
                    None => {
                        let group = self.new_group(GroupKind::Modal, Some(modal_start), number);
                        self.iso_group = Some(group);
                        group
                    }
                };
                self.groups[group].entry = Some(self.entry(active).unwrap_or(modal_start));
                return Some(group);
            }
            // A cycle of one block runs inside the modal one, which goes on after it.
            if active.is_none() {
                self.iso_group = None;
            }
            return Some(self.new_group(GroupKind::Single, Some(last_start), number));
        }
        let runs_pass = self.pass_entry.is_some() && {
            let lengths = pass_lengths(self.pass_entry);
            positions
                || block
                    .word_tokens()
                    .any(|(_, t)| along_of(&lengths, &addr(t)).is_some() && !vt(t).is_empty())
        };
        if active.is_none() && runs_pass && !self.setup.params.additive {
            // T009: the single passes are scaled in one piece or not at all, like a cycle.
            let group = match self.pass_group {
                Some(group) => group,
                None => {
                    let group = self.new_group(GroupKind::Pass, self.pass_entry, number);
                    self.pass_group = Some(group);
                    group
                }
            };
            self.groups[group].entry = self.pass_entry;
            return Some(group);
        }
        let active = match active {
            Some(active) => active,
            None => {
                self.iso_group = None;
                return None;
            }
        };
        if let Some(group) = self.iso_group {
            if positions || self.writes_cycle_data(block, self.groups[group].entry) {
                if let Some(entry) = self.entry(&active) {
                    self.groups[group].entry = Some(entry);
                }
                return Some(group);
            }
        }
        None
    }

    /// NCR-1: whether the block runs a cycle written as a word, written in it or in force.
    fn word_cycle_runs(&self, block: &Block<'a>, group: Option<usize>) -> bool {
        if let Some(group) = group {
            if matches!(
                self.groups[group].kind,
                GroupKind::Modal | GroupKind::Single
            ) {
                return true;
            }
        }
        let interp = &self.interp;
        if interp.modal_call().is_some() {
            return false;
        }
        let mut running = interp.block_flags().cycle.filter(|code| !code.is_empty());
        if running.is_none() && self.positions(block) {
            running = interp.active_cycle().map(str::to_string);
        }
        let running = match running {
            Some(running) => running,
            None => return false,
        };
        let mut chars = running.chars();
        match (chars.next(), chars.next()) {
            (Some(first), Some(second)) if first.is_alphabetic() && second.is_ascii_digit() => {}
            _ => return false,
        }
        self.entry(&running).is_some_and(|entry| {
            sets_of(&self.interp.entries, entry).text("cycle") == Some("start")
        })
    }

    /// The motion code in force, as a code whose lengths the block may write, unless the
    /// block runs a cycle written as a word (NCR-1).
    fn motion_lengths(&self, block: &Block<'a>) -> Vec<&'a Json> {
        match self.motion_entry {
            Some(entry) if !block.word_cycle && entry.as_obj().is_some() => vec![entry],
            _ => Vec::new(),
        }
    }

    /// Whether the run changes an axis of the plane in force (any axis, when the plane is
    /// not known).
    fn pole_touched(&self) -> bool {
        let axes: Vec<&str> = match plane_axes(self.plane()) {
            Some(pair) => pair.to_vec(),
            None => vec!["X", "Y", "Z"],
        };
        axes.iter().any(|axis| has(&self.setup.chosen, axis))
    }

    /// A positioning block: an axis word with a value, and no code that makes it data.
    fn positions(&self, block: &Block<'a>) -> bool {
        let axes = &self.setup.axes;
        if !block
            .word_tokens()
            .any(|(_, t)| has(axes, &addr(t)) && !vt(t).is_empty() && !modal::is_assignment(t))
        {
            return false;
        }
        !self.defines_points(block)
            && !block
                .codes()
                .iter()
                .any(|entry| modal::axis_words_of(entry) == Some("data"))
    }

    /// A block under a modal cycle that writes one of its parameters (`R3.` alone).
    fn writes_cycle_data(&self, block: &Block<'a>, entry: Option<&'a Json>) -> bool {
        let entry = match entry {
            Some(entry) => entry,
            None => return false,
        };
        block.word_tokens().any(|(_, t)| {
            !vt(t).is_empty() && param_named(entry, t.address.as_deref().unwrap_or("")).is_some()
        })
    }

    /// The chosen words that a value of the block runs into (`X=DIA1Z5`, 5d-67), each with the line
    /// of the block it stands in.
    fn swallowed<'b>(&'b self, block: &'b Block<'a>) -> impl Iterator<Item = (usize, &'b str)> {
        let names = self.setup.names.as_ref();
        let lines = block.lines.iter().enumerate();
        lines
            .flat_map(|(at, line)| line.tokens.iter().map(move |token| (at, token)))
            .flat_map(move |(at, token)| {
                let words = unread::swallowed(token, names).into_iter();
                words.map(move |word| (at, word))
            })
            .filter(|(_, word)| {
                let address = upper(word.address);
                has(&self.setup.words, &address)
                    || has(&self.setup.arc_addresses, &address)
                        && arc_axis(&address).is_some_and(|axis| has(&self.setup.chosen, axis))
            })
            .map(|(at, word)| (at, word.text))
    }

    /// A block this run would change, a frame it opens, or a cycle whose positions it moves.
    fn relevant(&self, block: &Block<'a>, group: Option<usize>) -> bool {
        let setup = &self.setup;
        if setup.leaves_words && block.unknown.is_some() {
            let mut left = block
                .lines
                .iter()
                .flat_map(|line| line.tokens.iter().filter_map(unread::left_address));
            if left.any(|address| has(&setup.words, &upper(address))) {
                // `DEF1 X+10`: a chosen word in a block that is not read is left, and said.
                return true;
            }
        }
        if self.swallowed(block).next().is_some() {
            return true;
        }
        let pointed: Vec<&Json> = block
            .codes()
            .into_iter()
            .filter(|e| params_of(e).any(|p| p.get("axis").as_str().is_some()))
            .collect();
        for (id, token) in block.word_tokens() {
            let address = addr(token);
            if has(&setup.words, &address) {
                if !vt(token).is_empty() {
                    return true;
                }
                // NC-5: a chosen word that cannot be read is reported (`judge`).
                if script::unreadable_value(token, &block.lines[id.0].tokens).is_some() {
                    return true;
                }
            } else if fk_point_axis(&address).is_some_and(|axis| has(&setup.chosen, axis))
                && !vt(token).is_empty()
            {
                // An FK point on a chosen axis is reported (`judge`).
                return true;
            } else if !pointed.is_empty()
                && !vt(token).is_empty()
                && param_axis(&pointed, &address).is_some_and(|axis| has(&setup.chosen, &axis))
            {
                return true;
            }
        }
        if !self.unread_points(block).is_empty() || self.pattern_refusal(block).is_some() {
            return true;
        }
        if !setup.scaled_axes.is_empty() && self.writes_length(block) {
            return true;
        }
        if !setup.scaled_axes.is_empty() {
            if self.arc_refusal(block).is_some() || self.corner_refusal(block).is_some() {
                return true;
            }
            if !self.plane_scaled().is_empty() && !self.process_values(block).is_empty() {
                return true;
            }
        }
        if !setup.touches_positions {
            return false;
        }
        group.is_some() || block.opens_frame
    }

    /// Whether the block writes a length of one of its codes (`CodeParam.lengthAlong`).
    fn writes_length(&self, block: &Block<'a>) -> bool {
        if !block.keyword_values.is_empty() {
            return true;
        }
        let mut lengths: HashSet<String> = HashSet::new();
        for entry in block.codes().into_iter().chain(self.motion_lengths(block)) {
            lengths.extend(pass_lengths(Some(entry)).into_iter().map(|(a, _)| a));
        }
        for (_, token) in block.word_tokens() {
            let address = addr(token);
            if vt(token).is_empty() {
                continue;
            }
            if lengths.contains(&address)
                || (modal::is_assignment(token)
                    && along_of(&pass_lengths(self.entry(&address)), &address).is_some())
            {
                return true;
            }
        }
        false
    }

    // -- judging ----------------------------------------------------------------

    fn groups_json(&self) -> Json {
        let mut groups = Obj::new();
        for (group, value) in self.interp.groups() {
            let mut obj = Obj::new();
            obj.insert("code", Json::from(value.code.as_str()));
            groups.insert(group.as_str(), Json::Obj(obj));
        }
        Json::Obj(groups)
    }

    /// Decides the block: refused with one reason, or its edits and word findings.
    fn judge(&self, block: &mut Block<'a>, group: Option<usize>) -> Run2<()> {
        let setup = &self.setup;
        let interp = &self.interp;
        let codes: Vec<&'a Json> = block.codes();
        let plain: Vec<&Json> = codes.iter().map(|e| &**e).collect();

        if let Some(refusal) = self.block_refusal(block, &codes) {
            block.refusal = Some(refusal);
            return Ok(());
        }
        let own = self.own_positions(block, &plain);
        if let Some(refusal) = own.or_else(|| self.pattern_refusal(block)) {
            block.refusal = Some(refusal);
            return Ok(());
        }
        if block.word_cycle {
            // NCR-1: a cycle and an arc code in one block (`G2 G81 … R2.`).
            if let Some(arc) = codes
                .iter()
                .find(|e| sets_of(&self.interp.entries, e).text("path") == Some("arc"))
            {
                let cycle = match codes
                    .iter()
                    .find(|e| sets_of(&self.interp.entries, e).text("cycle") == Some("start"))
                {
                    Some(entry) => name_of(entry),
                    None => code_of(group.and_then(|g| self.groups[g].entry), "the cycle"),
                };
                block.refusal = Some((
                    "cycle-mode",
                    format!(
                        "writes the cycle {} and the arc {} in one block, so whether its words are the cycle's position and R plane or the arc's end point and radius is not certain",
                        cycle,
                        name_of(arc)
                    ),
                ));
                return Ok(());
            }
        }

        // Which values the run changes: the words of the chosen addresses, and (R8) the
        // cycle positions on the tool axis.
        let mut cycle_words: HashSet<TokId> = HashSet::new();
        let mut cycle_args: Vec<(Arg, Option<String>)> = Vec::new();
        let mut cycle_data: HashMap<TokId, String> = HashMap::new();
        let mut pole_words: HashSet<TokId> = HashSet::new();
        if let Some(group) = group {
            let refusal = match self.groups[group].kind {
                GroupKind::Pole => self.judge_pole(block, &mut pole_words),
                GroupKind::Pass | GroupKind::Level => None,
                _ => self.judge_cycle(
                    block,
                    &self.groups[group],
                    &mut cycle_words,
                    &mut cycle_args,
                    &mut cycle_data,
                ),
            };
            if refusal.is_some() {
                block.refusal = refusal;
                return Ok(());
            }
        }
        if group.is_some() {
            // A cycle call behind a variable that the block sets is not moved, like a word there.
            let behind = block.behind_assignment();
            let call = block.calls.iter().find(|(_, id)| behind.contains(id));
            if let Some((_, id)) = call {
                let text = unread::behind_text(&quote(&block.tok(*id).text));
                let text = text.trim_end_matches('.').to_string();
                block.refusal = Some(("cycle-behind-variable", text));
                return Ok(());
            }
        }
        let mut refusal = if block.word_cycle {
            None
        } else {
            self.judge_pass(block, &mut cycle_data)
        };
        if refusal.is_none() {
            refusal = self.judge_lengths(block, &mut cycle_data);
        }
        if refusal.is_none() {
            refusal = self.arc_refusal(block);
        }
        if refusal.is_none() {
            refusal = self.corner_refusal(block);
        }
        if refusal.is_some() {
            block.refusal = refusal;
            return Ok(());
        }
        self.mark_code_values(block, &mut cycle_data);
        self.judge_process_values(block);
        if (!cycle_words.is_empty() || !cycle_args.is_empty()) && interp.tcp().is_none() {
            // NC-4: a cycle's tool-axis positions are Z coordinates too, turned by the same
            // rotary axes.
            let (turned, pending) = block.tilt_tool.clone();
            let mut names: BTreeSet<String> =
                cycle_args.iter().map(|(arg, _)| arg.name.clone()).collect();
            for (id, token) in block.word_tokens() {
                if cycle_words.contains(&id) {
                    names.insert(addr(token));
                }
            }
            let names = sorted(&names);
            if !turned.is_empty() {
                let one = turned.len() == 1;
                block.refusal = Some((
                    "rotary-without-tcp",
                    format!(
                        "writes the cycle position {} while {} {} turned (or {} angle is not known) and tool centre point control is off: the tool tip does not move by the shift there",
                        and_list(&names),
                        and_list(&sorted(&turned)),
                        if one { "is" } else { "are" },
                        if one { "its" } else { "their" }
                    ),
                ));
                return Ok(());
            }
            if !pending.is_empty() {
                block.tilt_pending.extend(pending);
                for name in names {
                    if !block.tilt_words.contains(&name) {
                        block.tilt_words.push(name);
                    }
                }
            }
        }

        let data: Option<String> = codes
            .iter()
            .find(|e| modal::axis_words_of(e) == Some("data"))
            .map(|e| match modal::moves_first(e) {
                true => format!(
                    "a position of the move that runs before {} changes the zero points",
                    name_of(e)
                ),
                false => format!("a value of {}, not a position of this program", name_of(e)),
            });
        // T120 / FB-2: under a mode that makes I, J and K its own words they are the tool
        // direction, a count, and no arc centre to scale.
        let lent: Vec<Json> = machine::arc_centre_modes(
            &self.groups_json(),
            |code| interp.entry(code),
            setup.profile,
            &plain,
        );
        let mut in_force: Vec<&Json> = Vec::new();
        if let Some(group) = group {
            let group = &self.groups[group];
            if group.kind == GroupKind::Modal {
                if let Some(entry) = group.entry.filter(|entry| entry.as_obj().is_some()) {
                    in_force.push(entry);
                }
            }
        }
        in_force.extend(lent.iter());
        let cycle_block = block.cycle_block();
        let mut outcomes: Vec<Out> = Vec::new();
        // The places in `outcomes` of the coordinates of an arc.
        let mut geometry: Vec<usize> = Vec::new();
        // The codes (no arc) whose own positions on a chosen axis this block writes.
        let mut points: BTreeSet<String> = BTreeSet::new();
        let additive = setup.params.additive;
        let writes_level = self.writes_level(block);
        let word_ids: Vec<TokId> = block.words.clone();
        let behind = block.behind_assignment();
        let writes_fpol = block.addresses().contains(FK_POLE);
        for id in word_ids {
            let token = block.tok(id);
            let address = addr(token);
            if vt(token).is_empty() {
                // NC-5: `Z–5.` with a dash pasted for the minus sign. Left as written, and
                // said so.
                if has(&setup.words, &address) {
                    if let Some((written, why)) =
                        script::unreadable_value(token, &block.lines[id.0].tokens)
                    {
                        outcomes.push(Out::skip(
                            id.0,
                            "unreadable",
                            format!("{}: {}; left as written", written, why),
                            &written,
                        ));
                    }
                }
                continue;
            }
            if behind.contains(&id) {
                let geometry = self.geometry_of(token, &address, &plain);
                if has(&setup.words, &address)
                    || cycle_words.contains(&id)
                    || geometry.is_some_and(|geo| has(&setup.chosen, &geo.1))
                {
                    let written = quote(&token.text);
                    let text = unread::behind_text(&written);
                    let text = text.trim_end_matches('.').to_string();
                    outcomes.push(Out::skip(id.0, "word-unread", text, &written));
                }
                continue;
            }
            if let Some((reason, message)) = block.kept.get(&id) {
                outcomes.push(Out::skip(
                    id.0,
                    reason,
                    message.clone(),
                    &quote(&token.text),
                ));
                continue;
            }
            let is_cycle = cycle_words.contains(&id);
            // NC-3: an absolute arc centre or a `CIP` intermediate point is a position of its
            // axis, moved with the end point or the arc is not left whole.
            let geo = if writes_level && address == TOOL_AXIS {
                // Absolute in every distance mode.
                Some(("absolute", address.clone()))
            } else {
                self.geometry_of(token, &address, &plain)
            };
            if let Some(geo) = geo.as_ref().filter(|geo| has(&setup.chosen, &geo.1)) {
                let owner = point_owner(&self.interp.entries, &plain, &address);
                if geo.0 == "expression" {
                    let message = match &owner {
                        Some(owner) => format!(
                            "{} is a position of {} on {} that cannot be computed, so the block cannot be moved or scaled in one piece",
                            quote(&token.text),
                            owner,
                            geo.1
                        ),
                        None => format!(
                            "{} is a coordinate of the arc that cannot be computed, so the arc cannot be moved or scaled with its end point",
                            quote(&token.text)
                        ),
                    };
                    block.refusal = Some((
                        if owner.is_some() {
                            "cycle-expression"
                        } else {
                            "arc-geometry"
                        },
                        message,
                    ));
                    return Ok(());
                }
                if let Some(owner) = owner {
                    points.insert(owner);
                }
                let outcome = self.word_outcome(
                    block,
                    id,
                    &address,
                    &plain,
                    &in_force,
                    None,
                    false,
                    Some(geo),
                    cycle_block,
                )?;
                geometry.push(outcomes.len());
                outcomes.push(outcome);
                continue;
            }
            let fk_axis = fk_point_axis(&address).filter(|axis| has(&setup.chosen, axis));
            if let Some(fk_axis) = fk_axis {
                let fk_why = if additive {
                    self.fk_points_kept(block)
                } else {
                    Some("scale")
                };
                let written = quote(&token.text);
                match fk_why {
                    None => {
                        // T121: the absolute points of an FK contour move with the shift.
                        let geo: Geometry = ("absolute", fk_axis.to_string());
                        outcomes.push(self.word_outcome(
                            block,
                            id,
                            &address,
                            &plain,
                            &in_force,
                            None,
                            false,
                            Some(&geo),
                            cycle_block,
                        )?);
                    }
                    Some("outside") => outcomes.push(Out::skip(
                        id.0,
                        "fk-point",
                        format!(
                            "{}: a point of an FK contour that does not lie wholly in the selection (its FPOL, a block it refers to, or more of its blocks are outside it); gEdit does not move it. Select the whole FK contour, or check it",
                            written
                        ),
                        &written,
                    )),
                    Some(_) => outcomes.push(Out::skip(
                        id.0,
                        "fk-point",
                        format!(
                            "{}: an absolute point of an FK contour; gEdit does not move it. Check the FK contour",
                            written
                        ),
                        &written,
                    )),
                }
                continue;
            }
            if !has(&setup.words, &address) && !is_cycle {
                continue;
            }
            if additive && has(&setup.chosen, &address) && writes_fpol && !self.fk_pole_moves(block)
            {
                // The pole of an FK contour stays with the contour's points.
                let written = quote(&token.text);
                outcomes.push(Out::skip(
                    id.0,
                    "fk-point",
                    format!(
                        "{}: the pole (FPOL) of an FK contour whose points are not moved (the contour does not lie wholly in the selection, or a block of it has a word gEdit does not classify); gEdit does not move it either. Check the FK contour",
                        written
                    ),
                    &written,
                ));
                continue;
            }
            let word_data: Option<String> = if pole_words.contains(&id) {
                None
            } else {
                let of =
                    |name: &String| format!("a value of {name}, not a position of this program");
                cycle_data.get(&id).map(of).or_else(|| data.clone())
            };
            let mut outcome = self.word_outcome(
                block,
                id,
                &address,
                &plain,
                &in_force,
                word_data.as_deref(),
                is_cycle,
                None,
                cycle_block,
            )?;
            // A word that stays as written for another reason keeps that reason.
            let owner = block.lines[id.0].owners.get(&id.1);
            let owned = owner.map(|code| {
                let why = format!("a value of {code}, so it is left as written");
                ("data", why)
            });
            let kept = owned
                .or_else(|| self.tap_feed(block, id))
                .or_else(|| self.lead_word(block, &address));
            if let Some((reason, why)) = kept.filter(|_| outcome.is_edit()) {
                let written = quote(&token.text);
                let text = format!("{written}: {why}");
                outcome = Out::skip(id.0, reason, text, &written);
            }
            outcomes.push(outcome);
        }
        for (line, word) in self.swallowed(block) {
            let text = unread::left_text(word);
            let text = text.trim_end_matches('.').to_string();
            outcomes.push(Out::skip(line, "word-unread", text, &quote(word)));
        }
        for (arg, class) in &cycle_args {
            outcomes.push(self.arg_outcome(block, arg, class.as_deref())?);
        }

        if let Some(id) = self.unread_points(block).first().copied() {
            // `POS1 (X+25 Y+33.5) POS2 (X+15 Y+3)`: one hole would move and the other one not.
            outcomes.retain(|outcome| outcome.skipped().is_some());
            let written = quote(&block.tok(id).text);
            outcomes.push(Out::skip(
                id.0,
                "unreadable",
                format!(
                    "{written}: gEdit cannot read this word of the pattern, so all points of this block are left as written; write a blank on both sides of each bracket"
                ),
                &written,
            ));
        }

        if !geometry.is_empty() && outcomes.iter().any(Out::is_edit) {
            let bad = geometry
                .iter()
                .map(|at| &outcomes[*at])
                .find(|o| o.skipped().is_some())
                .or_else(|| outcomes.iter().find(|o| o.blocks_piece()));
            if let Some((reason, message, written)) = bad.and_then(Out::skipped) {
                let why = after_colon(message);
                let refusal = if !points.is_empty() {
                    // The positions of a code that is no arc are moved with the block's
                    // other words or not at all.
                    (
                        if matches!(reason, "expression" | "unreadable") {
                            "cycle-expression"
                        } else {
                            "cycle-unresolved"
                        },
                        format!(
                            "{} cannot be changed ({}), so the block and the positions of {} cannot be changed together",
                            written,
                            why,
                            and_list(&sorted(&points))
                        ),
                    )
                } else {
                    (
                        "arc-geometry",
                        format!(
                            "{} cannot be changed ({}), so the arc's end point, centre and intermediate point cannot be changed together",
                            written, why
                        ),
                    )
                };
                block.refusal = Some(refusal);
                return Ok(());
            }
        }

        if let Some(group) = group {
            // A cycle is moved in one piece or not at all (R8), and so is the contour around
            // a pole (NC-2).
            if let Some((reason, message, written)) = outcomes
                .iter()
                .find(|o| o.blocks_piece())
                .and_then(Out::skipped)
            {
                let why = after_colon(message);
                let refusal = if self.groups[group].kind == GroupKind::Pole {
                    (
                        "pole",
                        format!(
                            "{} cannot be moved ({}), so the pole and the moves around it cannot be moved in one piece",
                            written, why
                        ),
                    )
                } else if self.groups[group].kind == GroupKind::Level {
                    (
                        if matches!(reason, "expression" | "unreadable") {
                            "cycle-expression"
                        } else {
                            "cycle-unresolved"
                        },
                        format!(
                            "{} cannot be changed ({}), so the cycles that return to this level are left as written with it",
                            written, why
                        ),
                    )
                } else {
                    (
                        if matches!(reason, "expression" | "unreadable") {
                            "cycle-expression"
                        } else {
                            "cycle-unresolved"
                        },
                        format!(
                            "{} cannot be moved ({}), so the cycle cannot be moved in one piece",
                            written, why
                        ),
                    )
                };
                block.refusal = Some(refusal);
                return Ok(());
            }
        }

        for outcome in outcomes {
            match outcome {
                Out::Edit {
                    line,
                    start,
                    end,
                    text,
                    rounded,
                    written,
                    is_cycle,
                } => {
                    block.changed += 1;
                    let shouted = upper(&written);
                    if setup
                        .via_arcs
                        .iter()
                        .any(|a| shouted.starts_with(a.as_str()))
                        && !is_cycle
                    {
                        block.arc_changed += 1;
                    }
                    if is_cycle {
                        block.cycle_changed += 1;
                    }
                    if rounded {
                        let old_value = block.lines[line].slice(start, end);
                        let new_word = if written.ends_with(&old_value) {
                            let keep = char_len(&written) - char_len(&old_value);
                            let head: String = written.chars().take(keep).collect();
                            format!("{}{}", head, text)
                        } else {
                            text.clone()
                        };
                        block.notes.push((
                            block.lines[line].number,
                            format!(
                                "{}: written as {}, rounded half away from zero to what the word's form can hold",
                                written, new_word
                            ),
                        ));
                    }
                    block.edits.push((line, start, end, text));
                }
                Out::Skip {
                    line,
                    reason,
                    message,
                    ..
                } => block
                    .word_findings
                    .push((block.lines[line].number, reason, message)),
                Out::SameNoted { line, written } => {
                    // D4-5: the change was asked for and rounded away; say so.
                    block.notes.push((
                        block.lines[line].number,
                        format!(
                            "{}: the change is smaller than this word's form can hold; rounded half away from zero, it stays {}",
                            written, written
                        ),
                    ));
                    block.rounded_back += 1;
                }
                Out::Same => {}
            }
        }
        Ok(())
    }

    /// A code that is no cycle writes chosen words that are positions of its own (Mazak
    /// `G34.1`: the centre, the radius and the start angle of a hole pattern).
    fn own_positions(&self, block: &Block<'a>, codes: &[&Json]) -> Refusal {
        let chosen: Vec<String> = block
            .word_tokens()
            .map(|(_, token)| addr(token))
            .filter(|address| has(&self.setup.words, address))
            .collect();
        codes.iter().find_map(|entry| {
            let cycle = !sets_of(&self.interp.entries, entry).get("cycle").is_null();
            if cycle || modal::axis_words_of(entry).is_some() {
                return None;
            }
            let own: Vec<String> = params_of(entry)
                .filter(|p| modal::position_of(p) == Some("other"))
                .map(|p| upper(&py_str(p.get("address"))))
                .collect();
            if !own.iter().any(|address| chosen.contains(address)) {
                return None;
            }
            Some((
                "cycle-position",
                format!(
                    "{} has positions of its own ({}) that a shift cannot judge",
                    name_of(entry),
                    and_list(&own)
                ),
            ))
        })
    }

    /// The first of the block reasons that are not about a cycle, or `None`.
    fn block_refusal(&self, block: &Block<'a>, codes: &[&'a Json]) -> Refusal {
        let setup = &self.setup;
        let interp = &self.interp;
        if let Some(unknown) = &block.unknown {
            return Some((
                "unknown-code",
                format!(
                    "{} is not in the code database, and a code nobody described may be a machine position or a frame",
                    unknown
                ),
            ));
        }
        if let Some(system) = interp.unknown_system() {
            return Some((
                "frame",
                format!(
                    "gEdit cannot tell which work coordinate system {} (line {}) selects, because its number is not written as a plain number; it may be the machine's own, so a shift of the program cannot be judged",
                    system.code, system.line
                ),
            ));
        }
        if let Some(system) = interp.other_system() {
            return Some((
                "frame",
                format!(
                    "written in another work coordinate system for this block ({}): what a shift of the program's coordinates does there cannot be judged",
                    system.code
                ),
            ));
        }
        let machine = interp
            .machine_system()
            .filter(|system| !codes.iter().any(|entry| name_of(entry) == system.code))
            .map(|system| format!("{} (line {})", system.code, system.line))
            .or_else(|| {
                let system = interp
                    .machine_system()
                    .map(|system| format!("{}, line {}", system.code, system.line));
                codes
                    .iter()
                    .find(|entry| modal::axis_words_of(entry) == Some("machine"))
                    .map(|entry| name_of(entry))
                    .or(system)
            });
        if let Some(code) = machine {
            return Some((
                "machine-position",
                format!(
                    "a machine position ({}): its positions are not in the program's coordinates, so a shift of the program does not apply to them",
                    code
                ),
            ));
        }
        if let Some(frame) = interp.frame() {
            let unread = interp
                .code_entry(&frame.code)
                .is_some_and(|entry| entry.frame_unread);
            if unread {
                let place = if block.opens_frame {
                    format!("{} is written here", frame.code)
                } else {
                    format!("{} (line {}) is in force here", frame.code, frame.line)
                };
                return Some((
                    "frame",
                    format!(
                        "{}, and gEdit cannot read the positions under it as positions of the program",
                        place
                    ),
                ));
            }
            if interp.entry(&frame.code).is_some_and(modal::from_start) {
                let at = if block.opens_frame {
                    frame.code.clone()
                } else {
                    format!("{} (line {})", frame.code, frame.line)
                };
                return Some(("frame", geom::start_frame_text(&at)));
            }
            let place = if block.opens_frame {
                format!("opens a coordinate frame ({})", frame.code)
            } else {
                format!(
                    "inside the coordinate frame of {} (line {})",
                    frame.code, frame.line
                )
            };
            return Some((
                "frame",
                format!(
                    "{}: what a shift of the program's coordinates does there cannot be judged",
                    place
                ),
            ));
        }
        if interp.tcp().is_none() && !block.tilt_turned.is_empty() {
            // NC-4: a linear word is a position in the workpiece only while every rotary
            // axis that turns it stands at zero.
            let rotary = sorted(&block.tilt_turned);
            if block.tilt_moves {
                return Some((
                    "rotary-without-tcp",
                    format!(
                        "moves {} together with {} while tool centre point control is off: the tool tip does not move by the shift there",
                        and_list(&rotary),
                        and_list(&block.tilt_words)
                    ),
                ));
            }
            let one = rotary.len() == 1;
            return Some((
                "rotary-without-tcp",
                format!(
                    "writes {} while {} {} turned (or {} angle is not known) and tool centre point control is off: the tool tip does not move by the shift there",
                    and_list(&block.tilt_words),
                    and_list(&rotary),
                    if one { "is" } else { "are" },
                    if one { "its" } else { "their" }
                ),
            ));
        }
        let drilling = self.interp.active_cycle().and_then(|code| {
            let entry = self.interp.entry(code)?;
            (self.interp.entries.of(entry).sets.text("cycle") == Some("start")).then_some(code)
        });
        if let Some(cycle) = drilling {
            if let Some(probe) = codes
                .iter()
                .find(|entry| self.interp.entries.of(entry).may_stop_short)
            {
                return Some((
                    "cycle-not-reviewed",
                    format!(
                        "{} is a move that a signal can end, and the control's manual does not say what it does while {} is in force",
                        name_of(probe),
                        cycle
                    ),
                ));
            }
        }
        for entry in codes {
            if !self.interp.entries.of(entry).call {
                continue;
            }
            // NC-6: a program call hands the block's words to another program.
            let hits: Vec<String> = block
                .word_tokens()
                .filter(|(_, t)| {
                    has(&setup.words, &addr(t)) && vt(t).chars().any(|c| c.is_ascii_digit())
                })
                .map(|(_, t)| quote(&t.text))
                .collect();
            if !hits.is_empty() {
                return Some((
                    "cycle-not-reviewed",
                    format!(
                        "{} runs another program and hands it {}, which may be a position of this program that nobody described",
                        name_of(entry),
                        and_list(&hits)
                    ),
                ));
            }
        }
        if !setup.params.additive {
            for entry in codes {
                if !entry.get("shift").is_true() {
                    continue;
                }
                let hits: Vec<String> = block
                    .word_tokens()
                    .filter(|(_, t)| {
                        let address = addr(t);
                        has(&setup.words, &address)
                            && (has(&setup.axes, &address) || setup.is_twin(&address))
                            && !vt(t).is_empty()
                    })
                    .map(|(_, t)| quote(&t.text))
                    .collect();
                if !hits.is_empty() {
                    return Some((
                        "not-scaled",
                        format!(
                            "{} shifts or sets the coordinate system by {}, and whether that shift scales with the program cannot be judged",
                            name_of(entry),
                            and_list(&hits)
                        ),
                    ));
                }
            }
        }
        None
    }

    /// NC-2: the pole and the moves around it.
    fn judge_pole(&self, block: &Block<'a>, pole_words: &mut HashSet<TokId>) -> Refusal {
        let setup = &self.setup;
        if !setup.params.additive {
            return Some((
                "pole",
                "a multiply or divide cannot scale the polar radii of the moves around the pole with it, so the pole and those moves are left as written".to_string(),
            ));
        }
        if !block.pole_set {
            return None;
        }
        let written: Vec<(TokId, String)> = block
            .word_tokens()
            .filter(|(_, t)| has(&setup.axes, &addr(t)) && !vt(t).is_empty())
            .map(|(id, t)| (id, addr(t)))
            .collect();
        let pair = match plane_axes(self.plane()) {
            Some(pair) => pair,
            None => {
                if written
                    .iter()
                    .any(|(_, address)| has(&setup.words, address))
                {
                    return Some((
                        "pole",
                        "the working plane is not known here, so the axes the pole lies on are not certain".to_string(),
                    ));
                }
                return None;
            }
        };
        for (id, address) in written {
            if pair.contains(&address.as_str()) {
                pole_words.insert(id);
            }
        }
        None
    }

    /// T009: a block that runs a single pass (the lathe's `G90`, `G92`, `G94`).
    fn judge_pass(&self, block: &Block<'a>, cycle_data: &mut HashMap<TokId, String>) -> Refusal {
        let entry = self.pass_entry;
        let lengths = pass_lengths(entry);
        if lengths.is_empty() {
            return None;
        }
        let name = code_of(entry, "the cycle");
        for (id, token) in block.word_tokens() {
            if along_of(&lengths, &addr(token)).is_some()
                && !vt(token).is_empty()
                && !modal::is_assignment(token)
            {
                cycle_data.insert(id, name.clone());
            }
        }
        let scaled = &self.setup.scaled_axes;
        if scaled.is_empty() {
            return None;
        }
        for (address, along) in &lengths {
            let hit: Vec<String> = self
                .along_axes(along)
                .intersection(scaled)
                .cloned()
                .collect();
            let (literal, written, line) = match self.pass_values.get(address) {
                Some(found) => found,
                None => continue,
            };
            if hit.is_empty() || is_zero(literal.as_ref()) {
                continue;
            }
            let place = if along == "plane" {
                "in the working plane".to_string()
            } else {
                format!("along {}", along)
            };
            if block.lines.iter().any(|l| l.number == *line) {
                return Some((
                    "not-scaled",
                    format!(
                        "{} writes {}, a length {} that is not scaled with {}, so the pass cannot be scaled in one piece",
                        name,
                        written,
                        place,
                        and_list(&hit)
                    ),
                ));
            }
            return Some((
                "not-scaled",
                format!(
                    "{} of line {} is still in force for {}, a length {} that is not scaled with {}, so the pass cannot be scaled in one piece",
                    written,
                    line,
                    name,
                    place,
                    and_list(&hit)
                ),
            ));
        }
        None
    }

    /// A word on an axis address that a code of the block, or the motion code in force,
    /// declares as no position is a value of that code, never a position of the axis.
    fn mark_code_values(&self, block: &Block<'a>, cycle_data: &mut HashMap<TokId, String>) {
        let setup = &self.setup;
        let mut entries = block.codes();
        entries.extend(self.motion_lengths(block));
        for (id, token) in block.word_tokens() {
            let address = addr(token);
            if cycle_data.contains_key(&id)
                || !has(&setup.words, &address)
                || !(has(&setup.axes, &address) || setup.is_twin(&address))
                || vt(token).is_empty()
            {
                continue;
            }
            if let Some(owner) = entries
                .iter()
                .find(|e| position(param_named(e, &address)) == Some("none"))
            {
                cycle_data.insert(id, name_of(owner));
            }
        }
    }

    /// A length written in this block for a code that is neither a cycle nor a single pass.
    fn judge_lengths(
        &self,
        block: &mut Block<'a>,
        cycle_data: &mut HashMap<TokId, String>,
    ) -> Refusal {
        let mut entries: Vec<&'a Json> = Vec::new();
        for entry in block.codes().into_iter().chain(self.motion_lengths(block)) {
            if self.pass_entry.is_some_and(|pass| same(pass, entry))
                || !sets_of(&self.interp.entries, entry).get("cycle").is_null()
                || entries.iter().any(|known| same(known, entry))
            {
                continue;
            }
            entries.push(entry);
        }
        let scaled = &self.setup.scaled_axes;
        let chosen = &self.setup.words;
        let mut found: Vec<(&'a Json, TokId, String)> = Vec::new();
        let word_ids: Vec<TokId> = block.words.clone();
        for entry in &entries {
            let lengths = pass_lengths(Some(entry));
            for id in &word_ids {
                let token = block.tok(*id);
                let address = addr(token);
                let along = match along_of(&lengths, &address) {
                    Some(along) if !vt(token).is_empty() && !modal::is_assignment(token) => {
                        along.to_string()
                    }
                    _ => continue,
                };
                if has(chosen, &address) {
                    if sets_of(&self.interp.entries, entry).text("path") == Some("arc") {
                        let refusal = self.chosen_radius(block, entry, *id, &along);
                        if refusal.is_some() {
                            return refusal;
                        }
                    }
                    continue; // a corner word of a chosen address: changed as asked
                }
                found.push((entry, *id, along));
            }
        }
        for (entry, id) in &block.keyword_values {
            let lengths = pass_lengths(Some(entry));
            if let Some(along) = along_of(&lengths, &upper(&name_of(entry))) {
                if !vt(block.tok(*id)).is_empty() {
                    found.push((entry, *id, along.to_string()));
                }
            }
        }
        for id in &word_ids {
            // A word written with `=` that is a code of its own and describes its value.
            let token = block.tok(*id);
            let address = addr(token);
            if !modal::is_assignment(token) || vt(token).is_empty() {
                continue;
            }
            if let Some(entry) = self.entry(&address) {
                if let Some(along) = along_of(&pass_lengths(Some(entry)), &address) {
                    found.push((entry, *id, along.to_string()));
                }
            }
        }
        for (entry, id, along) in found {
            let token = block.tok(id);
            let name = name_of(entry);
            cycle_data.insert(id, name.clone());
            let hit: Vec<String> = self
                .along_axes(&along)
                .intersection(scaled)
                .cloned()
                .collect();
            if hit.is_empty() || is_zero(token.value.as_ref()) {
                continue;
            }
            let place = if along == "plane" {
                "in the working plane".to_string()
            } else {
                format!("along {}", along)
            };
            let who = if name == addr(token) {
                format!("{} is", quote(&token.text))
            } else if token.address.is_none() {
                format!(
                    "{} writes {},",
                    name,
                    quote(&format!("{} {}", name, strip(&token.text)))
                )
            } else {
                format!("{} writes {},", name, quote(&token.text))
            };
            return Some((
                "not-scaled",
                format!(
                    "{} a length {} that is not scaled with {}, so the block cannot be scaled in one piece",
                    who,
                    place,
                    and_list(&hit)
                ),
            ));
        }
        if !block.modal_before.is_empty() && self.positions(block) {
            for length in &block.modal_before {
                let hit: Vec<String> = self
                    .along_axes(&length.along)
                    .intersection(scaled)
                    .cloned()
                    .collect();
                if hit.is_empty() {
                    continue;
                }
                let place = if length.along == "plane" {
                    "in the working plane".to_string()
                } else {
                    format!("along {}", length.along)
                };
                return Some((
                    "not-scaled",
                    format!(
                        "{} of line {} is still in force and rounds this block's corner, a length {} that is not scaled with {}, so the block cannot be scaled in one piece",
                        length.written,
                        length.line,
                        place,
                        and_list(&hit)
                    ),
                ));
            }
        }
        None
    }

    /// The axes of the plane in force and how a finding names it; every axis of a plane while
    /// the plane is not known.
    fn plane_of(&self) -> (BTreeSet<String>, String) {
        let plane = self.plane();
        match plane_axes(plane) {
            Some(pair) => (set_of(&pair), format!("the {} plane", plane)),
            None => (
                set_of(&["X", "Y", "Z"]),
                "a plane that is not known here".to_string(),
            ),
        }
    }

    /// The axes of the plane in force a multiply or divide scales.
    fn plane_scaled(&self) -> BTreeSet<String> {
        self.plane_of()
            .0
            .intersection(&self.setup.scaled_axes)
            .cloned()
            .collect()
    }

    /// NCR-5: the radius of an arc, written with a chosen address.
    fn chosen_radius(
        &self,
        block: &mut Block<'a>,
        entry: &Json,
        id: TokId,
        along: &str,
    ) -> Refusal {
        let name = name_of(entry);
        let written = quote(&block.tok(id).text);
        if self.setup.params.additive {
            block.kept.insert(
                id,
                (
                    "data",
                    format!(
                        "{}: the radius of the arc of {}; a shift does not change a radius, so it is left as written",
                        written, name
                    ),
                ),
            );
            return None;
        }
        let axes = self.along_axes(along);
        let hit: BTreeSet<String> = axes
            .intersection(&self.setup.scaled_axes)
            .cloned()
            .collect();
        if hit == axes {
            return None;
        }
        let place = if along == "plane" {
            self.plane_of().1
        } else {
            format!("along {}", along)
        };
        if hit.is_empty() {
            block.kept.insert(
                id,
                (
                    "data",
                    format!(
                        "{}: the radius of the arc of {} in {}, which this run does not scale, so it is left as written",
                        written, name, place
                    ),
                ),
            );
            return None;
        }
        let rest: Vec<String> = axes.difference(&hit).cloned().collect();
        Some((
            "not-scaled",
            format!(
                "{} writes {}, the radius of an arc in {}, which this run scales along {} but not along {}, so the arc cannot be scaled in one piece",
                name,
                written,
                place,
                and_list(&sorted(&hit)),
                and_list(&rest)
            ),
        ))
    }

    /// The addresses the codes of the block, the motion code and the single pass in force
    /// describe.
    fn described(&self, block: &Block<'a>) -> HashSet<String> {
        let mut out = HashSet::new();
        let pass = self.pass_entry.filter(|entry| entry.as_obj().is_some());
        for entry in block
            .codes()
            .into_iter()
            .chain(self.motion_lengths(block))
            .chain(pass)
        {
            for param in params_of(entry) {
                if let Some(address) = param.get("address").as_str().filter(|a| !a.is_empty()) {
                    out.insert(upper(address));
                }
            }
        }
        out
    }

    /// NCR-8: a multiply or divide that scales one axis of the plane but not the other turns
    /// an arc into an ellipse, which no arc code can write.
    fn arc_refusal(&self, block: &Block<'a>) -> Refusal {
        let scaled = &self.setup.scaled_axes;
        if scaled.is_empty() || block.word_cycle {
            return None;
        }
        let (axes, place) = self.plane_of();
        let hit: BTreeSet<String> = axes.intersection(scaled).cloned().collect();
        if hit.is_empty() || hit == axes {
            return None;
        }
        let codes = block.codes();
        if codes
            .iter()
            .any(|e| modal::axis_words_of(e) == Some("data") || self.interp.entries.of(e).call)
        {
            return None;
        }
        let mut arc = codes
            .iter()
            .find(|e| sets_of(&self.interp.entries, e).text("path") == Some("arc"))
            .copied();
        if arc.is_none()
            && self.motion_entry.is_some_and(|entry| {
                sets_of(&self.interp.entries, entry).text("path") == Some("arc")
            })
            && self.positions(block)
        {
            arc = self.motion_entry;
        }
        let what = match arc {
            Some(arc) => format!("runs the arc of {}", name_of(arc)),
            None => {
                let described = self.described(block);
                let centre = block.word_tokens().map(|(_, t)| t).find(|t| {
                    let address = addr(t);
                    has(&self.setup.arc_addresses, &address)
                        && !vt(t).is_empty()
                        && !modal::is_assignment(t)
                        && !described.contains(&address)
                })?;
                format!(
                    "writes {}, an arc centre or a chamfer of the path,",
                    quote(&centre.text)
                )
            }
        };
        let rest: Vec<String> = axes.difference(&hit).cloned().collect();
        Some((
            "not-scaled",
            format!(
                "{} in {}, which this run scales along {} but not along {}, so the arc cannot be scaled in one piece",
                what,
                place,
                and_list(&sorted(&hit)),
                and_list(&rest)
            ),
        ))
    }

    /// NCR-6: a chamfer, a rounding or an angle the path writes with a word no code describes
    /// keeps its size under a multiply or divide of an axis of the plane.
    fn corner_refusal(&self, block: &Block<'a>) -> Refusal {
        let setup = &self.setup;
        let hit = self.plane_scaled();
        if hit.is_empty() {
            return None;
        }
        let mut found: Option<&Token> = block
            .word_tokens()
            .map(|(_, t)| t)
            .find(|t| t.address.as_deref().unwrap_or("").starts_with(',') && !vt(t).is_empty());
        let codes = block.codes();
        let motion = if block.word_cycle {
            None
        } else {
            self.motion_entry.filter(|entry| entry.as_obj().is_some())
        };
        if found.is_none() {
            if let Some(motion) = motion {
                if sets_of(&self.interp.entries, motion).text("path") != Some("arc")
                    && sets_of(&self.interp.entries, motion).text("motion") != Some("rapid")
                    && !codes.iter().any(|e| {
                        modal::axis_words_of(e) == Some("data") || self.interp.entries.of(e).call
                    })
                    && (self.positions(block)
                        || codes
                            .iter()
                            .any(|e| e.get("group").as_str() == Some("motion")))
                {
                    let described = self.described(block);
                    for (_, token) in block.word_tokens() {
                        let address = addr(token);
                        if address == "C" {
                            if has(&setup.axes, &address) && !setup.lathe {
                                continue;
                            }
                        } else if address != "R" {
                            continue;
                        }
                        if vt(token).is_empty()
                            || modal::is_assignment(token)
                            || is_zero(token.value.as_ref())
                        {
                            continue;
                        }
                        if described.contains(&address) || has(&setup.words, &address) {
                            continue;
                        }
                        found = Some(token);
                        break;
                    }
                }
            }
        }
        let found = found?;
        let written = quote(&found.text);
        let what = if addr(found) == "C" && has(&setup.axes, "C") {
            format!(
                "{} may be a chamfer of the path (or a move of the C axis, by a setting of the control)",
                written
            )
        } else {
            format!(
                "{} is a chamfer, a rounding or an angle of the path",
                written
            )
        };
        Some((
            "not-scaled",
            format!(
                "{}, which is not scaled with {}, so the block cannot be scaled in one piece",
                what,
                and_list(&sorted(&hit))
            ),
        ))
    }

    /// NCR-7: the lengths of a move code written in its block that say how the tool reaches
    /// or leaves the contour, not the contour. Process values: kept.
    fn process_values(&self, block: &Block<'a>) -> Vec<(TokId, &'a Json)> {
        let mut out: Vec<(TokId, &'a Json)> = Vec::new();
        for entry in block.codes() {
            if entry.get("group").as_str() != Some("motion")
                || !sets_of(&self.interp.entries, entry).get("cycle").is_null()
            {
                continue;
            }
            for param in params_of(entry) {
                let address = match param.get("address").as_str() {
                    Some(address) => upper(address),
                    None => continue,
                };
                if param.get("unit").as_str() != Some("length")
                    || length_along(Some(param)).is_some()
                    || modal::position_of(param).is_some()
                    || param.get("axis").truthy()
                {
                    continue;
                }
                for (id, token) in block.word_tokens() {
                    if addr(token) != address || vt(token).is_empty() || modal::is_assignment(token)
                    {
                        continue;
                    }
                    if !is_zero(token.value.as_ref()) && !out.iter().any(|(known, _)| *known == id)
                    {
                        out.push((id, entry));
                    }
                }
            }
        }
        out
    }

    /// NCR-7: a multiply or divide of the plane scales the end point of an approach or a
    /// departure and keeps its length and radius, with a warning.
    fn judge_process_values(&self, block: &mut Block<'a>) {
        let scaled = !self.plane_scaled().is_empty();
        for (id, entry) in self.process_values(block) {
            let token = block.tok(id);
            let written = quote(&token.text);
            if scaled {
                block.kept.insert(
                    id,
                    (
                        "process-value",
                        format!(
                            "{}: a size of {}, kept; check the approach fits the scaled contour",
                            written,
                            name_of(entry)
                        ),
                    ),
                );
            } else if has(&self.setup.words, &addr(token)) {
                block.kept.insert(
                    id,
                    (
                        "data",
                        format!(
                            "{}: a value of {}, not a position of this program",
                            written,
                            name_of(entry)
                        ),
                    ),
                );
            }
        }
    }

    /// NC-3: `(mode, axis)` for a word that is a coordinate of an arc other than its end
    /// point, `expression` for one the script cannot compute; `None` for every other word.
    fn geometry_of(&self, token: &Token, address: &str, codes: &[&Json]) -> Option<Geometry> {
        let setup = &self.setup;
        if let Some(axis) = param_axis(codes, address) {
            if token.value.is_some() {
                return Some(("follows", axis));
            }
            let (mode, literal, _) = function_value(token);
            return Some(match mode {
                Some(mode) if literal.is_some() => (mode, axis),
                _ => ("expression", axis),
            });
        }
        let paired = match arc_axis(address) {
            Some(paired) if has(&setup.arc_addresses, address) => paired.to_string(),
            _ => return None,
        };
        if token.value.is_some() {
            return setup.centre_absolute.then_some(("absolute", paired));
        }
        let (mode, literal, _) = function_value(token);
        if mode == Some("absolute") {
            return Some(if literal.is_some() {
                ("absolute", paired)
            } else {
                ("expression", paired)
            });
        }
        if has(&setup.via_arcs, address) && literal.is_none() {
            // A centre a multiply would scale with the end point but cannot compute.
            return Some(("expression", paired));
        }
        None
    }

    /// R8: whether this block's cycle can be judged, and which of its values move with it.
    /// Fills `cycle_data` with the words that are values of the cycle (NC-16).
    fn judge_cycle(
        &self,
        block: &Block<'a>,
        group: &Group<'a>,
        cycle_words: &mut HashSet<TokId>,
        cycle_args: &mut Vec<(Arg, Option<String>)>,
        cycle_data: &mut HashMap<TokId, String>,
    ) -> Refusal {
        let setup = &self.setup;
        let name = code_of(group.entry, "the cycle");
        if group.kind == GroupKind::Macro {
            // A modal code whose words are data but which calls nothing (`G22`, the area the
            // tool may not enter).
            let calls = |entry: &Json| {
                self.interp.entries.of(entry).calls()
                    || entry.get("group").as_str() == Some("macro")
                    || matches!(
                        sets_of(&self.interp.entries, entry).text("cycle"),
                        Some("call-modal-next")
                    )
            };
            if group.entry.is_some_and(|entry| !calls(entry)) {
                return Some((
                    "cycle-not-reviewed",
                    format!(
                        "{} stays in force from here on, and its words may be positions nobody described",
                        name
                    ),
                ));
            }
            return Some((
                "cycle-not-reviewed",
                format!(
                    "the modal macro call of {} runs after every position, and its arguments may be positions nobody described",
                    name
                ),
            ));
        }
        if group.kind == GroupKind::Undefined {
            return Some((
                "cycle-not-reviewed",
                "a cycle call while no reviewed cycle is defined".to_string(),
            ));
        }
        let entry = match group.entry {
            Some(entry) => entry,
            None => {
                let what = if let Some(generic) = &block.generic_cycle {
                    generic.clone()
                } else if group.kind == GroupKind::Define {
                    format!("the cycle it runs (line {})", group.line)
                } else {
                    block
                        .calls
                        .iter()
                        .filter(|(e, _)| e.is_none())
                        .filter_map(|(_, id)| block.tok(*id).address.clone())
                        .find(|address| !address.is_empty())
                        .unwrap_or_else(|| "the cycle".to_string())
                };
                return Some((
                    "cycle-not-reviewed",
                    format!(
                        "{} is not in the code database, so nobody reviewed its positions",
                        what
                    ),
                ));
            }
        };
        if !reviewed(entry) {
            return Some((
                "cycle-not-reviewed",
                format!("nobody reviewed the positions of {} (roadmap R8)", name),
            ));
        }

        let args = self.cycle_values(block, group);
        let cycle_block = block.cycle_block();
        let shown_value = |arg: &Arg| -> String {
            if arg.kind != ArgKind::Word {
                quote(&format!("{}={}", self.shown(entry, arg), arg.text))
            } else {
                quote(&arg.text)
            }
        };
        for arg in &args {
            let param = self.param_of(entry, arg, cycle_block);
            if arg.kind == ArgKind::Word && has(&setup.axes, &arg.name) && position(param).is_none()
            {
                continue; // an axis word: it moves as one
            }
            if param.is_none() {
                if arg.kind == ArgKind::Call {
                    return Some((
                        "cycle-not-reviewed",
                        format!(
                            "argument {} of {} is {}, and the code database describes only {}",
                            arg.position,
                            name,
                            quote(&arg.text),
                            params_of(entry).count()
                        ),
                    ));
                }
                return Some((
                    "cycle-not-reviewed",
                    format!(
                        "{} writes {}, which the code database does not describe",
                        name,
                        quote(&arg.text)
                    ),
                ));
            }
            if position(param).is_none() {
                return Some((
                    "cycle-not-reviewed",
                    format!(
                        "nobody reviewed {} of {} (roadmap R8)",
                        self.shown(entry, arg),
                        name
                    ),
                ));
            }
            if arg.kind == ArgKind::Word && (is_cycle_value(param) || is_packed_count(entry, param))
            {
                // NC-16: a reviewed parameter that is no position and may be a length is a
                // value of the cycle, not a coordinate of the program.
                if let Some(id) = arg.token {
                    cycle_data.insert(id, name.clone());
                }
            }
        }
        for own in std::iter::once(entry).chain(block.call_entries.iter().copied()) {
            let others: Vec<String> = params_of(own)
                .filter(|p| modal::position_of(p) == Some("other"))
                .map(|p| py_str(p.get("address")))
                .collect();
            if !others.is_empty() {
                return Some((
                    "cycle-position",
                    format!(
                        "{} has positions of its own ({}) that a shift cannot judge",
                        name_of(own),
                        and_list(&others)
                    ),
                ));
            }
        }
        for arg in &args {
            if position(self.param_of(entry, arg, cycle_block)) != Some("mode")
                || strip(&arg.text).is_empty()
            {
                continue;
            }
            let zero = arg
                .literal
                .as_ref()
                .is_some_and(|literal| lex::decimal_of(literal).is_zero());
            if !zero {
                return Some((
                    "cycle-mode",
                    format!(
                        "{} is {}, a mode the cycle reads its positions in that a shift cannot judge",
                        self.shown(entry, arg),
                        quote(&arg.text)
                    ),
                ));
            }
        }
        let tool_axis: Vec<String> = params_of(entry)
            .filter(|p| modal::position_of(p) == Some("tool-axis"))
            .map(|p| py_str(p.get("address")))
            .collect();
        let plane = self.plane();
        if !tool_axis.is_empty() && plane != "XY" {
            let place = if plane == "ZX" || plane == "YZ" {
                format!("the plane is {}", plane)
            } else {
                "the plane is not known here".to_string()
            };
            return Some((
                "cycle-plane",
                format!(
                    "{}, so the tool axis {} of {} lie on is not certain",
                    place,
                    and_list(&tool_axis),
                    name
                ),
            ));
        }
        if !tool_axis.is_empty() && matches!(group.kind, GroupKind::Modal | GroupKind::Single) {
            // W can be the tool axis in place of Z, U and V the hole position: a change of
            // one of the two axes would change a part of the cycle.
            let second = block
                .word_tokens()
                .find(|(_, t)| {
                    let address = addr(t);
                    has(&setup.linear, &address)
                        && !setup.is_twin(&address)
                        && !vt(t).is_empty()
                        && crate::path::parallel_axis(&address).is_some_and(|basic| {
                            has(&setup.chosen, basic) || has(&setup.chosen, &address)
                        })
                })
                .map(|(_, t)| quote(&t.text));
            if let Some(second) = second {
                return Some((
                    "cycle-plane",
                    format!(
                        "writes {} while {} is in force: U, V and W can stand for X, Y and Z there, so the tool axis is not certain",
                        second, name
                    ),
                ));
            }
        }
        if self.level_group.is_none() && self.uses_level(block, group) {
            return Some((
                "cycle-unresolved",
                format!(
                    "{} returns to a level that no block above it writes, so whether that level moves with it is not known",
                    name
                ),
            ));
        }
        // What moves with a shift of the tool axis.
        for arg in &args {
            if position(self.param_of(entry, arg, cycle_block)) != Some("tool-axis")
                || strip(&arg.text).is_empty()
            {
                continue;
            }
            if arg.kind == ArgKind::Word {
                let id = match arg.token {
                    Some(id) => id,
                    None => continue,
                };
                // I, J or K as a level on the tool axis (Brother `G181`): chosen beside an
                // axis the letter stands for an arc centre, which this word is not.
                let level_only = has(&setup.arc_addresses, &arg.name)
                    && !setup.asks_for_numbers(&arg.name)
                    && !setup.moves_tool_axis;
                // An address word follows the distance mode like any word.
                if level_only {
                    if has(&setup.targets, &arg.name) {
                        cycle_data.insert(id, name.clone());
                    }
                } else if setup.moves_tool_axis || has(&setup.targets, &arg.name) {
                    cycle_words.insert(id);
                }
                continue;
            }
            if !setup.moves_tool_axis {
                continue;
            }
            if arg.literal.is_none() {
                return Some((
                    "cycle-expression",
                    format!(
                        "{} is written as {}, a variable or an expression, so it cannot be moved with the {} words",
                        self.shown(entry, arg),
                        quote(&arg.text),
                        TOOL_AXIS
                    ),
                ));
            }
            let class = machine::number_class_of(
                TOOL_AXIS,
                setup.profile,
                self.interp.feed_unit(),
                &[],
                false,
                &[],
                None,
            );
            let mut moved = arg.clone();
            if arg.kind == ArgKind::Call {
                moved.name = self.shown(entry, arg);
            }
            cycle_args.push((moved, class));
        }
        let refusal = self
            .empty_tool_axis(block, group, entry, &args)
            .or_else(|| self.start_level(block, group));
        if refusal.is_some() {
            return refusal;
        }
        // T012: a length of the cycle that lies along an axis or in the working plane.
        if !setup.scaled_axes.is_empty() {
            for arg in &args {
                let along = match length_along(self.param_of(entry, arg, cycle_block)) {
                    Some(along) if !strip(&arg.text).is_empty() => along,
                    _ => continue,
                };
                let hit: Vec<String> = self
                    .along_axes(&along)
                    .intersection(&setup.scaled_axes)
                    .cloned()
                    .collect();
                if hit.is_empty() || is_zero(arg.literal.as_ref()) {
                    continue;
                }
                let place = if along == "plane" {
                    "in the working plane".to_string()
                } else {
                    format!("along {}", along)
                };
                return Some((
                    "not-scaled",
                    format!(
                        "{} writes {}, a length {} that is not scaled with {}, so the cycle cannot be scaled in one piece",
                        name,
                        shown_value(arg),
                        place,
                        and_list(&hit)
                    ),
                ));
            }
        }
        // NC-16: a cycle with axis values of its own and no position on the tool axis (the
        // Fanuc lathe's `G71`-`G76`).
        let own_axes = tool_axis.is_empty() && self.has_axis_values(entry);
        let scales = setup
            .chosen
            .iter()
            .any(|a| has(&setup.linear, a) || setup.is_twin(a));
        if !setup.params.additive && (setup.moves_tool_axis || (own_axes && scales)) {
            // CODE-8: a multiply or divide of the tool axis scales the cycle's positions, but
            // not a depth or a distance written as one of its other parameters.
            let codes = block.codes();
            let plain: Vec<&Json> = codes.iter().map(|e| &**e).collect();
            let data_axes = own_axes && modal::axis_words_of(entry) == Some("data");
            for arg in &args {
                let param = self.param_of(entry, arg, cycle_block);
                if strip(&arg.text).is_empty() {
                    continue;
                }
                if position(param) != Some("none") {
                    // NC-16: the axis words of a cycle whose axis words are data are lengths.
                    if !(data_axes
                        && arg.kind == ArgKind::Word
                        && has(&setup.axes, &arg.name)
                        && position(param).is_none())
                    {
                        continue;
                    }
                } else if param.is_some_and(|param| {
                    param
                        .get("unit")
                        .as_str()
                        .is_some_and(|unit| NOT_A_LENGTH.contains(&unit))
                }) {
                    continue;
                }
                if is_zero(arg.literal.as_ref()) {
                    continue;
                }
                if arg.kind == ArgKind::Word && position(param) == Some("none") {
                    let class = self.number_class(&arg.name, &plain, &[entry], cycle_block);
                    if class
                        .as_deref()
                        .is_some_and(|class| class != "length" && class != "increment")
                    {
                        continue;
                    }
                }
                return Some((
                    "not-scaled",
                    format!(
                        "{} writes {}, which may be a depth or a distance a multiply or divide does not scale, so the cycle cannot be scaled in one piece",
                        name,
                        shown_value(arg)
                    ),
                ));
            }
            if own_axes && !data_axes {
                // NC-16: a block that scales an end point of such a cycle and leaves out its
                // lengths.
                let scaled = args.iter().any(|arg| {
                    arg.kind == ArgKind::Word
                        && has(&setup.words, &arg.name)
                        && has(&setup.axes, &arg.name)
                        && position(self.param_of(entry, arg, cycle_block)).is_none()
                });
                let lengths = self.length_params(entry, &plain, cycle_block);
                if scaled && !lengths.is_empty() {
                    return Some((
                        "not-scaled",
                        format!(
                            "{} has depths or distances of its own ({}) that a multiply or divide does not scale, so the cycle cannot be scaled in one piece",
                            name,
                            and_list(&lengths)
                        ),
                    ));
                }
            }
        }
        None
    }

    /// NCR-9b: a call with an empty `tool-axis` argument is left as written under a shift of
    /// the tool axis, unless the argument's twin is written.
    fn empty_tool_axis(
        &self,
        block: &Block<'a>,
        group: &Group<'a>,
        entry: &'a Json,
        args: &[Arg],
    ) -> Refusal {
        let setup = &self.setup;
        if group.kind != GroupKind::Call || !setup.params.additive || !setup.moves_tool_axis {
            return None;
        }
        if !block
            .calls
            .iter()
            .any(|(call_entry, _)| call_entry.is_some_and(|e| same(e, entry)))
        {
            return None; // a position under `MCALL`: the call's block is judged
        }
        let params: Vec<&Json> = params_of(entry).collect();
        let written: HashSet<usize> = args
            .iter()
            .filter(|arg| arg.kind == ArgKind::Call && !strip(&arg.text).is_empty())
            .map(|arg| arg.position)
            .collect();
        let name = name_of(entry);
        let address_of = |param: &Json| -> String {
            if param.get("address").truthy() {
                py_str(param.get("address"))
            } else {
                String::new()
            }
        };
        for (at, param) in params.iter().enumerate() {
            let index = at + 1;
            if modal::position_of(param) != Some("tool-axis") || written.contains(&index) {
                continue;
            }
            let mut address = address_of(param);
            if address.is_empty() {
                address = format!("argument {}", index);
            }
            let twin = param.get("twin").as_str();
            let twin_at = twin.and_then(|twin| {
                params
                    .iter()
                    .position(|p| upper(&address_of(p)) == upper(twin))
                    .map(|at| at + 1)
            });
            if twin_at.is_some_and(|at| written.contains(&at)) {
                continue;
            }
            let also = match (twin_at, twin) {
                (Some(_), Some(twin)) => {
                    format!(", and {}, which would give it instead, is empty too", twin)
                }
                _ => String::new(),
            };
            return Some((
                "cycle-empty",
                format!(
                    "{} of {} (argument {}) is empty, which the control reads as 0{}; a shift of {} cannot move it without writing a number there, so the cycle is left as written",
                    address, name, index, also, TOOL_AXIS
                ),
            ));
        }
        None
    }

    /// Whether the cycle declares an axis word of its own without a role (NC-16).
    fn has_axis_values(&self, entry: &Json) -> bool {
        params_of(entry).any(|p| {
            let address = if p.get("address").truthy() {
                upper(&py_str(p.get("address")))
            } else {
                String::new()
            };
            has(&self.setup.axes, &address) && modal::position_of(p).is_none()
        })
    }

    /// The addresses of the cycle's reviewed parameters that may be lengths (NC-16).
    fn length_params(
        &self,
        entry: &Json,
        codes: &[&Json],
        cycle_block: Option<i64>,
    ) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for param in params_of(entry) {
            let address = if param.get("address").truthy() {
                py_str(param.get("address"))
            } else {
                String::new()
            };
            if address.is_empty() || found.contains(&address) || !is_cycle_value(Some(param)) {
                continue;
            }
            let in_force: Vec<&Json> = if entry.as_obj().is_some() {
                vec![entry]
            } else {
                Vec::new()
            };
            let class = self.number_class(&upper(&address), codes, &in_force, cycle_block);
            if class
                .as_deref()
                .is_some_and(|class| class != "length" && class != "increment")
            {
                continue;
            }
            found.push(address);
        }
        found
    }

    /// The parameter `arg` writes. `cycle_block` is the block of a two-block cycle the block
    /// is: a word is then read by that block's declaration.
    fn param_of<'e>(
        &self,
        entry: &'e Json,
        arg: &Arg,
        cycle_block: Option<i64>,
    ) -> Option<&'e Json> {
        if arg.kind == ArgKind::Call {
            if arg.position == 0 {
                return None;
            }
            return params_of(entry).nth(arg.position - 1);
        }
        if matches!(cycle_block, Some(1 | 2)) && modal::declares_blocks(entry) {
            let wanted = upper(&arg.name);
            for param in modal::params_of_block(entry, cycle_block) {
                let address = if param.get("address").truthy() {
                    upper(&py_str(param.get("address")))
                } else {
                    String::new()
                };
                if address == wanted {
                    return Some(param);
                }
            }
        }
        param_named(entry, &arg.name)
    }

    /// What a finding calls a value: its parameter's address, or the word.
    fn shown(&self, entry: &Json, arg: &Arg) -> String {
        match self
            .param_of(entry, arg, None)
            .and_then(|param| param.get("address").as_str())
        {
            Some(address) if !address.is_empty() => address.to_string(),
            _ => arg.name.clone(),
        }
    }

    /// The values the block writes for its cycle: words, Q parameters or call arguments.
    fn cycle_values(&self, block: &Block<'a>, group: &Group<'a>) -> Vec<Arg> {
        let setup = &self.setup;
        let entry = group.entry;
        let is_entry = |other: Option<&Json>| match (other, entry) {
            (Some(a), Some(b)) => same(a, b),
            (None, None) => true,
            _ => false,
        };
        let mut args: Vec<Arg> = Vec::new();
        match group.kind {
            GroupKind::Call => {
                for (call_entry, id) in &block.calls {
                    if !is_entry(*call_entry) {
                        continue;
                    }
                    let token = block.tok(*id);
                    let text = vt(token);
                    let chars: Vec<char> = token.text.chars().collect();
                    let base = chars.iter().position(|c| *c == '(').and_then(|offset| {
                        let from = offset + 1;
                        let to = (from + char_len(text)).min(chars.len());
                        let behind: String = chars[from..to].iter().collect();
                        (behind == text).then_some(token.start + offset + 1)
                    });
                    for (at, (arg_text, start, end)) in
                        split_arguments(text).into_iter().enumerate()
                    {
                        let position = at + 1;
                        if arg_text.is_empty() {
                            continue;
                        }
                        args.push(Arg {
                            name: format!("argument {}", position),
                            literal: lex::parse_number(&arg_text),
                            text: arg_text,
                            line: id.0,
                            span: base.map(|base| (base + start, base + end)),
                            token: None,
                            kind: ArgKind::Call,
                            position,
                        });
                    }
                }
            }
            GroupKind::Define | GroupKind::Active => {
                // The definition writes its values; a call of it writes positions.
                if block.entries.iter().any(|(e, _, _)| is_entry(Some(e))) {
                    return block.q_args.clone();
                }
            }
            GroupKind::Modal | GroupKind::Single => {
                for (id, token) in block.word_tokens() {
                    let address = addr(token);
                    if vt(token).is_empty()
                        || has(&setup.not_arguments, &address)
                        || modal::is_assignment(token)
                    {
                        continue;
                    }
                    args.push(Arg {
                        name: address,
                        text: strip(&token.text).to_string(),
                        literal: token.value.clone(),
                        line: id.0,
                        span: value_span(token),
                        token: Some(id),
                        kind: ArgKind::Word,
                        position: 0,
                    });
                }
            }
            _ => {}
        }
        args
    }

    // -- one value ----------------------------------------------------------------

    /// The units of a value of this class: those in force, or those `F` is read in where a code
    /// switched the positions alone (Sinumerik `G70`, `G71`).
    fn units(&self, class: Option<&str>) -> &str {
        let feed = class.is_some_and(|class| class.starts_with("feed"));
        let own = self.interp.feed_units().filter(|_| feed);
        let value = own.unwrap_or(self.interp.units()).value.as_str();
        if value == "mm" || value == "inch" {
            value
        } else {
            &self.setup.power_on_units
        }
    }

    /// T121: every word of an FK block is one the two FK tables name, an axis word or one of
    /// the other words an FK block may write.
    fn fk_classified(&self, block: &Block<'a>) -> bool {
        for (_, token) in block.word_tokens() {
            let address = addr(token);
            if address.is_empty() {
                continue;
            }
            let address = address.as_str();
            if fk_point_axis(address).is_some()
                || FK_KEPT.contains(&address)
                || FK_OTHER.contains(&address)
                || has(&self.setup.axes, address)
            {
                continue;
            }
            return false;
        }
        true
    }

    /// What a block is to an FK contour: `element`, `pole`, `end` or nothing.
    fn fk_kind(&self, block: &Block<'a>) -> Option<&'static str> {
        let addresses = block.addresses();
        if FK_ELEMENTS.iter().any(|word| addresses.contains(*word)) {
            return Some("element");
        }
        if addresses.contains(FK_POLE) {
            return Some("pole");
        }
        if block
            .codes()
            .iter()
            .any(|entry| sets_of(&self.interp.entries, entry).get("motion").truthy())
            && self.positions(block)
        {
            return Some("end");
        }
        None
    }

    /// A block above the selection: whether an FK contour is open where the selection starts,
    /// whether an FPOL was written, and the block numbers written there.
    fn note_fk_above(&mut self, block: &Block<'a>) {
        if let Some(number) = klartext_number(block) {
            self.numbers_above.insert(number);
        }
        match self.fk_kind(block) {
            Some("element") => self.fk_open_above = true,
            Some("pole") => self.fpol_above = true,
            Some("end") => self.fk_open_above = false,
            _ => {}
        }
    }

    /// Why the FK points of this block are left under a shift, or `None` when they move.
    fn fk_points_kept(&self, block: &Block<'a>) -> Option<&'static str> {
        self.fk_contours();
        let fk = self.fk.borrow();
        match fk
            .as_ref()
            .and_then(|(points, _)| points.get(&block.number()))
        {
            Some(why) => *why,
            None => Some("unclassified"),
        }
    }

    /// Whether the axis words of an `FPOL` block move under a shift.
    fn fk_pole_moves(&self, block: &Block<'a>) -> bool {
        self.fk_contours();
        let fk = self.fk.borrow();
        fk.as_ref()
            .and_then(|(_, poles)| poles.get(&block.number()).copied())
            .unwrap_or(true)
    }

    /// The FK contours of the run's lines (the selection, or the whole program), read before
    /// their blocks are judged, once.
    fn fk_contours(&self) {
        if self.fk.borrow().is_some() {
            return;
        }
        let mut points: HashMap<i64, Option<&'static str>> = HashMap::new();
        let mut poles: HashMap<i64, bool> = HashMap::new();
        if !self.selection_lines.iter().any(|text| fk_text(text)) {
            *self.fk.borrow_mut() = Some((points, poles));
            return;
        }
        let interp = &self.interp;
        let entry_of = |code: &str| -> Option<&'a Json> { interp.entry(code) };
        let blocks = blocks_of(
            &self.selection_lines,
            self.selection_first,
            self.selection_state,
            self.cp,
            &interp.entries,
            &entry_of,
            &self.setup.letters,
        );
        let inside_numbers: HashSet<i128> = blocks.iter().filter_map(klartext_number).collect();
        let mut sections: Vec<Section> = Vec::new();
        let mut pole_list: Vec<FkPole> = Vec::new();
        let mut current: Option<usize> = None;
        if self.fk_open_above {
            sections.push(Section {
                members: Vec::new(),
                outside: true,
                refs: Vec::new(),
                classified: true,
                moves: None,
            });
            current = Some(0);
        }
        let mut last_pole: Option<usize> = None;
        let mut pole_above = self.fpol_above;
        for block in &blocks {
            match self.fk_kind(block) {
                Some("pole") => {
                    pole_list.push(FkPole {
                        number: block.number(),
                        classified: self.fk_classified(block),
                        sections: Vec::new(),
                        outside: false,
                    });
                    last_pole = Some(pole_list.len() - 1);
                    pole_above = false;
                    if let (Some(current), Some(pole)) = (current, last_pole) {
                        pole_list[pole].sections.push(current);
                    }
                }
                Some("element") => {
                    let at = match current {
                        Some(at) => at,
                        None => {
                            sections.push(Section {
                                members: Vec::new(),
                                outside: pole_above,
                                refs: Vec::new(),
                                classified: true,
                                moves: None,
                            });
                            let at = sections.len() - 1;
                            current = Some(at);
                            if let Some(pole) = last_pole {
                                pole_list[pole].sections.push(at);
                            }
                            at
                        }
                    };
                    sections[at].members.push(block.number());
                    sections[at].refs.extend(fk_references(block));
                    if !self.fk_classified(block) {
                        sections[at].classified = false;
                    }
                }
                Some("end") => current = None,
                _ => {}
            }
        }
        if self.is_selection && (current.is_some() || last_pole.is_some()) {
            match &self.following {
                None => {
                    if let Some(current) = current {
                        sections[current].outside = true;
                    }
                    if let Some(pole) = last_pole {
                        pole_list[pole].outside = true;
                    }
                }
                Some(following) => {
                    let mut still_open = current.is_some();
                    let mut pole_below = false;
                    let below = blocks_of(
                        following,
                        0,
                        None,
                        self.cp,
                        &interp.entries,
                        &entry_of,
                        &self.setup.letters,
                    );
                    for block in &below {
                        match self.fk_kind(block) {
                            Some("element") => {
                                if still_open {
                                    if let Some(current) = current {
                                        sections[current].outside = true;
                                    }
                                }
                                if let Some(pole) = last_pole {
                                    if !pole_below {
                                        pole_list[pole].outside = true;
                                    }
                                }
                                break;
                            }
                            Some("pole") => {
                                pole_below = true;
                                if !still_open {
                                    break;
                                }
                            }
                            Some("end") => {
                                still_open = false;
                                if pole_below || last_pole.is_none() {
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        for section in &mut sections {
            section.moves = None;
            // A whole run holds every block a reference can name.
            let named_outside = self.is_selection
                && section.refs.iter().any(|reference| match reference {
                    None => true,
                    Some(number) => {
                        !inside_numbers.contains(number) || self.numbers_above.contains(number)
                    }
                });
            if section.outside || named_outside {
                section.moves = Some("outside");
            } else if !section.classified {
                section.moves = Some("unclassified");
            }
        }
        for pole in &pole_list {
            for at in &pole.sections {
                if !pole.classified && sections[*at].moves.is_none() {
                    sections[*at].moves = Some("unclassified");
                }
            }
        }
        for section in &sections {
            for number in &section.members {
                points.insert(*number, section.moves);
            }
        }
        for pole in &pole_list {
            poles.insert(
                pole.number,
                pole.classified
                    && !pole.outside
                    && pole.sections.iter().all(|at| sections[*at].moves.is_none()),
            );
        }
        *self.fk.borrow_mut() = Some((points, poles));
    }

    /// One word of a chosen address (or a cycle position written as a word, or a coordinate
    /// of an arc, `geometry = (mode, axis)`).
    #[allow(clippy::too_many_arguments)]
    fn word_outcome(
        &self,
        block: &Block<'a>,
        id: TokId,
        address: &str,
        codes: &[&Json],
        in_force: &[&Json],
        data: Option<&str>,
        is_cycle: bool,
        geometry: Option<&Geometry>,
        cycle_block: Option<i64>,
    ) -> Run2<Out> {
        let setup = &self.setup;
        let params = &setup.params;
        let additive = params.additive;
        let token = block.tok(id);
        let line = id.0;
        let written = quote(&token.text);
        if let Some(data) = data {
            return Ok(Out::skip(
                line,
                "data",
                format!("{written}: {data}"),
                &written,
            ));
        }
        let mut literal = token.value.clone();
        let mut span = value_span(token);
        let mut function = None;
        if literal.is_none() {
            let found = function_value(token);
            function = found.0;
            literal = found.1;
            span = found.2;
        }
        let mode = geometry.map(|geo| geo.0);
        let twin = has(&setup.twin_targets, address);
        // A multiply or divide scales a distance like a position (CODE-8): only a shift
        // needs to know whether a word is absolute.
        if twin && additive {
            let axis = setup.twin_of(address).unwrap_or("");
            return Ok(Out::skip(
                line,
                "incremental",
                format!(
                    "{}: {} moves {} by a distance, so a shift does not apply to it",
                    written, address, axis
                ),
                &written,
            ));
        }
        if additive
            && (token.incremental || function == Some("incremental") || mode == Some("incremental"))
        {
            return Ok(Out::skip(
                line,
                "incremental",
                format!(
                    "{}: written as an incremental distance, so a shift does not apply to it",
                    written
                ),
                &written,
            ));
        }
        let absolute = function == Some("absolute") || mode == Some("absolute");
        let distance = self.interp.distance();
        let mut class = self.number_class(address, codes, in_force, cycle_block);
        if class.is_none() {
            if let Some(geo) = geometry {
                class = self.number_class(&geo.1, codes, in_force, cycle_block);
            }
        }
        // D4-3: only a position word waits for an absolute distance mode.
        if additive && !twin && !absolute && self.is_position(address, class.as_deref(), geometry) {
            if distance == "incremental" {
                return Ok(Out::skip(
                    line,
                    "incremental",
                    format!("{}: {}", written, INCREMENTAL_HERE),
                    &written,
                ));
            }
            if distance != "absolute" {
                return Ok(Out::skip(
                    line,
                    "incremental",
                    format!(
                        "{}: the distance mode is not known here (no code set it before this block)",
                        written
                    ),
                    &written,
                ));
            }
        }
        let literal = match literal {
            Some(literal) => literal,
            None => {
                return Ok(Out::skip(
                    line,
                    "expression",
                    format!(
                        "{}: a variable or an expression, which this script does not compute",
                        written
                    ),
                    &written,
                ))
            }
        };
        // Asked for with the axes as an arc centre, but its code gives it another meaning.
        let no_centre = has(&setup.via_arcs, address)
            && class.as_deref().is_some_and(|class| class != "length");
        let count = class.as_deref() == Some("count") && !setup.asks_for_numbers(address);
        // An angle a code writes under a letter that is no axis (`M19 R90.`) has nothing to do
        // with the positions chosen beside it.
        let angle = class.as_deref() == Some("angle")
            && !setup.asks_for_numbers(address)
            && !has(&setup.axes, address)
            && !setup.is_twin(address)
            && codes.iter().any(|entry| {
                param_named(entry, address)
                    .is_some_and(|param| param.get("unit").as_str() == Some("angle"))
            });
        if geometry.is_none() && (no_centre || count || angle) {
            let owner = codes
                .iter()
                .chain(in_force.iter())
                .find(|e| param_named(e, address).is_some())
                .map_or_else(|| "its code".to_string(), |e| name_of(e));
            let message = if no_centre {
                format!("{}: a parameter of {}, not an arc centre", written, owner)
            } else if angle {
                format!(
                    "{}: an angle of {}; it is calculated only when its address is chosen without an axis or an arc centre",
                    written, owner
                )
            } else {
                format!(
                    "{}: a count or a number of {}; it is calculated only when its address is chosen without an axis or an arc centre",
                    written, owner
                )
            };
            let reason = if angle && !no_centre {
                "angle"
            } else {
                "count"
            };
            return Ok(Out::skip(line, reason, message, &written));
        }
        let mut factor = Decimal::from_int(1);
        let half = || Decimal::parse("0.5").unwrap_or_else(Decimal::zero);
        let paired: Option<&str> = match geometry {
            Some(geo) if geo.1 != address => Some(geo.1.as_str()),
            _ => arc_axis(address),
        };
        let own_diameter = has(&setup.diameter_words, address);
        let diameter_word = own_diameter
            || geometry.is_some_and(|geo| {
                has(&setup.diameter_words, &geo.1) && param_axis(codes, address).is_some()
            });
        if additive
            && !diameter_word
            && paired.is_some_and(|paired| has(&setup.diameter_words, paired))
            && !own_diameter
        {
            // The centre word of a diameter axis is a radius value. On a mill the operand is
            // a plain coordinate, so it moves by the operand itself (NC-1).
            if setup.lathe && params.x_operand == "diameter" {
                factor = half();
            }
        } else if additive && diameter_word {
            let asked = match geometry {
                Some(geo) if !own_diameter => geo.1.as_str(),
                _ => address,
            };
            let mut reading = self.interp.diameter_reading(Some(asked));
            if self
                .interp
                .diameter()
                .is_some_and(|diameter| diameter.value == "absolute-only")
            {
                if let Some(function) = function {
                    // DIAM90: the word's own value function decides.
                    reading = if function == "absolute" {
                        "diameter"
                    } else {
                        "radius"
                    };
                }
            }
            if reading != "diameter" && reading != "radius" {
                return Ok(Out::skip(
                    line,
                    "machine-dependent",
                    format!(
                        "{}: whether it is a diameter or a radius is not known here",
                        written
                    ),
                    &written,
                ));
            }
            // On a lathe the operand is a diameter or a radius (`xOperand`); on a mill it is
            // a plain coordinate, and a word written as a diameter moves by twice it (NC-1).
            let operand_is_diameter = setup.lathe && params.x_operand == "diameter";
            factor = if reading == "diameter" {
                Decimal::from_int(if operand_is_diameter { 1 } else { 2 })
            } else if operand_is_diameter {
                half()
            } else {
                Decimal::from_int(1)
            };
        }
        let units = self.units(class.as_deref()).to_string();
        self.change(
            block,
            &literal,
            class.as_deref(),
            line,
            span,
            &written,
            &factor,
            &units,
            is_cycle,
        )
    }

    /// Why the feed word is a tap's although it stands outside the tapping block, or `None`: the
    /// thread is cut at this feed, so it stays as written.
    fn tap_feed(&self, block: &Block<'a>, id: TokId) -> Option<(&'static str, String)> {
        let place = (block.lines[id.0].index, block.tok(id).start);
        if let Some(own) = self.tap_feeds.own_leads.get(&place) {
            let reason = if own.thread {
                "thread-lead"
            } else {
                "tap-feed"
            };
            return Some((
                reason,
                thread_words::own_lead_text(&own.code, own.thread, own.change),
            ));
        }
        let own = |mark: &&tap_words::Mark| mark.how == How::Block;
        let mark = self.tap_feeds.marks.get(&place).filter(own);
        let thread = mark.is_some_and(|mark| mark.thread);
        let reason = if thread { "thread-lead" } else { "tap-feed" };
        self.feed_in_force(place).map(|why| (reason, why))
    }

    /// Why a word besides the feed stays, because it is the lead of a thread or the change of it:
    /// the `K` of Sinumerik `G33` and `G331`, the `K` of Fanuc `G34`, the `E` of Okuma `G34`
    /// (5a-18). The code data gives a lead the unit `feedPerRev`, and the change under `I`, `J`, `K`
    /// no unit, because it is neither a length along an axis nor a feed.
    fn lead_word(&self, block: &Block<'a>, address: &str) -> Option<(&'static str, String)> {
        let feed = self.setup.profile.get("addresses").get("feed").as_str();
        if address == upper(feed.unwrap_or("F")) {
            return None; // `tap_feed`
        }
        let owns = |entry: &&Json| param_named(entry, address).is_some();
        let entry = block.codes().into_iter().find(owns).or(self.motion_entry)?;
        let param = param_named(entry, address)?;
        if !self.interp.entries.of(entry).pitch_feed {
            return None;
        }
        let centre = arc_axis(address).is_some();
        let bare = param.get("unit").is_null() && param.get("axis").is_null();
        let change = centre && bare && length_along(Some(param)).is_none();
        if !change && param.get("unit").as_str() != Some("feedPerRev") {
            return None;
        }
        let code = name_of(entry);
        let text = thread_words::own_lead_text(&code, true, change || !centre);
        Some(("thread-lead", text))
    }

    /// Why a feed that stands above a tap or a thread is the one it runs at, or `None`.
    fn feed_in_force(&self, place: tap_words::Place) -> Option<String> {
        let keeps = "so it is left as written, and so are the other moves that run at it";
        let Some(mark) = self.tap_feeds.marks.get(&place) else {
            let iso = self.iso_below.as_ref()?;
            return self.tap_feeds.at_iso.contains(&place).then(|| {
                format!(
                    "the feed in force where a part in the ISO dialect starts below the selection ({}); gEdit does not read the taps of that part, {}",
                    iso.named(), keeps
                )
            });
        };
        let (code, line) = (&mark.code, mark.line);
        let kind = if mark.thread { "thread" } else { "tap" };
        match mark.how {
            How::Back(defined) => {
                return Some(format!(
                    "the feed in force where the program ends or comes back (line {line}), with {code} of line {defined} still active; a program that calls this one can tap at this feed, {keeps}"
                ));
            }
            How::Near(defined) => {
                return Some(format!(
                    "the feed in force in line {line}, with {code} of line {defined} still active; gEdit cannot tell whether that line taps, {keeps}"
                ));
            }
            How::Lost => {
                return Some(format!(
                    "gEdit could not follow this program to the end: its skip marks, jumps and calls give too many ways through it. A tap may run at this feed, {keeps}"
                ));
            }
            _ => {}
        }
        let (when, asks) = if mark.sure {
            ("runs", "asks")
        } else {
            ("can run", "can ask")
        };
        if mark.thread && mark.how != How::Jump {
            return Some(if mark.how == How::Block {
                thread_words::own_lead_text(code, true, mark.source == Source::LeadChange)
            } else {
                format!(
                    "the feed in force when the threading block in line {line} ({code}) {when}, which writes no lead of its own; it may be the lead of the thread, {keeps}"
                )
            });
        }
        let runs =
            format!("the feed in force when the tapping block in line {line} ({code}) {when}");
        Some(match (mark.how, mark.source) {
            (How::Jump, _) => format!(
                "the feed in force at {code} in line {line}; gEdit cannot tell where that goes, and a {kind} that writes no F may run at this feed, {keeps}"
            ),
            (How::Block, _) => format!(
                "a feed the tapping cycle {code} (line {line}) can take as its thread lead, {keeps}"
            ),
            (_, Source::Modal) => format!("{runs}, which writes no F of its own, {keeps}"),
            (_, Source::Unsure | Source::LeadChange) => format!(
                "{runs}, which writes no F of its own; gEdit does not know which feed {code} takes then, {keeps}"
            ),
            (_, Source::ToolCall) => format!(
                "the feed of the tool call, which the tapping cycle {code} in line {line} {asks} for (AUTO), {keeps}"
            ),
            (_, Source::Elsewhere) => format!(
                "{runs}, which writes no F of its own; on another kind of machine {code} taps, {keeps}"
            ),
        })
    }

    /// D4-3: whether a word is a position, which the distance mode governs.
    fn is_position(&self, address: &str, class: Option<&str>, geometry: Option<&Geometry>) -> bool {
        if matches!(class, Some("length" | "angle")) || geometry.is_some() {
            return true;
        }
        if class.is_some() {
            return false;
        }
        let setup = &self.setup;
        has(&setup.axes, address)
            || setup.is_twin(address)
            || has(&setup.arc_addresses, address)
            || address == "R"
    }

    /// `machine::number_class_of` in the state of the block being judged.
    fn number_class(
        &self,
        address: &str,
        codes: &[&Json],
        in_force: &[&Json],
        cycle_block: Option<i64>,
    ) -> Option<String> {
        let interp = &self.interp;
        machine::number_class_of(
            address,
            self.setup.profile,
            interp.feed_unit(),
            codes,
            interp.pitch_feed(),
            in_force,
            cycle_block,
        )
    }

    /// A tool-axis position written as a call argument or a Q parameter: absolute always.
    fn arg_outcome(&self, block: &Block<'a>, arg: &Arg, class: Option<&str>) -> Run2<Out> {
        let written = quote(&format!("{}={}", arg.name, arg.text));
        let literal = match &arg.literal {
            Some(literal) => literal,
            None => {
                return Ok(Out::skip(
                    arg.line,
                    "expression",
                    format!("{}: a variable or an expression", written),
                    &written,
                ))
            }
        };
        let units = self.units(class).to_string();
        self.change(
            block,
            literal,
            class,
            arg.line,
            arg.span,
            &written,
            &Decimal::from_int(1),
            &units,
            true,
        )
    }

    /// The new text of one value, or why it is left: the number rules of §7.15.
    #[allow(clippy::too_many_arguments)]
    fn change(
        &self,
        block: &Block<'a>,
        literal: &NumericLiteral,
        class: Option<&str>,
        line: usize,
        span: Option<(usize, usize)>,
        written: &str,
        factor: &Decimal,
        units: &str,
        is_cycle: bool,
    ) -> Run2<Out> {
        let setup = &self.setup;
        let params = &setup.params;
        let span = match span {
            Some(span) => span,
            None => {
                return Ok(Out::skip(
                    line,
                    "expression",
                    format!(
                        "{}: the value cannot be told apart from what surrounds it",
                        written
                    ),
                    written,
                ))
            }
        };
        let class = match class {
            Some(class) => class,
            None => {
                return Ok(Out::skip(
                    line,
                    "machine-dependent",
                    format!(
                        "{}: gEdit does not know what kind of number this word is on this profile",
                        written
                    ),
                    written,
                ))
            }
        };
        let number = lex::decimal_of(literal);
        let one = Decimal::from_int(1);
        // A one-digit feed without a point is the number of a stored feed, not a rate.
        let feed = setup.stored_feed_max > 0 && class.starts_with("feed");
        if feed && !literal.has_point && stored_feed(&literal.raw, setup.stored_feed_max).is_some()
        {
            return Ok(Out::skip(
                line,
                "stored-feed",
                format!(
                    "{}: without a decimal point, one digit from 1 to {} picks a feed that is stored on the machine, not a feed rate",
                    written, setup.stored_feed_max
                ),
                written,
            ));
        }

        if class == "count"
            || (!params.additive && (literal.has_point || is_whole(&params.apply(&number, &one))))
        {
            // A count, or a product that keeps the word's form: on the literal, which is the
            // same in every reading (multiplying is unit-free).
            let exact = params.apply(&number, &one);
            let (text, rounded) = self.write_literal(&exact, literal)?;
            let text = match self.feed_result(feed, text, class, units) {
                Ok(text) => text,
                Err(why) => {
                    return Ok(Out::skip(
                        line,
                        "stored-feed",
                        format!("{}: {}", written, why),
                        written,
                    ))
                }
            };
            return Ok(self.edit_or_same(block, line, span, text, rounded, written, is_cycle));
        }

        let (value, readings) = setup.resolve(literal, class, units);
        let value = match value {
            Some(value) => value,
            None => {
                if !readings.is_empty() {
                    let unit = match class {
                        "angle" => "\u{b0}",
                        "dwell" => "s",
                        _ => units,
                    };
                    return Ok(Out::skip(
                        line,
                        "machine-dependent",
                        format!(
                            "{}: the reading depends on the machine ({}); choose a machine",
                            written,
                            readings_text(&readings, unit)
                        ),
                        written,
                    ));
                }
                return Ok(Out::skip(
                    line,
                    "machine-dependent",
                    format!("{}: this word has no value on this machine", written),
                    written,
                ));
            }
        };
        let current = Decimal::parse(&value)
            .ok_or_else(|| "[<class 'decimal.ConversionSyntax'>]".to_string())?;
        let new_value = trim(&params.apply(&current, factor));
        // The literal is the value times a constant in every reading, so the decimals the
        // result needs in the word's own form follow from that constant.
        let ratio = if current.is_zero() {
            None
        } else {
            number.div(&current, Context::DEFAULT)
        };
        let done = self.write_back(
            &new_value,
            literal,
            class,
            &setup.machine,
            units,
            ratio.as_ref(),
        )?;
        let text = match (&done.text, done.error) {
            (Some(text), None) => text.clone(),
            _ => {
                return Ok(Out::skip(
                    line,
                    "machine-dependent",
                    format!(
                        "{}: {}",
                        written,
                        done.error
                            .filter(|error| !error.is_empty())
                            .unwrap_or("nothing can be written back into it")
                    ),
                    written,
                ))
            }
        };
        if !setup.presets.is_empty() && !self.as_written_everywhere(literal, class) {
            for preset in &setup.presets {
                let other =
                    self.write_back(&new_value, literal, class, preset, units, ratio.as_ref())?;
                if other.text.as_deref() != Some(text.as_str())
                    || other.rounded != done.rounded
                    || other.error.is_some()
                {
                    return Ok(Out::skip(
                        line,
                        "machine-dependent",
                        format!(
                            "{}: the result would be written differently on another machine of this profile; choose a machine",
                            written
                        ),
                        written,
                    ));
                }
            }
        }
        let text = match self.feed_result(feed, text, class, units) {
            Ok(text) => text,
            Err(why) => {
                return Ok(Out::skip(
                    line,
                    "stored-feed",
                    format!("{}: {}", written, why),
                    written,
                ))
            }
        };
        Ok(self.edit_or_same(block, line, span, text, done.rounded, written, is_cycle))
    }

    /// A new feed that would read as the number of a stored feed is written with a point,
    /// where the point does not change what the number is worth; else why it is not written.
    fn feed_result(
        &self,
        feed: bool,
        text: String,
        class: &str,
        units: &str,
    ) -> Result<String, String> {
        if !feed || stored_feed(&text, self.setup.stored_feed_max).is_none() {
            return Ok(text);
        }
        let pointed = format!("{}.", text);
        let value = |text: &str| {
            lex::parse_number(text).and_then(|literal| self.setup.resolve(&literal, class, units).0)
        };
        if value(&text).is_some_and(|found| value(&pointed) == Some(found)) {
            return Ok(pointed);
        }
        Err(format!(
            "the result {} would pick a stored feed, and with a decimal point it would be another value on this machine",
            text
        ))
    }

    /// Whether every preset reads this word as written (§7.15): then all of them write the
    /// same value back the same way.
    fn as_written_everywhere(&self, literal: &NumericLiteral, class: &str) -> bool {
        if class == "increment" {
            return false;
        }
        for preset in &self.setup.presets {
            let number_input = preset.get("numberInput");
            let entry = number_input.get("classes").get(class);
            let mode = either(entry.get("mode"), number_input.get("mode")).as_str();
            if !(mode == Some("calculator") || (mode == Some("increment") && literal.has_point)) {
                return false;
            }
        }
        true
    }

    fn decimals_for(&self, literal: &NumericLiteral, needed: i64) -> i64 {
        match self.setup.params.decimals {
            Decimals::Count(count) => count,
            Decimals::Keep => {
                let written = literal.frac_part.as_deref().unwrap_or("").len() as i64;
                written.max(needed.min(MAX_KEEP_DECIMALS))
            }
        }
    }

    fn format_with(&self, decimals: i64) -> Json {
        let mut fmt = self.setup.params.fmt.as_obj().cloned().unwrap_or_default();
        fmt.insert("decimals", Json::Int(decimals));
        Json::Obj(fmt)
    }

    /// A count or a product written on the literal: point-less stays whole.
    fn write_literal(&self, exact: &Decimal, literal: &NumericLiteral) -> Run2<(String, bool)> {
        let decimals = if literal.has_point {
            self.decimals_for(literal, frac_digits(exact, Context::DEFAULT))
        } else {
            0
        };
        let text = lex::format_number(
            &trim(exact),
            Some(literal),
            &self.format_with(decimals),
            true,
        )?;
        let rounded = lex::decimal_of_text(&text).is_none_or(|back| back != *exact);
        Ok((text, rounded))
    }

    /// `machine::write_back` with the decimals of the form. `ratio` is the literal divided by
    /// its value on the document's machine.
    fn write_back(
        &self,
        value: &str,
        literal: &NumericLiteral,
        class: &str,
        machine: &Json,
        units: &str,
        ratio: Option<&Decimal>,
    ) -> Run2<machine::WriteBack> {
        let decimals = match self.setup.params.decimals {
            Decimals::Keep => {
                let parsed = Decimal::parse(value)
                    .ok_or_else(|| "[<class 'decimal.ConversionSyntax'>]".to_string())?;
                let needed = match ratio {
                    Some(ratio) => {
                        let wide = Context::new(80, Rounding::HalfEven);
                        frac_digits(&parsed.mul(ratio, wide), wide)
                    }
                    None => frac_digits(&parsed, Context::DEFAULT),
                };
                self.decimals_for(literal, needed)
            }
            Decimals::Count(count) => count,
        };
        machine::write_back(
            value,
            literal,
            Some(class),
            machine,
            units,
            &self.format_with(decimals),
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn edit_or_same(
        &self,
        block: &Block<'a>,
        line: usize,
        span: (usize, usize),
        text: String,
        rounded: bool,
        written: &str,
        is_cycle: bool,
    ) -> Out {
        let (start, end) = span;
        if block.lines[line].slice(start, end) == text {
            // D4-5: a result rounded back to the value as written is noted.
            return if rounded {
                Out::SameNoted {
                    line,
                    written: written.to_string(),
                }
            } else {
                Out::Same
            };
        }
        Out::Edit {
            line,
            start,
            end,
            text,
            rounded,
            written: written.to_string(),
            is_cycle,
        }
    }

    // -- the end ------------------------------------------------------------------

    /// A cycle and the blocks that run it are moved together or not at all, and so is the
    /// contour around a pole.
    fn settle(&mut self) {
        self.settle_rotary();
        self.settle_ways();
        self.settle_surface();
        self.settle_groups();
    }

    /// A block that also runs with something else in force: after a jump, on the next pass of a
    /// loop, in a called program. What would leave it as written there leaves it here too.
    fn settle_ways(&mut self) {
        let setup = &self.setup;
        let positions =
            setup.touches_positions || setup.chosen.iter().any(|a| has(&setup.arc_addresses, a));
        if self.in_force.is_plain() || !positions {
            return;
        }
        for at in 0..self.blocks.len() {
            let block = &self.blocks[at];
            let left = block.word_findings.iter();
            let left = left
                .clone()
                .any(|(_, _, text)| text.ends_with(INCREMENTAL_HERE));
            if !block.inside || block.refusal.is_some() || (block.edits.is_empty() && !left) {
                continue;
            }
            let ways = self.in_force.at(block.number());
            let (again, ways): (Vec<Other>, Vec<Other>) =
                ways.into_iter().partition(|other| other.again);
            let mut refusal = ways.iter().find_map(|other| self.refused_on(block, other));
            if refusal.is_none() && self.starts_again.is_none() && !block.edits.is_empty() {
                let mut again = again.iter();
                let other = again.find(|other| self.refused_on(block, other).is_some());
                let number = block.number();
                self.starts_again =
                    other.map(|other| (number, self.in_force.again_note(number, other)));
            }
            if refusal.is_none() && left {
                // Left because of `G91`, which is not in force on every way.
                let absolute = ways
                    .iter()
                    .find(|other| other.after.distance != "incremental");
                refusal = absolute.map(|other| {
                    (
                        "other-way",
                        format!(
                            "the program can also come to this block from {}, and then the distance mode is {}, not incremental as here: a shift applies on one way only",
                            other.origin, other.after.distance
                        ),
                    )
                });
            }
            if refusal.is_none() && self.in_force.gave_up {
                refusal = Some(("other-way", geom::TOO_MANY_WAYS_TEXT.to_string()));
            }
            if refusal.is_some() {
                let block = &mut self.blocks[at];
                block.refusal = refusal;
                block.clear();
            }
        }
    }

    /// Why the block is left as written on the way `other`, or `None`.
    fn refused_on(&self, block: &Block<'a>, other: &Other) -> Refusal {
        let setup = &self.setup;
        let line = block.number();
        let (_, main) = self.in_force.written(line)?;
        let there = &other.after;
        let because = |reason: &'static str, what: String| -> Refusal {
            Some((
                reason,
                format!(
                    "the program can also come to this block from {}, and then {}",
                    other.origin.clone(),
                    what
                ),
            ))
        };
        if there.frames != main.frames {
            if let Some(code) = there.frames.last() {
                return because(
                    "frame",
                    format!("it is inside the coordinate frame of {code}: what a shift of the program's coordinates does there cannot be judged"),
                );
            }
        }
        if there.system != main.system {
            if let Some(code) = &there.system {
                return because(
                    "machine-position",
                    format!("{code} is in force, and its positions are not in the program's coordinates"),
                );
            }
        }
        if there.called != main.called {
            if let Some(code) = there.called.last() {
                return because(
                    "other-way",
                    format!("the program that {code} calls runs behind every position"),
                );
            }
        }
        let codes = block.codes();
        let mut words: BTreeSet<String> = BTreeSet::new();
        for (id, token) in block.word_tokens() {
            let changes = |edit: &&(usize, usize, usize, String)| {
                edit.0 == id.0 && token.start <= edit.1 && edit.1 < token.end
            };
            if block.edits.iter().any(|edit| changes(&edit)) {
                words.insert(addr(token));
            }
        }
        let mut linear: BTreeSet<String> = words
            .iter()
            .filter_map(|word| self.linear_of(word, &codes))
            .collect();
        if block.cycle_changed != 0 {
            linear.insert(TOOL_AXIS.to_string());
        }
        if !there.tcp {
            let turning = linear.iter().flat_map(|axis| self.rotary.turning(axis));
            let turning: BTreeSet<String> = turning.collect();
            if let Some(axis) = self.in_force.turned_on(line, other, &turning) {
                return because(
                    "rotary-without-tcp",
                    format!("{axis} is turned (or its angle is not known) and tool centre point control is off: the tool tip does not move by the shift there"),
                );
            }
        }
        let axis_word = |word: &String| has(&setup.axes, word) || setup.is_twin(word);
        if setup.params.additive && there.distance != main.distance && words.iter().any(axis_word) {
            return because(
                "other-way",
                format!(
                    "the distance mode is {}, and a shift does not apply to the same words as here",
                    there.distance
                ),
            );
        }
        if there.diameter != main.diameter && words.iter().any(|w| has(&setup.diameter_words, w)) {
            return because(
                "other-way",
                "the diameter mode is another one, so the value would be read another way"
                    .to_string(),
            );
        }
        let cycle = block.group.is_some();
        if there.plane != main.plane && (cycle || block.arc_changed != 0) {
            return because(
                "other-way",
                format!("the plane is {}, not {}", there.plane, main.plane),
            );
        }
        // A position the control runs a called cycle behind (Sinumerik `MCALL CYCLE81(...)`): without
        // the call it is a plain move to the same position (5a-21).
        let called = block.group.map(|group| self.groups[group].kind) == Some(GroupKind::Call);
        let plain = called && there.cycle.is_none() && block.calls.is_empty();
        let cycle = cycle && !(plain && block.cycle_changed == 0);
        if there.cycle != main.cycle && (cycle || words.contains(TOOL_AXIS)) {
            return because(
                "other-way",
                match (&there.cycle, &main.cycle) {
                    (Some(cycle), _) => {
                        format!("the cycle {cycle} is in force, which reads its words another way")
                    }
                    (None, Some(cycle)) => format!(
                        "the cycle {cycle} is not in force, so its words are read another way"
                    ),
                    (None, None) => String::new(),
                },
            );
        }
        None
    }

    /// NC-4: a rotary axis that was not written yet when a block ran, and that the program
    /// later writes to anything but zero, stood somewhere nobody knows.
    fn settle_rotary(&mut self) {
        let rotary = &self.rotary;
        let no_lines_below = self.is_selection && self.following.is_none();
        for block in &mut self.blocks {
            if block.refusal.is_some() || block.edits.is_empty() || block.tilt_pending.is_empty() {
                continue;
            }
            let later = rotary.known_later(block.tilt_pending.iter().map(String::as_str));
            let unseen: Vec<String> = block
                .tilt_pending
                .iter()
                .filter(|axis| !rotary.first_written.contains_key(*axis))
                .cloned()
                .collect();
            if later.is_empty() && !unseen.is_empty() && no_lines_below {
                // D5: the lines below were not sent, so whether the program turns the axis
                // there is not known: left, as the whole run may.
                let one = unseen.len() == 1;
                block.refusal = Some((
                    "rotary-without-tcp",
                    format!(
                        "writes {} before the program has written {}, and the lines below the selection were not available: whether the program turns {} later, which would make {} angle here unknown while tool centre point control is off, cannot be told. Run Address arithmetic on the whole program",
                        and_list(&block.tilt_words),
                        and_list(&unseen),
                        if one { "it" } else { "them" },
                        if one { "its" } else { "their" }
                    ),
                ));
                block.clear();
                continue;
            }
            if later.is_empty() {
                continue;
            }
            let first = later
                .iter()
                .filter_map(|axis| rotary.first_written.get(axis))
                .min()
                .copied()
                .unwrap_or(0);
            block.refusal = Some((
                "rotary-without-tcp",
                format!(
                    "writes {} before the program first writes {} (line {}), so {} angle here is not known and tool centre point control is off: the tool tip may not move by the shift there",
                    and_list(&block.tilt_words),
                    and_list(&later),
                    first,
                    if later.len() == 1 { "its" } else { "their" }
                ),
            ));
            block.clear();
        }
    }

    /// T093: the groups in pieces that move together, each in program order.
    fn linked_groups(&self) -> Vec<Vec<usize>> {
        let mut seen: HashSet<usize> = HashSet::new();
        let mut pieces: Vec<Vec<usize>> = Vec::new();
        for group in 0..self.groups.len() {
            if !seen.insert(group) {
                continue;
            }
            let mut piece = vec![group];
            let mut stack = vec![group];
            while let Some(at) = stack.pop() {
                for other in &self.groups[at].linked {
                    if seen.insert(*other) {
                        piece.push(*other);
                        stack.push(*other);
                    }
                }
            }
            pieces.push(piece);
        }
        pieces
    }

    fn settle_groups(&mut self) {
        for piece in self.linked_groups() {
            let kind = self.groups[piece[0]].kind;
            let mut members: Vec<usize> = piece
                .iter()
                .flat_map(|group| self.groups[*group].members.iter().copied())
                .collect();
            if piece.len() > 1 {
                members.sort_by_key(|member| self.blocks[*member].number());
            }
            if members.is_empty() {
                continue;
            }
            let first: Option<(i64, &'static str)> = members
                .iter()
                .map(|member| &self.blocks[*member])
                .find_map(|block| {
                    block
                        .refusal
                        .as_ref()
                        .map(|refusal| (block.number(), refusal.0))
                });
            // T009: a series of passes is one piece for its refusals only.
            let outside: Option<i64> = if kind == GroupKind::Pass {
                None
            } else {
                members
                    .iter()
                    .map(|member| &self.blocks[*member])
                    .find(|block| !block.inside && !block.edits.is_empty())
                    .map(Block::number)
            };
            if first.is_none() && outside.is_none() {
                continue;
            }
            let level = piece
                .iter()
                .any(|group| self.groups[*group].kind == GroupKind::Level);
            let what = if level {
                "the same drilling cycles and the level they return to"
            } else if piece.len() > 1 {
                "the same cycle and the contour data it uses"
            } else {
                match kind {
                    GroupKind::Pole => "the same contour around the pole",
                    GroupKind::Pass => "the same series of passes",
                    _ => "the same cycle",
                }
            };
            for member in members {
                let block = &mut self.blocks[member];
                if block.refusal.is_none() {
                    block.refusal = Some(match (first, outside) {
                        (Some((line, reason)), _) => (
                            reason,
                            format!(
                                "part of {} as line {}, which is left as written ({})",
                                what,
                                line,
                                short_text(reason)
                            ),
                        ),
                        (None, outside) => (
                            "cycle-outside",
                            format!(
                                "part of {} as line {} above the selection, which this run does not change",
                                what,
                                outside.unwrap_or(0)
                            ),
                        ),
                    });
                }
                block.clear();
            }
        }
    }
}

/// `1 mm under "Increments of 0.001 mm (IS-B)" or 1000 mm under "As written"`.
fn readings_text(readings: &[machine::Reading], unit: &str) -> String {
    let parts: Vec<String> = readings
        .iter()
        .map(|entry| {
            let label = if entry.label.is_empty() {
                entry.preset.as_str()
            } else {
                entry.label.as_str()
            };
            let label = strip(label.split(':').next().unwrap_or(""));
            let shown = match &entry.value {
                Some(value) => format!("{} {}", value, unit),
                None => "no value".to_string(),
            };
            format!("{} under \"{}\"", shown, label)
        })
        .collect();
    run::or_list(&parts)
}

// ---------------------------------------------------------------------------
// The message
// ---------------------------------------------------------------------------

/// The machine sentence: a word whose reading is not known is left alone.
const MACHINE_WORDS: run::MachineWords = run::MachineWords {
    none: "No machine chosen: words whose reading depends on the machine are left alone.",
    unset: "it does not say how it reads numbers, so words whose reading depends on that are left alone",
    fallback: None,
};

/// The machine, as every M10 script says it.
fn machine_note(setup: &Setup) -> String {
    let mut diameter = None;
    if !setup.diameter_words.is_empty() && setup.lathe {
        // NC-1: only a turning profile reads X as a diameter or a radius by its machine.
        let word = if has(&setup.diameter_words, "X") {
            "X".to_string()
        } else {
            setup
                .diameter_words
                .iter()
                .next()
                .cloned()
                .unwrap_or_default()
        };
        diameter = match setup.machine.get("params").get("diameter").as_str() {
            Some("on") => Some(format!("{} is a diameter", word)),
            Some("off") => Some(format!("{} is a radius", word)),
            _ => None,
        };
    }
    run::machine_note(&setup.machine, &MACHINE_WORDS, diameter.as_deref())
}

fn summary(run: &Run, findings: &Findings) -> String {
    let params = &run.setup.params;
    let blocks: Vec<&Block> = run.blocks.iter().filter(|b| b.inside).collect();
    let open = || blocks.iter().filter(|b| b.refusal.is_none());
    let changed_words: i64 = open().map(|b| b.changed).sum();
    let changed_blocks = open().filter(|b| b.changed != 0).count() as i64;
    let cycle_words: i64 = open().map(|b| b.cycle_changed).sum();
    let rounded_back: i64 = open().map(|b| b.rounded_back).sum();
    let rounded: i64 = open().map(|b| b.notes.len() as i64).sum::<i64>() - rounded_back;
    let back_text = format!(
        "{} rounded back to the value {} written with",
        if changed_words == 0 {
            count_text(rounded_back, "word", None)
        } else {
            format!("{} more", thousands(rounded_back))
        },
        if rounded_back == 1 {
            "it is"
        } else {
            "they are"
        }
    );

    let first = if changed_words == 0 {
        if rounded_back != 0 {
            format!("Changed nothing: {}.", back_text)
        } else {
            "Changed nothing.".to_string()
        }
    } else {
        let shown: Vec<String> = params
            .chosen
            .iter()
            .map(|a| {
                if params.additive && run.setup.lathe && has(&run.setup.diameter_words, a) {
                    format!("{} (as a {})", a, params.x_operand)
                } else {
                    a.clone()
                }
            })
            .collect();
        let addresses = and_list(&shown);
        let mut how = match params.operation.as_str() {
            "add" => format!("Added {} to {}", params.operand_text, addresses),
            "subtract" => format!("Subtracted {} from {}", params.operand_text, addresses),
            "multiply" => format!("Multiplied {} by {}", addresses, params.operand_text),
            _ => format!("Divided {} by {}", addresses, params.operand_text),
        };
        if open().any(|b| b.arc_changed != 0) {
            how.push_str(" and the arc centres");
        }
        let mut first = format!(
            "{} in {} on {}",
            how,
            count_text(changed_words, "word", None),
            count_text(changed_blocks, "block", None)
        );
        let mut extras: Vec<String> = Vec::new();
        if cycle_words != 0 {
            extras.push(format!(
                "{} of them {}",
                thousands(cycle_words),
                if cycle_words == 1 {
                    "a cycle position"
                } else {
                    "cycle positions"
                }
            ));
        }
        if rounded != 0 {
            extras.push(format!(
                "{} rounded to the form {} written in",
                thousands(rounded),
                if rounded == 1 { "it is" } else { "they are" }
            ));
        }
        if rounded_back != 0 {
            extras.push(back_text);
        }
        if !extras.is_empty() {
            first.push_str(", ");
            first.push_str(&extras.join(", "));
        }
        first.push('.');
        first
    };

    let mut block_counts: HashMap<&str, i64> = HashMap::new();
    let mut word_counts: HashMap<&str, i64> = HashMap::new();
    for block in &blocks {
        match &block.refusal {
            Some((reason, _)) => *block_counts.entry(reason).or_insert(0) += 1,
            None => {
                for (_, reason, _) in &block.word_findings {
                    *word_counts.entry(reason).or_insert(0) += 1;
                }
            }
        }
    }
    let mut sentences = vec![first];
    let left_blocks: i64 = block_counts.values().sum();
    let left_words: i64 = word_counts.values().sum();
    if left_blocks != 0 || left_words != 0 {
        let mut what: Vec<String> = Vec::new();
        if left_blocks != 0 {
            what.push(count_text(left_blocks, "block", None));
        }
        if left_words != 0 {
            what.push(count_text(left_words, "word", None));
        }
        let mut parts: Vec<String> = Vec::new();
        let mut name = |count: i64, reason: &str| {
            let (singular, plural) = reason_text(reason);
            parts.push(format!(
                "{} {}",
                thousands(count),
                match plural {
                    Some(plural) if count != 1 => plural,
                    _ => singular,
                }
            ));
        };
        for reason in BLOCK_REASONS.iter().chain(std::iter::once(&"selection")) {
            if let Some(count) = block_counts.get(reason).filter(|count| **count != 0) {
                name(*count, reason);
            }
        }
        for reason in WORD_REASONS.iter() {
            if let Some(count) = word_counts.get(reason).filter(|count| **count != 0) {
                name(*count, reason);
            }
        }
        sentences.push(format!(
            "Left {} as written: {}.",
            what.join(" and "),
            parts.join(", ")
        ));
    }
    if let Some(left_out) = findings.left_out("findings") {
        sentences.push(left_out);
    }
    sentences.push(machine_note(&run.setup));
    sentences.join(" ")
}

/// One finding per refused block and per word left as written, in line order.
fn collect_findings(run: &Run, findings: &mut Findings) {
    let mut rows: Vec<(i64, u8, &'static str, String, &'static str)> = Vec::new();
    let changed = run
        .blocks
        .iter()
        .any(|block| block.inside && block.refusal.is_none() && !block.edits.is_empty());
    for block in &run.blocks {
        if !block.inside {
            // A block that starts above the selection and runs into it: its head cannot be
            // changed, so the lines of it the selection holds are left too, and said so.
            if let Some(inner) = block.lines.iter().find(|line| line.inside) {
                if block.refusal.is_some() || !block.edits.is_empty() {
                    rows.push((
                        inner.number,
                        0,
                        "warning",
                        format!(
                            "{}: the block starts above the selection (line {}), so it is left as written.",
                            quote(&inner.text()),
                            block.number()
                        ),
                        if block.group.is_some() {
                            "cycle-outside"
                        } else {
                            "selection"
                        },
                    ));
                }
            }
            continue;
        }
        if let Some((reason, text)) = &block.refusal {
            rows.push((
                block.number(),
                0,
                "warning",
                format!("{}: {}.", block.as_written(), text),
                reason,
            ));
            continue;
        }
        for (number, reason, text) in &block.word_findings {
            // A word that cannot be read, an FK point left behind, an approach size kept under a
            // scale and a feed a tap runs at are warnings.
            let severity = if matches!(
                *reason,
                "unreadable"
                    | "word-unread"
                    | "fk-point"
                    | "process-value"
                    | "tap-feed"
                    | "thread-lead"
            ) {
                "warning"
            } else {
                "info"
            };
            rows.push((*number, 1, severity, format!("{}.", text), reason));
        }
        for (number, text) in &block.notes {
            rows.push((*number, 2, "info", format!("{}.", text), "rounded"));
        }
    }
    if changed {
        // A call hands the control to lines this run may not have; the refusal of a call that
        // hands over positions says so itself.
        for (line, written) in &run.calls_seen {
            let told = run.blocks.iter().any(|block| {
                block.number() == *line
                    && matches!(&block.refusal, Some((reason, _)) if *reason == "cycle-not-reviewed")
            });
            if !told {
                rows.push((
                    *line,
                    0,
                    "warning",
                    format!(
                        "{}: the program it calls is not changed, unless its lines are part of this run. Check that it still fits.",
                        written
                    ),
                    "call-note",
                ));
            }
        }
    }
    let mut told: Option<String> = None;
    if run.is_selection {
        let blocks = run.blocks.iter();
        let changed: Vec<i64> = blocks
            .filter(|block| block.inside && block.refusal.is_none() && !block.edits.is_empty())
            .map(Block::number)
            .collect();
        let selected = run.selected;
        let code = run
            .in_force
            .unknown_to(&run.unknown_above, selected, &changed);
        if let (Some(first), Some((code, line))) = (changed.first(), code) {
            // NC-5: such a code may change how the blocks behind it are read.
            let message = geom::unknown_code_note(&code, line);
            rows.push((*first, 0, "warning", message, "unknown-code-note"));
            told = Some(code);
        }
    }
    if let Some((line, message)) = &run.starts_again {
        rows.push((*line, 0, "warning", message.clone(), "program-again"));
    }
    let seen = with_keywords(run);
    let unknown = seen.iter();
    for (code, line, count) in unknown.filter(|seen| told.as_ref() != Some(&seen.0)) {
        // NC-5: a code nobody described, in a block with nothing to change, may still change
        // how the blocks after it are read.
        rows.push((
            *line,
            0,
            "warning",
            format!(
                "{}: a code the database does not know, in {} this run had nothing to change in; if it changes how the blocks after it are read (a polar or another coordinate mode), this run cannot see that. Check those blocks by hand.",
                code,
                count_text(*count, "block", None)
            ),
            "unknown-code-note",
        ));
    }
    rows.sort_by_key(|row| (row.0, row.1));
    for (number, _, severity, message, reason) in rows {
        findings.push((number, severity, message, reason));
    }
}

/// The codes of the run that gEdit does not know, in blocks with nothing to change: those of
/// [`Run::unknown_seen`], and the keywords the lexer has no code for (Klartext `FUNCTION PARAXMODE`),
/// where the run changes a block that can come behind them (5a-06).
fn with_keywords(run: &Run) -> Vec<(String, i64, i64)> {
    let mut seen = run.unknown_seen.clone();
    let open = |block: &&Block| block.inside && block.refusal.is_none();
    let changed = run.blocks.iter().filter(open);
    let changed = changed.filter(|block| !block.edits.is_empty());
    let last = changed.map(Block::number).max();
    let (from, to) = run.selected;
    for (word, line) in run.in_force.unknown_codes() {
        let line = *line;
        let behind = last.is_some_and(|last| last > line || !run.in_force.is_plain());
        let told = run.unknown_lines.contains(&line);
        if !(from..=to).contains(&line) || !behind || told {
            continue;
        }
        match seen.iter_mut().find(|(code, _, _)| code == word) {
            Some(known) => known.2 += 1,
            None => seen.push((word.clone(), line, 1)),
        }
    }
    seen
}

fn apply_edits(lines: &[String], run: &Run) -> Vec<String> {
    let mut by_line: BTreeMap<usize, Vec<(usize, usize, String)>> = BTreeMap::new();
    for block in &run.blocks {
        if block.refusal.is_some() || !block.inside {
            continue;
        }
        for (line, start, end, text) in &block.edits {
            let line = &block.lines[*line];
            if line.inside {
                by_line
                    .entry(line.index)
                    .or_default()
                    .push((*start, *end, text.clone()));
            }
        }
    }
    let mut out = lines.to_vec();
    for (index, edits) in by_line {
        out[index] = block::apply_edits(&out[index], &edits);
    }
    out
}

/// The feeds this run changes, for the programs of other files that may run at them.
fn changed_feeds(run: &Run) -> outside::Changed {
    let known: HashSet<tap_words::Place> = run.tap_feeds.outside.places().collect();
    let mut out = outside::Changed::new();
    let blocks = run.blocks.iter();
    for block in blocks.filter(|block| block.refusal.is_none() && block.inside) {
        for (line, start, _, _) in &block.edits {
            let line = &block.lines[*line];
            let mut tokens = line.tokens.iter().filter(|_| line.inside);
            let Some(token) = tokens.find(|token| token.start <= *start && *start < token.end)
            else {
                continue;
            };
            if known.contains(&(line.index, token.start)) {
                let word = (token.text.to_string(), line.number);
                out.insert((line.index, token.start), word);
            }
        }
    }
    out
}

/// The command's name in its errors.
const SCRIPT: &str = "Address arithmetic";

/// Runs the command over `lines` with the script context `context`.
pub fn run(context: &Json, lines: &[String]) -> Outcome {
    let frame = match run::prepare(SCRIPT, context, lines, |values, profile, _| {
        Params::new(values, profile)
    }) {
        Ok(frame) => frame,
        Err(outcome) => return outcome,
    };
    if let Some(refused) = frame.unclosed_refusal("") {
        return Outcome::ok(&refused);
    }
    let (open, known_below) = (frame.unclosed_data().clone(), frame.known_below());
    let run::Setup {
        profile,
        cp,
        params,
        codes,
        scope,
        ..
    } = frame;
    let following = run::following_lines(context);
    let feeds = &mut Feeds::new(&cp.profile);
    // The `K` of a `G34` is a word of the thread as well (Mazak series T).
    let threads = params.chosen.iter().any(|word| word == "K") && thread_words::kept_by(&codes);
    let (tap_feeds, iso_below) = if threads || params.chosen.iter().any(|word| feeds.writes(word)) {
        // The whole program: a tap below a selection runs at a feed in it.
        let program = run::whole_program(context, &scope, lines, following.as_deref());
        let found = tap_words::find(&program, &cp, &codes, feeds);
        (found, program.iso)
    } else {
        (Taps::default(), None)
    };
    let in_force = {
        let program = run::whole_program(context, &scope, lines, following.as_deref());
        let mut in_force = InForce::read(&cp, &codes, &program.lines, program.first);
        in_force.read_keywords(context, &cp, &codes, &program.lines);
        in_force
    };
    let base_line = scope.first;
    let preceding = scope.preceding;
    let entries = codes;
    let codes = entries.json();

    let setup = Setup::new(context, profile, codes, params, unread::Names::of(&cp));
    let mut findings = Findings::new(MAX_FINDINGS);
    if codes.is_empty() {
        findings.push((
            base_line,
            "warning",
            "This run had no code database, so it cannot tell a machine position, a frame or a \
             cycle from a move: nothing was changed."
                .to_string(),
            "no-database",
        ));
        let message = format!("Changed nothing. {}", machine_note(&setup));
        return Outcome::ok(&script::envelope(
            &lines.join("\n"),
            Some(&message),
            Some(&findings_json(&findings)),
        ));
    }
    if scope.fragment && preceding.is_empty() {
        findings.push((
            base_line,
            "warning",
            format!(
                "This run saw only the selection, from line {}, so the distance mode, the plane, a \
                 frame and any cycle set above it are unknown: words that depend on them are left \
                 as written. Run the command on the whole program, or check these blocks by hand.",
                base_line
            ),
            "selection",
        ));
    }

    let mut run = Run::new(setup, &cp, entries);
    run.is_selection = scope.selection;
    run.following = known_below;
    run.tap_feeds = tap_feeds;
    run.iso_below = iso_below;
    run.in_force = in_force;
    run.selected = (base_line, base_line + lines.len() as i64 - 1);
    let mut all: Vec<String> = preceding.clone();
    all.extend(lines.iter().cloned());
    let above = preceding.len();
    // Where Python raises (a number format the profile got wrong), this run refuses.
    if let Err(error) = run.walk(&all, base_line - above as i64, above) {
        return Outcome::refused(&format!("{}: {}", SCRIPT, error));
    }
    if run.is_selection {
        run.refuse_end(base_line + lines.len() as i64 - 1);
        let below = match context.get("input").get("endLine").as_int() {
            Some(end) if end >= base_line => end + 1,
            _ => base_line + lines.len() as i64,
        };
        run.walk_below(below);
    }
    run.settle();
    let out = apply_edits(&all, &run);
    collect_findings(&run, &mut findings);
    let named = Named {
        word: "F",
        what: "feed",
        done: "changed",
    };
    let handed = outside::texts(&run.tap_feeds.outside, &changed_feeds(&run), named);
    for (line, text) in handed {
        findings.push_kept((line, "warning", text, "outside-program"));
    }
    findings.items.sort_by_key(|finding| finding.0);
    let message = summary(&run, &findings);
    let payload = script::envelope(
        &out[above..].join("\n"),
        Some(&message),
        Some(&findings_json(&findings)),
    );
    Outcome::ok(&run::say_open_ahead(&open, lines, payload))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_keep_their_places_and_spans() {
        assert_eq!(
            split_arguments("10, 0, ,-30"),
            [
                ("10".to_string(), 0, 2),
                ("0".to_string(), 4, 5),
                ("".to_string(), 7, 7),
                ("-30".to_string(), 8, 11),
            ]
        );
        assert_eq!(split_arguments("AC(1,2),\"a,b\"").len(), 2);
    }

    #[test]
    fn a_quote_is_cut_to_what_a_finding_can_carry() {
        assert_eq!(quote("  G1 X1  "), "G1 X1");
        let long = "X".repeat(80);
        assert_eq!(quote(&long).chars().count(), QUOTE_LENGTH);
        assert!(quote(&long).ends_with('\u{2026}'));
    }

    #[test]
    fn the_fk_look_matches_whole_words_only() {
        assert!(fk_text("12 FL X+10"));
        assert!(fk_text("fpol x+0 y+0"));
        assert!(fk_text("FSELECT 2"));
        assert!(!fk_text("FLX"));
        assert!(!fk_text("L X+10 F500"));
        assert!(!fk_text("AFC"));
    }

    #[test]
    fn a_block_number_reads_like_an_integer() {
        assert_eq!(number_of(Some(" +12 ")), Some(12));
        assert_eq!(number_of(Some("1_2")), Some(12));
        assert_eq!(number_of(Some("1.5")), None);
        assert_eq!(number_of(None), None);
    }
}
