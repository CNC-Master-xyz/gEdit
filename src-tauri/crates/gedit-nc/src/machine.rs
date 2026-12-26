//! How the control reads numbers (plan §7.15, AD-31). The Rust twin of `_nc_machine.py`.
//!
//! `X50` is 50 mm on one control and 0.050 mm on the next, and the difference is a machine
//! parameter, not a property of the dialect. So nothing here guesses: with a machine chosen,
//! the machine's reading decides; without one, a literal has a value only when every preset
//! the profile declares reads it the same way. See `_nc_machine.py` for the rules in full;
//! `tests/fixtures/machines/numbers.json` is the golden set `numbers.ts`, `_nc_machine.py`
//! and this module all pass.
//!
//! Decimal strings only, never floats, and rounding is half away from zero.

use crate::code_entry::CodeEntry;
use crate::decimal::{Context, Decimal, Rounding};
use crate::json::{Json, Obj};
use crate::lex::{self, NumericLiteral};

/// Every value that comes from the profile rather than from a machine (§7.15 ParamSource).
const PROFILE: &str = "profile";

/// Why [`write_back`] refused: the value would have to be rounded.
pub const ERROR_ROUNDED: &str =
    "the value does not fit the form this word is written in; it would have to be rounded";
/// Why [`write_back`] refused: the word has no reading on this machine.
pub const ERROR_NO_READING: &str =
    "this word has no value on this machine, so nothing can be written back into it";
/// Why [`write_back`] refused: the value is not a number.
pub const ERROR_NOT_A_NUMBER: &str = "not a decimal number";

/// Addresses that are lengths although no profile field lists them.
const EXTRA_LENGTH_ADDRESSES: [&str; 1] = ["R"];
/// The classes whose unit follows the program's mm/inch state.
const UNIT_CLASSES: [&str; 3] = ["length", "feedPerMin", "feedPerRev"];
/// The feed classes no machine declares a reading for (M9, WP9.5a).
const UNDECLARED_CLASSES: [&str; 2] = ["feedPerTooth", "inverseTime"];
/// Decimals the division in [`write_back`] is carried to before the format rounds it.
const DIVISION_SCALE: i64 = 24;

static NULL: Json = Json::Null;

/// `_first_present`: the first candidate that is not null.
fn first_present<'a>(candidates: &[&'a Json]) -> &'a Json {
    candidates
        .iter()
        .find(|candidate| !candidate.is_null())
        .copied()
        .unwrap_or(&NULL)
}

fn upper(text: &str) -> String {
    text.to_uppercase()
}

fn presets_of(decl: &Json) -> Vec<&Json> {
    decl.get("numberInput")
        .get("presets")
        .items()
        .iter()
        .filter(|preset| preset.as_obj().is_some())
        .collect()
}

/// The `NumberInput` of the declaration's default preset, or null.
fn default_number_input(decl: &Json) -> Json {
    let presets = presets_of(decl);
    if presets.is_empty() {
        return Json::Null;
    }
    let wanted = decl.get("numberInput").get("default");
    for preset in &presets {
        if preset.get("id") == wanted && preset.get("value").as_obj().is_some() {
            return preset.get("value").clone();
        }
    }
    let first = presets[0].get("value");
    if first.as_obj().is_some() {
        first.clone()
    } else {
        Json::Null
    }
}

fn variants_of(decl: &Json) -> Vec<&Json> {
    decl.get("variants")
        .items()
        .iter()
        .filter(|variant| variant.as_obj().is_some())
        .collect()
}

fn is_unit(value: &Json) -> bool {
    matches!(value.as_str(), Some("mm" | "inch"))
}

/// The §7.15 script member for a document with no machine: the profile's own defaults
/// (`_defaults_of`).
fn defaults_of(profile: &Json) -> Json {
    let decl = profile.get("machineParams");
    let modal = profile.get("modal");

    let mut variants = Obj::new();
    let mut variant_sources = Obj::new();
    for variant in variants_of(decl) {
        if let (Some(name), Some(value)) =
            (variant.get("id").as_str(), variant.get("default").as_str())
        {
            if !name.is_empty() {
                variants.insert(name, Json::from(value));
                variant_sources.insert(name, Json::from(PROFILE));
            }
        }
    }

    let units = if is_unit(decl.get("units")) {
        decl.get("units").clone()
    } else if is_unit(modal.get("units")) {
        modal.get("units").clone()
    } else {
        Json::from("mm")
    };
    let diameter = if matches!(decl.get("diameter").as_str(), Some("on" | "off")) {
        decl.get("diameter").clone()
    } else {
        Json::Null
    };

    let mut modal_sources = Obj::new();
    if let Some(initial) = modal.get("initial").as_obj() {
        for (group, _) in initial.iter() {
            modal_sources.insert(group, Json::from(PROFILE));
        }
    }
    // A variant in force through its default carries its overlay's power-on codes.
    for variant in variants_of(decl) {
        let chosen = match variant.get("id").as_str() {
            Some(name) => variants.get(name).cloned().unwrap_or(Json::Null),
            None => Json::Null,
        };
        for choice in variant.get("choices").items() {
            if choice.as_obj().is_none() || *choice.get("value") != chosen {
                continue;
            }
            if let Some(initial) = choice.get("overlay").get("modal").get("initial").as_obj() {
                for (group, _) in initial.iter() {
                    if !modal_sources.contains_key(group) {
                        modal_sources.insert(group, Json::from(PROFILE));
                    }
                }
            }
        }
    }

    let mut params = Obj::new();
    params.insert("numberInput", default_number_input(decl));
    params.insert("units", units);
    params.insert("diameter", diameter);
    params.insert("variants", Json::Obj(variants));
    params.insert("modalInitial", Json::Obj(Obj::new()));
    let mut source = Obj::new();
    source.insert("numberInput", Json::from(PROFILE));
    source.insert("units", Json::from(PROFILE));
    source.insert("diameter", Json::from(PROFILE));
    source.insert("variants", Json::Obj(variant_sources));
    source.insert("modalInitial", Json::Obj(modal_sources));
    let mut out = Obj::new();
    out.insert("id", Json::Null);
    out.insert("name", Json::Null);
    out.insert("choice", Json::from("none"));
    out.insert("params", Json::Obj(params));
    out.insert("source", Json::Obj(source));
    Json::Obj(out)
}

/// The document's effective machine, as the context carries it (§7.15): `ctx["machine"]`
/// when it is there, otherwise the defaults derived from the profile, with every source
/// `"profile"` and `choice` `"none"`.
pub fn machine_params(ctx: &Json) -> Json {
    let machine = ctx.get("machine");
    let defaults = defaults_of(ctx.get("profile"));
    let given = match machine.get("params").as_obj() {
        Some(given) if machine.as_obj().is_some() => given,
        _ => return defaults,
    };
    let mut params = defaults.get("params").as_obj().cloned().unwrap_or_default();
    for (key, value) in given.iter() {
        if !value.is_null() || params.contains_key(key) {
            params.insert(key, value.clone());
        }
    }
    let mut source = defaults.get("source").as_obj().cloned().unwrap_or_default();
    if let Some(given) = machine.get("source").as_obj() {
        for (key, value) in given.iter() {
            source.insert(key, value.clone());
        }
    }
    let mut out = Obj::new();
    out.insert("id", machine.get("id").clone());
    out.insert("name", machine.get("name").clone());
    out.insert(
        "choice",
        if machine.get("choice").truthy() {
            machine.get("choice").clone()
        } else {
            Json::from("none")
        },
    );
    out.insert("params", Json::Obj(params));
    out.insert("source", Json::Obj(source));
    Json::Obj(out)
}

// --- exact decimal arithmetic ------------------------------------------------

/// Room for every digit of `value`, and never less than Python's 28.
fn room_for(value: &Decimal) -> Context {
    Context::new(
        Context::DEFAULT.prec.max(value.digit_count()),
        Rounding::HalfEven,
    )
}

/// The canonical text of a value: no trailing zeros, no exponent, and zero is `0`
/// (`_dec_text`). [`resolve_value`] decides whether two presets agree by comparing these.
pub fn dec_text(value: &Decimal) -> String {
    if value.is_zero() {
        return "0".to_string();
    }
    value.normalize(room_for(value)).to_plain()
}

fn multiply(left: &Decimal, right: &Decimal) -> Decimal {
    left.mul(right, Context::new(80, Rounding::HalfEven))
}

/// `left / right` for `right != 0`, rounded half away from zero, with guard digits to spare.
fn divide(left: &Decimal, right: &Decimal) -> Decimal {
    let ctx = Context::new(80, Rounding::HalfUp);
    let quotient = left.div(right, ctx).expect("a divisor that is not zero");
    match quotient.quantize(-DIVISION_SCALE, Rounding::HalfUp, ctx) {
        Some(rounded) => rounded,
        None => quotient,
    }
}

/// `text` divided by ten, exactly: the digits stay, the point moves. Null when `text` is
/// not the text of a number.
fn tenth_of(text: &Json) -> Json {
    match text.as_str().and_then(lex::decimal_of_text) {
        Some(value) => Json::from(dec_text(&value.scaleb(-1, room_for(&value)))),
        None => Json::Null,
    }
}

// --- the class of a word -----------------------------------------------------

/// `addresses.feedUnitWords` with upper-case keys (Klartext `FU`, Okuma `E`), in order.
fn feed_unit_words(addresses: &Json) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    if let Some(words) = addresses.get("feedUnitWords").as_obj() {
        for (word, unit) in words.iter() {
            if let Some(unit) = unit.as_str() {
                let word = upper(word);
                match out.iter_mut().find(|(known, _)| *known == word) {
                    Some(entry) => entry.1 = unit.to_string(),
                    None => out.push((word, unit.to_string())),
                }
            }
        }
    }
    out
}

fn feed_class_of(unit: &str) -> Option<&'static str> {
    match unit {
        "per-minute" => Some("feedPerMin"),
        "per-rev" => Some("feedPerRev"),
        "per-tooth" => Some("feedPerTooth"),
        "inverse-time" => Some("inverseTime"),
        _ => None,
    }
}

/// What [`declared_unit`] found.
enum Declared<'a> {
    Nothing,
    Conflict,
    Unit(&'a Json),
}

/// The `unit` `codes` declare for `word` among their parameters (`_declared_unit`): nothing
/// when none does, a conflict when two of them say different things. `unit: 'feed'` declares
/// nothing. With `cycle_block` known, a two-block cycle is read by that block's declarations.
fn declared_unit<'a>(codes: &[&'a Json], word: &str, cycle_block: Option<i64>) -> Declared<'a> {
    let mut found: Option<&Json> = None;
    for entry in codes {
        let per_block = cycle_block.is_some() && entry.get("blocks").as_int() == Some(2);
        for param in entry.get("params").items() {
            if param.as_obj().is_none() {
                continue;
            }
            let block = param.get("block");
            if per_block && !block.is_null() && block.as_int() != cycle_block {
                continue;
            }
            let unit = param.get("unit");
            if param.get("address").as_str().map(upper).as_deref() != Some(word)
                || unit.is_null()
                || unit.as_str() == Some("feed")
            {
                continue;
            }
            if found.is_some_and(|known| known != unit) {
                return Declared::Conflict;
            }
            found = Some(unit);
        }
    }
    found.map_or(Declared::Nothing, Declared::Unit)
}

fn has_upper(entries: &Json, word: &str) -> bool {
    entries
        .items()
        .iter()
        .any(|entry| entry.as_str().map(upper).as_deref() == Some(word))
}

/// The number class of one address in one block, or `None` when it has none.
///
/// `profile` is the effective profile, `feed_unit` what the modal state says is in force,
/// `block_codes` the database entries of the codes in this block, `pitch_feed` whether this
/// block or the active cycle carries a pitch feed, `in_force` the entries of the codes in
/// force that the block does not write, and `cycle_block` the block of a two-block cycle
/// this block is (1 or 2), or `None`. The answer is a class, `increment` or `count`. The
/// order of the rules is the one in `_nc_machine.py`, and the first match wins.
pub fn number_class_of(
    address: &str,
    profile: &Json,
    feed_unit: &str,
    block_codes: &[&Json],
    pitch_feed: bool,
    in_force: &[&Json],
    cycle_block: Option<i64>,
) -> Option<String> {
    let word = upper(address);
    if word.is_empty() {
        return None;
    }
    let codes: Vec<&Json> = block_codes
        .iter()
        .copied()
        .filter(|entry| entry.as_obj().is_some())
        .collect();
    let active: Vec<&Json> = in_force
        .iter()
        .copied()
        .filter(|entry| entry.as_obj().is_some())
        .collect();

    // 1. what the code database says about this parameter of this code, then of the code
    //    in force
    let block = cycle_block.filter(|block| *block == 1 || *block == 2);
    let mut declared = declared_unit(&codes, &word, block);
    if matches!(declared, Declared::Nothing) {
        declared = declared_unit(&active, &word, None);
    }
    match declared {
        Declared::Conflict => return None,
        // A unit that is not text is a class nothing knows, as it is in Python.
        Declared::Unit(unit) => {
            return Some(match unit.as_str() {
                Some(text) => text.to_string(),
                None => format!("\u{0}{}", unit.dump()),
            })
        }
        Declared::Nothing => {}
    }

    let addresses = profile.get("addresses");
    let unit_words = feed_unit_words(addresses);
    let unit_word = unit_words
        .iter()
        .find(|(known, _)| *known == word)
        .map(|(_, unit)| unit.as_str());
    let is_feed_word = unit_word.is_some()
        || addresses
            .get("feed")
            .as_str()
            .is_some_and(|feed| !feed.is_empty() && upper(feed) == word);
    let unit_in_force = unit_word.unwrap_or(feed_unit);

    if is_feed_word {
        // 2. a block where the feed word is a time
        if codes.iter().any(|entry| CodeEntry::read(entry).f_not_feed) {
            return Some("dwell".to_string());
        }
        // 3. a code that may be a threading cycle somewhere else tells us nothing, and
        //    neither does a pitch nobody named
        if codes
            .iter()
            .any(|entry| CodeEntry::read(entry).pitch_feed_ambiguous)
        {
            return None;
        }
        let named = codes
            .iter()
            .chain(active.iter())
            .any(|entry| CodeEntry::read(entry).pitch_feed);
        if pitch_feed && !named {
            return if unit_in_force == "per-rev" {
                Some("feedPerRev".to_string())
            } else {
                None
            };
        }
    }

    // 4. rotary axes, and an incremental twin of one
    if has_upper(addresses.get("angular"), &word) {
        return Some("angle".to_string());
    }
    let incremental = addresses.get("incremental").as_obj();
    if let Some(incremental) = incremental {
        for (twin, axis) in incremental.iter() {
            if upper(twin) != word {
                continue;
            }
            if let Some(axis) = axis.as_str() {
                if has_upper(addresses.get("angular"), &upper(axis)) {
                    return Some("angle".to_string());
                }
            }
        }
    }

    // 5. the feed word, by the unit in force
    if is_feed_word {
        return feed_class_of(unit_in_force).map(str::to_string);
    }

    // 6. positions
    if has_upper(addresses.get("axes"), &word)
        || incremental.is_some_and(|twins| twins.iter().any(|(twin, _)| upper(twin) == word))
        || has_upper(addresses.get("arcCenter"), &word)
        || EXTRA_LENGTH_ADDRESSES.contains(&word.as_str())
    {
        return Some("length".to_string());
    }

    // 7. no class
    None
}

// --- a mode that lends the arc-centre words its meaning (T120, FB-2) ----------

/// The profile's `addresses.arcCenter`, upper case, sorted, each once.
fn arc_centre_words(profile: &Json) -> Vec<String> {
    let mut words: Vec<String> = profile
        .get("addresses")
        .get("arcCenter")
        .items()
        .iter()
        .filter_map(|entry| entry.as_str().map(upper))
        .collect();
    words.sort();
    words.dedup();
    words
}

/// What a mode in force lends a block it does not write: a copy of `entry` that keeps only
/// the parameters written with one of the profile's arc-centre words, or `None` when it
/// declares none of them.
pub fn arc_centre_entry(entry: &Json, profile: &Json) -> Option<Json> {
    let centres = arc_centre_words(profile);
    if centres.is_empty() || entry.as_obj().is_none() {
        return None;
    }
    let params: Vec<Json> = entry
        .get("params")
        .items()
        .iter()
        .filter(|param| {
            param.as_obj().is_some()
                && param
                    .get("address")
                    .as_str()
                    .is_some_and(|address| centres.contains(&upper(address)))
        })
        .cloned()
        .collect();
    if params.is_empty() {
        return None;
    }
    let mut lent = Obj::new();
    lent.insert("code", entry.get("code").clone());
    lent.insert("label", entry.get("label").clone());
    lent.insert("group", entry.get("group").clone());
    lent.insert("modal", Json::Bool(true));
    lent.insert("params", Json::Arr(params));
    Some(Json::Obj(lent))
}

/// Whether `entry` declares one of the profile's arc-centre words as its own parameter.
pub fn redefines_arc_centre(entry: &Json, profile: &Json) -> bool {
    arc_centre_entry(entry, profile).is_some()
}

/// The entries a block takes from the modes in force that redefine the arc-centre words.
///
/// `groups` is the modal state's `groups` (group -> `{"code": …}`), `entry_of` the lookup of
/// a code, `written` the entries of the codes the block writes itself (the very entries the
/// lookup answers, compared by identity). Only a modal code outside the cycle and motion
/// groups counts, and each lends only its arc-centre parameters ([`arc_centre_entry`]).
pub fn arc_centre_modes<'a>(
    groups: &Json,
    entry_of: impl Fn(&str) -> Option<&'a Json>,
    profile: &Json,
    written: &[&Json],
) -> Vec<Json> {
    let mut out = Vec::new();
    let groups = match groups.as_obj() {
        Some(groups) if !arc_centre_words(profile).is_empty() => groups,
        _ => return out,
    };
    let mut lenders: Vec<&Json> = Vec::new();
    for (group, value) in groups.iter() {
        if group == "cycle" || group == "motion" || value.as_obj().is_none() {
            continue;
        }
        let entry = match value.get("code").as_str() {
            Some(code) if !code.is_empty() => match entry_of(code) {
                Some(entry) => entry,
                None => continue,
            },
            _ => continue,
        };
        if !CodeEntry::read(entry).modal
            || written.iter().any(|w| std::ptr::eq(*w, entry))
            || lenders.iter().any(|l| std::ptr::eq(*l, entry))
        {
            continue;
        }
        if let Some(lent) = arc_centre_entry(entry, profile) {
            lenders.push(entry);
            out.push(lent);
        }
    }
    out
}

// --- reading a literal -------------------------------------------------------

/// The `MachineParams` of whatever the caller passed: the whole effective machine
/// ([`machine_params`]) or its `params`.
fn params_of(machine: &Json) -> &Json {
    if machine.get("params").as_obj().is_some() {
        machine.get("params")
    } else {
        machine
    }
}

/// The increment (`increment`) or the value of a written "1" (`scale`), as JSON: anything
/// but text means the class has no unit here (`_unit_of`).
fn unit_of(number_class: &str, number_input: &Json, units: &str, scaled: bool) -> Json {
    let entry = number_input.get("classes").get(number_class);
    let entry = if entry.as_obj().is_some() {
        entry
    } else {
        &NULL
    };
    if UNIT_CLASSES.contains(&number_class) {
        let tenth = |text: &Json| {
            if scaled {
                Json::Null
            } else {
                tenth_of(text)
            }
        };
        let increment = entry.get("increment");
        if increment.as_str().is_some() {
            if units == "inch" {
                let invented = tenth(increment);
                return first_present(&[entry.get("incrementInch"), &invented]).clone();
            }
            return increment.clone();
        }
        if units == "inch" {
            let invented = tenth(number_input.get("incrementMm"));
            return first_present(&[number_input.get("incrementInch"), &invented]).clone();
        }
        return number_input.get("incrementMm").clone();
    }
    if number_class == "angle" {
        return first_present(&[
            entry.get("increment"),
            number_input.get("incrementDeg"),
            number_input.get("incrementMm"),
        ])
        .clone();
    }
    first_present(&[
        entry.get("increment"),
        number_input.get("incrementSec"),
        number_input.get("incrementMm"),
    ])
    .clone()
}

/// `(mode, unit)` for this class on this machine, or `None` when it has no reading
/// (`_reading_for`). `increment` (a `CodeParam.unit`) is the length class read as a count.
fn reading_for(number_class: &str, number_input: &Json, units: &str) -> Option<(String, String)> {
    // No declaration: the profile's own JSON decides, and it says what it says: as written.
    if number_input.as_obj().is_none() {
        return Some(("calculator".to_string(), "1".to_string()));
    }
    if UNDECLARED_CLASSES.contains(&number_class) {
        return None;
    }
    let counted = number_class == "increment";
    let key = if counted { "length" } else { number_class };
    let entry = number_input.get("classes").get(key);
    let entry = if entry.as_obj().is_some() {
        entry
    } else {
        &NULL
    };
    let mode = first_present(&[entry.get("mode"), number_input.get("mode")]).as_str();
    let scaled = mode == Some("scale");
    let unit = unit_of(key, number_input, units, scaled);
    let unit = unit.as_str()?.to_string();
    if counted {
        return Some((if scaled { "scale" } else { "increment" }.to_string(), unit));
    }
    match mode {
        Some(mode @ ("increment" | "calculator" | "scale")) => Some((mode.to_string(), unit)),
        _ => None,
    }
}

fn value_with_input(
    literal: &NumericLiteral,
    number_class: Option<&str>,
    number_input: &Json,
    units: &str,
) -> Option<String> {
    let number_class = number_class.filter(|class| *class != "count")?;
    let (mode, unit_text) = reading_for(number_class, number_input, units)?;
    let value = lex::decimal_of_text(&literal.raw)?;
    if mode == "calculator" || (mode == "increment" && literal.has_point) {
        return Some(dec_text(&value));
    }
    let unit = lex::decimal_of_text(&unit_text).filter(|unit| !unit.is_zero())?;
    Some(dec_text(&multiply(&value, &unit)))
}

/// The value in mm, inch, degrees or seconds, as decimal text, or `None`.
///
/// * `increment`: with a decimal point as written, without one a count of increments;
/// * `calculator`: as written, with or without a point;
/// * `scale`: the literal times the class's unit, with or without a point.
///
/// `None` means this word has no value on this machine: it has no class, it is a `count`,
/// or the machine declares no reading for it. Nothing downstream may invent one (AD-31).
pub fn value_of(
    literal: &NumericLiteral,
    number_class: Option<&str>,
    machine: &Json,
    units: &str,
) -> Option<String> {
    value_with_input(
        literal,
        number_class,
        params_of(machine).get("numberInput"),
        units,
    )
}

/// What [`write_back`] answers: the text, whether it was rounded, and why it was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WriteBack {
    pub text: Option<String>,
    pub rounded: bool,
    pub error: Option<&'static str>,
}

impl WriteBack {
    fn refused(error: &'static str, rounded: bool) -> WriteBack {
        WriteBack {
            text: None,
            rounded,
            error: Some(error),
        }
    }
}

/// The value in the word's own form, or no text and why.
///
/// A point stays a point, and a point-less word stays point-less, which is only possible
/// while the value is a whole number of increments. Otherwise the literal is rounded half
/// away from zero and `rounded` says so; with `refuse_rounding` the write is refused
/// instead. `rounded` is decided by reading the result back. `Err` is a number format that
/// cannot be used (where Python raises `ValueError`).
pub fn write_back(
    value: &str,
    original: &NumericLiteral,
    number_class: Option<&str>,
    machine: &Json,
    units: &str,
    fmt: &Json,
    refuse_rounding: bool,
) -> Result<WriteBack, String> {
    let number_input = params_of(machine).get("numberInput");
    let reading = number_class
        .filter(|class| *class != "count")
        .and_then(|class| reading_for(class, number_input, units));
    let (mode, unit_text) = match reading {
        Some(reading) => reading,
        None => return Ok(WriteBack::refused(ERROR_NO_READING, false)),
    };
    let wanted = match lex::decimal_of_text(value) {
        Some(wanted) => wanted,
        None => return Ok(WriteBack::refused(ERROR_NOT_A_NUMBER, false)),
    };

    let as_written = mode == "calculator" || (mode == "increment" && original.has_point);
    let literal = if as_written {
        wanted.clone()
    } else {
        match lex::decimal_of_text(&unit_text).filter(|unit| !unit.is_zero()) {
            Some(unit) => divide(&wanted, &unit),
            None => return Ok(WriteBack::refused(ERROR_NO_READING, false)),
        }
    };

    // A word without a point cannot carry a fraction, so a count is written as a count.
    let mut use_fmt = fmt.as_obj().cloned().unwrap_or_default();
    if !as_written && !original.has_point {
        use_fmt.insert("decimals", Json::Int(0));
    }
    let text = lex::format_number(
        &dec_text(&literal),
        Some(original),
        &Json::Obj(use_fmt),
        true,
    )?;

    let read_back = lex::lenient_number(&text)
        .and_then(|back| value_with_input(&back, number_class, number_input, units));
    let rounded = read_back.as_deref() != Some(dec_text(&wanted).as_str());
    if rounded && refuse_rounding {
        return Ok(WriteBack::refused(ERROR_ROUNDED, true));
    }
    Ok(WriteBack {
        text: Some(text),
        rounded,
        error: None,
    })
}

// --- with no machine: every reading the profile offers ------------------------

/// What one preset makes of a literal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub preset: String,
    pub label: String,
    pub value: Option<String>,
}

/// One reading per declared preset, the default first. A preset that gives the word no
/// value carries `None`, which is also a difference: it is never quietly left out.
pub fn readings_of(
    literal: &NumericLiteral,
    number_class: Option<&str>,
    profile: &Json,
    units: &str,
) -> Vec<Reading> {
    let decl = profile.get("machineParams");
    let presets = presets_of(decl);
    let default_id = decl.get("numberInput").get("default");
    let (first, rest): (Vec<&Json>, Vec<&Json>) = presets
        .into_iter()
        .partition(|preset| preset.get("id") == default_id);
    first
        .into_iter()
        .chain(rest)
        .map(|preset| Reading {
            preset: preset.get("id").as_str().unwrap_or("").to_string(),
            label: preset.get("label").as_str().unwrap_or("").to_string(),
            value: value_with_input(literal, number_class, preset.get("value"), units),
        })
        .collect()
}

/// Whether a point-less word of this class is worth something else once it is written with a
/// decimal point: on the document's machine, or, while no machine is chosen, on any the
/// profile offers. The class decides and not the lengths: with Haas setting 162 on, `X50` is
/// 50 mm and `F10000` is still 1 mm/min. A word without a class can be a feed counted in
/// steps, so it is one as soon as any class is.
pub fn point_changes(
    literal: &NumericLiteral,
    number_class: Option<&str>,
    ctx_machine: &Json,
    profile: &Json,
    units: &str,
) -> bool {
    if literal.has_point {
        return false;
    }
    let pointed = match lex::parse_number(&format!("{}.", literal.raw)) {
        Some(pointed) => pointed,
        None => return true,
    };
    let changes = |input: &Json| match number_class {
        Some(_) => {
            value_with_input(literal, number_class, input, units)
                != value_with_input(&pointed, number_class, input, units)
        }
        None => {
            let counts = |entry: &Json| entry.get("mode").as_str() == Some("increment");
            counts(input)
                || input
                    .get("classes")
                    .as_obj()
                    .is_some_and(|classes| classes.iter().any(|(_, entry)| counts(entry)))
        }
    };
    changes(params_of(ctx_machine).get("numberInput"))
        || (ctx_machine.get("source").get("numberInput").as_str() != Some("machine")
            && presets_of(profile.get("machineParams"))
                .iter()
                .any(|preset| changes(preset.get("value"))))
}

/// `(value, readings)`: what this word is worth, or what has to be asked first.
///
/// With the machine's own number input (`source.numberInput == "machine"`) the machine
/// decides and `readings` is empty. Otherwise the word keeps a value only while every preset
/// the profile declares reads it the same way; where they differ, the value is `None` and
/// the readings say what each preset would make of it, the assumed default first.
pub fn resolve_value(
    literal: &NumericLiteral,
    number_class: Option<&str>,
    ctx_machine: &Json,
    profile: &Json,
    units: &str,
) -> (Option<String>, Vec<Reading>) {
    if number_class.is_none() || number_class == Some("count") {
        return (None, Vec::new());
    }
    if ctx_machine.get("source").get("numberInput").as_str() == Some("machine") {
        return (
            value_of(literal, number_class, ctx_machine, units),
            Vec::new(),
        );
    }
    let readings = readings_of(literal, number_class, profile, units);
    // A profile that declares no presets has nothing to disagree about.
    if readings.is_empty() {
        return (
            value_of(literal, number_class, ctx_machine, units),
            Vec::new(),
        );
    }
    let first = readings[0].value.clone();
    if first.is_some() && readings.iter().all(|reading| reading.value == first) {
        return (first, Vec::new());
    }
    (None, readings)
}
